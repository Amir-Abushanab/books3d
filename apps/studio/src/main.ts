import {
  createBook,
  createShelf,
  DEFAULT_DESIGN,
  DEFAULT_PARAMS,
  PARAM_RANGES,
  type Backend,
  type Book,
  type Design,
  type Params,
  type Shelf,
} from "@books3d/core";
import { Pane } from "tweakpane";

const STORE = "books3d-studio-3";
type Saved = { params: Params; design: Design };
const saved = ((): Partial<Saved> => {
  try {
    return JSON.parse(localStorage.getItem(STORE) ?? "{}") as Partial<Saved>;
  } catch {
    return {};
  }
})();
const params: Params = { ...DEFAULT_PARAMS, ...saved.params };
const design: Design = { ...DEFAULT_DESIGN, ...saved.design };
const save = () => {
  try {
    localStorage.setItem(STORE, JSON.stringify({ params, design }));
  } catch {
    // Private windows: the studio still works, it just forgets.
  }
};

const query = new URLSearchParams(location.search);
const pick = query.get("backend");
const backend: Backend | "auto" = pick === "webgpu" || pick === "webgl" ? pick : "auto";
// The studio opens in the dark theme unless told otherwise (`?light`, `?dark=0`, or the saved setting).
design.dark = query.has("light") ? false : query.has("dark") ? query.get("dark") !== "0" : (saved.design?.dark ?? true);
const theme = () => document.documentElement.classList.toggle("dark", design.dark);
theme();

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const pageOut = $<HTMLOutputElement>("page");
// `?read` forces the phone's read mode (otherwise it is on for a coarse pointer on a narrow screen).
const readMode = query.has("read") ? true : "auto";
// `?shelf` shows a shelf of sample books instead of the one being designed.
const asShelf = query.has("shelf");
const shelfBooks: Partial<Design>[] = [
  ["#2b3352", "#b89450", 2.6, 120],
  ["#6b2d2a", "#e2c27a", 1.8, 80],
  ["#2f4a3a", "#d8c690", 3.2, 150],
  ["#c9a96e", "#3a2a1a", 2.2, 100],
  ["#1d1d22", "#c8a25a", 3.4, 160],
  ["#8a5a3c", "#f1dfb0", 1.6, 70],
  ["#3d5a7a", "#e8d9a8", 2.8, 130],
  ["#d8d2c4", "#7a2a2a", 2.0, 90],
  ["#5a2f4f", "#e6c98a", 2.4, 110],
  ["#24403f", "#d6b36a", 3.0, 140],
  ["#7a6a3a", "#1d1c1a", 1.9, 84],
].map(([cover, accent, thickness, leaves]) => ({ ...design, cover, accent, thickness, leaves, open: false }) as Partial<Design>);
let selectedNow = 4;
const leavesNow = () => (asShelf ? (shelfBooks[selectedNow]?.leaves ?? design.leaves) : design.leaves);
const target: Book | Shelf = asShelf
  ? await createShelf($<HTMLCanvasElement>("book"), {
      books: shelfBooks,
      selected: 4,
      params,
      backend,
      readMode,
      hint: true,
      onPage: (p) => (pageOut.value = `${p} / ${leavesNow()}`),
      onOpen: (o) => showOpen(o),
      onSelect: (i) => {
        selectedNow = i;
        pageOut.value = `${target.page} / ${leavesNow()}`;
      },
    })
  : await createBook($<HTMLCanvasElement>("book"), {
      design,
      params,
      backend,
      readMode,
      onPage: (p) => (pageOut.value = `${p} / ${design.leaves}`),
      onOpen: (o) => showOpen(o),
    });
const book = target;
pageOut.value = `${book.page} / ${leavesNow()}`;
$("prev").addEventListener("click", () => book.flip(-1));
$("next").addEventListener("click", () => book.flip(1));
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
  book.setDesign(design);
  pageOut.value = `${book.page} / ${design.leaves}`;
  save();
};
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
