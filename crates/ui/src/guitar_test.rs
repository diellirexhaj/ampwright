//! What a few chords tell about a guitar. Pure functions over finished recordings.

use ampwright_engine::calibration::{Clipping, NoiseReport, Problem, analyze_strums};
use ampwright_engine::dsp::filters::{Biquad, Coeffs};
use ampwright_engine::dsp::gain_to_db;
use ampwright_engine::pickup::strum_volts;
use ampwright_session::{Guitar, Interface, Measured, Voice};

/// Everything above this counts as treble.
const TREBLE_HZ: f64 = 1500.0;
/// Noise of an interface that has not been measured, as a peak in dBFS.
const USUAL_NOISE_DBFS: f64 = -66.0;
/// Differences below this are within what the hand does by itself.
const SAME_DB: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    Recording(Problem),
    /// The interface was driven too hard for a level to mean anything.
    Clipped,
}

impl Trouble {
    pub fn text(self) -> &'static str {
        match self {
            Self::Recording(problem) => problem.text(),
            Self::Clipped => {
                "The interface clips. Turn its gain down, measure the input again and come back."
            }
        }
    }
}

/// Listens to a few full chords.
pub fn measure(x: &[f32], rate: f64, interface: &Interface) -> Result<Measured, Trouble> {
    let peak_dbfs = interface.noise_dbfs.unwrap_or(USUAL_NOISE_DBFS);
    let noise = NoiseReport {
        peak_dbfs,
        rms_dbfs: peak_dbfs - 12.0,
        hum: None,
    };
    let strums = analyze_strums(x, rate, &noise).map_err(Trouble::Recording)?;
    if strums.clipping == Clipping::Digital {
        return Err(Trouble::Clipped);
    }
    Ok(Measured {
        level_db: strums.strum_dbfs + gain_to_db(interface.volts_at_full_scale),
        treble_db: treble(x, rate),
    })
}

/// Energy of the treble in relation to everything, in dB. The pauses between the chords, where
/// there is only noise, do not count.
fn treble(x: &[f32], rate: f64) -> f64 {
    let mut filters = [0.541, 1.307].map(|q| Biquad::new(Coeffs::highpass(TREBLE_HZ, q, rate)));
    let block = (0.05 * rate) as usize;
    let blocks: Vec<(f64, f64)> = x
        .chunks(block.max(1))
        .map(|block| {
            block.iter().fold((0.0, 0.0), |(all, high), x| {
                let x = *x as f64;
                let y = filters.iter_mut().fold(x, |x, f| f.tick(x));
                (all + x * x, high + y * y)
            })
        })
        .collect();
    let loudest = blocks.iter().map(|b| b.0).fold(0.0, f64::max);
    let (all, high) = blocks
        .iter()
        .filter(|b| b.0 > 1e-3 * loudest)
        .fold((0.0, 0.0), |sum, b| (sum.0 + b.0, sum.1 + b.1));
    10.0 * (high / all.max(1e-20)).max(1e-9).log10()
}

/// How much louder a position is than usual for its kind of pickup.
pub fn louder_than_usual(voice: &Voice) -> Option<f64> {
    Some(voice.measured?.level_db - gain_to_db(strum_volts(voice.pickup())))
}

/// The level in a few words.
pub fn level_in_words(db: f64) -> String {
    match db {
        d if d.abs() < SAME_DB => "as loud as usual".into(),
        d if d > 0.0 => format!("{d:.0} dB louder than usual"),
        d => format!("{:.0} dB quieter than usual", -d),
    }
}

/// What all measurements of a guitar say together, in plain sentences.
pub fn summary(guitar: &Guitar) -> Vec<String> {
    let mut lines = Vec::new();
    let measured: Vec<(&Voice, Measured)> = guitar
        .voices
        .iter()
        .filter_map(|v| Some((v, v.measured?)))
        .collect();
    let extremes = |key: fn(&Measured) -> f64| {
        let max = measured
            .iter()
            .max_by(|a, b| key(&a.1).total_cmp(&key(&b.1)))?;
        let min = measured
            .iter()
            .min_by(|a, b| key(&a.1).total_cmp(&key(&b.1)))?;
        let difference = key(&max.1) - key(&min.1);
        (difference >= SAME_DB).then(|| (name(max.0), name(min.0), difference))
    };
    if measured.len() > 1 {
        match extremes(|m| m.treble_db) {
            Some((bright, dark, _)) => lines.push(format!(
                "{bright} is your brightest position, {} the darkest.",
                dark.to_lowercase()
            )),
            None => lines.push("All positions are about equally bright.".into()),
        }
        if let Some((loud, quiet, db)) = extremes(|m| m.level_db).filter(|e| e.2 > 4.0) {
            lines.push(format!(
                "{loud} is {db:.0} dB louder than {}. If that bothers you, its pickup can probably be lowered a little.",
                quiet.to_lowercase()
            ));
        }
    }
    let knobs = guitar.knobs.unwrap_or_default();
    match knobs.volume_half_db {
        Some(db) if db > -SAME_DB => {
            lines.push("The volume at 5 was as loud as at 10. Was the knob turned?".into())
        }
        Some(db) if db > -6.0 => lines.push(format!(
            "The volume at 5 takes away only {:.0} dB. To clean up a tone, turn it further down.",
            -db
        )),
        Some(db) => lines.push(format!(
            "The volume at 5 takes away {:.0} dB, which cleans up most crunchy tones.",
            -db
        )),
        None => {}
    }
    match knobs.tone_off_db {
        Some(db) if db > -SAME_DB => lines.push(
            "The tone at 0 was as bright as at 10. Either it was not turned, or it is not connected to this pickup.".into(),
        ),
        Some(db) => lines.push(format!("The tone at 0 takes away {:.0} dB of treble.", -db)),
        None => {}
    }
    lines
}

fn name(voice: &Voice) -> String {
    voice.pickup().position.label().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ampwright_engine::model::Pickup;
    use ampwright_engine::synth::{Noise, hard_strums};
    use ampwright_session::{Knobs, Layout};

    const RATE: f64 = 48000.0;

    /// Chords on a pickup as an interface with this full scale records them, with some noise.
    fn record(pickup: Pickup, interface: &Interface, gain_db: f64) -> Vec<f32> {
        let gain = 10f64.powf(gain_db / 20.0) / interface.volts_at_full_scale;
        let mut noise = Noise::new(5);
        hard_strums(pickup, 5, RATE)
            .into_iter()
            .map(|x| (x as f64 * gain + 1e-4 * noise.sample()) as f32)
            .collect()
    }

    #[test]
    fn a_known_guitar_is_recognised() {
        let interface = Interface::default();
        let mut guitar = Guitar::new("Known", Layout::HumbuckerSingleHumbucker);
        let mut errors = Vec::new();
        for (voice, gain) in guitar.voices.iter_mut().zip([0.0, 3.0, -4.0, 0.0, 6.0]) {
            let x = record(voice.pickup(), &interface, gain);
            voice.measured = Some(measure(&x, RATE, &interface).unwrap());
            errors.push(louder_than_usual(voice).unwrap() - gain);
        }
        // How hard the hand strikes is unknown, but it is the same for all positions.
        assert!(errors.iter().all(|e| e.abs() < 3.0), "{errors:?}");
        assert!(
            errors.iter().all(|e| (e - errors[0]).abs() < 1.5),
            "{errors:?}"
        );
        let treble = |i: usize| guitar.voices[i].measured.unwrap().treble_db;
        assert!(treble(4) > treble(0) + 2.0, "{} {}", treble(4), treble(0));
        let text = summary(&guitar).join(" ");
        assert!(text.contains("Bridge is your brightest"), "{text}");
        assert!(text.contains("louder than middle"), "{text}");
    }

    #[test]
    fn the_result_does_not_depend_on_the_interface() {
        let guitar = Guitar::new("Any", Layout::ThreeSingles);
        let results = [1.0, 4.0, 9.0].map(|volts_at_full_scale| {
            let interface = Interface {
                volts_at_full_scale,
                ..Interface::default()
            };
            let x = record(guitar.voices[4].pickup(), &interface, 0.0);
            measure(&x, RATE, &interface).unwrap()
        });
        for r in &results[1..] {
            assert!(
                (r.level_db - results[0].level_db).abs() < 0.3,
                "{results:?}"
            );
            assert!(
                (r.treble_db - results[0].treble_db).abs() < 1.0,
                "{results:?}"
            );
        }
    }

    #[test]
    fn knobs_are_heard() {
        let interface = Interface::default();
        let open = record(Pickup::default(), &interface, 0.0);
        let half = record(Pickup::default(), &interface, -14.0);
        let mut tone = Biquad::new(Coeffs::lowpass1(500.0, RATE));
        let dark: Vec<f32> = open.iter().map(|x| tone.tick(*x as f64) as f32).collect();
        let [open, half, dark] = [open, half, dark].map(|x| measure(&x, RATE, &interface).unwrap());
        assert!((half.level_db - open.level_db + 14.0).abs() < 0.3);
        assert!((half.treble_db - open.treble_db).abs() < 1.0);
        assert!(dark.treble_db < open.treble_db - 6.0);
    }

    #[test]
    fn silence_and_clipping_give_no_result() {
        let interface = Interface::default();
        let quiet = vec![1e-5f32; 3 * RATE as usize];
        assert!(matches!(
            measure(&quiet, RATE, &interface),
            Err(Trouble::Recording(_))
        ));
        let loud: Vec<f32> = record(Pickup::default(), &interface, 0.0)
            .iter()
            .map(|x| (x * 40.0).clamp(-1.0, 1.0))
            .collect();
        assert_eq!(measure(&loud, RATE, &interface), Err(Trouble::Clipped));
    }

    #[test]
    fn a_knob_that_did_nothing_is_a_question() {
        let mut guitar = Guitar::new("Any", Layout::OneHumbucker);
        assert!(summary(&guitar).is_empty());
        guitar.knobs = Some(Knobs {
            volume_half_db: Some(0.3),
            tone_off_db: Some(-11.0),
        });
        let lines = summary(&guitar);
        assert!(lines[0].ends_with("Was the knob turned?"));
        assert_eq!(lines[1], "The tone at 0 takes away 11 dB of treble.");
    }
}
