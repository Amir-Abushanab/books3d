/**
 * The open spread's text laid over the 3D pages, so it can be selected, copied and found with the
 * browser's find: each page's HTML laid out as its image was (the same markup and stylesheet, in a
 * shadow root so the document's own CSS can't move a line), its text transparent, mapped onto the
 * page on screen. A page on screen is curved (it rolls out of the gutter), which no CSS transform
 * follows: each word, set in a box of its own, takes the affine transform that puts its corners where
 * the engine draws them (within a fraction of a pixel: a word is small), on top of the page's own,
 * fitted best to the whole type block (which only the spaces between words follow, so only words
 * show the selection). Affine, not projective: WebKit (Playwright's build at least) draws a `matrix3d` with perspective terms
 * elsewhere than it lays it out. Shown while the
 * book is at rest, hidden while anything moves. Hidden from assistive technology: the text beside the
 * canvas (a11y.ts) already reads the spread.
 *
 * The pointer: a press on the page turns it, as ever. Holding Alt (Option on a Mac) lets the text
 * take the pointer instead: drag over it to select, double-click a word, triple-click a paragraph.
 * Its links take the pointer always (unless the book's `links` is off): a press on one follows it,
 * and the words under the pointer are washed, as the link a keyboard has reached in the text beside
 * the canvas is (`light`). They're out of the tab order: the keyboard reaches that text's links.
 */

import type { BookView } from "../wasm/pkg/books3d_web.js";
import { spread, type Content } from "./content.ts";
import { pageBox, pageCss, pageMarkup, type PageBox } from "./page.ts";
import { fetchImage, imageMissing } from "./raster.ts";

/** The fit: a grid of this many points a side across the type block. */
const GRID = 5;

const LAYER_CSS = `
:host { all: initial; position: absolute; left: 0; top: 0; overflow: hidden; pointer-events: none; contain: strict; }
.b3-sheet { position: absolute; left: 0; top: 0; transform-origin: 0 0; }
.b3-page, .b3-page * { color: transparent !important; background: transparent !important; border-color: transparent !important;
  text-decoration-color: transparent !important; text-shadow: none !important; box-shadow: none !important; caret-color: transparent; }
.b3-page img, .b3-page svg, .b3-page video, .b3-page canvas { visibility: hidden; }
.b3-page ::selection { color: transparent; background: rgb(60 120 230 / 0.32); }
.b3-boxed ::selection { background: transparent; }
.b3-boxed .b3-w::selection, .b3-boxed .b3-fit ::selection { background: rgb(60 120 230 / 0.32); }
.b3-fit { transform-origin: 0 0; }
:host(.b3-pick) .b3-body { pointer-events: auto; cursor: text; }
.b3-w { display: inline-block; text-indent: 0; white-space: pre; transform-origin: 0 0; }
:host(.b3-links) .b3-page a[href] { pointer-events: auto; cursor: pointer; }
:host(.b3-links) .b3-page a[href]:hover .b3-w,
:host(.b3-links) .b3-page a[href]:hover:not(:has(.b3-w)) {
  background: var(--books3d-link-hover, rgb(60 120 230 / 0.14)) !important;
  box-shadow: 0 0 0 0.1em var(--books3d-link-hover, rgb(60 120 230 / 0.14)) !important; border-radius: 0.15em; }
:host(.b3-links) .b3-page a[href].b3-lit .b3-w, :host(.b3-links) .b3-page a[href].b3-lit:not(:has(.b3-w)) {
  background: var(--books3d-link-focus, rgb(60 120 230 / 0.28)) !important;
  box-shadow: 0 0 0 0.1em var(--books3d-link-focus, rgb(60 120 230 / 0.28)) !important; border-radius: 0.15em; }
`;

/** The affine map [a, b, c, d, e, f] (x' = a x + c y + e, y' = b x + d y + f) taking the points `from` to `to` (x, y pairs), best in the least-squares sense. */
export function fitAffine(from: ArrayLike<number>, to: ArrayLike<number>): number[] | null {
  // The normal equations, shared by x' and y': [x y 1] against each.
  const m = [0, 0, 0, 0, 0, 0, 0, 0, 0];
  const rx = [0, 0, 0];
  const ry = [0, 0, 0];
  for (let k = 0; k + 1 < from.length && k + 1 < to.length; k += 2) {
    const r = [from[k], from[k + 1], 1];
    for (let i = 0; i < 3; i++) {
      for (let j = 0; j < 3; j++) m[3 * i + j] += r[i] * r[j];
      rx[i] += r[i] * to[k];
      ry[i] += r[i] * to[k + 1];
    }
  }
  const inv = invert3(m);
  if (!inv) return null;
  const solve = (r: number[]) => [0, 1, 2].map((i) => inv[3 * i] * r[0] + inv[3 * i + 1] * r[1] + inv[3 * i + 2] * r[2]);
  const [a, c, e] = solve(rx);
  const [b, d, f] = solve(ry);
  return [a, b, c, d, e, f];
}

function invert3(m: number[]): number[] | null {
  const [a, b, c, d, e, f, g, h, i] = m;
  const A = e * i - f * h;
  const B = f * g - d * i;
  const C = d * h - e * g;
  const det = a * A + b * B + c * C;
  if (Math.abs(det) < 1e-12) return null;
  return [A, c * h - b * i, b * f - c * e, B, a * i - c * g, c * d - a * f, C, b * g - a * h, a * e - b * d].map((v) => v / det);
}

/** An affine map as CSS (about the element's top left). */
function css(t: number[]): string {
  return `matrix(${t.map((v) => +v.toPrecision(7)).join(",")})`;
}

/** The inverse of an affine map. */
function inverse([a, b, c, d, e, f]: number[]): number[] {
  const det = a * d - b * c;
  return [d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det];
}

/**
 * A word in its own box: where the page image prints it (CSS px of the page), and where its box is
 * laid out (along its line, that can differ: a justified line of words in boxes is spread only at its
 * spaces, and a line of Chinese or Japanese, which is spread between its characters, not at all).
 */
interface Word {
  el: HTMLElement;
  /** A block whose words couldn't be boxed (it takes a fit of its own). */
  block?: boolean;
  /** Set vertically (`writing-mode: vertical-rl` or `-lr`): its line runs down the page. */
  v?: boolean;
  x: number;
  y: number;
  w: number;
  h: number;
  /** The box's own left and width (along a line set across), or top and height (down). */
  bx: number;
  bw: number;
  by: number;
  bh: number;
}

export class TextLayer {
  readonly host: HTMLDivElement;
  private readonly root: ShadowRoot;
  private readonly style: HTMLStyleElement;
  private sheets: { n: number; left: boolean; el: HTMLDivElement; words: Word[] }[] = [];
  /** How many points across and down a block that couldn't be boxed is fitted over. */
  private static readonly FIT = [9, 3];
  private key = "";
  /** An image has loaded since the pages were laid out, or turned out to be missing: lay them out again. */
  private dirty = false;
  /** The images that have asked for that, once each for the content shown. */
  private relaid = new Set<string>();
  private css = "";
  /** The canvas's width (CSS px). */
  private width = 0;
  private visible = false;
  private destroyed = false;
  /** The link lit for the keyboard (`light`), by its place among the spread's links; -1: none. */
  private lit = -1;

  /** `stale` asks for the text to be shown again (an image it was laid out without has loaded). */
  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly stale: () => void = () => {},
  ) {
    this.host = document.createElement("div");
    this.host.dataset.books3dSelect = "";
    this.host.setAttribute("aria-hidden", "true");
    // Never a tab stop: with nothing in it to focus, Chrome makes a clipped box like this one
    // focusable from the keyboard (as a scroller), an empty stop between the book and its links.
    this.host.tabIndex = -1;
    this.host.hidden = true;
    this.root = this.host.attachShadow({ mode: "open" });
    this.style = document.createElement("style");
    this.root.append(this.style);
    canvas.after(this.host);
    addEventListener("keydown", this.keys, true);
    addEventListener("keyup", this.keys, true);
    addEventListener("blur", this.release);
  }

  /** Alt held: the text takes the pointer. */
  private readonly keys = (e: KeyboardEvent): void => this.pick(e.altKey);
  private readonly release = (): void => this.pick(false);
  pick(on: boolean): void {
    this.host.classList.toggle("b3-pick", on);
  }

  /** Whether the links on the pages take the pointer (and show where it is over one). */
  setLinks(on: boolean): void {
    this.host.classList.toggle("b3-links", on);
  }

  /** The open spread's links, in reading order: the left-hand page's, then the right's. */
  links(): HTMLAnchorElement[] {
    return this.sheets.flatMap((s) => [...s.el.querySelectorAll<HTMLAnchorElement>("a[href]")]);
  }

  /** Lights the spread's `index`th link (the keyboard is on it in the text beside the canvas), or none (-1). */
  light(index: number): void {
    this.lit = index;
    this.links().forEach((a, i) => a.classList.toggle("b3-lit", i === index));
  }

  /** Hides the text (pages are moving); a selection in it comes back with it. */
  hide(): void {
    if (!this.visible) return;
    this.visible = false;
    this.host.hidden = true;
  }

  /**
   * Shows book `content`'s open spread at `split` (of `leaves`) over the pages where the engine draws
   * them now (its web fonts are in the document already, put there for the page images).
   */
  show(view: BookView, content: Content, split: number, leaves: number, open: boolean): void {
    if (this.destroyed) return;
    const pages = content.pages;
    if (!open || !pages) return this.hide();
    const box = pageBox(content.pageSize, content.aspect);
    const { left, right } = spread(split, leaves);
    const shown = (
      [
        [true, left],
        [false, right],
      ] as const
    ).filter(([, n]) => n != null && pages[n - 1]?.trim()) as [boolean, number][];
    if (!shown.length) return this.hide();
    this.place();
    const key = `${content.lang}\u0000${content.dir}\u0000${content.pageSize}\u0000${content.aspect}\u0000${content.top}\u0000${content.pageStyle}\u0000${content.title}\u0000${content.author}\u0000${shown.map(([, n]) => `${n}\u0000${pages[n - 1]}`).join("\u0000")}`;
    if (key !== this.key || this.dirty) this.build(content, box, shown, key);
    let any = false;
    // A right-to-left book is drawn mirrored, its page images mirrored with it; the engine places
    // points in the left-to-right book it turns, so they go in mirrored across the page and come out
    // mirrored across the canvas. Its versos (on the right) have their gutter on the left.
    const rtl = content.dir === "rtl";
    // A top-bound book isn't mirrored: its points go in turned a quarter (the engine turns them back out).
    const flip = rtl && !content.top;
    for (const s of this.sheets) {
      // The page: the best fit over a grid across its type block.
      const x0 = s.left !== rtl ? box.outer : box.inner;
      const from: number[] = [];
      for (let j = 0; j < GRID; j++) {
        for (let i = 0; i < GRID; i++) from.push(x0 + (i / (GRID - 1)) * box.blockWidth, box.top + (j / (GRID - 1)) * box.blockHeight);
      }
      // Then every word's corners (a block left unboxed: a grid across it).
      const [fx, fy] = TextLayer.FIT;
      for (const w of s.words) {
        if (!w.block) from.push(w.x, w.y, w.x + w.w, w.y, w.x + w.w, w.y + w.h, w.x, w.y + w.h);
        else for (let j = 0; j < fy; j++) for (let i = 0; i < fx; i++) from.push(w.x + (w.w * i) / (fx - 1), w.y + (w.h * j) / (fy - 1));
      }
      const at = new Float32Array(from.map((v, k) => (k % 2 ? v / box.height : flip ? 1 - v / box.width : v / box.width)));
      if (content.top) for (let k = 0; k < at.length; k += 2) [at[k], at[k + 1]] = [at[k + 1], 1 - at[k]];
      const to = view.page_points(s.left, at);
      if (flip) for (let k = 0; k < to.length; k += 2) to[k] = this.width - to[k];
      const grid = 2 * GRID * GRID;
      const g = to.length === from.length ? fitAffine(from.slice(0, grid), to.subarray(0, grid)) : null;
      s.el.hidden = !g;
      if (!g) continue;
      any = true;
      s.el.style.transform = css(g);
      // A word: from its box to where the page's transform would have to start for its corners to land on the engine's.
      const [a, b, c, d, e, f] = inverse(g);
      let at0 = grid;
      for (const w of s.words) {
        const local: number[] = [];
        const at: number[] = [];
        const n = w.block ? fx * fy : 4;
        for (let k = 0; k < n; k++) {
          const [X, Y] = [to[at0 + 2 * k], to[at0 + 2 * k + 1]];
          // The box's own corner, from where the word is printed (only along its line can they differ).
          const [px, py] = [from[at0 + 2 * k] - w.x, from[at0 + 2 * k + 1] - w.y];
          if (w.v) {
            local.push(px, (py * w.bh) / (w.h || 1));
            at.push(a * X + c * Y + e - w.x, b * X + d * Y + f - w.by);
          } else {
            local.push(w.block ? px : (px * w.bw) / (w.w || 1), py);
            at.push(a * X + c * Y + e - w.bx, b * X + d * Y + f - w.y);
          }
        }
        at0 += 2 * n;
        const t = fitAffine(local, at);
        w.el.style.transform = t ? css(t) : "";
      }
    }
    if (!any) return this.hide();
    this.visible = true;
    this.host.style.visibility = "";
    this.host.hidden = false;
  }

  /** The pages' markup, laid out as their images were, each word in a box of its own. */
  private build(content: Content, box: PageBox, shown: [boolean, number][], key: string): void {
    if (key !== this.key) this.relaid.clear();
    this.key = key;
    this.dirty = false;
    const css = pageCss(box, "transparent", content.pageStyle);
    if (css !== this.css) {
      this.css = css;
      this.style.textContent = `${css}\n${LAYER_CSS}`;
    }
    for (const s of this.sheets) s.el.remove();
    // Laid out unseen, untransformed, to measure.
    this.host.style.visibility = "hidden";
    this.host.hidden = false;
    this.sheets = shown.map(([left, n]) => {
      const el = document.createElement("div");
      el.className = "b3-sheet";
      el.dataset.books3dPage = String(n);
      // Trusted author content, as given (see BookContent), as in the page image.
      el.innerHTML = pageMarkup(content.pages?.[n - 1] ?? "", n, content.title, content.author, content.lang, content.dir);
      for (const img of el.querySelectorAll("img")) this.watch(img, key);
      // Its links are pressed, not tabbed to (the text beside the canvas has them for the keyboard), and never dragged off.
      for (const a of el.querySelectorAll("a")) {
        a.tabIndex = -1;
        a.draggable = false;
      }
      this.root.append(el);
      const words = boxWords(el);
      el.classList.toggle("b3-boxed", words.length > 0);
      return { n, left, el, words };
    });
    // A link the keyboard is on stays lit as the text is laid out again (an image has come in).
    if (this.lit >= 0) this.light(this.lit);
  }

  /**
   * An image on a page: left out where the page images leave it out (it couldn't be fetched), and
   * laid out again once it has loaded, or once it turns out to be missing (until then it takes no room).
   */
  private watch(img: HTMLImageElement, key: string): void {
    const src = img.getAttribute("src") ?? "";
    if (src && imageMissing(src)) {
      img.remove();
      return;
    }
    const again = () => {
      if (this.key !== key || this.relaid.has(src) || this.destroyed) return;
      this.relaid.add(src);
      this.dirty = true;
      this.stale();
    };
    if (!img.complete) img.addEventListener("load", again, { once: true });
    if (src) void fetchImage(src).then((ok) => ok || again());
  }

  /** Over the canvas, wherever it is laid out: the host is placed by where it lands. */
  private place(): void {
    const fixed = getComputedStyle(this.canvas).position === "fixed";
    const h = this.host.style;
    h.position = fixed ? "fixed" : "absolute";
    const z = getComputedStyle(this.canvas).zIndex;
    h.zIndex = z === "auto" ? "" : z;
    const c = this.canvas.getBoundingClientRect();
    this.width = c.width;
    h.width = `${c.width}px`;
    h.height = `${c.height}px`;
    h.left = "0px";
    h.top = "0px";
    const hidden = this.host.hidden;
    this.host.hidden = false;
    const at = this.host.getBoundingClientRect();
    this.host.hidden = hidden;
    h.left = `${c.left - at.left}px`;
    h.top = `${c.top - at.top}px`;
  }

  destroy(): void {
    this.destroyed = true;
    removeEventListener("keydown", this.keys, true);
    removeEventListener("keyup", this.keys, true);
    removeEventListener("blur", this.release);
    this.host.remove();
  }
}

/** Scripts written without spaces between words (a line may break between most of their characters), and Korean, whose lines break inside words. */
const UNSPACED =
  /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}\p{Script=Thai}\p{Script=Lao}\p{Script=Khmer}\p{Script=Myanmar}\u3000-\u303F\uFF00-\uFFEF]/u;
/** What a line may not start with (closing and stopping punctuation, small kana, the long vowel and iteration marks) or end with (opening brackets). */
const NO_START =
  /^[\p{Pe}\p{Pf}\p{Po}\p{Pd}\u30FC\u309D\u309E\u30FD\u30FE\u3005\u303B\u3041\u3043\u3045\u3047\u3049\u3063\u3083\u3085\u3087\u308E\u3095\u3096\u30A1\u30A3\u30A5\u30A7\u30A9\u30C3\u30E3\u30E5\u30E7\u30EE\u30F5\u30F6\u31F0-\u31FF\u309B\u309C]/u;
const NO_END = /[\p{Ps}\p{Pi}]$/u;

const segmenters = new Map<string, Intl.Segmenter | null>();
function segmenter(lang: string, granularity: "word" | "grapheme"): Intl.Segmenter | null {
  const key = `${granularity} ${lang}`;
  let s = segmenters.get(key);
  if (s === undefined) {
    s = null;
    if (typeof Intl.Segmenter === "function") {
      try {
        s = new Intl.Segmenter(lang || undefined, { granularity });
      } catch {
        // Not a language tag: the default locale's rules.
        s = new Intl.Segmenter(undefined, { granularity });
      }
    }
    segmenters.set(key, s);
  }
  return s;
}

/**
 * The words of `text` in `lang`, as [start, end) offsets: its runs of non-spaces, and those in a script
 * written without spaces (Chinese, Japanese, Thai…) cut into words by `Intl.Segmenter`. A run is cut
 * only between two of that script's characters where a line may break, so no box allows a break the
 * page image doesn't (each box is a break opportunity either side): a closing bracket or stop stays
 * with the word before it, an opening bracket with the word after, and letters of other scripts
 * (Latin inside Japanese, say) with their neighbours.
 */
export function wordSpans(text: string, lang: string): [number, number][] {
  const out: [number, number][] = [];
  for (const m of text.matchAll(/\S+/g)) {
    const start = m.index ?? 0;
    const run = m[0];
    const seg = UNSPACED.test(run) ? segmenter(lang, "word") : null;
    if (!seg) {
      out.push([start, start + run.length]);
      continue;
    }
    let from = 0;
    for (const { index } of seg.segment(run)) {
      if (index === 0) continue;
      const before = run.slice(from, index);
      const after = run.slice(index);
      const a = [...before].at(-1) ?? "";
      const b = String.fromCodePoint(after.codePointAt(0) ?? 0);
      if (UNSPACED.test(a) && UNSPACED.test(b) && !NO_END.test(a) && !NO_START.test(b)) {
        out.push([start + from, start + index]);
        from = index;
      }
    }
    out.push([start + from, start + run.length]);
  }
  return out;
}

/**
 * Puts each word of a laid-out page (`sheet`, untransformed) in a box of its own and says where it
 * is. A word broken across lines (hyphenated) stays as it is, so the lines break as before; one in a
 * script whose lines break inside words without a hyphen (Chinese, Japanese, Thai, Korean) is boxed a
 * line at a time, cut where its line breaks.
 */
function boxWords(sheet: HTMLElement): Word[] {
  const origin = sheet.getBoundingClientRect();
  const texts: Text[] = [];
  const walk = document.createTreeWalker(sheet, NodeFilter.SHOW_TEXT);
  for (let t = walk.nextNode(); t; t = walk.nextNode()) texts.push(t as Text);
  // Measure every word first, then box them (boxing as it goes would lay the page out again each time).
  // Each is measured along its line (across, or down a vertical one), with the middle of its line.
  const found: { text: Text; start: number; end: number; v: boolean; along: number; len: number; mid: number }[] = [];
  const range = document.createRange();
  const rects = (text: Text, start: number, end: number) => {
    range.setStart(text, start);
    range.setEnd(text, end);
    return range.getClientRects();
  };
  let v = false;
  const add = (text: Text, start: number, end: number, r: DOMRect) =>
    found.push(
      v
        ? { text, start, end, v, along: r.top - origin.top, len: r.height, mid: r.left + r.width / 2 }
        : { text, start, end, v, along: r.left - origin.left, len: r.width, mid: r.top + r.height / 2 },
    );
  for (const text of texts) {
    const lang = text.parentElement?.closest<HTMLElement>("[lang]")?.lang ?? "";
    v = text.parentElement ? /^(vertical|sideways)/.test(getComputedStyle(text.parentElement).writingMode) : false;
    for (const [start, end] of wordSpans(text.data, lang)) {
      const r = rects(text, start, end);
      if (r.length === 1 && r[0].width > 0) add(text, start, end, r[0]);
      else if (r.length > 1 && UNSPACED.test(text.data.slice(start, end))) {
        // Broken across lines: a box for each line's part, cut between the characters the line breaks between.
        const graphemes = segmenter(lang, "grapheme");
        if (!graphemes) continue;
        let from = start;
        let line = Number.NaN;
        let height = 0;
        const part = (to: number) => {
          const p = rects(text, from, to);
          if (p.length === 1 && p[0].width > 0) add(text, from, to, p[0]);
          from = to;
        };
        for (const g of graphemes.segment(text.data.slice(start, end))) {
          const at = start + g.index;
          const c = rects(text, at, at + g.segment.length)[0];
          if (!c || c.height === 0) continue;
          // A new line: a row lower down, or a vertical line's column further over.
          const [pos, size] = v ? [c.left, c.width] : [c.top, c.height];
          if (!Number.isNaN(line) && Math.abs(pos - line) > height / 2) part(at);
          line = pos;
          height = size;
        }
        part(end);
      }
    }
  }
  const boxes: HTMLElement[] = [];
  // From the end of each text node back, so the offsets still hold as it is split.
  for (let i = found.length - 1; i >= 0; i--) {
    const { text, start, end } = found[i];
    const word = text.splitText(start);
    word.splitText(end - start);
    const el = document.createElement("span");
    el.className = "b3-w";
    word.replaceWith(el);
    el.append(word);
    boxes.push(el);
  }
  // Boxed, a line that only just fitted can break differently: where a word has moved to another
  // line, its block goes unboxed again (its words follow the page's transform alone), never broken
  // otherwise than its image. Unboxing can move later blocks back, so it looks again.
  const was = new Map(boxes.map((el, i) => [el, found[found.length - 1 - i]]));
  let left = boxes;
  const unboxed = new Set<Element>();
  for (let pass = 0; pass < 4; pass++) {
    const moved = new Set<Element>();
    for (const el of left) {
      const r = el.getBoundingClientRect();
      const f = was.get(el);
      const [mid, size] = f?.v ? [r.left + r.width / 2, r.width] : [r.top + r.height / 2, r.height];
      if (Math.abs(mid - (f?.mid ?? 0)) > size / 2) moved.add(el.parentElement?.closest("p, h1, h2, h3, h4, h5, h6, li, blockquote, div") ?? sheet);
    }
    if (!moved.size) break;
    left = left.filter((el) => {
      if (![...moved].some((b) => b.contains(el))) return true;
      el.replaceWith(...el.childNodes);
      return false;
    });
    for (const b of moved) {
      b.normalize();
      unboxed.add(b);
    }
  }
  // An unboxed block takes a transform of its own, fitted over it (a nested one only through its parent's).
  const blocks = [...unboxed].filter((b) => b !== sheet && ![...unboxed].some((o) => o !== b && o.contains(b))) as HTMLElement[];
  for (const b of blocks) b.classList.add("b3-fit");
  const printed = new Map(boxes.map((el, i) => [el, found[found.length - 1 - i]]));
  return [...left, ...blocks].map((el) => {
    const r = el.getBoundingClientRect();
    const [x, y] = [r.left - origin.left, r.top - origin.top];
    const box = { el, x, y, w: r.width, h: r.height, bx: x, bw: r.width, by: y, bh: r.height };
    const at = printed.get(el);
    if (blocks.includes(el)) return { ...box, block: true };
    if (!at) return box;
    return at.v ? { ...box, v: true, y: at.along, h: at.len } : { ...box, x: at.along, w: at.len };
  });
}
