//! Hands the guitar from the input to the output when one thread looks after both.
//!
//! Whatever the input brings is played at once. The only thing that waits is what lies in the
//! buffer of the output, and that has to be just enough to last until the next block of the
//! guitar arrives. How much that is depends on the devices, on the computer and on what else it
//! is doing, so it is measured all the time: the *spare time* says how much earlier than
//! necessary a block has come.
//!
//! - Before anything is heard, the delay settles where the spare time is just large enough.
//! - A gap makes the output wait and so lengthens the delay by itself. After that a little more
//!   time is kept in hand.
//! - What a hiccup has left behind is taken away again, when the guitar is quiet.
//! - One interface has one clock, and its samples are passed on untouched. Two devices drift
//!   apart. As soon as that shows, the guitar is played a trace faster or slower, by less than
//!   anybody can hear.

use super::bridge::{Interpolator, Report};
use std::collections::VecDeque;
use std::sync::Arc;

/// Spare time that is kept at first, on top of what the amp needs to work.
const SPARE: f64 = 0.0007;
/// The same for an output that takes steps. More would often cost a whole step, so it is worth
/// the risk of a first gap.
const SPARE_STEPPING: f64 = 0.0004;
const MOST_SPARE: f64 = 0.040;
/// Nothing is heard in this time after the start.
const SETTLE: f64 = 0.4;
/// How long the spare time is watched before it is judged.
const WATCH_SETTLING: f64 = 0.08;
const WATCH: f64 = 2.0;
/// A delay that is longer than necessary by less than this is left alone.
const TOLERANCE: f64 = 0.0004;
/// If the guitar never pauses, a delay that is one millisecond too long is shortened anyway after
/// this time. A larger one bothers more and has to go sooner.
const PATIENCE: f64 = 12.0;
/// Below this level nobody notices a splice. Full scale is 1.
const QUIET: f32 = 0.003;
/// When the delay moves by this much without a reason, the clocks are different.
const DRIFT: f64 = 0.00025;
const DRIFTS: i32 = 2;
/// Largest deviation from the nominal speed: 0.9 cents.
const MAX_BEND: f64 = 500e-6;
/// Time in which a deviation is corrected by playing faster or slower.
const CORRECTION: f64 = 8.0;
/// A jump of the output by more than this is a gap.
const JUMP: f64 = 0.0003;
/// Most samples that lie here, in seconds.
const ROOM: f64 = 0.5;

/// How the output stands at one moment. Times are in seconds of one clock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    pub now: f64,
    /// Samples that have been handed over and that the device has not taken yet.
    pub waiting: usize,
    /// Samples that could be handed over now.
    pub room: usize,
    /// The device has just taken a step.
    pub took: bool,
    /// Time from waking up to handing over, the last time.
    pub worked: f64,
}

/// How a device works.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub rate: f64,
    /// Samples that it brings or takes at once.
    pub step: usize,
}

pub struct Relay {
    report: Arc<Report>,
    input: Pace,
    rate: f64,
    /// An output that takes its samples in steps, in seconds. One that is played for this
    /// program alone takes them one by one.
    step: Option<f64>,
    ready: VecDeque<f32>,
    spliced: Vec<f32>,
    bend: Interpolator,
    /// The two devices have different rates or clocks, and the interpolator is at work.
    bending: bool,
    /// The clocks are different.
    drifting: bool,
    /// It has just started.
    joining: bool,
    ratio: f64,
    /// How much faster the clock of the input is.
    trend: f64,
    /// Deviation from the nominal speed at the moment.
    now_bent: f64,

    settled: bool,
    started: Option<f64>,
    /// Spare time that is kept.
    spare: f64,
    /// Longest time that the amp has needed lately.
    worked: f64,
    watched_since: f64,
    lowest: f64,
    too_long_since: Option<f64>,
    /// Samples to be taken away, or to be added if negative.
    correction: i64,

    /// When the output last took a step.
    took: Option<f64>,
    /// What waited in the output after the last block.
    handed: usize,
    /// Time between the taking of a sample and its sound.
    behind: Option<f64>,

    /// When the last sample that has come was recorded.
    recorded: f64,
    /// When the next sample would be heard if everything went on without a gap.
    expected: Option<f64>,
    /// The spare time of the last block, and whether it was too short.
    left: f64,
    empty: bool,
    /// Sums of the moments and of the delays since the last look, and how many there are.
    delays: (Point, u32),
    /// The delay as it was at the last look, and at the first one since the last gap.
    last: Option<Point>,
    first: Option<Point>,
    /// The delay as it was, and how often it has moved up (positive) or down since.
    reference: Option<f64>,
    drifted: i32,
}

#[derive(Clone, Copy, Default)]
struct Point {
    time: f64,
    delay: f64,
}

impl Point {
    /// Seconds of delay that are added in every second.
    fn slope_to(self, later: Self) -> f64 {
        (later.delay - self.delay) / (later.time - self.time).max(0.1)
    }
}

impl Relay {
    /// `shared_step` is the step of an output that other programs use as well.
    pub fn new(input: Pace, output: Pace, shared: bool, report: Arc<Report>) -> Self {
        let room = (ROOM * output.rate) as usize;
        let nominal = input.rate / output.rate;
        Self {
            report,
            input,
            rate: output.rate,
            step: shared.then(|| output.step as f64 / output.rate),
            ready: VecDeque::with_capacity(2 * room),
            spliced: Vec::with_capacity(2 * room),
            bend: Interpolator::new(input.rate, output.rate),
            bending: input.rate != output.rate,
            drifting: false,
            joining: false,
            ratio: nominal,
            trend: 0.0,
            now_bent: 0.0,
            settled: false,
            started: None,
            spare: if shared { SPARE_STEPPING } else { SPARE },
            worked: 0.0,
            watched_since: 0.0,
            lowest: f64::MAX,
            too_long_since: None,
            correction: 0,
            took: None,
            handed: 0,
            behind: None,
            recorded: 0.0,
            expected: None,
            left: 0.0,
            empty: false,
            delays: (Point::default(), 0),
            last: None,
            first: None,
            reference: None,
            drifted: 0,
        }
    }

    /// False until the delay has been found. Nothing should be heard before that.
    pub fn is_settled(&self) -> bool {
        self.settled
    }

    /// Takes a block of the guitar at `now`. Its first sample was recorded at `recorded`.
    pub fn captured(&mut self, samples: &[f32], recorded: f64, now: f64) {
        let seconds = samples.len() as f64 / self.input.rate;
        self.recorded = recorded + seconds;
        self.report.input_is(now - recorded);
        let first = self.ready.len();
        let mut space = self.ready.capacity() - first;
        for x in samples {
            // The interpolator always knows the last samples, so that it can take over.
            self.bend.push(*x);
            if !self.bending {
                self.bend.pass();
                if space > 0 {
                    space -= 1;
                    self.ready.push_back(*x);
                }
                continue;
            }
            while !self.bend.is_hungry() {
                let y = self.bend.take(self.ratio);
                if space > 0 {
                    space -= 1;
                    self.ready.push_back(y);
                }
            }
        }
        if std::mem::take(&mut self.joining) {
            // What comes out of the interpolator is a little older.
            let ready = self.ready.range_mut(first..);
            for (i, (y, x)) in ready.zip(samples).enumerate() {
                *y = mix(*x, *y, i, samples.len());
            }
        }
    }

    /// How many samples to hand over now.
    pub fn wanted(&mut self, output: &Moment) -> usize {
        let fewer = output.waiting < self.handed;
        self.handed = output.waiting;
        if output.took {
            self.step_taken(output.now);
        } else if fewer && let (Some(step), Some(took)) = (self.step, &mut self.took) {
            // It has taken one, and the message about it is still on its way.
            *took = (*took + step).min(output.now);
        }
        if self.ready.is_empty() {
            return 0;
        }
        let started = *self.started.get_or_insert(output.now);
        self.worked = (self.worked * 0.999).max(output.worked);
        let spare = self.spare_time(output);
        self.empty = output.waiting == 0 || output.worked > self.left;
        self.left = spare;
        self.lowest = self.lowest.min(spare);
        let watch = if self.settled { WATCH } else { WATCH_SETTLING };
        if self.watched_since == 0.0 {
            self.watched_since = output.now;
        } else if output.now - self.watched_since >= watch {
            self.judge(output.now);
        } else if self.settled && self.correction == 0 && spare < self.worked + 0.4 * self.spare {
            // Close to a gap: a splice is better than that.
            self.judge(output.now);
        }
        if !self.settled && output.now - started >= SETTLE && self.correction == 0 {
            self.settled = true;
        }
        self.correct();
        let wanted = self.ready.len().min(output.room);
        self.handed += wanted;
        wanted
    }

    /// Fills the next samples. The first of them will be heard at `plays`.
    pub fn read(&mut self, out: &mut [f32], plays: f64) {
        if let Some(expected) = self.expected {
            let late = plays - expected;
            let gap = match self.step {
                // It has missed a whole step.
                Some(step) => late > 0.5 * step,
                // Some devices are not exact about the time, so that alone proves nothing.
                None => self.empty && late > JUMP,
            };
            if gap {
                self.gap();
            }
        }
        let filter = if self.bending {
            self.bend.delay() / self.input.rate
        } else {
            0.0
        };
        let delay = plays + self.ready.len() as f64 / self.rate - self.recorded + filter;
        self.report.delay_is(delay);
        self.delays.0.time += plays;
        self.delays.0.delay += delay;
        self.delays.1 += 1;
        let filled = self.ready.len().min(out.len());
        for (o, x) in out.iter_mut().zip(self.ready.drain(..filled)) {
            *o = x;
        }
        out[filled..].fill(0.0);
        let seconds = out.len() as f64 / self.rate;
        self.expected = Some(plays + seconds);
    }

    /// The device breathes evenly, but this thread hears of it with some delay now and then.
    fn step_taken(&mut self, now: f64) {
        let Some(step) = self.step else {
            return;
        };
        self.took = Some(match self.took {
            Some(last) => {
                let steps = ((now - last) / step).round().max(0.0);
                let expected = last + steps * step;
                let late = now - expected;
                if (0.0..0.4 * step).contains(&late) {
                    expected + 0.02 * late
                } else {
                    now
                }
            }
            None => now,
        });
    }

    /// How much later the samples that come now could have come.
    fn spare_time(&mut self, output: &Moment) -> f64 {
        let waiting = output.waiting as f64 / self.rate;
        let (Some(step), Some(took)) = (self.step, self.took) else {
            return waiting;
        };
        // The next steps are taken at these times, whatever happens. What waits now is enough
        // for some of them.
        let next = (took + step - output.now).clamp(0.0, step);
        let since = step - next;
        if !self.drifting {
            return next + (waiting / step + 1e-6).floor() * step;
        }
        // With two clocks the steps wander past the blocks of the guitar, and the time until the
        // next one has to be there twice. The moment at which a sample is heard does not jump
        // when a block comes just before or just after a step.
        let left = match self.expected {
            Some(expected) => {
                let behind = expected - output.now - next - waiting;
                let known = self.behind.get_or_insert(behind);
                if (0.25..0.75).contains(&(since / step)) {
                    *known += 0.05 * (behind - *known);
                }
                expected - output.now - *known
            }
            None => next + waiting,
        };
        left - step
    }

    /// Spare time that is wanted.
    fn needed(&self) -> f64 {
        (self.spare + self.worked).min(MOST_SPARE)
    }

    /// The smallest change that shows, in seconds. An output that takes steps does not notice
    /// anything smaller than a block.
    fn grain(&self) -> f64 {
        match self.step {
            Some(step) if !self.drifting => step.min(self.input.step as f64 / self.input.rate),
            _ => 0.0,
        }
    }

    /// Looks at the spare time of the last moments.
    fn judge(&mut self, now: f64) {
        let excess = self.lowest - self.needed();
        let grain = self.grain();
        self.watched_since = now;
        self.lowest = f64::MAX;
        self.follow_clock();
        if !self.drifting && self.drifted.abs() >= DRIFTS {
            self.spare = self.spare.max(SPARE);
            self.joining = !self.bending;
            self.bending = true;
            self.drifting = true;
            self.behind = None;
            return;
        }

        let samples = |seconds: f64| (seconds * self.rate).round() as i64;
        let missing = if self.settled {
            // Half of the reserve may be used up before anything is done.
            excess < -0.5 * self.spare
        } else {
            excess < -1.0 / self.rate
        };
        if missing {
            self.correction = -samples(excess.abs().max(grain));
            self.too_long_since = None;
        } else if excess > grain + if self.settled { TOLERANCE } else { 0.0 } {
            let long_since = *self.too_long_since.get_or_insert(now);
            let much = if grain > 0.0 {
                (excess / grain).floor() * grain
            } else {
                excess
            };
            let patience = PATIENCE * (0.001 / much).min(1.0);
            if !self.settled || self.is_quiet() || now - long_since > patience {
                self.correction = samples(much);
                self.too_long_since = None;
            }
        } else {
            self.too_long_since = None;
        }
        if self.drifting {
            let back = (excess / CORRECTION).clamp(-0.5 * MAX_BEND, 0.5 * MAX_BEND);
            self.now_bent = (self.trend + back).clamp(-MAX_BEND, MAX_BEND);
            self.ratio = self.input.rate / self.rate * (1.0 + self.now_bent);
        }
    }

    /// The delay of two devices with one clock stays the same for ever. If it moves on and on in
    /// one direction, there are two, and the speed of that is the difference between them.
    fn follow_clock(&mut self) {
        let (sum, count) = std::mem::take(&mut self.delays);
        if !self.settled || count == 0 {
            return;
        }
        let point = Point {
            time: sum.time / count as f64,
            delay: sum.delay / count as f64,
        };
        let last = self.last.replace(point);
        let first = *self.first.get_or_insert(point);
        if self.drifting {
            // A short look is not exact enough.
            if let Some(last) = last
                && point.time - last.time > 0.5 * WATCH
            {
                let found = last.slope_to(point) + self.now_bent;
                self.trend += 0.2 * (found - self.trend);
                self.trend = self.trend.clamp(-MAX_BEND, MAX_BEND);
            }
            return;
        }
        let moved = point.delay - *self.reference.get_or_insert(point.delay);
        if moved.abs() > DRIFT {
            let direction = moved.signum() as i32;
            self.drifted = direction * ((self.drifted * direction).max(0) + 1);
            self.reference = Some(point.delay);
            self.trend = first.slope_to(point).clamp(-MAX_BEND, MAX_BEND);
        }
    }

    fn is_quiet(&self) -> bool {
        self.ready.iter().all(|x| x.abs() < QUIET)
    }

    fn gap(&mut self) {
        self.expected = None;
        self.reference = None;
        self.first = None;
        self.last = None;
        self.delays = (Point::default(), 0);
        self.watched_since = 0.0;
        self.lowest = f64::MAX;
        if self.settled {
            self.report.gap();
            self.spare = (self.spare * 1.5).min(MOST_SPARE);
        }
    }

    /// Makes what is ready longer or shorter, by fading from one place in the guitar to another.
    fn correct(&mut self) {
        let n = self.ready.len();
        let d = (self.correction.unsigned_abs() as usize).min(n / 2);
        if d == 0 {
            return;
        }
        let less = self.correction.signum() as f64 * d as f64 / self.rate;
        let points = [&mut self.last, &mut self.first].into_iter().flatten();
        for delay in points.map(|p| &mut p.delay).chain(&mut self.reference) {
            *delay -= less;
        }
        let x = self.ready.make_contiguous();
        self.spliced.clear();
        if self.correction > 0 {
            let length = n - d;
            self.spliced
                .extend((0..length).map(|i| mix(x[i], x[i + d], i, length)));
            self.correction -= d as i64;
        } else {
            self.spliced.extend_from_slice(&x[..d]);
            self.spliced
                .extend((d..n).map(|i| mix(x[i], x[i - d], i - d, n - d)));
            self.spliced.extend_from_slice(&x[n - d..]);
            self.correction += d as i64;
        }
        self.ready.clear();
        self.ready.extend(&self.spliced);
        // What comes next is meant to be heard earlier or later than before.
        self.lowest = f64::MAX;
        self.delays = (Point::default(), 0);
    }
}

/// From `a` to `b` in `length` smooth steps.
fn mix(a: f32, b: f32, i: usize, length: usize) -> f32 {
    let t = (i as f32 + 0.5) / length as f32;
    let t = t * t * (3.0 - 2.0 * t);
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::allocations;
    use std::f64::consts::TAU;

    /// Two devices and a thread, all with a time of their own.
    #[derive(Clone, Copy)]
    struct Stage {
        input: Pace,
        output: Pace,
        shared: bool,
        /// The clock of the input is this much faster.
        error: f64,
        /// When the output takes its first step.
        phase: f64,
        /// Time that the amp needs for a block.
        work: f64,
        /// How late the thread wakes up for its n-th block.
        late: fn(usize) -> f64,
        seconds: f64,
    }

    impl Default for Stage {
        fn default() -> Self {
            Self {
                input: pace(48000.0, 144),
                output: pace(48000.0, 144),
                shared: false,
                error: 0.0,
                phase: 0.0013,
                work: 0.0002,
                // Never quite even.
                late: |n| (n * 7919 % 97) as f64 * 2e-6,
                seconds: 20.0,
            }
        }
    }

    fn pace(rate: f64, step: usize) -> Pace {
        Pace { rate, step }
    }

    /// Time between the step of a shared output and the sound of its first sample.
    const BEHIND: f64 = 0.0105;

    struct Heard {
        /// Runs of samples and when they are heard.
        runs: Vec<(f64, Vec<f32>)>,
        rate: f64,
        report: Arc<Report>,
        settled_at: f64,
    }

    impl Heard {
        fn new(rate: f64, report: Arc<Report>) -> Self {
            Self {
                runs: Vec::new(),
                rate,
                report,
                settled_at: f64::MAX,
            }
        }

        fn play(&mut self, at: f64, samples: &[f32]) {
            if let Some((start, run)) = self.runs.last_mut()
                && (*start + run.len() as f64 / self.rate - at).abs() < 1e-5
            {
                run.extend_from_slice(samples);
            } else {
                self.runs.push((at, samples.to_vec()));
            }
        }

        /// Real gaps after the start.
        fn gaps(&self) -> usize {
            let later = self.runs.iter().filter(|r| r.0 > self.settled_at + 0.05);
            later.count()
        }

        /// Everything that was heard after `from`, one second after the other.
        fn after(&self, from: f64) -> Vec<f32> {
            let mut all = Vec::new();
            for (start, run) in &self.runs {
                let skip = ((from - start) * self.rate).max(0.0) as usize;
                all.extend(run.iter().skip(skip));
            }
            all
        }

        /// Average real delay in milliseconds, if the guitar has played the time itself.
        fn delay_after(&self, from: f64) -> f64 {
            let (mut sum, mut count) = (0.0, 0.0);
            for (start, run) in &self.runs {
                for (i, x) in run.iter().enumerate() {
                    let heard = start + i as f64 / self.rate;
                    if heard > from {
                        sum += heard - *x as f64 * 100.0;
                        count += 1.0;
                    }
                }
            }
            1000.0 * sum / count
        }
    }

    /// The time, quiet enough to stay below full scale.
    fn time(t: f64) -> f32 {
        (t / 100.0) as f32
    }

    fn sine(t: f64) -> f32 {
        (TAU * 200.0 * t).sin() as f32 * 0.5
    }

    fn run(stage: Stage, guitar: impl Fn(f64) -> f32) -> Heard {
        let Stage { input, output, .. } = stage;
        let report = Arc::new(Report::default());
        let mut relay = Relay::new(input, output, stage.shared, report.clone());
        let mut heard = Heard::new(output.rate, report);
        let block = input.step as f64 / (input.rate * (1.0 + stage.error));
        let step = output.step as f64 / output.rate;

        let mut queue: VecDeque<f32> = VecDeque::new();
        let (mut steps, mut blocks) = (0usize, 0usize);
        // When everything that was handed over has been played.
        let mut end = 0.0f64;
        let mut free = 0.0f64;
        let mut worked = 0.0;
        let mut started = false;
        loop {
            // The next block of the guitar or the next step of the output, whichever is first.
            let comes = (blocks + 1) as f64 * block;
            let takes = if stage.shared {
                stage.phase + steps as f64 * step
            } else {
                f64::MAX
            };
            if comes.min(takes) > stage.seconds {
                return heard;
            }
            let took = takes <= comes;
            let mut now = comes.min(takes);
            if took {
                let n = queue.len().min(output.step);
                let samples: Vec<f32> = queue.drain(..n).collect();
                if started && n > 0 {
                    heard.play(takes + BEHIND, &samples);
                }
                steps += 1;
            }
            now = (now + (stage.late)(blocks)).max(free);
            // A thread that is late finds that the output has gone on without it.
            while stage.shared && stage.phase + steps as f64 * step <= now {
                let at = stage.phase + steps as f64 * step;
                let n = queue.len().min(output.step);
                let samples: Vec<f32> = queue.drain(..n).collect();
                if n > 0 {
                    heard.play(at + BEHIND, &samples);
                }
                steps += 1;
            }
            while (blocks + 1) as f64 * block <= now {
                let samples: Vec<f32> = (0..input.step)
                    .map(|i| guitar((blocks as f64 + i as f64 / input.step as f64) * block))
                    .collect();
                allocations::none(|| relay.captured(&samples, blocks as f64 * block, now));
                blocks += 1;
            }
            let waiting = if stage.shared {
                queue.len()
            } else {
                ((end - now).max(0.0) * output.rate).round() as usize
            };
            let moment = Moment {
                now,
                waiting,
                room: 40 * output.step - waiting,
                took,
                worked,
            };
            let n = allocations::none(|| relay.wanted(&moment));
            if relay.is_settled() {
                heard.settled_at = heard.settled_at.min(now);
            }
            if n == 0 {
                continue;
            }
            started = true;
            let mut out = vec![9.0; n];
            let plays = if stage.shared {
                let whole = (waiting / output.step) as f64 * step;
                let rest = (waiting % output.step) as f64 / output.rate;
                stage.phase + steps as f64 * step + whole + rest + BEHIND
            } else {
                end.max(now)
            };
            allocations::none(|| relay.read(&mut out, plays));
            worked = stage.work;
            free = now + stage.work;
            if stage.shared {
                // Steps while the amp is at work do not get this block.
                while stage.phase + steps as f64 * step <= free {
                    let at = stage.phase + steps as f64 * step;
                    let n = queue.len().min(output.step);
                    let samples: Vec<f32> = queue.drain(..n).collect();
                    if n > 0 {
                        heard.play(at + BEHIND, &samples);
                    }
                    steps += 1;
                }
                queue.extend(out);
            } else {
                let start = end.max(free);
                heard.play(start, &out);
                end = start + n as f64 / output.rate;
            }
        }
    }

    /// Largest second difference, which a click makes large and a sine keeps small.
    fn roughness(x: &[f32]) -> f32 {
        x.windows(3)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .fold(0.0, f32::max)
    }

    /// What a player notices most. If one of these grows, the app has become slower.
    #[test]
    fn the_delay_stays_as_small_as_the_devices_allow() {
        let both = |input, output, shared, phase| Stage {
            input,
            output,
            shared,
            phase,
            seconds: 12.0,
            ..Stage::default()
        };
        let (ten, three) = (pace(48000.0, 480), pace(48000.0, 144));
        for (what, stage, limit) in [
            ("both alone", both(three, three, false, 0.0), 4.4),
            ("output alone", both(ten, three, false, 0.0), 11.5),
            // One block, the way of the system behind its step, and the time until that step.
            ("shared, short wait", both(ten, ten, true, 0.0020), 23.0),
            ("shared, long wait", both(ten, ten, true, 0.0095), 30.5),
            (
                "shared, hardly any wait",
                both(ten, ten, true, 0.0008),
                22.0,
            ),
            ("shared, no wait", both(ten, ten, true, 0.0002), 31.5),
            ("input alone", both(three, ten, true, 0.0020), 27.0),
            (
                "other rate",
                both(pace(44100.0, 132), three, false, 0.0),
                4.8,
            ),
            (
                "high rate",
                both(pace(192000.0, 1920), ten, true, 0.0020),
                23.5,
            ),
        ] {
            let heard = run(stage, time);
            let real = heard.delay_after(4.0);
            let shown = heard.report.delay_ms() as f64;
            println!("{what}: {real:.2} ms, shown as {shown:.2} ms");
            assert_eq!(heard.gaps(), 0, "{what}");
            assert!(real < limit, "{what}: {real:.2} ms");
            assert!((real - shown).abs() < 0.4, "{what}: {real:.2}, {shown:.2}");
        }
    }

    #[test]
    fn one_clock_leaves_the_samples_alone() {
        let stage = Stage::default();
        let noise = |t: f64| ((t * 48000.0).round() as u32).wrapping_mul(2_654_435_761) as f32;
        let guitar = move |t: f64| noise(t) / u32::MAX as f32 - 0.5;
        let heard = run(stage, guitar).after(2.0);
        let first = heard[0];
        let start = (0..96_000 * 2)
            .find(|n| guitar(*n as f64 / 48000.0) == first)
            .unwrap();
        for (i, x) in heard.iter().enumerate() {
            assert_eq!(*x, guitar((start + i) as f64 / 48000.0), "sample {i}");
        }
    }

    #[test]
    fn two_clocks_are_noticed_and_make_no_gaps() {
        for shared in [false, true] {
            for error in [-150e-6, -20e-6, 60e-6, 150e-6] {
                let step = if shared { 480 } else { 144 };
                let stage = Stage {
                    input: pace(48000.0, step),
                    output: pace(48000.0, step),
                    shared,
                    error,
                    seconds: 300.0,
                    ..Stage::default()
                };
                let heard = run(stage, sine);
                let what = format!("shared {shared}, {error:e}");
                assert_eq!(heard.gaps(), 0, "{what}");
                assert_eq!(heard.report.gaps(), 0, "{what}");
                let end = heard.after(150.0);
                let smooth = 0.5 * (TAU * 200.0 / 48000.0).powi(2) as f32;
                assert!(
                    roughness(&end) < 1.05 * smooth,
                    "{what}: {}",
                    roughness(&end)
                );
                let limit = if shared { 32.5 } else { 5.0 };
                let delay = heard.report.delay_ms();
                println!("{what}: {delay:.2} ms");
                assert!(delay < limit, "{what}: {delay} ms");
            }
        }
    }

    #[test]
    fn a_hiccup_makes_one_gap_and_leaves_no_delay_behind() {
        for shared in [false, true] {
            let step = if shared { 480 } else { 144 };
            let stage = Stage {
                input: pace(48000.0, step),
                output: pace(48000.0, step),
                shared,
                late: |n| if n == 700 { 0.15 } else { 0.0 },
                seconds: 40.0,
                ..Stage::default()
            };
            let calm = run(
                Stage {
                    late: |_| 0.0,
                    ..stage
                },
                time,
            );
            let heard = run(stage, time);
            assert_eq!(heard.gaps(), 1, "shared {shared}");
            assert_eq!(heard.report.gaps(), 1, "shared {shared}");
            let (before, after) = (calm.delay_after(4.0), heard.delay_after(35.0));
            println!("shared {shared}: {before:.2} ms, {after:.2} ms after a hiccup");
            assert!(after < before + 1.0, "{before:.2} ms, {after:.2} ms");
        }
    }

    #[test]
    fn a_restless_computer_gets_more_spare_time() {
        // Every now and then the thread wakes up 2 ms late.
        let stage = Stage {
            late: |n| if n % 211 == 210 { 0.002 } else { 0.0 },
            seconds: 120.0,
            ..Stage::default()
        };
        let heard = run(stage, time);
        let gaps = heard.gaps();
        println!("{gaps} gaps, {:.2} ms", heard.report.delay_ms());
        assert!(gaps <= 4, "{gaps} gaps in 190 late blocks");
        assert!(heard.report.delay_ms() < 7.5);
    }
}
