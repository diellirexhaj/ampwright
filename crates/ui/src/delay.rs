//! The time from the string to the sound, in words.

/// Where the time goes, in milliseconds and as far as the devices know.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Delay {
    /// Until the input has a whole block and hands it over.
    pub input: f32,
    /// In the amp itself.
    pub amp: f32,
    /// Until the output plays it, with everything that waits on the way.
    pub output: f32,
}

impl Delay {
    pub fn total(&self) -> f32 {
        self.input + self.amp + self.output
    }

    /// Two sentences for the settings.
    pub fn text(&self) -> String {
        // Sound needs a millisecond for 34 cm.
        let metres = self.total() * 0.343;
        format!(
            "Input {:.1} ms, amp {:.1} ms, output {:.1} ms. It is as if you stood {metres:.0} m away from a real amp. The converters of the interface add a little that no program can see.",
            self.input, self.amp, self.output
        )
    }
}

/// Something that would make the delay shorter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    /// The player lets other programs use the devices as well.
    Share,
    /// Another program was using a device at the start.
    InUse,
    /// The driver or the system does not let a program have the device alone.
    Refused,
    /// Bluetooth.
    Wireless,
    /// The player has chosen a large buffer.
    Buffer,
}

impl Hint {
    pub fn text(self) -> &'static str {
        match self {
            Self::Share => {
                "It can be much faster: choose \"Ampwright alone\". Other programs are then silent on these devices while the amp is on."
            }
            Self::InUse => {
                "It can be much faster: another program was using a device when the audio started, so Ampwright shares it. Close that program, then stop the audio here and start it again."
            }
            Self::Refused => {
                "Windows does not let Ampwright have a device alone, which would be faster. In the sound settings of Windows, open the device, then its advanced settings, and allow applications to take exclusive control."
            }
            Self::Wireless => {
                "This output is wireless, which adds a long delay that no program can avoid. Plug in headphones or speakers with a cable."
            }
            Self::Buffer => {
                "A smaller buffer is faster. With \"automatic\", Ampwright starts with the smallest one and takes a larger one only when the sound breaks off."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_add_up() {
        let delay = Delay {
            input: 3.0,
            amp: 0.4,
            output: 1.6,
        };
        assert_eq!(delay.total(), 5.0);
        assert!(delay.text().contains("stood 2 m away"));
    }
}
