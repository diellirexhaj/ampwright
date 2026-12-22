//! Measures how much of the available time the amp needs.
//! `cargo run --release -p ampwright-engine --example load`

use ampwright_engine::chain::Chain;
use ampwright_engine::model::*;
use ampwright_engine::synth::test_guitar;
use std::time::Instant;

fn main() {
    let mut simple = ChainSettings::default();
    simple.pickup.source = Pickup::new(PickupType::SingleCoil, PickupPosition::Bridge);
    let mut full = simple;
    full.sustain.on = true;
    full.gate.on = true;
    full.pitch.on = true;
    full.comp.on = true;
    full.wah = Wah {
        on: true,
        mode: WahMode::Auto,
        freq_hz: 500.0,
    };
    full.drive.on = true;
    full.amp.model = AmpModel::UsHighGain;
    full.eq_on = true;
    full.eq.iter_mut().for_each(|b| b.gain_db = 2.0);
    full.modulation = Modulation {
        on: true,
        kind: ModKind::Rotary,
        ..full.modulation
    };
    full.delay.on = true;
    full.reverb.on = true;

    let mut fuzz = simple;
    fuzz.drive.on = true;
    fuzz.drive.model = DriveModel::RoundFuzz;
    // With the volume block at rest and at work.
    let mut turned_down = fuzz;
    turned_down.volume.knob = 6.0;
    let mut retuned = simple;
    retuned.retune = -2.0;

    println!(
        "{:<22} {:>8} {:>6} {:>10} {:>12} {:>9}",
        "chain", "rate", "block", "mean load", "worst block", "build ms"
    );
    for (name, s) in [
        ("amp and cabinet", simple),
        ("with a fuzz", fuzz),
        ("guitar turned down", turned_down),
        ("in another tuning", retuned),
        ("every block switched on", full),
    ] {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let input = test_guitar(s.pickup.source, 8.0, rate);
            for block in [64usize, 256] {
                let started = Instant::now();
                let mut chain = Chain::new(&s, rate, None);
                let build = started.elapsed().as_secs_f64() * 1000.0;
                let (mut l, mut r) = (vec![0.0; block], vec![0.0; block]);
                let budget = block as f64 / rate;
                let mut times: Vec<f64> = input
                    .chunks_exact(block)
                    .map(|x| {
                        let started = Instant::now();
                        chain.process(x, &mut l, &mut r);
                        std::hint::black_box(&l);
                        started.elapsed().as_secs_f64() / budget
                    })
                    .collect();
                let mean = times.iter().sum::<f64>() / times.len() as f64;
                times.sort_by(f64::total_cmp);
                // The very worst blocks belong to the operating system on a desktop machine.
                let p999 = times[times.len() * 999 / 1000];
                println!(
                    "{name:<22} {rate:>8} {block:>6} {:>8.2} % {:>10.2} % {build:>9.1}",
                    100.0 * mean,
                    100.0 * p999
                );
            }
        }
    }
}
