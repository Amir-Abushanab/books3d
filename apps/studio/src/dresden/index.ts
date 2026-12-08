/**
 * The Dresden Codex as a famous book: the Maya screenfold of about 1200–1250, a strip of bark paper
 * coated in lime plaster and painted on both sides, folded into 39 leaves. Bound as an accordion
 * (`binding: "accordion"`), its face read by turning is the obverse in the strip's order, Förstemann's
 * pages 1–24 then 46–60, and pulled out and turned over, its reverse, each page's back in its place,
 * so that read from the far end it runs 61–74 then 25–45; each page the leaf as SLUB Dresden photographed it (Book Studio's public files, `public/dresden/`, fetched when it
 * is picked), between wooden boards (`cover.ts`).
 */

import type { Famous } from "../famous.ts";
import { dresdenCover, TITLE } from "./cover.ts";

/** The obverse's pages in the strip's order (Förstemann's numbering). */
export const OBVERSE = [...Array.from({ length: 24 }, (_, i) => i + 1), ...Array.from({ length: 15 }, (_, i) => i + 46)];

/** The page stylesheet: the leaf's photograph is the whole page. */
const STYLE = `
.b3-page.b3-page .b3-body { left: 0; top: 0; width: 100%; height: 100%; overflow: hidden; }
.b3-page .b3-head, .b3-page .b3-folio { display: none; }
.b3-page .d-leaf { position: absolute; left: 0; top: 0; width: 100%; height: 100%; max-width: none; object-fit: cover; }`;

/**
 * The reverse behind each obverse page, in the same order (Förstemann's numbering; `null` for the four
 * left unpainted, named by the page they back): the strip turned over reads 61–74 then 25–45 from its
 * far end, so the backs of 1–17 are 45 down to 29, of 18–20 blank, of 21–24 28 down to 25, of 46–59 74 down to 61,
 * and of 60 blank (the sheets 1/45, 2/44 and 6/40 as SLUB pairs them).
 */
export const REVERSE: (number | null)[] = OBVERSE.map((n) => {
  if (n <= 17) return 46 - n;
  if (n <= 20) return null;
  if (n <= 24) return 49 - n;
  return n < 60 ? 120 - n : null;
});

export async function load(): Promise<Famous> {
  const base = new URL(`${import.meta.env.BASE_URL}dresden/`, location.href);
  const img = (file: string, alt: string) => `<img class="d-leaf" src="${new URL(`${file}.webp`, base).href}" alt="${alt}">`;
  const pages = OBVERSE.map((n) => img(`p${String(n).padStart(2, "0")}`, `Dresden Codex, page ${n}`));
  // The reverse, shown when the strip is pulled out and turned over; an unpainted back is its photograph too.
  const reverse = OBVERSE.map((n, i) => {
    const r = REVERSE[i];
    return r == null ? img(`p${n}b`, `Dresden Codex, the unpainted back of page ${n}`) : img(`p${r}`, `Dresden Codex, page ${r}`);
  });
  return {
    opensAt: 1,
    content: () => ({ title: TITLE, author: "", lang: "und", pages, reverse, pageStyle: STYLE }),
    cover: (look) => dresdenCover(look),
  };
}
