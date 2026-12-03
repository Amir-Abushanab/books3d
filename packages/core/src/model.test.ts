import { describe, expect, it } from "vitest";
import { DEFAULT_PARAMS, PARAM_KEYS, designArray, linear, paramsArray } from "./model.ts";

describe("model", () => {
  it("lists every param once, in the engine's 15 fields", () => {
    expect(PARAM_KEYS).toHaveLength(15);
    expect(new Set(PARAM_KEYS).size).toBe(15);
    expect(Object.keys(DEFAULT_PARAMS).sort()).toEqual([...PARAM_KEYS].sort());
  });
  it("writes params in order, filling defaults", () => {
    const a = paramsArray({ bend: 0.01 });
    expect(a[PARAM_KEYS.indexOf("bend")]).toBeCloseTo(0.01);
    expect(a[0]).toBe(120);
  });
  it("converts hex to linear RGB", () => {
    expect(linear("#ffffff")).toEqual([1, 1, 1]);
    expect(linear("#000000")).toEqual([0, 0, 0]);
    expect(linear("#808080")[0]).toBeCloseTo(0.2158, 3);
  });
  it("writes a design in the engine's 14 fields", () => {
    expect(designArray({})).toHaveLength(14);
  });
});
