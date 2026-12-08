/**
 * Book Studio's presets, a set for each section of the panel: whole books (a feel, a cover and a
 * paper together), the feel and its motion and curl, the cover and its material, and the paper.
 * Picking one sets the knobs it names; the rest are left alone. A preset shows as picked while the
 * knobs are as it sets them, and as modified once one of them is turned after.
 */

import { coverMaterial, DEFAULT_ASPECT, DEFAULT_DESIGN, DEFAULT_PARAMS, PARAM_KEYS, type CoverMaterial, type Design, type Params } from "@books3d/core";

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

/** The panel's preset sets, by the section they sit at the top of. */
export type Group = "book" | "shape" | "details" | "feel" | "motion" | "curl" | "cover" | "material" | "paper";

export interface Preset {
  id: string;
  group: Group;
  name: string;
  description: string;
  /** The feel knobs it sets; with `allParams`, every other one goes back to its default. */
  params?: Partial<Params>;
  allParams?: boolean;
  /** The design fields it sets. */
  design?: Partial<Design>;
  /** The cover's whole look (material, swatch and varnish). */
  look?: Look;
  /** The material and varnish only (the colours and swatch stay). */
  material?: { material: Partial<CoverMaterial>; varnish: boolean };
  /** A whole book: the presets of other sets it picks, by id. */
  parts?: string[];
  /** Only for the book being designed (not on the shelf). */
  bookOnly?: boolean;
}

const CLOTH: Partial<CoverMaterial> = { grain: "cloth", shininess: 9, reflectiveness: 0.3, foilSpecular: 0.55, foilDetail: 2.2, embossBump: 0.14 };
const LEATHER: Partial<CoverMaterial> = {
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
};
const LAMINATE: Partial<CoverMaterial> = {
  grain: "paper",
  shininess: 22,
  reflectiveness: 0.55,
  glossOpacity: 0.1,
  glossSpecular: 1.2,
  foilSpecular: -0.3,
  foilDetail: 0.5,
};
const MATTE_BOARD: Partial<CoverMaterial> = { grain: "board", shininess: 4, reflectiveness: 0.12, grainBump: 0.045, foilSpecular: -0.4, foilDetail: 0.3 };
const D = DEFAULT_PARAMS;

/** Ribbons spread over nearby openings: the first at the open page, the others a few openings on. */
export const RIBBON_SPREAD: readonly (number | null)[] = [null, 7, 15];

export const PRESETS: Preset[] = [
  // Whole books.
  {
    id: "book-studio",
    group: "book",
    name: "Studio",
    description: "The studio's own book: its drawn cover, white paper, the hardback feel.",
    parts: ["hardcover", "drawn", "white", "shape-octavo", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-library",
    group: "book",
    name: "Library hardback",
    description: "Navy cloth and gold over cream pages, turning like a sewn hardback.",
    parts: ["hardcover", "navy-gold", "cream", "shape-octavo", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-pocket",
    group: "book",
    name: "Pocket paperback",
    description: "A glossy printed cover over grey stock, floppy pages that whip over.",
    parts: ["paperback", "glossy", "recycled", "shape-octavo", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-antique",
    group: "book",
    name: "Antique tome",
    description: "A thick leather book of yellowed pages that swing over slowly.",
    parts: ["tome", "leather", "aged", "shape-octavo", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-night",
    group: "book",
    name: "Night edition",
    description: "Black cloth and silver foil, charcoal pages with pale ink.",
    parts: ["hardcover", "silver", "night", "shape-octavo", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-zine",
    group: "book",
    name: "Art zine",
    description: "A stapled booklet in a dull printed cover, on white paper.",
    parts: ["zine", "matte", "white", "shape-octavo", "details-plain"],
    bookOnly: true,
  },

  {
    id: "book-novel",
    group: "book",
    name: "Paperback novel",
    description: "A paperback in a matte printed cover over cream pages, the cover turning as a stiff leaf.",
    parts: ["paperback", "matte", "cream", "shape-octavo", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-gift",
    group: "book",
    name: "Gift hardback",
    description: "Navy cloth and gold over cream pages, with gilt edges, a ribbon and headbands.",
    parts: ["hardcover", "navy-gold", "cream", "shape-octavo", "details-gift"],
    bookOnly: true,
  },
  {
    id: "book-pad",
    group: "book",
    name: "Top-bound pad",
    description: "A wire-bound landscape pad, bound along its top so its pages flip upward, in a matte board cover.",
    parts: ["spiral", "matte", "white", "shape-pad", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-board",
    group: "book",
    name: "Board book",
    description: "A square board book of thick card leaves in a glossy printed cover, for small hands.",
    parts: ["board", "glossy", "white", "shape-square", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-stab",
    group: "book",
    name: "Thread-bound book",
    description: "A thread-bound book of thin, floppy leaves folded at the fore-edge, sewn through four holes in soft indigo paper covers.",
    parts: ["stab", "indigo", "rice", "shape-thread", "details-stab"],
    bookOnly: true,
  },
  {
    id: "book-accordion",
    group: "book",
    name: "Accordion book",
    description: "A screenfold: one long strip of heavy paper folded back and forth between leather boards, a tall, narrow page, no spine.",
    parts: ["accordion", "leather", "cream", "shape-tall", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-pocket-leather",
    group: "book",
    name: "Pocket leather edition",
    description: "Limp leather with yapp edges and rounded corners, gilt edges and two ribbons, over India paper that shows its other side through.",
    parts: ["limp", "leather", "india", "shape-octavo", "details-yapp"],
    bookOnly: true,
  },
  {
    id: "book-dictionary",
    group: "book",
    name: "Desk dictionary",
    description: "A thick cloth-bound dictionary on India paper, with a thumb index down its fore-edge, A to Z.",
    parts: ["tome", "navy-gold", "india", "shape-quarto", "details-dictionary"],
    bookOnly: true,
  },
  {
    id: "book-clasped",
    group: "book",
    name: "Clasped tome",
    description: "A heavy leather book with brass corners, bosses and two clasps that open before it does, on yellowed pages.",
    parts: ["tome", "leather", "aged", "shape-octavo", "details-brass"],
    bookOnly: true,
  },
  {
    id: "book-manuscript",
    group: "book",
    name: "Vellum manuscript",
    description: "A manuscript on vellum, its stiff cockled leaves springing back, in a leather binding with brass clasps and bosses.",
    parts: ["vellum-leaves", "leather", "vellum", "shape-octavo", "details-brass"],
    bookOnly: true,
  },
  {
    id: "book-scroll",
    group: "book",
    name: "Scroll",
    description: "A scroll of cream paper on dark wooden rollers with turned handles, read by rolling it from one roller onto the other.",
    parts: ["scroll", "walnut", "cream", "shape-tall", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-jacketed",
    group: "book",
    name: "Jacketed hardcover",
    description: "A new hardback in a glossy printed dust jacket over its cloth, on cream paper.",
    parts: ["hardcover", "glossy", "cream", "shape-octavo", "details-jacket"],
    bookOnly: true,
  },
  {
    id: "book-spiral",
    group: "book",
    name: "Spiral notebook",
    description: "A wire-bound notebook in a matte board cover over white pages, a broad quarto page.",
    parts: ["spiral", "matte", "white", "shape-quarto", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-landscape",
    group: "book",
    name: "Landscape art book",
    description: "A wide hardback for pictures: half as wide again as it is tall, in leather and gold on white paper.",
    parts: ["hardcover", "leather", "white", "shape-landscape", "details-plain"],
    bookOnly: true,
  },
  {
    id: "book-square",
    group: "book",
    name: "Square picture book",
    description: "A square hardback with a glossy printed cover, on white paper.",
    parts: ["hardcover", "glossy", "white", "shape-square", "details-plain"],
    bookOnly: true,
  },

  // The details: edges, ribbon, headbands and spine.
  {
    id: "details-plain",
    group: "details",
    name: "Plain",
    description: "Plain paper edges, no ribbon or headbands, a rounded spine.",
    design: {
      edges: "plain",
      ribbon: null,
      ribbonPages: [],
      headbands: null,
      spine: "round",
      jacket: false,
      yapp: false,
      corners: "square",
      thumbIndex: false,
      clasps: 0,
      bosses: false,
    },
  },
  {
    id: "details-gift",
    group: "details",
    name: "Gift edition",
    description: "Gilt edges, a red silk ribbon and red and gold headbands on a rounded spine.",
    design: {
      edges: "gilt",
      edgeColor: "#c9a24a",
      ribbon: "#8a1c2b",
      ribbonPages: [],
      headbands: "#8a1c2b",
      spine: "round",
      jacket: false,
      yapp: false,
      corners: "square",
      thumbIndex: false,
      clasps: 0,
      bosses: false,
    },
  },
  {
    id: "details-jacket",
    group: "details",
    name: "Dust jacket",
    description: "A printed paper jacket over the cloth case, its flaps folded inside, with headbands.",
    design: {
      edges: "plain",
      ribbon: null,
      ribbonPages: [],
      headbands: "#e8dcc0",
      spine: "round",
      jacket: true,
      yapp: false,
      corners: "square",
      thumbIndex: false,
      clasps: 0,
      bosses: false,
    },
  },
  {
    id: "details-sprayed",
    group: "details",
    name: "Sprayed edges",
    description: "Edges sprayed deep blue, with a ribbon to match, on a flat spine.",
    design: {
      edges: "sprayed",
      edgeColor: "#2f4f7a",
      ribbon: "#2f4f7a",
      ribbonPages: [],
      headbands: null,
      spine: "flat",
      jacket: false,
      yapp: false,
      corners: "square",
      thumbIndex: false,
      clasps: 0,
      bosses: false,
    },
  },
  {
    id: "details-deckled",
    group: "details",
    name: "Deckled",
    description: "Rough-cut, uneven edges, as a hand-made book's, with plain headbands.",
    design: {
      edges: "deckled",
      ribbon: null,
      ribbonPages: [],
      headbands: "#e8dcc0",
      spine: "round",
      jacket: false,
      yapp: false,
      corners: "square",
      thumbIndex: false,
      clasps: 0,
      bosses: false,
    },
  },

  {
    id: "details-lectern",
    group: "details",
    name: "Three ribbons",
    description: "Gilt edges and three silk ribbons, red, gold and blue, each left at its own place a few openings apart, with red headbands.",
    design: {
      edges: "gilt",
      edgeColor: "#c9a24a",
      ribbon: ["#8a1c2b", "#c9a24a", "#1f3a5f"],
      ribbonPages: RIBBON_SPREAD,
      headbands: "#8a1c2b",
      spine: "round",
      jacket: false,
      yapp: false,
      corners: "square",
      thumbIndex: false,
      clasps: 0,
      bosses: false,
    },
  },

  {
    id: "details-yapp",
    group: "details",
    name: "Yapp edges",
    description: "Limp covers' leather overhanging the block and folded round it, rounded corners, gilt edges, two ribbons and headbands.",
    design: {
      edges: "gilt",
      edgeColor: "#c9a24a",
      ribbon: ["#8a1c2b", "#c9a24a"],
      ribbonPages: [],
      headbands: "#8a1c2b",
      spine: "round",
      jacket: false,
      yapp: true,
      corners: "round",
      thumbIndex: false,
      clasps: 0,
      bosses: false,
    },
  },

  {
    id: "details-dictionary",
    group: "details",
    name: "Thumb index",
    description: "A dictionary's thumb index: half-moon notches down the fore-edge, A to Z, each opening on its letter's tab; sprayed edges and a ribbon.",
    design: {
      edges: "sprayed",
      edgeColor: "#7a1f2a",
      ribbon: "#7a1f2a",
      ribbonPages: [],
      headbands: "#e8dcc0",
      spine: "round",
      jacket: false,
      yapp: false,
      corners: "square",
      thumbIndex: true,
      clasps: 0,
      bosses: false,
    },
  },

  {
    id: "details-brass",
    group: "details",
    name: "Brass fittings",
    description:
      "Two brass clasps over the fore-edge, which swing back before the boards open, brass corners and bosses on both boards, gilt edges and headbands.",
    design: {
      edges: "gilt",
      edgeColor: "#c9a24a",
      ribbon: "#6b1f24",
      ribbonPages: [],
      headbands: "#6b1f24",
      spine: "round",
      jacket: false,
      yapp: false,
      corners: "square",
      thumbIndex: false,
      clasps: 2,
      bosses: true,
      metal: "#b88a45",
    },
  },

  {
    id: "details-stab",
    group: "details",
    name: "Thread-bound",
    description: "Plain edges, no ribbon, and silk thread in place of headbands: a thread-bound book's sewing.",
    design: {
      edges: "plain",
      ribbon: null,
      ribbonPages: [],
      headbands: "#ebe5d5",
      spine: "flat",
      jacket: false,
      yapp: false,
      corners: "square",
      thumbIndex: false,
      clasps: 0,
      bosses: false,
    },
  },

  // The page's shape.
  {
    id: "shape-pad",
    group: "shape",
    name: "Top-bound pad",
    description: "A landscape page bound along its top, as a notepad or a calendar: it flips upward.",
    design: { aspect: 1.4, bound: "top" },
  },
  {
    id: "shape-octavo",
    group: "shape",
    name: "Octavo",
    description: "The usual novel's page, about two wide to three tall.",
    design: { aspect: DEFAULT_ASPECT, bound: "side" },
  },
  {
    id: "shape-thread",
    group: "shape",
    name: "Thread-bound",
    description: "A thread-bound book's page, about five wide to eight tall.",
    design: { aspect: 0.63, bound: "side" },
  },
  {
    id: "shape-quarto",
    group: "shape",
    name: "Quarto",
    description: "A broader portrait page, about four wide to five tall, as a cookbook or a catalogue.",
    design: { aspect: 0.8, bound: "side" },
  },
  {
    id: "shape-square",
    group: "shape",
    name: "Square",
    description: "As wide as it is tall, as many picture books are.",
    design: { aspect: 1, bound: "side" },
  },
  {
    id: "shape-landscape",
    group: "shape",
    name: "Landscape",
    description: "Wider than tall, for pictures and scores: seven wide to five tall.",
    design: { aspect: 1.4, bound: "side" },
  },
  {
    id: "shape-tall",
    group: "shape",
    name: "Tall and narrow",
    description: "A slim page under half as wide as it is tall, as poetry and travel guides are set.",
    design: { aspect: 0.48, bound: "side" },
  },

  // The feel: every feel knob, and the book's thickness.
  {
    id: "hardcover",
    group: "feel",
    name: "Hardcover",
    description: "The studio's own: a sewn hardback whose pages arc over and land softly.",
    allParams: true,
    design: { binding: "case", covers: "paper", thickness: DEFAULT_DESIGN.thickness },
  },
  {
    id: "paperback",
    group: "feel",
    name: "Paperback",
    description: "A soft cover glued to the block over thinner, floppier pages that whip over quickly and curl readily under the hand.",
    allParams: true,
    params: { damping: 0.24, sweepMaxDeg: 216, flop: 0.9, tipFlop: 1.9, curlRad: 7.6, span: 28, hoverFrac: 0.2, halfTurnWidth: 0.6 },
    design: { binding: "paperback", thickness: 2.4 },
  },
  {
    id: "tome",
    group: "feel",
    name: "Heavy tome",
    description: "A thick book of heavy stock: pages swing over slowly, stand stiffer and curl less.",
    allParams: true,
    params: { damping: 0.42, timeScale: 0.85, sweepMaxDeg: 190, flop: 0.35, tipFlop: 1.1, curlRad: 5.4, span: 36, halfTurnWidth: 0.95, maxReading: 0.12 },
    design: { binding: "case", covers: "paper", thickness: 5.4 },
  },
  {
    id: "thin",
    group: "feel",
    name: "Thin paper",
    description: "Fine, light leaves that drape, sag past upright and lift at a hover.",
    allParams: true,
    params: { damping: 0.2, sweepMaxDeg: 216, flop: 1.1, tipFlop: 2, curlRad: 8, span: 22, endReverse: 0.12, hoverFrac: 0.28 },
    design: { binding: "case", covers: "paper", thickness: 2.8 },
  },
  {
    id: "limp",
    group: "feel",
    name: "Limp leather",
    description: "Soft leather covers instead of boards, flexing as the book swings in the hand and drooping open, over thin pages that drape.",
    allParams: true,
    params: { damping: 0.22, sweepMaxDeg: 216, flop: 1, tipFlop: 2, curlRad: 7.8, span: 24, endReverse: 0.11, hoverFrac: 0.24 },
    design: { binding: "case", covers: "limp", thickness: 2.6 },
  },
  {
    id: "vellum-leaves",
    group: "feel",
    name: "Vellum leaves",
    description: "Stiff skin leaves that go over flatter, lift little under the hand and spring back into place, a little quicker than paper.",
    allParams: true,
    params: {
      damping: 0.24,
      sweepMaxDeg: 175,
      flop: 0.3,
      tipFlop: 0.8,
      curlRad: 4.6,
      curlPower: 1.2,
      span: 34,
      endReverse: 0.05,
      hoverFrac: 0.08,
      timeScale: 1.1,
    },
    design: { binding: "case", covers: "paper", thickness: 4 },
  },
  {
    id: "board",
    group: "feel",
    name: "Board pages",
    description: "A board book: ten leaves of thick card for small hands, turning flat about the spine, their edges showing.",
    allParams: true,
    params: { damping: 0.3, sweepMaxDeg: 165, flop: 0.1, tipFlop: 0.3, endReverse: 0.02, curlRad: 2.2, span: 40, hoverFrac: 0.06 },
    design: { binding: "board", thickness: 4.2, leaves: 10 },
  },
  {
    id: "spiral",
    group: "feel",
    name: "Spiral",
    description: "Wire-bound: leaves that turn flat round the coil and fold back behind the book, under board covers.",
    allParams: true,
    params: { damping: 0.28, curlRad: 5.2, span: 34, hoverFrac: 0.1 },
    design: { binding: "spiral", covers: "board", thickness: 1.4 },
  },
  {
    id: "stab",
    group: "feel",
    name: "Thread-bound",
    description: "Sewn through four holes by the spine, soft paper covers over thin leaves that drape, sag past upright and lift at a hover.",
    allParams: true,
    params: { damping: 0.2, sweepMaxDeg: 220, flop: 1.25, tipFlop: 2.2, curlRad: 8.6, span: 20, endReverse: 0.12, hoverFrac: 0.3 },
    design: { binding: "stab", thickness: 1.6 },
  },
  {
    id: "accordion",
    group: "feel",
    name: "Accordion",
    description:
      "One strip folded back and forth between two boards: each turn unfolds it and a leaf of heavy paper goes over flat about the fold, curling a little under the hand.",
    allParams: true,
    params: { damping: 0.3, sweepMaxDeg: 180, flop: 0.2, tipFlop: 0.5, endReverse: 0.03, curlRad: 3.5, span: 36, hoverFrac: 0.1 },
    design: { binding: "accordion", thickness: 2 },
  },
  {
    id: "scroll",
    group: "feel",
    name: "Scroll",
    description: "One long sheet rolled on two wooden rollers, read by rolling it along: a drag or a key rolls the sheet on by a spread, unhurried.",
    allParams: true,
    params: { damping: 0.4, timeScale: 0.85 },
    design: { binding: "scroll", thickness: 2 },
  },
  {
    id: "zine",
    group: "feel",
    name: "Zine",
    description: "A stapled booklet of 16 leaves: paper covers, stiff paper, every leaf live.",
    allParams: true,
    design: { binding: "zine", thickness: 0.4 },
    bookOnly: true,
  },

  // Motion: how fast pages go over.
  {
    id: "motion-natural",
    group: "motion",
    name: "Natural",
    description: "The studio's pace: a swing that slows as it lands.",
    params: { damping: D.damping, timeScale: D.timeScale, tipFold: D.tipFold },
  },
  {
    id: "motion-brisk",
    group: "motion",
    name: "Brisk",
    description: "Pages whip across and land quickly.",
    params: { damping: 0.2, timeScale: 1.25, tipFold: D.tipFold },
  },
  {
    id: "motion-languid",
    group: "motion",
    name: "Languid",
    description: "Slow, heavy swings, the pages close together in the air.",
    params: { damping: 0.45, timeScale: 0.8, tipFold: 0.4 },
  },
  {
    id: "motion-slow",
    group: "motion",
    name: "Slow motion",
    description: "Everything at under a third of the speed, to watch a turn.",
    params: { damping: D.damping, timeScale: 0.3, tipFold: D.tipFold },
  },

  // Curl: the roll of a page in the hand.
  {
    id: "curl-natural",
    group: "curl",
    name: "Natural",
    description: "The studio's roll: deep at the edge, a little lift at a hover.",
    params: { curlRad: D.curlRad, curlPower: D.curlPower, span: D.span, foldTiltDeg: D.foldTiltDeg, hoverFrac: D.hoverFrac },
  },
  {
    id: "curl-crisp",
    group: "curl",
    name: "Crisp fold",
    description: "A sharp crease where you hold the page.",
    params: { curlRad: D.curlRad, curlPower: 0.4, span: 18, foldTiltDeg: D.foldTiltDeg, hoverFrac: D.hoverFrac },
  },
  {
    id: "curl-soft",
    group: "curl",
    name: "Soft roll",
    description: "A wide, gentle roll that reaches far into the page.",
    params: { curlRad: 6, curlPower: 1.6, span: 38, foldTiltDeg: 20, hoverFrac: 0.2 },
  },
  {
    id: "curl-stiff",
    group: "curl",
    name: "Barely",
    description: "Pages hardly roll in the hand, like card.",
    params: { curlRad: 1, curlPower: D.curlPower, span: 40, foldTiltDeg: 10, hoverFrac: 0.02 },
  },

  // The cover: its colours and whole look.
  {
    id: "drawn",
    group: "cover",
    name: "As drawn",
    description: "The book's own cover in the studio's series, its material and foil as designed.",
    design: { cover: DEFAULT_DESIGN.cover, accent: DEFAULT_DESIGN.accent },
    look: PLAIN_LOOK,
  },
  {
    id: "navy-gold",
    group: "cover",
    name: "Cloth and gold",
    description: "Navy book cloth with its weave showing, the lettering stamped in warm gold.",
    design: { cover: "#23304d", accent: "#c9a352" },
    look: { material: CLOTH, swatch: "metal", varnish: false },
  },
  {
    id: "leather",
    group: "cover",
    name: "Leather and gold",
    description: "Smooth dark leather with a soft sheen, gold foil pressed deep and bright.",
    design: { cover: "#4a2418", accent: "#d6b25e" },
    look: { material: LEATHER, swatch: "metal", varnish: false },
  },
  {
    id: "glossy",
    group: "cover",
    name: "Glossy paperback",
    description: "Printed paper laminated all over: a sharp, bright shine, the title in flat ink.",
    design: { cover: "#c8432f", accent: "#f3e6c4" },
    look: { material: LAMINATE, swatch: "metal", varnish: true },
  },
  {
    id: "matte",
    group: "cover",
    name: "Matte board",
    description: "Uncoated paper over board, quiet and dull, the title printed in dark ink.",
    design: { cover: "#e5dccb", accent: "#2a2824" },
    look: { material: MATTE_BOARD, swatch: "metal", varnish: false },
  },
  {
    id: "holo",
    group: "cover",
    name: "Holographic",
    description: "Silver foil over a rainbow: the lettering runs through the colours as the book turns.",
    design: { cover: "#20232c", accent: "#c8ccd4" },
    look: { material: { ...CLOTH, foilSilver: 0.2, foilDetail: 3.2, foilSpecular: 0.9, foilOffset: 0.6 }, swatch: "rainbow", varnish: false },
  },
  {
    id: "silver",
    group: "cover",
    name: "Silver on black",
    description: "Black cloth and cool silver foil that glints white and takes colour at an angle.",
    design: { cover: "#17171b", accent: "#c9ced6" },
    look: { material: { ...CLOTH, foilSilver: 0.85, foilDetail: 2.2, foilSpecular: 0.7 }, swatch: "metal", varnish: false },
  },
  {
    id: "blind",
    group: "cover",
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
    group: "cover",
    name: "Glitter",
    description: "Deep violet cloth shot with flakes that flash as it moves, under pale silver foil.",
    design: { cover: "#2b2346", accent: "#d9c9ff" },
    look: { material: { ...CLOTH, glitter: 0.55, foilSilver: 0.5, foilSpecular: 0.8 }, swatch: "metal", varnish: false },
  },

  {
    id: "walnut",
    group: "cover",
    name: "Walnut",
    description: "Dark oiled walnut: a scroll's rollers and handles (a book's boards take it as brown cloth).",
    design: { cover: "#4a3020", accent: "#d6b25e" },
    look: { material: { ...LEATHER, grain: "board" }, swatch: "metal", varnish: false },
  },

  {
    id: "indigo",
    group: "cover",
    name: "Indigo paper",
    description: "Soft paper dyed indigo, a thread-bound book's cover: dull, with a fine grain and no shine.",
    design: { cover: "#26324f", accent: "#efe6cf" },
    look: {
      material: { grain: "paper", grainBump: 0.03, shininess: 3, reflectiveness: 0.08, foilSpecular: -0.5, foilDetail: 0.3 },
      swatch: "metal",
      varnish: false,
    },
  },

  // Material: what the case is made of, whatever its colours.
  {
    id: "mat-matte-cloth",
    group: "material",
    name: "Matte cloth",
    description: "Plain woven cloth, dull and soft, the foil quiet on it.",
    material: { material: { grain: "cloth", shininess: 5, reflectiveness: 0.18, clothGloss: 0.2, clothSheen: 0.35, foilSpecular: 0.3 }, varnish: false },
  },
  {
    id: "mat-buckram",
    group: "material",
    name: "Buckram",
    description: "Stiff, coarse library cloth with a strong weave and deep pressing.",
    material: {
      material: {
        grain: "cloth",
        grainBump: 0.07,
        shininess: 7,
        reflectiveness: 0.25,
        clothWeave: 0.5,
        clothFibre: 0.12,
        clothSheen: 0.25,
        clothSheenRoughness: 0.8,
        embossBump: 0.16,
      },
      varnish: false,
    },
  },
  {
    id: "mat-leather",
    group: "material",
    name: "Leather",
    description: "Smooth hide with a soft sheen and a fine grain.",
    material: { material: LEATHER, varnish: false },
  },
  {
    id: "mat-laminate",
    group: "material",
    name: "Gloss laminate",
    description: "Printed paper sealed in a shiny film: a sharp, bright highlight all over.",
    material: { material: LAMINATE, varnish: true },
  },
  {
    id: "mat-soft-touch",
    group: "material",
    name: "Soft-touch",
    description: "A velvety matte film: no shine, a soft glow at the edges, foil that stands out.",
    material: {
      material: {
        grain: "paper",
        grainBump: 0.01,
        shininess: 4,
        reflectiveness: 0.1,
        clothSheen: 0.45,
        clothSheenRoughness: 0.9,
        clothWrap: 0.4,
        foilSpecular: 0.9,
      },
      varnish: false,
    },
  },
  {
    id: "mat-foil",
    group: "material",
    name: "Foil-heavy",
    description: "Very bright foil pressed deep, its colour flashing as the board turns.",
    material: { material: { ...CLOTH, foilSpecular: 1.4, foilDetail: 4.5, embossBump: 0.2 }, varnish: false },
  },
  {
    id: "mat-board",
    group: "material",
    name: "Matte board",
    description: "Uncoated paper over board, quiet and dull.",
    material: { material: MATTE_BOARD, varnish: false },
  },

  // The paper.
  {
    id: "white",
    group: "paper",
    name: "White",
    description: "Bright white pages and endpapers, near-black ink.",
    design: { paper: DEFAULT_DESIGN.paper, ink: DEFAULT_DESIGN.ink, endpaper: DEFAULT_DESIGN.endpaper, showThrough: 0, stock: "paper" },
    bookOnly: true,
  },
  {
    id: "cream",
    group: "paper",
    name: "Cream",
    description: "Warm off-white book paper, softer on the eye, with buff endpapers.",
    design: { paper: "#f6efdc", ink: "#2b2620", endpaper: "#efe3c2", showThrough: 0, stock: "paper" },
    bookOnly: true,
  },
  {
    id: "aged",
    group: "paper",
    name: "Aged",
    description: "Yellowed pages from an old shelf, brown-black ink, ochre endpapers.",
    design: { paper: "#ead9b0", ink: "#3a2e22", endpaper: "#d9c08a", showThrough: 0, stock: "paper" },
    bookOnly: true,
  },
  {
    id: "recycled",
    group: "paper",
    name: "Recycled grey",
    description: "Cool grey stock with a little texture to it, graphite ink.",
    design: { paper: "#e6e4de", ink: "#2f3033", endpaper: "#c9c6bd", showThrough: 0, stock: "paper" },
    bookOnly: true,
  },
  {
    id: "rice",
    group: "paper",
    name: "Bamboo paper",
    description: "Thin, warm bamboo paper as East Asian books are printed on, soft black ink.",
    design: { paper: "#f1e7cf", ink: "#1f1c19", endpaper: "#eadfc4", showThrough: 0, stock: "paper" },
    bookOnly: true,
  },
  {
    id: "india",
    group: "paper",
    name: "India paper",
    description: "Thin, opaque-white paper as a Bible or a dictionary is printed on: each page's other side shows faintly through it.",
    design: { paper: "#f7f3e8", ink: "#1f1d1a", endpaper: "#efe6cf", showThrough: 0.7, stock: "paper" },
    bookOnly: true,
  },
  {
    id: "vellum",
    group: "paper",
    name: "Vellum",
    description: "Prepared calfskin as manuscripts are written on: warm, a little translucent, cockled, stiffer than paper, with brown-black ink.",
    design: { paper: "#f4ead2", ink: "#2b1d12", endpaper: "#eadbb8", showThrough: 0.35, stock: "vellum" },
    bookOnly: true,
  },
  {
    id: "night",
    group: "paper",
    name: "Night",
    description: "Charcoal pages with pale ink, for reading in the dark theme.",
    design: { paper: "#2a2a2e", ink: "#e6e1d6", endpaper: "#1f1f23", showThrough: 0, stock: "paper" },
    bookOnly: true,
  },
];

export const presetById = (id: string | undefined): Preset | undefined => PRESETS.find((p) => p.id === id);

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const sameMaterial = (a: Partial<CoverMaterial> | null, b: Partial<CoverMaterial>) => !!a && same(coverMaterial(a), coverMaterial(b));

/** Whether the knobs are as preset `p` sets them. */
export function matches(p: Preset, params: Params, design: Design, look: Look): boolean {
  if (p.parts)
    return p.parts.every((id) => {
      const part = presetById(id);
      return part ? matches(part, params, design, look) : false;
    });
  if (p.params || p.allParams) {
    const want = { ...(p.allParams ? DEFAULT_PARAMS : {}), ...p.params };
    const keys = p.allParams ? PARAM_KEYS : (Object.keys(want) as (keyof Params)[]);
    if (keys.some((k) => Math.abs(params[k] - (want[k] ?? 0)) > 1e-6)) return false;
  }
  if (p.look && !same(look, p.look)) return false;
  if (p.material && !(sameMaterial(look.material, p.material.material) && look.varnish === p.material.varnish)) return false;
  return (Object.keys(p.design ?? {}) as (keyof Design)[]).every((k) => same(design[k], p.design?.[k]));
}
