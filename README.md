# 📖 books3d

3D books in the browser whose pages turn like paper. A Rust engine on wgpu draws them with WebGPU, or with WebGL 2 where WebGPU isn't available. `@books3d/core` puts a book, or a shelf of books, on a canvas.

Press a page and drag it: it lifts out of the gutter, rolls toward your hand and follows it over the spine. A closed book turns over in your hand and opens with a click. Jumps turn a bunch of leaves together. On a shelf you drag along the spines and the book you pick turns face-out. Bindings include hardcover, paperback, spiral, board book, thread-bound, accordion, scroll and zine. Books can read right to left or be bound at the top. Pages are your HTML, split into pages by `paginate()`.

How the engine works: [ARCHITECTURE.md](ARCHITECTURE.md). What it costs: [PERFORMANCE.md](PERFORMANCE.md).

## Contents

- [Install](#install)
- [Quick start](#quick-start)
- [Options](#options)
- [Content](#content)
- [Covers](#covers)
- [Interaction and accessibility](#interaction-and-accessibility)
- [Browser support](#browser-support)
- [Sizes](#sizes)
- [Book Studio](#book-studio)
- [Building from source](#building-from-source)
- [Licence and third-party notices](#licence-and-third-party-notices)

## Install

```sh
pnpm add @books3d/core
```

The engine's two builds ship in the package's `wasm/` folder. They are loaded by literal path, so your bundler emits the `.wasm` files as assets. A page fetches only the build the browser can run: its main module, which is all an open book needs, plus small chunks for the parts a book uses (a shelf, a closed book turned in the hand, read mode, a binding's or a detail's drawing). Every file except each build's entry has a content hash in its name, so they can be cached for good.

A part that fails to download is tried once more. After that, `createBook` or `createShelf` rejects with an error named `Books3dLoadError`. That is a network failure, and the page does not fall back to WebGL for it.

## Quick start

### A book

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

The canvas is transparent, so the page behind it is the background. The book draws only while something moves.

A closed book (`design.open: false`) opens with a click, Enter or `open()`, and closes with Escape or `close()`, keeping its place. `design.page` is where it first opens. It turns pages by drag, click, arrow keys or `next()` / `prev()`, and jumps with `goTo(page)`, Home and End.

A book that never opens (a cover to show, or a link) takes `openable: false`. It still leans after the pointer and turns over when dragged, but stays shut and never downloads the code that draws pages.

```ts
await createBook(canvas, { title: "Walden", author: "Henry David Thoreau", openable: false, onClick: () => location.assign("/writing") });
```

| `Book` member | What it does |
| --- | --- |
| `open()`, `close()` | Opens the closed book (the front board swings over, then the pages follow), or closes it. |
| `flip(dir)`, `next()`, `prev()` | Turns a page forward (1) or back (−1). Returns whether one turns. |
| `goTo(page)` | Goes to a page (leaves on the left). More than three leaves away, they turn over together. |
| `fold(folded = true)` | Folds a spiral book's left-hand side round behind it, or back. |
| `unfold(out = true)`, `turnOver()`, `unfolded` | Pulls an accordion's strip out flat, turns it over to its other face, and says whether it is out. |
| `setDesign(d)`, `setParams(p)`, `setContent(c)` | Change the design, the feel or the content. With `pages`, the book takes as many leaves as they need. |
| `setReadMode(on)`, `setSound(on)` | Read mode and sound on or off. |
| `snapshot(options)` | The next frame as an image ([Snapshots](#snapshots)). |
| `page`, `isOpen`, `canvas`, `backend` | Leaves on the left, whether it is open (or opening), its canvas, and the build it runs (`"webgpu"` or `"webgl"`). |
| `destroy()` | Frees it. |

### A shelf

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

The books stand spine-out in a row that follows the mouse or finger as you drag it. A sideways wheel or trackpad gesture, a swipe, the arrow keys and `next()` / `prev()` step along it. A click on a spine or `select(i)` takes that book, and a click on the face-out book opens it. Once open it reads like a single book (`open()`, `goTo()`, `flip()`, `fold()`).

Each entry in `books` takes a book's design and content fields (`{ cover: "#2b3352", title: "Moby-Dick", author: "Herman Melville", coverArt }`).

`scene` lays the same books out another way. Every scene steps, picks and opens as the row does: the book in hand is carried to the row's own place as it comes out, so opening, reading and closing are the same.

| `scene` | What it is |
| --- | --- |
| `"row"` (default) | Spine-out in one row, the book in hand turned face-out in its place. |
| `"stack"` | Lying in piles on a board, spines to you, each resting on the one under it and the first of each pile on top. The track runs down each pile and on to the next. The book in hand is drawn straight out of its pile toward you; the books that were on it come down onto the one under it, and it is turned up and stood on the board before its pile, leaning back on it, its cover to you. Going back, the pile opens for it first. A view too narrow for the piles shows one at a time; opening, they swing down out of view. Steps with the up and down keys and an upright drag or wheel too. |
| `"crate"` | Face-forward in a long wooden crate seen from a three-quarter angle (up the screen on a phone), flipped through as records are: the books behind the one in hand lean back face to face, those flipped past lean forward the same way, and the one in hand stands upright in the gap between them, turned a little to the viewer. A step tips it forward onto the front pack and stands the next one up. A drag down flicks forward; press the book in hand and pull it up to take it out and open it, the crate swinging down out of view under it. |
| `"spiral"` | On a stair winding up round a newel, a book standing on every tread, spine out; the stair rises a turn what its tallest book needs. The bookcase turns, and sinks as it turns, to bring the book in hand round to the front, where it slides out of its place and then turns its cover to you, in the air before the case. Where the case runs on out of the view it fades into the page. Opening, the case swings out of view to the side. |
| `"babel"` | On the eye-level shelf of a hexagonal gallery of the Library of Babel, seen from out over its air shaft: five shelves of books much alike on each wall, the walk before them and its low railing at the shaft's edge, the same gallery under it and over it through the shaft, fading into a cool haze. Each wall has its hanging lamp, and the room is lit by those, warm, not by the books' lights. The camera comes in to the row's own view as the book opens. |

To change the scene, destroy the shelf and create it again.

| `Shelf` member | What it does |
| --- | --- |
| `select(i)` | Picks a book while the one in hand is shut. Returns whether the selection changed. |
| `next()`, `prev()` | Queue a step along the row (three at most, one per 150 ms). Return whether the step was taken in. |
| `open()`, `close()`, `flip(dir)`, `goTo(page)`, `fold(folded)` | As on a book, for the book in hand. |
| `setCover(i, cover)` | Gives one book a new cover without redrawing the others. |
| `setParams(p)`, `setReadMode(on)`, `setSound(on)`, `snapshot(options)`, `destroy()` | As on a book. |
| `selected`, `count`, `isOpen`, `page`, `canvas`, `backend` | The book in hand, how many there are, and the book in hand's state. |
| `scene` | How the books are laid out. |

### Pages from HTML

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

More in [Content](#content).

## Options

### `createBook` and `createShelf`

| Option | Type | Default | What it is |
| --- | --- | --- | --- |
| `design` | `Partial<Design>` | `DEFAULT_DESIGN` | How the book looks and is made ([below](#design)). A book only; a shelf's books carry their own. |
| `params` | `Partial<Params>` | `DEFAULT_PARAMS` | The feel: the engine's tuning values. `PARAM_KEYS` lists them and `PARAM_RANGES` gives each a sensible range. |
| `backend` | `"auto"`, `"webgpu"`, `"webgl"` | `"auto"` | Which build to run. `"auto"` takes WebGPU when the browser has a usable adapter. |
| `maxDpr` | number | 2 | The largest device-pixel ratio it renders at. |
| `readMode` | `boolean`, `"auto"` | `"auto"` | One page at a time on phones ([Read mode](#read-mode)). `"auto"` turns it on for a coarse pointer under 700 px wide. |
| `sound` | boolean | `false` | Paper and board sounds ([Sound](#sound)). |
| `openable` | boolean | `true` | `false` keeps the book shut. A book only. |
| `onPage`, `onOpen`, `onClick`, `onSelect` | functions | | [Events](#events). |
| `books` | `ShelfBook[]` | | A shelf's books, left to right. A shelf only. |
| `selected` | number | 0 | The shelf's book in hand at the start. |
| `scene` | `"row"`, `"stack"`, `"crate"`, `"spiral"`, `"babel"` | `"row"` | How a shelf lays its books out ([A shelf](#a-shelf)). An unknown one is the row. |

A book's options also take the [content fields](#content).

### Design

`design` (`Design`, defaults in `DEFAULT_DESIGN`) is how the book looks and is made. Colours are CSS hex colours.

#### Shape and size

| Option | Type | Default | What it is |
| --- | --- | --- | --- |
| `leaves` | number | 120 | Leaves in the book, the first and last the endpapers. At most 1600 (3,196 pages); a zine at most 32. Given `pages` and no `leaves`, the book takes as many as the pages need (`leavesFor()`). Large books: [PERFORMANCE.md](PERFORMANCE.md#very-large-books). |
| `page` | number | 1 | The page it opens at, counted as leaves on the left. More than three leaves in, the leaves before it riffle over as it opens. |
| `open` | boolean | `true` | Whether it starts open. Closed, it shows its front board. |
| `thickness` | number | 3.374 | The book's thickness in the reference book's units. |
| `aspect` | number | `DEFAULT_ASPECT` (about 0.656) | The page's width over its height. 1 is square, 1.4 landscape, 0.48 tall and narrow. |
| `dark` | boolean | `false` | The dark theme's lights. The page behind the canvas should be dark too. |

A page of another `aspect` keeps its area. On a shelf a landscape book stands shorter and wider than its neighbours. On its own, a book is fitted to the view. Lay out its pages at the same `aspect` (`paginate()`), and draw its boards in their own proportions (`CoverLayout.boardAspect`).

#### Binding

| Option | Type | Default | What it is |
| --- | --- | --- | --- |
| `binding` | `Binding` | `"case"` | How it is bound. See below. |
| `zine` | boolean | `false` | The same as `binding: "zine"`. |
| `bound` | `"side"`, `"top"` | `"side"` | `"top"` binds it along its top edge, as a notepad or wall calendar ([Top-bound books](#top-bound-books)). |

| `binding` | What it is |
| --- | --- |
| `"case"` | A hardcover: boards hinged at the spine, endpapers inside. |
| `"paperback"` | A soft cover glued flush to the block. Its first and last leaves are the cover, printed with the cover art, foil, varnish and emboss, and turning as stiffer leaves. |
| `"spiral"` | Wire-bound. The leaves turn flat round a coil, with no gutter curve. |
| `"board"` | A board book: a few leaves of thick card between hardcover boards, turning flat, corners rounded. Give it few leaves and a good thickness (Book Studio uses 10 leaves at 4.2). |
| `"stab"` | Thread-bound, as Chinese, Japanese and Korean books are. |
| `"accordion"` | A screenfold: one long strip folded back and forth between two boards. |
| `"scroll"` | One long sheet rolled on two wooden rollers. |
| `"zine"` | A stapled booklet: at most 32 leaves, paper covers, stiffer paper. Tapping a cover closes it. |

Bindings other than the hardcover download their drawing code only when a book uses them.

**Spiral.** Its covers are its first and last leaves (`covers: "paper"`) or card over them (`covers: "board"`). Open, its left-hand side folds all the way round behind it, as a notebook is held: call `book.fold()` (`fold(false)` brings it back), or drag a left-hand page on to the left past an eighth of the view. A press on the left-hand side unfolds it.

**Thread-bound.** No boards and no glued spine. The block is sewn through four holes near the spine edge in the `headbands` colour, or silk white. Its first and last leaves are soft paper covers showing the cover art. Each leaf is a sheet folded at the fore-edge. Give it thin, floppy pages (`params.flop`, `params.curlRad`).

**Accordion.** Each leaf is two panels of the strip, and a turn unfolds the strip at the spine edge. Turning reads one face. To see both:

- `book.unfold()`, or turning on past the last page, pulls the strip out flat between its boards. A shut book opens first.
- Out, drag it (or use the arrow keys, Page Up and Page Down, Home and End) to move along it, and zoom with the wheel, a pinch or + and −.
- `turnOver()`, a click or Enter turns it over to its reverse, `content.reverse`.
- `unfold(false)` or Escape folds it back in.

**Scroll.** The sheet is rolled along: the two pages a spread would show lie flat between rollers in the `cover` colour. A drag, a key, `next()` or `goTo()` rolls it as it would turn a leaf (two pages to a leaf). Shut, the rollers lie together.

#### Covers and case

| Option | Type | Default | What it is |
| --- | --- | --- | --- |
| `cover` | colour | `"#2b3352"` | The board cloth. |
| `accent` | colour | `"#b89450"` | The foil on the boards (and a zine's cover print). |
| `covers` | `"paper"`, `"board"`, `"limp"` | `"paper"` | A spiral book's covers: its first and last leaves, or card over them. On a hardcover, `"limp"` is soft leather in place of boards, as pocket Bibles and diaries have. |
| `yapp` | boolean | `false` | Limp covers that overhang the block and fold round its fore-edge, head and foot, closed at the corners (rounded ones too). |
| `jacket` | boolean | `false` | A dust jacket over a hardcover. The cover art goes on the jacket, whose atlas gains flaps (`CoverLayout.frontFlap`, `backFlap`). The case under it is the plain `cover` cloth. |
| `spine` | `"round"`, `"flat"` | `"round"` | The spine's back. |

#### Paper

| Option | Type | Default | What it is |
| --- | --- | --- | --- |
| `paper` | colour | `"#ffffff"` | The paper's colour. |
| `ink` | colour | `"#2a2824"` | The text's colour. |
| `endpaper` | colour | `"#ffffff"` | The endpapers' stock, printed all over with a small mark in a little of the ink. |
| `stock` | `"paper"`, `"vellum"` | `"paper"` | `"vellum"` is prepared skin, as medieval manuscripts use: stiffer, warm where light comes through, a little translucent, and cockled: the top leaf of each stack and the leaves in the air rise in slow waves of their own that catch a raking light. Book Studio's Vellum leaves feel matches it. |
| `showThrough` | number, 0 to 1 | 0 | Thin paper, as a Bible's India paper is: each page's other side shows faintly through, mirrored. |

#### Edges and details

| Option | Type | Default | What it is |
| --- | --- | --- | --- |
| `edges` | `"plain"`, `"gilt"`, `"sprayed"`, `"deckled"` | `"plain"` | The page edges' finish. Gilt and sprayed use `edgeColor`. Deckled is rough-cut. |
| `edgeColor` | colour | `"#c9a24a"` | The gilt's or the spray's colour. |
| `ribbon` | colour, array of up to three, or `null` | `null` | Ribbon bookmarks. Each runs down the gutter of the page it marks, its tail hanging from the foot. |
| `ribbonPages` | `(number \| null)[]` | `[]` | The page each ribbon marks, counted as `page` is. `null` (the default) marks the page the book is open at. |
| `headbands` | colour or `null` | `null` | A bead of thread at the head and foot of the spine. On a thread-bound book, its thread's colour. |
| `thumbIndex` | `true` or up to 26 labels | `false` | Half-moon notches down the fore-edge, as a dictionary has. `true` gives the alphabet grouped as a dictionary's (`THUMB_LETTERS`). Labels are up to four letters or digits. |
| `thumbPages` | `number[]` | `[]` | Each thumb-index section's first page. Sections without one spread evenly. |
| `corners` | `"square"`, `"round"` | `"square"` | Rounded fore-edge corners on the leaves, the blocks and the boards. |

#### Hardware

| Option | Type | Default | What it is |
| --- | --- | --- | --- |
| `clasps` | 0, 1 or 2 | 0 | Metal clasps over a hardcover's fore-edge. They swing open before the boards move and shut after them. |
| `bosses` | boolean | `false` | Metal corner pieces and a domed boss on each board. |
| `metal` | colour | `"#b88a45"` | Their colour (brass). |

#### Top-bound books

`bound: "top"` draws the book a quarter turn round, binding up. Its pages flip upward over the top, and its page images, text and cover art are turned to read upright. `aspect` stays the page as the reader holds it, so 1.4 is a landscape pad. Drag a page up to turn it on and down to turn it back. ArrowUp or ArrowRight turns forward, ArrowDown or ArrowLeft back. A right-to-left book bound at the top keeps its text right to left and also flips upward.

## Content

The content fields (`BookContent`) go on `createBook`'s options, on each of a shelf's books, and on `book.setContent()`.

| Field | Type | Default | What it is |
| --- | --- | --- | --- |
| `title`, `author` | string | | Stamped on the front board and spine in foil unless the book has its own cover art. The title is the book's name for screen readers. |
| `pages` | `PageContent[]` | placeholder pages | The pages, two to a leaf, from page 1. |
| `reverse` | `PageContent[]` | | An accordion's other face: `reverse[i]` is the back of page `i + 1`. |
| `pageStyle` | string | | CSS added to every page's stylesheet. |
| `pageSize` | number | 528 | The width pages are laid out at, in CSS pixels. The height follows `aspect`. |
| `fonts` | `PageFont[]` | `[]` | Web fonts the pages use: `{ family, url, weight?, style? }`. |
| `lang` | string | the document's, else English | The text's language (a BCP 47 tag), used for hyphenation and word breaks. |
| `dir` | `"ltr"`, `"rtl"` | `"ltr"` | The reading direction ([Right to left](#right-to-left)). |
| `coverArt` | `Cover` | | The book's own cover ([Covers](#covers)). |

### Pages

Page 1 is the front of the first leaf after the front endpaper. An entry is an HTML string, `{ html }`, `{ text }` for plain text, or nothing for a blank page. The HTML is trusted: it is drawn into the page images and put in the page's DOM as given, without sanitising.

Given pages, the book takes as many leaves as they need (unless `design.leaves` says otherwise). Without `pages` the engine draws placeholder pages.

Each page is laid out like a printed page: a serif (`ui-serif`), margins with a narrower gutter, a running head (author on versos, title on rectos, none over a page that opens with a heading) and a folio at the foot. `pageStyle` can restyle `.b3-page`, `.b3-body`, `.b3-head`, `.b3-folio` and your own selectors. Lines are justified and hyphenated in the book's `lang`.

### Paginating

`paginateAsync(html, options)` splits a long text into pages. Give it the book's `pageSize`, `style` (its `pageStyle`), `lang`, `dir` and `aspect`.

- It waits for `document.fonts.ready` and fetches every `<img>`, measuring each at the size the page images draw it. An image that can't be fetched takes no room, as it is left out of the page.
- It splits the block that overflows between words. The rest carries `class="b3-cont"`, so it isn't indented again.
- It keeps a heading off the foot of a page and honours `break-before: page`, `right`, `left`, `recto` and `verso`.
- The pages come back with your HTML as written.

`paginate()` is the synchronous version. It measures at once, so call it after the fonts load and give every `<img>` a `width` and `height`.

### Fonts and images

Pages are drawn as images, which can't reach the document's web fonts or images. System fonts need nothing. Give web fonts in `fonts: [{ family, url }]`: each is fetched and embedded. `<img>` sources are fetched and embedded the same way. Both must be same-origin or served with CORS. An image that fails to load or decode is left out of the page.

### Right to left

`dir: "rtl"` makes a right-to-left book (Arabic, Hebrew, Persian, Urdu). It is bound on the right and turns from left to right. A drag to the right, ArrowLeft or a swipe toward the right turns forward. The pages' margins, running heads, folios and fore-edges are mirrored, and their text is set `dir="rtl"`. Pass `paginateAsync()` the same `dir`. With `break-before: right`, a right-to-left book's right-hand page is a verso; use `recto` or `verso` to say which you mean either way. A shelf can mix both directions.

### Commentary pages

`commentaryPage({ main, inner, outer }, options)` returns one page's HTML set as a classic Talmud page: the main text in a block at the head of the page's middle, and two commentaries in smaller type either side (`inner` toward the gutter, `outer` toward the fore-edge), each running on beneath it.

```ts
pages: [commentaryPage({ main: "<p>In the beginning…</p>", inner: "<p><b>John 1:1.</b> In the beginning was the Word…</p>", outer: "<p>…</p>" }, { page: 2 })];
```

| Option | Default | What it is |
| --- | --- | --- |
| `page` | 1 | The page it is for, which sets the gutter's side. |
| `pageSize`, `style`, `lang`, `dir`, `aspect` | the book's defaults | As for `paginate()`. Right to left mirrors the columns. |
| `share` | 0.5 | How much of the type block's width the main text takes. |
| `gap` | 10 | The space between the blocks in CSS pixels, scaled with `pageSize`. |

It measures the main text, so call it in the browser once the fonts are in. Its classes (`.b3-commentary-main`, `.b3-commentary-gloss`, `.b3-commentary-left`, `.b3-commentary-right`) have no specificity, so `pageStyle` overrides them. A commentary longer than the page runs off its foot.

### Gold

Anything a page paints with `var(--gold)` is laid as burnished gold, as in an illuminated manuscript: a fill, stroke, text or background colour, border or gradient, in the page's HTML or in `pageStyle`.

```ts
pages: [`<p><svg width="40" height="40"><rect width="40" height="40" style="fill: var(--gold)"/></svg>In principio…</p>`];
```

The gold is dark except where it catches the light as the page bends or the pointer moves. A partly transparent gold is that much gold. Pages without it cost nothing extra. Don't set `--gold` yourself.

## Covers

`coverArt` (`Cover`) gives a book its own case. It is drawn into an atlas 1.5 times as wide as it is high, laid out as the case opened flat and seen from outside, in units of its height:

| Region | Span |
| --- | --- |
| The foil swatch | `[0, 0.05)` |
| The back board (its fore-edge on the left) | `[0.05, 0.7)` |
| The spine (head up) | `[0.7, 0.85)` |
| The front board | `[0.85, 1.5)` |

Each board's region is its whole outside. The spine's region is its whole round at any thickness, so draw spine art at `layout.spineAspect` and it is squeezed into the strip. The swatch is the colours foil takes as the board turns: a gradient of one metal for gold or copper, a rainbow for holographic foil (with `foilSilver: 1`).

```ts
const book = await createBook(canvas, {
  title: "Built to Last",
  coverArt: {
    // An image of the whole atlas (URL, <img>, canvas, ImageBitmap, Blob…), or of its parts:
    art: { front: "/covers/front.jpg", spine: "/covers/spine.jpg", back: "/covers/back.jpg" },
    foil: "/covers/foil.png", // white where foil is stamped, in the atlas layout
    gloss: { front: glossCanvas }, // white where it is varnished
    // …or draw any pass yourself (after the images), in the layout's pixels:
    draw(g, pass, layout) {
      if (pass === "emboss") {
        g.fillStyle = "#404040"; // darker is pressed in, lighter raised (from mid-grey)
        g.fillRect(layout.front.x + 40, 60, layout.front.width - 80, 8);
      }
    },
    material: { grain: "board", foilSpecular: 0.8, foilDetail: 3 },
  },
});
```

| `Cover` field | What it is |
| --- | --- |
| `art`, `foil`, `gloss`, `emboss` | An image of the whole atlas or of its parts: `front`, `spine`, `back`, `swatch`, `case` (back, spine and front as one), and with a jacket `frontFlap`, `backFlap`. |
| `draw(g, pass, layout)` | Draws a pass (`"art"`, `"foil"`, `"gloss"`, `"emboss"`) after the images, the context scaled to the layout. |
| `material` | What the case is made of (below). |
| `animate` | Whether moving art plays (default `true`). |

The art starts as the design's `cover` colour with a swatch made from its `accent`. Foil and gloss start black (none) and the emboss mid-grey (flat). Without `art` or `draw`, a book is its `cover` colour with its `title` and `author` stamped in foil. Images given as URLs must be same-origin or served with CORS. A right-to-left book's art is mirrored for it.

`layout` (`CoverLayout`) gives the regions as pixel rectangles (`swatch`, `back`, `spine`, `front`, and a jacket's flaps), `spineAspect`, `boardAspect` and the design's `cover` and `accent`. `coverLayout()` computes one. Helpers:

- `onSpine(g, layout, (across) => …)` turns the context to write down the spine in its own proportions.
- `onBoard(g, layout, "front", (width) => …)` draws a board in its own proportions.
- `metalSwatch(g, layout.swatch, colour)` paints a metal's swatch.

### Placed sources

Anywhere a source goes, it can be placed: `{ source, fit, x, y }`. `fit` is `"fill"` (the default, stretched), `"cover"` (filling the region at the source's own proportions, cropped) or `"contain"` (whole, cloth round it). `x` and `y` (0 to 1, default 0.5) position it, as CSS's `object-position` does. `art: { case: { source: file, fit: "cover", y: 0.3 } }` wraps one picture round the book.

### Moving covers

A video or animated image plays on the case when it is a cover's `art`: a `<video>`, or a URL, `Blob` or `File` of an MP4, QuickTime or WebM video, or of an animated GIF, WebP, PNG (APNG) or AVIF.

```ts
input.onchange = () => book.setContent({ title: "Summer", coverArt: { art: { front: { source: input.files![0], fit: "cover" } } } });
```

- It plays muted and looped while the book is on screen and shut: up to 30 frames a second in hand, 10 a second on a shelf's other spines.
- It holds still off screen, while the book is open, while the row moves and while the page is hidden. With reduced motion, or `animate: false`, it shows its first frame.
- A `<video>` you pass is yours to play and pause.
- A URL's kind is read from its extension, a Blob's from its type or first bytes. Give an animated PNG as a Blob or name it `.apng`.
- `foil`, `gloss` and `emboss` take a moving source's first frame. `draw`'s art goes over every frame.
- A book whose covers don't move never loads this code.

Costs: [PERFORMANCE.md](PERFORMANCE.md#moving-covers).

### Material

`material` (`CoverMaterial`) sets what the case is made of. `coverMaterial(partial)` returns a full material with defaults filled in.

| Field | Default | What it sets |
| --- | --- | --- |
| `grain` | `"cloth"` | `"cloth"`, `"board"` (paper over board), `"paper"` or `"none"`. Sets the cloth defaults. |
| `shininess`, `reflectiveness` | 8, 0.35 | The case's highlight. |
| `grainBump`, `embossBump` | 0.05, 0.12 | How much the grain and the emboss raise it. |
| `foilSpecular`, `foilDetail`, `foilOpacity`, `foilOffset`, `foilSilver` | 0.4, 2, 1, 0, 0 | The foil: extra highlight (negative dulls it), how fast its colour sweeps the swatch, coverage, start in the swatch, and silver. |
| `glossOpacity`, `glossSpecular`, `glitter` | 0.06, 0.5, 0 | Varnish and glitter. |
| `clothGloss`, `clothSheen`, `clothWeave`, `clothFibre`, `clothSheenRoughness`, `clothWrap` | by `grain` | The bare cloth. |

## Interaction and accessibility

| Input | What it does |
| --- | --- |
| Click, Enter | Opens a closed book (on a shelf, the face-out book). A click on a spine takes that book. |
| Escape | Closes the book, or folds an accordion's strip back in. |
| Drag a page, click, ← and →, Page Up and Page Down | Turns a page. A right-to-left book turns forward with ArrowLeft, a top-bound one with ArrowUp or ArrowRight. |
| Home, End | The first and last pages. |
| Drag the closed book | Turns it over in the hand (a book on its own). |
| Hover, flick the fore-edge | Lifts a bunch of leaves there and sends them over. |
| ← and →, a drag, a sideways wheel | Steps along a shelf while the book in hand is shut. A stack or a crate also steps with ↑ and ↓, an upright drag and the wheel. |
| Pull the crate's book in hand up | Takes it out of the crate and opens it (let go before half way, it drops back). |
| A letter or digit, a click on a notch | Goes to that thumb-index section, opening a shut book at it. |
| Alt (Option) | Lets the text over the pages take the pointer, to select it. |

With reduced motion, opening and turning land at once and moving covers show their first frame.

The canvas is labelled with the title and where the book is open ("Built to Last, book. Open at pages 12–13 of 240.") and described with how to work it. Beside it, visually hidden, is the open spread as real HTML, which screen readers, find-in-page and copy reach. A polite live region announces each turn once it settles. The canvas shows a focus ring for keyboard focus (`:focus-visible`; your own outline rules win).

At rest, the spread's text also lies transparent over the 3D pages, each word where the engine draws it, so it can be selected, copied and found. A press still turns the page; hold Alt (Option) to select instead. The text hides while anything moves. Touch doesn't select it. Chinese, Japanese and Thai are cut into words with `Intl.Segmenter`.

### Events

| Option | Called |
| --- | --- |
| `onPage(page)` | When the open page changes (leaves on the left). On a shelf, the book in hand's. |
| `onOpen(open)` | When the book, or the shelf's book in hand, starts to open (`true`) or close. |
| `onClick()` | For a click, tap or Enter on the closed book (a drag that turns it doesn't count), whether or not it opens. A book that doesn't open can be a link. A book only. |
| `onSelect(index)` | On a shelf, when another book is picked. |

### Read mode

On a phone (a coarse pointer under 700 px wide, or `readMode: true`) the open book reads one page at a time. Swipe between the two pages, pinch to zoom, and hold a page or swipe on past the edge to turn it. A top-bound book's pages sit one above the other. `readMode: false` turns it off, and `setReadMode(on)` switches it later.

### Sound

Sound is off by default. `sound: true`, or later `setSound(true)`, gives the book a voice made with Web Audio: a paper rustle while a leaf moves, a settle as it lands, a riffle as leaves go over together, and a thump from the boards. Browsers only let audio start from a gesture, so it starts at the first press or key after it is turned on. It is suspended while the page is hidden.

### Snapshots

`await book.snapshot({ width: 360, type: "image/webp" })` (and `shelf.snapshot()`) resolves to a Blob of the next frame. It is transparent where the page behind shows through.

| Option | Default | What it is |
| --- | --- | --- |
| `width` | the canvas's width in device pixels | The image's width, at most the canvas's. The height keeps its proportions. |
| `type` | `"image/png"` | As `canvas.toBlob` takes it. |
| `quality` | | 0 to 1, for a lossy type. |

It costs nothing until called, and rejects if the book is destroyed first or the GPU fails.

## Browser support

- **WebGPU** is used when the browser has a usable adapter.
- **WebGL 2** is the fallback, a build of the same code. It loads only where WebGPU isn't available; `backend: "webgl"` forces it.
- **Safari and WebKit** show an animated cover image's first frame (there is no WebCodecs `ImageDecoder`). Videos play everywhere.
- **Firefox, Chrome and Edge** decode animated cover images with WebCodecs.

How browser differences are handled inside: [ARCHITECTURE.md](ARCHITECTURE.md#pages-and-covers-on-the-gpu).

## Sizes

What a book downloads of the WebGPU build's wasm, gzipped:

| Book | Downloads |
| --- | --- |
| An open hardcover | The main module, 127 KB |
| A closed book | + `spin`, 2.6 KB |
| A shelf | + `shelf`, 7.0 KB, and the parts its books draw |
| A shelf's scene | + its part: `stack` 8.1 KB, `bin` (a crate) 5.7 KB, `spiral` 6.0 KB, `babel` 5.3 KB; and the scenes' scenery, 8.4 KB |
| Read mode on a phone | + `read`, 3.2 KB |
| Ribbons, headbands, a jacket, a top binding, or a paperback | + `details`, 4.8 KB |
| Clasps or bosses | + `metal`, 3.5 KB |
| A thumb index | + `thumbs`, 6.8 KB, and the rounded blocks, 3.7 KB |
| A spiral, thread-bound or board book, a zine, limp covers or rounded corners | + `binding`, 9.7 KB, and the rounded blocks, 3.7 KB |
| An accordion | as above, + `strip`, 6.5 KB |
| A scroll | + `scroll`, 2.1 KB |

On top of that come the wasm's JS glue (16 KB) and chunk loader (1.6 KB), and the package's own JS. The WebGL 2 build's main module is 766 KB; its chunks are about the same size. The book draws only while something moves, and the motion is defined per 60 Hz frame, so it feels the same at any refresh rate.

Memory, very large books, moving covers and options not taken: [PERFORMANCE.md](PERFORMANCE.md).

## Book Studio

Book Studio (`apps/studio`) shows a book beside a panel of knobs for everything above.

```sh
pnpm dev          # Book Studio on http://localhost:5190
```

The panel's sections each open with presets: **Whole book** (a feel, a cover and a paper together), **Famous books**, **Cover** (a picture of your own, its colours and material), **Book** (pages, size, shape and paper), **Page feel**, **Scene** (dark theme and sound), and **Share and reset**. Every knob has an **i** button that says what it does. Knobs that do nothing for the current book are hidden.

Every edit goes into an undo history, with undo and redo at the left of the panel's title bar (⌘Z and ⇧⌘Z, or Ctrl+Z and Ctrl+Y) and a list of versions with thumbnails. Settings are kept in the browser. **Copy code** gives the `createBook` call for what you see, and **Copy JSON** every setting.

A cover picture can be a photo, an animated image or a video, chosen or dropped anywhere on the page. It is kept in IndexedDB.

The demo book is the first four chapters of *Alice's Adventures in Wonderland*, split by `paginate()`. **Famous books** loads, when picked: the Holy Quran (a 15-line Hafs mushaf, right to left), the Analects (woodblock-style, thread-bound), Byrne's Euclid, a Book of Hours after the Très Riches Heures (in burnished gold), and the Dresden Codex (an accordion). Their sources and licences are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

| Query | What it does |
| --- | --- |
| `?dark`, `?light` | The dark or light theme. Otherwise it opens in the saved theme, else light. |
| `?backend=webgl` | Forces the WebGL 2 fallback (`webgpu` forces WebGPU). |
| `?nopanel` | Folds the panel. |
| `?shelf` | A shelf of sample books. `?shelf=stack` (or `crate`, `spiral`, `babel`) lays it out in that scene, and the picker beside the page counter changes it. |
| `?rtl` | A short right-to-left book in Arabic. With `?shelf`, two right-to-left books join the shelf. |
| `?read` | Forces read mode. |
| `?commentary` | The commentary page sample (in Hebrew with `?rtl`). |
| `?closed` | A book that doesn't open (`openable: false`). |

### Hosting

Book Studio builds to static files in `apps/studio/dist`. `STUDIO_BASE` sets the path it is served under (`/` by default), so every asset, the wasm and the famous books' files included, loads from there:

```sh
STUDIO_BASE=/books3d/ pnpm build                         # for https://<user>.github.io/books3d/
pnpm -F book-studio exec vite preview --base /books3d/   # serve the build locally under that path
```

The server must send `.wasm` as `application/wasm`. GitHub Pages and Cloudflare do.

**GitHub Pages.** `.github/workflows/pages.yml` builds the wasm, the package and Book Studio with CI's toolchain (`.github/actions/wasm-toolchain`) for the site's path, and deploys it on every push to `main` (or by hand from the Actions tab). Turn it on once in the repository's Settings, Pages, Build and deployment: set Source to GitHub Actions. Pages on the free plan needs the repository to be public.

**Cloudflare.** `apps/studio/wrangler.jsonc` serves the build as Workers static assets, with no Worker script. Build it for the root (`pnpm build`), then deploy from `apps/studio` with `pnpm dlx wrangler deploy`.

## Building from source

You need Node 24.11 or later (or 22.18 or later), [pnpm](https://pnpm.io), and Rust with:

- the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`);
- `wasm-bindgen-cli` 0.2.130 (`cargo install wasm-bindgen-cli --version 0.2.130`);
- `wasm-split-cli` (`cargo install wasm_split_cli_support --version 0.2.5 --features build-binary --locked`);
- `wasm-opt` (binaryen).

```sh
pnpm install
pnpm build:wasm   # both engine builds into packages/core/wasm/
pnpm dev          # Book Studio on http://localhost:5190
pnpm build        # the engine's builds, then @books3d/core and Book Studio
```

To render a still without a browser (Metal, Vulkan or DX12):

```sh
cargo run -p books3d-engine --example still -- out.png [rest|drag|release|turn|jump|closed|peek|opening|closing|spin|shelf] [seconds] [dark] [page=N] [at=X,Y] [zine] [rtl] [aspect=X]
```

### Layout

```
crates/books3d-sim/      the page physics, with no GPU or platform code
crates/books3d-engine/   the renderer and stage on wgpu
crates/books3d-web/      wasm-bindgen bindings and build-web.sh, which builds the WebGPU and WebGL 2 packages
packages/core/           @books3d/core: createBook, createShelf, paginate and the page side
apps/studio/             Book Studio (Vite and Tweakpane)
```

More in [ARCHITECTURE.md](ARCHITECTURE.md).

### Checks

```sh
pnpm check                     # format, lint, typecheck, knip, dependency-cruiser, notices, versions, tests
pnpm check:rust                # rustfmt, taplo, typos, crate layering, cargo shear, cargo deny, tests, clippy
pnpm build && pnpm pack:check  # what @books3d/core would publish, with publint and attw (publishes nothing)
pnpm notices                   # regenerate THIRD_PARTY_NOTICES.md after a Cargo.lock change
```

CI runs all of these on pushes to `main` and on pull requests ([DEPLOY.md](DEPLOY.md)). `build-web.sh` fails if a module grows past its size budget ([ARCHITECTURE.md](ARCHITECTURE.md#size-budgets)).

### Changes and releases

- A pull request that changes `@books3d/core` adds a changeset: `pnpm changeset` (CI warns when one is missing; `pnpm changeset --empty` when the change needs no release).
- Merged changesets collect in a "chore: version packages" pull request. Merging it publishes the new version to npm from CI once CI passes on `main` (trusted publishing, with provenance). [DEPLOY.md](DEPLOY.md) has the flow and the one-time setup.

## Licence and third-party notices

MIT ([LICENSE](LICENSE)). The Rust crates compiled into the engine, and Book Studio's fonts, texts and images, are listed with their licences in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
