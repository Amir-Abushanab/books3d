//! A thumb index: half-moon notches cut into the fore-edge, stepped down it, one for each section of
//! the book, each cut through every leaf before its section starts, so its floor is the section's
//! first page, with its tab printed there (the section's label on a dark tab). The leaves' and the
//! blocks' faces are cut by the page shader (`fs_page_cut`, which leaves out a leaf's bites); this
//! draws the rest, in the `thumbs` part: each block's fore-edge round the notches, their walls (the
//! cut leaves' edges), their floors and the tabs, and a section's first page's tab where it lies open.

use crate::extras::{along, DETAIL};
use crate::mesh::{at, edge_u, on_leaf, quad, vtx, Outline, Vertex};
use crate::Design;
use books3d_sim::{Book, PAGE_HEIGHT, PAGE_WIDTH};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

/// At most this many tabs (`Design::more` holds their labels and pages).
pub(crate) const MOST: usize = 26;
/// The tabs run down the fore-edge between these shares of the page's height from its head.
const TOP: f32 = 0.06;
/// A live leaf's tab stands this far off its page, and more as the leaf stands up: the live leaves are
/// drawn with a depth bias toward the eye (so the leaf at the reading position wins against the
/// stack), which the tab takes too for its constant part (`leaf_units`), but not for its slope part,
/// which this covers.
const LIVE_LIFT: f32 = 0.02;
const LIVE_SLOPE: f32 = 0.18;
const SPAN: f32 = 0.88;
/// The steps round a notch's half-moon.
const SEG: usize = 12;

/// A tab's letters as strokes on a grid 4 wide and 6 high (y up): each glyph's polylines, its points
/// two digits (x, y), `|` between polylines; A to Z, then 0 to 9.
const GLYPHS: [&[u8]; 36] = [
    b"00 26 40|13 33",
    b"00 06 36 45 44 33 03|33 42 41 30 00",
    b"45 36 16 05 01 10 30 41",
    b"00 06 26 45 41 20 00",
    b"40 00 06 46|03 33",
    b"00 06 46|03 33",
    b"45 36 16 05 01 10 30 41 43 23",
    b"00 06|40 46|03 43",
    b"10 30|16 36|20 26",
    b"46 41 30 10 01",
    b"00 06|46 03 40",
    b"06 00 40",
    b"00 06 23 46 40",
    b"00 06 40 46",
    b"10 01 05 16 36 45 41 30 10",
    b"00 06 36 45 44 33 03",
    b"10 01 05 16 36 45 41 30 10|22 40",
    b"00 06 36 45 44 33 03|23 40",
    b"45 36 16 05 04 13 33 42 41 30 10 01",
    b"06 46|20 26",
    b"06 01 10 30 41 46",
    b"06 20 46",
    b"06 10 23 30 46",
    b"00 46|06 40",
    b"06 23 46|23 20",
    b"06 46 00 40",
    b"10 01 05 16 36 45 41 30 10|05 41",
    b"15 26 20|10 30",
    b"05 16 36 45 44 00 40",
    b"05 16 36 45 44 33 13|33 42 41 30 10 01",
    b"36 02 42|30 35",
    b"46 06 04 34 43 41 30 00",
    b"45 36 16 05 01 10 30 41 42 33 03",
    b"06 46 10",
    b"13 04 05 16 36 45 44 33 13 02 01 10 30 41 42 33",
    b"43 13 04 05 16 36 45 41 30 10",
];

/// A book's thumb index: each section's first leaf, its label (up to four characters, as glyph
/// indices + 1), and the notches' radius across the page and up it (round as drawn).
pub(crate) struct Thumbs {
    pub(crate) starts: Vec<usize>,
    labels: Vec<[u8; 4]>,
    pub(crate) r: Vec2,
}

impl Thumbs {
    /// From the design (`more[9]` tabs, their labels packed from `more[10]`, their pages from
    /// `more[36]`, 0 for evenly through the book), for a book of `leaves`.
    pub(crate) fn of(design: &Design, leaves: usize) -> Option<Self> {
        let n = (design.more[9] as usize).min(MOST);
        if n == 0 || leaves < 4 {
            return None;
        }
        let content = (leaves - 2) as f32;
        let starts = (0..n)
            .map(|j| {
                let p = design.more[36 + j];
                if p > 0.5 {
                    p as usize - 1
                } else {
                    1 + (j as f32 * content / n as f32).round() as usize
                }
            })
            .map(|s| s.clamp(1, leaves - 1))
            .collect();
        let labels = (0..n).map(|j| std::array::from_fn(|i| ((design.more[10 + j] as u32 >> (6 * i)) & 63) as u8)).collect();
        Some(Self { starts, labels, r: radius(n, design.stretch) })
    }

    /// How many tabs.
    pub(crate) fn len(&self) -> usize {
        self.starts.len()
    }

    /// The first tab whose notch cuts leaf `leaf`: those after its section (every tab whose section
    /// starts after it).
    pub(crate) fn first_cut(&self, leaf: usize) -> usize {
        self.starts.iter().take_while(|s| **s <= leaf).count()
    }

    /// Tab `j`'s middle up the page frame.
    pub(crate) fn y(&self, j: usize) -> f32 {
        tab_y(j, self.len())
    }
}

/// A thumb index's notches' floors and tabs, after a book's boards (its fore-edges are its blocks',
/// `crate::extras::rounded_edges`).
pub(crate) fn extras(book: &Book, design: &Design, out: &mut Vec<Vertex>) {
    if let Some(t) = Thumbs::of(design, book.leaf_count()) {
        // The fore-edge's corners' radius up the page, as the rounded blocks have it (`extras::corner`).
        let r = if design.rounded() { crate::BOARD_CORNER / design.stretch } else { 0.0 };
        draw(book, design, &t, r, None, Some(out));
    }
}

/// Tab `j` of `n`'s middle up the page frame (from its middle).
fn tab_y(j: usize, n: usize) -> f32 {
    (0.5 - TOP - (j as f32 + 0.5) / n as f32 * SPAN) * PAGE_HEIGHT
}

/// The notches' radius across the page and up its frame for `n` tabs on a book drawn `stretch` up the
/// page: round as drawn, at most 0.7, filling 0.84 of a tab's step.
pub(crate) fn radius(n: usize, stretch: f32) -> Vec2 {
    let r = (0.42 * SPAN * PAGE_HEIGHT * stretch / n as f32).min(0.7);
    Vec2::new(r, r / stretch)
}

/// What the page shader takes: the tab count, the radius as drawn, and the frame's stretch.
pub(crate) fn uniform(design: &Design) -> [f32; 3] {
    let n = (design.more[9] as usize).min(MOST);
    if n == 0 {
        return [0.0; 3];
    }
    [n as f32, radius(n, design.stretch).x, design.stretch]
}

/// The first tab whose notch cuts leaf `leaf` of a book of `leaves` (as a float, for the shader).
pub(crate) fn first(design: &Design, leaves: usize, leaf: usize) -> f32 {
    Thumbs::of(design, leaves).map_or(0.0, |t| t.first_cut(leaf) as f32)
}

/// A point on a block at `x` across from the spine, `f` of the way down through it (0 its top
/// layer, 1 its bottom), and its direction across there.
fn in_block(b: &books3d_sim::Block, x: f32, f: f32) -> (Vec2, Vec2) {
    let (a, c, t) = if f < 0.5 { (0, 1, 2.0 * f) } else { (1, 2, 2.0 * f - 1.0) };
    let (p, d) = along(&b.layers[a], x / PAGE_WIDTH);
    let (q, _) = along(&b.layers[c], x / PAGE_WIDTH);
    (p.lerp(q, t), d)
}

/// Leaf `leaf`'s depth in block `side` (0 its top layer, 1 its bottom; the left block lies turned
/// over: its top is its last leaf), the top layer where the block's face is seated.
fn depth(b: &books3d_sim::Block, side: usize, leaf: usize) -> f32 {
    let through = (if side == 0 { b.hi - leaf.min(b.hi) } else { leaf.max(b.lo) - b.lo }) as f32;
    ((through - b.seat) / ((b.hi - b.lo) as f32 - b.seat)).max(0.0)
}

/// The section whose notch is under `at` on the canvas (`screen` puts a point of the page frame
/// there), as its first leaf: of the notches cut into the blocks' fore-edges, the nearest whose box
/// on screen (the half-moon from the block's face down to its floor) holds it, with a few pixels'
/// grace.
pub(crate) fn pick(book: &Book, design: &Design, screen: &dyn Fn(Vec3) -> Vec2, at_px: Vec2) -> Option<usize> {
    let t = Thumbs::of(design, book.leaf_count())?;
    let mut best: Option<(f32, usize)> = None;
    for side in 0..3 {
        let b = book.block(side);
        if b.hi <= b.lo {
            continue;
        }
        for j in (0..t.len()).filter(|j| t.starts[*j] > b.lo) {
            let (lo, hi, yj) = (depth(b, side, b.lo), depth(b, side, t.starts[j].min(b.hi)), t.y(j));
            let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for k in 0..8 {
                let x = if k & 1 == 0 { PAGE_WIDTH - t.r.x } else { PAGE_WIDTH };
                let y = if k & 2 == 0 { yj - t.r.y } else { yj + t.r.y };
                let p = screen(at(in_block(b, x, if k & 4 == 0 { lo } else { hi }).0, y));
                (min, max) = (min.min(p), max.max(p));
            }
            let d = (at_px - 0.5 * (min + max)).length();
            if at_px.cmpge(min - 3.0).all() && at_px.cmple(max + 3.0).all() && best.is_none_or(|(e, _)| d < e) {
                best = Some((d, t.starts[j]));
            }
        }
    }
    best.map(|(_, leaf)| leaf)
}

/// The section a key goes to, as its first leaf: the first tab whose label has character `ch` (as a
/// label packs it: 1 to 26 for A to Z, 27 to 36 for 0 to 9).
pub(crate) fn keyed(design: &Design, leaves: usize, ch: u8) -> Option<usize> {
    let t = Thumbs::of(design, leaves)?;
    t.labels.iter().position(|l| l.contains(&ch)).map(|j| t.starts[j])
}

/// Each block's fore-edge round the notches through it (`edges`, the edge material; `corner`: the
/// fore-edge's corners' radius up the page, 0 square), and the rest (`out`, details): the notches'
/// walls, floors and tabs, and the tabs on the live leaves that open a section. Each only where it is
/// asked for: the blocks' edges and the details are drawn in different passes, and each pass built
/// both and threw the other away (2.7 ms a call on a 26-leaf book with 26 tabs, 10 ms on one of 120).
pub(crate) fn draw(book: &Book, design: &Design, thumbs: &Thumbs, corner: f32, edges: Option<&mut Vec<Vertex>>, out: Option<&mut Vec<Vertex>>) {
    if let Some(edges) = edges {
        for side in 0..3 {
            fore_edge(book, thumbs, corner, side, edges);
        }
    }
    let Some(out) = out else { return };
    let (paper, bare) = papers(design);
    // The live leaves lying on the stacks, each with what it lies on (`lying`).
    let rims = crate::mesh::rims(book, None);
    for side in 0..3 {
        let b = book.block(side);
        if b.hi > b.lo {
            in_blocks(design, thumbs, b, side, rims.iter().any(|r| !r.leaf && r.left == (side == 0)), out);
        }
    }
    // A section's first page on a live leaf, lying open or turning: its tab, on the page as the
    // vertex shader lays it (rolled by the curl, along the chain).
    if !book.leaves_shown() {
        return;
    }
    for l in book.live().iter().filter(|l| l.visible()) {
        let Some(j) = thumbs.starts.iter().position(|s| *s == l.leaf) else { continue };
        // The page's front's normal at the tab: across its surface there.
        let (x, y, e) = (PAGE_WIDTH - 0.4 * thumbs.r.x, thumbs.y(j), 0.05);
        let across = on_leaf(l, x + e, y) - on_leaf(l, x - e, y);
        let up = on_leaf(l, x, y + e) - on_leaf(l, x, y - e);
        let n = across.cross(up).normalize_or(Vec3::Z);
        // With the leaf's depth bias, a little nearer, and off it by its slope's part, which grows as
        // the leaf stands up.
        let lift = LIVE_LIFT + LIVE_SLOPE * l.render_angle.sin().abs();
        let on = |x: f32, y: f32, d: f32| on_leaf(l, x, y) + n * (d + lift);
        tab(design, thumbs, j, &on, n, leaf_units(book, l) - 6.0, out);
    }
    lying(book, thumbs, &rims, bare, paper, out);
}

/// A page as it shows in a notch, and the cut sheets' bare edges.
fn papers(design: &Design) -> ([f32; 4], [f32; 3]) {
    let p = design.paper;
    ([0.95 * p[0], 0.94 * p[1], 0.92 * p[2], 0.0], [0.97 * p[0], 0.96 * p[1], 0.93 * p[2]])
}

/// The notches through block `b` (`side`): each from the block's first leaf down to its section's, as
/// depths in the block.
fn cuts(thumbs: &Thumbs, b: &books3d_sim::Block, side: usize) -> Vec<(usize, f32, f32)> {
    let f = |leaf: usize| depth(b, side, leaf);
    (0..thumbs.len()).filter(|j| thumbs.starts[*j] > b.lo).map(|j| (j, f(b.lo), f(thumbs.starts[j].min(b.hi)))).collect()
}

/// Block `side`'s fore-edge, round the notches through it (`draw`).
fn fore_edge(book: &Book, thumbs: &Thumbs, corner: f32, side: usize, edges: &mut Vec<Vertex>) {
    let b = book.block(side);
    if b.hi <= b.lo {
        return;
    }
    let (h, leaves, r) = (0.5 * PAGE_HEIGHT, book.leaf_count(), thumbs.r);
    // The edge texture across the sheets, each leaf's where the leaf is in the book, and the shade
    // toward the board, as the rest of the block's edges have them (`extras::rounded`): a leaf
    // going live off the block, or back onto it, takes its part of the edge with it (`fore`).
    let (u0, u1) = (edge_u(b, side == 0, 0, leaves as f32), edge_u(b, side == 0, 2, leaves as f32));
    let tex = |f: f32| u0 + (u1 - u0) * f;
    let thick = (b.layers[0][0] - b.layers[2][0]).length();
    let occ = if side < 2 { 1.0 - books3d_sim::smoothstep01(book.board_angles()[side] / 0.12) } else { 0.0 };
    let (_, t) = in_block(b, PAGE_WIDTH, 0.5);
    let cuts = cuts(thumbs, b, side);
    // The fore-edge: down from the head, round the notches.
    let mut ys = vec![h - corner];
    for (j, _, _) in &cuts {
        ys.extend([thumbs.y(*j) + r.y, thumbs.y(*j) - r.y]);
    }
    ys.push(-h + corner);
    let n3 = Vec3::new(t.x, 0.0, t.y);
    let face = |out: &mut Vec<Vertex>, y0: f32, y1: f32, f0: f32, f1: f32| {
        let mut fs = vec![f0];
        if (f0 - 0.5) * (f1 - 0.5) < 0.0 {
            fs.push(0.5);
        }
        fs.push(f1);
        for w in fs.windows(2) {
            let v = |y: f32, f: f32| {
                vtx(at(in_block(b, PAGE_WIDTH, f).0, y), 0.0, n3, occ, Vec2::new(tex(f), 0.5 + y / PAGE_HEIGHT), [(1.0 - f) * thick, PAGE_WIDTH, h, h])
            };
            quad(out, v(y0, w[0]), v(y1, w[0]), v(y0, w[1]), v(y1, w[1]));
        }
    };
    for (i, w) in ys.windows(2).enumerate() {
        if i % 2 == 1 {
            // Inside notch `i / 2`: the edge below (or above) its cut.
            let (_, a, e) = cuts[i / 2];
            let (lo, hi) = if a < e { (e, 1.0) } else { (0.0, e) };
            if hi > lo {
                face(edges, w[0], w[1], lo, hi);
            }
        } else {
            face(edges, w[0], w[1], 0.0, 1.0);
        }
    }
}

/// The notches' walls, floors and tabs in block `b` (`side`; `covered`: a live leaf lies on it), and
/// the tab of a section that starts with its first leaf (`draw`).
fn in_blocks(design: &Design, thumbs: &Thumbs, b: &books3d_sim::Block, side: usize, covered: bool, out: &mut Vec<Vertex>) {
    let (paper, bare) = papers(design);
    let r = thumbs.r;
    let f = |leaf: usize| depth(b, side, leaf);
    let cuts = cuts(thumbs, b, side);
    // A section that starts with this block's first leaf: its page shows in the notch through the
    // leaves lying on it, with its tab (which was left off: the tab of whichever section began at
    // the top of the right-hand stack was missing, and came and went as leaves went live), as far
    // off the page as a live leaf's is at rest.
    if let Some(j) = thumbs.starts.iter().position(|s| *s == b.lo).filter(|_| side != 0) {
        let (_, t) = in_block(b, PAGE_WIDTH, 0.0);
        let n = Vec2::new(-t.y, t.x);
        let on = |x: f32, y: f32, d: f32| at(in_block(b, x, 0.0).0 + n * (d + LIVE_LIFT), y);
        tab(design, thumbs, j, &on, Vec3::new(n.x, 0.0, n.y), 0.0, out);
    }
    for (j, a, e) in cuts {
        let yj = thumbs.y(j);
        // The wall: the cut leaves' edges round the half-moon, die-cut after the edges were
        // finished (bare paper), facing into the half-moon and out of the block, its upper
        // side in shade, shaded softly toward the floor it stands on, its rim catching the light.
        let up = if e > a { 1.0 } else { -1.0 };
        let floor = in_block(b, PAGE_WIDTH, e).0;
        // The cut sheets' edges lie in bands a few sheets each, a shade apart, as a stack of paper's
        // edges do (a smooth wall read as a tube), and its normal turns only part way round the
        // half-moon, as paper's matte edges scatter the light.
        let wall = |k: usize, f: f32, band: f32| {
            let (s, c) = (PI * k as f32 / SEG as f32).sin_cos();
            let (p, t) = in_block(b, PAGE_WIDTH - r.x * s, f);
            let round = Vec3::new(t.x * s, -c, t.y * s);
            let n = (0.4 * round + 0.35 * Vec3::new(t.x, 0.0, t.y) + 0.8 * Vec3::new(-t.y * up, 0.0, t.x * up)).normalize_or(Vec3::Z);
            let lit = (0.86 + 0.14 * books3d_sim::smoothstep(0.0, 0.35, (in_block(b, PAGE_WIDTH, f).0 - floor).length())) * (0.94 - 0.06 * c) * band;
            // (Its rim, where the notch starts in this block: under leaves lying on the block the wall runs on up.)
            let lit = if f == a && !covered { 1.02 } else { lit };
            vtx(at(p, yj + r.y * c), DETAIL, n, 0.0, Vec2::ZERO, [lit * bare[0], lit * bare[1], lit * bare[2], 0.0])
        };
        // The cut's crisp edge on the page it starts in: a hairline of shade round the half-moon.
        let (_, t0) = in_block(b, PAGE_WIDTH, a);
        let top = Vec2::new(-t0.y, t0.x) * up;
        let ink = [0.55 * bare[0], 0.53 * bare[1], 0.5 * bare[2], 0.0];
        let rim = |k: usize, w: f32| {
            let (s, c) = (PI * k as f32 / SEG as f32).sin_cos();
            let (p, _) = in_block(b, PAGE_WIDTH - (r.x + w) * s, a);
            vtx(at(p - top * 0.003, yj + (r.y + w * r.y / r.x) * c), DETAIL, Vec3::new(top.x, 0.0, top.y), 0.0, Vec2::ZERO, ink)
        };
        for k in (0..SEG).filter(|_| !covered) {
            quad(out, rim(k, 0.0), rim(k + 1, 0.0), rim(k, 0.035), rim(k + 1, 0.035));
        }
        // The bands are the book's leaves', the same few whichever block they are in (forty through
        // the notch at most), so they stay where they are as leaves leave the block or come back.
        let per = (thumbs.starts[j] / 40).max(2);
        let mut rows = vec![(a, 0), (a + 0.02 * (e - a), b.lo / per)];
        let cut = b.lo + 1..thumbs.starts[j].min(b.hi);
        rows.extend(cut.filter(|l| l % per == 0 && (f(*l) - a).abs() > 0.02 * (e - a).abs()).map(|l| (f(l), l / per)));
        rows.push((e, 0));
        for (i, w) in rows.windows(2).enumerate() {
            let band = if i == 0 && !covered { 1.0 } else { 0.84 + 0.16 / 255.0 * ((w[0].1 as u32 + j as u32 * 31).wrapping_mul(2_246_822_519) >> 24) as f32 };
            for k in 0..SEG {
                quad(out, wall(k, w[0].0, band), wall(k + 1, w[0].0, band), wall(k, w[1].0, band), wall(k + 1, w[1].0, band));
            }
        }
        // Its floor: the section's first page, where the notch stops inside this block, and its tab.
        if thumbs.starts[j] < b.hi || (side != 0 && thumbs.starts[j] == b.lo) {
            let up = if e > a { 1.0 } else { -1.0 };
            let (_, t) = in_block(b, PAGE_WIDTH, e);
            let n = Vec2::new(-t.y, t.x) * up;
            let lift = |p: Vec2, d: f32| p + n * d;
            let centre = lift(in_block(b, PAGE_WIDTH, e).0, 0.004);
            // The page in the notch, in the wall's soft shadow round its rim.
            let nn = Vec3::new(n.x, 0.0, n.y);
            let shade = |f: f32| [f * paper[0], f * paper[1], f * paper[2], 0.0];
            let p = |k: usize, m: f32| {
                let (s, c) = (PI * k as f32 / SEG as f32).sin_cos();
                vtx(
                    at(lift(in_block(b, PAGE_WIDTH - m * r.x * s, e).0, 0.004), yj + m * r.y * c),
                    DETAIL,
                    nn,
                    0.0,
                    Vec2::ZERO,
                    shade(if m < 1.0 { 1.0 } else { 0.8 }),
                )
            };
            let mid = vtx(at(centre, yj), DETAIL, nn, 0.0, Vec2::ZERO, paper);
            for k in 0..SEG {
                quad(out, mid, mid, p(k, 0.72), p(k + 1, 0.72));
                quad(out, p(k, 0.72), p(k + 1, 0.72), p(k, 1.0), p(k + 1, 1.0));
            }
            let on = |x: f32, y: f32, d: f32| at(lift(in_block(b, x, e).0, d), y);
            tab(design, thumbs, j, &on, Vec3::new(n.x, 0.0, n.y), 0.0, out);
        }
    }
}

/// The notches through the leaves lying on the stacks: each leaf's cut edge round the half-moon,
/// standing on the leaf or the block under it, banded as the block's walls are (`draw`), and on the
/// right the page a notch stops at, in the wall's shade, where a live leaf lies on it. (The walls ran
/// through the blocks only: a notch through a few lying leaves was a hole in flat sheets, its wall lost
/// a leaf's depth on the frame the block's top leaf went live, and its floor its shade when the
/// section's first leaf did.) As a leaf lifts off, its wall and its shade draw back with its edge.
fn lying(book: &Book, thumbs: &Thumbs, rims: &[crate::mesh::Rim<'_>], bare: [f32; 3], paper: [f32; 4], out: &mut Vec<Vertex>) {
    let (step, r) = (book.leaf_step(), thumbs.r);
    for rim in rims {
        // The leaf on top: the later of the two on the left, the earlier on the right.
        let leaf = if rim.left { rim.ends[1] } else { rim.ends[0] - 1 };
        let dir = if rim.left { -1.0 } else { 1.0 };
        // In front of the face underneath, behind its tab (`units` 0); on the leaf's own face, a leaf nearer.
        let v = |p: Vec3, n: Vec3, e: [f32; 3], units: f32| {
            let mut v = vtx(p, DETAIL, n, 0.0, Vec2::ZERO, [e[0], e[1], e[2], 0.0]);
            v.a2[3] = rim.units - 5.0 - units;
            v
        };
        // The top of its stack: nothing lies on it, and the notch starts in it, with its crisp edge.
        let top = !rims.iter().any(|x| x.leaf && x.left == rim.left && x.ends[0] == leaf);
        let ink = [0.55 * bare[0], 0.53 * bare[1], 0.5 * bare[2]];
        for j in thumbs.first_cut(leaf)..thumbs.len() {
            let yj = thumbs.y(j);
            let per = (thumbs.starts[j] / 40).max(2);
            let band = 0.84 + 0.16 / 255.0 * (((leaf / per) as u32 + j as u32 * 31).wrapping_mul(2_246_822_519) >> 24) as f32;
            let floor = !rim.left && rim.ends[0] == thumbs.starts[j];
            let mut was: Option<[Vertex; 6]> = None;
            for k in 0..=SEG {
                let (s, c) = (PI * k as f32 / SEG as f32).sin_cos();
                let (low, e, up, there) = rim.gap(PAGE_WIDTH - r.x * s, yj + r.y * c, step);
                let t = Vec3::new(up.z * dir, 0.0, -up.x * dir);
                let n = (0.4 * Vec3::new(t.x * s, -c, t.z * s) + 0.35 * t + 0.8 * up).normalize_or(Vec3::Z);
                let lit = (0.94 - 0.06 * c) * band;
                let wall = [lit * bare[0], lit * bare[1], lit * bare[2]];
                // The floor's shade: from the wall's foot in to 0.72 of the radius.
                let (inner, _, _, _) = rim.gap(PAGE_WIDTH - 0.72 * r.x * s, yj + 0.72 * r.y * c, step);
                let shade = 1.0 - 0.2 * there;
                // The hairline round the cut, on the leaf it starts in.
                let (l1, e1, _, _) = rim.gap(PAGE_WIDTH - (r.x + 0.035) * s, yj + (r.y + 0.035 * r.y / r.x) * c, step);
                let now = [
                    v(low, n, wall, 0.0),
                    v(low + e * there, n, wall, 0.0),
                    v(low + up * 0.004, up, [shade * paper[0], shade * paper[1], shade * paper[2]], 0.0),
                    v(inner + up * 0.004, up, [paper[0], paper[1], paper[2]], 0.0),
                    v(low + e + up * 0.008, up, ink, 14.0),
                    v(l1 + e1 + up * 0.008, up, ink, 14.0),
                ];
                if let Some(w) = was {
                    quad(out, w[1], now[1], w[0], now[0]);
                    if floor {
                        quad(out, w[3], now[3], w[2], now[2]);
                    }
                    if top && there > 0.0 {
                        quad(out, w[4], now[4], w[5], now[5]);
                    }
                }
                was = Some(now);
            }
        }
    }
}

/// The fore-edge between two leaves, one lying on the other at the top of a stack, for its edge
/// (`mesh::leaf_edges`; `leaf`, the earlier of the two, which every notch through either is cut
/// through): down from the head's corner (`corner`, its radius up the page) to the foot's, left out
/// at those notches (where both are cut there is no edge; where one is, its neighbour's page shows in
/// the notch, with its tab), as a block's is (`draw`), a point every twelfth of the page's height,
/// where a leaf's corner lifts off the next.
pub(crate) fn fore(thumbs: &Thumbs, leaf: usize, corner: f32, out: &mut Vec<Outline>) {
    let h = 0.5 * PAGE_HEIGHT;
    let mut run = |y0: f32, y1: f32| {
        let n = ((y0 - y1) / PAGE_HEIGHT * 12.0).ceil().max(1.0) as usize;
        for i in 0..=n {
            let y = y0 + (y1 - y0) * i as f32 / n as f32;
            out.push(Outline { at: Vec2::new(PAGE_WIDTH, y), n: Vec2::X, v: 0.5 + y / PAGE_HEIGHT, ends: [h; 2], start: i == 0 });
        }
    };
    let mut y0 = h - corner;
    for j in thumbs.first_cut(leaf)..thumbs.len() {
        run(y0, thumbs.y(j) + thumbs.r.y);
        y0 = thumbs.y(j) - thumbs.r.y;
    }
    run(y0, -h + corner);
}

/// A live leaf's depth bias toward the eye, in depth units, as the stage gives it (`Stage::leaf_slots`).
fn leaf_units(book: &Book, l: &books3d_sim::LiveLeaf) -> f32 {
    let split = book.split();
    let left = l.leaf < split;
    let c = if left { split - 1 - l.leaf } else { l.leaf - split }.min(14) as f32;
    let mut d = -2.0 - (14.0 - c) * 8.0 - if left { 0.5 } else { 0.0 };
    if l.angle > 0.0 && l.angle < PI {
        d -= if c == 0.0 { 24.0 } else { 6.0 } * l.angle.cos().abs();
    }
    d
}

/// Tab `j`: a dark tab printed at the fore-edge in the notch's middle, its label on it in the foil's
/// colour, read upright. `on(x, y, lift)` places a point on the page `lift` off it; `units`, its depth
/// bias toward the eye (a live leaf's).
fn tab(design: &Design, thumbs: &Thumbs, j: usize, on: &dyn Fn(f32, f32, f32) -> Vec3, n: Vec3, units: f32, out: &mut Vec<Vertex>) {
    let (r, yj) = (thumbs.r, thumbs.y(j));
    let c = design.cover;
    let ink = [c[0], c[1], c[2], 0.0];
    let (x0, x1) = (PAGE_WIDTH - 0.78 * r.x, PAGE_WIDTH);
    let (y0, y1) = (yj - 0.62 * r.y, yj + 0.62 * r.y);
    let v = |x: f32, y: f32, d: f32, e: [f32; 4]| {
        let mut v = vtx(on(x, y, d), DETAIL, n, 0.0, Vec2::ZERO, e);
        v.a2[3] = units;
        v
    };
    quad(out, v(x0, y0, 0.006, ink), v(x1, y0, 0.006, ink), v(x0, y1, 0.006, ink), v(x1, y1, 0.006, ink));
    // The label, as strokes, as wide as the tab allows and at most 0.55 of its height.
    let label: Vec<u8> = thumbs.labels[j].iter().copied().filter(|g| *g > 0 && (*g as usize) <= GLYPHS.len()).collect();
    if label.is_empty() {
        return;
    }
    let a = design.accent;
    let gold = [a[0], a[1], a[2], 0.0];
    let wide = 0.86 * (x1 - x0);
    let unit = (0.55 * (y1 - y0) / 6.0).min(wide / (5.0 * label.len() as f32 - 1.0));
    let mirror = if design.rtl { -1.0 } else { 1.0 };
    let cx = 0.5 * (x0 + x1);
    let left = -0.5 * unit * (5.0 * label.len() as f32 - 1.0);
    let stroke = 0.16 * unit * 6.0 / 4.0;
    for (i, g) in label.iter().enumerate() {
        for line in GLYPHS[*g as usize - 1].split(|c| *c == b'|') {
            let pts: Vec<Vec2> = line
                .split(|c| *c == b' ')
                .filter_map(|d| match d {
                    [x, y] => Some(Vec2::new(f32::from(x - b'0'), f32::from(y - b'0'))),
                    _ => None,
                })
                .map(|g| Vec2::new(cx + mirror * (left + (5.0 * i as f32 + g.x) * unit), yj + (g.y - 3.0) * unit * thumbs.r.y / thumbs.r.x))
                .collect();
            for w in pts.windows(2) {
                let d = (w[1] - w[0]).normalize_or(Vec2::X);
                let s = Vec2::new(-d.y, d.x) * 0.5 * stroke;
                let e = d * 0.5 * stroke;
                let p = |q: Vec2| v(q.x, q.y, 0.01, gold);
                quad(out, p(w[0] - s - e), p(w[1] - s + e), p(w[0] + s - e), p(w[1] + s + e));
            }
        }
    }
}

#[cfg(test)]
/// A label packed as `Design::more` holds it: up to four characters, A to Z (either case) and 0 to 9,
/// six bits each (others left out).
pub(crate) fn pack(label: &str) -> f32 {
    label
        .chars()
        .filter_map(|c| match c.to_ascii_uppercase() {
            c @ 'A'..='Z' => Some(c as u32 - 'A' as u32 + 1),
            c @ '0'..='9' => Some(c as u32 - '0' as u32 + 27),
            _ => None,
        })
        .take(4)
        .enumerate()
        .map(|(i, g)| g << (6 * i))
        .sum::<u32>() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use books3d_sim::Params;

    fn design(labels: &[&str]) -> Design {
        let mut more = crate::MORE;
        more[9] = labels.len() as f32;
        for (j, l) in labels.iter().enumerate() {
            more[10 + j] = pack(l);
        }
        Design { more, ..Design::default() }
    }

    #[test]
    fn sections_spread_through_the_book_and_each_notch_cuts_the_leaves_before_its_own() {
        let d = design(&["A", "B", "C", "WXYZ"]);
        let t = Thumbs::of(&d, 82).expect("a thumb index");
        assert_eq!(t.starts, vec![1, 21, 41, 61]);
        assert_eq!(t.labels[3], [23, 24, 25, 26]);
        // A leaf in the front matter is cut by every notch; one in the second section by the third on.
        assert_eq!((t.first_cut(0), t.first_cut(20), t.first_cut(21), t.first_cut(60), t.first_cut(81)), (0, 1, 2, 3, 4));
        // Placed sections, and none at all.
        let mut placed = d.clone();
        placed.more[36..40].copy_from_slice(&[3.0, 11.0, 0.0, 70.0]);
        assert_eq!(Thumbs::of(&placed, 82).expect("placed").starts, vec![2, 10, 41, 69]);
        assert!(Thumbs::of(&Design::default(), 82).is_none());
        // Stepped down the fore-edge from the head, inside the page, notches apart and round as drawn.
        assert!(t.y(0) > t.y(1) && t.y(3) > -0.5 * PAGE_HEIGHT && t.y(0) < 0.5 * PAGE_HEIGHT);
        assert!(t.y(0) - t.y(1) > 2.0 * t.r.y);
        assert!((radius(4, 1.3).y * 1.3 - radius(4, 1.3).x).abs() < 1e-6);
        assert_eq!(uniform(&d), [4.0, t.r.x, 1.0]);
    }

    #[test]
    fn a_live_leaf_has_its_fore_edge_round_the_notches_cut_through_it() {
        let t = Thumbs::of(&design(&["A", "B", "C", "D"]), 82).expect("a thumb index");
        // Between leaf 20 and the next (the second section's first), the third notch on is cut through
        // both and the second through leaf 20 alone (the next leaf's page shows there, with its tab):
        // the edge runs in four pieces, and none of it lies in those notches.
        for (leaf, runs) in [(0, 5), (20, 4), (21, 3), (81, 1)] {
            let mut line = Vec::new();
            fore(&t, leaf, 0.05, &mut line);
            assert_eq!(line.iter().filter(|o| o.start).count(), runs, "leaf {leaf}");
            assert!(line[0].start && line.iter().all(|o| o.at.x == PAGE_WIDTH && o.n == Vec2::X));
            for j in 0..t.len() {
                let inside = line.iter().any(|o| (o.at.y - t.y(j)).abs() < 0.99 * t.r.y);
                assert_eq!(inside, j < t.first_cut(leaf), "leaf {leaf}, notch {j}");
            }
            // From the head's corner to the foot's, a point at least every twelfth of the height.
            assert!((line[0].at.y - (0.5 * PAGE_HEIGHT - 0.05)).abs() < 1e-5 && (line[line.len() - 1].at.y + 0.5 * PAGE_HEIGHT - 0.05).abs() < 1e-5);
            assert!(line.windows(2).all(|w| w[1].start || w[0].at.y - w[1].at.y <= PAGE_HEIGHT / 12.0 + 1e-5));
        }
    }

    #[test]
    fn the_fore_edge_is_cut_round_the_notches_whose_floors_carry_their_tabs() {
        let d = design(&["A", "B", "C", "D"]);
        let mut book = Book::new(82, 21, 1.0, Params::default());
        for _ in 0..240 {
            book.step(1.0 / 60.0, 16.0);
        }
        let t = Thumbs::of(&d, 82).expect("a thumb index");
        let (mut edges, mut details) = (Vec::new(), Vec::new());
        draw(&book, &d, &t, 0.0, Some(&mut edges), Some(&mut details));
        assert!(!edges.is_empty() && !details.is_empty());
        // Open at the second section: the right block's top leaf is cut by the third and fourth
        // notches, so no fore-edge face lies at its top in their middles; the first notch's (wholly in
        // the left block) is cut there, and not the second's (it starts on the right).
        let right = book.block(1);
        let top = right.layers[0][books3d_sim::BLOCK_NODES - 1];
        let at_top = |j: usize| {
            edges.iter().any(|v| v.a0[0] > PAGE_WIDTH - 0.01 && (v.a0[1] - t.y(j)).abs() < 0.5 * t.r.y && (Vec2::new(v.a0[0], v.a0[2]) - top).length() < 1e-3)
        };
        assert!(!at_top(2) && !at_top(3));
        // The tabs: dark (the cover's colour), each with its label's strokes in the foil's.
        let cover = [d.cover[0], d.cover[1], d.cover[2]];
        assert!(details.iter().any(|v| v.a0[3] == DETAIL && v.a3[..3] == cover));
        assert!(details.iter().any(|v| v.a3[..3] == d.accent[..]));
        // A plain book is cut nowhere.
        assert!(Thumbs::of(&Design::default(), 82).is_none());
        // A key goes to the first section whose label has its letter; a letter on no tab, nowhere.
        let three = design(&["AB", "CD", "E"]);
        assert_eq!(keyed(&three, 82, 4), Some(Thumbs::of(&three, 82).expect("three tabs").starts[1]));
        assert_eq!(keyed(&d, 82, 26), None);
        // A section's first leaf turning carries its tab over with it.
        let mut turning = Book::new(82, 21, 1.0, Params::default());
        for _ in 0..240 {
            turning.step(1.0 / 60.0, 16.0);
        }
        turning.flip(1);
        for _ in 0..12 {
            turning.step(1.0 / 60.0, 16.0);
        }
        let leaf = turning.live().iter().find(|l| l.leaf == 21).expect("the turning leaf");
        assert!(leaf.render_angle > 0.1 && leaf.render_angle < PI - 0.1, "{}", leaf.render_angle);
        let (mut edges, mut details) = (Vec::new(), Vec::new());
        draw(&turning, &d, &t, 0.0, Some(&mut edges), Some(&mut details));
        let tip = on_leaf(leaf, PAGE_WIDTH, t.y(1));
        assert!(details.iter().any(|v| v.a3[..3] == cover && (Vec3::from_slice(&v.a0[..3]) - tip).length() < 1.0));
    }

    #[test]
    fn a_notch_has_its_wall_through_the_leaves_lying_on_the_stack() {
        let d = design(&["A", "B", "C", "D"]);
        let t = Thumbs::of(&d, 82).expect("a thumb index");
        let mut book = Book::new(82, 21, 1.0, Params::default());
        for _ in 0..240 {
            book.step(1.0 / 60.0, 16.0);
        }
        // Open at the second section: its first leaf lies on top of the right stack, cut by the third
        // and fourth notches. Each has its wall up to that leaf's face (the half-moon's innermost
        // point there), in bare paper; the second, which stops at that leaf, has none through it.
        let bare = 0.97 * d.paper[0];
        let walled = |book: &Book, leaf: usize, j: usize| {
            let l = book.live().iter().find(|l| l.leaf == leaf).expect("a live leaf");
            let at = on_leaf(l, PAGE_WIDTH - t.r.x, t.y(j));
            let mut details = Vec::new();
            draw(book, &d, &t, 0.0, None, Some(&mut details));
            details.iter().any(|v| v.a0[3] == DETAIL && v.a3[0] > 0.7 * bare && v.a3[0] < bare && (Vec3::from_slice(&v.a0[..3]) - at).length() < 1e-3)
        };
        assert!(walled(&book, 21, 2) && walled(&book, 21, 3) && !walled(&book, 21, 1));
        // And through the leaf under it, and on the left through the last leaf turned (the first
        // section's, which every notch but the first is cut through).
        assert!(walled(&book, 22, 2) && walled(&book, 20, 1) && !walled(&book, 20, 0));
        // A leaf in the air has no wall: it goes back to the leaf under as the leaf lifts off.
        book.flip(1);
        for _ in 0..20 {
            book.step(1.0 / 60.0, 16.0);
        }
        let turning = book.live().iter().find(|l| l.leaf == 21).expect("the turning leaf");
        assert!(turning.render_angle > 0.4 && turning.render_angle < PI - 0.4, "{}", turning.render_angle);
        assert!(!walled(&book, 21, 2) && walled(&book, 22, 2));
    }

    #[test]
    fn the_edges_and_the_details_are_each_built_alone_as_they_are_together() {
        let d = design(&["A", "B", "C", "D"]);
        let t = Thumbs::of(&d, 82).expect("a thumb index");
        let mut book = Book::new(82, 21, 1.0, Params::default());
        let same = |a: &[Vertex], b: &[Vertex]| bytemuck::cast_slice::<_, u8>(a) == bytemuck::cast_slice::<_, u8>(b);
        // Settling open, a leaf's corner lifted under the pointer, through two turns, closing: a pass
        // that asks for the blocks' edges alone, or the details alone, gets what one asking for both does.
        for f in 0..420 {
            if f == 240 {
                book.set_hover(Some(books3d_sim::Hover { ndc: Vec2::new(0.5, 0.0), hit: Some(books3d_sim::Hit { left: false, u: 0.9, v: 0.5, edge: None }) }));
            } else if f == 270 || f == 300 {
                book.flip(1);
            } else if f == 380 {
                book.set_open(false);
            }
            book.step(1.0 / 60.0, 16.0 * f as f64);
            let (mut edges, mut details, mut alone) = (Vec::new(), Vec::new(), [Vec::new(), Vec::new()]);
            draw(&book, &d, &t, 0.05, Some(&mut edges), Some(&mut details));
            draw(&book, &d, &t, 0.05, Some(&mut alone[0]), None);
            draw(&book, &d, &t, 0.05, None, Some(&mut alone[1]));
            assert!(same(&edges, &alone[0]) && same(&details, &alone[1]), "frame {f}");
            assert!(!(60..=400).contains(&f) || !edges.is_empty() && !details.is_empty(), "frame {f}");
        }
    }
}
