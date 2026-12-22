//! What stands in the gallery: every pedal, amp and effect with its controls.

use ampwright_engine::model::*;

/// Objects in the order of the signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Object {
    Gate,
    Pitch,
    Comp,
    Wah,
    Drive,
    Amp,
    Cab,
    Eq,
    Modulation,
    Delay,
    Reverb,
}

/// A number that can be turned.
#[derive(Clone, Copy)]
pub struct Control {
    /// Field name of the engine, also used in the picture list.
    pub id: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    /// Equal turns multiply instead of add, for times and frequencies.
    pub log: bool,
    pub unit: Unit,
    pub get: fn(&ChainSettings) -> f32,
    pub set: fn(&mut ChainSettings, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Plain,
    Decibel,
    Hertz,
    Milliseconds,
    Seconds,
    Percent,
    Semitones,
    Centimetres,
}

impl Control {
    /// The name where the place next to its neighbours says the rest.
    pub fn short(&self) -> &'static str {
        match self.id.split_once('_') {
            Some(("freq", _)) => self.label.trim_end_matches(" frequency"),
            Some(("q", _)) => "Width (Q)",
            _ => self.label,
        }
    }

    pub fn text(&self, value: f32) -> String {
        match self.unit {
            Unit::Plain => format!("{value:.1}"),
            Unit::Decibel => format!("{value:+.1} dB").replace("+0.0", "0.0"),
            Unit::Hertz if value >= 1000.0 => format!("{:.2} kHz", value / 1000.0),
            Unit::Hertz if value >= 20.0 => format!("{value:.0} Hz"),
            Unit::Hertz => format!("{value:.2} Hz"),
            Unit::Milliseconds => format!("{value:.0} ms"),
            Unit::Seconds => format!("{value:.2} s"),
            Unit::Percent => format!("{:.0} %", value * 100.0),
            Unit::Semitones => format!("{value:+.0} st").replace("+0 ", "0 "),
            Unit::Centimetres => format!("{value:.0} cm"),
        }
    }

    /// Position of a value on the dial, 0 to 1.
    pub fn position(&self, value: f32) -> f32 {
        let t = if self.log {
            (value.max(1e-6) / self.min).ln() / (self.max / self.min).ln()
        } else {
            (value - self.min) / (self.max - self.min)
        };
        t.clamp(0.0, 1.0)
    }

    pub fn value(&self, position: f32) -> f32 {
        let t = position.clamp(0.0, 1.0);
        let v = if self.log {
            self.min * (self.max / self.min).powf(t)
        } else {
            self.min + (self.max - self.min) * t
        };
        if self.unit == Unit::Semitones {
            v.round()
        } else {
            v
        }
    }

    /// Step of the arrow keys, as a part of the dial.
    pub fn step(&self) -> f32 {
        match self.unit {
            Unit::Semitones | Unit::Centimetres => 1.0 / (self.max - self.min),
            Unit::Decibel => 0.5 / (self.max - self.min),
            _ => 0.02,
        }
    }
}

/// A control on top of the tone, for a slider. Its value is with the host.
pub fn on_top(control: ampwright_session::Control) -> Control {
    let (min, max) = control.range();
    Control {
        id: control.id(),
        label: control.label(),
        min,
        max,
        log: false,
        unit: Unit::Decibel,
        get: |_| 0.0,
        set: |_, _| {},
    }
}

macro_rules! control {
    ($id:literal, $label:literal, $min:literal..$max:literal, $unit:ident, $log:literal, $($path:tt)+) => {
        Control {
            id: $id,
            label: $label,
            min: $min,
            max: $max,
            log: $log,
            unit: Unit::$unit,
            get: |s| s.$($path)+,
            set: |s, v| s.$($path)+ = v,
        }
    };
}

const GATE: &[Control] = &[control!(
    "threshold_db",
    "Threshold",
    -90.0..-20.0,
    Decibel,
    false,
    gate.threshold_db
)];
const GATE_FINE: &[Control] = &[
    control!(
        "hold_ms",
        "Hold",
        5.0..500.0,
        Milliseconds,
        true,
        gate.hold_ms
    ),
    control!(
        "release_ms",
        "Release",
        5.0..500.0,
        Milliseconds,
        true,
        gate.release_ms
    ),
];
const PITCH: &[Control] = &[
    control!(
        "semitones",
        "Shift",
        -24.0..24.0,
        Semitones,
        false,
        pitch.semitones
    ),
    control!("mix", "Mix", 0.0..1.0, Percent, false, pitch.mix),
];
const COMP: &[Control] = &[
    control!("sustain", "Sustain", 0.0..10.0, Plain, false, comp.sustain),
    control!(
        "level_db",
        "Level",
        -12.0..12.0,
        Decibel,
        false,
        comp.level_db
    ),
];
const WAH: &[Control] = &[control!(
    "freq_hz",
    "Frequency",
    300.0..2500.0,
    Hertz,
    true,
    wah.freq_hz
)];
const DRIVE: &[Control] = &[
    control!("drive", "Drive", 0.0..10.0, Plain, false, drive.drive),
    control!("tone", "Tone", 0.0..10.0, Plain, false, drive.tone),
    control!("level", "Level", 0.0..10.0, Plain, false, drive.level),
];
const AMP: &[Control] = &[
    control!("gain", "Gain", 0.0..10.0, Plain, false, amp.gain),
    control!("bass", "Bass", 0.0..10.0, Plain, false, amp.bass),
    control!("middle", "Middle", 0.0..10.0, Plain, false, amp.middle),
    control!("treble", "Treble", 0.0..10.0, Plain, false, amp.treble),
    control!(
        "presence",
        "Presence",
        0.0..10.0,
        Plain,
        false,
        amp.presence
    ),
    control!("master", "Master", 0.0..10.0, Plain, false, amp.master),
];
const CAB_FINE: &[Control] = &[control!(
    "distance_cm",
    "Distance",
    0.0..60.0,
    Centimetres,
    false,
    cab.distance_cm
)];
const EQ: &[Control] = &[
    control!(
        "gain_1",
        "Band 1",
        -12.0..12.0,
        Decibel,
        false,
        eq[0].gain_db
    ),
    control!(
        "gain_2",
        "Band 2",
        -12.0..12.0,
        Decibel,
        false,
        eq[1].gain_db
    ),
    control!(
        "gain_3",
        "Band 3",
        -12.0..12.0,
        Decibel,
        false,
        eq[2].gain_db
    ),
    control!(
        "gain_4",
        "Band 4",
        -12.0..12.0,
        Decibel,
        false,
        eq[3].gain_db
    ),
    control!(
        "gain_5",
        "Band 5",
        -12.0..12.0,
        Decibel,
        false,
        eq[4].gain_db
    ),
];
const EQ_FINE: &[Control] = &[
    control!(
        "freq_1",
        "Band 1 frequency",
        40.0..12000.0,
        Hertz,
        true,
        eq[0].freq_hz
    ),
    control!(
        "freq_2",
        "Band 2 frequency",
        40.0..12000.0,
        Hertz,
        true,
        eq[1].freq_hz
    ),
    control!(
        "freq_3",
        "Band 3 frequency",
        40.0..12000.0,
        Hertz,
        true,
        eq[2].freq_hz
    ),
    control!(
        "freq_4",
        "Band 4 frequency",
        40.0..12000.0,
        Hertz,
        true,
        eq[3].freq_hz
    ),
    control!(
        "freq_5",
        "Band 5 frequency",
        40.0..12000.0,
        Hertz,
        true,
        eq[4].freq_hz
    ),
    control!("q_1", "Band 1 width (Q)", 0.3..6.0, Plain, true, eq[0].q),
    control!("q_2", "Band 2 width (Q)", 0.3..6.0, Plain, true, eq[1].q),
    control!("q_3", "Band 3 width (Q)", 0.3..6.0, Plain, true, eq[2].q),
    control!("q_4", "Band 4 width (Q)", 0.3..6.0, Plain, true, eq[3].q),
    control!("q_5", "Band 5 width (Q)", 0.3..6.0, Plain, true, eq[4].q),
];
const MODULATION: &[Control] = &[
    control!(
        "rate_hz",
        "Rate",
        0.05..12.0,
        Hertz,
        true,
        modulation.rate_hz
    ),
    control!("depth", "Depth", 0.0..10.0, Plain, false, modulation.depth),
    control!("mix", "Mix", 0.0..1.0, Percent, false, modulation.mix),
];
const DELAY: &[Control] = &[
    control!(
        "time_ms",
        "Time",
        20.0..2000.0,
        Milliseconds,
        true,
        delay.time_ms
    ),
    control!(
        "feedback",
        "Feedback",
        0.0..0.95,
        Percent,
        false,
        delay.feedback
    ),
    control!("mix", "Mix", 0.0..1.0, Percent, false, delay.mix),
];
const REVERB: &[Control] = &[
    control!("decay_s", "Decay", 0.2..12.0, Seconds, true, reverb.decay_s),
    control!("mix", "Mix", 0.0..1.0, Percent, false, reverb.mix),
];

/// The loudness of the whole part, shown with the tone and not on an object.
pub const LEVEL: Control = control!(
    "level_db",
    "Part level",
    -24.0..12.0,
    Decibel,
    false,
    level_db
);

/// A choice between kinds of the same object.
pub struct Choice {
    pub title: &'static str,
    pub options: Vec<&'static str>,
    pub current: usize,
    pub set: fn(&mut ChainSettings, usize),
}

macro_rules! choice {
    ($title:literal, $type:ident, $s:ident, $($path:tt)+) => {
        Choice {
            title: $title,
            options: $type::ALL.iter().map(|m| m.label()).collect(),
            current: $s.$($path)+.index(),
            set: |s, i| s.$($path)+ = $type::from_index(i),
        }
    };
}

impl Object {
    pub const ALL: [Self; 11] = [
        Self::Gate,
        Self::Pitch,
        Self::Comp,
        Self::Wah,
        Self::Drive,
        Self::Amp,
        Self::Cab,
        Self::Eq,
        Self::Modulation,
        Self::Delay,
        Self::Reverb,
    ];

    /// What it is, in one or two words.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Gate => "Gate",
            Self::Pitch => "Pitch",
            Self::Comp => "Compressor",
            Self::Wah => "Wah",
            Self::Drive => "Drive pedal",
            Self::Amp => "Amp",
            Self::Cab => "Cabinet",
            Self::Eq => "Equaliser",
            Self::Modulation => "Modulation",
            Self::Delay => "Delay",
            Self::Reverb => "Reverb",
        }
    }

    /// The name of the model that is chosen, or what it is if there is only one.
    pub fn name(self, s: &ChainSettings) -> &'static str {
        match self {
            Self::Drive => s.drive.model.label(),
            Self::Amp => s.amp.model.label(),
            Self::Cab => s.cab.model.label(),
            Self::Modulation => s.modulation.kind.label(),
            Self::Delay => s.delay.kind.label(),
            Self::Reverb => s.reverb.kind.label(),
            _ => self.kind(),
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Self::Gate => "Closes when you stop playing, so hum and hiss stay quiet between notes.",
            Self::Pitch => {
                "Moves the pitch, mixed with the direct sound. An octave down with a full mix turns the guitar into a bass."
            }
            Self::Comp => "Evens out the picking and lets notes ring longer.",
            Self::Wah => "A narrow peak that is parked at one frequency or follows your picking.",
            Self::Drive => "Distorts or boosts the signal before the amp.",
            Self::Amp => "Preamp, tone controls and power amp.",
            Self::Cab => "Speakers in their box, picked up by a microphone.",
            Self::Eq => "Five bands after the cabinet, like at the mixing desk.",
            Self::Modulation => "Movement in the sound.",
            Self::Delay => "Echoes.",
            Self::Reverb => "The room around the amp.",
        }
    }

    /// Name of its picture.
    pub fn picture(self, s: &ChainSettings) -> String {
        match self {
            Self::Gate => "gate/gate".into(),
            Self::Pitch => "pitch/pitch".into(),
            Self::Comp => "comp/comp".into(),
            Self::Wah => "wah/wah".into(),
            Self::Drive => format!("drive/{}", s.drive.model.id()),
            Self::Amp => format!("amp/{}", s.amp.model.id()),
            Self::Cab => format!("cab/{}", s.cab.model.id()),
            Self::Eq => "eq/eq".into(),
            Self::Modulation => format!("mod/{}", s.modulation.kind.id()),
            Self::Delay => format!("delay/{}", s.delay.kind.id()),
            Self::Reverb => format!("reverb/{}", s.reverb.kind.id()),
        }
    }

    pub fn is_on(self, s: &ChainSettings) -> bool {
        match self {
            Self::Gate => s.gate.on,
            Self::Pitch => s.pitch.on,
            Self::Comp => s.comp.on,
            Self::Wah => s.wah.on,
            Self::Drive => s.drive.on,
            Self::Amp => s.amp.on,
            Self::Cab => s.cab.on,
            Self::Eq => s.eq_on,
            Self::Modulation => s.modulation.on,
            Self::Delay => s.delay.on,
            Self::Reverb => s.reverb.on,
        }
    }

    pub fn set_on(self, s: &mut ChainSettings, on: bool) {
        match self {
            Self::Gate => s.gate.on = on,
            Self::Pitch => s.pitch.on = on,
            Self::Comp => s.comp.on = on,
            Self::Wah => s.wah.on = on,
            Self::Drive => s.drive.on = on,
            Self::Amp => s.amp.on = on,
            Self::Cab => s.cab.on = on,
            Self::Eq => s.eq_on = on,
            Self::Modulation => s.modulation.on = on,
            Self::Delay => s.delay.on = on,
            Self::Reverb => s.reverb.on = on,
        }
    }

    /// The knobs on the object.
    pub fn controls(self) -> &'static [Control] {
        match self {
            Self::Gate => GATE,
            Self::Pitch => PITCH,
            Self::Comp => COMP,
            Self::Wah => WAH,
            Self::Drive => DRIVE,
            Self::Amp => AMP,
            Self::Cab => &[],
            Self::Eq => EQ,
            Self::Modulation => MODULATION,
            Self::Delay => DELAY,
            Self::Reverb => REVERB,
        }
    }

    /// Settings that are rarely needed and have no knob.
    pub fn fine(self) -> &'static [Control] {
        match self {
            Self::Gate => GATE_FINE,
            Self::Cab => CAB_FINE,
            Self::Eq => EQ_FINE,
            _ => &[],
        }
    }

    pub fn choices(self, s: &ChainSettings) -> Vec<Choice> {
        match self {
            Self::Wah => vec![choice!("Mode", WahMode, s, wah.mode)],
            Self::Drive => vec![choice!("Pedal", DriveModel, s, drive.model)],
            Self::Amp => vec![choice!("Amp", AmpModel, s, amp.model)],
            Self::Cab => vec![
                choice!("Cabinet", CabModel, s, cab.model),
                choice!("Microphone", MicModel, s, cab.mic),
            ],
            Self::Modulation => vec![choice!("Effect", ModKind, s, modulation.kind)],
            Self::Delay => vec![choice!("Type", DelayKind, s, delay.kind)],
            Self::Reverb => vec![choice!("Type", ReverbKind, s, reverb.kind)],
            _ => Vec::new(),
        }
    }

    pub fn is_pedal(self) -> bool {
        !matches!(self, Self::Amp | Self::Cab)
    }
}

/// Picture of a microphone. The two places of the dynamic one share a picture.
pub fn mic_picture(mic: MicModel) -> &'static str {
    match mic {
        MicModel::DynamicCenter | MicModel::DynamicEdge => "mic/dynamic",
        MicModel::Ribbon => "mic/ribbon",
        MicModel::Condenser => "mic/condenser",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dials_go_both_ways() {
        let s = ChainSettings::default();
        for object in Object::ALL {
            for c in object.controls().iter().chain(object.fine()) {
                for t in [0.0, 0.25, 0.5, 1.0] {
                    let back = c.position(c.value(t));
                    assert!((back - t).abs() < 0.02, "{:?} {}: {t} {back}", object, c.id);
                }
                let mut changed = s;
                (c.set)(&mut changed, c.value(0.3));
                assert_eq!((c.get)(&changed), c.value(0.3), "{:?} {}", object, c.id);
                // The engine must not clamp what the dial offers.
                (c.set)(&mut changed, c.max);
                assert_eq!((c.get)(&changed.sanitized()), c.max);
                (c.set)(&mut changed, c.min);
                assert_eq!((c.get)(&changed.sanitized()), c.min);
            }
        }
    }

    #[test]
    fn choices_change_the_model() {
        for object in Object::ALL {
            let mut s = ChainSettings::default();
            for n in 0..object.choices(&s).len() {
                let last = object.choices(&s)[n].options.len() - 1;
                (object.choices(&s)[n].set)(&mut s, last);
                assert_eq!(object.choices(&s)[n].current, last);
            }
        }
    }

    #[test]
    fn values_read_well() {
        let text = |c: &Control, v| c.text(v);
        assert_eq!(text(&GATE[0], -62.0), "-62.0 dB");
        assert_eq!(text(&COMP[1], 0.0), "0.0 dB");
        assert_eq!(text(&EQ_FINE[0], 1500.0), "1.50 kHz");
        assert_eq!(text(&PITCH[0], -12.0), "-12 st");
        assert_eq!(text(&DELAY[2], 0.2), "20 %");
    }
}
