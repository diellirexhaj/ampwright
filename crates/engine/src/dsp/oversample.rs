//! Oversampling with linear-phase half-band filters.
//!
//! All nonlinear stages run at 352.8 to 384 kHz whatever the host rate is. Besides pushing
//! aliasing down, that makes the amp models behave the same at every sample rate.

use std::f64::consts::PI;

/// The lowest internal rate the oversampler aims for.
pub const MIN_INTERNAL_RATE: f64 = 352_800.0;
const MAX_FACTOR: usize = 8;

/// How often the audio has to be oversampled at this host rate: 8, 4 or 2.
pub fn factor_for(rate: f64) -> usize {
    let mut factor = 2;
    while factor < MAX_FACTOR && rate * (factor as f64) < MIN_INTERNAL_RATE * 0.99 {
        factor *= 2;
    }
    factor
}

/// Dot product written with independent lanes so that the compiler can vectorise it.
#[inline]
fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut lanes = [0f64; 4];
    let (a4, a_rest) = a.as_chunks::<4>();
    let (b4, b_rest) = b.as_chunks::<4>();
    for (x, y) in a4.iter().zip(b4) {
        for i in 0..4 {
            lanes[i] += x[i] * y[i];
        }
    }
    let rest: f64 = a_rest.iter().zip(b_rest).map(|(x, y)| x * y).sum();
    lanes.iter().sum::<f64>() + rest
}

/// History that is written twice so that the last `len` samples are always one slice.
#[derive(Clone, Debug)]
struct History {
    buf: Vec<f64>,
    len: usize,
    pos: usize,
}

impl History {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; 2 * len],
            len,
            pos: 0,
        }
    }

    /// Adds a sample and returns the history, oldest first.
    #[inline]
    fn push(&mut self, x: f64) -> &[f64] {
        self.buf[self.pos] = x;
        self.buf[self.pos + self.len] = x;
        self.pos += 1;
        let window = &self.buf[self.pos..self.pos + self.len];
        if self.pos == self.len {
            self.pos = 0;
        }
        window
    }
}

/// The non-trivial taps of a half-band low-pass of length `4k + 3` with unity DC gain. All
/// other taps are zero except the centre, which is 1/2.
fn half_band_taps(k: usize) -> Vec<f64> {
    const BETA: f64 = 8.5; // Kaiser window, about 88 dB of stop-band attenuation
    let centre = (2 * k + 1) as f64;
    let mut taps: Vec<f64> = (0..2 * k + 2)
        .map(|j| {
            let d = (2 * j) as f64 - centre;
            let ideal = (PI * d / 2.0).sin() / (PI * d);
            let r = d / (centre + 1.0);
            ideal * bessel_i0(BETA * (1.0 - r * r).sqrt()) / bessel_i0(BETA)
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    taps.iter_mut().for_each(|t| *t *= 0.5 / sum);
    taps
}

fn bessel_i0(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..40 {
        term *= (x / (2.0 * n as f64)).powi(2);
        sum += term;
    }
    sum
}

/// One 2x stage, up and down.
#[derive(Clone, Debug)]
struct HalfBand {
    taps: Vec<f64>,
    up: History,
    down_even: History,
    down_odd: History,
    k: usize,
}

impl HalfBand {
    fn new(k: usize) -> Self {
        let taps = half_band_taps(k);
        let n = taps.len();
        Self {
            taps,
            up: History::new(n),
            down_even: History::new(n),
            down_odd: History::new(n),
            k,
        }
    }

    /// Up plus down, in samples at the lower rate of this stage.
    fn round_trip(&self) -> usize {
        2 * self.k + 1
    }

    fn upsample(&mut self, input: &[f64], output: &mut [f64]) {
        let n = self.taps.len();
        for (x, out) in input.iter().zip(output.as_chunks_mut::<2>().0) {
            let hist = self.up.push(*x);
            // The filter is symmetric, so the time order of the history does not matter here.
            out[0] = 2.0 * dot(&self.taps, hist);
            out[1] = hist[n - 1 - self.k];
        }
    }

    fn downsample(&mut self, input: &[f64], output: &mut [f64]) {
        let n = self.taps.len();
        for (pair, out) in input.as_chunks::<2>().0.iter().zip(output) {
            let odd = self.down_odd.buf[(self.down_odd.pos + n - 1 - self.k) % n];
            let even = self.down_even.push(pair[0]);
            *out = dot(&self.taps, even) + 0.5 * odd;
            self.down_odd.push(pair[1]);
        }
    }
}

/// Converts short blocks to the internal rate and back.
#[derive(Clone, Debug)]
pub struct Oversampler {
    stages: Vec<HalfBand>,
    /// Pads the total delay to a whole number of base-rate samples.
    pad: History,
    pad_len: usize,
    scratch: Vec<Vec<f64>>,
    latency: usize,
}

impl Oversampler {
    /// `max_block` is the largest number of base-rate samples per call.
    pub fn new(rate: f64, max_block: usize) -> Self {
        let factor = factor_for(rate);
        // The first stage decides how close to the top of the audio band the filter can work;
        // later stages have far more room and can be short.
        let lengths: &[usize] = match factor {
            2 => &[7],
            4 => &[9, 3],
            _ => &[15, 5, 3],
        };
        let stages: Vec<HalfBand> = lengths.iter().map(|&k| HalfBand::new(k)).collect();
        let fast_delay: usize = stages
            .iter()
            .enumerate()
            .map(|(i, s)| s.round_trip() * (factor >> i))
            .sum();
        let pad_len = (factor - fast_delay % factor) % factor;
        Self {
            latency: (fast_delay + pad_len) / factor,
            pad: History::new(pad_len.max(1)),
            pad_len,
            scratch: (0..=stages.len())
                .map(|i| vec![0.0; max_block << i])
                .collect(),
            stages,
        }
    }

    pub fn factor(&self) -> usize {
        1 << self.stages.len()
    }

    /// Delay of a round trip in base-rate samples.
    pub fn latency(&self) -> usize {
        self.latency
    }

    /// Upsamples `buf`, runs `f` on the fast signal and writes the downsampled result back.
    pub fn process(&mut self, buf: &mut [f64], f: impl FnOnce(&mut [f64])) {
        let n = buf.len();
        self.scratch[0][..n].copy_from_slice(buf);
        for (i, stage) in self.stages.iter_mut().enumerate() {
            let (low, high) = self.scratch.split_at_mut(i + 1);
            stage.upsample(&low[i][..n << i], &mut high[0][..n << (i + 1)]);
        }
        let top = self.stages.len();
        let fast = &mut self.scratch[top][..n << top];
        f(fast);
        if self.pad_len > 0 {
            for x in fast {
                *x = self.pad.push_delayed(*x);
            }
        }
        for (i, stage) in self.stages.iter_mut().enumerate().rev() {
            let (low, high) = self.scratch.split_at_mut(i + 1);
            stage.downsample(&high[0][..n << (i + 1)], &mut low[i][..n << i]);
        }
        buf.copy_from_slice(&self.scratch[0][..n]);
    }
}

impl History {
    /// Delays by exactly `len` samples.
    #[inline]
    fn push_delayed(&mut self, x: f64) -> f64 {
        let out = self.buf[self.pos];
        self.push(x);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::spectrum::tone_level;

    #[test]
    fn factors_keep_the_internal_rate_constant() {
        assert_eq!(factor_for(44_100.0), 8);
        assert_eq!(factor_for(48_000.0), 8);
        assert_eq!(factor_for(88_200.0), 4);
        assert_eq!(factor_for(96_000.0), 4);
        assert_eq!(factor_for(176_400.0), 2);
        assert_eq!(factor_for(192_000.0), 2);
    }

    #[test]
    fn a_round_trip_is_a_pure_delay() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut os = Oversampler::new(rate, 32);
            let input: Vec<f64> = (0..4096)
                .map(|n| {
                    let t = n as f64 / rate;
                    (2.0 * PI * 440.0 * t).sin() + 0.3 * (2.0 * PI * 9000.0 * t).sin()
                })
                .collect();
            let mut out = input.clone();
            for block in out.chunks_mut(32) {
                os.process(block, |_| {});
            }
            let d = os.latency();
            for n in 1000..4000 {
                assert!(
                    (out[n] - input[n - d]).abs() < 2e-3,
                    "{rate} Hz, sample {n}"
                );
            }
        }
    }

    #[test]
    fn images_are_rejected() {
        let rate = 48_000.0;
        let mut os = Oversampler::new(rate, 32);
        let mut fast = Vec::new();
        for start in (0..48_000).step_by(32) {
            let mut block: Vec<f64> = (start..start + 32)
                .map(|n| (2.0 * PI * 15_000.0 * n as f64 / rate).sin())
                .collect();
            os.process(&mut block, |b| fast.extend_from_slice(b));
        }
        let fast = &fast[fast.len() / 2..];
        for image in [33_000.0, 63_000.0, 81_000.0, 111_000.0, 159_000.0] {
            let level = tone_level(fast, image, 384_000.0);
            assert!(level < -80.0, "image at {image} Hz is {level:.1} dB");
        }
    }
}
