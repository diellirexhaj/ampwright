//! The loudness table must belong to the presets it ships with.

use ampwright_engine::loudness::{makeup_db, measure, phrase_lufs};
use ampwright_presets::{builtin, stored_makeup_db};

#[test]
fn every_part_has_a_current_loudness_value() {
    let missing: Vec<String> = builtin()
        .iter()
        .flat_map(|p| p.parts.iter().map(move |part| (p, part)))
        .filter(|(p, part)| stored_makeup_db(&p.key, part).is_none())
        .map(|(p, part)| format!("{}#{}", p.key, part.id))
        .collect();
    assert!(
        missing.is_empty(),
        "run `cargo xtask levels`; missing or out of date: {missing:?}"
    );
}

/// A sample is enough to notice that the engine changed after the table was written.
#[test]
fn the_values_still_fit_the_engine() {
    let parts = builtin()
        .iter()
        .flat_map(|p| p.parts.iter().map(move |part| (p, part)));
    for (p, part) in parts.step_by(37) {
        let stored = stored_makeup_db(&p.key, part).unwrap_or(f32::NAN);
        let now = makeup_db(&part.chain, part.role.phrase());
        assert!(
            (stored - now).abs() < 0.3,
            "{}#{}: stored {stored:.2} dB, measured {now:.2} dB; run `cargo xtask levels`",
            p.key,
            part.id
        );
        // The short version is used while the player swaps amps.
        let quick = measure(&part.chain, part.role.phrase(), 2.4);
        assert!(
            (quick - now).abs() < 2.5,
            "{}#{}: {quick:.2}, {now:.2}",
            p.key,
            part.id
        );
    }
}

/// Stepping from the ballad to the heavy riff must not make anybody jump, or vanish.
#[test]
fn the_parts_of_a_song_are_equally_loud() {
    for (key, count) in [
        ("songs/queen/bohemian-rhapsody", 4),
        ("songs/metallica/enter-sandman", 3),
        ("songs/eagles/hotel-california", 4),
    ] {
        let preset = builtin().iter().find(|p| p.key == key).unwrap();
        let levels: Vec<(&str, f64)> = preset
            .parts
            .iter()
            .take(count)
            .map(|part| {
                let mut s = part.chain;
                s.pickup.source = s.pickup.target;
                s.makeup_db = stored_makeup_db(key, part).unwrap();
                s.level_db = 0.0;
                let lufs = phrase_lufs(&s, part.role.phrase(), 10.0).unwrap();
                (part.id.as_str(), lufs)
            })
            .collect();
        let quiet = levels.iter().map(|l| l.1).fold(f64::MAX, f64::min);
        let loud = levels.iter().map(|l| l.1).fold(f64::MIN, f64::max);
        assert!(loud - quiet < 1.5, "{key}: {levels:.1?}");
    }
}
