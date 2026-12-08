/**
 * The Book of Hours' pages as HTML: the calendar, each month a full-page miniature (the Limbourg
 * brothers' and their successors', from the Très Riches Heures) on the verso facing the month's page
 * on the recto, then a selection of the texts in two columns of textura on vellum, rubrics in red,
 * each section opening with a painted initial inside a full border of ivy and each verse with a champ
 * initial, the short lines closed with line fillers.
 */

import { paginate } from "@books3d/core";
import { bar, BLUE, ornamentCss, painted, rinceaux, ROSE, sprays, VERMILION, type Rect } from "./ornament.ts";
import * as T from "./text.ts";

export const FAMILY = "Texturina Hours";

/** The page's layout at `w` CSS pixels across for a page of `aspect`. */
export interface Geometry {
  w: number;
  h: number;
  top: number;
  /** From the gutter to the text. */
  inner: number;
  col: number;
  gap: number;
  lines: number;
  lead: number;
  size: number;
}

export function geometry(w: number, aspect: number): Geometry {
  const h = Math.round(w / aspect);
  const lead = Math.round(w * 0.033 * 100) / 100;
  const lines = Math.floor((h * 0.56) / lead);
  return {
    w,
    h,
    top: Math.round(h * 0.11),
    inner: Math.round(w * 0.11),
    col: Math.round(w * 0.27),
    gap: Math.round(w * 0.035),
    lines,
    lead,
    size: Math.round(w * 0.024 * 100) / 100,
  };
}

/** The text block's rectangle on a recto or a verso (its gutter mirrored). */
function block(g: Geometry, recto: boolean): Rect {
  const width = 2 * g.col + g.gap;
  return [recto ? g.inner : g.w - g.inner - width, g.top, width, g.lines * g.lead];
}

/** The type, shared by the columns as measured and as drawn. */
function typeCss(g: Geometry): string {
  return `
.b3-page { font-family: "${FAMILY}", serif; }
.b3-body, .h-col { font: ${g.size}px/${g.lead}px "${FAMILY}", serif; text-align: left; hyphens: none; -webkit-hyphens: none; }
.b3-body p, .h-col p { margin: 0; text-indent: 0; }
.h-head { text-align: left; }
.h-open { min-height: ${3 * g.lead}px; }
.h-init { float: left; margin: ${g.lead * 0.12}px ${g.lead * 0.25}px 0 0; }
${ornamentCss(g.lead)}`;
}

/** The stylesheet the columns are measured with: the type block a column. */
function measureStyle(g: Geometry): string {
  return `${typeCss(g)}
.b3-page.b3-page .b3-body { top: ${g.top}px; width: ${g.col}px; height: ${g.lines * g.lead}px; }`;
}

/** The stylesheet the pages are drawn with: the page is all ours. */
export function pageStyle(g: Geometry): string {
  return `${typeCss(g)}
.b3-page.b3-page .b3-body { left: 0; top: 0; width: ${g.w}px; height: ${g.h}px; overflow: hidden; }
.b3-page .b3-head, .b3-page .b3-folio { display: none; }
.h-col { position: absolute; width: ${g.col}px; height: ${g.lines * g.lead}px; overflow: hidden; }
.h-col > :first-child { margin-top: 0; }
.h-svg { position: absolute; left: 0; top: 0; }
.h-cal { position: absolute; font: ${g.size * 0.92}px/${g.lead * 0.85}px "${FAMILY}", serif; }
.h-row { display: flex; border-bottom: 0.4px solid rgba(180, 40, 30, 0.18); }
.h-row span { display: inline-block; text-align: right; }
.h-mini { position: absolute; }`;
}

// The calendar ---------------------------------------------------------------------------------

export const MONTHS = [
  "Ianuarius",
  "Februarius",
  "Martius",
  "Aprilis",
  "Maius",
  "Iunius",
  "Iulius",
  "Augustus",
  "September",
  "October",
  "November",
  "December",
];
const DAYS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/** A number in lower-case Roman numerals, as the calendars write them. */
export function roman(n: number): string {
  const table: [number, string][] = [
    [100, "c"],
    [90, "xc"],
    [50, "l"],
    [40, "xl"],
    [10, "x"],
    [9, "ix"],
    [5, "v"],
    [4, "iiii"],
    [1, "i"],
  ];
  let out = "";
  let left = n;
  for (const [v, s] of table) {
    while (left >= v) {
      out += s;
      left -= v;
    }
  }
  return out;
}

/** The Roman day of `day` (from 1) of month `m` (from 0): counted to the Nones, the Ides, the next Kalends. */
export function romanDay(m: number, day: number): string {
  const late = m === 2 || m === 4 || m === 6 || m === 9;
  const nones = late ? 7 : 5;
  const ides = late ? 15 : 13;
  if (day === 1) return "Kl";
  if (day < nones) return `${roman(nones - day + 1)} no`;
  if (day === nones) return "Nonas";
  if (day < ides) return `${roman(ides - day + 1)} id`;
  if (day === ides) return "Idus";
  return `${roman(DAYS[m] - day + 2)} kl`;
}

/** The dominical letters, a to g from the 1st of January (A for Sundays, capitalised as the calendars do). */
export function letter(dayOfYear: number): string {
  const l = "abcdefg"[dayOfYear % 7];
  return l === "a" ? "A" : l;
}

/** Month `m`'s page: the painted KL, the month's name, and a line a day, its dominical letter and Roman date. */
export function calendarPage(g: Geometry, m: number): string {
  const [x, , width] = block(g, true);
  const top = g.top * 0.8;
  // The month in its painted KL and a line a day, filling the page from the head to the foot's margin.
  const lead = (g.h * 0.8 - top) / (DAYS[m] + 4);
  const start = DAYS.slice(0, m).reduce((a, b) => a + b, 0);
  const kl = painted("KL", lead * 3.4, m % 2 ? ROSE : BLUE, FAMILY, 31 + m);
  let rows = "";
  for (let d = 1; d <= DAYS[m]; d++) {
    const i = start + d - 1;
    const day = romanDay(m, d);
    const l = letter(i);
    const big = day === "Kl" || day === "Nonas" || day === "Idus";
    rows +=
      `<div class="h-row" style="height:${lead.toFixed(2)}px"><span style="width:${(width * 0.12).toFixed(1)}px;color:${l === "A" ? VERMILION : "inherit"}">${l}</span>` +
      `<span style="width:${(width * 0.3).toFixed(1)}px;${big ? `color:${VERMILION}` : ""}">${day}</span></div>`;
  }
  const head = `<div style="display:flex;align-items:center;height:${(lead * 4).toFixed(1)}px">${kl}<span class="h-rub" style="margin-left:${(lead * 0.6).toFixed(1)}px;font-size:${(lead * 1.3).toFixed(1)}px">${MONTHS[m]}</span></div>`;
  const height = lead * (DAYS[m] + 4);
  const outer = x + width + 12;
  const sprayW = (g.w * 0.94 - outer) * 0.6;
  const svg = `<svg class="h-svg" aria-hidden="true" width="${g.w}" height="${g.h}">${bar(x - 9, top, 3.2, height)}${sprays([outer, top, sprayW, height], 40 + m)}</svg>`;
  return `${svg}<div class="h-cal" style="left:${x}px;top:${top}px;width:${width}px;font-size:${(lead * 0.78).toFixed(2)}px;line-height:${lead.toFixed(2)}px">${head}${rows}</div>`;
}

/** A full-page miniature, centred on the page with a vellum margin, its foot deeper. */
export function miniaturePage(g: Geometry, src: string, aspect: number, alt: string): string {
  const height = g.h * 0.84;
  const width = Math.min(g.w * 0.8, height * aspect);
  return `<img class="h-mini" src="${src}" alt="${alt}" style="left:${((g.w - width) / 2).toFixed(1)}px;top:${(g.h * 0.055).toFixed(1)}px;width:${width.toFixed(1)}px;height:${(width / aspect).toFixed(1)}px">`;
}

// The texts --------------------------------------------------------------------------------------

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");

let champ = 0;
/** A verse: its first letter a champ initial (blue and rose by turns), its last line filled. */
function verse(text: string, rubric = false): string {
  const r = champ++ % 2 ? " h-r" : "";
  return `<p class="h-f${rubric ? " h-rub" : ""}"><span class="h-t"><span class="h-ch${r}">${esc(text[0].toUpperCase())}</span>${esc(text.slice(1))}</span></p>`;
}

/** A versicle (V) or response (R), the sign crossed in red. */
function vr(sign: "V" | "R", text: string): string {
  return `<p class="h-f"><span class="h-t"><span class="h-vr">${sign}</span>${esc(text)}</span></p>`;
}

const rubric = (text: string) => `<p class="h-rub">${esc(text)}</p>`;

/** A section's opening: its rubric at the head of a page, a painted initial four lines high. */
function opening(g: Geometry, heads: string[], text: string, colour: string, seed: number): string {
  const first = heads.map((h, i) => `<p class="h-rub h-head" ${i ? "" : `style="break-before: recto"`}>${esc(h)}</p>`).join("");
  return `${first}<p class="h-open h-f">${painted(esc(text[0].toUpperCase()), g.lead * 3 - 2, colour, FAMILY, seed)}<span class="h-t"><span class="h-sr">${esc(text[0].toUpperCase())}</span>${esc(text.slice(1))}</span></p>`;
}

/** Splits a verse at its first `sep`, for a versicle and its response. */
const halves = (s: string, sep: string): [string, string] => {
  const i = s.indexOf(sep);
  return [s.slice(0, i + (sep.trim() ? sep.trim().length : 0)).trim(), s.slice(i + sep.length).trim()];
};

const psalm = (n: number, verses: string[]) => rubric(`Psalmus ${roman(n)}.`) + verses.map((v) => verse(v)).join("");
const hymn = (stanzas: string[][]) => rubric("Hymnus.") + stanzas.map((s) => verse(s.join(" "))).join("");

/** The texts as one run of HTML, each section starting a page (its first column). */
function textHtml(g: Geometry): string {
  champ = 0;
  const [labiaV, labiaR] = halves(T.labia, ", et ");
  const [adiutV, adiutR] = halves(T.adiutorium, "; ");
  const deus = vr("V", adiutV) + vr("R", adiutR);
  const parts = [T.gospel.slice(0, 5), T.gospel.slice(5, 9), T.gospel.slice(9, 13), T.gospel.slice(13)].map((p) => p.join(" "));
  return [
    opening(g, ["Evangelium secundum Ioannem."], parts[0], BLUE, 1) +
      parts
        .slice(1)
        .map((p) => verse(p))
        .join(""),
    opening(g, ["In officio Beatae Mariae.", "Ad matutinum."], labiaV, ROSE, 2) +
      vr("R", labiaR) +
      deus +
      verse(T.ave) +
      psalm(94, T.ps94) +
      hymn(T.quemTerra) +
      psalm(8, T.ps8),
    opening(g, ["Ad laudes."], adiutV, BLUE, 3) + vr("R", adiutR) + psalm(92, T.ps92) + hymn(T.oGloriosa) + verse(T.benedicta),
    opening(g, ["Ad vesperas."], adiutV, ROSE, 4) + vr("R", adiutR) + psalm(109, T.ps109),
    opening(g, ["Ad completorium."], T.compline, BLUE, 5) + deus + psalm(128, T.ps128) + hymn(T.teLucis),
  ].join("");
}

/** The texts in columns: each a column's HTML, a section's first column odd. */
export function columns(g: Geometry, aspect: number): string[] {
  return paginate(textHtml(g), { pageSize: g.w, aspect, lang: "la", style: measureStyle(g) });
}

/**
 * A page of text: two columns, and its ornament: a full border of ivy at a section's opening, else a
 * bar border beside the outer column with sprays off its head and foot into the outer margin.
 */
export function textPage(g: Geometry, recto: boolean, cols: string[], seed: number): string {
  const [x, y, width, height] = block(g, recto);
  const opens = cols[0]?.includes("h-open") ?? false;
  const outer = recto ? x + width + 12 : g.w * 0.06;
  const outerW = (recto ? g.w * 0.94 : x - 12) - outer;
  const sprayW = outerW * 0.6;
  let svg = bar(recto ? x + width + 6 : x - 9.2, y, 3.2, height) + sprays([recto ? outer : outer + outerW - sprayW, y, sprayW, height], seed);
  if (opens) {
    svg = rinceaux([outer, y, outerW, height], seed, g.w * 0.085);
    // A full border: the outer band, and bands at the gutter, the head and the foot.
    const gutter = recto ? g.w * 0.035 : x + width + 10;
    const gutterW = recto ? x - 10 - gutter : g.w * 0.965 - gutter;
    svg += rinceaux([gutter, y, gutterW, height], seed + 1, g.w * 0.085);
    svg += rinceaux([g.w * 0.05, g.h * 0.035, g.w * 0.9, y - 8 - g.h * 0.035], seed + 2, g.w * 0.085);
    svg += rinceaux([g.w * 0.05, y + height + 8, g.w * 0.9, g.h * 0.95 - y - height - 8], seed + 3, g.w * 0.085);
    svg += bar(recto ? x + width + 6 : x - 9.2, y, 3.2, height);
  }
  const html = cols.map((c, i) => `<div class="h-col" style="left:${x + i * (g.col + g.gap)}px;top:${y}px">${c}</div>`).join("");
  return `<svg class="h-svg" aria-hidden="true" width="${g.w}" height="${g.h}">${svg}</svg>${html}`;
}
