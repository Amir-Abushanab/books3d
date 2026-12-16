import { contentDesign, snapshotOf, type SnapshotOptions } from "./book.ts";
import { resolveContent, type BookContent, type BookLink } from "./content.ts";
import type { Cover } from "./covers.ts";
import { DEFAULT_PARAMS, designArray, paramsArray, sceneOf, type Design, type Params, type ShelfScene } from "./model.ts";
import { lookOf, mount, type Backend } from "./mount.ts";

/** A book on the shelf: its look, and its content (`title`, `author`, `pages`). */
export type ShelfBook = Partial<Design> & BookContent;

/** What `createShelf` puts on the shelf, and how it starts. */
export interface ShelfOptions {
  /** The books on the shelf, left to right. */
  books: ShelfBook[];
  /** The one in hand at the start (default 0). */
  selected?: number;
  /** How the books are laid out (see `ShelfScene`): `row` (the default), `stack`, `crate`, `spiral` or `babel`. An unknown one is the row; to change it, destroy the shelf and create it again. */
  scene?: ShelfScene;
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
  /** Called when another book is picked. */
  onSelect?: (index: number) => void;
  /** Called when the book in hand starts to open (`true`) or close. */
  onOpen?: (open: boolean) => void;
  /** Called when the book in hand's open page changes. */
  onPage?: (page: number) => void;
  /**
   * Whether the links in the open book's pages can be pressed (default `true`). A press on one follows
   * it rather than turning the page; the words of the link under the pointer are washed
   * (`--books3d-link-hover`, a CSS colour, inherited from the canvas's parent), as the link the
   * keyboard has reached in the book's text for assistive technology is (`--books3d-link-focus`). A
   * link to `#id` where a page holds that id turns the book to that page; the rest go where links go.
   */
  links?: boolean;
  /** Called as a link on a page is followed: `link.event.preventDefault()` to handle it yourself. */
  onLink?: (link: BookLink) => void;
}

/** A shelf of books on a canvas (`createShelf`): the one in hand, and how to step, pick, open and change them. */
export interface Shelf {
  readonly canvas: HTMLCanvasElement;
  readonly backend: Backend;
  /** The book in hand, and how many there are. */
  readonly selected: number;
  readonly count: number;
  /** How its books are laid out. */
  readonly scene: ShelfScene;
  /** The book in hand: whether it is open, and its page. */
  readonly isOpen: boolean;
  readonly page: number;
  /** Picks a book (only while the one in hand is closed, and not within 150 ms of the last step): it turns face-out as the row glides to it. Returns whether the selection changed. */
  select(index: number): boolean;
  /** Steps one book along: steps queue (three at most) and are taken from the next frame, one per 150 ms. Returns whether the step was taken in. */
  next(): boolean;
  prev(): boolean;
  open(): void;
  close(): void;
  flip(dir: 1 | -1): boolean;
  goTo(page: number): boolean;
  /** The book in hand, if spiral-bound: its left-hand side folded round behind it, or back (see `Book.fold`). */
  fold(folded?: boolean): boolean;
  setParams(p: Partial<Params>): void;
  /** Read mode on or off. */
  setReadMode(on: boolean): void;
  /** Sound on or off. */
  setSound(on: boolean): void;
  /** Gives book `index` another cover (`undefined`: its design colour with its title stamped), drawn afresh; nothing else on the shelf changes. */
  setCover(index: number, cover?: Cover): void;
  /** The shelf as it shows, as an image (see `Book.snapshot`). */
  snapshot(options?: SnapshotOptions): Promise<Blob>;
  destroy(): void;
}

/**
 * Puts a shelf of books on `canvas`: a row of spines across the view with the selected book turned
 * face-out in its place, or another of its scenes (`scene`). Drag the row (it moves under the mouse or
 * finger), use a sideways wheel or trackpad gesture, the arrow keys or `next()` / `prev()`; click a
 * spine to take that book, and click the face-out book to open it. A stack and a crate run up the
 * screen: drag, wheel and step them up and down; a crate's book in hand pulled up comes out to open.
 */
export async function createShelf(canvas: HTMLCanvasElement, options: ShelfOptions): Promise<Shelf> {
  const books: ShelfBook[] = options.books.length ? options.books : [{}];
  const contents = books.map((b) => resolveContent(b, b.aspect, b.bound === "top"));
  const designs = books.map((b, i) => ({ ...contentDesign(contents[i], designOf(b)), open: false }));
  let params: Params = { ...DEFAULT_PARAMS, ...options.params };
  const all = new Float32Array(designs.length * designArray({}).length);
  designs.forEach((d, i) => all.set(designArray(d, contents[i].dir === "rtl", contents[i].pages?.length), i * designArray({}).length));
  const looks = designs.map(lookOf);
  const scene = sceneOf(options.scene);
  const m = await mount(canvas, {
    designs: all,
    contents,
    looks,
    params: paramsArray(params),
    scene,
    selected: options.selected ?? 0,
    backend: options.backend,
    maxDpr: options.maxDpr,
    readMode: options.readMode,
    sound: options.sound,
    onPage: options.onPage,
    onOpen: options.onOpen,
    onSelect: options.onSelect,
    links: options.links,
    onLink: options.onLink,
  });
  const act = <T>(f: () => T): T => {
    const r = f();
    m.sync();
    m.wake();
    return r;
  };
  const shelf: Shelf = {
    get canvas() {
      return m.canvas;
    },
    backend: m.backend,
    get selected() {
      return m.selected;
    },
    count: designs.length,
    scene,
    get isOpen() {
      return m.isOpen;
    },
    get page() {
      return m.page;
    },
    select: (i) => act(() => m.view.select(Math.max(0, Math.round(i)))),
    next: () => act(() => m.view.step(1, false)),
    prev: () => act(() => m.view.step(-1, false)),
    open: () => act(() => m.view.set_open(true)),
    close: () => act(() => m.view.set_open(false)),
    flip: (dir) => act(() => m.view.flip(dir)),
    goTo: (p) => act(() => m.view.go_to(Math.max(0, Math.round(p)))),
    fold: (folded = true) => act(() => m.view.fold(folded)),
    setParams(p) {
      params = { ...params, ...p };
      act(() => m.view.set_params(paramsArray(params)));
    },
    setReadMode: (on) => m.setReadMode(on),
    setSound: (on) => m.setSound(on),
    setCover(index, cover) {
      const i = Math.round(index);
      if (!contents[i]) return;
      m.setContent(i, { ...contents[i], cover: cover ?? null }, looks[i]);
    },
    snapshot: (o) => snapshotOf(m, o),
    destroy: () => m.destroy(),
  };
  return shelf;
}

/** A shelf book's design fields (its content fields left out). */
function designOf(b: ShelfBook): Partial<Design> {
  const { title: _t, author: _a, coverArt: _c, pages: _p, pageStyle: _s, pageSize: _z, fonts: _f, lang: _l, dir: _d, ...design } = b;
  return design;
}
