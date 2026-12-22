//! The signal path of Ampwright. Pure computation: no files, no devices, no threads.
//!
//! Everything that allocates happens when a chain is built. Processing never allocates,
//! locks or blocks, so it can run inside an audio callback.
#![forbid(unsafe_code)]

pub mod amp;
pub mod cab;
pub mod calibration;
pub mod chain;
pub mod delay;
pub mod drive;
pub mod dsp;
pub mod dynamics;
pub mod eq;
pub mod listening;
pub mod loudness;
pub mod model;
pub mod modulation;
pub mod pickup;
pub mod pitch;
pub mod reverb;
pub mod rig;
pub mod sustainer;
pub mod synth;
pub mod tonestack;
pub mod tuner;
pub mod tuning;
pub mod volume;
pub mod wah;
