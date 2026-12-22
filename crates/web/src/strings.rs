//! Six strings that can be plucked while they sound.
//!
//! The model is the one of [`ampwright_engine::synth`], a sum of partials, but it runs in real
//! time and it keeps the movement of the string itself and not only what the pickup senses.
//! So the page can draw the very string that is heard: where it is plucked decides which
//! partials it has, and a string that is held down vibrates only between finger and bridge.
//!
//! The strings also answer to a sound from outside. A real guitar at the input sets those in
//! motion that share its notes, as in a room with a piano whose pedal is down.

use ampwright_engine::dsp::db_to_gain;
use ampwright_engine::model::Pickup;
use ampwright_engine::pickup::{resonance, strum_volts};
use ampwright_engine::synth::{Noise, SCALE_MM, STRINGS, sensed};
use std::f64::consts::{PI, TAU};

pub const COUNT: usize = STRINGS.len();
/// Partials of every string that the page draws.
pub const DRAWN: usize = 16;
/// Values per string in [`StringBank::view`]: the partials and the part that vibrates.
pub const VIEW: usize = DRAWN + 1;

/// Pitch changes and damping are applied in steps of this many samples.
const STEP: usize = 64;
/// Nothing useful is left above this frequency.
const TOP_HZ: f64 = 12_000.0;
/// Above this the softness of the pick takes over.
const PICK_HZ: f64 = 3200.0;
const PALM_HZ: f64 = 1100.0;
/// A pick stops a string within this many steps before it lets go of it.
const CHOKE: usize = 2;
/// How fast it does that, per second.
const PICK: f64 = 2600.0;
/// A finger on a string, per second.
const FINGER: f64 = 80.0;
/// Below this, relative to a hard pluck, a string rests.
const REST: f32 = 2e-6;
/// Partials that answer to sound from outside.
const ANSWERING: usize = 24;

/// One stroke of a pick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pluck {
    /// Where on the whole string, from the bridge (0) to the nut (1).
    pub place: f64,
    /// 1 is one string of a hard strum.
    pub level: f64,
    /// Semitones above the open string.
    pub fret: f64,
    pub palm_mute: bool,
    /// Semitones away from the note at the start; the bend arrives after a fifth of a second.
    pub bend_from: f64,
    /// Depth in semitones.
    pub vibrato: f64,
}

impl Default for Pluck {
    fn default() -> Self {
        Self {
            place: 0.17,
            level: 1.0,
            fret: 0.0,
            palm_mute: false,
            bend_from: 0.0,
            vibrato: 0.0,
        }
    }
}

struct PluckedString {
    open_hz: f64,
    open_stiffness: f64,
    stroke: Pluck,
    /// Seconds since the stroke.
    age: f64,
    next: Option<Pluck>,
    /// Steps until the pick lets go.
    choke: usize,
    finger: bool,
    // One entry per partial. The movement is `re`, turned by `turn` in every sample.
    re: Vec<f32>,
    im: Vec<f32>,
    turn_re: Vec<f32>,
    turn_im: Vec<f32>,
    /// What the pickup makes of the partial.
    weight: Vec<f32>,
    hz: Vec<f64>,
    decay: Vec<f64>,
    /// Partials that still sound.
    alive: usize,
}

fn semitones(n: f64) -> f64 {
    2f64.powf(n / 12.0)
}

impl PluckedString {
    fn new(open_hz: f64, open_stiffness: f64) -> Self {
        // Enough for the open string, which has the most partials.
        let room = (TOP_HZ / open_hz) as usize + 1;
        Self {
            open_hz,
            open_stiffness,
            stroke: Pluck::default(),
            age: 0.0,
            next: None,
            choke: 0,
            finger: false,
            re: Vec::with_capacity(room),
            im: Vec::with_capacity(room),
            turn_re: Vec::with_capacity(room),
            turn_im: Vec::with_capacity(room),
            weight: Vec::with_capacity(room),
            hz: Vec::with_capacity(room),
            decay: Vec::with_capacity(room),
            alive: 0,
        }
    }

    /// The part of the string between finger and bridge.
    fn part(&self) -> f64 {
        1.0 / semitones(self.stroke.fret.max(0.0))
    }

    /// Lays out the partials for the note of a stroke. All of them are at rest afterwards.
    fn lay_out(&mut self, stroke: Pluck, pickup: Pickup, gain: f64, rate: f64) {
        self.stroke = stroke;
        self.age = 0.0;
        self.finger = false;
        let ratio = semitones(stroke.fret);
        let hz = self.open_hz * ratio;
        let shorter = ratio.max(1.0);
        let length = SCALE_MM / shorter;
        let stiffness = self.open_stiffness * shorter * shorter;
        let coil = resonance(pickup.kind);
        let top = TOP_HZ.min(0.45 * rate);
        for list in [&mut self.re, &mut self.im, &mut self.weight] {
            list.clear();
        }
        self.hz.clear();
        self.decay.clear();
        for n in 1..=self.re.capacity() {
            let n = n as f64;
            let partial = n * hz * ((1.0 + stiffness * n * n) / (1.0 + stiffness)).sqrt();
            // A bend may go up by a few semitones after this.
            if partial * 1.2 > top {
                break;
            }
            let x = (partial / coil.freq_hz).powi(2);
            let electric = 1.0 / ((1.0 - x).powi(2) + x / (coil.q * coil.q)).sqrt();
            // The pickup senses speed, which grows with the number of the partial.
            self.weight
                .push((gain * n * sensed(pickup, n, length) * electric) as f32);
            self.hz.push(partial);
            let khz = partial / 1000.0;
            self.decay.push(if stroke.palm_mute {
                14.0 + 10.0 * khz
            } else {
                0.75 * (hz / 110.0).sqrt() + 0.35 * khz * khz
            });
        }
        let count = self.hz.len();
        self.re.resize(count, 0.0);
        self.im.resize(count, 0.0);
        self.turn_re.resize(count, 0.0);
        self.turn_im.resize(count, 0.0);
        self.alive = count;
    }

    /// Lets go of a string that was pulled aside at one place.
    fn let_go(&mut self, hand: &mut Noise) {
        let s = self.stroke;
        let place = (s.place / self.part()).clamp(0.02, 0.98);
        let soft = if s.palm_mute { PALM_HZ } else { PICK_HZ };
        for (i, hz) in self.hz.iter().enumerate() {
            let n = (i + 1) as f64;
            let level =
                s.level * (n * PI * place).sin() / (n * n) / (1.0 + (hz / soft).powi(2)).sqrt();
            // It starts from rest, but no hand lets go in quite the same way twice.
            self.re[i] = (level * (1.0 + 0.12 * hand.sample())) as f32;
            self.im[i] = 0.0;
        }
    }

    /// Sets pitch and damping for the next step.
    fn tune(&mut self, rate: f64) {
        let s = self.stroke;
        let arriving = (1.0 - self.age / 0.2).max(0.0);
        let shake = ((self.age - 0.25) / 0.3).clamp(0.0, 1.0) * (TAU * 5.4 * self.age).sin();
        let bend = semitones(s.bend_from * arriving + s.vibrato * shake);
        let finger = match (self.choke, self.finger) {
            (1.., _) => PICK,
            (0, true) => FINGER,
            (0, false) => 0.0,
        };
        for i in 0..self.alive {
            let shrink = (-(self.decay[i] + finger) / rate).exp();
            let (sin, cos) = (TAU * self.hz[i] * bend / rate).sin_cos();
            self.turn_re[i] = (shrink * cos) as f32;
            self.turn_im[i] = (shrink * sin) as f32;
        }
    }

    fn moves(&self) -> bool {
        self.stroke.bend_from != 0.0 && self.age < 0.25 || self.stroke.vibrato != 0.0
    }

    /// Forgets partials that have died away. The high ones go first.
    fn prune(&mut self) {
        while self.alive > 0
            && self.re[self.alive - 1].abs() + self.im[self.alive - 1].abs()
                < REST / (self.alive * self.alive) as f32
        {
            self.alive -= 1;
        }
    }

    /// Adds what the pickup senses.
    fn sound(&mut self, out: &mut [f32]) {
        let n = self.alive;
        let (re, im) = (&mut self.re[..n], &mut self.im[..n]);
        let (tr, ti) = (&self.turn_re[..n], &self.turn_im[..n]);
        let weight = &self.weight[..n];
        for x in out {
            // Four sums side by side, which is what the processor can add at once.
            let mut sums = [0f32; 4];
            let split = n / 4 * 4;
            for i in (0..split).step_by(4) {
                for (lane, sum) in sums.iter_mut().enumerate() {
                    let k = i + lane;
                    *sum += im[k] * weight[k];
                    let r = re[k] * tr[k] - im[k] * ti[k];
                    im[k] = re[k] * ti[k] + im[k] * tr[k];
                    re[k] = r;
                }
            }
            for k in split..n {
                sums[0] += im[k] * weight[k];
                let r = re[k] * tr[k] - im[k] * ti[k];
                im[k] = re[k] * ti[k] + im[k] * tr[k];
                re[k] = r;
            }
            *x += sums.iter().sum::<f32>();
        }
    }

    /// Moves with a sound from outside, unheard.
    fn answer(&mut self, input: &[f32], force: f32) {
        let n = self.alive.min(ANSWERING);
        for x in input {
            let push = x * force;
            for i in 0..n {
                let im = self.im[i] + push / (i + 1) as f32;
                let r = self.re[i] * self.turn_re[i] - im * self.turn_im[i];
                self.im[i] = self.re[i] * self.turn_im[i] + im * self.turn_re[i];
                self.re[i] = r;
            }
        }
    }
}

pub struct StringBank {
    strings: [PluckedString; COUNT],
    pickup: Pickup,
    gain: f64,
    rate: f64,
    hand: Noise,
    phase: usize,
    answering: bool,
}

/// Peak that a hard strum of the open E chord reaches with a gain of 1. Takes as long as
/// playing a quarter of a second, so the page gets it from the data file.
pub fn strum_peak(pickup: Pickup) -> f64 {
    const RATE: f64 = 48_000.0;
    let mut bank = StringBank::new(RATE);
    bank.set_pickup(pickup, 1.0);
    let mut out = vec![0f32; (0.25 * RATE) as usize];
    let gap = (0.007 * RATE) as usize;
    for (i, fret) in [0.0, 2.0, 2.0, 1.0, 0.0, 0.0].into_iter().enumerate() {
        bank.pluck(
            i,
            Pluck {
                fret,
                ..Pluck::default()
            },
        );
        bank.process(&mut out[i * gap..(i + 1) * gap]);
    }
    bank.process(&mut out[COUNT * gap..]);
    out.iter().fold(1e-9, |p, x| p.max(x.abs() as f64))
}

/// The gain with which a hard strum brings as many volts as this pickup usually does.
pub fn gain_for(pickup: Pickup) -> f64 {
    strum_volts(pickup) / strum_peak(pickup)
}

impl StringBank {
    pub fn new(rate: f64) -> Self {
        Self {
            strings: STRINGS.map(|(hz, stiffness)| PluckedString::new(hz, stiffness)),
            pickup: Pickup::default(),
            gain: 1.0,
            rate,
            hand: Noise::new(20_250_101),
            phase: 0,
            answering: false,
        }
    }

    /// Notes that already sound keep the pickup they were played with.
    pub fn set_pickup(&mut self, pickup: Pickup, gain: f64) {
        self.pickup = pickup;
        self.gain = gain;
    }

    pub fn open_hz(&self, string: usize) -> f64 {
        self.strings[string].open_hz
    }

    pub fn pluck(&mut self, string: usize, stroke: Pluck) {
        let Some(s) = self.strings.get_mut(string) else {
            return;
        };
        if self.answering {
            return;
        }
        s.next = Some(stroke);
    }

    /// Puts a finger on a string.
    pub fn stop(&mut self, string: usize) {
        if let Some(s) = self.strings.get_mut(string) {
            s.finger = true;
            s.next = None;
            s.choke = 0;
        }
    }

    pub fn is_silent(&self) -> bool {
        self.strings
            .iter()
            .all(|s| s.alive == 0 && s.next.is_none())
    }

    /// Lets the strings answer to the sound from outside instead of being plucked.
    pub fn set_answering(&mut self, answering: bool) {
        if answering == self.answering {
            return;
        }
        self.answering = answering;
        for s in &mut self.strings {
            s.next = None;
            s.lay_out(Pluck::default(), self.pickup, self.gain, self.rate);
            s.tune(self.rate);
        }
    }

    /// Adds the sound of all strings to `out`, in volts.
    pub fn process(&mut self, out: &mut [f32]) {
        self.each_step(out.len(), |s, range| {
            if s.alive > 0 {
                s.sound(&mut out[range]);
            }
        });
    }

    /// Moves the strings with a sound from outside.
    pub fn listen(&mut self, input: &[f32]) {
        self.each_step(input.len(), |s, range| {
            // As far as a pluck of the same strength would.
            s.answer(&input[range], 0.004);
        });
    }

    fn each_step(
        &mut self,
        length: usize,
        mut run: impl FnMut(&mut PluckedString, std::ops::Range<usize>),
    ) {
        let mut done = 0;
        while done < length {
            let n = (STEP - self.phase).min(length - done);
            for s in &mut self.strings {
                if self.phase == 0 {
                    Self::control(s, self.pickup, self.gain, self.rate, &mut self.hand);
                }
                run(s, done..done + n);
                s.age += n as f64 / self.rate;
            }
            self.phase = (self.phase + n) % STEP;
            done += n;
        }
        if !self.answering {
            for s in &mut self.strings {
                s.prune();
            }
        }
    }

    fn control(s: &mut PluckedString, pickup: Pickup, gain: f64, rate: f64, hand: &mut Noise) {
        if s.next.is_some() && s.choke == 0 && s.alive > 0 {
            s.choke = CHOKE;
            s.tune(rate);
            return;
        }
        s.choke = s.choke.saturating_sub(1);
        if s.choke > 0 {
            return;
        }
        if let Some(stroke) = s.next.take() {
            s.lay_out(stroke, pickup, gain, rate);
            s.let_go(hand);
            s.tune(rate);
        } else if s.alive > 0 && (s.finger || s.moves()) {
            s.tune(rate);
        }
    }

    /// For the drawing: how far each partial of each string swings, and which part of the
    /// string vibrates. 1 is the first partial of a hard pluck in the middle.
    pub fn view(&self, out: &mut [f32; COUNT * VIEW]) {
        for (s, out) in self.strings.iter().zip(out.as_chunks_mut::<VIEW>().0) {
            for (i, v) in out[..DRAWN].iter_mut().enumerate() {
                *v = if i < s.alive {
                    s.re[i].hypot(s.im[i])
                } else {
                    0.0
                };
            }
            out[DRAWN] = s.part() as f32;
        }
    }
}

/// Level of a pluck for how fast a pointer crosses a string, 0 to 1.
pub fn level_of(speed: f64) -> f64 {
    db_to_gain(-16.0 * (1.0 - speed.clamp(0.0, 1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ampwright_engine::model::{PickupPosition, PickupType};

    const RATE: f64 = 48_000.0;

    fn bank() -> StringBank {
        let mut bank = StringBank::new(RATE);
        let pickup = Pickup::new(PickupType::Humbucker, PickupPosition::Bridge);
        bank.set_pickup(pickup, gain_for(pickup));
        bank
    }

    fn listen_to(bank: &mut StringBank, seconds: f64) -> Vec<f32> {
        let mut out = vec![0f32; (seconds * RATE) as usize];
        for block in out.chunks_mut(128) {
            bank.process(block);
        }
        out
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |p, x| p.max(x.abs()))
    }

    /// Strength of one frequency.
    fn tone(x: &[f32], hz: f64) -> f64 {
        let (mut a, mut b) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let window = 0.5 - 0.5 * (TAU * i as f64 / x.len() as f64).cos();
            let (sin, cos) = (TAU * hz * i as f64 / RATE).sin_cos();
            a += *v as f64 * cos * window;
            b += *v as f64 * sin * window;
        }
        a.hypot(b) * 4.0 / x.len() as f64
    }

    #[test]
    fn a_strum_has_the_volts_of_the_pickup() {
        for kind in [PickupType::SingleCoil, PickupType::HumbuckerActive] {
            let pickup = Pickup::new(kind, PickupPosition::Neck);
            let mut bank = StringBank::new(RATE);
            bank.set_pickup(pickup, gain_for(pickup));
            for string in 0..COUNT {
                bank.pluck(string, Pluck::default());
            }
            let volts = peak(&listen_to(&mut bank, 0.3)) as f64;
            let wanted = strum_volts(pickup);
            assert!((0.5..1.6).contains(&(volts / wanted)), "{volts} {wanted}");
        }
    }

    #[test]
    fn every_string_has_its_pitch_also_when_held_down() {
        for (string, open) in STRINGS.iter().enumerate() {
            for fret in [0.0, 5.0, 12.0] {
                let mut bank = bank();
                bank.pluck(
                    string,
                    Pluck {
                        fret,
                        ..Pluck::default()
                    },
                );
                let out = listen_to(&mut bank, 0.5);
                let hz = open.0 * semitones(fret);
                let right = tone(&out[4800..], hz);
                assert!(
                    right > 6.0 * tone(&out[4800..], hz * 1.06),
                    "{string} {fret}"
                );
                assert!(
                    right > 6.0 * tone(&out[4800..], hz * 0.94),
                    "{string} {fret}"
                );
            }
        }
    }

    #[test]
    fn a_pluck_in_the_middle_has_no_octave() {
        // The second partial has a node there. Everybody who plays guitar knows the sound.
        let octave = |place| {
            let mut bank = bank();
            bank.pluck(
                1,
                Pluck {
                    place,
                    ..Pluck::default()
                },
            );
            let out = listen_to(&mut bank, 0.4);
            tone(&out[2400..], 220.0) / tone(&out[2400..], 110.0)
        };
        assert!(octave(0.5) < 0.05 * octave(0.12));
    }

    #[test]
    fn plucking_again_does_not_click() {
        let mut bank = bank();
        bank.pluck(0, Pluck::default());
        let before = listen_to(&mut bank, 0.3);
        let steepest = |x: &[f32]| x.windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
        let usual = steepest(&before);
        for _ in 0..12 {
            bank.pluck(0, Pluck::default());
            let again = listen_to(&mut bank, 0.0531);
            assert!(steepest(&again) < 2.0 * usual);
        }
    }

    #[test]
    fn a_finger_ends_the_note_and_the_string_comes_to_rest() {
        let mut bank = bank();
        bank.pluck(2, Pluck::default());
        listen_to(&mut bank, 0.2);
        assert!(!bank.is_silent());
        bank.stop(2);
        let out = listen_to(&mut bank, 0.5);
        assert!(peak(&out[19_200..]) < 1e-3 * peak(&out[..480]));
        assert!(bank.is_silent());
    }

    #[test]
    fn the_strings_answer_to_their_own_notes() {
        let mut bank = bank();
        bank.set_answering(true);
        let input: Vec<f32> = (0..24_000)
            .map(|i| 0.3 * (TAU * 110.0 * i as f64 / RATE).sin() as f32)
            .collect();
        for block in input.chunks(128) {
            bank.listen(block);
        }
        let mut view = [0.0; COUNT * VIEW];
        bank.view(&mut view);
        let a = view[VIEW];
        assert!(a > 0.05, "{a}");
        for (string, chunk) in view.chunks(VIEW).enumerate() {
            if string != 1 {
                assert!(chunk[..DRAWN].iter().all(|v| *v < 0.4 * a), "{string}");
            }
        }
    }

    #[test]
    fn the_size_of_the_blocks_does_not_matter() {
        let play = |sizes: &[usize]| {
            let mut bank = bank();
            bank.pluck(
                3,
                Pluck {
                    bend_from: -2.0,
                    vibrato: 0.3,
                    ..Pluck::default()
                },
            );
            let mut out = vec![0f32; 9600];
            let mut done = 0;
            for size in sizes.iter().cycle() {
                let end = (done + size).min(out.len());
                bank.process(&mut out[done..end]);
                done = end;
                if done == out.len() {
                    break;
                }
            }
            out
        };
        let (a, b) = (play(&[128]), play(&[64, 1, 63, 256]));
        assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-4));
    }
}
