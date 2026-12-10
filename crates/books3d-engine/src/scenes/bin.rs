//! The crate scene (`books3d_sim::scenes::bin`): the books flipped through, the crate's planks, the
//! floor that takes its shadow, and the pull that lifts the book in hand out.

use super::boxes::{shade, slab, Boxes};
use super::{Scene, Shown};
use crate::parts::{NewRow, RowSpec, Shelf};
use books3d_sim::scenes::{self, bin, bin::Bin, Dims, Slab};
use glam::{Quat, Vec3};

struct Crate {
    bin: Bin,
    /// Its planks, in its own frame.
    planks: Vec<Slab>,
    boxes: Boxes,
}

/// The crate's wood.
const WOOD_RGB: u32 = 0xb8_915f;
/// The floor under the crate takes its shadow this many times as dark as the wall takes the books'.
const FLOOR: f32 = 2.0;

impl Scene for Crate {
    const UPRIGHT: bool = true;
    const PULLS: bool = true;
    fn view(&mut self, half: f32, high: f32) -> f32 {
        self.bin.view(half, high)
    }
    fn pull(&mut self, share: Option<f32>) -> bool {
        self.bin.pull(share)
    }
    fn step(&mut self, f: &scenes::Frame, dt: f32) -> bool {
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        self.bin.update(lead, dt)
    }
    fn place(&mut self, f: &mut scenes::Frame, centre: f32) {
        // The books lean on each other: the pointer tilts the whole crate, not each book.
        let tilt = std::mem::replace(&mut f.tilt, Quat::IDENTITY);
        self.bin.place(&f.shelved, centre, f.eye, tilt, &mut f.placed);
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let out = scenes::ease(lead);
        let k = self.bin.zoom();
        let k = k + (1.0 - k) * out;
        f.view = glam::Mat4::from_scale(Vec3::new(k, k, 1.0));
        // The wall is the open book's: until the book in hand is out, a shade in its place takes the
        // shadow it will take, coming in once the crate has swung out from in front of it.
        f.wall = lead >= 1.0;
        let world = self.bin.world(&f.shelved, centre, f.eye, tilt);
        let boxes = self.planks.iter().map(|s| slab(&s.moved(&world), WOOD_RGB)).collect();
        let reach = 0.5 * self.bin.inside.z + 150.0;
        let under = Vec3::new(0.0, -bin::PLANK - 0.02, -0.5 * self.bin.inside.z);
        let v = |v: Vec3| world.transform_vector3(v);
        let foot = [0.5 * self.bin.inside.x + 1.5 * bin::PLANK, 0.5 * self.bin.inside.z + bin::PLANK];
        let floor =
            shade(world.transform_point3(under), v(Vec3::X * 150.0), v(Vec3::Y * 0.01), v(Vec3::Z * reach), FLOOR * (1.0 - scenes::ease(lead / 0.6)), foot);
        let h = 0.5 * crate::WALL_SIZE;
        let behind = crate::WALL_CENTER - Vec3::Z * (crate::ROW_WALL_BACK + 0.01);
        let wall = shade(behind, Vec3::X * h, Vec3::Z * 0.01, -Vec3::Y * h, scenes::ease((lead - 0.8) / 0.2), [0.0; 2]);
        let shades = [floor, wall];
        self.boxes.put(boxes, if f.wall { &[] } else { &shades });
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

/// A crate of these books (`selected` in hand), its row made by `new_row` (the `shelf` part's).
pub(crate) fn new(new_row: NewRow, dims: Vec<Dims>, selected: usize) -> Box<dyn Shelf> {
    let widths = dims.iter().map(|d| d.width).collect();
    let bin = Bin::new(dims);
    let spec = RowSpec { widths, faces: bin.faces(), slots: Some(bin.slots()), ends: false, lead_s: 0.85, selected };
    let planks = bin.planks();
    Shown::boxed(new_row, spec, Crate { bin, planks, boxes: Boxes::casting() })
}
