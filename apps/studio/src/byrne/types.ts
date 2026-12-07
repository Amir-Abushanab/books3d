/**
 * Byrne's Euclid as data: each page of the 1847 printing as it is set, its diagrams as geometry and
 * its text with the coloured shapes inline. Our own transcription of the public-domain book, read off
 * scans of the 1847 printing; every diagram and symbol is drawn from this data (`render.ts`).
 *
 * A plate's points are in units of a hundredth of the text block's width (the measure), x to the
 * right from the text block's left edge and y down, so a plate 40 wide is drawn 40% of the measure
 * across, where the printed page has it: many of Byrne's plates run out into the margin (x below 0
 * or past 100), and only their part within the measure shares it with the text beside them.
 *
 * Text is the book's words as printed (the long s, ſ, where it prints one), with:
 * - `{AB}`: a lone line, drawn level as a short bar in its colour (and dash), as Byrne sets lines;
 * - `{AB+BC}`: lines joined end to end in one bar (a sum of lines);
 * - `{ang1}`, `{c1 AB}`, `{AB BC CA ang1}`: any other element, or several, drawn as a small copy of
 *   that part of the plate, in its orientation (an angle alone is its coloured sector; a triangle is
 *   its three sides);
 * - `{~AB}`: a lone line drawn as it lies in the plate, not level;
 * - `@h` at the end of a token (`{c1 AB@2.4}`) sets its height in ems (otherwise: bars 0.25, angles
 *   1, other shapes 1.3);
 * - `{=rt}` Byrne's sign for a right angle, `{=2rt}` for two right angles (a half circle on its
 *   diameter with the upright radius), `{=pt}` for a point (a small black dot ringed);
 * - `_italic_`;
 * - signs as Unicode: ∴ (therefore) ∵ (because) = ≠ ⊏ (greater) ⊐ (less) + − ⊥ ∥ ×.
 */

/** Byrne's four colours: red, yellow, blue and black. */
export type Ink = "r" | "y" | "b" | "k";

/** 1: dotted, 2: dashed. */
export type Dash = 1 | 2;

export type El =
  /** A straight line between two points. */
  | { id: string; line: [string, string]; c: Ink; dash?: Dash; w?: number }
  /** A circle: its centre and a point on it. */
  | { id: string; circle: [string, string]; c: Ink; dash?: Dash; w?: number }
  /** An arc about a centre from one point round to another, clockwise on the page (y down), its radius the first point's. */
  | { id: string; arc: [string, string, string]; c: Ink; dash?: Dash; w?: number }
  /** An angle: the filled sector at the middle point between the rays to the other two (the side under 180°), `r` its radius (default 4). */
  | { id: string; angle: [string, string, string]; c: Ink; r?: number }
  /** A filled shape through these points (a coloured square or triangle). */
  | { id: string; fill: string[]; c: Ink }
  /** A point drawn as a dot (radius `r`, default 0.8). */
  | { id: string; dot: string; c: Ink; r?: number };

/** Any element may be left out of the plate itself, drawn only inline: `{ ..., hide: true }`. */
export type Hidden = { hide?: true };

export interface Plate {
  pts: Record<string, [number, number]>;
  /**
   * Drawn in order (fills and angles first, then lines over them, as the plates are printed); one
   * with `hide: true` is drawn only where the text names it.
   */
  els: (El & Hidden)[];
}

export type Block =
  /** Display lines, centred: "BOOK I.", "PROPOSITION I. PROBLEM.". `big`: the first larger. */
  | { k: "title"; lines: string[] }
  /** A centred heading: "DEFINITIONS.", a definition's numeral "IV.". */
  | { k: "h"; text: string }
  /** The enunciation: italic, its first letter the large ornamented initial. */
  | { k: "enun"; text: string }
  /** A paragraph (justified unless said); `indent` in ems; `gap` space above it in lines. */
  | { k: "p"; text: string; align?: "left" | "centre" | "right" | "justify"; indent?: number; gap?: number }
  /**
   * A plate, floated left or right of what follows (as CSS floats) or set on its own line centred.
   * `dy`: moved down by this many lines. `clear`: the next block starts below it.
   */
  | { k: "fig"; plate: string; at: "left" | "right" | "centre"; dy?: number; clear?: boolean }
  /** Q. E. D., to the right. */
  | { k: "qed" }
  /** Clears the floats. */
  | { k: "clear" };

export interface Page {
  /** The running head as printed ("BOOK I. PROP. II. PROB."), or none. */
  head?: string;
  /** The folio as printed ("2", "xx"); the first page of a section prints its signature or nothing. */
  folio?: string;
  /** Where the folio prints: in the head line at the outer edge (the default) or centred at the foot. */
  folioAt?: "head" | "foot";
  plates: Record<string, Plate>;
  body: Block[];
}
