//! Loudspeaker cabinets and microphones as magnitude curves, turned into minimum-phase
//! impulse responses.
//!
//! No impulse response of a real cabinet is used. The speakers and one microphone follow the
//! charts that their makers print in data sheets; what the place of the microphone, the other
//! speakers in the box and its open or closed back do to them is calculated.

use crate::dsp::db_to_gain;
use crate::dsp::spectrum::{minimum_phase_ir, response_at};
use crate::model::{CabModel, MicModel};
use std::f64::consts::PI;

const SPEED_OF_SOUND: f64 = 343.0;
/// Length of a generated response.
const LENGTH_SECONDS: f64 = 0.045;
/// Longest user response that is kept.
pub const MAX_USER_IR_SECONDS: f64 = 0.170;

/// Frequency and level in dB. Between the points the level is linear over log frequency.
type Chart = &'static [(f64, f64)];

/// Speakers on a large baffle, on the axis at one metre. Read by eye, to about 1 dB, from the
/// charts that Jensen (C12Q, C12N, P10R) and Celestion (Blue, G12M, Vintage 30) print in
/// their data sheets.
mod speakers {
    use super::Chart;

    #[rustfmt::skip]
    pub const C12Q: Chart = &[
        (40.0, 77.0), (50.0, 83.0), (60.0, 87.0), (70.0, 92.0), (80.0, 96.5), (100.0, 98.3),
        (150.0, 98.0), (200.0, 95.0), (300.0, 93.0), (400.0, 90.3), (500.0, 93.0), (700.0, 96.5),
        (900.0, 98.0), (1200.0, 98.3), (1500.0, 94.7), (1700.0, 99.5), (2000.0, 107.5),
        (2600.0, 108.0), (3200.0, 103.8), (3600.0, 105.5), (4000.0, 102.0), (4500.0, 97.0),
        (5000.0, 90.0), (5500.0, 85.0), (6500.0, 80.0), (7500.0, 74.0), (10_000.0, 70.0),
    ];
    #[rustfmt::skip]
    pub const C12N: Chart = &[
        (40.0, 73.5), (50.0, 78.5), (60.0, 83.0), (80.0, 91.5), (100.0, 97.5), (150.0, 101.0),
        (200.0, 99.0), (300.0, 97.0), (400.0, 94.5), (600.0, 97.5), (800.0, 98.5),
        (1000.0, 101.0), (1200.0, 105.0), (1450.0, 98.0), (1600.0, 95.5), (1700.0, 102.0),
        (2000.0, 109.0), (2500.0, 106.0), (3000.0, 103.5), (3500.0, 106.5), (4000.0, 104.0),
        (4500.0, 103.0), (5000.0, 98.0), (5400.0, 94.5), (5700.0, 98.5), (6300.0, 97.0),
        (7000.0, 92.0), (8000.0, 86.0), (10_000.0, 80.0),
    ];
    #[rustfmt::skip]
    pub const P10R: Chart = &[
        (40.0, 73.0), (50.0, 78.0), (60.0, 84.0), (70.0, 90.0), (80.0, 94.0), (100.0, 98.5),
        (130.0, 99.5), (200.0, 96.0), (300.0, 94.0), (400.0, 90.0), (500.0, 93.0), (700.0, 96.0),
        (900.0, 97.0), (1150.0, 100.0), (1500.0, 98.5), (1800.0, 96.0), (2000.0, 104.0),
        (2200.0, 106.0), (2500.0, 103.5), (2800.0, 106.5), (3200.0, 104.5), (3500.0, 107.5),
        (4200.0, 107.0), (5000.0, 101.0), (5600.0, 99.5), (6500.0, 93.0), (7500.0, 89.0),
        (9000.0, 85.0), (10_000.0, 86.0), (12_000.0, 78.0), (14_000.0, 70.0),
    ];
    #[rustfmt::skip]
    pub const BLUE: Chart = &[
        (40.0, 83.0), (50.0, 87.0), (60.0, 91.0), (80.0, 93.0), (100.0, 96.0), (200.0, 98.5),
        (270.0, 99.0), (400.0, 98.0), (500.0, 100.3), (700.0, 101.0), (900.0, 102.0),
        (1100.0, 99.0), (1300.0, 97.5), (1500.0, 95.0), (1800.0, 103.0), (2000.0, 104.5),
        (2400.0, 108.5), (2900.0, 103.0), (3300.0, 105.0), (3700.0, 106.0), (4500.0, 102.5),
        (5000.0, 101.0), (5600.0, 98.0), (6400.0, 91.0), (7200.0, 80.0), (8000.0, 83.0),
        (9500.0, 82.5), (11_000.0, 74.0), (15_000.0, 67.0),
    ];
    #[rustfmt::skip]
    pub const G12M: Chart = &[
        (40.0, 82.0), (50.0, 86.0), (60.0, 90.5), (80.0, 92.5), (100.0, 95.5), (150.0, 97.2),
        (270.0, 97.3), (400.0, 95.7), (500.0, 98.0), (700.0, 99.0), (900.0, 100.0),
        (1000.0, 98.0), (1200.0, 98.0), (1550.0, 95.5), (1800.0, 100.0), (2000.0, 103.0),
        (2350.0, 105.5), (2750.0, 100.5), (3250.0, 107.0), (4000.0, 104.0), (4500.0, 101.0),
        (5000.0, 99.0), (5700.0, 91.0), (6300.0, 87.0), (7000.0, 78.0), (10_000.0, 80.0),
        (12_000.0, 74.0), (18_000.0, 71.0),
    ];
    #[rustfmt::skip]
    pub const V30: Chart = &[
        (40.0, 85.0), (50.0, 88.0), (60.0, 91.0), (80.0, 92.5), (100.0, 94.7), (150.0, 97.2),
        (250.0, 99.0), (350.0, 97.8), (500.0, 100.3), (700.0, 100.8), (1000.0, 101.0),
        (1300.0, 98.3), (1500.0, 101.2), (1800.0, 101.0), (2100.0, 104.5), (2350.0, 106.0),
        (2750.0, 102.5), (3200.0, 105.3), (3900.0, 103.0), (4600.0, 101.0), (5000.0, 97.0),
        (5500.0, 87.0), (6200.0, 85.5), (7000.0, 80.5), (8500.0, 77.5), (9800.0, 81.0),
        (11_500.0, 73.0), (18_000.0, 76.0),
    ];
    /// The usual shape of a clean-sounding 12-inch speaker for transistor amps. No chart of
    /// the original was found.
    #[rustfmt::skip]
    pub const CLEAN_12: Chart = &[
        (40.0, 76.0), (60.0, 87.0), (80.0, 94.0), (100.0, 96.5), (200.0, 98.0), (400.0, 97.0),
        (700.0, 97.0), (1000.0, 98.0), (1500.0, 98.0), (2000.0, 100.0), (2600.0, 103.0),
        (3500.0, 104.0), (4300.0, 104.5), (5500.0, 102.0), (6500.0, 97.0), (8000.0, 89.0),
        (10_000.0, 82.0), (14_000.0, 72.0),
    ];
}

/// Microphones in the open field, relative to 1 kHz.
mod microphones {
    use super::Chart;

    /// Read from the chart in Shure's data sheet for the SM57.
    #[rustfmt::skip]
    pub const DYNAMIC: Chart = &[
        (40.0, -11.0), (50.0, -9.5), (100.0, -4.5), (150.0, -1.5), (200.0, -0.4), (300.0, -1.0),
        (400.0, -1.5), (600.0, -0.8), (1000.0, 0.0), (2000.0, 0.5), (3000.0, 2.2), (4000.0, 4.8),
        (5500.0, 6.3), (6500.0, 5.5), (7200.0, 2.5), (9000.0, 4.0), (10_000.0, 2.5),
        (12_000.0, 1.5), (15_000.0, -8.0),
    ];
    /// The gentle treble loss of the older ribbon types.
    #[rustfmt::skip]
    pub const RIBBON: Chart = &[
        (40.0, -1.0), (1000.0, 0.0), (3000.0, -0.5), (5000.0, -1.5), (8000.0, -3.0),
        (10_000.0, -5.0), (15_000.0, -12.0),
    ];
    /// The usual large-diaphragm cardioid: flat with a little air.
    #[rustfmt::skip]
    pub const CONDENSER: Chart = &[
        (40.0, -1.5), (100.0, 0.0), (2000.0, 0.0), (5000.0, 1.0), (8000.0, 2.5),
        (10_000.0, 3.0), (12_000.0, 2.5), (16_000.0, 0.0),
    ];
}

fn chart_db(chart: Chart, f: f64) -> f64 {
    let after = chart.partition_point(|p| p.0 < f);
    if after == 0 {
        return chart[0].1;
    }
    let Some(&(f1, b)) = chart.get(after) else {
        return chart[chart.len() - 1].1;
    };
    let (f0, a) = chart[after - 1];
    a + (b - a) * (f / f0).ln() / (f1 / f0).ln()
}

struct Cabinet {
    chart: Chart,
    /// Radius of the cone in metres.
    cone: f64,
    /// Places of the other speakers, seen from the one with the microphone.
    others: &'static [(f64, f64)],
    /// The back is open: its sound comes round the sides with the opposite sign.
    open: bool,
}

const TWELVE: f64 = 0.130;
const TEN: f64 = 0.105;

fn cabinet(model: CabModel) -> Option<Cabinet> {
    let (chart, cone, others, open): (_, _, &[_], _) = match model {
        CabModel::Us1x12 => (speakers::C12Q, TWELVE, &[], true),
        CabModel::Us2x12 => (speakers::C12N, TWELVE, &[(0.31, 0.0)], true),
        CabModel::Tweed4x10 => (
            speakers::P10R,
            TEN,
            &[(0.27, 0.0), (0.0, 0.27), (0.27, 0.27)],
            true,
        ),
        CabModel::Blue2x12 => (speakers::BLUE, TWELVE, &[(0.31, 0.0)], true),
        CabModel::Green4x12 => (
            speakers::G12M,
            TWELVE,
            &[(0.33, 0.0), (0.0, 0.33), (0.33, 0.33)],
            false,
        ),
        CabModel::V304x12 => (
            speakers::V30,
            TWELVE,
            &[(0.33, 0.0), (0.0, 0.33), (0.33, 0.33)],
            false,
        ),
        CabModel::Solid2x12 => (speakers::CLEAN_12, TWELVE, &[(0.31, 0.0)], true),
        CabModel::AcousticBody | CabModel::None => return None,
    };
    Some(Cabinet {
        chart,
        cone,
        others,
        open,
    })
}

/// Magnitude of an analog second-order high-pass.
fn highpass2(f: f64, corner: f64, q: f64) -> f64 {
    let x = f / corner;
    x * x / ((1.0 - x * x).powi(2) + (x / q).powi(2)).sqrt()
}

fn lowpass_n(f: f64, corner: f64, order: i32) -> f64 {
    1.0 / (1.0 + (f / corner).powi(2 * order)).sqrt()
}

fn bump(f: f64, centre: f64, gain_db: f64, q: f64) -> f64 {
    let a = 10f64.powf(gain_db / 40.0);
    let x = f / centre;
    let d = (1.0 - x * x).powi(2);
    ((d + (x * a / q).powi(2)) / (d + (x / (a * q)).powi(2))).sqrt()
}

fn shelf_high(f: f64, corner: f64, gain_db: f64) -> f64 {
    let g = db_to_gain(gain_db);
    let x2 = (f / corner).powi(2);
    ((1.0 + g * g * x2) / (1.0 + x2)).sqrt()
}

/// What a microphone close to the cones hears of a speaker whose response on the axis, far
/// away, is flat. Three things differ from there. On the axis and far away, the treble of the
/// whole cone arrives in step, which is why these speakers beam; close to the cone it does
/// not, and even less so off the centre. The other speakers of the cabinet are near enough to
/// add bass but not treble. And with an open back, the rear of the cone takes some of the
/// bass away again.
///
/// The cone is treated as a piston that begins to come apart at 2.5 kHz. That is an
/// assumption, not a published figure: it makes the beam 60 degrees wide at 2 kHz and 45
/// degrees at 4 kHz (between the -6 dB points).
fn near_field(c: &Cabinet, off_centre: f64, distance: f64, f: f64) -> f64 {
    const RINGS: usize = 5;
    const SPOKES: usize = 12;
    /// Voice coil and dust cap, which always move.
    const CORE: f64 = 0.025;
    const BREAKUP_HZ: f64 = 2500.0;
    /// Share of the sound that is out of step anyway, because no cone is a perfect piston.
    const LOOSE: f64 = 0.1;
    /// Depth of the cone, and of the cloth and board in front of it.
    const DEPTH: f64 = 0.055;
    const BOARD: f64 = 0.015;

    let k = 2.0 * PI * f / SPEED_OF_SOUND;
    let radius = CORE + (c.cone - CORE) * lowpass_n(f, BREAKUP_HZ, 1);
    let (mut near_re, mut near_im) = (0.0, 0.0);
    let (mut far_re, mut far_im) = (0.0, 0.0);
    let mut loose = 0.0;
    for ring in 0..RINGS {
        // Rings of equal area.
        let r = radius * ((ring as f64 + 0.5) / RINGS as f64).sqrt();
        let depth = DEPTH * (1.0 - r / c.cone);
        let (s, cos) = (k * depth).sin_cos();
        far_re += cos * SPOKES as f64;
        far_im -= s * SPOKES as f64;
        let z = distance + BOARD + depth;
        for spoke in 0..SPOKES {
            let (sin, cos) = (2.0 * PI * (spoke as f64 + 0.5) / SPOKES as f64).sin_cos();
            // The microphone stands off the centre on the side away from the other speakers.
            let (x, y) = (r * cos + off_centre, r * sin);
            for &(ox, oy) in std::iter::once(&(0.0, 0.0)).chain(c.others) {
                let d = ((x + ox).powi(2) + (y + oy).powi(2) + z * z).sqrt();
                let (s, c) = (k * d).sin_cos();
                near_re += c / d;
                near_im -= s / d;
                loose += 1.0 / (d * d);
            }
        }
    }
    let points = (RINGS * SPOKES) as f64;
    if c.open {
        // Round the side of a combo and through the box, which keeps the treble.
        let d = distance + 0.55;
        let speakers = 1.0 + c.others.len() as f64;
        let level = points * speakers * lowpass_n(f, 700.0, 1) / d;
        let (s, c) = (k * d).sin_cos();
        near_re -= level * c;
        near_im += level * s;
    }
    let near = (1.0 - LOOSE) * (near_re.powi(2) + near_im.powi(2)) + LOOSE * points * loose;
    let far = (1.0 - LOOSE) * (far_re.powi(2) + far_im.powi(2)) + LOOSE * points * points;
    (near / far).sqrt()
}

/// Bass that a directional microphone adds close to a source. `gradient` is its share of
/// pressure-gradient pickup: 1 for a figure of eight, 0.5 for a cardioid. In front of a piston
/// the pressure gradient behaves as if the source were as far away as the piston's edge.
fn proximity(f: f64, gradient: f64, distance: f64, cone: f64) -> f64 {
    let edge = (distance + 0.04).hypot(cone);
    let corner = SPEED_OF_SOUND / (2.0 * PI * edge);
    (1.0 + (gradient * corner / f).powi(2)).sqrt()
}

/// Chart, gradient share and distance from the centre of the cone.
fn microphone(mic: MicModel) -> (Chart, f64, f64) {
    match mic {
        // A dynamic microphone of this kind is less directional in the bass than on paper;
        // Shure gives 6 to 10 dB at 100 Hz for a source that almost touches it.
        // "Centre" is in front of the dust cap. Nobody hits the very middle through a cloth.
        MicModel::DynamicCenter => (microphones::DYNAMIC, 0.3, 0.015),
        MicModel::DynamicEdge => (microphones::DYNAMIC, 0.3, 0.05),
        MicModel::Ribbon => (microphones::RIBBON, 1.0, 0.05),
        MicModel::Condenser => (microphones::CONDENSER, 0.5, 0.05),
    }
}

/// Not a speaker: the top, the air resonance and the bright strings of a flat-top.
fn acoustic_body(f: f64) -> f64 {
    const BUMPS: [(f64, f64, f64); 8] = [
        (104.0, 6.0, 4.0),
        (198.0, 5.0, 4.5),
        (290.0, 2.5, 5.0),
        (430.0, -3.0, 2.0),
        (900.0, -4.0, 1.0),
        (2400.0, -2.0, 1.2),
        (5200.0, 3.0, 0.9),
        (9000.0, 5.0, 0.8),
    ];
    let bumps: f64 = BUMPS
        .iter()
        .map(|&(hz, db, q)| bump(f, hz, db, q))
        .product();
    highpass2(f, 78.0, 0.8) * lowpass_n(f, 13_000.0, 2) * bumps
}

/// Magnitude of a cabinet and microphone, worked out at some frequencies and interpolated.
pub struct Response {
    points: Vec<f64>,
}

impl Response {
    const LOWEST: f64 = 20.0;
    const PER_OCTAVE: f64 = 16.0;
    const POINTS: usize = 161;

    /// `None` for "no cabinet".
    pub fn new(model: CabModel, mic: MicModel, distance_cm: f64) -> Option<Self> {
        let distance = distance_cm.max(0.0) / 100.0;
        let (chart, gradient, off_centre) = microphone(mic);
        let source: Box<dyn Fn(f64) -> f64> = if model == CabModel::AcousticBody {
            Box::new(move |f| acoustic_body(f) * proximity(f, gradient, distance + 0.15, 0.2))
        } else {
            let c = cabinet(model)?;
            Box::new(move |f| {
                // A closed box stiffens the suspension: its resonance moves up.
                let boxed = if c.open {
                    1.0
                } else {
                    highpass2(f, 105.0, 0.95) / highpass2(f, 75.0, 0.6)
                };
                // The data sheets measure without the cloth, which costs a little treble.
                let cloth = shelf_high(f, 3000.0, -2.0);
                db_to_gain(chart_db(c.chart, f) - 97.0)
                    * boxed
                    * cloth
                    * near_field(&c, off_centre, distance, f)
                    * proximity(f, gradient, distance, c.cone)
            })
        };
        let points = (0..Self::POINTS)
            .map(|i| Self::LOWEST * (i as f64 / Self::PER_OCTAVE).exp2())
            .map(|f| (source(f) * db_to_gain(chart_db(chart, f))).ln())
            .collect();
        Some(Self { points })
    }

    pub fn magnitude(&self, f: f64) -> f64 {
        let x = (f.max(Self::LOWEST) / Self::LOWEST).log2() * Self::PER_OCTAVE;
        let i = (x as usize).min(Self::POINTS - 2);
        let t = (x - i as f64).min(1.0);
        let level = (self.points[i] * (1.0 - t) + self.points[i + 1] * t).exp();
        // Nothing moves at zero hertz.
        level * (f / Self::LOWEST).clamp(0.05, 1.0).powi(2)
    }
}

/// Builds the response of a cabinet, or `None` when the cabinet is off.
pub fn generate(model: CabModel, mic: MicModel, distance_cm: f64, rate: f64) -> Option<Vec<f32>> {
    let response = Response::new(model, mic, distance_cm)?;
    let len = (LENGTH_SECONDS * rate) as usize;
    let mut ir = minimum_phase_ir(rate, len, |f| response.magnitude(f));
    normalize(&mut ir, rate);
    Some(ir)
}

/// Prepares a response loaded by the user: trims leading silence, limits the length and
/// brings it to the same loudness as the generated ones.
pub fn prepare_user_ir(ir: &[f32], from_rate: f64, rate: f64) -> Vec<f32> {
    let clean: Vec<f32> = ir
        .iter()
        .map(|x| if x.is_finite() { *x } else { 0.0 })
        .collect();
    let peak = clean.iter().fold(0f32, |p, x| p.max(x.abs()));
    if peak == 0.0 || from_rate < 1000.0 {
        return vec![1.0];
    }
    let start = clean
        .iter()
        .position(|x| x.abs() > 0.001 * peak)
        .unwrap_or(0);
    let max_len = ((MAX_USER_IR_SECONDS * from_rate) as usize).max(1);
    let mut cut: Vec<f32> = clean[start..].iter().take(max_len).copied().collect();
    if clean.len() - start > max_len {
        crate::dsp::spectrum::fade_tail(&mut cut, max_len / 8);
    }
    let mut out = crate::dsp::resample::resample(&cut, from_rate, rate);
    normalize(&mut out, rate);
    out
}

/// Scales a response so that its average level between 150 Hz and 4 kHz is 0 dB.
fn normalize(ir: &mut [f32], rate: f64) {
    const POINTS: usize = 40;
    let power: f64 = (0..POINTS)
        .map(|i| 150.0 * (4000f64 / 150.0).powf(i as f64 / (POINTS - 1) as f64))
        .map(|f| response_at(ir, f, rate).powi(2))
        .sum::<f64>()
        / POINTS as f64;
    if power > 1e-20 {
        let gain = (1.0 / power.sqrt()) as f32;
        ir.iter_mut().for_each(|x| *x *= gain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::gain_to_db;

    fn db(ir: &[f32], f: f64, rate: f64) -> f64 {
        gain_to_db(response_at(ir, f, rate))
    }

    #[test]
    fn responses_follow_the_model_and_agree_between_sample_rates() {
        for &model in CabModel::ALL {
            for &mic in MicModel::ALL {
                let Some(a) = generate(model, mic, 5.0, 48_000.0) else {
                    continue;
                };
                let b = generate(model, mic, 5.0, 96_000.0).unwrap();
                let response = Response::new(model, mic, 5.0).unwrap();
                let target = |f: f64| gain_to_db(response.magnitude(f));
                let offset = db(&a, 1000.0, 48_000.0) - target(1000.0);
                for f in [90.0, 150.0, 300.0, 700.0, 1500.0, 2500.0, 4000.0, 5500.0] {
                    let x = db(&a, f, 48_000.0);
                    let model_error = x - target(f) - offset;
                    let rate_error = x - db(&b, f, 96_000.0);
                    assert!(
                        model_error.abs() < 1.2,
                        "{model:?} {mic:?} {f} Hz: {model_error:.2} dB"
                    );
                    assert!(
                        rate_error.abs() < 0.8,
                        "{model:?} {mic:?} {f} Hz: {rate_error:.2} dB"
                    );
                }
            }
        }
    }

    #[test]
    fn speakers_have_no_fizz_and_no_rumble() {
        for &model in CabModel::ALL {
            if matches!(model, CabModel::None | CabModel::AcousticBody) {
                continue;
            }
            let ir = generate(model, MicModel::DynamicEdge, 5.0, 48_000.0).unwrap();
            assert!(db(&ir, 10_000.0, 48_000.0) < -18.0, "{model:?}");
            assert!(db(&ir, 30.0, 48_000.0) < -8.0, "{model:?}");
        }
    }

    #[test]
    fn moving_the_microphone_back_takes_away_bass() {
        // One speaker. In a large cabinet the neighbours come in as the microphone goes back,
        // and make up for it.
        for mic in [MicModel::DynamicEdge, MicModel::Condenser, MicModel::Ribbon] {
            let level = |cm| {
                let ir = generate(CabModel::Us1x12, mic, cm, 48_000.0).unwrap();
                db(&ir, 110.0, 48_000.0) - db(&ir, 400.0, 48_000.0)
            };
            let (close, far) = (level(2.0), level(30.0));
            assert!(close > far + 3.0, "{mic:?}: {close:.1} {far:.1}");
        }
    }

    #[test]
    fn user_responses_are_trimmed_capped_and_survive_garbage() {
        let mut ir = vec![0.0f32; 1000];
        ir.push(0.5);
        ir.extend(std::iter::repeat_n(0.001, 100_000));
        let out = prepare_user_ir(&ir, 44_100.0, 48_000.0);
        assert!(out.len() as f64 <= MAX_USER_IR_SECONDS * 48_000.0 + 2.0);
        assert!(out[0].abs() > 0.1, "leading silence must be gone");
        assert_eq!(prepare_user_ir(&[], 44_100.0, 48_000.0), [1.0]);
        assert_eq!(prepare_user_ir(&[0.0; 64], 44_100.0, 48_000.0), [1.0]);
        let broken = prepare_user_ir(&[f32::NAN, 1.0, f32::INFINITY, 0.2], 48_000.0, 48_000.0);
        assert!(broken.iter().all(|x| x.is_finite()));
    }
}
