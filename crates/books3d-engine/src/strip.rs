//! An accordion's strip pulled out of its boards and laid flat: a frieze to zoom into and pan along,
//! turned over to show its other face. The `strip` part (`crate::parts`): the stage reaches this
//! code only through the [`Strip`] its split point makes and [`frieze`], which draws the strip in the
//! book's place while it is out. What it draws each frame is in `Design::strip`, which
//! [`Strip::advance`] writes: how far it is unfolded and turned over, where each is going, its zoom
//! and the place along it at the view's middle.
//!
//! It unfolds from the open book as it lies: the spread's two pages stay where they are, the folds
//! either side open after the fold between them, nearer ones first, the panels still folded lying in
//! their stacks, the boards last, under the stacks until the strip's end panels open off them. The
//! view eases from the open book's to a frieze a few panels across; a drag or the arrow keys pan
//! along it, the wheel, a pinch or + and − zoom. It turns over about its long axis, each panel's
//! back in its place, shown upright.

use crate::extras::DETAIL;
use crate::mesh::{at, pack_layers, quad, slab, vtx, Vertex, BLOCK_UNITS};
use crate::{Design, Stage, ACCORDION};
use books3d_sim::{smoothstep, smoothstep01, Book, BLOCK_NODES, BOARD_OVERHANG, NODES, PAGE_HEIGHT, PAGE_WIDTH};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

/// How far a drag past the strip's last panel pulls it out (of the canvas's width).
const PULL: f32 = 0.12;
/// How long it takes to unfold flat (or fold back) and to turn over (s).
const UNFOLD_TIME: f32 = 1.6;
const TURN_TIME: f32 = 1.0;
/// The boards at its ends: their thickness (as `extras::cover_boards` draws an accordion's) and how
/// far they reach past the strip's head and foot.
const BOARD_THICK: f32 = 0.16;
const BOARD_SQUARE: f32 = 0.2;
/// Flat, it is first framed so a panel stands this much of the view's height, at least this many
/// panels across.
const FRAME_HEIGHT: f32 = 0.55;
const FRAME_ACROSS: f32 = 3.2;
/// Zoomed in, a panel is at most the open book's page's size; zoomed out, a face shows at most this
/// many panels across (or the whole strip): the host's page store for a strip pulled out holds 48
/// page faces (`@books3d/core`'s `FRIEZE_LAYERS`), the panels in view of both faces.
const MOST_ACROSS: f32 = 22.0;
/// The view eases toward where it is going at this rate (per second); a fling slows at this one.
const EASE: f32 = 12.0;
const FLING: f32 = 5.0;

/// What the stage asks of the strip.
#[derive(Clone, Copy)]
pub(crate) enum Act {
    /// Pull it out flat (`true`, opening the book first if it is shut) or fold it back in.
    Unfold(bool),
    /// Turn it over, or back, once it is out.
    TurnOver,
    /// Pan it by so many panels across the screen (toward its right end on the right) and zoom by so much.
    View(f32, f32),
    /// A wheel's travel (CSS pixels): up and down zoom about the pointer, across pans.
    Wheel(f32, f32),
    /// A press (in the book in hand's frame), a move and a lift, by pointer id.
    Down(Vec2, f64, u32),
    Moved(Vec2, f64, u32),
    Up(f64, bool, u32),
    /// One frame of `dt` seconds.
    Advance(f32),
}

/// The strip's handling of the stage's presses, wheel, keys and frames (made by the `strip` part).
pub(crate) trait Strip {
    /// Whether it did as asked (took the input; for a frame, whether it is still moving).
    fn act(&mut self, s: &mut Stage, act: Act) -> bool;
    /// The content pages it shows (and will next), nearest the view's middle first.
    fn pages(&self, s: &Stage) -> Vec<u32>;
}

pub(crate) fn new_strip() -> Box<dyn Strip> {
    Box::<Frieze>::default()
}

/// A press on the strip: its first finger's place and time, how far it has moved, and the pan and
/// zoom it started from (with a pinch's spread).
#[derive(Clone, Copy, Default)]
struct Grab {
    at: Vec2,
    t: f64,
    moved: f32,
    pan: f32,
    zoom: f32,
    spread: f32,
    centre: f32,
}

#[derive(Default)]
struct Frieze {
    /// The view flat: its zoom (1: the open book's size; 0 before it is first framed) and the place
    /// along the strip at its middle, and where each is going; a fling's speed along it.
    zoom: f32,
    pan: f32,
    zoom_to: f32,
    pan_to: f32,
    fling: f32,
    /// The pan's speed under the finger (strip units a second), and when it was last measured.
    speed: f32,
    last: f64,
    /// CSS pixels a strip unit at zoom 1, and the screen's x of the view's middle along it.
    px: f32,
    mid: f32,
    /// The fingers (or the mouse) down on it, and the press.
    touches: Vec<(u32, Vec2)>,
    grab: Grab,
    /// A press on the board past the last panel, which pulls the strip out when dragged on to the left.
    pull: Option<Vec2>,
    /// How long it has waited, pulled out, for the pages beside the spread to be up (s).
    waited: f32,
}

/// The strip's panels: the content pages its leaves hold (`2 × (leaves − 2)`), or as many as its
/// pages are (`Design::more[66]`) where they don't fill its last leaf.
fn panels(book: &Book, d: &Design) -> usize {
    let m = 2 * book.leaf_count().saturating_sub(2);
    match d.more[66] as usize {
        0 => m,
        n => n.min(m),
    }
}

/// The fold between the open spread's two pages: between panels `j` and `j + 1` (−1: the front
/// board's and the first panel).
fn middle(book: &Book, n: usize) -> i32 {
    (2 * book.split() as i32 - 3).clamp(-1, n as i32 - 1)
}

/// Where item `k` (−1 the front board, `n` the back board, the panels between) starts and ends along
/// the strip laid flat, the spread's fold at 0.
fn span(k: i32, jc: i32, n: usize) -> (f32, f32) {
    let w = PAGE_WIDTH;
    let x = (k - jc - 1) as f32 * w;
    if k < 0 {
        (x + w - (w + BOARD_OVERHANG), x + w)
    } else if k >= n as i32 {
        (x, x + w + BOARD_OVERHANG)
    } else {
        (x, x + w)
    }
}

impl Frieze {
    fn out(s: &Stage) -> bool {
        s.design().strip[2] > 0.5
    }

    /// The zoom that first frames it, and the least and most it may be zoomed to.
    fn zooms(&self, s: &Stage) -> (f32, f32, f32) {
        let d = s.design();
        let n = panels(s.book(), d);
        let px = self.px.max(1e-3);
        let first = (FRAME_HEIGHT * s.css.y / (PAGE_HEIGHT * d.stretch * px)).min(0.92 * s.css.x / (FRAME_ACROSS * PAGE_WIDTH * px)).min(1.0);
        let whole = n as f32 * PAGE_WIDTH + 2.0 * (PAGE_WIDTH + BOARD_OVERHANG);
        let least = (0.92 * s.css.x / (px * whole.min(MOST_ACROSS * PAGE_WIDTH))).min(first);
        (first, least, 1.0)
    }

    /// The pan held so the strip fills the view, its ends no further in than a margin (or, all in
    /// view, centred), at zoom `zoom`.
    fn held(&self, s: &Stage, pan: f32, zoom: f32) -> f32 {
        let (book, d) = (s.book(), s.design());
        let n = panels(book, d);
        let jc = middle(book, n);
        let (lo, hi) = (span(-1, jc, n).0, span(n as i32, jc, n).1);
        let half = 0.5 * s.css.x / (self.px.max(1e-3) * zoom.max(1e-3));
        if hi - lo <= 1.84 * half {
            0.5 * (lo + hi)
        } else {
            pan.max(lo + 0.92 * half).min(hi - 0.92 * half)
        }
    }

    /// Zooms to `zoom` (clamped) about screen x `x` (CSS pixels, the book in hand's frame).
    fn zoom_about(&mut self, s: &Stage, zoom: f32, x: f32) {
        let (_, least, most) = self.zooms(s);
        let z = zoom.max(least).min(most);
        let px = self.px.max(1e-3);
        let under = self.pan_to + (x - self.mid) / (px * self.zoom_to);
        self.pan_to = self.held(s, under - (x - self.mid) / (px * z), z);
        self.zoom_to = z;
    }

    /// The pan under the fingers: the first finger's travel (or two fingers' middle's) from where they
    /// came down, and two fingers' spread zooming about their middle.
    fn follow(&mut self, s: &Stage) {
        let g = self.grab;
        let px = self.px.max(1e-3);
        let (centre, spread) = match self.touches.as_slice() {
            [(_, a), (_, b), ..] => (0.5 * (a.x + b.x), (*a - *b).length()),
            [(_, a)] => (a.x, 0.0),
            [] => return,
        };
        let zoom = if g.spread > 0.0 && spread > 0.0 {
            let (_, least, most) = self.zooms(s);
            (g.zoom * spread / g.spread).max(least).min(most)
        } else {
            g.zoom
        };
        // The place along the strip that was under the fingers' middle stays under it.
        let under = g.pan + (g.centre - self.mid) / (px * g.zoom);
        let pan = self.held(s, under - (centre - self.mid) / (px * zoom), zoom);
        (self.pan, self.pan_to, self.zoom, self.zoom_to) = (pan, pan, zoom, zoom);
    }

    /// A new grab from the fingers down now.
    fn regrab(&mut self, t: f64) {
        let (centre, spread) = match self.touches.as_slice() {
            [(_, a), (_, b), ..] => (0.5 * (a.x + b.x), (*a - *b).length()),
            [(_, a)] => (a.x, 0.0),
            [] => (0.0, 0.0),
        };
        let at = self.touches.first().map_or(Vec2::ZERO, |f| f.1);
        // Two fingers down make no click.
        let moved = if self.touches.len() > 1 { f32::MAX } else { 0.0 };
        self.grab = Grab { at, t, moved, pan: self.pan_to, zoom: self.zoom_to, spread, centre };
        (self.speed, self.last, self.fling) = (0.0, t, 0.0);
    }
}

impl Frieze {
    fn unfold(&mut self, s: &mut Stage, out: bool) -> bool {
        if s.row.is_some() || Self::out(s) == out {
            return false;
        }
        let d = &mut s.slots[s.active].design;
        d.strip[2] = if out { 1.0 } else { 0.0 };
        if !out {
            d.strip[3] = 0.0;
        } else if !s.is_open() {
            s.set_open(true);
        }
        self.touches.clear();
        self.fling = 0.0;
        s.book_mut().set_hover(None);
        true
    }

    fn turn_over(&mut self, s: &mut Stage) -> bool {
        let d = &mut s.slots[s.active].design;
        if d.strip[2] < 0.5 {
            return false;
        }
        d.strip[3] = 1.0 - d.strip[3];
        true
    }

    fn view(&mut self, s: &mut Stage, panels: f32, zoom: f32) -> bool {
        if !Self::out(s) || self.zoom <= 0.0 {
            return false;
        }
        // A right-to-left book is drawn mirrored: its strip runs the other way across the screen.
        let dir = if s.design().rtl { -1.0 } else { 1.0 };
        let mid = self.mid;
        self.zoom_about(s, self.zoom_to * zoom, mid);
        self.pan_to = self.held(s, self.pan_to + dir * panels.clamp(-1e4, 1e4) * PAGE_WIDTH, self.zoom_to);
        self.fling = 0.0;
        true
    }

    fn wheel(&mut self, s: &mut Stage, dx: f32, dy: f32) -> bool {
        if self.zoom <= 0.0 || s.design().strip[0] < 1.0 {
            return Self::out(s);
        }
        let x = s.pointer.map_or(self.mid, |p| s.in_hand(p).x);
        self.zoom_about(s, self.zoom_to * (-dy / 300.0).exp(), x);
        self.pan_to = self.held(s, self.pan_to + dx / (self.px.max(1e-3) * self.zoom_to), self.zoom_to);
        self.fling = 0.0;
        true
    }

    fn down(&mut self, s: &mut Stage, at: Vec2, t: f64, id: u32) -> bool {
        if !s.strip_out() {
            // An accordion open at its last panel: the board past it (which has nothing left to turn),
            // pulled on to the left, pulls the strip out.
            let book = s.book();
            let last = book.split() + 1 >= book.leaf_count();
            if s.reading() && last && s.hit(at, false).is_some_and(|h| h.edge.is_none() && !h.left) {
                self.pull = Some(at);
                return true;
            }
            return false;
        }
        // Out, it takes every press (read mode's too): a drag pans, two fingers pinch, a click turns it over.
        if self.touches.len() < 2 && !self.touches.iter().any(|f| f.0 == id) {
            self.touches.push((id, at));
            self.regrab(t);
        }
        true
    }

    fn moved(&mut self, s: &mut Stage, at: Vec2, t: f64, id: u32) -> bool {
        if let Some(a) = self.pull {
            if a.x - at.x > PULL * s.css.x {
                self.pull = None;
                self.unfold(s, true);
            }
            return true;
        }
        let Some(i) = self.touches.iter().position(|f| f.0 == id) else { return s.strip_out() };
        self.touches[i].1 = at;
        if i == 0 {
            self.grab.moved = self.grab.moved.max((at - self.grab.at).length());
        }
        if self.zoom > 0.0 && s.design().strip[0] >= 1.0 && self.grab.moved >= books3d_sim::DRAG_SLOP {
            let before = self.pan;
            self.follow(s);
            let dt = (t - self.last) as f32;
            if dt > 1e-3 {
                // The finger's speed, smoothed over the last few moves, for the fling when it lifts.
                let v = (self.pan - before) / dt;
                self.speed += (v - self.speed) * (dt / 0.05).min(1.0);
                self.last = t;
            }
        }
        true
    }

    fn up(&mut self, s: &mut Stage, t: f64, cancel: bool, id: u32) -> bool {
        if self.pull.take().is_some() {
            return true;
        }
        let Some(i) = self.touches.iter().position(|f| f.0 == id) else { return s.strip_out() };
        self.touches.remove(i);
        if !self.touches.is_empty() {
            // One finger of a pinch lifted: the other pans on from here.
            self.regrab(t);
            self.grab.moved = f32::MAX;
            return true;
        }
        let g = self.grab;
        if !cancel && g.moved < books3d_sim::DRAG_SLOP && t - g.t < 0.5 {
            self.turn_over(s);
        } else if t - self.last < 0.08 && !s.reduced_motion {
            self.fling = self.speed.clamp(-400.0, 400.0);
        }
        true
    }

    fn advance(&mut self, s: &mut Stage, dt: f32) -> bool {
        let reduced = s.reduced_motion;
        // Where the strip's place along it shows on screen at zoom 1: measured from the open book.
        let (book, d) = (s.book(), s.design());
        let yaw = Vec2::from_angle(-book.frame_yaw());
        let flat = |x: f32| {
            let r = yaw.rotate(Vec2::new(x, 0.0));
            Vec3::new(r.x, 0.0, r.y)
        };
        let (a, b) = (s.screen(flat(0.0)), s.screen(flat(PAGE_WIDTH)));
        let px = ((b - a).length() / PAGE_WIDTH).max(1e-3);
        self.mid = a.x;
        let open_now = book.is_open() && book.cover_progress() >= 1.0;
        let [u, turned, out, over, ..] = d.strip;
        // Folding back, the view first goes back to where it began (as the strip turns back over).
        self.px = px;
        let reframing = out < 0.5 && self.zoom > 0.0 && u >= 1.0 && {
            let (first, ..) = self.zooms(s);
            (self.zoom_to, self.pan_to, self.fling) = (first, 0.0, 0.0);
            (self.zoom - first).abs() > 1e-3 * first || self.pan.abs() > 0.02 * PAGE_WIDTH
        };
        // It starts unfolding once the pages beside the spread are up in the page store (the host draws
        // them first), or after a moment (a page may be blank, or fail).
        let book = s.book();
        let n = panels(book, s.design());
        let jc = middle(book, n);
        let layers = &s.slots[s.active].layers;
        let ready = ((jc - 1).max(0)..(jc + 3).min(n as i32)).all(|k| layers.get(k as usize).is_some_and(|l| *l >= 0));
        self.waited = if u <= 0.0 && out > 0.5 && open_now { self.waited + dt } else { 0.0 };
        let open_now = open_now && (u > 0.0 || ready || self.waited > 0.6 || reduced);
        let goal_u = match (out > 0.5, open_now, turned > 0.0 || reframing) {
            (true, true, _) => 1.0,
            (true, false, _) | (false, _, true) => u,
            (false, _, false) => 0.0,
        };
        let goal_t = if u >= 1.0 && out > 0.5 { over } else { 0.0 };
        let toward = |x: f32, goal: f32, time: f32| {
            if reduced {
                goal
            } else if goal > x {
                (x + dt / time).min(goal)
            } else {
                (x - dt / time).max(goal)
            }
        };
        let mut moving = u != goal_u || turned != goal_t;
        let (u, turned) = (toward(u, goal_u, UNFOLD_TIME), toward(turned, goal_t, TURN_TIME));
        // First out: framed a few panels across, about the spread's fold; folded away, forgotten.
        if u > 0.0 && self.zoom <= 0.0 {
            let (first, ..) = self.zooms(s);
            (self.zoom, self.zoom_to, self.pan, self.pan_to) = (first, first, 0.0, 0.0);
        } else if u <= 0.0 && out < 0.5 {
            self.zoom = 0.0;
            self.touches.clear();
        }
        if self.zoom > 0.0 {
            if self.fling != 0.0 {
                self.pan_to = self.held(s, self.pan_to + self.fling * dt, self.zoom_to);
                self.fling *= (-FLING * dt).exp();
                if self.fling.abs() < 0.05 * PAGE_WIDTH {
                    self.fling = 0.0;
                }
            }
            let k = if reduced { 1.0 } else { 1.0 - (-EASE * dt.min(0.1)).exp() };
            self.zoom += (self.zoom_to - self.zoom) * k;
            self.pan += (self.pan_to - self.pan) * k;
            if (self.zoom - self.zoom_to).abs() < 1e-4 * self.zoom_to && (self.pan - self.pan_to).abs() < 1e-3 {
                (self.zoom, self.pan) = (self.zoom_to, self.pan_to);
            } else {
                moving = true;
            }
            moving |= self.fling != 0.0;
        }
        // Drawn: the open book's view eased into the frieze's as it unfolds (ahead of its folds).
        let e = smoothstep(0.0, 0.5, u);
        let z = if self.zoom > 0.0 { self.zoom } else { 1.0 };
        s.slots[s.active].design.strip = [u, turned, out, over, 1.0 + (z - 1.0) * e, self.pan * e];
        moving
    }
}

impl Strip for Frieze {
    fn act(&mut self, s: &mut Stage, act: Act) -> bool {
        match act {
            Act::Unfold(out) => self.unfold(s, out),
            Act::TurnOver => self.turn_over(s),
            Act::View(panels, zoom) => self.view(s, panels, zoom),
            Act::Wheel(dx, dy) => self.wheel(s, dx, dy),
            Act::Down(at, t, id) => self.down(s, at, t, id),
            Act::Moved(at, t, id) => self.moved(s, at, t, id),
            Act::Up(t, cancel, id) => self.up(s, t, cancel, id),
            Act::Advance(dt) => self.advance(s, dt),
        }
    }

    fn pages(&self, s: &Stage) -> Vec<u32> {
        let (book, d) = (s.book(), s.design());
        let n = panels(book, d);
        let m = 2 * book.leaf_count().saturating_sub(2);
        let jc = middle(book, n);
        let [_, turned, _, over, zoom, pan] = d.strip;
        // The view's half width along it, at the zoom drawn or the one it is going to (whichever
        // shows more), and the panels on either side of it, which a pan reaches next.
        let z = if self.zoom_to > 0.0 { zoom.min(self.zoom_to) } else { zoom };
        let reach = 0.5 * s.css.x / (self.px.max(1e-3) * z.max(1e-3)) + 2.5 * PAGE_WIDTH;
        // Out from the panel at the middle, the nearer of the next either side each time.
        let off = |k: i32| (0.5 * (span(k, jc, n).0 + span(k, jc, n).1) - pan).abs();
        let mid = ((pan / PAGE_WIDTH + jc as f32 + 1.0).floor() as i32).max(0).min(n as i32 - 1);
        let (mut lo, mut hi) = (mid - 1, mid);
        let mut near = Vec::new();
        loop {
            let k = match (lo >= 0 && off(lo) <= reach, hi < n as i32 && off(hi) <= reach) {
                (true, true) if off(lo) < off(hi) => lo,
                (true, false) => lo,
                (_, true) => hi,
                (false, false) => break,
            };
            if k == lo {
                lo -= 1;
            } else {
                hi += 1;
            }
            near.push(k as usize);
        }
        // The face that shows first, the other while it turns over (or is about to).
        let back = turned > 0.5;
        let faces = [turned < 1.0 || over < 0.5, turned > 0.0 || over > 0.5];
        let mut out = Vec::with_capacity(2 * near.len());
        for k in near {
            for face in [back, !back] {
                if faces[usize::from(face)] {
                    out.push((if face { m + k } else { k }) as u32);
                }
            }
        }
        out
    }
}

/// The strip pulled out (`Design::strip`), in the book's place: every panel a page face for the page
/// shader (the obverse content page `k` on panel `k`, the reverse the content page after every page
/// the leaves hold, `2 × (leaves − 2) + k`), and its boards at either end; returns how many vertices
/// are page faces and how many boards (`mesh::book_mesh`'s counts).
///
/// The strip is walked out from the spread's fold, either way: each panel (or board) laid on from the
/// end of the one before, the fold after it turning the next back under it by as much as it is still
/// closed, alternately one way and the other, a stack's step lower. Unfolding starts from the book: the
/// walk's two stacks are laid on the book's (its blocks' faces), easing off them as it opens out. It is
/// panned (`strip[5]`) and turned back against the page frame's yaw, so that flat it faces the reader
/// square; then zoomed (`strip[4]`) and turned over about its long axis.
pub(crate) fn frieze(book: &Book, design: &Design, layer_of: &dyn Fn(f32) -> f32, out: &mut Vec<Vertex>) -> [u32; 5] {
    let n = panels(book, design);
    if n == 0 || design.binding != ACCORDION {
        return [0; 5];
    }
    let m = 2 * book.leaf_count().saturating_sub(2);
    let [u, turned, _, _, zoom, pan] = design.strip;
    let w = PAGE_WIDTH;
    let jc = middle(book, n);
    let reach = (jc + 1).max(n as i32 - 1 - jc).max(1) as f32;
    let open = |j: i32| {
        if j == jc {
            return 1.0;
        }
        // The view zooms out ahead of them: the nearer folds open from a tenth of the way.
        let d = (j - jc).abs() as f32 / reach;
        smoothstep(0.1 + 0.45 * d, 0.55 + 0.45 * d, u)
    };
    // The book's stacks: each side's top face (its top leaf, live or in the block) and the face on its
    // board, at the spine and at the fore-edge.
    let step = 0.5 * book.leaf_step().max(0.002);
    let stack = |side: usize, count: usize| -> [Vec2; 4] {
        let b = book.block(side);
        let top_leaf = if side == 0 { book.split().checked_sub(1) } else { Some(book.split()) };
        let live = book.live().iter().find(|l| Some(l.leaf) == top_leaf && l.visible());
        let s = if side == 0 { -1.0 } else { 1.0 };
        let (top, bottom) = match (live, b.hi > b.lo) {
            (Some(l), true) => ([l.nodes[0], l.nodes[NODES - 1]], [b.layers[2][0], b.layers[2][BLOCK_NODES - 1]]),
            (None, true) => ([b.layers[0][0], b.layers[0][BLOCK_NODES - 1]], [b.layers[2][0], b.layers[2][BLOCK_NODES - 1]]),
            (Some(l), false) => ([l.nodes[0], l.nodes[NODES - 1]], [l.nodes[0], l.nodes[NODES - 1]].map(|p| p - Vec2::Y * step * count as f32)),
            (None, false) => ([Vec2::ZERO, Vec2::new(s * w, 0.0)], [Vec2::ZERO, Vec2::new(s * w, 0.0)].map(|p| p - Vec2::Y * step * count as f32)),
        };
        [top[0], top[1], bottom[0], bottom[1]]
    };
    // How much the walk still lies on the book's stacks; and the walk panned and turned back against
    // the page frame's yaw, so that flat it faces the reader square.
    let held = 1.0 - smoothstep(0.0, 0.3, u);
    let yaw = Vec2::from_angle(-book.frame_yaw());
    let mut faces = Vec::with_capacity(12 * n);
    let mut boards = Vec::new();
    let extra = [0.97 * design.paper[0], 0.96 * design.paper[1], 0.93 * design.paper[2], 0.0];
    let h = 0.5 * PAGE_HEIGHT;
    for side in [1.0f32, -1.0] {
        let items: Vec<i32> = if side > 0.0 { (jc + 1..=n as i32).collect() } else { (-1..=jc).rev().collect() };
        let count = items.len().saturating_sub(1).max(1);
        let depth = step * count as f32;
        let [ts, tf, bs, bf] = stack(usize::from(side > 0.0), count);
        // A point of the walk (this side's, unmirrored: x from the spine toward the fore-edge, z up
        // from the top of its stack) laid on the book's stack, as far as it still lies there.
        let lay = |p: Vec2| {
            let walk = yaw.rotate(Vec2::new(side * p.x - pan, p.y));
            let (f, g) = (p.x / w, -p.y / depth);
            let top = ts + (tf - ts) * f;
            let bottom = bs + (bf - bs) * f;
            walk + (top + (bottom - top) * g - walk) * held
        };
        let (mut p, mut a) = (Vec2::ZERO, 0.0f32);
        let mut shut_before = 0.0;
        let mut prev: Option<(Vec2, Vec2)> = None;
        for (i, k) in items.into_iter().enumerate() {
            let board = k < 0 || k >= n as i32;
            let dir = Vec2::from_angle(a);
            // A board heading back toward the spine (under the stack) keeps its overhang past the
            // fore-edge, as it is hinged at the spine.
            let start = if board && i % 2 == 1 { p - dir * BOARD_OVERHANG * shut_before } else { p };
            let q = start + dir * if board { w + BOARD_OVERHANG } else { w };
            let (a0, b0) = (lay(start), lay(q));
            // The fold from the item before, round its stacked thickness.
            if let Some((end, t)) = prev {
                let r = 0.5 * (end - a0);
                if r.length() > 1e-4 {
                    let c = 0.5 * (end + a0);
                    let arc = |j: usize| {
                        let f = PI * j as f32 / 4.0;
                        let o = r * f.cos() + t * r.length() * f.sin();
                        (c + o, o.normalize_or(t))
                    };
                    for j in 0..4 {
                        let ((p0, n0), (p1, n1)) = (arc(j), arc(j + 1));
                        let v = |p: Vec2, n: Vec2, y: f32| vtx(at(p, y), DETAIL, Vec3::new(n.x, 0.0, n.y), 0.0, Vec2::ZERO, extra);
                        quad(&mut boards, v(p0, n0, -h), v(p1, n1, -h), v(p0, n0, h), v(p1, n1, h));
                    }
                }
            }
            // Mirrored to the left, each item still runs from its strip-order start to its end.
            let (sa, sb) = if side > 0.0 { (a0, b0) } else { (b0, a0) };
            let along = (sb - sa).normalize_or(Vec2::X);
            let nrm = Vec2::new(-along.y, along.x);
            if board {
                // Its inside is the strip's obverse, the cloth outside behind it; on it, from the fold
                // with the strip, the endpaper the book shows there (the page shader's, as the book's).
                let inner = [sa, sb].map(|p| p - nrm * 0.03);
                let outer = inner.map(|p| p - nrm * BOARD_THICK);
                slab(&mut boards, &inner, &outer, PAGE_HEIGHT + 2.0 * BOARD_SQUARE, [1.0, if k < 0 { 0.0 } else { 4.0 }, 2.0], [true, true], false);
                let (from, to) = if k < 0 { (sb, sb + (sa - sb).normalize_or(Vec2::X) * w) } else { (sa, sa + (sb - sa).normalize_or(Vec2::X) * w) };
                let (a, b) = if k < 0 { (to, from) } else { (from, to) };
                let normal = Vec3::new(nrm.x, 0.0, nrm.y);
                let page = [-1.0, -1.0, 0.0, pack_layers(-1.0, -1.0)];
                let off = Vec2::ZERO;
                let v = |p: Vec2, x: f32, up: bool| {
                    let mut v = vtx(at(p + off, if up { h } else { -h }), 0.0, normal, -1.0, Vec2::new(x, if up { 1.0 } else { 0.0 }), page);
                    v.a2[3] = BLOCK_UNITS;
                    v
                };
                quad(&mut faces, v(a, 0.0, false), v(b, 1.0, false), v(a, 0.0, true), v(b, 1.0, true));
            } else {
                // Its two faces a little apart (the nearer drawn), each its own page; the reverse upright
                // once the strip is turned over about its long axis.
                let apart = 0.5 * (0.01f32).min(0.8 * step);
                for front in [true, false] {
                    let id = (if front { k as usize } else { m + k as usize }) as f32 + 3.0;
                    let s = if front { 1.0 } else { -1.0 };
                    let off = nrm * apart * s;
                    let normal = Vec3::new(nrm.x * s, 0.0, nrm.y * s);
                    let page = [id, -1.0, 0.0, pack_layers(layer_of(id), -1.0)];
                    let v = |p: Vec2, x: f32, up: bool| {
                        let v_up = if front { up } else { !up };
                        let mut v = vtx(at(p + off, if up { h } else { -h }), 0.0, normal, -1.0, Vec2::new(x, if v_up { 1.0 } else { 0.0 }), page);
                        v.a2[3] = BLOCK_UNITS;
                        v
                    };
                    quad(&mut faces, v(sa, 0.0, false), v(sb, 1.0, false), v(sa, 0.0, true), v(sb, 1.0, true));
                }
            }
            // The fold past it: its own (to the right) or the one before it (to the left).
            let shut = 1.0 - open(if side > 0.0 { k } else { k - 1 });
            prev = Some((b0, (b0 - a0).normalize_or(Vec2::X)));
            a += if i % 2 == 0 { -PI } else { PI } * shut;
            p = q - Vec2::Y * step * shut;
            shut_before = shut;
        }
    }
    // Zoomed, and turned over about its long axis (the frame's x turned back against its yaw).
    let (st, ct) = (PI * smoothstep01(turned)).sin_cos();
    let unyaw = Vec2::new(yaw.x, -yaw.y);
    let over = |v: [f32; 4], k: f32| {
        let r = unyaw.rotate(Vec2::new(v[0], v[2]));
        let (y, z) = (v[1] * ct - r.y * st, v[1] * st + r.y * ct);
        let r = yaw.rotate(Vec2::new(r.x, z));
        [r.x * k, y * k, r.y * k]
    };
    let place = |v: &mut Vertex| {
        [v.a0[0], v.a0[1], v.a0[2]] = over(v.a0, zoom);
        [v.a1[0], v.a1[1], v.a1[2]] = over(v.a1, 1.0);
    };
    faces.iter_mut().chain(boards.iter_mut()).for_each(place);
    let counts = [faces.len() as u32, 0, 0, boards.len() as u32, 0];
    out.extend(faces);
    out.extend(boards);
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use books3d_sim::Params;

    fn accordion(leaves: usize, split: usize) -> Book {
        let mut book = Book::new(leaves, split, 0.8, Params::default());
        book.set_binding(books3d_sim::Binding::Accordion);
        book.set_bound(Some(&books3d_sim::ACCORDION));
        for _ in 0..240 {
            book.step(1.0 / 60.0, 16.0);
        }
        book
    }

    fn drawn(book: &Book, u: f32, turned: f32, panels: f32) -> (Vec<Vertex>, [u32; 5]) {
        let mut design = Design { binding: ACCORDION, strip: [u, turned, 1.0, 0.0, 1.0, 0.0], ..Design::default() };
        design.more[66] = panels;
        let mut out = Vec::new();
        let counts = frieze(book, &design, &|_| -1.0, &mut out);
        (out, counts)
    }

    #[test]
    fn an_accordions_strip_pulls_out_flat_between_its_boards_and_turns_over() {
        let book = accordion(22, 10);
        let m = 2 * (22 - 2);
        let (flat, counts) = drawn(&book, 1.0, 0.0, 0.0);
        // Every panel's two faces, its obverse the pages turning reads, its reverse after them, and the
        // endpapers on the boards; the boards after them.
        let faces: Vec<Vertex> = flat[..counts[0] as usize].iter().filter(|v| v.a3[0] >= 3.0).copied().collect();
        assert_eq!(faces.len(), 2 * m * 6);
        assert_eq!(counts[0] as usize, 2 * m * 6 + 2 * 6);
        let ids: std::collections::BTreeSet<i32> = faces.iter().map(|v| v.a3[0] as i32).collect();
        assert_eq!(ids.into_iter().collect::<Vec<_>>(), (3..3 + 2 * m as i32).collect::<Vec<_>>());
        assert!(counts[3] > 0 && counts[1] + counts[2] + counts[4] == 0);
        // Flat: level, one panel after another, the spread's fold where it was, the boards at the ends.
        let rot = Vec2::from_angle(book.frame_yaw());
        let xz = |v: &Vertex| rot.rotate(Vec2::new(v.a0[0], v.a0[2]));
        let (lo, hi) = faces.iter().map(xz).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let jc = 2 * 10 - 3;
        assert!((lo + (jc + 1) as f32 * PAGE_WIDTH).abs() < 0.05 && (hi - (m as i32 - jc - 1) as f32 * PAGE_WIDTH).abs() < 0.05, "{lo} {hi}");
        assert!(faces.iter().all(|v| xz(v).y.abs() < 0.02));
        let (blo, bhi) = flat[counts[0] as usize..].iter().map(xz).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        assert!(blo < lo - PAGE_WIDTH && bhi > hi + PAGE_WIDTH, "{blo} {bhi}");
        // Just pulled, it lies on the book's stacks: no wider than the open book.
        let (start, _) = drawn(&book, 0.0, 0.0, 0.0);
        let span = start.iter().map(|v| v.a0[0]).fold(f32::MIN, f32::max) - start.iter().map(|v| v.a0[0]).fold(f32::MAX, f32::min);
        assert!(span < 2.0 * (PAGE_WIDTH + BOARD_OVERHANG) + 0.5, "{span}");
        // Turned over, the reverse faces the reader in each panel's place: its normals point the way
        // the obverse's did, and each panel's back is where its front was.
        let (over, _) = drawn(&book, 1.0, 1.0, 0.0);
        let n = |out: &[Vertex], back: bool| {
            out.iter().find(|v| v.a3[0] >= 3.0 && (v.a3[0] as usize >= 3 + m) == back).map(|v| rot.rotate(Vec2::new(v.a1[0], v.a1[2])).y)
        };
        assert!(n(&flat, false).expect("obverse") > 0.9 && n(&over, true).expect("reverse") > 0.9);
        let x_of = |out: &[Vertex], id: f32| out.iter().filter(|v| v.a3[0] == id).map(|v| xz(v).x).sum::<f32>() / 6.0;
        assert!((x_of(&flat, 3.0 + 5.0) - x_of(&over, 3.0 + (m + 5) as f32)).abs() < 0.05);
    }

    #[test]
    fn a_strip_with_fewer_pages_than_its_leaves_hold_ends_at_its_last_page() {
        let book = accordion(22, 10);
        let (out, counts) = drawn(&book, 1.0, 0.0, 39.0);
        assert_eq!(counts[0] as usize, 2 * 39 * 6 + 2 * 6);
        let faces = &out[..counts[0] as usize];
        assert!(faces.iter().all(|v| v.a3[0] < 3.0 || (v.a3[0] as usize) < 3 + 39 || (v.a3[0] as usize >= 3 + 40 && (v.a3[0] as usize) < 3 + 40 + 39)));
    }
}
