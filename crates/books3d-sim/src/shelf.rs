//! Choosing a book from a row: the wheel, a drag or a swipe steps the selection one book at a time
//! (never faster than one per 150 ms), and the row slides after it. A drag gets dearer as it goes,
//! so a long fast drag doesn't run away with the row; a fling on release adds up to three more.

use crate::curve::{smooth_damp, within};
use crate::look::ease_out_cubic;
use std::collections::VecDeque;

/// One step per this long, at most.
pub const STEP_MIN_MS: f64 = 150.0;
/// Horizontal wheel travel per step.
pub const WHEEL_STEP: f32 = 80.0;
/// The first step of a mouse drag, and of a touch swipe.
pub const DRAG_STEP: f32 = 60.0;
pub const SWIPE_STEP: f32 = 64.0;
/// A touch decides between a swipe and a scroll after this much travel.
const AXIS_LOCK: f32 = 10.0;
/// A pause this long ends a wheel gesture.
const WHEEL_GAP_MS: f64 = 200.0;
/// The hint: out by 0.42 of a spacing and back, over 1.1 s.
const HINT_MS: f64 = 1100.0;
const HINT_REACH: f32 = 0.42;

/// What the next book of a drag costs, in pixels, at ladder level `level`: 115 px at first, rising
/// to 1200 px a book by the second, then easing to 600.
pub fn step_cost(level: f32) -> f32 {
    if level <= 1.0 {
        115.0 * (1200.0f32 / 115.0).powf(level.max(0.0))
    } else {
        1200.0 * 0.75f32.powf(level - 1.0).max(0.5)
    }
}

/// The hint's offset (spacings) `ms` into it: out with an ease-out to 32% of the time, back with an
/// ease-in-out.
pub fn hint_offset(ms: f64) -> f32 {
    let t = (ms / HINT_MS).clamp(0.0, 1.0) as f32;
    if t < 0.32 {
        HINT_REACH * ease_out_cubic(t / 0.32)
    } else {
        let u = (t - 0.32) / 0.68;
        let e = if u < 0.5 { 4.0 * u * u * u } else { 1.0 - (-2.0 * u + 2.0).powi(3) / 2.0 };
        HINT_REACH * (1.0 - e)
    }
}

#[derive(Clone, Copy, Debug)]
enum Settle {
    /// Chasing the target (while dragging).
    Damp,
    /// After a release: a quintic from the position and speed it had to the target, at rest.
    Quintic { from: f32, v0: f32, to: f32, ms: f32, duration: f32 },
    /// After a step by wheel or key: a slightly underdamped spring.
    Spring,
}

#[derive(Clone, Debug)]
struct Drag {
    x0: f32,
    y0: f32,
    x: f32,
    /// Pixels of the drag already spent on steps.
    spent: f32,
    touch: bool,
    /// Touch only: none until the axis is decided, then whether it is a sideways swipe.
    sideways: Option<bool>,
    /// Steps taken by this drag (the first is cheaper).
    steps: u32,
    samples: VecDeque<(f64, f32)>,
    speed: f32,
    peak: f32,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub count: usize,
    pub selected: usize,
    /// Where the row is, in spacings (the selected index once settled), and its speed.
    pub offset: f32,
    vel: f32,
    settle: Settle,
    last_step: f64,
    /// Steps waiting their turn (a fling's), signed.
    pending: i32,
    wheel_acc: f32,
    wheel_last: f64,
    wheel_mag: f32,
    wheel_stepped: bool,
    drag: Option<Drag>,
    level: f32,
    hint_at: Option<f64>,
    hint_dir: f32,
}

impl Row {
    pub fn new(count: usize, selected: usize) -> Self {
        let selected = selected.min(count.saturating_sub(1));
        Self {
            count,
            selected,
            offset: selected as f32,
            vel: 0.0,
            settle: Settle::Spring,
            last_step: f64::NEG_INFINITY,
            pending: 0,
            wheel_acc: 0.0,
            wheel_last: f64::NEG_INFINITY,
            wheel_mag: 0.0,
            wheel_stepped: false,
            drag: None,
            level: 0.0,
            hint_at: None,
            hint_dir: 1.0,
        }
    }

    /// The row's position to draw (spacings), with the hint's nudge.
    pub fn display(&self, now: f64) -> f32 {
        self.offset + self.hint_at.map_or(0.0, |t| self.hint_dir * hint_offset(now - t))
    }

    /// Steps the selection by `dir` (±1), unless one was taken in the last 150 ms. Returns whether
    /// the selection moved.
    pub fn step(&mut self, dir: i32, now: f64) -> bool {
        if now - self.last_step < STEP_MIN_MS || dir == 0 {
            return false;
        }
        let next = (self.selected as i64 + i64::from(dir.signum())).clamp(0, self.count as i64 - 1) as usize;
        if next == self.selected {
            return false;
        }
        self.selected = next;
        self.last_step = now;
        if self.drag.is_none() && !matches!(self.settle, Settle::Quintic { .. }) {
            self.settle = Settle::Spring;
        }
        true
    }

    /// Selects book `i` outright (a click on it).
    pub fn select(&mut self, i: usize, now: f64) {
        let i = i.min(self.count.saturating_sub(1));
        if i != self.selected {
            self.selected = i;
            self.last_step = now;
            self.pending = 0;
            self.settle = Settle::Spring;
        }
    }

    /// A wheel event's horizontal travel. Travel accumulates to a step every 80 px; once a gesture has
    /// stepped, its dying inertia (each event smaller than the last) is ignored.
    pub fn wheel(&mut self, dx: f32, now: f64) -> bool {
        if now - self.wheel_last > WHEEL_GAP_MS {
            self.wheel_acc = 0.0;
            self.wheel_stepped = false;
            self.wheel_mag = 0.0;
        }
        let mag = dx.abs();
        let tail = self.wheel_stepped && mag < 0.95 * self.wheel_mag;
        self.wheel_last = now;
        self.wheel_mag = mag;
        if tail {
            return false;
        }
        self.wheel_acc += dx;
        if self.wheel_acc.abs() >= WHEEL_STEP {
            let dir = self.wheel_acc.signum() as i32;
            self.wheel_acc = 0.0;
            if self.step(dir, now) {
                self.wheel_stepped = true;
                return true;
            }
        }
        false
    }

    /// A press on the row at `(x, y)`, `now` ms.
    pub fn press(&mut self, x: f32, y: f32, now: f64, touch: bool) {
        self.drag = Some(Drag {
            x0: x,
            y0: y,
            x,
            spent: 0.0,
            touch,
            sideways: if touch { None } else { Some(true) },
            steps: 0,
            samples: VecDeque::from([(now, x)]),
            speed: 0.0,
            peak: 0.0,
        });
        self.pending = 0;
        self.settle = Settle::Damp;
    }

    /// Whether a press holds the row, and whether it has moved it.
    pub fn held(&self) -> bool {
        self.drag.is_some()
    }

    pub fn dragged(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.steps > 0 || (d.x - d.x0).abs() >= 5.0)
    }

    /// A touch that turned out to be a vertical scroll: the row lets it go.
    pub fn scrolling(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.sideways == Some(false))
    }

    /// What the drag's next step costs.
    fn cost(&self, d: &Drag) -> f32 {
        if d.steps == 0 {
            if d.touch {
                SWIPE_STEP
            } else {
                DRAG_STEP
            }
        } else {
            step_cost(self.level)
        }
    }

    /// The press moved to `(x, y)` at `now` ms. Dragging left brings on the books to the right.
    pub fn drag(&mut self, x: f32, y: f32, now: f64) {
        let Some(mut d) = self.drag.take() else { return };
        d.x = x;
        if d.sideways.is_none() {
            let (dx, dy) = (x - d.x0, y - d.y0);
            if dx.abs().max(dy.abs()) >= AXIS_LOCK {
                d.sideways = Some(dx.abs() > dy.abs());
            }
        }
        d.samples.push_back((now, x));
        while d.samples.front().is_some_and(|(t, _)| now - t > 100.0) {
            d.samples.pop_front();
        }
        if let (Some(a), Some(b)) = (d.samples.front(), d.samples.back()) {
            let span = (b.0 - a.0) as f32;
            if span > 8.0 {
                d.speed = (b.1 - a.1).abs() / span * 1000.0;
                d.peak = d.peak.max(d.speed);
            }
        }
        if d.sideways == Some(true) {
            let travel = d.x0 - x - d.spent;
            let cost = self.cost(&d);
            if travel.abs() >= cost && self.step(travel.signum() as i32, now) {
                d.spent += travel.signum() * cost;
                d.steps += 1;
                self.level += 1.0;
            }
        }
        self.drag = Some(d);
    }

    /// The press ended at `now` ms: a fling adds up to three books, taken one per 150 ms, and the row
    /// settles on the selection.
    pub fn release(&mut self, now: f64) {
        let Some(d) = self.drag.take() else { return };
        if d.sideways == Some(true) {
            let vel = match (d.samples.front(), d.samples.back()) {
                (Some(a), Some(b)) if now - b.0 <= 80.0 && b.0 - a.0 >= 8.0 => (a.1 - b.1) / ((b.0 - a.0) as f32 / 1000.0),
                _ => 0.0,
            };
            // In books: the part step the drag is into, plus 0.15 s of the release speed at 56 px a
            // book, at most three.
            let cost = self.cost(&d);
            let mut travel = (d.x0 - d.x - d.spent) / cost;
            if vel.abs() > 250.0 {
                travel += (vel * 0.15 / 56.0).clamp(-3.0, 3.0);
            }
            let whole = travel.abs().floor();
            let part = travel.abs() - whole;
            // A partial step counts past half a book, or past a quarter for the first in the
            // drag's direction.
            let started = d.steps == 0 && travel.signum() == (d.x0 - d.x).signum();
            let extra = whole + if part > 0.5 || (started && whole == 0.0 && part > 0.25) { 1.0 } else { 0.0 };
            self.pending = (extra.min(3.0) as i32) * travel.signum() as i32;
        }
        let to = self.selected as f32 + self.pending as f32;
        self.start_quintic(within(to, 0.0, self.count as f32 - 1.0));
    }

    fn start_quintic(&mut self, to: f32) {
        let from = self.offset;
        let dist = (to - from).abs();
        let v0 = within(self.vel, -2.5 * dist, 2.5 * dist);
        let mut duration = (0.3 + 0.6 * (dist / 3.0).min(1.0)).clamp(0.16, 0.9);
        if v0 * (to - from) > 0.0 {
            duration = duration.min(2.5 * dist / v0.abs()).max(0.16);
        }
        self.settle = Settle::Quintic { from, v0, to, ms: 0.0, duration: duration * 1000.0 };
    }

    /// Nudges the row out and back, to show it moves (toward the side with more books).
    pub fn hint(&mut self, now: f64) {
        self.hint_at = Some(now);
        self.hint_dir = if self.selected + 1 < self.count { 1.0 } else { -1.0 };
    }

    /// One frame: `dt` seconds at `now` ms. Returns whether the row is still moving.
    pub fn update(&mut self, dt: f32, now: f64) -> bool {
        // A fling's steps, one per 150 ms.
        if self.pending != 0 && self.step(self.pending.signum(), now) {
            self.pending -= self.pending.signum();
        } else if self.pending != 0 && ((self.selected == 0 && self.pending < 0) || (self.selected + 1 == self.count && self.pending > 0)) {
            self.pending = 0;
        }
        // The drag's ladder comes back down unless the drag is fast.
        let speed = self.drag.as_ref().map_or(0.0, |d| d.speed);
        let peak = self.drag.as_ref().map_or(0.0, |d| d.peak);
        if peak <= 800.0 {
            let tau = 0.6 * (400.0 / speed.max(1e-3)).min(1.0);
            self.level -= self.level * (1.0 - (-dt / tau).exp());
            if self.level < 1e-3 {
                self.level = 0.0;
            }
        }
        let target = self.selected as f32;
        match self.settle {
            Settle::Damp => {
                // The row leans after the finger, up to half a book, before the step lands.
                let lean = self.drag.as_ref().map_or(0.0, |d| {
                    if d.sideways != Some(true) {
                        return 0.0;
                    }
                    let travel = d.x0 - d.x - d.spent;
                    let e = (travel.abs() / self.cost(d)).min(1.0);
                    travel.signum() * 0.5 * (1.0 - (1.0 - e) * (1.0 - e))
                });
                let before = self.offset;
                self.offset = smooth_damp(self.offset, target + lean, &mut self.vel, 0.06, dt);
                if dt > 0.0 {
                    self.vel = (self.offset - before) / dt;
                }
            }
            Settle::Quintic { from, v0, to, ms, duration } => {
                // A new step during the settle retargets it.
                let to_now = target + self.pending as f32;
                if (to_now - to).abs() > 1e-6 && self.pending == 0 {
                    self.start_quintic(target);
                    return true;
                }
                let ms = ms + dt * 1000.0;
                let s = (ms / duration).min(1.0);
                let t = duration / 1000.0;
                let (s3, s4, s5) = (s * s * s, s * s * s * s, s * s * s * s * s);
                let h0 = 1.0 - 10.0 * s3 + 15.0 * s4 - 6.0 * s5;
                let h1 = s - 6.0 * s3 + 8.0 * s4 - 3.0 * s5;
                let h5 = 10.0 * s3 - 15.0 * s4 + 6.0 * s5;
                let before = self.offset;
                self.offset = from * h0 + v0 * t * h1 + to * h5;
                if dt > 0.0 {
                    self.vel = (self.offset - before) / dt;
                }
                self.settle = Settle::Quintic { from, v0, to, ms, duration };
                if s >= 1.0 && self.pending == 0 {
                    self.offset = to;
                    self.vel = 0.0;
                    self.settle = Settle::Spring;
                }
            }
            Settle::Spring => {
                // ω = 2/0.26 at a damping ratio of 0.62, in 60 Hz substeps.
                let omega = 2.0 / 0.26;
                let n = (dt * 60.0).ceil().max(1.0);
                let h = dt / n;
                for _ in 0..n as usize {
                    let a = -omega * omega * (self.offset - target) - 2.0 * 0.62 * omega * self.vel;
                    self.vel += a * h;
                    self.offset += self.vel * h;
                }
                if (self.offset - target).abs() < 1e-4 && self.vel.abs() < 1e-3 {
                    self.offset = target;
                    self.vel = 0.0;
                }
            }
        }
        if self.hint_at.is_some_and(|t| now - t >= HINT_MS) {
            self.hint_at = None;
        }
        self.drag.is_some() || self.pending != 0 || self.hint_at.is_some() || self.offset != target || self.vel != 0.0
    }
}
