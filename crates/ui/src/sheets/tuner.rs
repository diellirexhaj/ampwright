//! The tuner: a large display in the room that can be read from where one plays, and next to
//! it the strings one by one.

use super::sound_as::needed_strings;
use crate::gallery::{Layout as Picture, Look};
use crate::manifest::Kind;
use crate::objects::{Control, Object, Unit};
use crate::theme::{self, INK};
use crate::widgets::{self, heading, link, note, option, rule, slider, toggle};
use crate::{Host, Snapshot, Window};
use ampwright_engine::tuning::{Tuning, note_name, note_with_octave, string_name};
use ampwright_session::Reading;
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Id, Layout, Rect, RichText, Role, Sense,
    Stroke, Ui, WidgetInfo, pos2, vec2,
};
use std::time::Duration;

/// A string this close to its note is in tune: hardly anybody hears less.
const IN_TUNE: f32 = 3.0;
/// Below this the detection is guessing, and the display says so by going dim.
const SURE: f32 = 0.5;
/// Seconds for which a note stays bright after it has died away.
const FRESH: f64 = 1.0;

/// Tunings to choose from when neither the song nor the guitar has the right one.
pub(super) const TUNINGS: &[&str] = &[
    "E standard",
    "Eb standard",
    "D standard",
    "C# standard",
    "C standard",
    "Drop D",
    "Drop C#",
    "Drop C",
    "Drop B",
    "Drop A",
    "Open D",
    "Open E",
    "Open G",
    "Open A",
    "DADGAD",
    "Nashville",
    "7-string standard",
    "7-string drop A",
];

const ANY_NOTE: &str = "any note";

const REFERENCE: Control = Control {
    id: "a4",
    label: "Pitch of A",
    min: 430.0,
    max: 450.0,
    log: false,
    unit: Unit::Hertz,
    get: |_| 440.0,
    set: |_, _| {},
};

#[derive(Clone, Default, PartialEq)]
enum Choice {
    /// What the strings need for the current song, see [`needed_strings`].
    #[default]
    Song,
    Guitar,
    Other(String),
    /// Any note, for tunings that have no name here.
    Chromatic,
}

/// What the detection has been told to listen for.
#[derive(Clone, PartialEq)]
struct Target {
    strings: Option<Vec<u8>>,
    only: Option<usize>,
    a4_hz: f64,
}

#[derive(Default)]
pub struct Form {
    choice: Choice,
    /// The one string to listen for, when it is too far off to be recognised.
    only: Option<usize>,
    listening_for: Option<Target>,
    /// The last reading and when it was there.
    heard: Option<(Reading, f64)>,
    /// How far every string was off when it was heard last, in cents.
    strings: Vec<Option<f32>>,
}

impl Form {
    pub(super) fn is_automatic(&self) -> bool {
        self.choice == Choice::Song
    }

    pub(super) fn automatic(&mut self) {
        self.choice = Choice::Song;
        self.only = None;
    }
}

/// These strings with the name of the tuning, or with their notes if it has none here.
pub(super) fn named(strings: Vec<u8>) -> Tuning {
    let known = TUNINGS.iter().filter_map(|name| Tuning::parse(name));
    known
        .into_iter()
        .find(|t| t.strings == strings)
        .unwrap_or_else(|| {
            let unnamed = Tuning {
                name: String::new(),
                strings,
            };
            Tuning {
                name: unnamed.notes(),
                ..unnamed
            }
        })
}

fn in_words(cents: f32) -> String {
    match cents {
        c if c.abs() <= IN_TUNE => "in tune".into(),
        c if c < 0.0 => format!("{:.0} cents too low", -c),
        c => format!("{c:.0} cents too high"),
    }
}

fn spoken_name(string: usize, count: usize) -> String {
    let name = string_name(string, count);
    if name.ends_with("string") {
        name
    } else {
        format!("{name} string")
    }
}

impl Window {
    /// Listens for as long as the tuner is open, and not a moment longer.
    pub(crate) fn tend_tuner(&mut self, ui: &Ui, shot: &Snapshot) {
        let open = self.start.is_none() && self.sheet == Some(super::Sheet::Tuner);
        if !open {
            self.close_tuner();
            return;
        }
        let tuning = self.wanted_tuning(shot);
        let form = &mut self.forms.tuner;
        let count = tuning.as_ref().map_or(0, |t| t.strings.len());
        form.only = form.only.filter(|i| *i < count);
        let target = Target {
            strings: tuning.as_ref().map(|t| t.strings.clone()),
            only: form.only,
            a4_hz: shot.prefs.a4_hz,
        };
        if form.listening_for.as_ref() != Some(&target) {
            let same = |old: &Target| old.strings == target.strings && old.a4_hz == target.a4_hz;
            if !form.listening_for.as_ref().is_some_and(same) {
                form.strings = vec![None; count];
            }
            form.heard = None;
            if form.listening_for.replace(target).is_none() {
                self.stop_measuring();
            }
            let only = self.forms.tuner.only;
            self.session.start_tuner(tuning.as_ref(), only);
        }
        if shot.prefs.tuner_mutes != self.forms.muted_by_us {
            self.mute_for_tuner(shot.prefs.tuner_mutes);
        }

        // Every new reading wakes the window. Only fading out needs a frame of its own.
        let now = ui.input(|i| i.time);
        let form = &mut self.forms.tuner;
        if let Some(reading) = self.session.tuner() {
            if let Some(string) = reading.string
                && reading.confidence >= SURE
                && let Some(seen) = form.strings.get_mut(string)
            {
                *seen = Some(reading.cents);
            }
            form.heard = Some((reading, now));
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(FRESH));
        }
    }

    pub(crate) fn close_tuner(&mut self) {
        if self.forms.tuner.listening_for.take().is_some() {
            self.session.stop_tuner();
            self.stop_measuring();
        }
    }

    fn mute_for_tuner(&mut self, mute: bool) {
        if !mute {
            self.forms.muted_by_us = false;
            self.session.set_muted(false);
        } else if !self.session.read(|s| s.muted) {
            self.forms.muted_by_us = true;
            self.session.set_muted(true);
        }
    }

    /// The tuning that is wanted, by what the player has chosen. `None` is any note.
    fn wanted_tuning(&self, shot: &Snapshot) -> Option<Tuning> {
        let p = &shot.performance;
        let song = || p.preset.sounding_tuning(&p.current().part);
        let guitar = || {
            self.session
                .read(|s| s.active_guitar().map(|g| g.strings()))
        };
        let chosen = match &self.forms.tuner.choice {
            Choice::Song => needed_strings(shot).or_else(song).or_else(guitar),
            Choice::Guitar => guitar(),
            Choice::Other(name) => Tuning::parse(name),
            Choice::Chromatic => return None,
        };
        Some(chosen.unwrap_or_else(Tuning::standard))
    }

    /// The display, in the part of the room that the page leaves free.
    pub(crate) fn tuner_display(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot) {
        self.background(ui, stage, shot, 1.0);

        let picture = Picture::tuner(&self.assets);
        let foot = pos2(stage.left() + 340.0, stage.top() + 628.0);
        let placed = picture.place(foot, picture.fit(vec2(560.0, 500.0)));
        let mut s = shot.performance.current().part.chain;
        // Its lamp is on for as long as it is there.
        s.gate.on = true;
        let look = Look {
            name: "Tuner",
            light: 1.0,
            opacity: 1.0,
        };
        picture.paint(ui, &mut self.assets, &placed, Object::Gate, &s, &look);
        let body = picture.body(&placed);
        for spot in picture.spots.iter().filter(|s| s.kind == Kind::Power) {
            let area = Rect::from_center_size(placed.point(spot.center), vec2(64.0, 64.0));
            let response = ui
                .interact(area, Id::unique("tuner switch"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            response
                .widget_info(|| WidgetInfo::labeled(Role::Button, true, "Switch the tuner off"));
            widgets::focus_ring(ui, &response, area);
            if response.clicked() {
                self.sheet = None;
            }
        }
        let glass = picture.screen(&placed).unwrap_or(body);
        self.reading(ui, glass, shot);
    }

    fn reading(&self, ui: &mut Ui, glass: Rect, shot: &Snapshot) {
        let now = ui.input(|i| i.time);
        let form = &self.forms.tuner;
        let count = form.strings.len();
        let (name, below) = match &form.heard {
            Some((reading, _)) => {
                let string = match reading.string {
                    Some(string) => spoken_name(string, count),
                    None => note_with_octave(reading.note),
                };
                let words = format!("{string}, {}", in_words(reading.cents));
                (note_name(reading.note), words)
            }
            None if !shot.meters.running => ("", "No audio is running".into()),
            None => match form.only {
                Some(string) => ("", format!("Play the {}", spoken_name(string, count))),
                None => ("", "Play one string".into()),
            },
        };
        // Read out as one thing, and only when it changes.
        let id = Id::unique("tuner reading");
        let response = ui.interact(glass, id, Sense::hover());
        let spoken = format!("{name} {below}");
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, spoken.trim()));

        let heard = form.heard.as_ref();
        let fresh = heard.is_none_or(|(r, at)| now - at < FRESH && r.confidence >= SURE);
        let color = Color32::from_gray(if fresh { 0xf2 } else { 0xb4 });
        let unit = glass.height() / 100.0;
        let at = |x: f32, y: f32| glass.min + vec2(glass.width() * x, unit * y);
        let painter = ui.painter();
        painter.text(
            at(0.5, 36.0),
            Align2::CENTER_CENTER,
            name,
            theme::display(48.0 * unit),
            color,
        );
        painter.text(
            at(0.5, 88.0),
            Align2::CENTER_CENTER,
            below,
            theme::medium(8.0 * unit),
            color,
        );
        // Half a semitone to each side.
        let line = 69.0;
        for step in -5..=5 {
            let x = 0.5 + step as f32 * 0.085;
            let (top, width) = match step {
                0 => (line - 9.0, 2.0),
                _ => (line - 3.5, 1.0),
            };
            let shade = Color32::from_gray(if step == 0 { 0xf2 } else { 0x9a });
            painter.line_segment([at(x, top), at(x, line)], Stroke::new(width, shade));
        }
        if let Some(cents) = heard.map(|h| h.0.cents) {
            let x = 0.5 + (cents / 10.0).clamp(-5.3, 5.3) * 0.085;
            let good = cents.abs() <= IN_TUNE;
            let size = vec2(if good { 12.0 } else { 5.0 }, 9.0 * unit);
            painter.rect_filled(
                Rect::from_center_size(at(x, line - 4.5), size),
                CornerRadius::same(1),
                color,
            );
        }
    }

    pub(super) fn tuner(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        if !shot.meters.running {
            self.no_audio(ui, host);
            rule(ui);
        }
        self.tuning_choice(ui, shot);
        if let Some(tuning) = self.wanted_tuning(shot) {
            self.strings(ui, &tuning);
        }
        rule(ui);
        self.sound_as(ui, shot);
        rule(ui);

        let mut mutes = shot.prefs.tuner_mutes;
        if toggle(ui, "Silence the amp while tuning", &mut mutes) {
            self.session.save_prefs(|p| p.tuner_mutes = mutes);
        }
        ui.add_space(6.0);
        let width = ui.available_width() - 10.0;
        let a4 = shot.prefs.a4_hz as f32;
        let turned = slider(ui, &REFERENCE, "Pitch of A", "Pitch of A", a4, width);
        let new = if turned.reset {
            Some(440.0)
        } else {
            turned.value.map(|v| (v as f64 * 2.0).round() / 2.0)
        };
        if let Some(hz) = new.filter(|hz| *hz != shot.prefs.a4_hz) {
            self.session.save_prefs(|p| p.a4_hz = hz);
        }
        if let Some(hz) = shot.performance.preset.reference_hz
            && (hz - a4).abs() > 0.25
        {
            note(
                ui,
                format!("The record is a little off: to play along, tune to {hz:.0} Hz."),
            );
            if (REFERENCE.min..=REFERENCE.max).contains(&hz)
                && link(ui, &format!("Use {hz:.0} Hz")).clicked()
            {
                self.session.save_prefs(|p| p.a4_hz = hz as f64);
            }
        }
    }

    /// The strings one below the other as they lie under the eyes, the thin one on top.
    fn strings(&mut self, ui: &mut Ui, tuning: &Tuning) {
        ui.add_space(6.0);
        let form = &mut self.forms.tuner;
        let count = tuning.strings.len();
        for i in (0..count).rev() {
            let cents = form.strings.get(i).copied().flatten();
            ui.horizontal(|ui| {
                ui.set_min_height(26.0);
                let name = match count - i {
                    1 => "1st, high".into(),
                    2 => "2nd".into(),
                    3 => "3rd".into(),
                    n if i == 0 => format!("{n}th, low"),
                    n => format!("{n}th"),
                };
                let size = vec2(100.0, 26.0);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(size.x);
                    let pinned = form.only == Some(i);
                    if option(ui, &name, pinned).clicked() {
                        form.only = (!pinned).then_some(i);
                    }
                });
                ui.label(
                    RichText::new(note_with_octave(tuning.strings[i]))
                        .font(theme::medium(16.0))
                        .color(INK),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(cents.map_or("not heard yet".into(), in_words));
                });
            });
        }
        note(
            ui,
            match form.only {
                Some(_) => "It listens for the marked string only. Click it again for all of them.",
                None => "Is a string far off? Click it, and the tuner listens for that one only.",
            },
        );
    }

    fn tuning_choice(&mut self, ui: &mut Ui, shot: &Snapshot) {
        let p = &shot.performance;
        let needed = needed_strings(shot);
        let shifted = needed.is_some();
        let song = needed.or_else(|| p.preset.sounding_tuning(&p.current().part));
        let guitar = self
            .session
            .read(|s| s.active_guitar().map(|g| g.strings()));
        let choice = &mut self.forms.tuner.choice;
        heading(ui, "Tuning");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            if let Some(t) = &song {
                let what = if shifted { "Needed now" } else { "This song" };
                let text = format!("{what}, {}", t.name);
                if option(ui, &text, *choice == Choice::Song).clicked() {
                    *choice = Choice::Song;
                }
            }
            if let Some(t) = &guitar {
                let current =
                    *choice == Choice::Guitar || *choice == Choice::Song && song.is_none();
                if option(ui, &format!("My guitar, {}", t.name), current).clicked() {
                    *choice = Choice::Guitar;
                }
            }
            let other = match choice {
                Choice::Other(name) => name.clone(),
                Choice::Chromatic => ANY_NOTE.into(),
                _ if song.is_none() && guitar.is_none() => TUNINGS[0].into(),
                _ => "another one".into(),
            };
            let combo = egui::ComboBox::from_id_salt("tuning")
                .selected_text(other)
                .show_ui(ui, |ui| {
                    let any = *choice == Choice::Chromatic;
                    if ui.selectable_label(any, ANY_NOTE).clicked() {
                        *choice = Choice::Chromatic;
                    }
                    for name in TUNINGS {
                        let current = matches!(choice, Choice::Other(n) if n == name);
                        if ui.selectable_label(current, *name).clicked() {
                            *choice = Choice::Other((*name).into());
                        }
                    }
                });
            combo
                .response
                .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, "Another tuning"));
        });
        if !shifted
            && *choice == Choice::Song
            && song.is_some_and(|s| s.strings != shot.strings.strings)
        {
            note(
                ui,
                "Your strings are in another tuning. Tune them like this, or let the app do it: choose \"As in the song\" below.",
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_offered_tuning_is_understood() {
        for name in TUNINGS {
            let t = Tuning::parse(name).unwrap_or_else(|| panic!("{name}"));
            assert!((6..=7).contains(&t.strings.len()), "{name}");
        }
    }

    #[test]
    fn the_distance_is_said_in_words() {
        assert_eq!(in_words(-20.4), "20 cents too low");
        assert_eq!(in_words(7.0), "7 cents too high");
        assert_eq!(in_words(-1.0), "in tune");
        assert_eq!(spoken_name(0, 6), "low string");
        assert_eq!(spoken_name(1, 6), "5th string");
    }
}
