/**
 * Every knob Book Studio shows: its label, its group, and a line on what it does and what changes as
 * it moves, written from what the engine does with it (crates/books3d-sim, the board shader).
 */

import type { CoverMaterial, Design, Params } from "@books3d/core";

interface Knob<K extends string> {
  key: K;
  label: string;
  hint: string;
  /** Where it does nothing, so the panel hides it there. */
  desktopOnly?: boolean;
  notOnZines?: boolean;
  /** Decimals shown (the default goes by the knob's range); only the shown value is rounded. */
  digits?: number;
}

export interface Group<K extends string> {
  title: string;
  knobs: Knob<K>[];
}

/** The feel: the engine's tuning values, by what they shape. */
export const FEEL: Group<keyof Params>[] = [
  {
    title: "Motion",
    knobs: [
      {
        key: "damping",
        label: "swing",
        hint: "Higher: a released page swings over slowly and lazily. Lower: it whips across. It never bounces either way.",
        notOnZines: true,
      },
      { key: "timeScale", label: "speed", hint: "The speed of everything the book does, opening and closing too. 1 is real time; 0 freezes it." },
      { key: "tipFold", label: "fan-out", hint: "How far apart pages in the air together fan out. Higher: wider gaps between them. Subtle." },
    ],
  },
  {
    title: "Bend",
    knobs: [
      {
        key: "sweepMaxDeg",
        label: "droop",
        digits: 0,
        hint: "How far pages bend from the spine. Higher: pages droop over and lie flatter. Lower: stiff pages standing up in a V.",
      },
      {
        key: "stiffness",
        label: "bend limit",
        digits: 2,
        hint: "A second cap on the bend. Below about 0.6 pages bend less as it drops; above that it changes nothing.",
        notOnZines: true,
      },
      { key: "flop", label: "floppiness", hint: "How much a turning page's outer half sags as it passes upright. Negative bends it the other way." },
      {
        key: "pageFrontPower",
        label: "gutter bend",
        hint: "Turning pages: higher puts the bend at the gutter with a flatter page beyond it; lower makes one even arc. Below 1 it does nothing.",
      },
      {
        key: "stackFrontPower",
        label: "stack bend",
        hint: "The same for the two piles of pages. Set apart from the one above, a page changes shape as it lands.",
      },
      {
        key: "endReverse",
        label: "edge lift",
        digits: 3,
        hint: "How much the fore-edge turns back up. Higher: a stronger upturned edge; past about 0.4 pages curl back unnaturally.",
      },
      {
        key: "reversePower",
        label: "lift reach",
        digits: 2,
        hint: "Where that lift sits. Higher: only the very edge turns up. Lower: the whole outer half bends back.",
      },
      {
        key: "stackThickness",
        label: "block fill",
        digits: 2,
        hint: "How thick the block of pages is between the boards. The spine art isn't redrawn for it: thickness under Book is the better knob.",
      },
    ],
  },
  {
    title: "Drag",
    knobs: [
      {
        key: "halfTurnWidth",
        label: "drag length",
        hint: "How far you drag, in screen widths, to carry a page over. Higher: longer drags. Lower: a short flick throws it.",
      },
      { key: "tipFlop", label: "tip whip", hint: "Near upright, how hard the page's tip whips toward your pull. It relaxes once you let go." },
      { key: "tipFlopFrom", label: "whip from", hint: "Where across the page the whip starts. Higher: only the outer edge flicks." },
      { key: "tipFlopFalloff", label: "whip falloff", hint: "Higher: the whip gathers at the very tip and weakens overall. Lower: a broad bend." },
      { key: "tipFlopBand", label: "whip band", hint: "How wide the angle around upright where the whip shows. Higher: it lasts more of the turn." },
    ],
  },
  {
    title: "Curl",
    knobs: [
      { key: "curlRad", label: "curl", hint: "How strongly a held or flying page rolls. Higher: a deeper curl at its edge (the hover curl follows)." },
      { key: "curlPower", label: "curl softness", hint: "Lower: a sharp fold. Higher: a soft roll near the edge; above about 2.5 the curl all but vanishes." },
      {
        key: "foldTiltDeg",
        label: "fold tilt",
        hint: "Hold a page near its top or bottom corner and the fold turns diagonal by up to this many degrees. Thrown pages tilt at least 30.",
      },
      { key: "pivotU", label: "fold across", hint: "Where across the page the curl starts. Higher: only the outer part rolls, so the curl is smaller." },
      { key: "pivotV", label: "fold height", hint: "How high the fold pivots, shifting which corner curls more. Nothing changes while the fold is straight." },
      { key: "span", label: "roll length", hint: "How far the roll builds over. Higher: a gentle, wide curl. Very low: the edge rolls into a tube." },
      { key: "stretch", label: "stretch", hint: "Lengthens the curled part past the page's real size. 0 is true to paper; keep it low." },
      {
        key: "hoverFrac",
        label: "hover curl",
        hint: "How much the top page lifts under the cursor before you press, as a share of the held curl. Mouse only.",
        desktopOnly: true,
      },
    ],
  },
  {
    title: "Thin side",
    knobs: [
      {
        key: "thinHead",
        label: "crease",
        hint: "How sharp the crease at the spine is once a side runs thin. Higher: a sharper fold at the gutter.",
        notOnZines: true,
      },
      {
        key: "thinTurnStart",
        label: "crease start",
        hint: "Where across the page the crease's bend begins. Keep it below crease end.",
        notOnZines: true,
      },
      {
        key: "thinTurnEnd",
        label: "crease end",
        hint: "Where the crease's bend finishes. Higher: a softer, rounder crease reaching further into the page.",
        notOnZines: true,
      },
      {
        key: "thinRampStart",
        label: "crease from",
        hint: "How thin a side must get before its pages hinge sharply. Lower: the crease shows earlier in the book.",
        notOnZines: true,
      },
      { key: "thinFrontRelax", label: "relax", hint: "The piles only: as a side thins, its bend spreads out from the spine. 0 is off.", notOnZines: true },
      {
        key: "thinCurlEase",
        label: "relax as it opens",
        hint: "The piles only: the same spreading, growing as a side thins and the book opens. 0 is off.",
        notOnZines: true,
      },
    ],
  },
  {
    title: "Cursor lean",
    knobs: [
      {
        key: "pushEase",
        label: "lean speed",
        hint: "How quickly the book's lean follows the cursor (on a phone, the page in view). 0 freezes the lean.",
        notOnZines: true,
      },
      {
        key: "maxReading",
        label: "lean",
        hint: "Hovering near the spine rolls the book toward that page, fading by mid-page. Higher: a bigger roll.",
        desktopOnly: true,
        notOnZines: true,
      },
      {
        key: "edgeCurl",
        label: "edge lift",
        hint: "Near either end of the book, hovering an outer edge lifts that pile toward you. Higher: more lift, further into the book.",
        desktopOnly: true,
        notOnZines: true,
      },
      {
        key: "edgeEasePower",
        label: "edge reach",
        hint: "Higher: the edge lift takes over closer to the spine. Lower: the lean holds further across the page.",
        desktopOnly: true,
        notOnZines: true,
      },
    ],
  },
];

type MaterialKey = Exclude<keyof CoverMaterial, "grain">;

/** A material knob with its slider range. */
export interface MaterialKnob extends Knob<MaterialKey> {
  range: [number, number, number];
}

/** The cover's material: how the case takes the light. */
export const MATERIAL: (Omit<Group<MaterialKey>, "knobs"> & { knobs: MaterialKnob[] })[] = [
  {
    title: "Surface",
    knobs: [
      {
        key: "shininess",
        label: "sharpness",
        hint: "How tight the highlight is. Higher: a small, sharp shine. Lower: a broad, soft glow.",
        range: [3, 22, 0.5],
      },
      { key: "reflectiveness", label: "shine", hint: "How strong the highlight on the case is.", range: [0, 1, 0.01] },
      {
        key: "grainBump",
        label: "grain depth",
        hint: "How deep the cloth or paper texture reads. Worn smooth under foil and varnish; nothing with no grain.",
        range: [0, 0.1, 0.005],
      },
      {
        key: "embossBump",
        label: "press depth",
        hint: "How deep pressed or raised artwork reads, the slight press of foil lettering too.",
        range: [0, 0.25, 0.01],
      },
    ],
  },
  {
    title: "Foil",
    knobs: [
      { key: "foilSpecular", label: "foil shine", hint: "Extra shine on the foil. Negative dulls it to a flat print.", range: [-0.5, 1.5, 0.05] },
      {
        key: "foilDetail",
        label: "colour sweep",
        hint: "How fast the foil's colour shifts as the board turns. Higher: busier and sparklier. Lower: calm and even.",
        range: [0, 6, 0.1],
      },
      {
        key: "foilOpacity",
        label: "coverage",
        hint: "How fully the foil covers. Lower lets the cloth show through; 0 leaves only the press.",
        range: [0, 1, 0.01],
      },
      {
        key: "foilOffset",
        label: "shade at rest",
        hint: "Which part of the foil's shadow-to-shine range faces you at rest. Comes round again at 6.28.",
        range: [0, 6.28, 0.05],
      },
      {
        key: "foilSilver",
        label: "silver",
        hint: "Turns the foil silver, its colour showing only in the glints. Over a rainbow swatch it reads holographic.",
        range: [0, 1, 0.01],
      },
    ],
  },
  {
    title: "Varnish and glitter",
    knobs: [
      {
        key: "glossOpacity",
        label: "varnish",
        hint: "How much varnish hides the grain under it (fully by 0.1). Only where the cover is varnished.",
        range: [0, 0.1, 0.005],
      },
      { key: "glossSpecular", label: "varnish shine", hint: "How brightly varnished parts shine.", range: [0, 2, 0.05] },
      { key: "glitter", label: "glitter", hint: "Flakes over the whole case that flash as it moves. They fade on books far off.", range: [0, 1, 0.01] },
    ],
  },
  {
    title: "Cloth",
    knobs: [
      {
        key: "clothGloss",
        label: "highlight",
        hint: "The highlight on bare cloth against the rest. Lower: a duller, more fabric-like case.",
        range: [0, 1, 0.01],
      },
      { key: "clothSheen", label: "sheen", hint: "A soft, velvety glow at grazing angles.", range: [0, 1, 0.01] },
      {
        key: "clothSheenRoughness",
        label: "sheen spread",
        hint: "Higher: the sheen spreads across the board. Lower: only the edges glow.",
        range: [0.07, 1, 0.01],
      },
      {
        key: "clothWeave",
        label: "weave",
        hint: "How dark the gaps between the threads are. Strongest on cloth, barely there with no grain.",
        range: [0, 0.6, 0.01],
      },
      { key: "clothFibre", label: "fibre", hint: "Streaks of fibre in the cloth's colour.", range: [0, 0.2, 0.005] },
      { key: "clothWrap", label: "wrap", hint: "How far light wraps past the shadow line. Higher: softer, flatter shading.", range: [0, 1, 0.01] },
      {
        key: "trueColor",
        label: "true colour",
        hint: "Printed art in its own colours: the lights' warmth and strength taken out, darker only where the board turns away.",
        range: [0, 1, 0.01],
      },
    ],
  },
];

export const GRAIN_HINT = "The case's surface: woven cloth, paper over board, smooth paper or none. Changing it resets the cloth knobs to its own.";

/** The design's fields. */
export const DESIGN: { [K in keyof Design]?: string } = {
  leaves: "How many leaves (the first and last are endpapers). More leaves means thinner paper, not a thicker book.",
  open: "Starts open, or closed on its front board until clicked.",
  binding:
    "Hardcover: boards hinged at the spine. Paperback: a soft cover glued flush to the block, turning as a stiff leaf and curling less than the pages. Spiral: wire through the leaves, which turn flat round it and fold back behind the book. Board book: a few thick card leaves turning flat about the spine. Thread-bound: sewn through four holes by the spine with thread round its edge, soft paper covers, each leaf folded at the fore-edge. Accordion: one long strip folded back and forth between two boards, no spine: each turn unfolds it and the leaf goes over flat, both edges showing its zigzag. Scroll: one long sheet rolled on two wooden rollers (the cover's colour), read by rolling it along: drag or press the arrows and the sheet rolls from one roller onto the other. Zine: a stapled booklet of 16 leaves, every leaf live, no cursor lean.",
  covers:
    "A spiral book's covers: paper (its first and last leaves) or board (card over them, the art outside). A hardcover's: boards (paper or board), or limp: soft leather that flexes as the book swings in the hand and droops past the block as it opens.",
  yapp: "Limp covers' leather overhanging the block and folded round its fore-edge, head and foot, as on a pocket Bible; the folds relax as it opens.",
  thumbIndex:
    "A dictionary's thumb index: half-moon notches stepped down the fore-edge, A to Z, each cut through the leaves before its letter, so its floor is that letter's first page with its tab. Pages show the notches of the letters after theirs.",
  clasps:
    "Metal clasps over the fore-edge (none, one or two), hinged on the back board: opening, they swing back off the front before the boards move, and shut after them.",
  bosses: "Metal corner pieces at each board's corners and a domed boss in its middle, as on a medieval binding.",
  metal: "The clasps' and bosses' metal: brass by default.",
  corners: "Square, or round: the leaves', the block's and the boards' fore-edge corners rounded, as a board book's are.",
  thickness: "How thick the block of pages is. The spine widens and the cover is drawn again to fit (3.37 is a usual novel).",
  dark: "The lights only: warmer and dimmer, with a spotlight casting shadows. Book colours stay as they are.",
  cover: "The cloth of the boards (a zine's cover colour).",
  accent: "The foil's colour, swept from shadow to a pale shine as the board turns.",
  paper: "The pages' colour.",
  ink: "The text's colour, and the small mark printed on the endpapers.",
  endpaper: "The sheets pasted inside the boards, and the first and last leaves.",
  stock:
    "Paper, or vellum: prepared skin, stiffer (its leaves go over flatter and lift less under the hand), warm where light comes through, a little translucent and cockled. Pair it with the Vellum leaves feel.",
  showThrough:
    "How much each page's other side shows through it, mirrored: 0 for ordinary book paper, up to 1 for thin India paper as Bibles and dictionaries are printed on.",
  edges:
    "The page edges' finish: plain paper, gilt (gold leaf, dark but for its glints as the book turns), sprayed in a colour, or deckled (rough-cut, torn and uneven).",
  edgeColor: "The gilt's or the spray's colour.",
  ribbon:
    "Ribbon bookmarks (none to three): from the head of the spine down the gutter of the page each marks, its tail hanging out of the foot and swinging as the book leans.",
  ribbonPages:
    "Together: every ribbon at the page the book is open at, side by side. Spread: the first there, the others a few openings on, each lying between its leaves (only its tail showing at the foot) until you reach it.",
  headbands:
    "Headbands: a bead of thread in two colours at the head and foot of the spine, seen at the top and bottom of the gutter and the spine. On a thread-bound book, the colour of its sewing thread.",
  jacket:
    "A dust jacket: printed paper over the case, its flaps folded inside the boards. The cover's art goes on it; the cloth underneath shows at the head and foot and inside the boards.",
  spine: "Round: a hardcover's rounded back, bulging with the book's thickness. Flat: a square back.",
  bound:
    "Side: bound along the left edge, as books are. Top: bound along the top as a notepad or calendar, drawn a quarter turn round, its pages flipping upward (drag up, or ArrowUp).",
  aspect:
    "The page's width over its height: 0.66 is a novel's, 1 square, above 1 landscape. The page keeps its area, so on the shelf a wide book stands shorter; the text and the cover are laid out again.",
};
