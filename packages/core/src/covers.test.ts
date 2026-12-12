import { describe, expect, it } from "vitest";
import { coverLayout, coverMaterial, fitIn, regionOf, sniff, sourcesOf, levelCount, storeHeight } from "./covers.ts";

const bytes = (...parts: (string | number[])[]) => Uint8Array.from(parts.flatMap((p) => (typeof p === "string" ? [...p].map((c) => c.charCodeAt(0)) : p)));
const u32 = (n: number) => [n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255];
const chunk = (type: string, length: number) => [...u32(length), ...[...type].map((c) => c.charCodeAt(0)), ...Array.from({ length: length + 4 }, () => 0)];
const PNG = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

describe("cover sources", () => {
  it("takes every GIF for an image that may be animated", () => {
    expect(sniff(bytes("GIF89a", [1, 0, 1, 0]))).toBe("image");
  });
  it("finds an APNG's animation chunk, past a colour profile, and not after the image data", () => {
    expect(sniff(bytes(PNG, chunk("IHDR", 13), chunk("iCCP", 3000), chunk("acTL", 8), chunk("IDAT", 10)))).toBe("image");
    expect(sniff(bytes(PNG, chunk("IHDR", 13), chunk("IDAT", 10), chunk("acTL", 8)))).toBeNull();
    expect(sniff(bytes(PNG, chunk("IHDR", 13)))).toBeNull();
  });
  it("reads a WebP's animation flag", () => {
    const webp = (flags: number) => bytes("RIFF", [0, 0, 0, 0], "WEBPVP8X", [10, 0, 0, 0, flags, 0, 0, 0]);
    expect(sniff(webp(0x02))).toBe("image");
    expect(sniff(webp(0x10))).toBeNull();
    expect(sniff(bytes("RIFF", [0, 0, 0, 0], "WEBPVP8 ", [0, 0, 0, 0, 0]))).toBeNull();
  });
  it("tells an AVIF image sequence from a still and from a video", () => {
    const ftyp = (...brands: string[]) => bytes(u32(8 + 4 * brands.length + 4), "ftyp", brands[0], [0, 0, 0, 0], ...brands.slice(1));
    expect(sniff(ftyp("avis", "avif", "msf1"))).toBe("image");
    expect(sniff(ftyp("avif", "mif1", "miaf"))).toBeNull();
    expect(sniff(ftyp("isom", "iso2", "avc1", "mp41"))).toBe("video");
    expect(sniff(ftyp("qt  ", "qt  "))).toBe("video");
  });
  it("takes WebM for a video, and anything else for a still", () => {
    expect(sniff(bytes([0x1a, 0x45, 0xdf, 0xa3, 0, 0, 0, 0]))).toBe("video");
    expect(sniff(bytes([0xff, 0xd8, 0xff, 0xe0]))).toBeNull();
    expect(sniff(new Uint8Array(0))).toBeNull();
  });
});

describe("cover placement", () => {
  const L = coverLayout(1000, 0.15, { cover: "#000", accent: "#fff" });
  it("reads an image's sources in drawing order, the case first, placed or as given", () => {
    expect(sourcesOf("a.png")).toEqual([{ region: null, source: "a.png", fit: "fill", x: 0.5, y: 0.5 }]);
    expect(sourcesOf({ source: "a.mp4", fit: "cover", y: 0 })).toEqual([{ region: null, source: "a.mp4", fit: "cover", x: 0.5, y: 0 }]);
    expect(sourcesOf({ front: "f.png", case: { source: "c.png", fit: "contain" } }).map((p) => [p.region, p.source, p.fit])).toEqual([
      ["case", "c.png", "contain"],
      ["front", "f.png", "fill"],
    ]);
  });
  it("lays the case over the back board, the spine and the front board", () => {
    expect(regionOf(L, "case")).toEqual({ x: 50, y: 0, width: 1450, height: 1000 });
    expect(regionOf(L, null)).toEqual({ x: 0, y: 0, width: 1500, height: 1000 });
    expect(regionOf(L, "front")).toBe(L.front);
  });
  it("fits a source as object-fit does, placed by x and y", () => {
    const r = { x: 0, y: 0, width: 100, height: 200 };
    expect(fitIn(r, 400, 400, { fit: "fill", x: 0.5, y: 0.5 })).toBe(r);
    expect(fitIn(r, 400, 400, { fit: "cover", x: 0.5, y: 0.5 })).toEqual({ x: -50, y: 0, width: 200, height: 200 });
    expect(fitIn(r, 400, 400, { fit: "cover", x: 0, y: 0.5 })).toEqual({ x: 0, y: 0, width: 200, height: 200 });
    expect(fitIn(r, 400, 400, { fit: "contain", x: 0.5, y: 1 })).toEqual({ x: 0, y: 100, width: 100, height: 100 });
  });
  it("fills a material's defaults, the cloth ones by its grain", () => {
    expect(coverMaterial()).toMatchObject({ grain: "cloth", shininess: 8, clothGloss: 0.3, clothWrap: 0.3 });
    expect(coverMaterial({ grain: "board", shininess: 12 })).toMatchObject({ grain: "board", shininess: 12, clothGloss: 0.6, clothSheen: 0.2 });
    expect(Object.keys(coverMaterial())).toHaveLength(20);
    expect(coverMaterial().trueColor).toBe(0);
  });
});

describe("cover store size", () => {
  // A single book is two layers (its art and its masks); Book Studio's 22-book shelf is eleven.
  it("gives a single book a texel for every pixel of its board", () => {
    expect(storeHeight(840, 2, false)).toBe(768);
    expect(storeHeight(1200, 2, false)).toBe(1280);
    expect(storeHeight(1600, 2, false)).toBe(1536);
    expect(storeHeight(840, 2, true)).toBe(768);
    expect(storeHeight(400, 2, false)).toBe(512);
  });
  it("keeps a shelf within its budget: 1024 on the desktop, 512 on a phone", () => {
    expect(storeHeight(1600, 11, false)).toBe(1024);
    expect(storeHeight(2532, 11, true)).toBe(512);
  });
  it("stops at 2048, and at the widest texture the GPU takes", () => {
    expect(storeHeight(4000, 2, false)).toBe(2048);
    expect(storeHeight(1600, 2, false, 2048)).toBe(1280);
  });
  it("makes every mip level of a layer and of its quarters a whole number of pixels", () => {
    for (const h of [512, 768, 1024, 1280, 1536, 2048]) {
      const last = 2 ** (levelCount(h) - 1);
      for (const side of [1.5 * h, h, 0.75 * h, 0.5 * h]) expect(Number.isInteger(side / last)).toBe(true);
    }
  });
});
