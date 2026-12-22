//! An electric guitar made in code, so that levels can be measured, presets be compared and
//! tones be tried without any recording.
//!
//! Each string is a sum of partials. A plucked string moves with partials that fall as
//! 1/n², and a magnetic pickup senses the speed of the string, which leaves 1/n. The place of
//! the pick, the place and width of the pickup and the coil's own resonance shape that series;
//! stiffness pulls the upper partials sharp, and they die away faster than the low ones. See
//! Fletcher and Rossing, "The Physics of Musical Instruments", chapters 2 and 9.
//!
//! It is a level and test source, not an instrument.

use crate::dsp::db_to_gain;
use crate::model::{Pickup, PickupPosition, PickupType};
use crate::pickup::{resonance, strum_volts};
use std::f64::consts::{PI, TAU};

/// Deterministic noise.
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    /// Uniform in -1..1.
    pub fn sample(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f64 / u32::MAX as f64 * 2.0 - 1.0
    }
}

/// One plucked note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub at_seconds: f64,
    pub hz: f64,
    /// Until a finger stops the string.
    pub seconds: f64,
    /// 1 is one string of a hard strum.
    pub level: f64,
    /// The side of the hand rests on the strings at the bridge.
    pub palm_mute: bool,
    /// Semitones away from `hz` at the start; the bend arrives after a fifth of a second.
    pub bend_from: f64,
    /// Depth in semitones.
    pub vibrato: f64,
}

impl Note {
    pub fn new(at_seconds: f64, hz: f64, seconds: f64) -> Self {
        Self {
            at_seconds,
            hz,
            seconds,
            level: 1.0,
            palm_mute: false,
            bend_from: 0.0,
            vibrato: 0.0,
        }
    }
}

/// Frequency of a MIDI note number.
pub fn midi_hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}

/// Length of the open strings.
pub const SCALE_MM: f64 = 648.0;
/// Where a pick usually meets the strings, from the bridge.
const PICK_MM: f64 = 110.0;
/// Above this frequency the width and softness of the pick take over.
const PICK_HZ: f64 = 3200.0;
/// Nothing useful is left above this frequency.
const TOP_HZ: f64 = 12_000.0;

/// Open strings and their stiffness (the coefficient B in f(n) = n f1 sqrt(1 + B n²)),
/// calculated for a 10-46 set from the diameter of the steel core, tension and length.
pub const STRINGS: [(f64, f64); 6] = [
    (82.41, 1.3e-4),
    (110.0, 5.0e-5),
    (146.83, 4.0e-5),
    (196.0, 1.1e-4),
    (246.94, 4.0e-5),
    (329.63, 1.3e-5),
];

/// Length that vibrates and stiffness for a note, played on the string that reaches it lowest
/// on the neck.
fn string_for(hz: f64) -> (f64, f64) {
    let open = STRINGS.iter().rev().find(|s| s.0 <= hz * 1.01);
    let (open, stiffness) = open.copied().unwrap_or((hz, STRINGS[0].1));
    let shorter = (hz / open).max(1.0);
    (SCALE_MM / shorter, stiffness * shorter * shorter)
}

/// How strongly a pickup senses partial `n` of a string of this length.
pub fn sensed(pickup: Pickup, n: f64, length_mm: f64) -> f64 {
    if pickup.kind == PickupType::Piezo {
        // Force on the bridge, which also falls as 1/n for a plucked string.
        return 0.5;
    }
    let (neck, middle, bridge) = (160.0, 100.0, 42.0);
    let at = |mm: f64| (n * PI * mm / length_mm).sin();
    let sign = if pickup.out_of_phase { -1.0 } else { 1.0 };
    let place = match pickup.position {
        PickupPosition::Neck => at(neck),
        PickupPosition::Middle => at(middle),
        PickupPosition::Bridge => at(bridge),
        PickupPosition::NeckMiddle => 0.5 * (at(neck) + sign * at(middle)),
        PickupPosition::MiddleBridge => 0.5 * (at(middle) + sign * at(bridge)),
        PickupPosition::Both => 0.5 * (at(neck) + sign * at(bridge)),
    };
    // Two coils side by side, and the width of string that each of them sees.
    let half_gap = match pickup.kind {
        PickupType::Humbucker
        | PickupType::HumbuckerHot
        | PickupType::HumbuckerActive
        | PickupType::Filtertron => 9.0,
        PickupType::HumbuckerMini => 6.0,
        _ => 0.0,
    };
    let coils = (n * PI * half_gap / length_mm).cos();
    let x = n * PI * 12.0 / (2.0 * length_mm);
    let window = if x > 1e-6 { x.sin() / x } else { 1.0 };
    place * coils * window
}

/// The sounding partials of one string.
struct Partials {
    re: Vec<f64>,
    im: Vec<f64>,
    turn_re: Vec<f64>,
    turn_im: Vec<f64>,
    hz: Vec<f64>,
    decay: Vec<f64>,
}

impl Partials {
    fn new(note: &Note, pickup: Pickup, rate: f64, hand: &mut Noise) -> Self {
        let mut p = Self {
            re: Vec::new(),
            im: Vec::new(),
            turn_re: Vec::new(),
            turn_im: Vec::new(),
            hz: Vec::new(),
            decay: Vec::new(),
        };
        let (length, stiffness) = string_for(note.hz);
        let coil = resonance(pickup.kind);
        let top = TOP_HZ.min(0.45 * rate);
        // A muted string is hit closer to the hand, which also swallows the treble.
        let pick_hz = if note.palm_mute { 1100.0 } else { PICK_HZ };
        for n in 1.. {
            let n = n as f64;
            let hz = n * note.hz * ((1.0 + stiffness * n * n) / (1.0 + stiffness)).sqrt();
            // A bend may go up by a few semitones after this.
            if hz * 1.2 > top {
                break;
            }
            let x = (hz / coil.freq_hz).powi(2);
            let electric = 1.0 / ((1.0 - x).powi(2) + x / (coil.q * coil.q)).sqrt();
            let level = note.level * (n * PI * PICK_MM / length).sin() * sensed(pickup, n, length)
                / n
                / (1.0 + (hz / pick_hz).powi(2)).sqrt()
                * electric;
            // No hand lets go of a string in quite the same way twice.
            let (im, re) = (0.35 * hand.sample()).sin_cos();
            p.re.push(level * re);
            p.im.push(level * im);
            p.hz.push(hz);
            let khz = hz / 1000.0;
            p.decay.push(if note.palm_mute {
                14.0 + 10.0 * khz
            } else {
                0.75 * (note.hz / 110.0).sqrt() + 0.35 * khz * khz
            });
        }
        p.turn_re.resize(p.re.len(), 0.0);
        p.turn_im.resize(p.re.len(), 0.0);
        p.tune(1.0, rate);
        p
    }

    fn tune(&mut self, ratio: f64, rate: f64) {
        for i in 0..self.re.len() {
            let shrink = (-self.decay[i] / rate).exp();
            let (s, c) = (TAU * self.hz[i] * ratio / rate).sin_cos();
            self.turn_re[i] = shrink * c;
            self.turn_im[i] = shrink * s;
        }
    }

    /// Forgets partials that have died away. The high ones go first.
    fn prune(&mut self, below: f64) {
        while let (Some(re), Some(im)) = (self.re.last(), self.im.last())
            && re.hypot(*im) < below
        {
            self.re.pop();
            self.im.pop();
        }
    }

    fn next(&mut self) -> f64 {
        let n = self.re.len();
        let (re, im) = (&mut self.re[..n], &mut self.im[..n]);
        let (tr, ti) = (&self.turn_re[..n], &self.turn_im[..n]);
        let mut sum = 0.0;
        for i in 0..n {
            sum += im[i];
            let r = re[i] * tr[i] - im[i] * ti[i];
            im[i] = re[i] * ti[i] + im[i] * tr[i];
            re[i] = r;
        }
        sum
    }
}

fn add_note(out: &mut [f64], note: &Note, pickup: Pickup, rate: f64, hand: &mut Noise) {
    const BLOCK: usize = 64;
    let mut partials = Partials::new(note, pickup, rate, hand);
    let start = (note.at_seconds * rate).round() as usize;
    let moving = note.bend_from != 0.0 || note.vibrato != 0.0;
    // A finger needs a moment to silence a string.
    let release = 0.012;
    let len = ((note.seconds + 8.0 * release) * rate) as usize;
    for (b, block) in out
        .iter_mut()
        .skip(start)
        .take(len)
        .collect::<Vec<_>>()
        .chunks_mut(BLOCK)
        .enumerate()
    {
        let t = (b * BLOCK) as f64 / rate;
        if moving {
            let arriving = (1.0 - t / 0.2).max(0.0);
            let shake = ((t - 0.25) / 0.3).clamp(0.0, 1.0) * (TAU * 5.4 * t).sin();
            let semitones = note.bend_from * arriving + note.vibrato * shake;
            partials.tune(2f64.powf(semitones / 12.0), rate);
        }
        partials.prune(1e-6 * note.level);
        for (i, x) in block.iter_mut().enumerate() {
            let over = t + i as f64 / rate - note.seconds;
            let held = if over > 0.0 {
                (-over / release).exp()
            } else {
                1.0
            };
            **x += held * partials.next();
        }
    }
}

/// The six notes of an open E chord and of an A chord.
const CHORDS: [&[f64]; 2] = [
    &[82.41, 123.47, 164.81, 207.65, 246.94, 329.63],
    &[110.0, 164.81, 220.0, 277.18, 329.63],
];

fn strum(at: f64, chord: &[f64], seconds: f64, level: f64) -> impl Iterator<Item = Note> {
    chord.iter().enumerate().map(move |(i, &hz)| Note {
        level,
        ..Note::new(at + 0.007 * i as f64, hz, seconds - 0.007 * i as f64)
    })
}

/// Plays notes on a guitar with this pickup. The result is in volts at the amp input, where a
/// hard strum of the open E chord reaches that pickup's strum level.
pub fn play(notes: &[Note], pickup: Pickup, seconds: f64, rate: f64) -> Vec<f32> {
    // The same hand strums first, unheard, to find out how loud this guitar is.
    let mut hand = Noise::new(20_250_101);
    let mut chord = vec![0.0; (0.25 * rate) as usize];
    for note in strum(0.0, CHORDS[0], 1.0, 1.0) {
        add_note(&mut chord, &note, pickup, rate, &mut hand);
    }
    let peak = chord.iter().fold(1e-9f64, |p, x| p.max(x.abs()));
    let gain = strum_volts(pickup) / peak;

    let mut out = vec![0.0; (seconds * rate) as usize];
    for note in notes {
        add_note(&mut out, note, pickup, rate, &mut hand);
    }
    out.into_iter().map(|x| (x * gain) as f32).collect()
}

/// Hard strums of two chords, then single notes, four seconds in all and then again.
pub fn test_guitar(pickup: Pickup, seconds: f64, rate: f64) -> Vec<f32> {
    let mut notes = Vec::new();
    let mut bar = 0.0;
    while bar < seconds {
        for (c, chord) in CHORDS.iter().enumerate() {
            let at = bar + c as f64;
            notes.extend(strum(at, chord, 0.5, 1.0));
            notes.extend(strum(at + 0.5, chord, 0.5, db_to_gain(-4.0)));
        }
        for (i, hz) in [329.63, 392.0, 440.0, 493.88, 587.33, 493.88]
            .into_iter()
            .enumerate()
        {
            notes.push(Note {
                level: 1.4,
                ..Note::new(bar + 2.0 + 0.33 * i as f64, hz, 0.33)
            });
        }
        bar += 4.0;
    }
    play(&notes, pickup, seconds, rate)
}

/// What the calibration asks for: hard strums with a pause after each. No two are equally
/// hard, as with a real hand.
pub fn hard_strums(pickup: Pickup, count: usize, rate: f64) -> Vec<f32> {
    let mut hand = Noise::new(9);
    let notes: Vec<Note> = (0..count)
        .flat_map(|i| {
            let level = 0.85 + 0.15 * hand.sample();
            strum(0.3 + 0.9 * i as f64, CHORDS[i % 2], 0.6, level)
        })
        .collect();
    play(&notes, pickup, 0.6 + 0.9 * count as f64, rate)
}

/// Short pieces to try a tone with. They were made up for this purpose and are not taken from
/// any song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phrase {
    /// Broken chords that ring into each other, then a soft strum.
    Arpeggio,
    /// Power chords with palm mutes in between.
    Riff,
    /// Single notes with bends and vibrato.
    Lead,
}

impl Phrase {
    /// The notes, and how long the phrase lasts. `lowest` is the MIDI number of the lowest
    /// string, so that the riff lies where the song's own tuning puts it.
    pub fn notes(self, lowest: f64) -> (Vec<Note>, f64) {
        match self {
            Self::Arpeggio => arpeggio(lowest),
            Self::Riff => riff(lowest),
            Self::Lead => lead(lowest),
        }
    }
}

fn arpeggio(lowest: f64) -> (Vec<Note>, f64) {
    let bars = [
        [5.0, 12.0, 17.0, 20.0, 24.0, 20.0, 17.0, 12.0],
        [1.0, 8.0, 17.0, 20.0, 24.0, 20.0, 17.0, 8.0],
    ];
    let mut notes = Vec::new();
    for (bar, steps) in bars.iter().enumerate() {
        for (i, step) in steps.iter().enumerate() {
            // Every string rings until it is picked again or the chord changes.
            let next = steps[i + 1..].iter().position(|s| s == step);
            let length = next.map_or(8 - i, |n| n + 1) as f64 * 0.3;
            notes.push(Note {
                level: if i % 4 == 0 { 0.8 } else { 0.65 },
                ..Note::new(
                    bar as f64 * 2.4 + i as f64 * 0.3,
                    midi_hz(lowest + step),
                    length,
                )
            });
        }
    }
    for (i, step) in [0.0, 7.0, 12.0, 16.0, 19.0, 24.0].iter().enumerate() {
        notes.push(Note {
            level: 0.6,
            ..Note::new(4.8 + 0.03 * i as f64, midi_hz(lowest + step), 2.2)
        });
    }
    (notes, 7.4)
}

fn riff(lowest: f64) -> (Vec<Note>, f64) {
    const STEP: f64 = 0.208;
    // Root above the lowest string, step, length in steps, palm-muted.
    const PATTERN: [(f64, u32, u32, bool); 10] = [
        (0.0, 0, 3, false),
        (0.0, 3, 1, true),
        (0.0, 4, 1, true),
        (3.0, 5, 2, false),
        (0.0, 7, 1, true),
        (5.0, 8, 3, false),
        (0.0, 11, 1, true),
        (0.0, 12, 1, true),
        (6.0, 13, 1, false),
        (5.0, 14, 2, false),
    ];
    let mut notes = Vec::new();
    let mut chord = |root: f64, at: f64, seconds: f64, palm_mute: bool| {
        let strings: &[f64] = if palm_mute {
            &[0.0, 7.0]
        } else {
            &[0.0, 7.0, 12.0]
        };
        for (i, step) in strings.iter().enumerate() {
            notes.push(Note {
                level: 1.1,
                palm_mute,
                ..Note::new(
                    at + 0.004 * i as f64,
                    midi_hz(lowest + root + step),
                    seconds,
                )
            });
        }
    };
    for bar in 0..2 {
        for (root, step, length, mute) in PATTERN {
            let at = (bar * 16 + step) as f64 * STEP;
            chord(root, at, length as f64 * STEP - 0.03, mute);
        }
    }
    chord(0.0, 32.0 * STEP, 1.6, false);
    (notes, 32.0 * STEP + 2.0)
}

fn lead(lowest: f64) -> (Vec<Note>, f64) {
    // Steps above the lowest string, seconds, bend from, vibrato.
    const LINE: [(f64, f64, f64, f64); 15] = [
        (29.0, 0.3, 0.0, 0.0),
        (32.0, 0.3, 0.0, 0.0),
        (34.0, 0.9, -2.0, 0.3),
        (32.0, 0.25, 0.0, 0.0),
        (29.0, 0.25, 0.0, 0.0),
        (27.0, 0.25, 0.0, 0.0),
        (29.0, 1.1, 0.0, 0.35),
        (36.0, 0.3, 0.0, 0.0),
        (39.0, 0.3, 0.0, 0.0),
        (41.0, 1.3, -2.0, 0.4),
        (39.0, 0.2, 0.0, 0.0),
        (36.0, 0.2, 0.0, 0.0),
        (34.0, 0.2, 0.0, 0.0),
        (32.0, 0.4, 0.0, 0.0),
        (29.0, 1.6, -1.0, 0.35),
    ];
    let mut at = 0.05;
    let mut notes = Vec::new();
    for (step, seconds, bend_from, vibrato) in LINE {
        notes.push(Note {
            level: 1.4,
            bend_from,
            vibrato,
            ..Note::new(at, midi_hz(lowest + step), seconds)
        });
        at += seconds;
    }
    (notes, at + 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::spectrum::{amplitude_spectrum, tone_level};

    const RATE: f64 = 48_000.0;

    /// Share of the energy above a frequency.
    fn share_above(x: &[f32], hz: f64) -> f64 {
        let x: Vec<f64> = x.iter().map(|v| *v as f64).collect();
        let spectrum = amplitude_spectrum(&x);
        let cut = (hz * x.len() as f64 / RATE) as usize;
        let power = |s: &[f64]| s.iter().map(|a| a * a).sum::<f64>();
        power(&spectrum[cut..]) / power(&spectrum)
    }

    #[test]
    fn the_test_guitar_is_in_tune_and_at_level() {
        let pickup = Pickup::default();
        let note = Note::new(0.0, 440.0, 2.0);
        let x = play(&[note], pickup, 1.0, RATE);
        let x: Vec<f64> = x.iter().map(|v| *v as f64).collect();
        let at = |f| tone_level(&x[4800..28_800], f, RATE);
        assert!(at(440.0) > at(446.0) + 20.0 && at(440.0) > at(434.0) + 20.0);

        let guitar = test_guitar(pickup, 4.0, RATE);
        let peak = guitar.iter().fold(0f32, |p, x| p.max(x.abs()));
        let error = 20.0 * (peak as f64 / strum_volts(pickup)).log10();
        assert!(error.abs() < 2.5, "{error:.2} dB");
    }

    #[test]
    fn strings_have_the_treble_of_strings() {
        // Overtones that fall as 1/n leave little above 2 kHz, whatever the pickup.
        for &kind in PickupType::ALL {
            for &position in PickupPosition::ALL {
                let pickup = Pickup::new(kind, position);
                let chords = &test_guitar(pickup, 2.0, RATE);
                let treble = 100.0 * share_above(chords, 2000.0);
                println!("{:<32} {treble:5.2} % above 2 kHz", pickup.id());
                if kind != PickupType::Piezo {
                    assert!((0.05..6.0).contains(&treble), "{}: {treble}", pickup.id());
                }
            }
        }
    }

    #[test]
    fn a_palm_mute_is_short_and_dark() {
        let open = Note::new(0.0, 82.41, 1.0);
        let muted = Note {
            palm_mute: true,
            ..open
        };
        let [open, muted] = [open, muted].map(|n| play(&[n], Pickup::default(), 0.6, RATE));
        let tail = |x: &[f32]| x[19_200..].iter().map(|v| (v * v) as f64).sum::<f64>();
        assert!(tail(&muted) < 0.01 * tail(&open));
        assert!(share_above(&muted, 1000.0) < 0.5 * share_above(&open, 1000.0));
    }

    #[test]
    fn a_bend_arrives_at_its_note() {
        let note = Note {
            bend_from: -2.0,
            ..Note::new(0.0, 587.33, 1.0)
        };
        let x = play(&[note], Pickup::default(), 1.0, RATE);
        let x: Vec<f64> = x.iter().map(|v| *v as f64).collect();
        let at = |f| tone_level(&x[14_400..43_200], f, RATE);
        assert!(at(587.33) > at(523.25) + 30.0);
    }

    #[test]
    fn phrases_end_in_time_and_stay_near_the_strum_level() {
        for phrase in [Phrase::Arpeggio, Phrase::Riff, Phrase::Lead] {
            let (notes, seconds) = phrase.notes(40.0);
            assert!(notes.iter().all(|n| n.at_seconds + n.seconds < seconds));
            let x = play(&notes, Pickup::default(), seconds, RATE);
            let peak = x.iter().fold(0f32, |p, v| p.max(v.abs())) as f64;
            let level = 20.0 * (peak / strum_volts(Pickup::default())).log10();
            assert!((-10.0..3.0).contains(&level), "{phrase:?}: {level:.1} dB");
        }
    }
}
