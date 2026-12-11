/**
 * "Copy for your agent": the clipboard text that hands the book on screen to a coding agent.
 *
 * Three parts: a task, the code for the book the studio shows (so the agent reproduces this book and
 * not a default one), and the package's own agent skill as reference. The skill is the very
 * `packages/core/skills/books3d/SKILL.md` that ships with `@books3d/core`, with its options reference,
 * inlined at build time through `?raw`, so the button and the published skill cannot drift and there
 * is no fetch to fail. Its YAML frontmatter is tooling metadata that reads as noise to an agent taking
 * the text as prose, so it is stripped.
 *
 * The code names what it cannot carry (the canvas, the pages' HTML, a cover picture) and leaves them
 * open; the task lists each one that appears, so the agent knows to ask for it.
 */
import skillDoc from "../../../packages/core/skills/books3d/SKILL.md?raw";
import optionsDoc from "../../../packages/core/skills/books3d/references/options.md?raw";
import { openNames } from "./export.ts";

const task = (open: { name: string; what: string }[]) => `Add a 3D book to my site: the exact book I set up in Book Studio.

@books3d/core draws books whose pages turn like paper on a canvas, with WebGPU, or WebGL 2 where
WebGPU is missing.

1. Install the package: \`pnpm add @books3d/core\` (ESM only, no peer dependencies).
2. Mount it with the code under "THE BOOK I SET UP", as it is. Those values are the design; reproduce
   them exactly, do not re-tune or tidy them.
3. Give the canvas a CSS size, call the code in the browser (not on the server), and destroy the book
   when its component unmounts.
4. The code leaves these names for you to supply. Ask me for the ones you cannot find in my project:
${open.map((o) => `   - \`${o.name}\`: ${o.what}`).join("\n")}

Use the reference below, @books3d/core's own agent skill, to get the mount, the pages, the wasm files
and the fallbacks right.`;

/** A Markdown text without its leading YAML frontmatter. */
function stripFrontmatter(md: string): string {
  return md.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n+/, "");
}

/** The whole brief for a book: `code` is the studio's own "Copy code" text for it. */
export function buildAgentBrief(code: string): string {
  return [
    task(openNames(code)),
    "--- THE BOOK I SET UP ---",
    code,
    "--- REFERENCE: the @books3d/core agent skill ---",
    stripFrontmatter(skillDoc).trim(),
    "--- REFERENCE: references/options.md ---",
    optionsDoc.trim(),
  ].join("\n\n");
}
