# @books3d/core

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
