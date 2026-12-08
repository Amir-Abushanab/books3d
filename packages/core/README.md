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

The book takes WebGPU when the browser has a usable adapter, and otherwise falls back to WebGL 2. The canvas is transparent: the page behind it is the background. It draws only while something moves (a book left upside down sleeps until it is due to right itself). `design.binding` says how the book is bound: `"case"` (the default) is a hardcover, its boards hinged at the spine; `"paperback"` is a soft cover glued flush to the block, no boards and no overhang: its first and last leaves are the cover (the front and back of the art, printed on paper), turning as a stiffer leaf does (bending 0.45 of a page's bend, curling 0.4 of its curl as it opens and under the hand), with a flat glued spine across the block's back; `"spiral"` is wire-bound: a coil through holes along the spine edge, the leaves turning flat round it with no gutter curve (a gap where the coil is), its covers its first and last leaves (`covers: "paper"`, the default) or card over them (`covers: "board"`); open, its left-hand side folds all the way round behind it, as a notebook is held, with `book.fold()` (`fold(false)` brings it back) or by dragging a left-hand page on to the left past an eighth of the view and letting go (a press on the left-hand side unfolds it), and pages turned while it is folded go round behind with the rest; `"board"` is a board book: a hardcover's boards over a few leaves of thick card (give it few leaves and a good thickness: Book Studio's has 10 at 4.2) that turn flat and uncurled about the spine, their thickness showing at their edges as they turn; `"stab"` is thread-bound (stab-sewn), as Chinese, Japanese and Korean books are: no boards and no glued spine, the block sewn through four holes near its spine edge with silk thread that runs along the cover between them, round the spine edge at each and round the head and foot at the end ones (in the `headbands` colour if one is given, else silk white), its first and last leaves soft paper covers showing the cover's art and turning as a leaf a little stiffer than the pages on their way over (down to 0.8 of a page's bend half way, 0.75 of its curl) and lying on their stack as a page does, each leaf a sheet folded at the fore-edge, so the fore-edge shows rounded folds and the spine edge the cut edges, stitched (give it thin, floppy pages); `"accordion"` is accordion-folded, a screenfold as the Maya codices and East Asian folded books are: one long strip folded back and forth between two boards, with no spine, each leaf two of its panels folded at the fore-edge and joined to the next by a fold at the spine edge, so a turn unfolds the strip there and the leaf goes over flat about that fold (no gutter curve, a little curl under the hand), its boards 0.16 card over its first and last leaves (the cover's art outside, blank paper inside, as the strip's end panels pasted down), both edges of the stack showing the strip's zigzag of folds; `"zine"` (or `design.zine: true`) makes a zine (at most 32 leaves): paper covers, no boards, every leaf live; tapping a cover closes it. A zine and a binding other than the hardcover's draw their parts from a chunk of the engine of their own (`binding`), loaded only when a book needs it. `design.aspect` is the page's width over its height (`DEFAULT_ASPECT`, about 0.656, a novel's portrait page; 1 is square, 1.4 landscape, 0.48 tall and narrow): the page keeps its area, so on a shelf a landscape book stands shorter and wider than its neighbours (all standing on one seat, the row parting further round a wider face-out book), and a book on its own, closed or open, is fitted to the view as the reference's page is, by its width or its height. Everything follows the shape: the boards, the spine and the blocks, the page images and the text over them, the camera's framing, read mode and the hand's turn. The details are design fields too: `edges` (`"plain"`, `"gilt"` in `edgeColor`, dark but for its glints of the key light, `"sprayed"` in `edgeColor` over the paper's grain, or `"deckled"`, rough-cut and uneven), `ribbon` (a CSS colour, or null for none: a ribbon bookmark from the head of the spine down the gutter of the page the book is open at, its tail hanging out of the foot and swinging as the cursor pushes the book), `headbands` (a colour, or null: a bead of thread in that colour and a pale one at the head and foot of the spine) and `spine` (`"round"`, the default, or `"flat"`). `bound: "top"` binds a book along its top edge, as a notepad or a wall calendar is (`aspect` stays the page as the reader holds it, so 1.4 is a landscape pad): it is drawn a quarter turn round (clockwise, in hand about the view's middle, on a shelf about its own while it turns face-out, binding up, standing on its board's long edge), its pages flip upward over the top, and its page images, the text over them and its boards' art go in turned to read upright; drag a page up to turn it on and down to turn it back, and ArrowUp (or ArrowRight) turns forward, ArrowDown (or ArrowLeft) back. A right-to-left book bound at the top keeps its text right to left but isn't mirrored: it flips upward too. `jacket: true` puts a dust jacket over a hardcover: printed paper 0.025 off the case, 0.07 short of the boards at head and foot, its flaps (0.3 of a board's width) folded round the fore-edges inside the boards. The cover's art goes on the jacket, whose atlas gains its flaps (`CoverLayout.backFlap` beside the swatch and `frontFlap` at the right, the boards narrowed to half the atlas's height each; `art: { frontFlap, backFlap }` place pictures on them, and `case` wraps the whole jacket, flaps and all), while the case under it is the design's plain cloth, showing at the head and foot and inside the boards past the flaps; on a shelf the jacket's spine shows. A closed book (`design.open: false`) opens with a click, Enter or `open()`, and closes with Escape or `close()`, keeping its place (`design.page` is where it first opens). It turns pages by drag, click, arrow keys or `next()` / `prev()`, and jumps with `goTo(page)`, Home and End. With reduced motion turned on, opening and turning land at once instead of swinging over. On a phone (a coarse pointer under 700 px wide, or `readMode: true`) the open book reads one page at a time: swipe between the two pages, pinch to zoom, and hold a page or swipe on past the edge to turn it.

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

`pages` has one entry per page, two to a leaf (page 1 is the front of the first leaf after the front endpaper): an HTML string, `{ text }` for plain text, or nothing for a blank page. The HTML is the book author's, and it is trusted: it is drawn into the page images and put in the page's DOM as given, not sanitized. Given pages, the book takes as many leaves as they need (unless `design.leaves` says otherwise) and pages without content are blank paper; without `pages` at all the engine draws its placeholder pages. Every page is laid out at `pageSize` CSS pixels across (528 by default; the height follows the page's proportions) like a printed page: a serif (the platform's `ui-serif`, else its default), margins with a narrower gutter, a running head (the author on versos, the title on rectos, none over a page that opens with a heading) and the page number at the foot toward the fore-edge. `pageStyle` adds CSS (`.b3-page`, `.b3-body`, `.b3-head`, `.b3-folio`, and your content's own selectors). Pass `paginateAsync()` the same `pageSize`, `style` and the design's `aspect` (the type block follows the page's proportions): it waits for the document's fonts (`document.fonts.ready`) and fetches and decodes every `<img>` as the page images draw it, then lays blocks into the type block until one doesn't fit, splits that one between words (the rest of it carries `class="b3-cont"`, so it isn't indented again), keeps a heading off the foot of a page, and honours `break-before: page | right | left`. An image takes its room at the size the page images draw it (its natural size under the pages' `max-width: 100%; height: auto`, unless its attributes or your CSS size it), and one that can't be fetched takes none, as it is left out of the page; the pages come back with your HTML as written. `paginate()` is the same, synchronous: it measures at once, before any image has loaded, so give it text that has loaded its fonts (`await document.fonts.ready`) and images with `width` and `height` attributes (an `<img>` without a size counts as no height, and the text after it runs off the page). Lines are justified and hyphenated automatically (`hyphens: auto`) in the book's `lang` (a BCP 47 tag; the document's `<html lang>` by default, else English), in the page images and in the paginator alike, so pass it the same `lang` too.

`dir: "rtl"` makes a right-to-left book (Arabic, Hebrew, Persian, Urdu; `"ltr"` is the default), on a book or a shelf's book: it is bound on the right and turns from left to right, so page 1 is on the left of its spread with the rectos (a drag from left to right, ArrowLeft or a swipe toward the right turns forward; on a phone read mode swipes the other way), the closed book opens from the left, and the pages' margins, running heads, folios and fore-edges are mirrored. Its pages' text is set `dir="rtl"`, as are the article beside the canvas and its live region. Pass `paginateAsync()` the same `dir` (with `break-before: right`, a right-to-left book's right-hand page is a verso; `recto` and `verso` say which you mean either way). A shelf can mix the two: its right-to-left books stand in the row as the others do, their spines lettered to read the same way.

Pages are drawn as images, which can't reach the document's web fonts or images: system fonts need nothing, a web font goes in `fonts: [{ family, url }]` (fetched and embedded; same origin or CORS), and `<img>` sources are fetched and embedded the same way (an image that can't be fetched, or doesn't decode, is left out of the page, so it draws no broken-image icon). `title` and `author` are stamped on the front board and the spine in foil, unless the book has its own cover (below). A shelf's books take the same fields: `books: [{ cover: "#2b3352", title: "Moby-Dick", author: "Herman Melville" }, …]`. `book.setContent({ … })` changes them later.

Gold on the pages: anything a page paints with `var(--gold)` (as a fill, a stroke, a text or background colour, a border, in a gradient; in the page's HTML or in `pageStyle`) is laid as burnished gold, as an illuminated manuscript's initials and borders are: a metal, dark but for the room it mirrors, glinting where the page's bend or the pointer's light turns the key light or the spot toward the eye, its edges standing up a little as gold on raised gesso does. A page that uses it is drawn twice, its gold black and then white, and the difference is how much of each pixel is gold, which goes into the page image's alpha; the engine draws the gold over its pages in a second pass while such a page is up. A partly transparent gold (`opacity`, an `rgba` over it) is that much gold. Pages without it are drawn as before, and cost nothing more. `--gold` is the engine's: a page shouldn't set it.

```ts
pages: [`<p><svg width="40" height="40"><rect width="40" height="40" style="fill: var(--gold)"/></svg>In principio…</p>`];
```

## Covers

A book's case is drawn from an atlas 1.5 times as wide as it is high, laid out as the case opened flat and seen from outside, in units of its height: the foil swatch `[0, 0.05)`, the back board `[0.05, 0.7)` (its fore-edge on the left), the spine `[0.7, 0.85)` (head up) and the front board `[0.85, 1.5)`. Each board's region is its whole outside, from the spine joint to the fore-edge and from square to square; the spine's is its whole round, whatever the book's thickness, so draw spine art at the spine's own proportions (`layout.spineAspect`, its width over its height) and it is squeezed into the strip. Spine lettering conventionally runs from head to foot with the letters' tops toward the front board. The swatch is the colours foil takes as the board turns and moves in view (its middle faces the viewer): a gradient of one metal for gold or copper foil, a rainbow for holographic foil (with `foilSilver: 1`).

```ts
const book = await createBook(canvas, {
  title: "Built to Last",
  coverArt: {
    // An image of the whole atlas (URL, <img>, canvas, ImageBitmap…), or of its parts:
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

`art` starts as the design's `cover` colour with a gold-like swatch made from its `accent`; `foil` and `gloss` start black (none) and `emboss` mid-grey (flat); foil is pressed in a little wherever it is. `draw(g, pass, layout)` runs for each pass (`"art"`, `"foil"`, `"gloss"`, `"emboss"`) with the context already scaled to the layout (gloss and emboss are kept at half size), and `layout` gives the regions as pixel rectangles (`swatch`, `back`, `spine`, `front`), `spineAspect` and the design's `cover` and `accent`; `onSpine(g, layout, (across) => …)` turns the context to write down the spine in its own proportions, `onBoard(g, layout, "front", (width) => …)` draws a board in its own (`layout.boardAspect`, its width over its height: 0.65 for the reference's page, which fills its region as it is; another shape's board is squeezed or stretched across into its region, and placed sources are fitted to the board's own proportions), and `metalSwatch(g, layout.swatch, colour)` paints a metal's swatch. A right-to-left book's art is mirrored for it. Without `art` or `draw`, a book is its design's colour with its `title` and `author` stamped in foil (untitled, a made-up title). `material` (`CoverMaterial`) sets what the case is made of: `grain` (`"cloth"` by default, `"board"` for paper over board, `"paper"`, `"none"`, each with its own cloth defaults), `shininess` and `reflectiveness`, `grainBump` and `embossBump`, the foil's `foilSpecular` (negative dulls it), `foilDetail` (how fast its colour sweeps the swatch), `foilOpacity`, `foilOffset` and `foilSilver`, `glossOpacity` and `glossSpecular`, `glitter`, and the bare cloth's `clothGloss`, `clothSheen`, `clothWeave`, `clothFibre`, `clothSheenRoughness` and `clothWrap`. A shelf's books take `coverArt` too; images given as URLs must be same-origin or served with CORS.

Covers can move. A video or an animated image plays on the case when it is a cover's `art` (over the whole atlas or as any of its parts): a `<video>`, or a URL, `Blob` or `File` of a video (MP4, QuickTime, WebM) or of an animated GIF, WebP, PNG (APNG) or AVIF. A photo or a clip from a file input goes straight on:

```ts
input.onchange = () => book.setContent({ title: "Summer", coverArt: { art: { front: { source: input.files![0], fit: "cover" } } } });
```

It plays muted and looped while the book is on screen and shut: the book in hand at the clip's own rate up to 30 frames a second, a shelf's other books on screen their spines only, 10 a second, holding still while the row moves. Nothing plays off screen, while the book in hand is open or the page is hidden; with reduced motion it shows its first frame, and so does a cover with `animate: false`. A `<video>` you pass is yours to play and pause: its frames show as they come. The frame loop draws only as often as frames change, and each new frame redraws only the moving regions (with `draw`'s art over them) and uploads that strip, read back and mipmapped in a worker; a book whose covers don't move loads none of this (it is a chunk of its own). Videos play in the browser's own `<video>`, animated images decode with WebCodecs' `ImageDecoder` (Chrome, Edge and Firefox); without it, as in Safari, an animated image shows its first frame. A Blob's kind is read from its type or its first bytes, a URL's from its extension (`.mp4`, `.m4v`, `.mov`, `.webm`, `.ogv`; `.gif`, `.apng`, `.webp`, `.avif`), so give an animated PNG as a Blob or name it `.apng`. A frame is stretched over its region as an image is; `foil`, `gloss` and `emboss` take videos and animated images too, as their first frame. What a moving cover costs: [PERFORMANCE.md](https://github.com/Amir-Abushanab/books3d/blob/main/PERFORMANCE.md#moving-covers).

A source can be placed rather than stretched, anywhere a source goes, moving or not: `{ source, fit, x, y }`, where `fit` is `"fill"` (the default), `"cover"` (filling the region at the source's own proportions, cropped) or `"contain"` (whole, the cloth round it), and `x` and `y` (0 to 1, 0.5 by default) say where it sits, as CSS's `object-fit` and `object-position` do. Beside the four parts, `case` is the back board, the spine and the front board as one, the swatch left as it is: `art: { case: { source: file, fit: "cover", y: 0.3 } }` wraps a picture round the book. `draw`'s art goes over moving art every frame, as it does over a still. `coverMaterial(partial)` gives a material with every value it leaves out at its default (`coverMaterial()` is the default material), and `shelf.setCover(i, cover)` gives one book on a shelf a new cover without drawing the others again.

A picture of the book as it shows: `await book.snapshot({ width: 360, type: "image/webp" })` (and `shelf.snapshot()`) resolves to a Blob of the next frame, drawn as usual (a book at rest draws one more) and copied in that frame's own task, since neither build keeps a frame's pixels once it is shown, so a copy made later reads blank. It is transparent where the page behind the canvas shows through, a moving cover is caught at the frame it is on, and `width` (at most the canvas's own, in device pixels) keeps the canvas's proportions. Nothing runs until it is called: in Chromium at 1280 by 800 and DPR 2 the copy inside the frame takes about 0.1 ms, and a 360-wide WebP arrives 11 to 15 ms after the call on WebGPU and 29 to 73 ms on WebGL (the extra frame and the encoding), a full-size PNG in about 95 ms and 110 to 310 ms.

The canvas is labelled for screen readers with the title and where it is open ("Built to Last, book. Open at pages 12–13 of 240."), and described (`aria-describedby`) with how to work it. Next to it, visually hidden, is the open spread as real HTML: an `<article>` with the title as its heading and each page's content in a region labelled "Page N", the same HTML its image was drawn from. Screen readers read it, and find-in-page and copy reach it; read mode uses it too. A polite live region announces a turn once it has settled ("Pages 12–13 of 240", "Opened at page 1 of 240", "Closed", on a shelf "Moby-Dick, 1 of 11"): a jump, or an arrow key held down, is announced once, at its end. The canvas shows a focus ring for keyboard focus (`:focus-visible`; your own outline rules win), and Page Up and Page Down turn as the arrow keys do.

While the open book is at rest, the spread's text also lies over the 3D pages, transparent, so it can be selected and copied and the browser's find lands on the page (with the page images' own layout, each word placed where the engine draws it; Chinese, Japanese and Thai, written without spaces, are cut into words with `Intl.Segmenter` in the text's `lang`). A press on the page still turns it; hold Alt (Option on a Mac) and the text takes the pointer instead: drag to select, double-click a word, triple-click a paragraph. The text hides while anything moves and comes back when it rests, a selection with it. It is hidden from screen readers (`aria-hidden`), which read the article beside the canvas. Touch doesn't select it.

The engine's two builds ship in `wasm/` and are loaded by literal path, so your bundler emits the `.wasm` files as assets. Only the build the browser can run is fetched: its main module, which is all an open book needs, and small chunks for the parts a book uses (a shelf, a closed book turned in the hand, read mode, a zine), each fetched with the main module when the book starts with it, or when it is first wanted. Every file but each build's entry has its content hash in its name, so they can be cached for good. A part that can't be downloaded is tried again once; then `createBook` or `createShelf` rejects with an error named `Books3dLoadError`.

MIT licensed. The Rust crates compiled into the engine are listed in `THIRD_PARTY_NOTICES.md`.
