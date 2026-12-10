//! The stack scene (`books3d_sim::scenes::stack`): its track up the piles, and the table under them.

use super::boxes::{boxed, Boxes, WOOD};
use super::{Scene, Shown};
use crate::parts::{NewRow, RowSpec, Shelf};
use books3d_sim::scenes::{self, stack::Stack, Dims};
use glam::Vec3;

struct Piles {
    stack: Stack,
    table: Boxes,
    /// A narrow view zooms out to show a whole pile, and back in as the book in hand comes forward.
    zoom: f32,
}

/// The table's wood, its top's thickness and how far it reaches in front of and behind the books.
const TABLE: u32 = 0x8a_6440;
const TOP: f32 = 0.9;
const TABLE_DEPTH: f32 = 22.0;

impl Scene for Piles {
    const UPRIGHT: bool = true;
    fn view(&mut self, half: f32, _high: f32) -> f32 {
        self.zoom = self.stack.view(half);
        self.zoom
    }
    fn step(&mut self, f: &scenes::Frame, dt: f32) -> bool {
        self.stack.update(&f.shelved, dt)
    }
    fn place(&mut self, f: &mut scenes::Frame, centre: f32) {
        self.stack.place(&f.shelved, centre, &mut f.placed);
        let lead = f.shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let k = self.zoom + (1.0 - self.zoom) * lead;
        f.view = glam::Mat4::from_scale(Vec3::new(k, k, 1.0));
        let (top, reach) = self.stack.table(&f.shelved, centre);
        let c = top - Vec3::Y * TOP;
        self.table.set(vec![boxed(c, Vec3::X * reach, Vec3::Y * TOP, Vec3::Z * TABLE_DEPTH, WOOD, TABLE)]);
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
        self.table.draw(device, queue, format, layout, pass, cast);
    }
}

/// A stack of these books (`selected` in hand), its row made by `new_row` (the `shelf` part's).
pub(crate) fn new(new_row: NewRow, dims: Vec<Dims>, selected: usize) -> Box<dyn Shelf> {
    let stack = Stack::new(dims.clone());
    let widths: Vec<f32> = dims.iter().map(|d| d.width).collect();
    let spec = RowSpec { faces: widths.clone(), widths, slots: Some(stack.slots()), ends: false, lead_s: 0.65, selected };
    Shown::boxed(new_row, spec, Piles { stack, table: Boxes::default(), zoom: 1.0 })
}
