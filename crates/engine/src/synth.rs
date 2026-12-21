//! A plucked-string test signal made in code, so that levels can be measured without any
//! recording. It is a Karplus-Strong string bank seen through a pickup model, scaled to the
//! volts a hard strum of that pickup delivers. It is a level and test source, not an
//! instrument.

use crate::dsp::filters::Biquad;
use crate::dsp::filters::Coeffs;
use crate::model::Pickup;
use crate::pickup::{resonance, strum_volts};

struct Pluck {
    at_seconds: f64,
    hz: f64,
    level: f64,
}

/// Deterministic noise.
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    /// Uniform in -1..1.
    pub fn sample(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f64 / u32::MAX as f64 * 2.0 - 1.0
    }
}

fn add_pluck(out: &mut [f64], rate: f64, pluck: &Pluck, noise: &mut Noise) {
    let period = rate / pluck.hz;
    // The loop filter averages neighbours, which adds half a sample of delay.
    let len = (period - 0.5).floor().max(2.0) as usize;
    let frac = period - 0.5 - len as f64;
    let tune = (1.0 - frac) / (1.0 + frac);
    let mut line: Vec<f64> = (0..len).map(|_| noise.sample()).collect();
    // A pick is not white noise: soften it, and pluck at a sixth of the string.
    for _ in 0..3 {
        let first = line[0];
        for i in 0..len - 1 {
            line[i] = 0.5 * (line[i] + line[i + 1]);
        }
        line[len - 1] = 0.5 * (line[len - 1] + first);
    }
    let copy = line.clone();
    for i in 0..len {
        line[i] -= copy[(i + len / 6) % len];
    }
    // About six seconds of decay on a low string, shorter on high ones.
    let loss = 10f64.powf(-3.0 / (6.0 * (110.0 / pluck.hz).sqrt() * pluck.hz));
    let (mut pos, mut last, mut ap_in, mut ap_out) = (0, 0.0, 0.0, 0.0);
    let start = (pluck.at_seconds * rate) as usize;
    let attack = (0.0006 * rate).max(1.0);
    for (n, x) in out.iter_mut().skip(start).enumerate() {
        let y = line[pos];
        let filtered = 0.5 * (y + last) * loss;
        last = y;
        let tuned = tune * (filtered - ap_out) + ap_in;
        ap_in = filtered;
        ap_out = tuned;
        line[pos] = tuned;
        pos = (pos + 1) % len;
        *x += y * pluck.level * (n as f64 / attack).min(1.0);
    }
}

const CHORDS: [&[f64]; 2] = [
    &[82.41, 123.47, 164.81, 207.65, 246.94, 329.63],
    &[110.0, 164.81, 220.0, 277.18, 329.63],
];

fn strum(at: f64, chord: &[f64], level: f64) -> impl Iterator<Item = Pluck> {
    chord.iter().enumerate().map(move |(i, &hz)| Pluck {
        at_seconds: at + 0.007 * i as f64,
        hz,
        level,
    })
}

/// A two-bar phrase: strummed chords, then single notes. Volts at the amp input for the
/// given pickup, peaking at that pickup's hard-strum level.
pub fn test_guitar(pickup: Pickup, seconds: f64, rate: f64) -> Vec<f32> {
    let mut plucks = Vec::new();
    let mut bar = 0.0;
    while bar < seconds {
        for (c, chord) in CHORDS.iter().enumerate() {
            plucks.extend(strum(bar + c as f64, chord, 1.0));
            plucks.extend(strum(bar + c as f64 + 0.5, chord, 0.65));
        }
        for (i, hz) in [329.63, 392.0, 440.0, 493.88, 587.33, 493.88]
            .into_iter()
            .enumerate()
        {
            plucks.push(Pluck {
                at_seconds: bar + 2.0 + 0.33 * i as f64,
                hz,
                level: 1.6,
            });
        }
        bar += 4.0;
    }
    render(&plucks, pickup, seconds, rate)
}

/// What the calibration asks for: hard strums with a pause after each. No two are equally
/// hard, as with a real hand.
pub fn hard_strums(pickup: Pickup, count: usize, rate: f64) -> Vec<f32> {
    let mut hand = Noise::new(9);
    let plucks: Vec<Pluck> = (0..count)
        .flat_map(|i| {
            let level = 0.85 + 0.15 * hand.sample();
            strum(0.3 + 0.9 * i as f64, CHORDS[i % 2], level)
        })
        .collect();
    render(&plucks, pickup, 0.6 + 0.9 * count as f64, rate)
}

fn render(plucks: &[Pluck], pickup: Pickup, seconds: f64, rate: f64) -> Vec<f32> {
    let mut out = vec![0.0; (seconds * rate) as usize];
    let mut noise = Noise::new(20_250_101);
    for pluck in plucks {
        add_pluck(&mut out, rate, pluck, &mut noise);
    }
    let r = resonance(pickup.kind);
    let mut coil = Biquad::new(Coeffs::lowpass(r.freq_hz, r.q, rate));
    let mut body = Biquad::new(Coeffs::highpass1(70.0, rate));
    out.iter_mut().for_each(|x| *x = coil.tick(body.tick(*x)));
    let peak = out.iter().fold(1e-9f64, |p, x| p.max(x.abs()));
    let gain = strum_volts(pickup) / peak;
    out.into_iter().map(|x| (x * gain) as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::spectrum::tone_level;

    #[test]
    fn the_test_guitar_is_in_tune_and_at_level() {
        let pickup = Pickup::default();
        let mut out = vec![0.0; 48_000];
        let pluck = Pluck {
            at_seconds: 0.0,
            hz: 440.0,
            level: 1.0,
        };
        add_pluck(&mut out, 48_000.0, &pluck, &mut Noise::new(3));
        let at = |f| tone_level(&out[4800..28_800], f, 48_000.0);
        assert!(at(440.0) > at(446.0) + 6.0 && at(440.0) > at(434.0) + 6.0);

        let guitar = test_guitar(pickup, 4.0, 48_000.0);
        let peak = guitar.iter().fold(0f32, |p, x| p.max(x.abs()));
        assert!((peak as f64 - strum_volts(pickup)).abs() < 1e-3);
    }
}
