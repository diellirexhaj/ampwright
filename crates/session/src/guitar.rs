//! The player's guitars.

use ampwright_engine::dsp::gain_to_db;
use ampwright_engine::model::{Pickup, PickupPosition, PickupType};
use ampwright_engine::pickup::{distance, strum_volts};
use ampwright_engine::tuning::Tuning;
use serde::{Deserialize, Serialize};

/// What the guitar test has heard of one selector position, with all knobs fully up. Only
/// these numbers are kept, never the sound.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measured {
    /// Peak of a full chord in dB, 0 dB being 1 V.
    pub level_db: f64,
    /// Share of the treble above 1.5 kHz in the whole signal, in dB.
    pub treble_db: f64,
}

/// What the knobs of the guitar do, compared with both of them fully up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Knobs {
    /// Change of the level with the volume at 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_half_db: Option<f64>,
    /// Change of the treble with the tone at 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone_off_db: Option<f64>,
}

/// One position of the pickup selector.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Voice {
    /// `<type>-<position>`, as in the preset files.
    pub pickup: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub out_of_phase: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<Measured>,
}

impl Voice {
    pub fn new(pickup: Pickup) -> Self {
        Self {
            pickup: pickup.id(),
            out_of_phase: pickup.out_of_phase,
            measured: None,
        }
    }

    /// Falls back to a bridge humbucker when a file was edited into something unknown.
    pub fn pickup(&self) -> Pickup {
        Pickup::from_id(&self.pickup)
            .unwrap_or_default()
            .with_phase_out(self.out_of_phase)
    }

    /// How much louder this pickup is than its type usually is, from the guitar test. Capped,
    /// because a larger difference points to a wrong pickup type or a half-closed volume knob.
    pub fn offset_db(&self) -> f32 {
        self.measured.map_or(0.0, |m| {
            let usual = gain_to_db(strum_volts(self.pickup()));
            ((m.level_db - usual) as f32).clamp(-6.0, 6.0)
        })
    }

    /// `humbucker-neck`, or `single-coil-neck-middle-out-of-phase`: unique within a guitar.
    pub fn id(&self) -> String {
        let p = self.pickup();
        let phase = if p.out_of_phase { "-out-of-phase" } else { "" };
        format!("{}{phase}", p.id())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guitar {
    pub name: String,
    /// How the strings are really tuned.
    #[serde(default = "standard")]
    pub tuning: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_gauge: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knobs: Option<Knobs>,
    /// Selector positions from neck to bridge.
    #[serde(rename = "voice", default)]
    pub voices: Vec<Voice>,
}

fn standard() -> String {
    "E standard".into()
}

impl Guitar {
    pub fn new(name: &str, layout: Layout) -> Self {
        Self {
            name: name.to_owned(),
            tuning: standard(),
            string_gauge: None,
            knobs: None,
            voices: layout.pickups().into_iter().map(Voice::new).collect(),
        }
    }

    /// The selector position that comes closest to a pickup.
    pub fn best_voice(&self, target: Pickup) -> Option<usize> {
        let cost = |i: &usize| distance(self.voices[*i].pickup(), target);
        (0..self.voices.len()).min_by(|a, b| cost(a).total_cmp(&cost(b)))
    }

    pub fn voice_index(&self, id: &str) -> Option<usize> {
        self.voices.iter().position(|v| v.id() == id)
    }

    pub fn strings(&self) -> Tuning {
        Tuning::parse(&self.tuning).unwrap_or_else(Tuning::standard)
    }
}

/// Usual pickup sets, as a starting point for a new guitar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    ThreeSingles,
    TwoSingles,
    TwoHumbuckers,
    HumbuckersWithSplit,
    HumbuckerTwoSingles,
    HumbuckerSingleHumbucker,
    TwoP90,
    TwoFiltertrons,
    TwoMini,
    ActiveHumbuckers,
    OneHumbucker,
    TwoLipsticks,
    TwoGoldFoils,
    ThreeSinglesPhase,
    Acoustic,
}

impl Layout {
    pub const ALL: [Self; 15] = [
        Self::ThreeSingles,
        Self::TwoSingles,
        Self::TwoHumbuckers,
        Self::HumbuckersWithSplit,
        Self::HumbuckerTwoSingles,
        Self::HumbuckerSingleHumbucker,
        Self::TwoP90,
        Self::TwoFiltertrons,
        Self::TwoMini,
        Self::ActiveHumbuckers,
        Self::OneHumbucker,
        Self::TwoLipsticks,
        Self::TwoGoldFoils,
        Self::ThreeSinglesPhase,
        Self::Acoustic,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ThreeSingles => "Three single coils, 5-way switch",
            Self::TwoSingles => "Two single coils",
            Self::TwoHumbuckers => "Two humbuckers",
            Self::HumbuckersWithSplit => "Two humbuckers with coil split",
            Self::HumbuckerTwoSingles => "Humbucker and two single coils",
            Self::HumbuckerSingleHumbucker => "Humbucker, single coil, humbucker",
            Self::TwoP90 => "Two P90s",
            Self::TwoFiltertrons => "Two wide-range vintage humbuckers",
            Self::TwoMini => "Two mini humbuckers",
            Self::ActiveHumbuckers => "Two active humbuckers",
            Self::OneHumbucker => "One humbucker",
            Self::TwoLipsticks => "Two lipstick pickups",
            Self::TwoGoldFoils => "Two gold foils",
            Self::ThreeSinglesPhase => "Three single coils with phase switches",
            Self::Acoustic => "Acoustic with a saddle pickup",
        }
    }

    fn pickups(self) -> Vec<Pickup> {
        use PickupPosition::*;
        use PickupType::*;
        let p = Pickup::new;
        let two = |kind| vec![p(kind, Neck), p(kind, Both), p(kind, Bridge)];
        let five = |kind| {
            [Neck, NeckMiddle, Middle, MiddleBridge, Bridge]
                .map(|position| p(kind, position))
                .to_vec()
        };
        match self {
            Self::ThreeSingles => five(SingleCoil),
            Self::TwoSingles => two(SingleCoil),
            Self::TwoHumbuckers => two(Humbucker),
            Self::HumbuckersWithSplit => {
                let mut v = two(Humbucker);
                v.extend(two(SplitCoil));
                v
            }
            Self::HumbuckerTwoSingles => vec![
                p(SingleCoil, Neck),
                p(SingleCoil, NeckMiddle),
                p(SingleCoil, Middle),
                p(SplitCoil, MiddleBridge),
                p(Humbucker, Bridge),
            ],
            Self::HumbuckerSingleHumbucker => vec![
                p(Humbucker, Neck),
                p(SplitCoil, NeckMiddle),
                p(SingleCoil, Middle),
                p(SplitCoil, MiddleBridge),
                p(Humbucker, Bridge),
            ],
            Self::TwoP90 => two(P90),
            Self::TwoFiltertrons => two(Filtertron),
            Self::TwoMini => two(HumbuckerMini),
            Self::ActiveHumbuckers => two(HumbuckerActive),
            Self::OneHumbucker => vec![p(Humbucker, Bridge)],
            Self::TwoLipsticks => two(Lipstick),
            Self::TwoGoldFoils => two(GoldFoil),
            Self::ThreeSinglesPhase => {
                let mut v = five(SingleCoilHot);
                v.push(p(SingleCoilHot, NeckMiddle).with_phase_out(true));
                v.push(p(SingleCoilHot, MiddleBridge).with_phase_out(true));
                v
            }
            Self::Acoustic => vec![p(Piezo, Bridge)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_position_is_the_obvious_one() {
        let best = |layout, id: &str, out: bool| {
            let g = Guitar::new("Test", layout);
            let target = Pickup::from_id(id).unwrap().with_phase_out(out);
            g.voices[g.best_voice(target).unwrap()].id()
        };
        for (layout, target, out, expected) in [
            (
                Layout::TwoHumbuckers,
                "single-coil-bridge",
                false,
                "humbucker-bridge",
            ),
            (
                Layout::TwoHumbuckers,
                "single-coil-neck",
                false,
                "humbucker-neck",
            ),
            (
                Layout::ThreeSingles,
                "humbucker-bridge",
                false,
                "single-coil-bridge",
            ),
            (
                Layout::ThreeSingles,
                "single-coil-neck-middle",
                false,
                "single-coil-neck-middle",
            ),
            (
                Layout::HumbuckersWithSplit,
                "humbucker-bridge",
                false,
                "humbucker-bridge",
            ),
            (
                Layout::HumbuckersWithSplit,
                "single-coil-bridge",
                false,
                "split-coil-bridge",
            ),
            (
                Layout::OneHumbucker,
                "single-coil-neck",
                false,
                "humbucker-bridge",
            ),
            (
                Layout::ThreeSinglesPhase,
                "single-coil-neck-middle",
                true,
                "single-coil-hot-neck-middle-out-of-phase",
            ),
        ] {
            assert_eq!(
                best(layout, target, out),
                expected,
                "{layout:?} for {target}"
            );
        }
    }

    #[test]
    fn guitars_are_readable_files() {
        for layout in Layout::ALL {
            let mut g = Guitar::new("My \"old\" one", layout);
            g.knobs = Some(Knobs {
                volume_half_db: Some(-14.5),
                tone_off_db: None,
            });
            g.voices[0].measured = Some(Measured {
                level_db: -2.0,
                treble_db: -18.25,
            });
            let text = toml::to_string(&g).unwrap();
            assert_eq!(toml::from_str::<Guitar>(&text).unwrap(), g);
            let mut ids: Vec<_> = g.voices.iter().map(Voice::id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), g.voices.len());
        }
        let odd: Guitar = toml::from_str("name = \"x\"\n[[voice]]\npickup = \"nonsense\"").unwrap();
        assert_eq!(odd.voices[0].pickup(), Pickup::default());
        assert_eq!(odd.strings(), Tuning::standard());
    }

    #[test]
    fn the_guitar_test_gives_the_level_of_a_pickup() {
        let mut voice = Voice::new(Pickup::default());
        assert_eq!(voice.offset_db(), 0.0);
        let usual = gain_to_db(strum_volts(Pickup::default()));
        for (louder, offset) in [(2.5, 2.5), (-1.0, -1.0), (20.0, 6.0), (-20.0, -6.0)] {
            voice.measured = Some(Measured {
                level_db: usual + louder,
                treble_db: -18.0,
            });
            assert!((voice.offset_db() - offset).abs() < 1e-4);
        }
    }
}
