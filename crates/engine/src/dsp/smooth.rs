//! Parameter smoothing.

use super::one_pole_coeff;

/// How many base-rate samples share one set of control values. Boundaries are counted from
/// the start of the chain and not from the host's blocks, so block size never changes the sound.
pub const CONTROL_BLOCK: usize = 32;

/// Moves towards a target once per control block.
#[derive(Clone, Copy, Debug)]
pub struct Smoothed {
    value: f64,
    target: f64,
    coeff: f64,
}

impl Smoothed {
    pub fn new(value: f64, seconds: f64, rate: f64) -> Self {
        Self {
            value,
            target: value,
            coeff: one_pole_coeff(seconds, rate / CONTROL_BLOCK as f64),
        }
    }

    pub fn set(&mut self, target: f64) {
        self.target = target;
    }

    /// Advances one control block. Returns true while the value is still moving.
    #[inline]
    pub fn step(&mut self) -> bool {
        if self.value == self.target {
            return false;
        }
        self.value += (self.target - self.value) * self.coeff;
        if (self.target - self.value).abs() <= 1e-5 * (1.0 + self.target.abs()) {
            self.value = self.target;
        }
        true
    }

    #[inline]
    pub fn get(&self) -> f64 {
        self.value
    }

    pub fn target(&self) -> f64 {
        self.target
    }
}

/// A smoothed value that moves in a straight line within each control block. Gains need this:
/// steps of 32 samples would be audible as zipper noise.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    smoothed: Smoothed,
    value: f64,
    step: f64,
    per_sample: f64,
}

impl Ramp {
    /// `factor` is the oversampling factor of the signal the ramp is applied to; `rate` is
    /// always the base rate.
    pub fn new(value: f64, seconds: f64, rate: f64, factor: usize) -> Self {
        Self {
            smoothed: Smoothed::new(value, seconds, rate),
            value,
            step: 0.0,
            per_sample: 1.0 / (CONTROL_BLOCK * factor) as f64,
        }
    }

    pub fn set(&mut self, target: f64) {
        self.smoothed.set(target);
    }

    /// Starts the next control block.
    #[inline]
    pub fn control(&mut self) {
        // Starting from the exact end value keeps rounding errors from adding up.
        self.value = self.smoothed.get();
        self.smoothed.step();
        self.step = (self.smoothed.get() - self.value) * self.per_sample;
    }

    pub fn target(&self) -> f64 {
        self.smoothed.target()
    }

    /// True when the ramp rests at this value.
    pub fn is_at(&self, value: f64) -> bool {
        self.value == value && self.step == 0.0 && self.smoothed.target() == value
    }

    /// The value for the next sample.
    #[inline]
    pub fn advance(&mut self) -> f64 {
        self.value += self.step;
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaches_the_target_and_stops() {
        let mut s = Smoothed::new(0.0, 0.02, 48_000.0);
        s.set(1.0);
        let mut last = 0.0;
        let mut steps = 0;
        while s.step() {
            assert!(s.get() >= last && s.get() <= 1.0);
            last = s.get();
            steps += 1;
            assert!(steps < 1000);
        }
        assert_eq!(s.get(), 1.0);
    }
}
