//! What the host can see and automate.
//!
//! The tone itself is not a parameter list: it belongs to the song and changes with the part.
//! The parameters lie on top of it and stay where they are, see [`Control`].

use ampwright_session::{Adjust, Control, Session};
use nice_plug::prelude::*;
use std::collections::BTreeMap;

const STATE_KEY: &str = "session";

#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSide {
    #[id = "left"]
    Left,
    #[id = "right"]
    Right,
}

pub struct PluginParams {
    session: Session,
    pub bypass: BoolParam,
    /// Position in the song, counted from 1.
    pub part: IntParam,
    pub side: EnumParam<InputSide>,
    /// In the order of [`Control::ALL`].
    controls: Vec<FloatParam>,
    /// Changed by the interface after an edit. Hosts only mark a project as modified when a
    /// parameter has moved, and an edited tone is not a parameter.
    pub edits: IntParam,
}

impl PluginParams {
    pub fn new(session: Session) -> Self {
        Self {
            session,
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            part: IntParam::new("Part", 1, IntRange::Linear { min: 1, max: 64 }),
            side: EnumParam::new("Input on a stereo track", InputSide::Left).non_automatable(),
            controls: Control::ALL.iter().map(|c| float(*c)).collect(),
            edits: IntParam::new(
                "Edits",
                0,
                IntRange::Linear {
                    min: 0,
                    max: 1 << 20,
                },
            )
            .non_automatable()
            .hide(),
        }
    }

    pub fn control(&self, control: Control) -> &FloatParam {
        &self.controls[control as usize]
    }

    /// Everything that lies on top of the tone, as the audio side wants it.
    pub fn adjust(&self) -> Adjust {
        let mut adjust = Adjust::default();
        adjust.bypass = self.bypass.value();
        for control in Control::ALL {
            adjust.set(*control, self.control(*control).value());
        }
        adjust
    }
}

fn float(control: Control) -> FloatParam {
    let (min, max) = control.range();
    let digits = if max - min > 5.0 { 1 } else { 2 };
    FloatParam::new(
        control.label(),
        control.default_value(),
        FloatRange::Linear { min, max },
    )
    .with_unit(control.unit())
    .with_value_to_string(formatters::v2s_f32_rounded(digits))
}

// SAFETY: the parameters live in fields of a struct that the plugin keeps in an `Arc` for its
// whole life. The vector is never changed, so its elements stay where they are.
unsafe impl Params for PluginParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        let main = [
            ("bypass", self.bypass.as_ptr()),
            ("part", self.part.as_ptr()),
            ("input_side", self.side.as_ptr()),
        ];
        let controls = Control::ALL.iter().zip(&self.controls);
        main.into_iter()
            .chain(controls.map(|(control, param)| (control.id(), param.as_ptr())))
            .chain([("edits", self.edits.as_ptr())])
            .map(|(id, param)| (id.to_owned(), param, String::new()))
            .collect()
    }

    fn serialize_fields(&self) -> BTreeMap<String, String> {
        BTreeMap::from([(STATE_KEY.to_owned(), self.session.save_state())])
    }

    fn deserialize_fields(&self, fields: &BTreeMap<String, String>) {
        if let Some(state) = fields.get(STATE_KEY)
            && let Err(e) = self.session.load_state(state)
        {
            self.session
                .notify(format!("The tone in this project could not be read: {e}"));
        }
    }
}
