/**
 * The Dresden Codex's boards, drawn on the canvas: plain wood, its grain running down the board,
 * darkened at the edges by handling. The codex's own covers are lost; Maya screenfolds were kept
 * between boards, and these make no claim to be its own.
 */

import { metalSwatch, onBoard, type Cover, type CoverMaterial } from "@books3d/core";
import type { FamousLook } from "../famous.ts";

type G = CanvasRenderingContext2D;

export const TITLE = "Dresden Codex";

/** Oiled wood: a fine grain, a little sheen. */
const MATERIAL: Partial<CoverMaterial> = {
  grain: "board",
  grainBump: 0.05,
  shininess: 10,
  reflectiveness: 0.12,
  clothGloss: 0.2,
  clothSheen: 0.1,
  clothWeave: 0,
  clothFibre: 0,
  foilOpacity: 0,
  foilSpecular: -0.5,
  embossBump: 0.1,
};

/** A small, repeatable random sequence (the grain falls the same on every draw). */
function random(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

/** Wood grain down a board `w` × `h`: wavering lines of darker and lighter wood, a knot, worn edges. */
function wood(g: G, w: number, h: number, seed: number): void {
  const r = random(seed);
  g.save();
  g.fillStyle = "#6b4a2c";
  g.fillRect(0, 0, w, h);
  for (let i = 0; i < 70; i++) {
    const x = r() * w;
    const amp = w * (0.004 + 0.012 * r());
    const freq = 2 + 4 * r();
    const phase = r() * 6.28;
    g.strokeStyle = `rgba(${r() < 0.55 ? "40,24,10" : "150,110,70"},${(0.08 + 0.18 * r()).toFixed(3)})`;
    g.lineWidth = w * (0.002 + 0.008 * r());
    g.beginPath();
    for (let y = 0; y <= h; y += h / 60) {
      const px = x + amp * Math.sin((y / h) * freq * 6.28 + phase);
      if (y === 0) g.moveTo(px, y);
      else g.lineTo(px, y);
    }
    g.stroke();
  }
  const kx = w * (0.3 + 0.4 * r());
  const ky = h * (0.25 + 0.5 * r());
  for (let k = 6; k > 0; k--) {
    g.strokeStyle = `rgba(40,22,8,${(0.06 + 0.03 * k).toFixed(3)})`;
    g.lineWidth = w * 0.004;
    g.beginPath();
    g.ellipse(kx, ky, w * 0.012 * k, w * 0.03 * k, 0, 0, Math.PI * 2);
    g.stroke();
  }
  for (const [x0, x1] of [
    [0, 0.07],
    [1, 0.93],
  ]) {
    const edge = g.createLinearGradient(x0 * w, 0, x1 * w, 0);
    edge.addColorStop(0, "rgba(25,14,6,0.4)");
    edge.addColorStop(1, "rgba(25,14,6,0)");
    g.fillStyle = edge;
    g.fillRect(0, 0, w, h);
  }
  g.restore();
}

export function dresdenCover(look: FamousLook = {}): Cover {
  return {
    material: look.material ?? MATERIAL,
    draw(g, pass, L) {
      if (pass === "art") {
        metalSwatch(g, L.swatch, L.accent);
        onBoard(g, L, "front", (w) => wood(g, w, L.height, 3));
        onBoard(g, L, "back", (w) => wood(g, w, L.height, 8));
      }
      if (look.varnish && pass === "gloss") {
        g.fillStyle = "#fff";
        g.fillRect(0, 0, L.width, L.height);
      }
    },
  };
}
