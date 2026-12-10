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
  // Turning back, the copies lead toward the front of the book; what is drawn now comes first, however
  // far behind (a riffle's leaves still in the air).
  const back = pagesNear(50, 200, 64, all, [131, 130, 99, 98], true);
  expect(back.slice(0, 8)).toEqual([131, 130, 99, 98, 97, 96, 95, 100]);
  expect(new Set(back).size).toBe(64);
  expect(back.filter((n) => n < 98).length).toBeGreaterThan(2 * back.filter((n) => n > 99).length);
  // In a riffle none is kept behind but what is drawn.
  const riffle = pagesNear(50, 200, 64, all, [90, 91], false, true);
  expect(riffle.slice(0, 4)).toEqual([90, 91, 99, 100]);
  expect(Math.min(...riffle.slice(2))).toBe(99);
  expect(Math.max(...riffle)).toBe(160);
  // Pages with no print take no cell.
  expect(pagesNear(10, 200, 8, (n) => n % 2 === 1)).toEqual([19, 21, 17, 23, 25, 27, 15, 29]);
});
