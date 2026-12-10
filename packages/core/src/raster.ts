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

/** How long a page with pictures waits after its first draw, for WebKit to decode them (it takes about 50 ms). */
const PICTURE_MS = 150;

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

  /** Whether page `n` (from 1) may lay gold: its markup or the page stylesheet paints with `var(--gold)`. */
  gilt(n: number): boolean {
    return `${this.content.pageStyle ?? ""}${this.content.pages?.[n - 1] ?? ""}`.includes("--gold");
  }

  /**
   * Page `n` (from 1) as a decoded image `width` × `height` pixels, or null if it is blank or fails;
   * with `gold`, its gold (whatever is painted `var(--gold)`) in that colour.
   */
  async image(n: number, width: number, height: number, gold?: string): Promise<HTMLImageElement | null> {
    const html = this.content.pages?.[n - 1] ?? "";
    if (!html.trim()) return null;
    const { title, author } = this.content;
    const template = document.createElement("template");
    template.innerHTML = `<div><style></style>${pageMarkup(html, n, title, author, this.content.lang, this.content.dir)}</div>`;
    const root = template.content.firstElementChild;
    if (!root) return null;
    const style = root.querySelector("style");
    if (style) style.textContent = (await this.css) + (gold ? `\n.b3-page { --gold: ${gold}; }` : "");
    // Laid out at the page's CSS size and scaled up to the image's by a transform: WebKit doesn't
    // scale a foreignObject's content by the SVG's viewBox.
    const k = width / this.box.width;
    root.setAttribute("style", `transform: scale(${k}); transform-origin: 0 0; width: ${this.box.width}px; height: ${this.box.height}px;`);
    return this.decoded(root, width, height, n);
  }

  /**
   * Pages `pages` (from 1) drawn small on one image, `cols` across, each in a cell `width` × `height`
   * pixels, laid out in it as `image` lays a page out: one decode for the lot (the stylesheet and the
   * fonts in it are read once), for the store's atlas of small copies. Their gold is in its own colour.
   * Null if it fails.
   */
  async sheet(pages: number[], width: number, height: number, cols: number): Promise<HTMLImageElement | null> {
    const { title, author, lang, dir } = this.content;
    const k = width / this.box.width;
    const cells = pages.map(
      (n, i) =>
        `<div style="position:absolute;left:${(i % cols) * width}px;top:${Math.floor(i / cols) * height}px;width:${width}px;height:${height}px;overflow:hidden">` +
        `<div style="transform:scale(${k});transform-origin:0 0;width:${this.box.width}px;height:${this.box.height}px">` +
        `${pageMarkup(this.content.pages?.[n - 1] ?? "", n, title, author, lang, dir)}</div></div>`,
    );
    const [w, h] = [cols * width, Math.ceil(pages.length / cols) * height];
    const template = document.createElement("template");
    template.innerHTML = `<div style="position:relative;width:${w}px;height:${h}px"><style></style>${cells.join("")}</div>`;
    const root = template.content.firstElementChild;
    if (!root) return null;
    const style = root.querySelector("style");
    if (style) style.textContent = `${await this.css}\n.b3-page { --gold: rgb(${GOLD.join(",")}); }`;
    return this.decoded(root, w, h, pages[0]);
  }

  /** `root` (a page, or a sheet of them) as a decoded image `width` × `height` pixels, its pictures embedded. */
  private async decoded(root: Element, width: number, height: number, n: number): Promise<HTMLImageElement | null> {
    await embedImages(root);
    const svg =
      `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">` +
      `<foreignObject x="0" y="0" width="${width}" height="${height}">${new XMLSerializer().serializeToString(root)}</foreignObject></svg>`;
    const img = new Image(width, height);
    img.decoding = "async";
    img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    try {
      await img.decode();
      // WebKit decodes a large picture inside a page image only once the page image is first drawn,
      // after it says it is ready, and draws it blank till then: draw it once, small, and give it a
      // moment.
      if (root.querySelector("img")) {
        document.createElement("canvas").getContext("2d")?.drawImage(img, 0, 0, 1, 1);
        await new Promise((resolve) => setTimeout(resolve, PICTURE_MS));
      }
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

/** Gold's colour in a page image (sRGB), under the shine the engine gives it. */
const GOLD = [214, 168, 80];

/** A page image's mip level as pixels: RGB, and alpha 255 less the gold laid there. */
export interface Pixels {
  width: number;
  height: number;
  data: Uint8ClampedArray;
}

/**
 * A gilt page's mip levels from its image drawn twice, its gold black (`dark`) and white (`light`): the
 * difference is how much gold covers each pixel (exactly, edges and all), which goes in the alpha
 * (255 less it) while the colour is the dark drawing with gold's colour laid in, down to 16 pixels
 * across, each level the 2×2 box of the one before (as the canvases' halving is). Null when no gold
 * shows (the page is drawn as any other).
 */
export function giltLevels(dark: Uint8ClampedArray, light: Uint8ClampedArray, width: number, height: number): Pixels[] | null {
  const data = new Uint8ClampedArray(dark.length);
  let any = false;
  for (let i = 0; i < data.length; i += 4) {
    // Under 1% of gold is rounding.
    const g = light[i + 1] - dark[i + 1];
    const c = g > 2 ? g : 0;
    if (c) any = true;
    for (let k = 0; k < 3; k++) data[i + k] = dark[i + k] + (c * GOLD[k]) / 255;
    data[i + 3] = 255 - c;
  }
  if (!any) return null;
  const out: Pixels[] = [{ width, height, data }];
  for (let w = width >> 1, h = height >> 1; w >= 16; w >>= 1, h >>= 1) {
    const prev = out[out.length - 1];
    const next = new Uint8ClampedArray(w * h * 4);
    const pw = prev.width;
    const ph = prev.height;
    for (let y = 0; y < h; y++) {
      const y0 = Math.min(2 * y, ph - 1) * pw;
      const y1 = Math.min(2 * y + 1, ph - 1) * pw;
      for (let x = 0; x < w; x++) {
        const x0 = Math.min(2 * x, pw - 1);
        const x1 = Math.min(2 * x + 1, pw - 1);
        for (let k = 0; k < 4; k++) {
          const p = prev.data;
          next[(y * w + x) * 4 + k] = (p[(y0 + x0) * 4 + k] + p[(y0 + x1) * 4 + k] + p[(y1 + x0) * 4 + k] + p[(y1 + x1) * 4 + k] + 2) >> 2;
        }
      }
    }
    out.push({ width: w, height: h, data: next });
  }
  return out;
}
