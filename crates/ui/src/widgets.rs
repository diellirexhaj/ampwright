//! The few controls everything is made of. Each one works with the mouse, with the keyboard
//! and for a screen reader.

use crate::manifest::Kind;
use crate::objects::Control;
use crate::theme::{self, ACCENT, INK, LINE, QUIET, SHEET_QUIET};
use egui::accesskit::{Action, ActionData};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, EventFilter, FontId, Id, Key, Pos2, Rect, Response,
    Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

/// Pixels of mouse movement from one end of a knob to the other.
const TRAVEL: f32 = 180.0;

/// The outline around whatever has the keyboard.
pub fn focus_ring(ui: &Ui, response: &Response, rect: Rect) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(2),
            Stroke::new(2.0, ACCENT),
            StrokeKind::Outside,
        );
    }
}

/// Text at a fixed place that a screen reader finds, too.
pub fn caption(
    ui: &mut Ui,
    at: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Rect {
    let galley = ui.painter().layout(text.to_owned(), font, color, width);
    let rect = anchor.anchor_size(at, galley.size());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui.interact(rect, id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter().galley(rect.min, galley, color);
    rect
}

/// A word that does something. `name` is what a screen reader says.
#[allow(clippy::too_many_arguments)]
pub fn word(
    ui: &mut Ui,
    id: Id,
    at: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    name: &str,
) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let rect = anchor.anchor_size(at, galley.size());
    let area = rect.expand2(vec2(6.0, ((28.0 - rect.height()) / 2.0).max(2.0)));
    let response = ui
        .interact(area, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    ui.painter().galley(rect.min, galley, color);
    if response.hovered() {
        underline(ui, rect, color);
    }
    focus_ring(ui, &response, area);
    response
}

pub fn underline(ui: &Ui, rect: Rect, color: Color32) {
    ui.painter()
        .hline(rect.x_range(), rect.bottom() + 1.0, Stroke::new(1.0, color));
}

/// A word in the flow of a sheet.
pub fn link(ui: &mut Ui, text: &str) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::medium(14.0), ACCENT);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x, 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let at = Align2::LEFT_CENTER.anchor_size(rect.left_center(), galley.size());
    let color = if ui.is_enabled() { ACCENT } else { SHEET_QUIET };
    ui.painter()
        .galley_with_override_text_color(at.min, galley, color);
    if response.hovered() {
        underline(ui, at, color);
    }
    focus_ring(ui, &response, rect.expand2(vec2(4.0, 0.0)));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// One of several choices, written out. The current one is marked by a line under it and not
/// by colour alone.
pub fn option(ui: &mut Ui, text: &str, current: bool) -> Response {
    let color = if current { INK } else { ACCENT };
    let font = if current {
        theme::medium(14.0)
    } else {
        theme::text(14.0)
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x, 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, current, text));
    let at = Align2::LEFT_CENTER.anchor_size(rect.left_center(), galley.size());
    ui.painter().galley(at.min, galley, color);
    if current {
        ui.painter()
            .hline(at.x_range(), at.bottom() + 2.0, Stroke::new(2.0, INK));
    } else if response.hovered() {
        underline(ui, at, color);
    }
    focus_ring(ui, &response, rect.expand2(vec2(4.0, 0.0)));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A switch with its state in words. Returns true when it was used.
pub fn toggle(ui: &mut Ui, text: &str, on: &mut bool) -> bool {
    let galley = ui.painter().layout(
        text.to_owned(),
        theme::text(14.0),
        INK,
        ui.available_width() - 64.0,
    );
    let height = galley.size().y.max(28.0);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 64.0, height), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    let state = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), state, text));
    let track = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(34.0, 18.0));
    let round = CornerRadius::same(9);
    let painter = ui.painter();
    if state {
        painter.rect_filled(track, round, ACCENT);
    } else {
        painter.rect_stroke(
            track,
            round,
            Stroke::new(1.5, SHEET_QUIET),
            StrokeKind::Inside,
        );
    }
    let knob = pos2(
        if state {
            track.right() - 9.0
        } else {
            track.left() + 9.0
        },
        track.center().y,
    );
    painter.circle_filled(knob, 5.5, if state { Color32::WHITE } else { SHEET_QUIET });
    let at =
        Align2::LEFT_CENTER.anchor_size(pos2(rect.left() + 46.0, rect.center().y), galley.size());
    painter.galley(at.min, galley, INK);
    focus_ring(ui, &response, rect.expand(2.0));
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// What happened to a dial in this frame.
#[derive(Default)]
pub struct Turned {
    pub value: Option<f32>,
    /// Double click: back to what the preset has.
    pub reset: bool,
}

/// The behaviour of a knob or a fader. Drawing it is up to the caller.
pub fn dial(
    ui: &Ui,
    response: &Response,
    kind: Kind,
    travel: f32,
    control: &Control,
    value: f32,
    name: &str,
) -> Turned {
    let id = response.id;
    let mut turned = Turned::default();
    let fine = if ui.input(|i| i.modifiers.shift) {
        0.2
    } else {
        1.0
    };
    let mut position = control.position(value);

    if response.double_clicked() {
        turned.reset = true;
    } else if response.dragged() {
        // The exact position is kept while dragging: values with steps would swallow slow
        // movements otherwise.
        let exact = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(position);
        let delta = response.drag_delta();
        let moved = if kind == Kind::Fader {
            -delta.y / travel.max(1.0)
        } else {
            (delta.x - delta.y) / TRAVEL
        };
        position = (exact + moved * fine).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(id, position));
        turned.value = Some(control.value(position));
    } else if response.drag_stopped() {
        ui.data_mut(|d| d.remove_temp::<f32>(id));
    }

    let mut steps = 0.0;
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..EventFilter::default()
                },
            );
        });
        ui.input(|i| {
            let presses = |a, b| (i.num_presses(a) + i.num_presses(b)) as f32;
            steps += presses(Key::ArrowUp, Key::ArrowRight);
            steps -= presses(Key::ArrowDown, Key::ArrowLeft);
            if i.key_pressed(Key::Home) {
                turned.value = Some(control.min);
            }
            if i.key_pressed(Key::End) {
                turned.value = Some(control.max);
            }
        });
    }
    if response.hovered() {
        let wheel = ui.input(|i| i.smooth_scroll_delta().y);
        steps += wheel / 25.0;
    }
    ui.input(|i| {
        steps += i.num_accesskit_action_requests(id, Action::Increment) as f32;
        steps -= i.num_accesskit_action_requests(id, Action::Decrement) as f32;
        for request in i.accesskit_action_requests(id, Action::SetValue) {
            if let Some(ActionData::NumericValue(v)) = request.data {
                turned.value = Some((v as f32).clamp(control.min, control.max));
            }
        }
    });
    if steps != 0.0 {
        // Values with whole steps need at least one of them to move at all.
        let step = control.step() * if control.step() > 0.02 { 1.0 } else { fine };
        turned.value = Some(control.value(position + steps * step));
    }
    if turned.value == Some(value) {
        turned.value = None;
    }

    let shown = turned.value.unwrap_or(value);
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), shown as f64, name));
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_min_numeric_value(control.min as f64);
        node.set_max_numeric_value(control.max as f64);
        node.set_numeric_value_step(((control.max - control.min) * control.step()) as f64);
        node.set_value(control.text(shown));
        for action in [Action::SetValue, Action::Increment, Action::Decrement] {
            node.add_action(action);
        }
    });
    turned
}

/// A horizontal slider with name and value, for sheets and fine settings.
/// `name` is the whole name for a screen reader, `label` what is written above the line.
pub fn slider(
    ui: &mut Ui,
    control: &Control,
    name: &str,
    label: &str,
    value: f32,
    width: f32,
) -> Turned {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
    let id = ui.make_persistent_id(("slider", name));
    let track = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 14.0), rect.right_bottom());
    let response = ui
        .interact(track.expand2(vec2(0.0, 6.0)), id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeHorizontal);
    let mut turned = dial(ui, &response, Kind::Knob, 0.0, control, value, name);
    if let Some(at) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked())
        && !turned.reset
    {
        let t = (at.x - track.left()) / track.width();
        turned.value = Some(control.value(t)).filter(|v| *v != value);
    }
    let shown = turned.value.unwrap_or(value);
    let painter = ui.painter();
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        label,
        theme::text(13.0),
        INK,
    );
    painter.text(
        rect.right_top(),
        Align2::RIGHT_TOP,
        control.text(shown),
        theme::medium(13.0),
        INK,
    );
    let y = track.center().y;
    painter.hline(track.x_range(), y, Stroke::new(1.0, SHEET_QUIET));
    let x = track.left() + track.width() * control.position(shown);
    painter.hline(track.left()..=x, y, Stroke::new(3.0, ACCENT));
    painter.rect_filled(
        Rect::from_center_size(pos2(x, y), vec2(6.0, 14.0)),
        CornerRadius::same(1),
        ACCENT,
    );
    focus_ring(ui, &response, track.expand2(vec2(4.0, 4.0)));
    turned
}

/// What a meter covers, in decibels.
#[derive(Clone, Copy)]
pub struct Scale {
    pub min: f32,
    pub max: f32,
    /// Where the peaks of hard playing belong.
    pub good: Option<(f32, f32)>,
}

impl Scale {
    /// Up to the most that a converter can take.
    pub const DIGITAL: Self = Self {
        min: -60.0,
        max: 0.0,
        good: None,
    };

    fn position(&self, db: f32) -> f32 {
        ((db - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    /// Where a level lies, for those who do not see the marks.
    fn verdict(&self, db: f32) -> &'static str {
        match self.good {
            Some((low, _)) if db < low => ", below the good range",
            Some((_, high)) if db > high => ", above the good range",
            Some(_) => ", in the good range",
            None => "",
        }
    }
}

/// A level as a thin line, with its number.
pub fn meter(ui: &mut Ui, rect: Rect, name: &str, scale: Scale, db: f32, warning: Option<&str>) {
    let id = ui.make_persistent_id(("meter", name));
    let response = ui.interact(rect, id, Sense::hover());
    let silent = db <= scale.min;
    let shown = if silent {
        "silent".to_owned()
    } else {
        format!("{db:.0} dB").replace("-0 ", "0 ")
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Meter, true, name));
    ui.ctx().accesskit_node_builder(id, |node| {
        let verdict = if silent { "" } else { scale.verdict(db) };
        node.set_value(warning.map_or_else(|| format!("{shown}{verdict}"), str::to_owned));
        node.set_min_numeric_value(scale.min as f64);
        node.set_max_numeric_value(scale.max as f64);
        node.set_numeric_value(db.clamp(scale.min, scale.max) as f64);
    });
    let painter = ui.painter();
    let y = rect.bottom() - 3.0;
    let x = |db: f32| rect.left() + rect.width() * scale.position(db);
    let color = if warning.is_some() { theme::ALARM } else { INK };
    painter.hline(rect.x_range(), y, Stroke::new(1.0, QUIET));
    if let Some((low, high)) = scale.good {
        let marks = Rect::from_x_y_ranges(x(low)..=x(high), y - 4.0..=y + 4.0);
        painter.rect_filled(marks, 0, QUIET.gamma_multiply(0.2));
        for end in [marks.left(), marks.right()] {
            painter.vline(end, marks.y_range(), Stroke::new(1.5, QUIET));
        }
    }
    painter.hline(rect.left()..=x(db), y, Stroke::new(3.0, color));
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        name,
        theme::text(12.0),
        INK,
    );
    painter.text(
        rect.right_top(),
        Align2::RIGHT_TOP,
        warning.map_or(shown, str::to_owned),
        theme::medium(12.0),
        color,
    );
}

/// A line that fills up, `t` running from 0 to 1.
pub fn progress(ui: &mut Ui, name: &str, t: f32) {
    let size = vec2(ui.available_width(), 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ProgressIndicator, true, name);
        info.value = Some(t as f64 * 100.0);
        info
    });
    let y = rect.center().y;
    let filled = Rect::from_min_max(
        pos2(rect.left(), y - 1.5),
        pos2(rect.left() + rect.width() * t, y + 1.5),
    );
    let painter = ui.painter();
    painter.hline(rect.x_range(), y, Stroke::new(1.0, LINE));
    painter.rect_filled(filled, 0, ACCENT);
}

/// A thin line across a sheet.
pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, LINE));
}

/// Small heading of a block in a sheet.
pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    let response = ui.label(
        egui::RichText::new(text)
            .font(theme::medium(15.0))
            .color(INK),
    );
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_role(Role::Heading));
}

/// Running text in a sheet.
pub fn note(ui: &mut Ui, text: impl Into<String>) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::text(13.0))
            .color(SHEET_QUIET),
    );
}

/// A filled button for the one thing a sheet is about.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let button = egui::Button::new(
        egui::RichText::new(text)
            .font(theme::medium(14.0))
            .color(Color32::WHITE),
    )
    .fill(ACCENT)
    .stroke(Stroke::NONE)
    .min_size(vec2(0.0, 34.0));
    let response = ui.add(button);
    focus_ring(ui, &response, response.rect.expand(2.0));
    response
}
