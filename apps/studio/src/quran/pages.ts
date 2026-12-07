/**
 * The mushaf's pages as HTML: 604 pages of 15 lines, each page beginning and ending at the ayah the
 * common 15-line Hafs mushaf's does (Tanzil's page list), every line justified, a sura's start taking
 * a line for its header and one for the basmala, as in print. The line breaks are our own: each
 * page's text is split into its lines as evenly as it will go (the longest line as short as it can
 * be, then the lines as near to each other as they can be), and the page's type is set as large as
 * its longest line allows, so every line is filled and justified. The text is Tanzil's, word for word:
 * only the spaces where a line breaks are left out, and the ayah numbers and the ornament are added
 * round it.
 */

import type { Place, Quran } from "./data.ts";
import { folio, marginMark, ORN, openingFrame, pageFrame, suraHeader, svgUrl, titleCartouche, type Opening } from "./ornament.ts";

/** The font the text is set in (Amiri Quran). */
export const FAMILY = "Amiri Quran";
/** The size text is measured at, in pixels. */
export const REF = 100;
/** Lines on a page. */
const ROWS = 15;

const DIGITS = "٠١٢٣٤٥٦٧٨٩";
/** A number in Arabic-Indic digits. */
const arabic = (n: number): string => String(n).replace(/\d/g, (d) => DIGITS[Number(d)] ?? d);

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] ?? c);
const px = (n: number) => `${Math.round(n * 100) / 100}px`;

/** The end of an ayah: U+06DD with the number after it, which the font draws as the numbered medallion. */
const ayahEnd = (n: number) => `۝${arabic(n)}`;

/**
 * A word as it is laid: one of the text's words with the marks that stand apart from it (a pause mark
 * after it, a sajda sign, the rub el hizb sign before it) and, at an ayah's end, its number. A line
 * breaks only between units.
 */
interface Unit {
  /** What it measures as (the text and its number, with their spaces). */
  text: string;
  html: string;
  /** The ayah it belongs to. */
  sura: number;
  aya: number;
}

/** What a page holds, top to bottom. */
type Block = { kind: "header"; sura: number } | { kind: "basmala"; text: string } | { kind: "text"; units: Unit[] };

/** A sign written apart before the word it belongs to (۞, the start of a hizb quarter). */
const BEFORE = /^۞$/;
/** Marks written apart after their word: pause marks (combining, over the space) and the sajda sign. */
const AFTER = /^[ؐ-ًؚ-ٰٟۖ-ۜ۟-ۭ]+$/u;

/** The words of an ayah's text as units, its number on the last. */
function unitsOf(text: string, sura: number, aya: number): Unit[] {
  const out: Unit[] = [];
  let before = "";
  for (const word of text.split(" ")) {
    if (!word) continue;
    const last = out.at(-1);
    if (BEFORE.test(word)) before += `${word} `;
    else if (AFTER.test(word) && last) {
      last.text += ` ${word}`;
      last.html += ` ${esc(word)}`;
    } else {
      out.push({ text: before + word, html: esc(before + word), sura, aya });
      before = "";
    }
  }
  const last = out.at(-1);
  if (last) {
    last.text += ` ${ayahEnd(aya)}`;
    last.html += ` <span class="q-e">${ayahEnd(aya)}</span>`;
  }
  return out;
}

/** Letters only (no marks): to check a basmala is the opening one, whatever marks it carries here. */
const skeleton = (s: string) => s.replace(/[^ء-غف-يٱ ]/g, "");

const before = (a: Place, b: Place) => a[0] < b[0] || (a[0] === b[0] && a[1] < b[1]);

/** The ayat of mushaf page `p` (1…604), in order. */
function ayatOn(q: Quran, p: number): Place[] {
  const from = q.pages[p - 1] as Place;
  const to: Place = q.pages[p] ?? [q.suras.length + 1, 1];
  const out: Place[] = [];
  for (let [s, a] = from; before([s, a], to);) {
    out.push([s, a]);
    if (a < (q.suras[s - 1]?.ayat ?? 0)) a++;
    else [s, a] = [s + 1, 1];
  }
  return out;
}

/** Page `p`'s blocks: headers, basmalas and runs of text. */
function blocksOf(q: Quran, p: number): Block[] {
  const blocks: Block[] = [];
  const opening = skeleton(q.text[0]?.[0] ?? "");
  for (const [s, a] of ayatOn(q, p)) {
    let text = q.text[s - 1]?.[a - 1] ?? "";
    if (a === 1 && s !== 1) {
      blocks.push({ kind: "header", sura: s });
      if (s !== 9) {
        // Every sura but the ninth opens with the basmala, which Tanzil's text gives as the start of its
        // first ayah: it is set on a line of its own, as in print, and the ayah from the line after.
        const words = text.split(" ");
        const basmala = words.slice(0, 4).join(" ");
        if (skeleton(basmala) !== opening) throw new Error(`quran: ${s}:1 doesn't open with the basmala`);
        blocks.push({ kind: "basmala", text: basmala });
        text = words.slice(4).join(" ");
      }
    }
    if (s === 1 && a === 1) blocks.push({ kind: "header", sura: 1 });
    const last = blocks.at(-1);
    const units = unitsOf(text, s, a);
    // The opening sura's first ayah, its basmala, has the first line to itself, as in print.
    if (last?.kind === "text" && !(s === 1 && a === 2)) last.units.push(...units);
    else blocks.push({ kind: "text", units });
  }
  return blocks;
}

/**
 * Splits units of widths `w` (spaces `space` wide) into `k` lines: the longest line as short as it
 * can be, then the lines as even as they can be under it. Returns each line's first unit, and the
 * longest line's width.
 */
export function breakLines(w: number[], space: number, k: number): { starts: number[]; longest: number } {
  const n = w.length;
  const lines = Math.max(1, Math.min(k, n));
  const pre = [0];
  for (const x of w) pre.push((pre.at(-1) ?? 0) + x);
  const width = (i: number, j: number) => (pre[j] ?? 0) - (pre[i] ?? 0) + (j - i - 1) * space;
  // The least longest line: the smallest width the units pack into `lines` lines at.
  const fits = (m: number) => {
    let count = 1;
    let i = 0;
    for (let j = 1; j <= n; j++) {
      if (width(i, j) > m) {
        if (j - 1 === i) return false;
        count++;
        i = j - 1;
      }
    }
    return count <= lines;
  };
  let lo = Math.max(...w);
  let hi = width(0, n);
  for (let it = 0; it < 40 && hi - lo > 0.01; it++) {
    const mid = (lo + hi) / 2;
    if (fits(mid)) hi = mid;
    else lo = mid;
  }
  const longest = hi;
  // Under it, the lines as even as they can be: the least sum of squared shortfalls, in exactly
  // `lines` lines.
  const cost: number[][] = Array.from({ length: lines + 1 }, () => Array.from({ length: n + 1 }, () => Infinity));
  const from: number[][] = Array.from({ length: lines + 1 }, () => Array.from({ length: n + 1 }, () => 0));
  (cost[0] as number[])[0] = 0;
  for (let l = 1; l <= lines; l++) {
    const row = cost[l] as number[];
    const back = from[l] as number[];
    const prev = cost[l - 1] as number[];
    for (let j = l; j <= n - (lines - l); j++) {
      for (let i = j - 1; i >= l - 1; i--) {
        const x = width(i, j);
        if (x > longest + 1e-6) break;
        const c = (prev[i] ?? Infinity) + (longest - x) ** 2;
        if (c < (row[j] ?? Infinity)) {
          row[j] = c;
          back[j] = i;
        }
      }
    }
  }
  const starts: number[] = [];
  for (let l = lines, j = n; l > 0; l--) {
    const i = from[l]?.[j] ?? 0;
    starts.unshift(i);
    j = i;
  }
  return { starts, longest };
}

/** The page's measure: its size in CSS pixels and where its parts go. */
interface Geometry {
  w: number;
  h: number;
  /** The frame: from the top, its outer and inner margins, its size, the band's thickness. */
  top: number;
  outer: number;
  inner: number;
  fw: number;
  fh: number;
  band: number;
  /** The text: inset from the frame, its line's width and the lines' pitch. */
  inset: number;
  insetY: number;
  line: number;
  pitch: number;
  /** The type's largest size (on a page of less text, its lines are spaced out instead). */
  max: number;
}

function geometry(w: number, h: number): Geometry {
  const top = h * 0.064;
  const bottom = h * 0.074;
  const outer = w * 0.074;
  const inner = w * 0.05;
  const fw = w - outer - inner;
  const fh = h - top - bottom;
  const band = w * 0.024;
  const inset = band + 1.5 + 4.6 + w * 0.016;
  const insetY = band + 1.5 + 4.6 + h * 0.008;
  const pitch = (fh - 2 * insetY) / ROWS;
  return { w, h, top, outer, inner, fw, fh, band, inset, insetY, line: fw - 2 * inset, pitch, max: pitch * 0.6 };
}

/** The opening pages' decorated block and text panel. */
function openingOf(g: Geometry): Opening {
  const x = g.w * 0.07;
  const y = g.h * 0.06;
  const w = g.w - 2 * x;
  const h = g.h * 0.86;
  const pw = w * 0.64;
  const ph = h * 0.5;
  const px0 = x + (w - pw) / 2;
  const py0 = y + (h - ph) / 2;
  return { x, y, w, h, px: px0, py: py0, pw, ph, tx: x + w / 2, ty: y + 7 * (g.w / 528) + ((py0 - y) * 0.78) / 2 };
}

/** Rows on the opening pages' text panel. */
const OPEN_ROWS = 7;

/**
 * The stylesheet every page shares (the ornament as backgrounds, made once for the page's size). The
 * ornament sits on elements of its own, never on `::before`: the text laid over the pages clears every
 * element's background, which a pseudo-element would escape.
 */
function styleOf(g: Geometry): string {
  const { w, h, top, outer, fw, fh, inset, insetY, line, pitch } = g;
  const o = openingOf(g);
  const k = w / 528;
  const head = pitch * 0.9;
  const fol = { w: w * 0.12, h: h * 0.032 };
  const mark = { w: outer * 0.62, h: outer * 1.3 };
  const ow = o.pw - 24 * k;
  return `
.b3-page { background: #fff; }
.b3-page .b3-head, .b3-page .b3-folio { display: none; }
.b3-page .b3-body, .b3-rtl.b3-recto .b3-body, .b3-rtl.b3-verso .b3-body { top: 0; left: 0; width: ${w}px; height: ${h}px; text-align: start; -webkit-hyphens: manual; hyphens: manual; }
.q { position: absolute; inset: 0; font-family: "${FAMILY}"; }
.q-run { position: absolute; top: ${px(top * 0.22)}; width: ${px(fw)}; display: flex; justify-content: space-between; padding: 0 ${px(g.band * 1.5)}; box-sizing: border-box; font-size: ${px(w * 0.026)}; line-height: ${px(top * 0.6)}; color: ${ORN.goldDark}; }
.q-frame { position: absolute; top: ${px(top)}; width: ${px(fw)}; height: ${px(fh)}; background: ${svgUrl(pageFrame(fw, fh, g.band))} no-repeat; }
.q-r .q-frame, .q-r .q-run, .q-r .q-text { right: ${px(outer)}; }
.q-l .q-frame, .q-l .q-run, .q-l .q-text { left: ${px(outer)}; }
.q-text { position: absolute; top: ${px(top + insetY)}; width: ${px(fw)}; padding: 0 ${px(inset)}; box-sizing: border-box; }
.q-ln { height: ${px(pitch)}; line-height: ${px(pitch)}; white-space: nowrap; text-align: justify; text-align-last: justify; }
.q-bs { height: ${px(pitch)}; line-height: ${px(pitch)}; white-space: nowrap; text-align: center; }
.q-h { position: relative; height: ${px(pitch)}; display: flex; align-items: center; justify-content: center; }
.q-h > b {  position: absolute; left: 0; right: 0; top: ${px((pitch - head) / 2)}; height: ${px(head)}; background: ${svgUrl(suraHeader(line, head))} no-repeat; }
.q-h span { position: relative; font-size: ${px(head * 0.46)}; line-height: 1; color: ${ORN.goldDark}; }
.q-m { position: absolute; width: ${px(mark.w)}; height: ${px(mark.h)}; margin-top: ${px(-mark.h / 2)}; display: flex; flex-direction: column; align-items: center; justify-content: center; font-size: ${px(mark.w * 0.26)}; line-height: 1.15; color: ${ORN.goldDark}; text-align: center; background: ${svgUrl(marginMark(mark.w, mark.h))} no-repeat; }
.q-r .q-m { right: ${px((outer - mark.w) / 2)}; }
.q-l .q-m { left: ${px((outer - mark.w) / 2)}; }
.q-f { position: absolute; left: 0; right: 0; top: ${px(h - (h - top - fh) / 2 - fol.h / 2)}; height: ${px(fol.h)}; display: flex; align-items: center; justify-content: center; font-size: ${px(fol.h * 0.5)}; line-height: 1; }
.q-r .q-f { right: ${px(outer)}; left: auto; width: ${px(fw)}; }
.q-l .q-f { left: ${px(outer)}; right: auto; width: ${px(fw)}; }
.q-f > b {  position: absolute; left: 50%; width: ${px(fol.w)}; margin-left: ${px(-fol.w / 2)}; height: 100%; background: ${svgUrl(folio(fol.w, fol.h))} no-repeat; }
.q-f span { position: relative; top: -0.32em; }
.q-o { position: absolute; left: ${px(o.x)}; top: ${px(o.y)}; width: ${px(o.w)}; height: ${px(o.h)}; background: ${svgUrl(openingFrame(o, k))} no-repeat; }
.q-oh { position: absolute; left: 0; right: 0; top: ${px(o.ty - h * 0.03)}; height: ${px(h * 0.06)}; display: flex; align-items: center; justify-content: center; font-size: ${px(h * 0.03)}; color: ${ORN.goldDark}; }
.q-op { position: absolute; left: ${px(o.px + (o.pw - ow) / 2)}; width: ${px(ow)}; top: ${px(o.py + (o.ph - (o.ph - 20 * k)) / 2)}; }
.q-op .q-ln, .q-op .q-bs { height: ${px((o.ph - 20 * k) / OPEN_ROWS)}; line-height: ${px((o.ph - 20 * k) / OPEN_ROWS)}; }
.q-op .q-e { color: ${ORN.red}; }
.q-op + .q-f, .q-o ~ .q-f { left: 0; right: 0; width: auto; }
.q-t { position: absolute; left: 50%; top: 34%; width: ${px(w * 0.56)}; height: ${px(w * 0.2)}; margin-left: ${px(-w * 0.28)}; display: flex; align-items: center; justify-content: center; font-size: ${px(w * 0.062)}; color: ${ORN.goldDark}; background: ${svgUrl(titleCartouche(w * 0.56, w * 0.2))} no-repeat; }
.q-ts { position: absolute; left: 0; right: 0; top: 52%; text-align: center; font-size: ${px(w * 0.03)}; color: ${ORN.goldDark}; }
.q-ix { position: absolute; top: ${px(top + insetY)}; width: ${px(line)}; display: grid; grid-template-columns: 1fr 1fr; column-gap: ${px(w * 0.04)}; font-size: ${px(pitch * 0.4)}; }
.q-r .q-ix { right: ${px(outer + inset)}; }
.q-l .q-ix { left: ${px(outer + inset)}; }
.q-ix .q-h { grid-column: 1 / -1; }
.q-ix p { margin: 0; display: flex; justify-content: space-between; height: ${px((fh - 2 * insetY - pitch) / 29)}; line-height: ${px((fh - 2 * insetY - pitch) / 29)}; }
.q-ix i { font-style: normal; color: ${ORN.goldDark}; }
`;
}

/** The juz' (1…30) a place falls in. */
const juzOf = (q: Quran, at: Place) => q.juz.filter((j) => !before(at, j)).length;

/** The margin's words for hizb quarter `i` (0…239): a juz' or hizb starting, or how far into the hizb. */
function quarterMark(i: number): string[] {
  const hizb = arabic(Math.floor(i / 4) + 1);
  if (i % 8 === 0) return ["الجزء", arabic(i / 8 + 1)];
  return [["الحزب"], ["ربع", "الحزب"], ["نصف", "الحزب"], ["ثلاثة", "أرباع", "الحزب"]][i % 4]?.concat(hizb) ?? [];
}

export interface QuranBook {
  /** The book's pages: a title page, the 604 pages of the mushaf (on the spread the print has them), the index of suras. */
  pages: string[];
  style: string;
  /** The page `design.page` opens it at: the opening spread. */
  opensAt: number;
}

/**
 * The whole book at a page `width` CSS pixels wide and `aspect` (width over height), with text
 * measured by `measure` (its width at `REF` pixels).
 */
export function buildBook(q: Quran, measure: (s: string) => number, width = 528, aspect = 0.7): QuranBook {
  const g = geometry(width, Math.round(width / aspect));
  const space = measure(" ");
  const pages: string[] = [titlePage()];
  // A size for the two opening pages together, so they match.
  const blocks = q.pages.map((_, i) => blocksOf(q, i + 1));
  const set = (p: number, open = false, size?: number) => setPage(q, p, blocks[p - 1] ?? [], g, measure, space, open, size);
  const opening = [1, 2].map((p) => set(p, true));
  const openSize = Math.min(...opening.map((o) => o.size));
  for (let p = 1; p <= q.pages.length; p++) {
    // Mushaf page p is engine page p + 1: page 1 on the right of the opening spread, page 2 on its left.
    const side = p % 2 === 1 ? "q-r" : "q-l";
    const page = p <= 2 ? set(p, true, openSize) : set(p);
    pages.push(`<div class="q ${side}">${page.html}<div class="q-f"><b></b><span>${arabic(p)}</span></div></div>`);
  }
  pages.push(...indexPages(q));
  return { pages, style: styleOf(g), opensAt: 2 };
}

/** The title page, facing the front endpaper. */
function titlePage(): string {
  return `<div class="q"><div class="q-t">القرآن الكريم</div><div class="q-ts">برواية حفص عن عاصم</div></div>`;
}

/** The index of suras over two pages (the last spread), each sura's number, name and page. */
function indexPages(q: Quran): string[] {
  // Each sura's page: the last page starting at or before its first ayah.
  const starts = q.suras.map((_, i) => q.pages.filter((pl) => !before([i + 1, 1], pl)).length);
  const half = Math.ceil(q.suras.length / 2);
  return [0, 1].map((k) => {
    const rows: string[] = [];
    for (let i = k * half; i < Math.min(q.suras.length, (k + 1) * half); i++)
      rows.push(`<p><span><i>${arabic(i + 1)}</i> ${esc(q.suras[i]?.name ?? "")}</span><i>${arabic(starts[i] ?? 0)}</i></p>`);
    // Down the right-hand column, then the left (the grid fills right to left in a right-to-left page).
    const per = Math.ceil(rows.length / 2);
    const ordered: string[] = [];
    for (let r = 0; r < per; r++) ordered.push(rows[r] ?? "", rows[r + per] ?? "<p></p>");
    return `<div class="q ${k === 0 ? "q-r" : "q-l"}"><div class="q-frame"></div><div class="q-ix"><div class="q-h"><b></b><span>فهرس السور</span></div>${ordered.join("")}</div></div>`;
  });
}

/**
 * Sets mushaf page `p`: its blocks into its 15 lines (the opening pages' into their panel's), the
 * text at the size that fills its longest line. Returns the page's HTML (without its folio) and
 * that size.
 */
function setPage(
  q: Quran,
  p: number,
  blocks: Block[],
  g: Geometry,
  measure: (s: string) => number,
  space: number,
  open: boolean,
  size?: number,
): { html: string; size: number } {
  const rows = open ? OPEN_ROWS : ROWS;
  const k = g.w / 528;
  const line = open ? openingOf(g).pw - 24 * k : g.line;
  // Header lines (on the opening pages the title goes in the head panel) and basmala lines take a line each.
  const fixed = blocks.filter((b) => b.kind === "basmala" || (b.kind === "header" && !open)).length;
  const texts = blocks.filter((b): b is Extract<Block, { kind: "text" }> => b.kind === "text");
  const widths = texts.map((b) => b.units.map((u) => measure(u.text)));
  // Lines for each run of text: one each, then each spare line to the run whose longest line is longest.
  const counts = texts.map(() => 1);
  const broken = widths.map((ws) => breakLines(ws, space, 1));
  for (let left = rows - fixed - texts.length; left > 0; left--) {
    // (A run gets no more lines than it has words.)
    let worst = -1;
    broken.forEach((b, i) => {
      if ((counts[i] ?? 1) < (widths[i]?.length ?? 0) && (worst < 0 || b.longest > (broken[worst]?.longest ?? 0))) worst = i;
    });
    if (worst < 0) break;
    counts[worst] = (counts[worst] ?? 1) + 1;
    broken[worst] = breakLines(widths[worst] ?? [], space, counts[worst] ?? 1);
  }
  const longest = Math.max(...broken.map((b) => b.longest));
  // As large as the longest line allows (a hair under, for rounding), at most the page's largest size.
  const fit = (REF * line * 0.988) / longest;
  const s = size ?? Math.min(fit, open ? g.pitch * 0.62 : g.max);

  const out: string[] = [];
  /** The line each ayah starts on, and the line its end is on. */
  const startRow = new Map<string, number>();
  const endRow = new Map<string, number>();
  let t = 0;
  for (const b of blocks) {
    if (b.kind === "header") {
      startRow.set(`${b.sura}:1`, out.length);
      if (!open) out.push(`<div class="q-h"><b></b><span>سورة ${esc(q.suras[b.sura - 1]?.name ?? "")}</span></div>`);
    } else if (b.kind === "basmala") out.push(`<div class="q-bs">${esc(b.text)}</div>`);
    else {
      const { starts } = broken[t] as { starts: number[] };
      starts.forEach((i, l) => {
        const units = b.units.slice(i, starts[l + 1] ?? b.units.length);
        for (const u of units) {
          const key = `${u.sura}:${u.aya}`;
          if (!startRow.has(key)) startRow.set(key, out.length);
          endRow.set(key, out.length);
        }
        out.push(`<div class="q-ln">${units.map((u) => u.html).join(" ")}</div>`);
      });
      t++;
    }
  }
  const style = `font-size: ${px(s)}`;
  if (open) {
    const title = blocks.find((b) => b.kind === "header");
    const name = title?.kind === "header" ? (q.suras[title.sura - 1]?.name ?? "") : "";
    return { html: `<div class="q-o"></div><div class="q-oh">سورة ${esc(name)}</div><div class="q-op" style="${style}">${out.join("")}</div>`, size: s };
  }
  // The margin: hizb quarters and juz' starting on this page, and sajdas.
  const marks: string[] = [];
  const first = q.pages[p - 1] as Place;
  const next: Place = q.pages[p] ?? [q.suras.length + 1, 1];
  const rowY = (r: number) => g.top + g.insetY + (r + 0.5) * g.pitch;
  q.quarters.forEach((at, i) => {
    if (i === 0 || before(at, first) || !before(at, next)) return;
    const r = startRow.get(`${at[0]}:${at[1]}`) ?? 0;
    marks.push(
      `<div class="q-m" style="top: ${px(rowY(r))}">${quarterMark(i)
        .map((x) => `<span>${x}</span>`)
        .join("")}</div>`,
    );
  });
  for (const at of q.sajdas) {
    if (before(at, first) || !before(at, next)) continue;
    const r = endRow.get(`${at[0]}:${at[1]}`) ?? 0;
    marks.push(`<div class="q-m" style="top: ${px(rowY(r))}"><span>سجدة</span></div>`);
  }
  const sura = q.suras[first[0] - 1]?.name ?? "";
  const run = `<div class="q-run"><span>الجزء ${arabic(juzOf(q, first))}</span><span>سورة ${esc(sura)}</span></div>`;
  return { html: `${run}<div class="q-frame"></div><div class="q-text" style="${style}">${out.join("")}</div>${marks.join("")}`, size: s };
}
