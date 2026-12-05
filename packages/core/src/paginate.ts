/**
 * Splits a long HTML text into pages, measured in the page's own type block: blocks are laid on
 * a page until the next one doesn't fit, which is split between words (its continuation carries
 * `class="b3-cont"`, so it isn't indented again). A heading isn't left at the foot of a page, and a
 * block whose style says `break-before: page` (or `right`, `recto`, `left`, `verso`) starts a new page
 * (on that side, with a blank page between if needed).
 */

import { DEFAULT_PAGE_WIDTH, defaultLang, isRecto, pageBox, pageCss } from "./page.ts";

export interface PaginateOptions {
  /** The width pages are laid out at, in CSS pixels (the book's `pageSize`; default 528). */
  pageSize?: number;
  /** CSS added to the page stylesheet (the book's `pageStyle`). */
  style?: string;
  /** The text's language, which its words are hyphenated in (the book's `lang`; default the document's, else English). */
  lang?: string;
}

/** Room left at the foot when measuring, so a page drawn as an image never loses its last line. */
const SAFETY = 2;

const HEADING = /^H[1-6]$/;

/**
 * `html` split into pages (each page's HTML, for a book's `pages`), from page 1. Runs in the browser,
 * after the fonts the pages use have loaded (`await document.fonts.ready`), because it measures text.
 */
export function paginate(html: string, options: PaginateOptions = {}): string[] {
  const box = pageBox(options.pageSize ?? DEFAULT_PAGE_WIDTH);
  // A page off screen, in a shadow root so the page's styles touch nothing else.
  const host = document.createElement("div");
  host.style.cssText = "position:absolute;left:-100000px;top:0;visibility:hidden;pointer-events:none;";
  document.body.append(host);
  const shadow = host.attachShadow({ mode: "open" });
  const style = document.createElement("style");
  style.textContent = pageCss(box, "#000", options.style);
  const pageEl = document.createElement("div");
  pageEl.className = "b3-page b3-recto";
  pageEl.lang = options.lang ?? defaultLang();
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
    while (body.childElementCount > 1 && body.lastElementChild && HEADING.test(body.lastElementChild.tagName)) carry.unshift(body.lastElementChild);
    for (const n of carry) n.remove();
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
        finish();
        queue.unshift(node);
        continue;
      }
      if (body.childElementCount === 1) {
        // Starting a page: on the side the block asks for, with a blank page between if needed.
        const n = pages.length + 1;
        const wantRecto = brk === "right" || brk === "recto";
        const wantVerso = brk === "left" || brk === "verso";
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
        // Nothing of it fits under what is here: it starts the next page.
        finish();
        queue.unshift(node);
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
