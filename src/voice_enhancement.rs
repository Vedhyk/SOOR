//! Local 16 kHz dictation only. Estimate stationary noise from a bounded
//! sample of the clip, then apply a soft spectral gain with overlap-add.
use rustfft::{FftPlanner, num_complex::Complex32};
const N: usize = 512;
const STEP: usize = N / 2;

type Transform = std::sync::Arc<dyn rustfft::Fft<f32>>;
static PLAN: std::sync::LazyLock<(Transform, Transform, [f32; N])> =
    std::sync::LazyLock::new(|| {
        let mut planner = FftPlanner::new();
        (
            planner.plan_fft_forward(N),
            planner.plan_fft_inverse(N),
            std::array::from_fn(|i| (i as f32 * std::f32::consts::PI / N as f32).sin()),
        )
    });

pub(crate) fn enhance(input: Vec<f32>) -> Vec<f32> {
    if input.len() < 8000 || input.iter().any(|x| !x.is_finite()) {
        return input;
    }
    // Immutable FFT plans and window are shared. Scratch and signal data
    // remain local to the current clip.
    let (forward, inverse, window) = &*PLAN;
    let mut frame = [Complex32::default(); N];
    let mut scratch = vec![
        Complex32::default();
        forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len())
    ];
    let mut noise = [0.; STEP + 1];
    let frames = (input.len() - N) / STEP + 1;
    let count = frames.min(160);
    let mut levels = vec![0.; count * (STEP + 1)];
    // Never assume the first syllable is background noise.
    for i in 0..count {
        let offset = i * (frames - 1) / (count - 1) * STEP;
        for j in 0..N {
            frame[j] = Complex32::from(input[offset + j] * window[j]);
        }
        forward.process_with_scratch(&mut frame, &mut scratch);
        for (bin, values) in levels.chunks_exact_mut(count).enumerate() {
            values[i] = frame[bin].norm_sqr();
        }
    }
    for (level, values) in noise.iter_mut().zip(levels.chunks_exact_mut(count)) {
        *level = *values.select_nth_unstable_by(count / 5, f32::total_cmp).1;
    }
    // Each bin spans 31.25 Hz. Reserve strong attenuation for clips
    // dominated by sustained rumble under 100 Hz, excluding DC.
    let floor = noise[1..].iter().sum::<f32>();
    if floor < 0.02 {
        return input;
    }
    let rumble = noise[1..4].iter().sum::<f32>() > 0.6 * floor;
    let (strength, cutoff, slope) = if rumble {
        (12., 220., 3)
    } else {
        (1.5, 125., 2)
    };
    let mut out = vec![0.; input.len()];
    let mut gains = [1.; STEP + 1];
    for offset in (0..input.len() + STEP).step_by(STEP) {
        for j in 0..N {
            let sample = input
                .get((offset + j).wrapping_sub(STEP))
                .copied()
                .unwrap_or_default();
            frame[j] = Complex32::from(sample * window[j]);
        }
        forward.process_with_scratch(&mut frame, &mut scratch);
        for k in 0..=STEP {
            let power = frame[k].norm_sqr();
            let gain = (power / (power + strength * noise[k] + 1e-15)).max(0.12);
            // Fast attack preserves consonants. Slower decay limits pumping.
            gains[k] = gain.max(0.65 * gains[k] + 0.35 * gain);
        }
        for k in 0..=STEP {
            let smooth =
                (gains[k.saturating_sub(1)] + 2. * gains[k] + gains[(k + 1).min(STEP)]) * 0.25;
            let hz = k as f32 * 16000. / N as f32;
            let weight = smooth * (hz / cutoff).min(1.).powi(slope) / N as f32;
            frame[k] *= weight;
            if k != 0 && k != STEP {
                frame[N - k] *= weight;
            }
        }
        inverse.process_with_scratch(&mut frame, &mut scratch);
        for j in 0..N {
            if let Some(y) = out.get_mut((offset + j).wrapping_sub(STEP)) {
                *y += frame[j].re * window[j];
            }
        }
    }
    let peak = out.iter().fold(0f32, |p, x| p.max(x.abs()));
    if peak < 1e-6 || !out.iter().all(|x| x.is_finite()) {
        return input;
    }
    let gain = (0.8 / peak).min(3.);
    for x in &mut out {
        *x *= gain;
    }
    out
}

#[test]
fn voice_enhancement_preserves_short_clips_and_silence() {
    for v in [vec![0.; 16001], vec![0.2; 2700]] {
        assert_eq!(enhance(v.clone()), v);
    }
}

#[test]
fn voice_enhancement_reduces_rumble_relative_to_speech() {
    let tone = |i: usize, f: f32| (i as f32 * f * std::f32::consts::TAU / 16000.).sin();
    let input: Vec<_> = (0..32000)
        .map(|i| 0.1 * tone(i, 50.) + if i < 16000 { 0.1 * tone(i, 500.) } else { 0. })
        .collect();
    let output = enhance(input);
    assert_eq!(output.len(), 32000);
    assert!(output.iter().all(|x| x.abs() <= 1.));
    let projection = |f| {
        output[..16000]
            .iter()
            .enumerate()
            .map(|(i, x)| x * tone(i, f))
            .sum::<f32>()
            .abs()
    };
    assert!(projection(500.) > 5. * projection(50.));
}
