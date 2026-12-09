//! The shelf's scenes: other ways of laying out the same row of books. Every scene keeps the row
//! (`Row`) as its track (its steps, keys, drag, wheel, fling, glide, hint, hover and the lead to open)
//! and only maps the row's state to poses, a camera and scenery. Each ends where the row does: as the
//! chosen book comes forward to open, it is carried to the place the row would bring it to
//! (`stance`), so opening and closing are the row's.
//!
//! Pure maths, no GPU: the engine's scene parts draw what these return.

use crate::shelf::{Shelved, ROW_Y};
use glam::{Mat4, Quat, Vec3};

pub mod babel;
pub mod bin;
pub mod spiral;
pub mod stack;

/// One book's size on the shelf (world units): its spine's width, the room it takes face-out, its
/// height and its depth (from the spine to the fore-edge).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dims {
    pub width: f32,
    pub face: f32,
    pub height: f32,
    pub depth: f32,
}

/// Where a scene puts a book: its middle (world), the frame it stands in (the row's book turned by
/// it: identity stands it in the row), how far it is turned face-out in that frame (0 spine out … 1
/// front board out) and whether the pointer can pick it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub at: Vec3,
    pub frame: Quat,
    pub turn: f32,
    pub pick: bool,
}

/// What a scene gives the stage each frame: the books' places, their tilt toward the pointer, the
/// camera (a move of the stage's view, in its view space: identity keeps it; a field of view other
/// than the stage's is folded in as a scale across and up) and its eye, whether the wall behind is
/// drawn, and whether the book in hand was pulled out to open (the stage opens it, once).
#[derive(Clone, Debug)]
pub struct Frame {
    pub shelved: Vec<Shelved>,
    pub placed: Vec<Placed>,
    pub tilt: Quat,
    pub view: Mat4,
    pub eye: Vec3,
    pub wall: bool,
    pub open: bool,
}

impl Frame {
    /// The stage's own view, from `eye`.
    pub fn new(eye: Vec3) -> Self {
        Self { shelved: Vec::new(), placed: Vec::new(), tilt: Quat::IDENTITY, view: Mat4::IDENTITY, eye, wall: true, open: false }
    }
}

/// Where the row puts a book: identity frame, on the row's seat.
pub fn stance(b: &Shelved) -> Placed {
    Placed { at: Vec3::new(b.x, ROW_Y, b.z), frame: Quat::IDENTITY, turn: b.turn, pick: true }
}

/// `a` carried `w` of the way to `b` (exactly `b` at 1, exactly `a` at 0).
pub fn carry(a: Placed, b: Placed, w: f32) -> Placed {
    if w >= 1.0 {
        return b;
    }
    if w <= 0.0 {
        return a;
    }
    Placed { at: a.at.lerp(b.at, w), frame: a.frame.slerp(b.frame, w), turn: a.turn + (b.turn - a.turn) * w, pick: a.pick && b.pick }
}

/// The exact step of a critically damped spring (angular frequency `omega`) of value `x` and speed
/// `v` toward `target` over `dt`; returns whether it is still moving (it lands exactly).
pub fn critical(x: &mut f32, v: &mut f32, target: f32, omega: f32, dt: f32) -> bool {
    let d = *x - target;
    let n = *v + omega * d;
    let e = (-omega * dt).exp();
    *x = target + (d + n * dt) * e;
    *v = (*v - omega * n * dt) * e;
    if (*x - target).abs() < 1e-4 && v.abs() < 1e-3 {
        *x = target;
        *v = 0.0;
        return false;
    }
    true
}

/// Smoothstep from 0 to 1, then eased in and out.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A small, stable hash of a book's index to −1…1 (its jitter).
pub fn jitter(i: usize, salt: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 32767.5 - 1.0
}
