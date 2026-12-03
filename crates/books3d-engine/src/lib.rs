//! The book on a canvas: the physics (`books3d_sim`), a camera that frames the open book, pointer
//! picking and the hand's drag, and the renderer (`gpu`). Hosts own the frame loop, input and sizing,
//! and forward them here with times in seconds and pointer positions in normalised device coordinates.
//!
//! World space: x across the open book (the spine at 0, a page 1 wide), y up, z along the spine (the
//! page's height, centred, the head of the page away from the reader). The physics' cross-section is
//! the x-y plane.

mod gpu;

use books3d_sim::{Book, Params, NODES};
use glam::{Mat4, Vec2, Vec3, Vec4Swizzles};
pub use gpu::Renderer;

/// What the book looks like. Colours are linear RGB.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    /// Turnable leaves, covers included when `boards`.
    pub leaves: usize,
    /// Leaves on the left at the start (0: closed on its front cover).
    pub open: usize,
    /// Sheets in the block beyond the turnable leaves (its thickness).
    pub body: f32,
    /// Whether the first and last leaves are hard covers.
    pub boards: bool,
    /// Page height over page width.
    pub aspect: f32,
    pub cover: [f32; 3],
    pub paper: [f32; 3],
    pub ink: [f32; 3],
}

impl Design {
    /// The fields in a fixed order, for hosts that pass numbers: leaves, open, body, boards (0 or 1),
    /// aspect, then the cover, paper and ink colours (linear RGB). `@books3d/core` writes the same.
    pub const FIELDS: usize = 14;

    /// Reads `to_array`'s layout; missing or non-finite values keep the defaults.
    pub fn from_slice(v: &[f32]) -> Self {
        let d = Self::default();
        let at = |i: usize, or: f32| v.get(i).copied().filter(|x| x.is_finite()).unwrap_or(or);
        let rgb = |i: usize, or: [f32; 3]| [at(i, or[0]).clamp(0.0, 1.0), at(i + 1, or[1]).clamp(0.0, 1.0), at(i + 2, or[2]).clamp(0.0, 1.0)];
        let leaves = at(0, d.leaves as f32).round().clamp(1.0, 64.0) as usize;
        Self {
            leaves,
            open: (at(1, d.open as f32).round().max(0.0) as usize).min(leaves),
            body: at(2, d.body).clamp(0.0, 2000.0),
            boards: at(3, 1.0) > 0.5 && leaves >= 2,
            aspect: at(4, d.aspect).clamp(0.3, 3.0),
            cover: rgb(5, d.cover),
            paper: rgb(8, d.paper),
            ink: rgb(11, d.ink),
        }
    }
}

impl Default for Design {
    fn default() -> Self {
        Self { leaves: 10, open: 3, body: 60.0, boards: true, aspect: 1.45, cover: [0.05, 0.08, 0.2], paper: [0.85, 0.8, 0.7], ink: [0.06, 0.055, 0.05] }
    }
}

/// How far outside the page a press may land and still take a leaf (world units).
const REACH: f32 = 0.08;

/// Where the hand holds a leaf, across its width: near the edge wherever the press lands, so a press
/// in the middle of a page turns it rather than folding its outer part over.
const GRIP: f32 = 0.9;

struct Drag {
    /// The plane the pointer is read on: through the pressed point, facing the camera.
    plane: (Vec3, Vec3),
    /// The held point when pressed (cross-section).
    grip: Vec2,
    /// The held point's distance from the binding.
    reach: f32,
}

pub struct Stage {
    book: Book,
    design: Design,
    renderer: Renderer,
    view_proj: Mat4,
    eye: Vec3,
    aspect: f32,
    drag: Option<Drag>,
    reduced_motion: bool,
}

impl Stage {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, design: Design, params: Params) -> Self {
        let book = Book::new(design.leaves, design.open, design.body, design.boards, params);
        let renderer = Renderer::new(device, format, design.leaves);
        let mut s = Self { book, design, renderer, view_proj: Mat4::IDENTITY, eye: Vec3::ZERO, aspect: 1.0, drag: None, reduced_motion: false };
        s.frame(1.0);
        s
    }

    pub fn design(&self) -> &Design {
        &self.design
    }

    pub fn params(&self) -> Params {
        self.book.params
    }

    /// The page the book is open at: how many leaves lie on the left.
    pub fn opened(&self) -> usize {
        self.book.opened()
    }

    /// Rebuilds the book for a new design, open where it was when that page still exists.
    pub fn set_design(&mut self, device: &wgpu::Device, design: Design) {
        let params = self.book.params;
        let open = self.book.opened().min(design.leaves);
        self.book = Book::new(design.leaves, open, design.body, design.boards, params);
        self.renderer.resize_leaves(device, design.leaves);
        self.design = design;
        self.drag = None;
    }

    /// Replaces the physics' feel from the next step (a new step rate rebuilds the book's clock).
    pub fn set_params(&mut self, params: Params) {
        if params.hz != self.book.params.hz {
            let open = self.book.opened();
            let d = &self.design;
            self.book = Book::new(d.leaves, open, d.body, d.boards, params);
        } else {
            self.book.params = params;
        }
    }

    /// With reduced motion, turns land at once instead of swinging over.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
    }

    /// The camera for a canvas of `aspect` (width / height): from above and in front, as a reader sees
    /// a book on a desk, as close as it can be while the whole open spread and a page standing up at the
    /// spine stay in view.
    fn frame(&mut self, aspect: f32) {
        self.aspect = aspect;
        let half = self.design.aspect * 0.5;
        let fov = 30f32.to_radians();
        let tilt = 52f32.to_radians();
        let dir = Vec3::new(0.0, tilt.sin(), tilt.cos());
        let target = Vec3::new(0.0, 0.25, 0.0);
        let mut corners = Vec::with_capacity(12);
        for x in [-1.03, 1.03] {
            for z in [-half, half] {
                corners.push(Vec3::new(x, 0.0, z));
            }
        }
        for z in [-half, half] {
            corners.push(Vec3::new(0.0, 1.05, z));
        }
        let camera = |dist: f32| {
            let eye = target + dir * dist;
            let proj = glam::camera::rh::proj::directx::perspective(fov, aspect, dist * 0.2, dist * 3.0);
            (eye, proj * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y))
        };
        let fits = |m: Mat4| {
            corners.iter().all(|c| {
                let p = m.project_point3(*c);
                p.x.abs() <= 0.96 && p.y.abs() <= 0.96
            })
        };
        // wgpu's clip space is DirectX's: depth 0 to 1, y up. Search for the nearest distance that fits.
        let (mut lo, mut hi) = (0.5f32, 40.0f32);
        for _ in 0..24 {
            let mid = 0.5 * (lo + hi);
            if fits(camera(mid).1) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        (self.eye, self.view_proj) = camera(hi);
    }

    /// The ray under a pointer at normalised device coordinates.
    fn ray(&self, ndc: Vec2) -> (Vec3, Vec3) {
        let inv = self.view_proj.inverse();
        let near = inv * ndc.extend(0.0).extend(1.0);
        let far = inv * ndc.extend(1.0).extend(1.0);
        let (near, far) = (near.xyz() / near.w, far.xyz() / far.w);
        (near, (far - near).normalize())
    }

    /// A press. Returns whether it took hold of a leaf (hosts then capture the pointer).
    pub fn pointer_down(&mut self, ndc: Vec2, t: f64) -> bool {
        let (o, d) = self.ray(ndc);
        // Where the press meets the top of the stacks: enough to choose a side; `pick` then takes the
        // highest leaf over that point, so a leaf in the air is caught first.
        let top = self.book.stack_height(1.0).max(self.book.stack_height(-1.0));
        if d.y.abs() < 1e-5 {
            return false;
        }
        let hit = o + d * ((top - o.y) / d.y);
        let half = self.design.aspect * 0.5;
        if hit.x.abs() > 1.0 + REACH || hit.z.abs() > half + REACH || hit.x.abs() < 0.04 {
            return false;
        }
        let Some(leaf) = self.book.pick(hit.x) else { return false };
        let mut nodes = [Vec2::ZERO; NODES];
        self.book.nodes(leaf, &mut nodes);
        let grip = nodes[(GRIP * (NODES - 1) as f32).round() as usize];
        let reach = (grip - Vec2::new(0.0, self.book.binding())).length();
        let normal = (self.eye - hit).normalize();
        self.drag = Some(Drag { plane: (hit, normal), grip, reach });
        self.book.grab(leaf, GRIP, t, grip);
        true
    }

    pub fn pointer_move(&mut self, ndc: Vec2, t: f64) {
        let Some(drag) = &self.drag else { return };
        let (o, d) = self.ray(ndc);
        let (p0, n) = drag.plane;
        let den = d.dot(n);
        if den.abs() < 1e-6 {
            return;
        }
        let hit = o + d * ((p0 - o).dot(n) / den);
        let root = self.book.binding();
        let reach = drag.reach;
        // The held point moves as the pointer does. It can't go further from the binding than it is
        // (the paper doesn't stretch), and dragging across lifts it into an arc over the spine,
        // whatever the pointer's height.
        let moved = hit - p0;
        let mut p = Vec2::new(drag.grip.x + moved.x, drag.grip.y + moved.y - root);
        if p.length() > reach {
            p = p.normalize() * reach;
        }
        let arc = 0.75 * (reach * reach - p.x * p.x).max(0.0).sqrt();
        p.y = p.y.max(arc);
        self.book.drag(t, Vec2::new(p.x, root + p.y));
    }

    pub fn pointer_up(&mut self, t: f64) {
        if self.drag.take().is_some() {
            self.book.release(t);
        }
    }

    /// Turns a page: `dir` > 0 forward, < 0 back. Returns whether one turns.
    pub fn flip(&mut self, dir: f32, t: f64) -> bool {
        self.book.flip(dir, t)
    }

    /// Runs the physics to `t` (seconds). Returns whether the host should keep drawing frames.
    pub fn advance(&mut self, t: f64) -> bool {
        let moving = self.book.advance(t);
        if !moving || !self.reduced_motion || self.book.is_held() {
            return moving;
        }
        // Reduced motion: land the turn now by running the physics ahead (it is cheap) to rest. The
        // clock then stands a little in the future, which only delays the next turn's first steps.
        let mut ahead = t;
        for _ in 0..1200 {
            ahead += 1.0 / f64::from(self.book.params.hz);
            if !self.book.advance(ahead) {
                break;
            }
        }
        false
    }

    /// Draws into `target` (a `width` × `height` view of the renderer's format).
    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, width: u32, height: u32) {
        self.frame(width as f32 / height.max(1) as f32);
        let mut leaves = Vec::with_capacity(self.book.leaf_count());
        let mut nodes = [Vec2::ZERO; NODES];
        for i in 0..self.book.leaf_count() {
            self.book.nodes(i, &mut nodes);
            leaves.push(nodes);
        }
        let scene = gpu::Scene {
            view_proj: self.view_proj,
            eye: self.eye,
            design: &self.design,
            leaves: &leaves,
            active: self.book.active(),
            blocks: [self.book.block(-1.0), self.book.block(1.0)],
            binding: self.book.binding(),
            thickness: self.book.params.thickness,
            gutter: self.book.params.gutter,
        };
        self.renderer.render(device, queue, target, width, height, &scene);
    }
}
