import { describe, expect, it } from "vitest";
import { letter, romanDay, roman } from "./pages.ts";
import { bar, painted, rinceaux } from "./ornament.ts";
import * as T from "./text.ts";

describe("the Book of Hours' calendar", () => {
  it("counts the Roman days to the Nones, the Ides and the next Kalends", () => {
    const jan = Array.from({ length: 31 }, (_, d) => romanDay(0, d + 1));
    expect(jan.slice(0, 6)).toEqual(["Kl", "iiii no", "iii no", "ii no", "Nonas", "viii id"]);
    expect(jan[12]).toBe("Idus");
    expect(jan[13]).toBe("xix kl");
    expect(jan[30]).toBe("ii kl");
    // March, May, July and October have their Nones on the 7th and Ides on the 15th.
    expect(romanDay(2, 7)).toBe("Nonas");
    expect(romanDay(2, 15)).toBe("Idus");
    expect(romanDay(1, 14)).toBe("xvi kl");
  });

  it("gives the dominical letters from A on the 1st of January", () => {
    expect([0, 1, 6, 7, 364].map(letter)).toEqual(["A", "b", "g", "A", "A"]);
    expect(roman(94)).toBe("xciiii");
    expect(roman(128)).toBe("cxxviii");
  });
});

describe("the Book of Hours' text and ornament", () => {
  it("has the Gospel lesson, the psalms and hymns, with psalm titles left out", () => {
    expect(T.gospel).toHaveLength(14);
    expect(T.gospel[0]).toBe("In principio erat Verbum, et Verbum erat apud Deum, et Deus erat Verbum.");
    expect(T.ps94[0].startsWith("Venite, exsultemus Domino")).toBe(true);
    expect(T.ps109[0].startsWith("Dixit Dominus Domino meo")).toBe(true);
    expect(T.quemTerra[0][0]).toBe("Quem terra, pontus, sidera");
    expect(JSON.stringify(T)).not.toMatch(/[æœj]/);
  });

  it("lays its gold as var(--gold), which the page images take for gold", () => {
    expect(painted("D", 60, "#23479a", "serif", 1)).toContain("fill:var(--gold)");
    expect(rinceaux([0, 0, 40, 300], 3)).toContain("var(--gold)");
    expect(bar(0, 0, 3, 100)).toContain("var(--gold)");
    // The same page draws the same ornament every time.
    expect(rinceaux([0, 0, 40, 300], 3)).toBe(rinceaux([0, 0, 40, 300], 3));
  });
});
