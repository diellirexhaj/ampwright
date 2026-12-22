//! Keeps the balance of a tone when it is played quietly.
//!
//! The ear loses bass faster than middle when the level drops, and the uppermost treble a
//! little. The equal-loudness contours of ISO 226:2023 describe this. Well above the threshold
//! of hearing they are straight lines over level: 10 dB less at 1 kHz corresponds to
//! `10 a(1 kHz) / a(f)` dB at another frequency, with the exponent `a` of loudness perception.
//! What is missing at `f` is therefore proportional to how much quieter it is, and a shelf at
//! either end supplies it. The exponents were read from figure 2 of the open-access review
//! Y. Suzuki, H. Takeshima, K. Kurakata, "Revision of ISO 226 from 2003 to 2023 edition",
//! Acoust. Sci. & Tech. 45 (2024), doi 10.1250/ast.e23.66.
//!
//! It is a matter of the room and not of the tone, so it comes last and is never saved with one.

use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::smooth::{CONTROL_BLOCK, Smoothed};
use crate::dsp::{db_to_gain, flush};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

/// Knob position at which nothing is changed: as loud as an amp in a rehearsal room.
pub const LOUD: f64 = 10.0;
/// Decibels that the listener turns down for every step of the knob.
const DB_PER_STEP: f64 = 3.0;
/// Shelves in dB per dB turned down, fitted to the contours between 50 Hz and 10 kHz.
const LOW_HZ: f64 = 205.0;
const LOW_SHARE: f64 = 0.43;
const HIGH_HZ: f64 = 5600.0;
const HIGH_SHARE: f64 = 0.12;
/// Takes back about what the bass adds to the peaks, so that the limiter stays out of it.
const LEVEL_SHARE: f64 = 0.1;

/// The numbers that change with the knob. Bass and treble are added to the signal, so they
/// can glide from sample to sample without a click.
#[derive(Clone, Copy, Default)]
struct Gains {
    level: f64,
    bass: f64,
    /// Coefficient of the lowpass for the bass.
    bass_pole: f64,
    treble: f64,
}

impl Gains {
    /// `quieter` in dB.
    fn new(quieter: f64, rate: f64) -> Self {
        let bass = db_to_gain(LOW_SHARE * quieter);
        // Half of the boost in dB is reached at `LOW_HZ`.
        let pole = LOW_HZ / bass.sqrt();
        Self {
            level: db_to_gain(-LEVEL_SHARE * quieter),
            bass: bass - 1.0,
            bass_pole: 1.0 - (-TAU * pole / rate).exp(),
            treble: db_to_gain(HIGH_SHARE * quieter) - 1.0,
        }
    }

    fn each(self, other: Self, f: impl Fn(f64, f64) -> f64) -> Self {
        Self {
            level: f(self.level, other.level),
            bass: f(self.bass, other.bass),
            bass_pole: f(self.bass_pole, other.bass_pole),
            treble: f(self.treble, other.treble),
        }
    }
}

struct Side {
    low: f64,
    high: Biquad,
}

pub struct Listening {
    rate: f64,
    /// How much quieter than loud, in dB.
    quieter: Smoothed,
    gains: Gains,
    step: Gains,
    sides: [Side; 2],
    phase: usize,
}

impl Listening {
    /// `level` goes from 0, very quiet, to [`LOUD`].
    pub fn new(level: f64, rate: f64) -> Self {
        let quieter = quieter(level);
        let high = Biquad::new(Coeffs::highpass(HIGH_HZ, FRAC_1_SQRT_2, rate));
        Self {
            rate,
            quieter: Smoothed::new(quieter, 0.100, rate),
            gains: Gains::new(quieter, rate),
            step: Gains::default(),
            sides: [0, 1].map(|_| Side { low: 0.0, high }),
            phase: 0,
        }
    }

    pub fn set(&mut self, level: f64) {
        self.quieter.set(quieter(level));
    }

    /// Without a glide, for the start.
    pub fn jump(&mut self, level: f64) {
        *self = Self::new(level, self.rate);
    }

    fn control(&mut self) {
        for side in &mut self.sides {
            side.low = flush(side.low);
            side.high.settle();
        }
        // The last step has arrived; without rounding errors that add up.
        self.gains = Gains::new(self.quieter.get(), self.rate);
        self.step = if self.quieter.step() {
            let next = Gains::new(self.quieter.get(), self.rate);
            next.each(self.gains, |to, from| (to - from) / CONTROL_BLOCK as f64)
        } else {
            Gains::default()
        };
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            if self.phase == 0 {
                self.control();
            }
            self.phase = (self.phase + 1) % CONTROL_BLOCK;
            self.gains = self.gains.each(self.step, |gain, step| gain + step);
            let g = self.gains;
            for (x, side) in [l, r].into_iter().zip(&mut self.sides) {
                let dry = *x as f64;
                side.low += (dry - side.low) * g.bass_pole;
                let high = side.high.tick(dry);
                // With the knob at loud this is exactly the input.
                *x = ((dry + side.low * g.bass + high * g.treble) * g.level) as f32;
            }
        }
    }
}

fn quieter(level: f64) -> f64 {
    if level.is_finite() {
        DB_PER_STEP * (LOUD - level.clamp(0.0, LOUD))
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::Chain;
    use crate::dsp::gain_to_db;
    use crate::dsp::spectrum::tone_level;
    use crate::loudness::integrated_lufs;
    use crate::model::{AmpModel, ChainSettings};
    use crate::synth::{Phrase, play};

    /// Exponent of loudness perception, read from the figure named above.
    const EXPONENTS: [(f64, f64); 8] = [
        (50.0, 0.50),
        (100.0, 0.435),
        (200.0, 0.37),
        (500.0, 0.32),
        (1000.0, 0.30),
        (2000.0, 0.29),
        (5000.0, 0.29),
        (10_000.0, 0.325),
    ];

    fn gain_at(level: f64, hz: f64, rate: f64) -> f64 {
        let mut x: Vec<f32> = (0..rate as usize)
            .map(|n| (0.1 * (TAU * hz * n as f64 / rate).sin()) as f32)
            .collect();
        let before: Vec<f64> = x.iter().map(|x| *x as f64).collect();
        let mut other = x.clone();
        Listening::new(level, rate).process(&mut x, &mut other);
        assert_eq!(x, other);
        let after: Vec<f64> = x.iter().map(|x| *x as f64).collect();
        let half = rate as usize / 2;
        tone_level(&after[half..], hz, rate) - tone_level(&before[half..], hz, rate)
    }

    #[test]
    fn the_filter_follows_the_contours() {
        for rate in [44_100.0, 96_000.0] {
            for level in [7.0, 4.0, 0.0] {
                let down = 30.0 - 3.0 * level;
                let reference = gain_at(level, 1000.0, rate);
                for (hz, a) in EXPONENTS {
                    let missing = down * (1.0 - 0.30 / a);
                    let given = gain_at(level, hz, rate) - reference;
                    println!("{rate} {down} dB down, {hz} Hz: {given:+.1}, wanted {missing:+.1}");
                    // Listeners differ by 5 to 6 dB.
                    assert!((given - missing).abs() < 1.2);
                }
            }
        }
    }

    #[test]
    fn loud_changes_nothing_and_moving_the_knob_is_silent() {
        let rate = 48_000.0;
        let x: Vec<f32> = (0..144_000)
            .map(|n| (0.2 * (TAU * 110.0 * n as f64 / rate).sin()) as f32)
            .collect();
        let mut y = x.clone();
        Listening::new(LOUD, rate).process(&mut y, &mut x.clone());
        assert_eq!(x, y);
        for broken in [f64::NAN, f64::INFINITY] {
            let mut y = x.clone();
            Listening::new(broken, rate).process(&mut y, &mut x.clone());
            assert_eq!(x, y);
        }
        // From loud to quiet and back while a tone sounds.
        let mut knob = Listening::new(LOUD, rate);
        let mut y = x.clone();
        for (i, block) in y.chunks_mut(480).enumerate() {
            match i {
                20 => knob.set(0.0),
                50 => knob.set(LOUD),
                _ => {}
            }
            knob.process(block, &mut [0.0; 480]);
        }
        assert_eq!(x[..9600], y[..9600]);
        let mut whole = x.clone();
        let mut pieces = x.clone();
        for (y, size) in [(&mut whole, 144_000), (&mut pieces, 7)] {
            let mut knob = Listening::new(LOUD, rate);
            knob.set(3.0);
            for block in y.chunks_mut(size) {
                knob.process(block, &mut vec![0.0; block.len()]);
            }
        }
        assert_eq!(whole, pieces);
        let bend = |x: &[f32]| {
            x.windows(3)
                .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
                .fold(0f32, f32::max)
        };
        let quiet = bend(&y[..9600]);
        println!("curvature {} at rest, {} while moving", quiet, bend(&y));
        // 2e-4 is 74 dB below full scale.
        assert!(bend(&y) < 2e-4);
        // It ends exactly where it started.
        assert_eq!(x[120_000..], y[120_000..]);
    }

    #[test]
    fn the_level_stays_and_the_limiter_sleeps() {
        let rate = 48_000.0;
        for amp in AmpModel::ALL {
            let mut s = ChainSettings::default();
            s.amp.model = *amp;
            for phrase in [Phrase::Riff, Phrase::Lead] {
                let (notes, seconds) = phrase.notes(40.0);
                let x = play(&notes, s.pickup.source, seconds, rate);
                let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
                Chain::new(&s, rate, None).process(&x, &mut l, &mut r);
                let figures = |l: &[f32], r: &[f32]| {
                    let peak = l.iter().fold(0f32, |p, x| p.max(x.abs())) as f64;
                    [integrated_lufs(l, r, rate).unwrap(), gain_to_db(peak)]
                };
                let before = figures(&l, &r);
                let mut changes = Vec::new();
                for level in [5.0, 0.0] {
                    let (mut l, mut r) = (l.clone(), r.clone());
                    Listening::new(level, rate).process(&mut l, &mut r);
                    let after = figures(&l, &r);
                    changes.push([after[0] - before[0], after[1] - before[1]]);
                }
                for [loudness, peak] in &changes {
                    assert!((-4.0..2.5).contains(loudness) && *peak < 1.0);
                }
                println!("{amp:?} {phrase:?}: loudness and peak at 5 and 0: {changes:+.1?}");
            }
        }
    }
}
