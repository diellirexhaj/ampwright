//! Five peaking bands behind the cabinet.

use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::smooth::Smoothed;
use crate::model::{EQ_BANDS, EqBand};

struct Band {
    filter: Biquad,
    log_freq: Smoothed,
    gain_db: Smoothed,
    q: Smoothed,
}

pub struct Equalizer {
    bands: [Band; EQ_BANDS],
    rate: f64,
}

impl Equalizer {
    pub fn new(bands: [EqBand; EQ_BANDS], rate: f64) -> Self {
        let smooth = |v| Smoothed::new(v, 0.02, rate);
        let mut eq = Self {
            bands: bands.map(|b| Band {
                filter: Biquad::new(Coeffs::UNITY),
                log_freq: smooth((b.freq_hz as f64).ln()),
                gain_db: smooth(b.gain_db as f64),
                q: smooth(b.q as f64),
            }),
            rate,
        };
        eq.bands.iter_mut().for_each(|b| b.update(rate));
        eq
    }

    pub fn set(&mut self, bands: [EqBand; EQ_BANDS]) {
        for (band, new) in self.bands.iter_mut().zip(bands) {
            band.log_freq.set((new.freq_hz as f64).ln());
            band.gain_db.set(new.gain_db as f64);
            band.q.set(new.q as f64);
        }
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        for band in &mut self.bands {
            if band.log_freq.step() | band.gain_db.step() | band.q.step() {
                band.update(self.rate);
            }
            band.filter.settle();
        }
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        for band in &mut self.bands {
            if band.filter.c != Coeffs::UNITY {
                band.filter.process(buf);
            }
        }
    }
}

impl Band {
    fn update(&mut self, rate: f64) {
        self.filter.c = if self.gain_db.get() == 0.0 {
            // An exact bypass costs nothing and has no rounding of its own.
            self.filter.reset();
            Coeffs::UNITY
        } else {
            Coeffs::peak(
                self.log_freq.get().exp(),
                self.gain_db.get(),
                self.q.get(),
                rate,
            )
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::spectrum::tone_level;

    #[test]
    fn a_band_boosts_its_own_frequency() {
        let mut bands = [EqBand::FLAT; EQ_BANDS];
        bands[1] = EqBand {
            freq_hz: 3200.0,
            gain_db: 6.0,
            q: 1.0,
        };
        let mut eq = Equalizer::new(bands, 48_000.0);
        let level = |eq: &mut Equalizer, f: f64| {
            let mut x: Vec<f64> = (0..24_000)
                .map(|n| 0.1 * (std::f64::consts::TAU * f * n as f64 / 48_000.0).sin())
                .collect();
            eq.process(&mut x);
            tone_level(&x[4800..], f, 48_000.0) + 20.0
        };
        assert!((level(&mut eq, 3200.0) - 6.0).abs() < 0.1);
        assert!(level(&mut eq, 100.0).abs() < 0.1);
    }
}
