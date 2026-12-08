import { describe, expect, it } from "vitest";
import { OBVERSE } from "./index.ts";

describe("the Dresden Codex", () => {
  it("reads the obverse in the strip's order: Förstemann's pages 1 to 24, then 46 to 60", () => {
    expect(OBVERSE).toHaveLength(39);
    expect(OBVERSE.slice(22, 26)).toEqual([23, 24, 46, 47]);
    expect(OBVERSE.at(-1)).toBe(60);
  });
});
