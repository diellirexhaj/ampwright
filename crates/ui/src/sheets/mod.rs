//! The calm pages on the right: library, guitar, input and so on.

mod guitar;
mod input;
mod library;
mod order;
mod recording;
mod settings;
mod sound_as;
mod test;
mod tone;
mod tuner;

pub(crate) use sound_as::{moved, needed_strings};
pub use test::is_tested;

use crate::theme::{self, INK, SHEET, SHEET_QUIET};
use crate::widgets::{self, note};
use crate::{Host, Snapshot, Window};
use ampwright_session::Session;
use egui::{
    Align, Align2, CornerRadius, Id, Layout, Rect, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2,
};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheet {
    Library,
    Tone,
    Order,
    Guitar,
    Input,
    Tuner,
    Recording,
    Settings,
}

impl Sheet {
    pub const ALL: [Self; 8] = [
        Self::Library,
        Self::Tone,
        Self::Order,
        Self::Guitar,
        Self::Input,
        Self::Tuner,
        Self::Recording,
        Self::Settings,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Library => "Library",
            Self::Tone => "About this tone",
            Self::Order => "Parts in order",
            Self::Guitar => "Guitar",
            Self::Input => "Input",
            Self::Tuner => "Tuner",
            Self::Recording => "Tone from a recording",
            Self::Settings => "Settings",
        }
    }
}

/// What a file dialog is open for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    ImportTones,
    ExportTone,
    ImportGuitar,
    ExportGuitar,
    ImpulseResponse,
    Recording,
}

/// What the player has typed or chosen but not yet saved.
pub struct Forms {
    shown: Option<Sheet>,
    library: library::Form,
    tone: tone::Form,
    guitar: guitar::Form,
    input: input::Form,
    settings: settings::Form,
    test: test::Form,
    tuner: tuner::Form,
    recording: recording::Form,
    sound_as: sound_as::Form,
    /// The amp is silent because something listens to the guitar.
    muted_by_us: bool,
    dialog: Option<Receiver<(Purpose, Option<PathBuf>)>>,
    /// Result of the last file operation.
    message: String,
}

impl Forms {
    pub fn new(session: &Session) -> Self {
        Self {
            shown: None,
            library: library::Form::default(),
            tone: tone::Form::new(session),
            guitar: guitar::Form::default(),
            input: input::Form::new(session),
            settings: settings::Form::default(),
            test: test::Form::default(),
            tuner: tuner::Form::default(),
            recording: recording::Form::default(),
            sound_as: sound_as::Form::default(),
            muted_by_us: false,
            dialog: None,
            message: String::new(),
        }
    }

    /// Closes the choices in the library. False when none were open.
    pub(crate) fn stop_choosing(&mut self) -> bool {
        self.library.stop_choosing()
    }
}

const WIDTH: f32 = 520.0;
const PAD: f32 = 36.0;

impl Window {
    pub(crate) fn sheets(
        &mut self,
        ui: &mut Ui,
        stage: Rect,
        shot: &Snapshot,
        host: &mut dyn Host,
    ) {
        self.files(ui);
        let window = ui.max_rect();
        let open = ui
            .ctx()
            .animate_bool_with_time(Id::unique("sheet"), self.sheet.is_some(), 0.16);
        if let Some(sheet) = self.sheet {
            if self.forms.shown != Some(sheet) {
                self.forms.message.clear();
                if let Some(old) = self.forms.shown {
                    self.close_input(old);
                }
            }
            self.forms.shown = Some(sheet);
        }
        let Some(sheet) = self.forms.shown else {
            return;
        };
        if open == 0.0 {
            self.close_input(sheet);
            self.forms.shown = None;
            return;
        }
        let left = window.right() - WIDTH * (1.0 - (1.0 - open).powi(3));
        let rect = Rect::from_min_size(pos2(left, window.top()), vec2(WIDTH, window.height()));
        // Nothing behind the sheet may be hit through it.
        ui.interact(rect, Id::unique("sheet ground"), Sense::click_and_drag());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, SHEET);

        let inner = Rect::from_min_max(
            rect.min + vec2(PAD, 0.0),
            pos2(rect.right() - PAD, stage.bottom().max(window.bottom())),
        );
        let y = window.top() + 36.0;
        widgets::caption(
            ui,
            pos2(inner.left(), y),
            Align2::LEFT_CENTER,
            sheet.title(),
            theme::display(26.0),
            INK,
            f32::INFINITY,
        );
        let close = widgets::word(
            ui,
            Id::unique("close sheet"),
            pos2(inner.right(), y),
            Align2::RIGHT_CENTER,
            "Close",
            theme::text(14.0),
            theme::ACCENT,
            "Close this page",
        );
        if close.clicked() {
            self.sheet = None;
        }
        let body = Rect::from_min_max(pos2(inner.left(), y + 28.0), inner.max - vec2(0.0, 20.0));
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(sheet)
                .max_rect(body)
                .layout(Layout::top_down(Align::Min)),
        );
        // Room for the frame around whatever has the focus.
        child.set_clip_rect(body.expand(6.0).intersect(window));
        let ui = &mut child;
        if !self.forms.message.is_empty() {
            note(ui, self.forms.message.clone());
            widgets::rule(ui);
        }
        match sheet {
            // These have lists of their own that scroll.
            Sheet::Library => self.library(ui, shot, host),
            Sheet::Tuner => self.tuner(ui, shot, host),
            _ => {
                // The bar lies at the edge of the page, and what is on the page stays clear of it.
                let area = ScrollArea::vertical().id_salt(sheet);
                area.auto_shrink([false, true]).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 14.0);
                    match sheet {
                        Sheet::Tone => self.about(ui, shot, host),
                        Sheet::Order => self.order(ui, shot),
                        Sheet::Guitar => self.guitar(ui, shot, host),
                        Sheet::Input => self.input(ui, shot, host),
                        Sheet::Recording => self.recording(ui, shot, host),
                        Sheet::Settings => self.settings(ui, shot, host),
                        Sheet::Library | Sheet::Tuner => {}
                    }
                    ui.add_space(24.0);
                });
            }
        }
    }

    /// Result of the last file operation.
    pub(crate) fn message(&self) -> &str {
        &self.forms.message
    }

    fn close_input(&mut self, sheet: Sheet) {
        match sheet {
            Sheet::Input | Sheet::Guitar => self.stop_measuring(),
            // It should not go on when its page is closed.
            Sheet::Recording => self.session.stop_recording(),
            _ => {}
        }
    }

    /// Why nothing can be heard, and what to do.
    fn no_audio(&mut self, ui: &mut Ui, host: &mut dyn Host) {
        if host.is_plugin() {
            note(
                ui,
                "No audio is running. Switch on input monitoring for this track, or start playback.",
            );
            return;
        }
        note(
            ui,
            "No audio is running. Choose your interface and start it in the settings.",
        );
        if widgets::link(ui, "Settings").clicked() {
            self.sheet = Some(Sheet::Settings);
        }
    }

    /// Opens a file dialog on a thread of its own, so that neither the window nor the host has
    /// to wait for it.
    fn ask_for_file(&mut self, ui: &Ui, purpose: Purpose, name: &str) {
        if self.forms.dialog.is_some() {
            return;
        }
        let (send, receive) = channel();
        let ctx = ui.ctx().clone();
        let name = name.to_owned();
        let started = std::thread::Builder::new()
            .name("ampwright-dialog".into())
            .spawn(move || {
                let dialog = rfd::FileDialog::new();
                let path = match purpose {
                    Purpose::ImportTones => {
                        dialog.add_filter("Tones", &["toml", "zip"]).pick_file()
                    }
                    Purpose::ImportGuitar => dialog.add_filter("Guitar", &["toml"]).pick_file(),
                    Purpose::ImpulseResponse => {
                        dialog.add_filter("Impulse response", &["wav"]).pick_file()
                    }
                    Purpose::Recording => {
                        dialog.add_filter("Recording", &["mp3", "wav"]).pick_file()
                    }
                    Purpose::ExportTone | Purpose::ExportGuitar => dialog
                        .add_filter("Tone", &["toml"])
                        .set_file_name(format!("{name}.toml"))
                        .save_file(),
                };
                let _ = send.send((purpose, path));
                ctx.request_repaint();
            });
        if started.is_ok() {
            self.forms.dialog = Some(receive);
        }
    }

    /// Takes the answers of file dialogs and files that were dropped on the window.
    fn files(&mut self, ui: &Ui) {
        let answer = self.forms.dialog.as_ref().map(Receiver::try_recv);
        match answer {
            Some(Ok((purpose, path))) => {
                self.forms.dialog = None;
                if let Some(path) = path {
                    self.use_file(ui.ctx(), purpose, path);
                }
            }
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => self.forms.dialog = None,
            _ => {}
        }
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
            let files = i.raw.dropped_files.iter();
            files.map(|f| f.path().to_owned()).collect()
        });
        for path in dropped {
            let is = |wanted: &str| {
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(wanted))
            };
            let purpose = match self.sheet {
                _ if is("mp3") => Purpose::Recording,
                Some(Sheet::Recording) if is("wav") => Purpose::Recording,
                _ if is("wav") => Purpose::ImpulseResponse,
                Some(Sheet::Guitar) => Purpose::ImportGuitar,
                _ => Purpose::ImportTones,
            };
            let page = match purpose {
                Purpose::Recording => Sheet::Recording,
                _ => self.sheet.unwrap_or(Sheet::Library),
            };
            if self.sheet != Some(page) {
                if let Some(old) = self.forms.shown {
                    self.close_input(old);
                }
                self.sheet = Some(page);
                self.forms.shown = Some(page);
            }
            self.use_file(ui.ctx(), purpose, path);
        }
    }

    fn use_file(&mut self, ctx: &egui::Context, purpose: Purpose, path: PathBuf) {
        if purpose == Purpose::Recording {
            self.open_recording(ctx, path);
            return;
        }
        let session = &self.session;
        let index = session.read(|s| s.performance.current_index());
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let result = match purpose {
            Purpose::ImportTones => session.import_tones(&path).map(|n| match n {
                0 => format!("There is no usable tone in {name}."),
                1 => "One tone was added to your library.".into(),
                n => format!("{n} tones were added to your library."),
            }),
            Purpose::ExportTone => {
                let preset = session.current_as_preset();
                session
                    .export_tones(&[preset], &path)
                    .map(|()| format!("Saved as {name}."))
            }
            Purpose::ImportGuitar => session
                .import_guitar(&path)
                .map(|n| format!("{n} was added.")),
            Purpose::ExportGuitar => session
                .export_guitar(&path)
                .map(|()| format!("Saved as {name}.")),
            Purpose::ImpulseResponse => session
                .use_ir(index, &path)
                .map(|()| format!("{name} replaces the cabinet of this part."))
                .map_err(std::io::Error::other),
            Purpose::Recording => return,
        };
        self.forms.message = result.unwrap_or_else(|e| format!("{name}: {e}"));
    }

    /// The player's own impulse response in the close-up of the cabinet.
    pub(crate) fn impulse_response(&mut self, ui: &mut Ui, shot: &Snapshot) {
        let index = shot.performance.current_index();
        let part = &shot.performance.current().part;
        ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            let text = match &part.user_ir {
                Some(name) => format!("Your own: {name}"),
                None => "Built in".into(),
            };
            ui.label(
                egui::RichText::new(text)
                    .font(theme::text(13.5))
                    .color(theme::QUIET),
            );
            if widgets::link(ui, "Load a WAV file").clicked() {
                self.ask_for_file(ui, Purpose::ImpulseResponse, "");
            }
            if part.user_ir.is_some() && widgets::link(ui, "Use the built-in cabinet").clicked() {
                self.session.clear_ir(index);
            }
        });
        if !self.forms.message.is_empty() && self.sheet.is_none() {
            let text = self.forms.message.clone();
            ui.label(
                egui::RichText::new(text)
                    .font(theme::text(13.0))
                    .color(theme::QUIET),
            );
        }
    }
}

/// A line of text to type into, with its name above.
fn field(ui: &mut Ui, name: &str, text: &mut String, hint: &str) -> egui::Response {
    let label = ui.label(
        egui::RichText::new(name)
            .font(theme::text(13.0))
            .color(SHEET_QUIET),
    );
    let edit = egui::TextEdit::singleline(text)
        .hint_text(hint)
        .desired_width(f32::INFINITY)
        .margin(vec2(8.0, 7.0));
    let response = ui.add(edit).labelled_by(label.id);
    widgets::focus_ring(ui, &response, response.rect);
    response
}
