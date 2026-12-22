//! A session with its audio side, driven like a host would do it, but without a sound card.

use ampwright_engine::model::{AmpModel, Pickup};
use ampwright_engine::synth::{self, Note, midi_hz, test_guitar};
use ampwright_engine::tuner::Tuner;
use ampwright_engine::tuning::Tuning;
use ampwright_presets::{Confidence, License};
use ampwright_session::*;
use std::alloc::{GlobalAlloc, Layout as MemoryLayout, System};
use std::cell::Cell;
use std::thread::sleep;
use std::time::{Duration, Instant};

thread_local! {
    static WATCHED: Cell<bool> = const { Cell::new(false) };
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

/// Counts what the audio callback asks the memory allocator for. It has to be nothing.
struct Counting;

fn count() {
    let _ = WATCHED.try_with(|w| {
        if w.get() {
            CALLS.with(|c| c.set(c.get() + 1));
        }
    });
}

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: MemoryLayout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: MemoryLayout) {
        count();
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs the callback at roughly the speed of real time and returns the left channel.
fn play(
    stage: &mut Stage,
    input: &[f32],
    block: usize,
    mut each: impl FnMut(usize, &mut Stage),
) -> Vec<f32> {
    let started = Instant::now();
    let mut out = Vec::with_capacity(input.len());
    let (mut l, mut r) = (vec![0.0; block], vec![0.0; block]);
    for (i, x) in input.chunks(block).enumerate() {
        each(i, stage);
        WATCHED.with(|w| w.set(true));
        stage.process(x, &mut l[..x.len()], &mut r[..x.len()]);
        WATCHED.with(|w| w.set(false));
        out.extend_from_slice(&l[..x.len()]);
        let due = Duration::from_secs_f64(out.len() as f64 / stage.rate());
        sleep(due.saturating_sub(started.elapsed()));
    }
    out
}

/// Keeps the audio running until something has happened. A busy computer may need a while.
fn play_until(stage: &mut Stage, mut done: impl FnMut(&Stage) -> bool) {
    let started = Instant::now();
    while !done(stage) {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "nothing happened"
        );
        play(stage, &[0.0; 512], 64, |_, _| {});
    }
}

fn open(session: &Session, key: &str) {
    let preset = session.read(|s| s.library.get(key).cloned()).unwrap();
    session.open(&preset, None);
}

fn largest_step(x: &[f32]) -> f32 {
    x.windows(3)
        .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_song_can_be_played_through_without_gaps_or_allocations() {
    let session = Session::new(Paths::none());
    open(&session, "songs/queen/bohemian-rhapsody");
    let steps = session.read(|s| s.performance.sequence.len());
    assert!(steps > 4);
    let rate = 48_000.0;
    let mut stage = session.start(rate, Adjust::default(), false);
    CALLS.with(|c| c.set(0));

    // A sustained note, so that every gap or jump would show.
    let input: Vec<f32> = (0..rate as usize * 4)
        .map(|n| 0.1 * (n as f32 * 196.0 * std::f32::consts::TAU / rate as f32).sin())
        .collect();
    let mut asked = 0;
    let out = play(&mut stage, &input, 128, |i, stage| {
        if i % 100 == 99 {
            // Forwards through the song, then a jump back.
            asked += 1;
            stage.go_to(asked % steps);
        }
    });
    assert_eq!(
        CALLS.with(Cell::get),
        0,
        "the audio callback used the allocator"
    );
    assert_eq!(stage.step(), asked % steps);

    // The level never drops out while the tones change under a ringing note.
    let quietest = out[4800..]
        .as_chunks::<480>()
        .0
        .iter()
        .map(|c| c.iter().fold(0f32, |p, x| p.max(x.abs())))
        .fold(f32::MAX, f32::min);
    let loudest = out.iter().fold(0f32, |p, x| p.max(x.abs()));
    println!("{asked} switches, quietest 10 ms peak {quietest:.3}, loudest {loudest:.3}");
    assert!(quietest > 0.02, "{quietest}");
    assert!(loudest < 0.95);
}

#[test]
fn a_recording_sounds_next_to_the_amp_and_leaves_it_alone() {
    let session = Session::new(Paths::none());
    open(&session, "styles/edge-of-breakup");
    // Without running audio there is nothing to hear it with.
    session.play_recording(&[0.5; 4800], &[0.5; 4800], 48_000.0);
    assert_eq!(session.recording_at(), None);

    let mut stage = session.start(48_000.0, Adjust::default(), false);
    let silence = vec![0.0; 24_000];
    play(&mut stage, &silence, 64, |_, _| {});
    // One second at another rate.
    let tone: Vec<f32> = (0..44_100)
        .map(|n| 0.01 * (n as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin())
        .collect();
    session.play_recording(&tone, &tone, 44_100.0);
    CALLS.with(|c| c.set(0));
    let out = play(&mut stage, &silence, 64, |_, _| {});
    let level = |x: &[f32]| (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
    // As loud as a tone, however quiet the file is.
    let heard = 20.0 * level(&out[9600..19_200]).log10();
    assert!((-26.0..-12.0).contains(&heard), "{heard} dB");
    let at = session.recording_at().expect("it is sounding");
    assert!((0.4..=0.5).contains(&at), "{at} s");

    // Stopped by hand it fades out without a click, and it also ends by itself.
    let largest = largest_step(&out[9600..19_200]);
    session.stop_recording();
    let end = play(&mut stage, &silence, 64, |_, _| {});
    assert!(largest_step(&end) < 1.5 * largest);
    assert!(level(&end[4800..]) < 1e-4);
    assert_eq!(session.recording_at(), None);
    session.play_recording(&tone[..4410], &tone[..4410], 44_100.0);
    let end = play(&mut stage, &silence, 64, |_, _| {});
    assert!(largest_step(&end) < 1.5 * largest);
    assert_eq!(session.recording_at(), None);

    // A host that writes a file does not get it.
    session.play_recording(&tone, &tone, 44_100.0);
    stage.set_offline(true);
    let file = play(&mut stage, &silence, 64, |_, _| {});
    assert!(level(&file) < 1e-4);
    assert_eq!(session.recording_at(), None);
    assert_eq!(
        CALLS.with(Cell::get),
        0,
        "the audio callback used the allocator"
    );
}

#[test]
fn a_tone_can_be_tried_out_and_taken_back() {
    let session = Session::new(Paths::none());
    open(&session, "songs/eagles/hotel-california");
    session.go_to(2);
    session.edit(2, |c| c.amp.gain = 1.25);
    let before = session.read(|s| s.performance.clone());
    let other = session
        .read(|s| s.library.get("styles/tight-metal").cloned())
        .unwrap();
    session.play_with(Performance::new(other));
    session.read(|s| {
        assert_eq!(s.performance.preset.key, "styles/tight-metal");
        // It is only on trial.
        assert_eq!(
            s.prefs.last.as_deref(),
            Some("songs/eagles/hotel-california")
        );
    });
    session.play_with(before);
    session.read(|s| {
        assert_eq!(s.performance.step, 2);
        assert!(s.performance.is_edited(2));
        assert_eq!(s.performance.parts[2].part.chain.amp.gain, 1.25);
    });
}

#[test]
fn switching_is_immediate_because_all_chains_are_waiting() {
    let session = Session::new(Paths::none());
    open(&session, "songs/eagles/hotel-california");
    let rate = 48_000.0;
    let mut stage = session.start(rate, Adjust::default(), false);
    let silence = vec![0.0; 48_000];
    play(&mut stage, &silence, 256, |_, _| {});

    // Now everything is prepared: the new tone must be on after warm-up and crossfade.
    let note: Vec<f32> = (0..24_000)
        .map(|n| 0.1 * (n as f32 * 220.0 * std::f32::consts::TAU / rate as f32).sin())
        .collect();
    let before = play(&mut stage, &note, 128, |_, _| {});
    stage.go_to(3);
    let after = play(&mut stage, &note, 128, |_, _| {});
    // The note keeps its phase, so the two only differ by the tone.
    let settled = &after[12_000..12_000 + 2400];
    let early = &after[2400..4800];
    // 24000 samples hold whole periods of 220 Hz at 48 kHz every 2400 samples.
    let peak = |x: &[f32]| x.iter().fold(0f32, |p, v| p.max(v.abs()));
    assert!((peak(early) / peak(settled) - 1.0).abs() < 0.25);
    assert!(largest_step(&after) < 3.0 * largest_step(&before[2400..]).max(largest_step(settled)));
}

#[test]
fn edits_reach_the_sound_and_amp_swaps_keep_the_level() {
    let session = Session::new(Paths::none());
    open(&session, "styles/clean-sparkle");
    let rate = 48_000.0;
    let mut stage = session.start(rate, Adjust::default(), false);
    let pickup = session.read(|s| s.performance.current().part.pickup());
    let input = test_guitar(pickup, 2.0, rate);
    let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
    let first = play(&mut stage, &input, 256, |_, _| {});

    session.edit(0, |c| c.level_db -= 12.0);
    let quieter = play(&mut stage, &input, 256, |_, _| {});
    let drop = 20.0 * (rms(&quieter[9600..]) / rms(&first[9600..])).log10();
    assert!((drop + 12.0).abs() < 1.0, "{drop}");
    session.edit(0, |c| c.level_db += 12.0);

    // The loudness of the new amp is measured before it is heard.
    session.edit(0, |c| {
        c.amp.model = AmpModel::UsHighGain;
        c.amp.gain = 8.0;
    });
    let started = Instant::now();
    while session.read(|s| s.performance.current().makeup_db.is_none()) {
        assert!(started.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(5));
    }
    println!("new amp measured after {:?}", started.elapsed());
    play(&mut stage, &input[..24_000], 256, |_, _| {});
    let swapped = play(&mut stage, &input, 256, |_, _| {});
    let change = 20.0 * (rms(&swapped[9600..]) / rms(&first[9600..])).log10();
    println!("clean to high gain changes the level by {change:.1} dB");
    assert!(change.abs() < 6.0);
}

#[test]
fn order_and_choices_are_remembered_and_projects_come_back() {
    let home = tempfile::tempdir().unwrap();
    let key = "songs/queen/bohemian-rhapsody";
    let state = {
        let session = Session::new(Paths::at(home.path()));
        session
            .save_guitar(Guitar::new("Red one", Layout::ThreeSinglesPhase))
            .unwrap();
        open(&session, key);
        session.set_sequence(vec![0, 3, 0, 2]);
        session.go_to(3);
        session.choose_voice(2, Some(0));
        // The suggestion for the solo is the out-of-phase setting that the record used.
        let solo = session
            .read(|s| s.performance.preset.part_index("solo"))
            .unwrap();
        session.choose_voice(solo, None);
        let source = session.read(|s| s.source_for(solo)).unwrap();
        assert!(source.out_of_phase);
        session.edit(3, |c| c.amp.gain = 1.5);
        session.save_prefs(|p| {
            p.sound_as = SoundAs::Tuning("Drop C".into());
            p.fuzz_follows_guitar = false;
        });
        let state = session.save_state();
        // Later the player goes back to the usual settings.
        session.save_prefs(|p| {
            p.sound_as = SoundAs::Guitar;
            p.fuzz_follows_guitar = true;
        });
        state
    };
    let session = Session::new(Paths::at(home.path()));
    session.read(|s| {
        assert_eq!(s.performance.preset.key, key);
        assert_eq!(s.performance.sequence, [0, 3, 0, 2]);
        assert_eq!(s.active_guitar().unwrap().name, "Red one");
        assert!(
            !s.performance.is_edited(3),
            "edits belong to the project, not to the library"
        );
    });
    session.load_state(&state).unwrap();
    session.read(|s| {
        assert_eq!(s.performance.step, 3);
        assert_eq!(s.performance.parts[3].part.chain.amp.gain, 1.5);
        assert!(s.performance.is_edited(3) && !s.performance.is_edited(0));
        assert_eq!(s.prefs.sound_as, SoundAs::Tuning("Drop C".into()));
        assert_eq!(s.retuning(0).unwrap().shift, -2);
        assert!(!s.prefs.fuzz_follows_guitar);
    });
    // Another setting is saved without those of the project.
    session.save_prefs(|p| p.a4_hz = 442.0);
    Session::new(Paths::at(home.path())).read(|s| {
        assert_eq!(
            (s.prefs.a4_hz, &s.prefs.sound_as),
            (442.0, &SoundAs::Guitar)
        );
        assert!(s.prefs.fuzz_follows_guitar);
    });
    session.set_sequence((0..session.read(|s| s.performance.parts.len())).collect());
    let songs = std::fs::read_to_string(home.path().join("songs.toml")).unwrap();
    assert!(
        !songs.contains("sequence"),
        "the usual order is not stored: {songs}"
    );
    for broken in [
        "",
        "x",
        "preset = 3",
        "preset = \"\"",
        "preset = \"schema = 1\"",
    ] {
        assert!(session.load_state(broken).is_err());
    }
}

#[test]
fn saved_tones_sound_like_what_was_heard() {
    let home = tempfile::tempdir().unwrap();
    let session = Session::new(Paths::at(home.path()));
    open(&session, "styles/classic-crunch");
    session.edit(0, |c| {
        c.amp.master = 4.0;
        c.amp.gain = 9.0;
    });
    let heard = session.read(|s| {
        let p = s.performance.current();
        p.part.chain.level_db + p.makeup_db.unwrap()
    });
    let file = session
        .save_tone(SaveTone {
            name: "My crunch".into(),
            author: Some("Tester".into()),
            license: License::CcBy4,
            ..SaveTone::default()
        })
        .unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("CC-BY-4.0") && text.contains("by-ear"),
        "{text}"
    );
    let saved = session
        .read(|s| s.library.get("user/my-crunch").cloned())
        .unwrap();
    assert_eq!(saved.parts[0].confidence, Confidence::ByEar);
    session.open(&saved, None);
    let started = Instant::now();
    while session.read(|s| s.performance.current().makeup_db.is_none()) {
        assert!(started.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(5));
    }
    let again = session.read(|s| {
        let p = s.performance.current();
        p.part.chain.level_db + p.makeup_db.unwrap()
    });
    assert!((heard - again).abs() < 2.0, "{heard} {again}");
    assert!(
        session.save_tone(SaveTone::default()).is_err(),
        "a name is needed"
    );
}

#[test]
fn foot_switches_step_through_the_song() {
    let session = Session::new(Paths::none());
    open(&session, "songs/queen/bohemian-rhapsody");
    session.save_prefs(|p| {
        p.bindings = vec![Binding {
            source: MidiSource::Controller(64),
            action: Action::Next,
        }];
    });
    let press = Trigger::from_bytes(&[0xb0, 64, 127]).unwrap();
    let release = Trigger::from_bytes(&[0xb0, 64, 0]).unwrap();
    // In the app.
    session.midi(press);
    session.midi(release);
    assert_eq!(session.read(|s| s.performance.step), 1);
    // In the plugin the message arrives on the audio side, and the interface follows.
    let mut stage = session.start(44_100.0, Adjust::default(), false);
    stage.midi(press);
    stage.midi(release);
    assert_eq!(stage.step(), 2);
    play_until(&mut stage, |_| session.read(|s| s.performance.step) == 2);
    // And the other way round.
    session.go_to(0);
    play_until(&mut stage, |stage| stage.step() == 0);
}

#[test]
fn a_foot_switch_holds_the_note_without_editing_the_tone() {
    let session = Session::new(Paths::none());
    open(&session, "songs/queen/bohemian-rhapsody");
    session.save_prefs(|p| {
        p.bindings = vec![Binding {
            source: MidiSource::Controller(64),
            action: Action::Sustain,
        }];
    });
    let rate = 48_000.0;
    let mut stage = session.start(rate, Adjust::default(), false);
    play(&mut stage, &[0.0; 48_000], 64, |_, _| {});
    let note = |seconds| {
        use ampwright_engine::synth::{Note, play};
        play(
            &[Note::new(0.0, 587.33, seconds)],
            Default::default(),
            seconds,
            rate,
        )
    };
    let mut last_level = || {
        let out = play(&mut stage, &note(2.5), 64, |_, _| {});
        out[out.len() - 9600..].iter().map(|x| x * x).sum::<f32>()
    };
    let plain = last_level();
    let press = Trigger::from_bytes(&[0xb0, 64, 127]).unwrap();
    session.midi(press);
    assert!(session.read(|s| s.sustains(0) && !s.sustains(1)));
    assert!(session.read(|s| !s.performance.is_edited(0)));
    let held = last_level();
    session.midi(press);
    let again = last_level();
    assert!(held > 30.0 * plain, "{plain} {held}");
    assert!(again < 0.1 * held, "{held} {again}");
    // The same switch arrives on the audio side in the plugin.
    stage.midi(press);
    play_until(&mut stage, |_| session.read(|s| s.sustains(0)));
}

#[test]
fn window_and_foot_switch_at_the_same_moment_end_at_one_part() {
    let session = Session::new(Paths::none());
    open(&session, "songs/queen/bohemian-rhapsody");
    let mut stage = session.start(44_100.0, Adjust::default(), false);
    for round in 0..60 {
        stage.go_to(4 + round % 2);
        // From just before the message is read to just after.
        sleep(Duration::from_micros(200 * (round % 12) as u64));
        session.go_to(1 + round % 2);
        play_until(&mut stage, |stage| {
            stage.step() == session.read(|s| s.performance.step)
        });
        // It has to stay like that.
        play(&mut stage, &[0.0; 1764], 64, |_, _| {});
        assert_eq!(stage.step(), session.read(|s| s.performance.step));
    }
}

#[test]
fn offline_rendering_waits_for_the_right_tone() {
    let session = Session::new(Paths::none());
    open(&session, "songs/eagles/hotel-california");
    let rate = 44_100.0;
    let render = || {
        let mut stage = session.start(rate, Adjust::default(), true);
        let input = test_guitar(Default::default(), 0.5, rate);
        let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
        stage.process(&input, &mut l, &mut r);
        stage.go_to(4);
        stage.process(&input, &mut l, &mut r);
        // The session follows a moment later, and the next rendering starts where it is.
        play_until(&mut stage, |_| session.read(|s| s.performance.step) == 4);
        session.go_to(0);
        l
    };
    assert_eq!(render(), render());
}

#[test]
fn listening_collects_the_input_as_it_came() {
    let session = Session::new(Paths::none());
    let mut stage = session.start(48_000.0, Adjust::default(), false);
    let input: Vec<f32> = (0..48_000).map(|n| (n % 977) as f32 / 977.0).collect();
    play(&mut stage, &input[..4800], 480, |_, _| {});
    session.listen(10.0);
    play(&mut stage, &input, 480, |_, _| {});
    sleep(Duration::from_millis(50));
    session.heard(|x, rate| {
        assert_eq!(rate, 48_000.0);
        assert_eq!(x, input);
    });
    session.stop_listening();
}

#[test]
fn the_input_level_changes_what_the_amp_gets() {
    let session = Session::new(Paths::none());
    let mut stage = session.start(48_000.0, Adjust::default(), false);
    let tone: Vec<f32> = (0..9600).map(|n| 0.05 * (n as f32 * 0.03).sin()).collect();
    let mut volts = |level: f32| {
        let mut adjust = Adjust::default();
        adjust.set(Control::InputLevel, level);
        stage.set_adjust(adjust);
        // The meter falls slowly, so it gets a while.
        for _ in 0..8 {
            play(&mut stage, &tone, 480, |_, _| {});
        }
        session.read(|s| s.meters.volts_db)
    };
    let measured = volts(0.0);
    for level in [12.0, -12.0] {
        let change = volts(level) - measured;
        assert!((change - level).abs() < 0.5, "{level} dB gives {change} dB");
    }
}

#[test]
fn every_interface_has_its_own_input_level() {
    let dir = tempfile::tempdir().unwrap();
    let level = |s: &Session| s.read(|s| s.adjust.get(Control::InputLevel));
    let session = Session::new(Paths::at(dir.path()));
    session.use_interface("One");
    session.set_control(Control::InputLevel, 6.0);
    // Another device is chosen before the level was written down.
    session.use_interface("Two");
    assert_eq!(level(&session), 0.0);
    session.set_control(Control::InputLevel, -3.0);
    assert!(session.read(|s| s.level_moved.is_some()));
    session.save_level();
    assert!(session.read(|s| s.level_moved.is_none()));

    let session = Session::new(Paths::at(dir.path()));
    session.use_interface("One");
    assert_eq!(level(&session), 6.0);
    // A new measurement corrects the interface and not the taste of the player.
    session.save_interface(Interface {
        volts_at_full_scale: 2.0,
        measured: true,
        ..Interface::default()
    });
    session.use_interface("Two");
    assert_eq!(level(&session), -3.0);
    session.use_interface("One");
    assert_eq!(level(&session), 6.0);
    assert_eq!(session.read(|s| s.interface.volts_at_full_scale), 2.0);
}

#[test]
fn a_fuzz_follows_the_guitar_only_when_the_level_means_something() {
    let session = Session::new(Paths::none());
    session
        .save_guitar(Guitar::new("Test", Layout::ThreeSingles))
        .unwrap();
    let mut stage = session.start(48_000.0, Adjust::default(), false);
    let mut full_volts = || {
        // A new structure is not needed, so the next block is enough.
        stage.process(&[0.0; 64], &mut [0.0; 64], &mut [0.0; 64]);
        session.read(|s| {
            s.settings_for(s.performance.current_index())
                .unwrap()
                .volume
                .full_volts
        })
    };
    assert_eq!(full_volts(), 0.0, "the interface has not been measured");
    session.save_interface(Interface {
        measured: true,
        ..Interface::default()
    });
    assert!((full_volts() - 0.45).abs() < 1e-6);
    // Turned up by hand, the guitar at full volume is louder, but no fuller.
    let mut adjust = Adjust::default();
    adjust.set(Control::InputLevel, 6.0);
    let tone = session.read(|s| s.settings_for(s.performance.current_index()));
    let heard = adjust.apply(&tone.unwrap()).volume.full_volts;
    assert!((heard - 0.898).abs() < 1e-3, "{heard}");
    session.save_prefs(|p| p.fuzz_follows_guitar = false);
    assert_eq!(full_volts(), 0.0);
}

#[test]
fn the_tuner_hears_the_guitar_next_to_everything_else() {
    let session = Session::new(Paths::none());
    let mut stage = session.start(48_000.0, Adjust::default(), false);
    let string = |midi: f64| {
        let note = Note::new(0.0, midi_hz(midi), 1.5);
        synth::play(&[note], Pickup::default(), 1.5, 48_000.0)
    };
    let (low_e, low_c) = (string(39.9), string(36.0));
    // About as fast as real time, because the thread behind the scenes has its own pace.
    let mut listen = |x: &[f32]| {
        for block in x.chunks(480) {
            stage.process(
                block,
                &mut [0.0; 480][..block.len()],
                &mut [0.0; 480][..block.len()],
            );
            sleep(Duration::from_millis(4));
        }
        sleep(Duration::from_millis(40));
        session.tuner()
    };
    assert_eq!(listen(&low_e), None, "it is off");
    session.set_muted(true);
    session.start_tuner(Some(&Tuning::standard()), None);
    session.listen(1.0);
    let r = listen(&low_e).expect("a string sounds");
    assert_eq!((r.note, r.string), (40, Some(0)));
    assert!((r.cents + 10.0).abs() < 1.0 && r.confidence > 0.5, "{r:?}");
    // The calibration can come and go.
    assert!(session.heard(|x, _| x.len()).unwrap() >= 48_000);
    session.stop_listening();
    session.start_tuner(Some(&Tuning::parse("drop C").unwrap()), Some(0));
    assert_eq!(
        session.tuner(),
        None,
        "the old reading was for another note"
    );
    let r = listen(&low_c).unwrap();
    assert_eq!((r.note, r.string), (36, Some(0)));
    assert!(r.cents.abs() < 1.0);
    session.stop_tuner();
    assert_eq!(listen(&low_e), None);
}

#[test]
fn the_guitar_sounds_in_the_chosen_tuning() {
    let session = Session::new(Paths::none());
    open(&session, "songs/eagles/hotel-california");
    let plan = |sound_as: SoundAs| {
        session.save_prefs(|p| p.sound_as = sound_as.clone());
        session.read(|s| s.retuning(0))
    };
    let named = |name: &str| plan(SoundAs::Tuning(name.into()));
    assert_eq!(plan(SoundAs::Guitar), None);
    // The capo of this song stays on the guitar, and its tuning is the one of the strings.
    assert_eq!(plan(SoundAs::Song), None);
    assert_eq!(named("E standard"), None);
    assert_eq!(named("nonsense"), None);
    // An even step is done by the app alone.
    let even = named("D standard").unwrap();
    assert_eq!((even.shift, even.by_hand), (-2, None));
    // A drop tuning needs one string turned by hand.
    let drop = named("drop C#").unwrap();
    assert_eq!(drop.shift, -1);
    assert!(drop.by_hand.unwrap().contains("low E down to D"));
    let drop = named("drop D").unwrap();
    assert_eq!(drop.shift, 0);
    assert_eq!(drop.by_hand.as_deref(), Some("Tune your low E down to D."));
    // And some do not work at all.
    for name in ["A standard", "B standard 7-string"] {
        if let Some(far) = named(name) {
            println!("{name}: {far:?}");
            assert!(far.by_hand.is_some() || (-7..=5).contains(&far.shift));
        }
    }
    let eight = named("F# standard 8-string");
    println!("{eight:?}");

    // What comes out of the amp, heard by a tuner. The switch happens while playing.
    session.save_prefs(|p| p.sound_as = SoundAs::Guitar);
    let rate = 48_000.0;
    let mut stage = session.start(rate, Adjust::default(), false);
    let mut heard = |semitones: f64| {
        let note = Note::new(0.6, midi_hz(45.0), 1.6);
        let x = synth::play(&[note], Pickup::default(), 2.0, rate);
        CALLS.with(|c| c.set(0));
        let out = play(&mut stage, &x, 480, |_, _| {});
        assert_eq!(
            CALLS.with(Cell::get),
            0,
            "the audio callback used the allocator"
        );
        let mut tuner = Tuner::new(rate);
        out.chunks(480).for_each(|b| {
            tuner.push(b);
        });
        let r = tuner.reading().expect("a note comes out");
        let cents = 1200.0 * (r.hz / midi_hz(45.0 + semitones)).log2();
        assert!(cents.abs() < 4.0, "{semitones}: {cents}");
    };
    heard(0.0);
    session.save_prefs(|p| p.sound_as = SoundAs::Tuning("D standard".into()));
    sleep(Duration::from_millis(50));
    heard(-2.0);
    session.save_prefs(|p| p.sound_as = SoundAs::Tuning("C standard".into()));
    sleep(Duration::from_millis(50));
    heard(-4.0);
    session.save_prefs(|p| p.sound_as = SoundAs::Guitar);
    sleep(Duration::from_millis(50));
    heard(0.0);
}

#[test]
fn listening_quietly_is_for_the_ear_and_not_for_the_file() {
    let session = Session::new(Paths::none());
    let rate = 48_000.0;
    let x = test_guitar(Pickup::default(), 1.0, rate);
    let render = |level: f32, on: bool, offline: bool| {
        session.save_prefs(|p| (p.listening_level, p.listening_on) = (level, on));
        session.go_to(0);
        let mut stage = session.start(rate, Adjust::default(), offline);
        CALLS.with(|c| c.set(0));
        let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
        WATCHED.with(|w| w.set(!offline));
        stage.process(&x, &mut l, &mut r);
        WATCHED.with(|w| w.set(false));
        assert_eq!(
            CALLS.with(Cell::get),
            0,
            "the audio callback used the allocator"
        );
        l
    };
    let loud = render(10.0, true, false);
    let quiet = render(2.0, true, false);
    assert_ne!(loud, quiet);
    assert_eq!(loud, render(2.0, false, false), "switched off");
    assert_eq!(render(10.0, true, true), render(2.0, true, true), "offline");
}
