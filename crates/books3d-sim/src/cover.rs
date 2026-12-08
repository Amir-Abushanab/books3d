//! The binding: two boards that bend at the spine through five-bone hinge chains, and the springs
//! that make the pages under each board follow its swing.
//!
//! A board's hinge is a chain of five bones, each turning by 0.8 of the one before it, so a root
//! angle α swings the board by α·(1 − 0.8⁵)/(1 − 0.8) ≈ 3.36α in all. The first four bones are short
//! (the groove of a hardcover's joint, 0.7 units in all); the fifth is the rigid board. Each bone's
//! turn is spread across its own length, so the joint bends smoothly.

use crate::curve::{clamp01, smoothstep01, within};
use crate::leaf::ease_pf;
use glam::Vec2;
use std::f32::consts::PI;

/// The hinge's falloff per bone, and its gain over five bones: (1 − 0.8⁵)/(1 − 0.8).
const FALLOFF: f32 = 0.8;
pub const CHAIN_GAIN: f32 = 3.3616;
/// The joint's bones, from the root out; the fifth bone (the board) takes its turn over this much
/// of its own length.
const HINGE: [f32; 5] = [0.1445, 0.1790, 0.2108, 0.1663, 0.17];
/// The board is fixed to the spine this far in from the block's spine edge, where the hinge starts.
const HINGE_ROOT: f32 = 0.37;
/// Profile points per hinge bone.
const PER_BONE: usize = 3;
/// Profile nodes across a board: the spine joint, the hinge root, the bones, the fore-edge.
pub const COVER_NODES: usize = 3 + HINGE.len() * PER_BONE;

/// Board thickness, its gap to the block, and how far it reaches past the fore-edge.
pub const BOARD: f32 = 0.17;
pub const BOARD_GAP: f32 = 0.05;
pub const BOARD_OVERHANG: f32 = 0.35;

/// The turn of each of the five bones for a root angle `alpha`.
pub fn bone_angles(alpha: f32) -> [f32; 5] {
    std::array::from_fn(|k| alpha * FALLOFF.powi(k as i32))
}

/// A board under one side of the block: its inside (toward the pages) and outside faces, from the
/// spine joint to past the fore-edge, in the page frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    pub inner: [Vec2; COVER_NODES],
    pub outer: [Vec2; COVER_NODES],
    /// The node where the rigid board starts (the end of the hinge).
    pub hinge_end: usize,
}

impl Cover {
    /// A board hinged at `(0, z)` (its middle surface), swung by `alpha` at the root, toward +z when
    /// `up` (the front board, over the top) and toward −z otherwise (the back board, underneath).
    /// `length` runs from the spine joint to the fore-edge.
    pub fn hinged(z: f32, alpha: f32, up: bool, length: f32) -> Self {
        let sign = if up { 1.0 } else { -1.0 };
        let bones = bone_angles(alpha);
        // The centre line: straight to the hinge root, then each bone's turn spread over its length.
        let mut centre = [Vec2::ZERO; COVER_NODES];
        let mut angle = [0.0f32; COVER_NODES];
        centre[0] = Vec2::new(0.0, z);
        centre[1] = Vec2::new(HINGE_ROOT, z);
        let mut k = 1;
        let mut p = centre[1];
        let mut a = 0.0f32;
        let mut used = HINGE_ROOT;
        for (len, turn) in HINGE.iter().zip(bones) {
            let step = len / PER_BONE as f32;
            let da = sign * turn / PER_BONE as f32;
            for _ in 0..PER_BONE {
                // The midpoint rule over each step keeps the arc's length.
                let mid = a + 0.5 * da;
                p += step * Vec2::new(mid.cos(), mid.sin());
                a += da;
                k += 1;
                centre[k] = p;
                angle[k] = a;
            }
            used += len;
        }
        let rest = (length - used).max(0.0);
        centre[COVER_NODES - 1] = p + rest * Vec2::new(a.cos(), a.sin());
        angle[COVER_NODES - 1] = a;
        // Faces either side of the centre line; the inside faces the pages.
        let mut inner = [Vec2::ZERO; COVER_NODES];
        let mut outer = [Vec2::ZERO; COVER_NODES];
        for i in 0..COVER_NODES {
            let n = Vec2::new(-angle[i].sin(), angle[i].cos()) * (0.5 * BOARD);
            inner[i] = centre[i] - sign * n;
            outer[i] = centre[i] + sign * n;
        }
        Self { inner, outer, hinge_end: COVER_NODES - 2 }
    }
}

/// A limp cover's leather: its thickness, and its yapp's fold (the radius it turns round the block's
/// edge on).
pub const LEATHER: f32 = 0.08;
pub const YAPP_RADIUS: f32 = 0.22;

impl Cover {
    /// A limp leather cover: hinged at `(0, z)` as a board is (its five bones turning `alpha − flex`
    /// at the root, so an open book's covers lie under its blocks as boards do), but flexing along its
    /// whole length by the rest (`flex`, the closed book's flap, bowing it as the hand swings it), its
    /// part past `fold_at` (the block's fore-edge) turning back by `droop` (radians, away from the
    /// pages) and, with a yapp, folding `yapp` (radians) round the block's edge toward it. `length`
    /// runs from the spine joint to its edge, `thick` its thickness.
    #[expect(clippy::too_many_arguments, reason = "one profile builder for every limp cover")]
    pub fn limp(z: f32, alpha: f32, flex: f32, up: bool, length: f32, fold_at: f32, droop: f32, yapp: f32, thick: f32) -> Self {
        let sign = if up { 1.0 } else { -1.0 };
        // Each step: its length and its turn. The hinge's bones one node each, then the cover to the
        // block's edge in seven steps (the flex an even arc over them), then four past it (the yapp's
        // fold in the first two, the droop over all four).
        let bones = bone_angles(alpha - flex);
        let mut steps = [(0.0f32, 0.0f32); COVER_NODES - 2];
        for (k, (len, turn)) in HINGE.iter().zip(bones).enumerate() {
            steps[k] = (*len, turn);
        }
        let used = HINGE_ROOT + HINGE.iter().sum::<f32>();
        let reach = (fold_at - used).max(0.1);
        let bend = flex * CHAIN_GAIN / 7.0;
        for step in &mut steps[5..12] {
            *step = (reach / 7.0, bend);
        }
        let past = (length - used - reach).max(0.04);
        let fold = YAPP_RADIUS * yapp.abs() * 0.5;
        let flap = (past - 2.0 * fold).max(0.02);
        for (j, step) in steps[12..].iter_mut().enumerate() {
            let (len, y) = if j < 2 { (fold, 0.5 * yapp) } else { (0.5 * flap, 0.0) };
            *step = (if yapp > 0.0 { len } else { 0.25 * past }, -(y + 0.25 * droop));
        }
        let mut centre = [Vec2::ZERO; COVER_NODES];
        let mut angle = [0.0f32; COVER_NODES];
        centre[0] = Vec2::new(0.0, z);
        centre[1] = Vec2::new(HINGE_ROOT, z);
        let mut a = 0.0f32;
        for (k, (len, turn)) in steps.into_iter().enumerate() {
            let da = sign * turn;
            let mid = a + 0.5 * da;
            centre[k + 2] = centre[k + 1] + len * Vec2::new(mid.cos(), mid.sin());
            a += da;
            angle[k + 2] = a;
        }
        let mut inner = [Vec2::ZERO; COVER_NODES];
        let mut outer = [Vec2::ZERO; COVER_NODES];
        for i in 0..COVER_NODES {
            let n = Vec2::new(-angle[i].sin(), angle[i].cos()) * (0.5 * thick);
            inner[i] = centre[i] - sign * n;
            outer[i] = centre[i] + sign * n;
        }
        Self { inner, outer, hinge_end: 6 }
    }
}

/// The page block's follow spring (one per side of the closed book, and one for the open book's
/// page frame): a yaw about the spine chasing 95% of its board's swing. It engages gradually (and
/// springs while it does), then tracks the target with a step cap of 15° per 60 Hz frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct BlockSpring {
    pub yaw: f32,
    vel: f32,
    engage: f32,
    started: bool,
}

const SPRING_STIFFNESS: f32 = 18.0;
const SPRING_DAMPING: f32 = 7.0;
const FOLLOW: f32 = 1.0;
const MAX_STEP: f32 = 15.0 * PI / 180.0;

impl BlockSpring {
    pub fn at(yaw: f32) -> Self {
        Self { yaw, vel: 0.0, engage: 1.0, started: true }
    }

    /// The target for a board swung by `alpha` at its root, with the look-inside progress `look`
    /// (0 for a closed book, which follows at 70% of the swing).
    pub fn target(alpha: f32, look: f32) -> f32 {
        let max_mul = 0.7 + 0.3 * smoothstep01(look);
        0.95 * CHAIN_GAIN * alpha * max_mul
    }

    /// One frame of `dt` seconds (`fdt = 60·dt`) toward `target`.
    pub fn step(&mut self, target: f32, look: f32, dt: f32, fdt: f32) {
        if target.abs() > 1e-6 {
            let k = 0.3 * SPRING_STIFFNESS / 60.0;
            if look > 1e-6 {
                self.engage += (1.0 - self.engage) * (1.0 - (1.0 - k).powf(fdt));
            } else {
                self.engage += 0.5 * k * fdt;
            }
            if self.engage > 0.999 {
                self.engage = 1.0;
            }
        } else {
            self.engage = 0.0;
        }
        let follow = FOLLOW * self.engage * self.engage;
        let goal = target * follow;
        let prev = self.yaw;
        if follow >= 0.999 || !self.started {
            let cap = MAX_STEP * fdt.max(1e-3);
            self.yaw = if self.started { prev + within(goal - prev, -cap, cap) } else { goal };
            self.vel = 0.0;
        } else if follow <= 0.001 {
            self.yaw = 0.0;
            self.vel = 0.0;
        } else {
            let e = goal - prev;
            self.vel += SPRING_STIFFNESS * FOLLOW * 2.0 * e * dt;
            self.vel *= (-SPRING_DAMPING * dt).exp();
            if e * self.vel < 0.0 {
                self.vel = 0.0;
            }
            let next = prev + self.vel * dt;
            // Never backward, never past the goal.
            self.yaw = if (next - prev) * e < 0.0 {
                self.vel = 0.0;
                prev
            } else if (goal - next) * e < 0.0 {
                self.vel = 0.0;
                goal
            } else {
                next
            };
        }
        self.started = true;
        let max_dev = target.abs() * FOLLOW.max(1.0);
        if self.yaw.abs() > max_dev {
            self.yaw = within(self.yaw, -max_dev, max_dev);
            self.vel = 0.0;
        }
    }

    /// How far the block bends with its yaw (0…0.9): it saturates at the full look-inside swing.
    pub fn curl(&self, look: f32) -> f32 {
        let full = 28f32.to_radians() * CHAIN_GAIN * 0.95;
        let boost = if look > 1e-6 { 1.3 } else { 1.0 };
        let cap = 0.7;
        ((self.yaw.abs() / full * boost).min(1.0) * cap).min(0.9)
    }

    pub fn settled(&self, target: f32) -> bool {
        (self.yaw - target).abs() < 1e-4 && self.vel.abs() < 1e-4
    }
}

/// The front board's hover peek: eases toward 5° (less as the book opens) while the pointer is over
/// the closed book, by 7.5% per 60 Hz frame.
pub(crate) fn ease_peek(peek: f32, hovered: bool, look: f32, fdt: f32) -> f32 {
    let target = if hovered { (5f32.to_radians() - look * 28f32.to_radians()).max(0.0) } else { 0.0 };
    let p = ease_pf(peek, target, 0.075, fdt);
    if (p - target).abs() < 1e-4 {
        target
    } else {
        p
    }
}

/// The hinge moves in toward the middle of the spine when the open book's side droops far.
pub(crate) fn hinge_inset(page: f32, cover: f32, droop: f32) -> f32 {
    1.0 - 0.2 * crate::curve::smoothstep(0.5, 1.0, page) * clamp01(cover) * crate::curve::smoothstep(0.65, 0.85, droop)
}
