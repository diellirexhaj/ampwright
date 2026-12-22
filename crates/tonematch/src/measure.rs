//! What a recorded guitar sounds like, in numbers: the level of every range of frequencies in
//! every moment.

use ampwright_engine::synth::Noise;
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

pub fn band_hz(band: usize) -> f64 {
    LOWEST * (band as f64 / PER_OCTAVE as f64).exp2()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Measures {
    /// Level of every band in every frame in dB, spread over the neighbours.
    pub bands: Vec<[f64; BANDS]>,
}

/// How far a note reaches into the bands next to it, in octaves. Two riffs never have the same
/// notes, so single harmonics must not be compared.
const REACH: f64 = 0.2;

pub(crate) fn db(power: f64) -> f64 {
    10.0 * power.max(1e-30).log10()
}

fn percentile(sorted: &[f64], at: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * at).round() as usize]
}

/// What a recording adds to a guitar: its own level, and hiss.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    level: f64,
    /// Power of the hiss in one bin.
    hiss: f64,
}

impl Room {
    pub fn of(recording: &[f32]) -> Self {
        // No guitar cabinet has anything to say above 10 kHz, so what is there in the quiet
        // moments is noise.
        let mut quiet: Vec<f64> = frames(recording)
            .iter()
            .map(|f| {
                let bins = &f[bin(10_000.0)..bin(14_000.0)];
                bins.iter().sum::<f64>() / bins.len() as f64
            })
            .collect();
        quiet.sort_by(f64::total_cmp);
        Self {
            level: rms(recording),
            hiss: if quiet.is_empty() {
                0.0
            } else {
                percentile(&quiet, 0.2)
            },
        }
    }

    /// A candidate, as if it had been recorded in the same way. Hiss fills the gaps between
    /// harmonics and hides the treble of a clean sound, so both sides need the same.
    pub fn record(&self, sound: &[f32]) -> Vec<f32> {
        let gain = self.level / rms(sound).max(1e-12);
        // A uniform noise of this height has this power in every bin behind the window.
        let height = (self.hiss * 8.0 * SIZE as f64).sqrt();
        let mut noise = Noise::new(11);
        sound
            .iter()
            .map(|x| (*x as f64 * gain + height * noise.sample()) as f32)
            .collect()
    }

    /// Level of the hiss in a band of [`Measures::bands`].
    pub fn hiss_db(&self, band: usize) -> f64 {
        db(self.hiss * KERNEL * REACH * band_hz(band) * SIZE as f64 / RATE)
    }
}

/// Width of a Gaussian of one octave in octaves, times ln 2: bins per Hz of the band's centre.
const KERNEL: f64 = 2.506_628 * std::f64::consts::LN_2;

pub(crate) fn rms(x: &[f32]) -> f64 {
    let power: f64 = x.iter().map(|x| (*x as f64).powi(2)).sum();
    (power / x.len().max(1) as f64).sqrt()
}

impl Measures {
    /// `None` when there is nothing to measure: silence, or less than a third of a second.
    pub fn of(sound: &[f32]) -> Option<Self> {
        let frames = frames(sound);
        let level = |f: &Vec<f64>| db(f[bin(90.0)..bin(6000.0)].iter().sum());
        if frames.len() < 12 || frames.iter().all(|f| level(f) < -90.0) {
            return None;
        }
        let reach = |hz: f64, by: f64| bin(hz * (by * REACH).exp2());
        let kernels: Vec<(usize, Vec<f64>)> = (0..BANDS)
            .map(|band| {
                let hz = band_hz(band);
                let from = reach(hz, -3.0).max(1);
                let bins = from..=reach(hz, 3.0);
                let far = |i: usize| (i as f64 * RATE / SIZE as f64 / hz).log2() / REACH;
                (from, bins.map(|i| (-0.5 * far(i).powi(2)).exp()).collect())
            })
            .collect();
        let bands = frames
            .iter()
            .map(|f| {
                std::array::from_fn(|band| {
                    let (from, kernel) = &kernels[band];
                    db(kernel.iter().zip(&f[*from..]).map(|(k, p)| k * p).sum())
                })
            })
            .collect();

        Some(Self { bands })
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

/// Compares two sounds of the same playing moment by moment, in dB. Unlike [`Measures`] this
/// also sees how notes start and ring. The overall level does not count.
pub fn moments(a: &[f32], b: &[f32]) -> f64 {
    const THIRDS: usize = 19;
    let bands = |sound: &[f32]| -> Vec<[f64; THIRDS]> {
        frames(sound)
            .iter()
            .map(|f| {
                std::array::from_fn(|i| {
                    let hz = 95.0 * (i as f64 / 3.0).exp2();
                    db(between(f, hz / 1.1225, hz * 1.1225))
                })
            })
            .collect()
    };
    let (a, b) = (bands(a), bands(b));
    let level = |f: &[f64; THIRDS]| f.iter().copied().fold(f64::MIN, f64::max);
    let loudest = a.iter().map(level).fold(f64::MIN, f64::max);
    let pairs = || a.iter().zip(&b).filter(|(a, _)| level(a) > loudest - 30.0);
    let all = |f: &dyn Fn(f64) -> f64| {
        // What lies far below everything else is not heard.
        let (mut sum, mut count) = (0.0, 0.0);
        for (a, b) in pairs() {
            // Up to the overall level both have the same floor.
            let (fa, fb) = (level(a) - 45.0, level(b) - 45.0);
            for (a, b) in a.iter().zip(b).filter(|(a, _)| **a > fa) {
                sum += f(b.max(fb) - a);
                count += 1.0;
            }
        }
        sum / f64::max(count, 1.0)
    };
    let offset = all(&|d| d.clamp(-60.0, 60.0));
    all(&|d| (d - offset).abs().min(30.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ampwright_engine::model::Pickup;
    use ampwright_engine::synth::hard_strums;

    #[test]
    fn loudness_does_not_count_but_a_filter_does() {
        let x = hard_strums(Pickup::default(), 6, RATE);
        let quiet: Vec<f32> = x.iter().map(|x| 0.01 * x).collect();
        assert!(moments(&x, &quiet) < 0.01);
        let mut last = 0.0;
        let dull: Vec<f32> = x
            .iter()
            .map(|x| {
                last += 0.1 * (x - last);
                last
            })
            .collect();
        assert!(moments(&x, &dull) > 3.0);
    }

    #[test]
    fn a_room_adds_its_hiss_and_its_level() {
        let mut noise = Noise::new(2);
        let strums = hard_strums(Pickup::default(), 6, RATE);
        let recording: Vec<f32> = strums
            .iter()
            .map(|x| 0.05 * x + 0.0005 * noise.sample() as f32)
            .collect();
        let copy = Room::of(&recording).record(&strums);
        assert!((rms(&copy) / rms(&recording) - 1.0).abs() < 0.02);
        let level = |x: &[f32]| db(Room::of(x).hiss);
        assert!((level(&copy) - level(&recording)).abs() < 1.0);
    }
}
