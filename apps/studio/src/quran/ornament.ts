/**
 * The mushaf's ornament, drawn here as SVG (our own drawing, in the manner of the common printed
 * mushaf's illumination: a floral band round every page's text, sura headers in a cartouche, the
 * page number in a small rosette, hizb marks in the margin, and the large surround of the two opening
 * pages). Each is made once per page size and used as a CSS background, so a page's HTML carries only
 * its text.
 */

/** The palette: gold, the band's cream ground, teal and red flowers, the opening pages' blue. */
export const ORN = {
  gold: "#b8913f",
  goldDark: "#7d5f22",
  goldLight: "#e0c27a",
  ground: "#f1e5c0",
  teal: "#2f7782",
  red: "#b0473b",
  green: "#4d7a3f",
  blue: "#2c4f93",
  blueDark: "#1d3870",
  cream: "#fbf4df",
};

const f = (n: number) => (Math.round(n * 100) / 100).toString();

/** An SVG document as a CSS `url()`. */
export function svgUrl(svg: string): string {
  return `url("data:image/svg+xml,${encodeURIComponent(svg).replace(/'/g, "%27")}")`;
}

const svg = (w: number, h: number, body: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${f(w)}" height="${f(h)}" viewBox="0 0 ${f(w)} ${f(h)}">${body}</svg>`;

/** A rosette of `n` round petals at x, y. */
function rosette(x: number, y: number, r: number, petal: string, heart: string, n = 6): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2;
    s += `<circle cx="${f(x + Math.cos(a) * r * 0.55)}" cy="${f(y + Math.sin(a) * r * 0.55)}" r="${f(r * 0.42)}" fill="${petal}"/>`;
  }
  return `${s}<circle cx="${f(x)}" cy="${f(y)}" r="${f(r * 0.3)}" fill="${heart}"/>`;
}

/** A leaf: an almond `l` long at x, y, pointing at angle `a` (radians). */
function leaf(x: number, y: number, l: number, a: number, fill: string): string {
  const [c, s] = [Math.cos(a), Math.sin(a)];
  const [tx, ty] = [x + c * l, y + s * l];
  const [nx, ny] = [-s * l * 0.32, c * l * 0.32];
  const [mx, my] = [x + (c * l) / 2, y + (s * l) / 2];
  return `<path d="M${f(x)} ${f(y)}Q${f(mx + nx)} ${f(my + ny)} ${f(tx)} ${f(ty)}Q${f(mx - nx)} ${f(my - ny)} ${f(x)} ${f(y)}Z" fill="${fill}"/>`;
}

/**
 * The band's repeat, `b` thick: a vine running along it, rosettes alternately teal and red where it
 * crosses the middle, a pair of leaves between. `vertical` lays it down the band's length.
 */
function bandTile(id: string, b: number, vertical: boolean): string {
  const L = 2 * b;
  // Drawn along x; turned for a vertical band.
  const p = (x: number, y: number) => (vertical ? [y, x] : [x, y]) as [number, number];
  const P = (x: number, y: number) => p(x, y).map(f).join(" ");
  const [w, h] = vertical ? [b, L] : [L, b];
  const m = b / 2;
  let s = `<rect width="${f(w)}" height="${f(h)}" fill="${ORN.ground}"/>`;
  s += `<path d="M${P(0, m)}C${P(b * 0.5, b * 0.08)} ${P(b * 0.5, b * 0.92)} ${P(b, m)}S${P(b * 1.5, b * 0.08)} ${P(L, m)}" fill="none" stroke="${ORN.goldDark}" stroke-width="${f(b * 0.05)}"/>`;
  const [ax, ay] = p(m, m);
  const [bx, by] = p(b + m, m);
  s += rosette(ax, ay, b * 0.36, ORN.teal, ORN.goldLight);
  s += rosette(bx, by, b * 0.36, ORN.red, ORN.goldLight);
  const [l1x, l1y] = p(b, m);
  s += leaf(l1x, l1y, b * 0.3, vertical ? 0 : -Math.PI / 2 - 0.5, ORN.green) + leaf(l1x, l1y, b * 0.3, vertical ? Math.PI : Math.PI / 2 - 0.5, ORN.green);
  return `<pattern id="${id}" width="${f(w)}" height="${f(h)}" patternUnits="userSpaceOnUse">${s}</pattern>`;
}

/**
 * The frame round an ordinary page's text, `w` × `h`: a fine outer rule, the floral band `b` thick
 * (rosettes at its corners), and a gold and a fine rule inside it.
 */
export function pageFrame(w: number, h: number, b: number): string {
  const o = 1.5;
  const defs = `<defs>${bandTile("h", b, false)}${bandTile("v", b, true)}</defs>`;
  let s = defs;
  s += `<rect x="0.6" y="0.6" width="${f(w - 1.2)}" height="${f(h - 1.2)}" fill="none" stroke="${ORN.goldDark}" stroke-width="1.2"/>`;
  s += `<rect x="${f(o)}" y="${f(o)}" width="${f(w - 2 * o)}" height="${f(b)}" fill="url(#h)"/>`;
  s += `<rect x="${f(o)}" y="${f(h - o - b)}" width="${f(w - 2 * o)}" height="${f(b)}" fill="url(#h)"/>`;
  s += `<rect x="${f(o)}" y="${f(o + b)}" width="${f(b)}" height="${f(h - 2 * o - 2 * b)}" fill="url(#v)"/>`;
  s += `<rect x="${f(w - o - b)}" y="${f(o + b)}" width="${f(b)}" height="${f(h - 2 * o - 2 * b)}" fill="url(#v)"/>`;
  for (const [x, y] of [
    [o, o],
    [w - o - b, o],
    [o, h - o - b],
    [w - o - b, h - o - b],
  ] as const) {
    s += `<rect x="${f(x)}" y="${f(y)}" width="${f(b)}" height="${f(b)}" fill="${ORN.gold}"/>`;
    s += rosette(x + b / 2, y + b / 2, b * 0.42, ORN.red, ORN.goldLight, 8);
  }
  const i = o + b;
  s += `<rect x="${f(i)}" y="${f(i)}" width="${f(w - 2 * i)}" height="${f(h - 2 * i)}" fill="none" stroke="${ORN.goldDark}" stroke-width="0.6"/>`;
  s += `<rect x="${f(i + 2.2)}" y="${f(i + 2.2)}" width="${f(w - 2 * i - 4.4)}" height="${f(h - 2 * i - 4.4)}" fill="none" stroke="${ORN.gold}" stroke-width="1.4"/>`;
  s += `<rect x="${f(i + 4.6)}" y="${f(i + 4.6)}" width="${f(w - 2 * i - 9.2)}" height="${f(h - 2 * i - 9.2)}" fill="none" stroke="${ORN.goldDark}" stroke-width="0.5"/>`;
  return svg(w, h, s);
}

/** A lens-ended cartouche from x0 to x1, `hh` high about `cy`: pointed ends swelling into a flat top and foot. */
function cartouchePath(x0: number, x1: number, cy: number, hh: number): string {
  const e = hh * 1.1;
  const t = cy - hh / 2;
  const b = cy + hh / 2;
  return (
    `M${f(x0)} ${f(cy)}C${f(x0 + e * 0.35)} ${f(cy - hh * 0.1)} ${f(x0 + e * 0.45)} ${f(t)} ${f(x0 + e)} ${f(t)}` +
    `L${f(x1 - e)} ${f(t)}C${f(x1 - e * 0.45)} ${f(t)} ${f(x1 - e * 0.35)} ${f(cy - hh * 0.1)} ${f(x1)} ${f(cy)}` +
    `C${f(x1 - e * 0.35)} ${f(cy + hh * 0.1)} ${f(x1 - e * 0.45)} ${f(b)} ${f(x1 - e)} ${f(b)}` +
    `L${f(x0 + e)} ${f(b)}C${f(x0 + e * 0.45)} ${f(b)} ${f(x0 + e * 0.35)} ${f(cy + hh * 0.1)} ${f(x0)} ${f(cy)}Z`
  );
}

/**
 * A sura's header, `w` × `h`: a gold-ruled panel of the floral band, a cream cartouche in its middle
 * for the sura's name (set over it as text), and a rosette at either end.
 */
export function suraHeader(w: number, h: number): string {
  const b = h * 0.5;
  let s = `<defs>${bandTile("sh", b, false)}</defs>`;
  s += `<rect x="0.5" y="0.5" width="${f(w - 1)}" height="${f(h - 1)}" fill="${ORN.ground}" stroke="${ORN.goldDark}" stroke-width="1"/>`;
  s += `<rect x="2.5" y="${f((h - b) / 2)}" width="${f(w - 5)}" height="${f(b)}" fill="url(#sh)"/>`;
  s += `<rect x="2.5" y="2.5" width="${f(w - 5)}" height="${f(h - 5)}" fill="none" stroke="${ORN.gold}" stroke-width="1.2"/>`;
  const cx = w / 2;
  const half = w * 0.25;
  s += `<path d="${cartouchePath(cx - half - 6, cx + half + 6, h / 2, h * 0.84)}" fill="${ORN.gold}"/>`;
  s += `<path d="${cartouchePath(cx - half, cx + half, h / 2, h * 0.66)}" fill="${ORN.cream}" stroke="${ORN.goldDark}" stroke-width="0.8"/>`;
  for (const x of [h * 0.55, w - h * 0.55]) {
    s += `<circle cx="${f(x)}" cy="${f(h / 2)}" r="${f(h * 0.36)}" fill="${ORN.gold}"/>`;
    s += rosette(x, h / 2, h * 0.3, ORN.blue, ORN.goldLight, 8);
  }
  return svg(w, h, s);
}

/** The page number's rosette, `w` × `h`: a gold-ruled oval with a leaf to either side. */
export function folio(w: number, h: number): string {
  const cx = w / 2;
  const cy = h / 2;
  let s = leaf(cx - h * 0.62, cy, -h * 0.7, 0, ORN.green) + leaf(cx + h * 0.62, cy, h * 0.7, 0, ORN.green);
  s += `<ellipse cx="${f(cx)}" cy="${f(cy)}" rx="${f(h * 0.78)}" ry="${f(h * 0.46)}" fill="${ORN.cream}" stroke="${ORN.gold}" stroke-width="1.4"/>`;
  s += `<ellipse cx="${f(cx)}" cy="${f(cy)}" rx="${f(h * 0.7)}" ry="${f(h * 0.38)}" fill="none" stroke="${ORN.goldDark}" stroke-width="0.5"/>`;
  return svg(w, h, s);
}

/** A margin mark (hizb, juz' or sajda), `w` × `h`: an almond medallion in gold with finials. */
export function marginMark(w: number, h: number): string {
  const cx = w / 2;
  const t = h * 0.14;
  const b = h * 0.86;
  const r = w * 0.48;
  const body = `M${f(cx)} ${f(t)}C${f(cx + r)} ${f(t + h * 0.12)} ${f(cx + r)} ${f(b - h * 0.12)} ${f(cx)} ${f(b)}C${f(cx - r)} ${f(b - h * 0.12)} ${f(cx - r)} ${f(t + h * 0.12)} ${f(cx)} ${f(t)}Z`;
  let s = `<path d="${body}" fill="${ORN.cream}" stroke="${ORN.gold}" stroke-width="1.6"/>`;
  s += leaf(cx, t, -h * 0.13, Math.PI / 2, ORN.gold) + leaf(cx, b, h * 0.13, Math.PI / 2, ORN.gold);
  s += `<circle cx="${f(cx)}" cy="${f(t * 0.45)}" r="${f(w * 0.07)}" fill="${ORN.red}"/><circle cx="${f(cx)}" cy="${f(h - t * 0.45)}" r="${f(w * 0.07)}" fill="${ORN.red}"/>`;
  return svg(w, h, s);
}

/** The opening pages' floral ground: blue, with gold scrolls and small flowers. */
function blueTile(id: string, k: number): string {
  const t = 14 * k;
  let s = `<rect width="${f(t)}" height="${f(t)}" fill="${ORN.blue}"/>`;
  s += `<path d="M0 ${f(t * 0.5)}C${f(t * 0.25)} ${f(t * 0.1)} ${f(t * 0.25)} ${f(t * 0.9)} ${f(t * 0.5)} ${f(t * 0.5)}S${f(t * 0.75)} ${f(t * 0.1)} ${f(t)} ${f(t * 0.5)}" fill="none" stroke="${ORN.goldLight}" stroke-width="${f(0.6 * k)}"/>`;
  s += `<path d="M${f(t * 0.5)} 0C${f(t * 0.1)} ${f(t * 0.25)} ${f(t * 0.9)} ${f(t * 0.25)} ${f(t * 0.5)} ${f(t * 0.5)}S${f(t * 0.1)} ${f(t * 0.75)} ${f(t * 0.5)} ${f(t)}" fill="none" stroke="${ORN.goldLight}" stroke-width="${f(0.45 * k)}" opacity="0.8"/>`;
  s += rosette(t * 0.25, t * 0.25, 2.6 * k, "#d9524a", "#f3d36b", 5);
  s += rosette(t * 0.75, t * 0.75, 2.6 * k, "#f4f0e6", "#d9524a", 5);
  s += rosette(t * 0.75, t * 0.25, 1.8 * k, "#e9a33b", "#fff4d6", 5);
  s += rosette(t * 0.25, t * 0.75, 1.8 * k, "#79b8d6", "#fff4d6", 5);
  return `<pattern id="${id}" width="${f(t)}" height="${f(t)}" patternUnits="userSpaceOnUse">${s}</pattern>`;
}

/** Gold ground with a fine darker scroll, for the opening pages' outer field and panels. */
function goldTile(id: string, k: number): string {
  const t = 10 * k;
  const s =
    `<rect width="${f(t)}" height="${f(t)}" fill="#c9a650"/>` +
    `<path d="M0 ${f(t / 2)}Q${f(t / 4)} 0 ${f(t / 2)} ${f(t / 2)}T${f(t)} ${f(t / 2)}" fill="none" stroke="#a9843a" stroke-width="${f(0.5 * k)}"/>` +
    `<circle cx="${f(t / 2)}" cy="${f(t / 2)}" r="${f(0.7 * k)}" fill="#e6cd85"/>`;
  return `<pattern id="${id}" width="${f(t)}" height="${f(t)}" patternUnits="userSpaceOnUse">${s}</pattern>`;
}

/** Where the opening pages' text panel and its title cartouche sit, as fractions of the page. */
export interface Opening {
  /** The decorated block. */
  x: number;
  y: number;
  w: number;
  h: number;
  /** The text panel inside it. */
  px: number;
  py: number;
  pw: number;
  ph: number;
  /** The top cartouche's middle (its title's place). */
  tx: number;
  ty: number;
}

/**
 * The surround of the two opening pages, `w` × `h` (the decorated block of `o`, in page pixels): a
 * gold field; a panel at its head and foot, each a blue-ruled band round a gold ground with a cream
 * cartouche in its middle and a blue lobe either side; and between them a deep floral band round
 * the cream text panel, framed in gold.
 */
export function openingFrame(o: Opening, k: number): string {
  const { w, h } = o;
  let s = `<defs>${blueTile("bl", k)}${goldTile("gd", k)}</defs>`;
  s += `<rect width="${f(w)}" height="${f(h)}" fill="url(#gd)"/>`;
  s += `<rect x="1" y="1" width="${f(w - 2)}" height="${f(h - 2)}" fill="none" stroke="${ORN.goldDark}" stroke-width="2"/>`;
  const m = 7 * k;
  const ph = (o.py - o.y) * 0.78;
  // Head and foot panels.
  for (const top of [true, false]) {
    const y0 = top ? m : h - m - ph;
    s += `<rect x="${f(m)}" y="${f(y0)}" width="${f(w - 2 * m)}" height="${f(ph)}" fill="url(#bl)"/>`;
    s += `<rect x="${f(m + 4 * k)}" y="${f(y0 + 4 * k)}" width="${f(w - 2 * m - 8 * k)}" height="${f(ph - 8 * k)}" fill="url(#gd)" stroke="${ORN.cream}" stroke-width="${f(1.2 * k)}"/>`;
    const cy = y0 + ph / 2;
    const cw = (w - 2 * m) * 0.3;
    s += `<path d="${cartouchePath(w / 2 - cw - 6 * k, w / 2 + cw + 6 * k, cy, ph * 0.62)}" fill="${ORN.cream}"/>`;
    s += `<path d="${cartouchePath(w / 2 - cw, w / 2 + cw, cy, ph * 0.5)}" fill="#efe2b6" stroke="${ORN.goldDark}" stroke-width="${f(0.8 * k)}"/>`;
    for (const side of [-1, 1]) {
      const lx = w / 2 + side * (cw + (w / 2 - cw - m) * 0.52);
      const lw = (w / 2 - cw - m) * 0.36;
      s += `<path d="${cartouchePath(lx - lw, lx + lw, cy, ph * 0.56)}" fill="url(#bl)" stroke="${ORN.cream}" stroke-width="${f(1.4 * k)}"/>`;
      s += rosette(lx, cy, ph * 0.13, ORN.cream, "#d9524a", 8);
    }
  }
  // The floral band round the text panel.
  const by = m + ph + 5 * k;
  s += `<rect x="${f(m)}" y="${f(by)}" width="${f(w - 2 * m)}" height="${f(h - 2 * by)}" fill="url(#bl)" stroke="${ORN.cream}" stroke-width="${f(1.2 * k)}"/>`;
  const [px, py, pw, phh] = [o.px - o.x, o.py - o.y, o.pw, o.ph];
  s += `<rect x="${f(px - 6 * k)}" y="${f(py - 6 * k)}" width="${f(pw + 12 * k)}" height="${f(phh + 12 * k)}" fill="url(#gd)" stroke="${ORN.goldDark}" stroke-width="${f(0.8 * k)}"/>`;
  s += `<rect x="${f(px)}" y="${f(py)}" width="${f(pw)}" height="${f(phh)}" fill="${ORN.cream}" stroke="${ORN.goldDark}" stroke-width="${f(1.2 * k)}"/>`;
  s += `<rect x="${f(px + 2.5 * k)}" y="${f(py + 2.5 * k)}" width="${f(pw - 5 * k)}" height="${f(phh - 5 * k)}" fill="none" stroke="${ORN.gold}" stroke-width="${f(0.6 * k)}"/>`;
  return svg(w, h, s);
}

/** The title page's small cartouche, `w` × `h`. */
export function titleCartouche(w: number, h: number): string {
  let s = `<defs>${blueTile("tb", 0.8)}</defs>`;
  s += `<path d="${cartouchePath(2, w - 2, h / 2, h - 4)}" fill="url(#tb)" stroke="${ORN.goldDark}" stroke-width="1.2"/>`;
  s += `<path d="${cartouchePath(w * 0.12, w * 0.88, h / 2, h * 0.62)}" fill="${ORN.cream}" stroke="${ORN.gold}" stroke-width="1.2"/>`;
  return svg(w, h, s);
}
