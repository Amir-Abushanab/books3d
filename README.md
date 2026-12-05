# 📖 books3d

3D books whose pages turn like paper. A closed book stands on its own: drag it to turn it over in your hand (its boards flap open as it spins), or click it and the front board swings over, then the pages fall open after it. Press a page and drag it: it lifts out of the gutter, rolls toward your hand and follows it over the spine. Let it go and it settles on the side you were pulling toward, without a bounce. Jump further and a whole bunch of leaves turns over together; hover the fore-edge and a bunch lifts there, ready to be flicked through. Put several books on a shelf and step along their spines; the one you pick comes out in front, to turn over or open. Or make it a zine: a stapled booklet of paper that fans open and turns stiffer. Hover and the page under the cursor curls a little, and the whole book leans with you.

## Run it

You need Node 20.19+, [pnpm](https://pnpm.io), Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.130, `wasm-split-cli` (`cargo install wasm_split_cli_support --version 0.2.5 --features build-binary --locked`) and `wasm-opt` (binaryen).

```sh
pnpm install
pnpm build:wasm   # both engine builds into packages/core/wasm/
pnpm dev          # Book Studio on http://localhost:5190
```

Book Studio shows a book (open, or closed with **Open** to open it) with a **sound** switch and a panel for its feel (the leaf dynamics, the page shape, the drag curl, the pointer and the stacks' lean) and its look. The book is the first four chapters of *Alice's Adventures in Wonderland* (public domain), split into pages by `paginate()`; **demo text** in the panel's Book folder switches back to the engine's placeholder pages. It opens in the dark theme; `?light` switches, `?backend=webgl` forces the fallback, `?nopanel` folds the panel, `?shelf` (or the **Shelf** link) shows a shelf of sample books, `?rtl` a short right-to-left book in Arabic instead of the demo (with `?shelf`, two right-to-left books join the shelf) and `?read` forces the phone's read mode. Your settings are kept in the browser, and **Copy as JSON** gives them to you for code.

To draw a still without a browser (Metal, Vulkan or DX12):

```sh
cargo run -p books3d-engine --example still -- out.png [rest|drag|release|turn|jump|closed|peek|opening|closing|spin|shelf] [seconds] [dark] [page=N] [zine] [rtl]
```

## Use it

```ts
import { createBook } from "@books3d/core";

const book = await createBook(canvas, {
  design: { leaves: 120, cover: "#2b3352", dark: true, open: false, page: 1 },
  params: { damping: 0.3 },
  onPage: (page) => console.log("open at", page),
  onOpen: (open) => console.log(open ? "opening" : "closing"),
});
book.open();
book.next();
book.goTo(60);
book.close();
```

The book takes WebGPU when the browser has a usable adapter, and otherwise falls back to WebGL 2. The canvas is transparent: the page behind it is the background. It draws only while something moves (a book left upside down sleeps until it is due to right itself). `design.zine: true` makes a zine (at most 32 leaves): paper covers, no boards, every leaf live; tapping a cover closes it. A closed book (`design.open: false`) opens with a click, Enter or `open()`, and closes with Escape or `close()`, keeping its place (`design.page` is where it first opens). It turns pages by drag, click, arrow keys or `next()` / `prev()`, and jumps with `goTo(page)`, Home and End. With reduced motion turned on, opening and turning land at once instead of swinging over. On a phone (a coarse pointer under 700 px wide, or `readMode: true`) the open book reads one page at a time: swipe between the two pages, pinch to zoom, and hold a page or swipe on past the edge to turn it.

Sound is off unless asked for: `sound: true` (on `createBook` or `createShelf`, or later `setSound(true)`) gives the book a voice made in the browser with Web Audio, no recordings: a soft paper rustle while a leaf moves (louder and brighter the faster it turns), a light settle as it lands on its stack, a riffle as leaves turning together go over (a tick a leaf), and a muted thump as the front board lands open or the boards shut. Browsers only let audio start from a gesture, so it starts at the first press or key after it is turned on; it is suspended while the page is hidden, and kept quiet.

A shelf of books on one canvas:

```ts
import { createShelf } from "@books3d/core";

const shelf = await createShelf(canvas, {
  books: [{ cover: "#2b3352" }, { cover: "#6b2d2a", thickness: 1.8 }, { cover: "#2f4a3a", leaves: 150 }],
  selected: 1,
  hint: true,
  onSelect: (i) => console.log("in hand:", i),
});
shelf.next();
shelf.open();
```

The shelf steps along its row by a sideways wheel or drag, a swipe, the arrow keys or `next()` / `prev()` / `select(i)`, and a click on a spine takes that book; the book in hand turns, opens and reads like a single book (`open()`, `goTo()`, `flip()`).

### Pages

```ts
import { createBook, paginateAsync } from "@books3d/core";

const style = "h2 { break-before: right; }";
const book = await createBook(canvas, {
  title: "Built to Last",
  author: "A. N. Author",
  pages: await paginateAsync(chapterHtml, { style }), // measures once the fonts and images are in
  pageStyle: style,
});
```

`pages` has one entry per page, two to a leaf (page 1 is the front of the first leaf after the front endpaper): an HTML string, `{ text }` for plain text, or nothing for a blank page. The HTML is the book author's, and it is trusted: it is drawn into the page images and put in the page's DOM as given, not sanitized. Given pages, the book takes as many leaves as they need (unless `design.leaves` says otherwise) and pages without content are blank paper; without `pages` at all the engine draws its placeholder pages. Every page is laid out at `pageSize` CSS pixels across (528 by default; the height follows the page's proportions) like a printed page: a serif (the platform's `ui-serif`, else its default), margins with a narrower gutter, a running head (the author on versos, the title on rectos, none over a page that opens with a heading) and the page number at the foot toward the fore-edge. `pageStyle` adds CSS (`.b3-page`, `.b3-body`, `.b3-head`, `.b3-folio`, and your content's own selectors). Pass `paginateAsync()` the same `pageSize` and `style`: it waits for the document's fonts (`document.fonts.ready`) and fetches and decodes every `<img>` as the page images draw it, then lays blocks into the type block until one doesn't fit, splits that one between words (the rest of it carries `class="b3-cont"`, so it isn't indented again), keeps a heading off the foot of a page, and honours `break-before: page | right | left`. An image takes its room at the size the page images draw it (its natural size under the pages' `max-width: 100%; height: auto`, unless its attributes or your CSS size it), and one that can't be fetched takes none, as it is left out of the page; the pages come back with your HTML as written. `paginate()` is the same, synchronous: it measures at once, before any image has loaded, so give it text that has loaded its fonts (`await document.fonts.ready`) and images with `width` and `height` attributes (an `<img>` without a size counts as no height, and the text after it runs off the page). Lines are justified and hyphenated automatically (`hyphens: auto`) in the book's `lang` (a BCP 47 tag; the document's `<html lang>` by default, else English), in the page images and in the paginator alike, so pass it the same `lang` too.

`dir: "rtl"` makes a right-to-left book (Arabic, Hebrew, Persian, Urdu; `"ltr"` is the default), on a book or a shelf's book: it is bound on the right and turns from left to right, so page 1 is on the left of its spread with the rectos (a drag from left to right, ArrowLeft or a swipe toward the right turns forward; on a phone read mode swipes the other way), the closed book opens from the left, and the pages' margins, running heads, folios and fore-edges are mirrored. Its pages' text is set `dir="rtl"`, as are the article beside the canvas and its live region. Pass `paginateAsync()` the same `dir` (with `break-before: right`, a right-to-left book's right-hand page is a verso; `recto` and `verso` say which you mean either way). A shelf can mix the two: its right-to-left books stand in the row as the others do, their spines lettered to read the same way.

Pages are drawn as images, which can't reach the document's web fonts or images: system fonts need nothing, a web font goes in `fonts: [{ family, url }]` (fetched and embedded; same origin or CORS), and `<img>` sources are fetched and embedded the same way (an image that can't be fetched, or doesn't decode, is left out of the page, so it draws no broken-image icon). `title` and `author` are lettered on the front board and the spine in foil (without a title the boards keep their made-up foil). A shelf's books take the same fields: `books: [{ cover: "#2b3352", title: "Moby-Dick", author: "Herman Melville" }, …]`. `book.setContent({ … })` changes them later.

The canvas is labelled for screen readers with the title and where it is open ("Built to Last, book. Open at pages 12–13 of 240."), and described (`aria-describedby`) with how to work it. Next to it, visually hidden, is the open spread as real HTML: an `<article>` with the title as its heading and each page's content in a region labelled "Page N", the same HTML its image was drawn from. Screen readers read it, and find-in-page and copy reach it; read mode uses it too. A polite live region announces a turn once it has settled ("Pages 12–13 of 240", "Opened at page 1 of 240", "Closed", on a shelf "Moby-Dick, 1 of 11"): a jump, or an arrow key held down, is announced once, at its end. The canvas shows a focus ring for keyboard focus (`:focus-visible`; your own outline rules win), and Page Up and Page Down turn as the arrow keys do.

While the open book is at rest, the spread's text also lies over the 3D pages, transparent, so it can be selected and copied and the browser's find lands on the page (with the page images' own layout, each word placed where the engine draws it; Chinese, Japanese and Thai, written without spaces, are cut into words with `Intl.Segmenter` in the text's `lang`). A press on the page still turns it; hold Alt (Option on a Mac) and the text takes the pointer instead: drag to select, double-click a word, triple-click a paragraph. The text hides while anything moves and comes back when it rests, a selection with it. It is hidden from screen readers (`aria-hidden`), which read the article beside the canvas. Touch doesn't select it.

## How it works

How the pages move:

- **No cloth.** Six leaves around the reading position are live; the rest of the book is two blocks, one either side. Each live leaf has one number, its angle at the spine (0 lying right, π lying left), driven by a damped spring toward the side it belongs on: gentle far away, heavily damped over the last 54°, so it lands without bouncing. Over those last degrees it keeps at least 0.006 rad a frame toward its stack and lands on it exactly: the spring alone would leave it creeping the last few for seconds after its shape had stopped changing, and the book drawing all that while (now it stops about two seconds after a turn begins). When several leaves are in the air they move at a steady pace instead (0.18 rad a frame): each eases to it, a fifth of the difference a frame, and keeps it until it lands, so a leaf already on its way speeds up smoothly as others join it and never slows back down when they land. A leaf never passes the one above it, and a turn that would take a leaf still in the air out of the six waits for it to land (a held arrow key turns pages as fast as they clear the window, and stops when it is let go).
- **An analytic shape.** Each frame a leaf's shape across the page is a curve of its tangent angle, θ(u), whose sweep follows the eased angle: the page rolls out of the gutter while its outer part stays almost flat. The curve is integrated into 33 points at equal arclength along an offset of its centre line, so every leaf keeps its length and neighbours nest instead of crossing. The blocks and the boards under them come from the same curve.
- **The drag.** A press takes the top leaf of that side (or the one in the air heading that way); dragging maps the pointer's travel to an angle (73% of the view's width is half a turn), followed at 60% per frame and smoothed again for drawing. Let go: any move of 5 px or more toward the turn commits it, anything else falls back, and the leaf starts from rest either way. A press while leaves are flying brakes them; let go as a click, a riffle eases back to its pace.
- **The curl.** While a page is held, hovered or flying, the vertex shader rolls it about a line near the fore-edge, lifting only away from the stack, tilted with where you hold it. Let go, it flies on with the roll your hand gave it: the hand's roll, twist and span blend into the flight's over 0.3 s, it keeps the twist of where it was held, and the pointer still over it doesn't take it for a hover until it has landed.
- **The binding.** The closed book is the same stack of leaves lying flat between two boards and a rounded spine. Each board bends at the spine through a five-bone hinge whose bones turn by 0.8 of the one before, so a root angle α swings the board 3.36α in all; the joint is short (0.7 units), the rest of the board rigid. The boards are lined with the paper, printed with a small device in the accent and a few lines of colophon in the ink, lit like paper and catching a little bounced light as the front board swings over; the endpaper leaves are the coloured stock, and turn onto the block in the gutter.
- **Opening and closing.** Two tweens: the boards over 980 ms (easing in, t²) and, from the moment they are halfway, the pages over 900 ms (`t^2.4 / (t^2.4 + (1−t)^1.1)`, slow out of the gutter). The front board takes a 56° root swing (188°) at the first page; as reading goes on the swing passes to the back board, and the whole page frame turns with the back board through a follow spring (95% of its swing, engaging gradually, then tracking with a 15°-per-frame cap). The pages show from a quarter of the way in, leaf by leaf 90 ms apart. Closing runs both tweens back at once, easing out, with each frame's step capped at 34 ms.
- **The closed book's pages.** Each half of the block follows its board through the same spring (at 70% while closed) and bends more the further it swings; hovering the closed book lifts the front board 5° at the root.
- **Turning it in the hand.** Dragging the closed book turns it (0.0084 rad per pixel for a mouse, yaw across and pitch up and down; a finger only turns it, after a 10 px sideways move); upside down, sideways drags are mirrored so the book still follows the hand. Let go and it carries on at the pointer's speed over its last 100 ms (capped at 0.42 rad a frame), slowing 5% a frame. Left upside down, it rights itself after 2 s, over 5 s.
- **Flapping boards.** The book's angular velocity, smoothed at 11/s, sets a target for the front board (0.0592 × its average, capped at 28° at the root) and 1.5× that the other way for the back; each board follows with the exact step of a critically damped spring (ω₀ = 40), opening one way only and never past 80°.
- **Many leaves at once.** A jump of more than three leaves turns as one chunk: a block of those leaves posed with the same curve as a single leaf at its angle, lifted 7° at the spine while it goes. It starts after 120 ms and takes 700 ms plus 45 ms per doubling of the count (at most 1.1 s), quick through the middle; meanwhile the reading position slides through it a fraction of a leaf at a time, so the whole book rolls as it goes, and the live leaves inside it are hidden. Hovering a block's fore-edge (the thin band of page edges) gathers the leaves from the reading position to the one under the pointer and lifts them 16°; a flick over 0.7 px/ms or a click sends them over, leaving the edge for 90 ms lets them down.
- **A shelf.** The books stand spine-out in a row behind and below the one in hand, which comes out into the closed pose (and goes back) with a 0.2 s smooth follow; as it comes out the row parts around it, each side moving out by what the book covers of the row as seen from the eye, so its neighbours stand clear of it (on a view too narrow for that, a phone held upright, they stop at its edges). The selection moves one book at a time, never faster than one per 150 ms: a sideways wheel every 80 px (once a gesture has stepped, a trackpad's dying inertia is ignored), a drag after 60 px and then by a ladder that gets dearer while the drag is fast (115 px a book rising to 1200, easing to 600; it comes back down over 0.6 s when the drag slows), a swipe after 64 px once a 10 px move has settled that it is sideways. A fling adds 0.15 s of its speed, at most three books, taken one per 150 ms; the row then settles on a quintic from where and how fast it was (0.3 to 0.9 s), or after a single step on a slightly springy follow. A hint nudges it 0.42 of a book out and back over 1.1 s. While the book in hand is open the row sinks out of view.
- **Reading on a phone.** Open, the view zooms so a page fills the screen's width (at most 3×) and centres one page. A finger pans between them, giving at 0.28 past the ends; let go and it springs (stiffness 140, damping ratio 0.75, per axis) to the nearer page, looking 0.18 s ahead along the finger's speed. Two fingers zoom from half to twice the fit, giving at 0.35 past either. A finger held 300 ms without moving more than 8 px, or one swiping sideways past 8 px when the pan is already at that end, is handed to the page as a drag (a half turn over 1.46 screen widths); a tap turns toward its half. The page in view pushes the book as the cursor does on a desktop.
- **Zines.** A zine runs the same page system with every leaf live and its own paper: stiffness 1.111683 and damping 0.4, bending half as far, each leaf rolled 45° (by its angle's cosine) so the booklet lies as a stapled one does, its spread kept level by the page frame. It has no boards: its first and last leaves are paper covers. Opening, it fans its leaves up and lets them collapse from the back, each 1.2 s × its share after the reveal, over 0.8 s. Its page colours are taken raw, it doesn't lean with the cursor, and a tap on a cover (the front unturned, or the back) closes it.
- **Sound.** The engine reports, after each frame, the fastest visible leaf's speed, how many times leaves have landed (counted as one comes within 0.3 rad of its stack) and how fast the last came, the leaves turning together and how far over they are, and the boards' swing; the page's Web Audio follows them: a looping noise through a band-pass (900 Hz rising to 3.5 kHz with speed), its gain following the speed and stopping half a second after the leaves do; a 90 ms low-passed pat and a 190→120 Hz tick for a landing; 14–24 ms high-passed ticks, up to six a frame, for each leaf of a chunk that went over; a 95→52 Hz tone and a dull noise for the boards.
- **Right to left.** A right-to-left book is the left-to-right one drawn mirrored: the physics, the picking and the pointer stay as they are, and the book is drawn reflected across a plane through the eye once it is in hand (in its place while it stands in the row, the plane sliding between the two as it comes out), so its image is the screen's mirror of the book the physics turns. The pointer is mirrored across the canvas into that book's frame (the shelf's row takes it as it is), read mode's pan is mirrored with the view, and the row parts around the mirrored book. The lights are not mirrored: a right-to-left book is lit from the same side as the others, as a real one beside them would be, its shadows falling the same way. A reflection turns triangles over, so a mirrored leaf draws each face's page on the other face's triangles (one select in the vertex shader; the other pipelines don't cull). The page images and covers go in drawn mirrored, so they read the right way round, and the text over the pages mirrors its points across the image and the canvas. It costs the WebGPU main module about 0.3 KB.
- **Every rule is per 60 Hz frame**, applied through `60·dt`, with slow frames split into 60 Hz steps, so the feel holds at any refresh rate.
- **Pages as images.** A page's HTML is wrapped in its page (running head, type block, folio) with the page stylesheet inlined, fonts and images embedded as data URLs, put in an SVG `<foreignObject>` scaled up by a CSS transform (WebKit ignores the SVG's viewBox there), decoded as an image from a data URL (which leaves the canvas untainted in Chrome, Safari and Firefox), drawn onto a white canvas and halved down to 16 px for its mips (the plain bilinear filter, which at exactly half is the 2×2 box in every browser). The engine copies each level straight into its page store (`copy_external_image_to_texture`, GPU to GPU), a texture array of 12 sRGB layers sized to about a page's width on screen in device pixels (384 to 1024: WebGL 2 allows 2048). Where that copy waits on the GPU instead (WebGL 2 reads a texture array's image back through the CPU, and Chromium and Safari wait for the frame in flight to do it: 20 to 50 ms a page; Safari's WebGPU 8 to 13 ms), the canvases are kept in memory and their pixels written into the store (`write_texture`): the WebGL build does that from the start, the WebGPU one after two slow copies in a row. No worker can help yet: none of the three engines decodes an SVG image off the main thread (`createImageBitmap` of one fails in a worker), and an `ImageBitmap` of the page image is tainted in Chromium.
- **Which pages.** The layers hold the book in hand's pages that can be seen now or next, nearest first: where a turn or jump is heading, the open spread and the faces under it (they show through), what the engine draws this frame (its live leaves and the blocks' top and bottom faces, those of leaves turning together too), and a turn either way. The one least recently wanted makes room, and goes back to blank paper before anything else is put in its layer, so a page is never shown with another's image. One page is drawn at a time: the decode is asynchronous, then while the book moves the page itself is drawn in the idle time after one frame (`requestIdleCallback`; just after the frame where there is none, as in Safari) and its smaller levels and the copies after the next, so no frame carries a whole page (about 3 ms and 2 ms in Chromium's WebGL build, 0.4 ms on its WebGPU, 3 and 1 ms in Safari's WebGL) and a turn never waits on one; an upload wakes one frame. Until its image is up a page is blank paper.
- **Printed paper.** The page shader samples the image with explicit gradients (trilinear, 4× anisotropic) and multiplies it into the paper's colour as ink, before the same lighting, gutter shade and grain; the back page shows through as before (the image blurred one mip level further, and five taps 2.5 levels further for the ghost). Each live leaf names its two faces' layers in its uniforms; the blocks' faces carry theirs in their vertices.
- **Covers.** Each titled book has a layer of a cover store, a 512 px mask lettered with the 2D canvas: the front board on the left (the title in spaced capitals over a rule, the author toward the foot), the spine on the right (the title running from head to foot with the letters' tops toward the front board, drawn in the spine's own proportions, which the engine reports, then squeezed into the region). The board shader stamps the accent colour through it as foil, as it did the made-up bars.
- **Text on the page.** At rest, each page of the spread is laid out again in a shadow root over the canvas (the same markup and stylesheet as its image, so the document's CSS can't move a line), its text transparent. A page on screen is curved, which no CSS transform follows, so every word gets a box of its own (`inline-block`) and the affine transform that puts its four corners where the engine draws them (`page_points`: the leaf's chain, its curl and its face, projected as the vertex shader does), on top of the page's own transform fitted over its type block. The words are its runs of non-spaces, except in scripts written without spaces (Chinese, Japanese, Thai…), which `Intl.Segmenter` cuts into words in the text's `lang`, only between two of their characters where a line may break (a closing bracket or stop stays with the word before, an opening bracket with the word after), and a word whose line breaks inside it is boxed a line at a time: a box is a break opportunity either side, so boxing adds none the page image doesn't have and takes away none it used. Each box is mapped from where the page image prints its word (a justified Chinese or Japanese line is spread between its characters, which boxes are not); a paragraph whose lines would break differently boxed stays unboxed and takes an affine fit of its own, good to a few pixels mid-book (5 of the demo book's 169 paragraphs in Chromium, 3 in WebKit, 1 in Firefox). Affine, not projective, because Playwright's WebKit draws a `matrix3d` with perspective terms elsewhere than it lays it out. Only words show the selection (the spaces between them follow the page's fit, off by up to a few pixels mid-book).
- **Screen readers.** The label and the page text change only when the book settles, with the announcement: after 350 ms without a change once the book is at rest (or 1.5 s while something still moves), and nothing when a turn comes back to where it started. The announcement logic is unit-tested with a clock.
- **Rendering on the GPU.** Every book on the stage has a slot in a uniform array (where it stands, its colours) and its mesh vertices name their book, so a shelf draws in one pass; books at rest keep their meshes in a static buffer and only the one in hand is rebuilt each frame. Each chain goes up as a uniform; the vertex shader draws a cubic Hermite through it and adds the curl. Two lights and a pointer-following spot, with soft shadow maps; the paper's own shading writes its lit colour straight out (no tone mapping), while the page edges and the shadow on the wall go through a filmic curve.

## Layout

```
crates/books3d-sim/      the page physics: no GPU, no platform code (cargo test runs it)
crates/books3d-engine/   the renderer and stage on wgpu: camera, the book's pose, lights, picking, meshes
crates/books3d-web/      wasm-bindgen bindings; build-web.sh builds WebGPU and WebGL 2 packages
packages/core/           @books3d/core: createBook, the page side (input, frame loop, fallback, page images, what screen readers get, paginate)
apps/studio/             Book Studio (Vite + Tweakpane)
```

The workspace has the same shape as card3d. The engine is Rust on wgpu, which compiles to:
- WebGPU in browsers;
- a WebGL 2 build of the same code for browsers without WebGPU;
- Metal, Vulkan or DX12 for native apps.

The physics lives in its own crate with no GPU dependency. Every host runs the same numbers, and the feel is unit-tested without a GPU: a turn's timing at any frame rate, landing without a bounce and coming to rest exactly within two seconds, a page under a resting pointer letting the book sleep, leaves never passing each other, the release rule, the drag mapping, curves keeping their length, a pure pose, the open and close timeline at 30, 60 and 144 Hz, the hinge's gain, the follow spring never overshooting, a closed book drawing nothing while idle, a fling's travel at any frame rate, flaps that open one way and close after, the flap step being exact, a chunk's landing time at any frame rate and its leaves staying hidden while it turns, gathering at the edge and flicking through, the shelf's 150 ms step limit, wheel threshold and inertia filter, its drag ladder, swipe axis lock, fling and settle, read mode's snap with its look-ahead, rubber banding and pinch limits, a zine's level spread, fanned reveal and cover taps.

| Build | main wasm (gzip) | JS glue and chunk loader (gzip) | chunks (gzip): shelf, spin, read, zine, shared |
| --- | --- | --- | --- |
| WebGPU | 106 KB | 15 + 1.4 KB | 2.7, 2.5, 2.6, 0.7, 0.5 KB |
| WebGL 2 fallback | 730 KB | 14 + 1.4 KB | 2.7, 2.2, 2.6, 0.7, 0.5 KB |

Each build is a main module, which is all an open book needs, and a wasm chunk for each of the engine's optional parts (`crates/books3d-engine/src/parts.rs`, cut out by wasm-split): the shelf, the closed book's spin and flapping boards, read mode, and a zine's rules. A page downloads the parts its book needs with the main module (a closed book its spin, a shelf the shelf and the spin, a phone read mode) and the others when they are wanted: the spin as an open book starts to close (it is in before the boards are shut), read mode when it is turned on, a zine's rules before the design that asks for them. A part that can't be downloaded is retried once, then fails with an error named `Books3dLoadError` (a network problem: the page doesn't fall back to WebGL for it). Every file but each build's entry has its content hash in its name. The WebGL build carries naga's WGSL-to-GLSL translator and only loads where WebGPU isn't available. `build-web.sh` fails if a main module or a chunk grows past its budget (110 KB gzipped for the WebGPU main module, about 8 KB of it the shader's source, minified at build time).

## Next

- A gathered bunch's top leaf staying live as it is flicked (twisting with its own drag curl as the bunch turns); for now the whole bunch turns as one block.
- Live DOM on pages (links, form controls), drawn again when it changes.
- Page images drawn off the main thread, once a worker can decode an SVG image (none of Chromium, WebKit and Firefox can today).
- `@books3d/element` and `@books3d/react`.
- Native hosts: a C interface, a Swift package and an Android library, as in card3d.
- Vertical text (Japanese and Chinese set top to bottom, `writing-mode: vertical-rl`), which binds on the right as a right-to-left book does.

## Checks

```sh
pnpm check        # format, lint, typecheck, knip, dependency-cruiser, the Rust crates' notices, tests
pnpm check:rust   # rustfmt, taplo, typos, crate layering, cargo shear, cargo deny, tests, clippy (workspace and both wasm builds)
pnpm build && pnpm pack:check   # what @books3d/core would publish, with publint and attw (publishes nothing)
pnpm notices      # regenerate THIRD_PARTY_NOTICES.md after a Cargo.lock change
```

The module boundaries are dependency-cruiser's (`.dependency-cruiser.cjs`: no cycles, the package never imports the studio, the studio uses only the public entry point) and, for the crates, `scripts/check-rust-layers.mjs` (the physics depends on none of our crates and nothing GPU or platform; the engine on the physics; the web host on both). CI (`.github/workflows/ci.yml`) runs all of it on every push and pull request.
