//! Streaming DSP primitives for SOOR's Khmer transducer pipeline:
//! - Radix-2 `RealFFT`
//! - Kaldi-compatible 80-dim log-mel `OnlineFbank` with a bounded rolling buffer
//! - Windowed-sinc streaming `Resampler`
//!
//! Zero external DSP dependencies.

use std::f64::consts::PI;
use std::sync::LazyLock;

pub(crate) const SAMPLE_RATE: u32 = 16_000;
pub(crate) const WIN: usize = 400;
pub(crate) const SHIFT: usize = 160;
pub(crate) const NFFT: usize = 512;
pub(crate) const NUM_MEL: usize = 80;

const EPS: f32 = f32::EPSILON;
const PREEMPH: f32 = 0.97;
const FIRST_SCALE: f32 = 1.0 - 0.97;
const RESAMPLE_ZEROS: f64 = 6.0;

#[inline]
fn mel(f: f64) -> f64 {
    1127.0 * (1.0 + f / 700.0).ln()
}

struct MelBank {
    start: usize,
    weights: Vec<f32>,
}

static BANKS: LazyLock<Vec<MelBank>> = LazyLock::new(|| {
    let low = mel(20.0);
    let high = mel(f64::from(SAMPLE_RATE) / 2.0 - 400.0);
    let delta = (high - low) / (NUM_MEL + 1) as f64;
    let bins = NFFT / 2;
    let mut banks = Vec::with_capacity(NUM_MEL);
    for m in 0..NUM_MEL {
        let left = low + m as f64 * delta;
        let centre = left + delta;
        let right = left + 2.0 * delta;
        let mut first = bins;
        let mut last = None;
        let mut row = vec![0.0_f32; bins];
        for (k, slot) in row.iter_mut().enumerate() {
            let x = mel(k as f64 * (f64::from(SAMPLE_RATE) / NFFT as f64));
            if x <= left || x >= right {
                continue;
            }
            *slot = if x <= centre {
                ((x - left) / (centre - left)) as f32
            } else {
                ((right - x) / (right - centre)) as f32
            };
            if k < first {
                first = k;
            }
            last = Some(k);
        }
        match last {
            Some(end) => banks.push(MelBank {
                start: first,
                weights: row[first..=end].to_vec(),
            }),
            None => banks.push(MelBank {
                start: 0,
                weights: Vec::new(),
            }),
        }
    }
    banks
});

static POVEY_WINDOW: LazyLock<[f32; WIN]> = LazyLock::new(|| {
    let mut w = [0.0_f32; WIN];
    for (i, slot) in w.iter_mut().enumerate() {
        let hann = 0.5 - 0.5 * (2.0 * PI * i as f64 / (WIN - 1) as f64).cos();
        *slot = hann.powf(0.85) as f32;
    }
    w
});

/// In-place radix-2 real FFT producing power spectrum bins `|X[k]|^2`.
pub(crate) struct RealFft {
    size: usize,
    cos: Vec<f64>,
    sin: Vec<f64>,
    rev: Vec<usize>,
    re: Vec<f64>,
    im: Vec<f64>,
}

impl RealFft {
    pub(crate) fn new(size: usize) -> Self {
        assert!(size >= 2 && size.is_power_of_two(), "FFT size must be 2^n");
        let half = size / 2;
        let mut cos = Vec::with_capacity(half);
        let mut sin = Vec::with_capacity(half);
        for i in 0..half {
            let angle = -2.0 * PI * i as f64 / size as f64;
            cos.push(angle.cos());
            sin.push(angle.sin());
        }
        let bits = size.trailing_zeros();
        let rev: Vec<usize> = (0..size)
            .map(|i| {
                let mut r = 0usize;
                for b in 0..bits {
                    r |= ((i >> b) & 1) << (bits - 1 - b);
                }
                r
            })
            .collect();
        Self {
            size,
            cos,
            sin,
            rev,
            re: vec![0.0; size],
            im: vec![0.0; size],
        }
    }

    pub(crate) fn power(&mut self, input: &[f32], out: &mut [f64]) {
        let n = self.size;
        self.re.fill(0.0);
        self.im.fill(0.0);
        let len = input.len().min(n);
        for (i, &v) in input[..len].iter().enumerate() {
            self.re[self.rev[i]] = f64::from(v);
        }
        let mut half = 1;
        while half < n {
            let step = n / (half << 1);
            let mut start = 0;
            while start < n {
                for j in 0..half {
                    let k = j * step;
                    let a = start + j;
                    let b = a + half;
                    let wr = self.cos[k];
                    let wi = self.sin[k];
                    let xr = self.re[b] * wr - self.im[b] * wi;
                    let xi = self.re[b] * wi + self.im[b] * wr;
                    self.re[b] = self.re[a] - xr;
                    self.im[b] = self.im[a] - xi;
                    self.re[a] += xr;
                    self.im[a] += xi;
                }
                start += half << 1;
            }
            half <<= 1;
        }
        for (k, slot) in out.iter_mut().enumerate() {
            *slot = self.re[k] * self.re[k] + self.im[k] * self.im[k];
        }
    }
}

/// Streaming 80-dim log-mel filterbank extractor with bounded rolling memory.
pub(crate) struct OnlineFbank {
    buf: Vec<f32>,
    buf_start: usize,
    length: usize,
    done: usize,
    fft: RealFft,
    frame: [f32; WIN],
    spectrum: [f64; NFFT / 2],
}

impl OnlineFbank {
    pub(crate) fn new() -> Self {
        Self {
            buf: Vec::with_capacity(SAMPLE_RATE as usize),
            buf_start: 0,
            length: 0,
            done: 0,
            fft: RealFft::new(NFFT),
            frame: [0.0; WIN],
            spectrum: [0.0; NFFT / 2],
        }
    }

    fn compute(&mut self, upto: usize) -> Vec<f32> {
        if upto <= self.done {
            return Vec::new();
        }
        let n = self.length as isize;
        let banks = &*BANKS;
        let window = &*POVEY_WINDOW;
        let mut out = Vec::with_capacity((upto - self.done) * NUM_MEL);
        for f in self.done..upto {
            let start = (f * SHIFT + SHIFT / 2) as isize - (WIN / 2) as isize;
            let mut sum = 0.0_f32;
            for j in 0..WIN {
                let mut idx = start + j as isize;
                if idx < 0 {
                    idx = -idx - 1;
                }
                if idx >= n {
                    idx = 2 * n - 1 - idx;
                }
                let clamped = idx.clamp(0, n - 1) as usize;
                let v = self.buf[clamped - self.buf_start];
                self.frame[j] = v;
                sum += v;
            }
            let mean = sum / WIN as f32;
            let mut prev = self.frame[0] - mean;
            self.frame[0] = (prev * FIRST_SCALE) * window[0];
            for (j, &w) in window.iter().enumerate().skip(1) {
                let cur = self.frame[j] - mean;
                self.frame[j] = (cur - PREEMPH * prev) * w;
                prev = cur;
            }
            self.fft.power(&self.frame, &mut self.spectrum);
            for m in banks {
                let mut energy = 0.0_f64;
                for (k, &w) in m.weights.iter().enumerate() {
                    let s = self.spectrum[m.start + k] as f32;
                    energy += f64::from(s) * f64::from(w);
                }
                out.push((energy as f32).max(EPS).ln());
            }
        }
        self.done = upto;
        let keep_from = (self.done * SHIFT + SHIFT / 2).saturating_sub(WIN / 2);
        if keep_from > self.buf_start {
            let drop = keep_from - self.buf_start;
            self.buf.drain(..drop.min(self.buf.len()));
            self.buf_start = keep_from;
        }
        out
    }

    pub(crate) fn feed(&mut self, samples: &[f32]) -> Vec<f32> {
        self.buf.extend_from_slice(samples);
        self.length += samples.len();
        let edge = SHIFT / 2 + WIN / 2;
        if self.length < edge {
            return Vec::new();
        }
        let ready = (self.length - edge) / SHIFT + 1;
        self.compute(ready.max(self.done))
    }

    pub(crate) fn flush(&mut self) -> Vec<f32> {
        if self.length == 0 {
            return Vec::new();
        }
        let total = (self.length + SHIFT / 2) / SHIFT;
        self.compute(total)
    }
}

pub(crate) fn fbank(samples: &[f32]) -> Vec<f32> {
    let mut fb = OnlineFbank::new();
    let mut out = fb.feed(samples);
    out.extend(fb.flush());
    out
}

/// Band-limited windowed-sinc streaming resampler.
///
/// Precomputes polyphase FIR kernels when `rate_out / gcd(rate_in, rate_out)`
/// is small (e.g. 48→16 kHz = 1 phase, 44.1→16 kHz = 160 phases), avoiding
/// per-tap `sin`/`cos` calls in the streaming hot loop.
pub(crate) struct Resampler {
    rate_in: usize,
    rate_out: usize,
    up: usize,
    down: usize,
    cutoff: f64,
    width: f64,
    half: isize,
    taps: usize,
    phases: Option<Vec<Vec<f64>>>,
    buf: Vec<f32>,
    buf_start: isize,
    n_in: usize,
    n_out: usize,
}

impl Resampler {
    pub(crate) fn new(rate_in: u32, rate_out: u32) -> Self {
        let rate_in_u = rate_in as usize;
        let rate_out_u = rate_out as usize;
        let g = {
            let (mut a, mut b) = (rate_in_u, rate_out_u);
            while b != 0 {
                let t = a % b;
                a = b;
                b = t;
            }
            a.max(1)
        };
        let up = rate_out_u / g;
        let down = rate_in_u / g;
        let rate_in_f = f64::from(rate_in);
        let cutoff = 0.99 * 0.5 * rate_in_f.min(f64::from(rate_out));
        let width = RESAMPLE_ZEROS / (2.0 * cutoff);
        let half = (width * rate_in_f).ceil() as isize;
        let taps = (2 * half + 2) as usize;
        let phases = (up <= 512).then(|| {
            (0..up)
                .map(|p| {
                    let frac = ((p * down) % up) as f64 / up as f64;
                    let mut kernel = vec![0.0_f64; taps];
                    for (j, off) in (-half..=(half + 1)).enumerate() {
                        let dt = (frac - off as f64) / rate_in_f;
                        if dt.abs() < width {
                            let window = 0.5 * (1.0 + (PI * dt / width).cos());
                            kernel[j] =
                                2.0 * cutoff * Self::sinc(2.0 * cutoff * dt) * window / rate_in_f;
                        }
                    }
                    kernel
                })
                .collect()
        });
        Self {
            rate_in: rate_in_u,
            rate_out: rate_out_u,
            up,
            down,
            cutoff,
            width,
            half,
            taps,
            phases,
            buf: Vec::new(),
            buf_start: 0,
            n_in: 0,
            n_out: 0,
        }
    }

    #[inline]
    fn sinc(x: f64) -> f64 {
        if x.abs() < 1e-12 {
            1.0
        } else {
            let px = PI * x;
            px.sin() / px
        }
    }

    fn produce(&mut self, last_out: usize) -> Vec<f32> {
        if last_out <= self.n_out {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(last_out - self.n_out);
        let rate_in_f = self.rate_in as f64;
        let rate_out_f = self.rate_out as f64;
        if let Some(phases) = &self.phases {
            let buf_len = self.buf.len();
            for k in self.n_out..last_out {
                let centre = ((k * self.down) / self.up) as isize;
                let rel_start = centre - self.half - self.buf_start;
                let kernel = &phases[k % self.up];
                let mut acc = 0.0_f64;
                if rel_start >= 0 && (rel_start as usize + self.taps) <= buf_len {
                    let s = &self.buf[rel_start as usize..rel_start as usize + self.taps];
                    for (x, w) in s.iter().zip(kernel.iter()) {
                        acc += f64::from(*x) * *w;
                    }
                } else {
                    for (j, w) in kernel.iter().enumerate() {
                        let rel = rel_start + j as isize;
                        if rel >= 0 && rel < buf_len as isize {
                            acc += f64::from(self.buf[rel as usize]) * *w;
                        }
                    }
                }
                out.push(acc as f32);
            }
        } else {
            for k in self.n_out..last_out {
                let t = k as f64 / rate_out_f;
                let centre = (t * rate_in_f).floor() as isize;
                let mut acc = 0.0_f64;
                for off in -self.half..=(self.half + 1) {
                    let idx = centre + off;
                    let rel = idx - self.buf_start;
                    if rel < 0 || rel >= self.buf.len() as isize {
                        continue;
                    }
                    let dt = t - idx as f64 / rate_in_f;
                    if dt.abs() >= self.width {
                        continue;
                    }
                    let window = 0.5 * (1.0 + (PI * dt / self.width).cos());
                    let w =
                        2.0 * self.cutoff * Self::sinc(2.0 * self.cutoff * dt) * window / rate_in_f;
                    acc += f64::from(self.buf[rel as usize]) * w;
                }
                out.push(acc as f32);
            }
        }
        self.n_out = last_out;
        let keep_from =
            ((self.n_out as f64 / rate_out_f) * rate_in_f).floor() as isize - self.half - 1;
        let drop = (keep_from - self.buf_start).clamp(0, self.buf.len() as isize) as usize;
        if drop > 0 {
            self.buf.drain(..drop);
            self.buf_start += drop as isize;
        }
        out
    }

    pub(crate) fn feed(&mut self, samples: &[f32]) -> Vec<f32> {
        self.buf.extend_from_slice(samples);
        self.n_in += samples.len();
        let avail = self.n_in as isize - self.half - 2;
        if avail <= 0 {
            return Vec::new();
        }
        let ready = (avail as f64 * self.rate_out as f64 / self.rate_in as f64).floor() as usize;
        self.produce(ready.max(self.n_out))
    }

    pub(crate) fn flush(&mut self) -> Vec<f32> {
        let total =
            (self.n_in as f64 * self.rate_out as f64 / self.rate_in as f64).floor() as usize;
        self.produce(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn read_f32_bin(path: &Path) -> Vec<f32> {
        let bytes = std::fs::read(path).expect("fixture binary exists");
        bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    #[test]
    fn fbank_produces_expected_frames_and_bounded_buffer() {
        let mut fb = OnlineFbank::new();
        let mut frames = Vec::new();
        let chunk = [0.01_f32; 1_600];
        for _ in 0..40 {
            frames.extend(fb.feed(&chunk));
            assert!(
                fb.buf.len() < 4_000,
                "rolling buffer grew unbounded: {}",
                fb.buf.len()
            );
        }
        frames.extend(fb.flush());
        assert_eq!(frames.len() % NUM_MEL, 0);
        assert!(frames.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn matches_golden_fbank_and_resample_fixtures_when_present() {
        let fixtures = Path::new(".agents/scratch/soor-asr-bench/ref-js/test/fixtures");
        let wav = fixtures.join("wav/km_0281.wav");
        let fbank_bin = fixtures.join("km_0281.fbank.f32");
        if !wav.is_file() || !fbank_bin.is_file() {
            return;
        }
        let mut reader = hound::WavReader::open(&wav).unwrap();
        let samples: Vec<f32> = reader
            .samples::<i16>()
            .map(|s| s.unwrap() as f32 / 32768.0)
            .collect();
        let got = fbank(&samples);
        let want = read_f32_bin(&fbank_bin);
        assert_eq!(got.len(), want.len());
        let max_err = got
            .iter()
            .zip(&want)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_err < 1e-3, "fbank max_err={max_err}");

        let res_bin = fixtures.join("resample_48000_16000.f32");
        if res_bin.is_file() {
            let mut rs = Resampler::new(48_000, 16_000);
            let mut out = rs.feed(&samples[..48_000]);
            out.extend(rs.flush());
            let want_r = read_f32_bin(&res_bin);
            assert_eq!(out.len(), want_r.len());
            let r_err = out
                .iter()
                .zip(&want_r)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(r_err < 1e-5, "resampler max_err={r_err}");
        }
    }
}
