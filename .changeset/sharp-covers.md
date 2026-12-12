---
"@books3d/core": patch
---

Covers are drawn as sharp as they are shown: the cover store's height follows the board on screen (the first of 512, 768, 1024, 1280, 1536 and 2048 at least 0.86 of the canvas's device pixels) within a memory budget, 96 MB on the desktop and 28 MB on a touch screen, in place of 1024 on a canvas 900 pixels high or more and 512 under it (and a touch screen's CSS pixels). A single book in a small canvas, and any book on a phone, was drawn from too few texels and its type looked soft; shelves keep the sizes they had.
