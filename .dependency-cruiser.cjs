/**
 * dependency-cruiser: the module rules behind the package boundaries (the TypeScript side of
 * scripts/check-rust-layers.mjs). `pnpm depcruise` checks packages/, apps/ and scripts/.
 *
 * dependency-cruiser parses TypeScript with TypeScript 6 (pnpm-workspace.yaml's packageExtensions):
 * TypeScript 7 has no compiler API yet, and without it every .ts file would be skipped silently.
 */

/** Published code: what tsdown compiles, and the engine's page side (wasm/*.js). */
const PUBLISHED = "^packages/core/(src|wasm)/";
const TESTS = "[.](test|e2e)[.]tsx?$";

/** @type {import('dependency-cruiser').IConfiguration} */
module.exports = {
  forbidden: [
    {
      name: "no-circular",
      severity: "error",
      comment: "No import cycles. Type-only imports (erased at build time) and lazy chunks (import()) don't count.",
      from: {},
      to: { circular: true, viaOnly: { dependencyTypesNot: ["type-only", "dynamic-import"] } },
    },
    {
      name: "packages-not-to-apps",
      severity: "error",
      comment: "The packages never import the studio or the scripts.",
      from: { path: "^packages/" },
      to: { path: "^(apps|crates|scripts)/" },
    },
    {
      name: "studio-uses-core-entry-point",
      severity: "error",
      comment:
        'Book Studio reaches @books3d/core only through its public entry point, as a consumer would (no deep imports). The agent skill the package ships is text, not code: the studio\'s "Copy for your agent" inlines it.',
      from: { path: "^apps/" },
      to: { path: "^packages/core/", pathNot: ["^packages/core/src/index[.]ts$", "^packages/core/skills/.+[.]md$"] },
    },
    {
      name: "no-dev-deps-in-published-code",
      severity: "error",
      comment: "Published code imports only dependencies and peers: a dev dependency isn't installed for consumers.",
      from: { path: PUBLISHED, pathNot: TESTS },
      to: { dependencyTypes: ["npm-dev"], dependencyTypesNot: ["npm", "npm-peer", "type-only"] },
    },
    {
      name: "not-to-test",
      severity: "error",
      comment: "Only tests import tests.",
      from: { pathNot: TESTS },
      to: { path: TESTS },
    },
    {
      name: "no-orphans",
      severity: "error",
      comment: "A source module nothing imports and that imports nothing is dead (or a missing entry).",
      from: { orphan: true, path: "^(packages/[^/]+|apps/studio)/src/", pathNot: "[.]d[.]ts$" },
      to: {},
    },
    {
      name: "not-to-unresolvable",
      severity: "error",
      comment: "Every import resolves (the engine's wasm packages too: run `pnpm build:wasm` first). Vite's virtual modules aren't checked.",
      from: {},
      to: { couldNotResolve: true, pathNot: "^virtual:" },
    },
    {
      name: "no-undeclared-dependencies",
      severity: "error",
      comment: "Every npm import is declared in the importing package's package.json.",
      from: {},
      to: { dependencyTypes: ["npm-no-pkg", "npm-unknown"] },
    },
  ],
  options: {
    doNotFollow: { path: "node_modules" },
    // The workspace's build output, the local reference material, the engine's wasm builds.
    exclude: { path: "^((packages|apps)/[^/]+/dist|[.]reference|docs|target|packages/core/wasm/pkg[^/]*)/" },
    tsPreCompilationDeps: true,
    combinedDependencies: false,
    enhancedResolveOptions: {
      exportsFields: ["exports"],
      conditionNames: ["import", "default", "types"],
      extensions: [".ts", ".tsx", ".mts", ".js", ".mjs", ".d.ts"],
      mainFields: ["module", "main", "types"],
    },
    skipAnalysisNotInRules: true,
    reporterOptions: {
      text: { highlightFocused: true },
    },
  },
};
