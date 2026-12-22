//! Carries the guitar from the input of one device to the output of another, on systems that
//! call the program separately for both. Where one thread can look after both, the
//! [`relay`](super::relay) needs less time.
//!
//! The two callbacks come at different times and, with two devices, from two clocks that never
//! agree completely. The bridge keeps a small reserve between them: it plays back a trace
//! faster or slower, by less than anybody can hear, so that the reserve stays as small as the
//! devices allow.
//!
//! Input and output of one interface keep in step, and then the reserve is next to nothing and
//! the samples are passed on untouched. Two devices drift past each other until, about once a
//! minute, one block more or less comes in between two blocks of the output. After that has
//! torn a gap twice, the reserve is large enough for it.

use rtrb::{Consumer, Producer, RingBuffer};
use std::f64::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

/// Points of the interpolation filter on each side of a sample, which is also its delay.
const HALF: usize = 12;
const PHASES: usize = 128;
/// Largest deviation from the nominal speed: 0.9 cents.
const MAX_BEND: f64 = 500e-6;
/// Time in which a deviation from the wanted reserve is corrected.
const CORRECTION_SECONDS: f64 = 4.0;
/// How long the reserve is watched before it is judged.
const WATCH_SECONDS: f64 = 0.5;
/// Nothing is heard in this time after the start, while the reserve is brought to its size.
const SETTLE_SECONDS: f64 = 0.25;
const MIN_RESERVE_SECONDS: f64 = 0.001;
const MAX_RESERVE_SECONDS: f64 = 0.040;
/// A block of the input and this much above the wanted reserve is dropped at once.
const TOO_MUCH_SECONDS: f64 = 0.004;
/// Fades around everything that is not smooth by itself.
const FADE_SECONDS: f64 = 0.002;

/// What both sides tell the rest of the program.
#[derive(Default)]
pub struct Report {
    /// Samples that the input delivers at once.
    block: AtomicU32,
    /// Average time in microseconds from the recording of a sample to its sound, as far as the
    /// devices know, and without the amp.
    delay: AtomicU32,
    /// The share of it until the program gets the sample.
    input: AtomicU32,
    /// Times that the output found nothing to play.
    gaps: AtomicU32,
}

impl Report {
    pub fn delay_ms(&self) -> f32 {
        self.delay.load(Relaxed) as f32 / 1000.0
    }

    pub fn input_ms(&self) -> f32 {
        self.input.load(Relaxed) as f32 / 1000.0
    }

    pub fn gaps(&self) -> u32 {
        self.gaps.load(Relaxed)
    }

    pub(super) fn gap(&self) {
        self.gaps.fetch_add(1, Relaxed);
    }

    pub(super) fn delay_is(&self, seconds: f64) {
        average(&self.delay, seconds);
    }

    pub(super) fn input_is(&self, seconds: f64) {
        average(&self.input, seconds);
    }
}

/// Moves a value in microseconds a little towards a new one. Only one thread writes each.
fn average(value: &AtomicU32, seconds: f64) {
    let (old, new) = (value.load(Relaxed) as f32, seconds.max(0.0) as f32 * 1e6);
    // The first value counts fully, and so does one that is far off, after another start.
    let next = if (new - old).abs() > 5000.0 {
        new
    } else {
        old + (new - old) * 0.05
    };
    value.store(next.round() as u32, Relaxed);
}

/// Reads a signal at any speed near its own.
pub(super) struct Interpolator {
    /// One row of `taps` values per phase, and one more at the end.
    kernel: Vec<f32>,
    taps: usize,
    /// The last input samples, written twice so that a run of them is always in one piece.
    history: Vec<f32>,
    at: usize,
    /// Distance of the next output sample from the newest input sample. From 1 on, more input
    /// is needed.
    phase: f64,
}

impl Interpolator {
    pub fn new(from: f64, to: f64) -> Self {
        // To go down in rate, the filter has to be longer to stay as steep.
        let half = (HALF as f64 * (from / to).max(1.0)).ceil() as usize;
        Self {
            kernel: kernel(half, (to / from).min(1.0)),
            taps: 2 * half,
            history: vec![0.0; 4 * half],
            at: 0,
            phase: 1.0,
        }
    }

    /// In input samples.
    pub fn delay(&self) -> f64 {
        self.taps as f64 / 2.0
    }

    pub fn is_hungry(&self) -> bool {
        self.phase >= 1.0
    }

    pub fn push(&mut self, x: f32) {
        self.history[self.at] = x;
        self.history[self.at + self.taps] = x;
        self.at = (self.at + 1) % self.taps;
        self.phase -= 1.0;
    }

    /// The next output sample, when it is not hungry. `ratio` is the number of input samples
    /// until the one after it.
    pub fn take(&mut self, ratio: f64) -> f32 {
        let y = self.interpolate();
        self.phase += ratio;
        y
    }

    /// Instead of [`Self::take`], when the output takes the input samples as they are.
    pub fn pass(&mut self) {
        self.phase += 1.0;
    }

    pub fn reset(&mut self) {
        self.history.fill(0.0);
        self.phase = 1.0;
    }

    fn interpolate(&self) -> f32 {
        let position = self.phase * PHASES as f64;
        let index = (position as usize).min(PHASES - 1);
        let t = (position - index as f64) as f32;
        let (a, b) = self.kernel[index * self.taps..][..2 * self.taps].split_at(self.taps);
        let x = &self.history[self.at..self.at + self.taps];
        let mut lanes = [0.0f32; 8];
        for ((x, a), b) in x.chunks(8).zip(a.chunks(8)).zip(b.chunks(8)) {
            for (((lane, x), a), b) in lanes.iter_mut().zip(x).zip(a).zip(b) {
                *lane += x * (a + (b - a) * t);
            }
        }
        lanes.iter().sum()
    }
}

/// The end at the input device.
pub struct Feed {
    ring: Producer<f32>,
    channels: usize,
    channel: usize,
    report: Arc<Report>,
    clock: Arc<Recorded>,
    rate: f64,
    pushed: u64,
}

/// When a sample was recorded: the `count`-th one ended at `time`. Both sides may look at the
/// same moment, which makes one value of an average wrong by a block.
#[derive(Default)]
struct Recorded {
    count: AtomicU64,
    /// Seconds, as bits.
    time: AtomicU64,
}

/// The end at the output device.
pub struct Drain {
    ring: Consumer<f32>,
    report: Arc<Report>,
    clock: Arc<Recorded>,
    taken: u64,
    /// Sample rate of the input.
    rate: f64,
    /// Input samples per output sample, when both clocks are exact.
    nominal: f64,
    ratio: f64,
    bend: Interpolator,
    /// Both devices have one clock, and the samples are passed on as they are.
    direct: bool,
    state: State,
    settled: bool,
    gain: f32,
    fade: f32,
    last: f32,
    /// Wanted low point of the reserve in input samples.
    reserve: f64,
    lowest: usize,
    watched: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Collects a reserve.
    Waiting,
    Running,
    /// Fades out to drop this many samples.
    Dropping(usize),
}

/// What is connected.
#[derive(Clone, Copy, Debug)]
pub struct Wires {
    /// Channels of the input, and the one that the guitar is in.
    pub channels: usize,
    pub channel: usize,
    /// Sample rates of input and output.
    pub from: f64,
    pub to: f64,
    /// Both belong to the same device.
    pub one_clock: bool,
}

pub fn bridge(wires: Wires) -> (Feed, Drain, Arc<Report>) {
    let Wires { from, to, .. } = wires;
    let channels = wires.channels.max(1);
    let report = Arc::new(Report::default());
    let clock = Arc::new(Recorded::default());
    // Half a second is far more than any device delivers at once.
    let (send, receive) = RingBuffer::new((from * 0.5) as usize);
    let feed = Feed {
        ring: send,
        channels,
        channel: wires.channel.min(channels - 1),
        report: report.clone(),
        clock: clock.clone(),
        rate: from,
        pushed: 0,
    };
    let drain = Drain {
        ring: receive,
        report: report.clone(),
        clock,
        taken: 0,
        rate: from,
        nominal: from / to,
        ratio: from / to,
        bend: Interpolator::new(from, to),
        direct: wires.one_clock && from == to,
        state: State::Waiting,
        settled: false,
        gain: 0.0,
        fade: (1.0 / (FADE_SECONDS * to)) as f32,
        last: 0.0,
        reserve: MIN_RESERVE_SECONDS * from,
        lowest: usize::MAX,
        watched: 0.0,
    };
    (feed, drain, report)
}

impl Feed {
    /// Takes one channel out of the interleaved samples of a block. `recorded` is the time of
    /// its first sample in seconds, `now` the present on the same clock.
    pub fn push<T: Copy>(
        &mut self,
        data: &[T],
        recorded: f64,
        now: f64,
        convert: impl Fn(T) -> f32,
    ) {
        let frames = data.len() / self.channels;
        self.report.block.store(frames as u32, Relaxed);
        // What does not fit is lost. That only happens when the output has stopped.
        let fits = frames.min(self.ring.slots());
        if let Ok(chunk) = self.ring.write_chunk_uninit(fits) {
            let samples = data.iter().skip(self.channel).step_by(self.channels);
            self.pushed += chunk.fill_from_iter(samples.map(|x| convert(*x))) as u64;
        }
        let end = recorded + frames as f64 / self.rate;
        self.clock.time.store(end.to_bits(), Relaxed);
        self.clock.count.store(self.pushed, Relaxed);
        self.report.input_is(now - recorded);
    }
}

impl Drain {
    /// False until the reserve has its size. Nothing should be heard before that.
    pub fn is_settled(&self) -> bool {
        self.settled
    }

    /// Fills a block, with silence when there is nothing to play. Its first sample will be
    /// heard at `plays`, on the clock of [`Feed::push`].
    pub fn read(&mut self, out: &mut [f32], plays: f64) {
        let needed = (out.len() as f64 * self.ratio).ceil() as usize + 1;
        if self.state == State::Waiting {
            let start = needed + self.reserve as usize + self.block();
            if self.ring.slots() >= start {
                self.state = State::Running;
                self.lowest = usize::MAX;
                self.watched = 0.0;
            }
        }
        if self.state != State::Waiting {
            self.tell(plays);
        }
        for x in out.iter_mut() {
            *x = self.next();
        }
        if self.state != State::Waiting {
            self.judge(out.len());
        }
    }

    /// Samples that the input delivers at once.
    fn block(&self) -> usize {
        self.report.block.load(Relaxed) as usize
    }

    /// Reports how old the next sample will be when it is heard.
    fn tell(&self, plays: f64) {
        let count = self.clock.count.load(Relaxed);
        let end = f64::from_bits(self.clock.time.load(Relaxed));
        let filter = if self.direct { 0.0 } else { self.bend.delay() };
        let recorded = end - (count as f64 - self.taken as f64 + filter) / self.rate;
        self.report.delay_is(plays - recorded);
    }

    fn pop(&mut self) -> Option<f32> {
        let x = self.ring.pop().ok()?;
        self.taken += 1;
        Some(x)
    }

    fn drop_samples(&mut self, count: usize) {
        let count = count.min(self.ring.slots());
        if let Ok(chunk) = self.ring.read_chunk(count) {
            chunk.commit_all();
            self.taken += count as u64;
        }
    }

    fn next(&mut self) -> f32 {
        if self.state == State::Waiting {
            // The end of what was heard last fades away instead of breaking off.
            self.last *= 0.98;
            return self.last;
        }
        while self.direct || self.bend.is_hungry() {
            let Some(x) = self.pop() else {
                self.run_dry();
                return self.last;
            };
            if self.direct {
                return self.fade(x);
            }
            self.bend.push(x);
        }
        let x = self.bend.take(self.ratio);
        self.fade(x)
    }

    fn fade(&mut self, x: f32) -> f32 {
        if let State::Dropping(count) = self.state {
            self.gain -= self.fade;
            if self.gain <= 0.0 {
                self.gain = 0.0;
                self.drop_samples(count);
                self.state = State::Running;
                self.lowest = usize::MAX;
                self.watched = 0.0;
            }
        } else {
            self.gain = (self.gain + self.fade).min(1.0);
        }
        self.last = x * self.gain;
        self.last
    }

    fn run_dry(&mut self) {
        self.state = State::Waiting;
        self.gain = 0.0;
        self.bend.reset();
        self.ratio = self.nominal;
        // The devices need more than this one, evidently.
        let more = (self.reserve * 0.6).max(self.block() as f64 / 2.0);
        self.reserve = (self.reserve + more).min(MAX_RESERVE_SECONDS * self.rate);
        if self.settled {
            self.report.gap();
            // One interface with two clocks is rare, but this would be a sign of it.
            self.direct &= self.report.gaps() < 2;
        }
    }

    /// Looks at the low point of the reserve and corrects the speed.
    fn judge(&mut self, played: usize) {
        let left = self.ring.slots();
        self.lowest = self.lowest.min(left);
        self.watched += played as f64 * self.nominal / self.rate;
        if !self.settled && self.watched >= SETTLE_SECONDS {
            // Nobody hears this yet, so everything that is too much can go at once.
            self.settled = true;
            let excess = self.lowest as f64 - self.reserve;
            self.drop_samples(excess.max(0.0) as usize);
            self.watched = 0.0;
            self.lowest = usize::MAX;
            return;
        }
        if self.watched < WATCH_SECONDS {
            return;
        }
        let excess = self.lowest as f64 - self.reserve;
        self.watched = 0.0;
        self.lowest = usize::MAX;
        if excess > TOO_MUCH_SECONDS * self.rate + self.block() as f64 {
            self.state = State::Dropping(excess as usize);
        }
        let bend = excess / (CORRECTION_SECONDS * self.rate);
        self.ratio = self.nominal * (1.0 + bend.clamp(-MAX_BEND, MAX_BEND));
    }
}

/// A sinc function under a Kaiser window for every phase, for a passband of `width` times the
/// input's.
fn kernel(half: usize, width: f64) -> Vec<f32> {
    let bessel = |x: f64| {
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..30 {
            term *= (x / 2.0 / k as f64).powi(2);
            sum += term;
        }
        sum
    };
    const BETA: f64 = 6.0;
    let mut kernel = Vec::with_capacity((PHASES + 1) * 2 * half);
    for phase in 0..=PHASES {
        let shift = phase as f64 / PHASES as f64;
        let row = (0..2 * half).map(|i| {
            // The newest sample is the last one in the history.
            let t = i as f64 - (half as f64 - 1.0) - shift;
            let r = t / half as f64;
            let window = bessel(BETA * (1.0 - r * r).max(0.0).sqrt()) / bessel(BETA);
            let x = PI * t * width;
            let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
            sinc * window
        });
        let row: Vec<f64> = row.collect();
        let sum: f64 = row.iter().sum();
        kernel.extend(row.iter().map(|v| (v / sum) as f32));
    }
    kernel
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs two devices with clocks and block sizes of their own for some time and returns
    /// what the output played. `late` delays single input blocks, in seconds.
    fn run(
        input: impl Fn(f64) -> f32,
        (from, in_block): (f64, usize),
        (to, out_block): (f64, usize),
        clock_error: f64,
        late: impl Fn(usize) -> f64,
        seconds: f64,
    ) -> (Vec<f32>, Arc<Report>) {
        let (mut feed, mut drain, report) = bridge(Wires {
            channels: 2,
            channel: 1,
            from,
            to,
            one_clock: clock_error == 0.0,
        });
        let mut played = Vec::new();
        let mut block = vec![0.0f32; out_block];
        let (mut n_in, mut n_out) = (0usize, 0usize);
        let mut samples = Vec::new();
        loop {
            let time_in =
                (n_in + 1) as f64 * in_block as f64 / (from * (1.0 + clock_error)) + late(n_in);
            let time_out = 0.0031 + n_out as f64 * out_block as f64 / to;
            if time_out > seconds {
                return (played, report);
            }
            if time_in <= time_out {
                samples.clear();
                for i in 0..in_block {
                    let t = (n_in * in_block + i) as f64 / from;
                    // The other channel must not be heard.
                    samples.extend([9.0, input(t)]);
                }
                let recorded = (n_in * in_block) as f64 / (from * (1.0 + clock_error));
                feed.push(&samples, recorded, time_in, |x| x);
                n_in += 1;
            } else {
                // The device plays the last block while the program works on this one.
                drain.read(&mut block, time_out + out_block as f64 / to);
                played.extend_from_slice(&block);
                n_out += 1;
            }
        }
    }

    fn sine(hz: f64) -> impl Fn(f64) -> f32 {
        move |t| (2.0 * PI * hz * t).sin() as f32 * 0.5
    }

    /// Largest second difference, which a click makes large and a sine keeps small.
    fn roughness(x: &[f32]) -> f32 {
        x.windows(3)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn one_clock_leaves_next_to_no_reserve() {
        for (from, to) in [(48000.0, 48000.0), (44100.0, 48000.0), (96000.0, 48000.0)] {
            let blocks = ((from / 100.0) as usize, (to / 100.0) as usize);
            let (x, report) = run(
                sine(200.0),
                (from, blocks.0),
                (to, blocks.1),
                0.0,
                |_| 0.0,
                40.0,
            );
            assert_eq!(report.gaps(), 0, "{from} {to}");
            check_sine(&x[(to * 2.0) as usize..], to);
            // A block at the input and one at the output, one millisecond, and the time that
            // passes in this test between the two callbacks.
            assert!(report.delay_ms() < 24.5, "{} ms", report.delay_ms());
        }
    }

    #[test]
    fn two_clocks_make_no_gaps_after_the_first_minutes() {
        for error in [-150e-6, 60e-6, 150e-6] {
            let (x, report) = run(
                sine(200.0),
                (48000.0, 480),
                (48000.0, 480),
                error,
                |_| 0.0,
                500.0,
            );
            assert!(report.gaps() <= 2, "{error}: {} gaps", report.gaps());
            check_sine(&x[200 * 48000..], 48000.0);
            assert!(report.delay_ms() < 38.0, "{} ms", report.delay_ms());
        }
    }

    /// Neither gaps nor clicks, and the full level.
    fn check_sine(x: &[f32], rate: f64) {
        let smooth = 0.5 * (2.0 * PI * 200.0 / rate).powi(2) as f32;
        let worst = roughness(x);
        assert!(worst < smooth * 1.05, "{worst} instead of {smooth}");
        for second in x.chunks_exact(rate as usize) {
            let peak = second.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            assert!((peak - 0.5).abs() < 0.005, "{peak}");
        }
    }

    #[test]
    fn small_blocks_give_a_small_delay() {
        let (_, report) = run(
            sine(200.0),
            (48000.0, 64),
            (48000.0, 64),
            0.0,
            |_| 0.0,
            20.0,
        );
        assert_eq!(report.gaps(), 0);
        assert!(report.delay_ms() < 5.0, "{} ms", report.delay_ms());
    }

    #[test]
    fn a_late_input_leads_to_a_larger_reserve() {
        // Now and then a block comes 6 ms late.
        let late = |n: usize| if n % 370 == 369 { 0.006 } else { 0.0 };
        let (_, report) = run(
            sine(200.0),
            (48000.0, 480),
            (48000.0, 480),
            0.0,
            late,
            120.0,
        );
        let gaps = report.gaps();
        assert!((1..4).contains(&gaps), "{gaps} gaps after 32 late blocks");
    }

    #[test]
    fn a_hiccup_does_not_leave_a_delay_behind() {
        // For a third of a second nothing comes, then everything at once.
        let late = |n: usize| if (500..533).contains(&n) { 0.33 } else { 0.0 };
        let (x, report) = run(sine(200.0), (48000.0, 480), (48000.0, 480), 0.0, late, 15.0);
        assert!(report.gaps() >= 1);
        assert!(report.delay_ms() < 30.0, "{} ms", report.delay_ms());
        let end = &x[14 * 48000..];
        assert!(roughness(end) < 0.0005);
    }

    #[test]
    fn treble_gets_through() {
        for (from, to) in [(48000.0, 48000.0), (44100.0, 48000.0)] {
            let (x, _) = run(sine(10000.0), (from, 441), (to, 480), 60e-6, |_| 0.0, 10.0);
            let settled = &x[(4.0 * to) as usize..];
            let power = settled.iter().map(|x| (x * x) as f64).sum::<f64>() / settled.len() as f64;
            let db = 10.0 * (power / 0.125).log10();
            assert!(db.abs() < 0.3, "{from} to {to}: {db:.2} dB");
        }
    }
}
