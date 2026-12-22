//! Pickup models and the filter that makes one pickup stand in for another.
//!
//! A magnetic pickup into a cable is an RLC low-pass: the coil inductance resonates with the
//! coil and cable capacitance, damped by the volume and tone pots. The ratio of two such
//! filters is again a second-order filter, which is what [`PickupMatcher`] runs.
//!
//! The values below are nominal figures for each family, not measurements of a particular
//! product. The levels are peak volts of a hard strum. The humbucker value follows the 0.8 to
//! 0.85 V peak that Elliott Sound Products measured for a bridge humbucker
//! (<https://www.sound-au.com/articles/guitar-voltage.htm>); the others are placed relative to
//! it from the usual output classes.

use crate::dsp::filters::{Biquad, Coeffs};
use crate::dsp::{db_to_gain, gain_to_db};
use crate::model::{Pickup, PickupMatch, PickupPosition, PickupType};
use std::f64::consts::PI;

/// Guitar cable plus amp input.
pub(crate) const CABLE_F: f64 = 550e-12;
/// The matcher never raises any frequency by more than this, because that also raises hiss.
pub const MAX_TONE_BOOST_DB: f64 = 7.0;
/// Limit for the level difference between two pickup families.
pub const MAX_LEVEL_SHIFT_DB: f64 = 9.0;

/// Resonance of a pickup with its usual load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resonance {
    pub freq_hz: f64,
    pub q: f64,
}

pub(crate) struct Coil {
    pub henry: f64,
    pub ohm: f64,
    pub farad: f64,
    /// Pots in parallel with the losses in covers and pole pieces.
    pub load_ohm: f64,
}

/// Peak volts of a hard strum, the level the amp models are built around.
pub fn reference_volts(kind: PickupType) -> f64 {
    match kind {
        PickupType::SingleCoil => 0.45,
        PickupType::SingleCoilHot => 0.65,
        PickupType::SingleCoilStacked => 0.50,
        PickupType::P90 => 0.75,
        PickupType::Humbucker => 0.85,
        PickupType::HumbuckerHot => 1.30,
        PickupType::HumbuckerActive => 1.60,
        PickupType::HumbuckerMini => 0.60,
        PickupType::SplitCoil => 0.42,
        PickupType::Filtertron => 0.55,
        PickupType::Lipstick => 0.32,
        PickupType::GoldFoil => 0.45,
        PickupType::Piezo => 0.60,
    }
}

/// Hard-strum level of a pickup as it is switched. Two pickups out of phase cancel most of
/// the lows, which is where the energy is.
pub fn strum_volts(pickup: Pickup) -> f64 {
    reference_volts(pickup.kind) * if pickup.out_of_phase { 0.6 } else { 1.0 }
}

/// The coil, or `None` for a pickup with a preamp of its own.
pub(crate) fn coil(kind: PickupType) -> Option<Coil> {
    let coil = |henry, kohm: f64, pf: f64, load_kohm: f64| Coil {
        henry,
        ohm: kohm * 1e3,
        farad: pf * 1e-12,
        load_ohm: load_kohm * 1e3,
    };
    Some(match kind {
        PickupType::SingleCoil => coil(2.4, 6.2, 110.0, 115.0),
        PickupType::SingleCoilHot => coil(4.2, 9.5, 150.0, 120.0),
        PickupType::SingleCoilStacked => coil(3.4, 9.0, 180.0, 90.0),
        // Steel screws and a steel bar in the coil cost it some of its peak.
        PickupType::P90 => coil(6.0, 8.2, 110.0, 150.0),
        PickupType::Humbucker => coil(4.5, 7.8, 130.0, 170.0),
        PickupType::HumbuckerHot => coil(8.0, 15.0, 160.0, 210.0),
        PickupType::HumbuckerMini => coil(2.8, 6.6, 110.0, 130.0),
        PickupType::SplitCoil => coil(2.1, 4.0, 100.0, 130.0),
        PickupType::Filtertron => coil(1.7, 4.2, 100.0, 110.0),
        PickupType::Lipstick => coil(1.6, 4.4, 90.0, 80.0),
        PickupType::GoldFoil => coil(2.6, 6.0, 100.0, 90.0),
        PickupType::HumbuckerActive | PickupType::Piezo => return None,
    })
}

pub fn resonance(kind: PickupType) -> Resonance {
    let Some(c) = coil(kind) else {
        // Buffered by a preamp, so the cable has no say in these two.
        let (freq_hz, q) = match kind {
            PickupType::Piezo => (9000.0, 0.7),
            _ => (2600.0, 0.75),
        };
        return Resonance { freq_hz, q };
    };
    let cap = c.farad + CABLE_F;
    let dc = 1.0 + c.ohm / c.load_ohm;
    let w0 = (dc / (c.henry * cap)).sqrt();
    let damping = c.henry / c.load_ohm + c.ohm * cap;
    Resonance {
        freq_hz: w0 / (2.0 * PI),
        q: dc / (w0 * damping),
    }
}

/// Broad tilt of a pickup position: how far it leans to the bridge (0 neck, 1 bridge) and how
/// much the mids are scooped when two pickups run together. A real position is a comb filter
/// that moves with every fretted note, which no fixed EQ can undo; this only follows its
/// average slope.
fn position(p: PickupPosition) -> (f64, f64) {
    match p {
        PickupPosition::Neck => (0.0, 0.0),
        PickupPosition::NeckMiddle => (0.3, 2.0),
        PickupPosition::Middle => (0.5, 0.0),
        PickupPosition::MiddleBridge => (0.8, 2.0),
        PickupPosition::Both => (0.5, 1.5),
        PickupPosition::Bridge => (1.0, 0.0),
    }
}

/// How different two pickups sound, 0 for the same one. Used to suggest which position of the
/// player's guitar suits a part best.
pub fn distance(a: Pickup, b: Pickup) -> f64 {
    let (ra, rb) = (resonance(a.kind), resonance(b.kind));
    let octaves = (ra.freq_hz / rb.freq_hz).log2().abs();
    let level = gain_to_db(reference_volts(a.kind) / reference_volts(b.kind)).abs();
    let ((lean_a, scoop_a), (lean_b, scoop_b)) = (position(a.position), position(b.position));
    let phase = if a.out_of_phase == b.out_of_phase {
        0.0
    } else {
        1.2
    };
    2.0 * (lean_a - lean_b).abs() + 0.4 * (scoop_a - scoop_b).abs() + octaves + level / 12.0 + phase
}

const STAGES: usize = 6;

/// Reshapes the source pickup into the target pickup.
#[derive(Clone, Debug)]
pub struct PickupMatcher {
    stages: [Biquad; STAGES],
    neutral: bool,
}

impl PickupMatcher {
    pub fn new(m: PickupMatch, rate: f64) -> Self {
        let neutral = !m.on || (m.source == m.target && m.offset_db == 0.0);
        let stages = if neutral {
            [Coeffs::UNITY; STAGES]
        } else {
            // Full strength first, then backed off until the loudest frequency is inside the
            // limit. The level shift is left out of that check because it is limited itself.
            let mut strength = 1.0;
            loop {
                let stages = design(&m, strength, rate);
                if max_boost_db(&stages, rate) <= MAX_TONE_BOOST_DB || strength < 0.05 {
                    break stages;
                }
                strength -= 0.05;
            }
        };
        Self {
            stages: stages.map(Biquad::new),
            neutral,
        }
    }

    /// Level difference applied on top of the tone change.
    pub fn level_shift_db(m: &PickupMatch) -> f64 {
        (gain_to_db(strum_volts(m.target) / strum_volts(m.source)) - m.offset_db as f64)
            .clamp(-MAX_LEVEL_SHIFT_DB, MAX_LEVEL_SHIFT_DB)
    }

    pub fn magnitude_db(&self, freq: f64, rate: f64) -> f64 {
        self.stages
            .iter()
            .map(|s| gain_to_db(s.c.magnitude(freq, rate)))
            .sum()
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        if !self.neutral {
            for stage in &mut self.stages {
                stage.process(buf);
            }
        }
    }

    /// Clears denormals; call once per control block.
    pub fn settle(&mut self) {
        self.stages.iter_mut().for_each(Biquad::settle);
    }
}

fn design(m: &PickupMatch, strength: f64, rate: f64) -> [Coeffs; STAGES] {
    let (source, target) = (m.source, m.target);
    let s = resonance(source.kind);
    let t = resonance(target.kind);
    // Interpolated on a log scale so that `strength` 0 is exactly the source pickup.
    let freq = s.freq_hz * (t.freq_hz / s.freq_hz).powf(strength);
    let q = s.q * (t.q / s.q).powf(strength);
    // Evaluated around the geometric mean of the two resonances, where the bilinear
    // transform is told to be exact.
    let mid = (s.freq_hz * freq).sqrt();
    let (rs, rt) = (mid / s.freq_hz, mid / freq);
    let resonance =
        Coeffs::from_analog([rs * rs, rs / s.q, 1.0], [rt * rt, rt / q, 1.0], mid, rate);

    let (lean_s, scoop_s) = position(source.position);
    let (lean_t, scoop_t) = position(target.position);
    let lean = (lean_t - lean_s) * strength;
    // What is left when two pickups work against each other: hardly any lows and a nasal peak
    // where their distance is half a wavelength.
    let phase = (target.out_of_phase as i8 - source.out_of_phase as i8) as f64 * strength;
    let gain = db_to_gain(PickupMatcher::level_shift_db(m));
    [
        resonance.scaled(gain),
        Coeffs::low_shelf(220.0, -4.0 * lean, rate),
        Coeffs::high_shelf(1800.0, 3.5 * lean, rate),
        Coeffs::peak(750.0, (scoop_s - scoop_t) * strength, 0.6, rate),
        Coeffs::low_shelf(520.0, -13.0 * phase, rate),
        Coeffs::peak(1400.0, 4.0 * phase, 0.8, rate),
    ]
}

fn max_boost_db(stages: &[Coeffs; STAGES], rate: f64) -> f64 {
    let level = |f: f64| {
        stages
            .iter()
            .map(|c| gain_to_db(c.magnitude(f, rate)))
            .sum::<f64>()
    };
    let dc = gain_to_db(stages[0].magnitude(0.0, rate));
    (0..=80)
        .map(|i| 20.0 * 1000f64.powf(i as f64 / 80.0))
        .filter(|f| *f < 0.49 * rate)
        .map(|f| level(f) - dc)
        .fold(f64::MIN, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_pickups() -> impl Iterator<Item = Pickup> {
        PickupType::ALL
            .iter()
            .flat_map(|&k| PickupPosition::ALL.iter().map(move |&p| Pickup::new(k, p)))
            .flat_map(|p| [p, p.with_phase_out(true)])
    }

    fn pair(source: Pickup, target: Pickup) -> PickupMatch {
        PickupMatch {
            on: true,
            source,
            target,
            offset_db: 0.0,
        }
    }

    #[test]
    fn a_pickup_that_is_louder_than_usual_is_turned_down() {
        let single = Pickup::new(PickupType::SingleCoil, PickupPosition::Bridge);
        let hot = Pickup::new(PickupType::HumbuckerActive, PickupPosition::Bridge);
        let level = |source, target, offset_db| {
            let m = PickupMatch {
                offset_db,
                ..pair(source, target)
            };
            PickupMatcher::new(m, 48_000.0).magnitude_db(100.0, 48_000.0)
        };
        for (source, target) in [(single, single), (single, Pickup::default())] {
            let usual = level(source, target, 0.0);
            assert!((level(source, target, 4.0) - (usual - 4.0)).abs() < 1e-9);
            assert!((level(source, target, -3.0) - (usual + 3.0)).abs() < 1e-9);
        }
        // The limit holds for type and offset together.
        assert!((level(single, hot, -6.0) - level(single, hot, 0.0)).abs() < 1e-9);
    }

    #[test]
    fn resonances_are_where_these_pickups_are_known_to_be() {
        let range = |kind, lo: f64, hi: f64| {
            let r = resonance(kind);
            assert!(
                (lo..hi).contains(&r.freq_hz),
                "{kind:?} at {:.0} Hz",
                r.freq_hz
            );
            assert!((0.5..4.0).contains(&r.q), "{kind:?} Q {:.2}", r.q);
        };
        range(PickupType::SingleCoil, 3500.0, 4800.0);
        range(PickupType::Humbucker, 2400.0, 3300.0);
        range(PickupType::HumbuckerHot, 1700.0, 2500.0);
        range(PickupType::P90, 2000.0, 2900.0);
        range(PickupType::Filtertron, 4200.0, 5600.0);
    }

    #[test]
    fn matching_a_pickup_to_itself_changes_nothing() {
        for p in all_pickups() {
            let mut m = PickupMatcher::new(pair(p, p), 48_000.0);
            let mut buf = [0.3, -0.7, 1.0, 0.0, 0.123];
            m.process(&mut buf);
            assert_eq!(buf, [0.3, -0.7, 1.0, 0.0, 0.123], "{}", p.id());
        }
    }

    #[test]
    fn boost_stays_inside_the_limit_for_every_pair() {
        for rate in [44_100.0, 96_000.0] {
            for source in all_pickups() {
                for target in all_pickups() {
                    let m = PickupMatcher::new(pair(source, target), rate);
                    let shift = PickupMatcher::level_shift_db(&pair(source, target));
                    let mut f = 30.0;
                    while f < 20_000.0 {
                        let boost = m.magnitude_db(f, rate) - shift;
                        assert!(
                            boost.is_finite() && boost < MAX_TONE_BOOST_DB + 0.5,
                            "{} to {}: {boost:.1} dB at {f:.0} Hz",
                            source.id(),
                            target.id()
                        );
                        f *= 1.1;
                    }
                }
            }
        }
    }

    #[test]
    fn a_single_coil_gets_louder_and_darker_on_the_way_to_a_humbucker() {
        let source = Pickup::new(PickupType::SingleCoil, PickupPosition::Bridge);
        let target = Pickup::new(PickupType::Humbucker, PickupPosition::Bridge);
        let m = PickupMatcher::new(pair(source, target), 48_000.0);
        let low = m.magnitude_db(200.0, 48_000.0);
        assert!((4.0..7.0).contains(&low), "{low}");
        assert!(m.magnitude_db(6000.0, 48_000.0) < low - 4.0);
        let back = PickupMatcher::new(pair(target, source), 48_000.0);
        assert!(back.magnitude_db(5000.0, 48_000.0) > back.magnitude_db(200.0, 48_000.0) + 3.0);
    }

    #[test]
    fn out_of_phase_loses_the_lows() {
        let source = Pickup::new(PickupType::SingleCoil, PickupPosition::Both);
        let target = source.with_phase_out(true);
        let m = PickupMatcher::new(pair(source, target), 48_000.0);
        assert!(m.magnitude_db(1400.0, 48_000.0) > m.magnitude_db(120.0, 48_000.0) + 12.0);
    }

    #[test]
    fn the_off_switch_works() {
        let source = Pickup::new(PickupType::Lipstick, PickupPosition::Neck);
        let mut m = PickupMatcher::new(
            PickupMatch {
                on: false,
                source,
                target: Pickup::default(),
                offset_db: 3.0,
            },
            48_000.0,
        );
        let mut buf = [0.5, 0.25];
        m.process(&mut buf);
        assert_eq!(buf, [0.5, 0.25]);
    }
}
