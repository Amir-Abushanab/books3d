/**
 * The mushaf's case, drawn on the canvas: deep green leather-grain boards stamped in gold, as the
 * common printed copy is. Each board has a gold border (fine rules either side of a chain of
 * lozenges), a fan of gold in each inner corner, a field of small stars pressed blind, and in its
 * middle a scalloped medallion with a finial above and below; the front's medallion holds the title,
 * «القرآن الكريم», the back's a rosette. The spine is banded in gold at head and foot with the title
 * down it.
 */

import { metalSwatch, onBoard, onSpine, type Cover, type CoverLayout, type CoverMaterial, type CoverPass } from "@books3d/core";
import type { FamousLook } from "../famous.ts";
import { FAMILY } from "./pages.ts";

type G = CanvasRenderingContext2D;

export const TITLE = "القرآن الكريم";

/** Leather-grain paper over board, its gold bright. */
const MATERIAL: Partial<CoverMaterial> = {
  grain: "paper",
  grainBump: 0.08,
  shininess: 12,
  reflectiveness: 0.34,
  clothGloss: 0.75,
  clothSheen: 0.28,
  clothWeave: 0.02,
  clothFibre: 0.05,
  clothWrap: 0.22,
  foilSpecular: 0.95,
  foilDetail: 2.4,
  embossBump: 0.22,
};

/** One pass's marks: gold foil, cuts through it back to the leather, and blind tooling. */
class Tool {
  constructor(
    readonly g: G,
    readonly pass: CoverPass,
    readonly gold: string,
    readonly ground: string,
  ) {}

  private run(style: string, f: (g: G) => void): void {
    this.g.save();
    this.g.fillStyle = style;
    this.g.strokeStyle = style;
    f(this.g);
    this.g.restore();
  }

  foil(f: (g: G) => void): void {
    if (this.pass === "foil") this.run("#fff", f);
    else if (this.pass === "art") this.run(this.gold, f);
  }

  /** Lines cut back out of the foil, showing the leather. */
  cut(f: (g: G) => void): void {
    if (this.pass === "foil") this.run("#000", f);
    else if (this.pass === "art") this.run(this.ground, f);
  }

  blind(f: (g: G) => void, depth = 0.45): void {
    const v = Math.round(128 * (1 - depth));
    if (this.pass === "emboss") this.run(`rgb(${v},${v},${v})`, f);
    else if (this.pass === "art") this.run(`rgba(0,0,0,${(0.22 * depth).toFixed(3)})`, f);
  }
}

/** A scalloped ellipse: `n` lobes round an ellipse rx × ry about cx, cy, each swelling out by `bulge`. */
function scallops(g: G, cx: number, cy: number, rx: number, ry: number, n: number, bulge: number): void {
  g.beginPath();
  for (let i = 0; i <= n; i++) {
    const a = (i / n) * Math.PI * 2 - Math.PI / 2;
    const x = cx + Math.cos(a) * rx;
    const y = cy + Math.sin(a) * ry;
    if (i === 0) g.moveTo(x, y);
    else {
      const m = a - Math.PI / n;
      g.quadraticCurveTo(cx + Math.cos(m) * (rx + bulge) * 1.08, cy + Math.sin(m) * (ry + bulge) * 1.08, x, y);
    }
  }
  g.closePath();
}

/** An almond of length `l` and width `wd` about x, y, along angle `a`. */
function almond(g: G, x: number, y: number, l: number, wd: number, a: number): void {
  const [c, s] = [Math.cos(a), Math.sin(a)];
  const p = (u: number, v: number): [number, number] => [x + c * u - s * v, y + s * u + c * v];
  g.moveTo(...p(-l / 2, 0));
  g.quadraticCurveTo(...p(0, -wd), ...p(l / 2, 0));
  g.quadraticCurveTo(...p(0, wd), ...p(-l / 2, 0));
}

/** A board, `w` × `H` in its own proportions; the front carries the title. */
function board(t: Tool, w: number, H: number, front: boolean): void {
  const u = Math.min(w, H) / 100;
  const ins = (d: number) => ({ x: d * u, y: d * u, w: w - 2 * d * u, h: H - 2 * d * u });
  const rule = (d: number, lw: number) => (g: G) => {
    const r = ins(d);
    g.lineWidth = lw * u;
    g.strokeRect(r.x, r.y, r.w, r.h);
  };
  // A blind rule near the edge.
  t.blind(rule(3, 0.5), 0.35);
  // The gold border: rules either side of a chain of lozenges and dots.
  t.foil(rule(5.2, 0.7));
  t.foil(rule(6.3, 0.3));
  t.foil(rule(11.5, 0.3));
  t.foil(rule(12.6, 0.7));
  const mid = ins(8.9);
  t.foil((g) => {
    const step = 3.4 * u;
    const side = (x0: number, y0: number, x1: number, y1: number) => {
      const len = Math.hypot(x1 - x0, y1 - y0);
      const n = Math.max(2, Math.round(len / step));
      const a = Math.atan2(y1 - y0, x1 - x0);
      g.beginPath();
      for (let i = 0; i <= n; i++) {
        const x = x0 + ((x1 - x0) * i) / n;
        const y = y0 + ((y1 - y0) * i) / n;
        if (i % 2 === 0) almond(g, x, y, step * 1.25, step * 0.42, a);
        else {
          g.moveTo(x + 0.55 * u, y);
          g.arc(x, y, 0.55 * u, 0, Math.PI * 2);
        }
      }
      g.fill();
    };
    side(mid.x, mid.y, mid.x + mid.w, mid.y);
    side(mid.x, mid.y + mid.h, mid.x + mid.w, mid.y + mid.h);
    side(mid.x, mid.y, mid.x, mid.y + mid.h);
    side(mid.x + mid.w, mid.y, mid.x + mid.w, mid.y + mid.h);
    for (const [x, y] of [
      [mid.x, mid.y],
      [mid.x + mid.w, mid.y],
      [mid.x, mid.y + mid.h],
      [mid.x + mid.w, mid.y + mid.h],
    ] as const) {
      g.beginPath();
      g.arc(x, y, 2.2 * u, 0, Math.PI * 2);
      g.fill();
    }
  });
  const inner = ins(12.6);
  const [cx, cy] = [w / 2, H / 2];
  const [rx, ry] = [w * 0.27, H * 0.17];
  // The field, pressed blind with small stars (not under the medallion or the corners).
  t.blind((g) => {
    g.save();
    g.beginPath();
    g.rect(inner.x + 2 * u, inner.y + 2 * u, inner.w - 4 * u, inner.h - 4 * u);
    g.ellipse(cx, cy, rx + 9 * u, ry + 9 * u, 0, 0, Math.PI * 2);
    g.clip("evenodd");
    const step = 5.2 * u;
    for (let y = inner.y + step / 2, j = 0; y < inner.y + inner.h; y += step, j++) {
      for (let x = inner.x + (j % 2 ? step : step / 2); x < inner.x + inner.w; x += step) {
        const r = 1.1 * u;
        g.beginPath();
        for (let k = 0; k < 16; k++) {
          const a = (k / 16) * Math.PI * 2;
          const rr = k % 2 ? r * 0.45 : r;
          g.lineTo(x + Math.cos(a) * rr, y + Math.sin(a) * rr);
        }
        g.fill();
      }
    }
    g.restore();
  }, 0.3);
  // A fan of gold in each inner corner, its lobes cut through with veins.
  const fan = 17 * u;
  for (const [x, y, a0] of [
    [inner.x, inner.y, 0],
    [inner.x + inner.w, inner.y, Math.PI / 2],
    [inner.x + inner.w, inner.y + inner.h, Math.PI],
    [inner.x, inner.y + inner.h, (3 * Math.PI) / 2],
  ] as const) {
    const lobes = 5;
    t.foil((g) => {
      g.beginPath();
      g.moveTo(x, y);
      for (let i = 0; i <= lobes; i++) {
        const a = a0 + (i / lobes) * (Math.PI / 2);
        const px = x + Math.cos(a) * fan;
        const py = y + Math.sin(a) * fan;
        if (i === 0) g.lineTo(px, py);
        else {
          const m = a - Math.PI / 4 / lobes;
          g.quadraticCurveTo(x + Math.cos(m) * fan * 1.22, y + Math.sin(m) * fan * 1.22, px, py);
        }
      }
      g.closePath();
      g.fill();
    });
    t.cut((g) => {
      g.lineWidth = 0.45 * u;
      g.beginPath();
      g.arc(x, y, fan * 0.62, a0, a0 + Math.PI / 2);
      g.stroke();
      for (let i = 0; i < lobes; i++) {
        const a = a0 + ((i + 0.5) / lobes) * (Math.PI / 2);
        g.beginPath();
        almond(g, x + Math.cos(a) * fan * 0.84, y + Math.sin(a) * fan * 0.84, fan * 0.3, fan * 0.07, a);
        g.fill();
      }
    });
  }
  // The finials above and below the medallion.
  for (const dir of [-1, 1]) {
    const y0 = cy + dir * (ry + 4 * u);
    t.foil((g) => {
      g.beginPath();
      almond(g, cx, y0 + dir * 4.5 * u, 9 * u, 3.2 * u, Math.PI / 2);
      g.fill();
      g.beginPath();
      g.moveTo(cx - 4 * u, y0 + dir * 9 * u);
      g.lineTo(cx, y0 + dir * 12 * u);
      g.lineTo(cx + 4 * u, y0 + dir * 9 * u);
      g.lineTo(cx, y0 + dir * 10.4 * u);
      g.closePath();
      g.fill();
      g.beginPath();
      g.arc(cx, y0 + dir * 14.2 * u, 1.3 * u, 0, Math.PI * 2);
      g.fill();
    });
  }
  // The medallion: gold scallops round a ring of leather, a fine gold ring inside.
  t.foil((g) => {
    scallops(g, cx, cy, rx, ry, 28, 2.4 * u);
    g.fill();
  });
  t.cut((g) => {
    g.beginPath();
    g.ellipse(cx, cy, rx - 2.4 * u, ry - 2.4 * u, 0, 0, Math.PI * 2);
    g.fill();
  });
  t.foil((g) => {
    g.lineWidth = 0.5 * u;
    g.beginPath();
    g.ellipse(cx, cy, rx - 4 * u, ry - 4 * u, 0, 0, Math.PI * 2);
    g.stroke();
  });
  if (front) {
    t.foil((g) => {
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.direction = "rtl";
      const [a, b] = TITLE.split(" ");
      const fit = (s: string, px: number, max: number) => {
        g.font = `${px}px "${FAMILY}"`;
        const m = g.measureText(s).width;
        return m > max ? (px * max) / m : px;
      };
      const big = fit(a ?? "", ry * 0.72, rx * 1.2);
      g.font = `${big}px "${FAMILY}"`;
      g.fillText(a ?? "", cx, cy - ry * 0.24);
      const small = fit(b ?? "", big * 0.76, rx);
      g.font = `${small}px "${FAMILY}"`;
      g.fillText(b ?? "", cx, cy + ry * 0.32);
    });
  } else {
    // The back's medallion: a rosette of almonds.
    t.foil((g) => {
      g.beginPath();
      for (let i = 0; i < 12; i++) almond(g, cx, cy, Math.min(rx, ry) * 1.1, Math.min(rx, ry) * 0.16, (i / 12) * Math.PI);
      g.fill();
      g.beginPath();
      g.arc(cx, cy, Math.min(rx, ry) * 0.16, 0, Math.PI * 2);
      g.fill();
    });
    t.cut((g) => {
      g.beginPath();
      g.arc(cx, cy, Math.min(rx, ry) * 0.08, 0, Math.PI * 2);
      g.fill();
    });
  }
}

/** The spine: gold bands at head and foot with a lozenge chain between, the title down the middle. */
function spine(t: Tool, L: CoverLayout, g0: G): void {
  const H = L.height;
  onSpine(g0, L, (across) => {
    const a = across;
    const band = (x: number, wd: number) => (g: G) => g.fillRect(x * H - (wd * H) / 2, -a * 0.42, wd * H, a * 0.84);
    for (const [x, wd] of [
      [0.04, 0.004],
      [0.05, 0.0015],
      [0.13, 0.0015],
      [0.14, 0.004],
      [0.86, 0.004],
      [0.87, 0.0015],
      [0.95, 0.0015],
      [0.96, 0.004],
    ] as const)
      t.foil(band(x, wd));
    t.foil((g) => {
      for (const x of [0.095, 0.905]) {
        g.beginPath();
        almond(g, x * H, 0, a * 0.62, a * 0.2, 0);
        g.fill();
        g.beginPath();
        almond(g, x * H, 0, a * 0.5, a * 0.14, Math.PI / 2);
        g.fill();
      }
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.direction = "rtl";
      let px = a * 0.5;
      g.font = `${px}px "${FAMILY}"`;
      const w = g.measureText(TITLE).width;
      if (w > H * 0.4) px *= (H * 0.4) / w;
      g.font = `${px}px "${FAMILY}"`;
      g.fillText(TITLE, H * 0.5, a * 0.04);
    });
    t.blind((g) => {
      for (const x of [0.2, 0.25, 0.75, 0.8]) g.fillRect(x * H - 0.003 * H, -a / 2, 0.006 * H, a);
    }, 0.4);
  });
}

/** The case's art in every pass, from the design's colours (green `cover`, gold `accent`). */
export function quranCover(look: FamousLook = {}): Cover {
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
      const t = new Tool(g, pass, L.accent, L.cover);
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
