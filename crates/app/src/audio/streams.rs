//! Plays through the sound system of macOS or Linux, which calls the program separately for the
//! input and for the output.

use super::bridge::{Drain, Feed, Wires, bridge};
use super::devices::{Chosen, explain, is_wireless, summary};
use super::{Failed, Opened, Player};
use ampwright_session::AudioPrefs;
use ampwright_ui::Hint;
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{
    BufferSize, Device, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream,
    StreamConfig, StreamInstant, SupportedBufferSize, SupportedStreamConfig,
};
use std::time::Duration;

/// Time that a device gets to answer.
const PATIENCE: Option<Duration> = Some(Duration::from_secs(5));
/// Samples per step when the player has not chosen. Where that is too few, the sound breaks off
/// at first and the next start asks for more.
const FEW: u32 = if cfg!(target_os = "macos") { 64 } else { 128 };

pub(super) fn open(
    wish: &AudioPrefs,
    chosen: &Chosen,
    make: &mut dyn FnMut(f64) -> Player,
    failed: Failed,
) -> Result<Opened, String> {
    let first = open_with(
        wish.buffer.or(Some(FEW)),
        wish,
        chosen,
        make,
        failed.clone(),
    );
    if first.is_err() && wish.buffer.is_none() {
        // Some systems accept only their own size.
        return open_with(None, wish, chosen, make, failed);
    }
    first
}

fn open_with(
    buffer: Option<u32>,
    wish: &AudioPrefs,
    chosen: &Chosen,
    make: &mut dyn FnMut(f64) -> Player,
    failed: Failed,
) -> Result<Opened, String> {
    let (input, output) = (&chosen.input.1, &chosen.output.1);
    let from = input.default_input_config().map_err(explain)?;
    let to = output_config(output, &from)?;
    let (from_rate, to_rate) = (from.sample_rate() as f64, to.sample_rate() as f64);
    let channels = from.channels().max(1);
    let same = matches!((input.id(), output.id()), (Ok(a), Ok(b)) if a == b);
    let (feed, drain, report) = bridge(Wires {
        channels: channels as usize,
        channel: wish.channel as usize,
        from: from_rate,
        to: to_rate,
        one_clock: same,
    });
    let player = make(to_rate);
    let amp_ms = player.latency() as f64 / to_rate * 1000.0;

    let in_stream = open_input(input, &from, buffer, feed, failed.clone())?;
    let out_stream = open_output(output, &to, buffer, player, drain, failed)?;
    out_stream.play().map_err(explain)?;
    in_stream.play().map_err(explain)?;

    let step = out_stream.buffer_size().ok().or(buffer).unwrap_or(FEW);
    let step_ms = step as f64 / to_rate * 1000.0;
    Ok(Opened {
        _streams: Box::new((in_stream, out_stream)),
        report,
        amp_ms: amp_ms as f32,
        step,
        hint: if is_wireless(output) {
            Some(Hint::Wireless)
        } else if wish.buffer.is_some_and(|b| b > FEW) {
            Some(Hint::Buffer)
        } else {
            None
        },
        tick: None,
        summary: summary(
            wish.channel.min(channels - 1),
            chosen,
            (from_rate, to_rate),
            step_ms,
        ),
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

/// Both streams use one clock of the system.
fn seconds(time: StreamInstant) -> f64 {
    time.as_nanos() as f64 * 1e-9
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
        let callback = move |data: &[T], info: &cpal::InputCallbackInfo| {
            let time = info.timestamp();
            let (recorded, now) = (seconds(time.capture), seconds(time.callback));
            feed.push(data, recorded, now, f32::from_sample);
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
        let callback = move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
            let plays = seconds(info.timestamp().playback);
            player.fill(&mut drain, data, channels, plays, T::from_sample);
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
