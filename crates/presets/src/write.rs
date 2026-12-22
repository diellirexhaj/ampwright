//! Writing files in the same layout that people write by hand.

use crate::format::{Confidence, License, Part, Preset, SCHEMA};
use crate::kinds::{Genre, GuitarKind};
use ampwright_engine::model::*;
use std::fmt::Write;

/// Text in quotes, escaped by the TOML library itself.
fn quoted(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

fn field(out: &mut String, key: &str, text: Option<&str>) {
    if let Some(text) = text {
        let _ = writeln!(out, "{key} = {}", quoted(text));
    }
}

/// `key = ["one", "two"]`, or nothing for an empty list.
fn list(out: &mut String, key: &str, ids: impl Iterator<Item = &'static str>) {
    let ids: Vec<String> = ids.map(quoted).collect();
    if !ids.is_empty() {
        let _ = writeln!(out, "{key} = [{}]", ids.join(", "));
    }
}

/// The complete file. Reading it again gives the same preset.
pub fn write(preset: &Preset) -> String {
    let mut out = format!("schema = {SCHEMA}\n");
    let tuning = |out: &mut String, tuning: Option<&str>, capo: Option<u8>| {
        field(out, "tuning", tuning);
        if let Some(capo) = capo {
            let _ = writeln!(out, "capo = {capo}");
        }
    };
    if let Some(artist) = &preset.artist {
        out.push_str("\n[song]\n");
        field(&mut out, "title", Some(&preset.title));
        field(&mut out, "artist", Some(artist));
        if let Some(year) = preset.year {
            let _ = writeln!(out, "year = {year}");
        }
        tuning(&mut out, preset.tuning.as_deref(), preset.capo);
        if let Some(hz) = preset.reference_hz {
            let _ = writeln!(out, "reference_hz = {hz:?}");
        }
    }
    if let Some(tone) = &preset.tone {
        out.push_str("\n[tone]\n");
        if preset.artist.is_none() {
            field(&mut out, "name", Some(&preset.title));
            tuning(&mut out, preset.tuning.as_deref(), preset.capo);
        }
        field(&mut out, "author", tone.author.as_deref());
        field(&mut out, "license", Some(License::id(tone.license)));
        field(&mut out, "description", tone.description.as_deref());
        list(
            &mut out,
            "guitars",
            preset.guitars.iter().map(|g| GuitarKind::id(*g)),
        );
        list(
            &mut out,
            "genres",
            preset.genres.iter().map(|g| Genre::id(*g)),
        );
    }
    for part in &preset.parts {
        write_part(&mut out, part);
    }
    out
}

fn write_part(out: &mut String, part: &Part) {
    let pickup = part.pickup();
    out.push_str("\n[[part]]\n");
    field(out, "id", Some(&part.id));
    field(out, "name", Some(&part.name));
    field(out, "player", part.player.as_deref());
    field(out, "role", Some(part.role.id()));
    field(out, "target_pickup", Some(&pickup.id()));
    if pickup.out_of_phase {
        field(out, "pickup_phase", Some("out"));
    }
    field(out, "tuning", part.tuning.as_deref());
    if let Some(capo) = part.capo {
        let _ = writeln!(out, "capo = {capo}");
    }
    field(out, "confidence", Some(Confidence::id(part.confidence)));
    field(out, "gear", part.gear.as_deref());
    if !part.sources.is_empty() {
        out.push_str("sources = [\n");
        for url in &part.sources {
            let _ = writeln!(out, "    {},", quoted(url));
        }
        out.push_str("]\n");
    }
    field(out, "tips", part.tips.as_deref());
    out.push_str("\n[part.chain]\n");
    write_chain(out, &part.chain, part.user_ir.as_deref());
    let _ = writeln!(out, "level_db = {:?}", part.chain.level_db);
}

/// `{:?}` prints the shortest text that reads back as the same number.
fn write_chain(out: &mut String, c: &ChainSettings, user_ir: Option<&str>) {
    if c.sustain.on {
        let (mode, amount) = (c.sustain.mode.id(), c.sustain.amount);
        let _ = writeln!(
            out,
            "sustain = {{ mode = \"{mode}\", amount = {amount:?} }}"
        );
    }
    if c.gate.on {
        let _ = write!(out, "gate = {{ threshold_db = {:?}", c.gate.threshold_db);
        // Left out when they are the usual ones, as in files written by hand.
        let usual = ChainSettings::default().gate;
        let times = (c.gate.hold_ms, c.gate.release_ms);
        if times != (usual.hold_ms, usual.release_ms) {
            let (hold, release) = times;
            let _ = write!(out, ", hold_ms = {hold:?}, release_ms = {release:?}");
        }
        out.push_str(" }\n");
    }
    if c.pitch.on {
        let p = c.pitch;
        let _ = writeln!(
            out,
            "pitch = {{ semitones = {:?}, mix = {:?} }}",
            p.semitones, p.mix
        );
    }
    if c.comp.on {
        let k = c.comp;
        let _ = writeln!(
            out,
            "comp = {{ sustain = {:?}, level_db = {:?} }}",
            k.sustain, k.level_db
        );
    }
    if c.wah.on {
        let w = c.wah;
        let _ = writeln!(
            out,
            "wah = {{ mode = \"{}\", freq_hz = {:?} }}",
            w.mode.id(),
            w.freq_hz
        );
    }
    if c.drive.on {
        let d = c.drive;
        let _ = writeln!(
            out,
            "drive = {{ model = \"{}\", drive = {:?}, tone = {:?}, level = {:?} }}",
            d.model.id(),
            d.drive,
            d.tone,
            d.level
        );
    }
    if c.amp.on {
        let a = c.amp;
        let _ = writeln!(
            out,
            "amp = {{ model = \"{}\", gain = {:?}, bass = {:?}, middle = {:?}, treble = {:?}, presence = {:?}, master = {:?} }}",
            a.model.id(),
            a.gain,
            a.bass,
            a.middle,
            a.treble,
            a.presence,
            a.master
        );
    }
    if c.cab.on {
        let k = c.cab;
        let ir = user_ir.map_or(String::new(), |name| {
            format!(", user_ir = {}", quoted(name))
        });
        let _ = writeln!(
            out,
            "cab = {{ model = \"{}\", mic = \"{}\", distance_cm = {:?}{ir} }}",
            k.model.id(),
            k.mic.id(),
            k.distance_cm
        );
    }
    if c.eq_on {
        out.push_str("eq = [\n");
        // Flat bands at the end say nothing, but one has to stay to keep the block on.
        let used = c.eq.iter().rposition(|b| *b != EqBand::FLAT).unwrap_or(0) + 1;
        for b in &c.eq[..used] {
            let _ = writeln!(
                out,
                "    {{ freq_hz = {:?}, gain_db = {:?}, q = {:?} }},",
                b.freq_hz, b.gain_db, b.q
            );
        }
        out.push_str("]\n");
    }
    if c.modulation.on {
        let m = c.modulation;
        let _ = writeln!(
            out,
            "mod = {{ kind = \"{}\", rate_hz = {:?}, depth = {:?}, mix = {:?} }}",
            m.kind.id(),
            m.rate_hz,
            m.depth,
            m.mix
        );
    }
    if c.delay.on {
        let d = c.delay;
        let _ = writeln!(
            out,
            "delay = {{ kind = \"{}\", time_ms = {:?}, feedback = {:?}, mix = {:?} }}",
            d.kind.id(),
            d.time_ms,
            d.feedback,
            d.mix
        );
    }
    if c.reverb.on {
        let r = c.reverb;
        let _ = writeln!(
            out,
            "reverb = {{ kind = \"{}\", decay_s = {:?}, mix = {:?} }}",
            r.kind.id(),
            r.decay_s,
            r.mix
        );
    }
}

/// Changes whenever anything changes that the measured loudness of a part depends on. The
/// author's own level is not part of it.
pub fn fingerprint(part: &Part) -> u64 {
    let chain = &part.chain;
    let mut text = format!("{:?} {}", part.role.phrase(), chain.pickup.target.id());
    text.push(if chain.pickup.target.out_of_phase {
        '-'
    } else {
        '+'
    });
    write_chain(&mut text, chain, None);
    // FNV-1a. It only has to notice edits, not withstand attacks.
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3)
    })
}
