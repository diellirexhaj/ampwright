//! The control side of a session.

use crate::adjust::{Adjust, Control};
use crate::backstage;
use crate::files::{self, Interface, Interfaces, Prefs, SongPrefs, Songs, SoundAs};
use crate::guitar::{Guitar, Voice};
use crate::irs::{IrError, IrStore};
use crate::midi::{Action, Trigger, action_for};
use crate::paths::Paths;
use crate::shared::{MeterView, NOT_PLAYING, Shared};
use crate::stage::{
    Command, MAX_BINDINGS, MAX_PARTS, MAX_STEPS, Message, Recording, Sequence, Setup, Stage,
    StageParts, Tones, Turn,
};
use ampwright_engine::dsp::db_to_gain;
use ampwright_engine::dsp::resample::resample;
use ampwright_engine::listening::LOUD;
use ampwright_engine::loudness::{TARGET_LUFS, integrated_lufs, makeup_db};
use ampwright_engine::model::{ChainSettings, Pickup};
use ampwright_engine::pickup::strum_volts;
use ampwright_engine::tuner::Reading;
use ampwright_engine::tuning::{Difference, Tuning};
use ampwright_presets::{
    Confidence, Library, License, Origin, Part, Preset, ToneInfo, load_folder, read, save, slug,
    stored_makeup_db, write,
};
use rtrb::{Consumer, Producer, RingBuffer};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle, Thread};
use std::time::Instant;

/// One part with the player's changes.
#[derive(Clone, Debug, PartialEq)]
pub struct PartState {
    pub part: Part,
    /// Loudness correction. Unknown until it has been measured; the part is not played before.
    pub makeup_db: Option<f32>,
    /// Pickup setting chosen by hand for this part (an index into the guitar's voices).
    pub voice: Option<usize>,
}

/// The song or tone on stage.
#[derive(Clone, Debug)]
pub struct Performance {
    /// As it is stored in the library.
    pub preset: Arc<Preset>,
    pub parts: Vec<PartState>,
    /// Indexes into `parts`, in playing order. Never empty.
    pub sequence: Vec<usize>,
    pub step: usize,
}

impl Performance {
    pub fn new(preset: Arc<Preset>) -> Self {
        let parts: Vec<PartState> = preset
            .parts
            .iter()
            .take(MAX_PARTS)
            .map(|part| PartState {
                part: part.clone(),
                makeup_db: stored_makeup_db(&preset.key, part),
                voice: None,
            })
            .collect();
        Self {
            sequence: (0..parts.len()).collect(),
            parts,
            preset,
            step: 0,
        }
    }

    /// Index of the part that is on.
    pub fn current_index(&self) -> usize {
        self.sequence[self.step.min(self.sequence.len() - 1)]
    }

    pub fn current(&self) -> &PartState {
        &self.parts[self.current_index()]
    }

    /// True when a part differs from the stored preset.
    pub fn is_edited(&self, index: usize) -> bool {
        let now = &self.parts[index].part;
        self.preset.parts.get(index).is_none_or(|stored| {
            // The number of a loaded impulse response means nothing by itself; its name does.
            let mut stored = stored.clone();
            stored.chain.cab.user_ir = now.chain.cab.user_ir;
            stored != *now
        })
    }

    fn ids(&self) -> Vec<String> {
        self.sequence
            .iter()
            .map(|i| self.parts[*i].part.id.clone())
            .collect()
    }

    /// Takes part ids; unknown ones are skipped.
    fn set_sequence_by_ids(&mut self, ids: &[String]) {
        let sequence: Vec<usize> = ids
            .iter()
            .filter_map(|id| self.parts.iter().position(|p| p.part.id == *id))
            .take(MAX_STEPS)
            .collect();
        if !sequence.is_empty() {
            self.sequence = sequence;
        }
    }
}

/// What still has to be sent to the audio side.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Dirty {
    /// A new song; everything else waits for it.
    pub load: bool,
    pub tones: u32,
    pub sequence: bool,
    pub step: bool,
    pub setup: bool,
}

/// The queues to the audio side.
pub(crate) struct Link {
    pub commands: Producer<Command>,
    pub messages: Consumer<Message>,
    pub tap: Consumer<f32>,
    pub rate: f64,
    /// Of the last command that contained a step.
    pub turn: Turn,
}

/// How the guitar gets into another tuning, see [`State::retuning`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retuning {
    pub wanted: Tuning,
    /// What the app does: it moves all strings by this many semitones.
    pub shift: i32,
    /// What is left to the player, as a sentence, for example "Tune your low E down to D."
    /// Single strings cannot be moved: the strings arrive mixed, and even a lone note is only
    /// known to be on the lowest string after about 15 ms.
    pub by_hand: Option<String>,
}

/// Shifts that the app offers. The chord test in `ampwright_engine::pitch` covers them.
const SHIFTS: std::ops::RangeInclusive<i32> = -7..=5;

/// What the tuner compares the strings with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TunerTarget {
    pub strings: Vec<u8>,
    pub only: Option<usize>,
}

/// Everything an interface may want to show.
pub struct State {
    pub library: Library,
    pub performance: Performance,
    pub prefs: Prefs,
    pub guitars: Vec<Guitar>,
    /// Index into `guitars`; without a guitar, pickup matching does nothing.
    pub guitar: Option<usize>,
    /// Name of the interface in use, and what is known about it.
    pub interface_name: String,
    pub interface: Interface,
    pub muted: bool,
    pub meters: MeterView,
    /// The latest MIDI message, for "learn".
    pub last_midi: Option<Trigger>,
    /// Things that went wrong and that the player should know, oldest first.
    pub notices: Vec<String>,
    /// Adjustments of the app. The plugin keeps its own in host parameters.
    pub adjust: Adjust,
    /// When the input level of the interface was moved last, until that is written down.
    pub level_moved: Option<Instant>,
    /// Set by a foot switch, taken by the interface.
    pub tuner_requested: bool,
    /// Parts whose sustainer was switched while playing, one bit each. That is no edit of the
    /// tone.
    pub(crate) sustain_switched: u32,
    /// What came in while listening, see [`Session::listen`].
    pub(crate) heard: Vec<f32>,
    pub(crate) keep_heard: f64,
    pub(crate) collecting: bool,
    /// What the tuner listens for while it is on, and what it shows.
    pub(crate) tuning: Option<TunerTarget>,
    pub(crate) reading: Option<Reading>,
    pub(crate) songs: Songs,
    pub(crate) dirty: Dirty,
    pub(crate) link: Option<Link>,
}

impl State {
    /// Replaces the song. The thread behind the scenes sends it to the audio side.
    fn show(&mut self, performance: Performance) {
        self.sustain_switched = 0;
        self.performance = performance;
        self.dirty = Dirty {
            load: true,
            setup: self.dirty.setup,
            ..Dirty::default()
        };
    }

    /// Drops input that was recorded before anybody asked for it.
    fn forget_input(&mut self) {
        if let Some(link) = &mut self.link {
            let old = link.tap.slots();
            if let Ok(chunk) = link.tap.read_chunk(old) {
                chunk.commit_all();
            }
        }
    }

    /// The pickup setting that the player should use for a part.
    pub fn voice_for(&self, index: usize) -> Option<usize> {
        let guitar = &self.guitars[self.guitar?];
        let part = self.performance.parts.get(index)?;
        part.voice
            .filter(|v| *v < guitar.voices.len())
            .or_else(|| guitar.best_voice(part.part.pickup()))
    }

    pub fn active_guitar(&self) -> Option<&Guitar> {
        self.guitars.get(self.guitar?)
    }

    /// The pickup that is being played for a part, if a guitar is chosen.
    pub fn source_for(&self, index: usize) -> Option<Pickup> {
        self.played_voice(index).map(Voice::pickup)
    }

    fn played_voice(&self, index: usize) -> Option<&Voice> {
        let voice = self.voice_for(index)?;
        self.active_guitar()?.voices.get(voice)
    }

    /// Whether the sustainer is on for a part: as the tone says, unless it was switched.
    pub fn sustains(&self, index: usize) -> bool {
        let part = self.performance.parts.get(index);
        let on = part.is_some_and(|p| p.part.chain.sustain.on);
        on != (self.sustain_switched & (1 << index) != 0)
    }

    pub(crate) fn switch_sustain(&mut self) {
        let part = 1 << self.performance.current_index();
        self.sustain_switched ^= part;
        self.dirty.tones |= part;
    }

    /// What has to happen so that a part comes out in the tuning chosen in
    /// [`Prefs::sound_as`]. `None` when the guitar already is in it, when nothing was chosen,
    /// or when the tuning of the song is not known. A capo stays where it is: on the guitar.
    pub fn retuning(&self, index: usize) -> Option<Retuning> {
        let wanted = match &self.prefs.sound_as {
            SoundAs::Guitar => return None,
            SoundAs::Song => {
                let preset = &self.performance.preset;
                let (name, _capo) = preset.tuning_of(&self.performance.parts.get(index)?.part);
                Tuning::parse(name.as_deref()?)?
            }
            SoundAs::Tuning(name) => Tuning::parse(name)?,
        };
        let strings = self
            .active_guitar()
            .map_or_else(Tuning::standard, Guitar::strings);
        let (needed, has) = (wanted.strings.len(), strings.strings.len());
        let too_far = format!(
            "{} is too far away for the app. Tune the guitar itself: {}.",
            wanted.name,
            wanted.notes()
        );
        let (shift, by_hand) = match strings.difference(&wanted) {
            Difference::Even(0) => return None,
            _ if needed != has => {
                let text = format!("{} is for {needed} strings, yours has {has}.", wanted.name);
                (0, Some(text))
            }
            Difference::Even(shift) | Difference::Uneven { shift, .. }
                if SHIFTS.contains(&shift) =>
            {
                (shift, strings.instructions(&wanted))
            }
            _ => (0, Some(too_far)),
        };
        Some(Retuning {
            wanted,
            shift,
            by_hand,
        })
    }

    /// The complete settings for the engine, or `None` while the loudness is unknown.
    pub fn settings_for(&self, index: usize) -> Option<ChainSettings> {
        let part = &self.performance.parts[index];
        let mut s = part.part.chain;
        s.makeup_db = part.makeup_db?;
        s.sustain.on = self.sustains(index);
        if let Some(voice) = self.played_voice(index) {
            s.pickup.source = voice.pickup();
            s.pickup.offset_db = voice.offset_db();
        } else {
            s.pickup.source = s.pickup.target;
        }
        s.volume.full_volts = self.full_volts(index);
        s.retune = self.retuning(index).map_or(0.0, |r| r.shift as f32);
        Some(s)
    }

    /// Peak of a hard strum with everything up, for a fuzz that follows the volume knob of the
    /// guitar. Without a chosen guitar and a measured interface, a low level could mean
    /// anything, so then it is 0 and nothing is followed.
    fn full_volts(&self, index: usize) -> f32 {
        if !(self.prefs.fuzz_follows_guitar && self.interface.measured) {
            return 0.0;
        }
        self.played_voice(index).map_or(0.0, |voice| {
            (strum_volts(voice.pickup()) * db_to_gain(voice.offset_db() as f64)) as f32
        })
    }

    pub(crate) fn setup(&self) -> Setup {
        let mut bindings = [None; MAX_BINDINGS];
        for (slot, binding) in bindings.iter_mut().zip(&self.prefs.bindings) {
            *slot = Some(*binding);
        }
        Setup {
            trim: self.interface.volts_at_full_scale as f32,
            mute: self.muted,
            listening: if self.prefs.listening_on {
                self.prefs.listening_level as f64
            } else {
                LOUD
            },
            bindings,
        }
    }

    /// All tones as the audio side needs them, once the current one is known. Parts that are
    /// still being measured are filled in later.
    pub(crate) fn tones(&self) -> Option<Box<Tones>> {
        self.settings_for(self.performance.current_index())?;
        let mut settings = [ChainSettings::default(); MAX_PARTS];
        for (i, slot) in settings
            .iter_mut()
            .enumerate()
            .take(self.performance.parts.len())
        {
            if let Some(s) = self.settings_for(i) {
                *slot = s;
            }
        }
        Some(Box::new(Tones {
            settings,
            sequence: Sequence::new(&self.performance.sequence),
        }))
    }

    /// Sends what has changed. Whatever does not fit into the queue stays marked for the next
    /// time. A new song needs a chain and is sent by the thread behind the scenes.
    pub(crate) fn flush(&mut self) {
        if self.dirty.load || self.link.is_none() {
            return;
        }
        if self.dirty.sequence {
            let sequence = Sequence::new(&self.performance.sequence);
            let step = self.performance.step as u8;
            let turn = self.next_turn();
            if self.push(Command::Sequence {
                sequence,
                step,
                turn,
            }) {
                self.dirty.sequence = false;
                self.dirty.step = false;
            }
        }
        while self.dirty.tones != 0 {
            let index = self.dirty.tones.trailing_zeros() as usize;
            if let Some(settings) = self.settings_for(index) {
                let part = index as u8;
                if !self.push(Command::Tone { part, settings }) {
                    break;
                }
            }
            // An unmeasured part is marked again when its loudness is known.
            self.dirty.tones &= !(1 << index);
        }
        if self.dirty.setup && self.push(Command::Setup(self.setup())) {
            self.dirty.setup = false;
        }
        if self.dirty.step {
            let step = self.performance.step as u8;
            let turn = self.next_turn();
            if self.push(Command::Go { step, turn }) {
                self.dirty.step = false;
            }
        }
    }

    pub(crate) fn next_turn(&mut self) -> Turn {
        self.link.as_mut().map_or(0, |link| {
            link.turn = link.turn.wrapping_add(1);
            link.turn
        })
    }

    pub(crate) fn push(&mut self, command: Command) -> bool {
        self.link
            .as_mut()
            .is_some_and(|link| link.commands.push(command).is_ok())
    }

    pub(crate) fn notice(&mut self, text: String) {
        // The same problem again does not need another line.
        if self.notices.last() != Some(&text) {
            self.notices.push(text);
        }
        if self.notices.len() > 50 {
            self.notices.remove(0);
        }
    }

    fn mark_all_tones(&mut self) {
        self.dirty.tones |= (1u64 << self.performance.parts.len()).wrapping_sub(1) as u32;
    }
}

pub(crate) type Wake = Box<dyn Fn() + Send>;

pub(crate) struct Inner {
    pub state: Mutex<State>,
    pub shared: Arc<Shared>,
    pub irs: Arc<IrStore>,
    pub paths: Paths,
    /// Called when something changed that an interface may show.
    pub wake: Mutex<Option<Wake>>,
}

impl Inner {
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn wake(&self) {
        let wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(wake) = &*wake {
            wake();
        }
    }
}

struct Worker {
    handle: Option<JoinHandle<()>>,
    thread: Thread,
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        self.thread.unpark();
        if let Some(handle) = self.handle.take()
            && handle.thread().id() != thread::current().id()
        {
            let _ = handle.join();
        }
    }
}

/// What an interface talks to. Clones share the same state.
#[derive(Clone)]
pub struct Session {
    pub(crate) inner: Arc<Inner>,
    worker: Arc<Worker>,
}

/// Everything the player types in when saving a tone.
#[derive(Clone, Debug, Default)]
pub struct SaveTone {
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub license: License,
    /// Save all parts of the song instead of only the current one.
    pub all_parts: bool,
}

impl Session {
    /// Reads the player's files and starts the thread behind the scenes.
    pub fn new(paths: Paths) -> Self {
        let mut notices = Vec::new();
        let mut keep = |e: String| notices.push(e);
        let prefs: Prefs = files::load(paths.prefs().as_deref()).unwrap_or_else(|e| {
            keep(e);
            Prefs::default()
        });
        let songs: Songs = files::load(paths.songs().as_deref()).unwrap_or_else(|e| {
            keep(e);
            Songs::default()
        });
        let guitars = load_guitars(paths.guitars().as_deref(), &mut keep);
        let library = Library::open(paths.tones().as_deref());
        for p in &library.problems {
            keep(format!("{}: {}", p.file.display(), p.message));
        }
        let first = prefs
            .last
            .as_deref()
            .and_then(|key| library.get(key))
            .or_else(|| library.get("styles/edge-of-breakup"))
            .or_else(|| library.presets.first())
            .cloned()
            .expect("the built-in library is never empty");
        let guitar = prefs
            .guitar
            .as_deref()
            .and_then(|name| guitars.iter().position(|g| slug(&g.name) == name));
        let mut state = State {
            performance: Performance::new(first),
            library,
            prefs,
            guitars,
            guitar,
            interface_name: String::new(),
            interface: Interface::default(),
            muted: false,
            meters: MeterView::default(),
            last_midi: None,
            notices,
            adjust: Adjust::default(),
            level_moved: None,
            tuner_requested: false,
            sustain_switched: 0,
            heard: Vec::new(),
            keep_heard: 0.0,
            collecting: false,
            tuning: None,
            reading: None,
            songs,
            dirty: Dirty::default(),
            link: None,
        };
        recall_song(&mut state);
        let inner = Arc::new(Inner {
            state: Mutex::new(state),
            shared: Arc::default(),
            irs: Arc::default(),
            paths,
            wake: Mutex::new(None),
        });
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handle = {
            let (inner, stop) = (inner.clone(), stop.clone());
            thread::Builder::new()
                .name("ampwright-backstage".into())
                .spawn(move || backstage::run(&inner, &stop))
                .expect("the system can start a thread")
        };
        let worker = Worker {
            thread: handle.thread().clone(),
            handle: Some(handle),
            stop,
        };
        let session = Self {
            inner,
            worker: Arc::new(worker),
        };
        let default_interface = session.read(|s| s.prefs.plugin_interface.clone());
        session.use_interface(default_interface.as_deref().unwrap_or("Host audio"));
        session.load_irs();
        session
    }

    /// Looks at the state. Keep it short: everything else waits meanwhile, except the audio.
    pub fn read<R>(&self, f: impl FnOnce(&State) -> R) -> R {
        f(&self.inner.lock())
    }

    /// Changes the state and sends the consequences to the audio side.
    fn change<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        let result = {
            let mut state = self.inner.lock();
            let result = f(&mut state);
            state.flush();
            result
        };
        self.worker.thread.unpark();
        result
    }

    /// Sets the function that is called when something visible changed.
    pub fn on_change(&self, wake: impl Fn() + Send + 'static) {
        *self
            .inner
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Box::new(wake));
    }

    pub fn paths(&self) -> &Paths {
        &self.inner.paths
    }

    // ----- audio -----

    /// Creates the audio side with the current tone ready to play. An earlier one keeps
    /// sounding as it was but no longer hears about changes.
    pub fn start(&self, rate: f64, adjust: Adjust, offline: bool) -> Stage {
        // The host may be waiting, so only the first tone is measured here. Offline rendering
        // has the time to do it properly.
        let missing = |s: &State| match offline {
            true => s.performance.parts.iter().any(|p| p.makeup_db.is_none()),
            false => s.performance.current().makeup_db.is_none(),
        };
        while self.read(missing) && backstage::measure_one(&self.inner, true) {}
        let (commands, command_queue) = RingBuffer::new(256);
        let (message_queue, messages) = RingBuffer::new(256);
        // Half a second at the highest rate.
        let (tap_queue, tap) = RingBuffer::new(1 << 17);
        let mut state = self.inner.lock();
        let parts = StageParts {
            tones: state.tones().expect("settled above"),
            step: state.performance.step as u8,
            setup: state.setup(),
            adjust,
            rate,
            offline,
            commands: command_queue,
            messages: message_queue,
            tap: tap_queue,
            shared: self.inner.shared.clone(),
            irs: self.inner.irs.clone(),
        };
        self.inner.shared.played.store(NOT_PLAYING, Relaxed);
        state.dirty = Dirty::default();
        state.link = Some(Link {
            commands,
            messages,
            tap,
            rate,
            turn: 0,
        });
        drop(state);
        let stage = Stage::new(parts);
        self.worker.thread.unpark();
        stage
    }

    /// Starts to collect the raw input for calibration, and keeps at least the
    /// last `seconds` of it. Whatever was collected before is dropped.
    pub fn listen(&self, seconds: f64) {
        self.inner.shared.missed.store(0, Relaxed);
        self.change(|s| {
            s.heard.clear();
            s.keep_heard = seconds;
            s.collecting = true;
            s.forget_input();
            self.inner.shared.listening.store(true, Relaxed);
        });
    }

    pub fn stop_listening(&self) {
        self.change(|s| {
            s.collecting = false;
            s.heard = Vec::new();
            let wanted = s.tuning.is_some();
            self.inner.shared.listening.store(wanted, Relaxed);
        });
    }

    /// Looks at the collected input and its sample rate. `None` when no audio is running.
    pub fn heard<R>(&self, f: impl FnOnce(&[f32], f64) -> R) -> Option<R> {
        self.read(|s| Some(f(&s.heard, s.link.as_ref()?.rate)))
    }

    // ----- tuner -----

    /// Switches the tuner on, or changes what it listens for. It hears the raw input, so it
    /// works whatever the amp does, muted or not. Without a tuning it names the nearest of all
    /// notes. `only` pins one string: far below its note, a string is closer to its neighbour.
    /// Concert pitch comes from [`Prefs::a4_hz`]. One string at a time.
    pub fn start_tuner(&self, tuning: Option<&Tuning>, only: Option<usize>) {
        let target = TunerTarget {
            strings: tuning.map_or(Vec::new(), |t| t.strings.clone()),
            only,
        };
        self.change(|s| {
            if s.tuning.is_none() && !s.collecting {
                s.forget_input();
            }
            if s.tuning.as_ref() != Some(&target) {
                s.reading = None;
            }
            s.tuning = Some(target);
            self.inner.shared.listening.store(true, Relaxed);
        });
    }

    pub fn stop_tuner(&self) {
        self.change(|s| {
            s.tuning = None;
            s.reading = None;
            self.inner.shared.listening.store(s.collecting, Relaxed);
        });
    }

    /// What the tuner shows. `None` when no note sounds or the tuner is off. Every new reading
    /// calls the function given to [`Session::on_change`], about 25 times per second.
    pub fn tuner(&self) -> Option<Reading> {
        self.read(|s| s.reading)
    }

    // ----- songs and tones -----

    pub fn open(&self, preset: &Arc<Preset>, part: Option<usize>) {
        self.change(|s| {
            s.show(Performance::new(preset.clone()));
            recall_song(s);
            if let Some(part) = part
                && let Some(step) = s.performance.sequence.iter().position(|p| *p == part)
            {
                s.performance.step = step;
            }
        });
        self.load_irs();
        let key = preset.key.clone();
        self.save_prefs(|p| p.last = Some(key.clone()));
    }

    /// Plays a tone that is not in the library, or goes back to an earlier
    /// [`State::performance`] with everything the player had changed in it. The next start of
    /// the program does not come back to it.
    pub fn play_with(&self, performance: Performance) {
        self.change(|s| s.show(performance));
        self.load_irs();
    }

    // ----- comparing with a recording -----

    /// Lets a recording sound next to the amp, as loud as the tones are. Whatever sounded
    /// before stops. Without running audio nothing happens.
    pub fn play_recording(&self, left: &[f32], right: &[f32], rate: f64) {
        let Some(to) = self.read(|s| Some(s.link.as_ref()?.rate)) else {
            return;
        };
        let loudness = integrated_lufs(left, right, rate).unwrap_or(TARGET_LUFS);
        let gain = db_to_gain((TARGET_LUFS - loudness).clamp(-40.0, 40.0)) as f32;
        let ready = |x: &[f32]| -> Vec<f32> {
            let x = resample(x, rate, to);
            x.into_iter().map(|x| x * gain).collect()
        };
        let recording = Box::new(Recording::new(ready(left), ready(right)));
        self.change(|s| s.push(Command::Play(Some(recording))));
    }

    /// The samples behind [`Cab::user_ir`](ampwright_engine::model::Cab), for playing a tone
    /// outside of the stage.
    pub fn user_ir(&self, id: u32, rate: f64) -> Option<Arc<Vec<f32>>> {
        self.inner.irs.prepared(id, rate)
    }

    pub fn stop_recording(&self) {
        self.change(|s| s.push(Command::Play(None)));
    }

    /// Seconds of the recording that have sounded. `None` when none does.
    pub fn recording_at(&self) -> Option<f64> {
        let played = self.inner.shared.played.load(Relaxed);
        let rate = self.read(|s| Some(s.link.as_ref()?.rate))?;
        (played != NOT_PLAYING).then(|| played as f64 / rate)
    }

    /// Moves within the song. Steps beyond the ends are ignored.
    pub fn go_to(&self, step: usize) {
        self.change(|s| {
            if step < s.performance.sequence.len() && step != s.performance.step {
                s.performance.step = step;
                s.dirty.step = true;
            }
        });
    }

    pub fn next(&self) {
        self.go_to(self.read(|s| s.performance.step + 1));
    }

    pub fn previous(&self) {
        if let Some(step) = self.read(|s| s.performance.step.checked_sub(1)) {
            self.go_to(step);
        }
    }

    /// The player's own playing order, as indexes of parts. It is remembered for the song.
    pub fn set_sequence(&self, sequence: Vec<usize>) {
        let saved = self.change(|s| {
            let count = s.performance.parts.len();
            let current = s.performance.current_index();
            let sequence: Vec<usize> = sequence
                .into_iter()
                .filter(|p| *p < count)
                .take(MAX_STEPS)
                .collect();
            if sequence.is_empty() {
                return None;
            }
            // Stay on the part that is playing if it is still there.
            let near = s.performance.step.min(sequence.len() - 1);
            s.performance.step = if sequence[near] == current {
                near
            } else {
                sequence.iter().position(|p| *p == current).unwrap_or(near)
            };
            s.performance.sequence = sequence;
            s.dirty.sequence = true;
            let default = s.performance.sequence.iter().copied().eq(0..count);
            let ids = if default {
                Vec::new()
            } else {
                s.performance.ids()
            };
            Some((s.performance.preset.key.clone(), ids))
        });
        if let Some((key, ids)) = saved {
            self.save_song(&key, |song| song.sequence = ids);
        }
    }

    /// Changes the tone of a part.
    pub fn edit(&self, index: usize, f: impl FnOnce(&mut ChainSettings)) {
        self.change(|s| {
            let Some(part) = s.performance.parts.get_mut(index) else {
                return;
            };
            let before = part.part.chain;
            f(&mut part.part.chain);
            part.part.chain = part.part.chain.sanitized();
            if before.sustain.on != part.part.chain.sustain.on {
                s.sustain_switched &= !(1 << index);
            }
            if !same_loudness_group(&before, &part.part.chain) {
                part.makeup_db = None;
            }
            s.dirty.tones |= 1 << index;
        });
    }

    /// Puts a part back to what the library has.
    pub fn revert(&self, index: usize) {
        self.change(|s| {
            let preset = s.performance.preset.clone();
            if let (Some(state), Some(stored)) =
                (s.performance.parts.get_mut(index), preset.parts.get(index))
            {
                state.part = stored.clone();
                state.makeup_db = stored_makeup_db(&preset.key, stored);
                s.dirty.tones |= 1 << index;
            }
        });
        self.load_irs();
    }

    /// Writes the current tone into the player's folder and returns the file.
    pub fn save_tone(&self, info: SaveTone) -> io::Result<PathBuf> {
        let folder = self.folder(self.inner.paths.tones())?;
        let (performance, index) =
            self.read(|s| (s.performance.clone(), s.performance.current_index()));
        let as_heard = |i: usize| {
            let state = &performance.parts[i];
            let mut part = state.part.clone();
            if performance.is_edited(i) {
                // The gear on the record no longer explains these settings.
                part.confidence = Confidence::ByEar;
                // The loudness is measured again when the tone is opened. The player should
                // get back what they hear now, including what their changes added.
                if let Some(now) = state.makeup_db {
                    let later = makeup_db(&part.chain, part.role.phrase());
                    part.chain.level_db = (part.chain.level_db + now - later).clamp(-24.0, 24.0);
                }
            }
            part
        };
        let mut preset = (*performance.preset).clone();
        preset.parts = if info.all_parts {
            (0..performance.parts.len()).map(as_heard).collect()
        } else {
            vec![as_heard(index)]
        };
        let preset = Preset {
            origin: Origin::User,
            title: info.name.trim().to_owned(),
            // A tone is not the song: it gets a name of its own. The style stays, although
            // the artist no longer tells it.
            genres: preset.styles().to_vec(),
            artist: None,
            year: None,
            reference_hz: None,
            tone: Some(ToneInfo {
                author: info.author.clone().filter(|a| !a.trim().is_empty()),
                license: info.license,
                description: info.description.filter(|d| !d.trim().is_empty()),
            }),
            ..preset
        };
        // Reading it back applies all rules for names and lengths before anything is written.
        read(&write(&preset), "user/new", Origin::User)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
        let file = save(&folder, &preset)?;
        if info.author.is_some() {
            self.save_prefs(|p| p.author = info.author.clone());
        }
        self.reload_library();
        Ok(file)
    }

    /// Reads the player's tones again.
    pub fn reload_library(&self) {
        let Some(folder) = self.inner.paths.tones() else {
            return;
        };
        let own = load_folder(&folder);
        self.change(|s| {
            s.library.presets.retain(|p| p.origin != Origin::User);
            s.library.presets.extend(own.presets);
            for p in &own.problems {
                s.notice(format!("{}: {}", p.file.display(), p.message));
            }
            s.library.problems = own.problems;
        });
    }

    /// Takes over tones from a file, a zip pack or a folder. Returns how many were added.
    pub fn import_tones(&self, path: &Path) -> io::Result<usize> {
        let folder = self.folder(self.inner.paths.tones())?;
        let mut added = 0;
        let mut problems = Vec::new();
        if path.is_dir() {
            let pack = load_folder(path);
            problems = pack.problems;
            for preset in &pack.presets {
                save(&folder, preset)?;
                added += 1;
            }
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            let import = ampwright_presets::import_pack(fs::File::open(path)?, &folder)?;
            added = import.added.len();
            problems = import.problems;
        } else {
            match ampwright_presets::load_file(path, "user/import") {
                Ok(preset) => {
                    save(&folder, &preset)?;
                    added = 1;
                }
                Err(e) => problems.push(e),
            }
        }
        self.change(|s| {
            for p in problems {
                s.notice(format!("{}: {}", p.file.display(), p.message));
            }
        });
        self.reload_library();
        Ok(added)
    }

    /// The current part with all changes, as a tone of its own.
    pub fn current_as_preset(&self) -> Arc<Preset> {
        self.read(|s| {
            let p = &s.performance;
            let part = p.current().part.clone();
            Arc::new(Preset {
                title: format!("{}, {}", p.preset.title, part.name),
                origin: Origin::User,
                genres: p.preset.styles().to_vec(),
                artist: None,
                year: None,
                tuning: part.tuning.clone().or_else(|| p.preset.tuning.clone()),
                tone: Some(p.preset.tone.clone().unwrap_or(ToneInfo {
                    author: s.prefs.author.clone(),
                    license: License::default(),
                    description: None,
                })),
                parts: vec![part],
                ..(*p.preset).clone()
            })
        })
    }

    /// Writes tones as one `.toml` file, or as a zip pack.
    pub fn export_tones(&self, presets: &[Arc<Preset>], path: &Path) -> io::Result<()> {
        match presets {
            [one]
                if path
                    .extension()
                    .is_none_or(|e| !e.eq_ignore_ascii_case("zip")) =>
            {
                files::write_whole(path, write(one).as_bytes())
            }
            many => {
                let mut bytes = io::Cursor::new(Vec::new());
                ampwright_presets::export_pack(many.iter().map(|p| &**p), &mut bytes)?;
                files::write_whole(path, bytes.get_ref())
            }
        }
    }

    // ----- impulse responses -----

    /// Copies a WAV file into the player's folder and uses it for a part.
    pub fn use_ir(&self, index: usize, path: &Path) -> Result<(), IrError> {
        let id = self.inner.irs.load(path)?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(folder) = self.inner.paths.irs() {
            let target = folder.join(&name);
            if target != path {
                let copied = fs::create_dir_all(&folder).and_then(|()| fs::copy(path, &target));
                if let Err(e) = copied {
                    self.change(|s| s.notice(format!("{}: {e}", target.display())));
                }
            }
        }
        self.change(|s| {
            if let Some(part) = s.performance.parts.get_mut(index) {
                part.part.user_ir = Some(name);
                part.part.chain.cab.on = true;
                part.part.chain.cab.user_ir = id;
                part.makeup_db = None;
                s.dirty.tones |= 1 << index;
            }
        });
        Ok(())
    }

    /// Back to the built-in cabinet.
    pub fn clear_ir(&self, index: usize) {
        self.change(|s| {
            if let Some(part) = s.performance.parts.get_mut(index) {
                part.part.user_ir = None;
                part.part.chain.cab.user_ir = 0;
                part.makeup_db = None;
                s.dirty.tones |= 1 << index;
            }
        });
    }

    /// Loads the responses that the parts name, from the player's folder only.
    fn load_irs(&self) {
        let wanted: Vec<(usize, String)> = self.read(|s| {
            let parts = s.performance.parts.iter().enumerate();
            parts
                .filter(|(_, p)| p.part.chain.cab.user_ir == 0)
                .filter_map(|(i, p)| Some((i, p.part.user_ir.clone()?)))
                .collect()
        });
        for (index, name) in wanted {
            let result = match self.inner.paths.irs() {
                Some(folder) => self.inner.irs.load(&folder.join(&name)),
                None => Err(IrError::Unreadable(
                    "no folder for impulse responses".into(),
                )),
            };
            self.change(|s| match result {
                Ok(id) => {
                    let part = &mut s.performance.parts[index];
                    part.part.chain.cab.user_ir = id;
                    part.makeup_db = None;
                    s.dirty.tones |= 1 << index;
                }
                Err(e) => s.notice(format!(
                    "{name}: {e}. The built-in cabinet is used instead."
                )),
            });
        }
    }

    // ----- guitars -----

    pub fn choose_guitar(&self, index: Option<usize>) {
        let name = self.change(|s| {
            s.guitar = index.filter(|i| *i < s.guitars.len());
            for part in &mut s.performance.parts {
                part.voice = None;
            }
            s.mark_all_tones();
            recall_voices(s);
            s.active_guitar().map(|g| slug(&g.name))
        });
        self.save_prefs(|p| p.guitar = name.clone());
    }

    /// Adds a guitar, or replaces the one with the same name, and chooses it.
    pub fn save_guitar(&self, guitar: Guitar) -> io::Result<()> {
        if let Some(folder) = self.inner.paths.guitars() {
            let text = toml::to_string_pretty(&guitar).map_err(io::Error::other)?;
            let file = folder.join(format!("{}.toml", slug(&guitar.name)));
            files::write_whole(&file, text.as_bytes())?;
        }
        let index = self.change(|s| {
            let name = slug(&guitar.name);
            match s.guitars.iter().position(|g| slug(&g.name) == name) {
                Some(i) => {
                    s.guitars[i] = guitar;
                    i
                }
                None => {
                    s.guitars.push(guitar);
                    s.guitars.len() - 1
                }
            }
        });
        self.choose_guitar(Some(index));
        Ok(())
    }

    /// Deletes the active guitar with its file.
    pub fn remove_guitar(&self) -> io::Result<()> {
        let Some((index, name)) = self.read(|s| Some((s.guitar?, slug(&s.active_guitar()?.name))))
        else {
            return Ok(());
        };
        if let Some(folder) = self.inner.paths.guitars() {
            match fs::remove_file(folder.join(format!("{name}.toml"))) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        self.change(|s| {
            s.guitar = None;
            s.guitars.remove(index);
        });
        self.choose_guitar(None);
        Ok(())
    }

    /// Writes the active guitar into a file.
    pub fn export_guitar(&self, path: &Path) -> io::Result<()> {
        let guitar = self
            .read(|s| s.active_guitar().cloned())
            .ok_or_else(|| io::Error::other("no guitar is chosen"))?;
        let text = toml::to_string_pretty(&guitar).map_err(io::Error::other)?;
        files::write_whole(path, text.as_bytes())
    }

    /// Adds a guitar from a file and chooses it. Returns its name.
    pub fn import_guitar(&self, path: &Path) -> io::Result<String> {
        let mut guitar = read_guitar(path).map_err(io::Error::other)?;
        // Somebody else's "Red one" must not replace the player's own.
        let taken =
            |name: &str| self.read(|s| s.guitars.iter().any(|g| slug(&g.name) == slug(name)));
        let name = guitar.name.clone();
        for n in 2.. {
            if !taken(&guitar.name) {
                break;
            }
            guitar.name = format!("{name} {n}");
        }
        let name = guitar.name.clone();
        self.save_guitar(guitar)?;
        Ok(name)
    }

    /// Which pickup setting the player uses for a part; `None` goes back to the suggestion.
    pub fn choose_voice(&self, index: usize, voice: Option<usize>) {
        let saved = self.change(|s| {
            let id = voice.and_then(|v| Some(s.active_guitar()?.voices.get(v)?.id()));
            let part = s.performance.parts.get_mut(index)?;
            part.voice = voice.filter(|_| id.is_some());
            s.dirty.tones |= 1 << index;
            Some((s.performance.preset.key.clone(), part.part.id.clone(), id))
        });
        if let Some((key, part, id)) = saved {
            self.save_song(&key, |song| {
                match id {
                    Some(id) => song.voices.insert(part, id),
                    None => song.voices.remove(&part),
                };
            });
        }
    }

    // ----- interface -----

    /// Loads the calibration for an interface by its device name, and the input level that the
    /// player has set for it.
    pub fn use_interface(&self, name: &str) {
        self.save_level();
        let all: Interfaces =
            files::load(self.inner.paths.interfaces().as_deref()).unwrap_or_default();
        self.change(|s| {
            let mut interface = all.get(name).cloned().unwrap_or_default();
            if s.interface_name == name {
                // Opened again. The level stays even if the file could not be written.
                interface.level_db = s.interface.level_db;
            }
            s.interface_name = name.to_owned();
            s.interface = interface;
            s.adjust.set(Control::InputLevel, s.interface.level_db);
            s.dirty.setup = true;
            s.mark_all_tones();
        });
    }

    /// Stores the calibration of the interface in use. The input level that the player has set
    /// by hand stays: only [`Control::InputLevel`] changes it.
    pub fn save_interface(&self, interface: Interface) {
        let (name, interface) = self.change(|s| {
            s.interface = Interface {
                level_db: s.interface.level_db,
                ..interface
            };
            s.level_moved = None;
            s.dirty.setup = true;
            s.mark_all_tones();
            (s.interface_name.clone(), s.interface.clone())
        });
        self.report(files::update::<Interfaces>(
            self.inner.paths.interfaces().as_deref(),
            |all| {
                all.insert(name, interface);
            },
        ));
    }

    /// Writes the input level down if it has been moved. The app calls this once it has come
    /// to rest, so that not every step of a movement ends up on the disk.
    pub fn save_level(&self) {
        if self.read(|s| s.level_moved.is_some()) {
            self.save_interface(self.read(|s| s.interface.clone()));
        }
    }

    /// Names of all calibrated interfaces.
    pub fn interfaces(&self) -> Vec<String> {
        let all: Interfaces =
            files::load(self.inner.paths.interfaces().as_deref()).unwrap_or_default();
        all.into_keys().collect()
    }

    pub fn set_muted(&self, muted: bool) {
        self.change(|s| {
            s.muted = muted;
            s.dirty.setup = true;
        });
    }

    // ----- MIDI and the app's own controls -----

    /// Turns the sustainer on or off for the part that is on, until it is switched again or
    /// another song is opened. The tone itself stays as it is.
    pub fn switch_sustain(&self) {
        self.change(State::switch_sustain);
    }

    /// A message from the app's MIDI input. The plugin gets its messages in the audio
    /// callback instead, see [`Stage::midi`].
    pub fn midi(&self, trigger: Trigger) {
        let action = self.change(|s| {
            s.last_midi = Some(trigger);
            action_for(trigger, &s.prefs.bindings)
        });
        match action {
            Some(Action::Next) => self.next(),
            Some(Action::Previous) => self.previous(),
            Some(Action::Step(n)) => self.go_to(n as usize),
            Some(Action::Bypass) => self.adjust(|a| a.bypass = !a.bypass),
            Some(Action::Tuner) => self.change(|s| s.tuner_requested = true),
            Some(Action::Sustain) => self.switch_sustain(),
            Some(Action::Control(c)) => {
                let (min, max) = c.range();
                self.adjust(|a| a.set(c, min + (max - min) * trigger.value));
            }
            None => {}
        }
        self.inner.wake();
    }

    /// Forgets the latest message, so that "learn" waits for a new one.
    pub fn forget_midi(&self) {
        self.change(|s| s.last_midi = None);
    }

    /// Changes the app's adjustments; the audio callback reads them with every block.
    pub fn adjust(&self, f: impl FnOnce(&mut Adjust)) {
        self.change(|s| {
            f(&mut s.adjust);
            let level = s.adjust.get(Control::InputLevel);
            if level != s.interface.level_db {
                s.interface.level_db = level;
                s.level_moved = Some(Instant::now());
            }
        });
    }

    pub fn set_control(&self, control: Control, value: f32) {
        self.adjust(|a| a.set(control, value));
    }

    // ----- files -----

    pub fn save_prefs(&self, f: impl Fn(&mut Prefs)) {
        self.change(|s| {
            let before = (s.prefs.fuzz_follows_guitar, s.prefs.sound_as.clone());
            f(&mut s.prefs);
            s.dirty.setup = true;
            if (s.prefs.fuzz_follows_guitar, &s.prefs.sound_as) != (before.0, &before.1) {
                s.mark_all_tones();
            }
        });
        self.report(files::update::<Prefs>(
            self.inner.paths.prefs().as_deref(),
            f,
        ));
    }

    fn save_song(&self, key: &str, f: impl FnOnce(&mut SongPrefs)) {
        let song = self.change(|s| {
            let song = s.songs.entry(key.to_owned()).or_default();
            f(song);
            song.clone()
        });
        self.report(files::update::<Songs>(
            self.inner.paths.songs().as_deref(),
            |all| {
                if song == SongPrefs::default() {
                    all.remove(key);
                } else {
                    all.insert(key.to_owned(), song);
                }
            },
        ));
    }

    fn report(&self, result: io::Result<()>) {
        if let Err(e) = result {
            self.change(|s| s.notice(format!("Your settings could not be saved: {e}")));
        }
    }

    fn folder(&self, path: Option<PathBuf>) -> io::Result<PathBuf> {
        path.ok_or_else(|| io::Error::other("there is no folder for your files on this system"))
    }

    /// Tells the player about something that went wrong.
    pub fn notify(&self, text: String) {
        self.change(|s| s.notice(text));
    }

    pub fn dismiss_notices(&self) {
        self.change(|s| s.notices.clear());
    }

    /// Takes the request of a foot switch to open or close the tuner.
    pub fn take_tuner_request(&self) -> bool {
        self.change(|s| std::mem::take(&mut s.tuner_requested))
    }

    // ----- state of a plugin instance -----

    /// Everything that belongs into a host's project file. The complete tone is part of it, so
    /// a project sounds the same after an update of the library.
    pub fn save_state(&self) -> String {
        self.read(|s| {
            let p = &s.performance;
            let mut table = toml::Table::new();
            let mut put = |key: &str, value: toml::Value| table.insert(key.into(), value);
            put("version", 1.into());
            put("key", p.preset.key.clone().into());
            put("step", (p.step as i64).into());
            put("sequence", p.ids().into());
            if let Some(guitar) = s.active_guitar() {
                put("guitar", slug(&guitar.name).into());
            }
            put("interface", s.interface_name.clone().into());
            // Settings of the player that change what a recording sounds like.
            if let Ok(tuning) = toml::Value::try_from(&s.prefs.sound_as) {
                put("sound_as", tuning);
            }
            put("fuzz_follows_guitar", s.prefs.fuzz_follows_guitar.into());
            let edited = Preset {
                parts: p.parts.iter().map(|p| p.part.clone()).collect(),
                ..(*p.preset).clone()
            };
            put("preset", write(&edited).into());
            table.to_string()
        })
    }

    /// Restores [`Self::save_state`]. Anything that does not make sense is left as it is.
    pub fn load_state(&self, text: &str) -> Result<(), String> {
        let table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| e.message().to_owned())?;
        let get = |key: &str| table.get(key).and_then(|v| v.as_str());
        let key = get("key").unwrap_or("user/project");
        let edited = read(get("preset").ok_or("no tone inside")?, key, Origin::User)
            .map_err(|e| e.to_string())?;
        if let Some(name) = get("interface") {
            self.use_interface(name);
        }
        self.change(|s| {
            // Edits stay visible as edits as long as the library still has the original.
            let stored = s.library.get(key).cloned();
            let base = stored.unwrap_or_else(|| Arc::new(edited.clone()));
            let mut performance = Performance::new(base);
            performance.parts = edited
                .parts
                .iter()
                .take(MAX_PARTS)
                .map(|part| PartState {
                    part: part.clone(),
                    makeup_db: stored_makeup_db(key, part),
                    voice: None,
                })
                .collect();
            performance.sequence = (0..performance.parts.len()).collect();
            let ids: Vec<String> = table
                .get("sequence")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| Some(v.as_str()?.to_owned()))
                .collect();
            performance.set_sequence_by_ids(&ids);
            let step = table.get("step").and_then(|v| v.as_integer()).unwrap_or(0);
            performance.step = (step.max(0) as usize).min(performance.sequence.len() - 1);
            s.performance = performance;
            if let Some(name) = get("guitar")
                && let Some(i) = s.guitars.iter().position(|g| slug(&g.name) == name)
            {
                s.guitar = Some(i);
            }
            // For this project only, so they do not go into the file with the settings.
            if let Some(value) = table.get("sound_as")
                && let Ok(tuning) = value.clone().try_into()
            {
                s.prefs.sound_as = tuning;
            }
            if let Some(on) = table.get("fuzz_follows_guitar").and_then(|v| v.as_bool()) {
                s.prefs.fuzz_follows_guitar = on;
            }
            recall_voices(s);
            s.dirty.load = true;
        });
        self.load_irs();
        Ok(())
    }
}

/// Another amp or pedal can be thirty decibels louder, so the correction has to be measured
/// again. A knob or a switched-off effect may change the loudness; that is what they do.
pub(crate) fn same_loudness_group(a: &ChainSettings, b: &ChainSettings) -> bool {
    let group = |s: &ChainSettings| {
        let cab = (s.cab.on, s.cab.model, s.cab.mic, s.cab.user_ir);
        (s.amp.on, s.amp.model, s.drive.model, cab)
    };
    group(a) == group(b)
}

/// Applies the player's own order and pickup choices for the song that was just opened.
fn recall_song(s: &mut State) {
    if let Some(song) = s.songs.get(&s.performance.preset.key) {
        let ids = song.sequence.clone();
        s.performance.set_sequence_by_ids(&ids);
    }
    recall_voices(s);
}

fn recall_voices(s: &mut State) {
    let Some(song) = s.songs.get(&s.performance.preset.key) else {
        return;
    };
    let Some(guitar) = s.guitar.and_then(|i| s.guitars.get(i)) else {
        return;
    };
    for part in &mut s.performance.parts {
        part.voice = song
            .voices
            .get(&part.part.id)
            .and_then(|id| guitar.voice_index(id));
    }
}

fn load_guitars(folder: Option<&Path>, problem: &mut impl FnMut(String)) -> Vec<Guitar> {
    let Some(Ok(entries)) = folder.map(fs::read_dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "toml"));
    files.sort();
    let mut guitars = Vec::new();
    for file in files.iter().take(500) {
        match read_guitar(file) {
            Ok(guitar) => guitars.push(guitar),
            Err(e) => problem(format!("{}: {e}", file.display())),
        }
    }
    guitars
}

/// Reads a guitar, which may come from somebody else.
fn read_guitar(file: &Path) -> Result<Guitar, String> {
    const MOST_BYTES: u64 = 256 * 1024;
    let size = fs::metadata(file).map_err(|e| e.to_string())?.len();
    if size > MOST_BYTES {
        return Err("the file is too large for a guitar".into());
    }
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let guitar: Guitar = toml::from_str(&text).map_err(|e| e.message().to_owned())?;
    if slug(&guitar.name).is_empty() || guitar.name.chars().count() > 80 {
        return Err("the guitar has no usable name".into());
    }
    if guitar.voices.is_empty() || guitar.voices.len() > 40 {
        return Err("the guitar has no usable list of pickups".into());
    }
    Ok(guitar)
}
