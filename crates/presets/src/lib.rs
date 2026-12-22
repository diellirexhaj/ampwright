//! Tone files: the format, strict reading and writing, the built-in library, search and
//! packs for sharing.

#![forbid(unsafe_code)]

mod builtin;
mod format;
mod genres;
mod kinds;
mod library;
mod pack;
mod read;
mod search;
mod write;

pub use builtin::{builtin, stored_makeup_db};
pub use format::{Confidence, License, Origin, Part, Preset, Role, ToneInfo, limits};
pub use genres::{Genres, read_genres};
pub use kinds::{Fit, Genre, GuitarKind, Sound};
pub use library::{Library, LoadProblem, load_file, load_folder, save, slug};
pub use pack::{Import, export_pack, import_pack};
pub use read::{PresetError, read};
pub use search::{Filter, Hit, Index, find};
pub use write::{fingerprint, write};
