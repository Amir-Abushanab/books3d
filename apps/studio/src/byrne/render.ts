/**
 * Byrne's diagrams and coloured symbols as SVG, drawn from the transcription's geometry (`types.ts`):
 * a plate as the page prints it, and the small copies of its parts that stand in the text in place of
 * letters, level bars for lines, and Byrne's own signs. Everything here is drawn by us from the 1847
 * plates' geometry; nothing is copied from any recreation.
 */

import type { Dash, El, Hidden, Ink, Plate } from "./types.ts";

/** Byrne's inks as printed, on white (the paper's colour is the book's own). */
export const INK: Record<Ink, string> = { r: "#e4533a", y: "#f0b53a", b: "#24528f", k: "#1d1d1b" };

/** A plate's lines, in its units (hundredths of the measure). */
const LINE = 0.62;

type Pt = readonly [number, number];
type Els = (El & Hidden)[];

const f = (n: number) => String(Math.round(n * 1000) / 1000);

/** A plate's point, by name. */
function pt(p: Plate, name: string): Pt {
  const v = p.pts[name];
  if (!v) throw new Error(`byrne: no point ${name}`);
  return v;
}

const dist = (a: Pt, b: Pt) => Math.hypot(b[0] - a[0], b[1] - a[1]);

/** The stroke's dash pattern, for a line `w` wide. */
function dash(d: Dash | undefined, w: number): string {
  if (d === 1) return ` stroke-dasharray="0 ${f(w * 2.1)}" stroke-linecap="round"`;
  if (d === 2) return ` stroke-dasharray="${f(w * 3.4)} ${f(w * 2.2)}"`;
  return "";
}

/** An angle's sector: from the vertex `v` between the rays to `a` and `b`, the side under 180°. */
function sector(a: Pt, v: Pt, b: Pt, r: number): string {
  const ua = Math.atan2(a[1] - v[1], a[0] - v[0]);
  const ub = Math.atan2(b[1] - v[1], b[0] - v[0]);
  let d = ub - ua;
  while (d <= -Math.PI) d += 2 * Math.PI;
  while (d > Math.PI) d -= 2 * Math.PI;
  const p = (u: number): string => `${f(v[0] + r * Math.cos(u))} ${f(v[1] + r * Math.sin(u))}`;
  return `M${f(v[0])} ${f(v[1])}L${p(ua)}A${f(r)} ${f(r)} 0 0 ${d > 0 ? 1 : 0} ${p(ub)}Z`;
}

/** An arc about `o` from `a` clockwise on the page (y down) round to `b`. */
function arcPath(o: Pt, a: Pt, b: Pt): string {
  const r = dist(o, a);
  const ua = Math.atan2(a[1] - o[1], a[0] - o[0]);
  let ub = Math.atan2(b[1] - o[1], b[0] - o[0]);
  while (ub <= ua) ub += 2 * Math.PI;
  const end = [o[0] + r * Math.cos(ub), o[1] + r * Math.sin(ub)];
  return `M${f(a[0])} ${f(a[1])}A${f(r)} ${f(r)} 0 ${ub - ua > Math.PI ? 1 : 0} 1 ${f(end[0] ?? 0)} ${f(end[1] ?? 0)}`;
}

/** One element as SVG, its lines `w` wide (the plate's, or a small copy's). */
function element(p: Plate, e: El, w: number): string {
  const c = INK[e.c];
  if ("line" in e) {
    const [a, b] = [pt(p, e.line[0]), pt(p, e.line[1])];
    const sw = (e.w ?? 1) * w;
    return `<path d="M${f(a[0])} ${f(a[1])}L${f(b[0])} ${f(b[1])}" stroke="${c}" stroke-width="${f(sw)}"${dash(e.dash, sw)} fill="none"/>`;
  }
  if ("circle" in e) {
    const o = pt(p, e.circle[0]);
    const sw = (e.w ?? 1) * w;
    return `<circle cx="${f(o[0])}" cy="${f(o[1])}" r="${f(dist(o, pt(p, e.circle[1])))}" stroke="${c}" stroke-width="${f(sw)}"${dash(e.dash, sw)} fill="none"/>`;
  }
  if ("arc" in e) {
    const sw = (e.w ?? 1) * w;
    return `<path d="${arcPath(pt(p, e.arc[0]), pt(p, e.arc[1]), pt(p, e.arc[2]))}" stroke="${c}" stroke-width="${f(sw)}"${dash(e.dash, sw)} fill="none"/>`;
  }
  if ("angle" in e) return `<path d="${sector(pt(p, e.angle[0]), pt(p, e.angle[1]), pt(p, e.angle[2]), e.r ?? 4)}" fill="${c}"/>`;
  if ("fill" in e) return `<path d="M${e.fill.map((n) => pt(p, n).map(f).join(" ")).join("L")}Z" fill="${c}"/>`;
  const o = pt(p, e.dot);
  return `<circle cx="${f(o[0])}" cy="${f(o[1])}" r="${f(e.r ?? 0.8)}" fill="${c}"/>`;
}

/** The box an element takes: [x0, y0, x1, y1]. */
function extent(p: Plate, e: El): [number, number, number, number] {
  const box = (pts: Pt[], pad = 0): [number, number, number, number] => [
    Math.min(...pts.map((q) => q[0])) - pad,
    Math.min(...pts.map((q) => q[1])) - pad,
    Math.max(...pts.map((q) => q[0])) + pad,
    Math.max(...pts.map((q) => q[1])) + pad,
  ];
  if ("line" in e) return box(e.line.map((n) => pt(p, n)));
  if ("circle" in e) {
    const o = pt(p, e.circle[0]);
    return box([o], dist(o, pt(p, e.circle[1])));
  }
  if ("arc" in e) {
    // The arc's ends and whichever of its compass points it passes.
    const o = pt(p, e.arc[0]);
    const [a, b] = [pt(p, e.arc[1]), pt(p, e.arc[2])];
    const r = dist(o, a);
    const ua = Math.atan2(a[1] - o[1], a[0] - o[0]);
    let ub = Math.atan2(b[1] - o[1], b[0] - o[0]);
    while (ub <= ua) ub += 2 * Math.PI;
    const pts: Pt[] = [a, [o[0] + r * Math.cos(ub), o[1] + r * Math.sin(ub)]];
    for (let k = Math.ceil(ua / (Math.PI / 2)); k * (Math.PI / 2) <= ub; k++)
      pts.push([o[0] + r * Math.cos((k * Math.PI) / 2), o[1] + r * Math.sin((k * Math.PI) / 2)]);
    return box(pts);
  }
  if ("angle" in e) {
    const [a, v, b] = e.angle.map((n) => pt(p, n)) as [Pt, Pt, Pt];
    const r = e.r ?? 4;
    const pts: Pt[] = [v];
    const ua = Math.atan2(a[1] - v[1], a[0] - v[0]);
    const ub = Math.atan2(b[1] - v[1], b[0] - v[0]);
    let d = ub - ua;
    while (d <= -Math.PI) d += 2 * Math.PI;
    while (d > Math.PI) d -= 2 * Math.PI;
    for (let i = 0; i <= 12; i++) pts.push([v[0] + r * Math.cos(ua + (d * i) / 12), v[1] + r * Math.sin(ua + (d * i) / 12)]);
    return box(pts);
  }
  if ("fill" in e) return box(e.fill.map((n) => pt(p, n)));
  return box([pt(p, e.dot)], e.r ?? 0.8);
}

/** The box round elements, grown by half a line. */
export function bounds(p: Plate, els: Els, w = LINE): [number, number, number, number] {
  const b = els.map((e) => extent(p, e));
  return [Math.min(...b.map((x) => x[0])) - w, Math.min(...b.map((x) => x[1])) - w, Math.max(...b.map((x) => x[2])) + w, Math.max(...b.map((x) => x[3])) + w];
}

/** A plate as the page prints it: an SVG `scale` px to its unit, its box (in units) as well. */
export function plateSvg(p: Plate, scale: number): { svg: string; box: [number, number, number, number] } {
  const shown = p.els.filter((e) => !e.hide);
  const box = bounds(p, shown);
  const [x0, y0, x1, y1] = box;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${f((x1 - x0) * scale)}" height="${f((y1 - y0) * scale)}" viewBox="${f(x0)} ${f(y0)} ${f(x1 - x0)} ${f(y1 - y0)}">${shown.map((e) => element(p, e, LINE)).join("")}</svg>`;
  return { svg, box };
}

/** An inline SVG `w` × `h` ems, its middle at the x-height's. */
const inline = (w: number, h: number, viewBox: string, body: string, cls = "by-s") =>
  `<svg class="${cls}" xmlns="http://www.w3.org/2000/svg" style="width:${f(w)}em;height:${f(h)}em;vertical-align:${f(0.3 - h / 2)}em" viewBox="${viewBox}" preserveAspectRatio="none">${body}</svg>`;

/** Byrne's lines in the text: a level bar for each, joined end to end. */
function bars(p: Plate, ids: string[]): string {
  const lines = ids.map((id) => {
    const e = p.els.find((x) => x.id === id);
    if (!e || !("line" in e)) throw new Error(`byrne: ${id} is not a line`);
    return e;
  });
  const lengths = lines.map((e) => dist(pt(p, e.line[0]), pt(p, e.line[1])));
  const total = lengths.reduce((a, b) => a + b, 0) || 1;
  // A lone line is about two ems; a sum longer, its parts in proportion.
  const width = lines.length === 1 ? 2.3 : Math.min(4.6, 2.3 * lines.length ** 0.6);
  const h = 0.32;
  let x = 0;
  const body = lines
    .map((e, i) => {
      const len = (width * (lengths[i] ?? 0)) / total;
      const s = `<path d="M${f(x)} ${h / 2}H${f(x + len)}" stroke="${INK[e.c]}" stroke-width="0.15"${dash(e.dash, 0.15)} fill="none"/>`;
      x += len;
      return s;
    })
    .join("");
  return inline(width, h, `0 0 ${f(width)} ${h}`, body);
}

/** A small copy of a plate's parts, `h` ems tall (or narrower, at most `MAX_W` ems wide). */
function copy(p: Plate, ids: string[], h: number | undefined): string {
  const els = ids.map((id) => {
    const e = p.els.find((x) => x.id === id);
    if (!e) throw new Error(`byrne: no element ${id}`);
    return e;
  });
  const angles = els.every((e) => "angle" in e);
  const height = h ?? (angles ? 1 : 1.3);
  const raw = bounds(p, els, 0);
  const bw = Math.max(raw[2] - raw[0], 1e-3);
  const bh = Math.max(raw[3] - raw[1], 1e-3);
  // Ems per unit: the copy's height, unless that makes it too wide.
  const k = Math.min(height / bh, 3.4 / bw);
  const lw = 0.1 / k;
  const [x0, y0, x1, y1] = [raw[0] - lw, raw[1] - lw, raw[2] + lw, raw[3] + lw];
  const body = els.map((e) => element(p, e, lw)).join("");
  return inline((x1 - x0) * k, (y1 - y0) * k, `${f(x0)} ${f(y0)} ${f(x1 - x0)} ${f(y1 - y0)}`, body);
}

/** Byrne's signs, drawn: therefore, because, a right angle, two right angles, a point, and the rest. */
const SIGNS: Record<string, string> = {
  "∴": inline(
    0.62,
    0.62,
    "0 0 10 10",
    `<g fill="${INK.k}"><circle cx="5" cy="2" r="1.3"/><circle cx="1.6" cy="8" r="1.3"/><circle cx="8.4" cy="8" r="1.3"/></g>`,
    "by-g",
  ),
  "∵": inline(
    0.62,
    0.62,
    "0 0 10 10",
    `<g fill="${INK.k}"><circle cx="5" cy="8" r="1.3"/><circle cx="1.6" cy="2" r="1.3"/><circle cx="8.4" cy="2" r="1.3"/></g>`,
    "by-g",
  ),
  "⊥": inline(0.7, 0.7, "0 0 10 10", `<path d="M5 0.5V9.2M0.5 9.2H9.5" stroke="${INK.k}" stroke-width="1.1" fill="none"/>`, "by-g"),
  "∥": inline(0.45, 0.8, "0 0 10 10", `<path d="M3 0V10M7 0V10" stroke="${INK.k}" stroke-width="1.3" fill="none"/>`, "by-g"),
  "⊏": inline(0.6, 0.6, "0 0 10 10", `<path d="M9.5 0.8H1V9.2H9.5" stroke="${INK.k}" stroke-width="1.2" fill="none"/>`, "by-g"),
  "⊐": inline(0.6, 0.6, "0 0 10 10", `<path d="M0.5 0.8H9V9.2H0.5" stroke="${INK.k}" stroke-width="1.2" fill="none"/>`, "by-g"),
  // A brace's pieces, one to a line, a line's height tall so they join from line to line.
  ...Object.fromEntries(
    (
      [
        ["⎧", "M9 1Q3 1 3 7V20"],
        ["⎩", "M3 0V13Q3 19 9 19"],
        ["⎫", "M1 1Q7 1 7 7V20"],
        ["⎭", "M7 0V13Q7 19 1 19"],
        ["⎬", "M3 0V7Q3 10 9 10Q3 10 3 13V20"],
      ] as const
    ).map(([c, d]) => [c, inline(0.5, 1.62, "0 0 10 20", `<path d="${d}" stroke="${INK.k}" stroke-width="1.1" fill="none"/>`, "by-g")]),
  ),
  "=": inline(0.9, 0.5, "0 0 18 10", `<path d="M1 2.8H17M1 7.2H17" stroke="${INK.k}" stroke-width="1.7" fill="none"/>`, "by-g"),
  "≠": inline(0.6, 0.6, "0 0 10 10", `<path d="M0.5 3.4H9.5M0.5 6.6H9.5M7 0.5L3 9.5" stroke="${INK.k}" stroke-width="1" fill="none"/>`, "by-g"),
  "=rt": inline(
    0.9,
    0.62,
    "0 0 14 10",
    `<path d="M1 9H13M7 9V1" stroke="${INK.k}" stroke-width="1.2" fill="none"/><path d="M7 9V5.6H10.4" stroke="${INK.k}" stroke-width="0.8" fill="none"/>`,
  ),
  "=2rt": inline(
    1.5,
    0.8,
    "0 0 20 10.6",
    `<path d="M1 9.6A9 9 0 0 1 19 9.6Z" fill="none" stroke="${INK.k}" stroke-width="1.1"/><path d="M10 9.6V0.6" stroke="${INK.k}" stroke-width="1.1"/>`,
  ),
  "=pt": inline(
    0.5,
    0.5,
    "0 0 10 10",
    `<circle cx="5" cy="5" r="3.6" fill="none" stroke="${INK.k}" stroke-width="1"/><circle cx="5" cy="5" r="1.6" fill="${INK.k}"/>`,
  ),
};

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] ?? c);

/**
 * A line of Byrne's text as HTML: its words, `_italic_`, its coloured symbols from the page's plates
 * (`{…}` tokens, as `types.ts` describes them) and its signs drawn.
 */
export function textHtml(text: string, plates: Record<string, Plate>): string {
  const find = (id: string): Plate => {
    for (const p of Object.values(plates)) if (p.els.some((e) => e.id === id)) return p;
    throw new Error(`byrne: no element ${id} on this page`);
  };
  let italic = false;
  let out = "";
  for (const part of text.split(/(\{[^}]*\}|_|[∴∵⊥∥⊏⊐≠⎧⎩⎫⎭⎬]|(?<![^ ])=(?![^ ]))/)) {
    if (!part) continue;
    if (part === "_") {
      out += italic ? "</i>" : "<i>";
      italic = !italic;
    } else if (SIGNS[part]) out += SIGNS[part];
    else if (part.startsWith("{")) {
      const [body = "", at] = part.slice(1, -1).split("@");
      const h = at ? Number(at) : undefined;
      if (SIGNS[body]) out += SIGNS[body];
      else if (body.includes("+")) {
        const ids = body.split("+");
        out += bars(find(ids[0] ?? ""), ids);
      } else {
        const tilted = body.startsWith("~");
        const ids = body.replace(/^~/, "").split(/\s+/).filter(Boolean);
        const p = find(ids[0] ?? "");
        const lone = ids.length === 1 && p.els.find((e) => e.id === ids[0] && "line" in e);
        out += lone && !tilted ? bars(p, ids) : copy(p, ids, h);
      }
    } else out += esc(part);
  }
  if (italic) out += "</i>";
  return out;
}

/** A line of text with each run of non-spaces that holds a symbol and more kept whole («({AB})», «{AB},»). */
export function textLine(text: string, plates: Record<string, Plate>): string {
  const out: string[] = [];
  let plain: string[] = [];
  const flush = () => {
    if (plain.length) out.push(textHtml(plain.join(" "), plates));
    plain = [];
  };
  for (const w of text.split(" ")) {
    if (/\{[^}]*\}/.test(w) && w.replace(/\{[^}]*\}/g, "")) {
      flush();
      out.push(`<span class="y-nw">${textHtml(w, plates)}</span>`);
    } else plain.push(w);
  }
  flush();
  return out.join(" ");
}
