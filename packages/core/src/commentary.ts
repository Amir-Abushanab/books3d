/**
 * A commentary page: a main text set in a block at the head of the page's middle, with two commentaries
 * in smaller type beside it, one either side, each running on beneath it across its half of the page,
 * as a classic page of the Talmud is set (the text in the middle, one commentary toward the gutter,
 * another toward the fore-edge). It measures the main text once, as `paginate()` measures, so it
 * runs in the browser after the fonts it uses have loaded.
 */

import { DEFAULT_PAGE_WIDTH, defaultLang, isRecto, pageBox, pageCss } from "./page.ts";

/** A page of a text with commentary (`commentaryPage`): the main text and the commentary on either side. */
export interface CommentaryText {
  /** The main text: HTML, set larger in the middle. */
  main: string;
  /** The commentary beside it toward the gutter, then beneath it on that side. */
  inner?: string;
  /** The one toward the fore-edge. */
  outer?: string;
}

/** How `commentaryPage` lays a page out. */
export interface CommentaryOptions {
  /** The page it is for (from 1): which side its gutter is on. */
  page?: number;
  /** The width pages are laid out at (the book's `pageSize`; default 528), its `pageStyle`, `lang`, `dir` and `design.aspect`. */
  pageSize?: number;
  style?: string;
  lang?: string;
  dir?: "ltr" | "rtl";
  aspect?: number;
  /** How much of the type block's width the main text takes (default 0.5). */
  share?: number;
  /** The gap between the blocks, in CSS pixels (default 10, scaled with `pageSize`). */
  gap?: number;
}

/**
 * Its type, with no specificity (`:where`), so the book's `pageStyle` overrides any of it: the main text
 * larger and justified, the commentaries smaller in a sans, justified and hyphenated.
 */
const TYPE = `:where(.b3-commentary) { position: relative; direction: ltr; }
:where(.b3-commentary-main) { font-size: 1.12em; line-height: 1.42; text-align: justify; }
:where(.b3-commentary-main) p, :where(.b3-commentary-gloss) p { margin: 0; text-indent: 0; }
:where(.b3-commentary-gloss) { font: 0.7em/1.34 ui-sans-serif, system-ui, sans-serif; text-align: justify; hyphens: auto; }`;

/**
 * A page of `text` laid out as a commentary page: its HTML, for a book's `pages`. The main text's block
 * is measured at its width; the commentaries' columns each keep its room clear beside it (a float as
 * tall as it is), so each flows beside it and then beneath it. Commentaries longer than the page runs
 * off its foot, as any page's text does.
 */
export function commentaryPage(text: CommentaryText, options: CommentaryOptions = {}): string {
  const width = options.pageSize ?? DEFAULT_PAGE_WIDTH;
  const box = pageBox(width, options.aspect);
  const k = width / DEFAULT_PAGE_WIDTH;
  const gap = (options.gap ?? 10) * k;
  const share = Math.min(0.9, Math.max(0.2, options.share ?? 0.5));
  const rtl = options.dir === "rtl";
  const dir = rtl ? ' dir="rtl"' : "";
  const w = box.blockWidth;
  const mainWidth = w * share;
  // Measured as the pages lay it out.
  const height = measure(`<div class="b3-commentary-main"${dir} style="width:${mainWidth}px">${text.main}</div>`, box, options);
  // The gutter's side, as the page lies: a recto's on its left, a verso's on its right (mirrored in a
  // right-to-left book).
  const gutterLeft = isRecto(options.page ?? 1) !== rtl;
  const column = (w - gap) / 2;
  // Beside the main text, each column keeps clear the part of it the main block takes, and a gap.
  const clear = column - ((w - mainWidth) / 2 - gap);
  const gloss = (html: string | undefined, left: boolean) =>
    `<div class="b3-commentary-gloss ${left ? "b3-commentary-left" : "b3-commentary-right"}"${dir} style="width:${column}px">` +
    `<div aria-hidden="true" style="float:${left ? "right" : "left"};width:${clear}px;height:${height + gap}px"></div>${html ?? ""}</div>`;
  const [left, right] = gutterLeft ? [text.inner, text.outer] : [text.outer, text.inner];
  return (
    `<style>${TYPE}</style><div class="b3-commentary" style="display:flex;justify-content:space-between;align-items:flex-start">` +
    `<div class="b3-commentary-main"${dir} style="position:absolute;top:0;left:${(w - mainWidth) / 2}px;width:${mainWidth}px">${text.main}</div>` +
    gloss(left, true) +
    gloss(right, false) +
    `</div>`
  );
}

/** The height `html` lays out to on a page of `box`. */
function measure(html: string, box: ReturnType<typeof pageBox>, options: CommentaryOptions): number {
  const host = document.createElement("div");
  host.style.cssText = "position:absolute;left:-100000px;top:0;visibility:hidden;pointer-events:none;";
  document.body.append(host);
  const shadow = host.attachShadow({ mode: "open" });
  const style = document.createElement("style");
  style.textContent = `${pageCss(box, "#000", options.style)}\n${TYPE}`;
  const page = document.createElement("div");
  page.className = "b3-page b3-recto";
  page.lang = options.lang ?? defaultLang();
  if (options.dir === "rtl") page.dir = "rtl";
  const body = document.createElement("div");
  body.className = "b3-body";
  body.innerHTML = html;
  page.append(body);
  shadow.append(style, page);
  try {
    return Math.ceil((body.firstElementChild as HTMLElement).getBoundingClientRect().height);
  } finally {
    host.remove();
  }
}
