//! The stack scene (`books3d_sim::scenes::stack`): the piles on their board, the book in hand stood
//! before its pile, and the floor under the board.

use super::boxes::{mist, shade, slab, Boxes};
use super::{Scene, Shown};
use crate::parts::{NewRow, RowSpec, Shelf};
use books3d_sim::scenes::{self, stack::Stack, Dims, Slab};
use glam::{Quat, Vec3};

struct Piles {
    stack: Stack,
    /// The board, in the piles' own frame.
    board: Vec<Slab>,
    boxes: Boxes,
}

/// The board's wood.
const WOOD_RGB: u32 = 0x9a_7044;
/// The floor under the board takes its shadow this many times as dark as the wall takes the books'.
const FLOOR: f32 = 1.0;

impl Scene for Piles {
    const UPRIGHT: bool = true;
    fn view(&mut self, half: f32, high: f32) -> f32 {
        let zoom = self.stack.view(half, high, crate::CAMERA.0);
        // (A narrow view sets the piles apart: the board is as long as they are.)
        self.board = self.stack.board();
        zoom
    }
    fn place(&mut self, f: &mut scenes::Frame, centre: f32) {
        // The books lie on each other: the pointer doesn't tilt them.
        f.tilt = Quat::IDENTITY;
        self.stack.place(&f.shelved, centre, f.eye, &mut f.placed);
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let k = self.stack.scale(lead);
        f.view = glam::Mat4::from_scale(Vec3::new(k, k, 1.0));
        // The wall is the open book's: until the book in hand is out, a shade in its place takes the
        // shadow it will take, coming in once the piles have swung out from in front of it.
        f.wall = lead >= 1.0;
        let world = self.stack.world(&f.shelved, centre, f.eye);
        let boxes = self.board.iter().map(|s| slab(&s.moved(&world), WOOD_RGB)).collect();
        let (under, foot) = self.stack.floor();
        let v = |v: Vec3| world.transform_vector3(v);
        let floor = shade(
            world.transform_point3(under),
            v(Vec3::X * (foot[0] + 150.0)),
            v(Vec3::Y * 0.01),
            v(Vec3::Z * 150.0),
            FLOOR * (1.0 - scenes::ease(lead / 0.6)),
            foot,
        );
        let h = 0.5 * crate::WALL_SIZE;
        let behind = crate::WALL_CENTER - Vec3::Z * (crate::ROW_WALL_BACK + 0.01);
        let wall = shade(behind, Vec3::X * h, Vec3::Z * 0.01, -Vec3::Y * h, scenes::ease((lead - 0.8) / 0.2), [0.0; 2]);
        let shades = [floor, wall];
        let mists = self.stack.mists(&f.shelved, centre, f.eye).map(|s| mist(s.c, s.x, s.y, s.z, s.tint));
        self.boxes.lay(boxes, if f.wall { &[] } else { &shades }, if f.wall { &[] } else { &mists });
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
        self.boxes.draw(device, queue, format, layout, pass, cast);
    }
}

/// A stack of these books (`selected` in hand), its row made by `new_row` (the `shelf` part's).
pub(crate) fn new(new_row: NewRow, dims: Vec<Dims>, selected: usize) -> Box<dyn Shelf> {
    let widths: Vec<f32> = dims.iter().map(|d| d.width).collect();
    let stack = Stack::new(dims);
    let spec = RowSpec { faces: widths.clone(), widths, slots: Some(stack.slots()), ends: false, lead_s: 0.8, selected };
    let board = stack.board();
    Shown::boxed(new_row, spec, Piles { stack, board, boxes: Boxes::casting() })
}
