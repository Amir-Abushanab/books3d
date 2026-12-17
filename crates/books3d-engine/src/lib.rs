//! The open book on a canvas: the page physics (`books3d_sim`), a fixed camera, the book's pose in
//! front of it, the lights, pointer picking, and the renderer (`gpu`). Hosts own the frame loop, input
//! and sizing, and forward them here: times in seconds, pointer positions in CSS pixels from the
//! canvas's top-left.
//!
//! World space: y up, the camera on +z looking down −z at the book. The book's own frame is the
//! physics' page frame (x across from the spine, y up the page, z through the stack toward the
//! reader), turned about the spine by the physics' frame yaw, scaled and tilted back a little.

mod extras;
mod gpu;
mod hardware;
mod mesh;
mod parts;
mod read;
mod scenes;
mod scroll;
mod strip;
mod textures;
mod thumbs;

use books3d_sim::{clamp01, Book, Hit, Hover, Params, ReadView, BLOCK_NODES, BOARD, BOARD_GAP, BOARD_OVERHANG, COVER_NODES, NODES, PAGE_HEIGHT, PAGE_WIDTH};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4, Vec4Swizzles};
pub use gpu::Renderer;
use mesh::Vertex;
pub use parts::{load, loaded, LoadError, Part};
use std::f32::consts::{FRAC_PI_2, PI};

/// What the book looks like. Colours are sRGB (0…1): page and endpaper art is decoded from sRGB when
/// lit, the board cloth is used as is.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    /// Leaves in the book (the first and last are endpapers).
    pub leaves: usize,
    /// The page it opens at: leaves on the left.
    pub page: usize,
    /// Whether it starts open (otherwise closed, showing its front board).
    pub open: bool,
    /// A zine: a stapled booklet of at most 32 leaves, every leaf live, paper covers, no boards.
    pub zine: bool,
    /// The book's thickness, in the reference book's units (3.374 is the reference).
    pub thickness: f32,
    /// The dark theme's lights.
    pub dark: bool,
    pub cover: [f32; 3],
    pub paper: [f32; 3],
    pub ink: [f32; 3],
    /// The endpapers' stock, printed all over with a small mark in a little of the ink: pasted inside
    /// the boards and the first and last leaves.
    pub endpaper: [f32; 3],
    /// The foil's colour (the host draws the covers with it).
    pub accent: [f32; 3],
    /// A right-to-left book: bound on the right, turning from left to right. It is drawn mirrored
    /// (the hosts hand it pages and covers drawn mirrored, so they read the right way round); the
    /// physics and the pointer stay in the left-to-right book's frame.
    pub rtl: bool,
    /// The page's shape: its height over the reference's portrait page's (the physics keeps the page's
    /// width across from the spine; the book is drawn stretched up the page by this), and the book's
    /// scale, which keeps the page's area, so books of other shapes stand among the others at their
    /// sizes (`Design::with_aspect` sets both from the page's width over its height).
    pub stretch: f32,
    pub size: f32,
    /// How it is bound: `CASE` (a hardcover), `PAPERBACK` (a soft cover glued to the block), `SPIRAL`
    /// or `SPIRAL_BOARDS` (wire through its leaves), `BOARD_BOOK`, `STAB` (thread-bound), `ACCORDION`
    /// (a folded strip); a zine is
    /// `zine`.
    pub binding: u8,
    /// The details, as `DETAILS` lays them out.
    pub details: [f32; 9],
    /// More details, as `MORE` lays them out.
    pub more: [f32; MORE_LEN],
    /// How far its clasps have swung open (0 shut … 1): the stage's, as it opens the book, not the
    /// host's.
    pub clasp_open: f32,
    /// An accordion's strip pulled out flat: how far (0 folded in its boards … 1 flat), how far it is
    /// turned over (0 its obverse up … 1 its reverse), where each is going (0 or 1), its zoom (1: the
    /// open book's size) and the place along it at the view's middle. The stage's, not the host's.
    pub strip: [f32; 6],
}

/// `Design::details`: the page edges' finish (0 plain, 1 gilt, 2 sprayed, 3 deckled) and their colour
/// (sRGB, 0…1), the ribbon's colour and the headbands' (each packed as `0xrrggbb + 1`, 0 for none),
/// the spine's rounding (1 rounded, 0 flat), a dust jacket (1), and binding along the top (1: the book
/// is drawn a quarter turn round, flipping upward). The edges and the jacket go to the shader; the
/// ribbon, headbands and jacket are drawn by the `details` part, which also turns a top-bound book.
pub const DETAILS: [f32; 9] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `Design::more`, after the details: the second and third ribbons' colours (packed as the first's, 0
/// for none) and where each of the three lies (its leaf + 1, as `page` counts; 0: at the page the
/// book is open at, beside any others there); limp covers (1: a hardcover's boards are limp leather)
/// and their yapp (1: overhanging and folded round the block); rounded corners (1: the leaves', the
/// blocks' and the boards' fore-edge corners, as a board book's); the ribbons the `details` part's, the
/// rest the `binding` part's. Then how much the paper shows its other side through (0…1: thin paper,
/// India paper; a pass of its own).
/// Then a thumb index (the `thumbs` part's, its notches cut by the page shader): how many tabs (0:
/// none), each tab's label (up to four characters packed six bits each: A to Z as 1 to 26, 0 to 9 as
/// 27 to 36) and each one's first leaf + 1 (0: spread evenly through the book), 26 of each. Then
/// metal fittings (the `metal` part's, drawn in the metal pass): clasps over the fore-edge (0 to 2),
/// bosses (1: corner pieces and a boss on each board), and the metal's colour (packed as the
/// ribbon's; 0: brass). Then the leaves' stock (1: vellum, stiffer, warm, translucent and cockled; its
/// look the show-through pass's). Then an accordion's panels: how many pages its strip has (0: every
/// page its leaves hold), where they don't fill its last leaf (the `binding` part's). Then how much of
/// its shadow on the wall is taken away (0: all of it cast; 1: none).
pub const MORE: [f32; MORE_LEN] = [0.0; MORE_LEN];
pub const MORE_LEN: usize = 68;

/// `Design::binding`'s values.
pub const CASE: u8 = 0;
pub const PAPERBACK: u8 = 1;
/// Spiral-bound with paper covers, and with board covers.
pub const SPIRAL: u8 = 3;
pub const SPIRAL_BOARDS: u8 = 4;
/// A board book: thick card leaves turning rigidly about the spine, under a hardcover's boards.
pub const BOARD_BOOK: u8 = 5;
/// Thread-bound: sewn through near the spine edge with thread round it, soft paper covers, no boards.
pub const STAB: u8 = 6;
/// Accordion-folded: one strip folded back and forth between two boards, no spine.
pub const ACCORDION: u8 = 7;
/// A scroll: one long sheet rolled on two rollers, read by rolling it along (`crate::scroll`).
pub const SCROLL: u8 = 8;

impl Design {
    /// The fields in a fixed order, for hosts that pass numbers: leaves, page, thickness, dark (0 or
    /// 1), then the cover, paper, ink, endpaper and accent colours (sRGB, 0…1), then open, zine and
    /// rtl (0 or 1), then the page's stretch and the book's scale (see `with_aspect`), the binding and
    /// the details (`DETAILS`, then `MORE`). `@books3d/core` writes the same.
    pub const FIELDS: usize = 34 + MORE_LEN;

    /// Reads that layout; missing or non-finite values keep the defaults.
    pub fn from_slice(v: &[f32]) -> Self {
        let d = Self::default();
        let at = |i: usize, or: f32| v.get(i).copied().filter(|x| x.is_finite()).unwrap_or(or);
        let rgb = |i: usize, or: [f32; 3]| [at(i, or[0]).clamp(0.0, 1.0), at(i + 1, or[1]).clamp(0.0, 1.0), at(i + 2, or[2]).clamp(0.0, 1.0)];
        let zine = at(20, 0.0) > 0.5;
        let most = if zine { books3d_sim::ZINE_MAX } else { 1600 } as f32;
        let leaves = books3d_sim::within(at(0, d.leaves as f32).round(), 4.0, most) as usize;
        Self {
            leaves,
            page: (at(1, d.page as f32).round().max(0.0) as usize).min(leaves - 1),
            open: at(19, 1.0) > 0.5,
            zine,
            thickness: at(2, d.thickness).clamp(0.3, 8.0),
            dark: at(3, 0.0) > 0.5,
            cover: rgb(4, d.cover),
            paper: rgb(7, d.paper),
            ink: rgb(10, d.ink),
            endpaper: rgb(13, d.endpaper),
            accent: rgb(16, d.accent),
            rtl: at(21, 0.0) > 0.5,
            stretch: at(22, 1.0).clamp(0.2, 4.0),
            size: at(23, 1.0).clamp(0.3, 3.0),
            binding: at(24, 0.0) as u8,
            details: std::array::from_fn(|i| at(25 + i, DETAILS[i])),
            more: std::array::from_fn(|i| at(34 + i, MORE[i])),
            // A book that starts open has its clasps open.
            clasp_open: if at(19, 1.0) > 0.5 { 1.0 } else { 0.0 },
            strip: [0.0; 6],
        }
    }

    /// Whether it needs a part of the engine: `binding` for a zine, another binding (but a paperback's
    /// and a scroll's), limp covers or rounded corners; `details` for a paperback's spine, ribbons,
    /// headbands, a jacket or a top binding; `thumbs` for a thumb index; `metal` for clasps or bosses;
    /// `scroll` for a scroll; `strip` for an accordion. (`Part::DRAWN` are those a design may need.)
    pub fn needs(&self, part: Part) -> bool {
        match part {
            Part::Binding => self.zine || ![CASE, PAPERBACK, SCROLL].contains(&self.binding) || self.more[5..8].iter().any(|x| *x > 0.0),
            Part::Details => {
                self.binding == PAPERBACK
                    || self.details[4] + self.details[5] + self.details[7] + self.details[8] > 0.0
                    || self.more[..5].iter().any(|x| *x > 0.0)
            }
            Part::Thumbs => self.more[9] > 0.0,
            Part::Metal => self.more[62] + self.more[63] > 0.0,
            Part::Scroll => self.binding == SCROLL,
            Part::Strip => self.binding == ACCORDION,
            _ => false,
        }
    }

    /// Whether it has clasps, which open before its boards may swing.
    fn clasped(&self) -> bool {
        self.more[62] > 0.5 && self.binding == CASE
    }

    /// Whether its blocks are drawn by a part (`parts::blocks`): rounded, cut by a thumb index, or a
    /// scroll's sheet.
    pub(crate) fn own_blocks(&self) -> bool {
        self.rounded() || self.more[9] > 0.5 || self.binding == SCROLL
    }

    /// Whether its fore-edge corners are rounded: a board book's, or any with rounded corners.
    pub(crate) fn rounded(&self) -> bool {
        self.binding == BOARD_BOOK || self.more[7] > 0.5
    }

    /// The design for a page `aspect` wide over its height: its height in the physics' frame, and the
    /// scale that keeps its area (the reference's page, `PAGE_WIDTH / PAGE_HEIGHT`, exactly as it is).
    pub fn with_aspect(self, aspect: f32) -> Self {
        let a0 = PAGE_WIDTH / PAGE_HEIGHT;
        let (stretch, size) = if (aspect - a0).abs() < 1e-4 { (1.0, 1.0) } else { (a0 / aspect, (aspect / a0).sqrt()) };
        Self { stretch, size, ..self }
    }
}

impl Default for Design {
    fn default() -> Self {
        let hex = |h: u32| [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0];
        Self {
            leaves: 120,
            page: 1,
            open: true,
            zine: false,
            thickness: 3.374,
            dark: false,
            cover: hex(0x2b_3352),
            paper: hex(0xff_ffff),
            ink: hex(0x2a_2824),
            endpaper: hex(0xff_ffff),
            accent: hex(0xb8_9450),
            rtl: false,
            stretch: 1.0,
            size: 1.0,
            binding: CASE,
            details: DETAILS,
            more: MORE,
            clasp_open: 0.0,
            strip: [0.0; 6],
        }
    }
}

// The camera: 18° vertical field of view, on a sphere around a pivot behind the book plane.
const FOV_Y: f32 = 18.0 * PI / 180.0;
const EYE: Vec3 = Vec3::new(0.11, -1.32, 54.0);
const PIVOT: Vec3 = Vec3::new(0.11, -1.32, -36.13);
/// The camera as a scene that moves it starts from: eye, target, vertical field of view.
pub(crate) const CAMERA: (Vec3, Vec3, f32) = (EYE, PIVOT, FOV_Y);
/// The book's vertical centre bias and the plane it sits on.
const CENTRE_Y: f32 = -1.481_904;
const BOOK_Z: f32 = -36.0;
/// The wall that catches the shadow.
pub(crate) const WALL_CENTER: Vec3 = Vec3::new(0.0, CENTRE_Y, -54.5);
pub(crate) const WALL_SIZE: f32 = 172.736;
/// The model's scale.
const MODEL_SCALE: f32 = 0.85;
/// The open book: brought forward to the look-inside plane, a tenth larger, its spine on the camera's
/// axis; it leans back 22° (head away from the reader), nodding with the cursor's height from 12° (at
/// the top of the view) to 34° (at the bottom), eased at 6/s. Read mode (a phone) leans it 12.5°.
const OPEN_POS: Vec3 = Vec3::new(0.11, -1.512, -25.75);
const OPEN_ZOOM: f32 = 1.1;
const OPEN_LEAN: f32 = 22.0 * PI / 180.0;
const LEAN_UP: f32 = 10.0 * PI / 180.0;
const LEAN_DOWN: f32 = 12.0 * PI / 180.0;
const LEAN_READ: f32 = 12.5 * PI / 180.0;
const LEAN_EASE: f32 = 6.0;
/// The closed book's pose: standing nearer the camera (so its fore-edge recedes visibly), turned to
/// show its spine, leaning, and seen slightly from below (chosen to match the reference's closed
/// book; the open pose is the look-inside framing).
const CLOSED_TURN: f32 = 30.0 * PI / 180.0;
const CLOSED_LEAN: f32 = 6.0 * PI / 180.0;
const CLOSED_PITCH: f32 = -10.0 * PI / 180.0;
const CLOSED_NEAR: f32 = 28.0;
/// Where paper's highlights start to roll off toward white (`paper_out` in book.wgsl): what it writes
/// under this is untouched.
const PAPER_KNEE: f32 = 0.88;
/// A clasped book's clasps take this long to open (s), and the book in hand turns its fore-edge this
/// much toward the reader as they do, so their swing round it shows (radians), until it opens.
const CLASP_TIME: f32 = 1.0;
const CLASP_TURN: f32 = 0.8;
/// The board's reach past the head and foot of the pages.
pub(crate) const BOARD_SQUARE: f32 = 0.36;
/// A board book's leaves' fore-edge corners are rounded this much (its boards' round the same
/// centres).
pub(crate) const BOARD_CORNER: f32 = 1.0;
/// The closed book's spine bulges this far past the block's spine edge.
pub(crate) const SPINE_BULGE: f32 = 0.35;

/// A cover's material until the host gives one (a cloth case): shininess, reflectiveness, the base
/// grain's and the emboss's bump scales; foil specular, detail, opacity, offset; foil silver, gloss
/// opacity and specular, glitter opacity; cloth gloss, sheen, weave, fibre; sheen roughness, wrap,
/// the base grain (0 cloth, 1 board, 2 paper, 3 none), and the first layer of the cover store's masks;
/// how far the art keeps its own colours (`trueColor`), and three spare.
const COVER_MATERIAL: [f32; 24] = [8.0, 0.35, 0.05, 0.1, 0.3, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.3, 0.6, 0.3, 0.05, 0.55, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

/// A lighting preset. Colours are sRGB hex.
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
}

/// Browsing (a closed book), light theme.
const BROWSE: Preset = Preset {
    ambient: (0xff_ffff, 0.83),
    key: (0xb3_aba2, 3.61, Vec3::new(-2.4, 3.5, 9.9)),
    sun: (0xae_a7a7, 2.63, Vec3::new(22.5, 33.5, 6.8)),
    spot: (0xff_fadb, 0.5, 0.36),
    spot_base: Vec3::new(24.0, 5.4, 1.0),
    half: 62.1,
    near: 0.001,
    far: 256.8,
    bias: -0.002_53,
    normal_bias: 0.0165,
    radius: 6.0,
};

/// Browsing, dark theme.
const BROWSE_DARK: Preset = Preset {
    ambient: (0xdd_cbb4, 0.58),
    key: (0xfd_b958, 1.77, Vec3::new(-35.8, 26.0, 41.4)),
    sun: (0xd6_fffc, 2.33, Vec3::new(-4.5, -4.5, 7.5)),
    spot: (0xff_fadb, 0.79, 0.36),
    spot_base: Vec3::new(24.0, 5.4, 1.0),
    half: 66.1,
    near: 0.001,
    far: 280.0,
    bias: -0.006,
    normal_bias: 0.0387,
    radius: 10.44,
};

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
};

/// A preset blended between two: numbers linearly, colours per 8-bit sRGB channel (rounded), then
/// taken to linear light.
struct Lights {
    ambient: Vec3,
    key: Vec3,
    key_pos: Vec3,
    sun: Vec3,
    sun_pos: Vec3,
    spot: Vec3,
    spot_angle: f32,
    spot_base: Vec3,
    half: f32,
    near: f32,
    far: f32,
    bias: f32,
    normal_bias: f32,
    radius: f32,
}

fn mix_lights(a: &Preset, b: &Preset, t: f32) -> Lights {
    let f = |x: f32, y: f32| x + (y - x) * t;
    let c = |x: (u32, f32), y: (u32, f32)| {
        let ch = |s: u32| {
            let (p, q) = (((x.0 >> s) & 255) as f32, ((y.0 >> s) & 255) as f32);
            f(p, q).round() as u32
        };
        linear((ch(16) << 16) | (ch(8) << 8) | ch(0)) * f(x.1, y.1)
    };
    Lights {
        ambient: c(a.ambient, b.ambient),
        key: c((a.key.0, a.key.1), (b.key.0, b.key.1)),
        key_pos: a.key.2.lerp(b.key.2, t),
        sun: c((a.sun.0, a.sun.1), (b.sun.0, b.sun.1)),
        sun_pos: a.sun.2.lerp(b.sun.2, t),
        spot: c((a.spot.0, a.spot.1), (b.spot.0, b.spot.1)),
        spot_angle: f(a.spot.2, b.spot.2),
        spot_base: a.spot_base.lerp(b.spot_base, t),
        half: f(a.half, b.half),
        near: f(a.near, b.near),
        far: f(a.far, b.far),
        bias: f(a.bias, b.bias),
        normal_bias: f(a.normal_bias, b.normal_bias),
        radius: f(a.radius, b.radius),
    }
}

/// How bright lights make white paper facing `n` at its brightest (its luma, but for π): the ambient
/// light, the spot's pool, and the key and the sun at `gain`, their places moved by `shift`, each
/// with its sheen toward a viewer in front (the page shader's Blinn-Phong: 0.44 is π times its
/// strength at the peak).
#[inline(never)]
fn paper_light(l: &Lights, n: Vec3, shift: Vec3, gain: f32) -> f32 {
    let on = |at: Vec3| {
        let d = (at + shift).normalize();
        n.dot(d).max(0.0) * (1.0 + 0.44 * n.dot((d + Vec3::Z).normalize()).max(0.0).powi(12))
    };
    (l.ambient + l.spot + gain * (l.key * on(l.key_pos) + l.sun * on(l.sun_pos))).dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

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
const SHADOW_MAP: u32 = 2048;

/// The wall moves back this far behind the shelf, its shadow half as dark.
const ROW_WALL_BACK: f32 = 15.75;

/// A press: on the closed book on its own (a spin, or a click that opens it), or on the shelf (a drag
/// along it, or a click on a book: the face-out one opens, another is picked).
#[derive(Clone, Copy, Debug)]
enum Press {
    Book {
        at: Vec2,
        t: f64,
        max_move: f32,
    },
    /// On a thumb index's tab (its notch): a click goes to the section starting at `leaf`; a drag
    /// becomes the press it would have been.
    Tab {
        at: Vec2,
        t: f64,
        leaf: usize,
    },
    Row {
        at: Vec2,
        t: f64,
        max_move: f32,
        over: Option<usize>,
    },
}

/// One book on the stage.
struct Slot {
    book: Book,
    design: Design,
    model: Mat4,
    rot: Mat4,
    /// How it is drawn from `model` (and `rot`): as it is; mirrored, right to left, across a plane x =
    /// const (world: in its place on the shelf, through the eye on its own or open, where its image is
    /// the screen's mirror of `model`'s); or top-bound, turned a quarter (clockwise on screen) about an
    /// axis along the view (the eye's in hand, its own middle face-out in the row).
    view: Mat4,
    view_rot: Mat4,
    /// Whether it is drawn turned a quarter, and how far the key and the fill lights turn with it
    /// (radians about the view's axis).
    turned: bool,
    lit: f32,
    /// Which way its pages face, lying flat in it (the world's; its page frame's yaw left out).
    facing: Vec3,
    /// Its mesh while at rest, built once.
    mesh: Option<(Vec<Vertex>, [u32; 6])>,
    /// Whether it has pages of its own (else the placeholder art), each content page's layer in the
    /// page store (−1: blank paper until it is up), its cover art's slot and whole layer in the cover
    /// store (−1: none), and the cover's material.
    content: bool,
    layers: Vec<i32>,
    cover: [i32; 2],
    material: [f32; 24],
}

impl Slot {
    /// Its size on a shelf (world units), and what a scene needs to know of its shape.
    fn dims(&self) -> books3d_sim::scenes::Dims {
        let (size, stretch) = (self.design.size * MODEL_SCALE, self.design.stretch);
        let top = self.design.details[8] > 0.5;
        // A top-bound book face-out is turned a quarter: as wide as its page is tall.
        let turned = if top { stretch * PAGE_HEIGHT / PAGE_WIDTH } else { 1.0 };
        books3d_sim::scenes::Dims {
            width: 2.0 * (self.book.stack_half() + BOARD_GAP + BOARD) * size,
            face: books3d_sim::FACE_WIDTH * self.design.size * turned,
            height: (PAGE_HEIGHT + 2.0 * BOARD_SQUARE) * stretch * size,
            depth: (PAGE_WIDTH + BOARD_OVERHANG) * size,
            binding: if self.design.zine { 2 } else { self.design.binding },
            top,
            rtl: self.design.rtl,
        }
    }

    fn new(design: Design, params: Params, reduced: bool) -> Self {
        let book = Stage::make_book(&design, design.page, params, reduced);
        Self {
            book,
            design,
            model: Mat4::IDENTITY,
            rot: Mat4::IDENTITY,
            view: Mat4::IDENTITY,
            view_rot: Mat4::IDENTITY,
            turned: false,
            lit: 0.0,
            facing: Vec3::Z,
            mesh: None,
            content: false,
            layers: Vec::new(),
            cover: [-1; 2],
            material: COVER_MATERIAL,
        }
    }

    /// The layer a page id is drawn from (−1: none).
    fn layer(&self, id: f32) -> f32 {
        mesh::content_page(id).and_then(|p| self.layers.get(p)).map_or(-1.0, |l| *l as f32)
    }
}

/// The frame clock: how long a frame steps the stage by. While the stage moves, that is the time since
/// the frame before. A frame that comes after the stage said it had stopped (the host slept until an
/// input, an API call or a page's image woke it) steps by one frame at the pace the frames last came
/// at, never by the time it slept: nothing moves further because nobody was drawing.
#[derive(Clone, Copy, Debug)]
struct Clock {
    last: Option<f64>,
    /// The time between frames while they last ran (seconds, 1/60 at most).
    pace: f32,
    /// The stage had stopped at the last frame.
    idle: bool,
}

impl Clock {
    const fn new() -> Self {
        Self { last: None, pace: 1.0 / 60.0, idle: true }
    }

    /// The step for a frame at `t` seconds.
    fn tick(&mut self, t: f64) -> f32 {
        let dt = self.last.map_or(0.0, |l| (t - l).max(0.0)) as f32;
        self.last = Some(t);
        if self.idle {
            return dt.min(self.pace);
        }
        if dt > 0.0 {
            self.pace = dt.min(1.0 / 60.0);
        }
        dt
    }
}

/// The world mirrored in x.
const MIRROR: Mat4 = Mat4::from_cols(Vec4::NEG_X, Vec4::Y, Vec4::Z, Vec4::W);

/// A pose to blend: position, rotation, scale.
#[derive(Clone, Copy)]
struct Pose {
    pos: Vec3,
    rot: Quat,
    scale: f32,
}

/// How much smaller (a factor of 1 at most, about its frame's origin) what reaches `points`, in a
/// frame drawn through `m`, must be for all of them to fall inside the view, a fiftieth of it in from
/// each edge.
fn fit_view(m: Mat4, points: &[Vec3]) -> f32 {
    const EDGE: f32 = 0.96;
    let c = m.project_point3(Vec3::ZERO);
    let mut k = 1.0f32;
    for p in points {
        let p = m.project_point3(*p);
        for (p, c) in [(p.x, c.x), (p.y, c.y)] {
            if p.abs() > EDGE {
                k = k.min((EDGE * p.signum() - c) / (p - c));
            }
        }
    }
    k.max(0.2)
}

impl Pose {
    fn mix(self, b: Self, t: f32) -> Self {
        Self { pos: self.pos.lerp(b.pos, t), rot: self.rot.slerp(b.rot, t), scale: self.scale + (b.scale - self.scale) * t }
    }
}

pub struct Stage {
    slots: Vec<Slot>,
    /// The book in hand.
    active: usize,
    /// The shelf's row, if this stage is one (otherwise a single book), and its books' places.
    row: Option<Box<dyn parts::Shelf>>,
    scene: books3d_sim::scenes::Frame,
    renderer: Renderer,
    /// The canvas in CSS pixels.
    css: Vec2,
    aspect: f32,
    view_proj: Mat4,
    /// What the GPU draws with: `view_proj`, or for a right-to-left book in hand its read-mode pan mirrored.
    draw_proj: Mat4,
    /// The pointer over the canvas (CSS pixels), if any, and its last position for the lights.
    pointer: Option<Vec2>,
    light_pointer: Vec2,
    /// The open book's lean back, and the mouse's height over the canvas it follows (−1…1, up; kept
    /// when it leaves, untouched by fingers), and whether the press now is a finger's.
    lean: f32,
    lean_y: f32,
    touch_press: bool,
    spot_pos: Vec3,
    spot_target: Vec3,
    press: Option<Press>,
    /// The closed book in hand, turned in the hand (once its part of the engine is loaded).
    spin: Option<Box<dyn parts::Hand>>,
    /// An accordion's strip pulled out of its boards, its handling (the `strip` part's).
    strip: Option<Box<dyn strip::Strip>>,
    /// Reading on a phone: read mode's handling (while it is on), its view, one page at a time,
    /// panned and zoomed by touch; the fingers down, and whether one of them has been handed to the
    /// page as a drag.
    reader: Option<&'static dyn read::Reader>,
    read: Option<ReadView>,
    touches: Vec<read::ReadTouch>,
    read_drag: Option<u32>,
    /// The page-fitting zoom and the spread's centre on screen (NDC x), as last measured.
    read_fit: f32,
    read_centre: f32,
    /// The open spread's middle up the screen without the zoom (clip space), for a top-bound book: read
    /// mode centres it, as it centres a spread's across (0 for any other book).
    read_cross: f32,
    /// Whether a click, Enter or `set_open` opens the closed book (`set_openable`).
    openable: bool,
    /// A click on the closed book (the one in hand) since the host last asked (`take_click`).
    clicked: bool,
    clock: Clock,
    time: f64,
    reduced_motion: bool,
    lights_moving: bool,
    /// The books at rest changed: their meshes go up again.
    fixed_dirty: bool,
    /// The books drawn, in the shelf's order (`in_view`).
    drawn: Vec<usize>,
    fixed_draws: Vec<gpu::Draw>,
}

/// Loads the parts of the engine that draw these designs (`Design::needs`).
async fn load_drawn(designs: &[Design]) -> Result<(), LoadError> {
    for part in Part::DRAWN {
        if designs.iter().any(|d| d.needs(part)) {
            load(part).await?;
        }
    }
    Ok(())
}

impl Stage {
    /// One book on its own. Loads the parts of the engine its design needs first (`Design::needs`: a
    /// zine's rules, another binding's parts, its details…): fails only when one couldn't be downloaded.
    pub async fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, design: Design, params: Params) -> Result<Self, LoadError> {
        load_drawn(std::slice::from_ref(&design)).await?;
        if !design.open {
            load(Part::Spin).await?;
        }
        let slots = vec![Slot::new(design, params, false)];
        Ok(Self::with(device, queue, format, slots, None, 0))
    }

    /// A shelf of books standing spine-out in a row, `selected` turned face-out in its place, or laid
    /// out in one of the row's scenes (`scene`: `Part::Shelf` for the row, or one of `Part::SCENES`).
    /// Loads the shelf part of the engine first, the scene's, and the parts its books' designs need.
    pub async fn new_shelf(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        designs: Vec<Design>,
        params: Params,
        selected: usize,
        scene: Part,
    ) -> Result<Self, LoadError> {
        for part in [Part::Shelf, scene] {
            load(part).await?;
        }
        load_drawn(&designs).await?;
        let n = designs.len().max(1);
        let selected = selected.min(n - 1);
        let mut designs = designs;
        if designs.is_empty() {
            designs.push(Design::default());
        }
        let slots: Vec<Slot> = designs.into_iter().map(|d| Slot::new(Design { open: false, clasp_open: 0.0, ..d }, params, false)).collect();
        // Packed by their spines' widths; a scene lays them out by their whole size.
        let dims: Vec<_> = slots.iter().map(Slot::dims).collect();
        let (widths, faces) = (dims.iter().map(|d| d.width).collect(), dims.iter().map(|d| d.face).collect());
        let row = parts::shelf().map(|k| (k.new)(scene, widths, faces, dims, selected));
        Ok(Self::with(device, queue, format, slots, row, selected))
    }

    fn with(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        slots: Vec<Slot>,
        row: Option<Box<dyn parts::Shelf>>,
        active: usize,
    ) -> Self {
        let renderer = Renderer::new(device, queue, format, SHADOW_MAP);
        let p = if slots[active].design.dark { &BROWSE_DARK } else { &BROWSE };
        let spot_pos = p.spot_base + Vec3::new(0.0, 0.0, 10.0 - p.spot_base.z);
        let mut s = Self {
            slots,
            active,
            row,
            scene: books3d_sim::scenes::Frame::new(EYE),
            renderer,
            css: Vec2::new(1.0, 1.0),
            aspect: 1.0,
            view_proj: Mat4::IDENTITY,
            draw_proj: Mat4::IDENTITY,
            pointer: None,
            light_pointer: Vec2::ZERO,
            lean: OPEN_LEAN,
            lean_y: 0.0,
            touch_press: false,
            spot_pos,
            spot_target: Vec3::new(0.0, 0.0, -50.0),
            press: None,
            spin: parts::hand().map(|new_hand| new_hand()),
            strip: None,
            reader: None,
            read: None,
            touches: Vec::new(),
            read_drag: None,
            read_fit: 1.0,
            read_centre: 0.0,
            read_cross: 0.0,
            openable: true,
            clicked: false,
            clock: Clock::new(),
            time: 0.0,
            reduced_motion: false,
            lights_moving: false,
            fixed_dirty: true,
            drawn: Vec::new(),
            fixed_draws: Vec::new(),
        };
        s.place();
        s
    }

    /// A book for `design`, open at `page` (or closed), landing there at once. A zine is a book until
    /// its rules are loaded (`Part::Binding`).
    fn make_book(design: &Design, page: usize, params: Params, reduced: bool) -> Book {
        let mut book = Book::new(design.leaves, page.min(design.leaves - 1), design.thickness / books3d_sim::MODEL_THICKNESS / design.size, params);
        book.set_zine(if design.zine { parts::zine() } else { None });
        match design.binding {
            PAPERBACK => book.set_binding(books3d_sim::Binding::Paperback),
            SPIRAL | SPIRAL_BOARDS => {
                book.set_binding(books3d_sim::Binding::Spiral);
                book.set_bound(parts::spiral());
            }
            BOARD_BOOK => {
                book.set_binding(books3d_sim::Binding::Board);
                book.set_bound(parts::boards());
            }
            STAB => book.set_binding(books3d_sim::Binding::Stab),
            // A scroll turns as a paperback's leaves do, none of them drawn.
            SCROLL => book.set_binding(books3d_sim::Binding::Paperback),
            CASE if design.more[5] > 0.5 => book.set_bound(parts::limp(design.more[6] > 0.5)),
            ACCORDION => {
                book.set_binding(books3d_sim::Binding::Accordion);
                book.set_bound(parts::accordion());
            }
            _ => {}
        }
        if design.more[65] > 0.5 {
            book.set_stock(books3d_sim::VELLUM);
        }
        if !design.open {
            book.set_instant(true);
            book.set_open(false);
        }
        book.set_instant(reduced);
        book
    }

    /// The closed book's hand to turn it in: there once the `spin` part is loaded (the page loads it
    /// when the book closes).
    fn hand(&mut self) -> Option<&mut (dyn parts::Hand + 'static)> {
        if self.spin.is_none() {
            self.spin = parts::hand().map(|new_hand| new_hand());
        }
        self.spin.as_deref_mut()
    }

    fn book(&self) -> &Book {
        &self.slots[self.active].book
    }

    fn book_mut(&mut self) -> &mut Book {
        &mut self.slots[self.active].book
    }

    /// The book in hand's design.
    pub fn design(&self) -> &Design {
        &self.slots[self.active].design
    }

    pub fn params(&self) -> Params {
        self.book().params
    }

    /// The page the book in hand is open at: how many leaves lie on the left.
    pub fn opened(&self) -> usize {
        self.book().split()
    }

    pub fn leaf_count(&self) -> usize {
        self.book().leaf_count()
    }

    /// Whether the book in hand is open (or opening).
    pub fn is_open(&self) -> bool {
        self.book().is_open()
    }

    /// Opens or closes the book in hand (a book that can't be opened stays shut).
    pub fn set_open(&mut self, open: bool) {
        self.press = None;
        let open = open && self.openable;
        // Shut, an accordion's strip folds back in with it.
        if !open {
            let d = &mut self.slots[self.active].design;
            (d.strip[2], d.strip[3]) = (0.0, 0.0);
        }
        self.book_mut().set_open(open);
    }

    /// Whether the book in hand can be opened: off, it only turns in the hand and is clicked (`take_click`).
    pub fn set_openable(&mut self, on: bool) {
        self.openable = on;
        if !on {
            self.set_open(false);
        }
    }

    /// Whether the closed book in hand was clicked since the last call.
    pub fn take_click(&mut self) -> bool {
        std::mem::take(&mut self.clicked)
    }

    /// The shelf's selection (the book in hand), and how many books it holds.
    pub fn selected(&self) -> usize {
        self.active
    }

    pub fn books(&self) -> usize {
        self.slots.len()
    }

    /// Book `i`'s content: whether it has pages of its own (each blank paper until its texture is up,
    /// instead of the placeholder art), where its cover art is in the cover store (`slot`: layer × 4 +
    /// slot, the spine as it is and the rest at a third; `layer`: a whole layer; −1: none, the board
    /// is its design colour), and its cover's material (`COVER_MATERIAL`'s layout; missing values
    /// keep theirs).
    pub fn set_content(&mut self, i: usize, content: bool, slot: i32, layer: i32, material: &[f32]) {
        if let Some(s) = self.slots.get_mut(i) {
            s.content = content;
            s.cover = [slot, layer];
            for (m, x) in s.material.iter_mut().zip(material) {
                *m = *x;
            }
            s.mesh = None;
            if !content {
                s.layers.clear();
            }
            self.fixed_dirty = true;
        }
    }

    /// Draws content page `page` (from 0: the first leaf's front after the endpaper) of book `i` from
    /// layer `layer` of the page store, from cell `c` of its atlas (`−2 − c`: a small copy, until the
    /// page's own image is up), or (−1) as blank paper.
    pub fn set_page_layer(&mut self, i: usize, page: usize, layer: i32) {
        let Some(s) = self.slots.get_mut(i) else { return };
        if page >= s.layers.len() {
            if layer == -1 {
                return;
            }
            s.layers.resize(page + 1, -1);
        }
        s.layers[page] = layer;
    }

    /// Makes a new page store (`cover` false: `layers` page faces of `width` × `height` with
    /// `levels` mips, sRGB) or cover store (cover art and masks, raw). Every book's pages (or covers) are
    /// unmapped: the host copies images into the new one (`store`) and maps them again.
    pub fn make_store(&mut self, device: &wgpu::Device, cover: bool, width: u32, height: u32, layers: u32, levels: u32, atlas: u32) {
        self.renderer.make_store(device, cover, width, height, layers, levels, atlas);
        for s in &mut self.slots {
            if cover {
                s.cover = [-1; 2];
            } else {
                s.layers.clear();
            }
        }
    }

    /// The page store, or the cover store, for the host to copy images into.
    pub fn store(&self, cover: bool) -> &wgpu::Texture {
        self.renderer.store(cover)
    }

    /// The content pages (from 0) of the book in hand drawn this frame: the live leaves' faces and
    /// the top and bottom faces of the blocks (and of leaves turning together).
    pub fn pages_drawn(&self) -> Vec<u32> {
        let book = self.book();
        let (leaves, zine) = (book.leaf_count(), book.paper_covers());
        let mut out = Vec::new();
        let mut add = |leaf: usize| {
            for front in [true, false] {
                if let Some(p) = mesh::content_page(mesh::page_id(leaf, leaves, front, zine)) {
                    out.push(p as u32);
                }
            }
        };
        // An accordion's strip out: the panels in view (and next to it), nearest its middle first.
        if self.design().strip[0] > 0.0 {
            return self.strip.as_ref().map_or_else(Vec::new, |k| k.pages(self));
        }
        if book.leaves_shown() {
            book.live().iter().filter(|l| l.visible()).for_each(|l| add(l.leaf));
        }
        for side in 0..3 {
            let b = book.block(side);
            if b.hi > b.lo {
                add(b.lo);
                add(b.hi - 1);
            }
        }
        out
    }

    /// Where the book in hand's reading index is heading (a turn or jump on its way), or where it is.
    pub fn heading(&self) -> usize {
        self.book().heading()
    }

    /// Book `i`'s spine, across over tall (for fitting a title along it).
    pub fn spine_aspect(&self, i: usize) -> f32 {
        self.slots.get(i).map_or(0.15, |s| mesh::spine_aspect(&s.book, s.design.details[6]))
    }

    /// Rebuilds the book in hand for a new design, at the page it was at when that page still
    /// exists, open or closed as it was unless the design's `open` changed.
    pub fn set_design(&mut self, design: Design) {
        let slot = &self.slots[self.active];
        let params = slot.book.params;
        let same = design.leaves == slot.design.leaves && design.page == slot.design.page;
        let page = if same { slot.book.split() } else { design.page };
        let mut d = design.clone();
        if design.open == slot.design.open {
            d.open = slot.book.is_open();
        }
        let book = Self::make_book(&d, page, params, self.reduced_motion);
        let slot = &mut self.slots[self.active];
        slot.book = book;
        // Its clasps stay as they are, and an accordion's strip (another binding's folds back in).
        let strip = if design.binding == ACCORDION { slot.design.strip } else { [0.0; 6] };
        slot.design = Design { clasp_open: slot.design.clasp_open, strip, ..design };
        slot.mesh = None;
        self.fixed_dirty = true;
        self.place();
    }

    pub fn set_params(&mut self, params: Params) {
        for s in &mut self.slots {
            s.book.params = params;
        }
    }

    /// Makes the MSAA colour and depth targets transient (`TRANSIENT_ATTACHMENT`), from the next ones
    /// made: only where the browser has that usage.
    pub fn set_transient(&mut self, on: bool) {
        self.renderer.transient = on;
    }

    /// Whether a page with gold is up in the page store: its gold is drawn over the pages (a second
    /// pass over them) until the store is made again.
    pub fn set_gilt(&mut self, on: bool) {
        self.renderer.gilt = on;
    }

    /// With reduced motion, turns land at once instead of swinging over.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
        for s in &mut self.slots {
            s.book.set_instant(on);
        }
    }

    /// Read mode (for phones): open, the book is zoomed to one page at a time, panned and pinched
    /// by touch; a held or edge-swiping finger turns pages. It stays off until its part of the
    /// engine is loaded (`Part::Read`).
    pub fn set_read_mode(&mut self, on: bool) {
        self.reader = if on { parts::reader() } else { None };
        if self.reader.is_none() {
            self.read = None;
            self.touches.clear();
            self.book_mut().set_read_side(None);
        }
    }

    /// The canvas's size in CSS pixels (pointer positions are in these).
    pub fn resize(&mut self, css_width: f32, css_height: f32) {
        self.css = Vec2::new(css_width.max(1.0), css_height.max(1.0));
        self.aspect = self.css.x / self.css.y;
        // The view where the row stands: half its width, its middle, and pixels a world unit.
        let high = 2.0 * (0.5 * FOV_Y).tan() * (EYE.z - books3d_sim::ROW_Z);
        let (aspect, px) = (self.aspect, self.css.y / high);
        if let Some(row) = &mut self.row {
            row.view(0.5 * high * aspect, 0.5 * high, EYE.x, px);
        }
        self.place();
    }

    /// Picks book `i` from the shelf (it turns face-out as the row glides to it). Only while the one
    /// in hand is closed. Returns whether the selection changed.
    pub fn select(&mut self, i: usize) -> bool {
        let now = self.time * 1000.0;
        if !self.can_browse() {
            return false;
        }
        let Some(row) = &mut self.row else { return false };
        row.select(i, now) && self.sync_selection()
    }

    /// Steps the shelf's selection by one book either way: steps queue (three at most) and are taken
    /// from the next frame, one per 150 ms; a key's auto-repeat (`repeat`) only queues when none are
    /// waiting. Returns whether the step was taken in.
    pub fn step(&mut self, dir: i32, repeat: bool) -> bool {
        if !self.can_browse() {
            return false;
        }
        self.row.as_mut().is_some_and(|row| row.step(dir, repeat))
    }

    /// A wheel's travel over the shelf (CSS pixels): a sideways gesture moves the row along it. Returns
    /// whether the shelf took it.
    pub fn wheel(&mut self, dx: f32, dy: f32, t: f64) -> bool {
        // An accordion's strip pulled out zooms (and pans) instead.
        if self.strip_out() {
            return self.strip_act(strip::Act::Wheel(dx, dy));
        }
        if !self.can_browse() {
            return false;
        }
        let Some(row) = &mut self.row else { return false };
        let took = row.wheel(dx, dy, t * 1000.0);
        self.sync_selection();
        took
    }

    /// The shelf moves only while the book in hand is shut.
    fn can_browse(&self) -> bool {
        !self.book().is_open() && self.book().cover_progress() <= 0.0
    }

    /// The book in hand follows the shelf's selection.
    fn sync_selection(&mut self) -> bool {
        let Some(row) = &self.row else { return false };
        let next = row.selected();
        if next == self.active {
            return false;
        }
        let old = self.active;
        self.slots[old].book.set_peek(false);
        self.slots[old].book.set_flaps(0.0, 0.0);
        self.slots[old].mesh = None;
        self.active = next;
        self.fixed_dirty = true;
        true
    }

    /// The camera, and each book's frame in the world. The book in hand blends from where it stands
    /// (in the row, or on its own closed) into the open pose as its boards swing, its page frame
    /// turning about the spine as reading goes on; the row stays where it is behind it.
    fn place(&mut self) {
        // The shelf's scene places its books (and may move the camera).
        if let Some(row) = &mut self.row {
            row.stage(&mut self.scene);
        }
        let proj = glam::camera::rh::proj::directx::perspective(FOV_Y, self.aspect, 1.0, 1000.0);
        let view = self.scene.view * glam::camera::rh::view::look_at_mat4(EYE, PIVOT, Vec3::Y);
        let zoom = self.read_zoom();
        let (base, reading) = (proj * view, self.read.is_some());
        self.view_proj = zoom * base;
        // A right-to-left book in hand is drawn as the screen's mirror of the left-to-right one the
        // physics and the pointer see: read mode's pan is mirrored with it.
        // A top-bound one is drawn turned a quarter clockwise about the view's middle: its pan goes
        // down the screen (by as many pixels as across), as the physics' spread is turned.
        let d = &self.slots[self.active].design;
        let pan = zoom.w_axis;
        self.draw_proj = if d.rtl {
            Mat4::from_cols(zoom.x_axis, zoom.y_axis, zoom.z_axis, pan * Vec4::new(-1.0, 1.0, 1.0, 1.0)) * proj * view
        } else if d.details[8] > 0.5 {
            Mat4::from_cols(zoom.x_axis, zoom.y_axis, zoom.z_axis, Vec4::new(pan.y / self.aspect, -pan.x * self.aspect, 0.0, 1.0)) * proj * view
        } else {
            self.view_proj
        };
        let near = Vec3::new(0.0, CENTRE_Y, BOOK_Z + CLOSED_NEAR);
        let open = Pose { pos: OPEN_POS, rot: Quat::from_rotation_x(-self.lean), scale: MODEL_SCALE * OPEN_ZOOM };
        let t_active = self.book().cover_progress();
        let (active, spin) = (self.active, self.spin.as_ref().map_or((0.0, 0.0), |h| h.turn()));
        // A top-bound book open is turned a quarter round: it is made smaller to fit the view's height.
        let top_fit = (1.125 / self.aspect).min(1.0);
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let t = if i == active { t_active } else { 0.0 };
            let top = slot.design.details[8] > 0.5;
            // A book of another shape: on the shelf at its own size, standing on the row's seat; on its
            // own and open, fitted to the reference's page in width or height. Its pages are the
            // reference's stretched up the page (`Design::stretch`).
            let fit = (slot.design.size * slot.design.size).min(1.0);
            let mut drop = 0.5 * MODEL_SCALE * (PAGE_HEIGHT + 2.0 * BOARD_SQUARE) * (1.0 - slot.design.stretch * slot.design.size);
            // Turned face-out, a top-bound book stands on its board's long edge.
            if let (true, Some(b)) = (top, self.scene.placed.get(i)) {
                drop +=
                    b.turn * 0.5 * MODEL_SCALE * ((PAGE_HEIGHT + 2.0 * BOARD_SQUARE) * slot.design.stretch - (PAGE_WIDTH + BOARD_OVERHANG)) * slot.design.size;
            }
            let clasp_turn = if slot.design.clasped() { CLASP_TURN * books3d_sim::smoothstep(0.0, 0.35, slot.design.clasp_open) } else { 0.0 };
            // Its spine flush with the others' along the front of the row: a deeper book stands back.
            let recess = 0.5 * MODEL_SCALE * (PAGE_WIDTH + BOARD_OVERHANG - SPINE_BULGE) * (slot.design.size - 1.0);
            // On the shelf: where its scene puts it (`parts::Shelf::pose`); right to left, mirrored
            // across its own frame's plane through its middle (the row's: x = its middle).
            let scene = self.scene.placed.get(i).zip(self.row.as_ref());
            let (closed, mirror) = match scene {
                Some((b, row)) => {
                    let (pos, rot) = row.pose(b, &self.scene, drop, recess, slot.design.rtl);
                    (Pose { pos, rot, scale: MODEL_SCALE * slot.design.size }, t)
                }
                // On its own: the presentation tilt with the hand's turn, nearer the camera and smaller,
                // so it looks the same size with a stronger perspective.
                None => (
                    Pose {
                        pos: near,
                        rot: Quat::from_rotation_z(CLOSED_LEAN)
                            * Quat::from_rotation_x(CLOSED_PITCH + spin.0)
                            * Quat::from_rotation_y(CLOSED_TURN + spin.1 - clasp_turn),
                        scale: MODEL_SCALE * (EYE.z - near.z) / (EYE.z - BOOK_Z) * fit,
                    },
                    1.0,
                ),
            };
            // Right to left: mirrored across a plane sliding from its place to the eye as it comes into
            // hand. Top-bound: turned on the screen's axis in hand, about its own middle while it stands
            // face-out in the row (not while it stands spine-out).
            slot.turned = top;
            slot.lit = 0.0;
            (slot.view, slot.view_rot) = if let Some(turn) = parts::turn().filter(|_| top) {
                let share = self.scene.placed.get(i).map_or(1.0, |b| b.turn + (1.0 - b.turn) * t);
                // In hand its lights turn with it (see `globals`); in the row it is lit as its
                // neighbours are, and they turn as its boards swing (they used to turn all at once
                // the frame it began to open or to shut, which showed as a step in its cover's light).
                slot.lit = -0.5 * PI * share * if self.row.is_some() { books3d_sim::smoothstep01(t) } else { 1.0 };
                turn(closed.pos.lerp(Vec3::new(EYE.x, EYE.y, 0.0), mirror), share)
            } else if slot.design.rtl {
                (Mat4::from_translation(Vec3::X * 2.0 * (closed.pos.x + (EYE.x - closed.pos.x) * mirror)) * MIRROR, MIRROR)
            } else {
                (Mat4::IDENTITY, Mat4::IDENTITY)
            };
            let mut open_scale = if top { open.scale * fit * top_fit } else { open.scale * fit };
            let mut closed = closed;
            // The book in hand is made smaller where the view is too small for what rests in it (a
            // narrow window, a short one), shut and open. A leaf on its way over may pass the view's
            // edge: fitting that too made the open book three quarters of its size. Read mode frames
            // its own page.
            if i == active && !reading {
                let frame = |p: &Pose| {
                    base * slot.view
                        * Mat4::from_translation(p.pos)
                        * Mat4::from_quat(p.rot)
                        * Mat4::from_scale(Vec3::new(p.scale, p.scale * slot.design.stretch, p.scale))
                };
                let (w, h) = (PAGE_WIDTH + BOARD_OVERHANG, 0.5 * PAGE_HEIGHT + BOARD_SQUARE);
                // (Shut, it turns in the hand about its middle: inside the round its diagonal sweeps.)
                let r = (0.5 * w).hypot(slot.book.stack_half() + BOARD);
                let corners = |x: f32, z: f32| [Vec3::new(x, h, z), Vec3::new(x, -h, z), Vec3::new(-x, h, z), Vec3::new(-x, -h, z)];
                let (m, d) = (frame(&closed), r * std::f32::consts::FRAC_1_SQRT_2);
                let k = [(r, 0.0), (0.0, r), (0.0, -r), (d, d), (d, -d)].iter().fold(1.0f32, |k, (x, z)| k.min(fit_view(m, &corners(*x, *z))));
                closed.scale *= k;
                let open = Pose { scale: open_scale, ..open };
                // (And where its stacks lie: a pad's turned-over side stands off the other.)
                let yaw = Mat4::from_rotation_y(-slot.book.frame_yaw());
                let mut stacks = Vec::with_capacity(32);
                for b in (0..2).map(|side| slot.book.block(side)).filter(|b| b.hi > b.lo) {
                    for n in [b.layers[0][BLOCK_NODES - 1], b.layers[2][BLOCK_NODES - 1], b.layers[0][0], b.layers[2][0]] {
                        stacks.extend([h, -h].map(|y| yaw.transform_point3(Vec3::new(n.x, y, n.y))));
                    }
                }
                let m = frame(&open);
                open_scale *= fit_view(m, &corners(w, 0.0)).min(fit_view(m, &stacks));
            }
            let pose = closed.mix(Pose { scale: open_scale, ..open }, t);
            // Closed, a book turns about its middle; open, about the spine.
            let centre = Vec3::new(-0.5 * (PAGE_WIDTH + BOARD_OVERHANG - SPINE_BULGE) * (1.0 - t), 0.0, 0.0);
            let yaw = Mat4::from_rotation_y(-slot.book.frame_yaw());
            slot.model = Mat4::from_translation(pose.pos)
                * Mat4::from_quat(pose.rot)
                * Mat4::from_scale(Vec3::new(pose.scale, pose.scale * slot.design.stretch, pose.scale))
                * Mat4::from_translation(centre)
                * yaw;
            slot.rot = Mat4::from_quat(pose.rot) * yaw;
            slot.facing = pose.rot * Vec3::Z;
        }
    }

    /// Read mode's zoom and pan, after the projection: the spread's centre to the middle of the
    /// screen, zoomed to fit a page, panned; blended in as the book opens.
    fn read_zoom(&self) -> Mat4 {
        let Some(r) = &self.read else { return Mat4::IDENTITY };
        // (An accordion's strip pulled out is seen whole.)
        let w = books3d_sim::smoothstep(0.0, 0.7, self.book().cover_progress()) * (1.0 - books3d_sim::smoothstep01(self.design().strip[0]));
        let z = 1.0 + (self.read_fit * r.zoom() - 1.0) * w;
        let pan = r.pan() * 2.0 / self.css.x * w;
        let c = self.read_centre * w;
        Mat4::from_cols_array(&[z, 0.0, 0.0, 0.0, 0.0, z, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, pan - c * z, -self.read_cross * w * z, 0.0, 1.0])
    }

    /// The open spread on screen without read mode's zoom (CSS pixels): its left and right fore-edges
    /// and its spine across, `lift` above the boards, and its middle down.
    fn spread_on_screen(&mut self, lift: f32) -> (f32, f32, f32, f32) {
        let keep = self.view_proj;
        let proj = glam::camera::rh::proj::directx::perspective(FOV_Y, self.aspect, 1.0, 1000.0);
        self.view_proj = proj * glam::camera::rh::view::look_at_mat4(EYE, PIVOT, Vec3::Y);
        let le = self.book().cover(0).inner[COVER_NODES - 1];
        let re = self.book().cover(1).inner[COVER_NODES - 1];
        let l = self.screen(Vec3::new(le.x, 0.0, le.y + lift)).x;
        let r = self.screen(Vec3::new(re.x, 0.0, re.y + lift)).x;
        let spine = self.screen(Vec3::Z * lift).x;
        // Up the screen: the spine's head and foot.
        let h = 0.5 * PAGE_HEIGHT + BOARD_SQUARE;
        let mid = 0.5 * (self.screen(Vec3::Y * h).y + self.screen(-Vec3::Y * h).y);
        self.view_proj = keep;
        (l, r, spine, mid)
    }

    /// The two open pages on screen without read mode's zoom (CSS pixels across): the left page's
    /// fore-edge and gutter and the right page's gutter and fore-edge, where the paper is (the page
    /// lying on each stack, or the stack's top while it turns; a side with no leaves left: its board).
    fn pages_on_screen(&mut self) -> [f32; 4] {
        let keep = self.view_proj;
        let proj = glam::camera::rh::proj::directx::perspective(FOV_Y, self.aspect, 1.0, 1000.0);
        self.view_proj = proj * glam::camera::rh::view::look_at_mat4(EYE, PIVOT, Vec3::Y);
        let ends = |s: &Self, side: usize| {
            let book = s.book();
            let (b, c) = (book.block(side), book.cover(side));
            // The page itself where it lies at rest on its stack, else the stack under the live leaves.
            let top = (book.split() + side).checked_sub(1).filter(|_| book.leaves_shown());
            let lying = if side == 0 { PI } else { 0.0 };
            if let Some(l) = book.live().iter().find(|l| Some(l.leaf) == top && l.visible() && (l.render_angle - lying).abs() < 0.2) {
                [l.nodes[0], l.nodes[NODES - 1]]
            } else if b.hi > b.lo {
                [b.layers[0][0], b.layers[0][BLOCK_NODES - 1]]
            } else {
                [c.inner[0], c.inner[COVER_NODES - 1]]
            }
        };
        let [lg, le] = ends(self, 0).map(|n| self.screen(Vec3::new(n.x, 0.0, n.y)).x);
        let [rg, re] = ends(self, 1).map(|n| self.screen(Vec3::new(n.x, 0.0, n.y)).x);
        self.view_proj = keep;
        [le, lg, rg, re]
    }

    /// A point in book `i`'s page frame on the canvas (CSS pixels).
    fn screen_of(&self, i: usize, p: Vec3) -> Vec2 {
        let c = self.view_proj * (self.slots[i].model * p.extend(1.0));
        let ndc = c.xy() / c.w;
        Vec2::new((ndc.x + 1.0) * 0.5 * self.css.x, (1.0 - ndc.y) * 0.5 * self.css.y)
    }

    fn screen(&self, p: Vec3) -> Vec2 {
        self.screen_of(self.active, p)
    }

    /// Points on a page of the open spread on the canvas (CSS pixels, x and y one after the other): the
    /// left page (the back of the leaf before the reading position) or the right (the front of the one
    /// at it), at `pts`, (x, y) fractions of its image from its top left. Empty when that page isn't a
    /// live leaf drawn now. Placed as the vertex shader places the leaf: its chain, the curl, its face.
    /// A right-to-left book's are its left-to-right frame's (as the pointer is): the host mirrors
    /// them, across the image and across the canvas.
    pub fn page_points(&self, left: bool, pts: &[f32]) -> Vec<f32> {
        let b = self.book();
        if !b.leaves_shown() || self.strip_out() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(pts.len());
        // A scroll's pages lie on its sheet, flat between the rollers.
        let sheet = parts::scroll().filter(|_| self.design().binding == SCROLL);
        let l = b.split().checked_sub(usize::from(left)).and_then(|n| b.live().iter().find(|l| l.leaf == n && l.visible()));
        if sheet.is_none() && l.is_none() {
            return Vec::new();
        }
        let face = if left { -1.0 } else { 1.0 };
        for p in pts.as_chunks::<2>().0 {
            let y = (0.5 - p[1]) * PAGE_HEIGHT;
            let q = match (sheet, l) {
                (Some(k), _) => match (k.point)(b, left, p[0], y) {
                    Some(q) => q,
                    None => return Vec::new(),
                },
                (None, Some(l)) => mesh::on_leaf(l, if left { 1.0 - p[0] } else { p[0] } * PAGE_WIDTH, y) + Vec3::Z * (books3d_sim::FACE_OFFSET * face),
                (None, None) => return Vec::new(),
            };
            let s = self.screen(q);
            // A top-bound book is drawn turned a quarter clockwise about the view's middle.
            let s = if self.slots[self.active].turned {
                let c = 0.5 * self.css;
                Vec2::new(c.x + c.y - s.y, c.y - c.x + s.x)
            } else {
                s
            };
            out.extend([s.x, s.y]);
        }
        out
    }

    /// Closed book `i`'s box in its page frame: corner k has x from bit 2, y from bit 1, z from bit 0.
    fn closed_box(&self, i: usize) -> [Vec3; 8] {
        let x = [-SPINE_BULGE - BOARD, PAGE_WIDTH + BOARD_OVERHANG];
        let y = 0.5 * PAGE_HEIGHT + BOARD_SQUARE;
        let z = self.slots[i].book.stack_half() + BOARD_GAP + BOARD;
        std::array::from_fn(|k| Vec3::new(x[(k >> 2) & 1], if (k & 2) == 0 { -y } else { y }, if (k & 1) == 0 { -z } else { z }))
    }

    /// The books to draw: all of a shelf of no more than a batch; of a longer one those the `shelf`
    /// part finds in the view or near it (`parts::books_in_view`), each by its closed box as it is drawn.
    fn in_view(&self) -> Vec<usize> {
        let n = self.slots.len();
        let drawn = |i: usize| {
            let slot = &self.slots[i];
            let m = self.draw_proj * slot.view * slot.model;
            self.closed_box(i).map(|p| m * p.extend(1.0))
        };
        match parts::shelf().filter(|_| n > gpu::MAX_BOOKS) {
            Some(kit) => (kit.in_view)(n, self.active, &self.drawn, &drawn),
            None => (0..n).collect(),
        }
    }

    /// Whether a point on the canvas is over closed book `i` (its box, on screen).
    fn over_closed(&self, i: usize, at: Vec2) -> bool {
        // Over the box if over any face.
        let c = self.closed_box(i).map(|p| self.screen_of(i, p));
        const FACES: [[usize; 4]; 6] = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];
        FACES.iter().any(|f| {
            let s: [f32; 4] = std::array::from_fn(|k| (c[f[(k + 1) % 4]] - c[f[k]]).perp_dot(at - c[f[k]]));
            s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
        })
    }

    /// The shelf's book under a point on the canvas, if any (the nearest where they overlap).
    fn row_book_at(&self, at: Vec2) -> Option<usize> {
        self.row.as_ref()?;
        self.drawn
            .iter()
            .copied()
            .filter(|i| self.scene.placed.get(*i).is_some_and(|p| p.pick) && self.over_closed(*i, at))
            .max_by(|a, b| self.slots[*a].model.w_axis.z.total_cmp(&self.slots[*b].model.w_axis.z))
    }

    /// Where a point on the canvas is over the open book: which half, and U, V on that page. With
    /// `clamp`, a point off the book is taken at the nearest point on it; otherwise it misses.
    fn hit(&self, at: Vec2, clamp: bool) -> Option<Hit> {
        let h = 0.5 * PAGE_HEIGHT;
        let le = self.book().cover(0).inner[COVER_NODES - 1];
        let re = self.book().cover(1).inner[COVER_NODES - 1];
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
        let edge = if clamp { None } else { self.edge_leaf(at, left) };
        Some(Hit { left, u, v: v.clamp(0.0, 1.0), edge })
    }

    /// The leaf under `at` on the fore-edge of the block on that side (or of a bunch gathered there),
    /// with a few pixels' grace outward: the edge is a thin band seen at a slant.
    fn edge_leaf(&self, at: Vec2, left: bool) -> Option<usize> {
        let h = 0.5 * PAGE_HEIGHT;
        let k = BLOCK_NODES - 1;
        let book = self.book();
        let chunk_side = book.chunk().is_some_and(|c| c.forward != left);
        for side in [2, usize::from(!left)] {
            let b = book.block(side);
            if b.hi <= b.lo || (side == 2 && !chunk_side) {
                continue;
            }
            let (top, bottom) = (b.layers[0][k], b.layers[2][k]);
            let a = self.screen(Vec3::new(top.x, h, top.y));
            let across = self.screen(Vec3::new(bottom.x, h, bottom.y)) - a;
            let down = self.screen(Vec3::new(top.x, -h, top.y)) - a;
            let det = across.perp_dot(down);
            if det.abs() < 1e-3 {
                continue;
            }
            let d = at - a;
            let (s, t) = (d.perp_dot(down) / det, across.perp_dot(d) / det);
            let grace = 6.0 / across.length().max(1.0);
            if (0.0..=1.0).contains(&t) && s >= -grace && s <= 1.0 + grace {
                let f = s.clamp(0.0, 1.0);
                let n = (b.hi - b.lo) as f32;
                let i = ((f * n) as usize).min(b.hi - b.lo - 1);
                // The surface toward the reading position is the left block's last leaf, or the first.
                return Some(if side == 0 { b.hi - 1 - i } else { b.lo + i });
            }
        }
        None
    }

    fn ndc(&self, at: Vec2) -> Vec2 {
        Vec2::new(at.x / self.css.x * 2.0 - 1.0, 1.0 - at.y / self.css.y * 2.0)
    }

    /// The thumb-index section whose tab (its notch) is under `at`, as its first leaf.
    fn tab_at(&self, at: Vec2) -> Option<usize> {
        let k = parts::thumbs()?;
        (k.pick)(self.book(), self.design(), &|p| self.screen(p), at)
    }

    /// Goes to the thumb-index section whose tab's label has character `ch` (1 to 26 for A to Z, 27 to
    /// 36 for 0 to 9), opening the book at it if it is shut. Returns whether there is one.
    pub fn go_to_tab(&mut self, ch: u8) -> bool {
        let Some(leaf) = parts::thumbs().and_then(|k| (k.keyed)(self.design(), self.book().leaf_count(), ch)) else {
            return false;
        };
        self.go_to(leaf);
        if !self.is_open() {
            self.set_open(true);
        }
        true
    }

    /// An accordion's strip pulled out flat (`true`: opening the book first if it is shut), shown as a
    /// frieze to zoom into and pan along, or folded back between its boards (turned back over first).
    /// Returns whether that changes anything.
    pub fn unfold(&mut self, out: bool) -> bool {
        self.strip_act(strip::Act::Unfold(out))
    }

    /// Turns the closed book on its own round `turns` whole times in the hand over `secs` (at once
    /// with reduced motion), landing facing forward, its boards flapping `flap` (0 to 1) as far as a
    /// fling's at that speed. Returns whether it turns (not on a shelf, nor open, nor before the
    /// `spin` part is in).
    pub fn spin(&mut self, turns: f32, secs: f32, flap: f32) -> bool {
        if self.row.is_some() || self.is_open() || self.book().cover_progress() > 0.0 {
            return false;
        }
        let secs = if self.reduced_motion { 0.0 } else { secs };
        self.hand().map(|h| h.spin(turns, secs, flap)).is_some()
    }

    /// Turns an accordion's strip, pulled out flat, over (its other face up), or back. Returns whether
    /// it turns.
    pub fn turn_over(&mut self) -> bool {
        self.strip_act(strip::Act::TurnOver)
    }

    /// Pans an accordion's strip, pulled out, by `panels` panels across the screen (to the right for
    /// more than 0) and zooms it by `zoom` (more than 1: in). Returns whether it was out to move.
    pub fn strip_view(&mut self, panels: f32, zoom: f32) -> bool {
        self.strip_act(strip::Act::View(panels, zoom))
    }

    /// An accordion's strip: how far it is pulled out and how far turned over (0 … 1), and whether
    /// each is on its way there (1) or back (0).
    pub fn strip(&self) -> [f32; 4] {
        let s = self.design().strip;
        [s[0], s[1], s[2], s[3]]
    }

    /// Asks the book in hand's strip (an accordion's, once the `strip` part is in; made the first
    /// time) to act: whether it did (or took the input).
    #[inline(never)]
    fn strip_act(&mut self, act: strip::Act) -> bool {
        if self.design().binding != ACCORDION || self.row.is_some() {
            return false;
        }
        let Some(mut k) = self.strip.take().or_else(|| parts::strip().map(|b| (b.new)())) else { return false };
        let r = k.act(self, act);
        self.strip = Some(k);
        r
    }

    /// Whether the book in hand's strip is out of its folds (pulled out, or on its way in or out).
    fn strip_out(&self) -> bool {
        let s = self.design().strip;
        s[0] > 0.0 || s[2] > 0.5
    }

    /// Whether the open book takes the pointer (the pages are out).
    fn reading(&self) -> bool {
        self.book().is_open() && self.book().leaves_shown()
    }

    /// A press at CSS pixel `(x, y)`, time `t` in seconds, by a finger if `touch`. Returns whether it
    /// took hold (hosts then capture the pointer). On a closed book on its own a press turns it in the
    /// hand and a click opens it; on a shelf a press drags the row, and a click on a spine picks that
    /// book while a click on the face-out one opens it.
    pub fn pointer_down(&mut self, x: f32, y: f32, t: f64, touch: bool) -> bool {
        self.pointer_down_id(x, y, t, touch, 0)
    }

    /// Where the pointer is for the book in hand: a right-to-left one is drawn as the screen's
    /// mirror of the book its physics turns, so the pointer is mirrored into that one's frame.
    fn in_hand(&self, p: Vec2) -> Vec2 {
        let slot = &self.slots[self.active];
        let x = if slot.design.rtl { self.css.x - p.x } else { p.x };
        // A top-bound book in hand is drawn turned a quarter clockwise about the view's middle: the
        // pointer is turned back into the frame its physics sees (not on the shelf's row).
        if slot.turned && (self.row.is_none() || self.is_open()) {
            let c = 0.5 * self.css;
            return Vec2::new(c.x - c.y + p.y, c.y + c.x - x);
        }
        Vec2::new(x, p.y)
    }

    /// A press, naming its pointer `id`: read mode follows two fingers at once.
    pub fn pointer_down_id(&mut self, x: f32, y: f32, t: f64, touch: bool, id: u32) -> bool {
        let raw = Vec2::new(x, y);
        let at = self.in_hand(raw);
        let (x, y) = (at.x, at.y);
        self.touch_press = touch;
        // An accordion's strip pulled out flat takes every press, read mode's too.
        if self.strip_out() && self.strip_act(strip::Act::Down(at, t, id)) {
            self.pointer = Some(raw);
            return true;
        }
        if let Some(r) = self.reader {
            if let Some(took) = r.down(self, at, t, touch, id) {
                return took;
            }
        }
        self.pointer = Some(raw);
        // A thumb index's tab, open or shut on its own.
        if self.reading() || (self.row.is_none() && !self.is_open() && self.book().cover_progress() <= 0.0) {
            if let Some(leaf) = self.tab_at(at) {
                self.press = Some(Press::Tab { at, t, leaf });
                return true;
            }
        }
        if !self.is_open() {
            if self.row.is_some() {
                if !self.can_browse() {
                    return false;
                }
                let over = self.row_book_at(raw);
                let focus = over == Some(self.active);
                if let Some(row) = &mut self.row {
                    row.press(raw.x, y, t * 1000.0, touch, focus);
                    row.hover(None);
                }
                self.press = Some(Press::Row { at: raw, t, max_move: 0.0, over });
                return true;
            }
            if self.book().cover_progress() <= 0.0 && self.over_closed(self.active, at) {
                self.press = Some(Press::Book { at, t, max_move: 0.0 });
                if let Some(h) = self.hand() {
                    h.press(x, y, t * 1000.0, touch);
                }
                self.book_mut().set_peek(false);
                return true;
            }
            return false;
        }
        // An accordion open at its last panel: the board past it pulls the strip out.
        if self.strip_act(strip::Act::Down(at, t, id)) {
            return true;
        }
        let hit = self.hit(at, false);
        self.book_mut().pointer_down(x, y, hit, t * 1000.0)
    }

    /// The pointer moved, at `t` seconds: drags the held leaf, turns the closed book or the shelf, or
    /// hovers.
    pub fn pointer_move(&mut self, x: f32, y: f32, t: f64) {
        self.pointer_move_id(x, y, t, 0);
    }

    /// The pointer `id` moved.
    pub fn pointer_move_id(&mut self, x: f32, y: f32, t: f64, id: u32) {
        let raw = Vec2::new(x, y);
        let at = self.in_hand(raw);
        let (x, y) = (at.x, at.y);
        if !self.touch_press {
            self.lean_y = self.ndc(at).y;
        }
        if let Some(r) = self.reader {
            if r.moved(self, at, t, id) {
                return;
            }
        }
        self.pointer = Some(raw);
        if self.strip_act(strip::Act::Moved(at, t, id)) {
            return;
        }
        // Dragged off a tab: the press it would have been, from where it started.
        if let Some(Press::Tab { at: a, t: t0, .. }) = self.press {
            if (at - a).length() < books3d_sim::DRAG_SLOP {
                return;
            }
            self.press = None;
            if self.is_open() {
                let hit = self.hit(a, false);
                self.book_mut().pointer_down(a.x, a.y, hit, t0 * 1000.0);
            } else {
                self.press = Some(Press::Book { at: a, t: t0, max_move: (at - a).length() });
                let touch = self.touch_press;
                if let Some(h) = self.hand() {
                    h.press(a.x, a.y, t0 * 1000.0, touch);
                }
                self.book_mut().set_peek(false);
            }
        }
        match &mut self.press {
            Some(Press::Book { at: a, max_move, .. }) => {
                *max_move = max_move.max((at - *a).length());
                if let Some(h) = &mut self.spin {
                    h.drag(x, y, t * 1000.0);
                }
                return;
            }
            Some(Press::Row { at: a, max_move, .. }) => {
                *max_move = max_move.max((raw - *a).length());
                if let Some(row) = &mut self.row {
                    row.drag(raw.x, y, t * 1000.0);
                }
                self.sync_selection();
                return;
            }
            Some(Press::Tab { .. }) | None => {}
        }
        if self.row.is_some() && !self.is_open() {
            // Over the shelf: the spine under the pointer comes forward; the books tilt after the mouse.
            let over = if self.can_browse() { self.row_book_at(raw) } else { None };
            let ndc = self.ndc(raw);
            let mouse = !self.touch_press;
            if let Some(row) = &mut self.row {
                row.hover(over);
                if mouse {
                    row.pointer(ndc.x, ndc.y);
                }
            }
            return;
        }
        if !self.reading() {
            let over = !self.is_open() && self.over_closed(self.active, at);
            self.book_mut().set_peek(over);
            self.book_mut().set_hover(None);
            return;
        }
        if self.book().is_held() {
            if let Some(hit) = self.hit(at, true) {
                let w = self.css.x;
                self.book_mut().pointer_move(x, y, hit, w, t * 1000.0);
            }
        } else {
            let ndc = self.ndc(at);
            let hit = self.hit(at, false);
            self.book_mut().set_hover(Some(Hover { ndc, hit }));
        }
    }

    /// The press ended (`cancel`: the pointer was lost).
    pub fn pointer_up(&mut self, t: f64, cancel: bool) {
        self.pointer_up_id(t, cancel, 0);
    }

    /// The pointer `id` lifted (`cancel`: it was lost).
    pub fn pointer_up_id(&mut self, t: f64, cancel: bool, id: u32) {
        self.touch_press = false;
        if self.strip_act(strip::Act::Up(t, cancel, id)) {
            return;
        }
        if let Some(r) = self.reader {
            if r.up(self, t, cancel, id) {
                return;
            }
        }
        match self.press.take() {
            Some(Press::Tab { leaf, .. }) => {
                if !cancel {
                    self.go_to(leaf);
                    if !self.is_open() {
                        self.clicked = true;
                        self.set_open(true);
                    }
                }
                return;
            }
            Some(Press::Book { t: t0, max_move, .. }) => {
                let spinning = self.spin.as_ref().is_some_and(|h| h.spinning());
                let click = !cancel && !spinning && max_move < books3d_sim::DRAG_SLOP && t - t0 < 0.5;
                if let Some(h) = &mut self.spin {
                    h.release(t * 1000.0);
                }
                if click {
                    self.clicked = true;
                    self.set_open(true);
                }
                return;
            }
            Some(Press::Row { t: t0, max_move, over, .. }) => {
                let dragged = self.row.as_ref().is_some_and(|r| r.dragged());
                if let Some(row) = &mut self.row {
                    row.release(t * 1000.0);
                }
                self.sync_selection();
                if !cancel && !dragged && max_move < books3d_sim::DRAG_SLOP && t - t0 < 0.5 {
                    match over {
                        Some(i) if i == self.active => {
                            self.clicked = true;
                            self.set_open(true);
                        }
                        Some(i) => _ = self.select(i),
                        None => {}
                    }
                }
                return;
            }
            None => {}
        }
        self.book_mut().pointer_up(t * 1000.0, cancel);
        if let Some(at) = self.pointer.map(|p| self.in_hand(p)) {
            if self.reading() {
                let ndc = self.ndc(at);
                let hit = self.hit(at, false);
                self.book_mut().set_hover(Some(Hover { ndc, hit }));
            }
        }
    }

    /// The pointer left the canvas.
    pub fn pointer_leave(&mut self) {
        self.pointer = None;
        if let Some(row) = &mut self.row {
            row.hover(None);
        }
        self.book_mut().set_hover(None);
        self.book_mut().set_peek(false);
    }

    /// Folds a spiral book in hand's left-hand side round behind it (`true`), or back. Returns whether it
    /// moves.
    pub fn fold(&mut self, folded: bool) -> bool {
        self.book_mut().set_folded(folded)
    }

    /// Turns a page of the book in hand: `dir` > 0 forward, < 0 back. Returns whether one turns.
    pub fn flip(&mut self, dir: i32) -> bool {
        self.book_mut().flip(dir)
    }

    /// Goes to reading index `page`: more than three leaves away, they turn over together. A
    /// closed book just moves its place. Returns whether the page changes.
    pub fn go_to(&mut self, page: usize) -> bool {
        self.book_mut().go_to(page)
    }

    /// Runs the stage to `t` (seconds). Returns whether the host should keep drawing frames.
    pub fn advance(&mut self, t: f64) -> bool {
        let dt = self.clock.tick(t);
        self.time = t;
        let now = t * 1000.0;
        let mut moving = false;
        let open = self.book().is_open();
        if let Some(row) = &mut self.row {
            moving |= row.update(dt, now, open);
        }
        self.sync_selection();
        // A scene's own gesture took the book out to open it.
        if std::mem::take(&mut self.scene.open) && !open {
            self.clicked = true;
            self.set_open(true);
        }
        // On a shelf the boards wait for the book to come forward out of the row.
        let lead = self.row.as_ref().map_or(1.0, |r| r.lead());
        // Clasps swing open before the boards may (1 s), and shut after them.
        let (clasped, book) = (self.design().clasped(), self.book());
        let goal = if book.is_open() || book.cover_progress() > 0.0 { 1.0 } else { 0.0 };
        let clasp = self.slots[self.active].design.clasp_open;
        let clasping = clasped && clasp != goal;
        if clasped {
            let step = if self.reduced_motion { 1.0 } else { dt / CLASP_TIME };
            self.slots[self.active].design.clasp_open = if goal > clasp { (clasp + step).min(1.0) } else { (clasp - step).max(0.0) };
        }
        self.book_mut().hold_open(lead < 1.0 || (clasped && clasp < 1.0));
        // An accordion's strip pulls out once the book is open, turns over once it is flat, and
        // folds back (turned back over first) before the book may shut.
        let stripping = self.strip_act(strip::Act::Advance(dt));
        // A closed book on its own turns in the hand and its boards flap; opening, it lets go. On the
        // shelf it stays in the row.
        let shelf = self.row.is_some();
        let spinning = if !shelf && self.book().cover_progress() <= 0.0 && !self.book().is_open() {
            let d = dt.min(0.1);
            self.hand().is_some_and(|h| h.step(d, 60.0 * d, now))
        } else {
            if self.book().cover_progress() >= 0.7 {
                if let Some(h) = &mut self.spin {
                    h.reset();
                }
            }
            false
        };
        // A clasped book's boards don't flap.
        let [front, back] = match &self.spin {
            Some(h) if !shelf && !self.book().is_open() && !self.design().clasped() => h.flaps(),
            _ => [0.0; 2],
        };
        // Read mode: a finger held still takes the page; the page in view pushes.
        let reading = match self.reader {
            Some(r) => r.advance(self, t, dt),
            None => false,
        };
        let book = self.book_mut();
        book.set_flaps(front, back);
        book.step(dt, now);
        let book_moving = book.moving();
        // The open book leans back, nodding with the mouse's height.
        let y = self.lean_y;
        let lean = if self.reader.is_some() { LEAN_READ } else { OPEN_LEAN - y * if y >= 0.0 { LEAN_UP } else { LEAN_DOWN } };
        self.lean += (lean - self.lean) * (1.0 - (-LEAN_EASE * dt.min(0.064)).exp());
        if (lean - self.lean).abs() < 1e-4 {
            self.lean = lean;
        }
        let leaning = self.lean != lean && self.book().cover_progress() > 0.0;
        self.place();
        self.ease_lights(dt.min(0.05));
        let moving = moving
            || book_moving
            || leaning
            || clasping
            || stripping
            || self.lights_moving
            || self.press.is_some()
            || spinning
            || reading
            || !self.touches.is_empty();
        self.clock.idle = !moving;
        moving
    }

    /// What a host's sound follows in the book in hand, after `advance`: the fastest visible leaf's
    /// turn (radians a second), how many times leaves have landed on a stack and how fast the last
    /// came, the leaves turning together (0: none) and how far over they are (0…1), and the boards'
    /// swing (0 closed … 1 open).
    pub fn cues(&self) -> [f32; 6] {
        let b = self.book();
        let speed = b.live().iter().filter(|l| l.visible()).fold(0.0f32, |m, l| m.max(l.omega.abs())) * 60.0;
        let (landings, landing) = b.landings();
        let (count, over) = b.chunk().map_or((0.0, 0.0), |c| (c.count() as f32, c.progress));
        [speed, landings as f32, landing, count, over, b.cover_progress()]
    }

    /// Seconds from `t` until the stage starts moving on its own while idle (a book left upside down
    /// rights itself after a pause), so a host can sleep until then.
    pub fn wakes_in(&self, t: f64) -> Option<f64> {
        self.spin.as_ref().and_then(|h| h.wakes_in(t * 1000.0))
    }

    /// The presets for this frame: browsing blended into look-inside as the boards swing.
    fn lights(&self) -> Lights {
        self.lights_at(self.book().cover_progress())
    }

    /// The presets with the boards `v` of the way open.
    fn lights_at(&self, v: f32) -> Lights {
        let (base, inside) = if self.design().dark { (&BROWSE_DARK, &LOOK_DARK) } else { (&BROWSE, &LOOK) };
        mix_lights(base, inside, if v > 0.001 { books3d_sim::smoothstep01(v) } else { 0.0 })
    }

    /// The pointer-following spot eases toward its goal once per 60 Hz frame (6%). Over the open book
    /// it reaches half as far, so its pool of light lands under the cursor as the reference's does on
    /// screen (the travel as traced would put it twice the cursor's distance out, off the pages).
    fn ease_lights(&mut self, dt: f32) {
        if let Some(at) = self.pointer {
            self.light_pointer = self.ndc(at).clamp(Vec2::splat(-1.0), Vec2::ONE);
        }
        let p = self.lights();
        let (px, py) = (self.light_pointer.x, self.light_pointer.y);
        let reach = 36.0 * (1.0 - 0.5 * books3d_sim::smoothstep01(self.book().cover_progress()));
        let r = reach * (px * 0.7 * PI).sin();
        let n = reach * (py * 0.6 * PI).sin();
        let goal = Vec3::new(p.spot_base.x + r, p.spot_base.y + n, 10.0);
        let k = 1.0 - (1.0 - 0.06f32).powf(60.0 * dt);
        self.spot_pos += (goal - self.spot_pos) * k;
        let tgoal = Vec3::new(0.3 * r, 0.3 * n, -50.0);
        self.spot_target += (tgoal - self.spot_target) * k;
        self.lights_moving = (goal - self.spot_pos).length() > 0.01 || (tgoal - self.spot_target).length() > 0.01;
    }

    fn globals(&self) -> gpu::Globals {
        let d = self.design();
        let p = self.lights();
        let o = if d.dark { 0.0 } else { 1.0 };
        let (lift, z_push, gain) = (0.7 * o, 4.0 * o, 1.0 + 0.1 * o);
        let (px, py) = (self.light_pointer.x, self.light_pointer.y);
        let key_pos = p.key_pos + Vec3::new(px * lift, py * lift, z_push);
        let key_dir = key_pos.normalize();
        let key_color = p.key * gain;
        let sun_dir = (p.sun_pos + Vec3::new(px * lift, py * lift, z_push)).normalize();
        let sun_color = p.sun * gain;
        // Paper's exposure. The browsing lights are set for a board's cloth: white paper under them is
        // a third brighter than under the look-inside lights and burns out, its print with it, so a
        // book opening or closing flashed white. Paper takes this frame's lights scaled so that a page
        // lying flat in the book, as the book stands this frame, is at its brightest (in the spot's
        // pool, with the lights' sheen) as bright as a page of the open book is under the look-inside
        // lights alone, all the way through the swing: 1 exactly with the book open, about three
        // quarters with it shut (where only a page a flapping or peeking board uncovers shows).
        let slot = &self.slots[self.active];
        let swing = slot.book.cover_progress();
        let exposure = if swing < 1.0 {
            let shift = Vec3::new(px * lift, py * lift, z_push);
            let (sin, cos) = self.lean.sin_cos();
            let open = Vec3::new(0.0, sin, cos);
            // (A closed book turned in the hand shows its last pages from behind: whichever way round
            // its pages take more light. The lights are only ever turned down.)
            let now = paper_light(&p, slot.facing, shift, gain).max(paper_light(&p, -slot.facing, shift, gain));
            // A tenth under that with the boards shut, coming up as they swing: a page in the spot's
            // pool is at white's edge at rest, and on its way there keeps its print.
            (paper_light(&self.lights_at(1.0), open, shift, gain) / now).min(1.0) * (0.9 + 0.1 * books3d_sim::smoothstep01(swing))
        } else {
            1.0
        };
        // Behind the shelf the wall stands further back, its shadow half as dark.
        let back = if self.row.is_some() { ROW_WALL_BACK } else { 0.0 };
        // The shadow camera looks along the key's direction at the wall's centre.
        let c = WALL_CENTER - Vec3::Z * back;
        let off = c - c.dot(key_dir) * key_dir;
        let eye = off + key_dir * (key_pos.length() + SHADOW_BACK);
        let light_view = glam::camera::rh::view::look_at_mat4(eye, off, Vec3::Y);
        let far = p.far + SHADOW_BACK;
        let light_proj = glam::camera::rh::proj::directx::orthographic(-p.half, p.half, -p.half, p.half, p.near, far);
        let range = far - p.near;
        // A top-bound book in hand is lit as the side-bound one it is drawn turned from (its paper
        // takes the same light, not the glare of a light it now faces), its shadow left where the
        // room's light casts it.
        let slot = &self.slots[self.active];
        let lit = glam::Mat3::from_rotation_z(slot.lit);
        let (key_dir, sun_dir) = (lit * key_dir, lit * sun_dir);
        let spot_dir = (self.spot_pos - self.spot_target).normalize();
        let spot_view = glam::camera::rh::view::look_at_mat4(self.spot_pos, self.spot_target, Vec3::Y);
        let spot_proj = glam::camera::rh::proj::directx::perspective(2.0 * p.spot_angle, 1.0, 1.0, 275.0);
        let hue = {
            let c = key_color + sun_color;
            let l = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
            if l > 1e-4 {
                c / l
            } else {
                Vec3::ONE
            }
        };
        let page_radius = p.radius * 0.6f32.max(0.25);
        // The wall's shadow fades and softens as the book in hand comes forward off its plane.
        let dist = books3d_sim::smoothstep(2.0, 36.0, self.slots[self.active].model.w_axis.z - BOOK_Z);
        let wall_radius = p.radius * (1.0 + 1.69 * (1.0 + 2.25 * dist) * 0.06).max(0.25);
        // (An accordion's strip pulled out, across the whole view, casts a lighter one.)
        let wall_alpha = 0.855
            * (1.0 - 0.5 * back / ROW_WALL_BACK)
            * (1.0 - 0.875 * dist)
            * (1.0 - 0.5 * self.book().cover_progress())
            * (1.0 - 0.75 * d.strip[0])
            * (1.0 - d.more[67].clamp(0.0, 1.0));
        gpu::Globals {
            view_proj: gpu::cols(self.draw_proj),
            light_view_proj: gpu::cols(light_proj * light_view),
            eye: gpu::v4(self.scene.eye, (self.time % 1000.0) as f32),
            // (w: the knee of paper's highlights; none in the dark theme, whose paper is as it was.)
            ambient: gpu::v4(p.ambient, if d.dark { 1.0 } else { PAPER_KNEE }),
            key_dir: gpu::v4(key_dir, 1.0),
            key_color: gpu::v4(key_color, 0.0),
            sun_dir: gpu::v4(sun_dir, 0.0),
            sun_color: gpu::v4(sun_color, 0.0),
            spot_pos: gpu::v4(self.spot_pos, 0.0),
            spot_dir: gpu::v4(spot_dir, p.spot_angle.cos()),
            spot_color: gpu::v4(p.spot, (p.spot_angle * (1.0 - 0.94)).cos()),
            // The reference's bias is in depth units over its own range: kept the same in world units.
            shadow: [p.bias * (p.far - p.near) / range, p.normal_bias, p.radius, SHADOW_MAP as f32],
            shadow2: [page_radius, wall_radius, wall_alpha, 1.0],
            tint_mid: [0.5, 0.452_857, 0.335, self.renderer.atlas[0]],
            // Deep shadow on paper: a warm grey as light as the reference's (which leans green).
            tint_dark: [0.31, 0.285, 0.255, self.renderer.atlas[1]],
            hue: gpu::v4(hue, if self.renderer.srgb_target() { 1.0 } else { 0.0 }),
            // (w: a scroll in hand takes paper's exposure as its sheet unrolls, from a sixth of the way
            // on: shut, its sheet between the rollers is lit as its rolls are, and is as it was.)
            page: [PAGE_WIDTH, PAGE_HEIGHT, -back, if d.binding == SCROLL { 1.0 + (exposure - 1.0) * books3d_sim::smoothstep(0.0, 0.15, swing) } else { 1.0 }],
            bounce: [0.6, 0.52, 0.69, 0.39],
            bounce2: [0.29, 1.87, 0.116 * self.params().grain, 0.0505],
            page_spec: [0.59, 0.63, 0.62, 12.5],
            misc: [0.39, 90.0, 140.0, exposure],
            spot_view_proj: gpu::cols(spot_proj * spot_view),
            // The spot casts a shadow in the dark theme only.
            spot_shadow: [-0.000_04, 0.0165, 3.2, if d.dark { 1.0 } else { 0.0 }],
        }
    }

    /// The live leaves' uniforms (book `gpu` in the frame's list).
    fn leaf_slots(&self, gpu_index: usize) -> Vec<gpu::LeafSlot> {
        let book = self.book();
        let split = book.split();
        let leaves = book.leaf_count();
        let mut out = Vec::with_capacity(book.live().len());
        // A scroll's sheet is drawn in their place.
        if !book.leaves_shown() || self.design().binding == SCROLL || self.design().strip[0] > 0.0 {
            return out;
        }
        // A thumb index's first notch through each leaf.
        let design = &self.slots[self.active].design;
        let cut = |leaf: usize| parts::thumbs().map_or(0.0, |t| (t.first)(design, leaves, leaf));
        // Vellum's cockle (its own pipelines draw it): a leaf's waves rise off the stack it lies on,
        // so a leaf under another lies flat; its waves come in over the first 0.15 rad the leaf above
        // it lifts off (on the right the one before it, on the left the one after; leaves turning
        // together at their chunk's angle) and go as one lands on it, and go as the boards close.
        let live = book.live();
        let angle = |i: usize| match (live.get(i), book.chunk()) {
            (Some(l), Some(c)) if c.contains(l.leaf) => PI * if c.forward { c.progress } else { 1.0 - c.progress },
            (l, _) => l.map_or(9.0, |l| l.render_angle),
        };
        for (i, l) in live.iter().enumerate().filter(|(_, l)| l.visible()) {
            let above = if angle(i) < FRAC_PI_2 { i.wrapping_sub(1) } else { i + 1 };
            let cockle = (3.0 * book.cover_progress()).min(clamp01((angle(above) - angle(i)).abs() / 0.15));
            let nodes: [[f32; 4]; NODES] = std::array::from_fn(|i| {
                let a = l.nodes[i.saturating_sub(1)];
                let b = l.nodes[(i + 1).min(NODES - 1)];
                let t = (b - a).normalize_or(Vec2::X);
                [l.nodes[i].x, l.nodes[i].y, t.x, t.y]
            });
            let d = mesh::leaf_units(l, split);
            let paper = book.paper_covers();
            let front = mesh::page_id(l.leaf, leaves, true, paper);
            let back = mesh::page_id(l.leaf, leaves, false, paper);
            let slot = &self.slots[self.active];
            let cu = l.curl_uniforms;
            out.push(gpu::LeafSlot {
                nodes,
                curl: [cu.amount, cu.power, cu.angle, cu.span],
                curl2: [cu.pivot_u, cu.pivot_v, cu.stretch, cu.lift_sign],
                // (The turn's progress, for the other side's print showing through: as far over as the
                // leaf shows, `LiveLeaf::shown`.)
                info: [front, back, l.shown(), d],
                info2: [if front < 0.0 { 0.0 } else { 1.0 }, if back < 0.0 { 0.0 } else { 1.0 }, gpu_index as f32, cut(l.leaf)],
                layers: [slot.layer(front), slot.layer(back), cockle, 0.0],
                pad: [[0.0; 4]; 10],
            });
        }
        out
    }

    /// Draws into `target` (a `width` × `height` view of the renderer's format).
    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, width: u32, height: u32) {
        if (self.css.x - width as f32).abs() > 0.5 && self.css == Vec2::ONE {
            self.resize(width as f32, height as f32);
        }
        // The books drawn: all of them, or of a long shelf those in the view.
        let drawn = self.in_view();
        if drawn != self.drawn {
            self.drawn = drawn;
            self.fixed_dirty = true;
        }
        // The book in hand's place among them.
        let hand = self.drawn.binary_search(&self.active).expect("the book in hand is drawn");
        let rgb = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        let books: Vec<gpu::BookData> = self
            .drawn
            .iter()
            .map(|i| &self.slots[*i])
            .map(|s| (s, s.design.details))
            .map(|(s, d)| gpu::BookData {
                model: gpu::cols(s.view * s.model),
                rot: gpu::cols(s.view_rot * s.rot),
                // w: the page edges' finish, and their colour (`Design::details`).
                paper: rgb(s.design.paper, d[0]),
                ink: rgb(s.design.ink, d[1]),
                cover: rgb(s.design.cover, d[2]),
                endpaper: rgb(s.design.endpaper, d[3]),
                // A zine's pages take their colour raw (z 1); a paperback's covers are coated card,
                // printed with the cover's foil, varnish and emboss (z −1).
                // w: a jacket over the case (its art is the jacket's; the case is plain cloth).
                look: [
                    1.0,
                    1.0,
                    if s.design.zine {
                        1.0
                    } else if s.design.binding == PAPERBACK {
                        -1.0
                    } else {
                        0.0
                    },
                    d[7],
                ],
                content: [s.cover[0] as f32, if s.content { 1.0 } else { 0.0 }, if s.design.rtl { 1.0 } else { -d[8] }, s.cover[1] as f32],
                mat: bytemuck::cast(s.material),
                more: {
                    let [n, r, stretch] = parts::thumbs().map_or([0.0; 3], |t| (t.uniform)(&s.design));
                    // Vellum shows through at least a little, and is drawn so (negative).
                    let through = if s.design.more[65] > 0.5 { -s.design.more[8].max(0.3) } else { s.design.more[8] };
                    [through, n, r, stretch]
                },
            })
            .collect();
        // The books at rest: their meshes, built once, go up only when the set changes.
        let mut fixed = None;
        let mut fixed_mesh = Vec::new();
        if self.fixed_dirty {
            self.fixed_dirty = false;
            self.fixed_draws.clear();
            for (k, i) in self.drawn.iter().copied().enumerate().filter(|(k, _)| *k != hand) {
                let slot = &mut self.slots[i];
                // Books at rest are shut: their pages are drawn without textures.
                let (mesh, counts) = slot.mesh.get_or_insert_with(|| {
                    let mut m = Vec::new();
                    let counts = mesh::book_mesh(&slot.book, &slot.design, &|_| -1.0, &mut m);
                    (m, counts)
                });
                mesh::append(&mut fixed_mesh, mesh, *counts, k, true, [slot.design.details[0] > 0.5, slot.design.more[9] > 0.5], &mut self.fixed_draws);
            }
            fixed = Some(fixed_mesh.as_slice());
        }
        // The book in hand, this frame.
        let mut own = Vec::with_capacity(8192);
        let slot = &self.slots[self.active];
        let counts = mesh::book_mesh(&slot.book, &slot.design, &|id| slot.layer(id), &mut own);
        let mut draws = self.fixed_draws.clone();
        let mut meshes = Vec::with_capacity(own.len());
        mesh::append(&mut meshes, &own, counts, hand, false, [slot.design.details[0] > 0.5, slot.design.more[9] > 0.5], &mut draws);
        let globals = self.globals();
        let leaves = self.leaf_slots(hand % gpu::MAX_BOOKS);

        let frame = gpu::Frame {
            globals,
            books: &books,
            batch: (hand / gpu::MAX_BOOKS) as u32,
            leaves: &leaves,
            fixed,
            meshes: &meshes,
            draws: &draws,
            shadow_size: SHADOW_MAP,
            rounded: if slot.design.rounded() { slot.design.stretch } else { 0.0 },
            through: slot.design.more[8] + slot.design.more[65] > 0.0 && slot.book.cover_progress() > 0.0,
            cut: slot.design.more[9] > 0.5,
            vellum: slot.design.more[65] > 0.5,
            wall: self.scene.wall,
        };
        // A scene draws its scenery with the books.
        self.renderer.render(device, queue, target, width, height, &frame, self.row.as_deref_mut());
    }
}

#[cfg(test)]
mod tests {
    use super::Clock;

    #[test]
    fn what_is_in_hand_is_made_to_fit_the_view() {
        use super::{fit_view, EYE, FOV_Y, PIVOT};
        use glam::{Mat4, Vec3};
        // A square the view's height and half as wide again, in a tall narrow view (a phone's) and a
        // short wide one: made smaller it lies inside, a fiftieth of the view from the nearest edge,
        // and what fits already is left as it is.
        for aspect in [0.46f32, 1.6, 1.8] {
            let proj = glam::camera::rh::proj::directx::perspective(FOV_Y, aspect, 1.0, 1000.0);
            let m = proj * glam::camera::rh::view::look_at_mat4(EYE, PIVOT, Vec3::Y) * Mat4::from_translation(PIVOT);
            let reach = (EYE - PIVOT).length() * (0.5 * FOV_Y).tan();
            let points = [Vec3::new(1.5 * reach, reach, 0.0), Vec3::new(-1.5 * reach, -reach, 0.0)];
            let k = fit_view(m, &points);
            assert!(k < 1.0, "aspect {aspect}: {k}");
            let most = points.iter().map(|p| m.project_point3(*p * k)).fold(0.0f32, |a, p| a.max(p.x.abs()).max(p.y.abs()));
            assert!((most - 0.96).abs() < 0.01, "aspect {aspect}: the furthest point at {most}");
            assert_eq!(fit_view(m, &points.map(|p| p * 0.3 * aspect.min(1.0))), 1.0);
        }
    }

    #[test]
    fn the_open_book_is_its_own_size_in_a_wide_view() {
        use super::{fit_view, BOARD_SQUARE, EYE, FOV_Y, MODEL_SCALE, OPEN_LEAN, OPEN_POS, OPEN_ZOOM, PIVOT};
        use books3d_sim::{BOARD_OVERHANG, PAGE_HEIGHT, PAGE_WIDTH};
        use glam::{Mat4, Quat, Vec3};
        // The default book's open spread, at its leans up and down: in a 16:10 view, a 16:9 one and
        // the Studio's (wider still) it is left at its own size; in a phone's it is made smaller.
        let (w, h) = (PAGE_WIDTH + BOARD_OVERHANG, 0.5 * PAGE_HEIGHT + BOARD_SQUARE);
        let spread = [Vec3::new(w, h, 0.0), Vec3::new(w, -h, 0.0), Vec3::new(-w, h, 0.0), Vec3::new(-w, -h, 0.0)];
        for lean in [OPEN_LEAN - 0.18, OPEN_LEAN, OPEN_LEAN + 0.22] {
            let fit = |aspect: f32| {
                let proj = glam::camera::rh::proj::directx::perspective(FOV_Y, aspect, 1.0, 1000.0);
                let pose =
                    Mat4::from_translation(OPEN_POS) * Mat4::from_quat(Quat::from_rotation_x(-lean)) * Mat4::from_scale(Vec3::splat(MODEL_SCALE * OPEN_ZOOM));
                fit_view(proj * glam::camera::rh::view::look_at_mat4(EYE, PIVOT, Vec3::Y) * pose, &spread)
            };
            for aspect in [1.6f32, 16.0 / 9.0, 1280.0 / 692.0] {
                assert_eq!(fit(aspect), 1.0, "aspect {aspect}, lean {lean}");
            }
            assert!(fit(390.0 / 736.0) < 0.6, "a phone's view, lean {lean}");
        }
    }

    #[test]
    fn a_frame_after_a_sleep_steps_by_one_frame() {
        // Frames at 60, 120 and 30 Hz while the stage moves step by the time between them; the first
        // frame after it stopped, however long after, steps by one frame at the pace they came at (a
        // sixtieth at most), and the frames after it by the clock again.
        for (hz, pace) in [(60.0, 1.0 / 60.0), (120.0, 1.0 / 120.0), (30.0, 1.0 / 60.0)] {
            let mut c = Clock::new();
            let mut t = 5.0;
            assert_eq!(c.tick(t), 0.0, "the first frame steps by nothing");
            c.idle = false;
            for _ in 0..10 {
                t += 1.0 / hz;
                let dt = c.tick(t);
                assert!((f64::from(dt) - 1.0 / hz).abs() < 1e-6, "{hz} Hz: {dt}");
            }
            for sleep in [0.05, 0.4, 2.5, 3600.0] {
                c.idle = true;
                t += sleep;
                let dt = c.tick(t);
                assert!((dt - pace).abs() < 1e-6, "{hz} Hz, asleep {sleep} s: stepped {dt}");
                c.idle = false;
                t += 1.0 / hz;
                let dt = c.tick(t);
                assert!((f64::from(dt) - 1.0 / hz).abs() < 1e-6, "{hz} Hz: {dt} after waking");
            }
            // Woken a moment after it stopped, the step is no longer than the time that passed.
            c.idle = true;
            t += 0.002;
            assert!(c.tick(t) <= 0.002 + 1e-6);
        }
    }
}
