import { createBook, DEFAULT_DESIGN, DEFAULT_PARAMS, type Design, type Params } from "@books3d/core";
import { Pane } from "tweakpane";

const STORE = "books3d-studio";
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

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const pageOut = $<HTMLOutputElement>("page");
const book = await createBook($<HTMLCanvasElement>("book"), {
  design,
  params,
  onPage: (p) => (pageOut.value = `${p} / ${design.leaves}`),
});
pageOut.value = `${book.page} / ${design.leaves}`;
$("prev").addEventListener("click", () => book.prev());
$("next").addEventListener("click", () => book.next());

const pane = new Pane({ title: `Book Studio (${book.backend})` });
const feel = pane.addFolder({ title: "Feel" });
const ranges: { [K in keyof Params]: [number, number, number?] } = {
  hz: [60, 240, 1],
  substeps: [1, 12, 1],
  gravity: [0, 80],
  bend: [0.00001, 0.002],
  root: [0.001, 0.5],
  rootLean: [0, 1.57],
  damping: [0, 5],
  air: [0, 30],
  hold: [0.00005, 0.01],
  snap: [0, 20],
  turn: [0, 60],
  flick: [0, 10],
  thickness: [0.001, 0.012],
  gutter: [0.02, 0.4],
  friction: [0, 1],
};
for (const key of Object.keys(ranges) as (keyof Params)[]) {
  const [min, max, step] = ranges[key];
  feel.addBinding(params, key, { min, max, step }).on("change", () => {
    book.setParams({ [key]: params[key] });
    save();
  });
}
feel.addButton({ title: "Reset feel" }).on("click", () => {
  Object.assign(params, DEFAULT_PARAMS);
  book.setParams(params);
  pane.refresh();
  save();
});
feel.addButton({ title: "Copy as JSON" }).on("click", () => void navigator.clipboard.writeText(JSON.stringify(params, null, 2)));

const look = pane.addFolder({ title: "Book", expanded: false });
const redesign = () => {
  book.setDesign(design);
  pageOut.value = `${book.page} / ${design.leaves}`;
  save();
};
look.addBinding(design, "leaves", { min: 2, max: 40, step: 1 }).on("change", redesign);
look.addBinding(design, "body", { min: 0, max: 300, step: 1 }).on("change", redesign);
look.addBinding(design, "boards").on("change", redesign);
look.addBinding(design, "aspect", { min: 0.6, max: 2 }).on("change", redesign);
look.addBinding(design, "cover").on("change", redesign);
look.addBinding(design, "paper").on("change", redesign);
look.addBinding(design, "ink").on("change", redesign);
