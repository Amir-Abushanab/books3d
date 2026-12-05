/**
 * Pages and covers drawn into images for the 3D book. A page is its HTML in an SVG `<foreignObject>`
 * (with the page stylesheet inlined, fonts and images embedded as data URLs, since an SVG image
 * reaches nothing outside itself), decoded as an image from a data URL (which leaves the canvas
 * untainted in Chrome, Safari and Firefox) and drawn onto canvases, one per mip level. A cover is
 * its title and author lettered with the 2D canvas into a mask the board's foil is stamped from.
 */

import type { Content, PageFont } from "./content.ts";
import { pageBox, pageCss, pageMarkup, SERIF, type PageBox } from "./page.ts";

/** Fetches `url` as a data URL, once. */
const fetched = new Map<string, Promise<string>>();
function dataUrl(url: string): Promise<string> {
  let p = fetched.get(url);
  if (!p) {
    p = fetch(url)
      .then((r) => {
        if (!r.ok) throw new Error(`${r.status} ${url}`);
        return r.blob();
      })
      .then(
        (blob) =>
          new Promise<string>((resolve, reject) => {
            const reader = new FileReader();
            reader.onload = () => resolve(String(reader.result));
            reader.onerror = () => reject(reader.error ?? new Error("unreadable"));
            reader.readAsDataURL(blob);
          }),
      );
    fetched.set(url, p);
  }
  return p;
}

const absolute = (src: string) => new URL(src, document.baseURI).href;

/**
 * An image source as a data URL that decodes, and its natural size, once (a server can answer a
 * missing image with a page); and the sources that failed.
 */
interface Fetched {
  url: string;
  width: number;
  height: number;
}
const failed = new Set<string>();
const images = new Map<string, Promise<Fetched>>();
function imageUrl(url: string): Promise<Fetched> {
  let p = images.get(url);
  if (!p) {
    p = (url.startsWith("data:") ? Promise.resolve(url) : dataUrl(url))
      .then(async (data) => {
        const img = new Image();
        img.src = data;
        await img.decode();
        return { url: data, width: img.naturalWidth, height: img.naturalHeight };
      })
      .catch((e: unknown) => {
        failed.add(url);
        throw e;
      });
    images.set(url, p);
  }
  return p;
}

/** Whether an image source has been fetched for the pages and failed (its `<img>` is left out of them). */
export function imageMissing(src: string): boolean {
  return !src.startsWith("data:") && failed.has(absolute(src));
}

/** Fetches an image source for the pages (once): resolves whether it can be drawn. */
export function fetchImage(src: string): Promise<boolean> {
  return src.startsWith("data:")
    ? Promise.resolve(true)
    : imageUrl(absolute(src)).then(
        () => true,
        () => false,
      );
}

/** The natural size the pages draw an image source at (fetched and decoded once), or null when they leave it out. */
export function imageSize(src: string): Promise<{ width: number; height: number } | null> {
  return imageUrl(src.startsWith("data:") ? src : absolute(src)).then(
    ({ width, height }) => ({ width, height }),
    () => null,
  );
}

/** `@font-face` rules embedding `fonts`, which are also added to the document (for the page text and the paginator). */
async function fontRules(fonts: PageFont[]): Promise<string> {
  const rules = await Promise.all(
    fonts.map(async (f) => {
      try {
        const url = await dataUrl(absolute(f.url));
        const face = new FontFace(f.family, `url(${url})`, { weight: f.weight ?? "normal", style: f.style ?? "normal" });
        document.fonts.add(await face.load());
        return `@font-face { font-family: ${JSON.stringify(f.family)}; src: url(${url}); font-weight: ${f.weight ?? "normal"}; font-style: ${f.style ?? "normal"}; }`;
      } catch (e) {
        console.warn(`books3d: font ${f.family} could not be embedded`, e);
        return "";
      }
    }),
  );
  return rules.join("\n");
}

/**
 * Replaces each image's source with a data URL (an SVG image can't load anything). An image that
 * can't be fetched is left out altogether: an `<img>` without its source would draw the browser's
 * broken-image icon and its alt text on the page (the text over the page leaves it out too).
 */
async function embedImages(root: Element): Promise<void> {
  await Promise.all(
    [...root.querySelectorAll("img")].map(async (img) => {
      img.removeAttribute("srcset");
      img.removeAttribute("loading");
      const src = img.getAttribute("src");
      if (!src || src.startsWith("data:")) return;
      try {
        img.setAttribute("src", (await imageUrl(absolute(src))).url);
      } catch {
        img.remove();
      }
    }),
  );
}

/** A book's pages as images: `ink` is the text colour. */
export class PageRaster {
  readonly box: PageBox;
  private readonly css: Promise<string>;
  private warned = false;

  constructor(
    private readonly content: Content,
    ink: string,
  ) {
    this.box = pageBox(content.pageSize);
    const css = pageCss(this.box, ink, content.pageStyle);
    this.css = content.fonts.length ? fontRules(content.fonts).then((f) => `${f}\n${css}`) : Promise.resolve(css);
  }

  /** Page `n` (from 1) as a decoded image `width` × `height` pixels, or null if it is blank or fails. */
  async image(n: number, width: number, height: number): Promise<HTMLImageElement | null> {
    const html = this.content.pages?.[n - 1] ?? "";
    if (!html.trim()) return null;
    const { title, author } = this.content;
    const template = document.createElement("template");
    template.innerHTML = `<div><style></style>${pageMarkup(html, n, title, author, this.content.lang, this.content.dir)}</div>`;
    const root = template.content.firstElementChild;
    if (!root) return null;
    const style = root.querySelector("style");
    if (style) style.textContent = await this.css;
    await embedImages(root);
    // Laid out at the page's CSS size and scaled up to the image's by a transform: WebKit doesn't
    // scale a foreignObject's content by the SVG's viewBox.
    const k = width / this.box.width;
    root.setAttribute("style", `transform: scale(${k}); transform-origin: 0 0; width: ${this.box.width}px; height: ${this.box.height}px;`);
    const svg =
      `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">` +
      `<foreignObject x="0" y="0" width="${width}" height="${height}">${new XMLSerializer().serializeToString(root)}</foreignObject></svg>`;
    const img = new Image(width, height);
    img.decoding = "async";
    img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    try {
      await img.decode();
      return img;
    } catch (e) {
      if (!this.warned) console.warn(`books3d: page ${n} could not be drawn`, e);
      this.warned = true;
      return null;
    }
  }
}

/**
 * Canvases for each mip level of a `width` × `height` image, down to 16 pixels across. `cpu` keeps them
 * in memory rather than on the GPU, for reading their pixels back without waiting on the GPU.
 */
export function levelCanvases(width: number, height: number, cpu = false): HTMLCanvasElement[] {
  const out: HTMLCanvasElement[] = [];
  for (let l = 0; width >> l >= 16; l++) {
    const c = document.createElement("canvas");
    c.width = Math.max(1, width >> l);
    c.height = Math.max(1, height >> l);
    // The first context asked for decides how the canvas is kept.
    c.getContext("2d", { willReadFrequently: cpu });
    out.push(c);
  }
  return out;
}

/**
 * Draws `image` into the first canvas over `background`, then each smaller level from the one before:
 * levels `from` to `to` (all of them by default). Halving with the plain bilinear filter ("low") is
 * an exact 2×2 box filter, the mip filter, in Chromium, WebKit and Firefox alike, and the quickest
 * ("high" costs up to three times as long, and in WebKit strays from the box). `mirror` draws it
 * mirrored across, for a right-to-left book, which the engine draws mirrored.
 */
export function drawLevels(image: CanvasImageSource, levels: HTMLCanvasElement[], background: string, from = 0, to = levels.length, mirror = false): void {
  for (let l = from; l < to; l++) {
    const c = levels[l];
    const g = c.getContext("2d");
    if (!g) return;
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = l === 0 ? "high" : "low";
    if (l === 0) {
      g.fillStyle = background;
      g.fillRect(0, 0, c.width, c.height);
      if (mirror) g.setTransform(-1, 0, 0, 1, c.width, 0);
      g.drawImage(image, 0, 0, c.width, c.height);
      g.setTransform(1, 0, 0, 1, 0, 0);
    } else {
      g.drawImage(levels[l - 1], 0, 0, c.width, c.height);
    }
  }
}

/** A layer of the cover store, its regions (book.wgsl's FRONT_W, SPINE_X, SPINE_W). */
export const COVER_SIZE = 512;
const FRONT = 0.65625 * COVER_SIZE;
const SPINE_X = 0.75 * COVER_SIZE;
const SPINE_W = 0.25 * COVER_SIZE;

/** Words in lines no wider than `max` at the context's font. */
function wrap(g: CanvasRenderingContext2D, text: string, max: number): string[] {
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const next = line ? `${line} ${word}` : word;
    if (line && g.measureText(next).width > max) {
      lines.push(line);
      line = word;
    } else line = next;
  }
  if (line) lines.push(line);
  return lines;
}

/** The largest size from `start` down at which `text` fits `max` wide in at most `rows` lines. */
function fit(
  g: CanvasRenderingContext2D,
  text: string,
  start: number,
  max: number,
  rows: number,
  font: (px: number) => string,
): { px: number; lines: string[] } {
  for (let px = start; ; px *= 0.92) {
    g.font = font(px);
    const lines = wrap(g, text, max);
    if (px < 6 || (lines.length <= rows && lines.every((l) => g.measureText(l).width <= max))) return { px, lines };
  }
}

/**
 * A cover's foil mask (white on black, in red): on the left the front board, the title in spaced
 * capitals in its upper third over a rule and the author toward the foot; on the right the spine,
 * the title running down it from the head (letters' tops toward the front board) and the author at
 * the foot. `spineAspect` is the spine's width over its height, so the letters aren't stretched. A
 * right-to-left book's (`rtl`) is drawn with each region mirrored across, as the engine draws the
 * book mirrored, and its letters unspaced (spacing breaks the joins of a cursive script); on the
 * spine its letters' tops come out toward the back board, so the spine reads as a left-to-right one's.
 */
export function drawCover(c: HTMLCanvasElement, title: string, author: string, spineAspect: number, rtl = false): void {
  const g = c.getContext("2d");
  if (!g) return;
  const S = COVER_SIZE;
  g.fillStyle = "#000";
  g.fillRect(0, 0, c.width, c.height);
  g.fillStyle = "#fff";
  g.strokeStyle = "#fff";
  g.textAlign = "center";
  g.textBaseline = "alphabetic";
  const spaced = (px: number, weight = "600") => `${weight} ${px}px ${SERIF}`;
  if ("letterSpacing" in g) g.letterSpacing = rtl ? "0px" : "0.08em";
  g.direction = rtl ? "rtl" : "inherit";
  // The front board.
  g.save();
  if (rtl) g.setTransform(-1, 0, 0, 1, FRONT, 0);
  const t = fit(g, title.toUpperCase(), S * 0.075, FRONT * 0.72, 4, (px) => spaced(px));
  const lead = t.px * 1.25;
  let y = S * 0.25;
  for (const line of t.lines) {
    g.fillText(line, FRONT / 2, y);
    y += lead;
  }
  g.lineWidth = Math.max(1.5, S * 0.004);
  g.beginPath();
  g.moveTo(FRONT * 0.4, y - lead * 0.35);
  g.lineTo(FRONT * 0.6, y - lead * 0.35);
  g.stroke();
  if (author) {
    const a = fit(g, author.toUpperCase(), S * 0.032, FRONT * 0.72, 2, (px) => spaced(px, "500"));
    a.lines.forEach((line, i) => g.fillText(line, FRONT / 2, S * 0.82 + i * a.px * 1.3));
  }
  g.restore();
  // The spine, drawn in its own proportions and squeezed into its region.
  const across = Math.max(8, spineAspect * S);
  g.save();
  g.translate(SPINE_X, 0);
  if (rtl) g.transform(-1, 0, 0, 1, SPINE_W, 0);
  g.scale(SPINE_W / across, 1);
  g.translate(across / 2, 0);
  g.rotate(Math.PI / 2);
  g.textBaseline = "middle";
  const room = author ? 0.62 : 0.8;
  const st = fit(g, title.toUpperCase(), across * 0.42, S * room, 1, (px) => spaced(px));
  g.fillText(st.lines[0] ?? "", S * (author ? 0.38 : 0.5), 0);
  if (author) {
    const surname = author.split(/\s+/).pop() ?? author;
    const sa = fit(g, surname.toUpperCase(), across * 0.3, S * 0.2, 1, (px) => spaced(px, "500"));
    g.fillText(sa.lines[0] ?? "", S * 0.86, 0);
  }
  g.restore();
}
