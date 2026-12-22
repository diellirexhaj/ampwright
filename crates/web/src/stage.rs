//! Everything between the page and the loudspeaker: strings or a real guitar, then the rig.

use crate::numbers;
use crate::player::Player;
use crate::strings::{COUNT, Pluck, StringBank, VIEW};
use ampwright_engine::chain::Chain;
use ampwright_engine::model::ChainSettings;
use ampwright_engine::rig::Rig;
use ampwright_engine::synth::Phrase;

/// The longest block. Browsers ask for 128 samples today and may ask for more one day.
pub const BLOCK: usize = 2048;

/// What the page reads and writes directly.
pub struct Shared {
    /// See [`numbers`].
    pub settings: [f32; numbers::COUNT],
    pub input: [f32; BLOCK],
    pub left: [f32; BLOCK],
    pub right: [f32; BLOCK],
    /// See [`StringBank::view`].
    pub view: [f32; COUNT * VIEW],
    /// Peaks since the last look: raw input, volts at the amp, output.
    pub meters: [f32; 3],
}

pub struct Stage {
    pub shared: Shared,
    rate: f64,
    rig: Rig,
    pub strings: StringBank,
    player: Player,
    /// Settings that wait for a free place in the rig.
    wanted: Option<ChainSettings>,
    guitar: bool,
    trim: f32,
    volts: Vec<f32>,
}

impl Stage {
    pub fn new(rate: f64) -> Self {
        let settings = ChainSettings::default();
        Self {
            shared: Shared {
                settings: numbers::write(&settings),
                input: [0.0; BLOCK],
                left: [0.0; BLOCK],
                right: [0.0; BLOCK],
                view: [0.0; COUNT * VIEW],
                meters: [0.0; 3],
            },
            rate,
            rig: Rig::new(Box::new(Chain::new(&settings, rate, None)), 1.0, rate),
            strings: StringBank::new(rate),
            player: Player::default(),
            wanted: None,
            guitar: false,
            trim: 1.0,
            volts: vec![0.0; BLOCK],
        }
    }

    /// Takes over the settings that the page has written. `gain` belongs to the pickup of the
    /// tone, see [`crate::strings::gain_for`].
    pub fn apply(&mut self, gain: f64) {
        let settings = numbers::read(&self.shared.settings);
        self.strings.set_pickup(settings.pickup.source, gain);
        self.wanted = Some(settings);
    }

    /// Building a chain takes a few milliseconds of the audio thread. A browser gives a
    /// worklet no second thread to do it on; its output buffer covers the time.
    fn follow(&mut self) {
        while let Some(old) = self.rig.take_retired() {
            drop(old);
        }
        let Some(settings) = self.wanted else {
            return;
        };
        if self.rig.update(&settings) {
            self.wanted = None;
        } else if !self.rig.is_switching() {
            let chain = Box::new(Chain::new(&settings, self.rate, None));
            if self.rig.switch(chain).is_ok() {
                self.wanted = None;
            }
        }
    }

    pub fn pluck(&mut self, string: usize, stroke: Pluck) {
        self.strings.pluck(string, stroke);
    }

    pub fn play(&mut self, phrase: Phrase, lowest: f64) {
        self.player.play(phrase, lowest, &self.strings, self.rate);
    }

    pub fn halt(&mut self) {
        self.player.halt();
        for string in 0..COUNT {
            self.strings.stop(string);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.player.is_playing()
    }

    /// Changes between the strings of the page and a guitar at the input.
    pub fn set_guitar(&mut self, guitar: bool) {
        self.guitar = guitar;
        self.player.halt();
        self.strings.set_answering(guitar);
        self.rig.set_trim(if guitar { self.trim } else { 1.0 });
    }

    /// Volts for a full-scale sample of the input.
    pub fn set_trim(&mut self, trim: f32) {
        self.trim = trim;
        if self.guitar {
            self.rig.set_trim(trim);
        }
    }

    pub fn render(&mut self, samples: usize) {
        let samples = samples.min(BLOCK);
        self.follow();
        let volts = &mut self.volts[..samples];
        if self.guitar {
            volts.copy_from_slice(&self.shared.input[..samples]);
            let mut heard = [0f32; BLOCK];
            for (h, x) in heard.iter_mut().zip(volts.iter()) {
                *h = x * self.trim;
            }
            self.strings.listen(&heard[..samples]);
        } else {
            volts.fill(0.0);
            let mut done = 0;
            while done < samples {
                let n = self.player.until_next(samples - done);
                self.player.advance(n, &mut self.strings);
                self.strings.process(&mut volts[done..done + n]);
                done += n;
            }
        }
        self.rig.process(
            volts,
            &mut self.shared.left[..samples],
            &mut self.shared.right[..samples],
        );
    }

    /// Writes what the page draws.
    pub fn look(&mut self) {
        self.strings.view(&mut self.shared.view);
        let m = self.rig.take_meters();
        self.shared.meters = [m.input, m.volts, m.output];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings::gain_for;
    use ampwright_engine::model::{AmpModel, CabModel};

    const RATE: f64 = 48_000.0;

    fn listen_to(stage: &mut Stage, seconds: f64) -> Vec<f32> {
        let mut out = Vec::new();
        while out.len() < (seconds * RATE) as usize {
            stage.render(128);
            out.extend_from_slice(&stage.shared.left[..128]);
        }
        out
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn loud() -> ChainSettings {
        let mut s = ChainSettings::default();
        s.amp.model = AmpModel::UsHighGain;
        s.amp.gain = 8.0;
        s.cab.model = CabModel::V304x12;
        s
    }

    #[test]
    fn a_pluck_is_heard_and_dies_away() {
        let mut stage = Stage::new(RATE);
        stage.apply(gain_for(ChainSettings::default().pickup.source));
        assert_eq!(rms(&listen_to(&mut stage, 0.2)), 0.0);
        stage.pluck(1, Pluck::default());
        assert!(rms(&listen_to(&mut stage, 0.3)) > 1e-3);
        stage.halt();
        listen_to(&mut stage, 1.0);
        assert!(rms(&listen_to(&mut stage, 0.2)) < 1e-4);
    }

    #[test]
    fn a_tone_can_change_many_times_while_it_sounds() {
        let mut stage = Stage::new(RATE);
        stage.play(Phrase::Riff, 40.0);
        for i in 0..30 {
            let s = if i % 2 == 0 {
                loud()
            } else {
                ChainSettings::default()
            };
            stage.shared.settings = numbers::write(&s);
            stage.apply(gain_for(s.pickup.source));
            let out = listen_to(&mut stage, 0.05);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        }
        listen_to(&mut stage, 0.5);
        assert!(stage.wanted.is_none());
        assert_eq!(stage.rig.target().settings().amp.model, AmpModel::UsClean);
    }

    #[test]
    fn a_guitar_at_the_input_goes_through_the_amp_and_moves_the_strings() {
        let mut stage = Stage::new(RATE);
        stage.set_trim(4.0);
        stage.set_guitar(true);
        let mut out = Vec::new();
        for block in 0..400 {
            for (i, x) in stage.shared.input[..128].iter_mut().enumerate() {
                let t = (block * 128 + i) as f64 / RATE;
                *x = 0.05 * (t * 146.83 * std::f64::consts::TAU).sin() as f32;
            }
            stage.render(128);
            out.extend_from_slice(&stage.shared.left[..128]);
        }
        assert!(rms(&out) > 1e-3);
        stage.look();
        assert!(stage.shared.view[2 * VIEW] > 5.0 * stage.shared.view[0]);
        assert!((stage.shared.meters[1] - 0.2).abs() < 0.01);
    }
}
