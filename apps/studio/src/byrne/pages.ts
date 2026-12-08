/**
 * Byrne's Euclid's pages as HTML: each transcribed page of the 1847 printing (`book1.ts`) set as it is
 * printed, on the side of the spread it prints on, with its running head and folio, its plates where
 * the page has them (running into the margin as Byrne's do), its text in Caslon with the coloured
 * shapes inline, and the enunciations opening with an ornamented initial. Before Book I come the
 * half-title and the title page (its figure Proposition XLVII's), and a blank faces Proposition I as
 * in print.
 */

import { INK, plateSvg, textLine } from "./render.ts";
import type { Block, Page, Plate } from "./types.ts";

/** The type's families: Libre Caslon Text (with a long s of our own) and, for page 1's heading, a fraktur. */
export const CASLON = "Byrne Caslon";
export const FRAKTUR = "Euclid Fraktur";

/** The page's measure as a share of its width, and the type's size as a share of the measure. */
const MEASURE = 0.6;
const EM = 0.0365;
/** The text block's top and foot as shares of the page's height. */
const TOP = 0.085;
const FOOT = 0.93;

export interface Geometry {
  w: number;
  h: number;
  /** The measure (px) and the inner and outer margins. */
  m: number;
  inner: number;
  outer: number;
  /** The type's size (px) at full size. */
  size: number;
}

export function geometry(w: number, aspect: number): Geometry {
  const m = w * MEASURE;
  return { w, h: w / aspect, m, inner: w * 0.14, outer: w * (1 - MEASURE - 0.14), size: m * EM };
}

const px = (n: number) => `${Math.round(n * 100) / 100}px`;
const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] ?? c);
const svgUrl = (svg: string) => `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;

/** A small random sequence, the same every time. */
function random(seed: number): () => number {
  let s = seed >>> 0;
  return () => (s = (s * 1664525 + 1013904223) >>> 0) / 4294967296;
}

/**
 * The ornamented initial: the letter in white, outlined, on a black square filled with white scrolling
 * foliage, as Byrne's woodcut initials are.
 */
function initial(letter: string): string {
  const r = random(letter.charCodeAt(0) * 97);
  const vines: string[] = [];
  for (let i = 0; i < 9; i++) {
    const x = 8 + r() * 84;
    const y = 8 + r() * 84;
    const a = r() * Math.PI * 2;
    const s = 9 + r() * 10;
    const p = (t: number, k: number) => [x + Math.cos(a + t) * s * k, y + Math.sin(a + t) * s * k].map((v) => v.toFixed(1)).join(" ");
    vines.push(`M${p(0, 1)}Q${p(1.2, 1.1)} ${p(2.2, 0.6)}T${p(3.6, 0.25)}`);
    vines.push(`M${p(0.5, 0.7)}q${(r() * 6 - 3).toFixed(1)} -4 ${(r() * 8 - 4).toFixed(1)} -7`);
  }
  const leaves = Array.from({ length: 10 }, () => {
    const x = 6 + r() * 88;
    const y = 6 + r() * 88;
    const a = r() * 360;
    return `<ellipse cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" rx="3.4" ry="1.4" transform="rotate(${a.toFixed(0)} ${x.toFixed(1)} ${y.toFixed(1)})"/>`;
  }).join("");
  return `<svg class="y-ini" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg"><rect width="100" height="100" fill="#141412"/><rect x="3" y="3" width="94" height="94" fill="none" stroke="#e9e4d0" stroke-width="1.2"/><g fill="none" stroke="#e9e4d0" stroke-width="1.6" stroke-linecap="round">${vines.join("")}</g><g fill="#e9e4d0">${leaves}</g><text x="50" y="80" text-anchor="middle" font-family="${CASLON}" font-size="86" fill="#f4f0e2" stroke="#141412" stroke-width="7" paint-order="stroke">${esc(letter)}</text></svg>`;
}

/** The head-piece over page 1: a band of white interlaced scrollwork on black. */
function headpiece(w: number, h: number): string {
  const n = Math.round(w / h / 1.1);
  const cell = w / n;
  let d = "";
  for (let i = 0; i < n; i++) {
    const x = i * cell;
    const c = (dx: number, dy: number) => `${(x + dx * cell).toFixed(1)} ${(dy * h).toFixed(1)}`;
    d += `M${c(0, 0.5)}C${c(0.25, 0.05)} ${c(0.25, 0.95)} ${c(0.5, 0.5)}S${c(0.75, 0.05)} ${c(1, 0.5)}`;
    d += `M${c(0, 0.5)}C${c(0.25, 0.95)} ${c(0.25, 0.05)} ${c(0.5, 0.5)}S${c(0.75, 0.95)} ${c(1, 0.5)}`;
    d += `M${c(0.5, 0.18)}a${(cell * 0.09).toFixed(1)} ${(cell * 0.09).toFixed(1)} 0 1 0 0.1 0M${c(0.5, 0.82)}a${(cell * 0.09).toFixed(1)} ${(cell * 0.09).toFixed(1)} 0 1 0 0.1 0`;
    d += `M${c(0.15, 0.12)}q${(cell * 0.1).toFixed(1)} ${(h * 0.12).toFixed(1)} 0 ${(h * 0.2).toFixed(1)}M${c(0.85, 0.88)}q${(-cell * 0.1).toFixed(1)} ${(-h * 0.12).toFixed(1)} 0 ${(-h * 0.2).toFixed(1)}`;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><rect width="${w}" height="${h}" fill="#141412"/><path d="${d}" fill="none" stroke="#ece7d4" stroke-width="${(h * 0.07).toFixed(2)}" stroke-linecap="round"/><rect x="1" y="1" width="${w - 2}" height="${h - 2}" fill="none" stroke="#ece7d4" stroke-width="1"/></svg>`;
}

/** A small printer's flower: a crowned knot of leaves. */
function fleuron(): string {
  return `<svg class="y-flr" viewBox="0 0 40 16" xmlns="http://www.w3.org/2000/svg"><g fill="${INK.k}"><path d="M20 2c3 3 3 7 0 10c-3-3-3-7 0-10z"/><path d="M18 9c-5-4-10-3-14 1c4 1 9 2 14-1zM22 9c5-4 10-3 14 1c-4 1-9 2-14-1z"/><circle cx="3" cy="10" r="1.6"/><circle cx="37" cy="10" r="1.6"/><path d="M14 13h12v1.4H14z"/></g></svg>`;
}

/** A plate set as a figure: floated left or right (taking only its part within the measure), or centred. */
function figure(b: Extract<Block, { k: "fig" }>, page: Page, g: Geometry, recto: boolean): string {
  const plate = page.plates[b.plate];
  if (!plate) throw new Error(`byrne: no plate ${b.plate}`);
  const u = g.m / 100;
  const { svg, box } = plateSvg(plate, u);
  let [x0, , x1] = box;
  const [, y0, , y1] = box;
  // Kept on the page: a plate past the paper's edge comes in.
  const left = recto ? g.inner : g.outer;
  const lo = (6 - left) / u;
  const hi = (g.w - 6 - left) / u;
  const shift = x0 < lo ? lo - x0 : x1 > hi ? hi - x1 : 0;
  x0 += shift;
  x1 += shift;
  const h = (y1 - y0) * u;
  const top = b.dy ? `margin-top:${(b.dy * 1.5).toFixed(2)}em;` : "";
  if (b.at === "centre") return `<div class="y-fig y-fc" style="${top}height:${px(h)}"><div style="left:${px(x0 * u)}">${svg}</div></div>`;
  if (b.at === "right") {
    const from = Math.min(Math.max(x0, 0), 96);
    return `<div class="y-fig y-fr" style="${top}width:${px((100 - from) * u)};height:${px(h)}"><div style="left:${px((x0 - from) * u)}">${svg}</div></div>`;
  }
  const to = Math.max(Math.min(x1, 100), 4);
  return `<div class="y-fig y-fl" style="${top}width:${px(to * u)};height:${px(h)}"><div style="left:${px(x0 * u)}">${svg}</div></div>`;
}

/** The enunciation: its first letter the ornamented initial, the rest of its first word in capitals, the rest italic. */
function enunciation(text: string, page: Page): string {
  const m = /^(\S)(\S*)\s?([\s\S]*)$/.exec(text);
  if (!m) return "";
  const [, first = "", word = "", rest = ""] = m;
  return `<p class="y-en">${initial(first.toUpperCase())}<span class="y-cap">${esc(word.toUpperCase())}</span> <i>${textLine(rest, page.plates)}</i></p>`;
}

function block(b: Block, page: Page, g: Geometry, recto: boolean, i: number, squeeze?: Map<number, number>): string {
  switch (b.k) {
    case "title":
      return `<div class="y-title">${b.lines.map((l) => `<p>${esc(l)}</p>`).join("")}</div>`;
    case "h":
      return `<p class="y-h">${esc(b.text)}</p>`;
    case "enun":
      return enunciation(b.text, page);
    case "p": {
      const tight = squeeze?.get(i);
      const style = [
        tight ? `font-size:${tight}em` : "",
        b.align ? `text-align:${b.align === "centre" ? "center" : b.align}` : "",
        b.indent ? `padding-left:${b.indent}em` : "",
        b.gap ? `margin-top:${(b.gap * 0.75).toFixed(2)}em` : "",
      ].filter(Boolean);
      return `<p class="y-p" data-i="${i}"${style.length ? ` style="${style.join(";")}"` : ""}>${textLine(b.text, page.plates)}</p>`;
    }
    case "fig":
      return figure(b, page, g, recto) + (b.clear ? `<div class="y-clr"></div>` : "");
    case "qed":
      return `<p class="y-qed">Q. E. D.</p>`;
    case "clear":
      return `<div class="y-clr"></div>`;
  }
}

/**
 * A transcribed page, on a recto or a verso, its type at `scale` of full size, and the lines in
 * `squeeze` (by block) set that much smaller, so a printed line keeps to one line.
 */
export function pageHtml(page: Page, g: Geometry, recto: boolean, scale = 1, squeeze?: Map<number, number>): string {
  const side = recto ? "y-r" : "y-v";
  const body = page.body.map((b, i) => block(b, page, g, recto, i, squeeze)).join("");
  // Page 1 opens the book: the head-piece and «Euclid.» in fraktur over its title.
  const first = page.folioAt === "foot" && page.body[0]?.k === "title";
  const band = first ? `<div class="y-band"></div><p class="y-euclid">Euclid.</p>` : "";
  const head = page.head ? `<div class="y-head">${esc(page.head)}</div>` : "";
  const folio = page.folio && page.folioAt !== "foot" ? `<div class="y-fol">${esc(page.folio)}</div>` : "";
  const sig = page.folio && page.folioAt === "foot" ? `<div class="y-sig">${esc(page.folio)}</div>` : "";
  return `<div class="y ${side}">${head}${folio}<div class="y-body${first ? " y-first" : ""}" style="font-size:${px(g.size * scale)}">${band}${body}</div>${sig}</div>`;
}

/** The half-title (the printed book's, before its title page). */
export function halfTitle(): string {
  return `<div class="y y-r y-tp"><div class="y-body"><div class="y-ht"><p class="y-s1">BYRNE’S EUCLID</p><hr><p class="y-s2">THE FIRST SIX BOOKS OF</p><p class="y-s3">THE ELEMENTS OF EUCLID</p><p class="y-s2">WITH COLOURED DIAGRAMS</p><p class="y-s2">AND SYMBOLS</p>${fleuron()}</div></div></div>`;
}

/** The title page, its figure Proposition XLVII's (the plate of page 48). Its imprint's place and year. */
export function titlePage(pythagoras: Page, g: Geometry): string {
  const plate = pythagoras.plates.fig;
  let fig = "";
  if (plate) {
    // The title page prints the figure with the square on the hypotenuse coloured the other way
    // about (its narrow part blue, its wide part yellow, the lower angle at C blue).
    const swap: Record<string, "y" | "b"> = { rectY: "b", rectB: "y", yL: "b" };
    const shown = { ...plate, els: plate.els.filter((e) => !e.hide).map((e) => (swap[e.id] ? { ...e, c: swap[e.id] } : e)) as Plate["els"] };
    const { svg, box } = plateSvg(shown, 1);
    const k = (g.m * 0.5) / (box[2] - box[0]);
    fig = `<div class="y-tfig">${svg.replace(/width="[^"]*" height="[^"]*"/, `width="${px((box[2] - box[0]) * k)}" height="${px((box[3] - box[1]) * k)}"`)}</div>`;
  }
  return `<div class="y y-r y-tp"><div class="y-body"><div class="y-tt"><p class="y-s2">THE FIRST SIX BOOKS OF</p><p class="y-s3">THE ELEMENTS OF EUCLID</p><p class="y-s2">IN WHICH COLOURED DIAGRAMS AND SYMBOLS</p><p class="y-s2">ARE USED INSTEAD OF LETTERS FOR THE</p><p class="y-s2">GREATER EASE OF LEARNERS</p>${fleuron()}<p class="y-s4">BY OLIVER BYRNE</p><p class="y-s5">SURVEYOR OF HER MAJESTY’S SETTLEMENTS IN THE FALKLAND ISLANDS</p><p class="y-s5">AND AUTHOR OF NUMEROUS MATHEMATICAL WORKS</p>${fig}<p class="y-s4 y-imp">LONDON</p><p class="y-s4 y-year">1847</p></div></div></div>`;
}

/** The stylesheet every page shares. */
export function styleOf(g: Geometry): string {
  const { w, h, m, inner, outer, size } = g;
  const top = h * TOP;
  const band = headpiece(Math.round(m * 0.82), Math.round(m * 0.1));
  return `
.b3-page { background: #fff; }
.b3-page .b3-head, .b3-page .b3-folio { display: none; }
.b3-page .b3-body, .b3-recto .b3-body, .b3-verso .b3-body { top: 0; left: 0; width: ${w}px; height: ${h}px; text-align: start; -webkit-hyphens: manual; hyphens: manual; }
.y { position: absolute; inset: 0; font-family: "${CASLON}"; color: ${INK.k}; font-variant-numeric: oldstyle-nums; font-kerning: normal; text-rendering: optimizeLegibility; }
.y-head, .y-fol { position: absolute; top: ${px(h * 0.045)}; font-size: ${px(size * 0.86)}; font-style: italic; letter-spacing: 0.04em; line-height: 1; }
.y-head { width: ${px(m)}; text-align: center; }
.y-r .y-head { left: ${px(inner)}; }
.y-v .y-head { left: ${px(outer)}; }
.y-r .y-fol { right: ${px(outer)}; }
.y-v .y-fol { left: ${px(outer)}; }
.y-fol { font-style: normal; }
.y-sig { position: absolute; top: ${px(h * 0.945)}; width: ${px(m)}; text-align: center; font-size: ${px(size * 0.8)}; }
.y-r .y-sig { left: ${px(inner)}; }
.y-v .y-sig { left: ${px(outer)}; }
.y-body { position: absolute; top: ${px(top)}; width: ${px(m)}; height: ${px(h * (FOOT - TOP))}; line-height: 1.62; text-align: justify; }
.y-r .y-body { left: ${px(inner)}; }
.y-v .y-body { left: ${px(outer)}; }
/* Lines as printed: the pages' own stylesheet indents every paragraph's first line, which the layout pass (without it) doesn't measure. */
.y-body p { margin: 0; text-indent: 0; }
.y-band { width: ${px(m * 0.82)}; height: ${px(m * 0.1)}; margin: 0 auto; background: ${svgUrl(band)} no-repeat; }
.y-euclid { font-family: "${FRAKTUR}"; font-size: 2.1em; text-align: center; line-height: 1.2; margin: 0.9em 0 0.45em !important; }
.y-title { text-align: center; margin: 0.5em 0 0.9em; }
.y-title p { letter-spacing: 0.03em; line-height: 1.9; }
.y-title p:first-child { font-size: 1.15em; }
.y-h { text-align: center; letter-spacing: 0.04em; margin-top: 0.35em !important; }
.y-en { margin: 0.3em 0 0.4em !important; line-height: 1.5; }
.y-ini { float: left; width: 4.2em; height: 4.2em; margin: 0.25em 0.45em 0 0; }
.y-cap { letter-spacing: 0.04em; }
.y-p { text-align: justify; }
.y-qed { text-align: right; padding-right: 2.6em; margin-top: 0.55em !important; letter-spacing: 0.05em; }
.y-clr { clear: both; }
.y-fig { position: relative; }
.y-fig > div { position: absolute; top: 0; line-height: 0; }
/* A plate keeps its size, running into the margin (the pages' own svg rule would shrink it to its float, leaving a gap below). */
.y-fig svg { max-width: none; }
.y-fl { float: left; margin: 0.2em 0.9em 0.3em 0; }
.y-fr { float: right; margin: 0.2em 0 0.3em 0.9em; }
.y-fc { margin: 0.4em 0; }
.y-tp .y-body { top: ${px(h * 0.07)}; height: ${px(h * 0.88)}; text-align: center; font-size: ${px(size)}; }
.y-ht { padding-top: ${px(h * 0.2)}; }
.y-ht hr { width: 2.2em; border: 0; border-top: 0.06em solid ${INK.k}; margin: 0.9em auto; }
.y-s1 { letter-spacing: 0.12em; font-size: 0.9em; }
.y-s2 { letter-spacing: 0.12em; font-size: 0.78em; line-height: 2.3; }
.y-s3 { letter-spacing: 0.06em; font-size: 1.45em; line-height: 1.5; }
.y-s4 { letter-spacing: 0.12em; font-size: 1.05em; line-height: 1.8; }
.y-s5 { letter-spacing: 0.06em; font-size: 0.58em; line-height: 1.9; }
.y-flr { width: 2.4em; height: 1em; margin: 0.6em auto; display: block; }
.y-tfig { margin: 1.4em auto 1.6em; line-height: 0; }
.y-imp { margin-top: 0.4em !important; }
.y-year { font-size: 0.95em; }
.y-nw { white-space: nowrap; }
`;
}

/** Book I's transcribed pages in the order they print, with the page each lies on (1: the first recto). */
export function order(pages: Page[]): { page: Page | null; html?: "half" | "title" }[] {
  const out: { page: Page | null; html?: "half" | "title" }[] = [{ page: null, html: "half" }, { page: null }, { page: null, html: "title" }];
  for (const p of pages) {
    // A page goes on its own side of the spread (odd folios on rectos), blanks filling in between.
    const roman = /^[ivxlc]+$/.test(p.folio ?? "");
    const n = p.folioAt === "foot" ? 1 : roman ? romanValue(p.folio ?? "") : Number(p.folio);
    while ((out.length + 1) % 2 !== n % 2) out.push({ page: null });
    out.push({ page: p });
  }
  if (out.length % 2) out.push({ page: null });
  return out;
}

function romanValue(s: string): number {
  const v: Record<string, number> = { i: 1, v: 5, x: 10, l: 50, c: 100 };
  let n = 0;
  for (let i = 0; i < s.length; i++) {
    const a = v[s[i] ?? ""] ?? 0;
    const b = v[s[i + 1] ?? ""] ?? 0;
    n += a < b ? -a : a;
  }
  return n;
}
