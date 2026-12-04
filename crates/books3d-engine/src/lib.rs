//! The open book on a canvas: the page physics (`books3d_sim`), a fixed camera, the book's pose in
//! front of it, the lights, pointer picking, and the renderer (`gpu`). Hosts own the frame loop, input
//! and sizing, and forward them here: times in seconds, pointer positions in CSS pixels from the
//! canvas's top-left.
//!
//! World space: y up, the camera on +z looking down −z at the book. The book's own frame is the
//! physics' page frame (x across from the spine, y up the page, z through the stack toward the
//! reader), turned about the spine by the physics' frame yaw, scaled and tilted back a little.

mod gpu;
mod mesh;
mod textures;

use books3d_sim::{Book, Hit, Hover, Params, NODES, PAGE_HEIGHT, PAGE_WIDTH};
use glam::{Mat4, Vec2, Vec3, Vec4Swizzles};
pub use gpu::Renderer;
use std::f32::consts::PI;

/// What the book looks like. Colours are sRGB (0…1): page and endpaper art is decoded from sRGB when
/// lit, the board cloth is used as is.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    /// Leaves in the book (the first and last are endpapers).
    pub leaves: usize,
    /// Leaves on the left at the start.
    pub open: usize,
    /// The book's thickness, in the reference book's units (3.374 is the reference).
    pub thickness: f32,
    /// The dark theme's lights.
    pub dark: bool,
    pub cover: [f32; 3],
    pub paper: [f32; 3],
    pub ink: [f32; 3],
    pub endpaper: [f32; 3],
    /// The mark printed on the boards' endpapers.
    pub accent: [f32; 3],
}

impl Design {
    /// The fields in a fixed order, for hosts that pass numbers: leaves, open, thickness, dark (0 or
    /// 1), then the cover, paper, ink, endpaper and accent colours (sRGB, 0…1). `@books3d/core` writes
    /// the same.
    pub const FIELDS: usize = 19;

    /// Reads that layout; missing or non-finite values keep the defaults.
    pub fn from_slice(v: &[f32]) -> Self {
        let d = Self::default();
        let at = |i: usize, or: f32| v.get(i).copied().filter(|x| x.is_finite()).unwrap_or(or);
        let rgb = |i: usize, or: [f32; 3]| [at(i, or[0]).clamp(0.0, 1.0), at(i + 1, or[1]).clamp(0.0, 1.0), at(i + 2, or[2]).clamp(0.0, 1.0)];
        let leaves = at(0, d.leaves as f32).round().clamp(4.0, 600.0) as usize;
        Self {
            leaves,
            open: (at(1, d.open as f32).round().max(0.0) as usize).min(leaves - 1),
            thickness: at(2, d.thickness).clamp(0.3, 8.0),
            dark: at(3, 0.0) > 0.5,
            cover: rgb(4, d.cover),
            paper: rgb(7, d.paper),
            ink: rgb(10, d.ink),
            endpaper: rgb(13, d.endpaper),
            accent: rgb(16, d.accent),
        }
    }
}

impl Default for Design {
    fn default() -> Self {
        let hex = |h: u32| [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0];
        Self {
            leaves: 120,
            open: 1,
            thickness: 2.6,
            dark: false,
            cover: hex(0x2b_3352),
            paper: hex(0xf8_f4ea),
            ink: hex(0x2a_2824),
            endpaper: hex(0x26_3050),
            accent: hex(0xb8_9450),
        }
    }
}

// The camera: 18° vertical field of view, on a sphere around a pivot behind the book plane.
const FOV_Y: f32 = 18.0 * PI / 180.0;
const EYE: Vec3 = Vec3::new(0.11, -1.32, 54.0);
const PIVOT: Vec3 = Vec3::new(0.11, -1.32, -36.13);
/// The book's vertical centre bias and the plane it sits on.
const CENTRE_Y: f32 = -1.481_904;
const BOOK_Z: f32 = -36.0;
/// The wall that catches the shadow.
pub(crate) const WALL_CENTER: Vec3 = Vec3::new(0.0, CENTRE_Y, -54.5);
pub(crate) const WALL_SIZE: f32 = 172.736;
/// The open book's pose (not specified by the reference: chosen to frame the spread as it does). The
/// model's 0.85 scale times a look-inside zoom, a tilt with the head away from the reader, and an
/// offset that centres the spread.
const BOOK_SCALE: f32 = 0.85 * 0.93;
const BOOK_TILT: f32 = 28.0 * PI / 180.0;
const BOOK_OFFSET: Vec3 = Vec3::new(0.11, -1.3, 0.0);

/// A lighting preset. Colours are sRGB hex, converted to linear light.
struct Preset {
    ambient: (u32, f32),
    key: (u32, f32, Vec3),
    sun: (u32, f32, Vec3),
    spot: (u32, f32, f32),
    spot_base: Vec3,
    half: f32,
    near: f32,
    far: f32,
    bias: f32,
    normal_bias: f32,
    radius: f32,
    map: u32,
}

/// Look inside, light theme.
const LOOK: Preset = Preset {
    ambient: (0x7f_7d7a, 1.4),
    key: (0xf9_f6f0, 1.41, Vec3::new(9.4, 4.6, 4.3)),
    sun: (0xf5_f7ff, 1.4, Vec3::new(-15.0, -15.0, 39.7)),
    spot: (0xff_fadb, 0.5, 0.36),
    spot_base: Vec3::new(24.0, 5.4, 1.0),
    half: 51.9,
    near: 0.001,
    far: 256.8,
    bias: -0.001_18,
    normal_bias: 0.0401,
    radius: 9.74,
    map: 2048,
};

/// Look inside, dark theme.
const LOOK_DARK: Preset = Preset {
    ambient: (0xcf_c4b4, 0.55),
    key: (0xff_e8c8, 1.03, Vec3::new(-7.9, 25.4, 11.1)),
    sun: (0xd6_fffc, 1.6, Vec3::new(5.9, -6.9, 6.7)),
    spot: (0xff_fadb, 2.28, 0.22),
    spot_base: Vec3::new(0.0, 5.4, 1.0),
    half: 66.1,
    near: 0.001,
    far: 280.0,
    bias: -0.001_23,
    normal_bias: 0.0387,
    radius: 10.44,
    map: 2048,
};

fn linear(hex: u32) -> Vec3 {
    let c = |v: u32| {
        let c = (v & 255) as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(c(hex >> 16), c(hex >> 8), c(hex))
}

/// The light shadow camera sits this far back along the key's direction (the reference puts it just
/// in front of the wall, which would clip a book posed nearer the camera; the direction and the
/// receivers' bias in world units are unchanged).
const SHADOW_BACK: f32 = 120.0;

pub struct Stage {
    book: Book,
    design: Design,
    renderer: Renderer,
    /// The canvas in CSS pixels.
    css: Vec2,
    aspect: f32,
    view_proj: Mat4,
    model: Mat4,
    rot: Mat4,
    /// The pointer over the canvas (CSS pixels), if any, and its last position for the lights.
    pointer: Option<Vec2>,
    light_pointer: Vec2,
    spot_pos: Vec3,
    spot_target: Vec3,
    last: Option<f64>,
    time: f64,
    reduced_motion: bool,
    lights_moving: bool,
}

impl Stage {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, design: Design, params: Params) -> Self {
        let book = Book::new(design.leaves, design.open, design.thickness / books3d_sim::MODEL_THICKNESS, params);
        let renderer = Renderer::new(device, queue, format, 2048);
        let p = if design.dark { &LOOK_DARK } else { &LOOK };
        let spot_pos = p.spot_base + Vec3::new(0.0, 0.0, 10.0 - p.spot_base.z);
        let mut s = Self {
            book,
            design,
            renderer,
            css: Vec2::new(1.0, 1.0),
            aspect: 1.0,
            view_proj: Mat4::IDENTITY,
            model: Mat4::IDENTITY,
            rot: Mat4::IDENTITY,
            pointer: None,
            light_pointer: Vec2::ZERO,
            spot_pos,
            spot_target: Vec3::new(0.0, 0.0, -50.0),
            last: None,
            time: 0.0,
            reduced_motion: false,
            lights_moving: false,
        };
        s.place();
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
        self.book.split()
    }

    pub fn leaf_count(&self) -> usize {
        self.book.leaf_count()
    }

    /// Rebuilds the book for a new design, open where it was when that page still exists.
    pub fn set_design(&mut self, design: Design) {
        let params = self.book.params;
        let open = if design.leaves == self.design.leaves && design.open == self.design.open { self.book.split() } else { design.open };
        self.book = Book::new(design.leaves, open.min(design.leaves - 1), design.thickness / books3d_sim::MODEL_THICKNESS, params);
        self.book.set_instant(self.reduced_motion);
        self.design = design;
        self.place();
    }

    pub fn set_params(&mut self, params: Params) {
        self.book.params = params;
    }

    /// With reduced motion, turns land at once instead of swinging over.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
        self.book.set_instant(on);
    }

    /// The canvas's size in CSS pixels (pointer positions are in these).
    pub fn resize(&mut self, css_width: f32, css_height: f32) {
        self.css = Vec2::new(css_width.max(1.0), css_height.max(1.0));
        self.aspect = self.css.x / self.css.y;
        self.place();
    }

    /// The camera, and the book's frame in the world.
    fn place(&mut self) {
        let proj = glam::camera::rh::proj::directx::perspective(FOV_Y, self.aspect, 1.0, 1000.0);
        let view = glam::camera::rh::view::look_at_mat4(EYE, PIVOT, Vec3::Y);
        self.view_proj = proj * view;
        let pose = Mat4::from_translation(Vec3::new(0.0, CENTRE_Y, BOOK_Z) + BOOK_OFFSET) * Mat4::from_rotation_x(-BOOK_TILT);
        let yaw = Mat4::from_rotation_y(-self.book.frame_yaw());
        self.model = pose * Mat4::from_scale(Vec3::splat(BOOK_SCALE)) * yaw;
        self.rot = Mat4::from_rotation_x(-BOOK_TILT) * yaw;
    }

    /// A point in the page frame on the canvas (CSS pixels).
    fn screen(&self, p: Vec3) -> Vec2 {
        let c = self.view_proj * (self.model * p.extend(1.0));
        let ndc = c.xy() / c.w;
        Vec2::new((ndc.x + 1.0) * 0.5 * self.css.x, (1.0 - ndc.y) * 0.5 * self.css.y)
    }

    /// Where a point on the canvas is over the open book: which half, and U, V on that page. With
    /// `clamp`, a point off the book is taken at the nearest point on it; otherwise it misses.
    fn hit(&self, at: Vec2, clamp: bool) -> Option<Hit> {
        let h = 0.5 * PAGE_HEIGHT;
        let (l, r) = (self.book.cover(0), self.book.cover(1));
        let le = l.inner[books3d_sim::BLOCK_NODES - 1];
        let re = r.inner[books3d_sim::BLOCK_NODES - 1];
        let pts = [
            self.screen(Vec3::new(0.0, h, 0.0)),
            self.screen(Vec3::new(0.0, -h, 0.0)),
            self.screen(Vec3::new(le.x, h, le.y)),
            self.screen(Vec3::new(le.x, -h, le.y)),
            self.screen(Vec3::new(re.x, h, re.y)),
            self.screen(Vec3::new(re.x, -h, re.y)),
        ];
        let lo = pts.iter().fold(Vec2::splat(f32::MAX), |a, p| a.min(*p));
        let hi = pts.iter().fold(Vec2::splat(f32::MIN), |a, p| a.max(*p));
        let margin = 4.0;
        if !clamp && (at.x < lo.x - margin || at.x > hi.x + margin || at.y < lo.y - margin || at.y > hi.y + margin) {
            return None;
        }
        let p = at.clamp(lo, hi);
        let v = 1.0 - (p.y - lo.y) / (hi.y - lo.y).max(1.0);
        // The spine and the fore-edges at the pointer's height.
        let along = |top: Vec2, bottom: Vec2| top.x + (bottom.x - top.x) * (1.0 - v);
        let spine = along(pts[0], pts[1]);
        let left = p.x < spine;
        let edge = if left { along(pts[2], pts[3]) } else { along(pts[4], pts[5]) };
        let u = ((p.x - spine).abs() / (edge - spine).abs().max(1.0)).min(1.0);
        Some(Hit { left, u, v: v.clamp(0.0, 1.0) })
    }

    fn ndc(&self, at: Vec2) -> Vec2 {
        Vec2::new(at.x / self.css.x * 2.0 - 1.0, 1.0 - at.y / self.css.y * 2.0)
    }

    /// A press at CSS pixel `(x, y)`, time `t` in seconds. Returns whether it took hold of a leaf (hosts
    /// then capture the pointer).
    pub fn pointer_down(&mut self, x: f32, y: f32, t: f64) -> bool {
        let at = Vec2::new(x, y);
        self.pointer = Some(at);
        let hit = self.hit(at, false);
        self.book.pointer_down(x, y, hit, t * 1000.0)
    }

    /// The pointer moved: drags the held leaf, or hovers.
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        let at = Vec2::new(x, y);
        self.pointer = Some(at);
        if self.book.is_held() {
            if let Some(hit) = self.hit(at, true) {
                self.book.pointer_move(x, y, hit, self.css.x);
            }
        } else {
            let ndc = self.ndc(at);
            self.book.set_hover(Some(Hover { ndc, hit: self.hit(at, false) }));
        }
    }

    /// The press ended (`cancel`: the pointer was lost).
    pub fn pointer_up(&mut self, t: f64, cancel: bool) {
        self.book.pointer_up(t * 1000.0, cancel);
        if let Some(at) = self.pointer {
            let ndc = self.ndc(at);
            self.book.set_hover(Some(Hover { ndc, hit: self.hit(at, false) }));
        }
    }

    /// The pointer left the canvas.
    pub fn pointer_leave(&mut self) {
        self.pointer = None;
        self.book.set_hover(None);
    }

    /// Turns a page: `dir` > 0 forward, < 0 back. Returns whether one turns.
    pub fn flip(&mut self, dir: i32) -> bool {
        self.book.flip(dir)
    }

    /// Runs the book to `t` (seconds). Returns whether the host should keep drawing frames.
    pub fn advance(&mut self, t: f64) -> bool {
        let dt = self.last.map_or(0.0, |l| (t - l).max(0.0)) as f32;
        self.last = Some(t);
        self.time = t;
        self.book.step(dt, t * 1000.0);
        self.place();
        self.ease_lights(dt.min(0.05));
        self.book.moving() || self.lights_moving
    }

    /// The pointer-following spot eases toward its goal once per 60 Hz frame (6%).
    fn ease_lights(&mut self, dt: f32) {
        if let Some(at) = self.pointer {
            self.light_pointer = self.ndc(at).clamp(Vec2::splat(-1.0), Vec2::ONE);
        }
        let p = if self.design.dark { &LOOK_DARK } else { &LOOK };
        let (px, py) = (self.light_pointer.x, self.light_pointer.y);
        let r = 36.0 * (px * 0.7 * PI).sin();
        let n = 36.0 * (py * 0.6 * PI).sin();
        let goal = Vec3::new(p.spot_base.x + r, p.spot_base.y + n, 10.0);
        let k = 1.0 - (1.0 - 0.06f32).powf(60.0 * dt);
        self.spot_pos += (goal - self.spot_pos) * k;
        let tgoal = Vec3::new(0.3 * r, 0.3 * n, -50.0);
        self.spot_target += (tgoal - self.spot_target) * k;
        self.lights_moving = (goal - self.spot_pos).length() > 0.01 || (tgoal - self.spot_target).length() > 0.01;
    }

    fn globals(&self) -> (gpu::Globals, u32) {
        let d = &self.design;
        let p = if d.dark { &LOOK_DARK } else { &LOOK };
        let o = if d.dark { 0.0 } else { 1.0 };
        let (lift, z_push, gain) = (0.7 * o, 4.0 * o, 1.0 + 0.1 * o);
        let (px, py) = (self.light_pointer.x, self.light_pointer.y);
        let key_pos = p.key.2 + Vec3::new(px * lift, py * lift, z_push);
        let key_dir = key_pos.normalize();
        let key_color = linear(p.key.0) * (p.key.1 * gain).max(0.0);
        let sun_dir = (p.sun.2 + Vec3::new(px * lift, py * lift, z_push)).normalize();
        let sun_color = linear(p.sun.0) * (p.sun.1 * gain).max(0.0);
        // The shadow camera looks along the key's direction at the wall's centre.
        let c = WALL_CENTER;
        let off = c - c.dot(key_dir) * key_dir;
        let eye = off + key_dir * (key_pos.length() + SHADOW_BACK);
        let light_view = glam::camera::rh::view::look_at_mat4(eye, off, Vec3::Y);
        let far = p.far + SHADOW_BACK;
        let light_proj = glam::camera::rh::proj::directx::orthographic(-p.half, p.half, -p.half, p.half, p.near, far);
        let range = far - p.near;
        let spot_dir = (self.spot_pos - self.spot_target).normalize();
        let spot_view = glam::camera::rh::view::look_at_mat4(self.spot_pos, self.spot_target, Vec3::Y);
        let spot_proj = glam::camera::rh::proj::directx::perspective(2.0 * p.spot.2, 1.0, 1.0, 275.0);
        let hue = {
            let c = key_color + sun_color;
            let l = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
            if l > 1e-4 {
                c / l
            } else {
                Vec3::ONE
            }
        };
        let rgb = |c: [f32; 3]| [c[0], c[1], c[2], 1.0];
        let page_radius = p.radius * 0.6f32.max(0.25);
        let wall_radius = p.radius * (1.0 + 1.69 * 0.06f32).max(0.25);
        let g = gpu::Globals {
            view_proj: gpu::cols(self.view_proj),
            light_view_proj: gpu::cols(light_proj * light_view),
            model: gpu::cols(self.model),
            rot: gpu::cols(self.rot),
            eye: gpu::v4(EYE, (self.time % 1000.0) as f32),
            ambient: gpu::v4(linear(p.ambient.0) * p.ambient.1, 0.0),
            key_dir: gpu::v4(key_dir, 1.0),
            key_color: gpu::v4(key_color, 0.0),
            sun_dir: gpu::v4(sun_dir, 0.0),
            sun_color: gpu::v4(sun_color, 0.0),
            spot_pos: gpu::v4(self.spot_pos, 0.0),
            spot_dir: gpu::v4(spot_dir, p.spot.2.cos()),
            spot_color: gpu::v4(linear(p.spot.0) * p.spot.1, (p.spot.2 * (1.0 - 0.94)).cos()),
            // The reference's bias is in depth units over its own range: kept the same in world units.
            shadow: [p.bias * (p.far - p.near) / range, p.normal_bias, p.radius, p.map as f32],
            shadow2: [page_radius, wall_radius, 0.855 * 0.5, 1.0],
            tint_mid: [0.5, 0.452_857, 0.335, 0.0],
            tint_dark: [0.255, 0.3, 0.278_143, 0.0],
            hue: gpu::v4(hue, if self.renderer.srgb_target() { 1.0 } else { 0.0 }),
            page: [PAGE_WIDTH, PAGE_HEIGHT, 0.0, 0.0],
            paper: rgb(d.paper),
            ink: rgb(d.ink),
            cover: rgb(d.cover),
            endpaper: rgb(d.endpaper),
            accent: rgb(d.accent),
            bounce: [0.6, 0.52, 0.69, 0.39],
            bounce2: [0.29, 1.87, 0.116, 0.0505],
            page_spec: [0.59, 0.63, 0.62, 12.5],
            misc: [0.39, 90.0, 140.0, 0.0],
            spot_view_proj: gpu::cols(spot_proj * spot_view),
            // The spot casts a shadow in the dark theme only.
            spot_shadow: [-0.000_04, 0.0165, 3.2, if d.dark { 1.0 } else { 0.0 }],
        };
        (g, p.map)
    }

    /// The live leaves' uniforms.
    fn leaf_slots(&self) -> Vec<gpu::LeafSlot> {
        let split = self.book.split();
        let leaves = self.book.leaf_count();
        let mut out = Vec::with_capacity(books3d_sim::WINDOW);
        for l in self.book.live().iter().filter(|l| l.visible()) {
            let nodes: [[f32; 4]; NODES] = std::array::from_fn(|i| {
                let a = l.nodes[i.saturating_sub(1)];
                let b = l.nodes[(i + 1).min(NODES - 1)];
                let t = (b - a).normalize_or(Vec2::X);
                [l.nodes[i].x, l.nodes[i].y, t.x, t.y]
            });
            // Depth bias: the leaf nearest the split always wins against the stack under it.
            let left = l.leaf < split;
            let c = if left { split - 1 - l.leaf } else { l.leaf - split }.min(14) as f32;
            let mut d = -2.0 - (14.0 - c) * 8.0;
            if left {
                d -= 0.5;
            }
            if l.angle > 0.0 && l.angle < PI {
                d -= if c == 0.0 { 24.0 } else { 6.0 } * l.angle.cos().abs();
            }
            let front = mesh::page_id(l.leaf, leaves, true);
            let back = mesh::page_id(l.leaf, leaves, false);
            let cu = l.curl_uniforms;
            out.push(gpu::LeafSlot {
                nodes,
                curl: [cu.amount, cu.power, cu.angle, cu.span],
                curl2: [cu.pivot_u, cu.pivot_v, cu.stretch, cu.lift_sign],
                info: [front, back, (l.render_angle / PI).clamp(0.0, 1.0), d],
                info2: [if front < 0.0 { 0.0 } else { 1.0 }, if back < 0.0 { 0.0 } else { 1.0 }, 0.0, 0.0],
                pad: [[0.0; 4]; 11],
            });
        }
        out
    }

    /// Draws into `target` (a `width` × `height` view of the renderer's format).
    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, width: u32, height: u32) {
        if (self.css.x - width as f32).abs() > 0.5 && self.css == Vec2::ONE {
            self.resize(width as f32, height as f32);
        }
        let (globals, shadow_size) = self.globals();
        let leaves = self.leaf_slots();
        let mut meshes = Vec::with_capacity(8192);
        mesh::block_faces(&self.book, &mut meshes);
        let faces = meshes.len() as u32;
        mesh::block_edges(&self.book, &mut meshes);
        let edges = meshes.len() as u32 - faces;
        mesh::boards(&self.book, &mut meshes);
        let frame = gpu::Frame { globals, leaves: &leaves, meshes: &meshes, faces, edges, shadow_size };
        self.renderer.render(device, queue, target, width, height, &frame);
    }
}
