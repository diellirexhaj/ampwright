//! Names and notes of guitar tunings.

/// MIDI number of the A that tuners are set by.
const A4: f64 = 69.0;
/// Low to high: E2 A2 D3 G3 B3 E4.
const STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];
const NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tuning {
    pub name: String,
    /// MIDI note of every open string, lowest string first.
    pub strings: Vec<u8>,
}

/// What it takes to get from one tuning to another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    /// Every string moves by the same number of semitones.
    Even(i32),
    /// Retune these strings first (string index, semitones); the rest is even.
    Uneven {
        shift: i32,
        retune: Vec<(usize, i32)>,
    },
    /// Different numbers of strings, or too far apart to be useful.
    Unrelated,
}

/// Frequency of a (fractional) MIDI note.
pub fn hz(note: f64, a4_hz: f64) -> f64 {
    a4_hz * 2f64.powf((note - A4) / 12.0)
}

/// Fractional MIDI note of a frequency.
pub fn note(hz: f64, a4_hz: f64) -> f64 {
    A4 + 12.0 * (hz / a4_hz).log2()
}

/// "E", "Bb" ...
pub fn note_name(note: u8) -> &'static str {
    NAMES[note as usize % 12]
}

/// "E2", "Bb3" ... with C4 as middle C.
pub fn note_with_octave(note: u8) -> String {
    format!("{}{}", note_name(note), note as i32 / 12 - 1)
}

/// Pitch class of a note name at the start of `text`, and what follows it.
fn take_note(text: &str) -> Option<(i32, &str)> {
    let mut chars = text.chars();
    let base: i32 = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (change, rest) = match rest.chars().next() {
        Some(c @ ('#' | '♯')) => (1, &rest[c.len_utf8()..]),
        Some(c @ ('b' | '♭')) => (-1, &rest[c.len_utf8()..]),
        _ => (0, rest),
    };
    Some(((base + change).rem_euclid(12), rest))
}

/// Semitones from E to a pitch class, down to A and up to Ab: nobody tunes a guitar further
/// away and still calls it standard.
fn from_e(class: i32) -> i32 {
    let up = (class - 4).rem_euclid(12);
    if up <= 4 { up } else { up - 12 }
}

impl Tuning {
    pub fn standard() -> Self {
        Self::new("E standard", &STANDARD)
    }

    fn new(name: &str, strings: &[u8]) -> Self {
        Self {
            name: name.to_owned(),
            strings: strings.to_vec(),
        }
    }

    fn moved(name: &str, strings: &[u8], by: i32) -> Self {
        Self {
            name: name.to_owned(),
            strings: strings.iter().map(|s| (*s as i32 + by) as u8).collect(),
        }
    }

    /// Understands the common names ("Eb standard", "Drop C#", "Open G", "DADGAD", "7-string
    /// standard") and plain note lists from the lowest string up ("C G C F A D"). Returns
    /// `None` for anything else, for which a tuner has to fall back to chromatic.
    pub fn parse(text: &str) -> Option<Self> {
        let name = text.trim();
        let lower = name.to_lowercase();
        let lower = lower.trim_end_matches("tuning").trim();
        let (seven, lower) = match lower.strip_prefix("7-string") {
            Some(rest) => (true, rest.trim()),
            None => (false, lower),
        };
        let with_low_b = |mut t: Self| {
            if seven {
                let low = t.strings[0].min(t.strings[1] - 5) - 5;
                t.strings.insert(0, low);
            }
            t
        };

        if lower == "standard" {
            return Some(with_low_b(Self::new(name, &STANDARD)));
        }
        if lower == "nashville" {
            return Some(Self::new(name, &[52, 57, 62, 67, 59, 64]));
        }
        if lower == "double drop d" {
            return Some(Self::new(name, &[38, 45, 50, 55, 59, 62]));
        }
        if let Some(root) = lower.strip_suffix("standard") {
            let (class, rest) = take_note(root.trim())?;
            return rest
                .is_empty()
                .then(|| with_low_b(Self::moved(name, &STANDARD, from_e(class))));
        }
        if let Some(root) = lower.strip_prefix("drop") {
            let (class, rest) = take_note(root.trim())?;
            if !rest.is_empty() {
                return None;
            }
            if seven {
                // Only the extra string is lowered: drop A on seven strings.
                let mut t = with_low_b(Self::new(name, &STANDARD));
                let by = (class - 11).rem_euclid(12) - 12;
                if by < -4 {
                    return None;
                }
                t.strings[0] = (t.strings[0] as i32 + by) as u8;
                return Some(t);
            }
            // The low string lies a whole step below the standard tuning of the others.
            let mut t = Self::moved(name, &STANDARD, from_e((class + 2) % 12));
            t.strings[0] -= 2;
            return Some(t);
        }
        if let Some(chord) = lower.strip_prefix("open") {
            let strings: [u8; 6] = match chord.trim() {
                "e" => [40, 47, 52, 56, 59, 64],
                "a" => [40, 45, 52, 57, 61, 64],
                "g" => [38, 43, 50, 55, 59, 62],
                "d" => [38, 45, 50, 54, 57, 62],
                "c" => [36, 43, 48, 55, 60, 64],
                "em" => [40, 47, 52, 55, 59, 64],
                "dm" => [38, 45, 50, 53, 57, 62],
                "gm" => [38, 43, 50, 55, 58, 62],
                _ => return None,
            };
            return Some(Self::new(name, &strings));
        }
        Self::from_notes(name)
    }

    /// "DADGAD", "C G C F A D", "B-E-A-D-G-B-E". Octaves are the ones nearest to standard.
    fn from_notes(name: &str) -> Option<Self> {
        let mut classes = Vec::new();
        let mut rest = name.trim();
        while !rest.is_empty() {
            let (class, after) = take_note(rest)?;
            classes.push(class);
            rest = after.trim_start_matches([' ', '-', ',', '/']);
        }
        let reference: &[u8] = match classes.len() {
            6 => &STANDARD,
            7 => &[35, 40, 45, 50, 55, 59, 64],
            8 => &[30, 35, 40, 45, 50, 55, 59, 64],
            _ => return None,
        };
        let strings = classes
            .iter()
            .zip(reference)
            .map(|(class, near)| {
                // Slack tunings go further down than tight ones go up.
                let up = (class - *near as i32).rem_euclid(12);
                (*near as i32 + if up <= 3 { up } else { up - 12 }) as u8
            })
            .collect();
        Some(Self {
            name: name.to_owned(),
            strings,
        })
    }

    /// The tuning as it sounds with a capo.
    pub fn with_capo(&self, fret: u8) -> Self {
        Self::moved(&self.name, &self.strings, fret as i32)
    }

    /// "E A D G B E"
    pub fn notes(&self) -> String {
        let names: Vec<_> = self.strings.iter().map(|s| note_name(*s)).collect();
        names.join(" ")
    }

    /// How a guitar in `self` gets to `target`.
    pub fn difference(&self, target: &Self) -> Difference {
        if self.strings.len() != target.strings.len() || self.strings.is_empty() {
            return Difference::Unrelated;
        }
        let steps: Vec<i32> = self
            .strings
            .iter()
            .zip(&target.strings)
            .map(|(from, to)| *to as i32 - *from as i32)
            .collect();
        // The step that most strings share. Ties go to the smaller shift.
        let shift: i32 = steps
            .iter()
            .copied()
            .max_by_key(|s| {
                let count = steps.iter().filter(|t| *t == s).count();
                (count, -i32::abs(*s))
            })
            .unwrap_or(0);
        if shift.abs() > 12 {
            return Difference::Unrelated;
        }
        let retune: Vec<(usize, i32)> = steps
            .iter()
            .enumerate()
            .filter(|(_, s)| **s != shift)
            .map(|(i, s)| (i, s - shift))
            .collect();
        if retune.is_empty() {
            Difference::Even(shift)
        } else {
            Difference::Uneven { shift, retune }
        }
    }

    /// Plain instructions for [`Self::difference`], or `None` when nothing has to be done by
    /// hand.
    pub fn instructions(&self, target: &Self) -> Option<String> {
        match self.difference(target) {
            Difference::Even(_) => None,
            Difference::Unrelated => Some(format!(
                "{} is too far from {} for a shift. Tune the guitar itself: {}.",
                target.name,
                self.name,
                target.notes()
            )),
            Difference::Uneven { shift, retune } => {
                let count = self.strings.len();
                let steps: Vec<String> = retune
                    .iter()
                    .map(|(i, by)| {
                        let from = self.strings[*i];
                        let to = (from as i32 + by) as u8;
                        format!(
                            "your {} {} {} to {}",
                            string_name(*i, count),
                            note_name(from),
                            if *by < 0 { "down" } else { "up" },
                            note_name(to)
                        )
                    })
                    .collect();
                let rest = match shift {
                    0 => String::new(),
                    s => format!(
                        ", the app does the rest ({} semitone{} {})",
                        s.abs(),
                        if s.abs() == 1 { "" } else { "s" },
                        if s < 0 { "down" } else { "up" }
                    ),
                };
                Some(format!("Tune {}{rest}.", steps.join(", ")))
            }
        }
    }
}

/// "low", "5th" ... "high", counted the way guitarists do, from the thin string.
pub fn string_name(index: usize, count: usize) -> String {
    match count - index {
        _ if index == 0 => "low".into(),
        1 => "high".into(),
        2 => "2nd string".into(),
        3 => "3rd string".into(),
        n => format!("{n}th string"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(text: &str) -> Vec<String> {
        let t = Tuning::parse(text).unwrap_or_else(|| panic!("{text} not understood"));
        t.strings.iter().map(|s| note_with_octave(*s)).collect()
    }

    #[test]
    fn common_names_give_the_right_notes() {
        assert_eq!(notes("E standard"), ["E2", "A2", "D3", "G3", "B3", "E4"]);
        assert_eq!(notes("Eb standard")[0], "Eb2");
        assert_eq!(notes("C standard"), ["C2", "F2", "Bb2", "Eb3", "G3", "C4"]);
        assert_eq!(notes("B standard")[0], "B1");
        assert_eq!(notes("F# standard")[0], "F#2");
        assert_eq!(notes("Drop D"), ["D2", "A2", "D3", "G3", "B3", "E4"]);
        assert_eq!(notes("Drop C#"), ["C#2", "Ab2", "C#3", "F#3", "Bb3", "Eb4"]);
        assert_eq!(notes("Drop C"), ["C2", "G2", "C3", "F3", "A3", "D4"]);
        assert_eq!(notes("Drop B")[..2], ["B1", "F#2"]);
        assert_eq!(notes("Open G"), ["D2", "G2", "D3", "G3", "B3", "D4"]);
        assert_eq!(notes("DADGAD"), ["D2", "A2", "D3", "G3", "A3", "D4"]);
        assert_eq!(notes("C G C F A D"), notes("Drop C"));
        assert_eq!(notes("7-string standard")[..2], ["B1", "E2"]);
        assert_eq!(notes("7-string drop A")[..2], ["A1", "E2"]);
        assert_eq!(notes("Nashville tuning")[0], "E3");
    }

    #[test]
    fn nonsense_is_not_guessed_at() {
        for text in [
            "",
            "Alternate tuning",
            "Drop",
            "Open",
            "H standard",
            "EAD",
            "♯",
        ] {
            assert_eq!(Tuning::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn differences_tell_what_the_shift_can_do() {
        let t = |s| Tuning::parse(s).unwrap();
        let e = Tuning::standard();
        assert_eq!(e.difference(&t("Eb standard")), Difference::Even(-1));
        assert_eq!(t("Drop D").difference(&t("Drop B")), Difference::Even(-3));
        assert_eq!(e.difference(&e.with_capo(7)), Difference::Even(7));
        assert_eq!(
            e.difference(&t("Drop C")),
            Difference::Uneven {
                shift: -2,
                retune: vec![(0, -2)]
            }
        );
        assert_eq!(
            e.instructions(&t("Drop C")).unwrap(),
            "Tune your low E down to D, the app does the rest (2 semitones down)."
        );
        assert_eq!(
            e.instructions(&t("Drop D")).unwrap(),
            "Tune your low E down to D."
        );
        assert_eq!(e.instructions(&t("D standard")), None);
        assert_eq!(e.difference(&t("7-string standard")), Difference::Unrelated);
    }

    #[test]
    fn frequencies_and_notes_agree() {
        assert_eq!(hz(69.0, 440.0), 440.0);
        assert!((hz(40.0, 440.0) - 82.4069).abs() < 1e-3);
        assert!((note(hz(23.7, 432.0), 432.0) - 23.7).abs() < 1e-9);
    }
}
