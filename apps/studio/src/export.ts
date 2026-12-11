/**
 * "Copy code": the `createBook` (or `createShelf`) call for what the studio shows, with only the
 * options that differ from the defaults. Pure: main.ts hands it the studio's state.
 */

import { DEFAULT_DESIGN, DEFAULT_PARAMS, type BookContent, type Design, type Params, type ShelfScene } from "@books3d/core";
import type { Look } from "./presets.ts";

/** What the studio shows, as far as the code for it goes. */
export interface CodeState {
  params: Params;
  design: Design;
  /** The cover's look: its material, its foil swatch and its varnish. */
  look: Look;
  /** The shelf's scene, or null for a single book. */
  shelf: ShelfScene | null;
  /** The sample text is the book's pages (with its title and author), where no famous book is. */
  demo: { title: string; author: string } | null;
  /** A famous book's content, when one is shown. */
  famous: BookContent | null;
  /** A picture of the reader's own on the cover: on the front board, or wrapped round the whole case. */
  picture: "front" | "wrap" | null;
}

/** The design options the code carries (`page`, where the studio happens to be open, isn't one). */
export const DESIGN_KEYS = [
  "leaves",
  "open",
  "binding",
  "covers",
  "yapp",
  "corners",
  "thumbIndex",
  "thumbPages",
  "clasps",
  "bosses",
  "metal",
  "aspect",
  "edges",
  "edgeColor",
  "ribbon",
  "ribbonPages",
  "headbands",
  "spine",
  "jacket",
  "bound",
  "thickness",
  "dark",
  "cover",
  "paper",
  "ink",
  "endpaper",
  "showThrough",
  "stock",
  "accent",
] as const satisfies readonly (keyof Design)[];

/** The keys of `o` that differ from `base`. */
const changed = <T extends object>(o: T, base: T, keys: readonly (keyof T)[] = Object.keys(base) as (keyof T)[]): Partial<T> =>
  Object.fromEntries(keys.filter((k) => JSON.stringify(o[k]) !== JSON.stringify(base[k])).map((k) => [k, o[k]])) as Partial<T>;
const js = (v: unknown, indent: string) =>
  JSON.stringify(v, null, 2)
    .replace(/"(\w+)":/g, "$1:")
    .replace(/\n/g, `\n${indent}`);

/** Code that puts up what the studio shows. */
export function bookCode(s: CodeState): string {
  const p = changed(s.params, DEFAULT_PARAMS);
  const lines: string[] = [];
  const opt = (k: string, v: unknown) => lines.push(`  ${k}: ${js(v, "  ")},`);
  if (s.shelf) {
    lines.push(
      `import { createShelf } from "@books3d/core";`,
      "",
      `const shelf = await createShelf(canvas, {`,
      `  books, // [{ title, author, cover, accent, thickness, coverArt }, …]`,
    );
    if (s.shelf !== "row") opt("scene", s.shelf);
    if (Object.keys(p).length) opt("params", p);
    lines.push(`});`);
    return lines.join("\n");
  }
  const d = changed(s.design, DEFAULT_DESIGN, DESIGN_KEYS);
  if (s.demo) delete d.leaves;
  const m = s.look.material;
  lines.push(`import { createBook${s.demo && !s.famous ? ", paginate" : ""} } from "@books3d/core";`, "", `const book = await createBook(canvas, {`);
  if (s.famous) {
    const c = s.famous;
    lines.push(
      `  title: ${JSON.stringify(c.title)},`,
      `  lang: ${JSON.stringify(c.lang)},`,
      `  dir: ${JSON.stringify(c.dir)},`,
      `  pages, // its ${c.pages?.length ?? 0} pages' HTML`,
      `  pageStyle, // and their stylesheet`,
      `  fonts: ${js(c.fonts, "  ")},`,
      ...(s.picture ? [] : [`  coverArt, // its own drawn cover`]),
    );
  } else if (s.demo) lines.push(`  title: ${JSON.stringify(s.demo.title)},`, `  author: ${JSON.stringify(s.demo.author)},`, `  pages: paginate(text),`);
  if (s.famous && !s.picture) {
    // Its own cover, above.
  } else if (s.picture) {
    const art = s.picture === "wrap" ? "picture, // drawn over the whole case: see coverLayout()" : "{ front: picture },";
    lines.push(`  coverArt: {`, `    art: ${art}`);
    if (m) lines.push(`    material: ${js(m, "    ")},`);
    lines.push(`  },`);
  } else if (m || s.look.swatch !== "auto" || s.look.varnish) {
    lines.push(`  coverArt: {`);
    if (m) lines.push(`    material: ${js(m, "    ")},`);
    if (s.look.swatch === "rainbow") lines.push(`    // a rainbow foil swatch: draw it at layout.swatch (see Cover.draw)`);
    if (s.look.varnish) lines.push(`    gloss: whiteImage, // varnish all over`);
    lines.push(`  },`);
  }
  if (Object.keys(d).length) opt("design", d);
  if (Object.keys(p).length) opt("params", p);
  lines.push(`});`);
  return lines.join("\n");
}

/** The names the code leaves for the reader to supply, with what each stands for. */
export function openNames(code: string): { name: string; what: string }[] {
  const all: [RegExp, string, string][] = [
    [/\bcanvas\b/, "canvas", "the <canvas> element to draw on, sized with CSS"],
    [/^ {2}books,/m, "books", "the shelf's books, each a flat object of design and content fields"],
    [/\bpaginate\(text\)/, "text", "the book's text as an HTML string"],
    [/^ {2}pages,/m, "pages", "the pages' HTML, one string a page"],
    [/^ {2}pageStyle,/m, "pageStyle", "the pages' stylesheet, as a string of CSS"],
    [/^ {2}coverArt,/m, "coverArt", "the book's cover art (a Cover)"],
    [/\bpicture\b/, "picture", "the cover picture: a URL, an <img>, a Blob or a <video>"],
    [/\bwhiteImage\b/, "whiteImage", "an all-white image, for varnish over the whole case"],
  ];
  return all.filter(([re]) => re.test(code)).map(([, name, what]) => ({ name, what }));
}
