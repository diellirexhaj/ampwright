//! Hides tones, looks for them and compares both with a phrase that the search has not heard.
use ampwright_engine::{
    chain::Chain,
    model::*,
    synth::{self, Note, Phrase, midi_hz},
};
use ampwright_tonematch::{measure::*, *};
use std::{sync::atomic::AtomicBool, time::Instant};
fn play(s: &ChainSettings, x: &[f32], ir: Option<&[f32]>) -> Vec<f32> {
    let mut c = Chain::new(s, RATE, ir);
    let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
    c.process(x, &mut l, &mut r);
    l
}
/// RMS difference of the spectra in dB between 95 Hz and 6 kHz, and of the evenness of the treble.
fn compare(a: &[f32], b: &[f32]) -> (f64, f64) {
    let (a, b) = (Measures::of(a).unwrap(), Measures::of(b).unwrap());
    let d: Vec<f64> = (0..BANDS)
        .filter(|i| (95.0..6000.0).contains(&band_hz(*i)))
        .map(|i| a.spectrum[i] - b.spectrum[i])
        .collect();
    let m = d.iter().sum::<f64>() / d.len() as f64;
    (
        (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / d.len() as f64).sqrt(),
        (9..12)
            .map(|i| (a.character[i] - b.character[i]).abs())
            .sum::<f64>()
            / 3.0,
    )
}
/// Mastering: a little tone shaping, a limiter and hiss.
fn master(x: &[f32]) -> Vec<f32> {
    use ampwright_engine::dsp::filters::{Biquad, Coeffs};
    let mut f = [
        Biquad::new(Coeffs::peak(300.0, -2.5, 0.7, RATE)),
        Biquad::new(Coeffs::high_shelf(5000.0, 2.0, RATE)),
        Biquad::new(Coeffs::highpass(90.0, 0.7, RATE)),
    ];
    let rms = (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
    let mut hiss = synth::Noise::new(3);
    x.iter()
        .map(|x| {
            let y = f
                .iter_mut()
                .fold((*x / rms * 0.25) as f64, |y, f| f.tick(y));
            (y.tanh() + 0.0004 * hiss.sample()) as f32
        })
        .collect()
}
fn main() {
    let pickup = Pickup::default();
    // Something the search does not know: other notes, other order.
    let notes: Vec<Vec<Note>> = vec![
        [0., 3., 5., 7., 5., 3., 0., -2.]
            .iter()
            .enumerate()
            .flat_map(|(i, r)| {
                [0., 7., 12.].map(|k| Note {
                    level: 0.9,
                    ..Note::new(i as f64 * 0.7, midi_hz(43. + r + k), 0.6)
                })
            })
            .collect(),
        [0., 4., 7., 12., 7., 4., 9., 5., 12., 9.]
            .iter()
            .enumerate()
            .map(|(i, r)| Note {
                level: 0.8,
                ..Note::new(i as f64 * 0.5, midi_hz(52. + r), 1.2)
            })
            .collect(),
        [0., 3., 5., 6., 5., 3., 0., 10., 12.]
            .iter()
            .enumerate()
            .map(|(i, r)| Note {
                level: 1.3,
                vibrato: 0.2,
                ..Note::new(i as f64 * 0.6, midi_hz(62. + r), 0.55)
            })
            .collect(),
    ];
    let hidden: Vec<Vec<f32>> = notes
        .iter()
        .map(|n| synth::play(n, pickup, 6.2, RATE))
        .collect();
    let check: Vec<f32> = {
        let (n, s) = Phrase::Riff.notes(42.0);
        synth::play(&n, pickup, s, RATE)
    };
    let other = Pickup::new(PickupType::SingleCoilHot, PickupPosition::Middle);
    let studio: Vec<(Vec<f32>,)> = notes
        .iter()
        .map(|n| {
            let mut hand = synth::Noise::new(5);
            let n: Vec<Note> = n
                .iter()
                .map(|x| Note {
                    level: x.level * (1.0 + 0.2 * hand.sample()),
                    at_seconds: x.at_seconds + 0.02 * (1.0 + hand.sample()),
                    ..*x
                })
                .collect();
            (synth::play(&n, other, 6.2, RATE),)
        })
        .collect();
    let check_other: Vec<f32> = {
        let (n, s) = Phrase::Riff.notes(42.0);
        synth::play(&n, other, s, RATE)
    };
    let tones: Vec<(&str, usize, ChainSettings)> = [
        ("clean", 1, AmpModel::UsClean, 3.0, None, CabModel::Us2x12),
        (
            "edge of breakup",
            0,
            AmpModel::BritChime,
            5.0,
            None,
            CabModel::Blue2x12,
        ),
        (
            "classic rock",
            0,
            AmpModel::BritPlexi,
            6.0,
            None,
            CabModel::Green4x12,
        ),
        (
            "hot rock lead",
            2,
            AmpModel::Brit800,
            7.0,
            Some((DriveModel::GreenOverdrive, 3.0)),
            CabModel::V304x12,
        ),
        (
            "metal",
            0,
            AmpModel::UsHighGain,
            7.0,
            Some((DriveModel::GreenOverdrive, 1.0)),
            CabModel::V304x12,
        ),
        (
            "fuzz",
            2,
            AmpModel::BritLoudClean,
            5.0,
            Some((DriveModel::BigFuzz, 7.0)),
            CabModel::Green4x12,
        ),
    ]
    .into_iter()
    .map(|(name, riff, amp, gain, drive, cab)| {
        let mut s = ChainSettings::default();
        s.pickup = PickupMatch {
            on: true,
            source: pickup,
            target: pickup,
            offset_db: 0.0,
        };
        (
            s.amp.model,
            s.amp.gain,
            s.amp.middle,
            s.amp.treble,
            s.cab.model,
        ) = (amp, gain, 3.0, 7.0, cab);
        if let Some((m, d)) = drive {
            s.drive.on = true;
            s.drive.model = m;
            s.drive.drive = d;
        }
        (name, riff, s)
    })
    .collect();
    for (name, n) in ["chords", "picking", "lead"].iter().zip(&hidden) {
        let s = {
            let mut s = ChainSettings::default();
            s.amp.model = AmpModel::BritPlexi;
            s.amp.gain = 6.0;
            play(&s, n, None)
        };
        let heard = notes::listen(&s);
        println!(
            "{name}: {} notes: {}",
            heard.len(),
            heard
                .iter()
                .take(16)
                .map(|n| format!(
                    "{:.0}@{:.1}+{:.1} ",
                    69.0 + 12.0 * (n.hz / 440.0).log2(),
                    n.at_seconds,
                    n.seconds
                ))
                .collect::<String>()
        );
    }
    println!(
        "{:16} {:9} {:>5}  found                                   tone dB  evenness dB  (before: tone, evenness)",
        "hidden tone", "take", "s"
    );
    for (name, riff, truth) in &tones {
        let recording = play(truth, &hidden[*riff], None);
        let wanted = play(truth, &check, None);

        for mode in std::env::var("MODES")
            .unwrap_or("0123".into())
            .bytes()
            .map(|b| (b - b'0') as usize)
        {
            let same = mode % 2 == 1;
            // From mode 2 on: another guitar and hand on the record, plus mastering and noise.
            let real = mode >= 2;
            let recording = if real { &studio[*riff].0 } else { &recording };
            let (recording, wanted) = if real {
                let mut t = *truth;
                t.pickup.source = other;
                t.pickup.target = other;
                (
                    master(&play(&t, recording, None)),
                    master(&play(&t, &check_other, None)),
                )
            } else {
                (recording.clone(), wanted.clone())
            };
            let start = Instant::now();
            let take = if same {
                Take::Same(&hidden[*riff])
            } else {
                Take::Unknown
            };
            let m = find(&recording, take, pickup, &|_| {}, &AtomicBool::new(false)).unwrap();
            let before = compare(&wanted, &play(&ChainSettings::default(), &check, None));
            let after = compare(&wanted, &play(&m.settings, &check, Some(&m.response)));
            let s = &m.settings;
            let rig = format!(
                "{} {:.1}{} {}",
                s.amp.model.id(),
                s.amp.gain,
                if s.drive.on {
                    format!(" + {} {:.1}", s.drive.model.id(), s.drive.drive)
                } else {
                    String::new()
                },
                s.cab.model.id()
            );
            println!(
                "{name:16} {:9} {:5.1}  {rig:40} {:5.1}  {:5.1}       ({:.1}, {:.1})  distance {:.2} correction {:.1}",
                ["-", "same", "real -", "real same"][mode],
                start.elapsed().as_secs_f64(),
                after.0,
                after.1,
                before.0,
                before.1,
                m.distance,
                m.correction_db
            );
        }
    }
}
