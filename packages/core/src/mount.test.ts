import { describe, expect, it } from "vitest";
import { autoDpr } from "./mount.ts";

describe("maxDpr auto", () => {
  it("draws a small canvas at a 3× screen's pixels", () => {
    expect(autoDpr(300 * 420)).toBe(3);
  });
  it("keeps a full-screen phone at about 2, and never goes under 2", () => {
    expect(autoDpr(390 * 844)).toBe(2);
    expect(autoDpr(1280 * 800)).toBe(2);
  });
  it("goes between for a canvas between", () => {
    expect(autoDpr(500 * 500)).toBeCloseTo(2.28, 2);
  });
});
