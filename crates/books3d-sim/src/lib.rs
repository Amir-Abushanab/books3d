//! The page physics of an open book, with no GPU or platform code: every host (the web builds, native
//! stills, the tests) runs the same numbers.
//!
//! There is no cloth solver. A small window of live leaves each carry a scalar spine angle (0 lying
//! on the right, π on the left) driven by damped one-dimensional dynamics with snap targets. Each
//! frame a leaf's shape across the page is recomputed from that angle as an analytic curve (`curve`):
//! the curve's sweep is a smooth function of the eased angle, so the page rolls from the gutter while
//! its outer part stays nearly flat. The two page blocks and the boards beneath them are posed by the
//! same curve maths. A drag curl, a roll about a pivot line near the fore-edge, is added on top in the
//! vertex shader from the uniforms each leaf computes here.
//!
//! Time: hosts call `step` once per rendered frame with the frame's `dt` (clamped to 0.05 s). The
//! constants are per 60 Hz frame and are applied through `fdt = 60·dt`, so the feel is the same at
//! any refresh rate.
//!
//! Frame: every position here is in the page frame (the "chain frame"): x across the page from the
//! spine (the fore-edge of a flat right page at x = `PAGE_WIDTH`), y through the stack (toward the
//! reader when the book lies open at its first page), the page's height along the third axis. The
//! whole frame turns by `frame_yaw` about the spine as reading progresses (see `Book::frame_yaw`).

mod curve;
mod leaf;
mod params;

pub use curve::{clamp01, front_relax, integrate, lerp_exp, smooth_damp, smoothstep, smoothstep01, thin_ramp, Curve, Thin};
use glam::Vec2;
use leaf::ease_pf;
pub use leaf::{CurlUniforms, LiveLeaf, NODES};
pub use params::Params;
use std::f32::consts::{FRAC_PI_2, PI};

/// Live leaves at most.
pub const WINDOW: usize = 6;
/// Turned leaves kept live behind the reading position.
const LOOK_BEHIND: usize = 2;
/// A page's size in scene units.
pub const PAGE_WIDTH: f32 = 15.6 * 0.96 + 0.07;
pub const PAGE_HEIGHT: f32 = 21.45 * 1.07;
/// One leaf's share of the stack before the thickness factor.
pub const LEAF_STEP: f32 = 0.0234;
/// The two faces of a leaf sit this far either side of its curve (along the stack normal).
pub const FACE_OFFSET: f32 = 0.0035;
/// The reference book's thickness: a design's thickness is taken relative to it.
pub const MODEL_THICKNESS: f32 = 3.374;
/// Profile nodes across a page block and a board.
pub const BLOCK_NODES: usize = 49;
pub const COVER_NODES: usize = BLOCK_NODES + 1;
/// Board thickness, its gap to the block, and how far it reaches past the fore-edge, head and foot.
pub const BOARD: f32 = 0.17;
pub const BOARD_GAP: f32 = 0.05;
pub const BOARD_OVERHANG: f32 = 0.35;
/// Half a leaf step: how far the leaf under the cursor rises.
const CURSOR_LIFT: f32 = 0.0117;
/// The board hinge's chain gain over five bones falling off by 0.8 each: (1 − 0.8⁵)/(1 − 0.8).
const CHAIN_GAIN: f32 = 3.3616;
/// The page frame's yaw at the end of the book: 95% of the back board's swing, 2·28° at the root.
const FRAME_GAIN: f32 = 0.95 * CHAIN_GAIN * 56.0 * PI / 180.0;

/// Where a pointer is over the open book: which half (left of the spine on screen), U from the spine
/// (0) to the fore-edge (1) and V from the foot (0) to the head (1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub left: bool,
    pub u: f32,
    pub v: f32,
}

/// The pointer over the canvas, between presses: its position (normalised device coordinates) and
/// what it is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hover {
    pub ndc: Vec2,
    pub hit: Option<Hit>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Idle,
    /// Pressed while leaves were in the air: they brake until a leaf is picked.
    Brake {
        x0: f32,
        y0: f32,
        t0: f64,
        left: bool,
        max_move: f32,
    },
    /// Holding leaf `leaf`.
    Drag {
        leaf: usize,
        x0: f32,
        y0: f32,
        angle0: f32,
        last_x: f32,
        max_move: f32,
        snap_before: Option<f32>,
        left_half: bool,
    },
}

/// A static page block: leaves `lo..hi` as one mesh, with its top, middle and bottom surfaces.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub lo: usize,
    pub hi: usize,
    /// The surface facing the reader when the block lies flat, its middle, and the one on the board.
    pub layers: [[Vec2; BLOCK_NODES]; 3],
}

/// A board under a block: its inside (toward the pages) and outside faces, from the spine to past the
/// fore-edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    pub inner: [Vec2; COVER_NODES],
    pub outer: [Vec2; COVER_NODES],
}

pub struct Book {
    pub params: Params,
    leaf_count: usize,
    /// The design's thickness over the reference book's.
    thickness: f32,
    /// The reading index: leaves lying on the left.
    split: usize,
    requested: Option<usize>,
    direction: i32,
    leaves: Vec<LiveLeaf>,
    page_changed: bool,
    last_dragged: Option<usize>,
    fired: bool,
    drop_start: Option<f64>,
    drop_scale: [f32; WINDOW],
    tip_fold: [f32; WINDOW],
    /// Page progress of the open timeline (1: open).
    open: f32,
    eased: f32,
    push: f32,
    push_side: f32,
    push_from: f32,
    push_target: f32,
    push_flip_at: f64,
    frame_yaw: f32,
    grip: Grip,
    cooldown_until: f64,
    hover: Option<Hover>,
    now: f64,
    instant: bool,
    blocks: [Block; 2],
    covers: [Cover; 2],
    moving: bool,
}

impl Book {
    /// A book of `leaf_count` leaves (at least 2) open at `split`, `thickness` relative to the
    /// reference book.
    pub fn new(leaf_count: usize, split: usize, thickness: f32, params: Params) -> Self {
        let leaf_count = leaf_count.max(2);
        let split = split.min(leaf_count - 1);
        let empty_block = Block { lo: 0, hi: 0, layers: [[Vec2::ZERO; BLOCK_NODES]; 3] };
        let empty_cover = Cover { inner: [Vec2::ZERO; COVER_NODES], outer: [Vec2::ZERO; COVER_NODES] };
        let mut book = Self {
            params,
            leaf_count,
            thickness: thickness.max(0.05),
            split,
            requested: None,
            direction: 1,
            leaves: Vec::new(),
            page_changed: false,
            last_dragged: None,
            fired: false,
            drop_start: None,
            drop_scale: [0.0; WINDOW],
            tip_fold: [0.0; WINDOW],
            open: 1.0,
            eased: 0.0,
            push: 0.0,
            push_side: 0.0,
            push_from: 0.0,
            push_target: 0.0,
            push_flip_at: f64::NEG_INFINITY,
            frame_yaw: 0.0,
            grip: Grip::Idle,
            cooldown_until: f64::NEG_INFINITY,
            hover: None,
            now: 0.0,
            instant: false,
            blocks: [empty_block.clone(), empty_block],
            covers: [empty_cover.clone(), empty_cover],
            moving: false,
        };
        let w = WINDOW.min(leaf_count);
        let first = book.window_first();
        book.leaves = (first..first + w).map(|leaf| LiveLeaf::new(leaf, if leaf < split { PI } else { 0.0 })).collect();
        book.eased = book.reading_target();
        book.frame_yaw = FRAME_GAIN * book.pushed();
        book.pose();
        book
    }

    pub fn leaf_count(&self) -> usize {
        self.leaf_count
    }

    /// The reading index: how many leaves lie on the left.
    pub fn split(&self) -> usize {
        self.split
    }

    /// One leaf's thickness in the stack.
    pub fn leaf_step(&self) -> f32 {
        LEAF_STEP * self.params.stack_thickness * self.thickness
    }

    /// The live leaves, in leaf order.
    pub fn live(&self) -> &[LiveLeaf] {
        &self.leaves
    }

    /// The left (0) or right (1) block.
    pub fn block(&self, side: usize) -> &Block {
        &self.blocks[side.min(1)]
    }

    /// The left (0, front) or right (1, back) board.
    pub fn cover(&self, side: usize) -> &Cover {
        &self.covers[side.min(1)]
    }

    /// The page frame's turn about the spine (radians, toward the reader from the right): the frame
    /// rolls as reading progresses, so that at the middle of the book the pages rise from the gutter
    /// and curl over to either side.
    pub fn frame_yaw(&self) -> f32 {
        self.frame_yaw
    }

    /// Reading progress with the cursor's push: what the stacks' droop follows.
    pub fn pushed(&self) -> f32 {
        clamp01(self.eased + self.push)
    }

    /// Whether anything is still moving (the host keeps drawing frames while it is).
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// Whether a press holds a leaf (or brakes the leaves in the air).
    pub fn is_held(&self) -> bool {
        self.grip != Grip::Idle
    }

    /// With reduced motion, turns land at once.
    pub fn set_instant(&mut self, on: bool) {
        self.instant = on;
    }

    /// Asks for a turn: `dir` > 0 forward, < 0 back. Returns whether the reading index will change.
    pub fn flip(&mut self, dir: i32) -> bool {
        self.request_turn(dir.signum())
    }

    /// Opens the book at `index` (several leaves at once land without a swing).
    pub fn set_split(&mut self, index: usize) {
        let index = index.min(self.leaf_count - 1);
        if index != self.split {
            self.requested = Some(index);
            self.moving = true;
        }
    }

    fn request_turn(&mut self, dir: i32) -> bool {
        let from = self.requested.unwrap_or(self.split) as i64;
        let to = (from + i64::from(dir)).clamp(0, self.leaf_count as i64 - 1) as usize;
        if to as i64 == from {
            return false;
        }
        self.requested = Some(to);
        self.moving = true;
        true
    }

    fn reading_target(&self) -> f32 {
        self.split as f32 / (self.leaf_count - 1) as f32
    }

    fn window_first(&self) -> usize {
        let w = WINDOW.min(self.leaf_count) as isize;
        let max_first = self.leaf_count as isize - w;
        let s = self.split as isize;
        let first = if self.direction >= 0 { s - LOOK_BEHIND as isize } else { s - (w - 1) + LOOK_BEHIND as isize };
        first.clamp(0, max_first) as usize
    }

    fn slot(&self, leaf: usize) -> Option<usize> {
        self.leaves.iter().position(|l| l.leaf == leaf)
    }

    /// Every live leaf onto its side, at rest.
    fn snap_all(&mut self) {
        let split = self.split;
        for l in &mut self.leaves {
            let side = if l.leaf < split { PI } else { 0.0 };
            let leaf = l.leaf;
            l.reset(leaf, side, l.hide_frames.max(1));
        }
        self.last_dragged = None;
    }

    /// A pending change of the reading index: the leaf it concerns gets its snap and a kick.
    fn apply_request(&mut self) {
        let Some(to) = self.requested.take() else { return };
        let from = self.split;
        if to == from {
            return;
        }
        self.page_changed = true;
        self.split = to;
        self.direction = if to > from { 1 } else { -1 };
        if to.abs_diff(from) > 3 {
            // A jump of several leaves lands at once (the multi-leaf turn is not modelled).
            self.grip = Grip::Idle;
            self.place_window(true);
            self.snap_all();
            self.eased = self.reading_target();
            return;
        }
        let (leaf, snap, omega) = if to > from { (from, PI, 0.08) } else { (to, 0.0, -0.08) };
        if let Some(i) = self.slot(leaf) {
            let l = &mut self.leaves[i];
            l.snap = Some(snap);
            l.omega = omega;
            l.brake_start = None;
            // This turn is counted: the kicked leaf must not report it again when it crosses upright
            // (a click releases the leaf it took, which would otherwise count its own flight).
            if self.last_dragged == Some(leaf) {
                self.fired = true;
            }
        }
    }

    /// Slides the window of live leaves toward the reading position, recycling a leaf from one end to
    /// the other once it has settled (or fallen too far behind).
    fn place_window(&mut self, force: bool) {
        let w = self.leaves.len();
        let first = self.window_first();
        let reading = self.reading_target();
        for _ in 0..self.leaf_count {
            let cur = self.leaves[0].leaf;
            if cur == first {
                break;
            }
            if first > cur {
                let l = &self.leaves[0];
                let settled = (l.angle - PI).abs() < 0.12 && l.omega.abs() < 0.03 && !l.dragging;
                let behind = self.split.saturating_sub(l.leaf) > w - 1;
                if !(force || settled || behind) {
                    break;
                }
                let next = self.leaves[w - 1].leaf + 1;
                let mut l = self.leaves.remove(0);
                l.reset(next, 0.0, 3);
                self.pose_leaf(&mut l, -reading);
                self.leaves.push(l);
            } else {
                let l = &self.leaves[w - 1];
                let settled = l.angle.abs() < 0.12 && l.omega.abs() < 0.03 && !l.dragging;
                let ahead = l.leaf.saturating_sub(self.split) > w - 1;
                if !(force || settled || ahead) {
                    break;
                }
                let prev = cur - 1;
                let mut l = self.leaves.pop().expect("window is never empty");
                l.reset(prev, PI, 3);
                self.pose_leaf(&mut l, 1.0 - reading);
                self.leaves.insert(0, l);
            }
        }
        if let Grip::Drag { leaf, .. } = self.grip {
            if self.slot(leaf).is_none() {
                self.grip = Grip::Idle;
            }
        }
    }

    /// Poses a freshly recycled leaf flat on its side with curl amplitude `live_curl`.
    fn pose_leaf(&self, l: &mut LiveLeaf, live_curl: f32) {
        let p = &self.params;
        let fill = live_curl.abs();
        let c = Curve::new(
            p.sweep(),
            front_relax(fill, p.page_front_power, 0.0),
            p.end_reverse,
            p.reverse_power,
            thin_ramp(fill, p.thin_ramp_start),
            self.thin(),
            live_curl,
        );
        let n = self.leaf_step();
        integrate(|u| c.theta(u), PAGE_WIDTH, (self.split as f32 - l.leaf as f32) * n, &mut l.nodes);
        let off = self.stack_offset();
        for v in &mut l.nodes {
            v.y += off;
        }
    }

    fn thin(&self) -> Thin {
        Thin { head: self.params.thin_head, turn_start: self.params.thin_turn_start, turn_end: self.params.thin_turn_end }
    }

    /// Shifts the whole stack so it stays centred on the frame's origin whatever the split.
    fn stack_offset(&self) -> f32 {
        ((self.leaf_count as f32 - 1.0) * 0.5 - self.split as f32) * self.leaf_step()
    }

    /// One frame: `dt` seconds since the last (clamped to 0.05), `now_ms` the clock the pointer events
    /// use (milliseconds).
    pub fn step(&mut self, dt: f32, now_ms: f64) {
        let raw = dt.max(0.0);
        let dt = raw.min(0.05) * self.params.time_scale;
        let fdt = 60.0 * dt;
        self.now = now_ms;
        for l in &mut self.leaves {
            l.hide_frames = l.hide_frames.saturating_sub(1);
        }
        self.brake_timer();
        self.apply_request();
        self.place_window(false);
        // Frames longer than 1/60 s run the controller in 60 Hz substeps, so a slow display turns
        // pages at the reference pace (the rules are written per 60 Hz frame).
        let substeps = fdt.ceil().max(1.0);
        for _ in 0..substeps as usize {
            self.control(fdt / substeps);
        }
        for l in &mut self.leaves {
            l.render_angle = ease_pf(l.render_angle, l.angle, 0.85, fdt);
            if self.instant && !l.dragging {
                l.render_angle = l.angle;
            }
        }
        let target = self.reading_target();
        self.eased = ease_pf(self.eased, target, 0.25, fdt);
        if (self.eased - target).abs() < 5e-4 {
            self.eased = target;
        }
        let push_settled = self.update_push(dt);
        let yaw_target = FRAME_GAIN * self.pushed();
        let cap = 15f32.to_radians() * fdt.max(1e-3);
        self.frame_yaw += (yaw_target - self.frame_yaw).clamp(-cap, cap);
        self.update_hover();
        for l in &mut self.leaves {
            l.update_flop(&self.params, fdt, now_ms);
            let pointer_y = self.hover.map_or(0.0, |h| h.ndc.y.clamp(-1.0, 1.0));
            l.update_curl(&self.params, self.open, dt, fdt, pointer_y);
        }
        self.update_cursor_lift(raw.min(0.25));
        self.pose();
        let drop_running = self.drop_start.is_some_and(|t| now_ms - t < (50.0 * WINDOW as f64 + 450.0));
        self.moving = self.grip != Grip::Idle
            || self.requested.is_some()
            || drop_running
            || !push_settled
            || self.eased != target
            || (self.frame_yaw - yaw_target).abs() > 1e-5
            || self.leaves.iter().any(|l| l.unsettled() || l.brake_start.is_some() || l.easing())
            || self.tip_fold.iter().any(|t| *t > 1e-4);
    }

    /// The leaf controller (one call per frame for all live leaves).
    fn control(&mut self, fdt: f32) {
        let w = self.leaves.len();
        let current = self.split as isize - self.leaves[0].leaf as isize;
        let damping = self.params.damping;
        let tip_setting = self.params.tip_fold;
        let now = self.now;
        // A. The gravity drop: the bottom leaf first, 50 ms apart, each over 400 ms.
        let start = *self.drop_start.get_or_insert(now);
        for (i, d) in self.drop_scale.iter_mut().enumerate().take(w) {
            let t = (now - start) as f32 - (50.0 + (w - 1 - i) as f32 * 50.0);
            *d = smoothstep01(t / 400.0);
        }
        // B. Leaves flying to a side on their own.
        let flyers = self
            .leaves
            .iter()
            .filter(|l| !l.dragging && l.brake_start.is_none() && matches!(l.snap, Some(s) if s != FRAC_PI_2 && (l.angle - s).abs() > 0.15))
            .count();
        let mut turns = 0i32;
        for i in 0..w {
            let ii = i as isize;
            let leaf_index = self.leaves[i].leaf;
            // 1. A release.
            {
                let l = &self.leaves[i];
                if l.was_dragging_prev && !l.dragging {
                    self.last_dragged = Some(leaf_index);
                    self.fired = false;
                    if l.snap == Some(PI) && l.angle >= FRAC_PI_2 && ii == current {
                        turns += 1;
                        self.fired = true;
                    } else if l.snap == Some(0.0) && l.angle <= FRAC_PI_2 && ii == current - 1 {
                        turns -= 1;
                        self.fired = true;
                    }
                }
            }
            let is_last = self.last_dragged == Some(leaf_index);
            let page_changed = self.page_changed;
            let l = &mut self.leaves[i];
            // 2. Busy: its snap target is left alone.
            let side_snap = matches!(l.snap, Some(s) if s != FRAC_PI_2);
            let busy = (!l.dragging && l.snap.is_none() && l.omega.abs() > 1e-4)
                || is_last
                || (side_snap && l.snap.is_some_and(|s| (l.angle - s).abs() > 0.1) && l.omega.abs() > 0.001)
                || (side_snap && l.angle > 0.1 && l.angle < PI - 0.1)
                || l.brake_start.is_some()
                || page_changed;
            // 3. Snap assignment.
            if !l.dragging && !busy {
                if ii < current {
                    l.snap = Some(PI);
                } else if ii > current {
                    l.snap = Some(0.0);
                } else if l.snap != Some(FRAC_PI_2) {
                    if l.snap == Some(PI) && l.angle > 0.75 * PI {
                        l.snap = Some(0.0);
                    }
                } else {
                    l.snap = Some(0.0);
                }
            }
            if l.dragging {
                // 4. Follow the pointer: 60% of the gap per 60 Hz frame.
                let prev = l.angle;
                l.angle += (l.drag_target - l.angle) * (1.0 - 0.4f32.powf(fdt));
                l.omega = (l.angle - prev) / fdt.max(1e-4);
            } else if l.snap.is_some() || l.omega.abs() > 1e-4 || l.brake_start.is_some() {
                // 5. Fly free or spring to the snap.
                let b = l.brake_start.map(|t| clamp01(((now - t) / 400.0) as f32));
                let torque = 1.0 - b.unwrap_or(0.0);
                let brake_damp = b.map_or(0.0, |b| 0.035 + (0.5 - 0.035) * b);
                let before = l.angle;
                match l.snap {
                    None => {
                        let side = if l.angle > FRAC_PI_2 { PI } else { 0.0 };
                        let e = side - l.angle;
                        l.omega += 0.003 * sign(e) * e.abs().min(FRAC_PI_2).sin() * fdt * torque;
                        l.omega *= (0.985 - brake_damp).max(0.0).powf(fdt);
                        if b.is_some_and(|b| b >= 1.0) {
                            l.omega = 0.0;
                        }
                        l.angle += l.omega * fdt;
                        clamp_angle(l);
                        if l.omega.abs() < 0.001 && (l.angle < 0.05 || l.angle > PI - 0.05) {
                            l.snap = Some(side);
                        }
                    }
                    Some(snap) => {
                        let e = snap - l.angle;
                        let d = e.abs();
                        let s = sign(e);
                        if self.instant && b.is_none() {
                            l.angle = snap;
                            l.omega = 0.0;
                        } else if flyers > 1 && b.is_none() {
                            let step = 0.18 * fdt;
                            if d <= step {
                                l.angle = snap;
                                l.omega = 0.0;
                            } else {
                                l.angle += s * step;
                                l.omega = 0.18 * s;
                            }
                        } else {
                            let accel = 0.008 * s * d.min(FRAC_PI_2).sin() * fdt * torque;
                            let near = 1.0 - (d / (0.3 * PI)).min(1.0);
                            let loss = (0.4 * damping + 0.55 * near * near + brake_damp).min(0.98);
                            l.omega += accel;
                            l.omega *= (1.0 - loss).powf(fdt);
                            if b.is_some_and(|b| b >= 1.0) {
                                l.omega = 0.0;
                            }
                            l.angle += l.omega * fdt;
                        }
                        clamp_angle(l);
                        if d < 0.005 && l.omega.abs() < 5e-4 {
                            l.angle = snap;
                            l.omega = 0.0;
                            if is_last {
                                self.last_dragged = None;
                            }
                        }
                    }
                }
                // The dragged leaf's turn counts once it crosses upright.
                if is_last && !self.fired {
                    if l.snap == Some(PI) && l.angle >= FRAC_PI_2 && before < FRAC_PI_2 {
                        turns += 1;
                        self.fired = true;
                    } else if l.snap == Some(0.0) && l.angle <= FRAC_PI_2 && before >= FRAC_PI_2 && ii == current - 1 {
                        turns -= 1;
                        self.fired = true;
                    }
                }
            }
            // 6. Tip fold, from the drop, where the leaf is off its stack.
            let edge = clamp01(l.angle.min(PI - l.angle) / (0.15 * PI));
            let target = if self.drop_scale[i] > 0.01 { tip_setting * self.drop_scale[i] * edge } else { 0.0 };
            self.tip_fold[i] = ease_pf(self.tip_fold[i], target, 0.02, fdt);
            l.was_dragging_prev = l.dragging;
        }
        // D. A lower leaf never passes the one above it.
        for i in 0..w.saturating_sub(1) {
            let g = self.tip_fold[i].max(self.tip_fold[i + 1]);
            let (upper, lower) = self.leaves.split_at_mut(i + 1);
            let (upper, lower) = (&upper[i], &mut lower[0]);
            let k = smoothstep01((PI - upper.angle) / 0.15);
            let gap = (0.02 + 0.04 * g) * k;
            if lower.angle > upper.angle - gap {
                lower.angle = (upper.angle - gap).max(0.0);
                lower.omega = lower.omega.min(upper.omega);
            }
        }
        // E.
        self.page_changed = false;
        if turns != 0 {
            self.request_turn(turns);
        }
    }

    /// Eases the push: the cursor near an edge rolls the book a little toward that side.
    fn update_push(&mut self, dt: f32) -> bool {
        let p = &self.params;
        let px = self.hover.map_or(0.0, |h| h.ndc.x.clamp(-1.0, 1.0));
        let s = sign0(px);
        let n = px.abs().min(1.0);
        let i = 1.0 - (1.0 - n).powf(p.edge_ease_power);
        let room = (p.edge_curl - if s > 0.0 { self.eased } else { 1.0 - self.eased }).max(0.0);
        let raw = -s * (1.0 - n) * (1.0 - i) * p.max_reading + s * i * room;
        if s != 0.0 && s != self.push_side {
            self.push_from = self.push_target;
            self.push_flip_at = self.now;
            self.push_side = s;
        }
        let cross = smoothstep01(((self.now - self.push_flip_at) / 400.0) as f32);
        let target = self.push_from + (raw - self.push_from) * cross;
        self.push_target = target;
        self.push = lerp_exp(self.push, target, p.push_ease, dt);
        if target == 0.0 && self.push.abs() < 1e-4 {
            self.push = 0.0;
        }
        (self.push - target).abs() < 1e-4 && cross >= 1.0
    }

    fn update_hover(&mut self) {
        let pick = match (self.grip, self.hover.and_then(|h| h.hit)) {
            (Grip::Idle, Some(hit)) => self.pick(hit.left, false).map(|i| (i, hit)),
            _ => None,
        };
        for (i, l) in self.leaves.iter_mut().enumerate() {
            l.hovered = pick.is_some_and(|(p, _)| p == i);
            if let Some((p, hit)) = pick {
                if p == i {
                    l.grab_u = hit.u;
                    l.grab_v = hit.v;
                }
            }
        }
    }

    /// The top leaf of the side under the pointer rises a little.
    fn update_cursor_lift(&mut self, dt: f32) {
        let hit = self.hover.and_then(|h| h.hit);
        let split = self.split;
        let open = self.open;
        for l in &mut self.leaves {
            let left = l.leaf + 1 == split;
            let under = hit.is_some_and(|h| (h.left && left) || (!h.left && l.leaf == split));
            let target = if under { open * (1.0 - l.angle.sin().abs()) } else { 0.0 };
            l.cursor_lift = lerp_exp(l.cursor_lift, target, 9.0, dt);
            if l.cursor_lift < 1e-5 && target == 0.0 {
                l.cursor_lift = 0.0;
            }
            l.cursor_lift_offset = if left { -1.0 } else { 1.0 } * CURSOR_LIFT * l.cursor_lift;
        }
    }

    /// The curve of a block (and its board): `left` mirrors it onto the left side.
    fn block_curve(&self, left: bool) -> Curve {
        let p = &self.params;
        let pushed = self.pushed();
        let a = clamp01(if left { 1.0 - pushed } else { pushed });
        let open2 = self.open * self.open;
        let i = clamp01(a * clamp01(open2));
        let g0 = (p.stack_front_power - p.thin_curl_ease * i * (p.stack_front_power - 1.0)).max(1.0);
        let g = front_relax(a, g0, p.thin_front_relax);
        let amp = if left { i } else { -i };
        Curve::new(p.sweep(), g, p.end_reverse, p.reverse_power, thin_ramp(a, p.thin_ramp_start), self.thin(), amp)
    }

    /// Poses every live leaf, both blocks and both boards.
    fn pose(&mut self) {
        let p = self.params;
        let pushed = self.pushed();
        let open2 = self.open * self.open;
        let sweep = p.sweep();
        let n = self.leaf_step();
        let split = self.split as f32;
        let off = self.stack_offset();
        let thin = self.thin();
        for l in &mut self.leaves {
            let a = l.render_angle;
            let pa = clamp01(a / PI);
            let prog = smoothstep(0.03, 0.9, pa);
            let fill = (1.0 - prog) * pushed + prog * (1.0 - pushed);
            let live_curl = (-(1.0 - prog) * pushed + prog * (1.0 - pushed)) * open2;
            let mut c = Curve::new(
                sweep,
                front_relax(fill, p.page_front_power, 0.0),
                p.end_reverse,
                p.reverse_power,
                thin_ramp(fill, p.thin_ramp_start),
                thin,
                live_curl,
            );
            c.flop = p.flop * ((pa * PI).sin() - 0.6).max(0.0) / 0.4;
            c.flop_dir = -(8.0 * live_curl).tanh();
            c.tip = l.drag_flop * smoothstep(0.08, 0.3, pa.min(1.0 - pa)) * p.tip_flop;
            c.tip_u0 = p.tip_flop_from.clamp(0.0, 0.98);
            c.tip_pow = p.tip_flop_falloff.max(0.05);
            let offset = (split - l.leaf as f32) * n + l.cursor_lift_offset;
            integrate(|u| c.theta(u), PAGE_WIDTH, offset, &mut l.nodes);
            for v in &mut l.nodes {
                v.y += off;
            }
        }
        let lo_live = self.leaves[0].leaf;
        let hi_live = self.leaves[self.leaves.len() - 1].leaf + 1;
        for (side, (lo, hi)) in [(0usize, (0, lo_live)), (1, (hi_live, self.leaf_count))] {
            let left = side == 0;
            let c = self.block_curve(left);
            let mut b = Block { lo, hi, layers: [[Vec2::ZERO; BLOCK_NODES]; 3] };
            if hi > lo {
                // Surface offsets: half a leaf above the top leaf and below the bottom one.
                let (top_leaf, bottom_leaf) = if left { (hi - 1, lo) } else { (lo, hi - 1) };
                let dir = if left { -1.0 } else { 1.0 };
                let top = (split - top_leaf as f32) * n + dir * 0.5 * n;
                let bottom = (split - bottom_leaf as f32) * n - dir * 0.5 * n;
                for (layer, o) in b.layers.iter_mut().zip([top, 0.5 * (top + bottom), bottom]) {
                    integrate(|u| c.theta(u), PAGE_WIDTH, o, layer);
                    for v in layer.iter_mut() {
                        v.y += off;
                    }
                }
            }
            self.blocks[side] = b;
            // The board: below the deepest leaf on this side, its outside a board's thickness further.
            let (deep, dir) = if left { (0.0, 1.0) } else { ((self.leaf_count - 1) as f32, -1.0) };
            let inner_offset = (split - deep) * n + dir * (0.5 * n + BOARD_GAP);
            let mut inner = [Vec2::ZERO; COVER_NODES];
            integrate(|u| c.theta(u), PAGE_WIDTH, inner_offset, &mut inner[..BLOCK_NODES]);
            let end = inner[BLOCK_NODES - 1];
            let along = (end - inner[BLOCK_NODES - 2]).normalize_or(Vec2::X);
            inner[BLOCK_NODES] = end + along * BOARD_OVERHANG;
            let mut outer = inner;
            for k in 0..COVER_NODES {
                let t = (inner[(k + 1).min(COVER_NODES - 1)] - inner[k.saturating_sub(1)]).normalize_or(Vec2::X);
                outer[k] = inner[k] + dir * BOARD * Vec2::new(-t.y, t.x);
            }
            for v in inner.iter_mut().chain(outer.iter_mut()) {
                v.y += off;
            }
            self.covers[side] = Cover { inner, outer };
        }
    }

    /// The leaf a press or hover on one half takes: a moving leaf heading (or lying) that way, the most
    /// upright first; otherwise the top leaf of that side. `settled_only` skips leaves still moving.
    fn pick(&self, left: bool, settled_only: bool) -> Option<usize> {
        if !settled_only {
            let mut best: Option<(usize, f32)> = None;
            for (i, l) in self.leaves.iter().enumerate() {
                if l.dragging || !l.moving() {
                    continue;
                }
                let ok = if left { l.heading_left() || l.angle > FRAC_PI_2 } else { l.heading_right() || l.angle <= FRAC_PI_2 };
                let s = l.angle.sin();
                if ok && best.is_none_or(|(_, b)| s > b) {
                    best = Some((i, s));
                }
            }
            if let Some((i, _)) = best {
                return Some(i);
            }
        }
        let n = self.leaves.len();
        let limits = if left { [0.85 * PI, FRAC_PI_2] } else { [0.15 * PI, FRAC_PI_2] };
        for a in limits {
            for k in 0..n {
                let i = if left { n - 1 - k } else { k };
                let l = &self.leaves[i];
                let past = if left { l.angle > a } else { l.angle < a };
                if past && !(settled_only && l.moving()) {
                    return Some(i);
                }
            }
        }
        None
    }

    fn lock(&mut self, i: usize, hit: Hit, x0: f32, y0: f32) {
        let l = &mut self.leaves[i];
        let snap_before = l.snap;
        l.snap = None;
        l.dragging = true;
        l.trail_origin = if l.angle > FRAC_PI_2 { PI } else { 0.0 };
        l.grab_u = hit.u;
        l.grab_v = hit.v;
        l.drag_target = l.angle;
        l.brake_start = None;
        l.hovered = false;
        self.grip = Grip::Drag { leaf: l.leaf, x0, y0, angle0: l.angle, last_x: x0, max_move: 0.0, snap_before, left_half: hit.left };
        self.moving = true;
    }

    /// A press at `(x, y)` CSS pixels, at `t` ms, over `hit` (none: off the book). Returns whether it
    /// took hold (the host then captures the pointer).
    pub fn pointer_down(&mut self, x: f32, y: f32, hit: Option<Hit>, t: f64) -> bool {
        let Some(hit) = hit else { return false };
        if self.grip != Grip::Idle {
            return false;
        }
        let mut braked = false;
        for l in &mut self.leaves {
            if l.angle > 0.25 && l.angle < PI - 0.25 && !l.dragging {
                l.brake_start = Some(t);
                braked = true;
            }
        }
        if braked {
            self.grip = Grip::Brake { x0: x, y0: y, t0: t, left: hit.left, max_move: 0.0 };
            self.moving = true;
            return true;
        }
        let Some(i) = self.pick(hit.left, false) else { return false };
        if !self.leaves[i].moving() && t < self.cooldown_until {
            return false;
        }
        self.lock(i, hit, x, y);
        true
    }

    /// The pointer moved while pressed, to `(x, y)` CSS pixels over `hit` (the pointer clamped to the
    /// page). `width` is the view's width in CSS pixels: dragging `half_turn_width` of it turns a
    /// leaf halfway.
    pub fn pointer_move(&mut self, x: f32, y: f32, hit: Hit, width: f32) {
        match self.grip {
            Grip::Idle => {}
            Grip::Brake { x0, y0, t0, left, max_move } => {
                let moved = Vec2::new(x - x0, y - y0).length().max(max_move);
                self.grip = Grip::Brake { x0, y0, t0, left, max_move: moved };
                if moved >= 5.0 {
                    if let Some(i) = self.pick(hit.left, false) {
                        for (j, l) in self.leaves.iter_mut().enumerate() {
                            if j != i && l.brake_start.is_some() {
                                l.unbrake();
                            }
                        }
                        self.lock(i, hit, x0, y0);
                        self.pointer_move(x, y, hit, width);
                    }
                }
            }
            Grip::Drag { leaf, x0, y0, angle0, max_move, snap_before, left_half, .. } => {
                let moved = Vec2::new(x - x0, y - y0).length().max(max_move);
                self.grip = Grip::Drag { leaf, x0, y0, angle0, last_x: x, max_move: moved, snap_before, left_half };
                let Some(i) = self.slot(leaf) else { return };
                let m = x - x0;
                let f = 0.08 * (1.0 - (-m.abs() / 12.0).exp()) + 0.92 * (m.abs() / (width.max(1.0) * self.params.half_turn_width)).min(1.0);
                let l = &mut self.leaves[i];
                l.grab_u = hit.u;
                l.grab_v = hit.v;
                l.drag_target = (angle0 - sign0(m) * PI * f.min(1.0)).clamp(0.0, PI);
            }
        }
    }

    /// The press ended at `t` ms (`cancel`: the pointer was lost).
    pub fn pointer_up(&mut self, t: f64, cancel: bool) {
        let grip = std::mem::replace(&mut self.grip, Grip::Idle);
        self.moving = true;
        match grip {
            Grip::Idle => {}
            Grip::Brake { t0, left, max_move, .. } => {
                for l in &mut self.leaves {
                    if l.brake_start.is_some() {
                        l.unbrake();
                    }
                }
                if !cancel && max_move < 5.0 && t - t0 < 400.0 {
                    self.request_turn(if left { -1 } else { 1 });
                }
            }
            Grip::Drag { leaf, x0, last_x, max_move, snap_before, left_half, .. } => {
                let Some(i) = self.slot(leaf) else { return };
                let click = max_move < 5.0;
                self.cooldown_until = t + if click || cancel { 60.0 } else { 250.0 };
                let l = &mut self.leaves[i];
                l.dragging = false;
                l.omega = 0.0;
                let own = l.trail_origin;
                if cancel || click {
                    l.snap = Some(snap_before.unwrap_or(own));
                    if click {
                        // A click isn't a release: the turn it asks for kicks the leaf, which is not
                        // tracked as the dragged one (it would count its own flight again).
                        l.was_dragging_prev = false;
                        self.request_turn(if left_half { -1 } else { 1 });
                    }
                } else {
                    let dx = last_x - x0;
                    let toward = if own == PI { dx > 0.0 } else { dx < 0.0 };
                    l.snap = Some(if dx.abs() < 5.0 || !toward { own } else { PI - own });
                }
            }
        }
    }

    /// The pointer between presses (none: it left the view).
    pub fn set_hover(&mut self, hover: Option<Hover>) {
        if hover != self.hover {
            self.hover = hover;
            self.moving = true;
        }
    }

    /// A press that has braked the leaves in the air picks one after 200 ms, if one has stopped.
    fn brake_timer(&mut self) {
        let Grip::Brake { x0, y0, t0, left, .. } = self.grip else { return };
        if self.now - t0 < 200.0 {
            return;
        }
        if let Some(i) = self.pick(left, true) {
            for (j, l) in self.leaves.iter_mut().enumerate() {
                if j != i && l.brake_start.is_some() {
                    l.unbrake();
                }
            }
            let l = &self.leaves[i];
            let hit = Hit { left, u: l.grab_u, v: l.grab_v };
            self.lock(i, hit, x0, y0);
        }
    }
}

/// −1 for negative, else +1.
fn sign(x: f32) -> f32 {
    if x < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// The sign, 0 for 0.
fn sign0(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn clamp_angle(l: &mut LiveLeaf) {
    if l.angle < 0.0 {
        l.angle = 0.0;
        l.omega = 0.0;
    } else if l.angle > PI {
        l.angle = PI;
        l.omega = 0.0;
    }
}

#[cfg(test)]
mod tests;
