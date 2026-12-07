/**
 * The printed page: its size in CSS pixels, and the stylesheet and markup every page is laid out
 * with, both when it is drawn into the 3D book (raster.ts) and when text is split into pages
 * (paginate.ts), so the two agree line for line.
 */

/** The 3D page's height over its width (`books3d_sim::PAGE_HEIGHT / PAGE_WIDTH`). */
const PAGE_ASPECT = (21.45 * 1.07) / (15.6 * 0.96 + 0.07);
/** Its width over its height: a design's default `aspect`. */
export const DEFAULT_ASPECT = (15.6 * 0.96 + 0.07) / (21.45 * 1.07);

/**
 * A page `aspect` wide over its height as the engine takes it: its height over the reference's page's
 * (the engine keeps a page's width and stretches it up the page) and the scale that keeps its area;
 * the reference's own page exactly `[1, 1]`.
 */
export function shapeOf(aspect = DEFAULT_ASPECT): [number, number] {
  if (Math.abs(aspect - DEFAULT_ASPECT) < 1e-4) return [1, 1];
  const a = Math.min(3, Math.max(0.3, aspect));
  return [DEFAULT_ASPECT / a, Math.sqrt(a / DEFAULT_ASPECT)];
}

/** A page's default width in CSS pixels: 5½ inches at 96 to the inch. */
export const DEFAULT_PAGE_WIDTH = 528;

/** A serif without naming any font: the platform's UI serif where there is one, else its default. */
export const SERIF = "ui-serif, serif";

/** A page's height in CSS pixels for a width, at a page's `aspect` (width over height). */
export function pageHeight(width: number, aspect = DEFAULT_ASPECT): number {
  return Math.round(aspect === DEFAULT_ASPECT ? width * PAGE_ASPECT : width / aspect);
}

/** The page's layout at `width` CSS pixels: its height, and the type block's place on it. */
export interface PageBox {
  width: number;
  height: number;
  /** The type block: from the top, from the gutter (inner) and from the fore-edge (outer); its size. */
  top: number;
  inner: number;
  outer: number;
  blockWidth: number;
  blockHeight: number;
  /** Body type size and line height (px). */
  size: number;
  lead: number;
}

export function pageBox(width: number = DEFAULT_PAGE_WIDTH, aspect = DEFAULT_ASPECT): PageBox {
  const k = width / DEFAULT_PAGE_WIDTH;
  const height = pageHeight(width, aspect);
  const size = 15 * k;
  const lead = Math.round(size * 1.45 * 100) / 100;
  // Margins as a printed octavo's: the gutter narrowest, the foot deepest; the block holds a whole
  // number of lines.
  const top = Math.round(62 * k);
  const inner = Math.round(54 * k);
  const outer = Math.round(66 * k);
  const lines = Math.floor((height - top - 78 * k) / lead);
  return { width, height, top, inner, outer, blockWidth: width - inner - outer, blockHeight: Math.round(lines * lead), size, lead };
}

/**
 * The stylesheet every page is laid out with (`.b3-page` and its parts), then the author's own
 * `style`. `ink` is the text colour.
 */
export function pageCss(box: PageBox, ink: string, style = ""): string {
  const { width, height, top, inner, outer, blockWidth, blockHeight, size, lead } = box;
  const foot = top + blockHeight;
  return `
.b3-page { position: relative; box-sizing: border-box; width: ${width}px; height: ${height}px; overflow: hidden; margin: 0;
  background: #fff; color: ${ink}; font: ${size}px/${lead}px ${SERIF}; font-kerning: normal; text-rendering: optimizeLegibility;
  -webkit-text-size-adjust: none; text-size-adjust: none; }
.b3-body { position: absolute; top: ${top}px; width: ${blockWidth}px; height: ${blockHeight}px; overflow: hidden; text-align: justify; }
.b3-recto .b3-body { left: ${inner}px; }
.b3-verso .b3-body { left: ${outer}px; }
.b3-head, .b3-folio { position: absolute; font-size: ${(size * 0.74).toFixed(2)}px; line-height: 1; letter-spacing: 0.08em; }
.b3-head { top: ${Math.round(top * 0.52)}px; width: ${blockWidth}px; text-align: center; text-transform: uppercase; }
.b3-recto .b3-head { left: ${inner}px; }
.b3-verso .b3-head { left: ${outer}px; }
.b3-folio { top: ${Math.round(foot + (height - foot) * 0.42)}px; }
.b3-recto .b3-folio { right: ${outer}px; }
.b3-verso .b3-folio { left: ${outer}px; }
.b3-body > :first-child { margin-top: 0; }
.b3-body { -webkit-hyphens: auto; hyphens: auto; }
.b3-body p { margin: 0; text-indent: 1.4em; }
.b3-body h1 + p, .b3-body h2 + p, .b3-body h3 + p, .b3-body hr + p, .b3-body p.b3-cont { text-indent: 0; }
.b3-body h1, .b3-body h2, .b3-body h3 { font-weight: normal; text-align: center; line-height: 1.25; margin: 0 0 ${lead}px; }
.b3-body h1 { font-size: 1.6em; margin-top: ${lead * 2}px; }
.b3-body h2 { font-size: 1.3em; margin-top: ${lead * 2}px; }
.b3-body h3 { font-size: 1.05em; font-style: italic; }
.b3-body blockquote { margin: ${lead / 2}px 1.4em; }
.b3-body img, .b3-body svg { max-width: 100%; height: auto; }
.b3-body hr { border: 0; text-align: center; margin: ${lead / 2}px 0; }
.b3-body hr::after { content: "*  *  *"; letter-spacing: 0.5em; }
.b3-rtl.b3-recto .b3-body, .b3-rtl.b3-recto .b3-head { left: ${outer}px; }
.b3-rtl.b3-verso .b3-body, .b3-rtl.b3-verso .b3-head { left: ${inner}px; }
.b3-rtl.b3-recto .b3-folio { right: auto; left: ${outer}px; }
.b3-rtl.b3-verso .b3-folio { left: auto; right: ${outer}px; }
.b3-rtl .b3-head { letter-spacing: 0; }
${style}`;
}

/** The language pages are hyphenated in when the book doesn't say: the document's, else English. */
export function defaultLang(): string {
  return (typeof document !== "undefined" && document.documentElement.lang) || "en";
}

/** A page's number side: odd pages are rectos (on the right; on the left in a right-to-left book). */
export function isRecto(n: number): boolean {
  return n % 2 === 1;
}

/** Whether a page's content opens with a heading (no running head over a chapter opening). */
function opensWithHeading(html: string): boolean {
  return /^\s*<h[12][\s>]/i.test(html);
}

/**
 * A page as markup: the running head (on versos the author or title, on rectos the title), the
 * content in the type block, and the folio (the page number) at the foot, toward the fore-edge. `lang`
 * is what its text is hyphenated as; a right-to-left page (`dir`) has its margins mirrored, the
 * gutter on its right if it is a recto, and its text set right to left.
 */
export function pageMarkup(html: string, n: number, title = "", author = "", lang = defaultLang(), dir: "ltr" | "rtl" = "ltr"): string {
  const recto = isRecto(n);
  const head = opensWithHeading(html) ? "" : recto ? title : author || title;
  const rtl = dir === "rtl" ? ' b3-rtl" dir="rtl' : "";
  return `<div class="b3-page ${recto ? "b3-recto" : "b3-verso"}${rtl}" lang="${escapeHtml(lang)}"><div class="b3-head">${escapeHtml(head)}</div><div class="b3-body">${html}</div><div class="b3-folio">${n}</div></div>`;
}

export function escapeHtml(s: string): string {
  return s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] ?? c);
}
