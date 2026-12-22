//! Controls that lie on top of the tone: they stay where they are when the part changes. The
//! plugin offers them to the host for automation, the app can map them to MIDI controllers.

use ampwright_engine::dsp::db_to_gain;
use ampwright_engine::model::ChainSettings;

macro_rules! controls {
    ($($variant:ident = $id:literal, $label:literal, $unit:literal, $min:literal, $max:literal, $default:literal;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Control { $($variant),+ }

        impl Control {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub const COUNT: usize = Self::ALL.len();

            pub const fn id(self) -> &'static str {
                match self { $(Self::$variant => $id),+ }
            }

            pub const fn label(self) -> &'static str {
                match self { $(Self::$variant => $label),+ }
            }

            pub const fn unit(self) -> &'static str {
                match self { $(Self::$variant => $unit),+ }
            }

            /// Smallest and largest value.
            pub const fn range(self) -> (f32, f32) {
                match self { $(Self::$variant => ($min, $max)),+ }
            }

            pub const fn default_value(self) -> f32 {
                match self { $(Self::$variant => $default),+ }
            }
        }
    };
}

controls! {
    Volume = "volume", "Output volume", " dB", -40.0, 12.0, 0.0;
    Gain = "gain", "Amp gain offset", "", -10.0, 10.0, 0.0;
    Bass = "bass", "Bass offset", "", -10.0, 10.0, 0.0;
    Middle = "middle", "Middle offset", "", -10.0, 10.0, 0.0;
    Treble = "treble", "Treble offset", "", -10.0, 10.0, 0.0;
    Presence = "presence", "Presence offset", "", -10.0, 10.0, 0.0;
    Master = "master", "Master offset", "", -10.0, 10.0, 0.0;
    Drive = "drive", "Pedal drive offset", "", -10.0, 10.0, 0.0;
    DriveTone = "drive_tone", "Pedal tone offset", "", -10.0, 10.0, 0.0;
    DriveLevel = "drive_level", "Pedal level offset", "", -10.0, 10.0, 0.0;
    DelayMix = "delay_mix", "Delay mix offset", "", -1.0, 1.0, 0.0;
    ReverbMix = "reverb_mix", "Reverb mix offset", "", -1.0, 1.0, 0.0;
    GuitarVolume = "guitar_volume", "Guitar volume", "", 0.0, 10.0, 10.0;
    InputLevel = "input_level", "Input level", " dB", -24.0, 24.0, 0.0;
}

impl Control {
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.id() == id)
    }
}

/// One value per [`Control`], plus the bypass switch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adjust {
    values: [f32; Control::COUNT],
    pub bypass: bool,
}

impl Default for Adjust {
    fn default() -> Self {
        let mut values = [0.0; Control::COUNT];
        for control in Control::ALL {
            values[*control as usize] = control.default_value();
        }
        Self {
            values,
            bypass: false,
        }
    }
}

impl Adjust {
    pub fn get(&self, control: Control) -> f32 {
        self.values[control as usize]
    }

    pub fn set(&mut self, control: Control, value: f32) {
        let (min, max) = control.range();
        if value.is_finite() {
            self.values[control as usize] = value.clamp(min, max);
        }
    }

    /// How much of the guitar goes in, on top of the measured level of the interface.
    pub fn input_gain(&self) -> f32 {
        db_to_gain(self.get(Control::InputLevel) as f64) as f32
    }

    /// The tone as it is played. Values that leave their range are clamped by the engine.
    pub fn apply(&self, tone: &ChainSettings) -> ChainSettings {
        let mut s = *tone;
        let get = |c| self.get(c);
        s.level_db += get(Control::Volume);
        s.amp.gain += get(Control::Gain);
        s.amp.bass += get(Control::Bass);
        s.amp.middle += get(Control::Middle);
        s.amp.treble += get(Control::Treble);
        s.amp.presence += get(Control::Presence);
        s.amp.master += get(Control::Master);
        s.drive.drive += get(Control::Drive);
        s.drive.tone += get(Control::DriveTone);
        s.drive.level += get(Control::DriveLevel);
        s.delay.mix += get(Control::DelayMix);
        s.reverb.mix += get(Control::ReverbMix);
        s.volume.knob = get(Control::GuitarVolume);
        // The guitar at full volume arrives louder as well, and is still at full volume.
        s.volume.full_volts *= self.input_gain();
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_adjustments_change_nothing() {
        let tone = ChainSettings::default();
        assert_eq!(Adjust::default().apply(&tone), tone);
    }

    #[test]
    fn values_stay_in_range_and_ids_are_unique() {
        let mut a = Adjust::default();
        a.set(Control::Gain, 1e9);
        assert_eq!(a.get(Control::Gain), 10.0);
        a.set(Control::Gain, f32::NAN);
        assert_eq!(a.get(Control::Gain), 10.0);
        for c in Control::ALL {
            assert_eq!(Control::from_id(c.id()), Some(*c));
            let (min, max) = c.range();
            assert!((min..=max).contains(&c.default_value()));
        }
    }
}
