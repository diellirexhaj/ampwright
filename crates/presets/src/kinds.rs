//! What people look for tones by: the kind of guitar, the style of music and the kind of
//! sound.

use crate::format::{Part, Preset, Role};
use crate::search::words;
use ampwright_engine::dsp::{audio_taper, gain_to_db};
use ampwright_engine::model::{
    AmpModel, CabModel, ChainSettings, DriveModel, Pickup, PickupPosition, PickupType,
};
use ampwright_engine::pickup::strum_volts;

/// Declares a list to choose from: the id used in files, the name shown to people, and more
/// words that lead there.
macro_rules! choices {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $id:literal, $label:literal, $also:literal;)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The id used in files.
            pub const fn id(self) -> &'static str {
                match self { $(Self::$variant => $id),+ }
            }

            /// The name shown to people.
            pub const fn label(self) -> &'static str {
                match self { $(Self::$variant => $label),+ }
            }

            /// Other words that people use for it.
            pub(crate) const fn also(self) -> &'static str {
                match self { $(Self::$variant => $also),+ }
            }

            pub fn from_id(id: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|x| x.id() == id)
            }
        }
    };
}

choices!(
    /// A style of music. Tones name theirs in the file; songs have it by artist, from
    /// `presets/genres.toml`.
    Genre {
        RockNRoll = "rock-n-roll", "Rock ’n’ roll", "rock and roll rockabilly fifties";
        Blues = "blues", "Blues", "";
        Surf = "surf", "Surf", "";
        ClassicRock = "classic-rock", "Classic rock", "";
        HardRock = "hard-rock", "Hard rock", "";
        HeavyMetal = "heavy-metal", "Heavy metal", "";
        ThrashMetal = "thrash-metal", "Thrash metal", "";
        ModernMetal = "modern-metal", "Modern metal", "metalcore djent";
        Neoclassical = "neoclassical", "Neoclassical", "shred baroque";
        Prog = "prog", "Progressive rock", "";
        Psychedelic = "psychedelic", "Psychedelic", "";
        Punk = "punk", "Punk", "";
        Grunge = "grunge", "Grunge", "";
        Alternative = "alternative", "Alternative", "";
        Indie = "indie", "Indie", "";
        Pop = "pop", "Pop", "";
        FunkSoul = "funk-soul", "Funk and soul", "";
        Country = "country", "Country", "";
        Folk = "folk", "Folk", "";
        JazzFusion = "jazz-fusion", "Jazz and fusion", "";
    }
);

choices!(
    /// What a part sounds like. Worked out from its settings, so that no file has to say it.
    Sound {
        Clean = "clean", "Clean", "";
        Crunch = "crunch", "Crunch", "overdriven breakup";
        Heavy = "heavy", "Heavy", "high gain distorted";
        Lead = "lead", "Lead", "solo";
        Fuzz = "fuzz", "Fuzz", "";
        Acoustic = "acoustic", "Acoustic", "";
        Spacious = "spacious", "Echo and hall", "ambient delay reverb";
    }
);

choices!(
    /// A kind of guitar, described by the well-known one that people think of. The names say
    /// what a tone was made for, not who made it.
    GuitarKind {
        LesPaul = "les-paul", "Les Paul type", "lp single cut two humbuckers";
        Sg = "sg", "SG type", "two humbuckers";
        Prs = "prs", "PRS type", "two humbuckers coil split";
        SemiHollow = "semi-hollow", "ES-335 type", "es335 semi hollow two humbuckers";
        Hollow = "hollow", "Hollow body with Filtertrons", "gretsch filtertron";
        MiniHumbucker = "mini-humbucker", "Mini humbuckers", "firebird les paul deluxe";
        P90 = "p90", "P90 pickups", "p90s junior soapbar";
        Strat = "strat", "Stratocaster type", "sss three single coils";
        Tele = "tele", "Telecaster type", "two single coils";
        Offset = "offset", "Jazzmaster or Jaguar type", "offset two single coils mustang";
        Hss = "hss", "Humbucker and two single coils", "hss strat stratocaster";
        Hsh = "hsh", "Humbucker, single coil, humbucker", "hsh rg superstrat";
        Superstrat = "superstrat", "Superstrat, hot humbuckers", "hh shred";
        Active = "active", "Active humbuckers", "emg";
        SevenString = "seven-string", "Seven strings", "7 string";
        Acoustic = "acoustic", "Acoustic with a piezo", "electro acoustic steel string";
    }
);

/// Pickups that differ in strength and brightness but are of the same build, so that a tone
/// for one also makes sense on the other. The matching takes care of the rest.
fn family(kind: PickupType) -> u8 {
    use PickupType::*;
    match kind {
        SingleCoil | SingleCoilHot | SingleCoilStacked | SplitCoil | Lipstick | GoldFoil => 0,
        P90 => 1,
        Humbucker | HumbuckerHot | HumbuckerActive => 2,
        HumbuckerMini => 3,
        Filtertron => 4,
        Piezo => 5,
    }
}

impl GuitarKind {
    /// The switch positions that such a guitar has.
    pub fn pickups(self) -> Vec<Pickup> {
        use PickupPosition::*;
        use PickupType::*;
        let set = |kind, places: &[PickupPosition]| -> Vec<Pickup> {
            places.iter().map(|p| Pickup::new(kind, *p)).collect()
        };
        const TWO: [PickupPosition; 3] = [Neck, Both, Bridge];
        match self {
            Self::LesPaul | Self::Sg | Self::SemiHollow => set(Humbucker, &TWO),
            Self::Prs => [set(Humbucker, &TWO), set(SplitCoil, &TWO)].concat(),
            Self::Hollow => set(Filtertron, &TWO),
            Self::MiniHumbucker => set(HumbuckerMini, &TWO),
            Self::P90 => set(P90, &TWO),
            Self::Strat => set(
                SingleCoil,
                &[Neck, NeckMiddle, Middle, MiddleBridge, Bridge],
            ),
            Self::Tele | Self::Offset => set(SingleCoil, &TWO),
            Self::Hss => [
                set(SingleCoil, &[Neck, NeckMiddle, Middle]),
                set(SplitCoil, &[MiddleBridge]),
                set(Humbucker, &[Bridge]),
            ]
            .concat(),
            Self::Hsh => [
                set(Humbucker, &[Neck, Bridge]),
                set(SplitCoil, &[NeckMiddle, MiddleBridge]),
                set(SingleCoil, &[Middle]),
            ]
            .concat(),
            Self::Superstrat | Self::SevenString => set(HumbuckerHot, &TWO),
            Self::Active => set(HumbuckerActive, &TWO),
            Self::Acoustic => set(Piezo, &[Bridge]),
        }
    }

    /// Which kinds a guitar with these pickups can be. Many guitars have two humbuckers, so
    /// the name that the player gave it decides when it says something.
    pub fn of(name: &str, strings: usize, pickups: &[Pickup]) -> Vec<Self> {
        // Ids and labels, but not the words about pickups, which many kinds share.
        let name = words(name);
        let named = |kind: &Self| {
            let said = |text: &str| {
                let text = words(text);
                name.windows(text.len()).any(|w| w == text)
            };
            match kind {
                Self::LesPaul => said("les paul") || said("lp"),
                Self::Prs => said("prs"),
                Self::Sg => said("sg"),
                Self::SemiHollow => said("335") || said("es335") || said("semi"),
                Self::Strat => said("strat") || said("stratocaster"),
                Self::Tele => said("tele") || said("telecaster"),
                Self::Offset => said("jazzmaster") || said("jaguar") || said("mustang"),
                _ => false,
            }
        };
        // Hot or not makes no other guitar, but a coil split and a battery do.
        let special = |k| matches!(k, PickupType::SplitCoil | PickupType::HumbuckerActive);
        let is = |a: Pickup, b: Pickup| {
            let same = family(a.kind) == family(b.kind) && !special(a.kind) && !special(b.kind);
            a.position == b.position && (a.kind == b.kind || same)
        };
        let share = |kind: &Self| {
            let has = kind.pickups();
            let found = pickups.iter().filter(|p| has.iter().any(|h| is(*h, **p)));
            found.count()
        };
        let all = Self::ALL
            .iter()
            .copied()
            .filter(|k| *k != Self::SevenString);
        let mut kinds: Vec<Self> = all
            .clone()
            .filter(|k| !pickups.is_empty() && share(k) == pickups.len())
            .collect();
        if kinds.iter().any(named) {
            kinds.retain(named);
        }
        // "Les Paul" with a coil split, or "Strat" with a humbucker: the name still counts.
        kinds.extend(
            all.filter(|k| named(k) && share(k) > 0 && !kinds.contains(k))
                .collect::<Vec<_>>(),
        );
        if strings == 7 {
            kinds.insert(0, Self::SevenString);
        }
        kinds
    }
}

/// A guitar, as far as it decides which tones suit it.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    kinds: Vec<GuitarKind>,
    pickups: Vec<Pickup>,
}

impl Fit {
    /// Any guitar of a kind.
    pub fn kind(kind: GuitarKind) -> Self {
        Self {
            kinds: vec![kind],
            pickups: kind.pickups(),
        }
    }

    /// The player's own guitar.
    pub fn guitar(name: &str, strings: usize, pickups: Vec<Pickup>) -> Self {
        Self {
            kinds: GuitarKind::of(name, strings, &pickups),
            pickups,
        }
    }

    /// True when a tone was written for this kind of guitar and not just for its pickup.
    pub(crate) fn is_meant(&self, preset: &Preset) -> bool {
        preset.guitars.iter().any(|g| self.kinds.contains(g))
    }

    pub(crate) fn suits(&self, preset: &Preset, part: &Part) -> bool {
        let target = part.pickup();
        let has = self
            .pickups
            .iter()
            .any(|p| p.position == target.position && family(p.kind) == family(target.kind));
        if !preset.guitars.is_empty() {
            return has && self.is_meant(preset);
        }
        // Seven strings are about the strings and not about the pickups.
        let strings = || preset.sounding_tuning(part).map(|t| t.strings.len());
        has && (self.kinds != [GuitarKind::SevenString] || strings() == Some(7))
    }
}

/// How far amp and pedals are driven into distortion, in dB above its first signs. The
/// numbers per model follow what `cargo xtask compare` measured for the built-in tones.
fn saturation_db(s: &ChainSettings) -> f64 {
    let mut volts = gain_to_db(strum_volts(s.pickup.target));
    if s.comp.on {
        // It lifts everything that is quieter than a hard strum.
        volts += f64::min(1.5 * s.comp.sustain as f64, 6.0) + s.comp.level_db as f64;
    }
    let knob = s.drive.drive as f64 / 10.0;
    let level = gain_to_db((2.8 * (s.drive.level as f64 / 10.0).powi(2)).max(1e-3));
    // Gain on the way to the amp, and distortion of the pedal itself.
    let (gain, own) = match s.drive.model {
        _ if !s.drive.on => (0.0, f64::MIN),
        DriveModel::CleanBoost => (26.0 * knob, f64::MIN),
        DriveModel::TrebleBoost => (10.0 + 20.0 * knob, f64::MIN),
        DriveModel::TransparentOverdrive => (4.0 + 20.0 * knob, volts + 44.0 * knob),
        DriveModel::GreenOverdrive => (12.0 + 16.0 * knob, volts + 12.0 + 20.0 * knob),
        DriveModel::HardDistortion => (14.0 + 26.0 * knob, volts + 22.0 + 20.0 * knob),
        DriveModel::RoundFuzz | DriveModel::BigFuzz | DriveModel::OctaveFuzz => (30.0, 30.0),
    };
    // Where the amp begins to break up, as gain knob times volts in dB.
    let onset = match s.amp.model {
        _ if !s.amp.on => return own,
        AmpModel::UsTweed => -28.0,
        AmpModel::UsClean => -14.0,
        AmpModel::UsLead => -46.0,
        AmpModel::UsHighGain => -48.0,
        AmpModel::BritChime => -25.0,
        AmpModel::BritPlexi => -31.0,
        AmpModel::Brit800 => -44.0,
        AmpModel::BritLoudClean => -14.0,
        AmpModel::SolidStateClean => -6.0,
        AmpModel::Direct => 0.0,
    };
    let taper = gain_to_db(audio_taper(s.amp.gain as f64 / 10.0).max(1e-4));
    own.max(volts + gain + if s.drive.on { level } else { 0.0 } + taper - onset)
}

/// From here on it is crunch, and from there on heavy.
const CRUNCH_DB: f64 = 0.0;
const HEAVY_DB: f64 = 28.0;

impl Part {
    /// The kinds of sound that this part belongs to. Never empty.
    pub fn sounds(&self) -> Vec<Sound> {
        let c = &self.chain;
        let saturation = saturation_db(c);
        let mut sounds = Vec::new();
        let acoustic = self.role == Role::Acoustic
            || c.pickup.target.kind == PickupType::Piezo
            || c.cab.on && c.cab.model == CabModel::AcousticBody;
        let fuzz = c.drive.on
            && matches!(
                c.drive.model,
                DriveModel::RoundFuzz | DriveModel::BigFuzz | DriveModel::OctaveFuzz
            );
        if acoustic {
            sounds.push(Sound::Acoustic);
        } else if fuzz {
            sounds.push(Sound::Fuzz);
        } else if saturation < CRUNCH_DB {
            sounds.push(Sound::Clean);
        } else if saturation < HEAVY_DB {
            sounds.push(Sound::Crunch);
        } else if self.role != Role::Lead {
            sounds.push(Sound::Heavy);
        }
        if self.role == Role::Lead {
            sounds.insert(0, Sound::Lead);
        }
        let echo = if c.delay.on {
            c.delay.mix * (1.0 + c.delay.feedback)
        } else {
            0.0
        };
        let room = if c.reverb.on {
            c.reverb.mix * c.reverb.decay_s.sqrt()
        } else {
            0.0
        };
        if echo + room > 0.75 {
            sounds.push(Sound::Spacious);
        }
        sounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin;

    fn kinds(name: &str, pickups: &[&str]) -> Vec<GuitarKind> {
        let pickups: Vec<Pickup> = pickups
            .iter()
            .map(|id| Pickup::from_id(id).unwrap())
            .collect();
        GuitarKind::of(name, 6, &pickups)
    }

    #[test]
    fn a_guitar_is_known_by_its_pickups_and_its_name() {
        use GuitarKind::*;
        let two = ["humbucker-neck", "humbucker-both", "humbucker-bridge"];
        let two_humbuckers = [LesPaul, Sg, Prs, SemiHollow, Superstrat];
        assert_eq!(kinds("Black one", &two), two_humbuckers);
        assert_eq!(kinds("My Les Paul", &two), [LesPaul]);
        assert_eq!(kinds("old LP", &two), [LesPaul]);
        // "lp" inside a word means nothing.
        assert_eq!(kinds("Alpine", &two), two_humbuckers);
        let three = [
            "single-coil-neck",
            "single-coil-neck-middle",
            "single-coil-middle",
            "single-coil-middle-bridge",
            "single-coil-bridge",
        ];
        assert_eq!(kinds("Red one", &three), [Strat]);
        let hss = [
            "single-coil-neck",
            "single-coil-neck-middle",
            "single-coil-middle",
            "split-coil-middle-bridge",
            "humbucker-bridge",
        ];
        assert_eq!(kinds("Blue one", &hss), [Hss]);
        assert_eq!(kinds("Blue Strat", &hss), [Hss, Strat]);
        let tele = ["single-coil-neck", "single-coil-both", "single-coil-bridge"];
        assert_eq!(kinds("Plank", &tele), [Tele, Offset]);
        assert_eq!(kinds("SG", &["p90-neck", "p90-both", "p90-bridge"]), [P90]);
        assert_eq!(kinds("", &["piezo-bridge"]), [Acoustic]);
        assert_eq!(kinds("", &[]), []);
        let seven: Vec<Pickup> = [Pickup::default()].into();
        assert_eq!(GuitarKind::of("", 7, &seven)[0], SevenString);
    }

    #[test]
    fn sounds_are_what_they_are_called() {
        let sounds = |key: &str, part: &str| {
            let preset = builtin().iter().find(|p| p.key == key).expect(key);
            preset.part(part).expect(part).sounds()
        };
        for (key, part, expected) in [
            ("styles/clean-sparkle", "main", Sound::Clean),
            ("styles/classic-crunch", "main", Sound::Crunch),
            ("styles/tight-metal", "main", Sound::Heavy),
            ("styles/wide-high-gain", "main", Sound::Heavy),
            ("styles/singing-lead", "main", Sound::Lead),
            ("styles/wall-of-fuzz", "main", Sound::Fuzz),
            ("styles/stage-acoustic", "main", Sound::Acoustic),
            ("styles/ambient-swells", "main", Sound::Spacious),
            (
                "songs/queen/bohemian-rhapsody",
                "ballad-clean",
                Sound::Clean,
            ),
            ("songs/queen/bohemian-rhapsody", "solo", Sound::Lead),
            ("songs/ac-dc/back-in-black", "rhythm-malcolm", Sound::Crunch),
            ("songs/metallica/battery", "rhythm", Sound::Heavy),
            ("songs/jimi-hendrix/purple-haze", "riff", Sound::Fuzz),
        ] {
            let found = sounds(key, part);
            assert!(found.contains(&expected), "{key}#{part}: {found:?}");
        }
        for preset in builtin() {
            for part in &preset.parts {
                assert!(!part.sounds().is_empty(), "{}#{}", preset.key, part.id);
            }
        }
    }

    #[test]
    fn every_kind_of_guitar_has_tones_of_its_own() {
        for kind in GuitarKind::ALL {
            let folder = format!("guitars/{}/", kind.id());
            let own = builtin().iter().filter(|p| p.key.starts_with(&folder));
            let own: Vec<_> = own.collect();
            assert!((5..=8).contains(&own.len()), "{folder}: {}", own.len());
            let sounds: std::collections::BTreeSet<Sound> =
                own.iter().flat_map(|p| p.parts[0].sounds()).collect();
            assert!(sounds.len() > 2, "{folder}: only {sounds:?}");
            for preset in own {
                assert_eq!(preset.guitars, [*kind], "{}", preset.key);
                assert!(!preset.genres.is_empty(), "{}", preset.key);
                let fit = Fit::kind(*kind);
                assert!(fit.suits(preset, &preset.parts[0]), "{}", preset.key);
            }
        }
    }
}
