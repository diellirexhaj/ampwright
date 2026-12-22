//! What the host can see and automate.
//!
//! The tone itself is not a parameter list: it belongs to the song and changes with the part.
//! The parameters lie on top of it and stay where they are, see [`Control`].

use ampwright_session::{Adjust, Control, Session};
use nice_plug::prelude::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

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
    /// Steps of a song that a host can reach.
    pub const PARTS: i32 = 64;
    pub const EDITS: i32 = 1 << 20;

    pub fn new(session: Session) -> Self {
        Self {
            session,
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            part: IntParam::new(
                "Part",
                1,
                IntRange::Linear {
                    min: 1,
                    max: Self::PARTS,
                },
            ),
            side: EnumParam::new("Input on a stereo track", InputSide::Left).non_automatable(),
            controls: Control::ALL.iter().map(|c| float(*c)).collect(),
            edits: IntParam::new(
                "Edits",
                0,
                IntRange::Linear {
                    min: 0,
                    max: Self::EDITS,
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

/// The window writes a new part into the parameter after it has been switched, so that the host
/// can record it. When that value comes back through the host, it must not switch again: the
/// player may be further by then.
#[derive(Default)]
pub struct Echo(AtomicU64);

impl Echo {
    pub fn expect(&self, part: i32) {
        self.0.fetch_or(Self::bit(part), Relaxed);
    }

    /// Whether this new value of the parameter is only an echo.
    pub fn is(&self, part: i32) -> bool {
        let echo = self.0.load(Relaxed) & Self::bit(part) != 0;
        if echo {
            // The host may have left out what came before it.
            self.0.store(0, Relaxed);
        }
        echo
    }

    fn bit(part: i32) -> u64 {
        1 << (part.clamp(1, 64) - 1)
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
