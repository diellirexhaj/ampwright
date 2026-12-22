//! Measures tones and says which other one comes closest, to find tones that are muddy, fizzy
//! or only copies of each other. Numbers do not replace ears, but they find mistakes.

use crate::Result;
use crate::demo::phrase_of;
use crate::presets::{collect, origin};
use ampwright_engine::chain::Chain;
use ampwright_engine::dsp::spectrum::{amplitude_spectrum, tone_level};
use ampwright_engine::dsp::{db_to_gain, gain_to_db};
use ampwright_engine::loudness::integrated_lufs;
use ampwright_engine::model::ChainSettings;
use ampwright_engine::pickup::strum_volts;
use ampwright_engine::synth::{Noise, play};
use ampwright_presets::{Part, Preset, read};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{f64::consts::TAU, thread};

const RATE: f64 = 48_000.0;
/// Thirds of an octave from 80 Hz to 10 kHz.
const BANDS: usize = 22;
const LOWEST_BAND: f64 = 80.0;
/// Bands that are this far below the loudest one cannot be told apart.
const FLOOR_DB: f64 = 40.0;
/// Hiss of a good interface and a quiet guitar, in volts.
const HISS_VOLTS: f64 = 30e-6;
/// Two tones that are nearer than this are nearly the same tone with two names.
const TOO_CLOSE: f64 = 2.5;

struct Measured {
    name: String,
    sounds: String,
    settings: ChainSettings,
    /// Spectrum of the phrase at equal loudness, in dB.
    bands: [f64; BANDS],
    centre_hz: f64,
    /// Harmonics that amp and pedals add to one steady note, in percent of it.
    harmonics: f64,
    /// How much of 12 dB less from the guitar is swallowed. 0 is clean.
    squash_db: f64,
    /// Share of the sound below 120 Hz, from 160 to 400 Hz and above 5 kHz, in dB.
    boom_db: f64,
    mud_db: f64,
    fizz_db: f64,
    /// Hiss while a note rings, against the phrase.
    hiss_db: f64,
}

type Stereo = (Vec<f32>, Vec<f32>);

fn run(settings: &ChainSettings, input: &[f32]) -> Stereo {
    let mut chain = Chain::new(settings, RATE, None);
    let (mut left, mut right) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    chain.process(input, &mut left, &mut right);
    (left, right)
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// Amp and pedals alone, without anything that changes over time or colours the harmonics.
fn bare(mut s: ChainSettings) -> ChainSettings {
    s.gate.on = false;
    s.sustain.on = false;
    s.pitch.on = false;
    s.wah.on = false;
    s.cab.on = false;
    s.eq_on = false;
    s.modulation.on = false;
    s.delay.on = false;
    s.reverb.on = false;
    s
}

/// Total harmonic distortion of a note as hard as in a riff.
fn harmonics(s: &ChainSettings) -> f64 {
    const HZ: f64 = 220.0;
    let volts = 0.35 * strum_volts(s.pickup.target);
    let sine: Vec<f32> = (0..24_000)
        .map(|n| (volts * (TAU * HZ * n as f64 / RATE).sin()) as f32)
        .collect();
    let out: Vec<f64> = run(&bare(*s), &sine).0[12_000..]
        .iter()
        .map(|x| *x as f64)
        .collect();
    let level = |k: usize| db_to_gain(tone_level(&out, HZ * k as f64, RATE));
    let added: f64 = (2..30).map(|k| level(k).powi(2)).sum();
    100.0 * (added / (added + level(1).powi(2))).sqrt()
}

fn measure(preset: &Preset, part: &Part) -> Measured {
    let mut s = part.chain;
    s.pickup.source = s.pickup.target;
    s.level_db = 0.0;
    s.makeup_db = 0.0;
    let (notes, seconds) = phrase_of(preset, part);
    let guitar = play(&notes, s.pickup.source, seconds, RATE);
    let loud = run(&s, &guitar);
    let lufs = |x: &Stereo| integrated_lufs(&x.0, &x.1, RATE).unwrap_or(-70.0);
    let level = lufs(&loud);

    const WINDOW: usize = 8192;
    let mut power = vec![0.0; WINDOW / 2];
    for side in [&loud.0, &loud.1] {
        for part in side.as_chunks::<WINDOW>().0 {
            let part: Vec<f64> = part.iter().map(|x| *x as f64).collect();
            for (sum, level) in power.iter_mut().zip(amplitude_spectrum(&part)) {
                *sum += level * level;
            }
        }
    }
    let hz = |bin: usize| bin as f64 * RATE / WINDOW as f64;
    let between = |low: f64, high: f64| -> f64 {
        let bins = power.iter().enumerate();
        let inside = bins.filter(|(i, _)| (low..high).contains(&hz(*i)));
        inside.map(|(_, p)| p).sum::<f64>().max(1e-30)
    };
    let all = between(20.0, 20_000.0);
    let share = |low, high| 10.0 * (between(low, high) / all).log10();
    let edge = |band: usize| LOWEST_BAND * ((band as f64 - 0.5) / 3.0).exp2();
    let windows = 2.0 * (loud.0.len() / WINDOW).max(1) as f64;
    let mut bands = [0.0; BANDS];
    for (i, band) in bands.iter_mut().enumerate() {
        *band = 10.0 * (between(edge(i), edge(i + 1)) / windows).log10() - level;
    }
    let top = bands.iter().copied().fold(f64::MIN, f64::max);
    bands.iter_mut().for_each(|b| *b = b.max(top - FLOOR_DB));
    let weighted: f64 = power.iter().enumerate().map(|(i, p)| hz(i) * p).sum();

    let soft: Vec<f32> = guitar
        .iter()
        .map(|x| x * db_to_gain(-12.0) as f32)
        .collect();
    let mut open = s;
    open.gate.on = false;
    let squash_db = 12.0 - (lufs(&run(&open, &guitar)) - lufs(&run(&open, &soft)));
    let mut noise = Noise::new(7);
    // Uniform noise has 1/sqrt(3) of its peak.
    let peak = HISS_VOLTS * 3f64.sqrt();
    let hiss: Vec<f32> = (0..48_000)
        .map(|_| (peak * noise.sample()) as f32)
        .collect();
    let hiss = rms(&run(&open, &hiss).0[24_000..]);
    let sounds: Vec<&str> = part.sounds().iter().map(|s| s.id()).collect();
    Measured {
        name: format!("{}#{}", preset.key, part.id),
        sounds: sounds.join("+"),
        settings: s,
        bands,
        centre_hz: weighted / power.iter().sum::<f64>().max(1e-30),
        harmonics: harmonics(&s),
        squash_db,
        boom_db: share(20.0, 120.0),
        mud_db: share(160.0, 400.0),
        fizz_db: share(5000.0, 20_000.0),
        hiss_db: gain_to_db(hiss / rms(&loud.0).max(1e-9)),
    }
}

/// How differently two tones sound, very roughly in dB. Spectrum and distortion are measured,
/// echoes and movement are compared by their settings.
fn distance(a: &Measured, b: &Measured) -> f64 {
    let bands = a.bands.iter().zip(&b.bands);
    let bands = bands.map(|(a, b)| (a - b).powi(2)).sum::<f64>() / BANDS as f64;
    let (s, t) = (&a.settings, &b.settings);
    let wet = |on: bool, amount: f32| if on { amount as f64 } else { 0.0 };
    let reverb = |s: &ChainSettings| wet(s.reverb.on, s.reverb.mix * s.reverb.decay_s.sqrt());
    let echo = |s: &ChainSettings| wet(s.delay.on, s.delay.mix * (1.0 + s.delay.feedback));
    let turning = |s: &ChainSettings| {
        let m = s.modulation;
        wet(m.on, (m.mix * m.depth / 10.0).sqrt())
    };
    let mut space = (10.0 * (reverb(s) - reverb(t))).powi(2) + (12.0 * (echo(s) - echo(t))).powi(2);
    if s.delay.on && t.delay.on {
        let ratio = (s.delay.time_ms / t.delay.time_ms).log2().abs() as f64;
        space += (10.0 * echo(s).min(echo(t)) * ratio.min(2.0)).powi(2);
    }
    space += if s.modulation.on && t.modulation.on && s.modulation.kind != t.modulation.kind {
        (4.0 * turning(s).max(turning(t))).powi(2)
    } else {
        (8.0 * (turning(s) - turning(t))).powi(2)
    };
    for (one, other) in [
        (s.sustain.on, t.sustain.on),
        (s.pitch.on, t.pitch.on),
        (s.wah.on, t.wah.on),
    ] {
        space += if one != other { 9.0 } else { 0.0 };
    }
    let dirt = ((a.harmonics - b.harmonics) / 5.0).powi(2);
    let feel = ((a.squash_db - b.squash_db) / 2.0).powi(2);
    (bands + dirt + feel + space).sqrt()
}

/// Measures the general tones, or every tone whose key begins with `start`, and compares each
/// with all others and with the general tones.
pub fn compare(folder: &Path, start: &str) -> Result<bool> {
    let mut files = Vec::new();
    collect(folder, folder, &mut files)?;
    let mut jobs = Vec::new();
    for file in &files {
        let general = !file.key.starts_with("songs/");
        let shown = file.key.starts_with(start) && (general || !start.is_empty());
        if shown || general {
            let preset = read(&file.text, &file.key, origin(&file.key))
                .map_err(|e| format!("{}: {e}", file.path.display()))?;
            for part in 0..preset.parts.len() {
                jobs.push((preset.clone(), part, shown));
            }
        }
    }
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    let threads = thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((preset, part, shown)) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let numbers = measure(preset, &preset.parts[*part]);
                    done.lock()
                        .expect("no thread panics")
                        .push((numbers, *shown));
                }
            });
        }
    });
    let mut tones = done.into_inner()?;
    tones.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    println!(
        "{:<52} {:<14} {:>5} {:>6} {:>6} {:>5} {:>5} {:>5} {:>5}  {:>4} nearest",
        "tone", "sound", "harm%", "squash", "centre", "boom", "mud", "fizz", "hiss", "dist"
    );
    let mut close = 0;
    for (tone, _) in tones.iter().filter(|t| t.1) {
        let others = tones.iter().filter(|o| o.0.name != tone.name);
        let nearest = others
            .map(|o| (distance(tone, &o.0), &o.0.name))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (far, name) = nearest.unwrap_or((99.0, &tone.name));
        println!(
            "{:<52} {:<14} {:>5.1} {:>6.1} {:>6.0} {:>5.0} {:>5.0} {:>5.0} {:>5.0}  {far:>4.1} {name}",
            tone.name,
            tone.sounds,
            tone.harmonics,
            tone.squash_db,
            tone.centre_hz,
            tone.boom_db,
            tone.mud_db,
            tone.fizz_db,
            tone.hiss_db,
        );
        close += (far < TOO_CLOSE) as usize;
    }
    println!("{close} tones are closer than {TOO_CLOSE} to another one");
    Ok(true)
}
