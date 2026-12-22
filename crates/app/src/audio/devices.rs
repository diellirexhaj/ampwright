//! The sound devices of the computer.

use super::bridge::{Drain, Feed, bridge};
use super::{Backend, Devices, Failed, Input, Opened, Player};
use ampwright_session::AudioPrefs;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, DeviceType, ErrorKind, FromSample, InterfaceType, Sample, SampleFormat,
    SizedSample, Stream, StreamConfig, SupportedBufferSize, SupportedStreamConfig,
};
use std::time::Duration;

/// Time that a device gets to answer.
const PATIENCE: Option<Duration> = Some(Duration::from_secs(5));

pub struct System {
    host: cpal::Host,
}

impl System {
    pub fn new() -> Self {
        Self {
            host: cpal::default_host(),
        }
    }

    fn inputs(&self) -> Result<Vec<(String, Device)>, String> {
        Ok(named(self.host.input_devices().map_err(explain)?))
    }

    fn outputs(&self) -> Result<Vec<(String, Device)>, String> {
        Ok(named(self.host.output_devices().map_err(explain)?))
    }
}

/// Devices with names that are different from each other.
fn named(devices: impl Iterator<Item = Device>) -> Vec<(String, Device)> {
    let mut found: Vec<(String, Device)> = Vec::new();
    for device in devices {
        let Ok(about) = device.description() else {
            continue;
        };
        let name = about.name().trim();
        let mut unique = name.to_owned();
        let mut n = 2;
        while found.iter().any(|f| f.0 == unique) {
            unique = format!("{name} ({n})");
            n += 1;
        }
        found.push((unique, device));
    }
    found
}

fn find(devices: Vec<(String, Device)>, name: &str) -> Result<(String, Device), String> {
    let mut devices = devices.into_iter();
    devices
        .find(|d| d.0 == name)
        .ok_or_else(|| format!("{name} is not connected."))
}

impl Backend for System {
    fn devices(&mut self) -> Result<Devices, String> {
        let inputs = self.inputs()?.into_iter().filter_map(|(name, device)| {
            Some(Input {
                channels: device.default_input_config().ok()?.channels(),
                microphone: is_microphone(&device),
                name,
            })
        });
        Ok(Devices {
            inputs: inputs.collect(),
            outputs: self.outputs()?.into_iter().map(|o| o.0).collect(),
        })
    }

    fn open(
        &mut self,
        wish: &AudioPrefs,
        make: &mut dyn FnMut(f64) -> Player,
        failed: Failed,
    ) -> Result<Opened, String> {
        let input = find(self.inputs()?, wish.input.as_deref().unwrap_or_default())?;
        let output = match &wish.output {
            Some(name) => find(self.outputs()?, name)?,
            None => {
                let device = self.host.default_output_device();
                let device = device.ok_or("There is no output for the sound.")?;
                let name = device.description().map_err(explain)?.name().to_owned();
                (name, device)
            }
        };
        let from = input.1.default_input_config().map_err(explain)?;
        let to = output_config(&output.1, &from)?;
        let (from_rate, to_rate) = (from.sample_rate() as f64, to.sample_rate() as f64);
        let channels = from.channels() as usize;
        let (feed, drain, report) = bridge(channels, wish.channel as usize, from_rate, to_rate);
        let player = make(to_rate);
        let amp_ms = player.latency() as f64 / to_rate * 1000.0;

        let in_stream = open_input(&input.1, &from, wish.buffer, feed, failed.clone())?;
        let out_stream = open_output(&output.1, &to, wish.buffer, player, drain, failed)?;
        out_stream.play().map_err(explain)?;
        in_stream.play().map_err(explain)?;

        let rate = if from_rate == to_rate {
            format!("{} kHz", from_rate / 1000.0)
        } else {
            format!("{} to {} kHz", from_rate / 1000.0, to_rate / 1000.0)
        };
        Ok(Opened {
            _streams: Box::new((in_stream, out_stream)),
            report,
            summary: format!(
                "Running at {rate}, from input {} of {} to {}. The amp itself takes {amp_ms:.1} ms.",
                wish.channel.min(from.channels().max(1) - 1) + 1,
                input.0,
                output.0
            ),
        })
    }
}

/// Built-in and headset microphones: a guitar cannot be plugged in there, and with
/// loudspeakers they howl.
fn is_microphone(device: &Device) -> bool {
    use DeviceType::{Handset, Headset, Microphone};
    use InterfaceType::{FireWire, Thunderbolt, Usb};
    device.description().is_ok_and(|d| {
        matches!(d.device_type(), Microphone | Headset | Handset)
            && !matches!(d.interface_type(), Usb | FireWire | Thunderbolt)
    })
}

/// The output at the sample rate of the input if it can do that, otherwise as it is.
fn output_config(
    output: &Device,
    input: &SupportedStreamConfig,
) -> Result<SupportedStreamConfig, String> {
    let usual = output.default_output_config().map_err(explain)?;
    if usual.sample_rate() == input.sample_rate() {
        return Ok(usual);
    }
    let mut all = output.supported_output_configs().map_err(explain)?;
    let same = all.find_map(|c| {
        let alike = c.channels() == usual.channels() && c.sample_format() == usual.sample_format();
        c.try_with_sample_rate(input.sample_rate())
            .filter(|_| alike)
    });
    Ok(same.unwrap_or(usual))
}

fn stream_config(config: &SupportedStreamConfig, buffer: Option<u32>) -> StreamConfig {
    let buffer_size = match (buffer, config.buffer_size()) {
        (Some(n), SupportedBufferSize::Range { min, max }) => {
            BufferSize::Fixed(n.clamp(*min, *max))
        }
        (Some(n), SupportedBufferSize::Unknown) => BufferSize::Fixed(n),
        (None, _) => BufferSize::Default,
    };
    StreamConfig {
        buffer_size,
        ..config.config()
    }
}

/// Passes on what stops the sound, and nothing else.
fn watch(failed: Failed) -> impl FnMut(cpal::Error) + Send + 'static {
    move |e| match e.kind() {
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => {}
        _ => failed(explain(e)),
    }
}

fn open_input(
    device: &Device,
    config: &SupportedStreamConfig,
    buffer: Option<u32>,
    feed: Feed,
    failed: Failed,
) -> Result<Stream, String> {
    fn build<T: SizedSample>(
        device: &Device,
        config: StreamConfig,
        mut feed: Feed,
        failed: Failed,
    ) -> Result<Stream, cpal::Error>
    where
        f32: FromSample<T>,
    {
        let callback = move |data: &[T], _: &cpal::InputCallbackInfo| {
            feed.push(data, f32::from_sample);
        };
        device.build_input_stream(config, callback, watch(failed), PATIENCE)
    }
    let settings = stream_config(config, buffer);
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(device, settings, feed, failed),
        SampleFormat::I16 => build::<i16>(device, settings, feed, failed),
        SampleFormat::I24 => build::<cpal::I24>(device, settings, feed, failed),
        SampleFormat::I32 => build::<i32>(device, settings, feed, failed),
        SampleFormat::F64 => build::<f64>(device, settings, feed, failed),
        other => {
            return Err(format!(
                "The input works with {other}, which is not supported."
            ));
        }
    };
    stream.map_err(explain)
}

fn open_output(
    device: &Device,
    config: &SupportedStreamConfig,
    buffer: Option<u32>,
    player: Player,
    drain: Drain,
    failed: Failed,
) -> Result<Stream, String> {
    fn build<T: SizedSample + FromSample<f32>>(
        device: &Device,
        config: StreamConfig,
        mut player: Player,
        mut drain: Drain,
        failed: Failed,
    ) -> Result<Stream, cpal::Error> {
        let channels = config.channels as usize;
        let callback = move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            player.fill(data, channels, &mut drain, T::from_sample);
        };
        device.build_output_stream(config, callback, watch(failed), PATIENCE)
    }
    let settings = stream_config(config, buffer);
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(device, settings, player, drain, failed),
        SampleFormat::I16 => build::<i16>(device, settings, player, drain, failed),
        SampleFormat::I24 => build::<cpal::I24>(device, settings, player, drain, failed),
        SampleFormat::I32 => build::<i32>(device, settings, player, drain, failed),
        SampleFormat::F64 => build::<f64>(device, settings, player, drain, failed),
        other => {
            return Err(format!(
                "The output works with {other}, which is not supported."
            ));
        }
    };
    stream.map_err(explain)
}

/// An error in words that help.
fn explain(e: cpal::Error) -> String {
    match e.kind() {
        ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
            "The device is gone or its settings have changed. Check the cable and start again."
                .into()
        }
        ErrorKind::DeviceBusy => {
            "Another program has the device for itself. Close it, or let it share the device.".into()
        }
        ErrorKind::PermissionDenied => {
            "The system does not let programs use this input. On Windows, look for microphone access in the privacy settings."
                .into()
        }
        _ => format!("The device does not work: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks at the devices of this computer without opening any of them:
    /// `cargo test -p ampwright-app -- --ignored --nocapture`
    #[test]
    #[ignore = "depends on the computer"]
    fn devices_have_different_names() {
        let devices = System::new().devices().unwrap();
        println!("{devices:#?}");
        let mut names: Vec<_> = devices.inputs.iter().map(|i| &i.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), devices.inputs.len());
    }
}
