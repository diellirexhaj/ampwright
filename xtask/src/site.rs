//! The data of the website: every tone as the numbers that the engine in the browser reads.

use crate::Result;
use ampwright_engine::loudness;
use ampwright_engine::model::*;
use ampwright_engine::pickup::strum_volts;
use ampwright_engine::synth::Phrase;
use ampwright_engine::tuning::{Difference, Tuning};
use ampwright_presets::{Genre, GuitarKind, Origin, Part, Preset, builtin, stored_makeup_db};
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

/// Every amp on the cabinet it stands on in the pictures, with settings that suit it, and the
/// makeup for each whole number on the gain knob: turning it changes the sound, not the volume.
fn rack() -> Vec<Value> {
    use AmpModel::*;
    use CabModel::*;
    [
        (BritPlexi, Green4x12, 6.5, 1),
        (Brit800, V304x12, 6.5, 1),
        (UsClean, Us2x12, 3.5, 0),
        (UsHighGain, V304x12, 6.5, 1),
        (UsLead, Green4x12, 6.0, 2),
        (UsTweed, Tweed4x10, 6.0, 1),
        (BritChime, Blue2x12, 5.0, 0),
        (BritLoudClean, Green4x12, 4.5, 0),
        (SolidStateClean, Solid2x12, 3.5, 0),
    ]
    .map(|(amp, cab, gain, play)| {
        let mut s = ChainSettings::default();
        s.amp.on = true;
        s.amp.model = amp;
        s.amp.gain = gain;
        s.cab.on = true;
        s.cab.model = cab;
        s.reverb.on = true;
        s.reverb.kind = ReverbKind::Room;
        s.reverb.mix = 0.12;
        let makeup: Vec<f64> = (0..=10)
            .map(|gain| {
                let mut s = s;
                s.amp.gain = gain as f32;
                rounded(loudness::makeup_db(&s, Phrase::Riff) as f64)
            })
            .collect();
        json!({
            "id": amp.id(),
            "name": amp.label(),
            "cab": cab.label(),
            "phrase": play,
            "chain": differences(&s),
            "makeup": makeup,
        })
    })
    .to_vec()
}

/// What a visitor can say about their own guitar.
fn coils() -> Vec<Value> {
    use PickupPosition::*;
    use PickupType::*;
    [
        (Humbucker, Bridge),
        (Humbucker, Neck),
        (HumbuckerHot, Bridge),
        (HumbuckerActive, Bridge),
        (SingleCoil, Bridge),
        (SingleCoil, Middle),
        (SingleCoil, Neck),
        (P90, Bridge),
        (P90, Neck),
    ]
    .map(|(kind, position)| {
        let pickup = Pickup::new(kind, position);
        let mut s = ChainSettings::default();
        s.pickup.source = pickup;
        let numbers = numbers::write(&s);
        json!({
            "id": pickup.id(),
            "label": pickup.label(),
            "volts": rounded(strum_volts(pickup)),
            "source": &numbers[1..4],
        })
    })
    .to_vec()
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
            "styles": preset.styles().iter().map(|g| g.id()).collect::<Vec<_>>(),
            "guitars": preset.guitars.iter().map(|g| g.id()).collect::<Vec<_>>(),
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
        "styles": labels!(Genre),
        "kinds": labels!(GuitarKind),
        "rack": rack(),
        "coils": coils(),
        "songs": songs,
        "parts": parts,
    });
    fs::write(folder.join("engine.json"), engine.to_string())?;
    fs::write(folder.join("tones.json"), Value::Array(presets).to_string())?;
    println!("{songs} songs, {parts} parts");
    Ok(true)
}
