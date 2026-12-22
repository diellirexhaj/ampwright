//! Amp models: preamp stages, tone stack, power stage.
//!
//! Every model is a row of data ([`Spec`]) run by the same code. The topology follows the
//! usual circuit of its family: where the tone stack sits, how many stages come after the
//! gain control, which of them clip lopsidedly, how the power stage gives way.
//!
//! Runs at the oversampled rate. The input is in volts; inside, 1.0 stands for about 100 V
//! of plate swing, which is where a preamp tube runs out of room.

use crate::dsp::clip::{KneeClip, SoftClip};
use crate::dsp::filters::{Biquad, Coeffs, FirstOrder};
use crate::dsp::smooth::{Ramp, Smoothed};
use crate::dsp::{TINY, audio_taper, one_pole_coeff};
use crate::model::AmpModel;
use crate::tonestack::{self, Parts, ToneStack};
use std::f64::consts::TAU;

/// Knob values from 0 to 10.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knobs {
    pub gain: f64,
    pub bass: f64,
    pub middle: f64,
    pub treble: f64,
    pub presence: f64,
    pub master: f64,
}

/// One gain stage.
#[derive(Clone, Copy, Debug)]
struct Stage {
    gain: f64,
    /// Coupling capacitor at its input.
    highpass_hz: f64,
    /// Small cathode capacitor: gain below this corner drops to `low_gain`.
    shelf_hz: f64,
    low_gain: f64,
    /// Bandwidth of the stage.
    lowpass_hz: f64,
    /// Swing towards the two ends.
    pos: f64,
    neg: f64,
    /// How strongly overdrive charges the coupling capacitor and moves the working point.
    bias: f64,
    /// Zero for a tube. Otherwise the knee of a transistor or op-amp stage.
    knee: f64,
}

const TUBE: Stage = Stage {
    gain: 1.0,
    highpass_hz: 15.0,
    shelf_hz: 0.0,
    low_gain: 1.0,
    lowpass_hz: 12_000.0,
    pos: 0.9,
    neg: 1.25,
    bias: 0.12,
    knee: 0.0,
};

/// First stage of nearly every tube amp: gain of about 55, far from clipping.
const INPUT: Stage = Stage {
    gain: 0.55,
    bias: 0.0,
    highpass_hz: 8.0,
    lowpass_hz: 18_000.0,
    ..TUBE
};

/// The next tube with its wiring.
const TUBE_PF: f64 = 150.0;
/// The gain control.
const POT_OHM: f64 = 1e6;

#[derive(Clone, Copy, Debug)]
struct Power {
    /// Signal at the output tubes for a tone-stack output of 1 with the master up full.
    drive: f64,
    /// 1 is a slow, early onset; small numbers stay clean and then clip hard.
    knee: f64,
    /// Headroom ratio of the two half waves.
    balance: f64,
    /// Part of the supply voltage that collapses at full output.
    sag: f64,
    /// Range of the presence control in the feedback loop, and where on its way it does
    /// nothing. That is the middle for amps that never had one.
    presence_hz: f64,
    presence_db: f64,
    presence_flat: f64,
    /// Amps without feedback have a "cut" control instead: the knob closes a low-pass.
    cut: bool,
    /// How much the speaker's impedance curve shapes the response (0 to 1). Feedback
    /// suppresses it.
    load: f64,
    lowpass_hz: f64,
}

#[derive(Clone, Copy, Debug)]
struct Spec {
    before_gain: &'static [Stage],
    /// The tone stack sits between the first stage and the gain control.
    tone_first: bool,
    /// Capacitor across the upper part of the gain control, in picofarad. The more the knob is
    /// turned down, the more treble goes round it.
    bright_pf: f64,
    /// Input capacitance of the stage after the gain control, which takes treble away while
    /// the knob is in the middle.
    load_pf: f64,
    after_gain: &'static [Stage],
    parts: Parts,
    power: Power,
}

const US_TWEED: Spec = Spec {
    before_gain: &[Stage {
        highpass_hz: 6.0,
        ..INPUT
    }],
    tone_first: false,
    // Between the two inputs of the original: 100 pF on one, nothing on the other.
    bright_pf: 47.0,
    load_pf: TUBE_PF,
    after_gain: &[Stage {
        gain: 48.0,
        highpass_hz: 10.0,
        lowpass_hz: 9000.0,
        bias: 0.18,
        ..TUBE
    }],
    parts: Parts::TWEED,
    power: Power {
        drive: 26.0,
        knee: 0.9,
        balance: 0.9,
        sag: 0.32,
        presence_hz: 2000.0,
        presence_db: 7.0,
        presence_flat: 0.25,
        cut: false,
        load: 0.6,
        lowpass_hz: 9500.0,
    },
};

const US_CLEAN: Spec = Spec {
    before_gain: &[INPUT],
    tone_first: true,
    // The smaller amps of this family have 47 pF; the big ones have 120 pF on a switch.
    bright_pf: 47.0,
    load_pf: TUBE_PF,
    after_gain: &[Stage {
        gain: 46.0,
        lowpass_hz: 14_000.0,
        bias: 0.08,
        ..TUBE
    }],
    parts: Parts::US_CLEAN,
    power: Power {
        // The signal levels that Rob Robinette lists for the 22 W amp of this family put its
        // power stage at full output with 45 mV at the input and the volume at 5. The big one
        // needs about 4 dB more. This is that figure with the master, which it never had, at 10.
        drive: 13.0,
        knee: 0.55,
        balance: 1.0,
        sag: 0.18,
        presence_hz: 2800.0,
        presence_db: 5.0,
        presence_flat: 0.5,
        cut: false,
        load: 0.35,
        lowpass_hz: 13_000.0,
    },
};

const US_LEAD: Spec = Spec {
    before_gain: &[Stage { gain: 0.6, ..INPUT }],
    tone_first: true,
    bright_pf: 0.0,
    load_pf: TUBE_PF,
    after_gain: &[
        Stage {
            gain: 48.0,
            highpass_hz: 60.0,
            lowpass_hz: 11_000.0,
            ..TUBE
        },
        Stage {
            gain: 9.0,
            highpass_hz: 130.0,
            lowpass_hz: 7500.0,
            bias: 0.15,
            ..TUBE
        },
        Stage {
            gain: 10.0,
            highpass_hz: 70.0,
            lowpass_hz: 7000.0,
            bias: 0.10,
            ..TUBE
        },
    ],
    parts: Parts::US_CLEAN,
    power: Power {
        drive: 3.0,
        knee: 0.4,
        balance: 1.0,
        sag: 0.10,
        presence_hz: 2500.0,
        presence_db: 7.0,
        presence_flat: 0.25,
        cut: false,
        load: 0.35,
        lowpass_hz: 11_000.0,
    },
};

const US_HIGH_GAIN: Spec = Spec {
    before_gain: &[Stage {
        gain: 0.6,
        shelf_hz: 180.0,
        low_gain: 0.6,
        ..INPUT
    }],
    tone_first: false,
    bright_pf: 100.0,
    load_pf: TUBE_PF,
    after_gain: &[
        Stage {
            gain: 40.0,
            highpass_hz: 40.0,
            lowpass_hz: 10_000.0,
            bias: 0.16,
            ..TUBE
        },
        // Cold-biased stage: one half wave is cut off early.
        Stage {
            gain: 8.0,
            highpass_hz: 50.0,
            lowpass_hz: 9000.0,
            pos: 1.0,
            neg: 0.45,
            ..TUBE
        },
        Stage {
            gain: 8.0,
            highpass_hz: 35.0,
            lowpass_hz: 6500.0,
            bias: 0.10,
            ..TUBE
        },
    ],
    parts: Parts::US_HIGH_GAIN,
    power: Power {
        drive: 13.0,
        knee: 0.6,
        balance: 0.95,
        sag: 0.24,
        presence_hz: 3000.0,
        presence_db: 8.0,
        presence_flat: 0.25,
        cut: false,
        load: 0.95,
        lowpass_hz: 10_000.0,
    },
};

const BRIT_CHIME: Spec = Spec {
    before_gain: &[Stage {
        highpass_hz: 40.0,
        ..INPUT
    }],
    tone_first: false,
    // 120 pF, but across a control of half the usual resistance.
    bright_pf: 60.0,
    load_pf: TUBE_PF,
    after_gain: &[Stage {
        gain: 46.0,
        highpass_hz: 40.0,
        lowpass_hz: 15_000.0,
        bias: 0.14,
        ..TUBE
    }],
    parts: Parts::CHIME,
    power: Power {
        drive: 24.0,
        knee: 0.95,
        balance: 0.85,
        sag: 0.26,
        presence_hz: 0.0,
        presence_db: 0.0,
        presence_flat: 0.25,
        cut: true,
        load: 0.9,
        lowpass_hz: 13_000.0,
    },
};

const BRIT_PLEXI: Spec = Spec {
    before_gain: &[Stage {
        gain: 0.6,
        shelf_hz: 160.0,
        low_gain: 0.45,
        ..INPUT
    }],
    tone_first: false,
    // Both channels linked, as most players run them: one has a large capacitor, the other
    // has none.
    bright_pf: 100.0,
    load_pf: TUBE_PF,
    after_gain: &[Stage {
        gain: 50.0,
        highpass_hz: 12.0,
        shelf_hz: 220.0,
        low_gain: 0.55,
        lowpass_hz: 11_000.0,
        bias: 0.16,
        ..TUBE
    }],
    parts: Parts::BRIT,
    power: Power {
        drive: 30.0,
        knee: 0.7,
        balance: 0.95,
        sag: 0.22,
        presence_hz: 2200.0,
        presence_db: 9.0,
        presence_flat: 0.25,
        cut: false,
        load: 0.5,
        lowpass_hz: 11_000.0,
    },
};

const BRIT_800: Spec = Spec {
    before_gain: &[Stage {
        gain: 0.6,
        shelf_hz: 160.0,
        low_gain: 0.45,
        ..INPUT
    }],
    tone_first: false,
    bright_pf: 220.0,
    load_pf: TUBE_PF,
    after_gain: &[
        Stage {
            gain: 14.0,
            highpass_hz: 30.0,
            pos: 1.0,
            neg: 0.45,
            bias: 0.05,
            ..TUBE
        },
        Stage {
            gain: 24.0,
            highpass_hz: 25.0,
            shelf_hz: 160.0,
            low_gain: 0.6,
            lowpass_hz: 8500.0,
            bias: 0.14,
            ..TUBE
        },
    ],
    parts: Parts::BRIT,
    power: Power {
        drive: 16.0,
        knee: 0.5,
        balance: 1.0,
        sag: 0.13,
        presence_hz: 2300.0,
        presence_db: 9.0,
        presence_flat: 0.25,
        cut: false,
        load: 0.45,
        lowpass_hz: 11_000.0,
    },
};

const BRIT_LOUD_CLEAN: Spec = Spec {
    before_gain: &[Stage {
        gain: 0.45,
        ..INPUT
    }],
    tone_first: false,
    bright_pf: 47.0,
    load_pf: TUBE_PF,
    after_gain: &[Stage {
        gain: 22.0,
        lowpass_hz: 15_000.0,
        bias: 0.06,
        pos: 1.1,
        ..TUBE
    }],
    parts: Parts::LOUD_CLEAN,
    power: Power {
        drive: 6.0,
        knee: 0.35,
        balance: 1.0,
        sag: 0.05,
        presence_hz: 2600.0,
        presence_db: 8.0,
        presence_flat: 0.25,
        cut: false,
        load: 0.3,
        lowpass_hz: 14_000.0,
    },
};

const SOLID_STATE_CLEAN: Spec = Spec {
    before_gain: &[Stage {
        gain: 0.45,
        highpass_hz: 10.0,
        lowpass_hz: 20_000.0,
        pos: 1.0,
        neg: 1.0,
        bias: 0.0,
        knee: 0.05,
        ..TUBE
    }],
    tone_first: false,
    bright_pf: 0.0,
    load_pf: 0.0,
    after_gain: &[Stage {
        gain: 9.0,
        highpass_hz: 10.0,
        lowpass_hz: 20_000.0,
        pos: 1.0,
        neg: 1.0,
        bias: 0.0,
        knee: 0.05,
        ..TUBE
    }],
    parts: Parts::SOLID_STATE,
    power: Power {
        drive: 4.0,
        knee: 0.05,
        balance: 1.0,
        sag: 0.0,
        presence_hz: 3500.0,
        presence_db: 6.0,
        presence_flat: 0.5,
        cut: false,
        load: 0.1,
        lowpass_hz: 18_000.0,
    },
};

fn spec(model: AmpModel) -> Option<Spec> {
    Some(match model {
        AmpModel::UsTweed => US_TWEED,
        AmpModel::UsClean => US_CLEAN,
        AmpModel::UsLead => US_LEAD,
        AmpModel::UsHighGain => US_HIGH_GAIN,
        AmpModel::BritChime => BRIT_CHIME,
        AmpModel::BritPlexi => BRIT_PLEXI,
        AmpModel::Brit800 => BRIT_800,
        AmpModel::BritLoudClean => BRIT_LOUD_CLEAN,
        AmpModel::SolidStateClean => SOLID_STATE_CLEAN,
        AmpModel::Direct => return None,
    })
}

#[derive(Clone, Copy)]
struct GainStage {
    s: Stage,
    highpass: FirstOrder,
    shelf: FirstOrder,
    lowpass: FirstOrder,
    soft: SoftClip,
    knee: KneeClip,
    bias: f64,
    bias_up: f64,
    bias_down: f64,
}

impl GainStage {
    fn new(s: Stage, rate: f64) -> Self {
        let shelf = if s.shelf_hz > 0.0 {
            Coeffs::shelf1(s.low_gain, 1.0, s.shelf_hz, rate)
        } else {
            Coeffs::UNITY
        };
        Self {
            s,
            highpass: FirstOrder::new(Coeffs::highpass1(s.highpass_hz, rate)),
            shelf: FirstOrder::new(shelf),
            lowpass: FirstOrder::new(Coeffs::lowpass1(s.lowpass_hz, rate)),
            soft: SoftClip::default(),
            knee: KneeClip::default(),
            bias: 0.0,
            bias_up: one_pole_coeff(0.003, rate),
            bias_down: one_pole_coeff(0.035, rate),
        }
    }

    fn process(&mut self, buf: &mut [f64]) {
        let s = self.s;
        for x in buf {
            let v = self.shelf.tick(self.highpass.tick(*x)) * s.gain;
            let y = if s.knee > 0.0 {
                self.knee.tick(v, s.pos, s.neg, s.knee)
            } else {
                // The grid conducts on positive peaks and charges the coupling capacitor,
                // which pushes the working point down until the note decays.
                let over = (v - s.pos).max(0.0);
                let target = s.bias * over / (1.0 + 0.25 * over);
                let coeff = if target > self.bias {
                    self.bias_up
                } else {
                    self.bias_down
                };
                self.bias += (target - self.bias) * coeff;
                self.soft.tick(v - self.bias, s.pos, s.neg)
            };
            // A tube stage inverts, so the next one clips the other half wave harder.
            *x = -self.lowpass.tick(y);
        }
    }

    fn settle(&mut self) {
        self.highpass.settle();
        self.shelf.settle();
        self.lowpass.settle();
        if self.bias < TINY {
            self.bias = 0.0;
        }
    }
}

struct PowerStage {
    p: Power,
    rate: f64,
    input: FirstOrder,
    presence: Biquad,
    clip: KneeClip,
    /// Rectified output current, slowly smoothed: what drags the supply down.
    current: f64,
    current_up: f64,
    current_down: f64,
    transformer_low: FirstOrder,
    transformer_high: FirstOrder,
    speaker_peak: Biquad,
    speaker_rise: Biquad,
}

impl PowerStage {
    fn new(p: Power, presence: f64, rate: f64) -> Self {
        let mut stage = Self {
            p,
            rate,
            input: FirstOrder::new(Coeffs::highpass1(16.0, rate)),
            presence: Biquad::new(Coeffs::UNITY),
            clip: KneeClip::default(),
            current: 0.0,
            current_up: one_pole_coeff(0.018, rate),
            current_down: one_pole_coeff(0.140, rate),
            transformer_low: FirstOrder::new(Coeffs::highpass1(28.0, rate)),
            transformer_high: FirstOrder::new(Coeffs::lowpass1(p.lowpass_hz, rate)),
            speaker_peak: Biquad::new(Coeffs::peak(95.0, 5.0 * p.load, 1.1, rate)),
            speaker_rise: Biquad::new(Coeffs::high_shelf(2200.0, 5.0 * p.load, rate)),
        };
        stage.set_presence(presence);
        stage
    }

    fn set_presence(&mut self, knob: f64) {
        let k = knob / 10.0;
        self.presence.c = if self.p.cut {
            Coeffs::lowpass1(2200.0 * 10f64.powf(k), self.rate)
        } else {
            Coeffs::high_shelf(
                self.p.presence_hz,
                self.p.presence_db * (k - self.p.presence_flat),
                self.rate,
            )
        };
    }

    fn process(&mut self, buf: &mut [f64]) {
        let p = self.p;
        for x in buf {
            let v = self.presence.tick(self.input.tick(*x));
            let supply = 1.0 - p.sag * self.current.min(1.0);
            let y = self
                .clip
                .tick(v * (0.6 + 0.4 * supply), supply, supply * p.balance, p.knee);
            let level = y.abs();
            let coeff = if level > self.current {
                self.current_up
            } else {
                self.current_down
            };
            self.current += (level - self.current) * coeff;
            let y = self.transformer_high.tick(self.transformer_low.tick(y));
            *x = self.speaker_rise.tick(self.speaker_peak.tick(y));
        }
    }

    fn settle(&mut self) {
        for f in [
            &mut self.input,
            &mut self.transformer_low,
            &mut self.transformer_high,
        ] {
            f.settle();
        }
        for f in [
            &mut self.presence,
            &mut self.speaker_peak,
            &mut self.speaker_rise,
        ] {
            f.settle();
        }
        if self.current < TINY {
            self.current = 0.0;
        }
    }
}

struct TubeAmp {
    spec: Spec,
    before: Vec<GainStage>,
    after: Vec<GainStage>,
    stack: ToneStack,
    bright: Biquad,
    power: PowerStage,
}

/// Straight into a mixing desk: flat until the input stage is pushed, then a hard, buzzy
/// overload. The tone knobs are desk-style shelves and a broad mid band.
struct Desk {
    highpass: Biquad,
    clip: [KneeClip; 2],
    low: Biquad,
    mid: Biquad,
    high: Biquad,
    air: Biquad,
    lowpass: Biquad,
}

enum Circuit {
    Tube(Box<TubeAmp>),
    Desk(Box<Desk>),
}

pub struct AmpStage {
    circuit: Circuit,
    /// Oversampled rate.
    rate: f64,
    gain_knob: Smoothed,
    bass: Smoothed,
    middle: Smoothed,
    treble: Smoothed,
    presence: Smoothed,
    gain: Ramp,
    master: Ramp,
}

fn gain_factor(knob: f64, desk: bool) -> f64 {
    if desk {
        10f64.powf((-6.0 + 4.2 * knob) / 20.0)
    } else {
        audio_taper(knob / 10.0)
    }
}

/// What the gain control does to the treble: the capacitor lets it pass round the upper part of
/// the pot, the load drains it at the wiper. The level itself is [`gain_factor`].
fn gain_control(spec: &Spec, knob: f64, rate: f64) -> Coeffs {
    let lower = audio_taper(knob / 10.0).clamp(0.005, 0.995);
    let upper = 1.0 - lower;
    let seconds = |pf: f64| POT_OHM * pf * 1e-12;
    let zero = upper * seconds(spec.bright_pf);
    let pole = lower * upper * seconds(spec.bright_pf + spec.load_pf);
    if pole <= 0.0 {
        return Coeffs::UNITY;
    }
    let pole_hz = (1.0 / (TAU * pole)).min(0.45 * rate);
    Coeffs::shelf1(1.0, TAU * pole_hz * zero, pole_hz, rate)
}

/// Square law, so that the middle of the travel is useful on amps that never had this knob.
fn master_factor(knob: f64) -> f64 {
    (knob / 10.0) * (knob / 10.0)
}

impl AmpStage {
    /// `base_rate` is the host rate and `factor` the oversampling factor.
    pub fn new(model: AmpModel, knobs: Knobs, base_rate: f64, factor: usize) -> Self {
        let rate = base_rate * factor as f64;
        let flat = Biquad::new(Coeffs::UNITY);
        let circuit = match spec(model) {
            Some(spec) => Circuit::Tube(Box::new(TubeAmp {
                spec,
                before: spec
                    .before_gain
                    .iter()
                    .map(|s| GainStage::new(*s, rate))
                    .collect(),
                after: spec
                    .after_gain
                    .iter()
                    .map(|s| GainStage::new(*s, rate))
                    .collect(),
                stack: ToneStack::new(
                    spec.parts,
                    tonestack::Knobs {
                        bass: knobs.bass,
                        middle: knobs.middle,
                        treble: knobs.treble,
                    },
                    rate,
                ),
                bright: flat,
                power: PowerStage::new(spec.power, knobs.presence, rate),
            })),
            None => Circuit::Desk(Box::new(Desk {
                highpass: Biquad::new(Coeffs::highpass1(18.0, rate)),
                clip: [KneeClip::default(); 2],
                low: flat,
                mid: flat,
                high: flat,
                air: flat,
                lowpass: Biquad::new(Coeffs::lowpass1(19_000.0, rate)),
            })),
        };
        let desk = matches!(circuit, Circuit::Desk(_));
        let knob = |v| Smoothed::new(v, 0.02, base_rate);
        let mut amp = Self {
            circuit,
            rate,
            gain_knob: knob(knobs.gain),
            bass: knob(knobs.bass),
            middle: knob(knobs.middle),
            treble: knob(knobs.treble),
            presence: knob(knobs.presence),
            gain: Ramp::new(gain_factor(knobs.gain, desk), 0.0, base_rate, factor),
            master: Ramp::new(master_factor(knobs.master), 0.015, base_rate, factor),
        };
        amp.update();
        amp
    }

    pub fn set(&mut self, knobs: Knobs) {
        self.gain_knob.set(knobs.gain);
        self.bass.set(knobs.bass);
        self.middle.set(knobs.middle);
        self.treble.set(knobs.treble);
        self.presence.set(knobs.presence);
        self.master.set(master_factor(knobs.master));
    }

    /// Starts the next control block.
    pub fn control(&mut self) {
        let moving = self.gain_knob.step()
            | self.bass.step()
            | self.middle.step()
            | self.treble.step()
            | self.presence.step();
        if moving {
            self.update();
        }
        self.gain.control();
        self.master.control();
        match &mut self.circuit {
            Circuit::Tube(amp) => {
                amp.before
                    .iter_mut()
                    .chain(&mut amp.after)
                    .for_each(GainStage::settle);
                amp.stack.settle();
                amp.bright.settle();
                amp.power.settle();
            }
            Circuit::Desk(desk) => {
                for f in [
                    &mut desk.highpass,
                    &mut desk.low,
                    &mut desk.mid,
                    &mut desk.high,
                    &mut desk.air,
                    &mut desk.lowpass,
                ] {
                    f.settle();
                }
            }
        }
    }

    fn update(&mut self) {
        let (bass, middle, treble) = (self.bass.get(), self.middle.get(), self.treble.get());
        let (gain, presence) = (self.gain_knob.get(), self.presence.get());
        match &mut self.circuit {
            Circuit::Tube(amp) => {
                self.gain.set(gain_factor(gain, false));
                amp.stack.set(tonestack::Knobs {
                    bass,
                    middle,
                    treble,
                });
                amp.power.set_presence(presence);
                amp.bright.c = gain_control(&amp.spec, gain, self.rate);
            }
            Circuit::Desk(desk) => {
                self.gain.set(gain_factor(gain, true));
                let db = |knob: f64| (knob - 5.0) * 2.4;
                desk.low.c = Coeffs::low_shelf(140.0, db(bass), self.rate);
                desk.mid.c = Coeffs::peak(800.0, db(middle), 0.6, self.rate);
                desk.high.c = Coeffs::high_shelf(3000.0, db(treble), self.rate);
                desk.air.c = Coeffs::high_shelf(7000.0, 0.5 * db(presence), self.rate);
            }
        }
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        match &mut self.circuit {
            Circuit::Tube(amp) => {
                for stage in &mut amp.before {
                    stage.process(buf);
                }
                if amp.spec.tone_first {
                    amp.stack.process(buf);
                }
                for x in buf.iter_mut() {
                    *x = amp.bright.tick(*x * self.gain.advance());
                }
                for stage in &mut amp.after {
                    stage.process(buf);
                }
                if !amp.spec.tone_first {
                    amp.stack.process(buf);
                }
                let drive = amp.spec.power.drive;
                for x in buf.iter_mut() {
                    *x *= self.master.advance() * drive;
                }
                amp.power.process(buf);
            }
            Circuit::Desk(desk) => {
                for x in buf.iter_mut() {
                    let y = desk.highpass.tick(*x) * self.gain.advance();
                    // A slightly lopsided transistor stage followed by the line driver.
                    let y = desk.clip[0].tick(y, 1.6, 1.3, 0.55);
                    let y = desk.clip[1].tick(y * 1.4, 1.8, 1.8, 0.4);
                    let y = desk.mid.tick(desk.low.tick(y));
                    let y = desk.lowpass.tick(desk.air.tick(desk.high.tick(y)));
                    *x = y * 1.6 * self.master.advance();
                }
            }
        }
    }
}
