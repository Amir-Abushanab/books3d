import { describe, expect, it } from "vitest";
import { OBVERSE, REVERSE } from "./index.ts";

describe("the Dresden Codex", () => {
  it("reads the obverse in the strip's order: Förstemann's pages 1 to 24, then 46 to 60", () => {
    expect(OBVERSE).toHaveLength(39);
    expect(OBVERSE.slice(22, 26)).toEqual([23, 24, 46, 47]);
    expect(OBVERSE.at(-1)).toBe(60);
  });

  it("backs each page with its reverse, which reads 61 to 74 then 25 to 45 turned over, four left blank", () => {
    expect(REVERSE).toHaveLength(39);
    // Turned over, the strip reads from its far end.
    const read = [...REVERSE].reverse().filter((p) => p != null);
    expect(read).toEqual([...Array.from({ length: 14 }, (_, i) => i + 61), ...Array.from({ length: 21 }, (_, i) => i + 25)]);
    expect(REVERSE.filter((p) => p == null)).toHaveLength(4);
    // The sheets 1/45, 2/44 and 6/40.
    expect([REVERSE[0], REVERSE[1], REVERSE[5]]).toEqual([45, 44, 40]);
  });
});
