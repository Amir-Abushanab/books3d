# How books3d works

What a contributor needs to know about the engine's insides. The public API is in the [package's README](packages/core/README.md). Memory, download sizes and measurements are in [PERFORMANCE.md](PERFORMANCE.md).

- [Layout](#layout)
- [The frame loop](#the-frame-loop)
- [The physics](#the-physics)
- [Rendering](#rendering)
- [Pages and covers on the GPU](#pages-and-covers-on-the-gpu)
- [Right to left, top-bound and page shapes](#right-to-left-top-bound-and-page-shapes)
- [Lazy parts](#lazy-parts)
- [Testing](#testing)

## Layout

```
crates/books3d-sim/      the page physics
crates/books3d-engine/   the renderer and stage on wgpu
crates/books3d-web/      the browser bindings and the web build
packages/core/           @books3d/core, the page side
apps/studio/             Book Studio
```

**`books3d-sim`** owns the physics: the live leaves (`leaf.rs`), the leaf curve (`curve.rs`), the boards and their hinges (`cover.rs`), opening and closing (`look.rs`), leaves turning together (`chunk.rs`), the closed book in the hand (`spin.rs`), the shelf's row (`shelf.rs`) and its scenes' poses and cameras (`scenes/`), read mode's view (`read.rs`), the rules of rigid bindings (`bound.rs`) and zines (`zine.rs`), and the tuning values (`params.rs`). It has no GPU or platform code, so every host runs the same numbers and `cargo test` runs it anywhere.

**`books3d-engine`** owns the stage (`lib.rs`: camera, the book's pose, lights, picking, the frame) and the renderer (`gpu.rs`, with one WGSL shader in `shaders/book.wgsl`). `mesh.rs` builds the blocks and boards on the CPU each frame, and the edges of the live leaves lying on the stacks: on each leaf with another on it, what shows of it past that one, in the blocks' edge material with the edge texture spanning the book's leaves, so a stack's edge is one band whichever of its leaves are live (they lie on the leaves' faces and draw with the leaves' depth slope, in pipelines of their own). `parts.rs` holds the optional parts. The shelf's scenes are in `scenes/` (a stack, a crate, a spiral bookcase, the Library of Babel, and the box scenery they draw with its own shader, `shaders/scenery.wgsl`). The parts' code lives in `extras.rs` (other bindings and details), `thumbs.rs`, `hardware.rs` (clasps and bosses), `scroll.rs`, `strip.rs` (an accordion pulled out) and `read.rs`. `textures.rs` makes the paper grain and the page-edge texture. `examples/still.rs` renders a PNG natively.

**`books3d-web`** wraps the stage as `BookView` with wasm-bindgen. `build-web.sh` builds the WebGPU package and, with `--features webgl`, the WebGL 2 one, splits each into parts, optimises and fingerprints them, and checks the size budgets.

**`@books3d/core`** (`packages/core/src`) is the page side:

| File | What it owns |
| --- | --- |
| `book.ts`, `shelf.ts` | `createBook`, `createShelf` and their public objects. |
| `mount.ts` | Picking the build, sizing the canvas, the frame loop, input, loading parts. |
| `model.ts` | `Design`, `Params` and their defaults, packed into the engine's arrays; which parts a design needs (`designParts`). |
| `content.ts`, `page.ts` | Book content, the printed page's box and stylesheet. |
| `paginate.ts`, `commentary.ts` | Splitting HTML into pages; commentary pages. |
| `raster.ts`, `textures.ts` | Drawing pages into images and keeping the engine's page store filled. |
| `covers.ts`, `motion.ts` | Cover atlases and the cover store; moving covers. |
| `text-layer.ts` | The transparent text over the pages. |
| `a11y.ts` | Labels, the live region and the hidden HTML spread. |
| `sound.ts` | Web Audio. |

The page images, text layer, moving covers and sound are dynamically imported, so a book loads them only when it needs them.

**Book Studio** (`apps/studio`) is a Vite app with a Tweakpane panel. It uses only the package's public entry point. The famous books live in their own folders under `src/` with their assets in `public/`, and load when picked.

dependency-cruiser enforces the TypeScript boundaries (no cycles, the package never imports the studio, the studio uses only the public entry point). `scripts/check-rust-layers.mjs` enforces the crates' layering: the physics depends on none of our crates and nothing GPU or platform, the engine on the physics, the web crate on both.

## The frame loop

The host owns the loop. `mount.ts` runs one `requestAnimationFrame` tick at a time:

1. `view.advance(now)` steps the stage and returns whether anything moves.
2. Sound reads the frame's cues (`view.cues()`).
3. `view.render()` draws. A snapshot waiting is copied in this same task, since neither build keeps a frame's pixels afterwards.
4. `sync()` reads the page, the open state and the selection back and fires `onPage`, `onOpen` and `onSelect`.
5. If something moves, or a pointer is held, the next frame is requested and the text layer hides. Otherwise the text layer shows, the live region speaks, and the loop sleeps. It wakes on input, on an API call, or after `view.wakes_in()` seconds when the engine will start moving on its own (a book left upside down rights itself).

Every rule in the physics is written per 60 Hz frame and applied through `60·dt`, so the feel is the same at any refresh rate. The stage's clock (`Clock` in the engine's `lib.rs`) gives a frame the time since the one before while the stage moves; the first frame after it stopped, however long the loop slept, steps by one frame at the pace the frames last came at, and the physics steps its timeline, like everything else, by 50 ms at most. Nothing moves further because nobody was drawing. Times go in as seconds and pointer positions as CSS pixels from the canvas's top-left.

## The physics

### Leaves

There is no cloth solver. Six leaves around the reading position are live; the rest of the book is two blocks, one either side. Each live leaf has one number, its angle at the spine (0 lying right, π lying left), driven by a damped spring toward the side it belongs on. The spring is heavily damped near the end, and the leaf keeps a minimum speed over the last degrees so it lands exactly and the book can sleep. When several leaves are in the air they move at a shared steady pace. A leaf never passes the one above it. A turn sets off at once and the window moves with it; a leaf still in the air that it leaves behind stays live until it lands.

Each frame a leaf's shape across the page is an analytic curve of its tangent angle, θ(u), integrated into 33 points at equal arclength. Every leaf keeps its length and neighbours nest without crossing. The blocks and the boards under them come from the same curve.

A press takes the top leaf of that side. Dragging maps the pointer's travel to an angle (`halfTurnWidth` screen widths per half turn). On release, a move of 5 px or more toward the turn commits it; anything else falls back.

### Curl

While a page is held, hovered or flying, the vertex shader rolls it about a line near the fore-edge, lifting only away from the stack and tilted with where it is held. Let go, it flies on rolling as a page held at its fore-edge does, its fold tilted with the pointer's height, by 30° at least. The whole book also leans toward the page under the cursor, the leaves and blocks curling back against the lean so the fore-edges stay put and the gutter rolls.

### Boards, opening and the closed book

The closed book is the same stack of leaves between two boards and a rounded spine. Each board bends at the spine through a five-bone hinge. Opening is two tweens, the boards' swing and then the pages' reveal; closing runs both back. As reading goes on, the whole page frame turns over the book, so it rolls with a leaf in flight while the pages at rest keep their place.

Dragging the closed book turns it in the hand (`spin.rs`). It carries on with the pointer's speed and slows, and its boards flap with its angular velocity through a critically damped spring.

### Chunks

A jump of more than three leaves turns as one chunk: a block of leaves posed with the same curve as a single leaf, lifted at the spine. Meanwhile the reading position slides through it and the live leaves inside it are hidden. Hovering a block's fore-edge gathers the leaves up to the one under the pointer; a flick or click sends them over. A gathered chunk's top leaf stays live and turns on it, curling as a held leaf while the press lasts; the chunk takes on that curl (rolled on the CPU as the leaf shader rolls a leaf, over 12 rows up the page) and twists about the spine, the corner nearer the hand rising up to 26° more while it is lifted.

### Shelf

The books stand spine-out in one row, packed by their spines' widths. The selected book turns face-out in its place, and the row parts round it. While the row moves, the face-out turn is shared between neighbours so one turns in as the other turns out. Every motion of the row is critically damped and only an end of the row springs. Opening from the shelf brings the book forward and centres it first, then swings the boards. Shut, it steps back into the row.

A shelf's scene (`createShelf({ scene })`) keeps the row as its track: its steps, keys, drag, wheel, fling, glide, hover and the lead to open are the row's, laid along places of the scene's own (`Row::with_slots`) and, but for the row, with no end holding it. The scene only maps the row's state to places (`books3d_sim::scenes::Placed`: a point, a frame the book stands in, how far it is turned face-out, whether it can be picked, and whether it is seated as the row seats a book of another size or placed by its own middle), a camera and scenery. A scene that rests its books on each other and on its scenery places them by their real boxes (`Dims::solid`: each binding's own thickness and height, the rounded back, a spiral's coil; `Dims::facing` for a top-bound or right-to-left book), and hands its scenery over as boxes too (`Slab`), so the physics' tests can check that nothing runs into anything. Each ends where the row does: as the book in hand comes forward to open it is carried exactly to the row's own place (`stance`), so opening, reading and closing are the row's. A stack and a crate run up the screen (their input's axes swapped); the crate's book in hand, pressed and pulled up, comes out to open (the stage opens it, as a click would). The crate is rigid and as long as its books need: each book has one place leaning back in the pack behind the gap and one leaning forward in the pack before it, both fixed in the crate, and stands upright in the gap in hand; a step only tips one book forward about its foot and stands the next up, and the view follows the gap. As the book in hand comes out, the crate swings down out of the view about the eye (about the line along the crate's width, so the book parts from it up between its sides). The spiral bookcase is a stair: a flat tread for every book round a newel, the books set round it by their thickness at their fore-edges (so they fan apart toward their spines and never meet), the rise a turn worked out so each clears the tread over it a turn up. Its book in hand slides out along its own line until its fore-edge is past every spine near it, and only then turns face-out (`Dims::turned` gives a book's box at any turn); the two windows of the row's face-out share don't overlap, so two books changing places never meet. Opening, the case swings out of the view to the side about the eye. The stack's books lie in piles on a board, the first of each pile on top, their spines' edges in one line along the front and each book centred across its pile, so every book's weight and that of all the books on it is over the one below; each rests on the one under it by its own box's thickness (a coil, a rounded back and a board book's boards with it). Its book in hand is drawn straight out toward the viewer between the books over and under it until its fore-edge is clear of every spine in its pile; only then do the books that were on it come down onto the one under it (the nearest first), while it is turned up out before the pile and set back to stand on the board leaning on the pile's front (where it stands is worked out from the pile as it is without it: its back on the highest edge it meets, or its top corner on a spine). Going back, the pile is open again before the book starts in, and a hovered book comes no further out than a book stood before its pile leaves room for. A right-to-left book lies on its face, so every spine in a pile reads the same way up. The piles are framed by what the eye sees of them: all of them with their board and its shadow, across and up the view, or, where that would leave them too small, one pile at a time between two mists, its neighbours set off out of the view along a longer board. Opening, the book in hand is lifted off its pile and the piles swing down out of the view about the eye, through a mist at its bottom edge. The Library of Babel keeps the row's own places (its books stand on the eye-level shelf of one wall of a hexagonal gallery) and builds the room round them: the wall is behind the back of the deepest book, the shelf's board reaches under a book standing face-out, the rows of other books beside the row leave room for a face-out book at either end, and a top-bound book is lifted over its board as it rolls face-out (`Babel::near`, `Babel::lift`; its tests hold the books to them). The room has its own light: boxes of a kind from 10 are lit in the scenery's shader by their wall's hanging lamp (a pool whose place on the box travels with it, the colour packed into one of the box's spare numbers), a dim cool ambient and a haze with distance, not by the books' lights; the books' shadow still falls on them, and each lamp is a glow drawn in the shades' pass (a globe and a halo, by how near the eye's line passes its middle, so one upright box serves from any side). The camera is out over the shaft with a wide view, and eases to the stage's own as the book comes out. The scene's part wraps the row's trait object (`scenes::Shown`), so the row's code stays in the `shelf` part, and makes each book's pose itself (`Shelf::pose`; a right-to-left book in another frame is posed in the frame's mirror image, which the stage's mirror in x turns into a mirror in the frame's own plane). A scene may move the camera (a matrix in view space, identity for the row: Babel stands back and comes in as the book opens), drop the wall, and draw scenery after the books and into the shadow maps with them.

### Read mode

Read mode (`read.rs` in both crates) zooms so one page fills the screen's width and pans between the two by touch, springing to the nearer page on release. The pages are measured where their paper is (the page lying on each stack, which on a thick stack is nearer the eye and further out than the board under it): the wider of the two fits the width and each rests with its own middle centred.

Out of read mode the book in hand is made smaller where the view is too small for it (`fit_view` in `lib.rs`): shut, by its own box turned any way in the hand; open, by the spread and by where its stacks lie (a pad's turned-over side stands off the other). A leaf on its way over may pass the view's edge. In read mode a top-bound book whose two pages fit the screen one above the other is shown whole. A held finger, or a swipe past the end of the pan, becomes a page drag.

### Bindings

The bindings reuse the hardcover's page system:

- A paperback leaves the boards undrawn and turns its first and last leaves as stiffer cover leaves.
- A thread-bound book does the same with soft paper covers, and draws the sewing and folded fore-edges.
- Spirals, board books and accordions lay their leaves out rigidly about the spine (`books3d_sim::SPIRAL`, `BOARDS`, `ACCORDION`), with no gutter curve.
- Limp covers are laid out again after the pose, bending along their length. A yapp's lips are turned in over the head and foot, mitred where the board's turn-in meets the flap's, and rise over a rounded corner to close it.
- A scroll runs a paperback's physics with nothing of it drawn: the sheet's position is how far over the leaves have gone.
- A zine keeps every leaf live with its own stiffer paper.

Vellum (`Book::set_stock`, `books3d_sim::VELLUM`) bends less on its way over and curls half as much.

## Rendering

Every book drawn has a slot in a uniform array (its pose, colours and material), and mesh vertices name their book, so a whole shelf draws in one pass. The array holds a batch of 32: a longer shelf draws the books in its view or near it (the `shelf` part picks them by their boxes on screen, and keeps the same ones up until one they lack comes near the view), a batch after another, each draw binding its batch at its offset in the books' buffer. Books at rest keep their meshes in a static buffer; only the book in hand is rebuilt each frame. Each live leaf draws a shared grid mesh, its chain uploaded as a uniform that the vertex shader follows with a cubic Hermite before adding the curl.

`gpu.rs`'s `render` encodes these passes:

1. **Shadow.** A depth pass from the key light over the meshes, a scene's scenery (its own depth-only pipeline, with a bind group layout equal to the shadow pass's, entry for entry) and the leaves, and a second one from the pointer-following spot while it casts a shadow.
2. **Book**, one 4× MSAA pass, in this order:
   - **Block faces, edges and boards**: the meshes built on the CPU. The page faces use the page shader; the edges use `fs_edge` or `fs_edge_finished` (gilt, sprayed, deckled); the boards `fs_cover`; clasps and bosses `fs_metal`.
   - **Leaves**: `vs_leaf` with `fs_page`.
   - **Cut pages**: a book with a thumb index draws its leaves and block faces with `fs_page_cut`, which discards the notches. Only such a book uses those pipelines.
   - **Show-through**: while a book with `showThrough` or vellum is open in hand, the block faces and leaves draw again with `fs_through`, multiplied into what the page drew. It samples the other side's print, mirrored and blurred. Vellum's warmth and shading waves come from this pass too.
   - **Gold**: while a page with gold is up, the faces and leaves draw again with `fs_gold`, blended at the page's own depth and lit as metal.
   - **Scenery**: a shelf's scene's, with its own shader module and pipelines (`scenery.wgsl`: instanced oriented boxes, lit as the books' standard materials are, sampling the key light's shadow map; rows of procedural spines for Babel's shelves; far off, a fog), made by the scene's part the first time they draw. Then its shades, blended over what is there: flat boxes that only catch the key light's shadow, as the wall does (the floor under the crate, darker close round its foot; and the wall's own stand-in while a scene's book comes out, with the wall's exact formula, so the wall can come on with no step). Then its mists: flat boxes before the eye whose blend takes away what is drawn behind them, colour and cover alike, rising across them, so a scene taller or wider than the view (the spiral bookcase) fades into the page instead of ending at the canvas's edge. It binds only the pass's first bind group, so `Globals` in it must match book.wgsl's (a test checks it, and compiles it to GLSL ES 300 with naga).
   - **Wall**: the backdrop that catches the shadow (not for the spiral bookcase or Babel).

Vellum leaves are drawn cockled by their own vertex entry point, `vs_leaf_vellum` (and `vs_leaf_vellum_shadow`), with their own pipelines for the plain, cut, show-through, gold and shadow draws. The leaf rises off its stack in slow waves seeded by its page, flat at the spine, its normal tilted with their slope. The stage gives each live leaf how far it may rise (the slot's `layers.z`): a leaf under another lies flat, its waves ease in as the leaf above lifts off and out as one lands on it, and they go as the boards close, so nothing pokes through. Other books' leaves keep using `vs_leaf`, so their shaders and pixels are unchanged; a branch in `vs_leaf`, or its body moved into a shared function, changed every book's pixels.

Paper writes its lit colour straight out, but for its highlights: in the light theme each channel over 0.88 rolls off toward 0.99 (`paper_out`: the spot's pool on a page keeps its shading and never reaches flat white; the pastedowns and a scroll's rolls take the same). The page edges and the wall's shadow go through a filmic curve.

## Pages and covers on the GPU

### Page images

A page's HTML is wrapped in its printed page (running head, type block, folio), with the page stylesheet inlined and fonts and images embedded as data URLs. It goes into an SVG `<foreignObject>`, is decoded as an image (which leaves the canvas untainted in every engine), drawn onto a canvas and halved down for its mips.

The engine copies each level into its page store, a texture array of 12 layers sized from the open page's size on screen. Eleven hold the book in hand's pages that can be seen now or next, nearest first: where a turn is heading, the open spread, what the engine draws this frame, and a turn either way. The least recently wanted page makes room before its layer is reused. One page is drawn at a time, in idle time between frames, so no frame carries a whole page. The store is made when the book in hand first opens.

The twelfth layer is an atlas of small copies (8 × 8 cells, 64 to 128 pixels wide; 6 × 6 in the smallest store) of the pages round the reading position: those drawn now, then three ahead (the way the turns are going) for each one behind, and all of them ahead while turns come less than 0.4 s apart (a held key, a run of flicks), asked for in the order their leaves will lift. Turns can come quicker than pages can be drawn (a held arrow key turns thirty leaves a second), so a page is drawn from its small copy until its own image is up, and again once that has made room for another: a page is mapped to its layer, to `−2 − cell`, or to −1 for blank paper (`set_page_layer`), and the page shader's `ink` reads the cell. The small copies are drawn sixteen to a sheet, one image and one decode for the lot (`PageRaster.sheet`), so the stylesheet and its fonts are read once for sixteen pages.

Browser differences handled here:

- WebKit decodes a large picture inside an SVG image only when that image is first drawn. A page with pictures is therefore drawn once, tiny, 150 ms before.
- Where the GPU copy stalls (WebGL 2 everywhere, Safari's WebGPU), pages are written as pixels from canvases kept in memory. The WebGL build does so from the start, the WebGPU build after two slow copies in a row.
- No engine can decode an SVG image in a worker, so page images are drawn on the main thread.

A gold page is drawn twice, its gold black and then white. The difference gives the gold's coverage, stored in the image's alpha for `fs_gold`.

### Text layer

At rest, each page of the spread is laid out again in a shadow root over the canvas with transparent text. Every word gets its own box and an affine transform that puts its corners where the engine draws them (`page_points`, which projects as the vertex shader does). Vertical text is measured down its columns. A paragraph whose lines would break differently when boxed gets a single fit of its own.

### Covers

Each book's atlas is drawn on 2D canvases (art, foil, and at half size gloss and emboss) and written as pixels into the cover store, a texture array whose layers shrink on small screens. The art's alpha holds the foil. A shelf's books get a quarter layer each; the book in hand and its neighbours get a whole one. One book is drawn at a time between frames, the book in hand first. The board shader follows the cover material: grain and emboss bump, foil coloured from the swatch by the surface's turn, gloss, glitter and a cloth sheen.

## Right to left, top-bound and page shapes

The physics, picking and leaf model know only one book: bound on the left at the reference's page shape. The other cases are the same book drawn transformed.

**Right to left.** The book is drawn reflected across a plane through the eye (in hand) or through its own place (in the row), so its image is the screen's mirror of the book the physics turns. The pointer goes in mirrored. The lights stay as they are, so it is lit like its neighbours. A reflection turns triangles over, so `vs_leaf` swaps each face's page. Page images and covers go in mirrored so they read the right way round, and the text layer mirrors its points.

**Top-bound.** The book is drawn a quarter turn clockwise about the view axis, by a matrix from the `details` part. The pointer goes in turned back and `page_points` comes out turned. Page images are drawn into the store turned a quarter anticlockwise and boards turned into the atlas, so both read upright. Read mode's pan turns with it, so the pages sit one above the other. The key and fill lights turn with the book in hand; its shadow stays where the room casts it.

**Page shapes.** The physics keeps the reference's page width. A book of another `aspect` is stretched up the page in its model matrix, so leaves, blocks, boards, picking and the text layer all follow, and scaled to keep the page's area. The cover atlas keeps its regions; boards are squeezed into theirs.

## Lazy parts

Each web build is a main module, which is all an open book needs, plus a wasm chunk for each optional part. The parts are `#[wasm_split]` split points in `crates/books3d-engine/src/parts.rs`, cut out by wasm-split in `build-web.sh`:

| Part | What it holds |
| --- | --- |
| `shelf` | The shelf's row, and its scenes' loaders. |
| `stack`, `bin`, `spiral`, `babel` | The shelf's scenes: a stack, a crate, a spiral bookcase, the Library of Babel. Their scenery and shared code are a chunk of their own. |
| `spin` | The closed book turned in the hand, its boards flapping. |
| `read` | Read mode. |
| `binding` | Zine, spiral, board book, accordion and limp-cover rules, and what they draw. |
| `details` | A paperback's spine, a jacket, ribbons, headbands, a top binding's turn. |
| `thumbs` | A thumb index's notches and tabs. |
| `metal` | Clasps and bosses. |
| `scroll` | A scroll's sheet and rollers. |
| `strip` | An accordion's strip pulled out flat. |

Code that two parts share is a chunk of its own; the rounded blocks, shared by `binding` and `thumbs`, are one, and the scenes' scenery another. A scene's split point is reached only from the `shelf` part's code, so its loader is in that part and not the main module (a split point loaded from the main module costs it some 150 bytes gzipped). wasm-split's cost model folds smaller shared crumbs into the main module.

A part's code is reached only through what its split point returns (a constructor, trait object or kit of functions), so the main module never calls into it directly. Natively, parts are linked in and load at once. A design's parts are decided by `Design::needs` in Rust and `designParts` in `model.ts`, which must agree. The page preloads the parts a book starts with alongside the main module, and fetches others when first wanted. A failed download is retried once and then rejects with `Books3dLoadError`.

### Size budgets

`build-web.sh` fails the build when a main module or chunk grows past its budget, in bytes gzipped (`gzip -9`). The budgets are environment variables at the top of the script: `BUDGET_pkg` and `BUDGET_pkg_webgl` for the main modules, `BUDGET_split_<part>` for each part, `BUDGET_chunk_binding_thumbs` for the rounded blocks and `BUDGET_chunk` for any other shared chunk. A new part with no budget fails the build too.

Each budget sits just above its module's size. Raising one is a decision: it means every book that loads that module downloads more. Record what the change cost in PERFORMANCE.md when you raise it. Moving code from the main module into a part is the usual way to make room.

## Testing

- **Rust tests.** `books3d-sim`'s tests (`src/tests.rs`) cover the feel without a GPU: turns landing without bounce at 30, 60 and 144 Hz, leaves never passing, the drag mapping, the open and close timeline, chunks, the spin, the shelf's row and its input (and a golden trace of the row, hashed bit for bit at 30, 60 and 144 Hz), its scenes (each lands in the row's place exactly, settles without overshoot; the crate driven through every book both ways, hovers, a drag, a wheel, its pull and seven books opened and shut at 30, 60 and 144 Hz with Book Studio's own mix of shapes and bindings, no book's box ever into another's or a plank's, every resting book touching what it leans on and the floor, and nothing left in view or in the room the open book takes; the spiral bookcase the same way, every book's foot on its own tread and none into another, the newel or a tread), read mode, and zines. The engine checks the boxes those tests use against every binding's mesh.
- **vitest.** `packages/core` tests the announcements, commentary pages, covers, the design packing and `designParts`, pagination and the text layer. Book Studio tests each famous book's text and layout.
- **`pnpm check`**: oxfmt, oxlint, typecheck, knip, dependency-cruiser, the Rust notices check, one version across the workspace (`scripts/sync-versions.mjs --check`), and every package's tests.
- **`sh scripts/check-rust.sh`** (`pnpm check:rust`): rustfmt, taplo, typos, the crate layering, cargo shear, cargo deny, `cargo test`, and clippy with `-D warnings` over the workspace and both wasm builds. `--online` also checks RustSec advisories; `--fix` formats first.
- **`pnpm pack:check`** after `pnpm build`: packs `@books3d/core` as `pnpm publish` would and checks the tarball's contents, then runs publint and attw. Nothing is published.

CI (`.github/workflows/ci.yml`) runs the Rust checks, both wasm builds with their budgets, and then `pnpm check`, the builds and `pnpm pack:check` with those wasm builds.

### Stills

Rendering changes are checked by pixel comparison. Take screenshots, or `still` example renders, before and after a change, and compare them pixel for pixel for the books the change should not touch. Those must be identical. A shader change that only some books use belongs behind its own entry point and pipelines (as `vs_leaf_vellum`, `fs_page_cut`, `fs_through` and `fs_gold` are), since even an unused branch in a shared shader can change how GPU compilers lay it out and shift other books' pixels.

```sh
cargo run -p books3d-engine --example still -- out.png [rest|drag|release|turn|jump|closed|peek|opening|closing|spin|shelf|shelf-open] [seconds] [dark] [page=N] [at=X,Y] [zine] [rtl] [aspect=X] [scene=stack|crate|spiral|babel] [mixed] [select=N] [steps=N] [hover=X,Y] [size=WxH]
```
