//! The meshes built on the CPU each frame from the physics' profiles: the blocks' page faces and
//! edges, and the boards with the spine between them. Everything is in the page frame: x across from
//! the spine, y up the page, z through the stack.

use crate::gpu::{Draw, Pipe, MAX_BOOKS};
use crate::{BOARD_SQUARE, SPINE_BULGE};
use books3d_sim::{Book, CurlUniforms, LiveLeaf, BLOCK_NODES, BOARD, NODES, PAGE_HEIGHT, PAGE_WIDTH};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

/// Four vec4s: position and kind, normal and a scalar, uv, extra.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct Vertex {
    pub(crate) a0: [f32; 4],
    pub(crate) a1: [f32; 4],
    pub(crate) a2: [f32; 4],
    pub(crate) a3: [f32; 4],
}

#[inline(never)]
pub(crate) fn vtx(p: Vec3, kind: f32, n: Vec3, w: f32, uv: Vec2, extra: [f32; 4]) -> Vertex {
    Vertex { a0: [p.x, p.y, p.z, kind], a1: [n.x, n.y, n.z, w], a2: [uv.x, uv.y, 0.0, 0.0], a3: extra }
}

/// A chain node at height `y` in the page frame.
pub(crate) fn at(n: Vec2, y: f32) -> Vec3 {
    Vec3::new(n.x, y, n.y)
}

fn left_normal(t: Vec2) -> Vec3 {
    Vec3::new(-t.y, 0.0, t.x)
}

fn tangent(nodes: &[Vec2], k: usize) -> Vec2 {
    let a = nodes[k.saturating_sub(1)];
    let b = nodes[(k + 1).min(nodes.len() - 1)];
    (b - a).normalize_or(Vec2::X)
}

/// A point on live leaf `l`, `x` across its page from the spine and `y` up it from its middle (the
/// page frame), where the vertex shader puts it (`deform` in book.wgsl): rolled by the curl beyond
/// its pivot line, laid along its chain (a cubic Hermite through the nodes), off neither face.
pub(crate) fn on_leaf(l: &LiveLeaf, x: f32, y: f32) -> Vec3 {
    rolled(&l.nodes, &l.curl_uniforms, x, y)
}

/// A point on a page lying along the curve through `n` (nodes evenly spread across it), rolled by the
/// curl `c`, as `on_leaf`.
#[inline(never)]
fn rolled(n: &[Vec2], c: &CurlUniforms, x: f32, y: f32) -> Vec3 {
    let (w, h) = (PAGE_WIDTH, PAGE_HEIGHT);
    let nodes = n.len();
    let seg = w / (nodes - 1) as f32;
    let tangent = |i: usize| (n[(i + 1).min(nodes - 1)] - n[i.saturating_sub(1)]).normalize_or(Vec2::X);
    let dir = Vec2::new(c.angle.cos(), c.angle.sin());
    // The curl: the page rolled about the pivot line, beyond it.
    let xi = (Vec2::new(x, y) - Vec2::new(c.pivot_u * w, (c.pivot_v - 0.5) * h)).dot(dir);
    let (mut along, mut lift) = (0.0, 0.0);
    if c.amount > 1e-5 && xi > 0.0 {
        let span = c.span.max(1e-3);
        let step = span / 64.0;
        let mut roll = Vec2::ZERO;
        let mut i = 0.0;
        while i < xi / step && i < 128.0 {
            let sc = ((i + 0.5) * step / span).clamp(0.0, 1.0);
            let a = (c.amount * sc.powf(c.power)).min(PI);
            roll += Vec2::new(a.cos(), a.sin()) * step * (1.0 + c.stretch * sc) * (xi / step - i).clamp(0.0, 1.0);
            i += 1.0;
        }
        along = roll.x - xi;
        lift = roll.y.max(0.0);
    }
    // The chain under the rolled point.
    let x_land = x + along * dir.x;
    let uc = (x_land / w).clamp(0.0, 1.0);
    let k = uc * (nodes - 1) as f32;
    let i0 = (k as usize).min(nodes - 2);
    let t = k - i0 as f32;
    let (m0, m1) = (tangent(i0) * seg, tangent(i0 + 1) * seg);
    let (t2, t3) = (t * t, t * t * t);
    let pos = (2.0 * t3 - 3.0 * t2 + 1.0) * n[i0] + (t3 - 2.0 * t2 + t) * m0 + (-2.0 * t3 + 3.0 * t2) * n[i0 + 1] + (t3 - t2) * m1;
    let d = (6.0 * t2 - 6.0 * t) * n[i0] + (3.0 * t2 - 4.0 * t + 1.0) * m0 + (-6.0 * t2 + 6.0 * t) * n[i0 + 1] + (3.0 * t2 - 2.0 * t) * m1;
    let tl = d.normalize_or(Vec2::X);
    let tl = Vec3::new(tl.x, 0.0, tl.y);
    let nout = tl.cross(Vec3::Y).normalize() * c.lift_sign;
    Vec3::new(pos.x, y + along * dir.y, pos.y) + tl * (x_land - uc * w) + lift * nout
}

pub(crate) fn quad(out: &mut Vec<Vertex>, a: Vertex, b: Vertex, c: Vertex, d: Vertex) {
    out.extend_from_slice(&[a, b, c, b, d, c]);
}

/// The page shown by a leaf's face: −1 for the endpapers (the first and last leaf). A zine's first
/// and last leaves are its covers: −2 the front outside, −3 the back, blank (2) inside. The pages
/// between count from 3: content page `n` (from 0) is page id `n + 3`.
pub(crate) fn page_id(leaf: usize, leaves: usize, front: bool, zine: bool) -> f32 {
    if leaf == 0 || leaf + 1 >= leaves {
        if zine {
            return match (leaf == 0, front) {
                (true, true) => -2.0,
                (false, false) => -3.0,
                _ => 2.0,
            };
        }
        return -1.0;
    }
    (2 * leaf + if front { 1 } else { 2 }) as f32
}

/// The content page (from 0) a page id shows, if any.
pub(crate) fn content_page(id: f32) -> Option<usize> {
    (id >= 3.0).then(|| id as usize - 3)
}

/// A page face's two layers in the page store (shown, under; −1 for none), packed into one float.
pub(crate) fn pack_layers(shown: f32, under: f32) -> f32 {
    (shown + LAYER_BASE) + 4096.0 * (under + LAYER_BASE)
}

/// What a packed layer is offset by: a layer is −1 for none, or `−2 − c` for cell `c` of the atlas
/// (`LAYER_BASE` in book.wgsl).
const LAYER_BASE: f32 = 1024.0;

/// Rows up a gathered chunk's page height: it rolls and twists there, unlike a block.
const CHUNK_ROWS: usize = 12;

/// A gathered chunk's three layers (as `Block::layers`) as points over the page, `CHUNK_ROWS` + 1 rows
/// of `BLOCK_NODES` from the foot: each rolled by the curl its top leaf (turning over it) hands it, as
/// that leaf is, then twisted about the spine, rising toward the end of its height nearer where it was
/// held. None for a jump's chunk, or with none.
#[inline(never)]
fn chunk_grid(book: &Book) -> Option<[Vec<Vec3>; 3]> {
    let c = book.chunk().filter(|c| c.gesture)?;
    let open = book.page_progress();
    let twist = c.twist(open * open);
    let b = book.block(2);
    let spine = b.layers[1][0];
    Some(std::array::from_fn(|layer| {
        let mut g = Vec::with_capacity((CHUNK_ROWS + 1) * BLOCK_NODES);
        for r in 0..=CHUNK_ROWS {
            let v = r as f32 / CHUNK_ROWS as f32;
            let (sin, cos) = (twist * c.twist_at(v)).sin_cos();
            for k in 0..BLOCK_NODES {
                let p = rolled(&b.layers[layer], &c.curl, PAGE_WIDTH * k as f32 / (BLOCK_NODES - 1) as f32, (v - 0.5) * PAGE_HEIGHT);
                let d = Vec2::new(p.x, p.z) - spine;
                g.push(Vec3::new(spine.x + d.x * cos - d.y * sin, p.y, spine.y + d.x * sin + d.y * cos));
            }
        }
        g
    }))
}

/// The page faces of both blocks and of a chunk turning over, for the page shader: the face toward
/// the reader (or, closed, toward the other half) and the one underneath, with their layers in the
/// page store (`layer_of` a page id). The chunk is drawn in front of the stacks it leaves (a
/// stronger depth bias: factor −1.5, −160 units, against the blocks' 1, 4). Its faces come last;
/// returns how many vertices they are, as the slope factor is its own pipeline's.
pub(crate) fn block_faces(book: &Book, design: &crate::Design, layer_of: &dyn Fn(f32) -> f32, out: &mut Vec<Vertex>) -> u32 {
    let h = PAGE_HEIGHT;
    let leaves = book.leaf_count();
    let zine = book.paper_covers();
    let grid = chunk_grid(book);
    let mut chunk = 0;
    for side in 0..3 {
        let units = if side == 2 { CHUNK_UNITS } else { BLOCK_UNITS };
        let start = out.len();
        let b = book.block(side);
        if b.hi <= b.lo {
            continue;
        }
        let left = side == 0;
        // The inner face shows the back of the left block's last leaf or the front of the right
        // block's first; the outer face the other way round.
        for (layer, back) in [(0usize, left), (2, !left)] {
            let prof = &b.layers[layer];
            let leaf = if back { b.hi - 1 } else { b.lo };
            let (shown, under) = (page_id(leaf, leaves, !back, zine), page_id(leaf, leaves, back, zine));
            // A pad's card cover turning over with the leaves under it is under its board (the
            // `binding` part's): its own outside, drawn in front of the stacks as a chunk's faces are,
            // came through the board in ragged streaks.
            if side == 2 && shown < -1.5 && design.binding == crate::SPIRAL_BOARDS {
                continue;
            }
            let bleed = if shown < 0.0 { 0.0 } else { 1.0 };
            let page = [shown, under, if back { 1.0 } else { 0.0 }, pack_layers(layer_of(shown), layer_of(under))];
            let s = if back { -1.0 } else { 1.0 };
            if let Some(g) = grid.as_ref().filter(|_| side == 2) {
                // Normals across the grid, between the neighbours either side.
                let at = |k: usize, r: usize| g[layer][r * BLOCK_NODES + k];
                let v = |k: usize, r: usize| {
                    let across = at((k + 1).min(BLOCK_NODES - 1), r) - at(k.saturating_sub(1), r);
                    let up = at(k, (r + 1).min(CHUNK_ROWS)) - at(k, r.saturating_sub(1));
                    let uv = Vec2::new(k as f32 / (BLOCK_NODES - 1) as f32, r as f32 / CHUNK_ROWS as f32);
                    let mut v = vtx(at(k, r), 0.0, across.cross(up).normalize_or(Vec3::Z) * s, bleed, uv, page);
                    v.a2[3] = units;
                    v
                };
                for r in 0..CHUNK_ROWS {
                    for k in 0..BLOCK_NODES - 1 {
                        quad(out, v(k, r), v(k + 1, r), v(k, r + 1), v(k + 1, r + 1));
                    }
                }
                continue;
            }
            let v = |k: usize, up: bool| {
                let n = left_normal(tangent(prof, k)) * s;
                let y = if up { 0.5 * h } else { -0.5 * h };
                let mut v = vtx(at(prof[k], y), 0.0, n, bleed, Vec2::new(k as f32 / (BLOCK_NODES - 1) as f32, if up { 1.0 } else { 0.0 }), page);
                v.a2[3] = units;
                v
            };
            for k in 0..BLOCK_NODES - 1 {
                quad(out, v(k, false), v(k + 1, false), v(k, true), v(k + 1, true));
            }
        }
        if side == 2 {
            chunk = (out.len() - start) as u32;
        }
    }
    chunk
}

/// The blocks' page faces' polygon offset: the slope factor (the face pipeline's depth bias) and
/// units (in the vertex shader).
pub(crate) const BLOCK_SLOPE: f32 = 1.0;
pub(crate) const BLOCK_UNITS: f32 = 4.0;
/// A turning chunk's, drawn in front of the stacks it leaves.
pub(crate) const CHUNK_SLOPE: f32 = -1.5;
pub(crate) const CHUNK_UNITS: f32 = -160.0;

/// The blocks' edges (fore-edge, spine side, head and foot), for the paper-edge material. uv samples
/// the edge texture: x across the sheets, y along the edge.
fn block_edges(book: &Book, _: &crate::Design, out: &mut Vec<Vertex>) {
    let (w, h) = (PAGE_WIDTH, PAGE_HEIGHT);
    let leaves = book.leaf_count() as f32;
    let grid = chunk_grid(book);
    for side in 0..3 {
        let b = book.block(side);
        if b.hi <= b.lo {
            continue;
        }
        let left = side == 0;
        // A point of the block: layer, node across and row up (`rows` of them; a gathered chunk's
        // rolled and twisted).
        let g = grid.as_ref().filter(|_| side == 2);
        let rows = if g.is_some() { CHUNK_ROWS } else { 1 };
        let p =
            |layer: usize, k: usize, r: usize| g.map_or_else(|| at(b.layers[layer][k], (r as f32 / rows as f32 - 0.5) * h), |g| g[layer][r * BLOCK_NODES + k]);
        let tex_x = |layer: usize| edge_u(b, left, layer, leaves);
        let thick = (b.layers[0][0] - b.layers[2][0]).length();
        // Edge AO: the distance from the face on the board, from the spine, from the foot and the head.
        let ao = |layer: usize, k: usize, y: f32, cap: bool| {
            let along = w * k as f32 / (BLOCK_NODES - 1) as f32;
            let (foot, head) = if cap { (h, h) } else { (y + 0.5 * h, 0.5 * h - y) };
            [(2 - layer) as f32 * 0.5 * thick, along, foot, head]
        };
        // How shut the block's board is (1 shut … 0 open past 0.12 rad): it shades the edges beside it.
        let occ = if side < 2 { 1.0 - books3d_sim::smoothstep01(book.board_angles()[side] / 0.12) } else { 0.0 };
        // Head and foot: the cross-section between the layers.
        for (y, ny, r) in [(0.5 * h, 1.0, rows), (-0.5 * h, -1.0, 0)] {
            let n = Vec3::new(0.0, ny, 0.0);
            let v = |layer: usize, k: usize| {
                let u = k as f32 / (BLOCK_NODES - 1) as f32;
                vtx(p(layer, k, r), 0.0, n, occ, Vec2::new(tex_x(layer), u), ao(layer, k, y, true))
            };
            for layer in 0..2 {
                for k in 0..BLOCK_NODES - 1 {
                    quad(out, v(layer, k), v(layer, k + 1), v(layer + 1, k), v(layer + 1, k + 1));
                }
            }
        }
        // Fore-edge and spine side: down the page, across the layers.
        for (k, outward) in [(BLOCK_NODES - 1, 1.0), (0, -1.0)] {
            let t = tangent(&b.layers[1], k) * outward;
            let n = Vec3::new(t.x, 0.0, t.y);
            let v = |layer: usize, r: usize| {
                let up = r as f32 / rows as f32;
                vtx(p(layer, k, r), 0.0, n, occ, Vec2::new(tex_x(layer), up), ao(layer, k, (up - 0.5) * h, false))
            };
            for layer in 0..2 {
                for r in 0..rows {
                    quad(out, v(layer, r), v(layer + 1, r), v(layer, r + 1), v(layer + 1, r + 1));
                }
            }
        }
    }
}

/// Where across the edge texture (its sheets) a block's layer is: the texture spans the book's leaves,
/// so a leaf keeps its sheets whichever block it lies in, and as a live leaf (`leaf_edges`). A block's
/// first layer is the surface of its last leaf on the left, of its first on the right, less how far
/// it is seated in (a block that has just taken a leaf in: its face settles out through that leaf).
pub(crate) fn edge_u(b: &books3d_sim::Block, left: bool, layer: usize, leaves: f32) -> f32 {
    let through = b.seat + ((b.hi - b.lo) as f32 - b.seat) * 0.5 * layer as f32;
    if left {
        (b.hi as f32 - through) / leaves
    } else {
        (b.lo as f32 + through) / leaves
    }
}

/// A surface of the stack the page edges run between: a block's layer (a gathered chunk's over its
/// grid) or a live leaf.
#[derive(Clone, Copy)]
enum Face<'a> {
    Layer(&'a [Vec2; BLOCK_NODES], Option<&'a Vec<Vec3>>),
    Leaf(&'a LiveLeaf),
}

impl Face<'_> {
    /// Its point `x` across from the spine and `y` up from the middle of the page.
    fn at(&self, x: f32, y: f32) -> Vec3 {
        let k = x / PAGE_WIDTH * (BLOCK_NODES - 1) as f32;
        let i = (k as usize).min(BLOCK_NODES - 2);
        match self {
            // (A gathered chunk's rolls and twists up its height: its grid's nearest row.)
            Face::Layer(_, Some(g)) => {
                let r = (((y / PAGE_HEIGHT + 0.5) * CHUNK_ROWS as f32 + 0.5) as usize).min(CHUNK_ROWS) * BLOCK_NODES;
                g[r + i].lerp(g[r + i + 1], k - i as f32)
            }
            Face::Layer(l, None) => at(l[i].lerp(l[i + 1], k - i as f32), y),
            Face::Leaf(l) => on_leaf(l, x, y),
        }
    }

    /// Its direction across at `x`, away from the spine.
    fn across(&self, x: f32) -> Vec2 {
        let u = x / PAGE_WIDTH;
        match self {
            Face::Layer(l, _) => tangent(*l, (u * (BLOCK_NODES - 1) as f32 + 0.5) as usize),
            Face::Leaf(l) => tangent(&l.nodes, (u * (NODES - 1) as f32 + 0.5) as usize),
        }
    }
}

/// Something in the stack, in leaf order: a block or a live leaf, with its faces toward the leaves
/// before it and after it, where across the edge texture each is (in leaves), its angle from the
/// right stack, and its face's depth units.
struct Stacked<'a> {
    lo: usize,
    hi: usize,
    faces: [Face<'a>; 2],
    u: [f32; 2],
    angle: f32,
    units: f32,
    leaf: bool,
}

/// Two neighbours in the stack with a page edge to draw between them: the one underneath (as the
/// reader sees the stack), the one lying on it, and how near their angles are (1 … 0).
pub(crate) struct Rim<'a> {
    lower: Face<'a>,
    upper: Face<'a>,
    /// Where across the edge texture each is, in leaves.
    pub(crate) u: [f32; 2],
    pub(crate) left: bool,
    near: f32,
    pub(crate) units: f32,
    /// The leaves the two are, or begin at, and whether the one underneath is a leaf.
    pub(crate) ends: [usize; 2],
    pub(crate) leaf: bool,
    /// Whether more edge is drawn under the one underneath (the block's own, or its edge to the next).
    on: bool,
}

/// How far in from the head and the foot an edge covers the leaf it is drawn on, in leaves: what
/// shows of it past the leaf above's own head or foot, half a leaf higher, seen from 20° or more.
const RIM_IN: f32 = 3.0;

impl Rim<'_> {
    /// The earlier of the two leaves the edge lies between.
    pub(crate) fn earlier(&self) -> usize {
        self.ends[usize::from(self.left)] - 1
    }

    /// Where the outline passes `(x, y)` on the page, facing `n` in it: the point on the one
    /// underneath, the edge's other end further in on the same face, and how much of the edge is
    /// there (1 with the one above lying on it … 0 once that has lifted off). The edge lies on the
    /// face underneath, out from under the leaf above: across from that leaf's own end to this one's
    /// (the stack's ends are stepped, each leaf a little further out than the one on it), and in
    /// from the head and the foot. As the leaf above lifts (more than a leaf and a quarter off) the
    /// edge draws back to the rim, gone by two and a half leaves: a leaf in the air has no edge.
    pub(crate) fn at(&self, x: f32, y: f32, n: Vec2, step: f32) -> (Vec3, Vec3, f32) {
        let (l, e, up, c) = self.gap(x, y, step);
        let along = (e - up * e.dot(up)).clamp_length_max(6.0 * step) - Vec3::Y * (RIM_IN * step * n.y);
        (l, l + along * c, c)
    }

    /// Between the two at `(x, y)` on the page: the point on the one underneath, from it to the one
    /// above's, the way off the one underneath toward the reader, and how much of an edge is there (`at`).
    pub(crate) fn gap(&self, x: f32, y: f32, step: f32) -> (Vec3, Vec3, Vec3, f32) {
        let l = self.lower.at(x, y);
        let e = self.upper.at(x, y) - l;
        let up = left_normal(self.lower.across(x)) * if self.left { -1.0 } else { 1.0 };
        (l, e, up, self.near * (1.0 - books3d_sim::smoothstep(1.25 * step, 2.5 * step, e.dot(up))))
    }
}

/// The neighbours in the stack with an edge between them: a live leaf and the leaf or block it lies
/// on, wherever a leaf is drawn (blocks lying on each other meet face to face).
pub(crate) fn rims<'a>(book: &'a Book, grid: Option<&'a [Vec<Vec3>; 3]>) -> Vec<Rim<'a>> {
    let mut out = Vec::new();
    if !book.leaves_shown() {
        return out;
    }
    let block = |side: usize| {
        let b = book.block(side);
        let g = |layer: usize| grid.filter(|_| side == 2).map(|g| &g[layer]);
        // The first layer faces the reader: the left block's last leaf, the others' first.
        let (first, last) = (Face::Layer(&b.layers[0], g(0)), Face::Layer(&b.layers[2], g(2)));
        let (faces, angle, units) = match (side, book.chunk()) {
            (0, _) => ([last, first], PI, 0.0),
            (2, Some(c)) => ([first, last], c.angle(), CHUNK_UNITS),
            _ => ([first, last], 0.0, 0.0),
        };
        // (Its face toward the reader where it is seated, as its own edge has it: `edge_u`.)
        let u = if side == 0 { [b.lo as f32, b.hi as f32 - b.seat] } else { [b.lo as f32 + b.seat, b.hi as f32] };
        (b.hi > b.lo).then_some(Stacked { lo: b.lo, hi: b.hi, faces, u, angle, units, leaf: false })
    };
    // The stack in leaf order: the left block, the live leaves drawn (the chunk among them), the
    // right block.
    let mut stack: Vec<Stacked<'_>> = Vec::with_capacity(16);
    stack.extend(block(0));
    let mut chunk = block(2);
    for l in book.live().iter().filter(|l| l.visible()) {
        if chunk.as_ref().is_some_and(|c| c.lo <= l.leaf) {
            stack.extend(chunk.take());
        }
        let u = l.place() + 0.5;
        stack.push(Stacked {
            lo: l.leaf,
            hi: l.leaf + 1,
            faces: [Face::Leaf(l); 2],
            u: [u; 2],
            angle: l.render_angle,
            units: leaf_units(l, book.split()),
            leaf: true,
        });
    }
    stack.extend(chunk);
    stack.extend(block(1));
    for pair in stack.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let near = 1.0 - books3d_sim::smoothstep(0.1, 0.35, (a.angle - b.angle).abs());
        if a.hi != b.lo || !(a.leaf || b.leaf) || near <= 0.0 {
            continue;
        }
        // On the right the later leaf is underneath, on the left the earlier.
        let left = b.angle >= 0.5 * PI;
        let (low, high, i) = if left { (a, b, 1) } else { (b, a, 0) };
        out.push(Rim {
            lower: low.faces[i],
            upper: high.faces[1 - i],
            u: [low.u[i], high.u[1 - i]],
            left,
            near,
            units: low.units,
            ends: [low.lo, high.lo],
            leaf: low.leaf,
            on: !low.leaf,
        });
    }
    for i in 0..out.len() {
        out[i].on |= out[i].leaf && out.iter().any(|x| x.ends[1] == out[i].ends[0] && x.left == out[i].left);
    }
    out
}

/// How far an edge runs out past the leaf it is drawn on, over the edge below it: the leaf's own face,
/// laid out on the GPU, can end a hair off where the edge does, and showed as a pale dotted line
/// between the two edges (a third of a pixel on a page 430 px wide).
const RIM_LAP: f32 = 0.0008 * PAGE_WIDTH;

/// A point of a page's outline for its edge: `x` across from the spine and `y` up from the middle,
/// the way the outline faces there in the page, the edge texture's v, the distances from the foot and
/// the head the edge's shading takes, and whether a new run starts here (a square corner, or a gap).
pub(crate) struct Outline {
    pub(crate) at: Vec2,
    pub(crate) n: Vec2,
    pub(crate) v: f32,
    pub(crate) ends: [f32; 2],
    pub(crate) start: bool,
}

/// A square page's outline: along the head, up the fore-edge, along the foot, as a block's edges run
/// (`block_edges`).
fn square() -> Vec<Outline> {
    let (w, h) = (PAGE_WIDTH, PAGE_HEIGHT);
    let mut out = Vec::with_capacity(2 * BLOCK_NODES + CHUNK_ROWS + 1);
    for run in 0..3 {
        let n = if run == 1 { CHUNK_ROWS } else { BLOCK_NODES - 1 };
        for i in 0..=n {
            let f = i as f32 / n as f32;
            // The head, the fore-edge (from the foot up), the foot.
            let s = 1.0 - run as f32;
            out.push(if run == 1 {
                Outline { at: Vec2::new(w, (f - 0.5) * h), n: Vec2::X, v: f, ends: [f * h, h - f * h], start: i == 0 }
            } else {
                Outline { at: Vec2::new(w * f, 0.5 * h * s), n: Vec2::new(0.0, s), v: f, ends: [h; 2], start: i == 0 }
            });
        }
    }
    out
}

/// What of an edge's outline is its own, given the earlier of its two leaves (`leaf_edges`).
pub(crate) type More<'a> = &'a dyn Fn(usize, &mut Vec<Outline>);

/// The edges of the live leaves lying on the stacks, drawn as a block's are: on each leaf (or block
/// face) with a leaf lying on it, what shows of it past that leaf, along `outline`, in the edge
/// material with the edge texture's sheets where a block would have them. So the top of a stack reads
/// as one edge with the block under it, and nothing changes on the frame leaves go live out of a block
/// or a chunk, or back into one. (Live leaves used to be bare sheets: the top few leaves of each stack
/// showed as white steps above the block's band, and a landing chunk's edge turned into them in one
/// frame.) They lie on the leaves' own faces, so they are drawn with the leaves' depth slope, a
/// little in front of the leaf each is on.
pub(crate) fn leaf_edges(book: &Book, outline: &[Outline], more: Option<More<'_>>, out: &mut Vec<Vertex>) {
    let (leaves, step) = (book.leaf_count() as f32, book.leaf_step());
    let grid = chunk_grid(book);
    for rim in rims(book, grid.as_ref()) {
        let occ = 1.0 - books3d_sim::smoothstep01(book.board_angles()[usize::from(!rim.left)] / 0.12);
        let mut prev: Option<([Vertex; 2], f32)> = None;
        // What of the outline is this edge's own (`more`, given the earlier of its two leaves: a thumb
        // index's fore-edge, left out where a notch is cut through either).
        let mut own = Vec::new();
        if let Some(more) = more {
            more(rim.earlier(), &mut own);
        }
        for o in outline.iter().chain(&own) {
            let (low, high, c) = rim.at(o.at.x, o.at.y, o.n, step);
            let t = rim.lower.across(o.at.x);
            let vertex = |p: Vec3, u: f32| {
                // (From the face on the board, as a block's edge counts it.)
                let deep = step * if rim.left { u } else { leaves - u };
                let mut x = vtx(p, 0.0, Vec3::new(t.x * o.n.x, o.n.y, t.y * o.n.x), occ, Vec2::new(u / leaves, o.v), [deep, o.at.x, o.ends[0], o.ends[1]]);
                // In front of the face it lies on by a share of a leaf's thickness in depth units (the
                // leaf above is a whole one nearer); where the fore-edge's and the foot's or head's
                // meet on a leaf's corner, the fore-edge's in front.
                x.a2[3] = rim.units - (400.0 * step).clamp(4.0, 40.0) * (1.0 + 0.25 * o.n.x);
                x
            };
            // Out past the leaf it is on, along its own line, the texture with it.
            let d = low - high;
            // (Not along the head, which the reader sees from the pages' side: there the lap stood a
            // third of a pixel proud of the leaf on top, a broken grey line over the page's far edge.)
            let lap = if rim.on && c > 0.0 { (RIM_LAP / d.length().max(RIM_LAP)).min(1.0) * (1.0 - o.n.y.max(0.0)) } else { 0.0 };
            let now = [vertex(low + d * lap, rim.u[0] + (rim.u[0] - rim.u[1]) * lap), vertex(high, rim.u[1])];
            if let Some((was, _)) = prev.filter(|(_, c0)| !o.start && c0.max(c) > 0.0) {
                quad(out, was[0], was[1], now[0], now[1]);
            }
            prev = Some((now, c));
        }
    }
}

/// A square book's leaves' edges, then its blocks': returns how many vertices the leaves' are.
pub(crate) fn edges(book: &Book, design: &crate::Design, out: &mut Vec<Vertex>) -> u32 {
    let start = out.len();
    leaf_edges(book, &square(), None, out);
    let n = (out.len() - start) as u32;
    block_edges(book, design, out);
    n
}

/// A live leaf's depth units: the leaf nearest the reading position always wins against the stack
/// under it, a leaf in the air the more, and a gathered chunk's top leaf, turning on it, is in front
/// of it.
pub(crate) fn leaf_units(l: &LiveLeaf, split: usize) -> f32 {
    let left = l.leaf < split;
    let c = if left { split - 1 - l.leaf } else { l.leaf - split }.min(14) as f32;
    let mut d = -2.0 - (14.0 - c) * 8.0;
    if left {
        d -= 0.5;
    }
    if l.angle > 0.0 && l.angle < PI {
        d -= if c == 0.0 { 24.0 } else { 6.0 } * l.angle.cos().abs();
    }
    if l.is_handoff() {
        d = d.min(-220.0);
    }
    d
}

/// Cubic Bézier.
fn bezier(p: [Vec2; 4], t: f32) -> Vec2 {
    let u = 1.0 - t;
    p[0] * (u * u * u) + p[1] * (3.0 * u * u * t) + p[2] * (3.0 * u * t * t) + p[3] * (t * t * t)
}

/// A slab between two profiles (`inner`, `outer`), `hc` tall: both faces, the end caps and the head
/// and foot. `kinds`: inner face, outer face, edges. `u0` and `along` give the uv along the profile.
/// `across`: the uv's x runs 0…1 along the whole profile (else in page widths).
pub(crate) fn slab(out: &mut Vec<Vertex>, inner: &[Vec2], outer: &[Vec2], hc: f32, kinds: [f32; 3], caps: [bool; 2], across: bool) {
    let n = inner.len();
    let mut along = vec![0.0f32; n];
    for k in 1..n {
        along[k] = along[k - 1] + (inner[k] - inner[k - 1]).length();
    }
    let span = if across { along[n - 1].max(1e-4) } else { PAGE_WIDTH };
    let (y0, y1) = (-0.5 * hc, 0.5 * hc);
    let uv = |k: usize, y: f32| Vec2::new(along[k] / span, y / PAGE_HEIGHT + 0.5);
    for (prof, kind, sign) in [(inner, kinds[0], 1.0f32), (outer, kinds[1], -1.0)] {
        let v = |k: usize, y: f32| {
            let nrm = (inner[k] - outer[k]).normalize_or(Vec2::Y) * sign;
            vtx(at(prof[k], y), kind, Vec3::new(nrm.x, 0.0, nrm.y), 0.0, uv(k, y), [0.0; 4])
        };
        for k in 0..n - 1 {
            quad(out, v(k, y0), v(k + 1, y0), v(k, y1), v(k + 1, y1));
        }
    }
    for (y, ny) in [(y1, 1.0), (y0, -1.0)] {
        let nrm = Vec3::new(0.0, ny, 0.0);
        let v = |p: Vec2, k: usize| vtx(at(p, y), kinds[2], nrm, 0.0, uv(k, y), [0.0; 4]);
        for k in 0..n - 1 {
            quad(out, v(inner[k], k), v(inner[k + 1], k + 1), v(outer[k], k), v(outer[k + 1], k + 1));
        }
    }
    for (cap, k, dir) in [(caps[0], 0usize, -1.0f32), (caps[1], n - 1, 1.0)] {
        if !cap {
            continue;
        }
        let t = tangent(inner, k) * dir;
        let nrm = Vec3::new(t.x, 0.0, t.y);
        let v = |p: Vec2, y: f32| vtx(at(p, y), kinds[2], nrm, 0.0, uv(k, y), [0.0; 4]);
        quad(out, v(inner[k], y0), v(outer[k], y0), v(inner[k], y1), v(outer[k], y1));
    }
}

/// The spine's back from one board's root (`a`) to the other's, bulging out `bulge` and rounded by
/// `round` (1: a rounded back, whose bulge grows with the book's thickness; 0: flat).
pub(crate) fn spine_curve(a: Vec2, b: Vec2, bulge: f32, round: f32) -> Vec<Vec2> {
    let k = Vec2::new(-(bulge + round * 0.25 * (a - b).length()), 0.0);
    let p = [a, a + k, b + k, b];
    (0..=12).map(|i| bezier(p, i as f32 / 12.0)).collect()
}

/// The spine's outside, across over tall: what a title printed along it has to fit.
pub(crate) fn spine_aspect(book: &Book, round: f32) -> f32 {
    let curve = spine_curve(book.cover(0).outer[0], book.cover(1).outer[0], SPINE_BULGE + BOARD, round);
    let across: f32 = curve.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    across / (PAGE_HEIGHT + 2.0 * BOARD_SQUARE)
}

/// Both boards and the spine joining them, for the board material (kinds: 0 the front board's
/// cloth, 4 the back board's, 5 the spine's; 1 the endpaper inside, 2 edges, 3 the spine's inside),
/// and the endpapers' hinge strips that bridge each board to the block in the gutter.
/// A board book's rounded boards (`slabs` false) are the `binding` part's.
pub(crate) fn boards(book: &Book, round: f32, slabs: bool, out: &mut Vec<Vertex>) {
    // A zine and a paperback have no boards: their covers are their first and last leaves.
    if book.paper_covers() {
        return;
    }
    let hc = PAGE_HEIGHT + 2.0 * BOARD_SQUARE;
    for (side, cloth) in [(0usize, 0.0), (1, 4.0)] {
        let c = book.cover(side);
        if slabs {
            slab(out, &c.inner, &c.outer, hc, [1.0, cloth, 2.0], [false, true], false);
        }
    }
    // The spine: a rounded back behind the block, from one board's root to the other's.
    let (l, r) = (book.cover(0), book.cover(1));
    // Rounded (1) or flat (0): a flat back stands as far off the block, square across.
    let outer = spine_curve(l.outer[0], r.outer[0], SPINE_BULGE + BOARD, round);
    let inner = spine_curve(l.inner[0], r.inner[0], SPINE_BULGE, round);
    slab(out, &inner, &outer, hc, [3.0, 5.0, 2.0], [false, false], true);
    // The end-folds: each endpaper turns from its board, at the end of the hinge, onto the block.
    let half = book.stack_half();
    for (side, z) in [(0usize, half), (1, -half)] {
        let c = book.cover(side);
        let a = c.inner[c.hinge_end];
        let b = Vec2::new(0.0, z);
        let t = (b - a).normalize_or(Vec2::X);
        let n = Vec3::new(-t.y, 0.0, t.x);
        let y = 0.5 * PAGE_HEIGHT;
        let v = |p: Vec2, up: bool| vtx(at(p, if up { y } else { -y }), 1.0, n, 0.0, Vec2::new(0.0, if up { 1.0 } else { 0.0 }), [0.0; 4]);
        quad(out, v(a, false), v(b, false), v(a, true), v(b, true));
    }
}

/// A book's whole mesh: the blocks' page faces, a turning chunk's, edges, then boards, then metal
/// fittings; returns how many of each.
pub(crate) fn book_mesh(book: &Book, design: &crate::Design, layer: &dyn Fn(f32) -> f32, out: &mut Vec<Vertex>) -> [u32; 6] {
    let start = out.len();
    // An accordion's strip pulled out is all there is to draw (its boards set aside).
    if let (true, Some(k)) = (design.binding == crate::ACCORDION && design.strip[0] > 0.0, crate::parts::strip()) {
        let [faces, chunk, edges, boards, metal] = (k.frieze)(book, design, layer, out);
        return [faces, chunk, 0, edges, boards, metal];
    }
    // Rounded blocks (a board book's, or any book's with rounded corners or a thumb index) and a
    // scroll's sheet come from the parts that draw them.
    let (block_faces, block_edges) = crate::parts::blocks(design).unwrap_or((block_faces, edges));
    let chunk = block_faces(book, design, layer, out);
    let faces = (out.len() - start) as u32;
    // The live leaves' edges come first, as they draw with the leaves' depth slope.
    let lying = block_edges(book, design, out);
    let edges = (out.len() - start) as u32 - faces - lying;
    // Limp covers are drawn with the `binding` part's too.
    boards(book, design.details[6], !design.rounded() && design.more[5] < 0.5, out);
    // What else the binding and its details draw, from their parts once they are in: a scroll's
    // rollers alone; or a paperback's spine, another binding's parts, a thumb index's tabs, the
    // sewing, then the details.
    let draw = |extras: Option<crate::parts::Extras>, out: &mut Vec<Vertex>| {
        if let Some(extras) = extras {
            extras(book, design, out);
        }
    };
    if design.binding == crate::SCROLL {
        draw(crate::parts::scroll().map(|k| k.extras), out);
    } else {
        let (binding, details) = (crate::parts::binding(), crate::parts::details());
        draw(details.map(|k| k.spine), out);
        draw(binding.map(|k| k.extras), out);
        draw(crate::parts::thumbs().map(|k| k.extras), out);
        draw(binding.map(|k| k.sewing), out);
        draw(details.map(|k| k.extras), out);
    }
    let boards = (out.len() - start) as u32 - faces - lying - edges;
    // Its metal fittings, for the metal pass.
    if let Some(metal) = crate::parts::metal() {
        metal(book, design, out);
    }
    let metal = (out.len() - start) as u32 - faces - lying - edges - boards;
    [faces - chunk, chunk, lying, edges, boards, metal]
}

/// Appends a book's mesh to a frame's buffer as book `index` of those drawn (its draws name its batch,
/// each vertex its book in the batch: a0.w is kind + 8 × book), and its draws; `[finished, cut]`: its
/// page edges are finished, its page faces cut by a thumb index.
pub(crate) fn append(out: &mut Vec<Vertex>, mesh: &[Vertex], counts: [u32; 6], index: usize, fixed: bool, [finished, cut]: [bool; 2], draws: &mut Vec<Draw>) {
    let base = out.len() as u32;
    let (batch, tag) = ((index / MAX_BOOKS) as u32, 8.0 * (index % MAX_BOOKS) as f32);
    out.extend(mesh.iter().map(|v| {
        let mut v = *v;
        v.a0[3] += tag;
        v
    }));
    let mut start = base;
    // Finished page edges (gilt, sprayed, deckled) draw with their own pipeline.
    let edge = if finished { [Pipe::LeafFinished, Pipe::Finished] } else { [Pipe::LeafEdge, Pipe::Edge] };
    let faces = if cut { [Pipe::FaceCut, Pipe::ChunkFaceCut] } else { [Pipe::Face, Pipe::ChunkFace] };
    for (count, pipe) in counts.into_iter().zip([faces[0], faces[1], edge[0], edge[1], Pipe::Board, Pipe::Metal]) {
        draws.push(Draw { fixed, batch, pipe, start, end: start + count });
        start += count;
    }
}

/// The wall behind the book (world space), facing the camera.
pub(crate) fn wall(center: Vec3, size: f32) -> Vec<Vertex> {
    let h = 0.5 * size;
    let n = Vec3::Z;
    let v = |x: f32, y: f32| vtx(center + Vec3::new(x, y, 0.0), 0.0, n, 0.0, Vec2::ZERO, [0.0; 4]);
    let mut out = Vec::with_capacity(6);
    quad(&mut out, v(-h, -h), v(h, -h), v(-h, h), v(h, h));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_past_a_batch_is_drawn_in_the_next() {
        // The fortieth book drawn is the eighth of the second batch: its draws name the batch, its
        // vertices their book in it, each keeping its kind.
        let mesh: Vec<Vertex> = (0..6).map(|k| vtx(Vec3::ZERO, k as f32, Vec3::Z, 0.0, Vec2::ZERO, [0.0; 4])).collect();
        let (mut out, mut draws) = (Vec::new(), Vec::new());
        append(&mut out, &mesh, [1; 6], 3, true, [false; 2], &mut draws);
        append(&mut out, &mesh, [1; 6], MAX_BOOKS + 7, true, [false; 2], &mut draws);
        assert!(draws[..6].iter().all(|d| d.batch == 0) && draws[6..].iter().all(|d| d.batch == 1));
        assert_eq!(out.iter().map(|v| v.a0[3]).collect::<Vec<_>>(), (0..12).map(|k| (k % 6) as f32 + 8.0 * if k < 6 { 3.0 } else { 7.0 }).collect::<Vec<_>>());
        assert_eq!((draws[6].start, draws[11].end), (6, 12));
    }

    #[test]
    fn content_pages_count_from_the_first_leaf_after_the_endpaper() {
        // Leaf 1's front is page 1 (content page 0), its back page 2; the endpapers show none.
        assert_eq!(content_page(page_id(1, 10, true, false)), Some(0));
        assert_eq!(content_page(page_id(1, 10, false, false)), Some(1));
        assert_eq!(content_page(page_id(8, 10, false, false)), Some(15));
        assert_eq!(content_page(page_id(0, 10, false, false)), None);
        assert_eq!(content_page(page_id(9, 10, true, false)), None);
        // A zine's covers: the front outside, the back outside, blank inside.
        assert_eq!(page_id(0, 10, true, true), -2.0);
        assert_eq!(page_id(9, 10, false, true), -3.0);
        assert_eq!(content_page(page_id(0, 10, false, true)), None);
    }

    /// How many leaves' thickness of page edge is drawn down the fore-edge at mid-height: the blocks'
    /// own, and each live leaf's as far as it is drawn.
    fn edged(book: &Book) -> f32 {
        let blocks: usize = (0..3).map(|s| book.block(s)).map(|b| b.hi.saturating_sub(b.lo)).sum();
        let grid = chunk_grid(book);
        let rims: f32 = rims(book, grid.as_ref()).iter().map(|r| (r.u[1] - r.u[0]).abs() * r.at(PAGE_WIDTH, 0.0, Vec2::X, book.leaf_step()).2).sum();
        blocks as f32 + rims
    }

    #[test]
    fn a_stacks_edge_is_whole_and_stays_whole_as_leaves_go_live() {
        // At rest every leaf's edge is drawn but the upper half of each stack's top leaf's: the live
        // leaves lying on the stacks have edges as the blocks under them do. And through a jump
        // (leaves turning together, forward and back) the edge drawn never changes by more than a
        // leaf's worth in a frame: live leaves used to have none, so where a chunk landed and its top
        // leaves went live, four or five leaves' worth of edge on each stack turned in one frame into
        // bare sheets (and back when a chunk set off).
        for hz in [30.0f32, 60.0, 144.0] {
            let mut book = Book::new(22, 4, 1.0, books3d_sim::Params::default());
            let mut now = 0.0;
            let mut frame = |book: &mut Book| {
                now += 1000.0 / f64::from(hz);
                book.step(1.0 / hz, now);
            };
            for _ in 0..(5.0 * hz) as usize {
                frame(&mut book);
            }
            assert!((edged(&book) - 21.0).abs() < 0.01, "{hz} Hz: {} leaves' edge at rest", edged(&book));
            // Each live leaf lying on another: its edge runs from the rim of the one under it in to
            // under its own.
            let step = book.leaf_step();
            for r in rims(&book, None) {
                let (low, high, c) = r.at(PAGE_WIDTH, 0.0, Vec2::X, step);
                let reach = (high - low).length();
                assert!(c == 1.0 && reach < 6.0 * step, "{hz} Hz: an edge {reach} wide, {c} of it");
            }
            for to in [15, 4] {
                book.go_to(to);
                let mut was = edged(&book);
                let mut frames = 0;
                while (book.moving() || book.split() != to) && frames < 3000 {
                    frame(&mut book);
                    frames += 1;
                    let is = edged(&book);
                    assert!((is - was).abs() < 1.05, "{hz} Hz, to {to}, frame {frames}: the edge drawn went from {was} leaves to {is}");
                    was = is;
                }
                assert!(book.split() == to && (was - 21.0).abs() < 0.01, "{hz} Hz, at {to}: {was} leaves' edge");
            }
        }
    }

    #[test]
    fn packed_layers_unpack_as_the_shader_does() {
        for (shown, under) in [(-1.0, -1.0), (0.0, 11.0), (255.0, -1.0), (-1.0, 3.0)] {
            let w: f32 = pack_layers(shown, under);
            let back = (w / 4096.0).floor();
            assert_eq!((w - 4096.0 * back - LAYER_BASE, back - LAYER_BASE), (shown, under));
        }
    }

    #[test]
    fn the_lying_leaves_edges_lap_past_the_foot_and_the_fore_edge_and_not_the_head() {
        let mut book = Book::new(120, 60, 1.0, books3d_sim::Params::default());
        for _ in 0..300 {
            book.step(1.0 / 60.0, 16.0);
        }
        let mut out = Vec::new();
        leaf_edges(&book, &square(), None, &mut out);
        assert!(!out.is_empty());
        // Out past the leaf each lies on, over the edge under it, at the foot and the fore-edge; at the
        // head, where the reader looks from the pages' side, nothing stands proud of the leaves (it
        // showed as a broken grey line over the top page's far edge).
        let (h, ys) = (0.5 * PAGE_HEIGHT, out.iter().map(|v| v.a0[1]));
        let (top, foot) = (ys.clone().fold(f32::MIN, f32::max), ys.fold(f32::MAX, f32::min));
        assert!(top <= h + 1e-6, "{top} over the head at {h}");
        assert!(foot < -h - 0.5 * RIM_LAP, "{foot} at the foot, {h}");
    }
}
