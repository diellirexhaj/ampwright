//! Packs: several tones in one zip file. A pack may come from a stranger, so nothing in it
//! decides where anything is written: file names are made from the tone's title, and every
//! entry has to pass the same strict reader as a single file.

use crate::format::{Origin, Preset, limits};
use crate::library::{LoadProblem, save, slug};
use crate::read::read;
use crate::write::write;
use std::collections::HashSet;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const MAX_ENTRIES: usize = 2000;
/// All files of a pack together, unpacked.
const MAX_TOTAL_BYTES: usize = 32 * 1024 * 1024;

/// Writes tones into one zip file.
pub fn export_pack<'a>(
    presets: impl IntoIterator<Item = &'a Preset>,
    out: impl Write + Seek,
) -> io::Result<()> {
    let mut zip = ZipWriter::new(out);
    let mut used = HashSet::new();
    for preset in presets {
        let base = slug(&preset.title);
        let mut name = base.clone();
        let mut number = 2;
        while !used.insert(name.clone()) {
            name = format!("{base}-{number}");
            number += 1;
        }
        zip.start_file(format!("{name}.toml"), SimpleFileOptions::default())?;
        zip.write_all(write(preset).as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

/// What an import did.
#[derive(Clone, Debug, Default)]
pub struct Import {
    pub added: Vec<PathBuf>,
    pub problems: Vec<LoadProblem>,
}

/// Unpacks a pack into the player's folder. Good entries are kept even when others are not.
pub fn import_pack(pack: impl Read + Seek, folder: &Path) -> io::Result<Import> {
    let mut zip = ZipArchive::new(pack)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("not a zip file: {e}")))?;
    if zip.len() > MAX_ENTRIES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the pack has more than {MAX_ENTRIES} files"),
        ));
    }
    let mut result = Import::default();
    let mut total = 0;
    for index in 0..zip.len() {
        let entry = match zip.by_index(index) {
            Ok(entry) => entry,
            Err(e) => {
                result.problems.push(LoadProblem {
                    file: format!("entry {}", index + 1).into(),
                    message: e.to_string(),
                });
                continue;
            }
        };
        let name = String::from_utf8_lossy(entry.name_raw()).into_owned();
        let mut refuse = |message: &str| {
            result.problems.push(LoadProblem {
                file: name
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(200)
                    .collect::<String>()
                    .into(),
                message: message.to_owned(),
            });
        };
        if entry.is_symlink() {
            refuse("links are not allowed in a pack");
            continue;
        }
        // Harmless here, because the name is not used for writing, but nobody makes such a
        // name by accident.
        if entry.enclosed_name().is_none()
            || name.contains("..")
            || name.contains(':')
            || name.starts_with(['/', '\\'])
        {
            refuse("the name points outside the pack");
            continue;
        }
        if entry.is_dir() || !name.to_ascii_lowercase().ends_with(".toml") {
            // A readme or licence next to the tones is fine and simply not taken over.
            continue;
        }
        // The size in the header can be a lie; what counts is what comes out.
        let mut bytes = Vec::new();
        if let Err(e) = entry
            .take(limits::FILE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
        {
            refuse(&format!("cannot be unpacked: {e}"));
            continue;
        }
        total += bytes.len();
        if total > MAX_TOTAL_BYTES {
            refuse("the pack is too large; the rest was left out");
            break;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            refuse("is not a UTF-8 text file");
            continue;
        };
        match read(&text, "user/import", Origin::User) {
            Ok(preset) => result.added.push(save(folder, &preset)?),
            Err(e) => refuse(&e.to_string()),
        }
    }
    Ok(result)
}
