//! Writes down roughly what a guitar plays, so that the same can be played through other amps.
//!
//! This is no transcription for people. What matters is how many notes sound together, how
//! long they ring and where they lie; a wrong octave does little harm.

use crate::measure::RATE;
use ampwright_engine::synth::{Note, midi_hz};
use realfft::RealFftPlanner;

const SIZE: usize = 8192;
const HOP: usize = 1024;
/// D2 with the lowest string tuned down a little, to the last fret of the highest one.
const LOWEST_NOTE: usize = 35;
const HIGHEST_NOTE: usize = 88;
const HARMONICS: usize = 8;
const MOST_AT_ONCE: usize = 5;
/// A note whose fundamental falls below this part when something new is picked was stopped.
const STOPPED: f32 = 0.6;

struct Listener {
    /// Amplitude of every bin in every frame.
    frames: Vec<Vec<f32>>,
}

/// The notes of a recording at 48 kHz.
pub fn listen(sound: &[f32]) -> Vec<Note> {
    let listener = Listener::new(sound);
    let starts = listener.attacks();
    let frames = listener.frames.len();
    let mut notes: Vec<(usize, usize, usize, f32)> = Vec::new();
    for (i, start) in starts.iter().enumerate() {
        let next = starts.get(i + 1).copied().unwrap_or(frames);
        // The attack itself is noise, and the window looks ahead by half its length.
        let from = (start + 3).min(frames - 1);
        let to = (from + 8).min(next.max(from + 1)).min(frames);
        for (note, strength) in listener.chord(from, to) {
            // A note that rings on from before is not picked again.
            let before = listener.strength(note, start.saturating_sub(4));
            if notes.iter().any(|n| n.0 == note && n.2 > *start) && strength < 1.4 * before {
                continue;
            }
            for n in notes.iter_mut().filter(|n| n.0 == note) {
                n.2 = n.2.min(*start);
            }
            let end = listener.end(note, from, strength);
            notes.push((note, *start, end, strength));
        }
        // A hand that picks something new mostly stops what was ringing.
        for n in notes.iter_mut().filter(|n| n.1 < *start && n.2 > *start) {
            let root = |frame: usize| {
                let frame = &listener.frames[frame.min(frames - 1)];
                Listener::peak(frame, midi_hz(n.0 as f64))
            };
            let (before, after) = (root(start.saturating_sub(4)), root(start + 5));
            if after < STOPPED * before {
                n.2 = *start;
            }
        }
    }
    let loudest = notes.iter().fold(1e-9f32, |m, n| m.max(n.3));
    let seconds = |frame: usize| (frame * HOP) as f64 / RATE;
    notes
        .into_iter()
        .map(|(note, start, end, strength)| Note {
            // Distortion flattens the differences between soft and hard notes.
            level: 1.1 * (strength / loudest).sqrt().max(0.35) as f64,
            ..Note::new(
                seconds(start) + 0.02,
                midi_hz(note as f64),
                seconds(end.saturating_sub(start)).max(0.08),
            )
        })
        .collect()
}

impl Listener {
    fn new(sound: &[f32]) -> Self {
        // Half a window of silence on both sides, so that a frame is centred on its time.
        let mut padded = vec![0.0; SIZE / 2];
        padded.extend_from_slice(sound);
        padded.resize(padded.len() + SIZE / 2, 0.0);
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(SIZE);
        let mut input = fft.make_input_vec();
        let mut output = fft.make_output_vec();
        let frames = padded
            .windows(SIZE)
            .step_by(HOP)
            .map(|piece| {
                for (i, (x, s)) in input.iter_mut().zip(piece).enumerate() {
                    let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos();
                    *x = s * w;
                }
                fft.process(&mut input, &mut output)
                    .expect("buffer sizes come from the plan");
                output.iter().map(|c| c.norm()).collect()
            })
            .collect();
        Self { frames }
    }

    /// Frames in which something is picked.
    fn attacks(&self) -> Vec<usize> {
        // Rise of the logarithm: also heard when distortion keeps the level constant.
        let top = (6000.0 * SIZE as f64 / RATE) as usize;
        let loudest = self.frames.iter().flatten().fold(1e-9f32, |m, x| m.max(*x));
        let floor = loudest * 0.001;
        let silence = vec![0.0; SIZE / 2 + 1];
        let rises: Vec<f32> = (0..self.frames.len())
            .map(|i| {
                let silence = &silence;
                let before = i.checked_sub(2).map_or(silence, |k| &self.frames[k]);
                let (a, b) = (&before[8..top], &self.frames[i][8..top]);
                let rise = a
                    .iter()
                    .zip(b)
                    .map(|(a, b)| ((b + floor) / (a + floor)).ln().max(0.0));
                rise.sum::<f32>() / (top - 8) as f32
            })
            .collect();
        let mut starts = Vec::new();
        for i in 0..rises.len() {
            let near = &rises[i.saturating_sub(3)..(i + 4).min(rises.len())];
            let wide = &rises[i.saturating_sub(20)..(i + 21).min(rises.len())];
            let usual = wide.iter().sum::<f32>() / wide.len() as f32;
            let highest = near.iter().all(|x| *x <= rises[i]);
            let last = starts.last().copied();
            if highest && rises[i] > 1.35 * usual + 0.06 && last.is_none_or(|l| i > l + 4) {
                starts.push(i);
            }
        }
        if starts.is_empty() && !self.frames.is_empty() {
            starts.push(0);
        }
        starts
    }

    /// Height of the peak at a frequency.
    fn peak(frame: &[f32], hz: f64) -> f32 {
        let at = hz * SIZE as f64 / RATE;
        let reach = (at * 0.02).max(1.0);
        let (a, b) = ((at - reach).round() as usize, (at + reach).round() as usize);
        frame
            .get(a..=b)
            .map_or(0.0, |x| x.iter().copied().fold(0.0, f32::max))
    }

    /// Strength of a note's first harmonics in one frame.
    fn strength(&self, note: usize, frame: usize) -> f32 {
        let hz = midi_hz(note as f64);
        (1..=3)
            .map(|h| Self::peak(&self.frames[frame], hz * h as f64))
            .sum()
    }

    /// The notes that sound together in these frames, strongest first.
    fn chord(&self, from: usize, to: usize) -> Vec<(usize, f32)> {
        let mut mean = vec![0.0; self.frames[from].len()];
        for frame in &self.frames[from..to] {
            for (m, x) in mean.iter_mut().zip(frame) {
                *m += x / (to - from) as f32;
            }
        }
        let mut found = Vec::new();
        let mut first = 0.0;
        while found.len() < MOST_AT_ONCE {
            let score = |note: usize| -> f32 {
                let hz = midi_hz(note as f64);
                let harmonics = (1..=HARMONICS).map(|h| {
                    // The root counts for loud and quiet harmonics alike.
                    Self::peak(&mean, hz * h as f64).sqrt() * 0.84f32.powi(h as i32 - 1)
                });
                harmonics.sum()
            };
            // A fundamental can be weak behind a cabinet, but it is there.
            let loudest = mean.iter().copied().fold(0.0, f32::max);
            let scores: Vec<(usize, f32)> = (LOWEST_NOTE..=HIGHEST_NOTE)
                .filter(|n| Self::peak(&mean, midi_hz(*n as f64)) > 0.04 * loudest)
                .map(|n| (n, score(n)))
                .collect();
            let best = scores.iter().fold(0.0, |m, s| s.1.max(m));
            if found.is_empty() {
                first = best;
            }
            if best < 0.5 * first || best <= 0.0 {
                break;
            }
            // Every second harmonic of a low string looks like the octave above it.
            let Some(&(note, _)) = scores.iter().find(|s| s.1 > 0.88 * best) else {
                break;
            };
            found.push((note, self.strength(note, (from + to) / 2)));
            // What this note explains is taken out before the next one is looked for.
            let hz = midi_hz(note as f64);
            for h in 1..=3 * HARMONICS {
                let at = hz * h as f64 * SIZE as f64 / RATE;
                let reach = (at * 0.025).max(2.0);
                let range = (at - reach).max(0.0) as usize..=(at + reach) as usize;
                if let Some(bins) = mean.get_mut(range) {
                    bins.iter_mut().for_each(|x| *x *= 0.06);
                }
            }
        }
        found
    }

    /// The frame in which a note has died away.
    fn end(&self, note: usize, from: usize, strength: f32) -> usize {
        (from..self.frames.len())
            .find(|i| self.strength(note, *i) < 0.07 * strength)
            .unwrap_or(self.frames.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ampwright_engine::model::Pickup;
    use ampwright_engine::synth::play;

    #[test]
    fn a_riff_is_written_down() {
        let wanted: Vec<(f64, f64)> = [40.0, 47.0, 43.0, 52.0, 45.0, 57.0, 40.0, 50.0]
            .into_iter()
            .enumerate()
            .map(|(i, midi)| (0.2 + 0.5 * i as f64, midi))
            .collect();
        let riff: Vec<Note> = wanted
            .iter()
            .map(|(at, midi)| Note::new(*at, midi_hz(*midi), 0.45))
            .collect();
        let heard = listen(&play(&riff, Pickup::default(), 4.5, RATE));
        for (at, midi) in wanted {
            let same = |n: &&Note| {
                let up = 12.0 * (n.hz / midi_hz(midi)).log2();
                (n.at_seconds - at).abs() < 0.08 && up.abs() < 0.5
            };
            let note = heard.iter().find(same);
            let note = note.unwrap_or_else(|| panic!("{midi} at {at} is not in {heard:?}"));
            assert!((0.25..0.75).contains(&note.seconds), "{note:?}");
        }
    }

    #[test]
    fn silence_has_no_notes_that_sound() {
        for silence in [vec![], vec![0.0; 100], vec![0.0; 48_000]] {
            let sound = play(&listen(&silence), Pickup::default(), 1.0, RATE);
            assert!(sound.iter().all(|x| x.is_finite()));
        }
    }
}
