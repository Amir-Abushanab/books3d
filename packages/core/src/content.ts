/**
 * What a book says: its title and author, and its pages. Page content is HTML written by the book's
 * author (trusted: it is drawn into the page images and put in the page's DOM as it is, unsanitized),
 * or plain text.
 */

import type { Cover } from "./covers.ts";
import { DEFAULT_ASPECT, DEFAULT_PAGE_WIDTH, defaultLang, escapeHtml } from "./page.ts";

/** One page: HTML (trusted author markup), `{ text }` for plain text, or nothing for a blank page. */
export type PageContent = string | { html: string } | { text: string } | null | undefined;

/**
 * A font the page images use. Pages are drawn from SVG images, which can't reach the document's web
 * fonts: each is fetched and embedded as a data URL (and added to the document for the paginator and
 * the page text). System fonts need nothing.
 */
export interface PageFont {
  family: string;
  /** Same-origin, or served with CORS. */
  url: string;
  weight?: string;
  style?: string;
}

/** What a book says: its title and author, its pages (or a text to paginate), their style and fonts, and its cover art. */
export interface BookContent {
  /** Stamped on the front board and the spine (unless `coverArt` has art of its own), and the book's name for screen readers. */
  title?: string;
  author?: string;
  /** The book's own cover: its art, foil, gloss and emboss, and the material of its case (see `Cover`). */
  coverArt?: Cover;
  /**
   * The pages, two to a leaf (the front and back of each leaf after the front endpaper), from page 1.
   * Given at all, pages without content are blank paper; without any, the book shows placeholder
   * art. `paginate()` splits a long text into pages.
   */
  pages?: PageContent[];
  /**
   * An accordion's other face (`binding: "accordion"`): the strip's reverse, panel by panel, `reverse[i]`
   * the back of page `i + 1` (blank where it is missing). Turning reads `pages`; these show when the
   * strip is pulled out flat (`Book.unfold()`) and turned over (`Book.turnOver()`).
   */
  reverse?: PageContent[];
  /** CSS added to every page's stylesheet (`.b3-page`, `.b3-body`, `.b3-head`, `.b3-folio`, and your content). */
  pageStyle?: string;
  /** The width pages are laid out at, in CSS pixels (default 528); the height follows the page's proportions. Pass the same to `paginate()`. */
  pageSize?: number;
  fonts?: PageFont[];
  /** The language of the text (a BCP 47 tag), which its words are hyphenated in: the document's (`<html lang>`) by default, else English. Pass the same to `paginate()`. */
  lang?: string;
  /**
   * The direction the book reads in (default `ltr`). A right-to-left book (Arabic, Hebrew, Persian,
   * Urdu…) is bound on the right and turns from left to right: page 1 is on the left of its spread,
   * the margins, running heads and folios are mirrored, its text is set `dir="rtl"`, and ArrowLeft
   * turns forward. Pass the same to `paginate()`.
   */
  dir?: "ltr" | "rtl";
}

/** A book's content, ready to draw. */
export interface Content {
  title: string;
  author: string;
  cover: Cover | null;
  /** The pages' HTML ("" for blank), or null for the placeholder art. */
  pages: string[] | null;
  /** An accordion's reverse, panel by panel ("" for blank), or null. */
  reverse: string[] | null;
  pageStyle: string;
  pageSize: number;
  fonts: PageFont[];
  lang: string;
  dir: "ltr" | "rtl";
  /** The page's width over its height (the design's `aspect`), as the reader sees it. */
  aspect: number;
  /** Bound along the top (the design's `bound`): its page images go in turned a quarter round. */
  top: boolean;
}

export function textHtml(text: string): string {
  return text
    .split(/\n\s*\n/)
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => `<p>${escapeHtml(p).replace(/\n/g, "<br>")}</p>`)
    .join("");
}

function pageHtml(p: PageContent): string {
  if (p == null) return "";
  if (typeof p === "string") return p;
  return "html" in p ? p.html : textHtml(p.text);
}

export function resolveContent(c: BookContent, aspect = DEFAULT_ASPECT, top = false): Content {
  return {
    title: c.title?.trim() ?? "",
    author: c.author?.trim() ?? "",
    cover: c.coverArt ?? null,
    pages: c.pages ? c.pages.map(pageHtml) : null,
    reverse: c.reverse ? c.reverse.map(pageHtml) : null,
    pageStyle: c.pageStyle ?? "",
    pageSize: c.pageSize ?? DEFAULT_PAGE_WIDTH,
    fonts: c.fonts ?? [],
    lang: c.lang ?? defaultLang(),
    dir: c.dir === "rtl" ? "rtl" : "ltr",
    aspect,
    top,
  };
}

/** Leaves that hold `pages` pages, with an endpaper either side (at least 4). */
export function leavesFor(pages: number): number {
  return Math.max(4, Math.ceil(pages / 2) + 2);
}

/**
 * The pages the engine draws, by number from 1: the pages, then (an accordion's) its reverse after
 * every page its leaves hold, panel `k`'s back as page `pageCount(leaves) + k + 1`.
 */
export function drawnPages(c: Content): string[] | null {
  if (!c.pages || !c.reverse) return c.pages;
  const slots = pageCount(leavesFor(c.pages.length));
  return [...c.pages, ...Array.from({ length: slots - c.pages.length }, () => ""), ...c.reverse.slice(0, slots)];
}

/** Pages a book of `leaves` leaves holds between its endpapers. */
export function pageCount(leaves: number): number {
  return Math.max(0, 2 * (leaves - 2));
}

/** The pages (from 1) a book open at `split` (leaves on the left) shows: the left one's back, the right one's front. */
export function spread(split: number, leaves: number): { left?: number; right?: number } {
  const out: { left?: number; right?: number } = {};
  if (split >= 2 && split <= leaves - 1) out.left = 2 * split - 2;
  if (split >= 1 && split <= leaves - 2) out.right = 2 * split - 1;
  return out;
}

/** Where a book opens to show page `page` (from 1): the split whose spread holds it (`spread`'s inverse). */
export function splitOf(page: number): number {
  return Math.floor(page / 2) + 1;
}

/**
 * A link on one of a book's pages, followed: pressed on the page, or reached by the keyboard in the
 * text beside the canvas and activated there.
 */
export interface BookLink {
  /** Its `href`, as written in the page's HTML. */
  href: string;
  /** Where it goes, resolved against the document. */
  url: string;
  /** The page it is on (from 1). */
  page: number;
  /**
   * The click. `preventDefault()` keeps the browser from following the link (and the book from
   * turning to its target, where it is on another page): the link is yours to handle.
   */
  event: MouseEvent;
}

/** The page (from 1) holding an element with the id `id`, or null: where a link to `#id` goes in the book. */
export function pageWithId(pages: readonly string[] | null, id: string): number | null {
  if (!pages || !id) return null;
  const quoted = id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const re = new RegExp(`\\sid\\s*=\\s*(?:"${quoted}"|'${quoted}'|${quoted}(?=[\\s/>]))`);
  const i = pages.findIndex((html) => re.test(html));
  return i < 0 ? null : i + 1;
}

/** Where a book open at `split` is, in words: "pages 12–13 of 240", "page 1 of 240", or at an endpaper. */
export function spreadText(split: number, leaves: number): string {
  const { left, right } = spread(split, leaves);
  const total = pageCount(leaves);
  if (left != null && right != null) return `pages ${left}–${right} of ${total}`;
  if (left != null || right != null) return `page ${left ?? right} of ${total}`;
  return split <= 0 ? "the front endpaper" : "the back endpaper";
}
