//! Chores of the repository. Run with `cargo xtask <command>`.

mod presets;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Usage: cargo xtask <command>

  check-presets [folder]   check every preset below presets/ (or below a folder)
  levels                   measure the loudness of all built-in presets again
";

/// The folder of the workspace, wherever the command is started.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lies in the workspace")
        .to_owned()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["check-presets"] => presets::check(&root().join("presets")),
        ["check-presets", folder] => presets::check(Path::new(folder)),
        ["levels"] => presets::levels(&root().join("presets")),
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
