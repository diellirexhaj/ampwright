//! The audio side of a session.

use crate::adjust::{Adjust, Control};
use crate::irs::IrStore;
use crate::midi::{Action, Binding, Trigger, action_for};
use crate::shared::{NOT_PLAYING, Shared};
use ampwright_engine::chain::Chain;
use ampwright_engine::dsp::db_to_gain;
use ampwright_engine::listening::LOUD;
use ampwright_engine::model::ChainSettings;
use ampwright_engine::rig::Rig;
use rtrb::{Consumer, Producer, PushError};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

pub const MAX_PARTS: usize = 32;
pub const MAX_STEPS: usize = 64;
pub(crate) const MAX_BINDINGS: usize = 32;

/// Which part is played at every step of a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sequence {
    parts: [u8; MAX_STEPS],
    len: u8,
}

impl Sequence {
    pub fn new(parts: &[usize]) -> Self {
        let mut s = Self {
            parts: [0; MAX_STEPS],
            len: parts.len().clamp(1, MAX_STEPS) as u8,
        };
        for (slot, part) in s.parts.iter_mut().zip(parts) {
            *slot = (*part).min(MAX_PARTS - 1) as u8;
        }
        s
    }

    fn part(&self, step: u8) -> usize {
        self.parts[step.min(self.len - 1) as usize] as usize
    }

    fn contains(&self, part: usize) -> bool {
        self.parts[..self.len as usize].contains(&(part as u8))
    }
}

/// All tones of a song. Boxed when it travels, because it is a few kilobytes large.
#[derive(Clone)]
pub(crate) struct Tones {
    pub settings: [ChainSettings; MAX_PARTS],
    pub sequence: Sequence,
}

/// Things that do not belong to the tone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Setup {
    /// Volts per full-scale sample.
    pub trim: f32,
    pub mute: bool,
    /// See [`ampwright_engine::listening`].
    pub listening: f64,
    pub bindings: [Option<Binding>; MAX_BINDINGS],
}

/// Counts the steps that the player has chosen in the window. A foot switch can move the audio
/// side at the same moment; its message then carries an older number and is out of date, because
/// the choice from the window is still on its way there.
pub(crate) type Turn = u32;

/// A recording that sounds next to the amp, so that the player can compare the two.
pub(crate) struct Recording {
    /// Both at the rate of the stage and of the same length.
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    next: usize,
    /// Rises at the start and falls at the end, so that neither clicks.
    level: f32,
    stopping: bool,
}

impl Recording {
    pub fn new(left: Vec<f32>, right: Vec<f32>) -> Self {
        Self {
            left,
            right,
            next: 0,
            level: 0.0,
            stopping: false,
        }
    }

    /// Adds the next piece. Returns false when nothing is left.
    fn add(&mut self, left: &mut [f32], right: &mut [f32], gain: f32, rate: f64) -> bool {
        let step = (1.0 / (0.01 * rate)) as f32;
        let last = self.left.len().min(self.right.len());
        let end = last.saturating_sub((0.01 * rate) as usize);
        for (l, r) in left.iter_mut().zip(right) {
            let falling = self.stopping || self.next >= end;
            self.level = (self.level + if falling { -step } else { step }).clamp(0.0, 1.0);
            if self.next >= last || falling && self.level == 0.0 {
                return false;
            }
            let gain = gain * self.level;
            *l = (*l + gain * self.left[self.next]).clamp(-1.0, 1.0);
            *r = (*r + gain * self.right[self.next]).clamp(-1.0, 1.0);
            self.next += 1;
        }
        true
    }
}

pub(crate) enum Command {
    Load {
        tones: Box<Tones>,
        step: u8,
        turn: Turn,
        chain: Option<Box<Chain>>,
    },
    Tone {
        part: u8,
        settings: ChainSettings,
    },
    Sequence {
        sequence: Sequence,
        step: u8,
        turn: Turn,
    },
    Go {
        step: u8,
        turn: Turn,
    },
    Setup(Setup),
    /// Starts a recording, or lets the one that sounds fade out.
    Play(Option<Box<Recording>>),
    Ready {
        part: u8,
        chain: Box<Chain>,
    },
}

// Boxing the settings would mean allocating on the audio thread.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Message {
    /// Please build a chain for this part.
    Build {
        part: u8,
        settings: ChainSettings,
    },
    /// Memory to be freed. Nobody looks into it, dropping it is the point.
    Retired(#[allow(dead_code)] Box<Chain>),
    RetiredTones(#[allow(dead_code)] Box<Tones>),
    RetiredRecording(#[allow(dead_code)] Box<Recording>),
    /// The audio side has moved to another step. `turn` is that of the last command it knew.
    Step {
        step: u8,
        turn: Turn,
    },
    /// A MIDI message, for "learn" and for actions that are not about parts.
    Midi(Trigger),
}

/// Runs inside the audio callback. Created by [`crate::Session::start`] with the first tone
/// already built, so sound comes out of the very first block.
pub struct Stage {
    rig: Rig,
    rate: f64,
    tones: Box<Tones>,
    step: u8,
    turn: Turn,
    /// The part that is heard, or about to be. `None` until the wanted one has arrived.
    playing: Option<usize>,
    /// A chain in waiting for every part, so that switching never has to wait. That includes
    /// the part that is playing, because the player may come back to it.
    ready: [Option<Box<Chain>>; MAX_PARTS],
    requested: [bool; MAX_PARTS],
    recording: Option<Box<Recording>>,
    setup: Setup,
    adjust: Adjust,
    /// Something changed since the rig was last brought up to date.
    stale: bool,
    offline: bool,
    commands: Consumer<Command>,
    messages: Producer<Message>,
    /// Messages that found the queue full.
    waiting: [Option<Message>; 16],
    tap: Producer<f32>,
    shared: Arc<Shared>,
    irs: Arc<IrStore>,
}

pub(crate) struct StageParts {
    pub tones: Box<Tones>,
    pub step: u8,
    pub setup: Setup,
    pub adjust: Adjust,
    pub rate: f64,
    pub offline: bool,
    pub commands: Consumer<Command>,
    pub messages: Producer<Message>,
    pub tap: Producer<f32>,
    pub shared: Arc<Shared>,
    pub irs: Arc<IrStore>,
}

/// Builds a chain. Takes a few milliseconds and allocates.
pub(crate) fn build(settings: &ChainSettings, rate: f64, irs: &IrStore) -> Box<Chain> {
    let ir = irs.prepared(settings.cab.user_ir, rate);
    Box::new(Chain::new(settings, rate, ir.as_deref().map(Vec::as_slice)))
}

/// What is rendered into a file will be heard at other levels, so there it is left out.
fn listening(setup: &Setup, offline: bool) -> f64 {
    if offline { LOUD } else { setup.listening }
}

impl Stage {
    pub(crate) fn new(p: StageParts) -> Self {
        let part = p.tones.sequence.part(p.step);
        let settings = p.adjust.apply(&p.tones.settings[part]);
        let trim = p.setup.trim * p.adjust.input_gain();
        let mut rig = Rig::new(build(&settings, p.rate, &p.irs), trim, p.rate);
        rig.set_bypass(p.adjust.bypass);
        rig.set_mute(p.setup.mute);
        rig.start_listening(listening(&p.setup, p.offline));
        p.shared.latency.store(rig.latency() as u32, Relaxed);
        Self {
            rig,
            rate: p.rate,
            tones: p.tones,
            step: p.step,
            turn: 0,
            playing: Some(part),
            ready: [const { None }; MAX_PARTS],
            requested: [false; MAX_PARTS],
            recording: None,
            setup: p.setup,
            adjust: p.adjust,
            stale: true,
            offline: p.offline,
            commands: p.commands,
            messages: p.messages,
            waiting: [const { None }; 16],
            tap: p.tap,
            shared: p.shared,
            irs: p.irs,
        }
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Delay in samples, for the host.
    pub fn latency(&self) -> usize {
        self.rig.latency()
    }

    /// Offline rendering waits for new tones instead of playing on with the old one. This is
    /// the only mode in which [`Self::process`] may allocate.
    pub fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
        self.rig.set_listening(listening(&self.setup, offline));
    }

    /// Position in the song, counted from 0.
    pub fn step(&self) -> usize {
        self.step as usize
    }

    pub fn set_adjust(&mut self, adjust: Adjust) {
        if adjust != self.adjust {
            self.adjust = adjust;
            self.rig.set_bypass(adjust.bypass);
            self.rig.set_trim(self.setup.trim * adjust.input_gain());
            self.stale = true;
        }
    }

    /// Moves to a step of the song with the next block.
    pub fn go_to(&mut self, step: usize) {
        let step = step.min(self.tones.sequence.len as usize - 1) as u8;
        if step != self.step {
            self.step = step;
            self.stale = true;
            let turn = self.turn;
            self.send(Message::Step { step, turn });
        }
    }

    pub fn midi(&mut self, trigger: Trigger) {
        let bound = self
            .setup
            .bindings
            .iter()
            .flatten()
            .find(|b| b.source == trigger.source)
            .copied();
        let step = self.step as usize;
        match action_for(trigger, bound.as_slice()) {
            Some(Action::Next) => self.go_to(step + 1),
            Some(Action::Previous) => self.go_to(step.saturating_sub(1)),
            Some(Action::Step(n)) if (n as usize) < self.tones.sequence.len as usize => {
                self.go_to(n as usize);
            }
            _ => {}
        }
        self.send(Message::Midi(trigger));
    }

    /// Processes one block of any size. All slices have the same length.
    pub fn process(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32]) {
        let started = Instant::now();
        self.receive();
        self.follow();
        if self.shared.listening.load(Relaxed) {
            self.listen(input);
        }
        self.rig.process(input, left, right);
        while let Some(chain) = self.rig.take_retired() {
            self.send(Message::Retired(chain));
        }
        self.play_recording(left, right);
        self.publish(input.len(), started);
    }

    fn play_recording(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.offline {
            // It is for the ear and must not get into a file.
            return self.retire_recording();
        }
        let Some(recording) = &mut self.recording else {
            return;
        };
        let gain = db_to_gain(self.adjust.get(Control::Volume) as f64) as f32;
        if recording.add(left, right, gain, self.rate) {
            self.shared.played.store(recording.next as u64, Relaxed);
        } else {
            self.retire_recording();
        }
    }

    fn retire_recording(&mut self) {
        if let Some(old) = self.recording.take() {
            self.send(Message::RetiredRecording(old));
            self.shared.played.store(NOT_PLAYING, Relaxed);
        }
    }

    fn receive(&mut self) {
        while let Ok(command) = self.commands.pop() {
            self.stale = true;
            match command {
                Command::Load {
                    tones,
                    step,
                    turn,
                    chain,
                } => {
                    self.turn = turn;
                    let old = std::mem::replace(&mut self.tones, tones);
                    self.send(Message::RetiredTones(old));
                    for part in 0..MAX_PARTS {
                        self.retire_ready(part);
                        self.requested[part] = false;
                    }
                    self.step = step.min(self.tones.sequence.len - 1);
                    self.playing = None;
                    self.ready[self.tones.sequence.part(self.step)] = chain;
                }
                Command::Tone { part, settings } => {
                    if let Some(slot) = self.tones.settings.get_mut(part as usize) {
                        *slot = settings;
                    }
                }
                Command::Sequence {
                    sequence,
                    step,
                    turn,
                } => {
                    self.turn = turn;
                    self.tones.sequence = sequence;
                    self.step = step.min(sequence.len - 1);
                }
                Command::Go { step, turn } => {
                    self.turn = turn;
                    self.step = step.min(self.tones.sequence.len - 1);
                }
                Command::Setup(setup) => {
                    self.rig.set_trim(setup.trim * self.adjust.input_gain());
                    self.rig.set_mute(setup.mute);
                    self.rig.set_listening(listening(&setup, self.offline));
                    self.setup = setup;
                }
                Command::Play(Some(recording)) => {
                    self.retire_recording();
                    self.recording = Some(recording);
                    self.shared.played.store(0, Relaxed);
                }
                Command::Play(None) => {
                    if let Some(recording) = &mut self.recording {
                        recording.stopping = true;
                    }
                }
                Command::Ready { part, chain } => {
                    let part = part as usize;
                    if part < MAX_PARTS {
                        self.requested[part] = false;
                        self.retire_ready(part);
                        self.ready[part] = Some(chain);
                    } else {
                        self.send(Message::Retired(chain));
                    }
                }
            }
        }
    }

    fn wanted(&self, part: usize) -> ChainSettings {
        self.adjust.apply(&self.tones.settings[part])
    }

    /// Brings the rig to the current step and settings, as far as chains are ready.
    fn follow(&mut self) {
        if !self.stale {
            return;
        }
        let part = self.tones.sequence.part(self.step);
        let wanted = self.wanted(part);
        let settled =
            (self.playing == Some(part) && self.rig.update(&wanted)) || self.switch(part, &wanted);
        // Chains for all other steps, nearest first, so that every one of them is at hand.
        let mut all_there = true;
        let len = self.tones.sequence.len;
        for distance in 0..len {
            let steps = [
                self.step.checked_add(distance),
                self.step.checked_sub(distance),
            ];
            for step in steps.into_iter().flatten().filter(|s| *s < len) {
                let part = self.tones.sequence.part(step);
                all_there &= self.prepare(part);
            }
        }
        for part in 0..MAX_PARTS {
            if !self.tones.sequence.contains(part) {
                self.retire_ready(part);
            }
        }
        self.stale = !(settled && all_there);
    }

    fn switch(&mut self, part: usize, wanted: &ChainSettings) -> bool {
        if self.offline && !self.ready[part].as_ref().is_some_and(|c| c.accepts(wanted)) {
            self.retire_ready(part);
            self.ready[part] = Some(build(wanted, self.rate, &self.irs));
        }
        let Some(mut chain) = self.ready[part].take() else {
            return false;
        };
        if !chain.accepts(wanted) {
            // Built for settings that have changed in the meantime. `prepare` asks again.
            self.send(Message::Retired(chain));
            return false;
        }
        chain.update(wanted);
        match self.rig.switch(chain) {
            Ok(()) => {
                self.playing = Some(part);
                true
            }
            Err(chain) => {
                // The last switch is still under way; it takes a few milliseconds.
                self.ready[part] = Some(chain);
                false
            }
        }
    }

    /// Makes sure that a fitting chain waits for this part, or is on its way.
    fn prepare(&mut self, part: usize) -> bool {
        if self.offline {
            return true;
        }
        let wanted = self.wanted(part);
        if let Some(chain) = &self.ready[part] {
            if chain.accepts(&wanted) {
                return true;
            }
            self.retire_ready(part);
        }
        if !self.requested[part] {
            self.requested[part] = self
                .messages
                .push(Message::Build {
                    part: part as u8,
                    settings: wanted,
                })
                .is_ok();
        }
        false
    }

    fn retire_ready(&mut self, part: usize) {
        if let Some(chain) = self.ready[part].take() {
            self.send(Message::Retired(chain));
        }
    }

    /// Never drops anything that owns memory: freeing could block the audio thread.
    fn send(&mut self, message: Message) {
        self.send_waiting();
        if let Err(PushError::Full(message)) = self.messages.push(message) {
            match self.waiting.iter_mut().find(|w| w.is_none()) {
                Some(slot) => *slot = Some(message),
                // Hundreds of messages without anybody reading them: the session is gone.
                // Leaking is the only thing left that cannot disturb the sound.
                None => std::mem::forget(message),
            }
        }
    }

    fn send_waiting(&mut self) {
        for slot in &mut self.waiting {
            if let Some(message) = slot.take()
                && let Err(PushError::Full(message)) = self.messages.push(message)
            {
                *slot = Some(message);
                return;
            }
        }
    }

    fn listen(&mut self, input: &[f32]) {
        let room = self.tap.slots().min(input.len());
        if let Ok(mut chunk) = self.tap.write_chunk(room) {
            let (a, b) = chunk.as_mut_slices();
            let (first, second) = input[..room].split_at(a.len());
            a.copy_from_slice(first);
            b.copy_from_slice(second);
            chunk.commit_all();
        }
        self.shared
            .missed
            .fetch_add((input.len() - room) as u32, Relaxed);
    }

    fn publish(&mut self, samples: usize, started: Instant) {
        let m = self.rig.take_meters();
        self.shared.input.raise(m.input);
        self.shared.volts.raise(m.volts);
        self.shared.output.raise(m.output);
        if m.limiting {
            self.shared.limiting.store(true, Relaxed);
        }
        self.shared.samples.fetch_add(samples as u64, Relaxed);
        if samples > 0 {
            let budget = samples as f64 / self.rate;
            let load = started.elapsed().as_secs_f64() / budget;
            self.shared.load.raise(load as f32);
        }
    }
}
