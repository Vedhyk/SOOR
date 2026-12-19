//! Signature real-time voice enhancement pipeline for SOOR.
//!
//! Defines the swappable [`VoiceEnhancer`] trait so lightweight pure-Rust DSP
//! (`ClearVoiceChain`) and neural denoisers (`NeuralClearVoiceChain` backed by
//! `nnnoiseless`/RNNoise, or future `DeepFilterNet3-LL` / Mamba engines) can
//! share the same zero-allocation frame boundary without changing capture or
//! virtual-microphone drivers.
//!
//! Processing order inside [`NeuralClearVoiceChain`]:
//! 1. Pre-denoise high-pass filter (80 Hz Butterworth, 2nd order) — removes
//!    low-frequency AC/fan hum before RNNoise sees it.
//! 2. `nnnoiseless` (RNNoise pure-Rust neural denoiser, 48 kHz, 10 ms frame) —
//!    suppresses broadband hiss and non-stationary transients (keyboard clacks).
//! 3. [`ClearVoiceChain`] — adaptive soft gate with hysteresis, vocal EQ,
//!    soft-knee compressor/makeup gain, and peak limiter (-1.0 dBFS ceiling).

use nnnoiseless::DenoiseState;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

/// Per-frame telemetry produced by a [`VoiceEnhancer`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameMetrics {
    /// Input frame RMS level in dBFS (clamped at -120.0 for silence).
    pub input_rms_db: f32,
    /// Output frame RMS level in dBFS (clamped at -120.0 for silence).
    pub output_rms_db: f32,
    /// Estimated background noise floor in dBFS.
    pub noise_floor_db: f32,
    /// Current gate attenuation applied (0.0 = open, negative dB = reduced).
    pub gate_gain_db: f32,
    /// Maximum compressor + limiter gain reduction in this frame (<= 0.0 dB).
    pub compression_db: f32,
    /// True if the gate was open for speech during the last sample of the frame.
    pub speech_active: bool,
}

/// Swappable real-time frame enhancer interface.
///
/// Implementations must avoid heap allocations and blocking inside
/// [`VoiceEnhancer::process_frame`].
pub trait VoiceEnhancer: Send {
    /// Processes `input` into `output`. Callers pass slices of equal length.
    fn process_frame(&mut self, input: &[f32], output: &mut [f32]) -> FrameMetrics;

    /// Resets internal filter states and envelope followers.
    fn reset(&mut self);

    /// Algorithmic lookahead/delay introduced by this enhancer, in samples.
    fn latency_samples(&self) -> usize {
        0
    }
}

/// Configuration for [`ClearVoiceChain`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearVoiceConfig {
    /// High-pass cutoff frequency in Hz.
    pub highpass_hz: f64,
    /// Low-mid mud cut center frequency in Hz.
    pub mud_cut_hz: f64,
    /// Low-mid mud cut gain in dB (typically negative).
    pub mud_cut_db: f64,
    /// Vocal presence peaking EQ frequency in Hz.
    pub presence_hz: f64,
    /// Vocal presence EQ boost in dB.
    pub presence_db: f64,
    /// Gate open margin above the adaptive noise floor (dB).
    pub gate_open_margin_db: f64,
    /// Gate close margin above the adaptive noise floor (dB; lower = hysteresis).
    pub gate_close_margin_db: f64,
    /// Maximum attenuation applied by the soft expander/gate (dB, negative).
    pub gate_floor_db: f64,
    /// Minimum time the gate stays open after speech drops below close threshold.
    pub gate_hold_ms: f64,
    /// Compressor threshold in dBFS.
    pub comp_threshold_db: f64,
    /// Compressor ratio (e.g. 3.0 for 3:1).
    pub comp_ratio: f64,
    /// Post-compressor makeup gain in dB.
    pub makeup_gain_db: f64,
    /// Peak limiter ceiling in dBFS.
    pub limiter_ceiling_db: f64,
}

impl Default for ClearVoiceConfig {
    fn default() -> Self {
        Self {
            highpass_hz: 80.0,
            mud_cut_hz: 280.0,
            mud_cut_db: -1.5,
            presence_hz: 3_000.0,
            presence_db: 2.5,
            gate_open_margin_db: 10.0,
            gate_close_margin_db: 5.0,
            gate_floor_db: -24.0,
            gate_hold_ms: 110.0,
            comp_threshold_db: -18.0,
            comp_ratio: 3.0,
            makeup_gain_db: 4.0,
            limiter_ceiling_db: -1.0,
        }
    }
}

/// Direct Form II Transposed biquad filter (zero-allocation, f64 state).
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn highpass(sr: f64, hz: f64, q: f64) -> Self {
        let freq = hz.clamp(10.0, sr * 0.45);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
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

    fn peaking(sr: f64, hz: f64, q: f64, gain_db: f64) -> Self {
        let freq = hz.clamp(20.0, sr * 0.45);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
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

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[inline]
fn coeff_from_ms(sr: f64, ms: f64) -> f64 {
    if ms <= 0.0 {
        0.0
    } else {
        (-1.0 / (0.001 * ms * sr)).exp()
    }
}

#[inline]
fn linear_to_db(x: f64) -> f64 {
    if x <= 1e-6 { -120.0 } else { 20.0 * x.log10() }
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

/// Zero-allocation pure-Rust vocal clarity & adaptive noise-gate chain.
#[derive(Debug, Clone, Copy)]
pub struct ClearVoiceChain {
    sample_rate: f64,
    config: ClearVoiceConfig,
    hpf: Biquad,
    mud_eq: Biquad,
    presence_eq: Biquad,
    // Gate state
    env_lin: f64,
    noise_floor_db: f64,
    gate_gain_lin: f64,
    gate_open: bool,
    hold_samples: usize,
    hold_remaining: usize,
    gate_env_attack: f64,
    gate_env_release: f64,
    gate_gain_attack: f64,
    gate_gain_release: f64,
    // Compressor & limiter state
    comp_env_db: f64,
    comp_attack: f64,
    comp_release: f64,
    makeup_lin: f64,
    limiter_ceiling_lin: f64,
    limiter_gain_lin: f64,
    limiter_release: f64,
}

impl ClearVoiceChain {
    /// Builds a new [`ClearVoiceChain`] for `sample_rate` Hz.
    pub fn new(sample_rate: u32, config: ClearVoiceConfig) -> Self {
        let sr = (sample_rate.max(8_000)) as f64;
        let hold_samples = ((config.gate_hold_ms.max(0.0) * 0.001) * sr).round() as usize;
        Self {
            sample_rate: sr,
            config,
            hpf: Biquad::highpass(sr, config.highpass_hz, FRAC_1_SQRT_2),
            mud_eq: Biquad::peaking(sr, config.mud_cut_hz, 1.2, config.mud_cut_db),
            presence_eq: Biquad::peaking(sr, config.presence_hz, 1.0, config.presence_db),
            env_lin: 0.0,
            noise_floor_db: -55.0,
            gate_gain_lin: db_to_linear(config.gate_floor_db),
            gate_open: false,
            hold_samples,
            hold_remaining: 0,
            gate_env_attack: coeff_from_ms(sr, 2.0),
            gate_env_release: coeff_from_ms(sr, 40.0),
            gate_gain_attack: coeff_from_ms(sr, 3.0),
            gate_gain_release: coeff_from_ms(sr, 160.0),
            comp_env_db: -120.0,
            comp_attack: coeff_from_ms(sr, 6.0),
            comp_release: coeff_from_ms(sr, 120.0),
            makeup_lin: db_to_linear(config.makeup_gain_db),
            limiter_ceiling_lin: db_to_linear(config.limiter_ceiling_db),
            limiter_gain_lin: 1.0,
            limiter_release: coeff_from_ms(sr, 55.0),
        }
    }

    /// Returns the active sample rate in Hz.
    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    /// Processes `samples` in place with zero allocations.
    pub fn process_in_place(&mut self, samples: &mut [f32]) -> FrameMetrics {
        let len = samples.len();
        if len == 0 {
            return FrameMetrics {
                input_rms_db: -120.0,
                output_rms_db: -120.0,
                noise_floor_db: self.noise_floor_db as f32,
                gate_gain_db: linear_to_db(self.gate_gain_lin) as f32,
                compression_db: 0.0,
                speech_active: self.gate_open,
            };
        }

        let floor_lin = db_to_linear(self.config.gate_floor_db);
        let threshold_db = self.config.comp_threshold_db;
        let ratio = self.config.comp_ratio.max(1.0);
        let knee_db = 6.0;
        let half_knee = knee_db * 0.5;

        let mut in_sq = 0.0_f64;
        let mut out_sq = 0.0_f64;
        let mut min_comp_db = 0.0_f64;

        for slot in samples.iter_mut() {
            let raw = *slot as f64;
            in_sq += raw * raw;

            // 1. High-pass filter (remove rumble, desk bumps, plosives)
            let hp = self.hpf.process(raw);

            // 2. Adaptive soft noise gate with hysteresis & hold
            let abs_hp = hp.abs();
            let env_coeff = if abs_hp > self.env_lin {
                self.gate_env_attack
            } else {
                self.gate_env_release
            };
            self.env_lin = env_coeff * self.env_lin + (1.0 - env_coeff) * abs_hp;
            let env_db = linear_to_db(self.env_lin);
            self.update_noise_floor(env_db);

            let open_db = self.noise_floor_db + self.config.gate_open_margin_db;
            let close_db = self.noise_floor_db + self.config.gate_close_margin_db;
            if self.gate_open {
                if env_db >= close_db {
                    self.hold_remaining = self.hold_samples;
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                } else {
                    self.gate_open = false;
                }
            } else if env_db >= open_db {
                self.gate_open = true;
                self.hold_remaining = self.hold_samples;
            }

            let target_gate = if self.gate_open { 1.0 } else { floor_lin };
            let gate_coeff = if target_gate > self.gate_gain_lin {
                self.gate_gain_attack
            } else {
                self.gate_gain_release
            };
            self.gate_gain_lin = gate_coeff * self.gate_gain_lin + (1.0 - gate_coeff) * target_gate;
            let gated = hp * self.gate_gain_lin;

            // 3. Vocal clarity EQ (gentle mud cut + presence boost)
            let eq = self.presence_eq.process(self.mud_eq.process(gated));

            // 4. Soft-knee compressor + makeup gain
            let eq_db = linear_to_db(eq.abs());
            let comp_coeff = if eq_db > self.comp_env_db {
                self.comp_attack
            } else {
                self.comp_release
            };
            self.comp_env_db = comp_coeff * self.comp_env_db + (1.0 - comp_coeff) * eq_db;

            let over_db = self.comp_env_db - threshold_db;
            let comp_reduction_db = if over_db <= -half_knee {
                0.0
            } else if over_db < half_knee {
                let x = over_db + half_knee;
                -((1.0 - 1.0 / ratio) * x * x) / (2.0 * knee_db)
            } else {
                -over_db * (1.0 - 1.0 / ratio)
            };
            let compressed = eq * db_to_linear(comp_reduction_db) * self.makeup_lin;

            // 5. Peak limiter (instant attack, smooth release)
            let peak = compressed.abs();
            let target_lim = if peak > self.limiter_ceiling_lin {
                self.limiter_ceiling_lin / peak
            } else {
                1.0
            };
            if target_lim < self.limiter_gain_lin {
                self.limiter_gain_lin = target_lim;
            } else {
                self.limiter_gain_lin =
                    self.limiter_release * self.limiter_gain_lin + (1.0 - self.limiter_release);
            }
            let total_reduction_db = comp_reduction_db + linear_to_db(self.limiter_gain_lin);
            if total_reduction_db < min_comp_db {
                min_comp_db = total_reduction_db;
            }

            let y = (compressed * self.limiter_gain_lin)
                .clamp(-self.limiter_ceiling_lin, self.limiter_ceiling_lin);
            out_sq += y * y;
            *slot = y as f32;
        }

        let inv_n = 1.0 / len as f64;
        FrameMetrics {
            input_rms_db: linear_to_db((in_sq * inv_n).sqrt()) as f32,
            output_rms_db: linear_to_db((out_sq * inv_n).sqrt()) as f32,
            noise_floor_db: self.noise_floor_db as f32,
            gate_gain_db: linear_to_db(self.gate_gain_lin) as f32,
            compression_db: min_comp_db as f32,
            speech_active: self.gate_open,
        }
    }

    #[inline]
    fn update_noise_floor(&mut self, env_db: f64) {
        // Track quiet troughs quickly when signal drops below the current floor.
        // For steady background noise louder than the initial floor (e.g. a fan
        // or AC hum around -44 dBFS), adapt upward slowly as long as energy stays
        // in the ambient noise range so the gate cannot get stuck permanently open.
        let clamped = env_db.clamp(-90.0, -25.0);
        if clamped < self.noise_floor_db {
            self.noise_floor_db = self.noise_floor_db * 0.995 + clamped * 0.005;
        } else if clamped < -32.0 && clamped < self.noise_floor_db + 16.0 {
            let rate = if self.gate_open { 0.00018 } else { 0.0004 };
            self.noise_floor_db = self.noise_floor_db * (1.0 - rate) + clamped * rate;
        }
    }
}

impl VoiceEnhancer for ClearVoiceChain {
    fn process_frame(&mut self, input: &[f32], output: &mut [f32]) -> FrameMetrics {
        let len = input.len().min(output.len());
        output[..len].copy_from_slice(&input[..len]);
        self.process_in_place(&mut output[..len])
    }

    fn reset(&mut self) {
        self.hpf.reset();
        self.mud_eq.reset();
        self.presence_eq.reset();
        self.env_lin = 0.0;
        self.noise_floor_db = -55.0;
        self.gate_gain_lin = db_to_linear(self.config.gate_floor_db);
        self.gate_open = false;
        self.hold_remaining = 0;
        self.comp_env_db = -120.0;
        self.limiter_gain_lin = 1.0;
    }
}

/// Sample rate required by `nnnoiseless` (RNNoise).
const RNNOISE_SAMPLE_RATE: u32 = 48_000;
/// Frame length required by `nnnoiseless` (480 samples = 10 ms at 48 kHz).
const RNNOISE_FRAME_SIZE: usize = DenoiseState::FRAME_SIZE;
/// Scale between normalized `[-1.0, 1.0]` f32 audio and RNNoise's `i16` range.
const RNNOISE_SCALE: f32 = 32_768.0;

/// Hybrid real-time pipeline: `HPF (80 Hz) -> nnnoiseless (RNNoise) -> ClearVoiceChain`.
///
/// Handles arbitrary callback sizes (e.g. 256, 512, 1024 samples) with zero
/// heap allocations after construction by buffering into 480-sample RNNoise
/// frames internally. At non-48 kHz sample rates, it runs [`ClearVoiceChain`]
/// directly without pitch-shifting or stalling.
pub struct NeuralClearVoiceChain {
    pre_hpf: Biquad,
    denoise: Option<Box<DenoiseState<'static>>>,
    clear: ClearVoiceChain,
    in_buf: [f32; RNNOISE_FRAME_SIZE],
    out_buf: [f32; RNNOISE_FRAME_SIZE],
    pending_in: [f32; RNNOISE_FRAME_SIZE],
    pending_out: [f32; RNNOISE_FRAME_SIZE],
    pending_in_len: usize,
    pending_out_pos: usize,
    pending_out_len: usize,
}

impl NeuralClearVoiceChain {
    /// Builds a new [`NeuralClearVoiceChain`] for `sample_rate` Hz.
    pub fn new(sample_rate: u32, config: ClearVoiceConfig) -> Self {
        let sr = (sample_rate.max(8_000)) as f64;
        let denoise = (sample_rate == RNNOISE_SAMPLE_RATE).then(DenoiseState::new);
        Self {
            pre_hpf: Biquad::highpass(sr, config.highpass_hz, FRAC_1_SQRT_2),
            denoise,
            clear: ClearVoiceChain::new(sample_rate, config),
            in_buf: [0.0; RNNOISE_FRAME_SIZE],
            out_buf: [0.0; RNNOISE_FRAME_SIZE],
            pending_in: [0.0; RNNOISE_FRAME_SIZE],
            pending_out: [0.0; RNNOISE_FRAME_SIZE],
            pending_in_len: 0,
            pending_out_pos: 0,
            pending_out_len: 0,
        }
    }

    /// Processes `samples` in place with zero heap allocations.
    pub fn process_in_place(&mut self, samples: &mut [f32]) -> FrameMetrics {
        if samples.is_empty() {
            return self.clear.process_in_place(samples);
        }
        let Some(denoise) = self.denoise.as_mut() else {
            return self.clear.process_in_place(samples);
        };

        for slot in samples.iter_mut() {
            // 1. Remove low-frequency AC/fan hum before RNNoise sees the frame.
            let hp = self.pre_hpf.process(*slot as f64) as f32;
            self.pending_in[self.pending_in_len] = hp * RNNOISE_SCALE;
            self.pending_in_len += 1;

            if self.pending_in_len == RNNOISE_FRAME_SIZE {
                self.in_buf.copy_from_slice(&self.pending_in);
                denoise.process_frame(&mut self.out_buf, &self.in_buf);
                for (dst, &src) in self.pending_out.iter_mut().zip(self.out_buf.iter()) {
                    *dst = src / RNNOISE_SCALE;
                }
                self.pending_in_len = 0;
                self.pending_out_pos = 0;
                self.pending_out_len = RNNOISE_FRAME_SIZE;
            }

            if self.pending_out_pos < self.pending_out_len {
                *slot = self.pending_out[self.pending_out_pos];
                self.pending_out_pos += 1;
            } else {
                // During the initial 10 ms priming window, emit HPF-filtered audio
                // so the microphone never starts with a silent glitch.
                *slot = hp;
            }
        }

        // 3. Soft gate + vocal EQ + compressor + peak limiter.
        self.clear.process_in_place(samples)
    }
}

impl VoiceEnhancer for NeuralClearVoiceChain {
    fn process_frame(&mut self, input: &[f32], output: &mut [f32]) -> FrameMetrics {
        let len = input.len().min(output.len());
        output[..len].copy_from_slice(&input[..len]);
        self.process_in_place(&mut output[..len])
    }

    fn reset(&mut self) {
        self.pre_hpf.reset();
        if self.denoise.is_some() {
            self.denoise = Some(DenoiseState::new());
        }
        self.clear.reset();
        self.pending_in_len = 0;
        self.pending_out_pos = 0;
        self.pending_out_len = 0;
    }

    fn latency_samples(&self) -> usize {
        if self.denoise.is_some() {
            RNNOISE_FRAME_SIZE
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const SR: u32 = 48_000;
    const FRAME: usize = 480; // 10 ms at 48 kHz

    fn sine_frame(freq_hz: f64, amp: f32, start_sample: usize) -> [f32; FRAME] {
        let mut buf = [0.0_f32; FRAME];
        for (i, slot) in buf.iter_mut().enumerate() {
            let t = (start_sample + i) as f64 / SR as f64;
            *slot = amp * (2.0 * PI * freq_hz * t).sin() as f32;
        }
        buf
    }

    #[test]
    fn attenuates_low_level_background_noise() {
        let mut chain = ClearVoiceChain::new(SR, ClearVoiceConfig::default());
        let mut out = [0.0_f32; FRAME];
        // Feed 1 second of steady quiet hum (~-50 dBFS) so the floor settles.
        let mut last = FrameMetrics::default();
        for n in 0..100 {
            let frame = sine_frame(180.0, 0.003, n * FRAME);
            last = chain.process_frame(&frame, &mut out);
        }
        assert!(
            !last.speech_active,
            "quiet hum should not keep the gate open: {last:?}"
        );
        assert!(
            last.output_rms_db < last.input_rms_db - 12.0,
            "expected >12 dB noise reduction, got in={} out={}",
            last.input_rms_db,
            last.output_rms_db
        );
    }

    #[test]
    fn boosts_and_clears_speech_without_clipping() {
        let mut chain = ClearVoiceChain::new(SR, ClearVoiceConfig::default());
        let mut out = [0.0_f32; FRAME];
        // Warm up noise floor with quiet background, then speak at 1 kHz (~-18 dBFS).
        for n in 0..40 {
            let frame = sine_frame(150.0, 0.002, n * FRAME);
            chain.process_frame(&frame, &mut out);
        }
        let mut last = FrameMetrics::default();
        for n in 40..80 {
            let frame = sine_frame(1_000.0, 0.12, n * FRAME);
            last = chain.process_frame(&frame, &mut out);
        }
        assert!(last.speech_active, "speech should open the gate: {last:?}");
        assert!(
            last.output_rms_db > last.input_rms_db,
            "expected vocal boost, got in={} out={}",
            last.input_rms_db,
            last.output_rms_db
        );

        // Shout test: verify peak limiter clamps strictly at or below -1 dBFS.
        let ceiling = db_to_linear(-1.0) as f32 + 1e-4;
        let shout = sine_frame(1_000.0, 1.5, 0);
        chain.process_frame(&shout, &mut out);
        let peak = out.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        assert!(peak <= ceiling, "limiter exceeded ceiling: peak={peak}");
    }

    #[test]
    fn frame_processing_stays_well_under_realtime_budget() {
        let mut chain = ClearVoiceChain::new(SR, ClearVoiceConfig::default());
        let mut out = [0.0_f32; FRAME];
        let input = sine_frame(440.0, 0.1, 0);
        let frames = 1_000;
        let started = Instant::now();
        for _ in 0..frames {
            chain.process_frame(&input, &mut out);
        }
        let elapsed = started.elapsed();
        let avg_ms = elapsed.as_secs_f64() * 1_000.0 / frames as f64;
        let rtf = avg_ms / 10.0;
        eprintln!("ClearVoiceChain: {frames} frames, avg={avg_ms:.4} ms/frame, RTF={rtf:.5}");
        assert!(
            avg_ms < 2.0,
            "expected <2 ms per 10 ms frame, got {avg_ms:.4} ms"
        );
    }

    #[test]
    fn process_in_place_matches_process_frame() {
        let mut a = ClearVoiceChain::new(SR, ClearVoiceConfig::default());
        let mut b = ClearVoiceChain::new(SR, ClearVoiceConfig::default());
        let input = sine_frame(880.0, 0.15, 0);
        let mut out_frame = [0.0_f32; FRAME];
        let mut out_inplace = input;
        let m_a = a.process_frame(&input, &mut out_frame);
        let m_b = b.process_in_place(&mut out_inplace);
        assert_eq!(out_frame, out_inplace);
        assert_eq!(m_a, m_b);
    }
}
