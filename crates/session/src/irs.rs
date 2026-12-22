//! The player's own impulse responses.

use ampwright_engine::cab::prepare_user_ir;
use hound::{SampleFormat, WavReader};
use std::collections::HashMap;
use std::fmt;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// Far more than any impulse response needs.
pub const MAX_IR_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IrError {
    TooLarge,
    Unreadable(String),
    Empty,
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(
                f,
                "the file is larger than {} MB",
                MAX_IR_BYTES / 1024 / 1024
            ),
            Self::Unreadable(e) => write!(f, "not a readable WAV file: {e}"),
            Self::Empty => f.write_str("the file contains no sound"),
        }
    }
}

impl std::error::Error for IrError {}

struct Response {
    samples: Vec<f32>,
    rate: f64,
}

/// Loaded responses by number, and their versions for the sample rates in use.
#[derive(Default)]
pub(crate) struct IrStore {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    loaded: Vec<Response>,
    prepared: HashMap<(u32, u64), Arc<Vec<f32>>>,
}

impl IrStore {
    /// Reads a file and returns its number, which is never 0.
    pub fn load(&self, path: &Path) -> Result<u32, IrError> {
        let response = read_wav(path)?;
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.loaded.push(response);
        Ok(inner.loaded.len() as u32)
    }

    pub fn prepared(&self, id: u32, rate: f64) -> Option<Arc<Vec<f32>>> {
        let index = (id as usize).checked_sub(1)?;
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (id, rate.to_bits());
        if let Some(ir) = inner.prepared.get(&key) {
            return Some(ir.clone());
        }
        let source = inner.loaded.get(index)?;
        let ir = Arc::new(prepare_user_ir(&source.samples, source.rate, rate));
        inner.prepared.insert(key, ir.clone());
        Some(ir)
    }
}

/// First channel of a WAV file of any usual format.
fn read_wav(path: &Path) -> Result<Response, IrError> {
    let unreadable = |e: &dyn fmt::Display| IrError::Unreadable(e.to_string());
    let file = std::fs::File::open(path).map_err(|e| unreadable(&e))?;
    if file.metadata().map_err(|e| unreadable(&e))?.len() > MAX_IR_BYTES {
        return Err(IrError::TooLarge);
    }
    let reader = WavReader::new(std::io::BufReader::new(file.take(MAX_IR_BYTES)))
        .map_err(|e| unreadable(&e))?;
    let spec = reader.spec();
    if spec.channels == 0 || !(8_000..=768_000).contains(&spec.sample_rate) {
        return Err(IrError::Unreadable("unusual format".into()));
    }
    let channels = spec.channels as usize;
    // Ten seconds; the engine uses the first part of it.
    let keep = spec.sample_rate as usize * 10;
    let samples: Result<Vec<f32>, hound::Error> = match spec.sample_format {
        SampleFormat::Float => reader
            .into_samples::<f32>()
            .step_by(channels)
            .take(keep)
            .collect(),
        SampleFormat::Int => {
            let scale = 1.0 / (1i64 << (spec.bits_per_sample.clamp(1, 32) - 1)) as f32;
            reader
                .into_samples::<i32>()
                .step_by(channels)
                .take(keep)
                .map(|s| s.map(|s| s as f32 * scale))
                .collect()
        }
    };
    let mut samples = samples.map_err(|e| unreadable(&e))?;
    samples
        .iter_mut()
        .filter(|s| !s.is_finite())
        .for_each(|s| *s = 0.0);
    if samples.iter().all(|s| s.abs() < 1e-7) {
        return Err(IrError::Empty);
    }
    Ok(Response {
        samples,
        rate: spec.sample_rate as f64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use hound::{WavSpec, WavWriter};

    fn write(path: &Path, bits: u16, format: SampleFormat, samples: &[f32]) {
        let spec = WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: bits,
            sample_format: format,
        };
        let mut w = WavWriter::create(path, spec).unwrap();
        for s in samples {
            for v in [*s, 0.0] {
                match format {
                    SampleFormat::Float => w.write_sample(v).unwrap(),
                    SampleFormat::Int => {
                        let full = ((1i64 << (bits - 1)) - 1) as f32;
                        w.write_sample((v * full) as i32).unwrap();
                    }
                }
            }
        }
        w.finalize().unwrap();
    }

    #[test]
    fn usual_formats_are_read_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ir.wav");
        let signal = [0.5, -0.25, 0.125, 0.0];
        for (bits, format) in [
            (16, SampleFormat::Int),
            (24, SampleFormat::Int),
            (32, SampleFormat::Int),
            (32, SampleFormat::Float),
        ] {
            write(&path, bits, format, &signal);
            let ir = read_wav(&path).unwrap();
            for (a, b) in ir.samples.iter().zip(signal) {
                assert!((a - b).abs() < 1e-4, "{bits} {format:?}: {a} {b}");
            }
        }
        let store = IrStore::default();
        let id = store.load(&path).unwrap();
        assert!(!store.prepared(id, 96_000.0).unwrap().is_empty());
        assert!(store.prepared(0, 48_000.0).is_none());
        assert!(store.prepared(99, 48_000.0).is_none());
    }

    #[test]
    fn broken_files_give_a_message() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ir.wav");
        assert!(matches!(read_wav(&path), Err(IrError::Unreadable(_))));
        std::fs::write(&path, b"RIFF\xff\xff\xff\xffWAVEfmt ").unwrap();
        assert!(matches!(read_wav(&path), Err(IrError::Unreadable(_))));
        write(&path, 16, SampleFormat::Int, &[0.0; 100]);
        assert!(matches!(read_wav(&path), Err(IrError::Empty)));
        // A header that promises more than there is.
        write(&path, 16, SampleFormat::Int, &[0.5; 100]);
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..60]).unwrap();
        let _ = read_wav(&path);
    }
}
