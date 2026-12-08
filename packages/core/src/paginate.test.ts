// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { pageBox, pageCss, pageMarkup } from "./page.ts";
import { paginate, paginateAsync } from "./paginate.ts";

// The page images' image fetch: every image is 800 × 600 at its natural size, but "gone.png", which can't be fetched.
vi.mock("./raster.ts", () => ({
  imageSize: (src: string) => Promise.resolve(src.endsWith("gone.png") ? null : { width: 800, height: 600 }),
}));

// happy-dom doesn't lay anything out: a stand-in layout puts each block of the type block under the
// one before, CHARS characters to a line (a heading takes two lines more), from the block's top at 0.
const box = pageBox();
const CHARS = 60;
const LINES = Math.floor(box.blockHeight / box.lead);
// An image takes the lines its height covers at the type block's width (as `max-width: 100%; height: auto`
// does), from its width and height attributes; without them, or left out, none.
const imageLines = (el: Element) =>
  [...(el.tagName === "IMG" ? [el] : []), ...el.querySelectorAll("img")].reduce((n, img) => {
    const w = Number(img.getAttribute("width"));
    const h = Number(img.getAttribute("height"));
    if (!w || !h || img.hasAttribute("data-b3-gone")) return n;
    return n + Math.ceil((h * Math.min(1, box.blockWidth / w)) / box.lead);
  }, 0);
const lines = (el: Element) =>
  (el.tagName === "IMG" ? 0 : Math.max(1, Math.ceil((el.textContent ?? "").length / CHARS))) + (/^H[1-6]$/.test(el.tagName) ? 2 : 0) + imageLines(el);
let real: typeof Element.prototype.getBoundingClientRect;

beforeEach(() => {
  real = Element.prototype.getBoundingClientRect;
  Element.prototype.getBoundingClientRect = function (this: Element) {
    if (this.classList.contains("b3-body")) return new DOMRect(0, 0, box.blockWidth, box.blockHeight);
    let bottom = lines(this) * box.lead;
    for (let e = this.previousElementSibling; e; e = e.previousElementSibling) bottom += lines(e) * box.lead;
    return new DOMRect(0, bottom - lines(this) * box.lead, box.blockWidth, lines(this) * box.lead);
  };
});
afterEach(() => {
  Element.prototype.getBoundingClientRect = real;
});

const words = (n: number, from = 0) => Array.from({ length: n }, (_, i) => `w${from + i}`).join(" ");
const text = (pages: string[]) =>
  pages
    .map((p) => {
      const t = document.createElement("template");
      t.innerHTML = p;
      return [...t.content.children].map((e) => e.textContent).join(" ");
    })
    .join(" ")
    .split(/\s+/)
    .filter(Boolean);
const totalLines = (html: string) => {
  const t = document.createElement("template");
  t.innerHTML = html;
  return [...t.content.children].reduce((n, e) => n + lines(e), 0);
};

describe("paginate", () => {
  it("fills each page and loses or repeats no word", () => {
    const paras = Array.from({ length: 40 }, (_, i) => `<p>${words(20 + ((i * 37) % 90), i * 1000)}</p>`).join("");
    const pages = paginate(paras);
    expect(pages.length).toBeGreaterThan(3);
    expect(text(pages)).toEqual(text([paras]));
    for (const p of pages) expect(totalLines(p)).toBeLessThanOrEqual(LINES);
    // Every page but the last is full to within a line.
    for (const p of pages.slice(0, -1)) expect(totalLines(p)).toBeGreaterThanOrEqual(LINES - 1);
  });

  it("splits a paragraph between words, keeping its inline markup, and marks the continuation", () => {
    const long = `<p>${words(LINES * 12)} <em>${words(30, 9000)}</em> ${words(200, 5000)}</p>`;
    const pages = paginate(long);
    expect(pages.length).toBeGreaterThan(1);
    expect(pages[0]).not.toContain("b3-cont");
    expect(pages[1]).toMatch(/^<p class="b3-cont">/);
    expect(text(pages)).toEqual(text([long]));
    expect(pages.join("").match(/<em>/g)?.length).toBeGreaterThanOrEqual(1);
  });

  it("doesn't leave a heading at the foot of a page", () => {
    // Text to three lines from the foot, a heading that fills them, and its paragraph.
    const html = `<p>${"abcd ".repeat(((LINES - 3) * CHARS) / 5).trim()}</p><h2>Chapter</h2><p>${words(30, 100)}</p>`;
    const pages = paginate(html);
    expect(pages[0]).not.toContain("<h2>");
    expect(pages[1]).toMatch(/^<h2>/);
  });

  it("carries a heading that fits at the foot over with its paragraph, when none of the paragraph does", () => {
    // Text to four lines from the foot, a heading of three, and a paragraph whose first line doesn't fit.
    const html = `<p>${"abcd ".repeat(((LINES - 4) * CHARS) / 5).trim()}</p><h2>Chapter</h2><p>${words(30, 100)}</p>`;
    const pages = paginate(html);
    expect(pages[0]).not.toContain("<h2>");
    expect(pages[1]).toMatch(/^<h2>Chapter<\/h2><p>/);
  });

  it("starts a block on a new page, or a right-hand one, when its style says so", () => {
    const html = `<p>one</p><h2 style="break-before: right">I</h2><p>two</p><h2 style="break-before: page">II</h2><p>three</p>`;
    const pages = paginate(html);
    // Page 1 "one", page 2 blank, page 3 (a recto) "I", page 4 "II".
    expect(pages).toHaveLength(4);
    expect(pages[1]).toBe("");
    expect(pages[2]).toContain(">I</h2>");
    expect(pages[3]).toContain(">II</h2>");
  });

  it("takes the right-hand page for a verso in a right-to-left book", () => {
    const html = `<p>one</p><h2 style="break-before: right">I</h2><p>two</p><h2 style="break-before: left">II</h2><p>three</p>`;
    // Page 1 (a recto, on the left) "one"; "I" on the right-hand page, the verso 2; "II" on the left, the recto 3.
    const pages = paginate(html, { dir: "rtl" });
    expect(pages[1]).toContain(">I</h2>");
    expect(pages[2]).toContain(">II</h2>");
  });

  it("wraps loose text in paragraphs and leaves nothing behind in the document", () => {
    const before = document.body.childElementCount;
    expect(paginate("Just some words")).toEqual(["<p>Just some words</p>"]);
    expect(document.body.childElementCount).toBe(before);
  });

  it("puts a block too big for any page on a page of its own", () => {
    const pages = paginate(`<p>a</p><div>${"x".repeat(CHARS * LINES * 2)}</div><p>b</p>`);
    expect(pages).toHaveLength(3);
  });
});

describe("hyphenation", () => {
  it("measures in the book's language, as the page images are drawn", () => {
    const seen: string[] = [];
    const real = getComputedStyle;
    globalThis.getComputedStyle = ((el: Element) => {
      seen.push(el.closest(".b3-page")?.getAttribute("lang") ?? "");
      return real(el);
    }) as typeof getComputedStyle;
    try {
      paginate("<p>one</p>", { lang: "de" });
    } finally {
      globalThis.getComputedStyle = real;
    }
    expect(seen).toContain("de");
    expect(pageMarkup("<p>x</p>", 1, "", "", "fr")).toContain('lang="fr"');
    expect(pageCss(pageBox(), "#000")).toMatch(/\.b3-body \{ -webkit-hyphens: auto; hyphens: auto; \}/);
  });
});

describe("paginateAsync", () => {
  beforeEach(() => {
    Object.defineProperty(document, "fonts", { value: { ready: Promise.resolve() }, configurable: true });
  });

  // Text that fills all but four lines of a page, an image without a size (taller than that at the
  // type block's width), and the rest.
  const html = () => `<p>${"abcd ".repeat(((LINES - 4) * CHARS) / 5).trim()}</p><img src="pic.png" alt=""><p>${words(40, 500)}</p>`;
  const tall = Math.ceil((600 * Math.min(1, box.blockWidth / 800)) / box.lead);

  it("measures an image without a size at the size the page images draw it, so nothing runs off the page", async () => {
    expect(tall).toBeGreaterThan(4);
    // Measured before it loads, the image takes no room and the page holds more than it can.
    const sync = paginate(html());
    expect(sync[0]).toContain("<img");
    const pages = await paginateAsync(html());
    for (const p of pages) expect(totalLines(p)).toBeLessThanOrEqual(LINES);
    // The image doesn't fit under the text: it opens the next page, with what follows.
    expect(pages[0]).not.toContain("<img");
    expect(pages[1]).toMatch(/^<img/);
    expect(text(pages)).toEqual(text([html()]));
  });

  it("gives back the HTML as written, without the sizes it measured with", async () => {
    const pages = await paginateAsync(`<p>one</p><img src="pic.png" alt="a picture"><img src="b.png" width="400" alt=""><p>two</p>`);
    const out = pages.join("");
    expect(out).toContain('<img src="pic.png" alt="a picture">');
    expect(out).toContain('<img src="b.png" width="400" alt="">');
    expect(out).not.toMatch(/data-b3|height=/);
  });

  it("measures an image the page images leave out as taking no room", async () => {
    const pages = await paginateAsync(`<p>${"abcd ".repeat(((LINES - 4) * CHARS) / 5).trim()}</p><img src="gone.png" width="800" height="600"><p>end</p>`);
    expect(pages).toHaveLength(1);
    expect(pages[0]).toContain('<img src="gone.png" width="800" height="600">');
  });
});
