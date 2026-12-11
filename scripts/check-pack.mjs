#!/usr/bin/env node
/**
 * Pack every @books3d package (`pnpm pack`, as `pnpm publish` would, prepack included) into a temporary
 * directory and check what would ship. Build first (`pnpm build`). Nothing is published.
 *
 * - every file the published `exports` point at is in the tarball, and `workspace:` ranges were
 *   rewritten;
 * - the required files are there (LICENSE, README, the dist entry, both engine builds,
 *   THIRD_PARTY_NOTICES.md identical to the repository's, with its generated Rust crates section);
 * - every file of the package's agent skill (`skills/`, TanStack Intent) ships, with the
 *   `tanstack-intent` keyword;
 * - nothing workspace-only is: sources, tests, .reference/, docs/, build configs, tarballs;
 * - no packed text file contains a denylisted term (.denylist: one per line, local only);
 * - then publint (--strict) and Are the Types Wrong (attw, ESM-only profile) on the same tarball.
 *
 * Prints each package's file list, grouped by directory, with sizes. `--list` prints every file.
 */
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const LIST = process.argv.includes("--list");
const packages = ["core"];

const REQUIRED = {
  core: [
    "package.json",
    "README.md",
    "LICENSE",
    "THIRD_PARTY_NOTICES.md",
    "dist/index.js",
    "dist/index.d.ts",
    "skills/books3d/SKILL.md",
    "skills/books3d/references/options.md",
    // The Rust engine's two builds (crates/books3d-web/build-web.sh), beside dist/: each an entry, a
    // fingerprinted main module and chunk loader, and a fingerprinted chunk per lazily loaded part.
    "wasm/pkg/books3d_web.js",
    "wasm/pkg/books3d_web.d.ts",
    "wasm/pkg-webgl/books3d_web.js",
    ...["pkg", "pkg-webgl"].flatMap((p) => [
      new RegExp(`^wasm/${p}/books3d_web_bg\\.[0-9a-f]{12}\\.wasm$`),
      new RegExp(`^wasm/${p}/__wasm_split\\.[0-9a-f]{12}\\.js$`),
      ...["shelf", "spin", "binding", "read", "strip"].map((part) => new RegExp(`^wasm/${p}/split_${part}\\.[0-9a-f]{12}\\.wasm$`)),
    ]),
  ],
};
/** Paths that must never ship. */
const FORBIDDEN = [/(^|\/)\.reference(\/|$)/, /(^|\/)docs(\/|$)/, /^src\//, /\.test\.[cm]?[jt]sx?$/, /\.tgz$/, /(^|\/)tsdown\.config|vite\..*config/];
/** Terms kept out of published files (working names and the like), from an uncommitted .denylist. */
function loadDenylist() {
  const file = join(root, ".denylist");
  if (!existsSync(file)) return [];
  const escape = (t) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return readFileSync(file, "utf8")
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l && !l.startsWith("#"))
    .map((t) => new RegExp(`\\b${escape(t)}\\b`, "i"));
}
const DENYLIST = loadDenylist();

const tmp = mkdtempSync(join(tmpdir(), "books3d-pack-"));
let failed = false;
const fail = (pkg, msg) => {
  failed = true;
  console.error(`✗ @books3d/${pkg}: ${msg}`);
};
const run = (pkg, what, cmd, args) => {
  try {
    execFileSync(cmd, args, { cwd: root, stdio: ["ignore", "inherit", "inherit"] });
  } catch {
    fail(pkg, `${what} failed`);
  }
};

const walk = (dir, base = "") =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(dir, e.name), `${base}${e.name}/`) : [`${base}${e.name}`]));
const kb = (n) => (n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(2)} MB` : `${(n / 1024).toFixed(1)} KB`);

try {
  for (const pkg of packages) {
    const dir = join(root, "packages", pkg);
    const out = join(tmp, pkg);
    execFileSync("pnpm", ["pack", "--pack-destination", out], { cwd: dir, stdio: ["ignore", "pipe", "inherit"] });
    const tgz = readdirSync(out).find((f) => f.endsWith(".tgz"));
    execFileSync("tar", ["-xzf", join(out, tgz), "-C", out]);
    const pkgDir = join(out, "package");
    const files = walk(pkgDir).sort();
    const manifest = JSON.parse(readFileSync(join(pkgDir, "package.json"), "utf8"));

    for (const f of REQUIRED[pkg]) if (typeof f === "string" ? !files.includes(f) : !files.some((x) => f.test(x))) fail(pkg, `missing ${f}`);
    for (const f of files) if (FORBIDDEN.some((re) => re.test(f))) fail(pkg, `ships ${f}`);
    // The agent skill (packages/<pkg>/skills/<name>/SKILL.md and references/): every file ships.
    const skillsDir = join(dir, "skills");
    if (existsSync(skillsDir)) {
      for (const f of walk(skillsDir, "skills/")) if (!files.includes(f)) fail(pkg, `agent skill file ${f} is not in the tarball`);
      if (!manifest.keywords?.includes("tanstack-intent")) fail(pkg, "ships an agent skill without the tanstack-intent keyword");
    }
    if (files.includes("THIRD_PARTY_NOTICES.md")) {
      const notices = readFileSync(join(pkgDir, "THIRD_PARTY_NOTICES.md"), "utf8");
      if (notices !== readFileSync(join(root, "THIRD_PARTY_NOTICES.md"), "utf8")) fail(pkg, "THIRD_PARTY_NOTICES.md differs from the repository's");
      if (!/<!-- BEGIN rust-crates[^]*`wgpu`[^]*<!-- END rust-crates -->/.test(notices)) fail(pkg, "THIRD_PARTY_NOTICES.md has no Rust crates section");
    }

    // exports → files (publishConfig applied by pnpm)
    const targets = [];
    const collect = (v) => (typeof v === "string" ? targets.push(v) : v && typeof v === "object" && Object.values(v).forEach(collect));
    collect(manifest.exports);
    for (const t of targets) {
      if (!files.includes(t.replace(/^\.\//, ""))) fail(pkg, `export target ${t} is not in the tarball`);
      if (/\/src\//.test(t)) fail(pkg, `export points at sources: ${t}`);
    }
    for (const field of ["dependencies", "peerDependencies"])
      for (const [name, range] of Object.entries(manifest[field] ?? {}))
        if (String(range).startsWith("workspace:")) fail(pkg, `${field}.${name} is still ${range}`);
    if (manifest.private) fail(pkg, "is private");
    if (manifest.license !== "MIT") fail(pkg, "license is not MIT");
    if (!String(manifest.repository?.url ?? "").includes("github.com/Amir-Abushanab/books3d")) fail(pkg, "repository URL");

    for (const f of files) {
      if (!/\.(js|mjs|cjs|ts|map|json|md|txt)$/.test(f)) continue;
      const text = readFileSync(join(pkgDir, f), "utf8");
      for (const re of DENYLIST) if (re.test(text)) fail(pkg, `${f} contains a denylisted term`);
    }

    // The package's own manifest and types, from the same tarball.
    run(pkg, "publint", "pnpm", ["exec", "publint", "run", join(out, tgz), "--strict"]);
    run(pkg, "attw", "pnpm", ["exec", "attw", join(out, tgz), "--profile", "esm-only"]);

    const groups = new Map();
    let total = 0;
    for (const f of files) {
      const size = statSync(join(pkgDir, f)).size;
      total += size;
      const g = f.includes("/") ? f.slice(0, f.lastIndexOf("/") + 1) : "./";
      const e = groups.get(g) ?? { n: 0, size: 0 };
      e.n++;
      e.size += size;
      groups.set(g, e);
    }
    console.log(`\n@books3d/${pkg}@${manifest.version}  ${files.length} files, ${kb(total)} unpacked, tarball ${kb(statSync(join(out, tgz)).size)}`);
    for (const [g, e] of [...groups].sort()) console.log(`  ${g.padEnd(34)} ${String(e.n).padStart(4)} files  ${kb(e.size).padStart(9)}`);
    if (LIST) for (const f of files) console.log(`    ${f}`);
    console.log(`  exports: ${Object.keys(manifest.exports ?? {}).join(", ")}`);
  }
} finally {
  rmSync(tmp, { recursive: true, force: true });
}

if (failed) process.exit(1);
console.log("\n✓ pack check passed (nothing was published)");
