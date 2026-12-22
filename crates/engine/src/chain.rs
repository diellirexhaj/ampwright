//! One complete tone: every block in signal order.

use crate::amp::{self, AmpStage};
use crate::cab;
use crate::delay::DelayLine;
use crate::drive::{self, DrivePedal};
use crate::dsp::convolver::Convolver;
use crate::dsp::db_to_gain;
use crate::dsp::oversample::Oversampler;
use crate::dsp::smooth::{CONTROL_BLOCK, Ramp, Smoothed};
use crate::dynamics::{Compressor, NoiseGate};
use crate::eq::Equalizer;
use crate::model::{ChainSettings, Structure};
use crate::modulation::Modulator;
use crate::pickup::PickupMatcher;
use crate::pitch::PitchShifter;
use crate::reverb::ReverbTank;
use crate::sustainer::Sustainer;
use crate::volume::GuitarVolume;
use crate::wah::WahFilter;

/// Building a chain allocates and takes a few milliseconds; do it off the audio thread.
/// Running it does neither.
pub struct Chain {
    settings: ChainSettings,
    /// Position inside the current control block.
    phase: usize,
    matcher: PickupMatcher,
    sustain: Option<Sustainer>,
    retune: Option<PitchShifter>,
    gate: Option<NoiseGate>,
    gate_threshold: Smoothed,
    pitch: Option<PitchShifter>,
    volume: GuitarVolume,
    comp: Option<Compressor>,
    comp_sustain: Smoothed,
    comp_level: Smoothed,
    wah: Option<WahFilter>,
    drive: Option<DrivePedal>,
    amp: Option<AmpStage>,
    oversampler: Oversampler,
    cab: Option<Convolver>,
    eq: Option<Equalizer>,
    modulation: Option<Modulator>,
    delay: Option<DelayLine>,
    reverb: Option<ReverbTank>,
    level: Ramp,
    send: Fade,
    /// Running unheard before the fade-in.
    warming: bool,
    /// Decaying peak of the output, to notice when the echoes have died away.
    tail_peak: f32,
    tail_decay: f32,
}

/// Gain between the amp and the echoes. New tones fade in and old ones fade out here, so that
/// the delay and reverb of the old tone can ring on by themselves.
#[derive(Clone, Copy, Debug)]
struct Fade {
    from: f64,
    to: f64,
    position: usize,
    length: usize,
}

impl Fade {
    const OPEN: Self = Self {
        from: 1.0,
        to: 1.0,
        position: 0,
        length: 0,
    };
    const CLOSED: Self = Self {
        from: 0.0,
        to: 0.0,
        position: 0,
        length: 0,
    };

    #[inline]
    fn get(&self) -> f64 {
        if self.position >= self.length {
            return self.to;
        }
        let t = self.position as f64 / self.length as f64;
        self.from + (self.to - self.from) * t * t * (3.0 - 2.0 * t)
    }

    fn start(&mut self, to: f64, length: usize) {
        *self = Self {
            from: self.get(),
            to,
            position: 0,
            length,
        };
    }

    fn is_closed(&self) -> bool {
        self.to == 0.0 && self.position >= self.length
    }
}

fn drive_knobs(s: &ChainSettings) -> drive::Knobs {
    drive::Knobs {
        drive: s.drive.drive as f64,
        tone: s.drive.tone as f64,
        level: s.drive.level as f64,
    }
}

fn amp_knobs(s: &ChainSettings) -> amp::Knobs {
    amp::Knobs {
        gain: s.amp.gain as f64,
        bass: s.amp.bass as f64,
        middle: s.amp.middle as f64,
        treble: s.amp.treble as f64,
        presence: s.amp.presence as f64,
        master: s.amp.master as f64,
    }
}

fn level(s: &ChainSettings) -> f64 {
    db_to_gain((s.level_db + s.makeup_db) as f64)
}

impl Chain {
    /// `user_ir` is a response that already went through [`cab::prepare_user_ir`] for this
    /// sample rate. It is used when the settings ask for one.
    pub fn new(settings: &ChainSettings, rate: f64, user_ir: Option<&[f32]>) -> Self {
        let s = settings.sanitized();
        let oversampler = Oversampler::new(rate, CONTROL_BLOCK);
        let factor = oversampler.factor();
        let smooth = |v: f32| Smoothed::new(v as f64, 0.02, rate);
        let ir = if !s.cab.on {
            None
        } else if s.cab.user_ir != 0
            && let Some(ir) = user_ir
        {
            Some(ir.to_vec())
        } else {
            cab::generate(s.cab.model, s.cab.mic, s.cab.distance_cm as f64, rate)
        };
        Self {
            phase: 0,
            matcher: PickupMatcher::new(s.pickup, rate),
            sustain: s
                .sustain
                .on
                .then(|| Sustainer::new(s.sustain.mode, s.sustain.amount as f64, rate)),
            retune: (s.retune != 0.0).then(|| PitchShifter::new(s.retune as f64, 1.0, rate)),
            gate: s.gate.on.then(|| {
                let g = s.gate;
                let (hold, release) = (g.hold_ms as f64, g.release_ms as f64);
                NoiseGate::new(g.threshold_db as f64, hold, release, rate)
            }),
            gate_threshold: smooth(s.gate.threshold_db),
            pitch: s
                .pitch
                .on
                .then(|| PitchShifter::new(s.pitch.semitones as f64, s.pitch.mix as f64, rate)),
            volume: {
                // Behind a compressor or a wah, the pedal is driven by their output and no
                // longer by the pickup.
                let first = s.drive.on && !s.comp.on && !s.wah.on;
                let into = first.then_some(s.drive.model);
                GuitarVolume::new(s.pickup, into, s.volume.knob as f64, rate)
            },
            comp: s
                .comp
                .on
                .then(|| Compressor::new(s.comp.sustain as f64, s.comp.level_db as f64, rate)),
            comp_sustain: smooth(s.comp.sustain),
            comp_level: smooth(s.comp.level_db),
            wah: s
                .wah
                .on
                .then(|| WahFilter::new(s.wah.mode, s.wah.freq_hz as f64, rate)),
            drive: s
                .drive
                .on
                .then(|| DrivePedal::new(s.drive.model, drive_knobs(&s), rate, factor)),
            amp: s
                .amp
                .on
                .then(|| AmpStage::new(s.amp.model, amp_knobs(&s), rate, factor)),
            oversampler,
            cab: ir.map(|ir| Convolver::new(&ir)),
            eq: s.eq_on.then(|| Equalizer::new(s.eq, rate)),
            modulation: s.modulation.on.then(|| {
                let m = s.modulation;
                Modulator::new(m.kind, m.rate_hz as f64, m.depth as f64, m.mix as f64, rate)
            }),
            delay: s.delay.on.then(|| {
                let d = s.delay;
                DelayLine::new(
                    d.kind,
                    d.time_ms as f64,
                    d.feedback as f64,
                    d.mix as f64,
                    rate,
                )
            }),
            reverb: s.reverb.on.then(|| {
                ReverbTank::new(
                    s.reverb.kind,
                    s.reverb.decay_s as f64,
                    s.reverb.mix as f64,
                    rate,
                )
            }),
            level: Ramp::new(level(&s), 0.015, rate, 1),
            send: Fade::OPEN,
            warming: false,
            tail_peak: 0.0,
            tail_decay: (-1.0 / (0.15 * rate)).exp() as f32,
            settings: s,
        }
    }

    /// Mutes the amp without a fade, for a chain that is about to be warmed up unheard.
    pub fn close(&mut self) {
        self.send = Fade::CLOSED;
        self.warming = true;
    }

    /// Lets the amp be heard, over this many samples.
    pub fn fade_in(&mut self, samples: usize) {
        self.warming = false;
        self.send.start(1.0, samples);
    }

    /// Takes the amp away over this many samples and leaves the echoes ringing.
    pub fn fade_out(&mut self, samples: usize) {
        self.warming = false;
        self.send.start(0.0, samples);
    }

    /// True once a chain that was faded out has nothing left to play.
    pub fn is_finished(&self) -> bool {
        let echoes = self.delay.is_some() || self.reverb.is_some();
        self.send.is_closed() && (!echoes || self.tail_peak < 3e-5)
    }

    /// How hard the guitar comes in, see [`crate::volume::PlayingLevel`].
    pub fn set_heard(&mut self, level_db: f64) {
        if self.warming {
            self.volume.jump(level_db);
        } else {
            self.volume.set_heard(level_db);
        }
    }

    pub fn settings(&self) -> &ChainSettings {
        &self.settings
    }

    pub fn structure(&self) -> Structure {
        self.settings.structure()
    }

    /// Delay in samples. It is the same for every chain at one sample rate, so switching
    /// presets never moves the signal in time.
    pub fn latency(&self) -> usize {
        self.oversampler.latency()
    }

    /// True when `settings` can be reached by turning knobs, without building a new chain.
    pub fn accepts(&self, settings: &ChainSettings) -> bool {
        self.structure() == settings.structure()
    }

    /// Moves all knobs towards new values. Does not allocate. Models and switches are left
    /// as they are; see [`Self::accepts`].
    pub fn update(&mut self, settings: &ChainSettings) {
        let s = settings.sanitized();
        if s == self.settings {
            return;
        }
        if let Some(sustain) = &mut self.sustain {
            sustain.set(s.sustain.mode, s.sustain.amount as f64);
        }
        if let Some(retune) = &mut self.retune {
            retune.set(s.retune as f64, 1.0);
        }
        self.gate_threshold.set(s.gate.threshold_db as f64);
        if let Some(gate) = &mut self.gate {
            gate.set_times(s.gate.hold_ms as f64, s.gate.release_ms as f64);
        }
        if let Some(pitch) = &mut self.pitch {
            pitch.set(s.pitch.semitones as f64, s.pitch.mix as f64);
        }
        self.volume.set_knob(s.volume.knob as f64);
        if s.volume.full_volts == 0.0 {
            self.volume.set_heard(0.0);
        }
        self.comp_sustain.set(s.comp.sustain as f64);
        self.comp_level.set(s.comp.level_db as f64);
        if let Some(wah) = &mut self.wah {
            wah.set(s.wah.freq_hz as f64);
        }
        if let Some(drive) = &mut self.drive {
            drive.set(drive_knobs(&s));
        }
        if let Some(amp) = &mut self.amp {
            amp.set(amp_knobs(&s));
        }
        if let Some(eq) = &mut self.eq {
            eq.set(s.eq);
        }
        if let Some(m) = &mut self.modulation {
            let v = s.modulation;
            m.set(v.rate_hz as f64, v.depth as f64, v.mix as f64);
        }
        if let Some(d) = &mut self.delay {
            d.set(
                s.delay.time_ms as f64,
                s.delay.feedback as f64,
                s.delay.mix as f64,
            );
        }
        if let Some(r) = &mut self.reverb {
            r.set(s.reverb.decay_s as f64, s.reverb.mix as f64);
        }
        self.level.set(level(&s));
        self.settings = s;
    }

    fn control(&mut self) {
        self.matcher.settle();
        if let Some(sustain) = &mut self.sustain {
            sustain.control();
        }
        if let Some(retune) = &mut self.retune {
            retune.control();
        }
        if let Some(gate) = &mut self.gate {
            if self.gate_threshold.step() {
                gate.set(self.gate_threshold.get());
            }
            gate.settle();
        }
        if let Some(pitch) = &mut self.pitch {
            pitch.control();
        }
        self.volume.control();
        if let Some(comp) = &mut self.comp {
            if self.comp_sustain.step() | self.comp_level.step() {
                comp.set(self.comp_sustain.get(), self.comp_level.get());
            }
            comp.settle();
        }
        if let Some(wah) = &mut self.wah {
            wah.control();
        }
        if let Some(drive) = &mut self.drive {
            drive.set_grip(self.volume.grip());
            drive.control();
        }
        if let Some(amp) = &mut self.amp {
            amp.control();
        }
        if let Some(eq) = &mut self.eq {
            eq.control();
        }
        if let Some(modulation) = &mut self.modulation {
            modulation.control();
        }
        if let Some(delay) = &mut self.delay {
            delay.control();
        }
        if let Some(reverb) = &mut self.reverb {
            reverb.control();
        }
        self.level.control();
    }

    /// Input in volts, output in full-scale units before the limiter. All three slices have
    /// the same length, which can be anything.
    pub fn process(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32]) {
        let mut done = 0;
        while done < input.len() {
            if self.phase == 0 {
                self.control();
            }
            let n = (CONTROL_BLOCK - self.phase).min(input.len() - done);
            let range = done..done + n;
            self.process_part(
                &input[range.clone()],
                &mut left[range.clone()],
                &mut right[range],
            );
            self.phase = (self.phase + n) % CONTROL_BLOCK;
            done += n;
        }
    }

    fn process_part(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32]) {
        let n = input.len();
        let (mut l, mut r) = ([0f64; CONTROL_BLOCK], [0f64; CONTROL_BLOCK]);
        let (l, r) = (&mut l[..n], &mut r[..n]);
        // Nobody hears the amp of a chain that has been faded out, so it can rest.
        if !self.send.is_closed() || self.warming {
            self.process_amp(input, l, r);
        }
        for (l, r) in l.iter_mut().zip(r.iter_mut()) {
            let gain = self.send.get();
            self.send.position = self.send.position.saturating_add(1);
            *l *= gain;
            *r *= gain;
        }
        if let Some(delay) = &mut self.delay {
            delay.process(l, r);
        }
        if let Some(reverb) = &mut self.reverb {
            reverb.process(l, r);
        }
        for i in 0..n {
            let gain = self.level.advance();
            left[i] = (l[i] * gain) as f32;
            right[i] = (r[i] * gain) as f32;
            self.tail_peak = (self.tail_peak * self.tail_decay)
                .max(left[i].abs())
                .max(right[i].abs());
        }
    }

    fn process_amp(&mut self, input: &[f32], left: &mut [f64], right: &mut [f64]) {
        let n = input.len();
        let mut mono = [0f64; CONTROL_BLOCK];
        let mono = &mut mono[..n];
        for (m, x) in mono.iter_mut().zip(input) {
            *m = *x as f64;
        }

        self.matcher.process(mono);
        // It belongs to the string, so everything else treats a held note like a played one.
        if let Some(sustain) = &mut self.sustain {
            sustain.process(mono);
        }
        // The gate decides on the clean guitar and mutes behind the amp. The oversampler's
        // delay gives it the head start that it needs to open for a pick attack.
        let mut gate_gains = [1f64; CONTROL_BLOCK];
        if let Some(gate) = &mut self.gate {
            gate.track(mono, &mut gate_gains);
        }
        // From here on the guitar is in the other tuning, also for an octave effect.
        if let Some(retune) = &mut self.retune {
            retune.process(mono);
        }
        if let Some(pitch) = &mut self.pitch {
            pitch.process(mono);
        }
        self.volume.process(mono);
        if let Some(comp) = &mut self.comp {
            comp.process(mono);
        }
        if let Some(wah) = &mut self.wah {
            wah.process(mono);
        }
        // The oversampler runs even with both blocks off, to keep the latency constant.
        self.oversampler.process(mono, |fast| {
            if let Some(drive) = &mut self.drive {
                drive.process(fast);
            }
            if let Some(amp) = &mut self.amp {
                amp.process(fast);
            }
        });
        if self.gate.is_some() {
            for (x, gain) in mono.iter_mut().zip(&gate_gains) {
                *x *= gain;
            }
        }
        if let Some(cab) = &mut self.cab {
            cab.process(mono);
        }
        if let Some(eq) = &mut self.eq {
            eq.process(mono);
        }

        left.copy_from_slice(mono);
        right.copy_from_slice(mono);
        if let Some(modulation) = &mut self.modulation {
            modulation.process(left, right);
        }
    }
}
