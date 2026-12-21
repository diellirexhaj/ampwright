//! Input calibration: from two short recordings (silence, then hard strums) to the number
//! that turns the interface's digital signal back into volts at the amp input.
//!
//! These functions look at finished recordings and allocate; they are not for the audio
//! thread. All levels in dBFS are peak levels where a full-scale sample is 0 dB.

use crate::dsp::spectrum::tone_level;
use crate::dsp::{db_to_gain, gain_to_db};
use crate::model::Pickup;
use crate::pickup::strum_volts;

/// What went wrong with a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    TooShort,
    /// The silent recording contains playing or handling noise.
    NotSilent,
    /// Nothing arrives at all, not even noise.
    NoSignal,
    /// Fewer than three strums stand out of the noise.
    TooFewStrums,
}

impl Problem {
    pub fn text(self) -> &'static str {
        match self {
            Self::TooShort => "The recording is too short. Let it run for at least two seconds.",
            Self::NotSilent => {
                "Something was moving. Mute the strings with your hand and keep still while it listens."
            }
            Self::NoSignal => {
                "No signal at all. Check the cable, the guitar's volume knob and the chosen input."
            }
            Self::TooFewStrums => {
                "Not enough strums found. Play at least four hard chords with a short pause after each."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hum {
    /// 50 or 60.
    pub mains_hz: f64,
    /// Level of the hum with its harmonics.
    pub level_dbfs: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseReport {
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub hum: Option<Hum>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clipping {
    None,
    /// Samples at the very top of the converter's range.
    Digital,
    /// Wave tops cut off below full scale, which happens in front of the converter.
    Flattened,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrumReport {
    pub peak_dbfs: f64,
    /// Peak of a strong strum: only a few of them reach higher.
    pub strum_dbfs: f64,
    pub strums: usize,
    pub clipping: Clipping,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Advice {
    /// The interface clips; nothing later in the chain can repair that.
    TurnInterfaceDown,
    /// Clipped although the converter had room: the preamp or a pedal before it.
    ClipsBeforeConverter,
    /// Close to clipping.
    LittleHeadroom,
    TurnInterfaceUp,
    Hum(f64),
    Noisy,
    /// The strums disagree with the "dBu at 0 dBFS" figure by this many dB.
    FigureDisagrees(f64),
    Good,
}

impl Advice {
    pub fn text(self) -> String {
        match self {
            Self::TurnInterfaceDown => "The interface is clipping. Turn its gain down and measure again. A clipped signal cannot be repaired afterwards.".into(),
            Self::ClipsBeforeConverter => "The tops of the waves are cut off before they reach the converter. Turn the interface gain down, switch on its pad, or use the Inst/Hi-Z input.".into(),
            Self::LittleHeadroom => "The level is close to the limit. A little less gain on the interface leaves room for harder playing.".into(),
            Self::TurnInterfaceUp => "The signal is very quiet. Use the Inst/Hi-Z input and turn the interface gain up until hard strums reach about -12 dB.".into(),
            Self::Hum(hz) => format!("There is mains hum at {hz:.0} Hz. Turning away from the screen or the power supply usually helps, and a humbucker or a noiseless pickup position picks up less."),
            Self::Noisy => "The noise is high compared with the guitar. High-gain tones will need the gate.".into(),
            Self::FigureDisagrees(db) => format!("Your strums are {:.0} dB {} than expected for this pickup and the figure you entered. Check that the interface gain is where the figure applies (usually at minimum).", db.abs(), if db > 0.0 { "louder" } else { "quieter" }),
            Self::Good => "The level is good.".into(),
        }
    }

    /// True when the measurement should be repeated after following the advice.
    pub fn is_blocking(self) -> bool {
        matches!(self, Self::TurnInterfaceDown | Self::ClipsBeforeConverter)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Calibration {
    /// Volts at the amp input for a full-scale sample.
    pub volts_at_full_scale: f64,
    /// Suggested gate threshold, 0 dB = 1 V.
    pub gate_threshold_db: f64,
    pub advice: Vec<Advice>,
}

/// Limits for the trim. They cover every interface from -20 to +40 dBu.
const MIN_VOLTS: f64 = 0.05;
const MAX_VOLTS: f64 = 150.0;

/// Peak volts of a full-scale sine for an interface that takes `dbu` at 0 dBFS.
pub fn volts_from_dbu(dbu: f64) -> f64 {
    // 0 dBu is 0.7746 V RMS.
    (0.6f64.sqrt() * std::f64::consts::SQRT_2 * db_to_gain(dbu)).clamp(MIN_VOLTS, MAX_VOLTS)
}

fn peak(x: &[f32]) -> f64 {
    x.iter()
        .fold(0f32, |p, v| if v.is_finite() { p.max(v.abs()) } else { p }) as f64
}

/// First step: the player keeps still.
pub fn analyze_noise(x: &[f32], rate: f64) -> Result<NoiseReport, Problem> {
    if (x.len() as f64) < 1.0 * rate {
        return Err(Problem::TooShort);
    }
    let block = (0.05 * rate) as usize;
    let mut powers: Vec<f64> = x
        .chunks_exact(block)
        .map(|b| b.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / block as f64)
        .collect();
    powers.sort_by(f64::total_cmp);
    let median = powers[powers.len() / 2];
    if median <= 1e-16 {
        return Err(Problem::NoSignal);
    }
    // One bump in a long silence is forgiven, playing is not.
    if powers[powers.len() * 9 / 10] > 40.0 * median {
        return Err(Problem::NotSilent);
    }
    let mut peaks: Vec<f64> = x.chunks_exact(block).map(peak).collect();
    peaks.sort_by(f64::total_cmp);
    Ok(NoiseReport {
        peak_dbfs: gain_to_db(peaks[peaks.len() * 9 / 10]),
        rms_dbfs: 10.0 * median.log10(),
        hum: find_hum(x, rate, median),
    })
}

fn find_hum(x: &[f32], rate: f64, noise_power: f64) -> Option<Hum> {
    let len = x.len().min((4.0 * rate) as usize);
    let signal: Vec<f64> = x[..len].iter().map(|v| *v as f64).collect();
    let power = |hz: f64| 0.5 * 10f64.powf(tone_level(&signal, hz, rate) / 10.0);
    [50.0, 60.0]
        .into_iter()
        .map(|mains| {
            let (mut hum, mut floor) = (0.0, 0.0);
            // 300 Hz belongs to both families, so the search stops before it.
            for k in 1..=5 {
                let hz = mains * k as f64;
                hum += power(hz);
                floor += 0.5 * (power(hz - 5.0) + power(hz + 5.0));
            }
            (mains, hum, floor)
        })
        .filter(|(_, hum, floor)| *hum > 8.0 * floor && *hum > 0.2 * noise_power)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(mains_hz, hum, _)| Hum {
            mains_hz,
            level_dbfs: 10.0 * (2.0 * hum).log10(),
        })
}

/// Second step: the player strums hard, a few times.
pub fn analyze_strums(x: &[f32], rate: f64, noise: &NoiseReport) -> Result<StrumReport, Problem> {
    if (x.len() as f64) < 1.0 * rate {
        return Err(Problem::TooShort);
    }
    let loudest = peak(x);
    if loudest <= 1e-7 {
        return Err(Problem::NoSignal);
    }
    let floor = db_to_gain(noise.peak_dbfs + 12.0);
    let block = (0.01 * rate) as usize;
    let levels: Vec<f64> = x.chunks(block).map(peak).collect();

    // A strum is a jump in level; its peak follows within the next 80 ms.
    let mut strums = Vec::new();
    let mut i = 1;
    while i < levels.len() {
        let before = levels[i.saturating_sub(6)..i]
            .iter()
            .copied()
            .fold(f64::MAX, f64::min);
        let top = levels[i..(i + 8).min(levels.len())]
            .iter()
            .copied()
            .fold(0.0, f64::max);
        if levels[i] > 1.5 * before && top > floor && top > 0.2 * loudest {
            strums.push(top);
            i += 12;
        } else {
            i += 1;
        }
    }
    if strums.len() < 3 {
        return Err(Problem::TooFewStrums);
    }
    strums.sort_by(f64::total_cmp);
    Ok(StrumReport {
        peak_dbfs: gain_to_db(loudest),
        strum_dbfs: gain_to_db(strums[(strums.len() - 1) * 85 / 100]),
        strums: strums.len(),
        clipping: find_clipping(x, rate, loudest),
    })
}

fn find_clipping(x: &[f32], rate: f64, loudest: f64) -> Clipping {
    let top = x
        .windows(2)
        .filter(|w| w.iter().all(|v| v.abs() >= 0.9985))
        .count();
    if top >= 2 {
        return Clipping::Digital;
    }
    // Strums decay, so only one or two waves come close to the very highest peak. When many
    // separate waves end at the same height, something holds them down.
    let apart = (0.001 * rate) as usize;
    let mut waves = 0;
    let mut next = 0;
    for (i, v) in x.iter().enumerate() {
        if i >= next && v.abs() as f64 >= 0.996 * loudest {
            waves += 1;
            next = i + apart;
        }
    }
    if waves >= 8 {
        Clipping::Flattened
    } else {
        Clipping::None
    }
}

/// Puts both steps together for the pickup that was played. `figure_dbu` is the interface's
/// "maximum input level" when the player knows it; then it decides, and the strums only
/// check it.
pub fn calibrate(
    noise: &NoiseReport,
    strums: &StrumReport,
    pickup: Pickup,
    figure_dbu: Option<f64>,
) -> Calibration {
    let played = db_to_gain(strums.strum_dbfs);
    let from_strums = (strum_volts(pickup) / played).clamp(MIN_VOLTS, MAX_VOLTS);
    let volts = figure_dbu.map_or(from_strums, volts_from_dbu);

    let mut advice = Vec::new();
    match strums.clipping {
        Clipping::Digital => advice.push(Advice::TurnInterfaceDown),
        Clipping::Flattened => advice.push(Advice::ClipsBeforeConverter),
        Clipping::None if strums.peak_dbfs > -2.0 => advice.push(Advice::LittleHeadroom),
        Clipping::None if strums.strum_dbfs < -36.0 => advice.push(Advice::TurnInterfaceUp),
        Clipping::None => {}
    }
    if figure_dbu.is_some() {
        let difference = gain_to_db(volts / from_strums);
        if difference.abs() > 8.0 {
            advice.push(Advice::FigureDisagrees(difference));
        }
    }
    if let Some(hum) = noise.hum
        && hum.level_dbfs > strums.strum_dbfs - 60.0
    {
        advice.push(Advice::Hum(hum.mains_hz));
    }
    if noise.rms_dbfs > strums.strum_dbfs - 52.0 {
        advice.push(Advice::Noisy);
    }
    if advice.is_empty() {
        advice.push(Advice::Good);
    }
    Calibration {
        volts_at_full_scale: volts,
        gate_threshold_db: suggest_gate(noise, volts),
        advice,
    }
}

/// A little above the loudest noise peaks, but never so high that it eats notes.
pub fn suggest_gate(noise: &NoiseReport, volts_at_full_scale: f64) -> f64 {
    (noise.peak_dbfs + gain_to_db(volts_at_full_scale) + 6.0).clamp(-90.0, -36.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PickupPosition, PickupType};
    use crate::synth::{Noise, hard_strums, test_guitar};
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    fn hiss(level_db: f64, seconds: f64) -> Vec<f32> {
        let mut noise = Noise::new(77);
        let gain = db_to_gain(level_db);
        (0..(seconds * RATE) as usize)
            .map(|_| (gain * noise.sample()) as f32)
            .collect()
    }

    fn with_hum(mut x: Vec<f32>, hz: f64, level_db: f64) -> Vec<f32> {
        let gain = db_to_gain(level_db);
        for (n, v) in x.iter_mut().enumerate() {
            let t = TAU * hz * n as f64 / RATE;
            *v += (gain * (t.sin() + 0.5 * (3.0 * t).sin() + 0.3 * (5.0 * t).sin())) as f32;
        }
        x
    }

    /// Strums as an interface with this sensitivity would record them.
    fn strums(pickup: Pickup, volts_at_full_scale: f64) -> Vec<f32> {
        hard_strums(pickup, 6, RATE)
            .into_iter()
            .map(|v| ((v as f64 / volts_at_full_scale).clamp(-1.0, 1.0)) as f32)
            .collect()
    }

    #[test]
    fn finds_the_interface_level_from_very_quiet_to_very_hot() {
        let quiet = analyze_noise(&hiss(-95.0, 3.0), RATE).unwrap();
        for kind in [
            PickupType::SingleCoil,
            PickupType::Humbucker,
            PickupType::HumbuckerActive,
        ] {
            let pickup = Pickup::new(kind, PickupPosition::Bridge);
            for volts in [120.0, 40.0, 4.4, 2.0] {
                let report = analyze_strums(&strums(pickup, volts), RATE, &quiet).unwrap();
                let c = calibrate(&quiet, &report, pickup, None);
                let error = gain_to_db(c.volts_at_full_scale / volts);
                println!("{}: true {volts} V, off by {error:+.2} dB", pickup.id());
                assert!(
                    error.abs() < 2.5,
                    "{}: {volts} V, {error:.2} dB",
                    pickup.id()
                );
                assert!(!c.advice.iter().any(|a| a.is_blocking()), "{:?}", c.advice);
            }
        }
    }

    #[test]
    fn a_very_quiet_input_is_reported() {
        let quiet = analyze_noise(&hiss(-100.0, 3.0), RATE).unwrap();
        let pickup = Pickup::new(PickupType::SingleCoil, PickupPosition::Neck);
        let report = analyze_strums(&strums(pickup, 60.0), RATE, &quiet).unwrap();
        let c = calibrate(&quiet, &report, pickup, None);
        assert!(c.advice.contains(&Advice::TurnInterfaceUp));
    }

    #[test]
    fn clipping_is_found_at_the_converter_and_before_it() {
        let quiet = analyze_noise(&hiss(-95.0, 3.0), RATE).unwrap();
        let pickup = Pickup::default();
        let hot = strums(pickup, 0.4);
        let report = analyze_strums(&hot, RATE, &quiet).unwrap();
        assert_eq!(report.clipping, Clipping::Digital);
        assert!(
            calibrate(&quiet, &report, pickup, None)
                .advice
                .contains(&Advice::TurnInterfaceDown)
        );

        let padded: Vec<f32> = hot.iter().map(|x| 0.5 * x).collect();
        assert_eq!(
            analyze_strums(&padded, RATE, &quiet).unwrap().clipping,
            Clipping::Flattened
        );
        let clean = strums(pickup, 2.0);
        assert_eq!(
            analyze_strums(&clean, RATE, &quiet).unwrap().clipping,
            Clipping::None
        );
    }

    #[test]
    fn hum_is_told_apart_from_hiss() {
        assert_eq!(analyze_noise(&hiss(-70.0, 3.0), RATE).unwrap().hum, None);
        for mains in [50.0, 60.0] {
            let x = with_hum(hiss(-85.0, 3.0), mains, -70.0);
            let hum = analyze_noise(&x, RATE).unwrap().hum.expect("hum is there");
            assert_eq!(hum.mains_hz, mains);
            assert!((hum.level_dbfs + 69.0).abs() < 2.0, "{}", hum.level_dbfs);
        }
    }

    #[test]
    fn unusable_recordings_are_refused_with_a_reason() {
        assert_eq!(analyze_noise(&[], RATE), Err(Problem::TooShort));
        assert_eq!(
            analyze_noise(&vec![0.0; 96_000], RATE),
            Err(Problem::NoSignal)
        );
        let playing = test_guitar(Pickup::default(), 4.0, RATE);
        // Half a second of hiss, then playing: the quiet part must not hide it.
        let mut mixed = hiss(-80.0, 4.0);
        mixed.extend(&playing[..96_000]);
        assert_eq!(analyze_noise(&mixed, RATE), Err(Problem::NotSilent));
        let quiet = analyze_noise(&hiss(-80.0, 3.0), RATE).unwrap();
        assert_eq!(
            analyze_strums(&hiss(-80.0, 3.0), RATE, &quiet),
            Err(Problem::TooFewStrums)
        );
        assert!(analyze_strums(&vec![f32::NAN; 96_000], RATE, &quiet).is_err());
    }

    #[test]
    fn a_known_figure_wins_and_is_checked() {
        assert!((volts_from_dbu(0.0) - 1.095).abs() < 0.001);
        assert!((volts_from_dbu(12.0) - 4.36).abs() < 0.01);
        let quiet = analyze_noise(&hiss(-95.0, 3.0), RATE).unwrap();
        let pickup = Pickup::default();
        let report = analyze_strums(&strums(pickup, 4.36), RATE, &quiet).unwrap();
        let good = calibrate(&quiet, &report, pickup, Some(12.0));
        assert!((good.volts_at_full_scale - 4.36).abs() < 0.01);
        assert_eq!(good.advice, [Advice::Good]);
        let wrong = calibrate(&quiet, &report, pickup, Some(28.0));
        assert!(matches!(wrong.advice[..], [Advice::FigureDisagrees(db), ..] if db > 8.0));
    }

    #[test]
    fn the_gate_suggestion_sits_just_above_the_noise() {
        let noise = analyze_noise(&hiss(-80.0, 3.0), RATE).unwrap();
        let gate = suggest_gate(&noise, 4.0);
        // -80 dBFS peak noise is -68 dB relative to 1 V.
        assert!((gate + 62.0).abs() < 1.0, "{gate}");
    }
}
