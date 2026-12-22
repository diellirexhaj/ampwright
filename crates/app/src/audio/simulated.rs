//! An interface that does not exist. A synthetic guitar plays into it, and nobody hears what
//! comes out. For tests, and to look at the app without touching any sound device.

use super::bridge::bridge;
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
const BLOCK: usize = 480;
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
        let (notes, seconds) = Phrase::Riff.notes(LOW_E);
        let pickup = Pickup::new(PickupType::Humbucker, PickupPosition::Bridge);
        let guitar = synth::play(&notes, pickup, seconds, RATE);
        let (mut feed, mut drain, report) = bridge(2, wish.channel as usize, RATE, RATE);
        let mut player = make(RATE);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let run = move || {
            let started = Instant::now();
            let mut out = [0.0f32; 2 * BLOCK];
            let mut n = 0;
            while !stopped.load(Relaxed) {
                if broken && n == 20 {
                    failed(REASON.into());
                    return;
                }
                let mut block = [0.0f32; 2 * BLOCK];
                for (i, frame) in block.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    *frame = [guitar[(n * BLOCK + i) % guitar.len()] / FULL_SCALE; 2];
                }
                feed.push(&block, |x| x);
                player.fill(&mut out, 2, &mut drain, |x| x);
                n += 1;
                let next = Duration::from_secs_f64((n * BLOCK) as f64 / RATE);
                thread::sleep(next.saturating_sub(started.elapsed()));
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
            summary: format!("{INPUT} at 48 kHz. No sound device is open."),
        })
    }

    fn has_midi(&self) -> bool {
        false
    }
}
