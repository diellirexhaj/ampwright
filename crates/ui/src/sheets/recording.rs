//! A tone from a recording: open a file, mark the guitar, let the app look for the tone.

use super::{Purpose, field};
use crate::objects::{Control, Unit};
use crate::theme::{self, ACCENT, INK, LINE, QUIET, SHEET_SUNKEN};
use crate::widgets::{self, heading, link, note, option, primary, rule, slider};
use crate::{Host, Snapshot, Window};
use ampwright_engine::model::{ChainSettings, Pickup, PickupPosition, PickupType};
use ampwright_presets::{Confidence, License, Origin, Part, Preset, Role, Sound, ToneInfo};
use ampwright_session::{Performance, SaveTone};
use ampwright_tonematch::{
    Clip, Match, MatchError, Place, SHORTEST, Side, Start, Verdict, find, step_back,
};
use egui::{Context, Rect, Response, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

/// Seconds that are marked at first, and the most that can be.
const LENGTH: f64 = 10.0;
const LONGEST: f64 = 20.0;
/// Lines in the outline of the recording. The page is twice as many points wide, so there is the
/// same gap between all of them.
const LINES: usize = 217;
/// From here on there is so much besides the guitar that the result will be poor.
const CROWDED: f64 = 0.5;
/// Key of the tone on trial. It is in no library.
pub(super) const TRIAL: &str = "trial/from-a-recording";

struct Opened {
    name: String,
    clip: Arc<Clip>,
    stereo: bool,
    outline: Vec<f32>,
    place: Place,
    side: Side,
    /// How much there is besides a guitar, and for which place and side that was worked out.
    company: (Place, Side, f64),
}

impl Opened {
    fn load(path: &Path) -> Result<Self, String> {
        let clip = Clip::load(path)?;
        if clip.seconds() < SHORTEST {
            return Err(format!(
                "This recording is too short. It takes at least {SHORTEST:.0} seconds."
            ));
        }
        let place = clip.quietest_company(Side::Both, LENGTH);
        let side = Side::Both;
        Ok(Self {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            stereo: clip.is_stereo(),
            outline: clip.outline(LINES),
            company: (place, side, clip.company(place, side)),
            clip: Arc::new(clip),
            place,
            side,
        })
    }

    /// Is there more than a guitar?
    fn is_crowded(&mut self) -> bool {
        if (self.company.0, self.company.1) != (self.place, self.side) {
            let company = self.clip.company(self.place, self.side);
            self.company = (self.place, self.side, company);
        }
        self.company.2 > CROWDED
    }
}

/// A search on a thread of its own. It ends when nobody waits for it any more.
struct Work {
    /// In thousandths.
    progress: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    answer: Receiver<Result<Match, MatchError>>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

#[derive(Default)]
pub struct Form {
    opening: Option<Receiver<Result<Opened, String>>>,
    opened: Option<Opened>,
    /// Why there is no recording or no tone.
    trouble: Option<String>,
    /// The pickup on the player's guitar, as far as it is not known from their profile.
    pickup: Option<Pickup>,
    /// The pickup is being chosen.
    choosing: bool,
    /// What was used last with the keyboard is gone. Its place is taken by the next step.
    follow: bool,
    /// There is something new at the end of the page, which may lie below the window.
    reveal: bool,
    work: Option<Work>,
    found: Option<Match>,
    /// That tone is on, as far as nothing else was opened since.
    tried: bool,
    /// What was on before the tone that was found.
    before: Option<Performance>,
    name: String,
}

const fn seconds(id: &'static str, min: f32, max: f32) -> Control {
    Control {
        id,
        label: id,
        min,
        max,
        log: false,
        unit: Unit::Seconds,
        get: |_| 0.0,
        set: |_, _| {},
    }
}

/// The tone that was found, as the library has them.
fn preset(chain: ChainSettings) -> Preset {
    let mut part = Part {
        id: "main".into(),
        name: "Main".into(),
        player: None,
        role: Role::Rhythm,
        // Once the player has listened and saves it, it is one set by ear.
        confidence: Confidence::Estimated,
        gear: None,
        sources: Vec::new(),
        tips: None,
        tuning: None,
        capo: None,
        user_ir: None,
        chain,
    };
    if part.sounds().contains(&Sound::Clean) {
        part.role = Role::Clean;
    }
    Preset {
        key: TRIAL.into(),
        origin: Origin::User,
        title: "Tone from a recording".into(),
        artist: None,
        year: None,
        tuning: None,
        capo: None,
        reference_hz: None,
        guitars: Vec::new(),
        genres: Vec::new(),
        tone: Some(ToneInfo {
            author: None,
            license: License::default(),
            description: Some(DESCRIPTION.into()),
        }),
        parts: vec![part],
    }
}

const DESCRIPTION: &str = "Found by comparing with a recording.";

/// The gear in a few words.
fn gear(s: &ChainSettings) -> String {
    let drive = if s.drive.on {
        format!("{} into ", s.drive.model.label())
    } else {
        String::new()
    };
    format!(
        "{drive}{} with the gain at {:.0}, {} cabinet.",
        s.amp.model.label(),
        s.amp.gain,
        s.cab.model.label()
    )
}

impl Window {
    pub(super) fn recording(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        self.take_answers();
        ui.label("Looks for the amp, the gain and the cabinet that come closest to a guitar on a recording.");
        note(
            ui,
            "This works with a distorted guitar on its own. With a full band it does not, and with clean sounds not yet. The recording stays on this computer.",
        );
        ui.add_space(6.0);
        let form = &self.forms.recording;
        if form.opening.is_some() {
            ui.label("Opening the recording…");
        } else if let Some(opened) = &form.opened {
            let length = opened.clip.seconds();
            let name = format!(
                "{}, {}:{:02}",
                opened.name,
                length as u32 / 60,
                length as u32 % 60
            );
            let mut another = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                let name = egui::RichText::new(name);
                let name = name.font(theme::medium(15.0)).color(INK);
                // A long name must not push the way to another one out of the window.
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width() - 160.0);
                    ui.add(egui::Label::new(name).truncate());
                });
                another = link(ui, "Open another one").clicked();
            });
            if another {
                self.ask_for_file(ui, Purpose::Recording, "");
            }
        } else if primary(ui, "Open an MP3 or WAV file").clicked() {
            self.ask_for_file(ui, Purpose::Recording, "");
        }
        if let Some(trouble) = &self.forms.recording.trouble {
            ui.label(trouble);
        }
        if self.forms.recording.opened.is_some() {
            // What comes and goes in one section must not take the keyboard away from the next.
            ui.scope(|ui| self.passage(ui, shot, host));
            ui.scope(|ui| self.own_pickup(ui, shot));
            self.search(ui, shot);
            let top = ui.cursor().min;
            let reveal = std::mem::take(&mut self.forms.recording.reveal);
            self.found(ui, shot, host);
            if reveal {
                let end = ui.min_rect().max;
                ui.scroll_to_rect(Rect::from_min_max(top, end), None);
            }
        }
    }

    /// Reads a file on a thread of its own.
    pub(super) fn open_recording(&mut self, ctx: &Context, path: PathBuf) {
        self.session.stop_recording();
        let (send, receive) = channel();
        let ctx = ctx.clone();
        let started = std::thread::Builder::new()
            .name("ampwright-recording".into())
            .spawn(move || {
                step_back();
                let _ = send.send(Opened::load(&path));
                ctx.request_repaint();
            });
        let form = &mut self.forms.recording;
        form.work = None;
        form.found = None;
        form.opened = None;
        form.trouble = None;
        form.opening = started.is_ok().then_some(receive);
    }

    fn take_answers(&mut self) {
        let form = &mut self.forms.recording;
        match form.opening.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => {
                form.opening = None;
                match result {
                    Ok(opened) => form.opened = Some(opened),
                    Err(e) => form.trouble = Some(e),
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                form.opening = None;
                form.trouble = Some("The recording could not be read.".into());
            }
            _ => {}
        }
        match form.work.as_ref().map(|w| w.answer.try_recv()) {
            Some(Ok(result)) => {
                form.work = None;
                form.reveal = true;
                match result {
                    Ok(found) => {
                        form.found = Some(found);
                        form.tried = false;
                    }
                    Err(e) => form.trouble = Some(e.to_string()),
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                form.work = None;
                form.trouble = Some("The search did not work.".into());
            }
            _ => {}
        }
    }

    /// Which part of the recording is listened to.
    fn passage(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        heading(ui, "The part with the guitar");
        note(ui, "Mark a part in which only the guitar plays.");
        let at = self.session.recording_at().filter(|_| shot.meters.running);
        let form = &mut self.forms.recording;
        let Some(opened) = &mut form.opened else {
            return;
        };
        let whole = opened.clip.seconds();
        let before = (opened.place, opened.side);
        outline(ui, opened, at);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            let width = (ui.available_width() - 24.0) / 2.0;
            let last = (whole - opened.place.length).max(0.1) as f32;
            let start = seconds("start", 0.0, last);
            let from = opened.place.from as f32;
            let turned = slider(ui, &start, "Start of the part", "Starts at", from, width);
            if let Some(v) = turned.value {
                opened.place.from = v as f64;
            }
            let length = seconds("length", SHORTEST as f32, whole.min(LONGEST) as f32);
            if length.max > length.min {
                let long = opened.place.length as f32;
                let turned = slider(ui, &length, "Length of the part", "Length", long, width);
                if let Some(v) = turned.value {
                    opened.place.length = v as f64;
                }
            }
        });
        opened.place.from = opened.place.from.min(whole - opened.place.length).max(0.0);
        if opened.stereo {
            ui.horizontal(|ui| {
                ui.label("Listen to");
                for side in Side::ALL {
                    if option(ui, side.label(), opened.side == side).clicked() {
                        opened.side = side;
                    }
                }
            });
        }
        if opened.is_crowded() {
            ui.label(
                "There seems to be more than a guitar in this part. The result will not be good.",
            );
        }
        let moved = before != (opened.place, opened.side);
        if moved {
            // The result belongs to another part.
            form.found = None;
            form.work = None;
            form.trouble = None;
            self.session.stop_recording();
        }
        if !shot.meters.running {
            self.no_audio(ui, host);
        } else if at.is_some() {
            if link(ui, "Stop the recording").clicked() {
                self.session.stop_recording();
            }
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        } else if link(ui, "Play this part").clicked() {
            self.play_part();
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
    }

    fn play_part(&self) {
        if let Some(opened) = &self.forms.recording.opened {
            let (left, right) = opened.clip.stereo(opened.place);
            let (left, right) = match opened.side {
                Side::Both => (left, right),
                Side::Left => (left, left),
                Side::Right => (right, right),
            };
            self.session.play_recording(left, right, opened.clip.rate());
        }
    }

    /// The tone has to come out right with the player's guitar and not with the recorded one.
    fn own_pickup(&mut self, ui: &mut Ui, shot: &Snapshot) {
        heading(ui, "The pickup you play");
        let form = &mut self.forms.recording;
        let mut pickup = form.pickup.or(shot.source).unwrap_or_default();
        if !form.choosing {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                ui.label(pickup.label());
                let change = link(ui, "Change the pickup");
                if change.clicked() {
                    form.choosing = true;
                    form.follow = change.has_focus();
                }
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for kind in PickupType::ALL {
                let choice = option(ui, kind.label(), pickup.kind == *kind);
                follow(&mut form.follow, &choice);
                if choice.clicked() {
                    pickup.kind = *kind;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for position in PickupPosition::ALL {
                if option(ui, position.label(), pickup.position == *position).clicked() {
                    pickup.position = *position;
                }
            }
        });
        let pickup = Pickup::new(pickup.kind, pickup.position);
        if pickup != form.pickup.or(shot.source).unwrap_or_default() {
            form.pickup = Some(pickup);
            form.found = None;
            form.work = None;
        }
    }

    fn search(&mut self, ui: &mut Ui, shot: &Snapshot) {
        rule(ui);
        let form = &mut self.forms.recording;
        if let Some(work) = &form.work {
            ui.label("Searching. You can go on playing.");
            let t = work.progress.load(Relaxed) as f32 / 1000.0;
            widgets::progress(ui, "Searching", t);
            let stop = link(ui, "Stop");
            follow(&mut form.follow, &stop);
            if stop.clicked() {
                form.work = None;
            }
            // Whatever comes next takes the keyboard over.
            form.follow = stop.has_focus();
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        } else if !form.found.as_ref().is_some_and(is_offered) {
            let start = primary(ui, "Find the tone");
            follow(&mut form.follow, &start);
            if start.clicked() {
                form.follow = start.has_focus();
                self.start_search(ui.ctx(), shot);
            }
        }
    }

    fn start_search(&mut self, ctx: &Context, shot: &Snapshot) {
        let form = &mut self.forms.recording;
        form.trouble = None;
        form.found = None;
        let Some(opened) = &form.opened else { return };
        let (clip, place, side) = (opened.clip.clone(), opened.place, opened.side);
        let pickup = form.pickup.or(shot.source).unwrap_or_default();
        // The tone that is on is what has to be beaten.
        let start = shot.performance.current().part.chain;
        let ir = self.session.user_ir(start.cab.user_ir, 48_000.0);
        let progress = Arc::new(AtomicU32::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (send, answer) = channel();
        let ctx = ctx.clone();
        let started = std::thread::Builder::new()
            .name("ampwright-search".into())
            .spawn({
                let (progress, stop) = (progress.clone(), stop.clone());
                move || {
                    step_back();
                    let step = |t: f32| progress.store((t * 1000.0) as u32, Relaxed);
                    let recording = clip.excerpt(place, side);
                    let start = Start {
                        settings: start,
                        ir: ir.as_ref().map(|ir| &ir[..]),
                    };
                    let _ = send.send(find(&recording, pickup, start, &step, &stop));
                    ctx.request_repaint();
                }
            });
        form.work = started.is_ok().then_some(Work {
            progress,
            stop,
            answer,
        });
    }

    fn found(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        let form = &mut self.forms.recording;
        if shot.performance.preset.key != TRIAL {
            // Something else was opened in the meantime.
            form.before = None;
            form.tried = false;
        }
        let found = form.found.clone();
        // With a band around the guitar the search fits the tone to all of it.
        let crowded = form.opened.as_mut().is_some_and(Opened::is_crowded);
        if let Some(found) = &found {
            let (title, text) = match found.verdict {
                Verdict::Close | Verdict::Rough if crowded => (
                    "Probably not the tone of the guitar",
                    "There is more than a guitar in this part, and the tone was fitted to all of it.",
                ),
                Verdict::Clean | Verdict::NotCloser if crowded => (
                    "Nothing found",
                    "There is more than a guitar in this part, so its tone cannot be told. Nothing was changed.",
                ),
                Verdict::Close => ("Found", "This tone comes close to the recording."),
                Verdict::Rough => (
                    "Nothing that comes close",
                    "The best tone that was found is still clearly different from the recording. Another part of it may work better.",
                ),
                Verdict::Clean => (
                    "This sounds clean or nearly clean",
                    "Sounds with little or no distortion cannot be found well enough yet, so nothing was changed.",
                ),
                Verdict::NotCloser => (
                    "Nothing better found",
                    "No tone was clearly closer to the recording than the one you have. Nothing was changed.",
                ),
            };
            heading(ui, title);
            ui.label(text);
        }
        let offered = found.filter(is_offered);
        if let Some(found) = &offered {
            note(ui, gear(&found.settings));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if let Some(found) = offered.as_ref().filter(|_| !self.forms.recording.tried) {
                let play = match found.verdict {
                    Verdict::Close if !crowded => primary(ui, "Play it"),
                    _ => link(ui, "Try it anyway"),
                };
                follow(&mut self.forms.recording.follow, &play);
                if play.clicked() {
                    self.forms.recording.follow = play.has_focus();
                    self.try_out(shot, found, host);
                }
            }
            let form = &mut self.forms.recording;
            if shot.performance.preset.key == TRIAL && form.before.is_some() {
                let back = link(ui, "Back to the tone before");
                follow(&mut form.follow, &back);
                if back.clicked()
                    && let Some(before) = form.before.take()
                {
                    form.follow = back.has_focus();
                    form.tried = false;
                    self.session.play_with(before);
                    host.edited();
                }
            }
        });
        if offered.is_some() && self.forms.recording.tried {
            self.save_found(ui);
        }
    }

    fn save_found(&mut self, ui: &mut Ui) {
        ui.label("It is on now. Play your guitar, and play the recording above to compare.");
        heading(ui, "Save as my tone");
        let form = &mut self.forms.recording;
        field(ui, "Name", &mut form.name, "My tone from a recording");
        let ready = !form.name.trim().is_empty();
        if ui
            .add_enabled_ui(ready, |ui| primary(ui, "Save"))
            .inner
            .clicked()
        {
            let save = SaveTone {
                name: self.forms.recording.name.clone(),
                description: Some(DESCRIPTION.into()),
                ..SaveTone::default()
            };
            self.forms.message = match self.session.save_tone(save) {
                Ok(_) => "Saved. You find it in the library under Mine.".into(),
                Err(e) => format!("Not saved: {e}"),
            };
        }
        note(ui, "Only the settings are saved, nothing of the recording.");
    }

    fn try_out(&mut self, shot: &Snapshot, found: &Match, host: &mut dyn Host) {
        let form = &mut self.forms.recording;
        // After a second try the way still leads back to the player's own tone.
        if form.before.is_none() {
            form.before = Some(shot.performance.clone());
        }
        form.tried = true;
        form.reveal = true;
        let preset = Arc::new(preset(found.settings));
        self.session.play_with(Performance::new(preset));
        host.edited();
    }
}

/// Is there a tone that is better than the one before?
fn is_offered(found: &Match) -> bool {
    matches!(found.verdict, Verdict::Close | Verdict::Rough)
}

/// Gives the keyboard to `next` when it comes in place of what was used last.
fn follow(waiting: &mut bool, next: &Response) {
    if std::mem::take(waiting) {
        next.request_focus();
    }
}

/// The recording as a row of lines, the marked part darker. A click moves the part there.
fn outline(ui: &mut Ui, opened: &mut Opened, at: Option<f64>) {
    let size = vec2(ui.available_width(), 64.0);
    let whole = opened.clip.seconds();
    let place = opened.place;
    // The sliders below do the same for the keyboard, so this one takes no focus.
    let (rect, mouse) = ui.allocate_exact_size(size, Sense::CLICK | Sense::DRAG);
    mouse.widget_info(|| {
        WidgetInfo::labeled(
            egui::Role::Image,
            true,
            "Outline of the recording. Click to move the marked part",
        )
    });
    if let Some(pointer) = mouse.interact_pointer_pos()
        && (mouse.clicked() || mouse.dragged())
    {
        let t = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
        let last = (whole - place.length).max(0.0);
        opened.place.from = (t * whole - place.length / 2.0).clamp(0.0, last);
    }
    let x = |seconds: f64| rect.left() + rect.width() * (seconds / whole) as f32;
    let place = opened.place;
    let marked =
        Rect::from_x_y_ranges(x(place.from)..=x(place.from + place.length), rect.y_range());
    let painter = ui.painter();
    painter.rect_filled(marked, 0, SHEET_SUNKEN);
    let loudest = opened.outline.iter().fold(1e-6f32, |m, x| m.max(*x));
    let step = rect.width() / opened.outline.len() as f32;
    for (i, peak) in opened.outline.iter().enumerate() {
        let x = rect.left() + (i as f32 + 0.5) * step;
        let half = (peak / loudest * rect.height() * 0.46).max(0.5);
        let color = if marked.x_range().contains(x) {
            ACCENT
        } else {
            QUIET.gamma_multiply(0.45)
        };
        let y = rect.center().y;
        painter.vline(x, y - half..=y + half, Stroke::new(1.0, color));
    }
    painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, LINE));
    if let Some(at) = at {
        let x = x((place.from + at).min(whole));
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(1.5, INK),
        );
    }
}
