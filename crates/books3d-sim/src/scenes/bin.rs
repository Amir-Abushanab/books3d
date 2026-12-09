//! A crate: the books stand face-forward one behind another in a wooden crate seen from above, and
//! are flipped through as records are. The books before the one in hand lean forward, flipped past;
//! the one in hand leans back a little, lifted to be seen; those behind it rest leaning back. The crate
//! moves in depth with the track so the book in hand stays where it is; a press on it and a pull
//! upward lifts it out (`Pull`), and let go past half way it comes out to open.

use super::{carry, critical, ease, stance, Dims, Placed};
use crate::curve::smoothstep;
use crate::shelf::{Shelved, FACE_Z, ROW_Y, ROW_Z};
use glam::{Quat, Vec3};

/// The crate is seen from above: tilted toward the viewer by this much (radians).
const TILT: f32 = 0.7;
/// Leaning forward (flipped past), back (the book in hand) and at rest behind it (radians).
const FORWARD: f32 = 0.55;
const BACK: f32 = -0.6;
const REST: f32 = -0.2;
/// The book in hand rises out of the crate by this much as it comes into hand, a hovered one by this.
const LIFT: f32 = 3.0;
const HOVER: f32 = 1.5;
/// Between neighbours along the crate beyond their thickness, and the room around the book in hand.
pub const SPACING: f32 = 0.35;
pub const PART: f32 = 5.0;
/// The crate inside: its width, its walls' height, and the room before the first book and after the
/// last (world).
pub const INSIDE: f32 = 17.5;
pub const WALL: f32 = 7.0;
const FRONT: f32 = 6.0;
const BACKROOM: f32 = 4.0;
/// A pull upward on the book in hand lifts it this share of the way out, at most.
const PULL: f32 = 0.4;

/// A crate's books and the pull on the one in hand.
#[derive(Clone, Debug)]
pub struct Bin {
    dims: Vec<Dims>,
    /// How far the book in hand is pulled up (0 … 1 of `PULL`), its speed, and whether a hand holds it.
    pull: f32,
    pull_vel: f32,
    held: bool,
    /// A narrow view zooms out to show the crate (1: not at all).
    zoom: f32,
}

/// The crate's frame: where the book in hand's foot stands, and how the crate is turned.
fn pivot() -> Vec3 {
    Vec3::new(0.0, ROW_Y - 12.5, ROW_Z + FACE_Z)
}

fn tilt() -> Quat {
    Quat::from_rotation_x(TILT)
}

impl Bin {
    pub fn new(dims: Vec<Dims>) -> Self {
        Self { dims, pull: 0.0, pull_vel: 0.0, held: false, zoom: 1.0 }
    }

    /// The track: each book its thickness and the spacing from the one before.
    pub fn slots(&self) -> Vec<f32> {
        let mut t = 0.0;
        (0..self.dims.len())
            .map(|i| {
                if i > 0 {
                    t += 0.5 * (self.dims[i - 1].width + self.dims[i].width) + SPACING;
                }
                t
            })
            .collect()
    }

    /// The room each book takes in hand (the row parts round it): its thickness and `PART`.
    pub fn faces(&self) -> Vec<f32> {
        self.dims.iter().map(|d| d.width + PART).collect()
    }

    /// The view at the books' plane: half its width. Returns how far a narrow view zooms out.
    pub fn view(&mut self, half: f32) -> f32 {
        self.zoom = (half / (0.5 * INSIDE + 3.0)).min(1.0);
        self.zoom
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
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

    /// How far a book leans (radians, forward positive) `u` along the track from the book in hand.
    fn lean(u: f32) -> f32 {
        FORWARD * smoothstep(0.5, 1.5, -u) + BACK * (1.0 - smoothstep(0.0, 1.0, u.abs())) + REST * smoothstep(0.5, 1.5, u)
    }

    /// Where a book `u` along the track from the book in hand stands along the crate (toward the
    /// viewer positive): a book leaning forward takes more room, so the ones before it don't cut it.
    fn along(u: f32) -> f32 {
        -u / Self::lean(u).cos().max(0.4)
    }

    /// Each book's place: standing in the crate, leaning as it is flipped, the book in hand lifted
    /// (and pulled up); carried to the row's place as it comes forward to open.
    pub fn place(&self, shelved: &[Shelved], centre: f32, out: &mut Vec<Placed>) {
        out.clear();
        let (p, r) = (pivot() + Vec3::X * centre, tilt());
        for (i, b) in shelved.iter().enumerate() {
            let d = self.dims[i];
            let u = b.x - centre;
            let lean = Self::lean(u);
            let lift = LIFT * ease(b.share) + HOVER * b.pop;
            let local = Vec3::new(0.0, lift, Self::along(u)) + Quat::from_rotation_x(lean) * Vec3::Y * (0.5 * d.height);
            let own = Placed { at: p + r * local, frame: r * Quat::from_rotation_x(lean), turn: 1.0, pick: true };
            let own = carry(own, stance(b), PULL * self.pull * b.share);
            out.push(carry(own, stance(b), b.lead));
        }
    }

    /// The crate (its floor's middle, its turn, its inside's length) as the books stand now: it moves
    /// with them.
    pub fn crate_at(&self, shelved: &[Shelved], centre: f32) -> (Vec3, Quat, f32) {
        let (front, back) = match (shelved.first(), shelved.last()) {
            (Some(a), Some(z)) => (Self::along(a.x - centre) + FRONT, Self::along(z.x - centre) - BACKROOM),
            _ => (FRONT, -BACKROOM),
        };
        (pivot() + Vec3::X * centre + tilt() * Vec3::Z * (0.5 * (front + back)), tilt(), front - back)
    }
}
