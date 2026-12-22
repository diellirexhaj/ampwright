//! Ampwright as a program of its own.

// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Only the tests need some, to watch the memory allocator.
#![cfg_attr(not(test), forbid(unsafe_code))]

#[cfg(test)]
mod allocations;
mod audio;
mod desk;
mod icon;

use ampwright_session::{Paths, Session};
use ampwright_ui::STAGE;
use audio::{Backend, Simulated, System};
use eframe::egui::{Vec2, ViewportBuilder};
use std::process::ExitCode;

const HELP: &str = "\
Ampwright, a guitar amp with a tone for every guitar part of a song

ampwright [--simulate]

  --simulate   play a synthetic guitar into an interface that does not exist.
               No sound device is opened and nothing can be heard.
  --version    print the version
  --help       print this text

Your files are in the folder that the settings show. AMPWRIGHT_HOME names another one.";

/// Smallest useful window, as a share of the full size.
const SMALLEST: f32 = 0.6;

fn main() -> ExitCode {
    let mut backend: Box<dyn Backend> = Box::new(System::new());
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--simulate" => backend = Box::new(Simulated),
            "--version" => {
                println!("ampwright {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("ampwright does not know {other:?}.\n\n{HELP}");
                return ExitCode::from(2);
            }
        }
    }

    let session = Session::new(Paths::standard());
    let scale = session.read(|s| s.prefs.scale).clamp(SMALLEST, 2.0);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Ampwright")
            .with_app_id("io.github.diellirexhaj.ampwright")
            .with_icon(icon::icon())
            .with_inner_size(STAGE * scale)
            .with_min_inner_size(STAGE * SMALLEST),
        centered: true,
        ..Default::default()
    };
    let ran = eframe::run_native(
        "Ampwright",
        options,
        Box::new(|cc| Ok(Box::new(desk::App::new(&cc.egui_ctx, session, backend)))),
    );
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("The window could not be opened: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Size of the window in the points of egui, which change with its zoom.
fn window_size(scale: f32, zoom: f32) -> Vec2 {
    STAGE * scale / zoom
}
