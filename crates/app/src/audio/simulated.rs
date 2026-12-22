//! An interface that does not exist. A synthetic guitar plays into it, and nobody hears what
//! comes out. For tests, and to look at the app without touching any sound device.

use super::bridge::Report;
use super::relay::{Moment, Pace, Relay};
use super::{Backend, Devices, Failed, Input, Opened, Player};
use ampwright_engine::model::{Pickup, PickupPosition, PickupType};
use ampwright_engine::synth::{self, Phrase};
use ampwright_session::AudioPrefs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const INPUT: &str = "Simulated interface";
pub const BROKEN: &str = "Simulated interface that is unplugged";
pub const REASON: &str = "The interface was unplugged.";
const RATE: f64 = 48000.0;
/// 3 ms, like most devices.
const BLOCK: usize = 144;
/// The lowest string, as a MIDI note number.
const LOW_E: f64 = 40.0;
/// Peak volts of a full-scale sample.
const FULL_SCALE: f32 = 4.0;

pub struct Simulated;

struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Backend for Simulated {
    fn devices(&mut self) -> Result<Devices, String> {
        let input = |name: &str| Input {
            name: name.into(),
            channels: 2,
            microphone: false,
        };
        Ok(Devices {
            inputs: vec![input(INPUT), input(BROKEN)],
            outputs: vec!["Nobody hears this".into()],
        })
    }

    fn open(
        &mut self,
        wish: &AudioPrefs,
        make: &mut dyn FnMut(f64) -> Player,
        failed: Failed,
    ) -> Result<Opened, String> {
        let broken = wish.input.as_deref() == Some(BROKEN);
        let (notes, length) = Phrase::Riff.notes(LOW_E);
        let pickup = Pickup::new(PickupType::Humbucker, PickupPosition::Bridge);
        let guitar = synth::play(&notes, pickup, length, RATE);
        let report = Arc::new(Report::default());
        let pace = Pace {
            rate: RATE,
            step: BLOCK,
        };
        let mut relay = Relay::new(pace, pace, false, report.clone());
        let mut player = make(RATE);
        let amp_ms = player.latency() as f64 / RATE * 1000.0;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let run = move || {
            let started = Instant::now();
            let clock = || started.elapsed().as_secs_f64();
            let seconds = |blocks: usize| (blocks * BLOCK) as f64 / RATE;
            let (mut left, mut right) = ([0.0; 8 * BLOCK], [0.0; 8 * BLOCK]);
            // When everything that was played so far is over, and the time for the last block.
            let (mut end, mut worked) = (0.0f64, 0.0);
            let mut n = 0;
            while !stopped.load(Relaxed) {
                if broken && n == 60 {
                    failed(REASON.into());
                    return;
                }
                let block: [f32; BLOCK] =
                    std::array::from_fn(|i| guitar[(n * BLOCK + i) % guitar.len()] / FULL_SCALE);
                let now = clock();
                relay.captured(&block, seconds(n), now);
                let waiting = ((end - now).max(0.0) * RATE) as usize;
                let samples = relay.wanted(&Moment {
                    now,
                    waiting,
                    room: left.len(),
                    took: false,
                    worked,
                });
                let plays = end.max(now);
                player.play(
                    &mut relay,
                    &mut left[..samples],
                    &mut right[..samples],
                    plays,
                );
                worked = clock() - now;
                end = plays + samples as f64 / RATE;
                n += 1;
                thread::sleep(Duration::from_secs_f64((seconds(n + 1) - clock()).max(0.0)));
            }
        };
        let thread = thread::Builder::new()
            .name("ampwright-simulated".into())
            .spawn(run)
            .map_err(|e| e.to_string())?;
        Ok(Opened {
            _streams: Box::new(Running {
                stop,
                thread: Some(thread),
            }),
            report,
            amp_ms: amp_ms as f32,
            step: BLOCK as u32,
            hint: None,
            tick: None,
            summary: format!("{INPUT} at 48 kHz. No sound device is open."),
        })
    }

    fn has_midi(&self) -> bool {
        false
    }
}
