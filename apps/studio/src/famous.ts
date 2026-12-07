/**
 * Famous books: whole books Book Studio can show, each with its own pages, cover and design, loaded
 * only when it is picked (its text, fonts and code are fetched then). One entry so far; another is a
 * module with a `load()` and an entry here.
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
];

export const famousById = (id: string | null | undefined): FamousBook | undefined => FAMOUS.find((b) => b.id === id);
