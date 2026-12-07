/**
 * Covers' videos and animated images: a chunk of its own, loaded the first time a cover has one.
 *
 * A moving cover is drawn into the store as any other, at the frame its art is at; its moving parts
 * are then kept as strips (the moving regions widened to whole blocks of the smallest mip, so every
 * mip of the strip is exact), and as frames come each strip is drawn again from what was painted
 * (the rest of the cover, the foil, and `draw`'s art over the moving parts) and only that strip goes
 * up, with its mips. The book in hand moves its whole art up to 30 frames a second; a shelf's other
 * books on screen move only their spines, 10 a second, and hold still while the scene moves; nothing
 * moves off screen, while the book in hand is open, while the page is hidden or with reduced motion.
 *
 * The main thread only draws each strip on a GPU canvas and writes the result into the store: reading
 * it back, putting the foil in its alpha and making its mips happen in a worker (reading a frame back
 * on the main thread waits for the GPU, which on WebGL is busy drawing the scene). A video's frame,
 * when a whole cover is drawn again, is read back there too.
 */

import type { BookView } from "../wasm/pkg/books3d_web.js";
import {
  canvas,
  metalSwatch,
  mirrorParts,
  partsOf,
  placeParts,
  sourcesOf,
  turnBoard,
  turnBoards,
  type Cover,
  type CoverLayout,
  type CoverLook,
  type CoverRect,
  type CoverSource,
  type Place,
} from "./covers.ts";

/** The book in hand's most frames a second, and a shelf's other books'. */
const HAND_FPS = 30;
const ROW_FPS = 10;

/** Resolves once `video` has a frame to draw (or rejects if it can't be played). */
function firstFrame(video: HTMLVideoElement): Promise<void> {
  if (video.readyState >= 2) return Promise.resolve();
  return new Promise((resolve, reject) => {
    const done = () => {
      video.removeEventListener("loadeddata", done);
      video.removeEventListener("error", fail);
      resolve();
    };
    const fail = () => {
      video.removeEventListener("loadeddata", done);
      video.removeEventListener("error", fail);
      reject(new Error(`books3d: the video ${video.currentSrc || ""} could not be played`));
    };
    video.addEventListener("loadeddata", done);
    video.addEventListener("error", fail);
  });
}

/** A muted, looping, inline video of a URL or a Blob, loading (not playing). */
function makeVideo(s: string | Blob): { video: HTMLVideoElement; url: string | null } {
  const video = document.createElement("video");
  video.muted = true;
  video.defaultMuted = true;
  video.loop = true;
  video.playsInline = true;
  video.preload = "auto";
  video.crossOrigin = "anonymous";
  const url = typeof s === "string" ? null : URL.createObjectURL(s);
  video.src = url ?? (s as string);
  return { video, url };
}

/** Lets a video we made go: its decoder, its buffers and its Blob's URL. */
function freeVideo(video: HTMLVideoElement, url: string | null): void {
  video.pause();
  video.removeAttribute("src");
  video.load();
  if (url) URL.revokeObjectURL(url);
}

const stills = new Map<string, Promise<HTMLCanvasElement>>();
const blobStills = new WeakMap<Blob, Promise<HTMLCanvasElement>>();

/** A video's first frame, as a canvas (the video is let go once it is drawn); once per source. */
export function videoStill(s: string | Blob): Promise<HTMLCanvasElement> {
  let p = typeof s === "string" ? stills.get(s) : blobStills.get(s);
  if (!p) {
    p = (async () => {
      const { video, url } = makeVideo(s);
      try {
        await firstFrame(video);
        const c = document.createElement("canvas");
        c.width = video.videoWidth;
        c.height = video.videoHeight;
        c.getContext("2d")?.drawImage(video, 0, 0);
        return c;
      } finally {
        freeVideo(video, url);
      }
    })();
    // A Blob's still goes with the Blob; a URL's stays, as an image's does.
    if (typeof s === "string") stills.set(s, p);
    else blobStills.set(s, p);
  }
  return p;
}

/** A video or an animated image, decoded as it plays. */
interface Clip {
  /** The frame it is at (null until the first). */
  readonly frame: CanvasImageSource | null;
  width: number;
  height: number;
  /** Whether it moves: a video does; an image only with more than one frame and a decoder. */
  moving: boolean;
  /** The frame it is at, for drawing on canvases kept in memory (read back once, however often it is drawn). */
  still(): Promise<CanvasImageSource | null>;
  readonly ready: Promise<void>;
  /** Called as each new frame comes, while playing. */
  onFrame: (() => void) | null;
  /** The books it moves on. */
  users: number;
  play(on: boolean): void;
  destroy(): void;
}

/** A video: one we made of a URL or a Blob (played and paused here), or a `<video>` given (played by its owner: its frames are only watched). */
class VideoClip implements Clip {
  width = 0;
  height = 0;
  moving = true;
  readonly ready: Promise<void>;
  onFrame: (() => void) | null = null;
  users = 0;
  private readonly video: HTMLVideoElement;
  private readonly url: string | null = null;
  private readonly owned: boolean;
  private on = false;
  private handle = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private shown = -1;

  /**
   * `read` reads an image back off the main thread (a video's frame lives on the GPU, and reading it
   * back here waits for the GPU, which on WebGL is busy drawing).
   */
  constructor(
    s: HTMLVideoElement | string | Blob,
    private readonly read: (image: ImageBitmap) => Promise<ImageData>,
  ) {
    this.owned = typeof s === "string" || s instanceof Blob;
    if (typeof s === "string" || s instanceof Blob) ({ video: this.video, url: this.url } = makeVideo(s));
    else this.video = s;
    this.ready = firstFrame(this.video).then(() => {
      this.width = this.video.videoWidth;
      this.height = this.video.videoHeight;
    });
  }

  get frame(): CanvasImageSource {
    return this.video;
  }

  private snap: CanvasRenderingContext2D | null = null;
  private snapAt = -1;

  async still(): Promise<CanvasImageSource> {
    const v = this.video;
    const at = v.currentTime;
    if (!this.snap || this.snapAt !== at) {
      this.snap ??= canvas(this.width, this.height);
      try {
        this.snap.putImageData(await this.read(await createImageBitmap(v)), 0, 0);
      } catch {
        this.snap.drawImage(v, 0, 0, this.width, this.height);
      }
      this.snapAt = at;
    }
    return this.snap.canvas;
  }

  play(on: boolean): void {
    if (on === this.on) return;
    this.on = on;
    const v = this.video;
    if (!on) {
      if (this.owned) v.pause();
      if (this.handle) v.cancelVideoFrameCallback(this.handle);
      this.handle = 0;
      clearTimeout(this.timer);
      return;
    }
    if (this.owned) v.play().catch(() => {});
    if (typeof HTMLVideoElement.prototype.requestVideoFrameCallback === "function") {
      const next = () => {
        this.handle = v.requestVideoFrameCallback(() => {
          if (!this.on) return;
          next();
          this.onFrame?.();
        });
      };
      next();
    } else {
      // No frame callbacks: look 30 times a second whether the video has moved on.
      const look = () => {
        if (!this.on) return;
        this.timer = setTimeout(look, 1000 / 30);
        if (v.currentTime !== this.shown && v.readyState >= 2) {
          this.shown = v.currentTime;
          this.onFrame?.();
        }
      };
      look();
    }
  }

  destroy(): void {
    this.play(false);
    if (this.owned) freeVideo(this.video, this.url);
  }
}

/** An image's type from its first bytes (an image decoder wants it). */
function imageType(b: Uint8Array): string | null {
  const at = (i: number, n: number) => String.fromCharCode(...b.subarray(i, i + n));
  if (at(0, 4) === "GIF8") return "image/gif";
  if (at(1, 3) === "PNG") return "image/png";
  if (at(0, 4) === "RIFF" && at(8, 4) === "WEBP") return "image/webp";
  if (at(4, 4) === "ftyp") return "image/avif";
  return null;
}

/** An animated image (GIF, WebP, APNG, AVIF), decoded a frame at a time by WebCodecs' `ImageDecoder` into a canvas. */
class ImageClip implements Clip {
  frame: HTMLCanvasElement | null = null;
  width = 0;
  height = 0;
  moving = false;
  readonly ready: Promise<void>;
  onFrame: (() => void) | null = null;
  users = 0;
  private decoder: ImageDecoder | null = null;
  private g: CanvasRenderingContext2D | null = null;
  private count = 0;
  private repeats = Infinity;
  private index = 0;
  private loops = 0;
  private on = false;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** When the frame shown is due to give way (performance.now()). */
  private due = 0;
  /** The next frame, decoded ahead. */
  private ahead: { index: number; result: Promise<ImageDecodeResult> } | null = null;
  private dead = false;

  constructor(s: string | Blob) {
    this.ready = this.open(s).catch(() => {
      this.moving = false;
    });
  }

  private async open(s: string | Blob): Promise<void> {
    if (typeof ImageDecoder === "undefined") return;
    let data: ArrayBuffer;
    let type: string;
    if (typeof s === "string") {
      const r = await fetch(s, { mode: "cors" });
      if (!r.ok) return;
      data = await r.arrayBuffer();
      type = r.headers.get("content-type")?.split(";")[0] ?? "";
    } else {
      data = await s.arrayBuffer();
      type = s.type;
    }
    type = imageType(new Uint8Array(data, 0, Math.min(16, data.byteLength))) ?? type;
    if (!type || this.dead || !(await ImageDecoder.isTypeSupported(type)) || this.dead) return;
    const d = new ImageDecoder({ data, type });
    this.decoder = d;
    await d.tracks.ready;
    const track = d.tracks.selectedTrack;
    if (!track?.animated) return;
    await d.completed;
    this.count = track.frameCount;
    this.repeats = track.repetitionCount;
    if (this.count < 2 || this.dead) return;
    this.show(await d.decode({ frameIndex: 0 }));
    this.moving = true;
  }

  /** Shows a decoded frame (and lets it go), and works out when it gives way. */
  still(): Promise<CanvasImageSource | null> {
    return Promise.resolve(this.frame);
  }

  private show({ image }: ImageDecodeResult): void {
    const w = image.displayWidth;
    const h = image.displayHeight;
    if (!this.g) {
      this.g = canvas(w, h);
      this.frame = this.g.canvas;
      this.width = w;
      this.height = h;
    }
    this.g.clearRect(0, 0, this.width, this.height);
    this.g.drawImage(image, 0, 0, this.width, this.height);
    // Browsers show a frame of 10 ms or less for 100 ms, as old GIFs expect.
    const ms = (image.duration ?? 0) / 1000;
    this.due = performance.now() + (ms > 10 ? ms : 100);
    image.close();
  }

  play(on: boolean): void {
    if (on === this.on || !this.moving) return;
    this.on = on;
    clearTimeout(this.timer);
    if (on) this.timer = setTimeout(() => void this.step(), Math.max(0, this.due - performance.now()));
  }

  private async step(): Promise<void> {
    const d = this.decoder;
    if (!d || !this.on || this.dead) return;
    let i = this.index + 1;
    if (i >= this.count) {
      // Played as often as the image asks (most loop for good).
      if (++this.loops > this.repeats) return;
      i = 0;
    }
    try {
      const next = this.ahead?.index === i ? this.ahead.result : d.decode({ frameIndex: i });
      this.ahead = null;
      const r = await next;
      if (this.dead) {
        r.image.close();
        return;
      }
      this.show(r);
      this.index = i;
      this.onFrame?.();
      const j = i + 1 < this.count ? i + 1 : 0;
      this.ahead = { index: j, result: d.decode({ frameIndex: j }) };
    } catch {
      this.moving = false;
      return;
    }
    if (this.on) this.timer = setTimeout(() => void this.step(), Math.max(0, this.due - performance.now()));
  }

  destroy(): void {
    this.dead = true;
    this.on = false;
    clearTimeout(this.timer);
    void this.ahead?.result.then(
      (r) => r.image.close(),
      () => {},
    );
    this.ahead = null;
    this.decoder?.close();
    this.decoder = null;
  }
}

/** A canvas drawn on by the GPU (where the browser does): never read back here, so it stays there. */
function gpuCanvas(w: number, h: number): CanvasRenderingContext2D {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const g = c.getContext("2d");
  if (!g) throw new Error("books3d: no 2D canvas");
  return g;
}

/**
 * Halves an RGBA image as `covers.ts`'s `halve` does (an exact 2 × 2 box, rounded), a pixel at a time:
 * two channels to a 32-bit word, each in 16 bits. Self-contained: it also runs in the worker.
 */
function halve32(src: Int32Array, w: number, h: number): Int32Array<ArrayBuffer> {
  const nw = w >> 1;
  const nh = h >> 1;
  const out = new Int32Array(nw * nh);
  const M = 0x00ff00ff;
  for (let y = 0, o = 0; y < nh; y++) {
    let a = 2 * y * w;
    let b = a + w;
    for (let x = 0; x < nw; x++, o++, a += 2, b += 2) {
      const p = src[a];
      const q = src[a + 1];
      const r = src[b];
      const t = src[b + 1];
      const lo = (p & M) + (q & M) + (r & M) + (t & M) + 0x00020002;
      const hi = ((p >>> 8) & M) + ((q >>> 8) & M) + ((r >>> 8) & M) + ((t >>> 8) & M) + 0x00020002;
      out[o] = ((lo >>> 2) & M) | (((hi >>> 2) & M) << 8);
    }
  }
  return out;
}

/**
 * Reads a drawn strip back (on a canvas kept in memory), puts the foil in its alpha and makes its mips.
 * Self-contained (`halve` is passed in): it runs in the worker, or here where there is none.
 */
function finish(
  g: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
  image: ImageBitmap,
  foil: Uint8Array,
  levels: number,
  halve: typeof halve32,
): Int32Array<ArrayBuffer>[] {
  const w = image.width;
  const h = image.height;
  g.drawImage(image, 0, 0);
  image.close();
  const d = new Int32Array(g.getImageData(0, 0, w, h).data.buffer);
  for (let m = 0; m < d.length; m++) d[m] = (d[m] & 0xffffff) | (foil[m] << 24);
  const out = [d];
  for (let l = 1; l < levels; l++) out.push(halve(out[l - 1], w >> (l - 1), h >> (l - 1)));
  return out;
}

/** The worker that reads strips back and makes their mips, off the main thread. */
const WORKER = `"use strict";
const halve = ${halve32.toString()};
const finish = ${finish.toString()};
const foils = new Map();
const canvases = new Map();
const canvasFor = (w, h) => {
  const key = w + "x" + h;
  let g = canvases.get(key);
  if (!g) canvases.set(key, (g = new OffscreenCanvas(w, h).getContext("2d", { willReadFrequently: true })));
  return g;
};
onmessage = ({ data: m }) => {
  if (m.foil) return void foils.set(m.id, m.foil);
  if (m.drop) return void foils.delete(m.id);
  if (m.read) {
    const { width: w, height: h } = m.image;
    const g = canvasFor(w, h);
    g.drawImage(m.image, 0, 0);
    m.image.close();
    const data = g.getImageData(0, 0, w, h);
    return void postMessage({ read: m.read, data }, [data.data.buffer]);
  }
  const out = finish(canvasFor(m.image.width, m.image.height), m.image, foils.get(m.id), m.levels, halve);
  postMessage({ id: m.id, out }, out.map((a) => a.buffer));
};`;

/** One moving region of a strip: where it goes (in the strip), the clip, and the share of its frame it shows. */
interface Run {
  /** The part it moves in (filled with the cloth, then the frame drawn clipped to it). */
  dest: CoverRect;
  /** Where the clip's whole frame goes (as placed: it may run past `dest`, or not fill it). */
  frame: CoverRect;
  clip: Clip;
  swatch: boolean;
  /** The part it moves in. */
  part: ReturnType<typeof partsOf>[number];
}

let strips = 0;

/**
 * A strip of a layer kept moving: `w` × `h` at x `x` of art layer `layer`, its moving runs drawn over
 * what was painted (`base`; the art's alpha from `foil`; `draw`'s art over the runs from `over`).
 */
class Strip {
  readonly id = ++strips;
  readonly g: CanvasRenderingContext2D;
  /** Waiting for its last drawing to come back (a frame that comes meanwhile is skipped). */
  busy = false;
  dead = false;

  constructor(
    readonly layer: number,
    readonly x: number,
    readonly w: number,
    readonly h: number,
    readonly levels: number,
    readonly runs: Run[],
    private readonly base: HTMLCanvasElement,
    private readonly over: HTMLCanvasElement | null,
    readonly foil: Uint8Array,
    private readonly look: CoverLook,
    private readonly mirror: boolean,
    private readonly turn: boolean,
  ) {
    this.g = gpuCanvas(w, h);
  }

  /** Draws the strip at its runs' frames (on the GPU). */
  draw(): void {
    const g = this.g;
    g.drawImage(this.base, 0, 0);
    for (const r of this.runs) {
      const f = r.clip.frame;
      if (!f || !r.clip.width) continue;
      const { x, y, width, height } = r.dest;
      g.save();
      g.beginPath();
      g.rect(x, y, width, height);
      g.clip();
      if (this.mirror) g.setTransform(-1, 0, 0, 1, 2 * x + width, 0);
      g.fillStyle = this.look.cover;
      g.fillRect(x, y, width, height);
      if (r.swatch) metalSwatch(g, r.dest, this.look.accent);
      // A top-bound book's boards are placed upright and turned a quarter into their regions, as
      // their still art is.
      if (this.turn && (r.part === "front" || r.part === "back")) {
        turnBoard(g, r.part, x, y, width, height);
        g.drawImage(f, r.frame.x - x, r.frame.y - y, r.frame.width, r.frame.height);
      } else g.drawImage(f, r.frame.x, r.frame.y, r.frame.width, r.frame.height);
      g.restore();
    }
    if (this.over) g.drawImage(this.over, 0, 0);
  }

  /** Writes the strip's levels into its layer. */
  write(view: BookView, out: Int32Array[]): void {
    out.forEach((d, l) => view.upload_pixels(true, this.layer, l, this.x >> l, 0, this.w >> l, this.h >> l, new Uint8Array(d.buffer)));
  }
}

/** A book just drawn into the store: where (its whole layer, or its slot, at x `x` of layer `layer`), and what was painted. */
export interface Drawn {
  i: number;
  layer: number;
  x: number;
  /** How the slot is drawn from the painted canvases (null: the whole layer, as painted). */
  place: Place | null;
  /** The art as written (its alpha the foil), as wide as the layer, or the slot. */
  art: Uint8ClampedArray;
  layout: CoverLayout;
  look: CoverLook;
  cover: Cover | null;
  rtl: boolean;
  /** Bound along the top: its boards' art is turned a quarter into the atlas. */
  top: boolean;
  levels: number;
}

interface Whole {
  full: Strip;
  spine: Strip | null;
}

/** A drawing's strips, waiting to be known current. */
export interface Caught {
  i: number;
  whole: Whole | null;
  slot: Strip | null;
  clips: Clip[];
}

export interface MotionHost {
  readonly view: BookView;
  readonly shelf: boolean;
  readonly canvas?: HTMLCanvasElement;
  /** The book in hand, and the first and last book a shelf shows. */
  focus(): number;
  shown(): [number, number];
  /** Whether the scene is moving: only the book in hand's cover goes up meanwhile. */
  moving(): boolean;
  wake(): void;
}

interface Moving {
  clips: Set<Clip>;
  whole: Whole | null;
  slot: Strip | null;
  /** The strip moving now (null: still), how often, and when it last went up. */
  strip: Strip | null;
  fps: number;
  last: number;
}

/** The moving covers of one cover store. */
export class Animator {
  private clips = new Map<CoverSource, Clip>();
  /** Sources found not to move (an image with one frame, or no decoder): drawn as stills. */
  private stills = new Set<CoverSource>();
  /** Clips asked for since the last drawing was handed on (kept until it is). */
  private fresh = new Set<Clip>();
  private books = new Map<number, Moving>();
  private live = new Map<number, Strip>();
  private reduced = matchMedia("(prefers-reduced-motion: reduce)");
  private offscreen = false;
  private observer: IntersectionObserver | null = null;
  /** The worker strips are read back in (null: none, they are read back here). */
  private worker: Worker | null = null;
  /** Strips sent to be read back and not back yet, and whether any written since the last frame asked for. */
  private waiting = 0;
  private wrote = false;
  /** The canvas strips are read back on without a worker (as large as the largest). */
  private reader: CanvasRenderingContext2D | null = null;
  private dead = false;

  constructor(private readonly host: MotionHost) {
    this.reduced.addEventListener("change", this.refresh);
    document.addEventListener("visibilitychange", this.refresh);
    if (host.canvas && typeof IntersectionObserver === "function") {
      this.observer = new IntersectionObserver((entries) => {
        this.offscreen = !entries[entries.length - 1].isIntersecting;
        this.refresh();
      });
      this.observer.observe(host.canvas);
    }
    if (typeof OffscreenCanvas === "function") {
      const url = URL.createObjectURL(new Blob([WORKER], { type: "text/javascript" }));
      try {
        this.worker = new Worker(url);
        this.worker.onmessage = ({ data }: MessageEvent<{ id: number; out: Int32Array[]; read?: number; data?: ImageData }>) => {
          if (data.read) {
            this.reads.get(data.read)?.[0](data.data as ImageData);
            this.reads.delete(data.read);
          } else this.done(this.live.get(data.id), data.out);
        };
        // A worker that can't run (a strict content security policy): strips are read back here.
        this.worker.onerror = () => this.fallBack();
      } catch {
        this.worker = null;
      } finally {
        URL.revokeObjectURL(url);
      }
    }
  }

  /** Images being read back in the worker, by number. */
  private reads = new Map<number, [(data: ImageData) => void, (e: Error) => void]>();
  private nextRead = 0;

  /** Reads an image back: in the worker, or here without one. */
  private readonly read = (image: ImageBitmap): Promise<ImageData> => {
    if (!this.worker) {
      const g = canvas(image.width, image.height);
      g.drawImage(image, 0, 0);
      image.close();
      return Promise.resolve(g.getImageData(0, 0, g.canvas.width, g.canvas.height));
    }
    const n = ++this.nextRead;
    return new Promise((resolve, reject) => {
      this.reads.set(n, [resolve, reject]);
      this.worker?.postMessage({ read: n, image }, [image]);
    });
  };

  /** The frame source `s` (a video, or an image that may be animated) is at, its clip made on first ask; null to draw it as a still. */
  async frame(s: CoverSource, kind: "video" | "image"): Promise<CanvasImageSource | null> {
    if (this.stills.has(s) || this.dead) return null;
    let c = this.clips.get(s);
    if (!c) {
      const clip: Clip = kind === "video" ? new VideoClip(s as HTMLVideoElement | string | Blob, this.read) : new ImageClip(s as string | Blob);
      clip.onFrame = () => this.tick(clip);
      this.clips.set(s, (c = clip));
    }
    this.fresh.add(c);
    await c.ready;
    if (c.moving) return await c.still();
    this.stills.add(s);
    return null;
  }

  /** The strips of a book just drawn (null if nothing in it moves). */
  capture(d: Drawn): Caught | null {
    const art = d.cover?.art;
    if (!art || this.dead) return null;
    const L = d.layout;
    const runs: Run[] = [];
    for (const placed of sourcesOf(art)) {
      const clip = this.clips.get(placed.source);
      if (!clip?.moving) continue;
      // Each part's place for the source (the boards at their own proportions, for a book of another shape).
      const fits = placeParts(L, placed, clip.width, clip.height);
      // Every part the region holds moves (each mirrored where it is, for a right-to-left book).
      const all = partsOf(L);
      const parts = placed.region === null ? all : placed.region === "case" ? all.filter((p) => p !== "swatch") : [placed.region];
      parts.forEach((part, k) => runs.push({ part, dest: L[part] ?? L.front, frame: (fits[k] ?? fits[0]).frame, clip, swatch: part === "swatch" }));
    }
    if (!runs.length) return null;
    // `draw`'s art, painted alone (it goes over the moving runs each frame).
    let over: CanvasRenderingContext2D | null = null;
    if (d.cover?.draw) {
      over = canvas(L.width, L.height);
      over.save();
      d.cover.draw(over, "art", L);
      over.restore();
      if (d.rtl) mirrorParts(over, L, 1);
      if (d.top) turnBoards(over, L, 1);
    }
    const spines = runs.filter((r) => r.part === "spine");
    const clips = [...new Set(runs.map((r) => r.clip))];
    if (!d.place) {
      const full = this.strip(d, runs, over);
      return { i: d.i, whole: { full, spine: spines.length ? this.strip(d, spines, over) : null }, slot: null, clips };
    }
    // A slot moves its spine only (drawn as it is, at its left).
    if (!spines.length) return null;
    const H = L.height;
    const slot = this.strip(
      d,
      spines.map((r) => ({ ...r, dest: { x: 0, y: 0, width: 0.15 * H, height: H }, frame: { ...r.frame, x: r.frame.x - r.dest.x } })),
      over,
    );
    return { i: d.i, whole: null, slot, clips };
  }

  /** A strip over `runs`, widened to whole blocks of the smallest mip. */
  private strip(d: Drawn, runs: Run[], over: CanvasRenderingContext2D | null): Strip {
    const H = d.layout.height;
    const block = 1 << (d.levels - 1);
    const from = Math.floor(Math.min(...runs.map((r) => r.dest.x)) / block) * block;
    const to = Math.min(d.place ? 0.375 * H : d.layout.width, Math.ceil(Math.max(...runs.map((r) => r.dest.x + r.dest.width)) / block) * block);
    const w = to - from;
    // A canvas of the strip on the GPU, from the painted canvas `src` (as it is, or placed in the slot).
    const cut = (src: HTMLCanvasElement) => {
      const g = gpuCanvas(w, H);
      if (d.place) d.place(g, src, 1);
      else g.drawImage(src, from, 0, w, H, 0, 0, w, H);
      return g;
    };
    const local = runs.map((r) => ({ ...r, dest: { ...r.dest, x: r.dest.x - from }, frame: { ...r.frame, x: r.frame.x - from } }));
    // The art as written: its colour (opaque) the strip's base, its alpha the foil.
    const stride = d.art.length / 4 / H;
    const foil = new Uint8Array(w * H);
    const rgb = new Uint8ClampedArray(4 * w * H);
    for (let y = 0, m = 0; y < H; y++) {
      for (let x = 0, o = 4 * (y * stride + from); x < w; x++, m++, o += 4) {
        rgb[4 * m] = d.art[o];
        rgb[4 * m + 1] = d.art[o + 1];
        rgb[4 * m + 2] = d.art[o + 2];
        rgb[4 * m + 3] = 255;
        foil[m] = d.art[o + 3];
      }
    }
    const base = gpuCanvas(w, H);
    base.putImageData(new ImageData(rgb, w, H), 0, 0);
    let top: HTMLCanvasElement | null = null;
    if (over) {
      // Only over the runs: everywhere else it is in the painted art already.
      const g = cut(over.canvas);
      g.globalCompositeOperation = "destination-in";
      g.beginPath();
      for (const r of local) g.rect(r.dest.x, r.dest.y, r.dest.width, r.dest.height);
      g.fill();
      top = g.canvas;
    }
    const s = new Strip(d.layer, d.x + from, w, H, d.levels, local, base.canvas, top, foil, d.look, d.rtl, d.top);
    this.live.set(s.id, s);
    this.worker?.postMessage({ id: s.id, foil });
    return s;
  }

  /** A strip goes (its book changed, or lost its layer). */
  private retire(s: Strip | null | undefined): void {
    if (!s || s.dead) return;
    s.dead = true;
    this.live.delete(s.id);
    this.worker?.postMessage({ id: s.id, drop: true });
  }

  /** Hands on a current drawing's strips. */
  commit(c: Caught): void {
    if (this.dead) return;
    let m = this.books.get(c.i);
    if (!m) this.books.set(c.i, (m = { clips: new Set(), whole: null, slot: null, strip: null, fps: ROW_FPS, last: 0 }));
    if (c.whole) {
      this.retire(m.whole?.full);
      this.retire(m.whole?.spine);
      m.whole = c.whole;
    }
    if (c.slot) {
      this.retire(m.slot);
      m.slot = c.slot;
    }
    for (const clip of c.clips) {
      if (m.clips.has(clip)) continue;
      m.clips.add(clip);
      clip.users++;
    }
    this.fresh.clear();
    this.sweep();
    this.refresh();
  }

  /** Book `i` lost its whole layer. */
  release(i: number): void {
    const m = this.books.get(i);
    if (!m) return;
    this.retire(m.whole?.full);
    this.retire(m.whole?.spine);
    m.whole = null;
    this.refresh();
  }

  /** Book `i`'s cover changed: its strips go. */
  drop(i: number): void {
    const m = this.books.get(i);
    if (!m) return;
    this.books.delete(i);
    this.retire(m.whole?.full);
    this.retire(m.whole?.spine);
    this.retire(m.slot);
    // Its clips wait for the next drawing (a cover changed to the same video goes on playing it, not
    // loading it again); the ones it doesn't take go then.
    for (const c of m.clips) {
      c.users--;
      this.fresh.add(c);
    }
    this.refresh();
  }

  /** Lets clips no book uses go. */
  private sweep(): void {
    for (const [s, c] of this.clips) {
      if (c.users > 0 || this.fresh.has(c)) continue;
      c.destroy();
      this.clips.delete(s);
    }
  }

  /** Works out which books move, and how often, and plays the clips they need. */
  readonly refresh = (): void => {
    const still = this.dead || document.hidden || this.reduced.matches || this.offscreen || this.host.view.is_open();
    const focus = this.host.focus();
    const [lo, hi] = this.host.shown();
    const wanted = new Set<Clip>();
    for (const [i, m] of this.books) {
      const hand = i === focus;
      m.strip = still ? null : hand ? (m.whole?.full ?? m.slot) : this.host.shelf && i >= lo && i <= hi ? (m.whole?.spine ?? m.slot) : null;
      m.fps = hand ? HAND_FPS : ROW_FPS;
      for (const r of m.strip?.runs ?? []) wanted.add(r.clip);
    }
    for (const c of this.clips.values()) c.play(wanted.has(c));
  };

  /** A clip has a new frame: the strips showing it that are due are drawn and sent to be read back. */
  private tick(clip: Clip): void {
    const now = performance.now();
    const moving = this.host.moving();
    for (const m of this.books.values()) {
      const s = m.strip;
      if (!s || s.busy || !s.runs.some((r) => r.clip === clip) || now - m.last < 1000 / m.fps - 4 || (moving && m.fps !== HAND_FPS)) continue;
      m.last = now;
      s.busy = true;
      this.waiting++;
      s.draw();
      createImageBitmap(s.g.canvas).then(
        (image) => {
          if (s.dead) {
            image.close();
            return this.done(undefined, []);
          }
          if (this.worker) return this.worker.postMessage({ id: s.id, image, levels: s.levels }, [image]);
          try {
            const r = this.reader;
            if (!r || r.canvas.width < s.w || r.canvas.height < s.h)
              this.reader = canvas(Math.max(s.w, r?.canvas.width ?? 0), Math.max(s.h, r?.canvas.height ?? 0));
            this.done(s, finish(this.reader ?? canvas(s.w, s.h), image, s.foil, s.levels, halve32));
          } catch (e) {
            console.warn("books3d: a moving cover could not be drawn", e);
            this.retire(s);
            this.done(undefined, []);
          }
        },
        () => {
          s.busy = false;
          this.done(undefined, []);
        },
      );
    }
  }

  /** A strip read back: its levels go up, and once every strip sent off is back, a frame is drawn (one for them all). */
  private done(s: Strip | undefined, out: Int32Array[]): void {
    this.waiting = Math.max(0, this.waiting - 1);
    if (this.dead) return;
    if (s && !s.dead) {
      s.busy = false;
      try {
        s.write(this.host.view, out);
        this.wrote = true;
      } catch (e) {
        console.warn("books3d: a moving cover could not be drawn", e);
        this.retire(s);
      }
    }
    if (this.waiting === 0 && this.wrote) {
      this.wrote = false;
      this.host.wake();
    }
  }

  /** The worker failed: strips are read back here from now on (any waiting are drawn again at their next frame). */
  private fallBack(): void {
    this.worker?.terminate();
    this.worker = null;
    this.waiting = 0;
    for (const s of this.live.values()) s.busy = false;
    this.dropReads();
  }

  /** Images sent to be read back that won't come back: their stills are read here. */
  private dropReads(): void {
    for (const [, reject] of this.reads.values()) reject(new Error("books3d: no worker"));
    this.reads.clear();
  }

  destroy(): void {
    this.dead = true;
    this.reduced.removeEventListener("change", this.refresh);
    document.removeEventListener("visibilitychange", this.refresh);
    this.observer?.disconnect();
    this.worker?.terminate();
    this.worker = null;
    this.dropReads();
    for (const c of this.clips.values()) c.destroy();
    this.clips.clear();
    this.books.clear();
    this.live.clear();
    this.fresh.clear();
  }
}
