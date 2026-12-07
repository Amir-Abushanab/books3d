//! What other bindings and a book's details add to its mesh, after the boards: a paperback's spine.
//! It is the `extras` part of the engine (`crate::parts`), loaded only for a book that needs it, so a
//! plain hardcover carries none of it.

use crate::mesh::{slab, spine_curve, Vertex};
use crate::{Design, PAPERBACK};
use books3d_sim::{Book, BOARD_GAP, PAGE_HEIGHT};
use glam::Vec2;

/// A paperback's cover: its thickness over the spine, and how far its spine rounds out.
const COVER: f32 = 0.05;
const BULGE: f32 = 0.06;

/// Appends book `book`'s extras for `design`.
pub(crate) fn append(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    if design.binding == PAPERBACK {
        paperback_spine(book, out);
    }
}

/// A paperback's spine: the cover glued flat across the back of the block, flush with its head and
/// foot, from the front cover's fold to the back's (where the boards' hinges would be).
fn paperback_spine(book: &Book, out: &mut Vec<Vertex>) {
    let root = |side: usize| {
        let p = book.cover(side).inner[0];
        Vec2::new(p.x, p.y - BOARD_GAP * p.y.signum())
    };
    let (a, b) = (root(0), root(1));
    let inner = spine_curve(a, b, BULGE);
    let outer = spine_curve(a + Vec2::new(0.0, COVER), b - Vec2::new(0.0, COVER), BULGE + COVER);
    slab(out, &inner, &outer, PAGE_HEIGHT, [3.0, 5.0, 2.0], [false, false], true);
}
