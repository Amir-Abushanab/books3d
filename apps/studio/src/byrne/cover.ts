/**
 * Byrne's Euclid's case, drawn on the canvas as a binding of its day: a quarto in fine-ribbed cloth,
 * each board with a frame pressed blind (double rules, a fleuron in each corner, an arabesque
 * centre-piece), the front's centre gilt: the figure of Proposition XLVII in fine gold rules inside a
 * ruled lozenge. The spine is banded in gold, lettered across in a gilt panel «BYRNE’S EUCLID».
 */

import { metalSwatch, onBoard, onSpine, type Cover, type CoverLayout, type CoverMaterial, type CoverPass } from "@books3d/core";
import type { FamousLook } from "../famous.ts";
import { CASLON } from "./pages.ts";

type G = CanvasRenderingContext2D;

export const TITLE = "The First Six Books of the Elements of Euclid";

/** Fine-ribbed book cloth, the gold bright. */
const MATERIAL: Partial<CoverMaterial> = {
  grain: "cloth",
  shininess: 9,
  reflectiveness: 0.28,
  clothWeave: 0.32,
  clothFibre: 0.08,
  clothSheen: 0.3,
  foilSpecular: 0.85,
  foilDetail: 2.4,
  embossBump: 0.2,
};

/** One pass's marks: gold and blind. */
class Tool {
  constructor(
    readonly g: G,
    readonly pass: CoverPass,
    readonly gold: string,
  ) {}

  private run(style: string, f: (g: G) => void): void {
    this.g.save();
    this.g.fillStyle = style;
    this.g.strokeStyle = style;
    f(this.g);
    this.g.restore();
  }

  gilt(f: (g: G) => void): void {
    if (this.pass === "foil") this.run("#fff", f);
    else if (this.pass === "art") this.run(this.gold, f);
    else if (this.pass === "emboss") this.run("#6a6a6a", f);
  }

  blind(f: (g: G) => void, depth = 0.5): void {
    const v = Math.round(128 * (1 - depth));
    if (this.pass === "emboss") this.run(`rgb(${v},${v},${v})`, f);
    else if (this.pass === "art") this.run(`rgba(0,0,0,${(0.24 * depth).toFixed(3)})`, f);
  }
}

/** A corner fleuron at x, y pointing into the board along (dx, dy). */
function fleuron(g: G, x: number, y: number, dx: number, dy: number, s: number): void {
  g.beginPath();
  g.moveTo(x, y);
  g.quadraticCurveTo(x + dx * s * 1.6, y + dy * s * 0.2, x + dx * s * 1.1, y + dy * s * 1.1);
  g.quadraticCurveTo(x + dx * s * 0.2, y + dy * s * 1.6, x, y);
  g.fill();
  g.beginPath();
  g.arc(x + dx * s * 1.45, y + dy * s * 1.45, s * 0.22, 0, Math.PI * 2);
  g.fill();
}

/** The figure of Proposition XLVII in gold rules, its hypotenuse `s` long, centred on x, y. */
function pythagoras(g: G, x: number, y: number, s: number, lw: number): void {
  // Right-angled at A above the hypotenuse BC, the sides 3 : 4 : 5; the squares outward.
  const B: [number, number] = [-s / 2, 0];
  const C: [number, number] = [s / 2, 0];
  const A: [number, number] = [B[0] + 0.64 * s, -0.48 * s];
  const sq = (p: [number, number], q: [number, number], out: number) => {
    const [dx, dy] = [q[0] - p[0], q[1] - p[1]];
    const n: [number, number] = [dy * out, -dx * out];
    return [p, q, [q[0] + n[0], q[1] + n[1]], [p[0] + n[0], p[1] + n[1]]] as [number, number][];
  };
  g.save();
  g.translate(x, y + 0.2 * s);
  g.lineWidth = lw;
  g.lineJoin = "miter";
  for (const poly of [sq(B, C, -1), sq(A, B, -1), sq(C, A, -1), [A, B, C]]) {
    g.beginPath();
    poly.forEach(([px, py], i) => (i ? g.lineTo(px, py) : g.moveTo(px, py)));
    g.closePath();
    g.stroke();
  }
  // The line from A through the square on the hypotenuse, square to it.
  g.beginPath();
  g.moveTo(A[0], A[1]);
  g.lineTo(A[0], s);
  g.stroke();
  g.restore();
}

function board(t: Tool, w: number, H: number, front: boolean): void {
  const u = Math.min(w, H) / 100;
  const rect = (d: number, lw: number) => (g: G) => {
    g.lineWidth = lw * u;
    g.strokeRect(d * u, d * u, w - 2 * d * u, H - 2 * d * u);
  };
  // The blind frame: double rules, a fleuron in each corner.
  t.blind(rect(4, 0.8));
  t.blind(rect(5.6, 0.35));
  t.blind(rect(11, 0.35), 0.4);
  t.blind((g) => {
    const d = 11 * u;
    for (const [x, y, dx, dy] of [
      [d, d, 1, 1],
      [w - d, d, -1, 1],
      [d, H - d, 1, -1],
      [w - d, H - d, -1, -1],
    ] as const)
      fleuron(g, x, y, dx, dy, 5 * u);
  }, 0.45);
  // The centre-piece: an arabesque lozenge pressed blind; on the front, gold within it.
  const cx = w / 2;
  const cy = H / 2;
  const rx = w * 0.3;
  const ry = H * 0.22;
  t.blind((g) => {
    g.lineWidth = 0.9 * u;
    g.beginPath();
    for (let i = 0; i <= 64; i++) {
      const a = (i / 64) * Math.PI * 2;
      const k = 1 + 0.07 * Math.cos(8 * a);
      const px = cx + Math.sin(a) * rx * k;
      const py = cy - Math.cos(a) * ry * k;
      if (i) g.lineTo(px, py);
      else g.moveTo(px, py);
    }
    g.stroke();
  }, 0.4);
  if (!front) return;
  t.gilt((g) => {
    g.lineWidth = 0.5 * u;
    g.beginPath();
    g.moveTo(cx, cy - ry * 0.86);
    g.lineTo(cx + rx * 0.86, cy);
    g.lineTo(cx, cy + ry * 0.86);
    g.lineTo(cx - rx * 0.86, cy);
    g.closePath();
    g.stroke();
    pythagoras(g, cx, cy - ry * 0.12, rx * 0.5, 0.55 * u);
  });
  // The title in gold above, the author below, in small capitals.
  t.gilt((g) => {
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.font = `${(4.2 * u).toFixed(1)}px "${CASLON}"`;
    g.fillText("THE ELEMENTS OF EUCLID", cx, H * 0.2);
    g.font = `${(3 * u).toFixed(1)}px "${CASLON}"`;
    g.fillText("BY OLIVER BYRNE", cx, H * 0.8);
  });
}

function spine(t: Tool, L: CoverLayout, g0: G): void {
  const H = L.height;
  onSpine(g0, L, (a) => {
    // Bands of gold rules at head and foot, and across the spine between its panels.
    t.gilt((g) => {
      for (const [x, wd] of [
        [0.035, 0.004],
        [0.045, 0.0012],
        [0.15, 0.0012],
        [0.16, 0.004],
        [0.34, 0.004],
        [0.35, 0.0012],
        [0.84, 0.004],
        [0.85, 0.0012],
        [0.955, 0.0012],
        [0.965, 0.004],
      ] as const)
        g.fillRect(x * H - (wd * H) / 2, -a * 0.46, wd * H, a * 0.92);
    });
    // The title across, in its panel: the context turned so lines run across the spine.
    t.gilt((g) => {
      g.save();
      g.translate(H * 0.25, 0);
      g.rotate(-Math.PI / 2);
      g.textAlign = "center";
      g.textBaseline = "middle";
      const fit = (s: string, px: number) => {
        g.font = `${px}px "${CASLON}"`;
        const w = g.measureText(s).width;
        if (w > a * 0.8) g.font = `${(px * a * 0.8) / w}px "${CASLON}"`;
      };
      fit("BYRNE’S", H * 0.026);
      g.fillText("BYRNE’S", 0, -H * 0.03);
      fit("EUCLID", H * 0.032);
      g.fillText("EUCLID", 0, H * 0.025);
      g.restore();
    });
    t.blind((g) => {
      for (const x of [0.5, 0.67]) g.fillRect(x * H - 0.002 * H, -a * 0.4, 0.004 * H, a * 0.8);
    }, 0.4);
  });
}

export function byrneCover(look: FamousLook = {}): Cover {
  return {
    material: look.material ?? MATERIAL,
    draw(g, pass, L) {
      if (pass === "art") {
        if (look.swatch === "rainbow") {
          const r = L.swatch;
          for (let j = 0; j < 96; j++) {
            g.fillStyle = `hsl(${(360 * 1.5 * j) / 96} 85% 64%)`;
            g.fillRect(r.x, r.y + (j * r.height) / 96, r.width, r.height / 96 + 0.5);
          }
        } else metalSwatch(g, L.swatch, L.accent);
      }
      const t = new Tool(g, pass, L.accent);
      onBoard(g, L, "front", (w) => board(t, w, L.height, true));
      onBoard(g, L, "back", (w) => board(t, w, L.height, false));
      spine(t, L, g);
      if (look.varnish && pass === "gloss") {
        g.fillStyle = "#fff";
        g.fillRect(0, 0, L.width, L.height);
      }
    },
  };
}
