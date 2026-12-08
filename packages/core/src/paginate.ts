/**
 * Splits a long HTML text into pages, measured in the page's own type block: blocks are laid on
 * a page until the next one doesn't fit, which is split between words (its continuation carries
 * `class="b3-cont"`, so it isn't indented again). A heading isn't left at the foot of a page, and a
 * block whose style says `break-before: page` (or `right`, `recto`, `left`, `verso`) starts a new page
 * (on that side, with a blank page between if needed).
 */

import { DEFAULT_PAGE_WIDTH, defaultLang, isRecto, pageBox, pageCss } from "./page.ts";
import { imageSize } from "./raster.ts";

/** How `paginate` and `paginateAsync` split a text into pages. */
export interface PaginateOptions {
  /** The width pages are laid out at, in CSS pixels (the book's `pageSize`; default 528). */
  pageSize?: number;
  /** CSS added to the page stylesheet (the book's `pageStyle`). */
  style?: string;
  /** The text's language, which its words are hyphenated in (the book's `lang`; default the document's, else English). */
  lang?: string;
  /** The book's direction (its `dir`; default `ltr`). In a right-to-left book the right-hand pages are the versos, so `break-before: right` starts a verso. */
  dir?: "ltr" | "rtl";
  /** The page's width over its height (the book's `design.aspect`; default the reference's portrait page). */
  aspect?: number;
}

/** Room left at the foot when measuring, so a page drawn as an image never loses its last line. */
const SAFETY = 2;

const HEADING = /^H[1-6]$/;

/** Measuring only, taken off the pages it returns: an image the pages leave out, and the size attributes given to one without them. */
const GONE = "data-b3-gone";
const SIZED = "data-b3-sized";

type Sizes = Map<string, { width: number; height: number } | null>;

/**
 * `html` split into pages (each page's HTML, for a book's `pages`), from page 1. Runs in the browser,
 * after the fonts the pages use have loaded (`await document.fonts.ready`), because it measures text.
 * It measures before any image has loaded, so an `<img>` needs `width` and `height` attributes (or a
 * CSS size) to take its room: `paginateAsync()` fetches the images and measures them first.
 */
export function paginate(html: string, options: PaginateOptions = {}): string[] {
  return layout(html, options, new Map());
}

/**
 * `paginate()` once the document's fonts have loaded and every `<img>` in `html` has been fetched and
 * decoded as the page images draw it: one without `width` and `height` attributes is measured at its
 * natural size (under the pages' `max-width: 100%; height: auto`), and one that can't be fetched is
 * left out, as the page images leave it out. The pages it returns keep the HTML as given.
 */
export async function paginateAsync(html: string, options: PaginateOptions = {}): Promise<string[]> {
  await document.fonts.ready;
  const source = document.createElement("template");
  source.innerHTML = html;
  const srcs = new Set([...source.content.querySelectorAll("img")].map((img) => img.getAttribute("src") ?? "").filter(Boolean));
  const sizes: Sizes = new Map(await Promise.all([...srcs].map(async (src) => [src, await imageSize(src)] as const)));
  return layout(html, options, sizes);
}

/** A dimension attribute as a number of pixels, if it is one. */
const pixels = (v: string | null) => (v != null && /^\s*\d+(\.\d+)?\s*$/.test(v) ? Number.parseFloat(v) : null);

/** Gives `root`'s images what they take on the page images: their size, or no room at all. */
function sizeImages(root: ParentNode, sizes: Sizes): void {
  for (const img of root.querySelectorAll("img")) {
    const src = img.getAttribute("src") ?? "";
    const size = sizes.get(src);
    if (size === null) img.setAttribute(GONE, "");
    if (!size?.width || !size.height) continue;
    const w = pixels(img.getAttribute("width"));
    const h = pixels(img.getAttribute("height"));
    const added: string[] = [];
    if (w == null && h == null) {
      img.setAttribute("width", String(size.width));
      img.setAttribute("height", String(size.height));
      added.push("width", "height");
    } else if (h == null && w != null && img.getAttribute("height") == null) {
      img.setAttribute("height", String((w * size.height) / size.width));
      added.push("height");
    } else if (w == null && h != null && img.getAttribute("width") == null) {
      img.setAttribute("width", String((h * size.width) / size.height));
      added.push("width");
    }
    if (added.length) img.setAttribute(SIZED, added.join(" "));
  }
}

/** Takes the measuring marks off `root` again. */
function unmark(root: ParentNode): void {
  for (const el of root.querySelectorAll(`[${GONE}]`)) el.removeAttribute(GONE);
  for (const el of root.querySelectorAll(`[${SIZED}]`)) {
    for (const a of (el.getAttribute(SIZED) ?? "").split(" ")) el.removeAttribute(a);
    el.removeAttribute(SIZED);
  }
}

function layout(html: string, options: PaginateOptions, sizes: Sizes): string[] {
  const box = pageBox(options.pageSize ?? DEFAULT_PAGE_WIDTH, options.aspect);
  // A page off screen, in a shadow root so the page's styles touch nothing else.
  const host = document.createElement("div");
  host.style.cssText = "position:absolute;left:-100000px;top:0;visibility:hidden;pointer-events:none;";
  document.body.append(host);
  const shadow = host.attachShadow({ mode: "open" });
  const style = document.createElement("style");
  style.textContent = `${pageCss(box, "#000", options.style)}\n[${GONE}] { display: none !important; }`;
  const pageEl = document.createElement("div");
  pageEl.className = "b3-page b3-recto";
  pageEl.lang = options.lang ?? defaultLang();
  const rtl = options.dir === "rtl";
  if (rtl) pageEl.dir = "rtl";
  const body = document.createElement("div");
  body.className = "b3-body";
  pageEl.append(body);
  shadow.append(style, pageEl);
  const limit = () => body.getBoundingClientRect().top + box.blockHeight - SAFETY;
  const fits = () => {
    const last = body.lastElementChild;
    return !last || last.getBoundingClientRect().bottom <= limit();
  };

  const source = document.createElement("template");
  source.innerHTML = html;
  sizeImages(source.content, sizes);
  const queue: Node[] = [];
  for (const node of source.content.childNodes) {
    if (node.nodeType === Node.ELEMENT_NODE) queue.push(node);
    else if (node.nodeType === Node.TEXT_NODE && node.textContent?.trim()) {
      const p = document.createElement("p");
      p.textContent = node.textContent.trim();
      queue.push(p);
    }
  }

  const pages: string[] = [];
  const finish = () => {
    // A heading at the foot goes over with what follows it.
    const carry: Element[] = [];
    // (Each comes off as it is taken: left on, the same heading would be taken again for ever.)
    for (let last = body.lastElementChild; body.childElementCount > 1 && last && HEADING.test(last.tagName); last = body.lastElementChild) {
      carry.unshift(last);
      last.remove();
    }
    unmark(body);
    pages.push(body.innerHTML);
    body.replaceChildren();
    queue.unshift(...carry);
  };

  try {
    while (queue.length) {
      const node = queue.shift() as Element;
      body.append(node);
      const brk = getComputedStyle(node).breakBefore;
      if (body.childElementCount > 1 && /^(page|left|right|recto|verso)$/.test(brk)) {
        node.remove();
        queue.unshift(node);
        finish();
        continue;
      }
      if (body.childElementCount === 1) {
        // Starting a page: on the side the block asks for, with a blank page between if needed.
        const n = pages.length + 1;
        const wantRecto = brk === (rtl ? "left" : "right") || brk === "recto";
        const wantVerso = brk === (rtl ? "right" : "left") || brk === "verso";
        if ((wantRecto && !isRecto(n)) || (wantVerso && isRecto(n))) {
          pages.push("");
          // The blank page is a verso or recto in its turn; this page is now the other side.
        }
      }
      if (fits()) continue;
      node.remove();
      const [head, tail] = split(node, body, fits);
      if (head) {
        body.append(head);
        if (tail) queue.unshift(tail);
        finish();
      } else if (body.childElementCount > 0) {
        // Nothing of it fits under what is here: it starts the next page (after a heading carried
        // over with it).
        queue.unshift(node);
        finish();
      } else {
        // Too big for a page on its own (an image, an unbreakable word): it goes alone, clipped.
        body.append(node);
        finish();
      }
    }
    if (body.childElementCount) finish();
  } finally {
    host.remove();
  }
  return pages;
}

/**
 * Splits `el` between words where the most of it fits at the foot of `body`: the part that fits
 * and the rest (marked as a continuation), or no head when not even a word fits.
 */
function split(el: Element, body: HTMLElement, fits: () => boolean): [Element | null, Element | null] {
  // Word boundaries: the end of each run of whitespace in its text.
  const cuts: [Text, number][] = [];
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let t = walker.nextNode() as Text | null; t; t = walker.nextNode() as Text | null) {
    const text = t.data;
    for (let i = 1; i < text.length; i++) if (/\s/.test(text[i - 1]) && !/\s/.test(text[i])) cuts.push([t, i]);
  }
  const part = (at: [Text, number], before: boolean) => {
    const range = document.createRange();
    if (before) {
      range.setStart(el, 0);
      range.setEnd(at[0], at[1]);
    } else {
      range.setStart(at[0], at[1]);
      range.setEnd(el, el.childNodes.length);
    }
    const out = el.cloneNode(false) as Element;
    out.append(range.cloneContents());
    return out;
  };
  // The most words that fit: binary search over the cuts.
  let lo = 0;
  let hi = cuts.length;
  let best: Element | null = null;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    const head = part(cuts[mid - 1], true);
    body.append(head);
    const ok = fits();
    head.remove();
    if (ok) {
      lo = mid;
      best = head;
    } else hi = mid - 1;
  }
  if (!best || lo === 0) return [null, null];
  const tail = part(cuts[lo - 1], false);
  tail.classList.add("b3-cont");
  return [best, tail];
}
