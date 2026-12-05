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

## Pages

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

The engine's two builds ship in `wasm/` and are loaded by literal path, so your bundler emits the `.wasm` files as assets. Only the build the browser can run is fetched: its main module, which is all an open book needs, and small chunks for the parts a book uses (a shelf, a closed book turned in the hand, read mode, a zine), each fetched with the main module when the book starts with it, or when it is first wanted. Every file but each build's entry has its content hash in its name, so they can be cached for good. A part that can't be downloaded is tried again once; then `createBook` or `createShelf` rejects with an error named `Books3dLoadError`.

MIT licensed. The Rust crates compiled into the engine are listed in `THIRD_PARTY_NOTICES.md`.
