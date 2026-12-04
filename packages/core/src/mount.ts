import type { BookView } from "../wasm/pkg/books3d_web.js";

export type Backend = "webgpu" | "webgl";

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

export interface MountOptions {
  /** One design, or several one after another for a shelf. */
  designs: Float32Array;
  params: Float32Array;
  shelf: boolean;
  selected: number;
  backend?: Backend | "auto";
  maxDpr?: number;
  /** Read mode for phones (`auto`: a coarse pointer on a screen under 700 px wide). */
  readMode?: boolean | "auto";
  /** The canvas's accessible label for the current state. */
  label: (m: Mounted) => string;
  onPage?: (page: number) => void;
  onOpen?: (open: boolean) => void;
  onSelect?: (index: number) => void;
}

/** The engine on a canvas, with its frame loop and input wired up. */
export interface Mounted {
  readonly view: BookView;
  readonly canvas: HTMLCanvasElement;
  readonly backend: Backend;
  readonly page: number;
  readonly isOpen: boolean;
  readonly selected: number;
  /** Ask for frames (after changing something). */
  wake(): void;
  /** Re-read the engine's state (after changing something outside a frame). */
  sync(): void;
  /** Read mode on or off. */
  setReadMode(on: boolean): void;
  destroy(): void;
}

/**
 * Starts the engine on `canvas`: picks the build, sizes the canvas to its device pixels (up to
 * `maxDpr`), runs frames only while something moves (or sleeps until the engine says it will), and
 * forwards pointer, wheel and key input.
 */
export async function mount(canvasIn: HTMLCanvasElement, o: MountOptions): Promise<Mounted> {
  let canvas = canvasIn;
  const maxDpr = o.maxDpr ?? 2;
  let backend: Backend = o.backend && o.backend !== "auto" ? o.backend : (await hasWebGPU()) ? "webgpu" : "webgl";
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
    view = await mod.BookView.create(canvas, o.designs, o.params, o.shelf, o.selected);
  } catch (e) {
    if (backend !== "webgpu" || o.backend === "webgpu") throw e;
    backend = "webgl";
    canvas = freshCanvas(canvas);
    size();
    const mod = await load(backend);
    view = await mod.BookView.create(canvas, o.designs, o.params, o.shelf, o.selected);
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
  let selected = view.selected();
  let frame = 0;
  let sleeper: ReturnType<typeof setTimeout> | undefined;
  // The pointers the engine has taken (two fingers in read mode).
  const held = new Set<number>();
  const phone = () => matchMedia("(pointer: coarse)").matches && innerWidth < 700;
  view.set_read_mode(o.readMode === "auto" || o.readMode === undefined ? phone() : o.readMode);
  let destroyed = false;
  const now = () => performance.now() / 1000;

  const relabel = () => canvas.setAttribute("aria-label", o.label(m));
  const sync = () => {
    const s = view.selected();
    if (s !== selected) {
      selected = s;
      page = view.opened();
      isOpen = view.is_open();
      relabel();
      o.onSelect?.(s);
    }
    const p = view.opened();
    if (p !== page) {
      page = p;
      relabel();
      o.onPage?.(p);
    }
    const open = view.is_open();
    if (open !== isOpen) {
      isOpen = open;
      relabel();
      // Closed, a vertical swipe still scrolls the page; open, the book takes every gesture.
      canvas.style.touchAction = open ? "none" : "pan-y";
      o.onOpen?.(open);
    }
  };
  const tick = () => {
    frame = 0;
    if (destroyed) return;
    const moving = view.advance(now());
    if (!view.render()) {
      console.error(`books3d: ${view.failure() ?? "the GPU failed"}`);
      return;
    }
    sync();
    if (moving || held.size > 0) frame = requestAnimationFrame(tick);
    else {
      // Idle: sleep, unless the engine will start moving on its own (a book left upside down rights itself).
      const w = view.wakes_in(now());
      clearTimeout(sleeper);
      if (w >= 0) sleeper = setTimeout(wake, w * 1000 + 16);
    }
  };
  function wake() {
    if (!frame && !destroyed) frame = requestAnimationFrame(tick);
  }

  const at = (e: PointerEvent): [number, number] => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const touch = (e: PointerEvent) => e.pointerType === "touch";
  const onDown = (e: PointerEvent) => {
    if (e.button > 0) return;
    const [x, y] = at(e);
    if (view.pointer(KIND_DOWN, x, y, e.timeStamp / 1000, touch(e), e.pointerId)) {
      held.add(e.pointerId);
      canvas.setPointerCapture(e.pointerId);
      // Taking the press stops the browser focusing the canvas: focus it here, for the keys.
      e.preventDefault();
      canvas.focus({ preventScroll: true });
    }
    wake();
  };
  const onMove = (e: PointerEvent) => {
    if (held.size > 0 && !held.has(e.pointerId)) return;
    // Hover moves matter too: the cursor curls the page under it and leans the stacks.
    const [x, y] = at(e);
    view.pointer(KIND_MOVE, x, y, e.timeStamp / 1000, touch(e), e.pointerId);
    wake();
  };
  const onUp = (e: PointerEvent) => {
    if (!held.delete(e.pointerId)) return;
    const [x, y] = at(e);
    view.pointer(e.type === "pointercancel" ? KIND_CANCEL : KIND_UP, x, y, e.timeStamp / 1000, touch(e), e.pointerId);
    wake();
  };
  const onLeave = () => {
    if (held.size > 0) return;
    view.pointer(KIND_LEAVE, 0, 0, now(), false, 0);
    wake();
  };
  const onWheel = (e: WheelEvent) => {
    const k = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? css.width : 1;
    if (view.wheel(e.deltaX * k, e.deltaY * k, e.timeStamp / 1000)) {
      e.preventDefault();
      wake();
    }
  };
  const onKey = (e: KeyboardEvent) => {
    let used = true;
    if (!isOpen && (e.key === "Enter" || e.key === " ")) view.set_open(true);
    else if (isOpen && e.key === "Escape") view.set_open(false);
    else if (!isOpen && o.shelf && (e.key === "ArrowRight" || e.key === "ArrowLeft")) used = view.step(e.key === "ArrowRight" ? 1 : -1);
    else if (isOpen && (e.key === "Home" || e.key === "End")) view.go_to(e.key === "Home" ? 0 : view.leaves() - 1);
    else if (e.key === "ArrowRight" || e.key === "PageDown") used = view.flip(1);
    else if (e.key === "ArrowLeft" || e.key === "PageUp") used = view.flip(-1);
    else used = false;
    if (used) {
      e.preventDefault();
      sync();
      wake();
    }
  };

  canvas.tabIndex = 0;
  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-roledescription", o.shelf ? "bookshelf" : "book");
  canvas.style.touchAction = isOpen ? "none" : "pan-y";
  canvas.addEventListener("pointerdown", onDown);
  canvas.addEventListener("pointermove", onMove);
  canvas.addEventListener("pointerup", onUp);
  canvas.addEventListener("pointercancel", onUp);
  canvas.addEventListener("pointerleave", onLeave);
  canvas.addEventListener("wheel", onWheel, { passive: false });
  canvas.addEventListener("keydown", onKey);
  const resize = new ResizeObserver(() => {
    size();
    view.resize(canvas.width, canvas.height, css.width, css.height);
    wake();
  });
  resize.observe(canvas);

  const m: Mounted = {
    view,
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
    get selected() {
      return selected;
    },
    wake,
    sync,
    setReadMode(on: boolean) {
      view.set_read_mode(on);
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
      canvas.removeEventListener("wheel", onWheel);
      canvas.removeEventListener("keydown", onKey);
      view.free();
    },
  };
  relabel();
  wake();
  return m;
}
