import { leavesFor, resolveContent, type BookContent, type BookLink, type Content } from "./content.ts";
import { DEFAULT_DESIGN, DEFAULT_PARAMS, designArray, designParts, paramsArray, STRIP_DID, STRIP_GOING, STRIP_OUT, type Design, type Params } from "./model.ts";
import { lookOf, mount, type Backend, type Mounted } from "./mount.ts";

export type { Backend } from "./mount.ts";

/** A design whose leaf count holds the content's pages when it gives pages and the design no count. */
export function contentDesign(c: Content, d: Partial<Design> = {}): Design {
  const fit = c.pages && d.leaves == null ? { leaves: leavesFor(c.pages.length) } : {};
  return { ...DEFAULT_DESIGN, ...d, ...fit };
}

/** What `snapshot()` makes. */
export interface SnapshotOptions {
  /** Its width in pixels (default: the canvas's, in device pixels; never more); the height keeps the canvas's proportions. */
  width?: number;
  /** The image type, as `canvas.toBlob` takes it (default `image/png`; `image/webp` and `image/jpeg` are smaller). */
  type?: string;
  /** 0…1, for a lossy type. */
  quality?: number;
}

/** The next frame as an image (see `Book.snapshot`). */
export async function snapshotOf(m: Mounted, o: SnapshotOptions = {}): Promise<Blob> {
  const c = await m.snapshot(o.width);
  return new Promise((resolve, reject) =>
    c.toBlob((b) => (b ? resolve(b) : reject(new Error(`books3d: can't encode ${o.type ?? "image/png"}`))), o.type ?? "image/png", o.quality),
  );
}

/**
 * A book's options: its content (`title`, `author`, `pages`, see `BookContent`), its look and its
 * feel. With `pages` and no `design.leaves`, the book has as many leaves as the pages need.
 */
export interface BookOptions extends BookContent {
  design?: Partial<Design>;
  params?: Partial<Params>;
  /** Which build to run. `auto` (the default) takes WebGPU when the browser has a usable adapter. */
  backend?: Backend | "auto";
  /**
   * Largest device-pixel ratio to render at. `auto` (the default): 2, or up to the screen's own (at
   * most 3) while the canvas is small enough that its device pixels stay under 1.3 million, so a
   * small book on a 3× phone is drawn at the screen's pixels and a full-screen one is not.
   */
  maxDpr?: number | "auto";
  /** Read mode for phones: open, one page at a time, panned and pinched by touch; hold or swipe past the edge to turn. `auto` (the default) on a coarse pointer under 700 px wide. */
  readMode?: boolean | "auto";
  /** Paper and board sounds, made in the browser (off by default): a rustle as a leaf turns, a settle as it lands, a riffle as leaves go over together, a thump as the boards shut or open. They start at the first press or key after being turned on. */
  sound?: boolean;
  /** Called when the open page changes (leaves on the left). */
  onPage?: (page: number) => void;
  /** Called when the book starts to open (`true`) or close. */
  onOpen?: (open: boolean) => void;
  /**
   * Whether the book opens (default `true`). `false` keeps it a closed book: it leans after the
   * pointer, catches the light and turns over in the hand, but a click, Enter or `open()` leaves it
   * shut (and `design.open` is taken as `false`), and read mode is off. Its pages are never drawn.
   */
  openable?: boolean;
  /** A click or tap on the closed book (not a drag that turns it), or Enter while it has focus: a book that doesn't open can be a link. */
  onClick?: () => void;
  /**
   * Whether the links in the open pages' HTML can be pressed (default `true`). A press on one follows
   * it rather than turning the page; the words of the link under the pointer are washed
   * (`--books3d-link-hover`, a CSS colour, inherited from the canvas's parent), as the link the
   * keyboard has reached in the book's text for assistive technology is (`--books3d-link-focus`). A
   * link to `#id` where a page holds that id turns the book to that page; the rest go where links go.
   */
  links?: boolean;
  /** Called as a link on a page is followed: `link.event.preventDefault()` to handle it yourself. */
  onLink?: (link: BookLink) => void;
}

/** A book on a canvas (`createBook`): what it shows, and how to turn, open, change and snapshot it. */
export interface Book {
  readonly canvas: HTMLCanvasElement;
  readonly backend: Backend;
  /** Leaves on the left: the page the book is open at. */
  readonly page: number;
  /** Whether the book is open (or opening). */
  readonly isOpen: boolean;
  /** Opens the closed book: the front board swings over, then the pages follow. */
  open(): void;
  /** Closes it again. */
  close(): void;
  /** Turns a page forward (`dir` 1) or back (-1). Returns whether one turns. */
  flip(dir: 1 | -1): boolean;
  next(): boolean;
  prev(): boolean;
  /** Goes to a page (leaves on the left): more than three leaves away, they turn over together. Returns whether it changes. */
  goTo(page: number): boolean;
  /** A spiral book's left-hand side folded all the way round behind it (`true`, the default), or back. Returns whether it moves. */
  fold(folded?: boolean): boolean;
  /**
   * An accordion's strip pulled out of its boards and laid flat (`true`, the default; a shut book
   * opens first), unfolding from the open spread into a frieze between its boards, a few panels
   * across; or folded back in (`false`). Out, a drag or the arrow keys move along it and the wheel, a
   * pinch or + and − zoom. Dragging the board past its last panel on to the left, or turning on past
   * the last page, pulls it out too. Returns whether that changes anything.
   */
  unfold(out?: boolean): boolean;
  /**
   * Turns the closed book round in the hand, `turns` whole times (default 1; negative: the spine
   * comes round first) over `ms` (default 800), easing off and home and landing facing forward, its
   * boards parting a little as it goes: `flap` (0 to 1, default 0.15) of what a fling at that speed
   * would open them (1: as far). With reduced motion it is at once. Returns whether it turns (not
   * open, and not before the engine's code for it has loaded, which a shut book asks for at once). A
   * press takes it from wherever it has got to.
   */
  spin(turns?: number, ms?: number, flap?: number): boolean;
  /** Turns an accordion's strip, pulled out, over about its long axis to its other face (`BookContent.reverse`, each panel's back in its place), or back. Returns whether it turns. */
  turnOver(): boolean;
  /** Whether an accordion's strip is pulled out (or on its way). */
  readonly unfolded: boolean;
  setParams(p: Partial<Params>): void;
  /** Read mode on or off. */
  setReadMode(on: boolean): void;
  /** Sound on or off. */
  setSound(on: boolean): void;
  setDesign(d: Partial<Design>): void;
  /** New content. With `pages`, the book takes as many leaves as they need. */
  setContent(c: BookContent): void;
  /**
   * The book as it shows: the next frame, drawn as usual (a book at rest draws one more), copied and
   * encoded as an image, transparent where the page behind the canvas shows through. A moving cover
   * is caught at the frame it is on. It costs nothing until it is called; it rejects if the book is
   * destroyed first or the GPU fails.
   */
  snapshot(options?: SnapshotOptions): Promise<Blob>;
  destroy(): void;
}

/**
 * Puts a book on `canvas`, open or closed. The canvas keeps its CSS size and a transparent background
 * (the page behind it shows through); the book renders at its device pixels (up to `maxDpr`), draws
 * only while something moves, opens with a click or Enter, turns pages by drag, click or arrow keys,
 * and closes with Escape.
 */
export async function createBook(canvas: HTMLCanvasElement, options: BookOptions = {}): Promise<Book> {
  let content = resolveContent(options, options.design?.aspect, options.design?.bound === "top");
  const shut = options.openable === false ? { open: false } : {};
  let design = { ...contentDesign(content, options.design), ...shut };
  let params: Params = { ...DEFAULT_PARAMS, ...options.params };
  const m = await mount(canvas, {
    designs: designArray(design, content.dir === "rtl", content.pages?.length),
    contents: [content],
    looks: [lookOf(design)],
    params: paramsArray(params),

    selected: 0,
    backend: options.backend,
    maxDpr: options.maxDpr,
    readMode: options.readMode,
    sound: options.sound,
    onPage: options.onPage,
    onOpen: options.onOpen,
    openable: options.openable,
    onClick: options.onClick,
    links: options.links,
    onLink: options.onLink,
  });
  const act = <T>(f: () => T): T => {
    const r = f();
    m.sync();
    m.wake();
    return r;
  };
  const book: Book = {
    get canvas() {
      return m.canvas;
    },
    backend: m.backend,
    get page() {
      return m.page;
    },
    get isOpen() {
      return m.isOpen;
    },
    open: () => act(() => m.view.set_open(true)),
    close: () => act(() => m.view.set_open(false)),
    flip: (dir) => act(() => m.view.flip(dir)),
    next: () => book.flip(1),
    prev: () => book.flip(-1),
    goTo: (p) => act(() => m.view.go_to(Math.max(0, Math.round(p)))),
    fold: (folded = true) => act(() => m.view.fold(folded)),
    unfold: (out = true) => act(() => (m.view.strip(1, out ? 1 : 0, 0) & STRIP_DID) !== 0),
    turnOver: () => act(() => (m.view.strip(2, 0, 0) & STRIP_DID) !== 0),
    // (No pointer: the pointer export's kind 5 is a turn asked for, `x` turns over `y` seconds, its
    // boards flapping `t` of a fling's flap.)
    spin: (turns = 1, ms = 800, flap = 0.15) => act(() => m.view.pointer(5, turns, ms / 1000, flap, false, 0)),
    get unfolded() {
      return (m.view.strip(0, 0, 0) & (STRIP_OUT | STRIP_GOING)) !== 0;
    },
    setParams(p) {
      params = { ...params, ...p };
      act(() => m.view.set_params(paramsArray(params)));
    },
    setDesign(d) {
      const was = design;
      design = { ...design, ...d, ...shut };
      const next = design;
      const apply = () => {
        if (design !== next) return; // a later design is on its way
        act(() => m.view.set_design(designArray(next, content.dir === "rtl", content.pages?.length)));
        // A page of another shape: its pages are laid out again.
        if (next.aspect !== content.aspect || (next.bound === "top") !== content.top) content = { ...content, aspect: next.aspect, top: next.bound === "top" };
        // New colours, thickness or shape: the pages' ink, and the cover drawn again (its spine's width changes with the thickness, its boards' with the shape).
        if ((["ink", "cover", "accent", "thickness", "aspect", "jacket", "bound"] as const).some((k) => next[k] !== was[k]))
          m.setContent(0, content, lookOf(next));
      };
      // A zine, another binding and the details wait for their parts of the engine; a closed book starts loading its hand.
      if (!next.open) void m.need("spin").then(m.wake, () => {});
      const parts = designParts(designArray(next), 0);
      if (parts.length) Promise.all(parts.map((p) => m.need(p))).then(apply, (e: unknown) => console.error(`books3d: ${(e as Error)?.message ?? e}`));
      else apply();
    },
    setContent(c) {
      const dir = content.dir;
      content = resolveContent(c, design.aspect, design.bound === "top");
      if (content.pages) book.setDesign({ leaves: leavesFor(content.pages.length) });
      else if (content.dir !== dir) book.setDesign({});
      m.setContent(0, content, lookOf(design));
    },
    setReadMode: (on) => m.setReadMode(on),
    setSound: (on) => m.setSound(on),
    snapshot: (o) => snapshotOf(m, o),
    destroy: () => m.destroy(),
  };
  return book;
}
