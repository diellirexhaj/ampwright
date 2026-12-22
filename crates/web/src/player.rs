//! Plays the short phrases of the engine on the strings of the page. They were made up for
//! trying tones and are not taken from any song.

use crate::strings::{COUNT, Pluck, StringBank};
use ampwright_engine::synth::Phrase;

/// One event: a stroke, or the finger that ends the note.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Event {
    at: usize,
    string: usize,
    stroke: Option<Pluck>,
}

#[derive(Default)]
pub struct Player {
    events: Vec<Event>,
    next: usize,
    position: usize,
    length: usize,
    playing: bool,
}

/// Notes that start this close together belong to one stroke of the hand.
const CHORD: f64 = 0.04;
/// Between two rounds.
const PAUSE: f64 = 0.4;

impl Player {
    /// Starts from the beginning. `lowest` is the MIDI number of the lowest string that the
    /// phrase is written for.
    pub fn play(&mut self, phrase: Phrase, lowest: f64, bank: &StringBank, rate: f64) {
        let (notes, seconds) = phrase.notes(lowest);
        self.events.clear();
        // Until when each string is taken, and since when.
        let mut taken = [(-1.0, -1.0); COUNT];
        for note in &notes {
            let fret = |string: usize| 12.0 * (note.hz / bank.open_hz(string)).log2();
            let string = (0..COUNT)
                // Not a string that this stroke already uses, then rather one that is free,
                // then the one with the finger closest to the nut.
                .min_by(|a, b| {
                    let cost = |s: usize| {
                        let (since, until) = taken[s];
                        let same_stroke = note.at_seconds - since < CHORD && since >= 0.0;
                        let busy = note.at_seconds < until - 0.05 && fret(s) > 0.0;
                        // Below the open string only when the whole guitar is tuned lower.
                        let fret = if fret(s) < -0.2 {
                            6.0 - 2.0 * fret(s)
                        } else {
                            fret(s)
                        };
                        fret + if same_stroke { 100.0 } else { 0.0 } + if busy { 7.0 } else { 0.0 }
                    };
                    cost(*a).total_cmp(&cost(*b))
                })
                .unwrap_or(0);
            let end = note.at_seconds + note.seconds;
            taken[string] = (note.at_seconds, end);
            let sample = |seconds: f64| (seconds * rate) as usize;
            self.events.push(Event {
                at: sample(note.at_seconds),
                string,
                stroke: Some(Pluck {
                    level: note.level,
                    fret: fret(string),
                    palm_mute: note.palm_mute,
                    bend_from: note.bend_from,
                    vibrato: note.vibrato,
                    ..Pluck::default()
                }),
            });
            self.events.push(Event {
                at: sample(end),
                string,
                stroke: None,
            });
        }
        // A finger that lifts at the moment of the next stroke comes first.
        self.events.sort_by_key(|e| (e.at, e.stroke.is_some()));
        self.next = 0;
        self.position = 0;
        self.length = ((seconds + PAUSE) * rate) as usize;
        self.playing = true;
    }

    pub fn halt(&mut self) {
        self.playing = false;
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// How many samples may pass until something has to be done, at most `limit`.
    pub fn until_next(&self, limit: usize) -> usize {
        if !self.playing {
            return limit;
        }
        let next = self.events.get(self.next).map_or(self.length, |e| e.at);
        (next - self.position).clamp(1, limit)
    }

    /// Plays what is due and moves on by `samples`.
    pub fn advance(&mut self, samples: usize, bank: &mut StringBank) {
        if !self.playing {
            return;
        }
        if self.position >= self.length {
            self.position = 0;
            self.next = 0;
        }
        while let Some(event) = self.events.get(self.next)
            && event.at <= self.position
        {
            match event.stroke {
                Some(stroke) => bank.pluck(event.string, stroke),
                None => bank.stop(event.string),
            }
            self.next += 1;
        }
        self.position += samples;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phrase_uses_strings_a_hand_could_use() {
        let bank = StringBank::new(48_000.0);
        for phrase in [Phrase::Arpeggio, Phrase::Riff, Phrase::Lead] {
            let mut player = Player::default();
            player.play(phrase, 40.0, &bank, 48_000.0);
            let strokes: Vec<&Event> = player
                .events
                .iter()
                .filter(|e| e.stroke.is_some())
                .collect();
            assert_eq!(strokes.len(), phrase.notes(40.0).0.len());
            for (i, e) in strokes.iter().enumerate() {
                let fret = e.stroke.map_or(0.0, |s| s.fret);
                assert!((-0.1..=22.0).contains(&fret), "{phrase:?} {fret}");
                for other in &strokes[i + 1..] {
                    let together = other.at - e.at < 1400;
                    assert!(!together || other.string != e.string, "{phrase:?} {i}");
                }
            }
        }
    }

    #[test]
    fn it_starts_again_at_the_end() {
        let mut bank = StringBank::new(48_000.0);
        let mut player = Player::default();
        player.play(Phrase::Riff, 40.0, &bank, 48_000.0);
        let length = player.length;
        let mut out = vec![0f32; 128];
        let mut passed = 0;
        while passed < length + 48_000 {
            let n = player.until_next(128);
            player.advance(n, &mut bank);
            out[..n].fill(0.0);
            bank.process(&mut out[..n]);
            passed += n;
        }
        assert!(player.position < 49_000);
        assert!(!bank.is_silent());
    }
}
