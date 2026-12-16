/**
 * What assistive technology gets of the book: the canvas's label (concise, with the title and where
 * it is open), its description (how to work it, read once), a polite live region that announces a
 * turn once it has settled, and the open spread's text as real HTML beside the canvas (visually
 * hidden, not `display: none`), which screen readers read and find-in-page and copy reach.
 */

import { spread, spreadText, type Content } from "./content.ts";
import type { ShelfScene } from "./model.ts";

/** What the book on the canvas is showing. */
export interface ReadState {
  /** The book in hand (a shelf's index; 0 for a single book). */
  selected: number;
  open: boolean;
  /** Leaves on the left. */
  split: number;
}

/** What the announcements and labels need to know about the books. */
export interface Books {
  /** Books on the shelf, or 0 for a single book; and the shelf's scene. */
  shelf: number;
  scene?: ShelfScene;
  /** A book's title ("" when it has none). */
  name(i: number): string;
  leaves(i: number): number;
}

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** The canvas's label: "Built to Last, book. Open at pages 12–13 of 240." */
export function label(s: ReadState, b: Books): string {
  const name = b.name(s.selected);
  const book = name ? `${name}, book` : "Book";
  if (s.open) return `${book}. Open at ${spreadText(s.split, b.leaves(s.selected))}.`;
  if (b.shelf > 0) return `${SHELF_NAMES[b.scene ?? "row"]} of ${b.shelf} books. In hand: ${which(s.selected, b)}, closed.`;
  return `${book}. Closed.`;
}

/** A shelf's book: "Built to Last, 3 of 8" (or "Book 3 of 8"). */
function which(i: number, b: Books): string {
  const name = b.name(i);
  return name ? `${name}, ${i + 1} of ${b.shelf}` : `Book ${i + 1} of ${b.shelf}`;
}

/** What a shelf of each scene is called. */
const SHELF_NAMES: Record<ShelfScene, string> = { row: "Bookshelf", stack: "Stack", crate: "Crate", spiral: "Spiral bookcase", babel: "Library shelf" };

/** How each scene steps through its books. */
const STEPS: Record<ShelfScene, string> = {
  row: "Left and right arrow keys step along the shelf",
  stack: "The arrow keys step up through the stack, pile by pile; drag up or down to move through it",
  crate: "The arrow keys flip through the crate; drag down to flip forward, or pull the book in hand up to take it out",
  spiral: "Left and right arrow keys turn the bookcase round to the next book",
  babel: "Left and right arrow keys step along the shelf",
};

/** How to work it (the canvas's description, read once rather than on every change): a single book, or a shelf of a scene. */
export function instructions(shelf: ShelfScene | null, openable: boolean, thumbs = false, strip = false): string {
  if (!openable) return shelf ? `${STEPS[shelf]}; drag a book to turn it over.` : "Drag the book to turn it over.";
  const open = "Click or press Enter to open the book; drag it to turn it over.";
  const read = "Open, drag a page or press the arrow keys or Page Up and Page Down to turn; Home and End go to the first and last pages; Escape closes it.";
  const tabs = thumbs ? " A section's letter, or a click on its tab in the fore-edge, goes to it." : "";
  const pull = strip
    ? " Turning on past the last page pulls the folded strip out flat: drag it or press the arrow keys to move along it, use the wheel, a pinch or the plus and minus keys to zoom, press Enter or click to turn it over, and Escape to fold it back."
    : "";
  return shelf ? `${STEPS[shelf]}. ${open} ${read}${tabs}${pull}` : `${open} ${read}${tabs}${pull}`;
}

/**
 * What to announce when the state settles at `next` after `prev`: a new book picked from the shelf
 * ("Built to Last, 3 of 8"), the book opened or closed, or the pages it is open at. Null when there
 * is nothing new to say.
 */
export function announcement(prev: ReadState, next: ReadState, b: Books): string | null {
  if (b.shelf > 0 && next.selected !== prev.selected) {
    const picked = which(next.selected, b);
    return next.open ? `${picked}. Opened at ${spreadText(next.split, b.leaves(next.selected))}` : picked;
  }
  if (next.open !== prev.open) return next.open ? `Opened at ${spreadText(next.split, b.leaves(next.selected))}` : "Closed";
  if (next.open && next.split !== prev.split) return capital(spreadText(next.split, b.leaves(next.selected)));
  return null;
}

/**
 * Says each settled change once. `change()` records the latest state; `due()` says whether to
 * speak now: after the state has held for `quiet` ms with the book at rest, or for `most` ms even
 * if it is still moving. A chunk turn, or an arrow key held down, is announced once, at its end;
 * coming back to where it started says nothing.
 */
export class Announcer {
  private spoken: ReadState;
  private latest: ReadState;
  private changedAt = Number.NEGATIVE_INFINITY;
  private pending = false;

  constructor(
    start: ReadState,
    private readonly quiet = 350,
    private readonly most = 1500,
  ) {
    this.spoken = { ...start };
    this.latest = { ...start };
  }

  /** The state now, at `now` ms. */
  change(s: ReadState, now: number): void {
    if (s.selected === this.latest.selected && s.open === this.latest.open && s.split === this.latest.split) return;
    this.latest = { ...s };
    this.changedAt = now;
    this.pending = true;
  }

  /** When it could next be due (ms), if something is waiting. */
  nextCheck(): number | null {
    return this.pending ? this.changedAt + this.quiet : null;
  }

  /**
   * At `now` ms, with the book at rest or not: null if it isn't time yet (or nothing changed), else
   * the settled change and what to say about it (`text` null when it came back to where it was).
   */
  due(now: number, resting: boolean, b: Books): { text: string | null } | null {
    if (!this.pending) return null;
    const held = now - this.changedAt;
    if (held < this.quiet || (!resting && held < this.most)) return null;
    this.pending = false;
    const text = announcement(this.spoken, this.latest, b);
    this.spoken = { ...this.latest };
    return { text };
  }
}

/** Hidden from sight, not from assistive technology or find-in-page. */
const HIDDEN = "position:absolute;width:1px;height:1px;margin:-1px;padding:0;border:0;overflow:hidden;clip-path:inset(50%);";

let ids = 0;

/** The elements beside the canvas: its description, the live region and the open spread's text. */
export class Mirror {
  readonly root: HTMLDivElement;
  private readonly status: HTMLDivElement;
  private readonly article: HTMLElement;
  private readonly description: HTMLParagraphElement;
  private shown = "";

  /** `thumbs`: the book has a thumb index, whose sections a letter key goes to; `strip`: an accordion, whose strip pulls out. */
  constructor(canvas: HTMLCanvasElement, shelf: ShelfScene | null, openable = true, thumbs = false, strip = false) {
    const id = `books3d-${++ids}`;
    this.root = document.createElement("div");
    this.root.dataset.books3dText = "";
    this.root.style.cssText = HIDDEN;
    this.description = document.createElement("p");
    this.description.id = `${id}-how`;
    this.description.textContent = instructions(shelf, openable, thumbs, strip);
    this.status = document.createElement("div");
    this.status.setAttribute("role", "status");
    this.status.setAttribute("aria-live", "polite");
    this.status.setAttribute("aria-atomic", "true");
    this.article = document.createElement("article");
    this.article.id = `${id}-text`;
    this.root.append(this.description, this.status, this.article);
    canvas.after(this.root);
    canvas.setAttribute("aria-describedby", this.description.id);
  }

  announce(text: string): void {
    this.status.textContent = text;
  }

  /**
   * The open spread as an article: the title as its heading, then each page with content in a
   * region labelled "Page N", holding the same HTML its page image was drawn from. Closed, or with
   * placeholder pages, the article holds just the title.
   */
  show(c: Content, s: ReadState, leaves: number): void {
    const pages: [number, string][] = [];
    if (s.open && c.pages) {
      const { left, right } = spread(s.split, leaves);
      for (const n of [left, right]) {
        const html = n == null ? "" : (c.pages[n - 1] ?? "");
        if (n != null && html.trim()) pages.push([n, html]);
      }
    }
    const key = `${c.lang}\u0000${c.dir}\u0000${c.title}\u0000${c.author}\u0000${pages.map(([n, h]) => `${n}\u0000${h}`).join("\u0000")}`;
    if (key === this.shown) return;
    this.shown = key;
    const parts: Node[] = [];
    if (c.title) {
      const h = document.createElement("h2");
      h.textContent = c.title;
      parts.push(h);
    }
    if (c.author) {
      const p = document.createElement("p");
      p.textContent = c.author;
      parts.push(p);
    }
    for (const [n, html] of pages) {
      const section = document.createElement("section");
      section.setAttribute("aria-label", `Page ${n}`);
      section.dataset.books3dPage = String(n);
      // Trusted author content, as given (see BookContent).
      section.innerHTML = html;
      parts.push(section);
    }
    this.article.replaceChildren(...parts);
    this.article.lang = c.lang;
    this.article.dir = c.dir;
    this.status.dir = c.dir;
    if (c.title) this.article.setAttribute("aria-label", c.title);
    else this.article.removeAttribute("aria-label");
  }

  destroy(canvas: HTMLCanvasElement): void {
    canvas.removeAttribute("aria-describedby");
    this.root.remove();
  }
}

/** A focus ring on the canvas for keyboard users (once per document; authors' own rules win). */
export function focusRing(): void {
  if (document.querySelector("style[data-books3d]")) return;
  const style = document.createElement("style");
  style.dataset.books3d = "";
  style.textContent = ":where(canvas[data-books3d]:focus-visible) { outline: 2px solid Highlight; outline-offset: -2px; }";
  document.head.append(style);
}
