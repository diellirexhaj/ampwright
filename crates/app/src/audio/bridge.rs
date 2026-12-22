//! Carries the guitar from the input of one device to the output of another.
//!
//! The two callbacks come at different times and, with two devices, from two clocks that never
//! agree completely. The bridge keeps a small reserve between them: it plays back a trace
//! faster or slower, by less than anybody can hear, so that the reserve stays as small as the
//! devices allow.
//!
//! Input and output of one interface keep in step, and then the reserve is next to nothing.
//! Two devices drift past each other until, about once a minute, one block more or less comes
//! in between two blocks of the output. After that has torn a gap twice, the reserve is large
//! enough for it.

use rtrb::{Consumer, Producer, RingBuffer};
use std::f64::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Points of the interpolation filter. Half of them are its delay.
const TAPS: usize = 24;
const PHASES: usize = 128;
/// Largest deviation from the nominal speed: 0.9 cents.
const MAX_BEND: f64 = 500e-6;
/// Time in which a deviation from the wanted reserve is corrected.
const CORRECTION_SECONDS: f64 = 4.0;
/// How long the reserve is watched before it is judged.
const WATCH_SECONDS: f64 = 0.5;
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
    /// Average time from the input to the output in microseconds, without the devices.
    delay: AtomicU32,
    /// Times that the output found nothing to play.
    gaps: AtomicU32,
}

impl Report {
    pub fn delay_ms(&self) -> f32 {
        self.delay.load(Relaxed) as f32 / 1000.0
    }

    pub fn gaps(&self) -> u32 {
        self.gaps.load(Relaxed)
    }
}

/// The end at the input device.
pub struct Feed {
    ring: Producer<f32>,
    channels: usize,
    channel: usize,
    report: Arc<Report>,
}

/// The end at the output device.
pub struct Drain {
    ring: Consumer<f32>,
    report: Arc<Report>,
    /// Sample rate of the input.
    rate: f64,
    /// Input samples per output sample, when both clocks are exact.
    nominal: f64,
    ratio: f64,
    kernel: Box<[[f32; TAPS]; PHASES + 1]>,
    /// The last input samples, written twice so that a run of them is always in one piece.
    history: [f32; 2 * TAPS],
    at: usize,
    phase: f64,
    state: State,
    gain: f32,
    fade: f32,
    last: f32,
    /// Wanted low point of the reserve in input samples.
    reserve: f64,
    lowest: usize,
    watched: f64,
    delay: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Collects a reserve.
    Waiting,
    Running,
    /// Fades out to drop this many samples.
    Dropping(usize),
}

/// Connects an input with `channels` channels at `from` Hz to an output at `to` Hz.
pub fn bridge(channels: usize, channel: usize, from: f64, to: f64) -> (Feed, Drain, Arc<Report>) {
    let report = Arc::new(Report::default());
    // Half a second is far more than any device delivers at once.
    let (send, receive) = RingBuffer::new((from * 0.5) as usize);
    let feed = Feed {
        ring: send,
        channels: channels.max(1),
        channel: channel.min(channels.max(1) - 1),
        report: report.clone(),
    };
    let drain = Drain {
        ring: receive,
        report: report.clone(),
        rate: from,
        nominal: from / to,
        ratio: from / to,
        kernel: kernel((to / from).min(1.0)),
        history: [0.0; 2 * TAPS],
        at: 0,
        phase: 0.0,
        state: State::Waiting,
        gain: 0.0,
        fade: (1.0 / (FADE_SECONDS * to)) as f32,
        last: 0.0,
        reserve: MIN_RESERVE_SECONDS * from,
        lowest: usize::MAX,
        watched: 0.0,
        delay: 0.0,
    };
    (feed, drain, report)
}

impl Feed {
    /// Takes one channel out of the interleaved samples of a block.
    pub fn push<T: Copy>(&mut self, data: &[T], convert: impl Fn(T) -> f32) {
        let frames = data.len() / self.channels;
        self.report.block.store(frames as u32, Relaxed);
        // What does not fit is lost. That only happens when the output has stopped.
        let fits = frames.min(self.ring.slots());
        if let Ok(chunk) = self.ring.write_chunk_uninit(fits) {
            let samples = data.iter().skip(self.channel).step_by(self.channels);
            chunk.fill_from_iter(samples.map(|x| convert(*x)));
        }
    }
}

impl Drain {
    /// Fills a block, with silence when there is nothing to play.
    pub fn read(&mut self, out: &mut [f32]) {
        let needed = (out.len() as f64 * self.ratio).ceil() as usize + 1;
        if self.state == State::Waiting {
            let start = needed + self.reserve as usize + self.block();
            if self.ring.slots() >= start {
                self.state = State::Running;
                self.lowest = usize::MAX;
                self.watched = 0.0;
            }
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

    fn next(&mut self) -> f32 {
        if self.state == State::Waiting {
            // The end of what was heard last fades away instead of breaking off.
            self.last *= 0.98;
            return self.last;
        }
        self.phase += self.ratio;
        while self.phase >= 1.0 {
            let Ok(x) = self.ring.pop() else {
                self.run_dry();
                return self.last;
            };
            self.remember(x);
            self.phase -= 1.0;
        }
        if let State::Dropping(count) = self.state {
            self.gain -= self.fade;
            if self.gain <= 0.0 {
                self.gain = 0.0;
                let count = count.min(self.ring.slots());
                if let Ok(chunk) = self.ring.read_chunk(count) {
                    chunk.commit_all();
                }
                self.state = State::Running;
                self.lowest = usize::MAX;
                self.watched = 0.0;
            }
        } else {
            self.gain = (self.gain + self.fade).min(1.0);
        }
        self.last = self.interpolate() * self.gain;
        self.last
    }

    fn remember(&mut self, x: f32) {
        self.history[self.at] = x;
        self.history[self.at + TAPS] = x;
        self.at = (self.at + 1) % TAPS;
    }

    fn interpolate(&self) -> f32 {
        let position = self.phase * PHASES as f64;
        let index = (position as usize).min(PHASES - 1);
        let t = (position - index as f64) as f32;
        let (a, b) = (&self.kernel[index], &self.kernel[index + 1]);
        let x = &self.history[self.at..self.at + TAPS];
        let mut sum = 0.0;
        for i in 0..TAPS {
            sum += x[i] * (a[i] + (b[i] - a[i]) * t);
        }
        sum
    }

    fn run_dry(&mut self) {
        self.state = State::Waiting;
        self.gain = 0.0;
        self.phase = 0.0;
        self.history = [0.0; 2 * TAPS];
        self.ratio = self.nominal;
        // The devices need more than this one, evidently.
        let more = (self.reserve * 0.6).max(self.block() as f64 / 2.0);
        self.reserve = (self.reserve + more).min(MAX_RESERVE_SECONDS * self.rate);
        self.report.gaps.fetch_add(1, Relaxed);
    }

    /// Looks at the low point of the reserve and corrects the speed.
    fn judge(&mut self, played: usize) {
        let left = self.ring.slots();
        self.lowest = self.lowest.min(left);
        let seconds = played as f64 * self.nominal / self.rate;
        self.watched += seconds;
        let delay = (left as f64 + played as f64 * self.nominal + TAPS as f64 / 2.0) / self.rate;
        self.delay += (delay - self.delay) * (seconds / 0.5).min(1.0);
        self.report.delay.store((self.delay * 1e6) as u32, Relaxed);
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
fn kernel(width: f64) -> Box<[[f32; TAPS]; PHASES + 1]> {
    let bessel = |x: f64| {
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..30 {
            term *= (x / 2.0 / k as f64).powi(2);
            sum += term;
        }
        sum
    };
    const BETA: f64 = 6.0;
    let half = TAPS as f64 / 2.0;
    let mut kernel = Box::new([[0.0; TAPS]; PHASES + 1]);
    for (phase, row) in kernel.iter_mut().enumerate() {
        let shift = phase as f64 / PHASES as f64;
        let values: [f64; TAPS] = std::array::from_fn(|i| {
            // The newest sample is the last one in the history.
            let t = i as f64 - (half - 1.0) - shift;
            let window = bessel(BETA * (1.0 - (t / half).powi(2)).max(0.0).sqrt()) / bessel(BETA);
            let x = PI * t * width;
            let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
            sinc * window
        });
        let sum: f64 = values.iter().sum();
        *row = values.map(|v| (v / sum) as f32);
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
        let (mut feed, mut drain, report) = bridge(2, 1, from, to);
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
                feed.push(&samples, |x| x);
                n_in += 1;
            } else {
                drain.read(&mut block);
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
            // One block, half a filter and one millisecond.
            assert!(report.delay_ms() < 12.0, "{} ms", report.delay_ms());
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
            assert!(report.delay_ms() < 32.0, "{} ms", report.delay_ms());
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
