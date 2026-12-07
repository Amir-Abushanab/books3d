/**
 * The Analects («論語») as a famous book: Project Gutenberg's text set as a woodblock-printed,
 * thread-bound book (`pages.ts`), in Noto Serif TC cut down to the characters it uses, sewn into soft
 * indigo paper covers with a title slip (`cover.ts`). Its text and font are Book Studio's public
 * files (`public/analects/`), fetched when it is picked.
 */

import type { Famous } from "../famous.ts";
import { analectsCover, TITLE } from "./cover.ts";
import { parseAnalects, type Pian } from "./data.ts";
import { buildBook, FAMILY, type AnalectsBook } from "./pages.ts";

/** Fetches and reads the eBook from Book Studio's public files. */
async function loadAnalects(base: string): Promise<Pian[]> {
  const res = await fetch(new URL("pg23839.txt", base));
  if (!res.ok) throw new Error(`analects: ${res.status} fetching its text`);
  return parseAnalects(await res.text());
}

export async function load(): Promise<Famous> {
  const base = new URL(`${import.meta.env.BASE_URL}analects/`, location.href);
  const font = new URL("NotoSerifTC-Analects.woff2", base).href;
  const [pians, face] = await Promise.all([loadAnalects(base.href), new FontFace(FAMILY, `url(${font})`).load()]);
  // In the document too: the cover's title slip is drawn in it.
  document.fonts.add(face);
  const books = new Map<number, AnalectsBook>();
  return {
    opensAt: 1,
    content(aspect) {
      let book = books.get(aspect);
      if (!book) books.set(aspect, (book = buildBook(pians, 528, aspect)));
      return { title: TITLE, author: "", lang: "zh-Hant", dir: "rtl", pages: book.pages, pageStyle: book.style, fonts: [{ family: FAMILY, url: font }] };
    },
    cover: (look) => analectsCover(look),
  };
}
