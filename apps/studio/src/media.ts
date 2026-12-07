/**
 * A cover of your own picture: a photo, an animated image or a video, kept in IndexedDB (the studio
 * works without it, and forgets), placed on the front board or wrapped round the case, with the
 * series' lettering stamped over it or not.
 */

import { metalSwatch, type Cover, type CoverLayout, type CoverMaterial, type CoverRect } from "@books3d/core";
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

/** The picture kept under `key`, if any (none where IndexedDB is unavailable). */
export async function loadMedia(key: string): Promise<MediaFile | null> {
  try {
    const v = (await run("readonly", (s) => s.get(key))) as MediaFile | undefined;
    return v?.blob instanceof Blob ? v : null;
  } catch {
    return null;
  }
}

/** Keeps a picture under `key` (or forgets it, `null`). Returns whether it was kept. */
export async function saveMedia(key: string, file: MediaFile | null): Promise<boolean> {
  try {
    if (file) await run("readwrite", (s) => s.put(file, key));
    else await run("readwrite", (s) => s.delete(key));
    return true;
  } catch {
    return false;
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
 * A cover of picture `media` (from `file`) laid as `p` says, its case of `o.material`. A photo is drawn
 * where the placement puts it; a video or an animated image goes to the engine as the file itself, so
 * it can play, stretched over the front board or the whole case (the engine places art by region).
 */
export function mediaCover(file: MediaFile, media: Decoded, p: Placement, o: MediaCoverOptions): Cover {
  const moving = media.kind !== "photo";
  return {
    material: o.material,
    ...(moving ? { art: p.wrap === "front" ? { front: file.blob } : file.blob } : {}),
    draw(g, pass, L) {
      const r = area(L, p.wrap);
      const at = moving ? r : placed(r, media.width, media.height, p);
      if (pass === "art") {
        metalSwatch(g, L.swatch, L.accent);
        if (!moving) {
          g.save();
          g.beginPath();
          g.rect(r.x, r.y, r.width, r.height);
          g.clip();
          g.imageSmoothingQuality = "high";
          g.drawImage(media.source, at.x, at.y, at.width, at.height);
          g.restore();
        }
      }
      if (pass === "gloss" && p.gloss) {
        g.fillStyle = "#fff";
        g.fillRect(Math.max(r.x, at.x), Math.max(r.y, at.y), Math.min(r.width, at.width), Math.min(r.height, at.height));
      }
      if (p.stamp) letterSeries(g, pass, L, o.title, o.author, o.no, o.holo);
    },
  };
}
