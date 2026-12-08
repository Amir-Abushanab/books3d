/**
 * The Dresden Codex as a famous book: the Maya screenfold of about 1200–1250, a strip of bark paper
 * coated in lime plaster and painted on both sides, folded into 39 leaves. Bound as an accordion
 * (`binding: "accordion"`), its face read by turning is the obverse in the strip's order, Förstemann's
 * pages 1–24 then 46–60, each page the leaf as SLUB Dresden photographed it (Book Studio's public
 * files, `public/dresden/`, fetched when it is picked), between wooden boards (`cover.ts`).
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

export async function load(): Promise<Famous> {
  const base = new URL(`${import.meta.env.BASE_URL}dresden/`, location.href);
  const pages = OBVERSE.map((n) => {
    const src = new URL(`p${String(n).padStart(2, "0")}.webp`, base).href;
    return `<img class="d-leaf" src="${src}" alt="Dresden Codex, page ${n}">`;
  });
  return {
    opensAt: 1,
    content: () => ({ title: TITLE, author: "", lang: "und", pages, pageStyle: STYLE }),
    cover: (look) => dresdenCover(look),
  };
}
