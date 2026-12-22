//! Loudness measurement and per-preset level matching.
//!
//! Uses the filters and gating of ITU-R BS.1770 (the "LUFS" standard), which is a far better
//! guide to how loud a tone feels than its peak level.

use crate::chain::Chain;
use crate::dsp::filters::{Biquad, Coeffs};
use crate::model::ChainSettings;
use crate::synth::{Phrase, play};

/// Loudness every tone is brought to before its own `level_db`. Low enough that clean tones
/// with strong attacks stay under the limiter.
pub const TARGET_LUFS: f64 = -20.0;
/// The whole phrase, whichever it is.
const TEST_SECONDS: f64 = 10.0;
/// Weight of the phrase that a tone is mostly played with. A clean tone gets some 6 dB louder
/// from picked notes to hard chords, a saturated one stays as it is. Matching them with
/// chords alone would bury the clean parts of a song, matching them with picked notes alone
/// would make their chords jump out.
const OWN_WEIGHT: f64 = 0.85;
/// The low E, in MIDI. The tuning makes little difference to the loudness.
const LOWEST: f64 = 40.0;

/// Integrated loudness of a stereo signal, or `None` when it is silent.
pub fn integrated_lufs(left: &[f32], right: &[f32], rate: f64) -> Option<f64> {
    let weighted = |x: &[f32]| -> Vec<f64> {
        // The two BS.1770 stages: a head-shaped treble shelf and a bass cut.
        let (gain, q) = (10f64.powf(3.999_843_85 / 20.0), 0.707_175_24);
        let mut shelf = Biquad::new(Coeffs::from_analog(
            [gain, gain.powf(0.499_666_77) / q, 1.0],
            [1.0, 1.0 / q, 1.0],
            1681.9745,
            rate,
        ));
        let mut cut = Biquad::new(Coeffs::highpass(38.135, 0.5003, rate));
        x.iter()
            .map(|v| cut.tick(shelf.tick(*v as f64)).powi(2))
            .collect()
    };
    let (l, r) = (weighted(left), weighted(right));
    let block = (0.4 * rate) as usize;
    let hop = (block / 4).max(1);
    let powers: Vec<f64> = (0..l.len().saturating_sub(block) + 1)
        .step_by(hop)
        .filter(|start| start + block <= l.len())
        .map(|s| {
            let sum = |x: &[f64]| x[s..s + block].iter().sum::<f64>() / block as f64;
            sum(&l) + sum(&r)
        })
        .collect();
    let lufs = |p: f64| -0.691 + 10.0 * p.max(1e-20).log10();
    let mean_above = |gate: f64| {
        let kept: Vec<f64> = powers.iter().copied().filter(|p| lufs(*p) > gate).collect();
        (!kept.is_empty()).then(|| kept.iter().sum::<f64>() / kept.len() as f64)
    };
    let relative_gate = lufs(mean_above(-70.0)?) - 10.0;
    mean_above(relative_gate).map(lufs)
}

/// Loudness of a phrase of the test guitar played through the settings as they are, at 48 kHz.
pub fn phrase_lufs(settings: &ChainSettings, phrase: Phrase, seconds: f64) -> Option<f64> {
    let rate = 48_000.0;
    let (notes, length) = phrase.notes(LOWEST);
    let input = play(&notes, settings.pickup.source, seconds.min(length), rate);
    let mut chain = Chain::new(settings, rate, None);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    chain.process(&input, &mut l, &mut r);
    integrated_lufs(&l, &r, rate)
}

/// The correction that brings these settings to [`TARGET_LUFS`] when they are mostly played
/// with this phrase. Measured with the pickup the preset was written for and with the
/// author's own level left out.
pub fn makeup_db(settings: &ChainSettings, phrase: Phrase) -> f32 {
    measure(settings, phrase, TEST_SECONDS)
}

/// [`makeup_db`] with a test signal of another length. Shorter is faster and less exact.
pub fn measure(settings: &ChainSettings, phrase: Phrase, seconds: f64) -> f32 {
    let mut s = *settings;
    s.pickup.source = s.pickup.target;
    s.pickup.offset_db = 0.0;
    s.retune = 0.0;
    s.level_db = 0.0;
    s.makeup_db = 0.0;
    let other = match phrase {
        Phrase::Riff => Phrase::Arpeggio,
        Phrase::Arpeggio | Phrase::Lead => Phrase::Riff,
    };
    let Some(own) = phrase_lufs(&s, phrase, seconds) else {
        return 0.0;
    };
    let other = phrase_lufs(&s, other, seconds / 2.0).unwrap_or(own);
    let measured = OWN_WEIGHT * own + (1.0 - OWN_WEIGHT) * other;
    ((TARGET_LUFS - measured) as f32).clamp(-60.0, 60.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_sine_reads_as_the_standard_says() {
        // BS.1770: a 997 Hz sine at 0 dBFS in one channel reads -3.01 LUFS.
        let x: Vec<f32> = (0..144_000)
            .map(|n| (std::f64::consts::TAU * 997.0 * n as f64 / 48_000.0).sin() as f32)
            .collect();
        let silence = vec![0.0; x.len()];
        let lufs = integrated_lufs(&x, &silence, 48_000.0).unwrap();
        assert!((lufs + 3.01).abs() < 0.15, "{lufs}");
    }

    #[test]
    fn silence_has_no_loudness() {
        assert_eq!(
            integrated_lufs(&[0.0; 48_000], &[0.0; 48_000], 48_000.0),
            None
        );
        assert_eq!(integrated_lufs(&[], &[], 48_000.0), None);
    }

    #[test]
    fn makeup_brings_different_amps_to_the_same_loudness() {
        for model in crate::model::AmpModel::ALL {
            let mut s = ChainSettings::default();
            s.amp.model = *model;
            for phrase in [Phrase::Arpeggio, Phrase::Riff, Phrase::Lead] {
                s.makeup_db = 0.0;
                s.makeup_db = makeup_db(&s, phrase);
                let lufs = phrase_lufs(&s, phrase, TEST_SECONDS).unwrap();
                let error = lufs - TARGET_LUFS;
                // What is left is the share that belongs to the other phrase.
                assert!(error.abs() < 1.5, "{model:?} {phrase:?}: {error:.2}");
            }
        }
    }
}
