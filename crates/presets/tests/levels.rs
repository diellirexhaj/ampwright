//! The loudness table must belong to the presets it ships with.

use ampwright_engine::loudness::{makeup_db, measure};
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
        let now = makeup_db(&part.chain);
        assert!(
            (stored - now).abs() < 0.3,
            "{}#{}: stored {stored:.2} dB, measured {now:.2} dB; run `cargo xtask levels`",
            p.key,
            part.id
        );
        // The short version is used while the player swaps amps.
        let quick = measure(&part.chain, 1.5);
        assert!(
            (quick - now).abs() < 2.5,
            "{}#{}: {quick:.2}, {now:.2}",
            p.key,
            part.id
        );
    }
}
