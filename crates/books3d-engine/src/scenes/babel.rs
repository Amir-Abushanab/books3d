//! The Library of Babel scene (`books3d_sim::scenes::babel`): the gallery round the row (its walls of
//! shelves, their books drawn as rows of spines, the vestibule with its spiral stair, the lamps), and
//! the camera standing back from the wall.

use super::boxes::{boxed, Box3, Boxes, LAMP, PLAIN, ROUND, SPINES, STONE, WOOD};
use super::{Scene, Shown};
use crate::parts::{NewRow, RowSpec, Shelf};
use books3d_sim::scenes::{self, babel, babel::Babel, Dims};
use glam::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_3, TAU};

struct Gallery {
    babel: Babel,
    room: Boxes,
    /// The default camera: eye, target, vertical field of view.
    camera: (Vec3, Vec3, f32),
    /// The room was last built round this middle of the row, and the row's books spanned this.
    built: Option<(f32, f32, f32)>,
    /// Half the first book's and the last's widths (the free span on the books' shelf reaches to them).
    edge: (f32, f32),
}

const SHELF_RGB: u32 = 0x5c_3d24;
const WALL_RGB: u32 = 0x8c_7f6a;
const STONE_RGB: u32 = 0x6e_665a;
const LAMP_RGB: u32 = 0xff_d9a0;
/// Each shelf's board: thickness and depth; the rows of spines' depth; a wall's thickness.
const BOARD: f32 = 1.2;
const DEEP: f32 = 15.0;
const SPINE_DEEP: f32 = 13.0;
const THICK: f32 = 2.0;
/// The vestibule: how deep beyond the free side, the stair's middle in it, its steps a floor and their reach.
const VESTIBULE: f32 = 46.0;
const STAIR: f32 = 22.0;
const STEPS: usize = 18;
const REACH: f32 = 15.0;
const FLOORS: i32 = 3;

/// A box at `c` turned by `r` (its half-axes along the turned x, y and z).
fn turned(c: Vec3, r: Quat, half: Vec3, kind: f32, rgb: u32) -> Box3 {
    boxed(c, r * Vec3::X * half.x, r * Vec3::Y * half.y, r * Vec3::Z * half.z, kind, rgb)
}

impl Gallery {
    /// The room round the row's middle `mid`, the books' shelf free from `lo` to `hi` across (world)
    /// for the row's own books.
    fn build(&self, mid: f32, lo: f32, hi: f32) -> Vec<Box3> {
        let (side, a) = (self.babel.side, self.babel.apothem());
        let centre = Vec3::new(mid, 0.0, babel::WALL_Z + a);
        let mut list = Vec::with_capacity(160);
        let y_mid = babel::FLOOR + 0.5 * babel::HEIGHT;
        // The three walls in view: the books' (straight ahead, its inside facing +z), the free side to
        // its left (the vestibule), the shelved one to its right; `t` turns the near wall's frame to each.
        for wall in [0, -1, 1] {
            let r = Quat::from_rotation_y(wall as f32 * FRAC_PI_3);
            let at = |inward: f32, y: f32, along: f32| centre + r * Vec3::new(along, y, -a + inward);
            if wall == -1 {
                // The free side: a pillar at each end, and the vestibule beyond.
                for s in [-1.0, 1.0] {
                    list.push(turned(at(-1.0, y_mid, s * 0.5 * side), r, Vec3::new(3.0, 0.5 * babel::HEIGHT, 3.0), WOOD, SHELF_RGB));
                }
                let deep = |inward: f32| -inward;
                let (lo_y, hi_y) = (babel::FLOOR - FLOORS as f32 * babel::HEIGHT, babel::FLOOR + (FLOORS + 1) as f32 * babel::HEIGHT);
                let (cy, hy) = (0.5 * (lo_y + hi_y), 0.5 * (hi_y - lo_y));
                list.push(turned(at(deep(VESTIBULE + THICK), cy, 0.0), r, Vec3::new(0.5 * side, hy, THICK), PLAIN, WALL_RGB));
                for s in [-1.0, 1.0] {
                    list.push(turned(
                        at(deep(0.5 * VESTIBULE), cy, s * (0.5 * side + THICK)),
                        r,
                        Vec3::new(THICK, hy, 0.5 * VESTIBULE + THICK),
                        PLAIN,
                        WALL_RGB,
                    ));
                }
                // The stair: its post, and its steps winding a turn a floor, down and up out of sight.
                let post = at(deep(STAIR), 0.0, -0.22 * side);
                list.push(boxed(post + Vec3::Y * cy, Vec3::X * 2.2, Vec3::Y * hy, Vec3::Z * 2.2, ROUND, SHELF_RGB));
                for f in -FLOORS..=FLOORS {
                    for k in 0..STEPS {
                        let turn = (k as f32 + 0.5) / STEPS as f32;
                        let y = babel::FLOOR + (f as f32 + turn) * babel::HEIGHT;
                        let s = Quat::from_rotation_y(TAU * turn);
                        list.push(turned(post + Vec3::Y * y + s * Vec3::X * (0.5 * REACH + 1.5), s, Vec3::new(0.5 * REACH, 0.8, 3.4), WOOD, SHELF_RGB));
                    }
                }
                continue;
            }
            // The wall behind its shelves, an upright at each end, and its shelves.
            list.push(turned(at(-THICK, y_mid, 0.0), r, Vec3::new(0.5 * side + THICK, 0.5 * babel::HEIGHT, THICK), PLAIN, WALL_RGB));
            for s in [-1.0, 1.0] {
                list.push(turned(at(0.5 * DEEP, y_mid, s * 0.5 * side), r, Vec3::new(1.5, 0.5 * babel::HEIGHT, 0.5 * DEEP), WOOD, SHELF_RGB));
            }
            for k in 0..babel::SHELVES {
                let seat = babel::SEAT + (k as f32 - babel::EYE_SHELF as f32) * babel::PITCH;
                list.push(turned(at(0.5 * DEEP, seat - 0.5 * BOARD, 0.0), r, Vec3::new(0.5 * side, 0.5 * BOARD, 0.5 * DEEP), WOOD, SHELF_RGB));
                // Its books, as rows of spines (round the row's own on the books' shelf).
                let seed = 0x40_2010 * (k as u32 + 3) + (wall + 2) as u32 * 0x01_0305;
                let mut row = |from: f32, to: f32| {
                    if to - from > 1.0 {
                        list.push(turned(
                            at(0.5 * SPINE_DEEP + 0.4, seat + 10.0, 0.5 * (from + to)),
                            r,
                            Vec3::new(0.5 * (to - from), 10.0, 0.5 * SPINE_DEEP),
                            SPINES,
                            seed,
                        ));
                    }
                };
                let end = 0.5 * side - 1.5;
                if wall == 0 && k == babel::EYE_SHELF {
                    row(-end, lo - mid - 0.5);
                    row(hi - mid + 0.5, end);
                } else {
                    row(-end, end);
                }
            }
        }
        // The floor and the ceiling, and the two lamps at the books' wall's upper corners.
        // (They stop short of the vestibule, so its stair sinks out of sight.)
        let reach = Vec3::new(0.95 * a, 1.0, a + 30.0);
        list.push(boxed(centre + Vec3::Y * (babel::FLOOR - 1.0), Vec3::X * reach.x, Vec3::Y, Vec3::Z * reach.z, STONE, STONE_RGB));
        list.push(boxed(centre + Vec3::Y * (babel::FLOOR + babel::HEIGHT + 1.0), Vec3::X * reach.x, Vec3::Y, Vec3::Z * reach.z, PLAIN, WALL_RGB));
        for s in [-1.0, 1.0] {
            let c = centre + Vec3::new(s * (0.5 * side - 14.0), babel::SEAT + 1.6 * babel::PITCH, -a + 24.0);
            for q in [Quat::IDENTITY, Quat::from_rotation_y(0.785), Quat::from_rotation_x(0.785)] {
                list.push(turned(c, q, Vec3::splat(2.4), LAMP, LAMP_RGB));
            }
        }
        list
    }
}

impl Scene for Gallery {
    const UPRIGHT: bool = false;
    fn place(&mut self, f: &mut scenes::Frame, centre: f32) {
        // The books stand as the row puts them (its `stage` placed them).
        f.wall = false;
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let (eye, target, _) = self.camera;
        (f.view, f.eye) = Babel::camera(eye, target, centre, lead);
        // The room moves with the row: round the middle of its books, leaving their span free.
        let (first, last) = match (f.shelved.first(), f.shelved.last()) {
            (Some(a), Some(z)) => (a.x, z.x),
            _ => (centre, centre),
        };
        let key = (0.5 * (first + last), first - self.edge.0, last + self.edge.1);
        if self.built != Some(key) {
            self.built = Some(key);
            self.room.set(self.build(key.0, key.1, key.2));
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
    let length = widths.iter().fold(0.0, |s, w| s + w) + books3d_sim::GAP * widths.len() as f32 + dims.iter().fold(0.0f32, |m, d| m.max(d.face));
    let edge = (0.5 * widths.first().copied().unwrap_or(0.0), 0.5 * widths.last().copied().unwrap_or(0.0));
    let spec = RowSpec { faces: dims.iter().map(|d| d.face).collect(), widths, slots: None, ends: false, lead_s: 1.0, selected };
    Shown::boxed(new_row, spec, Gallery { babel: Babel::new(length), room: Boxes::default(), camera: crate::CAMERA, built: None, edge })
}
