# @books3d/core

3D books on a canvas whose pages turn like paper. A Rust engine on wgpu draws them with WebGPU, or WebGL 2 where WebGPU isn't available. Press a page and drag it: it lifts out of the gutter, rolls toward your hand and follows it over the spine.

## Install

```sh
pnpm add @books3d/core
```

The engine's two builds ship in `wasm/` and are loaded by literal path, so your bundler emits the `.wasm` files as assets. A page fetches only the build the browser can run, plus the small chunks its book uses.

## A book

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

## A shelf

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

## Pages from HTML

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

`paginate()` is the synchronous version. It measures at once, so call it after the fonts load and give every `<img>` a `width` and `height`.

## More

- Every option, the content API, covers, interaction, accessibility and browser support: the [repository's README](https://github.com/Amir-Abushanab/books3d#readme).
- How the engine works: [ARCHITECTURE.md](https://github.com/Amir-Abushanab/books3d/blob/main/ARCHITECTURE.md).
- What it costs: [PERFORMANCE.md](https://github.com/Amir-Abushanab/books3d/blob/main/PERFORMANCE.md).

## Licence

MIT. The Rust crates compiled into the engine are listed with their licences in `THIRD_PARTY_NOTICES.md`.
