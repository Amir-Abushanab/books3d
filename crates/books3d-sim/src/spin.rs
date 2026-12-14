//! The closed book in the hand: drag it to turn it (yaw across, pitch up and down), let go and it
//! carries on with the pointer's speed, slowing by 5% a frame; turned past upside down, it rights
//! itself after a while. Its boards flap open with the speed it turns at: a critically damped
//! follow of a target set by the smoothed angular velocity, opening one way only.

use crate::curve::lerp_exp;
use glam::Vec2;
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

/// Radians per pixel of drag (a mouse takes three quarters of it).
const SENSITIVITY: f32 = 0.011_25;
const MOUSE_SHARE: f32 = 0.75;
/// The fling's speed limit (radians per 60 Hz frame) and its decay per frame.
const MAX_MOMENTUM: f32 = 0.42;
const MOMENTUM_DECAY: f32 = 0.95;
/// Movement that makes a press a drag (mouse), or starts a touch spin.
pub const DRAG_SLOP: f32 = 5.0;
const TOUCH_SLOP: f32 = 10.0;
/// The release velocity looks back this far, and ignores a pointer that stopped before letting go.
const VELOCITY_WINDOW_MS: f64 = 100.0;
const VELOCITY_STALE_MS: f64 = 80.0;
const VELOCITY_MIN_SPAN_MS: f64 = 8.0;
/// Righting itself: after 2 s (touch 0.6 s), over 5 s (touch 2.5 s).
const RETURN_AFTER: [f32; 2] = [2.0, 0.6];
const RETURN_OVER: [f32; 2] = [5.0, 2.5];
/// The flaps: gain on the smoothed angular velocity, target cap, hard limit, stiffness.
const FLAP_GAIN: f32 = 0.037 * 1.6;
const FLAP_CAP: f32 = 0.35 * 80.0 * PI / 180.0;
const FLAP_MAX: f32 = 80.0 * PI / 180.0;
const FLAP_OMEGA: f32 = 40.0;
/// The back board flaps 1.5× as far, the other way.
const BACK_FLAP: f32 = 1.5;

/// The shortest signed turn from `a` to `b`.
pub fn shortest(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy, Debug)]
struct Grab {
    x0: f32,
    y0: f32,
    pitch0: f32,
    yaw0: f32,
    /// −1 while upside down: dragging right still turns the book right.
    flip: f32,
    touch: bool,
    /// A touch spin starts once the finger has moved sideways enough.
    spinning: bool,
}

/// One flap: its root angle and speed.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Flap {
    pub(crate) value: f32,
    vel: f32,
}

impl Flap {
    /// The exact step of a critically damped spring toward `target` over `dt`.
    pub(crate) fn step(&mut self, target: f32, dt: f32, active: bool) {
        let x = self.value - target;
        let n = self.vel + FLAP_OMEGA * x;
        let e = (-FLAP_OMEGA * dt).exp();
        self.value = target + (x + n * dt) * e;
        self.vel = (self.vel - FLAP_OMEGA * n * dt) * e;
        if self.value <= 0.0 || (!active && self.value < 1e-4) {
            self.value = 0.0;
            self.vel = self.vel.max(0.0);
        } else if self.value >= FLAP_MAX {
            self.value = FLAP_MAX;
            self.vel = self.vel.min(0.0);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Spin {
    /// The book's turn in the hand: pitch (about the horizontal) and yaw (about the vertical).
    pub pitch: f32,
    pub yaw: f32,
    /// Radians per 60 Hz frame, pitch and yaw.
    momentum: Vec2,
    grab: Option<Grab>,
    samples: VecDeque<(f64, Vec2)>,
    /// When the press ended (ms), and whether by touch: the return to upright counts from it.
    released: Option<(f64, bool)>,
    returning: Option<f64>,
    prev: Vec2,
    /// A turn asked for (`spin`): from and to (pitch, yaw), its length (s), and when it started (ms,
    /// set by the first step after it was asked).
    tween: Option<(Vec2, Vec2, f32, Option<f64>)>,
    /// Smoothed angular velocity (rad/s): pitch, yaw.
    omega: Vec2,
    flaps: [Flap; 2],
    /// How much of a fling's flap a turn asked for keeps away (0: all of it, as a fling); a press
    /// gives the boards back their whole flap.
    calm: f32,
}

impl Spin {
    /// Whether a press holds the book.
    pub fn held(&self) -> bool {
        self.grab.is_some()
    }

    /// Whether the press has become a spin (moved past the slop).
    pub fn spinning(&self) -> bool {
        self.grab.is_some_and(|g| g.spinning)
    }

    /// The flaps' root angles: front, back.
    pub fn flaps(&self) -> [f32; 2] {
        [self.flaps[0].value, self.flaps[1].value]
    }

    /// Turns it round `turns` whole times about the vertical (positive: the fore-edge comes toward the
    /// eye first) over `secs`, easing in and out, landing upright and facing forward; the boards flap
    /// with it, `flap` (0 to 1) as far as a fling at that speed would open them. A press takes it from
    /// wherever it has got to.
    pub fn spin(&mut self, turns: f32, secs: f32, flap: f32) {
        self.calm = 1.0 - if flap.is_finite() { flap.clamp(0.0, 1.0) } else { 1.0 };
        let from = Vec2::new(self.pitch, self.yaw);
        let to = Vec2::new((self.pitch / TAU).round() * TAU, (self.yaw / TAU).round() * TAU + turns.round() * TAU);
        self.momentum = Vec2::ZERO;
        self.released = None;
        self.returning = None;
        self.tween = (secs > 0.0).then_some((from, to, secs, None));
        if self.tween.is_none() {
            (self.pitch, self.yaw) = (to.x, to.y);
        }
    }

    /// Whether a turn asked for is on its way.
    pub fn turning(&self) -> bool {
        self.tween.is_some()
    }

    /// A press at `(x, y)` (CSS pixels), `t` ms; `touch` for a finger.
    pub fn press(&mut self, x: f32, y: f32, t: f64, touch: bool) {
        self.tween = None;
        self.calm = 0.0;
        let p = self.pitch.abs().rem_euclid(TAU);
        let flip = if p > 0.5 * PI && p < 1.5 * PI { -1.0 } else { 1.0 };
        self.grab = Some(Grab { x0: x, y0: y, pitch0: self.pitch, yaw0: self.yaw, flip, touch, spinning: false });
        self.momentum = Vec2::ZERO;
        self.returning = None;
        self.released = None;
        self.samples.clear();
        self.samples.push_back((t, Vec2::new(x, y)));
    }

    /// The press moved to `(x, y)` at `t` ms.
    pub fn drag(&mut self, x: f32, y: f32, t: f64) {
        let Some(g) = &mut self.grab else { return };
        let (dx, dy) = (x - g.x0, y - g.y0);
        if !g.spinning {
            g.spinning = if g.touch { dx.abs() >= TOUCH_SLOP && dy.abs() <= 0.25 * dx.abs() } else { dx.hypot(dy) >= DRAG_SLOP };
        }
        if g.spinning {
            let s = if g.touch { SENSITIVITY } else { SENSITIVITY * MOUSE_SHARE };
            if !g.touch {
                self.pitch = g.pitch0 + dy * s;
            }
            self.yaw = g.yaw0 + dx * s * g.flip;
        }
        self.samples.push_back((t, Vec2::new(x, y)));
        while self.samples.front().is_some_and(|(s, _)| t - s > VELOCITY_WINDOW_MS) {
            self.samples.pop_front();
        }
    }

    /// The press ended at `t` ms: the book carries on with the pointer's speed.
    pub fn release(&mut self, t: f64) {
        let Some(g) = self.grab.take() else { return };
        if !g.spinning {
            return;
        }
        let v = self.velocity(t);
        let s = if g.touch { SENSITIVITY } else { SENSITIVITY * MOUSE_SHARE };
        let m = Vec2::new(if g.touch { 0.0 } else { v.y * s / 60.0 }, v.x * s * g.flip / 60.0);
        self.momentum = if m.length() > MAX_MOMENTUM { m.normalize() * MAX_MOMENTUM } else { m };
        if self.momentum.length() <= 0.001 {
            self.momentum = Vec2::ZERO;
        }
        // Righting itself is armed only for a book left upside down (a mouse), or tilted at all (touch).
        self.released = self.needs_return(g.touch).then_some((t, g.touch));
    }

    /// Pixels per second over the last 100 ms of the press (0 if it had stopped).
    fn velocity(&self, t: f64) -> Vec2 {
        let (Some(first), Some(last)) = (self.samples.front(), self.samples.back()) else { return Vec2::ZERO };
        let span = last.0 - first.0;
        if t - last.0 > VELOCITY_STALE_MS || span < VELOCITY_MIN_SPAN_MS {
            return Vec2::ZERO;
        }
        (last.1 - first.1) / (span as f32 / 1000.0)
    }

    /// Seconds until the book starts righting itself on its own, if it will.
    pub fn wakes_in(&self, now: f64) -> Option<f64> {
        let (at, touch) = self.released?;
        if self.returning.is_some() {
            return None;
        }
        Some((at + f64::from(RETURN_AFTER[usize::from(touch)]) * 1000.0 - now).max(0.0) / 1000.0)
    }

    fn needs_return(&self, touch: bool) -> bool {
        let off = shortest(self.pitch, 0.0).abs();
        if touch {
            off > 0.01
        } else {
            off > 0.5 * PI
        }
    }

    /// One frame: `dt` seconds (`fdt = 60·dt`), `now` ms. Returns whether anything moved.
    pub fn step(&mut self, dt: f32, fdt: f32, now: f64) -> bool {
        let held = self.grab.is_some();
        if let Some((from, to, secs, start)) = &mut self.tween {
            let at = *start.get_or_insert(now);
            let e = (((now - at) / 1000.0) as f32 / *secs).clamp(0.0, 1.0);
            // Off gently, home gently (a cubic in and out).
            let k = if e < 0.5 { 4.0 * e * e * e } else { 1.0 - 0.5 * (2.0 - 2.0 * e).powi(3) };
            let r = *from + (*to - *from) * k;
            (self.pitch, self.yaw) = (r.x, r.y);
            if e >= 1.0 {
                self.tween = None;
            }
        }
        if !held && self.momentum != Vec2::ZERO {
            self.pitch += self.momentum.x * fdt;
            self.yaw += self.momentum.y * fdt;
            self.momentum *= MOMENTUM_DECAY.powf(fdt);
            if self.momentum.x.abs() + self.momentum.y.abs() <= 0.001 {
                self.momentum = Vec2::ZERO;
            }
        }
        // Righting itself after a while, if it was left upside down.
        if let Some((at, touch)) = self.released {
            if held {
                self.released = None;
                self.returning = None;
            } else if self.momentum == Vec2::ZERO {
                let i = usize::from(touch);
                let start = at + f64::from(RETURN_AFTER[i]) * 1000.0;
                if now >= start {
                    let e = (((now - start) / 1000.0) as f32 / RETURN_OVER[i]).min(1.0);
                    self.returning = Some(start);
                    let k = 1.0 - (1.0 - e.powi(5)).powf(fdt);
                    self.pitch += shortest(self.pitch, 0.0) * k;
                    if e >= 1.0 || shortest(self.pitch, 0.0).abs() < 1e-4 {
                        self.pitch = (self.pitch / TAU).round() * TAU;
                        self.released = None;
                        self.returning = None;
                    }
                }
            }
        }
        // The flaps follow the smoothed angular velocity.
        let r = Vec2::new(self.pitch, self.yaw);
        let w = if dt > 0.0 { Vec2::new(shortest(self.prev.x, r.x), shortest(self.prev.y, r.y)) / dt } else { Vec2::ZERO };
        self.prev = r;
        let dt = dt.min(0.1);
        self.omega = Vec2::new(lerp_exp(self.omega.x, w.x, 11.0, dt), lerp_exp(self.omega.y, w.y, 11.0, dt));
        if !self.spinning() && self.omega.length() < 0.042 {
            self.omega = Vec2::ZERO;
        }
        let active = self.spinning() || self.tween.is_some() || self.momentum.length() > 0.001 || self.omega.length() > 0.028;
        let l = 0.5 * (self.omega.x + self.omega.y) * (1.0 - self.calm);
        let targets = if active { [(FLAP_GAIN * l).clamp(-FLAP_CAP, FLAP_CAP), (FLAP_GAIN * -l * BACK_FLAP).clamp(-FLAP_CAP, FLAP_CAP)] } else { [0.0; 2] };
        for (f, t) in self.flaps.iter_mut().zip(targets) {
            f.step(t, dt, active);
        }
        held || active || self.returning.is_some() || self.flaps.iter().any(|f| f.value > 0.0 || f.vel.abs() > 1e-4)
    }

    /// Back to facing forward, at once (the book was opened or put back).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The flap, for the tests.
#[cfg(test)]
pub(crate) struct TestFlap(pub(crate) Flap);
