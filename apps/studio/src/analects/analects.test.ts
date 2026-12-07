import { describe, expect, it } from "vitest";
import file from "../../public/analects/pg23839.txt?raw";
import { bare, CHAPTERS, FILLS, parseAnalects, PIANS, PUNCTUATION } from "./data.ts";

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
