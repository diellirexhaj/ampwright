//! Recordings: reading files, choosing a side of the stereo picture and finding the place
//! where a guitar plays on its own.

use crate::measure::RATE;
use ampwright_engine::dsp::resample::resample;
use realfft::RealFftPlanner;
use std::path::Path;

/// Nobody needs more to find a tone, and it keeps a wrong file from filling the memory.
const LONGEST_SECONDS: usize = 900;
/// Fifteen minutes in the best quality that is in use.
const MOST_BYTES: u64 = 600 << 20;
const NO_SOUND: &str = "There is no sound in this file.";

/// Samples of all channels in turn, number of channels, samples per second.
type Sound = (Vec<f32>, usize, u32);

fn read_mp3(bytes: &[u8]) -> Result<Sound, String> {
    let foreign = "This is not an MP3 or WAV file, or it is damaged.";
    if !nanomp3::detect(bytes) {
        return Err(foreign.into());
    }
    let mut reader = nanomp3::SliceReader::<f32>::new(bytes);
    let rate = reader.sample_rate();
    let channels = reader.channels().ok_or(foreign)? as usize;
    let most = LONGEST_SECONDS * rate as usize * channels;
    let mut samples = Vec::new();
    // Half a file is better than none.
    while let Ok(Some(frame)) = reader.read_frame() {
        samples.extend_from_slice(frame);
        if samples.len() >= most {
            break;
        }
    }
    Ok((samples, channels, rate))
}

fn read_wav(bytes: &[u8]) -> Result<Sound, String> {
    let foreign = |e: hound::Error| format!("The WAV file could not be read: {e}");
    let reader = hound::WavReader::new(bytes).map_err(foreign)?;
    let spec = reader.spec();
    let channels = spec.channels as usize;
    let most = LONGEST_SECONDS * spec.sample_rate as usize * channels;
    let samples: Result<Vec<f32>, _> = match spec.sample_format {
        hound::SampleFormat::Float => reader.into_samples::<f32>().take(most).collect(),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1i64 << (spec.bits_per_sample.clamp(1, 32) - 1)) as f32;
            let samples = reader.into_samples::<i32>().take(most);
            samples.map(|s| s.map(|s| s as f32 * scale)).collect()
        }
    };
    Ok((samples.map_err(foreign)?, channels, spec.sample_rate))
}

/// Which part of the stereo picture is listened to. Two guitars are often on two sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Both,
    Left,
    Right,
    /// What only one side has: guitars at the edges, without singer, bass and snare.
    Edges,
}

/// A stereo recording at 48 kHz.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

/// A place in a recording, and how much there is besides the guitar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub from_seconds: f64,
    pub seconds: f64,
    /// 0 is a guitar on its own, 1 a full band.
    pub company: f64,
}

impl Clip {
    /// Reads MP3 and WAV. The error is a sentence for the player.
    pub fn load(path: &Path) -> Result<Self, String> {
        let closed = |e: std::io::Error| format!("The file could not be opened: {e}");
        let size = path.metadata().map_err(closed)?.len();
        if size > MOST_BYTES {
            return Err("The file is too large. Cut out the part with the guitar first.".into());
        }
        let bytes = std::fs::read(path).map_err(closed)?;
        let (samples, channels, rate) = if bytes.starts_with(b"RIFF") {
            read_wav(&bytes)?
        } else {
            read_mp3(&bytes)?
        };
        if samples.is_empty() || channels == 0 || !(8_000..=768_000).contains(&rate) {
            return Err(NO_SOUND.into());
        }
        let side = |n: usize| -> Vec<f32> {
            samples
                .chunks_exact(channels)
                .map(|frame| frame[n])
                .collect()
        };
        Ok(Self::from_samples(
            &side(0),
            &side(channels.min(2) - 1),
            rate as f64,
        ))
    }

    pub fn from_samples(left: &[f32], right: &[f32], rate: f64) -> Self {
        let convert = |x: &[f32]| {
            let clean: Vec<f32> = x
                .iter()
                .map(|x| if x.is_finite() { *x } else { 0.0 })
                .collect();
            if rate == RATE {
                clean
            } else {
                resample(&clean, rate, RATE)
            }
        };
        Self {
            left: convert(left),
            right: convert(right),
        }
    }

    pub fn seconds(&self) -> f64 {
        self.left.len() as f64 / RATE
    }

    /// The chosen place and side as one signal.
    pub fn excerpt(&self, place: Place, side: Side) -> Vec<f32> {
        let from = ((place.from_seconds.max(0.0) * RATE) as usize).min(self.left.len());
        let to = (from + (place.seconds.max(0.0) * RATE) as usize).min(self.left.len());
        let pairs = self.left[from..to].iter().zip(&self.right[from..to]);
        pairs
            .map(|(l, r)| match side {
                Side::Both => (l + r) / 2.0,
                Side::Left => *l,
                Side::Right => *r,
                Side::Edges => (l - r) / 2.0,
            })
            .collect()
    }

    /// The places of this length with the least besides a guitar, best first, at most `count`
    /// that do not overlap.
    ///
    /// A guitar cabinet has next to nothing below 70 Hz and above 8 kHz. Kick and bass live
    /// below, cymbals and the breath of a singer above.
    pub fn places(&self, side: Side, seconds: f64, count: usize) -> Vec<Place> {
        const SIZE: usize = 8192;
        let whole = Place {
            from_seconds: 0.0,
            seconds: self.seconds(),
            company: 0.0,
        };
        let sound = self.excerpt(whole, side);
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(SIZE);
        let mut input = fft.make_input_vec();
        let mut output = fft.make_output_vec();
        let mut pieces = Vec::new();
        for piece in sound.chunks_exact(SIZE) {
            for (i, (x, s)) in input.iter_mut().zip(piece).enumerate() {
                let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos();
                *x = s * w;
            }
            fft.process(&mut input, &mut output)
                .expect("buffer sizes come from the plan");
            let power = |from: f64, to: f64| -> f64 {
                let bin = |hz: f64| (hz * SIZE as f64 / RATE) as usize;
                output[bin(from)..bin(to)]
                    .iter()
                    .map(|c| c.norm_sqr() as f64)
                    .sum()
            };
            pieces.push([
                power(25.0, 68.0),
                power(80.0, 6000.0),
                power(8500.0, 15_000.0),
            ]);
        }
        let length = ((seconds * RATE / SIZE as f64) as usize).clamp(1, pieces.len().max(1));
        let sum = |p: &[[f64; 3]]| {
            p.iter()
                .fold([0.0; 3], |s, x| [s[0] + x[0], s[1] + x[1], s[2] + x[2]])
        };
        let loudest = pieces
            .windows(length)
            .map(|w| sum(w)[1])
            .fold(0.0, f64::max);
        let mut found: Vec<Place> = pieces
            .windows(length)
            .enumerate()
            .filter_map(|(i, w)| {
                let [below, guitar, above] = sum(w);
                // Not the silence before the song.
                if guitar <= loudest * 0.003 {
                    return None;
                }
                let part = |x: f64, clean: f64, full: f64| {
                    let db = 10.0 * (x / guitar).max(1e-12).log10();
                    ((db - clean) / (full - clean)).clamp(0.0, 1.0)
                };
                Some(Place {
                    from_seconds: (i * SIZE) as f64 / RATE,
                    seconds: (length * SIZE) as f64 / RATE,
                    company: part(below, -32.0, -8.0).max(part(above, -46.0, -24.0)),
                })
            })
            .collect();
        found.sort_by(|a, b| a.company.total_cmp(&b.company));
        let mut best: Vec<Place> = Vec::new();
        for p in found {
            let apart = |b: &Place| (b.from_seconds - p.from_seconds).abs() >= p.seconds;
            if best.len() < count && best.iter().all(apart) {
                best.push(p);
            }
        }
        best
    }
}
