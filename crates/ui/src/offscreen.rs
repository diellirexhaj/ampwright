//! Draws the window into a picture without a window: for screenshots and for tests on machines
//! without a graphics card.

use egui::epaint::{ClippedPrimitive, ImageData, Mesh, Primitive};
use egui::{
    Color32, Context, DroppedFileHandle, FullOutput, Pos2, RawInput, Rect, TextureId, Ui, Vec2,
    pos2,
};
use std::collections::HashMap;

/// A texture that egui has handed over.
struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

/// A window that exists only in memory.
pub struct Offscreen {
    pub ctx: Context,
    size: Vec2,
    pixels_per_point: f32,
    textures: HashMap<TextureId, Texture>,
    time: f64,
    /// Files that somebody drops on the window in the next frame.
    pub dropped: Vec<DroppedFileHandle>,
}

/// RGBA picture with straight alpha, which is opaque everywhere.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl Offscreen {
    pub fn new(size: Vec2, pixels_per_point: f32) -> Self {
        Self {
            ctx: Context::default(),
            size,
            pixels_per_point,
            textures: HashMap::new(),
            time: 0.0,
            dropped: Vec::new(),
        }
    }

    /// Runs one frame, `seconds` after the last one, with these events.
    pub fn frame(
        &mut self,
        seconds: f64,
        events: Vec<egui::Event>,
        show: impl FnMut(&mut Ui),
    ) -> FullOutput {
        self.time += seconds;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                self.size / self.ctx.zoom_factor(),
            )),
            time: Some(self.time),
            predicted_dt: seconds as f32,
            focused: true,
            // The picture of the room is wider than what egui assumes without this.
            max_texture_side: Some(8192),
            events,
            dropped_files: std::mem::take(&mut self.dropped),
            ..RawInput::default()
        };
        let id = input.viewport_id;
        input
            .viewports
            .entry(id)
            .or_default()
            .native_pixels_per_point = Some(self.pixels_per_point);
        let mut output = self.ctx.run_ui(input, show);
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas {
                self.upload(*id, delta);
            }
        }
        // egui insists that somebody has dealt with them.
        output.textures_delta.clear();
        output
    }

    fn upload(&mut self, id: TextureId, delta: &egui::epaint::ImageDelta) {
        let ImageData::Color(image) = &delta.image;
        match delta.pos {
            None => {
                self.textures.insert(
                    id,
                    Texture {
                        size: image.size,
                        pixels: image.pixels.clone(),
                    },
                );
            }
            Some([x, y]) => {
                let Some(texture) = self.textures.get_mut(&id) else {
                    return;
                };
                for (row, line) in image.pixels.chunks(image.size[0]).enumerate() {
                    let start = (y + row) * texture.size[0] + x;
                    texture.pixels[start..start + line.len()].copy_from_slice(line);
                }
            }
        }
    }

    pub fn draw(&self, output: FullOutput) -> Picture {
        let ppp = output.pixels_per_point;
        let (width, height) = (
            (self.size.x * self.pixels_per_point) as usize,
            (self.size.y * self.pixels_per_point) as usize,
        );
        let mut target = vec![Color32::BLACK; width * height];
        let primitives = self.ctx.tessellate(output.shapes, ppp);
        for ClippedPrimitive {
            clip_rect,
            primitive,
        } in &primitives
        {
            if let Primitive::Mesh(mesh) = primitive
                && let Some(texture) = self.textures.get(&mesh.texture_id)
            {
                fill(&mut target, [width, height], *clip_rect, mesh, texture, ppp);
            }
        }
        Picture {
            width,
            height,
            rgba: target.iter().flat_map(|c| c.to_array()).collect(),
        }
    }
}

fn fill(
    target: &mut [Color32],
    [width, height]: [usize; 2],
    clip: Rect,
    mesh: &Mesh,
    texture: &Texture,
    ppp: f32,
) {
    let clip = [
        (clip.min.x * ppp).round().max(0.0) as i32,
        (clip.min.y * ppp).round().max(0.0) as i32,
        ((clip.max.x * ppp).round() as i32).min(width as i32),
        ((clip.max.y * ppp).round() as i32).min(height as i32),
    ];
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| mesh.vertices[i as usize]);
        let [pa, pb, pc] = [a, b, c].map(|v| (v.pos.to_vec2() * ppp).to_pos2());
        let area = cross(pa, pb, pc);
        if area == 0.0 {
            continue;
        }
        let min_max = |f: fn(Pos2) -> f32| {
            let v = [pa, pb, pc].map(f);
            (
                v.iter().copied().fold(f32::MAX, f32::min),
                v.iter().copied().fold(f32::MIN, f32::max),
            )
        };
        let (x0, x1) = min_max(|p| p.x);
        let (y0, y1) = min_max(|p| p.y);
        for y in (y0.floor() as i32).max(clip[1])..(y1.ceil() as i32).min(clip[3]) {
            for x in (x0.floor() as i32).max(clip[0])..(x1.ceil() as i32).min(clip[2]) {
                let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                let w = [cross(pb, pc, p), cross(pc, pa, p), cross(pa, pb, p)].map(|v| v / area);
                if !covers(w, [pa, pb, pc], area) {
                    continue;
                }
                let mix = |f: fn(&egui::epaint::Vertex) -> f32| {
                    w[0] * f(&a) + w[1] * f(&b) + w[2] * f(&c)
                };
                let color = [
                    mix(|v| v.color.r() as f32),
                    mix(|v| v.color.g() as f32),
                    mix(|v| v.color.b() as f32),
                    mix(|v| v.color.a() as f32),
                ];
                let texel = texture.sample(mix(|v| v.uv.x), mix(|v| v.uv.y));
                let slot = &mut target[y as usize * width + x as usize];
                let alpha = texel[3] * color[3] / 255.0;
                let blend = |i: usize, old: u8| {
                    let new = texel[i] * color[i] / 255.0;
                    (new + old as f32 * (1.0 - alpha / 255.0))
                        .round()
                        .min(255.0) as u8
                };
                *slot =
                    Color32::from_rgb(blend(0, slot.r()), blend(1, slot.g()), blend(2, slot.b()));
            }
        }
    }
}

fn cross(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Whether a pixel belongs to a triangle. A point on an edge belongs to only one of the two
/// triangles that share it, otherwise half-transparent areas would show their seams.
fn covers(w: [f32; 3], [a, b, c]: [Pos2; 3], area: f32) -> bool {
    let edges = [(b, c), (c, a), (a, b)];
    w.iter().zip(edges).all(|(w, (from, to))| {
        let d = if area > 0.0 { to - from } else { from - to };
        *w > 0.0 || *w == 0.0 && (d.y < 0.0 || d.y == 0.0 && d.x > 0.0)
    })
}

impl Texture {
    /// Bilinear, like the graphics card does it.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let [w, h] = self.size;
        let x = (u * w as f32 - 0.5).clamp(0.0, w as f32 - 1.0);
        let y = (v * h as f32 - 0.5).clamp(0.0, h as f32 - 1.0);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let at = |x: usize, y: usize| self.pixels[y * w + x].to_array().map(f32::from);
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        std::array::from_fn(|i| {
            (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy
        })
    }
}
