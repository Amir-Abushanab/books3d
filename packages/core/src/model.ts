import { DEFAULT_ASPECT, shapeOf } from "./page.ts";

export { DEFAULT_ASPECT };

/**
 * The book's feel: the engine's tuning values (`books3d_sim::Params`). Angles in radians unless the
 * name says degrees; "per frame" constants are per 60 Hz frame; lengths in scene units (a page is
 * 15.046 wide).
 */
export interface Params {
  /** Paper stiffness: caps the curl sweep at 6× this. */
  stiffness: number;
  /** Snap-spring damping of a leaf's spine angle. */
  damping: number;
  /** How much dropping tips widen the gap between neighbouring leaves (0…1). */
  tipFold: number;
  /** Global time scale. */
  timeScale: number;
  /** How much of the block between the boards the leaves fill (0.632: all of it). */
  stackThickness: number;
  /** Largest curl sweep, degrees. */
  sweepMaxDeg: number;
  /** Front power of a live leaf's and of the blocks' profile: how much of the bend sits at the spine. */
  pageFrontPower: number;
  stackFrontPower: number;
  /** The slight reverse curl toward the fore-edge, and its power. */
  endReverse: number;
  reversePower: number;
  /** The free end's flop near upright. */
  flop: number;
  /** The dragged leaf's tip flop: strength, where it starts across the page, falloff, and the band around upright. */
  tipFlop: number;
  tipFlopFrom: number;
  tipFlopFalloff: number;
  tipFlopBand: number;
  /** The spine hinge ("thin" profile): head value, where it turns, from which side fill it takes over. */
  thinHead: number;
  thinTurnStart: number;
  thinTurnEnd: number;
  thinRampStart: number;
  thinFrontRelax: number;
  thinCurlEase: number;
  /** The drag curl: roll at full drag (radians), its power, the fold's tilt with the grab height (degrees), pivot, span, stretch. */
  curlRad: number;
  curlPower: number;
  foldTiltDeg: number;
  pivotU: number;
  pivotV: number;
  span: number;
  stretch: number;
  /** Hover curl as a fraction of the drag curl. */
  hoverFrac: number;
  /** Screen widths of drag per half turn. */
  halfTurnWidth: number;
  /** The cursor's push on the stacks: easing rate (1/s), room near an edge, edge ease power, pull near the middle. */
  pushEase: number;
  edgeCurl: number;
  edgeEasePower: number;
  maxReading: number;
  /** The picture's grain: a coloured film grain moving each frame, and the soft shadows' dither. 1 (the default) as the reference has it; 0 takes both away (the shadows take more taps instead), for a smooth picture or a recording that encodes cleanly. */
  grain: number;
}

/** `Params`' keys in the engine's order (`books3d_sim::Params::to_array`). */
export const PARAM_KEYS = [
  "stiffness",
  "damping",
  "tipFold",
  "timeScale",
  "stackThickness",
  "sweepMaxDeg",
  "pageFrontPower",
  "stackFrontPower",
  "endReverse",
  "reversePower",
  "flop",
  "tipFlop",
  "tipFlopFrom",
  "tipFlopFalloff",
  "tipFlopBand",
  "thinHead",
  "thinTurnStart",
  "thinTurnEnd",
  "thinRampStart",
  "thinFrontRelax",
  "thinCurlEase",
  "curlRad",
  "curlPower",
  "foldTiltDeg",
  "pivotU",
  "pivotV",
  "span",
  "stretch",
  "hoverFrac",
  "halfTurnWidth",
  "pushEase",
  "edgeCurl",
  "edgeEasePower",
  "maxReading",
  "grain",
] as const satisfies readonly (keyof Params)[];

/** The feel every book starts with: the engine's tuning values (`Params`). */
export const DEFAULT_PARAMS: Params = {
  stiffness: 0.621,
  damping: 0.32839134,
  tipFold: 1,
  timeScale: 1,
  stackThickness: 0.632022,
  sweepMaxDeg: 205.349254,
  pageFrontPower: 4,
  stackFrontPower: 4,
  endReverse: 0.089355,
  reversePower: 1.991211,
  flop: 0.6,
  tipFlop: 1.6,
  tipFlopFrom: 0.5,
  tipFlopFalloff: 1,
  tipFlopBand: 0.28,
  thinHead: 0.38,
  thinTurnStart: 0.015,
  thinTurnEnd: 0.13,
  thinRampStart: 0.6,
  thinFrontRelax: 0,
  thinCurlEase: 0,
  curlRad: 7.02,
  curlPower: 0.86,
  foldTiltDeg: 31.5,
  pivotU: 0.74,
  pivotV: 0.5,
  span: 32.4,
  stretch: 0,
  hoverFrac: 0.14,
  halfTurnWidth: 0.73,
  pushEase: 7,
  edgeCurl: 0.3,
  edgeEasePower: 4,
  maxReading: 0.2,
  grain: 1,
};

/** Tuning ranges for a panel: [min, max, step?]. */
export const PARAM_RANGES: { [K in keyof Params]: [number, number, number?] } = {
  stiffness: [0, 6],
  damping: [0, 0.5],
  tipFold: [0, 1],
  timeScale: [0, 2],
  stackThickness: [0.05, 2],
  sweepMaxDeg: [30, 216],
  pageFrontPower: [0.3, 4],
  stackFrontPower: [0.3, 4],
  endReverse: [0, 1.5],
  reversePower: [0.3, 8],
  flop: [-2, 2],
  tipFlop: [0, 3],
  tipFlopFrom: [0.2, 0.98],
  tipFlopFalloff: [0.25, 4],
  tipFlopBand: [0.05, 0.5],
  thinHead: [0, 1],
  thinTurnStart: [0, 0.3],
  thinTurnEnd: [0, 0.5],
  thinRampStart: [0, 0.99],
  thinFrontRelax: [0, 1],
  thinCurlEase: [0, 1],
  curlRad: [0, 8],
  curlPower: [0.2, 6],
  foldTiltDeg: [0, 45],
  pivotU: [0, 1],
  pivotV: [0, 1],
  span: [1, 40],
  stretch: [0, 2],
  hoverFrac: [0, 1],
  halfTurnWidth: [0.2, 2],
  pushEase: [0, 20],
  edgeCurl: [0, 1],
  edgeEasePower: [1, 8],
  maxReading: [0, 0.5],
  grain: [0, 2],
};

/** What the book looks like. Colours are CSS hex (sRGB). */
export interface Design {
  /** Leaves in the book; the first and last are endpapers. At most 1600 (3,196 pages between them; a zine 32). */
  leaves: number;
  /** The page it opens at: leaves on the left. */
  page: number;
  /** Whether it starts open; closed, it shows its front board, and a click opens it. */
  open: boolean;
  /**
   * How the book is bound:
   * - `"case"` (the default): a hardcover, its boards hinged at the spine, endpapers inside;
   * - `"paperback"`: a soft cover glued flush to the block's spine (no boards, no overhang, no
   *   endpapers): its first and last leaves are the cover, which turns as a stiffer leaf does, curling
   *   less than the pages under the hand and as it opens, and shows its art printed on coated card,
   *   with the cover's foil, varnish and (shallow) emboss as a hardcover's case has them;
   * - `"spiral"`: wire-bound: a coil through holes along the spine edge, the leaves turning rigidly
   *   round it with no gutter curve (a gap where the coil is), its covers paper or board (`covers`);
   *   its left-hand side folds all the way round behind it (`Book.fold()`, or dragging a left-hand
   *   leaf on to the left), as a notebook is held;
   * - `"board"`: a board book: a hardcover's boards over a few leaves of thick card that turn rigidly
   *   about the spine (no gutter curve), their thickness showing at their edges as they turn, their
   *   fore-edge corners and the boards' rounded (give it few leaves and a good thickness, as the
   *   studio's 10 leaves at 4.2);
   * - `"stab"`: thread-bound (stab-sewn), as Chinese, Japanese and Korean books are: no boards and no
   *   glued spine, the block sewn through four holes near its spine edge with thread that runs along
   *   the cover between them, round the spine edge at each and round the head and foot at the end
   *   ones (in the `headbands` colour if one is given, else silk white); its first and last leaves
   *   are soft paper covers showing the cover's art, turning as a leaf a little stiffer than its
   *   pages; each leaf is a sheet folded at the fore-edge, so the fore-edge shows rounded folds and
   *   the spine edge the cut edges, stitched. Give it thin, floppy pages (`flop`, `curlRad`);
   * - `"accordion"`: accordion-folded (a screenfold or concertina), as Mesoamerican codices and
   *   East Asian folded books are: one long strip folded back and forth between two boards, with no
   *   spine. Each leaf is two panels of the strip folded at the fore-edge and joined to the next leaf
   *   by a fold at the spine edge, so a turn unfolds the strip there and the leaf goes over flat about
   *   that fold (no gutter curve), curling only under the hand; both edges of the stack show the
   *   strip's zigzag of folds; its first and last leaves are boards (card 0.16 thick over
   *   them, the cover's art outside, blank paper inside, as the strip's end panels pasted down);
   * - `"scroll"`: a scroll, one long sheet rolled on two wooden rollers (in the cover's colour) with
   *   handles at the head and foot, read by rolling it along rather than turning: the two pages a spread
   *   would show lie flat between the rollers, each roller as thick as the sheet wound on it, and a drag,
   *   a key, `next()` or `goTo()` rolls the sheet on as it would turn a leaf; shut, the rollers lie
   *   together;
   * - `"zine"`: a stapled booklet (as `zine: true`).
   */
  binding: Binding;
  /**
   * A spiral book's covers: `"paper"` (the default; its first and last leaves) or `"board"` (card over
   * them, its art outside). A hardcover's (`binding: "case"`): boards (`"paper"` or `"board"`), or
   * `"limp"`: soft leather instead of boards, as pocket Bibles, prayer books and diaries are bound,
   * hinged at the spine as boards are but flexing along its length as the closed book swings in the
   * hand, its edge past the block drooping back as the book opens (see `yapp`).
   */
  covers: "paper" | "board" | "limp";
  /** Limp covers with yapp edges: the leather overhangs the block and is folded round its fore-edge, head and foot, the two covers' edges meeting over it shut; open, the folds relax. */
  yapp: boolean;
  /**
   * How much the paper shows its other side through, 0 (the default: opaque, a book paper's own faint
   * ghost) to 1: thin paper, as a Bible's or a dictionary's India paper is, each page's other side
   * faintly visible through it, mirrored as it lies behind.
   */
  showThrough: number;
  /**
   * A thumb index, as dictionaries and Bibles have: half-moon notches cut into the fore-edge, stepped
   * down it, one for each section, each cut through every leaf before its section starts, so its
   * floor is the section's first page, with a tab printed there showing the section's label (a dark
   * tab in the cover's colour, the label in the foil's). `true` gives the alphabet grouped as a
   * dictionary's (`THUMB_LETTERS`); or give the labels (up to 26, each up to four letters or digits).
   * The sections spread evenly through the book unless `thumbPages` places them.
   */
  thumbIndex: boolean | readonly string[];
  /** Each thumb-index section's first page, counted as `page` is (the leaves on the left when it is open there), in the labels' order; missing ones spread evenly. */
  thumbPages: readonly number[];
  /**
   * The leaves' stock: `"paper"` (the default) or `"vellum"`, prepared skin as medieval manuscripts
   * are written on: stiffer, its leaves go over flatter and lift less under the hand, warm where the
   * light comes through, a little translucent and cockled in slow waves (give it a feel to match:
   * Book Studio's Vellum leaves).
   */
  stock: "paper" | "vellum";
  /** Clasps over the fore-edge: 0 (the default), 1 or 2 metal straps hinged on the back board and hooked over a catch on the front, which swing back off before the boards open, and shut after them. A hardcover's. */
  clasps: number;
  /** Bosses: metal corner pieces at each board's four corners and a domed boss in its middle. */
  bosses: boolean;
  /** The clasps' and bosses' metal (a CSS colour): brass by default. */
  metal: string;
  /** The fore-edge corners: `"square"` (the default) or `"round"`, the leaves', the blocks' and the boards' (as a board book's always are). */
  corners: "square" | "round";
  /** A zine: a stapled booklet of at most 32 leaves with paper covers, every leaf live, stiffer paper that bends half as far; tapping a cover closes it. The same as `binding: "zine"`. */
  zine: boolean;
  /** The book's thickness in the reference book's units (3.374 is the reference). */
  thickness: number;
  /** Dark theme lights (the page behind the canvas should be dark too). */
  dark: boolean;
  /** Board cloth. */
  cover: string;
  paper: string;
  ink: string;
  /** The endpapers' stock, printed all over with a small mark in a little of the ink: pasted inside the boards and the first and last leaves. */
  endpaper: string;
  /** The foil on the boards (and a zine's cover print). */
  accent: string;
  /**
   * The page's width over its height (`DEFAULT_ASPECT`, about 0.656, is a portrait octavo): above 1 a
   * landscape book, 1 a square one, below 0.5 a tall, narrow one. The page keeps its area, so a book
   * of another shape stands on a shelf at its own height and width; on its own it is fitted to the
   * view. Its pages are laid out at its proportions (pass the same `aspect` to `paginate()`), and its
   * cover's boards are drawn in them (`CoverLayout.boardAspect`).
   */
  aspect: number;
  /**
   * The page edges' finish: `"plain"` (the default), `"gilt"` (gold leaf in `edgeColor`, dark but for
   * its glints), `"sprayed"` (`edgeColor` over the paper's grain) or `"deckled"` (rough-cut, the
   * fore-edge torn and uneven).
   */
  edges: "plain" | "gilt" | "sprayed" | "deckled";
  /** The gilt's or the spray's colour. */
  edgeColor: string;
  /**
   * A ribbon bookmark in this colour (null: none): it marks the page the book is open at, from the head
   * of the spine down the gutter and out past the foot, its tail swinging a little as the book leans.
   * Several (an array of up to three colours, as a lectern Bible or a missal has) each mark a place of
   * their own (`ribbonPages`): those at one place lie side by side out from the gutter, and one marking
   * a page further on lies between its leaves, only its tail showing at the foot until it is reached.
   */
  ribbon: string | readonly string[] | null;
  /**
   * Where each ribbon lies, in `ribbon`'s order: the page it marks, counted as `page` is (the leaves on
   * the left when it is open there), or null for the page the book is open at (the default for every
   * ribbon). A ribbon stays at its page while the book is read past it.
   */
  ribbonPages: readonly (number | null)[];
  /** Headbands in this colour (null: none): a bead of thread in two colours at the head and foot of the spine. A thread-bound book (`binding: "stab"`) has none: this is its thread's colour. */
  headbands: string | null;
  /** The spine's back: `"round"` (the default, a hardcover's rounded back) or `"flat"`. */
  spine: "round" | "flat";
  /**
   * A dust jacket over a hardcover: a printed paper wrapper, its flaps folded inside the boards. The
   * cover's art goes on the jacket (its atlas gains the flaps, `CoverLayout.frontFlap` and `backFlap`,
   * and narrower boards), and the case underneath is the design's cloth, showing at the head and foot
   * and inside the boards past the flaps; on a shelf the jacket's spine shows.
   */
  jacket: boolean;
  /**
   * Where it is bound: `"side"` (the default) or `"top"`, a notepad's or a wall calendar's binding
   * along the top edge: the book is drawn a quarter turn round, its pages flipping upward over the top,
   * and its page images and cover art are drawn turned to read upright. The page keeps `aspect` as the
   * reader sees it (a landscape pad is wider than tall). Drag a page up to turn it on, down to turn
   * back; ArrowUp and ArrowRight turn forward, ArrowDown and ArrowLeft back. In read mode its pages
   * sit one above the other, each framed whole: swipe up and down between them, and on past the
   * bottom page to turn the leaf up (past the top one, back). A right-to-left book bound
   * at the top keeps its text right to left but flips upward the same (it isn't mirrored). On a shelf
   * it stands spine-out as any book does, and turns its binding to the top as it turns face-out.
   */
  bound: "side" | "top";
  /**
   * The shadow the book casts on the wall behind it, 0 to 1 (1, the default: as the reference casts
   * it). 0 leaves the canvas clear round the book, for a page that draws its own shadow under it.
   */
  wallShadow: number;
}

/** The look every book starts with: a 120-leaf hardcover, open at its first spread (`Design`). */
export const DEFAULT_DESIGN: Design = {
  leaves: 120,
  page: 1,
  open: true,
  binding: "case",
  covers: "paper",
  yapp: false,
  corners: "square",
  showThrough: 0,
  thumbIndex: false,
  thumbPages: [],
  stock: "paper",
  clasps: 0,
  bosses: false,
  metal: "#b88a45",
  zine: false,
  thickness: 3.374,
  dark: false,
  cover: "#2b3352",
  paper: "#ffffff",
  ink: "#2a2824",
  endpaper: "#ffffff",
  accent: "#b89450",
  aspect: DEFAULT_ASPECT,
  edges: "plain",
  edgeColor: "#c9a24a",
  ribbon: null,
  ribbonPages: [],
  headbands: null,
  spine: "round",
  jacket: false,
  bound: "side",
  wallShadow: 1,
};

export function paramsArray(p: Partial<Params>): Float32Array {
  const full = { ...DEFAULT_PARAMS, ...p };
  return Float32Array.from(PARAM_KEYS.map((k) => full[k]));
}

/** A CSS hex colour as sRGB channels in 0…1. */
export function rgb(hex: string): [number, number, number] {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  const n = m ? Number.parseInt(m[1], 16) : 0;
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

/** A design's binding (`Design.binding`). */
export type Binding = "case" | "paperback" | "zine" | "spiral" | "board" | "stab" | "accordion" | "scroll";

/** The engine's code for a binding (`books3d_engine::Design::binding`). */
const BINDINGS: Record<Binding, number> = { case: 0, paperback: 1, zine: 2, spiral: 3, board: 5, stab: 6, accordion: 7, scroll: 8 };

/** The page edges' finishes, in the engine's order. */
const EDGES = ["plain", "gilt", "sprayed", "deckled"] as const;

/** A CSS hex colour as one number, 0xrrggbb (exact in the engine's 32-bit floats). */
function packed(hex: string): number {
  const [r, g, b] = rgb(hex);
  return Math.round(r * 255) * 65536 + Math.round(g * 255) * 256 + Math.round(b * 255);
}

/** Whether a design is a zine (`zine: true`, or `binding: "zine"`). */
export const isZine = (d: Partial<Design>): boolean => d.zine === true || d.binding === "zine";

/** Where the more details start in `designArray`'s layout (the ribbons', then limp covers, a yapp and rounded corners), where a thumb index's tab count is, and the clasps' count and the bosses. */
const MORE_AT = 34;
const THUMBS_AT = 43;
const METAL_AT = 96;

/** A thumb index's labels with `thumbIndex: true`: the alphabet grouped as a dictionary's. */
export const THUMB_LETTERS: readonly string[] = ["A", "B", "C", "D", "E", "F", "G", "H", "IJ", "K", "L", "M", "N", "O", "PQ", "R", "S", "T", "UV", "WXYZ"];
/** The most tabs a thumb index has. */
const THUMBS_MOST = 26;

/** A thumb-index label as the engine reads it: up to four of A to Z (either case, 1 to 26) and 0 to 9 (27 to 36), six bits each; other characters are left out. */
function packLabel(label: string): number {
  const codes = [...label.toUpperCase()]
    .map((c) => (c >= "A" && c <= "Z" ? c.charCodeAt(0) - 64 : c >= "0" && c <= "9" ? c.charCodeAt(0) - 48 + 27 : 0))
    .filter((c) => c > 0)
    .slice(0, 4);
  return codes.reduce((sum, c, i) => sum + c * 64 ** i, 0);
}

/** Whether a design in `designArray`'s layout, starting at `offset`, starts open. */
export function designOpen(designs: Float32Array, offset: number): boolean {
  return (designs[offset + 19] ?? 0) > 0.5;
}

/** The engine's parts that draw a design's binding and details (`books3d_engine::Part::DRAWN`). */
export type DrawnPart = "binding" | "details" | "thumbs" | "metal" | "scroll" | "strip";

/**
 * How a shelf lays out its books: `row`, standing spine-out in one row (the default); `stack`, lying
 * in piles on a table; `crate`, standing face-forward in a crate, flipped through as records are; `spiral`, round a spiral bookcase that turns to bring each to the
 * front; `babel`, on the eye-level shelf of a hexagonal gallery of the Library of Babel.
 */
export type ShelfScene = "row" | "stack" | "crate" | "spiral" | "babel";

/** The scenes in the engine's order (`BookView.create`'s `scene` is 1 + the index), and their parts. */
export const SCENES: readonly ShelfScene[] = ["row", "stack", "crate", "spiral", "babel"];
export const SCENE_PARTS = { row: null, stack: "stack", crate: "bin", spiral: "spiral", babel: "babel" } as const;

/** A scene asked for, as the shelf takes it: an unknown one is the row. */
export const sceneOf = (s: unknown): ShelfScene => (SCENES.includes(s as ShelfScene) ? (s as ShelfScene) : "row");

/** Whether a scene's track runs up the screen (stepped with the up and down keys too). */
export const upright = (s: ShelfScene | undefined): boolean => s === "stack" || s === "crate";

/** The engine's `strip()` state bits: an accordion's strip out of its folds, on its way out, whether it did as asked, and whether the book in hand is an accordion. */
export const STRIP_OUT = 1;
export const STRIP_GOING = 8;
export const STRIP_DID = 32;
export const STRIP_ACCORDION = 64;

/** Whether the design at `offset` is an accordion, whose strip pulls out flat. */
export function designStrip(designs: Float32Array, offset: number): boolean {
  return designs[offset + 24] === BINDINGS.accordion;
}

/**
 * The parts of the engine a design in `designArray`'s layout, starting at `offset`, needs
 * (`books3d_engine::Design::needs`): `binding` for a zine, another binding (but a paperback or a
 * scroll), limp covers or rounded corners; `details` for a paperback's spine, ribbons, headbands, a
 * jacket or a top binding; `thumbs` for a thumb index; `metal` for clasps or bosses; `scroll` for a
 * scroll; `strip` for an accordion (its strip pulled out).
 */
export function designParts(designs: Float32Array, offset: number): DrawnPart[] {
  const at = (i: number) => designs[offset + i] ?? 0;
  const any = (from: number, to: number) => designs.subarray(offset + from, offset + to).some((x) => x > 0);
  const binding = at(24);
  const parts: DrawnPart[] = [];
  if (at(20) > 0.5 || ![BINDINGS.case, BINDINGS.paperback, BINDINGS.scroll].includes(binding) || any(MORE_AT + 5, MORE_AT + 8)) parts.push("binding");
  if (binding === BINDINGS.paperback || at(29) + at(30) + at(32) + at(33) > 0 || any(MORE_AT, MORE_AT + 5)) parts.push("details");
  if (at(THUMBS_AT) > 0) parts.push("thumbs");
  if (at(METAL_AT) + at(METAL_AT + 1) > 0) parts.push("metal");
  if (binding === BINDINGS.scroll) parts.push("scroll");
  if (binding === BINDINGS.accordion) parts.push("strip");
  return parts;
}

/**
 * `Design` in the engine's layout (`books3d_engine::Design::from_slice`), for a book that reads right
 * to left if `rtl`, with `pages` pages (an accordion's strip has as many panels; 0: as many as its
 * leaves hold).
 */
export function designArray(d: Partial<Design>, rtl = false, pages = 0): Float32Array {
  const full = { ...DEFAULT_DESIGN, ...d };
  const ribbons = (typeof full.ribbon === "string" ? [full.ribbon] : (full.ribbon ?? [])).slice(0, 3);
  const thumbs = (full.thumbIndex === true ? THUMB_LETTERS : full.thumbIndex || []).slice(0, THUMBS_MOST);
  return Float32Array.from([
    full.leaves,
    full.page,
    full.thickness,
    full.dark ? 1 : 0,
    ...rgb(full.cover),
    ...rgb(full.paper),
    ...rgb(full.ink),
    ...rgb(full.endpaper),
    ...rgb(full.accent),
    full.open ? 1 : 0,
    isZine(full) ? 1 : 0,
    // A top-bound book isn't mirrored, and the engine's page is the reader's turned a quarter round.
    rtl && full.bound !== "top" ? 1 : 0,
    ...shapeOf(full.bound === "top" ? 1 / full.aspect : full.aspect),
    isZine(full) ? BINDINGS.zine : (BINDINGS[full.binding] ?? 0) + (full.binding === "spiral" && full.covers === "board" ? 1 : 0),
    Math.max(0, EDGES.indexOf(full.edges)),
    ...rgb(full.edgeColor),
    ribbons[0] ? packed(ribbons[0]) + 1 : 0,
    full.headbands ? packed(full.headbands) + 1 : 0,
    full.spine === "flat" ? 0 : 1,
    full.jacket ? 1 : 0,
    full.bound === "top" ? 1 : 0,
    // More details (`books3d_engine::MORE`): the second and third ribbons, and each ribbon's place.
    ribbons[1] ? packed(ribbons[1]) + 1 : 0,
    ribbons[2] ? packed(ribbons[2]) + 1 : 0,
    ...[0, 1, 2].map((i) => {
      const p = full.ribbonPages[i];
      return p == null || !Number.isFinite(p) ? 0 : Math.max(0, Math.round(p)) + 1;
    }),
    // Limp covers (a hardcover's) and their yapp; rounded corners.
    full.covers === "limp" ? 1 : 0,
    full.covers === "limp" && full.yapp ? 1 : 0,
    full.corners === "round" ? 1 : 0,
    // How much the paper shows through (the engine's main module, not the binding part).
    Math.min(1, Math.max(0, full.showThrough || 0)),
    // A thumb index: its tab count, then 26 labels (packed) and 26 first leaves (+ 1, 0: spread evenly).
    thumbs.length,
    ...Array.from({ length: THUMBS_MOST }, (_, j) => packLabel(thumbs[j] ?? "")),
    ...Array.from({ length: THUMBS_MOST }, (_, j) => {
      const p = full.thumbPages[j];
      return j < thumbs.length && p != null && Number.isFinite(p) ? Math.max(0, Math.round(p)) + 1 : 0;
    }),
    // Metal fittings: clasps, bosses, the metal's colour.
    Math.min(2, Math.max(0, Math.round(full.clasps || 0))),
    full.bosses ? 1 : 0,
    packed(full.metal) + 1,
    // The leaves' stock (the main module's: its rules and its pass).
    full.stock === "vellum" ? 1 : 0,
    // An accordion's strip: its panels (its pages), where they don't fill its last leaf.
    full.binding === "accordion" ? Math.max(0, Math.round(pages)) : 0,
    // How much of its shadow on the wall is taken away (0: all of it cast).
    1 - Math.min(1, Math.max(0, full.wallShadow)),
  ]);
}
