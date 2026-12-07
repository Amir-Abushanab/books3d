import { describe, expect, it } from "vitest";
import file from "../../public/analects/pg23839.txt?raw";
import { bare, CHAPTERS, FILLS, parseAnalects, PIANS, PUNCTUATION } from "./data.ts";
import { CHARS, COLUMNS, geometry, layOut, numeral, pageHtml, styleOf } from "./pages.ts";

const pians = parseAnalects(file);

describe("the Analects' text", () => {
  it("is the eBook's 20 books and their chapters, its licence with it", () => {
    expect(pians.length).toBe(PIANS);
    expect(pians.map((p) => p.title).slice(0, 2)).toEqual(["學而第一", "為政第二"]);
    expect(pians.at(-1)?.title).toBe("堯曰第二十");
    expect(pians.reduce((n, p) => n + p.chapters.length, 0)).toBe(CHAPTERS);
    expect(pians[0]?.chapters[0]).toBe("子曰：「學而時習之，不亦說乎？有朋自遠方來，不亦樂乎？人不知而不慍，不亦君子乎？」");
    expect(file).toContain("Project Gutenberg License");
  });

  it("reads as the eBook writes it: only the chapters on one line split and the missing characters filled", () => {
    const start = file.indexOf("\n", file.indexOf("*** START OF THE PROJECT GUTENBERG EBOOK"));
    const lines = file
      .slice(start, file.indexOf("*** END OF THE PROJECT GUTENBERG EBOOK"))
      .split("\n")
      .map((l) => /^\d+\. (.+)$/.exec(l.trim())?.[1])
      .filter((l) => l !== undefined);
    const read = pians.flatMap((p) => p.chapters).join("");
    const filled = FILLS.reduce((t, [before, missing]) => t.replaceAll(`${before} `, before + missing), lines.join(""));
    expect(read).toBe(filled.replace(/ ?\d+\. ?/g, ""));
    // Seven characters filled in, and nothing but Han characters and punctuation left.
    expect([...read.matchAll(/[櫝槨蒞鼗]/g)].length - [...lines.join("").matchAll(/[櫝槨蒞鼗]/g)].length).toBe(7);
    for (const c of pians.flatMap((p) => p.chapters)) expect(bare(c)).toMatch(/^\p{Script=Han}+$/u);
    expect(bare("子曰：「學而時習之，不亦說乎？」")).toBe("子曰學而時習之不亦說乎");
    expect("，。".replace(PUNCTUATION, "")).toBe("");
  });
});

describe("the Analects' pages", () => {
  const pages = layOut(pians);

  it("hold nine columns of at most seventeen characters, every chapter from the top of a column", () => {
    for (const p of pages) {
      const cols = p.runs.reduce((n, r) => n + (r.kind === "text" ? Math.ceil(r.text.length / CHARS) : 1), 0);
      expect(cols).toBeLessThanOrEqual(COLUMNS);
    }
    // Every character of the text, in order, the punctuation left out.
    const text = pages.flatMap((p) => p.runs.filter((r) => r.kind === "text").map((r) => r.text)).join("");
    expect(text).toBe(pians.flatMap((p) => p.chapters.map(bare)).join(""));
    expect(pages.length % 2).toBe(0);
  });

  it("start each of its ten parts on a new leaf's front, numbering the leaves of each from one", () => {
    const starts = pages.filter((p) => p.runs[0]?.kind === "part");
    expect(starts.map((p) => p.runs[0]?.text)).toEqual(Array.from({ length: 10 }, (_, i) => `論語卷第${numeral(i + 1)}`));
    for (const p of starts) expect([p.side, p.leaf]).toEqual(["a", 1]);
    expect(pages.filter((p) => p.runs.some((r) => r.kind === "book")).length).toBe(PIANS);
    // A leaf's two pages are the two halves of one block: the same part and number.
    for (let i = 0; i < pages.length; i += 2) {
      expect([pages[i]?.side, pages[i + 1]?.side]).toEqual(["a", "b"]);
      expect(pages[i + 1]?.leaf).toBe(pages[i]?.leaf);
    }
  });

  it("number leaves in Chinese numerals and carry the centre strip's half at the fold", () => {
    expect([1, 9, 10, 12, 20, 21, 35].map(numeral)).toEqual(["一", "九", "十", "十二", "二十", "二十一", "三十五"]);
    const first = pages[0];
    if (!first) throw new Error("no pages");
    expect(pageHtml(first)).toContain('<div class="z-v" aria-hidden="true">論語卷一<b>一</b></div>');
    const g = geometry(528, 0.63);
    expect(g.half * 2).toBeLessThan(g.cw * 1.3);
    expect(styleOf(g)).toContain("writing-mode: vertical-rl");
  });
});
