import type { BookView } from "../wasm/pkg/books3d_web.js";
import { Announcer, focusRing, label, Mirror, type Books, type ReadState } from "./a11y.ts";
import { pageWithId, splitOf, type BookLink, type Content } from "./content.ts";
import {
  designOpen,
  designParts,
  designStrip,
  SCENE_PARTS,
  SCENES,
  STRIP_DID,
  STRIP_GOING,
  STRIP_OUT,
  upright,
  type DrawnPart,
  type ShelfScene,
} from "./model.ts";
import type { Sound } from "./sound.ts";
import type { TextLayer } from "./text-layer.ts";
import { CoverStore, type CoverLook } from "./covers.ts";
import type { PageTextures } from "./textures.ts";
import { warmShaders } from "./warm.ts";

export type Backend = "webgpu" | "webgl";

/** A book's colours as the page side draws with them: its ink, and its cover's. */
export interface Look extends CoverLook {
  ink: string;
}

/** A design's colours. */
export const lookOf = (d: { ink: string; cover: string; accent: string; aspect?: number; jacket?: boolean; bound?: string }): Look => ({
  ink: d.ink,
  cover: d.cover,
  accent: d.accent,
  aspect: d.aspect,
  jacket: d.jacket,
  top: d.bound === "top",
});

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

/**
 * The engine's lazily loaded parts (crates/books3d-engine/src/parts.rs): each is a wasm chunk that
 * downloads the first time a book needs it. `shelf`: a row of books; `stack`, `bin` (a crate), `spiral` and `babel`: a shelf's scenes;
 * `spin`: the closed book turned in the hand, its boards
 * flapping; `read`: read mode on a phone; and those a design's binding and details draw with
 * (`designParts`): `binding` (a zine's rules, and what other bindings draw), `details` (a paperback's
 * spine, ribbons, headbands, a jacket, a top binding), `thumbs`, `metal` and `scroll`.
 */
type Part = "shelf" | "stack" | "bin" | "spiral" | "babel" | "spin" | "read" | DrawnPart;

/** What the page uses of a build (both builds have the same). */
interface Engine {
  /** `scene`: 0 for a single book, else 1 + the shelf's scene's index in `SCENES`. */
  BookView: { create(canvas: HTMLCanvasElement, designs: Float32Array, params: Float32Array, scene: number, selected: number): Promise<BookView> };
  default(): Promise<unknown>;
  load_part(part: Part): Promise<void>;
  preload(parts: Part[]): void;
}

/** A part of the engine that couldn't be downloaded: a network problem, not a GPU one. */
const isLoadError = (e: unknown) => (e as Error | null)?.name === "Books3dLoadError";

const engines: Partial<Record<Backend, Promise<Engine>>> = {};
/** One build's module, started once (a failed start can be tried again). `parts` start downloading with it. */
function load(backend: Backend, parts: Part[]): Promise<Engine> {
  const mod = (engines[backend] ??= (async () => {
    try {
      // Literal paths, so bundlers find both builds and emit their .wasm files as assets.
      const m: Engine = backend === "webgpu" ? await import("../wasm/pkg/books3d_web.js") : await import("../wasm/pkg-webgl/books3d_web.js");
      m.preload(parts);
      await m.default();
      return m;
    } catch (e) {
      delete engines[backend];
      throw e;
    }
  })());
  void mod.then((m) => m.preload(parts)).catch(() => {});
  return mod;
}

/** Runs `f`, and once more after a second if a part of the engine didn't download. */
async function retried<T>(f: () => Promise<T>): Promise<T> {
  try {
    return await f();
  } catch (e) {
    if (!isLoadError(e)) throw e;
    await new Promise((r) => setTimeout(r, 1000));
    return f();
  }
}

/** The parts a book (or a shelf) of these designs needs from the start. */
export function partsFor(o: Pick<MountOptions, "designs" | "scene"> & { contents: readonly unknown[] }, readMode: boolean): Part[] {
  const fields = o.designs.length / Math.max(1, o.contents.length);
  // A shelf's books stay in the row (no spin in the hand), and its scene has a part of its own; a
  // closed book on its own turns in the hand.
  const parts = new Set<Part>(o.scene ? ["shelf"] : []);
  const scene = o.scene && SCENE_PARTS[o.scene];
  if (scene) parts.add(scene);
  for (let i = 0; i < o.designs.length; i += fields) {
    for (const p of designParts(o.designs, i)) parts.add(p);
    if (!o.scene && !designOpen(o.designs, i)) parts.add("spin");
  }
  if (readMode) parts.add("read");
  return [...parts];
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
  /** What each book says, and its colours (CSS). */
  contents: Content[];
  looks: Look[];
  params: Float32Array;
  /** A shelf's scene, or none for a single book. */
  scene?: ShelfScene;
  selected: number;
  backend?: Backend | "auto";
  maxDpr?: number | "auto";
  /** Read mode for phones (`auto`: a coarse pointer on a screen under 700 px wide). */
  readMode?: boolean | "auto";
  /** Paper and board sounds (off by default). */
  sound?: boolean;
  onPage?: (page: number) => void;
  onOpen?: (open: boolean) => void;
  onSelect?: (index: number) => void;
  /** Whether a click, Enter or `open()` opens the book (default true). */
  openable?: boolean;
  /** A click or tap on the closed book (not a drag that turns it), or Enter on it. */
  onClick?: () => void;
  /** Whether the links on the open pages can be pressed (default true). */
  links?: boolean;
  /** A link on a page followed (see `BookLink`). */
  onLink?: (link: BookLink) => void;
}

/** Device pixels a canvas may take above DPR 2 (`maxDpr: "auto"`): a canvas up to some 380 by 380 CSS pixels gets 3, a full-screen phone stays at 2. */
const AUTO_PIXELS = 1.3e6;

/** `maxDpr: "auto"` for a canvas of `area` CSS pixels: 2, or more (to 3) while its device pixels stay under `AUTO_PIXELS`. */
export function autoDpr(area: number): number {
  return Math.max(2, Math.min(3, Math.sqrt(AUTO_PIXELS / Math.max(area, 1))));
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
  /** Sound on or off. */
  setSound(on: boolean): void;
  /** Loads a part of the engine (retried once); resolves at once when it is loaded. */
  need(part: Part): Promise<void>;
  /** The next frame, drawn as usual and copied into a 2D canvas `width` pixels wide (at most the canvas's own). */
  snapshot(width?: number): Promise<HTMLCanvasElement>;
  /** Book `i`'s content, or its colours (or thickness), changed. */
  setContent(i: number, content: Content, look: Look): void;
  destroy(): void;
}

/**
 * Starts the engine on `canvas`: picks the build, sizes the canvas to its device pixels (up to
 * `maxDpr`), runs frames only while something moves (or sleeps until the engine says it will), and
 * forwards pointer, wheel and key input.
 */
export async function mount(canvasIn: HTMLCanvasElement, o: MountOptions): Promise<Mounted> {
  let canvas = canvasIn;
  const shelf = o.scene !== undefined;
  const maxDpr = o.maxDpr ?? "auto";
  let backend: Backend = o.backend && o.backend !== "auto" ? o.backend : (await hasWebGPU()) ? "webgpu" : "webgl";
  let css = { width: 1, height: 1 };
  const size = () => {
    const r = canvas.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, maxDpr === "auto" ? autoDpr(r.width * r.height) : maxDpr);
    css = { width: Math.max(1, r.width), height: Math.max(1, r.height) };
    canvas.width = Math.max(1, Math.round(r.width * dpr));
    canvas.height = Math.max(1, Math.round(r.height * dpr));
  };
  size();
  const phone = () => matchMedia("(pointer: coarse)").matches && innerWidth < 700;
  const openable = o.openable !== false;
  // A book that never opens has no use for read mode (nor its part).
  let readMode = openable && (o.readMode === "auto" || o.readMode === undefined ? phone() : o.readMode);
  const parts = partsFor(o, readMode);
  // The parts this book needs download with the main module; creating the view waits for them.
  const create = async () => {
    const mod = await load(backend, parts);
    const scene = o.scene ? 1 + SCENES.indexOf(o.scene) : 0;
    // Its shaders compiled in the background first, once a page for each build and scene: see warm.ts.
    await warmShaders(`${backend}:${scene}`, (spare) => mod.BookView.create(spare, o.designs, o.params, scene, o.selected));
    return { mod, view: await mod.BookView.create(canvas, o.designs, o.params, scene, o.selected) };
  };
  let engine: Engine;
  let view: BookView;
  try {
    ({ mod: engine, view } = await retried(create));
  } catch (e) {
    // A part that didn't download is a network problem: WebGL wouldn't help.
    if (isLoadError(e) || backend !== "webgpu" || o.backend === "webgpu") throw e;
    backend = "webgl";
    canvas = freshCanvas(canvas);
    size();
    ({ mod: engine, view } = await retried(create));
  }
  // The MSAA colour and depth targets are memoryless where the browser can make them so (WebGPU's
  // transient attachments): Apple's and phones' GPUs then keep them in tile memory. A browser without
  // the usage keeps plain targets, as an unknown usage bit would fail every frame.
  if (backend === "webgpu") view.set_transient("TRANSIENT_ATTACHMENT" in ((globalThis as { GPUTextureUsage?: object }).GPUTextureUsage ?? {}));
  view.resize(canvas.width, canvas.height, css.width, css.height);
  // Creating the view loaded the parts its books need; read mode's loads here.
  const loaded = new Set<Part>(parts.filter((p) => p !== "read"));
  const loading = new Map<Part, Promise<void>>();
  const need = (part: Part): Promise<void> => {
    if (loaded.has(part)) return Promise.resolve();
    let p = loading.get(part);
    if (!p) {
      p = retried(() => engine.load_part(part)).then(
        () => void loaded.add(part),
        (e: unknown) => {
          loading.delete(part);
          throw e;
        },
      );
      loading.set(part, p);
    }
    return p;
  };
  // Wanting a part soon: start it, and draw a frame once it is in (a closing book picks up its hand).
  const want = (part: Part) => {
    if (loaded.has(part) || destroyed) return;
    need(part).then(wake, (e: unknown) => console.error(`books3d: ${(e as Error)?.message ?? e}`));
  };

  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
  view.set_reduced_motion(reduced.matches);
  const onReduced = () => {
    view.set_reduced_motion(reduced.matches);
    wake();
  };
  reduced.addEventListener("change", onReduced);

  let page = view.opened();
  let isOpen = view.is_open();
  // Closed, a swipe across the shelf's track moves it and one the other way scrolls the page (a
  // stack's and a crate's track runs up the screen); open, the book takes every gesture.
  const touchAction = () => (isOpen ? "none" : upright(o.scene) ? "pan-x" : "pan-y");
  let selected = view.selected();
  let frame = 0;
  // Whether the last frame moved anything (the row, a leaf, the book in the hand).
  let moving = false;
  let sleeper: ReturnType<typeof setTimeout> | undefined;
  // The pointers the engine has taken (two fingers in read mode).
  const held = new Set<number>();
  if (readMode) await need("read").catch((e: unknown) => console.error(`books3d: read mode is off: ${(e as Error)?.message ?? e}`));
  view.set_read_mode(readMode);
  if (!openable) view.set_openable(false);
  let destroyed = false;
  const now = () => performance.now() / 1000;
  // Sound's code loads when it is first turned on.
  let sound: Sound | null = null;
  let soundOn = false;
  const setSound = (on: boolean) => {
    soundOn = on;
    if (sound) sound.set(on);
    else if (on)
      import("./sound.ts").then(
        ({ Sound }) => {
          if (destroyed) return;
          sound ??= new Sound();
          sound.set(soundOn);
        },
        (e: unknown) => console.error(`books3d: no sound: ${(e as Error)?.message ?? e}`),
      );
  };
  setSound(o.sound === true);

  if (backend === "webgl") {
    // The engine's own texture uploads at start leave WebGL's unpack row length and image height set
    // (wgpu never resets them), and Firefox then refuses every image copied into a texture array
    // ("height > UNPACK_IMAGE_HEIGHT"). Run those uploads (one frame), then clear both: only images
    // are uploaded after.
    view.render();
    const gl = canvas.getContext("webgl2");
    gl?.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
    gl?.pixelStorei(gl.UNPACK_IMAGE_HEIGHT, 0);
  }

  // Content: covers lettered once, page images drawn for the book in hand as they are wanted.
  const contents = o.contents;
  const looks = o.looks;
  const covers = new CoverStore(
    {
      view,
      height: () => canvas.height,
      // A phone's budget keeps its shelf's store small; a single book still gets its board's pixels.
      touch: () => matchMedia("(pointer: coarse)").matches,
      maxTexture: () => (backend === "webgl" ? (canvas.getContext("webgl2")?.getParameter(WebGL2RenderingContext.MAX_TEXTURE_SIZE) ?? 2048) : 8192),
      aspect: () => css.width / css.height,
      busy: () => frame !== 0,
      wake,
      moving: () => moving,
      get canvas() {
        return canvas;
      },
    },
    shelf,
    // A scene other than the row shows its books by its own layout: every book of a stack, a crate or
    // a spiral bookcase.
    o.scene === "stack" || o.scene === "crate" || o.scene === "spiral" ? contents.length : undefined,
  );
  // The open book's page images and the text over them (to select and find, at rest) load apart
  // from the closed book: with it when it starts open, else in idle time after the first frame or at
  // the first pointer or key on it, whichever is sooner; never for a book that doesn't open.
  let pages: PageTextures | null = null;
  let text: TextLayer | null = null;
  let inside: Promise<void> | null = null;
  const loadInside = (): Promise<void> =>
    (inside ??= Promise.all([import("./textures.ts"), import("./text-layer.ts")]).then(
      ([{ PageTextures }, { TextLayer }]) => {
        if (destroyed) return;
        pages = new PageTextures({
          view,
          get canvas() {
            return canvas;
          },
          get readMode() {
            return readMode;
          },
          webgl: backend === "webgl",
          busy: () => frame !== 0,
          wake,
        });
        pages.setBook(selected, contents[selected], looks[selected].ink);
        pages.update();
        text = new TextLayer(canvas, () => wake());
        text.setLinks(links);
        text.host.addEventListener("click", onLinkClick);
        wake();
      },
      (e: unknown) => {
        inside = null;
        console.error(`books3d: ${(e as Error)?.message ?? e}`);
      },
    ));

  // Accessibility: the label, description, live region and the open spread's text beside the canvas.
  const fields = o.designs.length / Math.max(1, contents.length);
  const books: Books = {
    shelf: shelf ? contents.length : 0,
    scene: o.scene,
    name: (i) => contents[i]?.title ?? "",
    leaves: (i) => (i === selected ? view.leaves() : Math.round(o.designs[i * fields] ?? 0)),
  };
  const state = (): ReadState => ({ selected, open: isOpen, split: page });
  const mirror = new Mirror(
    canvas,
    o.scene ?? null,
    openable,
    designParts(o.designs, selected * fields).includes("thumbs"),
    designStrip(o.designs, selected * fields),
  );
  // Links on the pages: pressed on the text over them, or reached by the keyboard in the text beside
  // the canvas (which lights the same link on the page while it is on it).
  const links = o.links !== false && openable;
  const onLinkClick = (e: MouseEvent) => {
    const a = e.composedPath().find((n): n is HTMLAnchorElement => n instanceof HTMLAnchorElement && n.hasAttribute("href"));
    if (!a || !links) return;
    const href = a.getAttribute("href") ?? "";
    const page = Number(a.closest<HTMLElement>("[data-books3d-page]")?.dataset.books3dPage ?? 0);
    o.onLink?.({ href, url: a.href, page, event: e });
    if (e.defaultPrevented || !href.startsWith("#")) return;
    // To somewhere in this book: it turns there (the page's own link would only move the document).
    let id = href.slice(1);
    try {
      id = decodeURIComponent(id);
    } catch {
      // Not percent-encoded after all: the id as written.
    }
    const to = pageWithId(contents[selected]?.pages ?? null, id);
    if (to == null) return;
    e.preventDefault();
    view.go_to(splitOf(to));
    sync();
    wake();
  };
  const mirrorLinks = () => [...mirror.root.querySelectorAll<HTMLAnchorElement>("a[href]")];
  const onMirrorFocus = (e: FocusEvent) => {
    if (!links) return;
    const i = e.target instanceof HTMLAnchorElement ? mirrorLinks().indexOf(e.target) : -1;
    text?.light(e.type === "focusin" ? i : -1);
  };
  mirror.root.addEventListener("click", onLinkClick);
  mirror.root.addEventListener("focusin", onMirrorFocus);
  mirror.root.addEventListener("focusout", onMirrorFocus);
  const announcer = new Announcer(state());
  let speaker: ReturnType<typeof setTimeout> | undefined;
  // The label and the page text follow the book once it settles, with the announcement, so a chunk
  // turn or a held key doesn't re-read the label on every leaf.
  const settled = () => {
    canvas.setAttribute("aria-label", label(state(), books));
    mirror.show(contents[selected], state(), books.leaves(selected));
  };
  const speak = () => {
    clearTimeout(speaker);
    if (destroyed) return;
    const t = performance.now();
    const due = announcer.due(t, frame === 0 && held.size === 0, books);
    if (due) {
      settled();
      if (due.text) mirror.announce(due.text);
    } else if (announcer.nextCheck() != null) speaker = setTimeout(speak, Math.max(50, (announcer.nextCheck() ?? t) - t));
  };
  const changed = () => {
    announcer.change(state(), performance.now());
    speak();
  };

  const sync = () => {
    const s = view.selected();
    if (s !== selected) {
      selected = s;
      page = view.opened();
      isOpen = view.is_open();
      pages?.setBook(selected, contents[selected], looks[selected].ink);
      covers.setFocus(selected);
      changed();
      o.onSelect?.(s);
    }
    const p = view.opened();
    if (p !== page) {
      page = p;
      changed();
      o.onPage?.(p);
    }
    const open = view.is_open();
    if (open !== isOpen) {
      isOpen = open;
      // Closing: a closed book on its own will turn in the hand; its part loads while the boards swing shut.
      if (!open && !shelf) want("spin");
      if (open) void loadInside();
      changed();
      canvas.style.touchAction = touchAction();
      // An open book's boards face away: its moving cover holds still.
      covers.refresh();
      o.onOpen?.(open);
    }
    pages?.update();
  };
  // Snapshots wanted: taken from the next frame, in its own task (neither build keeps a frame's
  // pixels after it is shown, so a copy made later reads blank).
  let shots: { width?: number; resolve: (c: HTMLCanvasElement) => void; reject: (e: Error) => void }[] = [];
  const shoot = (failed: Error | null) => {
    const list = shots;
    shots = [];
    for (const s of list) {
      if (failed) {
        s.reject(failed);
        continue;
      }
      const w = Math.max(1, Math.min(canvas.width, Math.round(s.width ?? canvas.width)));
      const c = document.createElement("canvas");
      c.width = w;
      c.height = Math.max(1, Math.round((w * canvas.height) / canvas.width));
      const g = c.getContext("2d");
      if (!g) {
        s.reject(new Error("books3d: no 2D canvas"));
        continue;
      }
      g.imageSmoothingQuality = "high";
      g.drawImage(canvas, 0, 0, c.width, c.height);
      s.resolve(c);
    }
  };
  const tick = () => {
    frame = 0;
    if (destroyed) return;
    moving = view.advance(now());
    if (sound?.enabled) sound.frame(view.cues());
    if (!view.render()) {
      console.error(`books3d: ${view.failure() ?? "the GPU failed"}`);
      if (shots.length) shoot(new Error(`books3d: ${view.failure() ?? "the GPU failed"}`));
      return;
    }
    if (shots.length) {
      shoot(null);
      // Safari shows the frame before a frame copied out for a snapshot, until the next is drawn: draw it.
      wake();
    }
    sync();
    if (moving || held.size > 0) {
      text?.hide();
      // Through `wake`: the frame's own work (a new book in hand, a cover up) may have asked for the
      // next one already, and a second request would draw the scene twice a frame from then on.
      wake();
    } else {
      text?.show(view, contents[selected], page, books.leaves(selected), isOpen);
      // At rest: a settled turn is announced now.
      speak();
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
      // Taking the press stops the browser focusing the canvas: focus it here, for the keys. Not
      // shown as keyboard focus: focused from script, browsers otherwise ring the whole canvas.
      e.preventDefault();
      canvas.focus({ preventScroll: true, focusVisible: false });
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
    if (view.take_click()) o.onClick?.();
    wake();
  };
  const onLeave = (e: PointerEvent) => {
    // Onto the text over the pages (Alt held): still over the book.
    if (held.size > 0 || (text && e.relatedTarget === text.host)) return;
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
  // At the end of an accordion's pages: turning on past them pulls its strip out.
  const pullable = (forward: boolean) => forward && view.opened() >= view.leaves() - 1;
  const onKey = (e: KeyboardEvent) => {
    let used = true;
    // An accordion's strip pulled out: the arrow keys (Page Up and Down a few panels, Home and End to
    // its ends) pan along it, + and − zoom, Enter or Space turns it over, Escape folds it back in.
    if (view.strip(0, 0, 0) & (STRIP_OUT | STRIP_GOING)) {
      const pans: Record<string, number> = { ArrowRight: 1, ArrowLeft: -1, PageDown: 4, PageUp: -4, End: 1e4, Home: -1e4 };
      const zooms: Record<string, number> = { "+": 1.25, "=": 1.25, "-": 0.8, _: 0.8 };
      if (e.key === "Escape") view.strip(1, 0, 0);
      else if (e.key === "Enter" || e.key === " ") view.strip(2, 0, 0);
      else if (e.key in pans || e.key in zooms) used = (view.strip(3, pans[e.key] ?? 0, zooms[e.key] ?? 1) & STRIP_DID) !== 0;
      else used = false;
    } else if (!isOpen && (e.key === "Enter" || e.key === " ")) {
      o.onClick?.();
      view.set_open(true);
    } else if (isOpen && e.key === "Escape") view.set_open(false);
    else if (!isOpen && shelf && (e.key === "ArrowRight" || e.key === "ArrowLeft")) used = view.step(e.key === "ArrowRight" ? 1 : -1, e.repeat);
    // A stack or a crate steps up and down too (down to the next book, as a drag down brings it).
    else if (!isOpen && upright(o.scene) && (e.key === "ArrowDown" || e.key === "ArrowUp")) used = view.step(e.key === "ArrowDown" ? 1 : -1, e.repeat);
    else if (isOpen && (e.key === "Home" || e.key === "End")) view.go_to(e.key === "Home" ? 0 : view.leaves() - 1);
    else if (isOpen && contents[selected]?.top && (e.key === "ArrowUp" || e.key === "ArrowDown")) used = view.flip(e.key === "ArrowUp" ? 1 : -1);
    else if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      // A right-to-left book turns forward to the left (one bound at the top flips upward, not mirrored).
      const forward = (e.key === "ArrowLeft") === (contents[selected]?.dir === "rtl" && !contents[selected]?.top);
      // On past an accordion's last page (or back before its first), the strip pulls out flat.
      used = view.flip(forward ? 1 : -1) || (isOpen && !e.repeat && pullable(forward) && (view.strip(1, 1, 0) & STRIP_DID) !== 0);
    } else if (e.key === "PageDown" || e.key === "PageUp")
      used = view.flip(e.key === "PageDown" ? 1 : -1) || (isOpen && !e.repeat && pullable(e.key === "PageDown") && (view.strip(1, 1, 0) & STRIP_DID) !== 0);
    // A letter or digit: the thumb index's section whose tab carries it (as labels pack them).
    else if ((isOpen || !shelf) && openable && !e.altKey && !e.ctrlKey && !e.metaKey && /^[a-z0-9]$/i.test(e.key)) {
      const c = e.key.toUpperCase().charCodeAt(0);
      used = view.go_to_tab(c >= 65 ? c - 64 : c - 48 + 27);
    } else used = false;
    if (used) {
      e.preventDefault();
      sync();
      wake();
    }
  };

  canvas.tabIndex = 0;
  canvas.setAttribute("role", "img");
  canvas.dataset.books3d = "";
  focusRing();
  canvas.style.touchAction = touchAction();
  canvas.addEventListener("pointerdown", onDown);
  canvas.addEventListener("pointermove", onMove);
  canvas.addEventListener("pointerup", onUp);
  canvas.addEventListener("pointercancel", onUp);
  canvas.addEventListener("pointerleave", onLeave);
  canvas.addEventListener("wheel", onWheel, { passive: false });
  canvas.addEventListener("keydown", onKey);
  // Whether the frame loop has started (the observer below first fires while the book is still loading).
  let started = false;
  const resize = new ResizeObserver(() => {
    size();
    view.resize(canvas.width, canvas.height, css.width, css.height);
    covers.refresh();
    // Setting a canvas's size clears it. It is drawn again here, in the same task (the observer runs
    // after layout and before the paint), so it never shows empty for a frame, as it did all through
    // a window's resize when the redraw waited for the next animation frame.
    if (started && !destroyed) {
      cancelAnimationFrame(frame);
      tick();
    } else wake();
  });
  resize.observe(canvas);

  // A book that starts open (or in read mode) has its inside from the first frame.
  if (openable && (isOpen || readMode)) await loadInside();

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
      on &&= openable;
      readMode = on;
      const apply = () => {
        if (destroyed || readMode !== on) return;
        view.set_read_mode(on);
        if (on) void loadInside();
        pages?.update();
        wake();
      };
      if (on && !loaded.has("read")) need("read").then(apply, (e: unknown) => console.error(`books3d: ${(e as Error)?.message ?? e}`));
      else apply();
    },
    setSound,
    need,
    snapshot(width) {
      if (destroyed) return Promise.reject(new Error("books3d: destroyed"));
      return new Promise((resolve, reject) => {
        shots.push({ width, resolve, reject });
        wake();
      });
    },
    setContent(i, content, look) {
      const was = contents[i];
      const ink = looks[i]?.ink;
      contents[i] = content;
      looks[i] = look;
      covers.set(i, content, look);
      // Only a change to what the pages show draws them again (not a new cover).
      const samePages =
        (["pages", "pageStyle", "pageSize", "fonts", "lang", "dir", "aspect", "top"] as const).every((k) => was?.[k] === content[k]) && ink === look.ink;
      if (i === selected && !samePages) pages?.setBook(i, content, look.ink);
      settled();
      wake();
    },
    destroy() {
      destroyed = true;
      shoot(new Error("books3d: destroyed"));
      cancelAnimationFrame(frame);
      clearTimeout(sleeper);
      clearTimeout(speaker);
      pages?.destroy();
      covers.destroy();
      sound?.destroy();
      text?.destroy();
      mirror.destroy(canvas);
      delete canvas.dataset.books3d;
      resize.disconnect();
      reduced.removeEventListener("change", onReduced);
      canvas.removeEventListener("pointerdown", onDown);
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerup", onUp);
      canvas.removeEventListener("pointercancel", onUp);
      canvas.removeEventListener("pointerleave", onLeave);
      canvas.removeEventListener("wheel", onWheel);
      canvas.removeEventListener("keydown", onKey);
      canvas.removeEventListener("pointerover", early);
      canvas.removeEventListener("focus", early);
      if (idle) cancelIdle(idle);
      view.free();
    },
  };
  settled();
  started = true;
  wake();
  // Covers are drawn once the frame loop is in place (they ask for frames as they go up).
  covers.setAll(contents, looks, selected);
  // A book that opens has its inside in hand before it is opened: when the page is idle, or as soon
  // as the pointer comes over it or it takes focus.
  const early = () => void loadInside();
  let idle = 0;
  if (openable && !inside) {
    canvas.addEventListener("pointerover", early, { once: true });
    canvas.addEventListener("focus", early, { once: true });
    idle = onIdle(early);
  }
  return m;
}

/** Calls `f` when the browser is idle (within 2 s), or 1 s from now where it can't say. */
function onIdle(f: () => void): number {
  return typeof requestIdleCallback === "function" ? requestIdleCallback(f, { timeout: 2000 }) : -setTimeout(f, 1000);
}
function cancelIdle(id: number): void {
  if (id > 0) cancelIdleCallback(id);
  else clearTimeout(-id);
}
