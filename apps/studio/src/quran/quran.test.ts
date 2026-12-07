import { describe, expect, it } from "vitest";
import meta from "../../public/quran/quran-data.js?raw";
import file from "../../public/quran/quran-uthmani.txt?raw";
import { AYAT, PAGES, parseText, quranFrom, SURAS } from "./data.ts";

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
