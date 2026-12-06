import {
  createBook,
  createShelf,
  DEFAULT_DESIGN,
  DEFAULT_PARAMS,
  PARAM_RANGES,
  paginate,
  type Backend,
  type Book,
  type BookContent,
  type Design,
  type Params,
  type Shelf,
  type ShelfBook,
} from "@books3d/core";
import { Pane } from "tweakpane";
import { coverFor } from "./covers.ts";
import { AUTHOR, FRONT, OPENS_AT, STYLE, TEXT, TITLE } from "./demo.ts";
import { RTL_AUTHOR, RTL_STYLE, RTL_TEXT, RTL_TITLE } from "./demo-rtl.ts";

const STORE = "books3d-studio-3";
type Saved = { params: Params; design: Design; demo: boolean; sound: boolean };
const saved = ((): Partial<Saved> => {
  try {
    return JSON.parse(localStorage.getItem(STORE) ?? "{}") as Partial<Saved>;
  } catch {
    return {};
  }
})();
const params: Params = { ...DEFAULT_PARAMS, ...saved.params };
const design: Design = { ...DEFAULT_DESIGN, ...saved.design };
// The demo book's text (or, off, the placeholder pages the engine draws).
const content = { demo: saved.demo ?? true };
// Paper and board sounds (off until turned on in the panel).
const audio = { sound: saved.sound ?? false };
const save = () => {
  try {
    localStorage.setItem(STORE, JSON.stringify({ params, design, demo: content.demo, sound: audio.sound }));
  } catch {
    // Private windows: the studio still works, it just forgets.
  }
};

const query = new URLSearchParams(location.search);
const pick = query.get("backend");
const backend: Backend | "auto" = pick === "webgpu" || pick === "webgl" ? pick : "auto";
// The studio opens in the light theme unless told otherwise (`?dark`, `?light`, `?dark=0`, or the saved setting).
design.dark = query.has("light") ? false : query.has("dark") ? query.get("dark") !== "0" : (saved.design?.dark ?? false);
const theme = () => document.documentElement.classList.toggle("dark", design.dark);
theme();

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
// The demo text, split into pages once its fonts are in (system serifs: at once).
await document.fonts.ready;
// `?rtl`: a right-to-left sample book in Arabic instead (and, on the shelf, two right-to-left books among the others).
const rtl = query.has("rtl");
const rtlBook: BookContent = {
  title: RTL_TITLE,
  author: RTL_AUTHOR,
  lang: "ar",
  dir: "rtl",
  pages: paginate(RTL_TEXT, { style: RTL_STYLE, lang: "ar", dir: "rtl" }),
  pageStyle: RTL_STYLE,
};
// The demo book: its front matter, then the text laid out in pages (both start on a right-hand page).
const demoPages = [...FRONT, ...paginate(TEXT, { style: STYLE })];
const demo: BookContent = rtl ? rtlBook : { title: TITLE, author: AUTHOR, pages: demoPages, pageStyle: STYLE, coverArt: coverFor(TITLE, AUTHOR, 11) };
const shown = (): BookContent => (content.demo ? demo : {});
// Pages given, the book takes as many leaves as they need; the panel's count is for the placeholder.
// The demo book opens at its title page, after its front matter.
const designFor = (): Partial<Design> => (content.demo ? { ...design, leaves: undefined, ...(rtl || design.zine ? {} : { page: OPENS_AT }) } : design);
const pageOut = $<HTMLOutputElement>("page");
// `?read` forces the phone's read mode (otherwise it is on for a coarse pointer on a narrow screen).
const readMode = query.has("read") ? true : "auto";
// `?shelf` shows a shelf of sample books instead of the one being designed.
const asShelf = query.has("shelf");
// Classics in the public domain, each with a cover of its own in one series (covers.ts); the one in
// hand to start with has the demo's pages.
const shelfBooks: ShelfBook[] = (
  [
    ["#3a4a5c", "#e4cf9a", 2.4, 110, "Jane Eyre", "Charlotte Brontë"],
    ["#4f3b2a", "#e8c98a", 2.0, 90, "Wuthering Heights", "Emily Brontë"],
    ["#a8b0a0", "#c4c8cc", 3.3, 150, "Great Expectations", "Charles Dickens"],
    ["#2b3352", "#c9ced6", 2.9, 120, "Moby-Dick", "Herman Melville"],
    ["#6b2d2a", "#e2c27a", 2.2, 80, "Pride and Prejudice", "Jane Austen"],
    ["#e1c66a", "#d8b25c", 3.55, 160, "The Count of Monte Cristo", "Alexandre Dumas"],
    ["#2f4a3a", "#d8c690", 3.4, 150, "Middlemarch", "George Eliot"],
    ["#c9a96e", "#3a2a1a", 2.5, 100, "Frankenstein", "Mary Shelley"],
    ["#456f8f", "#d4d8de", 3.1, 140, "Anna Karenina", "Leo Tolstoy"],
    ["#9a4a3a", "#f2dcae", 2.3, 96, "Treasure Island", "Robert Louis Stevenson"],
    ["#1d1d22", "#c8a25a", 3.0, 160, TITLE, AUTHOR],
    ["#8a5a3c", "#f1dfb0", 1.95, 70, "Walden", "Henry David Thoreau"],
    ["#3d5a7a", "#e8d9a8", 3.0, 130, "The Odyssey", "Homer"],
    ["#d8d2c4", "#8e1a20", 2.3, 90, "Dracula", "Bram Stoker"],
    ["#5a2f4f", "#e6c98a", 2.7, 110, "Little Women", "Louisa May Alcott"],
    ["#24403f", "#d6b36a", 3.2, 140, "Bleak House", "Charles Dickens"],
    ["#7a6a3a", "#1d1c1a", 1.92, 84, "The Time Machine", "H. G. Wells"],
    ["#b8573a", "#f4e4c0", 3.5, 160, "Don Quixote", "Miguel de Cervantes"],
    ["#5d6b4a", "#efe0b0", 2.6, 104, "Emma", "Jane Austen"],
    ["#30303a", "#a51d24", 2.1, 88, "The Scarlet Letter", "Nathaniel Hawthorne"],
    ["#7d8fa0", "#b8c0c8", 2.2, 92, "Persuasion", "Jane Austen"],
  ] as const
).map(([cover, accent, thickness, leaves, title, author], i) => ({
  ...design,
  cover,
  accent,
  thickness,
  leaves,
  open: false,
  // Each opens a few leaves in, as the demo book opens at its title page.
  page: OPENS_AT,
  title,
  author,
  coverArt: coverFor(title, author, i + 1),
  ...(i === 10 ? { pages: demoPages, pageStyle: STYLE, leaves: undefined } : {}),
}));
if (rtl) {
  shelfBooks.splice(13, 0, { ...design, cover: "#1f4a4a", accent: "#e0c07a", thickness: 2.0, open: false, ...rtlBook, leaves: undefined });
  shelfBooks.splice(16, 0, {
    ...design,
    cover: "#4a2f2a",
    accent: "#e8d2a0",
    thickness: 2.2,
    leaves: 96,
    open: false,
    title: "ספר הדוגמאות",
    author: "כותב",
    lang: "he",
    dir: "rtl",
  });
}
let selectedNow = 10;
// The page counter: leaves on the left, of how many.
const showPage = () => {
  const b = asShelf ? shelfBooks[selectedNow] : undefined;
  const pages = asShelf ? b?.pages : shown().pages;
  const leaves = pages ? Math.max(4, Math.ceil(pages.length / 2) + 2) : (b?.leaves ?? design.leaves);
  pageOut.value = `${target.page} / ${leaves}`;
};
const target: Book | Shelf = asShelf
  ? await createShelf($<HTMLCanvasElement>("book"), {
      books: shelfBooks,
      selected: 10,
      params,
      backend,
      readMode,
      sound: audio.sound,
      hint: true,
      onPage: () => showPage(),
      onOpen: (o) => showOpen(o),
      onSelect: (i) => {
        selectedNow = i;
        showPage();
      },
    })
  : await createBook($<HTMLCanvasElement>("book"), {
      ...shown(),
      design: designFor(),
      params,
      backend,
      readMode,
      sound: audio.sound,
      onPage: () => showPage(),
      onOpen: (o) => showOpen(o),
    });
const book = target;
showPage();
// The buttons turn the way they point: a right-to-left book reads on to the left.
const rtlNow = () => (asShelf ? shelfBooks[selectedNow]?.dir : shown().dir) === "rtl";
$("prev").addEventListener("click", () => book.flip(rtlNow() ? 1 : -1));
$("next").addEventListener("click", () => book.flip(rtlNow() ? -1 : 1));
const goto = $<HTMLInputElement>("goto");
goto.addEventListener("change", () => book.goTo(Number(goto.value)));
const toggle = $<HTMLButtonElement>("toggle");
const showOpen = (o: boolean) => {
  toggle.textContent = o ? "Close" : "Open";
  document.documentElement.classList.toggle("closed", !o);
};
showOpen(book.isOpen);
toggle.addEventListener("click", () => (book.isOpen ? book.close() : book.open()));
const view = $<HTMLAnchorElement>("view");
view.textContent = asShelf ? "Book" : "Shelf";
view.href = (() => {
  const q = new URLSearchParams(location.search);
  if (asShelf) q.delete("shelf");
  else q.set("shelf", "");
  return `?${q.toString().replace(/=(&|$)/g, "$1")}`;
})();

const pane = new Pane({ title: `Book Studio (${book.backend})`, expanded: !query.has("nopanel") });
pane.addBinding(audio, "sound").on("change", () => {
  book.setSound(audio.sound);
  save();
});
const folders: [string, (keyof Params)[]][] = [
  ["Leaf", ["stiffness", "damping", "tipFold", "timeScale"]],
  [
    "Shape",
    [
      "stackThickness",
      "sweepMaxDeg",
      "pageFrontPower",
      "stackFrontPower",
      "endReverse",
      "reversePower",
      "flop",
      "tipFlop",
      "tipFlopFrom",
      "tipFlopFalloff",
      "tipFlopBand",
      "thinHead",
      "thinTurnStart",
      "thinTurnEnd",
      "thinRampStart",
      "thinFrontRelax",
      "thinCurlEase",
    ],
  ],
  ["Drag curl", ["curlRad", "curlPower", "foldTiltDeg", "pivotU", "pivotV", "span", "stretch", "hoverFrac"]],
  ["Pointer and push", ["halfTurnWidth", "pushEase", "edgeCurl", "edgeEasePower", "maxReading"]],
];
for (const [title, keys] of folders) {
  const folder = pane.addFolder({ title, expanded: title === "Leaf" });
  for (const key of keys) {
    const [min, max, step] = PARAM_RANGES[key];
    folder.addBinding(params, key, { min, max, step }).on("change", () => {
      book.setParams({ [key]: params[key] });
      save();
    });
  }
}
pane.addButton({ title: "Reset feel" }).on("click", () => {
  Object.assign(params, DEFAULT_PARAMS);
  book.setParams(params);
  pane.refresh();
  save();
});
pane.addButton({ title: "Copy as JSON" }).on("click", () => void navigator.clipboard.writeText(JSON.stringify(params, null, 2)));

const look = pane.addFolder({ title: "Book", expanded: false, hidden: asShelf });
const redesign = () => {
  theme();
  if (!("setDesign" in book)) return;
  book.setDesign(designFor());
  showPage();
  save();
};
look.addBinding(content, "demo", { label: "demo text" }).on("change", () => {
  if (!("setContent" in book)) return;
  if (!content.demo) book.setDesign(design);
  book.setContent(shown());
  showPage();
  save();
});
look.addBinding(design, "dark").on("change", redesign);
look.addBinding(design, "open", { label: "starts open" }).on("change", redesign);
look.addBinding(design, "zine").on("change", () => {
  // A zine is a thin booklet of a few leaves.
  if (design.zine) Object.assign(design, { leaves: Math.min(design.leaves, 16), thickness: 0.4, page: Math.min(design.page, 2) });
  redesign();
  pane.refresh();
});
look.addBinding(design, "leaves", { min: 4, max: 400, step: 1 }).on("change", redesign);
look.addBinding(design, "thickness", { min: 0.5, max: 6 }).on("change", redesign);
look.addBinding(design, "cover").on("change", redesign);
look.addBinding(design, "paper").on("change", redesign);
look.addBinding(design, "ink").on("change", redesign);
look.addBinding(design, "endpaper").on("change", redesign);
look.addBinding(design, "accent").on("change", redesign);
