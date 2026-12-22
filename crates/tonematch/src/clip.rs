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
const FOREIGN: &str = "This is not an MP3 or WAV file, or it is damaged.";

/// Which part of the stereo picture is listened to. Two guitars are often on two sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Both,
    Left,
    Right,
}

impl Side {
    pub const ALL: [Self; 3] = [Self::Both, Self::Left, Self::Right];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Both => "Both sides",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

/// A stereo recording as it is in the file.
#[derive(Clone, Debug)]
pub struct Clip {
    left: Vec<f32>,
    right: Vec<f32>,
    rate: f64,
}

/// A place in a recording, in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub from: f64,
    pub length: f64,
}

/// Samples of all channels in turn, number of channels, samples per second.
type Sound = (Vec<f32>, usize, u32);

fn read_mp3(bytes: &[u8]) -> Result<Sound, String> {
    if !nanomp3::detect(bytes) {
        return Err(FOREIGN.into());
    }
    let mut reader = nanomp3::SliceReader::<f32>::new(bytes);
    let rate = reader.sample_rate();
    let channels = reader.channels().ok_or(FOREIGN)? as usize;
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
    let reader = hound::WavReader::new(bytes).map_err(|_| FOREIGN)?;
    let spec = reader.spec();
    let channels = spec.channels as usize;
    let most = LONGEST_SECONDS * spec.sample_rate as usize * channels;
    // Half a file is better than none here, too.
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .into_samples::<f32>()
            .take(most)
            .map_while(Result::ok)
            .collect(),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1i64 << (spec.bits_per_sample.clamp(1, 32) - 1)) as f32;
            let samples = reader.into_samples::<i32>().take(most);
            samples
                .map_while(Result::ok)
                .map(|s| s as f32 * scale)
                .collect()
        }
    };
    Ok((samples, channels, spec.sample_rate))
}

impl Clip {
    /// Reads MP3 and WAV. The error is a sentence for the player.
    pub fn load(path: &Path) -> Result<Self, String> {
        let closed = |e: std::io::Error| format!("The file could not be opened: {e}");
        let size = path.metadata().map_err(closed)?.len();
        if size > MOST_BYTES {
            return Err("The file is too large. Cut out the part with the guitar first.".into());
        }
        Self::read(&std::fs::read(path).map_err(closed)?)
    }

    /// Reads the content of a file.
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() {
            return Err("The file is empty.".into());
        }
        let (samples, channels, rate) = if bytes.starts_with(b"RIFF") {
            read_wav(bytes)?
        } else {
            read_mp3(bytes)?
        };
        if channels == 0 || !(8_000..=768_000).contains(&rate) {
            return Err(NO_SOUND.into());
        }
        let side = |n: usize| -> Vec<f32> {
            samples
                .chunks_exact(channels)
                .map(|frame| if frame[n].is_finite() { frame[n] } else { 0.0 })
                .collect()
        };
        let clip = Self {
            left: side(0),
            right: side(channels.min(2) - 1),
            rate: rate as f64,
        };
        let silent = |x: &[f32]| x.iter().all(|x| x.abs() < 1e-5);
        if silent(&clip.left) && silent(&clip.right) {
            return Err(NO_SOUND.into());
        }
        Ok(clip)
    }

    pub fn seconds(&self) -> f64 {
        self.left.len() as f64 / self.rate
    }

    /// Samples per second of [`Self::stereo`].
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Left and right at a place, for listening.
    pub fn stereo(&self, place: Place) -> (&[f32], &[f32]) {
        let at = |seconds: f64| ((seconds.max(0.0) * self.rate) as usize).min(self.left.len());
        let range = at(place.from)..at(place.from + place.length.max(0.0));
        (&self.left[range.clone()], &self.right[range])
    }

    fn mono(&self, place: Place, side: Side) -> Vec<f32> {
        let (left, right) = self.stereo(place);
        match side {
            Side::Both => left.iter().zip(right).map(|(l, r)| (l + r) / 2.0).collect(),
            Side::Left => left.to_vec(),
            Side::Right => right.to_vec(),
        }
    }

    /// The chosen place and side as one signal at 48 kHz, for [`crate::find`].
    pub fn excerpt(&self, place: Place, side: Side) -> Vec<f32> {
        resample(&self.mono(place, side), self.rate, RATE)
    }

    /// Whether the two sides are more than the same thing twice.
    pub fn is_stereo(&self) -> bool {
        let pairs = || self.left.iter().zip(&self.right);
        let difference: f32 = pairs().map(|(l, r)| (l - r).powi(2)).sum();
        let sum: f32 = pairs().map(|(l, r)| (l + r).powi(2)).sum();
        difference > 1e-3 * sum
    }

    /// Peaks of `count` equal pieces, for drawing.
    pub fn outline(&self, count: usize) -> Vec<f32> {
        let peak = |x: &[f32]| x.iter().fold(0f32, |p, x| p.max(x.abs()));
        let at = |i: usize| i * self.left.len() / count.max(1);
        (0..count)
            .map(|i| peak(&self.left[at(i)..at(i + 1)]).max(peak(&self.right[at(i)..at(i + 1)])))
            .collect()
    }

    /// How much there is besides a guitar at a place: 0 is a guitar on its own, 1 a full band.
    pub fn company(&self, place: Place, side: Side) -> f64 {
        let pieces = self.pieces(place, side);
        company(&pieces).0
    }

    /// The place of this length with the least besides a guitar.
    pub fn quietest_company(&self, side: Side, length: f64) -> Place {
        let whole = Place {
            from: 0.0,
            length: self.seconds(),
        };
        if whole.length <= length {
            return whole;
        }
        let pieces = self.pieces(whole, side);
        let count = ((length * self.rate / PIECE as f64) as usize).clamp(1, pieces.len().max(1));
        let all: Vec<(f64, f64)> = pieces.windows(count).map(company).collect();
        let loudest = all.iter().fold(0.0, |m, x| f64::max(m, x.1));
        let best = all
            .iter()
            .enumerate()
            // Not the silence before the song.
            .filter(|(_, x)| x.1 > loudest * 0.01)
            .min_by(|(_, a), (_, b)| a.0.total_cmp(&b.0));
        Place {
            from: best.map_or(0.0, |(i, _)| (i * PIECE) as f64 / self.rate),
            length,
        }
    }

    /// Power below, within and above the range of a guitar for one piece after another.
    ///
    /// A guitar cabinet has next to nothing above 8 kHz, where cymbals and the breath of a singer
    /// are. Kick and bass go lower than a guitar. The border has to be this low, because palm
    /// mutes on a string tuned down reach well below 70 Hz.
    fn pieces(&self, place: Place, side: Side) -> Vec<[f64; 3]> {
        let sound = self.mono(place, side);
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(PIECE);
        let mut input = fft.make_input_vec();
        let mut output = fft.make_output_vec();
        sound
            .as_chunks::<PIECE>()
            .0
            .iter()
            .map(|piece| {
                for (i, (x, s)) in input.iter_mut().zip(piece).enumerate() {
                    let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / PIECE as f32).cos();
                    *x = s * w;
                }
                fft.process(&mut input, &mut output)
                    .expect("buffer sizes come from the plan");
                let power = |from: f64, to: f64| -> f64 {
                    let bin = |hz: f64| ((hz * PIECE as f64 / self.rate) as usize).min(PIECE / 2);
                    let bins = &output[bin(from)..bin(to)];
                    bins.iter().map(|c| c.norm_sqr() as f64).sum()
                };
                [
                    power(25.0, 50.0),
                    power(80.0, 6000.0),
                    power(8500.0, 15_000.0),
                ]
            })
            .collect()
    }
}

/// Samples that [`Clip::pieces`] looks at together.
const PIECE: usize = 8192;

/// See [`Clip::company`]; and how much guitar there is.
fn company(pieces: &[[f64; 3]]) -> (f64, f64) {
    let sum = |n: usize| pieces.iter().map(|p| p[n]).sum::<f64>();
    let (below, guitar, above) = (sum(0), sum(1), sum(2));
    let part = |x: f64, clean: f64, full: f64| {
        let db = 10.0 * (x / guitar.max(1e-12)).max(1e-12).log10();
        ((db - clean) / (full - clean)).clamp(0.0, 1.0)
    };
    // Tones of the library that play alone have at most -18 dB below, with palm mutes on a low A,
    // and -39 dB above. Turned up until it clips, a guitar gets to -26 dB above.
    let company = part(below, -30.0, -2.0).max(part(above, -36.0, -12.0));
    (company, guitar)
}
