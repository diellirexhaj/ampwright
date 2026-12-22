//! The pages of the first run: from an unknown interface and an unknown guitar to a tone that
//! fits both. Every step can be skipped, and all of them are found again in the menu.

use crate::level::FROM_INTERFACE;
use crate::sheets::is_tested;
use crate::theme::{self, INK, MARGIN, QUIET, SHEET};
use crate::widgets::{caption, link, meter, note, option, primary, rule};
use crate::{Host, Sheet, Snapshot, Window};
use egui::{
    Align, Align2, CornerRadius, Id, Layout, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder,
    pos2, vec2,
};

const WIDTH: f32 = 620.0;
const PAD: f32 = 44.0;
/// Where amp and cabinet stand, in the middle of what the pages leave free.
const EXHIBIT_X: f32 = 290.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Interface,
    Guitar,
    Level,
    Test,
}

impl Step {
    pub const ALL: [Self; 4] = [Self::Interface, Self::Guitar, Self::Level, Self::Test];

    /// A plugin gets its sound from the host, so there is no interface to choose.
    pub(crate) fn first(host: &dyn Host) -> Self {
        if host.is_plugin() {
            Self::Guitar
        } else {
            Self::Interface
        }
    }

    fn all(host: &dyn Host) -> &'static [Self] {
        if host.is_plugin() {
            &Self::ALL[1..]
        } else {
            &Self::ALL
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Interface => "Interface",
            Self::Guitar => "Guitar",
            Self::Level => "Level",
            Self::Test => "Guitar test",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Interface => "Where is your guitar plugged in?",
            Self::Guitar => "Which guitar do you play?",
            Self::Level => "How strong is its signal?",
            Self::Test => "What do its pickups do?",
        }
    }

    fn reason(self) -> &'static str {
        match self {
            Self::Interface => {
                "Choose the interface and the input on it, then start the audio and play something."
            }
            Self::Guitar => {
                "Every tone was made for a certain pickup. Knowing yours, the amp corrects the difference as far as that is possible. You can add as many guitars as you have."
            }
            Self::Level => {
                "Every interface passes on a different level. Measured once, a tone reacts to your picking the way its amp would."
            }
            Self::Test => {
                "Four chords in each position of the selector, then two for the knobs. Only a few numbers are kept, never the sound."
            }
        }
    }
}

impl Window {
    pub(crate) fn start_page(
        &mut self,
        ui: &mut Ui,
        stage: Rect,
        shot: &Snapshot,
        host: &mut dyn Host,
        step: Step,
    ) {
        let steps = Step::all(host);
        let step = if steps.contains(&step) {
            step
        } else {
            steps[0]
        };
        let window = ui.max_rect();
        // The same place in the room, seen from a little further to the right.
        let aside = vec2(EXHIBIT_X - stage.width() / 2.0, 0.0);
        self.background(ui, stage.translate(aside), shot, 0.0);
        self.still_life(ui, stage, shot, EXHIBIT_X);
        let left = stage.left() + MARGIN;
        for (y, text, font, color) in [
            (36.0, "Ampwright", theme::medium(14.0), INK),
            (92.0, "Your sound first", theme::display(40.0), INK),
            (
                146.0,
                "Four short steps, then you play.",
                theme::text(14.0),
                QUIET,
            ),
        ] {
            let at = pos2(left, stage.top() + y);
            let anchor = if y < 40.0 {
                Align2::LEFT_CENTER
            } else {
                Align2::LEFT_TOP
            };
            caption(ui, at, anchor, text, font, color, 480.0);
        }

        let panel = Rect::from_min_max(pos2(stage.right() - WIDTH, window.top()), window.max);
        ui.interact(panel, Id::unique("start ground"), Sense::click_and_drag());
        ui.painter().rect_filled(panel, CornerRadius::ZERO, SHEET);
        let inner = Rect::from_min_max(
            panel.min + vec2(PAD, 22.0),
            pos2(stage.right() - PAD, panel.bottom() - 18.0),
        );
        let area = |top: f32, bottom: f32| {
            Rect::from_min_max(
                pos2(inner.left(), inner.top() + top),
                pos2(inner.right(), inner.bottom() - bottom),
            )
        };
        let mut head = ui.new_child(UiBuilder::new().max_rect(area(0.0, 60.0)));
        self.step_names(&mut head, steps, step);
        head.add_space(16.0);
        head.label(
            RichText::new(step.title())
                .font(theme::display(28.0))
                .color(INK),
        );
        note(&mut head, step.reason());
        head.add_space(6.0);
        let top = head.min_rect().bottom() - inner.top();

        let body = area(top, 60.0);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(step)
                .max_rect(body)
                .layout(Layout::top_down(Align::Min)),
        );
        child.set_clip_rect(body.expand2(vec2(6.0, 2.0)));
        ScrollArea::vertical().id_salt(step).show(&mut child, |ui| {
            ui.set_width(ui.available_width() - 10.0);
            self.step_body(ui, shot, host, step);
        });

        let foot = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 48.0), inner.max);
        let mut foot = ui.new_child(UiBuilder::new().max_rect(foot));
        self.step_foot(&mut foot, shot, steps, step);
    }

    fn step_names(&mut self, ui: &mut Ui, steps: &[Step], step: Step) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 22.0;
            for (i, s) in steps.iter().enumerate() {
                let text = format!("{}  {}", i + 1, s.name());
                if option(ui, &text, *s == step).clicked() {
                    self.go_to_step(Some(*s));
                }
            }
        });
    }

    fn step_body(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host, step: Step) {
        let message = self.message().to_owned();
        if !message.is_empty() {
            note(ui, message);
            rule(ui);
        }
        match step {
            Step::Interface => {
                if let Some(audio) = host.audio() {
                    self.devices(ui, shot, host, &audio);
                    ui.add_space(12.0);
                    let width = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
                    let warning = shot.meters.clipped.then_some("clipping");
                    meter(
                        ui,
                        rect,
                        "Level from the interface",
                        FROM_INTERFACE,
                        shot.meters.input_db,
                        warning,
                    );
                    if audio.running && shot.meters.input_db < -70.0 {
                        note(
                            ui,
                            "Nothing arrives yet. Play a string: the line has to move. If it does not, try the other input and the guitar's volume knob.",
                        );
                    }
                }
            }
            Step::Guitar => {
                if self.choose_guitar(ui, host)
                    && let Some(guitar) = self.session().read(|s| s.active_guitar().cloned())
                {
                    ui.add_space(14.0);
                    self.pickups(ui, &guitar, None);
                }
            }
            Step::Level => {
                if !shot.meters.running {
                    note(ui, "No audio is running yet.");
                }
                if self.session().read(|s| s.interface.measured) {
                    ui.label("This interface has been measured.");
                }
                self.measure(ui, shot, host);
            }
            Step::Test => self.test(ui, shot),
        }
    }

    /// Whether a step has nothing left to do.
    fn is_done(&self, shot: &Snapshot, step: Step) -> bool {
        self.session().read(|s| match step {
            Step::Interface => shot.meters.running,
            Step::Guitar => s.guitar.is_some(),
            Step::Level => s.interface.measured || s.interface.figure_dbu.is_some(),
            Step::Test => s.active_guitar().is_some_and(is_tested),
        })
    }

    fn step_foot(&mut self, ui: &mut Ui, shot: &Snapshot, steps: &[Step], step: Step) {
        let at = steps.iter().position(|s| *s == step).unwrap_or(0);
        let next = steps.get(at + 1).copied();
        rule(ui);
        ui.horizontal(|ui| {
            ui.set_min_height(34.0);
            ui.spacing_mut().item_spacing.x = 22.0;
            if at > 0 && link(ui, "Back").clicked() {
                self.go_to_step(Some(steps[at - 1]));
            }
            if link(ui, "Skip the start page").clicked() {
                self.go_to_step(None);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let clicked = match (self.is_done(shot, step), next) {
                    (true, Some(_)) => primary(ui, "Next").clicked(),
                    (true, None) => primary(ui, "Choose a song").clicked(),
                    (false, Some(_)) => link(ui, "Skip this step").clicked(),
                    (false, None) => link(ui, "Choose a song").clicked(),
                };
                if clicked {
                    self.go_to_step(next);
                    if next.is_none() {
                        self.open_sheet(Some(Sheet::Library));
                    }
                }
            });
        });
    }

    fn go_to_step(&mut self, step: Option<Step>) {
        self.stop_measuring();
        self.start = step;
        if step.is_none() {
            self.session().save_prefs(|p| p.first_run_done = true);
        }
    }
}
