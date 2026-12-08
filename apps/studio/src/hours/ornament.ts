/**
 * The Book of Hours' painted decoration, drawn as SVG and CSS: burnished gold (`var(--gold)`, which
 * the page images lay as gold the light catches) with lapis blue, rose and vermilion, white tracery
 * and black hairline stems, after the Parisian manuscripts of about 1400–1416. Champ initials (a gold
 * letter on a ground of blue and rose, a verse's first letter), painted initials (a blue or rose
 * letter heightened in white on a gold ground with leaves in its corners, a section's first letter),
 * line fillers, and borders of ivy rinceaux: hairline stems curling into spirals, each ending in a gold
 * ivy leaf, a coloured leaf or a gold dot (a bezant) with its three sprigs.
 */

export const BLUE = "#23479a";
export const ROSE = "#c24a6a";
export const VERMILION = "#b4271c";
const INK = "#2a221c";

/** A small, repeatable random sequence (a page's ornament falls the same on every draw). */
export function random(seed: number): () => number {
  let s = (seed * 2654435761) >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

const f = (n: number) => (Math.round(n * 100) / 100).toString();

/** An ivy leaf, three-pointed, `l` long at (x, y) pointing along angle `a`. */
function ivy(x: number, y: number, a: number, l: number, fill: string): string {
  const pts: [number, number][] = [
    [0, 0],
    [-0.42, 0.28],
    [-0.3, 0.5],
    [-0.52, 0.72],
    [-0.16, 0.7],
    [0, 1],
    [0.16, 0.7],
    [0.52, 0.72],
    [0.3, 0.5],
    [0.42, 0.28],
  ];
  const c = Math.cos(a);
  const s = Math.sin(a);
  const p = pts.map(([u, v]) => [x + (v * c - u * s) * l, y + (v * s + u * c) * l]);
  let d = `M${f(p[0][0])} ${f(p[0][1])}`;
  for (let i = 1; i < p.length; i++) {
    const q = p[(i + 1) % p.length];
    d += ` Q${f(p[i][0])} ${f(p[i][1])} ${f((p[i][0] + q[0]) / 2)} ${f((p[i][1] + q[1]) / 2)}`;
  }
  return `<path d="${d}Z" style="${fill}" stroke="${INK}" stroke-width="0.25"/>`;
}

/** A tendril from (x, y) curling `turn` (signed) round to a spiral `r` across, and what it ends in. */
function tendril(x: number, y: number, a: number, r: number, turn: number, end: number, rand: () => number): string {
  const pts: [number, number][] = [];
  let px = x;
  let py = y;
  let ang = a;
  const n = 14;
  for (let i = 0; i <= n; i++) {
    pts.push([px, py]);
    const t = i / n;
    const step = (r * 2.4 * (1 - 0.55 * t)) / n;
    ang += ((turn * (0.15 + 0.9 * t)) / n) * 4;
    px += Math.cos(ang) * step;
    py += Math.sin(ang) * step;
  }
  let d = `M${f(pts[0][0])} ${f(pts[0][1])}`;
  for (let i = 1; i < pts.length - 1; i += 2) d += ` Q${f(pts[i][0])} ${f(pts[i][1])} ${f(pts[i + 1][0])} ${f(pts[i + 1][1])}`;
  let out = `<path d="${d}" fill="none" stroke="${INK}" stroke-width="0.45" stroke-linecap="round"/>`;
  const [ex, ey] = pts[pts.length - 1];
  // Halfway, a leaf off the stem's outside.
  const [mx, my] = pts[6];
  const side = ang - turn * 1.6;
  if (end < 0.55) out += ivy(ex, ey, ang + turn * 0.6, r * 1.05, "fill:var(--gold)");
  else if (end < 0.75) out += ivy(ex, ey, ang + turn * 0.6, r * 0.9, `fill:${rand() < 0.5 ? BLUE : ROSE}`);
  else out += bezant(ex, ey, r * 0.2, ang);
  if (rand() < 0.5) out += ivy(mx, my, side, r * 0.42, "fill:var(--gold)");
  return out;
}

/** A gold dot with three hairline sprigs. */
function bezant(x: number, y: number, r: number, a: number): string {
  let out = "";
  for (let k = -1; k <= 1; k++) {
    const b = a + k * 0.9;
    const l = r * 2.6;
    out += `<path d="M${f(x)} ${f(y)} q${f(Math.cos(b) * l * 0.6 - Math.sin(b) * l * 0.25)} ${f(Math.sin(b) * l * 0.6 + Math.cos(b) * l * 0.25)} ${f(Math.cos(b) * l)} ${f(Math.sin(b) * l)}" fill="none" stroke="${INK}" stroke-width="0.35"/>`;
  }
  return out + `<circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" style="fill:var(--gold)" stroke="${INK}" stroke-width="0.25"/>`;
}

/** A rectangle, x, y, width, height. */
export type Rect = [number, number, number, number];

/**
 * Ivy rinceaux along a band of the margin (`band`: x, y, width, height): a hairline stem winding down
 * its length, and at each bend a tendril springing off the bend's outside and curling into a spiral
 * that ends in a gold ivy leaf (now and then a blue or rose one), a gold leaf on the stem between and a
 * gold bezant with its sprigs in each bend's hollow. SVG elements, in the page's coordinates.
 */
export function rinceaux(band: Rect, seed: number, most = Infinity): string {
  const [bx, by, bw, bh] = band;
  // A broad margin takes several stems side by side, none broader than `most`.
  const short = Math.min(bw, bh);
  const k = Math.ceil(short / most - 0.15);
  if (k > 1) {
    let out = "";
    for (let i = 0; i < k; i++) out += rinceaux(bw <= bh ? [bx + (i * bw) / k, by, bw / k, bh] : [bx, by + (i * bh) / k, bw, bh / k], seed * 7 + i);
    return out;
  }
  const rand = random(seed);
  const tall = bh >= bw;
  const across = tall ? bw : bh;
  const along = tall ? bh : bw;
  // A point `t` along the band and `o` across it from its middle, in the page.
  const at = (t: number, o: number): [number, number] => (tall ? [bx + bw / 2 + o, by + t] : [bx + t, by + bh / 2 + o]);
  const amp = across * 0.2;
  const wave = Math.max(across * 1.6, 18);
  const n = Math.max(1, Math.round(along / wave));
  const lambda = along / n;
  let stem = "";
  const steps = n * 12;
  for (let i = 0; i <= steps; i++) {
    const t = (i / steps) * along;
    const [x, y] = at(t, amp * Math.sin((t / lambda) * 2 * Math.PI));
    stem += `${i ? "L" : "M"}${f(x)} ${f(y)}`;
  }
  let out = `<path d="${stem}" fill="none" stroke="${INK}" stroke-width="0.5"/>`;
  // The direction along the band, and across it, as angles.
  const dirAlong = tall ? Math.PI / 2 : 0;
  for (let k = 0; k < 2 * n; k++) {
    const t = (k + 0.5) * (lambda / 2) + (rand() - 0.5) * lambda * 0.08;
    const side = Math.sin((t / lambda) * 2 * Math.PI) >= 0 ? 1 : -1;
    const [x, y] = at(t, amp * side * 0.98);
    // Off the bend's outside, curling back.
    const a = (tall ? (side > 0 ? 0 : Math.PI) : side * Math.PI * 0.5) + (rand() - 0.5) * 0.5;
    const r = across * (0.22 + 0.06 * rand());
    out += tendril(x, y, a, r, side * (tall ? 1 : -1), rand() * 0.7, rand);
    // A leaf on the stem past the bend, and a bezant in the hollow behind it.
    const [lx, ly] = at(t + lambda * 0.22, amp * side * 0.55);
    out += ivy(lx, ly, dirAlong + side * 0.9, across * 0.2, "fill:var(--gold)");
    const [hx, hy] = at(t, -side * across * 0.3);
    if (Math.abs(-side * across * 0.3) < across / 2 - 2) out += bezant(hx, hy, across * 0.045, dirAlong - (side * Math.PI) / 2);
  }
  return out;
}

/**
 * Sprays of rinceaux off a bar border's head and foot into the margin (`band`: x, y, width, height):
 * a short run of the stem at each end, the margin between left as vellum, as the text pages of a Book
 * of Hours have them between the full borders of its openings.
 */
export function sprays(band: Rect, seed: number): string {
  const [x, y, w, h] = band;
  const run = Math.min(h * 0.2, w * 3.4);
  return rinceaux([x, y, w, run], seed) + rinceaux([x, y + h - run, w, run], seed + 1);
}

/**
 * A bar border's bar: a gold rod `w` wide from (x, y) down `h`, its middle run in blue and rose,
 * as a border's spine along the text.
 */
export function bar(x: number, y: number, w: number, h: number): string {
  const third = h / 3;
  return (
    `<rect x="${f(x)}" y="${f(y)}" width="${f(w)}" height="${f(h)}" style="fill:var(--gold)" stroke="${INK}" stroke-width="0.3"/>` +
    `<rect x="${f(x + w * 0.22)}" y="${f(y + third)}" width="${f(w * 0.56)}" height="${f(third / 2)}" fill="${BLUE}"/>` +
    `<rect x="${f(x + w * 0.22)}" y="${f(y + third * 1.5)}" width="${f(w * 0.56)}" height="${f(third / 2)}" fill="${ROSE}"/>` +
    `<line x1="${f(x + w / 2)}" y1="${f(y + third + 2)}" x2="${f(x + w / 2)}" y2="${f(y + 2 * third - 2)}" stroke="#fff" stroke-width="0.4" stroke-dasharray="1.2 1.6"/>`
  );
}

/**
 * A painted initial `size` square: the letter in `colour` heightened in white on burnished gold, a
 * coloured leaf in each corner and white tracery round the gold's edge, in `family`.
 */
export function painted(letter: string, size: number, colour: string, family: string, seed: number): string {
  const rand = random(seed);
  const s = size;
  const other = colour === BLUE ? ROSE : BLUE;
  let leaves = "";
  for (const [cx, cy, a] of [
    [0.13, 0.13, Math.PI / 4],
    [0.87, 0.13, (3 * Math.PI) / 4],
    [0.13, 0.87, -Math.PI / 4],
    [0.87, 0.87, (-3 * Math.PI) / 4],
  ] as const) {
    leaves += ivy(cx * s, cy * s, a + (rand() - 0.5) * 0.3, s * 0.15, `fill:${rand() < 0.5 ? other : colour}`);
  }
  return (
    `<svg class="h-init" aria-hidden="true" width="${f(s)}" height="${f(s)}" viewBox="0 0 ${f(s)} ${f(s)}">` +
    `<rect x="0.5" y="0.5" width="${f(s - 1)}" height="${f(s - 1)}" style="fill:var(--gold)" stroke="${INK}" stroke-width="0.5"/>` +
    `<rect x="${f(s * 0.05)}" y="${f(s * 0.05)}" width="${f(s * 0.9)}" height="${f(s * 0.9)}" fill="none" stroke="${INK}" stroke-width="0.3"/>` +
    leaves +
    `<text x="${f(s / 2)}" y="${f(s * 0.78)}" text-anchor="middle" font-family="${family}" font-size="${f(s * 0.86)}" fill="${colour}" stroke="${INK}" stroke-width="${f(s * 0.008)}">${letter}</text>` +
    `<text x="${f(s / 2)}" y="${f(s * 0.78)}" text-anchor="middle" font-family="${family}" font-size="${f(s * 0.86)}" fill="none" stroke="#fff" stroke-width="${f(s * 0.006)}" stroke-dasharray="${f(s * 0.02)} ${f(s * 0.03)}" opacity="0.85">${letter}</text>` +
    `</svg>`
  );
}

/** The CSS for the decoration in text: champ initials, the line fillers, rubrics. */
export function ornamentCss(lead: number): string {
  return `
.h-ch { display: inline-block; width: 1.18em; height: ${f(lead * 0.92)}px; line-height: ${f(lead * 0.98)}px; text-align: center; margin-right: 0.12em;
  color: var(--gold); text-indent: 0; vertical-align: top;
  background: radial-gradient(circle at 22% 24%, #fff 0 0.5px, transparent 0.9px) 0 0 / 4px 4px, linear-gradient(135deg, ${BLUE} 0 50%, ${ROSE} 50% 100%); }
.h-ch.h-r { background: radial-gradient(circle at 22% 24%, #fff 0 0.5px, transparent 0.9px) 0 0 / 4px 4px, linear-gradient(135deg, ${ROSE} 0 50%, ${BLUE} 50% 100%); }
.h-t { background: #fff; }
.h-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.h-f::after { content: ""; float: left; width: 100%; margin-right: -100%; height: ${f(lead * 0.38)}px; margin-top: ${f(lead * 0.3)}px;
  background: radial-gradient(circle, var(--gold) 0 1.1px, transparent 1.4px) 2px 0 / 18px 100% repeat-x,
    repeating-linear-gradient(90deg, ${BLUE} 0 15px, var(--gold) 15px 18px, ${ROSE} 18px 33px, var(--gold) 33px 36px); }
.h-rub { color: ${VERMILION}; }
.h-vr { color: ${VERMILION}; display: inline-block; position: relative; margin-right: 0.2em; }
.h-vr::after { content: ""; position: absolute; left: 10%; right: 5%; top: 58%; height: 0.07em; background: ${VERMILION}; transform: rotate(-38deg); }
`;
}
