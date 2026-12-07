import { describe, expect, it } from "vitest";
import { PAGES } from "./book1.ts";
import { geometry, order, pageHtml } from "./pages.ts";
import { bounds, INK, plateSvg, textHtml, textLine } from "./render.ts";
import type { Block, Plate } from "./types.ts";

/** A block's words, as printed. */
const words = (b: Block): string[] => ("text" in b ? [b.text] : "lines" in b ? b.lines : []);
const tokens = (text: string) => [...text.matchAll(/\{([^}]*)\}/g)].map((m) => m[1] ?? "");

describe("Byrne's Euclid, Book I", () => {
  it("has the definitions, postulates and axioms, Propositions I to XII, and XLVI and XLVII", () => {
    expect(PAGES.map((p) => p.folio)).toEqual([
      "xviii",
      "xix",
      "xx",
      "xxi",
      "xxii",
      "xxiii",
      "B",
      "2",
      "3",
      "4",
      "5",
      "6",
      "7",
      "8",
      "9",
      "10",
      "11",
      "12",
      "47",
      "48",
      "49",
    ]);
    const text = PAGES.flatMap((p) => p.body.flatMap(words)).join("\n");
    for (const n of ["DEFINITIONS.", "POSTULATES.", "AXIOMS.", "XXXV."]) expect(text).toContain(n);
    // The long s as printed.
    expect(text).toContain("ſtraight");
  });

  it("names only elements its plates have, in every symbol, figure and line", () => {
    for (const p of PAGES) {
      const ids = new Set(Object.values(p.plates).flatMap((pl) => pl.els.map((e) => e.id)));
      for (const b of p.body) {
        if (b.k === "fig") expect(p.plates[b.plate], `${p.folio}: ${b.plate}`).toBeDefined();
        if (!("text" in b)) continue;
        for (const t of tokens(b.text)) {
          const body = t.split("@")[0] ?? "";
          if (body.startsWith("=")) continue;
          for (const id of body
            .replace(/^~/, "")
            .split(/[\s+]+/)
            .filter(Boolean))
            expect(ids.has(id), `${p.folio}: {${t}}`).toBe(true);
        }
      }
      for (const pl of Object.values(p.plates))
        for (const e of pl.els) {
          const names = "line" in e ? e.line : "circle" in e ? e.circle : "arc" in e ? e.arc : "angle" in e ? e.angle : "fill" in e ? e.fill : [e.dot];
          for (const n of names) expect(pl.pts[n], `${p.folio}: ${e.id} ${n}`).toBeDefined();
        }
    }
  });

  it("draws every line of text with its symbols as SVG and no token left over", () => {
    for (const p of PAGES)
      for (const b of p.body)
        if ("text" in b) {
          const html = textHtml(b.text, p.plates);
          expect(html).not.toMatch(/[{}]/);
          expect((html.match(/<svg/g) ?? []).length).toBeGreaterThanOrEqual(tokens(b.text).length);
        }
  });

  it("draws a plate's elements at their size, its box round the shown ones", () => {
    const plate: Plate = {
      pts: { A: [0, 0], B: [10, 0], C: [5, -8] },
      els: [
        { id: "AB", line: ["A", "B"], c: "k" },
        { id: "c", circle: ["A", "B"], c: "b" },
        { id: "h", line: ["B", "C"], c: "r", hide: true },
      ],
    };
    const { svg, box } = plateSvg(plate, 2);
    expect(box[0]).toBeCloseTo(-10.62);
    expect(box[2]).toBeCloseTo(10.62);
    expect(svg).toContain('stroke="#1d1d1b"');
    expect(svg).not.toContain("#e4533a");
    expect(bounds(plate, [plate.els[2] as Plate["els"][number]], 0)).toEqual([5, -8, 10, 0]);
    // A lone line is a level bar; a sum of lines one bar of their colours; signs drawn.
    expect(textHtml("{AB} = {AB+h} ∴", { f: plate })).toMatch(/^<svg[^>]*><path d="M0 0.16H2.3"/);
    // A word holding a symbol and its punctuation stays whole.
    expect(textLine("the line ({AB}), and", { f: plate })).toMatch(/^the line <span class="y-nw">\(<svg[\s\S]*\),<\/span> and$/);
    expect(Object.values(INK)).toEqual(["#e4533a", "#f0b53a", "#24528f", "#1d1d1b"]);
  });

  it("lays the pages on their own sides: half-title and title on rectos, odd folios on rectos, a blank facing page 1", () => {
    const pages = order(PAGES);
    expect(pages.length % 2).toBe(0);
    expect(pages[0]?.html).toBe("half");
    expect(pages[2]?.html).toBe("title");
    pages.forEach(({ page }, i) => {
      if (!page?.folio || page.folioAt === "foot") return;
      const roman = { xviii: 18, xix: 19, xx: 20, xxi: 21, xxii: 22, xxiii: 23 }[page.folio];
      expect((roman ?? Number(page.folio)) % 2, page.folio).toBe((i + 1) % 2);
    });
    const one = pages.findIndex(({ page }) => page?.folio === "B");
    expect(one % 2).toBe(0);
    expect(pages[one - 1]?.page).toBeNull();
    const first = PAGES.find((p) => p.folio === "B");
    if (first) expect(pageHtml(first, geometry(528, 0.78), true)).toContain('class="y-euclid">Euclid.</p>');
  });
});
