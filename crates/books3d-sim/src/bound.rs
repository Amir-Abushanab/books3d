//! Bindings whose leaves don't bend into a gutter: a spiral's, wire through holes punched along the
//! spine edge, the leaves turning rigidly about the coil (no gutter curve), leaving a gap round it,
//! and able to fold all the way back behind the book. A book holds them by reference
//! (`Book::set_bound`), so a host loads them only for a book that has them (the web build in its
//! `binding` part); `SPIRAL` is a spiral's. The book poses itself as any book does, then hands its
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
/// The page frame's turn, `yaw`, is taken off its direction (not its level), laying it flat in the
/// world.
fn rigid(r: f32, a: f32, yaw: f32, c: f32, behind: f32, mid: f32, width: f32, out: &mut [Vec2]) {
    // The leaf's level goes from its place on the right to its place on the left, then on round to
    // behind; half way over, its hole is at the top of the coil (folding, the bottom).
    let level = if a <= PI { c * (1.0 - 2.0 * smoothstep01(a / PI)) } else { -c + (behind + c) * smoothstep01((a - PI) / PI) };
    let t = a - yaw;
    let hole = Vec2::new(-r + r * t.cos(), level + mid * t.sin().abs() + r * t.sin());
    let d = Vec2::new(t.cos(), t.sin());
    let n = out.len().max(2) - 1;
    for (k, o) in out.iter_mut().enumerate() {
        *o = hole + d * (width * k as f32 / n as f32 - HOLE);
    }
}

impl Bound for Spiral {
    fn radius(&self, half: f32) -> f32 {
        half + CLEAR
    }

    fn repose(&self, book: &mut Book) {
        let n = book.leaf_step();
        let split = book.split_f();
        let off = book.stack_offset();
        let count = book.leaf_count;
        let r = self.radius(book.stack_half());
        let fold = book.fold;
        // Laid flat in the world: the page frame turns with the reading (a bending page curls back
        // against it; a rigid one is turned back by it).
        let yaw = book.frame_yaw();
        // Where the left-hand side lies folded behind the right-hand stack (leaf 0 nearest it).
        let back = (split - (count - 1) as f32) * n - 0.5 * n - 0.1 - split * n;
        let w = crate::PAGE_WIDTH;
        for l in &mut book.leaves {
            let pa = clamp01(l.render_angle / PI);
            let c = (split - l.leaf as f32) * n + l.cursor_lift_offset;
            // A leaf lying left folds round with the side.
            rigid(r, l.render_angle + fold * PI * pa.powi(8), yaw, c, back + c, -off, w, &mut l.nodes);
            for v in &mut l.nodes {
                v.y += off;
            }
        }
        let halves = book.blocks_mode == Blocks::Halves;
        let pivot = if halves { book.half_split() as f32 } else { split };
        let pivot_off = ((count as f32 - 1.0) * 0.5 - pivot) * n;
        let angles = if halves { [book.fans[0].yaw.abs(), -book.fans[1].yaw.abs()] } else { [PI * (smoothstep01(book.open) + fold), 0.0] };
        let yaw_blocks = if halves { 0.0 } else { yaw };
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
                rigid(r, a, yaw_blocks, o, back + o, -pivot_off, w, layer);
                for v in layer.iter_mut() {
                    v.y += pivot_off;
                }
            }
        }
        if let Some(a) = book.chunk.as_ref().map(crate::Chunk::angle) {
            let b = &mut book.blocks[2];
            if b.hi > b.lo {
                let top = (split - b.lo as f32) * n + 0.5 * n;
                let bottom = (split - (b.hi - 1) as f32) * n - 0.5 * n;
                for (layer, o) in b.layers.iter_mut().zip([top, 0.5 * (top + bottom), bottom]) {
                    rigid(r, a, yaw, o, back + o, -off, w, layer);
                    for v in layer.iter_mut() {
                        v.y += off;
                    }
                }
            }
        }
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
}
