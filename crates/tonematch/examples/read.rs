//! Writes a riff as a WAV file, or compares a file with that riff.
use ampwright_engine::{
    chain::Chain,
    model::*,
    synth::{self, Phrase},
};
use ampwright_tonematch::{clip::*, measure::*};
use std::path::Path;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (notes, seconds) = Phrase::Riff.notes(40.0);
    let x = synth::play(&notes, Pickup::default(), seconds, RATE);
    let mut chain = Chain::new(&ChainSettings::default(), RATE, None);
    let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
    chain.process(&x, &mut l, &mut r);
    if args[1] == "write" {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48000,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&args[2], spec).unwrap();
        for (l, r) in l.iter().zip(&r) {
            for v in [l, r] {
                w.write_sample((v.clamp(-1.0, 1.0) * 8388607.0) as i32)
                    .unwrap();
            }
        }
        w.finalize().unwrap();
        return;
    }
    match Clip::load(Path::new(&args[2])) {
        Ok(clip) => {
            let (a, b) = (Measures::of(&l).unwrap(), Measures::of(&clip.left).unwrap());
            let off = (0..BANDS)
                .map(|i| (a.spectrum[i] - b.spectrum[i]).abs())
                .fold(0.0, f64::max);
            println!(
                "{}: {:.3} s of {:.3} s, largest difference in a band {off:.3} dB",
                args[2],
                clip.seconds(),
                seconds
            );
        }
        Err(e) => println!("{}: {e}", args[2]),
    }
}
