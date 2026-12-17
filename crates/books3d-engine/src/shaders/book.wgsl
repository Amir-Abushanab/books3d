// The open book: turning leaves bent on the GPU from their 33-node chains (a cubic Hermite curve,
// plus an analytic drag curl), the two page blocks and the boards (built on the CPU each frame), and a
// backdrop wall that catches their shadow.
//
// Colour: the paper, board and page shaders write their lit value straight to the 8-bit target, with
// no tone mapping and no sRGB encode (page art is decoded from sRGB first; board colours are taken as
// raw values). The "standard" materials (the blocks' edges and the wall's shadow) are tone mapped
// with the ACES filmic fit and sRGB-encoded. `g.hue.w` is 1 when the target itself encodes sRGB, in
// which case raw outputs are decoded first so the stored bytes stay the same.

const PI: f32 = 3.14159265;
const NODES_SEG: f32 = 32.0;
const FACE_OFFSET: f32 = 0.0035;
// The depth buffer's smallest resolvable step near the far end (what polygon-offset units count).
const DEPTH_UNIT: f32 = 5.9604645e-8;

struct Globals {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    // xyz: the camera, w: time (s).
    eye: vec4<f32>,
    // (w: where paper's highlights start to roll off, `paper_out`.)
    ambient: vec4<f32>,
    // Directional lights: direction toward the light, colour × intensity.
    key_dir: vec4<f32>,
    key_color: vec4<f32>,
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    // The spot: position; direction toward it from its target (w: cos of the cone); colour × intensity
    // (w: cos of the penumbra's inner edge).
    spot_pos: vec4<f32>,
    spot_dir: vec4<f32>,
    spot_color: vec4<f32>,
    // x: bias (depth units), y: normal bias (world), z: PCF radius (texels), w: map size.
    shadow: vec4<f32>,
    // x: radius for paper receivers, y: radius for the wall, z: wall opacity, w: 1 when shadows are on.
    shadow2: vec4<f32>,
    // (w: the page store's atlas layer, −1 for none; and the cells it has across and down.)
    tint_mid: vec4<f32>,
    tint_dark: vec4<f32>,
    // rgb: the directional lights' hue (colour over its luma), w: 1 when the target encodes sRGB.
    hue: vec4<f32>,
    // x: page width, y: page height, z: the wall's shift along z (back behind a shelf), w: a
    // scroll's sheet's exposure (1 shut and open; paper's own while it unrolls).
    page: vec4<f32>,
    // Page bounce: rgb colour, w intensity.
    bounce: vec4<f32>,
    // x: bounce scale, y: bounce variation, z: grain, w: bump scale.
    bounce2: vec4<f32>,
    // Page Blinn-Phong: rgb specular colour, w shininess.
    page_spec: vec4<f32>,
    // x: page reflectiveness; y, z: cloth weave counts across and up a board; w: paper's exposure
    // (1 with the book open: the browsing lights alone would burn white paper out).
    misc: vec4<f32>,
    // The spot's shadow (dark theme): its camera, and bias (depth units), normal bias, PCF radius,
    // 1 when on.
    spot_view_proj: mat4x4<f32>,
    spot_shadow: vec4<f32>,
};

// One book on the stage: where it stands and what it looks like.
struct Book {
    // The book's page frame to world, and its rotation (uniform scale removed).
    model: mat4x4<f32>,
    rot: mat4x4<f32>,
    // sRGB colours; their w: the page edges' finish (0 plain, 1 gilt, 2 sprayed, 3 deckled) and its
    // colour, r g b.
    paper: vec4<f32>,
    ink: vec4<f32>,
    cover: vec4<f32>,
    endpaper: vec4<f32>,
    // x: the page bounce's strength (0 for raw paper), y: show-through scale, z: 1 for a zine's raw
    // paper, −1 for a paperback's coated covers (their foil, varnish and emboss), w: 1 under a dust
    // jacket.
    look: vec4<f32>,
    // x: its cover art's slot in the cover store (layer × 4 + slot; −1: none yet), y: 1 when the book
    // has pages of its own (blank paper where no page texture is up, instead of the placeholder art),
    // z: 1 when it is drawn mirrored (right to left), −1 turned a quarter (bound at the top), w: its
    // art as a whole layer (−1: none).
    content: vec4<f32>,
    // The cover's material: shininess, reflectiveness, base and custom bump scales; foil specular,
    // detail, opacity, offset; foil silver, gloss opacity and specular, glitter opacity; cloth gloss,
    // sheen, weave, fibre; sheen roughness, wrap, the base grain (0 cloth, 1 board, 2 paper, 3 none),
    // and the first layer of the masks; how far the art keeps its own colours, and three spare.
    mat: array<vec4<f32>, 6>,
    // x: how much the paper shows its other side through (0: none, its pass not drawn; negative:
    // vellum, warm and cockled, showing through that much); a thumb
    // index's tabs (0: none), its notches' radius as drawn, and the page frame's stretch.
    more: vec4<f32>,
};

const MAX_BOOKS: u32 = 32u;

struct Leaf {
    // x, z of each node in the page frame, and the unit tangent.
    nodes: array<vec4<f32>, 33>,
    // amount, power, angle, span
    curl: vec4<f32>,
    // pivot u, pivot v, stretch, lift sign
    curl2: vec4<f32>,
    // front page id, back page id, turn progress (render angle / π), depth-bias units
    info: vec4<f32>,
    // front bleed scale, back bleed scale, book, the first thumb-index notch through it
    info2: vec4<f32>,
    // The front and back pages' layers in the page store (−1: none).
    layers: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var bump_tex: texture_2d<f32>;
@group(0) @binding(2) var edge_tex: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_sampler: sampler_comparison;
@group(0) @binding(6) var spot_shadow_tex: texture_depth_2d;
@group(0) @binding(7) var<uniform> books: array<Book, MAX_BOOKS>;
// Pages printed by the host (sRGB, decoded on sampling: the ink multiplies the paper), and the covers'
// art and masks (see `cover_uv`).
@group(0) @binding(8) var page_tex: texture_2d_array<f32>;
@group(0) @binding(9) var cover_tex: texture_2d_array<f32>;
@group(1) @binding(0) var<uniform> leaf: Leaf;

// Mesh vertices carry their book in a0.w as kind + 8 × book.
fn mesh_book(w: f32) -> u32 {
    return min(u32(w / 8.0), MAX_BOOKS - 1u);
}

fn mesh_kind(w: f32) -> f32 {
    return w - 8.0 * floor(w / 8.0);
}

// ---------------------------------------------------------------------------------------------
// Shared maths

fn saturate(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((max(c, vec3<f32>(0.0)) + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) * 1.055 - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn rand2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

// Integer hashes for the page art: float `sin` hashes fall apart for large arguments on some GPUs.
fn uhash(x: u32) -> u32 {
    var v = x;
    v ^= v >> 16u;
    v *= 0x7feb352du;
    v ^= v >> 15u;
    v *= 0x846ca68bu;
    v ^= v >> 16u;
    return v;
}

// A number in 0…1 from two non-negative integers (given as floats).
fn hashu(a: f32, b: f32) -> f32 {
    let h = uhash(u32(max(a, 0.0)) ^ uhash(u32(max(b, 0.0)) + 0x9e3779b9u));
    return f32(h >> 8u) / 16777216.0;
}

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Writes a raw value so the stored bytes equal it, whatever the target's encoding.
fn raw_out(c: vec3<f32>) -> vec3<f32> {
    let v = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(v, srgb_to_linear(v), g.hue.w > 0.5);
}

// Paper's lit colour, written straight out but for its highlights: from the knee (`g.ambient.w`) up
// each channel rolls off toward just under white instead of being cut off at it, so the spot's pool
// on a page keeps its shading where the bare clamp left a flat white patch. Under the knee nothing
// changes; a knee of 1 (the dark theme, whose paper never gets there but in the spot's own pool) is
// the bare clamp.
fn paper_out(c: vec3<f32>) -> vec3<f32> {
    let k = g.ambient.w;
    let room = max(0.99 - k, 0.001);
    let soft = k + room * (1.0 - exp((k - c) / room));
    return raw_out(select(c, soft, c > vec3<f32>(select(k, 1000.0, k > 0.98))));
}

// Tone mapped and encoded, as the built-in materials are.
fn standard_out(c: vec3<f32>) -> vec3<f32> {
    let input = mat3x3<f32>(vec3<f32>(0.59719, 0.07600, 0.02840), vec3<f32>(0.35458, 0.90834, 0.13383), vec3<f32>(0.04823, 0.01566, 0.83777));
    let output = mat3x3<f32>(vec3<f32>(1.60475, -0.10208, -0.00327), vec3<f32>(-0.53108, 1.10813, -0.07276), vec3<f32>(-0.07367, -0.00605, 1.07602));
    var v = input * (c / 0.6);
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    v = clamp(output * (a / b), vec3<f32>(0.0), vec3<f32>(1.0));
    return select(linear_to_srgb(v), v, g.hue.w > 0.5);
}

// ---------------------------------------------------------------------------------------------
// Shadows (an orthographic key-light map, compared in hardware with bilinear PCF)

fn vogel(i: f32, n: f32, phi: f32) -> vec2<f32> {
    let r = sqrt((i + 0.5) / n);
    let a = i * 2.399963229728653 + phi;
    return r * vec2<f32>(cos(a), sin(a));
}

// No grain (`grain` 0): taps turned alike, and more of them.
fn ign(frag: vec2<f32>) -> f32 {
    if (g.bounce2.z <= 0.0) {
        return 0.0;
    }
    return 2.0 * PI * fract(52.9829189 * fract(dot(frag, vec2<f32>(0.06711056, 0.00583715))));
}

// The receiver's coordinates in the map: xy in 0..1 (v down), z the compared depth.
fn shadow_coord(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let p = g.light_view_proj * vec4<f32>(world + normal * g.shadow.y, 1.0);
    let c = p.xyz / p.w;
    return vec3<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5, c.z + g.shadow.x);
}

fn smooth_taps(taps: i32) -> i32 {
    return select(taps, max(taps, 24), g.bounce2.z <= 0.0);
}

fn shadow_pcf(sc: vec3<f32>, radius: f32, taps: i32, phi: f32) -> f32 {
    if (sc.x < 0.0 || sc.x > 1.0 || sc.y < 0.0 || sc.y > 1.0 || sc.z > 1.0 || g.shadow2.w < 0.5) {
        return 1.0;
    }
    let r = radius / g.shadow.w;
    let n = smooth_taps(taps);
    var sum = 0.0;
    for (var i = 0; i < n; i++) {
        let o = vogel(f32(i), f32(n), phi) * r;
        sum += textureSampleCompareLevel(shadow_tex, shadow_sampler, sc.xy + o, sc.z);
    }
    return sum / f32(n);
}

// The spot's shadow (a perspective map): a plain 5-tap lookup, 1 when the spot casts none.
fn spot_visibility(world: vec3<f32>, normal: vec3<f32>, frag: vec2<f32>) -> f32 {
    if (g.spot_shadow.w < 0.5) {
        return 1.0;
    }
    let p = g.spot_view_proj * vec4<f32>(world + normal * g.spot_shadow.y, 1.0);
    if (p.w <= 0.0) {
        return 1.0;
    }
    let c = p.xyz / p.w;
    let sc = vec3<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5, c.z + g.spot_shadow.x);
    if (sc.x < 0.0 || sc.x > 1.0 || sc.y < 0.0 || sc.y > 1.0 || sc.z > 1.0) {
        return 1.0;
    }
    let r = g.spot_shadow.z / g.shadow.w;
    let phi = ign(frag);
    let n = smooth_taps(5);
    var sum = 0.0;
    for (var i = 0; i < n; i++) {
        sum += textureSampleCompareLevel(spot_shadow_tex, shadow_sampler, sc.xy + vogel(f32(i), f32(n), phi) * r, sc.z);
    }
    return sum / f32(n);
}

fn shadowed_spot(world: vec3<f32>, normal: vec3<f32>, frag: vec2<f32>) -> Light {
    let l = spot_light(world);
    return Light(l.dir, l.color * spot_visibility(world, normal, frag));
}

// The paper receivers' lookup: two jittered passes, returned as a tint for the key light (warm grey
// in shadow, not black).
fn page_shadow_tint(world: vec3<f32>, normal: vec3<f32>, frag: vec2<f32>) -> vec3<f32> {
    let sc = shadow_coord(world, normal);
    let phi = ign(frag);
    let radius = g.shadow2.x;
    let base = shadow_pcf(sc, radius, 5, phi);
    let spread = radius * 0.75;
    var sum = 0.0;
    for (var t = 0; t < 2; t++) {
        let tf = f32(t);
        let a = (tf + 0.5) * 2.3999632;
        let rr = sqrt((tf + 0.5) / 2.0) * spread;
        let jw = 0.35 * 0.00055 * saturate(1.4 * (1.0 - base));
        let seed = sc.xy + vec2<f32>(1.7 * tf, 2.3 * tf);
        let j = (vec2<f32>(rand2(seed), rand2(seed + vec2<f32>(3.13, 9.17))) - 0.5) * jw;
        var c = sc;
        c.x += j.x + cos(a) * rr / max(1.0, g.shadow.w);
        c.y += j.y + sin(a) * rr / max(1.0, g.shadow.w);
        sum += shadow_pcf(c, radius, 5, phi);
    }
    let vis = sum / 2.0;
    if (vis < 0.5) {
        return mix(g.tint_dark.rgb, g.tint_mid.rgb, 2.0 * vis);
    }
    return mix(g.tint_mid.rgb, vec3<f32>(1.0), 2.0 * vis - 1.0);
}

// ---------------------------------------------------------------------------------------------
// Lighting (Blinn-Phong as the paper and board shaders use it)

struct Light {
    dir: vec3<f32>,
    color: vec3<f32>,
};

// The sun_light as paper takes it, grey: the dark theme's sun_light is a cool mint fill, which turned white paper
// (its faces in a board's shadow, the blocks' edges and the endpapers) mint.
fn paper_sun() -> Light {
    return Light(g.sun_dir.xyz, vec3<f32>(luma(g.sun_color.rgb)));
}

fn spot_light(world: vec3<f32>) -> Light {
    let l = normalize(g.spot_pos.xyz - world);
    let cone = smoothstep(g.spot_dir.w, g.spot_color.w, dot(l, g.spot_dir.xyz));
    return Light(l, g.spot_color.rgb * cone);
}

// `wrap` > 0 wraps the diffuse term around the terminator (cloth).
fn blinn_phong(n: vec3<f32>, v: vec3<f32>, l: Light, albedo: vec3<f32>, spec: vec3<f32>, shininess: f32, strength: f32, wrap: f32) -> vec3<f32> {
    let nl = saturate(dot(n, l.dir));
    let diffuse_nl = saturate((dot(n, l.dir) + wrap) / (1.0 + wrap));
    let h = normalize(l.dir + v);
    let nh = saturate(dot(n, h));
    let vh = saturate(dot(v, h));
    let f = exp2((-5.55473 * vh - 6.98316) * vh);
    let fres = spec * (1.0 - f) + f;
    let d = (1.0 / PI) * (shininess * 0.5 + 1.0) * pow(nh, shininess);
    return diffuse_nl * l.color * albedo / PI + nl * l.color * fres * 0.25 * d * strength;
}

// ---------------------------------------------------------------------------------------------
// Placeholder page art, drawn procedurally: greeked text in a type block, folios, running heads,
// chapter openers and a title page. Returns sRGB. `uv` (0,0) is the page's bottom-left as read; `fw`
// is the pixel footprint in page units and `blur` softens it further (the back page seen through).

const PAGE_W: f32 = 15.046;
const PAGE_H: f32 = 22.9515;

fn box_cov(p: vec2<f32>, lo: vec2<f32>, hi: vec2<f32>, w: f32) -> f32 {
    let a = smoothstep(lo - w, lo + w, p) * (1.0 - smoothstep(hi - w, hi + w, p));
    return a.x * a.y;
}

// One line of greeked text from x0 to x1 on baseline y: letters of x-height xh, cw apart, in words,
// each a stem (some rising or falling past the line) and mostly a second, joined at the foot, the
// top or both (u, n, o, c, r).
fn text_line(p: vec2<f32>, seed: f32, x0: f32, x1: f32, y: f32, xh: f32, cw: f32, w: f32, blur: f32) -> f32 {
    let inside = box_cov(p, vec2<f32>(x0, y - 0.6 * xh), vec2<f32>(x1, y + 1.6 * xh), w);
    if (inside <= 0.0) {
        return 0.0;
    }
    let c = floor((p.x - x0) / cw);
    let h = hashu(c, seed);
    let q = vec2<f32>(p.x - x0 - c * cw, p.y - y);
    let s = 0.18 * cw;
    let a = 0.1 * cw;
    let b = 0.62 * cw;
    let lo = select(0.0, -0.5 * xh, h > 0.9);
    let hi = select(xh, 1.5 * xh, h > 0.74 && h <= 0.9);
    var g = box_cov(q, vec2<f32>(a, lo), vec2<f32>(a + s, hi), w);
    g = max(g, box_cov(q, vec2<f32>(b, 0.0), vec2<f32>(b + s, xh), w) * step(0.3, fract(h * 7.0)));
    g = max(g, box_cov(q, vec2<f32>(a, xh - s), vec2<f32>(b + s, xh), w) * step(0.4, h));
    g = max(g, box_cov(q, vec2<f32>(a, 0.0), vec2<f32>(b + s, s), w) * step(h, 0.55));
    let sharp = g * select(0.8, 0.0, h < 0.19);
    let soft = box_cov(p, vec2<f32>(x0, y), vec2<f32>(x1, y + xh), w) * 0.38;
    return mix(sharp, soft, smoothstep(0.0, cw * 1.5, blur)) * inside;
}

fn page_art(bi: u32, id: f32, uv: vec2<f32>, fw: f32, blur: f32) -> vec3<f32> {
    let b = books[bi];
    if (id < -1.5) {
        // A zine's paper cover, outside: its art's front or back board (as read), or its colour.
        if (max(b.content.x, b.content.w) < 0.0) {
            return b.cover.rgb;
        }
        let c = cover_uv(b, vec2<f32>(select(0.85, 0.05, id < -2.5) + 0.65 * uv.x, 1.0 - uv.y));
        let level = log2(max(max(fw, blur) * 1024.0 * c.w / PAGE_H, 1.0));
        return textureSampleLevel(cover_tex, linear_sampler, c.xy, i32(c.z + 0.5), level).rgb;
    }
    if (id < 0.0) {
        return endpaper(bi, uv, vec2<f32>(max(fw, blur) / PAGE_W, max(fw, blur) / PAGE_H));
    }
    if (b.content.y > 0.5) {
        // A book with pages of its own: paper, printed by its texture (`ink`).
        return b.paper.rgb;
    }
    // Bound at the top, the page is read turned a quarter: its top at the leaf's spine side.
    let p = select(uv, vec2<f32>(uv.y, 1.0 - uv.x), b.content.z < -0.5) * vec2<f32>(PAGE_W, PAGE_H);
    let w = max(fw, blur) * 0.7 + 1e-4;
    let recto = fract(id * 0.5) > 0.25;
    // Margins: the gutter margin is the narrower one.
    let gutter = 1.75;
    let outer = 2.15;
    let left = select(outer, gutter, recto);
    let right = PAGE_W - select(gutter, outer, recto);
    let top = PAGE_H - 2.3;
    let bottom = 3.0;
    var ink = 0.0;
    let opener = hashu(floor(id * 0.5), 1.0) < 0.09 || id == 5.0;
    // Set as the page images are: 15 px type on 21.75 px lines on a 528 px page.
    let lead = 0.62;
    let xh = 0.19;
    let cw = 0.2;
    if (id == 3.0) {
        // The title page.
        ink += box_cov(p, vec2<f32>(left + 0.6, top - 3.6), vec2<f32>(right - 3.0, top - 2.3), w) * 0.9;
        ink += box_cov(p, vec2<f32>(left + 0.6, top - 5.0), vec2<f32>(right - 5.5, top - 4.5), w) * 0.75;
        ink += box_cov(p, vec2<f32>(left + 0.6, top - 5.9), vec2<f32>(right - 6.4, top - 5.4), w) * 0.75;
        ink += box_cov(p, vec2<f32>(left + 0.6, bottom + 0.3), vec2<f32>(left + 4.2, bottom + 0.6), w) * 0.8;
    } else if (id == 2.0 || id == 4.0 || hashu(id, 2.0) < 0.03) {
        // Blank.
        ink = 0.0;
    } else {
        var start = top;
        if (opener) {
            // A chapter opener: a number, a two-line heading, then text further down.
            let cx = (left + right) * 0.5;
            ink += box_cov(p, vec2<f32>(cx - 0.35, top - 3.2), vec2<f32>(cx + 0.35, top - 2.3), w) * 0.85;
            let hw = 2.5 + 2.0 * hashu(id, 3.0);
            ink += box_cov(p, vec2<f32>(cx - hw, top - 5.0), vec2<f32>(cx + hw, top - 4.35), w) * 0.85;
            let hw2 = 1.5 + 2.2 * hashu(id, 4.0);
            ink += box_cov(p, vec2<f32>(cx - hw2, top - 5.95), vec2<f32>(cx + hw2, top - 5.3), w) * 0.85;
            start = top - 8.0;
        }
        let li = floor((start - p.y) / lead);
        let lines = floor((start - bottom) / lead);
        if (li >= 0.0 && li < lines) {
            let seed = id * 97.0 + li;
            let y = start - (li + 1.0) * lead + 0.12;
            let para_end = hashu(seed, 5.0) < 0.13 || li == lines - 1.0;
            let para_start = hashu(seed - 1.0, 5.0) < 0.13 || li == 0.0;
            let x0 = left + select(0.0, 0.9, para_start);
            let x1 = select(right, left + (right - left) * (0.3 + 0.55 * hashu(seed, 6.0)), para_end);
            ink += text_line(p, seed, x0, x1, y, xh, cw, w, blur);
        }
        // The folio: the page number at the foot, toward the outer edge.
        let fx = select(left + 0.2, right - 0.6, recto);
        let digits = select(select(0.25, 0.4, id > 9.0), 0.55, id > 99.0);
        ink += box_cov(p, vec2<f32>(fx, bottom - 1.25), vec2<f32>(fx + digits, bottom - 1.05), w) * 0.8;
        // A running head on versos.
        if (!recto && !opener) {
            let rh = (right - left) * (0.18 + 0.1 * hashu(floor(id * 0.5), 7.0));
            let cx = (left + right) * 0.5;
            ink += box_cov(p, vec2<f32>(cx - rh * 0.5, top + 0.8), vec2<f32>(cx + rh * 0.5, top + 0.95), w) * 0.55;
        }
    }
    return mix(b.paper.rgb, b.ink.rgb, saturate(ink));
}

// Page art is decoded from sRGB before lighting, unless the book takes its paper raw (a zine).
fn paper_colour(raw: bool, c: vec3<f32>) -> vec3<f32> {
    return select(srgb_to_linear(c), c, raw);
}

// A page's printed image from layer `layer` of the page store at texture uv `t` (y down), with its
// gradients: what multiplies the paper, in the paper's space. White where none is up.
// Until a page's own image is up it is drawn from a small copy in the store's atlas layer (layer
// `−2 − cell`), kept half a texel of a 64-texel cell inside its cell, at the mip level its footprint
// asks for and no anisotropy (one plain fetch: a riffle draws a dozen leaves of them over each other).
fn ink(raw: bool, layer: f32, t: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    if (layer < -0.5 && (layer > -1.5 || g.tint_mid.w < 0.0)) {
        return vec3<f32>(1.0);
    }
    var c: vec3<f32>;
    if (layer < 0.0) {
        let k = g.tint_dark.w;
        let cell = -2.0 - layer;
        let row = floor((cell + 0.5) / k);
        let at = (vec2<f32>(cell - k * row, row) + clamp(t, vec2<f32>(0.008), vec2<f32>(0.992))) / k;
        let size = vec2<f32>(textureDimensions(page_tex)) / k;
        let level = 0.5 * log2(max(dot(dx * size, dx * size), dot(dy * size, dy * size)));
        c = textureSampleLevel(page_tex, linear_sampler, at, i32(g.tint_mid.w + 0.5), level).rgb;
    } else {
        c = textureSampleGrad(page_tex, linear_sampler, t, i32(layer + 0.5), dx, dy).rgb;
    }
    return select(c, linear_to_srgb(c), raw);
}

// The back page seen through: the mean of five taps, blurred 2.5 mip levels further.
fn ghost_ink(raw: bool, layer: f32, t: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    if (layer < 0.0) {
        return vec3<f32>(1.0);
    }
    let o = array<vec2<f32>, 5>(vec2<f32>(0.0), vec2<f32>(0.005, -0.0035), vec2<f32>(-0.004, -0.0045), vec2<f32>(0.0035, 0.005), vec2<f32>(-0.0045, 0.0035));
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        sum += ink(raw, layer, t + o[i], dx * 5.657, dy * 5.657);
    }
    return sum / 5.0;
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i);
    let b = hash2(i + vec2<f32>(1.0, 0.0));
    let c = hash2(i + vec2<f32>(0.0, 1.0));
    let d = hash2(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The endpapers: the stock, printed all over with a small lozenge, 25 across a page and 15 up it in
// half-dropped rows, in a twelfth of the ink; the same sheet is pasted down inside the boards and
// faces the first and last pages. `fw` is the uv footprint; finer than a pixel, the print fades to
// its mean tone.
fn endpaper(bi: u32, uv: vec2<f32>, fw: vec2<f32>) -> vec3<f32> {
    let b = books[bi];
    let g = uv * vec2<f32>(25.0, 15.0);
    let row = floor(g.y);
    let q = fract(g + vec2<f32>(0.5 * row, 0.0)) - 0.5;
    let f = max(fw.x * 25.0, fw.y * 15.0) * 0.7 + 1e-4;
    let d = abs(q.x) / 0.18 + abs(q.y) / 0.1;
    let m = mix(1.0 - smoothstep(1.0 - f * 8.0, 1.0 + f * 8.0, d), 0.036, smoothstep(0.06, 0.2, f));
    return mix(b.endpaper.rgb, b.ink.rgb, 0.08 * m);
}

// ---------------------------------------------------------------------------------------------
// Turning leaves: the base surface is a cubic Hermite through the chain; the drag curl rolls the page
// about a pivot line on top of it, preserving arclength and lifting only away from the stack.

struct ChainSample {
    pos: vec2<f32>,
    tan: vec2<f32>,
};

fn chain_at(uu: f32) -> ChainSample {
    let c = clamp(uu, 0.0, 1.0) * NODES_SEG;
    let i0 = min(u32(floor(c)), 31u);
    let t = c - f32(i0);
    let i1 = i0 + 1u;
    let seg = g.page.x / NODES_SEG;
    let n0 = leaf.nodes[i0];
    let n1 = leaf.nodes[i1];
    let p0 = n0.xy;
    let p1 = n1.xy;
    let m0 = n0.zw * seg;
    let m1 = n1.zw * seg;
    let t2 = t * t;
    let t3 = t2 * t;
    let p = (2.0 * t3 - 3.0 * t2 + 1.0) * p0 + (t3 - 2.0 * t2 + t) * m0 + (-2.0 * t3 + 3.0 * t2) * p1 + (t3 - t2) * m1;
    let d = (6.0 * t2 - 6.0 * t) * p0 + (3.0 * t2 - 4.0 * t + 1.0) * m0 + (-6.0 * t2 + 6.0 * t) * p1 + (3.0 * t2 - 2.0 * t) * m1;
    let l = length(d);
    return ChainSample(p, select(vec2<f32>(1.0, 0.0), d / max(l, 1e-6), l > 1e-4));
}

struct Deformed {
    pos: vec3<f32>,
    normal: vec3<f32>,
};

// A leaf vertex at plane coordinates (u across from the spine, v up), in the page frame.
fn deform(u: f32, v: f32, normal_sign: f32) -> Deformed {
    let w = g.page.x;
    let h = g.page.y;
    let amount = leaf.curl.x;
    let power = leaf.curl.y;
    let theta = leaf.curl.z;
    let span = max(leaf.curl.w, 1e-3);
    let lift = leaf.curl2.w;
    let d = vec2<f32>(cos(theta), sin(theta));
    let x = u * w;
    let y = (v - 0.5) * h;
    let pivot = vec2<f32>(leaf.curl2.x * w, (leaf.curl2.y - 0.5) * h);
    let xi = dot(vec2<f32>(x, y) - pivot, d);
    var d_along = 0.0;
    var d_out = 0.0;
    if (amount > 1e-5 && xi > 0.0) {
        let step = span / 64.0;
        let an = xi / step;
        var roll = vec2<f32>(0.0);
        for (var i = 0; i < 128; i++) {
            let fi = f32(i);
            if (fi >= an) {
                break;
            }
            let wt = clamp(an - fi, 0.0, 1.0);
            let sc = clamp(((fi + 0.5) * step) / span, 0.0, 1.0);
            let a = min(amount * pow(sc, power), PI);
            let len = step * (1.0 + leaf.curl2.z * sc);
            roll += vec2<f32>(cos(a), sin(a)) * len * wt;
        }
        d_along = roll.x - xi;
        d_out = max(roll.y, 0.0);
    }
    let x_land = x + d_along * d.x;
    let u_land = clamp(x_land / w, 0.0, 1.0);
    let cs = chain_at(u_land);
    let tl = normalize(vec3<f32>(cs.tan.x, 0.0, cs.tan.y));
    let b = vec3<f32>(0.0, 1.0, 0.0);
    let nout = normalize(cross(tl, b)) * lift;
    let dir = d.x * tl + d.y * b;
    let pos = vec3<f32>(cs.pos.x, y + d_along * d.y, cs.pos.y) + tl * (x_land - u_land * w) + d_out * nout;
    let av = min(amount * pow(clamp(xi / span, 0.0, 1.0), power), PI);
    let n = normalize(cos(av) * nout - sin(av) * dir) * (normal_sign * lift);
    return Deformed(pos, n);
}

struct PageOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // vUv: x mirrored on the back, y down the page.
    @location(2) uv: vec2<f32>,
    // front id, back id, uv flip, turn progress
    @location(3) @interpolate(flat) page: vec4<f32>,
    // bleed scale, the first thumb-index notch through it, depth units, book
    @location(4) @interpolate(flat) misc: vec4<f32>,
    // The front and back pages' layers in the page store (−1: none).
    @location(5) @interpolate(flat) layers: vec2<f32>,
};

@vertex
fn vs_leaf(@location(0) a: vec4<f32>) -> PageOut {
    let bk = books[min(u32(leaf.info2.z), MAX_BOOKS - 1u)];
    // Mirrored, each face's triangles wind the other way on screen: the face culled as a back is the
    // one seen from behind, so the grid's front draws the back page and the other way round.
    let face = select(a.z, -a.z, bk.content.z > 0.5);
    let df = deform(a.x, a.y, face);
    var local = df.pos;
    local.z += FACE_OFFSET * face;
    let world = (bk.model * vec4<f32>(local, 1.0)).xyz;
    var out: PageOut;
    out.clip = g.view_proj * vec4<f32>(world, 1.0);
    // Polygon offset: the units here (the slope factor is the pipeline's depth bias). Writing the
    // depth from the fragment shader instead turns off the GPU's early depth test and hidden-surface
    // removal, which on Safari's WebGPU cost a Retina frame ~30 ms.
    out.clip.z += leaf.info.w * DEPTH_UNIT * out.clip.w;
    out.world = world;
    out.normal = normalize((bk.rot * vec4<f32>(df.normal, 0.0)).xyz);
    let back = face < 0.0;
    let flip = select(0.0, 1.0, back);
    out.uv = vec2<f32>(mix(a.x, 1.0 - a.x, flip), 1.0 - a.y);
    let p = leaf.info.z;
    out.page = select(vec4<f32>(leaf.info.x, leaf.info.y, 0.0, p), vec4<f32>(leaf.info.y, leaf.info.x, 1.0, 1.0 - p), back);
    out.misc = vec4<f32>(select(leaf.info2.x, leaf.info2.y, back), leaf.info2.w, 0.0, leaf.info2.z);
    out.layers = select(leaf.layers.xy, leaf.layers.yx, back);
    return out;
}

@vertex
fn vs_leaf_shadow(@location(0) a: vec4<f32>) -> @builtin(position) vec4<f32> {
    let df = deform(a.x, a.y, a.z);
    var local = df.pos;
    local.z += FACE_OFFSET * a.z;
    return g.light_view_proj * (books[min(u32(leaf.info2.z), MAX_BOOKS - 1u)].model * vec4<f32>(local, 1.0));
}

// Vellum's cockle (`stock: "vellum"`): the leaf rises off the stack it lies on in slow waves of its own,
// seeded by its page, so they are the same as it lies and turns; flat at the spine. `leaf.layers.z`
// says how much (the CPU lays a leaf under another flat, easing in as the one above lifts off it).
// Its own entry points (copies of `vs_leaf`'s and `vs_leaf_shadow`'s) and pipelines, used only for
// a vellum book's leaves: a branch in the paper's shader, or its body moved into a shared function,
// changes how the GPU compilers lay it out, and every book's pixels with it.
fn cockle(u: f32, v: f32, seed: f32) -> f32 {
    let s = fract(seed * 0.618034) * 6.2832;
    let w = sin(u * 11.0 + s + 1.7 * sin(v * 6.0 + s)) * sin(v * 13.0 - s + 1.3 * sin(u * 7.0 - s));
    return leaf.layers.z * 0.12 * (0.5 + 0.5 * w) * smoothstep(0.0, 0.3, u);
}

fn cockled(u: f32, v: f32, face: f32) -> Deformed {
    let df = deform(u, v, face);
    let n = df.normal * face;
    let c = cockle(u, v, leaf.info.x);
    let du = (cockle(u + 0.004, v, leaf.info.x) - c) / (0.004 * g.page.x);
    let dv = (cockle(u, v + 0.004, leaf.info.x) - c) / (0.004 * g.page.y);
    let cs = chain_at(u);
    let tu = normalize(vec3<f32>(cs.tan.x, 0.0, cs.tan.y));
    return Deformed(df.pos + n * c, normalize(n - du * tu - vec3<f32>(0.0, dv, 0.0)) * face);
}

@vertex
fn vs_leaf_vellum(@location(0) a: vec4<f32>) -> PageOut {
    let bk = books[min(u32(leaf.info2.z), MAX_BOOKS - 1u)];
    let face = select(a.z, -a.z, bk.content.z > 0.5);
    let df = cockled(a.x, a.y, face);
    var local = df.pos;
    local.z += FACE_OFFSET * face;
    let world = (bk.model * vec4<f32>(local, 1.0)).xyz;
    var out: PageOut;
    out.clip = g.view_proj * vec4<f32>(world, 1.0);
    out.clip.z += leaf.info.w * DEPTH_UNIT * out.clip.w;
    out.world = world;
    out.normal = normalize((bk.rot * vec4<f32>(df.normal, 0.0)).xyz);
    let back = face < 0.0;
    let flip = select(0.0, 1.0, back);
    out.uv = vec2<f32>(mix(a.x, 1.0 - a.x, flip), 1.0 - a.y);
    let p = leaf.info.z;
    out.page = select(vec4<f32>(leaf.info.x, leaf.info.y, 0.0, p), vec4<f32>(leaf.info.y, leaf.info.x, 1.0, 1.0 - p), back);
    out.misc = vec4<f32>(select(leaf.info2.x, leaf.info2.y, back), leaf.info2.w, 0.0, leaf.info2.z);
    out.layers = select(leaf.layers.xy, leaf.layers.yx, back);
    return out;
}

@vertex
fn vs_leaf_vellum_shadow(@location(0) a: vec4<f32>) -> @builtin(position) vec4<f32> {
    let df = cockled(a.x, a.y, a.z);
    var local = df.pos;
    local.z += FACE_OFFSET * a.z;
    return g.light_view_proj * (books[min(u32(leaf.info2.z), MAX_BOOKS - 1u)].model * vec4<f32>(local, 1.0));
}

// The blocks' page faces: positions from the CPU (page frame), the same page shading.
// a0: position; a1: normal, bleed scale; a2: plane uv (x from the spine), the first thumb-index
// notch through it, depth-bias units; a3: front id, back id, flip, and the two pages' layers packed as (front + 1024) + 4096 (back + 1024).
@vertex
fn vs_page_face(@location(0) a0: vec4<f32>, @location(1) a1: vec4<f32>, @location(2) a2: vec4<f32>, @location(3) a3: vec4<f32>) -> PageOut {
    let bi = mesh_book(a0.w);
    let world = (books[bi].model * vec4<f32>(a0.xyz, 1.0)).xyz;
    var out: PageOut;
    out.clip = g.view_proj * vec4<f32>(world, 1.0);
    // Polygon offset: the units travel with the vertex; the slope factor is the pipeline's.
    out.clip.z += a2.w * DEPTH_UNIT * out.clip.w;
    out.world = world;
    out.normal = normalize((books[bi].rot * vec4<f32>(a1.xyz, 0.0)).xyz);
    out.uv = vec2<f32>(mix(a2.x, 1.0 - a2.x, a3.z), 1.0 - a2.y);
    out.page = vec4<f32>(a3.xyz, 0.0);
    out.misc = vec4<f32>(a1.w, a2.z, 0.0, f32(bi));
    let back = floor(a3.w / 4096.0);
    out.layers = vec2<f32>(a3.w - 4096.0 * back, back) - 1024.0;
    return out;
}

@fragment
fn fs_page(in: PageOut) -> @location(0) vec4<f32> {
    return page(in);
}

// Whether a thumb index's notch is cut out of this page here: the one up the page's fore-edge at its
// height, from the first that cuts this leaf (`misc.y`) on, a half-moon `more.z` round as drawn.
fn notched(in: PageOut) -> bool {
    let bk = books[u32(in.misc.w)];
    let n = bk.more.y;
    let y = 1.0 - in.uv.y;
    let fore = (1.0 - mix(in.uv.x, 1.0 - in.uv.x, in.page.z)) * PAGE_W;
    let step = 0.88 / max(n, 1.0);
    let j = clamp(floor((0.94 - y) / step), 0.0, max(n - 1.0, 0.0));
    let dy = (y - 0.94 + (j + 0.5) * step) * PAGE_H * bk.more.w;
    return n > 0.5 && j >= in.misc.y - 0.5 && fore * fore + dy * dy < bk.more.z * bk.more.z;
}

// A book with a thumb index: its pages' depth without their notches, nothing drawn. Their pages are
// drawn after, where they are nearest (depth equal), by `fs_page`: a shader that may discard is run
// for every leaf of the stack, hidden or not.
@fragment
fn fs_cut_depth(in: PageOut) -> @location(0) vec4<f32> {
    // Everything the page shader is given has a say in this (none that ever counts): a vertex stage
    // is compiled with the fragment stage it feeds, and with outputs nothing reads it placed some
    // vertices an ulp from where the pages' stage puts them, which the depth-equal test then fails
    // (patches of a curled page's corner went missing).
    let all = in.world + in.normal + in.page.xyz + in.misc.xyz + vec3<f32>(in.uv, in.page.w + in.misc.w + in.layers.x + in.layers.y);
    if (notched(in) || all.x + all.y + all.z > 3.0e38) {
        discard;
    }
    return vec4<f32>(0.0);
}

fn page(in: PageOut) -> vec4<f32> {
    // A scroll's sheet (a negative bleed scale): one sheet, its pages without a gutter or edges
    // between them, its paper's grain running on from one to the next.
    let sheet = in.misc.x < 0.0;
    // Everything that takes derivatives first (they need uniform control flow).
    let page_uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    let fw = max(fwidth(page_uv.x) * PAGE_W, fwidth(page_uv.y) * PAGE_H);
    let bump_uv = (page_uv + vec2<f32>(select(0.0, in.page.x, sheet), 0.0)) * 0.75;
    let duvx = dpdx(bump_uv);
    let duvy = dpdy(bump_uv);
    let bs = g.bounce2.w;
    let h0 = bs * textureSampleGrad(bump_tex, linear_sampler, bump_uv, duvx, duvy).r;
    let hx = bs * textureSampleGrad(bump_tex, linear_sampler, bump_uv + duvx, duvx, duvy).r - h0;
    let hy = bs * textureSampleGrad(bump_tex, linear_sampler, bump_uv + duvy, duvx, duvy).r - h0;
    var hxy = vec2<f32>(hx, hy);
    let sx = dpdx(in.world);
    let sy = dpdy(in.world);
    let tdx = dpdx(in.uv);
    let tdy = dpdy(in.uv);
    // A paperback's cover, outside: coated card printed with the cover's art, its foil, varnish and
    // (a little of) its emboss, as a hardcover's case is.
    let bk = books[u32(in.misc.w)];
    let coated = in.page.x < -1.5 && bk.look.z < -0.5 && max(bk.content.x, bk.content.w) >= 0.0;
    var foil = 0.0;
    var gloss = 0.0;
    if (coated) {
        let c = cover_uv(bk, vec2<f32>(select(0.85, 0.05, in.page.x < -2.5) + 0.65 * in.uv.x, in.uv.y));
        let gx = vec2<f32>(0.65 * tdx.x / 1.5, tdx.y) * c.w;
        let gy = vec2<f32>(0.65 * tdy.x / 1.5, tdy.y) * c.w;
        foil = textureSampleGrad(cover_tex, linear_sampler, c.xy, i32(c.z + 0.5), gx, gy).a * bk.mat[1].z;
        let mk = cover_masks(bk, c, gx * 0.5, gy * 0.5);
        gloss = mk.x;
        // Varnish smooths the paper's grain; the emboss is shallow in card.
        hxy = hxy * (1.0 - 0.8 * gloss) + 0.3 * bk.mat[0].w * (mk.zw - mk.y);
    }
    // Screen directions as GL sees them (its y is up; ours runs down).
    let edge_t = normalize(-sx + vec3<f32>(1e-9));
    let edge_b = normalize(sy + vec3<f32>(1e-9));

    let v = normalize(g.eye.xyz - in.world);
    let n_geo = normalize(in.normal);
    // 1. Paper bump.
    let r1 = cross(sy, n_geo);
    let r2 = cross(n_geo, sx);
    let det = dot(sx, r1);
    let n = normalize(abs(det) * n_geo - sign(det) * select(hx * r1 + hy * r2, hxy.x * r1 + hxy.y * r2, coated));

    // 2-3. The page, and the back page showing through.
    let p = in.page.w;
    let bi = u32(in.misc.w);
    let bleed_scale = in.misc.x * books[bi].look.y;
    let raw = books[bi].look.z > 0.5;
    // The page's own print a mip level sharper than its footprint says: a page's lean and nod leave
    // the hardware's level a half to a whole level blurrier than the type needs.
    var albedo = paper_colour(raw, page_art(bi, in.page.x, page_uv, fw, 0.0)) * ink(raw, in.layers.x, in.uv, tdx * 0.5, tdy * 0.5);
    if (bleed_scale > 0.0) {
        // The back page in texture space: mirrored across.
        let back_t = vec2<f32>(1.0 - in.uv.x, in.uv.y);
        let bdx = vec2<f32>(-tdx.x, tdx.y);
        let bdy = vec2<f32>(-tdy.x, tdy.y);
        let edge_fade = 1.0 - saturate((p - 0.85) / 0.15);
        let outer = mix(0.1, 0.3, saturate(p / 0.5)) * edge_fade * saturate(50.0 * p);
        let inner = saturate(p / 0.5) * 0.3 * (1.0 - saturate((p - 0.5) / 0.2)) * edge_fade;
        let bleed = mix(inner, outer, page_uv.x) * bleed_scale;
        let back_uv = vec2<f32>(1.0 - page_uv.x, page_uv.y);
        // (A small copy on the other side doesn't show through: `max` leaves it out.)
        let back = paper_colour(raw, page_art(bi, in.page.y, back_uv, fw, fw * 2.0)) * ink(raw, max(in.layers.y, -1.0), back_t, bdx * 2.0, bdy * 2.0);
        albedo = mix(albedo, 0.5 * back + 0.5 * albedo, bleed);
        let ghost = paper_colour(raw, page_art(bi, in.page.y, back_uv, fw, fw * 6.0 + 0.08)) * ghost_ink(raw, in.layers.y, back_t, bdx, bdy);
        albedo = mix(albedo, ghost, (0.0672 + 0.126 * sin(PI * p)) * bleed_scale * 0.6);
    }

    // A paperback's foil takes the swatch's colour.
    var sw = array<vec3<f32>, 2>(vec3<f32>(1.0), vec3<f32>(1.0));
    if (coated) {
        sw = foil_swatch(bk, n, g.eye.xyz - in.world);
        albedo = mix(albedo, srgb_to_linear(sw[0]), saturate(foil));
    }

    // 6. Light: the key's shadow comes back as a warm tint; foil and varnish shine (varnish sharper).
    let spec = select(g.page_spec.rgb, mix(g.page_spec.rgb, vec3<f32>(1.0), saturate(foil + gloss)), coated);
    let shin = select(g.page_spec.w, g.page_spec.w + 40.0 * gloss, coated);
    let refl = select(g.misc.x, g.misc.x + foil * bk.mat[1].x + gloss * bk.mat[2].z, coated);
    let tint = page_shadow_tint(in.world, n_geo, in.clip.xy);
    var c = g.ambient.rgb * albedo / PI;
    c += blinn_phong(n, v, Light(g.key_dir.xyz, g.key_color.rgb * tint), albedo, spec, shin, refl, 0.0);
    c += blinn_phong(n, v, paper_sun(), albedo, spec, shin, refl, 0.0);
    c += blinn_phong(n, v, shadowed_spot(in.world, n_geo, in.clip.xy), albedo, spec, shin, refl, 0.0);
    // A face turned from the key and the sun both (the underside of leaves lifted together, seen from
    // the side) takes the light the pages round it throw back: with the ambient light alone it was a
    // flat near-black slab. Nothing for a face either light reaches, nor for a paper cover's outside
    // (on a shelf it stands in its neighbours' shade as a board does).
    let away = smoothstep(0.0, 0.35, -dot(n_geo, g.key_dir.xyz)) * smoothstep(0.0, 0.35, -dot(n_geo, g.sun_dir.xyz));
    c += select(away, 0.0, in.page.x < -1.5) * 0.3 * (g.key_color.rgb + paper_sun().color) * albedo / PI;
    // Silver foil takes its swatch's colours where it glints in the key light.
    if (coated && bk.mat[2].x > 0.0) {
        let kh = saturate(dot(n, normalize(g.key_dir.xyz + v)));
        let glint = pow(kh, 8.0) * saturate(dot(n, g.key_dir.xyz)) * luma(g.key_color.rgb);
        c *= mix(vec3<f32>(1.0), sw[1] / max(sw[0], vec3<f32>(0.05)), smoothstep(0.15, 1.5, glint) * saturate(foil));
    }

    // 7. Light bounced into the gutter.
    let spine = select(mix(page_uv.x, 1.0 - page_uv.x, in.page.z), 1.0, sheet);
    let fall = pow(1.0 - smoothstep(0.0, max(0.05, g.bounce2.x), spine), max(0.25, g.bounce2.y));
    let curl = pow(saturate(1.0 - abs(dot(n_geo, v))), 1.5);
    c += g.bounce.rgb * fall * (0.8 + 0.6 * curl) * g.bounce.w * 0.6 * books[bi].look.x;
    // 8. The crease at the gutter.
    let band = 1.0 - smoothstep(0.0, 0.14, spine);
    var shade = 0.18 * band * band * (0.6 + 0.4 * curl);
    let core = 1.0 - smoothstep(0.0, 0.045, spine);
    shade = min(0.6, shade + 0.34 * core * core * core);
    c *= (1.0 - shade) * mix(vec3<f32>(1.0), g.hue.rgb, clamp(3.3 * shade, 0.0, 0.6));
    // 9. Coloured film grain, moving each frame.
    let q = in.clip.xy + fract(g.eye.w * 7.13) * 100.0;
    let grain = vec3<f32>(
        fract(sin(dot(q, vec2<f32>(12.9898, 78.233))) * 43758.5453),
        fract(sin(dot(q, vec2<f32>(39.3467, 11.1357))) * 24634.6345),
        fract(sin(dot(q, vec2<f32>(63.7264, 92.1234))) * 19928.1863)
    ) - 0.5;
    let mask = 0.3 + 0.7 * (1.0 - smoothstep(0.3, 1.2, luma(c)));
    c += grain * mask * g.bounce2.z * 0.75;
    // 11. A fake edge thickness at the fore-edge, head and foot.
    let eb = 0.006;
    let fore = select(smoothstep(1.0 - eb, 1.0, in.uv.x), 0.0, sheet) * max(0.0, dot(v, edge_t));
    let topm = smoothstep(1.0 - eb, 1.0, in.uv.y) * max(0.0, dot(v, edge_b));
    let bot = smoothstep(eb, 0.0, in.uv.y) * max(0.0, -dot(v, edge_b));
    let e = max(fore, max(topm, bot));
    c = mix(c, c * mix(1.4, 0.7, abs(dot(n, v))), e);
    // Paper's exposure while the boards swing (`g.misc.w`); a paper cover's outside and a scroll's
    // sheet, which show while the book is shut, take the lights as the boards do.
    c *= select(g.misc.w, select(1.0, g.page.w, sheet), in.page.x < -1.5 || sheet);

    return vec4<f32>(paper_out(c), 1.0);
}

// Gold laid on the pages, drawn over them where their print has any (`fs_gold`, a second pass over
// the same leaves and faces, only while a page with gold is up): the page image's alpha below 1.
fn gilt(layer: f32, t: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    if (layer < 0.0) {
        return 0.0;
    }
    return max(0.0, 0.996 - textureSampleGrad(page_tex, linear_sampler, t, i32(layer + 0.5), dx, dy).a) / 0.996;
}

// Burnished gold on raised gesso: a metal (no paper grain, its edges standing up), dark but for the
// room it mirrors, glinting where it turns a light toward the eye (a sharp lobe for the burnish, a
// broad one for its sheen), in its own colour, shaded at the gutter as the page is; its alpha how much
// of the page's print is gold.
@fragment
fn fs_gold(in: PageOut) -> @location(0) vec4<f32> {
    let page_uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    let bump_uv = page_uv * 0.75;
    let duvx = dpdx(bump_uv);
    let duvy = dpdy(bump_uv);
    let bs = g.bounce2.w * 0.2;
    let h0 = textureSampleGrad(bump_tex, linear_sampler, bump_uv, duvx, duvy).r;
    let hb = bs * vec2<f32>(textureSampleGrad(bump_tex, linear_sampler, bump_uv + duvx, duvx, duvy).r - h0, textureSampleGrad(bump_tex, linear_sampler, bump_uv + duvy, duvx, duvy).r - h0);
    let sx = dpdx(in.world);
    let sy = dpdy(in.world);
    let tdx = dpdx(in.uv);
    let tdy = dpdy(in.uv);
    let l = in.layers.x;
    let gold = gilt(l, in.uv, tdx * 0.5, tdy * 0.5);
    if (gold <= 0.0) {
        discard;
    }
    let g0 = gilt(l, in.uv, tdx * 2.0, tdy * 2.0);
    let gh = hb + 0.03 * (vec2<f32>(gilt(l, in.uv + tdx, tdx * 2.0, tdy * 2.0), gilt(l, in.uv + tdy, tdx * 2.0, tdy * 2.0)) - g0);
    let n_geo = normalize(in.normal);
    let r1 = cross(sy, n_geo);
    let det = dot(sx, r1);
    let n = normalize(abs(det) * n_geo - sign(det) * (gh.x * r1 + gh.y * cross(n_geo, sx)));
    let v = normalize(g.eye.xyz - in.world);
    let bk = books[u32(in.misc.w)];
    let raw = bk.look.z > 0.5;
    let albedo = paper_colour(raw, bk.paper.rgb) * ink(raw, l, in.uv, tdx * 0.5, tdy * 0.5);
    let f0 = vec3<f32>(1.0, 0.8, 0.42);
    var c = g.ambient.rgb * f0 * 0.4;
    let lights = array<Light, 3>(Light(g.key_dir.xyz, g.key_color.rgb * page_shadow_tint(in.world, n_geo, in.clip.xy)), paper_sun(), shadowed_spot(in.world, n_geo, in.clip.xy));
    for (var i = 0; i < 3; i++) {
        c += blinn_phong(n, v, lights[i], albedo * 0.2, f0, 120.0, 2.0, 0.0) + blinn_phong(n, v, lights[i], vec3<f32>(0.0), f0, 20.0, 1.4, 0.0);
    }
    // The crease at the gutter, as the page has it.
    let spine = select(mix(page_uv.x, 1.0 - page_uv.x, in.page.z), 1.0, in.misc.x < 0.0);
    let band = 1.0 - smoothstep(0.0, 0.14, spine);
    let core = 1.0 - smoothstep(0.0, 0.045, spine);
    c *= (1.0 - min(0.6, 0.18 * band * band + 0.34 * core * core * core)) * g.misc.w;
    return vec4<f32>(raw_out(c), gold);
}

// Thin paper showing its other side through (`fs_through`, a pass over the leaves and the blocks'
// faces after them, only while such a book is in hand): the other side's print, mirrored as it lies
// behind, softened a mip level and faded by `more.x`, multiplied into what the page drew; vellum's
// warmth and cockle with it.
@fragment
fn fs_through(in: PageOut) -> @location(0) vec4<f32> {
    if (notched(in)) {
        discard;
    }
    let page_uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    let fw = max(fwidth(page_uv.x) * PAGE_W, fwidth(page_uv.y) * PAGE_H);
    let tdx = dpdx(in.uv);
    let tdy = dpdy(in.uv);
    let bi = u32(in.misc.w);
    let bk = books[bi];
    let raw = bk.look.z > 0.5;
    let back_t = vec2<f32>(1.0 - in.uv.x, in.uv.y);
    let art = page_art(bi, in.page.y, vec2<f32>(1.0 - page_uv.x, page_uv.y), fw, fw * 2.0);
    let print = ink(raw, max(in.layers.y, -1.0), back_t, vec2<f32>(-tdx.x, tdx.y) * 5.0, vec2<f32>(-tdy.x, tdy.y) * 5.0) * min(art / max(bk.paper.rgb, vec3<f32>(0.05)), vec3<f32>(1.0));
    let k = select(0.34 * abs(bk.more.x) * max(in.misc.x, 0.0), 0.0, in.page.y < 0.0);
    // Vellum: warm where the light comes through the skin, cockled in slow waves the light catches.
    let wave = sin(page_uv.x * 9.0 + 2.0 * sin(page_uv.y * 7.0)) * sin(page_uv.y * 11.0 + 1.5 * sin(page_uv.x * 5.0));
    let skin = select(vec3<f32>(1.0), vec3<f32>(1.0, 0.975, 0.93) * (0.955 + 0.045 * wave), bk.more.x < 0.0);
    return vec4<f32>(raw_out(mix(vec3<f32>(1.0), print, k) * skin), 1.0);
}

// ---------------------------------------------------------------------------------------------
// Meshes built on the CPU: the blocks' edges, the boards and spine, the wall.
// a0: position (page frame), kind; a1: normal; a2: uv; a3: extra (edge AO for the edges).

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // The kind, the book, and (the blocks' edges) how shut the board beside them is.
    @location(3) @interpolate(flat) kind: vec3<f32>,
    @location(4) extra: vec4<f32>,
};

@vertex
fn vs_mesh(@location(0) a0: vec4<f32>, @location(1) a1: vec4<f32>, @location(2) a2: vec4<f32>, @location(3) a3: vec4<f32>) -> MeshOut {
    let bi = mesh_book(a0.w);
    let world = (books[bi].model * vec4<f32>(a0.xyz, 1.0)).xyz;
    var out: MeshOut;
    out.clip = g.view_proj * vec4<f32>(world, 1.0);
    // A depth bias toward the eye (units; a live leaf's tab takes its leaf's).
    out.clip.z += a2.w * DEPTH_UNIT * out.clip.w;
    out.world = world;
    out.normal = normalize((books[bi].rot * vec4<f32>(a1.xyz, 0.0)).xyz);
    out.uv = a2.xy;
    out.kind = vec3<f32>(mesh_kind(a0.w), f32(bi), a1.w);
    out.extra = a3;
    return out;
}

@vertex
fn vs_mesh_shadow(@location(0) a0: vec4<f32>) -> @builtin(position) vec4<f32> {
    return g.light_view_proj * (books[mesh_book(a0.w)].model * vec4<f32>(a0.xyz, 1.0));
}

fn ggx_specular(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let h = normalize(l + v);
    let nl = saturate(dot(n, l));
    let nv = saturate(dot(n, v));
    let nh = saturate(dot(n, h));
    let vh = saturate(dot(v, h));
    let gv = nl * sqrt(a2 + (1.0 - a2) * nv * nv);
    let gl = nv * sqrt(a2 + (1.0 - a2) * nl * nl);
    let vis = 0.5 / max(gv + gl, 1e-6);
    let dd = nh * nh * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * dd * dd);
    let f = 0.04 + 0.96 * exp2((-5.55473 * vh - 6.98316) * vh);
    return f * vis * d;
}

fn standard_light(n: vec3<f32>, v: vec3<f32>, l: Light, albedo: vec3<f32>, roughness: f32) -> vec3<f32> {
    let nl = saturate(dot(n, l.dir));
    return nl * l.color * (albedo / PI + vec3<f32>(ggx_specular(n, v, l.dir, roughness)));
}

// The page blocks' edges: a standard material over the paper-edge texture, with edge AO.
@fragment
fn fs_edge(in: MeshOut) -> @location(0) vec4<f32> {
    let texel = textureSample(edge_tex, linear_sampler, in.uv);
    let n = normalize(in.normal);
    let v = normalize(g.eye.xyz - in.world);
    var albedo = srgb_to_linear(vec3<f32>(0.851, 0.835, 0.804)) * texel.rgb;
    let ao_band = in.extra;
    let band_x = pow(1.0 - smoothstep(0.0, 0.56, ao_band.x), 2.0);
    let band_y = pow(1.0 - smoothstep(0.0, 1.0, ao_band.y), 2.0);
    let band_z = pow(1.0 - smoothstep(0.0, 0.32, min(ao_band.z, ao_band.w)), 2.0);
    let ao = (1.0 - 0.33 * in.kind.z * band_x) * (1.0 - 0.21 * band_y) * (1.0 - 0.12 * band_z);
    albedo *= ao * mix(vec3<f32>(1.0), g.hue.rgb, clamp(2.0 * (1.0 - ao), 0.0, 0.6));
    let vis = shadow_pcf(shadow_coord(in.world, n), g.shadow.z, 5, ign(in.clip.xy));
    var c = g.ambient.rgb * albedo / PI;
    c += standard_light(n, v, Light(g.key_dir.xyz, g.key_color.rgb * vis), albedo, 0.85);
    c += standard_light(n, v, paper_sun(), albedo, 0.85);
    c += standard_light(n, v, shadowed_spot(in.world, n, in.clip.xy), albedo, 0.85);
    return vec4<f32>(standard_out(c), 1.0);
}

// The edges of a book whose page edges are finished (`Book.paper.w`, their colour the w of its other
// colours; their own pipeline, so a plain edge's shader is as it was): gilt (its colour at a quarter,
// with a gleam all round and the key light's sharp glint), sprayed (its colour over the paper's grain)
// or deckled (rough-cut: torn fibres shading the edge unevenly).
@fragment
fn fs_edge_finished(in: MeshOut) -> @location(0) vec4<f32> {
    let bk = books[u32(in.kind.y)];
    let finish = bk.paper.w;
    let ec = srgb_to_linear(vec3<f32>(bk.ink.w, bk.cover.w, bk.endpaper.w));
    let texel = textureSample(edge_tex, linear_sampler, in.uv).rgb;
    let n = normalize(in.normal);
    let v = normalize(g.eye.xyz - in.world);
    let plain = srgb_to_linear(vec3<f32>(0.851, 0.835, 0.804)) * texel * (0.8 + 0.4 * value_noise(in.uv * vec2<f32>(90.0, 260.0)));
    var albedo = select(plain, select(ec * texel, ec * 0.25, finish < 1.5), finish < 2.5);
    let b = in.extra;
    let ao = (1.0 - 0.33 * in.kind.z * pow(1.0 - smoothstep(0.0, 0.56, b.x), 2.0)) * (1.0 - 0.21 * pow(1.0 - smoothstep(0.0, 1.0, b.y), 2.0))
        * (1.0 - 0.12 * pow(1.0 - smoothstep(0.0, 0.32, min(b.z, b.w)), 2.0));
    albedo *= ao * mix(vec3<f32>(1.0), g.hue.rgb, clamp(2.0 * (1.0 - ao), 0.0, 0.6));
    let vis = shadow_pcf(shadow_coord(in.world, n), g.shadow.z, 5, ign(in.clip.xy));
    let key = Light(g.key_dir.xyz, g.key_color.rgb * vis);
    var c = g.ambient.rgb * albedo / PI + standard_light(n, v, key, albedo, 0.85) + standard_light(n, v, paper_sun(), albedo, 0.85);
    c += standard_light(n, v, shadowed_spot(in.world, n, in.clip.xy), albedo, 0.85);
    if (finish < 1.5) {
        c += ec * (0.2 * g.ambient.rgb + saturate(dot(n, key.dir)) * key.color * (0.3 + 5.0 * ggx_specular(n, v, key.dir, 0.3)));
    }
    return vec4<f32>(standard_out(c), 1.0);
}

// The boards: the case outside (kind 0 the front board, 4 the back, 5 the spine), the endpaper
// inside (1), board edges (2), the spine's inside (3).
//
// A book's cover art is an atlas in units of its height, 1.5 across: the foil swatch [0, 0.05), the
// back board [0.05, 0.7) (its fore-edge on the left), the spine [0.7, 0.85) (head up, the back
// board's side on the left) and the front board [0.85, 1.5); rgb the art (raw), alpha the foil. It is
// a whole layer of the cover store (`content.w`), or a slot a quarter of a layer across
// (`content.x`: layer × 4 + slot) holding the spine as it is and the boards and swatch at a third.
// Each art layer's masks (red: gloss, green: the emboss's height, 0.5 flat) fill a quarter of a layer
// at half the size, four art layers to a mask layer from `mat[4].w` on, and after the first two such
// groups to one, the second's in blue and alpha.

// The board's length (the uv's reach across) over a page's width, and its square over a page's height.
const BOARD_U: f32 = 1.02326;
const SQUARE_V: f32 = 0.015685;

// Atlas point `a` in the store: uv, layer, and the scale from the atlas to the store's uv.
fn cover_uv(b: Book, a: vec2<f32>) -> vec4<f32> {
    if (b.content.w >= 0.0) {
        return vec4<f32>(a.x / 1.5, a.y, b.content.w, 1.0);
    }
    let layer = floor(b.content.x / 4.0);
    // The spine as it is; the front board, the back board and the swatch (widened) a third each down.
    var p = vec3<f32>(a.x - 0.7, a.y, 1.0);
    if (a.x >= 0.85) {
        p = vec3<f32>(0.15 + (a.x - 0.85) / 3.0, a.y / 3.0, 1.0 / 3.0);
    } else if (a.x < 0.7) {
        let sw = a.x < 0.05;
        p = vec3<f32>(0.15 + select(a.x - 0.05, a.x * 13.0, sw) / 3.0, (select(1.0, 2.0, sw) + a.y) / 3.0, 1.0 / 3.0);
    }
    return vec4<f32>(((b.content.x - 4.0 * layer) * 0.375 + p.x) / 1.5, p.yz, layer).xywz;
}

// The paper grain at `uv`, three quarters of its tile to a board.
fn grain_at(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> f32 {
    return textureSampleGrad(bump_tex, linear_sampler, uv * 0.75, gx * 0.75, gy * 0.75).r;
}

fn overlay(a: f32, b: f32) -> f32 {
    return select(1.0 - 2.0 * (1.0 - a) * (1.0 - b), 2.0 * a * b, a < 0.5);
}

// A woven cloth's height, `g.misc.y` × `g.misc.z` threads to a board.
fn cloth_height(uv: vec2<f32>) -> f32 {
    let t = uv * vec2<f32>(g.misc.y, g.misc.z);
    let warp = 0.5 + 0.5 * sin(t.x * 2.0 * PI) * sin(t.y * PI);
    let weft = 0.5 + 0.5 * sin(t.y * 2.0 * PI) * sin(t.x * PI + PI * 0.5);
    return 0.5 * (warp + weft);
}

// A cover's masks at store point `c` (`cover_uv`), with the mask's gradients: its gloss, then the
// emboss's height there and a step along each gradient. Four art layers' masks to a group, in the
// quarters of a mask layer: the first group (with the whole layers) alone, the rest two to a mask
// layer, the second in blue and alpha.
fn cover_masks(b: Book, c: vec4<f32>, hx: vec2<f32>, hy: vec2<f32>) -> vec4<f32> {
    let g = floor(c.z / 4.0);
    let q = c.z - 4.0 * g;
    let qy = floor(q / 2.0);
    let mu = 0.5 * (c.xy + vec2<f32>(q - 2.0 * qy, qy));
    let ml = i32(b.mat[4].w + ceil(g / 2.0) + 0.5);
    let second = g > 0.5 && fract(g / 2.0) < 0.25;
    let m0k = textureSampleGrad(cover_tex, linear_sampler, mu, ml, hx, hy);
    let mk = select(m0k.xy, m0k.zw, second);
    let e1 = textureSampleGrad(cover_tex, linear_sampler, mu + hx, ml, hx, hy);
    let e2 = textureSampleGrad(cover_tex, linear_sampler, mu + hy, ml, hx, hy);
    return vec4<f32>(mk, select(e1.g, e1.a, second), select(e2.g, e2.a, second));
}

// Foil's colour: the swatch looked up by the surface's turn (`n`) and its place in view (`vp`); silver
// foil (`mat[2].x`) keeps the swatch's colours for its glints (returned second).
fn foil_swatch(b: Book, n: vec3<f32>, vp: vec3<f32>) -> array<vec3<f32>, 2> {
    let fd = b.mat[1].y;
    let idx = 0.5 * vec2<f32>(sin(-n.y * fd + vp.y * fd / 10.0 + b.mat[1].w), cos(-n.x * fd + vp.x * fd / 10.0 + b.mat[1].w));
    let sw = cover_uv(b, vec2<f32>(0.05 * (0.5 + 0.9 * idx.x), 0.5 + 0.98 * idx.y));
    let swatch = textureSampleLevel(cover_tex, linear_sampler, sw.xy, i32(sw.z + 0.5), 1.0).rgb;
    return array<vec3<f32>, 2>(mix(swatch, vec3<f32>(0.86, 0.88, 0.92), b.mat[2].x), swatch);
}

@fragment
fn fs_cover(in: MeshOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let kind = in.kind.x;
    let b = books[u32(in.kind.y)];
    let m0 = b.mat[0];
    let m1 = b.mat[1];
    let m2 = b.mat[2];
    let m3 = b.mat[3];
    let m4 = b.mat[4];
    // Where on the art: across the front board from the spine, the back board from the spine (its
    // fore-edge on the atlas's left), or the spine from the front board's root.
    let across = saturate(uv.x / BOARD_U);
    var a = vec2<f32>(0.85 + 0.65 * across, saturate((1.0 + SQUARE_V - uv.y) / (1.0 + 2.0 * SQUARE_V)));
    if (kind > 4.5) {
        a.x = 0.8499 - 0.1499 * saturate(uv.x);
    } else if (kind > 3.5) {
        a.x = 0.7 - 0.65 * across;
    }
    let dax = dpdx(a);
    let day = dpdy(a);
    let duvx = dpdx(uv);
    let duvy = dpdy(uv);
    let fwv = fwidth(uv);
    let sx = dpdx(in.world);
    let sy = dpdy(in.world);
    let vis = 1.0 - smoothstep(0.3, 0.9, max(fwv.x * g.misc.y, fwv.y * g.misc.z));
    // The paper's grain: the endpaper's, and a board's or a paper's base grain.
    let grain = vec3<f32>(grain_at(uv, duvx, duvy), grain_at(uv + duvx, duvx, duvy), grain_at(uv + duvy, duvx, duvy));
    let v = normalize(g.eye.xyz - in.world);
    let n_geo = normalize(in.normal);
    let paper_like = kind > 0.5 && kind < 1.5;
    // The view position (the camera looks down −z), for the foil's swatch and the gloss.
    let vp = g.eye.xyz - in.world;

    var albedo = b.cover.rgb;
    var foil = 0.0;
    var gloss = 0.0;
    var emboss = vec3<f32>(0.5);
    var c = vec4<f32>(0.0);
    // Under a jacket (`look.w`), the case is plain cloth: the art is the jacket's (its vertices' extra.w).
    let art = max(b.content.x, b.content.w) >= 0.0 && (kind < 0.5 || (kind > 3.5 && kind < 5.5)) && b.look.w <= in.extra.w;
    if (art) {
        c = cover_uv(b, clamp(a, vec2<f32>(0.0), vec2<f32>(1.5, 1.0)));
        let gx = vec2<f32>(dax.x / 1.5, dax.y) * c.w;
        let gy = vec2<f32>(day.x / 1.5, day.y) * c.w;
        let t = textureSampleGrad(cover_tex, linear_sampler, c.xy, i32(c.z + 0.5), gx, gy);
        albedo = t.rgb;
        foil = t.a;
        let mk = cover_masks(b, c, gx * 0.5, gy * 0.5);
        gloss = mk.x;
        emboss = mk.yzw;
    }
    // The ribbon and the headbands (kind 6): their own colour, the headbands' wound with a pale thread.
    if (kind > 5.5) {
        albedo = mix(in.extra.rgb, vec3<f32>(0.9, 0.87, 0.8), in.extra.w * step(0.5, fract(uv.x * 40.0)));
    }
    // Glitter: a sparse scatter of flakes over the art.
    let cell = floor(a * vec2<f32>(900.0, 600.0));
    let flake = hashu(cell.x, cell.y);
    let glit = m2.w * smoothstep(0.9, 1.0, flake) * vis;

    // 1. Bump: the base grain (worn off by foil, gloss and glitter) overlaid with the emboss.
    var base = vec3<f32>(0.5);
    if (m4.z < 0.5) {
        base = 0.5 + (vec3<f32>(cloth_height(uv), cloth_height(uv + duvx), cloth_height(uv + duvy)) - 0.5) * vis;
    } else if (m4.z < 2.5) {
        base = grain;
    }
    let bs = max(max(m0.z, m0.w), 1e-5);
    let worn = max(0.0, (1.0 - foil * m1.z) * (1.0 - gloss * m2.y * 10.0) * (1.0 - glit));
    var hgt = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        hgt[i] = bs * overlay(0.5 + (base[i] - 0.5) * m0.z / bs * worn, 0.5 + (emboss[i] - 0.5) * m0.w / bs);
    }
    var dh = hgt.yz - hgt.x;
    if (paper_like) {
        dh = (grain.yz - grain.x) * g.bounce2.w;
    }
    let r1 = cross(sy, n_geo);
    let r2 = cross(n_geo, sx);
    let det = dot(sx, r1);
    let n = normalize(abs(det) * n_geo - sign(det) * (dh.x * r1 + dh.y * r2));

    // 3. Foil: the swatch looked up by the board's turn and its place in view; silver foil keeps the
    // swatch's colours for its glints.
    var rainbow = vec3<f32>(1.0);
    var plain = vec3<f32>(1.0);
    var foil_mask = 0.0;
    if (art) {
        let sw = foil_swatch(b, n, vp);
        if (m2.x > 0.0) {
            rainbow = sw[1];
            plain = sw[0];
            foil_mask = saturate(foil * m1.z);
        }
        albedo = mix(albedo, sw[0], foil * m1.z);
    }
    // 4-6. Gloss shines where it is varnished; glitter flakes catch the light from some angles.
    var strength = m0.y + foil * m1.x + gloss * m2.z + glit * step(0.7, fract(flake * 91.7 + 3.0 * (v.x + v.y))) * 6.0;
    // 7. Bare cloth: the weave's gaps, and fibres.
    var cloth = saturate(1.0 - foil * m1.z - gloss * m2.y * 10.0 - glit);
    var shininess = m0.x / 4.25;
    var spec = vec3<f32>(1.0);
    if (paper_like) {
        albedo = srgb_to_linear(endpaper(u32(in.kind.y), uv, fwv));
        shininess = 30.0 / 4.25;
        strength = 0.0;
        spec = vec3<f32>(0.02);
        cloth = 0.0;
    } else if (kind > 2.5 && kind < 3.5) {
        albedo = vec3<f32>(0.08);
        cloth = 0.0;
    } else {
        let gap = smoothstep(0.0, 0.3, 0.52 - base.x);
        let t = uv * vec2<f32>(g.misc.y, g.misc.z);
        let fib = value_noise(t * vec2<f32>(9.0, 0.45)) + value_noise(t * vec2<f32>(0.45, 9.0)) - 1.0;
        albedo *= mix(1.0, (1.0 - m3.z * gap * vis) * (1.0 + fib * m3.w * vis), cloth);
    }
    // 8. Light: wrapped diffuse and a softened, cloth-dulled Blinn-Phong highlight, Charlie sheen on
    // bare cloth, and how much the foil glints.
    let key_seen = shadow_pcf(shadow_coord(in.world, n_geo), g.shadow.z, 5, ign(in.clip.xy));
    var col = g.ambient.rgb * albedo / PI;
    var sun_light = Light(g.sun_dir.xyz, g.sun_color.rgb);
    // Paper, and the small details (ribbons, headbands, a scroll's rolls and rods, a thumb index's
    // notches and tabs): the dark theme's mint fill is the boards' light, and on a thin cylinder it
    // reads as a mint rim, so they take it grey, as the paper does.
    if (paper_like || kind > 5.5) {
        sun_light = paper_sun();
    }
    let lights = array<Light, 3>(Light(g.key_dir.xyz, g.key_color.rgb * key_seen), sun_light, shadowed_spot(in.world, n_geo, in.clip.xy));
    var glint = 0.0;
    for (var i = 0; i < 3; i++) {
        let l = lights[i];
        col += blinn_phong(n, v, l, albedo, spec, shininess, strength * mix(1.0, m3.x, cloth), m4.y * cloth);
        let h = normalize(l.dir + v);
        let nh = saturate(dot(n, h));
        let nl = saturate(dot(n, l.dir));
        glint += pow(nh, 8.0) * nl * luma(l.color);
        if (cloth * m3.y > 0.001) {
            let nv = saturate(dot(n, v));
            let r = max(m4.x, 0.07);
            let sin2h = max(1.0 - nh * nh, 0.0078125);
            let d = (2.0 + 1.0 / r) * pow(sin2h, 0.5 / r) / (2.0 * PI);
            let vis_s = 1.0 / (4.0 * (nl + nv - nl * nv) + 0.05);
            col += nl * l.color * mix(albedo, vec3<f32>(1.0), 0.35) * d * vis_s * m3.y * cloth;
        }
    }
    // True colour (`mat[5].x`): printed art in its own colours. The lights' colour and strength come
    // out: a board lit as well as one square to the eye, or better, shows the art as it is, one
    // turned from the light darker (by its white's light over a square board's); the highlights and
    // sheen stay, grey, and they are what brightens it.
    let tc = b.mat[5].x;
    if (tc > 0.0 && !paper_like && kind < 5.5) {
        var dif = g.ambient.rgb / PI;
        var square = dif;
        let wrap = m4.y * cloth;
        for (var i = 0; i < 3; i++) {
            dif += blinn_phong(n, v, lights[i], vec3<f32>(1.0), spec, shininess, 0.0, wrap);
            // (The key unshadowed: a shadow darkens the board as it would the art.)
            var l = lights[i];
            if (i == 0) {
                l.color = g.key_color.rgb;
            }
            square += blinn_phong(v, v, l, vec3<f32>(1.0), spec, shininess, 0.0, wrap);
        }
        let rest = max(col - albedo * dif, vec3<f32>(0.0));
        col = mix(col, albedo * min(luma(dif) / max(luma(square), 1e-4), 1.0) + luma(rest), tc);
    }
    // 9. Silver foil takes its swatch's colours where it glints.
    col *= mix(vec3<f32>(1.0), rainbow / max(plain, vec3<f32>(0.05)), smoothstep(0.15, 1.5, glint) * foil_mask);
    if (paper_like) {
        // Light bounced onto the pastedown: four soft blobs, each tinted a little apart.
        let rs = max(0.1, g.bounce2.x);
        let at = array<vec3<f32>, 4>(vec3<f32>(0.3, 0.7, 1.0), vec3<f32>(0.7, 0.3, 0.9), vec3<f32>(0.5, 0.5, 1.1), vec3<f32>(0.2, 0.4, 0.8));
        let tint = array<vec3<f32>, 4>(vec3<f32>(1.0, 0.85, 0.7), vec3<f32>(0.7, 0.85, 1.0), vec3<f32>(0.9, 1.0, 0.8), vec3<f32>(0.8, 0.7, 1.0));
        var glow = vec3<f32>(0.0);
        for (var i = 0; i < 4; i++) {
            let f = 1.0 - saturate(length(uv - at[i].xy) / (rs * at[i].z));
            glow += f * f * tint[i];
        }
        col += glow * g.bounce.rgb * g.bounce.w * 0.06;
        let gr = rand2(in.clip.xy) - 0.5;
        let mask = 0.3 + 0.7 * (1.0 - smoothstep(0.3, 1.2, luma(col)));
        col += gr * mask * g.bounce2.z;
    }
    // The pastedown is paper, and a scroll's rolls are (drawn with the small details): their
    // highlights roll off as a page's do.
    if (paper_like || kind > 5.5) {
        return vec4<f32>(paper_out(col), 1.0);
    }
    return vec4<f32>(raw_out(col), 1.0);
}

// Metal fittings (clasps, corner pieces, bosses: `crate::hardware`, their own pass): polished metal
// in the vertex's colour, the key, the fill and the spot as sharp highlights over a broad sheen, the
// room mirrored as a soft gradient from the floor's dark to the ceiling's light.
@fragment
fn fs_metal(in: MeshOut) -> @location(0) vec4<f32> {
    let c = srgb_to_linear(in.extra.rgb);
    let n = normalize(in.normal);
    let v = normalize(g.eye.xyz - in.world);
    let r = reflect(-v, n);
    let room = mix(vec3<f32>(0.05), vec3<f32>(0.75), smoothstep(-0.6, 0.9, r.y));
    var col = c * (0.25 * g.ambient.rgb + room);
    let lights = array<Light, 3>(Light(g.key_dir.xyz, g.key_color.rgb * shadow_pcf(shadow_coord(in.world, n), g.shadow.z, 5, ign(in.clip.xy))), paper_sun(), shadowed_spot(in.world, n, in.clip.xy));
    for (var i = 0; i < 3; i++) {
        col += blinn_phong(n, v, lights[i], c * 0.3, c, 70.0, 2.4, 0.0) + blinn_phong(n, v, lights[i], vec3<f32>(0.0), c, 12.0, 0.8, 0.0);
    }
    return vec4<f32>(raw_out(col), 1.0);
}

// The wall behind: transparent except where the book's shadow falls on it.
struct WallOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

@vertex
fn vs_wall(@location(0) a0: vec4<f32>) -> WallOut {
    var out: WallOut;
    // page.z: the wall's shift back from its place (behind a shelf).
    let p = a0.xyz + vec3<f32>(0.0, 0.0, g.page.z);
    out.clip = g.view_proj * vec4<f32>(p, 1.0);
    out.world = p;
    return out;
}

@fragment
fn fs_wall(in: WallOut) -> @location(0) vec4<f32> {
    let sc = shadow_coord(in.world, vec3<f32>(0.0, 0.0, 1.0));
    let lit = shadow_pcf(sc, g.shadow2.y, 16, ign(in.clip.xy));
    let alpha = g.shadow2.z * (1.0 - lit);
    let q = in.clip.xy + fract(g.eye.w * 7.13) * 100.0;
    let grain = rand2(q);
    let rgb = srgb_to_linear(vec3<f32>(0.039, 0.039, 0.071)) + (grain - 0.5) * 0.03 * vec3<f32>(0.824, 0.824, 0.816);
    return vec4<f32>(standard_out(max(rgb, vec3<f32>(0.0))), alpha);
}
