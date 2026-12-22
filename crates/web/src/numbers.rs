//! Settings of a chain as a flat list of numbers, which is what crosses the border to
//! JavaScript. The names are written into the data file of the website, so the page never
//! counts positions by hand.

use ampwright_engine::model::*;

/// One value that can be written as a number.
pub trait Slot {
    fn get(&self) -> f32;
    fn set(&mut self, value: f32);
}

impl Slot for f32 {
    fn get(&self) -> f32 {
        *self
    }

    fn set(&mut self, value: f32) {
        *self = value;
    }
}

impl Slot for bool {
    fn get(&self) -> f32 {
        f32::from(*self)
    }

    fn set(&mut self, value: f32) {
        *self = value > 0.5;
    }
}

macro_rules! choices {
    ($($name:ident)+) => {$(
        impl Slot for $name {
            fn get(&self) -> f32 {
                self.index() as f32
            }

            fn set(&mut self, value: f32) {
                *self = Self::from_index(value.max(0.0) as usize);
            }
        }
    )+};
}

choices!(PickupType PickupPosition DriveModel AmpModel CabModel MicModel SustainMode WahMode ModKind DelayKind ReverbKind);

/// Visits every setting in a fixed order. A file with the player's own impulse response does
/// not exist on the website, so that number is left out.
fn walk(s: &mut ChainSettings, visit: &mut dyn FnMut(&str, &mut dyn Slot)) {
    macro_rules! visit {
        ($($field:ident).+) => {
            visit(&stringify!($($field).+).replace(' ', ""), &mut s.$($field).+)
        };
    }
    visit!(pickup.on);
    visit!(pickup.source.kind);
    visit!(pickup.source.position);
    visit!(pickup.source.out_of_phase);
    visit!(pickup.target.kind);
    visit!(pickup.target.position);
    visit!(pickup.target.out_of_phase);
    visit!(volume.knob);
    visit!(volume.full_volts);
    visit!(retune);
    visit!(sustain.on);
    visit!(sustain.mode);
    visit!(sustain.amount);
    visit!(gate.on);
    visit!(gate.threshold_db);
    visit!(gate.hold_ms);
    visit!(gate.release_ms);
    visit!(pitch.on);
    visit!(pitch.semitones);
    visit!(pitch.mix);
    visit!(comp.on);
    visit!(comp.sustain);
    visit!(comp.level_db);
    visit!(wah.on);
    visit!(wah.mode);
    visit!(wah.freq_hz);
    visit!(drive.on);
    visit!(drive.model);
    visit!(drive.drive);
    visit!(drive.tone);
    visit!(drive.level);
    visit!(amp.on);
    visit!(amp.model);
    visit!(amp.gain);
    visit!(amp.bass);
    visit!(amp.middle);
    visit!(amp.treble);
    visit!(amp.presence);
    visit!(amp.master);
    visit!(cab.on);
    visit!(cab.model);
    visit!(cab.mic);
    visit!(cab.distance_cm);
    visit!(eq_on);
    for (i, band) in s.eq.iter_mut().enumerate() {
        visit(&format!("eq.{i}.freq_hz"), &mut band.freq_hz);
        visit(&format!("eq.{i}.gain_db"), &mut band.gain_db);
        visit(&format!("eq.{i}.q"), &mut band.q);
    }
    visit!(modulation.on);
    visit!(modulation.kind);
    visit!(modulation.rate_hz);
    visit!(modulation.depth);
    visit!(modulation.mix);
    visit!(delay.on);
    visit!(delay.kind);
    visit!(delay.time_ms);
    visit!(delay.feedback);
    visit!(delay.mix);
    visit!(reverb.on);
    visit!(reverb.kind);
    visit!(reverb.decay_s);
    visit!(reverb.mix);
    visit!(level_db);
    visit!(makeup_db);
}

/// How many numbers there are.
pub const COUNT: usize = 75;

/// The names in the order of the numbers.
pub fn names() -> Vec<String> {
    let mut out = Vec::with_capacity(COUNT);
    walk(&mut ChainSettings::default(), &mut |name, _| {
        out.push(name.to_owned())
    });
    out
}

pub fn write(settings: &ChainSettings) -> [f32; COUNT] {
    let mut out = [0.0; COUNT];
    let mut at = 0;
    walk(&mut settings.clone(), &mut |_, slot| {
        out[at] = slot.get();
        at += 1;
    });
    out
}

/// The numbers come from a web page, so nothing about them can be relied on.
pub fn read(numbers: &[f32; COUNT]) -> ChainSettings {
    let mut settings = ChainSettings::default();
    let mut at = 0;
    walk(&mut settings, &mut |_, slot| {
        slot.set(numbers[at]);
        at += 1;
    });
    settings.sanitized()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_as_many_names_as_numbers() {
        let names = names();
        assert_eq!(names.len(), COUNT);
        assert_eq!(names[2], "pickup.source.position");
        assert_eq!(names[COUNT - 1], "makeup_db");
    }

    #[test]
    fn settings_survive_the_border() {
        let mut s = ChainSettings::default();
        s.pickup.target = Pickup::new(PickupType::P90, PickupPosition::Both).with_phase_out(true);
        s.drive.on = true;
        s.drive.model = DriveModel::OctaveFuzz;
        s.amp.gain = 8.25;
        s.cab.model = CabModel::V304x12;
        s.eq[3].gain_db = -4.5;
        s.reverb.kind = ReverbKind::Hall;
        assert_eq!(read(&write(&s)), s);
    }

    #[test]
    fn nonsense_becomes_something_legal() {
        for bad in [f32::NAN, f32::INFINITY, -1e30, 1e30] {
            let s = read(&[bad; COUNT]);
            assert_eq!(s, s.sanitized(), "{bad}");
        }
    }
}
