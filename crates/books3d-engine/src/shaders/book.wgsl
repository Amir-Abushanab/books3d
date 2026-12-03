// The book: leaves bent on the GPU from their physics chains, and the page block.
//
// A leaf's chain is 33 nodes across its width (position and unit tangent in the cross-section, x-y).
// Each vertex reads its two nodes and evaluates the cubic Hermite curve between them, so the sheet is
// C1-smooth and its normal comes from the curve's derivative at any mesh resolution. The sheet has two
// faces half a thickness either side of the curve, and edges at the head, foot and fore-edge.

const SEGMENTS: f32 = 32.0;

struct Globals {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    // Direction to the key light.
    light: vec4<f32>,
    // x: page height, y: the active leaf (-1: none), z: binding height, w: 1 to encode sRGB here.
    page: vec4<f32>,
    paper: vec4<f32>,
    ink: vec4<f32>,
    cover: vec4<f32>,
    // x: leaf count, y: sheet thickness.
    misc: vec4<f32>,
    // The active leaf's chain, for the contact shadow it casts.
    held: array<vec4<f32>, 33>,
};

struct Leaf {
    // x: index, y: 1 for a board, z: half thickness.
    info: vec4<f32>,
    nodes: array<vec4<f32>, 33>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var<uniform> leaf: Leaf;

struct LeafOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // x: across the page from the spine, y: down the page from the head, z: face (+1 front, -1 back),
    // w: 0 face, 1 head or foot, 2 fore-edge.
    @location(2) uv: vec4<f32>,
};

@vertex
fn vs_leaf(@location(0) a: vec4<f32>) -> LeafOut {
    let s = a.x;
    let v = a.y;
    let face = a.z;
    let edge = a.w;
    let x = clamp(s * SEGMENTS, 0.0, SEGMENTS);
    let i = min(u32(floor(x)), 31u);
    let t = x - f32(i);
    let n0 = leaf.nodes[i];
    let n1 = leaf.nodes[i + 1u];
    let seg = 1.0 / SEGMENTS;
    let p0 = n0.xy;
    let m0 = n0.zw * seg;
    let p1 = n1.xy;
    let m1 = n1.zw * seg;
    let t2 = t * t;
    let t3 = t2 * t;
    let p = (2.0 * t3 - 3.0 * t2 + 1.0) * p0 + (t3 - 2.0 * t2 + t) * m0 + (-2.0 * t3 + 3.0 * t2) * p1 + (t3 - t2) * m1;
    let d = (6.0 * t2 - 6.0 * t) * p0 + (3.0 * t2 - 4.0 * t + 1.0) * m0 + (-6.0 * t2 + 6.0 * t) * p1 + (3.0 * t2 - 2.0 * t) * m1;
    let tangent = normalize(d + vec2<f32>(1e-6, 0.0));
    let n = vec2<f32>(-tangent.y, tangent.x);
    let height = g.page.x;
    var world = vec3<f32>(p + n * (face * leaf.info.z), (v - 0.5) * height);
    var normal = vec3<f32>(n * face, 0.0);
    if (edge > 1.5) {
        normal = vec3<f32>(tangent, 0.0);
    } else if (edge > 0.5) {
        normal = vec3<f32>(0.0, 0.0, select(-1.0, 1.0, v > 0.5));
    }
    var out: LeafOut;
    out.clip = g.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normal;
    out.uv = vec4<f32>(s, v, face, edge);
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Ink coverage of a page of text: a heading on some pages, ragged paragraphs, a folio at the foot.
// `u` runs from where reading starts (the inner margin on a right-hand page, the outer on a left);
// `du` and `dv` are their screen derivatives (taken by the caller, in uniform control flow).
fn text(u: f32, v: f32, page: f32, du: f32, dv: f32) -> f32 {
    let top = 0.13;
    let pitch = 0.031;
    var ink = 0.0;
    let heading = hash(vec2<f32>(page, 7.0)) > 0.55;
    let first = select(top, top + 0.12, heading);
    if (heading) {
        let hv = (v - top) / 0.05;
        let hu = (u - 0.14) / 0.42;
        let bv = smoothstep(0.0, dv / 0.05, min(hv, 1.0 - hv));
        let bu = smoothstep(0.0, du / 0.42, min(hu, 1.0 - hu));
        ink = max(ink, bv * bu);
    }
    let row = floor((v - first) / pitch);
    let local = fract((v - first) / pitch);
    if (v > first && v < 0.86 && u > 0.14 && u < 0.86) {
        let para = hash(vec2<f32>(page, floor(row / 7.0)));
        let in_para = row - floor(row / 7.0) * 7.0;
        var len = 0.72;
        if (in_para > 5.5) {
            len = 0.0;
        } else if (in_para > 4.5) {
            len = 0.72 * (0.2 + 0.6 * hash(vec2<f32>(page, row)));
        }
        let indent = select(0.0, 0.04, in_para < 0.5);
        let start = 0.14 + indent;
        let word = hash(vec2<f32>(row + page * 31.0, floor((u - start) / 0.037)));
        let gap = select(1.0, 0.0, word < 0.16);
        let fl = dv / pitch * 1.5;
        let bar = smoothstep(0.32, 0.32 + fl, local) * (1.0 - smoothstep(0.62, 0.62 + fl, local));
        let span = step(start, u) * step(u, start + len * para * 0.25 + len * 0.75);
        ink = max(ink, bar * span * gap * 0.7 * (0.5 + 0.5 * para));
    }
    // The folio.
    let fv = abs(v - 0.92) / 0.007;
    let fu = abs(u - 0.5) / 0.02;
    ink = max(ink, (1.0 - smoothstep(1.0 - dv / 0.007, 1.0, fv)) * (1.0 - smoothstep(1.0 - du / 0.02, 1.0, fu)) * 0.7);
    return ink;
}

// How high the active leaf is above `x` (very low when it doesn't cover `x`).
fn active_height(x: f32) -> f32 {
    var h = -10.0;
    for (var i = 0u; i < 32u; i = i + 1u) {
        let a = g.held[i].xy;
        let b = g.held[i + 1u].xy;
        let lo = min(a.x, b.x);
        let hi = max(a.x, b.x);
        if (x >= lo && x <= hi && hi - lo > 1e-6) {
            h = max(h, mix(a.y, b.y, (x - a.x) / (b.x - a.x)));
        }
    }
    return h;
}

// The soft shadow a lifted leaf throws on what is under it: darker the closer it hangs.
fn contact(p: vec3<f32>) -> f32 {
    if (g.page.y < 0.0) {
        return 1.0;
    }
    var occ = 0.0;
    for (var k = -2; k <= 2; k = k + 1) {
        let h = active_height(p.x + f32(k) * 0.025);
        let gap = h - p.y;
        if (gap > 0.003) {
            occ = occ + exp(-gap * 5.0);
        }
    }
    let inside = 1.0 - smoothstep(g.page.x * 0.5 - 0.02, g.page.x * 0.5 + 0.06, abs(p.z));
    return 1.0 - 0.5 * occ / 5.0 * inside;
}

fn shade(base: vec3<f32>, n_in: vec3<f32>, p: vec3<f32>, translucent: f32, gloss: f32) -> vec3<f32> {
    let n = normalize(n_in);
    let l = normalize(g.light.xyz);
    let diffuse = max(dot(n, l), 0.0);
    // Paper lets some light through: a lifted page glows a little from behind.
    let through = max(dot(-n, l), 0.0) * translucent;
    let sky = 0.5 + 0.3 * n.y;
    let v = normalize(g.eye.xyz - p);
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), 60.0) * gloss;
    return base * (0.42 * sky + 0.62 * diffuse + through) + vec3<f32>(spec);
}

fn encode(c: vec3<f32>) -> vec4<f32> {
    var rgb = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    if (g.page.w > 0.5) {
        let lo = rgb * 12.92;
        let hi = 1.055 * pow(rgb, vec3<f32>(1.0 / 2.4)) - 0.055;
        rgb = select(hi, lo, rgb <= vec3<f32>(0.0031308));
    }
    return vec4<f32>(rgb, 1.0);
}

@fragment
fn fs_leaf(in: LeafOut) -> @location(0) vec4<f32> {
    let index = leaf.info.x;
    let board = leaf.info.y > 0.5;
    let front = in.uv.z > 0.0;
    let count = g.misc.x;
    // Screen derivatives first: WGSL takes them only in uniform control flow.
    let du = fwidth(in.uv.x);
    let dv = fwidth(in.uv.y);
    let u = select(1.0 - in.uv.x, in.uv.x, front);
    let page = index * 2.0 + select(1.0, 0.0, front);
    let ink = text(u, in.uv.y, page, du, dv);
    var base = g.paper.rgb;
    var gloss = 0.0;
    var translucent = 0.22;
    if (board) {
        translucent = 0.0;
        let outside = (index < 0.5 && front) || (index > count - 1.5 && !front);
        if (outside || in.uv.w > 0.5) {
            base = g.cover.rgb;
            gloss = 0.08;
            if (outside && in.uv.w < 0.5) {
                // A blind-stamped disc on the front board.
                let c = vec2<f32>(in.uv.x - 0.5, (in.uv.y - 0.42) * g.page.x);
                let r = length(c);
                let ring = 1.0 - smoothstep(0.0, (du + dv * g.page.x) * 1.5, abs(r - 0.16) - 0.006);
                base = mix(base, base * 1.8 + vec3<f32>(0.04), ring * select(0.0, 1.0, index < 0.5));
            }
        } else {
            // Endpapers: paper washed with the cover's colour.
            base = mix(g.paper.rgb, g.cover.rgb, 0.35);
        }
    } else if (in.uv.w > 0.5) {
        base = g.paper.rgb * 0.9;
    } else {
        base = mix(g.paper.rgb, g.ink.rgb, ink);
        // Paper darkens a touch into the gutter.
        base = base * (0.86 + 0.14 * smoothstep(0.0, 0.12, in.uv.x));
    }
    var shadow = 1.0;
    if (abs(index - g.page.y) > 0.5) {
        shadow = contact(in.world);
    }
    return encode(shade(base, in.normal, in.world, translucent, gloss) * shadow);
}

struct BlockOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // 0: the top, 1: the page edges.
    @location(2) kind: f32,
};

@vertex
fn vs_block(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) kind: f32) -> BlockOut {
    var out: BlockOut;
    out.clip = g.view_proj * vec4<f32>(pos, 1.0);
    out.world = pos;
    out.normal = normal;
    out.kind = kind;
    return out;
}

@fragment
fn fs_block(in: BlockOut) -> @location(0) vec4<f32> {
    var base = g.paper.rgb;
    let f = in.world.y / g.misc.y;
    let w = fwidth(f);
    if (in.kind > 0.5) {
        // Sheets seen edge-on: fine lines that fade out before they could alias.
        let lines = 0.5 + 0.5 * cos(6.2831853 * f);
        base = base * (0.8 + 0.08 * mix(lines, 0.5, clamp(w, 0.0, 1.0)));
    }
    return encode(shade(base, in.normal, in.world, 0.0, 0.0) * contact(in.world));
}
