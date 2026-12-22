//! Draws the window into PNG files, without a window and without audio:
//!
//! ```text
//! cargo run --release -p ampwright-ui --example screenshots -- <folder> [pixels per point]
//! ```

use ampwright_engine::model::{DriveModel, Pickup, PickupPosition, PickupType};
use ampwright_engine::synth::{self, Note, Phrase};
use ampwright_session::{
    Adjust, AudioPrefs, Control, Guitar, Interface, Knobs, Layout, Measured, Paths, Session,
    SoundAs, Stage,
};
use ampwright_ui::offscreen::Offscreen;
use ampwright_ui::{AudioView, Delay, Host, Object, STAGE, Sheet, StartStep, Window};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::time::Duration;

const RATE: f64 = 48000.0;
/// Audio that belongs to one frame.
const BLOCK: usize = 2400;

struct Demo {
    session: Session,
    audio: AudioView,
}

impl Host for Demo {
    fn is_plugin(&self) -> bool {
        false
    }

    fn adjust(&self) -> Adjust {
        self.session.read(|s| s.adjust)
    }

    fn set_control(&mut self, control: Control, value: f32) {
        self.session.set_control(control, value);
    }

    fn set_bypass(&mut self, bypass: bool) {
        self.session.adjust(|a| a.bypass = bypass);
    }

    fn audio(&mut self) -> Option<AudioView> {
        Some(self.audio.clone())
    }
}

struct Camera {
    folder: PathBuf,
    screen: Offscreen,
    window: Window,
    host: Demo,
    /// A synthetic guitar that plays into the amp while the pictures are taken.
    stage: Option<Stage>,
    guitar: Vec<f32>,
    played: usize,
}

impl Camera {
    fn send(&mut self, events: Vec<Event>) -> egui::FullOutput {
        if let Some(stage) = &mut self.stage {
            let sample = |i: usize| self.guitar[(self.played + i) % self.guitar.len()];
            let input: Vec<f32> = (0..BLOCK).map(sample).collect();
            let (mut left, mut right) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
            stage.set_adjust(self.host.session.read(|s| s.adjust));
            stage.process(&input, &mut left, &mut right);
            self.played += BLOCK;
        }
        self.screen
            .frame(0.05, events, |ui| self.window.show(ui, &mut self.host))
    }

    fn click(&mut self, pos: Pos2) {
        for pressed in [true, false] {
            let button = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.send(vec![Event::PointerMoved(pos), button]);
        }
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.send(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
    }

    fn write(&mut self, text: &str) {
        for letter in text.chars() {
            self.send(vec![Event::Text(letter.into())]);
        }
    }

    fn shoot(&mut self, name: &str) -> Result<(), Box<dyn Error>> {
        // Enough frames for all movement to end and all pictures to arrive.
        let mut output = self.send(Vec::new());
        for n in 0..400 {
            output = self.send(Vec::new());
            if n > 12 && !self.window.is_loading() {
                break;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        let picture = self.screen.draw(output);
        let file = self.folder.join(format!("{name}.png"));
        let rgb: Vec<u8> = picture
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        // Small files without loss, as some of them go into the README.
        PngEncoder::new_with_quality(
            BufWriter::new(File::create(&file)?),
            CompressionType::Best,
            FilterType::Adaptive,
        )
        .write_image(
            &rgb,
            picture.width as u32,
            picture.height as u32,
            ExtendedColorType::Rgb8,
        )?;
        println!("{}", file.display());
        Ok(())
    }

    fn song(&mut self, key: &str) -> Result<(), Box<dyn Error>> {
        let session = &self.host.session;
        let song = session.read(|s| s.library.get(key).cloned());
        session.open(&song.ok_or_else(|| format!("{key} is missing"))?, None);
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().unwrap_or_else(|| "target/screenshots".into()));
    let scale = args.next().map_or(Ok(1.5), |s| s.parse())?;
    std::fs::create_dir_all(&folder)?;

    let session = Session::new(Paths::none());
    let input = "Analogue 1 + 2 (USB interface)";
    session.save_prefs(|p| {
        p.audio = AudioPrefs {
            input: Some(input.into()),
            ..AudioPrefs::default()
        };
    });
    session.use_interface(input);
    // The first part of the song on the guitar it was made for: picked notes from the low E
    // (a MIDI note number) on a guitar with single coils.
    let (notes, seconds) = Phrase::Arpeggio.notes(40.0);
    let volts = Interface::default().volts_at_full_scale as f32;
    let pickup = Pickup::new(PickupType::SingleCoil, PickupPosition::NeckMiddle);
    let guitar = synth::play(&notes, pickup, seconds, RATE);
    let screen = Offscreen::new(STAGE, scale);
    let mut c = Camera {
        folder,
        window: Window::new(&screen.ctx, session.clone()),
        screen,
        host: Demo {
            session: session.clone(),
            audio: AudioView {
                inputs: vec![(input.into(), 2), ("Microphone (built in)".into(), 2)],
                outputs: vec!["Headphones (USB interface)".into(), "Speakers".into()],
                midi_inputs: vec!["Foot controller".into()],
                microphones: vec!["Microphone (built in)".into()],
                status: "The audio is switched off.".into(),
                ..AudioView::default()
            },
        },
        stage: None,
        guitar: guitar.iter().map(|x| x / volts).collect(),
        played: 0,
    };

    c.song("songs/queen/bohemian-rhapsody")?;
    c.shoot("start-1-interface")?;
    c.stage = Some(session.start(RATE, Adjust::default(), false));
    c.host.audio.running = true;
    c.host.audio.delay = Some(Delay {
        input: 3.0,
        amp: 0.1,
        output: 1.7,
    });
    c.host.audio.status =
        "Running at 48 kHz, from input 1 of Analogue 1 + 2 (USB interface) to Headphones (USB interface).".into();
    c.shoot("start-1-interface-running")?;
    c.window.open_start(Some(StartStep::Guitar));
    c.shoot("start-2-guitar")?;
    let mut red = Guitar::new("Red one", Layout::ThreeSingles);
    session.save_guitar(Guitar::new("Black one", Layout::TwoHumbuckers))?;
    session.save_guitar(red.clone())?;
    c.shoot("start-2-guitars")?;
    c.window.open_start(Some(StartStep::Level));
    c.shoot("start-3-level")?;
    for (voice, (level_db, treble_db)) in red.voices.iter_mut().zip([
        (-6.1, -21.0),
        (-7.9, -19.5),
        (-7.0, -18.2),
        (-8.3, -16.4),
        (-9.8, -13.1),
    ]) {
        voice.measured = Some(Measured {
            level_db,
            treble_db,
        });
    }
    red.voices[4].measured = None;
    session.save_guitar(red.clone())?;
    c.window.open_start(Some(StartStep::Test));
    c.shoot("start-4-test")?;
    red.voices[4].measured = Some(Measured {
        level_db: -9.8,
        treble_db: -13.1,
    });
    red.knobs = Some(Knobs {
        volume_half_db: Some(-13.8),
        tone_off_db: Some(-11.2),
    });
    session.save_guitar(red)?;
    session.save_interface(Interface {
        measured: true,
        ..Interface::default()
    });
    c.window.open_start(None);
    c.shoot("room")?;
    for (name, object) in [
        ("amp", Object::Amp),
        ("drive", Object::Drive),
        ("cabinet", Object::Cab),
        ("equaliser", Object::Eq),
        ("pitch", Object::Pitch),
    ] {
        c.window.open(object);
        c.shoot(name)?;
    }
    c.window.close();
    for sheet in Sheet::ALL {
        c.window.open_sheet(Some(sheet));
        c.shoot(&format!("sheet-{sheet:?}").to_lowercase())?;
    }

    c.window.open_sheet(Some(Sheet::Library));
    c.send(Vec::new());
    c.click(pos2(960.0, 81.0));
    c.write("avenged");
    c.shoot("search")?;
    // The four ways to narrow the list down, from left to right below the search.
    c.click(pos2(960.0, 81.0));
    for _ in "avenged".chars() {
        c.key(Key::Backspace);
    }
    let (band, style, guitar, sound) = (760.0, 880.0, 990.0, 1110.0);
    let facet = |x: f32| pos2(x, 170.0);
    c.click(facet(band));
    c.shoot("library-bands")?;
    c.key(Key::Escape);
    c.click(facet(style));
    c.shoot("library-styles")?;
    c.key(Key::Escape);
    c.click(facet(guitar));
    c.shoot("library-guitars")?;
    // The second line is the player's own guitar.
    c.click(pos2(800.0, 250.0));
    c.shoot("library-my-guitar")?;
    c.click(facet(sound));
    c.click(pos2(800.0, 285.0));
    c.shoot("library-my-guitar-crunch")?;
    c.song("guitars/strat/texas-neck-lead")?;
    c.window.open_sheet(Some(Sheet::Tone));
    c.shoot("general-tone-about")?;
    c.window.open_sheet(None);
    c.shoot("general-tone")?;
    c.song("songs/queen/bohemian-rhapsody")?;

    c.window.open_sheet(None);
    // The heavy riff, which comes after the ballad and the solo, and then without its pedal.
    session.go_to(3);
    c.shoot("next-part")?;
    c.window.open(Object::Drive);
    c.shoot("pedal")?;
    c.window.close();
    let index = session.read(|s| s.performance.current_index());
    session.edit(index, |s| s.drive.on = false);
    c.shoot("pedal-off")?;
    c.song("songs/avenged-sevenfold/afterlife")?;
    c.shoot("another-song")?;
    // Five pedals on one plinth, one of them the widest there is.
    c.song("songs/the-white-stripes/seven-nation-army")?;
    let index = session.read(|s| s.performance.current_index());
    session.edit(index, |s| {
        s.drive.on = true;
        s.drive.model = DriveModel::BigFuzz;
    });
    c.shoot("five-pedals")?;
    c.window.open(Object::Drive);
    c.shoot("five-pedals-close")?;
    session.edit(index, |s| s.drive.model = DriveModel::HardDistortion);
    c.shoot("no-name-on-it")?;
    c.window.close();

    // A string that is a little flat, held long enough for the tuner to settle.
    c.song("songs/queen/bohemian-rhapsody")?;
    let flat = 110.0 * 2f64.powf(-8.0 / 1200.0);
    let string = synth::play(&[Note::new(0.0, flat, 6.0)], pickup, 6.0, RATE);
    c.guitar = string.iter().map(|x| x / volts).collect();
    c.played = 0;
    c.window.open_sheet(Some(Sheet::Tuner));
    while c.played < 2 * RATE as usize {
        c.send(Vec::new());
        std::thread::sleep(Duration::from_millis(2));
    }
    c.shoot("tuner")?;

    // A song in drop C on a guitar in standard tuning, played at home in the evening.
    c.song("songs/system-of-a-down/chop-suey")?;
    session.save_prefs(|p| {
        p.sound_as = SoundAs::Song;
        p.listening_level = 4.0;
    });
    session.go_to(1);
    c.window.open_sheet(None);
    c.shoot("drop-c")?;
    c.window.open_sheet(Some(Sheet::Guitar));
    c.shoot("drop-c-guitar")?;
    let string = synth::play(
        &[Note::new(0.0, synth::midi_hz(39.8), 6.0)],
        pickup,
        6.0,
        RATE,
    );
    c.guitar = string.iter().map(|x| x / volts).collect();
    c.played = 0;
    c.window.open_sheet(Some(Sheet::Tuner));
    while c.played < 2 * RATE as usize {
        c.send(Vec::new());
        std::thread::sleep(Duration::from_millis(2));
    }
    c.shoot("drop-c-tuner")?;
    c.window.open_sheet(None);
    c.shoot("drop-c-room")?;
    c.click(pos2(1110.0, 748.0));
    c.shoot("listening")?;
    c.click(pos2(600.0, 100.0));
    // Many strings to turn, which takes the most room.
    session.save_prefs(|p| p.sound_as = SoundAs::Tuning("Open C".into()));
    c.shoot("by-hand")?;

    // The input level raised, with an interface that is turned up too far.
    for x in &mut c.guitar {
        *x = (*x * 10.0).clamp(-1.0, 1.0);
    }
    c.host.set_control(Control::InputLevel, 4.0);
    c.window.open_sheet(Some(Sheet::Input));
    c.shoot("input-clips")?;
    c.window.open_sheet(None);
    c.shoot("room-clips")?;
    Ok(())
}
