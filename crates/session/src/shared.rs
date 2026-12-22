//! Numbers that the audio thread shows to everybody else.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

/// A peak that the audio thread raises and a reader takes away.
#[derive(Default)]
pub(crate) struct Peak(AtomicU32);

impl Peak {
    /// Only the audio thread calls this. A reader that takes the value in between makes at
    /// most one block's peak show up a moment later.
    pub fn raise(&self, value: f32) {
        if value > f32::from_bits(self.0.load(Relaxed)) {
            self.0.store(value.to_bits(), Relaxed);
        }
    }

    pub fn take(&self) -> f32 {
        f32::from_bits(self.0.swap(0, Relaxed))
    }
}

/// Value of [`Shared::played`] while no recording sounds.
pub(crate) const NOT_PLAYING: u64 = u64::MAX;

pub(crate) struct Shared {
    pub input: Peak,
    pub volts: Peak,
    pub output: Peak,
    /// Longest block in relation to the time it may take.
    pub load: Peak,
    pub limiting: AtomicBool,
    pub latency: AtomicU32,
    /// Counts processed samples. When it stands still, no audio is running.
    pub samples: AtomicU64,
    /// The analysis wants to hear the input.
    pub listening: AtomicBool,
    /// Samples that did not fit into the queue to the analysis.
    pub missed: AtomicU32,
    /// Samples of the recording that have sounded.
    pub played: AtomicU64,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            input: Peak::default(),
            volts: Peak::default(),
            output: Peak::default(),
            load: Peak::default(),
            limiting: AtomicBool::default(),
            latency: AtomicU32::default(),
            samples: AtomicU64::default(),
            listening: AtomicBool::default(),
            missed: AtomicU32::default(),
            played: AtomicU64::new(NOT_PLAYING),
        }
    }
}

/// Levels prepared for display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterView {
    /// Peak input in dBFS.
    pub input_db: f32,
    /// Peak at the amp in dB relative to 1 V.
    pub volts_db: f32,
    pub output_db: f32,
    pub limiting: bool,
    /// The interface reached full scale within the last seconds.
    pub clipped: bool,
    /// Worst share of the available time that a block has needed lately, 0 to 1.
    pub load: f32,
    pub running: bool,
}

pub(crate) const SILENCE_DB: f32 = -90.0;

impl Default for MeterView {
    fn default() -> Self {
        Self {
            input_db: SILENCE_DB,
            volts_db: SILENCE_DB,
            output_db: SILENCE_DB,
            limiting: false,
            clipped: false,
            load: 0.0,
            running: false,
        }
    }
}
