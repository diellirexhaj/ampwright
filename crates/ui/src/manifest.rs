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
    /// Cabinets: the line on which an amp on top of it stands.
    pub stand_y: Option<f32>,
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

/// A film strip: one picture with all positions of a control.
#[derive(Clone, Debug, Deserialize)]
pub struct Strip {
    pub file: String,
    pub frames: u32,
    #[serde(default = "one")]
    pub columns: u32,
    pub cell: [f32; 2],
    /// The point of a cell that lies on the control's centre. The middle if it is missing.
    #[serde(default)]
    pub origin: Option<[f32; 2]>,
}

#[derive(Debug, Deserialize)]
pub struct Sprite {
    pub id: String,
    #[serde(flatten)]
    pub strip: Strip,
    /// The same for the small picture of the object.
    pub room: Option<Strip>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::file;
    use crate::objects::{Object as Exhibit, mic_picture};
    use ampwright_engine::model::*;
    use std::collections::BTreeSet;

    /// The settings of every model that has a picture of its own.
    fn all_settings() -> Vec<ChainSettings> {
        let mut all = Vec::new();
        let mut add = |change: &dyn Fn(&mut ChainSettings)| {
            let mut s = ChainSettings::default();
            change(&mut s);
            all.push(s);
        };
        for model in DriveModel::ALL {
            add(&|s| s.drive.model = *model);
        }
        for model in AmpModel::ALL {
            add(&|s| s.amp.model = *model);
        }
        for model in CabModel::ALL {
            add(&|s| s.cab.model = *model);
        }
        for kind in ModKind::ALL {
            add(&|s| s.modulation.kind = *kind);
        }
        for kind in DelayKind::ALL {
            add(&|s| s.delay.kind = *kind);
        }
        for kind in ReverbKind::ALL {
            add(&|s| s.reverb.kind = *kind);
        }
        all
    }

    #[test]
    fn every_model_has_a_picture_with_all_its_controls() {
        let Some(text) = file("ui/manifest.toml") else {
            eprintln!("built without pictures");
            return;
        };
        let manifest = Manifest::read(std::str::from_utf8(text).unwrap()).unwrap();
        let mut faults = BTreeSet::new();
        let mut check = |id: String, controls: BTreeSet<&str>| {
            let Some(object) = manifest.object(&id) else {
                faults.insert(format!("{id} is missing"));
                return;
            };
            for name in [&object.closeup, &object.room] {
                if file(&format!("ui/{name}")).is_none() {
                    faults.insert(format!("{name} is missing"));
                }
            }
            let turned = object.controls.iter();
            let turned = turned.filter(|c| matches!(c.kind, Kind::Knob | Kind::Fader));
            let there: BTreeSet<&str> = turned.map(|c| c.id.as_str()).collect();
            if there != controls {
                faults.insert(format!("{id} has {there:?} instead of {controls:?}"));
            }
            for spot in &object.controls {
                match manifest.sprite(&spot.sprite) {
                    Some(sprite) => {
                        for strip in sprite.room.iter().chain([&sprite.strip]) {
                            if file(&format!("ui/{}", strip.file)).is_none() {
                                faults.insert(format!("{} is missing", strip.file));
                            }
                        }
                    }
                    None => {
                        faults.insert(format!("{id}: there is no {}", spot.sprite));
                    }
                }
            }
        };
        for s in all_settings() {
            for object in Exhibit::ALL {
                let controls = object.controls().iter().map(|c| c.id).collect();
                check(object.picture(&s), controls);
            }
        }
        for kind in PickupType::ALL {
            check(format!("pickup/{}", kind.id()), BTreeSet::new());
        }
        for mic in MicModel::ALL {
            check(mic_picture(*mic).into(), BTreeSet::new());
        }
        check("tuner/tuner".into(), BTreeSet::new());
        assert!(faults.is_empty(), "{faults:#?}");
        assert!(manifest.object("tuner/tuner").unwrap().screen.is_some());
    }
}
