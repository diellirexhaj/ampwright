//! The functions that the page calls. A stage is made once and handed back with every call.

use crate::stage::Stage;
use crate::strings::{Pluck, level_of};
use ampwright_engine::synth::Phrase;

#[unsafe(no_mangle)]
pub extern "C" fn boot(rate: f32) -> *mut Stage {
    let rate = if rate.is_finite() {
        rate.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    };
    Box::into_raw(Box::new(Stage::new(rate as f64)))
}

#[unsafe(no_mangle)]
pub extern "C" fn settings(stage: &mut Stage) -> *mut f32 {
    stage.shared.settings.as_mut_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn input(stage: &mut Stage) -> *mut f32 {
    stage.shared.input.as_mut_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn left(stage: &mut Stage) -> *const f32 {
    stage.shared.left.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn right(stage: &mut Stage) -> *const f32 {
    stage.shared.right.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn view(stage: &mut Stage) -> *const f32 {
    stage.shared.view.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn meters(stage: &mut Stage) -> *const f32 {
    stage.shared.meters.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn apply(stage: &mut Stage, gain: f32) {
    stage.apply(gain as f64);
}

/// `speed` goes from 0 to 1, `place` from the bridge (0) to the nut (1). Frets below 0 stand for a
/// string that is tuned lower.
#[unsafe(no_mangle)]
pub extern "C" fn pluck(
    stage: &mut Stage,
    string: u32,
    place: f32,
    speed: f32,
    fret: f32,
    palm: u32,
) {
    stage.pluck(
        string as usize,
        Pluck {
            place: place as f64,
            level: level_of(speed as f64),
            fret: fret.clamp(-12.0, 24.0) as f64,
            palm_mute: palm != 0,
            ..Pluck::default()
        },
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn stop(stage: &mut Stage, string: u32) {
    stage.strings.stop(string as usize);
}

/// 0 is broken chords, 1 a riff, 2 a melody.
#[unsafe(no_mangle)]
pub extern "C" fn play(stage: &mut Stage, phrase: u32, lowest: f32) {
    let phrase = match phrase {
        0 => Phrase::Arpeggio,
        1 => Phrase::Riff,
        _ => Phrase::Lead,
    };
    stage.play(phrase, lowest as f64);
}

#[unsafe(no_mangle)]
pub extern "C" fn halt(stage: &mut Stage) {
    stage.halt();
}

#[unsafe(no_mangle)]
pub extern "C" fn guitar(stage: &mut Stage, on: u32) {
    stage.set_guitar(on != 0);
}

#[unsafe(no_mangle)]
pub extern "C" fn trim(stage: &mut Stage, volts: f32) {
    stage.set_trim(volts);
}

#[unsafe(no_mangle)]
pub extern "C" fn render(stage: &mut Stage, samples: u32) {
    stage.render(samples as usize);
}

#[unsafe(no_mangle)]
pub extern "C" fn look(stage: &mut Stage) {
    stage.look();
}
