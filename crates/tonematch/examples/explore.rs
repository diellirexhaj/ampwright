//! How well every number tells tones apart, and how much it depends on what is played.
use ampwright_engine::{
    chain::Chain,
    model::*,
    synth::{self, Phrase},
};
use ampwright_tonematch::measure::*;
use std::time::Instant;
fn main() {
    let pickup = Pickup::default();
    let phrases = [Phrase::Arpeggio, Phrase::Riff, Phrase::Lead].map(|p| {
        let (n, s) = p.notes(40.0);
        synth::play(&n, pickup, s, RATE)
    });
    let mut rows = vec![];
    let start = Instant::now();
    std::thread::scope(|scope| {
        let mut jobs = vec![];
        for amp in [
            AmpModel::UsClean,
            AmpModel::BritChime,
            AmpModel::BritPlexi,
            AmpModel::Brit800,
            AmpModel::UsHighGain,
            AmpModel::UsLead,
        ] {
            let phrases = &phrases;
            jobs.push(scope.spawn(move || {
                let mut out = vec![];
                for gain in [1.5, 4.0, 6.5, 9.0] {
                    let mut s = ChainSettings::default();
                    s.pickup = PickupMatch {
                        on: true,
                        source: pickup,
                        target: pickup,
                        offset_db: 0.0,
                    };
                    s.amp.model = amp;
                    s.amp.gain = gain;
                    s.cab.model = CabModel::V304x12;
                    out.push((
                        amp,
                        gain,
                        phrases.each_ref().map(|x| {
                            let mut c = Chain::new(&s, RATE, None);
                            let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
                            c.process(x, &mut l, &mut r);
                            Measures::of(&l).unwrap().character
                        }),
                    ));
                }
                out
            }));
        }
        for j in jobs {
            rows.extend(j.join().unwrap());
        }
    });
    println!(
        "{:.1} s for {} renders",
        start.elapsed().as_secs_f64(),
        rows.len() * 3
    );
    for (a, g, c) in &rows {
        println!(
            "{:18} {g:3} {}",
            a.id(),
            (0..CHARACTER)
                .map(|i| format!("{:6.1}", (c[0][i] + c[1][i] + c[2][i]) / 3.0))
                .collect::<String>()
        );
    }
    let n = rows.len() as f64;
    let mut line = String::new();
    for i in 0..CHARACTER {
        let means: Vec<f64> = rows
            .iter()
            .map(|r| (r.2[0][i] + r.2[1][i] + r.2[2][i]) / 3.0)
            .collect();
        let m = means.iter().sum::<f64>() / n;
        let between = means.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
        // After taking away what the phrase alone does.
        let within = (0..3)
            .map(|p| {
                rows.iter()
                    .zip(&means)
                    .map(|(r, x)| (r.2[p][i] - x).powi(2))
                    .sum::<f64>()
            })
            .sum::<f64>()
            / (3.0 * n);
        line += &format!("{:6.2}", (between / within).sqrt());
    }
    println!("between/within         {line}");
}
