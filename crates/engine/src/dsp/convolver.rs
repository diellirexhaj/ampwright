//! Zero-latency convolution: the first partition runs directly in the time domain, the rest
//! as uniformly partitioned overlap-save FFT blocks that are ready one block ahead.

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

const BLOCK: usize = 128;

#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut lanes = [0f32; 8];
    for (x, y) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0) {
        for i in 0..8 {
            lanes[i] += x[i] * y[i];
        }
    }
    lanes.iter().sum()
}

pub struct Convolver {
    /// First `BLOCK` taps, reversed.
    head: [f32; BLOCK],
    /// Last two blocks of input; the current block starts at `BLOCK`.
    input: [f32; 2 * BLOCK],
    fill: usize,

    fft: Arc<dyn RealToComplex<f32>>,
    ifft: Arc<dyn ComplexToReal<f32>>,
    /// Spectra of the taps after the head, `BLOCK + 1` bins per partition.
    taps: Vec<Complex<f32>>,
    /// Spectra of past input blocks in a ring with the same layout.
    past: Vec<Complex<f32>>,
    newest: usize,
    partitions: usize,

    /// Tail contribution to the block that is being played now.
    tail: [f32; BLOCK],
    time: Vec<f32>,
    sum: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
}

impl Convolver {
    pub fn new(ir: &[f32]) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(2 * BLOCK);
        let ifft = planner.plan_fft_inverse(2 * BLOCK);
        let bins = BLOCK + 1;

        let mut head = [0f32; BLOCK];
        for (i, x) in ir.iter().take(BLOCK).enumerate() {
            head[BLOCK - 1 - i] = *x;
        }
        let rest = ir.get(BLOCK..).unwrap_or(&[]);
        let partitions = rest.len().div_ceil(BLOCK);
        let mut taps = vec![Complex::default(); partitions * bins];
        let mut scratch =
            vec![Complex::default(); fft.get_scratch_len().max(ifft.get_scratch_len())];
        let mut time = vec![0f32; 2 * BLOCK];
        let norm = 1.0 / (2 * BLOCK) as f32;
        for (part, spectrum) in rest.chunks(BLOCK).zip(taps.chunks_mut(bins)) {
            time.fill(0.0);
            for (t, x) in time.iter_mut().zip(part) {
                *t = x * norm;
            }
            fft.process_with_scratch(&mut time, spectrum, &mut scratch)
                .expect("buffer sizes come from the plan");
        }
        Self {
            head,
            input: [0.0; 2 * BLOCK],
            fill: 0,
            fft,
            ifft,
            past: vec![Complex::default(); taps.len()],
            taps,
            newest: 0,
            partitions,
            tail: [0.0; BLOCK],
            time,
            sum: vec![Complex::default(); bins],
            scratch,
        }
    }

    pub fn process(&mut self, buf: &mut [f64]) {
        for x in buf {
            self.input[BLOCK + self.fill] = *x as f32;
            let window = &self.input[self.fill + 1..self.fill + 1 + BLOCK];
            *x = (dot(window, &self.head) + self.tail[self.fill]) as f64;
            self.fill += 1;
            if self.fill == BLOCK {
                self.fill = 0;
                self.next_block();
            }
        }
    }

    fn next_block(&mut self) {
        if self.partitions > 0 {
            let bins = BLOCK + 1;
            self.newest = (self.newest + self.partitions - 1) % self.partitions;
            self.time.copy_from_slice(&self.input);
            // A silent stretch decays into denormals that would slow the whole tail down.
            for x in &mut self.time {
                if x.abs() < 1e-20 {
                    *x = 0.0;
                }
            }
            let slot = &mut self.past[self.newest * bins..(self.newest + 1) * bins];
            self.fft
                .process_with_scratch(&mut self.time, slot, &mut self.scratch)
                .expect("buffer sizes come from the plan");
            self.sum.fill(Complex::default());
            for p in 0..self.partitions {
                let from = (self.newest + p) % self.partitions;
                let x = &self.past[from * bins..(from + 1) * bins];
                let h = &self.taps[p * bins..(p + 1) * bins];
                for ((s, x), h) in self.sum.iter_mut().zip(x).zip(h) {
                    *s += x * h;
                }
            }
            self.sum[0].im = 0.0;
            self.sum[BLOCK].im = 0.0;
            self.ifft
                .process_with_scratch(&mut self.sum, &mut self.time, &mut self.scratch)
                .expect("buffer sizes come from the plan");
            self.tail.copy_from_slice(&self.time[BLOCK..]);
        }
        self.input.copy_within(BLOCK.., 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn direct(ir: &[f32], x: &[f64]) -> Vec<f64> {
        (0..x.len())
            .map(|n| {
                ir.iter()
                    .enumerate()
                    .take(n + 1)
                    .map(|(k, h)| *h as f64 * x[n - k])
                    .sum()
            })
            .collect()
    }

    #[test]
    fn matches_direct_convolution_for_any_block_size_and_length() {
        let noise = |n: usize, seed: u32| {
            let mut s = seed;
            (0..n)
                .map(|_| {
                    s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    s as f64 / u32::MAX as f64 - 0.5
                })
                .collect::<Vec<f64>>()
        };
        let x = noise(1500, 1);
        for ir_len in [0, 1, 127, 128, 129, 700] {
            let ir: Vec<f32> = noise(ir_len, 9).iter().map(|v| *v as f32).collect();
            let expected = direct(&ir, &x);
            for block in [1, 13, 128, 500] {
                let mut conv = Convolver::new(&ir);
                let mut out = x.clone();
                out.chunks_mut(block).for_each(|b| conv.process(b));
                for (n, (a, b)) in out.iter().zip(&expected).enumerate() {
                    assert!(
                        (a - b).abs() < 1e-4,
                        "ir {ir_len}, block {block}, sample {n}"
                    );
                }
            }
        }
    }
}
