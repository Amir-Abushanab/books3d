/**
 * A cover of your own picture: a photo, an animated image or a video, kept in IndexedDB (the studio
 * works without it, and forgets), placed on the front board or wrapped round the case, with the
 * series' lettering stamped over it or not.
 */

import { metalSwatch, type Cover, type CoverLayout, type CoverMaterial, type CoverPlacement, type CoverRect } from "@books3d/core";
import { letterSeries } from "./covers.ts";

/** The picture's file. */
export interface MediaFile {
  blob: Blob;
  name: string;
}

/** How the picture is laid on the cover. */
export interface Placement {
  /** Fill the area and crop (`cover`), or show it whole with the cloth round it (`contain`). */
  fit: "cover" | "contain";
  /** Where in the area it sits, 0…1 across and down (what a crop keeps, or where a smaller picture sits). */
  x: number;
  y: number;
  /** The front board only, or round the whole case (back, spine and front). */
  wrap: "front" | "wrap";
  /** The title and author stamped in foil over it. */
  stamp: boolean;
  /** Varnished (glossy where the picture is). */
  gloss: boolean;
}

export const DEFAULT_PLACEMENT: Placement = { fit: "cover", x: 0.5, y: 0.5, wrap: "front", stamp: false, gloss: true };

/** File types the picker takes. */
export const ACCEPT = "image/jpeg,image/png,image/webp,image/avif,image/gif,video/mp4,video/webm,.jpg,.jpeg,.png,.webp,.avif,.gif,.mp4,.webm";

// ---------------------------------------------------------------------------------------------
// The store: one picture per key ("book", or a shelf book's "shelf:<title>").

const DB = "books3d-studio";
const STORE = "covers";

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(STORE);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error("IndexedDB failed"));
  });
}

async function run<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await open();
  try {
    return await new Promise<T>((resolve, reject) => {
      const req = f(db.transaction(STORE, mode).objectStore(STORE));
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error ?? new Error("IndexedDB failed"));
    });
  } finally {
    db.close();
  }
}

/**
 * Pictures are kept by id ("file:<id>"), so a cover's earlier pictures stay while the undo history
 * can still go back to them; which picture each book has is the studio's own state. A picture kept
 * under its book's key (`key`, the studio's older layout) is read once and moved.
 */
export async function loadLegacy(key: string): Promise<MediaFile | null> {
  try {
    const v = (await run("readonly", (s) => s.get(key))) as MediaFile | undefined;
    if (!(v?.blob instanceof Blob)) return null;
    await run("readwrite", (s) => s.delete(key));
    return v;
  } catch {
    return null;
  }
}

/** The picture kept as `id`, if any (none where IndexedDB is unavailable). */
export async function loadFile(id: string): Promise<MediaFile | null> {
  try {
    const v = (await run("readonly", (s) => s.get(`file:${id}`))) as MediaFile | undefined;
    return v?.blob instanceof Blob ? v : null;
  } catch {
    return null;
  }
}

/** Keeps a picture as `id`. Returns whether it was kept. */
export async function saveFile(id: string, file: MediaFile): Promise<boolean> {
  try {
    await run("readwrite", (s) => s.put(file, `file:${id}`));
    return true;
  } catch {
    return false;
  }
}

/** Forgets every kept picture but those in `keep`. */
export async function pruneFiles(keep: ReadonlySet<string>): Promise<void> {
  try {
    const keys = await run("readonly", (s) => s.getAllKeys());
    const gone = keys.filter((k) => typeof k === "string" && k.startsWith("file:") && !keep.has(k.slice(5)));
    for (const k of gone) await run("readwrite", (s) => s.delete(k));
  } catch {
    // Nothing kept, or nothing to forget.
  }
}

// ---------------------------------------------------------------------------------------------
// Decoding.

export interface Decoded {
  /** What is drawn: an image (an animated one's first frame) or the video element. */
  source: CanvasImageSource;
  width: number;
  height: number;
  kind: "photo" | "animated" | "video";
  /** For the panel: "1200 × 800 photo", "animated, 24 frames"… */
  label: string;
  dispose(): void;
}

/** Whether an image file moves (GIF, animated WebP or AVIF), where the browser can tell. */
async function animated(blob: Blob): Promise<{ frames: number } | null> {
  const Decoder = (globalThis as { ImageDecoder?: new (o: { data: ReadableStream; type: string }) => ImageDecoderLike }).ImageDecoder;
  if (!Decoder) return blob.type === "image/gif" ? { frames: 0 } : null;
  try {
    const d = new Decoder({ data: blob.stream(), type: blob.type });
    await d.tracks.ready;
    const t = d.tracks.selectedTrack;
    const out = t?.animated ? { frames: t.frameCount } : null;
    d.close();
    return out;
  } catch {
    return null;
  }
}

interface ImageDecoderLike {
  tracks: { ready: Promise<void>; selectedTrack: { animated: boolean; frameCount: number } | null };
  close(): void;
}

/** Decodes a picture file: images to a bitmap, a video to a muted, looping element at its first frame. */
export async function decode(file: MediaFile): Promise<Decoded> {
  const { blob } = file;
  if (blob.type.startsWith("video/")) {
    const url = URL.createObjectURL(blob);
    const v = document.createElement("video");
    Object.assign(v, { muted: true, loop: true, playsInline: true, preload: "auto", src: url });
    try {
      await new Promise<void>((resolve, reject) => {
        v.onloadeddata = () => resolve();
        v.onerror = () => reject(new Error("This browser can't play that video"));
      });
    } catch (e) {
      URL.revokeObjectURL(url);
      throw e;
    }
    const secs = Number.isFinite(v.duration) ? `, ${v.duration.toFixed(1)} s` : "";
    return {
      source: v,
      width: v.videoWidth,
      height: v.videoHeight,
      kind: "video",
      label: `${v.videoWidth} × ${v.videoHeight} video${secs}`,
      dispose() {
        v.pause();
        v.removeAttribute("src");
        v.load();
        URL.revokeObjectURL(url);
      },
    };
  }
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(blob);
  } catch {
    throw new Error("This browser can't decode that image");
  }
  const moving = await animated(blob);
  const size = `${bitmap.width} × ${bitmap.height}`;
  return {
    source: bitmap,
    width: bitmap.width,
    height: bitmap.height,
    kind: moving ? "animated" : "photo",
    label: moving ? `${size} animation${moving.frames ? `, ${moving.frames} frames` : ""}` : `${size} picture`,
    dispose: () => bitmap.close(),
  };
}

/** A small still of a decoded picture (a data URL, 64 pixels on its long side), for the history list. */
export function thumbnail(d: Decoded): string {
  try {
    const k = 64 / Math.max(1, d.width, d.height);
    const c = document.createElement("canvas");
    c.width = Math.max(1, Math.round(d.width * k));
    c.height = Math.max(1, Math.round(d.height * k));
    c.getContext("2d")?.drawImage(d.source, 0, 0, c.width, c.height);
    return c.toDataURL("image/webp", 0.7);
  } catch {
    return "";
  }
}

// ---------------------------------------------------------------------------------------------
// The cover.

/** The area a placement covers, in the atlas. */
function area(L: CoverLayout, wrap: Placement["wrap"]): CoverRect {
  if (wrap === "front") return L.front;
  return { x: L.back.x, y: 0, width: L.front.x + L.front.width - L.back.x, height: L.height };
}

/** Where the picture goes in `r` for a placement (its whole rectangle, which may run past `r`). */
function placed(r: CoverRect, w: number, h: number, p: Placement): CoverRect {
  const k = p.fit === "cover" ? Math.max(r.width / w, r.height / h) : Math.min(r.width / w, r.height / h);
  const width = w * k;
  const height = h * k;
  return { x: r.x + (r.width - width) * p.x, y: r.y + (r.height - height) * p.y, width, height };
}

export interface MediaCoverOptions {
  title: string;
  author: string;
  /** The series number on the spine. */
  no: number;
  material: Partial<CoverMaterial>;
  holo: boolean;
}

/**
 * A cover of picture `media` (from `file`) laid as `p` says, its case of `o.material`. The engine places
 * the picture (filled or whole, where `p` puts it, on the front board or round the case): a photo as
 * its decoded bitmap, a video or an animated image as the file itself, so it plays.
 */
export function mediaCover(file: MediaFile, media: Decoded, p: Placement, o: MediaCoverOptions): Cover {
  const moving = media.kind !== "photo";
  const placement: CoverPlacement = { source: moving ? file.blob : media.source, fit: p.fit, x: p.x, y: p.y };
  return {
    material: o.material,
    art: p.wrap === "front" ? { front: placement } : { case: placement },
    draw(g, pass, L) {
      const r = area(L, p.wrap);
      const at = placed(r, media.width, media.height, p);
      if (pass === "art") metalSwatch(g, L.swatch, L.accent);
      if (pass === "gloss" && p.gloss) {
        g.fillStyle = "#fff";
        g.fillRect(Math.max(r.x, at.x), Math.max(r.y, at.y), Math.min(r.width, at.width), Math.min(r.height, at.height));
      }
      if (p.stamp) letterSeries(g, pass, L, o.title, o.author, o.no, o.holo);
    },
  };
}
