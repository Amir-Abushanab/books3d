/**
 * Byrne's Euclid (1847), Book I, transcribed page by page from scans of the 1847 printing (the
 * Getty copy on archive.org): the Definitions, Postulates and Axioms (pp. xviii-xxiii), Props. I-XII
 * (pp. 1-12) and Props. XLVI-XLVII (pp. 47-49). The format is in `types.ts`.
 *
 * Plate x is measured from the left edge of the text block as printed, so a plate that runs into
 * the margin, as many of Byrne's do, has x below 0 or above 100; only the part within 0..100 shares
 * the measure with the text beside it. y is from the plate's top (or any convenient origin).
 */
import type { Page } from "./types.ts";

export const PAGES: Page[] = [
  // ---------------------------------------------------------------- xviii: Definitions I-IX
  {
    folio: "xviii",
    plates: {
      d9: {
        // IX: a red line level, a blue one rising from its left end, the yellow angle between them.
        pts: { V: [0.3, 15.4], B: [22.8, 0], R: [25.6, 15.4] },
        els: [
          { id: "a", angle: ["R", "V", "B"], c: "y", r: 15.5 },
          { id: "VR", line: ["V", "R"], c: "r" },
          { id: "VB", line: ["V", "B"], c: "b" },
        ],
      },
    },
    body: [
      { k: "title", lines: ["THE ELEMENTS OF EUCLID.", "BOOK I."] },
      { k: "h", text: "DEFINITIONS." },
      { k: "h", text: "I." },
      { k: "p", text: "A _point_ is that which has no parts.", align: "centre" },
      { k: "h", text: "II." },
      { k: "p", text: "A _line_ is length without breadth.", align: "centre" },
      { k: "h", text: "III." },
      { k: "p", text: "The extremities of a line are points.", align: "centre" },
      { k: "h", text: "IV." },
      { k: "p", text: "A ſtraight or right line is that which lies evenly between its extremities.", indent: 1 },
      { k: "h", text: "V." },
      { k: "p", text: "A ſurface is that which has length and breadth only.", indent: 1 },
      { k: "h", text: "VI." },
      { k: "p", text: "The extremities of a ſurface are lines.", align: "centre" },
      { k: "h", text: "VII." },
      { k: "p", text: "A plane ſurface is that which lies evenly between its extremities.", indent: 1 },
      { k: "h", text: "VIII." },
      {
        k: "p",
        text: "A plane angle is the inclination of two lines to one another, in a plane, which meet together, but are not in the ſame direction.",
        indent: 1,
      },
      { k: "h", text: "IX." },
      { k: "fig", plate: "d9", at: "left" },
      {
        k: "p",
        text: "A plane rectilinear angle is the inclination of two ſtraight lines to one another, which meet together, but are not in the ſame ſtraight line.",
      },
      { k: "clear" },
    ],
  },

  // ---------------------------------------------------------------- xix: Definitions X-XVI
  {
    head: "BOOK I. DEFINITIONS.",
    folio: "xix",
    plates: {
      d10: {
        // X: a black upright on a black line, the two right angles marked by a heavy half circle.
        pts: { L: [75.3, 16.4], R: [99.1, 16.4], O: [87.7, 16.4], T: [87.7, 0], AL: [77.5, 16.4], AR: [97.9, 16.4] },
        els: [
          { id: "arc", arc: ["O", "AL", "AR"], c: "k", w: 2 },
          { id: "LR", line: ["L", "R"], c: "k" },
          { id: "OT", line: ["O", "T"], c: "k" },
        ],
      },
      d11: {
        // XI: the red obtuse angle between a level blue line and a yellow one leaning back.
        pts: { V: [78.8, 16.3], Y: [65.5, 0], B: [99.8, 16.3] },
        els: [
          { id: "a", angle: ["B", "V", "Y"], c: "r", r: 12.2 },
          { id: "VY", line: ["V", "Y"], c: "y" },
          { id: "VB", line: ["V", "B"], c: "b" },
        ],
      },
      d12: {
        // XII: the blue acute angle between a level red line and a yellow one rising.
        pts: { V: [70.7, 16.5], Y: [93, 0], R: [99.4, 16.5] },
        els: [
          { id: "a", angle: ["R", "V", "Y"], c: "b", r: 15 },
          { id: "VR", line: ["V", "R"], c: "r" },
          { id: "VY", line: ["V", "Y"], c: "y" },
        ],
      },
      d15: {
        // XV: a red circle; its blue diameter level; radii red (up left), black (up right), yellow (down).
        pts: { O: [82.9, 16], D1: [67.1, 16], D2: [98.7, 16], P: [71.9, 4.6], Q: [89.8, 1.8], S: [87.7, 31.1] },
        els: [
          { id: "c", circle: ["O", "D1"], c: "r" },
          { id: "D", line: ["D1", "D2"], c: "b" },
          { id: "OP", line: ["O", "P"], c: "r" },
          { id: "OQ", line: ["O", "Q"], c: "k" },
          { id: "OS", line: ["O", "S"], c: "y" },
        ],
      },
    },
    body: [
      { k: "h", text: "X." },
      { k: "fig", plate: "d10", at: "right" },
      {
        k: "p",
        text: "When one ſtraight line ſtanding on another ſtraight line makes the adjacent angles equal, each of theſe angles is called a _right angle_, and each of theſe lines is ſaid to be _perpendicular_ to the other.",
        indent: 1,
      },
      { k: "clear" },
      { k: "fig", plate: "d11", at: "right" },
      { k: "h", text: "XI." },
      { k: "p", text: "An obtuſe angle is an angle greater than a right angle.", indent: 1 },
      { k: "clear" },
      { k: "fig", plate: "d12", at: "right" },
      { k: "h", text: "XII." },
      { k: "p", text: "An acute angle is an angle leſs than a right angle." },
      { k: "clear" },
      { k: "h", text: "XIII." },
      { k: "p", text: "A term or boundary is the extremity of any thing.", align: "centre" },
      { k: "h", text: "XIV." },
      { k: "p", text: "A figure is a ſurface encloſed on all ſides by a line or lines.", align: "centre" },
      { k: "h", text: "XV." },
      { k: "fig", plate: "d15", at: "right" },
      {
        k: "p",
        text: "A circle is a plane figure, bounded by one continued line, called its circumference or periphery; and having a certain point within it, from which all ſtraight lines drawn to its circumference are equal.",
        indent: 1,
      },
      { k: "clear" },
      { k: "h", text: "XVI." },
      { k: "p", text: "This point (from which the equal lines are drawn) is called the centre of the circle.", indent: 1 },
    ],
  },

  // ---------------------------------------------------------------- xx: Definitions XVII-XXIII
  {
    head: "BOOK I. DEFINITIONS.",
    folio: "xx",
    plates: {
      d17: {
        // XVII: a red circle and its yellow diameter.
        pts: { O: [12, 11], L: [1, 11], R: [23, 11] },
        els: [
          { id: "c", circle: ["O", "L"], c: "r" },
          { id: "LR", line: ["L", "R"], c: "y" },
        ],
      },
      d18: {
        // XVIII: the semicircle: its arc yellow, its blue diameter; the other half dotted.
        pts: { O: [11.3, 11], L: [0.3, 11], R: [22.3, 11] },
        els: [
          { id: "top", arc: ["O", "L", "R"], c: "y" },
          { id: "bot", arc: ["O", "R", "L"], c: "y", dash: 1 },
          { id: "LR", line: ["L", "R"], c: "b" },
        ],
      },
      d19: {
        // XIX: a segment cut off by a red chord, its arc blue; the rest of the circle dashed.
        pts: { O: [11.1, 11.1], P: [1.8, 5.1], Q: [20.4, 5.1] },
        els: [
          { id: "top", arc: ["O", "P", "Q"], c: "b" },
          { id: "bot", arc: ["O", "Q", "P"], c: "b", dash: 2 },
          { id: "PQ", line: ["P", "Q"], c: "r" },
        ],
      },
      d22: {
        // XXII: a quadrilateral, three sides yellow and the foot black; its diagonals blue and red.
        pts: { A: [0.3, 25.7], B: [5.8, 5.1], C: [17.1, 0.2], D: [19, 19.6] },
        els: [
          { id: "AB", line: ["A", "B"], c: "y" },
          { id: "BC", line: ["B", "C"], c: "y" },
          { id: "CD", line: ["C", "D"], c: "y" },
          { id: "DA", line: ["D", "A"], c: "k" },
          { id: "AC", line: ["A", "C"], c: "r" },
          { id: "BD", line: ["B", "D"], c: "b" },
        ],
      },
    },
    body: [
      { k: "fig", plate: "d17", at: "left" },
      { k: "h", text: "XVII." },
      {
        k: "p",
        text: "A diameter of a circle is a ſtraight line drawn through the centre, terminated both ways in the circumference.",
      },
      { k: "clear" },
      { k: "fig", plate: "d18", at: "left" },
      { k: "h", text: "XVIII." },
      {
        k: "p",
        text: "A ſemicircle is the figure contained by the diameter, and the part of the circle cut off by the diameter.",
      },
      { k: "clear" },
      { k: "fig", plate: "d19", at: "left" },
      { k: "h", text: "XIX." },
      {
        k: "p",
        text: "A ſegment of a circle is a figure contained by a ſtraight line, and the part of the circumference which it cuts off.",
      },
      { k: "clear" },
      { k: "h", text: "XX." },
      { k: "p", text: "A figure contained by ſtraight lines only, is called a rectilinear figure.", indent: 1 },
      { k: "h", text: "XXI." },
      { k: "p", text: "A triangle is a rectilinear figure included by three ſides.", align: "centre" },
      { k: "h", text: "XXII." },
      { k: "fig", plate: "d22", at: "left" },
      {
        k: "p",
        text: "A quadrilateral figure is one which is bounded by four ſides. The ſtraight lines {BD} and {AC} connecting the vertices of the oppoſite angles of a quadrilateral figure, are called its diagonals.",
      },
      { k: "clear" },
      { k: "h", text: "XXIII." },
      { k: "p", text: "A polygon is a rectilinear figure bounded by more than four ſides.", indent: 1 },
    ],
  },

  // ---------------------------------------------------------------- xxi: Definitions XXIV-XXXII
  {
    head: "BOOK I. DEFINITIONS.",
    folio: "xxi",
    plates: {
      d24: {
        // XXIV: equilateral: red and yellow sides on a blue base.
        pts: { A: [88.95, 0], B: [79.2, 16.9], C: [98.7, 16.9] },
        els: [
          { id: "AB", line: ["A", "B"], c: "r" },
          { id: "AC", line: ["A", "C"], c: "y" },
          { id: "BC", line: ["B", "C"], c: "b" },
        ],
      },
      d25: {
        // XXV: isosceles: two red sides on a blue base.
        pts: { A: [88.95, 0], B: [79.9, 19.5], C: [98, 19.5] },
        els: [
          { id: "AB", line: ["A", "B"], c: "r" },
          { id: "AC", line: ["A", "C"], c: "r" },
          { id: "BC", line: ["B", "C"], c: "b" },
        ],
      },
      d27: {
        // XXVII: right angled: red base, blue upright, yellow hypotenuse.
        pts: { A: [73.6, 12], B: [98.8, 12], C: [98.8, 0] },
        els: [
          { id: "AB", line: ["A", "B"], c: "r" },
          { id: "BC", line: ["B", "C"], c: "b" },
          { id: "AC", line: ["A", "C"], c: "y" },
        ],
      },
      d28: {
        // XXVIII: obtuse angled: red base, yellow side, blue the longest.
        pts: { A: [73.2, 16.9], B: [88.5, 16.9], C: [98.6, 0] },
        els: [
          { id: "AB", line: ["A", "B"], c: "r" },
          { id: "BC", line: ["B", "C"], c: "y" },
          { id: "AC", line: ["A", "C"], c: "b" },
        ],
      },
      d29: {
        // XXIX: acute angled: yellow, red and blue sides.
        pts: { A: [77.4, 10.1], B: [96.7, 0], C: [97.7, 12.8] },
        els: [
          { id: "AB", line: ["A", "B"], c: "y" },
          { id: "BC", line: ["B", "C"], c: "r" },
          { id: "CA", line: ["C", "A"], c: "b" },
        ],
      },
      d30: {
        // XXX: a square: black top, blue and yellow sides, red foot.
        pts: { A: [83.7, 0], B: [99.5, 0], C: [99.5, 15.8], D: [83.7, 15.8] },
        els: [
          { id: "AB", line: ["A", "B"], c: "k" },
          { id: "AD", line: ["A", "D"], c: "b" },
          { id: "BC", line: ["B", "C"], c: "y" },
          { id: "DC", line: ["D", "C"], c: "r" },
        ],
      },
      d31: {
        // XXXI: a rhombus, coloured as the square.
        pts: { A: [82.5, 0], B: [98.5, 0], C: [94.8, 15.6], D: [78.8, 15.6] },
        els: [
          { id: "AB", line: ["A", "B"], c: "k" },
          { id: "AD", line: ["A", "D"], c: "b" },
          { id: "BC", line: ["B", "C"], c: "y" },
          { id: "DC", line: ["D", "C"], c: "r" },
        ],
      },
      d32: {
        // XXXII: an oblong: blue top and foot, red ends.
        pts: { A: [69.3, 0], B: [98.7, 0], C: [98.7, 10.7], D: [69.3, 10.7] },
        els: [
          { id: "AB", line: ["A", "B"], c: "b" },
          { id: "DC", line: ["D", "C"], c: "b" },
          { id: "AD", line: ["A", "D"], c: "r" },
          { id: "BC", line: ["B", "C"], c: "r" },
        ],
      },
    },
    body: [
      { k: "fig", plate: "d24", at: "right" },
      { k: "h", text: "XXIV." },
      { k: "p", text: "A triangle whoſe three ſides are equal, is ſaid to be equilateral.", indent: 1 },
      { k: "clear" },
      { k: "fig", plate: "d25", at: "right" },
      { k: "h", text: "XXV." },
      { k: "p", text: "A triangle which has only two ſides equal is called an iſoſceles triangle.", indent: 1 },
      { k: "clear" },
      { k: "h", text: "XXVI." },
      { k: "p", text: "A ſcalene triangle is one which has no two ſides equal.", align: "centre" },
      { k: "h", text: "XXVII." },
      { k: "fig", plate: "d27", at: "right" },
      { k: "p", text: "A right angled triangle is that which has a right angle.", indent: 1 },
      { k: "clear" },
      { k: "fig", plate: "d28", at: "right" },
      { k: "h", text: "XXVIII." },
      { k: "p", text: "An obtuſe angled triangle is that which has an obtuſe angle.", indent: 1 },
      { k: "clear" },
      { k: "fig", plate: "d29", at: "right" },
      { k: "h", text: "XXIX." },
      { k: "p", text: "An acute angled triangle is that which has three acute angles.", indent: 1 },
      { k: "clear" },
      { k: "fig", plate: "d30", at: "right" },
      { k: "h", text: "XXX." },
      {
        k: "p",
        text: "Of four-ſided figures, a ſquare is that which has all its ſides equal, and all its angles right angles.",
        indent: 1,
      },
      { k: "clear" },
      { k: "fig", plate: "d31", at: "right" },
      { k: "h", text: "XXXI." },
      { k: "p", text: "A rhombus is that which has all its ſides equal, but its angles are not right angles.", indent: 1 },
      { k: "clear" },
      { k: "h", text: "XXXII." },
      { k: "fig", plate: "d32", at: "right" },
      { k: "p", text: "An oblong is that which has all its angles right angles, but has not all its ſides equal.", indent: 1 },
      { k: "clear" },
    ],
  },

  // ---------------------------------------------------------------- xxii: Definitions XXXIII-XXXV, Postulates, Axioms I-II
  {
    head: "BOOK I. POSTULATES.",
    folio: "xxii",
    plates: {
      d33: {
        // XXXIII: a rhomboid: blue top and foot, red sides.
        pts: { A: [12.3, 0], B: [35.4, 0], C: [26, 14], D: [2.9, 14] },
        els: [
          { id: "AB", line: ["A", "B"], c: "b" },
          { id: "DC", line: ["D", "C"], c: "b" },
          { id: "AD", line: ["A", "D"], c: "r" },
          { id: "BC", line: ["B", "C"], c: "r" },
        ],
      },
      d35: {
        // XXXV: parallels, yellow over red.
        pts: { A: [0.8, 0], B: [29.6, 0], C: [0.8, 5.7], D: [29.6, 5.7] },
        els: [
          { id: "AB", line: ["A", "B"], c: "y" },
          { id: "CD", line: ["C", "D"], c: "r" },
        ],
      },
    },
    body: [
      { k: "h", text: "XXXIII." },
      { k: "fig", plate: "d33", at: "left" },
      {
        k: "p",
        text: "A rhomboid is that which has its oppoſite ſides equal to one another, but all its ſides are not equal, nor its angles right angles.",
      },
      { k: "clear" },
      { k: "h", text: "XXXIV." },
      { k: "p", text: "All other quadrilateral figures are called trapeziums.", align: "centre" },
      { k: "h", text: "XXXV." },
      { k: "fig", plate: "d35", at: "left", dy: 0.5 },
      {
        k: "p",
        text: "Parallel ſtraight lines are ſuch as are in the ſame plane, and which being produced continually in both directions, would never meet.",
      },
      { k: "clear" },
      { k: "h", text: "POSTULATES." },
      { k: "h", text: "I." },
      {
        k: "p",
        text: "Let it be granted that a ſtraight line may be drawn from any one point to any other point.",
        indent: 1,
      },
      { k: "h", text: "II." },
      {
        k: "p",
        text: "Let it be granted that a finite ſtraight line may be produced to any length in a ſtraight line.",
        indent: 1,
      },
      { k: "h", text: "III." },
      {
        k: "p",
        text: "Let it be granted that a circle may be deſcribed with any centre at any diſtance from that centre.",
        indent: 1,
      },
      { k: "h", text: "AXIOMS." },
      { k: "h", text: "I." },
      { k: "p", text: "Magnitudes which are equal to the ſame are equal to each other.", indent: 1 },
      { k: "h", text: "II." },
      { k: "p", text: "If equals be added to equals the ſums will be equal.", indent: 1 },
    ],
  },

  // ---------------------------------------------------------------- xxiii: Axioms III-XII
  {
    head: "BOOK I. AXIOMS.",
    folio: "xxiii",
    plates: {
      ax12: {
        // XII: a black line crossed by a red line and, lower, a blue one; the interior angles on
        // the right yellow (under the red) and red (over the blue). Printed as quarter circles.
        // tR, tB: the two lines as the text sets them, one close over the other.
        pts: {
          T: [102, 0],
          Bo: [102, 38.5],
          R1: [91.3, 5.1],
          R2: [124.7, 5.1],
          V1: [102, 5.1],
          B1: [91.1, 27.4],
          B2: [130.1, 27.4],
          V2: [102, 27.4],
          t1: [91.1, 0],
          t2: [106.1, 0],
          t3: [91.1, 2.8],
          t4: [106.1, 2.8],
        },
        els: [
          { id: "aY", angle: ["R2", "V1", "Bo"], c: "y", r: 9.5 },
          { id: "aR", angle: ["T", "V2", "B2"], c: "r", r: 9.5 },
          { id: "R", line: ["R1", "R2"], c: "r" },
          { id: "B", line: ["B1", "B2"], c: "b" },
          { id: "K", line: ["T", "Bo"], c: "k" },
          { id: "tR", line: ["t1", "t2"], c: "r", hide: true },
          { id: "tB", line: ["t3", "t4"], c: "b", hide: true },
        ],
      },
    },
    body: [
      { k: "h", text: "III." },
      { k: "p", text: "If equals be taken away from equals the remainders will be equal.", indent: 1 },
      { k: "h", text: "IV." },
      { k: "p", text: "If equals be added to unequals the ſums will be unequal.", indent: 1 },
      { k: "h", text: "V." },
      { k: "p", text: "If equals be taken away from unequals the remainders will be unequal.", indent: 1 },
      { k: "h", text: "VI." },
      { k: "p", text: "The doubles of the ſame or equal magnitudes are equal.", indent: 1 },
      { k: "h", text: "VII." },
      { k: "p", text: "The halves of the ſame or equal magnitudes are equal.", indent: 1 },
      { k: "h", text: "VIII." },
      {
        k: "p",
        text: "Magnitudes which coincide with one another, or exactly fill the ſame ſpace, are equal.",
        indent: 1,
      },
      { k: "h", text: "IX." },
      { k: "p", text: "The whole is greater than its part.", align: "centre" },
      { k: "h", text: "X." },
      { k: "p", text: "Two ſtraight lines cannot include a ſpace.", align: "centre" },
      { k: "h", text: "XI." },
      { k: "p", text: "All right angles are equal.", align: "centre" },
      { k: "h", text: "XII." },
      { k: "fig", plate: "ax12", at: "right" },
      {
        k: "p",
        text: "If two ſtraight lines ({tR tB@0.7}) meet a third ſtraight line ({K}) ſo as to make the two interior angles ({aY} and {aR}) on the ſame ſide leſs than two right angles, theſe two ſtraight lines will meet if they be produced on that ſide on which the angles are leſs than two right angles.",
        indent: 1,
      },
      { k: "clear" },
    ],
  },

  // ---------------------------------------------------------------- 1: Prop. I
  {
    folio: "B",
    folioAt: "foot",
    plates: {
      fig: {
        // A at the black line's left end, B its right; C the apex. The blue circle about A through B,
        // the red about B through A. The circles run past the measure into the outer margin, as printed.
        pts: { A: [82.03, 0], B: [106.38, 0], C: [94.2, -21.08] },
        els: [
          { id: "cA", circle: ["A", "B"], c: "b" },
          { id: "cB", circle: ["B", "A"], c: "r" },
          { id: "AB", line: ["A", "B"], c: "k" },
          { id: "AC", line: ["A", "C"], c: "y" },
          { id: "BC", line: ["B", "C"], c: "r" },
        ],
      },
    },
    body: [
      { k: "title", lines: ["BOOK I.", "PROPOSITION I. PROBLEM."] },
      { k: "fig", plate: "fig", at: "right" },
      { k: "enun", text: "On a given finite ſtraight line ({AB}) to deſcribe an equilateral triangle." },
      { k: "p", text: "Deſcribe {cA AB@3.4} and", indent: 1.5, gap: 1 },
      { k: "p", text: "{cB AB@3.4} (poſtulate 3.); draw {AC} and {BC} (poſt. 1.)." },
      { k: "p", text: "then will {AC BC AB} be equilateral.", indent: 4.7 },
      { k: "clear" },
      { k: "p", text: "For {AB} = {AC} (def. 15.);", indent: 4, gap: 1 },
      { k: "p", text: "and {AB} = {BC} (def. 15.),", indent: 4 },
      { k: "p", text: "∴ {AC} = {BC} (axiom. 1.);", indent: 4 },
      { k: "p", text: "and therefore {AC BC AB} is the equilateral triangle required." },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 2: Prop. II
  {
    head: "BOOK I. PROP. II. PROB.",
    folio: "2",
    plates: {
      fig: {
        // A the given point, BC the given line (black). DAB the equilateral triangle on the dotted AB;
        // DB produced (yellow) to G on the blue circle about B through C; the red circle about D
        // through G; DA produced (blue) to L on it, so AL = BC. The red circle runs into the inner
        // margin, as printed. T1 T2 T3: the triangle upright, as the text draws it.
        pts: {
          A: [12.58, 34.49],
          B: [3.63, 44.06],
          C: [-14.46, 40.89],
          D: [-0.18, 31.52],
          G: [8.97, 61.63],
          L: [30.46, 38.65],
          T1: [-4.68, 34.61],
          T2: [4.32, 34.61],
          T3: [-0.18, 26.82],
        },
        els: [
          { id: "cD", circle: ["D", "G"], c: "r" },
          { id: "cB", circle: ["B", "C"], c: "b" },
          { id: "BC", line: ["B", "C"], c: "k" },
          { id: "AB", line: ["A", "B"], c: "k", dash: 1 },
          { id: "DA", line: ["D", "A"], c: "r" },
          { id: "DB", line: ["D", "B"], c: "r" },
          { id: "BG", line: ["B", "G"], c: "y" },
          { id: "AL", line: ["A", "L"], c: "b" },
          { id: "t1", line: ["T3", "T1"], c: "r", hide: true },
          { id: "t2", line: ["T3", "T2"], c: "r", hide: true },
          { id: "t3", line: ["T1", "T2"], c: "k", dash: 1, hide: true },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "left" },
      { k: "enun", text: "From a given point ({DA+AL}), to draw a ſtraight line equal to a given finite ſtraight line ({BC})." },
      { k: "p", text: "Draw {AB} (poſt. 1.), deſcribe", indent: 0.8, gap: 1 },
      { k: "p", text: "{t1 t2 t3} (pr. 1.), produce {DB} (poſt." },
      { k: "p", text: "2.), deſcribe {cB BC@2.3} (poſt. 3.), and" },
      { k: "clear" },
      { k: "p", text: "{cD DB BG@3.5} (poſt. 3.); produce {DA} (poſt. 2.), then", indent: 0.4 },
      { k: "p", text: "{AL} is the line required.", indent: 6.4 },
      { k: "p", text: "For {BG+DB} = {DA+AL} (def. 15.),", indent: 1.2, gap: 1 },
      { k: "p", text: "and {DB} = {DA} (conſt.), ∴ {BG} = {AL}" },
      { k: "p", text: "(ax. 3.), but (def. 15.) {BC} = {BG} = {AL};" },
      { k: "p", text: "∴ {AL} drawn from the given point ({DA+AL})," },
      { k: "p", text: "is equal the given line {BC}." },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 3: Prop. III
  {
    head: "BOOK I. PROP. III. PROB.",
    folio: "3",
    plates: {
      fig: {
        // The greater line AB: black AE, dotted EB beyond the circle. The lesser C (blue) stands apart.
        // AD (red) drawn equal to C; the blue circle about A through D cuts AB at E. Runs into the outer
        // margin, as printed.
        pts: { A: [87.67, 32.64], E: [120.31, 32.64], B: [133.26, 32.64], D: [110.1, 8.92], C1: [126.28, 33.76], C2: [126.28, 66.4] },
        els: [
          { id: "cA", circle: ["A", "D"], c: "b" },
          { id: "AE", line: ["A", "E"], c: "k" },
          { id: "EB", line: ["E", "B"], c: "k", dash: 1 },
          { id: "AD", line: ["A", "D"], c: "r" },
          { id: "C", line: ["C1", "C2"], c: "b" },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "right" },
      { k: "enun", text: "From the greater ({AE+EB}) of two given ſtraight lines, to cut off a part equal to the leſs ({C})." },
      { k: "clear" },
      { k: "p", text: "Draw {AD} = {C} (pr. 2.); deſcribe", indent: 1.1, gap: 1 },
      { k: "p", text: "{cA AD@3.6} (poſt. 3 .), then {C} = {AE}." },
      { k: "p", text: "For {AD} = {AE} (def. 15.),", indent: 3.2, gap: 1 },
      { k: "p", text: "and {C} = {AD} (conſt.);", indent: 3.25 },
      { k: "p", text: "∴ {C} = {AE} (ax. 1.).", indent: 3.5 },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 4: Prop. IV
  {
    head: "BOOK I. PROP. IV. THEOR.",
    folio: "4",
    plates: {
      fig: {
        // Two equal triangles side by side, the second the first moved right: ABC and DEF, red AB,
        // blue AC, black base BC; angles yellow at the apex, blue at B, red at C. The first stands in
        // the inner margin, as printed.
        pts: { A: [-3.95, 0], B: [-31.58, 52.86], C: [12.15, 36.38], D: [39.4, 0], E: [11.76, 52.86], F: [55.5, 36.38] },
        els: [
          { id: "aA", angle: ["B", "A", "C"], c: "y", r: 16.7 },
          { id: "aB", angle: ["A", "B", "C"], c: "b", r: 14.3 },
          { id: "aC", angle: ["A", "C", "B"], c: "r", r: 11.6 },
          { id: "aD", angle: ["E", "D", "F"], c: "y", r: 16.7 },
          { id: "aE", angle: ["D", "E", "F"], c: "b", r: 14.3 },
          { id: "aF", angle: ["D", "F", "E"], c: "r", r: 11.6 },
          { id: "AB", line: ["A", "B"], c: "r" },
          { id: "AC", line: ["A", "C"], c: "b" },
          { id: "BC", line: ["B", "C"], c: "k" },
          { id: "DE", line: ["D", "E"], c: "r" },
          { id: "DF", line: ["D", "F"], c: "b" },
          { id: "EF", line: ["E", "F"], c: "k" },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "left" },
      {
        k: "enun",
        text: "If two triangles have two ſides of the one reſpectively equal to two ſides of the other, ({AB} to {DE} and {AC} to {DF}) and the angles ({aA@1.3} and {aD@1.3}) contained by thoſe equal ſides alſo equal; then their baſes or their ſides ({BC} and {EF}) are alſo equal: and the remaining and their remaining angles oppoſite to equal ſides are reſpectively equal ({aB@1.1} = {aE@1.1} and {aC@1.4} = {aF@1.4}): and the triangles are equal in every reſpect.",
      },
      { k: "clear" },
      { k: "p", text: "Let the two triangles be conceived, to be ſo placed, that", indent: 0.8, gap: 1 },
      { k: "p", text: "the vertex of the one of the equal angles, {aA@1.3} or {aD@1.3};" },
      { k: "p", text: "ſhall fall upon that of the other, and {AB} to coincide" },
      { k: "p", text: "with {DE}, then will {AC} coincide with {DF} if ap-" },
      { k: "p", text: "plied: conſequently {BC} will coincide with {EF}," },
      { k: "p", text: "or two ſtraight lines will encloſe a ſpace, which is impoſſible" },
      { k: "p", text: "(ax. 10), therefore {BC} = {EF}, {aB@1.1} = {aE@1.1}" },
      { k: "p", text: "and {aC@1.7} = {aF@1.7}, and as the triangles {AB AC BC@2.4} and {DE DF EF@2.4}" },
      { k: "p", text: "coincide, when applied, they are equal in every reſpect." },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 5: Prop. V
  {
    head: "BOOK I. PROP. V. THEOR.",
    folio: "5",
    plates: {
      fig: {
        // Isosceles ABC (red sides, black base); AB, AC produced by equal yellow BD, CE; blue CD, BE
        // crossing. Angles: black at A; at B and C blue above the base, yellow below it (between the
        // base and the blue lines); red at D and E. Runs into the outer margin, as printed.
        // oB, oBl / oC, oCl: the outlined (unfilled) part of the external angles DBC, ECB, which the
        // text draws as a black outline beside the yellow.
        pts: {
          A: [92.95, 0],
          B: [75.04, 40.16],
          C: [110.85, 40.16],
          D: [61.68, 70.1],
          E: [124.21, 70.1],
          pBE: [82.04, 44.42],
          pBD: [71.7, 47.64],
          pCE: [114.19, 47.64],
          pCD: [103.85, 44.42],
        },
        els: [
          { id: "aA", angle: ["B", "A", "C"], c: "k", r: 6.4 },
          { id: "bB", angle: ["A", "B", "C"], c: "b", r: 8.1 },
          { id: "yB", angle: ["C", "B", "E"], c: "y", r: 7.4 },
          { id: "bC", angle: ["A", "C", "B"], c: "b", r: 8.1 },
          { id: "yC", angle: ["B", "C", "D"], c: "y", r: 7.4 },
          { id: "rD", angle: ["A", "D", "C"], c: "r", r: 9.3 },
          { id: "rE", angle: ["A", "E", "B"], c: "r", r: 9.3 },
          { id: "AB", line: ["A", "B"], c: "r" },
          { id: "AC", line: ["A", "C"], c: "r" },
          { id: "BD", line: ["B", "D"], c: "y" },
          { id: "CE", line: ["C", "E"], c: "y" },
          { id: "BC", line: ["B", "C"], c: "k" },
          { id: "BE", line: ["B", "E"], c: "b" },
          { id: "CD", line: ["C", "D"], c: "b" },
          { id: "oB", arc: ["B", "pBE", "pBD"], c: "k", hide: true },
          { id: "oBl", line: ["B", "pBD"], c: "k", hide: true },
          { id: "oC", arc: ["C", "pCE", "pCD"], c: "k", hide: true },
          { id: "oCl", line: ["C", "pCE"], c: "k", hide: true },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "right" },
      {
        k: "enun",
        text: "In any iſoſceles triangle {AB AC BC} if the equal ſides be produced, the external angles at the baſe are equal, and the internal angles at the baſe are alſo equal.",
      },
      { k: "p", text: "Produce {AB}, and", indent: 1.1, gap: 1 },
      { k: "p", text: "{AC}, (poſt. 2.), take" },
      { k: "p", text: "{BD} = {CE}, (pr. 3.);" },
      { k: "p", text: "draw {CD} and {BE}." },
      { k: "clear" },
      { k: "p", text: "Then in {aA AB BD AC CD@4.2} and {aA AC CE AB BE@4.2} we have,", indent: 1.5 },
      { k: "p", text: "{AB+BD} = {AC+CE} (conſt.), {aA} common to" },
      { k: "p", text: "both, and {AC} = {AB} (hyp.) ∴ {bC yC@1.7} = {bB yB@1.7}," },
      { k: "p", text: "{CD} = {BE} and {rD@1.1} = {rE@1.1} (pr. 4.).", indent: 1.3 },
      { k: "p", text: "Again in {BC BD CD@2.1} and {BC CE BE@2.1} we have {BD} = {CE}," },
      { k: "p", text: "{rD@1.1} = {rE@1.1} and {CD} = {BE}, ∴", indent: 1.5 },
      { k: "p", text: "{yB oB oBl@1.7} = {yC oC oCl@1.7} and {yC} = {yB} (pr. 4.) but" },
      { k: "p", text: "{bB yB@2} = {bC yC@2}, ∴ {bB@1.3} = {bC@1.3} (ax. 3.)", indent: 1.9 },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 6: Prop. VI
  {
    head: "BOOK I. PROP. VI. THEOR.",
    folio: "6",
    plates: {
      fig: {
        // Triangle ABC on a red base BC, blue CA; the side BA black from B to D, dotted from D to A;
        // yellow DC. Yellow angle at B, black at C. A reductio figure: drawn, as printed, with BA the
        // longer side and D where the print has it (an exact BD = CA would put D almost on A).
        // In the inner margin, as printed.
        pts: { A: [2.01, 0], B: [-31.66, 64.09], C: [31.89, 64.09], D: [-6.75, 16.66] },
        els: [
          { id: "yB", angle: ["C", "B", "A"], c: "y", r: 14.7 },
          { id: "kC", angle: ["B", "C", "A"], c: "k", r: 13.9 },
          { id: "BC", line: ["B", "C"], c: "r" },
          { id: "CA", line: ["C", "A"], c: "b" },
          { id: "BD", line: ["B", "D"], c: "k" },
          { id: "DA", line: ["D", "A"], c: "k", dash: 1 },
          { id: "DC", line: ["D", "C"], c: "y" },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "left" },
      {
        k: "enun",
        text: "In any triangle ({BD DA CA BC@2}) if two angles ({yB@1.25} and {kC@1.25}) are equal, the ſides ({BD+DA} and {CA}) oppoſite to them are alſo equal.",
      },
      { k: "p", text: "For if the ſides be not equal, let one", indent: 0.85, gap: 1 },
      { k: "p", text: "of them {BD+DA} be greater than the" },
      { k: "p", text: "other {CA}, and from it cut off" },
      { k: "p", text: "{BD} = {CA} (pr. 3.), draw" },
      { k: "p", text: "{DC}." },
      { k: "clear" },
      { k: "p", text: "Then in {BD DC BC@1.5} and {BD DA CA BC@2.1}, {BD} = {CA},", indent: 0.9, gap: 1 },
      { k: "p", text: "(conſt.) {yB@1.3} = {kC@1.3} (hyp.) and {BC} common," },
      { k: "p", text: "∴ the triangles are equal (pr. 4.) a part equal to the whole," },
      { k: "p", text: "which is abſurd; ∴ neither of the ſides {BD+DA} or" },
      { k: "p", text: "{CA} is greater than the other, ∴ hence they are" },
      { k: "p", text: "equal ." },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 7: Prop. VII
  {
    head: "BOOK I. PROP. VII. THEOR.",
    folio: "7",
    plates: {
      fig: {
        // The black base AB; above it the two triangles of the text, vertices C and D (red AC, AD;
        // blue BC, BD; dotted CD); at C a black angle (ACB) and a red one (BCD); at D blue (CDA) and
        // yellow (ADB). Below the base the case of a vertex within: E and F (red AE, AF produced
        // dotted; blue BE, BF; dotted EF) with their angles. A reductio figure, so not exact: the
        // points are where the print has them. Runs into the outer margin, as printed.
        pts: {
          A: [80.7, 43.75],
          B: [133.2, 43.75],
          C: [107.03, 0],
          D: [124.38, 0.23],
          E: [116.25, 70.31],
          F: [116.64, 89.06],
          pE: [127.2, 78.5],
          pF: [124.89, 99.47],
        },
        els: [
          { id: "kC", angle: ["A", "C", "B"], c: "k", r: 6.6 },
          { id: "rC", angle: ["B", "C", "D"], c: "r", r: 7 },
          { id: "bD", angle: ["C", "D", "A"], c: "b", r: 6.1 },
          { id: "yD", angle: ["A", "D", "B"], c: "y", r: 7.4 },
          { id: "yE", angle: ["B", "E", "pE"], c: "y", r: 5.5 },
          { id: "bE", angle: ["pE", "E", "F"], c: "b", r: 3.9 },
          { id: "rF", angle: ["E", "F", "B"], c: "r", r: 4.7 },
          { id: "kF", angle: ["B", "F", "pF"], c: "k", r: 10.2 },
          { id: "AB", line: ["A", "B"], c: "k" },
          { id: "AC", line: ["A", "C"], c: "r" },
          { id: "AD", line: ["A", "D"], c: "r" },
          { id: "BC", line: ["B", "C"], c: "b" },
          { id: "BD", line: ["B", "D"], c: "b" },
          { id: "CD", line: ["C", "D"], c: "k", dash: 1 },
          { id: "AE", line: ["A", "E"], c: "r" },
          { id: "AF", line: ["A", "F"], c: "r" },
          { id: "EpE", line: ["E", "pE"], c: "r", dash: 1 },
          { id: "FpF", line: ["F", "pF"], c: "r", dash: 1 },
          { id: "BE", line: ["B", "E"], c: "b" },
          { id: "BF", line: ["B", "F"], c: "b" },
          { id: "EF", line: ["E", "F"], c: "k", dash: 1 },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "right" },
      {
        k: "enun",
        text: "On the ſame baſe ({AB}), and on the ſame ſide of it there cannot be two triangles having their conterminous ſides ({AC} and {AD}, {BC} and {BD}) at both extremities of the baſe, equal to each other.",
      },
      { k: "p", text: "When two triangles ſtand on the ſame baſe,", indent: 0.75, gap: 1 },
      { k: "p", text: "and on the ſame ſide of it, the vertex of the one" },
      { k: "p", text: "ſhall either fall outſide of the other triangle, or" },
      { k: "p", text: "within it; or, laſtly, on one of its ſides." },
      { k: "p", text: "If it be poſſible let the two triangles be con-", indent: 0.7, gap: 1 },
      { k: "p", text: "⎧{AC} = {AD}⎫", indent: 4.1 },
      { k: "p", text: "ſtructed ſo that ⎩{BC} = {BD}⎭, then" },
      { k: "p", text: "draw {CD} and,", indent: 3.75 },
      { k: "p", text: "{kC rC@1.9} = {bD@1.1} (pr. 5.)", indent: 4.3 },
      { k: "clear" },
      { k: "p", text: "∴ {rC@1.1} ⊐ {bD@1.1} and", indent: 4.2 },
      { k: "p", text: "∴ {rC@1.1} ⊐ {bD yD@1.8} ⎫", indent: 4.2 },
      { k: "p", text: "⎬ which is abſurd,", indent: 10.5 },
      { k: "p", text: "but (pr. 5.) {rC@1.1} = {bD yD@1.8} ⎭", indent: 1.5 },
      { k: "p", text: "therefore the two triangles cannot have their conterminous" },
      { k: "p", text: "ſides equal at both extremities of the baſe." },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 8: Prop. VIII
  {
    head: "BOOK I. PROP. VIII. THEOR.",
    folio: "8",
    plates: {
      fig: {
        // Two equal triangles side by side, the second the first moved right: ABC and DEF, red AB,
        // blue AC, black base BC, a black angle at the apex. The first stands in the inner margin,
        // as printed.
        pts: { A: [-20.28, 0.31], B: [-34.11, 66.36], C: [9.01, 50.66], D: [24.16, 0], E: [10.33, 66.05], F: [53.46, 50.35] },
        els: [
          { id: "aA", angle: ["B", "A", "C"], c: "k", r: 14.8 },
          { id: "aD", angle: ["E", "D", "F"], c: "k", r: 14.8 },
          { id: "AB", line: ["A", "B"], c: "r" },
          { id: "AC", line: ["A", "C"], c: "b" },
          { id: "BC", line: ["B", "C"], c: "k" },
          { id: "DE", line: ["D", "E"], c: "r" },
          { id: "DF", line: ["D", "F"], c: "b" },
          { id: "EF", line: ["E", "F"], c: "k" },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "left" },
      {
        k: "enun",
        text: "If two triangles have two ſides of the one reſpectively equal to two ſides of the other ({AC} = {DF} and {AB} = {DE}), and alſo their baſes ({BC} = {EF}), equal; then the angles ({aA@1.4} and {aD@1.4}) contained by their equal ſides are alſo equal.",
      },
      { k: "clear" },
      { k: "p", text: "If the equal baſes {BC} and {EF} be conceived", indent: 0.7, gap: 1 },
      { k: "p", text: "to be placed one upon the other, ſo that the triangles ſhall" },
      { k: "p", text: "lie at the ſame ſide of them, and that the equal ſides" },
      { k: "p", text: "{AB} and {DE}, {AC} and {DF} be con-" },
      { k: "p", text: "terminous, the vertex of the one muſt fall on the vertex" },
      { k: "p", text: "of the other; for to ſuppoſe them not coincident would" },
      { k: "p", text: "contradict the laſt propoſition." },
      { k: "p", text: "Therefore the ſides {AB} and {AC}, being coin-", indent: 0.7, gap: 1 },
      { k: "p", text: "cident with {DE} and {DF},", indent: 2.9 },
      { k: "p", text: "∴ {aA@1.7} = {aD@1.7}.", indent: 5.6 },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 9: Prop. IX
  {
    head: "BOOK I. PROP. IX. PROB.",
    folio: "9",
    plates: {
      fig: {
        // The given angle at A, its arms red to B and C (AB = AC) and dotted beyond; yellow BC; the
        // equilateral triangle BCF below it (blue BF, CF); black AF bisecting the angle, blue on its
        // left, yellow on its right. Runs into the outer margin, as printed.
        pts: { A: [101, 0], B: [80.39, 33.28], C: [121.62, 33.28], F: [101, 68.99], pB: [68.19, 52.98], pC: [133.82, 52.98] },
        els: [
          { id: "bA", angle: ["B", "A", "F"], c: "b", r: 11.2 },
          { id: "yA", angle: ["F", "A", "C"], c: "y", r: 11.2 },
          { id: "AB", line: ["A", "B"], c: "r" },
          { id: "AC", line: ["A", "C"], c: "r" },
          { id: "BpB", line: ["B", "pB"], c: "r", dash: 1 },
          { id: "CpC", line: ["C", "pC"], c: "r", dash: 1 },
          { id: "BC", line: ["B", "C"], c: "y" },
          { id: "BF", line: ["B", "F"], c: "b" },
          { id: "CF", line: ["C", "F"], c: "b" },
          { id: "AF", line: ["A", "F"], c: "k" },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "right" },
      { k: "enun", text: "To biſect a given rectilinear angle ({bA yA@1.7})." },
      { k: "p", text: "Take {AB} = {AC} (pr. 3.)", gap: 1 },
      { k: "p", text: "draw {BC}, upon which", indent: 1.1 },
      { k: "p", text: "deſcribe {BC BF CF} (pr. 1.),", indent: 2.4 },
      { k: "p", text: "draw {AF}.", indent: 3.3 },
      { k: "clear" },
      { k: "p", text: "Becauſe {AB} = {AC} (conſt.)", indent: 2.7, gap: 1 },
      { k: "p", text: "and {AF} common to the two triangles", indent: 2.25 },
      { k: "p", text: "and {BF} = {CF} (conſt.),", indent: 3.3 },
      { k: "p", text: "∴ {bA@1.8} = {yA@1.8} (pr. 8.)", indent: 4.8 },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 10: Prop. X
  {
    head: "BOOK I. PROP. X. PROB.",
    folio: "10",
    plates: {
      fig: {
        // The given line AB, black to its midpoint D and dotted beyond; the equilateral triangle ABC
        // on it (yellow AC, blue BC); red CD bisecting the angle at C, blue on its left, yellow on its
        // right. In the inner margin, as printed.
        pts: { A: [-37.98, 54.78], B: [25.27, 54.78], C: [-6.36, 0], D: [-6.36, 54.78] },
        els: [
          { id: "bC", angle: ["A", "C", "D"], c: "b", r: 17.8 },
          { id: "yC", angle: ["D", "C", "B"], c: "y", r: 17.8 },
          { id: "AC", line: ["A", "C"], c: "y" },
          { id: "BC", line: ["B", "C"], c: "b" },
          { id: "CD", line: ["C", "D"], c: "r" },
          { id: "AD", line: ["A", "D"], c: "k" },
          { id: "DB", line: ["D", "B"], c: "k", dash: 1 },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "left" },
      { k: "enun", text: "To biſect a given finite ſtraight line ({AD+DB})." },
      { k: "p", text: "Conſtruct {AC BC AD DB@2.6} (pr. 1.),", indent: 1.1, gap: 2 },
      { k: "clear" },
      { k: "p", text: "draw {CD}, making {bC@1.9} = {yC@1.9} (pr. 9.).", indent: 0.2, gap: 1 },
      { k: "p", text: "Then {AD} = {DB} by (pr. 4.),", indent: 2.6 },
      { k: "p", text: "for {AC} = {BC} (conſt.) {bC@2} = {yC@2}" },
      { k: "p", text: "and {CD} common to the two triangles.", indent: 1.4 },
      { k: "p", text: "Therefore the given line is biſected.", indent: 2.7, gap: 1 },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 11: Prop. XI
  {
    head: "BOOK I. PROP. XI. PROB.",
    folio: "11",
    plates: {
      fig: {
        // The given line: dotted black, black DC, red CE (DC = CE), dotted red; C the given point.
        // The equilateral triangle DEF on DE (blue sides); yellow CF, the perpendicular, with the red
        // angle DCF and the blue FCE at its foot. Runs into the outer margin, as printed.
        pts: { C: [86.12, 55.86], D: [53.88, 55.86], E: [118.37, 55.86], F: [86.12, 0], X1: [40.7, 55.86], X2: [132.87, 55.86] },
        els: [
          { id: "rC", angle: ["D", "C", "F"], c: "r", r: 11.6 },
          { id: "bC", angle: ["F", "C", "E"], c: "b", r: 11.6 },
          { id: "DF", line: ["D", "F"], c: "b" },
          { id: "EF", line: ["E", "F"], c: "b" },
          { id: "CF", line: ["C", "F"], c: "y" },
          { id: "X1D", line: ["X1", "D"], c: "k", dash: 1 },
          { id: "DC", line: ["D", "C"], c: "k" },
          { id: "CE", line: ["C", "E"], c: "r" },
          { id: "EX2", line: ["E", "X2"], c: "r", dash: 1 },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "right" },
      { k: "enun", text: "From a given point ({DC+CE}), in a given ſtraight line ({DC+CE}), to draw a perpendicular." },
      { k: "clear" },
      { k: "p", text: "Take any point ({CE+EX2}) in the given line,", indent: 2, gap: 1 },
      { k: "p", text: "cut off {DC} = {CE} (pr. 3.),", indent: 2.9 },
      { k: "p", text: "conſtruct {DF EF DC CE@2.7} (pr. 1.),", indent: 4.6 },
      { k: "p", text: "draw {CF} and it ſhall be perpendicular to", indent: 1.7 },
      { k: "p", text: "the given line.", indent: 6.9 },
      { k: "p", text: "For {DF} = {EF} (conſt.)", indent: 3.6, gap: 1 },
      { k: "p", text: "{DC} = {CE} (conſt.)", indent: 4.3 },
      { k: "p", text: "and {CF} common to the two triangles.", indent: 2.15 },
      { k: "p", text: "Therefore {rC@1.6} = {bC@1.6} (pr. 8.)", indent: 3.8, gap: 1 },
      { k: "p", text: "∴ {CF} ⊥ {DC+CE} (def. 10.).", indent: 3.3 },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 12: Prop. XII
  {
    head: "BOOK I. PROP. XII. PROB.",
    folio: "12",
    plates: {
      fig: {
        // The given line: dotted black, black GH, yellow HE (GH = HE), dotted yellow. C the given
        // point; the red circle about C cuts the line at G and E (its arc under the line solid, dotted
        // beyond G and E); blue CG, CE; red CH, the perpendicular, with the yellow angle GHC and the
        // blue CHE. Made exact with the line level (the print tilts it a degree or two). In the inner
        // margin, as printed.
        // tG, tE, tH: the tops of CG, CE, CH, as the text draws the point C; d1 d2: the black line the
        // text sets for "any distance".
        pts: {
          C: [10.23, 0],
          G: [-25.29, 43.42],
          H: [10.23, 43.42],
          E: [45.76, 43.42],
          PL: [-35.27, 32.82],
          PR: [55.33, 33.37],
          X1: [-34.24, 43.42],
          X2: [55.64, 43.42],
          tG: [1.35, 10.86],
          tE: [19.11, 10.86],
          tH: [10.23, 10.86],
          d1: [-25.29, 4.67],
          d2: [-5.66, 4.67],
        },
        els: [
          { id: "yH", angle: ["G", "H", "C"], c: "y", r: 11.3 },
          { id: "bH", angle: ["C", "H", "E"], c: "b", r: 11.3 },
          { id: "arc", arc: ["C", "E", "G"], c: "r" },
          { id: "arcL", arc: ["C", "G", "PL"], c: "r", dash: 1 },
          { id: "arcR", arc: ["C", "PR", "E"], c: "r", dash: 1 },
          { id: "X1G", line: ["X1", "G"], c: "k", dash: 1 },
          { id: "GH", line: ["G", "H"], c: "k" },
          { id: "HE", line: ["H", "E"], c: "y" },
          { id: "EX2", line: ["E", "X2"], c: "y", dash: 1 },
          { id: "CG", line: ["C", "G"], c: "b" },
          { id: "CE", line: ["C", "E"], c: "b" },
          { id: "CH", line: ["C", "H"], c: "r" },
          { id: "pG", line: ["C", "tG"], c: "b", hide: true },
          { id: "pE", line: ["C", "tE"], c: "b", hide: true },
          { id: "pH", line: ["C", "tH"], c: "r", hide: true },
          { id: "dist", line: ["d1", "d2"], c: "k", hide: true },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "left" },
      {
        k: "enun",
        text: "To draw a ſtraight line perpendicular to a given indefinite ſtraight line ({GH+HE}) from a given (point {pG pE pH@1.2}) without.",
      },
      { k: "clear" },
      { k: "p", text: "With the given point {pG pE pH@1.5} as centre, at one ſide of the", gap: 1 },
      { k: "p", text: "line, and any diſtance {dist} capable of extending to" },
      { k: "p", text: "the other ſide, deſcribe {arc@1.3},", indent: 2.4 },
      { k: "p", text: "Make {GH} = {HE} (pr. 10.)", indent: 2.6, gap: 0.5 },
      { k: "p", text: "draw {CG}, {CE} and {CH}.", indent: 2 },
      { k: "p", text: "then {CH} ⊥ {GH+HE}.", indent: 3.9 },
      { k: "p", text: "For (pr. 8.) ſince {GH} = {HE} (conſt.)", indent: 0.9, gap: 1 },
      { k: "p", text: "{CH} common to both,", indent: 4.4 },
      { k: "p", text: "and {CG} = {CE} (def. 15.)", indent: 2.6 },
      { k: "p", text: "∴ {yH@1.65} = {bH@1.65}, and", indent: 5 },
      { k: "p", text: "∴ {CH} ⊥ {GH+HE} (def. 10.).", indent: 2.4 },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 47: Prop. XLVI
  {
    head: "BOOK I. PROP. XLVI. PROB.",
    folio: "47",
    plates: {
      fig: {
        // The square on the given black AB (bottom): blue AD (left), red DC (top), yellow BC (right);
        // its right angles yellow at A, red at B, blue at C, black at D. Runs into the outer margin,
        // as printed.
        pts: { A: [70.7, 62.48], B: [133.18, 62.48], C: [133.18, 0], D: [70.7, 0] },
        els: [
          { id: "yA", angle: ["D", "A", "B"], c: "y", r: 13.3 },
          { id: "rB", angle: ["A", "B", "C"], c: "r", r: 13.3 },
          { id: "bC", angle: ["B", "C", "D"], c: "b", r: 13.3 },
          { id: "kD", angle: ["C", "D", "A"], c: "k", r: 13.3 },
          { id: "AD", line: ["A", "D"], c: "b" },
          { id: "DC", line: ["D", "C"], c: "r" },
          { id: "BC", line: ["B", "C"], c: "y" },
          { id: "AB", line: ["A", "B"], c: "k" },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "right" },
      { k: "enun", text: "Upon a given ſtraight line ({AB}) to conſtruct a ſquare." },
      { k: "p", text: "Draw {AD} ⊥ and = {AB}", gap: 1 },
      { k: "p", text: "(pr. 11. and 3.)", indent: 3.7 },
      { k: "p", text: "Draw {DC} ∥ {AB}, and meet-", gap: 0.5 },
      { k: "p", text: "ing {BC} drawn ∥ {AD}.", indent: 0.9 },
      { k: "clear" },
      { k: "p", text: "In {yA rB bC kD AD DC BC AB@3.5} {AD} = {AB} (conſt.)", indent: 1.3, gap: 0.5 },
      { k: "p", text: "{yA@1.7} = a right angle (conſt.)", indent: 4.1 },
      { k: "p", text: "∴ {rB@1.8} = {yA@1.8} = a right angle (pr. 29.),", indent: 1.5 },
      { k: "p", text: "and the remaining ſides and angles muſt", indent: 2.8 },
      { k: "p", text: "be equal, (pr. 34.)", indent: 6.1 },
      { k: "p", text: "and ∴ {yA rB bC kD AD DC BC AB@3.5} is a ſquare. (def. 27.)", indent: 2 },
      { k: "qed" },
    ],
  },

  // ---------------------------------------------------------------- 48: Prop. XLVII
  {
    head: "BOOK I. PROP. XLVII. THEOR.",
    folio: "48",
    plates: {
      fig: {
        // Right angled at A: yellow AB, blue AC, red hypotenuse BC. The square on AB black, on AC red;
        // the square BDEC on the hypotenuse cut by the dotted black AL (parallel to the red dashed CE)
        // into a yellow BMLD and a blue MCEL; blue dotted CK. Black BK and AE. At C the right angles
        // ACK and BCE yellow, ACB black. Exact: A on the circle on BC, the squares true squares. In the
        // inner margin, as printed.
        // t1*: the triangle ACE as the text draws it (blue below BC, outlined above);
        // t2*: the triangle BCK (red within the square on AC, outlined below it).
        pts: {
          A: [-13.23, 25.63],
          B: [-19.77, 38.58],
          C: [12.4, 38.58],
          D: [-19.77, 70.75],
          E: [12.4, 70.75],
          F: [-32.71, 32.04],
          G: [-26.17, 19.09],
          H: [-0.28, 0],
          K: [25.35, 12.95],
          L: [-13.23, 70.75],
          M: [-13.23, 38.58],
          P1: [-5.87, 38.58],
          Q1: [-4.63, 29.98],
        },
        els: [
          { id: "sqK", fill: ["A", "B", "F", "G"], c: "k" },
          { id: "sqR", fill: ["A", "C", "K", "H"], c: "r" },
          { id: "rectY", fill: ["B", "M", "L", "D"], c: "y" },
          { id: "rectB", fill: ["M", "C", "E", "L"], c: "b" },
          { id: "yU", angle: ["A", "C", "K"], c: "y", r: 8.1 },
          { id: "yL", angle: ["B", "C", "E"], c: "y", r: 8.1 },
          { id: "kC", angle: ["A", "C", "B"], c: "k", r: 8.1 },
          { id: "BC", line: ["B", "C"], c: "r" },
          { id: "AB", line: ["A", "B"], c: "y" },
          { id: "AC", line: ["A", "C"], c: "b" },
          { id: "CE", line: ["C", "E"], c: "r", dash: 2 },
          { id: "CK", line: ["C", "K"], c: "b", dash: 1 },
          { id: "AL", line: ["A", "L"], c: "k", dash: 1 },
          { id: "BK", line: ["B", "K"], c: "k" },
          { id: "AE", line: ["A", "E"], c: "k" },
          { id: "t1b", fill: ["P1", "C", "E"], c: "b", hide: true },
          { id: "t1a", line: ["A", "P1"], c: "k", hide: true },
          { id: "t1c", line: ["A", "C"], c: "k", hide: true },
          { id: "t2r", fill: ["Q1", "K", "C"], c: "r", hide: true },
          { id: "t2a", line: ["B", "Q1"], c: "k", hide: true },
          { id: "t2c", line: ["B", "C"], c: "k", hide: true },
        ],
      },
    },
    body: [
      { k: "fig", plate: "fig", at: "left" },
      {
        k: "enun",
        text: "In a right angled triangle {AB AC BC@1.7} the ſquare on the hypotenuſe {BC} is equal to the ſum of the ſquares of the ſides, ({AC} and {AB}).",
      },
      { k: "p", text: "On {BC}, {AC} and {AB}", indent: 0.35, gap: 1 },
      { k: "p", text: "deſcribe ſquares, (pr. 46.)", indent: 2.7 },
      { k: "clear" },
      { k: "p", text: "Draw {AL} ∥ {CE} (pr. 31.)", indent: 2.75, gap: 1 },
      { k: "p", text: "alſo draw {BK} and {AE}.", indent: 3.4 },
      { k: "p", text: "{yL@1.7} = {yU@1.6},", indent: 6 },
      { k: "p", text: "To each add {kC@0.8} ∴ {kC yL@2.4} = {kC yU@1.7},", indent: 2.1 },
      { k: "p", text: "{BC} = {CE} and {AC} = {CK};", indent: 0.4 },
      { k: "p", text: "∴ {t1b kC t1a t1c@3.5} = {t2r kC t2a t2c@2.1}.", indent: 4.6 },
      { k: "p", text: "Again, becauſe {AB} ∥ {CK}", indent: 3 },
    ],
  },

  // ---------------------------------------------------------------- 49: Prop. XLVII, continued
  {
    head: "BOOK I. PROP. XLVII. THEOR.",
    folio: "49",
    plates: {
      fig: {
        // No plate on this page: the figure of p. 48, every part hidden, for the shapes the text draws.
        pts: {
          A: [-13.23, 25.63],
          B: [-19.77, 38.58],
          C: [12.4, 38.58],
          D: [-19.77, 70.75],
          E: [12.4, 70.75],
          F: [-32.71, 32.04],
          G: [-26.17, 19.09],
          H: [-0.28, 0],
          K: [25.35, 12.95],
          L: [-13.23, 70.75],
          M: [-13.23, 38.58],
          P1: [-5.87, 38.58],
          Q1: [-4.63, 29.98],
        },
        els: [
          { id: "sqK", fill: ["A", "B", "F", "G"], c: "k", hide: true },
          { id: "sqR", fill: ["A", "C", "K", "H"], c: "r", hide: true },
          { id: "rectY", fill: ["B", "M", "L", "D"], c: "y", hide: true },
          { id: "rectB", fill: ["M", "C", "E", "L"], c: "b", hide: true },
          { id: "yU", angle: ["A", "C", "K"], c: "y", r: 8.1, hide: true },
          { id: "yL", angle: ["B", "C", "E"], c: "y", r: 8.1, hide: true },
          { id: "kC", angle: ["A", "C", "B"], c: "k", r: 8.1, hide: true },
          { id: "BC", line: ["B", "C"], c: "r", hide: true },
          { id: "AB", line: ["A", "B"], c: "y", hide: true },
          { id: "AC", line: ["A", "C"], c: "b", hide: true },
          { id: "CE", line: ["C", "E"], c: "r", dash: 2, hide: true },
          { id: "CK", line: ["C", "K"], c: "b", dash: 1, hide: true },
          { id: "AL", line: ["A", "L"], c: "k", dash: 1, hide: true },
          { id: "BK", line: ["B", "K"], c: "k", hide: true },
          { id: "AE", line: ["A", "E"], c: "k", hide: true },
          { id: "t1b", fill: ["P1", "C", "E"], c: "b", hide: true },
          { id: "t1a", line: ["A", "P1"], c: "k", hide: true },
          { id: "t1c", line: ["A", "C"], c: "k", hide: true },
          { id: "t2r", fill: ["Q1", "K", "C"], c: "r", hide: true },
          { id: "t2a", line: ["B", "Q1"], c: "k", hide: true },
          { id: "t2c", line: ["B", "C"], c: "k", hide: true },
        ],
      },
    },
    body: [
      { k: "p", text: "{sqR@3.1} = twice {t2r kC t2a t2c@2},", indent: 4.3 },
      { k: "p", text: "and {rectB@2.9} = twice {t1b kC t1a t1c@3.6};", indent: 3.9 },
      { k: "p", text: "∴ {sqR@3.1} = {rectB@2.9}.", indent: 4.6 },
      { k: "p", text: "In the ſame manner it may be ſhown", indent: 3.4, gap: 0.5 },
      { k: "p", text: "that {sqK@1.7} = {rectY@2.9};", indent: 5.9 },
      { k: "p", text: "hence {sqK sqR@3.1} = {rectY rectB AL@2.9}.", indent: 3.2 },
      { k: "qed" },
    ],
  },
];
