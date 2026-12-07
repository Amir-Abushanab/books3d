/**
 * Book Studio's own covers: a series of classics, each drawn on the canvas at run time. One series
 * look holds the shelf together (the spine's head and foot rules, the title running down it in
 * spaced capitals, the author's surname, the series number in a small lozenge at the foot, and the
 * front's type set the same way); each book has its own ground, foil and a motif fitting the story,
 * stamped in foil, printed in ink, pressed blind into the cloth or varnished.
 */

import { metalSwatch, onBoard, onSpine, type Cover, type CoverLayout, type CoverMaterial, type CoverPass, type CoverRect } from "@books3d/core";

type G = CanvasRenderingContext2D;

const SERIF = `"Iowan Old Style", "Palatino Linotype", Palatino, "Book Antiqua", Georgia, ui-serif, serif`;

/** A CSS hex colour mixed toward another by `t`. */
/** A CSS hex colour's brightness, 0…1. */
function luma(hex: string): number {
  const n = Number.parseInt(hex.slice(1), 16);
  return (0.2126 * ((n >> 16) & 255) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255)) / 255;
}

function mix(a: string, b: string, t: number): string {
  const p = (h: string) => {
    const n = Number.parseInt(h.replace("#", ""), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  };
  const [x, y] = [p(a), p(b)];
  return `rgb(${x.map((v, i) => Math.round(v + (y[i] - v) * t)).join(",")})`;
}

/** A pen for one pass: each mark says how it is made, and draws only in the passes that make it. */
class Pen {
  constructor(
    readonly g: G,
    readonly pass: CoverPass,
    readonly L: CoverLayout,
    /** The foil's colour, as the art under it. */
    readonly metal: string,
  ) {}

  get H(): number {
    return this.L.height;
  }

  private run(style: string, f: (g: G) => void): void {
    const g = this.g;
    g.save();
    g.fillStyle = style;
    g.strokeStyle = style;
    f(g);
    g.restore();
  }

  /** Printed in ink (or a paper's colour). */
  print(colour: string, f: (g: G) => void): void {
    if (this.pass === "art") this.run(colour, f);
  }

  /** Stamped in foil (pressed in a little). */
  foil(f: (g: G) => void): void {
    if (this.pass === "foil") this.run("#fff", f);
    else if (this.pass === "art") this.run(this.metal, f);
  }

  /** Pressed in without foil (`depth` 0…1): the hot tool darkens what it presses a little, too. */
  blind(f: (g: G) => void, depth = 0.55): void {
    const v = Math.round(128 * (1 - depth));
    if (this.pass === "emboss") this.run(`rgb(${v},${v},${v})`, f);
    else if (this.pass === "art" && depth > 0) this.run(`rgba(0,0,0,${(0.3 * depth).toFixed(3)})`, f);
  }

  /** Raised (`height` 0…1). */
  raise(f: (g: G) => void, height = 0.45): void {
    const v = Math.round(128 + 127 * height);
    if (this.pass === "emboss") this.run(`rgb(${v},${v},${v})`, f);
  }

  /** Varnished. */
  gloss(f: (g: G) => void): void {
    if (this.pass === "gloss") this.run("#fff", f);
  }
}

/** Sets text: `px` high, spaced by `track` em, in `style` (e.g. "italic 400"), aligned `align`. */
function text(g: G, s: string, x: number, y: number, px: number, opts: { style?: string; track?: number; align?: CanvasTextAlign; max?: number } = {}): number {
  g.font = `${opts.style ?? "500"} ${px}px ${SERIF}`;
  if ("letterSpacing" in g) g.letterSpacing = `${opts.track ?? 0}em`;
  g.textAlign = opts.align ?? "center";
  g.textBaseline = "alphabetic";
  let size = px;
  while (opts.max && g.measureText(s).width > opts.max && size > 6) {
    size *= 0.95;
    g.font = `${opts.style ?? "500"} ${size}px ${SERIF}`;
  }
  // Letter spacing pads the end of the line too: centre the letters, not the padding.
  const pad = opts.align === "center" || opts.align == null ? (size * (opts.track ?? 0)) / 2 : 0;
  g.fillText(s, x + pad, y);
  return size;
}

/** Lines of `s` no wider than `max` at the current font. */
function lines(g: G, s: string, max: number): string[] {
  const out: string[] = [];
  let line = "";
  for (const w of s.split(/\s+/)) {
    const next = line ? `${line} ${w}` : w;
    if (line && g.measureText(next).width > max) {
      out.push(line);
      line = w;
    } else line = next;
  }
  if (line) out.push(line);
  return out;
}

/** The title in spaced capitals, centred on `cx` from baseline `y`, in at most `rows` lines no wider than `max`; returns the last baseline. */
function titleLines(g: G, title: string, cx: number, y: number, px: number, max: number, rows = 3, style = "500", track = 0.14): number {
  let size = px;
  let ls: string[];
  for (;;) {
    g.font = `${style} ${size}px ${SERIF}`;
    if ("letterSpacing" in g) g.letterSpacing = `${track}em`;
    ls = lines(g, title.toUpperCase(), max);
    if ((ls.length <= rows && ls.every((l) => g.measureText(l).width <= max)) || size < 8) break;
    size *= 0.94;
  }
  ls.forEach((l, i) => text(g, l, cx, y + i * size * 1.28, size, { style, track }));
  return y + (ls.length - 1) * size * 1.28;
}

const frame = (g: G, x: number, y: number, w: number, h: number, lw: number) => {
  g.lineWidth = lw;
  g.strokeRect(x, y, w, h);
};

/** Within `r`, clipped. */
function clip(g: G, r: CoverRect, f: () => void): void {
  g.save();
  g.beginPath();
  g.rect(r.x, r.y, r.width, r.height);
  g.clip();
  f();
  g.restore();
}

/** A diamond (lozenge) centred on x, y. */
function lozenge(g: G, x: number, y: number, w: number, h: number): void {
  g.beginPath();
  g.moveTo(x, y - h / 2);
  g.lineTo(x + w / 2, y);
  g.lineTo(x, y + h / 2);
  g.lineTo(x - w / 2, y);
  g.closePath();
}

/**
 * A rainbow swatch for holographic (silver) foil: the hue runs down the swatch one and a half
 * times, which the board's turn sweeps (the lookup's y follows the normal's x), and once across it,
 * which its tilt and its height in view sweep, so the foil changes colour as the book turns and
 * bands from head to foot.
 */
function rainbow(g: G, r: CoverRect): void {
  const cols = 24;
  const rows = 96;
  const w = r.width / cols;
  const h = r.height / rows;
  for (let j = 0; j < rows; j++) {
    for (let i = 0; i < cols; i++) {
      const hue = 360 * (i / cols + 1.5 * (j / rows));
      g.fillStyle = `hsl(${hue.toFixed(1)} 85% 64%)`;
      g.fillRect(r.x + i * w, r.y + j * h, w + 0.5, h + 0.5);
    }
  }
}

/** What a design is given: the pen, the layout's regions, and the book. */
interface Ctx {
  d: Pen;
  L: CoverLayout;
  F: CoverRect;
  B: CoverRect;
  S: CoverRect;
  H: number;
  title: string;
  author: string;
  ground: string;
  metal: string;
  no: number;
}

interface Design {
  /** The case: cloth (with foil) or printed paper over board. */
  material: Partial<CoverMaterial>;
  /** Holographic: silver foil over a rainbow swatch. */
  holo?: boolean;
  front: (c: Ctx) => void;
  /** The back board (by default the series device, pressed in). */
  back?: (c: Ctx) => void;
  /** The spine's ground, when it isn't the case's (a printed label), and how its type is made. */
  spine?: { label?: string; span?: [number, number]; ink?: string; gloss?: boolean };
  /** The front's title block: foil (default) or printed in this colour, where (fractions of the height), and its size. */
  type?: { ink?: string; y?: number; size?: number; author?: number; none?: boolean; max?: number; rows?: number };
}

/** The front's title block: the title in spaced capitals, a short rule, the author in italics. */
function frontType(c: Ctx, t: Design["type"] = {}): void {
  if (t.none) return;
  const { d, F, H } = c;
  const cx = F.x + F.width * 0.52;
  const draw = (g: G) => {
    const last = titleLines(g, c.title, cx, H * (t.y ?? 0.24), H * (t.size ?? 0.052), F.width * (t.max ?? 0.74), t.rows ?? 3);
    g.fillRect(cx - F.width * 0.05, last + H * 0.034, F.width * 0.1, Math.max(1.5, H * 0.0028));
    text(g, c.author, cx, last + H * (t.author ?? 0.088), H * 0.03, { style: "italic 400", track: 0.02, max: F.width * 0.7 });
  };
  if (t.ink) d.print(t.ink, draw);
  else d.foil(draw);
}

/** The series spine: rules at head and foot, the title down it, the surname, and the number in a lozenge. */
function spine(c: Ctx, s: Design["spine"] = {}): void {
  const { d, L, S, H } = c;
  if (s.label) {
    const [a, b] = s.span ?? [0.1, 0.72];
    d.print(s.label, (g) => g.fillRect(S.x, H * a, S.width, H * (b - a)));
    if (s.gloss) d.gloss((g) => g.fillRect(S.x, H * a, S.width, H * (b - a)));
    d.blind((g) => {
      g.fillRect(S.x, H * a - 2, S.width, 4);
      g.fillRect(S.x, H * b - 2, S.width, 4);
    }, 0.4);
  }
  const marks = (g: G) =>
    onSpine(g, L, (across) => {
      const w = across;
      // Head and foot: a thick and a thin rule.
      for (const [at, lw] of [
        [0.045, 0.006],
        [0.058, 0.0022],
        [0.942, 0.0022],
        [0.955, 0.006],
      ] as const)
        g.fillRect(at * H - (lw * H) / 2, -w * 0.36, lw * H, w * 0.72);
      // The title, fitted between the head and the author.
      g.textBaseline = "middle";
      g.font = `500 ${w * 0.4}px ${SERIF}`;
      if ("letterSpacing" in g) g.letterSpacing = "0.16em";
      g.textAlign = "center";
      let px = Math.min(w * 0.4, H * 0.05);
      const room = H * 0.56;
      for (;;) {
        g.font = `500 ${px}px ${SERIF}`;
        if (g.measureText(c.title.toUpperCase()).width <= room || px < 6) break;
        px *= 0.95;
      }
      g.fillText(c.title.toUpperCase(), H * 0.41 + px * 0.08, 0);
      const surname = c.author.split(/\s+/).pop() ?? "";
      let ap = Math.min(w * 0.26, H * 0.024);
      g.font = `italic 400 ${ap}px ${SERIF}`;
      if ("letterSpacing" in g) g.letterSpacing = "0.04em";
      while (g.measureText(surname).width > H * 0.13 && ap > 6) {
        ap *= 0.95;
        g.font = `italic 400 ${ap}px ${SERIF}`;
      }
      g.fillText(surname, H * 0.8, 0);
      // The number in a lozenge.
      g.save();
      g.translate(H * 0.892, 0);
      g.rotate(-Math.PI / 2);
      const lw = Math.max(1.2, H * 0.0018);
      g.lineWidth = lw;
      lozenge(g, 0, 0, w * 0.5, w * 0.5 * 1.25);
      g.stroke();
      g.font = `500 ${w * 0.15}px ${SERIF}`;
      if ("letterSpacing" in g) g.letterSpacing = "0em";
      g.textBaseline = "middle";
      g.fillText(String(c.no), 0, w * 0.01);
      g.restore();
    });
  if (s.ink) d.print(s.ink, marks);
  else d.foil(marks);
}

/** The back board's default: the series lozenge and number, pressed in, low on the board. */
function seriesBack(c: Ctx): void {
  const { d, B, H } = c;
  const cx = B.x + B.width * 0.48;
  d.blind((g) => {
    g.lineWidth = H * 0.003;
    lozenge(g, cx, H * 0.86, H * 0.05, H * 0.065);
    g.stroke();
    text(g, String(c.no), cx, H * 0.868, H * 0.02);
  }, 0.6);
}

/** Repeats `f(x, y, i, j)` over a grid `dx` × `dy` covering `r` (rows offset by `shift` of a step). */
function grid(r: CoverRect, dx: number, dy: number, f: (x: number, y: number, i: number, j: number) => void, shift = 0): void {
  for (let j = -1; j * dy < r.height + dy; j++) {
    for (let i = -1; i * dx < r.width + dx; i++) f(r.x + (i + (j % 2 ? shift : 0)) * dx, r.y + j * dy, i, j);
  }
}

// ---------------------------------------------------------------------------------------------
// The books.

const CLOTH: Partial<CoverMaterial> = { grain: "cloth", shininess: 9, reflectiveness: 0.3, foilSpecular: 0.55, foilDetail: 2.2, embossBump: 0.14 };
const BOARD: Partial<CoverMaterial> = {
  grain: "board",
  shininess: 16,
  reflectiveness: 0.25,
  grainBump: 0.04,
  clothWeave: 0.05,
  foilSpecular: 0.6,
  foilDetail: 2.6,
  embossBump: 0.12,
  glossOpacity: 0.07,
  glossSpecular: 0.3,
};

const designs: Record<string, Design> = {
  // Leaded window panes, pressed into the cloth; the title in a cartouche of bare cloth.
  "Jane Eyre": {
    material: { ...CLOTH, foilDetail: 1.8 },
    front: (c) => {
      const { d, F, H } = c;
      const panel = { x: F.x + F.width * 0.16, y: H * 0.15, width: F.width * 0.72, height: H * 0.3 };
      const lattice = (g: G) => {
        // The board less the cartouche.
        g.save();
        g.beginPath();
        g.rect(F.x + F.width * 0.06, H * 0.05, F.width * 0.88, H * 0.9);
        g.rect(panel.x, panel.y, panel.width, panel.height);
        g.clip("evenodd");
        {
          g.lineWidth = H * 0.0022;
          const s = H * 0.055;
          g.beginPath();
          for (let k = -30; k < 30; k++) {
            g.moveTo(F.x + k * s, 0);
            g.lineTo(F.x + k * s + H * 0.8, H * 1.2);
            g.moveTo(F.x + k * s, 0);
            g.lineTo(F.x + k * s - H * 0.8, H * 1.2);
          }
          g.stroke();
        }
        g.restore();
      };
      d.blind(lattice, 0.5);
      // The cartouche: bare cloth, a foil frame.
      d.foil((g) => {
        frame(g, panel.x + H * 0.01, panel.y + H * 0.01, panel.width - H * 0.02, panel.height - H * 0.02, H * 0.0022);
        frame(g, panel.x + H * 0.017, panel.y + H * 0.017, panel.width - H * 0.034, panel.height - H * 0.034, H * 0.001);
      });
      frontType(c, { y: 0.255, size: 0.05, max: 0.56 });
    },
  },
  // Wind over the moor: grasses bent one way, printed darker, the title in copper.
  "Wuthering Heights": {
    material: { ...BOARD, foilDetail: 3 },
    front: (c) => {
      const { d, F, H, ground } = c;
      d.print(mix(ground, "#000", 0.35), (g) =>
        clip(g, F, () => {
          g.lineCap = "round";
          for (let k = 0; k < 520; k++) {
            const r = Math.sin(k * 12.9898) * 43758.5453;
            const u = r - Math.floor(r);
            const v = Math.sin(k * 78.233) * 9631.17;
            const w = v - Math.floor(v);
            const x = F.x + u * F.width * 1.1 - F.width * 0.05;
            const y = H * (0.56 + 0.44 * Math.sqrt(w));
            const len = H * (0.05 + 0.09 * w);
            g.lineWidth = H * (0.0016 + 0.002 * (1 - w));
            g.beginPath();
            g.moveTo(x, y);
            g.quadraticCurveTo(x + len * 0.15, y - len * 0.6, x + len * 0.75, y - len * 0.85);
            g.stroke();
          }
        }),
      );
      // A line of the wind.
      d.foil((g) => {
        g.lineWidth = H * 0.0025;
        g.beginPath();
        g.moveTo(F.x + F.width * 0.14, H * 0.5);
        g.bezierCurveTo(F.x + F.width * 0.4, H * 0.47, F.x + F.width * 0.6, H * 0.53, F.x + F.width * 0.88, H * 0.47);
        g.stroke();
      });
      frontType(c, { y: 0.2 });
    },
  },
  // Stopped clocks, all at twenty to nine, printed; one under a varnished glass.
  "Great Expectations": {
    material: { ...BOARD, glossOpacity: 0.08, glossSpecular: 0.4 },
    spine: { ink: "#2a2a2a" },
    type: { ink: "#2a2a2a", y: 0.2 },
    front: (c) => {
      const { d, F, H, ground } = c;
      const face = (g: G, x: number, y: number, r: number, lw: number) => {
        g.lineWidth = lw;
        g.beginPath();
        g.arc(x, y, r, 0, Math.PI * 2);
        g.stroke();
        for (let k = 0; k < 12; k++) {
          const a = (k / 12) * Math.PI * 2;
          g.beginPath();
          g.moveTo(x + Math.cos(a) * r * 0.82, y + Math.sin(a) * r * 0.82);
          g.lineTo(x + Math.cos(a) * r * (k % 3 ? 0.9 : 0.72), y + Math.sin(a) * r * (k % 3 ? 0.9 : 0.72));
          g.stroke();
        }
        // Twenty to nine.
        const hand = (a: number, len: number, w: number) => {
          g.lineWidth = w;
          g.beginPath();
          g.moveTo(x, y);
          g.lineTo(x + Math.sin(a) * r * len, y - Math.cos(a) * r * len);
          g.stroke();
        };
        hand(((8 + 40 / 60) / 12) * Math.PI * 2, 0.5, lw * 1.8);
        hand((40 / 60) * Math.PI * 2, 0.74, lw * 1.2);
      };
      const ink = mix(ground, "#000", 0.32);
      d.print(ink, (g) =>
        clip(g, { x: F.x + F.width * 0.06, y: H * 0.4, width: F.width * 0.9, height: H * 0.56 }, () => {
          grid(F, H * 0.095, H * 0.095, (x, y) => face(g, x + H * 0.02, y + H * 0.03, H * 0.034, H * 0.0018), 0.5);
        }),
      );
      // The one clock under glass, larger.
      const cx = F.x + F.width * 0.52;
      const cy = H * 0.68;
      d.print(ground, (g) => {
        g.beginPath();
        g.arc(cx, cy, H * 0.11, 0, Math.PI * 2);
        g.fill();
      });
      d.print("#2a2a2a", (g) => face(g, cx, cy, H * 0.085, H * 0.003));
      d.print("#2a2a2a", (g) => {
        g.lineWidth = H * 0.0015;
        g.beginPath();
        g.arc(cx, cy, H * 0.1, 0, Math.PI * 2);
        g.stroke();
      });
      d.gloss((g) => {
        g.beginPath();
        g.arc(cx, cy, H * 0.1, 0, Math.PI * 2);
        g.fill();
      });
      d.raise((g) => {
        g.beginPath();
        g.arc(cx, cy, H * 0.1, 0, Math.PI * 2);
        g.fill();
      }, 0.25);
    },
  },
  // The sea in rows of waves, pressed in; a fluke breaking it in silver.
  "Moby-Dick": {
    material: { ...CLOTH, foilSilver: 0.85, foilDetail: 2.4, foilSpecular: 0.7 },
    front: (c) => {
      const { d, F, H } = c;
      const sea = { x: F.x, y: H * 0.5, width: F.width, height: H * 0.5 };
      const waves = (g: G) =>
        clip(g, sea, () => {
          g.lineWidth = H * 0.0026;
          const r = H * 0.03;
          grid(
            sea,
            r * 2,
            r * 0.9,
            (x, y) => {
              for (const k of [1, 0.7, 0.4]) {
                g.beginPath();
                g.arc(x, y + r, r * k, Math.PI, 0);
                g.stroke();
              }
            },
            0.5,
          );
        });
      d.blind(waves, 0.55);
      d.print(mix(c.ground, "#fff", 0.06), waves);
      // The fluke, rising out of the waves.
      d.foil((g) => {
        const x = F.x + F.width * 0.52;
        const y = H * 0.5;
        const s = H * 0.1;
        g.beginPath();
        g.moveTo(x - s * 0.09, y + s * 0.62);
        g.quadraticCurveTo(x - s * 0.06, y + s * 0.2, x - s * 0.12, y + s * 0.05);
        g.quadraticCurveTo(x - s * 0.55, y - s * 0.02, x - s * 1.0, y - s * 0.42);
        g.quadraticCurveTo(x - s * 0.5, y - s * 0.38, x - s * 0.02, y - s * 0.12);
        g.lineTo(x, y - s * 0.06);
        g.lineTo(x + s * 0.02, y - s * 0.12);
        g.quadraticCurveTo(x + s * 0.5, y - s * 0.38, x + s * 1.0, y - s * 0.42);
        g.quadraticCurveTo(x + s * 0.55, y - s * 0.02, x + s * 0.12, y + s * 0.05);
        g.quadraticCurveTo(x + s * 0.06, y + s * 0.2, x + s * 0.09, y + s * 0.62);
        g.closePath();
        g.fill();
      });
      frontType(c, { y: 0.2 });
    },
  },
  // A Regency sprig repeated in gold over the cloth.
  "Pride and Prejudice": {
    material: { ...CLOTH, foilDetail: 2 },
    front: (c) => {
      const { d, F, H } = c;
      const panel = { x: F.x + F.width * 0.14, y: H * 0.14, width: F.width * 0.76, height: H * 0.32 };
      const sprig = (g: G, x: number, y: number, s: number) => {
        for (let k = 0; k < 5; k++) {
          const a = (k * Math.PI * 2) / 5 - Math.PI / 2;
          g.beginPath();
          g.arc(x + Math.cos(a) * s * 0.42, y + Math.sin(a) * s * 0.42, s * 0.3, 0, Math.PI * 2);
          g.fill();
        }
        g.beginPath();
        g.arc(x, y, s * 0.16, 0, Math.PI * 2);
        g.fill();
      };
      d.foil((g) =>
        clip(g, { x: F.x + F.width * 0.05, y: H * 0.04, width: F.width * 0.92, height: H * 0.92 }, () => {
          grid(
            F,
            H * 0.09,
            H * 0.08,
            (x, y) => {
              if (x > panel.x - H * 0.03 && x < panel.x + panel.width + H * 0.03 && y > panel.y - H * 0.03 && y < panel.y + panel.height + H * 0.03) return;
              sprig(g, x + H * 0.02, y + H * 0.02, H * 0.017);
            },
            0.5,
          );
        }),
      );
      d.foil((g) => {
        g.lineWidth = H * 0.002;
        g.beginPath();
        g.ellipse(panel.x + panel.width / 2, panel.y + panel.height / 2, panel.width / 2, panel.height / 2, 0, 0, Math.PI * 2);
        g.stroke();
      });
      frontType(c, { y: 0.255, size: 0.046, max: 0.56 });
    },
  },
  // Gold coins scattered over the case, printed in black ink; the title in black foil.
  "The Count of Monte Cristo": {
    material: { ...BOARD, foilDetail: 3, foilSpecular: 0.9 },
    spine: { label: "#171614", span: [0, 1] },
    front: (c) => {
      const { d, F, H } = c;
      const ink = "#171614";
      d.print(ink, (g) => g.fillRect(F.x, H * 0.12, F.width, H * 0.34));
      d.gloss((g) => g.fillRect(F.x, H * 0.12, F.width, H * 0.34));
      d.print(ink, (g) =>
        clip(g, { x: F.x, y: H * 0.5, width: F.width, height: H * 0.5 }, () => {
          grid(
            F,
            H * 0.06,
            H * 0.052,
            (x, y, i, j) => {
              const r = H * 0.019;
              g.lineWidth = H * 0.0018;
              g.beginPath();
              g.arc(x + H * 0.03, y + H * 0.02, r, 0, Math.PI * 2);
              g.stroke();
              g.beginPath();
              g.arc(x + H * 0.03, y + H * 0.02, r * 0.72, 0, Math.PI * 2);
              g.stroke();
              if ((i + j) % 3 === 0) {
                g.beginPath();
                g.arc(x + H * 0.03, y + H * 0.02, r * 0.3, 0, Math.PI * 2);
                g.fill();
              }
            },
            0.5,
          );
        }),
      );
      frontType(c, { y: 0.215, size: 0.044, max: 0.7 });
    },
  },
  // Threads of a web crossing the board, in fine gold lines.
  Middlemarch: {
    material: { ...CLOTH, foilDetail: 1.6 },
    front: (c) => {
      const { d, F, H } = c;
      // A web: threads out from the middle and a spiral across them.
      const cx = F.x + F.width * 0.52;
      const cy = H * 0.69;
      const R = H * 0.2;
      const spokes = 16;
      d.foil((g) => {
        g.lineWidth = H * 0.0014;
        g.beginPath();
        for (let k = 0; k < spokes; k++) {
          const a = (k / spokes) * Math.PI * 2;
          g.moveTo(cx, cy);
          g.lineTo(cx + Math.cos(a) * R * 1.12, cy + Math.sin(a) * R * 1.12);
        }
        for (let t = 0; t <= spokes * 9; t++) {
          const a = (t / spokes) * Math.PI * 2;
          const r = R * (0.08 + (0.92 * t) / (spokes * 9));
          const sag = 1 - 0.06 * Math.cos(((t % 1) + 0.5) * Math.PI);
          const x = cx + Math.cos(a) * r * sag;
          const y = cy + Math.sin(a) * r * sag;
          if (t) g.lineTo(x, y);
          else g.moveTo(x, y);
        }
        g.stroke();
      });
      frontType(c, { y: 0.24 });
    },
  },
  // Sutured: rows of stitches across a printed paper board, the title in dark foil.
  Frankenstein: {
    material: { ...BOARD, foilDetail: 2.4, foilSpecular: 0.8 },
    front: (c) => {
      const { d, F, H, ground } = c;
      const ink = mix(ground, "#3a2a1a", 0.55);
      d.print(ink, (g) => {
        g.lineWidth = H * 0.003;
        g.lineCap = "round";
        for (const [y, tilt] of [
          [0.5, -0.05],
          [0.66, 0.08],
          [0.82, -0.02],
        ] as const) {
          const y0 = H * y;
          g.beginPath();
          g.moveTo(F.x + F.width * 0.04, y0);
          g.lineTo(F.x + F.width * 0.98, y0 + F.width * tilt);
          g.stroke();
          for (let k = 0; k < 15; k++) {
            const x = F.x + F.width * (0.08 + k * 0.062);
            const yy = y0 + (x - F.x) * tilt * (F.width / F.width) * 0.98;
            g.beginPath();
            g.moveTo(x - H * 0.006, yy - H * 0.016);
            g.lineTo(x + H * 0.006, yy + H * 0.016);
            g.stroke();
          }
        }
      });
      d.blind((g) => {
        for (const y of [0.5, 0.66, 0.82]) g.fillRect(F.x, H * y - H * 0.003, F.width, H * 0.006);
      }, 0.3);
      frontType(c, { y: 0.21, size: 0.05 });
    },
  },
  // Rails running into the distance across the lower board, in silver; snow above.
  "Anna Karenina": {
    material: { ...CLOTH, foilSilver: 0.9, foilDetail: 2.2, foilSpecular: 0.7 },
    front: (c) => {
      const { d, F, H } = c;
      const vx = F.x + F.width * 0.55;
      const vy = H * 0.56;
      d.foil((g) => {
        g.lineWidth = H * 0.0022;
        clip(g, { x: F.x + F.width * 0.06, y: vy, width: F.width * 0.9, height: H * 0.39 }, () => {
          g.beginPath();
          for (const s of [-1, 1]) {
            g.moveTo(vx + s * F.width * 0.01, vy);
            g.lineTo(vx + s * F.width * 0.5, H * 1.0);
          }
          g.stroke();
          for (let k = 1; k < 14; k++) {
            const t = Math.pow(k / 13, 1.8);
            const y = vy + (H - vy) * t;
            const half = F.width * (0.01 + 0.49 * t) * 1.15;
            g.fillRect(vx - half, y, half * 2, H * (0.001 + 0.004 * t));
          }
        });
      });
      d.blind((g) => {
        for (let k = 0; k < 60; k++) {
          const a = Math.sin(k * 33.1) * 1000;
          const b = Math.sin(k * 17.7) * 1000;
          g.beginPath();
          g.arc(F.x + F.width * (0.08 + 0.84 * (a - Math.floor(a))), H * (0.05 + 0.08 * (b - Math.floor(b)) + (k % 2) * 0.43), H * 0.003, 0, Math.PI * 2);
          g.fill();
        }
      }, 0.6);
      frontType(c, { y: 0.24 });
    },
  },
  // A chart: a compass rose and a dotted course to a cross, on printed paper.
  "Treasure Island": {
    material: { ...BOARD, foilDetail: 3, foilSpecular: 0.7 },
    front: (c) => {
      const { d, F, H, ground } = c;
      const ink = mix(ground, "#1a0c08", 0.6);
      // The island's coast and the course to the treasure.
      d.print(ink, (g) => {
        g.lineWidth = H * 0.0018;
        g.beginPath();
        const cx = F.x + F.width * 0.5;
        const cy = H * 0.7;
        for (let k = 0; k <= 64; k++) {
          const a = (k / 64) * Math.PI * 2;
          const r = H * (0.17 + 0.03 * Math.sin(a * 3) + 0.02 * Math.sin(a * 7 + 1));
          const x = cx + Math.cos(a) * r * 1.1;
          const y = cy + Math.sin(a) * r * 0.75;
          if (k) g.lineTo(x, y);
          else g.moveTo(x, y);
        }
        g.stroke();
        g.setLineDash([H * 0.008, H * 0.008]);
        g.beginPath();
        g.moveTo(cx - H * 0.15, cy + H * 0.08);
        g.bezierCurveTo(cx - H * 0.05, cy - H * 0.06, cx + H * 0.02, cy + H * 0.1, cx + H * 0.08, cy - H * 0.02);
        g.stroke();
      });
      d.foil((g) => {
        const x = F.x + F.width * 0.5 + H * 0.08;
        const y = H * 0.68;
        const s = H * 0.014;
        g.lineWidth = H * 0.004;
        g.beginPath();
        g.moveTo(x - s, y - s);
        g.lineTo(x + s, y + s);
        g.moveTo(x + s, y - s);
        g.lineTo(x - s, y + s);
        g.stroke();
        // The rose.
        const rx = F.x + F.width * 0.8;
        const ry = H * 0.88;
        const R = H * 0.045;
        for (let k = 0; k < 8; k++) {
          const a = (k * Math.PI) / 4;
          const r = k % 2 ? R * 0.55 : R;
          g.beginPath();
          g.moveTo(rx + Math.cos(a) * r, ry + Math.sin(a) * r);
          g.lineTo(rx + Math.cos(a + Math.PI / 2) * r * 0.14, ry + Math.sin(a + Math.PI / 2) * r * 0.14);
          g.lineTo(rx + Math.cos(a - Math.PI / 2) * r * 0.14, ry + Math.sin(a - Math.PI / 2) * r * 0.14);
          g.closePath();
          g.fill();
        }
        g.lineWidth = H * 0.0015;
        g.beginPath();
        g.arc(rx, ry, R * 0.75, 0, Math.PI * 2);
        g.stroke();
      });
      frontType(c, { y: 0.2 });
    },
  },
  // Card suits in rows, pressed in; the title in holographic foil within a frame of hearts.
  "Alice’s Adventures in Wonderland": {
    material: { ...CLOTH, foilSilver: 0.2, foilDetail: 3.2, foilSpecular: 0.9, foilOffset: 0.6 },
    holo: true,
    front: (c) => {
      const { d, F, H } = c;
      const suit = (g: G, k: number, x: number, y: number, s: number) => {
        g.beginPath();
        if (k === 0) {
          // Heart.
          g.moveTo(x, y + s * 0.5);
          g.bezierCurveTo(x - s * 0.9, y - s * 0.1, x - s * 0.4, y - s * 0.7, x, y - s * 0.25);
          g.bezierCurveTo(x + s * 0.4, y - s * 0.7, x + s * 0.9, y - s * 0.1, x, y + s * 0.5);
        } else if (k === 1) {
          lozenge(g, x, y, s * 0.8, s * 1.1);
        } else if (k === 2) {
          // Spade.
          g.moveTo(x, y - s * 0.55);
          g.bezierCurveTo(x + s * 0.9, y + s * 0.05, x + s * 0.4, y + s * 0.6, x, y + s * 0.2);
          g.bezierCurveTo(x - s * 0.4, y + s * 0.6, x - s * 0.9, y + s * 0.05, x, y - s * 0.55);
          g.moveTo(x, y + s * 0.1);
          g.lineTo(x + s * 0.18, y + s * 0.55);
          g.lineTo(x - s * 0.18, y + s * 0.55);
        } else {
          // Club.
          for (const [u, v] of [
            [0, -0.28],
            [-0.28, 0.08],
            [0.28, 0.08],
          ])
            g.arc(x + u * s, y + v * s, s * 0.24, 0, Math.PI * 2);
          g.moveTo(x, y);
          g.lineTo(x + s * 0.16, y + s * 0.55);
          g.lineTo(x - s * 0.16, y + s * 0.55);
        }
        g.fill();
      };
      d.blind(
        (g) =>
          clip(g, { x: F.x + F.width * 0.05, y: H * 0.5, width: F.width * 0.92, height: H * 0.46 }, () =>
            grid(F, H * 0.07, H * 0.07, (x, y, i, j) => suit(g, (((i + j * 2) % 4) + 4) % 4, x + H * 0.035, y + H * 0.035, H * 0.026), 0.5),
          ),
        0.5,
      );
      // A frame for the title: thin rules, a heart at each corner.
      const px = F.x + F.width * 0.13;
      const pw = F.width * 0.78;
      const [top, bottom] = [H * 0.1, H * 0.47];
      d.foil((g) => {
        frame(g, px, top, pw, bottom - top, H * 0.0024);
        for (const [x, y] of [
          [px, top],
          [px + pw, top],
          [px, bottom],
          [px + pw, bottom],
        ])
          suit(g, 0, x, y, H * 0.026);
      });
      frontType(c, { y: 0.19, size: 0.043, max: 0.62, rows: 4, author: 0.075 });
    },
  },
  // Rings on still water, printed and varnished; a leaf in gold.
  Walden: {
    material: { ...BOARD, glossOpacity: 0.08, glossSpecular: 0.2 },
    spine: { ink: "#f1dfb0" },
    type: { ink: "#f1dfb0", y: 0.2 },
    front: (c) => {
      const { d, F, H, ground } = c;
      const cx = F.x + F.width * 0.5;
      const cy = H * 0.7;
      const pond = (g: G) => {
        g.beginPath();
        g.ellipse(cx, cy, F.width * 0.38, H * 0.17, 0, 0, Math.PI * 2);
        g.fill();
      };
      d.print(mix(ground, "#1f2a22", 0.55), pond);
      d.gloss(pond);
      d.print(mix(ground, "#f1dfb0", 0.35), (g) => {
        g.lineWidth = H * 0.0018;
        for (let k = 1; k <= 6; k++) {
          g.globalAlpha = 1 - k * 0.12;
          g.beginPath();
          g.ellipse(cx + F.width * 0.06, cy - H * 0.02, F.width * 0.045 * k, H * 0.02 * k, 0, 0, Math.PI * 2);
          g.stroke();
        }
      });
      d.foil((g) => {
        const x = cx + F.width * 0.06;
        const y = cy - H * 0.02;
        const s = H * 0.03;
        g.beginPath();
        g.moveTo(x - s, y + s * 0.2);
        g.quadraticCurveTo(x - s * 0.2, y - s * 0.9, x + s, y - s * 0.2);
        g.quadraticCurveTo(x + s * 0.1, y + s * 0.7, x - s, y + s * 0.2);
        g.fill();
      });
    },
  },
  // A meander border round the board, under a night of glitter.
  "The Odyssey": {
    material: { ...CLOTH, foilDetail: 2.2, glitter: 0.35 },
    front: (c) => {
      const { d, F, H } = c;
      const key = (g: G, x0: number, y: number, w: number, s: number) => {
        g.lineWidth = s * 0.16;
        g.beginPath();
        for (let x = x0; x + s <= x0 + w + 1; x += s) {
          g.moveTo(x, y + s * 0.5);
          g.lineTo(x, y);
          g.lineTo(x + s * 0.75, y);
          g.lineTo(x + s * 0.75, y + s * 0.5);
          g.lineTo(x + s * 0.35, y + s * 0.5);
          g.lineTo(x + s * 0.35, y + s * 0.25);
          g.moveTo(x, y + s * 0.5);
          g.lineTo(x, y + s * 0.75);
          g.lineTo(x + s, y + s * 0.75);
        }
        g.stroke();
      };
      d.foil((g) => {
        const s = H * 0.03;
        const w = Math.floor((F.width * 0.78) / s) * s;
        const x0 = F.x + (F.width - w) / 2 + F.width * 0.02;
        key(g, x0, H * 0.075, w, s);
        key(g, x0, H * 0.895, w, s);
        g.lineWidth = H * 0.0015;
        g.strokeRect(x0 - s * 0.3, H * 0.06, w + s * 0.6, H * 0.88);
      });
      // A ship's prow and oars, small, in the middle.
      d.foil((g) => {
        const x = F.x + F.width * 0.52;
        const y = H * 0.62;
        const s = H * 0.06;
        g.beginPath();
        g.moveTo(x - s * 1.2, y);
        g.quadraticCurveTo(x, y + s * 0.45, x + s * 1.2, y - s * 0.05);
        g.lineTo(x + s * 1.35, y - s * 0.35);
        g.lineTo(x + s * 1.1, y - s * 0.1);
        g.quadraticCurveTo(x, y + s * 0.25, x - s * 1.1, y - s * 0.1);
        g.closePath();
        g.fill();
        g.lineWidth = H * 0.0018;
        g.beginPath();
        for (let k = 0; k < 7; k++) {
          const ox = x - s * 0.8 + k * s * 0.26;
          g.moveTo(ox, y + s * 0.1);
          g.lineTo(ox - s * 0.25, y + s * 0.55);
        }
        g.moveTo(x, y - s * 0.05);
        g.lineTo(x, y - s * 1.3);
        g.stroke();
        g.beginPath();
        g.moveTo(x - s * 0.55, y - s * 1.15);
        g.quadraticCurveTo(x, y - s * 0.95, x + s * 0.55, y - s * 1.15);
        g.lineTo(x + s * 0.5, y - s * 0.35);
        g.quadraticCurveTo(x, y - s * 0.2, x - s * 0.5, y - s * 0.35);
        g.closePath();
        g.fill();
      });
      frontType(c, { y: 0.24 });
    },
  },
  // A gothic window, printed black and varnished, on pale board; the title in red foil.
  Dracula: {
    material: { ...BOARD, foilDetail: 2.8, foilSpecular: 0.9, reflectiveness: 0.18, glossOpacity: 0.09, glossSpecular: 0.05 },
    spine: { label: "#141212", gloss: true },
    front: (c) => {
      const { d, F, H } = c;
      const cx = F.x + F.width * 0.52;
      const top = H * 0.42;
      const w = F.width * 0.52;
      const arch = (g: G, x: number, y: number, ww: number, h: number) => {
        g.beginPath();
        g.moveTo(x - ww / 2, y + h);
        g.lineTo(x - ww / 2, y + ww * 0.5);
        g.quadraticCurveTo(x - ww / 2, y, x, y - ww * 0.12);
        g.quadraticCurveTo(x + ww / 2, y, x + ww / 2, y + ww * 0.5);
        g.lineTo(x + ww / 2, y + h);
        g.closePath();
      };
      d.print("#141212", (g) => {
        arch(g, cx, top, w, H * 0.5);
        g.fill();
      });
      d.gloss((g) => {
        arch(g, cx, top, w, H * 0.5);
        g.fill();
      });
      // Tracery: mullions and two small arches, in the board's colour.
      d.print(c.ground, (g) => {
        g.lineWidth = H * 0.004;
        g.beginPath();
        g.moveTo(cx, top + w * 0.08);
        g.lineTo(cx, top + H * 0.5);
        g.moveTo(cx - w / 2, top + H * 0.3);
        g.lineTo(cx + w / 2, top + H * 0.3);
        g.stroke();
        for (const s of [-1, 1]) {
          arch(g, cx + (s * w) / 4, top + w * 0.25, w * 0.32, H * 0.2);
          g.stroke();
        }
        g.beginPath();
        g.arc(cx, top + w * 0.2, w * 0.08, 0, Math.PI * 2);
        g.stroke();
      });
      frontType(c, { y: 0.19, size: 0.058 });
    },
  },
  // Four rosettes for four sisters, in gold, with a laurel rule.
  "Little Women": {
    material: { ...CLOTH, foilDetail: 2 },
    front: (c) => {
      const { d, F, H } = c;
      const rosette = (g: G, x: number, y: number, r: number) => {
        for (let k = 0; k < 8; k++) {
          const a = (k * Math.PI) / 4;
          g.beginPath();
          g.ellipse(x + Math.cos(a) * r * 0.55, y + Math.sin(a) * r * 0.55, r * 0.42, r * 0.2, a, 0, Math.PI * 2);
          g.fill();
        }
        g.lineWidth = r * 0.08;
        g.beginPath();
        g.arc(x, y, r * 1.1, 0, Math.PI * 2);
        g.stroke();
      };
      d.foil((g) => {
        const cx = F.x + F.width * 0.52;
        for (const [u, v] of [
          [-1, -1],
          [1, -1],
          [-1, 1],
          [1, 1],
        ])
          rosette(g, cx + u * F.width * 0.15, H * 0.68 + v * H * 0.1, H * 0.05);
      });
      d.blind((g) => {
        g.lineWidth = H * 0.003;
        g.strokeRect(F.x + F.width * 0.1, H * 0.05, F.width * 0.84, H * 0.9);
      }, 0.5);
      frontType(c, { y: 0.22 });
    },
  },
  // Fog: bands of wavering lines pressed across the cloth, the title in a gold box.
  "Bleak House": {
    material: { ...CLOTH, foilDetail: 1.6 },
    front: (c) => {
      const { d, F, H } = c;
      const fog = (g: G) => {
        g.lineWidth = H * 0.0028;
        for (let k = 0; k < 26; k++) {
          const y0 = H * (0.48 + k * 0.019);
          g.beginPath();
          for (let x = 0; x <= F.width; x += H * 0.01) {
            const y = y0 + Math.sin(x / (H * 0.05) + k * 1.7) * H * 0.006 + Math.sin(x / (H * 0.13) + k) * H * 0.008;
            if (x) g.lineTo(F.x + x, y);
            else g.moveTo(F.x + x, y);
          }
          g.stroke();
        }
      };
      d.blind(fog, 0.5);
      d.print(mix(c.ground, "#fff", 0.07), fog);
      d.foil((g) => {
        frame(g, F.x + F.width * 0.14, H * 0.13, F.width * 0.76, H * 0.27, H * 0.003);
      });
      frontType(c, { y: 0.225, size: 0.05, max: 0.62 });
    },
  },
  // Gears behind a varnished dial; the title in holographic foil.
  "The Time Machine": {
    material: { ...BOARD, foilSilver: 0.2, foilDetail: 3.4, foilSpecular: 1, glossOpacity: 0.08, glossSpecular: 0.1 },
    holo: true,
    front: (c) => {
      const { d, F, H } = c;
      const gear = (g: G, x: number, y: number, r: number, teeth: number) => {
        g.beginPath();
        for (let k = 0; k <= teeth * 4; k++) {
          const a = (k / (teeth * 4)) * Math.PI * 2;
          const rr = k % 4 < 2 ? r : r * 0.86;
          if (k) g.lineTo(x + Math.cos(a) * rr, y + Math.sin(a) * rr);
          else g.moveTo(x + Math.cos(a) * rr, y + Math.sin(a) * rr);
        }
        g.closePath();
        g.moveTo(x + r * 0.3, y);
        g.arc(x, y, r * 0.3, 0, Math.PI * 2, true);
        g.fill("evenodd");
      };
      const ink = "#1d1c1a";
      d.print(ink, (g) => {
        gear(g, F.x + F.width * 0.3, H * 0.66, H * 0.12, 18);
        gear(g, F.x + F.width * 0.72, H * 0.58, H * 0.08, 12);
        gear(g, F.x + F.width * 0.66, H * 0.82, H * 0.1, 15);
      });
      d.gloss((g) => {
        gear(g, F.x + F.width * 0.3, H * 0.66, H * 0.12, 18);
        gear(g, F.x + F.width * 0.72, H * 0.58, H * 0.08, 12);
        gear(g, F.x + F.width * 0.66, H * 0.82, H * 0.1, 15);
      });
      d.foil((g) => {
        g.lineWidth = H * 0.002;
        for (const r of [0.04, 0.025]) {
          g.beginPath();
          g.arc(F.x + F.width * 0.3, H * 0.66, H * r, 0, Math.PI * 2);
          g.stroke();
        }
      });
      frontType(c, { y: 0.21 });
    },
  },
  // Windmills on the plain, printed in cream on terracotta board.
  "Don Quixote": {
    material: { ...BOARD, foilDetail: 2.4 },
    front: (c) => {
      const { d, F, H } = c;
      const mill = (g: G, x: number, y: number, s: number, turn: number) => {
        g.beginPath();
        g.moveTo(x - s * 0.22, y + s);
        g.lineTo(x - s * 0.13, y);
        g.lineTo(x + s * 0.13, y);
        g.lineTo(x + s * 0.22, y + s);
        g.closePath();
        g.fill();
        g.beginPath();
        g.moveTo(x - s * 0.16, y);
        g.lineTo(x, y - s * 0.22);
        g.lineTo(x + s * 0.16, y);
        g.fill();
        g.lineWidth = s * 0.04;
        for (let k = 0; k < 4; k++) {
          const a = turn + (k * Math.PI) / 2;
          const cx = x;
          const cy = y - s * 0.05;
          g.save();
          g.translate(cx, cy);
          g.rotate(a);
          g.strokeRect(s * 0.06, -s * 0.07, s * 0.7, s * 0.14);
          g.beginPath();
          g.moveTo(0, 0);
          g.lineTo(s * 0.76, 0);
          g.stroke();
          g.restore();
        }
      };
      const ink = "#f4e4c0";
      d.print(ink, (g) => {
        mill(g, F.x + F.width * 0.28, H * 0.66, H * 0.13, 0.3);
        mill(g, F.x + F.width * 0.66, H * 0.71, H * 0.09, 0.9);
        mill(g, F.x + F.width * 0.86, H * 0.74, H * 0.05, 0.1);
        g.fillRect(F.x, H * 0.8, F.width, H * 0.004);
        g.fillRect(F.x, H * 0.84, F.width, H * 0.002);
      });
      frontType(c, { y: 0.21 });
    },
  },
  // A Regency trellis printed in cream, the title in a gold oval.
  Emma: {
    material: { ...BOARD, foilDetail: 2 },
    front: (c) => {
      const { d, F, H, ground } = c;
      d.print(mix(ground, "#efe0b0", 0.3), (g) =>
        clip(g, F, () => {
          g.lineWidth = H * 0.0018;
          grid(F, H * 0.06, H * 0.08, (x, y) => {
            g.beginPath();
            g.ellipse(x, y, H * 0.03, H * 0.04, 0, 0, Math.PI * 2);
            g.stroke();
            g.beginPath();
            g.arc(x + H * 0.03, y + H * 0.04, H * 0.004, 0, Math.PI * 2);
            g.fill();
          });
        }),
      );
      const ox = F.x + F.width * 0.52;
      const oy = H * 0.3;
      d.print(ground, (g) => {
        g.beginPath();
        g.ellipse(ox, oy, F.width * 0.34, H * 0.16, 0, 0, Math.PI * 2);
        g.fill();
      });
      d.foil((g) => {
        g.lineWidth = H * 0.0025;
        g.beginPath();
        g.ellipse(ox, oy, F.width * 0.32, H * 0.145, 0, 0, Math.PI * 2);
        g.stroke();
      });
      frontType(c, { y: 0.29, size: 0.06, max: 0.5, author: 0.07 });
    },
  },
  // One letter A, large, in scarlet foil, embroidered round with gold.
  "The Scarlet Letter": {
    material: { ...CLOTH, foilDetail: 2.4, foilSpecular: 0.7 },
    front: (c) => {
      const { d, F, H } = c;
      const cx = F.x + F.width * 0.52;
      d.foil((g) => text(g, "A", cx, H * 0.72, H * 0.3, { style: "italic 600" }));
      d.foil((g) => {
        g.lineWidth = H * 0.0018;
        for (let k = 0; k < 40; k++) {
          const a = (k / 40) * Math.PI * 2;
          const r = H * 0.19;
          g.beginPath();
          g.arc(cx + Math.cos(a) * r * 0.8, H * 0.62 + Math.sin(a) * r, H * 0.006, 0, Math.PI * 2);
          g.fill();
        }
      });
      frontType(c, { y: 0.16, size: 0.042 });
    },
  },
  // Anchors in rows, printed dark; the title in silver.
  Persuasion: {
    material: { ...BOARD, foilSilver: 0.85, foilDetail: 2.2, foilSpecular: 0.8 },
    spine: { label: "#22303a" },
    front: (c) => {
      const { d, F, H } = c;
      const anchor = (g: G, x: number, y: number, s: number) => {
        g.lineWidth = s * 0.09;
        g.lineCap = "round";
        g.beginPath();
        g.arc(x, y - s * 0.5, s * 0.12, 0, Math.PI * 2);
        g.moveTo(x, y - s * 0.38);
        g.lineTo(x, y + s * 0.5);
        g.moveTo(x - s * 0.25, y - s * 0.22);
        g.lineTo(x + s * 0.25, y - s * 0.22);
        g.moveTo(x - s * 0.42, y + s * 0.18);
        g.quadraticCurveTo(x - s * 0.35, y + s * 0.52, x, y + s * 0.52);
        g.quadraticCurveTo(x + s * 0.35, y + s * 0.52, x + s * 0.42, y + s * 0.18);
        g.stroke();
      };
      d.print("#22303a", (g) => g.fillRect(F.x, H * 0.12, F.width, H * 0.33));
      d.print(mix(c.ground, "#22303a", 0.45), (g) =>
        clip(g, { x: F.x, y: H * 0.5, width: F.width, height: H * 0.5 }, () =>
          grid(F, H * 0.08, H * 0.09, (x, y) => anchor(g, x + H * 0.04, y + H * 0.04, H * 0.04), 0.5),
        ),
      );
      frontType(c, { y: 0.22, max: 0.7 });
    },
  },
};

/** A plain series cover: a blind panel and the title in foil. */
const plain: Design = {
  material: CLOTH,
  front: (c) => {
    c.d.blind((g) => {
      g.lineWidth = c.H * 0.003;
      g.strokeRect(c.F.x + c.F.width * 0.1, c.H * 0.05, c.F.width * 0.84, c.H * 0.9);
    }, 0.5);
    frontType(c);
  },
};

/** How a cover is made beyond its design: a material, a swatch and varnish over the whole case (none given: the design's own). */
export interface CoverLook {
  material?: Partial<CoverMaterial> | null;
  swatch?: "auto" | "metal" | "rainbow";
  varnish?: boolean;
}

/** The foil swatch: a rainbow for holographic foil, else a metal of the foil's colour. */
function swatch(g: G, L: CoverLayout, holo: boolean): void {
  if (holo) rainbow(g, L.swatch);
  else metalSwatch(g, L.swatch, L.accent);
}

/**
 * Runs a board's drawing in the board's own proportions: as it is for the reference's page, else with
 * the context squeezed or stretched into the board's region (`onBoard`) and the board's rectangle
 * (`F` or `B`) at its own width from 0.
 */
function onBoards(g: G, c: Ctx, front: (c: Ctx) => void, back: (c: Ctx) => void): void {
  const L = c.L;
  if (Math.abs(L.boardAspect - L.front.width / L.height) < 1e-9) {
    front(c);
    back(c);
    return;
  }
  const at = (width: number): CoverRect => ({ x: 0, y: 0, width, height: L.height });
  onBoard(g, L, "front", (w) => front({ ...c, F: at(w) }));
  onBoard(g, L, "back", (w) => back({ ...c, B: at(w) }));
}

/**
 * A jacket's flaps (when the layout has them): the front's with the title and a blurb set as lines,
 * the back's with the author and the series' lozenge, printed in a colour that reads on the ground.
 */
function flaps(c: Ctx): void {
  const { d, L, H } = c;
  if (!L.frontFlap || !L.backFlap) return;
  const ink = mix(c.ground, luma(c.ground) > 0.5 ? "#1a1a1a" : "#f4ecd8", 0.85);
  const block = (g: G, r: CoverRect, top: number, lines: number) => {
    for (let k = 0; k < lines; k++) g.fillRect(r.x + r.width * 0.14, H * (top + k * 0.028), r.width * (k % 5 === 4 ? 0.45 : 0.72), H * 0.008);
  };
  d.print(ink, (g) => {
    const f = L.frontFlap as CoverRect;
    text(g, c.title, f.x + f.width / 2, H * 0.1, H * 0.022, { style: "600", track: 0.1, max: f.width * 0.8 });
    block(g, f, 0.16, 18);
    const b = L.backFlap as CoverRect;
    text(g, c.author, b.x + b.width / 2, H * 0.1, H * 0.022, { style: "italic 400", max: b.width * 0.8 });
    block(g, b, 0.16, 10);
  });
  d.blind((g) => {
    const b = L.backFlap as CoverRect;
    g.lineWidth = H * 0.003;
    lozenge(g, b.x + b.width / 2, H * 0.86, H * 0.04, H * 0.05);
    g.stroke();
  }, 0.4);
}

/** Book Studio's cover for a classic (by its title), number `no` in the series. */
export function coverFor(title: string, author: string, no: number, look: CoverLook = {}): Cover {
  const design = designs[title] ?? plain;
  const holo = look.swatch && look.swatch !== "auto" ? look.swatch === "rainbow" : design.holo === true;
  return {
    material: look.material ?? design.material,
    draw(g, pass, L) {
      const metal = L.accent;
      const c: Ctx = { d: new Pen(g, pass, L, metal), L, F: L.front, B: L.back, S: L.spine, H: L.height, title, author, ground: L.cover, metal, no };
      if (pass === "art") swatch(g, L, holo);
      // A design that only names its title block (`type`) has it set after its own front.
      const front = (c: Ctx) => {
        design.front(c);
        if (design.type) frontType(c, design.type);
      };
      onBoards(g, c, front, design.back ?? seriesBack);
      spine(c, design.spine);
      flaps(c);
      if (look.varnish && pass === "gloss") {
        g.fillStyle = "#fff";
        g.fillRect(0, 0, L.width, L.height);
      }
    },
  };
}

/** The series' lettering alone, in foil: the front's title block and the spine (for a cover of the book's own picture). */
export function letterSeries(g: G, pass: CoverPass, L: CoverLayout, title: string, author: string, no: number, holo: boolean): void {
  const c: Ctx = { d: new Pen(g, pass, L, L.accent), L, F: L.front, B: L.back, S: L.spine, H: L.height, title, author, ground: L.cover, metal: L.accent, no };
  if (pass === "art") swatch(g, L, holo);
  onBoards(g, c, frontType, () => {});
  spine(c);
}
