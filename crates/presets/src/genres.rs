//! The styles of music of the artists in the library, from `presets/genres.toml`.

use crate::builtin::genres_file;
use crate::format::Preset;
use crate::kinds::Genre;
use crate::library::slug;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Styles by the folder of an artist.
pub type Genres = BTreeMap<String, Vec<Genre>>;

/// Reads the file, or lists everything that is wrong with it.
pub fn read_genres(text: &str) -> Result<Genres, Vec<String>> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| vec![e.message().to_owned()])?;
    let mut genres = Genres::new();
    let mut problems = Vec::new();
    for (artist, value) in table {
        let ids = value.as_array().map(Vec::as_slice).unwrap_or_default();
        let mut found = Vec::new();
        for id in ids {
            match id.as_str().and_then(Genre::from_id) {
                Some(genre) if found.contains(&genre) => {
                    problems.push(format!("{artist}: {id} is there twice"));
                }
                Some(genre) => found.push(genre),
                None => {
                    let known: Vec<_> = Genre::ALL.iter().map(|g| g.id()).collect();
                    let known = known.join(", ");
                    problems.push(format!("{artist}: unknown style {id} (known: {known})"));
                }
            }
        }
        if ids.is_empty() {
            problems.push(format!("{artist}: should be a list of styles"));
        }
        genres.insert(artist, found);
    }
    if problems.is_empty() {
        Ok(genres)
    } else {
        Err(problems)
    }
}

impl Preset {
    /// The styles of a tone as its file says, and those of a song by its artist.
    pub fn styles(&self) -> &[Genre] {
        static GENRES: OnceLock<Genres> = OnceLock::new();
        let genres = GENRES.get_or_init(|| read_genres(genres_file()).unwrap_or_default());
        if !self.genres.is_empty() {
            return &self.genres;
        }
        let Some(artist) = &self.artist else {
            return &[];
        };
        // The folder of a built-in song is the short form of the name ("jimi-hendrix"), so it
        // is tried before the name itself.
        let folder = self
            .key
            .strip_prefix("songs/")
            .and_then(|key| key.split('/').next());
        folder
            .and_then(|folder| genres.get(folder))
            .or_else(|| genres.get(&slug(artist)))
            .map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Origin, builtin};

    #[test]
    fn every_song_has_a_style() {
        let genres = read_genres(genres_file()).unwrap_or_else(|p| panic!("{}", p.join("\n")));
        for song in builtin().iter().filter(|p| p.origin == Origin::Song) {
            let folder = song.key.split('/').nth(1).unwrap();
            assert!(
                genres.contains_key(folder),
                "presets/genres.toml has no entry for {folder}"
            );
            assert!(!song.styles().is_empty());
        }
    }

    #[test]
    fn mistakes_are_named() {
        let problems =
            read_genres("a = [\"blues\", \"blues\"]\nb = [\"polka\"]\nc = []").unwrap_err();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[1].contains("polka"));
        assert!(read_genres("a = \"blues\"").is_err());
        assert!(read_genres("a = [").is_err());
    }
}
