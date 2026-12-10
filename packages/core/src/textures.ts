/**
 * The page images the engine draws, kept in its page store: a texture array of a dozen layers, the
 * book in hand's pages that can be seen now or next (the open spread, the faces under it, the
 * engine's live leaves and the blocks' top faces, the spreads a turn either way, and wherever a
 * jump is heading), least recently wanted out first. Pages are drawn one at a time, the decode off
 * the main thread and the drawing and copying in the gaps after two frames (the page itself in one,
 * its smaller levels and the copies in the next), so turning never waits on them; until a page is
 * up it is drawn from a small copy of it (below), or as blank paper, never the page that layer held
 * before. The store is made when the book in hand first opens (shut, it shows none of its pages) and
 * freed when another book is taken.
 *
 * Small copies: turns can come quicker than pages can be drawn at full size (a held arrow key turns
 * thirty leaves a second, two pages each), so the store's last layer is an atlas of small copies of the
 * pages round the reading position, 64 of them on a 1024-wide store, sixteen leaves either way with
 * more ahead than behind. They are drawn a sheet at a time, sixteen pages to one image (one decode, the
 * stylesheet and its fonts read once), in the gaps between frames, and a page is drawn from its small
 * copy until its own image is up and again once that has made room for another.
 *
 * The copy: the browser copies each level's canvas into the texture, GPU to GPU where it can
 * (Chromium's WebGPU: a tenth of a millisecond). Where that copy instead waits on the GPU (WebGL 2
 * reads a texture array's image back through the CPU, and Chromium and Safari wait for the frame in
 * flight to do it: 20 to 50 ms a page; Safari's WebGPU 8 to 13 ms), the pages are drawn on canvases
 * kept in memory and their pixels written into the texture instead (3 to 5 ms). The WebGL build
 * starts with the pixels (Firefox's copies are quick there too, but its pixels cost about the same);
 * on WebGPU two slow copies in a row switch to them.
 *
 * An accordion's strip pulled out flat shows many panels at once, smaller: the store is made again at
 * half the width with four times the layers, and the panels in view are drawn nearest the view's
 * middle first, several decoding at a time. The pages the reading store held go in first, at once,
 * from copies of their half-size mip level kept as they were drawn (an accordion's only), so the
 * spread it unfolds from never shows blank; folded back, the store is made again as usual once the
 * pages at the spread are drawn, so they don't either.
 */

import type { BookView } from "../wasm/pkg/books3d_web.js";
import { drawnPages, type Content } from "./content.ts";
import { STRIP_ACCORDION, STRIP_GOING, STRIP_OUT } from "./model.ts";
import { pageHeight } from "./page.ts";
import { drawLevels, giltLevels, levelCanvases, PageRaster, type Pixels } from "./raster.ts";

/**
 * Layers in the page store: the spread and its show-through, a turn either way, and the rest of what
 * the engine draws, and one for the atlas of small copies.
 */
const LAYERS = 12;
/** Pages to a sheet of small copies (one decode). */
const SHEET = 16;
/** Turns less than this apart are a riffle: the small copies all lead the way it goes. */
const RIFFLE_MS = 400;
/**
 * An accordion's strip pulled out: its store's layers (at half the reading store's width, as much
 * memory as it), the panels in view of both faces (the engine zooms out no further than this holds),
 * and how many pages decode at once while it fills.
 */
const FRIEZE_LAYERS = 48;
const FRIEZE_DECODES = 6;
/**
 * A page image's width bounds (pixels): WebGL 2 allows 2048, and 1024 already holds a little more
 * than a page's width on a 2× screen 800 CSS pixels high.
 */
const MIN_WIDTH = 384;
const MAX_WIDTH = 1024;
/**
 * The open book's page on screen, across, over the view's height (the camera's field of view is
 * fixed in height, so the page's width follows the canvas's height): 470 of 800 pixels.
 */
const OPEN_PAGE = 0.59;
/**
 * Texels to a screen pixel across the page: half as many again, which the engine samples a level
 * sharper than its footprint says (the type is never magnified, and soft).
 */
const TEXELS_PER_PX = 1.5;
/** A page's copies taking longer than this (ms) are waiting on the GPU. */
const SLOW_COPY_MS = 5;

export interface PageHost {
  readonly view: BookView;
  readonly canvas: HTMLCanvasElement;
  /** Read mode zooms one page to the screen's width. */
  readonly readMode: boolean;
  /** The WebGL build: pages go in as pixels from the start (see above). */
  readonly webgl: boolean;
  /** Whether frames are running. */
  busy(): boolean;
  wake(): void;
}

/**
 * Resolves when there is room for some of a page's drawing: at once while no frames are running;
 * otherwise just after the next frame, in the idle time before the one after where the browser says
 * when that is (Safari doesn't), so a page drawn while the book moves stays out of a frame's own work.
 */
function afterFrame(busy: boolean): Promise<void> {
  return new Promise((resolve) => {
    if (!busy) resolve();
    else if (typeof requestIdleCallback === "function") requestAnimationFrame(() => requestIdleCallback(() => resolve(), { timeout: 50 }));
    else requestAnimationFrame(() => setTimeout(resolve, 0));
  });
}

/** The pages around reading index `s`, nearest first: the spread, the faces under it, then a turn forward and back. */
function around(s: number): number[] {
  return [2 * s - 2, 2 * s - 1, 2 * s - 3, 2 * s, 2 * s + 1, 2 * s - 4, 2 * s + 2, 2 * s - 5];
}

/**
 * The pages (from 1, of `count`) to keep small copies of round reading index `s`, in the order they
 * are wanted, at most `most` of those `printed` says have print: those drawn now (`first`), then the
 * nearest, three ahead (the way the turns are going) for each one behind. The right-hand page of the
 * spread is `2s − 1`, the left `2s − 2`.
 */
export function pagesNear(
  s: number,
  count: number,
  most: number,
  printed: (n: number) => boolean,
  first: readonly number[] = [],
  back = false,
  riffling = false,
): number[] {
  const out: number[] = [];
  const take = (n: number) => {
    if (n >= 1 && n <= count && out.length < most && !out.includes(n) && printed(n)) out.push(n);
  };
  // What is drawn now comes first (a riffle's leaves still in the air lie behind where it is heading,
  // further than the one in four the rest allows), then the pages the way the turns are going (`back`:
  // toward the front of the book), nearest first: the order their leaves will lift in. While turns
  // come one on another (`riffling`), all of them lie that way: none is kept behind but what is drawn.
  first.forEach(take);
  const [ahead, behind] = back ? [(k: number) => 2 * s - 2 - k, (k: number) => 2 * s - 1 + k] : [(k: number) => 2 * s - 1 + k, (k: number) => 2 * s - 2 - k];
  for (let k = 0, b = 0; out.length < most && k < 2 * count; k++) {
    take(ahead(k));
    if (k % 3 === 0 && !riffling) take(behind(b++));
  }
  return out;
}

/** A page drawn: its image, and for a page that may lay gold, its gold drawn white. */
interface Drawn {
  image: HTMLImageElement | null;
  light: HTMLImageElement | null;
}

export class PageTextures {
  private book = -1;
  private content: Content | null = null;
  private ink = "";
  private raster: PageRaster | null = null;
  /** The store's page size, and canvases for its mip levels. */
  private size = { width: 0, height: 0 };
  private levels: HTMLCanvasElement[] = [];
  /** Two canvases in memory a page's size, for a gilt page's two drawings (made with the first). */
  private gilt: HTMLCanvasElement[] = [];
  /** Pages go in as pixels read from canvases in memory, not copied from canvases (see above); how many copies in a row were slow. */
  private pixels = false;
  private slow = 0;
  /** The page each layer holds (0: none), when each was last wanted, and which page is in which layer. */
  private holds: number[] = Array.from({ length: LAYERS }, () => 0);
  private stamps: number[] = Array.from({ length: LAYERS }, () => 0);
  /** The pages the engine draws (with an accordion's reverse after them), and whether the store is a frieze's. */
  private pages: string[] | null = null;
  private frieze = false;
  /** Pages decoding for the store's size (a frieze's, several at a time), and those drawn for the reading store a frieze folds back into. */
  private decoding = new Map<number, Promise<Drawn>>();
  private leaving: Promise<void> | null = null;
  private ready: (Drawn & { n: number })[] | null = null;
  /** An accordion's pages in the reading store, each at half its size (its first mip level), to start a frieze's store with. */
  private halves = new Map<number, ImageBitmap>();
  private stamp = 0;
  private placed = new Map<number, number>();
  /**
   * The atlas of small copies: its cells across and down (0: none), the page in each cell (0: none),
   * which cell a page is in, its mip levels' canvases (kept in memory, to read cells' pixels from) and
   * whether a sheet is being drawn.
   */
  private cells = 0;
  private small: number[] = [];
  private smallOf = new Map<number, number>();
  private atlas: HTMLCanvasElement[] = [];
  private sheeting = false;
  /**
   * Where the reading index was heading last frame, whether the turns are going back, when it last
   * changed and whether that was soon after the change before (a held key, a run of flicks), and the
   * pages drawn.
   */
  private headed = 0;
  private back = false;
  private turned = -1e9;
  private quick = false;
  private drawn: number[] = [];
  /** Pages whose sheet could not be drawn (they do without a small copy). */
  private unsheeted = new Set<number>();
  /** Pages with nothing to draw. */
  private blank = new Set<number>();
  private wanted: number[] = [];
  private running = false;
  /** Bumped whenever what's in the store stops counting (a new book or content, a new store). */
  private gen = 0;
  private destroyed = false;

  constructor(private readonly host: PageHost) {
    this.pixels = host.webgl;
  }

  /** The book in hand (`book`) and what it says, its text in `ink`. */
  setBook(book: number, content: Content, ink: string): void {
    if (book === this.book && content === this.content && ink === this.ink) return;
    this.forget();
    // Another book in hand (only ever shut): the store goes until it opens. A page of another shape
    // needs a store of its own.
    if (book !== this.book || content.aspect !== this.content?.aspect || content.top !== this.content?.top) this.release();
    this.book = book;
    this.content = content;
    this.ink = ink;
    this.pages = drawnPages(content);
    this.raster = this.pages ? new PageRaster({ ...content, pages: this.pages }, ink) : null;
    this.update();
  }

  /** Unmaps every page of the book in hand and empties the store's bookkeeping. */
  private forget(): void {
    if (this.book >= 0) for (const n of [...this.placed.keys(), ...this.smallOf.keys()]) this.host.view.set_page_layer(this.book, n - 1, -1);
    this.placed.clear();
    this.smallOf.clear();
    this.small.fill(0);
    this.unsheeted.clear();
    this.holds.fill(0);
    this.blank.clear();
    // What the last book wanted: a page queue still drawing would otherwise go on asking a book with no pages for them.
    this.wanted = [];
    this.gen++;
    this.decoding.clear();
    this.leaving = null;
    this.ready = null;
    this.dropHalves();
    this.host.view.set_gilt(false);
  }

  /** Frees the store and its level canvases (the engine unmaps every page). */
  private release(): void {
    if (!this.size.width) return;
    this.forget();
    this.host.view.make_store(false, 1, 1, 2, 1, 0);
    this.size = { width: 0, height: 0 };
    this.levels = [];
    this.atlas = [];
    this.cells = 0;
    this.gen++;
    this.decoding.clear();
  }

  /** A page image's size for the canvas now: half as wide again as the open book's page on screen, in device pixels. */
  private wantedWidth(): number {
    const { width, height } = this.host.canvas;
    const px = (this.host.readMode ? width : height * OPEN_PAGE) * TEXELS_PER_PX;
    return Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, Math.ceil(px / 64) * 64));
  }

  /** Makes the store the first time pages are wanted (the book opens), and again, larger, when the canvas has grown a lot. */
  private ensureStore(): void {
    const width = this.frieze ? Math.max(MIN_WIDTH >> 1, this.wantedWidth() >> 1) : this.wantedWidth();
    if (this.size.width && (this.frieze || width <= this.size.width * 1.3)) return;
    const layers = this.frieze ? this.friezeLayers() : LAYERS;
    // The reading store's last layer is the atlas of small copies: 64 of them, 64 to 128 pixels wide
    // (36 in the smallest store; a frieze's pages are small already, and it has none). A riffle has a
    // dozen leaves in the air behind where it is heading as well as those ahead: with 16 cells, as a
    // store under 768 wide had, the leaves still flying lost their copies to the ones coming up.
    this.cells = this.frieze ? 0 : width >= 512 ? 8 : 6;
    const own = layers - (this.cells ? 1 : 0);
    this.holds = Array.from({ length: own }, () => 0);
    this.stamps = Array.from({ length: own }, () => 0);
    this.small = Array.from({ length: this.cells * this.cells }, () => 0);
    this.smallOf.clear();
    // A top-bound book's page goes in turned a quarter round: the store's page is the reader's turned.
    const aspect = this.content?.aspect;
    this.size = { width, height: pageHeight(width, this.content?.top && aspect ? 1 / aspect : aspect) };
    this.levels = levelCanvases(this.size.width, this.size.height, this.pixels);
    this.gilt = [];
    // The engine unmaps everything when it makes a new store.
    this.atlas = this.cells ? levelCanvases(this.size.width, this.size.height, true) : [];
    this.host.view.make_store(false, this.size.width, this.size.height, layers, this.levels.length, this.cells);
    this.placed.clear();
    this.holds.fill(0);
    this.gen++;
    this.decoding.clear();
  }

  /** A frieze's store's layers: as many as its pages of both faces, within `FRIEZE_LAYERS`, and at least the reading store's. */
  private friezeLayers(): number {
    return Math.max(LAYERS, Math.min(FRIEZE_LAYERS, this.pages?.length ?? 0));
  }

  /** Lets the halves go. */
  private dropHalves(): void {
    for (const b of this.halves.values()) b.close();
    this.halves.clear();
  }

  /** An accordion's page `n`, just put in the store: a copy of its half-size level, for a frieze's store. */
  private keepHalf(n: number): void {
    const level = this.levels[1];
    if (!level || typeof createImageBitmap !== "function" || !(this.host.view.strip(0, 0, 0) & STRIP_ACCORDION)) return;
    const gen = this.gen;
    createImageBitmap(level).then(
      (b) => {
        if (gen !== this.gen || this.frieze || this.placed.get(n) == null) return b.close();
        this.halves.get(n)?.close();
        this.halves.set(n, b);
        // Only the pages the store holds.
        for (const [k, v] of this.halves)
          if (!this.placed.has(k)) {
            v.close();
            this.halves.delete(k);
          }
      },
      () => {},
    );
  }

  /**
   * An accordion's strip pulls out: the store made again at half the width with a frieze's layers,
   * the pages it held put back in first, at once, from their halves, so what showed shows on.
   */
  private enterFrieze(): void {
    const halves = [...this.halves];
    this.halves.clear();
    this.release();
    this.frieze = true;
    this.leaving = null;
    this.ready = null;
    if (this.host.view.is_open()) this.ensureStore();
    halves.forEach(([n, b], layer) => {
      if (this.size.width && layer < this.holds.length) {
        this.put(layer, b, null, false);
        this.host.view.set_page_layer(this.book, n - 1, layer);
        this.holds[layer] = n;
        this.placed.set(n, layer);
      }
      b.close();
    });
  }

  /**
   * Folding back in: the pages at the spread it folds into are drawn for the reading store meanwhile
   * (from `update`, once); once they are and it is in, the store is made again as usual with them.
   */
  private leaveFrieze(folded: boolean): void {
    const pages = this.pages;
    if (!this.leaving && pages && this.raster) {
      const width = this.wantedWidth();
      const height = pageHeight(width, this.content?.top && this.content.aspect ? 1 / this.content.aspect : this.content?.aspect);
      const near = around(this.host.view.opened())
        .slice(0, 4)
        .filter((n) => n >= 1 && n <= pages.length && pages[n - 1]?.trim());
      const gen = this.gen;
      this.leaving = Promise.all(near.map(async (n) => ({ n, ...(await this.draw(n, width, height)) }))).then((r) => {
        if (gen === this.gen) this.ready = r;
        this.host.wake();
      });
    }
    if (!folded || !this.ready) return;
    const ready = this.ready;
    this.frieze = false;
    this.release();
    this.ensureStore();
    // The store is new: its first layers take the pages drawn for it, at once.
    ready.forEach(({ n, image, light }, layer) => {
      if (!image || layer >= this.holds.length) return;
      this.put(layer, image, light);
      this.host.view.set_page_layer(this.book, n - 1, layer);
      this.holds[layer] = n;
      this.placed.set(n, layer);
      this.stamps[layer] = this.stamp;
      if (!light) this.keepHalf(n);
    });
    this.host.wake();
  }

  /** Page `n` drawn `width` × `height` (and its gold white, if it may lay gold). */
  private async draw(n: number, width: number, height: number): Promise<Drawn> {
    const gilt = this.raster?.gilt(n);
    const image = (await this.raster?.image(n, width, height, gilt ? "#000" : undefined)) ?? null;
    const light = gilt && image ? ((await this.raster?.image(n, width, height, "#fff")) ?? null) : null;
    return { image, light };
  }

  /** Page `n` drawn for the store's size, once (a frieze's decode several at a time). */
  private decode(n: number): Promise<Drawn> {
    let p = this.decoding.get(n);
    if (!p) {
      p = this.draw(n, this.size.width, this.size.height);
      this.decoding.set(n, p);
    }
    return p;
  }

  /** Puts a page drawn into layer `layer`, every level at once (`turned`: a page as drawn, which a right-to-left book's mirrors and a top-bound book's turns). */
  private put(layer: number, image: HTMLImageElement | ImageBitmap, light: HTMLImageElement | null, turned = true): void {
    const mirror = turned && this.content?.dir === "rtl" && !this.content.top;
    const levels = light && image instanceof HTMLImageElement ? this.gild(image, light, mirror) : null;
    if (levels) {
      levels.forEach((p, level) => this.writeLevel(layer, level, p));
      this.host.view.set_gilt(true);
      return;
    }
    drawLevels(image, this.levels, "#fff", 0, this.levels.length, mirror, turned && this.content?.top);
    if (this.pixels) for (let level = 0; level < this.levels.length; level++) this.write(layer, level);
    else this.copy(layer);
  }

  /** Works out which pages are wanted now (after the engine has moved) and starts drawing those missing. */
  update(): void {
    const pages = this.pages;
    if (this.destroyed || !pages || this.book < 0) return;
    // An accordion's strip pulled out, or folding back: a store for what it shows.
    const strip = this.host.view.strip(0, 0, 0);
    const out = (strip & (STRIP_OUT | STRIP_GOING)) !== 0;
    if (out && !this.frieze) this.enterFrieze();
    else if (this.frieze && !(strip & STRIP_GOING)) this.leaveFrieze(!out);
    else if (this.frieze && this.leaving) {
      // Pulled out again before it was in.
      this.leaving = null;
      this.ready = null;
    }
    const frieze = this.frieze;
    // A shut book shows none of its pages (the endpapers are drawn without them): nothing is drawn,
    // nor the store made, until it opens.
    if (!this.size.width && !this.host.view.is_open()) return;
    this.ensureStore();
    const view = this.host.view;
    const split = view.opened();
    const heading = view.heading();
    const near = around(heading);
    const here = around(split);
    const drawn = [...view.pages_drawn()].map((p) => p + 1);
    // The way the turns are going: the small copies lead that way.
    if (heading !== this.headed) {
      const now = performance.now();
      this.back = heading < this.headed;
      this.quick = now - this.turned < RIFFLE_MS;
      this.turned = now;
    }
    this.headed = heading;
    this.drawn = drawn;
    const order = frieze ? drawn : [...near.slice(0, 4), ...here.slice(0, 4), ...drawn, ...near.slice(4), ...here.slice(4)];
    const wanted: number[] = [];
    for (const n of order) {
      if (n < 1 || n > pages.length || wanted.includes(n) || this.blank.has(n) || !pages[n - 1]?.trim()) continue;
      wanted.push(n);
      if (wanted.length === this.holds.length) break;
    }
    this.wanted = wanted;
    this.stamp++;
    for (const n of wanted) {
      const layer = this.placed.get(n);
      if (layer != null) this.stamps[layer] = this.stamp;
    }
    void this.run();
    if (!frieze) void this.sheets();
  }

  /** What a page without its own image up is drawn from: its small copy's cell (`−2 − cell`), or blank paper (−1). */
  private fallback(n: number): number {
    const cell = this.smallOf.get(n);
    return cell == null ? -1 : -2 - cell;
  }

  /**
   * The pages that should have small copies now, nearest the reading index `s` first, three ahead
   * (the way the turns are going) for each one behind, after the pages drawn now, as many as the atlas
   * holds.
   */
  private nearby(s: number): number[] {
    const pages = this.pages ?? [];
    const printed = (n: number) => !!pages[n - 1]?.trim() && !this.blank.has(n) && !this.unsheeted.has(n);
    return pagesNear(s, pages.length, this.small.length, printed, this.drawn, this.back, this.quick && performance.now() - this.turned < RIFFLE_MS);
  }

  /**
   * Draws small copies of the pages round where the reading index is heading that have none, a sheet
   * at a time, into free cells and those of pages no longer near.
   */
  private async sheets(): Promise<void> {
    if (this.sheeting || !this.cells || !this.raster) return;
    this.sheeting = true;
    try {
      for (;;) {
        const gen = this.gen;
        const near = this.nearby(this.host.view.heading());
        const missing = near.filter((n) => !this.smallOf.has(n)).slice(0, SHEET);
        if (!missing.length || this.destroyed || this.frieze) return;
        const cw = this.size.width / this.cells;
        const ch = Math.round(this.size.height / this.cells);
        const sheet = await this.raster.sheet(missing, cw, ch, 4);
        if (this.destroyed || gen !== this.gen) return;
        if (!sheet) {
          // (A sheet that can't be drawn: its pages do without, as before.)
          for (const n of missing) this.unsheeted.add(n);
          continue;
        }
        await afterFrame(this.host.busy());
        if (this.destroyed || gen !== this.gen) return;
        const wanted = new Set(this.nearby(this.host.view.heading()));
        missing.forEach((n, i) => {
          // A free cell, or that of a page no longer near.
          let cell = this.small.indexOf(0);
          if (cell < 0) cell = this.small.findIndex((p) => !wanted.has(p));
          if (cell < 0) return;
          const old = this.small[cell];
          if (old) {
            this.smallOf.delete(old);
            if (!this.placed.has(old)) this.host.view.set_page_layer(this.book, old - 1, -1);
          }
          this.putSmall(cell, sheet, (i % 4) * cw, Math.floor(i / 4) * ch, cw, ch);
          this.small[cell] = n;
          this.smallOf.set(n, cell);
          if (!this.placed.has(n)) this.host.view.set_page_layer(this.book, n - 1, -2 - cell);
        });
        this.host.wake();
        await afterFrame(this.host.busy());
        if (this.destroyed || gen !== this.gen) return;
      }
    } finally {
      this.sheeting = false;
    }
  }

  /**
   * Puts a sheet's cell (`sw` × `sh` at `sx`, `sy`) in the atlas's cell `cell`, every mip level: drawn
   * into the atlas's canvases (as a page is into its own, mirrored or turned with it) and its pixels
   * written to the store.
   */
  private putSmall(cell: number, sheet: HTMLImageElement, sx: number, sy: number, sw: number, sh: number): void {
    const { width, height } = this.size;
    const k = this.cells;
    const [col, row] = [cell % k, Math.floor(cell / k)];
    let [x0, y0] = [(col * width) / k, Math.round((row * height) / k)];
    let [x1, y1] = [((col + 1) * width) / k, Math.round(((row + 1) * height) / k)];
    const mirror = this.content?.dir === "rtl" && !this.content.top;
    this.atlas.forEach((c, level) => {
      const g = c.getContext("2d");
      if (!g) return;
      g.imageSmoothingEnabled = true;
      if (level === 0) {
        g.imageSmoothingQuality = "high";
        g.fillStyle = "#fff";
        g.fillRect(x0, y0, x1 - x0, y1 - y0);
        g.save();
        g.beginPath();
        g.rect(x0, y0, x1 - x0, y1 - y0);
        g.clip();
        if (this.content?.top) {
          // As `drawLevels` turns a top-bound page a quarter into its layer, into this cell.
          g.setTransform(0, -(y1 - y0), x1 - x0, 0, x0, y1);
          g.drawImage(sheet, sx, sy, sw, sh, 0, 0, 1, 1);
        } else {
          if (mirror) g.setTransform(-1, 0, 0, 1, x0 + x1, 0);
          g.drawImage(sheet, sx, sy, sw, sh, x0, y0, x1 - x0, y1 - y0);
        }
        g.restore();
      } else {
        // Each smaller level from the one before, over the cell's own texels (and the odd one it shares).
        [x0, y0, x1, y1] = [Math.floor(x0 / 2), Math.floor(y0 / 2), Math.min(c.width, Math.ceil(x1 / 2)), Math.min(c.height, Math.ceil(y1 / 2))];
        if (x1 <= x0 || y1 <= y0) return;
        g.imageSmoothingQuality = "low";
        g.drawImage(this.atlas[level - 1], 2 * x0, 2 * y0, 2 * (x1 - x0), 2 * (y1 - y0), x0, y0, x1 - x0, y1 - y0);
      }
      const data = g.getImageData(x0, y0, x1 - x0, y1 - y0).data;
      this.host.view.upload_pixels(false, this.holds.length, level, x0, y0, x1 - x0, y1 - y0, new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
    });
  }

  /** The next page to draw, and the layer it goes in (free, or the one least recently wanted that isn't wanted now). */
  private next(): { n: number; layer: number } | null {
    const n = this.wanted.find((p) => !this.placed.has(p) && !this.holds.includes(p) && !this.blank.has(p));
    if (n == null) return null;
    let layer = this.holds.indexOf(0);
    if (layer < 0) {
      let oldest = Infinity;
      this.holds.forEach((p, i) => {
        if (!this.wanted.includes(p) && this.stamps[i] < oldest) {
          oldest = this.stamps[i];
          layer = i;
        }
      });
    }
    return layer < 0 ? null : { n, layer };
  }

  private async run(): Promise<void> {
    if (this.running) return;
    this.running = true;
    try {
      for (let job = this.next(); job && !this.destroyed; job = this.next()) {
        const { n, layer } = job;
        const gen = this.gen;
        // The layer's old page goes back to blank paper before anything else is put there.
        const old = this.holds[layer];
        if (old) {
          this.placed.delete(old);
          this.host.view.set_page_layer(this.book, old - 1, this.fallback(old));
        }
        this.holds[layer] = n;
        // A frieze's pages are small and many: the next few decode meanwhile.
        if (this.frieze)
          for (const p of this.wanted.filter((p) => p !== n && !this.placed.has(p) && !this.blank.has(p)).slice(0, FRIEZE_DECODES - 1)) void this.decode(p);
        // A page that may lay gold is drawn twice, its gold black and white, for where it lies.
        const { image, light } = await this.decode(n);
        this.decoding.delete(n);
        if (this.destroyed || gen !== this.gen) continue;
        if (!image) {
          this.holds[layer] = 0;
          this.blank.add(n);
          continue;
        }
        await afterFrame(this.host.busy());
        if (this.destroyed || gen !== this.gen) continue;
        if (this.frieze) {
          this.put(layer, image, light);
          this.host.view.set_page_layer(this.book, n - 1, layer);
          this.placed.set(n, layer);
          this.stamps[layer] = this.stamp;
          this.host.wake();
          continue;
        }
        // A right-to-left book is drawn mirrored: its pages go in mirrored, to read the right way round.
        const mirror = this.content?.dir === "rtl" && !this.content.top;
        const levels = light ? this.gild(image, light, mirror) : null;
        if (levels) this.writeLevel(layer, 0, levels[0]);
        else {
          drawLevels(image, this.levels, "#fff", 0, 1, mirror, this.content?.top);
          if (this.pixels) this.write(layer, 0);
        }
        await afterFrame(this.host.busy());
        if (this.destroyed || gen !== this.gen) continue;
        if (levels) {
          for (let level = 1; level < levels.length; level++) this.writeLevel(layer, level, levels[level]);
          this.host.view.set_gilt(true);
        } else {
          drawLevels(image, this.levels, "#fff", 1);
          if (this.pixels) for (let level = 1; level < this.levels.length; level++) this.write(layer, level);
          else this.copy(layer);
        }
        this.host.view.set_page_layer(this.book, n - 1, layer);
        this.placed.set(n, layer);
        this.stamps[layer] = this.stamp;
        if (!levels) this.keepHalf(n);
        this.host.wake();
      }
    } finally {
      this.running = false;
    }
  }

  /** The browser copies each level's canvas into layer `layer`; two slow pages in a row switch to writing pixels. */
  private copy(layer: number): void {
    const t = performance.now();
    this.levels.forEach((c, level) => this.host.view.upload(false, layer, level, c));
    this.slow = performance.now() - t > SLOW_COPY_MS ? this.slow + 1 : 0;
    if (this.slow >= 2) {
      this.pixels = true;
      this.levels = levelCanvases(this.size.width, this.size.height, true);
    }
  }

  /**
   * A gilt page's levels as pixels (gold in the alpha, which a canvas would premultiply away), from its
   * two drawings; null when it shows no gold after all.
   */
  private gild(dark: HTMLImageElement, light: HTMLImageElement, mirror: boolean): Pixels[] | null {
    const { width, height } = this.size;
    if (!this.gilt.length)
      this.gilt = [0, 1].map(() => {
        const c = document.createElement("canvas");
        c.width = width;
        c.height = height;
        c.getContext("2d", { willReadFrequently: true });
        return c;
      });
    const [a, b] = [dark, light].map((image, i) => {
      drawLevels(image, [this.gilt[i]], "#fff", 0, 1, mirror, this.content?.top);
      return this.gilt[i].getContext("2d")?.getImageData(0, 0, width, height).data;
    });
    return a && b ? giltLevels(a, b, width, height) : null;
  }

  private writeLevel(layer: number, level: number, p: Pixels): void {
    this.host.view.upload_pixels(false, layer, level, 0, 0, p.width, p.height, new Uint8Array(p.data.buffer, p.data.byteOffset, p.data.byteLength));
  }

  /** Writes a level's pixels into layer `layer` (its canvas is kept in memory, so reading it waits on nothing). */
  private write(layer: number, level: number): void {
    const c = this.levels[level];
    const data = c.getContext("2d")?.getImageData(0, 0, c.width, c.height).data;
    if (data) this.host.view.upload_pixels(false, layer, level, 0, 0, c.width, c.height, new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
  }

  destroy(): void {
    this.destroyed = true;
  }
}
