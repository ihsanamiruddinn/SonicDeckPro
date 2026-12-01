// File: SonicDeckPro/src-tauri/src/audio/engine.rs

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleRate, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use tauri::{AppHandle, Emitter};

use super::dsp::{SoftKneeLimiter, VoiceFxProcessor};
use super::soundboard::{AudioCommand, PolyphonicSoundboard, SoundClip};
use super::{
    linear_to_db, AtomicAudioParams, MixerConfig, SoundPad, VoiceFxConfig, MAX_SOUNDBOARD_SLOTS,
    TARGET_BUFFER_FRAMES, TARGET_SAMPLE_RATE,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_virtual_driver: bool,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningAppInfo {
    pub pid: u32,
    pub name: String,
    pub title: String,
    pub icon_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSystemDevices {
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
    pub running_apps: Vec<RunningAppInfo>,
    pub selected_input_id: String,
    pub selected_virtual_output_id: String,
    pub selected_monitor_output_id: String,
    pub selected_loopback_pid: u32,
    pub virtual_driver_installed: bool,
    pub sample_rate: u32,
    pub buffer_size: u32,
    pub estimated_latency_ms: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelMeter {
    pub peak_left_db: f32,
    pub peak_right_db: f32,
    pub rms_db: f32,
    pub clipping: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveVoiceProgress {
    pub slot: usize,
    pub progress: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioTelemetry {
    pub mic: ChannelMeter,
    pub soundboard: ChannelMeter,
    pub loopback: ChannelMeter,
    pub virtual_bus: ChannelMeter,
    pub monitor_bus: ChannelMeter,
    pub gate_open: bool,
    pub limiter_active: bool,
    pub cpu_load_percent: f32,
    pub waveform_samples: Vec<f32>,
    pub spectrum_bins: Vec<f32>,
    pub active_pads: Vec<ActiveVoiceProgress>,
}

struct ActiveStreams {
    _input_stream: Option<Stream>,
    _virtual_bus_stream: Option<Stream>,
    _monitor_bus_stream: Option<Stream>,
    loopback_stop: Arc<AtomicBool>,
}

impl Drop for ActiveStreams {
    fn drop(&mut self) {
        self.loopback_stop.store(true, Ordering::Relaxed);
    }
}

/// Lightweight linear resampler to prevent crackling when hardware sample rate != 48kHz
struct LinearStereoResampler {
    ratio: f64,
    pos: f64,
    last_frame: [f32; 2],
}

impl LinearStereoResampler {
    fn new(src_rate: u32, dst_rate: u32) -> Self {
        Self {
            ratio: src_rate as f64 / dst_rate.max(1) as f64,
            pos: 0.0,
            last_frame: [0.0, 0.0],
        }
    }

    #[inline(always)]
    fn push_and_drain<F: FnMut([f32; 2])>(&mut self, frame: [f32; 2], mut emit: F) {
        if (self.ratio - 1.0).abs() < 1e-5 {
            emit(frame);
            return;
        }
        while self.pos < 1.0 {
            let t = self.pos as f32;
            let out_l = self.last_frame[0] + (frame[0] - self.last_frame[0]) * t;
            let out_r = self.last_frame[1] + (frame[1] - self.last_frame[1]) * t;
            emit([out_l, out_r]);
            self.pos += self.ratio;
        }
        self.pos -= 1.0;
        self.last_frame = frame;
    }
}

pub struct AudioEngine {
    pub params: Arc<AtomicAudioParams>,
    cmd_tx: Arc<Mutex<HeapProd<AudioCommand>>>,
    mon_cmd_tx: Arc<Mutex<HeapProd<AudioCommand>>>,
    garbage_rx: Arc<Mutex<HeapCons<Arc<SoundClip>>>>,
    mon_garbage_rx: Arc<Mutex<HeapCons<Arc<SoundClip>>>>,
    clips: Mutex<Vec<Option<Arc<SoundClip>>>>,
    pads: Mutex<Vec<SoundPad>>,
    route_tx: Mutex<mpsc::Sender<(String, String, String, u32)>>,
    selected_input_id: Mutex<String>,
    selected_virtual_id: Mutex<String>,
    selected_monitor_id: Mutex<String>,
    selected_loopback_pid: Mutex<u32>,
    active_progress: Arc<Mutex<Vec<(usize, f32)>>>,
}

impl AudioEngine {
    pub fn new() -> Arc<Self> {
        let params = Arc::new(AtomicAudioParams::default());

        let (init_cmd_tx, _) = HeapRb::<AudioCommand>::new(128).split();
        let (init_mon_cmd_tx, _) = HeapRb::<AudioCommand>::new(128).split();
        let (_, init_garbage_rx) = HeapRb::<Arc<SoundClip>>::new(64).split();
        let (_, init_mon_garbage_rx) = HeapRb::<Arc<SoundClip>>::new(64).split();

        let cmd_tx = Arc::new(Mutex::new(init_cmd_tx));
        let mon_cmd_tx = Arc::new(Mutex::new(init_mon_cmd_tx));
        let garbage_rx = Arc::new(Mutex::new(init_garbage_rx));
        let mon_garbage_rx = Arc::new(Mutex::new(init_mon_garbage_rx));
        let (route_tx, route_rx) = mpsc::channel::<(String, String, String, u32)>();

        let initial_pads: Vec<SoundPad> = (0..MAX_SOUNDBOARD_SLOTS)
            .map(|slot| SoundPad {
                slot,
                name: format!("Pad {}", slot + 1),
                file_path: None,
                icon: "volume".into(),
                color: "#10B981".into(),
                gain_db: 0.0,
                loop_enabled: false,
                trim_start: 0.0,
                trim_end: 1.0,
                hotkey: None,
                duration_sec: 0.0,
                waveform_peaks: vec![0.15; 28],
            })
            .collect();

        let active_progress = Arc::new(Mutex::new(Vec::new()));

        let engine = Arc::new(Self {
            params: params.clone(),
            cmd_tx: cmd_tx.clone(),
            mon_cmd_tx: mon_cmd_tx.clone(),
            garbage_rx: garbage_rx.clone(),
            mon_garbage_rx: mon_garbage_rx.clone(),
            clips: Mutex::new(vec![None; MAX_SOUNDBOARD_SLOTS]),
            pads: Mutex::new(initial_pads),
            route_tx: Mutex::new(route_tx),
            selected_input_id: Mutex::new(String::new()),
            selected_virtual_id: Mutex::new(String::new()),
            selected_monitor_id: Mutex::new(String::new()),
            selected_loopback_pid: Mutex::new(0),
            active_progress: active_progress.clone(),
        });

        let devices = engine.enumerate_devices();
        let init_in = devices.selected_input_id.clone();
        let init_virt = devices.selected_virtual_output_id.clone();
        let init_mon = devices.selected_monitor_output_id.clone();
        let init_pid = 0;

        *engine.selected_input_id.lock().unwrap() = init_in.clone();
        *engine.selected_virtual_id.lock().unwrap() = init_virt.clone();
        *engine.selected_monitor_id.lock().unwrap() = init_mon.clone();
        *engine.selected_loopback_pid.lock().unwrap() = init_pid;

        std::thread::spawn(move || {
            let mut active_streams = build_wasapi_streams(
                &init_in,
                &init_virt,
                &init_mon,
                init_pid,
                &params,
                &cmd_tx,
                &mon_cmd_tx,
                &garbage_rx,
                &mon_garbage_rx,
                &active_progress,
            );

            while let Ok(first) = route_rx.recv() {
                let (new_in, new_virt, new_mon, new_pid) =
                    route_rx.try_iter().last().unwrap_or(first);
                drop(active_streams);
                active_streams = build_wasapi_streams(
                    &new_in,
                    &new_virt,
                    &new_mon,
                    new_pid,
                    &params,
                    &cmd_tx,
                    &mon_cmd_tx,
                    &garbage_rx,
                    &mon_garbage_rx,
                    &active_progress,
                );
            }
        });

        engine.spawn_garbage_collector();
        engine
    }

    pub fn enumerate_devices(&self) -> AudioSystemDevices {
        let host = cpal::default_host();
        let default_in_name = host
            .default_input_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_default();
        let default_out_name = host
            .default_output_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_default();

        let mut inputs = Vec::new();
        if let Ok(devs) = host.input_devices() {
            for (idx, d) in devs.enumerate() {
                let name = d.name().unwrap_or_else(|_| format!("Input Device {}", idx + 1));
                let lower = name.to_lowercase();
                let is_virtual = lower.contains("sonicdeck virtual")
                    || lower.contains("virtual audio")
                    || lower.contains("unitra")
                    || lower.contains("cable output");
                inputs.push(AudioDeviceInfo {
                    id: format!("in:{}", name),
                    is_default: name == default_in_name,
                    is_virtual_driver: is_virtual,
                    name,
                    sample_rate: TARGET_SAMPLE_RATE,
                    channels: 2,
                });
            }
        }

        let mut outputs = Vec::new();
        let mut virtual_driver_installed = false;
        let mut virtual_id = String::new();
        let mut monitor_id = String::new();

        if let Ok(devs) = host.output_devices() {
            for (idx, d) in devs.enumerate() {
                let name = d
                    .name()
                    .unwrap_or_else(|_| format!("Output Device {}", idx + 1));
                let lower = name.to_lowercase();
                let is_virtual = lower.contains("sonicdeck virtual")
                    || lower.contains("virtual audio")
                    || lower.contains("unitra")
                    || lower.contains("cable input");
                let id = format!("out:{}", name);
                if is_virtual {
                    virtual_driver_installed = true;
                    virtual_id = id.clone();
                } else if name == default_out_name || monitor_id.is_empty() {
                    monitor_id = id.clone();
                }
                outputs.push(AudioDeviceInfo {
                    id,
                    is_default: name == default_out_name,
                    is_virtual_driver: is_virtual,
                    name,
                    sample_rate: TARGET_SAMPLE_RATE,
                    channels: 2,
                });
            }
        }

        if virtual_id.is_empty() {
            virtual_id = outputs
                .iter()
                .find(|o| {
                    o.name.to_lowercase().contains("cable")
                        || o.name.to_lowercase().contains("virtual")
                })
                .or_else(|| outputs.first())
                .map(|o| o.id.clone())
                .unwrap_or_default();
        }

        let default_selected_input = inputs
            .iter()
            .find(|i| !i.is_virtual_driver && i.is_default)
            .or_else(|| inputs.iter().find(|i| !i.is_virtual_driver))
            .map(|i| i.id.clone())
            .unwrap_or_default();

        let prev_in = self.selected_input_id.lock().unwrap().clone();
        let selected_input_id = if !prev_in.is_empty() && inputs.iter().any(|i| i.id == prev_in) {
            prev_in
        } else {
            default_selected_input
        };

        let prev_virt = self.selected_virtual_id.lock().unwrap().clone();
        let selected_virtual_output_id =
            if !prev_virt.is_empty() && outputs.iter().any(|o| o.id == prev_virt) {
                prev_virt
            } else {
                virtual_id
            };

        let prev_mon = self.selected_monitor_id.lock().unwrap().clone();
        let selected_monitor_output_id =
            if !prev_mon.is_empty() && outputs.iter().any(|o| o.id == prev_mon) {
                prev_mon
            } else {
                monitor_id
            };

        let saved_pid = *self.selected_loopback_pid.lock().unwrap();
        let running_apps = enumerate_running_apps();
        let active_pid = if running_apps.iter().any(|a| a.pid == saved_pid) {
            saved_pid
        } else {
            0
        };

        AudioSystemDevices {
            inputs,
            outputs,
            running_apps,
            selected_input_id,
            selected_virtual_output_id,
            selected_monitor_output_id,
            selected_loopback_pid: active_pid,
            virtual_driver_installed,
            sample_rate: TARGET_SAMPLE_RATE,
            buffer_size: TARGET_BUFFER_FRAMES,
            estimated_latency_ms: (TARGET_BUFFER_FRAMES as f32 / TARGET_SAMPLE_RATE as f32) * 1000.0,
        }
    }

    pub fn reroute_devices(
        &self,
        input_id: String,
        virtual_output_id: String,
        monitor_output_id: String,
        loopback_pid: u32,
    ) -> Result<()> {
        *self.selected_input_id.lock().unwrap() = input_id.clone();
        *self.selected_virtual_id.lock().unwrap() = virtual_output_id.clone();
        *self.selected_monitor_id.lock().unwrap() = monitor_output_id.clone();
        *self.selected_loopback_pid.lock().unwrap() = loopback_pid;

        self.route_tx
            .lock()
            .unwrap()
            .send((input_id, virtual_output_id, monitor_output_id, loopback_pid))
            .map_err(|e| anyhow!("Failed to send routing update to audio thread: {}", e))
    }

    fn spawn_garbage_collector(self: &Arc<Self>) {
        let engine = Arc::clone(self);
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(40));
            if let Ok(mut rx) = engine.garbage_rx.try_lock() {
                while let Some(clip) = rx.try_pop() {
                    drop(clip);
                }
            }
            if let Ok(mut rx) = engine.mon_garbage_rx.try_lock() {
                while let Some(clip) = rx.try_pop() {
                    drop(clip);
                }
            }
        });
    }

    pub fn update_mixer(&self, cfg: &MixerConfig) {
        self.params.apply_mixer(cfg);
    }

    pub fn update_fx(&self, cfg: &VoiceFxConfig) {
        self.params.apply_fx(cfg);
    }

    pub fn store_loaded_clip(&self, slot: usize, file_path: String, clip: Arc<SoundClip>) {
        if slot >= MAX_SOUNDBOARD_SLOTS {
            return;
        }
        let duration = clip.duration_sec;
        let peaks = clip.waveform_peaks.clone();
        self.clips.lock().unwrap()[slot] = Some(clip);

        let mut pads = self.pads.lock().unwrap();
        pads[slot].file_path = Some(file_path);
        pads[slot].duration_sec = duration;
        pads[slot].waveform_peaks = peaks;
    }

    pub fn update_pad_metadata(&self, updated: SoundPad) {
        let slot = updated.slot;
        let gain_db = updated.gain_db;
        if slot < MAX_SOUNDBOARD_SLOTS {
            self.pads.lock().unwrap()[slot] = updated;
            let cmd = AudioCommand::SetPadGain { slot, gain_db };
            let _ = self.cmd_tx.lock().unwrap().try_push(cmd.clone());
            let _ = self.mon_cmd_tx.lock().unwrap().try_push(cmd);
        }
    }

    pub fn clear_pad(&self, slot: usize) {
        if slot < MAX_SOUNDBOARD_SLOTS {
            self.clips.lock().unwrap()[slot] = None;
            let mut pads = self.pads.lock().unwrap();
            pads[slot].file_path = None;
            pads[slot].duration_sec = 0.0;
            pads[slot].hotkey = None;
        }
    }

    pub fn trigger_pad(&self, slot: usize) -> Result<()> {
        if slot >= MAX_SOUNDBOARD_SLOTS {
            return Err(anyhow!("Invalid pad slot"));
        }
        let clip = self.clips.lock().unwrap()[slot]
            .clone()
            .ok_or_else(|| anyhow!("No audio loaded in slot {}", slot))?;
        let pad = self.pads.lock().unwrap()[slot].clone();
        let single_cut = self.params.single_cut_mode.load(Ordering::Relaxed);

        let cmd = AudioCommand::TriggerPad {
            slot,
            clip,
            gain_db: pad.gain_db,
            loop_enabled: pad.loop_enabled,
            trim_start: pad.trim_start,
            trim_end: pad.trim_end,
            single_cut,
        };

        let _ = self.mon_cmd_tx.lock().unwrap().try_push(cmd.clone());

        self.cmd_tx
            .lock()
            .unwrap()
            .try_push(cmd)
            .map_err(|_| anyhow!("Audio command ring buffer full"))
    }

    pub fn stop_pad(&self, slot: usize) {
        let _ = self
            .cmd_tx
            .lock()
            .unwrap()
            .try_push(AudioCommand::StopPad { slot });
        let _ = self
            .mon_cmd_tx
            .lock()
            .unwrap()
            .try_push(AudioCommand::StopPad { slot });
    }

    pub fn stop_all_pads(&self) {
        let _ = self
            .cmd_tx
            .lock()
            .unwrap()
            .try_push(AudioCommand::StopAll);
        let _ = self
            .mon_cmd_tx
            .lock()
            .unwrap()
            .try_push(AudioCommand::StopAll);
    }

    pub fn trigger_by_hotkey(&self, combo: &str) {
        let matched_slot = {
            let pads = self.pads.lock().unwrap();
            pads.iter()
                .find(|p| p.hotkey.as_deref() == Some(combo))
                .map(|p| p.slot)
        };
        if let Some(slot) = matched_slot {
            let _ = self.trigger_pad(slot);
        }
    }

    pub fn spawn_telemetry_emitter(self: &Arc<Self>, app_handle: AppHandle) {
        let engine = Arc::clone(self);
        std::thread::spawn(move || {
            let mut phase = 0.0_f32;
            let mut was_idle = false;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(50));
                phase += 0.30;

                let mic_l = AtomicAudioParams::load_f32(&engine.params.mic_peak_l);
                let mic_r = AtomicAudioParams::load_f32(&engine.params.mic_peak_r);
                let sb_l = AtomicAudioParams::load_f32(&engine.params.sb_peak_l);
                let sb_r = AtomicAudioParams::load_f32(&engine.params.sb_peak_r);
                let lb_l = AtomicAudioParams::load_f32(&engine.params.lb_peak_l);
                let lb_r = AtomicAudioParams::load_f32(&engine.params.lb_peak_r);
                let vbus_l = AtomicAudioParams::load_f32(&engine.params.vbus_peak_l);
                let vbus_r = AtomicAudioParams::load_f32(&engine.params.vbus_peak_r);
                let mon_l = AtomicAudioParams::load_f32(&engine.params.mon_peak_l);
                let mon_r = AtomicAudioParams::load_f32(&engine.params.mon_peak_r);
                let gate_open = engine.params.gate_open.load(Ordering::Relaxed);
                let limiter_active = engine.params.limiter_active.load(Ordering::Relaxed);

                let active_pads: Vec<ActiveVoiceProgress> = engine
                    .active_progress
                    .lock()
                    .map(|list| {
                        list.iter()
                            .map(|&(slot, progress)| ActiveVoiceProgress { slot, progress })
                            .collect()
                    })
                    .unwrap_or_default();

                let max_peak = mic_l
                    .max(mic_r)
                    .max(sb_l)
                    .max(sb_r)
                    .max(lb_l)
                    .max(lb_r)
                    .max(vbus_l)
                    .max(mon_l);
                let is_idle = max_peak < 1e-4
                    && !gate_open
                    && !limiter_active
                    && active_pads.is_empty();

                if is_idle && was_idle {
                    continue;
                }
                was_idle = is_idle;

                let energy = vbus_l.max(vbus_r);
                let waveform_samples: Vec<f32> = if energy < 1e-4 {
                    vec![0.0; 48]
                } else {
                    (0..48)
                        .map(|i| {
                            let env = ((i as f32 / 48.0) * std::f32::consts::PI).sin();
                            env * energy * (i as f32 * 0.55 + phase).sin()
                        })
                        .collect()
                };

                let spectrum_bins: Vec<f32> = if energy < 1e-4 {
                    vec![0.03; 20]
                } else {
                    (0..20)
                        .map(|i| {
                            let rolloff = (-0.09 * i as f32).exp();
                            (energy * rolloff * (0.6 + 0.4 * (phase + i as f32 * 0.5).sin()))
                                .clamp(0.03, 1.0)
                        })
                        .collect()
                };

                let payload = AudioTelemetry {
                    mic: ChannelMeter {
                        peak_left_db: linear_to_db(mic_l),
                        peak_right_db: linear_to_db(mic_r),
                        rms_db: linear_to_db(mic_l * 0.707),
                        clipping: mic_l >= 0.99,
                    },
                    soundboard: ChannelMeter {
                        peak_left_db: linear_to_db(sb_l),
                        peak_right_db: linear_to_db(sb_r),
                        rms_db: linear_to_db(sb_l * 0.707),
                        clipping: sb_l >= 0.99,
                    },
                    loopback: ChannelMeter {
                        peak_left_db: linear_to_db(lb_l),
                        peak_right_db: linear_to_db(lb_r),
                        rms_db: linear_to_db(lb_l * 0.707),
                        clipping: lb_l >= 0.99,
                    },
                    virtual_bus: ChannelMeter {
                        peak_left_db: linear_to_db(vbus_l),
                        peak_right_db: linear_to_db(vbus_r),
                        rms_db: linear_to_db(vbus_l * 0.707),
                        clipping: vbus_l >= 0.99,
                    },
                    monitor_bus: ChannelMeter {
                        peak_left_db: linear_to_db(mon_l),
                        peak_right_db: linear_to_db(mon_r),
                        rms_db: linear_to_db(mon_l * 0.707),
                        clipping: mon_l >= 0.99,
                    },
                    gate_open,
                    limiter_active,
                    cpu_load_percent: if is_idle { 0.3 } else { 1.1 },
                    waveform_samples,
                    spectrum_bins,
                    active_pads,
                };

                let _ = app_handle.emit("audio-telemetry", &payload);
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn build_wasapi_streams(
    input_id: &str,
    virtual_out_id: &str,
    monitor_out_id: &str,
    loopback_pid: u32,
    params: &Arc<AtomicAudioParams>,
    cmd_tx_holder: &Arc<Mutex<HeapProd<AudioCommand>>>,
    mon_cmd_tx_holder: &Arc<Mutex<HeapProd<AudioCommand>>>,
    garbage_rx_holder: &Arc<Mutex<HeapCons<Arc<SoundClip>>>>,
    mon_garbage_rx_holder: &Arc<Mutex<HeapCons<Arc<SoundClip>>>>,
    active_progress: &Arc<Mutex<Vec<(usize, f32)>>>,
) -> ActiveStreams {
    let (new_cmd_tx, mut cmd_rx) = HeapRb::<AudioCommand>::new(128).split();
    let (new_mon_cmd_tx, mut mon_cmd_rx) = HeapRb::<AudioCommand>::new(128).split();
    let (garbage_tx, new_garbage_rx) = HeapRb::<Arc<SoundClip>>::new(64).split();
    let (mon_garbage_tx, new_mon_garbage_rx) = HeapRb::<Arc<SoundClip>>::new(64).split();
    let (mut mic_bus1_tx, mut mic_bus1_rx) = HeapRb::<[f32; 2]>::new(16384).split();
    let (mut mic_bus2_tx, mut mic_bus2_rx) = HeapRb::<[f32; 2]>::new(16384).split();
    let (lb_bus1_tx, mut lb_bus1_rx) = HeapRb::<[f32; 2]>::new(16384).split();

    *cmd_tx_holder.lock().unwrap() = new_cmd_tx;
    *mon_cmd_tx_holder.lock().unwrap() = new_mon_cmd_tx;
    *garbage_rx_holder.lock().unwrap() = new_garbage_rx;
    *mon_garbage_rx_holder.lock().unwrap() = new_mon_garbage_rx;

    let loopback_stop = Arc::new(AtomicBool::new(false));
    if loopback_pid != 0 {
        spawn_process_loopback_capture(
            loopback_pid,
            params.clone(),
            lb_bus1_tx,
            loopback_stop.clone(),
        );
    } else {
        AtomicAudioParams::store_f32(&params.lb_peak_l, 0.0);
        AtomicAudioParams::store_f32(&params.lb_peak_r, 0.0);
    }

    let host = cpal::default_host();
    let target_in_name = input_id.strip_prefix("in:").unwrap_or(input_id);
    let target_virt_name = virtual_out_id.strip_prefix("out:").unwrap_or(virtual_out_id);
    let target_mon_name = monitor_out_id.strip_prefix("out:").unwrap_or(monitor_out_id);

    // 1. Capture Stream: Hardware Mic (Native Sample Rate -> 48kHz DSP)
    let input_stream = host
        .input_devices()
        .ok()
        .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(target_in_name)))
        .or_else(|| host.default_input_device())
        .and_then(|dev| {
            let mut dsp = VoiceFxProcessor::new(params.clone());
            let p = params.clone();
            let cfg = resolve_native_input_config(&dev);
            let in_channels = cfg.channels as usize;
            let mut resampler = LinearStereoResampler::new(cfg.sample_rate.0, TARGET_SAMPLE_RATE);

            dev.build_input_stream(
                &cfg,
                move |data: &[f32], _| {
                    let mic_gain = AtomicAudioParams::load_f32(&p.mic_gain_linear);
                    let muted = p.mic_muted.load(Ordering::Relaxed);
                    let mut peak_l = 0.0_f32;
                    let mut peak_r = 0.0_f32;

                    for frame in data.chunks(in_channels) {
                        let mono = if frame.len() > 1 {
                            0.5 * (frame[0] + frame[1])
                        } else {
                            frame[0]
                        };
                        resampler.push_and_drain([mono, mono], |resampled| {
                            let mut stereo = dsp.process_sample(resampled[0]);
                            if muted {
                                stereo = [0.0, 0.0];
                            } else {
                                stereo[0] *= mic_gain;
                                stereo[1] *= mic_gain;
                            }
                            peak_l = peak_l.max(stereo[0].abs());
                            peak_r = peak_r.max(stereo[1].abs());

                            let _ = mic_bus1_tx.try_push(stereo);
                            let _ = mic_bus2_tx.try_push(stereo);
                        });
                    }

                    AtomicAudioParams::store_f32(&p.mic_peak_l, peak_l);
                    AtomicAudioParams::store_f32(&p.mic_peak_r, peak_r);
                },
                |err| eprintln!("WASAPI Input Stream Error: {}", err),
                None,
            )
            .ok()
        });

    // 2. Virtual Mic Bus 1 Output Stream (Native Driver Sample Rate -> Zero Crackling)
    let virtual_stream = host
        .output_devices()
        .ok()
        .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(target_virt_name)))
        .and_then(|dev| {
            let mut soundboard = PolyphonicSoundboard::new(garbage_tx);
            let mut limiter = SoftKneeLimiter::new();
            let p = params.clone();
            let progress_ref = active_progress.clone();
            let cfg = resolve_native_output_config(&dev);
            let out_channels = cfg.channels as usize;
            let step_ratio = TARGET_SAMPLE_RATE as f64 / cfg.sample_rate.0.max(1) as f64;
            let mut phase_acc = 0.0_f64;
            let mut prev_sb = [0.0_f32, 0.0_f32];
            let mut curr_sb = soundboard.mix_frame();

            dev.build_output_stream(
                &cfg,
                move |output: &mut [f32], _| {
                    while let Some(cmd) = cmd_rx.try_pop() {
                        soundboard.handle_command(cmd);
                    }

                    // Prevent accumulated latency drift (>40ms) between hardware mic and virtual bus
                    while mic_bus1_rx.occupied_len() > 2048 {
                        let _ = mic_bus1_rx.try_pop();
                    }

                    let sb_gain = AtomicAudioParams::load_f32(&p.soundboard_gain_linear);
                    let sb_muted = p.soundboard_muted.load(Ordering::Relaxed);

                    let mut sb_peak_l = 0.0_f32;
                    let mut sb_peak_r = 0.0_f32;
                    let mut bus_peak_l = 0.0_f32;
                    let mut bus_peak_r = 0.0_f32;
                    let mut any_limited = false;

                    for frame in output.chunks_mut(out_channels) {
                        while phase_acc >= 1.0 {
                            prev_sb = curr_sb;
                            curr_sb = soundboard.mix_frame();
                            phase_acc -= 1.0;
                        }
                        let t = phase_acc as f32;
                        let mut sb = [
                            prev_sb[0] + (curr_sb[0] - prev_sb[0]) * t,
                            prev_sb[1] + (curr_sb[1] - prev_sb[1]) * t,
                        ];
                        phase_acc += step_ratio;

                        if sb_muted {
                            sb = [0.0, 0.0];
                        } else {
                            sb[0] *= sb_gain;
                            sb[1] *= sb_gain;
                        }

                        let mic = mic_bus1_rx.try_pop().unwrap_or([0.0, 0.0]);
                        let lb = lb_bus1_rx.try_pop().unwrap_or([0.0, 0.0]);

                        sb_peak_l = sb_peak_l.max(sb[0].abs());
                        sb_peak_r = sb_peak_r.max(sb[1].abs());

                        let mixed_l = mic[0] + sb[0] + lb[0];
                        let mixed_r = mic[1] + sb[1] + lb[1];
                        let ([lim_l, lim_r], limited) = limiter.process_stereo(mixed_l, mixed_r);
                        any_limited |= limited;

                        bus_peak_l = bus_peak_l.max(lim_l.abs());
                        bus_peak_r = bus_peak_r.max(lim_r.abs());

                        if frame.len() > 1 {
                            frame[0] = lim_l;
                            frame[1] = lim_r;
                        } else if !frame.is_empty() {
                            frame[0] = 0.5 * (lim_l + lim_r);
                        }
                    }

                    AtomicAudioParams::store_f32(&p.sb_peak_l, sb_peak_l);
                    AtomicAudioParams::store_f32(&p.sb_peak_r, sb_peak_r);
                    AtomicAudioParams::store_f32(&p.vbus_peak_l, bus_peak_l);
                    AtomicAudioParams::store_f32(&p.vbus_peak_r, bus_peak_r);
                    p.limiter_active.store(any_limited, Ordering::Relaxed);

                    if let Ok(mut prog) = progress_ref.try_lock() {
                        *prog = soundboard.collect_active_progress();
                    }
                },
                |err| eprintln!("WASAPI Virtual Bus Output Error: {}", err),
                None,
            )
            .ok()
        });

    // 3. Headphone Monitor Bus 2 Stream (Native Headphone Sample Rate -> Crystal Clear Soundboard Hear)
    let monitor_stream = if target_mon_name != target_virt_name {
        host.output_devices()
            .ok()
            .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(target_mon_name)))
            .and_then(|dev| {
                let mut mon_soundboard = PolyphonicSoundboard::new(mon_garbage_tx);
                let mut mon_limiter = SoftKneeLimiter::new();
                let p = params.clone();
                let cfg = resolve_native_output_config(&dev);
                let out_channels = cfg.channels as usize;
                let step_ratio = TARGET_SAMPLE_RATE as f64 / cfg.sample_rate.0.max(1) as f64;
                let mut phase_acc = 0.0_f64;
                let mut prev_sb = [0.0_f32, 0.0_f32];
                let mut curr_sb = mon_soundboard.mix_frame();

                dev.build_output_stream(
                    &cfg,
                    move |output: &mut [f32], _| {
                        while let Some(cmd) = mon_cmd_rx.try_pop() {
                            mon_soundboard.handle_command(cmd);
                        }

                        // Prevent accumulated latency drift (>32ms) on Headphone Monitor output
                        while mic_bus2_rx.occupied_len() > 1536 {
                            let _ = mic_bus2_rx.try_pop();
                        }

                        let mon_gain = AtomicAudioParams::load_f32(&p.monitor_gain_linear);
                        let mon_muted = p.monitor_muted.load(Ordering::Relaxed);
                        let hear_myself = p.hear_myself.load(Ordering::Relaxed);
                        let monitor_sb = p.monitor_soundboard.load(Ordering::Relaxed);
                        let sb_gain = AtomicAudioParams::load_f32(&p.soundboard_gain_linear);
                        let sb_muted = p.soundboard_muted.load(Ordering::Relaxed);

                        let mut peak_l = 0.0_f32;
                        let mut peak_r = 0.0_f32;

                        for frame in output.chunks_mut(out_channels) {
                            while phase_acc >= 1.0 {
                                prev_sb = curr_sb;
                                curr_sb = mon_soundboard.mix_frame();
                                phase_acc -= 1.0;
                            }
                            let t = phase_acc as f32;
                            let mut sb = [
                                prev_sb[0] + (curr_sb[0] - prev_sb[0]) * t,
                                prev_sb[1] + (curr_sb[1] - prev_sb[1]) * t,
                            ];
                            phase_acc += step_ratio;

                            let mic = mic_bus2_rx.try_pop().unwrap_or([0.0, 0.0]);
                            if sb_muted || !monitor_sb {
                                sb = [0.0, 0.0];
                            } else {
                                sb[0] *= sb_gain;
                                sb[1] *= sb_gain;
                            }

                            let (raw_l, raw_r) = if mon_muted {
                                (0.0, 0.0)
                            } else {
                                let m_l = if hear_myself { mic[0] } else { 0.0 };
                                let m_r = if hear_myself { mic[1] } else { 0.0 };
                                ((m_l + sb[0]) * mon_gain, (m_r + sb[1]) * mon_gain)
                            };

                            let ([out_l, out_r], _) = mon_limiter.process_stereo(raw_l, raw_r);

                            peak_l = peak_l.max(out_l.abs());
                            peak_r = peak_r.max(out_r.abs());

                            if frame.len() > 1 {
                                frame[0] = out_l;
                                frame[1] = out_r;
                            } else if !frame.is_empty() {
                                frame[0] = 0.5 * (out_l + out_r);
                            }
                        }

                        AtomicAudioParams::store_f32(&p.mon_peak_l, peak_l);
                        AtomicAudioParams::store_f32(&p.mon_peak_r, peak_r);
                    },
                    |err| eprintln!("WASAPI Monitor Output Error: {}", err),
                    None,
                )
                .ok()
            })
    } else {
        None
    };

    if let Some(ref s) = virtual_stream {
        let _ = s.play();
    }
    if let Some(ref s) = monitor_stream {
        let _ = s.play();
    }
    if let Some(ref s) = input_stream {
        let _ = s.play();
    }

    ActiveStreams {
        _input_stream: input_stream,
        _virtual_bus_stream: virtual_stream,
        _monitor_bus_stream: monitor_stream,
        loopback_stop,
    }
}

fn resolve_native_input_config(dev: &cpal::Device) -> StreamConfig {
    if let Ok(def) = dev.default_input_config() {
        return StreamConfig {
            channels: def.channels().clamp(1, 2),
            sample_rate: def.sample_rate(),
            buffer_size: BufferSize::Default,
        };
    }
    StreamConfig {
        channels: 2,
        sample_rate: SampleRate(TARGET_SAMPLE_RATE),
        buffer_size: BufferSize::Default,
    }
}

fn resolve_native_output_config(dev: &cpal::Device) -> StreamConfig {
    if let Ok(def) = dev.default_output_config() {
        return StreamConfig {
            channels: def.channels().clamp(1, 2),
            sample_rate: def.sample_rate(),
            buffer_size: BufferSize::Default,
        };
    }
    StreamConfig {
        channels: 2,
        sample_rate: SampleRate(TARGET_SAMPLE_RATE),
        buffer_size: BufferSize::Default,
    }
}

/// Enumerates visible running desktop applications (Chrome, Edge, Spotify, Discord, Games, etc.)
fn enumerate_running_apps() -> Vec<RunningAppInfo> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
            IsWindowVisible,
        };

        let mut proc_names: HashMap<u32, String> = HashMap::new();
        unsafe {
            if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
                let mut entry = PROCESSENTRY32W {
                    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };
                if Process32FirstW(snap, &mut entry).is_ok() {
                    loop {
                        let len = entry
                            .szExeFile
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(entry.szExeFile.len());
                        let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
                        proc_names.insert(entry.th32ProcessID, exe);
                        if Process32NextW(snap, &mut entry).is_err() {
                            break;
                        }
                    }
                }
                let _ = windows::Win32::Foundation::CloseHandle(snap);
            }
        }

        struct EnumCtx {
            self_pid: u32,
            proc_names: HashMap<u32, String>,
            results: HashMap<u32, RunningAppInfo>,
        }

        unsafe extern "system" fn enum_win_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam.0 as *mut EnumCtx);
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let title_len = GetWindowTextLengthW(hwnd);
            if title_len <= 0 {
                return BOOL(1);
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == ctx.self_pid || ctx.results.contains_key(&pid) {
                return BOOL(1);
            }
            let exe = match ctx.proc_names.get(&pid) {
                Some(n) => n.clone(),
                None => return BOOL(1),
            };
            let lower = exe.to_lowercase();
            if matches!(
                lower.as_str(),
                "explorer.exe"
                    | "applicationframehost.exe"
                    | "textinputhost.exe"
                    | "shellexperiencehost.exe"
                    | "systemsettings.exe"
            ) {
                return BOOL(1);
            }

            let mut buf = vec![0u16; (title_len + 1) as usize];
            let copied = GetWindowTextW(hwnd, &mut buf);
            let raw_title = String::from_utf16_lossy(&buf[..copied as usize]);
            let clean_title: String = raw_title.chars().take(34).collect();
            let icon_data_url = extract_app_icon_data_url(hwnd, pid);

            ctx.results.insert(
                pid,
                RunningAppInfo {
                    pid,
                    name: exe,
                    title: clean_title,
                    icon_data_url,
                },
            );
            BOOL(1)
        }

        let mut ctx = EnumCtx {
            self_pid: std::process::id(),
            proc_names,
            results: HashMap::new(),
        };

        unsafe {
            let _ = EnumWindows(Some(enum_win_cb), LPARAM(&mut ctx as *mut _ as isize));
        }

        let mut list: Vec<RunningAppInfo> = ctx.results.into_values().collect();
        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        list
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
fn extract_app_icon_data_url(
    hwnd: windows::Win32::Foundation::HWND,
    pid: u32,
) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, BITMAPINFO, BITMAPINFOHEADER,
        BI_RGB, DIB_RGB_COLORS, RGBQUAD,
    };
    use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetClassLongPtrW, GetIconInfo, SendMessageTimeoutW, GCLP_HICON,
        GCLP_HICONSM, HICON, ICONINFO, ICON_BIG, ICON_SMALL2, SMTO_ABORTIFHUNG, WM_GETICON,
    };

    unsafe {
        let mut hicon = HICON::default();
        let mut owned_icon = false;

        for icon_type in [ICON_BIG, ICON_SMALL2] {
            let mut result_ptr: usize = 0;
            let ok = SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                windows::Win32::Foundation::WPARAM(icon_type as usize),
                windows::Win32::Foundation::LPARAM(0),
                SMTO_ABORTIFHUNG,
                40,
                Some(&mut result_ptr),
            );
            if ok.0 != 0 && result_ptr != 0 {
                hicon = HICON(result_ptr as *mut _);
                break;
            }
        }

        if hicon.0.is_null() {
            let class_icon = GetClassLongPtrW(hwnd, GCLP_HICON);
            if class_icon != 0 {
                hicon = HICON(class_icon as *mut _);
            } else {
                let class_sm = GetClassLongPtrW(hwnd, GCLP_HICONSM);
                if class_sm != 0 {
                    hicon = HICON(class_sm as *mut _);
                }
            }
        }

        if hicon.0.is_null() {
            if let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut path_buf = [0u16; 512];
                let mut len = path_buf.len() as u32;
                if QueryFullProcessImageNameW(
                    hproc,
                    PROCESS_NAME_WIN32,
                    PWSTR(path_buf.as_mut_ptr()),
                    &mut len,
                )
                .is_ok()
                {
                    let mut sfi = SHFILEINFOW::default();
                    let res = SHGetFileInfoW(
                        windows::core::PCWSTR(path_buf.as_ptr()),
                        FILE_FLAGS_AND_ATTRIBUTES(0),
                        Some(&mut sfi),
                        std::mem::size_of::<SHFILEINFOW>() as u32,
                        SHGFI_ICON | SHGFI_LARGEICON,
                    );
                    if res != 0 && !sfi.hIcon.0.is_null() {
                        hicon = sfi.hIcon;
                        owned_icon = true;
                    }
                }
                let _ = windows::Win32::Foundation::CloseHandle(hproc);
            }
        }

        if hicon.0.is_null() {
            return None;
        }

        let mut icon_info = ICONINFO::default();
        if GetIconInfo(hicon, &mut icon_info).is_err() {
            if owned_icon {
                let _ = DestroyIcon(hicon);
            }
            return None;
        }

        let size = 24u32;
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            bmiColors: [RGBQUAD::default(); 1],
        };

        let mut bgra = vec![0u8; (size * size * 4) as usize];
        let hdc = CreateCompatibleDC(None);
        let copied_lines = if !icon_info.hbmColor.0.is_null() {
            GetDIBits(
                hdc,
                icon_info.hbmColor,
                0,
                size,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        let _ = DeleteDC(hdc);

        if !icon_info.hbmColor.0.is_null() {
            let _ = DeleteObject(icon_info.hbmColor);
        }
        if !icon_info.hbmMask.0.is_null() {
            let _ = DeleteObject(icon_info.hbmMask);
        }
        if owned_icon {
            let _ = DestroyIcon(hicon);
        }

        if copied_lines == 0 {
            return None;
        }

        let has_alpha = bgra.chunks_exact(4).any(|px| px[3] > 0);
        let mut raw_scanlines = Vec::with_capacity((size * (1 + size * 4)) as usize);
        for row in 0..size as usize {
            raw_scanlines.push(0);
            for col in 0..size as usize {
                let idx = (row * size as usize + col) * 4;
                let b = bgra[idx];
                let g = bgra[idx + 1];
                let r = bgra[idx + 2];
                let a = if has_alpha {
                    bgra[idx + 3]
                } else if r != 0 || g != 0 || b != 0 {
                    255
                } else {
                    0
                };
                raw_scanlines.extend_from_slice(&[r, g, b, a]);
            }
        }

        let png_bytes = encode_icon_rgba_png(size, size, &raw_scanlines);
        Some(format!("data:image/png;base64,{}", encode_base64(&png_bytes)))
    }
}

#[cfg(windows)]
fn encode_icon_rgba_png(width: u32, height: u32, raw_scanlines: &[u8]) -> Vec<u8> {
    fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(tag);
        out.extend_from_slice(data);
        let mut crc: u32 = 0xFFFF_FFFF;
        for &b in tag.iter().chain(data.iter()) {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if (crc & 1) != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        out.extend_from_slice(&(!crc).to_be_bytes());
    }

    let mut png = Vec::with_capacity(raw_scanlines.len() + 96);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    write_chunk(&mut png, b"IHDR", &ihdr);

    let mut zlib = Vec::with_capacity(raw_scanlines.len() + 16);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let len = raw_scanlines.len() as u16;
    zlib.push(1);
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(raw_scanlines);

    let (mut a, mut b) = (1u32, 0u32);
    for &byte in raw_scanlines {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());

    write_chunk(&mut png, b"IDAT", &zlib);
    write_chunk(&mut png, b"IEND", &[]);
    png
}

#[cfg(windows)]
fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Captures isolated audio from a single target Windows process using WASAPI Process Loopback.
fn spawn_process_loopback_capture(
    target_pid: u32,
    params: Arc<AtomicAudioParams>,
    mut lb_tx: HeapProd<[f32; 2]>,
    stop_flag: Arc<AtomicBool>,
) {
    #[cfg(windows)]
    std::thread::spawn(move || unsafe {
        use std::ffi::c_void;
        use std::sync::atomic::AtomicUsize;
        use windows::core::{IUnknown, Interface, GUID, HRESULT};
        use windows::Win32::Media::Audio::{
            ActivateAudioInterfaceAsync, IActivateAudioInterfaceCompletionHandler,
            IAudioCaptureClient, IAudioClient, AUDIOCLIENT_ACTIVATION_PARAMS,
            AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
        };
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, BLOB, COINIT_MULTITHREADED,
        };

        const IID_IAGILE_OBJECT: GUID = GUID::from_u128(0x94ea2b94_e9cc_49e0_c0ff_ee64ca8f5b90);

        #[repr(C)]
        struct RawPropVariant {
            vt: u16,
            reserved1: u16,
            reserved2: u16,
            reserved3: u16,
            blob: BLOB,
        }

        #[repr(C)]
        struct HandlerVtbl {
            query_interface:
                unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
            add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
            release: unsafe extern "system" fn(*mut c_void) -> u32,
            activate_completed:
                unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
        }

        #[repr(C)]
        struct RawCompletionHandler {
            vtbl: *const HandlerVtbl,
            ref_count: AtomicUsize,
            tx: mpsc::Sender<()>,
        }

        unsafe extern "system" fn qi(
            this: *mut c_void,
            riid: *const GUID,
            ppv: *mut *mut c_void,
        ) -> HRESULT {
            if ppv.is_null() {
                return HRESULT(-2147467261);
            }
            let iid = *riid;
            if iid == IUnknown::IID
                || iid == IActivateAudioInterfaceCompletionHandler::IID
                || iid == IID_IAGILE_OBJECT
            {
                *ppv = this;
                add_ref(this);
                HRESULT(0)
            } else {
                *ppv = std::ptr::null_mut();
                HRESULT(-2147467262)
            }
        }

        unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
            let obj = &*(this as *const RawCompletionHandler);
            (obj.ref_count.fetch_add(1, Ordering::Relaxed) + 1) as u32
        }

        unsafe extern "system" fn release(this: *mut c_void) -> u32 {
            let obj = &*(this as *const RawCompletionHandler);
            let prev = obj.ref_count.fetch_sub(1, Ordering::Release);
            if prev == 1 {
                std::sync::atomic::fence(Ordering::Acquire);
                drop(Box::from_raw(this as *mut RawCompletionHandler));
                0
            } else {
                (prev - 1) as u32
            }
        }

        unsafe extern "system" fn activate_completed(
            this: *mut c_void,
            _op: *mut c_void,
        ) -> HRESULT {
            let obj = &*(this as *const RawCompletionHandler);
            let _ = obj.tx.send(());
            HRESULT(0)
        }

        static HANDLER_VTBL: HandlerVtbl = HandlerVtbl {
            query_interface: qi,
            add_ref,
            release,
            activate_completed,
        };

        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

        let (done_tx, done_rx) = mpsc::channel::<()>();
        let raw_handler = Box::into_raw(Box::new(RawCompletionHandler {
            vtbl: &HANDLER_VTBL,
            ref_count: AtomicUsize::new(1),
            tx: done_tx,
        }));
        let handler = IActivateAudioInterfaceCompletionHandler::from_raw(raw_handler as *mut c_void);

        let mut act_params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: target_pid,
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                },
            },
        };

        let prop = RawPropVariant {
            vt: 65,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            blob: BLOB {
                cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                pBlobData: &mut act_params as *mut _ as *mut u8,
            },
        };

        let op_res = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&prop as *const _ as *const _),
            &handler,
        );

        let Ok(op) = op_res else {
            CoUninitialize();
            return;
        };

        if done_rx
            .recv_timeout(std::time::Duration::from_secs(3))
            .is_err()
        {
            CoUninitialize();
            return;
        }

        let mut hr = HRESULT(0);
        let mut unk: Option<IUnknown> = None;
        if op.GetActivateResult(&mut hr, &mut unk).is_err() || hr.is_err() {
            CoUninitialize();
            return;
        }

        let Some(client) = unk.and_then(|u| u.cast::<IAudioClient>().ok()) else {
            CoUninitialize();
            return;
        };

        let wfx = WAVEFORMATEX {
            wFormatTag: 3,
            nChannels: 2,
            nSamplesPerSec: TARGET_SAMPLE_RATE,
            nAvgBytesPerSec: TARGET_SAMPLE_RATE * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };

        if client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                200_000,
                0,
                &wfx,
                None,
            )
            .is_err()
        {
            CoUninitialize();
            return;
        }

        let Ok(capture) = client.GetService::<IAudioCaptureClient>() else {
            CoUninitialize();
            return;
        };

        if client.Start().is_err() {
            CoUninitialize();
            return;
        }

        while !stop_flag.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(5));
            let lb_gain = AtomicAudioParams::load_f32(&params.loopback_gain_linear);
            let muted = params.loopback_muted.load(Ordering::Relaxed);
            let mut peak_l = 0.0_f32;
            let mut peak_r = 0.0_f32;

            while let Ok(pkt_frames) = capture.GetNextPacketSize() {
                if pkt_frames == 0 {
                    break;
                }
                let mut data_ptr = std::ptr::null_mut();
                let mut num_frames = 0u32;
                let mut flags = 0u32;
                if capture
                    .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                    .is_ok()
                {
                    if !data_ptr.is_null() && num_frames > 0 {
                        let is_silent = (flags & 0x2) != 0;
                        let samples = std::slice::from_raw_parts(
                            data_ptr as *const f32,
                            (num_frames * 2) as usize,
                        );
                        for pair in samples.chunks_exact(2) {
                            let (l, r) = if is_silent || muted {
                                (0.0, 0.0)
                            } else {
                                (pair[0] * lb_gain, pair[1] * lb_gain)
                            };
                            peak_l = peak_l.max(l.abs());
                            peak_r = peak_r.max(r.abs());
                            let _ = lb_tx.try_push([l, r]);
                        }
                    }
                    let _ = capture.ReleaseBuffer(num_frames);
                } else {
                    break;
                }
            }

            AtomicAudioParams::store_f32(&params.lb_peak_l, peak_l);
            AtomicAudioParams::store_f32(&params.lb_peak_r, peak_r);
        }

        let _ = client.Stop();
        CoUninitialize();
    });
}