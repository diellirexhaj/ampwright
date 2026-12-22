use super::{Purpose, Sheet, field};
use crate::objects::{Control, Unit};
use crate::theme::{self, SHEET_QUIET};
use crate::view::made_for;
use crate::widgets::{heading, link, note, option, primary, rule, slider, toggle};
use crate::{Host, Snapshot, Window};
use ampwright_engine::model::SustainMode;
use ampwright_engine::tuning::Tuning;
use ampwright_presets::slug;
use ampwright_session::{Control as Volume, Guitar, Layout, Voice};
use egui::{RichText, Ui};

const AMOUNT: Control = Control {
    id: "amount",
    label: "Amount",
    min: 0.0,
    max: 10.0,
    log: false,
    unit: Unit::Plain,
    get: |s| s.sustain.amount,
    set: |s, value| s.sustain.amount = value,
};

const VOLUME: Control = Control {
    id: "guitar_volume",
    label: "Guitar volume",
    min: 0.0,
    max: 10.0,
    log: false,
    unit: Unit::Plain,
    get: |_| 10.0,
    set: |_, _| {},
};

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

impl Form {
    /// Takes the tuning from the guitar again, after it was changed elsewhere.
    pub(super) fn forget_tuning(&mut self) {
        self.tuning_of = None;
    }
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
        self.choose_guitar(ui, host);
        if self.forms.guitar.adding {
            return;
        }
        let guitar = self.session.read(|s| s.active_guitar().cloned());
        if let Some(guitar) = &guitar {
            if link(ui, "Tones for this guitar").clicked() {
                self.forms.library.for_my_guitar();
                self.sheet = Some(Sheet::Library);
            }
            self.pickup_choice(ui, shot, host, guitar);
        }
        rule(ui);
        self.sound_as(ui, shot);
        self.sustainer(ui, shot, host);
        self.guitar_volume(ui, shot, host);
        if let Some(guitar) = &guitar {
            self.guitar_test(ui, shot);
            self.guitar_details(ui, guitar);
        }
    }

    fn pickup_choice(
        &mut self,
        ui: &mut Ui,
        shot: &Snapshot,
        host: &mut dyn Host,
        guitar: &Guitar,
    ) {
        rule(ui);
        heading(ui, "Pickup for this part");
        let index = shot.performance.current_index();
        let part = &shot.performance.current().part;
        note(ui, made_for(&shot.performance.preset, part.pickup()));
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
    }

    fn sustainer(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        rule(ui);
        heading(ui, "Sustainer");
        let mut on = shot.sustains;
        if toggle(ui, "Hold single notes", &mut on) {
            self.session.switch_sustain();
        }
        note(
            ui,
            "Keeps a note ringing for as long as your finger stays on the string, like a pickup that drives the strings. One note at a time; let chords ring without it.",
        );
        let sustain = shot.performance.current().part.chain.sustain;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            for mode in SustainMode::ALL {
                if option(ui, mode.label(), sustain.mode == *mode).clicked() {
                    self.edit(shot, host, |s| s.sustain.mode = *mode);
                }
            }
        });
        note(
            ui,
            match sustain.mode {
                SustainMode::Natural => "The note itself keeps ringing.",
                SustainMode::Mix => "The note stays, and a harmonic joins in.",
                SustainMode::Harmonic => "The note slowly turns into one of its harmonics.",
            },
        );
        let width = ui.available_width();
        let turned = slider(
            ui,
            &AMOUNT,
            AMOUNT.label,
            "Sustainer amount",
            sustain.amount,
            width,
        );
        self.turn(shot, host, &AMOUNT, turned);
    }

    fn guitar_volume(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        rule(ui);
        heading(ui, "Volume knob");
        note(
            ui,
            "Turns the guitar down in front of all pedals, for a foot pedal or for automation. 10 changes nothing.",
        );
        let value = shot.adjust.get(Volume::GuitarVolume);
        let width = ui.available_width();
        let turned = slider(ui, &VOLUME, VOLUME.label, VOLUME.label, value, width);
        let new = if turned.reset {
            Some(VOLUME.max)
        } else {
            turned.value
        };
        if let Some(value) = new {
            host.set_control(Volume::GuitarVolume, value);
        }
        let mut follows = shot.prefs.fuzz_follows_guitar;
        if toggle(
            ui,
            "Fuzz cleans up with the guitar's volume knob",
            &mut follows,
        ) {
            self.session.save_prefs(|p| p.fuzz_follows_guitar = follows);
        }
        if shot.guitar.is_none() || !shot.calibrated {
            note(ui, "This needs a chosen guitar and a measured interface.");
        }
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
