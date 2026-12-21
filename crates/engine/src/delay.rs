//! Tape, analog and digital delay.

use crate::dsp::clip::SoftClip;
use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::flush;
use crate::dsp::smooth::Ramp;
use crate::model::{DelayKind, MAX_DELAY_MS};
use std::f64::consts::TAU;

/// Seconds for the crossfade when the delay time changes on a digital or analog delay.
const TIME_FADE: f64 = 0.060;

pub struct DelayLine {
    kind: DelayKind,
    rate: f64,
    buf: Vec<f32>,
    pos: usize,
    /// Delay in samples that is being played, and the one being faded in.
    now: f64,
    next: f64,
    fade: f64,
    requested: f64,
    feedback: Ramp,
    mix: Ramp,
    low: Biquad,
    high: Biquad,
    clip: SoftClip,
    wow: f64,
    flutter: f64,
}

impl DelayLine {
    pub fn new(kind: DelayKind, time_ms: f64, feedback: f64, mix: f64, rate: f64) -> Self {
        let len = ((MAX_DELAY_MS as f64 + 20.0) / 1000.0 * rate) as usize;
        let (low, high) = match kind {
            DelayKind::Tape => (90.0, 5200.0),
            DelayKind::Analog => (60.0, 2600.0),
            DelayKind::Digital => (15.0, 16_000.0),
        };
        let samples = time_ms / 1000.0 * rate;
        Self {
            kind,
            rate,
            buf: vec![0.0; len.next_power_of_two()],
            pos: 0,
            now: samples,
            next: samples,
            fade: 1.0,
            requested: samples,
            feedback: Ramp::new(feedback, 0.02, rate, 1),
            mix: Ramp::new(mix, 0.02, rate, 1),
            low: Biquad::new(Coeffs::highpass1(low, rate)),
            high: Biquad::new(Coeffs::lowpass(high, 0.65, rate)),
            clip: SoftClip::default(),
            wow: 0.0,
            flutter: 0.0,
        }
    }

    pub fn set(&mut self, time_ms: f64, feedback: f64, mix: f64) {
        self.requested = time_ms / 1000.0 * self.rate;
        self.feedback.set(feedback);
        self.mix.set(mix);
    }

    #[inline]
    fn read(&self, delay: f64) -> f64 {
        let mask = self.buf.len() - 1;
        let whole = delay as usize;
        let t = delay - whole as f64;
        let at = |d: usize| self.buf[self.pos.wrapping_sub(d) & mask] as f64;
        at(whole) * (1.0 - t) + at(whole + 1) * t
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        self.feedback.control();
        self.mix.control();
        self.low.settle();
        self.high.settle();
    }

    /// Adds the echoes to both channels. The line itself is mono, like the originals.
    pub fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        let fade_step = 1.0 / (TIME_FADE * self.rate);

        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (fb, mix) = (self.feedback.advance(), self.mix.advance());
            if self.fade >= 1.0 && self.requested != self.next {
                self.now = self.next;
                self.next = self.requested;
                self.fade = 0.0;
            }
            let wobble = if self.kind == DelayKind::Tape {
                self.wow = (self.wow + 0.7 / self.rate).fract();
                self.flutter = (self.flutter + 6.3 / self.rate).fract();
                let ms = 0.35 * (self.wow * TAU).sin() + 0.05 * (self.flutter * TAU).sin();
                (ms + 0.4) / 1000.0 * self.rate
            } else {
                0.0
            };
            let mut echo = self.read(self.next + wobble);
            if self.fade < 1.0 {
                echo = echo * self.fade + self.read(self.now + wobble) * (1.0 - self.fade);
                self.fade = (self.fade + fade_step).min(1.0);
            }

            let mut back = self.high.tick(self.low.tick(echo));
            if self.kind != DelayKind::Digital {
                // Saturation keeps long feedback from running away, as tape does.
                back = self.clip.tick(back, 1.2, 1.2);
            }
            let input = 0.5 * (*l + *r);
            self.pos = (self.pos + 1) & (self.buf.len() - 1);
            self.buf[self.pos] = flush(input + fb * back) as f32;

            *l += mix * back;
            *r += mix * back;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn echoes(kind: DelayKind, time_ms: f64, feedback: f64, seconds: f64) -> Vec<f64> {
        let mut d = DelayLine::new(kind, time_ms, feedback, 1.0, RATE);
        let mut l = vec![0.0; (seconds * RATE) as usize];
        l[..48].fill(0.5);
        let mut r = l.clone();
        for (a, b) in l.chunks_mut(32).zip(r.chunks_mut(32)) {
            d.control();
            d.process(a, b);
        }
        l
    }

    fn energy(x: &[f64]) -> f64 {
        x.iter().map(|v| v * v).sum()
    }

    #[test]
    fn echoes_arrive_on_time_and_get_quieter() {
        for &kind in DelayKind::ALL {
            let y = echoes(kind, 250.0, 0.5, 1.2);
            let window = |ms: f64| {
                let at = (ms / 1000.0 * RATE) as usize;
                energy(&y[at - 200..at + 700])
            };
            assert!(window(125.0) < 1e-6 * window(250.0), "{kind:?} is early");
            assert!(
                window(250.0) > window(500.0) && window(500.0) > window(750.0),
                "{kind:?}"
            );
            assert!(
                window(500.0) > 0.02 * window(250.0),
                "{kind:?} lost its repeats"
            );
        }
    }

    #[test]
    fn maximum_feedback_does_not_run_away() {
        for &kind in DelayKind::ALL {
            let mut d = DelayLine::new(kind, 30.0, 0.95, 1.0, RATE);
            let mut peak = 0f64;
            for block in 0..6000 {
                let mut l = [0.0; 32];
                for (i, x) in l.iter_mut().enumerate() {
                    *x = 0.5 * ((block * 32 + i) as f64 * 0.05).sin();
                }
                let mut r = l;
                d.control();
                d.process(&mut l, &mut r);
                peak = l.iter().fold(peak, |p, x| p.max(x.abs()));
            }
            assert!(peak < 12.0, "{kind:?} reached {peak}");
        }
    }

    #[test]
    fn changing_the_time_does_not_click() {
        let mut d = DelayLine::new(DelayKind::Digital, 200.0, 0.3, 1.0, RATE);
        let mut last = 0.0;
        let mut worst = 0f64;
        for block in 0..3000 {
            let mut l = [0.0; 32];
            for (i, x) in l.iter_mut().enumerate() {
                *x = 0.3 * ((block * 32 + i) as f64 * TAU * 200.0 / RATE).sin();
            }
            let mut r = l;
            d.set(if block % 400 < 200 { 200.0 } else { 317.3 }, 0.3, 1.0);
            d.control();
            d.process(&mut l, &mut r);
            for x in l {
                worst = worst.max((x - last).abs());
                last = x;
            }
        }
        // A 200 Hz sine of this size moves by at most about 0.02 per sample.
        assert!(worst < 0.03, "step of {worst}");
    }
}
