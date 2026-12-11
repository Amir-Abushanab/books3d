#!/usr/bin/env node
/**
 * One version for the whole workspace: @books3d/core's. `changeset version` bumps only what changesets
 * releases (packages/core/package.json), so `pnpm run version` runs this after it to carry the new
 * version to everything else that states one:
 *
 * - the root package.json (private, never published). Not Book Studio's: it is a workspace package, and
 *   changesets/action reads the CHANGELOG.md of every workspace package whose version changed, which
 *   an app has none of (the Version workflow failed on it). The Studio keeps a version of its own;
 * - the Cargo workspace (`[workspace.package] version` in Cargo.toml, which the crates inherit);
 * - Cargo.lock's entries for those crates, so `cargo … --locked` (CI, build-web.sh) still passes;
 * - the agent skill the package ships (packages/core/skills/books3d/SKILL.md): its
 *   `metadata.library_version`, the version of the package its guidance is written for.
 *
 * Only the version strings are rewritten, in place: no reformatting, no cargo needed (the Version
 * workflow has no Rust toolchain set up).
 *
 *   node scripts/sync-versions.mjs           # write
 *   node scripts/sync-versions.mjs --check   # fail if anything differs (part of `pnpm check`)
 */
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const CHECK = process.argv.includes("--check");
const read = (file) => readFileSync(join(root, file), "utf8");

const version = JSON.parse(read("packages/core/package.json")).version;
if (typeof version !== "string" || !/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error(`packages/core/package.json: unexpected version ${JSON.stringify(version)}`);
  process.exit(1);
}

/** A package.json with its top-level version set (the first `"version"` at the first indent). */
function packageJson(file, text) {
  const next = text.replace(/^( {2}"version": ")[^"]*(")/m, `$1${version}$2`);
  if (JSON.parse(next).version !== version) throw new Error(`${file}: no top-level "version" field to set`);
  return next;
}

/** Cargo.toml with `[workspace.package]`'s version set. */
function cargoToml(file, text) {
  let found = false;
  const next = text.replace(/(^\[workspace\.package\]\n(?:(?!\[).*\n)*?version = ")[^"]*(")/m, (_, before, after) => {
    found = true;
    return `${before}${version}${after}`;
  });
  if (!found) throw new Error(`${file}: no version under [workspace.package]`);
  return next;
}

/** The workspace's crates that take the workspace version (`version.workspace = true`). */
function workspaceCrates() {
  const members = /^members = \[([^\]]*)\]/m.exec(read("Cargo.toml"));
  if (!members) throw new Error("Cargo.toml: no workspace members");
  const names = [];
  for (const [, dir] of members[1].matchAll(/"([^"]+)"/g)) {
    const manifest = read(`${dir}/Cargo.toml`);
    const name = /^name = "([^"]+)"/m.exec(manifest);
    if (!name) throw new Error(`${dir}/Cargo.toml: no package name`);
    if (/^version\.workspace = true$/m.test(manifest)) names.push(name[1]);
  }
  if (names.length === 0) throw new Error("Cargo.toml: no crate inherits the workspace version");
  return names;
}

/** Cargo.lock with those crates' entries set (path crates: an entry with no `source`). */
function cargoLock(file, text) {
  const crates = workspaceCrates();
  const seen = new Set();
  const next = text.replace(/(^\[\[package\]\]\nname = "([^"]+)"\nversion = ")[^"]*("\n)(?!source = )/gm, (entry, before, name, after) => {
    if (!crates.includes(name)) return entry;
    seen.add(name);
    return `${before}${version}${after}`;
  });
  const missing = crates.filter((name) => !seen.has(name));
  if (missing.length > 0) throw new Error(`${file}: no entry for ${missing.join(", ")}`);
  return next;
}

/** A SKILL.md with its frontmatter's `library_version` set (TanStack Intent's `metadata.library_version`). */
function skill(file, text) {
  const end = text.indexOf("\n---", 4);
  if (!text.startsWith("---\n") || end === -1) throw new Error(`${file}: no YAML frontmatter`);
  const field = /^(\s*library_version:\s*)"?[^"\n]*"?$/m;
  if (!field.test(text.slice(0, end))) throw new Error(`${file}: no metadata.library_version in the frontmatter`);
  return text.slice(0, end).replace(field, `$1"${version}"`) + text.slice(end);
}

const FILES = [
  ["package.json", packageJson],
  ["Cargo.toml", cargoToml],
  ["Cargo.lock", cargoLock],
  ["packages/core/skills/books3d/SKILL.md", skill],
];

const stale = [];
for (const [file, set] of FILES) {
  const text = read(file);
  const next = set(file, text);
  if (next === text) continue;
  stale.push(file);
  if (!CHECK) writeFileSync(join(root, file), next);
}

if (stale.length === 0) {
  console.log(`Versions in sync: ${version}`);
} else if (CHECK) {
  console.error(`Not at @books3d/core's version (${version}): ${stale.join(", ")}. Run \`node scripts/sync-versions.mjs\`.`);
  process.exit(1);
} else {
  console.log(`Set to ${version}: ${stale.join(", ")}`);
}
