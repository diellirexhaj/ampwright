//! Loudspeaker cabinets and microphones as magnitude curves, turned into minimum-phase
//! impulse responses.
//!
//! No measured response is used. Each cabinet is described by its low resonance, the peaks
//! and dips of cone breakup, the steep roll-off of a guitar speaker, and the interference of
//! neighbouring speakers and the back panel. The microphone adds proximity bass, its own
//! presence region and the difference between the centre and the edge of the cone.

use crate::dsp::filters::BUTTERWORTH_Q;
use crate::dsp::spectrum::{minimum_phase_ir, response_at};
use crate::model::{CabModel, MicModel};
use std::f64::consts::PI;

const SPEED_OF_SOUND: f64 = 343.0;
/// Length of a generated response.
const LENGTH_SECONDS: f64 = 0.045;
/// Longest user response that is kept.
pub const MAX_USER_IR_SECONDS: f64 = 0.170;

struct Speaker {
    /// Second-order high-pass at the cabinet resonance.
    low_hz: f64,
    low_q: f64,
    /// Steep low-pass where the cone gives up: corner and order (per 6 dB/octave).
    high_hz: f64,
    order: i32,
    /// Peaks and dips: frequency, dB, Q.
    bumps: &'static [(f64, f64, f64)],
    /// Extra sound paths: delay in milliseconds and level.
    echoes: &'static [(f64, f64)],
}

fn speaker(model: CabModel) -> Option<Speaker> {
    let s = match model {
        CabModel::Us1x12 => Speaker {
            low_hz: 95.0,
            low_q: 0.95,
            high_hz: 5000.0,
            order: 6,
            bumps: &[
                (190.0, 2.0, 1.2),
                (480.0, -3.0, 0.9),
                (1300.0, 1.0, 1.4),
                (2300.0, 3.5, 1.8),
                (3500.0, 5.0, 2.4),
                (4400.0, 2.0, 3.5),
                (6800.0, -5.0, 3.0),
            ],
            // Open back: the rear wave comes round the cabinet with the opposite sign.
            echoes: &[(1.55, -0.16), (0.48, 0.05)],
        },
        CabModel::Us2x12 => Speaker {
            low_hz: 82.0,
            low_q: 0.9,
            high_hz: 5800.0,
            order: 6,
            bumps: &[
                (150.0, 1.5, 1.2),
                (420.0, -2.5, 0.8),
                (1700.0, 1.5, 1.5),
                (2700.0, 4.0, 1.8),
                (4100.0, 5.0, 2.6),
                (5300.0, 1.5, 4.0),
                (7900.0, -4.0, 3.0),
            ],
            echoes: &[(1.75, -0.14), (0.62, 0.11)],
        },
        CabModel::Tweed4x10 => Speaker {
            low_hz: 92.0,
            low_q: 1.0,
            high_hz: 5500.0,
            order: 6,
            bumps: &[
                (170.0, 2.0, 1.0),
                (600.0, -1.5, 0.9),
                (1500.0, 2.5, 1.3),
                (2900.0, 4.0, 2.0),
                (3900.0, 3.0, 3.0),
                (5000.0, -2.0, 4.0),
            ],
            echoes: &[(1.50, -0.15), (0.52, 0.12), (0.74, 0.07)],
        },
        CabModel::Blue2x12 => Speaker {
            low_hz: 80.0,
            low_q: 0.95,
            high_hz: 6200.0,
            order: 6,
            bumps: &[
                (130.0, 1.5, 1.2),
                (380.0, -3.0, 0.8),
                (1100.0, 1.0, 1.2),
                (2300.0, 5.0, 1.8),
                (3100.0, -2.0, 4.0),
                (4000.0, 6.0, 2.4),
                (5600.0, 2.0, 3.5),
            ],
            echoes: &[(1.70, -0.15), (0.60, 0.11)],
        },
        CabModel::Green4x12 => Speaker {
            low_hz: 88.0,
            low_q: 1.25,
            high_hz: 4700.0,
            order: 7,
            bumps: &[
                (125.0, 3.0, 1.4),
                (400.0, -4.0, 0.8),
                (750.0, 1.0, 1.5),
                (1450.0, 2.5, 1.6),
                (2500.0, 5.5, 1.8),
                (3600.0, 3.0, 3.0),
                (4600.0, 1.0, 4.0),
                (6200.0, -5.0, 3.0),
            ],
            echoes: &[(0.58, 0.13), (0.82, 0.08), (2.10, 0.06)],
        },
        CabModel::V304x12 => Speaker {
            low_hz: 80.0,
            low_q: 1.2,
            high_hz: 5100.0,
            order: 7,
            bumps: &[
                (115.0, 3.0, 1.4),
                (420.0, -4.5, 0.8),
                (1250.0, 1.0, 1.6),
                (2200.0, 6.5, 2.0),
                (3000.0, 2.0, 4.0),
                (3900.0, 5.0, 3.0),
                (5000.0, 1.5, 4.0),
                (6900.0, -5.0, 3.0),
            ],
            echoes: &[(0.60, 0.12), (0.85, 0.08), (2.20, 0.06)],
        },
        CabModel::Solid2x12 => Speaker {
            low_hz: 75.0,
            low_q: 0.8,
            high_hz: 6600.0,
            order: 5,
            bumps: &[
                (300.0, -1.5, 0.8),
                (1000.0, -1.0, 1.0),
                (2600.0, 3.0, 1.6),
                (4300.0, 4.0, 2.2),
                (5900.0, 2.0, 3.0),
            ],
            echoes: &[(1.60, -0.12), (0.62, 0.10)],
        },
        // Not a speaker: the top, the air resonance and the bright strings of a flat-top.
        CabModel::AcousticBody => Speaker {
            low_hz: 78.0,
            low_q: 0.8,
            high_hz: 13_000.0,
            order: 2,
            bumps: &[
                (104.0, 6.0, 4.0),
                (198.0, 5.0, 4.5),
                (290.0, 2.5, 5.0),
                (430.0, -3.0, 2.0),
                (900.0, -4.0, 1.0),
                (2400.0, -2.0, 1.2),
                (5200.0, 3.0, 0.9),
                (9000.0, 5.0, 0.8),
            ],
            echoes: &[(0.9, 0.10), (2.6, 0.07), (4.1, 0.05)],
        },
        CabModel::None => return None,
    };
    Some(s)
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
    let g = 10f64.powf(gain_db / 20.0);
    let x2 = (f / corner).powi(2);
    ((1.0 + g * g * x2) / (1.0 + x2)).sqrt()
}

/// Sum of the direct sound and its delayed copies. The copies lose treble on the way.
fn interference(f: f64, echoes: &[(f64, f64)]) -> f64 {
    let (mut re, mut im) = (1.0, 0.0);
    for &(ms, level) in echoes {
        let level = level * lowpass_n(f, 3500.0, 1);
        let (s, c) = (2.0 * PI * f * ms * 1e-3).sin_cos();
        re += level * c;
        im -= level * s;
    }
    re.hypot(im)
}

fn microphone(f: f64, mic: MicModel, distance_cm: f64) -> f64 {
    // Close to the cone a directional microphone lifts everything below this corner. The
    // cone is not a point, so the distance never counts as less than a few centimetres.
    let metres = (distance_cm + 4.0) / 100.0;
    let proximity_hz = SPEED_OF_SOUND / (2.0 * PI * metres);
    let gradient = (1.0 + (proximity_hz / f.max(1.0)).powi(2)).sqrt();
    let proximity = |share: f64| (1.0 - share) + share * gradient.min(8.0);
    // Off the axis and further back the beam of treble gets weaker.
    let air = shelf_high(f, 4000.0, -0.05 * distance_cm);
    let mic = match mic {
        MicModel::DynamicCenter => {
            proximity(0.16)
                * highpass2(f, 85.0, 0.6)
                * bump(f, 5200.0, 4.5, 1.0)
                * shelf_high(f, 2500.0, 2.5)
                * lowpass_n(f, 14_000.0, 2)
        }
        MicModel::DynamicEdge => {
            proximity(0.18)
                * highpass2(f, 85.0, 0.6)
                * bump(f, 5200.0, 3.5, 1.0)
                * shelf_high(f, 2200.0, -3.5)
                * lowpass_n(f, 14_000.0, 2)
        }
        MicModel::Ribbon => {
            proximity(0.30)
                * highpass2(f, 40.0, BUTTERWORTH_Q)
                * shelf_high(f, 3200.0, -5.0)
                * lowpass_n(f, 11_000.0, 2)
        }
        MicModel::Condenser => {
            proximity(0.10)
                * highpass2(f, 30.0, BUTTERWORTH_Q)
                * bump(f, 9000.0, 3.0, 0.8)
                * shelf_high(f, 3000.0, 1.0)
        }
    };
    mic * air
}

/// Target magnitude of a cabinet and microphone, or `None` for "no cabinet".
pub fn magnitude(f: f64, model: CabModel, mic: MicModel, distance_cm: f64) -> Option<f64> {
    let s = speaker(model)?;
    let f = f.max(5.0);
    let bumps: f64 = s
        .bumps
        .iter()
        .map(|&(centre, db, q)| bump(f, centre, db, q))
        .product();
    Some(
        highpass2(f, s.low_hz, s.low_q)
            * lowpass_n(f, s.high_hz, s.order).max(2e-3 * lowpass_n(f, 12_000.0, 2))
            * bumps
            * interference(f, s.echoes)
            * microphone(f, mic, distance_cm),
    )
}

/// Builds the response of a cabinet, or `None` when the cabinet is off.
pub fn generate(model: CabModel, mic: MicModel, distance_cm: f64, rate: f64) -> Option<Vec<f32>> {
    speaker(model)?;
    let len = (LENGTH_SECONDS * rate) as usize;
    let mut ir = minimum_phase_ir(rate, len, |f| {
        magnitude(f, model, mic, distance_cm).unwrap_or(1.0)
    });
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
                let target = |f: f64| gain_to_db(magnitude(f, model, mic, 5.0).unwrap());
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
        let level = |cm| {
            let ir = generate(CabModel::V304x12, MicModel::Ribbon, cm, 48_000.0).unwrap();
            db(&ir, 110.0, 48_000.0) - db(&ir, 1000.0, 48_000.0)
        };
        assert!(level(2.0) > level(30.0) + 3.0);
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
