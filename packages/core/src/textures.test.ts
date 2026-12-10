import { expect, test } from "vitest";
import { pagesNear } from "./textures.ts";

test("small copies are wanted for the pages round the reading position, more ahead than behind", () => {
  const all = () => true;
  // Open at leaf 10 of a 200-page book: the spread first (19 right, 18 left), then outward.
  const near = pagesNear(10, 200, 64, all);
  expect(near.slice(0, 2)).toEqual([19, 18]);
  expect(near).toHaveLength(64);
  expect(new Set(near).size).toBe(64);
  // Three ahead for each behind: 48 pages ahead (24 leaves, a held key's second) and 16 behind.
  expect(near.filter((n) => n >= 19)).toHaveLength(48);
  expect(Math.max(...near)).toBe(66);
  expect(Math.min(...near)).toBe(3);
  // At the ends of the book what there is, and nothing past them.
  expect(pagesNear(0, 10, 64, all)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
  expect(pagesNear(100, 200, 64, all).every((n) => n >= 1 && n <= 200)).toBe(true);
  expect(pagesNear(100, 200, 64, all)).toHaveLength(64);
  // Pages with no print take no cell.
  expect(pagesNear(10, 200, 8, (n) => n % 2 === 1)).toEqual([19, 21, 17, 23, 25, 27, 15, 29]);
});
