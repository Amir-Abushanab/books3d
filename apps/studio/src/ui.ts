/**
 * The panel's own pieces, mounted inside Tweakpane's folders where it has no view for them (preset
 * tiles, chips, the picture drop zone), and the info button every knob carries: a press (or Enter,
 * or a tap) opens a line under the knob on what it does, and "Explain every knob" opens them all.
 */

import type { FolderApi } from "tweakpane";

type Attrs = Record<string, string | number | boolean | undefined | null>;
type Child = Node | string | null | undefined | false;

/** `h("button.b3-chip", { type: "button" }, "Label")`: a tag with optional `.class` suffixes. */
export function h<K extends keyof HTMLElementTagNameMap>(sel: K | `${K}.${string}`, attrs: Attrs = {}, ...children: Child[]): HTMLElementTagNameMap[K] {
  const [tag, ...classes] = sel.split(".");
  const el = document.createElement(tag as K);
  if (classes.length) el.className = classes.join(" ");
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null || v === false) continue;
    if (k === "text") el.textContent = String(v);
    else el.setAttribute(k, v === true ? "" : String(v));
  }
  for (const c of children) if (c !== null && c !== undefined && c !== false) el.append(c);
  return el;
}

/** Something with an element that can be hidden (a Tweakpane blade, or a mounted block). */
export interface Blade {
  element: HTMLElement;
  hidden: boolean;
}

/** Puts an element into a folder at the current position (a separator blade, re-skinned). */
export function mount(folder: FolderApi, el: HTMLElement): Blade {
  const blade = folder.addBlade({ view: "separator" }) as unknown as Blade;
  blade.element.replaceChildren(el);
  blade.element.classList.add("b3-blade");
  return blade;
}

let hints = 0;

/**
 * Gives a blade an info button by its label and the line it opens beneath it (`code`, the option's
 * name in code, shown after it). The label's tooltip says it too.
 */
export function explain(blade: Blade, label: string, hint: string, code?: string): void {
  const id = `b3-hint-${++hints}`;
  const p = h("p.b3-hint", { id }, hint, code ? h("code", { text: code }) : null);
  const b = h("button.b3-info", { type: "button", "aria-expanded": "false", "aria-controls": id, "aria-label": `What ${label} does`, title: hint, text: "i" });
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    const open = !p.classList.contains("is-open");
    p.classList.toggle("is-open", open);
    b.setAttribute("aria-expanded", String(open));
  });
  const where = blade.element.querySelector<HTMLElement>(".tp-lblv_l, .b3-row-label") ?? blade.element;
  where.append(b);
  where.title = hint;
  blade.element.classList.add("b3-explained");
  (blade.element.querySelector(".b3-row") ?? blade.element).append(p);
}

/** A short note under a folder's title. */
export function note(folder: FolderApi, text: string): Blade {
  return mount(folder, h("p.b3-note", { text }));
}

export interface Choice<T extends string> {
  value: T;
  label: string;
  title?: string;
}

/** A row of 2–4 buttons, one of them on, with a label in Tweakpane's label column. */
export function segmented<T extends string>(
  folder: FolderApi,
  label: string,
  options: readonly Choice<T>[],
  get: () => T,
  set: (v: T) => void,
): Blade & { refresh(): void } {
  const group = h("div.b3-seg", { role: "radiogroup", "aria-label": label });
  const buttons = options.map((o) => {
    const b = h("button.b3-seg-btn", { type: "button", role: "radio", "data-value": o.value, title: o.title ?? o.label, text: o.label });
    b.addEventListener("click", () => {
      set(o.value);
      refresh();
    });
    group.append(b);
    return b;
  });
  const refresh = () => {
    for (const b of buttons) {
      const on = b.dataset.value === get();
      b.classList.toggle("is-on", on);
      b.setAttribute("aria-checked", String(on));
    }
  };
  refresh();
  const blade = mount(folder, h("div.b3-row", {}, h("span.b3-row-label", { text: label }), group));
  return Object.assign(blade, { refresh });
}

/** Small buttons side by side. */
export function buttons(folder: FolderApi, list: { label: string; title: string; onClick: (b: HTMLButtonElement) => void }[]): Blade {
  const row = h("div.b3-btnrow");
  for (const spec of list) {
    const b = h("button.b3-mini", { type: "button", title: spec.title, text: spec.label });
    b.addEventListener("click", () => spec.onClick(b));
    row.append(b);
  }
  return mount(folder, row);
}

/** Says a button's job is done for a moment ("Copied"). */
export function flash(b: HTMLButtonElement, text: string): void {
  const was = b.dataset.label ?? b.textContent ?? "";
  b.dataset.label = was;
  b.textContent = text;
  b.classList.add("is-done");
  setTimeout(() => {
    b.textContent = was;
    b.classList.remove("is-done");
  }, 1200);
}
