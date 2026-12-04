# 📖 books3d

3D books whose pages turn like paper. Press a page and drag it: it lifts out of the gutter, rolls toward your hand and follows it over the spine. Let it go and it settles on the side you were pulling toward, without a bounce. Hover and the page under the cursor curls a little, and the whole book leans with you.

## Run it

You need Node 20.19+, [pnpm](https://pnpm.io), Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.130 and `wasm-opt` (binaryen).

```sh
pnpm install
pnpm build:wasm   # both engine builds into packages/core/wasm/
pnpm dev          # Book Studio on http://localhost:5190
```

Book Studio shows an open book with a panel for its feel (the leaf dynamics, the page shape, the drag curl, the pointer and the stacks' lean) and its look. It opens in the dark theme; `?light` switches, `?backend=webgl` forces the fallback and `?nopanel` folds the panel. Your settings are kept in the browser, and **Copy as JSON** gives them to you for code.

To draw a still without a browser (Metal, Vulkan or DX12):

```sh
cargo run -p books3d-engine --example still -- out.png [rest|drag|turn] [seconds] [dark]
```

## Use it

```ts
import { createBook } from "@books3d/core";

const book = await createBook(canvas, {
  design: { leaves: 120, cover: "#2b3352", dark: true },
  params: { damping: 0.3 },
  onPage: (page) => console.log("open at", page),
});
book.next();
```

The book takes WebGPU when the browser has a usable adapter, and otherwise falls back to WebGL 2. The canvas is transparent: the page behind it is the background. It draws only while something moves. It turns pages by drag, click, arrow keys or `next()` / `prev()`. With reduced motion turned on, a turn lands at once instead of swinging over.

## How it works

How the pages move:

- **No cloth.** Six leaves around the reading position are live; the rest of the book is two blocks, one either side. Each live leaf has one number, its angle at the spine (0 lying right, π lying left), driven by a damped spring toward the side it belongs on: gentle far away, heavily damped over the last 54°, so it lands without bouncing. When several leaves are in the air they move at a steady pace instead, and a leaf never passes the one above it.
- **An analytic shape.** Each frame a leaf's shape across the page is a curve of its tangent angle, θ(u), whose sweep follows the eased angle: the page rolls out of the gutter while its outer part stays almost flat. The curve is integrated into 33 points at equal arclength along an offset of its centre line, so every leaf keeps its length and neighbours nest instead of crossing. The blocks and the boards under them come from the same curve.
- **The drag.** A press takes the top leaf of that side (or the one in the air heading that way); dragging maps the pointer's travel to an angle (73% of the view's width is half a turn), followed at 60% per frame and smoothed again for drawing. Let go: any move of 5 px or more toward the turn commits it, anything else falls back, and the leaf starts from rest either way. A press while leaves are flying brakes them.
- **The curl.** While a page is held, hovered or flying, the vertex shader rolls it about a line near the fore-edge, lifting only away from the stack, tilted with where you hold it.
- **Every rule is per 60 Hz frame**, applied through `60·dt`, with slow frames split into 60 Hz steps, so the feel holds at any refresh rate.
- **Rendering on the GPU.** Each chain goes up as a uniform; the vertex shader draws a cubic Hermite through it and adds the curl. Two lights and a pointer-following spot, with soft shadow maps; the paper's own shading writes its lit colour straight out (no tone mapping), while the page edges and the shadow on the wall go through a filmic curve.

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

The physics lives in its own crate with no GPU dependency. Every host runs the same numbers, and the feel is unit-tested without a GPU: a turn's timing at any frame rate, landing without a bounce, leaves never passing each other, the release rule, the drag mapping, curves keeping their length, a pure pose.

| Build | wasm (gzip) | JS glue (gzip) |
| --- | --- | --- |
| WebGPU | 94 KB | 13 KB |
| WebGL 2 fallback | 706 KB | 12 KB |

The WebGL build carries naga's WGSL-to-GLSL translator and only loads where WebGPU isn't available. `build-web.sh` fails if the WebGPU build's wasm grows past 100 KB gzipped (about 10 KB of it is the shader's source).

## Next

- Opening and closing the book (the boards' swing and the pages' reveal), and turning many leaves at once.
- The closed book: turning it in the hand, the boards flapping with its spin; a shelf of books.
- Page content as textures (images, live DOM), with real text kept in the DOM for search and screen readers.
- `@books3d/element` and `@books3d/react`.
- Native hosts: a C interface, a Swift package and an Android library, as in card3d.
- Lazy chunks with wasm-split and fingerprinted file names, once the engine has optional parts.

## Checks

```sh
pnpm check        # format, lint, typecheck, knip, tests
pnpm check:rust   # rustfmt, taplo, typos, cargo shear, cargo deny, tests, clippy (workspace and both wasm builds)
```
