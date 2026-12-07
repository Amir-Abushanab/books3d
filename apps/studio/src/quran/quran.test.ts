import { describe, expect, it } from "vitest";
import meta from "../../public/quran/quran-data.js?raw";
import file from "../../public/quran/quran-uthmani.txt?raw";
import { AYAT, PAGES, parseText, quranFrom, SURAS } from "./data.ts";
import { breakLines, buildBook } from "./pages.ts";

const quran = quranFrom(file, meta);

describe("the Quran's data", () => {
  it("is Tanzil's text whole: 114 suras, 6236 ayat, its copyright block kept", () => {
    const text = parseText(file);
    expect(text.length).toBe(SURAS);
    expect(text.flat().length).toBe(AYAT);
    expect(file).toContain("PLEASE DO NOT REMOVE OR CHANGE THIS COPYRIGHT BLOCK");
    expect(file).toContain("Tanzil Quran Text (Uthmani, Version 1.1)");
  });

  it("reads back byte for byte: the ayat as parsed are the file's lines", () => {
    const lines = quran.text.flatMap((sura, s) => sura.map((t, a) => `${s + 1}|${a + 1}|${t}`));
    expect(file.startsWith(`${lines.join("\n")}\n`)).toBe(true);
  });

  it("has the metadata's 604 pages, 30 juz', 240 hizb quarters and 15 sajdas", () => {
    expect(quran.pages.length).toBe(PAGES);
    expect(quran.pages.slice(0, 3)).toEqual([
      [1, 1],
      [2, 1],
      [2, 6],
    ]);
    expect(quran.pages.at(-1)).toEqual([112, 1]);
    expect(quran.juz.length).toBe(30);
    expect(quran.quarters.length).toBe(240);
    expect(quran.sajdas.length).toBe(15);
    expect(quran.suras[1]).toEqual({ name: "البقرة", ayat: 286, meccan: false });
  });
});

describe("breakLines", () => {
  it("makes the longest line as short as it can be, then evens the lines", () => {
    const { starts, longest } = breakLines([3, 3, 3, 3, 3, 3], 1, 3);
    expect(starts).toEqual([0, 2, 4]);
    expect(longest).toBeCloseTo(7, 1);
  });

  it("gives no line more than it has words", () => {
    expect(breakLines([5], 1, 4).starts).toEqual([0]);
  });
});

describe("the book", () => {
  // Words measured by their length: enough to lay the pages out without a browser.
  const book = buildBook(quran, (s) => s.length * 50);
  const decode = (s: string) =>
    s
      .replace(/&lt;/g, "<")
      .replace(/&gt;/g, ">")
      .replace(/&quot;/g, '"')
      .replace(/&amp;/g, "&");
  /** A page's lines of text (text lines and basmalas), its ayah numbers taken out. */
  const lines = (page: string) =>
    [...page.matchAll(/<div class="q-(?:ln|bs)">(.*?)<\/div>/g)].map((m) => decode((m[1] ?? "").replace(/ ?<span class="q-e">[^<]*<\/span>/g, "")));

  it("has a title page, the 604 pages and two of index", () => {
    expect(book.pages.length).toBe(1 + PAGES + 2);
  });

  it("sets the text word for word, in order, with only the spaces between lines left out", () => {
    const set = book.pages
      .slice(1, 1 + PAGES)
      .flatMap(lines)
      .join(" ");
    expect(set).toBe(quran.text.flat().join(" "));
  });

  it("gives every page 15 lines (the opening two their panel's 7), ending each at the ayah Tanzil's page list does", () => {
    const digits = (n: number) => String(n).replace(/\d/g, (d) => "٠١٢٣٤٥٦٧٨٩"[Number(d)] ?? d);
    book.pages.slice(1, 1 + PAGES).forEach((page, i) => {
      const rows = page.match(/<div class="q-(?:ln|bs|h)">/g)?.length ?? 0;
      expect(rows, `page ${i + 1}`).toBe(i < 2 ? 7 : 15);
      // Its ayat: from where it starts to before where the next page does.
      const [s0, a0] = quran.pages[i] ?? [0, 0];
      const [s1, a1] = quran.pages[i + 1] ?? [SURAS + 1, 1];
      const want: string[] = [];
      for (let s = s0, a = a0; s < s1 || (s === s1 && a < a1);) {
        want.push(`\u06DD${digits(a)}`);
        if (a < (quran.suras[s - 1]?.ayat ?? 0)) a++;
        else [s, a] = [s + 1, 1];
      }
      const ends = [...page.matchAll(/<span class="q-e">([^<]*)<\/span>/g)].map((m) => m[1]);
      expect(ends, `page ${i + 1}`).toEqual(want);
    });
  });
});
