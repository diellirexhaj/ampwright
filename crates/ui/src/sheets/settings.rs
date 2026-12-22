use super::field;
use crate::theme::{self, INK, SHEET_QUIET};
use crate::widgets::{heading, link, note, option, primary, rule};
use crate::{AudioView, Host, Snapshot, Window};
use ampwright_session::{Action, Binding, Control};
use egui::{RichText, Ui, vec2};

#[derive(Default)]
pub struct Form {
    learning: Option<Action>,
    author: Option<String>,
}

const ACTIONS: [Action; 9] = [
    Action::Next,
    Action::Previous,
    Action::Bypass,
    Action::Tuner,
    Action::Sustain,
    Action::Control(Control::Volume),
    Action::Control(Control::GuitarVolume),
    Action::Control(Control::Gain),
    Action::Control(Control::DelayMix),
];

const KEYS: &[(&str, &str)] = &[
    ("Page Down", "next part"),
    ("Page Up", "previous part"),
    ("Escape", "back"),
    ("Space", "next part"),
    ("1 to 9", "that part of the song"),
    ("S", "sustainer"),
    ("T", "tuner"),
    ("B", "bypass"),
];

impl Window {
    pub(super) fn settings(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        if let Some(audio) = host.audio() {
            heading(ui, "Audio");
            self.devices(ui, shot, host, &audio);
            rule(ui);
        }
        self.foot_switches(ui, shot, host);
        rule(ui);

        heading(ui, "Keys");
        // The others belong to the DAW.
        let keys = if host.is_plugin() { &KEYS[..3] } else { KEYS };
        for (key, what) in keys {
            ui.horizontal(|ui| {
                cell(ui, 180.0, RichText::new(*key).color(INK));
                ui.label(*what);
            });
        }
        rule(ui);

        heading(ui, "Window");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            ui.label("Size");
            for scale in [0.8, 1.0, 1.25, 1.5, 2.0] {
                let text = format!("{:.0} %", scale * 100.0);
                if option(ui, &text, (shot.prefs.scale - scale).abs() < 0.01).clicked() {
                    self.session.save_prefs(|p| p.scale = scale);
                    host.set_scale(scale);
                }
            }
        });

        heading(ui, "Sharing");
        let author = self
            .forms
            .settings
            .author
            .get_or_insert_with(|| shot.prefs.author.clone().unwrap_or_default());
        let r = field(ui, "Your name on tones that you share", author, "");
        if r.lost_focus() {
            let name = author.trim().to_owned();
            self.session
                .save_prefs(|p| p.author = Some(name.clone()).filter(|n| !n.is_empty()));
        }

        if let Some(folder) = self.session.paths().root() {
            heading(ui, "Your files");
            note(ui, folder.display().to_string());
            if link(ui, "Copy the path").clicked() {
                ui.ctx().copy_text(folder.display().to_string());
            }
        }

        if !shot.notices.is_empty() {
            rule(ui);
            heading(ui, "What went wrong");
            for text in &shot.notices {
                note(ui, text.clone());
            }
            if link(ui, "Clear this list").clicked() {
                self.session.dismiss_notices();
            }
        }

        rule(ui);
        if link(ui, "Open the start page again").clicked() {
            self.start = Some(crate::StartStep::first(host));
        }
        heading(ui, "Ampwright");
        note(
            ui,
            format!(
                "Version {}. Free software under the MIT licence. The names of songs, players and gear describe what a tone is modelled on. Ampwright is not connected with any of them.",
                env!("CARGO_PKG_VERSION")
            ),
        );
    }

    pub(crate) fn devices(
        &mut self,
        ui: &mut Ui,
        shot: &Snapshot,
        host: &mut dyn Host,
        audio: &AudioView,
    ) {
        let mut prefs = shot.prefs.audio.clone();
        let before = prefs.clone();
        let input = pick(
            ui,
            "Input",
            &mut prefs.input,
            audio.inputs.iter().map(|i| &i.0),
        );
        if input != before.input {
            prefs.channel = 0;
        }
        let channels = audio
            .inputs
            .iter()
            .find(|i| Some(&i.0) == prefs.input.as_ref())
            .map_or(1, |i| i.1);
        if channels > 1 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                ui.label("The guitar is in input");
                for channel in 0..channels.min(8) {
                    let text = format!("{}", channel + 1);
                    if option(ui, &text, prefs.channel == channel).clicked() {
                        prefs.channel = channel;
                    }
                }
            });
        }
        pick(ui, "Output", &mut prefs.output, audio.outputs.iter());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            ui.label("Buffer");
            for (size, text) in [
                (None, "automatic"),
                (Some(64), "64"),
                (Some(128), "128"),
                (Some(256), "256"),
                (Some(512), "512"),
            ] {
                if option(ui, text, prefs.buffer == size).clicked() {
                    prefs.buffer = size;
                }
            }
        });
        if cfg!(windows) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                ui.label("Devices are for");
                for (share, text) in [(false, "Ampwright alone"), (true, "all programs")] {
                    if option(ui, text, prefs.share == share).clicked() {
                        prefs.share = share;
                    }
                }
            });
            note(
                ui,
                if prefs.share {
                    "You can play along with a video or another player. Windows passes shared sound on in larger steps, so the guitar comes later."
                } else {
                    "This is the fastest way. Other programs are silent on these devices while the amp is on. If one is already playing at the start, the device is shared."
                },
            );
        }
        pick(ui, "MIDI input", &mut prefs.midi, audio.midi_inputs.iter());
        if prefs != before {
            self.session.save_prefs(|p| p.audio = prefs.clone());
            if audio.running {
                host.start_audio(&prefs);
            }
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if audio.running {
                if link(ui, "Stop the audio").clicked() {
                    host.stop_audio();
                }
            } else if primary(ui, "Start the audio").clicked() {
                host.start_audio(&prefs);
            }
        });
        note(ui, audio.status.clone());
        if let Some(delay) = audio.delay {
            ui.label(
                RichText::new(format!(
                    "{:.0} ms from the string to the sound",
                    delay.total()
                ))
                .font(theme::medium(15.0))
                .color(INK),
            );
            note(ui, delay.text());
            match audio.gaps {
                0 => {}
                1 => note(ui, "The sound broke off once."),
                n => note(ui, format!("The sound broke off {n} times.")),
            }
        }
        if let Some(hint) = audio.hint {
            ui.label(hint.text());
        }
        let chosen = prefs.input.as_ref();
        if chosen.is_some_and(|i| audio.microphones.contains(i)) {
            ui.label("This input is a microphone and not made for a guitar. With loudspeakers it will howl, so turn them down before you start.");
        } else if !audio.running {
            note(
                ui,
                "Use headphones, or turn the speakers down before you start.",
            );
        }
    }

    fn foot_switches(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        heading(ui, "Foot switches and controllers");
        note(
            ui,
            if host.is_plugin() {
                "Send MIDI to this track. Press Learn and then the switch. Without a setting of its own, note and controller messages do nothing; the part can also be automated."
            } else {
                "Press Learn and then the switch. Program change 1, 2, 3 picks the parts without any setting."
            },
        );
        if let Some(action) = self.forms.settings.learning
            && let Some(trigger) = shot.last_midi
        {
            self.session.save_prefs(|p| {
                p.bindings
                    .retain(|b| b.action != action && b.source != trigger.source);
                p.bindings.push(Binding {
                    source: trigger.source,
                    action,
                });
            });
            self.forms.settings.learning = None;
        }
        for action in ACTIONS {
            let bound = shot.prefs.bindings.iter().find(|b| b.action == action);
            let learning = self.forms.settings.learning == Some(action);
            ui.push_id(action.label(), |ui| {
                ui.horizontal(|ui| {
                    cell(ui, 130.0, RichText::new(action.label()).color(INK));
                    let text = match (learning, bound) {
                        (true, _) => "press the switch now".into(),
                        (_, Some(b)) => b.source.label(),
                        _ => "not set".into(),
                    };
                    let text = RichText::new(text)
                        .font(theme::text(13.0))
                        .color(SHEET_QUIET);
                    cell(ui, 140.0, text);
                    if learning {
                        if link(ui, "Cancel").clicked() {
                            self.forms.settings.learning = None;
                        }
                        return;
                    }
                    if link(ui, "Learn").clicked() {
                        self.session.forget_midi();
                        self.forms.settings.learning = Some(action);
                    }
                    if bound.is_some() && link(ui, "Remove").clicked() {
                        self.session
                            .save_prefs(|p| p.bindings.retain(|b| b.action != action));
                    }
                });
            });
        }
    }
}

/// Text in a column: `add_sized` would put it in the middle.
fn cell(ui: &mut Ui, width: f32, text: RichText) -> egui::Response {
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(vec2(width, 28.0), layout, |ui| {
        ui.set_min_width(width);
        ui.label(text)
    })
    .inner
}

/// A list of devices with "system default" in front.
fn pick<'a>(
    ui: &mut Ui,
    name: &str,
    chosen: &mut Option<String>,
    options: impl Iterator<Item = &'a String>,
) -> Option<String> {
    ui.horizontal(|ui| {
        let label = cell(ui, 90.0, name.into());
        let none = match name {
            "Input" => "not chosen yet",
            "Output" => "system default",
            _ => "none",
        };
        let text = chosen.clone().unwrap_or_else(|| none.into());
        let combo = egui::ComboBox::from_id_salt(name)
            .width(300.0)
            .truncate()
            .selected_text(text)
            .show_ui(ui, |ui| {
                ui.selectable_value(chosen, None, none);
                for option in options {
                    ui.selectable_value(chosen, Some(option.clone()), option);
                }
            });
        combo.response.labelled_by(label.id);
    });
    chosen.clone()
}
