// File: SonicDeckPro/src-tauri/src/audio/mod.rs

pub mod dsp;
pub mod engine;
pub mod soundboard;

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

pub const TARGET_SAMPLE_RATE: u32 = 48_000;
pub const TARGET_BUFFER_FRAMES: u32 = 256;
pub const MAX_SOUNDBOARD_SLOTS: usize = 16;
pub const MAX_POLYPHONY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoicePresetId {
    Clean = 0,
    DeepBass = 1,
    Chipmunk = 2,
    WalkieTalkie = 3,
    CaveEcho = 4,
    Robot = 5,
    Female = 6,
}

impl VoicePresetId {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::DeepBass,
            2 => Self::Chipmunk,
            3 => Self::WalkieTalkie,
            4 => Self::CaveEcho,
            5 => Self::Robot,
            6 => Self::Female,
            _ => Self::Clean,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceFxConfig {
    pub preset: VoicePresetId,
    pub fx_enabled: bool,
    pub pitch_semitones: f32,
    pub formant_shift: f32,
    pub gate_threshold_db: f32,
    pub high_pass_hz: f32,
    pub mix_wet: f32,
    pub effect_intensity: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackMode {
    Overlap = 0,
    Single = 1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MixerConfig {
    pub mic_gain_db: f32,
    pub soundboard_gain_db: f32,
    pub loopback_gain_db: f32,
    pub monitor_gain_db: f32,
    pub mic_muted: bool,
    pub soundboard_muted: bool,
    pub loopback_muted: bool,
    pub monitor_muted: bool,
    pub hear_myself: bool,
    pub monitor_soundboard: bool,
    pub playback_mode: PlaybackMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPad {
    pub slot: usize,
    pub name: String,
    pub file_path: Option<String>,
    pub icon: String,
    pub color: String,
    pub gain_db: f32,
    pub loop_enabled: bool,
    pub trim_start: f32,
    pub trim_end: f32,
    pub hotkey: Option<String>,
    pub duration_sec: f32,
    pub waveform_peaks: Vec<f32>,
}

/// Atomic lock-free parameter block shared between UI thread and Real-Time Audio threads.
pub struct AtomicAudioParams {
    pub mic_gain_linear: AtomicU32,
    pub soundboard_gain_linear: AtomicU32,
    pub loopback_gain_linear: AtomicU32,
    pub monitor_gain_linear: AtomicU32,
    pub mic_muted: AtomicBool,
    pub soundboard_muted: AtomicBool,
    pub loopback_muted: AtomicBool,
    pub monitor_muted: AtomicBool,
    pub hear_myself: AtomicBool,
    pub monitor_soundboard: AtomicBool,
    pub single_cut_mode: AtomicBool,

    pub preset_id: AtomicU8,
    pub fx_enabled: AtomicBool,
    pub pitch_semitones: AtomicU32,
    pub formant_shift: AtomicU32,
    pub gate_threshold_db: AtomicU32,
    pub mix_wet: AtomicU32,
    pub effect_intensity: AtomicU32,

    // Real-time Telemetry Atomics (written by audio callback, read at 60Hz by UI emitter)
    pub mic_peak_l: AtomicU32,
    pub mic_peak_r: AtomicU32,
    pub sb_peak_l: AtomicU32,
    pub sb_peak_r: AtomicU32,
    pub lb_peak_l: AtomicU32,
    pub lb_peak_r: AtomicU32,
    pub vbus_peak_l: AtomicU32,
    pub vbus_peak_r: AtomicU32,
    pub mon_peak_l: AtomicU32,
    pub mon_peak_r: AtomicU32,
    pub gate_open: AtomicBool,
    pub limiter_active: AtomicBool,
}

impl Default for AtomicAudioParams {
    fn default() -> Self {
        Self {
            mic_gain_linear: AtomicU32::new(1.0_f32.to_bits()),
            soundboard_gain_linear: AtomicU32::new(db_to_linear(-2.0).to_bits()),
            loopback_gain_linear: AtomicU32::new(db_to_linear(-3.0).to_bits()),
            monitor_gain_linear: AtomicU32::new(1.0_f32.to_bits()),
            mic_muted: AtomicBool::new(false),
            soundboard_muted: AtomicBool::new(false),
            loopback_muted: AtomicBool::new(false),
            monitor_muted: AtomicBool::new(false),
            hear_myself: AtomicBool::new(false),
            monitor_soundboard: AtomicBool::new(true),
            single_cut_mode: AtomicBool::new(false),

            preset_id: AtomicU8::new(VoicePresetId::Clean as u8),
            fx_enabled: AtomicBool::new(true),
            pitch_semitones: AtomicU32::new(0.0_f32.to_bits()),
            formant_shift: AtomicU32::new(0.0_f32.to_bits()),
            gate_threshold_db: AtomicU32::new((-48.0_f32).to_bits()),
            mix_wet: AtomicU32::new(0.0_f32.to_bits()),
            effect_intensity: AtomicU32::new(0.2_f32.to_bits()),

            mic_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            mic_peak_r: AtomicU32::new(0.0_f32.to_bits()),
            sb_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            sb_peak_r: AtomicU32::new(0.0_f32.to_bits()),
            lb_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            lb_peak_r: AtomicU32::new(0.0_f32.to_bits()),
            vbus_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            vbus_peak_r: AtomicU32::new(0.0_f32.to_bits()),
            mon_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            mon_peak_r: AtomicU32::new(0.0_f32.to_bits()),
            gate_open: AtomicBool::new(false),
            limiter_active: AtomicBool::new(false),
        }
    }
}

impl AtomicAudioParams {
    #[inline(always)]
    pub fn store_f32(target: &AtomicU32, val: f32) {
        target.store(val.to_bits(), Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn load_f32(target: &AtomicU32) -> f32 {
        f32::from_bits(target.load(Ordering::Relaxed))
    }

    pub fn apply_mixer(&self, cfg: &MixerConfig) {
        Self::store_f32(&self.mic_gain_linear, db_to_linear(cfg.mic_gain_db));
        Self::store_f32(
            &self.soundboard_gain_linear,
            db_to_linear(cfg.soundboard_gain_db),
        );
        Self::store_f32(
            &self.loopback_gain_linear,
            db_to_linear(cfg.loopback_gain_db),
        );
        Self::store_f32(&self.monitor_gain_linear, db_to_linear(cfg.monitor_gain_db));
        self.mic_muted.store(cfg.mic_muted, Ordering::Relaxed);
        self.soundboard_muted
            .store(cfg.soundboard_muted, Ordering::Relaxed);
        self.loopback_muted
            .store(cfg.loopback_muted, Ordering::Relaxed);
        self.monitor_muted
            .store(cfg.monitor_muted, Ordering::Relaxed);
        self.hear_myself.store(cfg.hear_myself, Ordering::Relaxed);
        self.monitor_soundboard
            .store(cfg.monitor_soundboard, Ordering::Relaxed);
        self.single_cut_mode
            .store(cfg.playback_mode == PlaybackMode::Single, Ordering::Relaxed);
    }

    pub fn apply_fx(&self, cfg: &VoiceFxConfig) {
        self.preset_id.store(cfg.preset as u8, Ordering::Relaxed);
        self.fx_enabled.store(cfg.fx_enabled, Ordering::Relaxed);
        Self::store_f32(&self.pitch_semitones, cfg.pitch_semitones);
        Self::store_f32(&self.formant_shift, cfg.formant_shift);
        Self::store_f32(&self.gate_threshold_db, cfg.gate_threshold_db);
        Self::store_f32(&self.mix_wet, cfg.mix_wet);
        Self::store_f32(&self.effect_intensity, cfg.effect_intensity);
    }
}

#[inline(always)]
pub fn db_to_linear(db: f32) -> f32 {
    if db <= -60.0 {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

#[inline(always)]
pub fn linear_to_db(lin: f32) -> f32 {
    if lin <= 1e-5 {
        -60.0
    } else {
        (20.0 * lin.log10()).clamp(-60.0, 0.0)
    }
}