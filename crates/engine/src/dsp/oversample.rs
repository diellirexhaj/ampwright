//! Oversampling with half-band filters that take next to no time.
//!
//! All nonlinear stages run at 352.8 to 384 kHz whatever the host rate is. Besides pushing
//! aliasing down, that makes the amp models behave the same at every sample rate.
//!
//! Each filter is a pair of all-pass chains. They pass the audio band without changing its
//! level, block as well as a long symmetric filter does, and delay the guitar by a tenth of a
//! millisecond instead of almost a whole one. The price is that the very top of the band, above
//! 10 kHz, comes up to a fifth of a millisecond later than the rest. A guitar speaker plays
//! next to nothing there, and nobody hears such a difference.

use super::flush;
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

/// The values of one step for both chains, side by side for the vector unit.
type Pair = [f64; 2];

/// Coefficients of an elliptic half-band low-pass made of `2 * L` all-passes. `transition` is
/// the distance from the edge of the pass band to a quarter of the sample rate, as a share of
/// the sample rate. After Valenzuela and Constantinides, "Digital signal processing schemes for
/// efficient interpolation and decimation" (1983).
fn half_band<const L: usize>(transition: f64) -> [Pair; L] {
    let k = ((1.0 - 2.0 * transition) * PI / 4.0).tan().powi(2);
    let root = (1.0 - k * k).powf(0.25);
    let e = 0.5 * (1.0 - root) / (1.0 + root);
    let q = e * (1.0 + 2.0 * e.powi(4) + 15.0 * e.powi(8) + 150.0 * e.powi(12));
    let order = (4 * L + 1) as f64;
    let coefficient = |number: usize| {
        let angle = (number + 1) as f64 * PI / order;
        let sign = |j: i32| if j % 2 == 0 { 1.0 } else { -1.0 };
        let above: f64 = (0..12)
            .map(|j| sign(j) * q.powi(j * (j + 1)) * ((2 * j + 1) as f64 * angle).sin())
            .sum();
        let below: f64 = (1..12)
            .map(|j| sign(j) * q.powi(j * j) * ((2 * j) as f64 * angle).cos())
            .sum();
        let w = (above * q.powf(0.25) / (0.5 + below)).powi(2);
        let x = ((1.0 - w * k) * (1.0 - w / k)).sqrt() / (1.0 + w);
        (1.0 - x) / (1.0 + x)
    };
    std::array::from_fn(|i| [coefficient(2 * i), coefficient(2 * i + 1)])
}

/// Two chains of `L` all-passes next to each other.
#[derive(Clone, Debug)]
struct Chains<const L: usize> {
    coefficients: [Pair; L],
    /// The last input of every all-pass, which is the last output of the one before it.
    memory: [Pair; L],
    last: Pair,
}

impl<const L: usize> Chains<L> {
    fn new(coefficients: [Pair; L]) -> Self {
        Self {
            coefficients,
            memory: [[0.0; 2]; L],
            last: [0.0; 2],
        }
    }

    #[inline(always)]
    fn step(&mut self, mut x: Pair) -> Pair {
        for i in 0..L {
            let after = if i + 1 < L {
                self.memory[i + 1]
            } else {
                self.last
            };
            let (c, before) = (self.coefficients[i], self.memory[i]);
            let y = [
                before[0] + c[0] * (x[0] - after[0]),
                before[1] + c[1] * (x[1] - after[1]),
            ];
            self.memory[i] = x;
            x = y;
        }
        self.last = x;
        x
    }

    /// Clears denormals.
    fn settle(&mut self) {
        for pair in self.memory.iter_mut().chain([&mut self.last]) {
            *pair = pair.map(flush);
        }
    }
}

/// One 2x stage, up and down.
#[derive(Clone, Debug)]
struct HalfBand<const L: usize> {
    up: Chains<L>,
    down: Chains<L>,
}

impl<const L: usize> HalfBand<L> {
    fn new(transition: f64) -> Self {
        let chains = Chains::new(half_band(transition));
        Self {
            up: chains.clone(),
            down: chains,
        }
    }

    /// Up plus down, in samples at the lower rate of this stage and for low notes.
    fn round_trip(&self) -> f64 {
        let first = self.up.coefficients.iter().map(|c| c[0]);
        2.0 * first.map(|c| (1.0 - c) / (1.0 + c)).sum::<f64>() - 0.5
    }

    fn upsample(&mut self, input: &[f64], output: &mut [f64]) {
        for (x, out) in input.iter().zip(output.as_chunks_mut::<2>().0) {
            *out = self.up.step([*x, *x]);
        }
        self.up.settle();
    }

    fn downsample(&mut self, input: &[f64], output: &mut [f64]) {
        for (pair, out) in input.as_chunks::<2>().0.iter().zip(output) {
            let [a, b] = self.down.step([pair[1], pair[0]]);
            *out = 0.5 * (a + b);
        }
        self.down.settle();
    }

    /// Runs `f` on `slow` at twice its rate. `fast` is only room to work in.
    fn around(&mut self, slow: &mut [f64], fast: &mut [f64], f: impl FnOnce(&mut [f64])) {
        self.upsample(slow, fast);
        f(fast);
        self.downsample(fast, slow);
    }
}

/// Converts short blocks to the internal rate and back.
#[derive(Clone, Debug)]
pub struct Oversampler {
    /// The first stage decides how close to the top of the audio band the filter can work. It is
    /// there at 44.1 and 48 kHz.
    first: Option<HalfBand<4>>,
    /// The others have far more room and can be short. This one is there up to 96 kHz.
    second: Option<HalfBand<2>>,
    third: HalfBand<2>,
    /// Pads the total delay to a whole number of base-rate samples.
    pad: [f64; MAX_FACTOR],
    pad_len: usize,
    pad_pos: usize,
    /// Blocks at 2, 4 and 8 times the lowest rate.
    scratch: [Vec<f64>; 3],
    factor: usize,
    latency: usize,
}

impl Oversampler {
    /// `max_block` is the largest number of base-rate samples per call.
    pub fn new(rate: f64, max_block: usize) -> Self {
        let factor = factor_for(rate);
        let first = (factor == 8).then(|| HalfBand::new(0.04));
        let second = (factor >= 4).then(|| HalfBand::new(0.14));
        let third = HalfBand::new(0.19);
        // In samples at the internal rate.
        let delay = first.as_ref().map_or(0.0, |s| 8.0 * s.round_trip())
            + second.as_ref().map_or(0.0, |s| 4.0 * s.round_trip())
            + 2.0 * third.round_trip();
        let latency = (delay / factor as f64 - 0.05).ceil().max(0.0);
        let block = max_block * factor;
        Self {
            first,
            second,
            third,
            pad: [0.0; MAX_FACTOR],
            pad_len: (latency * factor as f64 - delay).round().max(0.0) as usize,
            pad_pos: 0,
            scratch: [vec![0.0; block / 4], vec![0.0; block / 2], vec![0.0; block]],
            factor,
            latency: latency as usize,
        }
    }

    pub fn factor(&self) -> usize {
        self.factor
    }

    /// Delay of a round trip in base-rate samples.
    pub fn latency(&self) -> usize {
        self.latency
    }

    /// Upsamples `buf`, runs `f` on the fast signal and writes the downsampled result back.
    pub fn process(&mut self, buf: &mut [f64], f: impl FnOnce(&mut [f64])) {
        let len = buf.len() * self.factor;
        let [twice, four, eight] = &mut self.scratch;
        let fastest = |slow: &mut [f64]| {
            self.third.around(slow, &mut eight[..len], |fast| {
                f(fast);
                if self.pad_len > 0 {
                    for x in fast {
                        std::mem::swap(x, &mut self.pad[self.pad_pos]);
                        self.pad_pos = (self.pad_pos + 1) % self.pad_len;
                    }
                }
            });
        };
        match (&mut self.first, &mut self.second) {
            (Some(first), Some(second)) => first.around(buf, &mut twice[..len / 4], |slow| {
                second.around(slow, &mut four[..len / 2], fastest);
            }),
            (None, Some(second)) => second.around(buf, &mut four[..len / 2], fastest),
            _ => fastest(buf),
        }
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

    /// Level in dB and delay in samples of a sine after a round trip.
    fn round_trip(rate: f64, freq: f64) -> (f64, f64) {
        let mut os = Oversampler::new(rate, 32);
        let step = 2.0 * PI * freq / rate;
        let mut out: Vec<f64> = (0..8192).map(|n| (step * n as f64).sin()).collect();
        for block in out.chunks_mut(32) {
            os.process(block, |_| {});
        }
        let (mut re, mut im) = (0.0, 0.0);
        for (n, x) in out.iter().enumerate().skip(4096) {
            // A window, because the end does not fit the length of a wave.
            let window = 1.0 - (2.0 * PI * n as f64 / 4096.0).cos();
            re += window * x * (step * n as f64).sin();
            im += window * x * (step * n as f64).cos();
        }
        let level = 20.0 * ((re * re + im * im).sqrt() / 2048.0).log10();
        let period = rate / freq;
        let phase = -im.atan2(re) / step;
        let expected = os.latency() as f64;
        (
            level,
            phase + ((expected - phase) / period).round() * period,
        )
    }

    #[test]
    fn a_round_trip_changes_nothing_but_the_time() {
        for rate in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 176_400.0, 192_000.0] {
            let latency = Oversampler::new(rate, 32).latency() as f64;
            let milliseconds = |samples: f64| 1000.0 * samples / rate;
            println!(
                "{rate} Hz: {latency} samples, {:.3} ms",
                milliseconds(latency)
            );
            assert!(
                milliseconds(latency) < 0.13,
                "the filters have become slower"
            );
            for (freq, limit_ms) in [
                (500.0, 0.002),
                (2000.0, 0.002),
                (5000.0, 0.002),
                (10_000.0, 0.01),
                (15_000.0, 0.025),
                (18_000.0, f64::MAX),
            ] {
                let (level, delay) = round_trip(rate, freq);
                let late = milliseconds(delay - latency);
                println!("  {freq:>7} Hz: {level:+.4} dB, {late:+.4} ms");
                assert!(level.abs() < 0.01, "{rate} Hz, {freq} Hz: {level:.3} dB");
                assert!(late.abs() < limit_ms, "{rate} Hz, {freq} Hz: {late:.4} ms");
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
