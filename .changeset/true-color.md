---
"@books3d/core": minor
---

Printed covers can keep their own colours: `CoverMaterial.trueColor` (0 to 1, default 0) takes the lights' warmth and strength out of a case's or jacket's art, so it reads as the colours it was drawn in, darker only where the board turns from the light, its highlights kept. And `maxDpr` defaults to `"auto"`: 2, or up to the screen's own (at most 3) while the canvas stays under 1.3 million device pixels, so a small book on a 3× phone is drawn at the screen's pixels where it was stretched from 2×; a full-screen one stays at 2. A number keeps the old behaviour. And `Book.spin(turns, ms)` turns the closed book round in the hand, easing off and home and landing facing forward, its boards flapping as a fling's do: a page can turn it to show it has changed (a new title bound while its back is to the reader).
