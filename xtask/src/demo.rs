//! Plays the parts of a song on the test guitar: short phrases that were made up for this, not
//! the song's own notes.

use crate::Result;
use ampwright_engine::chain::Chain;
use ampwright_engine::dsp::spectrum::amplitude_spectrum;
use ampwright_engine::loudness::{integrated_lufs, makeup_db};
use ampwright_engine::synth::{Note, play};
use ampwright_presets::{Part, Preset, builtin, find, slug, stored_makeup_db};
use std::fs;
use std::path::Path;

const RATE: u32 = 48_000;
/// Time for echoes and reverb to die away.
const TAIL_SECONDS: f64 = 1.2;

type Stereo = (Vec<f32>, Vec<f32>);

/// The phrase that shows a part best, and its length in seconds.
pub(crate) fn phrase_of(preset: &Preset, part: &Part) -> (Vec<Note>, f64) {
    // The low E, unless the part has a tuning of its own.
    let lowest = preset
        .sounding_tuning(part)
        .and_then(|t| t.strings.first().copied())
        .map_or(40.0, f64::from);
    part.role.phrase().notes(lowest)
}

fn render(preset: &Preset, part: &Part) -> Stereo {
    let (notes, seconds) = phrase_of(preset, part);
    let mut settings = part.chain;
    settings.pickup.source = settings.pickup.target;
    settings.makeup_db = stored_makeup_db(&preset.key, part)
        .unwrap_or_else(|| makeup_db(&part.chain, part.role.phrase()));
    let rate = RATE as f64;
    let guitar = play(&notes, settings.pickup.source, seconds + TAIL_SECONDS, rate);
    let mut chain = Chain::new(&settings, rate, None);
    let (mut left, mut right) = (vec![0.0; guitar.len()], vec![0.0; guitar.len()]);
    chain.process(&guitar, &mut left, &mut right);
    (left, right)
}

/// Centre of gravity of the power spectrum, one number for how bright something is.
fn centre_hz(signal: &[f32]) -> f64 {
    const WINDOW: usize = 4096;
    let (mut sum, mut weighted) = (0.0, 0.0);
    for part in signal.as_chunks::<WINDOW>().0 {
        let part: Vec<f64> = part.iter().map(|x| *x as f64).collect();
        for (bin, level) in amplitude_spectrum(&part).into_iter().enumerate() {
            sum += level * level;
            weighted += level * level * bin as f64;
        }
    }
    weighted / f64::max(sum, 1e-20) * RATE as f64 / WINDOW as f64
}

/// 16-bit stereo.
fn wav((left, right): &Stereo) -> Vec<u8> {
    let data = left.len() as u32 * 4;
    let mut out = Vec::with_capacity(data as usize + 44);
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for frame in left.iter().zip(right) {
        for x in [frame.0, frame.1] {
            out.extend(((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
    }
    out
}

/// Writes one file per part, and one with all of them in a row.
pub fn demo(words: &str, folder: &Path) -> Result<bool> {
    let found = find(builtin(), words);
    let Some(preset) = found.first() else {
        println!("nothing found for \"{words}\"");
        return Ok(false);
    };
    let folder = folder.join(slug(&preset.title));
    fs::create_dir_all(&folder)?;
    println!("{}, {}", preset.title, preset.byline());
    println!(
        "{:<28} {:<9} {:>6} {:>8} {:>9}",
        "part", "phrase", "LUFS", "peak dB", "centre Hz"
    );
    let mut all: Stereo = Default::default();
    for (number, part) in (1..).zip(&preset.parts) {
        let sound = render(preset, part);
        let loudness = integrated_lufs(&sound.0, &sound.1, RATE as f64).unwrap_or(f64::NAN);
        let peak = sound
            .0
            .iter()
            .chain(&sound.1)
            .fold(1e-6f32, |p, x| p.max(x.abs()));
        println!(
            "{:<28} {:<9} {loudness:>6.1} {:>8.1} {:>9.0}",
            part.id,
            format!("{:?}", part.role.phrase()),
            20.0 * peak.log10(),
            centre_hz(&sound.0)
        );
        fs::write(
            folder.join(format!("{number:02}-{}.wav", part.id)),
            wav(&sound),
        )?;
        all.0.extend(sound.0);
        all.1.extend(sound.1);
    }
    fs::write(folder.join("all-parts.wav"), wav(&all))?;
    println!("written to {}", folder.display());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_file_has_the_right_sizes() {
        let file = wav(&(vec![0.0, 1.0, -1.0], vec![0.5, 2.0, 0.0]));
        assert_eq!(file.len(), 44 + 3 * 4);
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        assert_eq!(number(4) as usize, file.len() - 8);
        assert_eq!(number(24), RATE);
        assert_eq!(number(40), 12);
        // Too loud is held at full scale and does not wrap round.
        assert_eq!(file[50..52], 32767i16.to_le_bytes());
    }
}
