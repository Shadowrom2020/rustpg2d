# R(ust)PG roadmap

Planned features of R(ust)PG, grouped into themed releases, with the design decisions and the
code hook points already worked out so that a session can start an item without re-exploring the
codebase. What is shipped is in [CHANGELOG.md](CHANGELOG.md); the rules for branches, versions
and releases are in [AGENTS.md](AGENTS.md); coding and verification rules in [CLAUDE.md](CLAUDE.md).

Status marks: `[ ]` open · `[~] feature/<branch>` in progress · `[x]` done, waiting for the release.
Shipped versions are not listed here: CHANGELOG.md is their record.

## Compatibility until 1.0.0

The user's policy (2026-12-01, replacing that of 2026-11-16): **until 1.0.0 compatibility is not
kept.** Every release before 1.0.0 may change or replace formats, settings, looks and script
functions freely.

- **Build the feature the simplest way.** Old looks and settings are replaced, not kept beside
  the new ones; no dead fields, no two ways of storing one thing, no converters written for the
  sake of older projects. Older project, map and save files may stop loading where that makes an
  item easier and faster to build.
- **What is free is still done:** a new field with a serde default and a new enum variant
  appended at the end cost nothing and keep the example, the starter library and the tests'
  files loading; that is convenience, not a promise.
- **Said, not hidden:** what stops loading or changes meaning goes on a **Breaking:** line in the
  release's CHANGELOG section. The files of older versions in `crates/engine/tests/fixtures/`
  are changed or removed only with the user's word.
- **The user's own data** is never changed without a backup, whatever the formats do (CLAUDE.md).
- **From 1.0.0 on, compatibility is a hard rule** (see the *1.0.0* section):
  - everything made with any 1.x release loads in later 1.x releases;
  - every format change comes with a migration step;
  - script functions are deprecated rather than removed until 2.0.
  The formats are reviewed and frozen in 1.0.0's *Format review and the migration chain*; what a
  creator made with the last 0.x release is what 1.0.0 opens.

## How to work from this roadmap

Instructions for every session (people and coding agents) that implements roadmap items:

1. **Pick the item.** Unless the user names one, take the first open item of the lowest
   unreleased version, in the order listed (later items build on earlier ones). Read its whole
   block: *Goal*, *Design* (defaults are decided; keep them unless the user says otherwise),
   *Engine* (none, or the agreed engine addition), *Touch points*, *Example*, *Verify*. Line numbers are not given on purpose: find the named
   functions and structs with grep, they move.
2. **Content or engine?** Plan the item as content first (CLAUDE.md, *Content route*): events,
   scripts, definitions, structures and assets in the starter library and the example project.
   When an engine addition is unavoidable, propose the smallest generic one to the user and wait
   for the go-ahead before changing Rust code. Record the outcome in the item's *Engine* line:
   "none (content)" or the agreed addition and why.
3. **Branch.** `git checkout master && git pull --ff-only && git checkout -b feature/<item-slug>`
   (the slug is given in the item's heading). One item per branch; a release's items are
   separate pull requests into `master`.
4. **Mark it.** Change the item's mark to `[~] feature/<slug>` in the first commit of the branch
   and to `[x]` (version left empty until the release) in the last one. Keep the *Design* block
   true: if the implementation deviates, edit the block so the roadmap matches the code.
5. **Compatibility** follows *Compatibility until 1.0.0* below: until 1.0.0 it is not kept (the
   user, 2026-12-01). What costs nothing is still done, as in CLAUDE.md's
   rules: new `Action`, `Cond`, `TriggerOn`, `ZoneKind`, `OnUnlock` variants are appended; new
   fields get `#[serde(default)]`; new map object fields go into the RON `Meta` of `map/io.rs`;
   save games (`WorldState`) and definitions of every released version still load. Add a test
   that parses an old RON without the new fields when you add fields to `WorldState` or a
   definition. A break is only made when the policy allows it and the user agreed to it.
6. **A feature is done when** it works in the running binaries, its assets are in the starter
   library (and the example project when it shows it), is covered by the scripted checks in
   *Verify* (autoplay / editor script + screenshots, on a scratch copy of the example project),
   has tests where engine logic changed, is documented
   (the manual in `Documentation/manual/`, its `08-scripting.md` for every script function,
   the editor's `API` table, CHANGELOG *Unreleased*), and `cargo build / clippy -D warnings / test --workspace`
   pass. The example project (`example_project/`, edited with the editor or its AI agent
   server) shows the feature: add new entities instead of recreating existing ones, so uids
   stay stable.
7. **Commit, push and open pull requests only when the user asks.** When all items of a
   version are `[x]` (or the user decides to ship early), cut `release/X.Y.Z` as described in
   AGENTS.md and remove the version's section from this file (its design notes live on in the
   CHANGELOG and the code).
8. **Changing the roadmap** is fine: reorder, move items between versions, split or merge
   them, add new ideas to *Backlog*. Keep every item's block in the same shape. Don't delete
   design notes of open items; replace them.
9. **Record what you decided.** When the implementation deviates from the *Design* block, add
   a *Decided while building* paragraph to the item (before *Touch points*) instead of
   rewriting the design; later items and the release notes rely on it. The *Verify* block
   lists what was actually checked; say in the report what was compile-checked only (e.g.
   editor fields below the visible area, which the editor script cannot scroll to).
10. **Scripted checks that hold up.** Park the autoplay mouse before navigating menus
   (`drag 2 2 2 2` as the first command), or the real pointer over the test window changes
   the selection. Start from a crafted `saves/quick.ron` (`press f9`) to skip arrival
   cut-scenes; a pending dialog blocks autosaves and queued actions (`press e` twice). Add a
   `status()` field for every new state (`attacking=`, `shake=`, `sneak=`, …) rather than
   reading screenshots for it; use screenshots for looks. Never delete with a relative path
   after `cd`; use a fresh scratch folder instead.
11. **Dependencies and packages.** A new crate that links a system library (as gilrs did libudev until 0.40.0)
    means: the CI apt lines (`ci.yml`, `release.yml`), the README's build prerequisites, a
    check that the release game still needs glibc ≤ 2.35 (`objdump -T target/release/
    rustpg2d-game | grep GLIBC_`), the Debian 12 container (`ldd`), and the Flatpak permissions
    (`--device`, `--socket`) in `editor-core/src/package.rs` and `xtask/src/dist.rs`.
12. **Example content.** `example_project/` and the starter library
    (`assets/starter_library/`) are plain files: edit them with the editor or its AI
    agent server (CLAUDE.md, *Example content*), send new or changed example assets to the
    starter library (`library_send` with `replace`, plus `drop_script_triggers` for assets whose
    triggers run the example's story scripts; the library set to that folder) and commit both together; existing entities keep their uids; give new example
    characters their own ids; never touch `example_project/saves/`.
13. **Branches that touch the same files.** Start the second item's branch from the first one
    (as *Save thumbnails* did from *Screen shake*, both in `menu.rs`), open the pull requests
    in that order, and say so in the pull request text. One pull request per item.
14. **Documentation per item**, all before the report: the manual chapter of the area
    (`Documentation/manual/`; controls in `15-players-guide.md`, events in `07-events.md`),
    a README highlight for notable features, `08-scripting.md` for every script function (a test
    fails otherwise), the editor's `API` table, CHANGELOG under the matching `###` heading of
    *Unreleased* (Gameplay, Editor, Fixes, Documentation, Maintenance), the roadmap mark.
15. **CI hiccups.** A job that fails within a minute with a download timeout
    (`static.rust-lang.org`) is the runner's network: `gh run rerun <id> --failed`.
16. **Cutting a release.** `release/X.Y.Z` from master: version in `Cargo.toml` (the build
    updates `Cargo.lock`), `## Unreleased` → `## X.Y.Z — date`, README *Current version*,
    the version's roadmap section removed from this file (the CHANGELOG is its record),
    `starter_history.ron` current (`cargo run -p rustpg2d-editor-core --example starter_history`; the
    tests fail otherwise), `cargo xtask check-version release/X.Y.Z`, pull request into master, merge after the
    checks: the Release workflow tags and publishes it.

## The road to 1.0.0

The order weighs how many creators each step unlocks against its size:

1. **Text and looks:** whether a game can be made for a market at all.
2. **Commands and plugins:** the event commands and plugins creators expect.
3. **The SRD 5.1 ruleset:** the rules of the tabletop's open reference document, with turn-based
   combat, classes and spells, instead of yet another JRPG maker (the user's decision, 2026-11-16).
4. **Content:** one content release, right after the rules (moved before *Reach* on 2026-11-20).
5. **Reach:** editor comfort, then the editor rewritten on a new foundation (*The Studio*, the
   user's request of 2026-11-26) and what testing it by hand turned up (*Finishing touches*),
   then the project made easier, faster and less fragile (*Solid ground*, the user's request of
   2026-11-30), a new look (painted and realistic instead of pixel art, the user's decision of
   2026-12-01) and a world to explore (corpses, a world map, round ground), then the world drawn in three dimensions with the isometric look kept, finer shapes, a world more beautiful (water with depth, interiors with four walls, people who work and sit believably, figures made from base meshes, the harbour as a port town: 0.39.0 to 0.41.0, built and waiting for their release with 0.42.0, the user's requests of 2026-12-04 to 2026-12-08), then the engine itself made faster and tidier now that the browser no longer holds it back (*Engine optimization*, 0.42.0: threads, refactorings, the ideas gathered there; the user's request of 2026-12-10), then ground that rises and falls (*More depth to the world*, 0.43.0: mountains, dunes, ridges and ravines, waterfalls and glaciers, rocks and hills to climb; the user's request of 2026-12-14), then a way in for new creators,
   then the platforms
   (*Shipping*: Steam and signed downloads, just before 1.0.0; mouse and keyboard only, no
   controllers, touch or phones: the user's decisions of 2026-11-23 and 2026-12-01).
6. **1.0.0:** the formats freeze.

Behind us: everything up to *A world more beautiful*, all but the last released as pre-releases
(`v0.35.0-alpha.1`, *A New View*: the isometric view and visual scripts; `v0.36.0-alpha.1`, *The
Studio*: the new editor and platform layer; `v0.36.1-alpha.1`, *Finishing touches*: what testing
the Studio by hand turned up; `v0.36.2-alpha.1`, *Solid ground*: loading, scaling, memory, the
weak spots, dark rooms and lit windows; `v0.37.0-alpha.1`, *A new look*: the smooth renderer, the
world's painted art, finer voxel figures, the painted interface, maps and the journal on
parchment; `v0.38.0-alpha.1`, *A world to explore*: lootable corpses, world maps with travel,
encounters and vehicles, plugin keys, round ground), and built since, on `develop` and not yet released:
0.39.0, 0.40.0 and 0.41.0 (*In three dimensions*, *Finer shapes*, *A world more beautiful*: the world drawn in three
dimensions, round buildings, figures made from base meshes with three builds, water with depth and reflections, people
who work and sit believably, interiors with four walls and their own light, the harbour as the port town Brindle Cove,
controllers gone, the web game gone and the new name R(ust)PG). **Their release waits until 0.42.0 is done** (the
user, 2026-12-14: "postpone the release until after 0.42.0 We'll fix the CI there"): the next release is the one of
0.39.0 to 0.42.0 together, and `develop` goes into `master` then. Their record is
[CHANGELOG.md](CHANGELOG.md); how the result works and why, with
what is still open (*Known gaps*), is [Documentation/architecture.md](Documentation/architecture.md);
the notes written while they were built are in git history (`ROADMAP.md` before its clean-ups of
2026-11-30, 2026-12-05, 2026-12-06 and 2026-12-14). Then came *Engine optimization* (`v0.42.0-alpha.1`, 2026-12-18, which carried 0.39.0 to 0.41.0 with it) and *More depth to the world* (`v0.43.0-alpha.1`, 2026-12-21). Next: *A party* (0.44.0).

Each version has a theme, and items may move between versions.

Almost every item below changes the engine. The user agreed to the direction with this roadmap,
and each item's *Engine* line names the addition. When an item starts, confirm its details with
the user in a short plan before changing Rust code (CLAUDE.md, *Content first*). Build whatever
can be content as content: the library and example parts of each item.

## 0.42.0 — Engine optimization

The engine made faster and tidier, now that it is a desktop engine only (the user's request of
2026-12-10: "as we now removed the web version we should plan refactorings and performance
improvements through threading … introduce a new Roadmap item before that: Engine optimization.
There we'll consolidate ideas for improvements to the game engine"; *Learning* and *Shipping*
moved back by one for it). Until 0.41.0 every graphics and threading idea needed a second,
reduced path for the browser; that reason is gone (the web game left in 0.41.0, the device limits
were lifted with it: CHANGELOG, *Unreleased*, and `Documentation/architecture.md` §8, *Known gaps*).

**It carries the release of 0.39.0 to 0.41.0 with it** (the user, 2026-12-14: "postpone the release until after 0.42.0
We'll fix the CI there"). On 2026-12-14 the pull request `develop` into `master` (#429) passed its required checks only at
the second try and in 1 h 47 min (see *CI itself* below); it was not merged. `develop` keeps collecting, 0.42.0 is built on
top of 0.41.0's work there, and one release follows when 0.42.0 is done and playtested.

**This section is a place to gather ideas, not yet a plan.** An idea goes on the list with what
was measured or seen and where; before the release starts the list is weighed with the user
(worth against size and risk), and what is chosen becomes items in the roadmap's usual shape
(*Goal, Design, Engine, Touch points, Verify*). Rules for everything here: measure first
(`RUSTPG_PERF=1`, `scripts/perf/measure.sh`, the stress project of `scripts/perf/stress.py`) and
again after, on a card and on a software renderer; no change of look or behaviour unless the idea
says so; no format change without its own decision; each Rust change confirmed with the user in a
short plan (CLAUDE.md, *Content first*).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] Ideas gathered — to be weighed with the user before 0.42.0 starts

  **The order of work** (the user, 2026-12-15: "let's first do all the performance optimizations. Then the SRD part.
  after that we'll do the rest"): first every speed and memory idea below, a branch each, measured before and after
  (`[perf] mem` / `held` / `held_more`, `scripts/perf/measure.sh`, the stress project and the Wilds; a card and, where it
  counts, the software renderer), with no change of look unless the item says so; then *The rules move to the SRD 5.2*
  (its ten parts); then the rest (water, the art page's examples, the builds' loose ends; the ship's deck went to 0.43.0).
  The performance items, in this order (largest known gain and smallest risk first):
  - [x] *0 Frames off screen capped, models read ahead let go, the memory lines, one editor less in the smoke run*
    (`feature/memory-042`, 2026-12-15).
  - [x] *1 Sounds* (`feature/lazy-sounds`, 2026-12-15): at the start only each file's headers are read; a short WAV is
    decoded when it first plays (0.01 to 0.34 ms for the example's), every Ogg and any WAV above 256 KiB is streamed
    from its bytes (opening one 0.5 to 1.7 ms; decoding one whole took 2 to 57 ms), a streamed sound no longer heard is
    let go; a streamed loop gives the mixer the same frames as a decoded one (a test compares them). Decoded sounds
    189 MB to under 1 MB, streamed 0.5 to 5 MB; RSS at `game_made` 180 to 230 MB lower, the `sounds` loading step 129 to
    185 ms down to 4 to 13 ms; muted, nothing is decoded and no device is opened. Also mended: gapless loops were never
    prepared inside an exported game's `data.pack`. *Not heard by anyone yet:* measured on ALSA's null device
    (`Documentation/dev/hand-tests.md`, *Sound by ear*, has its line). *An idea it leaves:* the gapless loops prepared at
    the start for the five ambiences (13 to 16 MB) could go, since the mixer loops any length.
    *Seen in its checks:* four play tests at once fill this machine's 8 GB card to 7.2 GB (measured with `nvidia-smi`
    during the run), and in three of four runs of the suite one or two tests stopped with "wgpu error: Out of Memory"
    (each passes alone; nothing of the sounds: a game's card side is about 1.8 GB). Until item 2's shared textures bring
    that down, the local checks run three at once (`RUSTPG_PLAY_TESTS=3`).
  - [x] *2 Pictures held once.* **Sheets and ground materials done** (`feature/texture-copies`, 2026-12-15; the plan from
    a study of every reader, `target/texture-copies-study/plan.md`): the game keeps of a sheet only what it reads again
    (the whole picture of the 12 door and window sheets, a 1-bit mask where a prop shows it, else its size:
    `render::keeps`), and a ground material's picture only while a map's atlas is built from it (read again on the atlas
    thread, 24 to 37 ms there, nothing on the main thread); the editor and its Play tab keep theirs. Village at
    `game_made`, debug: `sheets_cpu_mb` 311 to 11, `materials_mb` 169 to 0, RSS 1,532 to 1,048 MB. The card's side is
    unchanged (927 MB of textures). *Measured and not built:* one texture on the card for models sharing a picture
    unchanged would save 41 MB at the start, 59 MB after a second map (117 textures, 105 distinct). *Found:*
    `Models::held`'s `gpu_mb` says 269 MB where the textures with mipmaps and glow are 359 MB.
    **Models' pictures done** (`feature/model-texture-copies`, 2026-12-15): in the game a model without colour features
    gives up its picture once its texture is on the card, and has one texture for every look and body (it made one per
    look); one with features keeps it (42 MB in the village); the editor and its Play tab keep all. Against the same
    build with dropping off (debug): the models' CPU side 484 to 370 MB at the start, 595 to 291 MB back in the village
    after the forest and the harbour; RSS in the harbour 1,646 to 1,321 MB, the peak 1,781 to 1,510 MB. `held` gained
    `pictures_mb`, and `gpu_mb` counts mipmaps and glow (359 MB where it said 269). The play test of spoiled projects
    now waits by time for a map to be entered (its sixty frames were too few once, beside other tests).
    *A new idea it found:* the buildings of every map are built when the game starts, with their pictures and mipmaps,
    and never let go: about 220 MB in the example. Built when their map is entered, that goes.
  - [x] *2b Buildings built with their map* (`feature/buildings-on-demand`, 2026-12-15): a building is a model needed
    like any other (built on the loading threads when a map that shows it is about to be entered, let go with a left
    map's models; a test compares it with the one built at once: vertices, picture and mipmaps the same; the editor
    still builds all). Loading the rest beside the frame now stops past the budget by itself (the buildings had filled
    it at once and hidden that a start in a small map would load every model: 1.1 GB). Debug, the village at the start:
    models' CPU side 370 to 191 MB, the peak 1,421 to 1,198 MB. **The day's memory work together, release build, two
    runs each** (this morning's build with the frame cap against this one; harbour, forest, village): RSS at `game_made`
    1,664 to 1,687 MB down to 735 to 809 MB; in the village after two maps 2,211 to 2,238 down to 1,484 to 1,494 MB; the
    peak 2,329 to 2,342 down to 1,551 to 1,593 MB. *The price:* entering the village takes 699 to 710 ms to be ready
    where it took 561 to 654 ms (its buildings and ground pictures are made during the fade; the forest 224 to 231
    against 193 to 242 ms). *An idea it leaves:* most of those 700 ms are the ground atlas; a map's atlas kept on disk
    or built smaller (item 4) would shorten every map change.
  - [x] *3 The editor's memory* (`feature/editor-memory`, 2026-12-15; planned in `target/editor-memory-study/plan.md`):
    the editor loads a model when it is first shown (a map tab asks for what its map shows before drawing, cards ask
    beside the window, a workshop loads its one; `RUSTPG_MODELS=all` is the old way for one release), the problems
    check reads clip names from the files' headers instead of loading every model, *Check every 3D model*
    (`check.models`, agents' `problems {models: true}`) loads each once and keeps nothing, and a closed project gives
    back its pictures, the scene's caches and its memory. The example, debug, RSS: open 5,055 to 793 MB (in 0.7 s, was
    2.4 s), with the village's map tab 5,215 to 1,414 MB, with the Play tab 5,708 to 1,803 MB, after closing 6,052 to
    669 MB; the Problems list and the kept pictures are the same. *Open (Known gaps):* models are let go only when the
    project closes, not with a tab; a switch holds the old and new sheets together for a moment (about 0.9 GB); some
    clip warnings show only once a model is loaded; the dialog preview may show a stale picture after its look changes.
  - [x] *4 Texture detail follows the view* (`feature/texture-detail`): measured first (screen pixels a texel by kind),
    then the level loaded chosen from the window and the view, with the player's option.
    *Studied on 2026-12-15* (`target/texture-detail-study/plan.md`; from the view's maths and every model, sheet and
    material of the example, nothing run, MB computed from sizes): on the map a figure's 1024 px picture has 8.7 texels
    to a screen pixel at 720p, 5.8 at 1080p, 4.4 at 1440p (its top levels are never seen; only the dialog's bust needs
    the top one, from 1440p on); kit pieces 6.9 / 4.6 / 3.4; props' models about 3 / 2 / 1.5; painted sheets and the
    ground 3.8 and 2.7 / 2.5 and 1.8 / 1.9 and 1.3. **4K needs no more than 1440p** (the view stops growing there and
    shows more world). Keeping at least one texel a screen pixel would take about 725 MB of the card's 927 MB at 720p,
    530 MB at 1080p, 200 MB from 1440p on. Order: the numbers by kind, the ground atlas (it halves pictures already),
    models without colour features, models with them (reduced after recolouring: the colours are matched exactly), the
    painted sheets (the largest, touches draw code), buildings' density, then resize with hysteresis.
    **Defaults taken until the user says otherwise:** *Texture detail* in the options is *Automatic* (never fewer than
    one texel a screen pixel on the map, so nothing should be seen), with *Full*, *Half*, *Quarter*; the dialog's bust,
    the creator, the character window and photo mode get full detail when they show; the editor always full; the kept
    picture `house.png` is drawn with *Full*. *To be checked:* 24 sheets (about 46 MB on the card) seem to be named
    only by buildings' shapes, which read them from their files: their textures may never be drawn.
    *Built on 2026-12-15, all but the painted sheets:* the ground atlas and the models' textures follow the plan
    (`render/detail.rs`), a finer plan reaches every texture (a picture let go is read again beside the frame), no
    texture is made in the frame for a plan change, textures of plans left are dropped. The card's textures at
    720p / 1080p / 1440p: village 969 / 974 / 980 MB before, 630 / 662 / 794 after; forest 1,221 / 1,239 / 1,266
    before, 752 / 810 / 1,042 after; harbour 1,531 / 1,550 / 1,579 before, 983 / 1,049 / 1,253 after. *Automatic*
    against *Full* in 21 pictures: at most 11 of 255 apart, no pixel over 16. **Still open:** the painted sheets
    (about 200 MB more at 720p and 1080p; needs a logical size on textures and touches draw code), buildings' density,
    the 24 sheets above, the ground atlas uploaded in one frame at a plan change (about 20 ms in a debug build), a
    window made larger not measured (an off-screen game can't change its size): the user's hand test.
    *The painted sheets, 2026-12-15* (`feature/texture-detail-sheets`): measured first (which sheet textures the
    game samples, by a trace of the bind groups): of the 393 MB of sheets on the card only 24 MB (village), 13 MB
    (forest), 19 MB (harbour) were ever drawn; the rest were pictures of props drawn as 3D models and of buildings.
    Now a sheet drawn on the map follows the plan (gfx's `Texture2D` has a logical size, `from_mips_as`;
    `render/sheetdetail.rs`), and sheets only buildings' pictures and props drawn as models name get their texture
    when first drawn. **The 24 sheets** only buildings' shapes name were never drawn (wall_ashlar_grey,
    wall_ashlar_light, wall_brick, wall_fieldstone, wall_plaster_blue, wall_plaster_cream, wall_timber_frame,
    roof_clay, roof_shingle, roof_slate, roof_thatch, base_stone, door_arched, door_arched_violet, door_barn,
    door_double, door_plank, window_casement, window_flowerbox, window_leaded, window_oval, window_shop,
    window_stained, window_stone): not made any more. The card's textures, debug build, `loaded`, *Automatic*, 720p /
    1080p / 1440p: village 611 / 655 / 802 MB before, 298 / 341 / 545 after; forest 536 / 570 / 690 before,
    222 / 256 / 433 after; harbour 755 / 783 / 892 before, 441 / 469 / 635 after (sheets 393 to 80 / 80 / 136).
    *Automatic* against *Full* in 12 pictures (village, forest, harbour, 720p): at most 17 of 255 apart where the
    sheets are (one pixel), 4 to 5 in the forest and the harbour; the only pixels over 16 are a figure's, the same as
    before this change (models). *Full* is the same picture as before, byte for byte. **The ground atlas** at a plan
    change goes to the card in parts (24 MB a frame: the village's whole atlas six frames, 12.8 ms in all, was 16 ms in
    one frame). **Buildings' density, not built:** their atlases (73 MB in the village, 159 MB in the harbour at
    720p) are at 4 pixels a world pixel, 1.8 / 1.3 / 0.9 texels a screen pixel at 720p / 1080p / 1440p: *Automatic*
    can't leave out a level without going below one texel a pixel, so it would gain nothing; only *Half* / *Quarter*
    (and *Wider* at 720p) would, and a finer plan would then have to build every building of the map again from its
    files (their pictures are let go of once built). **Still open:** buildings for *Half* / *Quarter* (above), a
    window made larger (the user's hand test).
    **Closed on 2026-12-16** by the user: a window made larger looks right ("Windows look good on resize"), the
    textures "look great"; buildings for *Half* / *Quarter* went to the backlog.
  - [x] *5 The first frame on a very large map, and the editor's water field* (`feature/big-map-threads`): the overlays
    and the minimap's picture prepared beside the frame; painting ground mends the water field block by block; what
    else a measured session shows on the main thread.
    *Studied on 2026-12-15* (`target/big-map-study/plan.md`; from the code, nothing run or measured): a map change
    is a chain of one step a frame (map read, the atlas thread, adopt, the water field, the models asked, pictures,
    uploads), though neither the water nor the models wait for the atlas's picture: `arrival_ready` is a sum that could
    be nearer the longest of them. The atlas build reads about 30 pictures again, copies 100 MB on one thread, and
    `Image::mip_chain` first clones those 100 MB. The "overlays" are no map-wide build; their 66 to 76 ms are likely
    pose pictures of decorations drawn above everything, made in the first frame (to be confirmed by one `[perf]`
    line). The minimap's picture is a 4096 px target drawn in bands on the card (64 MB on the Wilds), its inputs made
    on the main thread. A ground stroke makes the water field again because its key hashes every chunk; a mend needs
    the flow of a whole water body, the hard part. Order: sub-spans to measure; the arrival's order; `mip_chain` without
    the clone and in parallel; the first frame's pictures made in the black; the minimap's inputs on a thread; the
    water's key by revision counters; the mirror's pipelines warmed (the 434 ms frames); the ground mend last.
    **Agreed by the user on 2026-12-15:** the minimap is drawn round the hero first (a tree may show half drawn at a
    band's edge for a few frames); a ground atlas may be kept on disk in a cache folder of the game's own (built only if
    map changes are still slow after the cheaper steps).
    *Built on 2026-12-15, all but the editor's part* (measured first: the plan's guesses were partly wrong). The
    atlas's levels without the 100 MB copy and in row bands on threads (`ground_mips` 17-39 ms to 3-5 ms, release);
    the water field begun beside the atlas; the arrival's figure textures made side by side; the creatures a map's
    spawner and encounter zones place loaded in the fade (they were loaded in the first frame: the 34-44 ms of
    overlays); the minimap's things and masks made on a thread in the fade and its bands drawn round the hero first.
    `arrival_ready`, release, median of 3: village 849 to 308 ms, harbour 847 to 324, Wilds 303 to 200, forest after
    the Wilds 109 to 71; the Wilds' first frame after a change 100-115 to 23-24 ms; its minimap shows after 1 frame
    (was 11; whole after 11 as before); 12 MB more held on the Wilds. Pictures as before (the minimap's dumps 0
    pixels apart). Left then: the editor's ground mend block by block (step 8), `water_key` by revision counters (9),
    the mirror's pipelines warmed (10); the atlas on disk (11) is not needed at these numbers.
    *Steps 8 to 10 built on 2026-12-15* (`feature/big-map-editor`; debug, NVIDIA, the Wilds, strokes by the editor's
    script). (9) The ground has an edition (which ground, its last edit; a chunk its own): the key is one comparison,
    `water_key` 0.8-0.96 ms a frame to 0.11-0.15 (what is left is the decorations' hash). (8) The map view keeps its
    field with a copy of the ground (synced by the chunks' editions, so no 16.7 MB copy in the frame: `water_inputs`
    1.6-1.9 ms gone) and pages to spare; a stroke makes again the *islands* of the field's blocks it reaches (every
    number of a texel depends only on its own island: distances, the bed's and deck's searches, the flow, the sums), on
    the thread, and sends only the changed pages and the table. Chosen because it is exact by construction (the same
    code makes the texels) and needs no second algorithm; tests: `render::water::tests::regrid_is_making_anew`
    (named and 30 random strokes per shape, decor and undo, against a field made whole) and the play test
    `water_field::a_ground_stroke_mends_the_field_on_the_card` (four strokes and their undo, the texture read back
    from the card). Stroke at the bank of the Wilds' largest island (1,065 of 18,163 blocks): 857-983 ms on the thread
    and 25-26 ms of upload to 79-116 ms and 2-6 ms; a grass stroke far from water: a whole build (857 ms) to nothing
    made (14-25 ms, 0 pages); undo and redo the same. Limit: one water body is made whole, so on a 1,024 tile map of
    sea (no bigger map can be made) a stroke in the sea costs 1.2 s on the thread (a whole build 4.8 s) and 38-48 ms of
    upload; the editor stays responsive. (10) The game's 434 ms frame did not come back: on NVIDIA and on the Intel
    iGPU, also on two cores, with a cold driver cache, `load pipelines_ready` came in the first frame (29 made, 0 on the
    spot) and no pass made a pipeline on the spot; nothing built for the game. The editor made no pipelines ahead: its
    first map tab made seven (840 ms) and the mirror three (19 ms) in its first frame (1.8-1.9 s); now warmed at start,
    that frame is 1.0-1.1 s with none. New `[perf]`: `load pipelines_ready`, `draw step=pipeline_on_the_spot`,
    `water_ready … kind= blocks= pages=`, `editor systems`. `stress.py`'s map (200 x 200, no water) has no field.
  - [x] *6 Lighter drawing* (`feature/lighter-drawing`): the grade pass on a software renderer, the wind's cost, lighter
    meshes for heads and hair (the one item that may touch the look: pictures before and after shown first).
    *Closed by measurement on 2026-12-15* (the maintainer's session: release build of `develop` at `91e3c178`, llvmpipe of
    Mesa 26.3.1 in a container on 6 cores, 1280 x 720 off screen, `RUSTPG_PERF=1`). A software frame is `draw_submit` (the
    rasteriser) almost alone: 24 ms in the village's start view (9 figures, 617 bones, 182,833 triangles), 20-34 ms in the
    village's corner (2 figures, 70,593 triangles), 14-21 ms in the forest (2 figures, 117,570 triangles). Seven more
    figures and 112,000 more triangles cost about 4 ms: the figures' triangles are not what a software frame costs, so
    **lighter head and hair meshes are not built** (they were the one change that would have touched the look). The grade
    pass: 1.2-1.9 ms in the village (7.4 ms in the forest's average), dropped as the notes already said. The wind: `sway`
    0.06 ms for 72 calls, nothing to gain. **Seen, not explained:** on the software renderer about half the frames take
    55-89 ms in `draw_submit` instead of 14-34 ms, in the village and the forest alike, whatever the figures; it concerns
    only tests and CI (players' machines are refused a software renderer): a known gap (`Documentation/architecture.md`).
    *On the same branch, item 4's dialog bust:* *Automatic* against *Full* in the village's intro showed the guard's bust
    in the dialog up to 56 of 255 apart (187 pixels): its model (`demo_guard`, whole, no colour features) had let go of
    its picture once its map texture was made, so the close view drew the map's texture. A close view now asks for the
    full texture of such a model: the picture is read again beside the frame (in the frame on a fixed clock) and the
    texture let go of 120 frames after no close view showed the model (`render/model.rs`, `Models::close_textures`). The
    bust is now the same as at *Full* (0 apart), the rest of the pictures as before, *Full* unchanged; about 5 MB more on
    the card while such a bust shows, nothing at rest. The HUD's busts (the companions' rows, 28 px) and the hero's portrait
    were already the same as at *Full*.
  - [x] *7 Refactorings* (`feature/after-the-browser`): what the browser left in the code's shape, the small ones
    noted on the way; no change a player sees.
    *Inventoried on 2026-12-15* (`target/refactor-study/inventory.md`; read only): 0.41.0 already took out nearly all
    the browser needed (no target conditions, no web dependency, no CI step left). What remains: `load_sound_from_bytes`
    is `async` only for the browser's decoder (`poll_now` goes with it); `sys.rs` has a forwarding module and two
    functions nobody calls; comments that still blame WebGL 2 (`batch.rs`, `ground.rs`), `scene.rs` saying 1,024 bytes
    where `GLOBALS` is 2,048; about 30 lines of web measurements in `architecture.md`. Small ones: 40 private `is_zero`
    serde helpers in 25 files (one generic function), `widget_info_named` in four studio files, the Hide check in three
    places (with the SRD rules part). **Lighter drawing, from the notes:** the grade pass is no longer the software
    frame's cost (0.6 to 0.8 ms since the 2026-12-09 measurement: the idea is dropped); what costs there is the figures'
    triangles in up to three passes, so lighter heads and hair need measuring on the software renderer first, and are
    the one item that changes pictures. **For the user, none urgent:** the device's limits (`downlevel_defaults`
    against the adapter's own), 32-bit indices for models above 65,535 vertices, the ground's material table as a
    buffer; the frame loop as a future stays.
    *Done 2026-12-15* (nothing a player or creator sees; files byte for byte as before): gfx's `load_sound_from_bytes`
    is a plain function, `poll_now` gone; `sys.rs`'s forwarding module `imp` folded into the module (`give_player` and
    `modified_secs` stay: the photo writer and the save menu call them since the inventory); the comments blaming
    WebGL 2 (`batch.rs`, `ground.rs`) say the reason that holds, `scene.rs` says 2,048 bytes; the web game's
    measurements in `architecture.md` cut to one line pointing at the file's history, its WebGL 2 asides in the
    present tense; the 42 private `is_zero*` helpers of 24 engine files are one generic `crate::is_zero` (`lib.rs`);
    `widget_info_named` (four studio files, and the same trait as `named` in `gamepages.rs`) is one trait,
    `labels::Named`. Left: the Hide check in three places (with the SRD 5.2 rules part: the third copy has another
    rule), `setupwin.rs`'s `named` (it says the control's enabled state, the others don't), and everything above
    *For the user*.
  - [x] *8 Vulkan on Windows, no DirectX* (`feature/vulkan-only`; the user, 2026-12-15: they have no Windows machine,
    and Proton runs the Windows game's Vulkan path, so the backend tested is the one players get): Vulkan on Linux and
    Windows, Metal on macOS (agreed: no MoltenVK). wgpu's DirectX 12 backend leaves the build (`crates/gfx`, the
    editor's eframe too); a Windows machine without a Vulkan driver gets the message of no suitable device
    (**Breaking:** in the CHANGELOG). CI: the *Windows package* smoke run is removed whole (it drew on WARP, which is
    DirectX); smoke runs are Linux's. The hand tests' two *DirectX 12* lines become Vulkan lines, checked under Proton.
    The *macOS package* smoke run stays (the user, 2026-12-15).
    *Done 2026-12-15:* found built in before: DirectX 12 and OpenGL / GLES (wgpu's defaults in `crates/gfx`, and
    eframe's `wgpu` feature turned on all of egui-wgpu's defaults: every backend, the editor's instance asking for
    `PRIMARY | GL`), so on Linux and Windows the GL backend could have been taken where Vulkan was missing. Now wgpu
    without default features (`std`, `parking_lot`, `wgsl`, `vulkan`, `metal`), eframe with `wgpu_no_default_features`
    (egui-wgpu's macOS resize fix kept as a macOS-only dependency), every instance from `gfx::gpu::instance_descriptor`
    (`gpu::backends`: Vulkan, Metal on macOS; `WGPU_BACKEND` only narrows). Gone from the Windows binaries: `glow`,
    `khronos-egl`, `glutin_wgl_sys`, `range-alloc`, wgpu-hal's `dx12` / `gles`, gpu-allocator's `d3d12` and the
    `windows` crate's Direct3D / DXGI-composition / OpenGL parts. The message (gfx's errors and the Windows message box)
    says a graphics driver with Vulkan is needed, also when the window's surface is what fails first (no backend at all: found
    with `WGPU_BACKEND=gl`); it is not translated (English only, as before). CI's *Windows package*
    job and `package-smoke.sh`'s Git Bash branches are gone; the *Windows* job's drawing tests skip without a device as
    they did on WARP (software was not allowed there). Left: the editor's tests on Windows still compile DX12 / GLES
    through egui_kittest's `wgpu` feature (a dev-dependency; their instance is Vulkan's). Open: the Windows build's
    size and the Proton runs (hand tests).

  **Old formats leave before the SRD work** (the user, 2026-12-15: "as SRD 5.2 breaks compatibility anyway. Can't we
  remove some old compatibility code prior to 0.41.0 to make things cleaner?"; decided the same day: everything before
  0.41.0 is unsupported; 0.35's fixtures are removed; libraries filled by older editors take the new starter pack whole;
  the six deprecated script functions go). Between the performance items and the SRD parts:
  - [x] *An inventory* (2026-12-15, read only, from the code, nothing run; `target/compat-study/inventory.md`, not in
    git: areas A to K with file and line, an order of removal, what was not looked at). Its main finding: **no file says
    which version wrote it** (`project.ron` has no stamp, a save's version is never checked, the map format is 3 since
    0.21), so the one plain refusal needs a stamp first. Roughly 900 lines of code and 600 of tests can go, the fixtures
    (36 files, 2.5 MB) and `assets/starter_history.ron` (107,000 lines). The deprecated script names are four in five
    rows (`set_skill`, `cure` twice, `has_effect`, `heal_npc`), not six; content uses none.
  - **Decided with it** (the user, 2026-12-15): frame offsets on props are removed whole (`open_frame`, the *Set frame*
    action, `OnUnlock::Open`, `EntityInstance.frame`: props have states; the example's and the starter's ten
    `open_frame: 0` go); the pre-SRD character fields (`max_hp`, `damage`, `weapon`, `defense`, `touch_effect`,
    `windup`) are removed, "every character has a stat block now" (with the SRD parts: every character of the example
    and the library gets one first). Defaults told to the user and not objected to: the engine's version written into
    `project.ron`, the save, map and pack format numbers raised by one and anything without them refused with one message
    naming 0.41.0 (the map's stored data unchanged); an older library is offered the new starter pack whole (own assets
    kept, edited starter assets replaced only after asking); the starter history reset to today's set; the no-op actions
    `GiveSkillPoints` and `AddMana` removed; `tile_size` stays a fixed field; the `minimal.ron` save test stays.
  - [x] *The removal* (`feature/no-old-formats`, 2026-12-15): the 0.35 bridge (`made_before_035` becomes one plain refusal of
    anything older than 0.41.0), the readers and defaults kept for 0.35 to 0.40 files, old shared files read as packs,
    the starter history's asset by asset update for libraries older than this version, the deprecated script names
    (their replacements named by `script_api::REMOVED`), `split_label` and the like; `crates/engine/tests/fixtures/` of
    0.35 and 0.27 removed with their tests and the smoke run's old save (a save made by this version in its place). A
    **Breaking:** line each. *Kept:* the take-over of the `rustpg2d` folders (`paths::own_folder`: the user's own
    library and settings), the table of removed script functions.
    **Done:** `project.ron` carries `engine_version` (written by the serializer: `project::ENGINE_VERSION`; its presence is
    the stamp, since the workspace's version is still 0.38.0-alpha.1 until the release), saves are `version: 3`, maps
    format 4 (layout unchanged), packs format 2; anything without or below is refused with `project::MADE_BEFORE_041`
    (in the nine languages where the game shows a refused save). Rust: about 1,320 lines out, 390 in (of the out about
    260 tests: `tests/compat.rs`, the 0.35 project test of `editor-core/tests/workspace.rs`, the old-kinds tests of
    packs, settings, races, defs, render); fixtures 33 files out (93,000 lines with the 0.35 village), one save of this
    version in (`saves/save-current.ron`, the smoke run's); `assets/starter_history.ron` from 107,000 to 60,000 lines
    (today's 4,301 definitions; the example now records the working tree only, `--reset` starts it again). Gone: the
    0.35 converter's checks (16 px, tilesets, `rules_version`, 0.35's race speeds), `.r2dproject` / `.r2dpack` /
    `.r2dwork` / `.r2dlib` / `.r2dplugin`, `PackManifest::legacy`, `Bundle::to_pack` / `from_pack`, the 0.35 starter
    file reader, `packs::record_starter` and the `starter.stamp` recognition (an older library: `packs::forget_starter`,
    `starter::older_news`, the Library tab offers the starter whole), the five script names (`set_frame` with them),
    *Set frame* / *Give skill points* / *Add mana*, `open_frame` / `OnUnlock::Open` / `EntityInstance.frame` /
    `EntityState.frame`, 0.27's condition names, serde aliases of old sheet kinds and `Crisp`, the drops' renumbering.
    The example's 30 maps, both `project.ron`, `props.ron` and `structures.ron` were written again by a one-off
    converter on the engine (run once, not kept). **Kept, and why:** `split_label` (the built-in languages still have
    padded keys and the companions' window builds padded lines), `Condition::is_nothing`, the clothing clause of
    `dress_player` (play-tests started with `--map`), the hit-die filler, the lenient reading of `settings.ron` (it has
    no version), `EntityState.state` as an Option (None = as placed), `API_VERSION` 0.41 (the removed functions say
    0.42).
  - [ ] *New fixtures* after the SRD parts (`feature/fixtures-042`): a project, a map and a save of that state, so a
    format that breaks by accident is still caught.

  **Icons on their definitions, no 2D things left, sprites become textures** (the user, 2026-12-15: "we should remove the
  icon sheets too. Icons should be stored at the definition of the entry in the database. Items, spells and so on should
  define the icons in the future. That also takes out complexity. We could reuse the drawing tools to enable creators to
  design their own icons in the editor"; "every asset that has an icon should define it in their editor"; "we should also
  replace all items that are still 2d sprites with 3D objects and rename sprites to textures, because that's what they
  are now"). Decided the same day: in 0.42.0, **before the SRD 5.2 parts** (those add and change many items, spells and
  feats, which would otherwise get icons the old way). Breaking; after *The removal* above.
  - *Where it stands:* an icon is a sheet and a frame number (`SpriteRef`); the example's about 330 item and spell icons
    lie on 17 sheets (`spell_icons` 85, `items` 40, `icons_gear` 36, `icons_weapons` 27 ...), and a creator who wants one
    new icon first needs room on a sheet. A fired arrow or bolt is its item's icon drawn in flight (the user: "big and
    chunky"). Some props' models are their old pictures on flat cards (`scripts/art/props/painted.py`: the tombstone and
    the grave cross, mended on `bugfix/village-fixes`, which also lists the others).
  - [ ] *An inventory first* (read only, as for the old formats): every definition kind that shows an icon and every
    place one is named and drawn (items, spells, skills, conditions, feats, class features, achievements, quests, the
    HUD's marks, shops, the agent server's tools, the library and packs); every sheet with what still reads it once the
    icons are gone (crops' stages, animated pictures, skins, portraits); every item and prop still drawn as a 2D picture
    or a flat card; every place the word *sprite* names a texture (the folder `sprites/`, `SheetDef`, `SpriteRef`, fields,
    script functions, the editor's words, the manual), with an order of work and what it breaks.
  - [x] *Icons on their definitions* (`feature/icons-on-definitions`): a definition names its icon as one picture file of
    its own; no sheet and frame for an icon anywhere ("every asset that has an icon should define it in their editor").
    The game packs the icons into one texture when a project loads (an inventory costs no more draws than today). The
    editor: the icon on the definition's tab with *Draw...* (the pixel editor there is), *Browse...* and *From library...*;
    a new definition starts with a blank icon. The example's and the starter library's sheets cut into single files once,
    by a script. A weapon's shot gets a flight picture or model of its own (slim arrows and bolts).
    **Built** (2026-12-15): `icon` / `portrait` / `moods` / `picture` / `projectile` / `player_portrait` and a placed
    character's portrait are file names (`engine/src/icons.rs`, default `icons/<kind>/<id>.png`, at most 64 x 64); the
    game packs them at load onto pages of 2048 (`render/icons.rs`, the example: 340 icons, one page of 2044 x 234, 9 to 28 ms in a debug build); a grey stand-in for a missing one,
    the Problems list names it. The editor's tab shows it with *Draw…* / *Browse…* / *From library…*
    (`studio/src/iconblock.rs`, script word `icon`); a new definition starts with **no** icon (the stand-in) and
    *Draw…* makes the blank one: the maintainer's brief for the step said so. Converted once (a scratch script, deleted):
    338 files in the example, 882 in the starter library, 21 / 25 sheets removed; slim shots by `scripts/art/shots.py`
    (arrow 22 x 5, bolt 15 x 5, dart 12 x 5, needle 10 x 3; a sling keeps its bullet picture). Left: props' `sprite`,
    crop stages, skins, emotions and the spells' `fx*` sheets (the items below).
  - [ ] *No 2D things left* (`feature/no-flat-things`): every item and prop still a 2D picture or a flat card becomes a
    3D model (made by the kit's scripts; a look at each before and after); pictures that really are sheets (crops'
    stages, animations) are named in the inventory and decided there.
    **Done in part (`feature/trees-as-models`, 2026-12-17):** the user had asked on 2026-12-16 ("model them so everything is
    consistent") for the 16 props still drawn as pictures (the 4 apple trees, 4 palms, 2 birches, 2 willows, 3 dead trees
    and the herb bush: 15 trees and 1 plant, not 17). A study built three of them as models and measured the forest: the
    frame time did not change (wilds, 1024 x 1024 tiles, 23 picture trees on it; a stress case with 90 more: 2.1 to 3.1 ms
    a frame as pictures and as models, inside the run-to-run noise), the cost is card memory (about 10 MB for each tree
    model with its atlas: 335 to 364 MB for three in the stress case); the willow came out clearly worse than its
    painting, the birch and the dead oak close to it. **Decision (the maintainer, 2026-12-17: "convert only what holds up"):**
    the two birches, the three dead trees, the four apple trees and the herb bush (ten props) became models, each
    checked against its painting by day, at night and with the hero behind it; **the two willows and the four palms stay
    pictures** (the willow's hanging curtains and the palms' fronds would need hand work: strip cards, frond cards).
  - [x] *A prop with a model has no picture of its own* (with *No 2D things left*; the user, 2026-12-15: "the trees look
    great. I don't want to change them. But there are still so many tree sprites in the example project"): every prop
    drawn as a model still names a sheet as its `sprite` (the example: 205 `*_picture` and about 45 `*_painted` sheets
    of its 439, the trees' 40 among them: the old painted pictures, kept as the editor's thumbnail and as what is drawn
    when a model fails to load). The thumbnail becomes the editor's own picture of the model, a model that fails says so
    and draws a plain stand-in, and these sheets and their files leave the example and the starter library (they are
    the 263 sheets whose textures item 4 makes only when first drawn: that question goes away with them). A sheet that
    holds several frames is a **sprite sheet** (the user's word for it); everything else is a texture.
    **Built** (`feature/prop-pictures`, 2026-12-16): a prop or state drawn as a model names no `sprite`; an optional
    `picture` file (`icons/props/<id>.png`, at most 256 x 256, the editor's only: the game never loads it, exports leave
    it out) with the icon block's *Draw…* / *Browse…* / *From library…* / **Render from model** (`assets.render_prop`,
    word `icon render`); without one the editor shows its picture of the model. A model that fails: a grey box of the
    hitbox, one `[render]` line, an error in Problems. Sizes: the lights' lift kept by writing it as their *Offset* (15
    props of the example, 16 of the starter, the wilds' campfire light): every light, footprint and tile covered the same
    (a check of 384 values before and after, a scratch example, deleted); pictures of the village, forest, harbour and
    house day and night the same (largest channel difference 1). Changed: the gather bar sits on the mesh's top (the
    oak's 72 world pixels, its painting's 61), the mine rails' footprint is their hitbox. Removed: 239 sheets of the
    example (32.5 MB) and 262 of the starter (33.8 MB); added 241 / 264 rendered pictures (5.6 / 5.9 MB). The game
    reads 179 sheets instead of 418 (240 ms to 145 ms, 11 MB to 5 MB in memory); the card's memory at 720p is the same
    (village 192 MB, forest 53, harbour 259 `gpu_mb` before and after: those sheets never had a texture). `later` is now
    only the buildings' 24 wall, roof and opening pictures. Converted once by a scratch program (deleted), the
    pictures rendered by the editor in repository mode (`assets.render_prop`). Left: the 22 / 31 `painted` sheets of the
    props still drawn as pictures (the 2D trees: birches, willows, dead and apple trees, herb bush), kept by the
    user's word.
  - [x] *Sprites are textures* (`feature/sprites-to-textures`): the rename through formats, folders, code, script API
    (old names into `script_api::REMOVED`), the editor's words and the manual; last of the three, when nothing else moves.
    Done 2026-12-16: `TextureDef` / `TextureRef` / `RefKind::Texture`, `textures/` and `defs/textures.ron`, fields `texture`;
    no script function had "sprite" or "sheet" in its name, so `REMOVED` gained nothing; "sprite sheet" stays for
    textures whose frames are played or picked.


  **Threads (work beside the frame).** Only the main thread makes textures; everything before
  that can be prepared on a thread and handed over (`render/loading.rs`, the map ahead of
  0.41.0's first-frame work, the water's field).
  - *The first frame on a very large map.* On the Wilds (1,024 × 1,024 tiles) the first frame
    takes 107 to 147 ms: the overlays 66 to 76 ms, the minimap's picture 29 to 40 ms (measured
    2026-12-10 with the water field's work, dev and release). The minimap's picture made on a
    thread with the map ahead, or the part round the hero first; what the overlays build for the
    whole map found and prepared ahead or kept to what is in view.
  - *Painting the ground in the editor* still makes a large map's whole water field again (on its
    thread since 0.41.0): mended block by block as a decoration change is.
  - *What still runs on the main thread and could run beside it:* to be listed by measuring a
    session on the stress project and on the Wilds (a frame's time by system: `[perf]` lines), not
    guessed here.

  **Memory and speed in general** (the user, 2026-12-13: "For 0.42.0 we should also look into engine optimizations like memory
  management and performance optimizations in general").
  - *How much memory the game holds:* in the village the debug build holds about 2.5 to 2.6 GB when ready and peaks at 2.7 to
    2.9 GB while loading (measured 2026-12-13 with `RUSTPG_PERF=1`, the example). To be taken apart first: what is held by
    kind (decoded textures on the CPU beside their copies on the card, models' vertices and clips, maps not in view, sounds,
    the editor's shared caches `render::shared`), in the release build, in the game and in the editor with its Play tab.
  - *What CI showed on 2026-12-14* (the first run since 2026-12-07 failed: the runner ran out of its 16 GB): on a software
    renderer the game holds about 4.5 GB in the village (2.3 GB with a card, where the rest is the card's), and the editor
    with the example open about 5 to 6 GB on either, because it loads all 1,635 models at once, each with its own clips and
    mesh. A process that opens the example several times (the editor's tests) does not give the memory back in between.
    Mended for 0.41.0 only as far as a release needed: a shared texture file is decoded once (`shared_texture`), CI runs
    fewer games at once and the editor's tests a process each. Still to do: the same picture sent to the card once for the
    models that share it and draw it unchanged; the editor loading a model when it is first shown; what a closed project
    leaves behind in the process; the play tests' time on a software renderer (about half an hour, once three minutes);
    loading the example there (2.8 s in a debug build, 0.3 s on 2026-12-01: `scripts/ci/smoke.sh` keeps the new number) and
    its first seconds at one or two frames a second while models still arrive.
  - *Measured on 2026-12-14* (`feature/measurements-042`; a card, off screen at 1280 x 720, `RUSTPG_PERF=1`, `RUSTPG_VSYNC=0`,
    so frame times are the CPU's side; RSS sampled once a second from `/proc`; three or four runs where a range is given):
    - *The game, release build, RSS:* village 2.3 to 2.4 GB at `game_made`, forest 2.1, harbour 2.1, the Wilds 2.5, the stress
      project (200 x 200 tiles, 3,500 entities) 3.6 GB. **It does not stay there:** in the village it is 3.6 GB after 20 s,
      4.4 after 30, 5.2 after 40 and 5.4 GB from a minute on (the forest 5.1 GB after 20 s), while the Wilds and the harbour
      stay flat and so does the *debug* village (2.7 GB for 50 s).
    - **That growth is not the game's data; it is frames piling up off screen** (found the same night, a read-only
      study: per-mapping memory from `/proc/PID/smaps`, a mark each second of other programs on the card, a debug run that
      grew like release). `RUSTPG_OFFSCREEN` has no surface, so nothing limits the frames in flight
      (`gfx/src/window.rs` `run_headless`; `end_frame` only flushes; a window's surface allows two): when the card falls
      behind, here because another game ran beside it, unfinished frames pile up, and what they took (the driver's 2 MB
      chunks through `/dev/nvidiactl`, about as much heap again) is kept for good. Alone on the card the village holds 2.5 to
      2.9 GB and stays there, in debug and release alike; with another game on the card 5.9 to 6.4 GB; growth stops the
      second the other program ends. The Wilds stayed flat because they use half the card (no water mirror pass), the
      village 85 to 98 %. Ruled out with numbers: models read beside the frame (the first `let_go` clears the waiting list
      at the start), poses (3.4 MB for 627), textures (`gpu_mb` stays 269). Every scripted run and every play test is off
      screen, so this is a likely part of "wgpu error: Out of Memory" in parallel test runs and perhaps of a game's 4.5 GB
      on CI's software renderer (neither measured). Not known: whether a game in a window does it beside another program
      on the card (one such run settles it), and what the driver's chunks are exactly.
      **Mended on 2026-12-15** (`feature/memory-042`; the user: "do it", "fix it"): a frame off screen waits for the frame
      before it (`gfx::end_frame`, `Context::off_screen`), and `let_go` takes what the workers had finished first. Two
      games at once on the village (release): 1.86 and 1.89 GB each, flat for 70 s, where the build before reached 6.6 and
      6.7 GB; about 480 fps each either way; one alone 1.9 GB. The first `let_go` drops 176 models (243 MB); `game_made`
      holds 163 models, 431 MB, where it held 346 and 694 MB. Not measured: a software renderer, a game in a window.
      *As it was proposed:* off screen, wait for the frame before last before a new one
      begins (`device.poll` on that frame's submission), as a surface does. *And a small one:* models a worker had finished
      before the first `let_go` are still installed after it (161 to 338 models, `cpu_mb` 421 to 672 between entering the
      village and `game_made`): `let_go` drops them with the waiting list, about 250 MB at the start.
    - *What `[perf] held` says of it (estimates):* sheets 623 MB (439 sheets) and ground materials 133 MB on every map of the
      example, whichever map is entered; models' CPU side 560 to 735 MB at `game_made` (262 to 381 models), the card 63 to
      338 MB. That is about 1.7 GB of the 2.35 GB at `game_made`; of the editor's 7.4 GB with its Play tab (1,666 models,
      `cpu_mb` 2,799) 2 to 3 GB are in no number (how much of that is frames piled up as above was not looked at).
    - **`[perf] held_more` and the lines at `loaded`** (2026-12-15, `feature/memory-042`; the user: "fix it"): beside every
      `held` line a `held_more` line (the map and its runtime data, kept maps, the ground atlas, the water field, the map
      screen, fonts, decoded sounds, every live texture counted), `sheets_mb` split into `sheets_cpu_mb` / `sheets_gpu_mb`,
      and `mem`, `held`, `held_more` once more at `at=loaded` when the loading beside the frame has ended. What it showed
      at once (village, debug): decoded sounds 189 MB, the ground atlas 128 MB on the card (234 MB while a second map's is
      kept), glyph atlases 36 to 96 MB in memory, 927 MB of textures alive; the memory-side words add up to 65 % of RSS
      (1,161 of 1,777 MB). Not sized: compiled scripts, font outlines, kira's own buffers, mesh buffers on the card, the
      strings and lists inside entities. Ideas it points to: sounds decoded when first played or streamed; glyph atlases
      that start smaller.
    - *What no line reported until then:* sounds (53 files: a time, no size), a map's own grids, decor index and overlays, the
      ground atlas and the water field, the occupancy grid and entities, `render::shared`, scripts, fonts, the minimap's and
      map screen's pictures; CPU copy against card copy by kind; and no `held` or `mem` line once the loading beside the
      frame has ended (the growth above shows only to an outside sampler). A line for these is the first engine change this
      item needs (a proposal: Rust).
    - *The editor, RSS:* the example open 5.1 to 5.3 GB (window or `--headless`, debug and release alike: it is data, not
      code), 6.7 to 6.9 GB with the village's map tab, 7.4 to 7.5 GB with the Play tab running (peak 7.6 GB). Not measured:
      after closing a project, after several opened one after another.
    - *A frame by system, release, ms* (slowest three): village standing 1.1 to 1.7 a frame: `draw_standing` 0.75 to 0.96,
      `scene3d` 0.58 to 0.76 (inside it), `water_mirror` 0.27 to 0.35; forest 2.0: `draw_standing` 0.69, `scene3d` 0.55,
      `draw_hud` 0.36 (walking the same; a fight's own system 0.015); the Wilds 1.5 to 2.7: `draw_standing`, `draw_ground`
      0.30 to 0.44, `scene3d`, with `occupancy` 0.15 to 0.24; the stress project 3.8 to 4.9: `draw_standing` 1.3 to 1.9,
      `entities` 0.8 to 1.1 (of it `patrol` 0.55 to 0.84), `scene3d` 0.6 to 0.8, then `occupancy` 0.4 and `pose_live` 0.34 to
      0.5. With a card the frame is far under a millisecond's worry: what is slow is the software renderer (4 to 8 fps on
      two cores) and single frames: `water_mirror` 434 ms, 222 ms and 34 ms in the village's first 40 s on a fresh home
      (pipelines being made, by the look of it; not checked).
    - *Loading by step, release, village, ms:* sheets 340 to 352, enter_map 237 to 247, window 180, sounds 159 to 167,
      buildings 153 to 158, models 76 to 80, materials 70 to 75, project 29 to 33; `game_made` at 1,243 to 1,255, the first
      frame at 1,259. Harbour 2,090, the Wilds 1,819 (enter_map 676), forest 1,557, the stress project 2,322 (enter_map 920);
      the debug village 1,745 (sheets 606). The editor's first map tab 1.7 s (debug 2.3 s) with its water 1.5 s.
    - *Not measured:* walking in the village (its intro holds the hero), a map change, a fight on the stress project, a
      sampling profile, the card's real memory, and all of it on a software renderer beyond what CI showed (above).
  - *Ideas to weigh once that is known:* CPU copies of textures dropped after upload where nothing reads them again; models,
    clips and sounds loaded when first needed and let go when a map is left (a budget with the least recently used going
    first); pictures kept compressed on the card; allocations per frame found and removed (buffers reused: draw lists, paths,
    the occupancy grid, strings of the HUD); the 8 GB card shared by two processes running out ("wgpu error: Out of Memory" in
    parallel test runs) as a sign of what one game asks of the card.
  - *Speed in general:* a profile of a play session on the example and on the stress project by system (`[perf]` lines, a
    sampling profile), in the game and in the editor: update, path finding, schedules of people out of view, events and
    scripts (Rhai calls per frame), the draw list's building and sorting, loading by step; the slowest three of each become
    ideas here with their numbers.

  **Texture detail follows the view** (the user, 2026-12-14: "scale textures to match the resolution. The higher the screen
  resolution is, the bigger the textures have to be to look good, but on small displays or in a smaller window we could
  save memory on the card by scaling down the textures at load time").
  - *Why it pays:* a texture's largest level is three quarters of its memory; one level smaller is a quarter. In the
    village the game holds about 620 MB of sheets, 130 MB of materials and the models' textures, each again on the card.
  - *To be measured first:* for each kind (figures' pieces, props, sheets, ground materials) how many screen pixels it
    covers at the closest zoom of a window's size (the view's scale follows the window: `render::iso::normal_scale`) against
    its texture's size. A kit figure's 1024-pixel texture on a figure 100 to 200 pixels tall is probably never seen whole,
    at any resolution: an estimate, not measured.
  - *The idea:* the level a texture is loaded at is chosen from the window and the view (and a player option, *Texture
    detail*: Auto, Full, Half); a window made bigger loads the larger level afterwards on the loading thread (soft for a
    moment, then sharp); the editor, its workshops, `model_sheet` and photo mode keep full size. JPEGs decoded at half or a
    quarter directly, so loading gets shorter too, not only memory smaller.
  - *Beside, not instead of,* pictures kept compressed on the card (*Memory and speed in general* above): the two multiply.
    Engine changes, each confirmed in a short plan; the kept pictures are compared at the size they were taken at.

  **Lighter drawing.**
  - *Lighter meshes for heads and hair* (a proposal of 0.41.0's work on software renderers, not
    decided: `Documentation/architecture.md` §8, *Known gaps*, *Software renderers pay for the scene*): on a software renderer the figures' triangles are most of a
    frame; to be measured again once 0.41.0's mesh figures are in.
  - *The grade pass on a software renderer:* four fifths of a software frame (measured
    2026-12-09, `Documentation/architecture.md` *Known gaps*).
  - *The wind's cost:* the trees' sway may cost about 5 % in the forest; not confirmed on a quiet
    card (2026-12-10).

  **Refactorings (no change a player sees).**
  - *What the browser left in the code's shape:* comments and structures that still explain
    themselves by WebGL 2 or by a single thread, where a simpler desktop form exists; each named
    with what it would save, none done for its own sake (0.41.0 lifted the device limits and the
    bones' texture, and kept the ground's atlas, the eight scene textures and the draw list's
    indices for reasons that still hold).
  - *Small ones noted on the way:* `gfx/src/scene.rs` says its globals are at most 1,024 bytes
    while they are 2,048; a piece with sway chains whose `sway` definition is removed stands up
    off the head in the sit clip instead of staying rigid.
  - *The first frame on the Wilds is slower since the water field's detail is built later:* 15 to 25 ms more, because its
    thread now competes with the first frame (0.41.0's water field: `Documentation/architecture.md` §4, *Water*).
  - *Tests and tools:* the play test `bad_data::spoiled_projects_start_and_play_without_panicking` is timing-dependent under a full
    parallel test run; the game's `status` field `held=` lists nothing for the hero with a weapon equipped;
    `scripts/art/kit/apply.py --mesh` fails when the editor was started with a relative project path unless it is run from the
    repository's root; the `model_sheet` tool draws no colour features or sway on pieces (the `figure_sheet` tool does).

  **CI itself** (the reason the release waits; the user, 2026-12-14: "We'll fix the CI there").
  - *What happened on 2026-12-14* (pull request #429, the first CI run since 2026-12-07): the first run was shut down by
    its runner, out of memory in the editor's tests; mended the same day as far as a run needed (a shared texture file
    decoded once, the play tests two at a time, the editor's tests a process each, the smoke run's waits and load limit:
    `scripts/ci/editor-tests.sh`, `scripts/ci/smoke.sh`, CHANGELOG *Memory, and CI's tests*). The second run passed its
    required checks, with *Build, lint, test* taking 1 h 47 min (8 to 14 min until 0.38.0), nearly all of it the play
    tests on the software renderer.
  - *Still failing:* the advisory *Runtime smoke*, one check of fifteen: the game the agent client builds from an empty
    project (`mcp_build`) ended with exit code 101 after about 100 s in `play_test`, three times in a row, after three of
    its five status lines (the talk, the quest and the chest passed; the way into the grove was not reached). 101 is a
    panic's exit code: to be reproduced on a throttled software renderer and read from the game's own output, which
    `play_test`'s first line doesn't show. It passes with a card.
    **Found on 2026-12-14** (reproduced three times of three on lavapipe with two cores, `mcp_build` with a wrapper in the
    game's place keeping its error output): `attempt to subtract with overflow` in `Models::let_go`
    (`render/model.rs`, `held - freed`), reached from `Game::let_go_of_left_maps` when the hero enters the grove. It is a
    fault of the same day's memory fix, not of CI's machine: `bytes_of` counts a shared texture by its share among the
    models holding it, and while `let_go` drops models one after another the share of those still held grows, so the
    freed sum passes what was held. A release build wraps instead and would say a nonsense number in its `[perf]` line.
    The same game with the same script alone on that renderer passed once (why it stays under the let-go threshold
    there was not looked into). **Mended** the same day (`bugfix/let-go-count`, the user's word): what stays held is
    counted again after the models went, instead of subtracted; the test
    `models_sharing_a_texture_are_let_go_with_a_right_count` fails on the old code with CI's panic.
  - *To do here:* the job back to a quarter of an hour (the two items below: fewer and leaner tests in CI; and the engine's
    memory and speed on a software renderer, *Memory and speed in general* above); the smoke run green again; a draft pull
    request `develop` into `master` half way through 0.42.0, as AGENTS.md asks, so the next surprise is not at the end.

  **Tests and smoke runs made leaner** (the user, 2026-12-14: "streamline smoke tests (Check if all smoke tests are really
  needed or if we can simplify and combine tests into smaller, faster units)").
  - *What there is today:* `scripts/ci/smoke.sh` (15 checks: the game started eight times and the editor four, each start
    loading the example), `scripts/ci/package-smoke.sh` on three platforms, the play tests (77 tests, each a game in a
    process of its own: 32 minutes on a software renderer on 2026-12-14, about two minutes with a card), the editor's 206
    tests (each in a process of its own on CI since 2026-12-14) and the kept pictures.
  - *To be listed first, a check a line:* what it proves, what else proves the same (a play test, a unit test, another
    smoke step), how long it takes on CI's software renderer and with a card, and when it last caught something. From
    that: checks that say the same twice go; steps that only differ in where the hero stands share one start of the game
    (a save loaded for each place, as the play tests do with `Game::load_game`); what needs no pictures runs without a
    graphics device; what needs the whole example gets a small project of its own where the example isn't what is tested.
  - [x] *The smoke run leaner*, done on 2026-12-14 (`feature/leaner-smoke`): 66 s before, 62 / 62 / 60 s after (a card, offscreen).
    On lavapipe with two cores the changed script took 335 s with every game and agent check passing (the editor's window
    was not run there: the container has no display); the old one was not timed there, so what the two starts save on CI is
    not measured. The 15 checks, a line each (time with a card; "play" =
    `crates/engine/tests/play/`, `play-tests.txt` = the eight CI runs):
    1. *title screen* (3 s): menu=title; kept, only check of the title. 2. *the game quits cleanly* (same start): exit code 0, a
    crash while closing; kept. 3. *a map with the player* (3 s): map, hp, fps; kept (`first_frame` is in the list, but this is the
    binary's own command line, `--map --spawn`). 4. *the clock advances a day*: shares its start; kept. 5. *loading the example*
    (was a start of its own, 2 s): now read from the start of 3 and 4 (`RUSTPG_PERF=1`); start removed, check and limit kept.
    6. *a save game of 0.35 loads* (5 s) and 7. *quick save written*: now one start with 8 and 9 (fixture save put at the
    village's east edge: its flags and items are the same ones checked); `save_round_trip` (in the list) also proves load
    and save, the 0.35 fixture itself is proved by `compat` and this check. What is lost: the load of the save on the house map
    (position only). 8. *a map change with its autosave* (17 s) and 9. *autosave file*: kept, with the loading start of 6.
    10. *a turn-based fight* (3 s): kept as a start of its own (`roadside` in the list proves a fight on the example, not the
    `--pos` start, `turn` commands and the dice; kept in doubt, a different map and seed than 8). 11. *agent server smoke client*
    (13 s): kept; the only check of the tool list, art, structures, library and `play_test` through a window-less editor
    (`mcp_build` sets the same up but does not walk the tools). 12. *a game built by the agent client* (11 s): kept; it is
    what found the `let_go` panic on 2026-12-14. 13. to 15. *the editor opens a map*, *quits cleanly*, *the folder becomes a
    project file* (9 s, one start): kept; the only run of the editor's window on CI's machine apart from the kept pictures.
    No check is dropped; two game starts are (six to four; the editor is started three times, as before).
    *Done on 2026-12-15* (`feature/memory-042`, the user: "do the mcp_build"): `mcp_build WORK PORT walk` walks
    `mcp_smoke`'s tools on the game it built (`common::walk`), and the smoke run uses it: two editor starts instead of
    three, and no editor without a window loads the whole example any more. *Still a proposal:*
    `package-smoke.sh` runs the same game, editor and agent server checks per platform: its game title and map could be
    one start as here (not looked at in this change).
  - [x] *Most play tests leave CI*, done on 2026-12-14 (`feature/ci-play-subset`): eight of the 77, named in
    `scripts/ci/play-tests.txt` and run by `scripts/ci/engine-tests.sh` (no harness change was needed: the names go to
    the test binary with `--exact`, and the script counts what ran). Still open from the note below: whether a release
    pull request runs them all once (`PLAY_TESTS=all`). The note as it was (the user, 2026-12-14: "I guess we could remove the most play tests from the CI and run only
    a few of them inside the CI, the rest is executed locally anyway"): CI keeps a small set chosen for what only its
    machine shows (the kept pictures on the software renderer, a start, a save loaded, a map change, a fight's round), named
    in one list (a filter or `RUSTPG_PLAY_TESTS_ONLY`-like switch in `tests/play/common.rs`: a small test-harness change);
    all 77 stay in the checks before merging, run locally with a card (AGENTS.md says so). To decide with the list in hand:
    which ones stay, and whether a release pull request runs them all once.
  - *The play tests themselves the same way:* which of the 77 need the whole example and which a map of a few tiles; games sharing one
    process and one loaded project where a test doesn't change it; a time budget for the job (CI's *Build, lint, test* was
    8 to 14 minutes and is about an hour with this version's figures on a software renderer).
  - *Not to lose on the way:* what only CI's machine shows (Ubuntu 22.04, the software renderer against the kept pictures,
    the pinned toolchain) and the packages run where their players are.

  **Size on disk.**
  - *Compression of the asset library and of models' textures:* the playable figures' pieces doubled in size with painted
    textures, and *Body types* adds about 190 MB to the library (accepted by the maintainer, 2026-12-12); to be measured against
    what a compressed texture costs on the card.
  - *An exported game stored compressed* (the user, 2026-12-13): the example exported for macOS is 539 MB (528 MB zipped: the zip
    barely shrinks model files and pictures) after 0.41.0's shared textures and tightened clips took about 150 MB off the library
    and the example. The exported files compressed on disk and read by the loader (lz4_flex is there), loading time measured
    before and after; an engine change in the export and the loader, to be confirmed in a short plan.
  - *One texture shared between a piece's files for different heads:* each head's file of a piece carries its own copy of the same
    texture (the Meshy-made hair, beards and helmet are fitted to 18 heads); a shared file would be stored once.

  - *The kit rebuilds every stored file again* (done 2026-12-18, in the Python of `scripts/art/kit/` alone): the causes were not the
    hair work cache the first guess named. `build.py` wrote the sha256 of the library's file with its picture put inside again
    (`kitlib.embedded`) for every fitted Meshy hair, beard, headwear and plate piece and so lost their `stored`, 281 files on each
    build (`taken_facts` keeps the manifest's entry while the library's file is the manifest's); the light robes and dresses had been
    built round the library's old plain heads before the kit kept its own (`heads/`), 10 files came out once with 32 more vertices;
    the light meshes' `light_from` key holds Blender's version, so another Blender builds them all again (same bytes). The Meshy wolf is
    `meshy` in the manifest (`MESHY_ANIMALS`, `meshy_animals`). Two full builds in a row now change nothing; the README says how.
    (The 0.02 to 4.9 cm of the dwarf woman's pieces named here before were not seen again: those files are taken from the library, not rebuilt.)

  [~] feature/water **Water: a set direction, still water, the sea** (the user, 2026-12-13: "Water flow direction. I want to be able to set the
  water flow direction for rivers and I'd like to be able to set "no flow" for lakes and small bodies of water with slight
  waves controlled by wind. And we need a more realistic ocean"). Not engine speed; a look study first, as 0.41.0's water had
  (pictures and short films of each proposal on the example's brook, pond and coast, the user chooses), then engine additions
  confirmed in a short plan.
  - *Where it stands (0.41.0, `render/water.rs`, `WaterLook`):* a water material has a speed (`flow`) and no direction: the
    field finds the course from the banks and guesses its way "toward its widest place" (a brook runs into its pond or the
    sea), which is wrong for a river that crosses a map from edge to edge or leaves a lake. Water wider than a stream stays
    still whatever `flow` says, and narrow water with `flow` above 0 always runs: a creator can't say "this pond is still"
    except by a second material. Still water drifts with one wind fixed in the shader (`vec2(0.82, 0.57)`), the same on every
    map and in every weather. The sea is the same still water with other colours: no swell, no waves coming in, no surf.
  - *A river's direction, set by the creator:* to be proposed in the study, the simplest that reads well on the canvas first:
    the way set per body of water (the editor's water tool: click a stream, choose *downstream this way* or *the other way*,
    an arrow drawn along its course), or painted as a course (a line drawn along the river that the field follows, which also
    lets a wide river run and a bend's outside run faster); stored in the map's `Meta`, not in the frozen ground part. Joined
    streams keep one way through a confluence; a waterfall or a weir as a later idea.
  - *Still water by choice:* a body of water marked *still* (a lake, a pond, a trough, a moat) whatever its material's `flow`
    and however narrow it is; the same mark the other way lets wide water run where a creator wants it.
  - *Slight waves driven by the wind:* still water's ripples follow the map's wind instead of the shader's fixed one: its
    direction and strength from the weather (a calm day nearly a mirror, a storm choppy, rain rings as now), the same wind
    that sways the trees (`PropDef::wind`) and drifts the rain, so they agree; a wind set on a map, by an action and from a
    script, and indoors and in caves none.
  - *A more realistic ocean:* the sea as a look of its own: a long swell that travels, wave lines that come in toward the
    shore, break and run up the beach as surf and draw back leaving wet sand, foam that stays a while, deeper colour and
    less of the bed far out, a horizon's haze where the sea meets a map's edge, rougher with the weather's wind; a ship or a
    pier standing in it rocked or washed round as far as the study finds worth it. Measured on a card and on a software
    renderer like every idea here (the water's shader is already the scene's dearest part where water fills the screen).
  - *Touch points when it is planned:* `WaterLook` (the sea's fields, each with its doc comment and its `SECTIONS` line), the
    field's direction (`render/water.rs` `build`, its tests of a stream's one way), the map's `Meta` and the editor's water
    tool with its script words and `map.*` commands, the weather's wind, the manual's ground and weather chapters, the
    example's brook, pond, harbour and the sea crossing (*The ship's deck* below would be built on the new sea).
  - *Status (2026-12-18, `feature/water`, built and merged into `develop` after the release of 0.42.0-alpha.1, so it is 0.43.0's):* the study (`target/kept-pictures/water-study/report.md`)
    and the maintainer's decisions of 2026-12-18 (closed water still, one way a body as proposal A set with the Terrain
    tool's *Water's way*, the brook south in the village and the forest, a map's wind for water, trees and rain with a
    storm raising it, the sea as look B with surf on every shore and a switch to turn the surf off) are built: `Map::wind`,
    `Map::water_ways`, `WaterLook::sea` / `surf`, *Set wind* and the wind's script functions, `map.water_way`. Left for
    later: a ship or a pier rocked by the swell, a waterfall or a weir.

  **Content and rules that wait for this release** (not engine speed; noted here so they are not lost).
  - *The ship's deck* moved to 0.43.0 (the user, 2026-12-16: "move the ship deck to 0.43.0, I guess it's better off there").
  - [x] *A room for Tilda to sleep in*, done on 2026-12-14 (`feature/tilda-bedroom`; content only: the back room, east of the counter, is her bedroom: bed `tilda_bed`, a barrel moved; her schedule's 22:00 stop is the bed; `plan_shop` the same). Asked by (the user, 2026-12-13: "Tilda's shop doesn't have a room for tilda to sleep in. We should
    change that in 0.42.0"): the example's `shop` gets a bedroom (its back room divided, or a floor above), her bed there and
    her schedule's night spent in it; the starter library's shop floor plan the same where it lacks one.
  - [x] *A class suggests a build* (moved here from 0.41.0's body types by the user, 2026-12-13): a fighter or a paladin starts the
    creator on *Strong*; it needs a field on the class definition (a small engine addition, to be confirmed in a short plan).
    *Done on 2026-12-17 (`feature/editor-builds`, approved that day):* `ClassDef::build` (*Suggested build*, chosen from
    the builds the races' bodies come in: `RaceDef::builds`, `body_of_build`); the creator starts on it and follows the
    class until a body is chosen by hand; fighter, paladin and barbarian suggest `strong` in the example and the starter
    library. Play test `creator::a_class_suggests_a_build_until_one_is_chosen_by_hand`.
  - [x] *The builds' loose ends* (what 0.41.0's body types left, closed by the user on 2026-12-14): the character workshop's presets
    come in each build, and a character's form offers only the builds its model's race has (content and a small change of the form,
    to be confirmed in a short plan). *Done on 2026-12-17 (`feature/editor-builds`):* the presets are the figures of
    *Change…*; a **Build** picker beside their search shows each in a build of its race (`looks::in_build`: the race's
    body of the build wearing the figure's pieces by style; the smaller change than multiplying the cards); a character's
    *Model* is a choice of its race's bodies while it is one (`form.rs`, `Refs::race_bodies`).
  - [x] *The Generate art page's examples, and what was learned about making art* (the user, 2026-12-14: "The create Art dialog has an orc_shaman example text in the input box. I'd like a good comprehensive example in the input boxes that changes to a fitting example if the category is switched. We should also update the manual with what we've learned during 0.42.0"; corrected the same day: "sorry, I meant what we've learned during 0.41.0"). Today the page (`crates/studio/src/artpage.rs`) shows one hint whatever is chosen: the id `orc_shaman` and a description of an orc shaman, also for an item icon, a painted picture, a creature or a prop's model. Each category (`ArtKind`: icon, portrait, picture, 3D character, creature, an item's model, clips, a prop's model...) gets an id and a description of its own as the hint, written as a description that works for that kind: what to name (subject, material, colours, pose or view, what to leave out), at the length that gave good results, changing when the category is switched and never overwriting what the creator typed. A small change to the editor's window (Rust: confirmed in a short plan), with a UI test that the hint follows the category. The manual's `10-art-and-sound.md` gets a part on describing art well, from what the sessions learned making the figures, heads, hair, armour, props and buildings (which words helped and which misled, one subject a request, reference pictures, what Meshy refuses, sizes and costs, what to mend afterwards by hand or by script), gathered from `Documentation/architecture.md` and the kit's notes rather than from memory. The manual part holds what was learned during 0.41.0's art work (the figures from base meshes, heads, hair and beards, armour, hoods, props, buildings, water and interiors), written in 0.42.0.
    *Status (2026-12-17, `feature/art-manual`):* the manual part is written (`10-art-and-sound.md`, *Describing art well*, from the repository's records; the records say nothing of describing water and interiors, which were made by script and shader). The hints for the page are proposed in a plan (an id and a description per category, a five-line Rust change with its tests) and wait for the maintainer's word; not ticked.
    *Hints done on 2026-12-17 (`feature/editor-builds`, approved that day):* `artpage::hint_of` gives each kind its own
    example id and description as the fields' placeholders (the painted image's and the creature's newly written, the
    3D character's without the staff); tests `every_kind_has_examples_of_its_own`,
    `the_examples_follow_the_kind_and_what_was_typed_stays`. With the manual part (merged on its own branch) the item is done.

  **The rules move to the SRD 5.2.1** (the user, 2026-12-14: "another roadmap item for 0.42.0 migration to the SRD 5.2"). Not
  engine speed; the rules follow the SRD 5.1 since 0.28 (classes, spells, monsters, equipment, combat: the library's
  definitions and the engine's rules code). A study first, then a plan weighed with the user, because it changes what
  players build and what saves hold.
  - *First a comparison, from the document itself* (the SRD 5.2 as Wizards of the Coast publishes it under CC BY 4.0; read
    it, do not write from memory): chapter by chapter what differs from what the engine and the starter library do today, as
    a table of *same*, *changed* (how) and *new*. The areas to expect: the kinds of people (there called species) and what a
    background gives, each class's features by level and its subclass, weapons and their mastery properties, feats, the
    spells' texts and lists, conditions and exhaustion, resting, monsters' stat blocks, magic items, the wording of actions.
  - [x] *The comparison is made* (2026-12-14 and 15, `feature/srd52-comparison`; two files, not in git:
    `target/srd52-study/comparison-characters.md` and `comparison-rules.md`, with the SRD 5.2.1 and Wizards' *Converting to
    SRD 5.2.1* as downloaded in `target/srd52-study/in/`; every area with its table, its content and engine lists and its
    decisions). What it says, shortest:
    - *The kinds of people and backgrounds:* ability score increases and languages leave the kind and come from the
      background, which also gives an origin feat; nine species, no Half-Elf and no Half-Orc, Goliath and Orc playable;
      four backgrounds (Acolyte, Criminal, Sage, Soldier) against the library's three (only the acolyte in both).
    - *Classes:* all twelve take their subclass at level 3 (today cleric, sorcerer and warlock at 1, druid and wizard at
      2); every caster prepares spells from a table by level (no "spells known"; paladin and ranger cast from level 1);
      fighting styles become feats (Dueling and Protection are not in the document); epic boons at level 19.
    - *Feats* are a kind of definition the game lacks (it has one, used instead of an ability increase). *Weapon mastery*
      (eight properties, learned by barbarian, fighter, paladin, ranger and rogue) is the largest new rule of a fight.
    - *Equipment:* weapons, armour and tools nearly as they are (four weapons change, the net becomes gear, musket and
      pistol are new, a few prices); of the library's 243 magic items' names about 221 carry over, 5 are renamed, 1 is
      gone, 16 are new.
    - *Rules of play:* the arithmetic stays. Changed: the actions (Magic, Utilize, Influence, Study; Hide with DC 15),
      exhaustion (minus 2 a level on every d20 test and minus 5 ft of speed, death at 6: the game has 5.1's table),
      surprise (disadvantage on initiative: the game skips the first round), grapple and shove (a saving throw), a long
      rest gives back all hit dice (the game half), heroic inspiration (new), one spell with a slot a turn.
    - *Spells:* all 159 of the library exist in 5.2.1, two under new names (Shining Smite, Befuddlement); by a measure of
      shared words 51 are unchanged, 43 changed in a field, 43 reworded, 20 rewritten (about 90 texts were read, the rest
      only measured); 180 spells of the document are not in the library, 20 of them new to the SRD.
    - *Monsters:* a new stat block layout; of the library's 329 blocks 305 have a counterpart with the same challenge
      rating (armour class differs in 55, hit points in 130), 26 are renamed, 24 have none (among them Orc, Drow,
      Duergar, Lizardfolk, the lycanthropes' and vampires' forms), 25 are new. Traits and actions were compared only for
      the 18 the example uses.
    - *Poisons, diseases, traps:* poisons mostly the same (one renamed, three changed); diseases become three magical
      contagions; curses are a rule of their own.
    - *Attribution:* one exact statement, and no other attribution to Wizards; where 5.1's stands today is listed in the
      file. Whether both statements may stand together the documents do not say (the licence's own text was not read).
    - *How far it can be trusted:* read from the document with pages or headings; checked here by sampling (the names
      that left, the subclass level, exhaustion, the renamed spells). Not word by word: class features (by name and
      level), most spell texts, most monsters' traits. The files mark their own unsure cells, and the engine functions
      they name are pointers to confirm when a part is planned. The SRD 5.1's text was not at hand: "today" is what the
      repository does.
    - *The decisions it leaves the user* (each with its table in the files): 5.2 instead of 5.1 or both selectable; the
      half-elf, the half-orc and the monsters without a counterpart that the example and the kit use (kept as the game's
      own, or dropped); the library's own backgrounds (farmhand, wanderer); the subclass at level 3 and casters that
      prepare, both breaking for saves and for the example's people; weapon mastery, feats and heroic inspiration as
      engine additions, each a plan of its own; Dueling, Protection and what else left the document; firearms; the 180
      spells and 16 magic items the library lacks, now or later; the example's fights rebalanced after the monsters' new
      hit points.
  - **Decided by the user on 2026-12-15:** the SRD 5.2 *instead of* 5.1 (no second ruleset to choose); the half-elf, the
    half-orc and the monsters without a counterpart are *removed*; breaking saves and the example's people is accepted
    (subclass at level 3, casters that prepare: a **Breaking:** line); weapon mastery, feats and heroic inspiration are
    *added* to the engine; the example's fights are rebalanced. Defaults taken where nothing was said (say so to change
    them): what else left the document leaves with it (Dueling, Protection, the spell and item names that went); the
    library's own backgrounds (farmhand, wanderer) stay as the game's own in 5.2's shape (ability scores, an origin feat)
    beside the document's four; musket and pistol go into the library but into no shop of the example; the 180 spells
    and 16 magic items the library lacks are the last part, after everything that exists is right.
  - **The parts, in this order** (a branch each, merged into `develop` after the local checks; the engine additions named
    above are agreed, a part's other Rust changes are still said in a short plan first; every part ends with the nine
    languages complete, the manual's `09-gameplay.md` current and a played check on the example):
    - [x] *1 Rules of play* (`feature/srd52-rules`; engine): exhaustion as minus 2 a level on d20 tests and minus 5 ft,
      death at 6; surprise as disadvantage on initiative; grapple and shove by saving throw; a long rest gives back all
      hit dice; Hide against DC 15; one spell with a slot a turn; the actions' new names; heroic inspiration.
      *Planned from the code on 2026-12-15* (`target/srd52-study/plan-rules-of-play.md`, read only, nothing run; each
      rule with the document's text by heading, today's code by file and line, the smallest change, the content that
      depends on it). Its order, each step green: one spell with a slot a turn (nothing limits it today), all hit dice
      on a long rest, the actions' names, Hide against DC 15 (the code is in three places), surprise as disadvantage on
      initiative, grapple and shove by saving throw, exhaustion (2 a level on d20 tests, 5 ft a level), heroic
      inspiration (the large one). With them: stunned no longer stops movement, the grappled's disadvantage,
      incapacitated and invisible on initiative, Dodge, knocking out, thirst and hunger's thresholds. Found on the way:
      `set_exhaustion`, disease symptoms and Frenzy give exhaustion without the death check at level 6; the built-in
      rules texts (`srd/rules.ron`) are 5.1's and need 5.2.1's wording.
      **For the user to decide (defaults taken until then):** (a) how heroic inspiration is spent: default, by itself
      on the hero's first failed d20 test, with an option *Keep it* that lets the player arm it in a fight's class
      window; (b) Influence and Study as actions of their own: default no (the game has no attitude model for them).
      **Done on 2026-12-16** (CHANGELOG, *The rules of play by the SRD 5.2.1*): the eight steps and everything named with
      them, plus a stable creature coming to after 1d4 hours, the concentration DC capped at 30, resistance and
      vulnerability in the document's order, a prone target by range for shots too, the conditions' rules texts in the
      character window in every language. Defaults taken: grapple and shove keep their entries in the action bar and
      cost one attack of the Attack action; a player-controlled stunned fighter may walk (the AI's skip their turn);
      a hider is also found at the start of a foe's turn when its passive Perception reaches the Hide total; a long
      rest runs timed conditions down by the hours rested; a knocked-out foe keeps its old end (defeated, gone when the
      map is left) with 1 HP; heroic inspiration only for the hero (no rider of Human or Fighter: parts 3 and 4); with
      *Keep it* it is armed only in a fight (it stays armed until spent). Left for their parts: squeezing and moving
      through creatures, weapon mastery, feats, the attribution, damage outside fights, encounter budgets, variant
      encumbrance.
    - [x] *2 Feats* (`feature/srd52-feats`; engine: a kind of definition with its form, schema, references and agent
      tools; content: the document's feats, the fighting styles as feats, the epic boons).
      **Done on 2026-12-16** (CHANGELOG, *Feats by the SRD 5.2.1*): `defs/feats.ron` with category, prerequisite,
      *Repeatable*, ability score increase, proficiencies, effects and icon; the choice `Feat { category, any }` replaces
      `AbilityScores` and the fighting style options (Dueling and Protection gone, with the Protection reaction); the
      level-up window and the creator offer what the character qualifies for, with the feat's text, and add its rows;
      `give_feat` / `has_feat` / `feats()`, *Has feat*, *Give feat*, `feats=`; the 17 feats with icons in the starter
      library and the example. Six effects added: `InitiativeProficiency`, `SavageAttacker`, `GrappleAdvantage`,
      `IgnoreResistance`, `SlotChance`, `HitOnMiss`. Defaults taken: *Ability Score Improvement* and *Epic Boon* offer any
      feat the character qualifies for after their own category (the document's "or another feat"); a given feat takes
      the first options of what it asks. Left as text (for later parts or never): Alert's initiative swap, Magic
      Initiate's spells (part 3, with backgrounds), Grappler's Punch and Grab and Fast Wrestler, the boons of
      Dimensional Travel, Fate and the Night Spirit beyond their increase, Irresistible Offense's Overwhelming Strike.
    - [x] *3 Species and backgrounds* (`feature/srd52-origins`): ability scores, languages and an origin feat from the
      background; nine species with Goliath and Orc, half-elf and half-orc removed (the example's people who were one
      become another kind); backgrounds Criminal, Sage, Soldier beside the acolyte and the game's two; the creator's steps.
      **Done on 2026-12-16** (CHANGELOG, *Species and backgrounds by the SRD 5.2.1*): backgrounds with three ability
      scores (+2/+1 or +1 each, at most 20), an Origin feat with its preset picks, two skills and a tool, languages to
      choose and equipment or 50 GP (the feature text gone); Acolyte, Criminal, Sage, Soldier, Farmhand (Skilled),
      Wanderer (Alert, one more language); the creator places the points, takes gold or gear, picks the languages
      (Common and two) and has a *Feats* step for the background's feat and a human's *Versatile* one; Magic Initiate
      gives its cantrips at will and its level 1 spell once a long rest without a slot; the nine species with their
      traits (lineages, ancestries and legacies as choices, traits by option and level), no ability increases and no
      languages of their own; the human's Resourceful, Skillful and Versatile; orc and goliath heroes (the orc on the
      former half-orc figures, the goliath on the human's strong and heavy builds, taller and grey); half-elves,
      half-orcs and the 5.1 subraces gone with their models and files; the sheet lists race traits and feats. Engine
      additions: `RaceTrait.choice` / `level`, choice kinds `Feat` / `Size` / `Spellcasting`, `Resource.proficiency`,
      `FeatureEffect::InspirationOnLongRest`, `ActEffect::Breath.line`, `ActEffect::Spell.ability`, `FeatDef.spells`
      (`FeatSpells`), the reshaped `BackgroundDef`, `CharacterCreation.languages` / `language_choices`; a race's or
      feat's spell action aims by the spell (heal or help: the caster or an ally; harm: a foe). Defaults taken: the orc
      uses the `half_orc*` bodies (ids kept), the goliath hand-written human builds (no new kit figure); Farmhand takes
      Skilled and land vehicles, Wanderer Alert and cartographer's tools; *Versatile*'s feat options are not followed
      by renames (it names none: all Origin feats); Hellish Rebuke is a class action on the hero's own turn (no
      reaction); the example had nobody who was a half-elf or half-orc (its orcs stay orcs, in their own faction).
      Left as text: Faerie Fire, Prestidigitation, Druidcraft, the gnome lineages, Thaumaturgy, Ray of Sickness, the
      goliath's fire, frost, hill, stone and storm ancestries, Large Form, Powerful Build, Naturally Stealthy,
      Adrenaline Rush's temporary hit points, Trance's four-hour rest; Draconic Flight is a 30 ft fly speed for ten
      minutes. The kit's `build.py` / `apply.py` were not run again (only the half-elf's entries left their sources).
    - [x] *3c The background and the scores on one step* (`feature/creator-origin-step`; the user, 2026-12-16: "With
      the new SRD Rules, we should combine the stat window and the background window in the creation wizard into one
      window, because the backgrounds affect the stats"). Done on 2026-12-16: the creator's *Background and ability
      scores* step (one step fewer): the background, the method and a line an ability (base, the race's bonus when a
      project's race gives one, the background's increase as a button, total, modifier) and the *Increase* row on the
      left; gold or gear, languages, the race's choices and expertise on the right, with what the background or the
      selected row gives under them. Another background moves the increase at once; an increase or a point that would
      pass 20 is refused with a line saying which ability. Autoplay `increase ABILITY` and `clickpx X Y`.
    - [x] *4 Classes* (`feature/srd52-classes`): each class's features by level from the document, the subclass at level
      3, prepared spells by the class's table, paladin and ranger casting from level 1; the example's people rebuilt.
      **Done on 2026-12-16** (CHANGELOG, *Classes by the SRD 5.2.1*): the twelve classes' features by level, names, texts
      (English, German) and numbers; every subclass at level 3 (ids kept); every caster prepares by its table with the
      class's changes (`PrepareSwap`), always prepared subclass spells, cantrips by the table, rituals from what is
      prepared; starting equipment A, gold B as the store's budget; skills, training and saves by the document; the
      priest's picks made again. Fixed on the way: the sheet's initiative with Alert, the Fighting Style feats on the
      sheet, a species' or feat's teleport asking for its tile, the creator store's purchases worn. Engine additions:
      `PrepareSwap`, `WorldState::prepare_swaps`, `ClassFeature::requires`, `FeatureChoice::Spells`,
      `Recharge::OneOnShortRest`, `FeatureEffect::PersistentRage`, `ExtraDamage::reckless`, `Act::spend`,
      `ActEffect::Power`, `ActTarget::Tile`, several `Basic` acts joined by commas; autoplay `prepare` / `unprepare`.
      Defaults taken: option A's coins are not given (option B's gold is the store's budget); Blessed Warrior and
      Druidic Warrior are not offered; Thaumaturge's and Magician's extra cantrip, Mystic Arcanum and the spells the
      library lacks (23, named in their features) are text; Relentless Rage brings 1 HP back; changes of prepared spells
      don't expire; rage lasts 100 rounds; Deflect Attacks only against ranged attacks; Primal Strike's damage is
      thunder; Primal Knowledge and Scholar choose from every skill the hero is proficient in (or not), not the class's
      list. Text only: the list in the manual's *SRD rules*, *Classes* (weapon mastery for part 5). Class level and
      character level were one number (`player_level`) until part 4b separated them.
    - [x] *4b Multiclassing* (`feature/srd52-multiclass`; the user, 2026-12-16: "We should add multiclassing, I gues
      players would expect that"): a level in another class at a level-up, by the document: 13 in the abilities both
      classes name, the proficiencies a second class gives, spell slots of several casters counted together, what each
      feature counts (class level or character level). After *4 Classes*, on which it builds. Done on 2026-12-16:
      `WorldState::more_classes` (the first class keeps the levels the others lack), the level-up window's *Class* row
      (the class of the last level preselected, prerequisites `ClassDef::multiclass` / `multiclass_any`), a later
      class's hit points by its die and its `multiclass_proficiencies` / `multiclass_skills`, features by each class's
      level merged (`ClassTraits::of_classes`: attacks the most, a resource of two classes the larger), the Multiclass
      Spellcaster table and Pact Magic apart, prepared spells per class, hit dice by their sides, the rules setting
      *Multiclassing* (on), script `classes()` / `class_level(class)`, autoplay `levelup class ID`; party members too.
    - [x] *5 Weapon mastery and equipment* (`feature/srd52-mastery`; engine: the eight properties in a fight and who
      learns them; content: the four changed weapons, the net as gear, musket and pistol, prices, the magic items
      renamed or gone).
      **Done on 2026-12-16** (CHANGELOG, *Weapon mastery and equipment by the SRD 5.2.1*): `Weapon::mastery`
      (`defs::Mastery`) on every simple and martial weapon; the eight properties in fights (`turns/mastery.rs`, each
      said in the log); who knows how many (`FeatureEffect::WeaponMastery` on the five classes' features, the class
      table's `weapon_mastery`; `FeatureEffect::TacticalMaster`); the hero chooses on the character sheet (K, then M:
      a list of the kinds), changes after a long rest (barbarian and fighter one, the others all); the item's line
      names its mastery; `status` `masteries=`, autoplay `mastery`. Content: the lance, trident, war pick and warhammer
      by 5.2.1, the net as gear thrown instead of an attack (DEX save), musket, pistol and firearm bullets (kit models),
      caltrops, priest's pack and rope; five magic items renamed (ids kept), three rarities, the Restorative Ointment
      gone. Heavy by STR / DEX 13 instead of size. Defaults taken: places not chosen follow the weapons in hand; a new
      hero has no change until its first long rest (it fills its free places freely); Tactical Master's property is a
      standing choice in the list, not asked per attack; party members use their held weapon's mastery and don't
      choose; magic items keep their ids; musket, pistol and bullets are in the starter library only. The Weapon
      Master feat is not in the SRD 5.2.1 (no feat gives mastery yet).
    - [x] *6 Spells* (`feature/srd52-spells`): the library's 159 against the document's text (two renamed), in every
      language; what a changed text needs of the engine is listed first. Done on 2026-12-16: the comparison in
      `target/kept-pictures/srd52-spells/differences.md` (8 the same, 67 changed in their numbers, 84 in their text);
      engine: `SpellCast::AfterHit` (a smite asked after a melee hit), `SpellPart::WeaponAttack`, `Repeat` (a save at the
      end of each turn, *then* a second condition), `Again` (later uses without a slot), `Drain`, buffs `NoHealing`,
      `Exposed`, `DamageDie`, darts rolled one by one, Counterspell's CON save; renamed *Shining Smite* and
      *Befuddlement*. Defaults chosen: a choice of a damage type takes the list's first, Misty Step keeps 30 ft to the
      aimed tile, Power Word Stun stuns any target, Prismatic Spray 12d6 of one kind, Magic Weapon +1 at every slot, a
      cantrip on a scroll is cast; the rest that stays text is listed in the manual's *The SRD rules*. Other languages
      than English and German translate only the runtime's own new texts (spell texts are content: German only).
    - [x] *7 Monsters* (`feature/srd52-monsters`): the 305 with a counterpart get its numbers, traits and actions, 26
      their new names, the 24 without one leave (the example's and the kit's uses replaced first), the 25 new ones
      arrive where a kit figure fits. Done on 2026-12-16: the comparison in
      `target/kept-pictures/srd52-monsters/differences.md`; all 330 blocks of the document in the library (359
      characters with one), 34 ids renamed (the lycanthropes', the vampire's and the succubus's true forms take the
      block's id, their other forms keep theirs), 9 removed (drow, duergar, lizardfolk, deep gnome, the diseased giant
      rat, four swarms; the example's rat nest has giant rats), 18 new on kit figures; engine: `StatBlock::initiative`,
      `gear`, `FeatureKind::BonusAction`, proficiency to +9 for CR 21-30; `npcs.ron` the 26 humanoids. Defaults chosen:
      the goblins and orcs keep their ids with the Goblin Warrior's and the Tough's blocks; a creature's spells are
      innate as 5.2.1 writes them, those the library lacks stay text; expertise counts as proficiency; "Medium or Small"
      is Medium; the swarm of insects flies (climb or fly); the document's typos read as meant (the archmage's XP 8,400).
      The example's tough bandits and orc chief keep their own hit points for part 9.
    - [x] *8 Poisons, contagions, curses* (`feature/srd52-hazards`).
      **Done on 2026-12-16** (CHANGELOG, *Poisons, contagions, curses and traps by the SRD 5.2.1*): the fifteen poisons
      and the Potion of Poison by 5.2.1 (Drow Poison renamed *Spider's Sting* with a new id, as the editor's rename
      would: the id named the old poison; the basic vial named *Basic Poison* by name only: its id says nothing of the
      old name); an injury poison is a Bonus Action in fights; Basic Poison coats three pieces of ammunition. Diseases
      are magical contagions (the document's three, Rat-Bite Fever kept as the game's own): saves after long rests or
      at dawn, counted successes, immunity, a fit only with exhaustion, Sight Rot ended by magic that ends blindness;
      the word changed in the runtime's nine languages, the editor, the manual and the German content (the code, ids
      and script names keep *disease*). Curses: `Buff::Curse`, *Remove Curse* (new spell), Greater Restoration,
      `Action::LiftCurse`, script `curse` / `remove_curse` / `has_curse`, `MagicItem::cursed` binding attunement (four
      library items). Traps: the eight sample traps at 5.2.1's DCs and damage, scaled by the hero's level, the darts'
      repeated rolls and three springs in all, disarm DC 1 = made safe once found; falling prone only when it hurt.
      Defaults taken: Torpor is 15 ft slower for 14 hours (the document's halved speed as half a walker's 30 ft; 4d6 hours
      as their average); Greater Restoration ends a condition, a level of exhaustion and every curse at once; trap ids
      kept (names changed); the renamed poison's icon and model keep their file names; Crawler Mucus, Burnt Othur
      Fumes and Pale Tincture keep fixed durations; disarming stays DEX with Thieves' Tools. Text only: Harvesting
      Poison, contagions spreading, Sight Rot's ointment, Cackle Fever's laughter ended early, what a curse does beyond
      binding (monsters' curses, demonic possession), the cursed items' own curses. Environment: falling fixed;
      burning (three rounds instead of until put out), dehydration and malnutrition kept; extreme cold and heat, frigid
      water, heavy precipitation, high altitude, slippery and thin ice, strong wind not in the game (listed in the
      manual); suffocation and swimming wait for 0.43.0. Left for part 7: the Goblin Poisoner's arrows still deal the
      5.1 basic poison's DC 10 CON or 1d4 in its stat block.
    - [x] *9 The example rebalanced and the attribution* (`feature/srd52-example`): every fight of the example played
      against the new numbers; the SRD 5.2's attribution statement in the credits, the editor's About and the manual in
      place of 5.1's.
      *The attribution half is done* (2026-12-16, `feature/srd52-attribution`): the SRD 5.2.1's statement word for word
      (`srd::ATTRIBUTION`) in the credits, `srd_attribution()`, exports and packages as `SRD-5.2.1-ATTRIBUTION.txt`, the
      starter library, README and the manual; every "SRD 5.1" that is no history names 5.2.1 (manual, editor, agent
      tools, comments). The editor has no About window naming the SRD (none to change).
      *The fights half is partly done* (2026-12-16, `feature/srd52-example`; the example also has all 160 spells now).
      Expected levels (from the quests' XP, 1,450 in all, and the XP of the foes; the SRD's levels are 300 / 900 / 2,700 /
      6,500 XP): Whisperwood level 2, the old mine and its depths level 3, the Wilds level 4 (the orc camp too). SRD 5.2.1
      XP budget per character at that level (Low / Moderate / High): level 2 100 / 150 / 200, level 3 150 / 225 / 400,
      level 4 250 / 375 / 500. The engine's own *Medium* (L/4) is the SRD's Low at level 2, below it at level 4. Changed:
      rat den 4 to 3 rats and moved west (100 to 75 XP: Low), wolf hollow moved north-east (it stood on the goblin camp:
      one fight of 300 XP, High is 200), now Hard for two wolves and two rats at most (150: Moderate), goblin camp two
      goblins and the poisoner (150: Moderate, as before), orc camp one orc and one orc woman beside the chief
      (one patrol orc off duty: 800 XP before, 400 after), Grumbold the Bugbear Warrior's numbers (CR 1, 200 XP, was 30 hit
      points worth 700 XP), the lair's cultist the SRD's Cultist (25 XP, was a Fanatic of 450: the lair was 650 XP). Not
      done: a High fight in every area (a lone level 2 fighter lost to 150 XP of goblins and to three wolves; only a
      caster won the small ones), a measurement with the companions (Finn, Dagny, the guard) and the Wilds' fifty groups
      (Medium, 100 to 200 XP: below the SRD's Low at level 4) are not tuned; `turn attack` in the autoplay harness walks
      and rarely strikes for a melee hero against archers, so fighter results there are not trustworthy.
      *Measured with the SRD 5.2.1's levels* (2026-12-17, `feature/encounter-levels`): the engine's levels are the SRD's
      Low / Moderate / High (XP budget per character, levels 1 to 20, times the party); `turn attack` walks round walls
      to a foe out of reach (it stood still: the harness's fighter results before were not the rules'). Intended party:
      the hero with Dagny (who levels with the hero; she now brings her chain shirt and shield, AC 16, was 11). Groups
      keep to about two creatures a member (the SRD's *Many Creatures*): eight rats or a goblin boss with two worgs
      killed the pair at their budget. Every fight played by autoplay with a fighter and a wizard, with Dagny and alone,
      five seeds each (wins of 5; hero alone in brackets, fighter / wizard): Whisperwood (level 2): Rook and his rats
      (placed, as the bandits, the cart bandits and the ogre) 5 / 5 (5 / 4), rat den Low 5 / 5 (1 / 0), goblin camp Moderate 5 / 5 (3 / 0), wolf hollow High 5 / 5 (5 / 5),
      the bandit chief 5 / 4 (4 / 0), the cart bandits 5 / 5 (4 / 4). Old mine (level 3): the north hall (its rats, the
      cultist, Grumbold, the nest joining: the mine's High) 2 / 5 (0 / 0), the rat nest Low 5 / 5 (3 / 0), the lake Low
      5 / 5 (5 / 2), the spider lair Moderate 3 / 3 (2 / 0). The Wilds (level 4): goblins Low 5 / 5 (4 / 0), goblin
      scouts Low 4 / 5 (4 / 0), giant rats Low 5 / 5 (3 / 0), wolves Low 5 / 5 (5 / 5), bats 5 / 5 (5 / 5), the ogre
      5 / 5 (5 / 2), the orc camp High 4 / 4 (5 / 4). *Not met:* the spider lair (6 of 10 with Dagny: the lake's group
      joins it when the lair is reached first) and the fighter in the mine's north hall (2 of 5; the wizard 5 of 5,
      measured before the nest lost a rat). A lone hero loses most Low fights of many creatures (rats, goblins) at
      these levels: the SRD's budget for one character still allows four rats. The road's and the ship's journeys are
      Low and were not played.
      *The mine's two hard fights tuned* (2026-12-17, `bugfix/mine-fights`; the maintainer's decision: fights are tuned to the
      SRD's Moderate for the party the story gives at that point, hero and Dagny, one High per area; a lone hero is not the
      target and stays the maintainer's question). Replayed with the hero at level 3 equipped (iron sword, chain shirt and
      shield; a wizard with a dagger) and Dagny (chain shirt and shield), five seeds each, wins of 5, fighter / wizard,
      before: spider lair 2 / 1, north hall (Grumbold, the cultist and the rats, the hero standing among them) 0 / 3;
      after: spider lair 5 / 5 (a giant wolf spider beside the lair's own; the zone moved east and the lake's narrowed, twelve
      tiles apart: the lake's bats no longer join it), north hall 5 / 5 (one giant rat; the rat nest's zone smaller in the
      south-west corner), the fighter ending with 1 to 25 of 25 hit points. Both targets met.
    - [x] *10 What the library lacks* (`feature/srd52-more`): the 180 spells and 16 magic items. Done (the *later* list is empty since the engine pieces' part 3, below): 36 of the 179 missing spells and 10 of the 16 magic items are built (library 196
      of 339 spells, each cast in play); 103 spells are *text* (no game system behind them, among them *Purify Food and Drink*:
      the game has no spoiled food) and 40 are *later* (a small generic engine addition each: the two *Detect* spells need a
      boon that always lands on the caster, *Searing Smite* a `Repeat` bound to a mark instead of a condition). Items not built: *Energy Bow*, *Gloves of Thievery*, *Hat of Many
      Spells*, *Weapon of Warning* (later), *Potion of Longevity*, *Sending Stones* (text). The tables with the reason for each
      are in the manual's `19-srd-rules.md`, *What the library still lacks*. *Since then* (the later spells' engine pieces, part 1 of 3, 2026-12-17: `SpellPart::Push`, `Mode`, `Only`, `Kill`, `Buff.on_caster`, `Repeat.start`, `Buff::Compelled` / `Retaliate`): 15 of the 40 *later* spells are built (library 211 of 339; 103 text, 25 later); *Reverse Gravity* (no height on the grid) and *Magic Circle* (no spell-made zone) stay later. Part 2 of 3 (2026-12-17: `SpellPart::Travel` with marked places, `SummonScale` on `Summon`, `Lasting.ward` / `no_magic` / `keep_out`, `Buff::Advantage` / `Guarded`): 16 more are built (library 227 of 339; 103 text, 9 later); *Wind Walk* stays later (between maps it would be a faster journey, which `Travel` doesn't make; on a map it is *Fly*). Part 3 of 3 (2026-12-17: `SpellPart::Burst` / `ExtraTurns`, `Buff::Levitated`, `Lasting.prop` / `cage` / `passable` / `moves`, `FeatureEffect::CheckBonus` / `Warning`, `ItemSpell.list` / `check` / `slot_cost` and `MagicItem.mishaps`, travel spells moving the caster on the map in a fight, a minute's spell as a fight's opening): the last 8 are built (*Ice Knife*, *Levitate*, *Magic Circle*, *Forcecage*, *Prismatic Wall*, *Reverse Gravity*, *Time Stop*, *Tsunami*; library 235 of 339; 104 text, 0 later), *Wind Walk* went to text, and the four magic items are built (*Energy Bow*, *Gloves of Thievery*, *Hat of Many Spells*, *Weapon of Warning*: 14 of the 16; *Potion of Longevity* and *Sending Stones* stay text). The engine pieces the *later* spells waited for,
      by how many each frees: a choice made at casting (a mode or a damage type: *Enlarge/Reduce*, *Eyebite*, *Conjure Minor
      Elementals*), forced movement (*Gust of Wind*, *Compulsion*, *Irresistible Dance*, *Telekinesis*, *Reverse Gravity*), a
      spell stat block that grows with the slot (*Find Steed*, *Giant Insect*, *Summon Dragon*, *Animate Objects*, *Conjure
      Elemental*, *Conjure Fey*), a teleport to a map and spawn (*Teleport*, *Teleportation Circle*, *Word of Recall*, three
      more), spell-made props (*Prismatic Wall*, *Forcecage*, *Tsunami*), a creature-type filter (*Animal Friendship*, *Dispel
      Evil and Good*, *Magic Circle*), a buff for saves of all kinds or spell immunity (*Holy Aura*, *Globe of Invulnerability*,
      *Antimagic Field*, *Antilife Shell*, *Foresight*), a kill by hit points (*Power Word Kill*, *Divine Word*), retaliation
      on a melee hit (*Fire Shield*), an attack and an area save in one spell (*Ice Knife*), extra turns (*Time Stop*) and
      *Levitate*.
      **Approved on 2026-12-17:** all the *later* engine pieces named above, built in three parts (`feature/spell-pieces-1`,
      `feature/spell-pieces-2`, `feature/spell-pieces-3`); the spells they free are then built as library content.
  - **Added by the user on 2026-12-15** (after the parts above were planned; each a part of its own, the audit before the
    rule changes so they take its findings in):
    - *The document's name:* the current document is the **SRD 5.2.1** (https://www.dndbeyond.com/srd; the comparison
      was already read from it). The game's attribution, the editor's About, the manual, the CHANGELOG and this block say
      5.2.1: the CC BY 4.0 notice cites the exact version.
    - [x] *The whole engine checked for SRD conformity* ("we should also check the whole game engine for SRD conformity
      and make sure all the pre-srd rules are adapted to SRD conformity"). First an audit, read only: every rule the
      engine applies against 5.2.1's text, not only what the comparison of 5.1 with 5.2.1 lists (attack and damage rolls,
      armour class, saving throws, conditions, movement, resting, hiding, death, experience and levels, monsters' turns,
      the turn order). Then every pre-SRD mechanic replaced by the SRD's rule or listed with the reason to keep it, for
      the user: the pre-SRD character fields (`max_hp`, `damage`, `weapon`, `defense`, `touch_effect`, `windup`: removed,
      "every character has a stat block now"), leftovers of the real-time fights, home-made formulas. Where the engine
      differs on purpose (a tile as 1.5 m, what a computer game can't play as written): one list in the manual.
      *The engine half is done* (2026-12-16, `feature/srd-conformity`; CHANGELOG, *The engine checked against the SRD
      5.2.1*): of the user's answers, 0 HP outside fights by the fight's rules (the party's turns without foes: death
      saves, healing, stable, game over on the third failure), the double damage on an unaware foe removed with the
      other real-time leftovers (flat *Defense* outside fights, knockback, the moment of protection), variant
      encumbrance removed, a knocked-out foe waking after an hour, *Keep it* armed from the action bar outside fights;
      of the audit's other findings, the travel pace, potions as a Bonus Action, experience from the stat block and the
      corner rule's comment; the deliberate differences are one list in `19-srd-rules.md`. Encounter levels Low /
      Moderate / High followed (`feature/encounter-levels`). *Done* (2026-12-17, `feature/srd-fields`; CHANGELOG, *Every
      character fights by its stat block*): the pre-SRD fields are gone (a character's `max_hp`, `damage`, `weapon`,
      `defense`, `touch_effect`, `windup`, `xp`; a weapon's `damage`, `cooldown`, `reach`, `arc`, `knockback`,
      `two_handed`, `crit`; a shot's `speed`; armour's `defense` and `speed`) with the fallback stat block: a combatant
      without one fights as the SRD's commoner and the project check offers *Give it the commoner's stat block*; the
      character window, the HUD and the bestiary say the SRD's numbers. *Kept, and why:* whether a character fights at
      all (it was `max_hp` above 0: villagers and animals must stay bystanders nothing harms, and the player's character
      switches fights off for a game without them) as `combatant`; the look of a long weapon (a reach above 1.4 tiles:
      held in both hands, thrusting; the SRD's spear has no *Reach*) as `long`; a character's walking speed in pixels a
      second outside fights (fights use the stat block's feet); a shot's range in tiles (the item's only range).
    - [x] *Deities and pantheons* ("The SRD 5.2 dropped deities and pantheons, but they are still important for clerics.
      We should give game creators a possibility to define gods and pantheons for players to choose from. We should also
      include an example pantheon with a handfull of gods for the example project (not the starter library) and include
      the deity choice in the character generator for clerics"). Gods are definitions of their own: name, title,
      description, alignment, the domains they stand for, a holy symbol (the definition's own icon); pantheons group
      them, several a project. The character generator has a step to choose a god: **a cleric must choose one**
      ("Clerics are not strictly required to worship a god either, they can serve a pantheon, cosmic force or philosophy
      as an alternative. For the sake of simplicity I would restrict them to Gods for now"), **every other class may
      choose one or none** ("paladins may choose no deity and have any alignment. All characters should be able to chose
      a god optionally": a paladin's power comes from the oath); a project setting names the classes that must. The
      choice shows on the character window and can be read, set and tested from scripts and events (a priest's dialog,
      a shrine). A god's domains only describe the god (5.2.1 has one cleric subclass, Life Domain); choosing a god has
      no rule effect of its own: what a faith does is the creator's content. The example: an invented pantheon of a
      handful of gods, one of them lawful good (no names from D&D: CC BY covers the SRD's text only), and one use of it
      in play (a shrine that blesses its god's followers). *Later idea:* a cleric serving a whole pantheon, a cosmic
      force or a philosophy.
      *Done* (2026-12-17, `feature/deities-alignment`; CHANGELOG, *Alignment and gods*): gods are a definition kind
      of their own (`defs/gods.ron`, *Characters › Gods*, not a library asset), a pantheon a name on its gods (no
      definition of its own: it has nothing besides its name); the creator's step *Alignment and god*, a cleric (the
      project's *Classes that must choose a god*) held there until it chooses one, a cleric taken later by
      multiclassing asked in the level-up window; the sheet shows it; the condition *Worships*, the action *Set god*,
      `god()` / `worships()` / `set_god()` / `god_alignment()`. The example's *Ember Court* (six gods, Solenna the
      Hearthkeeper lawful good), Brookwen's shrine and her priest Brother Ansel in the chapel (the village follows her). *Left:* the later idea
      above (a whole pantheon, a force or a philosophy as a cleric's faith).
    - [x] *Alignment* ("We should also include Alignment in the character generator and add possibilities to use these in
      scripts, conversations and other interactions. For example: in a dialog there could be alignment dependent choices
      on the alignment or parts of the alignment (good, neutral, evil or lawful, neutral, chaotic or combinations of
      that)"). The hero has an alignment of two axes (lawful / neutral / chaotic, good / neutral / evil), chosen in the
      character generator (a step a project can switch off), shown on the character window; no class restricts it. One
      condition, *Alignment is...*, tests the whole or one axis or a set of them ("any good", "not evil", "lawful good");
      a dialog's choice can carry it; script functions read the alignment or an axis and change it. Gods, companions
      and characters with a stat block use the same two axes in place of today's free text (`StatBlock.alignment`), so
      a temple can compare the hero's with its god's. A god does not restrict the alignment nor the other way round: in
      the example one priest remarks on a mismatch.
      *Done* (2026-12-17, `feature/deities-alignment`): the hero's alignment (the creator's step, switched off by
      *Ask the hero's alignment*; the sheet), the condition *Alignment is...* (law and morality words, none = any,
      negated = not), the action *Set alignment* (both axes or one), the script functions; `StatBlock.alignment` is the
      same type (**Breaking**: free text gone; old words still read, anything else as *Unaligned*), the libraries and the
      SRD's humanoids converted, shown translated in the bestiary. Brother Ansel remarks on a hero's alignment or god
      and offers a good and an evil hero another answer. *Left:* a choice's options carry no condition of their own (a
      choice per case inside an *If*, or a script, as Ansel's); a companion's own alignment is its stat block's, not
      shown on its sheet.
  - **Answered by the user on 2026-12-16** (the audit's questions, `target/srd52-study/audit.md` section 13): damage
    outside a fight goes through the fight's rules (death saves; game over on the third failure); encounter levels
    become the document's Low / Moderate / High (**Breaking** for zones); the double damage on an unaware enemy outside
    a fight is removed; **variant encumbrance is removed**; the pre-SRD character and weapon fields leave in one branch
    (`feature/srd-fields`); a knocked-out foe wakes after about an hour of game time; Heroic Inspiration kept by hand
    can be armed outside a fight too; **multiclassing is added** (part 4b); crafting stays instant, crossing a wall's
    corner stays allowed, suffocation and swimming wait for 0.43.0's water (each listed in the manual as deliberate).
  - *What is content and what is engine:* most of it is definitions in the starter library and the example (classes'
    levels, spells, items, monsters, their translations in nine languages); every rule the engine's code decides (attack and
    damage, conditions, rests, checks, class features with code of their own) is listed with the smallest generic change, each
    confirmed in a short plan. Metric units for all languages but English stay (0.39.0's decision).
  - *Decisions that are the user's* (to be asked with the comparison in hand): whether 5.1 stays selectable as a ruleset
    beside 5.2 or is replaced; what happens to kinds and options the SRD 5.2 no longer has while the example uses them (to
    be read from the document: which kinds of people, subclasses, spells and monsters left or were renamed); whether the
    example's story characters and their fights are rebalanced; old saves (not kept before 1.0.0, a **Breaking:** line).
  - *Attribution and names:* the attribution line the SRD 5.2 asks for in the game's credits, the editor's About and the
    manual (beside or instead of 5.1's, as the licence says); no trademarks, as before.
  - *Touch points when it is planned:* the starter library's defs and `lang/*.ron`, `scripts/` that generate SRD data if
    any still do, the engine's rules modules and their tests, the character creator's steps, the manual's `09-gameplay.md`
    and the field reference, the fixtures only with the user's word.

  - [x] *Props placed freely* (`feature/free-placement`, asked on 2026-12-16: "The shelves (for example in the elders
    house) could be placed nearer to the walls … enable props to be freely placed instead of placing them on tiles. The
    rotation could also be free"). *Design* (study: `target/kept-pictures/free-placement/study.md`): the whole angle is
    the quarter turn as before (facing / the turn bits) plus `angle` degrees beyond it (−44 to 45) on `EntityInstance`
    and `Decor`, the decorations' in the map's RON part (`Meta.decor_angles`; the frozen binary record unchanged, no
    format version); honoured by props that `turns_freely` (a model and not `keeps_grid`: buildings, blocks, doors,
    windows, *Snap to* grids, use and work spots, counters, decks, ladders and plots keep quarter turns). Moving tests
    the true turned box; route planning blocks the tiles whose inside (2 px in) it overlaps; drawing, light, shadows,
    picking and cover use the turned box. Editor: free props and scenery without a grid go to the pixel, Shift free,
    Ctrl whole tiles, Ctrl+Shift half tiles; R 15 degrees, Alt+R one, Shift+R back; Inspector *Feet x / y*, *Angle*;
    `map.put`, `map.angle`, `map.turn DEG`, fractions in `map.place` / `map.scenery` / `map.move`; agents' `feet` and
    `angle`. Example: the shelves of the elder's house, Tilda's shop, the apothecary, the bakery, the chapel, the crier's
    cottage against their walls, the wizard tower's along its round wall. *Left:* the bookshelf's hitbox is 32 x 32
    where its model is 16 deep (left as it was, so that no placed bookshelf moved: a tighter box would need every
    placed one and the starter library's structures moved by 8 px); structures are still placed unturned (none could
    be turned before either); a turned prop's pointer frame in the game and its selection frame in the editor were upright boxes round it (since
    *The look of pointing and of locks* both are outlines along its shape); after an
    undo a turned piece of scenery is no longer selected (scenery is told by its value, as before).

  - [x] *The look of pointing and of locks* (`feature/interaction-look`, asked on 2026-12-16: "I'd like the selection
    frame to be a colored outline tightly fit around the prop following it's form. The locked indicators are also quite
    ugly … I'd rather like a text popup that tells the player something is locked … A pop up menu with viable options
    on that would be great and a possibility to cancel the action."). Three parts: (1) what the pointer is on, in the
    game and selected in the editor, gets a coloured outline that follows its shape instead of a box (it fits turned
    props; colour by kind: usable neutral, locked another, a foe red in a fight); (2) the lock markers go, a text
    popup in the game's window style says that the thing is locked; (3) using a locked chest or door opens a menu of
    what this hero can do (*Use the key*, *Pick the lock* with thieves' tools, *Force it open*, *Knock* when prepared,
    *Leave it*), each with its DC where the rules give one, also after a right-click walk; today the game tries
    them by itself without a choice. *Design:* the outline is drawn on the card, not traced on the CPU: what is marked
    (its meshes, its card, its skinned figure) is drawn a second time after the 3D scene into a mask of its own
    (`gfx::scene` `Kind::Outline` / `OutlineCard`: no depth test, a channel per colour, up to three colours a frame),
    and a small WGSL pass (`scene3d::draw_outline`) lays a line of 3 screen pixels (720 lines; more on taller windows,
    at most 9) with a faint dark rim round the mask's shapes, after the light and the grade, over only the part of
    the screen they cover; so it fits any shape and any turn, is clean at every zoom, outlines the whole silhouette
    through what stands in front, and costs one extra small pass only while something is outlined. Pictures (flat
    textures, trees as cards) are outlined by their opaque pixels; a building's doorway (part of the building's mesh)
    by a line round the opening. Colours from the skin (`skin::Outline`: usable = the skin's highlight, foe = its
    negative colour, locked a steel blue); the editor's selection gold, what a click would select white. The lock
    menu (`runtime/lockmenu.rs`) stands beside the thing, pauses the world, offers only what can work now (the key
    carried; picking with thieves' tools when the lock has a pick DC; Knock or another spell with `SpellPart::Unlock`
    prepared with a slot, or as a ritual; forcing when the prop is an object with a force DC; picking and forcing not
    while a failed try still jams the lock) and *Leave it*, with the lock's *Locked text* under its title; with
    nothing to try the popup says why. Using the key item from the bag still unlocks without the menu. *Left:* the
    outline goes through walls and other things in front (a hidden part is not drawn differently); flat things in
    the editor (a rug, a floor sign) keep their frame; a creature's outline in a fight follows the turn's cursor, not
    the pointer, as the cursor did.

  - [x] *The wizard's tower: a door and clean walls* (`feature/tower-door`, asked on 2026-12-16: "The wizards tower has
    no visible door and I'd like to cut the tiles that stick through under the walls to make it look cleaner"). The
    tower's entrance gets a door that is seen from outside (a door for a round wall: look at how the tower's model
    and its entrance zone meet first). The ground's tiles that show outside under the round walls are cut to the
    wall's line (content first: the map's ground painted to the wall; when the square ground cells cannot follow a
    round wall, propose the smallest engine addition, such as a structure's or building's footprint masking the
    ground beneath it). Look at the other round or slanted walls of the example for the same fault.
    *Done by content (2026-12-17):* the door moved to the camera-facing side (angle 45, 36 x 58 px) with its portal
    and spawn, and the floors of the three storeys repainted as a circle inside the wall ring (8 px cells), so
    nothing sticks out under it; no engine change was needed. Left: the harbour's lighthouse stands on a square
    paved quay (on purpose) and has the same door at the silhouette's edge (angle 0), a decorative door.
    *Mended on 2026-12-18* (`bugfix/tower-door`; the maintainer: the door "seems to be rotated somehow" and there was
    no door to leave by: "add an opening into the wall and fit a normal straight door into that opening"): a round
    building's door may be set into the wall (`Opening.depth`: the wall opened, its sides and top lined, the picture
    flat at the back; approved engine addition); the tower's and the lighthouse's doors are set 10 px in on their south
    side with the plank door, and inside a *Front Door* stands in the round room's doorway (32 x 48) with a portal left
    by its door.

  - [x] *A subclass's features where the subclass is* (`feature/subclass-editor`, asked on 2026-12-16: the user "found
    no way to define new level powers/feats for the subclass or edit the ones that are already there", then found it:
    "A subclass editor would be great to make that a bit more intuitive. We should also adapt the manual to describe the
    creation of classes and subclasses a bit better."). Today every feature is in the class's one *Features* list and a
    subclass's *Levels* are typed ids. *Design:* each subclass shows its levels as a table like the class's
    (`classlevels.rs`): its features by name, ticked from a menu, *Edit* opening a feature's form in place and *New
    feature…* at a level making the feature in the class's list and attaching it in one step; the class's *Features*
    list says for each entry whose it is (the class, which subclass, an option of which choice) and can be filtered by
    that. No format change. *Manual:* `06-characters.md` gets a walk through making a class and a subclass from nothing
    (the numbers by level, a feature with an effect, a choice, a subclass with a feature at its level, trying it in the
    creator), and a scripted run that does it.
    *Built (2026-12-16):* `studio/src/subclasses.rs` (each subclass with its levels as a table: features by name, *Edit*
    opening the feature's form in place under its row, *Take out*, *Pick features…*, *New feature…* with the name typed,
    `SUBCLASS-NAME` ids, levels added from the subclass level), `studio/src/classfeatures.rs` (the Features list saying
    whose each is, *Show* filter, *Delete* for an unused one), *New feature…* in the class's levels table too; one
    history step each; UI tests in `subclasses.rs`; the manual's *Classes* rewritten with the walk, done in the window
    by script and played to level 3 in the game. *Left:* *Edit* in place only in the subclass table (the class's table
    opens the new feature in the Features list); a feature form opened in place doesn't show the project check's
    problems at its fields (they show in the Features list); a list entry's plain text field (a *Resistance*'s type) has
    no name for `clickon` (the form's general lists).

  - [x] *Long item descriptions scroll* (`feature/description-scroll`, the user on 2026-12-16: "Maybe we need a scroll
    bar for longer descriptions or a pagination"; widened the same day to every long description of the game's windows):
    the character window's details panel gets a scroll bar when the text doesn't fit (wheel and drag), instead of cutting
    the last line. *Done:* one shared piece, `runtime::ui::Scrolls` (wheel over the box, the thumb dragged, Page Up / Page
    Down, back to the top for another selection, no bar when it fits; the bar's look `skin::scroll_bar`, the map screen's
    too), in the details panel of the character, companion and loot windows, the shop's details, the crafting footer, the
    Spells tab, the Sheet's feature text, the level-up window and the creator's descriptions; `status` `desc_scroll=`,
    autoplay `desc wheel|drag`, play test `desc_scroll`. *Left:* the journal's quest text and the bestiary's description
    (ink pages with a look and a layout of their own: the quest page's text runs on into its rewards and steps, so it
    wants the page to scroll, not a box), the Sheet's languages and proficiencies lists (cut at three and six lines), the
    fight's choice window (labels only, no descriptions). At 1280 x 720 the details panel has room for one line at the
    usual size (two at 80 %): a taller panel there would let the text show at its usual size.

  **How ideas arrive.** From *Known gaps* in `Documentation/architecture.md`, from what a job
  finds outside its task, from the user's play tests, and from measurements. A line an idea: what,
  where, the number or the picture, who found it and when.

## 0.43.0 — More depth to the world

Dramatic land without walkable height. The request (the user, 2026-12-14) was ground that rises and falls: mountains,
dunes, ravines, waterfalls, climbable rocks. A study of walkable 3D terrain was made (`target/kept-pictures/depth-study/`,
2026-12-17: cells per tile per level, a height field beside the map, a cut round the hero under a bridge) and the user
dropped that way on 2026-12-18: "I see this brings too many problems. We should find another way of bringing more dramatic
landscapes to the game engine. I would suggest we just introduce some ravines, chasms and cliffs that are not walkable but
can crossed by bridge or flying/jumping and we could introduce hill and mountain sides as non walkable boundary for maps".
So the map stays flat wherever anyone walks, and the drama is scenery round it. The depth study's prototype
(`feature/depth-study`) is not built on.

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

**Already on `develop` for this version (2026-12-20):** *Water: a set way, still water, the wind and the sea* (closed
water still, one way per body of water, a map's wind for water, trees and rain, the sea's look B with surf on every
shore: the user's answers after the water study); a door set into a round wall (`Opening.depth`: the wizard's tower and
the lighthouse); the wolf, the bat and the cat as Meshy models (the bat's clips made by `meshy_flyer.py`, Meshy cannot animate; the cat's attack and hurt by `meshy_quadruped.py`), with a kit that rebuilds to the same files; fights play the attack clips and what is seen of a hit (the flash, the number, the
health bar) comes when the blow lands, the hero's fall and rise and the questions before the swing; the smoke run waits for
its maps (autoplay `waitmap NAME [SECS]`); the guide for creators (below, *Maps › Laying out dramatic land*).

- [x] Chasms and ravines — `feature/chasms`

  *Goal.* Ground that cannot be walked and is seen across: a ravine, a chasm, a pit, crossed by a bridge or by flying or
  jumping.
  *The look study* (`target/kept-pictures/chasm-study/report.md`, 2026-12-18, prototype `feature/chasm-study` behind
  `RUSTPG_CHASM_STUDY`): the creator paints a chasm material, and the engine cuts the ground, sinks a floor and builds
  rock walls along the painted edge (generated walls read as a chasm, follow every curve and cost 6 to 20 ms once a map;
  placed wall pieces show seams, a painted dark ground has no depth). Deep and shallow both read; the wall on the
  camera's side is never seen and is not missed. The minimap and the map screen draw chasms already; shadows fall in.
  *Decided by the user (2026-12-18):*
  - The floor is the creator's choice: dark depth, lava, water, mist (the study: dark and lava are good, water needs the
    real water look, mist is weak as built).
  - A deep chasm kills, and that corpse gives no loot. A shallower one deals falling damage and is left by a climbing
    check (the rope rescue by a party member is 0.44.0's).
  - A creature that would be moved into a chasm against its will (shoved, thrown by a spell, swept by a wave), or whose
    jump falls short, makes a **Dexterity saving throw to catch the edge**: DC from the effect when it has one (a
    spell's save DC, the shover's check), else a number on the chasm (12 by default); a success leaves it Prone on the
    last square before the edge. No save for a creature that cannot act; none needed for one that flies. Nobody walks
    in by accident: a click or a route never leads over the edge.
  *Settled with the user's answers* (the study's questions): generated walls from a painted material; a depth and a floor
  kind on the material (deep and shallow as two materials); dark, lava and water floors first; jumping over as an explicit
  menu choice (*Jump across*).
  *Part 1, the material and its look: built 2026-12-18 on `feature/chasms`, merged:* `MaterialDef`
  `depth`, `floor` (Dark / Lava / Water; mist dropped), `deadly`, `fall_dc` (12), `wall_texture`; a chasm is *Low*
  whatever its walk says; walls by marching squares cached per chunk (`render/chasm.rs`); game and map view.
  *Part 2, the rules: built 2026-12-18 on `feature/chasms`, merged* (`runtime/chasms.rs`): the catch-the-edge
  save on every push, deadly falls without corpse, falling damage by depth with lava (10d10 fire a turn) and water (DC 15
  halves), no melee across the rim, climbing out (Athletics DC 10 / 15), the *Jump across* / *Climb out* menu, the flying
  hero across, the *Fell into a chasm* event, *Climb out* action, `in_chasm` / `is_chasm` / `climb_out`. Part 3 (library and
  example content) is part 3, below.
  *Part 3, the content: built 2026-12-20 on `feature/chasm-content`, merged:* five materials in the starter
  library (`chasm_deep` 100 ft deadly, `ravine` 10 ft, `chasm_lava` 15 ft with lava floor, `gorge_water` 15 ft with water
  floor, `chasm_mine` 150 ft deadly with the cave floor picture as walls); bridges are the existing plank bridges with their tiles
  painted walkable; the example: a ravine with a bridge, a jump and a chest in Whisperwood's north-west, a deep chasm in
  the mine's hall. No Rust needed.
  *Engine (each part confirmed in a short plan):* the material's chasm fields, the walls' mesh, unwalkable and seen
  across, the fall through the existing fall code with a deadly flag, the save, jumping and flying across. Bridges stay
  content (a walkable prop, as the harbour's).

- [x] Cliffs and mountain borders — `feature/cliffs`

  *Goal.* Rock faces along a line, and hill and mountain sides as a map's unwalkable border, so a valley ends in
  mountains (the user, 2026-12-18).
  *The look study* (the same report): cliff pieces placed along a line read as rock faces with corners and fade as other
  tall things do; mountains read well on the far sides of the view (north and west); a tall mountain on the near sides
  fades over the hero as a grey veil, the worst picture of the study; raised land built from paint never fades.
  *Built* (`feature/cliffs`, `feature/along-polish`, merged; content plus the editor addition): the Place tool's
  **Along a line** and the command `map.along` (corners by clicks, any prop turned to the line; props that keep quarter turns
  are held to rows and columns); twelve pieces by `scripts/art/props/cliff_kit.py` in the starter library (three cliff faces,
  a low face, an end, a corner pillar, two mountain ridges, a snow ridge, a peak, two hills); Whisperwood's mountain along
  its north edge behind the mine and a cliff face beside it. *Decisions:* the Wilds' stone wall was kept (mountains on its
  north and west sides did not clearly look better in the pictures); no backdrop beyond the far edge (the map ends in the
  background colour); hills are low but still fade like any prop (a never-fading hill would need a prop field, not built).
  Tall pieces stay on the far sides only; no raised areas built from paint.

- [x] The ship's deck — `feature/ship-deck` (moved from 0.42.0 by the user on 2026-12-16)

  *The ship's deck* (`ship_deck`, the example's map of the sea crossing) is too simple (the user, 2026-12-13: "The ship deck
  map is a bit too simple I think, we should enhance it in the next version").
  *The way* (the user, 2026-12-18): "We could do the ship as walkable prop (or a combination of mutliple walkable props)
  on a flat sea map to bring in the illusion of depth". With walkable height dropped, a raised quarterdeck is a walkable
  piece with steps and the hold a map of its own reached through a hatch.
  *The look study* (`target/kept-pictures/deck-study/report.md`, 2026-12-18, on the new sea): it works as content. Three
  ships were built on a scratch copy: a small cog, the harbour's Grey Heron on open sea, and a two-master with a walkable
  quarterdeck, a forecastle, a wheel and a hatch to a hold (the only one with room for a fight; recommended). Stairs are
  a ramp piece over the deck, with no engine change. A hull's near rail must be pieces of its own, or the whole ship
  fades when the hero stands behind it. Set sails hide the stairs; furled ones hide nothing. Today's map is lit Bright
  and has no night.
  *Decided* (the user, 2026-12-18): "I like all three ships": the **cog** is in the example, the **two-master** and the
  new fittings (deck lantern, hatch, wheel) go into the starter library, the Grey Heron stays as it is; `ship_deck` is a
  large sea map lit Outdoor (day and night, deck lanterns); sails furled; the hold reached through the hatch now, the
  cabin door stays part of the model; the ship does not bob (no engine addition).
  *Status:* done; released with 0.43.0-alpha.1 on 2026-12-21 (the user: "do an alpha release of 0.43.0"). *Built* (`feature/ship-deck`, content only, `scripts/art/props/ship_deck_kit.py`): the cog on `ship_deck` (uids, spawn
  `party`, zones `foes` and `stern` kept) with a hatch to the map `cog_hold` and a ladder back; library: `cog_hull`,
  `cog_mast`, `cog_rail0..3`, `two_master_*` (hull, quarterdeck, forecastle, two stairs, two masts, seven near rails),
  `ship_wheel`, `deck_hatch`, `deck_lantern`, German names; manual *Maps › Ships*. The cog needed its near rail as pieces
  too (a foe at the south edge faded the whole hull).
  *Mended* (the user, 2026-12-18: "Fix the parts that are wrong or left too. The steering wheel should be turned around
  and added to the cog too. Give the cog stairs to reach the quarter deck"; and "the cog also has some windows that hang
  in the air"): the cog's stern castle is a walked-on deck (`cog_castle`, 52 px, stairs `cog_stairs`, near rail
  `cog_castle_rail0..1`) with the wheel on it, its windows only on its walls; the wheel turned (helmsman astern); the
  hatch a tile square where it is clicked, shut during a fight and the journey (content: the condition `cog_hatch_shut` in
  `scripts/harbour.rhai`, since another map ends the stopped journey); the bow's walkable tiles by a rule the kit prints
  (`-- --tiles`); the two-master's forecastle hitbox 96 x 128. Engine (approved): the map symbol *Ship* on the hulls, and
  decorations on decks no longer part the sea (the pale blotches beside the hull; no foam line round a hull).
  *Later:* the hold and the cabin redesigned to look like a ship's (ribs and walls, a cabin that the door leads into).

**A guide for creators** (the user, 2026-12-14, for land with height; kept for this version's pieces; written 2026-12-20 as the
section *Maps › Laying out dramatic land* of the manual, with six pictures, no new chapter, as a chapter needs a line in
`editor-core/src/manual.rs`): a chapter of the
manual on laying out maps with chasms, cliffs and mountains in the fixed view, with the studies' pictures: high pieces
on the far sides, ways that stay seen, edges a player sees before a fight is fought beside them.

## 0.44.0 — A party

The maintainer (2026-12-17) has a party system in mind for this release (*Learning* moved from 0.44.0 to 0.45.0 and
*Shipping* from 0.45.0 to 0.46.0 for it). **Until it is built:** fights are tuned for the party the story gives (the hero
and Dagny), and a lone hero is deliberately not balanced (no balance work is done for a hero without companions). What
the lone hero meets today, measured (`target/kept-pictures/encounter-levels/results-lone.txt`, lone fighter and wizard,
five seeds each): the Whisperwood rat den (Low, level 2) is lost five of five by the wizard (`"cls": "wizard"`, every seed
`LOSS`) and four of five by the fighter, and the goblin camp (Moderate) by the wizard in four of five (one run stuck).

**Compatibility:** not kept (*Compatibility until 1.0.0*).

**Design** (the maintainer's, 2026-12-17; nothing is added to it here):
1. The hero has a party with them. A party always has 4 characters: the hero and 3 others.
2. One ready-made character per class is created who can join the hero's party. They are the example project's content
   and are not copied to the starter library.
3. At the start of the example project the player chooses the 3 party members they want.
4. The player may also create their own party members with the character creator (the creator run again for each new
   member); a game's creator can switch this off.
5. A character can be removed from the party; they then wait in the next tavern for the player to invite them again
   (a self-made member too, like the ready-made ones).
6. Building the party is a step after the character creator, which a game's creator can switch off.
7. The player plays all four party members in fights.
8. A party member's level is set to the hero's level automatically when they join the party: a member who joins is given
   exactly the lowest experience of the hero's level, not more.
9. Experience the party gains is divided evenly among its members, so each levels up when their own experience reaches
   the level.
10. The player chooses the party's formation from several predefined ones (two columns, a wedge, a single file, a
    diamond) and has exactly two own formations beside them, which they edit.
11. A formation window sets them: a row of buttons at the top, one per formation, each drawn as a small pattern of dots
    (the last two are the player's own, numbered), and below it a grid of tiles on which the party members' portraits
    stand; the player drags a portrait to another tile to edit an own formation, each own formation on a tab of its
    own. The window is drawn in the game's own skin (`runtime/skin.rs`), with the party members' portraits.
12. A formation only sets the walking order while exploring. When a fight starts, the characters stay where they are.
13. Outside of fights the player can switch to a single character and move only that one, the others staying where they
    are (and switch back to moving the whole party).
14. All fights are balanced for a party of 4 characters (this replaces today's tuning for the hero and Dagny; the lone
    hero stays unbalanced until then).
15. Dagny and Old Finn become ordinary villagers (no longer companions). Until this release Dagny stays what the content
    round of 2026-12-17 made her: a level 1 human fighter in the fighter's standard gear.

16. A rope frees a comrade who fell into a shallow chasm (the user, 2026-12-18, with 0.43.0's chasms: "a party member
    could use a rope to free the fallen comrade"; the fall, the save and the climbing check are 0.43.0's).

Hirelings (a tavern NPC offering characters to hire) are not part of this release: see the backlog.

**The maintainer's answers** (2026-12-21, to the questions the plan below raised):
- *Who leads:* the main hero leads the group by default, and the player can choose another member.
- *Death:* dead is dead. The group can loot the body and can choose to carry the corpse with them. A cleric revives the
  dead from the level that gives the spell, or the party goes to a temple and pays for the reviving.
- *Inventories:* each party member has an inventory of their own (encumbrance and its effects are counted per member);
  the player moves items from one member to another.
- *Compatibility:* not a concern (older saves with Dagny and Old Finn as companions may stop loading: a **Breaking:** line).
- *After leaving:* as an alternative to the next tavern, a member who leaves may pick one of the game's taverns at random
  and tell the party where to find them. Decided the same day: **the random one**, and it is the game creator's to script
  (the engine gives what a script needs, the behaviour itself is a script of the example project).
- *A carried body* is an item with the weight of the dead character.
- *The party's size* is variable (a setting of the game's creator, four by default; the maintainer, 2026-12-21), and the
  creator gets a tool that scales fights and encounters to it and indicates their difficulty (part *Fights for four*).
- *The leader in fights:* fights stay as they are, each member acting on its own turn; the leader matters outside fights.
- *The rope* gives advantage on the climbing check.

**Parts** (the order they are built in; each is merged into `develop` on its own after the checks, and each starts with a
short plan of its details for the maintainer, as every engine item does):

- [ ] The party itself — `feature/party`
  *Goal:* four characters are one party the engine knows: who is in it, who leads, who joined and who left.
  *Design:* points 1, 8 and 9, and the answers on the leader and on inventories: the hero and the members up to the
  party's size (a setting, four by default; a script reads why one more can't join); a
  member who joins gets exactly the lowest experience of the hero's level; experience is divided evenly; the leader is the
  hero unless the player chooses another member (talk and checks are then that member's); every member keeps an inventory
  of their own with their own encumbrance, and items are handed from one to another in the party's windows.
  *Engine:* the party in `WorldState` (members, leader) replacing the companions' list; joining and leaving as today's
  events; the experience split; the member windows' bags and the hand-over. *Touch points:* `runtime/companions.rs`,
  `companion_ui.rs`, `progression.rs`, `inventory_ui.rs`, the script functions (`follow`, `is_companion`…: what stays,
  what is renamed), `status`. *Verify:* play tests for joining at the hero's level, the split, a leader chosen, an item
  handed over and the encumbrance it changes; a scripted run with pictures of the windows.
- [ ] All four played in fights — `feature/party-fights`
  *Goal:* the player plays every party member on its turn. *Design:* point 7; the members' AI is no longer used for the
  party (it stays for other allies). *Engine:* the turn's owner instead of "the hero" in `runtime/turns/` (movement,
  actions, spells, reactions, the action bar, the level-up choices of each member). *Verify:* a fight played through by
  autoplay with four members, each acting; the kept fights' tests.
- [ ] Death in the party — `feature/party-death`
  *Goal:* a dead member stays dead until someone brings them back. *Design:* the answer on death: the body is looted
  like any corpse and can be carried (its weight on the carrier); *Revivify* and *Raise Dead* work on it by the SRD; a
  temple's priest revives for a fee. *Engine:* a carried body is an item with the weight of the dead character (the
  maintainer, 2026-12-21), made when the body is picked up and laid down again as the body; *Content:* the temple's service at Brindle Cove's temple and the village chapel.
  *Verify:* a member killed, carried, revived by a spell and by the temple, in play tests and a scripted run.
- [ ] Walking as a party — `feature/party-walk`
  *Goal:* the party walks in a formation, or one member walks alone. *Design:* points 10, 12 and 13: the predefined
  formations (two columns, a wedge, a single file, a diamond) set the walking order only; a fight starts where everyone
  stands; a key or a click on a portrait switches to one member and back to the whole party. *Engine:* formation
  following in `runtime/companions.rs` / `movement.rs`, the single-member mode, the party's portraits on the HUD.
  *Verify:* scripted walks with pictures in each formation, through a door and along a pier; a member sent ahead alone.
- [ ] The formation window — `feature/formation-window`
  *Goal:* point 11 as written: buttons for the formations with their dot patterns, the grid with the portraits, two own
  formations edited by dragging, in the game's skin. *Engine:* a window in `runtime/` over the skin, the two own
  formations in the save. *Verify:* autoplay words for the window, pictures, a formation edited and walked.
- [ ] Building the party — `feature/party-builder`
  *Goal:* the step after the character creator. *Design:* points 3, 4 and 6: the ready-made characters offered, own
  members made by running the creator again, each of the two switchable by the game's creator in the settings.
  *Engine:* the step in `runtime/creator.rs`, two fields of `ProjectConfig` on their settings page, the editor's form.
  *Verify:* a new game with three ready-made members, one with an own member, and one with the step switched off.
- [ ] The example's party — `feature/example-party`
  *Goal:* the example plays as a party of four. *Design:* points 2, 5 and 15 and the answer on leaving: one ready-made
  character per class (twelve, the example's only: not in the starter library), each with a look, a few lines and their
  *Joined the party* / *Left the party* events; a member who leaves picks one of the game's taverns at random, says
  which, and waits there: scripted in the example (its *Left the party* event), so a creator sees how it is done and can
  script another behaviour; Dagny and Old Finn become ordinary villagers. *Content* throughout (characters, dialogs, scripts,
  German). *Verify:* each of the twelve joined and dismissed in a scripted run, found again in the tavern named.
- [ ] Fights for four — `feature/party-balance`
  *Goal:* point 14: every fight of the example is fair for four, and a creator sees how hard a fight is for the party's
  size (the maintainer, 2026-12-21: "an algorithm to scale fights and encounters would be great so a game creator has a
  tool that indicates the difficulty"): the editor says an encounter's difficulty (the SRD's Low / Moderate / High, and
  beyond) for the game's party size and a level, and scales an encounter's numbers to a size on request. *Design:* the encounter measurements of
  `target/kept-pictures/encounter-levels/` made again with parties of four (several class mixes, five seeds each), the
  encounters' numbers changed until Low, Moderate and High mean what the SRD says. *Content.* *Verify:* the table of
  results kept beside the old one.
- [ ] The rope — `feature/party-rope`
  *Goal:* point 16: a member with a rope frees a comrade who fell into a shallow chasm. *Design:* 0.43.0's fall, save and
  climbing check stay; with a rope in a member's bag the comrade climbs out with advantage on the check (the maintainer,
  2026-12-21). *Verify:* a play test at the example's chasm.

**What exists today** (a party of the story, not a system):
- Companions join by script: Dagny and Old Finn through `party_answer` (`follow(name)`, `set_class(name, class, level)`,
  `equip(name, item)`); `is_companion`, `stop_following`, `order(name, "follow" | "stay")`; the party menu and the
  companion windows (`open_companion`: class, level, gear).
- Party members with a class share the experience and level up with the hero (their choices wait in the level-up window).
- A character's events *Joined the party* / *Left the party* (whichever way it joins or leaves; not on loading), and
  `give_xp(amount, target)` / `xp(target)` / `xp_for_level(n)` for one member's experience (0.42; Dagny's *Joined the party*
  brings her to the hero's level with them).
- In a fight a member is played by the AI (its rules, among them the potion rule: drinking a healing potion when
  hurt); `turn ai NAME on|off` and `turn give` (items between the hero and a member) are the autoplay's words for it.
- Encounters' XP budgets (the SRD's Low / Moderate / High) are counted for the party's size.

## 0.45.0 — Learning

A way in for new creators: tutorials and small games to learn from (moved from 0.35.0 on
2026-11-23, behind *The Studio* on 2026-11-26, so that they teach the new editor, behind
*A world to explore* (0.38.0) on 2026-12-01, behind *Finer shapes* the same day and behind
*A world more beautiful* on 2026-12-08: it was 0.41.0 until then; behind *Engine optimization* on
2026-12-10: it was 0.42.0 until then; behind *More depth to the world* on 2026-12-14: it was 0.43.0
until then; behind *A party* on 2026-12-17: it was 0.44.0 until then).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] Tutorials — `feature/tutorials`

  **Goal.** A learning path.

  **Design.**
  - **Step-by-step manual chapters** with screenshots: "Your first quest", "Your first dungeon"
    and "Your first encounter" (an SRD fight: monsters, an encounter zone, the rewards).
  - **"Coming from another maker":** the terms side by side:
    - switches → flags;
    - self switches → prop states;
    - common events → common events;
    - plugins → plugins;
    - parallel processes → parallel common events;
    - a JRPG battle system → SRD turn-based combat.
  - **Guided tours:** each tutorial is also a tour inside the editor (`editor-core/src/tours.rs`:
    steps kept as data, each pointing at its control and ticked when done), opened from Home ›
    *Learn* and from its chapter.
  - **README:** links to them.
  - **The order:** the ten tasks a new creator does, counted in the window in 0.36.2
    (`Documentation/architecture.md` §5, *The ten tasks*), the longest first.

  **Engine.** None (docs and tour data). The screenshots are taken with editor and autoplay
  scripts.

  **Verify.** Follow each tutorial on a fresh project and fix every step that doesn't match; each
  tour run by the editor's UI tests.

- [ ] Sample projects — `feature/sample-projects`

  **Goal.** Small games to learn from, besides Emberbrook.

  **Design.**
  - **The samples:**
    - an SRD adventure for a party of four level-1 characters: a village, a dungeon and its boss;
    - a short dungeon crawl.
  - **Where:** offered on the welcome screen like the example, and packed the same way
    (`files.rs`, the bundled example).
  - **Library:** their new assets go to the starter library.

  **Engine.** None (content); a list of samples for the welcome screen.

  **Verify.** Each sample played through in autoplay; the problems list is empty for both.

- [ ] A community place — ask the user

  **Goal.** Somewhere for creators to meet, show their games and share assets.

  **Design.** GitHub Discussions, a showcase page, issue templates (some exist), and a curated
  index of community packs: a pack source (an `index.ron` the editor reads, as it reads the official
  one: `Documentation/architecture.md` §2, *Packs*) kept in a repository,
  preset in the editor beside the official one, with the rules for getting a pack listed.

  **Engine.** None. These are the user's settings and decisions.

  **Verify.** None.

## 0.46.0 — Shipping

Steam and signed downloads (called *Everywhere* until 2026-12-01: touch controls, phones in the
browser and Android were dropped then, the user's decision: the engine is mouse and keyboard only;
the web game left on 2026-12-10, the CHANGELOG's *No export for the browser*).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] Steamworks — `feature/steamworks`

  **Goal.** Games released on Steam use its achievements, cloud saves and rich presence.

  **Design.**
  - **Export:** a *Steam* option in the export dialog, with the App ID.
  - **Features:**
    - achievements unlock through Steam (the engine's ids map one to one);
    - cloud saves: Steam Auto-Cloud on the save folder, documented, or the remote storage API;
    - rich presence shows the map's title;
    - the overlay.
  - **Runner:** a separate variant, `rustpg2d-game-steam` (cargo feature `steam`, the
    `steamworks` crate, with the redistributable `steam_api` library beside the exe), so other
    exports don't carry it.
  - **Not set up:** controller support, Steam Input and the Steam Deck: the engine is mouse and
    keyboard only, the Deck counts as a console (the user, 2026-12-01).

  **Engine.** Needs the user's go-ahead for the dependency. Test with Steam's development app
  (480); test exports on Linux and Windows.

  **Verify.** An achievement unlocks in Steam's overlay with app 480; the export contains the
  library.

- [ ] Signed builds — `feature/signed-builds` (moved from the backlog)

  **Goal.** Downloads that don't scare players: Windows today is unsigned, macOS only ad-hoc
  signed.

  **Design.**
  - **Exports:** Windows exports are signed with the creator's certificate (`osslsigncode` on
    Linux, set up in the export dialog). macOS exports are signed with a Developer ID and
    notarized (`rcodesign` can do both from Linux with an App Store Connect API key).
  - **R(ust)PG2D's own downloads:** signed the same way in CI.

  **Engine.** Packaging only. Needs the user's certificates and accounts; ask first.

  **Verify.** `osslsigncode verify`; `spctl -a -vv` on the test Mac.

## 1.0.0 — Stable

The promise creators need for a commercial release: what works with 1.0 keeps working through
1.x.

- [ ] Format review and the migration chain — `feature/format-freeze`

  **Goal.** Every format is versioned, and every change from here on comes with a migration.

  **Design.**
  - **Versions:** every file format gets a version number: `project.ron` (`format`), the defs
    files, maps (`FORMAT_VERSION` exists) and saves (`WorldState.version` exists).
  - **Migration chain:** a migration module (`migrate.rs`, the name 0.35's 16 px migration had)
    gets one step per format change (N → N+1), run on open with a backup and a report. Save games
    get their own chain at load.
  - **Review before freezing:** every format is reviewed once. Pre-1.0 leftovers kept only for
    compatibility (`OnUnlock::Open`, `PropDef::state_of_offset` for saves from before named
    states, `races::adopt_old_speeds`, the fields read and dropped since 0.36) become migration
    steps where a conversion can replace them.
  - **Old versions:** decide which pre-1.0 versions 1.0 still opens. The default is: projects of
    0.36 and later through the migration chain (0.36 removed every older converter and opens 0.35
    projects as they are, with no conversion). Confirm with the user.
  - **Fixtures:** 1.0.0 files of every format.

  **Engine.** `migrate.rs`, the version fields, the compat fixtures and tests.

  **Verify.** Every fixture of every earlier version opens (or is refused with a clear message,
  as decided). A 0.36.0 project migrates and plays.

- [ ] The stability promise — `feature/stability-promise`

  **Goal.** Creators know what 1.x guarantees.

  **Design.**
  - **Manual:** a new *Compatibility* page.
    - What 1.x keeps: projects, maps, definitions, save games (exported games' saves too) and
      the script API.
    - What may change: the default look of the built-in UI and default balance values.
    - How deprecation works.
  - **Rules:** AGENTS.md and CLAUDE.md switch back to hard compatibility, with migrations.
  - **This file:** *Compatibility until 1.0.0* is removed.

  **Engine.** None (docs and rules).

  **Verify.** None (docs).

- [ ] Release candidates — `release/1.0.0-rc.N`

  **Goal.** 1.0.0 ships without known blocking bugs.

  **Design.** A bug bash:
  - the example and the samples played through on every platform: Linux (AppImage, Flatpak),
    Windows, macOS;
  - performance on big maps;
  - the manual read through, with every screenshot current;
  - the problems list empty for the example and the samples.

  Release candidates (`1.0.0-rc.N`) follow until nothing blocks; then 1.0.0.

  **Engine.** Fixes only.

  **Verify.** The checklist above, recorded in the release pull request.

## Backlog (unscheduled ideas)

- **Hirelings** (the maintainer, 2026-12-17; first part of the party system's design, then taken out of 0.44.0 *A party*
  into the backlog): a tavern NPC offers random hirelings of the hero's level, one below and one above, who can join the
  party. Decided so far: they gain no experience and never adapt to the hero's level (neither on joining nor when the
  hero levels up); they disappear when removed from the party; they cost 50 gp at level 1. *Not agreed:* the price above
  level 1 (a proposal on the table: 50 gp x level x tier, the tiers being levels 1 to 4, 5 to 10, 11 to 16 and 17 to
  20, as a project setting).

- **Buildings under *Half* and *Quarter* texture detail** (from 0.42.0's item 4; the user, 2026-12-16: "move it to the
  backlog"): buildings keep full detail in those modes (their atlases: 73 MB in the village, 159 MB in the harbour at
  720p); *Automatic* could gain nothing (about one texel a screen pixel already), and a finer plan would have to build
  every building of the map again from its files.

- **Higher walls** (the user, 2026-12-15, seen with the hanging shop signs: "we should make the walls a bit higher
  in a future update to make buildings look a bit more realistic overall"): a building's walls are 64 px (two
  tiles) and a figure 41 px, so a door's head, a window and the eave crowd each other and only 18 px lie between
  a head and the eave. Raise the building default; look study first (doors, windows, roofs' pitch, what a taller
  house hides behind it, the cut-away in front of the hero, interiors' low walls), then the example's structures.

- **The rest of the new look** (set aside on 2026-12-01 after the look study, until their source
  and cost are settled; the voxel and pixel art stays as placeholders meanwhile): realistic
  characters, people and creatures (Meshy figures fit the genre: about 10,000 credits for the
  cast, worn equipment needs fitted pieces, colours need masks; no realistic openly licensed
  cast was found; the stylised open packs are another look, or, as Quaternius' licence of
  2026-08-28, may not be passed on inside a library of assets); models for held and worn items
  (about 6,000 credits); props (about 2,200); painted icons (600 to 3,600) and effects (up to
  720); and then what leaves with the pixel look (the voxel kit, the pixel editor, the pixel
  fonts monogram and Fusion Pixel for Korean and Traditional Chinese, the pixel skins *Wood* and
  *Stone*; the 32-colour reduction went in 0.37), listed for the user's OK first. Ways to
  bring the cost down: the example's cast first, one model per creature family, fewer items that
  show. What the look study (2026-12-01) found the art needs at the view's scale: 512-pixel
  textures for props, 1024 for figures, 4 texels a world pixel for the ground; Meshy's prices
  then: a model 30 credits, a picture 6, a rig 5, a clip 3 (a rig lives three days). The
  full-quality originals of the earlier Meshy art, the look study's models and the painted world
  art are kept in the maintainer's `~/Documents/Meshy/` (the checkout's `scripts/art/meshy/work/`
  is git-ignored).
- **A view that turns** ("Maybe later, not in 0.39.0", the user, 2026-12-06, answering the 3D
  study): the camera turned in steps of 90° (or freely). The scene's camera is one matrix with
  one turn (`ISO_TURN`) and meshes turn without work; what doesn't: the cards (the props that stayed
  pictures: trees and a few plants) and the walls cut away by `iso::hides`, which would need the
  view's direction. Cheaper since 0.39.0: figures, most props and the ground are meshes.
- **Between adventures** (moved from 0.32.0 on 2026-11-20, for later consideration): the SRD's
  *Between Adventures* chapter and the remaining character rules. Its design as planned:
  - **Lifestyle expenses** (wretched to aristocratic, per day) and services (inns, food, a
    messenger), from the SRD's prices.
  - **Downtime activities:** crafting by the SRD's rule (5 gp of progress a day, half the price in
    materials; the existing crafting stays for recipes), practicing a profession, recuperating
    (ends a disease or poison), researching, training (a new language or tool proficiency in 250
    days and 1 gp a day). A *Downtime* window spends days.
  - **Selling treasure:** gear at half price, art and gems at full (shops' sell rates).
  - **Inspiration:** granted by events and scripts, spent for advantage on one roll; the sheet
    shows it.
  - **Personality:** the background's personality traits, ideals, bonds and flaws (from the import)
    on the sheet and the creator, readable by conditions and scripts (a bond's quest); the hero's
    alignment on the sheet.
  - **Feats:** the feat choice instead of an ability score improvement exists (Grappler, the SRD's
    one); more feats would be the project's own.
  - **Multiclassing** by the SRD's rules (prerequisites, proficiencies, spell slots;
    `ClassDef.multiclass` already holds the prerequisites).
  - **Lore data:** the SRD's pantheons (a cleric's deity) and the planes, as reference data for
    texts and choices.
  - **Engine:** the downtime window, lifestyle costs per day, inspiration on `WorldState`, the
    personality fields of backgrounds and the hero. **Example:** the inn charges by lifestyle;
    Brom teaches smith's tools over downtime; the elder grants inspiration for a kind deed.
    **Verify:** autoplay spends downtime training a tool and crafting an item (days and gold in
    `status`), gains and spends inspiration on a check (`rolls=` with advantage).
- **Magic items, the rest** (left out of 0.31's magic items, for later consideration):
  - charges spent on a hit for more damage (a Staff of Striking's 1d6 force per charge);
  - items' reactions with charges (a Ring of Evasion: a failed DEX save succeeds, 3 charges; it gives
    plain Evasion now);
  - more damage against creature types (Dragon Slayer, Giant Slayer, Mace of Disruption, Holy
    Avenger: only their +N now; needs riders that check the target's type);
  - the fight AI casting from wands and staffs and drinking potions other than healing;
  - the story items' effects as engine features where several items share one (flying, invisibility
    at will, teleporting, summoning).
- **Right-to-left text** (Arabic, Hebrew): shaping and bidirectional runs in `runtime/text.rs`,
  after 0.24's fonts.
- **RPG Maker MV / MZ importer** (moved from 0.32, 2026-11-16: R(ust)PG2D follows the SRD rules,
  not the JRPG model): maps and art (the design took them through 0.35's tile converter, which
  is gone since 0.36: maps are painted ground now), the database mapped onto SRD
  definitions where it fits, events onto triggers; the RTP's files skipped (licensed for RPG
  Maker only). The full design block is in git history (ROADMAP.md, 0.32.0).
- **Airships and flying mounts** over the world map (it has mounts, boats and ships since 0.38:
  `Documentation/architecture.md` §4, *Mounts and vehicles*); a world-map mode with a smaller
  character walking it at a different scale.
- **An assistant inside the editor** (left out of 0.36): a chat panel that works on the project
  through the agent tools. Needs a decision on whose account and key it uses; the agent server
  for outside agents exists.
- **Linked structures** (left out of 0.36): placed copies of a structure that follow when the
  structure changes. Structures are stamps today; this needs the map to remember what was placed.
- **World units in tiles or feet** (a proposal of 0.37's smooth renderer, which kept the world
  pixel, 32 to a tile, as the unit: `Documentation/architecture.md` §4): positions, hitboxes,
  building measures, light offsets and the script API counted in tiles or feet. It changes every
  stored number of maps, definitions and saves, and 0.35's files in
  `crates/engine/tests/fixtures/` would load with wrong sizes: it needs the user's word on the
  fixtures, and would have to come before 1.0.0's format freeze.
- **Consoles:** not supported (the Steam Deck counts as one): the engine is mouse and keyboard only (the user, 2026-12-01).
- **Visible quivers** (what is left of *Visible helmets, hats, backpacks and quivers*, moved from
  0.20.0): helmets, hats and armour show as the figure's pieces (`ItemDef.wear`), backpacks on the
  back (`HoldStyle::Back`); equipped ammunition isn't shown.
- **Dungeons generated from structures** (a theme for a later release): a dungeon map kind that
  stitches captured rooms and corridors (`structure.rs`) into a new layout per visit, with
  enemies, chests and loot from tables.
- **Mounts:** riding a horse (two models in one pose: the rider seated on the mount's back bone),
  faster on roads; with them the SRD's **mounted combat** (moved from 0.32.0 on 2026-11-20:
  mounting and dismounting, controlled and independent mounts, falling off, the lance's two hands
  unless mounted).
- **New Game+:** start again from a finished save, keeping level and items.
- **Seasons** (moved from 0.20.0):
  - a year of N days;
  - ground material variants per season (autumn / winter ground without repainting);
  - crops by season and snow in winter;
  - a *Season is* condition and `season()` (the example's calendar plugin already names seasons
    and weekdays under the clock, as text only);
  - the full design block is in git history (ROADMAP.md, 0.20.0).
- **Figures after 0.41.0** (what the base-mesh work left; the user closed the rest on 2026-12-14): *the creatures*, deferred by the
  maintainer on 2026-12-12 ("We'll do the creatures later. Let's concentrate on the playable races first": the look of the old
  creatures, goblins, troll, ogre, herb woman, tiger, snake; the orcs stay the Meshy models they are); the sculpted voxels that are
  no light meshes (the centaur and the drider, whose upper body is a humanoid's; the earth elemental, the worm, the tiger, the
  snake and the cobra, whose light versions were no better; the kit's own heads of the goblin, goblin scout, brute, skeletons,
  giant, fiend, imp and kobold, whose faces are painted in the smoothing); Hezrou, Nalfeshnee and the ogre zombie keep the brute
  until the user supplies models; the light quadrupeds' bodies are rather tube-like from the side (the horse most) and the wolf's
  muzzle long, and the engine weighs the skin itself (the nearest bones), so a joint's weights can't be set where the mesh is made
  (a field in the model: a proposal, not made); the hats (straw, chef, wizard) are still the kit's scripted pieces; more builds
  for the playable bodies than the three, children's and old people's bodies for the cast.
- **Round buildings, what they leave out** (0.40.0): free rotation of props (a torch on a curved wall turns to the nearest quarter),
  round stairs, string courses and bands along the curve, and collision of a round building placed as an object (it keeps its box).
- **The example's tavern** (content, found while 0.36.1 was finished): its two floors don't line
  up (the stairs up stand at the ground floor's north wall, 14,2-14,3, the stairwell down on
  `tavern_upper` at 14,11 near its south side): moving the stairwell means moving its portal and
  spawn.
