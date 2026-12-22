//! The test of a guitar: one position of the selector after the other, then the knobs.

use crate::guitar_test::{level_in_words, louder_than_usual, measure, summary};
use crate::theme::{self, INK, SHEET_QUIET};
use crate::widgets::{heading, link, note, primary, rule};
use crate::{Snapshot, Window};
use ampwright_session::{Guitar, Knobs, Measured, Voice};
use egui::{Align, Layout, RichText, Ui, vec2};

/// Time for four chords with a pause after each.
const SECONDS: f64 = 7.0;

#[derive(Default)]
pub struct Form {
    /// Name of the guitar the rest is about.
    of: String,
    open: bool,
    step: usize,
    pub(super) listening: bool,
    trouble: Option<&'static str>,
}

/// One recording of the test.
#[derive(Clone, Copy, PartialEq)]
enum Task {
    Voice(usize),
    VolumeHalf,
    ToneOff,
}

fn tasks(guitar: &Guitar) -> Vec<Task> {
    let voices = (0..guitar.voices.len()).map(Task::Voice);
    voices.chain([Task::VolumeHalf, Task::ToneOff]).collect()
}

/// The position that the knobs are tried with: the last one, which is the bridge.
fn reference(guitar: &Guitar) -> Option<Measured> {
    guitar.voices.last()?.measured
}

impl Task {
    fn title(self, guitar: &Guitar) -> String {
        match self {
            Self::Voice(i) => guitar.voices[i].pickup().label(),
            Self::VolumeHalf => "Volume at 5".into(),
            Self::ToneOff => "Tone at 0".into(),
        }
    }

    fn how(self, guitar: &Guitar) -> String {
        let bridge = guitar.voices.last().map(|v| v.pickup().label());
        let bridge = bridge.unwrap_or_default().to_lowercase();
        match self {
            Self::Voice(_) => {
                "Set the selector to this position and turn volume and tone all the way up.".into()
            }
            Self::VolumeHalf => {
                format!("Stay on {bridge}. Turn the volume to the middle and leave the tone up.")
            }
            Self::ToneOff => {
                format!("Stay on {bridge}. Turn the volume up again and the tone all the way down.")
            }
        }
    }

    fn result(self, guitar: &Guitar) -> Option<String> {
        let knobs = guitar.knobs.unwrap_or_default();
        match self {
            Self::Voice(i) => louder_than_usual(&guitar.voices[i]).map(level_in_words),
            Self::VolumeHalf => knobs.volume_half_db.map(|db| format!("{db:+.0} dB")),
            Self::ToneOff => knobs.tone_off_db.map(|db| format!("{db:+.0} dB of treble")),
        }
    }

    /// Writes what was heard into the guitar.
    fn keep(self, guitar: &mut Guitar, heard: Measured) {
        let reference = reference(guitar);
        let mut knobs = guitar.knobs.unwrap_or_default();
        match self {
            Self::Voice(i) => guitar.voices[i].measured = Some(heard),
            Self::VolumeHalf => {
                knobs.volume_half_db = reference.map(|r| heard.level_db - r.level_db);
            }
            Self::ToneOff => {
                knobs.tone_off_db = reference.map(|r| heard.treble_db - r.treble_db);
            }
        }
        guitar.knobs = Some(knobs).filter(|k| *k != Knobs::default());
    }
}

/// Whether every position has been heard.
pub fn is_tested(guitar: &Guitar) -> bool {
    guitar.voices.iter().all(|v: &Voice| v.measured.is_some())
}

impl Window {
    /// The test as a part of the page about guitars, folded away until it is wanted.
    pub(super) fn guitar_test(&mut self, ui: &mut Ui, shot: &Snapshot) {
        rule(ui);
        heading(ui, "Guitar test");
        let guitar = self.session.read(|s| s.active_guitar().cloned());
        let Some(guitar) = guitar.filter(|_| !self.forms.test.open) else {
            self.test(ui, shot);
            return;
        };
        let lines = summary(&guitar);
        if lines.is_empty() {
            note(
                ui,
                "Four chords in each position of the selector tell how loud and how bright your own pickups are.",
            );
        }
        for line in lines {
            ui.label(line);
        }
        let text = if is_tested(&guitar) {
            "Test it again"
        } else {
            "Test this guitar"
        };
        if link(ui, text).clicked() {
            self.forms.test.open = true;
        }
    }

    /// All steps of the test, with the current one open.
    pub(crate) fn test(&mut self, ui: &mut Ui, shot: &Snapshot) {
        let Some(guitar) = self.session.read(|s| s.active_guitar().cloned()) else {
            note(ui, "Choose or add a guitar first.");
            return;
        };
        if self.forms.test.of != guitar.name {
            let step = tasks(&guitar)
                .iter()
                .position(|t| t.result(&guitar).is_none());
            self.forms.test = Form {
                of: guitar.name.clone(),
                open: self.forms.test.open,
                step: step.unwrap_or(0),
                ..Form::default()
            };
        }
        if !shot.meters.running {
            note(
                ui,
                "The test needs the sound of your guitar, and no audio is running.",
            );
        }
        let tasks = tasks(&guitar);
        let voice = match tasks.get(self.forms.test.step) {
            Some(Task::Voice(i)) => Some(*i),
            // The knobs are tried with the last position; without a step left all are lit.
            Some(_) => guitar.voices.len().checked_sub(1),
            None => None,
        };
        self.pickups(ui, &guitar, voice);
        for (i, task) in tasks.iter().enumerate() {
            let current = i == self.forms.test.step;
            self.test_line(ui, &guitar, i, *task);
            if current {
                self.test_step(ui, shot, &guitar, *task, tasks.len());
            }
        }
        if is_tested(&guitar) {
            for line in summary(&guitar) {
                ui.label(line);
            }
        }
    }

    fn test_line(&mut self, ui: &mut Ui, guitar: &Guitar, i: usize, task: Task) {
        let current = i == self.forms.test.step;
        let title = task.title(guitar);
        ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            if current {
                ui.label(RichText::new(&title).font(theme::medium(14.0)).color(INK));
            } else if link(ui, &title).clicked() && !self.forms.test.listening {
                self.forms.test.step = i;
                self.forms.test.trouble = None;
            }
            if let Some(result) = task.result(guitar) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(result)
                            .font(theme::text(13.0))
                            .color(SHEET_QUIET),
                    );
                });
            }
        });
    }

    fn test_step(
        &mut self,
        ui: &mut Ui,
        shot: &Snapshot,
        guitar: &Guitar,
        task: Task,
        count: usize,
    ) {
        if self.forms.test.listening {
            ui.label("Play four full chords, as hard as you ever play, with a pause after each.");
            if self.progress(ui, SECONDS) {
                let interface = self.session.read(|s| s.interface.clone());
                let heard = self.session.heard(|x, rate| measure(x, rate, &interface));
                self.stop_measuring();
                match heard {
                    Some(Ok(heard)) => {
                        let mut guitar = guitar.clone();
                        task.keep(&mut guitar, heard);
                        if let Err(e) = self.session.save_guitar(guitar) {
                            self.forms.message = format!("The guitar could not be saved: {e}");
                        }
                        self.forms.test.step = (self.forms.test.step + 1).min(count);
                        self.forms.test.open = self.forms.test.step < count;
                    }
                    Some(Err(trouble)) => self.forms.test.trouble = Some(trouble.text()),
                    None => {}
                }
            }
            return;
        }
        note(ui, task.how(guitar));
        if let Some(trouble) = self.forms.test.trouble {
            ui.label(trouble);
        }
        // The knobs are compared with the open position, so that one comes first.
        let possible = matches!(task, Task::Voice(_)) || reference(guitar).is_some();
        if !possible {
            note(ui, "The bridge position has to be heard first.");
        }
        ui.add_enabled_ui(possible && shot.meters.running, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_size(vec2(0.0, 40.0));
                if primary(ui, "Listen").clicked() {
                    self.forms.test.trouble = None;
                    self.forms.test.listening = true;
                    self.begin_listening(SECONDS);
                }
            });
        });
    }
}
