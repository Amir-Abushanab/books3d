/**
 * The Analects as a woodblock-printed, thread-bound book: each leaf one printed sheet folded at the
 * fore-edge, so a leaf's two pages are the two halves of one block, the front (the a-side, on the
 * left of its spread, the book read right to left) its right half and the back (the b-side) its left.
 * Each half has nine ruled columns (界欄) of seventeen characters in a printed frame (邊框), single at
 * head and foot and double at the spine side (左右雙邊); at the fold, the fore-edge, the frame's
 * centre strip (版心) is cut down its middle, each page carrying half of it: its fishtail (魚尾) and,
 * under it, the title and the book's part (卷), and lower down the leaf's number in that part.
 *
 * The text is set as such editions of the plain text (白文) set it: the 20 books (篇) two to a part,
 * ten parts, each starting on a new leaf with its title column («論語卷第一»), each book with its
 * heading indented two characters («學而第一»), each chapter (章) from the top of a new column,
 * without punctuation. Columns read right to left, top to bottom (`writing-mode: vertical-rl`).
 */

import { bare, type Pian } from "./data.ts";

/** The font the text is set in: Noto Serif TC, its Ming (宋體) letterforms the woodblock's own. */
export const FAMILY = "Noto Serif TC Analects";
/** Columns on a page and characters to a column (半葉九行行十七字). */
export const COLUMNS = 9;
export const CHARS = 17;
/** Books (篇) to a part (卷). */
const PER_PART = 2;

const NUMERALS = "〇一二三四五六七八九";
/** A number in Chinese numerals, as a leaf is numbered (1 一, 10 十, 12 十二, 20 二十, 21 二十一). */
export function numeral(n: number): string {
  if (n < 10) return NUMERALS[n] ?? "";
  const tens = Math.floor(n / 10);
  const ones = n % 10;
  return `${tens > 1 ? (NUMERALS[tens] ?? "") : ""}十${ones ? (NUMERALS[ones] ?? "") : ""}`;
}

/** A column's worth of a page: a part's title, a book's heading, or (part of) a chapter. */
type Run = { kind: "part" | "book"; text: string } | { kind: "text"; text: string; book: number; chapter: number };

/** A page: which half of its leaf it is, its part and its leaf's number in the part, and its runs. */
export interface Page {
  /** The a-side (the leaf's front, on the left, the fold at its left) or the b-side. */
  side: "a" | "b";
  part: number;
  leaf: number;
  runs: Run[];
}

/** The book laid out in pages of `COLUMNS` columns of `CHARS` characters. */
export function layOut(pians: Pian[]): Page[] {
  const pages: Page[] = [];
  let page: Page | undefined;
  let used = 0;
  let part = 0;
  let leaf = 0;
  const next = () => {
    const side = page?.side === "a" ? "b" : "a";
    if (side === "a") leaf++;
    page = { side, part, leaf, runs: [] };
    pages.push(page);
    used = 0;
  };
  /** Takes `cols` columns, on a new page if this one is full. */
  const room = () => {
    if (!page || used === COLUMNS) next();
  };
  const heading = (kind: "part" | "book", text: string) => {
    room();
    page?.runs.push({ kind, text });
    used++;
  };
  pians.forEach((p, b) => {
    if (b % PER_PART === 0) {
      // A part starts on a new leaf, its front: a part ending on a front leaves its back blank.
      if (page?.side === "a") next();
      page = undefined;
      part++;
      leaf = 0;
      heading("part", `論語卷第${numeral(part)}`);
    }
    heading("book", p.title);
    p.chapters.forEach((c, i) => {
      let text = bare(c);
      while (text) {
        room();
        const cols = Math.min(COLUMNS - used, Math.ceil(text.length / CHARS));
        page?.runs.push({ kind: "text", text: text.slice(0, cols * CHARS), book: b, chapter: i });
        text = text.slice(cols * CHARS);
        used += cols;
      }
    });
  });
  // The last leaf whole.
  if (page?.side === "a") next();
  return pages;
}

/** The page's measures for a page `w` wide and `aspect` across over its height. */
export interface Geometry {
  w: number;
  h: number;
  /** The frame's top and height, its width from the fold to the spine-side border. */
  top: number;
  fh: number;
  fw: number;
  /** A column's width, the character pitch down a column, the type's size. */
  cw: number;
  pitch: number;
  size: number;
  /** Half the centre strip's width (what a page carries of it). */
  half: number;
  /** The spine-side border's double rule: its inset from the frame's outer line. */
  inset: number;
}

export function geometry(w: number, aspect: number): Geometry {
  const h = w / aspect;
  // A wide head margin (天頭), a narrower foot (地腳), and room at the spine for the sewing.
  const top = h * 0.155;
  const fh = h * 0.76;
  const fw = w * 0.835;
  const inset = w * 0.011;
  const cw = (fw - inset) / (COLUMNS + 0.62);
  const pitch = (fh - h * 0.022) / CHARS;
  const size = Math.min(pitch * 0.9, cw * 0.78);
  return { w, h, top, fh, fw, cw, pitch, size, half: cw * 0.62, inset };
}

const px = (n: number) => `${Math.round(n * 100) / 100}px`;
const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] ?? c);

/** An SVG as a CSS `url()`. */
const svgUrl = (svg: string) => `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;

/**
 * The printed frame of an a-side page (the b-side's is its mirror): the fold at x 0. Its outer lines
 * are heavier, as a woodblock's border prints; the column rules fine.
 */
function frame(g: Geometry): string {
  const { w, h, top, fh, fw, cw, half, inset } = g;
  const heavy = w * 0.0052;
  const fine = w * 0.0017;
  const bottom = top + fh;
  const lines: string[] = [];
  const line = (x1: number, y1: number, x2: number, y2: number, sw: number) =>
    lines.push(`<line x1="${x1.toFixed(2)}" y1="${y1.toFixed(2)}" x2="${x2.toFixed(2)}" y2="${y2.toFixed(2)}" stroke-width="${sw.toFixed(2)}"/>`);
  // Head and foot, across to the fold; the spine side's double rule.
  line(-1, top, fw, top, heavy);
  line(-1, bottom, fw, bottom, heavy);
  line(fw, top - heavy / 2, fw, bottom + heavy / 2, heavy);
  line(fw - inset, top, fw - inset, bottom, fine);
  // The column rules, and the rule between the text and the centre strip.
  for (let i = 0; i <= COLUMNS - 1; i++) line(half + i * cw, top, half + i * cw, bottom, fine);
  // The fishtail: the strip's black band with a notch cut up into its foot, centred on the fold.
  const fy = top + fh * 0.2;
  const fhh = cw * 0.8;
  const fish = `<path d="M${-half} ${fy}H${half}V${fy + fhh}L0 ${fy + fhh * 0.36}L${-half} ${fy + fhh}Z" fill="#000" stroke="none"/>`;
  // A rule over it across the strip, as the strip's head is ruled off.
  line(-half, fy - cw * 0.08, half, fy - cw * 0.08, fine);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><g stroke="#000" stroke-linecap="square">${lines.join("")}</g>${fish}</svg>`;
}

/** The b-side's frame: the a-side's mirrored, the fold at the right. */
const mirrored = (svg: string, w: number) => svg.replace(/^(<svg[^>]*>)([\s\S]*)<\/svg>$/, `$1<g transform="translate(${w} 0) scale(-1 1)">$2</g></svg>`);

/** The stylesheet every page shares. */
export function styleOf(g: Geometry): string {
  const { w, h, top, fh, cw, pitch, size, half } = g;
  const a = frame(g);
  const vs = size * 0.52;
  return `
.b3-page { background: #fff; }
.b3-page .b3-head, .b3-page .b3-folio { display: none; }
.b3-page .b3-body, .b3-rtl.b3-recto .b3-body, .b3-rtl.b3-verso .b3-body { top: 0; left: 0; width: ${w}px; height: ${h}px; text-align: start; -webkit-hyphens: manual; hyphens: manual; }
.z { position: absolute; inset: 0; font-family: "${FAMILY}"; color: #111; }
.z-bg { position: absolute; inset: 0; background: ${svgUrl(a)} no-repeat; }
.z-b .z-bg { background-image: ${svgUrl(mirrored(a, w))}; }
.z-t { position: absolute; top: ${px(top + (pitch - size) * 0.5 + h * 0.011)}; height: ${px(pitch * (CHARS + 0.45))}; width: ${px(COLUMNS * cw)}; writing-mode: vertical-rl; font-size: ${px(size)}; line-height: ${px(cw)}; letter-spacing: ${px(pitch - size)}; white-space: normal; word-break: break-all; line-break: anywhere; }
.z-a .z-t { left: ${px(half)}; }
.z-b .z-t { right: ${px(half)}; }
.z-t p { margin: 0; text-indent: 0; }
.z-t p.z-h { text-indent: ${px(2 * pitch)}; }
.z-v { position: absolute; top: ${px(top + fh * 0.2 + cw * 0.95)}; width: ${px(2 * half)}; height: ${px(fh * 0.74)}; writing-mode: vertical-rl; font-size: ${px(vs)}; line-height: ${px(2 * half)}; letter-spacing: ${px(vs * 0.12)}; }
.z-a .z-v { left: ${px(-half)}; }
.z-b .z-v { right: ${px(-half)}; }
.z-v b { font-weight: inherit; position: absolute; top: ${px(fh * 0.44)}; left: 0; right: 0; }
`;
}

/** A page's HTML. */
export function pageHtml(p: Page): string {
  const runs = p.runs.map((r) => (r.kind === "text" ? `<p>${esc(r.text)}</p>` : `<p class="z-h">${esc(r.text)}</p>`)).join("");
  return `<div class="z z-${p.side}"><div class="z-bg"></div><div class="z-t" lang="zh-Hant">${runs}</div><div class="z-v" aria-hidden="true">論語卷${numeral(p.part)}<b>${numeral(p.leaf)}</b></div></div>`;
}

export interface AnalectsBook {
  pages: string[];
  style: string;
}

/** The whole book's pages and stylesheet for a page `w` wide of `aspect`. */
export function buildBook(pians: Pian[], w: number, aspect: number): AnalectsBook {
  const g = geometry(w, aspect);
  return { pages: layOut(pians).map(pageHtml), style: styleOf(g) };
}
