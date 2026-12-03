import { defineConfig } from "vite";
import { resolve } from "node:path";

export default defineConfig({
  server: { port: 5190, fs: { allow: [resolve(import.meta.dirname, "../..")] } },
  build: { target: "es2022" },
});
