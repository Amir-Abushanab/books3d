/**
 * Pages drawn into images for the 3D book (covers: covers.ts). A page is its HTML in an SVG
 * `<foreignObject>` (with the page stylesheet inlined, fonts and images embedded as data URLs, since
 * an SVG image reaches nothing outside itself), decoded as an image from a data URL (which leaves the
 * canvas untainted in Chrome, Safari and Firefox) and drawn onto canvases, one per mip level.
 */

import type { Content, PageFont } from "./content.ts";
import { pageBox, pageCss, pageMarkup, type PageBox } from "./page.ts";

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
    this.box = pageBox(content.pageSize, content.aspect);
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
export function drawLevels(
  image: CanvasImageSource,
  levels: HTMLCanvasElement[],
  background: string,
  from = 0,
  to = levels.length,
  mirror = false,
  top = false,
): void {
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
      if (top) {
        // A top-bound page, turned a quarter (anticlockwise) into the engine's: its top along the
        // spine, its right along the head.
        g.setTransform(0, -c.height, c.width, 0, 0, c.height);
        g.drawImage(image, 0, 0, 1, 1);
      } else g.drawImage(image, 0, 0, c.width, c.height);
      g.setTransform(1, 0, 0, 1, 0, 0);
    } else {
      g.drawImage(levels[l - 1], 0, 0, c.width, c.height);
    }
  }
}
