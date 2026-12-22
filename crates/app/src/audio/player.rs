//! What runs on the audio thread of the app.

use super::relay::Relay;
use ampwright_session::{Adjust, Control, Stage};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Frames that are worked on at once.
const BLOCK: usize = 512;
/// The sound comes up in this time after a start.
const RISE_SECONDS: f32 = 0.2;

/// Where the guitar comes from.
pub trait Source {
    /// Fills a block. Its first sample will be heard at `plays`, in seconds.
    fn read(&mut self, out: &mut [f32], plays: f64);

    /// False at the start, while nothing should be heard.
    fn is_settled(&self) -> bool;
}

impl Source for Relay {
    fn read(&mut self, out: &mut [f32], plays: f64) {
        Self::read(self, out, plays);
    }

    fn is_settled(&self) -> bool {
        Self::is_settled(self)
    }
}

#[cfg(any(not(windows), test))]
impl Source for super::bridge::Drain {
    fn read(&mut self, out: &mut [f32], plays: f64) {
        Self::read(self, out, plays);
    }

    fn is_settled(&self) -> bool {
        Self::is_settled(self)
    }
}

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
    gain: f32,
    rise: f32,
    rate: f64,
}

impl Player {
    pub fn new(stage: Stage, controls: Arc<Controls>, rate: f64) -> Self {
        Self {
            stage,
            controls,
            guitar: [0.0; BLOCK],
            gain: 0.0,
            rise: 1.0 / (RISE_SECONDS * rate as f32),
            rate,
        }
    }

    /// Delay of the amp itself in samples.
    pub fn latency(&self) -> usize {
        self.stage.latency()
    }

    /// Plays the next samples of the guitar. The first of them will be heard at `plays`.
    pub fn play(
        &mut self,
        guitar: &mut dyn Source,
        left: &mut [f32],
        right: &mut [f32],
        mut plays: f64,
    ) {
        self.stage.set_adjust(self.controls.get());
        for (left, right) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {
            let input = &mut self.guitar[..left.len()];
            guitar.read(input, plays);
            plays += left.len() as f64 / self.rate;
            self.stage.process(input, left, right);
            if self.gain >= 1.0 {
                continue;
            }
            let rise = if guitar.is_settled() { self.rise } else { 0.0 };
            for (l, r) in left.iter_mut().zip(right) {
                self.gain = (self.gain + rise).min(1.0);
                *l *= self.gain;
                *r *= self.gain;
            }
        }
    }

    /// Fills interleaved samples. The first two channels get left and right, a single one gets
    /// both, all others stay silent.
    #[cfg(any(not(windows), test))]
    pub fn fill<T>(
        &mut self,
        guitar: &mut dyn Source,
        out: &mut [T],
        channels: usize,
        mut plays: f64,
        convert: impl Fn(f32) -> T,
    ) {
        let channels = channels.max(1);
        let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);
        for part in out.chunks_mut(BLOCK * channels) {
            let n = part.len() / channels;
            let (left, right) = (&mut left[..n], &mut right[..n]);
            self.play(guitar, left, right, plays);
            plays += n as f64 / self.rate;
            for ((frame, l), r) in part.chunks_exact_mut(channels).zip(left).zip(right) {
                for (channel, x) in frame.iter_mut().enumerate() {
                    *x = convert(match channel {
                        0 if channels == 1 => (*l + *r) * 0.5,
                        0 => *l,
                        1 => *r,
                        _ => 0.0,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::bridge::{Wires, bridge};
    use super::*;
    use crate::allocations;
    use ampwright_session::{Paths, Session};

    #[test]
    fn channels_are_filled_in_blocks_of_any_size() {
        let session = Session::new(Paths::none());
        for channels in [1, 2, 6] {
            let stage = session.start(48000.0, Adjust::default(), false);
            let mut player = Player::new(stage, Arc::default(), 48000.0);
            let (mut feed, mut drain, _) = bridge(Wires {
                channels: 1,
                channel: 0,
                from: 48000.0,
                to: 48000.0,
                one_clock: false,
            });
            let mut heard = vec![0.0f32; channels];
            for n in 0..200usize {
                let string = |i: usize| {
                    let t = (n * 1200 + i) as f32 / 48000.0;
                    (std::f32::consts::TAU * 196.0 * t).sin() * 0.05
                };
                let input: Vec<f32> = (0..1200).map(string).collect();
                let time = n as f64 * 0.025;
                feed.push(&input, time, time, |x| x);
                let mut out = vec![7.0f32; 1200 * channels];
                allocations::none(|| {
                    player.fill(&mut drain, &mut out, channels, time, |x| x);
                });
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
