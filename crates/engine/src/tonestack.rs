//! The passive treble/middle/bass network found, with different part values, in most tube
//! guitar amps.
//!
//! ```text
//!  in --+-- C1 --+
//!       |        R1 (treble, wiper = output)
//!       |        |
//!       R4       +------ C2 --+
//!       |        |            |
//!       +--------|------------+-- C3 --+
//!                R2 (bass)             |
//!                |                     |
//!                R3 (middle, wiper) ---+
//!                |
//!               ground
//! ```
//!
//! The transfer function is the symbolic solution published by Yeh and Smith,
//! "Discretization of the '59 Fender Bassman Tone Stack", DAFx 2006. The tests check it
//! against an independent numeric solution of the same circuit.

use crate::dsp::{audio_taper, flush};

/// Part values in ohm and farad.
#[derive(Clone, Copy, Debug)]
pub struct Parts {
    pub treble: f64,
    pub bass: f64,
    pub middle: f64,
    pub slope: f64,
    pub c1: f64,
    pub c2: f64,
    pub c3: f64,
}

impl Parts {
    pub const TWEED: Self = Self::new(250e3, 1e6, 25e3, 56e3, 250e-12, 20e-9, 20e-9);
    pub const US_CLEAN: Self = Self::new(250e3, 250e3, 10e3, 100e3, 250e-12, 100e-9, 47e-9);
    pub const US_HIGH_GAIN: Self = Self::new(250e3, 1e6, 25e3, 47e3, 500e-12, 20e-9, 20e-9);
    pub const BRIT: Self = Self::new(220e3, 1e6, 22e3, 33e3, 470e-12, 22e-9, 22e-9);
    /// The original has a fixed 10 k resistor instead of a middle control, which is where
    /// this pot sits at about 4 out of 10.
    pub const CHIME: Self = Self::new(1e6, 1e6, 25e3, 100e3, 56e-12, 22e-9, 22e-9);
    /// Approximation: the original network has a few more parts than this one.
    pub const LOUD_CLEAN: Self = Self::new(250e3, 470e3, 100e3, 100e3, 220e-12, 47e-9, 47e-9);
    /// Approximation of a solid-state preamp's network.
    pub const SOLID_STATE: Self = Self::new(250e3, 250e3, 15e3, 56e3, 330e-12, 100e-9, 33e-9);

    const fn new(
        treble: f64,
        bass: f64,
        middle: f64,
        slope: f64,
        c1: f64,
        c2: f64,
        c3: f64,
    ) -> Self {
        Self {
            treble,
            bass,
            middle,
            slope,
            c1,
            c2,
            c3,
        }
    }

    /// Numerator and denominator polynomials in s for wiper positions from 0 to 1.
    /// `l` is the fraction of the bass pot in circuit.
    fn analog(&self, t: f64, m: f64, l: f64) -> ([f64; 4], [f64; 4]) {
        let (r1, r2, r3, r4) = (self.treble, self.bass, self.middle, self.slope);
        let (c1, c2, c3) = (self.c1, self.c2, self.c3);
        let c123 = c1 * c2 * c3;

        let b1 = t * c1 * r1 + m * c3 * r3 + l * (c1 * r2 + c2 * r2) + (c1 * r3 + c2 * r3);
        let b2 = t * (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4)
            - m * m * (c1 * c3 + c2 * c3) * r3 * r3
            + m * (c1 * c3 * r1 * r3 + (c1 * c3 + c2 * c3) * r3 * r3)
            + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4)
            + l * m * (c1 * c3 + c2 * c3) * r2 * r3
            + (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r3 * r4);
        let b3 = l * m * c123 * (r1 * r2 * r3 + r2 * r3 * r4) - m * m * c123 * (r1 + r4) * r3 * r3
            + m * c123 * (r1 + r4) * r3 * r3
            + t * c123 * r1 * r3 * r4
            - t * m * c123 * r1 * r3 * r4
            + t * l * c123 * r1 * r2 * r4;

        let a1 = (c1 * r1 + c1 * r3 + c2 * r3 + c2 * r4 + c3 * r4)
            + m * c3 * r3
            + l * (c1 * r2 + c2 * r2);
        let a2 = m * (c1 * c3 * r1 * r3 - c2 * c3 * r3 * r4 + (c1 * c3 + c2 * c3) * r3 * r3)
            + l * m * (c1 * c3 + c2 * c3) * r2 * r3
            - m * m * (c1 * c3 + c2 * c3) * r3 * r3
            + l * (c1 * c2 * r2 * r4 + c1 * c2 * r1 * r2 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4)
            + (c1 * c2 * r1 * r4
                + c1 * c3 * r1 * r4
                + c1 * c2 * r3 * r4
                + c1 * c2 * r1 * r3
                + c1 * c3 * r3 * r4
                + c2 * c3 * r3 * r4);
        let a3 = l * m * c123 * (r1 * r2 * r3 + r2 * r3 * r4) - m * m * c123 * (r1 + r4) * r3 * r3
            + m * c123 * ((r1 + r4) * r3 * r3 - r1 * r3 * r4)
            + l * c123 * r1 * r2 * r4
            + c123 * r1 * r3 * r4;
        ([0.0, b1, b2, b3], [1.0, a1, a2, a3])
    }
}

/// Knob positions from 0 to 10.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knobs {
    pub bass: f64,
    pub middle: f64,
    pub treble: f64,
}

/// Digital version of the network, a third-order filter.
#[derive(Clone, Copy, Debug)]
pub struct ToneStack {
    parts: Parts,
    rate: f64,
    b: [f64; 4],
    a: [f64; 4],
    s: [f64; 3],
}

/// Pot travel for a knob. The very ends are kept off zero because a real pot never quite
/// gets there.
fn travel(knob: f64) -> f64 {
    (knob / 10.0).clamp(0.005, 0.995)
}

/// Bass pots have an audio taper; the other two are close enough to linear.
fn bass_travel(knob: f64) -> f64 {
    audio_taper(travel(knob))
}

impl ToneStack {
    pub fn new(parts: Parts, knobs: Knobs, rate: f64) -> Self {
        let mut stack = Self {
            parts,
            rate,
            b: [0.0; 4],
            a: [0.0; 4],
            s: [0.0; 3],
        };
        stack.set(knobs);
        stack
    }

    pub fn set(&mut self, knobs: Knobs) {
        let (b, a) = self.parts.analog(
            travel(knobs.treble),
            travel(knobs.middle),
            bass_travel(knobs.bass),
        );

        // Bilinear transform of a third-order section.
        let k = 2.0 * self.rate;
        let map = |c: [f64; 4]| {
            let (c0, c1, c2, c3) = (c[0], c[1] * k, c[2] * k * k, c[3] * k * k * k);
            [
                c0 + c1 + c2 + c3,
                3.0 * c0 + c1 - c2 - 3.0 * c3,
                3.0 * c0 - c1 - c2 + 3.0 * c3,
                c0 - c1 + c2 - c3,
            ]
        };
        let (b, a) = (map(b), map(a));
        self.b = b.map(|x| x / a[0]);
        self.a = a.map(|x| x / a[0]);
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        let (b, a) = (self.b, self.a);
        let [mut s0, mut s1, mut s2] = self.s;
        for x in buf {
            let y = b[0] * *x + s0;
            s0 = b[1] * *x - a[1] * y + s1;
            s1 = b[2] * *x - a[2] * y + s2;
            s2 = b[3] * *x - a[3] * y;
            *x = y;
        }
        self.s = [s0, s1, s2];
    }

    /// Clears denormals; call once per control block.
    pub fn settle(&mut self) {
        self.s = self.s.map(flush);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::gain_to_db;
    use realfft::num_complex::Complex;
    use std::f64::consts::PI;

    type C = Complex<f64>;

    /// Solves the circuit with nodal analysis, without using the formula under test.
    fn nodal(parts: &Parts, t: f64, m: f64, l: f64, freq: f64) -> f64 {
        const TOP: usize = 0;
        const OUT: usize = 1;
        const BOTTOM: usize = 2;
        const SLOPE: usize = 3;
        const JOINT: usize = 4;
        const WIPER: usize = 5;
        let w = 2.0 * PI * freq;
        let g = |r: f64| C::new(1.0 / r.max(1e-3), 0.0);
        let y = |c: f64| C::new(0.0, w * c);
        // Admittance matrix with the source current in the last column.
        let mut a = [[C::default(); 7]; 6];
        let mut between = |i: usize, j: usize, y: C| {
            a[i][i] += y;
            a[j][j] += y;
            a[i][j] -= y;
            a[j][i] -= y;
        };
        between(TOP, OUT, g((1.0 - t) * parts.treble));
        between(OUT, BOTTOM, g(t * parts.treble));
        between(BOTTOM, SLOPE, y(parts.c2));
        between(BOTTOM, JOINT, g(l * parts.bass));
        between(SLOPE, WIPER, y(parts.c3));
        between(JOINT, WIPER, g((1.0 - m) * parts.middle));
        a[WIPER][WIPER] += g(m * parts.middle);
        // The 1 V source feeds C1 and the slope resistor.
        a[TOP][TOP] += y(parts.c1);
        a[TOP][6] += y(parts.c1);
        a[SLOPE][SLOPE] += g(parts.slope);
        a[SLOPE][6] += g(parts.slope);

        for i in 0..6 {
            let pivot = (i..6)
                .max_by(|&p, &q| a[p][i].norm().total_cmp(&a[q][i].norm()))
                .unwrap();
            a.swap(i, pivot);
            for r in 0..6 {
                if r != i {
                    let f = a[r][i] / a[i][i];
                    for c in i..7 {
                        let v = a[i][c];
                        a[r][c] -= f * v;
                    }
                }
            }
        }
        (a[OUT][6] / a[OUT][OUT]).norm()
    }

    fn digital(stack: &ToneStack, freq: f64) -> f64 {
        let z = C::from_polar(1.0, -2.0 * PI * freq / stack.rate);
        let poly = |c: &[f64; 4]| (z * c[3] + c[2]) * z * z + z * c[1] + c[0];
        (poly(&stack.b) / poly(&stack.a)).norm()
    }

    #[test]
    fn follows_the_circuit_for_every_amp_family() {
        let families = [
            Parts::TWEED,
            Parts::US_CLEAN,
            Parts::US_HIGH_GAIN,
            Parts::BRIT,
            Parts::CHIME,
            Parts::LOUD_CLEAN,
            Parts::SOLID_STATE,
        ];
        let mut worst = 0f64;
        for parts in families {
            for [bass, middle, treble] in [
                [5.0, 5.0, 5.0],
                [0.0, 10.0, 3.0],
                [10.0, 0.0, 10.0],
                [7.0, 2.0, 0.0],
            ] {
                let stack = ToneStack::new(
                    parts,
                    Knobs {
                        bass,
                        middle,
                        treble,
                    },
                    384_000.0,
                );
                for freq in [
                    40.0, 82.0, 200.0, 500.0, 800.0, 2000.0, 5000.0, 10_000.0, 16_000.0,
                ] {
                    let expected = nodal(
                        &parts,
                        travel(treble),
                        travel(middle),
                        bass_travel(bass),
                        freq,
                    );
                    let error = gain_to_db(digital(&stack, freq)) - gain_to_db(expected);
                    worst = worst.max(error.abs());
                    assert!(
                        error.abs() < 0.1,
                        "{parts:?} bass {bass} middle {middle} treble {treble} at {freq} Hz: {error:.3} dB"
                    );
                }
            }
        }
        println!("largest deviation from the circuit: {worst:.4} dB");
    }

    #[test]
    fn knobs_move_their_own_range() {
        let level = |bass, middle, treble, f| {
            gain_to_db(digital(
                &ToneStack::new(
                    Parts::BRIT,
                    Knobs {
                        bass,
                        middle,
                        treble,
                    },
                    384_000.0,
                ),
                f,
            ))
        };
        let range = |low: f64, high: f64| high - low;
        let bass = range(level(0.0, 5.0, 5.0, 80.0), level(10.0, 5.0, 5.0, 80.0));
        let middle = range(level(5.0, 0.0, 5.0, 500.0), level(5.0, 10.0, 5.0, 500.0));
        let treble = range(level(5.0, 5.0, 0.0, 5000.0), level(5.0, 5.0, 10.0, 5000.0));
        println!("range: bass {bass:.1} dB, middle {middle:.1} dB, treble {treble:.1} dB");
        // The middle control of this network is known to be the weakest of the three.
        assert!(bass > 6.0 && middle > 3.0 && treble > 6.0);
    }

    #[test]
    fn stays_stable_while_knobs_are_swept() {
        let mut stack = ToneStack::new(
            Parts::BRIT,
            Knobs {
                bass: 5.0,
                middle: 5.0,
                treble: 5.0,
            },
            384_000.0,
        );
        let mut peak = 0f64;
        for block in 0..4000 {
            let k = 5.0 + 5.0 * (block as f64 * 0.05).sin();
            stack.set(Knobs {
                bass: k,
                middle: 10.0 - k,
                treble: k,
            });
            let mut buf = [0.0; 256];
            for (i, x) in buf.iter_mut().enumerate() {
                *x = ((block * 256 + i) as f64 * 0.003).sin();
            }
            stack.process(&mut buf);
            peak = buf.iter().fold(peak, |p, x| p.max(x.abs()));
        }
        assert!(peak < 1.5, "passive network peaked at {peak}");
    }
}
