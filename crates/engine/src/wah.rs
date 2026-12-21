//! Wah: a resonant band-pass, parked at one spot or moved by the picking strength.

use crate::dsp::filters::Svf;
use crate::dsp::smooth::Smoothed;
use crate::dsp::{TINY, gain_to_db, one_pole_coeff};
use crate::model::WahMode;
use std::f64::consts::PI;

const Q: f64 = 5.0;
/// How far the automatic mode opens above its resting frequency.
const SWEEP_OCTAVES: f64 = 2.4;

pub struct WahFilter {
    mode: WahMode,
    svf: Svf,
    freq: Smoothed,
    envelope: f64,
    attack: f64,
    release: f64,
    sweep: f64,
    sweep_coeff: f64,
    /// Filter coefficient in use, refreshed once per control block.
    g: f64,
    rate: f64,
}

impl WahFilter {
    pub fn new(mode: WahMode, freq_hz: f64, rate: f64) -> Self {
        Self {
            mode,
            svf: Svf::default(),
            freq: Smoothed::new(freq_hz, 0.02, rate),
            envelope: 0.0,
            attack: one_pole_coeff(0.004, rate),
            release: one_pole_coeff(0.130, rate),
            sweep: 0.0,
            sweep_coeff: one_pole_coeff(0.010, rate),
            g: 0.1,
            rate,
        }
    }

    pub fn set(&mut self, freq_hz: f64) {
        self.freq.set(freq_hz);
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        self.freq.step();
        if self.mode == WahMode::Cocked {
            self.g = self.coefficient();
        }
        self.svf.settle();
        if self.envelope < TINY {
            self.envelope = 0.0;
        }
    }

    fn coefficient(&self) -> f64 {
        let freq = self.freq.get() * 2f64.powf(SWEEP_OCTAVES * self.sweep);
        (PI * (freq / self.rate).min(0.45)).tan()
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        for x in buf {
            if self.mode == WahMode::Auto {
                let level = x.abs();
                let coeff = if level > self.envelope {
                    self.attack
                } else {
                    self.release
                };
                self.envelope += (level - self.envelope) * coeff;
                // From soft (-36 dB) to hard (-6 dB) picking the filter opens all the way.
                let open = ((gain_to_db(self.envelope) + 36.0) / 30.0).clamp(0.0, 1.0);
                self.sweep += (open - self.sweep) * self.sweep_coeff;
                self.g = self.coefficient();
            }
            let band = self.svf.tick(*x, self.g, 1.0 / Q).band / Q;
            *x = 2.6 * band + 0.10 * *x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::spectrum::tone_level;

    fn response(mode: WahMode, freq: f64, amp: f64, probe: f64) -> f64 {
        let mut wah = WahFilter::new(mode, freq, 48_000.0);
        let mut x: Vec<f64> = (0..48_000)
            .map(|n| amp * (2.0 * PI * probe * n as f64 / 48_000.0).sin())
            .collect();
        x.chunks_mut(32).for_each(|b| {
            wah.control();
            wah.process(b);
        });
        tone_level(&x[24_000..], probe, 48_000.0) - gain_to_db(amp)
    }

    #[test]
    fn a_cocked_wah_peaks_where_it_is_told() {
        let at = |f| response(WahMode::Cocked, 900.0, 0.1, f);
        assert!(at(900.0) > at(300.0) + 12.0);
        assert!(at(900.0) > at(3000.0) + 12.0);
    }

    #[test]
    fn harder_picking_opens_the_automatic_wah() {
        let bright = |amp| {
            response(WahMode::Auto, 500.0, amp, 2200.0) - response(WahMode::Auto, 500.0, amp, 500.0)
        };
        assert!(bright(0.6) > bright(0.01) + 10.0);
    }
}
