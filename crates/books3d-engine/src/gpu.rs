//! The renderer: one pipeline for the leaves (a shared sheet mesh, each leaf's chain in its slot of a
//! uniform buffer, bent in the vertex shader) and one for the page block (rebuilt on the CPU each
//! frame: a few hundred vertices). 4× MSAA, depth, a transparent background so the page behind the
//! canvas shows through. Uniform buffers only, so the WebGL 2 build draws the same thing.

use crate::Design;
use books3d_sim::NODES;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};
use wgpu::util::DeviceExt;

const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Sheet mesh resolution: across the page (the curve), and down it.
const ACROSS: u32 = 96;
const DOWN: u32 = 8;
/// Block profile resolution across each side.
const BLOCK_STEPS: usize = 24;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    light: [f32; 4],
    page: [f32; 4],
    paper: [f32; 4],
    ink: [f32; 4],
    cover: [f32; 4],
    misc: [f32; 4],
    active: [[f32; 4]; NODES],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LeafSlot {
    info: [f32; 4],
    nodes: [[f32; 4]; NODES],
    /// Up to the 256-byte offset alignment WebGPU and WebGL 2 both accept (544 → 768).
    pad: [[f32; 4]; 14],
}

const SLOT: u64 = size_of::<LeafSlot>() as u64;
const _: () = assert!(SLOT.is_multiple_of(256));

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlockVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    kind: f32,
}

/// What a frame draws.
pub(crate) struct Scene<'a> {
    pub(crate) view_proj: Mat4,
    pub(crate) eye: Vec3,
    pub(crate) design: &'a Design,
    pub(crate) leaves: &'a [[Vec2; NODES]],
    pub(crate) active: Option<usize>,
    /// Each side's block, (bottom, top), left then right.
    pub(crate) blocks: [(f32, f32); 2],
    pub(crate) binding: f32,
    pub(crate) thickness: f32,
    pub(crate) gutter: f32,
}

struct Targets {
    size: (u32, u32),
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct Renderer {
    format: wgpu::TextureFormat,
    leaf_pipeline: wgpu::RenderPipeline,
    block_pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    slot_layout: wgpu::BindGroupLayout,
    slots: wgpu::Buffer,
    slots_group: wgpu::BindGroup,
    capacity: usize,
    sheet: wgpu::Buffer,
    sheet_index: wgpu::Buffer,
    sheet_count: u32,
    block: wgpu::Buffer,
    block_capacity: u64,
    targets: Option<Targets>,
}

fn uniform_layout(device: &wgpu::Device, dynamic: bool, size: u64) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: wgpu::BufferSize::new(size) },
            count: None,
        }],
    })
}

/// The shared sheet: two faces (front +1, back -1) and the head, foot and fore-edge strips. Each
/// vertex is (across, down, face, edge kind).
fn sheet() -> (Vec<[f32; 4]>, Vec<u32>) {
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let quad = |idx: &mut Vec<u32>, a: u32, b: u32, c: u32, d: u32| idx.extend_from_slice(&[a, b, c, b, d, c]);
    for face in [1.0f32, -1.0] {
        let base = v.len() as u32;
        for j in 0..=DOWN {
            for i in 0..=ACROSS {
                v.push([i as f32 / ACROSS as f32, j as f32 / DOWN as f32, face, 0.0]);
            }
        }
        for j in 0..DOWN {
            for i in 0..ACROSS {
                let a = base + j * (ACROSS + 1) + i;
                quad(&mut idx, a, a + 1, a + ACROSS + 1, a + ACROSS + 2);
            }
        }
    }
    // Head and foot: across the page at down = 0 and 1, face to face.
    for down in [0.0f32, 1.0] {
        let base = v.len() as u32;
        for i in 0..=ACROSS {
            let s = i as f32 / ACROSS as f32;
            v.push([s, down, 1.0, 1.0]);
            v.push([s, down, -1.0, 1.0]);
        }
        for i in 0..ACROSS {
            let a = base + 2 * i;
            quad(&mut idx, a, a + 1, a + 2, a + 3);
        }
    }
    // The fore-edge: down the page at across = 1.
    let base = v.len() as u32;
    for j in 0..=DOWN {
        let d = j as f32 / DOWN as f32;
        v.push([1.0, d, 1.0, 2.0]);
        v.push([1.0, d, -1.0, 2.0]);
    }
    for j in 0..DOWN {
        let a = base + 2 * j;
        quad(&mut idx, a, a + 1, a + 2, a + 3);
    }
    (v, idx)
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, leaves: usize) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("book"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/book.wgsl").into()),
        });
        let globals_layout = uniform_layout(device, false, size_of::<Globals>() as u64);
        let slot_layout = uniform_layout(device, true, SLOT);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&globals_layout), Some(&slot_layout)],
            immediate_size: 0,
        });
        let block_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&globals_layout)], immediate_size: 0 });
        let pipeline = |label: &str, layout: &wgpu::PipelineLayout, vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vs), buffers, compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                // Both faces are separate geometry, and the edges are seen from either side.
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
                multiview_mask: None,
                cache: None,
            })
        };
        let leaf_pipeline = pipeline(
            "leaves",
            &layout,
            "vs_leaf",
            "fs_leaf",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4],
            })],
        );
        let block_pipeline = pipeline(
            "block",
            &block_layout,
            "vs_block",
            "fs_block",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<BlockVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32],
            })],
        );
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let (vertices, indices) = sheet();
        let sheet = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sheet"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let sheet_index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sheet index"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let block_capacity = 4096 * size_of::<BlockVertex>() as u64;
        let block = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("block"),
            size: block_capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (slots, slots_group) = Self::slots(device, &slot_layout, leaves);
        Self {
            format,
            leaf_pipeline,
            block_pipeline,
            globals,
            globals_group,
            slot_layout,
            slots,
            slots_group,
            capacity: leaves.max(1),
            sheet,
            sheet_index,
            sheet_count: indices.len() as u32,
            block,
            block_capacity,
            targets: None,
        }
    }

    fn slots(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, leaves: usize) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("leaves"),
            size: SLOT * leaves.max(1) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &buffer, offset: 0, size: wgpu::BufferSize::new(SLOT) }),
            }],
        });
        (buffer, group)
    }

    pub(crate) fn resize_leaves(&mut self, device: &wgpu::Device, leaves: usize) {
        if leaves > self.capacity {
            (self.slots, self.slots_group) = Self::slots(device, &self.slot_layout, leaves);
            self.capacity = leaves;
        }
    }

    fn targets(&mut self, device: &wgpu::Device, width: u32, height: u32) -> &Targets {
        if self.targets.as_ref().is_none_or(|t| t.size != (width, height)) {
            let make = |format, label| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: SAMPLES,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            self.targets = Some(Targets { size: (width, height), colour: make(self.format, "msaa"), depth: make(DEPTH, "depth") });
        }
        self.targets.as_ref().expect("made above")
    }

    pub(crate) fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, width: u32, height: u32, scene: &Scene<'_>) {
        let (width, height) = (width.max(1), height.max(1));
        let d = scene.design;
        let rgb = |c: [f32; 3]| [c[0], c[1], c[2], 1.0];
        let mut active = [[0.0; 4]; NODES];
        if let Some(a) = scene.active {
            active = chain(&scene.leaves[a]);
        }
        let globals = Globals {
            view_proj: scene.view_proj.to_cols_array_2d(),
            eye: scene.eye.extend(1.0).to_array(),
            light: Vec3::new(-0.35, 1.0, 0.55).normalize().extend(0.0).to_array(),
            page: [d.aspect, scene.active.map_or(-1.0, |a| a as f32), scene.binding, if self.format.is_srgb() { 0.0 } else { 1.0 }],
            paper: rgb(d.paper),
            ink: rgb(d.ink),
            cover: rgb(d.cover),
            misc: [scene.leaves.len() as f32, scene.thickness, 0.0, 0.0],
            active,
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let n = scene.leaves.len().min(self.capacity);
        let mut slots = Vec::with_capacity(n);
        for (i, nodes) in scene.leaves.iter().take(n).enumerate() {
            let board = d.boards && (i == 0 || i + 1 == scene.leaves.len());
            // Faces a little under half a sheet apart, so neighbours on a stack never share a depth.
            let half = scene.thickness * if board { 3.0 } else { 0.42 };
            slots.push(LeafSlot { info: [i as f32, if board { 1.0 } else { 0.0 }, half, 0.0], nodes: chain(nodes), pad: [[0.0; 4]; 14] });
        }
        queue.write_buffer(&self.slots, 0, bytemuck::cast_slice(&slots));
        let block = block_mesh(scene);
        let bytes = (block.len() * size_of::<BlockVertex>()) as u64;
        if bytes > self.block_capacity {
            self.block_capacity = bytes.next_power_of_two();
            self.block = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("block"),
                size: self.block_capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.block, 0, bytemuck::cast_slice(&block));

        self.targets(device, width, height);
        let t = self.targets.as_ref().expect("made above");
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("book"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.colour,
                    resolve_target: Some(target),
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_pipeline(&self.block_pipeline);
            pass.set_vertex_buffer(0, self.block.slice(..bytes.max(1)));
            pass.draw(0..block.len() as u32, 0..1);
            pass.set_pipeline(&self.leaf_pipeline);
            pass.set_vertex_buffer(0, self.sheet.slice(..));
            pass.set_index_buffer(self.sheet_index.slice(..), wgpu::IndexFormat::Uint32);
            for i in 0..n {
                pass.set_bind_group(1, &self.slots_group, &[(i as u64 * SLOT) as u32]);
                pass.draw_indexed(0..self.sheet_count, 0, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

/// A chain for the shader: each node's position and unit tangent (central differences inside,
/// one-sided at the ends).
fn chain(nodes: &[Vec2; NODES]) -> [[f32; 4]; NODES] {
    std::array::from_fn(|i| {
        let a = nodes[i.saturating_sub(1)];
        let b = nodes[(i + 1).min(NODES - 1)];
        let t = (b - a).normalize_or(Vec2::X);
        [nodes[i].x, nodes[i].y, t.x, t.y]
    })
}

/// The page block on each side: its top following the gutter's rise, the fore-edge, and the head and
/// foot showing the sheets edge-on.
fn block_mesh(scene: &Scene<'_>) -> Vec<BlockVertex> {
    let mut out = Vec::with_capacity(2 * BLOCK_STEPS * 18);
    let half = scene.design.aspect * 0.5;
    let mut tri = |a: Vec3, b: Vec3, c: Vec3, n: Vec3, kind: f32| {
        for p in [a, b, c] {
            out.push(BlockVertex { pos: p.to_array(), normal: n.to_array(), kind });
        }
    };
    for (side, &(bottom, top)) in [-1.0f32, 1.0].into_iter().zip(&scene.blocks) {
        if top - bottom < 1e-5 {
            continue;
        }
        // Slightly inside the leaves' footprint, so the turned leaves cover its top.
        let width = 0.985;
        let xs: Vec<f32> = (0..=BLOCK_STEPS).map(|k| side * width * k as f32 / BLOCK_STEPS as f32).collect();
        let y = |x: f32| books3d_sim::gutter(scene.binding.min(top), top, x, scene.gutter).max(bottom);
        for w in xs.windows(2) {
            let (x0, x1) = (w[0], w[1]);
            let (y0, y1) = (y(x0), y(x1));
            // Top.
            let n = Vec3::new(-(y1 - y0) / (x1 - x0), 1.0, 0.0).normalize();
            let (a, b, c, d) = (Vec3::new(x0, y0, -half), Vec3::new(x1, y1, -half), Vec3::new(x0, y0, half), Vec3::new(x1, y1, half));
            tri(a, b, c, n, 0.0);
            tri(b, d, c, n, 0.0);
            // Head and foot.
            for (z, nz) in [(-half, -1.0), (half, 1.0)] {
                let n = Vec3::new(0.0, 0.0, nz);
                let (a, b, c, d) = (Vec3::new(x0, bottom, z), Vec3::new(x1, bottom, z), Vec3::new(x0, y0, z), Vec3::new(x1, y1, z));
                tri(a, b, c, n, 1.0);
                tri(b, d, c, n, 1.0);
            }
        }
        // Fore-edge.
        let x = side * width;
        let yt = y(x);
        let n = Vec3::new(side, 0.0, 0.0);
        let (a, b, c, d) = (Vec3::new(x, bottom, -half), Vec3::new(x, bottom, half), Vec3::new(x, yt, -half), Vec3::new(x, yt, half));
        tri(a, b, c, n, 1.0);
        tri(b, d, c, n, 1.0);
    }
    out
}
