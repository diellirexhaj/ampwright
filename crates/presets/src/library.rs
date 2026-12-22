//! Presets on disk: the player's own folder next to the built-in ones.

use crate::builtin::builtin;
use crate::format::{Origin, Preset, limits};
use crate::read::read;
use crate::write::write;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// More files than this in one folder are ignored, so that pointing the app at a whole disk
/// does not hang it.
const MAX_FILES: usize = 5000;
const MAX_DEPTH: usize = 4;

/// A file that could not be used, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadProblem {
    pub file: PathBuf,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct Library {
    pub presets: Vec<Arc<Preset>>,
    pub problems: Vec<LoadProblem>,
}

impl Library {
    /// The built-in presets and those in the player's folder.
    pub fn open(user_folder: Option<&Path>) -> Self {
        let mut library = Self {
            presets: builtin().to_vec(),
            problems: Vec::new(),
        };
        if let Some(folder) = user_folder {
            let own = load_folder(folder);
            library.presets.extend(own.presets);
            library.problems = own.problems;
        }
        library
    }

    pub fn get(&self, key: &str) -> Option<&Arc<Preset>> {
        self.presets.iter().find(|p| p.key == key)
    }
}

/// Reads one tone file, whatever its extension.
pub fn load_file(path: &Path, key: &str) -> Result<Preset, LoadProblem> {
    let problem = |message: String| LoadProblem {
        file: path.to_owned(),
        message,
    };
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| {
            // One byte more than allowed, to tell "too large" from "just fits".
            f.take(limits::FILE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|e| problem(e.to_string()))?;
    let text = String::from_utf8(bytes).map_err(|_| problem("is not a UTF-8 text file".into()))?;
    read(&text, key, Origin::User).map_err(|e| problem(e.to_string()))
}

/// Reads all `.toml` files below a folder. A missing folder is an empty one.
pub fn load_folder(folder: &Path) -> Library {
    let mut library = Library::default();
    let mut files = Vec::new();
    collect(folder, 0, &mut files);
    files.sort();
    for file in files {
        let relative = file.strip_prefix(folder).unwrap_or(&file);
        let key = relative
            .with_extension("")
            .to_string_lossy()
            .replace('\\', "/");
        match load_file(&file, &format!("user/{key}")) {
            Ok(preset) => library.presets.push(Arc::new(preset)),
            Err(problem) => library.problems.push(problem),
        }
    }
    library
}

fn collect(folder: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if files.len() >= MAX_FILES {
            return;
        }
        // `file_type` does not follow links, so links are left alone.
        match entry.file_type() {
            Ok(t) if t.is_dir() && depth < MAX_DEPTH => collect(&entry.path(), depth + 1, files),
            Ok(t) if t.is_file() && entry.path().extension().is_some_and(|e| e == "toml") => {
                files.push(entry.path());
            }
            _ => {}
        }
    }
}

/// A file name made of a title: lower-case ASCII letters, digits and single dashes, never
/// empty and never a name that Windows reserves for a device.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in crate::search::fold(title).chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 60 {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    let device = matches!(out.as_str(), "" | "con" | "prn" | "aux" | "nul")
        || (out.len() == 4 && (out.starts_with("com") || out.starts_with("lpt")));
    if device {
        format!("tone-{out}").trim_end_matches('-').to_owned()
    } else {
        out
    }
}

/// Writes a tone into the player's folder and returns the file. An existing file with another
/// tone is never overwritten; the new one gets a number instead.
pub fn save(folder: &Path, preset: &Preset) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let text = write(preset);
    let name = slug(&preset.title);
    for number in 1..1000 {
        let file = match number {
            1 => folder.join(format!("{name}.toml")),
            n => folder.join(format!("{name}-{n}.toml")),
        };
        // `create_new` makes the check and the creation one step.
        match fs::File::options().write(true).create_new(true).open(&file) {
            Ok(mut out) => {
                out.write_all(text.as_bytes())?;
                return Ok(file);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if fs::read_to_string(&file).is_ok_and(|old| old == text) {
                    return Ok(file);
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("too many tones with the same name"))
}
