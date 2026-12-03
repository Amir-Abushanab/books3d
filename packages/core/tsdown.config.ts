import { defineConfig } from "tsdown";

// The publishable build. The engine's wasm packages (wasm/pkg, wasm/pkg-webgl) stay beside dist/ and
// are loaded by literal path, so consumers' bundlers emit the .wasm files as assets.
export default defineConfig({
  entry: ["src/index.ts"],
  format: "esm",
  dts: true,
  sourcemap: true,
  unbundle: true,
  deps: { neverBundle: [/\/wasm\/pkg(-webgl)?\/books3d_web\.js$/] },
  platform: "browser",
  target: "es2022",
  outDir: "dist",
});
