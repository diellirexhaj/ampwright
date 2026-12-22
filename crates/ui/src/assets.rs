//! Pictures: decoded by a thread of their own, kept while they are in use.

use crate::manifest::Manifest;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/files.rs"));
}

/// Video memory for pictures that are not on screen any more.
const KEEP_BYTES: usize = 90 << 20;

/// A file below `assets/`.
pub fn file(name: &str) -> Option<&'static [u8]> {
    embedded::FILES
        .binary_search_by_key(&name, |(n, _)| n)
        .ok()
        .map(|i| embedded::FILES[i].1)
}

enum Slot {
    Loading,
    /// The picture and the frame in which it was last drawn.
    Ready(TextureHandle, u64),
    /// Not there or damaged: something plain is drawn instead.
    Missing,
}

pub struct Assets {
    pub manifest: Manifest,
    slots: HashMap<String, Slot>,
    wanted: Sender<String>,
    decoded: Receiver<(String, Option<ColorImage>)>,
    frame: u64,
}

fn decode(name: &str) -> Option<ColorImage> {
    let picture = image::load_from_memory(file(&format!("ui/{name}"))?).ok()?;
    let picture = picture.into_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
}

impl Assets {
    pub fn new(ctx: &Context) -> Self {
        let manifest = file("ui/manifest.toml")
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .and_then(|text| Manifest::read(text).ok())
            .unwrap_or_default();
        let (wanted, orders) = channel::<String>();
        let (done, decoded) = channel();
        let ctx = ctx.clone();
        // Without this thread nothing is ever decoded and the plain panels stay, which is
        // better than no window at all.
        let _ = thread::Builder::new()
            .name("ampwright-pictures".into())
            .spawn(move || {
                for name in orders {
                    let picture = decode(&name);
                    if done.send((name, picture)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        Self {
            manifest,
            slots: HashMap::new(),
            wanted,
            decoded,
            frame: 0,
        }
    }

    /// Call once per frame before anything is drawn.
    pub fn begin_frame(&mut self, ctx: &Context) {
        self.frame += 1;
        while let Ok((name, picture)) = self.decoded.try_recv() {
            let slot = picture.map_or(Slot::Missing, |p| {
                let options = TextureOptions::LINEAR;
                Slot::Ready(ctx.load_texture(name.clone(), p, options), self.frame)
            });
            self.slots.insert(name, slot);
        }
        self.forget_old();
    }

    /// The picture if it is there; otherwise it is ordered.
    pub fn picture(&mut self, name: &str) -> Option<TextureHandle> {
        match self.slots.get_mut(name) {
            Some(Slot::Ready(texture, used)) => {
                *used = self.frame;
                Some(texture.clone())
            }
            Some(_) => None,
            None => {
                self.slots.insert(name.to_owned(), Slot::Loading);
                let _ = self.wanted.send(name.to_owned());
                None
            }
        }
    }

    /// True while a picture is on its way.
    pub fn is_loading(&self) -> bool {
        self.slots.values().any(|s| matches!(s, Slot::Loading))
    }

    pub fn is_missing(&self, name: &str) -> bool {
        matches!(self.slots.get(name), Some(Slot::Missing))
    }

    pub fn bytes(&self) -> usize {
        self.slots
            .values()
            .map(|s| match s {
                Slot::Ready(t, _) => t.byte_size(),
                _ => 0,
            })
            .sum()
    }

    fn forget_old(&mut self) {
        while self.bytes() > KEEP_BYTES {
            let oldest = self
                .slots
                .iter()
                .filter_map(|(name, slot)| match slot {
                    Slot::Ready(_, used) if *used + 2 < self.frame => Some((*used, name.clone())),
                    _ => None,
                })
                .min();
            let Some((_, name)) = oldest else { return };
            self.slots.remove(&name);
        }
    }
}
