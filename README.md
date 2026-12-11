<p align="center"><img src="apps/studio/public/favicon.svg" width="96" alt="Book Studio"></p>

<h1 align="center">books3d</h1>

3D books in the browser whose pages turn like paper. Press a page and drag it: it lifts out of the gutter, rolls toward your hand and follows it over the spine. `@books3d/core` puts a book, or a shelf of books, on a canvas, and the pages are your own HTML. A Rust engine draws it with WebGPU, or with WebGL 2 where WebGPU isn't available.

**[Open the Studio](https://amir-abushanab.github.io/books3d/)** · [Install](#install) · [AI agents](#ai-agents) · [Docs](#docs)

## Features

- **Pages that move like paper.** A dragged page curls under your hand and follows it over the spine. A jump turns a bunch of leaves together. A closed book turns over in your hand and opens with a click.
- **Your HTML as pages.** `paginate()` splits a long text into pages with running heads and folios. The text can still be selected, searched and read by a screen reader.
- **Eight bindings.** Hardcover, paperback, spiral, board book, thread-bound, accordion, scroll and zine. A book can read right to left or be bound at the top.
- **Covers.** Your own art, foil, varnish and emboss, a dust jacket, or a video playing on the front board.
- **Details.** Gilt, sprayed or deckled edges, ribbons, headbands, a thumb index, clasps and bosses, vellum, thin paper that shows through, and burnished gold on the page.
- **Shelves.** A row of spines, piles on a board, a crate to flip through, a spiral bookcase or a gallery of the Library of Babel.
- **Small to load.** An open hardcover downloads 127 KB of wasm, gzipped. Other parts download when a book uses them. The book draws only while something moves.
- **Keyboard, touch and reduced motion.** On a phone, read mode shows one page at a time.

## Install

```sh
pnpm add @books3d/core
```

Give a canvas a size and put a book on it:

```html
<canvas id="book" style="display: block; width: 100%; height: 70vh"></canvas>
```

```ts
import { createBook } from "@books3d/core";

const canvas = document.querySelector<HTMLCanvasElement>("#book")!;
const book = await createBook(canvas, { title: "Walden", author: "Henry David Thoreau" });
book.next();
```

The canvas is transparent, so the page behind it is the background. The engine's wasm ships in the package and your bundler emits it as assets; Vite needs no configuration for it.

Pages from your own HTML:

```ts
import { createBook, paginateAsync } from "@books3d/core";

const style = "h2 { break-before: right; }";
const book = await createBook(canvas, {
  title: "Built to Last",
  author: "A. N. Author",
  pages: await paginateAsync(chapterHtml, { style }),
  pageStyle: style,
});
```

A shelf:

```ts
import { createShelf } from "@books3d/core";

const shelf = await createShelf(canvas, {
  books: [{ title: "Moby-Dick", cover: "#2b3352" }, { title: "Emma", cover: "#6b2d2a", thickness: 1.8 }, { title: "Walden", cover: "#2f4a3a", leaves: 150 }],
  selected: 1,
  onSelect: (i) => console.log("in hand:", i),
});
shelf.next();
shelf.open();
```

Every option, method and event is in the [package's README](packages/core/README.md).

## AI agents

`@books3d/core` ships an [Agent Skill](https://agentskills.io) for coding agents: [`packages/core/skills/books3d/SKILL.md`](packages/core/skills/books3d/SKILL.md). It covers the mount, the options, pages, covers, shelves, serving the wasm, a Content Security Policy, accessibility and the mistakes to avoid. It is versioned with the code, its examples are typechecked against the package, and CI fails when it names an option the package no longer has.

[TanStack Intent](https://github.com/TanStack/intent) finds the skill in your `node_modules` once the package is installed (0.1.1 or later):

```sh
pnpm dlx @tanstack/intent@latest list                         # the skills your dependencies ship
pnpm dlx @tanstack/intent@latest load @books3d/core#books3d   # print this one
pnpm dlx @tanstack/intent@latest install                      # once, in a terminal: writes the loading guidance into AGENTS.md
```

In Book Studio, **Copy for your agent** (in the panel's Share and reset section) copies one prompt: the task, the `createBook` call for the book on screen, and the skill. Paste it into your agent.

## Docs

- [The package's README](packages/core/README.md): the reference. [Options](packages/core/README.md#options), [content and pages](packages/core/README.md#content), [covers](packages/core/README.md#covers), [interaction and accessibility](packages/core/README.md#interaction-and-accessibility), [browser support](packages/core/README.md#browser-support) and [download sizes](packages/core/README.md#sizes).
- [ARCHITECTURE.md](ARCHITECTURE.md): how the engine works.
- [PERFORMANCE.md](PERFORMANCE.md): memory, frame times, very large books and what each part costs.
- [DEPLOY.md](DEPLOY.md): CI, the Studio's deploy and releases to npm.
- Below: [Book Studio](#book-studio), [Building from source](#building-from-source), [Licence](#licence-and-third-party-notices).

## Book Studio

Book Studio (`apps/studio`) shows a book beside a panel of knobs for every option. It runs at [amir-abushanab.github.io/books3d](https://amir-abushanab.github.io/books3d/), or on your machine ([Building from source](#building-from-source)):

```sh
pnpm dev          # Book Studio on http://localhost:5190
```

The panel's sections each open with presets: **Whole book** (a feel, a cover and a paper together), **Famous books**, **Cover** (a picture of your own, its colours and material), **Book** (pages, size, shape and paper), **Page feel**, **Scene** (dark theme and sound), and **Share and reset**. Every knob has an **i** button that says what it does. Knobs that do nothing for the current book are hidden.

Every edit goes into an undo history, with undo and redo at the left of the panel's title bar (⌘Z and ⇧⌘Z, or Ctrl+Z and Ctrl+Y) and a list of versions with thumbnails. Settings are kept in the browser. **Copy code** gives the `createBook` call for what you see, **Copy JSON** every setting, and **Copy for your agent** a prompt for a coding agent ([AI agents](#ai-agents)).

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
packages/core/skills/    the agent skill the package ships
apps/studio/             Book Studio (Vite and Tweakpane)
```

More in [ARCHITECTURE.md](ARCHITECTURE.md).

### Checks

```sh
pnpm check                     # format, lint, typecheck, knip, dependency-cruiser, notices, versions, the agent skill, tests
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
