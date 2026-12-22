//! Hides tones of the library behind made-up riffs, looks for them and compares both with
//! another riff that the search has not heard.
//!
//! `cargo run --release -p ampwright-tonematch --example bench -- <set> <tones per kind> [kind]`
//!
//! Every set has other tones. The search was tuned on the sets 0 to 3, so those say nothing about how
//! good it is.

use ampwright_engine::chain::Chain;
use ampwright_engine::dsp::filters::{Biquad, Coeffs};
use ampwright_engine::model::*;
use ampwright_engine::synth::{self, Noise, Note, midi_hz};
use ampwright_presets::{Role, Sound, builtin};
use ampwright_tonematch::measure::*;
use ampwright_tonematch::*;
use std::sync::atomic::AtomicBool;

const KINDS: [&str; 5] = ["clean", "crunch", "classic rock", "metal", "fuzz"];

struct Random(Noise);

impl Random {
    fn new(seed: u32) -> Self {
        let mut noise = Noise::new(seed.wrapping_mul(2_654_435_761) | 1);
        (0..16).for_each(|_| _ = noise.sample());
        Self(noise)
    }

    fn below(&mut self, n: usize) -> usize {
        (((self.0.sample() + 1.0) / 2.0 * n as f64) as usize).min(n - 1)
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (self.0.sample() + 1.0) / 2.0 * (b - a)
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// Somebody plays something: a riff, chords, broken chords or a melody.
fn riff(kind: usize, r: &mut Random) -> Vec<Note> {
    let key = 40.0 + r.below(8) as f64;
    let beat = r.between(0.36, 0.62);
    let style = match kind {
        0 => r.of(&["broken", "chords", "melody"]),
        1 => r.of(&["chords", "broken", "power", "melody"]),
        _ => r.of(&["power", "power", "melody"]),
    };
    let scale = [0.0, 3.0, 5.0, 7.0, 10.0];
    let mut notes = Vec::new();
    let mut at = 0.05;
    while at < SECONDS - 0.5 {
        let hard = r.between(0.7, 1.15);
        let late = r.between(0.0, 0.02);
        match style {
            "power" => {
                let root = key + r.of(&scale)
                    - if r.below(4) == 0 {
                        0.0
                    } else {
                        r.of(&[0.0, 3.0])
                    };
                let (steps, muted) = r.of(&[
                    (0.5, true),
                    (0.5, true),
                    (1.0, false),
                    (1.5, false),
                    (0.5, false),
                ]);
                for (i, up) in
                    [0.0, 7.0, 12.0]
                        .into_iter()
                        .enumerate()
                        .take(if muted { 2 } else { 3 })
                {
                    let start = at + late + 0.005 * i as f64;
                    let mut n = Note::new(start, midi_hz(root.max(40.0) + up), steps * beat - 0.03);
                    (n.level, n.palm_mute) = (hard, muted);
                    notes.push(n);
                }
                at += steps * beat;
            }
            "chords" => {
                let root = key + r.of(&[0.0, 5.0, 7.0, 3.0]);
                let third = r.of(&[15.0, 16.0]);
                for (i, up) in [0.0, 7.0, 12.0, third, 19.0].into_iter().enumerate() {
                    let start = at + late + 0.012 * i as f64;
                    let mut n = Note::new(start, midi_hz(root + up), 2.0 * beat - 0.05);
                    n.level = 0.8 * hard;
                    notes.push(n);
                }
                at += 2.0 * beat;
            }
            "broken" => {
                let root = key + r.of(&[0.0, 5.0, 7.0, 3.0]);
                let third = r.of(&[15.0, 16.0]);
                for up in [0.0, 12.0, third, 19.0, 12.0, third] {
                    let mut n = Note::new(at + late, midi_hz(root + up), 2.5 * beat);
                    n.level = 0.7 * hard;
                    notes.push(n);
                    at += beat / 2.0;
                }
            }
            _ => {
                let steps = r.of(&[0.5, 0.5, 1.0, 1.5]);
                let up = r.of(&scale) + r.of(&[12.0, 24.0]);
                let mut n = Note::new(at + late, midi_hz(key + up), steps * beat * 0.95);
                n.level = 1.2 * hard;
                n.vibrato = if steps >= 1.0 { 0.25 } else { 0.0 };
                n.bend_from = if r.below(5) == 0 { -2.0 } else { 0.0 };
                notes.push(n);
                at += steps * beat;
            }
        }
    }
    notes.retain(|n| n.at_seconds < SECONDS - 0.2);
    notes
}

const SECONDS: f64 = 10.0;

fn amp(settings: &ChainSettings, pickup: Pickup, strings: &[f32]) -> Vec<f32> {
    let mut settings = *settings;
    settings.pickup.source = pickup;
    let mut chain = Chain::new(&settings, RATE, None);
    let (mut l, mut r) = (vec![0.0; strings.len()], vec![0.0; strings.len()]);
    chain.process(strings, &mut l, &mut r);
    l.iter().zip(&r).map(|(l, r)| (l + r) / 2.0).collect()
}

/// A few filters.
struct Eq(Vec<Coeffs>);

impl Eq {
    fn of(&self, x: &[f32]) -> Vec<f32> {
        let mut f: Vec<Biquad> = self.0.iter().map(|c| Biquad::new(*c)).collect();
        x.iter()
            .map(|x| f.iter_mut().fold(*x as f64, |y, f| f.tick(y)) as f32)
            .collect()
    }

    /// Other strings, another pick, another hand than the synth's.
    fn hand(r: &mut Random) -> Self {
        Self(vec![
            Coeffs::peak(r.between(700.0, 2500.0), r.between(-4.0, 4.0), 0.7, RATE),
            Coeffs::high_shelf(3000.0, r.between(-4.0, 4.0), RATE),
        ])
    }

    fn studio(r: &mut Random) -> Self {
        Self(vec![
            Coeffs::peak(r.between(200.0, 600.0), r.between(-3.0, 2.0), 0.7, RATE),
            Coeffs::high_shelf(5000.0, r.between(-2.0, 3.0), RATE),
            Coeffs::highpass(90.0, 0.7, RATE),
        ])
    }
}

/// The filters of a studio, a limiter and hiss.
fn master(x: &[f32], studio: &Eq, hiss: f64) -> Vec<f32> {
    let rms = (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
    let x: Vec<f32> = x.iter().map(|x| x / rms * 0.08).collect();
    let mut noise = Noise::new(5);
    studio
        .of(&x)
        .iter()
        .map(|y| ((*y as f64).tanh() + hiss * noise.sample()) as f32)
        .collect()
}

/// Difference of two sounds of the same riff in dB: of the average spectrum, and moment by
/// moment, which also sees how notes start, ring and break up.
fn compare(a: &[f32], b: &[f32]) -> [f64; 2] {
    let mean = |x: &[f32]| -> [f64; BANDS] {
        let m = Measures::of(x).expect("a riff is not silent");
        let power = |b: usize| m.bands.iter().map(|f| 10f64.powf(f[b] / 10.0)).sum::<f64>();
        let db: [f64; BANDS] = std::array::from_fn(|b| 10.0 * power(b).log10());
        // Nobody hears what lies far below the rest.
        let floor = db.iter().copied().fold(f64::MIN, f64::max) - 50.0;
        db.map(|x| x.max(floor))
    };
    let (ma, mb) = (mean(a), mean(b));
    let used = (0..BANDS).filter(|i| (95.0..6500.0).contains(&band_hz(*i)));
    let d: Vec<f64> = used.map(|i| mb[i] - ma[i]).collect();
    let mean = d.iter().sum::<f64>() / d.len() as f64;
    let power = d.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / d.len() as f64;
    [power.sqrt(), moments(a, b)]
}

/// The tones of the library that are of a kind.
fn pool(kind: usize) -> Vec<(String, ChainSettings)> {
    let mut pool = Vec::new();
    for preset in builtin() {
        for part in &preset.parts {
            let sounds = part.sounds();
            let c = part.chain;
            let british = matches!(c.amp.model, AmpModel::BritPlexi | AmpModel::Brit800);
            let fits = match kind {
                0 => sounds.contains(&Sound::Clean) && part.role != Role::Acoustic,
                1 => sounds.contains(&Sound::Crunch) && !british,
                2 => british && !sounds.contains(&Sound::Fuzz) && c.amp.gain >= 5.0,
                3 => sounds.contains(&Sound::Heavy) && !british,
                _ => sounds.contains(&Sound::Fuzz),
            };
            if fits && c.amp.on && c.cab.on && !c.pitch.on && !c.wah.on {
                let song = preset.key.rsplit('/').next().unwrap_or_default();
                pool.push((format!("{song} {}", part.id), c));
            }
        }
    }
    pool
}

fn rig(s: &ChainSettings) -> String {
    let pedal = if s.drive.on {
        format!("{} {:.0} + ", s.drive.model.id(), s.drive.drive)
    } else {
        String::new()
    };
    let (amp, cab) = (s.amp.model.id(), s.cab.model.id());
    format!("{pedal}{amp} {:.1} {cab}", s.amp.gain)
}

fn main() {
    let args = std::env::args().skip(1);
    let args: Vec<usize> = args.filter_map(|a| a.parse().ok()).collect();
    let arg = |i: usize, or: usize| args.get(i).copied().unwrap_or(or);
    let (set, count) = (arg(0, 0), arg(1, 3));
    let mine = Pickup::default();
    println!("Average spectrum and moment by moment, start -> found, in dB; kept back, seconds");
    for (kind, name) in KINDS.iter().enumerate() {
        if args.get(2).is_some_and(|k| *k != kind) {
            continue;
        }
        let pool = pool(kind);
        for own in [false, true] {
            // From the tone of the first start, or from another tone of the same kind.
            let from = if own { "same kind" } else { "default" };
            let mut sum = [0.0; 6];
            let mut verdicts = [0; 4];
            let (mut better, mut worse) = (0, 0);
            for n in 0..count {
                let mut r = Random::new((1000 * set + 100 * kind + n) as u32 + 7);
                // Every set has tones of its own.
                let pick = r.below(pool.len() / 8) * 8 + set % 8;
                let (key, mut truth) = pool[pick.min(pool.len() - 1)].clone();
                // Room and echo are not looked for, but they are on half of the recordings.
                if n % 2 == 0 {
                    (truth.reverb.on, truth.delay.on, truth.modulation.on) = (false, false, false);
                }
                let theirs = truth.pickup.target;
                let (hand, studio) = (Eq::hand(&mut r), Eq::studio(&mut r));
                let (riff, check) = (riff(kind, &mut r), riff(kind, &mut r));
                let start = if own {
                    pool[r.below(pool.len())].1
                } else {
                    ChainSettings::default()
                };
                let record = |notes: &[Note], hiss: f64| {
                    let strings = hand.of(&synth::play(notes, theirs, SECONDS, RATE));
                    master(&amp(&truth, theirs, &strings), &studio, hiss)
                };
                let (recording, wanted) = (record(&riff, 0.00015), record(&check, 0.0));
                let strings = synth::play(&check, mine, SECONDS, RATE);
                let far = |s: &ChainSettings| compare(&wanted, &amp(s, mine, &strings));

                let clock = std::time::Instant::now();
                let stop = AtomicBool::new(false);
                let from = Start {
                    settings: start,
                    ir: None,
                };
                let found = find(&recording, mine, from, &|_| {}, &stop);
                let found = found.expect("there is a riff");
                let seconds = clock.elapsed().as_secs_f64();
                let (was, is) = (far(&start), far(&found.settings));
                let offered = matches!(found.verdict, Verdict::Close | Verdict::Rough);
                let kept = if offered { is } else { was };
                let all = [was[0], is[0], kept[0], was[1], is[1], kept[1]];
                sum.iter_mut()
                    .zip(all)
                    .for_each(|(s, x)| *s += x / count as f64);
                verdicts[found.verdict as usize] += 1;
                let by = [is[0] - was[0], is[1] - was[1]];
                if offered {
                    better += usize::from(by[0] + by[1] < -0.5);
                    worse += usize::from(by[0] + by[1] > 0.5);
                }
                println!(
                    "{name:13}{key:38.36}{:5.1} ->{:5.1}  {:5.1} ->{:5.1}  {:5.1} ->{:5.1} {seconds:5.1}  {:10}{} <- {}",
                    was[0],
                    is[0],
                    was[1],
                    is[1],
                    found.before,
                    found.after,
                    format!("{:?}", found.verdict),
                    rig(&found.settings),
                    rig(&truth),
                );
            }
            println!(
                "{name:13}from {from:10}  found {:.1} -> {:.1}  {:.1} -> {:.1}  with the check {:.1}  {:.1}  close {} rough {} not closer {} clean {}  offered: better {better} worse {worse}\n",
                sum[0],
                sum[1],
                sum[3],
                sum[4],
                sum[2],
                sum[5],
                verdicts[0],
                verdicts[1],
                verdicts[2],
                verdicts[3],
            );
        }
    }
}
