# Memory and performance

Where books3d's memory goes, what has been done about it, and the options left open, each with what
it would save and what it would cost. Figures are for Book Studio's 21-book shelf (its books have
covers of their own and pages), measured in Chromium on an Apple Silicon Mac with WebGPU, at 1280 ×
800 CSS pixels and DPR 2 (a 2560 × 1600 canvas) and on a 390 × 844 phone at DPR 3 (a 780 × 1688
canvas: `maxDpr` defaults to 2).

## What holds memory now

GPU allocations, summed from the textures the engine creates (the canvas's own swap chain, about
three frames of the canvas, 49 MB on the desktop and 16 MB on the phone, comes on top):

| | Desktop | Phone |
| --- | --- | --- |
| MSAA colour and depth targets (4×) | 131 MB | 42 MB |
| Cover store (11 layers, 1024 high on desktop, 512 on a touch screen) | 92 MB | 23 MB |
| Page store, once a book is open (12 layers, 1024 wide) | 102 MB | 102 MB |
| Key-light shadow map (2048²) | 17 MB | 17 MB |
| Spot shadow map (2048², dark theme only) | 17 MB | 17 MB |

The MSAA targets are transient where the browser has `GPUTextureUsage.TRANSIENT_ATTACHMENT`
(Chromium does): on Apple's and phones' GPUs they then live in tile memory and take none. Measured
from outside, Chromium's GPU process holds 258 MB for the desktop shelf with transient targets
against 390 MB with plain ones, and 125 MB against 168 MB on the phone. Elsewhere they are plain
textures.

So on the desktop the cover store and, once a book opens, the page store dominate; on the phone the
page store dominates once a book opens, and at rest the covers and the shadow map do. Phone figures
are from an emulated phone (390 × 844, DPR 3, touch) in desktop Chromium.

## Before and after

GPU allocations, light theme (the MSAA targets counted in full, as on a GPU without memoryless
targets):

| | Before | After |
| --- | --- | --- |
| Desktop shelf at rest | 369 MB | 242 MB |
| Desktop shelf, book opened | 369 MB | 344 MB |
| Desktop single book (open) | 286 MB | 269 MB |
| Desktop shelf, dark theme | 369 MB | 259 MB |
| Phone shelf at rest | 280 MB | 84 MB |
| Phone shelf, book opened | 280 MB | 186 MB |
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
- The cover masks are packed tighter. They go four art layers to a mask layer, a quarter each; past
  the first such group (which holds the whole layers), two groups now share a mask layer, the second
  in blue and alpha, so the Studio shelf takes 2 mask layers where it took 3 (8 MB on the desktop,
  2 MB on the phone) and a 100-book shelf would take 4 where it took 7. Each group keeps its own
  quarters, so every mask is filtered against the same neighbours as before. A texture write
  replaces all four channels, so the two books sharing texels are written together: the first one
  drawn keeps its masks (a few hundred KB) until the other is, and one whose masks are gone is painted
  again. Cover drawing takes no measurably longer.
- A shelf draws the covers of the books on screen first (the book in hand, its neighbours, the
  spines the view holds from their widths, and two more either side) and leaves the rest for idle
  time with no frames running; a wait is cut short when the book in hand changes, so scrolling the
  row straight after load shows every cover. In the first two seconds the main thread is busy
  672 ms on the desktop where it was 808 ms (covers 335 ms against 455 ms), and 1,186 ms on the
  phone with the CPU slowed four times where it was 1,762 ms (covers 233 ms against 762 ms, and 4
  slow frames in the opening nudge where there were 14); the rest is drawn in the second after.

## Scrolling the shelf

Measured in Book Studio in Chromium on a 120 Hz screen at DPR 2, scrolling the row end to end and
back (a sideways wheel, the arrow keys, and drags), well after load:

| Median frame (p95) | WebGPU 1280 × 800 | WebGPU 1728 × 1000 | WebGL 1280 × 800 | WebGL 1728 × 1000 |
| --- | --- | --- | --- | --- |
| Before, wheel | 32 ms (42) | 37 ms (44) | 44 ms (54) | not measured |
| Before, drag | 67 ms (116) | 100 ms (184) | not measured | not measured |
| Before, keys | 21 ms (75) | 33 ms (112) | 133 ms (766) | not measured |
| Now, wheel | 8.3 ms (9.3) | 8.3 ms (9.3) | 16.6 ms (24) | 24 ms (31) |
| Now, drag | 8.3 ms (9.3) | 8.3 ms (9.4) | 16.2 ms (18) | 21 ms (38) |
| Now, keys | 8.3 ms (9.4) | 8.3 ms (16.5) | 15.8 ms (31) | 25 ms (53) |

The cause was in the frame loop, not the GPU: a frame whose own work asked for the next one (a new
book in hand hands its cover layers on, which wakes the loop) then asked again, so the scene was drawn
twice a frame from then on, and once more for every book that came into hand. It got slower the
further the row went, so it was worst at the ends (100 ms a frame dragging at 1728 × 1000 against
71 ms in the middle), and it came in with the cover material: before it, frames were as they are now.
The ends hold nothing else: with the fix, frames there are the same as in the middle.

Where a frame goes now:

- WebGPU: about 0.6 ms of the main thread (JS and wasm) per frame, and the GPU keeps up at 120 Hz at
  both sizes, so a frame is the screen's own 8.3 ms.
- WebGL (1728 × 1000, 3456 × 2000 pixels): GPU-bound at about 24 ms. Of that, the 4× MSAA costs
  about 7 ms (16 ms at 1×), the cover shading about 7 ms (16.5 ms with covers drawn flat), the shadow
  passes about 5.5 ms (18 ms without them); at DPR 1.5 a frame is 15 ms and at DPR 1 8.3 ms.
- WebGL also stops on the main thread when a book comes into hand: its whole cover layer goes up
  (about 45 ms for 1536 × 1024 with its mips and masks, where WebGPU takes well under a millisecond)
  and the books at rest go up again (5.9 MB of vertices, about 20 ms). Those are the p95 frames.
- The first seconds after load scroll as smoothly as later (WebGPU: 1 or 2 frames over 20 ms in the
  first 3 s, as at any time): the covers drawn later go up between frames.

Not done, as each changes the picture or wasn't worth it yet:

- **WebGL only, cheaper while moving:** 1× MSAA (−7 ms a frame), DPR 1.5 (−9 ms) or flat-shaded
  covers (−7 ms) while the row moves, restored at rest; each changes the moving picture.
- **WebGL hitches as a book comes into hand:** keep the books at rest in one buffer that doesn't
  change with the book in hand (saves the 20 ms upload; an engine change), and draw a book's whole
  cover layer once it has been in hand a moment rather than at once (saves the 45 ms upload while
  scrolling, but the face-out board shows its smaller slot art meanwhile).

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
- **Compressed textures** (BC on desktops, ASTC or ETC2 on phones). About 4:1: the cover store 92 →
  23 MB, the page store 102 → 26 MB. Covers and pages are drawn at run time, so they would have to
  be encoded in the browser (slow, and per GPU family); the type and the foil's alpha lose detail.
- **512-high covers on desktops.** 92 → 23 MB. Covers are visibly softer on a 2× screen.
- **Slots only for books near the view.** Every book on a shelf has a quarter-layer slot (a layer per
  four books: 8 MB on the desktop, 2 MB on the phone). A long shelf could hand slots to nearby books
  only, at the cost of redrawing covers while the row scrolls.
- **Fewer page layers.** 12 → 8 would save 34 MB while a book is open; fast turns and jumps would
  show blank paper more often.
