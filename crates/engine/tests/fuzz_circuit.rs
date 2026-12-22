//! A reference for the clean-up of a fuzz: the textbook circuit with two silicon transistors,
//! solved node by node in time, with pickup, volume pot and cable in front of it. It is far
//! too slow to play through and shows what the quick model in `volume.rs` has to do.

use std::f64::consts::TAU;

const NODES: usize = 8;
const GROUND: usize = usize::MAX;
type Matrix = [[f64; NODES]; NODES];

fn connect(g: &mut Matrix, i: usize, j: usize, siemens: f64) {
    for n in [i, j] {
        if n != GROUND {
            g[n][n] += siemens;
        }
    }
    if i != GROUND && j != GROUND {
        g[i][j] -= siemens;
        g[j][i] -= siemens;
    }
}

/// Gauss with pivoting.
fn solve(mut a: Matrix, mut b: [f64; NODES]) -> [f64; NODES] {
    for k in 0..NODES {
        let pivot = (k..NODES)
            .max_by(|i, j| a[*i][k].abs().total_cmp(&a[*j][k].abs()))
            .unwrap();
        a.swap(k, pivot);
        b.swap(k, pivot);
        for i in k + 1..NODES {
            let f = a[i][k] / a[k][k];
            for j in k..NODES {
                a[i][j] -= f * a[k][j];
            }
            b[i] -= f * b[k];
        }
    }
    for k in (0..NODES).rev() {
        for j in k + 1..NODES {
            b[k] -= a[k][j] * b[j];
        }
        b[k] /= a[k][k];
    }
    b
}

/// Newton's method for the linear network `g`, the currents `source` and two transistors in
/// the simple Ebers-Moll form.
fn settle(mut v: [f64; NODES], g: &Matrix, source: &[f64; NODES]) -> [f64; NODES] {
    const VT: f64 = 0.02585;
    const IS: f64 = 1e-14;
    const REVERSE: f64 = 2.0;
    for _ in 0..80 {
        let mut jacobian = *g;
        let mut error: [f64; NODES] =
            std::array::from_fn(|i| (0..NODES).map(|j| g[i][j] * v[j]).sum::<f64>() - source[i]);
        // Base, collector, emitter, current gain.
        for (b, c, e, gain) in [(2, 3, GROUND, 100.0), (3, 6, 4, 120.0)] {
            let at = |n: usize| if n == GROUND { 0.0 } else { v[n] };
            let forward = ((at(b) - at(e)).min(0.9) / VT).exp();
            let reverse = ((at(b) - at(c)).min(0.9) / VT).exp();
            let collector = IS * (forward - reverse) - IS / REVERSE * (reverse - 1.0);
            let base = IS / gain * (forward - 1.0) + IS / REVERSE * (reverse - 1.0);
            let (gf, gr) = (IS * forward / VT, IS * reverse / VT);
            for (node, current, by_be, by_bc) in [
                (c, collector, gf, -gr - gr / REVERSE),
                (b, base, gf / gain, gr / REVERSE),
                (e, -collector - base, -gf - gf / gain, gr),
            ] {
                if node == GROUND {
                    continue;
                }
                error[node] += current;
                jacobian[node][b] += by_be + by_bc;
                jacobian[node][c] -= by_bc;
                if e != GROUND {
                    jacobian[node][e] -= by_be;
                }
            }
        }
        let step = solve(jacobian, error.map(|x| -x));
        let largest = step.iter().fold(0f64, |m, x| m.max(x.abs()));
        let limit = (0.3 / largest.max(1e-12)).min(1.0);
        for (v, d) in v.iter_mut().zip(step) {
            *v += d * limit;
        }
        if largest < 1e-9 {
            break;
        }
    }
    v
}

/// Distortion in percent and level in dB of a 220 Hz note of a single coil.
fn play(knob: f64, fuzz: f64, volts: f64) -> (f64, f64) {
    const RATE: f64 = 96_000.0;
    const HZ: f64 = 220.0;
    let (henry, ohm, farad, load, pot) = (2.4, 6200.0, 110e-12, 115e3, 250e3);
    let open = (81f64.powf(knob / 10.0) - 1.0) / 80.0;
    let losses: f64 = 1.0 / load - 1.0 / pot - 1e-6;

    // Coil, wiper of the volume pot, base 1, collector 1, emitter 2, wiper of the fuzz pot,
    // collector 2, output.
    let mut dc = [[0.0; NODES]; NODES];
    connect(&mut dc, 0, GROUND, losses.max(1e-9));
    connect(&mut dc, 0, 1, 1.0 / ((1.0 - open) * pot + 1.0));
    connect(&mut dc, 1, GROUND, 1.0 / (open * pot + 1.0));
    connect(&mut dc, 2, 4, 1.0 / 100e3);
    connect(&mut dc, 3, GROUND, 1.0 / 33e3);
    connect(&mut dc, 4, 5, 1.0 / (1e3 * (1.0 - fuzz) + 1.0));
    connect(&mut dc, 5, GROUND, 1.0 / (1e3 * fuzz + 1.0));
    connect(&mut dc, 7, GROUND, 1.0 / 330.0);
    // Trimmed so that the second collector rests near half of the supply.
    connect(&mut dc, 7, 6, 1.0 / 4.2e3);
    let mut supply = [0.0; NODES];
    supply[3] = 9.0 / 33e3;
    supply[7] = 9.0 / 330.0;

    let capacitors = [
        (0, GROUND, farad),
        (1, GROUND, 550e-12),
        (1, 2, 2.2e-6),
        (5, GROUND, 20e-6),
        (3, 2, 100e-12),
    ];
    let mut ac = dc;
    for (i, j, c) in capacitors {
        connect(&mut ac, i, j, c * RATE);
    }
    let coil = 1.0 / (ohm + henry * RATE);
    ac[0][0] += coil;
    dc[0][0] += 1.0 / ohm;
    let mut v = settle([0.0, 0.0, 0.6, 1.3, 0.7, 0.7, 5.0, 8.8], &dc, &supply);
    assert!((3.5..6.5).contains(&v[6]), "bias at {:.1} V", v[6]);

    let mut current = 0.0;
    let mut out = Vec::new();
    // Eleven waves to settle, eleven to measure.
    let half = (11.0 * RATE / HZ) as usize;
    for n in 0..2 * half {
        let t = (n + 1) as f64 / RATE;
        let string = volts * (TAU * HZ * t).sin() * (t / 0.02).min(1.0);
        let mut source = supply;
        for (i, j, c) in capacitors {
            let charge = c * RATE * (v[i] - if j == GROUND { 0.0 } else { v[j] });
            source[i] += charge;
            if j != GROUND {
                source[j] -= charge;
            }
        }
        let push = string + henry * RATE * current;
        source[0] += coil * push;
        v = settle(v, &ac, &source);
        current = coil * (push - v[0]);
        if n >= half {
            out.push(v[7]);
        }
    }
    let level = |k: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, x) in out.iter().enumerate() {
            let w = TAU * n as f64 / out.len() as f64;
            let window = 1.0 - w.cos();
            let (s, c) = (11.0 * k * w).sin_cos();
            re += window * x * c;
            im += window * x * s;
        }
        2.0 * re.hypot(im) / out.len() as f64
    };
    let above: f64 = (2..20).map(|k| level(k as f64).powi(2)).sum();
    (100.0 * above.sqrt() / level(1.0), 20.0 * level(1.0).log10())
}

#[test]
fn the_circuit_cleans_up_when_the_guitar_is_turned_down() {
    println!("single coil, 0.18 V, distortion in % at volume 10, 9, 8, 6, 4:");
    for fuzz in [0.6, 0.9, 0.96, 1.0] {
        let distortion = [10.0, 9.0, 8.0, 6.0, 4.0].map(|knob| play(knob, fuzz, 0.18).0);
        // The loss for a signal too small to distort tells the input resistance.
        let loss = [8.0, 5.0].map(|k| play(k, fuzz, 2e-5).1 - play(10.0, fuzz, 2e-5).1);
        println!("  fuzz {fuzz:4}: {distortion:5.1?}, level at 8 and 5: {loss:.1?} dB");
        assert!(distortion[0] > 35.0);
        assert!(loss[0] < -22.0 && loss[0] > -28.0);
        // Anything but the very end of the fuzz knob is nearly clean at 6.
        if fuzz < 0.95 {
            assert!(distortion[3] < 2.0);
        }
    }
}
