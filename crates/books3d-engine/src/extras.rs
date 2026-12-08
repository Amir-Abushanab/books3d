//! What other bindings and a book's details add to its mesh, after the boards: a paperback's spine,
//! a spiral's coil and boards, a thread-bound book's sewing and folded fore-edge, a dust jacket, the
//! ribbon bookmark and the headbands; and the rounded blocks of a board book, of a book with rounded
//! corners and of one with a thumb index. Each is in a lazily loaded part of the engine
//! (`crate::parts`), loaded only for a book that needs it: another binding's in the `binding` part,
//! the paperback's spine and the details in the `details` part (the blocks in both the `binding` and
//! the `thumbs` part), so a plain hardcover carries none of it.

use crate::gpu::{COLS, ROWS};
use crate::mesh::{at, pack_layers, page_id, quad, slab, spine_curve, vtx, Vertex};
use crate::{Design, ACCORDION, BOARD_BOOK, BOARD_CORNER, PAPERBACK, SPIRAL_BOARDS, STAB};
use books3d_sim::{Blocks, Book, BLOCK_NODES, BOARD_GAP, BOARD_OVERHANG, COVER_NODES, NODES, PAGE_HEIGHT, PAGE_WIDTH};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

/// A paperback's cover: its thickness over the spine, and how far its spine rounds out.
const COVER: f32 = 0.05;
const BULGE: f32 = 0.06;
/// The ribbon: its width, where it lies across the page from the spine, and how far it hangs out.
const RIBBON_WIDTH: f32 = 0.32;
const RIBBON_AT: f32 = 0.42;
const RIBBON_TAIL: f32 = 3.4;
/// Ribbons at one place lie this far apart across it.
const RIBBON_STEP: f32 = 0.46;
/// Shut, how far its tail lies out along the surface the book stands on.
const RIBBON_REST: f32 = 1.4;
/// A headband's radius.
const BAND: f32 = 0.11;
/// The details' mesh kind (the board shader's ribbon and headband material: their colour in the
/// vertex's extra, two-tone when its w is 1).
pub(crate) const DETAIL: f32 = 6.0;

/// A paperback's glued spine: the `details` part's, the first of what is drawn after the boards.
pub(crate) fn spine(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    if design.binding == PAPERBACK {
        paperback_spine(book, out);
    }
}

/// What another binding draws after the boards (the `binding` part's): an accordion's boards and
/// folds, a spiral's coil and boards, a board book's rounded boards and its leaves' rims, rounded or
/// limp covers along their curves and a yapp's lips. A thread-bound book's sewing comes after a thumb
/// index's tabs (`sewing`).
pub(crate) fn bindings(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    let folded = design.binding == ACCORDION;
    let limp = design.binding == crate::CASE && design.more[5] > 0.5;
    if folded {
        // An accordion's boards are thicker than a spiral's card, its strip's folds show at both edges.
        cover_boards(book, 0.16, true, out);
        folded_edges(book, design.paper, true, out);
    } else if !limp {
        coil(book, out);
    }
    if design.binding == SPIRAL_BOARDS {
        cover_boards(book, 0.12, false, out);
    }
    let r = corner(design.stretch);
    if design.binding == BOARD_BOOK {
        rounded_boards(book, r, out);
        board_leaves(book, design.paper, r, out);
    } else if (design.rounded() || limp) && !book.paper_covers() {
        curved_boards(book, design.rounded().then_some(r), out);
    }
    if limp && design.more[6] > 0.5 {
        yapp_lips(book, design.rounded().then_some(r), out);
    }
}

/// An accordion's strip pulled out of its boards (`Design::strip`), in the `binding` part: every
/// panel of the strip (two to a leaf: content page `k` is panel `k`), its obverse the pages that
/// turning reads and its reverse the content pages after them (panel `k`'s back is content page
/// `2 × (leaves − 2) + k`), page faces for the page shader. It unfolds from the open spread: the fold
/// between the spread's two pages is open from the start, and the folds either side open after it,
/// nearer ones first, the folded panels lying stacked below, a leaf apart, until the strip lies flat,
/// a frieze zoomed out to the view's width and centred; then it turns over about its middle to show
/// its other face. Returns 0 (no turning chunk's faces among them).
pub(crate) fn frieze(book: &Book, design: &Design, layer_of: &dyn Fn(f32) -> f32, out: &mut Vec<Vertex>) -> u32 {
    let m = 2 * book.leaf_count().saturating_sub(2);
    if m == 0 {
        return 0;
    }
    let u = books3d_sim::smoothstep01(design.strip[0]);
    let w = PAGE_WIDTH;
    let thick = book.leaf_step().max(0.004);
    // The fold between the spread's pages (between panels `jc` and `jc + 1`; −1 before the first).
    let jc = (2 * book.split() as i32 - 3).clamp(-1, m as i32 - 1);
    let reach = (jc + 1).max(m as i32 - 1 - jc).max(1) as f32;
    let open = |j: i32| {
        if j == jc {
            return 1.0;
        }
        let d = (j - jc).abs() as f32 / reach;
        books3d_sim::smoothstep(0.5 * d, 0.5 * d + 0.5, u)
    };
    // Each panel's ends in the strip's frame (x along it, z up), its strip order's start first: walked
    // out from the middle fold to the right and (mirrored) to the left, each fold turning the strip
    // back under itself by as much as it is still closed, alternately one way and the other.
    let mut ends = vec![(Vec2::ZERO, Vec2::ZERO); m];
    for side in [1.0f32, -1.0] {
        let (mut p, mut a) = (Vec2::ZERO, 0.0f32);
        let panels: Vec<i32> = if side > 0.0 { (jc + 1..m as i32).collect() } else { (0..=jc).rev().collect() };
        for (i, k) in panels.into_iter().enumerate() {
            let q = p + w * Vec2::from_angle(a);
            let flip = |v: Vec2| Vec2::new(side * v.x, v.y);
            ends[k as usize] = if side > 0.0 { (p, q) } else { (flip(q), flip(p)) };
            // The fold past it: k's own (to the right) or the one before it (to the left).
            let shut = 1.0 - open(if side > 0.0 { k } else { k - 1 });
            a += if i % 2 == 0 { -PI } else { PI } * shut;
            p = q - Vec2::Y * thick * shut;
        }
    }
    // Flat, it runs from −(jc + 1) to m − 1 − jc panels: centred, and zoomed out to fit as the stage
    // says (`strip[4]` open spreads wide: 1.1, or the view's width where a spread is wider); then
    // turned over about its middle.
    let mid = 0.5 * (m as f32 - 2.0 * jc as f32 - 2.0) * w;
    let scale = 1.0 + (2.0 * design.strip[4] / m as f32 - 1.0).min(0.0) * u;
    let turn = Vec2::from_angle(PI * books3d_sim::smoothstep01(design.strip[1]));
    let yaw = Vec2::from_angle(-book.frame_yaw());
    let place = |v: Vec2| yaw.rotate(turn.rotate(Vec2::new(v.x - mid * u, v.y) * scale));
    let h = 0.5 * PAGE_HEIGHT * scale;
    // The strip's two faces a little apart (the nearer drawn), each panel's page on its own face.
    let apart = 0.01;
    for (k, (a, b)) in ends.iter().enumerate() {
        let along = (*b - *a).normalize_or(Vec2::X);
        let n = yaw.rotate(turn.rotate(Vec2::new(-along.y, along.x)));
        let (a, b) = (place(*a), place(*b));
        for (front, id) in [(true, k + 3), (false, m + k + 3)] {
            let id = id as f32;
            let s = if front { 1.0 } else { -1.0 };
            let off = n * (0.5 * apart * s);
            let normal = Vec3::new(n.x * s, 0.0, n.y * s);
            let page = [id, -1.0, if front { 0.0 } else { 1.0 }, pack_layers(layer_of(id), -1.0)];
            let v = |p: Vec2, x: f32, up: bool| {
                let mut v = vtx(at(p + off, if up { h } else { -h }), 0.0, normal, -1.0, Vec2::new(x, if up { 1.0 } else { 0.0 }), page);
                v.a2[3] = crate::mesh::BLOCK_UNITS;
                v
            };
            quad(out, v(a, 0.0, false), v(b, 1.0, false), v(a, 0.0, true), v(b, 1.0, true));
        }
    }
    0
}

/// A thread-bound book's sewing and its folded fore-edges (the `binding` part's).
pub(crate) fn sewing(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    if design.binding == STAB {
        // A thread-bound book's thread is its headbands' colour (it has none), else silk white.
        let bands = design.details[5];
        stab(book, design.stretch, if bands > 0.0 { colour(bands) } else { SILK }, out);
        folded_edges(book, design.paper, false, out);
    }
}

/// The details (the `details` part's, the last drawn after the boards): a dust jacket, the headbands
/// and the ribbons.
pub(crate) fn details(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    let limp = design.binding == crate::CASE && design.more[5] > 0.5;
    let [.., ribbon_colour, bands, round, jacketed, _top] = design.details;
    let stabbed = design.binding == STAB;
    if jacketed > 0.0 && !book.paper_covers() && !limp {
        jacket(book, round, out);
    }
    if bands > 0.0 && !stabbed {
        headbands(book, bands, out);
    }
    // The ribbons: up to three, each at its own place (or the open page), side by side where they
    // share one.
    let colours = [ribbon_colour, design.more[0], design.more[1]];
    let place = |i: usize| (design.more[2 + i] > 0.5).then(|| design.more[2 + i] as usize - 1).filter(|p| *p != book.split());
    for (i, c) in colours.into_iter().enumerate().filter(|(_, c)| *c > 0.0) {
        let slot = (0..i).filter(|j| colours[*j] > 0.0 && place(*j) == place(i)).count();
        ribbon(book, c, place(i), slot, out);
    }
}

/// Everything a book's binding and details draw after its boards, in the order `mesh::book_mesh`
/// draws the parts' (a scroll's rollers alone, or the paperback's spine, another binding's parts, a
/// thumb index's, the sewing, then the details).
#[cfg(test)]
pub(crate) fn append(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    if design.binding == crate::SCROLL {
        crate::scroll::rollers(book, design, out);
        return;
    }
    spine(book, design, out);
    bindings(book, design, out);
    crate::thumbs::extras(book, design, out);
    sewing(book, design, out);
    details(book, design, out);
}

/// A colour packed as `rgb + 1` (0 for none), as sRGB channels.
#[inline(always)]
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

/// A spiral's wire: a coil round the leaves' holes from near the head to near the foot, a loop each
/// `PITCH`, its wire `WIRE` thick, three-sided, in the details' material, steel grey.
const PITCH: f32 = 0.55;
const WIRE: f32 = 0.04;
const STEEL: [f32; 4] = [0.6, 0.62, 0.66, 0.0];

fn coil(book: &Book, out: &mut Vec<Vertex>) {
    let Some(bound) = book.bound() else { return };
    let r = bound.radius(book.stack_half());
    let h = 0.5 * PAGE_HEIGHT - 0.3;
    let turns = (2.0 * h / PITCH) as usize;
    const SEG: usize = 8;
    let at = |i: usize| {
        let t = i as f32 / SEG as f32;
        let a = t * 2.0 * PI;
        Vec3::new(-r + r * a.cos(), -h + t * PITCH, r * a.sin())
    };
    for i in 0..turns * SEG {
        let (p, q) = (at(i), at(i + 1));
        let t = (q - p).normalize_or(Vec3::Y);
        let u = t.cross(Vec3::Y).normalize_or(Vec3::X);
        let w = t.cross(u);
        let ring = |c: Vec3, k: usize| {
            let a = k as f32 * 2.0 * PI / 3.0;
            let nrm = u * a.cos() + w * a.sin();
            vtx(c + nrm * WIRE, DETAIL, nrm, 0.0, Vec2::ZERO, STEEL)
        };
        for k in 0..3 {
            quad(out, ring(p, k), ring(q, k), ring(p, k + 1), ring(q, k + 1));
        }
    }
}

/// Board covers (a spiral's card, an accordion's boards) `thick` over its first and last leaves
/// (wherever those lie), a square past the head and foot, the art outside and the endpaper's stock
/// inside: outside the first leaf's front and the last's back where `faces` (an accordion's leaves
/// turn rigidly, the front board lying under the left-hand stack), else away from the book's middle.
fn cover_boards(book: &Book, thick: f32, faces: bool, out: &mut Vec<Vertex>) {
    let last = book.leaf_count() - 1;
    let centre = middle(book);
    for (leaf, kind) in [(0usize, 0.0), (last, 4.0)] {
        let Some(profile) = face_of(book, leaf, faces) else { continue };
        let n = profile.len();
        let t = (profile[n - 1] - profile[0]).normalize_or(Vec2::X);
        let mut nrm = Vec2::new(-t.y, t.x);
        let p = profile[n / 2];
        if if faces { leaf == last } else { (p + nrm - centre).length() < (p - nrm - centre).length() } {
            nrm = -nrm;
        }
        let outer: Vec<Vec2> = profile.iter().map(|q| *q + nrm * thick).collect();
        slab(out, &profile, &outer, PAGE_HEIGHT + 0.4, [1.0, kind, 2.0], [true, true], false);
    }
}

/// The book's middle, which its covers' outsides face away from.
fn middle(book: &Book) -> Vec2 {
    let (l, r) = (book.block(0), book.block(1));
    let mid = |b: &books3d_sim::Block| b.layers[1][BLOCK_NODES / 2];
    match (l.hi > l.lo, r.hi > r.lo) {
        (true, true) => 0.5 * (mid(l) + mid(r)),
        (true, false) => mid(l),
        (false, true) => mid(r),
        _ => Vec2::new(0.5 * PAGE_WIDTH, 0.0),
    }
}

/// Where the first or last leaf lies this frame, from the spine to the fore-edge: live, or the outer
/// face of the block it is in (none while it is hidden in a chunk). `shown`: a live leaf only while the
/// leaves are drawn (shut, the halves of the block hold them all).
fn face_of(book: &Book, leaf: usize, shown: bool) -> Option<Vec<Vec2>> {
    let (l, r) = (book.block(0), book.block(1));
    if let Some(x) = book.live().iter().find(|x| x.leaf == leaf && x.visible() && (!shown || book.leaves_shown())) {
        Some(x.nodes[..NODES].to_vec())
    } else if l.hi > l.lo && (l.lo == leaf || l.hi == leaf + 1) {
        Some(l.layers[if l.lo == leaf { 2 } else { 0 }].to_vec())
    } else if r.hi > r.lo && (r.lo == leaf || r.hi == leaf + 1) {
        Some(r.layers[if r.hi == leaf + 1 { 2 } else { 0 }].to_vec())
    } else {
        None
    }
}

/// A thread-bound book's sewing: four holes `STITCH_IN` in from the spine edge, through which a silk
/// thread runs along the cover between them, round the spine edge at each, and round the head and the
/// foot at the end ones, on both covers wherever they lie (the classic four-hole binding).
const STITCH_IN: f32 = 1.05;
/// The end holes' distance in from the head and the foot (the middle two split the span in thirds).
const STITCH_END: f32 = 2.0;
/// The thread's radius.
const THREAD: f32 = 0.04;
const SILK: [f32; 3] = [0.93, 0.91, 0.86];

/// Where the holes are up the page frame, foot to head, for a book drawn `stretch` up the page: the
/// end holes a fixed distance from the head and foot as drawn.
pub(crate) fn stitch_heights(stretch: f32) -> [f32; 4] {
    let e = 0.5 * PAGE_HEIGHT - STITCH_END / stretch;
    [-e, -e / 3.0, e / 3.0, e]
}

fn stab(book: &Book, stretch: f32, c: [f32; 3], out: &mut Vec<Vertex>) {
    let last = book.leaf_count() - 1;
    let (Some(front), Some(back)) = (face_of(book, 0, false), face_of(book, last, false)) else { return };
    let centre = middle(book);
    // A point `x` across a cover from the spine edge, lifted off its outside by the thread's radius
    // (and pushed out past the spine edge at 0, round which the thread wraps).
    let on = |p: &[Vec2], x: f32| {
        let seg = PAGE_WIDTH / (p.len() - 1) as f32;
        let k = ((x / seg) as usize).min(p.len() - 2);
        let t = (p[k + 1] - p[k]).normalize_or(Vec2::X);
        let mut n = Vec2::new(-t.y, t.x);
        let q = p[k].lerp(p[k + 1], x / seg - k as f32);
        if (q + n - centre).length() < (q - n - centre).length() {
            n = -n;
        }
        q + n * (THREAD + 0.006) - if x <= 0.0 { t * THREAD } else { Vec2::ZERO }
    };
    let extra = [c[0], c[1], c[2], 0.0];
    let ys = stitch_heights(stretch);
    let (head, foot) = (0.5 * PAGE_HEIGHT + THREAD, -0.5 * PAGE_HEIGHT - THREAD);
    for p in [&front, &back] {
        let hole = on(p, STITCH_IN);
        thread(out, &[at(hole, ys[0]), at(hole, ys[3])], extra);
    }
    let (f, b, f0, b0) = (on(&front, STITCH_IN), on(&back, STITCH_IN), on(&front, 0.0), on(&back, 0.0));
    for y in ys {
        thread(out, &[at(f, y), at(f0, y), at(b0, y), at(b, y)], extra);
    }
    for (y, end) in [(ys[0], foot), (ys[3], head)] {
        thread(out, &[at(f, y), at(f, end), at(b, end), at(b, y)], extra);
    }
}

/// A run of thread through these points: a four-sided tube `THREAD` round, in the details' material.
fn thread(out: &mut Vec<Vertex>, pts: &[Vec3], extra: [f32; 4]) {
    for w in pts.windows(2) {
        let t = (w[1] - w[0]).normalize_or(Vec3::Y);
        let u = t.cross(if t.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize_or(Vec3::X);
        let v = t.cross(u);
        let side = |p: Vec3, k: usize| {
            let a = k as f32 * 0.5 * PI + 0.25 * PI;
            let n = u * a.cos() + v * a.sin();
            vtx(p + n * THREAD, DETAIL, n, 0.0, Vec2::ZERO, extra)
        };
        for k in 0..4 {
            quad(out, side(w[0], k), side(w[1], k), side(w[0], k + 1), side(w[1], k + 1));
        }
    }
}

/// A thread-bound book's fore-edges: each leaf is a sheet folded there, so the edge is a stack of
/// rounded folds (a few leaves to a fold on a thick block), standing a little proud of one another,
/// over the blocks' own edges, in the paper's colour. An accordion's (`zig`) strip folds at its spine
/// edge too, between each leaf and the next, half a leaf off the fore-edge's folds: a zigzag.
fn folded_edges(book: &Book, paper: [f32; 3], zig: bool, out: &mut Vec<Vertex>) {
    const MOST: usize = 96;
    let extra = [0.97 * paper[0], 0.96 * paper[1], 0.93 * paper[2], 0.0];
    let h = 0.5 * PAGE_HEIGHT;
    for side in 0..3 {
        let b = book.block(side);
        if b.hi <= b.lo {
            continue;
        }
        // The spine edge: the sheets' cut edges, lit as the paper is (not shaded as a case's
        // hidden back is), just off the block's own.
        let s = (b.layers[1][1] - b.layers[1][0]).normalize_or(Vec2::X);
        let n = Vec3::new(-s.x, 0.0, -s.y);
        let k = BLOCK_NODES - 1;
        let fore = (b.layers[1][k] - b.layers[1][k - 1]).normalize_or(Vec2::X);
        let count = (b.hi - b.lo).min(MOST);
        // Folds `t` outward from the edge at node `k` from the top layer to the bottom, `half` a
        // fold's step in and one fewer.
        let mut folds = |k: usize, t: Vec2, half: bool| {
            let (top, bottom) = (b.layers[0][k], b.layers[2][k]);
            let step = (bottom - top) / count as f32;
            let top = if half { top + 0.5 * step } else { top };
            for i in 0..count - usize::from(half) {
                // Each fold stands out by its own small amount, as hand-folded leaves do.
                let leaf = b.lo + i * (b.hi - b.lo) / count + usize::from(half) * 7;
                let proud = 0.012 + 0.03 / 255.0 * ((leaf as u32).wrapping_mul(2_654_435_761) >> 24) as f32;
                let base = top + step * i as f32;
                let round = |j: usize| {
                    let a = PI * j as f32 / 4.0;
                    let r = 0.5 * step.length().max(1e-4);
                    let n = (t * a.sin() - step.normalize_or(Vec2::Y) * a.cos()).normalize_or(t);
                    (base + step * 0.5 - step.normalize_or(Vec2::Y) * r * a.cos() + t * (proud + r * a.sin()), n)
                };
                for j in 0..4 {
                    let ((p, m), (q, n)) = (round(j), round(j + 1));
                    let v = |p: Vec2, n: Vec2, y: f32| vtx(at(p, y), DETAIL, Vec3::new(n.x, 0.0, n.y), 0.0, Vec2::ZERO, extra);
                    quad(out, v(p, m, -h), v(q, n, -h), v(p, m, h), v(q, n, h));
                }
            }
        };
        folds(k, fore, false);
        if zig {
            folds(0, -s, true);
            continue;
        }
        // In bands, a few sheets each, a shade apart, as the edges of a stack of thin paper are.
        let bands = ((b.hi - b.lo) / 3).clamp(1, 24);
        let (t0, t2) = (b.layers[0][0] - s * 0.004, b.layers[2][0] - s * 0.004);
        for i in 0..bands {
            let k = 0.86 + 0.06 / 255.0 * ((i as u32 + b.lo as u32).wrapping_mul(2_246_822_519) >> 24) as f32;
            let cut = [k * paper[0], k * paper[1], 0.97 * k * paper[2], 0.0];
            let p = |j: usize| t0.lerp(t2, j as f32 / bands as f32);
            let v = |q: Vec2, y: f32| vtx(at(q, y), DETAIL, n, 0.0, Vec2::ZERO, cut);
            quad(out, v(p(i), -h), v(p(i + 1), -h), v(p(i), h), v(p(i + 1), h));
        }
    }
}

/// A top-bound book's view: turned `share` of a quarter clockwise on screen about the axis along the
/// view through `at` (its depth left out), and the turn alone, for its normals.
pub(crate) fn turn(at: Vec3, share: f32) -> (glam::Mat4, glam::Mat4) {
    let axis = Vec3::new(at.x, at.y, 0.0);
    let turn = glam::Mat4::from_rotation_z(-0.5 * PI * share);
    (glam::Mat4::from_translation(axis) * turn * glam::Mat4::from_translation(-axis), turn)
}

/// A dust jacket: printed paper this far off the case, shorter than the boards by `JACKET_SHORT` at
/// head and foot (the cloth shows there), its flaps `FLAP` of a board's width folded round the
/// fore-edges inside the boards. Its art face carries extra.w 1, so the shader takes the art for it
/// and plain cloth for the case under it.
const JACKET_LIFT: f32 = 0.025;
const JACKET_SHORT: f32 = 0.07;
const FLAP: f32 = 0.3;
/// The board's reach across a page's width, and its square over a page's height (`BOARD_U` and
/// `SQUARE_V` in book.wgsl), for mapping onto the atlas.
const BOARD_U: f32 = 1.02326;
const SQUARE_V: f32 = 0.015685;

fn jacket(book: &Book, round: f32, out: &mut Vec<Vertex>) {
    let hc = PAGE_HEIGHT + 2.0 * crate::BOARD_SQUARE - 2.0 * JACKET_SHORT;
    let len = PAGE_WIDTH + BOARD_OVERHANG;
    // The shader's atlas point from uv: across (front from its spine side, back from its own) at
    // `0.85 + 0.65 · uv.x / BOARD_U` (or `0.7 −` it), and up from the board's square.
    let ux = |share: f32| share * 0.5 / 0.65 * BOARD_U;
    let uy = |y: f32| 1.0 + SQUARE_V - (1.0 + 2.0 * SQUARE_V) * (0.5 - y / hc);
    let strip = |out: &mut Vec<Vertex>, pts: &[(Vec2, Vec2, f32)], kind: f32| {
        for w in pts.windows(2) {
            let v = |(p, n, u): (Vec2, Vec2, f32), y: f32| vtx(at(p, y), kind, Vec3::new(n.x, 0.0, n.y), 0.0, Vec2::new(u, uy(y)), [0.0, 0.0, 0.0, 1.0]);
            quad(out, v(w[0], -0.5 * hc), v(w[1], -0.5 * hc), v(w[0], 0.5 * hc), v(w[1], 0.5 * hc));
        }
    };
    for (side, kind) in [(0usize, 0.0), (1, 4.0)] {
        let c = book.cover(side);
        let normal = |k: usize| (c.outer[k] - c.inner[k]).normalize_or(Vec2::Y);
        // The panel over the board's outside, from the spine joint to the fore-edge.
        let mut along = 0.0;
        let mut panel = Vec::with_capacity(COVER_NODES);
        for k in 0..COVER_NODES {
            if k > 0 {
                along += (c.outer[k] - c.outer[k - 1]).length();
            }
            panel.push((c.outer[k] + normal(k) * JACKET_LIFT, normal(k), ux((along / len).min(1.0))));
        }
        strip(out, &panel, kind);
        // The flap: round the fore-edge and back along the board's inside, facing the pages.
        let last = COVER_NODES - 1;
        let (n, t) = (normal(last), (c.inner[last] - c.inner[c.hinge_end]).normalize_or(Vec2::X));
        let edge = 1.0;
        let flap = [
            (c.outer[last] + n * JACKET_LIFT + t * 0.012, t, ux(edge)),
            (c.inner[last] - n * JACKET_LIFT + t * 0.012, t, ux(edge)),
            (c.inner[last] - n * JACKET_LIFT - t * (FLAP * len), -n, ux(edge + 0.15 / 0.5)),
        ];
        strip(out, &flap, kind);
    }
    // The spine, round the case's.
    let (l, r) = (book.cover(0), book.cover(1));
    let back = spine_curve(l.outer[0], r.outer[0], crate::SPINE_BULGE + books3d_sim::BOARD + JACKET_LIFT, round);
    let total: f32 = back.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    let mut along = 0.0;
    let mut spine = Vec::with_capacity(back.len());
    for (k, p) in back.iter().enumerate() {
        if k > 0 {
            along += (*p - back[k - 1]).length();
        }
        let t = (back[(k + 1).min(back.len() - 1)] - back[k.saturating_sub(1)]).normalize_or(Vec2::Y);
        spine.push((*p, Vec2::new(t.y, -t.x), along / total));
    }
    strip(out, &spine, 5.0);
}

/// A board book's corners, the leaves' (`BOARD_CORNER`), round as drawn: up the page in the frame by
/// the book's stretch.
fn corner(stretch: f32) -> Vec2 {
    Vec2::new(BOARD_CORNER, BOARD_CORNER / stretch)
}

/// Points round the outline of a rectangle from its spine side (x 0) to its fore-edge (`len`), `h`
/// up and down from its middle, its fore-edge's corners rounded by `r` (across, up): from the spine
/// along the head, round the fore-edge and back along the foot, each x, y and the outline's normal as
/// drawn (across, up). The first `HEAD` run along the head (a face's columns).
fn outline(len: f32, r: Vec2, h: f32) -> Vec<(f32, f32, Vec2)> {
    let mut v = Vec::with_capacity(2 * HEAD);
    for j in 0..2 * HEAD {
        // Three columns to the corner, then ten steps round its quarter; back the same way below.
        let k = if j < HEAD { j } else { 2 * HEAD - 1 - j };
        let (s, c) = ((k.max(3) - 3) as f32 * 0.05 * PI).sin_cos();
        let x = if k < 3 { k as f32 / 3.0 } else { 1.0 } * (len - r.x) + r.x * s;
        let up = if j < HEAD { 1.0 } else { -1.0 };
        v.push((x, up * (h - r.y * (1.0 - c)), Vec2::new(s, up * c)));
    }
    v
}

/// Points along the head in `outline`.
const HEAD: usize = 14;

/// A band round a rounded outline (`pts`) between two rows along lines across the page frame (`lines`,
/// each from the spine side, `len` long: two points, or a curve's nodes), each at the points' y times
/// its `ys`: a face (one line, `ys` −1 and 1: its normal `face`, or, with `side` ±1, the curve's own
/// that way) or a rim between two lines (the outline's normal turned onto them). Its uv is the point
/// in the page (across, up).
#[expect(clippy::too_many_arguments, reason = "one band helper for every face and rim keeps the part small")]
#[inline(never)]
fn band(
    out: &mut Vec<Vertex>,
    pts: &[(f32, f32, Vec2)],
    lines: [&[Vec2]; 2],
    ys: [f32; 2],
    len: f32,
    face: Option<Vec3>,
    side: f32,
    kind: f32,
    w: f32,
    extra: [f32; 4],
    units: f32,
) {
    let v = |k: usize, row: usize| {
        let (x, y, n) = pts[k];
        let (p, _) = along(lines[row], x / len);
        let (_, t) = along(lines[0], x / len);
        let y = y * ys[row];
        let rim = Vec3::new(t.x * n.x, n.y, t.y * n.x);
        let mut v = vtx(
            at(p, y),
            kind,
            face.unwrap_or(if side == 0.0 { rim } else { Vec3::new(-t.y, 0.0, t.x) * side }),
            w,
            Vec2::new(x / PAGE_WIDTH, y / PAGE_HEIGHT + 0.5),
            extra,
        );
        v.a2[3] = units;
        v
    };
    for k in 1..pts.len() {
        quad(out, v(k - 1, 0), v(k, 0), v(k - 1, 1), v(k, 1));
    }
}

/// The point a share `f` of the way along a line (two points: straight between them) or a curve (by
/// its length), and the direction there.
pub(crate) fn along(p: &[Vec2], f: f32) -> (Vec2, Vec2) {
    if p.len() == 2 {
        return (p[0] + (p[1] - p[0]) * f, (p[1] - p[0]).normalize_or(Vec2::X));
    }
    let total: f32 = p.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    let mut left = f.clamp(0.0, 1.0) * total;
    let last = p.len() - 2;
    for (i, w) in p.windows(2).enumerate() {
        let l = (w[1] - w[0]).length();
        if left <= l || i == last {
            return (w[0].lerp(w[1], (left / l.max(1e-6)).min(1.0)), (w[1] - w[0]).normalize_or(Vec2::X));
        }
        left -= l;
    }
    (p[0], Vec2::X)
}

/// `outline` for a curved line: a column at each of `cols` (shares of `len` from the spine) short of
/// the corner, then round it; returns the points and how many run along the head.
fn outline_curved(cols: &[f32], len: f32, r: Vec2, h: f32) -> (Vec<(f32, f32, Vec2)>, usize) {
    let mut head: Vec<(f32, f32, Vec2)> = cols.iter().map(|c| c * len).filter(|x| *x < len - r.x).map(|x| (x, h, Vec2::Y)).collect();
    for j in 0..=10 {
        let (s, c) = (j as f32 * 0.05 * PI).sin_cos();
        head.push((len - r.x + r.x * s, h - r.y * (1.0 - c), Vec2::new(s, c)));
    }
    let n = head.len();
    let foot = head.iter().rev().map(|(x, y, m)| (*x, -*y, Vec2::new(m.x, -m.y)));
    let all = head.iter().copied().chain(foot).collect();
    (all, n)
}

/// The leaves' grid (as `gpu::grid` lays it out: u across, v up, the face; both faces) for a book of
/// this stretch, a board book's (0: any other's, square): the points past its rounded corners are
/// drawn on them, so a page's image is cut to the same outline.
pub(crate) fn grid(stretch: f32) -> Vec<[f32; 4]> {
    let r = corner(stretch) / Vec2::new(PAGE_WIDTH, PAGE_HEIGHT);
    let c = Vec2::new(1.0, 0.5) - r;
    let (cols, rows) = (COLS as usize + 1, ROWS as usize + 1);
    (0..2 * cols * rows)
        .map(|n| {
            let (i, j) = (n % cols, n / cols % rows);
            let p = Vec2::new(i as f32 / COLS as f32, j as f32 / ROWS as f32);
            let d = (Vec2::new(p.x, (p.y - 0.5).abs()) - c) / r;
            let q = if stretch > 0.0 && d.min_element() > 0.0 && d.length() > 1.0 {
                let q = c + d.normalize() * r;
                Vec2::new(q.x, 0.5 + q.y.copysign(p.y - 0.5))
            } else {
                p
            };
            [q.x, q.y, if n < cols * rows { 1.0 } else { -1.0 }, 0.0]
        })
        .collect()
}

/// A board book's blocks' page faces (and a chunk turning's, last: returns how many vertices they
/// are) with their fore-edge corners rounded as its leaves' are, as `mesh::block_faces` draws them
/// square. Its leaves lie straight.
pub(crate) fn rounded_faces(book: &Book, design: &Design, layer_of: &dyn Fn(f32) -> f32, out: &mut Vec<Vertex>) -> u32 {
    rounded(book, design, Some(layer_of), out)
}

/// Their edges, as `mesh::block_edges` draws them square.
pub(crate) fn rounded_edges(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    rounded(book, design, None, out);
}

/// A book's blocks with their corners rounded (a board book's, straight; any other's along their
/// curves): their faces (given the page store's layers), or their edges.
fn rounded(book: &Book, design: &Design, faces: Option<&dyn Fn(f32) -> f32>, out: &mut Vec<Vertex>) -> u32 {
    let h = 0.5 * PAGE_HEIGHT;
    let curved = design.binding != BOARD_BOOK;
    let cols: Vec<f32> = (0..BLOCK_NODES).map(|k| k as f32 / (BLOCK_NODES - 1) as f32).collect();
    // Square corners (a book drawn here for its thumb index alone) round by nothing.
    let r = if design.rounded() { corner(design.stretch) } else { Vec2::ZERO };
    let (path, head) = if curved { outline_curved(&cols, PAGE_WIDTH, r, h) } else { (outline(PAGE_WIDTH, r, h), HEAD) };
    // The run along the head (`head` is within the outline: taken so as not to need a panic's message).
    let along_head = path.get(..head).unwrap_or(&path);
    // A thumb index's notches, once its part is in (`crate::parts::ThumbKit`).
    let kit = crate::parts::thumbs();
    let thumbs = kit.and_then(|k| (k.of)(design, book.leaf_count()));
    let leaves = book.leaf_count();
    let mut chunk = 0;
    for side in 0..3 {
        let start = out.len();
        let b = book.block(side);
        if b.hi <= b.lo {
            continue;
        }
        let left = side == 0;
        // A layer's line from the spine: straight (its ends), or its curve.
        let line = |layer: usize| -> Vec<Vec2> {
            if curved {
                b.layers[layer].to_vec()
            } else {
                vec![b.layers[layer][0], b.layers[layer][BLOCK_NODES - 1]]
            }
        };
        let t = (b.layers[1][BLOCK_NODES - 1] - b.layers[1][0]).normalize_or(Vec2::X);
        if let Some(layer_of) = faces {
            let units = if side == 2 { crate::mesh::CHUNK_UNITS } else { crate::mesh::BLOCK_UNITS };
            for k in 0..2 {
                let (layer, back) = (2 * k, (k == 0) == left);
                let leaf = if back { b.hi - 1 } else { b.lo };
                let (shown, under) = (page_id(leaf, leaves, !back, false), page_id(leaf, leaves, back, false));
                let page = [shown, under, if back { 1.0 } else { 0.0 }, pack_layers(layer_of(shown), layer_of(under))];
                let n = if back { Vec3::new(t.y, 0.0, -t.x) } else { Vec3::new(-t.y, 0.0, t.x) };
                let line = line(layer);
                let (face, s) = if curved { (None, if back { -1.0 } else { 1.0 }) } else { (Some(n), 0.0) };
                let from = out.len();
                band(out, along_head, [&line; 2], [-1.0, 1.0], PAGE_WIDTH, face, s, 0.0, if shown < 0.0 { 0.0 } else { 1.0 }, page, units);
                // A thumb index's first notch through this face's leaf, for the page shader.
                if let Some(t) = &thumbs {
                    let cut = t.first_cut(leaf) as f32;
                    out.iter_mut().skip(from).for_each(|v| v.a2[2] = cut);
                }
            }
        } else {
            let f = 0.125 + 0.875 * ((b.hi - b.lo) as f32 / leaves as f32).clamp(0.0, 1.0);
            let thick = (b.layers[0][0] - b.layers[2][0]).length();
            let occ = if side < 2 { 1.0 - books3d_sim::smoothstep01(book.board_angles()[side] / 0.12) } else { 0.0 };
            // Round the outline (lit as the head and foot are, without their ends' shade), then the
            // spine side: between the layers, the edge texture across the sheets.
            let tex = |l: usize| if left { f - l as f32 * 0.5 * f } else { l as f32 * 0.5 * f };
            let lines = [line(0), line(1), line(2)];
            let n = path.len();
            let v = |k: usize, l: usize| {
                // Past the outline's end: the spine side, foot (`n`) and head (`n + 1`).
                let (x, y, nrm) = path.get(k).copied().unwrap_or((0.0, (2.0 * k.saturating_sub(n) as f32 - 1.0) * h, Vec2::NEG_X));
                let ends = if k < n { PAGE_HEIGHT } else { y + h };
                let ao = [(2 - l) as f32 * 0.5 * thick, x, ends, PAGE_HEIGHT - ends];
                let (p, t) = if curved {
                    along(&lines[l], x / PAGE_WIDTH)
                } else {
                    (b.layers[l][0] + (b.layers[l][BLOCK_NODES - 1] - b.layers[l][0]) * (x / PAGE_WIDTH), t)
                };
                vtx(at(p, y), 0.0, Vec3::new(t.x * nrm.x, nrm.y, t.y * nrm.x), occ, Vec2::new(tex(l), k as f32 / n as f32), ao)
            };
            for l in 0..2 {
                // A thumb index draws the fore-edge itself, round its notches.
                for k in (1..n).chain([n + 1]).filter(|k| thumbs.is_none() || *k != head) {
                    quad(out, v(k - 1, l), v(k, l), v(k - 1, l + 1), v(k, l + 1));
                }
            }
        }
        if side == 2 {
            chunk = (out.len() - start) as u32;
        }
    }
    if let (Some(t), Some(k), None) = (&thumbs, kit, faces) {
        (k.draw)(book, design, t, r.y, out, &mut Vec::new());
    }
    chunk
}

/// A board book's boards: a hardcover's, their fore-edge corners rounded about the leaves' corners'
/// centres (`r`, and the overhang and the square further), the cloth outside, the endpaper inside.
fn rounded_boards(book: &Book, r: Vec2, out: &mut Vec<Vertex>) {
    let len = PAGE_WIDTH + BOARD_OVERHANG;
    let path = outline(len, r + Vec2::new(BOARD_OVERHANG, crate::BOARD_SQUARE), 0.5 * PAGE_HEIGHT + crate::BOARD_SQUARE);
    for side in 0..2 {
        let c = book.cover(side);
        let (inner, outer) = ([c.inner[0], c.inner[COVER_NODES - 1]], [c.outer[0], c.outer[COVER_NODES - 1]]);
        let n = (c.inner[0] - c.outer[0]).normalize_or(Vec2::Y);
        let n = Vec3::new(n.x, 0.0, n.y);
        band(out, &path[..HEAD], [&inner; 2], [-1.0, 1.0], len, Some(n), 0.0, 1.0, 0.0, [0.0; 4], 0.0);
        band(out, &path[..HEAD], [&outer; 2], [-1.0, 1.0], len, Some(-n), 0.0, 4.0 * side as f32, 0.0, [0.0; 4], 0.0);
        band(out, &path, [&inner, &outer], [1.0; 2], len, None, 0.0, 2.0, 0.0, [0.0; 4], 0.0);
    }
}

/// A hardcover's boards with rounded corners (`r`), or a limp cover's (rounded or square), along their
/// curves: the hinge, the board, and a limp cover's droop and yapp, its art stopping at the board's
/// edge (a yapp's leather past it takes the art's edge).
fn curved_boards(book: &Book, r: Option<Vec2>, out: &mut Vec<Vertex>) {
    let start = out.len();
    for side in 0..2 {
        let c = book.cover(side);
        let len: f32 = c.inner.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        let mut cols = vec![0.0];
        let mut s = 0.0;
        for w in c.inner.windows(2) {
            s += (w[1] - w[0]).length();
            cols.push(s / len);
        }
        let over = len - PAGE_WIDTH;
        let r = r.map_or(Vec2::ZERO, |r| r + Vec2::new(over.max(0.0), crate::BOARD_SQUARE));
        let (path, head) = outline_curved(&cols, len, r, 0.5 * PAGE_HEIGHT + crate::BOARD_SQUARE);
        let along_head = path.get(..head).unwrap_or(&path);
        // Inside faces the pages (the front board's inside down, the back's up), the cloth outside.
        let s = if side == 0 { -1.0 } else { 1.0 };
        band(out, along_head, [&c.inner; 2], [-1.0, 1.0], len, None, s, 1.0, 0.0, [0.0; 4], 0.0);
        band(out, along_head, [&c.outer; 2], [-1.0, 1.0], len, None, -s, 4.0 * side as f32, 0.0, [0.0; 4], 0.0);
        band(out, &path, [&c.inner, &c.outer], [1.0; 2], len, None, 0.0, 2.0, 0.0, [0.0; 4], 0.0);
    }
    for v in out.iter_mut().skip(start) {
        v.a2[0] = v.a2[0].min(0.995 * BOARD_U);
    }
}

/// A yapp's head and foot: the leather past the block's head and foot turned in over it as its
/// fore-edge is, as far as its fold there has turned (lying back flatter as the book opens), short of
/// the other cover's, on round the fore-edge's fold to the cover's end, so the head and the fore-edge
/// meet at the corner (rounded by `r` with the cover, as `curved_boards` draws it); and the leather
/// turned in inside both covers past the block's fore-edge, where the endpaper stops.
fn yapp_lips(book: &Book, r: Option<Vec2>, out: &mut Vec<Vertex>) {
    let reach = 0.9 * (book.stack_half() + BOARD_GAP);
    let h = 0.5 * PAGE_HEIGHT + crate::BOARD_SQUARE;
    let open = books3d_sim::smoothstep01(book.cover_progress());
    for (side, kind) in [(0usize, 0.0), (1, 4.0)] {
        let c = book.cover(side);
        let dir = |a: usize, b: usize| (c.outer[b] - c.outer[a]).normalize_or(Vec2::X);
        let (board, flap) = (dir(c.hinge_end, COVER_NODES / 2), dir(COVER_NODES - 3, COVER_NODES - 1));
        let fold = board.angle_to(flap).abs() * (1.0 - 0.7 * open);
        let (fs, fc) = fold.sin_cos();
        let u = |k: usize| Vec2::new(BOARD_U * k as f32 / COVER_NODES as f32, 1.0);
        // Each node's height: the head's, dropping round a rounded corner as the cover's outline does.
        let mut along = [0.0f32; COVER_NODES];
        for k in 1..COVER_NODES {
            along[k] = along[k - 1] + (c.inner[k] - c.inner[k - 1]).length();
        }
        let len = along[COVER_NODES - 1];
        let rc = r.map_or(Vec2::ZERO, |r| r + Vec2::new((len - PAGE_WIDTH).max(0.0), crate::BOARD_SQUARE));
        let y0 = |k: usize| {
            let s = ((along[k] - (len - rc.x)) / rc.x.max(1e-4)).clamp(0.0, 1.0);
            h - rc.y * (1.0 - (1.0 - s * s).max(0.0).sqrt())
        };
        for up in [1.0f32, -1.0] {
            for k in c.hinge_end..COVER_NODES - 1 {
                // Each face of the lip: from its edge of the cover, turned in by the fold, the two a
                // leather's thickness apart across the lip.
                for (face, lift) in [(true, 0.5), (false, -0.5)] {
                    let p = |k: usize| {
                        let (o, i) = (c.outer[k], c.inner[k]);
                        let inward = (i - o).normalize_or(Vec2::Y);
                        let base = if face { o } else { i };
                        let off = lift * books3d_sim::LEATHER;
                        (base, base + inward * (reach * fs - off * fc), up * (y0(k) + off * fs), up * (y0(k) + reach * fc + off * fs))
                    };
                    let ((a0, a1, ya0, ya1), (b0, b1, yb0, yb1)) = (p(k), p(k + 1));
                    let n = Vec3::new(0.0, up * if face { 1.0 } else { -1.0 }, 0.0);
                    let v = |q: Vec2, y: f32, k: usize| vtx(at(q, y), kind, n, 0.0, u(k), [0.0; 4]);
                    quad(out, v(a0, ya0, k), v(b0, yb0, k + 1), v(a1, ya1, k), v(b1, yb1, k + 1));
                }
            }
        }
        // The turn-in: leather inside, from the block's edge round the fold to the flap's end.
        let hc = 0.5 * PAGE_HEIGHT + crate::BOARD_SQUARE - 0.02;
        for k in 13..COVER_NODES - 2 {
            let lay = |k: usize| {
                let n = (c.inner[k] - c.outer[k]).normalize_or(Vec2::Y);
                (c.inner[k] + n * 0.006, Vec3::new(n.x, 0.0, n.y))
            };
            let ((p, m), (q, n)) = (lay(k), lay(k + 1));
            let v = |p: Vec2, n: Vec3, y: f32, k: usize| vtx(at(p, y), kind, n, 0.0, u(k), [0.0; 4]);
            quad(out, v(p, m, -hc, k), v(q, n, -hc, k + 1), v(p, m, hc, k), v(q, n, hc, k + 1));
        }
    }
}

/// A board book's leaves in the air: each live leaf's rim (round its fore-edge, head and foot, the
/// corners rounded by `r`) as thick as a leaf's share of the block, in the paper's colour, a little
/// darker, so a turning page reads as card. Its faces are the leaf's own, printed, between them.
fn board_leaves(book: &Book, paper: [f32; 3], r: Vec2, out: &mut Vec<Vertex>) {
    let half = 0.46 * book.leaf_step();
    let edge = [0.86 * paper[0], 0.85 * paper[1], 0.82 * paper[2], 0.0];
    if !book.leaves_shown() {
        return;
    }
    let path = outline(PAGE_WIDTH, r, 0.5 * PAGE_HEIGHT);
    for l in book.live().iter().filter(|l| l.visible() && l.leaf > 0 && l.leaf + 1 < book.leaf_count()) {
        let (a, b) = (l.nodes[0], l.nodes[NODES - 1]);
        let t = (b - a).normalize_or(Vec2::X);
        let up = Vec2::new(-t.y, t.x) * half;
        band(out, &path, [&[a - up, b - up], &[a + up, b + up]], [1.0; 2], PAGE_WIDTH, None, 0.0, DETAIL, 0.0, edge, 0.0);
    }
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

/// A ribbon bookmark: from the head of the spine down the gutter of the page it marks (the reading
/// position, or `place`: the front of that leaf, wherever it lies) and out past the foot, where its
/// tail hangs, swinging a little as the cursor pushes the book. Across, it follows the page's curve
/// into the gutter, a little off it (clear of the leaves' depth bias, which draws them over what lies
/// on them), its colour deepening toward its edges as a ribbon's satin rounds into them; `slot` of
/// them at one place lie side by side out from the gutter. Inside a block only its tail shows.
fn ribbon(book: &Book, packed: f32, place: Option<usize>, slot: usize, out: &mut Vec<Vertex>) {
    let Some(page) = (match place {
        None => Some(open_page(book)),
        Some(p) => leaf_front(book, p),
    }) else {
        return;
    };
    // A point `s` across the page from the spine, and the page's normal there (toward the reader).
    let seg = PAGE_WIDTH / (page.len() - 1) as f32;
    let on = |s: f32, lift: f32| {
        let k = ((s / seg) as usize).min(page.len() - 2);
        let f = s / seg - k as f32;
        let t = (page[k + 1] - page[k]).normalize_or(Vec2::X);
        page[k].lerp(page[k + 1], f) + Vec2::new(-t.y, t.x) * lift
    };
    let h = 0.5 * PAGE_HEIGHT;
    // The tail swings with the cursor's push, and falls back behind the book; side by side, each a
    // little apart.
    let k = slot as f32;
    let swing = 2.2 * (book.pushed() - book.progress()).clamp(-0.3, 0.3) * (1.0 + 0.2 * k);
    let c = colour(packed);
    let (lift, width) = (0.075, RIBBON_WIDTH);
    let at = RIBBON_AT + k * RIBBON_STEP;
    {
        // Across: three points on the page's curve; down: from the head to the foot, then the tail.
        let across: [Vec2; 3] = std::array::from_fn(|i| on(at + (i as f32 - 1.0) * 0.5 * width, lift));
        let mid = across[1];
        let mut rows: Vec<(f32, Vec3)> = vec![(h + 0.05, Vec3::ZERO), (-h, Vec3::ZERO)];
        if book.cover_progress() > 0.5 {
            let tail = RIBBON_TAIL * (1.0 - 0.07 * k);
            for j in 1..=6 {
                let t = j as f32 / 6.0;
                rows.push((-h, Vec3::new(swing * t * t, -t * tail, -0.5 * t * t)));
            }
        } else {
            // Shut, the book stands on its foot: the tail comes out level with the boards' foot and
            // lies along the surface, out past the spine, never below the book.
            let foot = -crate::BOARD_SQUARE + 0.02;
            rows.push((-h, Vec3::new(0.0, foot, 0.0)));
            rows.push((-h, Vec3::new(-RIBBON_REST - 0.3 * k, foot, 0.0)));
        }
        let point = |i: usize, (y, d): (f32, Vec3)| {
            // The tail hangs flat (as the middle of the band at the foot), the rest lies on the page.
            let p = if d == Vec3::ZERO { across[i] } else { mid + (across[i] - mid).normalize_or(Vec2::X) * (i as f32 - 1.0).abs() * 0.5 * width };
            Vec3::new(p.x, y, p.y) + d
        };
        let mut along = 0.0;
        for w in rows.windows(2) {
            let l = (point(1, w[1]) - point(1, w[0])).length();
            for i in 0..2 {
                let nrm = |p: Vec3, q: Vec3, r: Vec3| (q - p).cross(r - p).normalize_or(Vec3::Z);
                let (a, b, cc, d) = (point(i, w[0]), point(i + 1, w[0]), point(i, w[1]), point(i + 1, w[1]));
                let nm = nrm(a, cc, b);
                let v = |p: Vec3, u: f32, s: f32| {
                    let k = 1.0 - 0.3 * (2.0 * u - 1.0).abs();
                    vtx(p, DETAIL, nm, 0.0, Vec2::new(u, s * 0.1), [c[0] * k, c[1] * k, c[2] * k, 0.0])
                };
                quad(
                    out,
                    v(a, i as f32 * 0.5, along),
                    v(b, (i + 1) as f32 * 0.5, along),
                    v(cc, i as f32 * 0.5, along + l),
                    v(d, (i + 1) as f32 * 0.5, along + l),
                );
            }
            along += l;
        }
    }
}

/// The page the book is open at: the right page at the reading position (a live leaf, else the right
/// block's top, else the left's, reversed), or between the leaves where a shut book is open.
fn open_page(book: &Book) -> Vec<Vec2> {
    let split = book.split();
    let n = book.leaf_step();
    let live = book.leaves_shown().then(|| book.live().iter().find(|l| l.leaf == split && l.visible())).flatten();
    let (right, left) = (book.block(1), book.block(0));
    let open = book.blocks_mode() != Blocks::Halves;
    if let Some(l) = live {
        l.nodes.to_vec()
    } else if open && right.hi > right.lo && right.lo == split {
        right.layers[0].to_vec()
    } else if open && left.hi > left.lo && left.hi == split {
        left.layers[0].to_vec()
    } else {
        let z = ((book.leaf_count() as f32 - 1.0) * 0.5 - split as f32 + 0.5) * n;
        vec![Vec2::new(0.0, z), Vec2::new(PAGE_WIDTH, z)]
    }
}

/// Where the front of leaf `p` lies this frame, from the spine to the fore-edge: a live leaf's, or
/// between the layers of the block it is in (none while it is hidden).
fn leaf_front(book: &Book, p: usize) -> Option<Vec<Vec2>> {
    if let Some(l) = book.live().iter().find(|l| l.leaf == p) {
        return (l.visible() && book.leaves_shown()).then(|| l.nodes.to_vec());
    }
    (0..3).find_map(|side| {
        let b = book.block(side);
        if b.hi <= b.lo || p < b.lo || p > b.hi {
            return None;
        }
        // The left block lies turned over: its top is the front of its last leaf's next.
        let f = if side == 0 { b.hi - p } else { p - b.lo } as f32 / (b.hi - b.lo) as f32;
        let (a, c, t) = if f < 0.5 { (0, 1, 2.0 * f) } else { (1, 2, 2.0 * f - 1.0) };
        Some((0..BLOCK_NODES).map(|k| b.layers[a][k].lerp(b.layers[c][k], t)).collect())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use books3d_sim::Params;

    fn design(d: [f32; 8]) -> Design {
        Design { details: [d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7], 0.0], ..Design::default() }
    }

    #[test]
    fn a_top_bound_book_turns_a_quarter_clockwise_on_screen_about_its_axis() {
        let at = Vec3::new(2.0, -1.0, 7.0);
        let (view, turn) = turn(at, 1.0);
        // Right of the axis goes below it, at any depth; the turn alone turns normals.
        let p = view.transform_point3(Vec3::new(3.0, -1.0, -20.0));
        assert!((p - Vec3::new(2.0, -2.0, -20.0)).length() < 1e-5, "{p}");
        assert!((turn.transform_vector3(Vec3::X) - Vec3::NEG_Y).length() < 1e-6);
        // None of it: as it is.
        let (none, _) = super::turn(at, 0.0);
        assert!(none.abs_diff_eq(glam::Mat4::IDENTITY, 1e-6));
    }

    #[test]
    fn a_jacket_wraps_the_boards_and_spine_and_folds_its_flaps_inside() {
        let book = Book::new(40, 1, 1.0, Params::default());
        let mut out = Vec::new();
        append(&book, &design([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0]), &mut out);
        assert!(!out.is_empty() && out.iter().all(|v| v.a3[3] == 1.0));
        // The cloth shows at head and foot: the jacket is shorter than the boards.
        let top = out.iter().map(|v| v.a0[1]).fold(f32::MIN, f32::max);
        assert!(top < 0.5 * PAGE_HEIGHT + crate::BOARD_SQUARE - 0.05);
        // Front, spine and back: art kinds; the front's flap reaches back inside the board.
        for kind in [0.0, 4.0, 5.0] {
            assert!(out.iter().any(|v| v.a0[3] == kind));
        }
        // A paperback has no jacket.
        let mut p = Book::new(40, 1, 1.0, Params::default());
        p.set_binding(books3d_sim::Binding::Paperback);
        let mut none = Vec::new();
        jacket_only(&p, &mut none);
        assert!(none.iter().all(|v| v.a3[3] != 1.0));
    }

    fn jacket_only(book: &Book, out: &mut Vec<Vertex>) {
        append(book, &Design { binding: PAPERBACK, details: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0], ..Design::default() }, out);
    }

    #[test]
    fn a_board_books_blocks_and_boards_round_their_fore_edge_corners() {
        let mut book = Book::new(10, 4, 1.2, Params::default());
        book.set_binding(books3d_sim::Binding::Board);
        book.set_bound(Some(&books3d_sim::BOARDS));
        book.step(1.0 / 60.0, 16.0);
        let design = Design { binding: BOARD_BOOK, ..Design::default() };
        // Nothing lies past the rounded outline, in the leaf's plane (the faces' and boards' uv, the
        // edges' x along in their extra): a corner's centre, the corner's radius from it (the boards'
        // the further by their overhang and square).
        let r = BOARD_CORNER;
        let c = Vec2::new(PAGE_WIDTH - r, 0.5 * PAGE_HEIGHT - r);
        let within = |p: Vec2, past: f32| {
            let d = Vec2::new(p.x, p.y.abs()) - c;
            d.x <= 1e-4 || d.y <= 1e-4 || d.length() <= r + past + 1e-4
        };
        let plane = |v: &Vertex| Vec2::new(v.a2[0] * PAGE_WIDTH, (v.a2[1] - 0.5) * PAGE_HEIGHT);
        let (mut faces, mut edges, mut boards) = (Vec::new(), Vec::new(), Vec::new());
        rounded_faces(&book, &design, &|_| -1.0, &mut faces);
        rounded_edges(&book, &design, &mut edges);
        append(&book, &design, &mut boards);
        assert!(!faces.is_empty() && !edges.is_empty() && !boards.is_empty());
        assert!(faces.iter().all(|v| within(plane(v), 0.0)));
        assert!(edges.iter().all(|v| within(Vec2::new(v.a3[1], v.a0[1]), 0.0)));
        assert!(boards.iter().filter(|v| v.a0[3] != DETAIL).all(|v| within(plane(v), crate::BOARD_SQUARE)));
        // It reaches the fore-edge and the head, short of the corner itself.
        assert!(faces.iter().any(|v| (plane(v).x - PAGE_WIDTH).abs() < 1e-4) && faces.iter().any(|v| (plane(v).y - 0.5 * PAGE_HEIGHT).abs() < 1e-4));
        assert!(!faces.iter().any(|v| (plane(v).x - PAGE_WIDTH).abs() < 1e-4 && plane(v).y.abs() > c.y + 1e-3));
    }

    #[test]
    fn a_hardcovers_rounded_corners_follow_its_curved_blocks_and_boards_and_a_yapp_turns_in() {
        let mut book = Book::new(40, 12, 1.0, Params::default());
        book.set_bound(Some(&books3d_sim::YAPP));
        for _ in 0..240 {
            book.step(1.0 / 60.0, 16.0);
        }
        let mut more = crate::MORE;
        more[5..8].copy_from_slice(&[1.0, 1.0, 1.0]);
        let design = Design { more, ..Design::default() };
        assert!(design.rounded() && design.needs(crate::Part::Binding));
        let r = BOARD_CORNER;
        let c = Vec2::new(PAGE_WIDTH - r, 0.5 * PAGE_HEIGHT - r);
        let within = |p: Vec2| {
            let d = Vec2::new(p.x, p.y.abs()) - c;
            d.x <= 1e-3 || d.y <= 1e-3 || d.length() <= r + 1e-3
        };
        let plane = |v: &Vertex| Vec2::new(v.a2[0] * PAGE_WIDTH, (v.a2[1] - 0.5) * PAGE_HEIGHT);
        let (mut faces, mut edges, mut boards) = (Vec::new(), Vec::new(), Vec::new());
        rounded_faces(&book, &design, &|_| -1.0, &mut faces);
        rounded_edges(&book, &design, &mut edges);
        append(&book, &design, &mut boards);
        assert!(faces.iter().all(|v| within(plane(v))) && !edges.is_empty());
        // The faces follow the blocks' curves: a face point lies on its layer, not on its chord.
        let on_curve = |p: Vec2| (0..2).any(|side| book.block(side).layers.iter().flatten().any(|q| (p - *q).length() < 0.2));
        assert!(faces.iter().all(|v| on_curve(Vec2::new(v.a0[0], v.a0[2]))));
        // The boards are drawn (rounded, along the leather's curve), and the yapp turns in at head and
        // foot past the boards' square.
        assert!(boards.iter().any(|v| v.a0[3] == 4.0) && boards.iter().any(|v| v.a0[3] == 1.0));
        assert!(boards.iter().any(|v| v.a0[1] > 0.5 * PAGE_HEIGHT + crate::BOARD_SQUARE + 0.1));
    }

    #[test]
    fn a_square_grid_is_the_renderers_and_a_board_books_is_cut_round_at_its_corners() {
        assert_eq!(grid(0.0), crate::gpu::grid().0);
        let r = Vec2::new(BOARD_CORNER / PAGE_WIDTH, BOARD_CORNER / PAGE_HEIGHT);
        let c = Vec2::new(1.0, 0.5) - r;
        let g = grid(1.0);
        assert_eq!(g.len(), crate::gpu::grid().0.len());
        for p in &g {
            let d = (Vec2::new(p[0], (p[1] - 0.5).abs()) - c) / r;
            assert!(d.min_element() <= 0.0 || d.length() <= 1.0 + 1e-4, "{p:?}");
        }
        // The fore-edge's corner itself is now on the arc, half way round.
        let corner = g[(ROWS as usize + 1) * (COLS as usize + 1) - 1];
        assert!((corner[0] - (c.x + r.x * 0.5f32.sqrt())).abs() < 1e-4, "{corner:?}");
    }

    #[test]
    fn a_thread_bound_books_thread_wraps_its_spine_edge_and_head_and_foot_through_four_holes() {
        let mut book = Book::new(40, 1, 0.5, Params::default());
        book.set_binding(books3d_sim::Binding::Stab);
        book.set_open(false);
        for _ in 0..240 {
            book.step(1.0 / 60.0, 16.0);
        }
        let silk = 0x00ab_cdef as f32 + 1.0;
        let design = Design { binding: STAB, details: [0.0, 0.0, 0.0, 0.0, 0.0, silk, 1.0, 0.0, 0.0], ..Design::default() };
        let mut out = Vec::new();
        append(&book, &design, &mut out);
        let thread: Vec<Vec3> = out.iter().filter(|v| (v.a3[0] - 0xab as f32 / 255.0).abs() < 1e-6).map(|v| Vec3::from_slice(&v.a0[..3])).collect();
        assert!(!thread.is_empty());
        // Shut, the covers lie either side of the block: the thread lies on both, never inside it,
        // reaches round the spine edge (past x 0), stays by the spine, and goes round head and foot.
        let half = book.stack_half();
        assert!(thread.iter().all(|p| p.z.abs() >= half - 0.05 || p.x < 0.0 || p.y.abs() > 0.5 * PAGE_HEIGHT), "inside the block");
        assert!(thread.iter().any(|p| p.x < 0.0) && thread.iter().all(|p| p.x < STITCH_IN + 2.0 * THREAD));
        assert!(thread.iter().any(|p| p.y > 0.5 * PAGE_HEIGHT) && thread.iter().any(|p| p.y < -0.5 * PAGE_HEIGHT));
        assert!(thread.iter().any(|p| p.z > half) && thread.iter().any(|p| p.z < -half));
        // Four holes, the end ones `STITCH_END` from the head and foot as drawn, the middle two
        // splitting the span between them in thirds.
        for stretch in [1.0, 1.3] {
            let ys = stitch_heights(stretch);
            assert!(((0.5 * PAGE_HEIGHT - ys[3]) * stretch - STITCH_END).abs() < 1e-4 && (ys[0] + ys[3]).abs() < 1e-5);
            assert!((ys[2] - ys[1] - (ys[3] - ys[2])).abs() < 1e-4);
        }
        // Its fore-edges are folds, standing out past the block's cut edge; no headbands.
        let paper = design.paper;
        let folds = out.iter().filter(|v| (v.a3[0] - 0.97 * paper[0]).abs() < 1e-6 && v.a0[3] == DETAIL);
        assert!(folds.clone().count() > 0 && folds.clone().all(|v| v.a0[0] > PAGE_WIDTH - 0.1));
        assert!(!out.iter().any(|v| v.a3[3] == 1.0));
    }

    #[test]
    fn an_accordions_strip_folds_at_both_edges_between_boards_and_draws_no_coil() {
        let mut book = Book::new(30, 10, 0.8, Params::default());
        book.set_binding(books3d_sim::Binding::Accordion);
        book.set_bound(Some(&books3d_sim::ACCORDION));
        for _ in 0..240 {
            book.step(1.0 / 60.0, 16.0);
        }
        let design = Design { binding: ACCORDION, ..Design::default() };
        let mut out = Vec::new();
        append(&book, &design, &mut out);
        let paper = design.paper;
        // Across the spread in the world, the page frame's turn with the reading taken off.
        let rot = Vec2::from_angle(book.frame_yaw());
        let folds: Vec<f32> = out
            .iter()
            .filter(|v| (v.a3[0] - 0.97 * paper[0]).abs() < 1e-6 && v.a0[3] == DETAIL)
            .map(|v| rot.rotate(Vec2::new(v.a0[0], v.a0[2])).x.abs())
            .collect();
        // The strip's folds stand out at the fore-edges and at the spine edge, open on both sides.
        assert!(folds.iter().any(|x| *x > PAGE_WIDTH - 0.1), "fore-edge folds");
        assert!(folds.iter().any(|x| *x < 0.2), "spine-edge folds");
        // Its boards over the first and last leaves, the art outside (kinds 0 and 4); no wire, no thread.
        assert!(out.iter().any(|v| v.a0[3] == 0.0) && out.iter().any(|v| v.a0[3] == 4.0));
        assert!(!out.iter().any(|v| v.a3[..3] == STEEL[..3] || v.a3[..3] == SILK[..]));
        // Shut (here from its first opening), the boards lie flat over the block, not where the
        // hidden leaves were left standing.
        let mut shut = Book::new(22, 1, 0.8, Params::default());
        shut.set_binding(books3d_sim::Binding::Accordion);
        shut.set_bound(Some(&books3d_sim::ACCORDION));
        shut.set_open(false);
        for _ in 0..300 {
            shut.step(1.0 / 60.0, 16.0);
        }
        let mut out = Vec::new();
        append(&shut, &design, &mut out);
        let half = shut.stack_half();
        let front: Vec<f32> = out.iter().filter(|v| v.a0[3] == 0.0).map(|v| v.a0[2]).collect();
        assert!(!front.is_empty() && front.iter().all(|z| *z > half - 0.2 && *z < half + 0.4), "{front:?}");
    }

    #[test]
    fn an_accordions_strip_pulls_out_flat_into_a_frieze_and_turns_over() {
        let mut book = Book::new(22, 10, 0.8, Params::default());
        book.set_binding(books3d_sim::Binding::Accordion);
        book.set_bound(Some(&books3d_sim::ACCORDION));
        for _ in 0..240 {
            book.step(1.0 / 60.0, 16.0);
        }
        let m = 2 * (22 - 2);
        let at = |u: f32, t: f32| {
            let mut out = Vec::new();
            frieze(&book, &Design { binding: ACCORDION, strip: [u, t, 1.0, 0.0, 1.15], ..Design::default() }, &|_| -1.0, &mut out);
            out
        };
        // Every panel's two faces: its obverse the pages turning reads, its reverse after them.
        let flat = at(1.0, 0.0);
        assert_eq!(flat.len(), 2 * m * 6);
        let ids: std::collections::BTreeSet<i32> = flat.iter().map(|v| v.a3[0] as i32).collect();
        assert_eq!(ids.into_iter().collect::<Vec<_>>(), (3..3 + 2 * m as i32).collect::<Vec<_>>());
        // Flat: level, centred, one panel after another, about as wide as an open book.
        let rot = Vec2::from_angle(book.frame_yaw());
        let xz: Vec<Vec2> = flat.iter().map(|v| rot.rotate(Vec2::new(v.a0[0], v.a0[2]))).collect();
        let (lo, hi) = xz.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        assert!((lo + hi).abs() < 0.1 && (hi - lo - 2.3 * PAGE_WIDTH).abs() < 0.2, "{lo} {hi}");
        assert!(xz.iter().all(|p| p.y.abs() < 0.02));
        // Just pulled, the spread lies flat and the rest is still folded: much narrower than flat.
        let start: Vec<f32> = at(0.02, 0.0).iter().map(|v| rot.rotate(Vec2::new(v.a0[0], v.a0[2])).x).collect();
        let span = start.iter().fold(f32::MIN, |a, x| a.max(*x)) - start.iter().fold(f32::MAX, |a, x| a.min(*x));
        assert!(span < 3.0 * PAGE_WIDTH, "{span}");
        // Turned over, the reverse faces the reader: its normals point the way the obverse's did.
        let over = at(1.0, 1.0);
        let n = |out: &[Vertex], back: bool| out.iter().find(|v| (v.a3[0] as usize >= 3 + m) == back).map(|v| rot.rotate(Vec2::new(v.a1[0], v.a1[2])).y);
        assert!(n(&flat, false).expect("obverse") > 0.9 && n(&over, true).expect("reverse") > 0.9);
    }

    #[test]
    fn several_ribbons_lie_side_by_side_at_the_open_page_or_each_at_its_own_place() {
        let book = Book::new(60, 10, 1.0, Params::default());
        let red = 0x8a_1c2b as f32 + 1.0;
        let (gold, blue) = (0xc9_a24a as f32 + 1.0, 0x1f_3a5f as f32 + 1.0);
        let with = |v: [f32; 5]| {
            let mut more = crate::MORE;
            more[..5].copy_from_slice(&v);
            let mut out = Vec::new();
            append(&book, &Design { details: [0.0, 0.0, 0.0, 0.0, red, 0.0, 1.0, 0.0, 0.0], more, ..Design::default() }, &mut out);
            out
        };
        // A ribbon's vertices: its colour, deepened toward its edges by one factor on every channel.
        let tinted = |out: &[Vertex], packed: f32| {
            let c = colour(packed);
            let of = |v: &Vertex| (0..3).map(|i| v.a3[i] / c[i]).collect::<Vec<_>>();
            out.iter()
                .filter(|v| v.a0[3] == DETAIL && of(v).iter().all(|k| (k - of(v)[0]).abs() < 1e-4))
                .map(|v| Vec3::from_slice(&v.a0[..3]))
                .collect::<Vec<_>>()
        };
        let one = with([0.0; 5]);
        // Three at the open page: side by side out from the gutter, the first where a lone ribbon lies.
        let three = with([gold, blue, 0.0, 0.0, 0.0]);
        let mean_x = |pts: &[Vec3]| {
            let on: Vec<f32> = pts.iter().filter(|p| p.y > -0.5 * PAGE_HEIGHT).map(|p| p.x).collect();
            on.iter().sum::<f32>() / on.len().max(1) as f32
        };
        let (r1, r3) = (tinted(&one, red), tinted(&three, red));
        assert!(r1 == r3, "the first ribbon is drawn as a lone one");
        let (g, b) = (tinted(&three, gold), tinted(&three, blue));
        assert!(!g.is_empty() && !b.is_empty());
        assert!(mean_x(&r3) < mean_x(&g) && mean_x(&g) < mean_x(&b), "{} {} {}", mean_x(&r3), mean_x(&g), mean_x(&b));
        // Placed deeper in the right-hand block (leaves 30 and 50): each lies at its leaf's depth, under
        // the open page, its tail hanging out of the foot.
        let spread = with([gold, blue, 0.0, 31.0, 51.0]);
        let depth = |pts: &[Vec3]| pts.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        let (g, b) = (tinted(&spread, gold), tinted(&spread, blue));
        assert!(depth(&r1) > depth(&g) && depth(&g) > depth(&b), "{} {} {}", depth(&r1), depth(&g), depth(&b));
        assert!(g.iter().any(|p| p.y < -0.5 * PAGE_HEIGHT - 3.0) && b.iter().any(|p| p.y < -0.5 * PAGE_HEIGHT - 3.0));
        // A place on the left-hand side lies there, under its pages.
        let left = with([gold, 0.0, 0.0, 4.0, 0.0]);
        let g = tinted(&left, gold);
        assert!(!g.is_empty() && mean_x(&g) < mean_x(&r1) - 0.3, "{}", mean_x(&g));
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
        append(&book, &design([0.0, 0.0, 0.0, 0.0, 0x8a_1c2b as f32 + 1.0, 0.0, 1.0, 0.0]), &mut out);
        let ys: Vec<f32> = out.iter().map(|v| v.a0[1]).collect();
        let h = 0.5 * PAGE_HEIGHT;
        assert!(ys.iter().any(|y| *y > h) && ys.iter().any(|y| *y < -h - 3.0), "lowest {}", ys.iter().copied().fold(f32::MAX, f32::min));
        // Its colour, in the vertices, as sRGB.
        assert!((out.iter().map(|v| v.a3[0]).fold(0.0, f32::max) - 0x8a as f32 / 255.0).abs() < 1e-6);
        let mut bands = Vec::new();
        append(&book, &design([0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0]), &mut bands);
        assert!(bands.iter().any(|v| v.a0[1] > h - 0.2) && bands.iter().any(|v| v.a0[1] < -h + 0.2));
        assert!(bands.iter().all(|v| v.a0[1].abs() > h - 2.0 * BAND));
    }
}
