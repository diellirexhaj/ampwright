//! What an audio callback talks to: input trim, gapless switching between chains, bypass,
//! output limiter and meters.

use crate::chain::Chain;
use crate::dsp::one_pole_coeff;
use crate::dynamics::Limiter;
use crate::listening::{LOUD, Listening};
use crate::model::ChainSettings;
use crate::volume::PlayingLevel;

/// A new chain runs unheard for a moment, so that its filters and gate have settled. Its
/// input starts from silence: a note that is already ringing would hit the new amp as a click.
const INPUT_FADE: f64 = 0.008;
const WARM_UP: f64 = 0.014;
/// Crossfade between the old and the new amp.
const FADE: f64 = 0.026;
const BYPASS_FADE: f64 = 0.008;
/// Fade for echoes that have to make room for newer ones.
const CUT_FADE: f64 = 0.020;
/// Old tones whose echoes may ring at the same time.
const MAX_TAILS: usize = 4;
/// Echoes are ended after this many seconds, however long the reverb is.
const MAX_TAIL_SECONDS: f64 = 12.0;
/// Input is processed in pieces of at most this size, whatever the host sends.
const PIECE: usize = 256;
/// The playing level is passed on this often. Counted from the start and not from the host's
/// blocks, so that the block size does not change the sound.
const LEVEL_STEP: usize = 64;

/// Peak levels since the last call of [`Rig::take_meters`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meters {
    /// Raw input, 1.0 = full scale of the interface.
    pub input: f32,
    /// After the trim, in volts at the amp input.
    pub volts: f32,
    pub output: f32,
    pub limiting: bool,
}

/// A chain whose amp is fading out or gone and whose echoes still ring.
struct Tail {
    chain: Box<Chain>,
    age: usize,
    /// Gain of the echoes, only below 1 when they are being cut short.
    gain: f32,
    cutting: bool,
}

pub struct Rig {
    current: Box<Chain>,
    incoming: Option<Box<Chain>>,
    /// Samples since `incoming` arrived.
    progress: usize,
    tails: [Option<Tail>; MAX_TAILS],
    input_fade: usize,
    warm_up: usize,
    fade: usize,
    max_tail: usize,
    cut_step: f32,
    trim: f32,
    trim_target: f32,
    trim_coeff: f32,
    bypassed: bool,
    /// 1 when the amp is heard, 0 when the dry signal is.
    wet: f32,
    wet_step: f32,
    muted: bool,
    volume: f32,
    dry: Vec<f32>,
    dry_pos: usize,
    listening: Listening,
    limiter: Limiter,
    meters: Meters,
    playing: PlayingLevel,
    level_phase: usize,
}

impl Rig {
    /// `trim` converts a full-scale sample into volts at the amp input.
    pub fn new(chain: Box<Chain>, trim: f32, rate: f64) -> Self {
        let latency = chain.latency();
        let samples = |seconds: f64| ((seconds * rate) as usize).max(1);
        Self {
            current: chain,
            incoming: None,
            progress: 0,
            tails: [const { None }; MAX_TAILS],
            input_fade: samples(INPUT_FADE),
            warm_up: samples(WARM_UP),
            fade: samples(FADE),
            max_tail: samples(MAX_TAIL_SECONDS),
            cut_step: (1.0 / (CUT_FADE * rate)) as f32,
            trim: sane_trim(trim),
            trim_target: sane_trim(trim),
            trim_coeff: one_pole_coeff(0.020, rate) as f32,
            bypassed: false,
            wet: 1.0,
            wet_step: (1.0 / (BYPASS_FADE * rate)) as f32,
            muted: false,
            volume: 1.0,
            dry: vec![0.0; latency.max(1)],
            dry_pos: 0,
            listening: Listening::new(LOUD, rate),
            limiter: Limiter::new(rate),
            meters: Meters::default(),
            playing: PlayingLevel::new(rate),
            level_phase: 0,
        }
    }

    /// Level of the latest attacks in dB relative to a hard strum at full volume.
    pub fn playing_level(&self) -> f64 {
        self.playing.get()
    }

    /// The reference level of the player's guitar, if its volume knob is to be followed.
    fn full_volts(&self) -> Option<f64> {
        let volts = self.target().settings().volume.full_volts as f64;
        (volts > 0.0).then_some(volts)
    }

    pub fn latency(&self) -> usize {
        self.current.latency()
    }

    pub fn set_trim(&mut self, trim: f32) {
        self.trim_target = sane_trim(trim);
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    /// Silences the output, for tuning and calibration.
    pub fn set_mute(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// Like [`Self::set_listening`], but at once. For the start, before anything is heard.
    pub fn start_listening(&mut self, level: f64) {
        self.listening.jump(level);
    }

    /// How loud the player listens, 0 to [`LOUD`], see [`crate::listening`].
    pub fn set_listening(&mut self, level: f64) {
        self.listening.set(level);
    }

    /// The chain that is heard, or about to be.
    pub fn target(&self) -> &Chain {
        self.incoming.as_deref().unwrap_or(&self.current)
    }

    /// Turns knobs on the running chain without allocating. Returns false when the settings
    /// need a new chain, which then has to be built elsewhere and handed to [`Self::switch`].
    pub fn update(&mut self, settings: &ChainSettings) -> bool {
        let chain = self.incoming.as_deref_mut().unwrap_or(&mut self.current);
        let fits = chain.accepts(settings);
        if fits {
            chain.update(settings);
        }
        fits
    }

    /// True while a new chain is warming up; the next one has to wait until it is heard,
    /// which takes about 14 ms.
    pub fn is_switching(&self) -> bool {
        self.incoming.is_some()
    }

    /// Changes to another chain: a short warm-up, then a crossfade between the two amps.
    /// Delay and reverb of the old one ring out. Gives the chain back if it cannot be taken
    /// yet, so that the caller can try again with the next block.
    pub fn switch(&mut self, mut chain: Box<Chain>) -> Result<(), Box<Chain>> {
        if self.is_switching() {
            return Err(chain);
        }
        if self.tails.iter().all(Option::is_some) {
            return Err(chain);
        }
        chain.close();
        self.incoming = Some(chain);
        self.progress = 0;
        Ok(())
    }

    /// Hands back a chain that has played its last echo. Freeing memory is not allowed on the
    /// audio thread, so the caller passes it on to be dropped somewhere else. Call this until
    /// it returns `None`.
    pub fn take_retired(&mut self) -> Option<Box<Chain>> {
        let max = self.max_tail;
        for slot in &mut self.tails {
            if let Some(tail) = slot {
                if tail.age > max {
                    tail.cutting = true;
                }
                if tail.chain.is_finished() || tail.gain <= 0.0 {
                    return slot.take().map(|t| t.chain);
                }
            }
        }
        None
    }

    pub fn take_meters(&mut self) -> Meters {
        std::mem::take(&mut self.meters)
    }

    /// Processes any number of samples. The output slices must be as long as the input.
    pub fn process(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32]) {
        let mut done = 0;
        while done < input.len() {
            let mut n = PIECE.min(input.len() - done);
            if self.full_volts().is_some() {
                n = n.min(LEVEL_STEP - self.level_phase);
            }
            if self.incoming.is_some() {
                // The handover happens on an exact sample, not at the edge of a block.
                n = n.min(self.warm_up - self.progress);
            }
            let range = done..done + n;
            self.process_piece(
                &input[range.clone()],
                &mut left[range.clone()],
                &mut right[range],
            );
            done += n;
            if self.incoming.is_some() && self.progress >= self.warm_up {
                self.hand_over();
            }
        }
    }

    fn hand_over(&mut self) {
        let Some(mut new) = self.incoming.take() else {
            return;
        };
        new.fade_in(self.fade);
        let mut old = std::mem::replace(&mut self.current, new);
        old.fade_out(self.fade);
        // `switch` made sure that there is a free place.
        if let Some(slot) = self.tails.iter_mut().find(|t| t.is_none()) {
            *slot = Some(Tail {
                chain: old,
                age: 0,
                gain: 1.0,
                cutting: false,
            });
        }
        // Someone is switching faster than the echoes fade: end the oldest now, so that there
        // is a place again before the next switch.
        if self.tails.iter().all(Option::is_some)
            && let Some(oldest) = self.tails.iter_mut().flatten().max_by_key(|t| t.age)
        {
            oldest.cutting = true;
        }
    }

    fn process_piece(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32]) {
        let n = input.len();
        let mut volts = [0f32; PIECE];
        for (v, x) in volts.iter_mut().zip(input) {
            let x = clean(*x);
            self.trim += (self.trim_target - self.trim) * self.trim_coeff;
            *v = x * self.trim;
            self.meters.input = self.meters.input.max(x.abs());
            self.meters.volts = self.meters.volts.max(v.abs());
        }
        if let Some(full_volts) = self.full_volts() {
            if self.level_phase == 0 {
                let level = self.playing.get();
                self.current.set_heard(level);
                if let Some(incoming) = &mut self.incoming {
                    incoming.set_heard(level);
                }
                for tail in self.tails.iter_mut().flatten() {
                    tail.chain.set_heard(level);
                }
            }
            self.playing.track(&volts[..n], full_volts);
            self.level_phase = (self.level_phase + n) % LEVEL_STEP;
        }
        self.current.process(&volts[..n], left, right);

        let (mut l, mut r) = ([0f32; PIECE], [0f32; PIECE]);
        let (l, r) = (&mut l[..n], &mut r[..n]);
        for tail in self.tails.iter_mut().flatten() {
            tail.chain.process(&volts[..n], l, r);
            tail.age = tail.age.saturating_add(n);
            for i in 0..n {
                if tail.cutting {
                    tail.gain = (tail.gain - self.cut_step).max(0.0);
                }
                left[i] += l[i] * tail.gain;
                right[i] += r[i] * tail.gain;
            }
        }
        if let Some(incoming) = &mut self.incoming {
            for (i, v) in volts[..n].iter_mut().enumerate() {
                *v *= ease(self.progress + i, self.input_fade);
            }
            // Unheard until the handover, so its output is thrown away.
            incoming.process(&volts[..n], l, r);
            self.progress += n;
        }
        self.listening.process(left, right);

        for i in 0..n {
            let dry = std::mem::replace(&mut self.dry[self.dry_pos], clean(input[i]));
            self.dry_pos = (self.dry_pos + 1) % self.dry.len();
            let towards = |value: &mut f32, open: bool, step: f32| {
                *value += (if open { 1.0 } else { 0.0 } - *value).clamp(-step, step);
            };
            towards(&mut self.wet, !self.bypassed, self.wet_step);
            towards(&mut self.volume, !self.muted, self.wet_step);
            let l = (dry + (left[i] - dry) * self.wet) * self.volume;
            let r = (dry + (right[i] - dry) * self.wet) * self.volume;
            (left[i], right[i]) = self.limiter.tick(l, r);
            self.meters.output = self.meters.output.max(left[i].abs()).max(right[i].abs());
        }
        self.meters.limiting |= self.limiter.is_working();
    }
}

/// A broken driver or host must not be able to poison the filters.
#[inline]
fn clean(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-16.0, 16.0)
    } else {
        0.0
    }
}

/// Smooth step from 0 to 1 over `length` samples.
#[inline]
fn ease(position: usize, length: usize) -> f32 {
    let t = (position as f32 / length as f32).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sane_trim(trim: f32) -> f32 {
    if trim.is_finite() {
        trim.clamp(1e-3, 1e3)
    } else {
        1.0
    }
}
