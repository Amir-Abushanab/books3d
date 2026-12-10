//! Bindings whose leaves don't bend into a gutter: a spiral's, wire through holes punched along the
//! spine edge, the leaves turning rigidly about the coil (no gutter curve), leaving a gap round it,
//! and able to fold all the way back behind the book. A book holds them by reference
//! (`Book::set_bound`), so a host loads them only for a book that has them (the web build in its
//! `binding` part); `SPIRAL` is a spiral's, and `BOARDS` a board book's, whose card leaves turn rigidly
//! about the spine itself (no coil, no gap, no fold). The book poses itself as any book does, then hands its
//! leaves and blocks to `repose`, which lays them out rigidly.

use crate::curve::{clamp01, smoothstep01};
use crate::leaf::ease_pf;
use crate::{Blocks, Book};

use glam::Vec2;
use std::f32::consts::PI;

/// The rules of a binding whose leaves turn rigidly.
pub trait Bound: Sync {
    /// The coil's radius (the turning leaves' holes go round it) for a stack `half` thick either side
    /// of the frame's origin.
    fn radius(&self, half: f32) -> f32;
    /// Lays the book's live leaves, its blocks and leaves turning together out rigidly, after its own
    /// pose: the left block turned over (and folded round behind as far as it is), the right lying
    /// flat; shut, both following their boards' flaps.
    fn repose(&self, book: &mut Book);
    /// One frame of its own motion: the fold eases round (or back).
    fn step(&self, book: &mut Book, fdt: f32);
    /// Whether its left-hand side folds round behind the book.
    fn folds(&self) -> bool;
}

pub struct Spiral;

/// A spiral's rules.
pub static SPIRAL: Spiral = Spiral;

/// A spiral's coil clears the stack by this much either side, and the pages start this far inside
/// the wire (their holes).
const CLEAR: f32 = 0.3;
const HOLE: f32 = 0.35;
/// The fold eases at this share of the way a frame.
const FOLD_EASE: f32 = 0.12;

/// A rigid leaf (or a block's surface) round a coil of radius `r`: turned `a` (0 lying right … π
/// lying left … 2π folded round behind the right-hand stack), lying at stack level `c` (a book's
/// convention: on the right at `c`, on the left at `−c`), folded behind at `behind`, the coil's
/// middle at `mid`, into `out` from the spine edge to the fore-edge, `width` long.
/// The page frame's turn, `yaw`, is taken off the whole (about the frame's origin), laying it level in
/// the world.
fn rigid(r: f32, a: f32, yaw: f32, c: f32, behind: f32, mid: f32, width: f32, hole: f32, out: &mut [Vec2]) {
    // The leaf's level goes from its place on the right to its place on the left, then on round to
    // behind; half way over, its hole is at the top of the coil (folding, the bottom).
    let level = if a <= PI { c * (1.0 - 2.0 * smoothstep01(a / PI)) } else { -c + (behind + c) * smoothstep01((a - PI) / PI) };
    let at = Vec2::new(-r + r * a.cos(), level + mid * a.sin().abs() + r * a.sin());
    let d = Vec2::new(a.cos(), a.sin());
    let n = out.len().max(2) - 1;
    // Laid out level, then shifted to the stack's place (`-mid`) and turned back by the frame's turn
    // as one, so the leaves keep their spacing.
    let rot = Vec2::from_angle(-yaw);
    for (k, o) in out.iter_mut().enumerate() {
        *o = rot.rotate(at + d * (width * k as f32 / n as f32 - hole) - Vec2::new(0.0, mid));
    }
}

impl Bound for Spiral {
    fn radius(&self, half: f32) -> f32 {
        half + CLEAR
    }

    fn repose(&self, book: &mut Book) {
        repose(self.radius(book.stack_half()), HOLE, book);
    }

    fn step(&self, book: &mut Book, fdt: f32) {
        // Shut, it unfolds.
        if !book.look.opening() {
            book.folded = false;
        }
        let goal = if book.folded { 1.0 } else { 0.0 };
        book.fold = ease_pf(book.fold, goal, FOLD_EASE, fdt);
        if (book.fold - goal).abs() < 1e-3 {
            book.fold = goal;
        }
    }

    fn folds(&self) -> bool {
        true
    }
}

pub struct Boards;

/// A board book's rules.
pub static BOARDS: Boards = Boards;

impl Bound for Boards {
    fn radius(&self, _: f32) -> f32 {
        0.0
    }

    fn repose(&self, book: &mut Book) {
        repose(0.0, 0.0, book);
        // Card doesn't curl under the hand or in flight.
        for l in &mut book.leaves {
            l.curl_uniforms.amount = 0.0;
        }
    }

    fn step(&self, _: &mut Book, _: f32) {}

    fn folds(&self) -> bool {
        false
    }
}

pub struct Accordion;

/// An accordion's rules: its leaves (each two panels of the strip folded at the fore-edge, joined to
/// the next at the spine edge) turn flat about that fold, as a board book's card does, but they are
/// paper and curl under the hand and in flight; its covers are boards, rigid.
pub static ACCORDION: Accordion = Accordion;

impl Bound for Accordion {
    fn radius(&self, _: f32) -> f32 {
        0.0
    }

    fn repose(&self, book: &mut Book) {
        repose(0.0, 0.0, book);
        let last = book.leaf_count - 1;
        for l in &mut book.leaves {
            if l.leaf == 0 || l.leaf == last {
                l.curl_uniforms.amount = 0.0;
            }
        }
    }

    fn step(&self, _: &mut Book, _: f32) {}

    fn folds(&self) -> bool {
        false
    }
}

/// A board turned rigidly `a` about its root at `z` (no bending in its joint), then the page frame's
/// turn `yaw` taken off it, as the leaves have it.
fn board(z: f32, a: f32, yaw: f32, up: bool, len: f32) -> crate::Cover {
    let mut c = crate::Cover::hinged(z, 0.0, up, len);
    let root = Vec2::new(0.0, z);
    let (rot, back) = (Vec2::from_angle(a), Vec2::from_angle(-yaw));
    for p in c.inner.iter_mut().chain(c.outer.iter_mut()) {
        *p = back.rotate(root + rot.rotate(*p - root));
    }
    c
}

/// Lays a book's live leaves, blocks and leaves turning together out rigidly round a coil of radius
/// `r` (0: about the spine itself), the pages starting `hole` inside it.
fn repose(r: f32, hole: f32, book: &mut Book) {
    {
        let n = book.leaf_step();
        let split = book.split_f();
        let off = book.stack_offset();
        let count = book.leaf_count;
        let fold = book.fold;
        // Laid flat in the world: the page frame turns with the reading (a bending page curls back
        // against it; a rigid one is turned back by it).
        let yaw = book.frame_yaw();
        // Where the left-hand side lies folded behind the right-hand stack (leaf 0 nearest it).
        let back = (split - (count - 1) as f32) * n - 0.5 * n - 0.1 - split * n;
        let w = crate::PAGE_WIDTH;
        // The left-hand side folds over onto the right as the book shuts (the blocks below): the live
        // leaves fold with it, each by its own share of the way over. (They kept their angles: shutting,
        // the leaves lying left stayed there while their block and the cover folded over without them,
        // those lying right rose through the cover as it came down, and all went at once when the
        // leaves stopped being drawn; opening, they showed up lying open ahead of their block.)
        let over = smoothstep01(book.open);
        let halves = book.blocks_mode == Blocks::Halves;
        for l in &mut book.leaves {
            let pa = clamp01(l.render_angle / PI);
            let c = (split - l.leaf as f32) * n + l.cursor_lift_offset;
            // A leaf lying left folds round with the side.
            rigid(r, l.render_angle * over + fold * PI * pa.powi(8), yaw, c, back + c, -off, w, hole, &mut l.nodes);
        }
        let pivot = if halves { book.half_split() as f32 } else { split };
        let pivot_off = ((count as f32 - 1.0) * 0.5 - pivot) * n;
        let angles = if halves { [book.fans[0].yaw.abs(), -book.fans[1].yaw.abs()] } else { [PI * (smoothstep01(book.open) + fold), 0.0] };
        // (Shut, the halves are turned back by the frame's turn as the leaves are. The frame turns as
        // the stage's boards swing, before the pages start: left in it, the halves tilted with it,
        // through a card cover drawn on its leaf, and stepped back level the frame the pages started.)
        for (side, a) in angles.into_iter().enumerate() {
            let b = &mut book.blocks[side];
            if b.hi <= b.lo {
                continue;
            }
            let left = side == 0;
            let (top_leaf, bottom_leaf) = if left { (b.hi - 1, b.lo) } else { (b.lo, b.hi - 1) };
            let dir = if left { -1.0 } else { 1.0 };
            let top = (pivot - top_leaf as f32) * n + dir * 0.5 * n;
            let bottom = (pivot - bottom_leaf as f32) * n - dir * 0.5 * n;
            for (layer, o) in b.layers.iter_mut().zip([top, 0.5 * (top + bottom), bottom]) {
                rigid(r, a, yaw, o, back + o, -pivot_off, w, hole, layer);
            }
        }
        // Open, the boards lie with the blocks they hold (a hinge's whole turn is `CHAIN_GAIN` times its
        // root's).
        if !halves {
            let half = book.stack_half() + crate::BOARD_GAP + 0.5 * crate::BOARD;
            let len = crate::PAGE_WIDTH + crate::BOARD_OVERHANG;
            let [front, _] = angles;
            // The front board goes over to lie under the left-hand stack (its first leaf), turning
            // about a root that moves there from the top of the stack as the book opens.
            let under = -split * n + off - 0.5 * n - crate::BOARD_GAP - 0.5 * crate::BOARD;
            let root = half + (under - half) * over;
            // They start from where the boards' own swing has them when the pages start (shut, and as
            // the stage begins to open the book, they are hinged boards in the page frame, not turned
            // back by its turn: `Book::pose`) and give that up as the sides fold over. (They started
            // flat: the frame the pages started, a front board the opening had lifted a hundred degrees
            // dropped back, and its cloth's light with it.)
            let swing = |side: usize| crate::bone_angles(book.alpha[side]).iter().sum::<f32>() * (1.0 - over);
            let turned = yaw * (1.0 - over);
            book.covers[0] = board(root, front + swing(0) + turned, yaw, true, len);
            book.covers[1] = board(-half, turned - swing(1), yaw, false, len);
        }
        if let Some(a) = book.chunk.as_ref().map(crate::Chunk::angle) {
            let b = &mut book.blocks[2];
            if b.hi > b.lo {
                let top = (split - b.lo as f32) * n + 0.5 * n;
                let bottom = (split - (b.hi - 1) as f32) * n - 0.5 * n;
                for (layer, o) in b.layers.iter_mut().zip([top, 0.5 * (top + bottom), bottom]) {
                    rigid(r, a, yaw, o, back + o, -off, w, hole, layer);
                }
            }
        }
    }
}

/// A limp leather cover's rules (a hardcover's page system, its boards limp): `LIMP`, or `YAPP` with
/// its edges overhanging the block and folded round it. Its leaves are a hardcover's; only its covers
/// are laid out again, flexing along their length as the closed book swings in the hand (its flaps
/// bow them rather than swinging them stiff from the joint), their edges past the block drooping back
/// as the book opens, and a yapp folded over the block's fore-edge, relaxing as the book opens.
pub struct Limp {
    yapp: bool,
}

pub static LIMP: Limp = Limp { yapp: false };
pub static YAPP: Limp = Limp { yapp: true };

/// How much of the closed book's flap a limp cover takes as a bend along its length, the most its edge
/// droops open (radians), and how far a limp cover reaches past the block, plain and with a yapp (a
/// share of the stack's half thickness past its fold).
const FLEX: f32 = 0.65;
const DROOP: f32 = 0.5;
const LIMP_OVERHANG: f32 = 0.45;
const YAPP_FLAP: f32 = 0.92;

impl Limp {
    /// The overhang past the block's fore-edge, for a stack `half` thick either side.
    pub fn overhang(&self, half: f32) -> f32 {
        if self.yapp {
            crate::cover::YAPP_RADIUS * 0.5 * PI + YAPP_FLAP * (half + crate::BOARD_GAP)
        } else {
            LIMP_OVERHANG
        }
    }
}

impl Bound for Limp {
    fn radius(&self, _: f32) -> f32 {
        0.0
    }

    fn repose(&self, book: &mut Book) {
        let open = book.look.cover;
        let shut = 1.0 - smoothstep01(open / 0.3);
        let half = book.stack_half();
        let length = crate::PAGE_WIDTH + self.overhang(half);
        let droop = DROOP * smoothstep01(open);
        let yapp = if self.yapp { 0.5 * PI * (1.0 - 0.45 * smoothstep01(open)) } else { 0.0 };
        let flex = [(book.flaps[0] + book.peek) * FLEX * shut, book.flaps[1] * FLEX * shut];
        for (side, up) in [(0usize, true), (1, false)] {
            let c = &book.covers[side];
            // The leather lies as close on the block as the board's inside did.
            let mid = 0.5 * (c.inner[0] + c.outer[0]);
            let z = mid.y - mid.y.signum() * 0.5 * (crate::BOARD - crate::cover::LEATHER);
            let alpha = book.alpha[side];
            book.covers[side] =
                crate::Cover::limp(z, alpha, flex[side].min(alpha), up, length, crate::PAGE_WIDTH + crate::BOARD_GAP, droop, yapp, crate::cover::LEATHER);
        }
    }

    fn step(&self, _: &mut Book, _: f32) {}

    fn folds(&self) -> bool {
        false
    }
}
