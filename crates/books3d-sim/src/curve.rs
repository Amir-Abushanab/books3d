//! The leaf shape: an analytic tangent-angle curve θ(u) across the page (u = 0 at the spine, 1 at the
//! fore-edge), integrated into points at equal arclength along an offset of its centre line. The same
//! maths poses the turning leaves, the two page blocks and the boards under them.

use glam::Vec2;

/// `smoothstep(a, b, x)`: a hard step when `a == b` (0 below `a`, else 1).
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    if a == b {
        return if x < a { 0.0 } else { 1.0 };
    }
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn smoothstep01(x: f32) -> f32 {
    smoothstep(0.0, 1.0, x)
}

pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// `x` kept within `lo…hi` (`lo ≤ hi`). Not `f32::clamp` where the bounds aren't constants: its check
/// that they are in order prints them when it fails, which brings float formatting into the web build.
pub fn within(x: f32, lo: f32, hi: f32) -> f32 {
    x.max(lo).min(hi)
}

/// `x + (target − x)·(1 − e^(−rate·dt))`.
pub fn lerp_exp(x: f32, target: f32, rate: f32, dt: f32) -> f32 {
    x + (target - x) * (1.0 - (-rate * dt).exp())
}

/// The critically damped "smooth damp" approximation; `vel` is its state. Never overshoots.
pub fn smooth_damp(x: f32, target: f32, vel: &mut f32, smooth_time: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return x;
    }
    let omega = 2.0 / smooth_time.max(1e-4);
    let a = omega * dt;
    let k = 1.0 / (1.0 + a + 0.48 * a * a + 0.235 * a * a * a);
    let delta = x - target;
    let tmp = (*vel + omega * delta) * dt;
    *vel = (*vel - omega * tmp) * k;
    let out = target + (delta + tmp) * k;
    if (target - x > 0.0) == (out > target) {
        *vel = 0.0;
        return target;
    }
    out
}

/// Relaxes the front power `g0` as `|e|` passes 0.5…0.8 (never below 1).
pub fn front_relax(e: f32, g0: f32, relax: f32) -> f32 {
    (g0 * (1.0 - clamp01(relax) * smoothstep(0.5, 0.8, e.abs()))).max(1.0)
}

/// How much of the spine hinge ("thin" profile) a side with fill `e` takes.
pub fn thin_ramp(e: f32, start: f32) -> f32 {
    smoothstep(start.min(0.99), 1.0, e.abs().min(1.0))
}

/// The shape of a sharp hinge at the spine: the profile jumps to `head` at once and reaches its full
/// value between `turn_start` and `turn_end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thin {
    pub head: f32,
    pub turn_start: f32,
    pub turn_end: f32,
}

/// Everything θ(u) depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    /// Total sweep at amplitude 1 (radians).
    pub sweep: f32,
    /// Front power ("curl weight"), at least 0.2.
    pub g: f32,
    /// End reverse and its power.
    pub r: f32,
    pub q: f32,
    /// Blend toward the hinge profile, 0…1.
    pub thin: f32,
    pub shape: Thin,
    /// Base angle and amplitude.
    pub base: f32,
    pub amp: f32,
    /// Free-end flop: amount and direction.
    pub flop: f32,
    pub flop_dir: f32,
    /// Tip flop from `tip_u0` to the fore-edge.
    pub tip: f32,
    pub tip_u0: f32,
    pub tip_pow: f32,
    /// Lift near the spine over `lift_span`.
    pub lift: f32,
    pub lift_span: f32,
}

impl Curve {
    /// A flat curve at `base` with the given profile settings and amplitude.
    pub fn new(sweep: f32, g: f32, r: f32, q: f32, thin: f32, shape: Thin, amp: f32) -> Self {
        Self {
            sweep,
            g: g.max(0.2),
            r: r.max(0.0),
            q: q.max(0.2),
            thin: clamp01(thin),
            shape,
            base: 0.0,
            amp,
            flop: 0.0,
            flop_dir: 0.0,
            tip: 0.0,
            tip_u0: 0.5,
            tip_pow: 1.0,
            lift: 0.0,
            lift_span: 0.2,
        }
    }

    /// `1 − (1−u)^g − r·u^q`, blended toward the hinge profile by `thin`.
    pub fn profile(&self, u: f32) -> f32 {
        let mut p = 1.0 - (1.0 - u).max(0.0).powf(self.g) - self.r * u.max(0.0).powf(self.q);
        if self.thin > 0.0 {
            let s = &self.shape;
            let hinge = s.head + (1.0 - self.r - s.head) * smoothstep(s.turn_start, s.turn_end, u);
            p += (hinge - p) * self.thin;
        }
        p
    }

    /// The tangent angle at `u`.
    pub fn theta(&self, u: f32) -> f32 {
        let mut t = self.base + self.amp * self.sweep * self.profile(u) + self.flop_dir * self.flop * u * u;
        if self.tip != 0.0 {
            t += self.tip * smoothstep(self.tip_u0, 1.0, u).powf(self.tip_pow);
        }
        if self.lift != 0.0 {
            t += self.lift * smoothstep(0.0, self.lift_span.max(0.01), u);
        }
        t
    }
}

/// Samples along the centre line.
const SAMPLES: usize = 192;

/// Integrates `theta` (over u in 0…1) into `out.len()` points at equal arclength along the curve's
/// offset by `c0` along its left normal, length `length`. The offset is scaled down where the curve
/// bends so tightly that the offset curve would fold back on itself; past the offset curve's end the
/// points continue straight on.
pub fn integrate(theta: impl Fn(f32) -> f32, length: f32, c0: f32, out: &mut [Vec2]) {
    let h = length / SAMPLES as f32;
    let th: [f32; SAMPLES + 1] = std::array::from_fn(|k| theta(k as f32 / SAMPLES as f32));
    let mut g = 0.0f32;
    for k in 1..=SAMPLES {
        g = g.max(c0 * (th[k] - th[k - 1]) / h);
    }
    let c = if g > 0.9 { 0.9 * c0 / g } else { c0 };
    let mut q = [Vec2::ZERO; SAMPLES + 1];
    let mut s = [0.0f32; SAMPLES + 1];
    let mut p = Vec2::ZERO;
    for k in 0..=SAMPLES {
        if k > 0 {
            let m = theta((k as f32 - 0.5) / SAMPLES as f32);
            p += h * Vec2::new(m.cos(), m.sin());
        }
        q[k] = p + c * Vec2::new(-th[k].sin(), th[k].cos());
        s[k] = k as f32 * h - c * (th[k] - th[0]);
    }
    let n = out.len();
    let mut k = 0;
    for (j, o) in out.iter_mut().enumerate() {
        let sj = if n > 1 { length * j as f32 / (n - 1) as f32 } else { 0.0 };
        if sj >= s[SAMPLES] {
            *o = q[SAMPLES] + (sj - s[SAMPLES]) * Vec2::new(th[SAMPLES].cos(), th[SAMPLES].sin());
            continue;
        }
        while k + 1 < SAMPLES && s[k + 1] <= sj {
            k += 1;
        }
        let span = s[k + 1] - s[k];
        let t = if span > 1e-9 { ((sj - s[k]) / span).clamp(0.0, 1.0) } else { 0.0 };
        *o = q[k].lerp(q[k + 1], t);
    }
}
