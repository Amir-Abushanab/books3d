import { createBook, DEFAULT_DESIGN, DEFAULT_PARAMS, PARAM_RANGES, type Backend, type Design, type Params } from "@books3d/core";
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
const book = await createBook($<HTMLCanvasElement>("book"), {
  design,
  params,
  backend,
  onPage: (p) => (pageOut.value = `${p} / ${design.leaves}`),
  onOpen: (o) => showOpen(o),
});
pageOut.value = `${book.page} / ${design.leaves}`;
$("prev").addEventListener("click", () => book.prev());
$("next").addEventListener("click", () => book.next());
const goto = $<HTMLInputElement>("goto");
goto.addEventListener("change", () => book.goTo(Number(goto.value)));
const toggle = $<HTMLButtonElement>("toggle");
const showOpen = (o: boolean) => {
  toggle.textContent = o ? "Close" : "Open";
  document.documentElement.classList.toggle("closed", !o);
};
showOpen(book.isOpen);
toggle.addEventListener("click", () => (book.isOpen ? book.close() : book.open()));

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

const look = pane.addFolder({ title: "Book", expanded: false });
const redesign = () => {
  theme();
  book.setDesign(design);
  pageOut.value = `${book.page} / ${design.leaves}`;
  save();
};
look.addBinding(design, "dark").on("change", redesign);
look.addBinding(design, "open", { label: "starts open" }).on("change", redesign);
look.addBinding(design, "leaves", { min: 4, max: 400, step: 1 }).on("change", redesign);
look.addBinding(design, "thickness", { min: 0.5, max: 6 }).on("change", redesign);
look.addBinding(design, "cover").on("change", redesign);
look.addBinding(design, "paper").on("change", redesign);
look.addBinding(design, "ink").on("change", redesign);
look.addBinding(design, "endpaper").on("change", redesign);
look.addBinding(design, "accent").on("change", redesign);
