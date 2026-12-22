//! Draws the window into PNG files, without a window and without audio:
//!
//! ```text
//! cargo run --release -p ampwright-ui --example screenshots -- <folder> [pixels per point]
//! ```

use ampwright_session::{Adjust, Control, Guitar, Layout, Paths, Session};
use ampwright_ui::offscreen::Offscreen;
use ampwright_ui::{Host, Object, STAGE, Sheet, Window};
use egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

struct Demo(Session);

impl Host for Demo {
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
}

struct Camera {
    folder: PathBuf,
    screen: Offscreen,
    window: Window,
    host: Demo,
}

impl Camera {
    fn send(&mut self, events: Vec<Event>) -> egui::FullOutput {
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
            std::thread::sleep(Duration::from_millis(2));
        }
        let picture = self.screen.draw(output);
        let file = self.folder.join(format!("{name}.png"));
        image::save_buffer(
            &file,
            &picture.rgba,
            picture.width as u32,
            picture.height as u32,
            image::ColorType::Rgba8,
        )?;
        println!("{}", file.display());
        Ok(())
    }

    fn song(&mut self, key: &str) -> Result<(), Box<dyn Error>> {
        let session = &self.host.0;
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
    session.save_guitar(Guitar::new("Red one", Layout::ThreeSingles))?;
    let screen = Offscreen::new(STAGE, scale);
    let mut c = Camera {
        folder,
        window: Window::new(&screen.ctx, session.clone()),
        screen,
        host: Demo(session.clone()),
    };

    c.song("songs/queen/bohemian-rhapsody")?;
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
    for sheet in Sheet::ALL {
        c.window.open_sheet(Some(sheet));
        c.shoot(&format!("sheet-{sheet:?}").to_lowercase())?;
    }

    c.window.open_sheet(Some(Sheet::Library));
    c.send(Vec::new());
    c.click(pos2(960.0, 81.0));
    c.write("avenged");
    c.shoot("search")?;

    c.window.open_sheet(None);
    c.window.close();
    // The heavy riff, which comes after the ballad and the solo, and then without its pedal.
    session.go_to(3);
    c.shoot("next-part")?;
    let index = session.read(|s| s.performance.current_index());
    session.edit(index, |s| s.drive.on = false);
    c.shoot("pedal-off")?;
    c.song("songs/avenged-sevenfold/afterlife")?;
    c.shoot("another-song")?;
    Ok(())
}
