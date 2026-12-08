//! A book's metal fittings, in the `metal` part: clasps over the fore-edge (straps hinged on the
//! back board, hooked over a catch on the front, swung back off it before the book opens), and bosses
//! (corner pieces at the boards' corners and a domed boss in each one's middle). They are drawn in
//! the metal pass (`fs_metal`), their colour in the vertices.

use crate::mesh::{quad, vtx, Vertex};
use crate::Design;
use books3d_sim::{Book, Cover, BOARD, BOARD_GAP, COVER_NODES, PAGE_HEIGHT};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

/// A clasp's strap: its width up the board, its thickness, how far it reaches onto the back board
/// (its hinge) and the front (its catch), and the most it swings back open (radians).
const STRAP: f32 = 0.62;
const STRAP_THICK: f32 = 0.05;
const BACK_REACH: f32 = 1.5;
const FRONT_REACH: f32 = 1.15;
const SWING: f32 = 2.4;
/// How far a clasp's end springs up off its catch before it swings (radians).
const LIFT: f32 = 0.45;
/// A corner piece's legs, a boss's radius and height, and the plates' thickness.
const CORNER: f32 = 2.1;
const BOSS: f32 = 1.05;
const BOSS_HIGH: f32 = 0.38;
const PLATE: f32 = 0.06;

/// The design's fittings: how many clasps (0 to 2), bosses (1), and the metal's colour (packed as
/// the ribbon's), from `more[62..65]`.
pub(crate) fn append(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    let m = design.more[64];
    let c = if m > 0.0 {
        let c = (m - 1.0).max(0.0) as u32;
        [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 0.0]
    } else {
        BRASS
    };
    let clasps = (design.more[62] as usize).min(2);
    if clasps > 0 && !book.paper_covers() {
        let ys: &[f32] = if clasps == 1 { &[0.0] } else { &[0.27 * PAGE_HEIGHT, -0.27 * PAGE_HEIGHT] };
        for y in ys {
            clasp(book, *y, design.clasp_open, c, out);
        }
    }
    if design.more[63] > 0.5 && !book.paper_covers() {
        for side in 0..2 {
            bosses(book.cover(side), c, out);
        }
    }
}

/// Brass, when the design names no metal.
const BRASS: [f32; 4] = [0.72, 0.55, 0.27, 0.0];

/// A board's frame: its outside's point `u` from the end of its hinge toward its fore-edge, `w` out
/// from it, and `y` up the page frame.
struct Frame {
    o: Vec2,
    d: Vec2,
    n: Vec2,
}

impl Frame {
    fn of(c: &Cover) -> Self {
        let last = COVER_NODES - 1;
        let d = (c.outer[last] - c.outer[c.hinge_end]).normalize_or(Vec2::X);
        let n = (c.outer[last] - c.inner[last]).normalize_or(Vec2::Y);
        Self { o: c.outer[last], d, n }
    }

    fn at(&self, u: f32, w: f32, y: f32) -> Vec3 {
        let p = self.o + self.d * u + self.n * w;
        Vec3::new(p.x, y, p.y)
    }

    fn dir(&self, u: f32, w: f32, y: f32) -> Vec3 {
        let p = self.d * u + self.n * w;
        Vec3::new(p.x, y, p.y).normalize_or(Vec3::Y)
    }
}

/// A clasp at `y` up the page frame: a strap hinged on the back board, round the fore-edge over the
/// block's thickness, onto a catch on the front board, swung `open` (0 shut … 1) back off it about
/// its hinge; and its hinge's and catch's plates.
fn clasp(book: &Book, y: f32, open: f32, c: [f32; 4], out: &mut Vec<Vertex>) {
    let back = Frame::of(book.cover(1));
    let front = Frame::of(book.cover(0));
    // The book's thickness over its boards, shut.
    let t = 2.0 * (book.stack_half() + BOARD_GAP + BOARD);
    let r = 0.5 * t + 0.02;
    // The strap's middle line in the back board's frame (u, w): along the back board, round the
    // fore-edge, back along the front.
    let mut path = vec![Vec2::new(-BACK_REACH, 0.02), Vec2::new(0.1, 0.02)];
    for k in 1..12 {
        let a = 0.5 * PI - PI * k as f32 / 12.0;
        path.push(Vec2::new(0.1 + r * a.cos(), -0.5 * t + r * a.sin()));
    }
    path.extend([Vec2::new(0.1, -t - 0.02), Vec2::new(-0.5 * FRONT_REACH, -t - 0.02), Vec2::new(-FRONT_REACH, -t - 0.02)]);
    // Sprung off its catch first (its end lifting off the front board about the fore-edge, toward the
    // reader), then swung open about its hinge, away from the book, round the fore-edge.
    let bend = path[path.len() - 3];
    let lift = Vec2::from_angle(LIFT * books3d_sim::smoothstep(0.0, 0.35, open));
    let n = path.len();
    for p in &mut path[n - 2..] {
        *p = bend + lift.rotate(*p - bend);
    }
    let pivot = path[0];
    let rot = Vec2::from_angle(SWING * books3d_sim::smoothstep(0.2, 1.0, open));
    for p in &mut path {
        *p = pivot + rot.rotate(*p - pivot);
    }
    strap(&back, &path, y, c, out);
    // The hinge's plate on the back board, the catch's on the front.
    plate(&back, -BACK_REACH - 0.3, -BACK_REACH + 0.35, y, 0.5 * STRAP + 0.12, c, out);
    plate(&front, -FRONT_REACH - 0.25, -FRONT_REACH + 0.45, y, 0.5 * STRAP + 0.1, c, out);
}

/// A band of metal along `path` (a frame's u, w) `STRAP` wide about `y`, `STRAP_THICK` thick.
fn strap(f: &Frame, path: &[Vec2], y: f32, c: [f32; 4], out: &mut Vec<Vertex>) {
    let n = path.len();
    let side = |k: usize| {
        let t = (path[(k + 1).min(n - 1)] - path[k.saturating_sub(1)]).normalize_or(Vec2::X);
        Vec2::new(-t.y, t.x)
    };
    let h = 0.5 * STRAP;
    let v = |k: usize, off: f32, dy: f32, nrm: Vec3| {
        let p = path[k] + side(k) * off;
        vtx(f.at(p.x, p.y, y + dy), 6.0, nrm, 0.0, Vec2::ZERO, c)
    };
    for k in 0..n - 1 {
        let e = 0.5 * STRAP_THICK;
        for (off, sign) in [(e, 1.0f32), (-e, -1.0)] {
            let m = |k: usize| f.dir(side(k).x * sign, side(k).y * sign, 0.0);
            quad(out, v(k, off, -h, m(k)), v(k + 1, off, -h, m(k + 1)), v(k, off, h, m(k)), v(k + 1, off, h, m(k + 1)));
        }
        for (dy, ny) in [(h, 1.0f32), (-h, -1.0)] {
            let up = Vec3::new(0.0, ny, 0.0);
            quad(out, v(k, e, dy, up), v(k + 1, e, dy, up), v(k, -e, dy, up), v(k + 1, -e, dy, up));
        }
    }
}

/// A plate on a board's outside from `u0` to `u1`, `half` either side of `y`, bevelled.
fn plate(f: &Frame, u0: f32, u1: f32, y: f32, half: f32, c: [f32; 4], out: &mut Vec<Vertex>) {
    let b = 0.05;
    let top = |u: f32, dy: f32| f.at(u, PLATE, y + dy);
    let n = f.dir(0.0, 1.0, 0.0);
    let v = |p: Vec3, n: Vec3| vtx(p, 6.0, n, 0.0, Vec2::ZERO, c);
    quad(out, v(top(u0 + b, -half + b), n), v(top(u1 - b, -half + b), n), v(top(u0 + b, half - b), n), v(top(u1 - b, half - b), n));
    // The bevels down to the board all round.
    let ring = [(u0, -half), (u1, -half), (u1, half), (u0, half)];
    let inner = [(u0 + b, -half + b), (u1 - b, -half + b), (u1 - b, half - b), (u0 + b, half - b)];
    for i in 0..4 {
        let j = (i + 1) % 4;
        let mid = Vec2::new(0.5 * (ring[i].0 + ring[j].0) - 0.5 * (u0 + u1), 0.5 * (ring[i].1 + ring[j].1));
        let nb = (f.dir(mid.x.signum() * mid.x.abs().min(1.0), 0.6, mid.y.signum() * mid.y.abs().min(1.0))).normalize_or(n);
        let low = |(u, dy): (f32, f32)| f.at(u, 0.0, y + dy);
        quad(out, v(low(ring[i]), nb), v(low(ring[j]), nb), v(top(inner[i].0, inner[i].1), nb), v(top(inner[j].0, inner[j].1), nb));
    }
}

/// A board's bosses: a corner piece at each of its four corners (a raised triangle along its edges,
/// a small dome at its heart) and a domed boss in its middle.
fn bosses(c: &Cover, col: [f32; 4], out: &mut Vec<Vertex>) {
    let f = Frame::of(c);
    let len = (c.outer[COVER_NODES - 1] - c.outer[c.hinge_end]).length();
    let h = 0.5 * PAGE_HEIGHT + crate::BOARD_SQUARE;
    for (u, y) in [(0.0f32, h), (0.0, -h), (-len + 0.15, h), (-len + 0.15, -h)] {
        let (du, dy) = (if u < -1.0 { 1.0 } else { -1.0 }, -y.signum());
        corner(&f, Vec2::new(u, y), Vec2::new(du, dy), col, out);
        dome(&f, u + du * 0.55, y + dy * 0.55, 0.3, 0.14, col, out);
    }
    dome(&f, -0.5 * len, 0.0, BOSS, BOSS_HIGH, col, out);
    dome(&f, -0.5 * len, 0.0, 0.32, BOSS_HIGH + 0.12, col, out);
}

/// A corner piece: a raised plate over the triangle from the corner `at` (u, y) along both edges
/// inward (`dir`), its inner edge bevelled down.
fn corner(f: &Frame, at: Vec2, dir: Vec2, c: [f32; 4], out: &mut Vec<Vertex>) {
    let p = [at, at + Vec2::new(dir.x * CORNER, 0.0), at + Vec2::new(0.0, dir.y * CORNER)];
    let n = f.dir(0.0, 1.0, 0.0);
    let v = |q: Vec2, w: f32, n: Vec3| vtx(f.at(q.x, w, q.y), 6.0, n, 0.0, Vec2::ZERO, c);
    out.extend_from_slice(&[v(p[0], PLATE, n), v(p[1], PLATE, n), v(p[2], PLATE, n)]);
    // The inner edge, sloping down to the board.
    let slope = f.dir(-dir.x * 0.5, 0.8, -dir.y * 0.5);
    quad(out, v(p[1], PLATE, slope), v(p[2], PLATE, slope), v(p[1] + (p[1] - at) * 0.02, 0.0, slope), v(p[2] + (p[2] - at) * 0.02, 0.0, slope));
}

/// A dome `r` round and `high` tall at (u, y) on a board's outside.
fn dome(f: &Frame, u: f32, y: f32, r: f32, high: f32, c: [f32; 4], out: &mut Vec<Vertex>) {
    const AROUND: usize = 16;
    const UP: usize = 5;
    let p = |i: usize, j: usize| {
        let a = 2.0 * PI * i as f32 / AROUND as f32;
        let e = 0.5 * PI * j as f32 / UP as f32;
        let (s, co) = a.sin_cos();
        let pos = f.at(u + r * e.cos() * co, high * e.sin(), y + r * e.cos() * s);
        // The normal of the spheroid there.
        let nrm = f.dir(e.cos() * co / r, e.sin() / high, e.cos() * s / r);
        vtx(pos, 6.0, nrm, 0.0, Vec2::ZERO, c)
    };
    for i in 0..AROUND {
        for j in 0..UP {
            quad(out, p(i, j), p(i + 1, j), p(i, j + 1), p(i + 1, j + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use books3d_sim::{Params, PAGE_WIDTH};

    fn shut() -> Book {
        let mut b = Book::new(60, 1, 1.0, Params::default());
        b.set_instant(true);
        b.set_open(false);
        b.step(1.0 / 60.0, 16.0);
        b
    }

    #[test]
    fn a_clasp_wraps_the_fore_edge_shut_and_swings_back_off_it_open() {
        let book = shut();
        let mut d = Design::default();
        d.more[62] = 2.0;
        let mut out = Vec::new();
        append(&book, &d, &mut out);
        let half = book.stack_half();
        // Shut: past the fore-edge, over both boards' outsides, in brass, at two heights.
        assert!(out.iter().any(|v| v.a0[0] > PAGE_WIDTH + crate::BOARD_OVERHANG));
        assert!(out.iter().any(|v| v.a0[2] > half + BOARD) && out.iter().any(|v| v.a0[2] < -half - BOARD));
        assert!(out.iter().all(|v| v.a3[..3] == BRASS[..3]));
        assert!(out.iter().any(|v| v.a0[1] > 0.2 * PAGE_HEIGHT) && out.iter().any(|v| v.a0[1] < -0.2 * PAGE_HEIGHT));
        // Swung open, nothing of it lies over the front board any more: only its catch's plate.
        let mut open = Vec::new();
        append(&book, &Design { clasp_open: 1.0, ..d.clone() }, &mut open);
        let over_front = |out: &[Vertex]| out.iter().filter(|v| v.a0[2] > half + BOARD + 0.07).count();
        assert!(over_front(&open) < over_front(&out));
        // None on a book without them; bosses stand off both boards.
        let mut none = Vec::new();
        append(&book, &Design::default(), &mut none);
        assert!(none.is_empty());
        let mut b = Design::default();
        b.more[63] = 1.0;
        let mut bosses = Vec::new();
        append(&book, &b, &mut bosses);
        assert!(bosses.iter().any(|v| v.a0[2] > half + BOARD + 0.3) && bosses.iter().any(|v| v.a0[2] < -half - BOARD - 0.3));
    }
}
