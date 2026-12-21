//! Plate, room, hall and spring reverb: a feedback delay network with a different
//! character in front of it.

use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::flush;
use crate::dsp::smooth::{CONTROL_BLOCK, Ramp, Smoothed};
use crate::model::ReverbKind;
use std::f64::consts::TAU;

const LINES: usize = 8;

struct Character {
    /// Lengths of the delay lines in milliseconds.
    lines_ms: [f64; LINES],
    predelay_ms: f64,
    /// Diffusers in front of the network: length in ms and strength.
    diffusion: &'static [(f64, f64)],
    low_hz: f64,
    high_hz: f64,
    /// Decay time of the treble relative to the decay setting.
    treble_decay: f64,
    /// Dispersive all-pass sections that turn a click into a chirp.
    chirp: usize,
}

fn character(kind: ReverbKind) -> Character {
    match kind {
        ReverbKind::Plate => Character {
            lines_ms: [18.3, 21.7, 25.9, 29.3, 33.1, 37.9, 41.3, 45.7],
            predelay_ms: 4.0,
            diffusion: &[(4.7, 0.70), (3.6, 0.70), (12.7, 0.62), (9.3, 0.62)],
            low_hz: 150.0,
            high_hz: 9000.0,
            treble_decay: 0.55,
            chirp: 0,
        },
        ReverbKind::Room => Character {
            lines_ms: [9.7, 11.9, 13.7, 16.3, 18.1, 21.1, 23.9, 27.1],
            predelay_ms: 6.0,
            diffusion: &[(2.9, 0.60), (4.3, 0.60), (7.1, 0.55)],
            low_hz: 110.0,
            high_hz: 6500.0,
            treble_decay: 0.45,
            chirp: 0,
        },
        ReverbKind::Hall => Character {
            lines_ms: [41.9, 48.7, 55.3, 61.1, 67.9, 74.3, 81.7, 89.3],
            predelay_ms: 22.0,
            diffusion: &[(5.3, 0.68), (7.9, 0.68), (13.1, 0.62), (17.3, 0.62)],
            low_hz: 100.0,
            high_hz: 6000.0,
            treble_decay: 0.40,
            chirp: 0,
        },
        // Three springs with slightly different lengths; the bright end is cut off hard.
        ReverbKind::Spring => Character {
            lines_ms: [33.3, 37.1, 41.9, 35.7, 39.5, 44.1, 31.1, 46.7],
            predelay_ms: 8.0,
            diffusion: &[(2.1, 0.45)],
            low_hz: 180.0,
            high_hz: 4300.0,
            treble_decay: 0.70,
            chirp: 40,
        },
    }
}

struct Delay {
    buf: Vec<f32>,
    pos: usize,
}

impl Delay {
    fn new(ms: f64, rate: f64) -> Self {
        Self {
            buf: vec![0.0; ((ms / 1000.0 * rate) as usize).max(2)],
            pos: 0,
        }
    }

    #[inline]
    fn oldest(&self) -> f64 {
        self.buf[self.pos] as f64
    }

    #[inline]
    fn push(&mut self, x: f64) {
        self.buf[self.pos] = flush(x) as f32;
        self.pos += 1;
        if self.pos == self.buf.len() {
            self.pos = 0;
        }
    }
}

struct Diffuser {
    line: Delay,
    g: f64,
}

impl Diffuser {
    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let old = self.line.oldest();
        let v = x - self.g * old;
        self.line.push(v);
        old + self.g * v
    }
}

pub struct ReverbTank {
    rate: f64,
    lines: Vec<Delay>,
    gains: [f64; LINES],
    damp: [f64; LINES],
    damp_coeff: [f64; LINES],
    predelay: Delay,
    diffusers: Vec<Diffuser>,
    chirp: Vec<(f64, f64)>,
    low: Biquad,
    high: Biquad,
    decay: Smoothed,
    mix: Ramp,
    treble_decay: f64,
    /// Slow drift of the stereo picture.
    wobble: f64,
    tilt: f64,
}

impl ReverbTank {
    pub fn new(kind: ReverbKind, decay_s: f64, mix: f64, rate: f64) -> Self {
        let c = character(kind);
        let mut tank = Self {
            rate,
            lines: c.lines_ms.iter().map(|&ms| Delay::new(ms, rate)).collect(),
            gains: [0.0; LINES],
            damp: [0.0; LINES],
            damp_coeff: [0.0; LINES],
            predelay: Delay::new(c.predelay_ms, rate),
            diffusers: c
                .diffusion
                .iter()
                .map(|&(ms, g)| Diffuser {
                    line: Delay::new(ms, rate),
                    g,
                })
                .collect(),
            chirp: vec![(0.0, 0.0); c.chirp],
            low: Biquad::new(Coeffs::highpass1(c.low_hz, rate)),
            high: Biquad::new(Coeffs::lowpass(c.high_hz, 0.7, rate)),
            decay: Smoothed::new(decay_s, 0.03, rate),
            mix: Ramp::new(mix, 0.02, rate, 1),
            treble_decay: c.treble_decay,
            wobble: 0.0,
            tilt: 0.0,
        };
        tank.update_decay();
        tank
    }

    pub fn set(&mut self, decay_s: f64, mix: f64) {
        self.decay.set(decay_s);
        self.mix.set(mix);
    }

    /// Sets the loss per pass so that every line fades by 60 dB in the decay time, and the
    /// treble faster than that.
    fn update_decay(&mut self) {
        for i in 0..LINES {
            let seconds = self.lines[i].buf.len() as f64 / self.rate;
            let low = 10f64.powf(-3.0 * seconds / self.decay.get());
            let high = 10f64.powf(-3.0 * seconds / (self.decay.get() * self.treble_decay));
            // One-pole low-pass in the loop whose gain at 5 kHz is high/low.
            let ratio = (high / low).clamp(0.02, 0.9999);
            let w = (TAU * 5000.0 / self.rate).cos();
            let r2 = ratio * ratio;
            let b = (1.0 - r2 * w) / (1.0 - r2);
            self.damp_coeff[i] = b - (b * b - 1.0).max(0.0).sqrt();
            self.gains[i] = low;
        }
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        if self.decay.step() {
            self.update_decay();
        }
        self.mix.control();
        self.wobble = (self.wobble + 0.4 * CONTROL_BLOCK as f64 / self.rate).fract();
        self.tilt = 0.12 * (self.wobble * TAU).sin();
        self.low.settle();
        self.high.settle();
    }

    pub fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        let tilt = self.tilt;

        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let mix = self.mix.advance();
            let mut x = self.predelay.oldest();
            self.predelay.push(0.5 * (*l + *r));
            x = self.high.tick(self.low.tick(x));
            // Stretched first-order all-passes (two samples per section) delay low
            // frequencies more than high ones, like a wave running along a coil.
            for (s1, s2) in &mut self.chirp {
                let v = x - 0.62 * *s2;
                let y = 0.62 * v + *s2;
                *s2 = *s1;
                *s1 = flush(v);
                x = y;
            }
            for d in &mut self.diffusers {
                x = d.tick(x);
            }

            let mut out = [0.0; LINES];
            for i in 0..LINES {
                let v = self.lines[i].oldest();
                self.damp[i] = flush(v + self.damp_coeff[i] * (self.damp[i] - v));
                out[i] = self.damp[i] * self.gains[i];
            }
            // Householder reflection: loses no energy and mixes every line into all others.
            let sum: f64 = out.iter().sum::<f64>() * (2.0 / LINES as f64);
            for i in 0..LINES {
                self.lines[i].push(x * if i % 2 == 0 { 0.5 } else { -0.5 } + out[i] - sum);
            }
            let wet_l = out[0] - out[2] + out[4] - out[6] + tilt * out[1];
            let wet_r = out[1] - out[3] + out[5] - out[7] - tilt * out[0];
            *l += mix * (0.9 * wet_l - *l * 0.25);
            *r += mix * (0.9 * wet_r - *r * 0.25);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn tail(kind: ReverbKind, decay: f64, seconds: f64) -> (Vec<f64>, Vec<f64>) {
        let mut tank = ReverbTank::new(kind, decay, 1.0, RATE);
        let mut l = vec![0.0; (seconds * RATE) as usize];
        // A short noise burst, so that every mode is excited.
        let mut seed = 1u32;
        for x in &mut l[..480] {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *x = seed as f64 / u32::MAX as f64 - 0.5;
        }
        let mut r = l.clone();
        for (a, b) in l.chunks_mut(32).zip(r.chunks_mut(32)) {
            tank.control();
            tank.process(a, b);
        }
        (l, r)
    }

    /// Decay time from the slope of the backward-integrated energy between -5 and -35 dB.
    fn rt60(x: &[f64]) -> f64 {
        let mut energy = vec![0.0; x.len()];
        let mut sum = 0.0;
        for i in (0..x.len()).rev() {
            sum += x[i] * x[i];
            energy[i] = sum;
        }
        let at = |db: f64| {
            let level = energy[0] * 10f64.powf(db / 10.0);
            energy.iter().position(|e| *e < level).unwrap_or(x.len()) as f64 / RATE
        };
        2.0 * (at(-35.0) - at(-5.0))
    }

    #[test]
    fn decay_time_is_close_to_the_setting() {
        for &kind in ReverbKind::ALL {
            for decay in [0.8, 2.0, 5.0] {
                let (l, _) = tail(kind, decay, decay * 1.5 + 0.5);
                let measured = rt60(&l[960..]);
                assert!(
                    (0.65..1.2).contains(&(measured / decay)),
                    "{kind:?} set to {decay} s measured {measured:.2} s"
                );
            }
        }
    }

    #[test]
    fn channels_are_decorrelated_and_equally_loud() {
        for &kind in ReverbKind::ALL {
            let (l, r) = tail(kind, 2.0, 2.0);
            let (l, r) = (&l[4800..], &r[4800..]);
            let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
            let (ll, rr, lr) = (dot(l, l), dot(r, r), dot(l, r));
            assert!((lr / (ll * rr).sqrt()).abs() < 0.4, "{kind:?}");
            assert!((0.5..2.0).contains(&(ll / rr)), "{kind:?}");
        }
    }

    #[test]
    fn the_longest_decay_is_stable() {
        for &kind in ReverbKind::ALL {
            let (l, _) = tail(kind, 20.0, 30.0);
            let energy = |s: &[f64]| s.iter().map(|x| x * x).sum::<f64>();
            assert!(
                energy(&l[1_200_000..1_400_000]) < energy(&l[100_000..300_000]),
                "{kind:?}"
            );
        }
    }
}
