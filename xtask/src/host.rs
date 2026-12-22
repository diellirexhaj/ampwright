//! A small VST3 host without a sound card or a window: loads the finished plugin the way a DAW
//! does and checks that it behaves.

// The constants have other types on other systems.
#![allow(clippy::unnecessary_cast)]

#[cfg(windows)]
mod window;

use crate::Result;
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void};
use std::path::Path;
use std::ptr::null_mut;
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComWrapper};

fn ok(what: &str, result: tresult) -> Result<()> {
    if result == kResultOk {
        Ok(())
    } else {
        Err(format!("{what} answered {result}").into())
    }
}

fn ensure(what: impl Into<String>, condition: bool) -> Result<()> {
    condition.then_some(()).ok_or_else(|| what.into().into())
}

fn text(chars: &[c_char]) -> String {
    chars
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8 as char)
        .collect()
}

fn wide_text(chars: &[TChar]) -> String {
    let chars: Vec<u16> = chars
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u16)
        .collect();
    String::from_utf16_lossy(&chars)
}

/// What the plugin gets to know about its host.
struct Application;

impl Class for Application {
    type Interfaces = (IHostApplication,);
}

impl IHostApplicationTrait for Application {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        let name = unsafe { &mut *name };
        name.fill(0);
        for (slot, c) in name.iter_mut().zip("Ampwright check".encode_utf16()) {
            *slot = c as TChar;
        }
        kResultOk
    }

    unsafe fn createInstance(&self, _: *mut TUID, _: *mut TUID, _: *mut *mut c_void) -> tresult {
        kNotImplemented
    }
}

/// Takes notes of what the plugin tells the host.
#[derive(Default)]
struct Handler {
    edits: RefCell<Vec<(ParamID, ParamValue)>>,
    restarts: Cell<i32>,
}

impl Class for Handler {
    type Interfaces = (IComponentHandler,);
}

impl IComponentHandlerTrait for Handler {
    unsafe fn beginEdit(&self, _: ParamID) -> tresult {
        kResultOk
    }

    unsafe fn performEdit(&self, id: ParamID, value: ParamValue) -> tresult {
        self.edits.borrow_mut().push((id, value));
        kResultOk
    }

    unsafe fn endEdit(&self, _: ParamID) -> tresult {
        kResultOk
    }

    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        self.restarts.set(self.restarts.get() | flags);
        kResultOk
    }
}

/// A piece of memory that the plugin sees as a file.
#[derive(Default)]
struct Memory {
    bytes: RefCell<Vec<u8>>,
    position: Cell<usize>,
}

impl Class for Memory {
    type Interfaces = (IBStream,);
}

impl IBStreamTrait for Memory {
    unsafe fn read(&self, buffer: *mut c_void, count: int32, done: *mut int32) -> tresult {
        let bytes = self.bytes.borrow();
        let start = self.position.get().min(bytes.len());
        let count = (count.max(0) as usize).min(bytes.len() - start);
        unsafe {
            std::ptr::copy_nonoverlapping(bytes[start..].as_ptr(), buffer.cast(), count);
            if !done.is_null() {
                *done = count as int32;
            }
        }
        self.position.set(start + count);
        kResultOk
    }

    unsafe fn write(&self, buffer: *mut c_void, count: int32, done: *mut int32) -> tresult {
        let new = unsafe { std::slice::from_raw_parts(buffer.cast::<u8>(), count as usize) };
        let mut bytes = self.bytes.borrow_mut();
        let start = self.position.get();
        let len = bytes.len().max(start + new.len());
        bytes.resize(len, 0);
        bytes[start..start + new.len()].copy_from_slice(new);
        self.position.set(start + new.len());
        if !done.is_null() {
            unsafe { *done = count };
        }
        kResultOk
    }

    unsafe fn seek(&self, offset: int64, mode: int32, result: *mut int64) -> tresult {
        let base = match mode {
            0 => 0,
            1 => self.position.get() as i64,
            _ => self.bytes.borrow().len() as i64,
        };
        self.position.set((base + offset).max(0) as usize);
        if !result.is_null() {
            unsafe { *result = self.position.get() as i64 };
        }
        kResultOk
    }

    unsafe fn tell(&self, position: *mut int64) -> tresult {
        unsafe { *position = self.position.get() as i64 };
        kResultOk
    }
}

/// Parameter values that go along with one block.
struct Changes(Vec<ComPtr<IParamValueQueue>>);

struct Queue(ParamID, ParamValue);

impl Class for Changes {
    type Interfaces = (IParameterChanges,);
}

impl IParameterChangesTrait for Changes {
    unsafe fn getParameterCount(&self) -> int32 {
        self.0.len() as int32
    }

    unsafe fn getParameterData(&self, index: int32) -> *mut IParamValueQueue {
        self.0
            .get(index as usize)
            .map_or(null_mut(), ComPtr::as_ptr)
    }

    unsafe fn addParameterData(&self, _: *const ParamID, _: *mut int32) -> *mut IParamValueQueue {
        null_mut()
    }
}

impl Class for Queue {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for Queue {
    unsafe fn getParameterId(&self) -> ParamID {
        self.0
    }

    unsafe fn getPointCount(&self) -> int32 {
        1
    }

    unsafe fn getPoint(&self, _: int32, offset: *mut int32, value: *mut ParamValue) -> tresult {
        unsafe {
            *offset = 0;
            *value = self.1;
        }
        kResultOk
    }

    unsafe fn addPoint(&self, _: int32, _: ParamValue, _: *mut int32) -> tresult {
        kResultFalse
    }
}

struct Param {
    id: ParamID,
    title: String,
    flags: i32,
}

/// One loaded plugin, switched on.
struct Instance {
    component: ComPtr<IComponent>,
    processor: ComPtr<IAudioProcessor>,
    controller: ComPtr<IEditController>,
    handler: ComWrapper<Handler>,
    params: Vec<Param>,
    active: Cell<bool>,
}

impl Instance {
    fn new(factory: &ComPtr<IPluginFactory>, class: &TUID) -> Result<Self> {
        let host = ComWrapper::new(Application)
            .to_com_ptr::<FUnknown>()
            .ok_or("no host")?;
        let mut object = null_mut();
        let component = unsafe {
            let iid = IComponent_iid;
            ok(
                "createInstance",
                factory.createInstance(class.as_ptr(), iid.as_ptr(), &mut object),
            )?;
            ComPtr::from_raw(object.cast::<IComponent>()).ok_or("no component")?
        };
        ok("initialize", unsafe { component.initialize(host.as_ptr()) })?;
        let processor = component.cast::<IAudioProcessor>().ok_or("no processor")?;
        let controller = component.cast::<IEditController>().ok_or("no controller")?;
        let handler = ComWrapper::new(Handler::default());
        let as_handler = handler
            .to_com_ptr::<IComponentHandler>()
            .ok_or("no handler")?;
        ok("setComponentHandler", unsafe {
            controller.setComponentHandler(as_handler.as_ptr())
        })?;
        let mut params = Vec::new();
        for index in 0..unsafe { controller.getParameterCount() } {
            let mut info: ParameterInfo = unsafe { std::mem::zeroed() };
            ok("getParameterInfo", unsafe {
                controller.getParameterInfo(index, &mut info)
            })?;
            params.push(Param {
                id: info.id,
                title: wide_text(&{ info.title }),
                flags: info.flags,
            });
        }
        Ok(Self {
            component,
            processor,
            controller,
            handler,
            params,
            active: Cell::new(false),
        })
    }

    fn param(&self, title: &str) -> Result<ParamID> {
        self.params
            .iter()
            .find(|p| p.title == title)
            .map(|p| p.id)
            .ok_or_else(|| format!("there is no parameter {title:?}").into())
    }

    fn start(&self, rate: f64, block: usize, inputs: SpeakerArrangement) -> Result<()> {
        self.stop()?;
        let mut setup = ProcessSetup {
            processMode: ProcessModes_::kRealtime as i32,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
            maxSamplesPerBlock: block as i32,
            sampleRate: rate,
        };
        let (mut inputs, mut outputs) = (inputs, SpeakerArr::kStereo);
        unsafe {
            ok(
                "setBusArrangements",
                self.processor
                    .setBusArrangements(&mut inputs, 1, &mut outputs, 1),
            )?;
            ok(
                "setupProcessing",
                self.processor.setupProcessing(&mut setup),
            )?;
            let audio = MediaTypes_::kAudio as i32;
            for direction in [BusDirections_::kInput, BusDirections_::kOutput] {
                ok(
                    "activateBus",
                    self.component.activateBus(audio, direction as i32, 0, 1),
                )?;
            }
            ok("setActive", self.component.setActive(1))?;
            // Many plugins and hosts do not care about the answer of this one.
            self.processor.setProcessing(1);
        }
        self.active.set(true);
        Ok(())
    }

    fn stop(&self) -> Result<()> {
        if self.active.replace(false) {
            unsafe {
                self.processor.setProcessing(0);
                ok("setActive(0)", self.component.setActive(0))?;
            }
        }
        Ok(())
    }

    /// Plays a mono signal, in blocks of changing size. The parameters change with the first.
    fn play(
        &self,
        input: &[f32],
        block: usize,
        channels: usize,
        changes: &[(ParamID, ParamValue)],
    ) -> Result<[Vec<f32>; 2]> {
        let mut out = [Vec::new(), Vec::new()];
        let mut rest = input;
        let mut seed = 1u32;
        while !rest.is_empty() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (1 + (seed >> 8) as usize % block).min(rest.len());
            let (now, later) = rest.split_at(n);
            rest = later;
            let mut in_data = vec![now.to_vec(); channels];
            let mut out_data = [vec![0f32; n], vec![0f32; n]];
            let mut in_ptrs: Vec<*mut f32> = in_data.iter_mut().map(|c| c.as_mut_ptr()).collect();
            let mut out_ptrs: Vec<*mut f32> = out_data.iter_mut().map(|c| c.as_mut_ptr()).collect();
            let bus = |ptrs: &mut Vec<*mut f32>| AudioBusBuffers {
                numChannels: ptrs.len() as i32,
                silenceFlags: 0,
                __field0: AudioBusBuffers__type0 {
                    channelBuffers32: ptrs.as_mut_ptr(),
                },
            };
            let (mut inputs, mut outputs) = (bus(&mut in_ptrs), bus(&mut out_ptrs));
            let now = if out[0].is_empty() { changes } else { &[] };
            let queues = now
                .iter()
                .filter_map(|(id, value)| ComWrapper::new(Queue(*id, *value)).to_com_ptr())
                .collect();
            let changes = ComWrapper::new(Changes(queues))
                .to_com_ptr::<IParameterChanges>()
                .ok_or("no changes")?;
            let mut data = ProcessData {
                processMode: ProcessModes_::kRealtime as i32,
                symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
                numSamples: n as i32,
                numInputs: 1,
                numOutputs: 1,
                inputs: &mut inputs,
                outputs: &mut outputs,
                inputParameterChanges: changes.as_ptr(),
                outputParameterChanges: null_mut(),
                inputEvents: null_mut(),
                outputEvents: null_mut(),
                processContext: null_mut(),
            };
            ok("process", unsafe { self.processor.process(&mut data) })?;
            for (all, new) in out.iter_mut().zip(&out_data) {
                all.extend_from_slice(new);
            }
        }
        ensure(
            "the output contains numbers that are none",
            out.iter().flatten().all(|x| x.is_finite() && x.abs() < 4.0),
        )?;
        Ok(out)
    }

    fn state(&self) -> Result<Vec<u8>> {
        let memory = ComWrapper::new(Memory::default());
        let stream = memory.to_com_ptr::<IBStream>().ok_or("no stream")?;
        ok("getState", unsafe {
            self.component.getState(stream.as_ptr())
        })?;
        Ok(memory.bytes.take())
    }

    fn restore(&self, bytes: &[u8]) -> tresult {
        let stream = || {
            ComWrapper::new(Memory {
                bytes: RefCell::new(bytes.to_vec()),
                position: Cell::new(0),
            })
            .to_com_ptr::<IBStream>()
        };
        let (Some(a), Some(b)) = (stream(), stream()) else {
            return kInternalError;
        };
        unsafe {
            let result = self.component.setState(a.as_ptr());
            self.controller.setComponentState(b.as_ptr());
            result
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        let _ = self.stop();
        unsafe {
            self.controller.setComponentHandler(null_mut());
            self.component.terminate();
        }
    }
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Loads the plugin file and runs all checks that need no window. Returns `false` if something
/// is wrong.
pub fn check(file: &Path) -> Result<bool> {
    load(file, run)
}

/// Opens the window of the plugin and puts pictures of it into a folder.
#[cfg(windows)]
pub fn check_window(file: &Path, folder: &Path) -> Result<bool> {
    load(file, |factory| {
        let mut class: PClassInfo = unsafe { std::mem::zeroed() };
        ok("getClassInfo", unsafe {
            factory.getClassInfo(0, &mut class)
        })?;
        let plugin = Instance::new(factory, &class.cid)?;
        let song = song_state(&plugin.state()?)?;
        window::check(&plugin, &song, folder)
    })
}

#[cfg(not(windows))]
pub fn check_window(_: &Path, _: &Path) -> Result<bool> {
    Err("the window can only be checked on Windows".into())
}

fn load(file: &Path, run: impl FnOnce(&ComPtr<IPluginFactory>) -> Result<()>) -> Result<bool> {
    // The plugin must not read or change the files of a player on this computer.
    let home = tempfile::tempdir()?;
    std::fs::write(
        home.path().join("settings.toml"),
        "first_run_done = true\nlistening_level = 4.0\n",
    )?;
    // SAFETY: no other thread is running yet.
    unsafe { std::env::set_var("AMPWRIGHT_HOME", home.path()) };
    type Entry = unsafe extern "system" fn() -> bool;
    type GetFactory = unsafe extern "system" fn() -> *mut IPluginFactory;
    // SAFETY: this is the plugin that was built from this repository.
    let library = unsafe { libloading::Library::new(file)? };
    unsafe {
        if let Ok(init) = library.get::<Entry>(b"InitDll") {
            ensure("InitDll failed", init())?;
        }
    }
    let result = unsafe {
        let factory = library.get::<GetFactory>(b"GetPluginFactory")?();
        ComPtr::from_raw(factory)
            .ok_or("the plugin has no factory".into())
            .and_then(|factory| run(&factory))
    };
    unsafe {
        if let Ok(exit) = library.get::<Entry>(b"ExitDll") {
            exit();
        }
    }
    // Threads of the plugin may still be on their way out.
    std::mem::forget(library);
    result.map(|()| true)
}

fn run(factory: &ComPtr<IPluginFactory>) -> Result<()> {
    let classes = unsafe { factory.countClasses() };
    ensure("one plugin is expected", classes == 1)?;
    let mut class: PClassInfo = unsafe { std::mem::zeroed() };
    ok("getClassInfo", unsafe {
        factory.getClassInfo(0, &mut class)
    })?;
    println!("{} ({})", text(&class.name), text(&class.category));
    ensure("wrong name", text(&class.name) == "Ampwright")?;

    let rate = 48_000.0;
    let plugin = Instance::new(factory, &class.cid)?;
    let visible = plugin
        .params
        .iter()
        .filter(|p| p.flags & ParameterInfo_::ParameterFlags_::kIsHidden as i32 == 0)
        .count();
    println!(
        "{} parameters, {visible} of them visible",
        plugin.params.len()
    );
    let bypass = plugin.param("Bypass")?;
    let part = plugin.param("Part")?;
    ensure("the bypass switch is not marked as one", {
        let flag = ParameterInfo_::ParameterFlags_::kIsBypass as i32;
        plugin
            .params
            .iter()
            .any(|p| p.id == bypass && p.flags & flag != 0)
    })?;

    let guitar = ampwright_engine::synth::test_guitar(Default::default(), 1.0, rate);
    // The test signal is in volts; without calibration full scale means a bit more than 4 V.
    let guitar: Vec<f32> = guitar.iter().map(|x| x / 4.36).collect();

    for (rate, block, arrangement, channels) in [
        (44_100.0, 64, SpeakerArr::kMono, 1),
        (48_000.0, 512, SpeakerArr::kStereo, 2),
        (96_000.0, 1024, SpeakerArr::kMono, 1),
        (192_000.0, 4096, SpeakerArr::kStereo, 2),
    ] {
        plugin.start(rate, block, arrangement)?;
        let latency = unsafe { plugin.processor.getLatencySamples() };
        let out = plugin.play(&guitar, block, channels, &[(bypass, 0.0)])?;
        let level = rms(&out[0]);
        println!("{rate} Hz, up to {block} samples: latency {latency}, level {level:.3}");
        ensure("no sound", level > 0.005)?;
        // A click through the bypassed plugin shows whether the reported latency is true.
        plugin.play(
            &vec![0.0; rate as usize / 4],
            block,
            channels,
            &[(bypass, 1.0)],
        )?;
        let mut click = vec![0.0; 4096];
        click[100] = 0.5;
        let out = plugin.play(&click, block, channels, &[])?;
        let peak = (0..out[0].len())
            .max_by(|a, b| out[0][*a].abs().total_cmp(&out[0][*b].abs()))
            .unwrap_or(0);
        ensure(
            format!("latency is {} samples, not {latency}", peak - 100),
            peak == 100 + latency as usize,
        )?;
    }

    // Parts of a song, chosen by the host. The state is written like a project file.
    plugin.start(rate, 256, SpeakerArr::kMono)?;
    let song = song_state(&plugin.state()?)?;
    ok("setState", plugin.restore(&song))?;
    plugin.start(rate, 256, SpeakerArr::kMono)?;
    let first = plugin.play(&guitar, 256, 1, &[(bypass, 0.0)])?;
    std::thread::sleep(std::time::Duration::from_millis(500));
    let third = plugin.play(&guitar, 256, 1, &[(part, 2.0 / 63.0)])?;
    let difference: Vec<f32> = first[0].iter().zip(&third[0]).map(|(a, b)| a - b).collect();
    ensure("another part sounds the same", rms(&difference) > 0.01)?;

    // A second instance with the saved state must sound like the first one.
    let saved = plugin.state()?;
    let twin = Instance::new(factory, &class.cid)?;
    ok("setState", twin.restore(&saved))?;
    let play_again = |i: &Instance| -> Result<[Vec<f32>; 2]> {
        i.start(rate, 256, SpeakerArr::kMono)?;
        i.play(&guitar, 256, 1, &[])
    };
    ensure(
        "a restored project sounds different",
        play_again(&plugin)?[0] == play_again(&twin)?[0],
    )?;

    // Damaged project files must not hurt anybody.
    for broken in [&b""[..], b"x", &saved[..saved.len() / 2], &[0xff; 300]] {
        twin.restore(broken);
    }
    play_again(&twin)?;

    // Every parameter from one end to the other while playing.
    for p in &plugin.params {
        if p.id == bypass || p.flags & ParameterInfo_::ParameterFlags_::kIsHidden as i32 != 0 {
            continue;
        }
        for value in [0.0, 1.0] {
            twin.play(&guitar[..2400], 256, 1, &[(p.id, value)])?;
        }
        let default = unsafe { plugin.controller.getParamNormalized(p.id) };
        twin.play(&guitar[..480], 256, 1, &[(p.id, default)])?;
    }

    ensure(
        "the plugin edits parameters by itself",
        plugin.handler.edits.borrow().is_empty(),
    )?;
    println!(
        "restart flags sent to the host: {:#x}",
        plugin.handler.restarts.get()
    );
    for _ in 0..5 {
        Instance::new(factory, &class.cid)?;
    }
    let view = unsafe { ComPtr::from_raw(plugin.controller.createView(ViewType::kEditor)) };
    ensure("there is no window", view.is_some())?;
    Ok(())
}

/// Replaces the tone in a saved state by a song from the library.
fn song_state(state: &[u8]) -> Result<Vec<u8>> {
    let text = String::from_utf8(state.to_vec())?;
    let mut json: serde_json::Value = serde_json::from_str(&text)?;
    let key = "songs/queen/bohemian-rhapsody";
    let preset = ampwright_presets::builtin()
        .iter()
        .find(|p| p.key == key)
        .ok_or("the test song is missing")?;
    let mut table = toml::Table::new();
    table.insert("key".into(), key.into());
    table.insert("preset".into(), ampwright_presets::write(preset).into());
    let field = json
        .pointer_mut("/fields/session")
        .ok_or("the state has no session")?;
    *field = table.to_string().into();
    Ok(serde_json::to_vec(&json)?)
}
