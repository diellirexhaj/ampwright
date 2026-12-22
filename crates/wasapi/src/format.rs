//! Samples as the devices want them.

use windows::Win32::Media::Audio::{WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVEFORMATEXTENSIBLE_0};
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};

/// The container of one sample. 24 bits in 32 are 32 bits whose last byte does not matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    F32,
    I32,
    I24,
    I16,
}

impl Kind {
    pub fn bytes(self) -> usize {
        match self {
            Self::F32 | Self::I32 => 4,
            Self::I24 => 3,
            Self::I16 => 2,
        }
    }
}

/// The formats that a device is asked for when it is taken alone, best first: container and
/// bits that count.
pub const ALONE: [(Kind, u16); 4] = [
    (Kind::I32, 32),
    (Kind::I32, 24),
    (Kind::I24, 24),
    (Kind::I16, 16),
];

pub fn describe(kind: Kind, bits: u16, channels: u16, rate: u32) -> WAVEFORMATEXTENSIBLE {
    let frame = channels * kind.bytes() as u16;
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
            nChannels: channels,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * frame as u32,
            nBlockAlign: frame,
            wBitsPerSample: 8 * kind.bytes() as u16,
            cbSize: (size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>()) as u16,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 {
            wValidBitsPerSample: bits,
        },
        // Front centre, front left and right, or whatever the driver makes of it.
        dwChannelMask: match channels {
            1 => 4,
            2 => 3,
            _ => 0,
        },
        SubFormat: match kind {
            Kind::F32 => KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
            _ => KSDATAFORMAT_SUBTYPE_PCM,
        },
    }
}

/// What a format of the system contains, if it is one of ours.
pub fn kind_of(format: &WAVEFORMATEX, extension: Option<&WAVEFORMATEXTENSIBLE>) -> Option<Kind> {
    let float = match extension {
        Some(e) => {
            let sub = e.SubFormat;
            sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
        }
        None => format.wFormatTag as u32 == WAVE_FORMAT_IEEE_FLOAT,
    };
    match (float, format.wBitsPerSample) {
        (true, 32) => Some(Kind::F32),
        (false, 32) => Some(Kind::I32),
        (false, 24) => Some(Kind::I24),
        (false, 16) => Some(Kind::I16),
        _ => None,
    }
}

const I32_SCALE: f32 = 2_147_483_648.0;

/// Takes one channel out of interleaved frames.
pub fn take(kind: Kind, frames: &[u8], channels: usize, channel: usize, out: &mut [f32]) {
    let width = kind.bytes();
    let samples = frames
        .chunks_exact(width * channels)
        .map(|f| &f[width * channel..width * (channel + 1)]);
    match kind {
        Kind::F32 => {
            for (o, b) in out.iter_mut().zip(samples) {
                *o = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            }
        }
        Kind::I32 => {
            for (o, b) in out.iter_mut().zip(samples) {
                *o = i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / I32_SCALE;
            }
        }
        Kind::I24 => {
            for (o, b) in out.iter_mut().zip(samples) {
                *o = i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / I32_SCALE;
            }
        }
        Kind::I16 => {
            for (o, b) in out.iter_mut().zip(samples) {
                *o = i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0;
            }
        }
    }
}

/// Writes left and right into interleaved frames. A single channel gets both, any others stay
/// silent.
pub fn put(kind: Kind, left: &[f32], right: &[f32], channels: usize, frames: &mut [u8]) {
    let width = kind.bytes();
    let frames = frames.chunks_exact_mut(width * channels);
    for ((frame, l), r) in frames.zip(left).zip(right) {
        for (channel, out) in frame.chunks_exact_mut(width).enumerate() {
            let x = match channel {
                0 if channels == 1 => 0.5 * (l + r),
                0 => *l,
                1 => *r,
                _ => 0.0,
            };
            // The cast stops at the ends of the range.
            match kind {
                Kind::F32 => out.copy_from_slice(&x.to_le_bytes()),
                Kind::I32 => out.copy_from_slice(&((x * I32_SCALE) as i32).to_le_bytes()),
                Kind::I24 => {
                    out.copy_from_slice(&((x * I32_SCALE) as i32).to_le_bytes()[1..]);
                }
                Kind::I16 => out.copy_from_slice(&((x * 32768.0) as i16).to_le_bytes()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_survive_the_way_out_and_in() {
        let left = [0.0, 0.5, -0.5, 0.999, -1.0];
        let right = [0.25; 5];
        for kind in [Kind::F32, Kind::I32, Kind::I24, Kind::I16] {
            for channels in [2, 4] {
                let mut bytes = vec![0xaa; 5 * channels * kind.bytes()];
                put(kind, &left, &right, channels, &mut bytes);
                for (channel, expected) in [(0, left), (1, right)] {
                    let mut back = [9.0; 5];
                    take(kind, &bytes, channels, channel, &mut back);
                    for (a, b) in back.iter().zip(expected) {
                        assert!((a - b).abs() < 1e-4, "{kind:?}: {back:?}");
                    }
                }
                let mut rest = [9.0; 5];
                if channels > 2 {
                    take(kind, &bytes, channels, 3, &mut rest);
                    assert_eq!(rest, [0.0; 5]);
                }
            }
        }
    }

    #[test]
    fn too_loud_stays_at_the_end_of_the_range() {
        for kind in [Kind::I32, Kind::I24, Kind::I16] {
            let mut bytes = vec![0; 2 * kind.bytes()];
            put(kind, &[4.0, -4.0], &[4.0, -4.0], 1, &mut bytes);
            let mut back = [0.0; 2];
            take(kind, &bytes, 1, 0, &mut back);
            assert!(back[0] > 0.999 && back[1] == -1.0, "{kind:?}: {back:?}");
        }
    }
}
