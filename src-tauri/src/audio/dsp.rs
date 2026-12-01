// File: SonicDeckPro/src-tauri/src/audio/dsp.rs

use std::f32::consts::PI;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use super::{db_to_linear, AtomicAudioParams, VoicePresetId, TARGET_SAMPLE_RATE};

const FFT_SIZE: usize = 1024;
const FFT_MASK: usize = FFT_SIZE - 1;
const HOP_SIZE: usize = 256; // 5.33ms @ 48kHz (4x overlap)
const NUM_BINS: usize = FFT_SIZE / 2 + 1; // 513 bins
const PITCH_BUF_SIZE: usize = 4096;
const PITCH_BUF_MASK: usize = PITCH_BUF_SIZE - 1;
const WSOLA_GRAIN_LEN: f32 = 1152.0; // Fixed 24ms grain @ 48kHz (smooth female pitch continuity)
const WSOLA_BASE_DELAY: f32 = 48.0;
const WSOLA_SEARCH_RADIUS: usize = 520; // +/- 10.8ms covers full male fundamental period (down to 92Hz)
const ECHO_MAX_SAMPLES: usize = 48_000;

/// Second-order Biquad Filter (Zero-allocation, RT-safe)
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn high_pass(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let w0 = 2.0 * PI * cutoff_hz / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w0) * 0.5) / a0,
            b1: (-(1.0 + cos_w0)) / a0,
            b2: ((1.0 + cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn low_pass(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let w0 = 2.0 * PI * cutoff_hz / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn peaking_eq(sample_rate: f32, center_hz: f32, q: f32, gain_db: f32) -> Self {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * center_hz / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w0) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline(always)]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Fixed-Span WSOLA (Waveform Similarity Overlap-Add) Pitch Shifter
struct PitchSyncShifter {
    buf: [f32; PITCH_BUF_SIZE],
    write_pos: usize,
    phase_a: f32,
    offset_a: f32,
    offset_b: f32,
    cached_semitones: f32,
    cached_rate_delta: f32,
}

impl PitchSyncShifter {
    fn new() -> Box<Self> {
        Box::new(Self {
            buf: [0.0; PITCH_BUF_SIZE],
            write_pos: 0,
            phase_a: 0.0,
            offset_a: 120.0,
            offset_b: 120.0,
            cached_semitones: 0.0,
            cached_rate_delta: 0.0,
        })
    }

    fn find_best_wsola_offset(&self, target_delay: f32, candidate_base_delay: f32) -> f32 {
        let mut best_offset = 120usize;
        let mut best_corr = f32::NEG_INFINITY;

        let mut cand = 0usize;
        while cand <= WSOLA_SEARCH_RADIUS {
            let mut dot = 0.0_f32;
            let mut energy = 1e-6_f32;
            let mut k = 0usize;
            while k < 64 {
                let idx_ref = ((self.write_pos as f32 + PITCH_BUF_SIZE as f32)
                    - (target_delay + k as f32)) as usize
                    & PITCH_BUF_MASK;
                let idx_cand = ((self.write_pos as f32 + PITCH_BUF_SIZE as f32)
                    - (candidate_base_delay + cand as f32 + k as f32)) as usize
                    & PITCH_BUF_MASK;
                let s_ref = self.buf[idx_ref];
                let s_cand = self.buf[idx_cand];
                dot += s_ref * s_cand;
                energy += s_cand * s_cand;
                k += 2;
            }
            let score = dot / energy.sqrt();
            if score > best_corr {
                best_corr = score;
                best_offset = cand;
            }
            cand += 3;
        }

        let start = best_offset.saturating_sub(2);
        let end = (best_offset + 2).min(WSOLA_SEARCH_RADIUS);
        for cand in start..=end {
            let mut dot = 0.0_f32;
            let mut energy = 1e-6_f32;
            let mut k = 0usize;
            while k < 64 {
                let idx_ref = ((self.write_pos as f32 + PITCH_BUF_SIZE as f32)
                    - (target_delay + k as f32)) as usize
                    & PITCH_BUF_MASK;
                let idx_cand = ((self.write_pos as f32 + PITCH_BUF_SIZE as f32)
                    - (candidate_base_delay + cand as f32 + k as f32)) as usize
                    & PITCH_BUF_MASK;
                let s_ref = self.buf[idx_ref];
                let s_cand = self.buf[idx_cand];
                dot += s_ref * s_cand;
                energy += s_cand * s_cand;
                k += 2;
            }
            let score = dot / energy.sqrt();
            if score > best_corr {
                best_corr = score;
                best_offset = cand;
            }
        }

        best_offset as f32
    }

    #[inline(always)]
    fn read_cubic(&self, delay_samples: f32) -> f32 {
        let clamped_delay = delay_samples.clamp(2.0, (PITCH_BUF_SIZE - 4) as f32);
        let read_pos = (self.write_pos as f32 + PITCH_BUF_SIZE as f32) - clamped_delay;
        let idx0 = (read_pos.floor() as usize) & PITCH_BUF_MASK;
        let frac = read_pos - read_pos.floor();

        let ym1 = self.buf[(idx0 + PITCH_BUF_SIZE - 1) & PITCH_BUF_MASK];
        let y0 = self.buf[idx0];
        let y1 = self.buf[(idx0 + 1) & PITCH_BUF_MASK];
        let y2 = self.buf[(idx0 + 2) & PITCH_BUF_MASK];

        let c0 = y0;
        let c1 = 0.5 * (y1 - ym1);
        let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }

    #[inline(always)]
    fn process(&mut self, input: f32, pitch_semitones: f32) -> f32 {
        self.buf[self.write_pos] = input;
        self.write_pos = (self.write_pos + 1) & PITCH_BUF_MASK;

        if pitch_semitones.abs() < 0.05 {
            return input;
        }

        if (pitch_semitones - self.cached_semitones).abs() > 1e-4 {
            self.cached_semitones = pitch_semitones;
            let ratio = 2.0_f32.powf(pitch_semitones / 12.0);
            self.cached_rate_delta = (1.0 - ratio) / WSOLA_GRAIN_LEN;
        }
        let rate_delta = self.cached_rate_delta;

        let prev_a = self.phase_a;
        let prev_b = (prev_a + 0.5) - (prev_a + 0.5).floor();

        let mut next_a = prev_a + rate_delta;
        next_a -= next_a.floor();
        let next_b = (next_a + 0.5) - (next_a + 0.5).floor();

        let wrapped_a = if rate_delta >= 0.0 {
            next_a < prev_a
        } else {
            next_a > prev_a
        };
        if wrapped_a {
            let active_b_delay = WSOLA_BASE_DELAY + self.offset_b + next_b * WSOLA_GRAIN_LEN;
            let cand_a_base = WSOLA_BASE_DELAY + next_a * WSOLA_GRAIN_LEN;
            self.offset_a = self.find_best_wsola_offset(active_b_delay, cand_a_base);
        }

        let wrapped_b = if rate_delta >= 0.0 {
            next_b < prev_b
        } else {
            next_b > prev_b
        };
        if wrapped_b {
            let active_a_delay = WSOLA_BASE_DELAY + self.offset_a + next_a * WSOLA_GRAIN_LEN;
            let cand_b_base = WSOLA_BASE_DELAY + next_b * WSOLA_GRAIN_LEN;
            self.offset_b = self.find_best_wsola_offset(active_a_delay, cand_b_base);
        }

        self.phase_a = next_a;

        let delay_a = WSOLA_BASE_DELAY + self.offset_a + next_a * WSOLA_GRAIN_LEN;
        let delay_b = WSOLA_BASE_DELAY + self.offset_b + next_b * WSOLA_GRAIN_LEN;

        let sample_a = self.read_cubic(delay_a);
        let sample_b = self.read_cubic(delay_b);

        let win_a = (PI * next_a).sin();
        let weight_a = win_a * win_a;
        let weight_b = 1.0 - weight_a;

        sample_a * weight_a + sample_b * weight_b
    }
}

/// Zero-Allocation In-Place Radix-2 Cooley-Tukey FFT (N = 1024)
struct Radix2Fft1024 {
    bit_rev: [usize; FFT_SIZE],
    cos_tbl: [f32; FFT_SIZE / 2],
    sin_tbl: [f32; FFT_SIZE / 2],
}

impl Radix2Fft1024 {
    fn new() -> Self {
        let mut bit_rev = [0usize; FFT_SIZE];
        for i in 0..FFT_SIZE {
            let mut x = i;
            let mut r = 0usize;
            for _ in 0..10 {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            bit_rev[i] = r;
        }

        let mut cos_tbl = [0.0_f32; FFT_SIZE / 2];
        let mut sin_tbl = [0.0_f32; FFT_SIZE / 2];
        for k in 0..(FFT_SIZE / 2) {
            let angle = 2.0 * PI * (k as f32) / (FFT_SIZE as f32);
            cos_tbl[k] = angle.cos();
            sin_tbl[k] = angle.sin();
        }

        Self {
            bit_rev,
            cos_tbl,
            sin_tbl,
        }
    }

    fn transform(&self, re: &mut [f32; FFT_SIZE], im: &mut [f32; FFT_SIZE], inverse: bool) {
        for i in 0..FFT_SIZE {
            let j = self.bit_rev[i];
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }

        let mut half_len = 1usize;
        let mut step = FFT_SIZE >> 1;
        while half_len < FFT_SIZE {
            let full_len = half_len << 1;
            let mut start = 0usize;
            while start < FFT_SIZE {
                for k in 0..half_len {
                    let tw_idx = k * step;
                    let w_re = self.cos_tbl[tw_idx];
                    let w_im = if inverse {
                        self.sin_tbl[tw_idx]
                    } else {
                        -self.sin_tbl[tw_idx]
                    };

                    let i = start + k;
                    let j = i + half_len;
                    let v_re = re[j] * w_re - im[j] * w_im;
                    let v_im = re[j] * w_im + im[j] * w_re;

                    re[j] = re[i] - v_re;
                    im[j] = im[i] - v_im;
                    re[i] += v_re;
                    im[i] += v_im;
                }
                start += full_len;
            }
            half_len = full_len;
            step >>= 1;
        }

        if inverse {
            let inv_n = 1.0 / (FFT_SIZE as f32);
            for i in 0..FFT_SIZE {
                re[i] *= inv_n;
                im[i] *= inv_n;
            }
        }
    }
}

/// Phase-Preserving Cepstral Formant Envelope Equalizer
struct CepstralFormantFilter {
    fft: Radix2Fft1024,
    hann: [f32; FFT_SIZE],
    lifter: [f32; FFT_SIZE],
    in_ring: [f32; FFT_SIZE],
    out_ring: [f32; FFT_SIZE],
    io_pos: usize,
    hop_counter: usize,
    re: [f32; FFT_SIZE],
    im: [f32; FFT_SIZE],
    cep_re: [f32; FFT_SIZE],
    cep_im: [f32; FFT_SIZE],
    env: [f32; NUM_BINS],
    smooth_gain: [f32; NUM_BINS],
    cached_formant_st: f32,
    cached_warp_ratio: f32,
}

impl CepstralFormantFilter {
    fn new() -> Box<Self> {
        let mut hann = [0.0_f32; FFT_SIZE];
        for n in 0..FFT_SIZE {
            hann[n] = 0.5 * (1.0 - (2.0 * PI * (n as f32) / (FFT_SIZE as f32)).cos());
        }

        let mut lifter = [0.0_f32; FFT_SIZE];
        lifter[0] = 1.0;
        let q_cut = 64usize;
        for n in 1..=q_cut {
            let w = 0.5 * (1.0 + (PI * (n as f32) / (q_cut as f32)).cos());
            lifter[n] = w;
            lifter[FFT_SIZE - n] = w;
        }

        Box::new(Self {
            fft: Radix2Fft1024::new(),
            hann,
            lifter,
            in_ring: [0.0; FFT_SIZE],
            out_ring: [0.0; FFT_SIZE],
            io_pos: 0,
            hop_counter: 0,
            re: [0.0; FFT_SIZE],
            im: [0.0; FFT_SIZE],
            cep_re: [0.0; FFT_SIZE],
            cep_im: [0.0; FFT_SIZE],
            env: [1.0; NUM_BINS],
            smooth_gain: [1.0; NUM_BINS],
            cached_formant_st: 0.0,
            cached_warp_ratio: 1.0,
        })
    }

    fn process_hop(&mut self, net_formant_semitones: f32) {
        let mut frame_energy = 0.0_f32;
        for n in 0..FFT_SIZE {
            let idx = (self.io_pos + n) & FFT_MASK;
            let s = self.in_ring[idx];
            frame_energy += s * s;
            self.re[n] = s * self.hann[n];
            self.im[n] = 0.0;
        }
        let rms = (frame_energy / (FFT_SIZE as f32)).sqrt();
        let activity_blend = ((rms - 0.0015) / 0.008).clamp(0.0, 1.0);

        // 1. Forward FFT
        self.fft.transform(&mut self.re, &mut self.im, false);

        // 2. Compute vocal-tract log-spectral envelope via real cepstrum
        for k in 0..NUM_BINS {
            let mag = (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt();
            let log_mag = mag.max(1e-3).ln();
            self.cep_re[k] = log_mag;
            self.cep_im[k] = 0.0;
            if k > 0 && k < FFT_SIZE / 2 {
                self.cep_re[FFT_SIZE - k] = log_mag;
                self.cep_im[FFT_SIZE - k] = 0.0;
            }
        }

        self.fft.transform(&mut self.cep_re, &mut self.cep_im, true);
        for n in 0..FFT_SIZE {
            self.cep_re[n] *= self.lifter[n];
            self.cep_im[n] = 0.0;
        }
        self.fft.transform(&mut self.cep_re, &mut self.cep_im, false);

        for k in 0..NUM_BINS {
            self.env[k] = self.cep_re[k].clamp(-7.5, 4.0).exp();
        }

        // 3. Warp envelope by `net_formant_semitones` so formants sit at adult female tract size
        if (net_formant_semitones - self.cached_formant_st).abs() > 1e-4 {
            self.cached_formant_st = net_formant_semitones;
            self.cached_warp_ratio = 2.0_f32.powf(net_formant_semitones / 12.0);
        }
        let warp_ratio = self.cached_warp_ratio;
        for k in 0..NUM_BINS {
            let src_pos = (k as f32) / warp_ratio;
            let idx0 = (src_pos.floor() as usize).min(NUM_BINS - 1);
            let idx1 = (idx0 + 1).min(NUM_BINS - 1);
            let frac = (src_pos - idx0 as f32).clamp(0.0, 1.0);
            let desired_env = self.env[idx0] * (1.0 - frac) + self.env[idx1] * frac;

            let warped_gain = (desired_env / self.env[k].max(1e-3)).clamp(0.20, 3.40);
            let raw_gain = 1.0 + activity_blend * (warped_gain - 1.0);
            self.smooth_gain[k] += 0.50 * (raw_gain - self.smooth_gain[k]);

            let g = self.smooth_gain[k];
            self.re[k] *= g;
            self.im[k] *= g;
            if k > 0 && k < FFT_SIZE / 2 {
                self.re[FFT_SIZE - k] *= g;
                self.im[FFT_SIZE - k] *= g;
            }
        }

        // 4. Inverse FFT & Overlap-Add
        self.fft.transform(&mut self.re, &mut self.im, true);
        const OLA_NORM: f32 = 1.0 / 1.5;
        for n in 0..FFT_SIZE {
            let idx = (self.io_pos + n) & FFT_MASK;
            self.out_ring[idx] += self.re[n] * self.hann[n] * OLA_NORM;
        }
    }

    #[inline(always)]
    fn process(&mut self, input: f32, net_formant_semitones: f32) -> f32 {
        if net_formant_semitones.abs() < 0.08 {
            return input;
        }

        let out_sample = self.out_ring[self.io_pos];
        self.out_ring[self.io_pos] = 0.0;
        self.in_ring[self.io_pos] = input;
        self.io_pos = (self.io_pos + 1) & FFT_MASK;

        self.hop_counter += 1;
        if self.hop_counter >= HOP_SIZE {
            self.hop_counter = 0;
            self.process_hop(net_formant_semitones);
        }

        out_sample
    }
}

/// Complete Real-Time Voice DSP Chain
pub struct VoiceFxProcessor {
    params: Arc<AtomicAudioParams>,
    hpf_80hz: Biquad,
    radio_hpf: Biquad,
    radio_lpf: Biquad,
    bass_lpf: Biquad,
    female_chest_cut: Biquad,
    female_f0_warmth: Biquad,
    female_throat_dip: Biquad,
    female_vowel_warmth: Biquad,
    female_presence_eq: Biquad,
    female_chipmunk_tamer_low: Biquad,
    female_chipmunk_tamer_high: Biquad,
    female_air_hpf: Biquad,
    female_air_lpf: Biquad,
    female_deess_lpf: Biquad,
    breath_env: f32,
    rng_state: u32,
    gate_env: f32,
    gate_gain: f32,
    silence_samples: u32,
    pitch_shifter: Box<PitchSyncShifter>,
    formant_filter: Box<CepstralFormantFilter>,
    echo_l: Box<[f32; ECHO_MAX_SAMPLES]>,
    echo_r: Box<[f32; ECHO_MAX_SAMPLES]>,
    echo_idx: usize,
    ring_phase: f32,
}

impl VoiceFxProcessor {
    pub fn new(params: Arc<AtomicAudioParams>) -> Self {
        let sr = TARGET_SAMPLE_RATE as f32;
        Self {
            params,
            hpf_80hz: Biquad::high_pass(sr, 80.0, 0.707),
            radio_hpf: Biquad::high_pass(sr, 480.0, 1.1),
            radio_lpf: Biquad::low_pass(sr, 2650.0, 1.1),
            bass_lpf: Biquad::low_pass(sr, 220.0, 0.8),
            female_chest_cut: Biquad::high_pass(sr, 165.0, 0.75),
            female_f0_warmth: Biquad::peaking_eq(sr, 220.0, 1.4, 1.4),
            female_throat_dip: Biquad::peaking_eq(sr, 320.0, 1.3, -4.5),
            female_vowel_warmth: Biquad::peaking_eq(sr, 1750.0, 1.3, 2.8),
            female_presence_eq: Biquad::peaking_eq(sr, 2950.0, 1.4, 3.2),
            female_chipmunk_tamer_low: Biquad::peaking_eq(sr, 5800.0, 1.8, -2.8),
            female_chipmunk_tamer_high: Biquad::peaking_eq(sr, 7600.0, 1.6, -2.0),
            female_air_hpf: Biquad::high_pass(sr, 3500.0, 0.85),
            female_air_lpf: Biquad::low_pass(sr, 8500.0, 0.85),
            female_deess_lpf: Biquad::low_pass(sr, 11500.0, 0.707),
            breath_env: 0.0,
            rng_state: 0x2468_ACE1,
            gate_env: 0.0,
            gate_gain: 0.0,
            silence_samples: 4096,
            pitch_shifter: PitchSyncShifter::new(),
            formant_filter: CepstralFormantFilter::new(),
            echo_l: Box::new([0.0; ECHO_MAX_SAMPLES]),
            echo_r: Box::new([0.0; ECHO_MAX_SAMPLES]),
            echo_idx: 0,
            ring_phase: 0.0,
        }
    }

    #[inline(always)]
    fn next_white_noise(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
    }

    #[inline(always)]
    pub fn process_sample(&mut self, raw_mic: f32) -> [f32; 2] {
        // 1. 80Hz High-Pass Filter
        let cleaned = self.hpf_80hz.process(raw_mic);

        // 2. Smooth Envelope Noise Gate
        let abs_in = cleaned.abs();
        let coeff = if abs_in > self.gate_env { 0.02 } else { 0.0005 };
        self.gate_env += coeff * (abs_in - self.gate_env);

        let thresh_db = AtomicAudioParams::load_f32(&self.params.gate_threshold_db);
        let thresh_lin = db_to_linear(thresh_db);
        let is_open = self.gate_env >= thresh_lin;
        self.params.gate_open.store(is_open, Ordering::Relaxed);

        let target_gate = if is_open { 1.0 } else { 0.0 };
        let gate_slew = if is_open { 0.015 } else { 0.0012 };
        self.gate_gain += gate_slew * (target_gate - self.gate_gain);

        let gated = cleaned * self.gate_gain;

        // 3. Check FX Bypass or prolonged silence
        if !self.params.fx_enabled.load(Ordering::Relaxed) {
            return [gated, gated];
        }

        let preset = VoicePresetId::from_u8(self.params.preset_id.load(Ordering::Relaxed));
        if gated.abs() < 1e-6 {
            self.silence_samples = self.silence_samples.saturating_add(1);
            let tail_limit = if preset == VoicePresetId::CaveEcho {
                TARGET_SAMPLE_RATE * 2
            } else {
                2048
            };
            if self.silence_samples > tail_limit {
                return [0.0, 0.0];
            }
        } else {
            self.silence_samples = 0;
        }

        let semitones = AtomicAudioParams::load_f32(&self.params.pitch_semitones);
        let target_formant_st = AtomicAudioParams::load_f32(&self.params.formant_shift);
        let mix_wet = AtomicAudioParams::load_f32(&self.params.mix_wet).clamp(0.0, 1.0);
        let intensity = AtomicAudioParams::load_f32(&self.params.effect_intensity).clamp(0.0, 1.0);

        // 4. Pitch-Synchronous Dual-Tap Shifter
        let pitched = self.pitch_shifter.process(gated, semitones);

        // 5. Independent Formant Envelope Compensation
        let net_formant_shift = (target_formant_st - semitones).clamp(-9.0, 9.0);
        let formant_corrected = self.formant_filter.process(pitched, net_formant_shift);

        // 6. Preset Acoustic Character Stage
        let (wet_l, wet_r) = match preset {
            VoicePresetId::Clean => (formant_corrected, formant_corrected),

            VoicePresetId::DeepBass => {
                let sub = self.bass_lpf.process(formant_corrected) * (0.65 * intensity);
                let out = (formant_corrected + sub).tanh();
                (out, out)
            }

            VoicePresetId::Chipmunk => {
                let bright = (formant_corrected * (1.0 + 0.35 * intensity)).tanh();
                (bright, bright)
            }

            VoicePresetId::WalkieTalkie => {
                let bp = self.radio_lpf.process(self.radio_hpf.process(formant_corrected));
                let drive = 1.8 + intensity * 4.5;
                let distorted = (bp * drive).tanh() * 0.78;
                (distorted, distorted)
            }

            VoicePresetId::CaveEcho => {
                let delay_l = 11_520;
                let delay_r = 17_280;
                let read_l = (self.echo_idx + ECHO_MAX_SAMPLES - delay_l) % ECHO_MAX_SAMPLES;
                let read_r = (self.echo_idx + ECHO_MAX_SAMPLES - delay_r) % ECHO_MAX_SAMPLES;

                let tap_l = self.echo_l[read_l];
                let tap_r = self.echo_r[read_r];
                let fb = 0.25 + intensity * 0.35;

                self.echo_l[self.echo_idx] = formant_corrected + tap_r * fb;
                self.echo_r[self.echo_idx] = formant_corrected + tap_l * fb;
                self.echo_idx = (self.echo_idx + 1) % ECHO_MAX_SAMPLES;

                (
                    formant_corrected + tap_l * 0.65,
                    formant_corrected + tap_r * 0.65,
                )
            }

            VoicePresetId::Robot => {
                let carrier_hz = 52.0 + intensity * 38.0;
                self.ring_phase = (self.ring_phase + carrier_hz / TARGET_SAMPLE_RATE as f32) % 1.0;
                let mod_sig = (2.0 * PI * self.ring_phase).sin();

                let comb_delay = 528;
                let read_c = (self.echo_idx + ECHO_MAX_SAMPLES - comb_delay) % ECHO_MAX_SAMPLES;
                let comb_tap = self.echo_l[read_c];
                let modulated = formant_corrected * (0.35 + 0.65 * mod_sig) + comb_tap * 0.45;
                self.echo_l[self.echo_idx] = modulated;
                self.echo_idx = (self.echo_idx + 1) % ECHO_MAX_SAMPLES;

                let out = modulated.tanh();
                (out, out)
            }

            VoicePresetId::Female => {
                let s1 = self.female_chest_cut.process(formant_corrected);
                let s2 = self.female_f0_warmth.process(s1);
                let s3 = self.female_throat_dip.process(s2);
                let s4 = self.female_vowel_warmth.process(s3);
                let s5 = self.female_presence_eq.process(s4);
                let s6 = self.female_chipmunk_tamer_low.process(s5);
                let s7 = self.female_chipmunk_tamer_high.process(s6);

                let p_abs = s7.abs();
                let b_coeff = if p_abs > self.breath_env { 0.01 } else { 0.0015 };
                self.breath_env += b_coeff * (p_abs - self.breath_env);

                let noise = self.next_white_noise();
                let air_band = self.female_air_lpf.process(self.female_air_hpf.process(noise));
                let breath_amount = 0.028 * intensity;
                let with_breath = s7 + air_band * self.breath_env * breath_amount;

                let s8 = self.female_deess_lpf.process(with_breath);
                let gain = 1.24;
                let warm = (s8 * gain) / (1.0 + 0.16 * (s8 * gain).abs());
                (warm, warm)
            }
        };

        let dry_gain = 1.0 - mix_wet;
        [
            gated * dry_gain + wet_l * mix_wet,
            gated * dry_gain + wet_r * mix_wet,
        ]
    }
}

/// Soft-Knee Master Bus Limiter preventing digital clipping (> -0.1 dBFS)
pub struct SoftKneeLimiter {
    envelope: f32,
}

impl SoftKneeLimiter {
    pub fn new() -> Self {
        Self { envelope: 0.0 }
    }

    #[inline(always)]
    pub fn process_stereo(&mut self, left: f32, right: f32) -> ([f32; 2], bool) {
        let peak = left.abs().max(right.abs());
        let coeff = if peak > self.envelope { 0.15 } else { 0.001 };
        self.envelope += coeff * (peak - self.envelope);

        let threshold = 0.84;
        let ceiling = 0.9885;

        if self.envelope <= threshold {
            return ([left, right], false);
        }

        let over = self.envelope - threshold;
        let compressed = threshold + over / (1.0 + over * 4.5);
        let gain = (compressed / self.envelope).min(ceiling / peak.max(1e-6));

        ([left * gain, right * gain], true)
    }
}