//! A scene's scenery as oriented boxes (`shaders/scenery.wgsl`): its own shader module and pipelines,
//! made the first time they draw, its boxes in an instance buffer written when they change. The boxes
//! are lit as the books are and cast the key light's shadow as they do; a shade is a box that only
//! catches that shadow (the floor under a scene). Shared by the scenes that draw with it (a wasm
//! chunk of its own).

use glam::Vec3;

/// The box kinds (`scenery.wgsl`): wood, plain, stone, a round one (its sides' normals turn round its
/// y), a lamp, and a row of books' spines (6 is a shade, 7 a sawn plank, 8 a turned post, 9 a mist).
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

/// A shade: a flat box that only catches the key light's shadow on its top (its y's side), as the
/// wall behind the books does, `dark` times as dark as the wall's; `foot`: half the footprint (along
/// its x and z, about its middle) of what stands on it, which darkens it close round (zero: nothing).
pub(crate) fn shade(c: Vec3, x: Vec3, y: Vec3, z: Vec3, dark: f32, foot: [f32; 2]) -> Box3 {
    [c.extend(6.0).into(), x.extend(dark).into(), y.extend(foot[0]).into(), z.extend(foot[1]).into()]
}

/// A slab of a scene's scenery (`books3d_sim::scenes::Slab`) as a box of colour `rgb`, lighter or
/// darker by its tint.
pub(crate) fn slab(s: &books3d_sim::scenes::Slab, rgb: u32) -> Box3 {
    let ch = |shift: u32| ((((rgb >> shift) & 255) as f32 * (1.0 + 0.14 * s.tint)).min(255.0) as u32) << shift;
    boxed(s.c, s.x, s.y, s.z, f32::from(s.kind), ch(16) | ch(8) | ch(0))
}

/// A mist: a flat box whose top (its y's side) fades what is drawn behind it away to the page, not at
/// all at its z's lower end, `thick` of the way (0 … 1) from its middle up.
pub(crate) fn mist(c: Vec3, x: Vec3, y: Vec3, z: Vec3, thick: f32) -> Box3 {
    [c.extend(9.0).into(), x.extend(thick).into(), y.extend(0.0).into(), z.extend(0.0).into()]
}

#[derive(Default)]
pub(crate) struct Boxes {
    /// The boxes' pipeline, the shades' (blended over what is drawn, writing no depth), the mists'
    /// (taking what is drawn away) and the one that casts the boxes' shadows.
    pipelines: Option<[wgpu::RenderPipeline; 3]>,
    cast: Option<wgpu::RenderPipeline>,
    buffer: Option<wgpu::Buffer>,
    /// The boxes to draw, then the shades, then the mists (`solid` boxes first, `soft` shades and
    /// mists after them, the first `shades` of those shades), and whether they changed since they
    /// were written.
    list: Vec<Box3>,
    solid: usize,
    shades: usize,
    dirty: bool,
    /// Whether the boxes cast the lights' shadows (a scene says so: `casting`).
    casts: bool,
}

impl Boxes {
    /// Boxes that cast shadows on the books, on each other and on their shades.
    pub(crate) fn casting() -> Self {
        Self { casts: true, ..Self::default() }
    }

    /// This frame's boxes (written only when they differ from the last).
    pub(crate) fn set(&mut self, list: Vec<Box3>) {
        self.put(list, &[]);
    }

    /// This frame's boxes and shades.
    pub(crate) fn put(&mut self, list: Vec<Box3>, shades: &[Box3]) {
        self.lay(list, shades, &[]);
    }

    /// This frame's boxes, shades and mists.
    pub(crate) fn lay(&mut self, mut list: Vec<Box3>, shades: &[Box3], mists: &[Box3]) {
        let solid = list.len();
        list.extend_from_slice(shades);
        list.extend_from_slice(mists);
        if list != self.list || solid != self.solid || shades.len() != self.shades {
            self.list = list;
            self.solid = solid;
            self.shades = shades.len();
            self.dirty = true;
        }
    }

    fn module(device: &wgpu::Device) -> wgpu::ShaderModule {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scenery"),
            source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/shaders/scenery.wgsl")).into()),
        })
    }

    const INSTANCES: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Box3>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
    };

    /// Draws the boxes and then the shades in the book pass; or, `cast`, the boxes into the shadow
    /// map the pass is drawing (its first bind group, the shadow pass's, bound).
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layout: &wgpu::BindGroupLayout,
        pass: &mut wgpu::RenderPass<'_>,
        cast: bool,
    ) {
        let n = self.list.len();
        if n == 0 || cast && !self.casts {
            return;
        }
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
        let split = (self.solid * size_of::<Box3>()) as u64;
        if cast {
            if self.solid == 0 {
                return;
            }
            let pipeline = self.cast.get_or_insert_with(|| {
                let module = Self::module(device);
                // The shadow pass's own bind group layout, entry for entry (`gpu::Renderer::new`).
                let entry = |binding: u32, size: u64| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(size),
                    },
                    count: None,
                };
                let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("shadow"),
                    entries: &[entry(0, size_of::<crate::gpu::Globals>() as u64), entry(7, crate::gpu::BOOKS_SIZE)],
                });
                let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&group)], immediate_size: 0 });
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("scenery shadow"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_cast"),
                        buffers: &[Some(Self::INSTANCES)],
                        compilation_options: Default::default(),
                    },
                    fragment: None,
                    primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: crate::gpu::SHADOW_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
            });
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..split));
            pass.draw(0..36, 0..self.solid as u32);
            return;
        }
        let pipelines = self.pipelines.get_or_insert_with(|| {
            let module = Self::module(device);
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(layout)], immediate_size: 0 });
            let make = |fs: &str, blend: Option<wgpu::BlendState>| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("scenery"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_box"),
                        buffers: &[Some(Self::INSTANCES)],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(fs),
                        targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(blend.is_none()),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState { count: 4, ..Default::default() },
                    multiview_mask: None,
                    cache: None,
                })
            };
            // A shade is laid over what is there as the wall's shadow is: straight alpha.
            let over = wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            };
            // A mist takes away what is there, colour and cover alike, by its own alpha.
            let away = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            };
            [make("fs_box", None), make("fs_shade", Some(over)), make("fs_mist", Some(wgpu::BlendState { color: away, alpha: away }))]
        });
        if self.solid > 0 {
            pass.set_pipeline(&pipelines[0]);
            pass.set_vertex_buffer(0, buffer.slice(..split));
            pass.draw(0..36, 0..self.solid as u32);
        }
        let mid = ((self.solid + self.shades) * size_of::<Box3>()) as u64;
        for (pipeline, from, to, count) in [(&pipelines[1], split, mid, self.shades), (&pipelines[2], mid, bytes, n - self.solid - self.shades)] {
            if count > 0 {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, buffer.slice(from..to));
                pass.draw(0..36, 0..count as u32);
            }
        }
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
