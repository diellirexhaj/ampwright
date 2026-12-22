//! The data of the website: every tone as the numbers that the engine in the browser reads.

use crate::Result;
use ampwright_engine::loudness;
use ampwright_engine::model::*;
use ampwright_engine::synth::Phrase;
use ampwright_engine::tuning::{Difference, Tuning};
use ampwright_presets::{Origin, Part, Preset, builtin, stored_makeup_db};
use ampwright_web::numbers;
use ampwright_web::strings::gain_for;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn rounded(x: f64) -> f64 {
    (x * 1e4).round() / 1e4
}

/// Only what differs from the default, as `[position, number, position, number, ...]`.
fn differences(settings: &ChainSettings) -> Vec<f64> {
    let usual = numbers::write(&ChainSettings::default());
    numbers::write(settings)
        .iter()
        .zip(usual)
        .enumerate()
        .filter(|(_, (a, b))| *a != b)
        .flat_map(|(i, (a, _))| [i as f64, rounded(*a as f64)])
        .collect()
}

fn phrase(p: Phrase) -> u32 {
    match p {
        Phrase::Arpeggio => 0,
        Phrase::Riff => 1,
        Phrase::Lead => 2,
    }
}

fn part(preset: &Preset, part: &Part) -> Value {
    let mut chain = part.chain;
    chain.makeup_db = stored_makeup_db(&preset.key, part)
        .unwrap_or_else(|| loudness::makeup_db(&chain, part.role.phrase()));
    let tuning = preset.sounding_tuning(part);
    // The app can move all strings together. Anything else has to be tuned by hand.
    let moved = tuning
        .as_ref()
        .and_then(|t| match Tuning::standard().difference(t) {
            Difference::Even(by) => Some(by),
            _ => None,
        });
    json!({
        "id": part.id,
        "name": part.name,
        "player": part.player,
        "role": part.role.id(),
        "phrase": phrase(part.role.phrase()),
        "confidence": part.confidence.id(),
        "gear": part.gear,
        "tips": part.tips,
        "tuning": preset.tuning_of(part).0,
        "strings": tuning.as_ref().map(|t| &t.strings),
        "moved": moved,
        "pickup": part.pickup().label(),
        "coil": part.pickup().id(),
        "chain": differences(&chain),
    })
}

/// One note is followed through this tone on the page. The loudness is the same everywhere, so
/// that only the sound changes.
fn journey() -> Vec<Value> {
    let mut whole = ChainSettings::default();
    whole.gate.on = false;
    whole.drive = Drive {
        on: true,
        model: DriveModel::GreenOverdrive,
        drive: 3.5,
        tone: 5.0,
        level: 6.0,
    };
    whole.amp = Amp {
        on: true,
        model: AmpModel::BritPlexi,
        gain: 6.5,
        bass: 4.5,
        middle: 6.5,
        treble: 5.5,
        presence: 4.5,
        master: 6.5,
    };
    whole.cab = Cab {
        on: true,
        model: CabModel::Green4x12,
        mic: MicModel::DynamicEdge,
        distance_cm: 5.0,
        user_ir: 0,
    };
    whole.delay = Delay {
        on: true,
        kind: DelayKind::Tape,
        time_ms: 416.0,
        feedback: 0.3,
        mix: 0.18,
    };
    whole.reverb = Reverb {
        on: true,
        kind: ReverbKind::Hall,
        decay_s: 3.2,
        mix: 0.26,
    };
    ["string", "pedal", "valves", "speaker", "hall"]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mut s = whole;
            s.drive.on = i >= 1;
            s.amp.on = i >= 2;
            s.cab.on = i >= 3;
            s.delay.on = i >= 4;
            s.reverb.on = i >= 4;
            s.makeup_db = loudness::makeup_db(&s, Phrase::Riff);
            // The bare amp is nothing but buzz, which sounds louder than it measures.
            s.level_db = if i == 2 { -4.0 } else { 0.0 };
            json!({ "id": name, "chain": differences(&s) })
        })
        .collect()
}

pub fn write(folder: &Path) -> Result<bool> {
    fs::create_dir_all(folder)?;
    let labels = |all: Vec<(&str, &str)>| {
        all.into_iter()
            .map(|(id, label)| json!([id, label]))
            .collect::<Vec<_>>()
    };
    macro_rules! labels {
        ($name:ident) => {
            labels($name::ALL.iter().map(|v| (v.id(), v.label())).collect())
        };
    }
    let mut gains = BTreeMap::new();
    let mut presets = Vec::new();
    let mut parts = 0;
    for preset in builtin() {
        for p in &preset.parts {
            gains
                .entry(p.pickup().id())
                .or_insert_with(|| rounded(gain_for(p.pickup())));
        }
        parts += preset.parts.len();
        presets.push(json!({
            "key": preset.key,
            "song": preset.origin == Origin::Song,
            "title": preset.title,
            "artist": preset.artist,
            "year": preset.year,
            "about": preset.tone.as_ref().and_then(|t| t.description.clone()),
            "parts": preset.parts.iter().map(|p| part(preset, p)).collect::<Vec<_>>(),
        }));
    }
    let songs = presets.iter().filter(|p| p["song"] == true).count();
    let usual = Pickup::default();
    gains
        .entry(usual.id())
        .or_insert_with(|| rounded(gain_for(usual)));
    let engine = json!({
        "names": numbers::names(),
        "usual": numbers::write(&ChainSettings::default()).map(|x| rounded(x as f64)).to_vec(),
        "gains": gains,
        "amps": labels!(AmpModel),
        "cabs": labels!(CabModel),
        "drives": labels!(DriveModel),
        "mics": labels!(MicModel),
        "journey": journey(),
        "songs": songs,
        "parts": parts,
    });
    fs::write(folder.join("engine.json"), engine.to_string())?;
    fs::write(folder.join("tones.json"), Value::Array(presets).to_string())?;
    println!("{songs} songs, {parts} parts");
    Ok(true)
}
