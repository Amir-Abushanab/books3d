//! The renderer: a key-light shadow map, then one 4× MSAA pass drawing the boards, the blocks (page
//! faces and edges), the live leaves (a shared plane mesh, each leaf's chain and curl in its slot of
//! a uniform buffer, bent in the vertex shader) and the wall that catches the shadow. Every book on
//! the stage has a slot in a uniform array (where it stands, its colours); mesh vertices name their
//! book. Books at rest keep their meshes in a static buffer; the one in hand is rebuilt each frame.
//! Uniform buffers and plain textures only, so the WebGL 2 build draws the same thing. The
//! background is transparent: the page behind the canvas shows through.

use crate::mesh::{self, Vertex};
use crate::textures::{self, Image};
use books3d_sim::NODES;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

const SAMPLES: u32 = 4;
/// The live leaves' polygon-offset slope factor (their units come per leaf, in the vertex shader).
const LEAF_SLOPE: f32 = -1.5;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub(crate) const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
/// The leaf mesh: 48 × 73 segments (49 × 74 vertices) per face.
pub(crate) const COLS: u32 = 48;
const SPOT_SHADOW_SIZE: u32 = 2048;
pub(crate) const ROWS: u32 = 73;

/// Everything the shaders share; see `Globals` in book.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct Globals {
    pub(crate) view_proj: [[f32; 4]; 4],
    pub(crate) light_view_proj: [[f32; 4]; 4],
    pub(crate) eye: [f32; 4],
    pub(crate) ambient: [f32; 4],
    pub(crate) key_dir: [f32; 4],
    pub(crate) key_color: [f32; 4],
    pub(crate) sun_dir: [f32; 4],
    pub(crate) sun_color: [f32; 4],
    pub(crate) spot_pos: [f32; 4],
    pub(crate) spot_dir: [f32; 4],
    pub(crate) spot_color: [f32; 4],
    pub(crate) shadow: [f32; 4],
    pub(crate) shadow2: [f32; 4],
    pub(crate) tint_mid: [f32; 4],
    pub(crate) tint_dark: [f32; 4],
    pub(crate) hue: [f32; 4],
    pub(crate) page: [f32; 4],
    pub(crate) bounce: [f32; 4],
    pub(crate) bounce2: [f32; 4],
    pub(crate) page_spec: [f32; 4],
    pub(crate) misc: [f32; 4],
    pub(crate) spot_view_proj: [[f32; 4]; 4],
    pub(crate) spot_shadow: [f32; 4],
}

/// One book's place and look; see `Book` in book.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct BookData {
    pub(crate) model: [[f32; 4]; 4],
    pub(crate) rot: [[f32; 4]; 4],
    pub(crate) paper: [f32; 4],
    pub(crate) ink: [f32; 4],
    pub(crate) cover: [f32; 4],
    pub(crate) endpaper: [f32; 4],
    pub(crate) look: [f32; 4],
    /// x: its cover art's slot in the cover store (−1: none yet), y: 1 when it has pages of its own
    /// (blank paper where no page texture is up, instead of the placeholder art), z: 1 when drawn
    /// mirrored, w: its cover art's whole layer (−1: none).
    pub(crate) content: [f32; 4],
    /// The cover's material (`COVER_MATERIAL` in lib.rs).
    pub(crate) mat: [[f32; 4]; 5],
    /// x: how much its paper shows its other side through.
    pub(crate) more: [f32; 4],
}

/// Books to a batch (`MAX_BOOKS` in book.wgsl): the shaders see one batch's books at a time, and a
/// frame draws as many batches as its books fill (a draw names its batch, a vertex its book in it).
pub(crate) const MAX_BOOKS: usize = 32;
pub(crate) const BOOKS_SIZE: u64 = (MAX_BOOKS * size_of::<BookData>()) as u64;
// A batch is bound at its offset in the books' buffer.
const _: () = assert!(BOOKS_SIZE.is_multiple_of(256));

/// What a range of mesh vertices is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pipe {
    Face,
    ChunkFace,
    Edge,
    Board,
    /// A book's finished page edges (gilt, sprayed or deckled).
    Finished,
    /// The live leaves' edges, lying on their faces (plain, finished): the leaves' depth slope.
    LeafEdge,
    LeafFinished,
    /// Page faces cut by a thumb index's notches.
    FaceCut,
    ChunkFaceCut,
    /// Metal fittings.
    Metal,
}

/// A run of mesh vertices: in the static buffer or this frame's, drawn with `pipe`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Draw {
    pub(crate) fixed: bool,
    /// The batch its book is in.
    pub(crate) batch: u32,
    pub(crate) pipe: Pipe,
    pub(crate) start: u32,
    pub(crate) end: u32,
}

/// One live leaf's uniforms; see `Leaf` in book.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct LeafSlot {
    pub(crate) nodes: [[f32; 4]; NODES],
    pub(crate) curl: [f32; 4],
    pub(crate) curl2: [f32; 4],
    pub(crate) info: [f32; 4],
    pub(crate) info2: [f32; 4],
    /// The front and back pages' layers in the page store (−1: none).
    pub(crate) layers: [f32; 4],
    /// Up to the 256-byte offset alignment WebGPU and WebGL 2 both accept (608 → 768).
    pub(crate) pad: [[f32; 4]; 10],
}

const SLOT: u64 = size_of::<LeafSlot>() as u64;
const _: () = assert!(SLOT.is_multiple_of(256));

/// What a frame draws.
pub(crate) struct Frame<'a> {
    pub(crate) globals: Globals,
    /// The books drawn, a batch after another.
    pub(crate) books: &'a [BookData],
    /// The batch the book in hand is in (its leaves are drawn with it).
    pub(crate) batch: u32,
    pub(crate) leaves: &'a [LeafSlot],
    /// The books at rest, when they changed since the last frame (else the last ones are kept).
    pub(crate) fixed: Option<&'a [Vertex]>,
    /// This frame's meshes (the book in hand).
    pub(crate) meshes: &'a [Vertex],
    pub(crate) draws: &'a [Draw],
    pub(crate) shadow_size: u32,
    /// The book in hand's stretch when it is a board book (its leaves' corners are rounded), else 0.
    pub(crate) rounded: f32,
    /// Whether the book in hand's paper shows its other side through (its pass is drawn).
    pub(crate) through: bool,
    /// Whether the book in hand has a thumb index (its leaves are drawn cut).
    pub(crate) cut: bool,
    /// Whether the book in hand is vellum (its leaves are drawn cockled, by their own pipelines).
    pub(crate) vellum: bool,
    /// Whether the wall is drawn.
    pub(crate) wall: bool,
}

struct Targets {
    size: (u32, u32),
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
}

struct Pipelines {
    leaf: wgpu::RenderPipeline,
    face: wgpu::RenderPipeline,
    chunk_face: wgpu::RenderPipeline,
    edge: wgpu::RenderPipeline,
    board: wgpu::RenderPipeline,
    wall: wgpu::RenderPipeline,
    leaf_shadow: wgpu::RenderPipeline,
    mesh_shadow: wgpu::RenderPipeline,
    finished: wgpu::RenderPipeline,
    leaf_edge: [wgpu::RenderPipeline; 2],
    /// The gold laid on the pages, drawn over the leaves, the block faces and a chunk's faces.
    gold: [wgpu::RenderPipeline; 3],
    /// Thin paper's other side showing through, multiplied over the same.
    through: [wgpu::RenderPipeline; 3],
    /// The leaves, block faces and a chunk's faces of a book with a thumb index, its notches left
    /// out: their pages, drawn where they are nearest after their depth (`cut_depth`).
    cut: [wgpu::RenderPipeline; 3],
    /// Their depth without their notches (`fs_cut_depth`): the same three, and a vellum book's leaves.
    cut_depth: [wgpu::RenderPipeline; 4],
    metal: wgpu::RenderPipeline,
    /// A vellum book's leaves (`vs_leaf_vellum`, cockled): drawn, cut, shown through, gilt, and their shadow.
    vellum: [wgpu::RenderPipeline; 5],
}

pub struct Renderer {
    format: wgpu::TextureFormat,
    /// The MSAA colour and depth targets are transient (memoryless where the GPU can: they are cleared
    /// and discarded within the one pass), which the host turns on where the browser has it.
    pub(crate) transient: bool,
    /// Whether a page with gold is up (the gold's pass is drawn), until a new page store.
    pub(crate) gilt: bool,
    /// The page store's atlas: its layer and how many cells it has across and down (see `make_store`),
    /// or none (−1).
    pub(crate) atlas: [f32; 2],
    pipelines: Pipelines,
    globals: wgpu::Buffer,
    main_group: wgpu::BindGroup,
    main_layout: wgpu::BindGroupLayout,
    shadow_group: wgpu::BindGroup,
    shadow_layout: wgpu::BindGroupLayout,
    slots: wgpu::Buffer,
    slots_capacity: u64,
    slots_group: wgpu::BindGroup,
    slot_layout: wgpu::BindGroupLayout,
    books: wgpu::Buffer,
    books_capacity: u64,
    grid: wgpu::Buffer,
    grid_index: wgpu::Buffer,
    grid_count: u32,
    /// What the grid is rounded for (`Frame::rounded`).
    rounded: f32,
    mesh: wgpu::Buffer,
    mesh_capacity: u64,
    fixed: wgpu::Buffer,
    fixed_capacity: u64,
    fixed_len: u32,
    wall: wgpu::Buffer,
    bump: wgpu::TextureView,
    edge: wgpu::TextureView,
    pages: Store,
    covers: Store,
    sampler: wgpu::Sampler,
    compare: wgpu::Sampler,
    shadow_size: u32,
    shadow_view: wgpu::TextureView,
    spot_view: wgpu::TextureView,
    spot_made: bool,
    spot_globals: wgpu::Buffer,
    spot_group: wgpu::BindGroup,
    targets: Option<Targets>,
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, image: &Image, format: wgpu::TextureFormat, label: &str) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: image.width, height: image.height, depth_or_array_layers: 1 },
        mip_level_count: image.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let (mut w, mut h) = (image.width, image.height);
    for (level, data) in image.levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * image.channels), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
    }
    texture.create_view(&Default::default())
}

/// A 2D array texture the host fills from images (page faces, cover titles): sRGB or not, with mips.
pub(crate) struct Store {
    pub(crate) texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Store {
    /// At least two layers: WebGL 2 makes a one-layer texture a plain 2D one, which an array binding
    /// can't take. Nor a multiple of six when it is square (the cover store): wgpu's WebGL backend
    /// makes such a texture a cube map.
    fn new(device: &wgpu::Device, width: u32, height: u32, layers: u32, levels: u32, format: wgpu::TextureFormat) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let mut layers = layers.max(2);
        if width == height && layers.is_multiple_of(6) {
            layers += 1;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("store"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: layers },
            mip_level_count: levels.max(1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            // Images are copied in (`copy_external_image_to_texture`), which needs RENDER_ATTACHMENT too.
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        Self { texture, view }
    }
}

/// The page store's format: page images are sRGB, decoded when sampled. Cover art is taken raw.
const PAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const COVER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn shadow_map(device: &wgpu::Device, size: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// The leaf plane: two faces of 49 × 74 vertices (u, v, face), the back wound the other way so both
/// cull their back faces.
pub(crate) fn grid() -> (Vec<[f32; 4]>, Vec<u32>) {
    let (cols, rows) = (COLS + 1, ROWS + 1);
    let mut v = Vec::with_capacity((2 * cols * rows) as usize);
    let mut idx = Vec::with_capacity((12 * COLS * ROWS) as usize);
    for face in [1.0f32, -1.0] {
        let base = v.len() as u32;
        for j in 0..rows {
            for i in 0..cols {
                v.push([i as f32 / COLS as f32, j as f32 / ROWS as f32, face, 0.0]);
            }
        }
        for j in 0..ROWS {
            for i in 0..COLS {
                let a = base + j * cols + i;
                let (b, c, d) = (a + 1, a + cols, a + cols + 1);
                if face > 0.0 {
                    idx.extend_from_slice(&[a, b, c, b, d, c]);
                } else {
                    idx.extend_from_slice(&[a, c, b, b, c, d]);
                }
            }
        }
    }
    (v, idx)
}

const MESH_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
};

const GRID_LAYOUT: wgpu::VertexBufferLayout<'static> =
    wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x4] };

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, shadow_size: u32) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("book"),
            source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/shaders/book.wgsl")).into()),
        });
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let uniform = |binding: u32, dynamic: bool, size: u64| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vf,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: wgpu::BufferSize::new(size) },
            count: None,
        };
        let texture = |binding: u32, sample_type: wgpu::TextureSampleType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let array = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let globals_size = size_of::<Globals>() as u64;
        let main_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("main"),
            entries: &[
                uniform(0, false, globals_size),
                texture(1, wgpu::TextureSampleType::Float { filterable: true }),
                texture(2, wgpu::TextureSampleType::Float { filterable: true }),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(4, wgpu::TextureSampleType::Depth),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                texture(6, wgpu::TextureSampleType::Depth),
                uniform(7, true, BOOKS_SIZE),
                array(8),
                array(9),
            ],
        });
        // The shadow pass can't bind the map it draws into: its own layout holds only the uniforms.
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[uniform(0, false, globals_size), uniform(7, true, BOOKS_SIZE)],
        });
        let slot_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("leaf"), entries: &[uniform(0, true, SLOT)] });
        let main_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&main_layout), Some(&slot_layout)],
            immediate_size: 0,
        });
        let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&shadow_layout), Some(&slot_layout)],
            immediate_size: 0,
        });
        // `slope`: the polygon offset's slope factor (its units go on in the vertex shader).
        let depth = |write: bool, slope: f32| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState { constant: 0, slope_scale: slope, clamp: 0.0 },
        };
        let opaque = [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        // Straight alpha over a premultiplied canvas, as a transparent material is composited.
        let blended = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            }),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        // Multiplied into what is there, its alpha kept.
        let multiplied = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Dst, dst_factor: wgpu::BlendFactor::Zero, operation: wgpu::BlendOperation::Add },
                alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            }),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let pipe = |label: &str,
                    vs: &str,
                    fs: &str,
                    layout: wgpu::VertexBufferLayout<'static>,
                    cull: Option<wgpu::Face>,
                    depth: wgpu::DepthStencilState,
                    targets: &[Option<wgpu::ColorTargetState>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&main_pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vs), buffers: &[Some(layout)], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some(fs), targets, compilation_options: Default::default() }),
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: Some(depth),
                multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
                multiview_mask: None,
                cache: None,
            })
        };
        let main = |label: &str,
                    vs: &str,
                    fs: &str,
                    layout: wgpu::VertexBufferLayout<'static>,
                    cull: Option<wgpu::Face>,
                    write: bool,
                    slope: f32,
                    targets: &[Option<wgpu::ColorTargetState>]| pipe(label, vs, fs, layout, cull, depth(write, slope), targets);
        // A thumb-indexed book's pages, in two stages: their depth without their notches (`fs_cut_depth`,
        // nothing drawn), then the pages where they are the nearest thing (depth equal), by the plain
        // page shader. (They were drawn in one, by a page shader that discarded the notches. A shader
        // that may discard is run for every leaf in the stack, hidden or not, where the GPU otherwise
        // sorts out what is hidden before shading: in Safari's WebGPU a Retina frame of the open
        // dictionary took 67 ms, 17 without the discard.)
        let hidden = [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::empty() })];
        let staged = |vs: &str, layout: wgpu::VertexBufferLayout<'static>, cull: Option<wgpu::Face>, slope: f32, pages: bool| {
            let depth = wgpu::DepthStencilState {
                depth_compare: Some(if pages { wgpu::CompareFunction::Equal } else { wgpu::CompareFunction::LessEqual }),
                ..depth(!pages, slope)
            };
            pipe("cut", vs, if pages { "fs_page" } else { "fs_cut_depth" }, layout, cull, depth, if pages { &opaque } else { &hidden })
        };
        let leaf = |vs: &str, pages: bool| staged(vs, GRID_LAYOUT, Some(wgpu::Face::Back), LEAF_SLOPE, pages);
        let face = |slope: f32, pages: bool| staged("vs_page_face", MESH_LAYOUT, None, slope, pages);
        let shadow = |label: &str, vs: &str, layout: wgpu::VertexBufferLayout<'static>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&shadow_pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vs), buffers: &[Some(layout)], compilation_options: Default::default() },
                fragment: None,
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: SHADOW_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = Pipelines {
            leaf: main("leaves", "vs_leaf", "fs_page", GRID_LAYOUT, Some(wgpu::Face::Back), true, LEAF_SLOPE, &opaque),
            face: main("block faces", "vs_page_face", "fs_page", MESH_LAYOUT, None, true, mesh::BLOCK_SLOPE, &opaque),
            chunk_face: main("chunk faces", "vs_page_face", "fs_page", MESH_LAYOUT, None, true, mesh::CHUNK_SLOPE, &opaque),
            edge: main("block edges", "vs_mesh", "fs_edge", MESH_LAYOUT, None, true, 0.0, &opaque),
            board: main("boards", "vs_mesh", "fs_cover", MESH_LAYOUT, None, true, 0.0, &opaque),
            finished: main("finished edges", "vs_mesh", "fs_edge_finished", MESH_LAYOUT, None, true, 0.0, &opaque),
            leaf_edge: [
                main("leaf edges", "vs_mesh", "fs_edge", MESH_LAYOUT, None, true, LEAF_SLOPE, &opaque),
                main("leaf edges", "vs_mesh", "fs_edge_finished", MESH_LAYOUT, None, true, LEAF_SLOPE, &opaque),
            ],
            wall: main("wall", "vs_wall", "fs_wall", MESH_LAYOUT, None, false, 0.0, &blended),
            leaf_shadow: shadow("leaf shadow", "vs_leaf_shadow", GRID_LAYOUT),
            mesh_shadow: shadow("mesh shadow", "vs_mesh_shadow", MESH_LAYOUT),
            // Over the pages, at their own depth.
            gold: [
                main("gold", "vs_leaf", "fs_gold", GRID_LAYOUT, Some(wgpu::Face::Back), false, LEAF_SLOPE, &blended),
                main("gold", "vs_page_face", "fs_gold", MESH_LAYOUT, None, false, mesh::BLOCK_SLOPE, &blended),
                main("gold", "vs_page_face", "fs_gold", MESH_LAYOUT, None, false, mesh::CHUNK_SLOPE, &blended),
            ],
            metal: main("metal", "vs_mesh", "fs_metal", MESH_LAYOUT, None, true, 0.0, &opaque),
            cut: [leaf("vs_leaf", true), face(mesh::BLOCK_SLOPE, true), face(mesh::CHUNK_SLOPE, true)],
            through: [
                main("through", "vs_leaf", "fs_through", GRID_LAYOUT, Some(wgpu::Face::Back), false, LEAF_SLOPE, &multiplied),
                main("through", "vs_page_face", "fs_through", MESH_LAYOUT, None, false, mesh::BLOCK_SLOPE, &multiplied),
                main("through", "vs_page_face", "fs_through", MESH_LAYOUT, None, false, mesh::CHUNK_SLOPE, &multiplied),
            ],
            cut_depth: [leaf("vs_leaf", false), face(mesh::BLOCK_SLOPE, false), face(mesh::CHUNK_SLOPE, false), leaf("vs_leaf_vellum", false)],
            vellum: [
                main("vellum", "vs_leaf_vellum", "fs_page", GRID_LAYOUT, Some(wgpu::Face::Back), true, LEAF_SLOPE, &opaque),
                leaf("vs_leaf_vellum", true),
                main("vellum", "vs_leaf_vellum", "fs_through", GRID_LAYOUT, Some(wgpu::Face::Back), false, LEAF_SLOPE, &multiplied),
                main("vellum", "vs_leaf_vellum", "fs_gold", GRID_LAYOUT, Some(wgpu::Face::Back), false, LEAF_SLOPE, &blended),
                shadow("vellum", "vs_leaf_vellum_shadow", GRID_LAYOUT),
            ],
        };
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: globals_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let books = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("books"),
            size: BOOKS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bump = upload(device, queue, &textures::paper_bump(), wgpu::TextureFormat::R8Unorm, "paper bump");
        let edge = upload(device, queue, &textures::page_edge(), wgpu::TextureFormat::Rgba8UnormSrgb, "page edge");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_view = shadow_map(device, shadow_size);
        // The spot casts a shadow in the dark theme only: its map is made the first time it does.
        let spot_view = shadow_map(device, 1);
        // Empty until the host has content to show.
        let pages = Store::new(device, 1, 1, 2, 1, PAGE_FORMAT);
        let covers = Store::new(device, 1, 1, 2, 1, COVER_FORMAT);
        // The spot's pass reads its camera from a second copy of the uniforms.
        let spot_globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spot globals"),
            size: globals_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let spot_group = Self::shadow_group(device, &shadow_layout, &spot_globals, &books);
        let main_group =
            Self::main_group(device, &main_layout, &globals, &books, [&bump, &edge, &shadow_view, &spot_view, &pages.view, &covers.view], &sampler, &compare);
        let shadow_group = Self::shadow_group(device, &shadow_layout, &globals, &books);
        let slots_capacity = SLOT * books3d_sim::WINDOW as u64;
        let (slots, slots_group) = Self::slots(device, &slot_layout, slots_capacity);
        let (vertices, indices) = grid();
        let grid = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("leaf grid"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let grid_index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("leaf grid index"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let mesh_capacity = 16384 * size_of::<Vertex>() as u64;
        let mesh = vertex_buffer(device, mesh_capacity, "meshes");
        let fixed_capacity = 16384 * size_of::<Vertex>() as u64;
        let fixed = vertex_buffer(device, fixed_capacity, "books at rest");
        let wall = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("wall"),
            contents: bytemuck::cast_slice(&mesh::wall(crate::WALL_CENTER, crate::WALL_SIZE)),
            usage: wgpu::BufferUsages::VERTEX,
        });
        Self {
            format,
            pipelines,
            globals,
            main_group,
            main_layout,
            shadow_group,
            shadow_layout,
            slots,
            slots_capacity,
            slots_group,
            slot_layout,
            books,
            books_capacity: BOOKS_SIZE,
            grid,
            grid_index,
            grid_count: indices.len() as u32,
            rounded: 0.0,
            mesh,
            mesh_capacity,
            fixed,
            fixed_capacity,
            fixed_len: 0,
            wall,
            bump,
            edge,
            pages,
            covers,
            sampler,
            compare,
            shadow_size,
            shadow_view,
            spot_view,
            spot_made: false,
            spot_globals,
            spot_group,
            targets: None,
            transient: false,
            atlas: [-1.0, 1.0],
            gilt: false,
        }
    }

    /// The live leaves' uniform slots (as many as the window holds: a zine's every leaf).
    fn slots(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, size: u64) -> (wgpu::Buffer, wgpu::BindGroup) {
        let slots = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("leaves"),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &slots, offset: 0, size: wgpu::BufferSize::new(SLOT) }),
            }],
        });
        (slots, group)
    }

    /// `views`: the paper bump, the page edge, the key and spot shadow maps, the page and cover stores.
    /// One batch of the books' buffer (the first: a pass binds the others by their offsets).
    fn batch(books: &wgpu::Buffer) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: books, offset: 0, size: wgpu::BufferSize::new(BOOKS_SIZE) })
    }

    /// A shadow pass's bind group: its light's globals and the books.
    fn shadow_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, globals: &wgpu::Buffer, books: &wgpu::Buffer) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 7, resource: Self::batch(books) },
            ],
        })
    }

    fn main_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        globals: &wgpu::Buffer,
        books: &wgpu::Buffer,
        views: [&wgpu::TextureView; 6],
        sampler: &wgpu::Sampler,
        compare: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let [bump, edge, shadow, spot, pages, covers] = views;
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("main"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(bump) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(edge) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(shadow) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(compare) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(spot) },
                wgpu::BindGroupEntry { binding: 7, resource: Self::batch(books) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(pages) },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(covers) },
            ],
        })
    }

    fn rebind(&mut self, device: &wgpu::Device) {
        self.main_group = Self::main_group(
            device,
            &self.main_layout,
            &self.globals,
            &self.books,
            [&self.bump, &self.edge, &self.shadow_view, &self.spot_view, &self.pages.view, &self.covers.view],
            &self.sampler,
            &self.compare,
        );
    }

    /// Makes a new page store (`layers` page faces of `width` × `height`, `levels` mips, sRGB) or,
    /// with `cover`, a new cover store (title masks). What the old one held is gone.
    /// `atlas` (the page store's): its last layer is an atlas of small copies of pages, `atlas` cells
    /// across and down (0: none); a page is drawn from cell `c` of it as layer `−2 − c`.
    pub(crate) fn make_store(&mut self, device: &wgpu::Device, cover: bool, width: u32, height: u32, layers: u32, levels: u32, atlas: u32) {
        let store = Store::new(device, width, height, layers, levels, if cover { COVER_FORMAT } else { PAGE_FORMAT });
        self.gilt &= cover;
        if !cover {
            self.atlas = if atlas > 0 { [layers as f32 - 1.0, atlas as f32] } else { [-1.0, 1.0] };
        }
        // On the web wgpu leaves a dropped texture to the browser's garbage collector, which keeps it
        // (Chromium held 6.4 GB of dropped 268 MB textures in a test): the old store is freed now.
        std::mem::replace(if cover { &mut self.covers } else { &mut self.pages }, store).texture.destroy();
        self.rebind(device);
    }

    /// The page store, or the cover store, to copy images into.
    pub(crate) fn store(&self, cover: bool) -> &wgpu::Texture {
        if cover {
            &self.covers.texture
        } else {
            &self.pages.texture
        }
    }

    /// Whether the target encodes sRGB itself (the shaders then hand it linear values).
    pub(crate) fn srgb_target(&self) -> bool {
        self.format.is_srgb()
    }

    fn targets(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.targets.as_ref().is_none_or(|t| t.size != (width, height)) {
            // The old targets are freed now (as an old store is), not when the browser collects them:
            // a window dragged to a new size would otherwise hold every size's targets meanwhile.
            if let Some(t) = &self.targets {
                t.colour.texture().destroy();
                t.depth.texture().destroy();
            }
            let make = |format, label| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: SAMPLES,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: if self.transient {
                            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT
                        } else {
                            wgpu::TextureUsages::RENDER_ATTACHMENT
                        },
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            self.targets = Some(Targets { size: (width, height), colour: make(self.format, "msaa"), depth: make(DEPTH, "depth") });
        }
    }

    pub(crate) fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        frame: &Frame<'_>,
        mut scenery: Option<&mut (dyn crate::parts::Shelf + 'static)>,
    ) {
        let (width, height) = (width.max(1), height.max(1));
        if frame.shadow_size != self.shadow_size {
            self.shadow_size = frame.shadow_size;
            self.shadow_view = shadow_map(device, self.shadow_size);
            self.rebind(device);
        }
        let spot = frame.globals.spot_shadow[3] > 0.5;
        if spot && !self.spot_made {
            self.spot_made = true;
            self.spot_view = shadow_map(device, SPOT_SHADOW_SIZE);
            self.rebind(device);
        }
        // A board book's leaves have their corners rounded in the grid (by the `binding` part).
        if let Some(grid) = crate::parts::grid().filter(|_| frame.rounded != self.rounded) {
            self.rounded = frame.rounded;
            queue.write_buffer(&self.grid, 0, bytemuck::cast_slice(&grid(frame.rounded)));
        }
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&frame.globals));
        // The books' buffer holds whole batches: it grows to as many as the frame's books fill.
        let batches = frame.books.len().div_ceil(MAX_BOOKS).max(1) as u64;
        if batches * BOOKS_SIZE > self.books_capacity {
            self.books_capacity = batches.next_power_of_two() * BOOKS_SIZE;
            self.books.destroy();
            self.books = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("books"),
                size: self.books_capacity,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.shadow_group = Self::shadow_group(device, &self.shadow_layout, &self.globals, &self.books);
            self.spot_group = Self::shadow_group(device, &self.shadow_layout, &self.spot_globals, &self.books);
            self.rebind(device);
        }
        if !frame.books.is_empty() {
            queue.write_buffer(&self.books, 0, bytemuck::cast_slice(frame.books));
        }
        let n = frame.leaves.len();
        if n as u64 * SLOT > self.slots_capacity {
            self.slots_capacity = (n as u64 * SLOT).next_power_of_two();
            (self.slots, self.slots_group) = Self::slots(device, &self.slot_layout, self.slots_capacity);
        }
        if n > 0 {
            queue.write_buffer(&self.slots, 0, bytemuck::cast_slice(frame.leaves));
        }
        let bytes = size_of_val(frame.meshes) as u64;
        if bytes > self.mesh_capacity {
            self.mesh_capacity = bytes.next_power_of_two();
            self.mesh = vertex_buffer(device, self.mesh_capacity, "meshes");
        }
        if bytes > 0 {
            queue.write_buffer(&self.mesh, 0, bytemuck::cast_slice(frame.meshes));
        }
        if let Some(fixed) = frame.fixed {
            let fb = size_of_val(fixed) as u64;
            if fb > self.fixed_capacity {
                self.fixed_capacity = fb.next_power_of_two();
                self.fixed = vertex_buffer(device, self.fixed_capacity, "books at rest");
            }
            if fb > 0 {
                queue.write_buffer(&self.fixed, 0, bytemuck::cast_slice(fixed));
            }
            self.fixed_len = fixed.len() as u32;
        }
        let fixed_bytes = u64::from(self.fixed_len) * size_of::<Vertex>() as u64;
        // The draws' vertices as runs, each in one buffer and of one batch: a shadow pass draws
        // whole runs.
        let mut runs: Vec<Draw> = Vec::new();
        for d in frame.draws.iter().filter(|d| d.end > d.start) {
            match runs.last_mut() {
                Some(r) if r.fixed == d.fixed && r.batch == d.batch && r.end == d.start => r.end = d.end,
                _ => runs.push(*d),
            }
        }
        // A batch's place in the books' buffer, and a pass's first bind group moved to a batch.
        let at = |batch: u32| [(u64::from(batch) * BOOKS_SIZE) as u32];
        let to_batch = |pass: &mut wgpu::RenderPass<'_>, group: &wgpu::BindGroup, bound: &mut u32, batch: u32| {
            if *bound != batch {
                *bound = batch;
                pass.set_bind_group(0, group, &at(batch));
            }
        };
        self.targets(device, width, height);
        let t = self.targets.as_ref().expect("made above");
        let p = &self.pipelines;
        let mut encoder = device.create_command_encoder(&Default::default());
        if spot {
            let mut g = frame.globals;
            g.light_view_proj = g.spot_view_proj;
            queue.write_buffer(&self.spot_globals, 0, bytemuck::bytes_of(&g));
        }
        // The spot's pass only while it casts a shadow (its map is otherwise unread).
        for (view, group) in [(&self.shadow_view, &self.shadow_group), (&self.spot_view, &self.spot_group)].into_iter().take(1 + usize::from(spot)) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            let mut batch = frame.batch;
            pass.set_bind_group(0, group, &at(batch));
            pass.set_bind_group(1, &self.slots_group, &[0]);
            pass.set_pipeline(&p.mesh_shadow);
            let mut bound = None;
            for r in &runs {
                if bound != Some(r.fixed) {
                    pass.set_vertex_buffer(0, if r.fixed { self.fixed.slice(..fixed_bytes.max(1)) } else { self.mesh.slice(..bytes.max(1)) });
                    bound = Some(r.fixed);
                }
                to_batch(&mut pass, group, &mut batch, r.batch);
                pass.draw(r.start..r.end, 0..1);
            }
            // A shelf's scene's scenery casts its shadow too.
            if let Some(s) = &mut scenery {
                s.draw(device, queue, self.format, &self.main_layout, &mut pass, true);
            }
            to_batch(&mut pass, group, &mut batch, frame.batch);
            pass.set_pipeline(if frame.vellum { &p.vellum[4] } else { &p.leaf_shadow });
            pass.set_vertex_buffer(0, self.grid.slice(..));
            pass.set_index_buffer(self.grid_index.slice(..), wgpu::IndexFormat::Uint32);
            for i in 0..n {
                pass.set_bind_group(1, &self.slots_group, &[(i as u64 * SLOT) as u32]);
                pass.draw_indexed(0..self.grid_count, 0, 0..1);
            }
        }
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
            // The book in hand's batch is bound for its leaves, each draw's for the draw.
            let (group, mut batch) = (&self.main_group, frame.batch);
            pass.set_bind_group(0, group, &at(batch));
            pass.set_bind_group(1, &self.slots_group, &[0]);
            let leaves = |pass: &mut wgpu::RenderPass<'_>, pipe| {
                pass.set_pipeline(pipe);
                pass.set_vertex_buffer(0, self.grid.slice(..));
                pass.set_index_buffer(self.grid_index.slice(..), wgpu::IndexFormat::Uint32);
                for i in 0..n {
                    pass.set_bind_group(1, &self.slots_group, &[(i as u64 * SLOT) as u32]);
                    pass.draw_indexed(0..self.grid_count, 0, 0..1);
                }
            };
            // A thumb index's pages, in two stages (`Pipelines::cut_depth`). The leaves' depth before
            // anything else, so that nothing under a lying leaf is shaded; each face's depth and then
            // its pages in its own place among the draws, so that what is drawn on a face after it
            // still wins where the two meet; the leaves' pages last, where they always were.
            if frame.cut {
                leaves(&mut pass, &p.cut_depth[if frame.vellum { 3 } else { 0 }]);
            }
            let mut bound = None;
            for d in frame.draws.iter().filter(|d| d.end > d.start) {
                if bound != Some(d.fixed) {
                    if d.fixed {
                        pass.set_vertex_buffer(0, self.fixed.slice(..fixed_bytes.max(1)));
                    } else {
                        pass.set_vertex_buffer(0, self.mesh.slice(..bytes.max(1)));
                    }
                    bound = Some(d.fixed);
                }
                to_batch(&mut pass, group, &mut batch, d.batch);
                pass.set_pipeline(match d.pipe {
                    Pipe::Face => &p.face,
                    Pipe::ChunkFace => &p.chunk_face,
                    Pipe::Edge => &p.edge,
                    Pipe::Board => &p.board,
                    Pipe::Finished => &p.finished,
                    Pipe::LeafEdge => &p.leaf_edge[0],
                    Pipe::LeafFinished => &p.leaf_edge[1],
                    Pipe::FaceCut => &p.cut_depth[1],
                    Pipe::ChunkFaceCut => &p.cut_depth[2],
                    Pipe::Metal => &p.metal,
                });
                pass.draw(d.start..d.end, 0..1);
                let pages = match d.pipe {
                    Pipe::FaceCut => &p.cut[1],
                    Pipe::ChunkFaceCut => &p.cut[2],
                    _ => continue,
                };
                pass.set_pipeline(pages);
                pass.draw(d.start..d.end, 0..1);
            }
            to_batch(&mut pass, group, &mut batch, frame.batch);
            leaves(
                &mut pass,
                if frame.vellum {
                    &p.vellum[usize::from(frame.cut)]
                } else if frame.cut {
                    &p.cut[0]
                } else {
                    &p.leaf
                },
            );
            // Over the pages: thin paper's other side, then the gold; each the page faces again (the
            // book in hand's), then the leaves.
            for (on, pipes, vellum) in [(frame.through, &p.through, &p.vellum[2]), (self.gilt, &p.gold, &p.vellum[3])] {
                if !on {
                    continue;
                }
                for d in frame.draws.iter().filter(|d| d.end > d.start) {
                    let pipe = match d.pipe {
                        Pipe::Face | Pipe::FaceCut => &pipes[1],
                        Pipe::ChunkFace | Pipe::ChunkFaceCut => &pipes[2],
                        _ => continue,
                    };
                    pass.set_vertex_buffer(0, if d.fixed { self.fixed.slice(..fixed_bytes.max(1)) } else { self.mesh.slice(..bytes.max(1)) });
                    to_batch(&mut pass, group, &mut batch, d.batch);
                    pass.set_pipeline(pipe);
                    pass.draw(d.start..d.end, 0..1);
                }
                to_batch(&mut pass, group, &mut batch, frame.batch);
                leaves(&mut pass, if frame.vellum { vellum } else { &pipes[0] });
            }
            // A shelf's scene's scenery, after the books.
            if let Some(s) = scenery {
                s.draw(device, queue, self.format, &self.main_layout, &mut pass, false);
            }
            if frame.wall {
                pass.set_pipeline(&p.wall);
                pass.set_vertex_buffer(0, self.wall.slice(..));
                pass.draw(0..6, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

fn vertex_buffer(device: &wgpu::Device, size: u64, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// `Mat4` as the shader's column arrays.
pub(crate) fn cols(m: Mat4) -> [[f32; 4]; 4] {
    m.to_cols_array_2d()
}

/// A vec3 and a scalar.
pub(crate) fn v4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}
