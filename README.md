# 📖 books3d

3D books whose pages turn like paper. A closed book stands on its own: drag it to turn it over in your hand (its boards flap open as it spins), or click it and the front board swings over, then the pages fall open after it. Press a page and drag it: it lifts out of the gutter, rolls toward your hand and follows it over the spine. Let it go and it settles on the side you were pulling toward, without a bounce. Jump further and a whole bunch of leaves turns over together; hover the fore-edge and a bunch lifts there, ready to be flicked through. Put several books on a shelf and step along their spines; the one you pick comes out in front, to turn over or open. Or make it a zine: a stapled booklet of paper that fans open and turns stiffer. Hover and the page under the cursor curls a little, and the whole book leans with you.

## Run it

You need Node 20.19+, [pnpm](https://pnpm.io), Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.130 and `wasm-opt` (binaryen).

```sh
pnpm install
pnpm build:wasm   # both engine builds into packages/core/wasm/
pnpm dev          # Book Studio on http://localhost:5190
```

Book Studio shows a book (open, or closed with **Open** to open it) with a panel for its feel (the leaf dynamics, the page shape, the drag curl, the pointer and the stacks' lean) and its look. It opens in the dark theme; `?light` switches, `?backend=webgl` forces the fallback, `?nopanel` folds the panel, `?shelf` (or the **Shelf** link) shows a shelf of sample books and `?read` forces the phone's read mode. Your settings are kept in the browser, and **Copy as JSON** gives them to you for code.

To draw a still without a browser (Metal, Vulkan or DX12):

```sh
cargo run -p books3d-engine --example still -- out.png [rest|drag|turn|closed|peek|opening|closing] [seconds] [dark] [page=N]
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

## How it works

How the pages move:

- **No cloth.** Six leaves around the reading position are live; the rest of the book is two blocks, one either side. Each live leaf has one number, its angle at the spine (0 lying right, π lying left), driven by a damped spring toward the side it belongs on: gentle far away, heavily damped over the last 54°, so it lands without bouncing. When several leaves are in the air they move at a steady pace instead, and a leaf never passes the one above it.
- **An analytic shape.** Each frame a leaf's shape across the page is a curve of its tangent angle, θ(u), whose sweep follows the eased angle: the page rolls out of the gutter while its outer part stays almost flat. The curve is integrated into 33 points at equal arclength along an offset of its centre line, so every leaf keeps its length and neighbours nest instead of crossing. The blocks and the boards under them come from the same curve.
- **The drag.** A press takes the top leaf of that side (or the one in the air heading that way); dragging maps the pointer's travel to an angle (73% of the view's width is half a turn), followed at 60% per frame and smoothed again for drawing. Let go: any move of 5 px or more toward the turn commits it, anything else falls back, and the leaf starts from rest either way. A press while leaves are flying brakes them.
- **The curl.** While a page is held, hovered or flying, the vertex shader rolls it about a line near the fore-edge, lifting only away from the stack, tilted with where you hold it.
- **The binding.** The closed book is the same stack of leaves lying flat between two boards and a rounded spine. Each board bends at the spine through a five-bone hinge whose bones turn by 0.8 of the one before, so a root angle α swings the board 3.36α in all; the joint is short (0.7 units), the rest of the board rigid. The endpapers line the boards and turn onto the block in the gutter.
- **Opening and closing.** Two tweens: the boards over 980 ms (easing in, t²) and, from the moment they are halfway, the pages over 900 ms (`t^2.4 / (t^2.4 + (1−t)^1.1)`, slow out of the gutter). The front board takes a 56° root swing (188°) at the first page; as reading goes on the swing passes to the back board, and the whole page frame turns with the back board through a follow spring (95% of its swing, engaging gradually, then tracking with a 15°-per-frame cap). The pages show from a quarter of the way in, leaf by leaf 90 ms apart. Closing runs both tweens back at once, easing out, with each frame's step capped at 34 ms.
- **The closed book's pages.** Each half of the block follows its board through the same spring (at 70% while closed) and bends more the further it swings; hovering the closed book lifts the front board 5° at the root.
- **Turning it in the hand.** Dragging the closed book turns it (0.0084 rad per pixel for a mouse, yaw across and pitch up and down; a finger only turns it, after a 10 px sideways move); upside down, sideways drags are mirrored so the book still follows the hand. Let go and it carries on at the pointer's speed over its last 100 ms (capped at 0.42 rad a frame), slowing 5% a frame. Left upside down, it rights itself after 2 s, over 5 s.
- **Flapping boards.** The book's angular velocity, smoothed at 11/s, sets a target for the front board (0.0592 × its average, capped at 28° at the root) and 1.5× that the other way for the back; each board follows with the exact step of a critically damped spring (ω₀ = 40), opening one way only and never past 80°.
- **Many leaves at once.** A jump of more than three leaves turns as one chunk: a block of those leaves posed with the same curve as a single leaf at its angle, lifted 7° at the spine while it goes. It starts after 120 ms and takes 700 ms plus 45 ms per doubling of the count (at most 1.1 s), quick through the middle; meanwhile the reading position slides through it a fraction of a leaf at a time, so the whole book rolls as it goes, and the live leaves inside it are hidden. Hovering a block's fore-edge (the thin band of page edges) gathers the leaves from the reading position to the one under the pointer and lifts them 16°; a flick over 0.7 px/ms or a click sends them over, leaving the edge for 90 ms lets them down.
- **A shelf.** The books stand spine-out in a row behind and below the one in hand, which comes out into the closed pose (and goes back) with a 0.2 s smooth follow. The selection moves one book at a time, never faster than one per 150 ms: a sideways wheel every 80 px (once a gesture has stepped, a trackpad's dying inertia is ignored), a drag after 60 px and then by a ladder that gets dearer while the drag is fast (115 px a book rising to 1200, easing to 600; it comes back down over 0.6 s when the drag slows), a swipe after 64 px once a 10 px move has settled that it is sideways. A fling adds 0.15 s of its speed, at most three books, taken one per 150 ms; the row then settles on a quintic from where and how fast it was (0.3 to 0.9 s), or after a single step on a slightly springy follow. A hint nudges it 0.42 of a book out and back over 1.1 s. While the book in hand is open the row sinks out of view.
- **Reading on a phone.** Open, the view zooms so a page fills the screen's width (at most 3×) and centres one page. A finger pans between them, giving at 0.28 past the ends; let go and it springs (stiffness 140, damping ratio 0.75, per axis) to the nearer page, looking 0.18 s ahead along the finger's speed. Two fingers zoom from half to twice the fit, giving at 0.35 past either. A finger held 300 ms without moving more than 8 px, or one swiping sideways past 8 px when the pan is already at that end, is handed to the page as a drag (a half turn over 1.46 screen widths); a tap turns toward its half. The page in view pushes the book as the cursor does on a desktop.
- **Zines.** A zine runs the same page system with every leaf live and its own paper: stiffness 1.111683 and damping 0.4, bending half as far, each leaf rolled 45° (by its angle's cosine) so the booklet lies as a stapled one does, its spread kept level by the page frame. It has no boards: its first and last leaves are paper covers. Opening, it fans its leaves up and lets them collapse from the back, each 1.2 s × its share after the reveal, over 0.8 s. Its page colours are taken raw, it doesn't lean with the cursor, and a tap on a cover (the front unturned, or the back) closes it.
- **Every rule is per 60 Hz frame**, applied through `60·dt`, with slow frames split into 60 Hz steps, so the feel holds at any refresh rate.
- **Rendering on the GPU.** Every book on the stage has a slot in a uniform array (where it stands, its colours) and its mesh vertices name their book, so a shelf draws in one pass; books at rest keep their meshes in a static buffer and only the one in hand is rebuilt each frame. Each chain goes up as a uniform; the vertex shader draws a cubic Hermite through it and adds the curl. Two lights and a pointer-following spot, with soft shadow maps; the paper's own shading writes its lit colour straight out (no tone mapping), while the page edges and the shadow on the wall go through a filmic curve.

## Layout

```
crates/books3d-sim/      the page physics: no GPU, no platform code (cargo test runs it)
crates/books3d-engine/   the renderer and stage on wgpu: camera, the book's pose, lights, picking, meshes
crates/books3d-web/      wasm-bindgen bindings; build-web.sh builds WebGPU and WebGL 2 packages
packages/core/           @books3d/core: createBook, the page side (input, frame loop, fallback)
apps/studio/             Book Studio (Vite + Tweakpane)
```

The workspace has the same shape as card3d. The engine is Rust on wgpu, which compiles to:
- WebGPU in browsers;
- a WebGL 2 build of the same code for browsers without WebGPU;
- Metal, Vulkan or DX12 for native apps.

The physics lives in its own crate with no GPU dependency. Every host runs the same numbers, and the feel is unit-tested without a GPU: a turn's timing at any frame rate, landing without a bounce, leaves never passing each other, the release rule, the drag mapping, curves keeping their length, a pure pose, the open and close timeline at 30, 60 and 144 Hz, the hinge's gain, the follow spring never overshooting, a closed book drawing nothing while idle, a fling's travel at any frame rate, flaps that open one way and close after, the flap step being exact, a chunk's landing time at any frame rate and its leaves staying hidden while it turns, gathering at the edge and flicking through, the shelf's 150 ms step limit, wheel threshold and inertia filter, its drag ladder, swipe axis lock, fling and settle, read mode's snap with its look-ahead, rubber banding and pinch limits, a zine's level spread, fanned reveal and cover taps.

| Build | wasm (gzip) | JS glue (gzip) |
| --- | --- | --- |
| WebGPU | 114 KB | 14 KB |
| WebGL 2 fallback | 726 KB | 13 KB |

The WebGL build carries naga's WGSL-to-GLSL translator and only loads where WebGPU isn't available. `build-web.sh` fails if the WebGPU build's wasm grows past 120 KB gzipped (about 10 KB of it is the shader's source).

## Next

- A gathered bunch's top leaf staying live as it is flicked (twisting with its own drag curl as the bunch turns); for now the whole bunch turns as one block.
- Sound: the paper and board cues (a grab, a page flopping over, landing, rustling under the cursor, a board's slap shut). They need audio of our own first.
- Page content as textures (images, live DOM), with real text kept in the DOM for search and screen readers.
- `@books3d/element` and `@books3d/react`.
- Native hosts: a C interface, a Swift package and an Android library, as in card3d.
- Lazy chunks with wasm-split and fingerprinted file names, once the engine has optional parts.

## Checks

```sh
pnpm check        # format, lint, typecheck, knip, dependency-cruiser, the Rust crates' notices, tests
pnpm check:rust   # rustfmt, taplo, typos, crate layering, cargo shear, cargo deny, tests, clippy (workspace and both wasm builds)
pnpm build && pnpm pack:check   # what @books3d/core would publish, with publint and attw (publishes nothing)
pnpm notices      # regenerate THIRD_PARTY_NOTICES.md after a Cargo.lock change
```

The module boundaries are dependency-cruiser's (`.dependency-cruiser.cjs`: no cycles, the package never imports the studio, the studio uses only the public entry point) and, for the crates, `scripts/check-rust-layers.mjs` (the physics depends on none of our crates and nothing GPU or platform; the engine on the physics; the web host on both). CI (`.github/workflows/ci.yml`) runs all of it on every push and pull request.
