use crate::theme::{self, ACCENT, INK, SHEET_QUIET};
use crate::widgets::{heading, link, note, option, rule};
use crate::{Snapshot, Window};
use egui::{RichText, Ui};

impl Window {
    pub(super) fn order(&mut self, ui: &mut Ui, shot: &Snapshot) {
        let p = &shot.performance;
        note(
            ui,
            "This is how the song is stepped through with Page Down, a foot switch or a click. Leave out what somebody else plays, and repeat what comes back.",
        );
        ui.add_space(6.0);
        let mut changed: Option<Vec<usize>> = None;
        for (step, index) in p.sequence.iter().enumerate() {
            let part = &p.parts[*index].part;
            ui.push_id(step, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}", step + 1))
                            .font(theme::text(13.0))
                            .color(SHEET_QUIET),
                    );
                    if option(ui, &part.name, step == p.step).clicked() {
                        self.session.go_to(step);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(22.0);
                    ui.spacing_mut().item_spacing.x = 16.0;
                    let action = |ui: &mut Ui, enabled: bool, text: &str, say: &str| {
                        let r = ui.add_enabled_ui(enabled, |ui| {
                            let text = RichText::new(text).font(theme::text(12.5)).color(ACCENT);
                            ui.add(egui::Button::new(text).frame(false).small())
                        });
                        let name = format!("{say}: {}", part.name);
                        r.inner.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name)
                        });
                        crate::widgets::focus_ring(ui, &r.inner, r.inner.rect.expand(2.0));
                        r.inner.clicked()
                    };
                    let last = p.sequence.len() - 1;
                    if action(ui, step > 0, "Earlier", "Move earlier") {
                        let mut s = p.sequence.clone();
                        s.swap(step, step - 1);
                        changed = Some(s);
                    }
                    if action(ui, step < last, "Later", "Move later") {
                        let mut s = p.sequence.clone();
                        s.swap(step, step + 1);
                        changed = Some(s);
                    }
                    if action(ui, true, "Repeat at the end", "Repeat at the end") {
                        let mut s = p.sequence.clone();
                        s.push(*index);
                        changed = Some(s);
                    }
                    if action(ui, last > 0, "Leave out", "Leave out") {
                        let mut s = p.sequence.clone();
                        s.remove(step);
                        changed = Some(s);
                    }
                });
                ui.add_space(6.0);
            });
        }
        let missing: Vec<usize> = (0..p.parts.len())
            .filter(|i| !p.sequence.contains(i))
            .collect();
        if !missing.is_empty() {
            rule(ui);
            heading(ui, "Left out");
            for index in missing {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&p.parts[index].part.name).color(INK));
                    ui.push_id(index, |ui| {
                        if link(ui, "Add at the end").clicked() {
                            let mut s = p.sequence.clone();
                            s.push(index);
                            changed = Some(s);
                        }
                    });
                });
            }
        }
        if !p.sequence.iter().copied().eq(0..p.parts.len()) {
            rule(ui);
            if link(ui, "Back to the usual order").clicked() {
                changed = Some((0..p.parts.len()).collect());
            }
        }
        if let Some(sequence) = changed {
            self.session.set_sequence(sequence);
        }
    }
}
