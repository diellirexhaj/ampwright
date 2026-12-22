//! Draws the window without a window. Whatever could wait for itself has a time limit, so that
//! a lock taken twice is a failed test and not one that never ends.

use ampwright_session::{Adjust, Control, Guitar, Layout, Paths, Session};
use ampwright_ui::offscreen::Offscreen;
use ampwright_ui::{AudioView, Host, Object, STAGE, Sheet, StartStep, Window};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

/// Runs `f` on a thread of its own and fails if it takes longer than this.
fn within(limit: Duration, f: impl FnOnce() + Send + 'static) {
    let (done, wait) = channel();
    let worker = thread::spawn(move || {
        f();
        let _ = done.send(());
    });
    match wait.recv_timeout(limit) {
        Err(RecvTimeoutError::Timeout) => panic!("not finished after {limit:?}: it is locked up"),
        // Without a message, the thread has panicked: `join` hands that on.
        _ => worker
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e)),
    }
}

/// A host that looks into the session whenever it is asked for something, like the app.
struct Nosy(Session);

impl Nosy {
    fn look(&self) -> Adjust {
        self.0.read(|s| s.adjust)
    }
}

impl Host for Nosy {
    fn is_plugin(&self) -> bool {
        self.look();
        false
    }

    fn adjust(&self) -> Adjust {
        self.look()
    }

    fn set_control(&mut self, control: Control, value: f32) {
        self.0.set_control(control, value);
    }

    fn set_bypass(&mut self, bypass: bool) {
        self.0.adjust(|a| a.bypass = bypass);
    }

    fn edited(&mut self) {
        self.look();
    }

    fn step_changed(&mut self, _step: usize) {
        self.look();
    }

    fn audio(&mut self) -> Option<AudioView> {
        self.look();
        Some(AudioView::default())
    }
}

fn song() -> Session {
    let session = Session::new(Paths::none());
    session
        .save_guitar(Guitar::new("Red one", Layout::ThreeSingles))
        .unwrap();
    let preset = session.read(|s| s.library.get("songs/queen/bohemian-rhapsody").cloned());
    session.open(&preset.unwrap(), None);
    session
}

#[test]
fn a_host_may_read_the_session_in_every_view() {
    within(Duration::from_secs(60), || {
        let session = song();
        let mut host = Nosy(session.clone());
        let mut screen = Offscreen::new(STAGE, 1.0);
        let mut window = Window::new(&screen.ctx, session.clone());
        for step in StartStep::ALL {
            window.open_start(Some(step));
            screen.frame(0.05, Vec::new(), |ui| window.show(ui, &mut host));
        }
        window.open_start(None);
        screen.frame(0.05, Vec::new(), |ui| window.show(ui, &mut host));
        for object in Object::ALL {
            window.open(object);
            screen.frame(0.05, Vec::new(), |ui| window.show(ui, &mut host));
        }
        for sheet in Sheet::ALL {
            window.open_sheet(Some(sheet));
            screen.frame(0.05, Vec::new(), |ui| window.show(ui, &mut host));
        }
        // The step changes from outside, which the window passes on to the host.
        window.open_sheet(None);
        session.next();
        screen.frame(0.05, Vec::new(), |ui| window.show(ui, &mut host));
        assert!(window.frames() >= 19);
    });
}
