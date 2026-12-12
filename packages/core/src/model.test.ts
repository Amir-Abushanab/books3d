import { describe, expect, it } from "vitest";
const PAGE_WIDTH = 15.6 * 0.96 + 0.07;
const PAGE_HEIGHT = 21.45 * 1.07;
import {
  DEFAULT_PARAMS,
  PARAM_KEYS,
  PARAM_RANGES,
  SCENES,
  THUMB_LETTERS,
  designArray,
  designOpen,
  designParts,
  paramsArray,
  rgb,
  sceneOf,
  upright,
} from "./model.ts";
import { partsFor } from "./mount.ts";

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
  it("writes a design in the engine's 101 fields", () => {
    expect(designArray({})).toHaveLength(102);
    expect(designArray({})[101]).toBe(0);
    expect(designArray({ wallShadow: 0 })[101]).toBe(1);
    expect(designArray({ zine: true })[20]).toBe(1);
    expect(designArray({}, true)[21]).toBe(1);
    expect(designArray({})[21]).toBe(0);
    expect(designArray({ dark: true })[3]).toBe(1);
    expect(designArray({ open: false })[19]).toBe(0);
    expect(designArray({ page: 7 })[1]).toBe(7);
  });
  it("writes the binding, a zine either way, and says which parts of the engine each needs", () => {
    expect(designArray({})[24]).toBe(0);
    expect(designArray({ binding: "paperback" })[24]).toBe(1);
    expect(designArray({ binding: "zine" })[20]).toBe(1);
    expect(designArray({ zine: true })[24]).toBe(2);
    expect(designParts(designArray({ binding: "paperback" }), 0)).toEqual(["details"]);
    expect(designParts(designArray({}), 0)).toEqual([]);
    expect(designParts(designArray({ zine: true }), 0)).toEqual(["binding"]);
    expect(designArray({ binding: "spiral" })[24]).toBe(3);
    expect(designArray({ binding: "spiral", covers: "board" })[24]).toBe(4);
    expect(designArray({ covers: "board" })[24]).toBe(0);
    expect(designArray({ binding: "board" })[24]).toBe(5);
    expect(designArray({ binding: "accordion" })[24]).toBe(7);
    expect(designArray({ binding: "scroll" })[24]).toBe(8);
    expect(designParts(designArray({ binding: "scroll" }), 0)).toEqual(["scroll"]);
    expect(designParts(designArray({ binding: "accordion" }), 0)).toEqual(["binding", "strip"]);
    expect(designParts(designArray({ binding: "board" }), 0)).toEqual(["binding"]);
    expect(designArray({ binding: "stab" })[24]).toBe(6);
    expect(designParts(designArray({ binding: "stab" }), 0)).toEqual(["binding"]);
    expect(designParts(designArray({ binding: "spiral" }), 0)).toEqual(["binding"]);
  });
  it("writes the details: the edges' finish and colour, the ribbon and headbands packed, the spine's rounding", () => {
    expect(Array.from(designArray({}).subarray(25, 34))).toEqual([0, ...rgb("#c9a24a").map(Math.fround), 0, 0, 1, 0, 0]);
    expect(designArray({ jacket: true })[32]).toBe(1);
    // Bound at the top: turned (the details part), not mirrored, and the engine's page the reader's turned.
    const top = designArray({ bound: "top", aspect: 1.4 }, true);
    expect([top[33], top[21]]).toEqual([1, 0]);
    expect(Array.from(top.subarray(22, 24))).toEqual(Array.from(designArray({ aspect: 1 / 1.4 }).subarray(22, 24)));
    expect(designParts(top, 0)).toEqual(["details"]);
    expect(designParts(designArray({ jacket: true }), 0)).toEqual(["details"]);
    const d = designArray({ edges: "deckled", ribbon: "#8a1c2b", headbands: "#000000", spine: "flat" });
    expect(d[25]).toBe(3);
    expect(d[29]).toBe(0x8a1c2b + 1);
    expect(d[30]).toBe(1);
    expect(d[31]).toBe(0);
    expect(designParts(d, 0)).toEqual(["details"]);
    expect(designParts(designArray({ edges: "gilt" }), 0)).toEqual([]);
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
    expect(designParts(designArray({ ribbon: ["#8a1c2b"] }), 0)).toEqual(["details"]);
    expect(designArray({ ribbon: [] })[29]).toBe(0);
  });
  it("writes limp covers, their yapp and rounded corners, which need the binding part", () => {
    expect(Array.from(designArray({ covers: "limp", yapp: true, corners: "round" }).subarray(39, 42))).toEqual([1, 1, 1]);
    // A yapp only on limp covers.
    expect(Array.from(designArray({ yapp: true }).subarray(39, 42))).toEqual([0, 0, 0]);
    expect(designParts(designArray({ covers: "limp" }), 0)).toEqual(["binding"]);
    expect(designParts(designArray({ corners: "round" }), 0)).toEqual(["binding"]);
    // In a shelf's run of designs, each is read in its own place.
    const run = new Float32Array([...designArray({}), ...designArray({ corners: "round" })]);
    expect([designParts(run, 0), designParts(run, 102)]).toEqual([[], ["binding"]]);
    expect([designOpen(run, 0), designOpen(designArray({ open: false }), 0)]).toEqual([true, false]);
  });
  it("writes how much the paper shows through, clamped, needing no part of the engine", () => {
    expect(designArray({ showThrough: 0.6 })[42]).toBeCloseTo(0.6);
    expect(designArray({ showThrough: 3 })[42]).toBe(1);
    expect(designArray({ showThrough: Number.NaN })[42]).toBe(0);
    expect(designParts(designArray({ showThrough: 1 }), 0)).toEqual([]);
  });
  it("writes a thumb index: its tab count, labels packed six bits a character, and placed sections", () => {
    const d = designArray({ thumbIndex: true });
    expect(d[43]).toBe(THUMB_LETTERS.length);
    // "A" is 1, "IJ" 9 + 64 × 10, "WXYZ" 23 + 64 × 24 + 64² × 25 + 64³ × 26.
    expect([d[44], d[44 + 8], d[44 + 19]]).toEqual([1, 9 + 64 * 10, 23 + 64 * 24 + 4096 * 25 + 262144 * 26]);
    expect(designParts(d, 0)).toEqual(["thumbs"]);
    const own = designArray({ thumbIndex: ["Gen", "ex", "Ps 1", "?"], thumbPages: [2, 40] });
    expect(own[43]).toBe(4);
    expect([own[44], own[45], own[46], own[47]]).toEqual([7 + 64 * 5 + 4096 * 14, 5 + 64 * 24, 16 + 64 * 19 + 4096 * 28, 0]);
    expect(Array.from(own.subarray(70, 74))).toEqual([3, 41, 0, 0]);
    expect(designArray({ thumbIndex: false })[43]).toBe(0);
  });
  it("writes clasps, bosses and their metal, which need the metal part", () => {
    expect(Array.from(designArray({}).subarray(96, 99))).toEqual([0, 0, 0xb88a45 + 1]);
    expect(Array.from(designArray({ clasps: 5, bosses: true, metal: "#c0c0c0" }).subarray(96, 99))).toEqual([2, 1, 0xc0c0c0 + 1]);
    expect(designParts(designArray({ clasps: 1 }), 0)).toEqual(["metal"]);
    expect(designParts(designArray({ bosses: true }), 0)).toEqual(["metal"]);
    // A book with several: each part it draws with.
    expect(designParts(designArray({ binding: "paperback", thumbIndex: true, corners: "round", bosses: true }), 0)).toEqual([
      "binding",
      "details",
      "thumbs",
      "metal",
    ]);
  });
  it("writes the leaves' stock, which needs no part of the engine", () => {
    expect([designArray({})[99], designArray({ stock: "vellum" })[99]]).toEqual([0, 1]);
    expect(designParts(designArray({ stock: "vellum" }), 0)).toEqual([]);
  });
  it("writes the reference's page shape exactly, and keeps a page's area", () => {
    expect(Array.from(designArray({}).subarray(22, 24))).toEqual([1, 1]);
    const [stretch, size] = designArray({ aspect: 1.4 }).slice(22);
    // Stretched up the page from the reference's width: height over width is 1 / 1.4.
    expect((PAGE_HEIGHT * stretch) / PAGE_WIDTH).toBeCloseTo(1 / 1.4, 5);
    // The area: width × height scaled by size² is the reference's.
    expect(size * size * stretch).toBeCloseTo(1, 5);
  });

  it("takes a shelf's scene, an unknown one as the row, and loads its part with the shelf's", () => {
    expect(SCENES[0]).toBe("row");
    for (const s of SCENES) expect(sceneOf(s)).toBe(s);
    expect(sceneOf("pyramid")).toBe("row");
    expect(sceneOf(undefined)).toBe("row");
    expect(upright("stack")).toBe(true);
    expect(upright("crate")).toBe(true);
    expect(upright("spiral")).toBe(false);
    expect(partsFor({ designs: new Float32Array(designArray({ open: false })), contents: [{}], scene: "crate" }, false)).toEqual(["shelf", "bin"]);
    expect(upright("row")).toBe(false);
    const books = { designs: new Float32Array([...designArray({ open: false }), ...designArray({ open: false, binding: "paperback" })]), contents: [{}, {}] };
    expect(partsFor({ ...books, scene: "row" }, false)).toEqual(["shelf", "details"]);
    expect(partsFor({ ...books, scene: "stack" }, false)).toEqual(["shelf", "stack", "details"]);
    // A closed book on its own turns in the hand.
    expect(partsFor({ designs: new Float32Array(designArray({ open: false })), contents: [{}] }, true)).toEqual(["spin", "read"]);
  });
});
