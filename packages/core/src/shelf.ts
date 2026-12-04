import { DEFAULT_DESIGN, DEFAULT_PARAMS, designArray, paramsArray, type Design, type Params } from "./model.ts";
import { mount, type Backend } from "./mount.ts";

export interface ShelfOptions {
  /** The books on the shelf, left to right. */
  books: Partial<Design>[];
  /** The one in hand at the start (default 0). */
  selected?: number;
  params?: Partial<Params>;
  /** Which build to run. `auto` (the default) takes WebGPU when the browser has a usable adapter. */
  backend?: Backend | "auto";
  /** Largest device-pixel ratio to render at (default 2). */
  maxDpr?: number;
  /** Read mode for phones: open, one page at a time, panned and pinched by touch; hold or swipe past the edge to turn. `auto` (the default) on a coarse pointer under 700 px wide. */
  readMode?: boolean | "auto";
  /** Nudge the row once at the start, to show it moves. */
  hint?: boolean;
  /** Called when another book is picked. */
  onSelect?: (index: number) => void;
  /** Called when the book in hand starts to open (`true`) or close. */
  onOpen?: (open: boolean) => void;
  /** Called when the book in hand's open page changes. */
  onPage?: (page: number) => void;
}

export interface Shelf {
  readonly canvas: HTMLCanvasElement;
  readonly backend: Backend;
  /** The book in hand, and how many there are. */
  readonly selected: number;
  readonly count: number;
  /** The book in hand: whether it is open, and its page. */
  readonly isOpen: boolean;
  readonly page: number;
  /** Picks a book (only while the one in hand is closed). Returns whether the selection changed. */
  select(index: number): boolean;
  next(): boolean;
  prev(): boolean;
  /** Nudges the row out and back. */
  hint(): void;
  open(): void;
  close(): void;
  flip(dir: 1 | -1): boolean;
  goTo(page: number): boolean;
  setParams(p: Partial<Params>): void;
  /** Read mode on or off. */
  setReadMode(on: boolean): void;
  destroy(): void;
}

/**
 * Puts a shelf of books on `canvas`: a row of spines with one book out in front. Step along the row
 * with a sideways wheel or drag, a swipe, the arrow keys or `next()` / `prev()`; click a spine to
 * take that book; turn the one in hand by dragging it, and click it to open it.
 */
export async function createShelf(canvas: HTMLCanvasElement, options: ShelfOptions): Promise<Shelf> {
  const designs = (options.books.length ? options.books : [{}]).map((d) => ({ ...DEFAULT_DESIGN, ...d, open: false }) as Design);
  let params: Params = { ...DEFAULT_PARAMS, ...options.params };
  const all = new Float32Array(designs.length * designArray({}).length);
  designs.forEach((d, i) => all.set(designArray(d), i * designArray({}).length));
  const m = await mount(canvas, {
    designs: all,
    params: paramsArray(params),
    shelf: true,
    selected: options.selected ?? 0,
    backend: options.backend,
    maxDpr: options.maxDpr,
    readMode: options.readMode,
    label: (s) =>
      s.isOpen
        ? `Book ${s.selected + 1} of ${designs.length}, open at leaf ${s.page}. Escape closes it.`
        : `Bookshelf: book ${s.selected + 1} of ${designs.length} in hand. Arrow keys step along the shelf; Enter opens the book.`,
    onPage: options.onPage,
    onOpen: options.onOpen,
    onSelect: options.onSelect,
  });
  const act = <T>(f: () => T): T => {
    const r = f();
    m.sync();
    m.wake();
    return r;
  };
  if (options.hint) act(() => m.view.hint());
  const shelf: Shelf = {
    get canvas() {
      return m.canvas;
    },
    backend: m.backend,
    get selected() {
      return m.selected;
    },
    count: designs.length,
    get isOpen() {
      return m.isOpen;
    },
    get page() {
      return m.page;
    },
    select: (i) => act(() => m.view.select(Math.max(0, Math.round(i)))),
    next: () => act(() => m.view.step(1)),
    prev: () => act(() => m.view.step(-1)),
    hint: () => act(() => m.view.hint()),
    open: () => act(() => m.view.set_open(true)),
    close: () => act(() => m.view.set_open(false)),
    flip: (dir) => act(() => m.view.flip(dir)),
    goTo: (p) => act(() => m.view.go_to(Math.max(0, Math.round(p)))),
    setParams(p) {
      params = { ...params, ...p };
      act(() => m.view.set_params(paramsArray(params)));
    },
    setReadMode: (on) => m.setReadMode(on),
    destroy: () => m.destroy(),
  };
  return shelf;
}
