//! Chorus, flanger, phaser, vibe, tremolo, vibrato and rotary speaker. Stereo out.

use crate::dsp::filters::{Biquad, Coeffs, Svf};
use crate::dsp::smooth::{Ramp, Smoothed};
use crate::dsp::{flush, one_pole_coeff};
use crate::model::ModKind;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Longest modulated delay in seconds.
const LINE_SECONDS: f64 = 0.040;

/// Delay line read between samples with cubic interpolation.
struct Line {
    buf: Vec<f64>,
    pos: usize,
}

impl Line {
    fn new(seconds: f64, rate: f64) -> Self {
        let len = ((seconds * rate) as usize + 8).next_power_of_two();
        Self {
            buf: vec![0.0; len],
            pos: 0,
        }
    }

    #[inline]
    fn push(&mut self, x: f64) {
        self.pos = (self.pos + 1) & (self.buf.len() - 1);
        self.buf[self.pos] = flush(x);
    }

    /// `delay` in samples, at least 1.
    #[inline]
    fn read(&self, delay: f64) -> f64 {
        let mask = self.buf.len() - 1;
        let delay = delay.clamp(1.0, (self.buf.len() - 4) as f64);
        let whole = delay as usize;
        let t = delay - whole as f64;
        let at = |d: usize| self.buf[self.pos.wrapping_sub(d) & mask];
        let (a, b, c, d) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
        // Catmull-Rom through b and c.
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    }
}

#[derive(Clone, Copy, Default)]
struct AllPass {
    s: f64,
}

impl AllPass {
    /// First-order all-pass with `g` = tan(pi f / rate).
    #[inline]
    fn tick(&mut self, x: f64, g: f64) -> f64 {
        let a = (g - 1.0) / (g + 1.0);
        let y = a * x + self.s;
        self.s = flush(x - a * y);
        y
    }
}

/// Speeds up and slows down like a motor instead of jumping.
struct Rotor {
    phase: f64,
    hz: f64,
    inertia: f64,
}

pub struct Modulator {
    kind: ModKind,
    rate: f64,
    rate_hz: Smoothed,
    depth: Ramp,
    mix: Ramp,
    phase: f64,
    left: Line,
    right: Line,
    feedback: [f64; 2],
    stages: [[AllPass; 6]; 2],
    warm: [Biquad; 2],
    split: Svf,
    horn: Rotor,
    drum: Rotor,
}

impl Modulator {
    pub fn new(kind: ModKind, rate_hz: f64, depth: f64, mix: f64, rate: f64) -> Self {
        // Bucket-brigade choruses are dull in the wet path.
        let warm = Biquad::new(Coeffs::lowpass(7000.0, 0.7, rate));
        let rotor = |seconds: f64, hz: f64| Rotor {
            phase: 0.0,
            hz,
            inertia: one_pole_coeff(seconds, rate),
        };
        Self {
            kind,
            rate,
            rate_hz: Smoothed::new(rate_hz, 0.05, rate),
            depth: Ramp::new(depth / 10.0, 0.03, rate, 1),
            mix: Ramp::new(mix, 0.03, rate, 1),
            phase: 0.0,
            left: Line::new(LINE_SECONDS, rate),
            right: Line::new(LINE_SECONDS, rate),
            feedback: [0.0; 2],
            stages: [[AllPass::default(); 6]; 2],
            warm: [warm; 2],
            split: Svf::default(),
            horn: rotor(0.8, rate_hz),
            drum: rotor(2.5, rate_hz * 0.85),
        }
    }

    pub fn set(&mut self, rate_hz: f64, depth: f64, mix: f64) {
        self.rate_hz.set(rate_hz);
        self.depth.set(depth / 10.0);
        self.mix.set(mix);
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        self.rate_hz.step();
        self.depth.control();
        self.mix.control();
        self.warm.iter_mut().for_each(Biquad::settle);
        self.split.settle();
    }

    pub fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        let hz = self.rate_hz.get();
        let step = hz / self.rate;
        let ms = self.rate / 1000.0;

        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (depth, mix) = (self.depth.advance(), self.mix.advance());
            self.phase += step;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let lfo = |offset: f64| ((self.phase + offset) * TAU).sin();
            let (dry_l, dry_r) = (*l, *r);

            let (wet_l, wet_r) = match self.kind {
                ModKind::Chorus => {
                    self.left.push(dry_l);
                    self.right.push(dry_r);
                    let sweep = 0.3 + 3.2 * depth;
                    let a = self.left.read((8.0 + sweep * lfo(0.0)) * ms);
                    let b = self.right.read((8.6 + sweep * lfo(0.25)) * ms);
                    (self.warm[0].tick(a), self.warm[1].tick(b))
                }
                ModKind::Vibrato => {
                    self.left.push(dry_l);
                    self.right.push(dry_r);
                    let delay = (4.0 + 2.6 * depth * lfo(0.0)) * ms;
                    (self.left.read(delay), self.right.read(delay))
                }
                ModKind::Flanger => {
                    // Exponential sweep, slowest where the comb is densest.
                    let sweep = |o: f64| 0.4 * (1.0 + 14.0 * depth).powf(0.5 + 0.5 * lfo(o));
                    let a = self.left.read(sweep(0.0) * ms);
                    let b = self.right.read(sweep(0.18) * ms);
                    self.left.push(dry_l + 0.55 * a);
                    self.right.push(dry_r + 0.55 * b);
                    (a, b)
                }
                ModKind::Phaser => {
                    let mut out = [dry_l, dry_r];
                    for (ch, x) in out.iter_mut().enumerate() {
                        let sweep = 0.5 + 0.5 * lfo(0.25 * ch as f64 * depth);
                        let hz = 280.0 * (1.0 + 11.0 * depth).powf(sweep);
                        let g = (PI * hz / self.rate).tan();
                        let mut y = *x + 0.35 * self.feedback[ch];
                        for stage in &mut self.stages[ch][..4] {
                            y = stage.tick(y, g);
                        }
                        self.feedback[ch] = y;
                        *x = y;
                    }
                    (out[0], out[1])
                }
                ModKind::Vibe => {
                    // One lamp lights four cells with very different capacitors. The lamp
                    // heats faster than it cools, hence the uneven throb.
                    let throb = (0.5 + 0.5 * lfo(0.0)).powf(1.8);
                    let mut out = [dry_l, dry_r];
                    for (ch, x) in out.iter_mut().enumerate() {
                        let mut y = *x;
                        for (stage, base) in
                            self.stages[ch].iter_mut().zip([70.0, 210.0, 480.0, 1500.0])
                        {
                            let hz = base * (1.0 + 5.0 * depth * throb);
                            y = stage.tick(y, (PI * hz / self.rate).tan());
                        }
                        *x = y * (1.0 - 0.25 * depth * (1.0 - throb));
                    }
                    (out[0], out[1])
                }
                ModKind::Tremolo => {
                    // Between a sine and the squarer shape of an optical tremolo.
                    let shape = (1.6 * lfo(0.0)).tanh() / 1.6f64.tanh();
                    let gain = 1.0 - depth * (0.5 - 0.5 * shape);
                    (dry_l * gain, dry_r * gain)
                }
                ModKind::Rotary => {
                    self.horn.hz += (hz - self.horn.hz) * self.horn.inertia;
                    self.drum.hz += (hz * 0.85 - self.drum.hz) * self.drum.inertia;
                    for rotor in [&mut self.horn, &mut self.drum] {
                        rotor.phase += rotor.hz / self.rate;
                        rotor.phase -= rotor.phase.floor();
                    }
                    let g = (PI * 800.0 / self.rate).tan();
                    let split = self.split.tick(0.5 * (dry_l + dry_r), g, 2.0);
                    self.left.push(split.high);
                    self.right.push(split.low);
                    // Two microphones, a quarter turn apart.
                    let horn = |angle: f64| {
                        let (s, c) = (self.horn.phase * TAU + angle).sin_cos();
                        self.left.read((1.5 + 0.55 * depth * s) * ms)
                            * (1.0 - 0.45 * depth * (1.0 - c))
                    };
                    let drum = |angle: f64| {
                        let (s, c) = (self.drum.phase * TAU + angle).sin_cos();
                        self.right.read((1.5 + 0.20 * depth * s) * ms)
                            * (1.0 - 0.22 * depth * (1.0 - c))
                    };
                    (horn(0.0) + drum(0.0), horn(FRAC_PI_2) + drum(FRAC_PI_2))
                }
            };

            // Combs and all-passes need both paths; a pitch or volume wobble replaces the dry one.
            let dry_gain = 1.0 - mix;
            *l = dry_gain * dry_l + mix * wet_l;
            *r = dry_gain * dry_r + mix * wet_r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::spectrum::tone_level;

    const RATE: f64 = 48_000.0;

    fn run(kind: ModKind, rate_hz: f64, depth: f64, mix: f64, freq: f64) -> (Vec<f64>, Vec<f64>) {
        let mut m = Modulator::new(kind, rate_hz, depth, mix, RATE);
        let x: Vec<f64> = (0..96_000)
            .map(|n| 0.5 * (TAU * freq * n as f64 / RATE).sin())
            .collect();
        let (mut l, mut r) = (x.clone(), x);
        for (a, b) in l.chunks_mut(32).zip(r.chunks_mut(32)) {
            m.control();
            m.process(a, b);
        }
        (l, r)
    }

    #[test]
    fn zero_mix_is_the_dry_signal() {
        for &kind in ModKind::ALL {
            let (l, r) = run(kind, 3.0, 10.0, 0.0, 440.0);
            for (n, (a, b)) in l.iter().zip(&r).enumerate() {
                let dry = 0.5 * (TAU * 440.0 * n as f64 / RATE).sin();
                assert!(
                    (a - dry).abs() < 1e-12 && (b - dry).abs() < 1e-12,
                    "{kind:?}"
                );
            }
        }
    }

    #[test]
    fn everything_stays_bounded_at_the_extremes() {
        for &kind in ModKind::ALL {
            let (l, r) = run(kind, 20.0, 10.0, 1.0, 997.0);
            let peak = l.iter().chain(&r).fold(0f64, |p, x| p.max(x.abs()));
            assert!(peak.is_finite() && peak < 1.6, "{kind:?} peaked at {peak}");
            assert!(peak > 0.05, "{kind:?} went silent");
        }
    }

    #[test]
    fn tremolo_moves_the_level_at_its_rate() {
        let (l, _) = run(ModKind::Tremolo, 4.0, 10.0, 1.0, 1000.0);
        // Amplitude modulation shows up as side bands at the tremolo rate.
        let side = tone_level(&l, 1004.0, RATE) - tone_level(&l, 1000.0, RATE);
        assert!((-9.0..0.0).contains(&side), "{side}");
    }

    #[test]
    fn vibrato_bends_the_pitch_without_changing_the_level() {
        let (l, _) = run(ModKind::Vibrato, 5.0, 8.0, 1.0, 1000.0);
        // Pitch from the distance between upward zero crossings, interpolated.
        let crossings: Vec<f64> = (4800..l.len() - 1)
            .filter(|&n| l[n] < 0.0 && l[n + 1] >= 0.0)
            .map(|n| n as f64 - l[n] / (l[n + 1] - l[n]))
            .collect();
        let pitch = crossings.windows(2).map(|w| RATE / (w[1] - w[0]));
        let (low, high) = pitch.fold((f64::MAX, 0f64), |(a, b), f| (a.min(f), b.max(f)));
        let cents = |f: f64| 1200.0 * (f / 1000.0).log2();
        assert!(
            (80.0..150.0).contains(&cents(high)),
            "up {:.0} cents",
            cents(high)
        );
        assert!(
            (-150.0..-80.0).contains(&cents(low)),
            "down {:.0} cents",
            cents(low)
        );
        let peak = |s: &[f64]| s.iter().fold(0f64, |p, x| p.max(x.abs()));
        assert!((peak(&l[48_000..60_000]) - 0.5).abs() < 0.01);
    }
}
