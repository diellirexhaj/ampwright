//! What runs inside the output callback of the app.

use super::bridge::Drain;
use ampwright_session::{Adjust, Control, Stage};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Frames that are worked on at once.
const BLOCK: usize = 512;
/// The sound comes up in this time after a start.
const RISE_SECONDS: f32 = 0.2;

/// The app's own controls in a form that the audio callback can read without waiting.
pub struct Controls {
    values: [AtomicU32; Control::COUNT],
    bypass: AtomicBool,
}

impl Default for Controls {
    fn default() -> Self {
        let controls = Self {
            values: [const { AtomicU32::new(0) }; Control::COUNT],
            bypass: AtomicBool::new(false),
        };
        controls.set(&Adjust::default());
        controls
    }
}

impl Controls {
    pub fn set(&self, adjust: &Adjust) {
        for (slot, control) in self.values.iter().zip(Control::ALL) {
            slot.store(adjust.get(*control).to_bits(), Relaxed);
        }
        self.bypass.store(adjust.bypass, Relaxed);
    }

    pub fn get(&self) -> Adjust {
        let mut adjust = Adjust::default();
        for (slot, control) in self.values.iter().zip(Control::ALL) {
            adjust.set(*control, f32::from_bits(slot.load(Relaxed)));
        }
        adjust.bypass = self.bypass.load(Relaxed);
        adjust
    }
}

/// Fills the blocks of the output device. It neither allocates nor waits.
pub struct Player {
    stage: Stage,
    controls: Arc<Controls>,
    guitar: [f32; BLOCK],
    left: [f32; BLOCK],
    right: [f32; BLOCK],
    gain: f32,
    rise: f32,
}

impl Player {
    pub fn new(stage: Stage, controls: Arc<Controls>, rate: f64) -> Self {
        Self {
            stage,
            controls,
            guitar: [0.0; BLOCK],
            left: [0.0; BLOCK],
            right: [0.0; BLOCK],
            gain: 0.0,
            rise: 1.0 / (RISE_SECONDS * rate as f32),
        }
    }

    /// Delay of the amp itself in samples.
    pub fn latency(&self) -> usize {
        self.stage.latency()
    }

    /// Fills interleaved samples. The first two channels get left and right, a single one gets
    /// both, all others stay silent.
    pub fn fill<T>(
        &mut self,
        out: &mut [T],
        channels: usize,
        guitar: &mut Drain,
        convert: impl Fn(f32) -> T,
    ) {
        let channels = channels.max(1);
        self.stage.set_adjust(self.controls.get());
        for part in out.chunks_mut(BLOCK * channels) {
            let n = part.len() / channels;
            let (left, right) = (&mut self.left[..n], &mut self.right[..n]);
            guitar.read(&mut self.guitar[..n]);
            self.stage.process(&self.guitar[..n], left, right);
            for ((frame, l), r) in part.chunks_exact_mut(channels).zip(left).zip(right) {
                self.gain = (self.gain + self.rise).min(1.0);
                let (l, r) = (*l * self.gain, *r * self.gain);
                for (channel, x) in frame.iter_mut().enumerate() {
                    *x = convert(match channel {
                        0 if channels == 1 => (l + r) * 0.5,
                        0 => l,
                        1 => r,
                        _ => 0.0,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::bridge::bridge;
    use super::*;
    use ampwright_session::{Paths, Session};

    #[test]
    fn channels_are_filled_in_blocks_of_any_size() {
        let session = Session::new(Paths::none());
        for channels in [1, 2, 6] {
            let stage = session.start(48000.0, Adjust::default(), false);
            let mut player = Player::new(stage, Arc::default(), 48000.0);
            let (mut feed, mut drain, _) = bridge(1, 0, 48000.0, 48000.0);
            let mut heard = vec![0.0f32; channels];
            for n in 0..200usize {
                let string = |i: usize| {
                    let t = (n * 1200 + i) as f32 / 48000.0;
                    (std::f32::consts::TAU * 196.0 * t).sin() * 0.05
                };
                let input: Vec<f32> = (0..1200).map(string).collect();
                feed.push(&input, |x| x);
                let mut out = vec![7.0f32; 1200 * channels];
                player.fill(&mut out, channels, &mut drain, |x| x);
                for frame in out.chunks(channels) {
                    for (peak, x) in heard.iter_mut().zip(frame) {
                        *peak = peak.max(x.abs());
                    }
                }
            }
            for (channel, peak) in heard.iter().enumerate() {
                assert_eq!(*peak > 0.01, channel < 2, "{channel} of {channels}: {peak}");
                assert!(*peak <= 1.0);
            }
        }
    }

    #[test]
    fn controls_survive_the_way_to_the_callback() {
        let mut adjust = Adjust::default();
        adjust.set(Control::Gain, -2.5);
        adjust.set(Control::ReverbMix, 0.25);
        adjust.bypass = true;
        let controls = Controls::default();
        assert_eq!(controls.get(), Adjust::default());
        controls.set(&adjust);
        assert_eq!(controls.get(), adjust);
    }
}
