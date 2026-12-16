---
name: books3d
description: >
  Put a 3D book whose pages turn like paper, or a shelf of such books, on a web page with
  @books3d/core (createBook, createShelf, paginate, paginateAsync): a Rust engine drawn with WebGPU,
  or WebGL 2 where WebGPU is missing. Load this when a user wants a page-turning book, a flipbook, a
  book cover that opens, a bookshelf to pick from, HTML split into book pages, or wants to reproduce
  a book set up in Book Studio; and when changing a book's binding, cover art, paper, right-to-left
  or top-bound reading, or fixing how its wasm files are served.
metadata:
  type: core
  library: "@books3d/core"
  library_version: "0.5.0"
sources:
  - "Amir-Abushanab/books3d:README.md"
  - "Amir-Abushanab/books3d:PERFORMANCE.md"
  - "Amir-Abushanab/books3d:packages/core/README.md"
  - "Amir-Abushanab/books3d:packages/core/src/book.ts"
  - "Amir-Abushanab/books3d:packages/core/src/shelf.ts"
  - "Amir-Abushanab/books3d:packages/core/src/model.ts"
  - "Amir-Abushanab/books3d:packages/core/src/content.ts"
  - "Amir-Abushanab/books3d:packages/core/src/paginate.ts"
  - "Amir-Abushanab/books3d:packages/core/src/covers.ts"
  - "Amir-Abushanab/books3d:packages/core/src/mount.ts"
---

# @books3d/core: 3D books whose pages turn like paper

One package, two entry functions. `createBook(canvas, options)` puts a book on a canvas and
`createShelf(canvas, options)` a shelf of books. The reader presses a page and drags it over, clicks
a closed book to open it, or picks a book off the shelf. Pages are the app's own HTML. There are no
framework adapters: it is plain DOM, called from any framework's mount hook.

## When to use

- A book the reader opens and turns: a story, a portfolio, a catalogue, a manual.
- A closed book as a cover to show or as a link (`openable: false`).
- A shelf to pick a book from: a row, piles, a crate, a spiral bookcase or a gallery.
- Reproducing a book set up in Book Studio (its "Copy code" and "Copy for your agent" buttons give the
  `createBook` call for the book on screen).

It is not a text layout engine for the page itself: pages are drawn as images on a canvas (a hidden
DOM copy serves screen readers, selection and find-in-page).

## Install

```sh
pnpm add @books3d/core   # or npm install, yarn add, bun add
```

ESM only, no dependencies, no peer dependencies. Types are included.

## The smallest mount

```html
<canvas id="book" style="display: block; width: 100%; height: 70vh"></canvas>
```

```ts
import { createBook } from "@books3d/core";

const canvas = document.querySelector<HTMLCanvasElement>("#book")!;
const book = await createBook(canvas, { title: "Walden", author: "Henry David Thoreau" });
book.next();
```

- The canvas needs a CSS size. The book renders at that box's device pixels (up to `maxDpr`) and
  follows it when it resizes.
- The canvas is transparent: the page behind it is the background.
- Without `pages` the book shows placeholder pages.
- `createBook` and `createShelf` are async and need the browser. Importing the package on a server is
  safe; calling them is not. Call them from the client (an effect, `onMount`, a client component).

In a component, keep the promise's result and destroy it on unmount:

```ts
import { createBook, type Book, type BookOptions } from "@books3d/core";

export function mountBook(canvas: HTMLCanvasElement, options: BookOptions): () => void {
  let book: Book | undefined;
  let gone = false;
  createBook(canvas, options).then(
    (b) => (gone ? b.destroy() : (book = b)),
    (e: unknown) => console.error(e), // no WebGPU and no WebGL 2, or the wasm didn't download
  );
  return () => {
    gone = true;
    book?.destroy();
  };
}
```

## The model: design, params, content

`BookOptions` has three parts.

- **`design`** (`Partial<Design>`): how the book looks and is made. Defaults in `DEFAULT_DESIGN`.
- **`params`** (`Partial<Params>`): the feel, the engine's tuning values. Defaults in
  `DEFAULT_PARAMS`, names in `PARAM_KEYS`, sensible ranges in `PARAM_RANGES`. Leave them alone
  unless reproducing a tuned book.
- **content** (`BookContent`), flat on the options: `title`, `author`, `pages`, `reverse`,
  `pageStyle`, `pageSize`, `fonts`, `lang`, `dir`, `coverArt`.

Every design option and param with its default: [references/options.md](references/options.md).

```ts
import { createBook } from "@books3d/core";

declare const canvas: HTMLCanvasElement;

const book = await createBook(canvas, {
  title: "Built to Last",
  author: "A. N. Author",
  design: { binding: "paperback", cover: "#6b2d2a", paper: "#f6f1e4", open: false, dark: true },
  params: { damping: 0.3 },
  onPage: (page) => console.log("open at", page),
  onOpen: (open) => console.log(open ? "opening" : "closing"),
});
book.setDesign({ edges: "gilt", ribbon: "#8a1c1c" });
book.setParams({ stiffness: 1.2 });
book.setContent({ title: "Second Edition" });
```

Other `BookOptions`:

| Option     | Default  | What it is                                                                              |
| ---------- | -------- | --------------------------------------------------------------------------------------- |
| `backend`  | `"auto"` | `"auto"`, `"webgpu"` or `"webgl"`. Auto takes WebGPU when the browser has an adapter.   |
| `maxDpr`   | `"auto"` | The largest device-pixel ratio. Auto: 2, or up to 3 for a canvas under 1.3M device px. |
| `readMode` | `"auto"` | One page at a time on a phone. Auto: a coarse pointer under 700 px wide.                |
| `sound`    | `false`  | Paper and board sounds (Web Audio). They start at the first press or key after turn-on. |
| `openable` | `true`   | `false` keeps the book shut and never downloads the code that draws pages.              |
| `links`    | `true`   | Links in the pages' HTML take a press (and Tab, via the text beside the canvas). `#id` links turn to that page. |

### Design, the options used most

Colours are six-digit hex strings (`"#2b3352"`). Anything else (three-digit hex, a colour name,
`rgb()`) reads as black.

| Option                                         | What it is                                                                                                                                |
| ---------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `leaves`                                       | Leaves in the book, the first and last the endpapers. At most 1600; a zine at most 32. Leave it out when giving `pages`.                  |
| `page`                                         | Where it first opens, counted as leaves on the left.                                                                                      |
| `open`                                         | Whether it starts open (default `true`). Closed, it shows its front board and opens with a click.                                         |
| `binding`                                      | `"case"` (hardcover, the default), `"paperback"`, `"spiral"`, `"board"`, `"stab"` (thread-bound), `"accordion"`, `"scroll"`, `"zine"`.    |
| `bound`                                        | `"side"` or `"top"` (a notepad, a wall calendar: pages flip upward).                                                                      |
| `thickness`, `aspect`                          | The book's thickness (3.374 is the reference book) and the page's width over its height (`DEFAULT_ASPECT`, about 0.656; 1 is square).     |
| `dark`                                         | The dark theme's lights. The page behind the canvas must be dark too: this does not paint a background.                                   |
| `cover`, `accent`                              | The board cloth and the foil stamped on it.                                                                                               |
| `paper`, `ink`, `endpaper`                     | The paper, the text and the endpapers' stock.                                                                                             |
| `stock`, `showThrough`                         | `"paper"` or `"vellum"`; and 0 to 1 for thin paper whose other side shows through.                                                        |
| `edges`, `edgeColor`                           | `"plain"`, `"gilt"`, `"sprayed"` or `"deckled"`, and the gilt's or spray's colour.                                                        |
| `covers`, `yapp`, `jacket`, `spine`, `corners` | A spiral's covers (`"paper"`, `"board"`) or a hardcover's `"limp"` leather; a dust jacket; a `"round"` or `"flat"` spine; `"round"` corners. |
| `ribbon`, `ribbonPages`, `headbands`           | Up to three ribbon colours and the page each marks; a headband colour.                                                                    |
| `thumbIndex`, `thumbPages`                     | `true` (the alphabet, `THUMB_LETTERS`) or up to 26 labels of up to four letters or digits; each section's first page.                    |
| `clasps`, `bosses`, `metal`                    | 0, 1 or 2 clasps, corner bosses, and their metal's colour.                                                                                |

A binding other than the hardcover downloads its drawing code only when a book uses it.

### Pages and counting

`pages` is an array, two to a leaf, from page 1 (the front of the first leaf after the front
endpaper). An entry is an HTML string, `{ html }`, `{ text }` for plain text, or `null` for a blank
page. With `pages` and no `design.leaves`, the book takes as many leaves as they need (`leavesFor()`).

`book.page`, `design.page`, `goTo(page)` and `onPage(page)` all count **leaves on the left**, not
page numbers. Open with `n` leaves on the left, the spread shows pages `2n - 2` and `2n - 1`. To show
content page `p`, call `book.goTo(Math.floor(p / 2) + 1)`.

Page HTML is trusted. It is drawn into the page images and put in the DOM as given, with no
sanitising. Sanitise anything a user wrote before passing it in.

## Pages from HTML: `paginate()` and `paginateAsync()`

```ts
import { createBook, paginateAsync } from "@books3d/core";

declare const canvas: HTMLCanvasElement;
declare const chapterHtml: string;

const style = "h2 { break-before: right; }";
const book = await createBook(canvas, {
  title: "Built to Last",
  author: "A. N. Author",
  pages: await paginateAsync(chapterHtml, { style }),
  pageStyle: style,
});
```

- `paginateAsync(html, options)` waits for `document.fonts.ready`, fetches every `<img>` and measures
  it, then splits the text into pages. Prefer it.
- `paginate(html, options)` is synchronous and measures at once: call it after the fonts load, and
  give every `<img>` a `width` and `height`.
- `PaginateOptions` are `pageSize`, `style`, `lang`, `dir` and `aspect`. Pass the book's own values
  (`pageSize`, `pageStyle`, `lang`, `dir`, `design.aspect`), or the pages will not fit as measured.
- It keeps a heading off the foot of a page and honours `break-before: page`, `right`, `left`,
  `recto` and `verso`. A block split across pages continues with `class="b3-cont"`.
- It runs on the main thread, about 0.8 ms a page. Paginate a very long book by chapter, or once
  ahead of time.

Each page is laid out as a printed page: a serif, margins, a running head and a folio. `pageStyle`
restyles `.b3-page`, `.b3-body`, `.b3-head`, `.b3-folio` and the content's own selectors.

Pages are drawn as images, which cannot reach the document's web fonts or images. System fonts need
nothing. Give web fonts as `fonts: [{ family, url }]` (`weight` and `style` optional). Font and
`<img>` URLs must be same-origin or served with CORS; an image that fails to load is left out.

Anything a page paints with `var(--gold)` is laid as burnished gold. Do not set `--gold` yourself.

`commentaryPage({ main, inner, outer }, options)` returns one page's HTML with a main text and two
commentaries beside it. It measures text, so call it in the browser once the fonts are in.

## Directions and bindings

- **Right to left**: `dir: "rtl"` (content, not design). The book is bound on the right, turns from
  left to right, and ArrowLeft turns forward. Pass `paginateAsync()` the same `dir`.
- **Top-bound**: `design.bound: "top"`. Pages flip upward; ArrowUp or ArrowRight turns forward.
  `aspect` stays the page as the reader holds it.
- **Spiral**: `book.fold()` folds the left-hand side round behind it, `fold(false)` brings it back.
- **Accordion**: `book.unfold()` pulls the strip out flat, `turnOver()` shows its other face
  (`reverse`, where `reverse[i]` is the back of page `i + 1`), `unfold(false)` folds it back in.
  `book.unfolded` says whether it is out.
- **Scroll**: rolled along by the same drag, keys, `next()` and `goTo()`, two pages to a leaf.
- **Board book**: give it few leaves and a good thickness (for example 10 leaves at 4.2).
- **Zine**: `binding: "zine"` or `zine: true`; at most 32 leaves.

## Covers

Without `coverArt`, a book is its `cover` colour with `title` and `author` stamped in foil. For a
picture on the front:

```ts
import { createBook } from "@books3d/core";

declare const canvas: HTMLCanvasElement;

await createBook(canvas, {
  title: "Summer",
  coverArt: {
    art: { front: { source: "/covers/summer.jpg", fit: "cover" }, spine: "/covers/spine.jpg" },
    material: { grain: "board" },
  },
});
```

- `art`, `foil`, `gloss` and `emboss` each take an image of the whole atlas or of its parts: `front`,
  `spine`, `back`, `swatch`, `case`, and with a jacket `frontFlap` and `backFlap`.
- A source is a URL, an `<img>`, a canvas, an `ImageBitmap`, a `Blob` or a `<video>`; or placed, as
  `{ source, fit, x, y }` with `fit` one of `"fill"`, `"cover"`, `"contain"`.
- `draw(g, pass, layout)` draws a pass on a 2D context after the images. `coverLayout()`, `onSpine()`,
  `onBoard()` and `metalSwatch()` help.
- `material` (`CoverMaterial`) sets the cloth, foil and varnish; `coverMaterial(partial)` fills in the
  defaults. For printed art that must keep its own colours (a site's palette, a photo), set
  `trueColor: 1` (often with `grain: "paper"` and a low `reflectiveness`): the warm key light
  otherwise tints it.
- A video or an animated image as `art` plays on the closed book. `animate: false` holds its first
  frame.
- Image URLs must be same-origin or served with CORS.

## Shelves and scenes

```ts
import { createShelf } from "@books3d/core";

declare const canvas: HTMLCanvasElement;

const shelf = await createShelf(canvas, {
  books: [
    { title: "Moby-Dick", author: "Herman Melville", cover: "#2b3352" },
    { title: "Walden", cover: "#2f4a3a", leaves: 150 },
    { title: "Emma", cover: "#6b2d2a", thickness: 1.8 },
  ],
  selected: 1,
  scene: "row",
  onSelect: (i) => console.log("in hand:", i),
});
shelf.next();
shelf.open();
```

- Each entry of `books` (`ShelfBook`) is **flat**: a book's design fields and content fields side by
  side (`{ cover, leaves, title, pages, coverArt }`), with no `design` key.
- `scene` is `"row"` (default), `"stack"`, `"crate"`, `"spiral"` or `"babel"` (`SCENES`). An unknown
  one is the row. To change the scene, destroy the shelf and create it again.
- A shelf's books start shut. `select(i)`, `next()` and `prev()` move along it while the book in hand
  is shut; `open()` opens the book in hand, which then reads like a single book.
- `setCover(i, cover)` gives one book a new cover without redrawing the others.

## Methods and events

| `Book`                                          | What it does                                                                         |
| ----------------------------------------------- | ------------------------------------------------------------------------------------ |
| `open()`, `close()`                             | Opens the closed book, or closes it (it keeps its place).                            |
| `next()`, `prev()`, `flip(dir)`                 | Turns a page forward (1) or back (-1). Returns whether one turns.                    |
| `goTo(page)`                                    | Goes to a page (leaves on the left). Far jumps turn a bunch of leaves together.      |
| `fold(folded)`, `unfold(out)`, `turnOver()`     | A spiral's fold and an accordion's strip (above).                                    |
| `setDesign(d)`, `setParams(p)`, `setContent(c)` | Change the book in place. `setDesign` and `setParams` merge; `setContent` replaces.    |
| `setReadMode(on)`, `setSound(on)`               | Read mode and sound, on or off.                                                      |
| `snapshot(options)`                             | The next frame as a `Blob` (`width`, `type`, `quality`).                             |
| `page`, `isOpen`, `unfolded`, `canvas`, `backend` | State. `backend` is `"webgpu"` or `"webgl"`.                                       |
| `destroy()`                                     | Frees it and removes its listeners.                                                  |

A `Shelf` has `select(index)`, `next()`, `prev()`, `open()`, `close()`, `flip(dir)`, `goTo(page)`,
`fold(folded)`, `setParams(p)`, `setReadMode(on)`, `setSound(on)`, `setCover(index, cover)`,
`snapshot(options)`, `destroy()`, and reads `selected`, `count`, `scene`, `isOpen`, `page`, `canvas`
and `backend`.

| Event             | Called                                                                           |
| ----------------- | -------------------------------------------------------------------------------- |
| `onPage(page)`    | When the open page changes (leaves on the left). On a shelf, the book in hand's. |
| `onOpen(open)`    | When the book starts to open (`true`) or close.                                  |
| `onClick()`       | A click, tap or Enter on the closed book. A book only. With `openable: false`, a link. |
| `onSelect(index)` | On a shelf, when another book is picked.                                         |
| `onLink`          | A link on a page followed, with its `href`, `url`, `page` and the click as `event` (call its preventDefault to handle it). |

## Serving the wasm

The engine's two builds ship in the package's `wasm/` folder (`wasm/pkg` for WebGPU, `wasm/pkg-webgl`
for WebGL 2) and are loaded by literal path with `import()` and `new URL(..., import.meta.url)`, so a
bundler emits the `.wasm` files as assets. Vite does this with no configuration, in its dev server and
in a build (checked with the packed package). Do not copy the files by hand or mark the package
external.

- A page downloads only the build its browser runs: the main module, plus small chunks for what its
  book uses (a shelf, a scene, a closed book in the hand, read mode, a binding's drawing).
- The server must send `.wasm` as `application/wasm`.
- Every file but each build's entry (`books3d_web.js`) has a content hash in its name and can be
  cached for good.
- **WebGPU, then WebGL 2**: with `backend: "auto"`, a WebGPU build that fails to start falls back to
  WebGL 2 on a **fresh copy of the canvas**, which replaces the one passed in. Use `book.canvas` for
  the live element afterwards, not the element you passed.
- If neither starts, the promise rejects. Catch it and show something else (a cover image).
- A chunk that fails to download is tried once more after a second; then the promise rejects with an
  error named `Books3dLoadError`. That is a network failure: there is no WebGL fallback for it.

### Content Security Policy

A page with a policy needs these (checked in Chromium against a Vite build):

```
script-src 'self' 'wasm-unsafe-eval';
style-src 'self' 'unsafe-inline';
img-src 'self' data: blob:;
font-src 'self' data:;
connect-src 'self' data:;
```

- `'wasm-unsafe-eval'`: the engine compiles WebAssembly. Without it the promise rejects with a
  `CompileError`.
- `style-src 'unsafe-inline'`: the package adds `<style>` elements and style attributes for the focus
  ring, the hidden copy of the pages and the text over them.
- `img-src data:`: every page is drawn from a `data:` SVG image. Without it the pages stay blank.
  `blob:` is for a cover given as a `Blob` or `File`.
- `font-src data:`: fonts listed in `fonts` are embedded as `data:` URLs.
- `connect-src data:`: Vite inlines assets under 4 KB, the smallest wasm chunks among them, as `data:`
  URLs, and they are read with `fetch`. Either allow `data:` or set `build.assetsInlineLimit: 0`.
  Fonts and images are fetched too, so their origins belong in `connect-src`.
- A video cover given as a `Blob` plays from a `blob:` URL (`media-src`), and an animated image
  cover is decoded in a worker made from a `blob:` URL (`worker-src`). These two are read from the
  code, not tested under a policy.

## Performance limits and budgets

Measured figures, from the repository's PERFORMANCE.md and README:

- **Download** (WebGPU build, gzipped): the main module is 127 KB, all an open hardcover needs. A
  closed book adds 2.6 KB, a shelf 7.0 KB plus its scene (5 to 8 KB, and 8.4 KB of scenery), another
  binding about 13 KB. The WebGL 2 build's main module is 766 KB.
- **GPU memory**: one open book at 1280 x 800 and DPR 2 allocates about 270 MB of GPU textures; a
  21-book shelf about 240 MB at rest and 340 MB with a book open (less where the browser keeps the
  multisample targets in tile memory). Every canvas is its own engine with its own textures, so show
  many books as one shelf, not as many canvases. A lower `maxDpr` makes the render targets smaller.
- **Frames**: the book draws only while something moves. At rest it costs nothing.
- **Size**: at most 1600 leaves (3,196 pages). Cost does not grow with the leaf count: a 3,000-page
  book is created in about 50 ms with WebGPU and 380 ms with WebGL 2.
- **Moving covers**: up to 30 frames a second on the book in hand, 10 on a shelf's other spines.

## Accessibility

The package does this itself; do not undo it.

- The canvas gets `role="img"`, `tabindex="0"` and a label with the title and where the book is open
  ("Built to Last, book. Open at pages 12–13 of 240."). Give every book a `title`.
- Beside the canvas, visually hidden, is the open spread as real HTML, and a polite live region that
  announces each turn. Do not put `aria-hidden` on the canvas or its parent.
- Keyboard: Enter opens, Escape closes, the arrow keys and Page Up / Page Down turn, Home and End go
  to the ends. A focus ring shows for keyboard focus; your own outline rules win.
- At rest the spread's text lies transparent over the pages, so it can be found and copied; hold Alt
  (Option) to select it with the mouse.
- With `prefers-reduced-motion`, opening and turning land at once and moving covers hold still.
- Set `lang` when the text is not in the document's language (it drives hyphenation), and `dir` for
  right-to-left text.

## Mistakes to avoid

- A canvas with no CSS size: it renders at the default 300 x 150 box. Size it with CSS.
- Calling `createBook` on the server, or not awaiting it. It returns a promise and needs the DOM.
- Not destroying on unmount, or mounting twice on one canvas (React Strict Mode runs effects twice:
  destroy in the cleanup, as in `mountBook` above).
- Keeping the canvas element you passed instead of `book.canvas` (the WebGL fallback replaces it).
- Treating `page` as a page number. It is leaves on the left.
- Calling `setContent()` with one field. It replaces the whole content: pass `title`, `pages` and the
  rest again. `setDesign()` and `setParams()` merge into what is there.
- Destroying and recreating a book to change a colour. Use `setDesign()`.
- Setting `design.leaves` and `pages` together: pages past what the leaves hold do not show.
- Colours that are not six-digit hex.
- Passing unsanitised user HTML as pages.
- Paginating with other values than the book's (`pageSize`, `style`, `lang`, `dir`, `aspect`), or
  with `paginate()` before the fonts have loaded.
- Web fonts not listed in `fonts`, or fonts and images from another origin without CORS.
- `design.dark` with a light page behind the canvas, or the other way round.
- Nesting a shelf book's design under `design`. On a shelf the fields are flat.
- Recreating a shelf to change one cover (`setCover`), or expecting `scene` to change in place.
- Expecting sound before a user gesture.
