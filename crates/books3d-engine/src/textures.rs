//! Procedural textures, made once at start-up: the paper grain that bumps every page, and the
//! page-block edge (sheets of paper seen edge-on). Both come with box-filtered mip chains.

/// A texture's mip levels, largest first, as RGBA8 (or R8 when `channels` is 1).
pub(crate) struct Image {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) channels: u32,
    pub(crate) levels: Vec<Vec<u8>>,
}

fn mips(width: u32, height: u32, channels: u32, base: Vec<u8>) -> Image {
    let mut levels = vec![base];
    let (mut w, mut h) = (width, height);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let prev = levels.last().expect("has a level");
        let mut next = vec![0u8; (nw * nh * channels) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..channels {
                    let mut sum = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (2 * x + dx).min(w - 1);
                        let sy = (2 * y + dy).min(h - 1);
                        sum += u32::from(prev[((sy * w + sx) * channels + c) as usize]);
                    }
                    next[((y * nw + x) * channels + c) as usize] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push(next);
        (w, h) = (nw, nh);
    }
    Image { width, height, channels, levels }
}

/// The integer hash of the edge texture.
fn ihash(x: i32, y: i32) -> f32 {
    let a = (x as u32).wrapping_mul(0x1656_67b1).wrapping_add((y as u32).wrapping_mul(0x27d4_eb2f));
    let h = (a ^ (a >> 13)).wrapping_mul(0x4bf1_9f61);
    (f64::from(h ^ (h >> 16)) / 4_294_967_296.0) as f32
}

fn vnoise(x: f32, y: f32) -> f32 {
    let (cx, cy) = (x.floor(), y.floor());
    let (fx, fy) = (x - cx, y - cy);
    let (cx, cy) = (cx as i32, cy as i32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(fx), s(fy));
    let a = ihash(cx, cy);
    let b = ihash(cx + 1, cy);
    let c = ihash(cx, cy + 1);
    let d = ihash(cx + 1, cy + 1);
    (a + (b - a) * u) + ((c + (d - c) * u) - (a + (b - a) * u)) * v
}

/// The mulberry32 generator.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t));
        (f64::from(t ^ (t >> 14)) / 4_294_967_296.0) as f32
    }
}

/// Paper sheets seen edge-on, 1024 across the thickness by 256 along the edge (sRGB).
pub(crate) fn page_edge() -> Image {
    let mut rng = Rng(24301);
    struct Sheet {
        at: f32,
        depth: f32,
        bright: f32,
        tint: [f32; 3],
    }
    let mut sheets = Vec::new();
    let mut pos = 0.0f32;
    while pos < 1032.0 {
        let depth = 0.08 + rng.next() * rng.next() * 0.32;
        let bright = (rng.next() - 0.5) * 0.04;
        let a = rng.next();
        let m = rng.next();
        let tint = if a < 0.10 {
            [-0.012 * m, -0.006 * m, 0.014 * m]
        } else if a < 0.15 {
            [0.010 * m, 0.004 * m, -0.010 * m]
        } else {
            [0.0; 3]
        };
        sheets.push(Sheet { at: pos, depth, bright, tint });
        let step = 2.4 + 2.4 * rng.next();
        pos += step + if rng.next() < 0.05 { 2.5 } else { 0.0 };
    }
    // The profile across the thickness, 4 samples a pixel.
    let mut profile = vec![[0.0f32; 3]; 4096];
    let mut k = 0;
    for (i, out) in profile.iter_mut().enumerate() {
        let t = i as f32 / 4.0;
        while k + 1 < sheets.len() && sheets[k + 1].at <= t {
            k += 1;
        }
        let s = &sheets[k];
        let next_at = sheets.get(k + 1).map_or(s.at + 3.5, |n| n.at);
        let c = t - s.at;
        let f = next_at - t;
        let gap = if c < f { s.depth * (-c * c / 0.845).exp() } else { sheets.get(k + 1).map_or(0.05, |n| n.depth) * (-f * f / 0.845).exp() };
        let bulge = 0.026 * (std::f32::consts::PI * (c / (next_at - s.at)).clamp(0.0, 1.0)).sin();
        let drift = (vnoise(t / 37.0, 3.1) - 0.5) * 0.05 + (vnoise(t / 160.0, 9.7) - 0.5) * 0.04;
        let val = 0.93 + s.bright + drift + bulge - gap;
        *out = [val + s.tint[0], val + s.tint[1], val + s.tint[2]];
    }
    let (w, h) = (1024u32, 256u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (xf, yf) = (x as f32, y as f32);
            let wob = (vnoise(xf / 28.0, yf / 48.0) - 0.5) * 2.0 + (vnoise(xf / 90.0 + 7.3, yf / 110.0 + 2.1) - 0.5) * 1.6;
            let s = ((xf + wob) * 4.0).clamp(0.0, 4094.999);
            let i = s.floor() as usize;
            let t = s - i as f32;
            let n = (vnoise(0.9 * xf, yf / 7.0) - 0.5) * 0.03 + (ihash(x as i32 + 9173, y as i32) - 0.5) * 0.022;
            let o = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                let v = profile[i][c] + (profile[i + 1][c] - profile[i][c]) * t;
                px[o + c] = ((v + n) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            px[o + 3] = 255;
        }
    }
    mips(w, h, 4, px)
}

/// Tileable value noise with periods `px`, `py` lattice cells.
fn tile_noise(x: f32, y: f32, (px, py): (i32, i32), seed: i32) -> f32 {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(fx), s(fy));
    let h = |a: i32, b: i32| ihash(a.rem_euclid(px) + seed * 7919, b.rem_euclid(py) - seed * 104_729);
    let a = h(cx, cy);
    let b = h(cx + 1, cy);
    let c = h(cx, cy + 1);
    let d = h(cx + 1, cy + 1);
    let top = a + (b - a) * u;
    top + ((c + (d - c) * u) - top) * v
}

/// A tileable paper grain (height, 0…1): soft cockling, a finer tooth, and short fibres in every
/// direction.
pub(crate) fn paper_bump() -> Image {
    let n = 512u32;
    let mut px = vec![0u8; (n * n) as usize];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            let mut h = 0.0;
            let mut total = 0.0;
            for (o, (p, amp)) in [(3, 1.0), (6, 0.7), (12, 0.45), (24, 0.3), (48, 0.2), (96, 0.14)].into_iter().enumerate() {
                h += amp * tile_noise(u * p as f32, v * p as f32, (p, p), o as i32);
                total += amp;
            }
            h /= total;
            // Fibres: thin ridges where a mid-frequency noise crosses one half, in two warped fields.
            let f1 = tile_noise(u * 40.0 + 3.0 * h, v * 40.0, (40, 40), 21);
            let f2 = tile_noise(u * 40.0, v * 40.0 + 3.0 * h, (40, 40), 23);
            let ridge = |f: f32| (1.0 - (f - 0.5).abs() * 8.0).max(0.0).powi(2);
            h += 0.05 * (ridge(f1) + ridge(f2));
            px[(y * n + x) as usize] = (h.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    mips(n, n, 1, px)
}
