//! The sound of the app. A thread of its own looks for devices, starts and stops them and
//! follows what happens to them, because any of that may take a moment.

mod bridge;
mod devices;
mod player;
mod simulated;

use ampwright_session::{Adjust, AudioPrefs, Session, Trigger};
use ampwright_ui::AudioView;
use bridge::Report;
use midir::{MidiInput, MidiInputConnection};
use player::Player;
use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub use devices::System;
pub use player::Controls;
pub use simulated::Simulated;

/// Devices are looked for again after this time, while somebody looks at the list.
const LOOK_AGAIN: Duration = Duration::from_secs(3);

/// Something that has sound devices.
pub trait Backend: Send {
    /// Inputs with their number of channels, and outputs.
    fn devices(&mut self) -> Result<Devices, String>;

    /// Starts to play. `make` is told the sample rate of the output and returns what fills it.
    fn open(
        &mut self,
        wish: &AudioPrefs,
        make: &mut dyn FnMut(f64) -> Player,
        failed: Failed,
    ) -> Result<Opened, String>;

    /// MIDI is left alone when the sound is only simulated.
    fn has_midi(&self) -> bool {
        true
    }
}

/// Called when a device stops working.
pub type Failed = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Devices {
    pub inputs: Vec<Input>,
    pub outputs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub name: String,
    pub channels: u16,
    /// Not made for a guitar.
    pub microphone: bool,
}

/// Devices that are running.
pub struct Opened {
    /// Stops them when dropped.
    pub _streams: Box<dyn Any + Send>,
    pub report: Arc<Report>,
    /// What is running, in words.
    pub summary: String,
}

enum Order {
    Look,
    Start(AudioPrefs),
    Stop,
    /// The devices that were started with this number have failed.
    Failed(u32, String),
    Quit,
}

/// The app's end.
pub struct Audio {
    orders: Sender<Order>,
    view: Arc<Mutex<View>>,
    looked: Option<Instant>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct View {
    shown: AudioView,
    report: Option<Arc<Report>>,
}

const LOOKING: &str = "Looking for devices.";

fn lock(view: &Mutex<View>) -> std::sync::MutexGuard<'_, View> {
    view.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Audio {
    /// `wake` is called when there is something new to show.
    pub fn new(
        backend: Box<dyn Backend>,
        session: Session,
        controls: Arc<Controls>,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (orders, receive) = channel();
        let view = Arc::new(Mutex::new(View::default()));
        lock(&view).shown.status = LOOKING.into();
        let engineer = Engineer {
            backend,
            session,
            controls,
            view: view.clone(),
            wake: Box::new(wake),
            orders: orders.clone(),
            number: 0,
            opened: None,
            midi: None,
        };
        let thread = thread::Builder::new()
            .name("ampwright-audio".into())
            .spawn(move || engineer.run(&receive))
            .expect("the system can start a thread");
        Self {
            orders,
            view,
            looked: None,
            thread: Some(thread),
        }
    }

    pub fn view(&mut self) -> AudioView {
        if self.looked.is_none_or(|t| t.elapsed() > LOOK_AGAIN) {
            self.looked = Some(Instant::now());
            self.send(Order::Look);
        }
        let view = lock(&self.view);
        let mut shown = view.shown.clone();
        if let Some(report) = view.report.as_ref().filter(|_| shown.running) {
            shown.delay_ms = Some(report.delay_ms());
            shown.gaps = report.gaps();
        }
        shown
    }

    pub fn start(&self, wish: &AudioPrefs) {
        self.send(Order::Start(wish.clone()));
    }

    pub fn stop(&self) {
        self.send(Order::Stop);
    }

    fn send(&self, order: Order) {
        // Nobody is there any more only while the program ends.
        let _ = self.orders.send(order);
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.send(Order::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Whoever looks after the devices.
struct Engineer {
    backend: Box<dyn Backend>,
    session: Session,
    controls: Arc<Controls>,
    view: Arc<Mutex<View>>,
    wake: Box<dyn Fn() + Send>,
    orders: Sender<Order>,
    /// Counts starts, so that a late message about old devices does not stop new ones.
    number: u32,
    opened: Option<Opened>,
    midi: Option<(String, MidiInputConnection<()>)>,
}

impl Engineer {
    fn run(mut self, orders: &Receiver<Order>) {
        while let Ok(order) = orders.recv() {
            match order {
                Order::Look => self.look(),
                Order::Start(wish) => self.start(&wish),
                Order::Stop => self.stop("The audio is switched off.".into()),
                Order::Failed(number, why) if number == self.number && self.opened.is_some() => {
                    self.stop(why);
                }
                Order::Failed(..) => {}
                Order::Quit => return,
            }
        }
    }

    fn show(&self, change: impl FnOnce(&mut View)) {
        let changed = {
            let mut view = lock(&self.view);
            let before = view.shown.clone();
            change(&mut view);
            view.shown != before
        };
        if changed {
            (self.wake)();
        }
    }

    fn look(&mut self) {
        let devices = self.backend.devices();
        let midi_inputs = if self.backend.has_midi() {
            midi_names()
        } else {
            Vec::new()
        };
        let running = self.opened.is_some();
        self.show(|v| {
            v.shown.midi_inputs = midi_inputs;
            match devices {
                Ok(devices) => {
                    let inputs = devices.inputs;
                    let microphones = inputs.iter().filter(|i| i.microphone);
                    v.shown.microphones = microphones.map(|i| i.name.clone()).collect();
                    v.shown.inputs = inputs.into_iter().map(|i| (i.name, i.channels)).collect();
                    v.shown.outputs = devices.outputs;
                    if !running && v.shown.status == LOOKING {
                        v.shown.status = "The audio is switched off.".into();
                    }
                }
                Err(e) if !running => v.shown.status = e,
                Err(_) => {}
            }
        });
    }

    fn stop(&mut self, status: String) {
        self.opened = None;
        self.show(|v| {
            v.report = None;
            v.shown.running = false;
            v.shown.status = status;
        });
    }

    fn start(&mut self, wish: &AudioPrefs) {
        // The old devices have to be free before the new ones are asked for: they may be the
        // same ones.
        self.opened = None;
        self.number += 1;
        self.connect_midi(wish.midi.as_deref());
        let Some(input) = &wish.input else {
            self.stop("Choose the input that your guitar is plugged into.".into());
            return;
        };
        self.session.use_interface(input);
        let failed: Failed = {
            let (orders, number) = (self.orders.clone(), self.number);
            let told = AtomicBool::new(false);
            Arc::new(move |why| {
                if !told.swap(true, Relaxed) {
                    let _ = orders.send(Order::Failed(number, why));
                }
            })
        };
        let (session, controls) = (&self.session, &self.controls);
        let mut make = |rate: f64| {
            let stage = session.start(rate, controls.get(), false);
            Player::new(stage, controls.clone(), rate)
        };
        match self.backend.open(wish, &mut make, failed) {
            Ok(opened) => {
                let (report, summary) = (opened.report.clone(), opened.summary.clone());
                self.opened = Some(opened);
                self.show(|v| {
                    v.report = Some(report);
                    v.shown.running = true;
                    v.shown.status = summary;
                });
            }
            Err(why) => self.stop(why),
        }
    }

    fn connect_midi(&mut self, wish: Option<&str>) {
        if self.midi.as_ref().map(|m| m.0.as_str()) == wish || !self.backend.has_midi() {
            return;
        }
        self.midi = None;
        let Some(name) = wish else {
            return;
        };
        match listen_to(name, self.session.clone(), self.controls.clone()) {
            Ok(connection) => self.midi = Some((name.to_owned(), connection)),
            Err(e) => self.session.notify(format!("MIDI input {name}: {e}")),
        }
    }
}

fn midi_names() -> Vec<String> {
    let Ok(midi) = MidiInput::new("Ampwright") else {
        return Vec::new();
    };
    let ports = midi.ports();
    let names = ports.iter().filter_map(|p| midi.port_name(p).ok());
    names.collect()
}

fn listen_to(
    name: &str,
    session: Session,
    controls: Arc<Controls>,
) -> Result<MidiInputConnection<()>, String> {
    let midi = MidiInput::new("Ampwright").map_err(|e| e.to_string())?;
    let mut ports = midi.ports().into_iter();
    let port = ports
        .find(|p| midi.port_name(p).is_ok_and(|n| n == name))
        .ok_or("it is not connected")?;
    let heard = move |_: u64, bytes: &[u8], (): &mut ()| {
        if let Some(trigger) = Trigger::from_bytes(bytes) {
            pressed(&session, &controls, trigger);
        }
    };
    midi.connect(&port, "Ampwright", heard, ())
        .map_err(|e| e.to_string())
}

/// A foot switch or a controller was moved.
fn pressed(session: &Session, controls: &Controls, trigger: Trigger) {
    session.midi(trigger);
    let adjust: Adjust = session.read(|s| s.adjust);
    controls.set(&adjust);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ampwright_session::{Action, Binding, Control, MidiSource, Paths};

    /// Waits for something that another thread does.
    fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(20), "{what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn setup() -> (Session, Arc<Controls>, Audio) {
        let session = Session::new(Paths::none());
        let controls = Arc::new(Controls::default());
        let audio = Audio::new(
            Box::new(Simulated),
            session.clone(),
            controls.clone(),
            || {},
        );
        (session, controls, audio)
    }

    fn wish() -> AudioPrefs {
        AudioPrefs {
            input: Some(simulated::INPUT.into()),
            ..AudioPrefs::default()
        }
    }

    #[test]
    fn a_simulated_interface_can_be_found_started_and_stopped() {
        let (session, _, mut audio) = setup();
        wait_for("devices", || !audio.view().inputs.is_empty());
        assert!(!audio.view().running);

        audio.start(&AudioPrefs::default());
        wait_for("a hint", || audio.view().status.starts_with("Choose"));
        assert!(!audio.view().running);

        audio.start(&wish());
        wait_for("running", || audio.view().running);
        assert_eq!(session.read(|s| s.interface_name.clone()), simulated::INPUT);
        wait_for("a level", || session.read(|s| s.meters.output_db) > -50.0);
        wait_for("a delay", || {
            audio.view().delay_ms.is_some_and(|ms| ms > 1.0)
        });

        audio.stop();
        wait_for("stopped", || !audio.view().running);
        wait_for("silence", || !session.read(|s| s.meters.running));
    }

    #[test]
    fn a_device_that_fails_stops_the_audio_and_says_why() {
        let (_, _, mut audio) = setup();
        audio.start(&AudioPrefs {
            input: Some(simulated::BROKEN.into()),
            ..AudioPrefs::default()
        });
        wait_for("the reason", || audio.view().status == simulated::REASON);
        assert!(!audio.view().running);
        // Another one works after that.
        audio.start(&wish());
        wait_for("running", || audio.view().running);
    }

    #[test]
    fn a_controller_reaches_the_sound() {
        let (session, controls, _audio) = setup();
        session.save_prefs(|p| {
            p.bindings = vec![Binding {
                source: MidiSource::Controller(7),
                action: Action::Control(Control::Volume),
            }];
        });
        let trigger = Trigger::from_bytes(&[0xb0, 7, 0]).unwrap();
        pressed(&session, &controls, trigger);
        assert_eq!(controls.get().get(Control::Volume), -40.0);
    }
}
