/**
 * Byrne's Euclid as a famous book: our transcription of Book I of the 1847 printing (`book1.ts`),
 * its plates and coloured symbols drawn from their geometry (`render.ts`), set in Caslon on pages of
 * the quarto's shape (`pages.ts`) in a cloth case of its day (`cover.ts`). Its fonts are Book Studio's
 * public files (`public/byrne/`), fetched when it is picked.
 */

import type { Famous } from "../famous.ts";
import { PAGES } from "./book1.ts";
import { byrneCover, TITLE } from "./cover.ts";
import { CASLON, FRAKTUR, geometry, halfTitle, order, pageHtml, styleOf, titlePage } from "./pages.ts";

/** How many lines a paragraph's words are set in, and how far its last line reaches. */
function lines(p: HTMLElement): { count: number; last: number } {
  const range = document.createRange();
  const rows: { mid: number; right: number }[] = [];
  const walk = document.createTreeWalker(p, NodeFilter.SHOW_TEXT);
  for (let t = walk.nextNode(); t; t = walk.nextNode()) {
    range.selectNodeContents(t);
    for (const r of range.getClientRects()) {
      if (!r.width) continue;
      const mid = r.top + r.height / 2;
      const row = rows.find((x) => Math.abs(x.mid - mid) < r.height * 0.6);
      if (row) row.right = Math.max(row.right, r.right);
      else rows.push({ mid, right: r.right });
    }
  }
  rows.sort((a, b) => a.mid - b.mid);
  return { count: rows.length, last: (rows.at(-1)?.right ?? 0) - p.getBoundingClientRect().left };
}

/**
 * Each page's type as large as fits its text block, at most full size (`pageHtml`'s scale), and the
 * printed lines that would leave a word or two on a line of their own (Libre Caslon sets a little
 * wider than Byrne's Caslon) set a little smaller, down to 0.83 of the type, to keep to one line,
 * the rest of their paragraph with them.
 */
function fit(aspect: number): { scale: number; squeeze: Map<number, number> }[] {
  const g = geometry(528, aspect);
  const host = document.createElement("div");
  host.style.cssText = `position:fixed;left:-99999px;top:0;width:${g.w}px;height:${g.h}px;visibility:hidden`;
  const style = document.createElement("style");
  style.textContent = styleOf(g);
  document.head.append(style);
  document.body.append(host);
  const fits = order(PAGES).map(({ page }, i) => {
    const squeeze = new Map<number, number>();
    if (!page) return { scale: 1, squeeze };
    let scale = 1;
    for (let pass = 0; pass < 6; pass++) {
      host.innerHTML = pageHtml(page, g, i % 2 === 0, scale, squeeze);
      const body = host.querySelector<HTMLElement>(".y-body");
      if (!body) break;
      let changed = false;
      for (const p of body.querySelectorAll<HTMLElement>("p.y-p")) {
        const { count, last } = lines(p);
        const n = Number(p.dataset.i);
        const now = squeeze.get(n) ?? 1;
        if (count === 2 && last < 0.35 * p.clientWidth && now > 0.84) {
          squeeze.set(n, Math.round((now - 0.035) * 1000) / 1000);
          changed = true;
        }
      }
      if (changed) continue;
      const top = body.getBoundingClientRect().top;
      const bottom = Math.max(...[...body.children].map((c) => c.getBoundingClientRect().bottom));
      const over = (bottom - top) / body.clientHeight;
      if (over <= 1) break;
      scale *= 0.985 / over;
    }
    // A paragraph's lines in one size: each run of printed lines (to the next paragraph, plate or
    // break) takes the smallest any of them needed.
    let run: number[] = [];
    const settle = () => {
      const k = Math.min(1, ...run.map((n) => squeeze.get(n) ?? 1));
      if (k < 1) for (const n of run) squeeze.set(n, k);
      run = [];
    };
    page.body.forEach((b, n) => {
      if (b.k !== "p" || b.gap) settle();
      if (b.k === "p") run.push(n);
    });
    settle();
    return { scale, squeeze };
  });
  host.remove();
  style.remove();
  return fits;
}

export async function load(): Promise<Famous> {
  const base = new URL(`${import.meta.env.BASE_URL}byrne/`, location.href);
  const url = (f: string) => new URL(f, base).href;
  const fonts = [
    { family: CASLON, url: url("LibreCaslonText-Byrne.woff2") },
    { family: CASLON, url: url("LibreCaslonText-Byrne-Italic.woff2"), style: "italic" },
    { family: FRAKTUR, url: url("EuclidFraktur.woff2") },
  ];
  const faces = await Promise.all(fonts.map((f) => new FontFace(f.family, `url(${f.url})`, { style: f.style ?? "normal" }).load()));
  // In the document too: the pages are measured with them, and the cover lettered in Caslon.
  for (const f of faces) document.fonts.add(f);
  const books = new Map<number, string[]>();
  const pythagoras = PAGES.find((p) => p.folio === "48");
  return {
    opensAt: 2,
    content(aspect) {
      let pages = books.get(aspect);
      if (!pages) {
        const g = geometry(528, aspect);
        const fits = fit(aspect);
        pages = order(PAGES).map(({ page, html }, i) =>
          page
            ? pageHtml(page, g, i % 2 === 0, fits[i]?.scale, fits[i]?.squeeze)
            : html === "half"
              ? halfTitle()
              : html === "title" && pythagoras
                ? titlePage(pythagoras, g)
                : "",
        );
        books.set(aspect, pages);
      }
      return { title: TITLE, author: "Oliver Byrne", lang: "en", pages, pageStyle: styleOf(geometry(528, aspect)), fonts };
    },
    cover: (look) => byrneCover(look),
  };
}
