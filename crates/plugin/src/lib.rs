//! Ampwright as a plugin: a thin shell around [`ampwright_session`].

mod editor;
mod params;

use ampwright_session::{Paths, Session, Stage, Trigger};
use editor::PluginEditor;
use nice_plug::prelude::*;
use params::{Echo, InputSide, PluginParams};
use std::sync::Arc;

pub struct Ampwright {
    session: Session,
    params: Arc<PluginParams>,
    stage: Option<Stage>,
    /// Value of the "part" parameter that has been acted upon. Only a change switches, so that
    /// the parameter does not fight with foot switches and the mouse.
    part_seen: i32,
    echo: Arc<Echo>,
    /// The guitar signal of one block, at the largest block size.
    input: Vec<f32>,
}

impl Default for Ampwright {
    fn default() -> Self {
        let session = Session::new(Paths::standard());
        Self {
            params: Arc::new(PluginParams::new(session.clone())),
            session,
            stage: None,
            part_seen: 0,
            echo: Arc::default(),
            input: Vec::new(),
        }
    }
}

impl Plugin for Ampwright {
    const NAME: &'static str = "Ampwright";
    const VENDOR: &'static str = "Dielli Rexhaj";
    const URL: &'static str = env!("CARGO_PKG_REPOSITORY");
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(2),
            names: PortNames {
                layout: Some("Mono to stereo"),
                main_input: Some("Guitar"),
                ..PortNames::const_default()
            },
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            names: PortNames {
                layout: Some("Stereo track"),
                main_input: Some("Guitar"),
                ..PortNames::const_default()
            },
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;

    type Editor = PluginEditor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _executor: AsyncExecutor<Self>) -> Option<PluginEditor> {
        Some(PluginEditor::new(
            self.session.clone(),
            self.params.clone(),
            self.echo.clone(),
        ))
    }

    fn activate(
        &mut self,
        _layout: &AudioIOLayout,
        config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.input = vec![0.0; config.max_buffer_size as usize];
        self.part_seen = self.params.part.value();
        let offline = config.process_mode == ProcessMode::Offline;
        let stage = self
            .session
            .start(config.sample_rate as f64, self.params.adjust(), offline);
        context.set_latency_samples(stage.latency() as u32);
        self.stage = Some(stage);
        true
    }

    fn deactivate(&mut self) {
        self.stage = None;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(stage) = &mut self.stage else {
            return ProcessStatus::Error("not activated");
        };
        while let Some(event) = context.next_event() {
            if let Some(trigger) = trigger(&event) {
                stage.midi(trigger);
            }
        }
        let part = self.params.part.value();
        if part != self.part_seen {
            self.part_seen = part;
            if !self.echo.is(part) {
                stage.go_to(part.max(1) as usize - 1);
            }
        }
        stage.set_adjust(self.params.adjust());

        let samples = buffer.samples();
        let [left, right] = buffer.as_slice() else {
            return ProcessStatus::Error("two output channels are needed");
        };
        // Hosts keep to the size they have announced; the loop is for those that do not.
        let size = self.input.len().max(1);
        for start in (0..samples).step_by(size) {
            let range = start..(start + size).min(samples);
            let input = &mut self.input[..range.len()];
            input.copy_from_slice(match self.params.side.value() {
                InputSide::Left => &left[range.clone()],
                InputSide::Right => &right[range.clone()],
            });
            stage.process(input, &mut left[range.clone()], &mut right[range]);
        }
        // Echoes and the reverb may ring for as long as the player has set them.
        ProcessStatus::KeepAlive
    }
}

fn trigger(event: &NoteEvent<()>) -> Option<Trigger> {
    use ampwright_session::MidiSource::{Controller, Note, Program};
    let (source, value) = match *event {
        NoteEvent::NoteOn { key, velocity, .. } => (Note(key.number()?), velocity.max(0.01)),
        NoteEvent::MidiCC { cc, value, .. } => (Controller(cc), value),
        NoteEvent::MidiProgramChange { program, .. } => (Program(program), 1.0),
        _ => return None,
    };
    Some(Trigger { source, value })
}

impl ClapPlugin for Ampwright {
    const CLAP_ID: &'static str = "io.github.diellirexhaj.ampwright";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Guitar amp with a tone for every guitar part of a song");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mono,
        ClapFeature::Distortion,
        ClapFeature::MultiEffects,
    ];
}

impl Vst3Plugin for Ampwright {
    const VST3_CLASS_ID: [u8; 16] = *b"AmpwrightGtrAmp1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion];
}

nice_export_clap!(Ampwright);
nice_export_vst3!(Ampwright);
