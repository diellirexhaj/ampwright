//! The room and the close-up.

use crate::gallery::{self, Layout, Look, Placed};
use crate::level;
use crate::listening::is_active;
use crate::manifest::Kind;
use crate::objects::{Control as Dial, Object, mic_picture, on_top};
use crate::sheets::{moved, needed_strings};
use crate::theme::{self, ACCENT, FLOOR, INK, MARGIN, PLINTH, PLINTH_TOP, QUIET, SHEET, WALL};
use crate::widgets::{self, caption, word};
use crate::{Host, Sheet, Snapshot, Window};
use ampwright_engine::model::{ChainSettings, Pickup};
use ampwright_presets::Preset;
use ampwright_session::Control;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Id, Rect, Role, Sense, Stroke, Ui, UiBuilder,
    WidgetInfo, lerp, pos2, vec2,
};

/// Where wall and floor meet.
const JUNCTION: f32 = 644.0;
const PLINTH_TOP_Y: f32 = 546.0;
const PLINTH_FRONT_Y: f32 = 565.0;
const PLINTH_FOOT_Y: f32 = 659.0;
/// Where pedals stand on the plinth.
const PEDAL_Y: f32 = 553.0;
const CABINET_Y: f32 = 669.0;
/// Where the object of the close-up stands.
const CLOSE_Y: f32 = 446.0;
/// Left end of the volume.
const VOLUME_X: f32 = 884.0;
/// Right end of the input level.
const LEVEL_X: f32 = 316.0;
/// The meters and the sliders next to them.
const METER: egui::Vec2 = vec2(150.0, 22.0);
const SLIDER: egui::Vec2 = vec2(96.0, 34.0);

const PLINTH_WIDTH: f32 = 349.0;
/// The least space between two pedals.
const PEDAL_GAP: f32 = 9.0;

const LEFT: &[Object] = &[
    Object::Gate,
    Object::Pitch,
    Object::Comp,
    Object::Wah,
    Object::Drive,
];
const RIGHT: &[Object] = &[
    Object::Eq,
    Object::Modulation,
    Object::Delay,
    Object::Reverb,
];

impl Window {
    pub(crate) fn view(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot, host: &mut dyn Host) {
        if self.sheet == Some(Sheet::Tuner) {
            self.tuner_display(ui, stage, shot);
            self.top(ui, stage, shot, host);
            self.parts(ui, stage, shot);
            self.levels(ui, stage, shot, host);
            return;
        }
        let near = ui
            .ctx()
            .animate_bool_with_time(Id::unique("close-up"), self.close, 0.22);
        let near = near * near * (3.0 - 2.0 * near);
        self.background(ui, stage, shot, near);
        self.top(ui, stage, shot, host);
        if near < 1.0 {
            self.room(ui, stage, shot, host, near);
        }
        if near > 0.0 {
            self.close_up(ui, stage, shot, host, near);
        }
        self.parts(ui, stage, shot);
        self.levels(ui, stage, shot, host);
    }

    pub(crate) fn background(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot, near: f32) {
        let window = ui.max_rect();
        let dimmed = shot.adjust.bypass;
        let tint = Color32::from_gray(if dimmed { 178 } else { 255 });
        // The wall is there from the first frame on, before any picture is decoded.
        let shade = |c: Color32| c * tint;
        let floor = stage.top() + JUNCTION;
        let painter = ui.painter();
        painter.rect_filled(window, CornerRadius::ZERO, shade(WALL));
        painter.rect_filled(
            Rect::from_min_max(pos2(window.left(), floor), window.max),
            CornerRadius::ZERO,
            shade(FLOOR),
        );
        painter.hline(
            window.x_range(),
            floor,
            Stroke::new(1.5, shade(Color32::from_gray(0x30))),
        );
        let has_picture = gallery::scene(ui, &mut self.assets, "room", stage, tint);
        if near > 0.0 {
            // The same room without the plinths, which would stand behind the words.
            gallery::scene(
                ui,
                &mut self.assets,
                "close",
                stage,
                tint.gamma_multiply(near),
            );
        }
        if !has_picture && !dimmed {
            let at = |x: f32, y: f32| stage.min + vec2(x, y);
            let light = lerp(0.42..=0.3, near);
            gallery::light_pool(ui, at(230.0, 250.0), vec2(330.0, 260.0), light);
            gallery::light_pool(ui, at(600.0, 380.0), vec2(460.0, 380.0), light);
            gallery::light_pool(
                ui,
                at(978.0, 420.0),
                vec2(320.0, 260.0),
                light * (1.0 - near),
            );
        }
        if !has_picture && near < 1.0 {
            for x in [MARGIN, stage.width() - MARGIN - PLINTH_WIDTH] {
                let rect = |top: f32, bottom: f32| {
                    Rect::from_min_max(
                        stage.min + vec2(x, top),
                        stage.min + vec2(x + PLINTH_WIDTH, bottom),
                    )
                };
                let visible = |c: Color32| shade(c).gamma_multiply(1.0 - near);
                ui.painter().rect_filled(
                    rect(PLINTH_TOP_Y, PLINTH_FRONT_Y),
                    CornerRadius::ZERO,
                    visible(PLINTH_TOP),
                );
                ui.painter().rect_filled(
                    rect(PLINTH_FRONT_Y, PLINTH_FOOT_Y),
                    CornerRadius::ZERO,
                    visible(PLINTH),
                );
            }
        }
    }

    fn top(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot, host: &mut dyn Host) {
        let y = stage.top() + 36.0;
        let name = caption(
            ui,
            pos2(stage.left() + MARGIN, y),
            Align2::LEFT_CENTER,
            "Ampwright",
            theme::medium(14.0),
            INK,
            200.0,
        );
        let (text, color, action) = if shot.adjust.bypass {
            ("Bypassed", INK, "Bypassed. Switch the amp on")
        } else {
            ("Bypass", ACCENT, "Bypass the whole amp")
        };
        let at = pos2(name.right() + 24.0, y);
        let id = Id::unique("bypass");
        if word(
            ui,
            id,
            at,
            Align2::LEFT_CENTER,
            text,
            theme::text(14.0),
            color,
            action,
        )
        .clicked()
        {
            host.set_bypass(!shot.adjust.bypass);
        }
        if self.sheet.is_some() && is_active(&shot.prefs) {
            let at = pos2(name.right() + 110.0, y);
            self.listening(ui, shot, host, at, Align2::LEFT_CENTER);
        }

        let items = [
            ("Library", Sheet::Library),
            ("Guitar", Sheet::Guitar),
            ("Input", Sheet::Input),
            ("Tuner", Sheet::Tuner),
            ("From a recording", Sheet::Recording),
            ("Settings", Sheet::Settings),
        ];
        // Laid out from the right, but reached from left to right with the Tab key.
        let font = theme::text(14.0);
        let width = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), ACCENT)
                .size()
                .x
        };
        let total: f32 = items.iter().map(|(t, _)| width(t) + 24.0).sum();
        let mut x = stage.right() - MARGIN + 24.0 - total;
        let widths = items.map(|(t, _)| width(t));
        for ((text, sheet), width) in items.into_iter().zip(widths) {
            let id = Id::unique(("nav", text));
            let at = pos2(x, y);
            let color = if self.sheet == Some(sheet) {
                INK
            } else {
                ACCENT
            };
            if word(
                ui,
                id,
                at,
                Align2::LEFT_CENTER,
                text,
                font.clone(),
                color,
                text,
            )
            .clicked()
            {
                self.toggle_sheet(sheet);
            }
            x += width + 24.0;
        }
    }

    // ----- the room -----

    fn room(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot, host: &mut dyn Host, near: f32) {
        let s = shot.performance.current().part.chain;
        let opacity = 1.0 - near;
        if near == 0.0 {
            self.wall_label(ui, stage, shot);
        }
        for (objects, left) in [
            (LEFT, MARGIN),
            (RIGHT, stage.width() - MARGIN - PLINTH_WIDTH),
        ] {
            let shown = put_out(objects, &s);
            let layouts: Vec<Layout> = shown.iter().map(|o| self.layout(*o, &s)).collect();
            let widths: Vec<f32> = layouts.iter().map(|l| l.body_size(0.0).x).collect();
            let gap = (PLINTH_WIDTH - widths.iter().sum::<f32>()) / (shown.len() as f32 + 1.0);
            let mut x = stage.left() + left + gap;
            for ((object, layout), width) in shown.into_iter().zip(&layouts).zip(widths) {
                let foot = pos2(x + width / 2.0, stage.top() + PEDAL_Y);
                self.exhibit(ui, stage, shot, host, object, layout, foot, near, opacity);
                x += width + gap;
            }
        }

        let cab = Layout::of(&self.assets, &Object::Cab.picture(&s), Object::Cab);
        let foot = pos2(stage.center().x, stage.top() + CABINET_Y);
        let cab_size = cab.body_size(0.0);
        self.exhibit(
            ui,
            stage,
            shot,
            host,
            Object::Cab,
            &cab,
            foot,
            near,
            opacity,
        );
        let amp = Layout::of(&self.assets, &Object::Amp.picture(&s), Object::Amp);
        let on_top = foot - vec2(0.0, cab.stand());
        self.exhibit(
            ui,
            stage,
            shot,
            host,
            Object::Amp,
            &amp,
            on_top,
            near,
            opacity,
        );

        if s.cab.on && s.cab.user_ir == 0 {
            let id = mic_picture(s.cab.mic);
            if self.assets.manifest.object(id).is_some() {
                let mic = Layout::of(&self.assets, id, Object::Cab);
                let placed = mic.place(foot + vec2(cab_size.x * 0.26, 12.0), 0.0);
                let look = Look {
                    name: "",
                    light: 1.0,
                    opacity,
                };
                mic.paint(ui, &mut self.assets, &placed, Object::Cab, &s, &look);
            }
        }
    }

    /// An object of the room. All pedals get a little smaller when one of the plinths is full.
    fn layout(&self, object: Object, s: &ChainSettings) -> Layout {
        let of = |o: Object| Layout::of(&self.assets, &o.picture(s), o);
        if matches!(object, Object::Amp | Object::Cab) {
            return of(object);
        }
        let room = |objects: &[Object]| {
            let shown = put_out(objects, s);
            let widths: f32 = shown.iter().map(|o| of(*o).body_size(0.0).x).sum();
            (PLINTH_WIDTH - PEDAL_GAP * (shown.len() + 1) as f32) / widths
        };
        of(object).squeezed(room(LEFT).min(room(RIGHT)).min(1.0))
    }

    /// Amp and cabinet of the current tone, only to look at.
    pub(crate) fn still_life(&mut self, ui: &Ui, stage: Rect, shot: &Snapshot, x: f32) {
        let s = shot.performance.current().part.chain;
        let mut foot = pos2(stage.left() + x, stage.top() + CABINET_Y);
        for object in [Object::Cab, Object::Amp] {
            let layout = Layout::of(&self.assets, &object.picture(&s), object);
            let look = Look {
                name: object.name(&s),
                light: 1.0,
                opacity: 1.0,
            };
            let placed = layout.place(foot, 0.0);
            layout.paint(ui, &mut self.assets, &placed, object, &s, &look);
            foot.y -= layout.stand();
        }
    }

    /// One object in the room.
    #[allow(clippy::too_many_arguments)]
    fn exhibit(
        &mut self,
        ui: &mut Ui,
        stage: Rect,
        shot: &Snapshot,
        host: &mut dyn Host,
        object: Object,
        layout: &Layout,
        foot: egui::Pos2,
        near: f32,
        opacity: f32,
    ) {
        let s = shot.performance.current().part.chain;
        let on = object.is_on(&s);
        let moving = near > 0.0 && object == self.object;
        if moving {
            // The close-up draws it on its way.
            return;
        }
        let placed = layout.place(foot, 0.0);
        let body = layout.body(&placed);
        let look = Look {
            name: object.name(&s),
            light: self.light(ui, object, on && !shot.adjust.bypass),
            opacity,
        };
        layout.paint(ui, &mut self.assets, &placed, object, &s, &look);
        if near > 0.0 {
            return;
        }
        let state = if on { "on" } else { "off" };
        let response = ui
            .interact(body, Id::unique(("exhibit", object)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let name = if object.name(&s) == object.kind() {
            format!("{}, {state}", object.kind())
        } else {
            format!("{}: {}, {state}", object.kind(), object.name(&s))
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
        widgets::focus_ring(ui, &response, body.expand(3.0));
        if response.hovered() || response.has_focus() {
            // Above the cabinet are the knobs of the amp.
            let foot = match object {
                Object::Cab => body.center_bottom() - vec2(0.0, 12.0),
                _ => body.center_top() - vec2(0.0, 6.0),
            };
            tag(ui, stage, foot, &name);
        }
        if response.clicked() {
            self.object = object;
            self.close = true;
        }
        // Stepping on the switch works from here, too.
        for spot in layout.spots.iter().filter(|p| p.kind == Kind::Power) {
            let area = Rect::from_center_size(placed.point(spot.center), vec2(26.0, 26.0));
            let id = Id::unique(("switch", object));
            self.switch(ui, shot, host, object, on, area, id);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn switch(
        &mut self,
        ui: &mut Ui,
        shot: &Snapshot,
        host: &mut dyn Host,
        object: Object,
        on: bool,
        area: Rect,
        id: Id,
    ) {
        let response = ui
            .interact(area, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let name = format!("{} power", object.kind());
        response.widget_info(|| WidgetInfo::selected(Role::Switch, true, on, &name));
        widgets::focus_ring(ui, &response, area);
        if response.clicked() {
            self.edit(shot, host, |s| object.set_on(s, !on));
        }
    }

    /// Light goes up and down smoothly.
    fn light(&self, ui: &Ui, object: Object, on: bool) -> f32 {
        let t = ui
            .ctx()
            .animate_bool_with_time(Id::unique(("light", object)), on, 0.18);
        lerp(0.36..=1.0, t)
    }

    fn wall_label(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot) {
        let p = &shot.performance;
        let part = &p.current().part;
        let left = stage.left() + MARGIN;
        let width = 330.0;
        let mut y = stage.top() + 92.0;
        let mut line = |ui: &mut Ui, text: &str, font, color, space: f32| {
            let at = pos2(left, y);
            let rect = caption(ui, at, Align2::LEFT_TOP, text, font, color, width);
            y = rect.bottom() + space;
        };
        // Long titles get a smaller size, so that the label keeps its place.
        let title = &p.preset.title;
        let size = match title.chars().count() {
            0..=16 => 38.0,
            17..=36 => 31.0,
            _ => 25.0,
        };
        line(ui, title, theme::display(size), INK, 4.0);
        let byline = p.preset.byline();
        if !byline.is_empty() {
            line(ui, &byline, theme::text(15.0), INK, 16.0);
        }
        let edited = if p.is_edited(p.current_index()) {
            ", edited"
        } else {
            ""
        };
        line(
            ui,
            &format!("{}{edited}", part.name),
            theme::medium(14.0),
            INK,
            3.0,
        );
        if let Some(player) = &part.player {
            line(ui, player, theme::text(13.5), QUIET, 3.0);
        }
        let (tuning, capo) = p.preset.tuning_of(part);
        let mut strings = tuning.unwrap_or_default();
        if capo > 0 {
            strings = format!("{strings}, capo {capo}");
        }
        if !strings.is_empty() {
            line(
                ui,
                &format!("Tuning: {strings}"),
                theme::text(13.5),
                QUIET,
                3.0,
            );
        }
        line(
            ui,
            &made_for(&p.preset, part.pickup()),
            theme::text(13.5),
            QUIET,
            3.0,
        );
        let yours = match (&shot.guitar, shot.source) {
            (Some(name), Some(p)) => format!("{name}: {}", p.label().to_lowercase()),
            _ => "Your guitar: not chosen yet".into(),
        };
        line(ui, &yours, theme::text(13.5), QUIET, 3.0);
        if let Some(text) = shot.retuning.as_ref().and_then(moved) {
            line(
                ui,
                &format!("Sounds as {text}"),
                theme::medium(13.5),
                INK,
                3.0,
            );
        }
        // Without this the notes would be wrong, so it is always in sight.
        let by_hand = shot.retuning.as_ref().and_then(|r| r.by_hand.as_deref());
        if let Some(text) = by_hand {
            line(ui, text, theme::medium(13.5), INK, 3.0);
            if needed_strings(shot).is_some_and(|t| t.strings != shot.strings.strings) {
                let at = pos2(left, y + 9.0);
                let id = Id::unique("tune for this");
                let font = theme::medium(13.5);
                let name = "Open the tuner for this";
                if word(ui, id, at, Align2::LEFT_CENTER, name, font, ACCENT, name).clicked() {
                    self.tune_for_this();
                }
                y += 21.0;
            }
        }
        y += 9.0;
        let confidence = match part.confidence.id() {
            "by-ear" => "Set by ear".to_owned(),
            id => capital(id),
        };
        let at = pos2(left, y);
        let rect = caption(
            ui,
            at,
            Align2::LEFT_TOP,
            &confidence,
            theme::text(13.5),
            QUIET,
            width,
        );
        let about = pos2(rect.right() + 18.0, rect.center().y);
        let font = theme::medium(13.5);
        let id = Id::unique("about");
        let name = "About this tone";
        if word(ui, id, about, Align2::LEFT_CENTER, name, font, ACCENT, name).clicked() {
            self.toggle_sheet(Sheet::Tone);
        }
        // Below that, unless long instructions have pushed it down to the pedals.
        let mut corner = pos2(left, rect.bottom() + 14.0);
        if corner.y + 28.0 > stage.top() + 430.0 {
            corner = pos2(about.x + 122.0, about.y - 14.0);
        }
        let area = Rect::from_min_size(corner, vec2(width, 28.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        let mut on = shot.sustains;
        if widgets::toggle(&mut child, "Sustainer", &mut on) {
            self.session.switch_sustain();
        }
    }

    // ----- the close-up -----

    fn close_up(
        &mut self,
        ui: &mut Ui,
        stage: Rect,
        shot: &Snapshot,
        host: &mut dyn Host,
        near: f32,
    ) {
        let object = self.object;
        let s = shot.performance.current().part.chain;
        let on = object.is_on(&s);
        let layout = self.layout(object, &s);
        let near_enough = layout.fit(vec2(1000.0, 384.0));
        let foot = pos2(
            stage.center().x,
            lerp(stage.top() + CABINET_Y..=stage.top() + CLOSE_Y, near),
        );
        let placed = layout.place(foot, near * near_enough);
        if near == 1.0 {
            // The wall behind it leads back to the room.
            let wall = Rect::from_min_max(
                stage.min + vec2(0.0, 60.0),
                stage.min + vec2(stage.width(), CLOSE_Y + 10.0),
            );
            let back = ui.interact(wall, Id::unique("back"), Sense::click());
            back.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Back to the room"));
            widgets::focus_ring(ui, &back, wall.shrink(4.0));
            if back.clicked() {
                self.close = false;
            }
        }
        let look = Look {
            name: object.name(&s),
            light: self.light(ui, object, on && !shot.adjust.bypass),
            opacity: near.sqrt(),
        };
        layout.paint(ui, &mut self.assets, &placed, object, &s, &look);
        gallery::paint_labels(ui, &layout, &placed, object, near);
        if near < 1.0 {
            return;
        }
        let body = layout.body(&placed);
        ui.interact(body, Id::unique("object"), Sense::click());
        self.controls(ui, stage, shot, host, &layout, &placed);
        self.panel(ui, stage, shot, host);
        self.chain_row(ui, stage, &s);
    }

    /// The knobs, faders and the switch of the object in the close-up.
    fn controls(
        &mut self,
        ui: &mut Ui,
        stage: Rect,
        shot: &Snapshot,
        host: &mut dyn Host,
        layout: &Layout,
        placed: &Placed,
    ) {
        let object = self.object;
        let s = shot.performance.current().part.chain;
        for spot in &layout.spots {
            let at = placed.point(spot.center);
            match spot.kind {
                Kind::Knob | Kind::Fader => {
                    let Some(control) = object.controls().iter().find(|c| c.id == spot.id) else {
                        continue;
                    };
                    let travel = placed.length(spot.travel);
                    let radius = layout.knob_radius(&self.assets, spot, placed);
                    let area = if spot.kind == Kind::Fader {
                        Rect::from_center_size(at, vec2(40.0, travel + 24.0))
                    } else {
                        Rect::from_center_size(at, vec2(radius * 2.0, radius * 2.0))
                    };
                    let id = Id::unique(("dial", object, control.id));
                    let response = ui
                        .interact(area, id, Sense::click_and_drag())
                        .on_hover_cursor(CursorIcon::ResizeVertical);
                    let value = (control.get)(&s);
                    let name = dial_name(object, control, &s);
                    let turned =
                        widgets::dial(ui, &response, spot.kind, travel, control, value, &name);
                    widgets::focus_ring(ui, &response, area.expand(2.0));
                    if response.hovered() || response.dragged() || response.has_focus() {
                        let shown = turned.value.unwrap_or(value);
                        let mut text = format!("{name}  {}", control.text(shown));
                        if let Some(offset) = offset(object, control, shot)
                            && offset != 0.0
                        {
                            text += &format!("  ({offset:+.1} on top)");
                        }
                        tag(ui, stage, area.center_top() - vec2(0.0, 6.0), &text);
                    }
                    self.turn(shot, host, control, turned);
                }
                Kind::Power => {
                    let area = Rect::from_center_size(at, vec2(44.0, 44.0));
                    let id = Id::unique(("power", object));
                    self.switch(ui, shot, host, object, object.is_on(&s), area, id);
                }
                Kind::Lamp => {}
            }
        }
    }

    pub(crate) fn turn(
        &mut self,
        shot: &Snapshot,
        host: &mut dyn Host,
        control: &'static Dial,
        turned: widgets::Turned,
    ) {
        let index = shot.performance.current_index();
        if turned.reset
            && let Some(part) = shot.performance.preset.parts.get(index)
        {
            let stored = (control.get)(&part.chain);
            self.edit(shot, host, |s| (control.set)(s, stored));
        } else if let Some(value) = turned.value {
            self.edit(shot, host, |s| (control.set)(s, value));
        }
    }

    /// What it is, the choice of models and the settings without a knob.
    fn panel(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot, host: &mut dyn Host) {
        let object = self.object;
        let s = shot.performance.current().part.chain;
        let top = stage.top() + 484.0;
        let left = stage.left() + MARGIN;
        let title = caption(
            ui,
            pos2(left, top),
            Align2::LEFT_TOP,
            object.name(&s),
            theme::display(28.0),
            INK,
            280.0,
        );
        let text = caption(
            ui,
            pos2(left, title.bottom() + 6.0),
            Align2::LEFT_TOP,
            object.describe(),
            theme::text(13.5),
            QUIET,
            270.0,
        );
        let mut on = object.is_on(&s);
        let area = Rect::from_min_size(pos2(left, text.bottom() + 8.0), vec2(270.0, 30.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        if widgets::toggle(&mut child, if on { "On" } else { "Off" }, &mut on) {
            self.edit(shot, host, |s| object.set_on(s, on));
        }

        let area = Rect::from_min_max(
            pos2(stage.left() + 372.0, top + 4.0),
            pos2(stage.right() - MARGIN, stage.top() + 664.0),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        child.spacing_mut().item_spacing = vec2(20.0, 2.0);
        for choice in object.choices(&s) {
            child.horizontal_top(|ui| {
                row_title(ui, choice.title);
                ui.horizontal_wrapped(|ui| {
                    for (i, option) in choice.options.iter().enumerate() {
                        if widgets::option(ui, option, i == choice.current).clicked() {
                            self.edit(shot, host, |s| (choice.set)(s, i));
                        }
                    }
                });
            });
            child.add_space(4.0);
        }
        if object == Object::Cab {
            child.horizontal_top(|ui| {
                row_title(ui, "Response");
                let size = vec2(440.0, 40.0);
                ui.allocate_ui(size, |ui| {
                    ui.set_min_width(size.x);
                    ui.vertical(|ui| self.impulse_response(ui, shot));
                });
                // Next to it, because there is no room below.
                for control in object.fine() {
                    let value = (control.get)(&s);
                    let width = ui.available_width();
                    let turned =
                        widgets::slider(ui, control, control.label, control.short(), value, width);
                    self.turn(shot, host, control, turned);
                }
            });
        }
        let fine = object.fine();
        if !fine.is_empty() && object != Object::Cab {
            child.spacing_mut().item_spacing.y = 8.0;
            let columns = if fine.len() > 5 { 5 } else { 3 };
            let width = (area.width() - 20.0 * (columns as f32 - 1.0)) / columns as f32;
            for row in fine.chunks(columns) {
                child.horizontal(|ui| {
                    for control in row {
                        let value = (control.get)(&s);
                        let turned = widgets::slider(
                            ui,
                            control,
                            control.label,
                            control.short(),
                            value,
                            width,
                        );
                        self.turn(shot, host, control, turned);
                    }
                });
            }
        }
    }

    /// Every object by name, so that one can go from one to the next without the room.
    fn chain_row(&mut self, ui: &mut Ui, stage: Rect, s: &ChainSettings) {
        let mut at = pos2(stage.left() + MARGIN, stage.top() + 676.0);
        let back = "Back";
        let font = theme::text(13.0);
        let id = Id::unique("back-word");
        let r = word(
            ui,
            id,
            at,
            Align2::LEFT_CENTER,
            back,
            theme::medium(13.0),
            ACCENT,
            "Back to the room",
        );
        if r.clicked() {
            self.close = false;
        }
        at.x = r.rect.right() + 20.0;
        for object in Object::ALL {
            let current = object == self.object;
            let color = if current { INK } else { ACCENT };
            let on = object.is_on(s);
            let text = object.kind();
            let name = format!("{text}, {}", if on { "on" } else { "off" });
            let id = Id::unique(("chain", object));
            let r = word(
                ui,
                id,
                at,
                Align2::LEFT_CENTER,
                text,
                font.clone(),
                color,
                &name,
            );
            let line = r.rect.shrink2(vec2(6.0, 4.0));
            if current {
                ui.painter()
                    .hline(line.x_range(), line.bottom(), Stroke::new(2.0, INK));
            }
            if on {
                // A dot says "on" without relying on colour.
                ui.painter()
                    .circle_filled(line.center_top() - vec2(0.0, 1.0), 2.0, INK);
            }
            if r.clicked() {
                self.object = object;
            }
            at.x = r.rect.right() + 10.0;
        }
    }

    // ----- the strip at the bottom -----

    /// The parts of the song: what is on, large, and what comes before and after it.
    fn parts(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot) {
        let p = &shot.performance;
        let y = stage.top() + 722.0;
        // Next to a sheet there is only room for the current part.
        let (center, width) = if self.sheet.is_none() {
            (stage.center().x, 260.0)
        } else {
            (stage.left() + 494.0, 320.0)
        };
        let name = |step: usize| p.parts[p.sequence[step]].part.name.clone();
        let steps = p.sequence.len();
        let current = elide(ui, &name(p.step), theme::medium(18.0), width);
        let half = {
            let rect = caption(
                ui,
                pos2(center, y),
                Align2::CENTER_CENTER,
                &current,
                theme::medium(18.0),
                INK,
                f32::INFINITY,
            );
            rect.width() / 2.0
        };
        if steps < 2 {
            return;
        }
        let font = theme::text(13.5);
        if let Some(step) = p.step.checked_sub(1)
            && self.sheet.is_none()
        {
            let room = stage.width() / 2.0 - half - 28.0 - LEVEL_X - 16.0;
            let text = elide(ui, &name(step), font.clone(), room.min(170.0));
            let at = pos2(center - half - 28.0, y);
            let say = format!("Previous part: {}", name(step));
            let id = Id::unique("previous part");
            if word(
                ui,
                id,
                at,
                Align2::RIGHT_CENTER,
                &text,
                font.clone(),
                ACCENT,
                &say,
            )
            .clicked()
            {
                self.session.go_to(step);
            }
        }
        if p.step + 1 < steps && self.sheet.is_none() {
            let step = p.step + 1;
            // The volume begins to the right of it.
            let room = VOLUME_X - 16.0 - (stage.width() / 2.0 + half + 28.0);
            let text = elide(ui, &name(step), theme::medium(13.5), room);
            let at = pos2(center + half + 28.0, y);
            let say = format!("Next part: {}", name(step));
            let id = Id::unique("next part");
            let font = theme::medium(13.5);
            if word(ui, id, at, Align2::LEFT_CENTER, &text, font, ACCENT, &say).clicked() {
                self.session.go_to(step);
            }
        }
        let text = format!("{} of {steps}", p.step + 1);
        let at = pos2(center, y + 22.0);
        let id = Id::unique("all parts");
        let say = format!("Part {text}. Show all parts and change their order");
        if word(
            ui,
            id,
            at,
            Align2::CENTER_CENTER,
            &text,
            theme::text(12.0),
            INK,
            &say,
        )
        .clicked()
        {
            self.toggle_sheet(Sheet::Order);
        }
    }

    fn levels(&mut self, ui: &mut Ui, stage: Rect, shot: &Snapshot, host: &mut dyn Host) {
        let m = &shot.meters;
        let y = stage.top() + 716.0;
        let left = stage.left() + MARGIN;
        let input = Rect::from_min_size(pos2(left, y), METER);
        let warning = m.clipped.then_some("clipping");
        let scale = level::into_amp(shot.source);
        widgets::meter(ui, input, "Input", scale, m.volts_db, warning);
        let below = pos2(left, y + 32.0);
        if m.clipped {
            caption(
                ui,
                below,
                Align2::LEFT_CENTER,
                "Turn the interface down",
                theme::medium(12.0),
                theme::ALARM,
                f32::INFINITY,
            );
        } else if !shot.calibrated && self.sheet != Some(Sheet::Input) {
            let clicked = word(
                ui,
                Id::unique("not measured"),
                below,
                Align2::LEFT_CENTER,
                "Not measured",
                theme::text(12.0),
                ACCENT,
                "The input is not measured yet. Measure it",
            )
            .clicked();
            if clicked {
                self.sheet = Some(Sheet::Input);
            }
        }
        // The page of the input has a larger one.
        if self.sheet != Some(Sheet::Input) {
            let at = pos2(stage.left() + LEVEL_X - SLIDER.x, y - 8.0);
            let area = Rect::from_min_size(at, SLIDER);
            let mut child = ui.new_child(UiBuilder::new().max_rect(area));
            self.level_slider(&mut child, shot, host, "Level", SLIDER.x);
        }
        let right = stage.right() - MARGIN;
        let output = Rect::from_min_size(pos2(right - METER.x, y), METER);
        let warning = match (shot.muted, m.limiting) {
            (true, _) => Some("muted"),
            (_, true) => Some("limiting"),
            _ => None,
        };
        let scale = widgets::Scale::DIGITAL;
        widgets::meter(ui, output, "Output", scale, m.output_db, warning);
        // The volume sits on the output meter: the line is what one drags.
        let volume = on_top(Control::Volume);
        let value = shot.adjust.get(Control::Volume);
        let area = Rect::from_min_size(pos2(stage.left() + VOLUME_X, y - 8.0), SLIDER);
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        let turned = widgets::slider(&mut child, &volume, "Volume", "Volume", value, SLIDER.x);
        if turned.reset {
            host.set_control(Control::Volume, 0.0);
        } else if let Some(v) = turned.value {
            host.set_control(Control::Volume, v);
        }
        // A sheet hides this corner.
        if self.sheet.is_none() {
            let at = pos2(right, y + 32.0);
            self.listening(ui, shot, host, at, Align2::RIGHT_CENTER);
        }
    }
}

/// The pedals of a plinth. The pitch pedal is only put out when it is used.
fn put_out(objects: &[Object], s: &ChainSettings) -> Vec<Object> {
    let used = |o: &Object| *o != Object::Pitch || s.pitch.on;
    objects.iter().copied().filter(used).collect()
}

/// The name of a row of choices, in a column of its own.
fn row_title(ui: &mut Ui, title: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(76.0, 28.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, title));
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        title,
        theme::text(13.0),
        QUIET,
    );
}

/// A name for the bands of the equaliser that says where they are.
fn dial_name(object: Object, control: &Dial, s: &ChainSettings) -> String {
    if object == Object::Eq
        && let Some(band) = object.controls().iter().position(|c| c.id == control.id)
    {
        return object.fine()[band].text(s.eq[band].freq_hz);
    }
    control.label.to_owned()
}

/// What the host or a MIDI controller adds to a knob.
fn offset(object: Object, control: &Dial, shot: &Snapshot) -> Option<f32> {
    let id = match object {
        Object::Amp => control.id,
        Object::Drive => match control.id {
            "drive" => "drive",
            "tone" => "drive_tone",
            _ => "drive_level",
        },
        Object::Delay if control.id == "mix" => "delay_mix",
        Object::Reverb if control.id == "mix" => "reverb_mix",
        _ => return None,
    };
    Some(shot.adjust.get(Control::from_id(id)?))
}

/// A small note next to what the mouse or the keyboard is on.
fn tag(ui: &Ui, stage: Rect, bottom: egui::Pos2, text: &str) {
    let painter = ui
        .ctx()
        .layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("tag")));
    let galley = painter.layout_no_wrap(text.to_owned(), theme::medium(13.0), INK);
    let size = galley.size() + vec2(16.0, 10.0);
    let mut rect = Rect::from_min_size(bottom - vec2(size.x / 2.0, size.y), size);
    let shift =
        (stage.left() + 8.0 - rect.left()).max(0.0) - (rect.right() - stage.right() + 8.0).max(0.0);
    rect = rect.translate(vec2(shift, 0.0));
    painter.rect_filled(rect, CornerRadius::same(2), SHEET);
    painter.galley(rect.min + vec2(8.0, 5.0), galley, INK);
}

/// Shortens a text to a width, with dots at the end.
fn elide(ui: &Ui, text: &str, font: egui::FontId, width: f32) -> String {
    let fits = |t: &str| {
        let galley = ui.painter().layout_no_wrap(t.to_owned(), font.clone(), INK);
        galley.size().x <= width
    };
    if fits(text) {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.pop().is_some() {
        let short: String = chars.iter().collect::<String>().trim_end().to_owned() + "…";
        if fits(&short) {
            return short;
        }
    }
    String::new()
}

/// Which pickup a tone was made for.
pub(crate) fn made_for(preset: &Preset, pickup: Pickup) -> String {
    let what = match preset.artist {
        Some(_) => "On the record",
        None => "Made for",
    };
    format!("{what}: {}", pickup.label().to_lowercase())
}

pub(crate) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}
