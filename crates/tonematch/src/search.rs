//! The search for amp, pedal and gain, and the check afterwards.

use crate::measure::{BANDS, LOWEST, Measures, PER_OCTAVE, RATE, Room, band_hz, moments, rms};
use crate::notes::listen;
use ampwright_engine::cab::Response;
use ampwright_engine::chain::Chain;
use ampwright_engine::dsp::filters::Coeffs;
use ampwright_engine::model::{
    AmpModel, Cab, CabModel, ChainSettings, DriveModel, EQ_BANDS, EqBand, MicModel, Pickup,
    PickupMatch,
};
use ampwright_engine::synth;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use thread_priority::{ThreadPriority, set_current_thread_priority};

/// What came out of a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Clearly closer to the recording than the starting tone, and close to it.
    Close,
    /// Clearly closer than the starting tone, but still far from the recording.
    Rough,
    /// Not clearly closer than the starting tone, which should stay.
    NotCloser,
    /// A clean guitar, or nearly. How dirty it is cannot be told well enough: in tests many clean
    /// tones came back with a distortion that was not on the recording.
    Clean,
}

/// The tone that the player has now.
#[derive(Clone, Copy, Debug)]
pub struct Start<'a> {
    pub settings: ChainSettings,
    /// The impulse response that `settings.cab.user_ir` stands for, at 48 kHz.
    pub ir: Option<&'a [f32]>,
}

/// The tone that was found.
#[derive(Clone, Debug)]
pub struct Match {
    pub settings: ChainSettings,
    pub verdict: Verdict,
    /// How far the starting tone is from the part of the recording that the search did not
    /// hear, in dB.
    pub before: f64,
    /// The same for the tone that was found.
    pub after: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchError {
    /// The recording is silent or too short.
    NothingToHear,
    Cancelled,
}

impl std::fmt::Display for MatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::NothingToHear => "This part is silent or too short.",
            Self::Cancelled => "Stopped.",
        })
    }
}

impl std::error::Error for MatchError {}

/// The cabinet in which every candidate is measured. The others are worked out from it.
const PROBE: (CabModel, MicModel) = (CabModel::V304x12, MicModel::DynamicEdge);
const DISTANCE_CM: f32 = 5.0;
/// This part of the recording is kept back for the check.
const KEPT_BACK: f64 = 0.35;
/// The check has to get better by this factor and by this many dB. Below that the two tones are
/// as close as makes no difference, or the notes were heard wrong.
const CLEARLY: (f64, f64) = (0.8, 1.0);
/// From here on a tone is not close, whatever it was before.
const FAR_DB: f64 = 7.0;
/// A recording may as well be clean when a clean amp explains it as well as the best one does, up
/// to the first number in dB; or up to the second one, if it is as good in the check, too.
const AS_GOOD_AS_CLEAN_DB: (f64, f64) = (0.2, 0.9);
const AS_GOOD_IN_THE_CHECK: f64 = 1.3;

/// Lets everything else on the computer go first, above all the sound. Meant for threads that
/// only read or search.
pub fn step_back() {
    // It works without, so a system that does not allow it is no trouble.
    let _ = set_current_thread_priority(ThreadPriority::Min);
}

struct Search<'a> {
    target: Measures,
    room: Room,
    input: Vec<f32>,
    cabs: Vec<(CabModel, MicModel, [f64; BANDS])>,
    probe: [f64; BANDS],
    cancel: &'a AtomicBool,
}

#[derive(Clone)]
struct Candidate {
    settings: ChainSettings,
    /// What is still missing in every band after the best cabinet.
    rest: [f64; BANDS],
    /// What no filter can explain, in dB, and a little of what one has to.
    score: f64,
}

/// Looks for the settings that turn `pickup` into the recorded sound. `recording` is mono at
/// 48 kHz, `progress` runs from 0 to 1 and is called from several threads.
pub fn find(
    recording: &[f32],
    pickup: Pickup,
    start: Start,
    progress: &(dyn Fn(f32) + Sync),
    cancel: &AtomicBool,
) -> Result<Match, MatchError> {
    let base = base(pickup);
    let (search, played, cut) = prepare(recording, pickup, cancel)?;

    let mut grid = grid(&base);
    // The player may have found the amp already.
    let own = start.settings;
    if own.amp.on {
        grid.push(ChainSettings {
            amp: own.amp,
            drive: own.drive,
            comp: own.comp,
            ..base
        });
    }
    let total = grid.len() + 4 * 4;
    let done = AtomicUsize::new(0);
    let step = || {
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        progress((n as f32 / total as f32).min(1.0));
    };
    let mut found = search.try_all(grid, &step)?;
    found.sort_by(|a, b| a.score.total_cmp(&b.score));

    let clean = found.iter().find(|c| is_clean(&c.settings)).cloned();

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
    let best = leaders
        .into_iter()
        .min_by(|a, b| a.score.total_cmp(&b.score))
        .expect("there is always one");
    let settings = finish(&best);
    if cancel.load(Ordering::Relaxed) {
        return Err(MatchError::Cancelled);
    }

    let kept = &recording[cut..];
    let check = |settings: &ChainSettings, ir: Option<&[f32]>| {
        let mut settings = *settings;
        settings.pickup.source = pickup;
        moments(kept, &render(&settings, ir, &played)[cut..])
    };
    let (before, after) = (check(&own, start.ir), check(&settings, None));
    let sounds_clean = clean.is_some_and(|clean| {
        let by = clean.score - best.score;
        by < AS_GOOD_AS_CLEAN_DB.0
            || by < AS_GOOD_AS_CLEAN_DB.1
                && check(&finish(&clean), None) < AS_GOOD_IN_THE_CHECK * after
    });
    progress(1.0);
    let verdict = if sounds_clean {
        Verdict::Clean
    } else if after > before * CLEARLY.0 || after > before - CLEARLY.1 {
        Verdict::NotCloser
    } else if after > FAR_DB {
        Verdict::Rough
    } else {
        Verdict::Close
    };
    Ok(Match {
        settings,
        verdict,
        before,
        after,
    })
}

fn base(pickup: Pickup) -> ChainSettings {
    ChainSettings {
        pickup: PickupMatch {
            on: true,
            source: pickup,
            target: pickup,
            offset_db: 0.0,
        },
        cab: Cab {
            on: true,
            model: PROBE.0,
            mic: PROBE.1,
            distance_cm: DISTANCE_CM,
            user_ir: 0,
        },
        ..ChainSettings::default()
    }
}

fn prepare<'a>(
    recording: &[f32],
    pickup: Pickup,
    cancel: &'a AtomicBool,
) -> Result<(Search<'a>, Vec<f32>, usize), MatchError> {
    let cut = (recording.len() as f64 * (1.0 - KEPT_BACK)) as usize;
    let room = Room::of(recording);
    let target = Measures::of(&recording[..cut]).ok_or(MatchError::NothingToHear)?;
    // The same notes on the player's guitar, as far as they can be heard.
    let seconds = recording.len() as f64 / RATE;
    let played = synth::play(&listen(recording), pickup, seconds, RATE);
    let cabs = CabModel::ALL
        .iter()
        .flat_map(|cab| MicModel::ALL.iter().map(|mic| (*cab, *mic)))
        .filter_map(|(cab, mic)| Some((cab, mic, response_db(cab, mic)?)))
        .collect();
    let search = Search {
        target,
        room,
        input: played[..cut].to_vec(),
        cabs,
        probe: response_db(PROBE.0, PROBE.1).expect("the probe is a cabinet"),
        cancel,
    };
    Ok((search, played, cut))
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
    // A compressor keeps a clean amp as even as distortion would.
    for model in [AmpModel::UsClean, AmpModel::SolidStateClean] {
        for gain in [2.0, 5.0] {
            for sustain in [3.0, 6.0] {
                let mut s = *base;
                s.amp.model = model;
                s.amp.gain = gain;
                s.comp.on = true;
                s.comp.sustain = sustain;
                all.push(s);
            }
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

/// Nothing in it breaks up. Only right for what is in the [`grid`].
fn is_clean(s: &ChainSettings) -> bool {
    let up_to = match s.amp.model {
        AmpModel::Direct | AmpModel::SolidStateClean => 10.0,
        AmpModel::UsClean | AmpModel::BritLoudClean => 5.0,
        AmpModel::UsTweed | AmpModel::BritChime => 3.0,
        AmpModel::UsLead | AmpModel::BritPlexi => 1.0,
        AmpModel::UsHighGain | AmpModel::Brit800 => 0.0,
    };
    !s.drive.on && s.amp.gain <= up_to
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

fn spread(bands: &[f64; BANDS]) -> f64 {
    let power: f64 = (0..BANDS).map(|b| weight(b) * bands[b] * bands[b]).sum();
    (power / (0..BANDS).map(weight).sum::<f64>()).sqrt()
}

fn render(settings: &ChainSettings, ir: Option<&[f32]>, input: &[f32]) -> Vec<f32> {
    let mut chain = Chain::new(settings, RATE, ir);
    let (mut left, mut right) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    chain.process(input, &mut left, &mut right);
    left
}

/// An amp whose gain is all the way down gives nothing. Brought to the level of the recording,
/// what is left of it would be compared as if it were a sound.
const SILENT: f64 = 1e-4;

/// A band is believed when it can be compared in this part of the moments.
const ENOUGH: f64 = 0.03;

impl Search<'_> {
    /// Renders and judges all of them, on half of the processor's cores: somebody may be
    /// playing meanwhile.
    fn try_all(
        &self,
        settings: Vec<ChainSettings>,
        step: &(dyn Fn() + Sync),
    ) -> Result<Vec<Candidate>, MatchError> {
        let next = AtomicUsize::new(0);
        let cores = thread::available_parallelism().map_or(2, |n| n.get());
        let workers = (cores / 2).clamp(1, 6);
        let found = thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| {
                        step_back();
                        let mut mine = Vec::new();
                        while let Some(s) = settings.get(next.fetch_add(1, Ordering::Relaxed)) {
                            if self.cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            mine.extend(self.judge(s));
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

    fn judge(&self, settings: &ChainSettings) -> Option<Candidate> {
        let sound = render(settings, None, &self.input);
        if rms(&sound) < SILENT {
            return None;
        }
        let heard = Measures::of(&self.room.record(&sound))?;
        let (missing, evidence, uneven) = self.missing(&heard);
        let (cab, mic, rest) = self
            .cabs
            .iter()
            .map(|(cab, mic, db)| {
                let rest = std::array::from_fn(|b| missing[b] + self.probe[b] - db[b]);
                (cab, mic, smooth(&rest, &evidence))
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
        Some(Candidate {
            settings,
            rest,
            score: uneven + 0.5 * spread(&rest),
        })
    }

    /// What a filter has to add in every band, how much there is to go by, and what is left
    /// that no filter can add, in dB. Both sounds hold the same notes, so they are compared
    /// moment by moment: a note that was heard wrong spoils its own moments and not the average.
    fn missing(&self, heard: &Measures) -> ([f64; BANDS], [f64; BANDS], f64) {
        let mut missing = [0.0; BANDS];
        let mut uneven = [0.0; 6];
        let mut counted = [0.0; 6];
        let mut evidence = [0.0; BANDS];
        let pairs: Vec<_> = self.target.bands.iter().zip(&heard.bands).collect();
        let loudest = |f: &[f64; BANDS]| f.iter().copied().fold(f64::MIN, f64::max);
        let top = pairs.iter().map(|p| loudest(p.0)).fold(f64::MIN, f64::max);
        for b in 0..BANDS {
            // Only bands in which a note sounds say something about the filter.
            let near = |f: &[f64; BANDS]| {
                let near = &f[b.saturating_sub(3)..(b + 4).min(BANDS)];
                near.iter().copied().fold(f64::MIN, f64::max)
            };
            let believe = |f: &[f64; BANDS]| {
                let gap = near(f) - f[b];
                let hiss = f[b] - self.room.hiss_db(b);
                let quiet = loudest(f) - f[b];
                (1.0 - gap / 12.0).clamp(0.0, 1.0)
                    * ((hiss - 3.0) / 9.0).clamp(0.0, 1.0)
                    * ((55.0 - quiet) / 15.0).clamp(0.0, 1.0)
            };
            let mut all: Vec<(f64, f64)> = pairs
                .iter()
                .filter(|(t, _)| loudest(t) > top - 30.0)
                .map(|(t, h)| (t[b] - h[b], believe(t) * believe(h)))
                .filter(|x| x.1 > 0.0)
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let sum: f64 = all.iter().map(|x| x.1).sum();
            let mut passed = 0.0;
            for (db, w) in &all {
                passed += w;
                if passed >= sum / 2.0 {
                    missing[b] = *db;
                    break;
                }
            }
            evidence[b] = (sum / pairs.len() as f64 / ENOUGH).min(1.0);
            let broad = ((b.max(3) - 3) / 6).min(5);
            for (db, w) in &all {
                uneven[broad] += w * (db - missing[b]).abs().min(20.0);
                counted[broad] += w;
            }
        }
        let uneven = uneven.iter().zip(counted);
        let uneven: f64 = uneven.map(|(u, c)| u / f64::max(c, 1e-9)).sum();
        (missing, evidence, uneven / 6.0)
    }
}

/// Turns the correction into the equalizer behind the cabinet, so that the tone is one like
/// all others: a few numbers in a small file, and every one of them can be turned.
fn finish(best: &Candidate) -> ChainSettings {
    ChainSettings {
        eq: equalizer(&best.rest),
        eq_on: true,
        ..best.settings
    }
}

/// The most that a band of the equalizer adds or takes away.
const MOST_DB: f64 = 12.0;

/// Five peaks that come close to a curve.
fn equalizer(wanted: &[f64; BANDS]) -> [EqBand; EQ_BANDS] {
    // Logarithm of frequency and width, and the gain.
    type Peak = [f64; 3];
    let curve = |p: &Peak| -> [f64; BANDS] {
        let filter = Coeffs::peak(p[0].exp2(), p[2], p[1].exp2(), RATE);
        std::array::from_fn(|b| 20.0 * filter.magnitude(band_hz(b), RATE).log10())
    };
    let mut peaks: [Peak; EQ_BANDS] = [110.0, 280.0, 700.0, 1800.0, 4500.0f64].map(|hz| {
        let near = ((hz / LOWEST).log2() * PER_OCTAVE as f64).round() as usize;
        [hz.log2(), 0.0, wanted[near].clamp(-MOST_DB, MOST_DB)]
    });
    let mut curves = peaks.map(|p| curve(&p));
    let miss = |curves: &[[f64; BANDS]; EQ_BANDS], peaks: &[Peak; EQ_BANDS]| {
        let left = std::array::from_fn(|b| wanted[b] - curves.iter().map(|c| c[b]).sum::<f64>());
        // Of two ways the gentler one.
        spread(&left).powi(2) + 0.002 * peaks.iter().map(|p| p[2] * p[2]).sum::<f64>()
    };
    let mut best = miss(&curves, &peaks);
    let mut steps = [0.5, 0.5, 2.0];
    for _ in 0..60 {
        let mut better = false;
        for i in 0..EQ_BANDS {
            for (n, step) in steps.into_iter().enumerate() {
                for by in [-step, step] {
                    let mut tried = peaks;
                    tried[i][n] = (tried[i][n] + by).clamp(
                        [80f64.log2(), -1.5, -MOST_DB][n],
                        [7000f64.log2(), 1.5, MOST_DB][n],
                    );
                    let mut with = curves;
                    with[i] = curve(&tried[i]);
                    let left = miss(&with, &tried);
                    if left < best {
                        (best, peaks, curves, better) = (left, tried, with, true);
                    }
                }
            }
        }
        if !better {
            steps = steps.map(|s| s / 2.0);
        }
    }
    peaks.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let round = |x: f64, to: f64| ((x / to).round() * to) as f32;
    peaks.map(|p| EqBand {
        freq_hz: round(p[0].exp2(), 5.0),
        gain_db: round(p[2], 0.1),
        q: round(p[1].exp2(), 0.05),
    })
}

/// Averages neighbours by how much there is to go by, and takes the overall level out. Where
/// there is nothing to go by, nothing is corrected.
fn smooth(bands: &[f64; BANDS], evidence: &[f64; BANDS]) -> [f64; BANDS] {
    const PRIOR: f64 = 0.1;
    let sigma = 0.25 * PER_OCTAVE as f64;
    let believed = |j: usize| weight(j) * evidence[j];
    let sum: f64 = (0..BANDS).map(believed).sum();
    let level = (0..BANDS).map(|j| believed(j) * bands[j]).sum::<f64>() / sum.max(1e-9);
    let mut out: [f64; BANDS] = std::array::from_fn(|i| {
        let (mut sum, mut all) = (0.0, PRIOR);
        for (j, x) in bands.iter().enumerate() {
            let d = (i as f64 - j as f64) / sigma;
            let w = (-0.5 * d * d).exp() * evidence[j];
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_equalizer_follows_a_curve() {
        // A dark cabinet that has to become a bright one.
        let dark = response_db(CabModel::Green4x12, MicModel::DynamicEdge).unwrap();
        let bright = response_db(CabModel::Us2x12, MicModel::DynamicEdge).unwrap();
        let wanted = std::array::from_fn(|b| bright[b] - dark[b]);
        let level = (0..BANDS).map(|b| weight(b) * wanted[b]).sum::<f64>()
            / (0..BANDS).map(weight).sum::<f64>();
        let wanted: [f64; BANDS] = wanted.map(|x: f64| (x - level).clamp(-10.0, 10.0));
        let bands = equalizer(&wanted);
        let left = std::array::from_fn(|b| {
            let db = |p: &EqBand| {
                let filter = Coeffs::peak(p.freq_hz as f64, p.gain_db as f64, p.q as f64, RATE);
                20.0 * filter.magnitude(band_hz(b), RATE).log10()
            };
            wanted[b] - bands.iter().map(db).sum::<f64>()
        });
        let (before, after) = (spread(&wanted), spread(&left));
        assert!(after < 0.5 * before, "{before} dB, {after} dB are left");
        assert!(bands.iter().all(|b| b.gain_db.abs() <= MOST_DB as f32));
        assert!(bands.is_sorted_by_key(|b| b.freq_hz));
    }

    #[test]
    fn a_silent_amp_is_no_candidate() {
        let pickup = Pickup::default();
        let strum = [40.0, 47.0, 52.0].map(|key| synth::Note::new(0.1, synth::midi_hz(key), 4.0));
        let recording = synth::play(&strum, pickup, 5.0, RATE);
        let go_on = AtomicBool::new(false);
        let (search, ..) = prepare(&recording, pickup, &go_on).unwrap();
        for &model in AmpModel::ALL {
            let mut s = base(pickup);
            s.amp.model = model;
            for gain in [0.0, 1.0, 5.0] {
                s.amp.gain = gain;
                let level = rms(&render(&s, None, &search.input));
                let judged = search.judge(&s).is_some();
                assert_eq!(judged, level >= SILENT, "{model:?} at {gain}: {level}");
                assert!(judged || gain == 0.0, "{model:?} at {gain}: {level}");
            }
        }
        let mut s = base(pickup);
        (s.amp.model, s.amp.gain) = (AmpModel::UsHighGain, 0.0);
        assert!(search.judge(&s).is_none());
    }

    #[test]
    fn nothing_is_corrected_without_anything_to_go_by() {
        let odd = std::array::from_fn(|b| if b % 2 == 0 { 12.0 } else { -12.0 });
        assert_eq!(smooth(&odd, &[0.0; BANDS]), [0.0; BANDS]);
    }
}
