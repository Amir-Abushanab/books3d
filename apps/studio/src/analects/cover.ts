/**
 * The Analects' covers, drawn on the canvas: soft paper dyed indigo, its fibres showing a little, and
 * on the front a title slip (題簽) pasted near the top by the free edge: pale paper printed with a
 * double-ruled frame round the title, «論語», set down the slip. The back is plain.
 */

import { metalSwatch, onBoard, type Cover, type CoverMaterial } from "@books3d/core";
import type { FamousLook } from "../famous.ts";
import { FAMILY } from "./pages.ts";

type G = CanvasRenderingContext2D;

export const TITLE = "論語";

/** Soft dyed paper: a fine grain, no shine. */
const MATERIAL: Partial<CoverMaterial> = {
  grain: "paper",
  grainBump: 0.035,
  shininess: 3,
  reflectiveness: 0.07,
  clothGloss: 0.1,
  clothSheen: 0.22,
  clothWeave: 0,
  clothFibre: 0.12,
  clothWrap: 0.3,
  foilOpacity: 0,
  foilSpecular: -0.5,
  embossBump: 0.06,
};

/** A small, repeatable random sequence (the fibres fall the same on every draw). */
function random(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

/** The dyed paper's fibres and mottling over a board `w` × `h`. */
function fibres(g: G, w: number, h: number, seed: number): void {
  const r = random(seed);
  const u = Math.min(w, h) / 100;
  g.save();
  for (let i = 0; i < 90; i++) {
    g.fillStyle = `rgba(${r() < 0.5 ? "255,255,255" : "0,0,0"},${(0.025 + 0.03 * r()).toFixed(3)})`;
    g.beginPath();
    g.ellipse(r() * w, r() * h, (6 + 18 * r()) * u, (4 + 12 * r()) * u, r() * Math.PI, 0, Math.PI * 2);
    g.fill();
  }
  g.lineCap = "round";
  for (let i = 0; i < 900; i++) {
    const x = r() * w;
    const y = r() * h;
    const a = r() * Math.PI;
    const l = (0.6 + 2.4 * r()) * u;
    g.strokeStyle = `rgba(${r() < 0.7 ? "200,210,235" : "10,14,30"},${(0.08 + 0.16 * r()).toFixed(3)})`;
    g.lineWidth = (0.12 + 0.2 * r()) * u;
    g.beginPath();
    g.moveTo(x, y);
    g.quadraticCurveTo(x + Math.cos(a + 0.4) * l * 0.5, y + Math.sin(a + 0.4) * l * 0.5, x + Math.cos(a) * l, y + Math.sin(a) * l);
    g.stroke();
  }
  g.restore();
}

/** The title slip on a front board `w` × `h` whose free edge is at `free` (0 left, 1 right). */
function slip(g: G, w: number, h: number, free: number, pass: string): void {
  const sw = w * 0.17;
  const sh = h * 0.56;
  const x = free ? w - w * 0.045 - sw : w * 0.045;
  const y = h * 0.035;
  if (pass === "emboss") {
    // Pasted paper stands a little proud of the cover.
    g.fillStyle = "#9c9c9c";
    g.fillRect(x, y, sw, sh);
    return;
  }
  if (pass !== "art") return;
  g.save();
  g.fillStyle = "#ece3cc";
  g.fillRect(x, y, sw, sh);
  // Its own fibres, and a little foxing toward its edges.
  const r = random(7);
  for (let i = 0; i < 160; i++) {
    g.fillStyle = `rgba(120,96,60,${(0.02 + 0.05 * r()).toFixed(3)})`;
    g.fillRect(x + r() * sw, y + r() * sh, 0.6 + r() * 2, 0.3 + r());
  }
  const edge = g.createLinearGradient(x, 0, x + sw, 0);
  edge.addColorStop(0, "rgba(140,110,60,0.12)");
  edge.addColorStop(0.15, "rgba(140,110,60,0)");
  edge.addColorStop(0.85, "rgba(140,110,60,0)");
  edge.addColorStop(1, "rgba(140,110,60,0.12)");
  g.fillStyle = edge;
  g.fillRect(x, y, sw, sh);
  // The printed frame: a heavy rule outside a fine one.
  const ink = "#1c1a18";
  g.strokeStyle = ink;
  const m = sw * 0.1;
  g.lineWidth = sw * 0.035;
  g.strokeRect(x + m, y + m, sw - 2 * m, sh - 2 * m);
  g.lineWidth = sw * 0.012;
  const n = m + sw * 0.055;
  g.strokeRect(x + n, y + n, sw - 2 * n, sh - 2 * n);
  // The title down the slip, from its head.
  const size = sw * 0.56;
  g.fillStyle = ink;
  g.font = `${size}px "${FAMILY}"`;
  g.textAlign = "center";
  g.textBaseline = "middle";
  [...TITLE].forEach((c, i) => g.fillText(c, x + sw / 2, y + n + size * (0.95 + i * 1.22)));
  g.restore();
}

export function analectsCover(look: FamousLook = {}): Cover {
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
        onBoard(g, L, "front", (w) => fibres(g, w, L.height, 11));
        onBoard(g, L, "back", (w) => fibres(g, w, L.height, 23));
      }
      onBoard(g, L, "front", (w) => slip(g, w, L.height, 0, pass));
      if (look.varnish && pass === "gloss") {
        g.fillStyle = "#fff";
        g.fillRect(0, 0, L.width, L.height);
      }
    },
  };
}
