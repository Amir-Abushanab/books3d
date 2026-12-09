//! A scene's scenery as oriented boxes (`shaders/scenery.wgsl`): its own shader module and pipeline,
//! made the first time it draws, its boxes in an instance buffer written when they change. Shared by
//! the scenes that draw with it (a wasm chunk of its own).

use glam::Vec3;

/// The box kinds (`scenery.wgsl`): wood, plain, stone, a round one (its sides' normals turn round its
/// y), a lamp, and a row of books' spines.
pub(crate) const WOOD: f32 = 0.0;
pub(crate) const PLAIN: f32 = 1.0;
pub(crate) const STONE: f32 = 2.0;
pub(crate) const ROUND: f32 = 3.0;
pub(crate) const LAMP: f32 = 4.0;
pub(crate) const SPINES: f32 = 5.0;

/// One box: its middle and kind, and its three half-axes, each with a channel of its colour (sRGB).
pub(crate) type Box3 = [[f32; 4]; 4];

/// A box at `c` of half-axes `x`, `y`, `z`, of `kind` and colour `rgb` (0xrrggbb).
pub(crate) fn boxed(c: Vec3, x: Vec3, y: Vec3, z: Vec3, kind: f32, rgb: u32) -> Box3 {
    let ch = |s: u32| ((rgb >> s) & 255) as f32 / 255.0;
    [c.extend(kind).into(), x.extend(ch(16)).into(), y.extend(ch(8)).into(), z.extend(ch(0)).into()]
}

#[derive(Default)]
pub(crate) struct Boxes {
    pipeline: Option<wgpu::RenderPipeline>,
    buffer: Option<wgpu::Buffer>,
    /// The boxes to draw, and whether they changed since they were written.
    list: Vec<Box3>,
    dirty: bool,
}

impl Boxes {
    /// This frame's boxes (written only when they differ from the last).
    pub(crate) fn set(&mut self, list: Vec<Box3>) {
        if list != self.list {
            self.list = list;
            self.dirty = true;
        }
    }

    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layout: &wgpu::BindGroupLayout,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        let n = self.list.len();
        if n == 0 {
            return;
        }
        let pipeline = self.pipeline.get_or_insert_with(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("scenery"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/shaders/scenery.wgsl")).into()),
            });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(layout)], immediate_size: 0 });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("scenery"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_box"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Box3>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_box"),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: 4, ..Default::default() },
                multiview_mask: None,
                cache: None,
            })
        });
        let bytes = (n * size_of::<Box3>()) as u64;
        if self.buffer.as_ref().is_none_or(|b| b.size() < bytes) {
            if let Some(old) = self.buffer.take() {
                old.destroy();
            }
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("scenery"),
                size: bytes.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.dirty = true;
        }
        let buffer = self.buffer.as_ref().expect("made above");
        if self.dirty {
            self.dirty = false;
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&self.list));
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..bytes));
        pass.draw(0..36, 0..n as u32);
    }
}

#[cfg(test)]
mod tests {
    /// `struct Globals { … }` in a WGSL source, its comments and spacing dropped.
    fn globals(src: &str) -> String {
        let start = src.find("struct Globals {").expect("Globals");
        let body = &src[start..start + src[start..].find("};").expect("end")];
        body.lines().map(|l| l.split("//").next().unwrap_or("").trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_scenery_shader_reads_the_books_uniforms_as_they_are() {
        let book = include_str!("../shaders/book.wgsl");
        let scenery = include_str!("../shaders/scenery.wgsl");
        assert_eq!(globals(scenery), globals(book));
    }

    #[test]
    fn the_scenery_shader_validates_and_compiles_for_webgl() {
        for src in [include_str!("../shaders/scenery.wgsl")] {
            let module = naga::front::wgsl::parse_str(src).expect("WGSL");
            let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).expect("valid");
            for ep in &module.entry_points {
                let options = naga::back::glsl::Options { version: naga::back::glsl::Version::Embedded { version: 300, is_webgl: true }, ..Default::default() };
                let pipeline = naga::back::glsl::PipelineOptions { shader_stage: ep.stage, entry_point: ep.name.clone(), multiview: None };
                let mut out = String::new();
                naga::back::glsl::Writer::new(&mut out, &module, &info, &options, &pipeline, naga::proc::BoundsCheckPolicies::default())
                    .and_then(|mut w| w.write())
                    .unwrap_or_else(|e| panic!("{}: {e}", ep.name));
                assert!(out.contains("void main"));
            }
        }
    }
}
