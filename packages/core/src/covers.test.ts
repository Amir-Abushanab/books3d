import { describe, expect, it } from "vitest";
import { sniff } from "./covers.ts";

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
