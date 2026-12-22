//! The sound devices of the computer.

use super::{Backend, Devices, Failed, Input, Opened, Player};
use ampwright_session::AudioPrefs;
use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, DeviceType, ErrorKind, InterfaceType};

pub struct System {
    host: cpal::Host,
}

/// The devices that were chosen.
pub(super) struct Chosen {
    pub input: (String, Device),
    pub output: (String, Device),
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

    fn chosen(&self, wish: &AudioPrefs) -> Result<Chosen, String> {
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
        Ok(Chosen { input, output })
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
        let chosen = self.chosen(wish)?;
        #[cfg(windows)]
        return super::windows::open(wish, &chosen, make, failed);
        #[cfg(not(windows))]
        return super::streams::open(wish, &chosen, make, failed);
    }
}

/// Wireless sound is always late, whatever a program does.
pub(super) fn is_wireless(device: &Device) -> bool {
    device
        .description()
        .is_ok_and(|d| d.interface_type() == InterfaceType::Bluetooth)
}

/// What is running, in words.
pub(super) fn summary(
    channel: u16,
    chosen: &Chosen,
    (from, to): (f64, f64),
    step_ms: f64,
) -> String {
    let rate = if from == to {
        format!("{} kHz", from / 1000.0)
    } else {
        format!("{} to {} kHz", from / 1000.0, to / 1000.0)
    };
    format!(
        "Running at {rate} in steps of {step_ms:.1} ms, from input {} of {} to {}.",
        channel + 1,
        chosen.input.0,
        chosen.output.0
    )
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

/// An error in words that help.
pub(super) fn explain(e: cpal::Error) -> String {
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
