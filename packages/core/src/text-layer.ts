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

/** A word in its own box, and where that box sits on the page (CSS px of the page). */
interface Word {
  el: HTMLElement;
  /** A block whose words couldn't be boxed (it takes a fit of its own). */
  block?: boolean;
  x: number;
  y: number;
  w: number;
  h: number;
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
  private visible = false;
  private destroyed = false;

  /** `stale` asks for the text to be shown again (an image it was laid out without has loaded). */
  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly stale: () => void = () => {},
  ) {
    this.host = document.createElement("div");
    this.host.dataset.books3dSelect = "";
    this.host.setAttribute("aria-hidden", "true");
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
    const box = pageBox(content.pageSize);
    const { left, right } = spread(split, leaves);
    const shown = (
      [
        [true, left],
        [false, right],
      ] as const
    ).filter(([, n]) => n != null && pages[n - 1]?.trim()) as [boolean, number][];
    if (!shown.length) return this.hide();
    this.place();
    const key = `${content.lang}\u0000${content.pageSize}\u0000${content.pageStyle}\u0000${content.title}\u0000${content.author}\u0000${shown.map(([, n]) => `${n}\u0000${pages[n - 1]}`).join("\u0000")}`;
    if (key !== this.key || this.dirty) this.build(content, box, shown, key);
    let any = false;
    for (const s of this.sheets) {
      // The page: the best fit over a grid across its type block.
      const x0 = s.left ? box.outer : box.inner;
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
      const to = view.page_points(s.left, new Float32Array(from.map((v, k) => v / (k % 2 ? box.height : box.width))));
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
          local.push(from[at0 + 2 * k] - w.x, from[at0 + 2 * k + 1] - w.y);
          at.push(a * X + c * Y + e - w.x, b * X + d * Y + f - w.y);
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
      // Trusted author content, as given (see BookContent), as in the page image.
      el.innerHTML = pageMarkup(content.pages?.[n - 1] ?? "", n, content.title, content.author, content.lang);
      for (const img of el.querySelectorAll("img")) this.watch(img, key);
      this.root.append(el);
      const words = boxWords(el);
      el.classList.toggle("b3-boxed", words.length > 0);
      return { n, left, el, words };
    });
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

/**
 * Puts each word of a laid-out page (`sheet`, untransformed) in a box of its own and says where it
 * is. A word broken across lines (hyphenated) stays as it is, so the lines break as before.
 */
function boxWords(sheet: HTMLElement): Word[] {
  const origin = sheet.getBoundingClientRect();
  const texts: Text[] = [];
  const walk = document.createTreeWalker(sheet, NodeFilter.SHOW_TEXT);
  for (let t = walk.nextNode(); t; t = walk.nextNode()) texts.push(t as Text);
  // Measure every word first, then box them (boxing as it goes would lay the page out again each time).
  const found: { text: Text; start: number; end: number; y: number }[] = [];
  const range = document.createRange();
  for (const text of texts) {
    for (const m of text.data.matchAll(/\S+/g)) {
      const start = m.index ?? 0;
      range.setStart(text, start);
      range.setEnd(text, start + m[0].length);
      const rects = range.getClientRects();
      const r = rects[0];
      if (rects.length === 1 && r.width > 0) found.push({ text, start, end: start + m[0].length, y: r.top + r.height / 2 });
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
  const was = new Map(boxes.map((el, i) => [el, found[found.length - 1 - i].y]));
  let left = boxes;
  const unboxed = new Set<Element>();
  for (let pass = 0; pass < 4; pass++) {
    const moved = new Set<Element>();
    for (const el of left) {
      const r = el.getBoundingClientRect();
      if (Math.abs(r.top + r.height / 2 - (was.get(el) ?? 0)) > r.height / 2)
        moved.add(el.parentElement?.closest("p, h1, h2, h3, h4, h5, h6, li, blockquote, div") ?? sheet);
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
  return [...left, ...blocks].map((el) => {
    const r = el.getBoundingClientRect();
    return { el, block: blocks.includes(el), x: r.left - origin.left, y: r.top - origin.top, w: r.width, h: r.height };
  });
}
