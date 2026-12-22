//! Holds a note for as long as the string is held down.
//!
//! On a guitar this is done by a magnet that is fed with the string's own signal and keeps the
//! string moving. No software can move a string, so this follows the partials of the note that
//! is played and adds what each of them has lost since the attack. The string itself is always
//! heard, without delay, and pitch and phase of the added sound come from it: bends, slides
//! and vibrato carry over.
//!
//! In the harmonic mode one overtone takes the energy over from the fundamental, as it does
//! when the driver on a guitar is wired the other way round.
//!
//! It works on one note at a time. Chords have no common pitch and pass through unchanged.

use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::smooth::CONTROL_BLOCK;
use crate::dsp::{db_to_gain, one_pole_coeff};
use crate::model::SustainMode;
use std::f64::consts::TAU;

const PARTIALS: usize = 24;
/// Partials that decide whether the string still sounds and what its pitch is.
const LEADING: usize = 6;
/// Places between the partials, in units of the pitch. What is heard there is noise.
const GAPS: [f64; 2] = [1.5, 2.5];
const TOP_HZ: f64 = 7000.0;

/// The low D of a guitar in drop D, less a little.
const LOWEST_HZ: f64 = 70.0;
/// The highest fret with a bend on top.
const HIGHEST_HZ: f64 = 1600.0;
/// The pitch is looked for in a signal thinned out to about this rate.
const COARSE_RATE: f64 = 12_000.0;
const COARSE_SIZE: usize = 1024;
const DETECT_SECONDS: f64 = 0.010;
/// Similarity of one period to the next from which something counts as one note.
const CLEAR: f64 = 0.90;

/// Width of the filters that follow each partial: wide enough for vibrato, narrow enough to
/// keep the neighbours out.
fn follow_hz(hz: f64) -> f64 {
    (hz / 10.0).clamp(16.0, 50.0)
}
/// Speed at which the pitch follows, relative to that width. More would swing, as the filters
/// lag behind.
const PITCH_SPEED: f64 = 1.3;
/// Speed at which each partial finds its own place. Stiff strings have sharp overtones.
const STRETCH_SPEED: f64 = 6.0;
/// From the attack to the moment at which the note is taken over.
const WAIT_SECONDS: f64 = 0.10;
const LEARN_SECONDS: f64 = 0.06;
const HISTORY: usize = 128;
/// A string that has faded into the noise may still be held down. Nothing in the signal tells,
/// so the note goes on for this long unless the strings are touched.
const TRUST_SECONDS: f64 = 2.5;
/// Quieter than this, in volts, nobody is playing.
const SILENCE: f64 = 4e-4;

#[derive(Clone, Copy, Debug, Default)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    const ONE: Self = Self { re: 1.0, im: 0.0 };

    #[inline]
    fn times(self, o: Self) -> Self {
        Self {
            re: self.re * o.re - self.im * o.im,
            im: self.re * o.im + self.im * o.re,
        }
    }

    #[inline]
    fn size(self) -> f64 {
        self.re.hypot(self.im)
    }

    fn scaled(self, by: f64) -> Self {
        Self {
            re: self.re * by,
            im: self.im * by,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Waiting for one clear note.
    Listening,
    /// The filters settle on the note; nothing is added yet.
    Learning,
    Holding,
    /// The added sound fades. Afterwards the search starts again.
    Leaving,
}

/// Mixes a signal down so that one frequency of it stands still, and keeps what is near.
#[derive(Clone, Copy, Debug, Default)]
struct Follower {
    first: Complex,
    second: Complex,
}

impl Follower {
    #[inline]
    fn feed(&mut self, x: f64, at: Complex, coeff: f64) {
        self.first.re += (x * at.re - self.first.re) * coeff;
        self.first.im += (-x * at.im - self.first.im) * coeff;
        self.second.re += (self.first.re - self.second.re) * coeff;
        self.second.im += (self.first.im - self.second.im) * coeff;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Partial {
    /// Angle of its oscillator, and how far that turns per sample.
    angle: Complex,
    turn: Complex,
    /// Frequency as a multiple of the pitch.
    place: f64,
    follower: Follower,
    before: Complex,
    /// Level when the note was taken over.
    learned: f64,
    /// Direction of the string's own partial, kept when the partial is lost in noise.
    phase: Complex,
    /// What is added, and where that is going within this control block.
    added: Complex,
    step: Complex,
}

pub struct Sustainer {
    rate: f64,
    mode: SustainMode,
    amount: f64,
    state: State,
    /// Seconds in the current state and since the last attack.
    in_state: f64,
    since_attack: f64,
    hz: f64,
    partials: [Partial; PARTIALS],
    gaps: [Follower; GAPS.len()],
    gap_angles: [Complex; GAPS.len()],
    gap_turns: [Complex; GAPS.len()],
    follow: f64,
    noise: f64,
    fade: f64,
    leaving_seconds: f64,
    /// Strength of this note when it was taken over.
    whole: f64,
    /// Strength to which every held note grows, however softly it was picked.
    full: f64,
    /// Seconds since a note was held, and whether this one took over from it.
    since_held: f64,
    carried: bool,
    /// How long the string has been missing, after a sudden end and after fading away.
    gone: f64,
    lost: f64,

    power: f64,
    power_coeff: f64,
    /// Power of hum and hiss: what is there when nothing is played.
    floor: f64,
    powers: [f64; HISTORY],
    levels: [f64; HISTORY],
    at: usize,

    thin: usize,
    thin_count: usize,
    thin_filters: [Biquad; 2],
    coarse: [f32; COARSE_SIZE],
    coarse_at: usize,
    until_detect: f64,
    heard: Option<f64>,
    /// How many times in a row about the same pitch was heard.
    steady: u32,
}

impl Sustainer {
    pub fn new(mode: SustainMode, amount: f64, rate: f64) -> Self {
        let thin = (rate / COARSE_RATE).round().max(1.0) as usize;
        let low_pass = |q| Biquad::new(Coeffs::lowpass(0.36 * rate / thin as f64, q, rate));
        let mut new = Self {
            rate,
            mode,
            amount,
            state: State::Listening,
            in_state: 0.0,
            since_attack: 0.0,
            hz: 220.0,
            partials: Self::at_rest(),
            gaps: Default::default(),
            gap_angles: [Complex::ONE; GAPS.len()],
            gap_turns: [Complex::ONE; GAPS.len()],
            follow: 0.0,
            noise: 0.0,
            fade: 0.0,
            leaving_seconds: 0.03,
            whole: 0.0,
            full: 0.0,
            since_held: 1.0,
            carried: false,
            gone: 0.0,
            lost: 0.0,
            power: 0.0,
            power_coeff: one_pole_coeff(0.010, rate),
            floor: SILENCE * SILENCE,
            powers: [0.0; HISTORY],
            levels: [0.0; HISTORY],
            at: 0,
            thin,
            thin_count: 0,
            thin_filters: [low_pass(0.541), low_pass(1.307)],
            coarse: [0.0; COARSE_SIZE],
            coarse_at: 0,
            until_detect: 0.0,
            heard: None,
            steady: 0,
        };
        new.tune(220.0);
        new
    }

    /// `amount` goes from 0 to 10.
    pub fn set(&mut self, mode: SustainMode, amount: f64) {
        self.mode = mode;
        self.amount = amount;
    }

    /// True while a note is being held.
    pub fn is_holding(&self) -> bool {
        self.state == State::Holding
    }

    fn at_rest() -> [Partial; PARTIALS] {
        std::array::from_fn(|i| Partial {
            angle: Complex::ONE,
            place: (i + 1) as f64,
            ..Partial::default()
        })
    }

    fn tune(&mut self, hz: f64) {
        self.hz = hz.clamp(0.8 * LOWEST_HZ, 1.2 * HIGHEST_HZ);
        let turn = |times: f64| {
            let (im, re) = (TAU * self.hz * times / self.rate).sin_cos();
            Complex { re, im }
        };
        self.partials
            .iter_mut()
            .for_each(|p| p.turn = turn(p.place));
        for (i, gap) in GAPS.iter().enumerate() {
            self.gap_turns[i] = turn(*gap);
        }
        self.follow = one_pole_coeff(1.0 / (TAU * follow_hz(self.hz)), self.rate);
    }

    fn enter(&mut self, state: State) {
        self.state = state;
        self.in_state = 0.0;
    }

    fn leave(&mut self, seconds: f64) {
        self.leaving_seconds = seconds;
        self.enter(State::Leaving);
    }

    /// Adds to the signal of the guitar. Slices are at most one control block long.
    pub fn process(&mut self, buf: &mut [f64]) {
        let active = self.state != State::Listening;
        for x in buf {
            let input = *x;
            self.power += (input * input - self.power) * self.power_coeff;
            let thin = self.thin_filters.iter_mut().fold(input, |v, f| f.tick(v));
            self.thin_count += 1;
            if self.thin_count >= self.thin {
                self.thin_count = 0;
                self.coarse[self.coarse_at] = thin as f32;
                self.coarse_at = (self.coarse_at + 1) % COARSE_SIZE;
            }
            if !active {
                continue;
            }
            let mut sum = 0.0;
            for p in &mut self.partials {
                p.angle = p.angle.times(p.turn);
                p.follower.feed(input, p.angle, self.follow);
                p.added.re += p.step.re;
                p.added.im += p.step.im;
                sum += p.angle.re * p.added.re - p.angle.im * p.added.im;
            }
            for i in 0..GAPS.len() {
                self.gap_angles[i] = self.gap_angles[i].times(self.gap_turns[i]);
                self.gaps[i].feed(input, self.gap_angles[i], self.follow);
            }
            *x = input + sum;
        }
    }

    /// Call once per control block.
    pub fn control(&mut self) {
        let dt = CONTROL_BLOCK as f64 / self.rate;
        self.in_state += dt;
        self.since_attack += dt;
        self.since_held = if self.state == State::Holding {
            0.0
        } else {
            self.since_held + dt
        };
        // Rounding makes the angles grow or shrink by a hair.
        let round = |a: &mut Complex| *a = a.scaled(1.0 / a.size().max(1e-9));
        self.partials.iter_mut().for_each(|p| round(&mut p.angle));
        self.gap_angles.iter_mut().for_each(round);

        // Half of it is forgotten in twenty seconds, should the player turn down.
        self.full *= 1.0 - 0.035 * dt;

        self.at = (self.at + 1) % HISTORY;
        self.powers[self.at] = self.power;
        // Only noise is even and has no pitch.
        let (low, high) = self
            .earlier(0.085, dt)
            .fold((f64::MAX, 0.0f64), |(l, h), i| {
                (l.min(self.powers[i]), h.max(self.powers[i]))
            });
        if self.state == State::Listening && self.heard.is_none() && high < 2.0 * low {
            self.floor += (self.power - self.floor) * one_pole_coeff(0.2, 1.0 / dt);
        }
        self.floor = self.floor.min(high).max(1e-14);
        let quiet = (4.0 * self.floor).max(SILENCE * SILENCE);
        let lowest = self
            .earlier(0.03, dt)
            .fold(f64::MAX, |m, i| m.min(self.powers[i]));
        if self.power > quiet && self.power > 2.5 * lowest {
            self.since_attack = 0.0;
        }

        self.until_detect -= dt;
        if self.until_detect <= 0.0 {
            self.until_detect = DETECT_SECONDS;
            let heard = (self.power > quiet).then(|| self.detect()).flatten();
            self.steady = match (heard, self.heard) {
                (Some(a), Some(b)) if (a / b).log2().abs() < 0.05 => self.steady + 1,
                _ => 0,
            };
            self.heard = heard;
        }

        match self.state {
            State::Listening => {
                if self.since_attack > WAIT_SECONDS
                    && self.steady >= 3
                    && let Some(hz) = self.heard
                {
                    self.partials = Self::at_rest();
                    self.tune(hz);
                    self.gaps = Default::default();
                    self.levels = [0.0; HISTORY];
                    self.enter(State::Learning);
                }
            }
            State::Learning => {
                self.follow_string(dt);
                if self.since_attack < WAIT_SECONDS {
                    self.enter(State::Listening);
                } else if self.in_state > LEARN_SECONDS {
                    let mut power = 0.0;
                    for p in &mut self.partials {
                        p.learned = 2.0 * p.follower.second.size();
                        power += p.learned * p.learned;
                    }
                    self.whole = power.sqrt();
                    self.full = self.full.max(self.whole);
                    self.carried = self.since_held < 0.35;
                    self.fade = 1.0;
                    self.gone = 0.0;
                    self.lost = 0.0;
                    self.enter(State::Holding);
                }
            }
            State::Holding => {
                self.follow_string(dt);
                self.watch(dt);
            }
            State::Leaving => {
                let t = self.in_state / self.leaving_seconds;
                self.fade = 0.5 + 0.5 * (std::f64::consts::PI * t.min(1.0)).cos();
                if t >= 1.0 {
                    self.partials = Self::at_rest();
                    self.enter(State::Listening);
                    return;
                }
            }
        }
        self.aim();
    }

    /// Places in the history from now back to some time ago.
    fn earlier(&self, seconds: f64, dt: f64) -> impl Iterator<Item = usize> + use<> {
        let count = ((seconds / dt) as usize).clamp(1, HISTORY - 1);
        let at = self.at;
        (0..=count).map(move |i| (at + HISTORY - i) % HISTORY)
    }

    /// Reads the partials and corrects the pitch.
    fn follow_string(&mut self, dt: f64) {
        let noise = self
            .gaps
            .iter()
            .map(|g| g.second.size())
            .fold(0.0, f64::max);
        self.noise += (noise - self.noise) * one_pole_coeff(0.05, 1.0 / dt);
        let (mut error, mut weights, mut level) = (0.0, 0.0, 0.0);
        // How far each partial is from where it was looked for, in Hz.
        let mut off = [None; PARTIALS];
        for (i, p) in self.partials.iter_mut().enumerate() {
            let now = p.follower.second;
            let size = now.size();
            if size > 4.0 * self.noise && size > 1e-7 {
                p.phase = now.scaled(1.0 / size);
                let turned = now.times(Complex {
                    re: p.before.re,
                    im: -p.before.im,
                });
                let hz = turned.im.atan2(turned.re) / (TAU * dt);
                off[i] = Some(hz);
                if i < LEADING {
                    let weight = size * size * p.place;
                    error += weight * hz / p.place;
                    weights += weight;
                }
            }
            if i < LEADING {
                level += size * size;
            }
            p.before = now;
        }
        self.levels[self.at] = level;
        if weights > 0.0 && self.in_state > 0.02 {
            let error = error / weights;
            for (i, p) in self.partials.iter_mut().enumerate().skip(1) {
                if let Some(off) = off[i] {
                    let n = (i + 1) as f64;
                    let place =
                        p.place + (off / p.place - error) * p.place / self.hz * STRETCH_SPEED * dt;
                    p.place = place.clamp(n * 0.998, n * (1.0 + 2e-4 * n * n).min(1.04));
                }
            }
            let speed = PITCH_SPEED * follow_hz(self.hz);
            self.tune(self.hz + error * speed * dt);
        }
    }

    /// Notices that the note has ended or changed.
    fn watch(&mut self, dt: f64) {
        if self.since_attack == 0.0 {
            // Picked again.
            self.leave(0.03);
            return;
        }
        if let Some(hz) = self.heard
            && self.steady >= 1
            && (hz / self.hz).log2().abs() > 0.05
        {
            // Another fret without another stroke: the energy stays in the string.
            self.tune(hz);
            self.levels = [0.0; HISTORY];
            self.gone = 0.0;
            self.lost = 0.0;
            return;
        }
        let highest =
            |of: &[f64; HISTORY]| self.earlier(0.06, dt).fold(0.0f64, |m, i| m.max(of[i]));
        let noise = 6.0 * self.noise * self.noise;
        let level = self.levels[self.at];
        let before = highest(&self.levels);
        let silent = self.power - self.floor < 0.2 * (highest(&self.powers) - self.floor);
        if level < 0.2 * before && before > 4.0 * noise {
            self.gone += dt;
        } else if level > 0.5 * before {
            self.gone = 0.0;
        } else if self.gone > 0.0 {
            self.gone += dt;
        }
        // A finger has stopped the string, or has moved to a fret that was not recognised.
        if self.gone > 0.0 && (silent || self.gone > 0.08) {
            self.leave(0.05);
        } else if level > noise {
            self.lost = 0.0;
        } else {
            self.lost += dt;
            // What is left in this moment is noise, so that is known now, too.
            let settling = self.lost < 0.12;
            if settling {
                self.floor += (self.power - self.floor) * one_pole_coeff(0.03, 1.0 / dt);
            }
            let touched = !settling && self.power > 4.0 * self.floor;
            if touched {
                self.leave(0.06);
            } else if self.lost > TRUST_SECONDS {
                self.leave(1.0);
            }
        }
    }

    /// The overtone that takes over in the harmonic mode. Low notes go further up.
    fn overtone(&self) -> usize {
        ((1700.0 / self.hz) as usize).clamp(2, 5)
    }

    /// Decides what is added to each partial at the end of the next control block.
    fn aim(&mut self) {
        let per_sample = 1.0 / CONTROL_BLOCK as f64;
        let holding = matches!(self.state, State::Holding | State::Leaving);
        let since = if self.state == State::Holding {
            self.in_state
        } else {
            1e3
        };
        // More drive makes the overtone come sooner.
        let speed = 1.6 - 0.13 * self.amount;
        let bloom = 1.0 - (-(since / speed).powi(2)).exp();
        let onset = (since / 0.08).min(1.0);
        let whole = self.whole;
        let growth = (self.full / whole.max(1e-9)).clamp(1.0, 8.0);
        // A string that was already moving hard goes on so after a hammer-on or a slide.
        let rise = if self.carried {
            1.0 - (-since / 0.1).exp()
        } else {
            bloom
        };
        let gain = db_to_gain(1.5 * self.amount - 12.0) * growth.powf(rise);
        let overtone = self.overtone();
        let hz = self.hz;
        for (i, p) in self.partials.iter_mut().enumerate() {
            let n = i + 1;
            let natural = p.learned * gain;
            let harmonic = match n {
                n if n == overtone => 0.9 * whole * gain,
                n if n == 2 * overtone => 0.2 * whole * gain,
                _ => 0.04 * natural,
            };
            let goal = match self.mode {
                SustainMode::Natural => natural,
                SustainMode::Mix => {
                    natural + bloom * (0.7 * natural + 0.6 * harmonic - natural).max(-natural)
                }
                SustainMode::Harmonic => natural + bloom * (harmonic - natural),
            };
            let real = 2.0 * p.follower.second.size();
            // In the natural mode nothing is ever taken away from the string.
            let lowest = if self.mode == SustainMode::Natural {
                0.0
            } else {
                -real
            };
            let missing = if holding && hz * p.place < TOP_HZ {
                (goal - real).max(lowest) * onset * self.fade
            } else {
                0.0
            };
            let goal = p.phase.scaled(missing);
            p.step = Complex {
                re: (goal.re - p.added.re) * per_sample,
                im: (goal.im - p.added.im) * per_sample,
            };
        }
    }

    /// Pitch of the last few periods, or nothing if there is no single one. The method is the
    /// normalised square difference of McLeod and Wyvill, "A smarter way to find pitch" (2005).
    fn detect(&self) -> Option<f64> {
        let rate = self.rate / self.thin as f64;
        let longest = (rate / LOWEST_HZ) as usize + 2;
        let shortest = (rate / HIGHEST_HZ) as usize;
        let window = 2 * longest;
        let mut x = [0f32; COARSE_SIZE];
        let size = (window + longest).min(COARSE_SIZE);
        for (i, v) in x[..size].iter_mut().enumerate() {
            *v = self.coarse[(self.coarse_at + COARSE_SIZE - size + i) % COARSE_SIZE];
        }
        // The newest samples are at the end, so the window lies there and looks back.
        let now = &x[size - window..size];
        let own: f32 = now.iter().map(|v| v * v).sum();
        let mut scores = [0f32; COARSE_SIZE / 2];
        let longest = longest.min(size - window).min(scores.len() - 1);
        let mut other = own;
        for (lag, score) in scores.iter_mut().enumerate().take(longest + 1).skip(1) {
            let start = size - window - lag;
            other += x[start] * x[start] - x[start + window] * x[start + window];
            let then = &x[start..start + window];
            let product: f32 = now.iter().zip(then).map(|(a, b)| a * b).sum();
            *score = 2.0 * product / (own + other).max(1e-12);
        }
        // The first peak lies at no shift at all and does not count.
        let first = (1..longest).find(|i| scores[*i] < 0.0)?;
        let is_peak = |i: &usize| scores[*i] >= scores[i - 1] && scores[*i] > scores[i + 1];
        let peaks = || (first.max(shortest)..longest).filter(is_peak);
        let best = peaks().map(|i| scores[i]).fold(0.0, f32::max);
        if (best as f64) < CLEAR {
            return None;
        }
        let i = peaks().find(|i| scores[*i] > 0.93 * best)?;
        let (a, b, c) = (scores[i - 1] as f64, scores[i] as f64, scores[i + 1] as f64);
        let between = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-9);
        Some(rate / (i as f64 + between.clamp(-0.5, 0.5)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::spectrum::tone_level;
    use crate::model::Pickup;
    use crate::synth::{Noise, Note, Phrase, midi_hz, play};

    const RATE: f64 = 48_000.0;

    /// The guitar as an interface delivers it: with hiss 75 dB and hum 65 dB below a strum.
    fn guitar(notes: &[Note], seconds: f64) -> Vec<f64> {
        let mut hiss = Noise::new(5);
        play(notes, Pickup::default(), seconds, RATE)
            .into_iter()
            .enumerate()
            .map(|(i, x)| {
                let hum = 2.5e-4 * (TAU * 50.0 * i as f64 / RATE).sin();
                x as f64 + hum + 1.2e-4 * hiss.sample()
            })
            .collect()
    }

    fn sustained(x: &[f64], mode: SustainMode) -> Vec<f64> {
        let mut sustainer = Sustainer::new(mode, 8.0, RATE);
        let mut out = x.to_vec();
        for block in out.chunks_mut(CONTROL_BLOCK) {
            sustainer.control();
            sustainer.process(block);
        }
        out
    }

    fn db(x: &[f64], at: f64) -> f64 {
        let i = (at * RATE) as usize;
        let power = x[i..i + 4800].iter().map(|v| v * v).sum::<f64>() / 4800.0;
        10.0 * power.max(1e-14).log10()
    }

    fn part(x: &[f64], from: f64, to: f64) -> &[f64] {
        &x[(from * RATE) as usize..(to * RATE) as usize]
    }

    #[test]
    fn holds_a_note_until_the_finger_lets_go() {
        for midi in [38.0, 45.0, 52.0, 59.0, 66.0, 74.0, 81.0, 86.0] {
            // High strings fade fast; a stop has to be heard above the hiss.
            let seconds: f64 = if midi > 80.0 { 2.0 } else { 3.0 };
            let x = guitar(&[Note::new(0.1, midi_hz(midi), seconds)], seconds + 0.6);
            let y = sustained(&x, SustainMode::Natural);
            let start = db(&y, 0.25);
            let held = [0.3, 0.6, 0.97].map(|t| db(&y, t * seconds) - start);
            println!(
                "{midi}: played {:.1}, held {held:.1?}",
                db(&x, 0.97 * seconds) - start
            );
            assert!(held.iter().all(|h| h.abs() < 4.0), "{midi}: {held:.1?}");
            assert!(
                db(&y, seconds + 0.3) < start - 30.0,
                "{midi}: {:.1}",
                db(&y, seconds + 0.3) - start
            );
        }
    }

    #[test]
    fn the_attack_is_the_string_alone() {
        let x = guitar(&[Note::new(0.1, 220.0, 1.0)], 1.2);
        let y = sustained(&x, SustainMode::Harmonic);
        assert_eq!(x[..(0.2 * RATE) as usize], y[..(0.2 * RATE) as usize]);
    }

    #[test]
    fn an_overtone_takes_over() {
        let hz = midi_hz(67.0);
        let x = guitar(&[Note::new(0.1, hz, 4.0)], 4.0);
        for (mode, wanted) in [
            (SustainMode::Natural, -20.0..2.0),
            (SustainMode::Mix, -5.0..10.0),
            (SustainMode::Harmonic, 20.0..60.0),
        ] {
            let y = sustained(&x, mode);
            let late = part(&y, 2.8, 3.8);
            // 1700 Hz over 392 Hz: the fourth partial.
            let over = tone_level(late, 4.0 * hz, RATE) - tone_level(late, hz, RATE);
            println!("{mode:?}: overtone {over:.1} dB above the fundamental");
            assert!(wanted.contains(&over), "{mode:?}: {over:.1}");
        }
    }

    #[test]
    fn bends_and_vibrato_carry_over() {
        let note = Note {
            bend_from: -2.0,
            ..Note::new(0.1, 587.33, 4.0)
        };
        let y = sustained(&guitar(&[note], 4.0), SustainMode::Natural);
        let late = part(&y, 2.0, 3.9);
        let at = |hz| tone_level(late, hz, RATE);
        assert!(at(587.33) > at(583.0) + 20.0 && at(587.33) > at(592.0) + 20.0);

        // Vibrato has to stay as deep as it is played, also when the string is almost gone.
        let note = Note {
            vibrato: 0.4,
            ..Note::new(0.1, 587.33, 4.0)
        };
        let x = guitar(&[note], 4.0);
        let y = sustained(&x, SustainMode::Natural);
        let clean = play(&[Note { level: 1.0, ..note }], Pickup::default(), 4.0, RATE);
        let clean: Vec<f64> = clean.into_iter().map(f64::from).collect();
        let depth = |s: &[f64]| {
            let hz = pitches(part(s, 2.0, 3.0));
            1200.0
                * (hz.iter().copied().fold(0.0, f64::max)
                    / hz.iter().copied().fold(f64::MAX, f64::min))
                .log2()
        };
        let (played, held) = (depth(&clean), depth(&y));
        println!("vibrato {played:.0} cents played, {held:.0} held");
        assert!((0.75..1.25).contains(&(held / played)));
    }

    /// Pitch every 10 ms, from the zero crossings of the low-passed signal.
    fn pitches(x: &[f64]) -> Vec<f64> {
        let mut low = [Biquad::new(Coeffs::lowpass(700.0, 0.7, RATE)); 3];
        let x: Vec<f64> = x
            .iter()
            .map(|v| low.iter_mut().fold(*v, |v, f| f.tick(v)))
            .collect();
        let crossings: Vec<f64> = (1..x.len())
            .filter(|&i| x[i - 1] <= 0.0 && x[i] > 0.0)
            .map(|i| i as f64 - x[i] / (x[i] - x[i - 1]))
            .collect();
        let steps = crossings.windows(9).skip(20).step_by(6);
        steps.map(|w| 8.0 * RATE / (w[8] - w[0])).collect()
    }

    #[test]
    fn another_fret_without_a_stroke_keeps_its_strength() {
        // A hammer-on: the first note stops, the second one starts softly.
        let first = Note::new(0.1, 440.0, 1.5);
        let second = Note {
            level: 0.12,
            ..Note::new(1.605, 493.88, 2.0)
        };
        let y = sustained(&guitar(&[first, second], 3.6), SustainMode::Natural);
        let start = db(&y, 0.25);
        let after = db(&y, 2.1) - start;
        let late = part(&y, 2.0, 3.0);
        println!("after the hammer-on {after:.1} dB");
        assert!(after > -8.0);
        assert!(tone_level(late, 493.88, RATE) > tone_level(late, 440.0, RATE) + 30.0);
    }

    #[test]
    fn chords_and_palm_mutes_pass_unchanged() {
        for phrase in [Phrase::Arpeggio, Phrase::Riff] {
            let (notes, seconds) = phrase.notes(40.0);
            let x = guitar(&notes, seconds);
            let y = sustained(&x, SustainMode::Natural);
            let added: Vec<f64> = x.iter().zip(&y).map(|(a, b)| b - a).collect();
            let power = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>();
            let share = 10.0 * (power(&added) / power(&x)).max(1e-12).log10();
            println!("{phrase:?}: added {share:.1} dB");
            assert!(share < -12.0, "{phrase:?}: {share:.1}");
        }
    }

    #[test]
    fn a_faded_string_is_trusted_until_somebody_touches_it() {
        use crate::model::{PickupPosition, PickupType};
        let note = Note {
            vibrato: 0.3,
            ..Note::new(0.1, 587.33, 8.0)
        };
        for kind in [PickupType::SingleCoil, PickupType::HumbuckerHot] {
            let mut hiss = Noise::new(3);
            let pickup = Pickup::new(kind, PickupPosition::Bridge);
            let x: Vec<f64> = play(&[note], pickup, 7.0, RATE)
                .into_iter()
                .enumerate()
                .map(|(i, x)| {
                    // At 6.5 s a hand comes down on the strings.
                    let t = i as f64 / RATE - 6.5;
                    let hand = if t > 0.0 {
                        2e-3 * (-t / 0.03).exp()
                    } else {
                        0.0
                    };
                    x as f64 + (1.2e-4 + hand) * hiss.sample()
                })
                .collect();
            let y = sustained(&x, SustainMode::Natural);
            let start = db(&y, 0.3);
            println!("{kind:?}: {:.1} dB left of the string", db(&x, 6.3) - start);
            assert!((db(&y, 6.3) - start).abs() < 1.0);
            assert!(db(&y, 6.7) < start - 50.0);
        }
    }

    #[test]
    fn silence_stays_silent() {
        let x = guitar(&[], 2.0);
        assert_eq!(x, sustained(&x, SustainMode::Mix));
        let mut s = Sustainer::new(SustainMode::Natural, 10.0, RATE);
        let mut zeros = [0.0; CONTROL_BLOCK];
        for _ in 0..3000 {
            s.control();
            s.process(&mut zeros);
        }
        assert_eq!(zeros, [0.0; CONTROL_BLOCK]);
    }

    #[test]
    fn nothing_clicks() {
        // The added sound never jumps, whatever is played.
        let (notes, seconds) = Phrase::Lead.notes(40.0);
        let x = guitar(&notes, seconds);
        for mode in [SustainMode::Natural, SustainMode::Harmonic] {
            let y = sustained(&x, mode);
            let added: Vec<f64> = x.iter().zip(&y).map(|(a, b)| b - a).collect();
            let peak = added.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            // The partials end at 7 kHz; only a corner in the wave reaches this high.
            let mut high = [Biquad::new(Coeffs::highpass(14_000.0, 0.7, RATE)); 4];
            let click = added
                .iter()
                .map(|v| high.iter_mut().fold(*v, |v, f| f.tick(v)).abs())
                .fold(0.0, f64::max);
            println!(
                "{mode:?}: peak {peak:.3}, clicks {:.0} dB",
                20.0 * (click / peak).log10()
            );
            assert!(peak > 0.02 && click < 0.0018 * peak, "{click} of {peak}");
        }
    }
}
