//! Drive pedals. Each model follows the block diagram of its type: where the gain is, what
//! is filtered before and after clipping, and what kind of curve does the clipping.
//!
//! Runs at the oversampled rate on a signal in volts.

use crate::dsp::clip::{KneeClip, Rectifier, SoftClip};
use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::smooth::{Ramp, Smoothed};
use crate::dsp::{TINY, db_to_gain, one_pole_coeff};
use crate::model::DriveModel;

/// Knob values from 0 to 10.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knobs {
    pub drive: f64,
    pub tone: f64,
    pub level: f64,
}

pub struct DrivePedal {
    model: DriveModel,
    /// Oversampled rate.
    rate: f64,
    drive: Smoothed,
    tone: Smoothed,
    /// Values derived from the knobs.
    v: Values,
    gain: Ramp,
    level: Ramp,
    pre: [Biquad; 2],
    mid: [Biquad; 3],
    post: [Biquad; 3],
    soft: [SoftClip; 3],
    knee: [KneeClip; 2],
    rect: Rectifier,
    /// Charge on the coupling capacitor of a stage that draws current when overdriven.
    bias: f64,
    bias_up: f64,
    bias_down: f64,
    /// Share of its usual load that a round fuzz puts on the pickup, 1 at full volume.
    grip: f64,
}

/// Treble that a round fuzz leaves of a pickup at full volume, as the corner of a low-pass.
const LOADED_HZ: f64 = 3600.0;

#[derive(Clone, Copy, Debug, Default)]
struct Values {
    gain: f64,
    gain2: f64,
    blend: f64,
}

/// `level` 6 is close to the volume of the bypassed guitar for the overdrives.
fn level_gain(level: f64) -> f64 {
    2.8 * (level / 10.0) * (level / 10.0)
}

/// Runs one sample through filters in a row.
#[inline]
fn series(filters: &mut [Biquad], x: f64) -> f64 {
    filters.iter_mut().fold(x, |x, f| f.tick(x))
}

impl DrivePedal {
    /// `base_rate` is the host rate and `factor` the oversampling factor.
    pub fn new(model: DriveModel, knobs: Knobs, base_rate: f64, factor: usize) -> Self {
        let rate = base_rate * factor as f64;
        let flat = Biquad::new(Coeffs::UNITY);
        let mut pedal = Self {
            model,
            rate,
            drive: Smoothed::new(knobs.drive, 0.02, base_rate),
            tone: Smoothed::new(knobs.tone, 0.02, base_rate),
            v: Values::default(),
            gain: Ramp::new(0.0, 0.0, base_rate, factor),
            level: Ramp::new(level_gain(knobs.level), 0.01, base_rate, factor),
            pre: [flat; 2],
            mid: [flat; 3],
            post: [flat; 3],
            soft: [SoftClip::default(); 3],
            knee: [KneeClip::default(); 2],
            rect: Rectifier::default(),
            bias: 0.0,
            bias_up: one_pole_coeff(0.004, rate),
            bias_down: one_pole_coeff(0.060, rate),
            grip: 1.0,
        };
        pedal.fixed_filters();
        pedal.update();
        pedal.gain = Ramp::new(pedal.v.gain, 0.0, base_rate, factor);
        pedal
    }

    pub fn set(&mut self, knobs: Knobs) {
        self.drive.set(knobs.drive);
        self.tone.set(knobs.tone);
        self.level.set(level_gain(knobs.level));
    }

    /// How firmly the pedal still loads the pickup, see [`crate::volume::GuitarVolume::grip`].
    pub fn set_grip(&mut self, grip: f64) {
        if grip != self.grip && self.model == DriveModel::RoundFuzz {
            self.grip = grip;
            // The load on the coil is calculated in front of the pedal as soon as the volume
            // is down, so the fixed one has to go.
            let corner = (LOADED_HZ / grip.max(1e-3)).min(40e3);
            self.pre[0].c = Coeffs::lowpass1(corner, self.rate);
        }
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        if self.drive.step() | self.tone.step() {
            self.update();
            self.gain.set(self.v.gain);
        }
        self.gain.control();
        self.level.control();
        for f in self
            .pre
            .iter_mut()
            .chain(&mut self.mid)
            .chain(&mut self.post)
        {
            f.settle();
        }
        if self.bias < TINY {
            self.bias = 0.0;
        }
    }

    fn fixed_filters(&mut self) {
        let r = self.rate;
        match self.model {
            DriveModel::CleanBoost => {
                self.pre[0].c = Coeffs::highpass1(15.0, r);
            }
            DriveModel::TrebleBoost => {
                self.post[0].c = Coeffs::highpass1(40.0, r);
                self.post[1].c = Coeffs::lowpass1(9000.0, r);
            }
            DriveModel::GreenOverdrive => {
                // 4.7 k and 47 nF to ground: only signal above 720 Hz gets the full gain.
                self.pre[0].c = Coeffs::highpass1(720.0, r);
                self.post[0].c = Coeffs::lowpass1(723.0, r);
                self.post[1].c = Coeffs::highpass1(20.0, r);
            }
            DriveModel::TransparentOverdrive => {
                self.pre[0].c = Coeffs::highpass1(180.0, r);
                self.mid[0].c = Coeffs::lowpass(4500.0, 0.6, r);
                self.mid[1].c = Coeffs::lowpass1(280.0, r);
                self.post[1].c = Coeffs::highpass1(20.0, r);
            }
            DriveModel::HardDistortion => {
                self.pre[0].c = Coeffs::highpass1(30.0, r);
                // The gain network gives less gain to the lows.
                self.pre[1].c = Coeffs::shelf1(0.3, 1.0, 900.0, r);
                self.mid[1].c = Coeffs::highpass1(25.0, r);
                // The op-amp needs some 30 microseconds to swing from rail to rail.
                self.mid[2].c = Coeffs::lowpass(13_000.0, 0.6, r);
            }
            DriveModel::RoundFuzz => {
                // The low input impedance loads the pickup, which takes the top off.
                self.pre[0].c = Coeffs::lowpass1(LOADED_HZ, r);
                self.pre[1].c = Coeffs::highpass1(20.0, r);
                self.mid[0].c = Coeffs::highpass1(25.0, r);
                self.post[0].c = Coeffs::highpass1(45.0, r);
                self.post[1].c = Coeffs::lowpass1(8000.0, r);
            }
            DriveModel::BigFuzz => {
                self.pre[0].c = Coeffs::highpass1(50.0, r);
                self.pre[1].c = Coeffs::lowpass1(3000.0, r);
                // Each clipping stage has a capacitor across its feedback diodes.
                self.mid[0].c = Coeffs::lowpass1(1400.0, r);
                self.mid[1].c = Coeffs::highpass1(90.0, r);
                self.mid[2].c = Coeffs::lowpass1(1400.0, r);
                // Tone network: a low-pass and a high-pass that leave a gap in the mids.
                self.post[0].c = Coeffs::lowpass1(408.0, r);
                self.post[1].c = Coeffs::highpass1(1850.0, r);
                self.post[2].c = Coeffs::highpass1(30.0, r);
            }
            DriveModel::OctaveFuzz => {
                self.pre[0].c = Coeffs::highpass1(110.0, r);
                self.pre[1].c = Coeffs::lowpass1(4000.0, r);
                // Removes the DC that rectifying produces.
                self.mid[0].c = Coeffs::highpass1(70.0, r);
                // Bandwidth of the small transformer that feeds the rectifier.
                self.mid[1].c = Coeffs::lowpass(7000.0, 0.6, r);
                self.post[0].c = Coeffs::lowpass1(6500.0, r);
            }
        }
    }

    fn update(&mut self) {
        let r = self.rate;
        let d = self.drive.get() / 10.0;
        let t = self.tone.get() / 10.0;
        let tilt_db = (t - 0.5) * 2.0;
        self.v = match self.model {
            DriveModel::CleanBoost => {
                self.post[0].c = Coeffs::high_shelf(1200.0, 7.0 * tilt_db, r);
                Values {
                    gain: db_to_gain(26.0 * d),
                    ..Values::default()
                }
            }
            DriveModel::TrebleBoost => {
                self.pre[0].c = Coeffs::highpass1(160.0 * 16f64.powf(t), r);
                Values {
                    gain: db_to_gain(14.0 + 20.0 * d),
                    ..Values::default()
                }
            }
            DriveModel::GreenOverdrive => {
                // Feedback resistance 51 k to 551 k over 4.7 k, with 51 pF across it.
                let feedback = 51e3 + 500e3 * crate::dsp::audio_taper(d);
                let corner = 1.0 / (2.0 * std::f64::consts::PI * feedback * 51e-12);
                self.pre[1].c = Coeffs::lowpass1(corner, r);
                Values {
                    gain: feedback / 4.7e3,
                    blend: 0.15 + 1.1 * t,
                    ..Values::default()
                }
            }
            DriveModel::TransparentOverdrive => {
                self.post[0].c = Coeffs::high_shelf(1100.0, 11.0 * tilt_db, r);
                Values {
                    gain: db_to_gain(8.0 + 32.0 * d),
                    gain2: 1.0 - 0.7 * d,
                    blend: d,
                }
            }
            DriveModel::HardDistortion => {
                let gain = db_to_gain(14.0 + 46.0 * d);
                // A slow op-amp: the more gain, the less bandwidth.
                self.mid[0].c = Coeffs::lowpass1((900e3 / gain).clamp(1200.0, 20e3), r);
                self.post[0].c = Coeffs::lowpass1(480.0 * 35f64.powf(t), r);
                Values {
                    gain,
                    ..Values::default()
                }
            }
            DriveModel::RoundFuzz => {
                self.post[2].c = Coeffs::high_shelf(1000.0, 8.0 * tilt_db, r);
                Values {
                    gain: 7.0,
                    gain2: db_to_gain(6.0 + 32.0 * d),
                    ..Values::default()
                }
            }
            DriveModel::BigFuzz => Values {
                gain: db_to_gain(10.0 + 24.0 * d),
                gain2: 20.0,
                blend: t,
            },
            DriveModel::OctaveFuzz => {
                self.post[1].c = Coeffs::high_shelf(1500.0, 8.0 * tilt_db, r);
                // Most of the gain comes after the rectifier. Squaring the wave first would
                // leave nothing to fold up.
                Values {
                    gain: db_to_gain(8.0 + 10.0 * d),
                    gain2: db_to_gain(2.0 + 18.0 * d),
                    ..Values::default()
                }
            }
        };
    }

    /// Tracks how far a stage is driven past `limit` and returns the resulting bias shift. The
    /// capacitor charges in proportion to the overdrive, so the shift does too.
    #[inline]
    fn shift_bias(&mut self, x: f64, limit: f64, amount: f64) -> f64 {
        let target = amount * (x - limit).max(0.0);
        let coeff = if target > self.bias {
            self.bias_up
        } else {
            self.bias_down
        };
        self.bias += (target - self.bias) * coeff;
        self.bias
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        let v = self.v;
        match self.model {
            DriveModel::CleanBoost => {
                for x in buf.iter_mut() {
                    let y = self.pre[0].tick(*x) * self.gain.advance();
                    // Headroom of a 9 V supply.
                    let y = self.knee[0].tick(y, 4.0, 4.0, 0.4);
                    *x = self.post[0].tick(y) * 0.8;
                }
            }
            DriveModel::TrebleBoost => {
                for x in buf.iter_mut() {
                    let y = self.pre[0].tick(*x) * self.gain.advance();
                    let bias = self.shift_bias(y, 1.2, 0.12);
                    let y = self.soft[0].tick(y - bias, 1.2, 3.2);
                    *x = series(&mut self.post[..2], y) * 0.8;
                }
            }
            DriveModel::GreenOverdrive => {
                for x in buf.iter_mut() {
                    let hot = series(&mut self.pre, *x) * self.gain.advance();
                    // Diodes in the feedback path: the clean input stays in the output.
                    let y = *x + self.soft[0].tick(hot, 0.55, 0.55);
                    let low = self.post[0].tick(y);
                    *x = self.post[1].tick(low + v.blend * (y - low));
                }
            }
            DriveModel::TransparentOverdrive => {
                for x in buf.iter_mut() {
                    let hot = self.pre[0].tick(*x) * self.gain.advance();
                    let hot = self.knee[0].tick(hot, 0.45, 0.45, 0.6);
                    let hot = self.mid[0].tick(hot);
                    let lows = self.mid[1].tick(*x);
                    let y = *x * v.gain2 + v.blend * (lows + 1.2 * hot);
                    *x = series(&mut self.post[..2], y);
                }
            }
            DriveModel::HardDistortion => {
                for x in buf.iter_mut() {
                    let y = series(&mut self.pre, *x) * self.gain.advance();
                    let y = self.knee[0].tick(self.mid[0].tick(y), 4.2, 4.2, 0.1);
                    let y = series(&mut self.mid[1..], y);
                    let y = self.knee[1].tick(y, 0.6, 0.6, 0.25);
                    *x = self.post[0].tick(y) * 1.3;
                }
            }
            DriveModel::RoundFuzz => {
                for x in buf.iter_mut() {
                    let y = series(&mut self.pre, *x) * self.gain.advance();
                    let y = -self.soft[0].tick(y, 3.0, 1.6);
                    let y = self.mid[0].tick(y) * v.gain2;
                    // The second transistor sits off centre, and its bias moves with the
                    // signal: that lopsided square wave is the sound of this type.
                    let bias = self.shift_bias(y, 0.35, 0.35);
                    let y = self.knee[0].tick(y - bias, 0.35, 1.1, 0.35);
                    let y = series(&mut self.post[..2], y);
                    *x = self.post[2].tick(y) * 0.9;
                }
            }
            DriveModel::BigFuzz => {
                for x in buf.iter_mut() {
                    let y = series(&mut self.pre, *x) * self.gain.advance();
                    let y = self.soft[0].tick(self.mid[0].tick(y), 0.6, 0.6);
                    let y = self.mid[1].tick(y) * v.gain2;
                    let y = self.soft[1].tick(self.mid[2].tick(y), 0.6, 0.6);
                    let y = (1.0 - v.blend) * 1.3 * self.post[0].tick(y)
                        + v.blend * 1.6 * self.post[1].tick(y);
                    *x = self.post[2].tick(y) * 1.5;
                }
            }
            DriveModel::OctaveFuzz => {
                for x in buf.iter_mut() {
                    let y = series(&mut self.pre, *x) * self.gain.advance();
                    let y = self.mid[1].tick(self.soft[0].tick(y, 2.0, 2.0));
                    // The transformer halves are never perfectly matched, so a little of the
                    // original pitch leaks through.
                    let octave = self.rect.tick(y) + 0.12 * y;
                    let y = self.mid[0].tick(octave) * v.gain2;
                    let y = self.knee[0].tick(y, 0.7, 0.7, 0.6);
                    *x = series(&mut self.post[..2], y);
                }
            }
        }
        for x in buf {
            *x *= self.level.advance();
        }
    }
}
