//! Uses the window the way a player does, finding everything by the names that a screen reader
//! reads out. A synthetic guitar plays into the amp meanwhile.

use ampwright_engine::chain::Chain;
use ampwright_engine::model::{
    AmpModel, CabModel, ChainSettings, DriveModel, Pickup, PickupPosition, PickupType,
};
use ampwright_engine::synth::{Noise, Note, hard_strums, midi_hz, play};
use ampwright_engine::tuner::Tuner;
use ampwright_presets::Sound;
use ampwright_session::{Adjust, Control, Guitar, Layout, Paths, Session, SoundAs, Stage};
use ampwright_ui::offscreen::Offscreen;
use ampwright_ui::{AudioView, Host, Object, STAGE, Sheet, StartStep, Window};
use egui::accesskit::{Node, NodeId, Role};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const RATE: f64 = 48000.0;
const BLOCK: usize = 2400;
/// Volts of a full-scale sample of the interface in these tests.
const FULL_SCALE: f32 = 5.0;

struct Desk(Session);

impl Host for Desk {
    fn is_plugin(&self) -> bool {
        false
    }

    fn adjust(&self) -> Adjust {
        self.0.read(|s| s.adjust)
    }

    fn set_control(&mut self, control: Control, value: f32) {
        self.0.set_control(control, value);
    }

    fn set_bypass(&mut self, bypass: bool) {
        self.0.adjust(|a| a.bypass = bypass);
    }

    fn audio(&mut self) -> Option<AudioView> {
        Some(AudioView {
            inputs: vec![("Interface".into(), 2)],
            running: true,
            ..AudioView::default()
        })
    }
}

struct Player {
    session: Session,
    window: Window,
    screen: Offscreen,
    host: Desk,
    stage: Stage,
    noise: Noise,
    /// What the guitar plays, over and over, in volts. Empty: only the noise of the interface.
    guitar: Vec<f32>,
    played: usize,
    /// What came out of the amp last, one channel.
    out: Vec<f32>,
    nodes: Vec<(NodeId, Node)>,
}

impl Player {
    fn new() -> Self {
        Self::at(Paths::none())
    }

    fn at(paths: Paths) -> Self {
        let session = Session::new(paths);
        let screen = Offscreen::new(STAGE, 1.0);
        screen.ctx.enable_accesskit();
        Self {
            window: Window::new(&screen.ctx, session.clone()),
            stage: session.start(RATE, Adjust::default(), false),
            host: Desk(session.clone()),
            session,
            screen,
            noise: Noise::new(3),
            guitar: Vec::new(),
            played: 0,
            out: Vec::new(),
            nodes: Vec::new(),
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input: Vec<f32> = (self.played..self.played + BLOCK)
            .map(|i| {
                let string = self
                    .guitar
                    .get(i % self.guitar.len().max(1))
                    .unwrap_or(&0.0);
                string / FULL_SCALE + 1e-4 * self.noise.sample() as f32
            })
            .collect();
        self.played += BLOCK;
        let (mut left, mut right) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
        self.stage.set_adjust(self.host.adjust());
        self.stage.process(&input, &mut left, &mut right);
        self.out.extend(left);
        let output = self
            .screen
            .frame(0.05, events, |ui| self.window.show(ui, &mut self.host));
        let update = output.platform_output.accesskit_update;
        self.nodes = update.map_or(Vec::new(), |u| u.nodes);
    }

    /// Lets everything come to rest that moves.
    fn settle(&mut self) {
        for _ in 0..8 {
            self.frame(Vec::new());
        }
    }

    fn find(&self, name: &str) -> Option<Pos2> {
        let mut nodes = self.nodes.iter().map(|n| &n.1);
        let node = nodes.find(|n| n.role() != Role::Label && self.name(n) == name)?;
        let b = node.bounds()?;
        (!node.is_disabled()).then(|| pos2((b.x0 + b.x1) as f32, (b.y0 + b.y1) as f32) / 2.0)
    }

    /// The name of its own, or the one in front of it.
    fn name(&self, node: &Node) -> String {
        if let Some(name) = node.label() {
            return name.trim().into();
        }
        let labels = node.labelled_by().iter();
        let labels = labels.filter_map(|id| self.nodes.iter().find(|n| n.0 == *id));
        let texts: Vec<&str> = labels.filter_map(|n| n.1.value().or(n.1.label())).collect();
        texts.join(" ")
    }

    /// Waits until something with this name can be used.
    fn wait_for(&mut self, name: &str) -> Pos2 {
        let started = Instant::now();
        let mut last = None;
        loop {
            self.frame(Vec::new());
            // Audio and window share a thread here, so a slow frame stops the audio. The page
            // then says so at the top, and everything below moves down for a moment.
            let running = self.session.read(|s| s.meters.running);
            let at = self.find(name).filter(|_| running);
            if let Some(at) = at.filter(|_| at == last) {
                return at;
            }
            last = at;
            if started.elapsed() > Duration::from_secs(20) {
                let labels: Vec<_> = self.nodes.iter().map(|n| self.name(&n.1)).collect();
                panic!("{name:?} did not appear among {labels:?}");
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    fn press(&mut self, name: &str) {
        let pos = self.wait_for(name);
        for pressed in [true, false] {
            let button = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos), button]);
        }
        self.settle();
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
    }

    /// The name of what has the keyboard.
    fn focused(&self) -> Option<String> {
        let focus = self.screen.ctx.memory(|m| m.focused())?;
        let node = self.nodes.iter().find(|n| n.0 == focus.accesskit_id())?;
        Some(self.name(&node.1))
    }

    /// Goes to something with the Tab key.
    fn tab_to(&mut self, name: &str) {
        for _ in 0..60 {
            if self.focused().as_deref() == Some(name) {
                return;
            }
            self.key(Key::Tab);
        }
        panic!("the Tab key does not lead to {name:?}");
    }

    /// Presses the first thing whose name begins like this.
    fn press_first(&mut self, start: &str) {
        let names = self.nodes.iter().filter(|n| n.1.role() != Role::Label);
        let mut names = names.map(|n| self.name(&n.1));
        let name = names.find(|n| n.starts_with(start));
        let name = name.unwrap_or_else(|| panic!("{start:?} is not in {}", self.text()));
        self.press(&name);
    }

    /// Names of the entries of a list, from top to bottom.
    fn rows(&self) -> Vec<String> {
        let rows = self.nodes.iter().filter(|n| n.1.role() == Role::ListItem);
        let mut rows: Vec<&Node> = rows.map(|n| &n.1).collect();
        rows.sort_by_key(|n| n.position_in_set());
        rows.into_iter().map(|n| self.name(n)).collect()
    }

    /// The number of the first entry that is made, counted from 1.
    fn first_row(&self) -> Option<usize> {
        let rows = self.nodes.iter().filter(|n| n.1.role() == Role::ListItem);
        rows.filter_map(|n| n.1.position_in_set()).min()
    }

    fn write(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
    }

    /// Everything that is written in the window.
    fn text(&self) -> String {
        let texts = self.nodes.iter().map(|(_, n)| {
            let text = n.label().or(n.value()).unwrap_or_default();
            text.to_owned()
        });
        texts.collect::<Vec<_>>().join("\n")
    }

    /// Plucks an open string, waits until `ready` and gives back the text of the window.
    fn pluck(&mut self, midi: f64, seconds: f64) -> String {
        self.guitar = play(
            &[Note::new(0.0, midi_hz(midi), 6.0)],
            Pickup::default(),
            6.0,
            RATE,
        );
        self.played = 0;
        self.out.clear();
        while (self.played as f64) < seconds * RATE {
            self.frame(Vec::new());
            std::thread::sleep(Duration::from_millis(5));
        }
        self.text()
    }

    /// The pitch that comes out of the amp, in semitones from a MIDI note.
    fn above(&self, midi: f64) -> f64 {
        let mut tuner = Tuner::new(RATE);
        for block in self.out.chunks(480) {
            tuner.push(block);
        }
        let hz = tuner.reading().expect("a note comes out").hz;
        12.0 * (hz / midi_hz(midi)).log2()
    }

    fn strum(&mut self, pickup: Pickup, gain: f32) {
        let chords = hard_strums(pickup, 6, RATE);
        self.guitar = chords.iter().map(|x| x * gain).collect();
        self.played = 0;
    }
}

#[test]
fn the_first_run_ends_with_a_measured_guitar() {
    let mut p = Player::new();
    let bridge = Pickup::new(PickupType::Humbucker, PickupPosition::Bridge);
    p.press("1  Interface");
    p.press("Next");

    p.press("Add a guitar");
    p.press("Name");
    p.write("Test one");
    p.press("One humbucker");
    p.press("Add");
    p.press("Next");

    p.press("Start");
    p.wait_for("I am ready");
    p.strum(bridge, 1.0);
    p.press("I am ready");
    p.press("Use this");
    let volts = p.session.read(|s| s.interface.volts_at_full_scale) as f32;
    let error = 20.0 * (volts / FULL_SCALE).log10();
    assert!(error.abs() < 2.5, "{error} dB off");
    p.press("Next");

    p.press("Listen");
    let measured = |p: &Player| p.session.read(|s| s.guitars[0].voices[0].measured);
    let wait = Instant::now();
    while measured(&p).is_none() {
        assert!(wait.elapsed() < Duration::from_secs(20));
        p.frame(Vec::new());
        std::thread::sleep(Duration::from_millis(3));
    }
    p.strum(bridge, 0.2);
    p.press("Listen");
    while p.session.read(|s| s.guitars[0].knobs).is_none() {
        assert!(wait.elapsed() < Duration::from_secs(40));
        p.frame(Vec::new());
        std::thread::sleep(Duration::from_millis(3));
    }
    let knobs = p.session.read(|s| s.guitars[0].knobs.unwrap());
    let volume = knobs.volume_half_db.unwrap();
    assert!((volume + 14.0).abs() < 1.5, "{volume}");

    p.press("Choose a song");
    assert!(p.find("Search the library").is_some());
    assert!(p.session.read(|s| s.prefs.first_run_done && !s.muted));
}

#[test]
fn leaving_the_start_page_while_it_listens_gives_the_sound_back() {
    let mut p = Player::new();
    p.press("3  Level");
    p.press("Start");
    assert!(p.session.read(|s| s.muted));
    p.press("Skip the start page");
    assert!(!p.session.read(|s| s.muted));
    assert!(p.find("Library").is_some());
}

#[test]
fn everything_that_can_be_used_has_a_name() {
    let mut p = Player::new();
    let guitar = Guitar::new("Red one", Layout::ThreeSingles);
    p.session.save_guitar(guitar).unwrap();
    let song = p
        .session
        .read(|s| s.library.get("songs/queen/bohemian-rhapsody").cloned());
    p.session.open(&song.unwrap(), None);

    let mut seen = 0;
    let mut check = |p: &mut Player, place: String| {
        p.settle();
        for (_, node) in &p.nodes {
            let role = node.role();
            let usable = matches!(
                role,
                Role::Button
                    | Role::CheckBox
                    | Role::ComboBox
                    | Role::Meter
                    | Role::RadioButton
                    | Role::SearchInput
                    | Role::Slider
                    | Role::Switch
                    | Role::TextInput
            );
            if !usable {
                continue;
            }
            seen += 1;
            assert!(!p.name(node).is_empty(), "{place}: {node:?}");
            if role == Role::Slider {
                assert!(node.numeric_value().is_some(), "{place}: {node:?}");
                assert!(node.value().is_some(), "{place}: {node:?}");
            }
        }
    };
    for step in StartStep::ALL {
        p.window.open_start(Some(step));
        check(&mut p, format!("{step:?}"));
    }
    p.window.open_start(None);
    check(&mut p, "room".into());
    for sheet in Sheet::ALL {
        p.window.open_sheet(Some(sheet));
        check(&mut p, format!("{sheet:?}"));
    }
    for object in Object::ALL {
        p.window.open(object);
        check(&mut p, format!("{object:?}"));
    }
    assert!(seen > 300, "{seen}");
}

#[test]
fn parts_are_switched_with_the_mouse_and_with_keys() {
    let mut p = Player::new();
    p.window.open_start(None);
    let song = p
        .session
        .read(|s| s.library.get("songs/queen/bohemian-rhapsody").cloned());
    p.session.open(&song.unwrap(), None);
    p.settle();
    let step = |p: &Player| p.session.read(|s| s.performance.step);
    assert_eq!(step(&p), 0);
    for (key, expected) in [
        (Key::PageDown, 1),
        (Key::Space, 2),
        (Key::PageUp, 1),
        (Key::Num5, 4),
    ] {
        p.key(key);
        assert_eq!(step(&p), expected, "{key:?}");
    }
}

#[test]
fn the_tuner_silences_the_amp_only_while_it_is_open() {
    let mut p = Player::new();
    p.window.open_start(None);
    let muted = |p: &Player| p.session.read(|s| s.muted);
    p.press("Tuner");
    assert!(muted(&p));
    p.press("Silence the amp while tuning");
    assert!(!muted(&p));
    p.press("Silence the amp while tuning");
    assert!(muted(&p));
    p.press("Close this page");
    assert!(!muted(&p));

    // Not even a closed window leaves it silent.
    p.press("Tuner");
    assert!(muted(&p));
    p.window = Window::new(&p.screen.ctx, p.session.clone());
    assert!(!muted(&p));
}

#[test]
fn a_window_at_rest_is_not_painted_again() {
    let session = Session::new(Paths::none());
    let mut screen = Offscreen::new(STAGE, 1.0);
    let mut window = Window::new(&screen.ctx, session.clone());
    let mut host = Desk(session);
    let mut rest = |window: &mut Window, place: &str| {
        let started = Instant::now();
        loop {
            let output = screen.frame(0.05, Vec::new(), |ui| window.show(ui, &mut host));
            let delay = output.viewport_output.values().map(|v| v.repaint_delay);
            if !window.is_loading() && delay.min().unwrap() > Duration::from_secs(60) {
                return;
            }
            let waited = started.elapsed();
            assert!(waited < Duration::from_secs(20), "{place} never rests");
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    for step in StartStep::ALL {
        window.open_start(Some(step));
        rest(&mut window, &format!("{step:?}"));
    }
    window.open_start(None);
    rest(&mut window, "room");
    window.open(Object::Amp);
    rest(&mut window, "close-up");
    for sheet in Sheet::ALL {
        window.open_sheet(Some(sheet));
        rest(&mut window, &format!("{sheet:?}"));
    }
}

#[test]
fn the_tuner_hears_a_string_that_is_flat() {
    let mut p = Player::new();
    p.window.open_start(None);
    p.press("Tuner");
    // The A string, 20 cents too low.
    let hz = 110.0 * 2f64.powf(-20.0 / 1200.0);
    p.guitar = play(&[Note::new(0.0, hz, 6.0)], Pickup::default(), 6.0, RATE);
    p.played = 0;
    let started = Instant::now();
    let shown = loop {
        p.frame(Vec::new());
        let display = p.nodes.iter().find_map(|(_, n)| {
            let text = n.label().or(n.value())?;
            text.contains("5th string, ").then(|| text.to_owned())
        });
        // The first readings come from the attack, which is sharp on every string.
        if let Some(text) = display.filter(|_| p.played > 2 * RATE as usize) {
            break text;
        }
        assert!(started.elapsed() < Duration::from_secs(20), "nothing heard");
        std::thread::sleep(Duration::from_millis(5));
    };
    let reading = p.session.tuner().unwrap();
    assert_eq!(reading.string, Some(1));
    assert!((reading.cents + 20.0).abs() < 1.5, "{reading:?}");
    assert!(
        shown.starts_with("A ") && shown.ends_with("cents too low"),
        "{shown}"
    );
}

#[test]
fn the_sustainer_is_switched_without_changing_the_tone() {
    let mut p = Player::new();
    p.window.open_start(None);
    let state = |p: &Player| {
        p.session.read(|s| {
            let index = s.performance.current_index();
            (s.sustains(index), s.performance.is_edited(index))
        })
    };
    assert_eq!(state(&p), (false, false));
    p.press("Sustainer");
    assert_eq!(state(&p), (true, false));
    p.press("Guitar");
    p.press("Harmonic");
    assert_eq!(state(&p), (true, true));
    p.press("Hold single notes");
    assert_eq!(state(&p), (false, true));
}

/// A song in drop C on a guitar in standard tuning, from choosing it to the note that comes
/// out of the amp.
#[test]
fn a_song_in_drop_c_on_a_guitar_in_standard_tuning() {
    const LOW_E: f64 = 40.0;
    const LOW_D: f64 = 38.0;
    const LOW_C: f64 = 36.0;
    let mut p = Player::new();
    p.window.open_start(None);
    let guitar = Guitar::new("Mine", Layout::TwoHumbuckers);
    p.session.save_guitar(guitar).unwrap();

    p.press("Library");
    p.press("Search the library");
    p.write("chop suey");
    p.settle();
    let text = p.text();
    let row = text.lines().find(|l| l.contains("Chop Suey")).unwrap();
    p.press(row);
    p.press("Close this page");
    p.settle();
    assert!(p.text().contains("Tuning: Drop C"));
    assert!(!p.text().contains("Sounds as"), "nothing was asked for yet");
    p.pluck(LOW_E, 1.5);
    assert!(p.above(LOW_E).abs() < 0.05, "{}", p.above(LOW_E));

    p.press("Guitar");
    p.press("As in the song");
    p.press("Close this page");
    p.settle();
    let room = p.text();
    assert!(
        room.contains("Sounds as Drop C, 2 semitones down"),
        "{room}"
    );
    assert!(room.contains("Tune your low E down to D"), "{room}");

    // The tuner asks for the D that the string must have, not for the C that will sound, and
    // it measures the string and not the amp.
    p.press("Open the tuner for this");
    assert!(p.text().contains("Needed now, Drop D"));
    let text = p.pluck(LOW_E, 1.5);
    assert!(text.contains("low string, 200 cents too high"), "{text}");
    let text = p.pluck(LOW_D, 1.5);
    assert!(text.contains("low string, in tune"), "{text}");
    let loudest = p.out.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(loudest < 1e-3, "the amp is silent while tuning: {loudest}");

    p.press("Done, my strings are in Drop D");
    assert!(!p.text().contains("Tune your low"), "{}", p.text());
    p.press("Close this page");
    p.settle();
    let room = p.text();
    assert!(
        room.contains("Sounds as Drop C, 2 semitones down"),
        "{room}"
    );
    assert!(!room.contains("Open the tuner for this"), "{room}");
    p.pluck(LOW_D, 1.5);
    assert!(p.above(LOW_C).abs() < 0.05, "{}", p.above(LOW_C));
    p.pluck(45.0, 1.5);
    assert!(p.above(43.0).abs() < 0.05, "{}", p.above(43.0));
    // It holds for the distorted part as well.
    p.press("Next part: Heavy riffs");
    p.pluck(LOW_D, 1.5);
    assert!(p.above(LOW_C).abs() < 0.05, "{}", p.above(LOW_C));

    p.press("Guitar");
    p.press("As the strings are");
    p.pluck(LOW_D, 1.5);
    assert!(p.above(LOW_D).abs() < 0.05, "{}", p.above(LOW_D));
}

#[test]
fn any_notes_can_be_asked_for() {
    let mut p = Player::new();
    p.window.open_start(None);
    p.press("Guitar");
    p.press("Any notes, from the low string up");
    p.write("C G C F A D");
    p.press("As the strings are");
    let sound_as = |p: &Player| p.session.read(|s| s.prefs.sound_as.clone());
    assert_eq!(sound_as(&p), SoundAs::Guitar);
    p.press("Any notes, from the low string up");
    p.write("D G C F A D");
    p.press("Guitar volume");
    assert_eq!(sound_as(&p), SoundAs::Tuning("D G C F A D".into()));
    p.press("Close this page");
    assert!(p.text().contains("Sounds as D G C F A D, 2 semitones down"));
    assert!(!p.text().contains("Open the tuner for this"));
}

#[test]
fn the_input_level_is_set_by_hand_and_survives_a_measurement() {
    let mut p = Player::new();
    p.window.open_start(None);
    let bridge = Pickup::new(PickupType::Humbucker, PickupPosition::Bridge);
    let level = |p: &Player| p.session.read(|s| s.adjust.get(Control::InputLevel));

    // In the main view, with the mouse and with the keyboard.
    p.press("Input level");
    assert!(level(&p).abs() < 0.6, "the middle is 0 dB");
    p.tab_to("Input level");
    p.key(Key::End);
    assert_eq!(level(&p), 24.0);
    for _ in 0..40 {
        p.key(Key::ArrowLeft);
    }
    assert_eq!(level(&p), 4.0);

    // The meter shows what reaches the amp, and says in words where that is.
    p.press("The input is not measured yet. Measure it");
    let value = |p: &Player, name: &str| {
        let nodes = p.nodes.iter().map(|n| &n.1);
        let mut meters = nodes.filter(|n| n.role() == Role::Meter);
        let node = meters.find(|n| p.name(n) == name).unwrap();
        (
            node.numeric_value().unwrap(),
            node.value().unwrap().to_owned(),
        )
    };
    assert!(!value(&p, "Into the amp").1.contains("in the good range"));
    p.strum(bridge, 1.0);
    let (mut most, mut words) = (-90.0, String::new());
    for _ in 0..60 {
        p.frame(Vec::new());
        std::thread::sleep(Duration::from_millis(50));
        let (db, text) = value(&p, "Into the amp");
        if db > most {
            (most, words) = (db, text);
        }
    }
    p.guitar.clear();
    assert!(words.contains("in the good range"), "{most} dB: {words}");

    // Measuring looks at the interface alone and leaves the level as it is.
    p.press("Start");
    p.wait_for("I am ready");
    p.strum(bridge, 1.0);
    p.press("I am ready");
    p.wait_for("Use this");
    assert!(p.text().contains("+4.0 dB stays on top"), "{}", p.text());
    p.press("Use this");
    p.guitar.clear();
    let volts = p.session.read(|s| s.interface.volts_at_full_scale) as f32;
    let error = 20.0 * (volts / FULL_SCALE).log10();
    assert!(error.abs() < 2.5, "{error} dB off");
    assert_eq!(level(&p), 4.0);
    p.press("Back to the measured level");
    assert_eq!(level(&p), 0.0);
}

#[test]
fn the_listening_level_can_be_seen_while_it_works() {
    let mut p = Player::new();
    p.window.open_start(None);
    p.press("Listening level");
    p.press("How loud you play it");
    let level = p.session.read(|s| s.prefs.listening_level);
    assert!((level - 5.0).abs() < 0.6, "{level}");
    let word = format!("Listening level {level:.1}");
    assert!(p.find(&word).is_some());
    p.press("On. Switch it off for recording");
    assert!(!p.session.read(|s| s.prefs.listening_on));
    p.press("On. Switch it off for recording");
    // Also when a page covers the output.
    p.window.open_sheet(Some(Sheet::Guitar));
    p.settle();
    assert!(p.find(&word).is_some());
    p.press("Close this page");
    assert!(p.find(&word).is_some());
}

#[test]
fn tones_for_the_own_guitar_are_one_click_away() {
    let mut p = Player::new();
    p.window.open_start(None);
    let guitar = Guitar::new("Blue one", Layout::HumbuckerTwoSingles);
    p.session.save_guitar(guitar).unwrap();
    p.press("Library");
    let everything = p.text();
    p.press("Tones for Blue one");
    assert!(p.find("Guitar: Blue one").is_some());
    let rows = p.rows();
    let kind = "Humbucker and two single coils: ";
    assert!(rows.len() > 5, "{rows:?}");
    assert!(rows[..6].iter().all(|r| r.contains(kind)), "{rows:?}");

    // The first of them opens on the part it was found for.
    p.press(&rows[0]);
    let open = p.session.read(|s| s.performance.preset.key.clone());
    assert!(open.starts_with("guitars/hss/"), "{open}");

    p.press("Show all again");
    assert!(p.find("Guitar: Any").is_some());
    let count = |text: &str| {
        text.lines()
            .find(|l| l.ends_with(" entries"))
            .map(str::to_owned)
    };
    assert_eq!(count(&p.text()), count(&everything));

    // The page of the guitar leads there, too.
    p.press("Close this page");
    p.press("Guitar");
    p.press("Tones for this guitar");
    assert!(p.find("Guitar: Blue one").is_some());
    assert_eq!(p.rows(), rows);
}

fn entries(count: usize) -> String {
    match count {
        1 => "1 entry".into(),
        n => format!("{n} entries"),
    }
}

#[test]
fn the_library_is_narrowed_by_band_style_and_sound() {
    let mut p = Player::new();
    p.window.open_start(None);
    p.press("Library");
    p.press("Search the library");
    p.write("queen");
    p.press("Band: Any");
    p.press_first("Queen, ");
    assert!(p.find("Band: Queen").is_some());
    assert!(
        p.rows().iter().all(|r| r.contains("Queen")),
        "{:?}",
        p.rows()
    );
    let songs = p.rows().len();
    p.press("Sound: Any");
    p.press_first("Lead, ");
    let rows = p.rows();
    assert!(!rows.is_empty() && rows.len() <= songs, "{rows:?}");
    p.press_first("Bohemian Rhapsody");
    let sounds = p.session.read(|s| s.performance.current().part.sounds());
    assert!(sounds.contains(&Sound::Lead), "{sounds:?}");

    // What is chosen is in sight when the choices are opened.
    p.press("Sound: Lead");
    assert!(p.find(&format!("Lead, {}", entries(rows.len()))).is_some());
    p.key(Key::Escape);
    p.settle();

    // Choices that would leave nothing are not offered.
    p.press("Style: Any");
    assert!(!p.text().contains("Surf"), "{}", p.text());
    p.key(Key::Escape);
    p.settle();
    assert!(p.find("Style: Any").is_some(), "the page is still open");
    assert_eq!(p.rows(), rows);
    p.key(Key::Escape);
    p.settle();
    assert!(p.find("Style: Any").is_none(), "the page is closed");
}

#[test]
fn the_library_works_with_the_keyboard_alone() {
    let mut p = Player::new();
    p.window.open_start(None);
    p.press("Library");
    assert_eq!(p.focused().as_deref(), Some("Search the library"));
    // Far below what is visible at first.
    let mut last = None;
    for _ in 0..40 {
        p.key(Key::ArrowDown);
        p.frame(Vec::new());
        let now = p.focused();
        assert!(now.is_some() && now != last, "{now:?} after {last:?}");
        last = now;
    }
    p.settle();
    let name = last.unwrap();
    assert!(p.first_row() > Some(20), "{:?}", p.first_row());
    assert!(p.rows().contains(&name), "{name} is not in {:?}", p.rows());
    p.key(Key::Enter);
    let title = p.session.read(|s| s.performance.preset.title.clone());
    assert!(
        name.starts_with(&title),
        "{title} was opened and not {name}"
    );

    p.key(Key::Home);
    p.frame(Vec::new());
    p.key(Key::ArrowUp);
    p.frame(Vec::new());
    assert_eq!(p.focused().as_deref(), Some("Search the library"));

    // The choices: into the list, to the second one, and back to the button with it.
    while p.focused().as_deref() != Some("Style: Any") {
        p.key(Key::Tab);
        p.frame(Vec::new());
    }
    p.key(Key::Enter);
    p.frame(Vec::new());
    p.key(Key::ArrowDown);
    p.frame(Vec::new());
    assert!(p.focused().unwrap().starts_with("Any style, "));
    p.key(Key::ArrowDown);
    p.frame(Vec::new());
    p.key(Key::Enter);
    p.settle();
    assert_eq!(p.focused().as_deref(), Some("Style: Rock ’n’ roll"));

    // Another list starts at its top again.
    p.press("Show all again");
    p.press("Search the library");
    p.key(Key::ArrowDown);
    p.frame(Vec::new());
    p.key(Key::End);
    p.settle();
    assert!(p.first_row() > Some(1), "{:?}", p.first_row());
    p.press("Sound: Any");
    p.press_first("Clean, ");
    assert_eq!(p.first_row(), Some(1));
}

/// A file on its way to the window.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

impl Player {
    fn drop_file(&mut self, path: &Path) {
        let file = Arc::new(Dropped(path.to_owned()));
        self.screen.dropped.push(file);
        self.frame(Vec::new());
    }

    /// Waits for a text, for as long as a search takes on a slow computer.
    fn wait_for_text(&mut self, text: &str) {
        let started = Instant::now();
        while !self.text().contains(text) {
            let waited = started.elapsed();
            assert!(waited < Duration::from_secs(240), "{}", self.text());
            self.frame(Vec::new());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn is_playing(&self) -> String {
        self.session.read(|s| s.performance.preset.key.clone())
    }
}

/// A stereo file with a heavy guitar on it, and with bass and cymbals when there is a band.
fn record(path: &Path, band: bool) {
    let mut amp = ChainSettings::default();
    amp.amp.model = AmpModel::UsHighGain;
    amp.amp.gain = 6.5;
    amp.cab.model = CabModel::V304x12;
    amp.drive.on = true;
    amp.drive.model = DriveModel::GreenOverdrive;
    (amp.drive.drive, amp.drive.level) = (2.0, 7.0);
    let chord = |(i, fret): (usize, &f64)| {
        [0.0, 7.0, 12.0].map(|up| {
            let at = 0.05 + 0.6 * i as f64;
            Note::new(at, midi_hz(40.0 + fret + up), 0.55)
        })
    };
    let frets = [0.0, 3.0, 5.0, 0.0, 7.0, 5.0, 3.0, 0.0];
    let notes: Vec<Note> = frets.iter().enumerate().flat_map(chord).collect();
    let strings = play(&notes, Pickup::default(), 5.0, RATE);
    let (mut left, mut right) = (vec![0.0; strings.len()], vec![0.0; strings.len()]);
    Chain::new(&amp, RATE, None).process(&strings, &mut left, &mut right);
    if band {
        let mut noise = Noise::new(3);
        for (n, (l, r)) in left.iter_mut().zip(&mut right).enumerate() {
            let bass = (n as f64 / RATE * 45.0 * std::f64::consts::TAU).sin();
            let others = (0.2 * bass + 0.05 * noise.sample()) as f32;
            *l = 0.5 * *l + others;
            *r = 0.5 * *r + others;
        }
    }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut file = hound::WavWriter::create(path, spec).unwrap();
    for x in left.iter().zip(&right).flat_map(|(l, r)| [l, r]) {
        file.write_sample((x.clamp(-1.0, 1.0) * 32_000.0) as i16)
            .unwrap();
    }
    file.finalize().unwrap();
}

#[test]
fn a_tone_is_found_in_a_recording_tried_out_and_saved() {
    let (home, desktop) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let riff = desktop.path().join("My riff.wav");
    record(&riff, false);
    let mut p = Player::at(Paths::at(home.path()));
    p.window.open_start(None);
    let before = p.is_playing();
    p.press("From a recording");
    let text = p.text();
    assert!(text.contains("guitar on its own"), "{text}");
    assert!(text.contains("With a full band it does not"), "{text}");
    p.tab_to("Open an MP3 or WAV file");
    p.drop_file(&riff);
    p.wait_for("Find the tone");
    assert!(p.text().contains("My riff.wav, 0:05"), "{}", p.text());

    // Listening to the recording, with nothing but noise at the input.
    p.press("Play this part");
    p.out.clear();
    p.settle();
    let loud = p.out.iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(loud > 0.05, "{loud}");
    p.press("Stop the recording");
    assert_eq!(p.session.recording_at(), None);

    // The part is marked with the keyboard.
    p.tab_to("Length of the part");
    for _ in 0..3 {
        p.key(Key::ArrowLeft);
    }
    p.tab_to("Start of the part");
    p.key(Key::ArrowRight);

    p.tab_to("Find the tone");
    p.key(Key::Enter);
    assert!(p.text().contains("You can go on playing"), "{}", p.text());
    p.wait_for_text("This tone comes close to the recording.");
    // Nothing has changed until the player says so.
    assert_eq!(p.is_playing(), before);
    p.press("Play it");
    assert_eq!(p.is_playing(), "trial/from-a-recording");
    p.press("Back to the tone before");
    assert_eq!(p.is_playing(), before);
    p.press("Play it");
    let heard = p.session.read(|s| s.performance.current().part.chain);
    assert!(heard.amp.gain > 0.0 && heard.eq_on && heard.cab.user_ir == 0);

    p.press("Name");
    p.write("Like my riff");
    p.press("Save");
    assert!(p.text().contains("Saved."), "{}", p.text());
    let saved = p.session.read(|s| {
        let mut all = s.library.presets.iter();
        all.find(|p| p.title == "Like my riff").cloned()
    });
    let saved = saved.expect("it is in the library");
    assert_eq!(saved.parts[0].chain, heard);

    // One small text file and nothing of the recording.
    let tones = Paths::at(home.path()).tones().unwrap();
    let files: Vec<_> = std::fs::read_dir(tones).unwrap().flatten().collect();
    assert_eq!(files.len(), 1);
    let text = std::fs::read_to_string(files[0].path()).unwrap();
    assert!(text.len() < 4000 && !text.contains("My riff"), "{text}");

    // The page can be left and a new start of the program finds the tone.
    p.press("Close this page");
    p.window.open_sheet(None);
    let again = Session::new(Paths::at(home.path()));
    let there = again.read(|s| s.library.get(&saved.key).map(|p| p.parts[0].chain));
    assert_eq!(there, Some(heard));
}

#[test]
fn a_band_on_a_recording_is_no_guitar() {
    let desktop = tempfile::tempdir().unwrap();
    let song = desktop.path().join("song.wav");
    record(&song, true);
    let mut p = Player::new();
    p.window.open_start(None);
    p.window.open_sheet(Some(Sheet::Recording));
    p.drop_file(&song);
    p.wait_for("Find the tone");
    let text = p.text();
    assert!(text.contains("more than a guitar in this part"), "{text}");
    p.press("Find the tone");
    p.wait_for_text("There is more than a guitar in this part, ");
    let text = p.text();
    assert!(!text.contains("comes close to the recording"), "{text}");
    assert!(!text.contains("sounds clean"), "{text}");
    assert!(p.find("Play it").is_none());
}

#[test]
fn a_search_in_a_recording_can_be_stopped() {
    let desktop = tempfile::tempdir().unwrap();
    let riff = desktop.path().join("riff.wav");
    record(&riff, false);
    let mut p = Player::new();
    p.window.open_start(None);
    p.window.open_sheet(Some(Sheet::Recording));
    p.drop_file(&riff);
    let before = p.is_playing();
    p.press("Find the tone");
    p.press("Stop");
    p.wait_for("Find the tone");
    // Nor does a search go on for a page that was closed or for another part.
    p.press("Find the tone");
    p.press("Change the pickup");
    p.press("Single coil");
    p.wait_for("Find the tone");
    for _ in 0..40 {
        p.frame(Vec::new());
    }
    assert!(p.find("Play it").is_none() && p.find("Try it anyway").is_none());
    assert_eq!(p.is_playing(), before);
}

#[test]
fn a_recording_that_cannot_be_read_is_explained() {
    let desktop = tempfile::tempdir().unwrap();
    let mut p = Player::new();
    p.window.open_start(None);
    p.settle();
    // An MP3 opens the page wherever it is dropped.
    for (name, bytes, answer) in [
        ("empty.mp3", &b""[..], "The file is empty."),
        ("letter.mp3", &[b'a'; 3000][..], "not an MP3 or WAV file"),
        ("letter.wav", &b"RIFF and nothing else"[..], "it is damaged"),
        ("gone.mp3", &b""[..], "The file could not be opened"),
    ] {
        let path = desktop.path().join(name);
        if name != "gone.mp3" {
            std::fs::write(&path, bytes).unwrap();
        }
        p.drop_file(&path);
        p.wait_for_text(answer);
        assert!(p.find("Open an MP3 or WAV file").is_some());
        assert!(p.find("Find the tone").is_none());
    }
}
