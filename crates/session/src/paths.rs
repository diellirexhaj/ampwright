//! Where the player's files live.

use std::env;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Paths {
    root: Option<PathBuf>,
}

impl Paths {
    /// The usual place for application data. `AMPWRIGHT_HOME` overrides it, for a portable
    /// installation or a test.
    pub fn standard() -> Self {
        let var = |name| {
            env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let root = var("AMPWRIGHT_HOME").or_else(|| {
            if cfg!(windows) {
                var("APPDATA").map(|p| p.join("Ampwright"))
            } else if cfg!(target_os = "macos") {
                var("HOME").map(|p| p.join("Library/Application Support/Ampwright"))
            } else {
                var("XDG_CONFIG_HOME")
                    .or_else(|| var("HOME").map(|p| p.join(".config")))
                    .map(|p| p.join("ampwright"))
            }
        });
        Self { root }
    }

    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self {
            root: Some(root.into()),
        }
    }

    /// Keeps everything in memory only.
    pub fn none() -> Self {
        Self { root: None }
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    fn below(&self, name: &str) -> Option<PathBuf> {
        self.root.as_ref().map(|r| r.join(name))
    }

    pub fn prefs(&self) -> Option<PathBuf> {
        self.below("settings.toml")
    }

    pub fn interfaces(&self) -> Option<PathBuf> {
        self.below("interfaces.toml")
    }

    pub fn songs(&self) -> Option<PathBuf> {
        self.below("songs.toml")
    }

    pub fn guitars(&self) -> Option<PathBuf> {
        self.below("guitars")
    }

    /// The player's own tones.
    pub fn tones(&self) -> Option<PathBuf> {
        self.below("tones")
    }

    /// The player's own impulse responses.
    pub fn irs(&self) -> Option<PathBuf> {
        self.below("irs")
    }
}
