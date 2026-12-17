# @books3d/core

## 0.6.0

### Minor Changes

- [#20](https://github.com/Amir-Abushanab/books3d/pull/20) [`7b685ac`](https://github.com/Amir-Abushanab/books3d/commit/7b685ac45f30227da6fa3c489e217d7706cefbe6) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - A `grain` param for the picture's grain: the coloured film grain moving each frame and the soft shadows' dither. 1 (the default) is as before; `params: { grain: 0 }` takes both away (the shadows take more taps instead), for a smooth picture or a recording that encodes cleanly.

## 0.5.1

### Patch Changes

- [#18](https://github.com/Amir-Abushanab/books3d/pull/18) [`0b262c4`](https://github.com/Amir-Abushanab/books3d/commit/0b262c4bec7b3b1986343c70d8874536d784ca65) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - The text over an open book's pages is no longer a tab stop. With its links out of the tab order (0.5.0), Chrome made the clipped layer itself keyboard-focusable, as a scroller with nothing in it to focus, so Tab from the book stopped on nothing before reaching its links.

## 0.5.0

### Minor Changes

- [#16](https://github.com/Amir-Abushanab/books3d/pull/16) [`3ee5e63`](https://github.com/Amir-Abushanab/books3d/commit/3ee5e631af82db60aedd640cc247fcca6ce4aac9) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - Links on a book's pages work. A press or tap on a link in the open pages' HTML follows it instead of turning the page, and the link's words are washed while the pointer is on them. The keyboard reaches the same links through the spread's text beside the canvas, and the one it is on is washed on the page. The copies laid over the page are no longer in the tab order: they were tabbable inside an `aria-hidden` layer. A link to `#id` turns the book to the page holding that id. New options: `links` (default `true`; `false` keeps the old behaviour, where a press on a link turns the page) and `onLink(link)`, which hears each link first and can take it over with `link.event.preventDefault()`. The washes take their colours from `--books3d-link-hover` and `--books3d-link-focus`.

## 0.4.2

### Patch Changes

- [#14](https://github.com/Amir-Abushanab/books3d/pull/14) [`1574924`](https://github.com/Amir-Abushanab/books3d/commit/1574924ad42035f3f449ab7de1cbbe779c9f8381) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - A book no longer freezes the page while its shaders compile the first time. On a cold shader cache (a first visit, a browser or driver update) wgpu's synchronous pipeline creation held every frame on the page for about two seconds on either backend. The engine now starts once on a throwaway canvas first, its pipelines compiled in the background (`createRenderPipelineAsync` on WebGPU, `KHR_parallel_shader_compile` on WebGL), so the real start finds them compiled: on a fast Mac the worst frame goes from 2.1–2.2 s to 0.2–0.3 s on WebGPU and from 2.1–2.5 s to 0.6 s on WebGL, most of that Chrome starting its first WebGL context. With the shaders already cached it costs about a tenth of a second before the book appears, and the first frames are smoother.

## 0.4.1

### Patch Changes

- [#12](https://github.com/Amir-Abushanab/books3d/pull/12) [`d697c0a`](https://github.com/Amir-Abushanab/books3d/commit/d697c0aa31dee413278bd98969f8b862c77419dc) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - A press on the book no longer draws a focus ring round its canvas. The press focuses the canvas from script (so the keys reach it), and browsers showed that as keyboard focus; it now focuses with `focusVisible: false`. Tabbing to the book still shows the ring.

## 0.4.0

### Minor Changes

- [#10](https://github.com/Amir-Abushanab/books3d/pull/10) [`5a95243`](https://github.com/Amir-Abushanab/books3d/commit/5a95243a1f9ffef2dd14f62ac520aa0b8f372e3d) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - `Book.spin(turns, ms, flap)`: a turn asked for parts the boards only a little by default (`flap` 0.15 of what a fling at that speed would open them, which at 800 ms was some 28° each, showing the leaves); pass 1 for the old flap.

## 0.3.0

### Minor Changes

- [#8](https://github.com/Amir-Abushanab/books3d/pull/8) [`388f331`](https://github.com/Amir-Abushanab/books3d/commit/388f3313541193dcffcdc156094fc9c355ef43ba) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - `design.wallShadow` (0 to 1, default 1) sets the shadow a book casts on the wall behind it: 0 leaves the canvas clear round the book, for a page that draws its own shadow under it.

## 0.2.0

### Minor Changes

- [#6](https://github.com/Amir-Abushanab/books3d/pull/6) [`f81da40`](https://github.com/Amir-Abushanab/books3d/commit/f81da4090c26058f2d17966c8f94fc991d7b97a9) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - Printed covers can keep their own colours: `CoverMaterial.trueColor` (0 to 1, default 0) takes the lights' warmth and strength out of a case's or jacket's art, so it reads as the colours it was drawn in, darker only where the board turns from the light, its highlights kept. And `maxDpr` defaults to `"auto"`: 2, or up to the screen's own (at most 3) while the canvas stays under 1.3 million device pixels, so a small book on a 3× phone is drawn at the screen's pixels where it was stretched from 2×; a full-screen one stays at 2. A number keeps the old behaviour. And `Book.spin(turns, ms)` turns the closed book round in the hand, easing off and home and landing facing forward, its boards flapping as a fling's do: a page can turn it to show it has changed (a new title bound while its back is to the reader).

## 0.1.3

### Patch Changes

- [#4](https://github.com/Amir-Abushanab/books3d/pull/4) [`4ebb256`](https://github.com/Amir-Abushanab/books3d/commit/4ebb256cff3642ca295ff67cc7e696bfbd72b87a) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - Covers are drawn as sharp as they are shown: the cover store's height follows the board on screen (the first of 512, 768, 1024, 1280, 1536 and 2048 at least 0.86 of the canvas's device pixels) within a memory budget, 96 MB on the desktop and 28 MB on a touch screen, in place of 1024 on a canvas 900 pixels high or more and 512 under it (and a touch screen's CSS pixels). A single book in a small canvas, and any book on a phone, was drawn from too few texels and its type looked soft; shelves keep the sizes they had.

## 0.1.2

### Patch Changes

- [#2](https://github.com/Amir-Abushanab/books3d/pull/2) [`00b39b9`](https://github.com/Amir-Abushanab/books3d/commit/00b39b9ea47f77e00f393c6b2e3dc8654eca1c46) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - A long shelf now draws every book in its view. It used to draw the 32 books nearest the one in hand, so a spiral bookcase of more than 32 books showed bare treads about a turn above and below that book (worse in a tall, narrow canvas), and the library's lit shelf was only 32 books wide. Books are now picked by whether they are in the view or near it, and drawn 32 at a time, in WebGPU and WebGL 2 alike. Shelves of up to 32 books draw as before.

## 0.1.1

### Patch Changes

- [`b725a8d`](https://github.com/Amir-Abushanab/books3d/commit/b725a8d5fd500b369c1ff62c2e51b8f9ca87ee23) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - The package now ships an agent skill, so a coding agent can put a book into your app without guessing. `skills/books3d/SKILL.md` covers the smallest mount, the design, params and content options, `paginate()` and `paginateAsync()`, covers, shelves and scenes, serving the wasm (bundlers, a Content Security Policy, the WebGL 2 fallback), performance, accessibility and the mistakes to avoid, with every option's default in `skills/books3d/references/options.md`. [TanStack Intent](https://github.com/TanStack/intent) finds it once the package is installed: `pnpm dlx @tanstack/intent@latest list`, then `pnpm dlx @tanstack/intent@latest load @books3d/core#books3d`.
  
  The README shown on npm is now the full reference: every option, the content and cover APIs, interaction, accessibility, browser support and download sizes. Its shelf example no longer passes `hint`, an option the shelf does not have.
