//! The search for amp, pedal, gain and tone controls.

use crate::measure::{BANDS, CHARACTER, LOWEST, Measures, PER_OCTAVE, RATE, band_hz};
use ampwright_engine::cab::{self, Response};
use ampwright_engine::chain::Chain;
use ampwright_engine::dsp::db_to_gain;
use ampwright_engine::dsp::spectrum::minimum_phase_ir;
use ampwright_engine::loudness::{TARGET_LUFS, integrated_lufs};
use ampwright_engine::model::{
    AmpModel, CabModel, ChainSettings, DriveModel, MicModel, Pickup, PickupMatch,
};
use ampwright_engine::synth::{self, Phrase};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

/// What was played on the recording, as far as the caller knows.
pub enum Take<'a> {
    /// The player has played the same thing on their own guitar. This is the signal at the amp
    /// input in volts, at 48 kHz.
    Same(&'a [f32]),
    /// Nobody has: made-up phrases stand in for it.
    Unknown,
}

/// The tone that was found.
#[derive(Clone, Debug)]
pub struct Match {
    /// Asks for the user impulse response 1, which is [`Match::response`].
    pub settings: ChainSettings,
    /// Cabinet, microphone and the remaining correction in one, at 48 kHz.
    pub response: Vec<f32>,
    /// How far the sound of the distortion is from the recording, 0 is the same. Up to 1 is
    /// about what another riff does to the same tone.
    pub distance: f64,
    /// What the correction had to do, in dB on average.
    pub correction_db: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchError {
    /// The recording is silent or shorter than a third of a second.
    NothingToHear,
    /// The player's own take is.
    NothingPlayed,
    Cancelled,
}

impl std::fmt::Display for MatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::NothingToHear => "The recording is silent or too short.",
            Self::NothingPlayed => "Your own take is silent or too short.",
            Self::Cancelled => "Cancelled.",
        })
    }
}

impl std::error::Error for MatchError {}

/// By how much every number of the character changes from riff to riff with the same tone,
/// measured with `examples/explore.rs`.
const RIFF: [f64; CHARACTER] = [
    1.0, 4.5, 16.0, 16.0, 16.0, 16.0, 25.0, 25.0, 3.3, 1.7, 1.4, 2.7, 0.7, 0.6, 1.6, 1.6, 2.5, 2.2,
    0.42,
];
/// The same when the player has played the same riff: what is left is the hand.
const HAND: [f64; CHARACTER] = [
    0.4, 0.8, 1.0, 1.0, 1.0, 1.4, 2.5, 2.5, 1.0, 0.8, 0.8, 1.2, 0.3, 0.3, 0.4, 0.4, 0.4, 0.5, 0.12,
];

/// The cabinet in which every candidate is measured. The others are worked out from it.
const PROBE: (CabModel, MicModel) = (CabModel::V304x12, MicModel::DynamicEdge);
const DISTANCE_CM: f32 = 5.0;
const RESPONSE_SAMPLES: usize = 4096;

struct Search<'a> {
    target: &'a Measures,
    input: Vec<f32>,
    scale: &'static [f64; CHARACTER],
    /// Octaves over which the difference in tone is averaged.
    blur: f64,
    cabs: Vec<(CabModel, MicModel, [f64; BANDS])>,
    probe: [f64; BANDS],
    cancel: &'a AtomicBool,
}

#[derive(Clone)]
struct Candidate {
    settings: ChainSettings,
    /// What is still missing in every band after the best cabinet.
    rest: [f64; BANDS],
    distance: f64,
    score: f64,
}

/// Looks for the settings that turn `pickup` into the recorded sound. `recording` is mono at
/// 48 kHz, `progress` runs from 0 to 1 and is called from several threads.
pub fn find(
    recording: &[f32],
    take: Take,
    pickup: Pickup,
    progress: &(dyn Fn(f32) + Sync),
    cancel: &AtomicBool,
) -> Result<Match, MatchError> {
    let target = Measures::of(recording).ok_or(MatchError::NothingToHear)?;
    let mut base = ChainSettings::default();
    base.pickup = PickupMatch {
        on: true,
        source: pickup,
        target: pickup,
        offset_db: 0.0,
    };
    (base.cab.model, base.cab.mic) = PROBE;
    base.cab.distance_cm = DISTANCE_CM;

    let (input, scale, blur) = match take {
        Take::Same(volts) => {
            Measures::of(volts).ok_or(MatchError::NothingPlayed)?;
            (volts.to_vec(), &HAND, 0.1)
        }
        Take::Unknown => (Vec::new(), &RIFF, 0.3),
    };
    let cabs = CabModel::ALL
        .iter()
        .flat_map(|cab| MicModel::ALL.iter().map(|mic| (*cab, *mic)))
        .filter_map(|(cab, mic)| Some((cab, mic, response_db(cab, mic)?)))
        .collect();
    let mut search = Search {
        target: &target,
        input,
        scale,
        blur,
        cabs,
        probe: response_db(PROBE.0, PROBE.1).expect("the probe is a cabinet"),
        cancel,
    };

    let grid = grid(&base);
    let refining = 4 * 4 + 2 * 8;
    let total = grid.len() + refining + if search.input.is_empty() { 12 } else { 0 };
    let done = AtomicUsize::new(0);
    let step = || {
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        progress((n as f32 / total as f32).min(1.0));
    };

    if search.input.is_empty() {
        search.input = search.play_along(recording, &base, pickup, &step)?;
    }
    let mut found = search.try_all(grid, &step)?;
    found.sort_by(|a, b| a.score.total_cmp(&b.score));

    // The four best amps get a closer look at their gain.
    let mut leaders: Vec<Candidate> = Vec::new();
    for c in found {
        let rig = |c: &Candidate| {
            (
                c.settings.amp.model,
                c.settings.drive.on,
                c.settings.drive.model,
            )
        };
        if leaders.len() < 4 && leaders.iter().all(|l| rig(l) != rig(&c)) {
            leaders.push(c);
        }
    }
    let closer = leaders
        .iter()
        .flat_map(|c| {
            [-1.6, -0.8, 0.8, 1.6].map(|by| {
                let mut s = c.settings;
                let knob = if s.drive.on {
                    &mut s.drive.drive
                } else {
                    &mut s.amp.gain
                };
                *knob = (*knob + by).clamp(0.0, 10.0);
                s
            })
        })
        .collect();
    leaders.extend(search.try_all(closer, &step)?);
    let mut best = lowest(leaders);

    // Then the tone controls, so that the correction has less to do.
    for by in [2.0, 1.0] {
        let turned = (0..4)
            .flat_map(|knob| [-by, by].map(|by| (knob, by)))
            .map(|(knob, by)| {
                let mut s = best.settings;
                let amp = &mut s.amp;
                let knob = match knob {
                    0 => &mut amp.bass,
                    1 => &mut amp.middle,
                    2 => &mut amp.treble,
                    _ => &mut amp.presence,
                };
                *knob = (*knob + by).clamp(0.0, 10.0);
                s
            })
            .collect();
        let mut turned = search.try_all(turned, &step)?;
        turned.push(best);
        best = lowest(turned);
    }
    progress(1.0);
    Ok(search.finish(best))
}

fn lowest(found: Vec<Candidate>) -> Candidate {
    found
        .into_iter()
        .min_by(|a, b| a.score.total_cmp(&b.score))
        .expect("there is always one")
}

/// Every amp from clean to full, and the pedals that no amp can stand in for.
fn grid(base: &ChainSettings) -> Vec<ChainSettings> {
    let mut all = Vec::new();
    for &model in AmpModel::ALL {
        for gain in [1.0, 3.0, 5.0, 7.0, 9.0] {
            // Straight into the desk is a clean sound; there are better distortions.
            if model == AmpModel::Direct && gain > 3.0 {
                continue;
            }
            let mut s = *base;
            s.amp.model = model;
            s.amp.gain = gain;
            all.push(s);
        }
    }
    // A drive pedal as a boost in front of an amp that is loud already.
    for model in [AmpModel::Brit800, AmpModel::UsLead, AmpModel::UsHighGain] {
        for gain in [4.0, 7.0] {
            let mut s = *base;
            s.amp.model = model;
            s.amp.gain = gain;
            s.drive.on = true;
            s.drive.model = DriveModel::GreenOverdrive;
            (s.drive.drive, s.drive.level) = (1.5, 8.0);
            all.push(s);
        }
    }
    for amp in [AmpModel::UsClean, AmpModel::BritPlexi] {
        for model in [
            DriveModel::HardDistortion,
            DriveModel::RoundFuzz,
            DriveModel::BigFuzz,
            DriveModel::OctaveFuzz,
        ] {
            for drive in [3.0, 7.0] {
                let mut s = *base;
                s.amp.model = amp;
                s.amp.gain = 3.5;
                s.drive.on = true;
                s.drive.model = model;
                s.drive.drive = drive;
                all.push(s);
            }
        }
    }
    all
}

/// Level of a cabinet in every band in dB.
fn response_db(cab: CabModel, mic: MicModel) -> Option<[f64; BANDS]> {
    let response = Response::new(cab, mic, DISTANCE_CM as f64)?;
    Some(std::array::from_fn(|b| {
        20.0 * response.magnitude(band_hz(b)).max(1e-9).log10()
    }))
}

/// How much a band counts: the range in which a guitar cabinet has something to say.
fn weight(band: usize) -> f64 {
    let hz = band_hz(band);
    if hz < 95.0 || hz > 7000.0 {
        0.15
    } else if hz > 5000.0 {
        0.5
    } else {
        1.0
    }
}

/// What it costs, in dB, to put an amp on a cabinet it is rarely seen with. This decides about
/// the lows and highs when the recording has none.
fn unusual(amp: AmpModel, cab: CabModel) -> f64 {
    let usual: &[CabModel] = match amp {
        AmpModel::UsTweed => &[CabModel::Tweed4x10],
        AmpModel::UsClean => &[CabModel::Us2x12, CabModel::Us1x12],
        AmpModel::UsLead => &[CabModel::Us1x12, CabModel::V304x12],
        AmpModel::UsHighGain => &[CabModel::V304x12],
        AmpModel::BritChime => &[CabModel::Blue2x12],
        AmpModel::BritPlexi | AmpModel::BritLoudClean => &[CabModel::Green4x12],
        AmpModel::Brit800 => &[CabModel::V304x12, CabModel::Green4x12],
        AmpModel::SolidStateClean => &[CabModel::Solid2x12],
        AmpModel::Direct => return 0.0,
    };
    match cab {
        cab if usual.contains(&cab) => 0.0,
        CabModel::AcousticBody => 2.0,
        _ => 0.8,
    }
}

/// How much a band can be believed. Where no note was played there is only the rest of the
/// notes next to it, and a difference there means nothing.
fn trust(heard: &[f64; BANDS]) -> [f64; BANDS] {
    std::array::from_fn(|b| {
        let near = &heard[b.saturating_sub(PER_OCTAVE)..(b + PER_OCTAVE + 1).min(BANDS)];
        let loudest = near.iter().copied().fold(f64::MIN, f64::max);
        (1.0 - (loudest - heard[b] - 4.0) / 16.0).clamp(0.01, 1.0)
    })
}

/// Averages neighbours, and takes the overall level out.
fn smooth(bands: &[f64; BANDS], trust: &[f64; BANDS], octaves: f64) -> [f64; BANDS] {
    let sigma = octaves * PER_OCTAVE as f64;
    let believed = |j: usize| weight(j) * trust[j];
    let level = (0..BANDS).map(|j| believed(j) * bands[j]).sum::<f64>()
        / (0..BANDS).map(believed).sum::<f64>();
    let mut out: [f64; BANDS] = std::array::from_fn(|i| {
        // Without anything to go by, nothing is corrected.
        let (mut sum, mut all) = (0.0, 0.03);
        for (j, x) in bands.iter().enumerate() {
            let d = (i as f64 - j as f64) / sigma;
            let w = (-0.5 * d * d).exp() * believed(j);
            sum += w * (x - level);
            all += w;
        }
        sum / all
    });
    let mean =
        (0..BANDS).map(|b| weight(b) * out[b]).sum::<f64>() / (0..BANDS).map(weight).sum::<f64>();
    out.iter_mut().for_each(|x| *x -= mean);
    out
}

fn spread(bands: &[f64; BANDS]) -> f64 {
    let power: f64 = (0..BANDS).map(|b| weight(b) * bands[b] * bands[b]).sum();
    (power / (0..BANDS).map(weight).sum::<f64>()).sqrt()
}

pub(crate) fn render(
    settings: &ChainSettings,
    input: &[f32],
    response: Option<&[f32]>,
) -> Vec<f32> {
    let mut chain = Chain::new(settings, RATE, response);
    let (mut left, mut right) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    chain.process(input, &mut left, &mut right);
    left
}

impl Search<'_> {
    /// Renders and judges all of them, on all processor cores but two.
    fn try_all(
        &self,
        settings: Vec<ChainSettings>,
        step: &(dyn Fn() + Sync),
    ) -> Result<Vec<Candidate>, MatchError> {
        let next = AtomicUsize::new(0);
        let cores = thread::available_parallelism().map_or(2, |n| n.get());
        let workers = cores.saturating_sub(2).clamp(1, settings.len().max(1));
        let found = thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        while let Some(s) = settings.get(next.fetch_add(1, Ordering::Relaxed)) {
                            if self.cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            mine.extend(self.judge(s, &self.input));
                            step();
                        }
                        mine
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().expect("judging does not panic"))
                .collect::<Vec<_>>()
        });
        if self.cancel.load(Ordering::Relaxed) || found.is_empty() {
            return Err(MatchError::Cancelled);
        }
        Ok(found)
    }

    fn judge(&self, settings: &ChainSettings, input: &[f32]) -> Option<Candidate> {
        let heard = Measures::of(&render(settings, input, None))?;
        let distance = self.distance(&heard);
        let trust = {
            let (a, b) = (trust(&heard.spectrum), trust(&self.target.spectrum));
            std::array::from_fn(|i| a[i].min(b[i]))
        };
        let bare: [f64; BANDS] =
            std::array::from_fn(|b| self.target.spectrum[b] - heard.spectrum[b] + self.probe[b]);
        let (cab, mic, rest) = self
            .cabs
            .iter()
            .map(|(cab, mic, db)| {
                let rest = std::array::from_fn(|b| bare[b] - db[b]);
                (cab, mic, smooth(&rest, &trust, self.blur))
            })
            .min_by(|a, b| {
                let cost = |c: &(&CabModel, &MicModel, [f64; BANDS])| {
                    spread(&c.2) + unusual(settings.amp.model, *c.0)
                };
                cost(a).total_cmp(&cost(b))
            })?;
        let mut settings = *settings;
        settings.cab.model = *cab;
        settings.cab.mic = *mic;
        // A filter can repair the tone but not the distortion.
        // Of two equals, the one with fewer things to understand.
        let pedal = if settings.drive.on { 0.08 } else { 0.0 };
        let score = distance * distance + (spread(&rest) / 6.0).powi(2) + pedal;
        Some(Candidate {
            settings,
            rest,
            distance,
            score,
        })
    }

    fn distance(&self, heard: &Measures) -> f64 {
        let sum: f64 = (0..CHARACTER)
            .map(|i| ((heard.character[i] - self.target.character[i]) / self.scale[i]).powi(2))
            .sum();
        (sum / CHARACTER as f64).sqrt()
    }

    /// Roughly the lowest note of the recording in Hz: below it the spectrum falls off a cliff.
    fn lowest_note(&self) -> f64 {
        let s = &self.target.spectrum;
        let loudest = s.iter().copied().fold(f64::MIN, f64::max);
        let first = s.iter().position(|x| *x > loudest - 14.0).unwrap_or(0);
        band_hz(first).clamp(65.0, 660.0)
    }

    /// A take that behaves most like the recording: its own notes as far as they can be heard,
    /// or one of the made-up phrases.
    fn play_along(
        &self,
        recording: &[f32],
        base: &ChainSettings,
        pickup: Pickup,
        step: &(dyn Fn() + Sync),
    ) -> Result<Vec<f32>, MatchError> {
        let seconds = recording.len() as f64 / RATE;
        let mut takes = vec![synth::play(
            &crate::notes::listen(recording),
            pickup,
            seconds,
            RATE,
        )];
        for phrase in [Phrase::Arpeggio, Phrase::Riff] {
            let (notes, _) = phrase.notes(40.0);
            let bottom = notes.iter().fold(f64::MAX, |m, n| m.min(n.hz));
            let up = (12.0 * (self.lowest_note() / bottom).log2()).round();
            let (notes, seconds) = phrase.notes(40.0 + up);
            takes.push(synth::play(&notes, pickup, seconds, RATE));
        }
        let mut best: Option<(f64, Vec<f32>)> = None;
        for (i, input) in takes.into_iter().enumerate() {
            let tries: Vec<_> = [
                (AmpModel::UsClean, 2.0),
                (AmpModel::BritPlexi, 3.0),
                (AmpModel::BritPlexi, 7.0),
                (AmpModel::UsHighGain, 6.0),
            ]
            .map(|(model, gain)| {
                let mut s = *base;
                s.amp.model = model;
                s.amp.gain = gain;
                s
            })
            .into();
            let input_ref = &input;
            let scores: Vec<f64> = thread::scope(|scope| {
                let jobs: Vec<_> = tries
                    .iter()
                    .map(|s| scope.spawn(move || self.judge(s, input_ref).map(|c| c.distance)))
                    .collect();
                jobs.into_iter()
                    .filter_map(|j| j.join().expect("judging does not panic"))
                    .collect()
            });
            tries.iter().for_each(|_| step());
            if self.cancel.load(Ordering::Relaxed) {
                return Err(MatchError::Cancelled);
            }
            // The real notes also have the right pitches, which the distance does not see.
            let bonus = if i == 0 { 0.6 } else { 1.0 };
            let score = bonus * scores.into_iter().fold(f64::MAX, f64::min);
            if best.as_ref().is_none_or(|(b, _)| score < *b) {
                best = Some((score, input));
            }
        }
        Ok(best.expect("there are phrases").1)
    }

    /// Puts cabinet and correction into one response and sets the level.
    fn finish(&self, best: Candidate) -> Match {
        let cab = Response::new(
            best.settings.cab.model,
            best.settings.cab.mic,
            DISTANCE_CM as f64,
        )
        .expect("only real cabinets are tried");
        let correction = |hz: f64| {
            let x = (hz.max(LOWEST) / LOWEST).log2() * PER_OCTAVE as f64;
            let i = (x as usize).min(BANDS - 2);
            let t = (x - i as f64).min(1.0);
            (best.rest[i] * (1.0 - t) + best.rest[i + 1] * t).clamp(-20.0, 14.0)
        };
        let raw = minimum_phase_ir(RATE, RESPONSE_SAMPLES, |hz| {
            cab.magnitude(hz) * db_to_gain(correction(hz))
        });
        let response = cab::prepare_user_ir(&raw, RATE, RATE);
        let mut settings = best.settings;
        settings.cab.user_ir = 1;
        let played = render(&settings, &self.input, Some(&response));
        let loudness = integrated_lufs(&played, &played, RATE).unwrap_or(TARGET_LUFS);
        settings.makeup_db = ((TARGET_LUFS - loudness) as f32).clamp(-60.0, 60.0);
        Match {
            settings,
            response,
            distance: best.distance,
            correction_db: spread(&best.rest),
        }
    }
}
