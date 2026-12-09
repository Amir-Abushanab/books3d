//! The crate scene (`books3d_sim::scenes::bin`): the books flipped through, the crate's planks, and
//! the pull that lifts the book in hand out.

use super::boxes::{boxed, Box3, Boxes, WOOD};
use super::{Scene, Shown};
use crate::parts::{NewRow, RowSpec, Shelf};
use books3d_sim::scenes::{self, bin, bin::Bin, Dims};
use glam::Vec3;

struct Crate {
    bin: Bin,
    planks: Boxes,
}

/// The crate's wood, and its planks' thickness.
const WOOD_RGB: u32 = 0xb0_8a5c;
const PLANK: f32 = 0.45;

impl Scene for Crate {
    const UPRIGHT: bool = true;
    const PULLS: bool = true;
    fn view(&mut self, half: f32, _high: f32) -> f32 {
        self.bin.view(half)
    }
    fn pull(&mut self, share: Option<f32>) -> bool {
        self.bin.pull(share)
    }
    fn step(&mut self, f: &scenes::Frame, dt: f32) -> bool {
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        self.bin.update(lead, dt)
    }
    fn place(&mut self, f: &mut scenes::Frame, centre: f32) {
        self.bin.place(&f.shelved, centre, &mut f.placed);
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let k = self.bin.zoom() + (1.0 - self.bin.zoom()) * lead;
        f.view = glam::Mat4::from_scale(Vec3::new(k, k, 1.0));
        // The crate: its floor, sides and ends, each a plank (the sides and ends two, a gap between).
        let (c, r, len) = self.bin.crate_at(&f.shelved, centre);
        let (w, h, l) = (0.5 * bin::INSIDE + PLANK, 0.5 * bin::WALL, 0.5 * len + PLANK);
        let plank = |at: Vec3, half: Vec3| -> Box3 { boxed(c + r * at, r * Vec3::X * half.x, r * Vec3::Y * half.y, r * Vec3::Z * half.z, WOOD, WOOD_RGB) };
        let mut list = vec![plank(Vec3::new(0.0, -PLANK, 0.0), Vec3::new(w, PLANK, l))];
        for k in [0.0, 1.0] {
            let y = h * (0.5 + k) + 0.2 * k;
            let half = 0.5 * h - 0.1;
            for s in [-1.0, 1.0] {
                list.push(plank(Vec3::new(s * (w - 0.5 * PLANK), y, 0.0), Vec3::new(0.5 * PLANK, half, l)));
                list.push(plank(Vec3::new(0.0, y, s * (l - 0.5 * PLANK)), Vec3::new(w - PLANK, half, 0.5 * PLANK)));
            }
        }
        self.planks.set(list);
    }
    fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layout: &wgpu::BindGroupLayout,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        self.planks.draw(device, queue, format, layout, pass);
    }
}

/// A crate of these books (`selected` in hand), its row made by `new_row` (the `shelf` part's).
pub(crate) fn new(new_row: NewRow, dims: Vec<Dims>, selected: usize) -> Box<dyn Shelf> {
    let widths = dims.iter().map(|d| d.width).collect();
    let bin = Bin::new(dims);
    let spec = RowSpec { widths, faces: bin.faces(), slots: Some(bin.slots()), ends: false, lead_s: 0.65, selected };
    Shown::boxed(new_row, spec, Crate { bin, planks: Boxes::default() })
}
