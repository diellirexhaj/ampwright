//! Plays through Windows with as little delay as it allows.

use super::bridge::Report;
use super::devices::{Chosen, is_wireless, summary};
use super::relay::{Moment, Pace, Relay};
use super::{Failed, Opened, Player};
use ampwright_session::AudioPrefs;
use ampwright_ui::Hint;
use ampwright_wasapi::{
    Client, Fault, Output, Shape, Side, Wish, default_output, is_used_by_others, software_volume,
};
use cpal::Device;
use cpal::traits::DeviceTrait;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The largest number of samples per step that is no more than what the devices offer anyway.
const FEW: u32 = 128;

/// Everything that runs on the audio thread.
struct Voice {
    relay: Relay,
    player: Player,
    volume: Arc<AtomicU32>,
    gain: f32,
}

impl Client for Voice {
    fn captured(&mut self, samples: &[f32], recorded: f64, now: f64) {
        self.relay.captured(samples, recorded, now);
    }

    fn wanted(&mut self, output: &Output) -> usize {
        self.relay.wanted(&Moment {
            now: output.now,
            waiting: output.waiting,
            room: output.room,
            took: output.took,
            worked: output.worked,
        })
    }

    fn fill(&mut self, left: &mut [f32], right: &mut [f32], plays: f64) {
        self.player.play(&mut self.relay, left, right, plays);
        let volume = f32::from_bits(self.volume.load(Relaxed));
        if volume == 1.0 && self.gain == 1.0 {
            return;
        }
        let step = (volume - self.gain) / left.len().max(1) as f32;
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += step;
            *l *= self.gain;
            *r *= self.gain;
        }
        self.gain = volume;
    }
}

pub(super) fn open(
    wish: &AudioPrefs,
    chosen: &Chosen,
    make: &mut dyn FnMut(f64) -> Player,
    failed: Failed,
) -> Result<Opened, String> {
    let id = |device: &Device| device.id().map(|id| id.id().to_owned());
    let input = id(&chosen.input.1).map_err(super::devices::explain)?;
    let output = id(&chosen.output.1).map_err(super::devices::explain)?;
    // Taking a device away from somebody who is listening to it would be rude.
    let in_use = [&input, &output].map(|id| is_used_by_others(Some(id)));
    let alone = in_use.map(|used| !wish.share && !used);

    let report = Arc::new(Report::default());
    let volume = Arc::new(AtomicU32::new(1f32.to_bits()));
    let latency = RefCell::new(0);
    let mut attempt = |alone: [bool; 2]| {
        let wish = Wish {
            input: input.clone(),
            output: Some(output.clone()),
            channel: wish.channel as usize,
            step: wish.buffer,
            input_alone: alone[0],
            output_alone: alone[1],
        };
        let level = software_volume(Some(&output)).filter(|_| alone[1]);
        volume.store(level.unwrap_or(1.0).to_bits(), Relaxed);
        let build = |shape: &Shape| -> Box<dyn Client> {
            let pace = |side: &Side| Pace {
                rate: side.rate as f64,
                step: side.step as usize,
            };
            let player = make(shape.output.rate as f64);
            *latency.borrow_mut() = player.latency();
            Box::new(Voice {
                relay: Relay::new(
                    pace(&shape.input),
                    pace(&shape.output),
                    !shape.output.alone,
                    report.clone(),
                ),
                player,
                gain: f32::from_bits(volume.load(Relaxed)),
                volume: volume.clone(),
            })
        };
        let failed = failed.clone();
        let opened = ampwright_wasapi::open(wish, build, move |why| failed(explain(why)));
        opened.map(|(stream, shape)| (stream, shape, level.is_some()))
    };
    let mut result = attempt(alone);
    for other in [[false, true], [true, false], [false, false]] {
        let less = other != alone && (0..2).all(|i| alone[i] || !other[i]);
        if less && matches!(result, Err(f) if f != Fault::Gone && f != Fault::Denied) {
            result = attempt(other);
        }
    }
    let (stream, shape, follows_volume) = result.map_err(explain)?;

    let rates = (shape.input.rate as f64, shape.output.rate as f64);
    let step_ms = 1000.0 * shape.output.step as f64 / rates.1;
    let channel = wish.channel.min(shape.input.channels.max(1) - 1);
    let usual = wish.output.is_none().then(|| output.clone());
    let tick = move || {
        if follows_volume && let Some(level) = software_volume(Some(&output)) {
            volume.store(level.to_bits(), Relaxed);
        }
        // Somebody has plugged in headphones, or chosen another output in the system.
        usual
            .as_ref()
            .is_some_and(|old| default_output().is_ok_and(|new| new != *old))
    };
    Ok(Opened {
        _streams: Box::new(stream),
        report,
        amp_ms: (1000.0 * *latency.borrow() as f64 / rates.1) as f32,
        step: shape.output.step,
        hint: hint(wish, &shape, in_use, is_wireless(&chosen.output.1)),
        tick: Some(Box::new(tick)),
        summary: summary(channel, chosen, rates, step_ms),
    })
}

/// The first thing that would make the delay shorter.
fn hint(wish: &AudioPrefs, shape: &Shape, in_use: [bool; 2], wireless: bool) -> Option<Hint> {
    let sides = [shape.output, shape.input];
    let shared = sides.iter().any(|s| !s.alone);
    if wireless {
        Some(Hint::Wireless)
    } else if wish.share {
        Some(Hint::Share)
    } else if shared && in_use.contains(&true) {
        Some(Hint::InUse)
    } else if shared {
        Some(Hint::Refused)
    } else if wish.buffer.is_some_and(|b| b > FEW) {
        Some(Hint::Buffer)
    } else {
        None
    }
}

fn explain(why: Fault) -> String {
    match why {
        Fault::Gone => {
            "The device is gone or its settings have changed. Check the cable and start again."
                .into()
        }
        Fault::Busy => {
            "Another program has the device for itself. Close it, or let it share the device.".into()
        }
        Fault::Denied => {
            "Windows does not let programs use this input. Look for microphone access in the privacy settings."
                .into()
        }
        Fault::Unsupported => {
            "The device does not work with any format that Ampwright knows. Look for its sample rate in the sound settings of Windows."
                .into()
        }
        Fault::Other(number) => format!("The device does not work (error {number:#010x})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(alone: bool) -> Side {
        Side {
            rate: 48000,
            channels: 2,
            step: 144,
            alone,
        }
    }

    #[test]
    fn the_hint_names_what_would_help() {
        let shape = |input, output| Shape {
            input: side(input),
            output: side(output),
        };
        let prefs = AudioPrefs::default();
        let none = [false, false];
        assert_eq!(hint(&prefs, &shape(true, true), none, false), None);
        assert_eq!(
            hint(&prefs, &shape(true, true), none, true),
            Some(Hint::Wireless)
        );
        assert_eq!(
            hint(&prefs, &shape(true, false), none, false),
            Some(Hint::Refused)
        );
        assert_eq!(
            hint(&prefs, &shape(true, false), [false, true], false),
            Some(Hint::InUse)
        );
        let sharing = AudioPrefs {
            share: true,
            ..prefs.clone()
        };
        assert_eq!(
            hint(&sharing, &shape(false, false), none, false),
            Some(Hint::Share)
        );
        let large = AudioPrefs {
            buffer: Some(512),
            ..prefs
        };
        assert_eq!(
            hint(&large, &shape(true, true), none, false),
            Some(Hint::Buffer)
        );
    }
}
