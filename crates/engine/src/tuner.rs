//! Tuner for one string at a time.
//!
//! The period comes from the autocorrelation of the last tenth of a second, which finds the
//! right octave even when the fundamental is weak. The exact pitch comes from the partials: how
//! far the phase of each one moves between two moments gives its frequency. A stiff string has
//! partials that are sharper the higher they are, so the first partial is fitted together with
//! the stiffness instead of taking an average.
//!
//! It is not meant for the audio thread. The audio thread hands over samples and is done.

use crate::dsp::filters::{Biquad, Coeffs};
use crate::tuning;
use std::f64::consts::{PI, TAU};

/// What the tuner shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub hz: f64,
    /// MIDI number of the note that the pitch is compared with.
    pub note: u8,
    /// Index into the strings of the tuning, lowest first. `None` in chromatic mode.
    pub string: Option<usize>,
    /// Distance to `note`, steadied for display. Positive is sharp.
    pub cents: f32,
    /// 0 to 1. Below one half the display should not be trusted.
    pub confidence: f32,
}

/// Range of notes: a low B an octave below a 7-string guitar's, up to an E6.
const LOWEST_HZ: f64 = 28.0;
const HIGHEST_HZ: f64 = 1450.0;
/// The analysis runs at about this rate; nothing above 3 kHz is needed.
const WORK_RATE: f64 = 8000.0;
/// Pace of the display.
const UPDATE_SECONDS: f64 = 0.04;
/// Window of the autocorrelation. Two periods of the lowest note.
const PERIOD_WINDOW: f64 = 0.075;
/// The first peak that comes this close to the best one marks the period.
const PEAK_SHARE: f64 = 0.93;
const PARTIALS: usize = 8;
/// Window for the partials of the lowest notes, in seconds.
const LONGEST_WINDOW: f64 = 0.25;
/// Smallest peak level that is worth looking at, in full-scale units.
const QUIET: f64 = 6e-5;
/// A partial further than this from where the others put it does not count.
const STRAY_CENTS: f64 = 1.5;
/// A new note has to show up within this many updates after the stroke.
const ATTACK_UPDATES: u32 = 14;
/// How long the display keeps a note that has become too weak.
const HOLD_UPDATES: u32 = 10;

pub struct Tuner {
    rate: f64,
    /// Keeps every how manieth sample.
    thin: usize,
    count: usize,
    filters: [Biquad; 3],
    /// The latest samples, oldest first. Moved along in large pieces.
    samples: Vec<f64>,
    keep: usize,
    until_update: usize,
    a4_hz: f64,
    strings: Vec<u8>,
    only: Option<usize>,
    /// Pitches of the last updates in MIDI notes, newest first.
    recent: [f64; 3],
    steady: f64,
    agreeing: u32,
    missing: u32,
    /// The last note that was shown. Stays when the display goes dark.
    last: f64,
    /// Peak levels at the last updates, newest first.
    levels: [f64; 12],
    /// Updates since a string was struck.
    since_attack: u32,
    reading: Option<Reading>,
}

/// True when a harmonic of the mains is closer than `reach`.
fn near_mains(hz: f64, reach: f64) -> bool {
    [50.0, 60.0].iter().any(|mains| {
        let k = (hz / mains).round();
        (1.0..=10.0).contains(&k) && (hz - k * mains).abs() < reach
    })
}

/// Fits first partial and stiffness to points `(k² - 1, f(k)/k, weight)`.
fn line(points: &[(f64, f64, f64)], hz: f64) -> Option<(f64, f64)> {
    let (mut w, mut wx, mut wy, mut wxx, mut wxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (x, y, weight) in points {
        w += weight;
        wx += weight * x;
        wy += weight * y;
        wxx += weight * x * x;
        wxy += weight * x * y;
    }
    if w == 0.0 {
        return None;
    }
    // Without enough partials the slope is that of an ordinary string.
    let usual = 3e-5 * hz;
    let trust = 0.3 * w;
    let (wxx, wxy) = (wxx + trust, wxy + trust * usual);
    let determinant = w * wxx - wx * wx;
    let slope = ((w * wxy - wx * wy) / determinant).clamp(0.0, 6e-4 * hz);
    Some(((wy - slope * wx) / w, slope))
}

struct Pitch {
    hz: f64,
    /// Periodicity, 0 to 1.
    clarity: f64,
}

impl Tuner {
    pub fn new(rate: f64) -> Self {
        let thin = ((rate / WORK_RATE).floor() as usize).max(1);
        let work = rate / thin as f64;
        let top = Coeffs::lowpass(0.36 * work, 0.54, rate);
        let steep = Coeffs::lowpass(0.36 * work, 1.31, rate);
        let keep = (2.05 * LONGEST_WINDOW * work) as usize;
        Self {
            rate: work,
            thin,
            count: 0,
            filters: [top, steep, Coeffs::highpass(18.0, 0.7, rate)].map(Biquad::new),
            samples: Vec::with_capacity(4 * keep),
            keep,
            until_update: 0,
            a4_hz: 440.0,
            strings: Vec::new(),
            only: None,
            recent: [f64::NAN; 3],
            steady: f64::NAN,
            agreeing: 0,
            missing: 0,
            last: f64::NAN,
            levels: [0.0; 12],
            since_attack: 1000,
            reading: None,
        }
    }

    /// The notes to tune to, lowest string first; none for chromatic. `only` pins one string,
    /// for a string that is still closer to its neighbour's note than to its own.
    pub fn set_target(&mut self, strings: &[u8], only: Option<usize>, a4_hz: f64) {
        self.strings.clear();
        self.strings.extend_from_slice(strings);
        self.only = only.filter(|i| *i < strings.len());
        self.a4_hz = if a4_hz.is_finite() {
            a4_hz.clamp(380.0, 500.0)
        } else {
            440.0
        };
        self.steady = f64::NAN;
        self.agreeing = 0;
        self.reading = None;
    }

    /// The latest reading, or `None` when no note is sounding.
    pub fn reading(&self) -> Option<Reading> {
        self.reading
    }

    /// Takes the raw guitar signal in pieces of any size. Returns true when there is a new
    /// reading, which also can be that the note has ended.
    pub fn push(&mut self, input: &[f32]) -> bool {
        let mut news = false;
        for x in input {
            let x = if x.is_finite() { *x as f64 } else { 0.0 };
            let x = self.filters.iter_mut().fold(x, |x, f| f.tick(x));
            self.count += 1;
            if self.count < self.thin {
                continue;
            }
            self.count = 0;
            if self.samples.len() == self.samples.capacity() {
                self.samples.drain(..self.samples.len() - self.keep);
            }
            self.samples.push(x);
            self.until_update = self.until_update.saturating_sub(1);
            if self.until_update == 0 && self.samples.len() >= self.keep {
                self.until_update = (UPDATE_SECONDS * self.rate) as usize;
                self.filters.iter_mut().for_each(Biquad::settle);
                news |= self.update();
            }
        }
        news
    }

    fn update(&mut self) -> bool {
        let before = self.reading;
        let recent = &self.samples[self.samples.len() - (0.05 * self.rate) as usize..];
        let peak = recent.iter().fold(0f64, |p, x| p.max(x.abs()));
        if self.levels[0] == 0.0 {
            self.levels = [peak; 12];
        }
        if peak < QUIET {
            self.last = f64::NAN;
        }
        self.levels.rotate_right(1);
        self.levels[0] = peak;
        self.since_attack = if peak > 1.2 * self.levels[2] {
            0
        } else {
            (self.since_attack + 1).min(1000)
        };
        let pitch = (peak > QUIET).then(|| self.pitch()).flatten();
        let pitch = pitch.filter(|p| self.is_played(p.hz));
        match pitch {
            Some(pitch) => self.show(&pitch),
            None => {
                self.missing += 1;
                self.agreeing = 0;
                if self.missing > HOLD_UPDATES {
                    self.reading = None;
                    self.steady = f64::NAN;
                } else if let Some(r) = &mut self.reading {
                    r.confidence *= 0.7;
                }
            }
        }
        self.reading != before
    }

    /// Tells a string from what is left when it has died away.
    fn is_played(&self, hz: f64) -> bool {
        let interval = (tuning::note(hz, self.a4_hz) - self.last).abs();
        let struck = self.since_attack <= ATTACK_UPDATES;
        // Hum stays as loud as it is, and it is what remains when the string is silent.
        let (low, high) = self
            .levels
            .iter()
            .fold((f64::MAX, 0f64), |(a, b), l| (a.min(*l), b.max(*l)));
        if high < 1.15 * low && near_mains(hz, 0.004 * hz) {
            return false;
        }
        if high < 1.5 * low && interval > 0.5 && near_mains(hz, 0.02 * hz) {
            return false;
        }
        // Without a new stroke there is no other note, only what the string leaves behind: hum,
        // or one partial that outlasts the rest.
        interval.is_nan() || interval < 1.0 || struck
    }

    fn pitch(&self) -> Option<Pitch> {
        let (hz, clarity) = self.period()?;
        let exact = self.partials(hz)?;
        // The two methods look at different stretches of time. When they disagree, the note
        // has just changed.
        ((exact / hz).log2().abs() < 0.04).then_some(Pitch { hz: exact, clarity })
    }

    /// Normalised square difference function after McLeod and Wyvill, "A smarter way to find
    /// pitch" (2005): 1 for a lag at which the signal repeats exactly.
    fn period(&self) -> Option<(f64, f64)> {
        let window = (PERIOD_WINDOW * self.rate) as usize;
        let longest = (self.rate / LOWEST_HZ) as usize + 2;
        let x = &self.samples[self.samples.len() - window - longest..];
        let similarity = |lag: usize| -> f64 {
            let (now, then) = (&x[longest..], &x[longest - lag..]);
            let (mut product, mut power) = (0.0, 1e-30);
            for (a, b) in now.iter().zip(then) {
                product += a * b;
                power += a * a + b * b;
            }
            2.0 * product / power
        };
        let mut curve = [0f64; 1024];
        let longest = longest.min(curve.len());
        for (lag, value) in curve[..longest].iter_mut().enumerate() {
            *value = similarity(lag);
        }
        let curve = &curve[..longest];
        // The peak around lag 0 does not count.
        let start = curve.iter().position(|v| *v < 0.0)?;
        let shortest = (self.rate / HIGHEST_HZ) as usize;
        let start = start.max(shortest.max(1));
        let is_peak = |i: &usize| curve[*i] >= curve[i - 1] && curve[*i] > curve[i + 1];
        // The period of a high note is only a few samples long, so the top of a peak has to be
        // found between them.
        let top = |at: usize| {
            let (a, b, c) = (curve[at - 1], curve[at], curve[at + 1]);
            let bend = a - 2.0 * b + c;
            let offset = if bend < 0.0 {
                0.5 * (a - c) / bend
            } else {
                0.0
            };
            (at as f64 + offset, b - 0.25 * (a - c) * offset)
        };
        let peaks = || (start..longest - 1).filter(is_peak).map(top);
        let best = peaks().map(|p| p.1).fold(0.0, f64::max);
        let (lag, clarity) = peaks().find(|p| p.1 > PEAK_SHARE * best)?;
        (clarity > 0.55).then(|| (self.rate / lag, clarity.min(1.0)))
    }

    /// Strength and phase of one frequency in a window that ends `ago` samples before now.
    fn tone(&self, hz: f64, length: usize, ago: usize) -> (f64, f64) {
        let end = self.samples.len() - ago;
        let x = &self.samples[end - length..end];
        let step = TAU * hz / self.rate;
        let (turn_im, turn_re) = step.sin_cos();
        let (mut re, mut im) = (1.0, 0.0);
        // Hann window: the neighbours are sixteen bins away, where it lets less than a thousandth
        // through.
        let slow = TAU / length as f64;
        let (slow_im, slow_re) = slow.sin_cos();
        let (mut wr, mut wi) = (1.0, 0.0);
        let (mut sum_re, mut sum_im) = (0.0, 0.0);
        for x in x {
            let w = 0.5 - 0.5 * wr;
            sum_re += w * x * re;
            sum_im -= w * x * im;
            (re, im) = (re * turn_re - im * turn_im, re * turn_im + im * turn_re);
            (wr, wi) = (wr * slow_re - wi * slow_im, wr * slow_im + wi * slow_re);
        }
        let scale = 4.0 / length as f64;
        // The phase in the middle of the window does not depend on how well `hz` was guessed.
        let phase = sum_im.atan2(sum_re) + 0.5 * step * length as f64;
        (scale * sum_re.hypot(sum_im), phase)
    }

    /// Window for single partials: long enough to tell neighbours apart.
    fn window(&self, hz: f64) -> usize {
        ((16.0 / hz).clamp(0.06, LONGEST_WINDOW) * self.rate) as usize
    }

    /// The first partial of a stiff string whose pitch is roughly `hz`.
    fn partials(&self, hz: f64) -> Option<f64> {
        // What was there before the stroke belongs to another note.
        let fresh = (self.since_attack as f64 + 2.0) * UPDATE_SECONDS * self.rate;
        let fresh = self.samples.len().min(fresh as usize);
        let length = self.window(hz).min(fresh * 6 / 10);
        let count = ((0.36 * self.rate / hz) as usize).clamp(1, PARTIALS);
        let far = length.min(fresh - length);
        let between = |k: f64| self.tone(hz * k, length, 0).0;
        let noise = 0.5 * (between(count as f64 + 0.5) + between(0.5));
        // Points of a straight line: f(k)/k over k² - 1, with a weight.
        let mut points = [(0.0, 0.0, 0.0); PARTIALS];
        let mut found = 0;
        let mut guess = hz;
        for k in 1..=count {
            let k = k as f64;
            let mut f = guess * k;
            let (level, now) = self.tone(f, length, 0);
            if level < 4.0 * noise {
                continue;
            }
            // From a short distance in time to a long one: each step is exact enough to tell
            // how many whole turns the next one contains.
            let mut used = 0;
            for ago in [far / 16, far / 4, far] {
                if ago == 0 {
                    continue;
                }
                let (_, then) = self.tone(f, length, ago);
                let expected = TAU * f * ago as f64 / self.rate;
                let extra = (now - then - expected + PI).rem_euclid(TAU) - PI;
                f += extra / TAU * self.rate / ago as f64;
                used = ago;
            }
            if used == 0 {
                return None;
            }
            // A single partial can be off for reasons that noise does not explain, such as
            // hum next to it, so none of them gets all the say.
            let hum = if near_mains(f, 2.0 * self.rate / length as f64) {
                0.2
            } else {
                0.0
            };
            let jitter = 0.01f64.hypot(noise / level).hypot(hum);
            let weight = (k * used as f64 / jitter).powi(2);
            points[found] = (k * k - 1.0, f / k, weight);
            found += 1;
            let (sum, w) = points[..found]
                .iter()
                .fold((0.0, 0.0), |(s, w), p| (s + p.1 * p.2, w + p.2));
            guess = sum / w;
        }
        let points = &mut points[..found];
        let (mut first, mut slope) = line(points, hz)?;
        // Something else that sounds at the same time pulls single partials away.
        for _ in 0..found.saturating_sub(2).min(3) {
            let off = |p: &(f64, f64, f64)| {
                let cents = 1200.0 * (p.1 / (first + slope * p.0)).log2().abs();
                if p.2 > 0.0 { cents } else { 0.0 }
            };
            let Some(worst) = points.iter_mut().max_by(|a, b| off(a).total_cmp(&off(b))) else {
                break;
            };
            if off(worst) < STRAY_CENTS {
                break;
            }
            worst.2 = 0.0;
            (first, slope) = line(points, hz)?;
        }
        Some(first)
    }

    fn show(&mut self, pitch: &Pitch) {
        let now = tuning::note(pitch.hz, self.a4_hz);
        self.recent = [now, self.recent[0], self.recent[1]];
        self.missing = 0;
        let same = |a: f64, b: f64| (a - b).abs() < 0.3;
        if self.recent.iter().all(|r| same(*r, now)) {
            // The middle one of three drops single outliers without adding much delay.
            let mut sorted = self.recent;
            sorted.sort_by(f64::total_cmp);
            let middle = sorted[1];
            let off = (middle - self.steady).abs();
            self.agreeing += 1;
            self.steady = if off < 0.3 {
                // Follows a turn of the peg quickly and rests when nothing moves.
                let speed = (0.12 + 6.0 * off).min(0.7);
                self.steady + (middle - self.steady) * speed
            } else {
                middle
            };
        } else {
            self.agreeing = 0;
            // A new note is only believed when it has been seen twice.
            if !same(self.recent[1], now) {
                if let Some(r) = &mut self.reading {
                    r.confidence *= 0.6;
                }
                return;
            }
            self.steady = 0.5 * (now + self.recent[1]);
        }
        let shown = self.steady;
        self.last = shown;
        let nearest = || {
            let distance = |i: &usize| (self.strings[*i] as f64 - shown).abs();
            (0..self.strings.len()).min_by(|a, b| distance(a).total_cmp(&distance(b)))
        };
        let string = self.only.or_else(nearest);
        let note = match string {
            Some(i) => self.strings[i],
            None => shown.round().clamp(0.0, 127.0) as u8,
        };
        let distance = shown - note as f64;
        let mut confidence = ((pitch.clarity - 0.6) / 0.3).clamp(0.0, 1.0);
        confidence *= (0.6 + 0.2 * self.agreeing as f64).min(1.0);
        // Far from every string it is probably a chord or a fretted note.
        if string.is_some() && self.only.is_none() && distance.abs() > 4.5 {
            confidence *= 0.3;
        }
        self.reading = Some(Reading {
            hz: tuning::hz(shown, self.a4_hz),
            note,
            string,
            cents: (100.0 * distance) as f32,
            confidence: confidence as f32,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::db_to_gain;
    use crate::model::{Pickup, PickupPosition, PickupType};
    use crate::synth::{Noise, Note, midi_hz, play};

    /// Before the string is plucked there is hum and noise only.
    const LEAD_IN: f64 = 0.6;

    #[derive(Clone, Copy)]
    struct Room {
        name: &'static str,
        /// White noise and hum in dB below the peak of the note.
        noise_db: f64,
        hum_db: f64,
        mains: f64,
    }

    const fn room(name: &'static str, noise_db: f64, hum_db: f64, mains: f64) -> Room {
        Room {
            name,
            noise_db,
            hum_db,
            mains,
        }
    }

    const ROOMS: [Room; 3] = [
        room("quiet", -90.0, -90.0, 50.0),
        room("hiss and 50 Hz", -45.0, -40.0, 50.0),
        room("hiss and 60 Hz", -45.0, -40.0, 60.0),
    ];

    fn plucked(hz: f64, pickup: Pickup, room: Room, rate: f64) -> Vec<f32> {
        let mut x = play(&[Note::new(LEAD_IN, hz, 3.0)], pickup, LEAD_IN + 2.5, rate);
        let peak = x.iter().fold(0f32, |p, v| p.max(v.abs())) as f64;
        let noise = peak * db_to_gain(room.noise_db);
        let hum = peak * db_to_gain(room.hum_db);
        let mut random = Noise::new(77);
        for (n, x) in x.iter_mut().enumerate() {
            let t = TAU * room.mains * n as f64 / rate;
            let buzz = [(1.0, 1.0), (2.0, 0.4), (3.0, 0.5), (5.0, 0.3)];
            let buzz: f64 = buzz.iter().map(|(k, a)| a * (k * t).sin()).sum();
            *x += (noise * random.sample() + hum * buzz) as f32;
        }
        x
    }

    /// Every new reading with its time after the pluck.
    fn listen(x: &[f32], rate: f64, tuner: &mut Tuner) -> Vec<(f64, Reading)> {
        let mut readings = Vec::new();
        for (i, block) in x.chunks(441).enumerate() {
            if tuner.push(block)
                && let Some(r) = tuner.reading()
            {
                let t = (i * 441 + block.len()) as f64 / rate - LEAD_IN;
                readings.push((t, r));
            }
        }
        readings
    }

    /// Largest error and largest movement in cents, latest first reading, earliest last one.
    fn all_notes(pickup: Pickup, room: Room) -> [f64; 4] {
        let mut hand = Noise::new(3);
        let (mut worst, mut movement, mut slowest, mut shortest) = (0f64, 0f64, 0f64, f64::MAX);
        // 30 Hz to E6, each note a little out of tune.
        for midi in 23..=88 {
            let hz = midi_hz(midi as f64 + 0.45 * hand.sample());
            let rate = [44_100.0, 48_000.0, 96_000.0][midi % 3];
            let x = plucked(hz, pickup, room, rate);
            let sure: Vec<(f64, f64)> = listen(&x, rate, &mut Tuner::new(rate))
                .iter()
                .filter(|(_, r)| r.confidence > 0.5)
                .map(|(t, r)| (*t, 1200.0 * (r.hz / hz).log2()))
                .collect();
            let (mut low, mut high) = (f64::MAX, f64::MIN);
            for (t, cents) in &sure {
                // No wrong octave at any time.
                assert!(
                    cents.abs() < 20.0,
                    "{hz:.2} Hz, {}: {cents} at {t}",
                    room.name
                );
                if *t > 0.6 {
                    (low, high) = (low.min(*cents), high.max(*cents));
                    worst = worst.max(cents.abs());
                }
            }
            movement = movement.max(high - low);
            slowest = slowest.max(sure.first().unwrap().0);
            shortest = shortest.min(sure.last().unwrap().0);
        }
        [worst, movement, slowest, shortest]
    }

    #[test]
    fn every_note_is_within_a_cent() {
        std::thread::scope(|scope| {
            for (kind, position) in [
                (PickupType::SingleCoil, PickupPosition::Neck),
                (PickupType::SingleCoil, PickupPosition::Bridge),
                (PickupType::Humbucker, PickupPosition::Neck),
                (PickupType::Humbucker, PickupPosition::Bridge),
            ] {
                scope.spawn(move || {
                    let pickup = Pickup::new(kind, position);
                    for room in ROOMS {
                        let [error, movement, first, last] = all_notes(pickup, room);
                        println!(
                            "{:<15} {:<19} error {error:.2} cents, movement {movement:.2}, \
                             first after {first:.2} s, at least until {last:.2} s",
                            room.name,
                            pickup.id()
                        );
                        assert!(error < 1.0 && movement < 1.0);
                        assert!(first < 0.35 && last > 0.75);
                    }
                });
            }
        });
    }

    #[test]
    fn strings_are_told_apart() {
        let rate = 48_000.0;
        let pickup = Pickup::new(PickupType::Humbucker, PickupPosition::Bridge);
        // Standard, drop C and a 7-string with a low A.
        for strings in [
            &[40u8, 45, 50, 55, 59, 64][..],
            &[36, 43, 48, 53, 57, 62],
            &[33, 40, 45, 50, 55, 59, 64],
        ] {
            let mut tuner = Tuner::new(rate);
            tuner.set_target(strings, None, 440.0);
            // One after the other, each struck while the one before still rings.
            let notes: Vec<Note> = strings
                .iter()
                .enumerate()
                .map(|(i, m)| Note::new(LEAD_IN + i as f64, midi_hz(*m as f64 - 0.2), 1.1))
                .collect();
            let x = play(&notes, pickup, LEAD_IN + strings.len() as f64, rate);
            let all = listen(&x, rate, &mut tuner);
            for (i, midi) in strings.iter().enumerate() {
                let from = i as f64 + 0.6;
                let shown: Vec<&Reading> = all
                    .iter()
                    .filter(|(t, r)| (from..from + 0.35).contains(t) && r.confidence > 0.5)
                    .map(|(_, r)| r)
                    .collect();
                assert!(shown.len() >= 5, "string {i}: {}", shown.len());
                for r in shown {
                    assert_eq!((r.string, r.note), (Some(i), *midi));
                    assert!((r.cents + 20.0).abs() < 1.5, "string {i}: {}", r.cents);
                }
            }
        }
    }

    #[test]
    fn a_pinned_string_is_measured_from_far_away() {
        // The low E on its way down to C is nearer to nothing else, but D is nearer to E.
        let rate = 48_000.0;
        let x = plucked(midi_hz(40.0), Pickup::default(), ROOMS[1], rate);
        let mut tuner = Tuner::new(rate);
        tuner.set_target(&[36, 43, 48, 53, 57, 62], Some(0), 440.0);
        let (_, r) = *listen(&x, rate, &mut tuner).last().unwrap();
        assert_eq!((r.string, r.note), (Some(0), 36));
        assert!((r.cents - 400.0).abs() < 1.0);
        // Another concert pitch moves the target.
        tuner = Tuner::new(rate);
        tuner.set_target(&[], None, 432.0);
        let (_, r) = *listen(&x, rate, &mut tuner).last().unwrap();
        assert_eq!((r.string, r.note), (None, 40));
        assert!((r.cents - 31.77).abs() < 1.0, "{}", r.cents);
    }

    #[test]
    fn the_display_follows_the_peg_and_goes_dark() {
        let rate = 48_000.0;
        let pickup = Pickup::new(PickupType::Humbucker, PickupPosition::Neck);
        let mut note = Note::new(LEAD_IN, midi_hz(45.0), 2.0);
        note.bend_from = -0.5;
        let mut x = play(&[note], pickup, LEAD_IN + 2.0, rate);
        x.extend([0.0; 48_000]);
        let mut tuner = Tuner::new(rate);
        let all = listen(&x, rate, &mut tuner);
        let at = |t: f64| all.iter().find(|r| r.0 > t).unwrap().1.cents;
        assert!(at(1.2).abs() < 1.0, "{}", at(1.2));
        assert!(all.iter().all(|(_, r)| r.note == 45 && r.cents < 3.0));
        assert_eq!(tuner.reading(), None);
        // While a note sounds there are at least ten updates in every second.
        let updates = all.iter().filter(|r| (0.5..1.5).contains(&r.0)).count();
        assert!(updates >= 10, "{updates}");
    }

    #[test]
    fn hum_and_noise_are_not_notes() {
        for room in ROOMS {
            let x = plucked(110.0, Pickup::default(), room, 48_000.0);
            let mut tuner = Tuner::new(48_000.0);
            for block in x[..(0.58 * 48_000.0) as usize].chunks(480) {
                tuner.push(block);
                assert_eq!(tuner.reading(), None, "{}", room.name);
            }
        }
        let mut tuner = Tuner::new(48_000.0);
        tuner.push(&[f32::NAN; 48_000]);
        assert_eq!(tuner.reading(), None);
    }

    #[test]
    fn block_size_changes_nothing() {
        let x = plucked(82.0, Pickup::default(), ROOMS[1], 44_100.0);
        let read = |size: usize| {
            let mut tuner = Tuner::new(44_100.0);
            x.chunks(size).for_each(|b| {
                tuner.push(b);
            });
            tuner.reading()
        };
        assert_eq!(read(1), read(997));
        assert!(read(64).is_some());
    }
}
