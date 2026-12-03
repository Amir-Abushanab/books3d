# 📖 books3d

3D books whose pages turn like paper. Grab a page by its edge and it bends, lifts and follows your hand. Flick it and it carries over, floats down on the air and settles on the stack. Let go halfway and it falls back.

## Run it

You need Node 20.19+, [pnpm](https://pnpm.io), Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.130 and `wasm-opt` (binaryen).

```sh
pnpm install
pnpm build:wasm   # both engine builds into packages/core/wasm/
pnpm dev          # Book Studio on http://localhost:5190
```

Book Studio shows one book with a panel for the paper's feel (stiffness, air, the binding's pull, the step rate) and its look. Your settings are kept in the browser, and **Copy as JSON** gives them to you for code.

To draw a still without a browser (Metal, Vulkan or DX12):

```sh
cargo run -p books3d-engine --example still -- out.png [seconds into a turn] [drag]
```

## Use it

```ts
import { createBook } from "@books3d/core";

const book = await createBook(canvas, {
  design: { leaves: 12, cover: "#3e4f7c" },
  params: { bend: 0.0002 },
  onPage: (page) => console.log("open at", page),
});
book.next();
```

The book takes WebGPU when the browser has a usable adapter, and otherwise falls back to WebGL 2. It draws only while something moves. It turns pages by drag, flick, arrow keys or `next()` / `prev()`. With reduced motion turned on, a turn lands at once instead of swinging over.

## How it works

How the pages move:

- **Each leaf is a chain of 33 points** across its width, simulated in the book's cross-section with XPBD constraints:
  - fixed length between points, so the paper never stretches;
  - a curvature constraint, so it resists bending in proportion to how bent it is;
  - a binding at the spine that leans each leaf toward its side.
- **Fixed physics clock.** It runs at 120 Hz with substeps, counted from a fixed origin. The same turn produces the same steps at 30, 60, 120 or 144 fps, and the renderer blends between the last two steps.
- **The hand.** It holds a page near its edge, wherever you press. The engine follows a least-squares line through the last 80 ms of pointer samples, using every sample the browser batched (`getCoalescedEvents`). That gives a steady hold and a release speed that matches the flick.
- **Air drag** works against the page's face more than its edge, which is why a released page floats down rather than dropping.
- **Stacks.** Leaves rest on the stack under them, so they pile up instead of passing through each other. The page block shifts from the right stack to the left continuously as you read.
- **Covers.** They are hard boards: rigid beyond a hinge that swings round the spine's edge.
- **Rendering on the GPU.** Each chain goes up as a uniform. The vertex shader draws a smooth cubic Hermite curve through the points and takes the normals from the curve, so the paper stays smooth at any mesh size. A lifted page throws a soft contact shadow and lets a little light through.

## Layout

```
crates/books3d-sim/      the page physics: no GPU, no platform code (cargo test runs it)
crates/books3d-engine/   the renderer and stage on wgpu: camera, picking, the hand, leaves, block
crates/books3d-web/      wasm-bindgen bindings; build-web.sh builds WebGPU and WebGL 2 packages
packages/core/           @books3d/core: createBook, the page side (input, frame loop, fallback)
apps/studio/             Book Studio (Vite + Tweakpane)
```

The workspace has the same shape as card3d. The engine is Rust on wgpu, which compiles to:
- WebGPU in browsers;
- a WebGL 2 build of the same code for browsers without WebGPU;
- Metal, Vulkan or DX12 for native apps.

The physics lives in its own crate with no GPU dependency. Every host runs the same numbers, and the feel is unit-tested without a GPU: the same turn at any frame rate, flicks carry over, slow releases fall back, a fast flick doesn't crease the page.

| Build | wasm (gzip) | JS glue (gzip) |
| --- | --- | --- |
| WebGPU | 61 KB | 12 KB |
| WebGL 2 fallback | 695 KB | 12 KB |

The WebGL build carries naga's WGSL-to-GLSL translator and only loads where WebGPU isn't available. `build-web.sh` fails if the WebGPU build's wasm grows past 80 KB gzipped.

## Next

- A cone-plus-cylinder corner peel (Hong et al. 2006), so a page grabbed at its corner leads with it.
- Page content as textures (images, live DOM), with real text kept in the DOM for search and screen readers.
- A shelf: many books, picked off and opened.
- `@books3d/element` and `@books3d/react`.
- Native hosts: a C interface, a Swift package and an Android library, as in card3d.
- Lazy chunks with wasm-split and fingerprinted file names, once the engine has optional parts.

## Checks

```sh
pnpm check        # format, lint, typecheck, knip, tests
pnpm check:rust   # rustfmt, taplo, typos, cargo shear, cargo deny, tests, clippy (workspace and both wasm builds)
```
