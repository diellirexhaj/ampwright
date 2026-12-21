//! Building blocks. Each one is a small state machine that is fed sample by sample or in
//! short slices and gives the same result however the audio is cut into blocks.

pub mod clip;
pub mod convolver;
pub mod filters;
pub mod oversample;
pub mod resample;
pub mod smooth;
pub mod spectrum;

/// Below this magnitude a filter state is set to zero. It is far under anything audible and
/// far above the range where the processor falls back to slow denormal arithmetic.
pub const TINY: f64 = 1e-25;

#[inline]
pub fn flush(x: f64) -> f64 {
    if x.abs() < TINY { 0.0 } else { x }
}

#[inline]
pub fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

#[inline]
pub fn gain_to_db(gain: f64) -> f64 {
    20.0 * gain.max(1e-15).log10()
}

/// Coefficient of a one-pole smoother that covers 63 % of a step in `seconds`.
#[inline]
pub fn one_pole_coeff(seconds: f64, rate: f64) -> f64 {
    if seconds <= 0.0 {
        1.0
    } else {
        1.0 - (-1.0 / (seconds * rate)).exp()
    }
}

/// Audio-taper potentiometer: 0 at 0, about 0.1 at half travel, 1 at full travel.
#[inline]
pub fn audio_taper(x: f64) -> f64 {
    (81f64.powf(x.clamp(0.0, 1.0)) - 1.0) / 80.0
}
