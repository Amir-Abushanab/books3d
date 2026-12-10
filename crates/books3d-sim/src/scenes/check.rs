//! What the scenes' tests measure with: each book's oriented box as the stage draws it from where a
//! scene put it, a scenery slab's, how far two boxes are into each other (or apart), and the room an
//! opening book takes. The books' boxes are their real extents (`Dims::solid`: boards' overhang, the
//! rounded back, a spiral's coil), which the engine checks against each binding's mesh.

use super::{Dims, Placed, Slab, REF_HEIGHT};
use crate::shelf::{Row, Shelved, FACE_Z, LEAD, ROW_Y, ROW_Z};
use crate::{Book, Params, BOARD, BOARD_GAP, BOARD_OVERHANG, MODEL_THICKNESS, PAGE_HEIGHT, PAGE_WIDTH};
use glam::{Mat3, Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// An oriented box: its middle, its axes (unit columns) and half its size along each.
#[derive(Clone, Copy, Debug)]
pub struct Obb {
    pub c: Vec3,
    pub r: Mat3,
    pub h: Vec3,
}

impl Obb {
    pub fn of_slab(s: &Slab) -> Self {
        let h = Vec3::new(s.x.length(), s.y.length(), s.z.length());
        Self { c: s.c, r: Mat3::from_cols(s.x.normalize_or(Vec3::X), s.y.normalize_or(Vec3::Y), s.z.normalize_or(Vec3::Z)), h }
    }

    /// A book's box where a scene put it, as the stage poses it (`Shelf::pose`, then a top-bound
    /// book's quarter turn about the view's axis, or a right-to-left one's mirror through its middle).
    pub fn of_book(p: &Placed, d: &Dims) -> Self {
        let s = d.depth / (PAGE_WIDTH + BOARD_OVERHANG);
        // The row's seat: lower by half what it is shorter than the reference (a top-bound book
        // face-out stands on its long edge), and back by what it is deeper.
        let drop = 0.5 * (REF_HEIGHT - d.height) + if d.top { p.turn * 0.5 * (d.height - d.depth) } else { 0.0 };
        let recess = 0.5 * PAGE_WIDTH * (s - 0.85);
        let at = p.at + p.frame * Vec3::new(0.0, -drop, -recess * (1.0 - p.turn)) * p.seat;
        let out = Quat::from_rotation_y(FRAC_PI_2 * (1.0 - p.turn));
        let Solid2 { lo, hi, rot } = if d.top {
            let b = d.solid();
            Solid2 { lo: b.lo, hi: b.hi, rot: Quat::from_rotation_z(-FRAC_PI_2 * p.turn) * p.frame * out }
        } else if d.rtl {
            let b = d.solid();
            Solid2 { lo: Vec3::new(-b.hi.x, b.lo.y, b.lo.z), hi: Vec3::new(-b.lo.x, b.hi.y, b.hi.z), rot: p.frame * out.inverse() }
        } else {
            let b = d.solid();
            Solid2 { lo: b.lo, hi: b.hi, rot: p.frame * out }
        };
        Self { c: at + rot * (0.5 * (lo + hi)), r: Mat3::from_quat(rot), h: 0.5 * (hi - lo) }
    }

    /// Its eight corners.
    pub fn corners(&self) -> [Vec3; 8] {
        std::array::from_fn(|i| {
            let s = Vec3::new(if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -1.0 } else { 1.0 }, if i & 4 == 0 { -1.0 } else { 1.0 });
            self.c + self.r * (s * self.h)
        })
    }

    /// Its lowest and highest reach along `axis`.
    pub fn span(&self, axis: Vec3) -> (f32, f32) {
        let m = self.c.dot(axis);
        let r = (self.r.x_axis.dot(axis) * self.h.x).abs() + (self.r.y_axis.dot(axis) * self.h.y).abs() + (self.r.z_axis.dot(axis) * self.h.z).abs();
        (m - r, m + r)
    }
}

struct Solid2 {
    lo: Vec3,
    hi: Vec3,
    rot: Quat,
}

/// How far two boxes are into each other (positive: the least push that parts them; negative: apart
/// by at least that much), by the separating axes.
pub fn into(a: &Obb, b: &Obb) -> f32 {
    let mut least = f32::MAX;
    let t = b.c - a.c;
    let axes_a = [a.r.x_axis, a.r.y_axis, a.r.z_axis];
    let axes_b = [b.r.x_axis, b.r.y_axis, b.r.z_axis];
    let mut test = |l: Vec3| {
        let n = l.length();
        if n < 1e-4 {
            return;
        }
        let l = l / n;
        let ra: f32 = (0..3).map(|i| (axes_a[i].dot(l) * a.h[i]).abs()).sum();
        let rb: f32 = (0..3).map(|i| (axes_b[i].dot(l) * b.h[i]).abs()).sum();
        least = least.min(ra + rb - t.dot(l).abs());
    };
    for i in 0..3 {
        test(axes_a[i]);
        test(axes_b[i]);
    }
    for p in axes_a {
        for q in axes_b {
            test(p.cross(q));
        }
    }
    least
}

/// Book Studio's shelf, as the engine sizes its books: (thickness, leaves, the page's width over its
/// height, the binding, bound along the top).
pub const STUDIO: [(f32, usize, f32, u8, bool); 31] = [
    (2.4, 110, 0.0, 0, false),
    (2.0, 90, 0.0, 0, false),
    (3.3, 150, 0.0, 0, false),
    (2.9, 120, 0.0, 0, false),
    (2.2, 80, 0.0, 0, false),
    (3.55, 160, 0.0, 0, false),
    (3.4, 150, 0.0, 0, false),
    (2.5, 100, 0.0, 0, false),
    (3.1, 140, 0.0, 0, false),
    (2.3, 96, 0.0, 0, false),
    (3.0, 160, 0.0, 0, false),
    (2.2, 90, 1.35, 0, false),
    (1.9, 70, 1.0, 0, false),
    (2.6, 120, 0.5, 0, false),
    (1.2, 40, 1.0 / 1.4, 4, true),
    (3.6, 10, 1.0, 5, false),
    (2.4, 90, 0.0, 0, false),
    (1.4, 70, 0.8, 4, false),
    (1.0, 50, 0.0, 3, false),
    (1.6, 110, 0.0, 1, false),
    (1.3, 90, 0.0, 1, false),
    (1.95, 70, 0.0, 0, false),
    (3.0, 130, 0.0, 0, false),
    (2.3, 90, 0.0, 0, false),
    (2.7, 110, 0.0, 0, false),
    (3.2, 140, 0.0, 0, false),
    (1.92, 84, 0.0, 0, false),
    (3.5, 160, 0.0, 0, false),
    (2.6, 104, 0.0, 0, false),
    (2.1, 88, 0.0, 0, false),
    (2.2, 92, 0.0, 0, false),
];

/// One book's size as the engine's `Stage::new_shelf` works it out.
pub fn dims(thickness: f32, leaves: usize, aspect: f32, binding: u8, top: bool, rtl: bool) -> Dims {
    let a0 = PAGE_WIDTH / PAGE_HEIGHT;
    let (stretch, size) = if aspect <= 0.0 || (aspect - a0).abs() < 1e-4 { (1.0, 1.0) } else { (a0 / aspect, (aspect / a0).sqrt()) };
    let book = Book::new(leaves, 1, thickness / MODEL_THICKNESS / size, Params::default());
    let s = size * 0.85;
    let turned = if top { stretch * PAGE_HEIGHT / PAGE_WIDTH } else { 1.0 };
    Dims {
        width: 2.0 * (book.stack_half() + BOARD_GAP + BOARD) * s,
        face: crate::FACE_WIDTH * size * turned,
        height: (PAGE_HEIGHT + 0.72) * stretch * s,
        depth: (PAGE_WIDTH + BOARD_OVERHANG) * s,
        binding,
        top,
        rtl,
    }
}

/// Book Studio's shelf; with `rtl`, two right-to-left books among them as `?rtl` puts them.
pub fn studio(rtl: bool) -> Vec<Dims> {
    let mut out: Vec<Dims> = STUDIO.iter().map(|&(t, n, a, b, top)| dims(t, n, a, b, top, false)).collect();
    if rtl {
        out.insert(13, dims(2.0, 90, 0.0, 0, false, true));
        out.insert(16, dims(2.2, 96, 0.0, 0, false, true));
    }
    out
}

/// The room the book in hand takes once it has come forward (the row's stance at the end of its
/// lead) and while it opens there and lies open: from the closed book in its stance to the spread
/// leaning back nearer the viewer, both boards out. Nothing else may be in it.
pub fn reading_room(centre: f32) -> Obb {
    let (near, far) = (-12.0, ROW_Z + FACE_Z + LEAD - 2.5);
    Obb { c: Vec3::new(centre, ROW_Y - 0.6, 0.5 * (near + far)), r: Mat3::IDENTITY, h: Vec3::new(16.0, 12.6, 0.5 * (near - far)) }
}

/// A scene's frame as the tests see it: its books' boxes and its scenery's.
pub struct Shot {
    pub books: Vec<Obb>,
    pub scenery: Vec<Obb>,
}

/// The worst pair in a shot: the deepest any two books, or a book and a piece of scenery, are into
/// each other, and which (scenery counted on after the books).
pub fn worst(shot: &Shot) -> (f32, usize, usize) {
    let mut worst = (f32::MIN, 0, 0);
    let reach = |o: &Obb| o.h.length();
    let n = shot.books.len();
    for (i, a) in shot.books.iter().enumerate() {
        let others = shot.books.iter().enumerate().skip(i + 1).chain(shot.scenery.iter().enumerate().map(|(k, o)| (n + k, o)));
        for (j, b) in others {
            if a.c.distance(b.c) > reach(a) + reach(b) {
                continue;
            }
            let d = into(a, b);
            if d > worst.0 {
                worst = (d, i, j);
            }
        }
    }
    worst
}

/// A row driven as the stage drives a scene's: its frames at `hz`, each handed to `each` with the
/// row's layout (and the time step).
pub struct Drive {
    pub row: Row,
    pub now: f64,
    pub hz: f32,
    pub shelved: Vec<Shelved>,
}

impl Drive {
    pub fn new(row: Row, hz: f32) -> Self {
        Self { row, now: 1000.0, hz, shelved: Vec::new() }
    }

    /// `s` seconds of frames.
    pub fn run(&mut self, s: f32, each: &mut dyn FnMut(&mut Row, &[Shelved], f32)) {
        let dt = 1.0 / self.hz;
        for _ in 0..(s * self.hz).round().max(1.0) as usize {
            self.now += 1000.0 / f64::from(self.hz);
            self.row.update(dt, self.now);
            self.row.layout(&mut self.shelved);
            each(&mut self.row, &self.shelved, dt);
        }
    }
}

#[test]
fn boxes_into_each_other_and_apart() {
    let unit = |c: Vec3, r: Quat| Obb { c, r: Mat3::from_quat(r), h: Vec3::new(1.0, 2.0, 0.5) };
    let a = unit(Vec3::ZERO, Quat::IDENTITY);
    // Face to face along z: touching, then 0.2 into each other, then 0.3 apart.
    assert!(into(&a, &unit(Vec3::Z * 1.0, Quat::IDENTITY)).abs() < 1e-6);
    assert!((into(&a, &unit(Vec3::Z * 0.8, Quat::IDENTITY)) - 0.2).abs() < 1e-6);
    assert!((into(&a, &unit(Vec3::Z * 1.3, Quat::IDENTITY)) + 0.3).abs() < 1e-6);
    // Turned a quarter about z beside it: 1 + 2 apart along x.
    assert!((into(&a, &unit(Vec3::X * 3.5, Quat::from_rotation_z(FRAC_PI_2))) + 0.5).abs() < 1e-5);
    // A top-bound book face-out is as wide as its page is tall; a right-to-left one's spine is to the right.
    let d = dims(1.2, 40, 1.0 / 1.4, 4, true, false);
    let p = d.facing(Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO);
    let o = Obb::of_book(&p, &d);
    let (w, h) = (o.span(Vec3::X), o.span(Vec3::Y));
    assert!(w.1 - w.0 > h.1 - h.0 && (w.1 - w.0 - d.height * 0.9865).abs() < 1e-3, "{w:?} {h:?}");
    // Its coil is up.
    assert!(h.1 > -h.0 + 0.5);
    let r = dims(1.0, 50, 0.0, 3, false, true);
    let o = Obb::of_book(&r.facing(Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO), &r);
    let w = o.span(Vec3::X);
    assert!(w.1 > -w.0 + 0.5, "{w:?}");
    // Placed by a point of its box, that point is where it was asked for, however it is turned.
    let f = Quat::from_rotation_x(0.6) * Quat::from_rotation_y(-0.3);
    for d in [d, r, dims(2.4, 110, 0.0, 0, false, false)] {
        let b = d.faced();
        let foot = Vec3::new(b.middle().x, b.lo.y, b.lo.z);
        let at = Vec3::new(3.0, -2.0, 7.0);
        let o = Obb::of_book(&d.facing(f, foot, at), &d);
        let got = o.c + f * (foot - b.middle());
        assert!(got.distance(at) < 1e-4, "{got} {at}");
        assert!((o.r.z_axis - f * Vec3::Z).length() < 1e-4 || d.top || d.rtl);
        assert!(
            (Vec3::new(o.span(f * Vec3::X).1 - o.span(f * Vec3::X).0, o.span(f * Vec3::Y).1 - o.span(f * Vec3::Y).0, 0.0) - b.size().truncate().extend(0.0))
                .length()
                < 1e-3
        );
    }
}
