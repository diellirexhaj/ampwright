//! Strict reading. Files may come from strangers, so everything is checked: size, counts,
//! ids, ranges and text. Nothing in a file is ever followed, opened or run.

use crate::format::{Confidence, License, Origin, Part, Preset, Role, SCHEMA, ToneInfo, limits};
use crate::kinds::{Genre, GuitarKind};
use ampwright_engine::model::*;
use std::fmt;
use toml::{Table, Value};

/// Says where in the file something is wrong, and what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetError {
    /// For example `part "solo", amp.gain`.
    pub place: String,
    pub message: String,
}

impl PresetError {
    pub(crate) fn new(place: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            place: place.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for PresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.place.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "{}: {}", self.place, self.message)
        }
    }
}

impl std::error::Error for PresetError {}

type Result<T> = std::result::Result<T, PresetError>;

/// A table whose fields are taken out one by one, so that leftovers can be reported.
struct Section {
    place: String,
    table: Table,
    known: Vec<&'static str>,
}

impl Section {
    fn new(place: impl Into<String>, table: Table) -> Self {
        Self {
            place: place.into(),
            table,
            known: Vec::new(),
        }
    }

    fn at(&self, key: &str) -> String {
        match self.place.as_str() {
            "" => key.to_owned(),
            // Fields of a part read better as `part "solo", amp.gain`.
            p if p.ends_with('"') => format!("{p}, {key}"),
            p => format!("{p}.{key}"),
        }
    }

    fn fail<T>(&self, key: &str, message: impl Into<String>) -> Result<T> {
        Err(PresetError::new(self.at(key), message))
    }

    fn take(&mut self, key: &'static str) -> Option<Value> {
        self.known.push(key);
        self.table.remove(key)
    }

    /// Reports fields that nobody asked for: usually a typing mistake, which would otherwise
    /// silently do nothing.
    fn finish(self) -> Result<()> {
        match self.table.keys().next() {
            None => Ok(()),
            Some(key) => {
                let known = self.known.join(", ");
                let key = printable(key);
                self.fail(&key, format!("unknown field (known here: {known})"))
            }
        }
    }

    fn text(&mut self, key: &'static str, max_chars: usize) -> Result<Option<String>> {
        match self.take(key) {
            None => Ok(None),
            Some(Value::String(s)) => match check_text(&s, max_chars) {
                Ok(s) => Ok(Some(s)),
                Err(message) => self.fail(key, message),
            },
            Some(other) => self.wrong_type(key, "text in quotes", &other),
        }
    }

    fn required_text(&mut self, key: &'static str, max_chars: usize) -> Result<String> {
        match self.text(key, max_chars)? {
            Some(s) => Ok(s),
            None => self.fail(key, "is missing"),
        }
    }

    fn wrong_type<T>(&self, key: &str, wanted: &str, got: &Value) -> Result<T> {
        self.fail(key, format!("should be {wanted}, not {}", got.type_str()))
    }

    fn number(&mut self, key: &'static str, min: f32, max: f32) -> Result<Option<f32>> {
        let value = match self.take(key) {
            None => return Ok(None),
            Some(Value::Float(x)) => x,
            Some(Value::Integer(x)) => x as f64,
            Some(other) => return self.wrong_type(key, "a number", &other),
        };
        // Compared as f64, so that huge values cannot slip through as infinity; NaN fails too.
        if value >= min as f64 && value <= max as f64 {
            Ok(Some(value as f32))
        } else {
            self.fail(key, format!("{value} is outside {min} to {max}"))
        }
    }

    fn set(&mut self, key: &'static str, slot: &mut f32, min: f32, max: f32) -> Result<()> {
        if let Some(value) = self.number(key, min, max)? {
            *slot = value;
        }
        Ok(())
    }

    fn knob(&mut self, key: &'static str, slot: &mut f32) -> Result<()> {
        self.set(key, slot, 0.0, 10.0)
    }

    fn integer(&mut self, key: &'static str, min: i64, max: i64) -> Result<Option<i64>> {
        match self.take(key) {
            None => Ok(None),
            Some(Value::Integer(x)) if (min..=max).contains(&x) => Ok(Some(x)),
            Some(Value::Integer(x)) => self.fail(key, format!("{x} is outside {min} to {max}")),
            Some(other) => self.wrong_type(key, "a whole number", &other),
        }
    }

    /// An id out of a fixed list.
    fn choice<T: Copy>(
        &mut self,
        key: &'static str,
        all: &[T],
        id: impl Fn(T) -> &'static str,
    ) -> Result<T> {
        let text = self.required_text(key, limits::NAME_CHARS)?;
        match all.iter().find(|x| id(**x) == text) {
            Some(x) => Ok(*x),
            None => {
                let ids: Vec<_> = all.iter().map(|x| id(*x)).collect();
                self.fail(
                    key,
                    format!("unknown id {text:?} (known: {})", ids.join(", ")),
                )
            }
        }
    }

    /// Several ids out of a fixed list.
    fn choices<T: Copy + PartialEq>(
        &mut self,
        key: &'static str,
        all: &[T],
        id: impl Fn(T) -> &'static str,
    ) -> Result<Vec<T>> {
        let mut found = Vec::new();
        for value in self.list(key, all.len())? {
            let Value::String(text) = value else {
                return self.wrong_type(key, "a list of texts in quotes", &value);
            };
            match all.iter().find(|x| id(**x) == text) {
                Some(x) if found.contains(x) => {
                    return self.fail(key, format!("{text:?} is there twice"));
                }
                Some(x) => found.push(*x),
                None => {
                    let ids: Vec<_> = all.iter().map(|x| id(*x)).collect();
                    let text = printable(&text);
                    return self.fail(
                        key,
                        format!("unknown id {text:?} (known: {})", ids.join(", ")),
                    );
                }
            }
        }
        Ok(found)
    }

    fn section(&mut self, key: &'static str) -> Result<Option<Section>> {
        match self.take(key) {
            None => Ok(None),
            Some(Value::Table(t)) => Ok(Some(Section::new(self.at(key), t))),
            Some(other) => self.wrong_type(key, "a table", &other),
        }
    }

    fn list(&mut self, key: &'static str, max: usize) -> Result<Vec<Value>> {
        match self.take(key) {
            None => Ok(Vec::new()),
            Some(Value::Array(list)) if list.len() <= max => Ok(list),
            Some(Value::Array(list)) => self.fail(
                key,
                format!("has {} entries, at most {max} are allowed", list.len()),
            ),
            Some(other) => self.wrong_type(key, "a list", &other),
        }
    }
}

/// Unknown keys end up in messages, so they get the same treatment as other text.
fn printable(text: &str) -> String {
    text.chars()
        .filter(|c| !is_unwanted(*c))
        .take(limits::NAME_CHARS)
        .collect()
}

/// Control characters, and the invisible ones that can make text read differently from what
/// it is.
fn is_unwanted(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
}

fn check_text(text: &str, max_chars: usize) -> std::result::Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("is empty".into());
    }
    if text.chars().count() > max_chars {
        return Err(format!("is longer than {max_chars} characters"));
    }
    if text.chars().any(|c| is_unwanted(c) && c != '\n') {
        return Err("contains invisible or control characters".into());
    }
    Ok(text.to_owned())
}

fn is_kebab_case(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Reads one file. `key` names it inside its library.
pub fn read(text: &str, key: &str, origin: Origin) -> Result<Preset> {
    if text.len() > limits::FILE_BYTES {
        let kb = limits::FILE_BYTES / 1024;
        return Err(PresetError::new(
            "",
            format!("the file is larger than {kb} KB"),
        ));
    }
    let table: Table = text.parse().map_err(|e: toml::de::Error| {
        let line = e
            .span()
            .map(|s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        let place = line.map_or(String::new(), |l| format!("line {l}"));
        PresetError::new(place, printable(e.message()))
    })?;
    let mut root = Section::new("", table);
    match root.integer("schema", 0, i64::MAX)? {
        Some(SCHEMA) => {}
        Some(newer) if newer > SCHEMA => {
            return root.fail(
                "schema",
                format!("this file needs a newer version of Ampwright (format {newer})"),
            );
        }
        Some(other) => return root.fail("schema", format!("unknown format {other}")),
        None => return root.fail("schema", format!("is missing (write schema = {SCHEMA})")),
    }

    let song = root.section("song")?;
    let tone = root.section("tone")?;
    let mut preset = Preset {
        key: key.to_owned(),
        origin,
        title: String::new(),
        artist: None,
        year: None,
        tuning: None,
        capo: None,
        reference_hz: None,
        guitars: Vec::new(),
        genres: Vec::new(),
        tone: None,
        parts: Vec::new(),
    };
    if song.is_none() && tone.is_none() {
        return Err(PresetError::new("", "needs a [song] or a [tone] section"));
    }
    if let Some(mut song) = song {
        preset.title = song.required_text("title", limits::NAME_CHARS)?;
        preset.artist = Some(song.required_text("artist", limits::NAME_CHARS)?);
        preset.year = song.integer("year", 1900, 2100)?.map(|y| y as u16);
        read_tuning(&mut song, &mut preset.tuning, &mut preset.capo)?;
        preset.reference_hz = song.number("reference_hz", 400.0, 480.0)?;
        song.finish()?;
    }
    if let Some(mut tone) = tone {
        let name = tone.text("name", limits::NAME_CHARS)?;
        match name {
            Some(name) if preset.title.is_empty() => preset.title = name,
            None if preset.title.is_empty() => return tone.fail("name", "is missing"),
            _ => {}
        }
        let license = match tone.table.contains_key("license") {
            true => tone.choice("license", &License::ALL, License::id)?,
            false => {
                tone.known.push("license");
                License::default()
            }
        };
        preset.tone = Some(ToneInfo {
            author: tone.text("author", limits::NAME_CHARS)?,
            license,
            description: tone.text("description", limits::TEXT_CHARS)?,
        });
        preset.guitars = tone.choices("guitars", GuitarKind::ALL, GuitarKind::id)?;
        preset.genres = tone.choices("genres", Genre::ALL, Genre::id)?;
        let (mut tuning, mut capo) = (None, None);
        read_tuning(&mut tone, &mut tuning, &mut capo)?;
        preset.tuning = preset.tuning.or(tuning);
        preset.capo = preset.capo.or(capo);
        tone.finish()?;
    }

    let parts = root.list("part", limits::PARTS)?;
    if parts.is_empty() {
        return root.fail("part", "at least one [[part]] is needed");
    }
    for (i, value) in parts.into_iter().enumerate() {
        let Value::Table(table) = value else {
            return root.fail("part", "should be written as [[part]]");
        };
        let part = read_part(i, table, preset.tone.is_some())?;
        if preset.part(&part.id).is_some() {
            return Err(PresetError::new(
                format!("part \"{}\", id", part.id),
                "is used twice in this file",
            ));
        }
        preset.parts.push(part);
    }
    root.finish()?;
    Ok(preset)
}

fn read_tuning(
    section: &mut Section,
    tuning: &mut Option<String>,
    capo: &mut Option<u8>,
) -> Result<()> {
    *tuning = section.text("tuning", limits::NAME_CHARS)?;
    *capo = section.integer("capo", 1, 12)?.map(|c| c as u8);
    Ok(())
}

fn read_part(index: usize, table: Table, made_by_player: bool) -> Result<Part> {
    let mut p = Section::new(format!("part {}", index + 1), table);
    let id = p.required_text("id", 60)?;
    if !is_kebab_case(&id) {
        return p.fail("id", "use lower-case letters, digits and single dashes");
    }
    p.place = format!("part \"{id}\"");

    let mut chain = ChainSettings::default();
    chain.amp.on = false;
    chain.cab.on = false;

    let name = p.required_text("name", limits::NAME_CHARS)?;
    let player = p.text("player", limits::NAME_CHARS)?;
    let role = p.choice("role", &Role::ALL, Role::id)?;
    let pickup_id = p.required_text("target_pickup", limits::NAME_CHARS)?;
    let Some(mut pickup) = Pickup::from_id(&pickup_id) else {
        return p.fail(
            "target_pickup",
            format!(
                "unknown id {pickup_id:?} (write <type>-<position>, for example humbucker-bridge)"
            ),
        );
    };
    match p.text("pickup_phase", 10)?.as_deref() {
        None | Some("in") => {}
        Some("out") if pickup.position.is_combined() => pickup = pickup.with_phase_out(true),
        Some("out") => {
            return p.fail(
                "pickup_phase",
                "only two pickups together can be out of phase (neck-middle, middle-bridge, both)",
            );
        }
        Some(_) => return p.fail("pickup_phase", "should be \"in\" or \"out\""),
    }
    chain.pickup = PickupMatch {
        on: true,
        source: pickup,
        target: pickup,
        offset_db: 0.0,
    };

    let confidence = p.choice("confidence", &Confidence::ALL, Confidence::id)?;
    if confidence == Confidence::ByEar && !made_by_player {
        return p.fail(
            "confidence",
            "\"by-ear\" is for tones made by players; add a [tone] section that names the author",
        );
    }
    let gear = p.text("gear", limits::TEXT_CHARS)?;
    let mut sources = Vec::new();
    for value in p.list("sources", limits::SOURCES)? {
        let Value::String(url) = value else {
            return p.fail("sources", "should be a list of web addresses in quotes");
        };
        match check_text(&url, limits::URL_CHARS) {
            Ok(url) if url.starts_with("https://") || url.starts_with("http://") => {
                sources.push(url);
            }
            Ok(url) => return p.fail("sources", format!("{url:?} is not a web address")),
            Err(message) => return p.fail("sources", message),
        }
    }
    if sources.is_empty() && matches!(confidence, Confidence::Documented | Confidence::Reported) {
        return p.fail(
            "sources",
            format!("are needed when confidence is \"{}\"", confidence.id()),
        );
    }
    let tips = p.text("tips", limits::TEXT_CHARS)?;
    let (mut tuning, mut capo) = (None, None);
    read_tuning(&mut p, &mut tuning, &mut capo)?;

    let mut user_ir = None;
    if let Some(section) = p.section("chain")? {
        // Kept short in messages: `part "solo", amp.gain` instead of `..., chain.amp.gain`.
        let section = Section {
            place: p.place.clone(),
            ..section
        };
        read_chain(section, &mut chain, &mut user_ir)?;
    }
    p.finish()?;
    Ok(Part {
        id,
        name,
        player,
        role,
        confidence,
        gear,
        sources,
        tips,
        tuning,
        capo,
        user_ir,
        chain,
    })
}

fn read_chain(
    mut c: Section,
    chain: &mut ChainSettings,
    user_ir: &mut Option<String>,
) -> Result<()> {
    if let Some(mut s) = c.section("sustain")? {
        chain.sustain.on = true;
        chain.sustain.mode = s.choice("mode", SustainMode::ALL, SustainMode::id)?;
        s.knob("amount", &mut chain.sustain.amount)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("gate")? {
        chain.gate.on = true;
        s.set("threshold_db", &mut chain.gate.threshold_db, -100.0, 0.0)?;
        s.set("hold_ms", &mut chain.gate.hold_ms, 5.0, 500.0)?;
        s.set("release_ms", &mut chain.gate.release_ms, 5.0, 500.0)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("pitch")? {
        chain.pitch.on = true;
        s.set("semitones", &mut chain.pitch.semitones, -24.0, 24.0)?;
        s.set("mix", &mut chain.pitch.mix, 0.0, 1.0)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("comp")? {
        chain.comp.on = true;
        s.knob("sustain", &mut chain.comp.sustain)?;
        s.set("level_db", &mut chain.comp.level_db, -24.0, 24.0)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("wah")? {
        chain.wah.on = true;
        chain.wah.mode = s.choice("mode", WahMode::ALL, WahMode::id)?;
        s.set("freq_hz", &mut chain.wah.freq_hz, 200.0, 4000.0)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("drive")? {
        chain.drive.on = true;
        chain.drive.model = s.choice("model", DriveModel::ALL, DriveModel::id)?;
        s.knob("drive", &mut chain.drive.drive)?;
        s.knob("tone", &mut chain.drive.tone)?;
        s.knob("level", &mut chain.drive.level)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("amp")? {
        chain.amp.on = true;
        chain.amp.model = s.choice("model", AmpModel::ALL, AmpModel::id)?;
        s.knob("gain", &mut chain.amp.gain)?;
        s.knob("bass", &mut chain.amp.bass)?;
        s.knob("middle", &mut chain.amp.middle)?;
        s.knob("treble", &mut chain.amp.treble)?;
        s.knob("presence", &mut chain.amp.presence)?;
        s.knob("master", &mut chain.amp.master)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("cab")? {
        chain.cab.on = true;
        chain.cab.model = s.choice("model", CabModel::ALL, CabModel::id)?;
        if s.table.contains_key("mic") {
            chain.cab.mic = s.choice("mic", MicModel::ALL, MicModel::id)?;
        } else {
            s.known.push("mic");
        }
        s.set("distance_cm", &mut chain.cab.distance_cm, 0.0, 100.0)?;
        *user_ir = s.text("user_ir", limits::NAME_CHARS)?;
        if let Some(name) = user_ir
            && !is_plain_wav_name(name)
        {
            return s.fail(
                "user_ir",
                "should be the plain name of a .wav file, without a folder",
            );
        }
        s.finish()?;
    }
    for (i, value) in c.list("eq", EQ_BANDS)?.into_iter().enumerate() {
        let Value::Table(table) = value else {
            return c.fail("eq", "should be a list of { freq_hz, gain_db, q }");
        };
        let mut s = Section::new(format!("{}, eq band {}", c.place, i + 1), table);
        let band = &mut chain.eq[i];
        chain.eq_on = true;
        s.set("freq_hz", &mut band.freq_hz, 20.0, 20_000.0)?;
        s.set("gain_db", &mut band.gain_db, -24.0, 24.0)?;
        s.set("q", &mut band.q, 0.1, 12.0)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("mod")? {
        chain.modulation.on = true;
        chain.modulation.kind = s.choice("kind", ModKind::ALL, ModKind::id)?;
        s.set("rate_hz", &mut chain.modulation.rate_hz, 0.01, 20.0)?;
        s.knob("depth", &mut chain.modulation.depth)?;
        s.set("mix", &mut chain.modulation.mix, 0.0, 1.0)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("delay")? {
        chain.delay.on = true;
        chain.delay.kind = s.choice("kind", DelayKind::ALL, DelayKind::id)?;
        s.set("time_ms", &mut chain.delay.time_ms, 1.0, MAX_DELAY_MS)?;
        s.set("feedback", &mut chain.delay.feedback, 0.0, MAX_FEEDBACK)?;
        s.set("mix", &mut chain.delay.mix, 0.0, 1.0)?;
        s.finish()?;
    }
    if let Some(mut s) = c.section("reverb")? {
        chain.reverb.on = true;
        chain.reverb.kind = s.choice("kind", ReverbKind::ALL, ReverbKind::id)?;
        s.set("decay_s", &mut chain.reverb.decay_s, 0.1, 20.0)?;
        s.set("mix", &mut chain.reverb.mix, 0.0, 1.0)?;
        s.finish()?;
    }
    c.set("level_db", &mut chain.level_db, -24.0, 24.0)?;
    c.finish()
}

/// Only ever used as a file name inside the player's own folder.
fn is_plain_wav_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".wav")
        && lower.len() > 4
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
}
