import { DEFAULT_DESIGN, DEFAULT_PARAMS, designArray, paramsArray, type Design, type Params } from "./model.ts";
import type { BookView } from "../wasm/pkg/books3d_web.js";

export type Backend = "webgpu" | "webgl";

export interface BookOptions {
  design?: Partial<Design>;
  params?: Partial<Params>;
  /** Which build to run. `auto` (the default) takes WebGPU when the browser has a usable adapter. */
  backend?: Backend | "auto";
  /** Largest device-pixel ratio to render at (default 2). */
  maxDpr?: number;
  /** Called when the open page changes (leaves on the left). */
  onPage?: (page: number) => void;
  /** Called when the book starts to open (`true`) or close. */
  onOpen?: (open: boolean) => void;
}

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
  setParams(p: Partial<Params>): void;
  setDesign(d: Partial<Design>): void;
  destroy(): void;
}

// `BookView.pointer` kinds.
const KIND_DOWN = 0;
const KIND_MOVE = 1;
const KIND_UP = 2;
const KIND_CANCEL = 3;
const KIND_LEAVE = 4;

async function hasWebGPU(): Promise<boolean> {
  const gpu = (navigator as Navigator & { gpu?: { requestAdapter(): Promise<unknown> } }).gpu;
  if (!gpu) return false;
  try {
    return (await gpu.requestAdapter()) != null;
  } catch {
    return false;
  }
}

async function load(backend: Backend) {
  // Literal paths, so bundlers find both builds and emit their .wasm files as assets.
  const mod = backend === "webgpu" ? await import("../wasm/pkg/books3d_web.js") : await import("../wasm/pkg-webgl/books3d_web.js");
  await mod.default();
  return mod;
}

/** A canvas that has had a WebGPU context can't take a WebGL one: swap in a fresh copy. */
function freshCanvas(old: HTMLCanvasElement): HTMLCanvasElement {
  const c = old.cloneNode(false) as HTMLCanvasElement;
  old.replaceWith(c);
  return c;
}

/**
 * Puts an open book on `canvas`. The canvas keeps its CSS size and a transparent background (the page
 * behind it shows through); the book renders at its device pixels (up to `maxDpr`), draws only while
 * something moves, and turns pages by drag, click or arrow keys.
 */
export async function createBook(canvas: HTMLCanvasElement, options: BookOptions = {}): Promise<Book> {
  let design: Design = { ...DEFAULT_DESIGN, ...options.design };
  let params: Params = { ...DEFAULT_PARAMS, ...options.params };
  const maxDpr = options.maxDpr ?? 2;
  let backend: Backend = options.backend && options.backend !== "auto" ? options.backend : (await hasWebGPU()) ? "webgpu" : "webgl";

  let css = { width: 1, height: 1 };
  const size = () => {
    const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);
    const r = canvas.getBoundingClientRect();
    css = { width: Math.max(1, r.width), height: Math.max(1, r.height) };
    canvas.width = Math.max(1, Math.round(r.width * dpr));
    canvas.height = Math.max(1, Math.round(r.height * dpr));
  };
  size();
  let view: BookView;
  try {
    const mod = await load(backend);
    view = await mod.BookView.create(canvas, designArray(design), paramsArray(params));
  } catch (e) {
    if (backend !== "webgpu" || options.backend === "webgpu") throw e;
    backend = "webgl";
    canvas = freshCanvas(canvas);
    size();
    const mod = await load(backend);
    view = await mod.BookView.create(canvas, designArray(design), paramsArray(params));
  }
  view.resize(canvas.width, canvas.height, css.width, css.height);

  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
  view.set_reduced_motion(reduced.matches);
  const onReduced = () => {
    view.set_reduced_motion(reduced.matches);
    wake();
  };
  reduced.addEventListener("change", onReduced);

  let page = view.opened();
  let isOpen = view.is_open();
  let frame = 0;
  let sleeper: ReturnType<typeof setTimeout> | undefined;
  let held: number | null = null;
  let destroyed = false;
  const now = () => performance.now() / 1000;

  const tick = () => {
    frame = 0;
    if (destroyed) return;
    const moving = view.advance(now());
    if (!view.render()) {
      console.error(`books3d: ${view.failure() ?? "the GPU failed"}`);
      return;
    }
    const p = view.opened();
    if (p !== page) {
      page = p;
      canvas.setAttribute("aria-label", label());
      options.onPage?.(p);
    }
    syncOpen();
    if (moving || held != null) frame = requestAnimationFrame(tick);
    else {
      // Idle: sleep, unless the book will start moving on its own (a book left upside down rights itself).
      const w = view.wakes_in(now());
      clearTimeout(sleeper);
      if (w >= 0) sleeper = setTimeout(wake, w * 1000 + 16);
    }
  };
  const wake = () => {
    if (!frame && !destroyed) frame = requestAnimationFrame(tick);
  };
  const syncOpen = () => {
    const o = view.is_open();
    if (o !== isOpen) {
      isOpen = o;
      canvas.setAttribute("aria-label", label());
      // Closed, a vertical swipe still scrolls the page; open, the book takes every gesture.
      canvas.style.touchAction = o ? "none" : "pan-y";
      options.onOpen?.(o);
    }
  };
  const setOpen = (o: boolean) => {
    view.set_open(o);
    syncOpen();
    wake();
  };

  const at = (e: PointerEvent): [number, number] => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const onDown = (e: PointerEvent) => {
    if (held != null || e.button > 0) return;
    const [x, y] = at(e);
    if (view.pointer(KIND_DOWN, x, y, e.timeStamp / 1000, e.pointerType === "touch")) {
      held = e.pointerId;
      canvas.setPointerCapture(e.pointerId);
      // Taking the press stops the browser focusing the canvas: focus it here, for the keys.
      e.preventDefault();
      canvas.focus({ preventScroll: true });
    }
    wake();
  };
  const onMove = (e: PointerEvent) => {
    if (held != null && e.pointerId !== held) return;
    // Hover moves matter too: the cursor curls the page under it and leans the stacks.
    const [x, y] = at(e);
    view.pointer(KIND_MOVE, x, y, e.timeStamp / 1000, e.pointerType === "touch");
    wake();
  };
  const onUp = (e: PointerEvent) => {
    if (e.pointerId !== held) return;
    held = null;
    view.pointer(e.type === "pointercancel" ? KIND_CANCEL : KIND_UP, 0, 0, e.timeStamp / 1000, e.pointerType === "touch");
    wake();
  };
  const onLeave = () => {
    if (held != null) return;
    view.pointer(KIND_LEAVE, 0, 0, now(), false);
    wake();
  };
  const onKey = (e: KeyboardEvent) => {
    if (!isOpen && (e.key === "Enter" || e.key === " ")) {
      setOpen(true);
      e.preventDefault();
      return;
    }
    if (isOpen && e.key === "Escape") {
      setOpen(false);
      e.preventDefault();
      return;
    }
    if (isOpen && (e.key === "Home" || e.key === "End")) {
      book.goTo(e.key === "Home" ? 0 : design.leaves - 1);
      e.preventDefault();
      return;
    }
    const dir = e.key === "ArrowRight" || e.key === "PageDown" ? 1 : e.key === "ArrowLeft" || e.key === "PageUp" ? -1 : 0;
    if (dir && book.flip(dir)) e.preventDefault();
  };
  const label = () =>
    isOpen
      ? `Book, open at leaf ${page} of ${design.leaves}. Drag a page or use the arrow keys to turn; Escape closes it.`
      : `Book, closed. Drag to turn it over; click or press Enter to open it.`;

  canvas.tabIndex = 0;
  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-roledescription", "book");
  canvas.setAttribute("aria-label", label());
  canvas.style.touchAction = isOpen ? "none" : "pan-y";
  canvas.addEventListener("pointerdown", onDown);
  canvas.addEventListener("pointermove", onMove);
  canvas.addEventListener("pointerup", onUp);
  canvas.addEventListener("pointercancel", onUp);
  canvas.addEventListener("pointerleave", onLeave);
  canvas.addEventListener("keydown", onKey);
  const resize = new ResizeObserver(() => {
    size();
    view.resize(canvas.width, canvas.height, css.width, css.height);
    wake();
  });
  resize.observe(canvas);

  const book: Book = {
    get canvas() {
      return canvas;
    },
    backend,
    get page() {
      return page;
    },
    get isOpen() {
      return isOpen;
    },
    open: () => setOpen(true),
    close: () => setOpen(false),
    flip(dir) {
      const ok = view.flip(dir);
      if (ok) wake();
      return ok;
    },
    next: () => book.flip(1),
    prev: () => book.flip(-1),
    goTo(p) {
      const ok = view.go_to(Math.max(0, Math.round(p)));
      wake();
      return ok;
    },
    setParams(p) {
      params = { ...params, ...p };
      view.set_params(paramsArray(params));
      wake();
    },
    setDesign(d) {
      design = { ...design, ...d };
      view.set_design(designArray(design));
      page = view.opened();
      syncOpen();
      wake();
    },
    destroy() {
      destroyed = true;
      cancelAnimationFrame(frame);
      clearTimeout(sleeper);
      resize.disconnect();
      reduced.removeEventListener("change", onReduced);
      canvas.removeEventListener("pointerdown", onDown);
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerup", onUp);
      canvas.removeEventListener("pointercancel", onUp);
      canvas.removeEventListener("pointerleave", onLeave);
      canvas.removeEventListener("keydown", onKey);
      view.free();
    },
  };
  wake();
  return book;
}
