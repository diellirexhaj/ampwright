//! The thread behind the scenes: builds chains, measures loudness, frees memory that the audio
//! side hands back, and keeps the meters.

use crate::midi::{Action, action_for};
use crate::session::{Inner, TunerTarget};
use crate::shared::{MeterView, SILENCE_DB};
use crate::stage::{Command, Message, build};
use ampwright_engine::dsp::gain_to_db;
use ampwright_engine::loudness::measure;
use ampwright_engine::model::ChainSettings;
use ampwright_engine::synth::Phrase;
use ampwright_engine::tuner::Tuner;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};

/// Length of the test phrase for tones without a stored loudness. Short, because the player is
/// waiting for the tone.
const MEASURE_SECONDS: f64 = 2.4;
/// How often messages of the audio side are looked at while it is running.
const PACE: Duration = Duration::from_millis(10);
const SLOW_PACE: Duration = Duration::from_millis(200);
/// Every step of the meters draws the whole window, which costs more than the amp.
const METER_PACE: Duration = Duration::from_millis(50);
const CLIP_HOLD: Duration = Duration::from_secs(3);

pub(crate) fn run(inner: &Inner, stop: &AtomicBool) {
    let mut meters = Meters::new();
    let mut ear = Ear::default();
    while !stop.load(Relaxed) {
        collect(inner, &mut ear);
        let busy = answer(inner) | send_song(inner) | measure_one(inner, false);
        let running = meters.update(inner);
        if busy {
            continue;
        }
        let linked = inner.lock().link.is_some();
        match (linked, running) {
            (false, _) => thread::park(),
            (true, true) => thread::park_timeout(PACE),
            // The host has paused; new work wakes this thread up at once.
            (true, false) => thread::park_timeout(SLOW_PACE),
        }
    }
}

/// Takes over the input that the audio side has recorded, for the calibration and the tuner.
fn collect(inner: &Inner, ear: &mut Ear) {
    if !inner.shared.listening.load(Relaxed) {
        ear.tuner = None;
        return;
    }
    ear.input.clear();
    let (target, rate, a4_hz) = {
        let mut state = inner.lock();
        let state = &mut *state;
        let Some(link) = &mut state.link else { return };
        let count = link.tap.slots();
        if let Ok(chunk) = link.tap.read_chunk(count) {
            let (a, b) = chunk.as_slices();
            ear.input.extend_from_slice(a);
            ear.input.extend_from_slice(b);
            chunk.commit_all();
        }
        if state.collecting {
            state.heard.extend_from_slice(&ear.input);
            // Old samples go in large pieces, so that the rest is not moved all the time.
            let keep = (state.keep_heard * link.rate) as usize;
            if state.heard.len() > 2 * keep {
                state.heard.drain(..state.heard.len() - keep);
            }
        }
        (state.tuning.clone(), link.rate, state.prefs.a4_hz)
    };
    // The tuner calculates without the lock, so that nobody waits for it.
    let Some(target) = target else {
        ear.tuner = None;
        return;
    };
    let wanted = (target, rate, a4_hz);
    let known = ear.tuner.as_ref().is_some_and(|(old, _)| *old == wanted);
    if !known {
        let mut tuner = match ear.tuner.take() {
            Some((old, tuner)) if old.1 == rate => tuner,
            _ => Tuner::new(rate),
        };
        tuner.set_target(&wanted.0.strings, wanted.0.only, a4_hz);
        ear.tuner = Some((wanted, tuner));
    }
    let Some((wanted, tuner)) = &mut ear.tuner else {
        return;
    };
    if tuner.push(&ear.input) {
        let mut state = inner.lock();
        // Switched off or changed in the meantime: then this belongs to the old target.
        if state.tuning.as_ref() == Some(&wanted.0) {
            state.reading = tuner.reading();
            drop(state);
            inner.wake();
        }
    }
}

/// What listens to the input, and its working memory.
#[derive(Default)]
struct Ear {
    input: Vec<f32>,
    /// With what it was set to: target, sample rate and concert pitch.
    tuner: Option<((TunerTarget, f64, f64), Tuner)>,
}

/// Handles what the audio side has sent. Returns true if there was anything.
fn answer(inner: &Inner) -> bool {
    let mut builds: Vec<(u8, ChainSettings)> = Vec::new();
    let mut retired = Vec::new();
    let mut changed = false;
    let rate = {
        let mut state = inner.lock();
        let Some(link) = &mut state.link else {
            return false;
        };
        let rate = link.rate;
        let mut steps = None;
        let mut triggers = Vec::new();
        while let Ok(message) = link.messages.pop() {
            match message {
                Message::Build { part, settings } => builds.push((part, settings)),
                Message::Step { step, turn } if turn == link.turn => steps = Some(step as usize),
                Message::Step { .. } => {}
                Message::Midi(trigger) => triggers.push(trigger),
                Message::Retired(_) | Message::RetiredTones(_) | Message::RetiredRecording(_) => {
                    retired.push(message)
                }
            }
        }
        if let Some(step) = steps
            && step < state.performance.sequence.len()
            // A step that the player has chosen in the meantime wins.
            && !state.dirty.step
            && !state.dirty.load
        {
            state.performance.step = step;
            changed = true;
        }
        for trigger in triggers {
            state.last_midi = Some(trigger);
            changed = true;
            // The audio side changes parts by itself, and the bypass is up to the host.
            match action_for(trigger, &state.prefs.bindings) {
                Some(Action::Tuner) => state.tuner_requested = true,
                Some(Action::Sustain) => state.switch_sustain(),
                _ => {}
            }
        }
        state.flush();
        rate
    };
    // Freed here, outside the lock.
    let busy = !builds.is_empty() || !retired.is_empty();
    drop(retired);
    for (part, settings) in builds {
        let chain = build(&settings, rate, &inner.irs);
        let mut state = inner.lock();
        // A full queue is no problem: the audio side asks again when nothing arrives.
        state.push(Command::Ready { part, chain });
    }
    if changed {
        inner.wake();
    }
    busy
}

/// Sends a newly opened song once its first tone is measured.
fn send_song(inner: &Inner) -> bool {
    let (settings, rate, key) = {
        let state = inner.lock();
        let Some(link) = state.link.as_ref().filter(|_| state.dirty.load) else {
            return false;
        };
        let index = state.performance.current_index();
        let Some(settings) = state.settings_for(index) else {
            return false;
        };
        (settings, link.rate, state.performance.preset.key.clone())
    };
    let chain = build(&settings, rate, &inner.irs);
    let mut state = inner.lock();
    let index = state.performance.current_index();
    // The player may have clicked on; then the next round does it with the new song.
    let same = state.performance.preset.key == key && state.settings_for(index) == Some(settings);
    if !same {
        return true;
    }
    if let Some(tones) = state.tones() {
        let step = state.performance.step as u8;
        let load = Command::Load {
            tones,
            step,
            turn: state.next_turn(),
            chain: Some(chain),
        };
        if state.push(load) {
            state.dirty.load = false;
            state.dirty.tones = 0;
            state.dirty.sequence = false;
            state.dirty.step = false;
            state.flush();
        }
    }
    drop(state);
    inner.wake();
    false
}

/// Measures the loudness of one part that has none, the current one first. Unless they are
/// `urgent`, the others wait until the tuner is off, because its display would stutter.
pub(crate) fn measure_one(inner: &Inner, urgent: bool) -> bool {
    let (index, chain, id, phrase) = {
        let state = inner.lock();
        let p = &state.performance;
        let current = p.current_index();
        let unknown = |i: &usize| p.parts[*i].makeup_db.is_none();
        let Some(index) = Some(current).filter(unknown).or_else(|| {
            let mut parts = 0..p.parts.len();
            parts.find(|i| (urgent || state.tuning.is_none()) && unknown(i))
        }) else {
            return false;
        };
        (
            index,
            p.parts[index].part.chain,
            p.parts[index].part.id.clone(),
            p.parts[index].part.role.phrase(),
        )
    };
    let db = if chain.cab.user_ir != 0 {
        measure_with_ir(&chain, phrase)
    } else {
        measure(&chain, phrase, MEASURE_SECONDS)
    };
    let mut state = inner.lock();
    if let Some(part) = state.performance.parts.get_mut(index)
        && part.part.id == id
    {
        // Turning a knob during the measurement changes little. Another amp clears the value
        // again, and then this result belongs to the old one.
        if crate::session::same_loudness_group(&part.part.chain, &chain) {
            part.makeup_db = Some(db);
            state.dirty.tones |= 1 << index;
            state.flush();
        }
    }
    drop(state);
    inner.wake();
    true
}

/// The player's own impulse response replaces the generated cabinet, which is brought to the
/// same average level, so the measurement without it is a fair estimate.
fn measure_with_ir(chain: &ChainSettings, phrase: Phrase) -> f32 {
    let mut without = *chain;
    without.cab.user_ir = 0;
    measure(&without, phrase, MEASURE_SECONDS)
}

struct Meters {
    view: MeterView,
    last: Instant,
    samples: u64,
    clipped_at: Option<Instant>,
    /// When the sample counter last moved.
    moved: Option<Instant>,
}

impl Meters {
    fn new() -> Self {
        Self {
            view: MeterView::default(),
            last: Instant::now(),
            samples: 0,
            clipped_at: None,
            moved: None,
        }
    }

    /// Returns whether audio is running.
    fn update(&mut self, inner: &Inner) -> bool {
        let now = Instant::now();
        let elapsed = now - self.last;
        if elapsed < METER_PACE {
            return self.view.running;
        }
        self.last = now;
        let shared = &inner.shared;
        let samples = shared.samples.load(Relaxed);
        if samples != self.samples {
            self.samples = samples;
            self.moved = Some(now);
        }
        let running = self
            .moved
            .is_some_and(|t| now - t < Duration::from_millis(500));
        let input = shared.input.take();
        if input >= 0.9985 {
            self.clipped_at = Some(now);
        }
        // 24 dB per second is quick enough to follow playing and slow enough to read.
        let fall = 24.0 * elapsed.as_secs_f32();
        let meter = |old: f32, peak: f32| {
            (gain_to_db(peak as f64) as f32)
                .max(old - fall)
                .max(SILENCE_DB)
        };
        let old = self.view;
        let view = MeterView {
            input_db: meter(old.input_db, input),
            volts_db: meter(old.volts_db, shared.volts.take()),
            output_db: meter(old.output_db, shared.output.take()),
            limiting: shared.limiting.swap(false, Relaxed),
            clipped: self.clipped_at.is_some_and(|t| now - t < CLIP_HOLD),
            load: shared.load.take().max(old.load * 0.97),
            running,
        };
        // Nobody can see a change of a tenth of a decibel, so the window may stay asleep.
        let moved = |a: f32, b: f32| (a - b).abs() >= 0.2;
        let visible = moved(view.input_db, old.input_db)
            || moved(view.output_db, old.output_db)
            || moved(view.volts_db, old.volts_db)
            || (view.limiting, view.clipped, view.running)
                != (old.limiting, old.clipped, old.running);
        if visible {
            self.view = view;
            inner.lock().meters = view;
            inner.wake();
        }
        running
    }
}
