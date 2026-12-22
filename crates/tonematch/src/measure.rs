//! What a recorded guitar sounds like, in numbers.
//!
//! Two groups of numbers describe a tone. The *spectrum* says how much there is of every
//! frequency; a filter can change that at will. The *character* says how the sound is built:
//! whether the gaps between the harmonics are filled, how evenly the notes ring on, how spiky
//! the wave is. Distortion shapes the character and no filter can undo it, so the character
//! picks the amp and its gain, and the spectrum is corrected afterwards.

use ampwright_engine::dsp::filters::{Biquad, Coeffs};
use realfft::RealFftPlanner;

pub const RATE: f64 = 48_000.0;
const SIZE: usize = 4096;
const HOP: usize = 1024;

/// Bands per octave of the spectrum.
pub const PER_OCTAVE: usize = 6;
/// Lowest band centre in Hz.
pub const LOWEST: f64 = 70.0;
/// 70 Hz to 9 kHz.
pub const BANDS: usize = 43;

/// Edges of the broad bands in which the character is measured.
const EDGES: [f64; 7] = [90.0, 250.0, 500.0, 1000.0, 2000.0, 3500.0, 6000.0];
const BROAD: usize = EDGES.len() - 1;
/// Gaps between harmonics, evenness and spikiness for every broad band, and how much the
/// treble follows the level.
pub const CHARACTER: usize = 3 * BROAD + 1;

pub fn band_hz(band: usize) -> f64 {
    LOWEST * (band as f64 / PER_OCTAVE as f64).exp2()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Measures {
    /// Level of every band in dB. Only the differences between bands mean something.
    pub spectrum: [f64; BANDS],
    pub character: [f64; CHARACTER],
}

fn db(power: f64) -> f64 {
    10.0 * power.max(1e-30).log10()
}

fn percentile(sorted: &[f64], at: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * at).round() as usize]
}

impl Measures {
    /// `None` when there is nothing to measure: silence, or less than a third of a second.
    pub fn of(sound: &[f32]) -> Option<Self> {
        let frames = frames(sound);
        let level = |f: &Vec<f64>| db(f[bin(90.0)..bin(6000.0)].iter().sum());
        let levels: Vec<f64> = frames.iter().map(level).collect();
        let mut sorted = levels.clone();
        sorted.sort_by(f64::total_cmp);
        if sorted.len() < 12 {
            return None;
        }
        let loud = percentile(&sorted, 0.95);
        if loud < -110.0 {
            return None;
        }
        // Pauses and dying notes say more about the player than about the amp.
        let active: Vec<usize> = (0..frames.len())
            .filter(|i| levels[*i] > loud - 26.0)
            .collect();

        let spectrum = std::array::from_fn(|band| {
            let half = (0.5 / PER_OCTAVE as f64).exp2();
            let (a, b) = (band_hz(band) / half, band_hz(band) * half);
            db(active
                .iter()
                .map(|i| between(&frames[*i], a, b))
                .sum::<f64>()
                / active.len() as f64)
        });

        let mut character = [0.0; CHARACTER];
        let mut tracks: Vec<Vec<f64>> = Vec::new();
        for b in 0..BROAD {
            let (from, to) = (bin(EDGES[b]), bin(EDGES[b + 1]));
            let mut gaps = 0.0;
            let mut track = Vec::with_capacity(active.len());
            for i in &active {
                let bins = &frames[*i][from..to];
                let mean = bins.iter().sum::<f64>() / bins.len() as f64;
                let geometric = bins.iter().map(|p| db(*p)).sum::<f64>() / bins.len() as f64;
                gaps += geometric - db(mean);
                track.push(db(mean));
            }
            character[b] = gaps / active.len() as f64;
            let mut t = track.clone();
            t.sort_by(f64::total_cmp);
            character[BROAD + b] = percentile(&t, 0.9) - percentile(&t, 0.35);
            tracks.push(track);
        }
        for (b, spiky) in spikes(sound, &active).into_iter().enumerate() {
            character[2 * BROAD + b] = spiky;
        }
        character[3 * BROAD] = slope(&tracks[1], &tracks[4]);
        Some(Self {
            spectrum,
            character,
        })
    }
}

fn bin(hz: f64) -> usize {
    (hz * SIZE as f64 / RATE).round() as usize
}

/// Power between two frequencies, with the bins at the edges counted in part.
fn between(frame: &[f64], a: f64, b: f64) -> f64 {
    let at = |hz: f64| hz * SIZE as f64 / RATE + 0.5;
    let (a, b) = (at(a), at(b));
    (a as usize..=b as usize)
        .filter(|i| *i < frame.len())
        .map(|i| frame[i] * ((i + 1) as f64).min(b).max(i as f64) - frame[i] * (i as f64).max(a))
        .sum()
}

/// Power spectra of overlapping pieces.
fn frames(sound: &[f32]) -> Vec<Vec<f64>> {
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(SIZE);
    let window: Vec<f64> = (0..SIZE)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / SIZE as f64).cos())
        .collect();
    let mut input = fft.make_input_vec();
    let mut output = fft.make_output_vec();
    let mut scratch = fft.make_scratch_vec();
    sound
        .windows(SIZE)
        .step_by(HOP)
        .map(|piece| {
            for ((x, s), w) in input.iter_mut().zip(piece).zip(&window) {
                *x = *s as f64 * w;
            }
            fft.process_with_scratch(&mut input, &mut output, &mut scratch)
                .expect("buffer sizes come from the plan");
            output
                .iter()
                .map(|c| c.norm_sqr() / (SIZE * SIZE) as f64)
                .collect()
        })
        .collect()
}

/// Peak in relation to the average, in dB, for every broad band.
fn spikes(sound: &[f32], active: &[usize]) -> [f64; BROAD] {
    std::array::from_fn(|b| {
        let (from, to) = (EDGES[b], EDGES[b + 1]);
        let center = (from * to).sqrt();
        let q = center / (to - from);
        let mut filters = [Biquad::new(Coeffs::bandpass(center, q, RATE)); 2];
        let band: Vec<f64> = sound
            .iter()
            .map(|x| filters.iter_mut().fold(*x as f64, |x, f| f.tick(x)))
            .collect();
        let sum: f64 = active
            .iter()
            .map(|i| {
                let piece = &band[i * HOP..i * HOP + SIZE];
                let power = piece.iter().map(|x| x * x).sum::<f64>() / SIZE as f64;
                let peak = piece.iter().fold(0f64, |p, x| p.max(x * x));
                db(peak) - db(power)
            })
            .sum();
        sum / active.len() as f64
    })
}

/// How many dB `y` moves for one dB of `x`.
fn slope(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let both: f64 = x.iter().zip(y).map(|(x, y)| (x - mx) * (y - my)).sum();
    let own: f64 = x.iter().map(|x| (x - mx).powi(2)).sum();
    both / own.max(1e-9)
}
