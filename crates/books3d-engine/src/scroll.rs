//! A scroll (`binding: "scroll"`), in the `scroll` part: one long sheet rolled on two wooden rollers,
//! read by rolling it along. The physics is a paperback's, its leaves never drawn: the sheet's place is
//! how far over its leaves have gone (every leaf before the window, and the share of a turn each live
//! leaf has made, or the reading position sliding while leaves turn together), two pages to a leaf, so
//! a drag, a key, `next()` or `goTo()` rolls it as it would turn a page. What shows between the rollers
//! is the two pages a spread would show, flat, the sheet coming off one roller and onto the other, each
//! roller as thick as the sheet wound on it; shut, the two rollers lie together.

use crate::mesh::{at, pack_layers, quad, vtx, Vertex, BLOCK_UNITS};
use crate::Design;
use books3d_sim::{Book, PAGE_HEIGHT, PAGE_WIDTH};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

/// A roller's bare rod, and how much each page wound on it adds to its radius (as its square root).
const ROD: f32 = 0.3;
const WOUND: f32 = 0.11;
/// The rollers' handles past the sheet's head and foot: a disc that keeps the sheet true, a shaft, a
/// knob.
const DISC: f32 = 0.42;
const SHAFT: f32 = 1.5;
const KNOB: f32 = 0.34;

/// Where the sheet is: how many leaves' worth of it has gone onto the left roller.
pub(crate) fn place(book: &Book) -> f32 {
    if book.chunk().is_some() {
        return book.split_f();
    }
    let live = book.live();
    let first = live.first().map_or(book.split(), |l| l.leaf);
    first as f32 + live.iter().map(|l| (l.render_angle / PI).clamp(0.0, 1.0)).sum::<f32>()
}

/// A point on the sheet's left or right page, `x` across its image from its left and `y` up the page
/// frame, where it lies between the rollers at rest (none while it rolls: the text over the pages
/// waits for it).
pub(crate) fn page_point(book: &Book, left: bool, x: f32, y: f32) -> Option<Vec3> {
    let s = place(book);
    if (s - s.round()).abs() > 1e-3 {
        return None;
    }
    let w = PAGE_WIDTH * books3d_sim::smoothstep01(book.cover_progress());
    let x = if left { x - 1.0 } else { x } * w;
    Some(at(Vec2::from_angle(-book.frame_yaw()).rotate(Vec2::new(x, 0.0)), y))
}

/// A scroll's blocks' faces: its sheet in their place (no turning chunk's: returns 0), as
/// `mesh::block_faces` draws a book's.
pub(crate) fn faces(book: &Book, _: &Design, layer_of: &dyn Fn(f32) -> f32, out: &mut Vec<Vertex>) -> u32 {
    sheet(book, layer_of, out);
    0
}

/// A scroll's blocks' edges: none.
pub(crate) fn edges(_: &Book, _: &Design, _: &mut Vec<Vertex>) -> u32 {
    0
}

/// The sheet between the rollers (page faces, for the page shader: each content page's part of it,
/// with its layer in the page store).
pub(crate) fn sheet(book: &Book, layer_of: &dyn Fn(f32) -> f32, out: &mut Vec<Vertex>) {
    let pages = 2 * (book.leaf_count() - 2);
    let s = place(book);
    let open = books3d_sim::smoothstep01(book.cover_progress());
    let w = PAGE_WIDTH * open;
    // The window's left edge, in pages along the sheet (content page `c` runs from `c` to `c + 1`):
    // the pages a spread at `s` shows.
    let x0 = 2.0 * s - 3.0;
    let rot = Vec2::from_angle(-book.frame_yaw());
    let n = rot.rotate(Vec2::Y);
    let normal = Vec3::new(n.x, 0.0, n.y);
    if w > 1e-3 {
        let (lo, hi) = (x0.floor().max(0.0) as usize, ((x0 + 2.0).ceil().max(0.0) as usize).min(pages));
        for c in lo..hi {
            let (a, b) = ((c as f32).max(x0), ((c + 1) as f32).min(x0 + 2.0));
            if b <= a {
                continue;
            }
            let id = c as f32 + 3.0;
            let page = [id, -1.0, 0.0, pack_layers(layer_of(id), -1.0)];
            let v = |p: f32, up: bool| {
                let x = (p - x0 - 1.0) * w;
                // (A bleed scale of −1: one sheet, no gutter or edge between its pages.)
                let mut v = vtx(
                    at(rot.rotate(Vec2::new(x, 0.0)), if up { 0.5 * PAGE_HEIGHT } else { -0.5 * PAGE_HEIGHT }),
                    0.0,
                    normal,
                    -1.0,
                    Vec2::new(p - c as f32, if up { 1.0 } else { 0.0 }),
                    page,
                );
                v.a2[3] = BLOCK_UNITS;
                v
            };
            quad(out, v(a, false), v(b, false), v(a, true), v(b, true));
        }
    }
}

/// The rollers: each a roll of the sheet wound on it (as thick as what is wound there) round a wooden
/// rod whose handles stand out past the head and the foot, in the design's cover colour.
pub(crate) fn rollers(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    let pages = 2.0 * (book.leaf_count() as f32 - 2.0);
    let x0 = 2.0 * place(book) - 3.0;
    let open = books3d_sim::smoothstep01(book.cover_progress());
    let w = PAGE_WIDTH * open;
    let rot = Vec2::from_angle(-book.frame_yaw());
    let p = design.paper;
    let paper = [0.96 * p[0], 0.95 * p[1], 0.92 * p[2], 0.0];
    let edge = [0.86 * p[0], 0.84 * p[1], 0.8 * p[2], 0.0];
    let c = design.cover;
    let wood = [c[0], c[1], c[2], 0.0];
    let ring = ring();
    // (`max` and `min`, not `clamp`, whose panic would bring float formatting into the part.)
    for (side, wound) in [(-1.0f32, x0.max(0.0).min(pages)), (1.0, (pages - x0 - 2.0).max(0.0).min(pages))] {
        let r = ROD + WOUND * wound.sqrt();
        let centre = Vec2::new(side * (w + r), 0.0);
        let h = 0.5 * PAGE_HEIGHT;
        // The roll of sheet: round, and its ends showing the sheet's turns.
        cylinder(out, &ring, &rot, centre, r, -h, h, paper);
        disc(out, &ring, &rot, centre, r, h, 1.0, edge);
        disc(out, &ring, &rot, centre, r, -h, -1.0, edge);
        // The rod: discs at the sheet's head and foot, the shafts, the knobs.
        for end in [1.0f32, -1.0] {
            let y = end * h;
            cylinder(out, &ring, &rot, centre, r + DISC, y, y + end * 0.14, wood);
            disc(out, &ring, &rot, centre, r + DISC, y + end * 0.14, end, wood);
            disc(out, &ring, &rot, centre, r + DISC, y, -end, wood);
            cylinder(out, &ring, &rot, centre, ROD * 0.8, y + end * 0.14, y + end * SHAFT, wood);
            cylinder(out, &ring, &rot, centre, KNOB, y + end * SHAFT, y + end * (SHAFT + 0.5), wood);
            disc(out, &ring, &rot, centre, KNOB, y + end * (SHAFT + 0.5), end, wood);
        }
    }
}

/// Points round a circle of radius 1, `AROUND` steps and the first again (made once a frame: the
/// sines are code, kept out of the loops).
const AROUND: usize = 20;
#[inline(never)]
fn ring() -> [Vec2; AROUND + 1] {
    std::array::from_fn(|k| Vec2::from_angle(2.0 * PI * k as f32 / AROUND as f32))
}

/// A cylinder about the axis up through `centre` (the page frame's x and z, turned by `rot`), `r`
/// round, from `y0` to `y1`.
#[expect(clippy::too_many_arguments, reason = "one cylinder for the rolls and every part of the rods")]
#[inline(never)]
fn cylinder(out: &mut Vec<Vertex>, ring: &[Vec2], rot: &Vec2, centre: Vec2, r: f32, y0: f32, y1: f32, c: [f32; 4]) {
    let p = |k: usize, y: f32| {
        let n = rot.rotate(ring[k]);
        vtx(at(rot.rotate(centre + ring[k] * r), y), 6.0, Vec3::new(n.x, 0.0, n.y), 0.0, Vec2::ZERO, c)
    };
    for k in 0..AROUND {
        quad(out, p(k, y0), p(k + 1, y0), p(k, y1), p(k + 1, y1));
    }
}

/// A disc `r` round at height `y` facing up (`up` 1) or down (−1).
#[expect(clippy::too_many_arguments, reason = "as `cylinder`")]
#[inline(never)]
fn disc(out: &mut Vec<Vertex>, ring: &[Vec2], rot: &Vec2, centre: Vec2, r: f32, y: f32, up: f32, c: [f32; 4]) {
    let n = Vec3::new(0.0, up, 0.0);
    let p = |q: Vec2| vtx(at(rot.rotate(q), y), 6.0, n, 0.0, Vec2::ZERO, c);
    for k in 0..AROUND {
        out.extend_from_slice(&[p(centre), p(centre + ring[k] * r), p(centre + ring[k + 1] * r)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use books3d_sim::Params;

    fn scroll(split: usize, open: bool) -> Book {
        let mut b = Book::new(42, split, 1.0, Params::default());
        b.set_binding(books3d_sim::Binding::Paperback);
        b.set_instant(true);
        b.set_open(open);
        b.step(1.0 / 60.0, 16.0);
        b
    }

    #[test]
    fn the_sheet_shows_the_spread_flat_and_rolls_on_as_a_leaf_turns() {
        let book = scroll(10, true);
        assert!((place(&book) - 10.0).abs() < 1e-4);
        let mut out = Vec::new();
        sheet(&book, &|_| -1.0, &mut out);
        // The spread at 10: content pages 17 and 18 (ids 20, 21), side by side, two pages wide, flat.
        let ids: std::collections::BTreeSet<i32> = out.iter().map(|v| v.a3[0] as i32).collect();
        assert_eq!(ids.into_iter().collect::<Vec<_>>(), vec![20, 21]);
        let rot = Vec2::from_angle(book.frame_yaw());
        let xs: Vec<f32> = out.iter().map(|v| rot.rotate(Vec2::new(v.a0[0], v.a0[2])).x).collect();
        let (lo, hi) = (xs.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max));
        assert!((lo + PAGE_WIDTH).abs() < 1e-3 && (hi - PAGE_WIDTH).abs() < 1e-3, "{lo} {hi}");
        // The text over the pages lies on the sheet: the left page's left edge at the left roller.
        let p = page_point(&book, true, 0.0, 0.0).expect("at rest");
        assert!((rot.rotate(Vec2::new(p.x, p.z)).x + PAGE_WIDTH).abs() < 1e-3 && p.y.abs() < 1e-6);
        // Half way through a turn the sheet has rolled a page on: three pages show, the outer two in part.
        let mut turning = scroll(10, true);
        turning.set_instant(false);
        turning.flip(1);
        for _ in 0..200 {
            turning.step(1.0 / 60.0, 16.0);
            if (place(&turning) - 10.5).abs() < 0.2 {
                break;
            }
        }
        let s = place(&turning);
        assert!(s > 10.2 && s < 10.8, "{s}");
        assert!(page_point(&turning, false, 0.5, 0.0).is_none());
        let mut out = Vec::new();
        sheet(&turning, &|_| -1.0, &mut out);
        assert_eq!(out.iter().map(|v| v.a3[0] as i32).collect::<std::collections::BTreeSet<_>>().len(), 3);
    }

    #[test]
    fn the_rollers_hold_what_is_wound_on_them_and_lie_together_shut() {
        let design = Design { binding: crate::SCROLL, ..Design::default() };
        let mut out = Vec::new();
        rollers(&scroll(5, true), &design, &mut out);
        // Near the start the left roll is thinner than the right: its paper's widest reach.
        let paper = |v: &Vertex| (v.a3[0] - 0.96 * design.paper[0]).abs() < 1e-6;
        let reach = |out: &[Vertex], left: bool| out.iter().filter(|v| paper(v) && (v.a0[0] < 0.0) == left).map(|v| v.a0[0].abs()).fold(0.0, f32::max);
        let r = |left| reach(&out, left) - PAGE_WIDTH;
        assert!(r(true) < r(false), "{} {}", r(true), r(false));
        // Shut: no sheet between them, the rollers side by side about the middle.
        let shut = scroll(5, false);
        let mut flat = Vec::new();
        sheet(&shut, &|_| -1.0, &mut flat);
        assert!(flat.is_empty());
        let mut rolls = Vec::new();
        rollers(&shut, &design, &mut rolls);
        assert!(rolls.iter().all(|v| v.a0[0].abs() < 4.0));
        // Handles stand out past the head and the foot.
        assert!(rolls.iter().any(|v| v.a0[1] > 0.5 * PAGE_HEIGHT + SHAFT));
    }
}
