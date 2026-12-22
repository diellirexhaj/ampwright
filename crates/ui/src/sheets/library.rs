use super::{Purpose, Sheet};
use crate::theme::{self, ACCENT, INK, SHEET_QUIET, SHEET_SUNKEN};
use crate::widgets::{self, link, note, option};
use crate::{Host, Snapshot, Window};
use ampwright_presets::{Origin, Preset, find};
use egui::{Align2, CornerRadius, Role, ScrollArea, Sense, Ui, WidgetInfo, vec2};
use std::sync::Arc;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Shelf {
    #[default]
    Everything,
    Songs,
    Tones,
    Mine,
}

#[derive(Default)]
pub struct Form {
    query: String,
    shelf: Shelf,
    /// The list for this query, so that it is not searched in every frame.
    found: Vec<Arc<Preset>>,
    found_for: Option<(String, Shelf, usize)>,
    was_open: bool,
}

const ROW: f32 = 46.0;

impl Window {
    pub(super) fn library(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        let form = &mut self.forms.library;
        let edit = egui::TextEdit::singleline(&mut form.query)
            .hint_text("Song, artist or tone")
            .desired_width(f32::INFINITY)
            .margin(vec2(10.0, 9.0));
        let search = ui.add(edit);
        search.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::SearchInput, true, "Search the library");
            info.current_text_value = Some(form.query.clone());
            info
        });
        widgets::focus_ring(ui, &search, search.rect);
        if !std::mem::replace(&mut form.was_open, true) {
            search.request_focus();
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            for (shelf, name) in [
                (Shelf::Everything, "Everything"),
                (Shelf::Songs, "Songs"),
                (Shelf::Tones, "General tones"),
                (Shelf::Mine, "Mine"),
            ] {
                if option(ui, name, form.shelf == shelf).clicked() {
                    form.shelf = shelf;
                }
            }
        });

        let count = self.session.read(|s| s.library.presets.len());
        let wanted = (form.query.clone(), form.shelf, count);
        if form.found_for.as_ref() != Some(&wanted) {
            form.found = self.session.read(|s| find(&s.library.presets, &form.query));
            let shelf = form.shelf;
            form.found.retain(|p| match shelf {
                Shelf::Everything => true,
                Shelf::Songs => p.origin == Origin::Song,
                Shelf::Tones => matches!(p.origin, Origin::Style | Origin::Community),
                Shelf::Mine => p.origin == Origin::User,
            });
            form.found_for = Some(wanted);
        }
        let text = match form.found.len() {
            0 if form.shelf == Shelf::Mine => {
                "Nothing here yet. Change a tone and save it from its label, or drop a file on the window.".into()
            }
            0 => "Nothing found. Try the artist, or a part of the title.".into(),
            1 => "1 entry".into(),
            n => format!("{n} entries"),
        };
        note(ui, text);

        let footer = 44.0;
        let height = ui.available_height() - footer;
        let current = &shot.performance.preset.key;
        let mut chosen = None;
        ScrollArea::vertical()
            .max_height(height)
            .auto_shrink(false)
            .show_rows(
                ui,
                ROW - ui.spacing().item_spacing.y,
                form.found.len(),
                |ui, rows| {
                    for preset in &form.found[rows] {
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(
                                ui.available_width() - 12.0,
                                ROW - ui.spacing().item_spacing.y,
                            ),
                            Sense::click(),
                        );
                        let is_open = preset.key == *current;
                        let byline = preset.byline();
                        response.widget_info(|| {
                            let text = format!("{}, {byline}", preset.title);
                            WidgetInfo::selected(Role::ListItem, true, is_open, text)
                        });
                        if response.hovered() || is_open {
                            let ground = rect.expand2(vec2(8.0, 3.0));
                            ui.painter()
                                .rect_filled(ground, CornerRadius::same(2), SHEET_SUNKEN);
                        }
                        let title = if is_open { INK } else { ACCENT };
                        let painter = ui.painter().with_clip_rect(rect.expand(6.0));
                        painter.text(
                            rect.left_top(),
                            Align2::LEFT_TOP,
                            &preset.title,
                            theme::medium(14.5),
                            title,
                        );
                        painter.text(
                            rect.left_bottom(),
                            Align2::LEFT_BOTTOM,
                            byline,
                            theme::text(12.5),
                            SHEET_QUIET,
                        );
                        let parts = match preset.parts.len() {
                            1 => "1 part".to_owned(),
                            n => format!("{n} parts"),
                        };
                        painter.text(
                            rect.right_center(),
                            Align2::RIGHT_CENTER,
                            parts,
                            theme::text(12.5),
                            SHEET_QUIET,
                        );
                        widgets::focus_ring(ui, &response, rect.expand2(vec2(8.0, 3.0)));
                        if response.clicked() {
                            chosen = Some(preset.clone());
                        }
                    }
                },
            );
        if let Some(preset) = chosen {
            self.session.open(&preset, None);
            host.edited();
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            if link(ui, "Add a file").clicked() {
                self.ask_for_file(ui, Purpose::ImportTones, "");
            }
            if link(ui, "Save the current tone").clicked() {
                self.sheet = Some(Sheet::Tone);
            }
        });
    }
}
