//! What a tone file contains.

use crate::kinds::{Genre, GuitarKind};
use ampwright_engine::model::{ChainSettings, Pickup};
use ampwright_engine::synth::Phrase;
use ampwright_engine::tuning::Tuning;

/// Version of the file format. Files with a newer version are refused with a clear message;
/// older versions stay readable.
pub const SCHEMA: i64 = 1;

/// Limits for files from strangers.
pub mod limits {
    pub const FILE_BYTES: usize = 64 * 1024;
    pub const PARTS: usize = 32;
    pub const SOURCES: usize = 16;
    pub const NAME_CHARS: usize = 120;
    pub const TEXT_CHARS: usize = 1000;
    pub const URL_CHARS: usize = 500;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Confidence {
    Documented,
    Reported,
    Estimated,
    /// Set up by its author by listening. Only in tones made by players, which name an author.
    ByEar,
}

impl Confidence {
    pub const ALL: [Self; 4] = [
        Self::Documented,
        Self::Reported,
        Self::Estimated,
        Self::ByEar,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Documented => "documented",
            Self::Reported => "reported",
            Self::Estimated => "estimated",
            Self::ByEar => "by-ear",
        }
    }

    pub const fn explanation(self) -> &'static str {
        match self {
            Self::Documented => {
                "The player, producer or engineer described the gear for this part."
            }
            Self::Reported => "Magazines or gear articles report the gear for this part.",
            Self::Estimated => "A guess from the era and the player's usual gear.",
            Self::ByEar => "Set up by its author by listening.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Rhythm,
    Lead,
    Clean,
    Acoustic,
    Riff,
    Texture,
}

impl Role {
    pub const ALL: [Self; 6] = [
        Self::Rhythm,
        Self::Lead,
        Self::Clean,
        Self::Acoustic,
        Self::Riff,
        Self::Texture,
    ];

    /// What such a part is mostly played with, for measuring and for trying it out.
    pub const fn phrase(self) -> Phrase {
        match self {
            Self::Lead => Phrase::Lead,
            Self::Rhythm | Self::Riff => Phrase::Riff,
            Self::Clean | Self::Acoustic | Self::Texture => Phrase::Arpeggio,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Rhythm => "rhythm",
            Self::Lead => "lead",
            Self::Clean => "clean",
            Self::Acoustic => "acoustic",
            Self::Riff => "riff",
            Self::Texture => "texture",
        }
    }
}

/// Licences that a shared tone can have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum License {
    #[default]
    Cc0,
    CcBy4,
}

impl License {
    pub const ALL: [Self; 2] = [Self::Cc0, Self::CcBy4];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Cc0 => "CC0-1.0",
            Self::CcBy4 => "CC-BY-4.0",
        }
    }
}

/// The `[tone]` section of a tone made by a player.
#[derive(Clone, Debug, PartialEq)]
pub struct ToneInfo {
    pub author: Option<String>,
    pub license: License,
    pub description: Option<String>,
}

/// One guitar part with its complete tone.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub id: String,
    pub name: String,
    pub player: Option<String>,
    pub role: Role,
    pub confidence: Confidence,
    pub gear: Option<String>,
    pub sources: Vec<String>,
    pub tips: Option<String>,
    /// Only when it differs from the rest of the song.
    pub tuning: Option<String>,
    pub capo: Option<u8>,
    /// File name of the player's own impulse response, looked up in their folder only.
    pub user_ir: Option<String>,
    /// `pickup.target` is the pickup the tone was made for; `source` is the same until a
    /// guitar is chosen.
    pub chain: ChainSettings,
}

impl Part {
    pub fn pickup(&self) -> Pickup {
        self.chain.pickup.target
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Origin {
    Song,
    Style,
    Community,
    User,
}

/// One file: a song with its parts, or a tone.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    /// Path without extension below its library, for example `songs/queen/bohemian-rhapsody`.
    pub key: String,
    pub origin: Origin,
    pub title: String,
    pub artist: Option<String>,
    pub year: Option<u16>,
    pub tuning: Option<String>,
    pub capo: Option<u8>,
    /// Pitch of A4 on the record, when it is not 440 Hz.
    pub reference_hz: Option<f32>,
    /// Kinds of guitar that a tone was made for. Empty when it does not matter.
    pub guitars: Vec<GuitarKind>,
    /// Styles of music that the file names, see [`Preset::styles`].
    pub genres: Vec<Genre>,
    /// Present in styles and tones made by players, absent in the song presets.
    pub tone: Option<ToneInfo>,
    /// In the order in which they are first played.
    pub parts: Vec<Part>,
}

impl Preset {
    pub fn part(&self, id: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id)
    }

    pub fn part_index(&self, id: &str) -> Option<usize> {
        self.parts.iter().position(|p| p.id == id)
    }

    /// Tuning text and capo that hold for a part.
    pub fn tuning_of(&self, part: &Part) -> (Option<String>, u8) {
        let tuning = part.tuning.clone().or_else(|| self.tuning.clone());
        (tuning, part.capo.or(self.capo).unwrap_or(0))
    }

    /// The strings as they sound for a part, when the tuning has a known name.
    pub fn sounding_tuning(&self, part: &Part) -> Option<Tuning> {
        let (name, capo) = self.tuning_of(part);
        Tuning::parse(name.as_deref()?).map(|t| t.with_capo(capo))
    }

    /// "Queen, 1975", or the author of a tone.
    pub fn byline(&self) -> String {
        let who = self.artist.clone().or_else(|| {
            let author = self.tone.as_ref()?.author.as_ref()?;
            Some(format!("by {author}"))
        });
        match (who, self.year) {
            (Some(who), Some(year)) => format!("{who}, {year}"),
            (Some(who), None) => who,
            (None, Some(year)) => year.to_string(),
            (None, None) => String::new(),
        }
    }
}
