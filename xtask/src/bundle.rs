//! Builds everything for a release and puts it into `target/bundled`.

use crate::Result;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const NAME: &str = "Ampwright";

/// Where Cargo builds, which can be set from outside.
fn target(root: &Path) -> PathBuf {
    env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |dir| root.join(dir))
}

/// The folder with the results.
pub fn folder(root: &Path) -> PathBuf {
    target(root).join("bundled")
}

/// Returns the folder with the results: the plugin in two formats and the app.
pub fn bundle(root: &Path) -> Result<PathBuf> {
    let packages = ["-p", "ampwright-plugin", "-p", "ampwright-app"];
    let status = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
        .args(["build", "--release", "--locked"])
        .args(packages)
        .current_dir(root)
        .status()?;
    if !status.success() {
        return Err("the build failed".into());
    }
    let release = target(root).join("release");
    let out = folder(root);
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }

    let library = release.join(format!(
        "{}ampwright_plugin{}",
        env::consts::DLL_PREFIX,
        env::consts::DLL_SUFFIX
    ));
    let app = release.join(format!("ampwright{}", env::consts::EXE_SUFFIX));
    if cfg!(target_os = "macos") {
        for (kind, from) in [("vst3", &library), ("clap", &library), ("app", &app)] {
            mac_bundle(&out.join(format!("{NAME}.{kind}")), kind, from)?;
        }
    } else {
        put(&library, &vst3_file(&out))?;
        put(&library, &out.join(format!("{NAME}.clap")))?;
        put(&app, &out.join(app.file_name().ok_or("no name")?))?;
    }
    Ok(out)
}

fn put(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to.parent().ok_or("no folder")?)?;
    fs::copy(from, to)?;
    println!("{}", to.display());
    Ok(())
}

/// On macOS, plugins and apps are folders with a description, and have to be signed. The
/// signature is one without a name, so macOS asks before it opens a downloaded copy.
fn mac_bundle(bundle: &Path, kind: &str, from: &Path) -> Result<()> {
    put(from, &bundle.join("Contents/MacOS").join(NAME))?;
    let package = if kind == "app" { "APPL" } else { "BNDL" };
    let version = env!("CARGO_PKG_VERSION");
    fs::write(
        bundle.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>{NAME}</string>
  <key>CFBundleIdentifier</key><string>io.github.diellirexhaj.ampwright.{kind}</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>{NAME}</string>
  <key>CFBundlePackageType</key><string>{package}</string>
  <key>CFBundleSignature</key><string>????</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Ampwright plays the guitar that is connected to your audio interface.</string>
</dict>
</plist>
"#
        ),
    )?;
    fs::write(bundle.join("Contents/PkgInfo"), format!("{package}????"))?;
    let status = Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(bundle)
        .status()?;
    if !status.success() {
        return Err(format!("{} could not be signed", bundle.display()).into());
    }
    Ok(())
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
