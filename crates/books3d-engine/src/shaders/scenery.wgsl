// A shelf scene's scenery: oriented boxes, instanced, lit as the books' standard materials are (the
// key light with its shadow, the sun, the spot, the ambient), drawn in the book pass after the books,
// and into the shadow maps with them (`vs_cast`). Its own module and pipelines (the books' shader is
// untouched); its bind group is the pass's first, so `Globals` here must match book.wgsl's (a test
// checks it).
//
// Each box: its middle (w: its kind) and its three half-axes (w: its colour, sRGB). Kinds: 0 wood (the
// grain along x), 1 plain, 2 stone, 3 round (a column: its sides' normals turn round y), 4 a lamp, 5 a
// row of books' spines on a shelf (along x, their tops up y, facing +z; the colour seeds them), 6 a
// shade (`fs_shade`: its top catches the key light's shadow and is otherwise clear, as the wall
// behind the books; x.w: how dark, of the wall's; y.w, z.w: half the footprint of what stands on it,
// which darkens it close round), 7 a sawn plank (wood, its edges and end grain darker), 8 a turned
// post (round as 3, of wood, the grain up its y), 9 a mist (`fs_mist`: its top takes what is drawn
// behind it away, to the page: nothing at its z's lower end, all of it from x.w of the way up from
// its middle). Far off, everything fades into the dark (nearer than
// that, nothing changes). Kinds from 10 are the library's: the kind less 10, lit by a lamp of its own
// and not by the books' lights (its colour, or a row of spines' seed, packed in x.w as 0xrrggbb; y.w
// and z.w: where the lamp is from the box's middle, along its x and along its y or z, whichever it is
// the longer in), and in the shades' pass a lamp's glow (a globe and its halo round the middle of an
// upright box, of its colour).

const PI: f32 = 3.14159265;

struct Globals {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    ambient: vec4<f32>,
    key_dir: vec4<f32>,
    key_color: vec4<f32>,
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    spot_pos: vec4<f32>,
    spot_dir: vec4<f32>,
    spot_color: vec4<f32>,
    shadow: vec4<f32>,
    shadow2: vec4<f32>,
    tint_mid: vec4<f32>,
    tint_dark: vec4<f32>,
    hue: vec4<f32>,
    page: vec4<f32>,
    bounce: vec4<f32>,
    bounce2: vec4<f32>,
    page_spec: vec4<f32>,
    misc: vec4<f32>,
    spot_view_proj: mat4x4<f32>,
    spot_shadow: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(4) var shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_sampler: sampler_comparison;

struct BoxOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Where on the box, from its middle (world units along its axes), and half its size.
    @location(2) local: vec3<f32>,
    @location(3) @interpolate(flat) look: vec4<f32>,
    @location(4) @interpolate(flat) half: vec3<f32>,
};

// The cube's 36 corners: face f (x−, x+, y−, y+, z−, z+), two triangles wound outward.
fn corner(i: u32) -> vec3<f32> {
    let f = i / 6u;
    var order = array<u32, 6>(0u, 2u, 1u, 1u, 2u, 3u);
    let k = order[i % 6u];
    let a = f32(k & 1u) * 2.0 - 1.0;
    let b = f32(k >> 1u) * 2.0 - 1.0;
    let s = f32(f & 1u) * 2.0 - 1.0;
    // Wound counter-clockwise seen from outside: the second axis flips with the side.
    let c = vec2<f32>(a, b * s);
    switch (f / 2u) {
        case 0u: {
            return vec3<f32>(s, c.y, c.x);
        }
        case 1u: {
            return vec3<f32>(c.x, s, c.y);
        }
        default: {
            return vec3<f32>(c.y, c.x, s);
        }
    }
}

@vertex
fn vs_box(@builtin(vertex_index) vi: u32, @location(0) c: vec4<f32>, @location(1) x: vec4<f32>, @location(2) y: vec4<f32>, @location(3) z: vec4<f32>) -> BoxOut {
    let p = corner(vi);
    let world = c.xyz + x.xyz * p.x + y.xyz * p.y + z.xyz * p.z;
    let f = vi / 6u;
    var n = select(select(z.xyz, y.xyz, f < 4u), x.xyz, f < 2u) * (f32(f & 1u) * 2.0 - 1.0);
    if (((c.w > 2.5 && c.w < 3.5) || (c.w > 7.5 && c.w < 8.5)) && f / 2u != 1u) {
        n = x.xyz * p.x + z.xyz * p.z;
    }
    var out: BoxOut;
    out.clip = g.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normalize(n);
    out.half = vec3<f32>(length(x.xyz), length(y.xyz), length(z.xyz));
    out.local = p * out.half;
    out.look = vec4<f32>(x.w, y.w, z.w, c.w);
    return out;
}

// The boxes into the shadow map being drawn (the key light's, or the spot's).
@vertex
fn vs_cast(@builtin(vertex_index) vi: u32, @location(0) c: vec4<f32>, @location(1) x: vec4<f32>, @location(2) y: vec4<f32>, @location(3) z: vec4<f32>) -> @builtin(position) vec4<f32> {
    let p = corner(vi);
    return g.light_view_proj * vec4<f32>(c.xyz + x.xyz * p.x + y.xyz * p.y + z.xyz * p.z, 1.0);
}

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

fn standard_out(c: vec3<f32>) -> vec3<f32> {
    let input = mat3x3<f32>(vec3<f32>(0.59719, 0.07600, 0.02840), vec3<f32>(0.35458, 0.90834, 0.13383), vec3<f32>(0.04823, 0.01566, 0.83777));
    let output = mat3x3<f32>(vec3<f32>(1.60475, -0.10208, -0.00327), vec3<f32>(-0.53108, 1.10813, -0.07276), vec3<f32>(-0.07367, -0.00605, 1.07602));
    var v = input * (c / 0.6);
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    v = clamp(output * (a / b), vec3<f32>(0.0), vec3<f32>(1.0));
    return select(linear_to_srgb(v), v, g.hue.w > 0.5);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The key light's shadow: a 5-tap PCF of the map (lit where the map doesn't reach).
fn shadow(world: vec3<f32>, n: vec3<f32>, frag: vec2<f32>) -> f32 {
    let p = g.light_view_proj * vec4<f32>(world + n * g.shadow.y, 1.0);
    let c = p.xyz / p.w;
    let sc = vec3<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5, c.z + g.shadow.x);
    if (sc.x < 0.0 || sc.x > 1.0 || sc.y < 0.0 || sc.y > 1.0 || sc.z > 1.0 || g.shadow2.w < 0.5) {
        return 1.0;
    }
    let phi = 2.0 * PI * fract(52.9829189 * fract(dot(frag, vec2<f32>(0.06711056, 0.00583715))));
    let r = g.shadow.z / g.shadow.w;
    var sum = 0.0;
    for (var i = 0; i < 5; i++) {
        let fi = f32(i);
        let a = fi * 2.399963229728653 + phi;
        sum += textureSampleCompareLevel(shadow_tex, shadow_sampler, sc.xy + sqrt((fi + 0.5) / 5.0) * vec2<f32>(cos(a), sin(a)) * r, sc.z);
    }
    return sum / 5.0;
}

fn light(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, color: vec3<f32>, albedo: vec3<f32>, gloss: f32) -> vec3<f32> {
    let nl = saturate(dot(n, l));
    let h = normalize(l + v);
    return nl * color * (albedo / PI + vec3<f32>(gloss * pow(saturate(dot(n, h)), 24.0)));
}

@fragment
fn fs_box(in: BoxOut) -> @location(0) vec4<f32> {
    let lit = in.look.w > 9.5;
    let kind = select(in.look.w, in.look.w - 10.0, lit);
    let packed = in.look.r;
    let rgb = select(in.look.rgb, vec3<f32>(floor(packed / 65536.0), floor(packed / 256.0) % 256.0, packed % 256.0) / 255.0, lit);
    var albedo = srgb_to_linear(rgb);
    // (A turned post's grain runs up it.)
    let q = select(in.local, in.local.yxz, kind > 7.5);
    var gloss = 0.02;
    if (kind < 0.5 || kind > 6.5) {
        // Wood: rings across the grain, wavering along it, and fine streaks.
        let w = noise(vec2<f32>(q.x * 0.08, q.y * 0.7 + q.z * 0.3)) * 3.0;
        let ring = fract((q.y * 0.9 + q.z * 0.6 + w) * 1.4);
        let streak = noise(vec2<f32>(q.x * 0.6, (q.y + q.z) * 18.0));
        albedo *= 0.82 + 0.16 * smoothstep(0.1, 0.9, ring) + 0.1 * streak;
        gloss = 0.06;
        if (kind > 6.5 && kind < 7.5) {
            // Sawn: a little darker toward each face's rim, and the end grain darker still.
            let rim = in.half - abs(q);
            let n0 = abs(normalize(in.normal));
            let d = min(mix(rim.x, 9.0, step(0.5, n0.x)), min(mix(rim.y, 9.0, step(0.5, n0.y)), mix(rim.z, 9.0, step(0.5, n0.z))));
            albedo *= (0.8 + 0.2 * smoothstep(0.0, 0.14, d)) * (1.0 - 0.22 * step(0.5, n0.x));
        }
    } else if (kind > 1.5 && kind < 2.5) {
        let s = noise(q.xz * 0.9 + q.y * 0.3) * 0.6 + noise(q.xy * 3.1 + q.z) * 0.4;
        albedo *= 0.86 + 0.22 * s;
    } else if (kind > 4.5) {
        // Spines: books of uneven thickness, each its own height and leather, gilt bands under the
        // head and on some a label between them; here and there a book is out.
        let seed = dot(rgb, vec3<f32>(17.0, 31.0, 7.0));
        let x = q.x / 2.6 + 0.35 * sin(q.x * 0.83 + seed * 40.0) + 100.0;
        let k = floor(x);
        let u = fract(x);
        let top = 0.84 * hash(vec2<f32>(seed, k));
        let down = top - q.y / in.half.y;
        if (down < 0.0 || u < 0.05 || u > 0.95 || hash(vec2<f32>(k, seed + 9.0)) > 0.94) {
            discard;
        }
        var leather = array<vec3<f32>, 6>(vec3<f32>(0.36, 0.15, 0.12), vec3<f32>(0.30, 0.22, 0.14), vec3<f32>(0.18, 0.26, 0.20), vec3<f32>(0.20, 0.22, 0.32), vec3<f32>(0.46, 0.36, 0.22), vec3<f32>(0.26, 0.14, 0.18));
        let pick = leather[u32(hash(vec2<f32>(k, seed)) * 5.999)];
        albedo = pick * pick * (0.55 + 0.6 * hash(vec2<f32>(k, 3.0))) * (0.55 + 0.65 * sin(u * PI));
        if (hash(vec2<f32>(k, 5.0)) > 0.55 && abs(down - 0.33) < 0.11 && abs(u - 0.5) < 0.32) {
            albedo *= 0.3;
        }
        if (abs(down - 0.16) < 0.016 || abs(down - 0.5) < 0.016) {
            albedo = vec3<f32>(0.34, 0.24, 0.08);
            gloss = 0.3;
        }
    } else if (kind > 3.5) {
        return vec4<f32>(standard_out(albedo * 3.0), 1.0);
    }
    let n = normalize(in.normal);
    let v = normalize(g.eye.xyz - in.world);
    let vis = shadow(in.world, n, in.clip.xy);
    if (lit) {
        // The library's own light: its lamp's pool, warm, on a dim cool ambient (what faces up takes
        // more of it, a shelf's underside little); the books' shadow still falls on it; far off it
        // sinks into a cool haze.
        let across = select(in.local.z, in.local.y, in.half.y > in.half.z);
        let d = vec2<f32>(in.local.x - in.look.g, across - in.look.b);
        let pool = 1.0 / (1.0 + dot(d, d) / 3600.0);
        let lamp = albedo * (vec3<f32>(0.035, 0.045, 0.06) + vec3<f32>(2.1, 1.42, 0.78) * pool) * (0.66 + 0.34 * n.y) * (0.5 + 0.5 * vis);
        let haze = 1.0 - exp(-max(distance(g.eye.xyz, in.world) - 125.0, 0.0) / 85.0);
        return vec4<f32>(standard_out(mix(lamp, vec3<f32>(0.02, 0.034, 0.058), haze)), 1.0);
    }
    var c = g.ambient.rgb * albedo / PI;
    c += light(n, v, g.key_dir.xyz, g.key_color.rgb * vis, albedo, gloss);
    c += light(n, v, g.sun_dir.xyz, g.sun_color.rgb, albedo, gloss);
    let sl = normalize(g.spot_pos.xyz - in.world);
    let cone = smoothstep(g.spot_dir.w, g.spot_color.w, dot(sl, g.spot_dir.xyz));
    c += light(n, v, sl, g.spot_color.rgb * cone, albedo, gloss);
    let fog = 1.0 - exp(-max(distance(g.eye.xyz, in.world) - 160.0, 0.0) / 220.0);
    return vec4<f32>(standard_out(mix(c, vec3<f32>(0.035, 0.027, 0.02), fog)), 1.0);
}

fn rand2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

// A shade: clear but for the key light's shadow on it, exactly as the wall behind the books takes it
// (book.wgsl's `fs_wall`: the same 16 taps, softness, darkness and grain), `look.x` times as dark.
@fragment
fn fs_shade(in: BoxOut) -> @location(0) vec4<f32> {
    if (in.look.w > 9.5) {
        // A lamp's glow, by how near the eye's line through this point passes the box's middle: its
        // globe, and the halo round it.
        let to = in.world - in.local - g.eye.xyz;
        let ray = normalize(in.world - g.eye.xyz);
        let off = length(to - ray * dot(to, ray)) / in.half.x;
        let globe = 1.0 - smoothstep(0.1, 0.13, off);
        let glow = mix(in.look.rgb, vec3<f32>(1.0, 0.96, 0.86), globe);
        return vec4<f32>(select(glow, srgb_to_linear(glow), g.hue.w > 0.5), max(globe, 0.7 * pow(saturate(1.0 - off), 2.0)));
    }
    let p = g.light_view_proj * vec4<f32>(in.world + normalize(in.normal) * g.shadow.y, 1.0);
    let c = p.xyz / p.w;
    let sc = vec3<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5, c.z + g.shadow.x);
    var lit = 1.0;
    if (!(sc.x < 0.0 || sc.x > 1.0 || sc.y < 0.0 || sc.y > 1.0 || sc.z > 1.0 || g.shadow2.w < 0.5)) {
        let phi = 2.0 * PI * fract(52.9829189 * fract(dot(in.clip.xy, vec2<f32>(0.06711056, 0.00583715))));
        let r = g.shadow2.y / g.shadow.w;
        var sum = 0.0;
        for (var i = 0; i < 16; i++) {
            let fi = f32(i);
            let a = fi * 2.399963229728653 + phi;
            sum += textureSampleCompareLevel(shadow_tex, shadow_sampler, sc.xy + sqrt((fi + 0.5) / 16.0) * vec2<f32>(cos(a), sin(a)) * r, sc.z);
        }
        lit = sum / 16.0;
    }
    var alpha = saturate(g.shadow2.z * in.look.x) * (1.0 - lit);
    // Under a scene's scenery (`look.yz`: half its footprint, about the shade's middle): the dusk
    // close round its foot.
    if (in.look.y > 0.0) {
        let d = length(max(abs(in.local.xz) - in.look.yz, vec2<f32>(0.0)));
        let near = 1.0 - smoothstep(0.0, 4.5, d);
        // (And only what falls near it: a shadow from high above it lands far off, on nothing.)
        alpha = 1.0 - (1.0 - alpha * (1.0 - smoothstep(14.0, 40.0, d))) * (1.0 - saturate(0.5 * g.shadow2.z * in.look.x) * near * near);
    }
    let grain = rand2(in.clip.xy + fract(g.eye.w * 7.13) * 100.0);
    let rgb = srgb_to_linear(vec3<f32>(0.039, 0.039, 0.071)) + (grain - 0.5) * 0.03 * (g.bounce2.z / 0.116) * vec3<f32>(0.824, 0.824, 0.816);
    return vec4<f32>(standard_out(max(rgb, vec3<f32>(0.0))), alpha);
}

// A mist: what is drawn behind it fades away up its z (the blend takes the target's colour and cover
// away by this alpha), so a tall scene leaves the view softly instead of at the canvas's edge.
@fragment
fn fs_mist(in: BoxOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, smoothstep(-in.half.z, in.look.x * in.half.z, in.local.z));
}
