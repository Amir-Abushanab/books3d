//! One leaf as a chain of nodes across its width, in the book's cross-section: x runs from the spine
//! to the right-hand stack, y is height above the book's base, a page is 1 wide, and the root node is
//! pinned in the binding. Constraints are XPBD (Macklin, Müller and Chentanez 2016) solved with
//! one iteration per substep ("Small Steps in Physics Simulation", Macklin et al. 2019), so stiffness
//! is set by compliance and doesn't change with the step rate or an iteration count.

use glam::Vec2;

/// Nodes per leaf. The renderer reads them as 33 control points of a cubic Hermite curve.
pub const NODES: usize = 33;
/// Rest length of one segment.
pub(crate) const SEG: f32 = 1.0 / (NODES - 1) as f32;
/// Inverse mass of a node: the page weighs 1 in all.
const W: f32 = NODES as f32;
/// Joints out of the spine that bend like paper even on a board (a cover's hinge).
const HINGE: usize = 2;

pub(crate) struct Leaf {
    pub(crate) pos: [Vec2; NODES],
    pub(crate) vel: [Vec2; NODES],
    /// Positions at the start of the substep (velocities come from the move).
    start: [Vec2; NODES],
    /// Nodes the stack pushed up this substep.
    contact: [bool; NODES],
    /// Positions at the previous fixed step, for the renderer's blend.
    pub(crate) last: [Vec2; NODES],
    /// The side the leaf is heading for or resting on: +1 right, -1 left.
    pub(crate) side: f32,
    /// The root's current lean, -1 (left) to 1 (right); eases toward `side`, or 0 while held.
    pub(crate) lean: f32,
    pub(crate) asleep: bool,
    /// Seconds spent below the sleep speed.
    pub(crate) quiet: f32,
    /// The stack height under the leaf when it fell asleep (a change wakes it).
    pub(crate) slept_on: f32,
    /// Bending stiffness multiplier (covers are boards, not paper).
    pub(crate) stiffness: f32,
}

impl Leaf {
    /// A leaf bound at `root` (in the spine), lying out toward `side`.
    pub(crate) fn new(root: Vec2, side: f32, stiffness: f32) -> Self {
        let a = if side > 0.0 { 0.05 } else { std::f32::consts::PI - 0.05 };
        let dir = Vec2::from_angle(a);
        let pos = std::array::from_fn(|i| root + dir * (i as f32 * SEG));
        Self {
            pos,
            vel: [Vec2::ZERO; NODES],
            start: pos,
            contact: [false; NODES],
            last: pos,
            side,
            lean: side,
            asleep: false,
            quiet: 0.0,
            slept_on: 0.0,
            stiffness,
        }
    }

    /// Forces for one substep of `h` seconds: gravity, the turn toward the leaf's side (an angular
    /// acceleration `turn` about the spine, in rad/s²; 0 while held), damping and air drag.
    pub(crate) fn begin_substep(&mut self, gravity: f32, turn: f32, damping: f32, air: f32, h: f32) {
        let keep = (-damping * h).exp();
        let air_keep = (-air * h).exp();
        for i in 1..NODES {
            let mut v = self.vel[i];
            v.y -= gravity * h;
            // Like the spine's spring in a real binding: it carries a leaf over the top toward its side.
            // On the stack it only presses the leaf down, like a little more gravity.
            v -= (self.pos[i] - self.pos[0]).perp() * (self.side * turn * h);
            // Air resists a sheet moving face-on far more than edge-on: damp the velocity along the
            // page's normal. This is what lets a released page float down instead of dropping.
            let t = (self.pos[(i + 1).min(NODES - 1)] - self.pos[i - 1]).normalize_or_zero();
            let n = t.perp();
            v -= n * (v.dot(n) * (1.0 - air_keep));
            self.vel[i] = v * keep;
        }
        self.start = self.pos;
        self.contact = [false; NODES];
        for i in 1..NODES {
            self.pos[i] += self.vel[i] * h;
        }
    }

    pub(crate) fn end_substep(&mut self, h: f32) {
        for i in 1..NODES {
            self.vel[i] = (self.pos[i] - self.start[i]) / h;
            // Contact is inelastic: being pushed out of the stack (a leaf landing under this one, a
            // pose that started too low) must not launch the node.
            if self.contact[i] {
                self.vel[i].y = self.vel[i].y.min(0.0);
            }
        }
    }

    /// Bending: each node held to the midpoint of its neighbours (a discrete curvature, so the sheet
    /// pushes back in proportion to how much it is bent, small bends included), then a board's
    /// rigidity, then the root's lean in the gutter.
    pub(crate) fn solve(&mut self, bend_compliance: f32, root_compliance: f32, root_lean: f32, h2: f32) {
        for i in 1..NODES - 1 {
            let wa = if i == 1 { 0.0 } else { W };
            // A board is stiff except at its hinge, the first couple of joints out of the spine.
            let stiffness = if i <= HINGE { 1.0 } else { self.stiffness };
            curvature(&mut self.pos, i, wa, bend_compliance / stiffness / h2);
        }
        // A board is rigid past its hinge: chords as long as the arcs they span hold it straight.
        if self.stiffness > 1.0 {
            let mid = (HINGE + NODES - 1) / 2;
            for (a, b) in [(HINGE, NODES - 1), (HINGE, mid), (mid, NODES - 1)] {
                distance(&mut self.pos, a, b, W, W, (b - a) as f32 * SEG, 0.0);
            }
        }
        // The root leaves the binding pointing up, leaning toward its side: rotate the first segment
        // about the pinned root node toward that angle (a step of at most 0.2 rad, so a far-off lean
        // eases in rather than kicking).
        let e = self.pos[1] - self.pos[0];
        let theta = Vec2::Y.angle_to(e);
        // A board's hinge lies flat; paper rises out of the sewing before it curves over.
        let lean = if self.stiffness > 1.0 { std::f32::consts::FRAC_PI_2 } else { root_lean };
        let c = wrap(theta + self.lean * lean).clamp(-0.2, 0.2);
        let g = e.perp() / e.length_squared();
        let d = -c / (W * g.length_squared() + root_compliance / h2);
        self.pos[1] += g * (W * d);
    }

    /// Inextensibility as XPBD distance constraints, swept out and back so neither end dominates.
    /// (Follow-the-leader, exact in one pass, treats the root as infinitely heavy: it fought a hand
    /// holding the edge and folded fast drags into creases.)
    pub(crate) fn stretch(&mut self) {
        for i in 0..NODES - 1 {
            distance(&mut self.pos, i, i + 1, if i == 0 { 0.0 } else { W }, W, SEG, 0.0);
        }
        for i in (0..NODES - 1).rev() {
            distance(&mut self.pos, i, i + 1, if i == 0 { 0.0 } else { W }, W, SEG, 0.0);
        }
    }

    /// Holds node `k` to `target` with a soft spring (compliance `c`).
    pub(crate) fn hold(&mut self, k: usize, target: Vec2, c: f32, h2: f32) {
        let d = self.pos[k] - target;
        let len = d.length();
        if len < 1e-7 {
            return;
        }
        let dl = -len / (W + c / h2);
        self.pos[k] += d / len * (W * dl);
    }

    /// Keeps every node on or above the stack under the leaf, with a little sliding friction.
    pub(crate) fn collide(&mut self, ground: &impl Fn(f32) -> f32, friction: f32) {
        for i in 1..NODES {
            let g = ground(self.pos[i].x);
            if self.pos[i].y < g {
                self.pos[i].y = g;
                self.contact[i] = true;
                self.pos[i].x += (self.start[i].x - self.pos[i].x) * friction;
            }
        }
    }

    /// The free edge, from the root.
    pub(crate) fn tip(&self) -> Vec2 {
        self.pos[NODES - 1] - self.pos[0]
    }

    /// Which side the leaf is over now: where its middle is.
    pub(crate) fn over(&self) -> f32 {
        if self.pos[NODES / 2].x >= 0.0 {
            1.0
        } else {
            -1.0
        }
    }
}

fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// XPBD constraint holding node `i` at the midpoint of its neighbours (C = |p_i - (p_{i-1} + p_{i+1})/2|),
/// the left neighbour's inverse mass `wa` (0 when it is the pinned root).
fn curvature(p: &mut [Vec2; NODES], i: usize, wa: f32, alpha: f32) {
    let d = p[i] - (p[i - 1] + p[i + 1]) * 0.5;
    let c = d.length();
    if c < 1e-9 {
        return;
    }
    let n = d / c;
    let dl = -c / (W + 0.25 * wa + 0.25 * W + alpha);
    p[i] += n * (W * dl);
    p[i - 1] -= n * (0.5 * wa * dl);
    p[i + 1] -= n * (0.5 * W * dl);
}

/// XPBD distance constraint between nodes `a` and `b`, at most `rest` apart (bending only pushes out).
fn distance(p: &mut [Vec2; NODES], a: usize, b: usize, wa: f32, wb: f32, rest: f32, alpha: f32) {
    let d = p[b] - p[a];
    let len = d.length();
    if len < 1e-9 {
        return;
    }
    let n = d / len;
    let dl = -(len - rest) / (wa + wb + alpha);
    p[a] -= n * (wa * dl);
    p[b] += n * (wb * dl);
}
