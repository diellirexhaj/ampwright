//! Looks for tones that the engine has played itself. `examples/bench.rs` does the same with
//! many tones and says how good the search is.

use ampwright_engine::chain::Chain;
use ampwright_engine::model::{AmpModel, ChainSettings, DriveModel, Pickup, PickupType};
use ampwright_engine::synth::{Note, midi_hz, play};
use ampwright_tonematch::measure::moments;
use ampwright_tonematch::{MatchError, Start, Verdict, find};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

const RATE: f64 = 48_000.0;
const SECONDS: f64 = 5.0;

/// Power chords on these frets of the low string.
fn riff(frets: &[f64]) -> Vec<Note> {
    let every = (SECONDS - 0.2) / frets.len() as f64;
    let chord = |(i, fret): (usize, &f64)| {
        let at = 0.05 + i as f64 * every;
        let muted = i % 3 == 1;
        [0.0, 7.0, 12.0].map(|up| Note {
            palm_mute: muted,
            ..Note::new(at, midi_hz(40.0 + fret + up), every - 0.03)
        })
    };
    frets.iter().enumerate().flat_map(chord).collect()
}

fn sound(settings: &ChainSettings, pickup: Pickup, notes: &[Note]) -> Vec<f32> {
    let strings = play(notes, pickup, SECONDS, RATE);
    let mut settings = *settings;
    settings.pickup.source = pickup;
    let mut chain = Chain::new(&settings, RATE, None);
    let (mut l, mut r) = (vec![0.0; strings.len()], vec![0.0; strings.len()]);
    chain.process(&strings, &mut l, &mut r);
    l
}

fn heavy() -> ChainSettings {
    let mut s = ChainSettings::default();
    s.amp.model = AmpModel::UsHighGain;
    s.amp.gain = 6.5;
    s.drive.on = true;
    s.drive.model = DriveModel::GreenOverdrive;
    (s.drive.drive, s.drive.level) = (2.0, 7.0);
    s.pickup.target.kind = PickupType::HumbuckerHot;
    s
}

fn from(settings: ChainSettings) -> Start<'static> {
    Start { settings, ir: None }
}

#[test]
fn a_distorted_tone_is_found_and_a_good_one_is_kept() {
    let hidden = heavy();
    let mine = Pickup::default();
    let theirs = hidden.pickup.target;
    let recording = sound(
        &hidden,
        theirs,
        &riff(&[0.0, 3.0, 5.0, 0.0, 7.0, 5.0, 3.0, 0.0]),
    );
    let clean = ChainSettings::default();
    let (shown, went_back) = (AtomicUsize::new(0), AtomicBool::new(false));
    let progress = |t: f32| {
        let now = (t * 1000.0) as usize;
        assert!(now <= 1000);
        // Two threads may report in the wrong order, but not by much.
        if shown.fetch_max(now, Relaxed) > now + 200 {
            went_back.store(true, Relaxed);
        }
    };
    let found = find(
        &recording,
        mine,
        from(clean),
        &progress,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(shown.load(Relaxed), 1000);
    assert!(!went_back.load(Relaxed));
    assert_eq!(found.verdict, Verdict::Close, "{found:?}");
    assert!(found.after < found.before);

    // On a riff that the search does not know it has to be closer as well.
    let other = riff(&[7.0, 5.0, 0.0, 10.0, 8.0, 3.0]);
    let wanted = sound(&hidden, theirs, &other);
    let far = |s: &ChainSettings| moments(&wanted, &sound(s, mine, &other));
    let (before, after) = (far(&clean), far(&found.settings));
    assert!(after < 0.6 * before, "{before} dB, now {after} dB");

    // The result is a tone like all others.
    let s = found.settings;
    assert!(s.cab.on && s.cab.user_ir == 0 && s.eq_on);
    assert_eq!(s, s.sanitized());

    // Whoever has that tone already is not offered another one.
    let mut own = hidden;
    own.pickup.source = mine;
    let stop = AtomicBool::new(false);
    let found = find(&recording, mine, from(own), &|_| {}, &stop).unwrap();
    assert_eq!(found.verdict, Verdict::NotCloser, "{found:?}");
}

#[test]
fn a_clean_guitar_is_recognized_and_nothing_is_offered() {
    let mut hidden = ChainSettings::default();
    hidden.amp.model = AmpModel::SolidStateClean;
    hidden.amp.gain = 4.0;
    let mine = Pickup::default();
    let recording = sound(&hidden, mine, &riff(&[0.0, 5.0, 7.0, 3.0]));
    let stop = AtomicBool::new(false);
    let found = find(&recording, mine, from(heavy()), &|_| {}, &stop).unwrap();
    assert_eq!(found.verdict, Verdict::Clean, "{found:?}");
}

#[test]
fn a_search_can_be_stopped() {
    let recording = sound(&heavy(), Pickup::default(), &riff(&[0.0, 3.0, 5.0, 7.0]));
    let start = from(ChainSettings::default());
    let stop = AtomicBool::new(false);
    let stopped_at = std::sync::Mutex::new(None);
    // Somebody presses the button after the first few amps.
    let progress = |t: f32| {
        if t > 0.05 && !stop.swap(true, Relaxed) {
            *stopped_at.lock().unwrap() = Some(Instant::now());
        }
    };
    let result = find(&recording, Pickup::default(), start, &progress, &stop);
    assert_eq!(result.unwrap_err(), MatchError::Cancelled);
    let waited = stopped_at
        .lock()
        .unwrap()
        .expect("it was pressed")
        .elapsed();
    assert!(waited.as_secs_f64() < 5.0, "{waited:?}");
}

#[test]
fn without_a_guitar_nothing_is_found() {
    let start = from(ChainSettings::default());
    let look = |recording: &[f32]| {
        let stop = AtomicBool::new(false);
        find(recording, Pickup::default(), start, &|_| {}, &stop).unwrap_err()
    };
    for silence in [vec![], vec![0.0; 100], vec![0.0; 240_000]] {
        assert_eq!(look(&silence), MatchError::NothingToHear);
    }
}
