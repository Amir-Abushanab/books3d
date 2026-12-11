# Deploying

- [CI](#ci)
- [Book Studio on GitHub Pages](#book-studio-on-github-pages)
- [Publish the package to npm](#publish-the-package-to-npm)
- [One-time setup](#one-time-setup)
- [Retrying a failed publish](#retrying-a-failed-publish)

## CI

Four workflows. None needs a stored secret: publishing to npm and deploying to Pages both authenticate over OIDC, and the Version PR is opened with the workflow's own token.

[`.github/workflows/ci.yml`](.github/workflows/ci.yml), on every push and pull request to `main`, and by hand:

| Job | What it runs |
| --- | --- |
| `rust` | `scripts/check-rust.sh --online`: rustfmt, taplo, typos, the crates' layering, cargo shear, cargo deny with the RustSec advisories, `cargo test` and clippy over the workspace |
| `web` | clippy for wasm32 (both feature sets), then `crates/books3d-web/build-web.sh`, which fails over the size budgets. Uploads both builds as the **`engine-wasm`** artifact (`packages/core/wasm/pkg` and `pkg-webgl`, gitignored), kept 14 days |
| `typescript` | with that artifact: `pnpm check` (oxfmt `--check`, oxlint, typecheck, knip, dependency-cruiser, the Rust crates' notices, one version across the workspace, the agent skill the package ships, unit tests), `pnpm -r build`, `pnpm pack:check` (what `@books3d/core` would ship; nothing is published) |
| `changeset` | pull requests only: `changeset status --since` the base branch. A **warning**, never a failure, when the package changed without a changeset |

[`.github/workflows/pages.yml`](.github/workflows/pages.yml), on every push to `main` and by hand: Book Studio to GitHub Pages ([below](#book-studio-on-github-pages)).

[`.github/workflows/version.yml`](.github/workflows/version.yml) and [`.github/workflows/release.yml`](.github/workflows/release.yml) version and publish the package ([below](#publish-the-package-to-npm)).

## Book Studio on GitHub Pages

`pages.yml` builds the wasm, `@books3d/core` and Book Studio with CI's toolchain (`.github/actions/wasm-toolchain`) for the site's path, and deploys `apps/studio/dist` with the Pages actions. It needs Pages turned on once ([One-time setup](#one-time-setup)). Until then its run fails at `configure-pages`, and nothing else depends on it.

Hosting it elsewhere, and `STUDIO_BASE`: the README's [Hosting](README.md#hosting) section.

## Publish the package to npm

`@books3d/core` is the one published package. It is versioned with [Changesets](https://github.com/changesets/changesets) and published from CI with npm **trusted publishing** (OIDC, with provenance; no npm token is stored). The whole workspace carries its version: the root and Book Studio's `package.json`, the Cargo workspace, `Cargo.lock` and the agent skill's `library_version` follow it (`scripts/sync-versions.mjs`, and `pnpm check` fails when they differ).

**Day to day.** A pull request that changes the package adds a changeset: `pnpm changeset` (pick the bump, write the summary, commit the `.changeset/*.md`). `pnpm changeset --empty` says a change needs no release. CI's `changeset` job warns when one is missing.

**Version PR** ([`version.yml`](.github/workflows/version.yml), on pushes to `main` under `packages/` or `.changeset/`, or by hand). With changesets pending, `changesets/action` opens or updates the **"chore: version packages"** pull request from the branch `changeset-release/main`. It runs `pnpm run version`: `changeset version` (bumps `packages/core`, writes its `CHANGELOG.md` with links to the pull requests, removes the changesets), then `scripts/sync-versions.mjs` (the same version everywhere else). The run then checks the versioned tree's versions and agent skill (`pnpm check:versions`, `pnpm check:skills`), since CI does not run on this pull request by itself. `scripts/version-pr-guard.sh` keeps the pull request in step with the current `main`: it skips a run whose checkout `main` has moved past, closes a Version PR that bumps nothing `main` lacks, and opens the one the action pushed a branch for but could not open. With no changesets the run does nothing.

**Publish** ([`release.yml`](.github/workflows/release.yml)). Merging the Version PR pushes to `main`. When CI passes on that commit, Release runs (`workflow_run`). Its gate asks npm for the package's versions and goes on only when this commit's version is missing and the package already exists there. The publish job checks out the commit CI tested, downloads that CI run's `engine-wasm` artifact (no Rust build), checks the agent skill once more (`pnpm check:skills`), and runs `changesets/action` with `pnpm release`: `pnpm build:packages`, `pnpm pack:check`, then `scripts/publish-if-needed.mjs`, which publishes the version npm lacks with `pnpm publish --provenance`.

**Every CI publish cuts a GitHub Release.** After the publish script, `changesets/action` pushes the tag (`@books3d/core@x.y.z`, at that commit) and creates a GitHub Release named for the tag, whose notes are that version's entry in `packages/core/CHANGELOG.md` (the changesets' summaries, with links to their pull requests). That is the action's `create-github-releases` input, on by default and left on in `release.yml`; the job's `contents: write` permission is what lets it. The notes come from the changelog, so a release reads as its changesets were written: write each summary as a line a user would want to read. A release made with the workflow's token starts no other workflow.

The same by hand:

```sh
pnpm changeset          # write a changeset
pnpm run version        # changeset version, then the same version across the workspace
pnpm build:wasm         # the engine's two builds, if packages/core/wasm/pkg* is missing or stale
pnpm release            # build:packages + pack:check + scripts/publish-if-needed.mjs
```

`node scripts/publish-if-needed.mjs --dry-run` lists what `pnpm release` would publish. It reads npm and publishes nothing. The package's `prepack` copies `LICENSE` and `THIRD_PARTY_NOTICES.md` into it, so `pnpm pack` and `pnpm publish` always ship them.

## One-time setup

### GitHub

In the repository's Settings:

1. **Actions, General, Workflow permissions**: tick **"Allow GitHub Actions to create and approve pull requests"**. The Version workflow opens its pull request with `GITHUB_TOKEN`. The workflows set their own permissions, so the default can stay read-only.
2. **Pages, Build and deployment**: set **Source** to **GitHub Actions**, for `pages.yml`. Pages on the free plan needs the repository to be public.
3. Optional, **branch protection** (or a ruleset) on `main`: require pull requests and the status checks `Rust (fmt, layering, deny, clippy, tests)`, `Web builds (wasm)` and `TypeScript (check, build, pack)`. Don't require `Changeset` (it only warns). If a ruleset restricts tag creation, let GitHub Actions create `@books3d/*` tags.

A pull request opened with `GITHUB_TOKEN` starts no workflows, so **CI does not run on the Version PR by itself**. Close and reopen it yourself to run CI on it. With required checks you have to. Without them it can be merged as it is: CI runs on the merge commit, and Release waits for that run.

### The first release

Done: `@books3d/core@0.1.0` went to npm from a laptop on 2026-12-11, and its GitHub Release was cut by hand. This is the record of it, and what a new package in the scope would need.

npm cannot do a package's first publish over OIDC, so the first one goes from a laptop. Until then Release's gate notes that the package isn't on npm and skips, and its runs stay green.

1. On npmjs.com, create the **`books3d`** organization (the `@books3d` scope) if it doesn't exist, and enable 2FA on your account.
2. Push `main` and let CI pass on it.
3. On your machine, at that commit, with a clean tree:

   ```sh
   pnpm install
   pnpm build:wasm                    # or CI's builds for this commit, below
   npm login
   pnpm release                       # builds, checks the tarball, publishes @books3d/core@0.1.0
   git push origin "@books3d/core@0.1.0"   # the tag it created
   ```

   To publish the wasm CI built instead of building it: `rm -rf packages/core/wasm/pkg packages/core/wasm/pkg-webgl`, then `gh run download <CI run id> -n engine-wasm -D packages/core/wasm`.

   A brand-new package does not show its version at once: npm first shows a placeholder, `0.0.0-stage`, and the real version appears several minutes later. Wait for it before going on.

   A laptop publish has no provenance, and no GitHub Release is cut for it. Cut one by hand: `gh release create "@books3d/core@0.1.0" --verify-tag --notes "First release."`

4. Add the package's **Trusted Publisher**, from a terminal (npm 11.15 or later, logged in, 2FA on):

   ```sh
   npm trust github @books3d/core --file release.yml --repo Amir-Abushanab/books3d --allow-publish
   ```

   Give the command as written, `--allow-publish` included. Or on npmjs.com: the package's Settings, **Trusted Publisher**, GitHub Actions, with owner `Amir-Abushanab`, repository `books3d`, workflow filename **`release.yml`** and no environment. Then, under Publishing access, you can require 2FA and disallow tokens: CI publishes over OIDC.

   **A new trust configuration expires unless CI completes a publish with it within two days.** So follow the first release with one from CI soon: merge a changeset, then the Version PR. If it has expired, run the command again.

After that every merged Version PR publishes from CI. If OIDC publishing misbehaves, `release.yml` has a commented `NODE_AUTH_TOKEN` fallback (a granular npm token as the `NPM_TOKEN` secret).

## Retrying a failed publish

Open the failed Release run and choose **Re-run failed jobs**. It publishes the same commit with the same `engine-wasm` artifact (kept 14 days), and `scripts/publish-if-needed.mjs` publishes only what npm still lacks:

- The publish never reached npm (a registry or OIDC error): the re-run publishes it, then tags and cuts the Release.
- The version reached npm but the run died before the tag was pushed: the re-run finds it on npm, restores the tag at that commit and cuts the Release. Use "Re-run failed jobs", not "Re-run all jobs": the gate would see the version on npm and skip the publish job, and the tag with it.

After 14 days the artifact is gone. Re-run CI's run for that commit instead: it rebuilds the artifact, and Release runs again when it passes. A version already on npm then needs its tag by hand: `git tag -m "@books3d/core@x.y.z" "@books3d/core@x.y.z" <commit>`, `git push origin "@books3d/core@x.y.z"`, then `gh release create`.
