//! Second-order and first-order filters in double precision. The amp models run at up to
//! 384 kHz, where single-precision direct forms are too noisy for low corner frequencies.

use super::flush;
use std::f64::consts::{PI, SQRT_2};

/// Normalised biquad coefficients (`a0` = 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

pub const BUTTERWORTH_Q: f64 = SQRT_2 / 2.0;

impl Coeffs {
    pub const UNITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn new(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// Bilinear transform of `(b0 s² + b1 s + b2) / (a0 s² + a1 s + a2)` where `s` is scaled
    /// so that `s = j` lands exactly on `freq`.
    pub fn from_analog(b: [f64; 3], a: [f64; 3], freq: f64, rate: f64) -> Self {
        let k = 1.0 / (PI * clamp_freq(freq, rate) / rate).tan();
        let k2 = k * k;
        Self::new(
            b[0] * k2 + b[1] * k + b[2],
            2.0 * (b[2] - b[0] * k2),
            b[0] * k2 - b[1] * k + b[2],
            a[0] * k2 + a[1] * k + a[2],
            2.0 * (a[2] - a[0] * k2),
            a[0] * k2 - a[1] * k + a[2],
        )
    }

    pub fn lowpass(freq: f64, q: f64, rate: f64) -> Self {
        Self::from_analog([0.0, 0.0, 1.0], [1.0, 1.0 / q, 1.0], freq, rate)
    }

    pub fn highpass(freq: f64, q: f64, rate: f64) -> Self {
        Self::from_analog([1.0, 0.0, 0.0], [1.0, 1.0 / q, 1.0], freq, rate)
    }

    pub fn bandpass(freq: f64, q: f64, rate: f64) -> Self {
        Self::from_analog([0.0, 1.0 / q, 0.0], [1.0, 1.0 / q, 1.0], freq, rate)
    }

    pub fn allpass(freq: f64, q: f64, rate: f64) -> Self {
        Self::from_analog([1.0, -1.0 / q, 1.0], [1.0, 1.0 / q, 1.0], freq, rate)
    }

    pub fn peak(freq: f64, gain_db: f64, q: f64, rate: f64) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        Self::from_analog([1.0, a / q, 1.0], [1.0, 1.0 / (a * q), 1.0], freq, rate)
    }

    pub fn low_shelf(freq: f64, gain_db: f64, rate: f64) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        let r = a.sqrt() * SQRT_2;
        Self::from_analog([a, a * r, a * a], [a, r, 1.0], freq, rate)
    }

    pub fn high_shelf(freq: f64, gain_db: f64, rate: f64) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        let r = a.sqrt() * SQRT_2;
        Self::from_analog([a * a, a * r, a], [1.0, r, a], freq, rate)
    }

    pub fn lowpass1(freq: f64, rate: f64) -> Self {
        Self::first_order(0.0, 1.0, freq, rate)
    }

    pub fn highpass1(freq: f64, rate: f64) -> Self {
        Self::first_order(1.0, 0.0, freq, rate)
    }

    /// First-order shelf going from `low` gain to `high` gain (linear) with its pole at `freq`.
    pub fn shelf1(low: f64, high: f64, freq: f64, rate: f64) -> Self {
        Self::first_order(high, low, freq, rate)
    }

    /// `(b0 s + b1) / (s + 1)`
    fn first_order(b0: f64, b1: f64, freq: f64, rate: f64) -> Self {
        let k = 1.0 / (PI * clamp_freq(freq, rate) / rate).tan();
        Self::new(b0 * k + b1, b1 - b0 * k, 0.0, k + 1.0, 1.0 - k, 0.0)
    }

    pub fn scaled(mut self, gain: f64) -> Self {
        self.b0 *= gain;
        self.b1 *= gain;
        self.b2 *= gain;
        self
    }

    /// Magnitude of the response at `freq`.
    pub fn magnitude(&self, freq: f64, rate: f64) -> f64 {
        let w = 2.0 * PI * freq / rate;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let num = (self.b0 + self.b1 * c1 + self.b2 * c2).hypot(self.b1 * s1 + self.b2 * s2);
        let den = (1.0 + self.a1 * c1 + self.a2 * c2).hypot(self.a1 * s1 + self.a2 * s2);
        num / den
    }
}

fn clamp_freq(freq: f64, rate: f64) -> f64 {
    freq.clamp(0.01, 0.49 * rate)
}

/// Transposed direct form II biquad.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    pub c: Coeffs,
    s1: f64,
    s2: f64,
}

impl Biquad {
    pub fn new(c: Coeffs) -> Self {
        Self {
            c,
            s1: 0.0,
            s2: 0.0,
        }
    }

    #[inline]
    pub fn tick(&mut self, x: f64) -> f64 {
        let y = self.c.b0 * x + self.s1;
        self.s1 = self.c.b1 * x - self.c.a1 * y + self.s2;
        self.s2 = self.c.b2 * x - self.c.a2 * y;
        y
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        for x in buf {
            *x = self.tick(*x);
        }
    }

    /// Clears denormals; call once per control block.
    #[inline]
    pub fn settle(&mut self) {
        self.s1 = flush(self.s1);
        self.s2 = flush(self.s2);
    }

    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
}

/// A [`Biquad`] for coefficients of first order. It gives the same result with half the work,
/// which counts in the amps, where a dozen of them run at the high rate.
#[derive(Clone, Copy, Debug)]
pub struct FirstOrder {
    c: Coeffs,
    s: f64,
}

impl FirstOrder {
    pub fn new(c: Coeffs) -> Self {
        debug_assert!(c.b2 == 0.0 && c.a2 == 0.0);
        Self { c, s: 0.0 }
    }

    #[inline]
    pub fn tick(&mut self, x: f64) -> f64 {
        let y = self.c.b0 * x + self.s;
        self.s = self.c.b1 * x - self.c.a1 * y;
        y
    }

    /// Clears denormals; call once per control block.
    #[inline]
    pub fn settle(&mut self) {
        self.s = flush(self.s);
    }
}

/// State-variable filter (topology-preserving transform). Its corner can be moved on every
/// sample without clicks, which the wah and the crossovers of the rotary need.
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    ic1: f64,
    ic2: f64,
}

/// Low-pass, band-pass (peak gain Q) and high-pass outputs of one [`Svf`] step.
#[derive(Clone, Copy, Debug)]
pub struct SvfOut {
    pub low: f64,
    pub band: f64,
    pub high: f64,
}

impl Svf {
    /// `g` = tan(pi f / rate), `k` = 1 / Q
    #[inline]
    pub fn tick(&mut self, x: f64, g: f64, k: f64) -> SvfOut {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        SvfOut {
            low: v2,
            band: v1,
            high: x - k * v1 - v2,
        }
    }

    pub fn settle(&mut self) {
        self.ic1 = flush(self.ic1);
        self.ic2 = flush(self.ic2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::gain_to_db;

    fn db(c: Coeffs, f: f64) -> f64 {
        gain_to_db(c.magnitude(f, 48_000.0))
    }

    #[test]
    fn standard_shapes_have_the_expected_gains() {
        let r = 48_000.0;
        assert!((db(Coeffs::lowpass(1000.0, BUTTERWORTH_Q, r), 1000.0) + 3.01).abs() < 0.02);
        assert!((db(Coeffs::highpass(1000.0, BUTTERWORTH_Q, r), 1000.0) + 3.01).abs() < 0.02);
        assert!((db(Coeffs::peak(2000.0, 6.0, 1.0, r), 2000.0) - 6.0).abs() < 0.01);
        assert!(db(Coeffs::peak(2000.0, 6.0, 1.0, r), 20.0).abs() < 0.01);
        assert!((db(Coeffs::low_shelf(300.0, 5.0, r), 5.0) - 5.0).abs() < 0.05);
        assert!((db(Coeffs::high_shelf(3000.0, -7.0, r), 23_000.0) + 7.0).abs() < 0.1);
        assert!((db(Coeffs::shelf1(1.0, 2.0, 500.0, r), 23_900.0) - 6.02).abs() < 0.02);
        assert!(db(Coeffs::allpass(700.0, 0.7, r), 3000.0).abs() < 1e-9);
    }

    #[test]
    fn the_running_filter_matches_its_formula() {
        let rate = 48_000.0;
        let c = Coeffs::peak(1500.0, 9.0, 2.0, rate);
        let mut f = Biquad::new(c);
        let freq = 1500.0;
        let mut peak = 0f64;
        for n in 0..48_000 {
            let y = f.tick((2.0 * PI * freq * n as f64 / rate).sin());
            if n > 24_000 {
                peak = peak.max(y.abs());
            }
        }
        assert!((peak - c.magnitude(freq, rate)).abs() < 0.01);
    }
}
