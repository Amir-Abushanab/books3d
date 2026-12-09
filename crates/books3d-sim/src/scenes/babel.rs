//! The Library of Babel: the shelf is the eye-level shelf of one wall of a hexagonal gallery, its other
//! shelves and the next wall full of books much alike, a vestibule through the free side beside it
//! where a spiral stair sinks and climbs out of sight, and two lamps. The books stand as the row puts
//! them; the room moves with the row, so they stay on its shelf, and the camera stands back from the
//! wall with a wider view, coming back to the row's own as the book in hand comes forward to open.

use crate::shelf::{ROW_Y, ROW_Z};
use glam::{Mat4, Vec3};

/// The wall behind the books (its face), the shelves' pitch, how many, and which the books are on.
pub const WALL_Z: f32 = ROW_Z - 9.4;
pub const PITCH: f32 = 26.0;
pub const SHELVES: usize = 5;
pub const EYE_SHELF: usize = 2;
/// The books' seat, and the floor (a little below the lowest shelf) and the ceiling.
pub const SEAT: f32 = ROW_Y - 10.1;
pub const FLOOR: f32 = SEAT - EYE_SHELF as f32 * PITCH - 5.0;
pub const HEIGHT: f32 = 150.0;
/// A wall's length at least (32 books to a shelf), and beyond the row's books.
const SIDE: f32 = 100.0;
const SIDE_MORE: f32 = 10.0;
/// The camera while browsing: back from the wall, above the books, looking down a little, wider.
const BACK: f32 = 112.0;
const ABOVE: f32 = 9.0;
const PITCH_DOWN: f32 = 0.1;
/// Its field of view, as how far it zooms out from the stage's (18°): tan 9° over tan 28° (a scale
/// across and up in view space, so no tangent is taken at run time).
const ZOOM: f32 = 0.297_9;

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

    /// The camera, as a move of the stage's view from `eye` toward `target`, in its view space, and
    /// its eye: back from the wall and wider while browsing, the stage's own (identity) as the book in
    /// hand comes forward to open (`lead` 1), eased.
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
