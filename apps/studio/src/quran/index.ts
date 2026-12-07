/**
 * The Holy Quran as a famous book: Tanzil's Uthmani text laid out as the common 15-line, 604-page
 * Hafs mushaf, set in Amiri Quran, in its green and gold case. Its text, metadata and font are
 * Book Studio's public files (`public/quran/`), fetched when it is picked.
 */

import type { Famous } from "../famous.ts";
import { quranCover, TITLE } from "./cover.ts";
import { loadQuran } from "./data.ts";
import { buildBook, FAMILY, REF, type QuranBook } from "./pages.ts";

export async function load(): Promise<Famous> {
  const base = new URL(`${import.meta.env.BASE_URL}quran/`, location.href);
  const font = new URL("AmiriQuran.ttf", base).href;
  const [quran, face] = await Promise.all([loadQuran(base.href), new FontFace(FAMILY, `url(${font})`).load()]);
  // In the document too: the text is measured with it (and the cover's title drawn in it).
  document.fonts.add(face);
  const g = document.createElement("canvas").getContext("2d");
  if (!g) throw new Error("quran: no 2D canvas to measure the text");
  g.font = `${REF}px "${FAMILY}"`;
  g.direction = "rtl";
  const widths = new Map<string, number>();
  const measure = (s: string): number => {
    let w = widths.get(s);
    if (w === undefined) widths.set(s, (w = g.measureText(s).width));
    return w;
  };
  const books = new Map<number, QuranBook>();
  return {
    opensAt: 2,
    content(aspect) {
      let book = books.get(aspect);
      if (!book) books.set(aspect, (book = buildBook(quran, measure, 528, aspect)));
      return { title: TITLE, author: "", lang: "ar", dir: "rtl", pages: book.pages, pageStyle: book.style, fonts: [{ family: FAMILY, url: font }] };
    },
    cover: (look) => quranCover(look),
  };
}
