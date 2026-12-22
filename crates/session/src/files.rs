//! Small settings files. Everything is readable TOML that can also be edited by hand; a file
//! that cannot be read is reported and never overwritten without a copy.

use crate::midi::Binding;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;
use std::{fs, process};

/// Nominal "maximum input level" when nothing is known about the interface. Instrument inputs
/// of common interfaces lie around this figure at minimum gain.
pub const DEFAULT_INPUT_DBU: f64 = 12.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Size of the window contents, 1.0 to 2.0.
    pub scale: f32,
    pub first_run_done: bool,
    /// Preset that was open last.
    pub last: Option<String>,
    /// File name of the active guitar.
    pub guitar: Option<String>,
    /// Interface profile that the plugin uses; the app goes by the device name.
    pub plugin_interface: Option<String>,
    /// Name that is suggested when a tone is saved.
    pub author: Option<String>,
    /// Pitch of A4 for the tuner.
    pub a4_hz: f64,
    pub tuner_mutes: bool,
    /// A fuzz cleans up when the volume knob on the guitar is turned down. Works once the
    /// interface has been measured.
    pub fuzz_follows_guitar: bool,
    pub sound_as: SoundAs,
    /// How loud the player listens, from 0, very quiet, to 10, as loud as a rehearsal. Below 10
    /// the output gets the bass and treble that the ear misses at that level.
    pub listening_level: f32,
    /// Switches the above off without losing the value, for recording.
    pub listening_on: bool,
    pub audio: AudioPrefs,
    pub bindings: Vec<Binding>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            scale: 1.0,
            first_run_done: false,
            last: None,
            guitar: None,
            plugin_interface: None,
            author: None,
            a4_hz: 440.0,
            tuner_mutes: true,
            fuzz_follows_guitar: true,
            sound_as: SoundAs::Guitar,
            listening_level: 10.0,
            listening_on: true,
            audio: AudioPrefs::default(),
            bindings: Vec::new(),
        }
    }
}

/// The tuning that comes out of the amp, whatever the guitar is tuned to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SoundAs {
    /// As the strings are.
    #[default]
    Guitar,
    /// As in the song, part by part.
    Song,
    /// Always like this, in any form that [`Tuning::parse`] understands.
    Tuning(String),
}

/// Devices of the app.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioPrefs {
    pub input: Option<String>,
    /// Input channel, counted from 0.
    pub channel: u16,
    pub output: Option<String>,
    pub buffer: Option<u32>,
    /// Let other programs use the devices at the same time. The delay is longer then.
    pub share: bool,
    pub midi: Option<String>,
}

/// What calibration found out about one interface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    /// Peak volts at the guitar jack that make a full-scale sample.
    pub volts_at_full_scale: f64,
    /// The maker's "maximum input level", if the player typed it in.
    pub figure_dbu: Option<f64>,
    /// Peak of the noise with the strings muted, in dBFS.
    pub noise_dbfs: Option<f64>,
    /// Suggested gate threshold, 0 dB = 1 V.
    pub gate_db: Option<f64>,
    /// False while the default is in use.
    pub measured: bool,
    /// What the player adds to the level by hand, see [`crate::Control::InputLevel`]. Only the
    /// app uses it; a plugin keeps this in its project.
    pub level_db: f32,
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            volts_at_full_scale: ampwright_engine::calibration::volts_from_dbu(DEFAULT_INPUT_DBU),
            figure_dbu: None,
            noise_dbfs: None,
            gate_db: None,
            measured: false,
            level_db: 0.0,
        }
    }
}

/// The player's own choices for one song.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SongPrefs {
    /// Part ids in playing order; parts may repeat or be left out. Empty: file order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sequence: Vec<String>,
    /// Pickup setting of the player's guitar for a part, where it differs from the suggestion.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub voices: BTreeMap<String, String>,
}

pub(crate) type Interfaces = BTreeMap<String, Interface>;
pub(crate) type Songs = BTreeMap<String, SongPrefs>;

/// Reads a file; a missing one gives the default. The message of a broken one names it.
pub(crate) fn load<T: DeserializeOwned + Default>(path: Option<&Path>) -> Result<T, String> {
    let Some(path) = path else {
        return Ok(T::default());
    };
    match fs::read_to_string(path) {
        Ok(text) => {
            toml::from_str(&text).map_err(|e| format!("{}: {}", path.display(), e.message()))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Changes a file. It is read again first, because the app and several plugins may be open
/// at the same time.
pub(crate) fn update<T: DeserializeOwned + Default + Serialize>(
    path: Option<&Path>,
    change: impl FnOnce(&mut T),
) -> io::Result<()> {
    let Some(path) = path else { return Ok(()) };
    let mut value: T = load(Some(path)).unwrap_or_else(|_| {
        // Broken, perhaps by an edit by hand: keep it for the player to look at.
        let _ = fs::rename(path, path.with_extension("toml.broken"));
        T::default()
    });
    change(&mut value);
    let text = toml::to_string_pretty(&value).map_err(io::Error::other)?;
    write_whole(path, text.as_bytes())
}

/// Writes next to the file and renames, so that a crash never leaves half a file.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temp = path.with_extension(format!("tmp{}", process::id()));
    let result = fs::File::create(&temp)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_round_trip_and_broken_ones_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep/settings.toml");
        assert_eq!(load::<Prefs>(Some(&path)).unwrap(), Prefs::default());
        update::<Prefs>(Some(&path), |p| p.scale = 1.5).unwrap();
        update::<Prefs>(Some(&path), |p| p.first_run_done = true).unwrap();
        let prefs: Prefs = load(Some(&path)).unwrap();
        assert!(prefs.first_run_done && prefs.scale == 1.5);

        fs::write(&path, "scale = \"big\"").unwrap();
        assert!(
            load::<Prefs>(Some(&path))
                .unwrap_err()
                .contains("settings.toml")
        );
        update::<Prefs>(Some(&path), |p| p.scale = 1.25).unwrap();
        assert_eq!(load::<Prefs>(Some(&path)).unwrap().scale, 1.25);
        assert!(path.with_extension("toml.broken").exists());
    }

    #[test]
    fn device_names_can_contain_anything() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("interfaces.toml");
        let name = "Line \"In\" [2].é\\ (USB)";
        update::<Interfaces>(Some(&path), |all| {
            all.insert(name.into(), Interface::default());
        })
        .unwrap();
        let all: Interfaces = load(Some(&path)).unwrap();
        assert_eq!(all[name], Interface::default());
    }
}
