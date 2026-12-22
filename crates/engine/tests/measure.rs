//! Measurements on the finished signal path. These are the numbers quoted in the README.

// Settings are easier to read here as "the default, but with these changes".
#![allow(clippy::field_reassign_with_default)]

use ampwright_engine::amp::{AmpStage, Knobs};
use ampwright_engine::chain::Chain;
use ampwright_engine::dsp::oversample::Oversampler;
use ampwright_engine::dsp::spectrum::{amplitude_spectrum, tone_level};
use ampwright_engine::loudness::makeup_db;
use ampwright_engine::model::*;
use ampwright_engine::rig::Rig;
use ampwright_engine::synth::{Noise, Phrase, test_guitar};
use std::f64::consts::TAU;

fn sine(freq: f64, amp: f64, rate: f64, len: usize) -> Vec<f32> {
    (0..len)
        .map(|n| (amp * (TAU * freq * n as f64 / rate).sin()) as f32)
        .collect()
}

fn run(settings: &ChainSettings, rate: f64, input: &[f32], block: usize) -> (Vec<f32>, Vec<f32>) {
    let mut chain = Chain::new(settings, rate, None);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    for ((i, l), r) in input
        .chunks(block)
        .zip(l.chunks_mut(block))
        .zip(r.chunks_mut(block))
    {
        chain.process(i, l, r);
    }
    (l, r)
}

/// Amp alone, without a cabinet that would hide what the nonlinearities do.
fn bare_amp(model: AmpModel, gain: f32) -> ChainSettings {
    let mut s = ChainSettings::default();
    s.amp.model = model;
    s.amp.gain = gain;
    s.cab.on = false;
    s
}

/// Everything switched on, to exercise every block.
fn full_chain() -> ChainSettings {
    let mut s = ChainSettings::default();
    s.pickup.source = Pickup::new(PickupType::SingleCoil, PickupPosition::Neck);
    s.gate.on = true;
    s.pitch.on = true;
    s.comp.on = true;
    s.wah.on = true;
    s.wah.mode = WahMode::Auto;
    s.drive.on = true;
    s.amp.model = AmpModel::Brit800;
    s.amp.gain = 7.0;
    s.eq_on = true;
    s.eq[0].gain_db = 3.0;
    s.modulation.on = true;
    s.delay.on = true;
    s.reverb.on = true;
    s
}

/// Total harmonic distortion of a sine, in percent.
fn thd(signal: &[f64], freq: f64, rate: f64) -> f64 {
    let level = |k: f64| 10f64.powf(tone_level(signal, freq * k, rate) / 20.0);
    let harmonics: f64 = (2..30)
        .map(|k| k as f64)
        .take_while(|k| k * freq < 0.45 * rate)
        .map(|k| level(k).powi(2))
        .sum();
    100.0 * harmonics.sqrt() / level(1.0)
}

fn to_f64(x: &[f32]) -> Vec<f64> {
    x.iter().map(|v| *v as f64).collect()
}

#[test]
fn distortion_rises_with_the_gain_knob() {
    let rate = 48_000.0;
    println!("THD in % of a 220 Hz, 0.2 V sine; gain at 0.5, 2, 4, 6, 8, 10:");
    for &model in AmpModel::ALL {
        // The transistor amp is made to stay clean; it takes a hot pickup to clip it.
        let amp = if model == AmpModel::SolidStateClean {
            1.0
        } else {
            0.2
        };
        let input = sine(220.0, amp, rate, 48_000);
        let values: Vec<f64> = [0.5, 2.0, 4.0, 6.0, 8.0, 10.0]
            .iter()
            .map(|g| {
                thd(
                    &to_f64(&run(&bare_amp(model, *g), rate, &input, 512).0[24_000..]),
                    220.0,
                    rate,
                )
            })
            .collect();
        let row: Vec<String> = values.iter().map(|v| format!("{v:6.2}")).collect();
        println!("  {:<18} {}", model.id(), row.join(" "));
        for pair in values.windows(2) {
            assert!(pair[1] > pair[0] * 0.9 - 0.01, "{model:?}: {values:?}");
        }
        // A square wave has 48 %, so an amp that starts at 10 % cannot rise tenfold.
        assert!(
            values[5] > 2.0 * values[0],
            "{model:?} hardly distorts: {values:?}"
        );
    }
}

/// Strongest component that is not a harmonic, relative to the fundamental.
fn worst_alias(settings: &ChainSettings, freq: f64, rate: f64) -> f64 {
    let len = 65_536;
    // Exactly on a bin, so that harmonics cannot leak into the bins that are searched.
    let bin = (freq * len as f64 / rate).round() as usize | 1;
    let freq = bin as f64 * rate / len as f64;
    let input = sine(freq, 0.5, rate, len * 2);
    let (l, _) = run(settings, rate, &input, 512);
    let spectrum = amplitude_spectrum(&to_f64(&l[len..]));
    let fundamental = spectrum[bin];
    let top = (18_000.0 / rate * len as f64) as usize;
    let worst = (8..top)
        .filter(|i| {
            let r = i % bin;
            r > 3 && bin - r > 3
        })
        .map(|i| spectrum[i])
        .fold(0f64, f64::max);
    20.0 * (worst / fundamental).log10()
}

#[test]
fn aliasing_stays_below_the_stated_level() {
    println!("strongest alias relative to the fundamental, 0.5 V sine, gain 10, no cabinet:");
    let mut worst = f64::MIN;
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for &model in AmpModel::ALL {
            let s = bare_amp(model, 10.0);
            let row: Vec<f64> = [1244.5, 2637.0, 4186.0]
                .iter()
                .map(|f| worst_alias(&s, *f, rate))
                .collect();
            println!(
                "  {rate:>7} Hz {:<18} {:6.1} {:6.1} {:6.1} dB",
                model.id(),
                row[0],
                row[1],
                row[2]
            );
            worst = row.iter().fold(worst, |a, b| a.max(*b));
        }
    }
    for &model in DriveModel::ALL {
        let mut s = bare_amp(AmpModel::UsClean, 2.0);
        s.amp.on = false;
        s.drive.on = true;
        s.drive.model = model;
        s.drive.drive = 10.0;
        let row: Vec<f64> = [1244.5, 2637.0, 4186.0]
            .iter()
            .map(|f| worst_alias(&s, *f, 48_000.0))
            .collect();
        println!(
            "  48000 Hz drive {:<22} {:6.1} {:6.1} {:6.1} dB",
            model.id(),
            row[0],
            row[1],
            row[2]
        );
        worst = row.iter().fold(worst, |a, b| a.max(*b));
    }
    println!("worst case {worst:.1} dB");
    assert!(worst < -60.0, "alias at {worst:.1} dB");
}

#[test]
fn an_octave_fuzz_doubles_the_pitch_and_a_round_fuzz_is_lopsided() {
    let rate = 48_000.0;
    let level = |model, freq: f64, k: f64| {
        let mut s = ChainSettings::default();
        s.amp.on = false;
        s.cab.on = false;
        s.drive.on = true;
        s.drive.model = model;
        s.drive.drive = 8.0;
        let (l, _) = run(&s, rate, &sine(freq, 0.3, rate, 48_000), 256);
        tone_level(&to_f64(&l[24_000..]), freq * k, rate)
    };
    let octave = |k| level(DriveModel::OctaveFuzz, 660.0, k);
    println!(
        "octave fuzz: note {:.1} dB, octave {:.1} dB",
        octave(1.0),
        octave(2.0)
    );
    assert!(
        octave(2.0) > octave(1.0) + 6.0,
        "octave must be louder than the note"
    );
    // Even harmonics come from asymmetry; a symmetric clipper has almost none.
    let even = |model| level(model, 330.0, 2.0) - level(model, 330.0, 3.0);
    assert!(
        even(DriveModel::RoundFuzz) > -12.0,
        "{}",
        even(DriveModel::RoundFuzz)
    );
    assert!(
        even(DriveModel::HardDistortion) < -40.0,
        "{}",
        even(DriveModel::HardDistortion)
    );
}

#[test]
fn hostile_input_never_produces_nan_or_unbounded_output() {
    let mut noise = Noise::new(5);
    let n = 24_000;
    let mut garbage: Vec<f32> = (0..n)
        .map(|i| match i % 7 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            3 => 1e30,
            4 => f32::MIN_POSITIVE / 4.0,
            _ => noise.sample() as f32,
        })
        .collect();
    garbage.extend(std::iter::repeat_n(0.0, n));
    let mut impulses = vec![0.0f32; 2 * n];
    impulses.iter_mut().step_by(4800).for_each(|x| *x = 1.0);
    let inputs = [
        ("silence", vec![0.0; 2 * n]),
        ("noise", (0..2 * n).map(|_| noise.sample() as f32).collect()),
        ("impulses", impulses),
        ("dc", vec![1.0; 2 * n]),
        ("garbage", garbage),
    ];
    let mut settings = vec![full_chain()];
    for &model in AmpModel::ALL {
        let mut s = full_chain();
        s.amp.model = model;
        for knob in [
            &mut s.amp.gain,
            &mut s.amp.bass,
            &mut s.amp.treble,
            &mut s.amp.master,
        ] {
            *knob = 10.0;
        }
        s.delay.feedback = MAX_FEEDBACK;
        settings.push(s);
    }
    for (i, &model) in DriveModel::ALL.iter().enumerate() {
        let mut s = full_chain();
        s.drive = Drive {
            on: true,
            model,
            drive: 10.0,
            tone: 10.0,
            level: 10.0,
        };
        s.modulation.kind = ModKind::ALL[i % ModKind::ALL.len()];
        s.reverb.kind = ReverbKind::ALL[i % 4];
        s.delay.kind = DelayKind::ALL[i % 3];
        settings.push(s);
    }
    for rate in [44_100.0, 192_000.0] {
        for s in &settings {
            for (name, input) in &inputs {
                let mut rig = Rig::new(Box::new(Chain::new(s, rate, None)), 4.0, rate);
                let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
                rig.process(input, &mut l, &mut r);
                for x in l.iter().chain(&r) {
                    assert!(
                        x.abs() <= 0.95,
                        "{name} at {rate}: {x} with {:?}",
                        s.amp.model
                    );
                }
                if *name == "silence" {
                    let peak = l.iter().fold(0f32, |p, x| p.max(x.abs()));
                    assert!(peak < 1e-6, "silence became {peak}");
                }
            }
        }
    }
}

#[test]
fn block_size_does_not_change_a_single_bit() {
    let rate = 48_000.0;
    let input = test_guitar(Pickup::default(), 1.0, rate);
    let s = full_chain();
    let expected = run(&s, rate, &input, input.len());
    for block in [1, 7, 32, 64, 441, 480, 1024] {
        assert!(
            run(&s, rate, &input, block) == expected,
            "block size {block} differs"
        );
    }
}

#[test]
fn the_tone_is_the_same_at_every_sample_rate() {
    // Average spectrum in third-octave bands, compared with the 48 kHz render.
    let bands = |rate: f64, s: &ChainSettings| -> Vec<f64> {
        let len = (rate * 4.0) as usize;
        // A fixed multi-tone instead of the string model, whose noise depends on the rate.
        let input: Vec<f32> = (0..len)
            .map(|n| {
                let t = n as f64 / rate;
                (0.12
                    * [110.0, 220.0, 331.0, 662.0]
                        .iter()
                        .map(|f| (TAU * f * t).sin())
                        .sum::<f64>()) as f32
            })
            .collect();
        let (l, _) = run(s, rate, &input, 512);
        let half = len / 2;
        let spectrum = amplitude_spectrum(&to_f64(&l[half..]));
        let hz = rate / half as f64;
        (0..18)
            .map(|i| 100.0 * 2f64.powf(i as f64 / 3.0))
            .map(|f| {
                let (a, b) = ((f * 0.891 / hz) as usize, (f * 1.122 / hz) as usize);
                10.0 * spectrum[a..b]
                    .iter()
                    .map(|x| x * x)
                    .sum::<f64>()
                    .max(1e-20)
                    .log10()
            })
            .collect()
    };
    let mut worst = 0f64;
    for model in [AmpModel::UsClean, AmpModel::BritPlexi, AmpModel::UsHighGain] {
        let mut s = ChainSettings::default();
        s.amp.model = model;
        s.amp.gain = 7.0;
        s.drive.on = true;
        let reference = bands(48_000.0, &s);
        let loudest = reference.iter().fold(f64::MIN, |a, b| a.max(*b));
        for rate in [44_100.0, 96_000.0, 192_000.0] {
            for (i, (a, b)) in reference.iter().zip(bands(rate, &s)).enumerate() {
                if *a > loudest - 50.0 {
                    worst = worst.max((a - b).abs());
                    assert!(
                        (a - b).abs() < 1.0,
                        "{model:?} {rate} Hz band {i}: {a:.2} vs {b:.2}"
                    );
                }
            }
        }
    }
    println!("largest band difference between sample rates: {worst:.4} dB");
}

#[test]
fn reported_latency_is_the_real_delay() {
    for rate in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 176_400.0, 192_000.0] {
        let mut s = ChainSettings::default();
        s.amp.on = false;
        s.cab.on = false;
        s.pickup.on = false;
        // A hump of one millisecond, because the filters of the oversampler hold the highest
        // treble back a little and a single sample is mostly that.
        let width = rate * 0.001;
        let input: Vec<f32> = (0..2000)
            .map(|n| (n as f64 - 500.0) / width)
            .map(|t| {
                if t.abs() < 0.5 {
                    0.5 + 0.5 * (TAU * t).cos()
                } else {
                    0.0
                }
            })
            .map(|x| x as f32)
            .collect();
        let chain = Chain::new(&s, rate, None);
        let (l, _) = run(&s, rate, &input, 64);
        let peak = (0..l.len())
            .max_by(|a, b| l[*a].abs().total_cmp(&l[*b].abs()))
            .unwrap();
        assert_eq!(peak - 500, chain.latency(), "{rate} Hz");
        // Every millisecond counts for the player.
        assert!((chain.latency() as f64) < 0.00013 * rate, "{rate} Hz");
        println!(
            "{rate:>7} Hz: {} samples, {:.2} ms",
            chain.latency(),
            1000.0 * chain.latency() as f64 / rate
        );
    }
}

#[test]
fn switching_presets_does_not_click() {
    let rate = 48_000.0;
    let mut other = ChainSettings::default();
    other.amp.model = AmpModel::UsTweed;
    other.reverb.on = true;
    // Matched in level like real presets, which also keeps the limiter out of the picture.
    other.makeup_db = makeup_db(&other, Phrase::Riff);
    let input = sine(196.0, 0.3, rate, 96_000);
    // Second difference: small for a smooth wave, large for a jump. An amp that was at rest
    // answers the first notes harder than a warm one, so that attack is part of the yardstick.
    let own = |s: &ChainSettings| {
        let mut soft_start = input.clone();
        for (n, x) in soft_start[..480].iter_mut().enumerate() {
            *x *= n as f32 / 480.0;
        }
        let (l, _) = run(s, rate, &soft_start, 480);
        l.windows(3)
            .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
            .fold(0f32, f32::max)
    };
    let mut a = ChainSettings::default();
    a.makeup_db = makeup_db(&a, Phrase::Riff);
    let limit = own(&a).max(own(&other));

    let mut rig = Rig::new(Box::new(Chain::new(&a, rate, None)), 1.0, rate);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    let mut switches = 0;
    for (i, start) in (0..input.len()).step_by(480).enumerate() {
        if i % 25 == 24 {
            let next = if switches % 2 == 0 { &other } else { &a };
            assert!(!rig.update(next), "different models need a new chain");
            assert!(rig.switch(Box::new(Chain::new(next, rate, None))).is_ok());
            switches += 1;
        }
        let range = start..start + 480;
        rig.process(&input[range.clone()], &mut l[range.clone()], &mut r[range]);
        while rig.take_retired().is_some() {}
    }
    assert!(switches > 5);
    let (at, jump) = l[9600..]
        .windows(3)
        .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
        .enumerate()
        .fold(
            (0, 0f32),
            |best, (i, x)| if x > best.1 { (i, x) } else { best },
        );
    println!("largest step while switching {jump:.4} (sample {at}), of the amps alone {limit:.4}");
    assert!(jump < 1.2 * limit, "switching: {jump}, amps alone: {limit}");
}

#[test]
fn echoes_of_the_old_tone_ring_out_and_memory_comes_back() {
    let rate = 48_000.0;
    let mut wet = ChainSettings::default();
    wet.delay = Delay {
        on: true,
        kind: DelayKind::Digital,
        time_ms: 300.0,
        feedback: 0.4,
        mix: 0.5,
    };
    wet.reverb.on = true;
    let mut dry = ChainSettings::default();
    dry.amp.model = AmpModel::UsTweed;
    let mut rig = Rig::new(Box::new(Chain::new(&wet, rate, None)), 1.0, rate);
    let block = 480;
    let (mut l, mut r) = (vec![0.0; block], vec![0.0; block]);
    let note = sine(196.0, 0.3, rate, 24_000);
    for part in note.chunks(block) {
        rig.process(part, &mut l, &mut r);
    }
    // The guitar stops at the very moment of the switch: only echoes can be left.
    assert!(rig.switch(Box::new(Chain::new(&dry, rate, None))).is_ok());
    let silence = vec![0.0; block];
    let mut heard_late = 0f32;
    let mut returned_at = None;
    for i in 0..1200 {
        rig.process(&silence, &mut l, &mut r);
        if (25..35).contains(&i) {
            heard_late = l.iter().fold(heard_late, |p, x| p.max(x.abs()));
        }
        if rig.take_retired().is_some() {
            returned_at = Some(i as f64 * 0.01);
            break;
        }
    }
    assert!(
        heard_late > 0.01,
        "the echo 300 ms later is gone: {heard_late}"
    );
    println!("old chain handed back after {returned_at:?} s");
    assert!(returned_at.is_some_and(|t| t < 12.0));
}

#[test]
fn frantic_switching_never_gets_stuck() {
    let rate = 48_000.0;
    let mut s = ChainSettings::default();
    s.reverb = Reverb {
        on: true,
        kind: ReverbKind::Hall,
        decay_s: 20.0,
        mix: 0.5,
    };
    let mut rig = Rig::new(Box::new(Chain::new(&s, rate, None)), 1.0, rate);
    let input = sine(110.0, 0.4, rate, 480);
    let (mut l, mut r) = (vec![0.0; 480], vec![0.0; 480]);
    let mut waiting = None;
    let mut switched = 0;
    for _ in 0..300 {
        let next = waiting
            .take()
            .unwrap_or_else(|| Box::new(Chain::new(&s, rate, None)));
        match rig.switch(next) {
            Ok(()) => switched += 1,
            Err(back) => waiting = Some(back),
        }
        rig.process(&input, &mut l, &mut r);
        while rig.take_retired().is_some() {}
        assert!(l.iter().all(|x| x.abs() <= 0.95));
    }
    assert!(switched > 40, "only {switched} switches in 3 s");
}

#[test]
fn turning_knobs_makes_no_zipper_noise() {
    let rate = 48_000.0;
    let input = sine(196.0, 0.05, rate, 96_000);
    let mut s = ChainSettings::default();
    s.amp.gain = 3.0;
    let mut rig = Rig::new(Box::new(Chain::new(&s, rate, None)), 1.0, rate);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    for (i, start) in (0..input.len()).step_by(480).enumerate() {
        // Jumps as a mouse wheel would make them.
        s.amp.master = if i % 20 < 10 { 4.0 } else { 6.0 };
        s.amp.treble = if i % 14 < 7 { 3.0 } else { 7.0 };
        assert!(rig.update(&s));
        let range = start..start + 480;
        rig.process(&input[range.clone()], &mut l[range.clone()], &mut r[range]);
    }
    // Zipper noise would show up as hash far above the note and its harmonics.
    let y = to_f64(&l[24_000..]);
    let note = tone_level(&y, 196.0, rate);
    for f in [6100.0, 9050.0, 12_345.0, 15_010.0] {
        let hash = tone_level(&y, f, rate) - note;
        assert!(hash < -75.0, "{hash:.1} dB at {f} Hz");
    }
}

#[test]
fn bypass_is_the_delayed_input() {
    let rate = 48_000.0;
    let input = sine(440.0, 0.25, rate, 96_000);
    let mut rig = Rig::new(Box::new(Chain::new(&full_chain(), rate, None)), 3.0, rate);
    rig.set_bypass(true);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    rig.process(&input, &mut l, &mut r);
    let d = rig.latency();
    // The limiter may have been at work before the bypass faded in; it recovers in a second.
    for n in 72_000..96_000 {
        assert_eq!(l[n], input[n - d], "sample {n}");
    }
}

#[test]
fn one_amp_stage_is_stable_with_all_knobs_at_the_ends() {
    let rate = 48_000.0;
    let factor = Oversampler::new(rate, 32).factor();
    for &model in AmpModel::ALL {
        for bits in 0..64u32 {
            let k = |i: u32| if bits >> i & 1 == 1 { 10.0 } else { 0.0 };
            let knobs = Knobs {
                gain: k(0),
                bass: k(1),
                middle: k(2),
                treble: k(3),
                presence: k(4),
                master: k(5),
            };
            let mut amp = AmpStage::new(model, knobs, rate, factor);
            let mut noise = Noise::new(bits + 1);
            for _ in 0..40 {
                let mut buf = [0.0; 256];
                buf.iter_mut().for_each(|x| *x = 4.0 * noise.sample());
                amp.control();
                amp.process(&mut buf);
                assert!(buf.iter().all(|x| x.abs() < 40.0), "{model:?} {knobs:?}");
            }
        }
    }
}
