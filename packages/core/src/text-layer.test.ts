import { describe, expect, it } from "vitest";
import { fitAffine, wordSpans } from "./text-layer.ts";

describe("fitAffine", () => {
  it("recovers an affine map from four corners", () => {
    const t = [0.8, 0.1, -0.2, 0.6, 30, 40];
    const from = [0, 0, 50, 0, 50, 20, 0, 20];
    const to: number[] = [];
    for (let k = 0; k < from.length; k += 2) to.push(t[0] * from[k] + t[2] * from[k + 1] + t[4], t[1] * from[k] + t[3] * from[k + 1] + t[5]);
    const got = fitAffine(from, to);
    expect(got).not.toBeNull();
    got?.forEach((v, i) => expect(v).toBeCloseTo(t[i], 9));
  });

  it("fits a bent row of points in the least-squares sense", () => {
    // Points on a gentle curve: the fit lands between them, off by no more than the bend.
    const from: number[] = [];
    const to: number[] = [];
    for (let i = 0; i <= 10; i++) {
      for (const y of [0, 10]) {
        from.push(i * 10, y);
        to.push(i * 10, y + 0.02 * (i - 5) ** 2);
      }
    }
    const [a, b, c, d, e, f] = fitAffine(from, to) ?? [];
    let worst = 0;
    for (let k = 0; k < from.length; k += 2) {
      worst = Math.max(worst, Math.hypot(a * from[k] + c * from[k + 1] + e - to[k], b * from[k] + d * from[k + 1] + f - to[k + 1]));
    }
    expect(worst).toBeLessThan(0.5);
  });

  it("refuses points that span no area", () => {
    expect(fitAffine([0, 0, 1, 1, 2, 2], [0, 0, 1, 1, 2, 2])).toBeNull();
  });
});

describe("wordSpans", () => {
  const words = (text: string, lang: string) => wordSpans(text, lang).map(([a, b]) => text.slice(a, b));

  it("takes runs of non-spaces as words in spaced scripts", () => {
    expect(words("  Well-known words, (and) more ", "en")).toEqual(["Well-known", "words,", "(and)", "more"]);
    expect(words("كانت الشمس قد بدأت", "ar")).toEqual(["كانت", "الشمس", "قد", "بدأت"]);
  });

  it("cuts Japanese, Chinese and Thai into words, covering every character once", () => {
    for (const [text, lang] of [
      ["朝の駅は、いつもより静かだった。", "ja"],
      ["清晨的小镇还没有完全醒来，街角的面包店已经亮起了灯。", "zh"],
      ["เช้าวันนี้ฝนตกปรอยๆ", "th"],
    ]) {
      const w = words(text, lang);
      expect(w.length).toBeGreaterThan(3);
      expect(w.join("")).toBe(text);
    }
  });

  it("never starts a word with closing punctuation or ends one with an opening bracket", () => {
    const w = words("「また会えますか」と書かれた一行が、なぜか頭から離れない。", "ja");
    for (const x of w) {
      expect(x).not.toMatch(/^[」、。]/);
      expect(x).not.toMatch(/「$/);
    }
    expect(w[0].startsWith("「")).toBe(true);
  });

  it("keeps letters of other scripts with their neighbours", () => {
    expect(words("Wi-Fiを使う", "ja")[0]).toBe("Wi-Fiを");
  });
});
