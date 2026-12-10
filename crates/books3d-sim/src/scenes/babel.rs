//! The Library of Babel: a hexagonal gallery round an air shaft, a low railing at the shaft's edge, the
//! walls beyond the walk lined with five shelves each, the same gallery above and below. The row's
//! books stand as the row puts them, on the eye-level shelf of the wall across the shaft, among rows
//! of books much alike; the room moves with the row, so they stay on its shelf. Browsing, the camera
//! is out over the shaft, looking across at the wall and a little down with a wide view: the wall,
//! its walk and railing, the storey under it through the shaft. As the book in hand comes forward to
//! open it comes back to the row's own.

use super::{Dims, Slab};
use crate::shelf::{ROW_Y, ROW_Z};
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// The wall behind the books (its face: behind the back of a book half as deep again as most), the
/// shelves' pitch, how many, and which the books are on.
pub const WALL_Z: f32 = ROW_Z - 15.0;
pub const PITCH: f32 = 26.0;
pub const SHELVES: usize = 5;
pub const EYE_SHELF: usize = 2;
/// The books' seat, and the floor (a little below the lowest shelf).
pub const SEAT: f32 = ROW_Y - 10.2;
pub const FLOOR: f32 = SEAT - EYE_SHELF as f32 * PITCH - 5.0;
/// A storey: its shelves and the floor over them (this thick).
pub const SLAB: f32 = 6.0;
pub const HEIGHT: f32 = SHELVES as f32 * PITCH + 4.0 + SLAB;
/// The walk between a wall and the shaft, and the railing at its edge.
pub const WALK: f32 = 26.0;
pub const RAIL: f32 = 14.0;
/// Each shelf's board (its thickness, and its depth: the book in hand stands face-out at its front),
/// the rows of spines on it (their depth, to the line of the row's own spines, and height), and a
/// wall's thickness.
pub const BOARD: f32 = 1.2;
pub const DEEP: f32 = 26.0;
pub const SPINES: (f32, f32) = (18.6, 20.0);
pub const THICK: f32 = 2.0;
/// A wall's length at least (32 books to a shelf), and beyond the row's books.
const SIDE: f32 = 100.0;
const SIDE_MORE: f32 = 10.0;
/// The camera while browsing: back from the wall (out over the shaft), above the books, looking
/// down a little, wider.
const BACK: f32 = 140.0;
const ABOVE: f32 = 9.0;
const PITCH_DOWN: f32 = 0.2;
/// Its field of view, as how far it zooms out from the stage's (18°): tan 9° over tan 35° (a scale
/// across and up in view space, so no tangent is taken at run time).
const ZOOM: f32 = 0.226_2;

/// A gallery round a row of books `length` long (world, its track's span).
#[derive(Clone, Copy, Debug)]
pub struct Babel {
    pub side: f32,
}

impl Babel {
    pub fn new(length: f32) -> Self {
        Self { side: SIDE.max(length + SIDE_MORE) }
    }

    /// The hexagon's apothem.
    pub fn apothem(&self) -> f32 {
        0.5 * self.side * 3f32.sqrt()
    }

    /// The solids round the row's books, the gallery's middle across at `mid` and the books' shelf
    /// free from `lo` to `hi`: the wall behind them, the board they stand on and the one over them,
    /// and the rows of other books on their shelf to either side (kinds: 1 the wall, 0 a board, 5 a
    /// row of spines).
    pub fn near(&self, mid: f32, lo: f32, hi: f32) -> Vec<Slab> {
        let (half, end) = (0.5 * self.side, 0.5 * self.side - 1.5);
        let wall = Slab::new(Vec3::new(mid, FLOOR + 0.5 * HEIGHT, WALL_Z - THICK), Vec3::new(half + THICK, 0.5 * HEIGHT, THICK), 1, 0.0);
        let board = |seat: f32| Slab::new(Vec3::new(mid, seat - 0.5 * BOARD, WALL_Z + 0.5 * DEEP), Vec3::new(half, 0.5 * BOARD, 0.5 * DEEP), 0, 0.0);
        let mut out = vec![wall, board(SEAT), board(SEAT + PITCH)];
        for (from, to) in [(mid - end, lo - 0.5), (hi + 0.5, mid + end)] {
            if to - from > 1.0 {
                let c = Vec3::new(0.5 * (from + to), SEAT + 0.5 * SPINES.1, WALL_Z + 0.5 * SPINES.0 + 0.4);
                out.push(Slab::new(c, Vec3::new(0.5 * (to - from), 0.5 * SPINES.1, 0.5 * SPINES.0), 5, 0.0));
            }
        }
        out
    }

    /// How far a book turned `turn` of the way face-out is lifted off the row's seat: a top-bound book
    /// rolls a quarter in its own face as it turns, and the corner it rolls over would dip through
    /// the board it stands on (nothing at rest, spine out or face-out).
    pub fn lift(d: &Dims, turn: f32) -> f32 {
        if !d.top {
            return 0.0;
        }
        let solid = d.solid();
        let (half, middle) = (0.5 * solid.size(), solid.middle());
        // Its foot's height from its pose's own place, as the stage poses it in the row.
        let foot = |t: f32| {
            let own = Quat::from_rotation_z(-FRAC_PI_2 * t) * Quat::from_rotation_y(FRAC_PI_2 * (1.0 - t));
            let reach = (own * Vec3::X).y.abs() * half.x + (own * Vec3::Y).y.abs() * half.y + (own * Vec3::Z).y.abs() * half.z;
            (own * middle).y - reach - t * 0.5 * (d.height - d.depth)
        };
        // (And a hair clear of the board on the way.)
        (foot(0.0).min(foot(1.0)) - foot(turn)).max(0.0) + 0.3 * (4.0 * turn * (1.0 - turn)).max(0.0).sqrt()
    }

    /// The camera, as a move of the stage's view from `eye` toward `target`, in its view space, and
    /// its eye: out over the shaft and wider while browsing, the stage's own (identity)
    /// as the book in hand comes forward to open (`lead` 1), eased.
    pub fn camera(eye: Vec3, target: Vec3, centre: f32, lead: f32) -> (Mat4, Vec3) {
        let w = lead * lead * (3.0 - 2.0 * lead);
        if w >= 1.0 {
            return (Mat4::IDENTITY, eye);
        }
        let own = Vec3::new(centre, ROW_Y + ABOVE, WALL_Z + BACK);
        let e = own.lerp(eye, w);
        let dir = Vec3::new(0.0, -PITCH_DOWN.sin(), -PITCH_DOWN.cos()).lerp((target - eye).normalize(), w).normalize();
        let zoom = ZOOM + (1.0 - ZOOM) * w;
        let look = |from: Vec3, to: Vec3| glam::camera::rh::view::look_at_mat4(from, to, Vec3::Y);
        let view = Mat4::from_scale(Vec3::new(zoom, zoom, 1.0)) * look(e, e + dir) * look(eye, target).inverse();
        (view, e)
    }
}
