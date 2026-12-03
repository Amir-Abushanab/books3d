/** The physics' feel. Units: a page is 1 wide; seconds; the page weighs 1. */
export interface Params {
  /** Physics steps per second (the clock is fixed, whatever the display's refresh rate). */
  hz: number;
  /** Substeps per step, one constraint pass each. */
  substeps: number;
  gravity: number;
  /** Bending compliance: higher is floppier paper. */
  bend: number;
  /** How firmly the binding holds a leaf's lean out of the spine. */
  root: number;
  /** That lean at rest, in radians from upright. */
  rootLean: number;
  /** Velocity damping per second. */
  damping: number;
  /** Face-on air drag per second: what lets a released page float down. */
  air: number;
  /** Softness of the hand's hold. */
  hold: number;
  /** How fast a released leaf's root swings toward its side, per second. */
  snap: number;
  /** The binding's pull toward a released leaf's side (rad/s²). */
  turn: number;
  /** Angular speed (rad/s) above which a release counts as a flick. */
  flick: number;
  /** Sheet thickness, as a fraction of the page width. */
  thickness: number;
  /** Width of the gutter, where the stack rises out of the spine. */
  gutter: number;
  /** Sliding friction on the stack, 0 to 1. */
  friction: number;
}

/** `Params`' keys in the engine's order (`books3d_sim::Params::to_array`). */
export const PARAM_KEYS = [
  "hz",
  "substeps",
  "gravity",
  "bend",
  "root",
  "rootLean",
  "damping",
  "air",
  "hold",
  "snap",
  "turn",
  "flick",
  "thickness",
  "gutter",
  "friction",
] as const satisfies readonly (keyof Params)[];

export const DEFAULT_PARAMS: Params = {
  hz: 120,
  substeps: 4,
  gravity: 30,
  bend: 0.0001,
  root: 0.02,
  rootLean: 1.2,
  damping: 0.6,
  air: 7,
  hold: 0.0005,
  snap: 5,
  turn: 14,
  flick: 2,
  thickness: 0.004,
  gutter: 0.12,
  friction: 0.3,
};

/** What the book looks like. Colours are CSS hex (sRGB). */
export interface Design {
  /** Turnable leaves, covers included when `boards`. */
  leaves: number;
  /** Leaves on the left at the start (0: closed on its front cover). */
  open: number;
  /** Sheets in the block beyond the turnable leaves (its thickness). */
  body: number;
  /** Whether the first and last leaves are hard covers. */
  boards: boolean;
  /** Page height over page width. */
  aspect: number;
  cover: string;
  paper: string;
  ink: string;
}

export const DEFAULT_DESIGN: Design = { leaves: 10, open: 3, body: 60, boards: true, aspect: 1.45, cover: "#3e4f7c", paper: "#ede7da", ink: "#46423d" };

export function paramsArray(p: Partial<Params>): Float32Array {
  const full = { ...DEFAULT_PARAMS, ...p };
  return Float32Array.from(PARAM_KEYS.map((k) => full[k]));
}

/** A CSS hex colour as linear RGB. */
export function linear(hex: string): [number, number, number] {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  const n = m ? Number.parseInt(m[1], 16) : 0;
  const ch = (v: number) => {
    const c = v / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return [ch((n >> 16) & 255), ch((n >> 8) & 255), ch(n & 255)];
}

/** `Design` in the engine's layout (`books3d_engine::Design::from_slice`). */
export function designArray(d: Partial<Design>): Float32Array {
  const full = { ...DEFAULT_DESIGN, ...d };
  return Float32Array.from([
    full.leaves,
    full.open,
    full.body,
    full.boards ? 1 : 0,
    full.aspect,
    ...linear(full.cover),
    ...linear(full.paper),
    ...linear(full.ink),
  ]);
}
