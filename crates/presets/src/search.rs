//! Finding presets by title, artist, part, player or year.

use crate::format::Preset;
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

fn words(text: &str) -> Vec<String> {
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

fn score(query: &[String], preset: &Preset) -> Option<u32> {
    let field = |text: &str| {
        let w = words(text);
        let joined = w.concat();
        (w, joined)
    };
    let title = field(&preset.title);
    let artist = field(preset.artist.as_deref().unwrap_or_default());
    let author = preset.tone.as_ref().and_then(|t| t.author.as_deref());
    let year = preset.year.map(|y| y.to_string()).unwrap_or_default();
    let mut rest = format!("{year} {}", author.unwrap_or_default());
    for part in &preset.parts {
        for text in [Some(&part.name), part.player.as_ref()]
            .into_iter()
            .flatten()
        {
            rest.push(' ');
            rest.push_str(text);
        }
    }
    let rest = field(&rest);

    let mut total = 0;
    for word in query {
        let best = (8 * fit(word, &title.0, &title.1))
            .max(6 * fit(word, &artist.0, &artist.1))
            .max(fit(word, &rest.0, &rest.1));
        if best == 0 {
            return None;
        }
        total += best;
    }
    if query == title.0 {
        total += 50;
    }
    Some(total)
}

/// Presets that contain every word of the query, best first. An empty query lists everything
/// in the given order.
pub fn find(presets: &[Arc<Preset>], query: &str) -> Vec<Arc<Preset>> {
    let query = words(query);
    if query.is_empty() {
        return presets.to_vec();
    }
    let mut hits: Vec<(u32, &Arc<Preset>)> = presets
        .iter()
        .filter_map(|p| Some((score(&query, p)?, p)))
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
    hits.into_iter().map(|(_, p)| p.clone()).collect()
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
}
