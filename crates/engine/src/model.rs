//! Model ids and the plain-data settings that describe one complete signal chain.
//!
//! Everything here is `Copy` and free of heap data, so a [`ChainSettings`] can cross
//! from the interface to the audio thread through a lock-free queue.

/// Declares an enum together with the stable text id and the display name of every variant.
macro_rules! id_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $id:literal, $label:literal;)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The id used in preset files.
            pub const fn id(self) -> &'static str {
                match self { $($name::$variant => $id),+ }
            }

            /// The name shown to people.
            pub const fn label(self) -> &'static str {
                match self { $($name::$variant => $label),+ }
            }

            pub fn from_id(id: &str) -> Option<Self> {
                match id { $($id => Some($name::$variant),)+ _ => None }
            }

            pub fn index(self) -> usize {
                Self::ALL.iter().position(|v| *v == self).unwrap_or(0)
            }

            pub fn from_index(index: usize) -> Self {
                Self::ALL[index.min(Self::ALL.len() - 1)]
            }
        }
    };
}

id_enum!(PickupType {
    SingleCoil = "single-coil", "Single coil";
    SingleCoilHot = "single-coil-hot", "Single coil, hot";
    SingleCoilStacked = "single-coil-stacked", "Single coil, stacked/noiseless";
    P90 = "p90", "P90";
    Humbucker = "humbucker", "Humbucker";
    HumbuckerHot = "humbucker-hot", "Humbucker, hot";
    HumbuckerActive = "humbucker-active", "Humbucker, active";
    HumbuckerMini = "humbucker-mini", "Mini humbucker";
    SplitCoil = "split-coil", "Split coil (coil tap)";
    Filtertron = "filtertron", "Filtertron type";
    Lipstick = "lipstick", "Lipstick tube";
    GoldFoil = "gold-foil", "Gold foil";
    Piezo = "piezo", "Piezo / acoustic";
});

id_enum!(PickupPosition {
    Neck = "neck", "Neck";
    NeckMiddle = "neck-middle", "Neck + middle";
    Middle = "middle", "Middle";
    MiddleBridge = "middle-bridge", "Middle + bridge";
    Both = "both", "Neck + bridge";
    Bridge = "bridge", "Bridge";
});

id_enum!(DriveModel {
    CleanBoost = "clean-boost", "Clean boost";
    TrebleBoost = "treble-boost", "Treble boost";
    GreenOverdrive = "green-overdrive", "Green overdrive";
    TransparentOverdrive = "transparent-overdrive", "Transparent overdrive";
    HardDistortion = "hard-distortion", "Hard distortion";
    RoundFuzz = "round-fuzz", "Round fuzz";
    BigFuzz = "big-fuzz", "Big fuzz";
    OctaveFuzz = "octave-fuzz", "Octave fuzz";
});

id_enum!(AmpModel {
    UsTweed = "us-tweed", "US tweed";
    UsClean = "us-clean", "US clean";
    UsLead = "us-lead", "US lead";
    UsHighGain = "us-high-gain", "US high gain";
    BritChime = "brit-chime", "Brit chime";
    BritPlexi = "brit-plexi", "Brit plexi";
    Brit800 = "brit-800", "Brit 800";
    BritLoudClean = "brit-loud-clean", "Brit loud clean";
    SolidStateClean = "solid-state-clean", "Solid state clean";
    Direct = "direct", "Direct to desk";
});

id_enum!(CabModel {
    Us1x12 = "1x12-us", "1x12 US";
    Us2x12 = "2x12-us", "2x12 US";
    Tweed4x10 = "4x10-tweed", "4x10 tweed";
    Blue2x12 = "2x12-blue", "2x12 blue";
    Green4x12 = "4x12-green", "4x12 green";
    V304x12 = "4x12-v30", "4x12 V30";
    Solid2x12 = "2x12-solid", "2x12 solid state";
    AcousticBody = "acoustic-body", "Acoustic body";
    None = "none", "No cabinet";
});

id_enum!(MicModel {
    DynamicCenter = "dynamic-center", "Dynamic, cap centre";
    DynamicEdge = "dynamic-edge", "Dynamic, cap edge";
    Ribbon = "ribbon", "Ribbon";
    Condenser = "condenser", "Condenser";
});

id_enum!(SustainMode {
    Natural = "natural", "Natural";
    Mix = "mix", "Mix";
    Harmonic = "harmonic", "Harmonic";
});

id_enum!(WahMode {
    Cocked = "cocked", "Cocked (fixed)";
    Auto = "auto", "Auto (follows picking)";
});

id_enum!(ModKind {
    Chorus = "chorus", "Chorus";
    Flanger = "flanger", "Flanger";
    Phaser = "phaser", "Phaser";
    Vibe = "vibe", "Vibe";
    Tremolo = "tremolo", "Tremolo";
    Vibrato = "vibrato", "Vibrato";
    Rotary = "rotary", "Rotary speaker";
});

id_enum!(DelayKind {
    Tape = "tape", "Tape";
    Analog = "analog", "Analog";
    Digital = "digital", "Digital";
});

id_enum!(ReverbKind {
    Spring = "spring", "Spring";
    Plate = "plate", "Plate";
    Room = "room", "Room";
    Hall = "hall", "Hall";
});

impl PickupPosition {
    /// Two pickups at once, the only case in which their phase matters.
    pub const fn is_combined(self) -> bool {
        matches!(self, Self::NeckMiddle | Self::MiddleBridge | Self::Both)
    }
}

/// A pickup as the player sees it: what it is and which selector position is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pickup {
    pub kind: PickupType,
    pub position: PickupPosition,
    /// The two pickups of a combined position work against each other.
    pub out_of_phase: bool,
}

impl Pickup {
    pub const fn new(kind: PickupType, position: PickupPosition) -> Self {
        Self {
            kind,
            position,
            out_of_phase: false,
        }
    }

    /// Sets the phase switch. A single pickup has no phase to be out of, so there it stays off.
    pub const fn with_phase_out(mut self, out: bool) -> Self {
        self.out_of_phase = out && self.position.is_combined();
        self
    }

    /// Parses `<type>-<position>`, for example `single-coil-hot-neck-middle`.
    pub fn from_id(id: &str) -> Option<Self> {
        // Types and positions both contain dashes ("neck-middle" ends in "middle"), so every
        // split is tried instead of guessing at one dash. At most one can match.
        id.match_indices('-').find_map(|(at, _)| {
            Some(Self::new(
                PickupType::from_id(&id[..at])?,
                PickupPosition::from_id(&id[at + 1..])?,
            ))
        })
    }

    pub fn id(self) -> String {
        format!("{}-{}", self.kind.id(), self.position.id())
    }

    pub fn label(self) -> String {
        let phase = if self.out_of_phase {
            ", out of phase"
        } else {
            ""
        };
        format!(
            "{}, {}{phase}",
            self.kind.label(),
            self.position.label().to_lowercase()
        )
    }
}

impl Default for Pickup {
    fn default() -> Self {
        Self::new(PickupType::Humbucker, PickupPosition::Bridge)
    }
}

/// Where the guitar signal comes from and what the preset expects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickupMatch {
    pub on: bool,
    pub source: Pickup,
    pub target: Pickup,
    /// How much louder the player's pickup is than its type usually is, see
    /// [`crate::pickup::strum_volts`]. The matching takes it off again.
    pub offset_db: f32,
}

/// Holds single notes, see [`crate::sustainer`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sustain {
    pub on: bool,
    pub mode: SustainMode,
    pub amount: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub on: bool,
    /// Relative to the engine reference: 0 dB is a 1 V peak at the amp input.
    pub threshold_db: f32,
    /// How long the gate stays open after the signal has fallen below the threshold.
    pub hold_ms: f32,
    /// How fast it closes after that. Short for riffs with dead stops.
    pub release_ms: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitch {
    pub on: bool,
    pub semitones: f32,
    pub mix: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comp {
    pub on: bool,
    pub sustain: f32,
    pub level_db: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wah {
    pub on: bool,
    pub mode: WahMode,
    pub freq_hz: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub on: bool,
    pub model: DriveModel,
    pub drive: f32,
    pub tone: f32,
    pub level: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Amp {
    pub on: bool,
    pub model: AmpModel,
    pub gain: f32,
    pub bass: f32,
    pub middle: f32,
    pub treble: f32,
    pub presence: f32,
    pub master: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cab {
    pub on: bool,
    pub model: CabModel,
    pub mic: MicModel,
    pub distance_cm: f32,
    /// Non-zero selects a user impulse response instead of the generated cabinet. The number
    /// changes with every loaded file so that a reload is noticed.
    pub user_ir: u32,
}

pub const EQ_BANDS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqBand {
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

impl EqBand {
    pub const FLAT: Self = Self {
        freq_hz: 1000.0,
        gain_db: 0.0,
        q: 0.8,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modulation {
    pub on: bool,
    pub kind: ModKind,
    pub rate_hz: f32,
    pub depth: f32,
    pub mix: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delay {
    pub on: bool,
    pub kind: DelayKind,
    pub time_ms: f32,
    pub feedback: f32,
    pub mix: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reverb {
    pub on: bool,
    pub kind: ReverbKind,
    pub decay_s: f32,
    pub mix: f32,
}

/// The volume knob of the guitar. It belongs to the player and not to the tone, so preset
/// files know nothing about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    /// Software knob between guitar and first pedal, 0 to 10. At 10 it does nothing.
    pub knob: f32,
    /// Peak volts of a hard strum of the player's guitar with its volume at full. With it, a
    /// fuzz can react to the knob on the guitar; 0 when it is unknown or not wanted.
    pub full_volts: f32,
}

/// One complete tone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChainSettings {
    pub pickup: PickupMatch,
    pub volume: Volume,
    /// Semitones by which the whole guitar is moved, for playing in another tuning than the
    /// one of the strings. Belongs to the player like `volume`. 0 is off.
    pub retune: f32,
    pub sustain: Sustain,
    pub gate: Gate,
    pub pitch: Pitch,
    pub comp: Comp,
    pub wah: Wah,
    pub drive: Drive,
    pub amp: Amp,
    pub cab: Cab,
    pub eq_on: bool,
    pub eq: [EqBand; EQ_BANDS],
    pub modulation: Modulation,
    pub delay: Delay,
    pub reverb: Reverb,
    /// Set by the preset author or the player.
    pub level_db: f32,
    /// Loudness correction measured per preset, see [`crate::loudness`].
    pub makeup_db: f32,
}

/// The longest delay time the engine allocates memory for.
pub const MAX_DELAY_MS: f32 = 2000.0;
pub const MAX_FEEDBACK: f32 = 0.95;

impl Default for ChainSettings {
    fn default() -> Self {
        Self {
            pickup: PickupMatch {
                on: true,
                source: Pickup::default(),
                target: Pickup::default(),
                offset_db: 0.0,
            },
            retune: 0.0,
            volume: Volume {
                knob: 10.0,
                full_volts: 0.0,
            },
            sustain: Sustain {
                on: false,
                mode: SustainMode::Natural,
                amount: 7.0,
            },
            gate: Gate {
                on: false,
                threshold_db: -62.0,
                hold_ms: 40.0,
                release_ms: 60.0,
            },
            pitch: Pitch {
                on: false,
                semitones: -12.0,
                mix: 1.0,
            },
            comp: Comp {
                on: false,
                sustain: 4.0,
                level_db: 0.0,
            },
            wah: Wah {
                on: false,
                mode: WahMode::Cocked,
                freq_hz: 900.0,
            },
            drive: Drive {
                on: false,
                model: DriveModel::GreenOverdrive,
                drive: 4.0,
                tone: 5.0,
                level: 6.0,
            },
            amp: Amp {
                on: true,
                model: AmpModel::UsClean,
                gain: 4.0,
                bass: 5.0,
                middle: 5.0,
                treble: 5.0,
                presence: 5.0,
                master: 5.0,
            },
            cab: Cab {
                on: true,
                model: CabModel::Us2x12,
                mic: MicModel::DynamicEdge,
                distance_cm: 5.0,
                user_ir: 0,
            },
            eq_on: false,
            eq: [EqBand::FLAT; EQ_BANDS],
            modulation: Modulation {
                on: false,
                kind: ModKind::Chorus,
                rate_hz: 0.8,
                depth: 4.0,
                mix: 0.4,
            },
            delay: Delay {
                on: false,
                kind: DelayKind::Tape,
                time_ms: 380.0,
                feedback: 0.25,
                mix: 0.2,
            },
            reverb: Reverb {
                on: false,
                kind: ReverbKind::Plate,
                decay_s: 1.6,
                mix: 0.15,
            },
            level_db: 0.0,
            makeup_db: 0.0,
        }
    }
}

/// The parts of the settings that cannot be changed on a running chain. When any of them
/// differs, a new chain is built off the audio thread and crossfaded in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Structure {
    pickup: PickupMatch,
    sustain: bool,
    retune: bool,
    gate: bool,
    pitch: bool,
    comp: bool,
    wah: Option<WahMode>,
    drive: Option<DriveModel>,
    amp: Option<AmpModel>,
    cab: Option<Cab>,
    eq: bool,
    modulation: Option<ModKind>,
    delay: Option<DelayKind>,
    reverb: Option<ReverbKind>,
}

impl ChainSettings {
    pub fn structure(&self) -> Structure {
        Structure {
            pickup: self.pickup,
            sustain: self.sustain.on,
            retune: self.retune != 0.0,
            gate: self.gate.on,
            pitch: self.pitch.on,
            comp: self.comp.on,
            wah: self.wah.on.then_some(self.wah.mode),
            drive: self.drive.on.then_some(self.drive.model),
            amp: self.amp.on.then_some(self.amp.model),
            cab: self.cab.on.then_some(self.cab),
            eq: self.eq_on,
            modulation: self.modulation.on.then_some(self.modulation.kind),
            delay: self.delay.on.then_some(self.delay.kind),
            reverb: self.reverb.on.then_some(self.reverb.kind),
        }
    }

    /// Forces every number into its legal range. Hosts and hand-edited state files can send
    /// anything, including NaN, and the filters behind these numbers must stay stable.
    pub fn sanitized(mut self) -> Self {
        fn fix(value: &mut f32, min: f32, max: f32, fallback: f32) {
            *value = if value.is_finite() {
                value.clamp(min, max)
            } else {
                fallback
            };
        }
        let knob = |v: &mut f32| fix(v, 0.0, 10.0, 5.0);

        fix(&mut self.pickup.offset_db, -12.0, 12.0, 0.0);
        fix(&mut self.volume.knob, 0.0, 10.0, 10.0);
        fix(&mut self.retune, -12.0, 12.0, 0.0);
        fix(&mut self.volume.full_volts, 0.0, 20.0, 0.0);
        knob(&mut self.sustain.amount);
        fix(&mut self.gate.threshold_db, -100.0, 0.0, -62.0);
        fix(&mut self.gate.hold_ms, 5.0, 500.0, 40.0);
        fix(&mut self.gate.release_ms, 5.0, 500.0, 60.0);
        fix(&mut self.pitch.semitones, -24.0, 24.0, 0.0);
        fix(&mut self.pitch.mix, 0.0, 1.0, 1.0);
        knob(&mut self.comp.sustain);
        fix(&mut self.comp.level_db, -24.0, 24.0, 0.0);
        fix(&mut self.wah.freq_hz, 200.0, 4000.0, 900.0);
        knob(&mut self.drive.drive);
        knob(&mut self.drive.tone);
        knob(&mut self.drive.level);
        for v in [
            &mut self.amp.gain,
            &mut self.amp.bass,
            &mut self.amp.middle,
            &mut self.amp.treble,
            &mut self.amp.presence,
            &mut self.amp.master,
        ] {
            knob(v);
        }
        fix(&mut self.cab.distance_cm, 0.0, 100.0, 5.0);
        for band in &mut self.eq {
            fix(&mut band.freq_hz, 20.0, 20_000.0, 1000.0);
            fix(&mut band.gain_db, -24.0, 24.0, 0.0);
            fix(&mut band.q, 0.1, 12.0, 0.8);
        }
        fix(&mut self.modulation.rate_hz, 0.01, 20.0, 0.8);
        knob(&mut self.modulation.depth);
        fix(&mut self.modulation.mix, 0.0, 1.0, 0.0);
        fix(&mut self.delay.time_ms, 1.0, MAX_DELAY_MS, 380.0);
        fix(&mut self.delay.feedback, 0.0, MAX_FEEDBACK, 0.0);
        fix(&mut self.delay.mix, 0.0, 1.0, 0.0);
        fix(&mut self.reverb.decay_s, 0.1, 20.0, 1.5);
        fix(&mut self.reverb.mix, 0.0, 1.0, 0.0);
        fix(&mut self.level_db, -60.0, 24.0, 0.0);
        fix(&mut self.makeup_db, -60.0, 60.0, 0.0);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pickup_id_round_trips() {
        for &kind in PickupType::ALL {
            for &position in PickupPosition::ALL {
                let pickup = Pickup::new(kind, position);
                assert_eq!(
                    Pickup::from_id(&pickup.id()),
                    Some(pickup),
                    "{}",
                    pickup.id()
                );
            }
        }
    }

    #[test]
    fn only_combined_positions_can_be_out_of_phase() {
        for &position in PickupPosition::ALL {
            let p = Pickup::new(PickupType::Humbucker, position).with_phase_out(true);
            assert_eq!(p.out_of_phase, position.is_combined());
        }
    }

    #[test]
    fn unknown_pickup_ids_are_refused() {
        for id in [
            "",
            "-",
            "humbucker",
            "humbucker-",
            "bridge",
            "humbucker-front",
            "é-neck",
        ] {
            assert_eq!(Pickup::from_id(id), None, "{id:?}");
        }
    }

    #[test]
    fn sanitizing_removes_non_finite_and_out_of_range_numbers() {
        let mut s = ChainSettings::default();
        s.amp.gain = f32::NAN;
        s.delay.feedback = 7.0;
        s.eq[2].q = f32::NEG_INFINITY;
        s.reverb.decay_s = -3.0;
        let s = s.sanitized();
        assert_eq!(s.amp.gain, 5.0);
        assert_eq!(s.delay.feedback, MAX_FEEDBACK);
        assert_eq!(s.eq[2].q, 0.8);
        assert_eq!(s.reverb.decay_s, 0.1);
    }

    #[test]
    fn a_knob_is_not_a_structural_change_but_a_model_is() {
        let a = ChainSettings::default();
        let mut b = a;
        b.amp.gain = 9.0;
        b.reverb.mix = 0.9;
        assert_eq!(a.structure(), b.structure());
        b.amp.model = AmpModel::Brit800;
        assert_ne!(a.structure(), b.structure());
    }
}
