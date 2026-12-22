use super::{Purpose, field};
use crate::objects::LEVEL;
use crate::theme::{self, INK};
use crate::widgets::{self, heading, link, note, option, primary, rule, slider, toggle};
use crate::{Host, Snapshot, Window};
use ampwright_presets::{License, Origin, slug};
use ampwright_session::{SaveTone, Session};
use egui::{RichText, Ui};

pub struct Form {
    save: SaveTone,
    author: String,
    description: String,
}

impl Form {
    pub fn new(session: &Session) -> Self {
        Self {
            save: SaveTone::default(),
            author: session.read(|s| s.prefs.author.clone()).unwrap_or_default(),
            description: String::new(),
        }
    }
}

impl Window {
    pub(super) fn about(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        let p = &shot.performance;
        let index = p.current_index();
        let part = &p.current().part;
        ui.label(
            RichText::new(format!("{}: {}", p.preset.title, part.name))
                .font(theme::medium(15.0))
                .color(INK),
        );
        if let Some(player) = &part.player {
            note(ui, player.clone());
        }
        if let Some(about) = p.preset.tone.as_ref().and_then(|t| t.description.as_ref()) {
            ui.label(about);
        }
        if !p.preset.guitars.is_empty() {
            let kinds: Vec<&str> = p.preset.guitars.iter().map(|g| g.label()).collect();
            note(
                ui,
                format!("Made for this kind of guitar: {}", kinds.join(", ")),
            );
        }
        if let Some(gear) = &part.gear {
            heading(ui, "The gear");
            ui.label(gear);
        }
        if let Some(tips) = &part.tips {
            heading(ui, "Playing it");
            ui.label(tips);
        }
        heading(ui, "How sure this is");
        let general = p.preset.origin == Origin::Style;
        ui.label(if p.preset.key == super::recording::TRIAL {
            "The app compared many settings with the recording. How it sounds with your guitar, only you can hear."
        } else if general {
            "A general tone. It was not made after a record."
        } else {
            part.confidence.explanation()
        });
        if p.preset.origin == Origin::Song {
            note(
                ui,
                "The settings were built from published information about the gear and checked by measurement. They were not compared with the record by ear.",
            );
        } else if general {
            note(ui, "The settings were checked by measurement, not by ear.");
        }
        if !part.sources.is_empty() {
            heading(ui, "Sources");
            for source in &part.sources {
                if source.starts_with("https://") || source.starts_with("http://") {
                    let short = source.split("://").nth(1).unwrap_or(source);
                    let short = short.trim_start_matches("www.");
                    let short = match short.char_indices().nth(48) {
                        Some((end, _)) => format!("{}…", &short[..end]),
                        None => short.to_owned(),
                    };
                    let r = ui.hyperlink_to(short, source);
                    widgets::focus_ring(ui, &r, r.rect.expand(2.0));
                } else {
                    ui.label(source);
                }
            }
        }

        heading(ui, "Level of this part");
        let width = ui.available_width();
        let turned = slider(
            ui,
            &LEVEL,
            "Part level",
            "Part level",
            part.chain.level_db,
            width,
        );
        self.turn(shot, host, &LEVEL, turned);
        if p.is_edited(index) {
            note(ui, "You have changed this part.");
            if link(ui, "Back to the original").clicked() {
                self.session.revert(index);
                host.edited();
            }
        }

        rule(ui);
        heading(ui, "Save as my tone");
        let form = &mut self.forms.tone;
        field(ui, "Name", &mut form.save.name, "My rhythm tone");
        field(
            ui,
            "Made by (if you want to share it)",
            &mut form.author,
            "",
        );
        field(ui, "What it is good for", &mut form.description, "");
        if p.parts.len() > 1 {
            toggle(
                ui,
                "Save all parts of the song together",
                &mut form.save.all_parts,
            );
        }
        ui.horizontal(|ui| {
            ui.label("Licence for sharing");
            for license in License::ALL {
                if option(ui, license.id(), form.save.license == license).clicked() {
                    form.save.license = license;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            let ready = !self.forms.tone.save.name.trim().is_empty();
            if ui
                .add_enabled_ui(ready, |ui| primary(ui, "Save"))
                .inner
                .clicked()
            {
                let form = &self.forms.tone;
                let save = SaveTone {
                    author: Some(form.author.trim().to_owned()).filter(|a| !a.is_empty()),
                    description: Some(form.description.trim().to_owned()),
                    ..form.save.clone()
                };
                self.forms.message = match self.session.save_tone(save) {
                    Ok(_) => "Saved. You find it in the library under Mine.".into(),
                    Err(e) => format!("Not saved: {e}"),
                };
            }
            if link(ui, "Export this part as a file").clicked() {
                let name = slug(&format!("{} {}", p.preset.title, part.name));
                self.ask_for_file(ui, Purpose::ExportTone, &name);
            }
        });
        note(
            ui,
            "A tone is one small text file. Anybody can open it in their library or send it in for the collection.",
        );
    }
}
