//! How much of the guitar goes in: the scales of the meters, and the level that the player sets
//! by hand on top of the measured one.

use crate::objects::on_top;
use crate::widgets::{Scale, link, meter, note, slider};
use crate::{Host, Snapshot, Window};
use ampwright_engine::dsp::gain_to_db;
use ampwright_engine::model::Pickup;
use ampwright_engine::pickup::strum_volts;
use ampwright_session::Control;
use egui::{Sense, Ui, vec2};

/// What the interface delivers. Above the good range little is left for a harder chord, and
/// below it the noise of the interface comes close.
pub const FROM_INTERFACE: Scale = Scale {
    good: Some((-24.0, -4.0)),
    ..Scale::DIGITAL
};

/// What reaches the amp, 0 dB being 1 V. The amp takes any level; the good range is where hard
/// playing on this pickup makes a tone sound as it was meant.
pub fn into_amp(source: Option<Pickup>) -> Scale {
    let good = match source {
        Some(pickup) => {
            let hard = gain_to_db(strum_volts(pickup)) as f32;
            (hard - 8.0, hard + 3.0)
        }
        // From a quiet single coil to a hot humbucker.
        None => (-14.0, 4.0),
    };
    Scale {
        min: -50.0,
        max: 10.0,
        good: Some(good),
    }
}

impl Window {
    /// The slider. In a plugin it is a parameter of the host; the app remembers it for every
    /// interface.
    pub(crate) fn level_slider(
        &self,
        ui: &mut Ui,
        shot: &Snapshot,
        host: &mut dyn Host,
        label: &str,
        width: f32,
    ) {
        let control = on_top(Control::InputLevel);
        let value = shot.adjust.get(Control::InputLevel);
        let turned = slider(ui, &control, control.label, label, value, width);
        if turned.reset {
            host.set_control(Control::InputLevel, 0.0);
        } else if let Some(v) = turned.value {
            host.set_control(Control::InputLevel, (v * 2.0).round() / 2.0);
        }
    }

    /// Everything about the level on the page of the input.
    pub(crate) fn level_by_hand(&self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        let width = ui.available_width();
        self.level_slider(ui, shot, host, "Input level", width);
        ui.add_space(6.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
        let scale = into_amp(shot.source);
        meter(ui, rect, "Into the amp", scale, shot.meters.volts_db, None);
        note(
            ui,
            "Play as hard as you ever do: the peaks belong between the two marks. More makes the amp break up earlier, less keeps it clean for longer.",
        );
        if shot.adjust.get(Control::InputLevel) != 0.0 {
            let text = if shot.calibrated {
                "Back to the measured level"
            } else {
                "Back to 0 dB"
            };
            if link(ui, text).clicked() {
                host.set_control(Control::InputLevel, 0.0);
            }
        }
    }
}
