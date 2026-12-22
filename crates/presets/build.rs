//! Collects the preset files of the repository into one generated list for `include_str!`.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    println!("cargo:rerun-if-changed={}", folder.display());
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|e| e == "toml") {
            println!("cargo:rerun-if-changed={}", path.display());
            files.push(path);
        }
    }
}

fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("set by cargo"))
        .join("../../presets")
        .canonicalize()
        .expect("the presets folder is part of the repository");
    let mut code = String::from("pub static FILES: &[(&str, &str)] = &[\n");
    for library in ["songs", "styles", "community"] {
        let mut files = Vec::new();
        collect(&root.join(library), &mut files);
        files.sort();
        for file in files {
            let relative = file.strip_prefix(&root).expect("found below root");
            let key = relative
                .with_extension("")
                .to_string_lossy()
                .replace('\\', "/");
            let path = file.to_string_lossy();
            let _ = writeln!(code, "    ({key:?}, include_str!({path:?})),");
        }
    }
    code.push_str("];\n");
    let levels = root.join("levels.toml");
    println!("cargo:rerun-if-changed={}", levels.display());
    if levels.exists() {
        let path = levels.to_string_lossy();
        let _ = writeln!(code, "pub static LEVELS: &str = include_str!({path:?});");
    } else {
        code.push_str("pub static LEVELS: &str = \"\";\n");
    }
    let out = Path::new(&env::var("OUT_DIR").expect("set by cargo")).join("embedded.rs");
    fs::write(out, code).expect("the build folder is writable");
}
