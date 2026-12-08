/**
 * The Book of Hours' binding, drawn on the canvas: crimson silk velvet over wooden boards, its pile
 * catching the light, a little worn along the edges; the edges of its leaves gilt.
 */

import { metalSwatch, onBoard, type Cover, type CoverMaterial } from "@books3d/core";
import type { FamousLook } from "../famous.ts";
import { random } from "./ornament.ts";

type G = CanvasRenderingContext2D;

export const TITLE = "Les Très Riches Heures du duc de Berry";

/** Velvet: no weave, a soft pile that takes a broad sheen, no shine of its own. */
const MATERIAL: Partial<CoverMaterial> = {
  grain: "board",
  grainBump: 0.02,
  shininess: 2,
  reflectiveness: 0.04,
  clothGloss: 0,
  clothSheen: 0.9,
  clothWeave: 0,
  clothFibre: 0.05,
  clothWrap: 0.5,
  foilOpacity: 0,
  foilSpecular: -0.5,
  embossBump: 0.1,
};

/** The pile's lie over a board `w` × `h`: soft patches of light and shade, darker toward the worn edges. */
function pile(g: G, w: number, h: number, seed: number): void {
  const r = random(seed);
  g.save();
  for (let i = 0; i < 60; i++) {
    g.fillStyle = `rgba(${r() < 0.5 ? "255,120,120" : "20,0,0"},${(0.025 + 0.04 * r()).toFixed(3)})`;
    g.beginPath();
    g.ellipse(r() * w, r() * h, (0.08 + 0.2 * r()) * w, (0.05 + 0.15 * r()) * h, r() * Math.PI, 0, Math.PI * 2);
    g.fill();
  }
  const edge = g.createLinearGradient(0, 0, w, 0);
  edge.addColorStop(0, "rgba(30,0,4,0.25)");
  edge.addColorStop(0.06, "rgba(30,0,4,0)");
  edge.addColorStop(0.94, "rgba(30,0,4,0)");
  edge.addColorStop(1, "rgba(30,0,4,0.25)");
  g.fillStyle = edge;
  g.fillRect(0, 0, w, h);
  g.restore();
}

export function hoursCover(look: FamousLook = {}): Cover {
  return {
    material: look.material ?? MATERIAL,
    draw(g, pass, L) {
      if (pass === "art") {
        metalSwatch(g, L.swatch, L.accent);
        onBoard(g, L, "front", (w) => pile(g, w, L.height, 5));
        onBoard(g, L, "back", (w) => pile(g, w, L.height, 9));
      }
      if (look.varnish && pass === "gloss") {
        g.fillStyle = "#fff";
        g.fillRect(0, 0, L.width, L.height);
      }
    },
  };
}
