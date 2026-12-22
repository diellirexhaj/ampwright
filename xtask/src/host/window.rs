//! Opens the window of the plugin inside one of the test host, clicks on it and takes a
//! picture. The input is a synthetic guitar; no sound device is involved.

use super::{Instance, ensure, ok, rms};
use crate::Result;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComWrapper};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 480;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// The window around the plugin's one.
struct Parent(HWND);

impl Parent {
    fn new() -> Result<Self> {
        let name = wide("ampwright-check");
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let mut class: WNDCLASSW = std::mem::zeroed();
            class.lpfnWndProc = Some(procedure);
            class.hInstance = GetModuleHandleW(null());
            class.lpszClassName = name.as_ptr();
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WS_EX_NOACTIVATE,
                name.as_ptr(),
                wide("Ampwright check").as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                40,
                40,
                400,
                300,
                null_mut(),
                null_mut(),
                class.hInstance,
                null(),
            );
            ensure("no parent window", !window.is_null())?;
            Ok(Self(window))
        }
    }

    /// Gives the inside of the window this size.
    fn resize(&self, width: i32, height: i32) {
        unsafe {
            let mut outer = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            AdjustWindowRect(&mut outer, WS_OVERLAPPEDWINDOW, 0);
            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            let (width, height) = (outer.right - outer.left, outer.bottom - outer.top);
            SetWindowPos(self.0, null_mut(), 0, 0, width, height, flags);
        }
    }

    fn child(&self) -> HWND {
        unsafe { GetWindow(self.0, GW_CHILD) }
    }
}

impl Drop for Parent {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}

/// Lets the plugin choose the size of its window.
struct PlugFrame {
    parent: HWND,
    requests: Cell<u32>,
}

impl Class for PlugFrame {
    type Interfaces = (IPlugFrame,);
}

impl IPlugFrameTrait for PlugFrame {
    unsafe fn resizeView(&self, view: *mut IPlugView, size: *mut ViewRect) -> tresult {
        self.requests.set(self.requests.get() + 1);
        let (width, height) =
            unsafe { ((*size).right - (*size).left, (*size).bottom - (*size).top) };
        // Not dropped, because it is only borrowed.
        let parent = std::mem::ManuallyDrop::new(Parent(self.parent));
        parent.resize(width, height);
        match unsafe { vst3::ComRef::from_raw(view) } {
            Some(view) => unsafe { view.onSize(size) },
            None => kInvalidArgument,
        }
    }
}

struct Desk<'a> {
    plugin: &'a Instance,
    parent: Parent,
    view: ComPtr<IPlugView>,
    guitar: Vec<f32>,
    played: Cell<usize>,
    /// What the window has told the host.
    seen: RefCell<Vec<(ParamID, ParamValue)>>,
}

impl Desk<'_> {
    /// Lets time pass, with the guitar playing.
    fn wait(&self, time: Duration) -> Result<()> {
        let end = Instant::now() + time;
        let mut messages = 0;
        while Instant::now() < end {
            unsafe {
                let mut message: MSG = std::mem::zeroed();
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                    // A window that asks to be painted without end would block the host.
                    messages += 1;
                    ensure(
                        format!(
                            "the window does not rest, last message {:#x}",
                            message.message
                        ),
                        messages < 20_000,
                    )?;
                }
            }
            let start = self.played.get() % (self.guitar.len() - BLOCK);
            self.played.set(start + BLOCK);
            let changes = self.plugin.handler.edits.borrow_mut().split_off(0);
            self.plugin
                .play(&self.guitar[start..start + BLOCK], BLOCK, 1, &changes)?;
            self.seen.borrow_mut().extend(changes);
            std::thread::sleep(Duration::from_millis(8));
        }
        Ok(())
    }

    /// What comes out of the plugin at the moment.
    fn level(&self) -> Result<f32> {
        Ok(rms(&self.plugin.play(&self.guitar, BLOCK, 1, &[])?[0]))
    }

    fn open(&self) -> Result<()> {
        let (width, height) = self.size()?;
        self.parent.resize(width, height);
        let parent = self.parent.0.cast::<c_void>();
        let started = Instant::now();
        ok("attached", unsafe {
            self.view.attached(parent, kPlatformTypeHWND)
        })?;
        println!("window open after {} ms", started.elapsed().as_millis());
        unsafe { ShowWindow(self.parent.0, SW_SHOWNOACTIVATE) };
        // Hosts ask for the size again, because only now the screen is known.
        let (width, height) = self.size()?;
        self.parent.resize(width, height);
        Ok(())
    }

    fn close(&self) -> Result<()> {
        ok("removed", unsafe { self.view.removed() })?;
        unsafe { ShowWindow(self.parent.0, SW_HIDE) };
        Ok(())
    }

    /// The host drags the corner of the window.
    fn drag(&self, width: i32, height: i32) -> Result<()> {
        let mut r = ViewRect {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        unsafe {
            ok("canResize", self.view.canResize())?;
            ok("checkSizeConstraint", self.view.checkSizeConstraint(&mut r))?;
        }
        ensure(
            format!("{width} x {height} became {} x {}", r.right, r.bottom),
            (r.right - width).abs() < 3 && (r.bottom - height).abs() < 3,
        )?;
        self.parent.resize(r.right, r.bottom);
        ok("onSize", unsafe { self.view.onSize(&mut r) })?;
        self.wait(Duration::from_millis(600))?;
        ensure(
            format!("the window went on to {:?}", self.size()?),
            self.size()? == (r.right, r.bottom),
        )
    }

    fn size(&self) -> Result<(i32, i32)> {
        let mut r = ViewRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        ok("getSize", unsafe { self.view.getSize(&mut r) })?;
        Ok((r.right - r.left, r.bottom - r.top))
    }

    /// A click at a place given in parts of the width and height.
    fn click(&self, x: f32, y: f32) -> Result<()> {
        let child = self.parent.child();
        let (width, height) = self.size()?;
        let (x, y) = ((x * width as f32) as isize, (y * height as f32) as isize);
        let at = y << 16 | x;
        for (message, keys) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
            unsafe { PostMessageW(child, message, keys as usize, at) };
            self.wait(Duration::from_millis(80))?;
        }
        Ok(())
    }

    fn picture(&self, file: &Path) -> Result<()> {
        let (width, height) = self.size()?;
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe {
            let screen = GetDC(null_mut());
            let memory = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let old = SelectObject(memory, bitmap);
            // PW_CLIENTONLY and PW_RENDERFULLCONTENT, which OpenGL needs.
            PrintWindow(self.parent.0, memory, 3);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let to = pixels.as_mut_ptr().cast::<c_void>();
            GetDIBits(
                memory,
                bitmap,
                0,
                height as u32,
                to,
                &mut info,
                DIB_RGB_COLORS,
            );
            SelectObject(memory, old);
            DeleteObject(bitmap);
            DeleteDC(memory);
            ReleaseDC(null_mut(), screen);
        }
        let rgb: Vec<u8> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[b, g, r, _]| [*r, *g, *b])
            .collect();
        let bright = rgb.iter().filter(|c| **c > 60).count();
        image::save_buffer(
            file,
            &rgb,
            width as u32,
            height as u32,
            image::ColorType::Rgb8,
        )?;
        println!("{}", file.display());
        ensure("the window is dark", bright > rgb.len() / 2)
    }
}

/// Runs through what a player does with the window. `song` has at least two parts.
pub(super) fn check(plugin: &Instance, song: &[u8], folder: &Path) -> Result<()> {
    std::fs::create_dir_all(folder)?;
    ok("setState", plugin.restore(song))?;
    plugin.start(RATE, BLOCK, SpeakerArr::kMono)?;
    let guitar = ampwright_engine::synth::test_guitar(Default::default(), 4.0, RATE);
    let view = unsafe { ComPtr::from_raw(plugin.controller.createView(ViewType::kEditor)) };
    let desk = Desk {
        plugin,
        parent: Parent::new()?,
        view: view.ok_or("there is no window")?,
        guitar: guitar.iter().map(|x| x / 4.36).collect(),
        played: Cell::new(0),
        seen: RefCell::default(),
    };
    let frame = ComWrapper::new(PlugFrame {
        parent: desk.parent.0,
        requests: Cell::new(0),
    });
    let as_frame = frame.to_com_ptr::<IPlugFrame>().ok_or("no frame")?;
    unsafe {
        ok(
            "isPlatformTypeSupported",
            desk.view.isPlatformTypeSupported(kPlatformTypeHWND),
        )?;
        ok("setFrame", desk.view.setFrame(as_frame.as_ptr()))?;
    }

    desk.open()?;
    desk.wait(Duration::from_secs(3))?;
    let first = desk.size()?;
    println!("{} x {}", first.0, first.1);
    desk.picture(&folder.join("plugin.png"))?;
    ensure(
        "the window changes parameters by itself",
        desk.seen.borrow().is_empty(),
    )?;

    // The name of the next part, at the bottom.
    let part = plugin.param("Part")?;
    desk.click(806.0 / 1200.0, 722.0 / 760.0)?;
    desk.wait(Duration::from_millis(500))?;
    let seen = desk.seen.take();
    ensure(
        format!("a click on the next part gave {seen:?}"),
        seen.len() == 1 && seen[0].0 == part && (seen[0].1 * 63.0 - 1.0).abs() < 0.01,
    )?;
    desk.picture(&folder.join("plugin-next.png"))?;

    // Larger than many screens, so Windows cuts it off. It has to rest all the same.
    desk.drag(1800, 1140)?;
    desk.drag(1500, 950)?;
    desk.picture(&folder.join("plugin-large.png"))?;
    desk.drag(900, 570)?;
    desk.picture(&folder.join("plugin-small.png"))?;

    // The tuner silences the amp, but not for longer than it can be seen.
    let playing = desk.level()?;
    desk.click(1055.0 / 1200.0, 37.0 / 760.0)?;
    desk.wait(Duration::from_millis(500))?;
    desk.level()?;
    let silent = desk.level()?;
    desk.picture(&folder.join("plugin-tuner.png"))?;
    desk.close()?;
    desk.level()?;
    let again = desk.level()?;
    println!("level {playing:.3}, with the tuner {silent:.3}, window closed {again:.3}");
    ensure(
        "the tuner does not silence the amp",
        silent < playing * 0.01,
    )?;
    ensure("the amp stays silent", again > playing * 0.5)?;

    for _ in 0..3 {
        desk.open()?;
        desk.wait(Duration::from_millis(400))?;
        ensure("the size was forgotten", desk.size()? == (900, 570))?;
        desk.close()?;
    }
    println!("the window asked {} times for a size", frame.requests.get());
    unsafe { desk.view.setFrame(null_mut()) };
    Ok(())
}
