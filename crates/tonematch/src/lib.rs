//! Finds the settings that come closest to a recorded guitar.
//!
//! See [`measure`] for what is compared and [`find`] for the search.
pub mod clip;
pub mod measure;
pub mod notes;
mod search;

pub use search::{Match, MatchError, Take, find};
