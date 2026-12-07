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
  type Cover,
  type CoverMaterial,
  type Design,
  type Params,
  type Shelf,
  type ShelfBook,
} from "@books3d/core";
import { Pane, type FolderApi } from "tweakpane";
import { coverFor } from "./covers.ts";
import { AUTHOR, FRONT, OPENS_AT, STYLE, TEXT, TITLE } from "./demo.ts";
import { RTL_AUTHOR, RTL_STYLE, RTL_TEXT, RTL_TITLE } from "./demo-rtl.ts";
import { DESIGN, FEEL, GRAIN_HINT, MATERIAL } from "./knobs.ts";
import { ACCEPT, decode, DEFAULT_PLACEMENT, loadMedia, mediaCover, saveMedia, type Decoded, type MediaFile, type Placement } from "./media.ts";
import { CATEGORIES, matches, PLAIN_LOOK, PRESETS, type Category, type Look, type Preset } from "./presets.ts";
import { buttons, explain, flash, h, mount, note, segmented, type Blade } from "./ui.ts";
import "./studio.css";

const STORE = "books3d-studio-3";
type Saved = {
  params: Params;
  design: Design;
  demo: boolean;
  sound: boolean;
  look: Look;
  /** The preset last picked of each kind. */
  presets: Partial<Record<Category, string>>;
  tab: Category;
  /** How each cover picture is laid ("book", or "shelf:<title>"). */
  placements: Record<string, Placement>;
  folds: Record<string, boolean>;
  hints: boolean;
};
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
// What the cover is made of beyond its colours (none: the drawn cover's own).
let look: Look = { ...PLAIN_LOOK, ...saved.look };
const ui = {
  presets: { feel: "hardcover", cover: "drawn", paper: "white", ...saved.presets } as Partial<Record<Category, string>>,
  tab: saved.tab ?? ("feel" as Category),
  placements: { ...saved.placements } as Record<string, Placement>,
  folds: { ...saved.folds } as Record<string, boolean>,
  hints: saved.hints ?? false,
};
const save = () => {
  try {
    localStorage.setItem(
      STORE,
      JSON.stringify({
        params,
        design,
        demo: content.demo,
        sound: audio.sound,
        look,
        presets: ui.presets,
        tab: ui.tab,
        placements: ui.placements,
        folds: ui.folds,
        hints: ui.hints,
      }),
    );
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
const pageOut = $<HTMLOutputElement>("page");
// `?read` forces the phone's read mode (otherwise it is on for a coarse pointer on a narrow screen).
const readMode = query.has("read") ? true : "auto";
const reading = readMode === true || (matchMedia("(pointer: coarse)").matches && innerWidth < 700);
// `?shelf` shows a shelf of sample books instead of the one being designed.
const asShelf = query.has("shelf");

// ---------------------------------------------------------------------------------------------
// Cover pictures: the book's own ("book"), or each shelf book's ("shelf:<title>").

const pictures = new Map<string, { file: MediaFile; decoded: Decoded }>();
const placement = (key: string): Placement => (ui.placements[key] ??= { ...DEFAULT_PLACEMENT });
async function restorePicture(key: string): Promise<void> {
  const file = await loadMedia(key);
  if (!file) return;
  try {
    pictures.set(key, { file, decoded: await decode(file) });
  } catch {
    // A file this browser can't decode any more: the drawn cover it is.
  }
}

/** The material the drawn cover of `title` has (the series' own), or the engine's default. */
const ownMaterial = (title?: string): Partial<CoverMaterial> => (title ? (coverFor(title, "", 0).material ?? {}) : {});

// ---------------------------------------------------------------------------------------------
// The book being designed.

const demoCover = (): Cover => coverFor(TITLE, AUTHOR, 11, look);
/** The book's cover: its picture, the drawn one in the look, or (no demo text) the engine's lettered one in the look's material. */
const coverArt = (): Cover | undefined => {
  const pic = pictures.get("book");
  const titled = content.demo && !rtl;
  if (pic) {
    const p = placement("book");
    return mediaCover(
      pic.file,
      pic.decoded,
      { ...p, stamp: p.stamp && titled },
      {
        title: TITLE,
        author: AUTHOR,
        no: 11,
        material: look.material ?? ownMaterial(titled ? TITLE : undefined),
        holo: look.swatch === "rainbow",
      },
    );
  }
  if (titled) return demoCover();
  return look.material ? { material: look.material } : undefined;
};
const demo = (): BookContent =>
  rtl ? { ...rtlBook, coverArt: coverArt() } : { title: TITLE, author: AUTHOR, pages: demoPages, pageStyle: STYLE, coverArt: coverArt() };
const shown = (): BookContent => (content.demo ? demo() : { coverArt: coverArt() });
// Pages given, the book takes as many leaves as they need; the panel's count is for the placeholder.
// The demo book opens at its title page, after its front matter.
const designFor = (): Partial<Design> => (content.demo ? { ...design, leaves: undefined, ...(rtl || design.zine ? {} : { page: OPENS_AT }) } : design);

// ---------------------------------------------------------------------------------------------
// The shelf: classics in the public domain, each with a cover of its own in one series (covers.ts);
// the one in hand to start with has the demo's pages.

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
/** The series' own covers, to go back to. */
const drawnCovers = shelfBooks.map((b) => b.coverArt);
const shelfKey = (i: number) => `shelf:${shelfBooks[i]?.title ?? i}`;
/** Shelf book `i`'s cover: its picture, else the series'. */
const shelfCover = (i: number): Cover | undefined => {
  const pic = pictures.get(shelfKey(i));
  const b = shelfBooks[i];
  if (!pic || !b) return drawnCovers[i];
  return mediaCover(pic.file, pic.decoded, placement(shelfKey(i)), {
    title: b.title ?? "",
    author: b.author ?? "",
    no: i + 1,
    material: drawnCovers[i]?.material ?? {},
    holo: false,
  });
};

if (asShelf) await Promise.all(shelfBooks.map((_, i) => restorePicture(shelfKey(i))));
else await restorePicture("book");
if (asShelf) shelfBooks.forEach((b, i) => (b.coverArt = shelfCover(i)));

let selectedNow = 10;
// The page counter: leaves on the left, of how many.
const showPage = () => {
  const b = asShelf ? shelfBooks[selectedNow] : undefined;
  const pages = asShelf ? b?.pages : shown().pages;
  const leaves = pages ? Math.max(4, Math.ceil(pages.length / 2) + 2) : (b?.leaves ?? design.leaves);
  pageOut.value = `${target.page} / ${leaves}`;
};
const makeShelf = (canvas: HTMLCanvasElement, selected: number, hint: boolean) =>
  createShelf(canvas, {
    books: shelfBooks,
    selected,
    params,
    backend,
    readMode,
    sound: audio.sound,
    hint,
    onPage: () => showPage(),
    onOpen: (o) => showOpen(o),
    onSelect: (i) => {
      selectedNow = i;
      showPage();
      panel.inHand();
    },
  });
let target: Book | Shelf = asShelf
  ? await makeShelf($<HTMLCanvasElement>("book"), 10, true)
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
showPage();
/** A shelf can't change a book's cover in place: it is put up again on a fresh canvas, the same book in hand. */
let rebuilding: Promise<void> = Promise.resolve();
const rebuildShelf = () =>
  (rebuilding = rebuilding.then(async () => {
    const old = target as Shelf;
    const selected = old.selected;
    shelfBooks.forEach((b, i) => {
      b.coverArt = shelfCover(i);
      b.dark = design.dark;
    });
    old.destroy();
    const canvas = old.canvas.cloneNode(false) as HTMLCanvasElement;
    old.canvas.replaceWith(canvas);
    target = await makeShelf(canvas, selected, false);
    showPage();
    showOpen(target.isOpen);
  }));
// The buttons turn the way they point: a right-to-left book reads on to the left.
const rtlNow = () => (asShelf ? shelfBooks[selectedNow]?.dir : shown().dir) === "rtl";
$("prev").addEventListener("click", () => target.flip(rtlNow() ? 1 : -1));
$("next").addEventListener("click", () => target.flip(rtlNow() ? -1 : 1));
const goto = $<HTMLInputElement>("goto");
goto.addEventListener("change", () => target.goTo(Number(goto.value)));
const toggle = $<HTMLButtonElement>("toggle");
function showOpen(o: boolean) {
  toggle.textContent = o ? "Close" : "Open";
  document.documentElement.classList.toggle("closed", !o);
}
showOpen(target.isOpen);
toggle.addEventListener("click", () => (target.isOpen ? target.close() : target.open()));
const view = $<HTMLAnchorElement>("view");
view.textContent = asShelf ? "Book" : "Shelf";
view.href = (() => {
  const q = new URLSearchParams(location.search);
  if (asShelf) q.delete("shelf");
  else q.set("shelf", "");
  return `?${q.toString().replace(/=(&|$)/g, "$1")}`;
})();

// ---------------------------------------------------------------------------------------------
// Changes.

const single = (): Book | null => (asShelf ? null : (target as Book));
const redesign = () => {
  theme();
  const b = single();
  if (b) {
    b.setDesign(designFor());
    showPage();
  } else void rebuildShelf();
  save();
};
/** A zine is a thin booklet of a few leaves. */
const zineFit = () => {
  if (design.zine) Object.assign(design, { leaves: Math.min(design.leaves, 16), thickness: 0.4, page: Math.min(design.page, 2) });
};
// The cover drawn again (pages too, as `setContent` does): at most every tenth of a second while a slider moves.
let recoverAt = 0;
let recoverTimer: ReturnType<typeof setTimeout> | undefined;
const recover = () => {
  clearTimeout(recoverTimer);
  const go = () => {
    recoverAt = performance.now();
    single()?.setContent(shown());
    showPage();
  };
  const wait = recoverAt + 120 - performance.now();
  if (wait <= 0) go();
  else recoverTimer = setTimeout(go, wait);
};
/** The cover picture for `key` (null: back to the drawn cover). */
async function setPicture(key: string, file: MediaFile | null): Promise<string | null> {
  let error: string | null = null;
  if (file) {
    let decoded: Decoded;
    try {
      decoded = await decode(file);
    } catch (e) {
      return (e as Error).message;
    }
    pictures.get(key)?.decoded.dispose();
    pictures.set(key, { file, decoded });
    if (!(await saveMedia(key, file))) error = "Shown, but not kept: this browser's storage is unavailable.";
  } else {
    pictures.get(key)?.decoded.dispose();
    pictures.delete(key);
    await saveMedia(key, null);
  }
  if (asShelf) await rebuildShelf();
  else recover();
  save();
  return error;
}
const placed = () => {
  save();
  if (asShelf) void rebuildShelf();
  else recover();
};

// ---------------------------------------------------------------------------------------------
// The material, with every value filled in (the engine's defaults, `materialArray` in core's covers.ts).

type FullMaterial = Required<CoverMaterial>;
const CLOTH_DEFAULTS: Record<
  CoverMaterial["grain"],
  Pick<FullMaterial, "clothGloss" | "clothSheen" | "clothWeave" | "clothFibre" | "clothSheenRoughness" | "clothWrap">
> = {
  cloth: { clothGloss: 0.3, clothSheen: 0.6, clothWeave: 0.3, clothFibre: 0.05, clothSheenRoughness: 0.55, clothWrap: 0.3 },
  board: { clothGloss: 0.6, clothSheen: 0.2, clothWeave: 0.18, clothFibre: 0.03, clothSheenRoughness: 0.75, clothWrap: 0.2 },
  paper: { clothGloss: 0.7, clothSheen: 0.15, clothWeave: 0.12, clothFibre: 0.02, clothSheenRoughness: 0.8, clothWrap: 0.15 },
  none: { clothGloss: 1, clothSheen: 0, clothWeave: 0, clothFibre: 0, clothSheenRoughness: 0.6, clothWrap: 0 },
};
const full = (m: Partial<CoverMaterial>): FullMaterial => {
  const grain = m.grain ?? "cloth";
  return {
    grain,
    shininess: 8,
    reflectiveness: 0.35,
    grainBump: 0.05,
    embossBump: 0.12,
    foilSpecular: 0.4,
    foilDetail: 2,
    foilOpacity: 1,
    foilOffset: 0,
    foilSilver: 0,
    glossOpacity: 0.06,
    glossSpecular: 0.5,
    glitter: 0,
    ...CLOTH_DEFAULTS[grain],
    ...m,
  };
};
/** The material the cover has now. */
const materialNow = (): FullMaterial => full(look.material ?? ownMaterial(content.demo && !rtl ? TITLE : undefined));
const mat: FullMaterial = materialNow();

// ---------------------------------------------------------------------------------------------
// The panel.

const host = h("div", { id: "panel" });
document.body.append(host);
host.classList.toggle("b3-hints-all", ui.hints);
const pane = new Pane({ container: host, title: `Book Studio (${target.backend})`, expanded: !query.has("nopanel") });

const section = (title: string, expanded: boolean, parent: FolderApi | Pane = pane): FolderApi => {
  const f = parent.addFolder({ title, expanded: ui.folds[title] ?? expanded });
  if (parent === pane) f.element.classList.add("b3-section");
  f.on("fold", (e) => {
    ui.folds[title] = e.expanded;
    save();
  });
  return f;
};
const refreshers: (() => void)[] = [];
// While the panel reads the model back, its bindings' change events are the panel's own.
let syncing = false;
const lookUi = { varnish: look.varnish };
const refresh = () => {
  syncing = true;
  try {
    Object.assign(mat, materialNow());
    lookUi.varnish = look.varnish;
    pane.refresh();
    for (const r of refreshers) r();
  } finally {
    syncing = false;
  }
};
/** A binding's change handler, quiet while the panel refreshes. */
const onChange = (b: ReturnType<FolderApi["addBinding"]>, f: () => void) =>
  b.on("change", () => {
    if (!syncing) f();
  });
/** A knob was turned: its preset (if any) now shows as modified. */
const edited = () => {
  for (const r of refreshers) r();
  save();
};

// Presets -------------------------------------------------------------------------------------

const presetsFolder = section("Presets", true);
// A shelf takes the feel only (its books keep their own covers and paper).
const shownPresets = (c: Category) => PRESETS.filter((p) => p.category === c && !(asShelf && (p.bookOnly || c !== "feel")));
const tabs = CATEGORIES.filter((c) => shownPresets(c.id).length);
if (!tabs.some((t) => t.id === ui.tab)) ui.tab = "feel";
const tabRow = h("div.b3-tabs", { role: "tablist", "aria-label": "Preset kind" });
tabRow.style.setProperty("--n", String(tabs.length));
const tiles = h("div.b3-tiles", { role: "tabpanel" });
const status = h("p.b3-status", { "aria-live": "polite" });
const swatchOf = (p: Preset): string | null => {
  if (p.category === "cover") {
    const c = p.design.cover ?? DEFAULT_DESIGN.cover;
    const a = p.design.accent ?? DEFAULT_DESIGN.accent;
    const foil = p.look?.swatch === "rainbow" ? "linear-gradient(90deg,#f7a,#fd7,#7f9,#7cf,#c8f)" : a;
    return `linear-gradient(${foil}, ${foil}) 4px 6px / 9px 2px no-repeat, linear-gradient(${foil}, ${foil}) 6px 10px / 5px 1px no-repeat, ${c}`;
  }
  if (p.category === "paper") {
    const ink = p.design.ink ?? DEFAULT_DESIGN.ink;
    return `repeating-linear-gradient(transparent 0 4px, ${ink} 4px 5px) 3px 5px / 10px 13px no-repeat, ${p.design.paper}`;
  }
  return null;
};
const applyPreset = (p: Preset) => {
  if (p.category === "feel") {
    Object.assign(params, DEFAULT_PARAMS, p.params);
    target.setParams(params);
  }
  if (p.look) look = structuredClone(p.look);
  if (!asShelf) {
    Object.assign(design, p.design);
    zineFit();
    redesign();
    if (p.look) recover();
  }
  ui.presets[p.category] = p.id;
  refresh();
  save();
};
const renderTiles = () => {
  tabRow.replaceChildren(
    ...tabs.map((t) => {
      const b = h("button.b3-tab", { type: "button", role: "tab", "aria-selected": String(t.id === ui.tab), text: t.label });
      b.classList.toggle("is-on", t.id === ui.tab);
      b.addEventListener("click", () => {
        ui.tab = t.id;
        renderTiles();
        save();
      });
      return b;
    }),
  );
  tiles.replaceChildren(
    ...shownPresets(ui.tab).map((p) => {
      const sw = swatchOf(p);
      const tile = h(
        "button.b3-tile",
        { type: "button", "data-preset": p.id, title: p.description },
        sw ? h("span.b3-tile-sw", { "aria-hidden": "true", style: `background: ${sw}` }) : null,
        h(
          "span.b3-tile-text",
          {},
          h("span.b3-tile-name", { text: p.name }),
          h("span.b3-tile-desc", { text: p.description }),
          h("span.b3-tile-mod", { text: "Modified" }),
        ),
      );
      tile.addEventListener("click", () => applyPreset(p));
      return tile;
    }),
  );
  markPresets();
};
const markPresets = () => {
  const words: string[] = [];
  for (const t of tabs) {
    const p = PRESETS.find((x) => x.id === ui.presets[t.id]);
    const mod = p ? !matches(p, params, design, look) : false;
    if (p) words.push(`${t.label}: ${p.name}${mod ? " (modified)" : ""}`);
    if (t.id !== ui.tab) continue;
    for (const tile of tiles.querySelectorAll<HTMLElement>(".b3-tile")) {
      const on = tile.dataset.preset === p?.id;
      tile.classList.toggle("is-on", on);
      tile.classList.toggle("is-modified", on && mod);
      tile.setAttribute("aria-pressed", String(on));
    }
  }
  status.textContent = words.join(" · ");
};
refreshers.push(markPresets);
mount(presetsFolder, tabRow);
mount(presetsFolder, tiles);
mount(presetsFolder, status);
renderTiles();
const hintsToggle = presetsFolder.addBinding(ui, "hints", { label: "explain knobs" });
explain(hintsToggle, "explain knobs", "Opens the line under every knob at once. Each knob's i button opens its own.");
onChange(hintsToggle, () => {
  host.classList.toggle("b3-hints-all", ui.hints);
  save();
});

// Cover ---------------------------------------------------------------------------------------

const coverFolder = section(asShelf ? "Cover of the book in hand" : "Cover", !asShelf);
const pictureKey = () => (asShelf ? shelfKey(selectedNow) : "book");
const placementNow = { ...placement(pictureKey()) };
// The picture.
const preview = h("span.b3-drop-preview");
const dropText = h("span", {});
const drop = h("button.b3-drop", { type: "button" }, preview, dropText);
const error = h("p.b3-error", { role: "alert" });
error.hidden = true;
const picker = h("input", { type: "file", accept: ACCEPT, hidden: true });
let previewUrl = "";
let previewOf: Blob | null = null;
const showPicture = () => {
  const pic = pictures.get(pictureKey());
  if (pic?.file.blob === previewOf && previewOf) return;
  URL.revokeObjectURL(previewUrl);
  previewUrl = "";
  previewOf = pic?.file.blob ?? null;
  if (pic) {
    previewUrl = URL.createObjectURL(pic.file.blob);
    const media =
      pic.decoded.kind === "video"
        ? h("video", { src: previewUrl, muted: true, loop: true, autoplay: true, playsinline: true })
        : h("img", { src: previewUrl, alt: "" });
    preview.replaceChildren(media);
    dropText.replaceChildren(pic.file.name, h("small", { text: `${pic.decoded.label}. Drop or choose another to replace it.` }));
  } else {
    preview.replaceChildren();
    dropText.replaceChildren(
      "Drop a photo, GIF or video here",
      h("small", { text: asShelf ? "or choose a file for the book in hand." : "or choose a file. JPEG, PNG, WebP, AVIF, GIF, MP4 or WebM." }),
    );
  }
};
const take = async (file: File | undefined) => {
  if (!file) return;
  if (!/^(image|video)\//.test(file.type)) {
    error.textContent = `${file.name} isn't a picture or a video.`;
    error.hidden = false;
    return;
  }
  drop.disabled = true;
  const message = await setPicture(pictureKey(), { blob: file, name: file.name });
  drop.disabled = false;
  error.textContent = message ?? "";
  error.hidden = !message;
  showPicture();
  showPlacement();
  markPresets();
};
drop.addEventListener("click", () => picker.click());
picker.addEventListener("change", () => {
  void take(picker.files?.[0]);
  picker.value = "";
});
for (const el of [drop, document.body]) {
  el.addEventListener("dragover", (e) => {
    if (!e.dataTransfer?.types.includes("Files")) return;
    e.preventDefault();
    drop.classList.add("is-over");
  });
  el.addEventListener("dragleave", () => drop.classList.remove("is-over"));
  el.addEventListener("drop", (e) => {
    e.preventDefault();
    e.stopPropagation();
    drop.classList.remove("is-over");
    void take(e.dataTransfer?.files[0]);
  });
}
mount(coverFolder, h("div", {}, drop, picker, error));
const pictureBlades: Blade[] = [];
const fitRow = segmented(
  coverFolder,
  "fit",
  [
    { value: "cover", label: "Fill", title: "Fill the area, cropping what runs over" },
    { value: "contain", label: "Whole", title: "Show the whole picture, the cloth round it" },
  ],
  () => placementNow.fit,
  (v) => {
    placementNow.fit = v;
    commitPlacement();
  },
);
explain(fitRow, "fit", "Fill covers the area and crops what runs over; Whole shows all of it, with the cover colour round it.", "fit");
const wrapRow = segmented(
  coverFolder,
  "covers",
  [
    { value: "front", label: "Front", title: "The front board only" },
    { value: "wrap", label: "All round", title: "Back board, spine and front board" },
  ],
  () => placementNow.wrap,
  (v) => {
    placementNow.wrap = v;
    commitPlacement();
  },
);
explain(wrapRow, "covers", "Front puts it on the front board, the rest in the cover colour; All round wraps it over the back, spine and front.");
const across = coverFolder.addBinding(placementNow, "x", { label: "across", min: 0, max: 1, step: 0.01 });
explain(across, "across", "Where the picture sits from left to right: what a crop keeps, or where a smaller picture stands.");
const down = coverFolder.addBinding(placementNow, "y", { label: "down", min: 0, max: 1, step: 0.01 });
explain(down, "down", "Where the picture sits from top to bottom: what a crop keeps, or where a smaller picture stands.");
const stamp = coverFolder.addBinding(placementNow, "stamp", { label: "stamp title" });
explain(stamp, "stamp title", "Stamps the title and author over the picture in foil, as the series sets them, with the spine lettered too.");
const gloss = coverFolder.addBinding(placementNow, "gloss", { label: "varnish" });
explain(gloss, "varnish", "Varnishes the picture: it shines like a laminated print and hides the cloth's grain under it.");
const remove = buttons(coverFolder, [
  {
    label: "Back to the drawn cover",
    title: "Forget the picture and draw the cover again",
    onClick: () => {
      void setPicture(pictureKey(), null).then(() => {
        showPicture();
        showPlacement();
      });
    },
  },
]);
const movingNote = note(coverFolder, "A video or an animated image is stretched over the area it covers, so fit and place apply to photos only.");
pictureBlades.push(fitRow, wrapRow, across, down, stamp, gloss, remove);
function commitPlacement() {
  ui.placements[pictureKey()] = { ...placementNow };
  placed();
}
for (const b of [across, down, stamp, gloss]) onChange(b, commitPlacement);
const showPlacement = () => {
  Object.assign(placementNow, placement(pictureKey()));
  const has = pictures.has(pictureKey());
  const moving = has && pictures.get(pictureKey())?.decoded.kind !== "photo";
  for (const b of pictureBlades) b.hidden = !has;
  for (const b of [fitRow, across, down]) b.hidden = !has || moving;
  movingNote.hidden = !moving;
  stamp.hidden = !has || (!asShelf && (!content.demo || rtl));
  fitRow.refresh();
  wrapRow.refresh();
  across.refresh();
  down.refresh();
  stamp.refresh();
  gloss.refresh();
};
showPicture();
showPlacement();

// The colours and the material (the book being designed only).
if (!asShelf) {
  const colours = section("Colours", true, coverFolder);
  for (const key of ["cover", "accent"] as const) {
    const b = colours.addBinding(design, key, { label: key === "cover" ? "cloth" : "foil" });
    explain(b, key, DESIGN[key] ?? "", key);
    onChange(b, () => {
      redesign();
      edited();
    });
  }
  const swatchRow = segmented(
    colours,
    "foil swatch",
    [
      { value: "auto", label: "Own", title: "The drawn cover's own" },
      { value: "metal", label: "Metal", title: "A metal of the foil colour" },
      { value: "rainbow", label: "Rainbow", title: "A rainbow: holographic with silver foil" },
    ],
    () => look.swatch,
    (v) => {
      look = { ...look, swatch: v };
      recover();
      edited();
    },
  );
  explain(
    swatchRow,
    "foil swatch",
    "The colours foil runs through as the board turns: the drawn cover's own, a metal of the foil colour, or a rainbow (holographic with silver).",
  );
  refreshers.push(() => swatchRow.refresh());

  const material = section("Material", false, coverFolder);
  note(material, "How the case takes the light. Turn a knob and the cover keeps the whole material as shown.");
  const setMaterial = (m: Partial<CoverMaterial>) => {
    look = { ...look, material: m };
    recover();
    edited();
  };
  const grain = material.addBinding(mat, "grain", { options: { cloth: "cloth", board: "board", paper: "paper", none: "none" } });
  explain(grain, "grain", GRAIN_HINT, "grain");
  onChange(grain, () => {
    if (materialNow().grain === mat.grain) return;
    setMaterial(full({ ...mat, ...CLOTH_DEFAULTS[mat.grain] }));
    refresh();
  });
  const varnish = material.addBinding(lookUi, "varnish", { label: "varnish all over" });
  explain(varnish, "varnish all over", "Varnishes the whole case (a laminated cover), so the varnish knobs below apply everywhere.");
  onChange(varnish, () => {
    look = { ...look, varnish: lookUi.varnish };
    recover();
    edited();
  });
  for (const group of MATERIAL) {
    const f = section(group.title, group.title === "Surface", material);
    if (group.note) note(f, group.note);
    for (const k of group.knobs) {
      const [min, max, step] = k.range;
      const b = f.addBinding(mat, k.key, { label: k.label, min, max, step });
      explain(b, k.label, k.hint, k.key);
      onChange(b, () => {
        if (Math.abs(materialNow()[k.key] - mat[k.key]) > 1e-9) setMaterial({ ...mat });
      });
    }
  }
}

// Book ----------------------------------------------------------------------------------------

if (!asShelf) {
  const bookFolder = section("Book", false);
  const demoBlade = bookFolder.addBinding(content, "demo", { label: "demo text" });
  explain(demoBlade, "demo text", "The sample book's pages and its drawn cover. Off: blank placeholder pages and the engine's lettered cover.");
  onChange(demoBlade, () => {
    const b = single();
    if (!b) return;
    if (!content.demo) b.setDesign(design);
    b.setContent(shown());
    showPage();
    showPlacement();
    refresh();
    save();
  });
  const openBlade = bookFolder.addBinding(design, "open", { label: "starts open" });
  explain(openBlade, "starts open", DESIGN.open ?? "", "open");
  onChange(openBlade, redesign);
  const zineBlade = bookFolder.addBinding(design, "zine");
  explain(zineBlade, "zine", DESIGN.zine ?? "", "zine");
  onChange(zineBlade, () => {
    zineFit();
    redesign();
    refresh();
    showFeel();
  });
  const leaves = bookFolder.addBinding(design, "leaves", { min: 4, max: 400, step: 1 });
  explain(leaves, "leaves", `${DESIGN.leaves} With the demo text, the pages set it.`, "leaves");
  onChange(leaves, () => {
    redesign();
    edited();
  });
  refreshers.push(() => (leaves.hidden = content.demo));
  const thickness = bookFolder.addBinding(design, "thickness", { min: 0.3, max: 6 });
  explain(thickness, "thickness", DESIGN.thickness ?? "", "thickness");
  onChange(thickness, () => {
    redesign();
    edited();
  });
  const paper = section("Paper", true, bookFolder);
  for (const key of ["paper", "ink", "endpaper"] as const) {
    const b = paper.addBinding(design, key);
    explain(b, key, DESIGN[key] ?? "", key);
    onChange(b, () => {
      redesign();
      edited();
    });
  }
}

// Shelf ---------------------------------------------------------------------------------------

const inHand = h("p.b3-note");
if (asShelf) {
  const shelfFolder = section("Shelf", true);
  mount(shelfFolder, inHand);
  buttons(shelfFolder, [
    { label: "‹ Previous", title: "Take the book to the left", onClick: () => target.prev() },
    { label: "Next ›", title: "Take the book to the right", onClick: () => target.next() },
    { label: "Nudge", title: "Nudge the row out and back, as it does at the start", onClick: () => (target as Shelf).hint() },
  ]);
}
const panel = {
  inHand() {
    const b = shelfBooks[selectedNow];
    inHand.textContent = b ? `In hand: ${b.title ?? "untitled"}${b.author ? `, ${b.author}` : ""} (${selectedNow + 1} of ${shelfBooks.length}).` : "";
    showPicture();
    showPlacement();
  },
};
panel.inHand();

// Page feel -----------------------------------------------------------------------------------

const feelFolder = section("Page feel", true);
note(
  feelFolder,
  asShelf
    ? "How the pages of the book in hand move once it is open."
    : reading
      ? "Read mode: only the knobs that work on a touch screen show."
      : "How the pages bend and move.",
);
const feelBlades: { blade: Blade; desktopOnly?: boolean; notOnZines?: boolean }[] = [];
for (const group of FEEL) {
  const f = section(group.title, group.title === "Motion", feelFolder);
  if (group.note) note(f, group.note);
  for (const k of group.knobs) {
    const [min, max, step] = PARAM_RANGES[k.key];
    const digits = max >= 20 ? 1 : max <= 1 ? 3 : 2;
    const b = f.addBinding(params, k.key, { label: k.label, min, max, step, format: (v: number) => v.toFixed(digits) });
    explain(b, k.label, k.hint, k.key);
    onChange(b, () => {
      target.setParams({ [k.key]: params[k.key] });
      edited();
    });
    feelBlades.push({ blade: b, desktopOnly: k.desktopOnly, notOnZines: k.notOnZines });
  }
}
const showFeel = () => {
  const zine = !asShelf && design.zine;
  for (const { blade, desktopOnly, notOnZines } of feelBlades) blade.hidden = (reading && desktopOnly === true) || (zine && notOnZines === true);
};
showFeel();

// Scene ---------------------------------------------------------------------------------------

const scene = section("Scene", false);
const dark = scene.addBinding(design, "dark", { label: "dark theme" });
explain(dark, "dark theme", DESIGN.dark ?? "", "dark");
onChange(dark, redesign);
const sound = scene.addBinding(audio, "sound");
explain(
  sound,
  "sound",
  "Paper and board sounds made in the browser: a rustle as a leaf turns, a thump as the boards shut. They start at the next press.",
  "sound",
);
onChange(sound, () => {
  target.setSound(audio.sound);
  save();
});

// Share ---------------------------------------------------------------------------------------

/** The keys of `o` that differ from `base`. */
const changed = <T extends object>(o: T, base: T, keys = Object.keys(base) as (keyof T)[]): Partial<T> =>
  Object.fromEntries(keys.filter((k) => o[k] !== base[k]).map((k) => [k, o[k]])) as Partial<T>;
const js = (v: unknown, indent: string) =>
  JSON.stringify(v, null, 2)
    .replace(/"(\w+)":/g, "$1:")
    .replace(/\n/g, `\n${indent}`);
/** Code that puts up what the studio shows. */
const code = (): string => {
  const p = changed(params, DEFAULT_PARAMS);
  const lines: string[] = [];
  const opt = (k: string, v: unknown) => lines.push(`  ${k}: ${js(v, "  ")},`);
  if (asShelf) {
    lines.push(
      `import { createShelf } from "@books3d/core";`,
      "",
      `const shelf = await createShelf(canvas, {`,
      `  books, // [{ title, author, cover, accent, thickness, coverArt }, …]`,
    );
    if (Object.keys(p).length) opt("params", p);
    lines.push(`});`);
    return lines.join("\n");
  }
  const d = changed(design, DEFAULT_DESIGN, ["leaves", "open", "zine", "thickness", "dark", "cover", "paper", "ink", "endpaper", "accent"]);
  if (content.demo) delete d.leaves;
  const pic = pictures.get("book");
  const m = look.material;
  lines.push(`import { createBook${content.demo ? ", paginate" : ""} } from "@books3d/core";`, "", `const book = await createBook(canvas, {`);
  if (content.demo)
    lines.push(`  title: ${JSON.stringify(rtl ? RTL_TITLE : TITLE)},`, `  author: ${JSON.stringify(rtl ? RTL_AUTHOR : AUTHOR)},`, `  pages: paginate(text),`);
  if (pic) {
    const art = placement("book").wrap === "wrap" ? "picture, // drawn over the whole case: see coverLayout()" : "{ front: picture },";
    lines.push(`  coverArt: {`, `    art: ${art}`);
    if (m) lines.push(`    material: ${js(m, "    ")},`);
    lines.push(`  },`);
  } else if (m || look.swatch !== "auto" || look.varnish) {
    lines.push(`  coverArt: {`);
    if (m) lines.push(`    material: ${js(m, "    ")},`);
    if (look.swatch === "rainbow") lines.push(`    // a rainbow foil swatch: draw it at layout.swatch (see Cover.draw)`);
    if (look.varnish) lines.push(`    gloss: whiteImage, // varnish all over`);
    lines.push(`  },`);
  }
  if (Object.keys(d).length) opt("design", d);
  if (Object.keys(p).length) opt("params", p);
  lines.push(`});`);
  return lines.join("\n");
};
const share = section("Share and reset", false);
buttons(share, [
  {
    label: "Copy code",
    title: "Copy the createBook call for what you see, with only the options you changed",
    onClick: (b) =>
      void navigator.clipboard.writeText(code()).then(
        () => flash(b, "Copied"),
        () => flash(b, "Not allowed"),
      ),
  },
  {
    label: "Copy JSON",
    title: "Copy every setting as JSON (the feel, the design and the cover's look)",
    onClick: (b) =>
      void navigator.clipboard.writeText(JSON.stringify({ params, design, look }, null, 2)).then(
        () => flash(b, "Copied"),
        () => flash(b, "Not allowed"),
      ),
  },
]);
buttons(share, [
  {
    label: "Reset feel",
    title: "The default feel (every Page feel knob)",
    onClick: () => applyPreset(PRESETS.find((p) => p.id === "hardcover") as Preset),
  },
  {
    label: "Reset everything",
    title: "The default feel, cover and paper, and no picture",
    onClick: () => {
      const keep = design.dark;
      Object.assign(params, DEFAULT_PARAMS);
      Object.assign(design, DEFAULT_DESIGN, { dark: keep });
      look = { ...PLAIN_LOOK };
      ui.presets = { feel: "hardcover", cover: "drawn", paper: "white" };
      target.setParams(params);
      void setPicture(pictureKey(), null).then(() => {
        showPicture();
        showPlacement();
        if (!asShelf) redesign();
        refresh();
        showFeel();
      });
    },
  },
]);
refresh();
