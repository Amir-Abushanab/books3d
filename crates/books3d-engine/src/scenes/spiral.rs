//! The spiral bookcase scene (`books3d_sim::scenes::spiral`): the books on the treads of a stair
//! round a newel, the case turning and sinking to bring each round, and the floor under it.

use super::boxes::{mist, shade, slab, Boxes};
use super::{Scene, Shown};
use crate::parts::{NewRow, RowSpec, Shelf};
use books3d_sim::scenes::{self, spiral::Spiral, Dims, Slab};
use glam::{Quat, Vec3};

struct Case {
    spiral: Spiral,
    /// The newel and the treads, in the case's own frame.
    wood: Vec<Slab>,
    boxes: Boxes,
}

/// The case's wood.
const WOOD_RGB: u32 = 0x8a_6038;
/// The floor under the case takes its shadow this many times as dark as the wall takes the books'.
const FLOOR: f32 = 2.0;

impl Scene for Case {
    const UPRIGHT: bool = false;
    fn view(&mut self, half: f32, high: f32) -> f32 {
        self.spiral.view(half, high)
    }
    fn place(&mut self, f: &mut scenes::Frame, centre: f32) {
        // The books stand on their treads: the pointer doesn't tilt them.
        f.tilt = Quat::IDENTITY;
        self.spiral.place(&f.shelved, centre, f.eye, &mut f.placed);
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let k = self.spiral.scale(lead);
        f.view = glam::Mat4::from_scale(Vec3::new(k, k, 1.0));
        // The wall is the open book's: until the book in hand is out, a shade in its place takes the
        // shadow it will take, coming in once the case has swung out from in front of it.
        f.wall = lead >= 1.0;
        let world = self.spiral.world(&f.shelved, centre, f.eye);
        let boxes = self.wood.iter().map(|s| slab(&s.moved(&world), WOOD_RGB)).collect();
        let (under, foot) = self.spiral.floor();
        let v = |v: Vec3| world.transform_vector3(v);
        let floor = shade(
            world.transform_point3(under),
            v(Vec3::X * 150.0),
            v(Vec3::Y * 0.01),
            v(Vec3::Z * 150.0),
            FLOOR * (1.0 - scenes::ease(lead / 0.6)),
            [0.8 * foot; 2],
        );
        let h = 0.5 * crate::WALL_SIZE;
        let behind = crate::WALL_CENTER - Vec3::Z * (crate::ROW_WALL_BACK + 0.01);
        let wall = shade(behind, Vec3::X * h, Vec3::Z * 0.01, -Vec3::Y * h, scenes::ease((lead - 0.8) / 0.2), [0.0; 2]);
        let shades = [floor, wall];
        // The stair runs on out of the view, up and down: it leaves it through a mist.
        let mists = self.spiral.mists(&f.shelved, centre, f.eye).map(|s| mist(s.c, s.x, s.y, s.z, s.tint));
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

/// A spiral bookcase of these books (`selected` in hand), its row made by `new_row` (the `shelf` part's).
pub(crate) fn new(new_row: NewRow, dims: Vec<Dims>, selected: usize) -> Box<dyn Shelf> {
    let widths: Vec<f32> = dims.iter().map(|d| d.width).collect();
    let spiral = Spiral::new(dims);
    let spec = RowSpec { faces: widths.clone(), widths, slots: Some(spiral.slots()), ends: false, lead_s: 0.8, selected };
    let wood = spiral.case();
    Shown::boxed(new_row, spec, Case { spiral, wood, boxes: Boxes::casting() })
}
