# @books3d/core

## 0.1.2

### Patch Changes

- [#2](https://github.com/Amir-Abushanab/books3d/pull/2) [`00b39b9`](https://github.com/Amir-Abushanab/books3d/commit/00b39b9ea47f77e00f393c6b2e3dc8654eca1c46) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - A long shelf now draws every book in its view. It used to draw the 32 books nearest the one in hand, so a spiral bookcase of more than 32 books showed bare treads about a turn above and below that book (worse in a tall, narrow canvas), and the library's lit shelf was only 32 books wide. Books are now picked by whether they are in the view or near it, and drawn 32 at a time, in WebGPU and WebGL 2 alike. Shelves of up to 32 books draw as before.

## 0.1.1

### Patch Changes

- [`b725a8d`](https://github.com/Amir-Abushanab/books3d/commit/b725a8d5fd500b369c1ff62c2e51b8f9ca87ee23) Thanks [@Amir-Abushanab](https://github.com/Amir-Abushanab)! - The package now ships an agent skill, so a coding agent can put a book into your app without guessing. `skills/books3d/SKILL.md` covers the smallest mount, the design, params and content options, `paginate()` and `paginateAsync()`, covers, shelves and scenes, serving the wasm (bundlers, a Content Security Policy, the WebGL 2 fallback), performance, accessibility and the mistakes to avoid, with every option's default in `skills/books3d/references/options.md`. [TanStack Intent](https://github.com/TanStack/intent) finds it once the package is installed: `pnpm dlx @tanstack/intent@latest list`, then `pnpm dlx @tanstack/intent@latest load @books3d/core#books3d`.
  
  The README shown on npm is now the full reference: every option, the content and cover APIs, interaction, accessibility, browser support and download sizes. Its shelf example no longer passes `hint`, an option the shelf does not have.
