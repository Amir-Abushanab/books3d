//! A spiral bookcase: the books stand spine-out on a shelf that winds up round a column, and the case
//! turns (and sinks as it turns) to bring the book in hand round to the front. The book in hand turns
//! face-out at the front, as in the row, and comes a little out from the shelf; those round the back,
//! behind the column, can't be picked.

use super::{carry, stance, Dims, Placed};
use crate::shelf::{Shelved, ROW_Y, ROW_Z};
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

/// The books' spines stand on a circle this wide (world), round a column this wide; the shelf
/// climbs this much a turn, and is this thick.
pub const RADIUS: f32 = 19.0;
pub const COLUMN: f32 = 4.5;
pub const PITCH: f32 = 27.0;
pub const SHELF: f32 = 0.9;
/// The book in hand comes out from the shelf this far, a hovered one this far.
const OUT: f32 = 2.5;
const HOVER: f32 = 1.2;
/// A book round further than this (its cosine) is behind the column and can't be picked.
const HIDDEN: f32 = -0.2;

/// The case's axis (world).
pub fn axis(centre: f32) -> Vec3 {
    Vec3::new(centre, 0.0, ROW_Z - RADIUS)
}

#[derive(Clone, Debug)]
pub struct Spiral {
    dims: Vec<Dims>,
}

impl Spiral {
    pub fn new(dims: Vec<Dims>) -> Self {
        Self { dims }
    }

    /// The angle round the case of a point `u` along the track from the book in hand (its spine's arc).
    pub fn angle(u: f32) -> f32 {
        u / RADIUS
    }

    /// The shelf's height under the book in hand's seat at angle `theta` from the front.
    pub fn rise(theta: f32) -> f32 {
        PITCH * theta / TAU
    }

    /// Each book's place: on the shelf round the case, spine out (the book in hand face-out at the
    /// front, out from the shelf); carried to the row's place as it comes forward to open.
    pub fn place(&self, shelved: &[Shelved], centre: f32, out: &mut Vec<Placed>) {
        out.clear();
        let a = axis(centre);
        for (i, b) in shelved.iter().enumerate() {
            let d = self.dims[i];
            let theta = Self::angle(b.x - centre);
            // Spine out, its middle half its depth in from the spines' circle; face-out, half its
            // thickness in; out from the shelf as it comes into hand.
            let inset = 0.5 * (d.depth + (d.width - d.depth) * b.turn);
            let r = RADIUS - inset + OUT * b.share + HOVER * b.pop;
            let at = a + Vec3::new(r * theta.sin(), ROW_Y + Self::rise(theta), r * theta.cos());
            let own = Placed { at, frame: Quat::from_rotation_y(theta), turn: b.turn, pick: theta.cos() > HIDDEN, seat: 1.0 };
            out.push(carry(own, stance(b), b.lead));
        }
    }
}
