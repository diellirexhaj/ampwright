//! Offline sample-rate conversion for impulse responses and audio files.

use std::f64::consts::PI;

/// Windowed-sinc interpolation. Slow but accurate, and only ever used outside the audio thread.
pub fn resample(input: &[f32], from: f64, to: f64) -> Vec<f32> {
    if input.is_empty() || (from - to).abs() < 1e-6 {
        return input.to_vec();
    }
    const ZEROS: f64 = 32.0;
    let ratio = to / from;
    let cutoff = ratio.min(1.0) * 0.97;
    let half = ZEROS / cutoff;
    let len = (input.len() as f64 * ratio).ceil() as usize;
    (0..len)
        .map(|n| {
            let centre = n as f64 / ratio;
            let first = (centre - half).ceil().max(0.0) as usize;
            let last = ((centre + half).floor() as usize).min(input.len() - 1);
            let mut sum = 0.0;
            for (i, x) in input[first..=last].iter().enumerate() {
                let d = (first + i) as f64 - centre;
                let window = 0.5 + 0.5 * (PI * d / half).cos();
                let p = PI * d * cutoff;
                let sinc = if p.abs() < 1e-9 { 1.0 } else { p.sin() / p };
                sum += *x as f64 * sinc * window * cutoff;
            }
            sum as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sine_survives_conversion_between_common_rates() {
        for (from, to) in [
            (44_100.0, 48_000.0),
            (96_000.0, 44_100.0),
            (48_000.0, 192_000.0),
        ] {
            let sine = |rate: f64, n: usize| (2.0 * PI * 1000.0 * n as f64 / rate).sin();
            let x: Vec<f32> = (0..8000).map(|n| sine(from, n) as f32).collect();
            let y = resample(&x, from, to);
            for (n, v) in y.iter().enumerate().take(y.len() - 1000).skip(1000) {
                assert!(
                    (*v as f64 - sine(to, n)).abs() < 2e-3,
                    "{from} to {to}, sample {n}"
                );
            }
        }
    }

    #[test]
    fn empty_input_stays_empty() {
        assert!(resample(&[], 44_100.0, 48_000.0).is_empty());
    }
}
