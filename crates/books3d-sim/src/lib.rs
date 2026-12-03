//! The page physics of a book, with no GPU or platform code: every host (the web builds, the native
//! libraries, the studio's tests) runs the same numbers.
//!
//! A book is a row of leaves bound at the spine. Each leaf is a chain of `NODES` points across its
//! width (see `leaf`), simulated in the book's cross-section on a fixed clock. A held leaf follows a
//! least-squares line through the pointer's recent samples; let go, it keeps that momentum, settles on
//! the side it was flung toward (or the nearer one), floats down on air drag and lands on its stack.
//! Leaves rest on the stack beneath them, so they pile instead of passing through each other.

mod clock;
mod leaf;
mod pointer;

use clock::Clock;
use glam::Vec2;
use leaf::Leaf;
pub use leaf::NODES;
use pointer::PointerTrack;

/// The feel. Units: a page is 1 wide; seconds; the page weighs 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Physics steps per second.
    pub hz: f32,
    /// Substeps per step (one constraint iteration each).
    pub substeps: u32,
    pub gravity: f32,
    /// Bending compliance per joint: higher is floppier paper.
    pub bend: f32,
    /// How firmly the binding holds the root's lean.
    pub root: f32,
    /// The root's lean toward its side at rest, in radians from upright.
    pub root_lean: f32,
    /// Velocity damping per second.
    pub damping: f32,
    /// Face-on air drag per second.
    pub air: f32,
    /// Compliance of the hand's hold (higher lags behind the pointer more softly).
    pub hold: f32,
    /// How fast the root swings toward the chosen side after release, per second.
    pub snap: f32,
    /// The binding's pull toward a leaf's side once let go, as an angular acceleration (rad/s²).
    pub turn: f32,
    /// Angular speed (rad/s) at the tip above which a release counts as a flick.
    pub flick: f32,
    /// Sheet thickness, as a fraction of the page width.
    pub thickness: f32,
    /// The width of the gutter curve, where the stack rises from the spine.
    pub gutter: f32,
    /// Sliding friction on the stack, 0 to 1.
    pub friction: f32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            hz: 120.0,
            substeps: 4,
            gravity: 30.0,
            bend: 0.0001,
            root: 0.02,
            root_lean: 1.2,
            damping: 0.6,
            air: 7.0,
            hold: 0.0005,
            snap: 5.0,
            turn: 14.0,
            flick: 2.0,
            thickness: 0.004,
            gutter: 0.12,
            friction: 0.3,
        }
    }
}

impl Params {
    /// The fields in a fixed order, for hosts that pass numbers (the web build, the C interface).
    /// `@books3d/core`'s `PARAM_KEYS` lists the same names in the same order.
    pub const FIELDS: usize = 15;

    pub fn to_array(&self) -> [f32; Self::FIELDS] {
        [
            self.hz,
            self.substeps as f32,
            self.gravity,
            self.bend,
            self.root,
            self.root_lean,
            self.damping,
            self.air,
            self.hold,
            self.snap,
            self.turn,
            self.flick,
            self.thickness,
            self.gutter,
            self.friction,
        ]
    }

    /// The fields from `to_array`'s order; missing or non-finite values keep the defaults.
    pub fn from_slice(v: &[f32]) -> Self {
        let mut a = Self::default().to_array();
        for (o, x) in a.iter_mut().zip(v) {
            if x.is_finite() {
                *o = *x;
            }
        }
        let [hz, substeps, gravity, bend, root, root_lean, damping, air, hold, snap, turn, flick, thickness, gutter, friction] = a;
        Self {
            hz: hz.clamp(30.0, 480.0),
            substeps: substeps.round().clamp(1.0, 16.0) as u32,
            gravity,
            bend: bend.max(0.0),
            root: root.max(0.0),
            root_lean,
            damping: damping.max(0.0),
            air: air.max(0.0),
            hold: hold.max(0.0),
            snap: snap.max(0.0),
            turn: turn.max(0.0),
            flick: flick.max(0.0),
            thickness: thickness.max(1e-5),
            gutter: gutter.max(1e-3),
            friction: friction.clamp(0.0, 1.0),
        }
    }
}

/// Speed (page widths per second) under which a leaf counts as still, and for how long before it sleeps.
const SLEEP_SPEED: f32 = 0.02;
/// A board's thickness, in sheets.
const BOARD_SHEETS: f32 = 6.0;
const SLEEP_AFTER: f32 = 0.25;

struct Hold {
    leaf: usize,
    node: usize,
}

/// A turn the book makes on its own (`flip`): a hand's path, so it moves like a hand's turn.
struct Script {
    leaf: usize,
    start: f64,
    from: Vec2,
    dir: f32,
}

const SCRIPT_SECONDS: f64 = 0.42;

pub struct Book {
    pub params: Params,
    leaves: Vec<Leaf>,
    /// Leaves under a stack's top: the book's body beyond the turnable leaves, per side.
    body: f32,
    /// The height of the binding, where every leaf's root is held.
    root: f32,
    clock: Clock,
    hold: Option<Hold>,
    track: PointerTrack,
    script: Option<Script>,
}

impl Book {
    /// A book of `leaves` turnable leaves, open at `open` (that many leaves on the left), on a body of
    /// `body` sheets per side. `boards`: whether the first and last leaves are covers (stiffer).
    pub fn new(leaves: usize, open: usize, body: f32, boards: bool, params: Params) -> Self {
        let root = binding(body, params.thickness);
        let leaves = (0..leaves)
            .map(|i| {
                let board = boards && (i == 0 || i + 1 == leaves);
                Leaf::new(Vec2::new(0.0, root), if i < open { -1.0 } else { 1.0 }, if board { 30.0 } else { 1.0 })
            })
            .collect();
        let mut book = Self { leaves, body, root, clock: Clock::new(f64::from(params.hz)), params, hold: None, track: PointerTrack::default(), script: None };
        book.settle();
        book
    }

    /// Lays every leaf down on its side before the first frame (as if it had been sitting there).
    fn settle(&mut self) {
        // Start each leaf from where it is bound (a board's hinge is off the spine's middle).
        for i in 0..self.leaves.len() {
            let tops = [self.stack_under(i, 1.0), self.stack_under(i, -1.0)];
            let root = self.root_of(i, tops);
            let l = &self.leaves[i];
            self.leaves[i] = Leaf::new(root, l.side, l.stiffness);
        }
        for _ in 0..(2.0 * self.params.hz) as u32 {
            self.step(0.0);
        }
        for l in &mut self.leaves {
            l.vel = [Vec2::ZERO; NODES];
            l.last = l.pos;
            l.asleep = true;
        }
        let tops: Vec<f32> = (0..self.leaves.len()).map(|i| self.stack_under(i, self.leaves[i].side)).collect();
        for (l, top) in self.leaves.iter_mut().zip(tops) {
            l.slept_on = top;
        }
    }

    pub fn leaf_count(&self) -> usize {
        self.leaves.len()
    }

    /// How many leaves lie (or are heading) left: the page the book is open at.
    pub fn opened(&self) -> usize {
        self.leaves.iter().filter(|l| l.side < 0.0).count()
    }

    /// A leaf's thickness, in sheets.
    fn sheets(&self, j: usize) -> f32 {
        if self.leaves[j].stiffness > 1.0 {
            BOARD_SHEETS
        } else {
            1.0
        }
    }

    /// How far over leaf `j` is, 0 (right) to 1 (left), from where its edge points.
    fn turned(&self, j: usize) -> f32 {
        let tip = self.leaves[j].tip();
        // An edge drooping below its root still counts as lying on its side.
        let a = tip.y.max(0.0).atan2(tip.x);
        (1.0 - a.cos()) * 0.5
    }

    /// The block's sheets on `side`: the body follows the leaves, so as pages turn the right stack
    /// thins and the left one grows, continuously.
    fn body_on(&self, side: f32) -> f32 {
        let n = self.leaves.len().max(1) as f32;
        let left = (0..self.leaves.len()).map(|j| self.turned(j)).sum::<f32>() / n;
        self.body * if side > 0.0 { 1.0 - left } else { left }
    }

    /// Whether leaf `i` is the board at the bottom of `side`'s stack (under the block).
    fn bottom_board(&self, i: usize, side: f32) -> bool {
        self.leaves[i].stiffness > 1.0 && if side > 0.0 { i + 1 == self.leaves.len() } else { i == 0 }
    }

    /// The height of the stack under leaf `i` on `side` (to the middle of the leaf's own thickness):
    /// the leaves beneath it there, and the block unless it is the bottom board.
    fn stack_under(&self, i: usize, side: f32) -> f32 {
        let beneath: f32 =
            if side > 0.0 { i + 1..self.leaves.len() } else { 0..i }.filter(|&j| self.leaves[j].over() * side > 0.0).map(|j| self.sheets(j)).sum();
        let block = if self.bottom_board(i, side) { 0.0 } else { self.body_on(side) };
        (beneath + block + 0.5 * self.sheets(i)) * self.params.thickness
    }

    /// Where leaf `i` is bound, given its stack heights (`tops`: right, left). Paper is sewn in at the
    /// binding. A board hinges at the spine's edge (half the block's thickness out from the middle), at
    /// the surface of the stack it lies on, so as it turns its hinge swings round the spine from the top
    /// of one stack to the bottom of the other.
    fn root_of(&self, i: usize, tops: [f32; 2]) -> Vec2 {
        if self.leaves[i].stiffness <= 1.0 {
            return Vec2::new(0.0, self.root);
        }
        let f = self.turned(i);
        let edge = 0.5 * self.body * self.params.thickness;
        Vec2::new(mix(edge, -edge, f), mix(tops[0], tops[1], f))
    }

    /// The block on `side`: the heights of its bottom and top (the bottom board, if there, is under it).
    pub fn block(&self, side: f32) -> (f32, f32) {
        let k = self.leaves.len();
        let board = if side > 0.0 { k.checked_sub(1) } else { (k > 0).then_some(0) };
        let base = board.filter(|&b| self.bottom_board(b, side) && self.leaves[b].over() * side > 0.0).map_or(0.0, |b| self.sheets(b));
        let t = self.params.thickness;
        (base * t, (base + self.body_on(side)) * t)
    }

    /// The height of the stack beneath leaf `i` at `x`, rising out of the gutter.
    pub fn ground(&self, i: usize, x: f32) -> f32 {
        let side = if x >= 0.0 { 1.0 } else { -1.0 };
        gutter(self.root, self.stack_under(i, side), x, self.params.gutter)
    }

    /// The height of the binding (every leaf's root).
    pub fn binding(&self) -> f32 {
        self.root
    }

    /// The height of a side's stack top (the topmost resting leaf's surface).
    pub fn stack_height(&self, side: f32) -> f32 {
        let leaves: f32 = (0..self.leaves.len()).filter(|&j| self.leaves[j].over() * side > 0.0).map(|j| self.sheets(j)).sum();
        (leaves + self.body_on(side)) * self.params.thickness
    }

    /// The leaf a press at `x` (cross-section, on the book) takes hold of: the highest leaf over that
    /// side at that point, so a leaf in the air is caught before the stack under it.
    pub fn pick(&self, x: f32) -> Option<usize> {
        let side = if x >= 0.0 { 1.0 } else { -1.0 };
        self.leaves
            .iter()
            .enumerate()
            .filter(|(_, l)| l.over() * side > 0.0)
            .max_by(|(ia, a), (ib, b)| {
                let ha = height_at(a, x);
                let hb = height_at(b, x);
                // Equal heights (a resting stack): the top of the stack is the lowest index on the
                // right, the highest on the left.
                ha.total_cmp(&hb).then(if side > 0.0 { ib.cmp(ia) } else { ia.cmp(ib) })
            })
            .map(|(i, _)| i)
    }

    /// Takes hold of leaf `leaf` at `u` across its width (0 spine, 1 edge), pointer at `p`, time `t` (s).
    pub fn grab(&mut self, leaf: usize, u: f32, t: f64, p: Vec2) {
        if leaf >= self.leaves.len() {
            return;
        }
        self.script = None;
        let node = ((u.clamp(0.0, 1.0) * (NODES - 1) as f32).round() as usize).max(NODES / 4);
        self.hold = Some(Hold { leaf, node });
        self.track.clear();
        self.track.push(t, p);
        let l = &mut self.leaves[leaf];
        l.asleep = false;
        l.quiet = 0.0;
    }

    pub fn drag(&mut self, t: f64, p: Vec2) {
        if self.hold.is_some() {
            self.track.push(t, p);
        }
    }

    /// Lets go at time `t` (s). Returns the side the leaf will settle on.
    pub fn release(&mut self, t: f64) -> Option<f32> {
        let hold = self.hold.take()?;
        let _ = t;
        let flick = self.params.flick;
        let l = &mut self.leaves[hold.leaf];
        let tip = l.tip();
        let v = l.vel[NODES - 1];
        // Angular speed about the spine, positive turning right-to-left.
        let omega = tip.perp_dot(v) / tip.length_squared().max(1e-6);
        let angle = tip.y.atan2(tip.x);
        l.side = if omega > flick {
            -1.0
        } else if omega < -flick {
            1.0
        } else if angle > std::f32::consts::FRAC_PI_2 {
            -1.0
        } else {
            1.0
        };
        Some(l.side)
    }

    /// Turns the top leaf: `dir` > 0 forward (right to left), < 0 back. Returns whether a leaf turns.
    pub fn flip(&mut self, dir: f32, now: f64) -> bool {
        if self.hold.is_some() {
            return false;
        }
        let from = if dir > 0.0 { 1.0 } else { -1.0 };
        // The top of the stack being turned from: the first leaf still on the right, or the last on the left.
        let leaf = if from > 0.0 { self.leaves.iter().position(|l| l.side > 0.0) } else { self.leaves.iter().rposition(|l| l.side < 0.0) };
        let Some(leaf) = leaf else { return false };
        let l = &mut self.leaves[leaf];
        l.asleep = false;
        l.quiet = 0.0;
        l.side = -from;
        self.track.clear();
        self.script = Some(Script { leaf, start: now, from: l.tip(), dir: from });
        self.hold = Some(Hold { leaf, node: NODES - 1 });
        true
    }

    /// Runs the physics up to `now` (seconds). Returns whether anything is still moving.
    pub fn advance(&mut self, now: f64) -> bool {
        let steps = self.clock.advance(now);
        let h = self.clock.step();
        for k in 0..steps {
            let t = self.clock.sim_time() - f64::from(steps - 1 - k) * h;
            self.run_script(t);
            self.step(t);
        }
        self.hold.is_some() || self.leaves.iter().any(|l| !l.asleep)
    }

    fn run_script(&mut self, t: f64) {
        let Some(s) = &self.script else { return };
        let u = ((t - s.start) / SCRIPT_SECONDS).clamp(0.0, 1.0) as f32;
        // Up and over along an arc, eased, then let go most of the way across so the leaf lands on its own.
        let e = u * u * (3.0 - 2.0 * u);
        let a0 = s.from.y.atan2(s.from.x.abs());
        let a = a0 + e * (std::f32::consts::PI * 0.82 - a0);
        let r = s.from.length() * (1.0 - 0.12 * (std::f32::consts::PI * e).sin());
        let p = Vec2::new(a.cos() * r * s.dir, self.root + a.sin() * r);
        self.track.push(t, p);
        if u >= 1.0 {
            let (leaf, side) = (s.leaf, -s.dir);
            self.script = None;
            self.hold = None;
            self.leaves[leaf].side = side;
        }
    }

    fn step(&mut self, t: f64) {
        let p = self.params;
        for l in &mut self.leaves {
            l.last = l.pos;
        }
        // Stack heights under each leaf, from where the others are now. A sleeping leaf whose stack
        // changed (a leaf left it or landed on it) wakes up to settle again.
        let n = self.leaves.len();
        let tops: Vec<[f32; 2]> = (0..n).map(|i| [self.stack_under(i, 1.0), self.stack_under(i, -1.0)]).collect();
        let roots: Vec<Vec2> = (0..n).map(|i| self.root_of(i, tops[i])).collect();
        for (l, top) in self.leaves.iter_mut().zip(&tops) {
            let now = if l.side > 0.0 { top[0] } else { top[1] };
            if l.asleep && (now - l.slept_on).abs() > 1e-6 {
                l.asleep = false;
                l.quiet = 0.0;
            }
        }
        let target = match &self.hold {
            Some(_) => self.track.at(t).map(|(pos, _)| pos),
            None => None,
        };
        let held = self.hold.as_ref().map(|h| (h.leaf, h.node));
        let hs = (1.0 / f64::from(p.hz) / f64::from(p.substeps.max(1))) as f32;
        let h2 = hs * hs;
        let width = p.gutter;
        for (i, l) in self.leaves.iter_mut().enumerate() {
            if l.asleep {
                continue;
            }
            l.pos[0] = roots[i];
            let root = roots[i].y;
            let holding = held.filter(|h| h.0 == i);
            let goal = if holding.is_some() { 0.0 } else { l.side };
            l.lean += (goal - l.lean) * (1.0 - (-p.snap / p.hz).exp());
            let top = tops[i];
            let ground = |x: f32| {
                let top = if x >= 0.0 { top[0] } else { top[1] };
                gutter(root.min(top), top, x, width)
            };
            for _ in 0..p.substeps.max(1) {
                l.begin_substep(p.gravity, if holding.is_some() { 0.0 } else { p.turn }, p.damping, p.air, hs);
                l.solve(p.bend, p.root, p.root_lean, h2);
                if let (Some((_, node)), Some(target)) = (holding, target) {
                    l.hold(node, target, p.hold, h2);
                }
                l.collide(&ground, p.friction);
                l.stretch();
                l.collide(&ground, p.friction);
                l.end_substep(hs);
            }
            // Still means not visibly moving: resting contact keeps a little velocity that the stack
            // cancels every substep, so judge by how far the nodes went this step.
            let moved = l.pos.iter().zip(&l.last).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max) * p.hz;
            if holding.is_some() || moved > SLEEP_SPEED {
                l.quiet = 0.0;
            } else {
                l.quiet += 1.0 / p.hz;
                if l.quiet > SLEEP_AFTER {
                    l.asleep = true;
                    l.vel = [Vec2::ZERO; NODES];
                    l.slept_on = if l.side > 0.0 { top[0] } else { top[1] };
                }
            }
        }
    }

    /// Leaf `i`'s nodes for drawing, blended between the last two steps.
    pub fn nodes(&self, i: usize, out: &mut [Vec2; NODES]) {
        let a = self.clock.alpha();
        let l = &self.leaves[i];
        for (k, o) in out.iter_mut().enumerate() {
            *o = l.last[k].lerp(l.pos[k], a);
        }
    }

    pub fn is_held(&self) -> bool {
        self.hold.is_some() && self.script.is_none()
    }

    /// The leaf in the hand or turning on its own, else the last to move.
    pub fn active(&self) -> Option<usize> {
        self.hold.as_ref().map(|h| h.leaf).or_else(|| self.leaves.iter().position(|l| !l.asleep))
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The binding holds the leaves at mid-block (half the body lies on each side when the book is open
/// at the middle), below the stacks' tops, so the leaves dip into the gutter.
fn binding(body: f32, thickness: f32) -> f32 {
    body * thickness * 0.4
}

/// The stack's surface at `x`: the binding's height at the spine, easing up to `top` over `width`.
pub fn gutter(root: f32, top: f32, x: f32, width: f32) -> f32 {
    let s = (x.abs() / width).min(1.0);
    root + (top - root) * s * s * (3.0 - 2.0 * s)
}

/// The height of leaf `l` above `x`, or below everything when it doesn't reach that far.
fn height_at(l: &Leaf, x: f32) -> f32 {
    l.pos.windows(2).filter(|w| (w[0].x - x) * (w[1].x - x) <= 0.0).map(|w| w[0].y.max(w[1].y)).fold(f32::NEG_INFINITY, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn length(b: &Book, i: usize) -> f32 {
        let mut n = [Vec2::ZERO; NODES];
        b.nodes(i, &mut n);
        n.windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    fn run(b: &mut Book, from: f64, to: f64, fps: f64) -> f64 {
        let mut t = from;
        while t < to {
            t = (t + 1.0 / fps).min(to);
            b.advance(t);
        }
        t
    }

    #[test]
    fn params_round_trip() {
        let p = Params { bend: 0.01, substeps: 6, ..Params::default() };
        assert_eq!(Params::from_slice(&p.to_array()), p);
        assert_eq!(Params::from_slice(&[]), Params::default());
    }

    #[test]
    fn a_new_book_lies_flat_and_still() {
        let b = Book::new(6, 2, 40.0, true, Params::default());
        let mut n = [Vec2::ZERO; NODES];
        for i in 0..6 {
            b.nodes(i, &mut n);
            let side = if i < 2 { -1.0 } else { 1.0 };
            assert!(n[NODES - 1].x * side > 0.9, "leaf {i} reaches across: {}", n[NODES - 1]);
            assert!(n[NODES - 1].y < 0.05 + b.stack_height(side), "leaf {i} lies down: {}", n[NODES - 1]);
            assert!(n.iter().all(|p| p.y >= -1e-4), "leaf {i} above the base");
        }
        assert_eq!(b.opened(), 2);
    }

    #[test]
    fn a_flip_turns_the_top_leaf_and_settles() {
        let mut b = Book::new(6, 0, 40.0, true, Params::default());
        b.advance(0.0);
        assert!(b.flip(1.0, 0.0));
        let mut t = 0.0;
        let mut still_at = None;
        while t < 6.0 {
            t += 1.0 / 60.0;
            if !b.advance(t) {
                still_at = Some(t);
                break;
            }
        }
        assert_eq!(b.opened(), 1);
        let mut n = [Vec2::ZERO; NODES];
        b.nodes(0, &mut n);
        assert!(n[NODES - 1].x < -0.9, "turned over: {}", n[NODES - 1]);
        assert!(still_at.is_some_and(|t| t < 4.0), "came to rest: {still_at:?}");
        assert!((length(&b, 0) - 1.0).abs() < 0.005, "inextensible: {}", length(&b, 0));
    }

    #[test]
    fn the_same_turn_at_any_frame_rate() {
        let pose = |fps: f64| {
            let mut b = Book::new(4, 0, 20.0, false, Params::default());
            b.advance(0.0);
            b.flip(1.0, 0.0);
            run(&mut b, 0.0, 0.5, fps);
            // Every run ends on a frame at exactly 0.5 s.
            let mut n = [Vec2::ZERO; NODES];
            b.nodes(0, &mut n);
            n
        };
        let a = pose(60.0);
        for fps in [120.0, 144.0, 30.0] {
            let b = pose(fps);
            let diff = a.iter().zip(&b).map(|(p, q)| p.distance(*q)).fold(0.0, f32::max);
            assert!(diff < 1e-3, "{fps} fps differs by {diff}");
        }
    }

    #[test]
    fn a_flick_carries_the_leaf_over() {
        let mut b = Book::new(4, 0, 20.0, false, Params::default());
        b.advance(0.0);
        let leaf = b.pick(0.8).unwrap();
        assert_eq!(leaf, 0);
        // A quick drag from the edge up toward the spine, let go before it's upright.
        b.grab(leaf, 1.0, 0.0, Vec2::new(0.98, 0.02));
        let mut t = 0.0;
        while t < 0.12 {
            t += 1.0 / 120.0;
            let u = (t / 0.12) as f32;
            b.drag(t, Vec2::new(0.98 - 0.7 * u, 0.02 + 0.45 * u));
            b.advance(t);
        }
        assert_eq!(b.release(t), Some(-1.0), "a flick toward the spine turns the page");
        run(&mut b, t, t + 4.0, 60.0);
        assert_eq!(b.opened(), 1);
    }

    #[test]
    fn a_fast_flick_does_not_crease_the_page() {
        let mut b = Book::new(10, 3, 60.0, true, Params::default());
        b.advance(0.0);
        let leaf = b.pick(0.8).unwrap();
        b.grab(leaf, 0.9, 0.0, Vec2::new(0.88, 0.25));
        let mut t = 0.0;
        while t < 0.15 {
            t += 1.0 / 120.0;
            let u = (t / 0.15) as f32;
            b.drag(t, Vec2::new(0.88 - 0.9 * u, 0.25 + 0.4 * u));
            b.advance(t);
        }
        b.release(t);
        let mut worst = 0;
        let mut n = [Vec2::ZERO; NODES];
        while t < 3.0 {
            t += 1.0 / 120.0;
            b.advance(t);
            b.nodes(leaf, &mut n);
            // Places where the bend changes direction: the gutter's S-curve has two, a creased
            // (accordion) page many more.
            let a: Vec<f32> = n.windows(3).map(|w| (w[1] - w[0]).angle_to(w[2] - w[1])).filter(|a| a.abs() > 0.03).collect();
            worst = worst.max(a.windows(2).filter(|p| p[0] * p[1] < 0.0).count());
        }
        assert!(worst <= 5, "{worst} changes of bend direction");
        assert_eq!(b.opened(), 4);
    }

    #[test]
    fn a_slow_drag_released_early_falls_back() {
        let mut b = Book::new(4, 0, 20.0, false, Params::default());
        b.advance(0.0);
        b.grab(0, 1.0, 0.0, Vec2::new(0.98, 0.02));
        let mut t = 0.0;
        while t < 1.0 {
            t += 1.0 / 60.0;
            let u = t as f32;
            b.drag(t, Vec2::new(0.98 - 0.2 * u, 0.02 + 0.3 * u));
            b.advance(t);
        }
        // Hold still so the release carries no speed.
        while t < 1.3 {
            t += 1.0 / 60.0;
            b.drag(t, Vec2::new(0.78, 0.32));
            b.advance(t);
        }
        assert_eq!(b.release(t), Some(1.0));
        run(&mut b, t, t + 4.0, 60.0);
        assert_eq!(b.opened(), 0);
    }
}
