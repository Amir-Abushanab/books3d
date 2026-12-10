//! The Library of Babel scene (`books3d_sim::scenes::babel`): the hexagonal gallery round the row (the
//! walk and its railing round the air shaft, the shelved walls, their books drawn as rows of spines,
//! the storeys under and over it through the shaft), lit by its own hanging lamps, and the camera
//! across the shaft.

use super::boxes::{boxed, Box3, Boxes, PLAIN, SPINES, STONE, WOOD};
use super::{Scene, Shown};
use crate::parts::{NewRow, RowSpec, Shelf};
use books3d_sim::scenes::{self, babel, babel::Babel, Dims};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_3;

struct Gallery {
    babel: Babel,
    room: Boxes,
    dims: Vec<Dims>,
    /// The default camera: eye, target, vertical field of view.
    camera: (Vec3, Vec3, f32),
    /// The room was last built round this middle of the row, and the row's books spanned this.
    built: Option<(f32, f32, f32)>,
    /// How far past the middles of the first and last books their shelf is kept free (a book
    /// face-out is wider than its spine).
    edge: f32,
}

const SHELF_RGB: u32 = 0x6b_4426;
const WALL_RGB: u32 = 0x8a_7a62;
const STONE_RGB: u32 = 0x74_6c60;
const RAIL_RGB: u32 = 0x3c_2a1c;
const CHAIN_RGB: u32 = 0x20_1a14;
const GLOW_RGB: u32 = 0xff_b668;
/// A lamp hangs this far under the ceiling, this far out from its wall; its glow's reach.
const HANG: f32 = 22.0;
const OUT: f32 = 20.0;
const GLOW: f32 = 20.0;

/// A box in the library's own light (`kind` from 10, its colour packed): `lamp` is placed from its
/// middle along its x and along its y or z, whichever it is the longer in, and what the lamp is off
/// it the other way dims it (not a row of spines: its colour is its seed).
fn lit(c: Vec3, x: Vec3, y: Vec3, z: Vec3, kind: f32, rgb: u32, lamp: Vec3) -> Box3 {
    let to = lamp - c;
    let along = |axis: Vec3| to.dot(axis.normalize_or_zero());
    let (across, off) = if y.length_squared() > z.length_squared() { (along(y), along(z)) } else { (along(z), along(y)) };
    let dim = if kind == SPINES { 1.0 } else { 0.3 + 0.7 / (1.0 + off * off / 3600.0) };
    let ch = |s: u32| ((((rgb >> s) & 255) as f32 * dim) as u32) << s;
    [c.extend(kind + 10.0).into(), x.extend((ch(16) | ch(8) | ch(0)) as f32).into(), y.extend(along(x)).into(), z.extend(across).into()]
}

impl Gallery {
    /// The room round the row's middle `mid`, the books' shelf free from `lo` to `hi` across (world)
    /// for the row's own books: its solids, and its lamps' glows.
    fn build(&self, mid: f32, lo: f32, hi: f32) -> (Vec<Box3>, Vec<Box3>) {
        let (side, a) = (self.babel.side, self.babel.apothem());
        let centre = Vec3::new(mid, 0.0, babel::WALL_Z + a);
        let (mut list, mut glows) = (Vec::with_capacity(280), Vec::with_capacity(6));
        let high = babel::HEIGHT - babel::SLAB;
        // This storey and, through the shaft, the top of the one under it and the foot of the one over.
        for storey in [0i32, -1, 1] {
            let floor = babel::FLOOR + storey as f32 * babel::HEIGHT;
            let (top, y_mid) = (floor + high, floor + 0.5 * high);
            for wall in 0..6 {
                let r = Quat::from_rotation_y(wall as f32 * FRAC_PI_3);
                let at = |inward: f32, y: f32, along: f32| centre + r * Vec3::new(along, y, -a + inward);
                // The walls in view, shelved, each with its lamp: the books' (0) and the two beside it.
                // (The free sides, where the vestibules are, are behind the eye.)
                let near = matches!(wall, 0 | 1 | 5);
                let lamp = at(OUT, top - HANG, 0.0);
                let put = |list: &mut Vec<Box3>, c: Vec3, half: Vec3, kind: f32, rgb: u32| {
                    list.push(lit(c, r * Vec3::X * half.x, Vec3::Y * half.y, r * Vec3::Z * half.z, kind, rgb, lamp));
                };
                if storey >= 0 {
                    // The walk and the ceiling over it, and the railing at the shaft's edge.
                    let walk = Vec3::new(0.5 * side + 10.0, 0.5 * babel::SLAB, 0.5 * babel::WALK);
                    put(&mut list, at(0.5 * babel::WALK, floor - 0.5 * babel::SLAB, 0.0), walk, STONE, STONE_RGB);
                    put(&mut list, at(0.5 * babel::WALK, top + 0.5 * babel::SLAB, 0.0), walk, PLAIN, WALL_RGB);
                    let inner = 0.5 * side - 0.577 * babel::WALK;
                    put(&mut list, at(babel::WALK - 0.8, floor + babel::RAIL, 0.0), Vec3::new(inner + 1.0, 0.6, 1.0), WOOD, RAIL_RGB);
                    if near && storey == 0 {
                        for k in 0..13 {
                            let along = (k as f32 / 6.0 - 1.0) * inner;
                            put(&mut list, at(babel::WALK - 0.8, floor + 0.5 * babel::RAIL, along), Vec3::new(0.45, 0.5 * babel::RAIL, 0.45), WOOD, RAIL_RGB);
                        }
                    } else {
                        put(&mut list, at(babel::WALK - 0.8, floor + 0.5 * babel::RAIL, 0.0), Vec3::new(inner, 0.5 * babel::RAIL, 0.3), WOOD, RAIL_RGB);
                    }
                }
                let wall_half = Vec3::new(0.5 * side + babel::THICK, 0.5 * babel::HEIGHT, babel::THICK);
                if !near {
                    put(&mut list, at(-babel::THICK, y_mid, 0.0), wall_half, PLAIN, WALL_RGB);
                    continue;
                }
                glows.push(boxed(lamp, Vec3::X * GLOW, Vec3::Y * GLOW, Vec3::Z * GLOW, 10.0, GLOW_RGB));
                put(&mut list, lamp + Vec3::Y * 0.5 * HANG, Vec3::new(0.12, 0.5 * HANG - 2.0, 0.12), PLAIN, CHAIN_RGB);
                // A shelved wall: an upright at each end, its boards, and its books as rows of spines.
                for s in [-1.0, 1.0] {
                    put(&mut list, at(0.5 * babel::DEEP, y_mid, s * 0.5 * side), Vec3::new(1.5, 0.5 * high, 0.5 * babel::DEEP), WOOD, SHELF_RGB);
                }
                let own = storey == 0 && wall == 0;
                if own {
                    // Round the row's own books: the wall, their board and the one over them, and the
                    // books beside them (the scene's own solids, which its tests hold the books to).
                    for (k, s) in self.babel.near(mid, lo, hi).iter().enumerate() {
                        let (kind, rgb) = match s.kind {
                            0 => (WOOD, SHELF_RGB),
                            1 => (PLAIN, WALL_RGB),
                            _ => (SPINES, 0x40_2010 * 5 + 0x02_060a + k as u32),
                        };
                        list.push(lit(s.c, s.x, s.y, s.z, kind, rgb, lamp));
                    }
                } else {
                    put(&mut list, at(-babel::THICK, y_mid, 0.0), wall_half, PLAIN, WALL_RGB);
                }
                // (Under this storey only the upper shelves show, over it the lower ones.)
                for k in [2, 0, 0][(storey + 1) as usize]..[babel::SHELVES, babel::SHELVES, 3][(storey + 1) as usize] {
                    let seat = babel::SEAT + storey as f32 * babel::HEIGHT + (k as f32 - babel::EYE_SHELF as f32) * babel::PITCH;
                    if !(own && (k == babel::EYE_SHELF || k == babel::EYE_SHELF + 1)) {
                        put(
                            &mut list,
                            at(0.5 * babel::DEEP, seat - 0.5 * babel::BOARD, 0.0),
                            Vec3::new(0.5 * side, 0.5 * babel::BOARD, 0.5 * babel::DEEP),
                            WOOD,
                            SHELF_RGB,
                        );
                    }
                    if !(own && k == babel::EYE_SHELF) {
                        let seed = 0x40_2010 * (k as u32 + 3) + (wall as u32 + 2) * 0x01_0305 + (storey + 1) as u32 * 0x07_0b0d;
                        let half = Vec3::new(0.5 * side - 1.5, 0.5 * babel::SPINES.1, 0.5 * babel::SPINES.0);
                        put(&mut list, at(0.5 * babel::SPINES.0 + 0.4, seat + 0.5 * babel::SPINES.1, 0.0), half, SPINES, seed);
                    }
                }
            }
        }
        // The shaft, the walks and the vestibule closed far over and under what shows.
        for s in [-1.0, 2.0] {
            let c = centre + Vec3::Y * (babel::FLOOR + s * babel::HEIGHT);
            list.push(lit(c, Vec3::X * (2.0 * a), Vec3::Y, Vec3::Z * (2.0 * a), PLAIN, CHAIN_RGB, c + Vec3::Y * 400.0));
        }
        (list, glows)
    }
}

impl Scene for Gallery {
    const UPRIGHT: bool = false;
    fn place(&mut self, f: &mut scenes::Frame, centre: f32) {
        // The books stand as the row puts them (its `stage` placed them): a top-bound one is lifted
        // over its board as it rolls face-out.
        f.wall = false;
        for (p, d) in f.placed.iter_mut().zip(&self.dims) {
            p.at.y += Babel::lift(d, p.turn);
        }
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let (eye, target, _) = self.camera;
        (f.view, f.eye) = Babel::camera(eye, target, centre, lead);
        // The room moves with the row: round the middle of its books, leaving their span free.
        let (first, last) = match (f.shelved.first(), f.shelved.last()) {
            (Some(a), Some(z)) => (a.x, z.x),
            _ => (centre, centre),
        };
        let key = (0.5 * (first + last), first - self.edge, last + self.edge);
        if self.built != Some(key) {
            self.built = Some(key);
            let (list, glows) = self.build(key.0, key.1, key.2);
            self.room.put(list, &glows);
        }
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
        self.room.draw(device, queue, format, layout, pass, cast);
    }
}

/// The Library of Babel round these books (`selected` in hand), its row made by `new_row` (the
/// `shelf` part's); `camera`: the stage's own.
pub(crate) fn new(new_row: NewRow, dims: Vec<Dims>, selected: usize) -> Box<dyn Shelf> {
    let widths: Vec<f32> = dims.iter().map(|d| d.width).collect();
    let edge = 0.5 * dims.iter().fold(0.0f32, |m, d| m.max(d.face)) + 0.6;
    let length = widths.iter().fold(0.0, |s, w| s + w) + books3d_sim::GAP * widths.len() as f32 + 2.0 * edge;
    let spec = RowSpec { faces: dims.iter().map(|d| d.face).collect(), widths, slots: None, ends: false, lead_s: 1.0, selected };
    Shown::boxed(new_row, spec, Gallery { babel: Babel::new(length), room: Boxes::default(), dims, camera: crate::CAMERA, built: None, edge })
}
