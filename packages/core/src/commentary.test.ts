// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { commentaryPage } from "./commentary.ts";
import { pageBox } from "./page.ts";

// happy-dom lays nothing out: the main text stands in at 100 px tall.
let real: typeof Element.prototype.getBoundingClientRect;
beforeEach(() => {
  real = Element.prototype.getBoundingClientRect;
  Element.prototype.getBoundingClientRect = function (this: Element) {
    return new DOMRect(0, 0, 100, this.classList.contains("b3-commentary-main") ? 100 : 0);
  };
});
afterEach(() => {
  Element.prototype.getBoundingClientRect = real;
});

const parse = (html: string) => {
  const t = document.createElement("template");
  t.innerHTML = html;
  return t.content;
};

describe("commentaryPage", () => {
  it("sets the main text in the middle and keeps its room clear beside it in each commentary's column", () => {
    const w = pageBox().blockWidth;
    const page = parse(commentaryPage({ main: "<p>main</p>", inner: "<p>inner</p>", outer: "<p>outer</p>" }, { page: 3 }));
    const main = page.querySelector<HTMLElement>(".b3-commentary-main");
    expect(main?.style.width).toBe(`${w / 2}px`);
    expect(main?.style.left).toBe(`${w / 4}px`);
    const [left, right] = [...page.querySelectorAll<HTMLElement>(".b3-commentary-gloss")];
    // Page 3 is a recto: its gutter, and the inner commentary, on the left.
    expect(left.textContent).toBe("inner");
    expect(right.textContent).toBe("outer");
    // Each keeps clear the main text's height and a gap, on the main text's side.
    const [sl, sr] = [left, right].map((g) => g.firstElementChild as HTMLElement);
    expect([sl.style.float, sr.style.float]).toEqual(["right", "left"]);
    expect(sl.style.height).toBe("110px");
    // What each keeps clear and what it leaves beside the main text fill its column.
    const column = (w - 10) / 2;
    expect(Number.parseFloat(sl.style.width) + (w / 4 - 10)).toBeCloseTo(column, 5);
  });

  it("puts the inner commentary on the gutter's side: a verso's right, and mirrored right to left", () => {
    const side = (page: number, dir: "ltr" | "rtl") =>
      parse(commentaryPage({ main: "m", inner: "in", outer: "out" }, { page, dir })).querySelector(".b3-commentary-left")?.textContent;
    expect(side(2, "ltr")).toBe("out");
    expect(side(3, "ltr")).toBe("in");
    expect(side(3, "rtl")).toBe("out");
    expect(side(2, "rtl")).toBe("in");
    expect(
      parse(commentaryPage({ main: "m" }, { dir: "rtl" }))
        .querySelector(".b3-commentary-main")
        ?.getAttribute("dir"),
    ).toBe("rtl");
  });
});
