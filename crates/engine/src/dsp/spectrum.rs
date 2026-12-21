//! Offline spectrum helpers for measurements and for designing cabinet responses.

use realfft::RealFftPlanner;
use realfft::num_complex::Complex;
use std::f64::consts::PI;

/// Hann-windowed power spectrum with amplitude calibration: a sine of amplitude 1 reads 1.0
/// at its bin when it falls on the bin centre.
pub fn amplitude_spectrum(signal: &[f64]) -> Vec<f64> {
    let n = signal.len();
    let mut planner = RealFftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(n);
    let mut input: Vec<f64> = signal
        .iter()
        .enumerate()
        .map(|(i, x)| x * 0.5 * (1.0 - (2.0 * PI * i as f64 / n as f64).cos()))
        .collect();
    let mut out = fft.make_output_vec();
    fft.process(&mut input, &mut out)
        .expect("buffer sizes come from the plan");
    out.iter().map(|c| c.norm() * 4.0 / n as f64).collect()
}

/// Level in dB (0 dB = sine of amplitude 1) of one frequency, measured with a
/// Blackman-Harris window whose side lobes are below -92 dB.
pub fn tone_level(signal: &[f64], freq: f64, rate: f64) -> f64 {
    let n = signal.len() as f64;
    let (mut re, mut im, mut sum) = (0.0, 0.0, 0.0);
    for (i, x) in signal.iter().enumerate() {
        let p = 2.0 * PI * i as f64 / n;
        let w = 0.35875 - 0.48829 * p.cos() + 0.14128 * (2.0 * p).cos() - 0.01168 * (3.0 * p).cos();
        let (s, c) = (2.0 * PI * freq * i as f64 / rate).sin_cos();
        re += w * x * c;
        im += w * x * s;
        sum += w;
    }
    super::gain_to_db(2.0 * re.hypot(im) / sum)
}

/// Magnitude of an impulse response at one frequency.
pub fn response_at(ir: &[f32], freq: f64, rate: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in ir.iter().enumerate() {
        let (s, c) = (2.0 * PI * freq * i as f64 / rate).sin_cos();
        re += *x as f64 * c;
        im += *x as f64 * s;
    }
    re.hypot(im)
}

/// Builds the minimum-phase impulse response whose magnitude follows `magnitude(freq)`, by
/// folding the real cepstrum. `len` samples are returned, the last eighth faded out.
pub fn minimum_phase_ir(rate: f64, len: usize, magnitude: impl Fn(f64) -> f64) -> Vec<f32> {
    // Much longer than the result, so that the cepstrum does not wrap around.
    let n = (len * 4).next_power_of_two().max(4096);
    let mut planner = RealFftPlanner::<f64>::new();
    let inverse = planner.plan_fft_inverse(n);
    let forward = planner.plan_fft_forward(n);

    let mut log_mag: Vec<Complex<f64>> = (0..=n / 2)
        .map(|i| {
            let m = magnitude(i as f64 * rate / n as f64).max(1e-6);
            Complex::new(m.ln() / n as f64, 0.0)
        })
        .collect();
    let mut cepstrum = inverse.make_output_vec();
    inverse
        .process(&mut log_mag, &mut cepstrum)
        .expect("buffer sizes come from the plan");

    for x in &mut cepstrum[1..n / 2] {
        *x *= 2.0;
    }
    cepstrum[n / 2 + 1..].fill(0.0);

    let mut spectrum = forward.make_output_vec();
    forward
        .process(&mut cepstrum, &mut spectrum)
        .expect("buffer sizes come from the plan");
    for c in &mut spectrum {
        *c = c.exp() / n as f64;
    }
    // The first and last bins of a real signal's spectrum are real by definition; rounding
    // leaves a tiny imaginary part that the inverse transform refuses.
    spectrum[0].im = 0.0;
    spectrum[n / 2].im = 0.0;
    let mut ir = inverse.make_output_vec();
    inverse
        .process(&mut spectrum, &mut ir)
        .expect("buffer sizes come from the plan");

    ir.truncate(len);
    let mut ir: Vec<f32> = ir.into_iter().map(|x| x as f32).collect();
    fade_tail(&mut ir, len / 8);
    ir
}

/// Fades the last `n` samples to zero with a raised cosine.
pub fn fade_tail(ir: &mut [f32], n: usize) {
    let start = ir.len().saturating_sub(n);
    for (i, x) in ir[start..].iter_mut().enumerate() {
        *x *= (0.5 + 0.5 * (PI * i as f64 / n as f64).cos()) as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::gain_to_db;

    #[test]
    fn tone_level_reads_a_known_sine() {
        let x: Vec<f64> = (0..48_000)
            .map(|n| 0.1 * (2.0 * PI * 1234.5 * n as f64 / 48_000.0).sin())
            .collect();
        assert!((tone_level(&x, 1234.5, 48_000.0) + 20.0).abs() < 0.01);
        assert!(tone_level(&x, 5000.0, 48_000.0) < -110.0);
    }

    #[test]
    fn minimum_phase_response_has_the_requested_magnitude() {
        let shape =
            |f: f64| 1.0 / (1.0 + (f / 3000.0).powi(4)).sqrt() * (f / 100.0).clamp(0.01, 1.0);
        let ir = minimum_phase_ir(48_000.0, 4096, shape);
        for f in [120.0, 400.0, 1000.0, 3000.0, 6000.0] {
            let err = gain_to_db(response_at(&ir, f, 48_000.0)) - gain_to_db(shape(f));
            assert!(err.abs() < 0.3, "{f} Hz is off by {err:.2} dB");
        }
        let energy = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>();
        assert!(
            energy(&ir[..64]) > 0.8 * energy(&ir),
            "energy must come first"
        );
    }
}
