use crate::level::FROM_INTERFACE;
use crate::objects::Control;
use crate::objects::Unit;
use crate::theme::{self, INK};
use crate::widgets::{heading, link, meter, note, option, primary, rule, slider, toggle};
use crate::{Host, Snapshot, Window};
use ampwright_engine::calibration::{
    Calibration, NoiseReport, Problem, analyze_noise, analyze_strums, calibrate,
};
use ampwright_engine::model::{Pickup, PickupPosition, PickupType};
use ampwright_session::Control::InputLevel;
use ampwright_session::{Interface, Session};
use egui::{Rect, RichText, Sense, Ui, vec2};

/// Seconds of silence, and of strumming.
const SILENCE: f64 = 3.0;
const STRUMS: f64 = 9.0;

#[derive(Clone, Debug)]
enum Step {
    Ready,
    Silence,
    /// The noise is known, now the player is asked to play.
    Between(NoiseReport),
    Strums(NoiseReport),
    Done(Calibration, NoiseReport),
    Failed(Problem, Option<NoiseReport>),
}

pub struct Form {
    step: Step,
    /// Without a guitar profile the player says what pickup is on.
    kind: PickupType,
    use_figure: bool,
    figure: f32,
}

impl Form {
    pub fn new(session: &Session) -> Self {
        let figure = session.read(|s| s.interface.figure_dbu);
        Self {
            step: Step::Ready,
            kind: PickupType::Humbucker,
            use_figure: figure.is_some(),
            figure: figure.unwrap_or(12.0) as f32,
        }
    }
}

const FIGURE: Control = Control {
    id: "figure",
    label: "Maximum instrument level",
    min: 0.0,
    max: 24.0,
    log: false,
    unit: Unit::Decibel,
    get: |_| 0.0,
    set: |_, _| {},
};

impl Window {
    pub(super) fn input(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        // The numbers at the right end stay clear of the scroll bar.
        ui.set_max_width(ui.available_width() - 14.0);
        let (name, interface) = self
            .session
            .read(|s| (s.interface_name.clone(), s.interface.clone()));
        ui.label(RichText::new(&name).font(theme::medium(15.0)).color(INK));
        note(
            ui,
            if interface.measured {
                "Measured. The amp gets the level your guitar would give to a real one."
            } else {
                "Not measured yet. Until then the amp assumes a common interface with its gain at minimum."
            },
        );
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        let warning = shot.meters.clipped.then_some("clipping");
        meter(
            ui,
            rect,
            "Level from the interface",
            FROM_INTERFACE,
            shot.meters.input_db,
            warning,
        );
        if shot.meters.clipped {
            note(
                ui,
                "The signal is cut off before it gets here. Turn the gain down on the interface itself; the input level below cannot repair it.",
            );
        }
        ui.add_space(10.0);
        self.level_by_hand(ui, shot, host);
        rule(ui);

        if !shot.meters.running {
            self.no_audio(ui, host);
        }
        self.measure(ui, shot, host);

        rule(ui);
        heading(ui, "Without measuring");
        note(
            ui,
            "Many makers print a \"maximum input level\" for the instrument input, for example 12 dBu at minimum gain. If you know it, the level is right without playing a note.",
        );
        let form = &mut self.forms.input;
        let mut changed = toggle(
            ui,
            "I know the figure of my interface",
            &mut form.use_figure,
        );
        if form.use_figure {
            let width = ui.available_width();
            let t = slider(
                ui,
                &FIGURE,
                "Maximum instrument level in dBu",
                "Maximum instrument level in dBu",
                form.figure,
                width,
            );
            if let Some(v) = t.value {
                form.figure = (v * 2.0).round() / 2.0;
                changed = true;
            }
        }
        if changed {
            let figure = form.use_figure.then_some(form.figure as f64);
            let volts = match (figure, interface.measured) {
                (Some(dbu), _) => ampwright_engine::calibration::volts_from_dbu(dbu),
                (None, true) => interface.volts_at_full_scale,
                (None, false) => Interface::default().volts_at_full_scale,
            };
            self.session.save_interface(Interface {
                figure_dbu: figure,
                volts_at_full_scale: volts,
                ..interface
            });
        }

        heading(ui, "What this can and cannot do");
        note(
            ui,
            "It corrects the level, so that a tone reacts to your picking the way its amp would. It cannot repair a clipped signal: the gain on the interface has to stay low enough. And it cannot help when the guitar is plugged into a line or microphone input, which dulls the pickups. Use the input marked Inst or Hi-Z.",
        );
    }

    pub(crate) fn measure(&mut self, ui: &mut Ui, shot: &Snapshot, host: &mut dyn Host) {
        let running = shot.meters.running;
        let form = &mut self.forms.input;
        match form.step.clone() {
            Step::Ready => {
                heading(ui, "Measure the level");
                ui.label("Two short steps: a few seconds of silence, then a few hard chords. Turn the volume and tone knobs on the guitar all the way up first.");
                if let Some(pickup) = shot.source {
                    let pickup = pickup.label().to_lowercase();
                    ui.label(format!("Set the pickup selector to {pickup}."));
                } else {
                    note(ui, "Which pickup is switched on?");
                    ui.horizontal_wrapped(|ui| {
                        for kind in PickupType::ALL {
                            if option(ui, kind.label(), form.kind == *kind).clicked() {
                                form.kind = *kind;
                            }
                        }
                    });
                }
                ui.add_enabled_ui(running, |ui| {
                    if primary(ui, "Start").clicked() {
                        self.start_measuring(Step::Silence, SILENCE);
                    }
                });
            }
            Step::Silence => {
                heading(ui, "Be quiet");
                ui.label("Put your hand flat on the strings and keep still.");
                if self.progress(ui, SILENCE) {
                    let noise = self.session.heard(analyze_noise);
                    self.forms.input.step = match noise {
                        Some(Ok(noise)) => Step::Between(noise),
                        Some(Err(problem)) => Step::Failed(problem, None),
                        None => Step::Ready,
                    };
                }
            }
            Step::Between(noise) => {
                heading(ui, "Now play hard");
                ui.label(
                    "Six full chords, as hard as you ever play, each with a short pause after it.",
                );
                if primary(ui, "I am ready").clicked() {
                    self.start_measuring(Step::Strums(noise), STRUMS);
                }
            }
            Step::Strums(noise) => {
                heading(ui, "Play hard");
                ui.label("Full chords, as hard as you ever play, with a short pause after each.");
                if self.progress(ui, STRUMS) {
                    let strums = self
                        .session
                        .heard(|x, rate| analyze_strums(x, rate, &noise));
                    self.stop_measuring();
                    self.forms.input.step = match strums {
                        Some(Ok(strums)) => {
                            let form = &self.forms.input;
                            let pickup = shot
                                .source
                                .unwrap_or(Pickup::new(form.kind, PickupPosition::Bridge));
                            let figure = form.use_figure.then_some(form.figure as f64);
                            Step::Done(calibrate(&noise, &strums, pickup, figure), noise)
                        }
                        Some(Err(problem)) => Step::Failed(problem, Some(noise)),
                        None => Step::Ready,
                    };
                }
            }
            Step::Failed(problem, noise) => {
                heading(ui, "That did not work");
                ui.label(problem.text());
                if primary(ui, "Try again").clicked() {
                    match noise {
                        Some(noise) => self.start_measuring(Step::Strums(noise), STRUMS),
                        None => self.start_measuring(Step::Silence, SILENCE),
                    }
                }
            }
            Step::Done(result, noise) => {
                heading(ui, "Result");
                for advice in &result.advice {
                    ui.label(advice.text());
                }
                let by_hand = shot.adjust.get(InputLevel);
                if by_hand != 0.0 {
                    ui.label(format!(
                        "Your own input level of {by_hand:+.1} dB stays on top of what was measured."
                    ));
                    if link(ui, "Set it to 0 dB").clicked() {
                        host.set_control(InputLevel, 0.0);
                    }
                }
                let blocked = result.advice.iter().any(|a| a.is_blocking());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 20.0;
                    if !blocked && primary(ui, "Use this").clicked() {
                        self.session.save_interface(Interface {
                            volts_at_full_scale: result.volts_at_full_scale,
                            figure_dbu: self
                                .forms
                                .input
                                .use_figure
                                .then_some(self.forms.input.figure as f64),
                            noise_dbfs: Some(noise.peak_dbfs),
                            gate_db: Some(result.gate_threshold_db),
                            measured: true,
                            ..Interface::default()
                        });
                        self.forms.input.step = Step::Ready;
                    }
                    if link(ui, "Measure again").clicked() {
                        self.start_measuring(Step::Silence, SILENCE);
                    }
                });
            }
        }
    }

    fn start_measuring(&mut self, step: Step, seconds: f64) {
        self.begin_listening(seconds);
        self.forms.input.step = step;
    }

    /// Collects the input in silence: the player should hear nothing while the noise is
    /// measured, and hard chords do not have to be loud either.
    pub(super) fn begin_listening(&mut self, seconds: f64) {
        if !self.session.read(|s| s.muted) {
            self.session.set_muted(true);
            self.forms.muted_by_us = true;
        }
        self.session.listen(seconds + 1.0);
    }

    /// A line that fills up while the amp listens. Returns true at the end.
    pub(super) fn progress(&mut self, ui: &mut Ui, seconds: f64) -> bool {
        let heard = self
            .session
            .heard(|x, rate| x.len() as f64 / rate)
            .unwrap_or(0.0);
        let t = (heard / seconds).clamp(0.0, 1.0) as f32;
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        response.widget_info(|| {
            let mut info =
                egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, "Listening");
            info.value = Some(t as f64 * 100.0);
            info
        });
        let y = rect.center().y;
        let filled = Rect::from_min_max(
            egui::pos2(rect.left(), y - 1.5),
            egui::pos2(rect.left() + rect.width() * t, y + 1.5),
        );
        ui.painter()
            .hline(rect.x_range(), y, egui::Stroke::new(1.0, theme::LINE));
        ui.painter().rect_filled(filled, 0, theme::ACCENT);
        if link(ui, "Stop").clicked() {
            self.stop_measuring();
            return false;
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(50));
        heard >= seconds
    }

    /// Ends whatever is listening, finished or not.
    pub(crate) fn stop_measuring(&mut self) {
        let form = &mut self.forms.input;
        if matches!(form.step, Step::Silence | Step::Strums(_)) {
            form.step = Step::Ready;
        }
        self.forms.test.listening = false;
        self.session.stop_listening();
        if std::mem::take(&mut self.forms.muted_by_us) {
            self.session.set_muted(false);
        }
    }
}
