/**
 * Undo, redo and the version list, docked at the left of the panel's title bar (as the sister
 * studios dock theirs by the title): the book is the thing being made, so nothing floats over it,
 * and on a phone the book's own buttons keep the foot of the screen. Purely a view: it renders a
 * `HistoryState` and reports what is asked through its hooks.
 */

import type { HistoryState } from "./history.ts";
import { h } from "./ui.ts";

export interface HistoryHooks {
  undo(): void;
  redo(): void;
  jump(id: number): void;
  clear(): void;
  /** A version's thumbnail, as a CSS background. */
  thumb(id: number): string;
}

const mac = /Mac|iPhone|iPad/i.test(navigator.userAgent);
const UNDO = mac ? "Undo (⌘Z)" : "Undo (Ctrl+Z)";
const REDO = mac ? "Redo (⇧⌘Z)" : "Redo (Ctrl+Y)";

const svg = (paths: string) =>
  `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths}</svg>`;
const ICON = {
  undo: svg('<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>'),
  redo: svg('<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>'),
  list: svg('<path d="M8 6h13"/><path d="M8 12h13"/><path d="M8 18h13"/><path d="M3 6h.01"/><path d="M3 12h.01"/><path d="M3 18h.01"/>'),
};

function ago(t: number): string {
  const s = Math.max(0, Math.round((Date.now() - t) / 1000));
  if (s < 5) return "now";
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m`;
  const hours = Math.floor(m / 60);
  return hours < 24 ? `${hours}h` : `${Math.floor(hours / 24)}d`;
}

export class HistoryControls {
  private readonly undoBtn: HTMLButtonElement;
  private readonly redoBtn: HTMLButtonElement;
  private readonly listBtn: HTMLButtonElement;
  private readonly pop: HTMLDivElement;
  private readonly list: HTMLUListElement;
  private readonly clearBtn: HTMLButtonElement;
  private last: HistoryState = { canUndo: false, canRedo: false, entries: [] };
  private open = false;
  private tick: ReturnType<typeof setInterval> | undefined;

  constructor(
    host: HTMLElement,
    private readonly hooks: HistoryHooks,
  ) {
    const button = (act: string, icon: string, label: string) => {
      const b = h("button.b3-hist-btn", { type: "button", "data-act": act, "aria-label": label, title: label });
      b.innerHTML = icon;
      return b;
    };
    this.undoBtn = button("undo", ICON.undo, UNDO);
    this.redoBtn = button("redo", ICON.redo, REDO);
    this.listBtn = button("list", ICON.list, "Version history");
    this.listBtn.setAttribute("aria-expanded", "false");
    this.clearBtn = h("button.b3-hist-clear", { type: "button", "data-act": "clear", text: "Clear" });
    this.list = h("ul.b3-hist-list");
    this.pop = h(
      "div.b3-hist-pop",
      { role: "dialog", "aria-label": "Version history" },
      h("div.b3-hist-head", {}, h("span", { text: "History" }), this.clearBtn),
      this.list,
    );
    this.pop.hidden = true;
    const bar = h("div.b3-hist", { role: "group", "aria-label": "Undo and history" }, this.undoBtn, this.redoBtn, this.listBtn);
    host.prepend(bar);
    document.body.append(this.pop);
    for (const el of [bar, this.pop]) el.addEventListener("click", this.onClick);
    // Clicks on the cluster aren't the title bar's (which folds the panel).
    bar.addEventListener("pointerdown", (e) => e.stopPropagation());
    document.addEventListener("pointerdown", (e) => {
      if (this.open && !this.pop.contains(e.target as Node) && !bar.contains(e.target as Node)) this.setOpen(false);
    });
    document.addEventListener("keydown", (e) => {
      if (this.open && e.key === "Escape") {
        e.stopPropagation();
        this.setOpen(false);
        this.listBtn.focus();
      }
    });
    addEventListener("resize", () => this.place());
    this.render();
  }

  update(state: HistoryState): void {
    this.last = state;
    this.render();
  }

  private onClick = (e: MouseEvent): void => {
    e.stopPropagation();
    const b = (e.target as HTMLElement).closest("button");
    if (!b || b.getAttribute("aria-disabled") === "true") return;
    const act = b.dataset.act;
    if (act === "undo") this.hooks.undo();
    else if (act === "redo") this.hooks.redo();
    else if (act === "list") this.setOpen(!this.open);
    else if (act === "clear") this.hooks.clear();
    else if (b.dataset.id) this.hooks.jump(Number(b.dataset.id));
  };

  private setOpen(open: boolean): void {
    this.open = open;
    this.pop.hidden = !open;
    this.listBtn.setAttribute("aria-expanded", String(open));
    this.listBtn.classList.toggle("is-on", open);
    clearInterval(this.tick);
    if (open) {
      this.place();
      this.tick = setInterval(() => this.times(), 20000);
    }
    this.render();
  }

  /** The list hangs under the cluster, kept on screen. */
  private place(): void {
    if (!this.open) return;
    const r = this.listBtn.getBoundingClientRect();
    const w = Math.min(260, innerWidth - 16);
    this.pop.style.width = `${w}px`;
    this.pop.style.left = `${Math.max(8, Math.min(r.left - 52, innerWidth - w - 8))}px`;
    this.pop.style.top = `${r.bottom + 6}px`;
  }

  private render(): void {
    const off = (b: HTMLButtonElement, v: boolean) => {
      b.setAttribute("aria-disabled", String(v));
      b.classList.toggle("is-off", v);
    };
    off(this.undoBtn, !this.last.canUndo);
    off(this.redoBtn, !this.last.canRedo);
    off(this.clearBtn, this.last.entries.length <= 1);
    if (!this.open) return;
    const rows = this.last.entries
      .slice()
      .reverse()
      .map((e) => {
        const thumb = h("span.b3-hist-thumb", { "aria-hidden": "true" });
        thumb.style.background = this.hooks.thumb(e.id);
        return h(
          "li",
          {},
          h(
            "button.b3-hist-row",
            { type: "button", "data-id": e.id, "aria-current": e.current ? "true" : undefined },
            thumb,
            h("span.b3-hist-label", { text: e.label }),
            h("span.b3-hist-time", { text: ago(e.time), "data-time": e.time }),
          ),
        );
      });
    this.list.replaceChildren(...rows);
    for (const r of this.list.querySelectorAll('[aria-current="true"]')) r.classList.add("is-current");
  }

  /** Just the times, so the tick never rebuilds the list. */
  private times(): void {
    for (const t of this.list.querySelectorAll<HTMLElement>(".b3-hist-time")) t.textContent = ago(Number(t.dataset.time));
  }
}
