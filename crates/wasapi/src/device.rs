//! Finds the devices and agrees with them on a format and a step.

use crate::Fault;
use crate::format::{ALONE, Kind, describe, kind_of};
use windows::Win32::Foundation::{CloseHandle, HANDLE, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcessId};
use windows::core::{HSTRING, Interface};

/// Hundred nanoseconds, the unit of WASAPI.
const TICKS: f64 = 1e7;
/// Room in the buffer of an output that is taken alone. How much of it is used is another matter.
const ROOM_STEPS: i64 = 16;

/// Which devices, and how.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    /// Endpoint identifiers of the system. Without one for the output, its default is taken.
    pub input: String,
    pub output: Option<String>,
    /// Channel of the input, counted from 0.
    pub channel: usize,
    /// Wanted frames per step. `None` is as few as the device offers.
    pub step: Option<u32>,
    /// Take the device for this program alone.
    pub input_alone: bool,
    pub output_alone: bool,
}

/// How one device works.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub rate: u32,
    pub channels: u16,
    /// Frames that it delivers or takes at once.
    pub step: u32,
    pub alone: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub input: Side,
    pub output: Side,
}

/// An auto-reset event.
pub(crate) struct Event(pub HANDLE);

impl Event {
    pub fn new() -> Result<Self, Fault> {
        // SAFETY: no pointers are passed.
        Ok(Self(unsafe { CreateEventW(None, false, false, None) }?))
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub(crate) struct Capture {
    pub client: IAudioClient,
    pub service: IAudioCaptureClient,
    pub event: Event,
    pub kind: Kind,
    pub side: Side,
    /// Frames of the buffer.
    pub room: u32,
}

pub(crate) struct Render {
    pub client: IAudioClient,
    pub service: IAudioRenderClient,
    pub clock: IAudioClock,
    /// Ticks per second of the clock.
    pub frequency: f64,
    /// Fires when the system has taken a step. Only a shared device has it.
    pub event: Option<Event>,
    pub kind: Kind,
    pub side: Side,
    pub room: u32,
}

/// Any thread that uses COM has to say so.
pub(crate) fn start_com() {
    // SAFETY: may be called any number of times. An error means that the thread has chosen
    // another model before, which works as well.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn enumerator() -> Result<IMMDeviceEnumerator, Fault> {
    start_com();
    // SAFETY: a plain request for a system class.
    Ok(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?)
}

fn find(id: Option<&str>) -> Result<IMMDevice, Fault> {
    let all = enumerator()?;
    // SAFETY: the string lives longer than the call.
    Ok(unsafe {
        match id {
            Some(id) => all.GetDevice(&HSTRING::from(id)),
            None => all.GetDefaultAudioEndpoint(eRender, eConsole),
        }
    }?)
}

/// Identifier of the output that the system uses when nobody chooses.
pub fn default_output() -> Result<String, Fault> {
    let device = find(None)?;
    // SAFETY: the string is read once and then freed as the documentation asks for.
    unsafe {
        let id = device.GetId()?;
        let text = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as *const _));
        Ok(text)
    }
}

/// True when another program is using this device right now, so that taking it would hurt.
pub fn is_used_by_others(id: Option<&str>) -> bool {
    let look = || -> Result<bool, Fault> {
        let device = find(id)?;
        // SAFETY: only COM calls on objects that live in this scope.
        unsafe {
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            let own = GetCurrentProcessId();
            for i in 0..sessions.GetCount()? {
                let session = sessions.GetSession(i)?;
                let who = session.cast::<IAudioSessionControl2>()?.GetProcessId();
                if session.GetState()? == AudioSessionStateActive && who.ok() != Some(own) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    };
    look().unwrap_or(false)
}

/// The volume that is set in the system, if the device cannot turn itself down. A program that
/// has such a device for itself goes past the system and would play at full level.
pub fn software_volume(id: Option<&str>) -> Option<f32> {
    /// `ENDPOINT_HARDWARE_SUPPORT_VOLUME`
    const HARDWARE: u32 = 1;
    let device = find(id).ok()?;
    // SAFETY: only COM calls on objects that live in this scope.
    unsafe {
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        if volume.QueryHardwareSupport().ok()? & HARDWARE != 0 {
            return None;
        }
        if volume.GetMute().is_ok_and(|m| m.as_bool()) {
            return Some(0.0);
        }
        Some(10f32.powf(volume.GetMasterVolumeLevel().ok()?.min(0.0) / 20.0))
    }
}

/// The format in which the system mixes the sound of all programs.
struct Mix {
    format: *mut WAVEFORMATEX,
    kind: Kind,
    rate: u32,
    channels: u16,
}

impl Mix {
    fn of(client: &IAudioClient) -> Result<Self, Fault> {
        // SAFETY: the system returns a valid format, which is freed when this value is dropped.
        // The extension is only read when the tag says that it is there.
        unsafe {
            let format = client.GetMixFormat()?;
            let plain = format.read_unaligned();
            let extension = (plain.wFormatTag as u32 == WAVE_FORMAT_EXTENSIBLE)
                .then(|| format.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned());
            let kind = kind_of(&plain, extension.as_ref());
            let mix = Self {
                format,
                kind: kind.unwrap_or(Kind::F32),
                rate: plain.nSamplesPerSec,
                channels: plain.nChannels,
            };
            kind.map(|_| mix).ok_or(Fault::Unsupported)
        }
    }
}

impl Drop for Mix {
    fn drop(&mut self) {
        // SAFETY: the memory comes from `GetMixFormat` and is freed once.
        unsafe { CoTaskMemFree(Some(self.format as *const _)) };
    }
}

fn activate(device: &IMMDevice, input: bool) -> Result<IAudioClient, Fault> {
    // SAFETY: only COM calls; the structure lives longer than the call that reads it.
    unsafe {
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        if input && let Ok(client) = client.cast::<IAudioClient2>() {
            // Noise suppression and automatic levels are made for speech and ruin a guitar.
            // Not every device can switch them off.
            let _ = client.SetClientProperties(&AudioClientProperties {
                cbSize: size_of::<AudioClientProperties>() as u32,
                bIsOffload: false.into(),
                eCategory: AudioCategory_Other,
                Options: AUDCLNT_STREAMOPTIONS_RAW,
            });
        }
        Ok(client)
    }
}

/// Opens a device next to other programs. Returns the frames per step.
fn open_shared(client: &IAudioClient, mix: &Mix, step: Option<u32>) -> Result<u32, Fault> {
    let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
    // SAFETY: the format lives as long as `mix`.
    unsafe {
        if let Ok(new) = client.cast::<IAudioClient3>() {
            let (mut usual, mut unit, mut least, mut most) = (0, 0, 0, 0);
            let known = new.GetSharedModeEnginePeriod(
                mix.format, &mut usual, &mut unit, &mut least, &mut most,
            );
            if known.is_ok() && unit > 0 && least < usual {
                let step = step.map_or(least, |s| s.next_multiple_of(unit).clamp(least, usual));
                if new
                    .InitializeSharedAudioStream(flags, step, mix.format, None)
                    .is_ok()
                {
                    return Ok(step);
                }
            }
        }
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, mix.format, None)?;
        let mut period = 0;
        client.GetDevicePeriod(Some(&mut period), None)?;
        Ok((period as f64 / TICKS * mix.rate as f64).round() as u32)
    }
}

/// Opens a device for this program alone, with the first of the rates that it can do.
fn open_alone(
    device: &IMMDevice,
    mix: &Mix,
    rates: &[u32],
    step: Option<u32>,
    input: bool,
) -> Result<(IAudioClient, Kind, Side), Fault> {
    let mut why = Fault::Unsupported;
    // SAFETY: formats are plain values that live longer than the calls.
    unsafe {
        let asked = activate(device, input)?;
        let mut least = 0;
        asked.GetDevicePeriod(None, Some(&mut least))?;
        for rate in rates {
            for channels in [mix.channels, 2] {
                for (kind, bits) in ALONE {
                    let format = describe(kind, bits, channels, *rate);
                    let plain: *const WAVEFORMATEX = (&raw const format).cast();
                    if asked.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, plain, None) != S_OK {
                        continue;
                    }
                    let wanted = step.map_or(0, |s| (s as f64 / *rate as f64 * TICKS) as i64);
                    let period = wanted.max(least);
                    match start_alone(device, plain, *rate, period, input) {
                        Ok((client, step)) => {
                            let side = Side {
                                rate: *rate,
                                channels,
                                step,
                                alone: true,
                            };
                            return Ok((client, kind, side));
                        }
                        Err(e) => why = e,
                    }
                }
            }
        }
    }
    Err(why)
}

/// # Safety
/// `format` must point to a complete format.
unsafe fn start_alone(
    device: &IMMDevice,
    format: *const WAVEFORMATEX,
    rate: u32,
    mut period: i64,
    input: bool,
) -> Result<(IAudioClient, u32), Fault> {
    // The input tells when a step is there. The output is asked how much it still has, which
    // allows to stay closer to the edge than its own two buffers would.
    let flags = if input {
        AUDCLNT_STREAMFLAGS_EVENTCALLBACK
    } else {
        0
    };
    let steps = if input { 1 } else { ROOM_STEPS };
    for _ in 0..2 {
        let client = activate(device, input)?;
        // SAFETY: the caller vouches for the format.
        let done = unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_EXCLUSIVE,
                flags,
                period * steps,
                period,
                format,
                None,
            )
        };
        match done {
            Ok(()) => {
                let step = (period as f64 / TICKS * rate as f64).round() as u32;
                // SAFETY: plain question to an initialised client.
                let step = if input {
                    unsafe { client.GetBufferSize() }?
                } else {
                    step
                };
                return Ok((client, step));
            }
            Err(e) if e.code() == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED => {
                // The driver wants whole pages. It says how many frames that would be.
                // SAFETY: this question is allowed after exactly this error.
                let frames = unsafe { client.GetBufferSize() }?;
                period = (TICKS * (frames as i64 / steps) as f64 / rate as f64 + 0.5) as i64;
            }
            Err(e) => return Err(e.into()),
        }
    }
    Err(Fault::Unsupported)
}

/// Opens both devices, ready to start.
pub(crate) fn open_both(wish: &Wish) -> Result<(Capture, Render, Shape), Fault> {
    let input = find(Some(&wish.input))?;
    let output = find(wish.output.as_deref())?;
    let shared = activate(&output, false)?;
    let out_mix = Mix::of(&shared)?;
    let in_mix = Mix::of(&activate(&input, true)?)?;

    // The amp costs least at 44.1 and 48 kHz and sounds the same at any rate.
    let common = [48_000, 44_100];
    let render = if wish.output_alone {
        let mut rates = common.to_vec();
        if !wish.input_alone && in_mix.rate <= 96_000 {
            rates.insert(0, in_mix.rate);
        }
        rates.push(out_mix.rate);
        open_alone(&output, &out_mix, &rates, wish.step, false)?
    } else {
        let step = open_shared(&shared, &out_mix, wish.step)?;
        let side = Side {
            rate: out_mix.rate,
            channels: out_mix.channels,
            step,
            alone: false,
        };
        (shared, out_mix.kind, side)
    };
    let render = finish_render(render)?;

    let capture = if wish.input_alone {
        let rates = [render.side.rate, common[0], common[1], in_mix.rate];
        open_alone(&input, &in_mix, &rates, wish.step, true)?
    } else {
        let client = activate(&input, true)?;
        let mix = Mix::of(&client)?;
        // The step is meant in time, and the rates may differ.
        let scale = mix.rate as f64 / render.side.rate as f64;
        let step = wish.step.map(|s| (s as f64 * scale) as u32);
        let step = open_shared(&client, &mix, step)?;
        let side = Side {
            rate: mix.rate,
            channels: mix.channels,
            step,
            alone: false,
        };
        (client, mix.kind, side)
    };
    let capture = finish_capture(capture)?;
    let shape = Shape {
        input: capture.side,
        output: render.side,
    };
    Ok((capture, render, shape))
}

fn finish_capture((client, kind, side): (IAudioClient, Kind, Side)) -> Result<Capture, Fault> {
    let event = Event::new()?;
    // SAFETY: the event is kept as long as the client.
    unsafe {
        client.SetEventHandle(event.0)?;
        Ok(Capture {
            service: client.GetService()?,
            room: client.GetBufferSize()?,
            client,
            event,
            kind,
            side,
        })
    }
}

fn finish_render((client, kind, side): (IAudioClient, Kind, Side)) -> Result<Render, Fault> {
    let event = if side.alone {
        None
    } else {
        Some(Event::new()?)
    };
    // SAFETY: the event is kept as long as the client.
    unsafe {
        if let Some(event) = &event {
            client.SetEventHandle(event.0)?;
        }
        let clock: IAudioClock = client.GetService()?;
        Ok(Render {
            service: client.GetService()?,
            room: client.GetBufferSize()?,
            frequency: clock.GetFrequency()?.max(1) as f64,
            clock,
            client,
            event,
            kind,
            side,
        })
    }
}
