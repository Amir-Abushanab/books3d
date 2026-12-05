import { describe, expect, it } from "vitest";
import { DEFAULT_PARAMS, PARAM_KEYS, PARAM_RANGES, designArray, paramsArray, rgb } from "./model.ts";

describe("model", () => {
  it("lists every param once, in the engine's 34 fields", () => {
    expect(PARAM_KEYS).toHaveLength(34);
    expect(new Set(PARAM_KEYS).size).toBe(34);
    expect(Object.keys(DEFAULT_PARAMS).sort()).toEqual([...PARAM_KEYS].sort());
    expect(Object.keys(PARAM_RANGES).sort()).toEqual([...PARAM_KEYS].sort());
  });
  it("keeps every default inside its range", () => {
    for (const k of PARAM_KEYS) {
      const [min, max] = PARAM_RANGES[k];
      expect(DEFAULT_PARAMS[k]).toBeGreaterThanOrEqual(min);
      expect(DEFAULT_PARAMS[k]).toBeLessThanOrEqual(max);
    }
  });
  it("writes params in order, filling defaults", () => {
    const a = paramsArray({ damping: 0.2 });
    expect(a[PARAM_KEYS.indexOf("damping")]).toBeCloseTo(0.2);
    expect(a[0]).toBeCloseTo(0.621);
  });
  it("reads hex as sRGB channels", () => {
    expect(rgb("#ffffff")).toEqual([1, 1, 1]);
    expect(rgb("#000000")).toEqual([0, 0, 0]);
    expect(rgb("#808080")[0]).toBeCloseTo(128 / 255, 5);
  });
  it("writes a design in the engine's 22 fields", () => {
    expect(designArray({})).toHaveLength(22);
    expect(designArray({ zine: true })[20]).toBe(1);
    expect(designArray({}, true)[21]).toBe(1);
    expect(designArray({})[21]).toBe(0);
    expect(designArray({ dark: true })[3]).toBe(1);
    expect(designArray({ open: false })[19]).toBe(0);
    expect(designArray({ page: 7 })[1]).toBe(7);
  });
});
