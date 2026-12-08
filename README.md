# 📖 books3d

3D books whose pages turn like paper, in the browser. A Rust engine on wgpu draws them with WebGPU, or WebGL 2 where WebGPU isn't available; `@books3d/core` puts them on a canvas.

- A closed book stands on its own. Drag it to turn it over in your hand (its boards flap open as it spins), or click it: the front board swings over, then the pages fall open after it.
- Press a page and drag it. It lifts out of the gutter, rolls toward your hand and follows it over the spine. Let it go and it settles on the side you were pulling toward, without a bounce.
- Jump further and a whole bunch of leaves turns over together. Hover the fore-edge and a bunch lifts there, ready to be flicked through.
- Put several books on a shelf and drag along their spines. The one you pick turns face-out in its place in the row, its neighbours parting for it, and opens with a click.
- Or make it a zine: a stapled booklet of paper that fans open and turns stiffer.
- Hover and the page under the cursor curls a little, and the whole book leans with you.

Bindings: hardcover, paperback, spiral, board book, thread-bound, accordion, scroll and zine, with limp covers, dust jackets, ribbons, headbands, gilt or sprayed edges, a thumb index, clasps and bosses. Books can read right to left or be bound at the top. Pages are your HTML, laid out by `paginate()`.

How the engine works inside: [ARCHITECTURE.md](ARCHITECTURE.md). What it costs: [PERFORMANCE.md](PERFORMANCE.md).

## Contents

- [Install](#install)
- [Quick start](#quick-start)
- [Design options](#design-options)
- [Content](#content)
- [Covers](#covers)
- [Interaction and accessibility](#interaction-and-accessibility)
- [Events](#events)
- [Read mode](#read-mode)
- [Sound](#sound)
- [Snapshots](#snapshots)
- [Browser support](#browser-support)
- [Performance and sizes](#performance-and-sizes)
- [Book Studio](#book-studio)
- [Building from source](#building-from-source)
- [Next](#next)
- [Licence and third-party notices](#licence-and-third-party-notices)

## Install

```sh
pnpm add @books3d/core
```

The engine's two builds ship in the package's `wasm/` folder and are loaded by literal path, so your bundler emits the `.wasm` files as assets. Only the build the browser can run is fetched: its main module, which is all an open book needs, and small chunks for the parts a book uses (a shelf, a closed book turned in the hand, read mode, a binding's or a detail's drawing). Each chunk is fetched with the main module when the book starts with it, or when it is first wanted. Every file but each build's entry has its content hash in its name, so they can be cached for good.

A part that can't be downloaded is tried again once. Then `createBook` or `createShelf` rejects with an error named `Books3dLoadError`. That is a network problem: the page doesn't fall back to WebGL for it.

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

The canvas is transparent: the page behind it is the background. The book draws only while something moves (a book left upside down sleeps until it is due to right itself).

A closed book (`design.open: false`) opens with a click, Enter or `open()`, and closes with Escape or `close()`, keeping its place. `design.page` is where it first opens; more than three leaves in, the leaves before it riffle over from the endpapers as it opens. It turns pages by drag, click, arrow keys or `next()` / `prev()`, and jumps with `goTo(page)`, Home and End.

A book that never opens (a cover to show, or a link) takes `openable: false`. It leans after the pointer, catches the light and turns over when dragged, but a click, Enter or `open()` leave it shut, `design.open` is taken as `false` and read mode stays off. Its pages are never drawn, and the code that draws them (and the text over them) is never downloaded. A book that opens fetches that code in idle time after its first frame, or as soon as the pointer comes over it. Sound's code loads when sound is turned on.

```ts
await createBook(canvas, { title: "Walden", author: "Henry David Thoreau", openable: false, onClick: () => location.assign("/writing") });
```

| `Book` member | What it does |
| --- | --- |
| `open()`, `close()` | Opens the closed book (the front board swings over, then the pages follow), or closes it. |
| `flip(dir)`, `next()`, `prev()` | Turns a page forward (1) or back (−1). Returns whether one turns. |
| `goTo(page)` | Goes to a page (leaves on the left). More than three leaves away, they turn over together. |
| `fold(folded = true)` | A spiral book's left-hand side folded round behind it, or back. |
| `unfold(out = true)`, `turnOver()`, `unfolded` | An accordion's strip pulled out flat, turned over to its other face, and whether it is out ([Accordions](#accordions)). |
| `setDesign(d)`, `setParams(p)`, `setContent(c)` | Change the design, the feel or the content. With `pages`, the book takes as many leaves as they need. |
| `setReadMode(on)`, `setSound(on)` | Read mode and sound on or off. |
| `snapshot(options)` | The next frame as an image ([Snapshots](#snapshots)). |
| `page`, `isOpen`, `canvas`, `backend` | Leaves on the left, whether it is open (or opening), its canvas, and the build it runs (`"webgpu"` or `"webgl"`). |
| `destroy()` | Frees it. |

Other options: `backend` (`"auto"`, the default, takes WebGPU when the browser has a usable adapter), `maxDpr` (the largest device-pixel ratio it renders at, default 2), `readMode`, `sound`, and `params`, the feel's tuning values (`DEFAULT_PARAMS`, `PARAM_KEYS`, `PARAM_RANGES`).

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

The row runs across the view and moves under the mouse or finger as you drag it. A sideways wheel or trackpad gesture, a swipe, the arrow keys and `next()` / `prev()` step along it. `select(i)` and a click on a spine take that book, and a click on the face-out book opens it. Then it reads like a single book (`open()`, `goTo()`, `flip()`, `fold()`). On a shelf the closed book stays in the row: it doesn't turn in the hand.

A shelf's books take a book's design and content fields (`books: [{ cover: "#2b3352", title: "Moby-Dick", author: "Herman Melville" }, …]`, `coverArt` too). `hint: true` nudges the row once at the start to show it moves (`hint()` later). `shelf.setCover(i, cover)` gives one book a new cover without drawing the others again. `selected`, `count`, `isOpen` and `page` read the shelf's state.

Breaking change: `next()` and `prev()` now queue a step (three at most, taken from the next frame) and return whether it was taken in. For the selection, read `selected`, or use `onSelect`. The face-out book no longer turns in the hand, and the hint starts on the next frame.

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

## Design options

`design` (`Design`, defaults in `DEFAULT_DESIGN`) is how the book looks and is made. Colours are CSS colours.

### Shape and size

| Option | Default | What it is |
| --- | --- | --- |
| `leaves` | 120 | Leaves in the book, the first and last the endpapers. At most 1600 (3,196 pages), as a lectern Bible or an unabridged dictionary has; a zine 32. What a large book costs: [PERFORMANCE.md](PERFORMANCE.md#very-large-books). Given `pages` and no `leaves`, the book takes as many as the pages need (`leavesFor()`). |
| `page` | 1 | The page it opens at: leaves on the left. |
| `open` | `true` | Whether it starts open. Closed, it shows its front board and a click opens it. |
| `thickness` | 3.374 | The book's thickness in the reference book's units (3.374 is the reference). |
| `aspect` | `DEFAULT_ASPECT` | The page's width over its height. See below. |
| `dark` | `false` | The dark theme's lights (the page behind the canvas should be dark too). |

`DEFAULT_ASPECT` is about 0.656, a novel's portrait page. 1 is square, 1.4 landscape, 0.48 tall and narrow. The page keeps its area, so on a shelf a landscape book stands shorter and wider than its neighbours (all standing on one seat, the row parting further round a wider face-out book). A book on its own, closed or open, is fitted to the view as the reference's page is, by its width or its height.

Everything follows the shape: the boards, the spine and the blocks, the page images and the text over them, the camera's framing, read mode and the hand's turn. Lay its pages out at the same `aspect` (`paginate()`); its cover's boards are drawn in its proportions (`CoverLayout.boardAspect`).

### Binding

| `binding` | What it is |
| --- | --- |
| `"case"` (default) | A hardcover, its boards hinged at the spine, endpapers inside. |
| `"paperback"` | A soft cover glued flush to the block: no boards and no overhang. Its first and last leaves are the cover (the front and back of the art, printed on coated card with the cover's foil, varnish and emboss), turning as a stiffer leaf does (bending 0.45 of a page's bend, curling 0.4 of its curl as it opens and under the hand), with a flat glued spine across the block's back. |
| `"spiral"` | Wire-bound: a coil through holes along the spine edge, the leaves turning flat round it with no gutter curve (a gap where the coil is). See [Spirals](#spirals). |
| `"board"` | A board book: a hardcover's boards over a few leaves of thick card that turn flat and uncurled about the spine, their thickness showing at their edges as they turn, their fore-edge corners (and the boards') rounded. Give it few leaves and a good thickness: Book Studio's has 10 at 4.2. |
| `"stab"` | Thread-bound (stab-sewn), as Chinese, Japanese and Korean books are. See [Thread-bound books](#thread-bound-books). |
| `"accordion"` | Accordion-folded, a screenfold as the Maya codices and East Asian folded books are. See [Accordions](#accordions). |
| `"scroll"` | One long sheet rolled on two wooden rollers. See [Scrolls](#scrolls). |
| `"zine"` | A zine (the same as `zine: true`): at most 32 leaves, paper covers, no boards, every leaf live, stiffer paper that bends half as far. Tapping a cover closes it. |

A zine and a binding other than the hardcover's draw their parts from a chunk of the engine of their own, loaded only when a book needs it.

#### Spirals

A spiral's covers are its first and last leaves (`covers: "paper"`, the default) or card over them (`covers: "board"`). Open, its left-hand side folds all the way round behind it, as a notebook is held: call `book.fold()` (`fold(false)` brings it back), or drag a left-hand page on to the left past an eighth of the view and let go. A press on the left-hand side unfolds it. Pages turned while it is folded go round behind with the rest.

#### Thread-bound books

A thread-bound book has no boards and no glued spine. The block is sewn through four holes near its spine edge with silk thread. The thread runs along the cover between the holes, round the spine edge at each and round the head and foot at the end ones, in the `headbands` colour if one is given, else silk white.

Its first and last leaves are soft paper covers showing the cover's art. They turn as a leaf a little stiffer than the pages on their way over (down to 0.8 of a page's bend half way, 0.75 of its curl) and lie on their stack as a page does. Each leaf is a sheet folded at the fore-edge, so the fore-edge shows rounded folds and the spine edge the cut edges, stitched. Give it thin, floppy pages (`params.flop`, `params.curlRad`).

#### Accordions

An accordion is one long strip folded back and forth between two boards, with no spine. Each leaf is two of its panels folded at the fore-edge and joined to the next by a fold at the spine edge. A turn unfolds the strip there and the leaf goes over flat about that fold (no gutter curve, a little curl under the hand). Its boards are 0.16 card over its first and last leaves (the cover's art outside, blank paper inside, as the strip's end panels pasted down). Both edges of the stack show the strip's zigzag of folds.

Turning reads one face of the strip. The strip pulls out flat to show both:

- `book.unfold()` pulls the strip out flat as a frieze between its boards, a few panels across. A drag on past its last page, or turning on past it, pulls it out too. A shut book opens first.
- Out, drag it (or use the arrow keys, Page Up and Down, Home and End) to move along it, and zoom with the wheel, a pinch or + and −.
- `turnOver()`, a click or Enter turns it over about its long axis to its reverse: `content.reverse`, the strip's other face panel by panel, each back in its place.
- `unfold(false)` or Escape folds it back in.

#### Scrolls

A scroll is one long sheet rolled on two wooden rollers (in the `cover` colour) with turned handles past the head and the foot. It is read by rolling it along: the two pages a spread would show lie flat between the rollers, each roller as thick as the sheet wound on it. A drag, a key, `next()` or `goTo()` rolls the sheet on as it would turn a leaf (two pages to a leaf). Shut, the rollers lie together.

### Covers and case

| Option | Default | What it is |
| --- | --- | --- |
| `cover` | `"#2b3352"` | The board cloth. |
| `accent` | `"#b89450"` | The foil on the boards (and a zine's cover print). |
| `covers` | `"paper"` | A spiral book's covers: `"paper"` (its first and last leaves) or `"board"` (card over them). On a hardcover, `"limp"`: see below. |
| `yapp` | `false` | Limp covers that overhang the block, folded round its fore-edge, head and foot. |
| `jacket` | `false` | A dust jacket over a hardcover. |
| `spine` | `"round"` | The spine's back: `"round"` or `"flat"`. |

`covers: "limp"` on a hardcover is soft leather instead of boards, as pocket Bibles, prayer books and diaries are bound. It is hinged at the spine as boards are (so open, it lies under the blocks as they do), but it flexes along its length as the closed book swings in the hand, and its edge past the block droops back as the book opens. With `yapp: true` it overhangs the block and folds round its fore-edge, head and foot, the two covers' edges meeting over it shut and relaxing open.

`jacket: true` is printed paper 0.025 off the case, 0.07 short of the boards at head and foot, its flaps (0.3 of a board's width) folded round the fore-edges inside the boards. The cover's art goes on the jacket, whose atlas gains its flaps: `CoverLayout.backFlap` beside the swatch and `frontFlap` at the right, the boards narrowed to half the atlas's height each. `art: { frontFlap, backFlap }` place pictures on them, and `case` wraps the whole jacket, flaps and all. The case under it is the design's plain cloth, showing at the head and foot and inside the boards past the flaps. On a shelf the jacket's spine shows.

### Paper

| Option | Default | What it is |
| --- | --- | --- |
| `paper` | `"#ffffff"` | The paper's colour. |
| `ink` | `"#2a2824"` | The text's colour. |
| `endpaper` | `"#ffffff"` | The endpapers' stock, printed all over with a small mark in a little of the ink: pasted inside the boards and as the first and last leaves. |
| `stock` | `"paper"` | `"vellum"`: prepared skin, as medieval manuscripts are written on. |
| `showThrough` | 0 | 0 to 1: thin paper, as a Bible's or a dictionary's India paper is, each page's other side faintly visible through it, mirrored as it lies behind. |

Vellum leaves bend less on their way over (down to 0.72 of a page's bend half way, lying on their stack at rest) and curl half as much under the hand. They are warm where the light comes through, a little translucent and cockled in slow waves, in their shape as well as their shading: the leaves on top of the stacks and those turning rise off the stack in waves of their own. Book Studio's Vellum leaves feel gives it the motion to match.

### Edges and details

| Option | Default | What it is |
| --- | --- | --- |
| `edges` | `"plain"` | `"gilt"` in `edgeColor`, dark but for its glints of the key light; `"sprayed"` in `edgeColor` over the paper's grain; or `"deckled"`, rough-cut and uneven. |
| `edgeColor` | `"#c9a24a"` | The gilt's or the spray's colour. |
| `ribbon` | `null` | A ribbon bookmark: a colour, or an array of up to three. |
| `ribbonPages` | `[]` | The page each ribbon marks, counted as `page` is, or null for the page the book is open at (the default). |
| `headbands` | `null` | A colour: a bead of thread in that colour and a pale one at the head and foot of the spine. On a thread-bound book, its thread's colour. |
| `thumbIndex` | `false` | `true`, or up to 26 labels of up to four letters or digits. |
| `thumbPages` | `[]` | Each thumb-index section's first page, counted as `page` is. |
| `corners` | `"square"` | `"round"`: the leaves', the blocks' and the boards' fore-edge corners rounded as a board book's are, along the gutter's curve and the boards' hinges. |

A ribbon runs from the head of the spine down the gutter of the page the book is open at, its tail hanging out of the foot and swinging as the cursor pushes the book. Up to three ribbons, as a lectern Bible or a missal has, each mark a place of their own. Ribbons at one place lie side by side out from the gutter. One marking a page further on lies between its leaves, only its tail showing at the foot, until the book is read to it, where it stays as the book is read past.

A thumb index is half-moon notches stepped down the fore-edge as a dictionary's or a Bible's. Each is cut through every leaf before its section, its floor the section's first page with a tab printed there in the cover's colour, the label in the foil's. `true` gives the alphabet grouped as a dictionary's (`THUMB_LETTERS`). The sections spread evenly through the book unless `thumbPages` gives each one's first page.

### Hardware

| Option | Default | What it is |
| --- | --- | --- |
| `clasps` | 0 | 1 or 2 metal clasps over a hardcover's fore-edge, hinged on the back board and hooked over a catch on the front. Opening, they swing back off it before the boards may move, and shut after them. |
| `bosses` | `false` | Metal corner pieces at each board's corners and a domed boss in its middle. |
| `metal` | `"#b88a45"` | Their colour (brass). |

### Top-bound and right-to-left books

`bound: "top"` binds a book along its top edge, as a notepad or a wall calendar is. `aspect` stays the page as the reader holds it, so 1.4 is a landscape pad.

- It is drawn a quarter turn round: clockwise, in hand about the view's middle, on a shelf about its own while it turns face-out, binding up, standing on its board's long edge.
- Its pages flip upward over the top, and its page images, the text over them and its boards' art go in turned to read upright.
- Drag a page up to turn it on and down to turn it back. ArrowUp (or ArrowRight) turns forward, ArrowDown (or ArrowLeft) back.
- A right-to-left book bound at the top keeps its text right to left but isn't mirrored: it flips upward too.

`dir: "rtl"`, a content field, makes a right-to-left book ([Right to left](#right-to-left)).

## Content

The content fields (`BookContent`) go on `createBook`'s options, on each of a shelf's books, and on `book.setContent({ … })` later.

| Field | What it is |
| --- | --- |
| `title`, `author` | Stamped on the front board and the spine in foil, unless the book has its own cover art. The title is the book's name for screen readers. |
| `pages` | The pages, two to a leaf, from page 1. |
| `reverse` | An accordion's other face, panel by panel: `reverse[i]` is the back of page `i + 1` (blank where it is missing). |
| `pageStyle` | CSS added to every page's stylesheet. |
| `pageSize` | The width pages are laid out at, in CSS pixels (default 528). |
| `fonts` | Web fonts the pages use: `[{ family, url, weight?, style? }]`. |
| `lang` | The text's language (a BCP 47 tag). |
| `dir` | `"ltr"` (default) or `"rtl"`. |
| `coverArt` | The book's own cover ([Covers](#covers)). |

### Pages

`pages` has one entry per page, two to a leaf. Page 1 is the front of the first leaf after the front endpaper. An entry is an HTML string, `{ html }`, `{ text }` for plain text, or nothing for a blank page. The HTML is the book author's, and it is trusted: it is drawn into the page images and put in the page's DOM as given, without sanitizing.

Given pages, the book takes as many leaves as they need (unless `design.leaves` says otherwise), and pages without content are blank paper. Without `pages` at all the engine draws its placeholder pages.

Every page is laid out at `pageSize` CSS pixels across (the height follows the page's proportions) like a printed page:

- a serif (the platform's `ui-serif`, else its default);
- margins with a narrower gutter;
- a running head: the author on versos, the title on rectos, none over a page that opens with a heading;
- the page number at the foot toward the fore-edge.

`pageStyle` adds CSS: `.b3-page`, `.b3-body`, `.b3-head`, `.b3-folio`, and your content's own selectors.

### Paginating

`paginateAsync(html, options)` splits a long text into pages. Pass it the same `pageSize`, `style` (the book's `pageStyle`), `lang`, `dir` and the design's `aspect` (the type block follows the page's proportions).

- It waits for the document's fonts (`document.fonts.ready`) and fetches and decodes every `<img>` as the page images draw it.
- It lays blocks into the type block until one doesn't fit, and splits that one between words. The rest of it carries `class="b3-cont"`, so it isn't indented again.
- It keeps a heading off the foot of a page, and honours `break-before: page | right | left`.
- An image takes its room at the size the page images draw it: its natural size under the pages' `max-width: 100%; height: auto`, unless its attributes or your CSS size it. One that can't be fetched takes none, as it is left out of the page.
- The pages come back with your HTML as written.

`paginate()` is the same, synchronous. It measures at once, before any image has loaded. Give it text that has loaded its fonts (`await document.fonts.ready`) and images with `width` and `height` attributes. An `<img>` without a size counts as no height, and the text after it runs off the page.

Lines are justified and hyphenated automatically (`hyphens: auto`) in the book's `lang` (the document's `<html lang>` by default, else English), in the page images and in the paginator alike, so pass it the same `lang` too.

### Fonts and images

Pages are drawn as images, which can't reach the document's web fonts or images. System fonts need nothing. A web font goes in `fonts: [{ family, url }]`: it is fetched and embedded (same origin or CORS). `<img>` sources are fetched and embedded the same way. An image that can't be fetched, or doesn't decode, is left out of the page, so it draws no broken-image icon.

### Right to left

`dir: "rtl"` makes a right-to-left book (Arabic, Hebrew, Persian, Urdu), on a book or a shelf's book. It is bound on the right and turns from left to right, so page 1 is on the left of its spread with the rectos. A drag from left to right, ArrowLeft or a swipe toward the right turns forward; on a phone read mode swipes the other way. The closed book opens from the left, and the pages' margins, running heads, folios and fore-edges are mirrored.

Its pages' text is set `dir="rtl"`, as are the article beside the canvas and its live region. Pass `paginateAsync()` the same `dir`. With `break-before: right`, a right-to-left book's right-hand page is a verso; `recto` and `verso` say which you mean either way. A shelf can mix the two: its right-to-left books stand in the row as the others do, their spines lettered to read the same way.

### Commentary pages

`commentaryPage({ main, inner, outer }, options)` returns one page's HTML set as a classic page of the Talmud is: the main text in a block at the head of the page's middle (`share` of the type block's width, half by default), and the two commentaries in smaller type either side of it (`inner` toward the gutter, `outer` toward the fore-edge), each running on beneath it across its half of the page.

```ts
pages: [commentaryPage({ main: "<p>In the beginning…</p>", inner: "<p><b>John 1:1.</b> In the beginning was the Word…</p>", outer: "<p>…</p>" }, { page: 2 })];
```

- It measures the main text once, as `paginate()` measures, so call it in the browser once the fonts are in.
- Each commentary's column gets a float as tall as the main text on its side, so the commentary flows beside it and then under it.
- Give it the page it is for (`page`, from 1, which side its gutter is on) and the book's `pageSize`, `style`, `lang`, `dir` (right to left, the gutter and the columns mirror) and `aspect`. `gap` is the space between the blocks (default 10 CSS pixels, scaled with `pageSize`).
- Its type is `.b3-commentary-main` and `.b3-commentary-gloss` (`.b3-commentary-left`, `.b3-commentary-right`) at no specificity, so `pageStyle` restyles it.
- A commentary longer than the page runs off its foot.

Book Studio's Book section opens a sample (`?commentary`, in Hebrew with `?rtl`): Genesis 1 with passages bearing on it, from the King James Version or the Hebrew.

### Gold on the pages

Anything a page paints with `var(--gold)` is laid as burnished gold, as an illuminated manuscript's initials and borders are. That covers a fill, a stroke, a text or background colour, a border or a gradient, in the page's HTML or in `pageStyle`.

```ts
pages: [`<p><svg width="40" height="40"><rect width="40" height="40" style="fill: var(--gold)"/></svg>In principio…</p>`];
```

The gold is a metal, dark but for the room it mirrors. It glints where the page's bend or the pointer's light turns the key light or the spot toward the eye, and its edges stand up a little as gold on raised gesso does. A partly transparent gold (`opacity`, an `rgba` over it) is that much gold. Pages without it are drawn as before and cost nothing more. `--gold` is the engine's: a page shouldn't set it. How it is drawn: [ARCHITECTURE.md](ARCHITECTURE.md#gold).

## Covers

A book's case is drawn from an atlas 1.5 times as wide as it is high, laid out as the case opened flat and seen from outside, in units of its height:

| Region | Span |
| --- | --- |
| The foil swatch | `[0, 0.05)` |
| The back board (its fore-edge on the left) | `[0.05, 0.7)` |
| The spine (head up) | `[0.7, 0.85)` |
| The front board | `[0.85, 1.5)` |

Each board's region is its whole outside, from the spine joint to the fore-edge and from square to square. The spine's is its whole round, whatever the book's thickness: draw spine art at the spine's own proportions (`layout.spineAspect`, its width over its height) and it is squeezed into the strip. Spine lettering conventionally runs from head to foot with the letters' tops toward the front board. The swatch is the colours foil takes as the board turns and moves in view (its middle faces the viewer): a gradient of one metal for gold or copper foil, a rainbow for holographic foil (with `foilSilver: 1`).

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

The passes start as follows: `art` as the design's `cover` colour with a gold-like swatch made from its `accent`; `foil` and `gloss` black (none); `emboss` mid-grey (flat). Foil is pressed in a little wherever it is. Without `art` or `draw`, a book is its design's colour with its `title` and `author` stamped in foil (untitled, a made-up title). A right-to-left book's art is mirrored for it.

`draw(g, pass, layout)` runs for each pass (`"art"`, `"foil"`, `"gloss"`, `"emboss"`) with the context already scaled to the layout (gloss and emboss are kept at half size). `layout` gives the regions as pixel rectangles (`swatch`, `back`, `spine`, `front`), `spineAspect` and the design's `cover` and `accent`. Helpers:

- `onSpine(g, layout, (across) => …)` turns the context to write down the spine in its own proportions.
- `onBoard(g, layout, "front", (width) => …)` draws a board in its own proportions (`layout.boardAspect`, its width over its height: 0.65 for the reference's page, which fills its region as it is). Another shape's board is squeezed or stretched across into its region, and placed sources are fitted to the board's own proportions.
- `metalSwatch(g, layout.swatch, colour)` paints a metal's swatch.

`material` (`CoverMaterial`) sets what the case is made of:

| Field | What it sets |
| --- | --- |
| `grain` | `"cloth"` (default), `"board"` for paper over board, `"paper"` or `"none"`, each with its own cloth defaults. |
| `shininess`, `reflectiveness` | The case's highlight. |
| `grainBump`, `embossBump` | How much the grain and the emboss raise it. |
| `foilSpecular` (negative dulls it), `foilDetail` (how fast its colour sweeps the swatch), `foilOpacity`, `foilOffset`, `foilSilver` | The foil. |
| `glossOpacity`, `glossSpecular`, `glitter` | Varnish and glitter. |
| `clothGloss`, `clothSheen`, `clothWeave`, `clothFibre`, `clothSheenRoughness`, `clothWrap` | The bare cloth. |

`coverMaterial(partial)` gives a material with every value it leaves out at its default (`coverMaterial()` is the default material). A shelf's books take `coverArt` too. Images given as URLs must be same-origin or served with CORS.

### Placed sources

A source can be placed rather than stretched, anywhere a source goes, moving or not: `{ source, fit, x, y }`. `fit` is `"fill"` (the default), `"cover"` (filling the region at the source's own proportions, cropped) or `"contain"` (whole, the cloth round it). `x` and `y` (0 to 1, 0.5 by default) say where it sits, as CSS's `object-fit` and `object-position` do. Beside the four parts, `case` is the back board, the spine and the front board as one, the swatch left as it is: `art: { case: { source: file, fit: "cover", y: 0.3 } }` wraps a picture round the book.

### Moving covers

A video or an animated image plays on the case when it is a cover's `art`, over the whole atlas or as any of its parts: a `<video>`, or a URL, `Blob` or `File` of a video (MP4, QuickTime, WebM) or of an animated GIF, WebP, PNG (APNG) or AVIF. A photo or a clip from a file input goes straight on:

```ts
input.onchange = () => book.setContent({ title: "Summer", coverArt: { art: { front: { source: input.files![0], fit: "cover" } } } });
```

- It plays muted and looped while the book is on screen and shut: the book in hand at the clip's own rate up to 30 frames a second, a shelf's other books on screen their spines only, 10 a second, holding still while the row moves.
- Nothing plays off screen, while the book in hand is open or while the page is hidden. With reduced motion it shows its first frame, and so does a cover with `animate: false`.
- A `<video>` you pass is yours to play and pause: its frames show as they come.
- The frame loop draws only as often as frames change. Each new frame redraws only the moving regions (with `draw`'s art over them) and uploads that strip, read back and mipmapped in a worker. A book whose covers don't move loads none of this (it is a chunk of its own).
- Videos play in the browser's own `<video>`. Animated images decode with WebCodecs' `ImageDecoder` (Chrome, Edge and Firefox); without it, as in Safari, an animated image shows its first frame.
- A Blob's kind is read from its type or its first bytes, a URL's from its extension (`.mp4`, `.m4v`, `.mov`, `.webm`, `.ogv`; `.gif`, `.apng`, `.webp`, `.avif`), so give an animated PNG as a Blob or name it `.apng`.
- A frame is stretched over its region as an image is. `foil`, `gloss` and `emboss` take videos and animated images too, as their first frame. `draw`'s art goes over moving art every frame, as it does over a still.

What a moving cover costs: [PERFORMANCE.md](PERFORMANCE.md#moving-covers).

## Interaction and accessibility

| Input | What it does |
| --- | --- |
| Click, Enter | Opens a closed book (on a shelf, a click on the face-out book). A click on a spine takes that book. |
| Escape | Closes the book (or folds an accordion's strip back in). |
| Drag a page, click, ← and →, Page Up and Page Down | Turns a page. A right-to-left book turns forward with ArrowLeft, a top-bound one with ArrowUp (or ArrowRight). |
| Home, End | The first and last pages. |
| Drag the closed book | Turns it over in the hand (a book on its own). |
| Hover, flick the fore-edge | Lifts a bunch of leaves there, and sends them over. |
| ← and →, a drag, a sideways wheel | Steps along a shelf while the book in hand is shut. |
| A letter or digit, a click on a notch | Goes to that thumb-index section, opening a shut book at it. |
| Alt (Option) | The text over the pages takes the pointer, to select it. |

With reduced motion turned on, opening and turning land at once instead of swinging over, and moving covers show their first frame.

The canvas is labelled for screen readers with the title and where it is open ("Built to Last, book. Open at pages 12–13 of 240."), and described (`aria-describedby`) with how to work it. Next to it, visually hidden, is the open spread as real HTML: an `<article>` with the title as its heading and each page's content in a region labelled "Page N", the same HTML its image was drawn from. Screen readers read it, and find-in-page and copy reach it; read mode uses it too.

A polite live region announces a turn once it has settled ("Pages 12–13 of 240", "Opened at page 1 of 240", "Closed", on a shelf "Moby-Dick, 1 of 11"). A jump, or an arrow key held down, is announced once, at its end. The canvas shows a focus ring for keyboard focus (`:focus-visible`; your own outline rules win).

While the open book is at rest, the spread's text also lies over the 3D pages, transparent, so it can be selected and copied and the browser's find lands on the page. It has the page images' own layout, each word placed where the engine draws it. Chinese, Japanese and Thai, written without spaces, are cut into words with `Intl.Segmenter` in the text's `lang`.

- A press on the page still turns it. Hold Alt (Option on a Mac) and the text takes the pointer instead: drag to select, double-click a word, triple-click a paragraph.
- The text hides while anything moves and comes back when it rests, a selection with it.
- It is hidden from screen readers (`aria-hidden`), which read the article beside the canvas.
- Touch doesn't select it.

## Events

| Option | Called |
| --- | --- |
| `onPage(page)` | When the open page changes (leaves on the left). On a shelf, the book in hand's. |
| `onOpen(open)` | When the book (or the shelf's book in hand) starts to open (`true`) or close. |
| `onClick()` | For a click or tap on the closed book (not a drag that turns it) and for Enter on it, whether or not it opens. A book that doesn't open can be a link. |
| `onSelect(index)` | On a shelf, when another book is picked. |

## Read mode

On a phone (a coarse pointer under 700 px wide, or `readMode: true`) the open book reads one page at a time. Swipe between the two pages, pinch to zoom, and hold a page or swipe on past the edge to turn it. A top-bound book's pages are one above the other: swipe up and down. `readMode: false` turns it off, and `setReadMode(on)` switches it later.

## Sound

Sound is off unless asked for. `sound: true` (on `createBook` or `createShelf`, or later `setSound(true)`) gives the book a voice made in the browser with Web Audio, no recordings:

- a soft paper rustle while a leaf moves, louder and brighter the faster it turns;
- a light settle as it lands on its stack;
- a riffle as leaves turning together go over, a tick a leaf;
- a muted thump as the front board lands open or the boards shut.

Browsers only let audio start from a gesture, so it starts at the first press or key after it is turned on. It is suspended while the page is hidden, and kept quiet.

## Snapshots

`await book.snapshot({ width: 360, type: "image/webp" })` (and `shelf.snapshot()`) resolves to a Blob of the next frame, drawn as usual (a book at rest draws one more). It is copied in that frame's own task, since neither build keeps a frame's pixels once it is shown, so a copy made later reads blank.

- It is transparent where the page behind the canvas shows through, and a moving cover is caught at the frame it is on.
- `width` (at most the canvas's own, in device pixels) keeps the canvas's proportions. `type` and `quality` are as `canvas.toBlob` takes them (default `image/png`).
- Nothing runs until it is called. It rejects if the book is destroyed first or the GPU fails.
- In Chromium at 1280 by 800 and DPR 2 the copy inside the frame takes about 0.1 ms. A 360-wide WebP arrives 11 to 15 ms after the call on WebGPU and 29 to 73 ms on WebGL (the extra frame and the encoding), a full-size PNG in about 95 ms and 110 to 310 ms.

## Browser support

- **WebGPU** is used when the browser has a usable adapter (`backend: "auto"`).
- **WebGL 2** is the fallback, a build of the same code. It carries naga's WGSL-to-GLSL translator and only loads where WebGPU isn't available. `backend: "webgl"` forces it.
- **Safari and WebKit.** Animated cover images show their first frame (there is no WebCodecs `ImageDecoder`). WebKit decodes a large picture inside a page image only once that image is first drawn, so a page with pictures is drawn once, small, and given 150 ms first. Safari's WebGPU waits on the GPU to copy a page into the store (8 to 13 ms a page), so after two slow copies in a row the pages go in as pixels.
- **Firefox** decodes animated cover images with WebCodecs, as Chrome and Edge do.

How each of these is handled inside: [ARCHITECTURE.md](ARCHITECTURE.md#pages-as-images).

## Performance and sizes

The engine's two builds, gzipped:

| Build | main wasm (gzip) | JS glue and chunk loader (gzip) | chunks (gzip): shelf, spin, read, binding, details, thumbs, metal, scroll, strip, rounded blocks (shared) |
| --- | --- | --- | --- |
| WebGPU | 119 KB | 16 + 1.6 KB | 5.4, 2.5, 3.1, 9.1, 4.6, 6.7, 3.4, 2.1, 6.3, 3.6 KB |
| WebGL 2 fallback | 758 KB | 15 + 1.6 KB | 5.4, 2.2, 3.2, 9.1, 4.6, 6.7, 3.4, 2.1, 6.3, 3.6 KB |

- An open book needs only the main module, and a book downloads only the parts it draws ([the engine's parts](ARCHITECTURE.md#the-engines-parts)).
- The book draws only while something moves.
- Every rule of the motion is per 60 Hz frame, so the feel holds at any refresh rate.

Where the memory goes (the GPU targets and stores on a desktop and a phone), what each kind of book downloads, very large books, moving covers, and the options left open with what each would save: [PERFORMANCE.md](PERFORMANCE.md).

## Book Studio

Book Studio (`apps/studio`) shows a book and a panel of knobs for everything above.

```sh
pnpm dev          # Book Studio on http://localhost:5190
```

It shows a book (open, or closed with **Open** to open it) and a panel in sections, each opening with presets of its own. A preset's tile is lit while its knobs are as it set them, and marked with a dot once one is turned since. The sections:

- **Whole book**: a feel, a cover and a paper together.
- **Famous books**: whole books with pages, a cover and a design of their own, loaded when picked ([below](#famous-books)).
- **Cover**: a picture of your own, its colours, and its material: grain, highlight, foil, varnish, glitter and cloth.
- **Book**: its pages, size, shape and paper.
- **Page feel**: motion and curl with presets of their own, bend, drag, the thin side near either end, the lean toward the cursor.
- **Scene**: the dark theme and sound.
- **Share and reset**.

Every edit goes into an undo history. Undo and redo sit at the left of the panel's title bar (or ⌘Z and ⇧⌘Z, Ctrl+Z and Ctrl+Y, wherever no text is being typed), beside the list of versions. Each version has a thumbnail (the book as it showed once that change had drawn, from `book.snapshot()`, cropped to the book) and how long ago it was; go back to any of them, or clear. A slider's drag is one version, and a cover's earlier pictures stay in IndexedDB while a version refers to them.

Every knob has an **i** button that opens a line on what it does and what changes as it moves (**explain knobs** opens them all). A knob that does nothing where you are (on a zine, or in read mode on a phone) is hidden.

A cover picture is a photo (JPEG, PNG, WebP, AVIF), an animated image (GIF, animated WebP or AVIF) or a video (MP4, WebM), chosen or dropped anywhere on the page. A photo fills the front board or the whole case, cropped or whole and placed where you like. A moving picture is handed to the engine as the file itself. The title can be stamped over it in foil and it can be varnished. It is kept in the browser's IndexedDB, and on the shelf it is the cover of the book in hand.

The book is the first four chapters of *Alice's Adventures in Wonderland* (public domain), split into pages by `paginate()` after a few pages of front matter (a blank leaf, the half-title, an epigraph). It opens at its title page, four leaves in (the shelf's books open there too). **demo text** in the panel's Book folder switches back to the engine's placeholder pages.

Its cover and the shelf's are Book Studio's own, one series drawn on the canvas at run time (`apps/studio/src/covers.ts`): the same spine for every book (rules at head and foot, the title down it, the author's surname, the series number in a lozenge) and a front of its own for each, in foil (gold, silver, red, holographic), ink, blind stamping and varnish on cloth or paper over board.

Your settings are kept in the browser. **Copy code** gives you the `createBook` call for what you see (only the options you changed), and **Copy JSON** every setting.

| Query | What it does |
| --- | --- |
| `?dark` | The dark theme (it opens in the light one). |
| `?backend=webgl` | Forces the WebGL 2 fallback. |
| `?nopanel` | Folds the panel. |
| `?shelf` | A shelf of sample books (or the **Shelf** link). |
| `?rtl` | A short right-to-left book in Arabic instead of the demo. With `?shelf`, two right-to-left books join the shelf. |
| `?read` | Forces the phone's read mode. |
| `?commentary` | The commentary page sample. |

### Famous books

Their files live in `apps/studio/public/` and are fetched only when a book is picked. Their licences are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

**The Holy Quran** (`apps/studio/src/quran/`) is the common 15-line, 604-page Hafs mushaf, right to left. It is Tanzil's Uthmani text, verbatim, and its metadata's page list, so every page begins and ends at the same ayah as the printed one, set in Amiri Quran (its files in `apps/studio/public/quran/`). The studio splits each page's ayat into its 15 justified lines (the longest line as short as it can be, the type as large as that line allows), a sura's start taking a line for its header and one for the basmala. The line breaks are therefore the studio's own; the print's differ. The ornament is drawn as SVG: a floral band round every page, the headers' cartouches, the page numbers' rosettes, hizb, juz' and sajda marks in the margin and the two opening pages' large surround. Its green and gold case is drawn on the canvas.

**The Analects** (`apps/studio/src/analects/`), «論語», is a woodblock-printed, thread-bound book read right to left (`binding: "stab"`). It is Project Gutenberg's text of the 20 books without its modern punctuation (seven characters it lacks filled in from Chinese Wikisource). Each page has nine ruled columns of seventeen characters set top to bottom (`writing-mode: vertical-rl`) in a printed frame, each chapter from the top of a column, each of its ten parts from a new leaf. Every leaf is one sheet folded at the fore-edge, so the frame's centre strip (its fishtail, the title and the leaf's number) is split between the two pages of a leaf. It is set in Noto Serif TC cut down to the book's characters, sewn into indigo paper covers with a title slip.

**Byrne's Euclid** (`apps/studio/src/byrne/`) is Oliver Byrne's 1847 *Elements of Euclid* in which coloured diagrams and symbols are used instead of letters: Book I's definitions, postulates and axioms, Propositions I to XII and XLVI and XLVII.

- It is transcribed page by page from scans of the 1847 printing (`book1.ts`: each page's text as printed, long s and all, and its plates as geometry, in hundredths of the measure).
- Every plate and every coloured shape in the text is drawn as SVG from that geometry (`render.ts`: a lone line a level bar, a sum of lines one bar of their colours, any other part a small copy of the plate's in its orientation, Byrne's signs drawn).
- Each page is on its own side of the spread after the half-title and the title page, set in Libre Caslon Text with a long s added, enunciations opening with an ornamented initial, in a cloth quarto stamped blind and gilt.

**The Très Riches Heures** (`apps/studio/src/hours/`) is a Book of Hours after the Duke of Berry's.

- The calendar's twelve miniatures by the Limbourg brothers and their successors (photographs in the public domain, `public/hours/`), each on a verso facing its month's page (a painted KL, the dominical letters and the Roman days).
- Then the Gospel lesson (John 1:1–14) and the Hours of the Virgin, Matins, Lauds, Vespers and Compline, in a selection of their psalms, hymns, versicles and responses (the Clementine Vulgate and Newman's *Hymni Ecclesiae*, `text.ts`).
- Two columns of Texturina on vellum, rubrics in red, each verse opening with a champ initial and its last line closed with a filler.
- Each Hour opens with a painted initial in a full border of ivy rinceaux. Its other pages of text have a bar border beside the outer column and sprays of ivy off its head and foot (the calendar's too).
- All of it is drawn as SVG and laid in burnished gold (`var(--gold)`), in a crimson velvet binding with gilt edges.

**The Dresden Codex** (`apps/studio/src/dresden/`) is the Maya screenfold of about 1200–1250, bound as an accordion (`binding: "accordion"`) between wooden boards. Turning reads the obverse as the strip runs, Förstemann's pages 1–24 then 46–60. **Pull out** (or turning on past the last page) lays the strip out flat as a frieze between its boards, 39 panels, to drag along and zoom. **Turn over** turns it to its reverse, each page's back in its place (61–74 then 25–45 read from the far end) with its four unpainted backs. Each page is the leaf as SLUB Dresden photographed it (public domain, `public/dresden/`).

## Building from source

You need Node 20.19+, [pnpm](https://pnpm.io), and Rust with:

- the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`);
- `wasm-bindgen-cli` 0.2.130 (`cargo install wasm-bindgen-cli --version 0.2.130`);
- `wasm-split-cli` (`cargo install wasm_split_cli_support --version 0.2.5 --features build-binary --locked`);
- `wasm-opt` (binaryen).

```sh
pnpm install
pnpm build:wasm   # both engine builds into packages/core/wasm/
pnpm dev          # Book Studio on http://localhost:5190
pnpm build        # the engine's builds, then every package's (@books3d/core, Book Studio)
```

To draw a still without a browser (Metal, Vulkan or DX12):

```sh
cargo run -p books3d-engine --example still -- out.png [rest|drag|release|turn|jump|closed|peek|opening|closing|spin|shelf] [seconds] [dark] [page=N] [zine] [rtl] [aspect=X]
```

### Layout

```
crates/books3d-sim/      the page physics: no GPU, no platform code (cargo test runs it)
crates/books3d-engine/   the renderer and stage on wgpu: camera, the book's pose, lights, picking, meshes
crates/books3d-web/      wasm-bindgen bindings; build-web.sh builds WebGPU and WebGL 2 packages
packages/core/           @books3d/core: createBook, the page side (input, frame loop, fallback, page images, what screen readers get, paginate)
apps/studio/             Book Studio (Vite + Tweakpane)
```

The engine is Rust on wgpu, which compiles to WebGPU in browsers, a WebGL 2 build of the same code for browsers without WebGPU, and Metal, Vulkan or DX12 for native apps. More in [ARCHITECTURE.md](ARCHITECTURE.md#layout).

### Checks

```sh
pnpm check        # format, lint, typecheck, knip, dependency-cruiser, the Rust crates' notices, tests
pnpm check:rust   # rustfmt, taplo, typos, crate layering, cargo shear, cargo deny, tests, clippy (workspace and both wasm builds)
pnpm build && pnpm pack:check   # what @books3d/core would publish, with publint and attw (publishes nothing)
pnpm notices      # regenerate THIRD_PARTY_NOTICES.md after a Cargo.lock change
```

The module boundaries are dependency-cruiser's (`.dependency-cruiser.cjs`: no cycles, the package never imports the studio, the studio uses only the public entry point) and, for the crates, `scripts/check-rust-layers.mjs` (the physics depends on none of our crates and nothing GPU or platform; the engine on the physics; the web host on both). CI (`.github/workflows/ci.yml`) runs all of it on every push and pull request. `build-web.sh` fails if a module grows past its budget ([size budgets](ARCHITECTURE.md#size-budgets)).

## Next

- A gathered bunch's top leaf staying live as it is flicked (twisting with its own drag curl as the bunch turns); for now the whole bunch turns as one block.
- Live DOM on pages (links, form controls), drawn again when it changes.
- Page images drawn off the main thread, once a worker can decode an SVG image (none of Chromium, WebKit and Firefox can today).
- `@books3d/element` and `@books3d/react`.
- Native hosts: a C interface, a Swift package and an Android library, as in card3d.
- Vertical text in `paginate()` (Japanese and Chinese set top to bottom, `writing-mode: vertical-rl`), which binds on the right as a right-to-left book does: pages laid out vertically by hand already draw, and select and copy in the text over them.

## Licence and third-party notices

MIT ([LICENSE](LICENSE)). The Rust crates compiled into the engine, and Book Studio's fonts, texts and images, are listed with their licences in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
