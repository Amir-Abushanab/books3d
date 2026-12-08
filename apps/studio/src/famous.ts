/**
 * Famous books: whole books Book Studio can show, each with its own pages, cover and design, loaded
 * only when it is picked (its text, fonts and code are fetched then). Each is a module with a `load()`
 * and an entry here.
 */

import type { BookContent, Cover, CoverMaterial, Design, Params } from "@books3d/core";

/** How the studio's cover knobs restyle a famous book's own cover. */
export interface FamousLook {
  material?: Partial<CoverMaterial> | null;
  swatch?: "auto" | "metal" | "rainbow";
  varnish?: boolean;
}

/** A famous book once loaded. */
export interface Famous {
  /** Its text, laid out for a page of `aspect` (width over height): title, language, direction, pages, their style and fonts. */
  content(aspect: number): BookContent;
  /** Its own cover, restyled by the studio's knobs. */
  cover(look: FamousLook): Cover;
  /** The page `design.page` opens it at. */
  opensAt: number;
}

export interface FamousBook {
  id: string;
  name: string;
  description: string;
  /** Its tile's little picture (a CSS background). */
  swatch: string;
  /** The design and feel it sets. */
  design: Partial<Design>;
  params: Partial<Params>;
  /** Its sources, credited under the tiles while it is shown: each a line of text with a link. */
  credits: { text: string; href: string }[];
  load(): Promise<Famous>;
}

export const FAMOUS: FamousBook[] = [
  {
    id: "quran",
    name: "The Holy Quran",
    description:
      "The Quran as the common 15-line, 604-page Hafs mushaf lays it out, every page beginning and ending at the same ayah, in Uthmani script (Tanzil's text, the Amiri Quran font), bound in green and gold.",
    swatch:
      "radial-gradient(ellipse 3px 4px at 50% 50%, #d6b25e 0 90%, transparent) no-repeat, linear-gradient(#1d4a35, #1d4a35) 3px 3px / 10px 13px no-repeat, linear-gradient(#d6b25e, #d6b25e) 2px 2px / 12px 15px no-repeat, #1d4a35",
    design: {
      aspect: 0.7,
      binding: "case",
      bound: "side",
      jacket: false,
      thickness: 3.2,
      cover: "#1d4a35",
      accent: "#d6b25e",
      paper: "#f7efd9",
      ink: "#1c1a16",
      endpaper: "#efe5c8",
      edges: "plain",
      ribbon: "#1f5c3d",
      headbands: "#c9a44a",
      spine: "round",
    },
    // Thin paper: light leaves that drape over.
    params: { damping: 0.2, sweepMaxDeg: 216, flop: 1.1, tipFlop: 2, curlRad: 8, span: 22, endReverse: 0.12, hoverFrac: 0.28 },
    credits: [
      { text: "Text: Tanzil Quran Text (Uthmani, version 1.1), Tanzil Project, CC BY 3.0, verbatim.", href: "https://tanzil.net" },
      { text: "Pages: Tanzil's Quran metadata, CC BY 3.0.", href: "https://tanzil.net/docs/quran_metadata" },
      { text: "Font: Amiri Quran 1.003, The Amiri Project Authors, SIL Open Font License 1.1.", href: "https://github.com/aliftype/amiri" },
    ],
    load: () => import("./quran/index.ts").then((m) => m.load()),
  },
  {
    id: "byrne",
    name: "Byrne's Euclid",
    description:
      "Oliver Byrne's Euclid of 1847, Book I's definitions, postulates, axioms and first twelve propositions, with XLVI and XLVII (Pythagoras), each page as printed: proofs written in red, yellow and blue shapes and black lines set inline in place of letters, coloured plates, Caslon type and ornamented initials, in a cloth quarto stamped blind and gilt.",
    swatch:
      "linear-gradient(135deg, transparent 6px, #e4533a 6px 9px, transparent 9px) 4px 3px / 9px 9px no-repeat, linear-gradient(#f0b53a, #f0b53a) 3px 10px / 4px 4px no-repeat, linear-gradient(#2b5f87, #2b5f87) 8px 10px / 5px 4px no-repeat, #5b1f1c",
    design: {
      aspect: 0.78,
      binding: "case",
      bound: "side",
      jacket: false,
      thickness: 1.5,
      cover: "#5b1f1c",
      accent: "#d4af5a",
      paper: "#f7f3e3",
      ink: "#1d1d1b",
      endpaper: "#ece3c6",
      edges: "plain",
      ribbon: null,
      headbands: "#9a6a3e",
      spine: "round",
    },
    // Good rag paper in a quarto: leaves that turn over steadily and curl a little.
    params: { damping: 0.34, sweepMaxDeg: 196, flop: 0.55, tipFlop: 1.3, curlRad: 6, span: 32 },
    credits: [
      {
        text: "Text and plates: Oliver Byrne, The First Six Books of the Elements of Euclid (1847), public domain; transcribed and drawn for Book Studio from scans of the 1847 printing.",
        href: "https://archive.org/details/firstsixbooksofe00byrn",
      },
      {
        text: "Font: Libre Caslon Text, The Libre Caslon Text Project Authors, SIL Open Font License 1.1 (with a long s added).",
        href: "https://github.com/google/fonts/tree/main/ofl/librecaslontext",
      },
      {
        text: "Font: UnifrakturMaguntia (as Euclid Fraktur, cut down to one word), SIL Open Font License 1.1.",
        href: "https://github.com/google/fonts/tree/main/ofl/unifrakturmaguntia",
      },
    ],
    load: () => import("./byrne/index.ts").then((m) => m.load()),
  },
  {
    id: "analects",
    name: "The Analects",
    description:
      "The Analects of Confucius, «論語», as a woodblock-printed, thread-bound book: the plain text in its 20 books, nine ruled columns of seventeen characters to a page read right to left, each leaf folded at the fore-edge with the centre strip's fishtail, title and leaf number split by the fold, sewn through four holes into indigo paper covers with a title slip.",
    swatch:
      "linear-gradient(#ece3cc, #ece3cc) 3px 2px / 3px 8px no-repeat, linear-gradient(90deg, transparent 13px, #e6dfcc 13px 14px, transparent 14px) 0 0 / 16px 18px no-repeat, #34466c",
    design: {
      aspect: 0.63,
      binding: "stab",
      bound: "side",
      jacket: false,
      thickness: 1.3,
      cover: "#34466c",
      accent: "#efe6cf",
      paper: "#f4ecd6",
      ink: "#1a1816",
      endpaper: "#f4ecd6",
      edges: "plain",
      ribbon: null,
      headbands: "#ece6d8",
      spine: "flat",
    },
    // Thin bamboo paper: light leaves that drape over, the covers soft.
    params: { damping: 0.2, sweepMaxDeg: 220, flop: 1.25, tipFlop: 2.2, curlRad: 8.6, span: 20, endReverse: 0.12, hoverFrac: 0.3 },
    credits: [
      {
        text: "Text: «論語», Project Gutenberg eBook #23839 (traditional characters), public domain; set without its modern punctuation.",
        href: "https://www.gutenberg.org/ebooks/23839",
      },
      { text: "Font: Noto Serif TC, Google, SIL Open Font License 1.1 (cut down to the book's characters).", href: "https://github.com/notofonts/noto-cjk" },
    ],
    load: () => import("./analects/index.ts").then((m) => m.load()),
  },
  {
    id: "hours",
    name: "Très Riches Heures",
    description:
      "A Book of Hours, the Très Riches Heures of the Duke of Berry: the calendar's twelve miniatures by the Limbourg brothers and their successors, each facing its month's page, then the Gospel lesson and the Hours of the Virgin from Matins to Compline in two columns of textura on vellum, rubrics in red, painted initials, line fillers and ivy borders laid in burnished gold that catches the light, bound in crimson velvet with gilt edges.",
    swatch:
      "radial-gradient(circle 2px at 5px 5px, #d9b25a 0 100%, transparent) no-repeat, radial-gradient(circle 2px at 11px 12px, #d9b25a 0 100%, transparent) no-repeat, linear-gradient(135deg, #23479a 0 50%, #c24a6a 50%) 3px 3px / 10px 12px no-repeat, #6e1020",
    design: {
      aspect: 0.7,
      binding: "case",
      bound: "side",
      jacket: false,
      thickness: 1.7,
      cover: "#6e1020",
      accent: "#d9b25a",
      paper: "#f4ead2",
      ink: "#241a14",
      endpaper: "#efe3c6",
      edges: "gilt",
      ribbon: null,
      headbands: "#8a1c2c",
      spine: "round",
    },
    // Vellum: stiffer than paper, slow to settle, springing back as it lands.
    params: { damping: 0.3, sweepMaxDeg: 196, flop: 0.6, tipFlop: 1.2, curlRad: 6.2, span: 30 },
    credits: [
      {
        text: "Miniatures: the Limbourg brothers, Barthélemy d'Eyck and Jean Colombe, Très Riches Heures du duc de Berry (Musée Condé, Chantilly, Ms. 65), calendar, ff. 1v–12v; photographs public domain (PD-Art), via Wikimedia Commons.",
        href: "https://commons.wikimedia.org/wiki/Category:Très_Riches_Heures_du_Duc_de_Berry",
      },
      {
        text: "Text: the Clementine Vulgate (psalms, John 1, Luke 1) from Latin Wikisource, and the hymns from J. H. Newman's Hymni Ecclesiae, Project Gutenberg eBook #34733; public domain.",
        href: "https://la.wikisource.org/wiki/Vulgata_Clementina",
      },
      {
        text: "Font: Texturina, The Texturina Project Authors, SIL Open Font License 1.1 (instanced and cut down).",
        href: "https://github.com/Omnibus-Type/Texturina",
      },
    ],
    load: () => import("./hours/index.ts").then((m) => m.load()),
  },
  {
    id: "dresden",
    name: "Dresden Codex",
    description:
      "The Dresden Codex, a Maya book of about 1200–1250: a strip of bark paper coated in lime plaster, painted on both sides with almanacs, tables of Venus and eclipses, and gods, folded into 39 leaves. Bound as an accordion between wooden boards, it reads its obverse by turning, pages 1–24 then 46–60 as the strip runs; Pull out lays the whole strip out flat and Turn over shows its reverse, 61–74 then 25–45. Each page is the leaf as SLUB Dresden photographed it.",
    swatch:
      "linear-gradient(#b8442e, #b8442e) 4px 3px / 8px 3px no-repeat, linear-gradient(#5d9a96, #5d9a96) 4px 8px / 4px 4px no-repeat, linear-gradient(90deg, #e9e1cf 0 5px, #d9cfb8 5px 6px, #e9e1cf 6px 11px, #d9cfb8 11px 12px, #e9e1cf 12px) 2px 2px / 12px 14px no-repeat, #6b4a2c",
    design: {
      aspect: 0.45,
      binding: "accordion",
      bound: "side",
      jacket: false,
      thickness: 2.6,
      cover: "#6b4a2c",
      accent: "#c9a46a",
      paper: "#f5efe2",
      ink: "#2a2420",
      endpaper: "#efe6d2",
      edges: "plain",
      ribbon: null,
      headbands: null,
      spine: "flat",
    },
    // Bark paper under plaster: stiff, turning flat over the fold and barely curling.
    params: { damping: 0.32, sweepMaxDeg: 180, flop: 0.15, tipFlop: 0.4, endReverse: 0.03, curlRad: 3, span: 40, hoverFrac: 0.08 },
    credits: [
      {
        text: "Pages: the Dresden Codex (SLUB Dresden, Mscr.Dresd.R.310), SLUB Dresden's photographs, Public Domain Mark 1.0, via Wikimedia Commons (PD-Art).",
        href: "https://commons.wikimedia.org/wiki/File:The_Dresden_Codex_WDL11621.pdf",
      },
    ],
    load: () => import("./dresden/index.ts").then((m) => m.load()),
  },
];

export const famousById = (id: string | null | undefined): FamousBook | undefined => FAMOUS.find((b) => b.id === id);
