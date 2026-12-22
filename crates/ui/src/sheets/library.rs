//! The library: a search, four ways to narrow the list down, and the list.

use super::{Purpose, Sheet};
use crate::theme::{self, ACCENT, INK, LINE, SHEET_QUIET, SHEET_SUNKEN};
use crate::view::capital;
use crate::widgets::{self, link, note, option};
use crate::{Host, Snapshot, Window};
use ampwright_presets::{Filter, Fit, Genre, GuitarKind, Hit, Index, Origin, Preset, Sound};
use ampwright_session::{Guitar, Session, Voice};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, CornerRadius, CursorIcon, EventFilter, FontId, Id, Key, Layout, Rect, Response,
    Role, ScrollArea, Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Shelf {
    #[default]
    Everything,
    Songs,
    Tones,
    Mine,
}

impl Shelf {
    fn holds(self, preset: &Preset) -> bool {
        match self {
            Self::Everything => true,
            Self::Songs => preset.origin == Origin::Song,
            Self::Tones => matches!(preset.origin, Origin::Style | Origin::Community),
            Self::Mine => preset.origin == Origin::User,
        }
    }
}

/// What the list can be narrowed down by.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Facet {
    Band,
    Style,
    Guitar,
    Sound,
}

impl Facet {
    const ALL: [Self; 4] = [Self::Band, Self::Style, Self::Guitar, Self::Sound];

    fn name(self) -> &'static str {
        match self {
            Self::Band => "Band",
            Self::Style => "Style",
            Self::Guitar => "Guitar",
            Self::Sound => "Sound",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Played {
    /// On the guitar that the player has chosen.
    Mine,
    Kind(GuitarKind),
}

/// What is wanted from the library.
#[derive(Clone, Default, PartialEq)]
struct Wish {
    query: String,
    shelf: Shelf,
    band: Option<String>,
    style: Option<Genre>,
    guitar: Option<Played>,
    sound: Option<Sound>,
}

impl Wish {
    fn is_narrowed(&self) -> bool {
        self.band.is_some() || self.style.is_some() || self.guitar.is_some() || self.sound.is_some()
    }

    fn clear(&mut self, facet: Facet) {
        match facet {
            Facet::Band => self.band = None,
            Facet::Style => self.style = None,
            Facet::Guitar => self.guitar = None,
            Facet::Sound => self.sound = None,
        }
    }

    fn filter(&self, mine: Option<&Fit>) -> Filter {
        Filter {
            artist: self.band.clone(),
            genre: self.style,
            guitar: match self.guitar {
                Some(Played::Mine) => mine.cloned(),
                Some(Played::Kind(kind)) => Some(Fit::kind(kind)),
                None => None,
            },
            sound: self.sound,
        }
    }
}

/// One line of the list that a facet opens.
struct Choice {
    name: String,
    count: usize,
    wish: Wish,
}

#[derive(Default)]
pub struct Form {
    wish: Wish,
    /// The facet whose choices are shown instead of the entries.
    choosing: Option<Facet>,
    index: Index,
    /// The player's guitar and what suits it.
    mine: Option<(Guitar, Fit)>,
    /// The lists for this wish, so that nothing is searched in every frame.
    listed_for: Option<(Wish, Option<Facet>)>,
    found: Vec<Hit>,
    choices: Vec<Choice>,
    /// The lists as they were last seen. Another list starts at its top again.
    seen: Option<Wish>,
    seen_choices: Option<(Facet, Wish)>,
    was_open: bool,
    /// Something that shall get the keyboard as soon as it is there.
    focus: Option<Id>,
}

const ROW: f32 = 46.0;
const CHOICE_ROW: f32 = 34.0;
const FOOTER: f32 = 44.0;

impl Form {
    /// Shows everything that suits the player's guitar.
    pub(super) fn for_my_guitar(&mut self) {
        self.wish = Wish {
            guitar: Some(Played::Mine),
            ..Wish::default()
        };
        self.choosing = None;
    }

    /// Goes back from the choices to the entries. False when there was nothing to go back from.
    pub(super) fn stop_choosing(&mut self) -> bool {
        let Some(facet) = self.choosing.take() else {
            return false;
        };
        self.focus = Some(facet_id(facet));
        true
    }

    fn hits(&self, wish: &Wish) -> Vec<Hit> {
        let mine = self.mine.as_ref().map(|m| &m.1);
        let mut hits = self.index.find(&wish.query, &wish.filter(mine));
        hits.retain(|hit| wish.shelf.holds(&hit.preset));
        hits
    }

    /// Everything that can be chosen, with the number of entries that it would leave.
    fn list_choices(&self, facet: Facet) -> Vec<Choice> {
        let mut any = self.wish.clone();
        any.clear(facet);
        let hits = self.hits(&any);
        let mut choices = vec![Choice {
            name: format!("Any {}", facet.name().to_lowercase()),
            count: hits.len(),
            wish: any.clone(),
        }];
        let mut add = |name: String, count: usize, wish: Wish| {
            // What is chosen stays in the list even when nothing is left of it.
            if count > 0 || wish == self.wish {
                choices.push(Choice { name, count, wish });
            }
        };
        match facet {
            Facet::Band => {
                let mut bands: BTreeMap<String, (&str, usize)> = BTreeMap::new();
                let artists = hits.iter().filter_map(|h| h.preset.artist.as_deref());
                for artist in artists.chain(self.wish.band.as_deref()) {
                    let sorted = artist.trim_start_matches("The ").to_lowercase();
                    bands.entry(sorted).or_insert((artist, 0)).1 += 1;
                }
                for (band, count) in bands.into_values() {
                    let mut wish = any.clone();
                    wish.band = Some(band.to_owned());
                    // It was counted once more, to be in the list for sure.
                    let count = count - usize::from(wish.band == self.wish.band);
                    add(band.to_owned(), count, wish);
                }
            }
            Facet::Style => {
                for style in Genre::ALL {
                    let fits = |h: &&Hit| h.preset.styles().contains(style);
                    let mut wish = any.clone();
                    wish.style = Some(*style);
                    add(style.label().into(), hits.iter().filter(fits).count(), wish);
                }
            }
            Facet::Guitar => {
                let kinds = GuitarKind::ALL.iter().map(|kind| Played::Kind(*kind));
                let mine = self.mine.as_ref().map(|_| Played::Mine);
                for played in mine.into_iter().chain(kinds) {
                    let mut wish = any.clone();
                    wish.guitar = Some(played);
                    let mut name = self.guitar_name(played);
                    if played == Played::Mine {
                        name.push_str(" (yours)");
                    }
                    add(name, self.hits(&wish).len(), wish);
                }
            }
            Facet::Sound => {
                let mut counts: BTreeMap<Sound, usize> = BTreeMap::new();
                for hit in &hits {
                    let parts = hit.parts.iter().map(|i| &hit.preset.parts[*i]);
                    let mut sounds: Vec<Sound> = parts.flat_map(|p| p.sounds()).collect();
                    sounds.sort_unstable();
                    sounds.dedup();
                    for sound in sounds {
                        *counts.entry(sound).or_default() += 1;
                    }
                }
                for sound in Sound::ALL {
                    let mut wish = any.clone();
                    wish.sound = Some(*sound);
                    let count = counts.get(sound).copied().unwrap_or_default();
                    add(sound.label().into(), count, wish);
                }
            }
        }
        choices
    }

    /// Where the list of entries starts when it is a new one.
    fn start(&mut self) -> Option<f32> {
        self.seen_choices = None;
        if self.seen.as_ref() == Some(&self.wish) {
            return None;
        }
        self.seen = Some(self.wish.clone());
        Some(0.0)
    }

    /// Where the choices start when they are new: a little above what is chosen now.
    fn start_of_choices(&mut self, facet: Facet) -> Option<f32> {
        let now = Some((facet, self.wish.clone()));
        if self.seen_choices == now {
            return None;
        }
        self.seen_choices = now;
        let chosen = self.choices.iter().position(|c| c.wish == self.wish);
        Some(chosen.unwrap_or_default().saturating_sub(4) as f32 * CHOICE_ROW)
    }

    fn guitar_name(&self, played: Played) -> String {
        match (played, &self.mine) {
            (Played::Kind(kind), _) => kind.label().into(),
            (Played::Mine, Some((guitar, _))) => guitar.name.clone(),
            (Played::Mine, None) => "My guitar".into(),
        }
    }

    /// What is chosen for a facet, if anything is.
    fn chosen(&self, facet: Facet) -> Option<String> {
        match facet {
            Facet::Band => self.wish.band.clone(),
            Facet::Style => self.wish.style.map(|s| s.label().into()),
            Facet::Guitar => self.wish.guitar.map(|g| self.guitar_name(g)),
            Facet::Sound => self.wish.sound.map(|s| s.label().into()),
        }
    }

    /// Brings the lists up to date with the library, the guitar and the wish.
    fn refresh(&mut self, session: &Session) {
        // The session is only asked what has changed: others wait for it.
        let (presets, guitar) = session.read(|s| {
            let presets = &s.library.presets;
            let old = self.index.is_for(presets);
            let known = s.active_guitar() == self.mine.as_ref().map(|m| &m.0);
            let guitar = (!known).then(|| s.active_guitar().cloned());
            ((!old).then(|| presets.clone()), guitar)
        });
        if let Some(presets) = presets {
            self.index = Index::new(&presets);
            self.listed_for = None;
        }
        if let Some(guitar) = guitar {
            self.mine = guitar.map(|g| {
                let pickups = g.voices.iter().map(Voice::pickup).collect();
                let fit = Fit::guitar(&g.name, g.strings().strings.len(), pickups);
                (g, fit)
            });
            self.listed_for = None;
        }
        if self.mine.is_none() && self.wish.guitar == Some(Played::Mine) {
            self.wish.guitar = None;
        }
        let wanted = (self.wish.clone(), self.choosing);
        if self.listed_for.as_ref() != Some(&wanted) {
            self.found = self.hits(&self.wish);
            self.choices = self
                .choosing
                .map_or_else(Vec::new, |facet| self.list_choices(facet));
            self.listed_for = Some(wanted);
        }
    }
}

fn facet_id(facet: Facet) -> Id {
    Id::unique(("library facet", facet.name()))
}

/// A line of text that ends in "…" where the room ends.
fn paint_line(ui: &Ui, rect: Rect, align: Align2, text: &str, font: FontId, color: egui::Color32) {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap.max_width = rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let at = align.align_size_within_rect(galley.size(), rect);
    ui.painter().galley(at.min, galley, color);
}

/// The button of a facet: its name, and below it what is chosen.
fn facet_button(
    ui: &mut Ui,
    facet: Facet,
    width: f32,
    chosen: Option<&str>,
    open: bool,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 46.0), Sense::hover());
    let response = ui
        .interact(rect, facet_id(facet), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let value = chosen.unwrap_or("Any");
    let name = format!("{}: {value}", facet.name());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.as_str()));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    let line = |top: f32, height: f32, right: f32| {
        Rect::from_min_max(
            pos2(rect.left(), rect.top() + top),
            pos2(rect.right() - right, rect.top() + top + height),
        )
    };
    let top = Align2::LEFT_CENTER;
    paint_line(
        ui,
        line(2.0, 16.0, 0.0),
        top,
        facet.name(),
        theme::text(12.0),
        SHEET_QUIET,
    );
    let (font, color) = match chosen {
        Some(_) => (theme::medium(14.0), INK),
        None => (theme::text(14.0), ACCENT),
    };
    paint_line(ui, line(19.0, 20.0, 16.0), top, value, font, color);
    // A small arrow, which points up while the choices are open.
    let (x, y) = (rect.right() - 7.0, rect.top() + 29.0);
    let tip = if open { -2.0 } else { 2.0 };
    let stroke = Stroke::new(1.5, ACCENT);
    for side in [-4.0, 4.0] {
        ui.painter()
            .line_segment([pos2(x + side, y - tip), pos2(x, y + tip)], stroke);
    }
    let under = if open {
        Stroke::new(2.0, ACCENT)
    } else if chosen.is_some() {
        Stroke::new(2.0, INK)
    } else if response.hovered() {
        Stroke::new(1.0, ACCENT)
    } else {
        Stroke::new(1.0, LINE)
    };
    ui.painter()
        .hline(rect.x_range(), rect.bottom() - 2.0, under);
    widgets::focus_ring(ui, &response, rect.expand2(vec2(4.0, 2.0)));
    if open && response.has_focus() {
        keep_arrows(ui, response.id);
    }
    response
}

/// Up and down mean something to this widget, and do not lead to the next one.
fn keep_arrows(ui: &Ui, id: Id) {
    let filter = EventFilter {
        vertical_arrows: true,
        ..EventFilter::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
}

/// A long list of which only the visible rows are made. The arrow keys go from row to row, and
/// up from the first one to `before`. `start` scrolls it to a place. `draw` paints a row and
/// says what a screen reader reads. Returns the row that was chosen.
fn rows(
    ui: &mut Ui,
    salt: &str,
    (count, height): (usize, f32),
    start: Option<f32>,
    before: Id,
    mut draw: impl FnMut(&Ui, usize, Rect, &Response),
) -> Option<usize> {
    let list = Id::unique(("library list", salt));
    let row_id = |row: usize| list.with(row);
    let focused = ui.memory(|m| m.focused());
    let at = ui
        .data(|d| d.get_temp::<usize>(list))
        .filter(|row| *row < count && focused == Some(row_id(*row)));
    let mut to = None;
    ui.input(|i| {
        let pressed = |key| i.key_pressed(key);
        if let Some(at) = at {
            if pressed(Key::ArrowDown) {
                to = Some((at + 1).min(count - 1));
            } else if pressed(Key::ArrowUp) && at > 0 {
                to = Some(at - 1);
            } else if pressed(Key::Home) {
                to = Some(0);
            } else if pressed(Key::End) {
                to = Some(count - 1);
            }
        } else if count > 0 && focused == Some(before) && pressed(Key::ArrowDown) {
            to = Some(0);
        }
    });
    if at == Some(0) && ui.input(|i| i.key_pressed(Key::ArrowUp)) {
        ui.memory_mut(|m| m.request_focus(before));
    }
    if let Some(to) = to {
        ui.memory_mut(|m| m.request_focus(row_id(to)));
    }
    let mut chosen = None;
    let mut area = ScrollArea::vertical()
        .id_salt(salt)
        .max_height(ui.available_height() - FOOTER)
        .auto_shrink(false);
    if let Some(start) = start {
        area = area.vertical_scroll_offset(start);
    }
    area.show_viewport(ui, |ui, view| {
        ui.set_height(height * count as f32);
        let ground = ui.max_rect();
        let first = (view.top() / height).floor().max(0.0) as usize;
        let last = ((view.bottom() / height).ceil().max(0.0) as usize).min(count);
        let place = |row: usize| {
            // The ground of a row is a little larger than its text.
            let top = ground.top() + row as f32 * height + 3.0;
            let width = ground.width() - 12.0;
            Rect::from_min_size(pos2(ground.left(), top), vec2(width, height - 8.0))
        };
        // The row with the keyboard is made even when it has been scrolled away, or it
        // would lose the keyboard.
        let kept = to.or(at).filter(|row| !(first..last).contains(row));
        for row in (first..last).chain(kept) {
            let rect = place(row);
            let response = ui
                .interact(rect, row_id(row), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            draw(ui, row, rect, &response);
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_position_in_set(row + 1);
                node.set_size_of_set(count);
            });
            if response.has_focus() {
                ui.data_mut(|d| d.insert_temp(list, row));
                keep_arrows(ui, response.id);
            }
            widgets::focus_ring(ui, &response, rect.expand2(vec2(8.0, 3.0)));
            if response.clicked() {
                chosen = Some(row);
            }
        }
        if let Some(to) = to {
            ui.scroll_to_rect(place(to).expand2(vec2(0.0, 6.0)), None);
        }
    });
    chosen
}

/// Who it is by, or for general tones what it is for.
fn second_line(preset: &Preset) -> String {
    if preset.origin != Origin::Style {
        return preset.byline();
    }
    let what: Vec<&str> = if preset.guitars.is_empty() {
        preset.styles().iter().map(|s| s.label()).collect()
    } else {
        preset.guitars.iter().map(|g| g.label()).collect()
    };
    let pickup = preset.parts[0].pickup().label().to_lowercase();
    match what.as_slice() {
        [] => capital(&pickup),
        what => format!("{}: {pickup}", what.join(", ")),
    }
}

/// What stands at the right end of an entry.
fn extent(hit: &Hit) -> String {
    let parts = &hit.preset.parts;
    match (hit.parts.len(), parts.len()) {
        (_, 1) if hit.preset.artist.is_none() => {
            let sounds = parts[0].sounds();
            let sounds: Vec<&str> = sounds.iter().take(2).map(|s| s.label()).collect();
            capital(&sounds.join(", ").to_lowercase())
        }
        (_, 1) => "1 part".into(),
        (some, all) if some < all => format!("{some} of {all} parts"),
        (_, all) => format!("{all} parts"),
    }
}

fn entries(count: usize) -> String {
    match count {
        1 => "1 entry".into(),
        n => format!("{n} entries"),
    }
}

impl Window {
    pub(super) fn library(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        let form = &mut self.forms.library;
        let edit = egui::TextEdit::singleline(&mut form.wish.query)
            .hint_text("Song, artist or tone")
            .desired_width(f32::INFINITY)
            .margin(vec2(10.0, 9.0));
        let search = ui.add(edit);
        search.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::SearchInput, true, "Search the library");
            info.current_text_value = Some(form.wish.query.clone());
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
                if option(ui, name, form.wish.shelf == shelf).clicked() {
                    form.wish.shelf = shelf;
                }
            }
        });
        ui.horizontal(|ui| {
            const GAP: f32 = 16.0;
            ui.spacing_mut().item_spacing.x = GAP;
            let width = (ui.available_width() + GAP) / 4.0 - GAP;
            for facet in Facet::ALL {
                let chosen = form.chosen(facet);
                let open = form.choosing == Some(facet);
                let button = facet_button(ui, facet, width, chosen.as_deref(), open);
                if form.focus == Some(button.id) {
                    button.request_focus();
                    form.focus = None;
                }
                if button.clicked() {
                    form.choosing = (!open).then_some(facet);
                }
            }
        });
        form.refresh(&self.session);

        if let Some(facet) = form.choosing {
            let start = form.start_of_choices(facet);
            let was = &form.wish;
            let choices = &form.choices;
            let chosen = rows(
                ui,
                facet.name(),
                (choices.len(), CHOICE_ROW),
                start,
                facet_id(facet),
                |ui, row, rect, response| {
                    let choice = &choices[row];
                    let current = choice.wish == *was;
                    response.widget_info(|| {
                        let text = format!("{}, {}", choice.name, entries(choice.count));
                        WidgetInfo::selected(Role::RadioButton, true, current, text)
                    });
                    ground(ui, rect, response, current);
                    let (font, color) = if current {
                        (theme::medium(14.0), INK)
                    } else {
                        (theme::text(14.0), ACCENT)
                    };
                    let left = rect.with_max_x(rect.right() - 60.0);
                    paint_line(ui, left, Align2::LEFT_CENTER, &choice.name, font, color);
                    let count = choice.count.to_string();
                    let (font, end) = (theme::text(12.5), Align2::RIGHT_CENTER);
                    paint_line(ui, rect, end, &count, font, SHEET_QUIET);
                },
            );
            if let Some(row) = chosen {
                form.wish = form.choices[row].wish.clone();
                form.stop_choosing();
                // Whoever uses the mouse needs no frame around the button.
                if ui.memory(|m| m.focused()).is_none() {
                    form.focus = None;
                }
            }
            return self.library_footer(ui);
        }

        let nothing = form.found.is_empty();
        if nothing {
            let text = if form.wish.is_narrowed() {
                "Nothing here fits all of that together."
            } else if form.wish.shelf == Shelf::Mine {
                "Nothing here yet. Change a tone and save it from its label, or drop a file on the window."
            } else {
                "Nothing found. Try the artist, or a part of the title."
            };
            note(ui, text);
        }
        let mine = form.mine.as_ref().map(|m| m.0.name.clone());
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 28.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                if !nothing {
                    note(ui, entries(form.found.len()));
                }
                if form.wish.is_narrowed() && link(ui, "Show all again").clicked() {
                    form.wish = Wish {
                        query: std::mem::take(&mut form.wish.query),
                        shelf: form.wish.shelf,
                        ..Wish::default()
                    };
                }
                if let Some(name) = mine
                    && form.wish.guitar != Some(Played::Mine)
                    && link(ui, &format!("Tones for {}", shorten(&name, 28))).clicked()
                {
                    form.wish.guitar = Some(Played::Mine);
                }
            },
        );

        let start = form.start();
        let current = &shot.performance.preset.key;
        let found = &form.found;
        let chosen = rows(
            ui,
            "entries",
            (found.len(), ROW),
            start,
            search.id,
            |ui, row, rect, response| {
                let hit = &found[row];
                let preset = &hit.preset;
                let is_open = preset.key == *current;
                let (byline, extent) = (second_line(preset), extent(hit));
                response.widget_info(|| {
                    let text = format!("{}, {byline}", preset.title);
                    WidgetInfo::selected(Role::ListItem, true, is_open, text)
                });
                let about = preset.tone.as_ref().and_then(|t| t.description.as_ref());
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_description(match about {
                        Some(about) => format!("{extent}. {about}"),
                        None => extent.clone(),
                    });
                });
                ground(ui, rect, response, is_open);
                let color = if is_open { INK } else { ACCENT };
                let left = rect.with_max_x(rect.right() - 110.0);
                let title = theme::medium(14.5);
                paint_line(ui, left, Align2::LEFT_TOP, &preset.title, title, color);
                let small = || theme::text(12.5);
                let below = Align2::LEFT_BOTTOM;
                paint_line(ui, left, below, &byline, small(), SHEET_QUIET);
                let right = rect.with_min_x(rect.right() - 104.0);
                let end = Align2::RIGHT_CENTER;
                paint_line(ui, right, end, &extent, small(), SHEET_QUIET);
            },
        );
        if let Some(row) = chosen {
            let hit = &form.found[row];
            // A song goes to its first part that has what was asked for.
            let by_part = form.wish.sound.is_some() || form.wish.guitar.is_some();
            let part = hit.parts.first().copied().filter(|_| by_part);
            let preset: Arc<Preset> = hit.preset.clone();
            self.session.open(&preset, part);
            host.edited();
        }
        self.library_footer(ui);
    }

    fn library_footer(&mut self, ui: &mut Ui) {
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

fn ground(ui: &Ui, rect: Rect, response: &Response, current: bool) {
    if response.hovered() || current {
        ui.painter().rect_filled(
            rect.expand2(vec2(8.0, 3.0)),
            CornerRadius::same(2),
            SHEET_SUNKEN,
        );
    }
}

fn shorten(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_owned(),
    }
}
