//! What other bindings and a book's details add to its mesh, after the boards: a paperback's spine,
//! the ribbon bookmark and the headbands. It is in the `binding` part of the engine (`crate::parts`),
//! loaded only for a book that needs it, so a plain hardcover carries none of it.

use crate::mesh::{at, quad, slab, spine_curve, vtx, Vertex};
use crate::{Design, PAPERBACK};
use books3d_sim::{Blocks, Book, BLOCK_NODES, BOARD_GAP, PAGE_HEIGHT, PAGE_WIDTH};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

/// A paperback's cover: its thickness over the spine, and how far its spine rounds out.
const COVER: f32 = 0.05;
const BULGE: f32 = 0.06;
/// The ribbon: its width, where it lies across the page from the spine, and how far it hangs out.
const RIBBON_WIDTH: f32 = 0.42;
const RIBBON_AT: f32 = 0.95;
const RIBBON_TAIL: f32 = 3.4;
/// A headband's radius.
const BAND: f32 = 0.11;
/// The details' mesh kind (the board shader's ribbon and headband material: their colour in the
/// vertex's extra, two-tone when its w is 1).
const DETAIL: f32 = 6.0;

/// Appends book `book`'s extras for `design`.
pub(crate) fn append(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    if design.binding == PAPERBACK {
        paperback_spine(book, out);
    }
    let [.., ribbon_colour, bands, _] = design.details;
    if bands > 0.0 {
        headbands(book, bands, out);
    }
    if ribbon_colour > 0.0 {
        ribbon(book, ribbon_colour, out);
    }
}

/// A colour packed as `rgb + 1` (0 for none), as sRGB channels.
fn colour(packed: f32) -> [f32; 3] {
    let c = (packed - 1.0).max(0.0) as u32;
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// Where the block meets the spine on either side (where the boards' hinges, or a paperback's
/// cover folds, are): the front's and the back's.
fn roots(book: &Book) -> (Vec2, Vec2) {
    let root = |side: usize| {
        let p = book.cover(side).inner[0];
        Vec2::new(p.x, p.y - BOARD_GAP * p.y.signum())
    };
    (root(0), root(1))
}

/// A paperback's spine: the cover glued flat across the back of the block, flush with its head and
/// foot, from the front cover's fold to the back's.
fn paperback_spine(book: &Book, out: &mut Vec<Vertex>) {
    let (a, b) = roots(book);
    let inner = spine_curve(a, b, BULGE, 1.0);
    let outer = spine_curve(a + Vec2::new(0.0, COVER), b - Vec2::new(0.0, COVER), BULGE + COVER, 1.0);
    slab(out, &inner, &outer, PAGE_HEIGHT, [3.0, 5.0, 2.0], [false, false], true);
}

/// The headbands: a two-tone bead of thread across the spine at the head and the foot, half out of
/// the block, following the back of the block from one side to the other.
fn headbands(book: &Book, packed: f32, out: &mut Vec<Vertex>) {
    let (a, b) = roots(book);
    let path = spine_curve(a, b, 0.02, 0.6);
    let c = colour(packed);
    let extra = [c[0], c[1], c[2], 1.0];
    let n = path.len();
    for sign in [1.0f32, -1.0] {
        let y0 = sign * (0.5 * PAGE_HEIGHT - 0.4 * BAND);
        // Round the bead: from facing out of the head (or the foot) over to facing back.
        let ring = |k: usize, j: usize| {
            let p = path[k];
            let t = (path[(k + 1).min(n - 1)] - path[k.saturating_sub(1)]).normalize_or(Vec2::Y);
            let back = Vec2::new(t.y, -t.x) * if t.y < 0.0 { -1.0 } else { 1.0 };
            let a = PI * j as f32 / 6.0;
            let (s, co) = a.sin_cos();
            let out2 = back * s;
            let nrm = Vec3::new(out2.x, sign * co, out2.y);
            let pos = at(p, y0) + nrm * BAND;
            vtx(pos, DETAIL, nrm, 0.0, Vec2::new(k as f32 / (n - 1) as f32, j as f32 / 6.0), extra)
        };
        for k in 0..n - 1 {
            for j in 0..6 {
                quad(out, ring(k, j), ring(k + 1, j), ring(k, j + 1), ring(k + 1, j + 1));
            }
        }
    }
}

/// The ribbon bookmark: from the head of the spine down the gutter of the page it marks (the reading
/// position) and out past the foot, where its tail hangs, swinging a little as the cursor pushes the
/// book.
fn ribbon(book: &Book, packed: f32, out: &mut Vec<Vertex>) {
    let split = book.split();
    let n = book.leaf_step();
    let k = ((RIBBON_AT / PAGE_WIDTH) * (BLOCK_NODES - 1) as f32) as usize;
    // Where it lies across the page: on the right page at the reading position (a live leaf, else
    // the right block's top, else the left's), or between the leaves where a shut book is open.
    let live = book.leaves_shown().then(|| book.live().iter().find(|l| l.leaf == split && l.visible())).flatten();
    let (right, left) = (book.block(1), book.block(0));
    let (base, up) = if let Some(l) = live {
        let i = ((RIBBON_AT / PAGE_WIDTH) * (books3d_sim::NODES - 1) as f32) as usize;
        let t = (l.nodes[i + 1] - l.nodes[i]).normalize_or(Vec2::X);
        (l.nodes[i], t)
    } else if book.blocks_mode() != Blocks::Halves && right.hi > right.lo && right.lo == split {
        let t = (right.layers[0][k + 1] - right.layers[0][k]).normalize_or(Vec2::X);
        (right.layers[0][k], t)
    } else if book.blocks_mode() != Blocks::Halves && left.hi > left.lo && left.hi == split {
        let t = (left.layers[0][k + 1] - left.layers[0][k]).normalize_or(Vec2::X);
        (left.layers[0][k], -t)
    } else {
        // Shut: between the leaves it marks, flat.
        let z = ((book.leaf_count() as f32 - 1.0) * 0.5 - split as f32 + 0.5) * n;
        (Vec2::new(RIBBON_AT, z), Vec2::X)
    };
    // Along the page there (`tan`), and off it toward the reader.
    let tan = up;
    let up = Vec2::new(-tan.y, tan.x);
    // Clear of the leaves' depth bias, which draws them over what lies on them.
    let base = base + up * 0.07;
    let c = colour(packed);
    let extra = [c[0], c[1], c[2], 0.0];
    let h = 0.5 * PAGE_HEIGHT;
    // The tail swings with the cursor's push, and falls back behind the book.
    let swing = 2.2 * (book.pushed() - book.progress()).clamp(-0.3, 0.3);
    let mut pts: Vec<Vec3> = vec![Vec3::new(base.x, h + 0.05, base.y), Vec3::new(base.x, -h, base.y)];
    for j in 1..=6 {
        let t = j as f32 / 6.0;
        let s = t * RIBBON_TAIL;
        let d = Vec3::new(swing * t * t, -s, -0.5 * t * t);
        pts.push(Vec3::new(base.x, -h, base.y) + d);
    }
    let nrm = Vec3::new(up.x, 0.0, up.y);
    let side = Vec3::new(tan.x, 0.0, tan.y) * (0.5 * RIBBON_WIDTH);
    let mut along = 0.0;
    for w in pts.windows(2) {
        let (p, q) = (w[0], w[1]);
        let l = (q - p).length();
        let v = |o: Vec3, s: f32, u: f32| vtx(o + side * s, DETAIL, nrm, 0.0, Vec2::new(0.5 + 0.5 * s, u * 0.1), extra);
        quad(out, v(p, -1.0, along), v(p, 1.0, along), v(q, -1.0, along + l), v(q, 1.0, along + l));
        along += l;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use books3d_sim::Params;

    fn design(details: [f32; 7]) -> Design {
        Design { details, ..Design::default() }
    }

    #[test]
    fn a_plain_book_draws_no_extras() {
        let book = Book::new(40, 10, 1.0, Params::default());
        let mut out = Vec::new();
        append(&book, &Design::default(), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn the_ribbon_runs_from_the_head_and_hangs_out_of_the_foot_and_the_headbands_sit_at_both_ends() {
        let book = Book::new(40, 10, 1.0, Params::default());
        let mut out = Vec::new();
        append(&book, &design([0.0, 0.0, 0.0, 0.0, 0x8a_1c2b as f32 + 1.0, 0.0, 1.0]), &mut out);
        let ys: Vec<f32> = out.iter().map(|v| v.a0[1]).collect();
        let h = 0.5 * PAGE_HEIGHT;
        assert!(ys.iter().any(|y| *y > h) && ys.iter().any(|y| *y < -h - 3.0), "lowest {}", ys.iter().copied().fold(f32::MAX, f32::min));
        // Its colour, in the vertices, as sRGB.
        assert!((out[0].a3[0] - 0x8a as f32 / 255.0).abs() < 1e-6);
        let mut bands = Vec::new();
        append(&book, &design([0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0]), &mut bands);
        assert!(bands.iter().any(|v| v.a0[1] > h - 0.2) && bands.iter().any(|v| v.a0[1] < -h + 0.2));
        assert!(bands.iter().all(|v| v.a0[1].abs() > h - 2.0 * BAND));
    }
}
