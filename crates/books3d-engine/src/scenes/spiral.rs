//! The spiral bookcase scene (`books3d_sim::scenes::spiral`): the books round the case, and the case
//! (its column and the shelf winding up round it) turning and sinking with them.

use super::boxes::{boxed, Box3, Boxes, ROUND, WOOD};
use super::{Scene, Shown};
use crate::parts::{NewRow, RowSpec, Shelf};
use books3d_sim::scenes::{self, spiral, spiral::Spiral, Dims};
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

struct Case {
    spiral: Spiral,
    wood: Boxes,
    /// The track's length either side of the first book, as angles (the shelf runs a little past the
    /// books).
    span: (f32, f32),
}

const SHELF_RGB: u32 = 0x6e_4a2e;
const COLUMN_RGB: u32 = 0x5a_3c26;
/// Shelf pieces a turn, and the column's sides.
const PIECES: f32 = 96.0;
const SIDES: usize = 12;
/// The book in hand parts its neighbours a little more than in the row: round the case they fall away
/// behind its board's edges.
const PART: f32 = 4.0;

impl Scene for Case {
    const UPRIGHT: bool = false;
    fn place(&mut self, f: &mut scenes::Frame, centre: f32) {
        self.spiral.place(&f.shelved, centre, &mut f.placed);
        f.wall = false;
        // Where the first book is round the case now: the shelf runs from a little before it to a
        // little past the last.
        let first = f.shelved.first().map_or(0.0, |b| Spiral::angle(b.x - centre));
        let last = f.shelved.last().map_or(0.0, |b| Spiral::angle(b.x - centre));
        let (from, to) = (first - self.span.0, last + self.span.1);
        let a = spiral::axis(centre);
        let mut list: Vec<Box3> = Vec::new();
        let step = TAU / PIECES;
        let n = ((to - from) / step).ceil().max(1.0) as usize;
        let mid = 0.5 * (spiral::RADIUS + spiral::COLUMN);
        let half = 0.5 * (spiral::RADIUS - spiral::COLUMN) + 0.6;
        let slope = (spiral::PITCH / (TAU * (spiral::RADIUS + 0.6))).atan();
        for k in 0..n {
            let t = from + (k as f32 + 0.5) * step;
            // Each piece follows the climb at the shelf's outer edge.
            let r = Quat::from_rotation_y(t) * Quat::from_rotation_z(slope);
            let c = a + Vec3::Y * (books3d_sim::ROW_Y - 10.0 - 0.5 * spiral::SHELF + Spiral::rise(t)) + r * Vec3::Z * mid;
            let w = (spiral::RADIUS + 0.6) * (0.5 * step).tan() / slope.cos() + 0.05;
            list.push(boxed(c, r * Vec3::X * w, Vec3::Y * (0.5 * spiral::SHELF), r * Vec3::Z * half, WOOD, SHELF_RGB));
        }
        // The column, from below the shelf's lowest turn to above its highest.
        let (lo, hi) = (Spiral::rise(from) - 30.0, Spiral::rise(to) + 30.0);
        let cy = books3d_sim::ROW_Y + 0.5 * (lo + hi);
        let side = spiral::COLUMN * (PI / SIDES as f32).tan();
        for k in 0..SIDES {
            let r = Quat::from_rotation_y((k as f32 + 0.5) * TAU / SIDES as f32);
            list.push(boxed(
                a + Vec3::Y * cy + r * Vec3::Z * (spiral::COLUMN - 0.5),
                r * Vec3::X * side,
                Vec3::Y * (0.5 * (hi - lo)),
                r * Vec3::Z * 0.5,
                ROUND,
                COLUMN_RGB,
            ));
        }
        self.wood.set(list);
    }
    fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layout: &wgpu::BindGroupLayout,
        pass: &mut wgpu::RenderPass<'_>,
        cast: bool,
    ) {
        self.wood.draw(device, queue, format, layout, pass, cast);
    }
}

/// A spiral bookcase of these books (`selected` in hand), its row made by `new_row` (the `shelf` part's).
pub(crate) fn new(new_row: NewRow, dims: Vec<Dims>, selected: usize) -> Box<dyn Shelf> {
    let span = (dims.first().map_or(0.0, |d| d.width) / spiral::RADIUS + 0.4, dims.last().map_or(0.0, |d| d.width) / spiral::RADIUS + 0.4);
    let (widths, faces) = (dims.iter().map(|d| d.width).collect(), dims.iter().map(|d| d.face + PART).collect());
    let spec = RowSpec { widths, faces, slots: None, ends: false, lead_s: 0.65, selected };
    Shown::boxed(new_row, spec, Case { spiral: Spiral::new(dims), wood: Boxes::default(), span })
}
