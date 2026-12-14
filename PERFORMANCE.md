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
| Cover store (11 layers, 1024 high on desktop, 512 on a touch screen: see below) | 92 MB | 23 MB |
| Page store, once a book is open (12 layers, 1024 wide: 11 pages and an atlas of 64 small copies) | 102 MB | 102 MB |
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

- On a touch screen the cover store is smaller, so phones take 512-high layers (a quarter of the
  memory). It was sized for the canvas's CSS pixels; it now keeps to a budget (below).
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

## Moving covers

A cover whose `art` is a video or an animated image (`covers.ts`, `motion.ts`). Measured in
Chromium on a 120 Hz screen at 1280 × 800, DPR 2, in a probe of Book Studio's 21-book shelf whose
covers take a 640 × 984, 30 fps H.264 clip on the front board and the spine, `draw`'s lettering over
it.

What a frame of a moving cover costs. The whole cover is drawn into the store once, as a still is, at
the frame the clip is at; after that only the moving regions are drawn again, as strips (the regions
widened to whole 64-pixel blocks, the smallest mip's, so every mip of a strip is exact): 832 × 1024
for the front and the spine of a 1024-high layer, 192 × 1024 for a spine.

- On the main thread, the strip is drawn on a GPU canvas (about 0.2 ms) and its levels written into
  the store (about 1.5 ms on WebGPU for the 832-wide strip with its mips, 4.5 MB; on WebGL the upload
  lands in the next frame's submit, which grows by well under a millisecond).
- In a worker: reading the strip back (about 3.5 ms), the foil into its alpha (about 1 ms) and the mips
  (about 0.9 ms, two channels to a 32-bit word, the same rounded box filter as a still's).
- Done on the main thread first, a frame took 15 ms there (7 ms of it drawing the video onto a canvas
  that is read back, 3.3 ms the mips byte by byte), 400 ms a second at 30 frames a second; on WebGL a
  read-back waits for the GPU, which is busy drawing the scene, and the key-scrolled shelf with every
  cover moving had 37 long tasks (3.4 s) in 8 s. A whole cover drawn again while its clip plays (a book
  coming into hand) reads its video frame back in the worker too, for the same reason.
- The mips are made for every strip rather than sampling a moving region's base level: that needs a
  shader that knows which texels move, and the shelf's spines are drawn from small mips (a spine 154
  texels across is 30 to 50 pixels on screen), which would keep showing the first frame.

At rest (a closed shelf, nothing else moving):

| | WebGPU | WebGL |
| --- | --- | --- |
| Video on the book in hand: frames drawn | 28 a second | 30 to 36 a second |
| Main thread for them (frames, strips, uploads) | 60 ms a second | 43 ms a second |
| Animated GIF (12 fps) on the book in hand | 12 frames, 22 ms a second | |
| Video on 8 other books' spines (10 fps) | 10 frames, 35 ms a second | 9 frames, 16 ms a second |
| No moving cover | no frames | no frames |

Scrolling the row end to end and back with the wheel, frame interval median (p95), against the same
shelf with no moving cover in the same session (WebGL's figures move a few milliseconds from run to
run on this machine, with other work on it):

| | WebGPU | WebGL |
| --- | --- | --- |
| No moving cover | 8.3 ms (9.3) | 17.4 ms (27.3) |
| A video on the book in hand | 8.3 ms (9.2) | 18.8 ms (33.6) |
| A video on all 21 | 8.3 ms (9.3) | 16.7 ms (26.2) |

Stepping with the keys (34 steps in 7 s) the main thread has one long task (50 to 78 ms) with moving
covers where it had none, a whole cover drawn as a moving book comes into hand; the p95 frame is 9.4 to
11.2 ms on WebGPU (9.4 without) and 33 to 42 ms on WebGL (29 without). While the row moves, a shelf's
other moving covers hold still (on WebGL they took the scene from 17 to 25 ms a frame), and the frame
loop asks for one frame for each batch of strips that come back together.

Browsers, checked on this Mac: Chromium 158 and Firefox 161 play videos and decode GIF, animated
WebP, APNG and animated AVIF with ImageDecoder (Firefox at the image's own 12 frames a second and the
video's 25 to 30); Safari 27.2 plays videos (a URL, a Blob or a `<video>`, on WebGPU and WebGL) and,
with no ImageDecoder, shows an animated image's first frame. All three have requestVideoFrameCallback
and OffscreenCanvas in workers.

Memory: no GPU textures are added (strips are written into the store's own layers). A moving book in
hand keeps three canvases the size of its strip (the strip as painted, `draw`'s art and the strip being
drawn, on the GPU: 3.4 MB each for 832 × 1024), the foil (0.85 MB, and a copy in the worker) and the
worker's read-back canvas (3.4 MB, one per strip size); a moving spine 0.8 MB a canvas. With the spine
strip of its whole layer and its slot, that is about 17 MB for the book in hand and 2.6 MB for each
other moving book, besides the video itself (its decoder, and a 2.5 MB snapshot of a frame for drawing
whole covers). A video the engine made, its snapshot and an image decoder go when no cover uses them,
and all of it when the store is replaced or the book destroyed.

Size: the moving side is a chunk of its own (`dist/motion.js`, 23.5 KB, 8 KB gzipped), loaded the
first time a cover has a video or an image that may be animated; `covers.js` is 10.6 KB gzipped, up 1.6 KB
from the first of these changes for the sources, the placement and the hooks. The wasm modules are unchanged.

## A closed book's download

A closed book (on its own or on a shelf) downloads, gzipped: the WebGPU main module (about 114 KB)
and its spin or shelf chunk, the wasm's JS glue (16 KB), and the package's own JS. The open book's
part of that JS (the page images, `textures.js`; the text over the pages, `text-layer.js`; the
rasteriser both use, `raster.js`) and sound (`sound.js`) used to load with it: `createBook`'s static
graph was 41.6 KB gzipped (the files' sizes added up). They now load when wanted: the inside of a book
that opens in idle time after its first frame, or at the first pointer over it or focus on it, or at
once when it starts open or in read mode; sound when it is turned on; neither for a book that doesn't
open (`openable: false`). `createBook`'s static graph is 27.1 KB gzipped (14.5 KB less), the rest
(22.9 KB with `motion.js`) loaded later or not at all.

What a closed-only book still carries that it doesn't use is in the main wasm module: the live leaves'
physics, the page store's mapping, turning and read mode's hooks. A rough count of the unsplit build's
code by crate puts it near 10 to 15 KB gzipped, but it is woven through the engine's frame (`advance`
steps the leaves inline), so taking it out into a chunk is a refactor of the frame, not a split point;
not done.

## Each book's parts

The `binding` part had grown to hold everything any binding or detail draws (24.8 KB gzipped), and
a hardcover with only a ribbon downloaded all of it. It is five parts now, each downloaded only by a
book that draws with it (`Design::needs`, `designParts`): `binding` (a zine's, a spiral's, a board
book's, an accordion's and limp covers' rules and what they draw), `details` (a paperback's spine, a
jacket, the headbands and ribbons, a top binding's turn), `thumbs`, `metal` and `scroll`; the rounded
blocks, which `binding` and `thumbs` both draw, are a chunk shared by the two. Measured with twiggy
over the unsplit build and over each chunk as wasm-split cuts it, a size pass first took out what was
there by accident: two slicing panics' formatted messages in the part, the thumb index's font parsed
with the UTF-8 char splitter, and `mesh::vtx` inlined at every call. Sizes in bytes, gzip -9, before
(18833df) and after:

| | WebGPU before | WebGPU after | WebGL before | WebGL after |
| --- | ---: | ---: | ---: | ---: |
| main module | 116,147 | 117,194 | 755,275 | 756,055 |
| chunk loader (JS) | 1,423 | 1,557 | 1,426 | 1,554 |
| `shelf` | 5,513 | 5,513 | 5,520 | 5,518 |
| `spin` | 2,564 | 2,567 | 2,248 | 2,254 |
| `read` | 2,876 | 2,881 | 2,890 | 2,884 |
| `binding` | 24,816 | 9,137 | 24,521 | 9,054 |
| `details` | | 4,747 | | 4,749 |
| `thumbs` | | 5,163 | | 5,158 |
| `metal` | | 3,332 | | 3,343 |
| `scroll` | | 2,064 | | 2,067 |
| shared: rounded blocks (`binding`, `thumbs`) | | 3,792 | | 3,701 |
| shared: `shelf`, `spin` | 472 | in the main module | 476 | in the main module |

What an open book on its own downloads of the WebGPU build's wasm, before and after (a closed one
adds its spin, 2.6 KB):

| Book | before | after |
| --- | ---: | ---: |
| A plain hardcover | 116.1 KB | 117.2 KB |
| Ribbons, headbands, a jacket or a top binding; a paperback | 141.0 | 121.9 |
| A scroll | 141.0 | 119.3 |
| Clasps and bosses (with headbands: 125.3) | 141.0 | 120.5 |
| A thumb index (a desk dictionary, with ribbon and headbands: 130.9) | 141.0 | 126.1 |
| A spiral, thread-bound, accordion or board book, a zine (the `binding` part brings the rounded blocks' chunk) | 141.0 | 130.1 |
| Limp covers with a yapp, rounded corners and ribbons | 141.0 | 134.9 |

A plain hardcover pays for the others: each part's loader is an async state machine in the main
module (some 300 bytes gzipped each), and the parts' loaders in `__wasm_split.js` grow with them.
Awaiting a book's parts in one loop rather than one await each in `Stage::new` and `new_shelf` took
0.9 KB of it back. wasm-split had also cut crumbs of code that parts share into chunks of their own (a
constant two parts happen to share, `Vec3::normalize_or`, `<[Vec2]>::to_vec`: a request and a loader
each for a few hundred bytes, fetched by nearly every book with a part); the build's cost model now
folds shared chunks under about 400 to 900 bytes into the main module (about 180 bytes there), the shelf's
and spin's old chunk with them.

Not done:

- **The extra passes' shaders in the parts.** wasm-split moves data only one part uses into its chunk
  (the thumb index's font went with it), so a part's WGSL can travel with it. Tried for the metal
  pass and the thumb index's cut (`fs_metal`, `fs_page_cut` in their parts' files, compiled after the
  book's shader into a second module, their pipelines made the first time a book needs them): their
  source is 108 and about 60 bytes of the main module gzipped, but making pipelines later from a
  second module cost it 1.4 KB more code (a second `create_shader_module` path, the pipelines'
  descriptors out of line, the checks in the frame). The gold (`fs_gold`, 270 bytes gzipped) and
  show-through (`fs_through`, 206) passes would each need a part of their own, whose loader costs about
  as much as their source; they stay in the main module's shader.
- **`panic=immediate-abort`, `-Zlocation-detail=none`.** Both need a nightly compiler; the stable
  toolchain refuses them. `panic = "abort"` is set. The main module's formatting is wgpu's error
  messages and the panic hook's, and it formats no floats.

## Since

What later changes cost the parts (bytes, gzip -9, WebGPU / WebGL), each change's budget raised to
just above it:

| Change | part | before | after |
| --- | --- | ---: | ---: |
| A yapp's head and foot meet its fore-edge | `binding` | 9,137 / 9,054 | 9,416 / 9,332 |
| Clasps open where they can be seen | `metal` | 3,332 / 3,343 | 3,482 / 3,500 |
| | main module | 117,194 / 756,055 | 117,200 / 756,164 |
| Thumb index: clean notches, tabs turning, tabs clicked and keyed; scrolls: one sheet, text on it, read mode's frame | main module | 117,200 / 756,164 | 117,700 / 756,736 |
| | `thumbs` | 5,163 / 5,158 | 6,467 / 6,467 |
| | `scroll` | 2,064 / 2,067 | 2,150 / 2,150 |
| | `read` | 2,881 / 2,884 | 3,224 / 3,228 |
| An accordion's strip pulled out flat | main module | 117,700 / 756,736 | 119,706 / 757,779 |
| | `binding` | 9,327 / 9,333 | 10,620 / 10,631 |
| The strip in a part of its own, zoomed and panned, unfolding from the book | main module | 119,706 / 757,779 | 118,820 / 757,308 |
| | `binding` | 10,620 / 10,631 | 9,321 / 9,332 |
| | `strip` (new) | | 6,475 / 6,479 |
| Vellum's leaves cockled in their shape, by their own vertex entry points and pipelines | main module | 118,770 / 757,740 | 119,242 / 757,912 |
| A yapp's corners closed: lips mitred, turned in over a rounded corner | `binding` | 9,327 / 9,330 | 9,697 / 9,708 |
| Turns set off at once, the live window running on past leaves in the air (the riffle's pace, the release curl and the hold-back reverted first) | main module | 119,242 / 757,912 | 118,776 / 758,215 |
| A gathered chunk's top leaf turns on it, and the chunk curls with it and twists | main module | 118,776 / 758,215 | 120,336 / 760,017 |
| The shelf's scenes' hooks and the first scene, the stack | main module | 120,336 / 760,017 | 121,218 / 759,599 |
| | `shelf` | 5,513 / 5,519 | 6,921 / 6,923 |
| | `stack` (new) | | 6,696 / 6,747 |
| The crate: books flipped through as records are, pulled up out of it to open | main module | 121,218 / 759,599 | 121,352 / 759,849 |
| | `shelf` | 6,921 / 6,923 | 6,851 / 6,868 |
| | `stack` (the scenery now in the shared chunk) | 6,696 / 6,747 | 3,172 / 3,176 |
| | `bin` (new) | | 3,013 / 3,016 |
| | shared: the scenes' scenery and adapter (`bin`, `stack`) (new) | | 4,181 / 4,225 |
| The spiral bookcase: the books wound up round a column, turned to the front | main module | 121,352 / 759,849 | 121,377 / 760,142 |
| | `spiral` (new) | | 2,114 / 2,102 |
| | shared: the scenes' scenery and adapter (`bin`, `spiral`, `stack`) | 4,181 / 4,225 | 4,210 / 4,249 |
| The Library of Babel: a hexagonal gallery round the row, its camera standing back | main module | 121,377 / 760,142 | 121,431 / 760,329 |
| | `shelf` | 6,888 / 6,902 | 6,938 / 6,946 |
| | `babel` (new) | | 4,144 / 4,141 |
| | shared: the scenes' scenery (now with rows of spines and a far fog) and adapter (`babel`, `bin`, `spiral`, `stack`) | 4,210 / 4,249 | 4,587 / 4,614 |
| The crate made a rigid long box whose books rest on each other by their real shapes; scenery casts shadows, and has shades that catch them | main module | 121,431 / 760,329 | 121,607 / 760,753 |
| | `shelf` | 6,938 / 6,946 | 6,954 / 6,965 |
| | `bin` | 3,013 / 3,016 | 7,208 / 6,943 |
| | `spiral`, `babel` (their draw's new argument) | 2,114 / 2,102, 4,144 / 4,141 | 2,142 / 2,131, 4,201 / 4,202 |
| | shared: the scenes' scenery (now casting shadows, with shades) and what the scenes place books by | 4,587 / 4,614 | 5,722 / 5,738 |
| A frame after a sleep steps by one frame, not by the time slept (the stage's clock) | main module | 121,608 / 760,753 | 121,853 / 761,005 |
| Paper's exposure while the boards swing (a page no longer burns out under the browsing lights) | main module | 121,853 / 761,005 | 122,534 / 761,533 |
| Leaves turning together land without a blank page or a step | main module | 122,534 / 761,533 | 122,900 / 761,831 |
| A roll carried over a change of rule, a riffle gathering to its pace (no leaf steps between two frames) | main module | 122,900 / 761,831 | 123,187 / 762,034 |
| A top-bound book's lights turn with its boards' swing | main module | 123,187 / 762,034 | 123,140 / 762,260 |
| Paper turned from both lights takes the light thrown back at it (the page shader) | main module | 123,143 / 762,285 | 123,288 / 762,034 |
| Small copies of the pages round the reading position, in an atlas layer of the page store (quick turns never show a blank face) | main module | 123,288 / 762,034 | 123,418 / 762,196 |
| The live leaves' edges, drawn as the blocks' are (a stack's edge is one band; nothing changes where a chunk lands) | main module | 123,418 / 762,196 | 126,039 / 764,782 |
| The same along a rounded page's outline | rounded blocks' chunk | 3,734 / 3,742 | 4,062 / 4,059 |
| Paper's highlights roll off under white (the page shader) | main module | 126,039 / 764,782 | 126,114 / 764,818 |
| A board book's boards keep their swing as its pages start | `binding` | 9,695 / 9,709 | 9,778 / 9,796 |
| The book in hand fitted to the view | main module | 126,114 / 764,818 | 127,372 / 766,049 |
| Read mode measures the pages where their paper is | `read` | 3,226 / 3,228 | 3,556 / 3,564 |
| The fit is for what rests (no upright leaf), a shut book by the round it turns in; a top-bound book's two pages in read mode | main module, `read` | 127,372 / 766,049, 3,556 / 3,564 | 127,406 / 765,979, 3,605 / 3,613 |
| A pad's cover keeps its board while it turns over with the leaves under it | `binding`, main module | 9,778 / 9,796, 127,406 / 765,979 | 9,866 / 9,883, 127,424 / 766,008 |
| A scroll's sheet takes paper's exposure while it unrolls | main module | 127,424 / 766,008 | 127,316 / 766,461 |
| The spiral bookcase rebuilt as a stair (a tread a book round a newel, the book in hand sliding out before it turns); the scenery's turned posts and mists | main module | 127,315 / 766,460 | 127,428 / 766,238 |
| | `spiral` | 2,142 / 2,131 | 6,503 / 6,497 |
| | `bin` (what it shares with `spiral` now in the shared chunk) | 7,208 / 6,943 | 5,767 / 5,747 |
| | shared: the scenes' scenery (now with turned posts and mists) and what the scenes place books by | 5,722 / 5,738 | 7,283 / 6,997 |
| The stack rebuilt as piles the books rest in by their real shapes (the book in hand drawn out, the pile closing after it, stood leaning on its pile); a view fitted to what the eye sees | main module | 127,428 / 766,238 | 127,426 / 766,327 |
| | `stack` | 3,112 / 3,167 | 8,099 / 8,150 |
| | `spiral`, `bin` (no float's `clamp` between bounds found at run time: its panic formats them) | 6,503 / 6,497, 5,767 / 5,747 | 6,063 / 6,052, 5,671 / 5,659 |
| | shared: the scenes' scenery and what the scenes place books by (now a book's box at any turn in any frame, and the mists' places) | 7,283 / 6,997 | 8,059 / 7,770 |
| The Library of Babel rebuilt as a hexagonal gallery round its air shaft (walks, railings, the storeys under and over), lit by its own lamps | main module | 127,426 / 766,327 | 127,376 / 766,418 |
| | `babel` | 4,193 / 4,198 | 5,250 / 5,280 |
| | shared: the scenes' scenery (now with the library's own light, its spines' leathers and labels, and the lamps' glow) | 8,059 / 7,770 | 8,424 / 8,140 |
| The shelf's hint at the start taken out | main module, `shelf` | 127,376 / 766,418, 6,947 / 6,963 | 127,322 / 766,362, 6,748 / 6,760 |
| A thumb index's leaves keep their fore-edge when they go live, round their own notches | main module, `thumbs`, its chunk with `binding` | 127,322 / 766,362, 6,841 / 6,852, 4,058 / 4,062 | 127,491 / 766,388, 7,385 / 7,387, 4,112 / 4,116 |
| The stacks are laid out about a level that rolls with the turning leaves (no step on the frame the reading index steps) | main module | 127,491 / 766,388 | 127,520 / 766,351 |
| The loader's `preload` names each part as its loads do, so an app's bundler rewrites them together | chunk loader (JS) | 1,804 / 1,763 | 1,872 / 1,830 |
| A leaf handed between a block and the window keeps its face in place (the newcomer seated where the face was, then settling). 207 bytes of code, 262 after brotli; the gzipped figure moves by about 700 of itself between builds a few bytes apart (GNU gzip's block boundaries: this change written two ways 17 bytes apart measured 127,586 and 128,289; zlib -9 puts it at 211 over 128,318) | main module | 127,509 / 766,458 | 128,258 / 767,111 |
| A thumb index's notches have their walls through the leaves lying on the stacks (each lying leaf's cut edge round the half-moon, the notch's floor in its shade, the hairline on the top leaf) | main module, `thumbs` | 128,258 / 767,111, 7,366 / 7,369 | 128,344 / 767,157, 8,488 / 8,483 |
| A thumb index is built once a frame, not twice (the blocks' edges and the details each only in the pass that keeps them: its drawing split in two) | `thumbs` | 8,488 / 8,483 | 8,554 / 8,550 |
| A thumb index's pages are drawn in two stages (their depth without the notches, then the pages where they are nearest by the plain page shader): four more pipelines and a depth-only shader, in place of a page shader that discarded | main module | 128,344 / 767,157 | 128,960 / 767,911 |
| A long shelf draws every book in the view, a batch of 32 after another, where it drew the 32 nearest the one in hand (a tall spiral bookcase's treads stood bare a turn from it; the library's lit shelf was 32 books wide): the books' uniforms bound a batch at a time by its offset, in the main module; which books are in the view or near it, in the `shelf` part | main module, `shelf` | 128,918 / 767,894, 6,750 / 6,757 | 129,749 / 768,545, 7,419 / 7,434 |
| Printed covers keep their own colours (`trueColor`); `spin()` | main module | 129,630 / 768,539 | 129,912 / 768,981 |
| | `spin` | 2,454 / 2,130 | 2,677 / 2,351 |
| `design.wallShadow` | main module | 129,912 / 768,981 | 130,013 / 769,178 |
| `spin`'s `flap` | `spin` | 2,677 / 2,351 | 2,730 / 2,404 |

The shelf's scenes (`createShelf({ scene })`) are parts of their own, and their loaders are in the
`shelf` part: each scene's split point is reached only from the `shelf` part's code, so wasm-split
puts its loader there. Measured first, with empty parts: a part loaded from the main module costs it
about 150 B gzipped each (four scenes, 600 B); loaded from the `shelf` part, about 340 B once (the
main module awaits the `shelf` part's boxed future, and the split loaders' async machinery is then
shared with a part) and nothing more for each further scene. The main module's 882 B (WebGPU) are:
the scene's hooks, about 240 B (a scene places each book, and the pose is made in the part, which also
took the row's own pose out of the main module; a move of the camera as a matrix in view space, so the
row's default view stays a constant; the wall drawn or not; the scenery drawn after the books in one
call; a book taken out by a scene's own gesture opened), the scenes' loading, about 340 B, the books'
sizes and the scene handed to the part, about 100 B, and about 200 B of wgpu's entry points (making a
shader module, a pipeline, a buffer) that a part now calls too, so the main module keeps them out of
line where it had them inlined. The WebGL main module came out 418 B smaller. The row's `shelf` part
grew 1.4 KB: the scenes' loaders, the row's builders, and the row's pose moved there from the main
module. A scene's scenery has its own shader module and pipeline, made by the part the first time it
draws, so the books' shader is untouched; the shader's text travels with the part that uses it. Once
two scenes draw scenery, the box scenery (its code, its shader's text) and what the scenes share is a
chunk of its own, downloaded with whichever scene comes first; the main module took 134 B with the
crate (its part's loader's import, and the async loaders' code laid out again). Babel first cost the main module 606 B: its field of view taken with a tangent at run time pulled in
the float functions' large-argument reduction (1,081 raw bytes, shared with the main module's sine
and cosine), and its placing repeated the row's (a `Vec` extend both parts then shared). Its zoom is a
constant scale now, and the row's own placing stands; the main module took 54 B with it.

The crate's second pass was for how it looks and moves, not its size: the lazy parts were let grow
(the `bin` part's budget from 3,150 to 7,300, the scenes' shared chunk's from 4,700 to 5,800). The
`bin` part now works out a rigid crate from its books' real boxes (each binding's own thickness and
height, a spiral's coil, a top-bound or right-to-left book's turn), each book's two resting places and
its stand in hand, the flip between them, the view that follows the gap, the swing out of view as a
book comes out, and its planks; the shared chunk gained the boxes' shadow-casting pipeline, the
shades (a second, blended pipeline and fragment shader) and the books' boxes. The main module took
176 B (WebGPU; its budget from 121,500 to 121,700, the WebGL one's from 760,400 to 760,800): a scene's
scenery is drawn into the shadow passes too (one more call, with the pass), and each book's binding
and whether it is top-bound or right to left go to its scene with its size.

The spiral bookcase's second pass was the same: its part grew (budget from 2,250 to 6,600) with the
stair's geometry (each book's place round the newel, the rise a turn worked out from every book and
the tread over it, how far each must slide out to clear the spines near it, the slide and the turn,
the view, the swing out, the case's boxes and its mists), and the shared chunk (5,800 to 7,400) with
what it has in common with the crate (the books' boxes, the shades), the turned post's shading and
the mists' pipeline; the crate's part gave that up (its budget down from 7,300 to 5,900). The main
module's budget was not raised: it took 113 B (WebGPU; the WebGL one came out 222 B smaller), which
are a `Vec` function the part now shares with it (kept out of line), and the function-table entries
and types for the part's calls into it. A mist is a third pipeline of the scenery's own, with a blend
that takes the target's colour and cover away, so no scene code went into the main module.

The stack's second pass: its part grew (budget from 3,300 to 8,300) with the piles' geometry (each
book's height on the ones under it as the pile opens and closes, how far each spine and each askew
corner stands out, where the book in hand's foot stands for it to lean on its pile, its way out,
up and back, the view fitted across and up to the piles as the eye sees them, the board, the
mists), and the shared chunk (7,400 to 8,200) with what the stack now uses of it. The main module
took 23 B before compression (17 in the WebGL build): function-table entries for the part's calls.
Two things found on the way are kept out by how the scenes are written. A float's `clamp` between
bounds only known at run time keeps a panic that formats both, which brought 19 KB of float
formatting into a chunk the crate and the stack shared: the scenes use `curve::within` (a `max` and
a `min`) there, which took the same out of the spiral's and the crate's parts (their budgets down
to 6,200 and 5,800). And a slice taken by a range in a scene's part moved the slice-index panic
(336 B) into the main module, since two other parts already had it: the piles are walked with
`take` and `skip` instead (but not over `iter_mut().enumerate()`, whose `nth` went the same way: 96 B).

The Library of Babel's second pass: its part grew (budget from 4,300 to 5,500) with the gallery's
geometry (six walls a storey for three storeys, the walks, the railing and its balusters, a lamp a
wall, the boxes' packing for the library's own light), less the vestibule's stair, which is no longer
in view. The shared chunk (8,200 to 8,600) took the shader's new text: boxes lit by a lamp of their
own (a pool, a dim ambient, a haze: no light of the books' is read for them), the spines' uneven
widths, labels and gaps, and the lamps' glow in the shades' pass. No scene code went into the main
module, which came out 50 B smaller (WebGPU; 91 B larger in the WebGL build, 9 before compression).

Frame times while the shelf steps (Book Studio's 21 books, 1280 × 800, DPR 2, Chromium on an Apple
Silicon Mac with a 120 Hz screen, an arrow key every 250 ms for 6 s), median (p95), ms:

| Scene | WebGPU | WebGL |
| --- | --- | --- |
| Row | 8.3 (10.3) | 16.6 (41.6) |
| Stack | 8.3 (9.3) | 16.4 (33.4) |
| Crate | 8.3 (10.4) | 10.4 (33.3) |
| Spiral bookcase | 8.3 (10.1) | 16.6 (41.7) |
| Library of Babel | 8.3 (10.3) | 8.4 (24.4) |

WebGPU keeps up with the screen in every scene. On WebGL the crate and Babel show their
books smaller than the row does, so less of the cover shading, the WebGL frame's largest cost (the
crate, measured again after it was rebuilt with its books nearer and its scenery in the shadow pass,
is the one that shows the most cover). The
spiral bookcase was GPU-bound at 25.0 ms (84 to 92 at p95) when it was a close-up of books fanned
through each other, nearly every one's boards at an angle: not its scenery (drawn or not, the same)
nor the books behind the column (moved out of view, 23.7 ms), the boards' shading. Rebuilt as a stair
seen whole from further back it keeps the row's pace (16.6 ms beside the row's 16.4 in the same
session, which had the row's p95 at 41.4). The stack, rebuilt with every book's spine in view and
the cover of the one in hand, keeps the row's pace too (16.4 ms beside the row's 16.6 in the same
session, their p95s 33.4 and 42.2; as piles of fewer, smaller books it was 8.4).

The strip's code is a part of its own, `strip`, downloaded with an accordion (`Design::needs`), so
the other bindings' `binding` part is back to its size before the strip. The main module keeps the
strip's hooks: its slot on the stage and one dispatch (`Stage::strip_act`, a single call for each of
the press, move, lift, wheel and frame), its pages for the store, read mode's zoom eased out, its
state (`Design::strip`) and the web view's one `strip` export (it replaced three). That is some 1.1 KB
over the main module before the strip (117,700), gzip noise included: the same 1,700 raw bytes would
be 118,450 at the old module's ratio. Copying the reading store's pages into the strip's store on the
GPU (a mip level down) was tried first and cost the main module 900 raw bytes (wgpu's copy path and
the encoder calls it outlines); the copies are kept in JavaScript instead, as half-size bitmaps of an
accordion's pages.

The store made for a strip pulled out is half the reading store's width with up to 48 layers (as
much memory as the reading store's 12): for the Dresden Codex at DPR 2 and 800 CSS pixels high, 512 ×
1149 with its mips, about 150 MB, the same as its reading store (which is freed meanwhile). It holds
the panels in view of both faces, which is why the strip zooms out to some 22 panels of a face at
most. An accordion's pages in the reading store are also kept as half-size bitmaps (up to 12, 2.4 MB
each for the codex), which start the strip's store without a blank page.

## Covers as sharp as they are shown

The cover store's height was 1024 on a canvas 900 device pixels high or more and 512 under it, and a
touch screen counted the canvas's CSS pixels. A closed book fills 0.856 of the canvas's height, depth
and lean included, so a book in a canvas 840 pixels high (420 CSS pixels at DPR 2) showed a board
some 700 pixels high drawn from 512, and a phone's book in a canvas 600 CSS pixels high showed a
board of about 1,030 device pixels from 512, half a texel to the pixel: its type was visibly soft.

The store now takes the first of 512, 768, 1024, 1280, 1536 and 2048 that is at least 0.86 of the
canvas's device pixels high, as far as its layers fit a budget (96 MB on the desktop, 28 MB on a
touch screen; a layer is 8 H² bytes with its mips) and 1.5 H fits the GPU's widest texture. Those
sizes keep every mip level of a layer and of its quarter-layer slots a whole number of pixels down to
16 across (1792 would not). A single book is two layers, so it is drawn as sharp as it is shown: 768
in that 840-pixel canvas (9 MB), 1280 on that phone (26 MB, was 4), 1536 in a 1600-pixel
canvas (38 MB, was 17). The 21-book shelf (11 layers) keeps 1024 on the desktop and 512 on a phone.
The engine is unchanged.

## Very large books

A book may have up to 1600 leaves (3,196 pages; the engine took 600 before), as a lectern Bible or an
unabridged dictionary has. Measured in Chromium on an Apple Silicon Mac at 1280 × 800 and DPR 2 with a
120 Hz screen, a 3,000-page book (each page two paragraphs of text, `thickness` 6), opened 40 leaves in,
then turned a page and sent with `goTo` to its middle, near its end and back:

| | WebGPU | WebGL 2 |
| --- | --- | --- |
| `createBook` (3,000 pages of HTML) | 49 to 53 ms | 379 ms |
| JS heap after the jumps | +1.1 MB | +2.2 MB |
| Frame while a page turns: median (p95, worst) | 8.3 ms (9.3, 9.4 to 17.7) | 15.6 ms (23.1, 25.8) |
| Frame while 700 leaves go over (`goTo`) | 8.3 ms (9.2 to 9.3, 16.7 to 49.9) | 8.4 ms (17.7 to 20.3, 27.7 to 47.9) |

Nothing in the engine grows with the leaves: a frame draws six live leaves and the blocks either side
(their meshes are the same size at any count), a jump turns them as one chunk (at most 1.1 s), the page
store holds the 12 pages in view whatever the book's length, and the book keeps one layer number a
content page. The worst frames are a jump's first, where its pages are drawn into the store. The JS
side holds the pages' HTML as given and draws only those wanted.

`paginate()` is linear: 15,000 paragraphs (about 1.6 million characters) make 3,060 pages in 2.4 s
(`paginateAsync` the same, after its fonts), 0.8 ms a page, on the main thread; a page that wants to
stay responsive meanwhile should paginate a long book in parts (by chapter) or once, ahead of time.
Measuring it found a hang: a heading that fit at a page's foot with nothing of its paragraph after it
was taken to carry over again and again (it wasn't taken off the page as it was taken), until the tab
ran out of memory; it is carried over once now, ahead of its paragraph (which had come before it).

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
