use ampwright_engine::{
    chain::Chain,
    model::*,
    synth::{self, Note, Phrase, midi_hz},
};
use ampwright_tonematch::measure::*;
fn main() {
    let pickup = Pickup::default();
    let run = |amp, gain, x: &[f32]| {
        let mut s = ChainSettings::default();
        s.amp.model = amp;
        s.amp.gain = gain;
        let mut c = Chain::new(&s, RATE, None);
        let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
        c.process(x, &mut l, &mut r);
        Measures::of(&l).unwrap().character
    };
    let picked = |step: f64, len: f64, low: f64| -> Vec<Note> {
        [0., 4., 7., 12., 7., 4., 9., 5., 12., 9.]
            .iter()
            .enumerate()
            .map(|(i, r)| Note {
                level: 0.8,
                ..Note::new(i as f64 * step, midi_hz(low + r), len)
            })
            .collect()
    };
    let chords = |step: f64, low: f64| -> Vec<Note> {
        (0..8)
            .flat_map(|i| {
                [0., 7., 12., 16., 19.].map(|k| Note {
                    level: 0.8,
                    ..Note::new(
                        i as f64 * step + 0.006 * k / 5.0,
                        midi_hz(low + k + [0., 5., 7., 0.][i % 4]),
                        step,
                    )
                })
            })
            .collect()
    };
    let mut all: Vec<(String, Vec<f32>)> = vec![(
        "hidden picking".into(),
        synth::play(&picked(0.5, 1.2, 52.0), pickup, 6.2, RATE),
    )];
    for p in [Phrase::Arpeggio, Phrase::Riff, Phrase::Lead] {
        for low in [40.0, 47.0] {
            let (n, s) = p.notes(low);
            all.push((format!("{p:?} {low}"), synth::play(&n, pickup, s, RATE)));
        }
    }
    all.push((
        "fast picking".into(),
        synth::play(&picked(0.2, 0.25, 52.0), pickup, 2.5, RATE),
    ));
    all.push((
        "chords .5".into(),
        synth::play(&chords(0.5, 40.0), pickup, 4.2, RATE),
    ));
    all.push((
        "chords 1".into(),
        synth::play(&chords(1.0, 40.0), pickup, 8.2, RATE),
    ));
    for (amp, gain) in [
        (AmpModel::UsClean, 3.0),
        (AmpModel::BritPlexi, 6.0),
        (AmpModel::UsHighGain, 7.0),
    ] {
        println!("{} {gain}", amp.id());
        for (name, x) in &all {
            println!(
                "  {name:15}{}",
                run(amp, gain, x)
                    .iter()
                    .map(|c| format!("{c:6.1}"))
                    .collect::<String>()
            );
        }
    }
}
