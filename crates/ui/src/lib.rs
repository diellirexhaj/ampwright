//! The window of Ampwright: a quiet gallery in which the current tone is the exhibition.
//!
//! The same code runs in the plugin and in the app. What differs between them is behind
//! [`Host`].

#![forbid(unsafe_code)]

mod assets;
mod delay;
mod gallery;
mod guitar_test;
mod level;
mod listening;
mod manifest;
mod objects;
pub mod offscreen;
mod pickups;
mod sheets;
mod start;
mod theme;
mod view;
mod widgets;

use ampwright_engine::model::Pickup;
use ampwright_engine::tuning::Tuning;
use ampwright_session::{
    Adjust, AudioPrefs, Control, MeterView, Performance, Prefs, Retuning, Session, Trigger,
};
use egui::{Context, Key, Rect, Ui, Vec2, pos2};

pub use delay::{Delay, Hint};
pub use objects::Object;
pub use sheets::Sheet;
pub use start::Step as StartStep;
pub use theme::STAGE;

/// Devices as the settings show them. Only the app has them; a plugin gets its audio from the
/// host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioView {
    /// Name and number of channels.
    pub inputs: Vec<(String, u16)>,
    pub outputs: Vec<String>,
    pub midi_inputs: Vec<String>,
    pub running: bool,
    /// What is running, or why it is not.
    pub status: String,
    /// Inputs that are microphones, which howl when the sound comes out of loudspeakers.
    pub microphones: Vec<String>,
    /// Time from the string to the sound.
    pub delay: Option<Delay>,
    /// What would make it shorter.
    pub hint: Option<Hint>,
    /// Times that the sound broke off because the input came too late.
    pub gaps: u32,
}

/// What the window needs from the program around it.
pub trait Host {
    fn is_plugin(&self) -> bool;
    /// The controls on top of the tone.
    fn adjust(&self) -> Adjust;
    fn set_control(&mut self, control: Control, value: f32);
    fn set_bypass(&mut self, bypass: bool);
    /// The tone was edited. A plugin tells its host that the project has changed.
    fn edited(&mut self) {}
    /// Another step of the song is on, for the "part" parameter of a plugin.
    fn step_changed(&mut self, _step: usize) {}
    fn audio(&mut self) -> Option<AudioView> {
        None
    }
    fn start_audio(&mut self, _devices: &AudioPrefs) {}
    fn stop_audio(&mut self) {}
    /// Changes the size of the window, 1.0 being 1200 x 760.
    fn set_scale(&mut self, _scale: f32) {}
    /// Makes the stage fill the window.
    fn fit(&mut self, ctx: &Context) {
        let pixels = ctx.content_rect().size() * ctx.pixels_per_point();
        let screen = ctx.pixels_per_point() / ctx.zoom_factor();
        if let Some(zoom) = zoom_for(pixels, screen) {
            set_zoom(ctx, zoom);
        }
    }
}

/// Everything that one frame shows, taken from the session at once.
pub(crate) struct Snapshot {
    pub performance: Performance,
    pub prefs: Prefs,
    pub meters: MeterView,
    pub adjust: Adjust,
    pub guitar: Option<String>,
    /// The player's own pickup for the current part.
    pub source: Option<Pickup>,
    pub calibrated: bool,
    pub notices: Vec<String>,
    pub last_midi: Option<Trigger>,
    pub muted: bool,
    /// Whether the sustainer is on for the current part.
    pub sustains: bool,
    /// How the strings are tuned.
    pub strings: Tuning,
    /// How they get to the tuning that was chosen.
    pub retuning: Option<Retuning>,
}

impl Snapshot {
    fn take(session: &Session, host: &dyn Host) -> Self {
        // A host may look into the session for this, which must not happen inside `read`.
        let adjust = host.adjust();
        session.read(|s| Self {
            performance: s.performance.clone(),
            prefs: s.prefs.clone(),
            meters: s.meters,
            adjust,
            guitar: s.active_guitar().map(|g| g.name.clone()),
            source: s.source_for(s.performance.current_index()),
            calibrated: s.interface.measured,
            notices: s.notices.clone(),
            last_midi: s.last_midi,
            muted: s.muted,
            sustains: s.sustains(s.performance.current_index()),
            strings: s
                .active_guitar()
                .map_or_else(Tuning::standard, |g| g.strings()),
            retuning: s.retuning(s.performance.current_index()),
        })
    }
}

pub struct Window {
    session: Session,
    assets: assets::Assets,
    /// The object in the close-up, or the last one while the view goes back.
    object: Object,
    close: bool,
    sheet: Option<Sheet>,
    /// The pages of the first run, while they are open.
    start: Option<start::Step>,
    forms: sheets::Forms,
    step_seen: usize,
    /// Number of frames drawn, to see that nothing is drawn when nothing moves.
    frames: u64,
}

impl Window {
    pub fn new(ctx: &Context, session: Session) -> Self {
        theme::install(ctx);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let (step_seen, first_run_done) =
            session.read(|s| (s.performance.step, s.prefs.first_run_done));
        Self {
            assets: assets::Assets::new(ctx),
            object: Object::Amp,
            close: false,
            sheet: None,
            start: (!first_run_done).then_some(start::Step::Interface),
            forms: sheets::Forms::new(&session),
            session,
            step_seen,
            frames: 0,
        }
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// True while pictures are on their way.
    pub fn is_loading(&self) -> bool {
        self.assets.is_loading()
    }

    /// Memory of the decoded pictures.
    pub fn picture_bytes(&self) -> usize {
        self.assets.bytes()
    }

    /// Brings an object forward.
    pub fn open(&mut self, object: Object) {
        self.object = object;
        self.close = true;
        self.sheet = None;
    }

    /// Goes back to the whole room.
    pub fn close(&mut self) {
        self.close = false;
    }

    /// Opens or closes the pages of the first run.
    pub fn open_start(&mut self, step: Option<StartStep>) {
        self.start = step;
    }

    pub fn open_sheet(&mut self, sheet: Option<Sheet>) {
        self.sheet = sheet;
    }

    pub fn show(&mut self, ui: &mut Ui, host: &mut dyn Host) {
        self.frames += 1;
        host.fit(ui.ctx());
        self.assets.begin_frame(ui.ctx());
        if self.session.take_tuner_request() {
            self.toggle_sheet(Sheet::Tuner);
        }
        let shot = Snapshot::take(&self.session, host);
        if shot.performance.step != self.step_seen {
            self.step_seen = shot.performance.step;
            host.step_changed(self.step_seen);
        }
        let window = ui.max_rect();
        let stage =
            Rect::from_center_size(pos2(window.center().x, window.top() + STAGE.y / 2.0), STAGE);
        self.tend_tuner(ui, &shot);
        if let Some(step) = self.start {
            self.start_page(ui, stage, &shot, host, step);
            return;
        }
        self.keys(ui, &shot, host);
        self.view(ui, stage, &shot, host);
        self.sheets(ui, stage, &shot, host);
    }

    fn toggle_sheet(&mut self, sheet: Sheet) {
        self.sheet = (self.sheet != Some(sheet)).then_some(sheet);
    }

    fn keys(&mut self, ui: &Ui, shot: &Snapshot, host: &mut dyn Host) {
        let ctx = ui.ctx();
        // Somebody is typing a name or a search.
        let typing = ctx.egui_wants_keyboard_input();
        let nothing_focused = ctx.memory(|m| m.focused().is_none());
        let pressed = |key| ctx.input(|i| i.key_pressed(key));
        if pressed(Key::Escape) {
            if self.sheet == Some(Sheet::Library) && self.forms.stop_choosing() {
                // Back to the list first.
            } else if self.sheet.is_some() {
                self.sheet = None;
            } else {
                self.close = false;
            }
        }
        if pressed(Key::PageDown) {
            self.session.next();
        }
        if pressed(Key::PageUp) {
            self.session.previous();
        }
        if typing && !nothing_focused {
            return;
        }
        // A DAW has its own use for the space bar and the letters, and gets them as well.
        if host.is_plugin() {
            return;
        }
        // Space also presses whatever has the focus, so it only steps on when nothing has.
        if nothing_focused && pressed(Key::Space) {
            self.session.next();
        }
        if ctx.input(|i| i.modifiers.is_none()) {
            for (step, key) in NUMBERS.into_iter().enumerate() {
                if pressed(key) {
                    self.session.go_to(step);
                }
            }
        }
        if pressed(Key::S) {
            self.session.switch_sustain();
        }
        if pressed(Key::T) {
            self.toggle_sheet(Sheet::Tuner);
        }
        if pressed(Key::B) {
            host.set_bypass(!shot.adjust.bypass);
        }
    }

    /// Changes the tone of the current part.
    fn edit(
        &self,
        shot: &Snapshot,
        host: &mut dyn Host,
        change: impl FnOnce(&mut ampwright_engine::model::ChainSettings),
    ) {
        self.session.edit(shot.performance.current_index(), change);
        host.edited();
    }
}

impl Drop for Window {
    /// A closed window must not leave the amp silent, nor a recording sounding.
    fn drop(&mut self) {
        self.session.stop_recording();
        self.close_tuner();
        self.stop_measuring();
    }
}

const NUMBERS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

/// The zoom with which the stage fills a window in one direction. `screen` is the number of
/// pixels that the system uses for one logical pixel.
pub fn zoom_for(pixels: Vec2, screen: f32) -> Option<f32> {
    let zoom = (pixels.x / STAGE.x).min(pixels.y / STAGE.y) / screen;
    Some(zoom).filter(|z| z.is_finite() && *z > 0.2)
}

/// Changes the zoom if the difference can be seen.
pub fn set_zoom(ctx: &Context, zoom: f32) {
    if (zoom / ctx.zoom_factor() - 1.0).abs() > 0.002 {
        ctx.set_zoom_factor(zoom);
    }
}
