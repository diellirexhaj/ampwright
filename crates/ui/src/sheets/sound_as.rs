//! Playing in another tuning than the one the strings are in: what the app does and what is
//! left to the player.

use super::tuner::{TUNINGS, named};
use super::{Sheet, field};
use crate::theme::{self, INK};
use crate::widgets::{heading, link, note, option};
use crate::{Snapshot, Window};
use ampwright_engine::tuning::Tuning;
use ampwright_session::{Guitar, Retuning, SoundAs};
use egui::{RichText, Role, Ui, WidgetInfo};

#[derive(Default)]
pub struct Form {
    notes: String,
}

/// "Drop C, 2 semitones down", or `None` when the app moves nothing.
pub(crate) fn moved(r: &Retuning) -> Option<String> {
    let (steps, way) = match r.shift {
        0 => return None,
        s if s < 0 => (-s, "down"),
        s => (s, "up"),
    };
    let plural = if steps == 1 { "" } else { "s" };
    Some(format!("{}, {steps} semitone{plural} {way}", r.wanted.name))
}

/// The tuning that the strings themselves must have for the chosen sound. `None` when nothing
/// was chosen and they simply should be tuned like the song.
pub(crate) fn needed_strings(shot: &Snapshot) -> Option<Tuning> {
    if shot.prefs.sound_as == SoundAs::Guitar {
        return None;
    }
    Some(match &shot.retuning {
        Some(r) if r.wanted.strings.len() == shot.strings.strings.len() => {
            let back = |s: &u8| (*s as i32 - r.shift) as u8;
            named(r.wanted.strings.iter().map(back).collect())
        }
        _ => shot.strings.clone(),
    })
}

impl Window {
    pub(super) fn sound_as(&mut self, ui: &mut Ui, shot: &Snapshot) {
        heading(ui, "Sound as");
        let chosen = &shot.prefs.sound_as;
        let mut new = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            for (text, value) in [
                ("As the strings are", SoundAs::Guitar),
                ("As in the song", SoundAs::Song),
            ] {
                if option(ui, text, *chosen == value).clicked() {
                    new = Some(value);
                }
            }
            let current = match chosen {
                SoundAs::Tuning(name) => name.as_str(),
                _ => "another tuning",
            };
            let combo = egui::ComboBox::from_id_salt("sound as")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for name in TUNINGS {
                        let count = Tuning::parse(name).map_or(0, |t| t.strings.len());
                        // Nashville needs other strings, not another pitch.
                        if count != shot.strings.strings.len() || *name == "Nashville" {
                            continue;
                        }
                        if ui.selectable_label(current == *name, *name).clicked() {
                            new = Some(SoundAs::Tuning((*name).into()));
                        }
                    }
                });
            combo
                .response
                .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, "Sound as another one"));
        });
        let form = &mut self.forms.sound_as;
        let hint = "C G C F A D";
        let r = field(
            ui,
            "Any notes, from the low string up",
            &mut form.notes,
            hint,
        );
        let notes = form.notes.trim();
        if Tuning::parse(notes).is_some() {
            // The click that ends the typing may already have chosen something else.
            if new.is_none() && r.lost_focus() && *chosen != SoundAs::Tuning(notes.into()) {
                new = Some(SoundAs::Tuning(notes.into()));
            }
        } else if !notes.is_empty() {
            note(
                ui,
                format!("Write one note for every string, like \"{hint}\"."),
            );
        }
        if let Some(new) = new {
            if !matches!(new, SoundAs::Tuning(_)) {
                form.notes.clear();
            }
            self.session.save_prefs(|p| p.sound_as = new.clone());
        }

        let p = &shot.performance;
        let song = p.preset.tuning_of(&p.current().part).0;
        let song_known = song.as_deref().and_then(Tuning::parse).is_some();
        match (&shot.retuning, chosen) {
            (Some(r), _) => self.retuning(ui, shot, r),
            (None, SoundAs::Guitar) => {}
            (None, SoundAs::Song) if !song_known => note(
                ui,
                "The tuning of this song is not known, so the strings sound as they are.",
            ),
            (None, SoundAs::Song) => {
                note(ui, "Your strings already are in the tuning of the song.")
            }
            (None, SoundAs::Tuning(_)) => note(ui, "Your strings already are in this tuning."),
        }
        note(
            ui,
            "Single notes and power chords stay clean, full chords can warble a little.",
        );
    }

    fn retuning(&mut self, ui: &mut Ui, shot: &Snapshot, r: &Retuning) {
        if let Some(text) = moved(r) {
            ui.label(RichText::new(format!("Sounds as {text}.")).color(INK));
        }
        let Some(by_hand) = &r.by_hand else {
            return;
        };
        ui.label(RichText::new(by_hand).font(theme::medium(14.0)).color(INK));
        let Some(needed) = needed_strings(shot).filter(|t| t.strings != shot.strings.strings)
        else {
            return;
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            if !self.tunes_for_this() && link(ui, "Open the tuner for this").clicked() {
                self.tune_for_this();
            }
            // From then on the app knows that nothing is left to do.
            let understood = Tuning::parse(&needed.name).is_some_and(|t| t == needed);
            if understood
                && shot.guitar.is_some()
                && link(ui, &format!("Done, my strings are in {}", needed.name)).clicked()
            {
                self.strings_are_in(&needed);
            }
        });
    }

    fn strings_are_in(&mut self, tuning: &Tuning) {
        let guitar = self.session.read(|s| s.active_guitar().cloned());
        if let Some(guitar) = guitar {
            let result = self.session.save_guitar(Guitar {
                tuning: tuning.name.clone(),
                ..guitar
            });
            if let Err(e) = result {
                self.forms.message = e.to_string();
            }
            self.forms.guitar.forget_tuning();
        }
    }

    fn tunes_for_this(&self) -> bool {
        self.sheet == Some(Sheet::Tuner) && self.forms.tuner.is_automatic()
    }

    /// Opens the tuner with the notes that the strings must have, not the ones that will sound.
    pub(crate) fn tune_for_this(&mut self) {
        self.forms.tuner.automatic();
        self.sheet = Some(Sheet::Tuner);
    }
}
