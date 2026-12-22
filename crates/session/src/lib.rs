//! Everything between the engine and its two front ends, the plugin and the app: the current
//! tone and its edits, switching parts without a gap, the player's guitars and interfaces,
//! and their files.
//!
//! - [`Stage`] runs inside the audio callback. It never locks, allocates or frees.
//! - [`Session`] is what an interface talks to. It can be cloned freely.
//! - A thread behind the scenes builds chains, measures loudness and frees memory.

#![forbid(unsafe_code)]

mod adjust;
mod backstage;
mod files;
mod guitar;
mod irs;
mod midi;
mod paths;
mod session;
mod shared;
mod stage;

pub use adjust::{Adjust, Control};
pub use ampwright_engine::tuner::Reading;
pub use files::{AudioPrefs, Interface, Prefs, SongPrefs, SoundAs};
pub use guitar::{Guitar, Knobs, Layout, Measured, Voice};
pub use irs::{IrError, MAX_IR_BYTES};
pub use midi::{Action, Binding, MidiSource, Trigger};
pub use paths::Paths;
pub use session::{PartState, Performance, Retuning, SaveTone, Session, State};
pub use shared::MeterView;
pub use stage::{MAX_PARTS, MAX_STEPS, Stage};
