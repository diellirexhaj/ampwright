//! Builds everything for a release and puts it into `target/bundled`.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const NAME: &str = "Ampwright";

/// Returns the folder with the results.
pub fn bundle(root: &Path) -> Result<PathBuf> {
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let status = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
        .args(["build", "--release", "--locked", "-p", "ampwright-plugin"])
        .current_dir(root)
        .status()?;
    if !status.success() {
        return Err("the build failed".into());
    }
    let release = target.join("release");
    let out = target.join("bundled");
    fs::create_dir_all(&out)?;

    let library = release.join(format!(
        "{}ampwright_plugin{}",
        env::consts::DLL_PREFIX,
        env::consts::DLL_SUFFIX
    ));
    let vst3 = vst3_file(&out);
    fs::create_dir_all(vst3.parent().ok_or("no folder")?)?;
    fs::copy(&library, &vst3)?;
    println!("{}", vst3.display());
    if !cfg!(target_os = "macos") {
        let clap = out.join(format!("{NAME}.clap"));
        fs::copy(&library, &clap)?;
        println!("{}", clap.display());
    }
    Ok(out)
}

/// Where the plugin itself lies inside the `.vst3` folder.
pub fn vst3_file(out: &Path) -> PathBuf {
    let contents = out.join(format!("{NAME}.vst3")).join("Contents");
    let arch = env::consts::ARCH;
    match env::consts::OS {
        "windows" => contents
            .join(format!("{}-win", arch.replace("aarch64", "arm64")))
            .join(format!("{NAME}.vst3")),
        "macos" => contents.join("MacOS").join(NAME),
        _ => contents
            .join(format!("{arch}-linux"))
            .join(format!("{NAME}.so")),
    }
}
