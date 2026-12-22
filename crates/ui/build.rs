//! Puts everything below `assets/` into the binary. An empty folder is fine.
//!
//! `AMPWRIGHT_PICTURES` names another folder to take the pictures from, to look at new ones
//! before they belong to the project.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    println!("cargo:rerun-if-changed={}", folder.display());
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../assets");
    println!("cargo:rerun-if-env-changed=AMPWRIGHT_PICTURES");
    let pictures = env::var("AMPWRIGHT_PICTURES").map_or(root.join("ui"), PathBuf::from);
    let mut files = Vec::new();
    for (folder, name) in [(root.join("fonts"), "fonts"), (pictures, "ui")] {
        let mut found = Vec::new();
        collect(&folder, &mut found);
        for file in found {
            let inside = file.strip_prefix(&folder).unwrap().to_str().unwrap();
            files.push((format!("{name}/{}", inside.replace('\\', "/")), file));
        }
    }
    // They are looked up by name.
    files.sort();
    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for (name, file) in files {
        println!("cargo:rerun-if-changed={}", file.display());
        writeln!(
            code,
            "    ({name:?}, include_bytes!({:?})),",
            file.display().to_string()
        )
        .unwrap();
    }
    code.push_str("];\n");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("files.rs");
    fs::write(out, code).unwrap();
}
