//! The data of the website: every tone as the numbers that the engine in the browser reads.

use crate::Result;
use ampwright_engine::loudness;
use ampwright_engine::model::*;
use ampwright_engine::pickup::strum_volts;
use ampwright_engine::synth::Phrase;
use ampwright_engine::tuning::{Difference, Tuning};
use ampwright_presets::{Genre, GuitarKind, Origin, Part, Preset, Role, builtin, stored_makeup_db};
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

fn role(role: Role) -> &'static str {
    match role {
        Role::Rhythm => "Rhythm guitar",
        Role::Lead => "Lead guitar",
        Role::Clean => "Clean guitar",
        Role::Acoustic => "Acoustic guitar",
        Role::Riff => "Riff",
        Role::Texture => "Texture",
    }
}

/// One device of a tone as people read it: `[what it is, which one, [[knob, value], ...]]`.
fn devices(s: &ChainSettings) -> Vec<Value> {
    let knob = |x: f32| format!("{}", (x * 10.0).round() / 10.0);
    let percent = |x: f32| format!("{:.0}%", x * 100.0);
    let mut all = Vec::new();
    if s.sustain.on {
        all.push(json!([
            "Sustainer",
            s.sustain.mode.label(),
            [("Amount", knob(s.sustain.amount))]
        ]));
    }
    if s.gate.on {
        let threshold = format!("{:.0} dB", s.gate.threshold_db);
        all.push(json!(["Noise gate", null, [("Threshold", threshold)]]));
    }
    if s.pitch.on {
        let steps = format!("{:+} semitones", s.pitch.semitones);
        all.push(json!([
            "Pitch",
            null,
            [("Shift", steps), ("Mix", percent(s.pitch.mix))]
        ]));
    }
    if s.comp.on {
        all.push(json!([
            "Compressor",
            null,
            [("Sustain", knob(s.comp.sustain))]
        ]));
    }
    if s.wah.on {
        let centre = format!("{:.0} Hz", s.wah.freq_hz);
        all.push(json!(["Wah", s.wah.mode.label(), [("Centre", centre)]]));
    }
    if s.drive.on {
        let d = s.drive;
        let knobs = [
            ("Drive", knob(d.drive)),
            ("Tone", knob(d.tone)),
            ("Level", knob(d.level)),
        ];
        all.push(json!(["Drive pedal", d.model.label(), knobs]));
    }
    if s.cab.on && s.cab.model != CabModel::None {
        let distance = format!("{:.0} cm", s.cab.distance_cm);
        let knobs = [
            ("Microphone", s.cab.mic.label().to_owned()),
            ("Distance", distance),
        ];
        all.push(json!(["Cabinet", s.cab.model.label(), knobs]));
    }
    if s.eq_on {
        let bands: Vec<(String, String)> =
            s.eq.iter()
                .filter(|b| b.gain_db != 0.0)
                .map(|b| {
                    (
                        format!("{:.0} Hz", b.freq_hz),
                        format!("{:+} dB", b.gain_db),
                    )
                })
                .collect();
        if !bands.is_empty() {
            all.push(json!(["Equaliser", null, bands]));
        }
    }
    if s.modulation.on {
        let m = s.modulation;
        let rate = format!("{} Hz", (m.rate_hz * 100.0).round() / 100.0);
        let knobs = [
            ("Rate", rate),
            ("Depth", knob(m.depth)),
            ("Mix", percent(m.mix)),
        ];
        all.push(json!([m.kind.label(), null, knobs]));
    }
    if s.delay.on {
        let d = s.delay;
        let knobs = [
            ("Time", format!("{:.0} ms", d.time_ms)),
            ("Feedback", percent(d.feedback)),
            ("Mix", percent(d.mix)),
        ];
        all.push(json!([format!("{} delay", d.kind.label()), null, knobs]));
    }
    if s.reverb.on {
        let decay = format!("{} s", (s.reverb.decay_s * 10.0).round() / 10.0);
        let knobs = [("Decay", decay), ("Mix", percent(s.reverb.mix))];
        all.push(json!([
            format!("{} reverb", s.reverb.kind.label()),
            null,
            knobs
        ]));
    }
    all
}

/// A song in words, for its own page.
fn song(preset: &Preset) -> Value {
    let parts: Vec<Value> = preset
        .parts
        .iter()
        .map(|p| {
            let (tuning, capo) = preset.tuning_of(p);
            let a = p.chain.amp;
            let knobs = [a.gain, a.bass, a.middle, a.treble, a.presence, a.master]
                .map(|x| rounded(x as f64));
            json!({
                "id": p.id,
                "name": p.name,
                "player": p.player,
                "role": role(p.role),
                "confidence": p.confidence.id(),
                "gear": p.gear,
                "tips": p.tips,
                "sources": p.sources,
                "tuning": tuning,
                "capo": capo,
                "pickup": p.pickup().label(),
                "amp": a.model.id(),
                "amp_name": a.model.label(),
                "knobs": knobs,
                "devices": devices(&p.chain),
            })
        })
        .collect();
    json!({
        "key": preset.key,
        "title": preset.title,
        "artist": preset.artist,
        "year": preset.year,
        "tuning": preset.tuning,
        "capo": preset.capo,
        "styles": preset.styles().iter().map(|g| g.id()).collect::<Vec<_>>(),
        "parts": parts,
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

/// Writes the numbers that the page loads, and the words that `site/pages.js` makes a page for
/// every song from.
pub fn write(site: &Path) -> Result<bool> {
    let folder = site.join("public/data");
    fs::create_dir_all(&folder)?;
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
    let words: Vec<Value> = builtin()
        .iter()
        .filter(|p| p.origin == Origin::Song)
        .map(|p| song(p))
        .collect();
    fs::write(site.join("songs.json"), Value::Array(words).to_string())?;
    println!("{songs} songs, {parts} parts");
    Ok(true)
}
