//! A crate: a long wooden box of books flipped through as records are, seen from a three-quarter
//! angle. The books stand face-forward on its floor in two packs that lean apart: those behind the one
//! in hand lean back, face to face, the last against the back wall; those flipped past lean forward
//! the same way against the front wall. The book in hand stands upright in the gap between the packs,
//! clear of both. Every book has one place leaning back and one leaning forward, fixed in the crate
//! (the crate is as long as its books need at that lean, and no longer): flipping tips the book in
//! hand forward about its foot onto the front pack and stands the next one up, and nothing else
//! moves but the view, which follows the gap along the crate.
//!
//! In the crate's own frame x runs across it, y up from its floor and z toward the viewer from its
//! front wall's inside (the back wall's is at −length). A book's lean is about its bottom edge, so
//! its lower edge is always on the floor.

use super::{carry, critical, ease, jitter, stance, Dims, Placed, Slab, Solid};
use crate::curve::within;
use crate::shelf::{Shelved, FACE_Z, ROW_Y, ROW_Z};
use glam::{Affine3A, Quat, Vec3};

/// Both packs lean this far from upright (radians).
pub const LEAN: f32 = 0.785;
/// The floor left between the packs beyond the room the book in hand itself takes leaning, and how
/// far in front of the back pack it stands.
const GAP: f32 = 7.5;
const BEHIND: f32 = 1.0;
/// The book in hand leans back this much at most (it stands on its own: never past where it would
/// tip, half the angle its thickness allows), and is turned toward the viewer by this much at most
/// (as far as the gap lets it with `AHEAD` of floor left before the front pack).
const STAND: f32 = 0.07;
const TURN: f32 = 0.27;
const AHEAD: f32 = 3.0;
/// Between the widest book and each side of the crate; the planks' thickness; the gap between slats.
const SIDE: f32 = 0.9;
pub const PLANK: f32 = 0.55;
const SLIT: f32 = 0.45;
/// The planks' kind, as the scenery draws it: sawn wood.
const PLANKS: u8 = 7;
/// The track: this far from one book to the next (the row's units; a drag's pixels follow it).
pub const STEP: f32 = 2.6;
/// A hovered book slides this far up between its neighbours.
const RISE: f32 = 1.3;
/// Coming out to open, the book in hand first rises this far out of the crate; a pull upward on it
/// lifts it this share of that.
const LIFT: f32 = 10.0;
const PULL: f32 = 0.55;
/// The view: the crate is turned this far down toward the viewer and (in a wide view) this far
/// round, its spines' side nearer; as the book comes out to open, the crate swings down out of the view about the eye by this
/// much.
const PITCH: f32 = 0.59;
const YAW: f32 = 0.45;
const SWING: f32 = 0.72;
/// The point of the crate the view holds: this high above its floor.
const HOLD: f32 = 9.0;

/// A crate's books and the pull on the one in hand.
#[derive(Clone, Debug)]
pub struct Bin {
    dims: Vec<Dims>,
    /// Each book's box face-out, about its pose's middle.
    boxes: Vec<Solid>,
    /// Where each book's foot rests leaning back (its back edge) and leaning forward (its front
    /// edge), along the crate; and its place across it.
    back: Vec<f32>,
    fore: Vec<f32>,
    across: Vec<f32>,
    /// How far each is turned toward the viewer in hand (radians).
    turn: Vec<f32>,
    /// The crate inside: its width, its walls' height and its length.
    pub inside: Vec3,
    /// How far the book in hand is pulled up (0 … 1), its speed, and whether a hand holds it.
    pull: f32,
    pull_vel: f32,
    held: bool,
    /// The view at the row's plane: half its width and height.
    half: f32,
    high: f32,
}

impl Bin {
    pub fn new(dims: Vec<Dims>) -> Self {
        let boxes: Vec<Solid> = dims.iter().map(Dims::faced).collect();
        let n = boxes.len();
        let size = |i: usize| boxes[i].size();
        let (sin, cos) = LEAN.sin_cos();
        let tallest = boxes.iter().map(|b| b.size().y).fold(0.0f32, f32::max);
        let widest = boxes.iter().map(|b| b.size().x).fold(0.0f32, f32::max);
        // The walls hold a leaning book below its middle's reach: it can't tip over them.
        let wall = (0.5 * tallest * cos + 1.0).max(4.0);
        // A book leaning on an end wall: its foot this far from it (its top edge against the wall, or
        // its face on the wall's top edge).
        let off = |h: f32| if h * cos <= wall { h * sin } else { wall * sin / cos };
        // Each rests on the one before it, or on the wall where that comes first.
        let mut fore = vec![0.0f32; n];
        for i in 0..n {
            fore[i] = -off(size(i).y);
            if i > 0 {
                fore[i] = fore[i].min(fore[i - 1] - size(i - 1).z / cos);
            }
        }
        let mut back = vec![0.0f32; n];
        for i in (0..n).rev() {
            back[i] = off(size(i).y);
            if i + 1 < n {
                back[i] = back[i].max(back[i + 1] + size(i + 1).z / cos);
            }
        }
        // As long as the books need: the tightest book's own room is `GAP` and its leaning thickness.
        let length = (0..n).map(|i| GAP + size(i).z / cos + back[i] - fore[i]).fold(2.0 * GAP, f32::max);
        back.iter_mut().for_each(|b| *b -= length);
        let width = widest + 2.0 * SIDE;
        let across = (0..n).map(|i| jitter(i, 11) * (0.5 * (width - size(i).x) - SIDE).clamp(0.0, 0.5)).collect();
        // In hand a book turns as far as its own room lets its corners.
        let turn = (0..n).map(|i| within((fore[i] - back[i] - BEHIND - AHEAD - size(i).z) / size(i).x, 0.0, TURN.sin()).asin()).collect();
        Self { dims, boxes, back, fore, across, turn, inside: Vec3::new(width, wall, length), pull: 0.0, pull_vel: 0.0, held: false, half: 26.8, high: 16.75 }
    }

    /// The track: a step from each book to the next.
    pub fn slots(&self) -> Vec<f32> {
        (0..self.dims.len()).map(|i| i as f32 * STEP).collect()
    }

    /// The room each book takes in hand: its own (the track doesn't part round it).
    pub fn faces(&self) -> Vec<f32> {
        self.dims.iter().map(|d| d.width).collect()
    }

    /// How wide the view is: 0 a phone held upright … 1 a view as wide as a screen.
    fn wide(&self) -> f32 {
        crate::curve::smoothstep(0.5, 1.3, self.half / self.high.max(1e-3))
    }

    /// How far round the crate is turned: less in a narrow view, where it runs up the screen.
    fn yaw(&self) -> f32 {
        YAW * self.wide().max(0.1)
    }

    /// The view at the row's plane: half its width and height. Returns how far it zooms out to hold
    /// the crate's width (and, in a wide view, some of its length).
    pub fn view(&mut self, half: f32, high: f32) -> f32 {
        (self.half, self.high) = (half, high);
        self.zoom()
    }

    pub fn zoom(&self) -> f32 {
        // (The crate's near end is larger in the view than where the gap is.)
        let outer = self.inside.x + 2.0 * PLANK + 1.0;
        (self.half / (0.64 * outer * self.yaw().cos() + 1.5)).min(0.8)
    }

    /// A hand on the book in hand pulling it up by `share` (0 … 1, of the way to taking it out), or let
    /// go (`None`). Returns whether it is pulled past half way (let go there, it comes out to open).
    pub fn pull(&mut self, share: Option<f32>) -> bool {
        self.held = share.is_some();
        if let Some(s) = share {
            self.pull = s.clamp(0.0, 1.0);
            self.pull_vel = 0.0;
        }
        self.pull >= 0.5
    }

    /// One frame: a pull let go of falls back (unless the book is coming out: `lead` > 0). Returns
    /// whether it is still moving.
    pub fn update(&mut self, lead: f32, dt: f32) -> bool {
        if self.held || lead > 0.0 {
            return false;
        }
        critical(&mut self.pull, &mut self.pull_vel, 0.0, 14.0, dt)
    }

    /// Where book `i` stands in hand: its lean (forward positive: it leans back a little, no further
    /// than it can stand) and its foot's middle along the crate, its hindmost corner `BEHIND` clear of
    /// the back pack, turned as it is.
    fn stand(&self, i: usize) -> (f32, f32) {
        let s = self.boxes[i].size();
        let lean = -STAND.min(0.5 * (s.z / s.y).atan());
        let (sin, cos) = self.turn[i].sin_cos();
        (lean, self.back[i] + BEHIND + 0.5 * (s.x * sin + s.z * cos))
    }

    /// Book `i`'s lean (forward positive), its foot's middle along the crate and its turn toward
    /// the viewer, `p` books along the track from the one in hand (behind it positive). Behind, it
    /// rests leaning back; coming into hand it stands up about its back edge, sliding forward clear of
    /// the pack, and turns to the viewer as it gets there; flipped, it squares up and tips forward
    /// about its front edge, falling faster as it goes, onto the front pack.
    fn pose(&self, i: usize, p: f32) -> (f32, f32, f32) {
        let t = self.boxes[i].size().z;
        let (stand, at) = self.stand(i);
        if p >= 0.0 {
            let a = ease(((1.0 - p - 0.15) / 0.85).clamp(0.0, 1.0));
            let lean = -LEAN + (stand + LEAN) * a;
            let rest = self.back[i] + 0.5 * t * lean.cos();
            (lean, rest + (at - rest) * a, self.turn[i] * ease((a - 0.6) / 0.4))
        } else {
            let q = (-p / 0.85).clamp(0.0, 1.0);
            // The fall: slow off the balance, quick onto the pack; its foot slides out ahead of it.
            let lean = stand + (LEAN - stand) * q * q * (1.6 - 0.6 * q);
            let rest = self.fore[i] - 0.5 * t * lean.cos();
            (lean, at + (rest - at) * (1.0 - (1.0 - q) * (1.0 - q)), self.turn[i] * (1.0 - ease(q / 0.3)))
        }
    }

    /// How far along the track the view is, in books (`shelved[0]` is that far before the middle).
    fn along(shelved: &[Shelved], centre: f32) -> f32 {
        shelved.first().map_or(0.0, |b| (centre - b.x) / STEP)
    }

    /// The crate in the world: turned toward the viewer and round, the gap held near the middle of
    /// the view (the view follows the gap along the crate, which wanders a little from one end to the
    /// other), and swung down about the eye out of the view as the book in hand comes out to open.
    pub fn world(&self, shelved: &[Shelved], centre: f32, eye: Vec3, tilt: Quat) -> Affine3A {
        let lead = shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let held = self.held(shelved, centre, tilt);
        // About the line through the eye along the crate's width: the book left in the hand then
        // parts from the crate up between its sides, never toward one.
        let swing = Quat::from_axis_angle(held.transform_vector3(Vec3::X).normalize_or(Vec3::X), -SWING * ease((lead - 0.1) / 0.9));
        Affine3A::from_translation(eye) * Affine3A::from_quat(swing) * Affine3A::from_translation(-eye) * held
    }

    /// The crate in the world as it is flipped through (not swung away).
    fn held(&self, shelved: &[Shelved], centre: f32, tilt: Quat) -> Affine3A {
        let n = self.dims.len();
        if n == 0 {
            return Affine3A::IDENTITY;
        }
        let c = within(Self::along(shelved, centre), 0.0, (n - 1) as f32);
        let (i, f) = ((c.floor() as usize).min(n - 1), c.fract());
        let j = (i + 1).min(n - 1);
        let gap = self.stand(i).1 + (self.stand(j).1 - self.stand(i).1) * f;
        let zoom = self.zoom();
        let wander = 0.3 * self.high / zoom / (self.yaw().cos() * PITCH.sin());
        let mid = -0.5 * self.inside.z;
        let held = gap - (gap - mid) * (wander / (0.5 * self.inside.z)).min(1.0);
        let turn = tilt * Quat::from_rotation_x(PITCH) * Quat::from_rotation_y(self.yaw());
        // The gap is held right of and below the view's middle (in a narrow view, well below it): the
        // back pack, its covers to the viewer, has the room.
        let wide = self.wide();
        let anchor = Vec3::new(centre + 4.5 * wide, ROW_Y - 3.0 * wide - 4.0 * (1.0 - wide) / zoom, ROW_Z + FACE_Z);
        Affine3A::from_translation(anchor) * Affine3A::from_quat(turn) * Affine3A::from_translation(-Vec3::new(0.0, HOLD, held))
    }

    /// Each book's place: leaning in its pack, or standing in hand; a hovered one slid up a little; the
    /// book in hand lifted by a pull, and coming out to open lifted clear of the crate and then
    /// carried to the row's place while the crate swings away under it.
    pub fn place(&self, shelved: &[Shelved], centre: f32, eye: Vec3, tilt: Quat, out: &mut Vec<Placed>) {
        out.clear();
        let (swung, held) = (self.world(shelved, centre, eye, tilt), self.held(shelved, centre, tilt));
        for (i, b) in shelved.iter().enumerate() {
            // The book coming out stays in the hand: it doesn't swing away with the crate.
            let world = if b.lead > 0.0 { held } else { swung };
            let (_, turn, _) = world.to_scale_rotation_translation();
            let (d, s) = (&self.dims[i], &self.boxes[i]);
            let (lean, at, yaw) = self.pose(i, (b.x - centre) / STEP);
            let pull = PULL * self.pull * b.share;
            let lift = pull + (1.0 - pull) * ease(b.lead / 0.45);
            let lean = lean * (1.0 - lift);
            // (Turned to the viewer only as far as the crate is turned away.)
            let up = Quat::from_rotation_y(-yaw * (1.0 - lift) * self.wide()) * Quat::from_rotation_x(lean);
            // Its lower edge on the floor; slid up its own slope hovered, straight up lifted.
            let foot = Vec3::new(self.across[i], 0.5 * s.size().z * lean.sin().abs() + LIFT * lift, at) + up * Vec3::Y * (RISE * b.pop);
            let own = d.facing(turn * up, Vec3::new(s.middle().x, s.lo.y, s.middle().z), world.transform_point3(foot));
            out.push(carry(own, stance(b), ease(((b.lead - 0.25) / 0.75).clamp(0.0, 1.0))));
        }
    }

    /// The crate's planks in its own frame (`world` puts them in the world): its floor, each side
    /// and end in three slats, and battens down the outside of its sides.
    pub fn planks(&self) -> Vec<Slab> {
        let Vec3 { x: w, y: h, z: l } = self.inside;
        let (hw, hl, p) = (0.5 * w, 0.5 * l, 0.5 * PLANK);
        // The grain runs along a slab's x: along the crate for the floor and the sides.
        let lengthwise = |c: Vec3, half: Vec3, tint: f32| Slab { c, x: Vec3::Z * half.z, y: Vec3::Y * half.y, z: -Vec3::X * half.x, kind: PLANKS, tint };
        let mut out = vec![lengthwise(Vec3::new(0.0, -p, -hl), Vec3::new(hw + PLANK, p, hl + PLANK), 0.0)];
        let slat = (h - 2.0 * SLIT) / 3.0;
        for k in 0..3 {
            let y = 0.5 * slat + k as f32 * (slat + SLIT);
            for s in [-1.0f32, 1.0] {
                let seed = k * 2 + usize::from(s > 0.0);
                out.push(lengthwise(Vec3::new(s * (hw + p), y, -hl), Vec3::new(p, 0.5 * slat, hl + PLANK), 0.5 * jitter(seed, 5)));
                out.push(Slab::new(Vec3::new(0.0, y, -hl + s * (hl + p)), Vec3::new(hw, 0.5 * slat, p), PLANKS, 0.5 * jitter(seed, 9)));
            }
        }
        // Battens: at each end of the sides and every 24 or so between, the grain up them.
        let bays = (l / 24.0).round().max(1.0) as usize;
        for k in 0..=bays {
            let z = PLANK - 0.8 - (l + 2.0 * PLANK - 1.6) * k as f32 / bays as f32;
            for s in [-1.0f32, 1.0] {
                out.push(Slab {
                    c: Vec3::new(s * (hw + PLANK + 0.5 * p), 0.5 * h - p, z),
                    x: Vec3::Y * (0.5 * h + p),
                    y: Vec3::Z * 0.8,
                    z: Vec3::X * (0.5 * p),
                    kind: PLANKS,
                    tint: -0.4,
                });
            }
        }
        out
    }
}
