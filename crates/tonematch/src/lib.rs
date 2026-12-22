//! Finds the settings that come closest to a recorded guitar.
//!
//! [`Clip`] reads a recording, [`find`] searches. See [`measure`] for what is compared.
#![forbid(unsafe_code)]

mod clip;
pub mod measure;
mod notes;
mod search;

pub use clip::{Clip, Place, Side};
pub use search::{Match, MatchError, Start, Verdict, find, step_back};

/// The shortest part of a recording, in seconds, in which there is enough to go by.
pub const SHORTEST: f64 = 4.0;
