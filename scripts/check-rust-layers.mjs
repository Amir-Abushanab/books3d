#!/usr/bin/env node
// The Rust crates' layering (scripts/check-rust.sh; the TypeScript side's dependency-cruiser rules,
// for Cargo). Two checks, from `cargo metadata` and `cargo tree` (offline once `cargo fetch` has run):
//
// 1. Which of our crates may depend on which, directly or through another, in any kind (normal,
//    build, dev): the physics on none of them, the engine on the physics, the web host on both. A new
//    crate needs an entry in LAYERS.
// 2. What must not reach a build: the physics stays free of the GPU and of any platform code (no
//    wgpu, naga, winit, wasm-bindgen, web-sys...), so every host runs the same numbers and
//    `cargo test` runs it anywhere; serde stays out of everything we ship.
//
//   node scripts/check-rust-layers.mjs
import { execFileSync } from "node:child_process";

const ROOT = new URL("..", import.meta.url).pathname;
const cargo = (args) => execFileSync("cargo", args, { cwd: ROOT, encoding: "utf8", maxBuffer: 64 << 20, stdio: ["ignore", "pipe", "inherit"] });

const LAYERS = {
  "books3d-sim": [],
  "books3d-engine": ["books3d-sim"],
  "books3d-web": ["books3d-engine", "books3d-sim"],
};

const SERDE = ["serde", "serde_core", "serde_derive", "serde_json"];
const GPU_AND_PLATFORM = [
  "wgpu",
  "wgpu-core",
  "wgpu-hal",
  "wgpu-types",
  "naga",
  "winit",
  "pollster",
  "wasm-bindgen",
  "js-sys",
  "web-sys",
  "raw-window-handle",
  "image",
  "png",
];
const BUILDS = [
  { name: "physics (books3d-sim, all targets)", args: ["-p", "books3d-sim", "--target", "all"], banned: [...SERDE, ...GPU_AND_PLATFORM] },
  { name: "web (WebGPU)", args: ["-p", "books3d-web", "--target", "wasm32-unknown-unknown"], banned: [...SERDE, "image", "png", "pollster", "winit"] },
  {
    name: "web (WebGL)",
    args: ["-p", "books3d-web", "--target", "wasm32-unknown-unknown", "--no-default-features", "--features", "webgl"],
    banned: [...SERDE, "image", "png", "pollster", "winit"],
  },
  { name: "engine (all targets)", args: ["-p", "books3d-engine", "--target", "all"], banned: SERDE },
];

const problems = [];

// 1. Our crates' dependencies on each other.
const meta = JSON.parse(cargo(["metadata", "--format-version", "1", "--no-deps", "--locked"]));
const members = new Map(meta.packages.map((p) => [p.name, [...new Set(p.dependencies.filter((d) => d.path).map((d) => d.name))]]));
for (const name of members.keys()) {
  if (!(name in LAYERS)) {
    problems.push(`${name}: not in LAYERS (scripts/check-rust-layers.mjs): say which of our crates it may depend on`);
    continue;
  }
  const reached = new Set();
  const visit = (n, via) => {
    for (const d of members.get(n) ?? []) {
      if (reached.has(d)) continue;
      reached.add(d);
      if (!LAYERS[name].includes(d))
        problems.push(
          `${name} depends on ${d}${via.length ? ` (through ${via.join(" → ")})` : ""}; it may only use ${LAYERS[name].join(", ") || "none of our crates"}`,
        );
      visit(d, [...via, d]);
    }
  };
  visit(name, []);
}

// 2. What reaches each build.
for (const b of BUILDS) {
  const out = cargo(["tree", "--locked", "-e", "normal", "--prefix", "none", "--format", "{p}", ...b.args]);
  const crates = new Set(
    out
      .split("\n")
      .map((l) => l.trim().split(" ")[0])
      .filter(Boolean),
  );
  for (const c of b.banned) if (crates.has(c)) problems.push(`${b.name}: ${c} is in the build (cargo tree ${b.args.join(" ")} -i ${c})`);
}

if (problems.length) {
  console.error(`Rust layering: ${problems.length} problem(s)\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.log(`Rust layering ok: ${members.size} crates; ${BUILDS.length} builds free of ${new Set(BUILDS.flatMap((b) => b.banned)).size} banned crates`);
