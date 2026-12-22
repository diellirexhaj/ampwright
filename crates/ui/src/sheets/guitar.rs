use super::{Purpose, field};
use crate::theme::{self, SHEET_QUIET};
use crate::widgets::{heading, link, note, option, primary, rule, toggle};
use crate::{Host, Snapshot, Window};
use ampwright_engine::tuning::Tuning;
use ampwright_presets::slug;
use ampwright_session::{Guitar, Layout, Voice};
use egui::{RichText, Ui};

#[derive(Default)]
pub struct Form {
    adding: bool,
    name: String,
    layout: Option<Layout>,
    /// Name of the guitar the tuning text belongs to.
    tuning_of: Option<String>,
    tuning: String,
    gauge: String,
    confirm_removal: bool,
}

impl Window {
    pub(super) fn guitar(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        let first = self.session.read(|s| s.guitars.is_empty());
        if first && !self.forms.guitar.adding {
            note(
                ui,
                "Tell the amp which guitar you play. Every tone was made for a certain pickup; knowing yours, the amp corrects the difference as far as that is possible.",
            );
        }
        if !self.choose_guitar(ui, host) {
            return;
        }
        let guitar = self.session.read(|s| s.active_guitar().cloned());
        let Some(guitar) = guitar else {
            return;
        };
        let guitar = &guitar;
        rule(ui);
        heading(ui, "Pickup for this part");
        let index = shot.performance.current_index();
        let part = &shot.performance.current().part;
        note(
            ui,
            format!("On the record: {}", part.pickup().label().to_lowercase()),
        );
        let voice = self.session.read(|s| s.voice_for(index));
        self.pickups(ui, guitar, voice);
        let suggested = guitar.best_voice(part.pickup());
        for (i, v) in guitar.voices.iter().enumerate() {
            ui.horizontal(|ui| {
                if option(ui, &v.pickup().label(), voice == Some(i)).clicked() {
                    let choice = Some(i).filter(|i| suggested != Some(*i));
                    self.session.choose_voice(index, choice);
                    host.edited();
                }
                if suggested == Some(i) {
                    ui.label(
                        RichText::new("suggested")
                            .font(theme::text(12.5))
                            .color(SHEET_QUIET),
                    );
                }
            });
        }
        note(
            ui,
            "Set the selector on your guitar to the marked position. Matching corrects level and tone; it cannot make a single coil out of a humbucker.",
        );
        self.guitar_test(ui, shot);
        self.guitar_details(ui, guitar);
    }

    /// The list of guitars, or the form for a new one, in which case it returns false.
    pub(crate) fn choose_guitar(&mut self, ui: &mut Ui, host: &mut dyn Host) -> bool {
        let (guitars, current) = self.session.read(|s| (s.guitars.clone(), s.guitar));
        if guitars.is_empty() && !self.forms.guitar.adding {
            if primary(ui, "Add a guitar").clicked() {
                self.forms.guitar.adding = true;
            }
            ui.horizontal(|ui| {
                if link(ui, "Add from a file").clicked() {
                    self.ask_for_file(ui, Purpose::ImportGuitar, "");
                }
            });
            return false;
        }
        if self.forms.guitar.adding {
            self.new_guitar(ui);
            return false;
        }

        for (i, guitar) in guitars.iter().enumerate() {
            ui.push_id(i, |ui| {
                if option(ui, &guitar.name, current == Some(i)).clicked() {
                    self.session.choose_guitar(Some(i));
                    host.edited();
                }
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if link(ui, "Add a guitar").clicked() {
                self.forms.guitar = Form {
                    adding: true,
                    ..Form::default()
                };
            }
            if link(ui, "Add from a file").clicked() {
                self.ask_for_file(ui, Purpose::ImportGuitar, "");
            }
        });
        true
    }

    fn guitar_details(&mut self, ui: &mut Ui, guitar: &Guitar) {
        rule(ui);
        heading(ui, "This guitar");
        let form = &mut self.forms.guitar;
        if form.tuning_of.as_ref() != Some(&guitar.name) {
            form.tuning_of = Some(guitar.name.clone());
            form.tuning.clone_from(&guitar.tuning);
            form.gauge = guitar.string_gauge.clone().unwrap_or_default();
            form.confirm_removal = false;
        }
        let mut changed = None;
        let r = field(ui, "How it is tuned", &mut form.tuning, "E standard");
        match Tuning::parse(&form.tuning) {
            Some(_) if r.lost_focus() && form.tuning != guitar.tuning => {
                changed = Some(Guitar {
                    tuning: form.tuning.trim().to_owned(),
                    ..guitar.clone()
                });
            }
            Some(t) => note(ui, t.notes()),
            None => note(
                ui,
                "Write a name like \"Drop D\" or the notes from the lowest string up, like \"D A D G A D\".",
            ),
        }
        let r = field(ui, "Strings", &mut form.gauge, "10-46");
        if r.lost_focus() && form.gauge != guitar.string_gauge.clone().unwrap_or_default() {
            let gauge = form.gauge.trim();
            changed = Some(Guitar {
                string_gauge: (!gauge.is_empty()).then(|| gauge.to_owned()),
                ..guitar.clone()
            });
        }

        let pairs = guitar.voices.iter().map(Voice::pickup);
        let pairs: Vec<_> = pairs.filter(|p| p.position.is_combined()).collect();
        if !pairs.is_empty() {
            let mut phase = pairs.iter().any(|p| p.out_of_phase);
            let text = "It can switch two pickups out of phase";
            if toggle(ui, text, &mut phase) {
                let mut new = guitar.clone();
                new.voices.retain(|v| !v.pickup().out_of_phase);
                if phase {
                    let extra: Vec<Voice> = pairs
                        .iter()
                        .map(|p| Voice::new(p.with_phase_out(true)))
                        .collect();
                    new.voices.extend(extra);
                }
                changed = Some(new);
            }
        }
        if let Some(guitar) = changed {
            self.save_guitar(guitar);
        }

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if link(ui, "Export as a file").clicked() {
                self.ask_for_file(ui, Purpose::ExportGuitar, &slug(&guitar.name));
            }
            let form = &mut self.forms.guitar;
            if form.confirm_removal {
                if link(ui, "Really delete it").clicked() {
                    form.confirm_removal = false;
                    if let Err(e) = self.session.remove_guitar() {
                        self.forms.message = format!("Not deleted: {e}");
                    }
                } else if link(ui, "Keep it").clicked() {
                    form.confirm_removal = false;
                }
            } else if link(ui, "Delete this guitar").clicked() {
                form.confirm_removal = true;
            }
        });
    }

    fn save_guitar(&mut self, guitar: Guitar) {
        if let Err(e) = self.session.save_guitar(guitar) {
            self.forms.message = format!("The guitar could not be saved: {e}");
        }
    }

    fn new_guitar(&mut self, ui: &mut Ui) {
        let form = &mut self.forms.guitar;
        field(ui, "Name", &mut form.name, "Red one");
        heading(ui, "Pickups");
        // Side by side where there is room, so that nobody has to scroll to the end.
        let columns = if ui.available_width() > 500.0 { 2 } else { 1 };
        let rows = Layout::ALL.len().div_ceil(columns);
        ui.columns(columns, |columns| {
            for (ui, layouts) in columns.iter_mut().zip(Layout::ALL.chunks(rows)) {
                for layout in layouts {
                    if option(ui, layout.label(), form.layout == Some(*layout)).clicked() {
                        form.layout = Some(*layout);
                    }
                }
            }
        });
        let name = form.name.trim().to_owned();
        let taken = self
            .session
            .read(|s| s.guitars.iter().any(|g| slug(&g.name) == slug(&name)));
        if taken && !name.is_empty() {
            note(ui, "There is already a guitar with this name.");
        }
        let layout = self.forms.guitar.layout;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            let ready = !name.is_empty() && !taken && layout.is_some();
            let add = ui.add_enabled_ui(ready, |ui| primary(ui, "Add"));
            if add.inner.clicked()
                && let Some(layout) = layout
            {
                self.save_guitar(Guitar::new(&name, layout));
                self.forms.guitar = Form::default();
            }
            if link(ui, "Cancel").clicked() {
                self.forms.guitar = Form::default();
            }
        });
    }
}
