//! The list of pictures that `art/` has rendered, see `docs/ART.md`.

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct Manifest {
    #[serde(default = "two")]
    pub scale: f32,
    #[serde(default)]
    pub room_has_knobs: bool,
    #[serde(default, rename = "object")]
    pub objects: Vec<Object>,
    #[serde(default, rename = "sprite")]
    pub sprites: Vec<Sprite>,
    /// The gallery itself.
    #[serde(default, rename = "scene")]
    pub scenes: Vec<Scene>,
}

fn two() -> f32 {
    2.0
}

#[derive(Debug, Deserialize)]
pub struct Object {
    pub id: String,
    pub closeup: String,
    pub room: String,
    pub size: [f32; 2],
    pub room_size: [f32; 2],
    /// x, y, width and height without the shadow, in close-up pixels.
    pub body: [f32; 4],
    pub floor_y: f32,
    /// The glass of the tuner: x, y, width and height.
    pub screen: Option<[f32; 4]>,
    #[serde(default, rename = "control")]
    pub controls: Vec<Spot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Knob,
    Fader,
    Power,
    Lamp,
}

/// Where a control sits on an object.
#[derive(Debug, Deserialize)]
pub struct Spot {
    pub id: String,
    pub kind: Kind,
    #[serde(default)]
    pub sprite: String,
    pub center: [f32; 2],
    #[serde(default)]
    pub travel: f32,
}

#[derive(Debug, Deserialize)]
pub struct Sprite {
    pub id: String,
    pub file: String,
    pub frames: u32,
    #[serde(default = "one")]
    pub columns: u32,
    pub cell: [f32; 2],
    /// The point of a cell that lies on the control's centre. The middle if it is missing.
    #[serde(default)]
    pub origin: Option<[f32; 2]>,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Deserialize)]
pub struct Scene {
    pub id: String,
    pub file: String,
}

impl Manifest {
    pub fn read(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.message().to_owned())
    }

    pub fn object(&self, id: &str) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    pub fn sprite(&self, id: &str) -> Option<&Sprite> {
        self.sprites.iter().find(|s| s.id == id)
    }

    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }
}
