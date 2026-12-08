# How books3d works

The engine's internals: how the pages move, how each binding and detail is drawn, how pages and covers get onto the GPU, and how the engine is cut into parts. The public API is in the [README](README.md); what things cost is in [PERFORMANCE.md](PERFORMANCE.md), including where the memory goes (the GPU targets and stores on a desktop and a phone, before and after) and the options left open with what each would save.

- [Layout](#layout)
- [How the pages move](#how-the-pages-move)
- [The shelf](#the-shelf)
- [Reading on a phone](#reading-on-a-phone)
- [Bindings](#bindings)
- [Right to left and page shapes](#right-to-left-and-page-shapes)
- [Details](#details)
- [Pages on the GPU](#pages-on-the-gpu)
- [Covers](#covers)
- [Accessibility](#accessibility)
- [Sound](#sound)
- [Rendering](#rendering)
- [The engine's parts](#the-engines-parts)

## Layout

```
crates/books3d-sim/      the page physics: no GPU, no platform code (cargo test runs it)
crates/books3d-engine/   the renderer and stage on wgpu: camera, the book's pose, lights, picking, meshes
crates/books3d-web/      wasm-bindgen bindings; build-web.sh builds WebGPU and WebGL 2 packages
packages/core/           @books3d/core: createBook, the page side (input, frame loop, fallback, page images, what screen readers get, paginate)
apps/studio/             Book Studio (Vite + Tweakpane)
```

The workspace has the same shape as card3d. The engine is Rust on wgpu, which compiles to:

- WebGPU in browsers;
- a WebGL 2 build of the same code for browsers without WebGPU;
- Metal, Vulkan or DX12 for native apps.

The physics lives in its own crate with no GPU dependency. Every host runs the same numbers, and the feel is unit-tested without a GPU:

- a turn's timing at any frame rate, landing without a bounce and coming to rest exactly within two seconds;
- a page under a resting pointer letting the book sleep;
- leaves never passing each other, the release rule, the drag mapping, curves keeping their length, a pure pose;
- the open and close timeline at 30, 60 and 144 Hz, and opening well in from the endpapers with the front leaves riffling over at 30, 60 and 144 Hz;
- the hinge's gain, the follow spring never overshooting, the book rolling with a leaf in flight while the pages at rest keep their place;
- a closed book drawing nothing while idle, a fling's travel at any frame rate, flaps that open one way and close after, the flap step being exact;
- a chunk's landing time at any frame rate and its leaves staying hidden while it turns, gathering at the edge and flicking through;
- the shelf's face-out book in the row and its parted neighbours;
- opening from the shelf (forward, centred, then open) and closing back into the row without a jump at 30, 60 and 144 Hz;
- steps that never overshoot at 30, 60 and 144 Hz and queue one per 150 ms;
- a drag that moves the row one to one and takes the next book past 0.55, a touch's axis lock, a fling's three books and the glide to rest;
- the row's ends staying on screen, the wheel ladder and its inertia, the hint and the hovered spine;
- read mode's snap with its look-ahead, rubber banding and pinch limits;
- a zine's level spread, fanned reveal and cover taps.

Every rule is per 60 Hz frame, applied through `60·dt`, with slow frames split into 60 Hz steps, so the feel holds at any refresh rate.

## How the pages move

### No cloth

Six leaves around the reading position are live; the rest of the book is two blocks, one either side. Each live leaf has one number, its angle at the spine (0 lying right, π lying left), driven by a damped spring toward the side it belongs on. The spring is gentle far away and heavily damped over the last 54°, so the leaf lands without bouncing.

Over those last degrees it keeps at least 0.006 rad a frame toward its stack and lands on it exactly. The spring alone would leave it creeping the last few for seconds after its shape had stopped changing, and the book drawing all that while; now it stops about two seconds after a turn begins.

When several leaves are in the air they move at a steady pace instead (0.18 rad a frame). Each eases to it, a fifth of the difference a frame, and keeps it until it lands. So a leaf already on its way speeds up smoothly as others join it and never slows back down when they land.

A leaf never passes the one above it. A turn that would take a leaf still in the air out of the six waits for it to land, so a held arrow key turns pages as fast as they clear the window, and stops when it is let go.

### An analytic shape

Each frame a leaf's shape across the page is a curve of its tangent angle, θ(u), whose sweep follows the eased angle: the page rolls out of the gutter while its outer part stays almost flat. The curve is integrated into 33 points at equal arclength along an offset of its centre line, so every leaf keeps its length and neighbours nest instead of crossing. The blocks and the boards under them come from the same curve.

### The drag

A press takes the top leaf of that side (or the one in the air heading that way). Dragging maps the pointer's travel to an angle (73% of the view's width is half a turn), followed at 60% per frame and smoothed again for drawing. Let go: any move of 5 px or more toward the turn commits it, anything else falls back, and the leaf starts from rest either way. A press while leaves are flying brakes them; let go as a click, a riffle eases back to its pace.

### The curl

While a page is held, hovered or flying, the vertex shader rolls it about a line near the fore-edge, lifting only away from the stack, tilted with where you hold it.

Let go, it flies on with the roll your hand gave it. The hand's roll, twist and span blend into the flight's over 0.3 s, it keeps the twist of where it was held, and the pointer still over it doesn't take it for a hover until it has landed.

No leaf in the air is hovered. The hover waits for the leaf that comes to rest on top, a hovered leaf that sets off hands the hover's roll to its flight's over the same 0.3 s, and a page turned by a click flies as one turned by a key.

### Leaning with the cursor

The book rolls toward the page under the cursor, by a fifth of the book with the cursor beside the spine (exactly on it counts as the right), fading out by mid-page, and near an edge a little further that way while it has room. The whole book turns with it while the leaves and blocks curl back against the turn, so the fore-edges stay put and the gutter rolls. Crossing the spine flips it, cross-faded over 400 ms from where the roll is, eased at 7/s. The cursor's last place holds when it leaves the view.

### The binding

The closed book is the same stack of leaves lying flat between two boards and a rounded spine. Each board bends at the spine through a five-bone hinge whose bones turn by 0.8 of the one before, so a root angle α swings the board 3.36α in all. The joint is short (0.7 units), the rest of the board rigid.

The endpapers are one light stock printed all over with a small lozenge in a little of the ink (25 across a page, 15 up it, in half-dropped rows). They are pasted inside the boards, lit like paper and catching a little bounced light as the front board swings over, and are the first and last leaves, which turn onto the block in the gutter.

### Opening and closing

Two tweens: the boards over 980 ms (easing in, t²) and, from the moment they are halfway, the pages over 900 ms (`t^2.4 / (t^2.4 + (1−t)^1.1)`, slow out of the gutter).

The front board takes a 56° root swing (188°) at the first page. As reading goes on the swing passes to the back board, and the whole page frame (the leaves, the blocks and the boards) turns half a turn over the book. It turns directly with the reading as drawn (the leaves left of the live ones and each live leaf's share of its turn) plus the cursor's push, the leaves and blocks curling back by the same amount. So the book rolls rigidly with a leaf in flight while the pages at rest keep their place.

Open, the book stands forward at the look-inside plane, a tenth larger than life, leaning back 22° and nodding between 12° and 34° with the mouse's height. The pages show from a quarter of the way in, leaf by leaf 90 ms apart.

A book opened more than three leaves in shows its endpapers first. As the pages start to open, the leaves before its place turn over together as one chunk (below), so it lands there about 1.6 s after the boards start to swing, as the reference's look-inside riffles through its front matter to the title page.

Closing runs both tweens back at once, easing out, with each frame's step capped at 34 ms.

### The closed book

Each half of the block follows its board through the same spring (at 70% while closed) and bends more the further it swings. Hovering the closed book lifts the front board 5° at the root.

**Turning it in the hand.** Dragging the closed book turns it: 0.0084 rad per pixel for a mouse, yaw across and pitch up and down; a finger only turns it, after a 10 px sideways move. Upside down, sideways drags are mirrored so the book still follows the hand. Let go and it carries on at the pointer's speed over its last 100 ms (capped at 0.42 rad a frame), slowing 5% a frame. Left upside down, it rights itself after 2 s, over 5 s.

**Flapping boards.** The book's angular velocity, smoothed at 11/s, sets a target for the front board (0.0592 × its average, capped at 28° at the root) and 1.5× that the other way for the back. Each board follows with the exact step of a critically damped spring (ω₀ = 40), opening one way only and never past 80°.

### Many leaves at once

A jump of more than three leaves turns as one chunk: a block of those leaves posed with the same curve as a single leaf at its angle, lifted 7° at the spine while it goes. It starts after 120 ms and takes 700 ms plus 45 ms per doubling of the count (at most 1.1 s), quick through the middle. Meanwhile the reading position slides through it a fraction of a leaf at a time, so the whole book rolls as it goes, and the live leaves inside it are hidden.

Hovering a block's fore-edge (the thin band of page edges) gathers the leaves from the reading position to the one under the pointer and lifts them 16°. A flick over 0.7 px/ms or a click sends them over; leaving the edge for 90 ms lets them down.

## The shelf

The books stand spine-out in one row across the view, at the reference's planes: the row at z −51.75, its books 2 units behind it, the selected book 8 in front of it, turned face-out in its place (a quarter turn by its share of the turn to the power 1.6, no lean). They are packed by their spines' own widths 0.9375 apart, and the row parts around a turned book by half the difference between its spine and a 15.129-wide cover slot each side.

**The turn is shared.** While the row is dragged, gliding or hinted, each book's share is a smoothstep of how near it is to the place passing the selection's spot (eased over 0.12 s, up to 0.36 s early in a glide). Otherwise it goes to the selected book (0.2 s). The shares are kept adding up to one, so one book turns in as its neighbour turns out.

**The row's motion.** The row follows its target critically damped:

- while dragged, hinted or under a wheel gesture, with a 0.06 s smooth follow;
- after a release or a click, on a quintic from where and how fast it was (0.3 s plus up to 0.6 s for the distance as a share of the row's length on screen, sooner if it is already heading there);
- after a key step, with a 0.26 s smooth follow, so nothing overshoots;
- only where an end of the row holds it does it spring (ω 2/0.26, damping 0.62).

Its ends stay on screen (in by at most an end spine and 2 units), so near an end the selection isn't centred, and a row narrower than the view stands in the middle.

**Input.** A mouse or touch drag (a touch once an 8 px move has settled that it is sideways) moves the row one to one (a book costs at least 56 px), taking the next book at 0.55 of the way to it. A release adds 0.15 s of a fling over 250 px/s (three books at most), takes the books past half way (a first one past a quarter) and glides.

A sideways wheel or trackpad gesture moves the row through each book's cost on a ladder (115 px a book rising to 1200, easing to 600; it comes back down over 0.6 s when the gesture slows), eased within the step, taking the book at its end. A reversal gives the last one back, and a trackpad's dying inertia ends the gesture. Keys queue up to three steps, taken one per 150 ms (a held key's repeats only while none wait).

A hovered spine comes 3.78 toward the camera (10/s), and the books tilt a quarter as much as a single book after the mouse; the face-out book is otherwise still. A hint nudges the row 0.42 of the way to a neighbour and back over 1.1 s. Behind the shelf the wall that catches the shadow stands 15.75 further back with its shadow half as dark.

**Opening from the shelf.** The row's height is the reference's at 1280 × 800 (it seats its row by the page around it). The selected book opens from its place in the row, which stays where it is behind the open book:

1. The book comes 4.25 forward (to z −39.5, over 650 ms, eased in and out) while the row eases (0.26 s, no spring) to put it in the middle of the view, its ends letting go (a book near an end isn't centred otherwise).
2. Only then do the boards swing. The book travels to the open pose with the boards' swing itself (t², 980 ms).

Shut, it is back in its place in the row about half a second after the close, still forward, while the row eases back to where its ends hold it. 1.88 s after the close it steps back into the row (650 ms), or at once if another book is taken or it was shut before its boards swung.

## Reading on a phone

Open, the view zooms so a page fills the screen's width (at most 3×) and centres one page. A finger pans between them, giving at 0.28 past the ends. Let go and it springs (stiffness 140, damping ratio 0.75, per axis) to the nearer page, looking 0.18 s ahead along the finger's speed. Two fingers zoom from half to twice the fit, giving at 0.35 past either.

A finger held 300 ms without moving more than 8 px, or one swiping sideways past 8 px when the pan is already at that end, is handed to the page as a drag (a half turn over 1.46 screen widths). A tap turns toward its half. The page in view pushes the book as the cursor does on a desktop.

## Bindings

### Paperbacks

A paperback is the hardcover's page system with its boards left out. The boards still move in the physics (they bound the spread for picking and read mode) but aren't drawn, and its first and last leaves are its cover, their outer faces showing the front and back of the cover art as a zine's do.

The cover is a leaf like any other, live near the reading position and in a block elsewhere, so it opens, turns and is dragged with the leaf model, only stiffer: its curve's sweep is 0.45 of a page's and its drag and flight curl 0.4. The spine (in the `binding` chunk) is the cover glued across the back of the block between the two covers' folds, 0.05 thick, rounding out 0.06.

Its covers' outer faces are coated card printed as a hardcover's case is (the book's uniform marks a paperback, −1 where a zine's raw paper is 1). The page shader takes the cover store's foil (the art's alpha, its colour from the swatch by the surface's turn and its place in view, silver foil keeping the swatch's colours where it glints in the key light), its gloss (varnish shines sharper and white, smoothing the paper's grain under it) and its emboss (shallow: 0.3 of the board's bump). It uses the same helpers the board shader now uses (`cover_masks`, `foil_swatch`).

### Spirals

A spiral book poses itself as any book does. Then its rules (`books3d_sim::SPIRAL`, in the `binding` chunk) lay its live leaves, its blocks and a chunk turning together out rigidly. A leaf turned `a` has its hole on a coil of the stack's half thickness plus 0.3, round the coil's middle, starting 0.35 inside the wire. Its level goes from its place on the right to its place on the left (and, folding, on round to behind the right-hand stack). The page frame's turn with the reading is taken off the leaves' directions, so the spread lies level.

The fold eases at 0.12 of the way a frame (`fdt`), and a leaf lying left goes round with it by the eighth power of how far over it is. The coil is a three-sided wire 0.04 thick, a loop each 0.55. Board covers are 0.12 card over the first and last leaves wherever they lie.

### Board books

A board book's rules (`books3d_sim::BOARDS`) lay its leaves out as a spiral's turn round the spine itself (no coil, no gap, no fold), with no curl. Its boards turn rigidly with the blocks they hold, the front one coming round under the left-hand stack. The whole spread is turned back by the page frame's turn about the frame's origin, so the leaves keep their spacing, a leaf's share of the block apart. Each leaf in the air has its fore-edge, head and foot drawn (from the `binding` chunk) as thick as that share, in the paper's colour a little darker.

Its leaves' fore-edge corners are rounded (1 unit across, and up the page by the book's stretch, so they are round as drawn whatever its shape), its boards' about the same centres, further by their overhang and square. The leaf grid's points past the arc are moved onto it (a grid the `binding` part makes, written over the square one while a board book is in hand), so a page's image is cut to the same outline. The blocks' faces and edges, the boards and the leaves' rims are drawn rounded from the same part.

### Thread-bound books

A thread-bound book (`books3d_sim::Binding::Stab`) is a paperback's page system with soft paper covers. Its first and last leaves bend less than a page on their way over (down to 0.8 of its bend half way, by the sine of the turn, so at rest they lie on their stack as a page does) and curl 0.75 of its curl. Its other leaves turn exactly as a hardcover's.

What it draws beside them is the `binding` part's:

- The sewing: a four-sided silk thread 0.08 thick through four holes 1.05 in from the spine edge (the end ones 2 from the head and foot as drawn, the middle two splitting the span between them in thirds). It runs along each cover between the holes, round the spine edge at each and round the head and foot at the end ones, laid on the covers' outsides wherever those lie (a live leaf, or a block's outer face).
- The fore-edges as a stack of rounded folds (a leaf to a fold, up to 96 to a block), each standing a little proud of the block's cut edge by its own small amount.
- The spine edge as the sheets' cut edges, lit as the paper is.

### Accordions

An accordion's leaves (`books3d_sim::Binding::Accordion`, its rules `ACCORDION` in the `binding` chunk) turn as a board book's do, laid out rigidly about the spine with no gutter curve and their spacing kept. But they are paper: they curl under the hand and in flight as a page does, and only the first and last, its boards, turn uncurled.

A leaf is two panels of the strip folded at the fore-edge. So each block's fore-edge is a stack of rounded folds (a leaf to a fold, up to 96 to a block, each a little proud of the next), and its spine edge the same stack half a leaf off, the folds between one leaf and the next: the zigzag. Its boards are card 0.16 thick over the first and last leaves wherever they lie (a spiral's board covers, thicker), and it has no spine, coil or headbands.

#### The strip pulled out

Turning reads one face of the strip; the other lies inside the folds. The strip pulls out flat to show both (`Book.unfold()`, `turnOver()`, `BookContent.reverse`; `Stage::unfold`, `turn_over`, `strip_view`).

It is drawn by its own part, `strip` (`crate::strip`, loaded with an accordion), in the book's place:

- every panel of the strip a page face for the page shader, the obverse its pages and the reverse the content pages after every page its leaves hold;
- its boards at the ends, their cloth outside and the endpaper the book shows inside;
- as many panels as its pages are (`Design::more[66]`, which `@books3d/core` sets from the content) where they don't fill its last leaf.

It unfolds from the open book as it lies, over 1.6 s:

- The walk out from the spread's fold starts laid on the book's stacks and eases off them.
- The folds either side open after the spread's, nearer ones first (rounded where they are still folded), the boards last.
- Meanwhile the view eases out ahead of them, from the open book's to a frieze a few panels across (a panel about 55% of the view's height, at least 3.2 across), centred on the spread's fold and held so the strip fills the view.
- It starts once the pages beside the spread are up in the page store, or after 0.6 s.

Out, a drag pans along it (and flings), two fingers pinch, the wheel zooms about the pointer, and the arrow keys, Page Up and Down, Home and End, + and − do as much (`Stage::strip_view`). It zooms in at most to the open book's size, and out at most to some 22 panels of a face across or the whole strip.

It turns over about its long axis in 1 s, each panel's back in its place, shown upright. It folds back turned back over, with its view back where it began, first.

A drag to the left from the board past its last panel (which has nothing left to turn), or turning on past the last page with the keys, pulls it out. Out, a click or Enter turns it over and Escape folds it back.

The page store is made again for it at half the reading store's width with up to 48 layers (as much memory as the reading store's 12). Its first layers are the pages the reading store held, from copies of their half-size mip level that `@books3d/core` keeps for an accordion as they are drawn, so the spread it unfolds from never shows blank. The panels in view then go in nearest the view's middle first, six decoding at a time. Folded back, the store is made again as usual once the pages at the spread are drawn for it.

### Top-bound books

As a right-to-left book is the left-to-right one drawn mirrored, a top-bound one is the side-bound one drawn turned a quarter clockwise about the axis along the view. In hand the axis runs through the eye, so the image is the screen's quarter turn of the book the physics turns; face-out in the row it runs through the book's own middle, by its share of the turn. The matrix comes from the `binding` chunk. The physics, the picking and the leaf model are unchanged.

The pointer goes in turned back about the view's middle and `page_points` comes out turned, so drags and the text over the pages follow.

Read mode zooms and pans the physics' spread as it does any book's, and the book is drawn with that zoom turned too (its pan going down the screen, by as many pixels as across). So the pages sit one above the other, and a swipe up or down moves between them; on past the bottom page's end it turns the leaf upward (past the top page's, back). A page is framed whole and centred: measured at the paper's height (the block's, nearer the eye than the boards), its height in 0.82 of the screen's and its width in the screen's width, smaller than the spread is drawn if it has to be (a landscape pad on a phone), and its middle across the screen. Read mode centres a side-bound spread only along its width. Open, the book is made 1.125 / the view's aspect smaller (at most 1) so its turned spread fits the view's height.

Its pages are laid out at the reader's aspect and drawn into the page store turned a quarter anticlockwise, the engine's page being the reader's turned (`aspect` 1 / the reader's). Its boards are drawn upright as the reader holds them and turned into the atlas (the front's top to its spine, the back's likewise).

In hand its key and fill lights turn with it, so its paper takes the light a side-bound book's does rather than the glare of a light it now faces. Its shadow stays where the room's light casts it, as every other book's does.

Its placeholder pages (a book with no pages of its own) are read turned too, the shader laying them out from the page's turned uv (the book's uniform says so: its mirror flag is −1). A moving cover's boards are placed upright and turned into their regions frame by frame, as its still art is (`draw`'s art over them turned once). Face-out on a shelf it takes the room of its page's height and stands on its board's long edge.

### Limp covers

A limp cover (`books3d_sim::LIMP`, or `YAPP`, in the `binding` part) is a hardcover's page system whose covers are laid out again after its pose. They are hinged at the spine by the same five bones (so open, they lie under the blocks as boards do), but take 0.65 of the closed book's flap (and the hover's peek) as a bend spread along the leather instead. So the hand's swing bows it, its edge turned as far round as a board's would be and lagging behind it.

It is leather 0.08 thick, lying as close on the block as a board's inside does, 0.45 past the fore-edge (with a yapp, round a 0.22 fold and on 0.92 of the way across the block's half). Its part past the block droops back up to 0.5 rad as the book opens, and a yapp's fold (a quarter turn shut) relaxes to 0.55 of it.

Its covers are drawn by the `binding` part, along their curves, the art stopping at the board's edge, with the leather turned in inside past the block. A yapp's head and foot are turned in over the block as its fore-edge is, lying back flatter as the book opens, and on round the fore-edge's fold to the cover's end, so the head and the foot meet the fore-edge at the corner. Their inner edges are mitred where the turn-in along the board meets the one along the flap (the fold round the fore-edge is tighter than the lip is wide, so each lip's inner edge would otherwise cross over itself), the outside of each lip starts at the cover's top edge, and round a rounded corner a lip's outer edge drops with the cover's outline while its inner edge stays at the head's height as it turns in flat, so the lip rises over the block's rounded corner and closes it; the leather turned in inside the fold drops with the outline too, under the lips.

Rounded corners on any book (`corners: "round"`) draw its blocks' faces and edges and its boards along their curves, a column at each node, with the board book's leaf grid.

### Scrolls

A scroll (`binding: "scroll"`, `crate::scroll` in the `scroll` part) runs a paperback's page system with none of its leaves, blocks or boards drawn. The sheet's place is how far over its leaves have gone (every leaf before the live window, and each live leaf's share of its turn; while leaves turn together, the reading position sliding through them), two pages to a leaf. So the physics' drag, release, flight, keys and jumps roll it as they would turn a page.

Between the rollers lies what a spread would show, flat and level (the page frame's turn taken off), each content page's part of it a page face drawn by the page shader from the page store as a block's face is. The rollers stand at its edges, each a roll of the sheet 0.3 round its rod plus 0.11 for the square root of each page wound on it, with a disc at the sheet's head and foot, a shaft and a knob, in the cover's colour. Shut, the flat sheet closes to nothing and the rollers lie together.

It is one sheet: its pages carry no gutter shade, crease or fore-edge between them (a bleed scale of −1 tells the page shader so), and its paper's grain runs on from one page to the next. The text over the pages lies on the sheet where it rests (`scroll::page_point`; none while it rolls). Read mode frames the section between the rollers, fitted to the screen's width or height with a margin and centred, with no page singled out (it has no gutter to put at the screen's edge).

Its rolls and rods, as every small detail (ribbons, headbands, a thumb index's notches and tabs), take the dark theme's fill grey, as paper does, rather than the boards' mint (`paper_sun`).

### Zines

A zine runs the same page system with every leaf live and its own paper: stiffness 1.111683 and damping 0.4, bending half as far, each leaf rolled 45° (by its angle's cosine) so the booklet lies as a stapled one does, its spread kept level by the page frame. It has no boards: its first and last leaves are paper covers.

Opening, it fans its leaves up and lets them collapse from the back, each 1.2 s × its share after the reveal, over 0.8 s. Its page colours are taken raw, it doesn't lean with the cursor, and a tap on a cover (the front unturned, or the back) closes it.

## Right to left and page shapes

### Right to left

A right-to-left book is the left-to-right one drawn mirrored. The physics, the picking and the pointer stay as they are, and the book is drawn reflected across a plane through the eye once it is in hand (in its place while it stands in the row, the plane sliding between the two as it comes out). So its image is the screen's mirror of the book the physics turns.

- The pointer is mirrored across the canvas into that book's frame (the shelf's row takes it as it is), read mode's pan is mirrored with the view, and the row parts around the mirrored book.
- The lights are kept as they are: a right-to-left book is lit from the same side as the others, as a real one beside them would be, its shadows falling the same way.
- A reflection turns triangles over, so a mirrored leaf draws each face's page on the other face's triangles (one select in the vertex shader; the other pipelines don't cull).
- The page images and covers go in drawn mirrored, so they read the right way round, and the text over the pages mirrors its points across the image and the canvas.

It costs the WebGPU main module about 0.3 KB.

### Page shapes

The physics keeps the reference's page width across from the spine, so a book of another shape turns as any other. Its page frame is drawn stretched up the page by the reference's aspect over its own, in the book's model matrix, so the leaves, the blocks, the boards, the picking and the text over the pages all follow. The whole book is scaled by the square root of its aspect over the reference's, which keeps the page's area (its leaves' thickness divided by it, so the spine is as thick as designed).

On a shelf the scale is the book's own, its foot on the row's seat and its face-out room `FACE_WIDTH` times it. On its own the scale is fitted so the book is the reference's width (a landscape book) or height (a taller one). The cover atlas keeps its regions: a board's art is drawn at its own proportions and squeezed into its region. It costs the WebGPU main module about 0.2 KB.

## Details

The edges' finish and colour ride in the book's uniform slot (the spare w of its colours), and the blocks' edge shader takes them:

- gilt is the colour at a quarter, plus a gleam and the key light's glint through a 0.3-rough GGX lobe;
- sprayed is the colour over the edge texture;
- deckled shades the edge by value noise, 90 across the sheets by 260 along.

A flat spine is the rounded back's curve without the rounding that grows with the book's thickness.

The ribbon and the headbands are meshes from the `binding` chunk in the board shader's sixth kind (their colour in the vertices):

- The ribbon lies 0.07 off the page it marks (clear of the leaves' depth bias), 0.42 wide and 0.95 from the spine, along the live leaf (or the block's top) there. Its tail falls 3.4 past the foot, back behind the book, swinging with the cursor's push.
- More ribbons at one place lie 0.46 further out each, their tails a little shorter and swinging a little further. One marking another page lies on the front of that leaf wherever it is (a live leaf, or between a block's surfaces at its share of the block's leaves, hidden but for its tail).
- Each headband is a half-round bead (radius 0.11) along the back of the block between the two boards' hinges, wound with a pale thread 40 times across.

### Thumb index

A thumb index's tabs run down the fore-edge between 0.06 and 0.94 of the page's height from its head, each notch a half-moon 0.84 of a tab's step across (at most 0.7), round as drawn.

The page shader leaves the notches out of a book's leaves and blocks' faces (`fs_page_cut`, the page's own shading behind it, its pipelines used only for such a book). The leaf slot and the faces' vertices carry the first notch through their leaf, and the book's uniform the tab count, the radius and the stretch. A leaf is cut by every notch whose section starts after it, so a page shows the notches of the sections after its own, and the left-hand side's go through to the board.

The `thumbs` part draws the rest:

- each block's fore-edge round the notches through it (a notch cuts a block from its first leaf to its section's, or through it);
- the notches' walls: the cut leaves' edges, die-cut after the edges were finished, so bare paper whatever the edges' finish. Their normal turns only part way round the half-moon (0.4 of it, with the block's fore-edge and face), as paper's matte edges scatter the light, their upper side in the cut's shade and shaded softly toward the floor; the sheets' edges lie in bands of two sheets each (3 to 40), a shade apart, so the cut reads as stacked paper; a hairline of shade runs round the cut on the page it starts in;
- their floors (the section's first page, in the wall's soft shadow round its rim) and the tabs;
- a tab on a live leaf that opens a section, lying open or turning. It is placed on the page as the vertex shader lays it, curl and all (`mesh::on_leaf`, which the text over the pages uses too), with its leaf's depth bias toward the eye (less six units, through the mesh shader's depth-units term), so only the bias's slope part needs a lift: 0.02 at rest, and more as the leaf stands up.

A click or tap on a notch (its box on screen, from the block's face down to its floor) goes to its section, opening a shut book at it, and a drag from one is the press it would have been. A letter or digit key goes to the first section whose label has it (`thumbs::pick` and `keyed`, `go_to_tab`), and the canvas's description says so. The labels are strokes from a small built-in font (A to Z, 0 to 9), mirrored back for a right-to-left book.

### Metal fittings

Clasps and bosses are meshes from the `metal` part drawn in a pass of their own (`fs_metal`, the mesh's fifth range): polished metal in the vertex's colour, the key, fill and spot as sharp highlights over a broad sheen, the room mirrored as a gradient from the floor's dark to the ceiling's light.

A clasp is a strap 0.62 wide and 0.05 thick, in the back board's frame: from its hinge 1.5 in from the fore-edge, round the fore-edge over the book's thickness, onto a catch 1.15 in on the front board, with a bevelled plate at each end. The stage opens it over 1 s when the book is asked to open:

1. Its end springs 0.45 rad up off the catch about the fore-edge.
2. Then the strap swings 2.4 rad back about its hinge.

Meanwhile the book in hand turns its fore-edge 0.8 rad toward the reader (over the first third, kept as the boards open) so the swing round it shows, and holds the boards until it has (the shelf's hold, `hold_open`). It shuts the clasp after the boards close, and keeps a clasped book's boards from flapping in the hand.

Bosses are a raised triangular plate 2.1 along both edges at each of a board's corners, with a small dome, and a dome 1.05 round and 0.38 high (with a knob) in its middle.

## Pages on the GPU

### Pages as images

A page's HTML is wrapped in its page (running head, type block, folio) with the page stylesheet inlined and fonts and images embedded as data URLs. It is put in an SVG `<foreignObject>` scaled up by a CSS transform (WebKit ignores the SVG's viewBox there), and decoded as an image from a data URL, which leaves the canvas untainted in Chrome, Safari and Firefox. It is drawn onto a white canvas and halved down to 16 px for its mips (the plain bilinear filter, which at exactly half is the 2×2 box in every browser).

A page with pictures is drawn once, tiny, 150 ms before. WebKit decodes a large picture inside an SVG image only when that image is first drawn, after it says it is ready, and draws it blank until then.

The engine copies each level straight into its page store (`copy_external_image_to_texture`, GPU to GPU). The store is a texture array of 12 sRGB layers half as wide again as the open book's page on screen in device pixels (0.59 of the canvas's height, as the field of view is fixed in height; 384 to 1024: WebGL 2 allows 2048). It is made when the book in hand first opens (a shut book shows none of its pages, so a shelf nobody opens draws no pages and holds no store) and freed when another book is taken.

Where that copy waits on the GPU instead, the canvases are kept in memory and their pixels written into the store (`write_texture`). WebGL 2 reads a texture array's image back through the CPU, and Chromium and Safari wait for the frame in flight to do it: 20 to 50 ms a page; Safari's WebGPU takes 8 to 13 ms. The WebGL build writes pixels from the start, the WebGPU one after two slow copies in a row.

No worker can help yet: none of the three engines decodes an SVG image off the main thread (`createImageBitmap` of one fails in a worker), and an `ImageBitmap` of the page image is tainted in Chromium.

### Which pages

The layers hold the book in hand's pages that can be seen now or next, nearest first:

1. where a turn or jump is heading;
2. the open spread and the faces under it (they show through);
3. what the engine draws this frame (its live leaves and the blocks' top and bottom faces, those of leaves turning together too);
4. a turn either way.

The one least recently wanted makes room, and goes back to blank paper before anything else is put in its layer, so a page is never shown with another's image.

One page is drawn at a time. The decode is asynchronous. Then, while the book moves, the page itself is drawn in the idle time after one frame (`requestIdleCallback`; just after the frame where there is none, as in Safari), and its smaller levels and the copies after the next. So no frame carries a whole page (about 3 ms and 2 ms in Chromium's WebGL build, 0.4 ms on its WebGPU, 3 and 1 ms in Safari's WebGL) and a turn never waits on one. An upload wakes one frame. Until its image is up a page is blank paper.

### Printed paper

The page shader samples the image with explicit gradients (trilinear, 8× anisotropic) halved, a mip level sharper than the page's footprint: the lean and nod leave the hardware's level a half to a whole level blurrier than the type needs. It multiplies the image into the paper's colour as ink, before the same lighting, gutter shade and grain. The back page shows through as before (the image blurred one mip level further, and five taps 2.5 levels further for the ghost). Each live leaf names its two faces' layers in its uniforms; the blocks' faces carry theirs in their vertices.

### Gold

A page whose HTML or stylesheet mentions `--gold` is drawn twice, its gold black (`#000`) and then white. The green channel's difference is exactly how much of each pixel the gold covers, edges and all. Its image is the dark drawing with the gold's colour laid in, and its alpha 255 less the gold, written as pixels (a canvas would premultiply the alpha away) with its mips box-filtered in JS.

While such a page is up (`set_gilt`), the engine draws the leaves and the blocks' faces a second time with `fs_gold`, blended over the page at its own depth:

- gold where the alpha is below 1;
- the paper's grain mostly smoothed away, and a bevel from the gold's own edge (raised gesso);
- lit as a metal (F0 1, 0.8, 0.42; a 120-power lobe for the burnish and a 20-power one for its sheen over the key, the fill and the spot, and the room's light mirrored);
- shaded at the gutter as the page is.

The page shader itself is unchanged, so a page without gold is drawn exactly as before.

### Thin paper and vellum

While a book whose paper shows through (`showThrough`, in the book's uniform) is in hand and open, the engine draws its leaves and the blocks' faces a second time with `fs_through`, multiplied into what the page drew (the colour's own blend, its alpha kept). It draws the other side's print (its layer in the page store, or the placeholder art) mirrored across as it lies behind, sampled five times its footprint (softened as the paper scatters it) and faded to 0.34 of it at 1. On an endpaper it is nothing.

Printed pages' lines back each other, so most of it lies under the page's own text, showing between paragraphs and in margins as it does in a real thin-paper book. The page shader itself is unchanged, so a book without it is drawn exactly as before (the book's uniform gains a `more` row).

Vellum is drawn by the same pass (its show-through at least 0.3, the uniform's x negative). Its skin is warmer where light comes through (0.975 green, 0.93 blue) and cockled, a product of slow sine waves across and up the page shading it by up to 4.5%. Its leaves cockle in their shape too, by their own vertex entry points (`vs_leaf_vellum`, `vs_leaf_vellum_shadow`, copies of the paper's with the waves added) and pipelines (the leaves drawn, cut, shown through and gilt, and their shadow), used only while a vellum book is in hand: a branch in the paper's leaf shader, or its body moved into a function both share, changes how the GPU compilers lay it out and every book's pixels with it. A leaf rises off its stack in slow waves seeded by its page (up to 0.11, under a hundredth of the page's width, none within the first fifth of the page), the normal tilted with their slope. The stage gives each live leaf how far it may rise (the slot's `layers.z`): a leaf under another lies flat, and its waves come in over the first 0.15 rad the one above it lifts off (and go as one lands on it; leaves turning together count at their chunk's angle), and all of them go as the boards close, so nothing pokes through the leaf or the board over it. Its stiffness is the physics' (`Book::set_stock`, `books3d_sim::VELLUM`): its sweep is scaled on the way over as a thread-bound book's covers are, and its drag and flight curl halved.

### Text on the page

At rest, each page of the spread is laid out again in a shadow root over the canvas, its text transparent. It uses the same markup and stylesheet as its image, so the document's CSS can't move a line.

A page on screen is curved, which no CSS transform follows. So every word gets a box of its own (`inline-block`) and the affine transform that puts its four corners where the engine draws them (`page_points`: the leaf's chain, its curl and its face, projected as the vertex shader does), on top of the page's own transform fitted over its type block.

- The words are its runs of non-spaces, except in scripts written without spaces (Chinese, Japanese, Thai…). `Intl.Segmenter` cuts those into words in the text's `lang`, only between two of their characters where a line may break (a closing bracket or stop stays with the word before, an opening bracket with the word after).
- A word whose line breaks inside it is boxed a line at a time. A box is a break opportunity either side, so boxing adds none the page image doesn't have and takes away none it used.
- Text set vertically (`writing-mode: vertical-rl` or `-lr`, as a Chinese or Japanese page is) is measured down its lines. A word's box is mapped from where the page image prints it down its column, a word broken between columns is boxed a column at a time, and a box counts as moved only if it leaves its column.
- Each box is mapped from where the page image prints its word (a justified Chinese or Japanese line is spread between its characters, which boxes are not).
- A paragraph whose lines would break differently boxed stays unboxed and takes an affine fit of its own, good to a few pixels mid-book (5 of the demo book's 169 paragraphs in Chromium, 3 in WebKit, 1 in Firefox).

The transforms are affine because Playwright's WebKit draws a `matrix3d` with perspective terms elsewhere than it lays it out. Only words show the selection (the spaces between them follow the page's fit, off by up to a few pixels mid-book).

## Covers

Each book's atlas is drawn on 2D canvases (the art, the foil, and at half size the gloss and the emboss) and written as pixels into the cover store. The store is a texture array of 1536 × 1024 layers, or 512 high on a canvas under 900 px, or on a touch screen under 900 CSS px, which takes in phones: a quarter of the memory.

- The art's alpha holds the foil (a canvas copy would premultiply it).
- The masks go four art layers to a mask layer, a quarter each at half size; past the first four, two such groups go to a mask layer (the second's in blue and alpha).
- Every book on a shelf has a slot a quarter of a layer wide (the spine as drawn, the boards and the swatch at a third, enough for a book seen edge-on), and the book in hand and its neighbours a whole layer.
- One book is drawn at a time in the gaps between frames, the book in hand first and the books on screen next (those out of view wait for idle time with no frames running). Until its art is up a board is its design colour.

The board shader follows the reference's cover material:

- The bump is the base grain (a cloth weave, or the paper grain coarse or fine), worn off under foil, gloss and glitter, overlaid with the emboss, both as screen-space height differences.
- Foil takes its colour from the swatch at a point set by the bumped normal and the fragment's place in view (`sin`/`cos` of them times the foil's detail, plus its offset). Silver foil keeps the swatch's colours for where it glints (the glint is Blinn-Phong to the 8th over the lights).
- Gloss and glitter add highlight and smooth the cloth away.
- Bare cloth darkens in the weave's gaps and along its fibres, and its light wraps round and takes a Charlie sheen.

Each book's material is 20 numbers in its uniform slot.

## Accessibility

The label and the page text change only when the book settles, with the announcement: after 350 ms without a change once the book is at rest (or 1.5 s while something still moves), and nothing when a turn comes back to where it started. The announcement logic is unit-tested with a clock.

## Sound

The engine reports, after each frame, the fastest visible leaf's speed, how many times leaves have landed (counted as one comes within 0.3 rad of its stack) and how fast the last came, the leaves turning together and how far over they are, and the boards' swing. The page's Web Audio follows them:

- a looping noise through a band-pass (900 Hz rising to 3.5 kHz with speed), its gain following the speed and stopping half a second after the leaves do;
- a 90 ms low-passed pat and a 190→120 Hz tick for a landing;
- 14–24 ms high-passed ticks, up to six a frame, for each leaf of a chunk that went over;
- a 95→52 Hz tone and a dull noise for the boards.

## Rendering

Every book on the stage has a slot in a uniform array (where it stands, its colours) and its mesh vertices name their book, so a shelf draws in one pass. Books at rest keep their meshes in a static buffer and only the one in hand is rebuilt each frame. Each chain goes up as a uniform; the vertex shader draws a cubic Hermite through it and adds the curl.

There are two lights and a pointer-following spot, with soft shadow maps. The paper's own shading writes its lit colour straight out (no tone mapping), while the page edges and the shadow on the wall go through a filmic curve.

## The engine's parts

Each build is a main module, which is all an open book needs, and a wasm chunk for each of the engine's optional parts (`crates/books3d-engine/src/parts.rs`, cut out by wasm-split):

| Part | What it holds |
| --- | --- |
| `shelf` | The shelf's row. |
| `spin` | The closed book's spin and flapping boards. |
| `read` | Read mode. |
| `binding` | A zine's rules, the spiral's, board book's and accordion's rigid leaves, limp covers' rules and leather, and what those bindings draw: the coil, a thread-bound book's sewing and folded fore-edge, an accordion's boards and zigzag folds, a board book's rounded corners and any book's. |
| `details` | A paperback's spine, a jacket, the ribbons and headbands, a top-bound book's turn. |
| `thumbs` | A thumb index's notches and tabs. |
| `metal` | Clasps and bosses. |
| `scroll` | A scroll's sheet and rollers. |
| `strip` | An accordion's strip pulled out flat. |

The rounded blocks, which the `binding` and `thumbs` parts both draw, are a shared chunk that comes with either. A book downloads only what it draws (`Design::needs`, `designParts` in `@books3d/core`).

A page downloads the parts its book needs with the main module: a closed book its spin, a shelf the shelf and those its books draw with, a phone read mode. It downloads the others when they are wanted: the spin as an open book on its own starts to close (it is in before the boards are shut), read mode when it is turned on, a binding's or a detail's part before the design that asks for it.

A part that can't be downloaded is retried once, then fails with an error named `Books3dLoadError`. That is a network problem: the page doesn't fall back to WebGL for it. Every file but each build's entry has its content hash in its name. The WebGL build carries naga's WGSL-to-GLSL translator and only loads where WebGPU isn't available. PERFORMANCE.md has what each kind of book downloads.

### Size budgets

`crates/books3d-web/build-web.sh` fails if a main module or a chunk grows past its budget, in bytes gzipped:

| Module | Budget |
| --- | ---: |
| WebGPU main module (about 8 KB of it the shader's source, minified at build time) | 118,900 |
| WebGL 2 main module | 757,800 |
| `shelf` | 5,600 |
| `spin` | 2,600 |
| `read` | 3,300 |
| `binding` | 9,500 |
| `details` | 4,800 |
| `thumbs` | 6,900 |
| `metal` | 3,550 |
| `scroll` | 2,200 |
| `strip` | 6,600 |
| the rounded blocks' shared chunk | 3,800 |
| any other shared chunk | 1,000 |

Each chunk's budget is just above its size. Raise them on purpose.
