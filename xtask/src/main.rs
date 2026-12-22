//! Chores of the repository. Run with `cargo xtask <command>`.

mod bundle;
mod compare;
mod demo;
mod host;
mod presets;
mod site;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const HELP: &str = "\
Usage: cargo xtask <command>

  check-presets [folder]   check every preset below presets/ (or below a folder)
  levels                   measure the loudness of all built-in presets again
  compare [start]          measure the general tones, or all whose key starts like this, and
                           name the most similar other one
  bundle                   build the plugin and the app into target/bundled
  check-vst3               load the bundled plugin in a small test host
  check-window [folder]    open its window there, click, resize, and take pictures
                           (Windows; into target/window)
  demo <song> [folder]     play short phrases through every part of a song, as WAV files
                           (into target/demo)
  site-data               write the tones for the website (into site/public/data)
";

/// The folder of the workspace, wherever the command is started.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lies in the workspace")
        .to_owned()
}

fn window(folder: &Path) -> Result<bool> {
    host::check_window(&bundle::vst3_file(&root().join("target/bundled")), folder)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["check-presets"] => presets::check(&root().join("presets")),
        ["check-presets", folder] => presets::check(Path::new(folder)),
        ["levels"] => presets::levels(&root().join("presets")),
        ["compare"] => compare::compare(&root().join("presets"), ""),
        ["compare", start] => compare::compare(&root().join("presets"), start),
        ["bundle"] => bundle::bundle(&root()).map(|_| true),
        ["check-vst3"] => host::check(&bundle::vst3_file(&root().join("target/bundled"))),
        ["check-window"] => window(&root().join("target/window")),
        ["check-window", folder] => window(Path::new(folder)),
        ["demo", song] => demo::demo(song, &root().join("target/demo")),
        ["demo", song, folder] => demo::demo(song, Path::new(folder)),
        ["site-data"] => site::write(&root().join("site/public/data")),
        _ => {
            eprint!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
