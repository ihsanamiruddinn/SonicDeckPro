// File: SonicDeckPro/src-tauri/src/audio/soundboard.rs

use anyhow::{anyhow, Context, Result};
use ringbuf::traits::Producer;
use ringbuf::HeapProd;
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};
use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::{db_to_linear, MAX_POLYPHONY, TARGET_SAMPLE_RATE};

/// Immutable pre-decoded 48kHz stereo f32 PCM clip stored in RAM
pub struct SoundClip {
    pub frames: Vec<[f32; 2]>,
    pub duration_sec: f32,
    pub waveform_peaks: Vec<f32>,
}

/// Lock-free commands dispatched from UI/Hotkeys to the Audio Thread
#[derive(Clone)]
pub enum AudioCommand {
    TriggerPad {
        slot: usize,
        clip: Arc<SoundClip>,
        gain_db: f32,
        loop_enabled: bool,
        trim_start: f32,
        trim_end: f32,
        single_cut: bool,
    },
    SetPadGain {
        slot: usize,
        gain_db: f32,
    },
    StopPad {
        slot: usize,
    },
    StopAll,
}

#[derive(Default)]
struct ActiveVoice {
    active: bool,
    slot: usize,
    clip: Option<Arc<SoundClip>>,
    cursor: usize,
    start_frame: usize,
    end_frame: usize,
    gain_linear: f32,
    loop_enabled: bool,
    fading_out: bool,
    fade_gain: f32,
    age: u64,
}

/// Zero-allocation polyphonic mixer running inside the real-time audio callback
pub struct PolyphonicSoundboard {
    voices: [ActiveVoice; MAX_POLYPHONY],
    garbage_tx: HeapProd<Arc<SoundClip>>,
    trigger_counter: u64,
}

impl PolyphonicSoundboard {
    pub fn new(garbage_tx: HeapProd<Arc<SoundClip>>) -> Self {
        Self {
            voices: std::array::from_fn(|_| ActiveVoice::default()),
            garbage_tx,
            trigger_counter: 0,
        }
    }

    pub fn handle_command(&mut self, cmd: AudioCommand) {
        match cmd {
            AudioCommand::TriggerPad {
                slot,
                clip,
                gain_db,
                loop_enabled,
                trim_start,
                trim_end,
                single_cut,
            } => {
                if single_cut {
                    for v in &mut self.voices {
                        if v.active {
                            v.fading_out = true;
                        }
                    }
                }

                let total_frames = clip.frames.len();
                if total_frames == 0 {
                    let _ = self.garbage_tx.try_push(clip);
                    return;
                }

                let start_frame = ((trim_start.clamp(0.0, 0.99) * total_frames as f32) as usize)
                    .min(total_frames - 1);
                let end_frame = ((trim_end.clamp(0.01, 1.0) * total_frames as f32) as usize)
                    .max(start_frame + 1)
                    .min(total_frames);

                let target_idx = self
                    .voices
                    .iter()
                    .position(|v| !v.active)
                    .unwrap_or_else(|| {
                        self.voices
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, v)| v.age)
                            .map(|(idx, _)| idx)
                            .unwrap_or(0)
                    });

                if let Some(old_clip) = self.voices[target_idx].clip.take() {
                    let _ = self.garbage_tx.try_push(old_clip);
                }

                self.trigger_counter += 1;
                self.voices[target_idx] = ActiveVoice {
                    active: true,
                    slot,
                    clip: Some(clip),
                    cursor: start_frame,
                    start_frame,
                    end_frame,
                    gain_linear: db_to_linear(gain_db),
                    loop_enabled,
                    fading_out: false,
                    fade_gain: 1.0,
                    age: self.trigger_counter,
                };
            }

            AudioCommand::SetPadGain { slot, gain_db } => {
                let linear = db_to_linear(gain_db);
                for v in &mut self.voices {
                    if v.active && v.slot == slot {
                        v.gain_linear = linear;
                    }
                }
            }

            AudioCommand::StopPad { slot } => {
                for v in &mut self.voices {
                    if v.active && v.slot == slot {
                        v.fading_out = true;
                    }
                }
            }

            AudioCommand::StopAll => {
                for v in &mut self.voices {
                    if v.active {
                        v.fading_out = true;
                    }
                }
            }
        }
    }

    #[inline(always)]
    pub fn mix_frame(&mut self) -> [f32; 2] {
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;
        const FADE_STEP: f32 = 1.0 / 1440.0;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }

            let mut finished = false;
            if let Some(ref clip) = v.clip {
                if v.cursor < v.end_frame && v.cursor < clip.frames.len() {
                    let frame = clip.frames[v.cursor];
                    let g = v.gain_linear * v.fade_gain;
                    sum_l += frame[0] * g;
                    sum_r += frame[1] * g;
                    v.cursor += 1;
                }

                if v.cursor >= v.end_frame {
                    if v.loop_enabled && !v.fading_out {
                        v.cursor = v.start_frame;
                    } else {
                        finished = true;
                    }
                }
            } else {
                finished = true;
            }

            if v.fading_out {
                v.fade_gain -= FADE_STEP;
                if v.fade_gain <= 0.0 {
                    finished = true;
                }
            }

            if finished {
                v.active = false;
                if let Some(old_clip) = v.clip.take() {
                    let _ = self.garbage_tx.try_push(old_clip);
                }
            }
        }

        [sum_l, sum_r]
    }

    pub fn collect_active_progress(&self) -> Vec<(usize, f32)> {
        let mut out = Vec::with_capacity(MAX_POLYPHONY);
        for v in &self.voices {
            if v.active && !v.fading_out {
                let span = (v.end_frame.saturating_sub(v.start_frame)).max(1) as f32;
                let pos = (v.cursor.saturating_sub(v.start_frame)) as f32;
                out.push((v.slot, (pos / span).clamp(0.0, 1.0)));
            }
        }
        out
    }
}

/// Decodes ANY audio/video file (MP3, WAV, OGG, FLAC, M4A, AAC, WMA, MP4, WebM)
/// using Symphonia first and automatically falling back to Windows Media Foundation.
pub fn decode_and_resample_audio(path_str: &str) -> Result<SoundClip> {
    let clean_path = path_str.trim().trim_matches('"');
    if !Path::new(clean_path).exists() {
        return Err(anyhow!("File audio tidak ditemukan: {}", clean_path));
    }

    if let Ok(clip) = decode_via_symphonia(clean_path) {
        return Ok(clip);
    }

    #[cfg(windows)]
    {
        return decode_via_windows_media_foundation(clean_path);
    }

    #[cfg(not(windows))]
    {
        Err(anyhow!("Format audio tidak didukung: {}", clean_path))
    }
}

fn decode_via_symphonia(path_str: &str) -> Result<SoundClip> {
    let path = Path::new(path_str);
    let file = File::open(path).with_context(|| format!("Cannot open audio file: {}", path_str))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .context("Symphonia probe failed")?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| anyhow!("No valid audio track found"))?;
    let track_id = track.id;
    let src_sample_rate = track
        .codec_params
        .sample_rate
        .unwrap_or(TARGET_SAMPLE_RATE);
    let src_channels = track
        .codec_params
        .channels
        .map(|c| c.count())
        .unwrap_or(2)
        .max(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("Symphonia decoder init failed")?;

    let mut left_channel: Vec<f32> = Vec::new();
    let mut right_channel: Vec<f32> = Vec::new();

    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }
        if let Ok(decoded) = decoder.decode(&packet) {
            let spec = *decoded.spec();
            let duration = decoded.capacity() as u64;
            let mut sample_buf = SampleBuffer::<f32>::new(duration, spec);
            sample_buf.copy_interleaved_ref(decoded);
            let samples = sample_buf.samples();

            for frame in samples.chunks(src_channels) {
                let l = frame[0];
                let r = if src_channels > 1 { frame[1] } else { l };
                left_channel.push(l);
                right_channel.push(r);
            }
        }
    }

    if left_channel.is_empty() {
        return Err(anyhow!("Decoded audio file contains zero samples"));
    }

    build_sound_clip_from_channels(left_channel, right_channel, src_sample_rate)
}

#[cfg(windows)]
fn decode_via_windows_media_foundation(path_str: &str) -> Result<SoundClip> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Media::Audio::WAVEFORMATEX;
    use windows::Win32::Media::MediaFoundation::{
        IMFMediaType, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio,
        MFAudioFormat_Float, MFShutdown, MFStartup, MF_MT_AUDIO_BITS_PER_SAMPLE,
        MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE,
        MF_MT_SUBTYPE, MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_VERSION, MFSTARTUP_NOSOCKET,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)
            .map_err(|e| anyhow!("MFStartup gagal: {}", e))?;

        let result = (|| -> Result<SoundClip> {
            let url = HSTRING::from(path_str);
            let reader = MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()), None)
                .map_err(|e| anyhow!("Windows Media Foundation tidak bisa membuka file: {}", e))?;

            let out_type: IMFMediaType = MFCreateMediaType()?;
            out_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            out_type.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            out_type.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
            out_type.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, TARGET_SAMPLE_RATE)?;
            out_type.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 32)?;

            reader
                .SetCurrentMediaType(
                    MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,
                    None,
                    &out_type,
                )
                .map_err(|e| anyhow!("Gagal mengonversi format ke 48kHz PCM: {}", e))?;

            let actual_type =
                reader.GetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32)?;
            let actual_rate = actual_type
                .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
                .unwrap_or(TARGET_SAMPLE_RATE);
            let actual_channels = actual_type
                .GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)
                .unwrap_or(2)
                .max(1) as usize;

            let _ = std::mem::size_of::<WAVEFORMATEX>();

            let mut left_channel: Vec<f32> = Vec::new();
            let mut right_channel: Vec<f32> = Vec::new();

            loop {
                let mut stream_index = 0u32;
                let mut flags = 0u32;
                let mut timestamp = 0i64;
                let mut sample_opt = None;

                reader.ReadSample(
                    MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,
                    0,
                    Some(&mut stream_index),
                    Some(&mut flags),
                    Some(&mut timestamp),
                    Some(&mut sample_opt),
                )?;

                // MF_SOURCE_READERF_ENDOFSTREAM = 0x2
                if (flags & 0x2) != 0 {
                    break;
                }

                if let Some(sample) = sample_opt {
                    let buffer = sample.ConvertToContiguousBuffer()?;
                    let mut ptr = std::ptr::null_mut();
                    let mut max_len = 0u32;
                    let mut cur_len = 0u32;
                    buffer.Lock(&mut ptr, Some(&mut max_len), Some(&mut cur_len))?;

                    if !ptr.is_null() && cur_len >= 4 {
                        let float_count = (cur_len as usize) / 4;
                        let floats = std::slice::from_raw_parts(ptr as *const f32, float_count);
                        for frame in floats.chunks(actual_channels) {
                            let l = frame[0];
                            let r = if actual_channels > 1 { frame[1] } else { l };
                            left_channel.push(l);
                            right_channel.push(r);
                        }
                    }
                    let _ = buffer.Unlock();
                }
            }

            if left_channel.is_empty() {
                return Err(anyhow!("File audio kosong atau tidak memiliki trek suara."));
            }

            build_sound_clip_from_channels(left_channel, right_channel, actual_rate)
        })();

        let _ = MFShutdown();
        CoUninitialize();
        result
    }
}

fn build_sound_clip_from_channels(
    left_channel: Vec<f32>,
    right_channel: Vec<f32>,
    src_sample_rate: u32,
) -> Result<SoundClip> {
    let (final_l, final_r) = if src_sample_rate != TARGET_SAMPLE_RATE {
        let params = SincInterpolationParameters {
            sinc_len: 128,
            f_cutoff: 0.95,
            interpolation: SincInterpolationType::Linear,
            oversampling_factor: 128,
            window: WindowFunction::BlackmanHarris2,
        };
        let chunk_size = 1024;
        let mut resampler = SincFixedIn::<f32>::new(
            TARGET_SAMPLE_RATE as f64 / src_sample_rate as f64,
            2.0,
            params,
            chunk_size,
            2,
        )?;

        let mut out_l = Vec::new();
        let mut out_r = Vec::new();
        let mut pos = 0;

        while pos < left_channel.len() {
            let end = (pos + chunk_size).min(left_channel.len());
            let mut chunk_l = left_channel[pos..end].to_vec();
            let mut chunk_r = right_channel[pos..end].to_vec();
            if chunk_l.len() < chunk_size {
                chunk_l.resize(chunk_size, 0.0);
                chunk_r.resize(chunk_size, 0.0);
            }
            let resampled = resampler.process(&[chunk_l, chunk_r], None)?;
            out_l.extend_from_slice(&resampled[0]);
            out_r.extend_from_slice(&resampled[1]);
            pos += chunk_size;
        }
        (out_l, out_r)
    } else {
        (left_channel, right_channel)
    };

    let frames: Vec<[f32; 2]> = final_l
        .into_iter()
        .zip(final_r.into_iter())
        .map(|(l, r)| [l, r])
        .collect();

    let duration_sec = frames.len() as f32 / TARGET_SAMPLE_RATE as f32;
    let waveform_peaks = compute_waveform_peaks(&frames, 32);

    Ok(SoundClip {
        frames,
        duration_sec,
        waveform_peaks,
    })
}

fn compute_waveform_peaks(frames: &[[f32; 2]], num_bins: usize) -> Vec<f32> {
    if frames.is_empty() {
        return vec![0.1; num_bins];
    }
    let step = (frames.len() / num_bins).max(1);
    (0..num_bins)
        .map(|bin| {
            let start = bin * step;
            let end = (start + step).min(frames.len());
            frames[start..end]
                .iter()
                .fold(0.0_f32, |acc, f| acc.max(f[0].abs().max(f[1].abs())))
                .clamp(0.08, 1.0)
        })
        .collect()
}