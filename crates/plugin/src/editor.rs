//! The window of the plugin: the same one that the app shows, inside the one of the host.

use crate::params::{Echo, PluginParams};
use ampwright_session::{Adjust, Control, Session};
use ampwright_ui::{Host, STAGE, Window, zoom_for};
use egui::{Context, Rgba, Ui, Vec2, ViewportCommand, vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::{LogicalSize, NativeSize};
use nice_plug::editor::{
    Editor, HostMethods, ParentWindowHandle, ResizeHint, SizeConstraints, SpawnedEditor,
};
use nice_plug::prelude::*;
use nice_plug_egui::{
    EguiEditorHandle, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    baseview, create_egui_editor,
};
#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(windows)]
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::ValidateRect};

const SMALLEST: f32 = 0.6;
const LARGEST: f32 = 3.0;

/// How large the window is, also while it is closed.
#[derive(Clone, Copy)]
struct Scale {
    /// 1.0 is a window of the size of the stage.
    window: f32,
    /// Pixels of the screen for one logical pixel.
    screen: f64,
}

type SharedScale = Arc<Mutex<Scale>>;

fn get(scale: &SharedScale) -> Scale {
    *scale.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes a new window every time one is opened. The framework would keep the old one alive
/// after it was closed, with all its pictures, and with the amp still silent if the tuner had
/// been open.
pub struct PluginEditor {
    session: Session,
    params: Arc<PluginParams>,
    echo: Arc<Echo>,
    notifier: RepaintNotifier,
    scale: SharedScale,
}

impl PluginEditor {
    pub fn new(session: Session, params: Arc<PluginParams>, echo: Arc<Echo>) -> Self {
        let notifier = RepaintNotifier::new();
        let wake = notifier.clone();
        session.on_change(move || wake.request_repaint());
        let window = session.read(|s| s.prefs.scale).clamp(SMALLEST, LARGEST);
        Self {
            session,
            params,
            echo,
            notifier,
            scale: Arc::new(Mutex::new(Scale {
                window,
                screen: 1.0,
            })),
        }
    }
}

fn stage(scale: f32) -> LogicalSize<f32> {
    LogicalSize::new(STAGE.x * scale, STAGE.y * scale)
}

impl Editor for PluginEditor {
    type Handle = EguiEditorHandle;

    fn spawn(
        &self,
        parent: Option<ParentWindowHandle>,
        wait_for_parent: bool,
        fallback_scale_factor: Option<f64>,
        gui_context: GuiContext,
        host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Self::Handle>, Box<dyn Error>> {
        let scale = get(&self.scale).window;
        let face = Face {
            session: self.session.clone(),
            scale: self.scale.clone(),
            zoom_seen: scale,
            window: None,
            shell: Shell {
                params: self.params.clone(),
                echo: self.echo.clone(),
                context: None,
                held: None,
                pixels: Vec2::ZERO,
                screen: 1.0,
                wanted_size: None,
            },
        };
        let settings = EguiNiceSettings::new()
            .with_tile("Ampwright")
            .with_resize_hint(self.resize_hint());
        let state = EguiEditorState::from_size(stage(1.0), scale);
        create_egui_editor(state, self.notifier.clone(), settings, face)
            .ok_or("there is no window")?
            .spawn(
                parent,
                wait_for_parent,
                fallback_scale_factor,
                gui_context,
                host,
            )
    }

    fn size(&self) -> NativeSize<u32> {
        let scale = get(&self.scale);
        NativeSize::from_size(stage(scale.window).into(), scale.screen)
    }

    fn resize_hint(&self) -> ResizeHint {
        ResizeHint {
            preserve_aspect_ratio: true,
            aspect_ratio_width: STAGE.x as u32,
            aspect_ratio_height: STAGE.y as u32,
            size_constraints: SizeConstraints::Logical {
                min_size: Some(stage(SMALLEST)),
                max_size: Some(stage(LARGEST)),
            },
            ..ResizeHint::RESIZABLE
        }
    }
}

/// One open window.
struct Face {
    session: Session,
    scale: SharedScale,
    /// The zoom that the framework knows about.
    zoom_seen: f32,
    window: Option<Window>,
    shell: Shell,
}

impl NiceEguiApp for Face {
    fn build(
        &mut self,
        ctx: Context,
        gui: GuiContext,
        frame: &mut Frame,
    ) -> Result<(), baseview::HandlerError> {
        // The colour of the wall, for the moment before the first picture is there.
        frame.set_clear_color(Rgba::from_gray(0.58));
        self.shell.context = Some(gui);
        self.window = Some(Window::new(&ctx, self.session.clone()));
        Ok(())
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
        #[cfg(windows)]
        validate(frame);
        let size = frame.baseview_window().size();
        let shell = &mut self.shell;
        shell.pixels = vec2(size.physical.width as f32, size.physical.height as f32);
        shell.screen = size.scale_factor as f32;
        if let Some(window) = &mut self.window {
            window.show(ui, shell);
        }
        let ctx = ui.ctx().clone();
        if !ctx.input(|i| i.pointer.any_down()) {
            shell.let_go();
        }

        // After a change of the zoom the framework resizes the window by the same factor,
        // unless it is told another size: here the zoom follows the window, not the other way.
        let zoom = ctx.zoom_factor();
        let mut wanted = shell.wanted_size.take();
        if zoom != self.zoom_seen {
            self.zoom_seen = zoom;
            wanted = wanted.or(Some(shell.pixels / shell.screen));
            ctx.request_repaint();
        }
        if let Some(size) = wanted {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size / zoom));
        }
        let scale = Scale {
            window: zoom_for(shell.pixels, shell.screen).unwrap_or(1.0),
            screen: size.scale_factor,
        };
        *self.scale.lock().unwrap_or_else(PoisonError::into_inner) = scale;
    }
}

/// Marks the whole window as painted. The framework does that for the visible part only: when a
/// host cuts the window off, for example because it is larger than the screen, Windows would
/// ask for the rest again and again, and the host would hardly get anything else done.
#[cfg(windows)]
fn validate(frame: &Frame) {
    if let Ok(handle) = frame.baseview_window().window_handle()
        && let RawWindowHandle::Win32(window) = handle.as_raw()
    {
        // SAFETY: the window exists while it is being painted, and this is its thread.
        unsafe { ValidateRect(window.hwnd.get() as HWND, std::ptr::null()) };
    }
}

/// What the window may ask of the DAW.
struct Shell {
    params: Arc<PluginParams>,
    echo: Arc<Echo>,
    context: Option<GuiContext>,
    /// The control that the mouse is turning. A DAW records its movement as one.
    held: Option<Control>,
    pixels: Vec2,
    screen: f32,
    /// Logical size that the window should get.
    wanted_size: Option<Vec2>,
}

impl Shell {
    fn change<P: Param>(&self, param: &P, value: P::Plain) {
        if let Some(context) = &self.context {
            let setter = context.param_setter();
            setter.begin_set_parameter(param);
            setter.set_parameter(param, value);
            setter.end_set_parameter(param);
        }
    }

    fn let_go(&mut self) {
        if let Some(control) = self.held.take()
            && let Some(context) = &self.context
        {
            let setter = context.param_setter();
            setter.end_set_parameter(self.params.control(control));
        }
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.let_go();
    }
}

impl Host for Shell {
    fn is_plugin(&self) -> bool {
        true
    }

    fn adjust(&self) -> Adjust {
        self.params.adjust()
    }

    fn set_control(&mut self, control: Control, value: f32) {
        if self.held != Some(control) {
            self.let_go();
        }
        if let Some(context) = &self.context {
            let setter = context.param_setter();
            let param = self.params.control(control);
            if self.held.is_none() {
                setter.begin_set_parameter(param);
                self.held = Some(control);
            }
            setter.set_parameter(param, value);
        }
    }

    fn set_bypass(&mut self, bypass: bool) {
        self.change(&self.params.bypass, bypass);
    }

    fn edited(&mut self) {
        let edits = &self.params.edits;
        self.change(edits, (edits.value() + 1) % PluginParams::EDITS);
    }

    fn step_changed(&mut self, step: usize) {
        let part = (step as i32 + 1).min(PluginParams::PARTS);
        if self.params.part.value() != part {
            self.echo.expect(part);
            self.change(&self.params.part, part);
        }
    }

    fn set_scale(&mut self, scale: f32) {
        self.wanted_size = Some(STAGE * scale.clamp(SMALLEST, LARGEST));
    }

    fn fit(&mut self, ctx: &Context) {
        if let Some(zoom) = zoom_for(self.pixels, self.screen) {
            ampwright_ui::set_zoom(ctx, zoom);
        }
    }
}
