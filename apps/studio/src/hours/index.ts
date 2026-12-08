/**
 * The Très Riches Heures as a famous book: a Book of Hours on vellum, its calendar's twelve
 * miniatures (Book Studio's public files, `public/hours/`, fetched when it is picked) each facing its
 * month's page, then the Gospel lesson and the Hours of the Virgin from Matins to Compline in two
 * columns of textura (`pages.ts`), their initials, fillers and borders painted in burnished gold that
 * catches the light (`ornament.ts`), in a crimson velvet binding (`cover.ts`).
 */

import type { Famous } from "../famous.ts";
import { hoursCover, TITLE } from "./cover.ts";
import { calendarPage, columns, FAMILY, geometry, miniaturePage, MONTHS, pageStyle, textPage } from "./pages.ts";

/** Each month's miniature's width over its height, as shipped (720 pixels across). */
const HEIGHTS = [1114, 1199, 1163, 1153, 1119, 1163, 1171, 1169, 1194, 1200, 1217, 1237];

/** The book's pages at `aspect`: a blank first page, the calendar's twelve openings, then the texts. */
function build(aspect: number, base: URL): string[] {
  const g = geometry(528, aspect);
  const pages: string[] = [""];
  MONTHS.forEach((name, m) => {
    const src = new URL(`month-${String(m + 1).padStart(2, "0")}.webp`, base).href;
    pages.push(miniaturePage(g, src, 720 / HEIGHTS[m], name), calendarPage(g, m));
  });
  const cols = columns(g, aspect);
  for (let i = 0; i < cols.length; i += 2) {
    const n = pages.length + 1;
    pages.push(textPage(g, n % 2 === 1, cols.slice(i, i + 2), n));
  }
  return pages;
}

export async function load(): Promise<Famous> {
  const base = new URL(`${import.meta.env.BASE_URL}hours/`, location.href);
  const font = new URL("Texturina-Hours.woff2", base).href;
  // In the document too: the columns are measured in it.
  document.fonts.add(await new FontFace(FAMILY, `url(${font})`).load());
  const books = new Map<number, string[]>();
  return {
    opensAt: 2,
    content(aspect) {
      let pages = books.get(aspect);
      if (!pages) books.set(aspect, (pages = build(aspect, base)));
      return { title: TITLE, author: "", lang: "la", pages, pageStyle: pageStyle(geometry(528, aspect)), fonts: [{ family: FAMILY, url: font }] };
    },
    cover: (look) => hoursCover(look),
  };
}
