//! The shelf's scenes: other ways of laying out the same row of books. Every scene keeps the row
//! (`Row`) as its track (its steps, keys, drag, wheel, fling, glide, hint, hover and the lead to open)
//! and only maps the row's state to poses, a camera and scenery. Each ends where the row does: as the
//! chosen book comes forward to open, it is carried to the place the row would bring it to
//! (`stance`), so opening and closing are the row's.
//!
//! Pure maths, no GPU: the engine's scene parts draw what these return.

use crate::shelf::{Shelved, ROW_Y};
use crate::{BOARD_OVERHANG, PAGE_WIDTH};
use glam::{Affine3A, Mat4, Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

pub mod babel;
pub mod bin;
#[cfg(test)]
pub mod check;
pub mod spiral;
pub mod stack;

/// One book's size on the shelf (world units): its spine's width, the room it takes face-out, its
/// height and its depth (from the spine to the fore-edge), as a hardcover's boards would make them;
/// and what its real shape departs from those by: how it is bound (the engine's `Design::binding`),
/// whether it is bound along its top (drawn a quarter turn round, face-out) and whether it reads
/// right to left (drawn mirrored).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dims {
    pub width: f32,
    pub face: f32,
    pub height: f32,
    pub depth: f32,
    pub binding: u8,
    pub top: bool,
    pub rtl: bool,
}

/// A box in some frame, from `lo` to `hi`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub lo: Vec3,
    pub hi: Vec3,
}

impl Solid {
    pub fn size(&self) -> Vec3 {
        self.hi - self.lo
    }
    pub fn middle(&self) -> Vec3 {
        0.5 * (self.lo + self.hi)
    }
}

/// The reference book's height on the shelf (world): a book of another height is posed lower by half
/// the difference, to stand on the row's seat.
pub const REF_HEIGHT: f32 = 0.85 * (crate::PAGE_HEIGHT + 0.72);

impl Dims {
    /// The model's scale (world units to one of the book's own).
    fn scale(&self) -> f32 {
        self.depth / (PAGE_WIDTH + BOARD_OVERHANG)
    }

    /// The closed book's own box about the middle it is posed by, in its own frame: x from the spine
    /// to the fore-edge, y up the spine, z out of the front board. Its thickness and height are the
    /// binding's own (a paperback is thinner and shorter than its boards would be, a spiral's coil
    /// thicker than its covers); toward the spine it is what the rounded back, the headbands or the
    /// coil reach at most. The engine checks it against each binding's mesh.
    pub fn solid(&self) -> Solid {
        let s = self.scale();
        // Half the thickness, the height as a share of the boards', and how far the spine stands out
        // behind the block's edge (the book's own units, `w` across its boards).
        let w = self.width / s;
        let (thick, tall, back) = match self.binding {
            // A paperback (and a zine): paper covers flush with the block.
            1 | 2 => (0.5 * w - 0.17, 0.9696, 0.36),
            // Spiral-bound: the coil, round the block.
            3 | 4 => (0.5 * w + 0.101, if self.binding == 4 { 0.9865 } else { 0.9696 }, w + 0.181),
            // Thread-bound, an accordion.
            6 => (0.5 * w - 0.146, 0.9753, 0.36),
            7 => (0.5 * w - 0.06, 0.9865, 0.36),
            // Boards: the rounded back, with its headbands; a jacket's paper.
            _ => (0.5 * w + 0.025, 1.0, 0.69 + 0.1875 * w),
        };
        let mid = 0.5 * PAGE_WIDTH;
        let hy = 0.5 * self.height * tall;
        Solid { lo: Vec3::new(-(back + mid) * s, -hy, -thick * s), hi: Vec3::new((PAGE_WIDTH + BOARD_OVERHANG - mid) * s, hy, thick * s) }
    }

    /// Its box as it is drawn face-out in a frame (x across, y up, z toward the viewer of its front
    /// board), about its pose's middle: a top-bound book a quarter turn round (its binding up), a
    /// right-to-left one mirrored (its spine to the right).
    pub fn faced(&self) -> Solid {
        let Solid { lo, hi } = self.solid();
        if self.top {
            Solid { lo: Vec3::new(lo.y, -hi.x, lo.z), hi: Vec3::new(hi.y, -lo.x, hi.z) }
        } else if self.rtl {
            Solid { lo: Vec3::new(-hi.x, lo.y, lo.z), hi: Vec3::new(-lo.x, hi.y, hi.z) }
        } else {
            Solid { lo, hi }
        }
    }

    /// A book as it is drawn turned `turn` of the way face-out (0 spine out … 1) in `frame`: its own
    /// axes in the world (a top-bound book rolling a quarter in its own face as it turns out, its
    /// binding coming up; a right-to-left one turning the other way), its box along those axes about
    /// its pose's middle, and the frame to hand the stage so that it is drawn so (the stage rolls a
    /// top-bound book about the view's axis after its pose).
    pub fn turned(&self, frame: Quat, turn: f32) -> (Quat, Solid, Quat) {
        let out = Quat::from_rotation_y(FRAC_PI_2 * (1.0 - turn));
        let Solid { lo, hi } = self.solid();
        if self.top {
            let roll = Quat::from_rotation_z(FRAC_PI_2 * turn);
            let own = frame * out * roll.inverse();
            (own, Solid { lo, hi }, roll * own * out.inverse())
        } else if self.rtl {
            (frame * out.inverse(), Solid { lo: Vec3::new(-hi.x, lo.y, lo.z), hi: Vec3::new(-lo.x, hi.y, hi.z) }, frame)
        } else {
            (frame * out, Solid { lo, hi }, frame)
        }
    }

    /// A face-out book placed by its own box: turned by `frame` (x across it, y up it, z out of its
    /// front board, whichever way it is bound), the point `local` of its box (`faced`) at `at`.
    pub fn facing(&self, frame: Quat, local: Vec3, at: Vec3) -> Placed {
        // The stage turns a top-bound book a quarter about the view's axis after its pose: its pose is
        // the frame's as seen through that turn.
        let quarter = Quat::from_rotation_z(FRAC_PI_2);
        let posed = if self.top { quarter * frame * quarter.inverse() } else { frame };
        Placed { at: at - frame * local, frame: posed, turn: 1.0, pick: true, seat: 0.0 }
    }
}

/// Where a scene puts a book: its middle (world), the frame it stands in (the row's book turned by
/// it: identity stands it in the row), how far it is turned face-out in that frame (0 spine out … 1
/// front board out), whether the pointer can pick it, and how far it is seated as the row seats its
/// books (1: a book of another size is lowered to stand on the row's seat and set back to keep its
/// spine in line; 0: `at` is its own middle, wherever the scene worked out its box goes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub at: Vec3,
    pub frame: Quat,
    pub turn: f32,
    pub pick: bool,
    pub seat: f32,
}

/// A piece of a scene's scenery: an oriented box (its middle and three half-axes), of a kind and a
/// tint the scene's part draws by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slab {
    pub c: Vec3,
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
    pub kind: u8,
    pub tint: f32,
}

impl Slab {
    /// An upright box: its middle and half its size.
    pub fn new(c: Vec3, half: Vec3, kind: u8, tint: f32) -> Self {
        Self { c, x: Vec3::X * half.x, y: Vec3::Y * half.y, z: Vec3::Z * half.z, kind, tint }
    }

    /// Moved by `m`.
    pub fn moved(&self, m: &Affine3A) -> Self {
        Self { c: m.transform_point3(self.c), x: m.transform_vector3(self.x), y: m.transform_vector3(self.y), z: m.transform_vector3(self.z), ..*self }
    }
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

/// How far past the view's edge a point is, in half views (0 at the edge): up (`up` ±1) or across
/// (`across` ±1) from `eye`, which looks down −z; `slope` is half the view's height a unit before the
/// eye, `wide` its width over its height.
pub fn past(eye: Vec3, slope: f32, wide: f32, p: Vec3, up: f32, across: f32) -> f32 {
    (up * (p.y - eye.y) + across * (p.x - eye.x) / wide) / ((eye.z - p.z).max(1.0) * slope) - 1.0
}

/// A mist across the view's edge on the side `out` (a unit vector up or across the view): a slab
/// before the eye that the scenery draws to fade what is behind it away to the page (its z the way
/// the mist thickens, its tint how soon it is whole), `deep` of the way in from the edge to the
/// view's middle, `on` of the way in from outside the view. A scene that runs on past the view
/// leaves it through one.
pub fn mist(eye: Vec3, slope: f32, wide: f32, out: Vec3, deep: f32, on: f32) -> Slab {
    let near = 24.0;
    let half = near * slope;
    let (span, other) = if out.x == 0.0 { (half, half * wide) } else { (half * wide, half) };
    Slab {
        c: Vec3::new(eye.x, eye.y, eye.z - near) + out * span * (1.0 - 0.5 * deep + deep * (1.0 - on)),
        x: Vec3::Z.cross(out) * 3.0 * other,
        y: Vec3::Z * 0.01,
        z: out * 0.5 * deep * span,
        kind: 9,
        tint: 0.5,
    }
}

/// Where the row puts a book: identity frame, on the row's seat.
pub fn stance(b: &Shelved) -> Placed {
    Placed { at: Vec3::new(b.x, ROW_Y, b.z), frame: Quat::IDENTITY, turn: b.turn, pick: true, seat: 1.0 }
}

/// `a` carried `w` of the way to `b` (exactly `b` at 1, exactly `a` at 0).
pub fn carry(a: Placed, b: Placed, w: f32) -> Placed {
    if w >= 1.0 {
        return b;
    }
    if w <= 0.0 {
        return a;
    }
    Placed {
        at: a.at.lerp(b.at, w),
        frame: a.frame.slerp(b.frame, w),
        turn: a.turn + (b.turn - a.turn) * w,
        pick: a.pick && b.pick,
        seat: a.seat + (b.seat - a.seat) * w,
    }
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
