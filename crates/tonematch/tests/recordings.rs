//! Reading recordings. All files are made here.

use ampwright_tonematch::{Clip, Place, SHORTEST, Side};
use std::f32::consts::TAU;
use std::io::Cursor;

fn tone(hz: f32, rate: f32, seconds: f32) -> Vec<f32> {
    (0..(rate * seconds) as usize)
        .map(|n| 0.5 * (n as f32 * hz * TAU / rate).sin())
        .collect()
}

fn wav(bits: u16, rate: u32, channels: &[&[f32]]) -> Vec<u8> {
    let float = bits == 32;
    let spec = hound::WavSpec {
        channels: channels.len() as u16,
        sample_rate: rate,
        bits_per_sample: bits,
        sample_format: if float {
            hound::SampleFormat::Float
        } else {
            hound::SampleFormat::Int
        },
    };
    let mut bytes = Vec::new();
    let mut writer = hound::WavWriter::new(Cursor::new(&mut bytes), spec).unwrap();
    for n in 0..channels[0].len() {
        for channel in channels {
            if float {
                writer.write_sample(channel[n]).unwrap();
            } else {
                let full = (1i64 << (bits - 1)) as f32;
                writer.write_sample((channel[n] * full) as i32).unwrap();
            }
        }
    }
    writer.finalize().unwrap();
    bytes
}

/// Lines of the spectrum in one granule of an MP3 file, and samples per frame.
const LINES: usize = 576;
const FRAME: usize = 2 * LINES;

/// An MP3 file, mono at 44.1 kHz and 128 kbit/s, in which a single line of the spectrum
/// sounds. That is the smallest thing that goes through all of the format.
fn mp3(line: usize, frames: usize) -> Vec<u8> {
    let mut bits = Vec::new();
    let mut put = |value: u32, count: u32| {
        bits.extend((0..count).rev().map(|i| value >> i & 1 == 1));
    };
    // Sync, MPEG 1 layer 3 without checksum; 128 kbit/s at 44.1 kHz; mono.
    put(0xFFFB, 16);
    put(0x90, 8);
    put(0xC0, 8);
    // Nothing is borrowed from the frame before, and no scale factors are shared.
    put(0, 9 + 5 + 4);
    // Lines are written in pairs: one bit for every pair that is silent, then this one.
    let pairs = line as u32 / 2;
    let length = pairs + 3;
    for _ in 0..2 {
        put(length, 12);
        put(pairs + 1, 9);
        // 210 would be full scale.
        put(202, 8);
        // Long blocks without scale factors, everything in Huffman table 1.
        put(0, 4 + 1);
        put(0b00001_00001_00001, 15);
        put(0, 4 + 3 + 3);
    }
    for _ in 0..2 {
        (0..pairs).for_each(|_| put(1, 1));
        // The pair (1, 0) and its sign.
        put(0b010, 3);
    }
    bits.resize(417 * 8, false);
    let frame: Vec<u8> = bits
        .chunks(8)
        .map(|b| b.iter().fold(0, |byte, bit| byte << 1 | u8::from(*bit)))
        .collect();
    frame.repeat(frames)
}

fn level(x: &[f32]) -> f32 {
    (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt()
}

/// Crossings from below zero to above, per second.
fn pitch(x: &[f32], rate: f64) -> f64 {
    let crossings = x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    crossings as f64 / (x.len() as f64 / rate)
}

const ALL: Place = Place {
    from: 0.0,
    length: 1000.0,
};

#[test]
fn wav_files_of_all_usual_kinds_are_read() {
    for (bits, rate) in [(16, 44_100), (24, 48_000), (24, 96_000), (32, 44_100)] {
        let left = tone(440.0, rate as f32, 2.0);
        let right = tone(880.0, rate as f32, 2.0);
        let clip = Clip::read(&wav(bits, rate, &[&left, &right])).unwrap();
        assert!((clip.seconds() - 2.0).abs() < 0.001);
        assert!(clip.is_stereo());
        for (side, hz) in [(Side::Left, 440.0), (Side::Right, 880.0)] {
            // The search wants 48 kHz, whatever is in the file.
            let place = Place {
                from: 0.5,
                length: 1.0,
            };
            let x = clip.excerpt(place, side);
            assert!((x.len() as i64 - 48_000).abs() < 10, "{}", x.len());
            assert!((pitch(&x, 48_000.0) - hz).abs() < 3.0);
            assert!((level(&x) - 0.354).abs() < 0.01, "{}", level(&x));
        }
        let mono = Clip::read(&wav(bits, rate, &[&left])).unwrap();
        assert!(!mono.is_stereo());
        assert_eq!(mono.excerpt(ALL, Side::Both), mono.excerpt(ALL, Side::Left));
    }
}

#[test]
fn mp3_files_are_read() {
    let line = 26;
    let clip = Clip::read(&mp3(line, 100)).unwrap();
    let seconds = (100 * FRAME) as f64 / 44_100.0;
    assert!(
        (clip.seconds() - seconds).abs() < 0.06,
        "{}",
        clip.seconds()
    );
    let x = clip.excerpt(ALL, Side::Both);
    // The line is 38 Hz wide.
    let hz = (line as f64 + 0.5) * 22_050.0 / LINES as f64;
    let heard = pitch(&x[4800..x.len() - 4800], 48_000.0);
    assert!((heard - hz).abs() < 40.0, "{heard} instead of {hz}");
    assert!(level(&x) > 0.01, "{}", level(&x));

    // The end is missing, as after a download that broke off.
    let bytes = mp3(line, 100);
    let half = Clip::read(&bytes[..bytes.len() / 2]).unwrap();
    assert!((half.seconds() - seconds / 2.0).abs() < 0.1);
}

#[test]
fn files_without_sound_are_refused_in_words() {
    let read = |bytes: &[u8]| Clip::read(bytes).unwrap_err();
    assert_eq!(read(b""), "The file is empty.");
    let foreign = "This is not an MP3 or WAV file, or it is damaged.";
    assert_eq!(
        read(
            b"Verse 1: strum gently, then louder.\n"
                .repeat(200)
                .as_slice()
        ),
        foreign
    );
    assert_eq!(read(&[0; 5000]), foreign);
    assert_eq!(read(b"RIFF"), foreign);
    assert_eq!(
        read(&wav(16, 44_100, &[&[]])),
        "There is no sound in this file."
    );
    assert_eq!(
        read(&wav(16, 44_100, &[&[0.0; 9000]])),
        "There is no sound in this file."
    );
    let nowhere = Clip::load(std::path::Path::new("no such file.mp3")).unwrap_err();
    assert!(nowhere.starts_with("The file could not be opened"));
}

#[test]
fn damaged_files_do_no_harm() {
    let sound = tone(440.0, 44_100.0, 0.2);
    let mut dice = 1u32;
    let mut roll = move |below: usize| {
        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (dice >> 8) as usize % below
    };
    for good in [wav(16, 44_100, &[&sound, &sound]), mp3(26, 8)] {
        for round in 0..400 {
            let mut bad = good.clone();
            // The front, where the format is described, is hit most often.
            let front = if round % 2 == 0 { 48 } else { bad.len() };
            for _ in 0..1 + roll(6) {
                let at = roll(front);
                bad[at] = roll(256) as u8;
            }
            bad.truncate(1 + roll(good.len()));
            if let Ok(clip) = Clip::read(&bad) {
                clip.outline(50);
                clip.is_stereo();
                let place = clip.quietest_company(Side::Both, SHORTEST);
                clip.company(place, Side::Right);
                let x = clip.excerpt(place, Side::Both);
                assert!(x.iter().all(|x| x.is_finite()));
            }
        }
    }
}

#[test]
fn places_outside_of_the_recording_are_empty() {
    let clip = Clip::read(&wav(16, 48_000, &[&tone(440.0, 48_000.0, 1.0)])).unwrap();
    for (from, length, samples) in [
        (0.75, 5.0, 12_000),
        (3.0, 1.0, 0),
        (-1.0, 1.5, 24_000),
        (0.5, -1.0, 0),
    ] {
        let place = Place { from, length };
        assert_eq!(clip.stereo(place).0.len(), samples, "{place:?}");
    }
    assert_eq!(clip.outline(10).len(), 10);
}

#[test]
fn the_guitar_is_looked_for_where_no_band_plays() {
    use ampwright_engine::synth::{Noise, hard_strums};
    let guitar = hard_strums(ampwright_engine::model::Pickup::default(), 6, 48_000.0);
    let guitar: Vec<f32> = guitar.iter().map(|x| x * 0.3).collect();
    let six = guitar.len() / 2;
    // Bass drum and cymbals in the first half.
    let mut noise = Noise::new(4);
    let mut band = guitar.clone();
    for (n, x) in band.iter_mut().take(six).enumerate() {
        *x += 0.3 * (n as f32 * 45.0 * TAU / 48_000.0).sin() + 0.05 * noise.sample() as f32;
    }
    let clip = Clip::read(&wav(32, 48_000, &[&band])).unwrap();
    let half = clip.seconds() / 2.0;
    let first = Place {
        from: 0.0,
        length: half,
    };
    assert!(clip.company(first, Side::Both) > 0.8);
    let place = clip.quietest_company(Side::Both, half * 0.8);
    assert!(place.from >= half - 0.2, "{place:?}");
    assert!(clip.company(place, Side::Both) < 0.5);
}

#[test]
fn palm_mutes_on_a_low_string_are_no_band() {
    use ampwright_engine::chain::Chain;
    use ampwright_engine::model::{AmpModel, CabModel, ChainSettings, Pickup};
    use ampwright_engine::synth::{Note, midi_hz, play};
    let mutes: Vec<Note> = (0..24)
        .map(|i| {
            let mut note = Note::new(0.05 + 0.2 * i as f64, midi_hz(33.0), 0.15);
            note.palm_mute = true;
            note
        })
        .collect();
    let strings = play(&mutes, Pickup::default(), 5.0, 48_000.0);
    let mut amp = ChainSettings::default();
    amp.amp.model = AmpModel::UsHighGain;
    amp.amp.gain = 6.5;
    amp.cab.model = CabModel::V304x12;
    let (mut left, mut right) = (vec![0.0; strings.len()], vec![0.0; strings.len()]);
    Chain::new(&amp, 48_000.0, None).process(&strings, &mut left, &mut right);
    let clip = Clip::read(&wav(32, 48_000, &[&left])).unwrap();
    let whole = Place {
        from: 0.0,
        length: clip.seconds(),
    };
    let company = clip.company(whole, Side::Both);
    assert!(company < 0.4, "{company}");
}
