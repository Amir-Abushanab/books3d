//! A shelf: books standing spine-out in one row, packed by their own widths, with the selected book
//! turned face-out in its place, a little in front of the others, the row parted around it by the
//! cover's extra width. Every motion is critically damped: the row follows its target with a smooth
//! follow, glides on a quintic after a release or a click, and springs only where an end of the row
//! holds it (its ends stay on screen). A mouse or touch drag moves the row one to one under the hand,
//! taking the next book at 0.55 of the way to it; a sideways wheel gesture climbs a ladder that gets
//! dearer while it is fast. The face-out turn is shared between neighbours as the row moves, so one
//! book turns out as the other turns in.

use crate::curve::{clamp01, smooth_damp, smoothstep01, within};
use std::collections::VecDeque;

/// One step per this long, at most (keys and clicks; a drag or a gesture takes its books at once).
pub const STEP_MIN_MS: f64 = 150.0;
/// Between neighbouring spines (world units).
pub const GAP: f32 = 0.9375;
/// The room a face-out book takes in the row (world units): its neighbours part to leave it.
pub const FACE_WIDTH: f32 = 15.129;
/// The row's plane, how far the face-out book stands in front of it and the others behind it.
pub const ROW_Z: f32 = -51.75;
pub const FACE_Z: f32 = 8.0;
pub const BACK_Z: f32 = 2.0;
/// The seat the books stand on: their middles this high (world).
pub const ROW_Y: f32 = -1.16;
/// A hovered spine comes this far toward the camera, eased at 10/s.
pub const POP: f32 = 3.78;
const POP_RATE: f32 = 10.0;
/// The row's ends stay inside the view by one end spine and this much more.
const EDGE_EXTRA: f32 = 2.0;
/// A drag takes the next book at this share of the way to it.
const COMMIT: f32 = 0.55;
/// A book costs a drag at least this many pixels.
const MIN_BOOK_PX: f32 = 56.0;
/// A touch decides between a sideways drag and a scroll after this much travel.
const AXIS_LOCK: f32 = 8.0;
/// A wheel gesture ends this long after its last event.
const WHEEL_END_MS: f64 = 150.0;
/// The hint: out by 0.42 of the way to a neighbour and back, over 1.1 s.
const HINT_MS: f64 = 1100.0;
const HINT_REACH: f32 = 0.42;
/// Key steps waiting their turn, at most.
const QUEUE: i32 = 3;
/// The pointer's tilt of the books: yaw and pitch (radians at the view's edge), a quarter of the
/// single book's, eased at 4/s.
const TILT: [f32; 2] = [0.16 * 0.25, -0.1 * 0.25];
const TILT_RATE: f32 = 4.0;
/// Opening, the selected book first comes forward out of the row (z −43.75 to −39.5) over 0.65 s,
/// eased in and out; shut, it stays forward 1.88 s before it steps back (a book that never got as far
/// as opening, or that is no longer selected, steps back at once).
pub const LEAD: f32 = 4.25;
const LEAD_S: f32 = 0.65;
const LEAD_HOLD_S: f32 = 1.88;

/// What the `k`-th book of one wheel gesture costs, in pixels, at ladder level `level`: 115 px at
/// first, rising to 1200 px a book by the second, then easing to 600.
pub fn step_cost(level: f32) -> f32 {
    if level <= 1.0 {
        115.0 * (1200.0f32 / 115.0).powf(level.max(0.0))
    } else {
        1200.0 * 0.75f32.powf(level - 1.0).max(0.5)
    }
}

/// Where the row stands `e` of the way through a wheel step's cost (0…1), as a share of the way to the
/// next book: half way with an ease-out, the rest after 70%.
pub fn wheel_ease(e: f32) -> f32 {
    let e = clamp01(e);
    let late = ((e - 0.7) / 0.3).max(0.0);
    0.5 * (1.0 - (1.0 - e) * (1.0 - e)) + 0.5 * late * late
}

/// The hint's reach (a share of the way to the neighbour) `ms` into it: out with an ease-out to 32%
/// of the time, back with an ease-in-out.
pub fn hint_offset(ms: f64) -> f32 {
    let t = (ms / HINT_MS).clamp(0.0, 1.0) as f32;
    if t < 0.32 {
        let u = 1.0 - t / 0.32;
        HINT_REACH * (1.0 - u * u * u)
    } else {
        let u = (t - 0.32) / 0.68;
        let e = if u < 0.5 { 4.0 * u * u * u } else { 1.0 - (-2.0 * u + 2.0).powi(3) / 2.0 };
        HINT_REACH * (1.0 - e)
    }
}

/// Quadratic in, then out.
fn ease_in_out_quad(t: f32) -> f32 {
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - 2.0 * (1.0 - t) * (1.0 - t)
    }
}

/// One book's place in the row: its middle across (x) and in depth (z, world), and how far it has
/// turned face-out (0 spine to the camera … 1 front board to the camera, a share of the quarter turn).
/// A scene that poses the books its own way reads the rest: how far the book has come forward to
/// open (eased, 0 … 1), how far a hovered spine has come out (0 … 1), and its raw share of the
/// face-out turn (`turn` is this eased).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shelved {
    pub x: f32,
    pub z: f32,
    pub turn: f32,
    pub lead: f32,
    pub pop: f32,
    pub share: f32,
}

/// After a release or a click: from where the row was, at the speed it had, to the target, at rest.
#[derive(Clone, Copy, Debug)]
struct Glide {
    target: f32,
    e0: f32,
    m0: f32,
    elapsed: f32,
    duration: f32,
}

#[derive(Clone, Debug)]
struct Drag {
    x0: f32,
    y0: f32,
    x: f32,
    /// Touch only: none until the axis is decided, then whether it is sideways.
    sideways: Option<bool>,
    /// Books taken by this drag.
    steps: u32,
    samples: VecDeque<(f64, f32)>,
}

#[derive(Clone, Copy, Debug)]
struct Wheel {
    /// Pixels into the current book (positive brings on the books to the right).
    acc: f32,
    level: f32,
    /// Books this gesture has taken (signed).
    taken: i32,
    last: f64,
    mag: f32,
    speed: f32,
    peak: f32,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub count: usize,
    pub selected: usize,
    widths: Vec<f32>,
    /// The room each takes face-out, where it isn't `FACE_WIDTH` (a book of another shape): see `face`.
    faces: Vec<f32>,
    /// Each spine's middle, packed from the first (the row unparted, world).
    slot_x: Vec<f32>,
    /// Where the row is (the packed row's origin, world x), and its speed.
    pub offset: f32,
    vel: f32,
    /// How far each book is turned face-out (they share 1), and their speeds.
    yaws: Vec<f32>,
    yaw_vel: Vec<f32>,
    /// How far each spine has come forward for the hover, and the one hovered.
    pops: Vec<f32>,
    hovered: Option<usize>,
    tilt: [f32; 2],
    tilt_to: [f32; 2],
    /// The hand's (or the gesture's) pull on the row (world x, added to its target).
    nudge: f32,
    glide: Option<Glide>,
    last_step: f64,
    queue: i32,
    drag: Option<Drag>,
    wheel: Option<Wheel>,
    /// A wheel's dying inertia, cut: the size of its last event (0: none), and when.
    tail: f32,
    tail_at: f64,
    hint_at: Option<f64>,
    hint_dir: i32,
    /// While the selected book is open its ends don't hold the row: the book stands in the middle of
    /// the view. And whether the row is easing there (or back) with no spring.
    free: bool,
    recentre: bool,
    /// How far each book has come forward to open (a linear clock, 0 … 1), and the time since the
    /// selected one shut (s).
    leads: Vec<f32>,
    shut: f32,
    /// Seconds the selected book takes to come forward to open (`with_lead_s`).
    lead_s: f32,
    /// Whether the row's ends hold it inside the view (`with_ends`).
    ends: bool,
    /// The view at the row's plane: half its width and its middle (world), and CSS pixels a world unit.
    half: f32,
    centre: f32,
    px: f32,
}

impl Row {
    /// A row of books `widths` wide (world units, left to right), `selected` face-out.
    pub fn new(widths: Vec<f32>, selected: usize) -> Self {
        let count = widths.len();
        let selected = selected.min(count.saturating_sub(1));
        let mut slot_x = Vec::with_capacity(count);
        let mut x = 0.0;
        for (i, w) in widths.iter().enumerate() {
            if i > 0 {
                x += 0.5 * (widths[i - 1] + w) + GAP;
            }
            slot_x.push(x);
        }
        let yaws = (0..count).map(|i| f32::from(u8::from(i == selected))).collect();
        Self {
            count,
            selected,
            offset: -slot_x.get(selected).copied().unwrap_or(0.0),
            faces: Vec::new(),
            widths,
            slot_x,
            vel: 0.0,
            yaws,
            yaw_vel: vec![0.0; count],
            pops: vec![0.0; count],
            hovered: None,
            tilt: [0.0; 2],
            tilt_to: [0.0; 2],
            nudge: 0.0,
            glide: None,
            last_step: f64::NEG_INFINITY,
            queue: 0,
            drag: None,
            wheel: None,
            tail: 0.0,
            tail_at: f64::NEG_INFINITY,
            hint_at: None,
            hint_dir: 1,
            free: false,
            recentre: false,
            leads: vec![0.0; count],
            shut: 0.0,
            lead_s: LEAD_S,
            ends: true,
            half: 0.0,
            centre: 0.0,
            px: 1.0,
        }
    }

    /// The room each book takes face-out, where they aren't all the reference's (`FACE_WIDTH`).
    pub fn with_faces(mut self, faces: Vec<f32>) -> Self {
        if faces.len() == self.count {
            self.faces = faces;
        }
        self
    }

    /// The books' places along the track, where they aren't packed by their widths (world units, one
    /// for each book, increasing): a scene that lays its books out otherwise steps along these.
    pub fn with_slots(mut self, slots: Vec<f32>) -> Self {
        if slots.len() == self.count {
            self.offset = -slots.get(self.selected).copied().unwrap_or(0.0);
            self.slot_x = slots;
        }
        self
    }

    /// Without its ends holding it (`false`): the selected book always heads for the middle of the view.
    pub fn with_ends(mut self, ends: bool) -> Self {
        self.ends = ends;
        self
    }

    /// The selected book comes forward to open over this many seconds (0.65 by default).
    pub fn with_lead_s(mut self, s: f32) -> Self {
        self.lead_s = s.max(1e-3);
        self
    }

    /// The room book `i` takes face-out.
    fn face(&self, i: usize) -> f32 {
        self.faces.get(i).copied().unwrap_or(FACE_WIDTH)
    }

    /// The view at the row's plane: half its width and its middle (world x), and CSS pixels per world
    /// unit there. The first time, the row starts where it would come to rest.
    pub fn view(&mut self, half: f32, centre: f32, px: f32) {
        let first = self.half <= 0.0;
        self.half = half.max(0.0);
        self.centre = centre;
        self.px = px.max(1e-3);
        if first {
            self.offset = self.target().0;
            self.vel = 0.0;
        }
    }

    /// World units from the selected book to its neighbour on side `dir` (±1); past an end, to the
    /// other one.
    fn gap(&self, dir: i32) -> f32 {
        let i = self.selected;
        let j = i as i64 + i64::from(dir);
        let k = if j >= 0 && (j as usize) < self.count { j as usize } else { (i as i64 - i64::from(dir)).clamp(0, self.count as i64 - 1) as usize };
        let d = (self.slot_x[k] - self.slot_x[i]).abs();
        if d > 0.0 {
            d
        } else {
            self.widths[i] + GAP
        }
    }

    /// The fractional book at packed position `x`.
    fn index_at(&self, x: f32) -> f32 {
        let n = self.count;
        if n < 2 || x <= self.slot_x[0] {
            return 0.0;
        }
        for i in 0..n - 1 {
            if x <= self.slot_x[i + 1] {
                return i as f32 + (x - self.slot_x[i]) / (self.slot_x[i + 1] - self.slot_x[i]).max(1e-6);
            }
        }
        (n - 1) as f32
    }

    /// What the hint pulls the row by now (world).
    fn hint_pull(&self, now: f64) -> f32 {
        self.hint_at.map_or(0.0, |t| -(self.hint_dir as f32) * self.gap(self.hint_dir) * hint_offset(now - t))
    }

    /// Where the row is heading with the hand's pull, and whether an end of the row holds it: its ends
    /// (the selected book counting its face-out width) stay inside the view by one end spine and two
    /// units more, and a row narrower than that stands in the middle.
    fn target_at(&self, pull: f32) -> (f32, bool) {
        let n = self.count;
        if n == 0 {
            return (0.0, false);
        }
        let to = self.selected;
        let m = self.centre - self.slot_x[to] + pull;
        if self.half <= 0.0 || self.free || !self.ends {
            return (m, false);
        }
        let part = 0.5 * (self.face(to) - self.widths[to]).max(0.0);
        let left = if to == 0 { self.slot_x[0] - 0.5 * self.face(0) } else { self.slot_x[0] - 0.5 * self.widths[0] - part };
        let right = if to == n - 1 { self.slot_x[n - 1] + 0.5 * self.face(n - 1) } else { self.slot_x[n - 1] + 0.5 * self.widths[n - 1] + part };
        let hi = self.centre - self.half + self.widths[0] + EDGE_EXTRA - left;
        let lo = self.centre + self.half - self.widths[n - 1] - EDGE_EXTRA - right;
        let c = if lo >= hi { self.centre - 0.5 * (left + right) } else { within(m, lo, hi) };
        (c, (c - m).abs() > 1e-6)
    }

    fn target(&self) -> (f32, bool) {
        self.target_at(self.nudge)
    }

    /// Takes the next book on side `dir` now (a drag's or a gesture's, or the queue's).
    fn take(&mut self, dir: i32, now: f64) -> bool {
        let next = (self.selected as i64 + i64::from(dir.signum())).clamp(0, self.count as i64 - 1) as usize;
        if next == self.selected || dir == 0 {
            return false;
        }
        self.selected = next;
        self.last_step = now;
        true
    }

    /// A step by key (or `next()`): queued, at most three ahead, taken one a frame but one per 150 ms
    /// at most (from the next `update`); a step the other
    /// way clears the queue first, and a key's auto-repeat (`repeat`) only queues when nothing is
    /// waiting. Returns whether the step was taken in (a repeat while steps wait counts as taken).
    pub fn step(&mut self, dir: i32, repeat: bool) -> bool {
        let dir = dir.signum();
        if dir == 0 {
            return false;
        }
        if repeat && self.queue != 0 {
            return true;
        }
        if self.queue * dir < 0 {
            self.queue = 0;
        }
        let room = if dir > 0 { self.count - 1 - self.selected } else { self.selected } as i32;
        if self.queue.abs() >= room.min(QUEUE) {
            return self.queue != 0;
        }
        self.queue += dir;
        self.glide = None;
        true
    }

    fn drain(&mut self, now: f64) {
        if self.queue != 0 && now - self.last_step >= STEP_MIN_MS {
            if self.take(self.queue.signum(), now) {
                self.queue -= self.queue.signum();
            } else {
                self.queue = 0;
            }
        }
    }

    /// Selects book `i` (a click on it): not within 150 ms of the last step. The row glides there.
    /// Returns whether the selection changed.
    pub fn select(&mut self, i: usize, now: f64) -> bool {
        let i = i.min(self.count.saturating_sub(1));
        if i == self.selected || now - self.last_step < STEP_MIN_MS {
            return false;
        }
        self.selected = i;
        self.last_step = now;
        self.queue = 0;
        self.start_glide();
        true
    }

    /// The selected book opening (`true`) or shut: the row eases (0.26 s, no spring) to put it in the
    /// middle of the view, or back to where its ends hold it.
    pub fn free(&mut self, on: bool) {
        if self.free != on {
            self.free = on;
            self.recentre = true;
            self.glide = None;
            self.shut = if self.lead() < 1.0 { LEAD_HOLD_S } else { 0.0 };
        }
    }

    /// How far the selected book has come forward to open (1: it has, and its boards may swing).
    pub fn lead(&self) -> f32 {
        self.leads.get(self.selected).copied().unwrap_or(1.0)
    }

    /// The pointer over book `i` (or none): a spine other than the selected one comes forward.
    pub fn hover(&mut self, i: Option<usize>) {
        self.hovered = i;
    }

    /// The mouse's place on the view (NDC, −1…1 across and up): the books tilt toward it a little.
    pub fn pointer(&mut self, x: f32, y: f32) {
        self.tilt_to = [TILT[0] * within(x, -1.0, 1.0), TILT[1] * within(y, -1.0, 1.0)];
    }

    /// The books' tilt toward the pointer: yaw and pitch (radians).
    pub fn tilt(&self) -> (f32, f32) {
        (self.tilt[0], self.tilt[1])
    }

    /// A wheel event's sideways travel (CSS pixels; positive brings on the books to the right). The
    /// row follows it through each book's cost on the ladder and takes the book at the end of it; a
    /// reversal gives the last book back. A trackpad's dying inertia after a book ends the gesture and
    /// is ignored until a fresh flick.
    pub fn wheel(&mut self, dx: f32, now: f64) -> bool {
        let mag = dx.abs();
        if let Some(w) = self.wheel {
            if w.taken != 0 && mag < 0.95 * w.mag && now - w.last < WHEEL_END_MS {
                self.end_wheel();
                self.tail = mag;
                self.tail_at = now;
                return true;
            }
        } else if self.tail > 0.0 && now - self.tail_at < WHEEL_END_MS && mag <= self.tail {
            self.tail = mag;
            self.tail_at = now;
            return true;
        }
        self.tail = 0.0;
        if self.drag.is_some() {
            return true;
        }
        self.hint_at = None;
        self.glide = None;
        self.queue = 0;
        let mut w = self.wheel.unwrap_or(Wheel { acc: 0.0, level: 0.0, taken: 0, last: now, mag: 0.0, speed: 0.0, peak: 0.0 });
        let span = (now - w.last).max(4.0) as f32;
        w.speed = mag / span * 1000.0;
        w.peak = w.peak.max(w.speed);
        w.last = now;
        w.mag = mag;
        w.acc += dx;
        loop {
            let dir = if w.acc >= 0.0 { 1 } else { -1 };
            // Only travel the other way gives a book back: landing exactly on a book going left leaves
            // nothing over (0, which reads as rightward), and giving it back there took it again forever.
            if w.taken != 0 && w.acc * (w.taken as f32) < 0.0 {
                // Back the other way: the last book goes back.
                let back = w.taken.signum();
                if self.take(-back, now) {
                    w.level = (w.level - 1.0).max(0.0);
                    w.acc += back as f32 * step_cost(w.level);
                    w.taken -= back;
                    continue;
                }
                w.taken = 0;
            }
            let cost = step_cost(w.level);
            if w.acc.abs() < cost {
                break;
            }
            if !self.take(dir, now) {
                w.acc = within(w.acc, -cost, cost);
                break;
            }
            w.acc -= dir as f32 * cost;
            w.level += 1.0;
            w.taken += dir;
        }
        let dir = if w.acc >= 0.0 { 1 } else { -1 };
        self.nudge = -(dir as f32) * wheel_ease(w.acc.abs() / step_cost(w.level)) * self.gap(dir);
        self.wheel = Some(w);
        true
    }

    fn end_wheel(&mut self) {
        if self.wheel.take().is_some() {
            self.nudge = 0.0;
            self.start_glide();
        }
    }

    /// A press on the row at `(x, y)`, `now` ms.
    pub fn press(&mut self, x: f32, y: f32, now: f64, touch: bool) {
        self.wheel = None;
        self.hint_at = None;
        self.glide = None;
        self.queue = 0;
        self.nudge = 0.0;
        self.drag = Some(Drag { x0: x, y0: y, x, sideways: if touch { None } else { Some(true) }, steps: 0, samples: VecDeque::from([(now, x)]) });
    }

    pub fn held(&self) -> bool {
        self.drag.is_some()
    }

    /// Whether the press has moved the row (taken a book, or gone 5 px).
    pub fn dragged(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.steps > 0 || (d.x - d.x0).abs() >= 5.0)
    }

    /// A touch that turned out to be a vertical scroll: the row lets it go.
    pub fn scrolling(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.sideways == Some(false))
    }

    /// World units a pixel of drag moves the row toward the neighbour on side `dir`: one to one, unless
    /// that book is nearer than 56 px on screen.
    fn per_px(&self, dir: i32) -> f32 {
        let d = self.gap(dir);
        if d * self.px >= MIN_BOOK_PX {
            1.0 / self.px
        } else {
            d / MIN_BOOK_PX
        }
    }

    /// The press moved to `(x, y)` at `now` ms: the row moves with it, one to one, taking the next
    /// book at 0.55 of the way to it.
    pub fn drag(&mut self, x: f32, y: f32, now: f64) {
        let Some(mut d) = self.drag.take() else { return };
        let mut dx = x - d.x;
        d.x = x;
        if d.sideways.is_none() {
            let (ax, ay) = (x - d.x0, y - d.y0);
            if ax.abs().max(ay.abs()) >= AXIS_LOCK {
                d.sideways = Some(ax.abs() > ay.abs());
                // Sideways: the row catches up with the whole travel.
                dx = ax;
            }
        }
        d.samples.push_back((now, x));
        while d.samples.len() > 2 && d.samples.front().is_some_and(|(t, _)| now - t > 100.0) {
            d.samples.pop_front();
        }
        if d.sideways == Some(true) {
            // Moving right brings on the books to the left.
            let toward = if self.nudge + dx > 0.0 { -1 } else { 1 };
            self.nudge += dx * self.per_px(toward);
            loop {
                let dir = if self.nudge > 0.0 { -1 } else { 1 };
                let gap = self.gap(dir);
                if self.nudge.abs() < COMMIT * gap || !self.take(dir, now) {
                    break;
                }
                self.nudge += dir as f32 * gap;
                d.steps += 1;
            }
        }
        self.drag = Some(d);
    }

    /// The press ended at `now` ms: a fling adds 0.15 s of its speed (when over 250 px/s, at most three
    /// books), the books past half way are taken (or past a quarter, for a first book in the drag's
    /// direction), and the row glides to rest.
    pub fn release(&mut self, now: f64) {
        let Some(d) = self.drag.take() else { return };
        if d.sideways == Some(true) {
            let vel = match (d.samples.front(), d.samples.back()) {
                (Some(a), Some(b)) if now - b.0 <= 80.0 && b.0 - a.0 >= 8.0 => (b.1 - a.1) / ((b.0 - a.0) as f32 / 1000.0),
                _ => 0.0,
            };
            let mut total = self.nudge;
            if vel.abs() > 250.0 {
                let dir = if vel > 0.0 { -1 } else { 1 };
                let most = 3.0 * self.gap(dir);
                total += within(vel * self.per_px(dir) * 0.15, -most, most);
            }
            let mut took = 0;
            loop {
                let dir = if total > 0.0 { -1 } else { 1 };
                let gap = self.gap(dir);
                if took >= 4 || total.abs() <= 0.5 * gap || !self.take(dir, now) {
                    break;
                }
                total += dir as f32 * gap;
                took += 1;
            }
            if d.steps == 0 && took == 0 && total * (d.x - d.x0) > 0.0 {
                let dir = if total > 0.0 { -1 } else { 1 };
                if total.abs() > 0.25 * self.gap(dir) {
                    self.take(dir, now);
                }
            }
        }
        self.nudge = 0.0;
        self.start_glide();
    }

    /// The row's length on screen (CSS pixels).
    fn length_px(&self) -> f32 {
        let n = self.count;
        if n == 0 {
            return 900.0;
        }
        (self.slot_x[n - 1] - self.slot_x[0] + 0.5 * (self.widths[0] + self.widths[n - 1]) + self.face(self.selected)) * self.px
    }

    /// Glides to the target: a quintic from where the row is, at the speed it has, over 0.3 s plus up
    /// to 0.6 s more for the distance as a share of the row's length on screen, sooner if it is already
    /// heading there fast.
    fn start_glide(&mut self) {
        self.recentre = false;
        let target = self.target().0;
        let e0 = self.offset - target;
        if e0.abs() * self.px <= 0.5 {
            self.glide = None;
            return;
        }
        let mut duration = 0.3 + 0.6 * (e0.abs() * self.px / self.length_px().max(1.0)).min(1.0);
        let toward = self.vel * e0 < 0.0;
        if toward {
            duration = duration.min(2.5 * e0.abs() / self.vel.abs()).max(0.16);
        }
        let most = if toward { 2.5 * e0.abs() } else { e0.abs() };
        let m0 = within(self.vel * duration, -most, most);
        self.glide = Some(Glide { target, e0, m0, elapsed: 0.0, duration });
    }

    /// Nudges the row out and back toward a neighbour (the right one if there is one), to show it
    /// moves: from the next frame (the clock may not have started yet).
    pub fn hint(&mut self) {
        if self.count < 2 || self.drag.is_some() || self.wheel.is_some() {
            return;
        }
        self.hint_at = Some(f64::NAN);
        self.hint_dir = if self.selected + 1 < self.count { 1 } else { -1 };
    }

    /// One frame: `dt` seconds at `now` ms. Returns whether anything is still moving.
    pub fn update(&mut self, dt: f32, now: f64) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        self.drain(now);
        if self.wheel.is_some_and(|w| now - w.last >= WHEEL_END_MS) {
            self.end_wheel();
        }
        // The wheel's ladder comes back down unless the gesture is fast.
        if let Some(w) = &mut self.wheel {
            if w.peak <= 800.0 {
                let tau = 0.6 * (400.0 / w.speed.max(1e-3)).min(1.0);
                w.level -= w.level * (1.0 - (-dt / tau).exp());
            }
        }
        if self.hint_at.is_some_and(f64::is_nan) {
            self.hint_at = Some(now);
        }
        if self.hint_at.is_some_and(|t| now - t >= HINT_MS) {
            self.hint_at = None;
        }
        let pull = self.nudge + self.hint_pull(now);
        let (target, held) = self.target_at(pull);
        let handled = self.drag.as_ref().is_some_and(|d| d.sideways == Some(true)) || self.wheel.is_some() || self.hint_at.is_some();
        if handled {
            self.glide = None;
            self.offset = smooth_damp(self.offset, target, &mut self.vel, 0.06, dt);
        } else if let Some(mut g) = self.glide {
            if (g.target - target).abs() > 1e-4 {
                // The target moved (a step during the glide): start again from here.
                self.start_glide();
            } else {
                g.elapsed += dt;
                let s = (g.elapsed / g.duration).min(1.0);
                let (s2, s3) = (s * s, s * s * s);
                let h0 = 1.0 - 10.0 * s3 + 15.0 * s3 * s - 6.0 * s3 * s2;
                let h1 = s - 6.0 * s3 + 8.0 * s3 * s - 3.0 * s3 * s2;
                let d0 = (-30.0 * s2 + 60.0 * s3 - 30.0 * s3 * s) / g.duration;
                let d1 = (1.0 - 18.0 * s2 + 32.0 * s3 - 15.0 * s3 * s) / g.duration;
                self.offset = target + g.e0 * h0 + g.m0 * h1;
                self.vel = g.e0 * d0 + g.m0 * d1;
                self.glide = (s < 1.0).then_some(g);
            }
        } else if held && !self.recentre {
            // Held by an end of the row: a spring (ω 2/0.26, damping ratio 0.62) in 1/120 s substeps.
            let omega = 2.0 / 0.26;
            let n = (dt * 120.0).ceil().max(1.0);
            let h = dt / n;
            for _ in 0..n as usize {
                let a = -omega * omega * (self.offset - target) - 2.0 * 0.62 * omega * self.vel;
                self.vel += a * h;
                self.offset += self.vel * h;
            }
        } else {
            self.offset = smooth_damp(self.offset, target, &mut self.vel, 0.26, dt);
        }
        if self.glide.is_none() && (self.offset - target).abs() < 1e-3 && self.vel.abs() < 1e-3 {
            self.offset = target;
            self.vel = 0.0;
            self.recentre = false;
        }
        let turning = self.turn(dt, pull, target, handled);
        // The book opening comes forward; a shut one steps back.
        self.shut += dt;
        let mut leading = false;
        for (i, l) in self.leads.iter_mut().enumerate() {
            let up = self.free && i == self.selected;
            if up || i != self.selected || self.shut >= LEAD_HOLD_S {
                *l = clamp01(*l + if up { dt } else { -dt } / self.lead_s);
            }
            leading |= *l > 0.0 && !up || *l < 1.0 && up;
        }
        // A hovered spine comes forward; the books tilt after the mouse.
        let k = 1.0 - (-POP_RATE * dt).exp();
        let mut popping = false;
        for (i, p) in self.pops.iter_mut().enumerate() {
            let to = f32::from(u8::from(self.hovered == Some(i) && i != self.selected));
            *p += (to - *p) * k;
            if (to - *p).abs() < 1e-3 {
                *p = to;
            } else {
                popping = true;
            }
        }
        let k = 1.0 - (-TILT_RATE * dt.min(0.064)).exp();
        let mut tilting = false;
        for (t, to) in self.tilt.iter_mut().zip(self.tilt_to) {
            *t += (to - *t) * k;
            if (to - *t).abs() < 1e-5 {
                *t = to;
            } else {
                tilting = true;
            }
        }
        self.drag.is_some()
            || self.wheel.is_some()
            || self.hint_at.is_some()
            || self.glide.is_some()
            || self.queue != 0
            || self.offset != target
            || turning
            || leading
            || popping
            || tilting
    }

    /// The face-out turn: while the row is pulled or gliding it is shared between the books either side
    /// of the place passing the selection's spot (eased over 0.12 s, up to 0.36 s early in a glide),
    /// otherwise it goes to the selected book (eased at a 0.2 s time constant); the turns always add up
    /// to one. Returns whether they are still moving.
    fn turn(&mut self, dt: f32, pull: f32, target: f32, handled: bool) -> bool {
        let to = self.selected;
        let off = if handled { Some(pull) } else { self.glide.map(|_| self.offset - target) };
        let c = off.map(|o| self.index_at(self.slot_x[to] - o)).filter(|c| (c - to as f32).abs() > 1e-4);
        let p = self.glide.map_or(0.12, |g| within((g.duration - g.elapsed) * 0.35, 0.12, 0.36));
        let k = 1.0 - (-dt / 0.2).exp();
        let mut sum = 0.0;
        let mut moving = false;
        for i in 0..self.count {
            let f = match c {
                Some(c) => smoothstep01(1.0 - (c - i as f32).abs()),
                None => f32::from(u8::from(i == to)),
            };
            let y = &mut self.yaws[i];
            if off.is_some() {
                *y = clamp01(smooth_damp(*y, f, &mut self.yaw_vel[i], p, dt));
            } else {
                *y += (f - *y) * k;
                self.yaw_vel[i] = 0.0;
            }
            if (f - *y).abs() < 1e-4 {
                *y = f;
                self.yaw_vel[i] = 0.0;
            } else {
                moving = true;
            }
            sum += *y;
        }
        if sum > 1e-6 {
            self.yaws.iter_mut().for_each(|y| *y /= sum);
        }
        moving
    }

    /// Each book's place this frame: packed at its spine's width, the row parted around each turned
    /// book by its share of the face-out width, the turned ones in front of the row, the rest behind
    /// it, a hovered spine a little nearer.
    pub fn layout(&self, out: &mut Vec<Shelved>) {
        out.clear();
        let part = |j: usize| 0.5 * (self.face(j) - self.widths[j]).max(0.0) * self.yaws[j];
        let total: f32 = (0..self.count).map(part).sum();
        let mut before = 0.0;
        for i in 0..self.count {
            let own = part(i);
            let shift = before - (total - before - own);
            before += own;
            let y = self.yaws[i];
            let lead = ease_in_out_quad(self.leads[i]);
            out.push(Shelved {
                x: self.slot_x[i] + shift + self.offset,
                z: ROW_Z + FACE_Z * y - BACK_Z * (1.0 - y) + POP * self.pops[i] + LEAD * lead,
                turn: y.powf(1.6),
                lead,
                pop: self.pops[i],
                share: y,
            });
        }
    }
}
