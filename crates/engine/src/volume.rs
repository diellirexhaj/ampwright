//! The guitar's volume knob and what it is plugged into.
//!
//! A fuzz has a low input impedance, so pickup, volume pot and pedal form one circuit. Turned
//! down a little, the pot puts tens of kilohms in series with an input of a few kilohms: the
//! pedal gets far less signal than the knob suggests, and the coil, now decoupled from pedal
//! and cable, keeps its treble. That is why a fuzz cleans up from the guitar. An audio
//! interface has an input of about a megohm, where the same knob does little more than turn
//! the level down and lose treble into the cable.
//!
//! [`GuitarVolume`] calculates that circuit. It knows the position of the software knob. The
//! position of the knob on the guitar can only be inferred, because a string played softly and
//! a pot turned down both arrive as a low level; [`PlayingLevel`] and [`Guess`] do that.

use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::smooth::{Ramp, Smoothed};
use crate::dsp::{audio_taper, db_to_gain, flush, gain_to_db, one_pole_coeff};
use crate::model::{DriveModel, PickupMatch, PickupType};
use crate::pickup::{CABLE_F, coil, resonance};
use std::f64::consts::{PI, TAU};

/// Instrument input of an interface or an amp.
const HIGH_OHM: f64 = 1e6;

/// Input impedance of the pedals that load a pickup, or `None` for a pedal that does not.
///
/// For the two-transistor fuzz a published simulation gives 5.2 to 8.4 kilohms
/// (<https://www.electrosmash.com/fuzz-face>), the one in `tests/fuzz_circuit.rs` 1 to 3.5,
/// depending on the fuzz knob; the value in between changes the result by less than 3 dB. The
/// four-stage fuzz has 39 kilohms in series with a small remainder
/// (<https://www.electrosmash.com/big-muff-pi-analysis>).
/// No published figure was found for the octave type; its value is an estimate for a biased
/// transistor stage.
pub fn input_ohm(model: DriveModel) -> Option<f64> {
    match model {
        DriveModel::RoundFuzz => Some(3e3),
        DriveModel::BigFuzz => Some(43e3),
        DriveModel::OctaveFuzz => Some(30e3),
        _ => None,
    }
}

/// Polynomial in s up to the third power, lowest first.
type Poly = [f64; 4];

fn times(a: Poly, b: Poly) -> Poly {
    let mut out = [0.0; 4];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate().take(4 - i) {
            out[i + j] += x * y;
        }
    }
    out
}

fn plus(a: Poly, b: Poly) -> Poly {
    std::array::from_fn(|i| a[i] + b[i])
}

fn scaled(a: Poly, by: f64) -> Poly {
    a.map(|x| x * by)
}

/// Pickup and volume pot of one guitar.
#[derive(Clone, Copy, Debug)]
struct Circuit {
    /// Coil in series with its resistance.
    series: Poly,
    /// Winding capacitance, tone pot and losses across the coil.
    across: Poly,
    /// Response of a built-in preamp, 1 for a passive pickup.
    preamp: Poly,
    pot: f64,
}

impl Circuit {
    fn new(kind: PickupType) -> Self {
        let Some(c) = coil(kind) else {
            // A preamp drives a pot of 25 kilohms, so neither cable nor pedal reach the coil.
            let r = resonance(kind);
            let w = TAU * r.freq_hz;
            return Self {
                series: [1e3, 0.0, 0.0, 0.0],
                across: [1.0 / 25e3, 0.0, 0.0, 0.0],
                preamp: [1.0, 1.0 / (w * r.q), 1.0 / (w * w), 0.0],
                pot: 25e3,
            };
        };
        let pot = match kind {
            PickupType::P90
            | PickupType::Humbucker
            | PickupType::HumbuckerHot
            | PickupType::HumbuckerMini
            | PickupType::Filtertron => 500e3,
            _ => 250e3,
        };
        // The stated load holds for a volume pot at full and an amp input behind it.
        let rest = (1.0 / c.load_ohm - 1.0 / pot - 1.0 / HIGH_OHM).max(0.0);
        Self {
            series: [c.ohm, c.henry, 0.0, 0.0],
            across: [rest, c.farad, 0.0, 0.0],
            preamp: [1.0, 0.0, 0.0, 0.0],
            pot,
        }
    }

    /// Denominator of the response from string to input for a pot whose wiper passes the
    /// share `open`, multiplied by that share to stay finite when the knob is at zero. The
    /// numerator is `open` alone.
    fn denominator(&self, open: f64, input_ohm: f64) -> Poly {
        let top = (1.0 - open) * self.pot;
        // The cable matters behind the pot; a preamp drives it without effort.
        let cable = if self.preamp[1] > 0.0 && top == 0.0 {
            0.0
        } else {
            CABLE_F
        };
        let below = [1.0 / self.pot + open / input_ohm, open * cable, 0.0, 0.0];
        let at_coil = plus([1.0, 0.0, 0.0, 0.0], times(self.series, self.across));
        let through_pot = plus([open, 0.0, 0.0, 0.0], scaled(below, top));
        let whole = plus(times(at_coil, through_pot), times(self.series, below));
        times(whole, self.preamp)
    }

    /// Level of the lows at the input, relative to the open coil.
    fn level(&self, open: f64, input_ohm: f64) -> f64 {
        open / self.denominator(open, input_ohm)[0]
    }
}

/// Third-order filter given by two polynomials in s.
#[derive(Clone, Copy, Debug, Default)]
struct Ladder {
    b: Poly,
    a: Poly,
    state: [f64; 3],
}

impl Ladder {
    /// Bilinear transform, exact at `exact_hz`, with a gain of 1 at zero.
    fn set(&mut self, num: Poly, den: Poly, exact_hz: f64, rate: f64) {
        let w = TAU * exact_hz;
        let k = w / (PI * exact_hz / rate).tan();
        let turn = |p: Poly| -> Poly {
            let [c0, c1, c2, c3] = [p[0], p[1] * k, p[2] * k * k, p[3] * k * k * k];
            [
                c0 + c1 + c2 + c3,
                3.0 * c0 + c1 - c2 - 3.0 * c3,
                3.0 * c0 - c1 - c2 + 3.0 * c3,
                c0 - c1 + c2 - c3,
            ]
        };
        let (b, a) = (
            turn(scaled(num, 1.0 / num[0])),
            turn(scaled(den, 1.0 / den[0])),
        );
        self.b = scaled(b, 1.0 / a[0]);
        self.a = scaled(a, 1.0 / a[0]);
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let (b, a, s) = (&self.b, &self.a, &mut self.state);
        let y = b[0] * x + s[0];
        s[0] = b[1] * x - a[1] * y + s[1];
        s[1] = b[2] * x - a[2] * y + s[2];
        s[2] = b[3] * x - a[3] * y;
        y
    }
}

/// Range and grid of playing levels, relative to a hard strum at full volume.
const LOWEST_DB: f64 = -48.0;
const STEP_DB: f64 = 1.0;
const STEPS: usize = (-LOWEST_DB / STEP_DB) as usize + 1;

/// Down to this level, attacks count as played with the volume at full. Single notes of a
/// normal touch lie above it.
pub const FULL_ABOVE_DB: f64 = -12.0;
/// Below, the pedal gets this many dB less for every dB of playing level. The circuit itself
/// changes much more steeply right below full volume, but a guess needs a soft edge: a phrase
/// that is played softly by intention must not fall off a cliff.
const SLOPE: f64 = 2.5;
/// How hard the string was probably struck when the level says that the knob is down.
const STRENGTH_DB: f64 = -7.0;

/// What a playing level says about the knob on the guitar, as the share of the pot.
#[derive(Clone, Debug)]
struct Guess([f64; STEPS]);

impl Guess {
    fn new(circuit: &Circuit, input_ohm: f64) -> Self {
        let loaded = |open: f64| gain_to_db(circuit.level(open, input_ohm));
        let full = loaded(1.0);
        Self(std::array::from_fn(|i| {
            let level = -(i as f64) * STEP_DB;
            let below = (FULL_ABOVE_DB - level).max(0.0);
            if below == 0.0 {
                return 1.0;
            }
            // Never less than the circuit would really pass at the likely position.
            let likely = db_to_gain((level - STRENGTH_DB).min(0.0));
            let wanted = (full - SLOPE * below).max(loaded(likely));
            // The level at the pedal rises with the knob, so halving finds the position.
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..40 {
                let mid = 0.5 * (low + high);
                if loaded(mid) < wanted {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            high
        }))
    }

    fn open(&self, level_db: f64) -> f64 {
        let at = (-level_db / STEP_DB).clamp(0.0, (STEPS - 1) as f64);
        let i = (at as usize).min(STEPS - 2);
        self.0[i] + (self.0[i + 1] - self.0[i]) * (at - i as f64)
    }
}

/// The knob on the guitar, between pickup and first pedal.
pub struct GuitarVolume {
    rate: f64,
    /// The player's guitar, and the one that the tone asks for.
    source: Circuit,
    target: Circuit,
    /// What the guitar is plugged into.
    input_ohm: f64,
    loads: bool,
    guess: Option<Guess>,
    knob: Smoothed,
    /// Playing level in dB relative to a hard strum at full volume.
    heard: Smoothed,
    /// Frequency at which the digital filter is exact.
    exact_hz: f64,
    ladder: Ladder,
    /// From the player's coil to the coil of the tone, both at full volume.
    coils: Biquad,
    gain: Ramp,
    /// Share of the calculated tone. The pedal models contain the load at full volume already,
    /// so there the signal stays as it is.
    tone: Ramp,
    /// The pot of the software knob and of the guitar together, 0 to 1.
    open: f64,
}

impl GuitarVolume {
    /// `into` is the pedal that the guitar is plugged into, if that is the first block.
    pub fn new(pickup: PickupMatch, into: Option<DriveModel>, knob: f64, rate: f64) -> Self {
        let source = pickup.source.kind;
        let target = if pickup.on {
            pickup.target.kind
        } else {
            source
        };
        let (s, t) = (Circuit::new(source), Circuit::new(target));
        let load = into.and_then(input_ohm);
        let input_ohm = load.unwrap_or(HIGH_OHM);
        let exact_hz = resonance(target).freq_hz.min(0.2 * rate);
        let (num, den) = (t.denominator(1.0, HIGH_OHM), s.denominator(1.0, HIGH_OHM));
        let w = TAU * exact_hz;
        let analog = |p: Poly| [p[2] * w * w / p[0], p[1] * w / p[0], 1.0];
        let mut volume = Self {
            rate,
            source: s,
            target: t,
            input_ohm,
            loads: load.is_some(),
            guess: load.map(|ohm| Guess::new(&t, ohm)),
            knob: Smoothed::new(knob, 0.015, rate),
            heard: Smoothed::new(0.0, 0.012, rate),
            exact_hz,
            ladder: Ladder::default(),
            coils: Biquad::new(Coeffs::from_analog(
                analog(num),
                analog(den),
                exact_hz,
                rate,
            )),
            gain: Ramp::new(1.0, 0.0, rate, 1),
            tone: Ramp::new(0.0, 0.0, rate, 1),
            open: 1.0,
        };
        volume.update();
        volume.gain = Ramp::new(volume.gain.target(), 0.0, rate, 1);
        volume.tone = Ramp::new(volume.tone.target(), 0.0, rate, 1);
        volume
    }

    /// Position of the software knob, 0 to 10.
    pub fn set_knob(&mut self, knob: f64) {
        self.knob.set(knob);
    }

    /// The level from [`PlayingLevel`]. It only matters for a pedal that loads the guitar.
    pub fn set_heard(&mut self, level_db: f64) {
        self.heard.set(if self.loads { level_db } else { 0.0 });
    }

    /// Skips the glide, for a chain that starts in the middle of the playing.
    pub fn jump(&mut self, level_db: f64) {
        self.set_heard(level_db);
        self.heard = Smoothed::new(self.heard.target(), 0.012, self.rate);
        self.update();
    }

    /// How much of its full-volume load the pedal still puts on the coil: 1 at full volume,
    /// falling to 0 as the pot comes in between.
    pub fn grip(&self) -> f64 {
        let coil = self.target.series[0] + self.input_ohm;
        coil / (coil + (1.0 - self.open) * self.target.pot)
    }

    fn update(&mut self) {
        let knob = audio_taper(self.knob.get() / 10.0);
        let guitar = match &self.guess {
            Some(guess) => guess.open(self.heard.get()),
            None => 1.0,
        };
        self.open = knob * guitar;
        if self.open >= 1.0 {
            self.open = 1.0;
            self.gain.set(1.0);
            self.tone.set(0.0);
            return;
        }
        let into_interface = self.source.denominator(guitar, HIGH_OHM);
        let into_pedal = self.target.denominator(self.open, self.input_ohm);
        self.ladder
            .set(into_interface, into_pedal, self.exact_hz, self.rate);
        let level = self.target.level(self.open, self.input_ohm);
        let full = self.target.level(1.0, self.input_ohm);
        self.gain.set(level / full / guitar);
        self.tone
            .set(if self.loads { 1.0 - self.grip() } else { 1.0 });
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        if self.knob.step() | self.heard.step() {
            self.update();
        }
        self.gain.control();
        self.tone.control();
        self.coils.settle();
        self.ladder.state = self.ladder.state.map(flush);
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        if self.gain.is_at(1.0) && self.tone.is_at(0.0) {
            return;
        }
        for x in buf {
            let shaped = self.coils.tick(self.ladder.tick(*x));
            let tone = self.tone.advance();
            *x = (*x + (shaped - *x) * tone) * self.gain.advance();
        }
    }
}

/// Follows how hard the guitar comes in: the level of the latest attacks, relative to a hard
/// strum at full volume. A louder signal counts at once, a softer one only as attack after
/// attack confirms it, and a ringing note changes nothing.
#[derive(Clone, Debug)]
pub struct PlayingLevel {
    level_db: f64,
    /// The same as a factor.
    level: f64,
    peak: f64,
    peak_decay: f64,
    trail: f64,
    trail_coeff: f64,
    since_attack: usize,
    /// Highest peak since the attack.
    top: f64,
    /// When an attack is judged, and how soon another one can follow, in samples.
    judge_after: usize,
    pause: usize,
}

impl PlayingLevel {
    pub fn new(rate: f64) -> Self {
        Self {
            level_db: 0.0,
            level: 1.0,
            peak: 0.0,
            peak_decay: 1.0 - one_pole_coeff(0.045, rate),
            trail: 0.0,
            trail_coeff: one_pole_coeff(0.030, rate),
            since_attack: usize::MAX,
            top: 0.0,
            judge_after: (0.030 * rate) as usize,
            pause: (0.060 * rate) as usize,
        }
    }

    pub fn get(&self) -> f64 {
        self.level_db
    }

    /// `full_volts` is the peak of a hard strum of this guitar with the volume at full.
    pub fn track(&mut self, volts: &[f32], full_volts: f64) {
        let scale = 1.0 / full_volts.max(1e-3);
        for x in volts {
            let x = (*x as f64 * scale).abs();
            self.peak = (self.peak * self.peak_decay).max(x);
            self.trail += (self.peak - self.trail) * self.trail_coeff;
            if x > self.level && self.level < 1.0 {
                self.level = x.min(1.0);
                self.level_db = gain_to_db(self.level);
            }
            self.since_attack = self.since_attack.saturating_add(1);
            if self.since_attack > self.pause
                && self.peak > 2.0 * self.trail
                && self.peak > db_to_gain(LOWEST_DB)
            {
                self.since_attack = 0;
                self.top = 0.0;
            }
            self.top = self.top.max(x);
            if self.since_attack == self.judge_after {
                let attack = gain_to_db(self.top).max(LOWEST_DB);
                if attack < self.level_db {
                    self.level_db += 0.5 * (attack - self.level_db);
                    self.level = db_to_gain(self.level_db);
                }
            }
        }
        self.trail = flush(self.trail);
        self.peak = flush(self.peak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::Chain;
    use crate::dsp::spectrum::{amplitude_spectrum, tone_level};
    use crate::model::{ChainSettings, Pickup, PickupPosition};
    use crate::pickup::strum_volts;
    use crate::rig::Rig;
    use crate::synth::{Note, Phrase, midi_hz, play};
    use realfft::RealFftPlanner;
    use realfft::num_complex::Complex;

    const RATE: f64 = 48_000.0;

    fn pickup(kind: PickupType) -> Pickup {
        Pickup::new(kind, PickupPosition::Bridge)
    }

    /// From string to input, straight from the impedances and not from the polynomials above.
    fn response(kind: PickupType, open: f64, input_ohm: f64, hz: f64) -> Complex<f64> {
        let c = coil(kind).unwrap();
        let s = Complex::new(0.0, TAU * hz);
        let one = Complex::new(1.0, 0.0);
        let pot = Circuit::new(kind).pot;
        let rest = (1.0 / c.load_ohm - 1.0 / pot - 1e-6).max(0.0);
        let below = one / (s * CABLE_F + 1.0 / (open * pot) + 1.0 / input_ohm);
        let top = (1.0 - open) * pot;
        let across = one / (one / (below + top) + s * c.farad + rest);
        below / (below + top) * across / (across + s * c.henry + c.ohm)
    }

    /// What arrives in the computer when the knob on a real guitar is turned.
    fn through_interface(x: &[f32], kind: PickupType, open: f64) -> Vec<f32> {
        let n = x.len();
        let mut planner = RealFftPlanner::<f64>::new();
        let mut time: Vec<f64> = x.iter().map(|v| *v as f64).collect();
        let forward = planner.plan_fft_forward(n);
        let mut spectrum = forward.make_output_vec();
        forward.process(&mut time, &mut spectrum).unwrap();
        for (i, bin) in spectrum.iter_mut().enumerate() {
            let hz = i as f64 * RATE / n as f64;
            *bin *= response(kind, open, HIGH_OHM, hz) / response(kind, 1.0, HIGH_OHM, hz);
        }
        spectrum[0].im = 0.0;
        spectrum.last_mut().unwrap().im = 0.0;
        let inverse = planner.plan_fft_inverse(n);
        inverse.process(&mut spectrum, &mut time).unwrap();
        time.iter().map(|v| (v / n as f64) as f32).collect()
    }

    fn fuzz(model: DriveModel, kind: PickupType, drive: f32) -> ChainSettings {
        let mut s = ChainSettings::default();
        s.pickup.source = pickup(kind);
        s.pickup.target = pickup(kind);
        s.drive.on = true;
        s.drive.model = model;
        s.drive.drive = drive;
        s.amp.on = false;
        s.cab.on = false;
        s
    }

    /// Output from the third second on, after a few attacks to listen to.
    fn render(s: &ChainSettings, x: &[f32]) -> Vec<f64> {
        let mut rig = Rig::new(Box::new(Chain::new(s, RATE, None)), 1.0, RATE);
        let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
        rig.process(x, &mut l, &mut r);
        l[2 * RATE as usize..].iter().map(|v| *v as f64).collect()
    }

    fn rms_db(x: &[f64]) -> f64 {
        10.0 * (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).log10()
    }

    /// Everything that is not the note, in percent of the note.
    fn distortion(y: &[f64], hz: f64) -> f64 {
        let level = |k: f64| 10f64.powf(tone_level(y, hz * k, RATE) / 20.0);
        let above: f64 = (2..40).map(|k| level(k as f64).powi(2)).sum();
        100.0 * above.sqrt() / level(1.0)
    }

    /// Treble from 2 to 6 kHz against the range from 150 to 800 Hz, in dB.
    fn brightness(y: &[f64]) -> f64 {
        let spectrum = amplitude_spectrum(y);
        let power = |a: f64, b: f64| -> f64 {
            let bin = |hz: f64| (hz * y.len() as f64 / RATE) as usize;
            spectrum[bin(a)..bin(b)].iter().map(|v| v * v).sum()
        };
        10.0 * (power(2000.0, 6000.0) / power(150.0, 800.0)).log10()
    }

    /// Notes with a pause after each, as long as they are measured with.
    fn repeated(kind: PickupType, level: f64) -> Vec<f32> {
        let notes: Vec<Note> = (0..8)
            .map(|i| Note {
                level,
                ..Note::new(0.5 * i as f64, midi_hz(52.0), 0.45)
            })
            .collect();
        play(&notes, pickup(kind), 4.0, RATE)
    }

    /// Sine bursts at the level of a normal single note, 8 dB below a hard strum.
    fn bursts(kind: PickupType) -> Vec<f32> {
        let volts = strum_volts(pickup(kind)) * db_to_gain(-8.0);
        (0..4 * RATE as usize)
            .map(|n| {
                let t = n as f64 / RATE;
                let on = t >= 2.0 || t % 0.5 < 0.3;
                (volts * (TAU * 220.0 * t).sin() * if on { 1.0 } else { 0.0 }) as f32
            })
            .collect()
    }

    #[test]
    fn the_filter_is_the_circuit() {
        let mut worst = 0f64;
        for (kind, model) in [
            (PickupType::SingleCoil, DriveModel::RoundFuzz),
            (PickupType::Humbucker, DriveModel::BigFuzz),
        ] {
            let ohm = input_ohm(model).unwrap();
            let same = PickupMatch {
                on: true,
                source: pickup(kind),
                target: pickup(kind),
                offset_db: 0.0,
            };
            for knob in [8.0, 5.0, 2.0] {
                let mut v = GuitarVolume::new(same, Some(model), knob, RATE);
                let mut ir = vec![0.0; 9600];
                ir[0] = 1.0;
                for block in ir.chunks_mut(32) {
                    v.control();
                    v.process(block);
                }
                let ir: Vec<f32> = ir.iter().map(|x| *x as f32).collect();
                let open = audio_taper(knob / 10.0);
                for hz in [100.0, 500.0, 1000.0, 2000.0, 3000.0, 4000.0, 6000.0] {
                    let got = crate::dsp::spectrum::response_at(&ir, hz, RATE);
                    // The full volume of the pedal model is the reference for the level.
                    let full = response(kind, 1.0, ohm, 1.0).norm();
                    let shape = response(kind, open, ohm, hz) / response(kind, 1.0, HIGH_OHM, hz);
                    let whole = shape.norm() * response(kind, 1.0, HIGH_OHM, 1.0).norm() / full;
                    // Near full volume the preset's own load is blended in.
                    let error = gain_to_db(got) - gain_to_db(whole);
                    println!("{kind:?} {model:?} knob {knob}: {hz:>5} Hz {error:+.2} dB");
                    if hz <= 4000.0 && knob <= 5.0 {
                        worst = worst.max(error.abs());
                    }
                }
            }
        }
        assert!(worst < 1.0, "{worst:.2} dB away from the circuit");
    }

    /// Distortion in percent, treble and level in dB at each position of the knob, for the
    /// guitar as it arrives, with the feature on, and with the software knob instead.
    fn clean_up(model: DriveModel, kind: PickupType, drive: f32) -> Vec<(f64, [[f64; 3]; 3])> {
        let (tone, string) = (bursts(kind), repeated(kind, 1.0));
        println!("{} at {drive} with a {}", model.id(), kind.id());
        println!("       distortion %             treble dB                level dB");
        println!("  knob  plain  guitar software  plain  guitar software  plain  guitar software");
        let rows = [10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0].map(|knob| {
            let open = audio_taper(knob / 10.0);
            let plain = fuzz(model, kind, drive);
            let (mut follow, mut software) = (plain, plain);
            follow.volume.full_volts = strum_volts(pickup(kind)) as f32;
            software.volume.knob = knob as f32;
            let row = [(plain, open), (follow, open), (software, 1.0)].map(|(s, open)| {
                let sine = render(&s, &through_interface(&tone, kind, open));
                let notes = render(&s, &through_interface(&string, kind, open));
                [distortion(&sine, 220.0), brightness(&notes), rms_db(&notes)]
            });
            let column = |i: usize| row.map(|r| format!("{:7.1}", r[i])).concat();
            println!("  {knob:4} {}   {}   {}", column(0), column(1), column(2));
            (knob, row)
        });
        rows.to_vec()
    }

    #[test]
    fn a_fuzz_cleans_up_from_the_guitar() {
        for (kind, drive) in [
            (PickupType::SingleCoil, 6.0),
            (PickupType::Humbucker, 6.0),
            (PickupType::SingleCoil, 3.0),
        ] {
            let rows = clean_up(DriveModel::RoundFuzz, kind, drive);
            let at = |knob: f64| rows.iter().find(|r| r.0 == knob).unwrap().1;
            // Full volume is exactly the tone of the preset.
            let [plain, guitar, software] = at(10.0);
            assert_eq!(plain, guitar);
            assert_eq!(plain, software);
            // Without the load the fuzz needs much more of a turn to get equally clean.
            let [plain, guitar, software] = at(6.0);
            assert!(guitar[0] < 0.62 * plain[0] && software[0] < 0.62 * plain[0]);
            let [plain, _, software] = at(8.0);
            assert!(software[0] < 0.7 * plain[0]);
            // The guess starts later but ends up near the exact calculation.
            for knob in [3.0, 4.0, 5.0, 6.0] {
                let [_, guitar, software] = at(knob);
                assert!((guitar[2] - software[2]).abs() < 3.0, "knob {knob}");
            }
        }
    }

    #[test]
    fn the_other_fuzzes_clean_up_less() {
        for (model, kind) in [
            (DriveModel::BigFuzz, PickupType::Humbucker),
            (DriveModel::OctaveFuzz, PickupType::SingleCoil),
        ] {
            let rows = clean_up(model, kind, 6.0);
            assert_eq!(rows[0].1[0], rows[0].1[1]);
            // Somewhere below full, the pedal gets clearly less than without the load.
            assert!(
                rows.iter()
                    .any(|(_, [plain, guitar, _])| guitar[2] < plain[2] - 1.0)
            );
        }
    }

    /// The playing level after every note.
    fn follow(notes: &[Note], kind: PickupType, seconds: f64) -> Vec<f64> {
        let x = play(notes, pickup(kind), seconds, RATE);
        let mut level = PlayingLevel::new(RATE);
        let mut after = Vec::new();
        for (i, block) in x.chunks(48).enumerate() {
            level.track(block, strum_volts(pickup(kind)));
            if i % 10 == 9 {
                after.push(level.get());
            }
        }
        after
    }

    #[test]
    fn a_ringing_note_changes_nothing_and_loud_playing_counts_at_once() {
        // One long note that dies away by some 30 dB: the guess must not turn it down.
        let long = Note::new(0.0, midi_hz(52.0), 6.0);
        let levels = follow(&[long], PickupType::Humbucker, 6.0);
        let settled = levels[20];
        assert!(settled > FULL_ABOVE_DB);
        assert!(levels[20..].iter().all(|l| *l == settled), "{levels:?}");

        // Four notes with the knob far down, then four at full.
        let notes: Vec<Note> = (0..8)
            .map(|i| Note {
                level: if i < 4 { 0.06 } else { 1.0 },
                ..Note::new(0.4 * i as f64, midi_hz(52.0), 0.38)
            })
            .collect();
        let levels = follow(&notes, PickupType::Humbucker, 3.2);
        let guess = Guess::new(&Circuit::new(PickupType::Humbucker), 3e3);
        for note in 0..8 {
            let level = levels[40 * note + 6];
            println!(
                "note {}: {level:6.1} dB, pot open {:.2}",
                note + 1,
                guess.open(level)
            );
        }
        assert!(
            levels[40 + 6] < FULL_ABOVE_DB,
            "clean from the second note on"
        );
        assert!(levels[4 * 40 + 2] > FULL_ABOVE_DB, "back within 30 ms");
    }

    #[test]
    fn normal_playing_counts_as_full_volume() {
        for kind in [
            PickupType::SingleCoil,
            PickupType::Humbucker,
            PickupType::P90,
        ] {
            for position in [PickupPosition::Neck, PickupPosition::Bridge] {
                let pickup = Pickup::new(kind, position);
                for phrase in [Phrase::Arpeggio, Phrase::Riff, Phrase::Lead] {
                    let (notes, seconds) = phrase.notes(40.0);
                    let mut level = PlayingLevel::new(RATE);
                    let mut lowest = 0f64;
                    for block in play(&notes, pickup, seconds, RATE).chunks(64) {
                        level.track(block, strum_volts(pickup));
                        lowest = lowest.min(level.get());
                    }
                    println!("{} {phrase:?}: down to {lowest:.1} dB", pickup.id());
                    assert!(lowest > FULL_ABOVE_DB);
                }
            }
        }
    }

    #[test]
    fn turning_the_knob_makes_no_noise() {
        let mut s = fuzz(DriveModel::RoundFuzz, PickupType::SingleCoil, 6.0);
        s.drive.on = false;
        let steady: Vec<f32> = (0..96_000)
            .map(|n| (0.2 * (TAU * 196.0 * n as f64 / RATE).sin()) as f32)
            .collect();
        for loaded in [false, true] {
            // The volume by itself, without a pedal that would add harmonics.
            let into = loaded.then_some(DriveModel::RoundFuzz);
            let mut v = GuitarVolume::new(s.pickup, into, 10.0, RATE);
            let mut y: Vec<f64> = steady.iter().map(|x| *x as f64).collect();
            for (i, block) in y.chunks_mut(32).enumerate() {
                if i % 150 == 0 {
                    v.set_knob(if i % 300 == 0 { 10.0 } else { 6.0 });
                }
                v.control();
                v.process(block);
            }
            let note = tone_level(&y, 196.0, RATE);
            for hz in [6100.0, 9050.0, 15_010.0] {
                let hash = tone_level(&y, hz, RATE) - note;
                println!("loaded {loaded}: {hash:.1} dB at {hz} Hz");
                assert!(hash < -75.0);
            }
        }
    }

    #[test]
    fn a_knob_at_zero_is_silent_and_block_size_does_not_matter() {
        let mut s = fuzz(DriveModel::RoundFuzz, PickupType::SingleCoil, 6.0);
        s.volume.full_volts = 0.45;
        let x = through_interface(
            &repeated(PickupType::SingleCoil, 1.0),
            PickupType::SingleCoil,
            0.2,
        );
        let rendered = |block: usize| {
            let mut rig = Rig::new(Box::new(Chain::new(&s, RATE, None)), 1.0, RATE);
            let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
            for ((x, l), r) in x
                .chunks(block)
                .zip(l.chunks_mut(block))
                .zip(r.chunks_mut(block))
            {
                rig.process(x, l, r);
            }
            l
        };
        let whole = rendered(x.len());
        for block in [1, 100, 512] {
            assert!(rendered(block) == whole, "block size {block} differs");
        }
        s.volume.knob = 0.0;
        assert!(rms_db(&render(&s, &x)) < -100.0);
    }
}
