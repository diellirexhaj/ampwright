//! The presets that are compiled into the program.

use crate::format::{Origin, Part, Preset};
use crate::read::read;
use crate::write::fingerprint;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

/// Key and text of every built-in file.
pub(crate) fn files() -> &'static [(&'static str, &'static str)] {
    embedded::FILES
}

/// The styles of music by artist, as text.
pub(crate) fn genres_file() -> &'static str {
    embedded::GENRES
}

pub(crate) fn origin_of(key: &str) -> Origin {
    match key.split('/').next() {
        Some("songs") => Origin::Song,
        Some("styles" | "guitars") => Origin::Style,
        Some("community") => Origin::Community,
        _ => Origin::User,
    }
}

/// All built-in presets. They are parsed on first use; a test makes sure that every one can be
/// read, so a broken file cannot get into a release unnoticed.
pub fn builtin() -> &'static [Arc<Preset>] {
    static PRESETS: OnceLock<Vec<Arc<Preset>>> = OnceLock::new();
    PRESETS.get_or_init(|| {
        files()
            .iter()
            .filter_map(|(key, text)| read(text, key, origin_of(key)).ok())
            .map(Arc::new)
            .collect()
    })
}

/// The loudness correction measured for a built-in part, if the part has not been changed
/// since. `presets/levels.toml` is written by `cargo xtask levels`.
pub fn stored_makeup_db(preset_key: &str, part: &Part) -> Option<f32> {
    static LEVELS: OnceLock<HashMap<String, (f32, u64)>> = OnceLock::new();
    let levels = LEVELS.get_or_init(|| {
        let table: toml::Table = embedded::LEVELS.parse().unwrap_or_default();
        table
            .into_iter()
            .filter_map(|(key, value)| {
                let entry = value.as_table()?;
                let db = entry.get("db")?.as_float()? as f32;
                let of = u64::from_str_radix(entry.get("of")?.as_str()?, 16).ok()?;
                Some((key, (db, of)))
            })
            .collect()
    });
    let (db, of) = levels.get(&format!("{preset_key}#{}", part.id))?;
    (*of == fingerprint(part)).then_some(*db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_can_be_read() {
        let problems: Vec<String> = files()
            .iter()
            .filter_map(|(key, text)| {
                let error = read(text, key, origin_of(key)).err()?;
                Some(format!("presets/{key}.toml: {error}"))
            })
            .collect();
        assert!(problems.is_empty(), "\n{}", problems.join("\n"));
        assert!(files().len() > 100);
        assert_eq!(builtin().len(), files().len());
    }

    #[test]
    fn writing_and_reading_changes_nothing() {
        for preset in builtin() {
            let text = crate::write(preset);
            let again = read(&text, &preset.key, preset.origin)
                .unwrap_or_else(|e| panic!("{}: {e}\n{text}", preset.key));
            assert_eq!(**preset, again);
        }
    }
}
