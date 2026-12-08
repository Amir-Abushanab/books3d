import { describe, expect, it } from "vitest";
const PAGE_WIDTH = 15.6 * 0.96 + 0.07;
const PAGE_HEIGHT = 21.45 * 1.07;
import { DEFAULT_PARAMS, PARAM_KEYS, PARAM_RANGES, THUMB_LETTERS, designArray, designFlag, paramsArray, rgb } from "./model.ts";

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
  it("writes a design in the engine's 100 fields", () => {
    expect(designArray({})).toHaveLength(100);
    expect(designArray({ zine: true })[20]).toBe(1);
    expect(designArray({}, true)[21]).toBe(1);
    expect(designArray({})[21]).toBe(0);
    expect(designArray({ dark: true })[3]).toBe(1);
    expect(designArray({ open: false })[19]).toBe(0);
    expect(designArray({ page: 7 })[1]).toBe(7);
  });
  it("writes the binding, a zine either way, and says which need the binding part", () => {
    expect(designArray({})[24]).toBe(0);
    expect(designArray({ binding: "paperback" })[24]).toBe(1);
    expect(designArray({ binding: "zine" })[20]).toBe(1);
    expect(designArray({ zine: true })[24]).toBe(2);
    expect(designFlag(designArray({ binding: "paperback" }), 0, "extras")).toBe(true);
    expect(designFlag(designArray({}), 0, "extras")).toBe(false);
    expect(designFlag(designArray({ zine: true }), 0, "extras")).toBe(false);
    expect(designArray({ binding: "spiral" })[24]).toBe(3);
    expect(designArray({ binding: "spiral", covers: "board" })[24]).toBe(4);
    expect(designArray({ covers: "board" })[24]).toBe(0);
    expect(designArray({ binding: "board" })[24]).toBe(5);
    expect(designArray({ binding: "accordion" })[24]).toBe(7);
    expect(designArray({ binding: "scroll" })[24]).toBe(8);
    expect(designFlag(designArray({ binding: "scroll" }), 0, "extras")).toBe(true);
    expect(designFlag(designArray({ binding: "accordion" }), 0, "extras")).toBe(true);
    expect(designFlag(designArray({ binding: "board" }), 0, "extras")).toBe(true);
    expect(designArray({ binding: "stab" })[24]).toBe(6);
    expect(designFlag(designArray({ binding: "stab" }), 0, "extras")).toBe(true);
    expect(designFlag(designArray({ binding: "spiral" }), 0, "extras")).toBe(true);
  });
  it("writes the details: the edges' finish and colour, the ribbon and headbands packed, the spine's rounding", () => {
    expect(Array.from(designArray({}).subarray(25, 34))).toEqual([0, ...rgb("#c9a24a").map(Math.fround), 0, 0, 1, 0, 0]);
    expect(designArray({ jacket: true })[32]).toBe(1);
    // Bound at the top: turned (the binding part), not mirrored, and the engine's page the reader's turned.
    const top = designArray({ bound: "top", aspect: 1.4 }, true);
    expect([top[33], top[21]]).toEqual([1, 0]);
    expect(Array.from(top.subarray(22, 24))).toEqual(Array.from(designArray({ aspect: 1 / 1.4 }).subarray(22, 24)));
    expect(designFlag(top, 0, "extras")).toBe(true);
    expect(designFlag(designArray({ jacket: true }), 0, "extras")).toBe(true);
    const d = designArray({ edges: "deckled", ribbon: "#8a1c2b", headbands: "#000000", spine: "flat" });
    expect(d[25]).toBe(3);
    expect(d[29]).toBe(0x8a1c2b + 1);
    expect(d[30]).toBe(1);
    expect(d[31]).toBe(0);
    expect(designFlag(d, 0, "extras")).toBe(true);
    expect(designFlag(designArray({ edges: "gilt" }), 0, "extras")).toBe(false);
  });
  it("writes up to three ribbons, each at its own place or the open page's", () => {
    expect(
      designArray({})
        .subarray(34, 96)
        .every((x) => x === 0),
    ).toBe(true);
    const one = designArray({ ribbon: "#8a1c2b" });
    expect(one[29]).toBe(0x8a1c2b + 1);
    const three = designArray({ ribbon: ["#8a1c2b", "#c9a24a", "#1f3a5f", "#ffffff"], ribbonPages: [null, 30, 0] });
    expect([three[29], three[34], three[35]]).toEqual([0x8a1c2b + 1, 0xc9a24a + 1, 0x1f3a5f + 1]);
    expect(Array.from(three.subarray(36, 39))).toEqual([0, 31, 1]);
    expect(designFlag(designArray({ ribbon: ["#8a1c2b"] }), 0, "extras")).toBe(true);
    expect(designArray({ ribbon: [] })[29]).toBe(0);
  });
  it("writes limp covers, their yapp and rounded corners, which need the binding part", () => {
    expect(Array.from(designArray({ covers: "limp", yapp: true, corners: "round" }).subarray(39, 42))).toEqual([1, 1, 1]);
    // A yapp only on limp covers.
    expect(Array.from(designArray({ yapp: true }).subarray(39, 42))).toEqual([0, 0, 0]);
    expect(designFlag(designArray({ covers: "limp" }), 0, "extras")).toBe(true);
    expect(designFlag(designArray({ corners: "round" }), 0, "extras")).toBe(true);
    // In a shelf's run of designs, each is read in its own place.
    const run = new Float32Array([...designArray({}), ...designArray({ corners: "round" })]);
    expect([designFlag(run, 0, "extras"), designFlag(run, 100, "extras")]).toEqual([false, true]);
  });
  it("writes how much the paper shows through, clamped, without the binding part", () => {
    expect(designArray({ showThrough: 0.6 })[42]).toBeCloseTo(0.6);
    expect(designArray({ showThrough: 3 })[42]).toBe(1);
    expect(designArray({ showThrough: Number.NaN })[42]).toBe(0);
    expect(designFlag(designArray({ showThrough: 1 }), 0, "extras")).toBe(false);
  });
  it("writes a thumb index: its tab count, labels packed six bits a character, and placed sections", () => {
    const d = designArray({ thumbIndex: true });
    expect(d[43]).toBe(THUMB_LETTERS.length);
    // "A" is 1, "IJ" 9 + 64 × 10, "WXYZ" 23 + 64 × 24 + 64² × 25 + 64³ × 26.
    expect([d[44], d[44 + 8], d[44 + 19]]).toEqual([1, 9 + 64 * 10, 23 + 64 * 24 + 4096 * 25 + 262144 * 26]);
    expect(designFlag(d, 0, "extras")).toBe(true);
    const own = designArray({ thumbIndex: ["Gen", "ex", "Ps 1", "?"], thumbPages: [2, 40] });
    expect(own[43]).toBe(4);
    expect([own[44], own[45], own[46], own[47]]).toEqual([7 + 64 * 5 + 4096 * 14, 5 + 64 * 24, 16 + 64 * 19 + 4096 * 28, 0]);
    expect(Array.from(own.subarray(70, 74))).toEqual([3, 41, 0, 0]);
    expect(designArray({ thumbIndex: false })[43]).toBe(0);
  });
  it("writes clasps, bosses and their metal, which need the binding part", () => {
    expect(Array.from(designArray({}).subarray(96, 99))).toEqual([0, 0, 0xb88a45 + 1]);
    expect(Array.from(designArray({ clasps: 5, bosses: true, metal: "#c0c0c0" }).subarray(96, 99))).toEqual([2, 1, 0xc0c0c0 + 1]);
    expect(designFlag(designArray({ clasps: 1 }), 0, "extras")).toBe(true);
    expect(designFlag(designArray({ bosses: true }), 0, "extras")).toBe(true);
  });
  it("writes the leaves' stock, which needs no binding part", () => {
    expect([designArray({})[99], designArray({ stock: "vellum" })[99]]).toEqual([0, 1]);
    expect(designFlag(designArray({ stock: "vellum" }), 0, "extras")).toBe(false);
  });
  it("writes the reference's page shape exactly, and keeps a page's area", () => {
    expect(Array.from(designArray({}).subarray(22, 24))).toEqual([1, 1]);
    const [stretch, size] = designArray({ aspect: 1.4 }).slice(22);
    // Stretched up the page from the reference's width: height over width is 1 / 1.4.
    expect((PAGE_HEIGHT * stretch) / PAGE_WIDTH).toBeCloseTo(1 / 1.4, 5);
    // The area: width × height scaled by size² is the reference's.
    expect(size * size * stretch).toBeCloseTo(1, 5);
  });
});
