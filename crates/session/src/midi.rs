//! Foot switches and controllers.

use crate::adjust::Control;
use serde::{Deserialize, Serialize};

/// What a MIDI message is about, without its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MidiSource {
    Controller(u8),
    Note(u8),
    Program(u8),
}

impl MidiSource {
    pub fn label(self) -> String {
        match self {
            Self::Controller(n) => format!("Controller {n}"),
            Self::Note(n) => format!("Note {n}"),
            Self::Program(n) => format!("Program {}", n as u32 + 1),
        }
    }
}

/// A message that has just arrived.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trigger {
    pub source: MidiSource,
    /// 0 to 1: controller position or key velocity.
    pub value: f32,
}

impl Trigger {
    /// Reads the raw bytes of a channel message; other messages are ignored.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let data = |i: usize| bytes.get(i).filter(|b| **b < 0x80).copied();
        let value = |v: u8| v as f32 / 127.0;
        Some(match bytes.first()? & 0xf0 {
            0x90 => Self {
                source: MidiSource::Note(data(1)?),
                value: value(data(2)?),
            },
            0xb0 => Self {
                source: MidiSource::Controller(data(1)?),
                value: value(data(2)?),
            },
            0xc0 => Self {
                source: MidiSource::Program(data(1)?),
                value: 1.0,
            },
            _ => return None,
        })
    }
}

/// What a message does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Next,
    Previous,
    /// Position in the song, counted from 0.
    Step(u8),
    Bypass,
    Tuner,
    /// Switches the sustainer for the part that is on.
    Sustain,
    /// Turns a control; only useful with a controller.
    #[serde(with = "control_id")]
    Control(Control),
}

impl Action {
    pub fn label(self) -> String {
        match self {
            Self::Next => "Next part".into(),
            Self::Previous => "Previous part".into(),
            Self::Step(n) => format!("Part {}", n as u32 + 1),
            Self::Bypass => "Bypass".into(),
            Self::Tuner => "Tuner".into(),
            Self::Sustain => "Sustainer".into(),
            Self::Control(c) => c.label().into(),
        }
    }
}

mod control_id {
    use super::Control;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(c: &Control, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(c.id())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Control, D::Error> {
        let id = String::deserialize(d)?;
        Control::from_id(&id).ok_or_else(|| D::Error::custom(format!("unknown control {id:?}")))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Binding {
    pub source: MidiSource,
    pub action: Action,
}

/// Finds what a message should do. Without a binding of its own, a program change picks the
/// part with that number, which is what most foot controllers send out of the box.
pub fn action_for(trigger: Trigger, bindings: &[Binding]) -> Option<Action> {
    let bound = bindings.iter().find(|b| b.source == trigger.source);
    let action = match (bound, trigger.source) {
        (Some(b), _) => b.action,
        (None, MidiSource::Program(n)) => Action::Step(n),
        (None, _) => return None,
    };
    // A switch sends one message when pressed and one when released; the first one counts.
    let pressed = trigger.value >= 0.5
        || matches!(trigger.source, MidiSource::Note(_)) && trigger.value > 0.0;
    (pressed || matches!(action, Action::Control(_))).then_some(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_become_triggers() {
        let t = Trigger::from_bytes(&[0xb3, 64, 127]).unwrap();
        assert_eq!(t.source, MidiSource::Controller(64));
        assert_eq!(t.value, 1.0);
        assert_eq!(
            Trigger::from_bytes(&[0xc0, 5]).unwrap().source,
            MidiSource::Program(5)
        );
        for bytes in [
            &[][..],
            &[0xb0],
            &[0xb0, 1],
            &[0xf8],
            &[0x90, 0xff, 1],
            &[0x40, 1, 1],
        ] {
            assert_eq!(Trigger::from_bytes(bytes), None);
        }
    }

    #[test]
    fn switches_act_once_per_press() {
        let bindings = [Binding {
            source: MidiSource::Controller(64),
            action: Action::Next,
        }];
        let cc = |value| Trigger {
            source: MidiSource::Controller(64),
            value,
        };
        assert_eq!(action_for(cc(1.0), &bindings), Some(Action::Next));
        assert_eq!(action_for(cc(0.0), &bindings), None);
        let program = Trigger::from_bytes(&[0xc0, 2]).unwrap();
        assert_eq!(action_for(program, &bindings), Some(Action::Step(2)));
        let other = Trigger::from_bytes(&[0xb0, 1, 127]).unwrap();
        assert_eq!(action_for(other, &bindings), None);
    }

    #[test]
    fn bindings_survive_a_file() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct File {
            bindings: Vec<Binding>,
        }
        let file = File {
            bindings: vec![
                Binding {
                    source: MidiSource::Note(60),
                    action: Action::Step(3),
                },
                Binding {
                    source: MidiSource::Controller(11),
                    action: Action::Control(Control::Volume),
                },
                Binding {
                    source: MidiSource::Program(0),
                    action: Action::Next,
                },
            ],
        };
        let text = toml::to_string(&file).unwrap();
        assert_eq!(toml::from_str::<File>(&text).unwrap(), file, "{text}");
    }
}
