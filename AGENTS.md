# AGENTS.md

Guidelines for anyone (people and coding agents) working on R(ust)PG: a Rust isometric RPG
engine (`crates/engine`), the game runner (`crates/game`) and the editor (`crates/studio`, the
binary `rustpg-editor`, over `crates/editor-core`; the asset library, packs and exports are
`crates/content`).

## Branching concept

One long-lived branch, `master`, which holds only what was playtested. A version's features are
collected on `develop`: each is built on a short-lived branch and merged into `develop` without a
pull request (so without a CI run of its own, after the checks below passed locally). When
everything the roadmap plans for the version is on `develop`, the maintainer playtests it; then
`develop` goes into `master` by ONE pull request, where CI runs, and is deleted; the next
version's `develop` is created from `master` again. A release is a pull request too; merging it
tags and publishes the version. So CI runs once for a version's features and once for its release
(decided on 2026-12-07, to make CI lighter).

```
feature/<name>, bugfix/<name>   o---o   o---o
                               /     \ /     \      (merged locally, no pull request)
develop                    ---o-------o-------o---o
                             /                     \ PR (playtested)
master         ---o---------o-----------------------o-------o---
                                                     \     / PR   tag v0.2.0
release/0.2.0                                         o---o
```

| Branch | Created from | Pull request into | Purpose |
|---|---|---|---|
| `master` | – | – | The trunk: everything finished. Always builds and passes CI. Releases are its tagged commits (`vX.Y.Z`). |
| `develop` | `master` | `master` | The features and fixes of the version being built. Pushed to GitHub without a pull request until the version is complete and playtested; deleted after its merge, created again for the next version. |
| `feature/<name>` | `develop` | `develop` (a local merge commit) | One feature, e.g. `feature/quest-journal`. |
| `bugfix/<name>` | `develop`, or `master` when urgent | `develop` (local merge), or `master` by pull request | One fix, e.g. `bugfix/gate-spawn`; an urgent one goes straight into `master`, is followed by a patch release, and `master` is then merged into `develop`. |
| `release/X.Y.Z` | `master` | `master` | Prepares a release: version bump, CHANGELOG section, small fixes found while preparing it. No new features. Merging it publishes the release. |
| `dependabot/*` | – | `master` | Dependency updates opened by Dependabot. |

Note: this repository's main branch is called `master` (not `main`). Until 0.18.2 it used
git-flow with a permanent `develop` branch, hotfix branches and back-merge pull requests; from
0.18.2 to 0.39 every feature went into `master` by its own pull request (GitHub Flow). Today's
`develop` lives for one version and nothing is merged back into it except `master` itself (an
urgent fix, a Dependabot update).

While a version is being collected, one CI run in between is worth its minutes: open the pull
request `develop` -> `master` as a draft once (about half way, or before the playtest), so what
only CI's machine shows (Ubuntu 22.04, its software renderer comparing the kept pictures, the
pinned toolchain) is found before the end.

One long-lived branch was agreed once: `feature/studio` (2026-11-26 to 2026-11-30), the rewrite of
the editor and of the engine's platform layer (*The Studio*, released as 0.36.0-alpha.1; see
`Documentation/architecture.md`), with a draft pull
request open from its first push so CI ran on every push. It merged into `master` once; branches
are short-lived again.

A second one was agreed on 2026-12-06: `feature/three-dimensions`, the world drawn as a 3D scene
(0.39.0, *In three dimensions*). Its parts (`3d-scene`, `3d-figures`, `3d-ground`, `3d-light`,
the picture props as models, `3d-cleanup`) were commits on that one branch, not pull requests of
their own; work that wasn't part of it went into `master` by its own short-lived branches
meanwhile. It merged into `master` once (pull request #419, 2026-12-06); branches are short-lived
again.

### Rules

1. **`master` is protected** (a GitHub ruleset, for everyone including admins): no direct pushes,
   no force pushes, no deletion. Changes arrive by **pull request** only, merged with a **merge
   commit** (squash and rebase merges are disabled) once the required CI checks pass and the
   branch is up to date. No review is required (one developer).
2. **CI decides which branch may go in** (`cargo xtask check-branch`, the *Branch policy*
   check): `master` takes `develop`, `release/X.Y.Z` and `dependabot/*`, and a `feature/*` or
   `bugfix/*` that can't wait for the version (an urgent fix, a change to CI itself).
3. Keep a branch focused on one topic. A feature or fix is merged into `develop` with a merge
   commit (`git merge --no-ff`) once the *Checks before merging* passed locally, and its branch is
   deleted; GitHub deletes `develop` after its merge into `master`.
4. **Releases** are cut on demand from `master`. Before one, run `python3 scripts/art/kit/build.py --check` (the figure kit still
   builds the files it ships, about half an hour; CI can't, it has no Blender). The branch name carries the version, and CI
   (*Version* check, `cargo xtask check-version`) refuses the pull request unless the version is
   valid SemVer, above the latest release, equal to `[workspace.package] version` in
   `Cargo.toml`, has a `## X.Y.Z — date` section in CHANGELOG.md and no `## Unreleased` is left.
   A patch release (fixes only) is an ordinary `release/X.Y.Z` that raises PATCH.
5. **Merging a release pull request publishes it** (`.github/workflows/release.yml`, which runs on
   every push to master and acts only when the version in `Cargo.toml` has no tag yet): it takes
   the R(ust)PG AppImage, Flatpak, Windows zip and macOS app that CI built for the merged pull
   request (master only takes up-to-date branches, so the merge commit has exactly that tree; it
   builds them again only when they can't be found, e.g. expired), tags the merge commit
   `vX.Y.Z` and publishes a GitHub Release (notes = the CHANGELOG section, with the packages and
   SHA256SUMS). There is nothing to merge back.
6. Push and open pull requests only when asked to; merge only when asked to. `develop` goes into
   `master` only after the maintainer has playtested it and said so.
7. Before starting work, check which branch is checked out (`git branch --show-current`) and
   that the working tree is clean. If the current branch is `master` or `develop`, create a
   branch first (from `develop`; when there is none, create `develop` from an up-to-date `master`
   and push it).

### Versions: Semantic Versioning 2.0

Versions are `MAJOR.MINOR.PATCH` ([semver.org](https://semver.org)), in `[workspace.package]
version` of the root `Cargo.toml`, tagged `vX.Y.Z`:

- **MAJOR** — incompatible changes: projects, maps, definitions or save games of the previous
  version no longer load (the compatibility rules below make this rare), or a script API is
  removed or changes meaning.
- **MINOR** — new features (the usual release); backwards compatible.
- **PATCH** — fixes only.
- **Pre-releases** `X.Y.Z-rc.N` are allowed (`release/0.3.0-rc.1`); GitHub marks them as
  pre-releases. Build metadata (`+…`) is not used.
- While MAJOR is 0, MINOR releases may still contain breaking changes; say so in the CHANGELOG.

### Commands

```sh
# Start a feature or bugfix
git fetch && git checkout develop && git pull --ff-only   # (no develop yet: git checkout -b develop origin/master && git push -u origin develop)
git checkout -b feature/<name>               # or bugfix/<name>
# ... commit, run the checks before merging, then
git checkout develop && git merge --no-ff feature/<name> && git push
git branch -d feature/<name>

# A version's features are complete and playtested: develop goes into master
gh pr create --base master --head develop --title "<version name>" --fill
gh pr checks --watch                         # wait for CI
gh pr merge --merge                          # GitHub deletes develop
git checkout master && git pull --ff-only && git fetch --prune

# Cut a release (MINOR for features, PATCH for fixes only)
git checkout master && git pull --ff-only
git checkout -b release/0.2.0
#   set [workspace.package] version = "0.2.0" in Cargo.toml (cargo build updates Cargo.lock),
#   rename "## Unreleased" in CHANGELOG.md to "## 0.2.0 — YYYY-MM-DD", update "Current version" in README.md
git commit -am "R(ust)PG 0.2.0"
git push -u origin release/0.2.0
gh pr create --base master --title "R(ust)PG 0.2.0" --fill
gh pr merge --merge                          # after CI: the Release workflow tags and publishes
```

## Continuous integration

`.github/workflows/ci.yml` runs on every pull request into `master` and on pushes to `master`
(Ubuntu 22.04, so the binaries need only glibc ≤ 2.35). *Build, lint, test* and *Runtime smoke*
only report success, without running, on a push to `master` whose tree is the merged pull
request's (that pull request tested it) and on a pull request that changes only documents no check
reads (`ROADMAP.md`, `AGENTS.md`, `CLAUDE.md`, the root `README.md`,
the issue and pull request templates; the manual, `Documentation/architecture.md`, `CHANGELOG.md`
and the workflows are read by tests, so they are checked): `scripts/ci/needed.sh` decides. Such a
push to `master` still compiles (without testing) when `master` has no cache for its `Cargo.lock`
yet: caches of a pull request are its own, `master`'s are read by every branch, so new branches,
Dependabot's updates and release branches start warm. A newer push to a pull request cancels its
running checks. Every job uses the Rust version pinned in
`rust-toolchain.toml` (also `rust-version` in `Cargo.toml` and the `toolchain:` inputs of the
workflows; an xtask test keeps them equal), so a new stable release never breaks a pull request
by surprise: bump the three together in a `feature/` branch. Its jobs are the required checks
(a skipped job counts as passed):

| Check | What it does | Runs for |
|---|---|---|
| *Branch policy* | `cargo xtask check-branch HEAD BASE` (seconds: xtask without the engine) | every PR (required) |
| *Build, lint, test* | `cargo clippy --all-targets --all-features -D warnings`, the binaries and examples (`cargo build --workspace --bins --examples`, uploaded for *Runtime smoke*), `cargo test` (workspace without the editor, `--locked`; the repository's dev profile without debug info: the dependencies, optimized, come from the cache; the tests that start a game are one binary, `play`, each test in a process of its own: CI runs only those named in `scripts/ci/play-tests.txt` (`scripts/ci/engine-tests.sh`, two at a time: `RUSTPG_PLAY_TESTS=2`; the 77 of 2026-12-14 took 75 minutes on its software renderer, and all run in the *Checks before merging*)) and the editor's tests each in a process of its own (`scripts/ci/editor-tests.sh`): on the software renderer a texture is main memory, and four games at once or all the editor's tests in one process pass the runner's 16 GB (2026-12-14), and clippy of the game for Windows (`--target x86_64-pc-windows-gnu -p rustpg-game`, no linking) | every PR (required) |
| *Runtime smoke* | `scripts/ci/smoke.sh` on the binaries *Build, lint, test* built (it compiles nothing; it runs after that job, also when a test there failed): the game and the editor on a copy of the example project under Xvfb (four starts of the game, 15 PASS lines: the title and a clean quit; a map, the clock and how long loading takes, one start; an old save loaded, a map change with its autosave and a quick save, one start; a fight; a game built by an agent client through the editor's agent server without a window and that server's other tools walked on it (one editor for both), the editor in a window opening a map) | every PR (advisory) |
| *Version* | `cargo xtask check-version BRANCH` | release PRs (required) |
| *Release builds* | `builds.yml`, all at the same time: macOS editor + game per architecture (two `macos-latest` jobs), Linux editor + game + the packaging tool (`xtask` with `dist`), Windows editor + game (MinGW-w64) | release PRs, manual runs |
| *Packages* | assembles the release builds without compiling: universal macOS binaries (`llvm-lipo`), `xtask dist` (AppImage, Flatpak, Windows zip, unsigned macOS app), the smoke run of the AppImage's game and editor under Xvfb (`scripts/ci/package-smoke.sh`, as on macOS below; plus the editor's home screen, the starter pack and the downloads' contents), downloads as artifact (kept 30 days: the release publishes them) | release PRs (required) |
| *Windows* | clippy and tests on `windows-latest` (MSVC; the runner has no Vulkan device, so the tests that draw are skipped) | release PRs, manual runs |
| *macOS* | clippy for editor and game, the tests of the engine and of `crates/content` (export, signing) on `macos-latest` | release PRs, manual runs |
| *macOS app* | signs the app ad hoc (`codesign --deep`), verifies, zips it (`macos-app.yml`) | release PRs, manual runs |
| *macOS package* | the signed app's zip unpacked on `macos-latest`, `codesign --verify --deep --strict`, then `scripts/ci/package-smoke.sh` on its game (title screen, a map with its picture, a clean exit) and its editor (the agent server drawing a map off screen, the window opening a map, a clean exit), each run with a time limit (the runner's paravirtual Metal device) | release PRs, manual runs (advisory) |

A pull request into `master` (a version on `develop`, or an urgent fix) therefore costs one compile-and-test job (about 8 to 14 minutes with a warm
cache, as fast as the runner is) and the smoke run on its binaries (2 minutes more); the platform and package
builds happen when a release branch asks to enter `master`, and with them the smoke run of the
macOS app on a Mac (*macOS package*: advisory, not in the ruleset, so a runner's hiccup is seen
without blocking the release; `scripts/ci/package-smoke.sh` runs the same checks on a developer
machine: `GAME=… EDITOR=… EXAMPLE=… scripts/ci/package-smoke.sh`). The Windows zip has no smoke
run in CI since 0.42.0 (the game draws with Vulkan only there, and GitHub's Windows runners have no
Vulkan device): it is run under Proton by hand.
To try them earlier, run
*Actions › CI › Run workflow* on the branch (all platform jobs, about 25 minutes: the release
builds start without a cache), or *Actions ›
Release › Run workflow* (builds the downloads as artifacts, or with *from_commit* = a release
pull request's head commit fetches and checks that pull request's packages; it never tags or
publishes).

Dependabot opens monthly grouped updates (cargo, GitHub Actions) against `master`; egui and the
crates built on it (eframe, egui_dock, egui_kittest) come in one group pull request of their own;
wgpu and winit get only patch updates (the engine draws on egui-wgpu's device) and move
with egui by hand.

`cargo xtask` (crates/xtask) runs the same tasks locally: `check-version BRANCH`,
`check-branch HEAD BASE`, `fill-example [--list]`, `release-notes X.Y.Z` (no engine: builds in seconds), and
`cargo xtask-dist [--out DIR]` (xtask with the `dist` feature; needs `cargo build --release`
first; refuses binaries that need glibc > 2.35).

## Checks before merging

CI runs them only on pull requests into `master` (once for a version, on `develop`): run them locally before merging a branch into `develop`, they are its only check:

```sh
cargo build --workspace                      # also rebuilds rustpg-game for editor play-tests
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --target x86_64-pc-windows-gnu -p rustpg-game -- -D warnings   # the game for Windows
cargo test --workspace                       # every test, all the play tests too: CI runs only those of scripts/ci/play-tests.txt
```

- `example_project/` and the editor's starter asset library (`assets/starter_library/`)
  are plain files, edited with the editor (or through its AI agent server). An asset the example
  gains or changes goes to the starter library too (*Send to library*, or `library_send` with
  `replace`); the models, pictures and sounds both have are in git only once, in the library, and are put into the example from the
  list `example_project/.gitignore` (by the game, the editor, the tests and the scripts themselves, or `cargo xtask fill-example`;
  `--list` writes the list again: test `the_example_lists_what_it_has_from_the_starter_library`); the tests check that both agree (`starter_library_has_every_example_asset` and `starter_library_is_consistent` in `crates/editor-core/tests/content.rs`) and that the German translation is complete.
  Never delete or commit `example_project/saves/` (it is ignored; it may hold the user's saves).
- Build the game in release mode (`cargo build --release --workspace`) before testing
  the editor's *Publishing* page or `cargo xtask-dist`.

## Commit messages

- A short summary line, then a blank line and bullet points for the notable changes.
- Release commits on release branches: `R(ust)PG <version>`.

## Project notes

- **Content first.** New features, fixes and workflows are built with the engine's own tools
  (events, Rhai scripts, definitions, structures, assets) and land in the editor's starter asset
  library, and in the example project when they should be seen in play. The Rust code changes only
  when the engine can't do it, and only after the maintainer agreed to the proposed (small,
  generic) addition. CLAUDE.md (*Content route*) describes the workflow.
- Compatibility is not kept until 1.0.0 (the maintainer's decision of 2026-12-01; ROADMAP.md,
  *Compatibility until 1.0.0*): formats, settings and looks may change freely, and what stops
  loading is a **Breaking:** line in the CHANGELOG. What costs nothing is still done: append new
  enum variants at the end, and give new fields `#[serde(default)]`. From 1.0.0 on every
  format change comes with a migration. `crates/engine/tests/fixtures/`
  holds files that the tests load; they are changed or removed only with the maintainer's word. Everything a
  version before 0.45.0 wrote (projects, maps, saves, packs) is refused with one message naming 0.45.0.
- A tile is always 32 world pixels (`project::TILE_SIZE`); the screen shows it at the view's scale, which follows
  the window's size (0.37: no longer a fixed number of screen pixels).
- Features are verified end to end with scripted runs: `RUSTPG_AUTOPLAY` for the game and
  `RUSTPG_STUDIO_SCRIPT` for the editor (see `crates/game/src/words.rs` and
  `crates/studio/src/words.rs` for the commands), plus screenshots. Run destructive tests on a
  copy of `example_project`, and set `RUSTPG_EDITOR_CONFIG` / `RUSTPG_LIBRARY` to scratch folders
  so the user's recent-projects list and asset library are not touched.
