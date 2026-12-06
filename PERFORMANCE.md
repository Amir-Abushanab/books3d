# Memory and performance

Where books3d's memory goes, what has been done about it, and the options left open, each with what
it would save and what it would cost. Figures are for Book Studio's 22-book shelf (its books have
covers of their own and pages), measured in Chromium on an Apple Silicon Mac with WebGPU, at 1280 ×
800 CSS pixels and DPR 2 (a 2560 × 1600 canvas) and on a 390 × 844 phone at DPR 3 (a 780 × 1688
canvas: `maxDpr` defaults to 2).

## What holds memory now

GPU allocations, summed from the textures the engine creates (the canvas's own swap chain, about
three frames of the canvas, 49 MB on the desktop and 16 MB on the phone, comes on top):

| | Desktop | Phone |
| --- | --- | --- |
| MSAA colour and depth targets (4×) | 131 MB | 42 MB |
| Cover store (1024-high layers on desktop, 512 on a touch screen) | 101 MB | 25 MB |
| Page store, once a book is open (12 layers, 1024 wide) | 102 MB | 102 MB |
| Key-light shadow map (2048²) | 17 MB | 17 MB |
| Spot shadow map (2048², dark theme only) | 17 MB | 17 MB |

The MSAA targets are transient where the browser has `GPUTextureUsage.TRANSIENT_ATTACHMENT`
(Chromium does): on Apple's and phones' GPUs they then live in tile memory and take none. Measured
from outside, Chromium's GPU process holds 258 MB for the desktop shelf with transient targets
against 390 MB with plain ones, and 125 MB against 168 MB on the phone. Elsewhere they are plain
textures.

So on the desktop the cover store and, once a book opens, the page store dominate; on the phone the
page store dominates once a book opens, and at rest the covers and the shadow map do.

## Before and after

GPU allocations, light theme (the MSAA targets counted in full, as on a GPU without memoryless
targets):

| | Before | After |
| --- | --- | --- |
| Desktop shelf at rest | 369 MB | 250 MB |
| Desktop shelf, book opened | 369 MB | 353 MB |
| Desktop single book (open) | 286 MB | 269 MB |
| Desktop shelf, dark theme | 369 MB | 267 MB |
| Phone shelf at rest | 280 MB | 86 MB |
| Phone shelf, book opened | 280 MB | 188 MB |
| Phone single book | 197 MB | 167 MB |

What changed, none of it changing a desktop still:

- On a touch screen the cover store is sized for the canvas's CSS pixels, so phones take 512-high
  layers (a quarter of the memory).
- The page store is made when the book in hand first opens (a shut book shows none of its pages) and
  freed when another book is taken.
- A replaced store and old render targets are destroyed at once: wgpu leaves a dropped texture to
  the browser's garbage collector on the web, which can keep gigabytes of them.
- The spot's shadow map is made the first time it casts a shadow (the dark theme), and its pass is
  skipped until then.
- The MSAA colour and depth targets are transient where the browser allows it.
- The cover store lets its scratch canvases (16 MB on the desktop) go once every cover is drawn.

## Options not taken

Each would change what is drawn, or is a trade not yet worth making; savings are per canvas as above.

- **The phone's read-mode page store sized from CSS pixels.** 102 MB → 40 MB (640 wide) whenever a
  book is open on a phone. At the fit zoom the page looks almost the same (the canvas, capped at DPR
  2, is the limit); at read mode's 2× pinch the type is visibly softer.
- **Fewer MSAA samples.** 1× would save 98 MB on the desktop and 32 MB on the phone, 2× half that.
  Where the targets are already transient the memory saved is nil and only bandwidth is saved. Every
  edge (boards, page edges, the leaves' outlines) aliases.
- **Capping a phone's DPR at 1.5.** About 18 MB of targets and 7 MB of swap chain on the phone, and
  less fill work. Everything is drawn softer. A page can already ask for it with `maxDpr`.
- **1024 shadow maps.** 13 MB in the light theme, 25 MB in the dark. Shadow edges get blockier, the
  soft penumbra coarser.
- **Compressed textures** (BC on desktops, ASTC or ETC2 on phones). About 4:1: the cover store 101 →
  25 MB, the page store 102 → 26 MB. Covers and pages are drawn at run time, so they would have to
  be encoded in the browser (slow, and per GPU family); the type and the foil's alpha lose detail.
- **512-high covers on desktops.** 101 → 25 MB. Covers are visibly softer on a 2× screen.
- **Packing the cover masks tighter.** Gloss and emboss take two of a mask layer's four channels: two
  art layers' masks in one would take the Studio shelf's mask layers from 3 to 2 (8 MB on the
  desktop, 2 MB on the phone) with a shader change; output unchanged.
- **Slots only for books near the view.** Every book on a shelf has a quarter-layer slot (a layer per
  four books: 8 MB on the desktop, 2 MB on the phone). A long shelf could hand slots to nearby books
  only, at the cost of redrawing covers while the row scrolls.
- **Fewer page layers.** 12 → 8 would save 34 MB while a book is open; fast turns and jumps would
  show blank paper more often.
- **Covers far off-screen drawn later.** All slots are drawn at load, about 300 ms of main-thread
  work on the desktop shelf (120 ms on the phone), in the gaps between frames. Drawing only the
  books near the view first saves load-time work but no memory.
