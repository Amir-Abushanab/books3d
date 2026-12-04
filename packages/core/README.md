# @books3d/core

3D books whose pages turn like paper: a Rust engine on wgpu (WebGPU, with a WebGL 2 fallback) and its page side. Press a page and drag it: it lifts out of the gutter, rolls toward your hand and follows it over the spine.

```sh
pnpm add @books3d/core
```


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

The engine's two builds ship in `wasm/` and are loaded by literal path, so your bundler emits the `.wasm` files as assets. Only the build the browser can run is fetched.

MIT licensed. The Rust crates compiled into the engine are listed in `THIRD_PARTY_NOTICES.md`.
