//! Draws the objects: with their pictures, or as plain panels while there are none.

use crate::assets::Assets;
use crate::manifest::{Kind, Object as Picture, Spot, Strip};
use crate::objects::Object;
use crate::theme;
use ampwright_engine::model::{CabModel, ChainSettings};
use egui::{
    Align2, Color32, CornerRadius, Mesh, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};

/// Close-up pixels per logical pixel of the plain panels.
const SCALE: f32 = 2.0;
/// Size in the room in relation to the close-up.
const ROOM: f32 = 0.42;

fn from_corner([x, y, w, h]: [f32; 4]) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// What an object looks like and where its controls sit.
pub struct Layout {
    /// Names of the two pictures, or `None` for a plain panel.
    pictures: Option<[String; 2]>,
    size: Vec2,
    room_size: Vec2,
    body: Rect,
    floor_y: f32,
    pub spots: Vec<Spot>,
    scale: f32,
    /// Size in the room compared with the usual one there.
    far: f32,
    room_has_knobs: bool,
    screen: Option<Rect>,
    /// Where something on top of it stands, in the same pixels as `floor_y`.
    stand_y: f32,
}

/// An object at its place on the screen.
#[derive(Clone, Copy)]
pub struct Placed {
    /// Upper left corner of the picture.
    origin: Pos2,
    /// Logical pixels per close-up pixel.
    factor: f32,
}

impl Placed {
    pub fn point(&self, p: [f32; 2]) -> Pos2 {
        self.origin + vec2(p[0], p[1]) * self.factor
    }

    pub fn length(&self, l: f32) -> f32 {
        l * self.factor
    }

    fn rect(&self, r: Rect) -> Rect {
        Rect::from_min_max(
            self.point([r.min.x, r.min.y]),
            self.point([r.max.x, r.max.y]),
        )
    }
}

impl Layout {
    pub fn of(assets: &Assets, id: &str, object: Object) -> Self {
        match assets.manifest.object(id) {
            Some(p) if !assets.is_missing(&p.closeup) => {
                Self::from_picture(p, assets.manifest.scale, assets.manifest.room_has_knobs)
            }
            _ => Self::plain(object),
        }
    }

    /// The tuner is no part of the signal path, but looks as if it was.
    pub fn tuner(assets: &Assets) -> Self {
        let mut tuner = Self::of(assets, "tuner/tuner", Object::Gate);
        if tuner.is_plain() {
            tuner = Self::plain(Object::Gate);
            tuner.spots.retain(|s| s.kind == Kind::Power);
            let body = tuner.body;
            tuner.screen = Some(Rect::from_min_size(
                body.min + vec2(20.0, 40.0),
                vec2(body.width() - 40.0, 230.0),
            ));
        }
        tuner
    }

    /// How high above its foot something on top of it stands, in the room.
    pub fn stand(&self) -> f32 {
        self.body_size(0.0).y * (self.floor_y - self.stand_y) / self.body.height()
    }

    pub fn screen(&self, placed: &Placed) -> Option<Rect> {
        self.screen.map(|s| placed.rect(s))
    }

    fn from_picture(p: &Picture, scale: f32, room_has_knobs: bool) -> Self {
        let spots = p
            .controls
            .iter()
            .map(|c| Spot {
                id: c.id.clone(),
                kind: c.kind,
                sprite: c.sprite.clone(),
                center: c.center,
                travel: c.travel,
            })
            .collect();
        Self {
            pictures: Some([p.closeup.clone(), p.room.clone()]),
            size: p.size.into(),
            room_size: p.room_size.into(),
            body: from_corner(p.body),
            floor_y: p.floor_y,
            spots,
            scale,
            far: 1.0,
            room_has_knobs,
            screen: p.screen.map(from_corner),
            stand_y: p.stand_y.unwrap_or(p.body[1]),
        }
    }

    /// A panel with everything the object needs, in the same coordinates as the pictures.
    fn plain(object: Object) -> Self {
        let controls = object.controls();
        let (w, h) = match object {
            Object::Amp => (820.0, 326.0),
            Object::Cab => (820.0, 760.0),
            Object::Eq => (300.0, 298.0),
            _ => (180.0, 298.0),
        };
        let mut spots = Vec::new();
        let mut spot = |id: &str, kind, x: f32, y: f32, travel| {
            spots.push(Spot {
                id: id.into(),
                kind,
                sprite: String::new(),
                center: [x * SCALE, y * SCALE],
                travel: travel * SCALE,
            });
        };
        match object {
            Object::Amp => {
                for (i, c) in controls.iter().enumerate() {
                    spot(c.id, Kind::Knob, 174.0 + 100.0 * i as f32, 225.0, 0.0);
                }
                spot("power", Kind::Power, 756.0, 225.0, 0.0);
                spot("lamp", Kind::Lamp, 756.0, 185.0, 0.0);
            }
            Object::Cab => {}
            Object::Eq => {
                for (i, c) in controls.iter().enumerate() {
                    spot(c.id, Kind::Fader, 50.0 + 50.0 * i as f32, 115.0, 120.0);
                }
                spot("power", Kind::Power, 150.0, 245.0, 0.0);
                spot("lamp", Kind::Lamp, 210.0, 245.0, 0.0);
            }
            _ => {
                let places = [(90.0, 80.0), (45.0, 160.0), (135.0, 160.0)];
                for (c, (x, y)) in controls.iter().zip(places) {
                    spot(c.id, Kind::Knob, x, y, 0.0);
                }
                spot("power", Kind::Power, 90.0, 235.0, 0.0);
                spot("lamp", Kind::Lamp, 90.0, 160.0, 0.0);
            }
        }
        let size = vec2(w, h) * SCALE;
        Self {
            pictures: None,
            size,
            room_size: size * ROOM,
            body: Rect::from_min_size(Pos2::ZERO, size),
            floor_y: size.y,
            spots,
            scale: SCALE,
            far: 1.0,
            room_has_knobs: false,
            screen: None,
            stand_y: 0.0,
        }
    }

    /// Size of the small picture compared with the one for the close-up.
    fn room_ratio(&self) -> f32 {
        self.room_size.x / self.size.x
    }

    fn room_factor(&self) -> f32 {
        self.room_ratio() / self.scale * self.far
    }

    /// Makes it smaller in the room, where it has to share a plinth with many others.
    pub fn squeezed(mut self, far: f32) -> Self {
        self.far = far;
        self
    }

    /// Whether the small pictures are the better ones for this size on the screen. Making a
    /// picture much smaller gives ragged edges, making it a little larger does not hurt.
    fn is_small(&self, ui: &Ui, placed: &Placed) -> bool {
        placed.factor * ui.pixels_per_point() <= self.room_ratio() * 1.25
    }

    /// Stands the object on a point of the floor. `near` goes from 0, its size in the room, to
    /// 1, its size in the close-up.
    pub fn place(&self, foot: Pos2, near: f32) -> Placed {
        let factor = egui::lerp(self.room_factor()..=1.0 / self.scale, near);
        Placed {
            origin: foot - vec2(self.body.center().x, self.floor_y) * factor,
            factor,
        }
    }

    /// Width and height without the shadow.
    pub fn body_size(&self, near: f32) -> Vec2 {
        self.body.size() * egui::lerp(self.room_factor()..=1.0 / self.scale, near)
    }

    pub fn is_plain(&self) -> bool {
        self.pictures.is_none()
    }

    /// How near the object can come without getting larger than `space`.
    pub fn fit(&self, space: Vec2) -> f32 {
        let (far, close) = (self.body_size(0.0), self.body_size(1.0));
        let near = |space: f32, far: f32, close: f32| (space - far) / (close - far).max(1e-3);
        near(space.x, far.x, close.x)
            .min(near(space.y, far.y, close.y))
            .clamp(0.0, 1.0)
    }

    /// Radius of the area in which a knob can be grabbed.
    pub fn knob_radius(&self, assets: &Assets, spot: &Spot, placed: &Placed) -> f32 {
        match assets.manifest.sprite(&spot.sprite) {
            Some(sprite) => placed.length(sprite.strip.cell[0]) * 0.44,
            None => placed.length(30.0 * SCALE),
        }
    }

    pub fn body(&self, placed: &Placed) -> Rect {
        placed.rect(self.body)
    }

    /// Everything but the controls.
    fn paint_body(&self, ui: &Ui, assets: &mut Assets, placed: &Placed, look: &Look) {
        let whole = placed.rect(Rect::from_min_size(Pos2::ZERO, self.size));
        let Some([closeup, room]) = &self.pictures else {
            let body = self.body(placed);
            let shade = |c: u8| look.tint(Color32::from_gray(c));
            let painter = ui.painter();
            painter.rect_filled(body, CornerRadius::same(2), shade(0x4a));
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                Stroke::new(1.0, shade(0x2c)),
                StrokeKind::Inside,
            );
            painter.text(
                body.center_bottom() - vec2(0.0, 8.0),
                Align2::CENTER_BOTTOM,
                look.name,
                theme::text((13.0 * placed.factor * SCALE).max(9.0)),
                look.tint(Color32::from_gray(0xf0)),
            );
            return;
        };
        let picture = if self.is_small(ui, placed) {
            assets.picture(room)
        } else {
            assets.picture(closeup).or_else(|| assets.picture(room))
        };
        if let Some(picture) = picture {
            let mut mesh = Mesh::with_texture(picture.id());
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            mesh.add_rect_with_uv(whole, uv, look.tint(Color32::WHITE));
            ui.painter().add(Shape::mesh(mesh));
        }
    }

    /// Paints one control in a position from 0 to 1; switches and lamps are 0 or 1.
    fn paint_control(
        &self,
        ui: &Ui,
        assets: &mut Assets,
        placed: &Placed,
        spot: &Spot,
        position: f32,
        look: &Look,
    ) {
        let mut at = placed.point(spot.center);
        if spot.kind == Kind::Fader {
            at.y += placed.length(spot.travel) * (0.5 - position);
        }
        let sprite = assets.manifest.sprite(&spot.sprite);
        let strip = sprite.map(|s| match &s.room {
            Some(room) if self.is_small(ui, placed) => {
                (room.clone(), placed.factor / self.room_ratio())
            }
            _ => (s.strip.clone(), placed.factor),
        });
        if let Some((strip, factor)) = strip
            && paint_strip(ui, assets, &strip, at, factor, position, look)
        {
            return;
        }
        if self.pictures.is_some() && assets.is_loading() {
            return;
        }
        let k = placed.factor * self.scale;
        let painter = ui.painter();
        let dark = look.tint(Color32::from_gray(0x1c));
        let light = look.tint(Color32::from_gray(0xf0));
        match spot.kind {
            Kind::Knob => {
                let radius = 26.0 * k * if self.body.width() > 1000.0 { 1.0 } else { 0.8 };
                painter.circle_filled(at, radius, dark);
                let angle = (position - 0.5) * 270f32.to_radians();
                let direction = vec2(angle.sin(), -angle.cos());
                let stroke = Stroke::new((2.5 * k).max(1.0), light);
                painter.line_segment(
                    [
                        at + direction * radius * 0.45,
                        at + direction * radius * 0.95,
                    ],
                    stroke,
                );
            }
            Kind::Fader => {
                let half = placed.length(spot.travel) / 2.0;
                let center = placed.point(spot.center);
                painter.vline(
                    center.x,
                    center.y - half..=center.y + half,
                    Stroke::new(k, dark),
                );
                let cap = Rect::from_center_size(at, vec2(26.0, 12.0) * k);
                painter.rect_filled(cap, CornerRadius::same(1), light);
            }
            Kind::Power => {
                painter.circle_filled(at, 13.0 * k, look.tint(Color32::from_gray(0x9a)));
                painter.circle_stroke(at, 13.0 * k, Stroke::new(1.0, dark));
            }
            Kind::Lamp => {
                let on = Color32::from_rgb(0xf2, 0xa3, 0x3a);
                let color = if position > 0.5 {
                    on
                } else {
                    Color32::from_gray(0x28)
                };
                painter.circle_filled(at, 4.5 * k, look.tint(color));
            }
        }
    }

    /// The whole object with all controls where the settings put them.
    pub fn paint(
        &self,
        ui: &Ui,
        assets: &mut Assets,
        placed: &Placed,
        object: Object,
        s: &ChainSettings,
        look: &Look,
    ) {
        self.paint_body(ui, assets, placed, look);
        if self.pictures.is_none() && object == Object::Cab {
            paint_plain_speakers(ui, self.body(placed), s.cab.model, look);
        }
        let in_room = placed.factor < 0.75 / self.scale;
        for spot in &self.spots {
            let position = match spot.kind {
                Kind::Knob | Kind::Fader if in_room && self.room_has_knobs => continue,
                Kind::Knob | Kind::Fader => object
                    .controls()
                    .iter()
                    .find(|c| c.id == spot.id)
                    .map_or(0.5, |c| c.position((c.get)(s))),
                Kind::Power | Kind::Lamp => object.is_on(s) as u8 as f32,
            };
            self.paint_control(ui, assets, placed, spot, position, look);
        }
    }
}

/// How brightly something is lit, and how visible it is while the view changes.
pub struct Look<'a> {
    pub name: &'a str,
    pub light: f32,
    pub opacity: f32,
}

impl Look<'_> {
    pub fn tint(&self, color: Color32) -> Color32 {
        // Off means standing in half-dark: the colour goes down, the alpha stays, so that the
        // shadow around the object remains a shadow.
        let c = |v: u8| (v as f32 * self.light) as u8;
        Color32::from_rgba_premultiplied(c(color.r()), c(color.g()), c(color.b()), color.a())
            .gamma_multiply(self.opacity)
    }
}

/// Paints one frame of a film strip. Returns false when there is no picture for it.
fn paint_strip(
    ui: &Ui,
    assets: &mut Assets,
    strip: &Strip,
    at: Pos2,
    factor: f32,
    position: f32,
    look: &Look,
) -> bool {
    let cell: Vec2 = strip.cell.into();
    let origin = strip.origin.map_or(cell / 2.0, Vec2::from);
    let (frames, columns) = (strip.frames.max(1), strip.columns.max(1));
    let Some(picture) = assets.picture(&strip.file) else {
        return false;
    };
    let frame = (position.clamp(0.0, 1.0) * (frames - 1) as f32).round() as u32;
    let size = picture.size_vec2();
    let corner = vec2((frame % columns) as f32, (frame / columns) as f32) * cell;
    let uv = Rect::from_min_size((corner / size).to_pos2(), cell / size);
    let mut mesh = Mesh::with_texture(picture.id());
    let rect = Rect::from_min_size(at - origin * factor, cell * factor);
    mesh.add_rect_with_uv(rect, uv, look.tint(Color32::WHITE));
    ui.painter().add(Shape::mesh(mesh));
    true
}

fn paint_plain_speakers(ui: &Ui, body: Rect, model: CabModel, look: &Look) {
    let (columns, rows) = match model {
        CabModel::Us1x12 => (1, 1),
        CabModel::Us2x12 | CabModel::Blue2x12 | CabModel::Solid2x12 => (2, 1),
        CabModel::Tweed4x10 | CabModel::Green4x12 | CabModel::V304x12 => (2, 2),
        CabModel::AcousticBody | CabModel::None => return,
    };
    let area = body.shrink(body.width() * 0.06);
    let radius = (area.width() / columns as f32).min(area.height() / rows as f32) * 0.42;
    for row in 0..rows {
        for column in 0..columns {
            let at = area.min
                + vec2(
                    area.width() * (column as f32 + 0.5) / columns as f32,
                    area.height() * (row as f32 + 0.5) / rows as f32,
                );
            ui.painter()
                .circle_filled(at, radius, look.tint(Color32::from_gray(0x36)));
            ui.painter()
                .circle_filled(at, radius * 0.3, look.tint(Color32::from_gray(0x2a)));
        }
    }
}

/// A soft pool of light on the wall.
pub fn light_pool(ui: &Ui, center: Pos2, radius: Vec2, strength: f32) {
    const RINGS: usize = 6;
    const SPOKES: usize = 32;
    let mut mesh = Mesh::default();
    let color = |t: f32| {
        // Falls off smoothly, so that no edge is visible.
        let v = (1.0 - t * t).powi(2) * strength;
        Color32::from_white_alpha((v * 255.0) as u8)
    };
    mesh.colored_vertex(center, color(0.0));
    for ring in 1..=RINGS {
        let t = ring as f32 / RINGS as f32;
        for spoke in 0..SPOKES {
            let (sin, cos) = (spoke as f32 / SPOKES as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(center + vec2(cos, sin) * radius * t, color(t));
        }
    }
    let index = |ring: usize, spoke: usize| (1 + (ring - 1) * SPOKES + spoke % SPOKES) as u32;
    for spoke in 0..SPOKES {
        mesh.add_triangle(0, index(1, spoke), index(1, spoke + 1));
        for ring in 1..RINGS {
            let (a, b) = (index(ring, spoke), index(ring, spoke + 1));
            let (c, d) = (index(ring + 1, spoke), index(ring + 1, spoke + 1));
            mesh.add_triangle(a, c, b);
            mesh.add_triangle(b, c, d);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// A whole-window picture of the empty gallery. Returns false when there is none.
pub fn scene(ui: &Ui, assets: &mut Assets, id: &str, stage: Rect, tint: Color32) -> bool {
    let Some(file) = assets.manifest.scene(id).map(|s| s.file.clone()) else {
        return false;
    };
    let Some(picture) = assets.picture(&file) else {
        return false;
    };
    let window = ui.max_rect();
    // The picture covers the stage; what lies beyond repeats its outermost column.
    let uv = |x0: f32, x1: f32| Rect::from_min_max(pos2(x0, 0.0), pos2(x1, 1.0));
    let mut mesh = Mesh::with_texture(picture.id());
    let column = |x0, x1| Rect::from_min_max(pos2(x0, stage.top()), pos2(x1, stage.bottom()));
    if window.left() < stage.left() {
        mesh.add_rect_with_uv(column(window.left(), stage.left()), uv(0.001, 0.001), tint);
        mesh.add_rect_with_uv(
            column(stage.right(), window.right()),
            uv(0.999, 0.999),
            tint,
        );
    }
    mesh.add_rect_with_uv(stage, uv(0.0, 1.0), tint);
    ui.painter().add(Shape::mesh(mesh));
    true
}

/// Plain text on an object that has no knob labels of its own.
pub fn paint_labels(ui: &Ui, layout: &Layout, placed: &Placed, object: Object, opacity: f32) {
    if layout.pictures.is_some() {
        return;
    }
    for spot in &layout.spots {
        if let Some(control) = object.controls().iter().find(|c| c.id == spot.id) {
            let down = if spot.kind == Kind::Fader {
                placed.length(spot.travel) / 2.0 + 8.0
            } else {
                32.0
            };
            ui.painter().text(
                placed.point(spot.center) + vec2(0.0, down),
                Align2::CENTER_TOP,
                control.label,
                theme::text(12.0),
                Color32::from_gray(0xf0).gamma_multiply(opacity),
            );
        }
    }
}
