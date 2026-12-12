/**
 * Covers: each book's case drawn into an atlas (its art, foil, gloss and emboss) and kept in the
 * engine's cover store with the material it is made of.
 *
 * The atlas is 1.5 times as wide as it is high, in units of its height: the foil swatch [0, 0.05)
 * (the colours foil takes as the board turns: its middle faces the viewer, its edges the board turned
 * away), the back board [0.05, 0.7) (seen from outside, its fore-edge on the left), the spine [0.7,
 * 0.85) (head up, the back board's side on the left) and the front board [0.85, 1.5). A board's region
 * is its whole outside, from the spine joint to the fore-edge and from the foot's square to the
 * head's; the spine's is its whole round, whatever its width, so art drawn at the spine's own
 * proportions (`CoverLayout.spineAspect`) is squeezed into it.
 *
 * In the store, each book has a slot a quarter of a layer wide (a shelf's books: the spine as drawn,
 * the boards and swatch at a third, enough for a book seen edge-on) and the book in hand and its
 * neighbours a whole layer (the atlas as drawn). The art's alpha holds the foil; the gloss and the
 * emboss go at half size into mask layers after the art, four art layers to one; past the first
 * four, two such groups share a mask layer (the second's in blue and alpha). Everything is drawn
 * on 2D canvases and written as pixels (the alpha is data, which a canvas copy would premultiply),
 * one book at a time in the gaps between frames, the book in hand first, then the books on screen
 * outward from it; the books out of view wait for idle time with no frames running, so a shelf's
 * load (and its opening nudge) isn't spent on covers nobody sees yet.
 */

import type { BookView } from "../wasm/pkg/books3d_web.js";
import type { Content } from "./content.ts";
import type { Animator, Caught } from "./motion.ts";
import { DEFAULT_ASPECT, SERIF, shapeOf } from "./page.ts";

/** What a book's case is made of and how it takes the light. */
export interface CoverMaterial {
  /**
   * The case's grain: woven cloth (`cloth`, the default), paper over board (`board`), smooth paper
   * (`paper`) or none. It sets the cloth defaults below.
   */
  grain: "cloth" | "board" | "paper" | "none";
  /** The highlight's sharpness (Blinn-Phong shininess, about 3 to 22) and strength (about 0.2 to 1). */
  shininess: number;
  reflectiveness: number;
  /** How deep the grain and the emboss read (about 0.01 to 0.1, and 0.05 to 0.25). */
  grainBump: number;
  embossBump: number;
  /** Foil: extra highlight (negative dulls it), how fast its colour sweeps the swatch as the board turns (about 0.5 to 6), how strongly it covers (1: fully), and where in the swatch it starts (radians). */
  foilSpecular: number;
  foilDetail: number;
  foilOpacity: number;
  foilOffset: number;
  /** 0…1: silver foil, its glints taking the swatch's colours (a rainbow swatch makes holographic foil). */
  foilSilver: number;
  /** Gloss (varnish or laminate where the gloss image is white): how much it hides the grain (0.03 to 0.1 hides it), and its highlight. */
  glossOpacity: number;
  glossSpecular: number;
  /** Glitter flakes over the whole case (0…1). */
  glitter: number;
  /** Bare cloth: its highlight (1: as smooth), sheen, weave and fibre contrast, sheen roughness, and how far light wraps round. */
  clothGloss: number;
  clothSheen: number;
  clothWeave: number;
  clothFibre: number;
  clothSheenRoughness: number;
  clothWrap: number;
  /**
   * 0…1: how far printed art keeps its own colours. At 1 the lights' colour and strength come out:
   * a board square to the eye shows the art as it is (an sRGB colour on the cover reads as itself),
   * a turned one lighter or darker, and its highlights stay. For a case or jacket printed with art,
   * where the warm key light would tint it.
   */
  trueColor: number;
}

/** The cloth defaults for each grain: gloss, sheen, weave, fibre, sheen roughness, wrap. */
const CLOTH: Record<CoverMaterial["grain"], [number, number, number, number, number, number]> = {
  cloth: [0.3, 0.6, 0.3, 0.05, 0.55, 0.3],
  board: [0.6, 0.2, 0.18, 0.03, 0.75, 0.2],
  paper: [0.7, 0.15, 0.12, 0.02, 0.8, 0.15],
  none: [1, 0, 0, 0, 0.6, 0],
};

const GRAINS = ["cloth", "board", "paper", "none"] as const;

/**
 * A cover material with every value not given at its default: the cloth values (`clothGloss` to
 * `clothWrap`) default by `grain` (cloth unless given). `coverMaterial()` is the default material.
 */
export function coverMaterial(m: Partial<CoverMaterial> = {}): CoverMaterial {
  const grain = m.grain ?? "cloth";
  const [clothGloss, clothSheen, clothWeave, clothFibre, clothSheenRoughness, clothWrap] = CLOTH[grain];
  return {
    grain,
    shininess: m.shininess ?? 8,
    reflectiveness: m.reflectiveness ?? 0.35,
    grainBump: m.grainBump ?? 0.05,
    embossBump: m.embossBump ?? 0.12,
    foilSpecular: m.foilSpecular ?? 0.4,
    foilDetail: m.foilDetail ?? 2,
    foilOpacity: m.foilOpacity ?? 1,
    foilOffset: m.foilOffset ?? 0,
    foilSilver: m.foilSilver ?? 0,
    glossOpacity: m.glossOpacity ?? 0.06,
    glossSpecular: m.glossSpecular ?? 0.5,
    glitter: m.glitter ?? 0,
    clothGloss: m.clothGloss ?? clothGloss,
    clothSheen: m.clothSheen ?? clothSheen,
    clothWeave: m.clothWeave ?? clothWeave,
    clothFibre: m.clothFibre ?? clothFibre,
    clothSheenRoughness: m.clothSheenRoughness ?? clothSheenRoughness,
    clothWrap: m.clothWrap ?? clothWrap,
    trueColor: m.trueColor ?? 0,
  };
}

/** A material with the defaults filled in, in the engine's layout (`books3d_engine`'s `COVER_MATERIAL`), its masks from layer `masks`. */
function materialArray(partial: Partial<CoverMaterial> = {}, masks = 0): Float32Array {
  const m = coverMaterial(partial);
  return Float32Array.from([
    m.shininess,
    m.reflectiveness,
    m.grainBump,
    m.embossBump,
    m.foilSpecular,
    m.foilDetail,
    m.foilOpacity,
    m.foilOffset,
    m.foilSilver,
    m.glossOpacity,
    m.glossSpecular,
    m.glitter,
    m.clothGloss,
    m.clothSheen,
    m.clothWeave,
    m.clothFibre,
    m.clothSheenRoughness,
    m.clothWrap,
    GRAINS.indexOf(m.grain),
    masks,
    m.trueColor,
    0,
    0,
    0,
  ]);
}

/**
 * An image: anything the 2D canvas draws, a `Blob` or `File` (a photo, a video or an animated image),
 * or a URL (same-origin, or served with CORS; fetched once). A video (a `<video>`, or a URL or Blob of
 * a video type) and an animated image (GIF, animated WebP, APNG or animated AVIF, as a URL or Blob)
 * play as a cover's `art` (see `Cover.animate`); anywhere else they show their first frame (a
 * `<video>` given: the frame it shows).
 */
export type CoverSource = CanvasImageSource | Blob | string;
/**
 * A source placed in its region (the whole atlas, a part, or the case): `fill` (the default) stretches
 * it over the region; `cover` fills the region at the source's own proportions, cropping what runs
 * over; `contain` shows it whole, the cloth round it. `x` and `y` (0 to 1, default 0.5) say where it
 * sits: what a crop keeps, or where a smaller picture stands. A moving source plays placed the same way.
 */
export interface CoverPlacement {
  source: CoverSource;
  fit?: "fill" | "cover" | "contain";
  x?: number;
  y?: number;
}
/** A source, as it is (stretched over its region) or placed. */
export type CoverPart = CoverSource | CoverPlacement;
/**
 * An image of the whole atlas, or of its parts, each over its region: `case` is the back board, the
 * spine and the front board as one (the swatch left as it is), drawn before the parts.
 */
export type CoverImage =
  | CoverPart
  | { front?: CoverPart; spine?: CoverPart; back?: CoverPart; swatch?: CoverPart; case?: CoverPart; frontFlap?: CoverPart; backFlap?: CoverPart };
/** What is being drawn: the art (colour), or where the foil, the gloss and the emboss go. */
export type CoverPass = "art" | "foil" | "gloss" | "emboss";

/** A rectangle in the cover atlas, in its pixels. */
export interface CoverRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The atlas being drawn, in its pixels. */
export interface CoverLayout {
  width: number;
  height: number;
  swatch: CoverRect;
  back: CoverRect;
  spine: CoverRect;
  front: CoverRect;
  /**
   * A jacketed book's flaps (`Design.jacket`), folded inside its boards: the back's at the atlas's
   * left beside the swatch, the front's at its right. With a jacket the boards' regions are narrower
   * (half the atlas's height each, the flaps 0.15), and its art is the jacket's: the case under it is
   * its design's cloth.
   */
  backFlap?: CoverRect;
  frontFlap?: CoverRect;
  /** The spine's width over its height: to draw in its own proportions, scale x by `spine.width / (spineAspect * height)` within `spine`. */
  spineAspect: number;
  /**
   * Each board's width over its height (0.65 for the reference's page, which fills its region as it
   * is). A book of another shape has its boards squeezed or stretched across into their regions: draw a
   * board in its own proportions with `onBoard`, as the spine with `onSpine`. Placed sources (`fit:
   * "cover"` or `"contain"`) are fitted to the boards' own proportions.
   */
  boardAspect: number;
  /** The book's design colours (CSS): the board's and the foil's. */
  cover: string;
  accent: string;
}

/**
 * A book's own cover. Images in the atlas layout (or its parts) and a `draw` function both work, and
 * mix: images go first. The art starts as the design's `cover` colour with a swatch made from its
 * `accent`; foil, gloss start black (none) and the emboss mid-grey (flat). White is foil or gloss;
 * on the emboss, darker is pressed in and lighter raised (foil is pressed in a little anyway). The gloss
 * and emboss are drawn at half size: `draw` gets a context scaled to the layout either way. Without
 * `art` or `draw`, the cover is the design's colour with its title and author stamped in foil.
 *
 * Over moving `art` (a video or an animated image), `draw`'s art pass is drawn once, on its own, and
 * laid over every frame where the art moves (so a title or a swatch drawn there stays on top, as on
 * a still); it should draw with ordinary source-over painting, as anything that reads or blends with
 * what is under it sees only its own drawing. The foil, gloss and emboss are drawn once and stay.
 */
export interface Cover {
  art?: CoverImage;
  foil?: CoverImage;
  gloss?: CoverImage;
  emboss?: CoverImage;
  draw?: (g: CanvasRenderingContext2D, pass: CoverPass, layout: CoverLayout) => void;
  material?: Partial<CoverMaterial>;
  /**
   * Whether video and animated images in `art` play (default `true`). They play while the book is on
   * screen and shut: the book in hand at up to 30 frames a second, a shelf's other books their spines
   * only, 10 a second, holding still while the row moves; never while the page is hidden. With reduced
   * motion, or `false`, they show their first frame. A `<video>` given is played and paused by you:
   * its frames are shown as they come.
   */
  animate?: boolean;
}

/** A book's design colours its default cover is drawn in, and its page's shape (`Design.aspect`). */
export interface CoverLook {
  cover: string;
  accent: string;
  aspect?: number;
  /** A dust jacket over the case (`Design.jacket`): the atlas gains its flaps. */
  jacket?: boolean;
  /** Bound along the top (`Design.bound`): its boards are drawn upright as the reader holds it, and turned a quarter into the atlas. */
  top?: boolean;
}

/** A board's region's width over the atlas's height. */
const BOARD_REGION = 0.65;

/** A board's width over its height for a page of `aspect` (the reference's board, stretched up the page with it). */
function boardAspect(aspect = DEFAULT_ASPECT): number {
  return BOARD_REGION / shapeOf(aspect)[0];
}

/** How much a board's region squeezes it across (1: drawn as it is). */
const squeeze = (L: CoverLayout) => {
  const region = L.front.width / L.height;
  return Math.abs(L.boardAspect - region) < 1e-9 ? 1 : region / L.boardAspect;
};

/** The atlas's regions, in units of its height. */
const REGIONS = { swatch: [0, 0.05], back: [0.05, 0.7], spine: [0.7, 0.85], front: [0.85, 1.5] } as const;
/** A jacketed book's: the flaps beside the swatch and at the right, the boards narrower. */
const JACKET = { swatch: [0, 0.05], backFlap: [0.05, 0.2], back: [0.2, 0.7], spine: [0.7, 0.85], front: [0.85, 1.35], frontFlap: [1.35, 1.5] } as const;
const PARTS = ["swatch", "back", "spine", "front"] as const;
/** The parts a layout has, left to right (a jacket's flaps too). */
export const partsOf = (L: CoverLayout): Part[] => (L.frontFlap ? ["swatch", "backFlap", "back", "spine", "front", "frontFlap"] : [...PARTS]);
type Part = (typeof PARTS)[number] | "backFlap" | "frontFlap";
/** A board's flap's width over the board's. */
const FLAP = 0.3;

/** Where an image's source goes: the whole atlas (null), the case, or a part. */
export type Region = Part | "case" | null;

/** One source of an image, placed in its region. */
export interface Placed {
  region: Region;
  source: CoverSource;
  fit: "fill" | "cover" | "contain";
  x: number;
  y: number;
}

const placed = (region: Region, p: CoverPart): Placed =>
  typeof p === "object" && "source" in p
    ? { region, source: p.source, fit: p.fit ?? "fill", x: p.x ?? 0.5, y: p.y ?? 0.5 }
    : { region, source: p, fit: "fill", x: 0.5, y: 0.5 };

/** An image's sources in the order they are drawn: one over the whole atlas, or the case's and each part's. */
export function sourcesOf(img: CoverImage): Placed[] {
  if (typeof img === "string" || !(["front", "spine", "back", "swatch", "case", "frontFlap", "backFlap"] as const).some((k) => k in img))
    return [placed(null, img as CoverPart)];
  const parts = img as Partial<Record<Part | "case", CoverPart>>;
  return (["case", ...PARTS, "backFlap", "frontFlap"] as const).flatMap((r) => (parts[r] ? [placed(r, parts[r])] : []));
}

/** A region's rectangle in the layout. */
export function regionOf(L: CoverLayout, region: Region): CoverRect {
  if (region === "case") {
    // A jacket's case is the whole jacket, flaps and all.
    const [a, b] = [L.backFlap ?? L.back, L.frontFlap ?? L.front];
    return { x: a.x, y: 0, width: b.x + b.width - a.x, height: L.height };
  }
  return region ? (L[region] ?? L.front) : { x: 0, y: 0, width: L.width, height: L.height };
}

/**
 * Where a `w` × `h` source placed by `p` goes, part by part: each part of its region with the source's
 * whole rectangle (in atlas pixels) for that part, the boards in their own proportions. The source is
 * fitted to the region as the book has it (the boards at their shape, the spine as its strip).
 */
export function placeParts(L: CoverLayout, p: Placed, w: number, h: number): { dest: CoverRect; frame: CoverRect }[] {
  const r = regionOf(L, p.region);
  const s = squeeze(L);
  const board = p.region === "front" || p.region === "back" || p.region === "frontFlap" || p.region === "backFlap";
  if ((s === 1 && !L.frontFlap) || p.fit === "fill" || !(board || p.region === "case")) return [{ dest: r, frame: fitIn(r, w, h, p) }];
  // The region laid out at the boards' (and flaps') own widths, the source fitted to that, and each
  // part mapped back.
  const bw = L.boardAspect * L.height;
  const own = (part: Part): [CoverRect, number] => [L[part] as CoverRect, part === "spine" ? L.spine.width : part.endsWith("Flap") ? FLAP * bw : bw];
  const parts: [CoverRect, number][] = board
    ? [own(p.region as Part)]
    : (L.frontFlap ? (["backFlap", "back", "spine", "front", "frontFlap"] as const) : (["back", "spine", "front"] as const)).map(own);
  const real = parts.reduce((a, [, len]) => a + len, 0);
  const frame = fitIn({ x: 0, y: r.y, width: real, height: r.height }, w, h, p);
  let at = 0;
  return parts.map(([dest, len]) => {
    const k = dest.width / len;
    const out = { dest, frame: { x: dest.x + (frame.x - at) * k, y: frame.y, width: frame.width * k, height: frame.height } };
    at += len;
    return out;
  });
}

/** Where a `w` × `h` source goes for placement `p` in `r` (its whole rectangle, which may run past `r`). */
export function fitIn(r: CoverRect, w: number, h: number, p: Pick<Placed, "fit" | "x" | "y">): CoverRect {
  if (p.fit === "fill" || !w || !h) return r;
  const k = p.fit === "cover" ? Math.max(r.width / w, r.height / h) : Math.min(r.width / w, r.height / h);
  return { x: r.x + (r.width - w * k) * p.x, y: r.y + (r.height - h * k) * p.y, width: w * k, height: h * k };
}

/** A drawable's own size. */
function sizeOf(s: CanvasImageSource): [number, number] {
  if (s instanceof HTMLImageElement) return [s.naturalWidth, s.naturalHeight];
  if (s instanceof HTMLVideoElement) return [s.videoWidth, s.videoHeight];
  if ("displayWidth" in s) return [s.displayWidth, s.displayHeight];
  if (s instanceof SVGImageElement) return [s.width.baseVal.value, s.height.baseVal.value];
  return [s.width, s.height];
}

/**
 * The cover atlas for a board `height` pixels tall, a spine `spineAspect` (across over tall) and a
 * look: where the swatch, the back, the spine, the front and (with a jacket) its flaps are drawn.
 */
export function coverLayout(height: number, spineAspect: number, look: CoverLook): CoverLayout {
  // A top-bound book's boards are drawn as the reader holds them: the engine's board turned a quarter.
  const board = look.top ? 1 / boardAspect(1 / (look.aspect ?? DEFAULT_ASPECT)) : boardAspect(look.aspect);
  const rect = ([a, b]: readonly [number, number]): CoverRect => ({ x: a * height, y: 0, width: (b - a) * height, height });
  if (look.jacket)
    return {
      width: 1.5 * height,
      height,
      swatch: rect(JACKET.swatch),
      backFlap: rect(JACKET.backFlap),
      back: rect(JACKET.back),
      spine: rect(JACKET.spine),
      front: rect(JACKET.front),
      frontFlap: rect(JACKET.frontFlap),
      spineAspect: spineAspect / shapeOf(look.aspect)[0],
      boardAspect: board,
      cover: look.cover,
      accent: look.accent,
    };
  return {
    width: 1.5 * height,
    height,
    swatch: rect(REGIONS.swatch),
    back: rect(REGIONS.back),
    spine: rect(REGIONS.spine),
    front: rect(REGIONS.front),
    // The engine's spine is the reference page's, stretched up the page with it.
    spineAspect: spineAspect / shapeOf(look.aspect)[0],
    boardAspect: board,
    cover: look.cover,
    accent: look.accent,
  };
}

function decoded(url: string): Promise<HTMLImageElement> {
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.src = url;
  return img.decode().then(() => img);
}

/** Fetches and decodes a URL as an image, once. */
const loaded = new Map<string, Promise<HTMLImageElement>>();
function image(url: string): Promise<HTMLImageElement> {
  let p = loaded.get(url);
  if (!p) {
    p = decoded(url);
    loaded.set(url, p);
  }
  return p;
}

/** A Blob decoded as an image, once (an animated image: its first frame). */
const blobs = new WeakMap<Blob, Promise<HTMLImageElement>>();
function blobImage(b: Blob): Promise<HTMLImageElement> {
  let p = blobs.get(b);
  if (!p) {
    const url = URL.createObjectURL(b);
    p = decoded(url).finally(() => URL.revokeObjectURL(url));
    blobs.set(b, p);
  }
  return p;
}

/** What a source is: a video, an image that may be animated, or a still image (null). */
type MotionKind = "video" | "image" | null;

const VIDEO = /\.(mp4|m4v|mov|webm|ogv)$/i;
const ANIMATED = /\.(gif|apng|webp|avif)$/i;
const ANIMATED_TYPE = /^image\/(gif|apng|webp|avif)$/i;

/** A URL's kind: by its type (a `data:` URL) or its path's extension. */
function urlKind(url: string): MotionKind {
  const data = /^data:([^;,]*)/i.exec(url);
  if (data) return data[1].startsWith("video/") ? "video" : ANIMATED_TYPE.test(data[1]) ? "image" : null;
  const path = url.split(/[?#]/)[0];
  return VIDEO.test(path) ? "video" : ANIMATED.test(path) ? "image" : null;
}

const ascii = (b: Uint8Array, at: number, n: number) => String.fromCharCode(...b.subarray(at, at + n));

/**
 * A file's kind from its first bytes: a video (MP4, QuickTime or WebM), an image that may be animated
 * (any GIF; a PNG with an animation chunk, an animated WebP or an AVIF image sequence), or neither.
 */
export function sniff(b: Uint8Array): MotionKind {
  const view = new DataView(b.buffer, b.byteOffset, b.byteLength);
  if (ascii(b, 0, 4) === "GIF8") return "image";
  if (b[0] === 0x1a && b[1] === 0x45 && b[2] === 0xdf && b[3] === 0xa3) return "video";
  if (ascii(b, 0, 4) === "RIFF" && ascii(b, 8, 4) === "WEBP") return ascii(b, 12, 4) === "VP8X" && b[20] & 2 ? "image" : null;
  if (b[0] === 0x89 && ascii(b, 1, 3) === "PNG") {
    for (let at = 8; at + 8 <= b.length; at += 12 + view.getUint32(at)) {
      const type = ascii(b, at + 4, 4);
      if (type === "acTL") return "image";
      if (type === "IDAT") break;
    }
    return null;
  }
  if (b.length >= 12 && ascii(b, 4, 4) === "ftyp") {
    const end = Math.min(b.length, view.getUint32(0));
    const brands: string[] = [];
    for (let at = 8; at + 4 <= end; at += 4) if (at !== 12) brands.push(ascii(b, at, 4));
    if (brands.includes("avis")) return "image";
    return brands.some((x) => /^(avif|heic|heix|mif1|msf1)$/.test(x)) ? null : "video";
  }
  return null;
}

const kinds = new WeakMap<object, Promise<MotionKind>>();
/** A source's kind (a Blob's from its type, else from its first bytes; a URL's from its extension). */
function kindOf(s: CoverSource): Promise<MotionKind> {
  if (typeof s === "string") return Promise.resolve(urlKind(s));
  if (typeof HTMLVideoElement !== "undefined" && s instanceof HTMLVideoElement) return Promise.resolve("video");
  if (!(s instanceof Blob)) return Promise.resolve(null);
  let k = kinds.get(s);
  if (!k) {
    const type = s.type.toLowerCase();
    k = type.startsWith("video/")
      ? Promise.resolve("video")
      : /^image\/(gif|apng)$/.test(type)
        ? Promise.resolve("image")
        : // A PNG's animation chunk comes before its image data, after any colour profile.
          s
            .slice(0, 1 << 18)
            .arrayBuffer()
            .then(
              (a) => sniff(new Uint8Array(a)),
              () => null,
            );
    kinds.set(s, k);
  }
  return k;
}

/** The video and animated-image side, loaded the first time a cover has one (a chunk of its own). */
const loadMotion = () => import("./motion.ts");
let motionModule: ReturnType<typeof loadMotion> | null = null;
const motion = () => (motionModule ??= loadMotion());

/** A source as the canvas draws it: a video's first frame, an animated image's first frame. */
async function source(s: CoverSource): Promise<CanvasImageSource> {
  if (typeof s === "string") return (await kindOf(s)) === "video" ? (await motion()).videoStill(s) : image(s);
  if (s instanceof Blob) return (await kindOf(s)) === "video" ? (await motion()).videoStill(s) : blobImage(s);
  if (s instanceof HTMLImageElement && !s.complete) await s.decode();
  return s;
}

/** The frame a moving source is at, for its art (null: draw it as a still). */
type Frame = (s: CoverSource) => Promise<CanvasImageSource | null>;

/** Draws a cover image over the layout (the atlas, or its parts into their regions), moving ones at the frame they are at. */
async function drawImage(g: CanvasRenderingContext2D, img: CoverImage, layout: CoverLayout, frame?: Frame): Promise<void> {
  const from = async (s: CoverSource) => (frame && (await frame(s))) || source(s);
  for (const p of sourcesOf(img)) {
    const r = regionOf(layout, p.region);
    const src = await from(p.source);
    if (p.fit === "fill") {
      g.drawImage(src, r.x, r.y, r.width, r.height);
      continue;
    }
    for (const { dest, frame: at } of placeParts(layout, p, ...sizeOf(src))) {
      g.save();
      g.beginPath();
      g.rect(dest.x, dest.y, dest.width, dest.height);
      g.clip();
      g.imageSmoothingQuality = "high";
      g.drawImage(src, at.x, at.y, at.width, at.height);
      g.restore();
    }
  }
}

/** A canvas kept in memory (its pixels are read back). */
export function canvas(width: number, height: number): CanvasRenderingContext2D {
  const c = document.createElement("canvas");
  c.width = width;
  c.height = height;
  const g = c.getContext("2d", { willReadFrequently: true });
  if (!g) throw new Error("books3d: no 2D canvas");
  return g;
}

/** A foil swatch made from one colour: a metal's sweep from shadow through the colour to a pale shine. */
export function metalSwatch(g: CanvasRenderingContext2D, r: CoverRect, colour: string): void {
  const grad = g.createLinearGradient(r.x, r.y, r.x + r.width, r.y + r.height);
  const stops: [number, string, number][] = [
    [0, "#000", 0.55],
    [0.22, "#000", 0.2],
    [0.4, "#fff", 0.35],
    [0.5, "#fff", 0.6],
    [0.6, "#fff", 0.3],
    [0.78, "#000", 0.15],
    [1, "#000", 0.5],
  ];
  g.save();
  g.fillStyle = colour;
  g.fillRect(r.x, r.y, r.width, r.height);
  for (const [at, c, a] of stops) grad.addColorStop(at, c === "#000" ? `rgba(0,0,0,${a})` : `rgba(255,255,255,${a})`);
  g.fillStyle = grad;
  g.fillRect(r.x, r.y, r.width, r.height);
  g.restore();
}

/** Words in lines no wider than `max` at the context's font. */
function wrap(g: CanvasRenderingContext2D, text: string, max: number): string[] {
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const next = line ? `${line} ${word}` : word;
    if (line && g.measureText(next).width > max) {
      lines.push(line);
      line = word;
    } else line = next;
  }
  if (line) lines.push(line);
  return lines;
}

/** The largest size from `start` down at which `text` fits `max` wide in at most `rows` lines. */
function fit(
  g: CanvasRenderingContext2D,
  text: string,
  start: number,
  max: number,
  rows: number,
  font: (px: number) => string,
): { px: number; lines: string[] } {
  for (let px = start; ; px *= 0.92) {
    g.font = font(px);
    const lines = wrap(g, text, max);
    if (px < 6 || (lines.length <= rows && lines.every((l) => g.measureText(l).width <= max))) return { px, lines };
  }
}

/**
 * The default cover's foil: on the front board the title in spaced capitals in its upper third over
 * a rule, the author toward the foot; along the spine (letters' tops toward the front board) the
 * title from the head and the author's surname at the foot. Untitled, a made-up title of bars.
 */
function letter(g: CanvasRenderingContext2D, L: CoverLayout, title: string, author: string, rtl: boolean): void {
  const H = L.height;
  // The front in its own proportions (a book of another shape has it squeezed into its region).
  const s = squeeze(L);
  const F = s === 1 ? L.front : { ...L.front, x: 0, width: L.boardAspect * H };
  const was = s === 1 ? null : g.getTransform();
  if (was) {
    g.translate(L.front.x, 0);
    g.scale(s, 1);
  }
  g.fillStyle = "#fff";
  g.strokeStyle = "#fff";
  g.textAlign = "center";
  g.textBaseline = "alphabetic";
  const spaced = (px: number, weight = "600") => `${weight} ${px}px ${SERIF}`;
  if ("letterSpacing" in g) g.letterSpacing = rtl ? "0px" : "0.08em";
  g.direction = rtl ? "rtl" : "inherit";
  const cx = F.x + F.width / 2;
  if (!title) {
    g.fillRect(F.x + 0.22 * F.width, 0.19 * H, 0.64 * F.width, 0.04 * H);
    g.fillRect(F.x + 0.22 * F.width, 0.25 * H, 0.46 * F.width, 0.02 * H);
    g.fillRect(F.x + 0.22 * F.width, 0.81 * H, 0.28 * F.width, 0.015 * H);
    if (was) g.setTransform(was);
    const s = L.spine;
    g.fillRect(s.x + 0.44 * s.width, 0.14 * H, 0.12 * s.width, 0.4 * H);
    return;
  }
  const t = fit(g, title.toUpperCase(), H * 0.075, F.width * 0.72, 4, (px) => spaced(px));
  const lead = t.px * 1.25;
  let y = H * 0.25;
  for (const line of t.lines) {
    g.fillText(line, cx, y);
    y += lead;
  }
  g.lineWidth = Math.max(1.5, H * 0.004);
  g.beginPath();
  g.moveTo(F.x + F.width * 0.4, y - lead * 0.35);
  g.lineTo(F.x + F.width * 0.6, y - lead * 0.35);
  g.stroke();
  if (author) {
    const a = fit(g, author.toUpperCase(), H * 0.032, F.width * 0.72, 2, (px) => spaced(px, "500"));
    a.lines.forEach((line, i) => g.fillText(line, cx, H * 0.82 + i * a.px * 1.3));
  }
  if (was) g.setTransform(was);
  // The spine, drawn in its own proportions and squeezed into its region.
  onSpine(g, L, (across) => {
    g.textBaseline = "middle";
    const room = author ? 0.62 : 0.8;
    const st = fit(g, title.toUpperCase(), across * 0.42, H * room, 1, (px) => spaced(px));
    g.fillText(st.lines[0] ?? "", H * (author ? 0.38 : 0.5), 0);
    if (author) {
      const surname = author.split(/\s+/).pop() ?? author;
      const sa = fit(g, surname.toUpperCase(), across * 0.3, H * 0.2, 1, (px) => spaced(px, "500"));
      g.fillText(sa.lines[0] ?? "", H * 0.86, 0);
    }
  });
}

/**
 * Runs `f` with the context turned to write down the spine in its own proportions: x runs from the
 * head down (0 to the layout's height), y across from its middle (±`across` / 2), letters' tops
 * toward the front board.
 */
export function onSpine(g: CanvasRenderingContext2D, L: CoverLayout, f: (across: number) => void): void {
  const across = Math.max(8, L.spineAspect * L.height);
  g.save();
  g.translate(L.spine.x, 0);
  g.scale(L.spine.width / across, 1);
  g.translate(across / 2, 0);
  g.rotate(Math.PI / 2);
  f(across);
  g.restore();
}

/**
 * Runs `f` with the context set to draw a board (`side`, seen from outside) in its own proportions:
 * x across from its left edge (the front board's spine joint, the back board's fore-edge) to
 * `width`, y down from its head's square (0 to the layout's height). For the reference's page the
 * board fills its region as it is; another shape's board is squeezed or stretched into it.
 */
export function onBoard(g: CanvasRenderingContext2D, L: CoverLayout, side: "front" | "back", f: (width: number) => void): void {
  const r = L[side];
  const width = squeeze(L) === 1 ? r.width : L.boardAspect * L.height;
  g.save();
  g.translate(r.x, 0);
  g.scale(r.width / width, 1);
  f(width);
  g.restore();
}

/** Draws a region of a painted canvas into `g` at scale `k`. */
export type Place = (g: CanvasRenderingContext2D, src: HTMLCanvasElement, k: number) => void;

/** One book's atlas, drawn: art and foil at full size, gloss and emboss at half. */
interface Painted {
  art: CanvasRenderingContext2D;
  foil: CanvasRenderingContext2D;
  gloss: CanvasRenderingContext2D;
  emboss: CanvasRenderingContext2D;
}

const BACKGROUND: Record<CoverPass, (look: CoverLook) => string> = { art: (l) => l.cover, foil: () => "#000", gloss: () => "#000", emboss: () => "#808080" };

/** Mirrors each region of `g`'s canvas (a right-to-left book's, drawn at scale `k`) where it is. */
export function mirrorParts(g: CanvasRenderingContext2D, layout: CoverLayout, k: number): void {
  g.setTransform(1, 0, 0, 1, 0, 0);
  const copy = canvas(g.canvas.width, g.canvas.height);
  copy.drawImage(g.canvas, 0, 0);
  for (const part of partsOf(layout)) {
    const r = layout[part] as CoverRect;
    const [x, w, h] = [r.x * k, r.width * k, r.height * k];
    g.setTransform(-1, 0, 0, 1, 2 * x + w, 0);
    g.drawImage(copy.canvas, x, 0, w, h, x, 0, w, h);
  }
  g.setTransform(1, 0, 0, 1, 0, 0);
}

/**
 * Turns each board of `g`'s canvas (drawn at scale `k` upright, as a top-bound book's reader holds it)
 * a quarter into the atlas: the front's top to its spine (on the left), the back's to its spine (on
 * the right).
 */
export function turnBoards(g: CanvasRenderingContext2D, layout: CoverLayout, k: number): void {
  g.setTransform(1, 0, 0, 1, 0, 0);
  const copy = canvas(g.canvas.width, g.canvas.height);
  copy.drawImage(g.canvas, 0, 0);
  for (const part of ["front", "back"] as const) {
    const r = layout[part];
    const [x, w, h] = [r.x * k, r.width * k, r.height * k];
    turnBoard(g, part, x, 0, w, h);
    g.drawImage(copy.canvas, x, 0, w, h, 0, 0, w, h);
  }
  g.setTransform(1, 0, 0, 1, 0, 0);
}

/**
 * Sets `g`'s transform to draw a top-bound book's board, upright in a `w` × `h` box from its origin, a
 * quarter turned into its region at (`x`, `y`): the front's top to its spine (on the left), the
 * back's to its spine (on the right).
 */
export function turnBoard(g: CanvasRenderingContext2D, part: "front" | "back", x: number, y: number, w: number, h: number): void {
  if (part === "front") g.setTransform(0, -h / w, w / h, 0, x, y + h);
  else g.setTransform(0, h / w, -w / h, 0, x + w, y);
}

/** Draws a book's cover into `into`'s canvases (its moving art at `frame`'s frames). */
async function paint(into: Painted, cover: Cover | null, content: Content, layout: CoverLayout, look: CoverLook, frame?: Frame): Promise<void> {
  // A top-bound book isn't mirrored; its boards are turned instead.
  const rtl = content.dir === "rtl" && !content.top;
  for (const pass of ["art", "foil", "gloss", "emboss"] as const) {
    const g = into[pass];
    const half = pass === "gloss" || pass === "emboss";
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.globalCompositeOperation = "source-over";
    g.globalAlpha = 1;
    g.fillStyle = BACKGROUND[pass](look);
    g.fillRect(0, 0, g.canvas.width, g.canvas.height);
    if (half) g.scale(0.5, 0.5);
    g.save();
    if (pass === "art") metalSwatch(g, layout.swatch, look.accent);
    const img = cover?.[pass];
    if (img) await drawImage(g, img, layout, pass === "art" ? frame : undefined);
    if (cover?.draw) cover.draw(g, pass, layout);
    else if (pass === "foil" && !cover?.art) letter(g, layout, content.title, content.author, rtl);
    g.restore();
    // A right-to-left book is drawn mirrored: each region goes in mirrored, to read the right way round.
    if (rtl) mirrorParts(g, layout, half ? 0.5 : 1);
    if (content.top) turnBoards(g, layout, half ? 0.5 : 1);
  }
}

/** Halves an RGBA image (an exact 2 × 2 box, the mip filter). */
function halve(src: Uint8ClampedArray, w: number, h: number): Uint8ClampedArray<ArrayBuffer> {
  const nw = w >> 1;
  const nh = h >> 1;
  const out = new Uint8ClampedArray(nw * nh * 4);
  for (let y = 0; y < nh; y++) {
    for (let x = 0; x < nw; x++) {
      const a = (2 * y * w + 2 * x) * 4;
      const b = a + w * 4;
      const o = (y * nw + x) * 4;
      for (let c = 0; c < 4; c++) out[o + c] = (src[a + c] + src[a + 4 + c] + src[b + c] + src[b + 4 + c] + 2) >> 2;
    }
  }
  return out;
}

/** The share of the canvas's height a closed book fills, depth and lean included (0.856, measured). */
const BOARD_SHARE = 0.86;
/** What the cover store may hold, mips included: a phone's shelf stays at 512, a single book goes as sharp as it is shown. */
const BUDGET = { desktop: 96 * 2 ** 20, touch: 28 * 2 ** 20 };

/** The store's sizes (its height): every mip level of a layer and of its quarters a whole number of pixels, down to 16 across. */
const STORE_SIZES = [512, 768, 1024, 1280, 1536, 2048];

/**
 * The store's art layer size (its height; 1.5 as wide): a texel or more for every pixel of the
 * board on screen, as far as `layers` of it fit the budget (a layer is 1.5 H² texels of 4 bytes, a
 * third more with its mips: 8 H² bytes) and the widest texture the GPU takes (`maxTexture`, across).
 */
export function storeHeight(canvasHeight: number, layers: number, touch: boolean, maxTexture = 8192): number {
  const budget = touch ? BUDGET.touch : BUDGET.desktop;
  const fits = STORE_SIZES.filter((h) => h === 512 || (8 * h * h * layers <= budget && 1.5 * h <= maxTexture));
  return fits.find((h) => h >= canvasHeight * BOARD_SHARE) ?? fits[fits.length - 1];
}

/** Mip levels down to 16 pixels across (every region still a whole number of pixels). */
export function levelCount(height: number): number {
  let n = 0;
  while ((1.5 * height) >> n >= 16) n++;
  return n;
}

export interface CoverHost {
  readonly view: BookView;
  /** The canvas's height in device pixels, when the store is made (the covers are drawn for it). */
  height(): number;
  /** Whether this is a touch screen (a phone or tablet: the store's budget is smaller). */
  touch(): boolean;
  /** The widest texture the GPU takes. */
  maxTexture(): number;
  /** The canvas's width over its height (CSS pixels). */
  aspect(): number;
  /** Whether frames are running, and asking for one. */
  busy(): boolean;
  wake(): void;
  /** The canvas (moving covers hold still while it is out of view). */
  readonly canvas?: HTMLCanvasElement;
  /** Whether the scene is moving (the row, a leaf, the book in the hand): a shelf's other covers hold still meanwhile. */
  moving?(): boolean;
}

/**
 * The shelf's geometry in units of a book's height (the engine's: its books stand 20.1 world units
 * tall, the row's plane sees 33.5 tall, the face-out book takes 15.13 across, spines stand 0.94 apart):
 * the view's half width per unit of aspect, the face-out book's half width, and the gap.
 */
const VIEW_HALF = 0.833;
const FACE_HALF = 0.376;
const GAP = 0.047;
/** Books beyond those on screen either side whose covers are drawn with them (a nudge, a glide). */
const MARGIN = 2;

/** Asks for `f` in idle time (Safari has no requestIdleCallback: a tenth of a second later). */
const later = (f: () => void) => (typeof requestIdleCallback === "function" ? requestIdleCallback(f) : setTimeout(f, 100));

/** Resolves just after the next frame while frames run (in the idle time where the browser says), else at once. */
function afterFrame(busy: boolean): Promise<void> {
  return new Promise((resolve) => {
    if (!busy) resolve();
    else if (typeof requestIdleCallback === "function") requestAnimationFrame(() => requestIdleCallback(() => resolve(), { timeout: 50 }));
    else requestAnimationFrame(() => setTimeout(resolve, 0));
  });
}

interface Entry {
  content: Content;
  look: CoverLook;
  /** Bumped when it changes: drawings under way for an older one are dropped. */
  gen: number;
  /** Whether its slot, and its whole layer, are up to date. */
  slotDone: boolean;
  layer: number;
  layerDone: boolean;
}

/**
 * The cover store: every book's slot (on a shelf) and whole layers for the book in hand and, on a
 * shelf, its neighbours either side, drawn as they are wanted.
 */
export class CoverStore {
  private books: Entry[] = [];
  private H = 0;
  private layers = 0;
  private hiCount = 0;
  private masks = 0;
  private focus = 0;
  /** Which book each whole layer holds (−1: none). */
  private holds: number[] = [];
  private running = false;
  /** Ends a wait for idle time. */
  private interrupt: (() => void) | null = null;
  private destroyed = false;
  /** The canvases books are painted on, and the slots' (made as drawing starts, let go when it is done). */
  private scratch: Painted | null = null;
  private slotCanvases = new Map<number, CanvasRenderingContext2D>();
  /** A slot's masks kept from its drawing until the book sharing their texels is drawn. */
  private pending = new Map<number, Uint8ClampedArray>();
  /** The covers whose art moves (made, in a chunk of its own, for the first such cover). */
  private motion: Animator | null = null;
  /** A drawing's moving strips, handed on by `run` once the drawing is known to be current. */
  private caught: Caught | null = null;

  /**
   * `shelf`: the books are a shelf's; `reach`: how many books either side of the one in hand its
   * scene shows (none: the row's, measured from the spines' widths).
   */
  constructor(
    private readonly host: CoverHost,
    private readonly shelf: boolean,
    private readonly reach?: number,
  ) {}

  /** Every book's content and colours (a new store, drawn afresh). */
  setAll(contents: readonly Content[], looks: readonly CoverLook[], selected: number): void {
    this.books = contents.map((content, i) => ({ content, look: looks[i], gen: 0, slotDone: false, layer: -1, layerDone: false }));
    this.focus = selected;
    const n = this.books.length;
    this.hiCount = this.shelf ? Math.min(3, n) : 1;
    const slots = this.shelf ? Math.ceil(n / 4) : 0;
    const art = this.hiCount + slots;
    this.masks = art;
    // Four art layers' masks to a group: the first alone in a mask layer, then two groups to one.
    this.layers = art + Math.floor(Math.ceil(art / 4) / 2) + 1;
    this.H = storeHeight(this.host.height(), this.layers, this.host.touch(), this.host.maxTexture());
    this.holds = Array.from({ length: this.hiCount }, () => -1);
    this.scratch = null;
    this.slotCanvases.clear();
    this.pending.clear();
    this.motion?.destroy();
    this.motion = null;
    this.host.view.make_store(true, 1.5 * this.H, this.H, this.layers, levelCount(this.H), 0);
    this.books.forEach((_, i) => this.map(i));
    this.plan();
  }

  /** Book `i`'s content or colours changed. */
  set(i: number, content: Content, look: CoverLook): void {
    const b = this.books[i];
    if (!b) return;
    b.content = content;
    b.look = look;
    b.gen++;
    b.slotDone = false;
    b.layerDone = false;
    this.pending.delete(i);
    this.motion?.drop(i);
    this.map(i);
    this.plan();
  }

  /** The book in hand changed: its whole layer (and its neighbours') are drawn next. */
  setFocus(selected: number): void {
    if (selected === this.focus) return;
    this.focus = selected;
    this.plan();
    this.motion?.refresh();
  }

  /** What is on screen may have changed (the book opened or shut, the canvas resized): moving covers look again at which play. */
  refresh(): void {
    this.motion?.refresh();
  }

  private slotOf(i: number): number {
    return this.shelf ? 4 * this.hiCount + i : -1;
  }

  /** Tells the engine where book `i`'s art is (only what is drawn). */
  private map(i: number): void {
    const b = this.books[i];
    const masks = this.masks;
    this.host.view.set_content(
      i,
      b.content.pages != null,
      b.slotDone ? this.slotOf(i) : -1,
      b.layerDone ? b.layer : -1,
      materialArray(b.content.cover?.material, masks),
    );
    this.host.wake();
  }

  /** Resolves in idle time while no frames run, or when `plan` has something new (`interrupt`). */
  private idle(): Promise<void> {
    return new Promise((resolve) => {
      const done = () => {
        this.interrupt = null;
        resolve();
      };
      this.interrupt = done;
      const go = () => {
        if (this.interrupt !== done) return;
        if (this.host.busy()) later(go);
        else done();
      };
      later(go);
    });
  }

  /** Hands whole layers to the book in hand and its neighbours, and starts drawing what is missing. */
  private plan(): void {
    const n = this.books.length;
    const wanted = [this.focus, this.focus + 1, this.focus - 1].filter((i) => i >= 0 && i < n).slice(0, this.hiCount);
    // Layers held by books no longer wanted are free.
    this.holds.forEach((i, layer) => {
      if (i >= 0 && !wanted.includes(i)) {
        const b = this.books[i];
        b.layer = -1;
        b.layerDone = false;
        this.holds[layer] = -1;
        this.motion?.release(i);
        this.map(i);
      }
    });
    for (const i of wanted) {
      const b = this.books[i];
      if (b.layer >= 0) continue;
      const free = this.holds.indexOf(-1);
      if (free < 0) break;
      this.holds[free] = i;
      b.layer = free;
      b.layerDone = false;
    }
    // A drawing waiting for idle time looks again at what is next.
    this.interrupt?.();
    void this.run();
  }

  /**
   * The books a shelf shows around the book in hand, and `MARGIN` more either side: from the spines'
   * widths (`spine_aspect`) out to the view's edges, and further on one side where the row's other
   * end is in view (its ends stay on screen, so the row stands off centre there).
   */
  private onScreen(margin = MARGIN): [number, number] {
    const n = this.books.length;
    if (this.reach !== undefined) return [this.focus - this.reach - margin, this.focus + this.reach + margin];
    const half = VIEW_HALF * this.host.aspect();
    const span = (dir: 1 | -1, reach: number): [number, number] => {
      let edge = FACE_HALF;
      let i = this.focus + dir;
      for (; i >= 0 && i < n && edge + GAP < reach; i += dir) edge += GAP + this.host.view.spine_aspect(i);
      return [i - dir, edge];
    };
    const [, left] = span(-1, Infinity);
    const [, right] = span(1, Infinity);
    const lo = span(-1, half + Math.max(0, half - right))[0];
    const hi = span(1, half + Math.max(0, half - left))[0];
    return [lo - margin, hi + margin];
  }

  /** The next drawing: the book in hand's layer, its neighbours', then slots outward from it (those off screen marked `far`). */
  private next(): { i: number; whole: boolean; far?: boolean } | null {
    const n = this.books.length;
    for (const i of [this.focus, this.focus + 1, this.focus - 1]) {
      const b = this.books[i];
      if (b && b.layer >= 0 && !b.layerDone) return { i, whole: true };
    }
    if (!this.shelf) return null;
    const [lo, hi] = this.onScreen();
    for (let d = 0; d < n; d++) {
      for (const i of [this.focus + d, this.focus - d]) {
        const b = this.books[i];
        if (b && !b.slotDone) return { i, whole: false, far: i < lo || i > hi };
      }
    }
    return null;
  }

  private async run(): Promise<void> {
    if (this.running) return;
    this.running = true;
    try {
      for (let job = this.next(); job && !this.destroyed; job = this.next()) {
        // A cover out of view waits for idle time with no frames running (or for one nearer to be
        // wanted), then whatever is next goes.
        if (job.far) {
          await this.idle();
          if (this.destroyed) return;
          job = this.next();
          if (!job) break;
          if (job.far && this.host.busy()) continue;
        }
        const { i, whole } = job;
        const b = this.books[i];
        const gen = b.gen;
        const layer = b.layer;
        await afterFrame(this.host.busy());
        if (this.destroyed) return;
        if (gen !== b.gen || (whole && layer !== b.layer)) continue;
        this.caught = null;
        const ok = await this.draw(i, whole).catch((e: unknown) => {
          console.warn(`books3d: the cover of book ${i} could not be drawn`, e);
          return false;
        });
        const caught = this.caught;
        this.caught = null;
        if (this.destroyed) return;
        if (gen !== b.gen || (whole && layer !== b.layer)) continue;
        if (whole) b.layerDone = true;
        else b.slotDone = true;
        // A cover that failed keeps the board's colour (and isn't tried again until it changes).
        if (ok) {
          this.map(i);
          if (caught) this.motion?.commit(caught);
        }
      }
      // Everything is drawn: the canvases (16 MB at the large store) go until something changes.
      this.scratch = null;
      this.slotCanvases.clear();
    } finally {
      this.running = false;
    }
  }

  /** Draws book `i` and writes it into its whole layer, or its slot. */
  private async draw(i: number, whole: boolean): Promise<boolean> {
    const b = this.books[i];
    const H = this.H;
    const W = 1.5 * H;
    this.scratch ??= { art: canvas(W, H), foil: canvas(W, H), gloss: canvas(W / 2, H / 2), emboss: canvas(W / 2, H / 2) };
    const p = this.scratch;
    // Moving art is drawn at the frame it is at, and its strips kept for the frames to come.
    const anim = await this.animator(b.content.cover);
    const frame = anim ? (s: CoverSource) => kindOf(s).then((k) => (k ? anim.frame(s, k) : null)) : undefined;
    await this.paintBook(i, p, frame);
    const layout = coverLayout(H, this.host.view.spine_aspect(i), b.look);
    const drawn = {
      i,
      layout,
      look: b.look,
      cover: b.content.cover,
      rtl: b.content.dir === "rtl" && !b.content.top,
      top: !!b.content.top,
      levels: levelCount(H),
    };
    if (whole) {
      const r = this.regions(p, W, H, null);
      this.writeArt(b.layer, 0, W, H, r);
      this.writeMasks(b.layer, 0, W, H, r.masks, null);
      this.caught = anim?.capture({ ...drawn, art: r.art, layer: b.layer, x: 0, place: null }) ?? null;
      return true;
    }
    const slot = this.slotOf(i);
    const sw = 0.375 * H;
    const place = this.slotPlace();
    const r = this.regions(p, sw, H, place);
    this.writeArt(slot >> 2, (slot & 3) * sw, sw, H, r);
    this.caught = anim?.capture({ ...drawn, art: r.art, layer: slot >> 2, x: (slot & 3) * sw, place }) ?? null;
    // Past the first mask group, a slot's masks share their texels with those of the book 16 on (or
    // back), in the paired group: both go in together, the other's kept from its drawing until this
    // one's (or, gone, painted again).
    const g = slot >> 4;
    const j = g ? i + (g & 1 ? 16 : -16) : -1;
    const other = this.books[j];
    let theirs = other ? (this.pending.get(j) ?? null) : null;
    if (!theirs && other?.slotDone) {
      await this.paintBook(j, p);
      theirs = this.regions(p, sw, H, this.slotPlace()).masks;
    }
    this.writeMasks(slot >> 2, (slot & 3) * sw, sw, H, r.masks, theirs);
    this.pending.delete(j);
    if (other && !other.slotDone) this.pending.set(i, r.masks);
    return true;
  }

  /** Paints book `i`'s cover into `p`'s canvases. */
  private paintBook(i: number, p: Painted, frame?: Frame): Promise<void> {
    const b = this.books[i];
    return paint(p, b.content.cover ?? null, b.content, coverLayout(this.H, this.host.view.spine_aspect(i), b.look), b.look, frame);
  }

  /** The animator, for a cover whose art has a video or an animated image (and may move); else null. */
  private async animator(cover: Cover | null): Promise<Animator | null> {
    if (!cover?.art || cover.animate === false) return null;
    const kinds = await Promise.all(sourcesOf(cover.art).map((p) => kindOf(p.source)));
    if (!kinds.some(Boolean)) return null;
    const { Animator } = await motion();
    if (this.destroyed) return null;
    this.motion ??= new Animator({
      view: this.host.view,
      shelf: this.shelf,
      canvas: this.host.canvas,
      focus: () => this.focus,
      shown: () => (this.shelf ? this.onScreen(0) : [0, 0]),
      moving: () => this.host.moving?.() ?? false,
      wake: () => this.host.wake(),
    });
    return this.motion;
  }

  /** How a book's slot is drawn from its painted canvases at scale `k`: the spine as it is, the front board, the back board and the swatch at a third (a jacket's flaps with their boards). */
  private slotPlace(): Place {
    const H = this.H;
    const W = 1.5 * H;
    const third = H / 3;
    // The atlas's regions as the shader takes them (a jacket's flaps go with their boards).
    const rect = ([a, b]: readonly [number, number]): CoverRect => ({ x: a * H, y: 0, width: (b - a) * H, height: H });
    const layout = { swatch: rect(REGIONS.swatch), back: rect(REGIONS.back), spine: rect(REGIONS.spine), front: rect(REGIONS.front) };
    return (g, src, k) => {
      const s = src.width / W;
      const from = (r: CoverRect): [number, number, number, number] => [r.x * s, r.y * s, r.width * s, r.height * s];
      g.imageSmoothingQuality = "high";
      g.drawImage(src, ...from(layout.spine), 0, 0, 0.15 * H * k, H * k);
      g.drawImage(src, ...from(layout.front), 0.15 * H * k, 0, (0.65 / 3) * H * k, third * k);
      g.drawImage(src, ...from(layout.back), 0.15 * H * k, third * k, (0.65 / 3) * H * k, third * k);
      g.drawImage(src, ...from(layout.swatch), 0.15 * H * k, 2 * third * k, (0.65 / 3) * H * k, third * k);
    };
  }

  /**
   * A region `w` × `h` of the painted canvases, drawn by `place` at scale `k` (or, for a whole layer,
   * read as they are): the art with the foil in its alpha, and the masks at half size, gloss and the
   * emboss (foil pressed in a little), two bytes a pixel.
   */
  private regions(
    p: Painted,
    w: number,
    h: number,
    place: Place | null,
  ): { art: Uint8ClampedArray<ArrayBuffer>; half: Uint8ClampedArray<ArrayBuffer>; masks: Uint8ClampedArray<ArrayBuffer> } {
    const region = (src: CanvasRenderingContext2D, k: number) => {
      if (!place) return src.getImageData(0, 0, w * k, h * k).data;
      let g = this.slotCanvases.get(k);
      if (!g) this.slotCanvases.set(k, (g = canvas(w * k, h * k)));
      g.clearRect(0, 0, w * k, h * k);
      place(g, src.canvas, k);
      return g.getImageData(0, 0, w * k, h * k).data;
    };
    const art = region(p.art, 1);
    const foil = region(p.foil, 1);
    for (let o = 0; o < art.length; o += 4) art[o + 3] = foil[o];
    const f = halve(art, w, h);
    const gloss = region(p.gloss, 0.5);
    const emboss = region(p.emboss, 0.5);
    const masks = new Uint8ClampedArray(gloss.length / 2);
    for (let o = 0, m = 0; o < gloss.length; o += 4, m += 2) {
      masks[m] = gloss[o];
      masks[m + 1] = emboss[o] - 0.3 * f[o + 3];
    }
    return { art, half: f, masks };
  }

  /** Writes art `art` (`w` × `h`, its first mip `half`, and the rest) at x `x` of art layer `layer`. */
  private writeArt(
    layer: number,
    x: number,
    w: number,
    h: number,
    { art, half }: { art: Uint8ClampedArray<ArrayBuffer>; half: Uint8ClampedArray<ArrayBuffer> },
  ): void {
    let d = art;
    for (let l = 0; l < levelCount(this.H); l++) {
      if (l) d = l === 1 ? half : halve(d, w >> (l - 1), h >> (l - 1));
      this.host.view.upload_pixels(true, layer, l, x >> l, 0, w >> l, h >> l, new Uint8Array(d.buffer));
    }
  }

  /**
   * Writes art layer `layer`'s masks (half of `w` × `h`, two bytes a pixel) at x `x` / 2 of its
   * quarter: four art layers to a group, a group's quarters as a mask layer's; the first group alone,
   * the rest two groups to a mask layer, the first's in red and green, the second's in blue and alpha,
   * the other group's `theirs` alongside (none: 0 and 255).
   */
  private writeMasks(layer: number, x: number, w: number, h: number, ours: Uint8ClampedArray, theirs: Uint8ClampedArray | null): void {
    const g = layer >> 2;
    const second = g > 0 && g % 2 === 0;
    const [a, b] = second ? [theirs, ours] : [ours, theirs];
    let d = new Uint8ClampedArray(ours.length * 2);
    const put = (src: Uint8ClampedArray | null, c: number) => {
      if (src) {
        for (let o = c, m = 0; o < d.length; o += 4, m += 2) {
          d[o] = src[m];
          d[o + 1] = src[m + 1];
        }
      } else for (let o = c + 1; o < d.length; o += 4) d[o] = 255;
    };
    put(a, 0);
    put(b, 2);
    const q = layer & 3;
    const mx = (q & 1) * 0.75 * this.H + x / 2;
    const my = (q >> 1) * 0.5 * this.H;
    for (let l = 0; l < levelCount(this.H); l++) {
      if (l) d = halve(d, (w / 2) >> (l - 1), (h / 2) >> (l - 1));
      this.host.view.upload_pixels(true, this.masks + Math.ceil(g / 2), l, mx >> l, my >> l, (w / 2) >> l, (h / 2) >> l, new Uint8Array(d.buffer));
    }
  }

  destroy(): void {
    this.destroyed = true;
    this.motion?.destroy();
    this.motion = null;
  }
}
