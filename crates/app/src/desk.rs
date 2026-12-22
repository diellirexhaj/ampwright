//! Connects the window, the session and the sound.

use crate::audio::{Audio, Backend, Controls};
use crate::window_size;
use ampwright_session::{Adjust, AudioPrefs, Control, Session};
use ampwright_ui::{AudioView, Host, Window};
use eframe::egui::{Color32, Context, Ui, ViewportCommand, Visuals};
use std::sync::Arc;
use std::time::Duration;

/// The input level is written down when it has not moved for this long.
const LEVEL_AT_REST: Duration = Duration::from_millis(600);

pub struct App {
    window: Window,
    desk: Desk,
}

struct Desk {
    ctx: Context,
    session: Session,
    controls: Arc<Controls>,
    audio: Audio,
}

impl App {
    pub fn new(ctx: &Context, session: Session, backend: Box<dyn Backend>) -> Self {
        let wake = |ctx: &Context| {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        session.on_change(wake(ctx));
        let controls = Arc::new(Controls::default());
        let audio = Audio::new(backend, session.clone(), controls.clone(), wake(ctx));
        // Somebody who has chosen an input once wants to play now, not to start the audio.
        let wish = session.read(|s| s.prefs.audio.clone());
        if wish.input.is_some() {
            audio.start(&wish);
        }
        Self {
            window: Window::new(ctx, session.clone()),
            desk: Desk {
                ctx: ctx.clone(),
                session,
                controls,
                audio,
            },
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.window.show(ui, &mut self.desk);
        self.desk.keep_level();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.desk.session.save_level();
    }

    fn clear_color(&self, _visuals: &Visuals) -> [f32; 4] {
        // The colour of the wall, for the moment before the first picture is there.
        Color32::from_gray(0xc9).to_normalized_gamma_f32()
    }
}

impl Desk {
    fn adjust_all(&self, change: impl FnOnce(&mut Adjust)) {
        self.session.adjust(change);
        self.controls.set(&self.adjust());
    }

    fn keep_level(&self) {
        let Some(moved) = self.session.read(|s| s.level_moved) else {
            return;
        };
        if moved.elapsed() >= LEVEL_AT_REST {
            self.session.save_level();
        } else {
            self.ctx.request_repaint_after(LEVEL_AT_REST);
        }
    }
}

impl Host for Desk {
    fn is_plugin(&self) -> bool {
        false
    }

    fn adjust(&self) -> Adjust {
        self.session.read(|s| s.adjust)
    }

    fn set_control(&mut self, control: Control, value: f32) {
        self.adjust_all(|a| a.set(control, value));
    }

    fn set_bypass(&mut self, bypass: bool) {
        self.adjust_all(|a| a.bypass = bypass);
    }

    fn audio(&mut self) -> Option<AudioView> {
        Some(self.audio.view())
    }

    fn start_audio(&mut self, devices: &AudioPrefs) {
        self.audio.start(devices);
    }

    fn stop_audio(&mut self) {
        self.audio.stop();
    }

    fn set_scale(&mut self, scale: f32) {
        let size = window_size(scale, self.ctx.zoom_factor());
        self.ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    }
}
