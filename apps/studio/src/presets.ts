/**
 * Book Studio's presets, in three kinds: the feel (how the paper moves), the cover (its colours and
 * what its case is made of) and the paper (the pages' colours). Picking one sets every knob of its
 * kind; any other knob is left alone.
 */

import { DEFAULT_DESIGN, DEFAULT_PARAMS, PARAM_KEYS, type CoverMaterial, type Design, type Params } from "@books3d/core";

/** What the cover is made of beyond its colours: none of it set, the book's own drawn cover as it is. */
export interface Look {
  /** The whole material (null: the drawn cover's own). */
  material: Partial<CoverMaterial> | null;
  /** The foil's swatch: the drawn cover's own, a metal from the foil colour, or a rainbow (holographic). */
  swatch: "auto" | "metal" | "rainbow";
  /** Varnish over the whole case. */
  varnish: boolean;
}

export const PLAIN_LOOK: Look = { material: null, swatch: "auto", varnish: false };

export type Category = "feel" | "cover" | "paper";

export const CATEGORIES: { id: Category; label: string }[] = [
  { id: "feel", label: "Feel" },
  { id: "cover", label: "Cover" },
  { id: "paper", label: "Paper" },
];

export interface Preset {
  id: string;
  category: Category;
  name: string;
  description: string;
  /** Feel: changes from the default feel. */
  params?: Partial<Params>;
  /** The design fields it sets (feel: thickness and zine; cover: its colours; paper: the paper's). */
  design: Partial<Design>;
  look?: Look;
  /** Only for the book being designed (not on the shelf). */
  bookOnly?: boolean;
}

const CLOTH: Partial<CoverMaterial> = { grain: "cloth", shininess: 9, reflectiveness: 0.3, foilSpecular: 0.55, foilDetail: 2.2, embossBump: 0.14 };

export const PRESETS: Preset[] = [
  // The feel.
  {
    id: "hardcover",
    category: "feel",
    name: "Hardcover",
    description: "The studio's own: a sewn hardback whose pages arc over and land softly.",
    design: { zine: false, thickness: DEFAULT_DESIGN.thickness },
  },
  {
    id: "paperback",
    category: "feel",
    name: "Paperback",
    description: "Thinner, floppier pages that whip over quickly and curl readily under the hand.",
    params: { damping: 0.24, sweepMaxDeg: 216, flop: 0.9, tipFlop: 1.9, curlRad: 7.6, span: 28, hoverFrac: 0.2, halfTurnWidth: 0.6 },
    design: { zine: false, thickness: 2.4 },
  },
  {
    id: "tome",
    category: "feel",
    name: "Heavy tome",
    description: "A thick book of heavy stock: pages swing over slowly, stand stiffer and curl less.",
    params: { damping: 0.42, timeScale: 0.85, sweepMaxDeg: 190, flop: 0.35, tipFlop: 1.1, curlRad: 5.4, span: 36, halfTurnWidth: 0.95, maxReading: 0.12 },
    design: { zine: false, thickness: 5.4 },
  },
  {
    id: "thin",
    category: "feel",
    name: "Thin paper",
    description: "Fine, light leaves that drape, sag past upright and lift at a hover.",
    params: { damping: 0.2, sweepMaxDeg: 216, flop: 1.1, tipFlop: 2, curlRad: 8, span: 22, endReverse: 0.12, hoverFrac: 0.28 },
    design: { zine: false, thickness: 2.8 },
  },
  {
    id: "board",
    category: "feel",
    name: "Board pages",
    description: "Card leaves for small hands: they barely bend, hardly curl and stand up off the spine.",
    params: { damping: 0.3, sweepMaxDeg: 165, flop: 0.1, tipFlop: 0.3, endReverse: 0.02, curlRad: 2.2, span: 40, hoverFrac: 0.06 },
    design: { zine: false, thickness: 4.5 },
  },
  {
    id: "slow",
    category: "feel",
    name: "Slow motion",
    description: "The studio's feel at under a third of the speed, to watch a turn as it happens.",
    params: { timeScale: 0.3 },
    design: { zine: false, thickness: DEFAULT_DESIGN.thickness },
  },
  {
    id: "zine",
    category: "feel",
    name: "Zine",
    description: "A stapled booklet of 16 leaves: paper covers, stiff paper, every leaf live.",
    design: { zine: true, thickness: 0.4 },
    bookOnly: true,
  },

  // The cover.
  {
    id: "drawn",
    category: "cover",
    name: "As drawn",
    description: "The book's own cover in the studio's series, its material and foil as designed.",
    design: { cover: DEFAULT_DESIGN.cover, accent: DEFAULT_DESIGN.accent },
    look: PLAIN_LOOK,
  },
  {
    id: "navy-gold",
    category: "cover",
    name: "Cloth and gold",
    description: "Navy book cloth with its weave showing, the lettering stamped in warm gold.",
    design: { cover: "#23304d", accent: "#c9a352" },
    look: { material: CLOTH, swatch: "metal", varnish: false },
  },
  {
    id: "leather",
    category: "cover",
    name: "Leather and gold",
    description: "Smooth dark leather with a soft sheen, gold foil pressed deep and bright.",
    design: { cover: "#4a2418", accent: "#d6b25e" },
    look: {
      material: {
        grain: "paper",
        grainBump: 0.07,
        shininess: 13,
        reflectiveness: 0.42,
        clothGloss: 0.8,
        clothSheen: 0.3,
        clothWeave: 0.02,
        clothFibre: 0.05,
        clothWrap: 0.22,
        foilSpecular: 0.9,
        foilDetail: 2.6,
        embossBump: 0.18,
      },
      swatch: "metal",
      varnish: false,
    },
  },
  {
    id: "glossy",
    category: "cover",
    name: "Glossy paperback",
    description: "Printed paper laminated all over: a sharp, bright shine, the title in flat ink.",
    design: { cover: "#c8432f", accent: "#f3e6c4" },
    look: {
      material: { grain: "paper", shininess: 22, reflectiveness: 0.55, glossOpacity: 0.1, glossSpecular: 1.2, foilSpecular: -0.3, foilDetail: 0.5 },
      swatch: "metal",
      varnish: true,
    },
  },
  {
    id: "matte",
    category: "cover",
    name: "Matte board",
    description: "Uncoated paper over board, quiet and dull, the title printed in dark ink.",
    design: { cover: "#e5dccb", accent: "#2a2824" },
    look: {
      material: { grain: "board", shininess: 4, reflectiveness: 0.12, grainBump: 0.045, foilSpecular: -0.4, foilDetail: 0.3 },
      swatch: "metal",
      varnish: false,
    },
  },
  {
    id: "holo",
    category: "cover",
    name: "Holographic",
    description: "Silver foil over a rainbow: the lettering runs through the colours as the book turns.",
    design: { cover: "#20232c", accent: "#c8ccd4" },
    look: { material: { ...CLOTH, foilSilver: 0.2, foilDetail: 3.2, foilSpecular: 0.9, foilOffset: 0.6 }, swatch: "rainbow", varnish: false },
  },
  {
    id: "silver",
    category: "cover",
    name: "Silver on black",
    description: "Black cloth and cool silver foil that glints white and takes colour at an angle.",
    design: { cover: "#17171b", accent: "#c9ced6" },
    look: { material: { ...CLOTH, foilSilver: 0.85, foilDetail: 2.2, foilSpecular: 0.7 }, swatch: "metal", varnish: false },
  },
  {
    id: "blind",
    category: "cover",
    name: "Blind-pressed linen",
    description: "Undyed linen with an open weave, the title pressed in with no foil at all.",
    design: { cover: "#cdbf9f", accent: "#cdbf9f" },
    look: {
      material: { grain: "cloth", clothWeave: 0.45, clothFibre: 0.1, foilOpacity: 0, foilSpecular: -0.2, embossBump: 0.22 },
      swatch: "metal",
      varnish: false,
    },
  },
  {
    id: "glitter",
    category: "cover",
    name: "Glitter",
    description: "Deep violet cloth shot with flakes that flash as it moves, under pale silver foil.",
    design: { cover: "#2b2346", accent: "#d9c9ff" },
    look: { material: { ...CLOTH, glitter: 0.55, foilSilver: 0.5, foilSpecular: 0.8 }, swatch: "metal", varnish: false },
  },

  // The paper.
  {
    id: "white",
    category: "paper",
    name: "White",
    description: "Bright white pages and endpapers, near-black ink.",
    design: { paper: DEFAULT_DESIGN.paper, ink: DEFAULT_DESIGN.ink, endpaper: DEFAULT_DESIGN.endpaper },
    bookOnly: true,
  },
  {
    id: "cream",
    category: "paper",
    name: "Cream",
    description: "Warm off-white book paper, softer on the eye, with buff endpapers.",
    design: { paper: "#f6efdc", ink: "#2b2620", endpaper: "#efe3c2" },
    bookOnly: true,
  },
  {
    id: "aged",
    category: "paper",
    name: "Aged",
    description: "Yellowed pages from an old shelf, brown-black ink, ochre endpapers.",
    design: { paper: "#ead9b0", ink: "#3a2e22", endpaper: "#d9c08a" },
    bookOnly: true,
  },
  {
    id: "recycled",
    category: "paper",
    name: "Recycled grey",
    description: "Cool grey stock with a little texture to it, graphite ink.",
    design: { paper: "#e6e4de", ink: "#2f3033", endpaper: "#c9c6bd" },
    bookOnly: true,
  },
  {
    id: "night",
    category: "paper",
    name: "Night",
    description: "Charcoal pages with pale ink, for reading in the dark theme.",
    design: { paper: "#2a2a2e", ink: "#e6e1d6", endpaper: "#1f1f23" },
    bookOnly: true,
  },
];

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Whether the knobs are as preset `p` sets them. */
export function matches(p: Preset, params: Params, design: Design, look: Look): boolean {
  if (p.category === "feel") {
    const want = { ...DEFAULT_PARAMS, ...p.params };
    if (PARAM_KEYS.some((k) => Math.abs(params[k] - want[k]) > 1e-6)) return false;
  }
  if (p.look && !same(look, p.look)) return false;
  return (Object.keys(p.design) as (keyof Design)[]).every((k) => design[k] === p.design[k]);
}
