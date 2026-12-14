---
"@books3d/core": patch
---

A press on the book no longer draws a focus ring round its canvas. The press focuses the canvas from script (so the keys reach it), and browsers showed that as keyboard focus; it now focuses with `focusVisible: false`. Tabbing to the book still shows the ring.
