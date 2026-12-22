//! Finding presets by title, artist, part, player or year, and by what they are for.

use crate::format::Preset;
use crate::kinds::{Fit, Genre, GuitarKind, Sound};
use std::sync::Arc;

/// Lower case without accents: "Blue Öyster Cult" becomes "blue oyster cult".
pub(crate) fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => out.push('a'),
            'æ' => out.push_str("ae"),
            'ç' | 'ć' | 'č' => out.push('c'),
            'è'..='ë' | 'ē' | 'ę' | 'ě' => out.push('e'),
            'ì'..='ï' | 'ī' | 'ı' => out.push('i'),
            'ñ' | 'ń' | 'ň' => out.push('n'),
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => out.push('o'),
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'ś' | 'š' | 'ş' => out.push('s'),
            'ź' | 'ż' | 'ž' => out.push('z'),
            'ł' => out.push('l'),
            'ß' => out.push_str("ss"),
            // Combining accents, in case a file stores letters and accents separately.
            '\u{300}'..='\u{36f}' => {}
            // "Don't" and "dont" are the same search.
            '\'' | '’' | '‘' | 'ʼ' => {}
            _ => out.push(c),
        }
    }
    out
}

pub(crate) fn words(text: &str) -> Vec<String> {
    fold(text)
        .replace('&', " and ")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// How well one query word fits a field: 3 whole word, 2 start of a word, 1 anywhere.
fn fit(query: &str, field: &[String], joined: &str) -> u32 {
    if field.iter().any(|w| w == query) {
        3
    } else if field.iter().any(|w| w.starts_with(query)) {
        2
    } else if query.len() >= 3 && joined.contains(query) {
        // "acdc" finds AC/DC, "rockandroll" finds Rock and Roll.
        1
    } else {
        0
    }
}

/// Folded words of a text, separate and joined.
struct Field {
    words: Vec<String>,
    joined: String,
}

impl Field {
    fn new(text: &str) -> Self {
        let words = words(text);
        Self {
            joined: words.concat(),
            words,
        }
    }

    fn fit(&self, word: &str) -> u32 {
        fit(word, &self.words, &self.joined)
    }
}

/// What a list is narrowed down to. Everything that is chosen has to fit, and what is said
/// about the sound and the guitar has to fit the same part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub artist: Option<String>,
    pub genre: Option<Genre>,
    pub guitar: Option<Fit>,
    pub sound: Option<Sound>,
}

/// One entry of a list.
#[derive(Clone, Debug)]
pub struct Hit {
    pub preset: Arc<Preset>,
    /// Indexes of the parts that fit the filter. Never empty.
    pub parts: Vec<usize>,
}

struct Entry {
    preset: Arc<Preset>,
    title: Field,
    artist: Field,
    rest: Field,
    /// Of every part.
    sounds: Vec<Vec<Sound>>,
}

impl Entry {
    fn new(preset: &Arc<Preset>) -> Self {
        let sounds: Vec<Vec<Sound>> = preset.parts.iter().map(|p| p.sounds()).collect();
        let author = preset.tone.as_ref().and_then(|t| t.author.as_deref());
        let year = preset.year.map(|y| y.to_string()).unwrap_or_default();
        let mut rest = vec![year.as_str(), author.unwrap_or_default()];
        for part in &preset.parts {
            rest.push(&part.name);
            rest.extend(part.player.as_deref());
        }
        for genre in preset.styles() {
            rest.extend([Genre::label(*genre), genre.also()]);
        }
        for guitar in &preset.guitars {
            rest.extend([GuitarKind::label(*guitar), guitar.also()]);
        }
        // For a song with many parts this would say everything about every one of them.
        if let [only] = sounds.as_slice() {
            rest.extend(only.iter().flat_map(|s| [Sound::label(*s), s.also()]));
        }
        Self {
            title: Field::new(&preset.title),
            artist: Field::new(preset.artist.as_deref().unwrap_or_default()),
            rest: Field::new(&rest.join(" ")),
            sounds,
            preset: preset.clone(),
        }
    }

    fn score(&self, query: &[String]) -> Option<u32> {
        let mut total = 0;
        for word in query {
            let best = (8 * self.title.fit(word))
                .max(6 * self.artist.fit(word))
                .max(self.rest.fit(word));
            if best == 0 {
                return None;
            }
            total += best;
        }
        if query == self.title.words {
            total += 50;
        }
        Some(total)
    }

    fn fitting(&self, filter: &Filter) -> Vec<usize> {
        let preset = &self.preset;
        let artist = filter.artist.as_ref();
        if artist.is_some_and(|a| preset.artist.as_ref() != Some(a))
            || filter.genre.is_some_and(|g| !preset.styles().contains(&g))
        {
            return Vec::new();
        }
        let guitar = filter.guitar.as_ref();
        (0..preset.parts.len())
            .filter(|i| filter.sound.is_none_or(|s| self.sounds[*i].contains(&s)))
            .filter(|i| guitar.is_none_or(|g| g.suits(preset, &preset.parts[*i])))
            .collect()
    }
}

/// A library prepared for searching, so that nothing has to be worked out again for every
/// letter that is typed.
#[derive(Default)]
pub struct Index {
    entries: Vec<Entry>,
}

impl Index {
    pub fn new(presets: &[Arc<Preset>]) -> Self {
        Self {
            entries: presets.iter().map(Entry::new).collect(),
        }
    }

    /// True when it was made from exactly these presets.
    pub fn is_for(&self, presets: &[Arc<Preset>]) -> bool {
        let same = |(entry, preset): (&Entry, &Arc<Preset>)| Arc::ptr_eq(&entry.preset, preset);
        self.entries.len() == presets.len() && self.entries.iter().zip(presets).all(same)
    }

    /// Presets that contain every word of the query and fit the filter, best first. An empty
    /// query lists everything in the order of the library. For a kind of guitar, the tones
    /// that were made for it come before songs that were only played with such a pickup.
    pub fn find(&self, query: &str, filter: &Filter) -> Vec<Hit> {
        let query = words(query);
        let mut hits: Vec<(bool, u32, Hit)> = self
            .entries
            .iter()
            .filter_map(|entry| {
                let score = entry.score(&query)?;
                let parts = entry.fitting(filter);
                let guitar = filter.guitar.as_ref();
                let meant = guitar.is_some_and(|g| g.is_meant(&entry.preset));
                let preset = entry.preset.clone();
                (!parts.is_empty()).then_some((meant, score, Hit { preset, parts }))
            })
            .collect();
        if !query.is_empty() {
            hits.sort_by(|a, b| {
                let by_title = || a.2.preset.title.cmp(&b.2.preset.title);
                b.1.cmp(&a.1).then_with(by_title)
            });
        }
        hits.sort_by_key(|hit| !hit.0);
        hits.into_iter().map(|hit| hit.2).collect()
    }
}

/// Presets that contain every word of the query, best first. An empty query lists everything
/// in the given order.
pub fn find(presets: &[Arc<Preset>], query: &str) -> Vec<Arc<Preset>> {
    let hits = Index::new(presets).find(query, &Filter::default());
    hits.into_iter().map(|hit| hit.preset).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin;

    fn first(query: &str) -> String {
        find(builtin(), query)
            .first()
            .map(|p| p.key.clone())
            .unwrap_or_default()
    }

    #[test]
    fn songs_are_found_the_way_people_type_them() {
        assert_eq!(first("hotel california"), "songs/eagles/hotel-california");
        assert_eq!(first("hotel cal"), "songs/eagles/hotel-california");
        assert_eq!(first("BOHEMIAN"), "songs/queen/bohemian-rhapsody");
        assert_eq!(first("acdc thunder"), "songs/ac-dc/thunderstruck");
        assert_eq!(first("ac/dc back"), "songs/ac-dc/back-in-black");
        assert_eq!(
            first("blue oyster"),
            "songs/blue-oyster-cult/dont-fear-the-reaper"
        );
        assert_eq!(
            first("dont fear"),
            "songs/blue-oyster-cult/dont-fear-the-reaper"
        );
        assert_eq!(
            first("led zeppelin black dog"),
            "songs/led-zeppelin/black-dog"
        );
        assert_eq!(first("nothing like this exists"), "");
        assert_eq!(find(builtin(), " ").len(), builtin().len());
    }

    #[test]
    fn a_list_is_narrowed_down_by_what_is_chosen() {
        let index = Index::new(builtin());
        assert!(index.is_for(builtin()));
        assert!(!index.is_for(&builtin()[1..]));

        let strat = Filter {
            guitar: Some(Fit::kind(GuitarKind::Strat)),
            ..Filter::default()
        };
        let hits = index.find("", &strat);
        let own = |hit: &Hit| hit.preset.guitars.contains(&GuitarKind::Strat);
        let first = hits.iter().take_while(|h| own(h)).count();
        assert!(first >= 8, "{first}");
        assert!(!hits[first..].iter().any(own), "they come first");
        let other = |hit: &Hit| !hit.preset.guitars.is_empty() && !own(hit);
        assert!(!hits.iter().any(other), "nothing made for other guitars");

        // The sound and the guitar have to fit the same part.
        let clean_strat = Filter {
            sound: Some(Sound::Clean),
            ..strat
        };
        for hit in index.find("", &clean_strat) {
            for part in &hit.parts {
                let part = &hit.preset.parts[*part];
                assert!(part.sounds().contains(&Sound::Clean));
                assert!(Fit::kind(GuitarKind::Strat).suits(&hit.preset, part));
            }
        }
        let thrash = Filter {
            artist: Some("Metallica".into()),
            genre: Some(Genre::ThrashMetal),
            ..Filter::default()
        };
        assert!(!index.find("", &thrash).is_empty());
        let surf = Filter {
            genre: Some(Genre::Surf),
            ..thrash
        };
        assert!(index.find("", &surf).is_empty());

        // The words for all of this can be typed as well.
        let words = find(builtin(), "les paul lead");
        assert!(words.iter().any(|p| p.key.starts_with("guitars/les-paul/")));
        assert!(find(builtin(), "neoclassical").len() >= 16);
    }
}
