//! Pitch shifter for octave-down and drop-tuning parts.
//!
//! A read pointer runs through a short history of the input at the wanted speed. Before it
//! runs out of room it jumps by a stretch in which the waveform repeats itself, found by
//! correlation, and the jump is crossfaded. Single notes and power chords repeat within the
//! search range, so the splices line up; dense chords do not, and warble a little.
//!
//! The delay is not constant, so it is not reported to the host. Shifting down, every new
//! attack brings the pointer back to [`MIN_DELAY`]; the delay then grows until the next jump.

use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::smooth::{Ramp, Smoothed};
use crate::dsp::{TINY, flush, one_pole_coeff};

/// Smallest distance between writing and reading, in seconds.
pub const MIN_DELAY: f64 = 0.0015;
/// Range of the jump. The upper end holds the common period of a power chord on a low D.
const MIN_LAG: f64 = 0.0025;
const MAX_LAG: f64 = 0.028;
const WINDOW: f64 = 0.010;
const FADE: f64 = 0.005;
const ATTACK_FADE: f64 = 0.0015;
/// The correlation runs on a signal thinned out to about this rate.
const COARSE_RATE: f64 = 6000.0;

pub struct PitchShifter {
    rate: f64,
    semitones: Smoothed,
    ratio: f64,
    mix: Ramp,
    buf: Vec<f32>,
    pos: usize,
    coarse: Vec<f32>,
    coarse_pos: usize,
    /// Input samples per coarse sample.
    thin: usize,
    thin_count: usize,
    thin_filter: Biquad,
    band_limit: Biquad,
    /// Delay of the pointer that is heard and of the one fading out, in samples.
    delay: f64,
    old_delay: f64,
    fade: f64,
    fade_step: f64,
    until_search: usize,
    /// Peak level, and the same a moment later. A jump between the two is a new attack.
    peak: f64,
    trail: f64,
    since_attack: usize,
}

impl PitchShifter {
    pub fn new(semitones: f64, mix: f64, rate: f64) -> Self {
        let thin = ((rate / COARSE_RATE).round() as usize).max(1);
        let len = ((0.12 * rate) as usize).next_power_of_two();
        let mut shifter = Self {
            rate,
            semitones: Smoothed::new(semitones, 0.03, rate),
            ratio: 1.0,
            mix: Ramp::new(mix, 0.02, rate, 1),
            buf: vec![0.0; len],
            pos: 0,
            coarse: vec![0.0; (len / thin).next_power_of_two()],
            coarse_pos: 0,
            thin,
            thin_count: 0,
            thin_filter: Biquad::new(Coeffs::lowpass(1200.0, 0.7, rate)),
            band_limit: Biquad::new(Coeffs::UNITY),
            delay: MIN_DELAY * rate,
            old_delay: MIN_DELAY * rate,
            fade: 1.0,
            fade_step: 1.0 / (FADE * rate),
            until_search: 0,
            peak: 0.0,
            trail: 0.0,
            since_attack: 0,
        };
        shifter.update();
        shifter.delay = shifter.shortest();
        shifter
    }

    pub fn set(&mut self, semitones: f64, mix: f64) {
        self.semitones.set(semitones);
        self.mix.set(mix);
    }

    fn update(&mut self) {
        self.ratio = 2f64.powf(self.semitones.get() / 12.0);
        // Shifting up would push the top of the spectrum past half the sample rate.
        self.band_limit.c = if self.ratio > 1.0 {
            Coeffs::lowpass(0.42 * self.rate / self.ratio, 0.6, self.rate)
        } else {
            Coeffs::UNITY
        };
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        if self.semitones.step() {
            self.update();
        }
        self.mix.control();
        self.thin_filter.settle();
        self.band_limit.settle();
        if self.trail < TINY {
            self.trail = 0.0;
        }
        if self.peak < TINY {
            self.peak = 0.0;
        }
    }

    /// How fast the pointer gains on the input, in seconds per second. Zero when going down.
    fn gain_on_input(&self) -> f64 {
        (self.ratio - 1.0).max(0.0)
    }

    /// Length of a crossfade in seconds, shorter for large upward shifts, which would
    /// otherwise use up a whole jump while it is still fading in.
    fn fade_seconds(&self) -> f64 {
        FADE.min(0.0065 / self.gain_on_input().max(1e-9))
    }

    /// Smallest delay a jump may land on. Shifting up, the pointer gains on the input during
    /// the crossfade and needs that much room in addition.
    fn shortest(&self) -> f64 {
        (MIN_DELAY + self.fade_seconds() * self.gain_on_input()) * self.rate
    }

    #[inline]
    fn read(&self, delay: f64) -> f64 {
        let mask = self.buf.len() - 1;
        let delay = delay.clamp(1.0, (self.buf.len() - 4) as f64);
        let whole = delay as usize;
        let t = delay - whole as f64;
        let at = |d: usize| self.buf[self.pos.wrapping_sub(d) & mask] as f64;
        let (a, b, c, d) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    }

    /// Normalised similarity (at most 1) of the signal before two points in a ring buffer.
    fn similarity(buf: &[f32], pos: usize, a: usize, b: usize, len: usize, stride: usize) -> f32 {
        let mask = buf.len() - 1;
        let (mut ab, mut aa, mut bb) = (0f32, 1e-12f32, 1e-12f32);
        for i in (0..len).step_by(stride) {
            let x = buf[pos.wrapping_sub(a + i) & mask];
            let y = buf[pos.wrapping_sub(b + i) & mask];
            ab += x * y;
            aa += x * x;
            bb += y * y;
        }
        ab / (aa * bb).sqrt()
    }

    /// Finds the best place to continue from, as a new delay, and how well it fits.
    fn search(&self) -> Option<(f64, f32)> {
        let coarse = |samples: f64| (samples / self.thin as f64).round() as usize;
        let here = coarse(self.delay);
        let window = coarse(WINDOW * self.rate);
        let min_lag = MIN_LAG + 2.0 * self.fade_seconds() * self.gain_on_input();
        let first = coarse(min_lag * self.rate).max(1);
        let down = self.ratio < 1.0;
        // Going down the pointer falls behind and jumps towards the present; going up it
        // catches up and jumps back.
        let last = if down {
            here.saturating_sub(coarse(self.shortest()) + 1)
                .min(coarse(MAX_LAG * self.rate))
        } else {
            coarse(MAX_LAG * self.rate)
        };
        let target = |lag: usize| if down { here - lag } else { here + lag };
        let (lag, _) = (first..=last)
            .map(|lag| {
                let fit =
                    Self::similarity(&self.coarse, self.coarse_pos, here, target(lag), window, 1);
                // Of equally good places the nearest is best: it keeps the delay even.
                (lag, fit - 0.02 * lag as f32 / last as f32)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))?;

        // Refined on the full signal, around the coarse result.
        let here = self.delay.round() as usize;
        let window = (WINDOW * self.rate) as usize;
        let stride = (self.thin / 2).max(1);
        let fit_at = |lag: usize| {
            let there = if down {
                here.saturating_sub(lag)
            } else {
                here + lag
            };
            Self::similarity(&self.buf, self.pos, here, there, window, stride)
        };
        let around = lag * self.thin;
        let (lag, fit) = (around.saturating_sub(self.thin).max(1)..=around + self.thin)
            .map(|lag| (lag, fit_at(lag)))
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        // The true period lies between samples. Half a sample per jump would already put a
        // high note a few cents out of tune, so the peak is placed with a parabola.
        let (before, after) = (fit_at(lag - 1), fit_at(lag + 1));
        let bend = before - 2.0 * fit + after;
        let offset = if bend < 0.0 {
            0.5 * (before - after) / bend
        } else {
            0.0
        };
        let lag = lag as f64 + offset.clamp(-0.5, 0.5) as f64;
        let to = if down {
            self.delay - lag
        } else {
            self.delay + lag
        };
        (to >= 1.0).then_some((to, fit))
    }

    fn jump(&mut self, to: f64, seconds: f64) {
        self.old_delay = self.delay;
        self.delay = to;
        self.fade = 0.0;
        self.fade_step = 1.0 / (seconds * self.rate);
    }

    /// Decides whether to jump now. The longer the pointer has drifted, the less perfect the
    /// place may be.
    fn steer(&mut self) {
        let ms = 1000.0 * self.delay / self.rate;
        let shortest = 1000.0 * self.shortest() / self.rate;
        let needed = if self.ratio < 1.0 {
            match ms {
                ms if ms < 8.0 => return,
                ms if ms < 16.0 => 0.985,
                ms if ms < 30.0 => 0.95,
                _ => -2.0,
            }
        } else {
            match ms - shortest {
                room if room > 6.0 => return,
                room if room > 1.0 => 0.985,
                _ => -2.0,
            }
        };
        if let Some((to, fit)) = self.search()
            && fit >= needed
        {
            self.jump(to, self.fade_seconds());
        }
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        let peak_decay = 1.0 - one_pole_coeff(0.045, self.rate);
        let trail_coeff = one_pole_coeff(0.030, self.rate);
        for x in buf {
            let dry = *x;
            let input = self.band_limit.tick(dry);
            self.pos = (self.pos + 1) & (self.buf.len() - 1);
            self.buf[self.pos] = flush(input) as f32;
            let thinned = self.thin_filter.tick(input);
            self.thin_count += 1;
            if self.thin_count == self.thin {
                self.thin_count = 0;
                self.coarse_pos = (self.coarse_pos + 1) & (self.coarse.len() - 1);
                self.coarse[self.coarse_pos] = flush(thinned) as f32;
            }

            self.peak = (self.peak * peak_decay).max(dry.abs());
            self.trail += (self.peak - self.trail) * trail_coeff;
            self.since_attack = self.since_attack.saturating_add(1);

            if self.ratio != 1.0 {
                let drift = 1.0 - self.ratio;
                self.delay += drift;
                self.old_delay += drift;
                let attack = self.ratio < 1.0
                    && self.peak > 2.0 * self.trail + 1e-3
                    && self.since_attack as f64 > 0.06 * self.rate;
                if attack {
                    self.since_attack = 0;
                    self.jump(self.shortest(), ATTACK_FADE);
                } else if self.fade >= 1.0 {
                    self.until_search = self.until_search.saturating_sub(1);
                    if self.until_search == 0 {
                        self.until_search = (0.001 * self.rate) as usize;
                        self.steer();
                    }
                }
            }

            let mut wet = self.read(self.delay);
            if self.fade < 1.0 {
                self.fade = (self.fade + self.fade_step).min(1.0);
                wet = wet * self.fade + self.read(self.old_delay) * (1.0 - self.fade);
            }
            let mix = self.mix.advance();
            *x = dry + (wet - dry) * mix;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::spectrum::tone_level;
    use std::f64::consts::TAU;

    fn shift(semitones: f64, mix: f64, rate: f64, notes: &[f64]) -> Vec<f64> {
        let mut p = PitchShifter::new(semitones, mix, rate);
        let mut x: Vec<f64> = (0..(2.0 * rate) as usize)
            .map(|n| {
                // Three harmonics each, like a string.
                let t = n as f64 / rate * TAU;
                notes
                    .iter()
                    .flat_map(|f| [(1.0, 0.2), (2.0, 0.1), (3.0, 0.05)].map(|(k, a)| (f * k, a)))
                    .map(|(f, a)| a * (f * t).sin())
                    .sum()
            })
            .collect();
        for b in x.chunks_mut(32) {
            p.control();
            p.process(b);
        }
        x.split_off(rate as usize)
    }

    /// Energy at the expected partials compared with everything, in dB. 0 is perfect.
    fn purity(y: &[f64], rate: f64, partials: &[f64]) -> f64 {
        let wanted: f64 = partials
            .iter()
            .map(|f| 0.5 * 10f64.powf(tone_level(y, *f, rate) / 10.0))
            .sum();
        let all = y.iter().map(|x| x * x).sum::<f64>() / y.len() as f64;
        10.0 * (wanted / all).log10()
    }

    #[test]
    fn single_notes_and_power_chords_land_on_the_right_pitch() {
        for rate in [44_100.0, 96_000.0] {
            let mut worst = 0f64;
            for semitones in [-12.0, -5.0, -2.0, -1.0, 7.0, 12.0] {
                let ratio = 2f64.powf(semitones / 12.0);
                for notes in [
                    &[82.41][..],
                    &[196.0],
                    &[440.0],
                    &[82.41, 123.61],
                    &[73.42, 110.13],
                ] {
                    let y = shift(semitones, 1.0, rate, notes);
                    let partials: Vec<f64> = notes
                        .iter()
                        .flat_map(|f| [1.0, 2.0, 3.0].map(|k| f * k * ratio))
                        .collect();
                    // The third partial of the root and the second of the fifth nearly
                    // coincide; count that frequency once.
                    let mut unique: Vec<f64> = Vec::new();
                    for f in partials {
                        if unique.iter().all(|g| (f - g).abs() > 2.0) {
                            unique.push(f);
                        }
                    }
                    let p = purity(&y, rate, &unique);
                    println!("{rate} Hz, {semitones:+} st, {notes:?}: {p:.2} dB");
                    worst = worst.min(p);
                }
            }
            assert!(worst > -1.5, "{rate} Hz: {worst:.2} dB");
        }
    }

    #[test]
    fn an_attack_comes_through_quickly_when_shifting_down() {
        let rate = 48_000.0;
        let mut p = PitchShifter::new(-12.0, 1.0, rate);
        let onset = 24_000;
        let mut x: Vec<f64> = (0..48_000)
            .map(|n| {
                if n < onset {
                    0.0
                } else {
                    0.5 * ((n - onset) as f64 * TAU * 110.0 / rate).sin()
                }
            })
            .collect();
        for b in x.chunks_mut(32) {
            p.control();
            p.process(b);
        }
        let heard = x.iter().position(|v| v.abs() > 0.05).unwrap();
        let ms = (heard - onset) as f64 / rate * 1000.0;
        println!("attack heard after {ms:.1} ms");
        assert!(ms < 6.0, "{ms} ms");
    }

    #[test]
    fn no_shift_and_no_mix_are_harmless() {
        let rate = 48_000.0;
        let dry = shift(0.0, 0.0, rate, &[220.0]);
        assert_eq!(dry, shift(-12.0, 0.0, rate, &[220.0]));
        let wet = shift(0.0, 1.0, rate, &[220.0]);
        assert!((tone_level(&wet, 220.0, rate) - tone_level(&dry, 220.0, rate)).abs() < 0.1);
    }
}
