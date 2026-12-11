import {
  createBook,
  coverMaterial,
  createShelf,
  DEFAULT_ASPECT,
  DEFAULT_DESIGN,
  DEFAULT_PARAMS,
  isZine,
  PARAM_RANGES,
  paginate,
  SCENES,
  type Backend,
  type Book,
  type BookContent,
  type Cover,
  type CoverMaterial,
  type Design,
  type Params,
  type Shelf,
  type ShelfBook,
  type ShelfScene,
} from "@books3d/core";
import { Pane, type FolderApi } from "tweakpane";
import { commentarySample } from "./commentary.ts";
import { coverFor } from "./covers.ts";
import { AUTHOR, FRONT, OPENS_AT, STYLE, TEXT, TITLE } from "./demo.ts";
import { RTL_AUTHOR, RTL_STYLE, RTL_TEXT, RTL_TITLE } from "./demo-rtl.ts";
import { FAMOUS, famousById, type Famous, type FamousBook } from "./famous.ts";
import { DESIGN, FEEL, GRAIN_HINT, MATERIAL } from "./knobs.ts";
import { History } from "./history.ts";
import { HistoryControls } from "./history-ui.ts";
import {
  ACCEPT,
  decode,
  DEFAULT_PLACEMENT,
  loadFile,
  loadLegacy,
  mediaCover,
  pruneFiles,
  saveFile,
  thumbnail,
  type Decoded,
  type MediaFile,
  type Placement,
} from "./media.ts";
import { matches, PLAIN_LOOK, presetById, PRESETS, RIBBON_SPREAD, type Group, type Look, type Preset } from "./presets.ts";
import { buttons, explain, flash, h, mount, segmented, type Blade } from "./ui.ts";
import "./studio.css";

const STORE = "books3d-studio-3";
type Saved = {
  params: Params;
  design: Design;
  demo: boolean;
  /** The famous book shown (its id), if one is. */
  famous: string | null;
  sound: boolean;
  look: Look;
  /** The preset last picked in each set. */
  presets: Partial<Record<Group, string>>;
  /** How each cover picture is laid ("book", or "shelf:<title>"). */
  placements: Record<string, Placement>;
  /** Which picture each cover has, by its id in IndexedDB. */
  pictureIds: Record<string, string>;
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
// A zine saved before bindings: its binding says so now.
if (design.zine) Object.assign(design, { zine: false, binding: "zine" });
// The demo book's text (or, off, the placeholder pages the engine draws), or a famous book's.
const content: { demo: boolean; famous: string | null } = { demo: saved.demo ?? true, famous: famousById(saved.famous) ? (saved.famous ?? null) : null };
// Paper and board sounds (off until turned on in the panel).
const audio = { sound: saved.sound ?? false };
// What the cover is made of beyond its colours (none: the drawn cover's own).
let look: Look = { ...PLAIN_LOOK, ...saved.look };
const ui = {
  presets: { ...saved.presets } as Partial<Record<Group, string>>,
  placements: { ...saved.placements } as Record<string, Placement>,
  pictureIds: { ...saved.pictureIds } as Record<string, string>,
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
        famous: content.famous,
        sound: audio.sound,
        look,
        presets: ui.presets,
        placements: ui.placements,
        pictureIds: ui.pictureIds,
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
// `?commentary`: a sample of two commentary pages (`commentaryPage()`), in Hebrew with `?rtl`.
const commentary = query.has("commentary") && !query.has("shelf");
/** Text laid out in pages once for each page shape it is asked for. */
const paged = new Map<string, string[]>();
const pagedAt = (key: string, aspect: number, f: (aspect?: number) => string[]): string[] => {
  const k = `${key}:${aspect}`;
  let pages = paged.get(k);
  if (!pages) paged.set(k, (pages = f(aspect === DEFAULT_ASPECT ? undefined : aspect)));
  return pages;
};
const rtlPagesAt = (aspect = DEFAULT_ASPECT) => pagedAt("rtl", aspect, (a) => paginate(RTL_TEXT, { style: RTL_STYLE, lang: "ar", dir: "rtl", aspect: a }));
const rtlBook = (aspect?: number): BookContent => ({
  title: RTL_TITLE,
  author: RTL_AUTHOR,
  lang: "ar",
  dir: "rtl",
  pages: rtlPagesAt(aspect),
  pageStyle: RTL_STYLE,
});
// The demo book: its front matter, then the text laid out in pages (both start on a right-hand page),
// for a page of `aspect`.
const demoPagesAt = (aspect = DEFAULT_ASPECT) => pagedAt("demo", aspect, (a) => [...FRONT, ...paginate(TEXT, { style: STYLE, aspect: a })]);
const demoPages = demoPagesAt();
const pageOut = $<HTMLOutputElement>("page");
// `?read` forces the phone's read mode (otherwise it is on for a coarse pointer on a narrow screen).
const readMode = query.has("read") ? true : "auto";
const reading = readMode === true || (matchMedia("(pointer: coarse)").matches && innerWidth < 700);
// `?shelf` shows a shelf of sample books instead of the one being designed; `?shelf=stack` (or `crate`, `spiral`, `babel`)
// in one of its scenes.
const asShelf = query.has("shelf");
let shelfScene: ShelfScene = SCENES.includes(query.get("shelf") as ShelfScene) ? (query.get("shelf") as ShelfScene) : "row";

// ---------------------------------------------------------------------------------------------
// Famous books, loaded when first shown (their text, fonts and code fetched then).

const famousLoaded = new Map<string, Famous>();
const famousLoading = new Map<string, Promise<Famous>>();
const loadFamous = (b: FamousBook): Promise<Famous> => {
  let p = famousLoading.get(b.id);
  if (!p) {
    p = b.load().then((f) => (famousLoaded.set(b.id, f), f));
    famousLoading.set(b.id, p);
    p.catch(() => famousLoading.delete(b.id));
  }
  return p;
};
/** The famous book shown, once it is loaded. */
const famousNow = (): Famous | undefined => (content.famous ? famousLoaded.get(content.famous) : undefined);
if (content.famous && !asShelf) {
  try {
    await loadFamous(famousById(content.famous) as FamousBook);
  } catch (e) {
    console.error(e);
    content.famous = null;
  }
}

// ---------------------------------------------------------------------------------------------
// Cover pictures: the book's own ("book"), or each shelf book's ("shelf:<title>").

const pictures = new Map<string, { id: string; file: MediaFile; decoded: Decoded }>();
/** Each picture's small still (by id), for the history list. */
const stills = new Map<string, string>();
const placement = (key: string): Placement => (ui.placements[key] ??= { ...DEFAULT_PLACEMENT });
/** Shows picture `id` (none: the drawn cover) on cover `key`, from IndexedDB. */
async function showPictureId(key: string, id: string | undefined): Promise<void> {
  if (pictures.get(key)?.id === id) return;
  const file = id ? await loadFile(id) : null;
  let decoded: Decoded | null = null;
  try {
    decoded = file ? await decode(file) : null;
  } catch {
    // A file this browser can't decode any more: the drawn cover it is.
  }
  pictures.get(key)?.decoded.dispose();
  if (id && file && decoded) {
    pictures.set(key, { id, file, decoded });
    if (!stills.has(id)) stills.set(id, thumbnail(decoded));
    ui.pictureIds[key] = id;
  } else {
    pictures.delete(key);
    delete ui.pictureIds[key];
  }
}
async function restorePicture(key: string): Promise<void> {
  let id: string | undefined = ui.pictureIds[key];
  if (!id) {
    // A picture from before pictures were kept by id.
    const old = await loadLegacy(key);
    if (old) {
      id = crypto.randomUUID();
      if (!(await saveFile(id, old))) return;
    }
  }
  await showPictureId(key, id);
}

/** The material the drawn cover of `title` has (the series' own), or the engine's default. */
const ownMaterial = (title?: string): Partial<CoverMaterial> => (title ? (coverFor(title, "", 0).material ?? {}) : {});
/** The material the book's own cover has now: a famous book's, the series' (the demo's), or the engine's default. */
const bookMaterial = (): Partial<CoverMaterial> => famousNow()?.cover({}).material ?? ownMaterial(content.demo && !rtl ? TITLE : undefined);

// ---------------------------------------------------------------------------------------------
// The book being designed.

const demoCover = (): Cover => coverFor(TITLE, AUTHOR, 11, look);
/** The book's cover: its picture, the drawn one in the look, or (no demo text) the engine's lettered one in the look's material. */
const coverArt = (): Cover | undefined => {
  const pic = pictures.get("book");
  const famous = famousNow();
  const titled = content.demo && !rtl && !famous;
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
        material: look.material ?? bookMaterial(),
        holo: look.swatch === "rainbow",
      },
    );
  }
  if (famous) return famous.cover(look);
  if (titled) return demoCover();
  return look.material ? { material: look.material } : undefined;
};
const demo = (): BookContent =>
  rtl
    ? { ...rtlBook(design.aspect), coverArt: coverArt() }
    : {
        title: TITLE,
        author: AUTHOR,
        // A board book holds the first few pages only.
        pages: design.binding === "board" ? demoPagesAt(design.aspect).slice(0, 18) : demoPagesAt(design.aspect),
        pageStyle: STYLE,
        coverArt: coverArt(),
      };
const shown = (): BookContent => {
  const famous = famousNow();
  if (famous) return { ...famous.content(design.aspect), coverArt: coverArt() };
  if (commentary) return { ...commentarySample(rtl, design.aspect), coverArt: coverArt() };
  return content.demo ? demo() : { coverArt: coverArt() };
};
// Pages given, the book takes as many leaves as they need; the panel's count is for the placeholder.
// The demo book opens at its title page, after its front matter; a famous book where it opens.
const designFor = (): Partial<Design> => {
  const famous = famousNow();
  if (famous) return { ...design, leaves: undefined, ...(isZine(design) ? {} : { page: famous.opensAt }) };
  // The commentary sample opens at its two pages.
  if (commentary) return { ...design, leaves: undefined, page: 2 };
  return content.demo ? { ...design, leaves: undefined, ...(rtl || isZine(design) ? {} : { page: OPENS_AT }) } : design;
};

// ---------------------------------------------------------------------------------------------
// The shelf: classics in the public domain, each with a cover of its own in one series (covers.ts);
// the one in hand to start with has the demo's pages.

const shelfBooks: ShelfBook[] = (
  [
    ["#3a4a5c", "#e4cf9a", 2.4, 110, "Jane Eyre", "Charlotte Brontë", { ribbon: "#7a1f2a", headbands: "#c9a24a" }],
    ["#4f3b2a", "#e8c98a", 2.0, 90, "Wuthering Heights", "Emily Brontë"],
    ["#a8b0a0", "#c4c8cc", 3.3, 150, "Great Expectations", "Charles Dickens"],
    ["#2b3352", "#c9ced6", 2.9, 120, "Moby-Dick", "Herman Melville", { edges: "gilt", edgeColor: "#c9ced6", ribbon: "#2b3352" }],
    ["#6b2d2a", "#e2c27a", 2.2, 80, "Pride and Prejudice", "Jane Austen"],
    ["#e1c66a", "#d8b25c", 3.55, 160, "The Count of Monte Cristo", "Alexandre Dumas"],
    ["#2f4a3a", "#d8c690", 3.4, 150, "Middlemarch", "George Eliot", { edges: "sprayed", edgeColor: "#2f4a3a", spine: "flat" }],
    ["#c9a96e", "#3a2a1a", 2.5, 100, "Frankenstein", "Mary Shelley"],
    ["#456f8f", "#d4d8de", 3.1, 140, "Anna Karenina", "Leo Tolstoy"],
    ["#9a4a3a", "#f2dcae", 2.3, 96, "Treasure Island", "Robert Louis Stevenson"],
    ["#1d1d22", "#c8a25a", 3.0, 160, TITLE, AUTHOR],
    // Books of other shapes beside it: a landscape book, a square one and a tall, narrow one.
    ["#4a6a3a", "#e8d8a0", 2.2, 90, "The Wind in the Willows", "Kenneth Grahame", { aspect: 1.35 }],
    ["#2f5a7a", "#f0d890", 1.9, 70, "Peter Pan", "J. M. Barrie", { aspect: 1 }],
    ["#5a4632", "#d8b878", 2.6, 120, "Leaves of Grass", "Walt Whitman", { aspect: 0.5 }],
    // A pad bound along its top, flipping upward.
    ["#2d4a5a", "#e9dcb4", 1.2, 40, "Poor Richard's Almanack", "Benjamin Franklin", { binding: "spiral", covers: "board", bound: "top", aspect: 1.4 }],
    // A board book for small hands.
    ["#e0703a", "#fff4d8", 3.6, 10, "The Tale of Peter Rabbit", "Beatrix Potter", { binding: "board", aspect: 1 }],
    // Dust-jacketed hardbacks.
    ["#2f3d2c", "#e8d9a8", 2.4, 90, "The Great Gatsby", "F. Scott Fitzgerald", { jacket: true, headbands: "#e8d9a8" }],
    // Spiral-bound: board covers and paper ones.
    ["#3a3f44", "#e2d6b8", 1.4, 70, "The Sketch Book of Geoffrey Crayon", "Washington Irving", { binding: "spiral", covers: "board", aspect: 0.8 }],
    ["#d9cfa6", "#2d3a4a", 1.0, 50, "A Journal of the Plague Year", "Daniel Defoe", { binding: "spiral" }],
    // Paperbacks: soft covers glued flush to the block.
    ["#c8462e", "#f4e6c8", 1.6, 110, "The Adventures of Sherlock Holmes", "Arthur Conan Doyle", { binding: "paperback" }],
    ["#e9e2d0", "#2a2a2a", 1.3, 90, "The Picture of Dorian Gray", "Oscar Wilde", { binding: "paperback" }],
    ["#8a5a3c", "#f1dfb0", 1.95, 70, "Walden", "Henry David Thoreau"],
    ["#3d5a7a", "#e8d9a8", 3.0, 130, "The Odyssey", "Homer", { edges: "gilt", ribbon: "#b8483a", headbands: "#3d5a7a" }],
    ["#d8d2c4", "#8e1a20", 2.3, 90, "Dracula", "Bram Stoker"],
    ["#5a2f4f", "#e6c98a", 2.7, 110, "Little Women", "Louisa May Alcott"],
    ["#24403f", "#d6b36a", 3.2, 140, "Bleak House", "Charles Dickens", { jacket: true }],
    ["#7a6a3a", "#1d1c1a", 1.92, 84, "The Time Machine", "H. G. Wells"],
    ["#b8573a", "#f4e4c0", 3.5, 160, "Don Quixote", "Miguel de Cervantes", { edges: "deckled", headbands: "#f4e4c0" }],
    ["#5d6b4a", "#efe0b0", 2.6, 104, "Emma", "Jane Austen"],
    ["#30303a", "#a51d24", 2.1, 88, "The Scarlet Letter", "Nathaniel Hawthorne"],
    ["#7d8fa0", "#b8c0c8", 2.2, 92, "Persuasion", "Jane Austen"],
  ] as const
).map(([cover, accent, thickness, leaves, title, author, kind], i) => ({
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
  ...kind,
}));
if (rtl) {
  shelfBooks.splice(13, 0, { ...design, cover: "#1f4a4a", accent: "#e0c07a", thickness: 2.0, open: false, ...rtlBook(), leaves: undefined });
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
const makeShelf = (canvas: HTMLCanvasElement, selected: number) =>
  createShelf(canvas, {
    books: shelfBooks,
    selected,
    scene: shelfScene,
    params,
    backend,
    readMode,
    sound: audio.sound,
    onPage: () => showPage(),
    onOpen: (o) => showOpen(o),
    onSelect: (i) => {
      selectedNow = i;
      showPage();
      panel.inHand();
    },
  });
let target: Book | Shelf = asShelf
  ? await makeShelf($<HTMLCanvasElement>("book"), 10)
  : await createBook($<HTMLCanvasElement>("book"), {
      ...shown(),
      design: designFor(),
      params,
      backend,
      readMode,
      sound: audio.sound,
      onPage: () => showPage(),
      onOpen: (o) => showOpen(o),
      // `?closed`: a book that doesn't open (`openable: false`); its clicks are counted on the canvas.
      ...(query.has("closed") && {
        openable: false,
        onClick: () => {
          const c = $<HTMLCanvasElement>("book");
          c.dataset.clicks = String(Number(c.dataset.clicks ?? 0) + 1);
        },
      }),
    });
showPage();
/** A shelf whose design changed (the theme) is put up again on a fresh canvas, the same book in hand. */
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
    target = await makeShelf(canvas, selected);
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
  if (!o) retakeShut?.();
}
/** Set once the history is up: on a close, a cover change pictured open is pictured again. */
let retakeShut: (() => void) | undefined;
showOpen(target.isOpen);
toggle.addEventListener("click", () => (target.isOpen ? target.close() : target.open()));
// An accordion's strip: pulled out flat as a frieze and folded back, and turned over once it is out.
const unfold = $<HTMLButtonElement>("unfold");
const turnover = $<HTMLButtonElement>("turnover");
let stripWatch: ReturnType<typeof setTimeout> | undefined;
const showStrip = () => {
  const b = asShelf ? null : (target as Book);
  const out = !!b?.unfolded;
  unfold.hidden = !b || design.binding !== "accordion";
  unfold.textContent = out ? "Fold up" : "Pull out";
  turnover.hidden = unfold.hidden || !out;
  // Out (or on its way back), it is watched until it is folded in again.
  clearTimeout(stripWatch);
  if (out) stripWatch = setTimeout(showStrip, 300);
};
unfold.addEventListener("click", () => {
  const b = target as Book;
  b.unfold(!b.unfolded);
  showStrip();
});
turnover.addEventListener("click", () => (target as Book).turnOver());
for (const e of ["pointerup", "keyup"]) $<HTMLCanvasElement>("book").addEventListener(e, () => requestAnimationFrame(showStrip));
showStrip();
// The shelf's scene: picked, the shelf is put up again in it (and the address says which).
const scenePick = $<HTMLSelectElement>("scene");
scenePick.hidden = !asShelf;
scenePick.value = shelfScene;
scenePick.addEventListener("change", () => {
  shelfScene = scenePick.value as ShelfScene;
  const q = new URLSearchParams(location.search);
  q.set("shelf", shelfScene === "row" ? "" : shelfScene);
  window.history.replaceState(null, "", `?${q.toString().replace(/=(&|$)/g, "$1")}`);
  void rebuildShelf();
});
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
/** The page shape the book's pages were last laid out for. */
let pagedFor = design.aspect;
const redesign = () => {
  theme();
  const b = single();
  if (b) {
    b.setDesign(designFor());
    // A page of another shape: the text is laid out again for it.
    if (design.aspect !== pagedFor) {
      pagedFor = design.aspect;
      b.setContent(shown());
    }
    showPage();
    showStrip();
  } else void rebuildShelf();
  save();
};
/** A zine is a thin booklet of a few leaves. */
const zineFit = () => {
  // A board book is a few thick card leaves.
  if (design.binding === "board") Object.assign(design, { leaves: Math.min(design.leaves, 12), thickness: Math.max(design.thickness, 3) });
  if (isZine(design)) Object.assign(design, { leaves: Math.min(design.leaves, 16), thickness: 0.4, page: Math.min(design.page, 2) });
};
// The cover drawn again (the book's, or on a shelf the cover of the book with picture `key`, in place):
// at most every tenth of a second while a slider moves.
let recoverAt = 0;
let recoverTimer: ReturnType<typeof setTimeout> | undefined;
const recover = (key = "book") => {
  clearTimeout(recoverTimer);
  const go = () => {
    recoverAt = performance.now();
    if (asShelf) {
      const i = shelfBooks.findIndex((_, j) => shelfKey(j) === key);
      if (i < 0) return;
      shelfBooks[i].coverArt = shelfCover(i);
      // After any rebuild under way, on the shelf it puts up.
      rebuilding = rebuilding.then(() => (target as Shelf).setCover(i, shelfBooks[i].coverArt));
      return;
    }
    single()?.setContent(shown());
    showPage();
  };
  const wait = recoverAt + 120 - performance.now();
  if (wait <= 0) go();
  else recoverTimer = setTimeout(go, wait);
};
/** The cover picture for `key` (null: back to the drawn cover). */
async function setPicture(key: string, file: MediaFile | null, record = true): Promise<string | null> {
  let error: string | null = null;
  history.flush();
  if (file) {
    let decoded: Decoded;
    try {
      decoded = await decode(file);
    } catch (e) {
      return (e as Error).message;
    }
    // Kept by a new id: the picture it replaces stays while the history can go back to it.
    const id = crypto.randomUUID();
    if (!(await saveFile(id, file))) error = "Shown, but not kept: this browser's storage is unavailable.";
    pictures.get(key)?.decoded.dispose();
    pictures.set(key, { id, file, decoded });
    stills.set(id, thumbnail(decoded));
    ui.pictureIds[key] = id;
  } else {
    pictures.get(key)?.decoded.dispose();
    pictures.delete(key);
    delete ui.pictureIds[key];
  }
  recover(key);
  save();
  const kind = pictures.get(key)?.decoded.kind;
  if (record) history.commit(kind === "video" ? "cover video" : kind === "animated" ? "cover animation" : kind ? "cover photo" : "drawn cover");
  return error;
}
const placed = () => {
  save();
  recover(pictureKey());
};

// ---------------------------------------------------------------------------------------------
// The material, with every value filled in (the engine's defaults).

type FullMaterial = CoverMaterial;
const full = (m: Partial<CoverMaterial>): FullMaterial => coverMaterial(m);
/** The material the cover has now. */
const materialNow = (): FullMaterial => full(look.material ?? bookMaterial());
const mat: FullMaterial = materialNow();

// ---------------------------------------------------------------------------------------------
// The panel.

const host = h("div", { id: "panel" });
document.body.append(host);
host.classList.toggle("b3-hints-all", ui.hints);
const pane = new Pane({ container: host, title: `Book Studio (${target.backend})`, expanded: !query.has("nopanel") });
// The canvas keeps clear of the panel: beside it while it is open on a wide window (on a narrow one it
// is a sheet over the canvas), under its title bar while it is folded.
const clearPanel = (open: boolean) => {
  const beside = open && innerWidth > 520;
  document.documentElement.style.setProperty("--b3-right", beside ? "336px" : "0px");
  document.documentElement.style.setProperty("--b3-top", beside ? "0px" : "44px");
};
clearPanel(pane.expanded);
// And of the bar of buttons, which wraps onto a second row where one is too narrow for them (a phone
// with the shelf's scene picker in it): the canvas ends where the bar starts.
const bar = document.querySelector<HTMLElement>(".nav");
if (bar) new ResizeObserver(() => document.documentElement.style.setProperty("--b3-bar", `${bar.offsetHeight}px`)).observe(bar);
pane.on("fold", (e) => clearPanel(e.expanded));
addEventListener("resize", () => clearPanel(pane.expanded));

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
/** A binding's change handler, quiet while the panel refreshes; the change goes into the history, named by its label. */
const onChange = (b: ReturnType<FolderApi["addBinding"]>, f: () => void) =>
  b.on("change", () => {
    if (syncing) return;
    f();
    history.edit(b.label ?? "edit");
  });
/** The same for a setting of the panel's own (not the book's), which the history leaves out. */
const onUi = (b: ReturnType<FolderApi["addBinding"]>, f: () => void) =>
  b.on("change", () => {
    if (!syncing) f();
  });
/** A knob was turned: its preset (if any) now shows as modified. */
const edited = () => {
  for (const r of refreshers) r();
  save();
};

// Presets: a set at the top of each section ---------------------------------------------------

const hintsToggle = pane.addBinding(ui, "hints", { label: "explain knobs" });
explain(hintsToggle, "explain knobs", "Opens the line under every knob at once. Each knob's i button opens its own.");
onUi(hintsToggle, () => {
  host.classList.toggle("b3-hints-all", ui.hints);
  save();
});

const coverSwatch = (p: Preset): string => {
  const c = p.design?.cover ?? DEFAULT_DESIGN.cover;
  const a = p.design?.accent ?? DEFAULT_DESIGN.accent;
  const foil = p.look?.swatch === "rainbow" ? "linear-gradient(90deg,#f7a,#fd7,#7f9,#7cf,#c8f)" : a;
  return `linear-gradient(${foil}, ${foil}) 4px 6px / 9px 2px no-repeat, linear-gradient(${foil}, ${foil}) 6px 10px / 5px 1px no-repeat, ${c}`;
};
const paperSwatch = (p: Preset): string => {
  const ink = p.design?.ink ?? DEFAULT_DESIGN.ink;
  return `repeating-linear-gradient(transparent 0 4px, ${ink} 4px 5px) 3px 5px / 10px 13px no-repeat, ${p.design?.paper}`;
};
/** A material's look on a swatch: its shine as a highlight, its weave as threads. */
const materialSwatch = (m: Partial<CoverMaterial>, varnish: boolean): string => {
  const f = coverMaterial(m);
  const shine = Math.min(0.85, f.reflectiveness + (varnish ? 0.3 : 0));
  const weave = f.grain === "cloth" ? `repeating-linear-gradient(90deg, rgba(0,0,0,${(f.clothWeave * 0.5).toFixed(2)}) 0 1px, transparent 1px 3px), ` : "";
  return `${weave}linear-gradient(135deg, transparent 30%, rgba(255,255,255,${shine.toFixed(2)}) 48%, transparent 66%), #7a6a58`;
};
const swatchOf = (p: Preset): string | null => {
  if (p.group === "cover") return coverSwatch(p);
  if (p.group === "paper") return paperSwatch(p);
  if (p.group === "material" && p.material) return materialSwatch(p.material.material, p.material.varnish);
  if (p.group === "book") {
    const cover = presetById(p.parts?.find((id) => presetById(id)?.group === "cover"));
    return cover ? coverSwatch(cover) : null;
  }
  return null;
};
/** Sets preset `p`'s knobs (a whole book: its parts'), and what they change. */
const applyPreset = (p: Preset, label = p.name) => {
  history.flush();
  const parts = p.parts ? p.parts.map(presetById).filter((x): x is Preset => !!x) : [p];
  let covered = false;
  for (const q of parts) {
    if (q.allParams) Object.assign(params, DEFAULT_PARAMS);
    if (q.params) Object.assign(params, q.params);
    if (q.look) look = structuredClone(q.look);
    if (q.material) look = { ...look, material: structuredClone(q.material.material), varnish: q.material.varnish };
    if (q.design && !asShelf) Object.assign(design, q.design);
    covered ||= !!(q.look || q.material);
    ui.presets[q.group] = q.id;
  }
  ui.presets[p.group] = p.id;
  if (parts.some((q) => q.params || q.allParams)) target.setParams(params);
  if (!asShelf) {
    zineFit();
    redesign();
    if (covered) recover();
  }
  refresh();
  showFeel();
  save();
  history.commit(label);
};
const presetMarks: (() => void)[] = [];
/** The preset tiles of `group` at the top of `folder`. */
const presets = (folder: FolderApi, group: Group) => {
  const list = PRESETS.filter((p) => p.group === group && !(asShelf && p.bookOnly));
  if (!list.length) return;
  const tiles = h("div.b3-tiles", { role: "group", "aria-label": `${folder.title ?? ""} presets` });
  const items = list.map((p) => {
    const sw = swatchOf(p);
    const tile = h(
      "button.b3-tile",
      { type: "button", "data-preset": p.id, title: p.description, "aria-description": p.description, "aria-pressed": "false" },
      sw ? h("span.b3-tile-sw", { "aria-hidden": "true", style: `background: ${sw}` }) : null,
      h("span.b3-tile-name", { text: p.name }),
    );
    tile.addEventListener("click", () => applyPreset(p));
    return { p, tile };
  });
  tiles.replaceChildren(...items.map((b) => b.tile));
  mount(folder, tiles);
  // The tile whose knobs are as they are now; else the one picked last, as modified.
  presetMarks.push(() => {
    const now = list.find((p) => matches(p, params, design, look));
    const on = now ?? presetById(ui.presets[group]);
    for (const { p, tile } of items) {
      const picked = p === on;
      tile.classList.toggle("is-on", picked);
      tile.classList.toggle("is-modified", picked && !now);
      tile.setAttribute("aria-pressed", String(picked));
      // The mark is a dot; a tooltip and screen readers get the word.
      const desc = picked && !now ? `${p.description} Modified since.` : p.description;
      tile.title = desc;
      tile.setAttribute("aria-description", desc);
    }
  });
};
refreshers.push(() => {
  for (const m of presetMarks) m();
});

if (!asShelf) presets(section("Whole book", true), "book");

// Famous books ----------------------------------------------------------------------------------

/** Shows famous book `b` (loading it first): its pages, its design, feel and cover, as one change. */
const applyFamous = async (b: FamousBook, tile: HTMLElement) => {
  history.flush();
  tile.setAttribute("aria-busy", "true");
  famousError.hidden = true;
  try {
    await loadFamous(b);
  } catch (e) {
    console.error(e);
    famousError.textContent = `${b.name} couldn't be loaded.`;
    famousError.hidden = false;
    return;
  } finally {
    tile.removeAttribute("aria-busy");
  }
  Object.assign(params, DEFAULT_PARAMS, b.params);
  target.setParams(params);
  Object.assign(design, b.design);
  look = { ...PLAIN_LOOK };
  content.famous = b.id;
  content.demo = true;
  zineFit();
  theme();
  const book = single();
  if (book) {
    book.setDesign(designFor());
    book.setContent(shown());
    pagedFor = design.aspect;
  }
  // Its page count (the page it opens at may be the one the last showed, so no page event says so).
  showPage();
  showStrip();
  refresh();
  showFeel();
  showPicture();
  showPlacement();
  save();
  history.commit(b.name);
};
const famousError = h("p.b3-error", { role: "alert" });
famousError.hidden = true;
if (!asShelf) {
  const folder = section("Famous books", true);
  const tiles = h("div.b3-tiles", { role: "group", "aria-label": "Famous books" });
  const items = FAMOUS.map((b) => {
    const tile = h(
      "button.b3-tile",
      { type: "button", "data-famous": b.id, title: b.description, "aria-description": b.description, "aria-pressed": "false" },
      h("span.b3-tile-sw", { "aria-hidden": "true", style: `background: ${b.swatch}` }),
      h("span.b3-tile-name", { text: b.name }),
    );
    tile.addEventListener("click", () => void applyFamous(b, tile));
    return { b, tile };
  });
  tiles.replaceChildren(...items.map((i) => i.tile));
  // The shown book's sources, credited with links.
  const credits = h("div.b3-credits");
  mount(folder, h("div", {}, tiles, famousError, credits));
  let credited: string | null = null;
  presetMarks.push(() => {
    if (credited === content.famous) return;
    credited = content.famous;
    const b = famousById(content.famous);
    credits.replaceChildren(...(b?.credits ?? []).map((c) => h("p.b3-note", {}, h("a", { href: c.href, target: "_blank", rel: "noopener", text: c.text }))));
  });
  // Lit while it is shown and its design and feel are as it set them; marked once one is changed.
  presetMarks.push(() => {
    for (const { b, tile } of items) {
      const on = content.famous === b.id;
      const now =
        on && matches({ id: b.id, group: "book", name: b.name, description: "", allParams: true, params: b.params, design: b.design }, params, design, look);
      tile.classList.toggle("is-on", on);
      tile.classList.toggle("is-modified", on && !now);
      tile.setAttribute("aria-pressed", String(on));
      const desc = on && !now ? `${b.description} Modified since.` : b.description;
      tile.title = desc;
      tile.setAttribute("aria-description", desc);
    }
  });
}

// Cover ---------------------------------------------------------------------------------------

const coverFolder = section(asShelf ? "Cover of the book in hand" : "Cover", true);
if (!asShelf) presets(coverFolder, "cover");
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
    dropText.replaceChildren(pic.file.name);
    drop.title = `${pic.decoded.label}. Drop or choose another to replace it.`;
  } else {
    preview.replaceChildren();
    dropText.replaceChildren("Drop or choose a photo, GIF or video");
    drop.title = "JPEG, PNG, WebP, AVIF, GIF, MP4 or WebM";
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
  for (const m of presetMarks) m();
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
    history.edit("fit");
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
    history.edit("covers");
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
pictureBlades.push(fitRow, wrapRow, across, down, stamp, gloss, remove);
function commitPlacement() {
  ui.placements[pictureKey()] = { ...placementNow };
  placed();
}
for (const b of [across, down, stamp, gloss]) onChange(b, commitPlacement);
const showPlacement = () => {
  Object.assign(placementNow, placement(pictureKey()));
  const has = pictures.has(pictureKey());
  for (const b of pictureBlades) b.hidden = !has;
  stamp.hidden = !has || (!asShelf && (!content.demo || rtl || !!content.famous));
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
      history.edit("foil swatch");
    },
  );
  explain(
    swatchRow,
    "foil swatch",
    "The colours foil runs through as the board turns: the drawn cover's own, a metal of the foil colour, or a rainbow (holographic with silver).",
  );
  refreshers.push(() => swatchRow.refresh());

  const material = section("Material", true, coverFolder);
  presets(material, "material");
  const setMaterial = (m: Partial<CoverMaterial>) => {
    look = { ...look, material: m };
    recover();
    edited();
  };
  const grain = material.addBinding(mat, "grain", { options: { cloth: "cloth", board: "board", paper: "paper", none: "none" } });
  explain(grain, "grain", GRAIN_HINT, "grain");
  onChange(grain, () => {
    if (materialNow().grain === mat.grain) return;
    // The cloth values go to the new grain's defaults.
    const { clothGloss, clothSheen, clothWeave, clothFibre, clothSheenRoughness, clothWrap } = coverMaterial({ grain: mat.grain });
    setMaterial(full({ ...mat, clothGloss, clothSheen, clothWeave, clothFibre, clothSheenRoughness, clothWrap }));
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
    const f = section(group.title, true, material);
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
  const bookFolder = section("Book", true);
  const demoBlade = bookFolder.addBinding(content, "demo", { label: "demo text" });
  explain(
    demoBlade,
    "demo text",
    "The sample book's pages and its drawn cover (a famous book's, while one is shown: turning this goes back to the sample book). Off: blank placeholder pages and the engine's lettered cover.",
  );
  onChange(demoBlade, () => {
    // Leaving a famous book: on, the sample book; off, the placeholder pages.
    const left = !!content.famous;
    if (left) {
      content.famous = null;
      look = { ...PLAIN_LOOK };
    }
    const b = single();
    if (!b) return;
    if (left) b.setDesign(designFor());
    else if (!content.demo) b.setDesign(design);
    b.setContent(shown());
    pagedFor = design.aspect;
    showPage();
    showPlacement();
    refresh();
    save();
  });
  buttons(bookFolder, [
    {
      label: commentary ? "Back to the book" : "Commentary page",
      title: commentary
        ? "Back to the sample book"
        : "Two pages set with commentaryPage(): a text in the middle, commentaries either side and beneath it, as a page of the Talmud is laid out (in Hebrew with ?rtl)",
      onClick: () => {
        const q = new URLSearchParams(location.search);
        if (commentary) q.delete("commentary");
        else q.set("commentary", "");
        location.assign(`?${q.toString().replace(/=(&|$)/g, "$1")}`);
      },
    },
  ]);
  const openBlade = bookFolder.addBinding(design, "open", { label: "starts open" });
  explain(openBlade, "starts open", DESIGN.open ?? "", "open");
  onChange(openBlade, redesign);
  const bindingBlade = bookFolder.addBinding(design, "binding", {
    options: {
      hardcover: "case",
      paperback: "paperback",
      spiral: "spiral",
      "board book": "board",
      "thread-bound": "stab",
      accordion: "accordion",
      scroll: "scroll",
      zine: "zine",
    },
  });
  explain(bindingBlade, "binding", DESIGN.binding ?? "", "binding");
  onChange(bindingBlade, () => {
    zineFit();
    redesign();
    refresh();
    showFeel();
  });
  const boundBlade = bookFolder.addBinding(design, "bound", { label: "bound at", options: { side: "side", top: "top" } });
  explain(boundBlade, "bound at", DESIGN.bound ?? "", "bound");
  onChange(boundBlade, () => {
    redesign();
    edited();
  });
  const covers = bookFolder.addBinding(design, "covers", { options: { paper: "paper", board: "board", limp: "limp" } });
  explain(covers, "covers", DESIGN.covers ?? "", "covers");
  onChange(covers, () => {
    redesign();
    refresh();
    edited();
  });
  refreshers.push(() => (covers.hidden = design.binding !== "spiral" && design.binding !== "case"));
  const foldRow = buttons(bookFolder, [
    { label: "Fold back", title: "Fold the left-hand side round behind the book (or drag a left-hand page on to the left)", onClick: () => target.fold(true) },
    { label: "Unfold", title: "Bring the left-hand side back", onClick: () => target.fold(false) },
  ]);
  refreshers.push(() => (foldRow.hidden = design.binding !== "spiral"));
  const leaves = bookFolder.addBinding(design, "leaves", { min: 4, max: 1600, step: 1 });
  explain(leaves, "leaves", `${DESIGN.leaves} With the demo text, the pages set it.`, "leaves");
  onChange(leaves, () => {
    redesign();
    edited();
  });
  refreshers.push(() => (leaves.hidden = content.demo));
  const thickness = bookFolder.addBinding(design, "thickness", { min: 0.3, max: 8 });
  explain(thickness, "thickness", DESIGN.thickness ?? "", "thickness");
  onChange(thickness, () => {
    redesign();
    edited();
  });
  const details = section("Details", true, bookFolder);
  presets(details, "details");
  const detailUi = {
    ribbons: 0,
    ribbonColor: "#8a1c2b",
    ribbonColor2: "#c9a24a",
    ribbonColor3: "#1f3a5f",
    ribbonPlaces: "together",
    headbands: false,
    headbandColor: "#8a1c2b",
  };
  const ribbonKeys = ["ribbonColor", "ribbonColor2", "ribbonColor3"] as const;
  const readDetails = () => {
    const r = design.ribbon == null ? [] : typeof design.ribbon === "string" ? [design.ribbon] : design.ribbon;
    detailUi.ribbons = r.length;
    r.slice(0, 3).forEach((c, i) => (detailUi[ribbonKeys[i]] = c));
    detailUi.ribbonPlaces = design.ribbonPages.some((p) => p != null) ? "spread" : "together";
    detailUi.headbands = design.headbands != null;
    if (design.headbands) detailUi.headbandColor = design.headbands;
  };
  readDetails();
  const writeDetails = () => {
    const r = ribbonKeys.slice(0, detailUi.ribbons).map((k) => detailUi[k]);
    design.ribbon = r.length === 0 ? null : r.length === 1 ? r[0] : r;
    // Spread: the first at the open page, the others a few openings on (a lectern Bible's ribbons, left at the day's readings).
    design.ribbonPages = detailUi.ribbonPlaces === "spread" && r.length > 1 ? RIBBON_SPREAD.slice(0, r.length) : [];
    design.headbands = detailUi.headbands ? detailUi.headbandColor : null;
    redesign();
    edited();
  };
  const edges = details.addBinding(design, "edges", { options: { plain: "plain", gilt: "gilt", sprayed: "sprayed", deckled: "deckled" } });
  explain(edges, "edges", DESIGN.edges ?? "", "edges");
  const edgeColor = details.addBinding(design, "edgeColor", { label: "edge colour" });
  explain(edgeColor, "edge colour", DESIGN.edgeColor ?? "", "edgeColor");
  for (const b of [edges, edgeColor])
    onChange(b, () => {
      redesign();
      edited();
    });
  const ribbonCount = details.addBinding(detailUi, "ribbons", { min: 0, max: 3, step: 1 });
  explain(ribbonCount, "ribbons", DESIGN.ribbon ?? "", "ribbon");
  const ribbonColors = ribbonKeys.map((k, i) => {
    const b = details.addBinding(detailUi, k, { label: i === 0 ? "ribbon colour" : `ribbon ${i + 1} colour` });
    explain(
      b,
      i === 0 ? "ribbon colour" : `ribbon ${i + 1} colour`,
      i === 0 ? "The ribbon's colour." : `The ${i === 1 ? "second" : "third"} ribbon's colour.`,
      k,
    );
    return b;
  });
  const ribbonPlaces = details.addBinding(detailUi, "ribbonPlaces", { label: "ribbon places", options: { together: "together", spread: "spread" } });
  explain(ribbonPlaces, "ribbon places", DESIGN.ribbonPages ?? "", "ribbonPages");
  const bandsOn = details.addBinding(detailUi, "headbands");
  explain(bandsOn, "headbands", DESIGN.headbands ?? "", "headbands");
  const bandColor = details.addBinding(detailUi, "headbandColor", { label: "headband colour" });
  explain(bandColor, "headband colour", "The headbands' thread, wound with a pale one.", "headbandColor");
  const detailBlades = [ribbonCount, ...ribbonColors, ribbonPlaces, bandsOn, bandColor];
  for (const b of detailBlades) onChange(b, writeDetails);
  const jacketBlade = details.addBinding(design, "jacket", { label: "dust jacket" });
  explain(jacketBlade, "dust jacket", DESIGN.jacket ?? "", "jacket");
  onChange(jacketBlade, () => {
    redesign();
    edited();
  });
  refreshers.push(() => (jacketBlade.hidden = design.binding !== "case"));
  const yappBlade = details.addBinding(design, "yapp");
  explain(yappBlade, "yapp", DESIGN.yapp ?? "", "yapp");
  refreshers.push(() => (yappBlade.hidden = design.binding !== "case" || design.covers !== "limp"));
  const thumbUi = { thumbs: design.thumbIndex !== false };
  const thumbBlade = details.addBinding(thumbUi, "thumbs", { label: "thumb index" });
  explain(thumbBlade, "thumb index", DESIGN.thumbIndex ?? "", "thumbIndex");
  onChange(thumbBlade, () => {
    design.thumbIndex = thumbUi.thumbs;
    design.thumbPages = [];
    redesign();
    edited();
  });
  refreshers.push(() => {
    thumbUi.thumbs = design.thumbIndex !== false && (design.thumbIndex === true || design.thumbIndex.length > 0);
    thumbBlade.refresh();
  });
  const claspsBlade = details.addBinding(design, "clasps", { min: 0, max: 2, step: 1 });
  explain(claspsBlade, "clasps", DESIGN.clasps ?? "", "clasps");
  const bossesBlade = details.addBinding(design, "bosses");
  explain(bossesBlade, "bosses", DESIGN.bosses ?? "", "bosses");
  const metalBlade = details.addBinding(design, "metal");
  explain(metalBlade, "metal", DESIGN.metal ?? "", "metal");
  for (const b of [claspsBlade, bossesBlade, metalBlade])
    onChange(b, () => {
      redesign();
      edited();
    });
  refreshers.push(() => {
    claspsBlade.hidden = design.binding !== "case";
    bossesBlade.hidden = design.binding !== "case";
    metalBlade.hidden = design.binding !== "case" || (design.clasps === 0 && !design.bosses);
  });
  const cornersBlade = details.addBinding(design, "corners", { options: { square: "square", round: "round" } });
  explain(cornersBlade, "corners", DESIGN.corners ?? "", "corners");
  for (const b of [yappBlade, cornersBlade])
    onChange(b, () => {
      redesign();
      edited();
    });
  const spineBlade = details.addBinding(design, "spine", { options: { round: "round", flat: "flat" } });
  explain(spineBlade, "spine", DESIGN.spine ?? "", "spine");
  onChange(spineBlade, () => {
    redesign();
    edited();
  });
  refreshers.push(() => {
    readDetails();
    for (const b of detailBlades) b.refresh();
    edgeColor.hidden = design.edges === "plain" || design.edges === "deckled";
    ribbonColors.forEach((b, i) => (b.hidden = detailUi.ribbons <= i));
    ribbonPlaces.hidden = detailUi.ribbons < 2;
    bandColor.hidden = !detailUi.headbands;
  });
  const shape = section("Shape", true, bookFolder);
  presets(shape, "shape");
  // The slider snaps to its step counted from the value it was made with (Tweakpane's step
  // constraint), and writes the snapped value back whenever it is refreshed: bound to the design
  // directly, a preset's 0.7 came back as 0.6956 (snapped from the default 0.4756) and showed as
  // modified. It is bound through a proxy that shows the shape to the step and made at a value on
  // it, and that keeps the design's own value unless the knob is moved off it by a step. From a
  // shape between steps (the default 0.6556, shown as 0.66), a step either way lands on the step
  // next to it that way first: up to 0.66 (the shape it shows), down to 0.65.
  // (The slider writes its own value again just after: that write is let go, and the knob shows the
  // step it landed on.)
  let landed: number | null = null;
  const shapeKnob = {
    get aspect() {
      return Math.round(design.aspect * 100) / 100;
    },
    set aspect(v: number) {
      const r = Math.round(v * 100) / 100;
      const shown = Math.round(design.aspect * 100) / 100;
      if (r === shown || r === landed) return;
      landed = null;
      const x = design.aspect * 100;
      if (Math.abs(x - Math.round(x)) > 1e-6 && Math.abs(r - shown) < 0.015) {
        design.aspect = (r > shown ? Math.ceil(x) : Math.floor(x)) / 100;
        landed = r;
        queueMicrotask(() => {
          landed = null;
          aspect.refresh();
        });
      } else design.aspect = r;
    },
  };
  const aspect = shape.addBinding(shapeKnob, "aspect", { label: "page shape", min: 0.4, max: 1.6, step: 0.01, format: (v: number) => v.toFixed(2) });
  explain(aspect, "page shape", DESIGN.aspect ?? "", "aspect");
  onChange(aspect, () => {
    redesign();
    edited();
  });
  const paper = section("Paper", true, bookFolder);
  presets(paper, "paper");
  for (const key of ["paper", "ink", "endpaper"] as const) {
    const b = paper.addBinding(design, key);
    explain(b, key, DESIGN[key] ?? "", key);
    onChange(b, () => {
      redesign();
      edited();
    });
  }
  const stock = paper.addBinding(design, "stock", { options: { paper: "paper", vellum: "vellum" } });
  explain(stock, "stock", DESIGN.stock ?? "", "stock");
  onChange(stock, () => {
    redesign();
    edited();
  });
  const through = paper.addBinding(design, "showThrough", { label: "show-through", min: 0, max: 1, step: 0.01 });
  explain(through, "show-through", DESIGN.showThrough ?? "", "showThrough");
  onChange(through, () => {
    redesign();
    edited();
  });
}

// Shelf ---------------------------------------------------------------------------------------

const inHand = h("p.b3-note");
if (asShelf) {
  const shelfFolder = section("Shelf", true);
  mount(shelfFolder, inHand);
  buttons(shelfFolder, [
    { label: "‹ Previous", title: "Take the book to the left", onClick: () => target.prev() },
    { label: "Next ›", title: "Take the book to the right", onClick: () => target.next() },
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
presets(feelFolder, "feel");
const feelBlades: { blade: Blade; desktopOnly?: boolean; notOnZines?: boolean }[] = [];
for (const group of FEEL) {
  const f = section(group.title, true, feelFolder);
  if (group.title === "Motion") presets(f, "motion");
  if (group.title === "Curl") presets(f, "curl");
  for (const k of group.knobs) {
    const [min, max, step] = PARAM_RANGES[k.key];
    const digits = k.digits ?? (max >= 20 ? 1 : max <= 1 ? 3 : 2);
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
  const zine = !asShelf && isZine(design);
  for (const { blade, desktopOnly, notOnZines } of feelBlades) blade.hidden = (reading && desktopOnly === true) || (zine && notOnZines === true);
};
showFeel();

// Scene ---------------------------------------------------------------------------------------

const scene = section("Scene", true);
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
onUi(sound, () => {
  target.setSound(audio.sound);
  save();
});

// Share ---------------------------------------------------------------------------------------

/** The keys of `o` that differ from `base`. */
const changed = <T extends object>(o: T, base: T, keys = Object.keys(base) as (keyof T)[]): Partial<T> =>
  Object.fromEntries(keys.filter((k) => JSON.stringify(o[k]) !== JSON.stringify(base[k])).map((k) => [k, o[k]])) as Partial<T>;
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
    if (shelfScene !== "row") opt("scene", shelfScene);
    if (Object.keys(p).length) opt("params", p);
    lines.push(`});`);
    return lines.join("\n");
  }
  const d = changed(design, DEFAULT_DESIGN, [
    "leaves",
    "open",
    "binding",
    "covers",
    "yapp",
    "corners",
    "thumbIndex",
    "thumbPages",
    "clasps",
    "bosses",
    "metal",
    "aspect",
    "edges",
    "edgeColor",
    "ribbon",
    "ribbonPages",
    "headbands",
    "spine",
    "jacket",
    "bound",
    "thickness",
    "dark",
    "cover",
    "paper",
    "ink",
    "endpaper",
    "showThrough",
    "stock",
    "accent",
  ]);
  if (content.demo) delete d.leaves;
  const pic = pictures.get("book");
  const m = look.material;
  lines.push(
    `import { createBook${content.demo && !content.famous ? ", paginate" : ""} } from "@books3d/core";`,
    "",
    `const book = await createBook(canvas, {`,
  );
  const famous = famousNow();
  if (famous) {
    const c = famous.content(design.aspect);
    lines.push(
      `  title: ${JSON.stringify(c.title)},`,
      `  lang: ${JSON.stringify(c.lang)},`,
      `  dir: ${JSON.stringify(c.dir)},`,
      `  pages, // its ${c.pages?.length ?? 0} pages' HTML`,
      `  pageStyle, // and their stylesheet`,
      `  fonts: ${js(c.fonts, "  ")},`,
      ...(pic ? [] : [`  coverArt, // its own drawn cover`]),
    );
  } else if (content.demo)
    lines.push(`  title: ${JSON.stringify(rtl ? RTL_TITLE : TITLE)},`, `  author: ${JSON.stringify(rtl ? RTL_AUTHOR : AUTHOR)},`, `  pages: paginate(text),`);
  if (famous && !pic) {
    // Its own cover, above.
  } else if (pic) {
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
const share = section("Share and reset", true);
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
    onClick: () => applyPreset(presetById("hardcover") as Preset, "reset feel"),
  },
  {
    label: "Reset everything",
    title: "The default feel, cover and paper, and no picture",
    onClick: () => {
      const keep = design.dark;
      Object.assign(params, DEFAULT_PARAMS);
      Object.assign(design, DEFAULT_DESIGN, { dark: keep });
      look = { ...PLAIN_LOOK };
      ui.presets = {};
      // Back to the sample book from a famous one.
      const wasFamous = content.famous;
      content.famous = null;
      target.setParams(params);
      void setPicture(pictureKey(), null, false).then(() => {
        showPicture();
        showPlacement();
        if (!asShelf) redesign();
        if (wasFamous) single()?.setContent(shown());
        refresh();
        showFeel();
        history.commit("reset everything");
      });
    },
  },
]);

// History ---------------------------------------------------------------------------------------
// The whole studio as one snapshot (the panel's own settings, sound and folds, left out); undo and
// redo put a snapshot back. Pictures are referred to by their id in IndexedDB, kept there while a
// version still refers to them.

interface Snapshot {
  params: Params;
  design: Design;
  demo: boolean;
  famous: string | null;
  look: Look;
  placements: Record<string, Placement>;
  pictureIds: Record<string, string>;
}
const snapshot = (): Snapshot =>
  structuredClone({ params, design, demo: content.demo, famous: content.famous, look, placements: ui.placements, pictureIds: ui.pictureIds });

/** Forgets the pictures no version refers to any more (a second after the timeline changes). */
let pruneTimer: ReturnType<typeof setTimeout> | undefined;
const prune = () => {
  clearTimeout(pruneTimer);
  pruneTimer = setTimeout(() => {
    const keep = new Set(Object.values(ui.pictureIds));
    for (const v of history.all()) for (const id of Object.values(v.pictureIds)) keep.add(id);
    for (const id of stills.keys()) if (!keep.has(id)) stills.delete(id);
    void pruneFiles(keep);
  }, 1000);
};

/**
 * Each version's thumbnail: the book as it showed once the change had drawn (a frame from the
 * engine, cropped to the book), as an object URL, let go when the version is.
 */
const shots = new Map<number, string>();
const capture = (id: number, wait: number, shut = false) =>
  setTimeout(async () => {
    if (!history.has(id) || (shut && target.isOpen)) return;
    try {
      const blob = await target.snapshot({ width: 360, type: "image/webp", quality: 0.85 });
      const url = await cropToBook(blob);
      if (!history.has(id)) return URL.revokeObjectURL(url);
      const old = shots.get(id);
      if (old) URL.revokeObjectURL(old);
      shots.set(id, url);
      shotOpen.set(id, target.isOpen);
      controls.update(history.state());
    } catch {
      // No thumbnail: the list draws the version's colours instead.
    }
  }, wait);
/** Whether each version's thumbnail shows the book open. */
const shotOpen = new Map<number, boolean>();
/** Whether version `id` changed only the cover (its look, picture, placement or colours) from the one before. */
const coverOnly = (id: number): boolean => {
  const list = history.state().entries;
  const i = list.findIndex((e) => e.id === id);
  const [a, b] = [history.get(list[i - 1]?.id ?? -1), history.get(id)];
  if (!a || !b) return false;
  const rest = (v: Snapshot) => JSON.stringify({ ...v, look: 0, placements: 0, pictureIds: 0, design: { ...v.design, cover: 0, accent: 0 } });
  return rest(a) === rest(b);
};
// A cover changed while the book was open can't be seen in its thumbnail: picture it again the
// next time the book is shut while that version is current (once the boards have swung).
retakeShut = () => {
  const cur = history.state().entries.find((e) => e.current);
  if (cur && shotOpen.get(cur.id) && coverOnly(cur.id)) capture(cur.id, 1400, true);
};
/** The book in a frame (whatever is close to opaque), with a little room round it. */
async function cropToBook(blob: Blob): Promise<string> {
  const img = await createImageBitmap(blob);
  const c = document.createElement("canvas");
  c.width = img.width;
  c.height = img.height;
  const g = c.getContext("2d", { willReadFrequently: true });
  if (!g) throw new Error("no 2D canvas");
  g.drawImage(img, 0, 0);
  img.close();
  const d = g.getImageData(0, 0, c.width, c.height).data;
  let [x0, y0, x1, y1] = [c.width, c.height, -1, -1];
  for (let y = 0; y < c.height; y++) {
    for (let x = 0; x < c.width; x++) {
      if (d[(y * c.width + x) * 4 + 3] < 250) continue;
      if (x < x0) x0 = x;
      if (x > x1) x1 = x;
      if (y < y0) y0 = y;
      if (y > y1) y1 = y;
    }
  }
  const out = document.createElement("canvas");
  if (x1 < 0) {
    out.width = c.width;
    out.height = c.height;
    out.getContext("2d")?.drawImage(c, 0, 0);
  } else {
    const pad = Math.round(0.04 * Math.max(x1 - x0, y1 - y0));
    [x0, y0, x1, y1] = [Math.max(0, x0 - pad), Math.max(0, y0 - pad), Math.min(c.width - 1, x1 + pad), Math.min(c.height - 1, y1 + pad)];
    out.width = x1 - x0 + 1;
    out.height = y1 - y0 + 1;
    out.getContext("2d")?.drawImage(c, x0, y0, out.width, out.height, 0, 0, out.width, out.height);
  }
  const small = await new Promise<Blob | null>((r) => out.toBlob(r, "image/webp", 0.85));
  if (!small) throw new Error("no image");
  return URL.createObjectURL(small);
}

let first = true;
const history: History<Snapshot> = new History(
  snapshot,
  () => {
    controls.update(history.state());
    prune();
    for (const [id, url] of shots) {
      if (history.has(id)) continue;
      URL.revokeObjectURL(url);
      shots.delete(id);
      shotOpen.delete(id);
    }
  },
  (id) => {
    // Once the change has drawn (the cover redrawn, a turn landed); the first, once the book is up.
    capture(id, first ? 2000 : 700);
    first = false;
  },
);

/** Puts snapshot `s` back: its pictures first (they load from IndexedDB), then everything at once. */
let restoring = 0;
async function restore(s: Snapshot): Promise<void> {
  const n = ++restoring;
  const keys = [...new Set([...Object.keys(ui.pictureIds), ...Object.keys(s.pictureIds)])];
  const swapped = keys.filter((k) => ui.pictureIds[k] !== s.pictureIds[k]);
  for (const k of swapped) await showPictureId(k, s.pictureIds[k]);
  const famous = famousById(s.famous);
  if (famous && !asShelf)
    try {
      await loadFamous(famous);
    } catch (e) {
      console.error(e);
    }
  if (n !== restoring) return;
  const placed = keys.filter((k) => JSON.stringify(ui.placements[k]) !== JSON.stringify(s.placements[k]));
  const lookChanged = JSON.stringify(look) !== JSON.stringify(s.look);
  const darkChanged = design.dark !== s.design.dark;
  const demoChanged = content.demo !== s.demo || content.famous !== (s.famous ?? null);
  Object.assign(params, s.params);
  target.setParams(params);
  Object.assign(design, s.design);
  look = s.look;
  ui.placements = s.placements;
  content.demo = s.demo;
  content.famous = famous && famousLoaded.has(famous.id) ? famous.id : null;
  theme();
  const b = single();
  if (b) {
    b.setDesign(designFor());
    if (demoChanged || lookChanged || swapped.length || placed.length || design.aspect !== pagedFor) b.setContent(shown());
    pagedFor = design.aspect;
    showPage();
  } else if (darkChanged) await rebuildShelf();
  else {
    for (const k of new Set([...swapped, ...placed])) {
      const i = shelfBooks.findIndex((_, j) => shelfKey(j) === k);
      if (i < 0) continue;
      shelfBooks[i].coverArt = shelfCover(i);
      rebuilding = rebuilding.then(() => (target as Shelf).setCover(i, shelfBooks[i].coverArt));
    }
  }
  refresh();
  showPicture();
  showPlacement();
  showFeel();
  save();
}
const undo = () => {
  const s = history.undo();
  if (s) void restore(s);
};
const redo = () => {
  const s = history.redo();
  if (s) void restore(s);
};

/** A version's thumbnail: its cover's picture, else its cover and paper colours as a small open book. */
const thumb = (id: number): string => {
  const shot = shots.get(id);
  if (shot) return `url("${shot}") center / contain no-repeat, var(--surface-bg)`;
  const v = history.get(id);
  if (!v) return "";
  const key = pictureKey();
  // The cover in view's picture; on a shelf, else the picture of whichever book had one.
  const still =
    stills.get(v.pictureIds[key] ?? "") ??
    Object.values(v.pictureIds)
      .map((p) => stills.get(p))
      .find(Boolean);
  const b = asShelf ? shelfBooks[selectedNow] : undefined;
  const cover = b?.cover ?? v.design.cover;
  const accent = b?.accent ?? v.design.accent;
  if (still) return `url("${still}") center / cover no-repeat, ${cover}`;
  const ink = `${v.design.ink}66`;
  return (
    `linear-gradient(${accent}, ${accent}) 14% 38% / 22% 2px no-repeat, ` +
    `repeating-linear-gradient(transparent 0 3px, ${ink} 3px 4px) 78% 50% / 34% 62% no-repeat, ` +
    `linear-gradient(90deg, ${cover} 0 48%, ${v.design.paper} 48%)`
  );
};

const controls = new HistoryControls(pane.element, {
  undo,
  redo,
  jump: (id) => {
    const s = history.jump(id);
    if (s) void restore(s);
  },
  clear: () => history.reset("Start"),
  thumb,
});

// ⌘Z / Ctrl+Z, and ⇧⌘Z / Ctrl+Y, wherever no text is being typed (a field keeps its own undo).
addEventListener(
  "keydown",
  (e) => {
    if (!(e.metaKey || e.ctrlKey) || e.altKey) return;
    const k = e.key.toLowerCase();
    if (k !== "z" && k !== "y") return;
    const t = e.target as HTMLElement | null;
    if (t && (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.isContentEditable)) return;
    e.preventDefault();
    e.stopPropagation();
    if (k === "y" || e.shiftKey) redo();
    else undo();
  },
  true,
);
// A slider's drag is one version, committed as the pointer lets go (after its last change).
const settle = () => {
  if (history.dirty) queueMicrotask(() => history.flush());
};
addEventListener("pointerup", settle, true);
addEventListener("pointercancel", settle, true);

refresh();
history.reset("Start");
