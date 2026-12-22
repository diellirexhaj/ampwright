//! How loud the player listens, next to the output. It colours what comes out, so it can be
//! seen for as long as it does.

use crate::objects::{Control, Unit};
use crate::theme::{self, ACCENT, INK};
use crate::widgets::{heading, note, slider, toggle, word};
use crate::{Host, Snapshot, Window};
use ampwright_session::Prefs;
use egui::{Align2, Id, Popup, PopupCloseBehavior, Pos2, Ui};

const LEVEL: Control = Control {
    id: "listening_level",
    label: "How loud you play it",
    min: 0.0,
    max: 10.0,
    log: false,
    unit: Unit::Plain,
    get: |_| 10.0,
    set: |_, _| {},
};

/// Whether the output is changed by it.
pub(crate) fn is_active(prefs: &Prefs) -> bool {
    prefs.listening_on && prefs.listening_level < LEVEL.max
}

impl Window {
    /// The word that says how it is set, and what opens when one clicks it.
    pub(crate) fn listening(
        &mut self,
        ui: &mut Ui,
        shot: &Snapshot,
        host: &dyn Host,
        at: Pos2,
        anchor: Align2,
    ) {
        let level = shot.prefs.listening_level;
        let (text, color) = if is_active(&shot.prefs) {
            (format!("Listening level {level:.1}"), INK)
        } else if level < LEVEL.max {
            ("Listening level off".into(), ACCENT)
        } else {
            ("Listening level".into(), ACCENT)
        };
        let id = Id::unique("listening level");
        let word = word(ui, id, at, anchor, &text, theme::medium(12.0), color, &text);
        Popup::from_toggle_button_response(&word)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .accessible_name("Listening level")
            .width(300.0)
            // Clear of the meter and the volume.
            .gap(if anchor == Align2::RIGHT_CENTER { 36.0 } else { 6.0 })
            .show(|ui| {
                heading(ui, "Listening level");
                note(
                    ui,
                    "The ear loses bass and a little treble when it is quiet. Set how loud you play, and the amp puts back what is missing. 10 is as loud as in a rehearsal room and changes nothing.",
                );
                let width = ui.available_width() - 6.0;
                let turned = slider(ui, &LEVEL, LEVEL.label, LEVEL.label, level, width);
                let new = if turned.reset {
                    Some(LEVEL.max)
                } else {
                    turned.value.map(|v| (v * 10.0).round() / 10.0)
                };
                if let Some(new) = new.filter(|v| *v != level) {
                    self.session.save_prefs(|p| p.listening_level = new);
                }
                ui.add_space(4.0);
                let mut on = shot.prefs.listening_on;
                if toggle(ui, "On. Switch it off for recording", &mut on) {
                    self.session.save_prefs(|p| p.listening_on = on);
                }
                if host.is_plugin() {
                    note(
                        ui,
                        "A bounce in real time takes this along. One that runs faster leaves it out.",
                    );
                }
            });
    }
}
