import { describe, expect, it } from "vitest";
import { announcement, Announcer, instructions, label, type Books, type ReadState } from "./a11y.ts";
import { leavesFor, pageCount, pageWithId, splitOf, spread, spreadText, textHtml } from "./content.ts";

// A book of 122 leaves holds 240 pages.
const book: Books = { shelf: 0, name: () => "Built to Last", leaves: () => 122 };
const shelf: Books = { shelf: 8, name: (i) => ["", "", "Built to Last"][i] ?? "", leaves: () => 122 };
const at = (split: number, open = true, selected = 0): ReadState => ({ selected, open, split });

describe("spreads", () => {
  it("counts pages from the first leaf after the endpaper, two to a leaf", () => {
    expect(pageCount(122)).toBe(240);
    expect(leavesFor(240)).toBe(122);
    expect(leavesFor(239)).toBe(122);
    expect(leavesFor(1)).toBe(4);
    expect(spread(7, 122)).toEqual({ left: 12, right: 13 });
    // Page 1 faces the front endpaper; the last page the back one.
    expect(spread(1, 122)).toEqual({ right: 1 });
    expect(spread(121, 122)).toEqual({ left: 240 });
    expect(spread(0, 122)).toEqual({});
  });
  it("says where the book is open", () => {
    expect(spreadText(7, 122)).toBe("pages 12–13 of 240");
    expect(spreadText(1, 122)).toBe("page 1 of 240");
    expect(spreadText(0, 122)).toBe("the front endpaper");
  });
  it("makes paragraphs of plain text, escaped", () => {
    expect(textHtml("One <b>\nline\n\nTwo & three")).toBe("<p>One &lt;b&gt;<br>line</p><p>Two &amp; three</p>");
  });
});

describe("labels and announcements", () => {
  it("labels the canvas with the title and where it is open", () => {
    expect(label(at(7), book)).toBe("Built to Last, book. Open at pages 12–13 of 240.");
    expect(label(at(1, false), book)).toBe("Built to Last, book. Closed.");
    expect(label(at(7), { ...book, name: () => "" })).toBe("Book. Open at pages 12–13 of 240.");
    expect(label(at(0, false, 2), shelf)).toBe("Bookshelf of 8 books. In hand: Built to Last, 3 of 8, closed.");
    expect(label(at(0, false, 2), { ...shelf, scene: "stack" })).toBe("Stack of 8 books. In hand: Built to Last, 3 of 8, closed.");
  });
  it("says how each scene steps through its books", () => {
    expect(instructions("row", true)).toMatch(/^Left and right arrow keys step along the shelf\. Click or press Enter/);
    expect(instructions("stack", true)).toMatch(/^The arrow keys step up through the stack, pile by pile; drag up or down/);
    expect(instructions("crate", true)).toMatch(/^The arrow keys flip through the crate; drag down to flip forward, or pull the book in hand up/);
    expect(instructions("spiral", true)).toMatch(/^Left and right arrow keys turn the bookcase round to the next book\. Click/);
    expect(label(at(0, false, 2), { ...shelf, scene: "spiral" })).toBe("Spiral bookcase of 8 books. In hand: Built to Last, 3 of 8, closed.");
    expect(label(at(0, false, 2), { ...shelf, scene: "babel" })).toBe("Library shelf of 8 books. In hand: Built to Last, 3 of 8, closed.");
    expect(instructions(null, true)).toMatch(/^Click or press Enter to open the book/);
    expect(instructions("stack", false)).toBe(
      "The arrow keys step up through the stack, pile by pile; drag up or down to move through it; drag a book to turn it over.",
    );
  });
  it("announces the pages, opening and closing, and the book picked from a shelf", () => {
    expect(announcement(at(6), at(7), book)).toBe("Pages 12–13 of 240");
    expect(announcement(at(2), at(1), book)).toBe("Page 1 of 240");
    expect(announcement(at(1, false), at(1), book)).toBe("Opened at page 1 of 240");
    expect(announcement(at(7), at(7, false), book)).toBe("Closed");
    expect(announcement(at(0, false, 1), at(0, false, 2), shelf)).toBe("Built to Last, 3 of 8");
    expect(announcement(at(0, false, 2), at(0, false, 3), shelf)).toBe("Book 4 of 8");
    expect(announcement(at(7), at(7), book)).toBeNull();
    // Closed, the place moving isn't news.
    expect(announcement(at(3, false), at(9, false), book)).toBeNull();
  });
});

describe("Announcer", () => {
  /** Runs the announcer over a timeline: changes at their times, the book at rest from `restAt`, checks every 16 ms. */
  const run = (changes: [number, ReadState][], restAt: number, end = restAt + 3000) => {
    const a = new Announcer(at(1));
    const said: [number, string | null][] = [];
    let next = 0;
    for (let t = 0; t <= end; t += 16) {
      while (next < changes.length && changes[next][0] <= t) a.change(changes[next++][1], t);
      const due = a.due(t, t >= restAt, book);
      if (due) said.push([t, due.text]);
    }
    return said;
  };

  it("announces a single turn once, when it has landed", () => {
    const said = run([[100, at(2)]], 700);
    expect(said).toHaveLength(1);
    expect(said[0][1]).toBe("Pages 2–3 of 240");
    expect(said[0][0]).toBeGreaterThanOrEqual(700);
  });

  it("announces an arrow key held down once, at the end", () => {
    // A key repeating every 33 ms for two seconds: a leaf further each time.
    const changes: [number, ReadState][] = Array.from({ length: 60 }, (_, i) => [100 + i * 33, at(2 + i)]);
    const said = run(changes, 100 + 60 * 33 + 600);
    expect(said).toEqual([[expect.any(Number), "Pages 120–121 of 240"]]);
  });

  it("announces a chunk turn once, at its end, however the reading index moves meanwhile", () => {
    const said = run(
      [
        [0, at(30)],
        [200, at(31)],
        [900, at(60)],
      ],
      1100,
    );
    expect(said.map(([, t]) => t)).toEqual(["Pages 118–119 of 240"]);
  });

  it("doesn't wait for rest forever: a book that keeps moving is announced after 1.5 s", () => {
    const said = run([[0, at(5)]], Infinity, 2000);
    expect(said).toHaveLength(1);
    expect(said[0][0]).toBeGreaterThanOrEqual(1500);
    expect(said[0][0]).toBeLessThan(1520);
  });

  it("says nothing when a turn comes back to where it was", () => {
    const said = run(
      [
        [0, at(2)],
        [100, at(1)],
      ],
      400,
    );
    expect(said).toEqual([[expect.any(Number), null]]);
  });

  it("announces each of two turns apart in time", () => {
    const said = run(
      [
        [0, at(2)],
        [2000, at(3)],
      ],
      2600,
    );
    // The first lands while the book is "moving" until 2600, so it is said after 1.5 s; the second at rest.
    expect(said.map(([, t]) => t)).toEqual(["Pages 2–3 of 240", "Pages 4–5 of 240"]);
  });
});

describe("links within the book", () => {
  it("opens on the spread that holds a page", () => {
    for (let page = 1; page <= 240; page++) {
      const { left, right } = spread(splitOf(page), 122);
      expect([left, right]).toContain(page);
    }
  });

  it("finds the page holding an id, however its attribute is quoted", () => {
    const pages = ["<p>See <a href='#notes'>the notes</a>.</p>", '<p data-id="notes">Not this</p>', "<h2 id=notes>Notes</h2>", '<p id="notes-2">x</p>'];
    expect(pageWithId(pages, "notes")).toBe(3);
    expect(pageWithId(['<p id="a.b">x</p>'], "a.b")).toBe(1);
    expect(pageWithId(['<p id="axb">x</p>'], "a.b")).toBeNull();
    expect(pageWithId(pages, "missing")).toBeNull();
    expect(pageWithId(null, "notes")).toBeNull();
  });
});
