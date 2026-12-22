//! Saturating curves with first-order antiderivative anti-aliasing (ADAA).
//!
//! Instead of `f(x)` each step returns the mean of `f` between the previous and the current
//! input, `(F(x1) - F(x0)) / (x1 - x0)`. That removes most of the energy that would fold
//! back from around the (already oversampled) sample rate.

/// Smooth, tube-like saturation `x / sqrt(1 + (x/limit)²)` with separate limits for the two
/// half waves. Both halves have slope 1 and no curvature at zero, so they join smoothly.
#[derive(Clone, Copy, Debug)]
pub struct SoftClip {
    x0: f64,
    /// The root that belongs to `x0`.
    r0: f64,
}

impl Default for SoftClip {
    fn default() -> Self {
        Self { x0: 0.0, r0: 1.0 }
    }
}

impl SoftClip {
    #[inline]
    pub fn curve(x: f64, pos: f64, neg: f64) -> f64 {
        let limit = if x >= 0.0 { pos } else { neg };
        let u = x / limit;
        x / (1.0 + u * u).sqrt()
    }

    /// `pos` and `neg` are the (positive) limits of the two half waves and may move slowly.
    #[inline]
    pub fn tick(&mut self, x1: f64, pos: f64, neg: f64) -> f64 {
        let x0 = std::mem::replace(&mut self.x0, x1);
        let u = x1 / if x1 >= 0.0 { pos } else { neg };
        let r1 = (1.0 + u * u).sqrt();
        let r0 = std::mem::replace(&mut self.r0, r1);
        if (x0 >= 0.0) == (x1 >= 0.0) {
            // (F1 - F0) / (x1 - x0) with F = limit² sqrt(1 + (x/limit)²) simplifies to a form
            // without any subtraction of nearly equal numbers.
            (x0 + x1) / (r0 + r1)
        } else {
            // Signs differ, so |x1 - x0| = |x1| + |x0| and the division is safe.
            (x1 * x1 / (r1 + 1.0) - x0 * x0 / (r0 + 1.0)) / (x1 - x0)
        }
    }
}

/// Linear up to a knee, then a parabola into a flat limit. `knee` near 0 behaves like diodes
/// to ground or a rail; near 1 it is a gentle curve.
#[derive(Clone, Copy, Debug, Default)]
pub struct KneeClip {
    x0: f64,
}

impl KneeClip {
    #[inline]
    pub fn curve(x: f64, pos: f64, neg: f64, knee: f64) -> f64 {
        let (u, limit, sign) = if x >= 0.0 {
            (x, pos, 1.0)
        } else {
            (-x, neg, -1.0)
        };
        let start = limit * (1.0 - knee);
        let y = if u <= start {
            u
        } else if u < limit * (1.0 + knee) {
            u - (u - start) * (u - start) / (4.0 * knee * limit)
        } else {
            limit
        };
        sign * y
    }

    /// Antiderivative of [`Self::curve`]; even in the sense that both half waves count up.
    #[inline]
    fn integral(x: f64, pos: f64, neg: f64, knee: f64) -> f64 {
        let (u, limit) = if x >= 0.0 { (x, pos) } else { (-x, neg) };
        let start = limit * (1.0 - knee);
        let end = limit * (1.0 + knee);
        let in_knee = |u: f64| 0.5 * u * u - (u - start).powi(3) / (12.0 * knee * limit);
        if u <= start {
            0.5 * u * u
        } else if u < end {
            in_knee(u)
        } else {
            in_knee(end) + limit * (u - end)
        }
    }

    #[inline]
    pub fn tick(&mut self, x1: f64, pos: f64, neg: f64, knee: f64) -> f64 {
        let x0 = std::mem::replace(&mut self.x0, x1);
        let dx = x1 - x0;
        if dx.abs() < 1e-6 * pos.max(neg) {
            return Self::curve(0.5 * (x0 + x1), pos, neg, knee);
        }
        let mean = (Self::integral(x1, pos, neg, knee) - Self::integral(x0, pos, neg, knee)) / dx;
        // Rounding on very large inputs can push the quotient a hair over the limit.
        mean.clamp(-neg, pos)
    }
}

/// Full-wave rectifier, the heart of an octave-up fuzz.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rectifier {
    x0: f64,
}

impl Rectifier {
    #[inline]
    pub fn tick(&mut self, x1: f64) -> f64 {
        let x0 = std::mem::replace(&mut self.x0, x1);
        if (x0 >= 0.0) == (x1 >= 0.0) {
            0.5 * (x0.abs() + x1.abs())
        } else {
            0.5 * (x1 * x1.abs() - x0 * x0.abs()) / (x1 - x0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_signals_follow_the_plain_curve() {
        let mut soft = SoftClip::default();
        let mut knee = KneeClip::default();
        let mut rect = Rectifier::default();
        let mut prev = 0.0;
        for n in 0..200_000 {
            let x = 5.0 * (n as f64 * 1e-4).sin();
            let mid = 0.5 * (x + prev);
            let s = soft.tick(x, 1.0, 0.6);
            let k = knee.tick(x, 0.8, 1.2, 0.3);
            let r = rect.tick(x);
            assert!((s - SoftClip::curve(mid, 1.0, 0.6)).abs() < 1e-5);
            assert!((k - KneeClip::curve(mid, 0.8, 1.2, 0.3)).abs() < 1e-5);
            assert!((r - mid.abs()).abs() < 1e-3);
            prev = x;
        }
    }

    #[test]
    fn output_never_exceeds_the_limits() {
        let mut soft = SoftClip::default();
        let mut knee = KneeClip::default();
        let mut x = 0.1f64;
        for n in 0..10_000 {
            // Chaotic, huge jumps between half waves.
            x = (x * 3.9 * (1.0 - x)).clamp(0.0, 1.0);
            let input = (x - 0.5) * 10f64.powi(n % 12);
            let s = soft.tick(input, 1.0, 0.5);
            let k = knee.tick(input, 1.0, 0.5, 0.05);
            assert!((-0.5..=1.0).contains(&s), "soft {s} from {input}");
            assert!((-0.5..=1.0).contains(&k), "knee {k} from {input}");
        }
    }

    #[test]
    fn repeated_input_is_safe() {
        let mut soft = SoftClip::default();
        let mut knee = KneeClip::default();
        for x in [0.0, 0.0, 0.7, 0.7, 0.7, -3.0, -3.0, 0.0] {
            assert!(soft.tick(x, 1.0, 1.0).is_finite());
            assert!(knee.tick(x, 1.0, 1.0, 0.1).is_finite());
        }
    }
}
