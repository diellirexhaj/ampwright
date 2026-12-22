//! Noise gate, compressor and the output limiter.

use crate::dsp::{TINY, db_to_gain, gain_to_db, one_pole_coeff};

/// Gate with hold and hysteresis, so that a decaying note is not chopped up. It listens to
/// one signal and acts on another: distortion squeezes notes and noise together, so the clean
/// guitar is the better one to decide by, and the amp's output the better one to mute.
pub struct NoiseGate {
    rate: f64,
    open_at: f64,
    close_at: f64,
    envelope: f64,
    decay: f64,
    hold_samples: u32,
    hold: u32,
    gain: f64,
    attack: f64,
    release: f64,
}

/// Gain of a closed gate.
const CLOSED: f64 = 1e-4;

impl NoiseGate {
    pub fn new(threshold_db: f64, hold_ms: f64, release_ms: f64, rate: f64) -> Self {
        let mut gate = Self {
            rate,
            open_at: 0.0,
            close_at: 0.0,
            envelope: 0.0,
            decay: 0.0,
            hold_samples: 0,
            hold: 0,
            gain: CLOSED,
            // Quicker than the sound needs for its way through the amp.
            attack: one_pole_coeff(0.00005, rate),
            release: 0.0,
        };
        gate.set(threshold_db);
        gate.set_times(hold_ms, release_ms);
        gate
    }

    pub fn set_times(&mut self, hold_ms: f64, release_ms: f64) {
        self.hold_samples = (0.001 * hold_ms * self.rate) as u32;
        self.release = one_pole_coeff(0.001 * release_ms, self.rate);
        // The level detector has to be quicker than the hold time, or it would be the one
        // that decides. The hold bridges the gaps between the waves of a low note.
        let decay = (0.375 * hold_ms).clamp(3.0, 15.0);
        self.decay = 1.0 - one_pole_coeff(0.001 * decay, self.rate);
    }

    pub fn set(&mut self, threshold_db: f64) {
        self.open_at = db_to_gain(threshold_db);
        self.close_at = db_to_gain(threshold_db - 5.0);
    }

    pub fn is_open(&self) -> bool {
        self.gain > 0.5
    }

    /// Writes the gain that belongs to every sample of the key signal.
    pub fn track(&mut self, key: &[f64], gains: &mut [f64]) {
        for (x, gain) in key.iter().zip(gains) {
            self.envelope = (self.envelope * self.decay).max(x.abs());
            if self.envelope > self.open_at || (self.hold > 0 && self.envelope > self.close_at) {
                self.hold = self.hold_samples;
            } else {
                self.hold = self.hold.saturating_sub(1);
            }
            let (target, coeff) = if self.hold > 0 {
                (1.0, self.attack)
            } else {
                (CLOSED, self.release)
            };
            self.gain += (target - self.gain) * coeff;
            *gain = self.gain;
        }
    }

    /// Clears denormals; call once per control block.
    pub fn settle(&mut self) {
        if self.envelope < TINY {
            self.envelope = 0.0;
        }
    }
}

/// Pedal compressor: one "sustain" knob lowers the threshold and makes up the gain.
pub struct Compressor {
    threshold_db: f64,
    makeup_db: f64,
    level_db: f64,
    envelope: f64,
    decay: f64,
    reduction_db: f64,
    attack: f64,
    release: f64,
}

const RATIO: f64 = 6.0;
const KNEE_DB: f64 = 10.0;
/// A played note of this level comes out as loud as it went in.
const UNITY_DB: f64 = -8.0;

impl Compressor {
    pub fn new(sustain: f64, level_db: f64, rate: f64) -> Self {
        let mut comp = Self {
            threshold_db: 0.0,
            makeup_db: 0.0,
            level_db: 0.0,
            envelope: 0.0,
            decay: 1.0 - one_pole_coeff(0.025, rate),
            reduction_db: 0.0,
            attack: one_pole_coeff(0.004, rate),
            release: one_pole_coeff(0.160, rate),
        };
        comp.set(sustain, level_db);
        comp
    }

    pub fn set(&mut self, sustain: f64, level_db: f64) {
        self.threshold_db = -14.0 - 3.2 * sustain;
        self.makeup_db = (UNITY_DB - self.threshold_db) * (1.0 - 1.0 / RATIO);
        self.level_db = level_db;
    }

    fn reduction(&self, level_db: f64) -> f64 {
        let over = level_db - self.threshold_db;
        let slope = 1.0 - 1.0 / RATIO;
        if over <= -KNEE_DB / 2.0 {
            0.0
        } else if over < KNEE_DB / 2.0 {
            slope * (over + KNEE_DB / 2.0).powi(2) / (2.0 * KNEE_DB)
        } else {
            slope * over
        }
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        for x in buf {
            self.envelope = (self.envelope * self.decay).max(x.abs());
            let target = self.reduction(gain_to_db(self.envelope));
            let coeff = if target > self.reduction_db {
                self.attack
            } else {
                self.release
            };
            self.reduction_db += (target - self.reduction_db) * coeff;
            *x *= db_to_gain(self.makeup_db + self.level_db - self.reduction_db);
        }
    }

    /// Clears denormals; call once per control block.
    pub fn settle(&mut self) {
        if self.envelope < TINY {
            self.envelope = 0.0;
        }
    }
}

/// Last line of defence for ears and speakers. The gain drops instantly, so no sample can
/// ever pass the ceiling, and recovers slowly.
pub struct Limiter {
    gain: f32,
    release: f32,
}

/// -0.5 dBFS
pub const CEILING: f32 = 0.944;

impl Limiter {
    pub fn new(rate: f64) -> Self {
        Self {
            gain: 1.0,
            release: one_pole_coeff(0.090, rate) as f32,
        }
    }

    /// True while the limiter is turning the level down noticeably.
    pub fn is_working(&self) -> bool {
        self.gain < 0.97
    }

    #[inline]
    pub fn tick(&mut self, left: f32, right: f32) -> (f32, f32) {
        let peak = left.abs().max(right.abs());
        self.gain += (1.0 - self.gain) * self.release;
        if self.gain > 0.9999 {
            self.gain = 1.0;
        }
        if peak * self.gain > CEILING {
            self.gain = CEILING / peak;
        }
        let limit = |x: f32| (x * self.gain).clamp(-CEILING, CEILING);
        (limit(left), limit(right))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn sine(amp: f64, len: usize) -> Vec<f64> {
        (0..len)
            .map(|n| amp * (n as f64 * 220.0 * std::f64::consts::TAU / RATE).sin())
            .collect()
    }

    fn rms(x: &[f64]) -> f64 {
        (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
    }

    fn gated(gate: &mut NoiseGate, key: &[f64]) -> Vec<f64> {
        let mut gains = vec![0.0; key.len()];
        gate.track(key, &mut gains);
        key.iter().zip(gains).map(|(x, gain)| x * gain).collect()
    }

    #[test]
    fn the_gate_passes_notes_and_stops_noise() {
        let mut gate = NoiseGate::new(-60.0, 40.0, 60.0, RATE);
        let loud = gated(&mut gate, &sine(0.1, 9600));
        assert!(rms(&loud[4800..]) > 0.99 * 0.1 / 2f64.sqrt());
        let quiet = gated(&mut gate, &sine(0.0004, 48_000));
        assert!(rms(&quiet[43_000..]) < 1e-6);
    }

    #[test]
    fn the_gate_does_not_chatter_around_its_threshold() {
        let mut gate = NoiseGate::new(-60.0, 40.0, 60.0, RATE);
        gated(&mut gate, &sine(0.01, 4800));
        // Between the closing and the opening level the gate keeps its state.
        gated(&mut gate, &sine(db_to_gain(-63.0), 48_000));
        assert!(gate.is_open());
    }

    /// How long after a dead stop the gain has fallen by 40 dB, with hiss 20 dB below the
    /// threshold underneath.
    fn closing_ms(hold: f64, release: f64) -> f64 {
        let mut gate = NoiseGate::new(-46.0, hold, release, RATE);
        gated(&mut gate, &sine(0.4, 9600));
        let mut gains = vec![0.0; 48_000];
        gate.track(&sine(0.0005, 48_000), &mut gains);
        gains.iter().position(|g| *g < 0.01).unwrap() as f64 / RATE * 1000.0
    }

    #[test]
    fn short_times_make_dead_stops() {
        let (usual, short) = (closing_ms(40.0, 60.0), closing_ms(12.0, 10.0));
        println!(
            "40 dB down after {usual:.0} ms with the usual times, {short:.0} ms with short ones"
        );
        assert!(short < 85.0 && usual > 3.0 * short);
        // Even the shortest hold keeps the gate open during a low A of a 7-string guitar.
        let mut gate = NoiseGate::new(-46.0, 12.0, 10.0, RATE);
        let low: Vec<f64> = (0..48_000)
            .map(|n| 0.05 * (n as f64 * 55.0 * std::f64::consts::TAU / RATE).sin())
            .collect();
        let mut gains = vec![0.0; low.len()];
        gate.track(&low, &mut gains);
        assert!(gains[4800..].iter().all(|g| *g > 0.999));
    }

    #[test]
    fn the_compressor_evens_out_levels_and_sustain_does_it_harder() {
        let spread = |sustain| {
            let level = |amp| {
                let mut comp = Compressor::new(sustain, 0.0, RATE);
                let mut x = sine(amp, 48_000);
                comp.process(&mut x);
                gain_to_db(rms(&x[24_000..]))
            };
            level(0.4) - level(0.04)
        };
        assert!(spread(3.0) < 14.0, "{}", spread(3.0));
        assert!(spread(8.0) < 6.0, "{}", spread(8.0));
        assert!(spread(8.0) > 2.0);
    }

    #[test]
    fn nothing_passes_the_limiter_ceiling() {
        let mut limiter = Limiter::new(RATE);
        for n in 0..100_000 {
            let x = (n as f32 * 0.37).sin() * if n % 9000 < 4000 { 40.0 } else { 0.5 };
            let (l, r) = limiter.tick(x, -x);
            assert!(l.abs() <= CEILING && r.abs() <= CEILING);
        }
    }

    #[test]
    fn the_limiter_leaves_normal_levels_alone() {
        let mut limiter = Limiter::new(RATE);
        for n in 0..1000 {
            let x = 0.9 * (n as f32 * 0.1).sin();
            assert_eq!(limiter.tick(x, x), (x, x));
        }
    }
}
