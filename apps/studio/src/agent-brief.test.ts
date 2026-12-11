// "Copy for your agent": the brief carries the book as it is set up, its code runs as pasted, and every
// option it names is one @books3d/core has.
import {
  coverMaterial,
  DEFAULT_DESIGN,
  DEFAULT_PARAMS,
  PARAM_KEYS,
  type BookOptions,
  type CoverMaterial,
  type Design,
  type Params,
  type ShelfOptions,
} from "@books3d/core";
import { describe, expect, it } from "vitest";
import { buildAgentBrief } from "./agent-brief.ts";
import { bookCode, DESIGN_KEYS, openNames, type CodeState } from "./export.ts";
import { PLAIN_LOOK } from "./presets.ts";

// The options the code may give, by name. `satisfies` ties each list to the package's types: a name
// the package drops fails the typecheck here.
const BOOK_OPTIONS = [
  "title",
  "author",
  "lang",
  "dir",
  "pages",
  "pageStyle",
  "fonts",
  "coverArt",
  "design",
  "params",
] as const satisfies readonly (keyof BookOptions)[];
const SHELF_OPTIONS = ["books", "scene", "params"] as const satisfies readonly (keyof ShelfOptions)[];
const COVER_OPTIONS = ["art", "material", "gloss"] as const satisfies readonly (keyof NonNullable<BookOptions["coverArt"]>)[];

const state = (s: Partial<CodeState> = {}): CodeState => ({
  params: { ...DEFAULT_PARAMS },
  design: { ...DEFAULT_DESIGN },
  look: { ...PLAIN_LOOK },
  shelf: null,
  demo: { title: "Alice's Adventures in Wonderland", author: "Lewis Carroll" },
  famous: null,
  picture: null,
  ...s,
});

/** Runs code as pasted, with what it leaves open supplied, and returns what it called and with which options. */
async function run(code: string): Promise<{ call: string; options: Record<string, unknown> }> {
  const calls: { call: string; options: Record<string, unknown> }[] = [];
  const names = openNames(code).map((o) => o.name);
  const imported = /^import \{ ([\w, ]+) \} from "@books3d\/core";\n/.exec(code);
  expect(imported, "the code starts with its import").not.toBeNull();
  const api = (imported as RegExpExecArray)[1].split(", ");
  const AsyncFunction = (async () => {}).constructor as new (...args: string[]) => (...args: unknown[]) => Promise<void>;
  const body = code.slice((imported as RegExpExecArray)[0].length);
  // Every name the code uses is either imported or listed as open: anything else throws a ReferenceError.
  const f = new AsyncFunction(...api, ...names, `"use strict";\n${body}`);
  const stub = (call: string) => (_canvas: unknown, options: Record<string, unknown>) => (calls.push({ call, options }), Promise.resolve({}));
  await f(...api.map((n) => (n === "paginate" ? () => ["<p>page</p>"] : stub(n))), ...names.map((n) => `<${n}>`));
  expect(calls).toHaveLength(1);
  return calls[0];
}

const tuned = {
  design: {
    ...DEFAULT_DESIGN,
    binding: "spiral",
    covers: "board",
    cover: "#6b2d2a",
    edges: "gilt",
    ribbon: ["#8a1c1c", "#1c3a8a"],
    thumbIndex: ["A", "B"],
    dark: true,
    leaves: 64,
  } satisfies Design,
  params: { ...DEFAULT_PARAMS, damping: 0.21, curlRad: 5.5 } satisfies Params,
};

describe("the studio's code for a book", () => {
  it("gives only what differs from the defaults, and running it gives the book back", async () => {
    const plain = await run(bookCode(state()));
    expect(plain.call).toBe("createBook");
    expect(plain.options.design).toBeUndefined();
    expect(plain.options.params).toBeUndefined();

    const s = state({ ...tuned, demo: null });
    const { options } = await run(bookCode(s));
    // Laid over the defaults, as createBook lays them, the options are the studio's own again.
    const design = { ...DEFAULT_DESIGN, ...(options.design as Partial<Design>) };
    for (const k of DESIGN_KEYS) expect(design[k], k).toEqual(s.design[k]);
    expect({ ...DEFAULT_PARAMS, ...(options.params as Partial<Params>) }).toEqual(s.params);
  });

  it("names only options the package has", async () => {
    const material: Partial<CoverMaterial> = { grain: "board", foilSpecular: 0.8 };
    const cases: CodeState[] = [
      state(),
      state(tuned),
      state({ ...tuned, look: { material, swatch: "rainbow", varnish: true } }),
      state({ picture: "front", look: { ...PLAIN_LOOK, material } }),
      state({ picture: "wrap" }),
      state({ famous: { title: "The Analects", lang: "zh-Hant", dir: "ltr", pages: ["a", "b"], fonts: [{ family: "Noto Serif TC", url: "/f.woff2" }] } }),
      state({ famous: { title: "The Holy Quran", lang: "ar", dir: "rtl", pages: ["a"], fonts: [] }, picture: "front" }),
      state({ shelf: "row" }),
      state({ shelf: "crate", ...tuned }),
    ];
    for (const s of cases) {
      const { call, options } = await run(bookCode(s));
      expect(call).toBe(s.shelf ? "createShelf" : "createBook");
      const known: readonly string[] = s.shelf ? SHELF_OPTIONS : BOOK_OPTIONS;
      for (const k of Object.keys(options)) expect(known, `option ${k}`).toContain(k);
      for (const k of Object.keys((options.design ?? {}) as object)) expect(Object.keys(DEFAULT_DESIGN), `design.${k}`).toContain(k);
      for (const k of Object.keys((options.params ?? {}) as object)) expect(PARAM_KEYS, `params.${k}`).toContain(k);
      const cover = options.coverArt;
      if (cover && typeof cover === "object") {
        for (const k of Object.keys(cover)) expect(COVER_OPTIONS, `coverArt.${k}`).toContain(k);
        const m = (cover as { material?: object }).material;
        for (const k of Object.keys(m ?? {})) expect(Object.keys(coverMaterial({})), `material.${k}`).toContain(k);
      }
    }
  });
});

describe("the agent brief", () => {
  const code = bookCode(state({ ...tuned, demo: null }));
  const brief = buildAgentBrief(code);

  it("carries the book as it is set up, between the task and the skill", () => {
    const [task, rest] = brief.split("--- THE BOOK I SET UP ---");
    const [book, reference] = rest.split("--- REFERENCE: the @books3d/core agent skill ---");
    expect(book.trim()).toBe(code);
    for (const mark of ['binding: "spiral"', 'cover: "#6b2d2a"', "damping: 0.21", "leaves: 64"]) expect(book).toContain(mark);
    expect(task).toContain("pnpm add @books3d/core");
    // The skill itself, without its frontmatter, and the reference it links to.
    expect(reference).toContain("# @books3d/core");
    expect(reference).not.toMatch(/^library_version:/m);
    expect(reference).toContain("--- REFERENCE: references/options.md ---");
    expect(reference).toContain("| `showThrough` | `0` |");
  });

  it("tells the agent each name the code leaves open, and no other", () => {
    const open = (c: string) =>
      [
        ...buildAgentBrief(c)
          .split("--- THE BOOK I SET UP ---")[0]
          .matchAll(/^ {3}- `(\w+)`:/gm),
      ].map((m) => m[1]);
    expect(open(code)).toEqual(["canvas"]);
    expect(open(bookCode(state()))).toEqual(["canvas", "text"]);
    expect(open(bookCode(state({ picture: "front", look: { ...PLAIN_LOOK, varnish: true } })))).toEqual(["canvas", "text", "picture"]);
    expect(open(bookCode(state({ shelf: "stack" })))).toEqual(["canvas", "books"]);
    expect(open(bookCode(state({ famous: { title: "T", pages: [], fonts: [] } })))).toEqual(["canvas", "pages", "pageStyle", "coverArt"]);
  });
});
