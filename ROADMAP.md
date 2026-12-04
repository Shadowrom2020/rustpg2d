# R(ust)PG2D roadmap

Planned features of R(ust)PG2D, grouped into themed releases, with the design decisions and the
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
   `status()` field for every new state (`attacking=`, `shake=`, `pad=`, …) rather than
   reading screenshots for it; use screenshots for looks. Never delete with a relative path
   after `cd`; use a fresh scratch folder instead.
11. **Dependencies and packages.** A new crate that links a system library (gilrs → libudev)
    means: the CI apt lines (`ci.yml`, `release.yml`), the README's build prerequisites, a
    check that the release game still needs glibc ≤ 2.34 (`objdump -T target/release/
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
   user's request of 2026-11-26), then what its testing by hand turned up (*Finishing touches*),
   then the project looked over for what can be easier, faster and less fragile (*Solid ground*,
   0.36.2, the user's request of 2026-11-30), then a new look (maps and the bestiary on
   parchment, and the pixel look replaced by a painted, realistic one: 0.37.0, the user's
   decision of 2026-12-01), then a world to explore (corpses that are looted, a world map with
   travel by mount and ship, round ground: 0.38.0), then the world drawn in three dimensions
   with the isometric look kept (a 3D scene with a depth buffer instead of pictures sorted by
   hand, and shadows that follow the sun: 0.39.0, the user's request of 2026-12-04), then finer
   shapes (round buildings, more builds for the figures, and controllers leaving: 0.40.0), then a way in for new creators,
   then the platforms
   (*Shipping*: Steam and signed downloads, just before 1.0.0; mouse and keyboard only, no
   controllers, touch or phones: the user's decisions of 2026-11-23 and 2026-12-01).
6. **1.0.0:** the formats freeze.

Behind us: everything up to *Solid ground*, the last four released as pre-releases
(`v0.35.0-alpha.1`, *A New View*: the isometric view and visual scripts; `v0.36.0-alpha.1`, *The
Studio*: the new editor and platform layer; `v0.36.1-alpha.1`, *Finishing touches*: what testing
the Studio by hand turned up; `v0.36.2-alpha.1`, *Solid ground*: loading, scaling, memory, the
weak spots, dark rooms and lit windows). Their record is [CHANGELOG.md](CHANGELOG.md); how the result works and why, with
what is still open (*Known gaps*), is [Documentation/architecture.md](Documentation/architecture.md).
Next: *A new look* (0.37.0).

Each version has a theme, and items may move between versions.

Almost every item below changes the engine. The user agreed to the direction with this roadmap,
and each item's *Engine* line names the addition. When an item starts, confirm its details with
the user in a short plan before changing Rust code (CLAUDE.md, *Content first*). Build whatever
can be content as content: the library and example parts of each item.

## 0.36.2 — Solid ground

Before new creators are led in (*Learning*): the project looked over once for what can be easier,
what can be faster and what is fragile (the user's request of 2026-11-30). The items come from a
first reading of the code and from measurements on the example (2026-11-30, this machine, a debug
build, NVIDIA GPU); each item starts by measuring or reading further, and what turns out not to be
worth it is struck with the reason. No item changes a file format.

**What the first look found.**
- **A frame is cheap, loading is not.** The village (124 entities) takes about 1 ms a frame
  without vsync (update 0.0 to 0.1 ms, draw 0.4 to 0.8 ms): there is nothing for threads to win in
  the steady frame on a desktop. The first frame took 2.8 s, a play-test in the editor 782 ms to
  make its game (with models shared) and its first drawn second ran at 6 fps: the time goes into
  loading and into the first poses.
- **Start-up grows with the project, not with the map.** `Assets::load` reads every sheet and
  material, `Models::load_shared` parses every 3D model (291 files, 52 MB in the example) and every
  item's model one after the other on the main thread, whether the first map shows them or not.
  Since 0.36.1 every item has a model (its icon and its look on the ground are rendered from it):
  224 in the example, 703 in a game that takes the whole library.
- **One thread does everything in the game.** Threads exist only in the editor (export, packs,
  the project file, art jobs, the agent server, file dialogs) and for one sound decode. The drawing
  context is thread-local (`gfx`), Rhai is used single-threaded, and the web game has no threads
  at all: what is moved off the main thread must also work spread over frames.
- **Big single files and objects.** `Game` has about 150 fields and `runtime/mod.rs` 4,900 lines;
  `WorldState` about 80 fields; the editor's `shell.rs` 6,900 lines, `mapview.rs` 4,200. CLAUDE.md is
  130 KB, most of it one paragraph of the editor's script words.
- **Tools that trip:** see *Weak spots* below (three agents hit two of them on one day).

- [x] Measured first: a profile of loading and of a frame — `feature/perf-baseline`

  **Done.** `RUSTPG2D_PERF=1` (`engine/src/perf.rs`; the web game `?perf=1&autoplay=…`) says each
  loading step, the ten slowest models, the first frame, when the poses settle, memory and the
  atlas, map changes, saves, fight rounds and once a second the frame's time by system;
  `scripts/perf/measure.sh` and `stress.py` take the numbers, kept with the ranked list in
  `Documentation/architecture.md` (§8, *Measured baselines*); the smoke run fails when loading the
  example takes more than 6 x 4.1 s. The example's game is made in 1.8 to 2.6 s (3D models 62 %,
  most of it reducing each texture to 32 colours; sounds 0.4 s, also when muted); the stress
  project (3,508 entities) runs at 8 to 9 ms a frame in a release build, 6.5 ms of it updating:
  patrols' collision scanning every entity (3.5 ms) and the clock's every-entity search (1.9 ms);
  the pose atlas is full on both maps and never settles. Not measured: the test Mac (not
  available), a browser with a GPU (the web game ran in headless Brave on SwiftShader only).

  **Decided while building.** The integrated GPU stands in for weak graphics beside lavapipe: it
  can't present on this desktop (the compositor won't take its buffers), so it draws for a
  headless Weston in a container (`scripts/perf/in-weston.sh`). The machine is shared with other
  builds, so `measure.sh` also gives the best of the runs. The loading check is a line of
  `scripts/ci/smoke.sh`, not a test: a factor of 6 over this machine's lavapipe debug number,
  since CI's machines are slower and vary by two. The stress project is made in blocks stamped as
  structures because `place_entity` gets slower with every entity on the map (a finding for
  *Easier*'s agent work).

  **Goal.** Numbers every later item is judged by, taken the same way each time, also on weak
  hardware.

  **Design.**
  - **A loading report:** `RUSTPG2D_PERF=1` prints start-up in steps (project read, sheets,
    materials, models with the slowest ten, item models, the map, scripts compiled, first frame,
    first frame with every visible pose drawn), in the game and in the editor (project opened,
    first map tab, Play). Memory: resident size after loading and the model atlas' pages.
  - **A stress project** made by script (not shipped): a 200 x 200 map with 1,000 characters on
    schedules, 2,000 props, 500 items on the ground, a fight of 30, the whole library's assets
    in its definitions. The example alone never shows where things stop scaling (every-entity
    loops each frame, the occupancy grid rebuilt each frame, sorting, A* with many walkers).
  - **Weak hardware:** the same runs on lavapipe (the software renderer the tests use), in the
    browser, and on the test Mac; a release build. Frame time budget: 16.6 ms on integrated
    graphics for the stress project's village-sized part.
  - **Kept:** the table in `Documentation/architecture.md`, and a test or smoke check that fails
    when loading the example takes clearly longer than the kept number allows.

  **Engine.** Timing lines only (`runtime`, `render`, `studio/src/play.rs`).

  **Verify.** The report on the example and the stress project, debug and release, three machines.

- [x] Loading: only what is needed, and not one after the other — `feature/loading`

  **Done (2026-12-01).** The game reads the models and item models its first map shows
  (`runtime/needs.rs`) side by side on scoped threads before it starts, the rest beside the frame
  (two threads; the web a few ms a frame), anything asked for earlier when it is asked
  (`Models::get`: `OnceCell` slots, so every answer is the one of a model loaded at once);
  entering a map reads its needs side by side (`Models::need`); sheets and materials are decoded
  side by side, the sounds beside the models; the editor reads all models side by side; the
  Play tab shares item models (`ItemCore`). Only the main thread makes textures (stated in gfx,
  a test). The pose atlas: a pose keeps only what it draws. Numbers (release, NVIDIA, best of
  three, load 2 to 5; `Documentation/architecture.md` §8):

  | | before | after |
  |---|---|---|
  | example: game made / first frame since the start | 1.67 s / 1.96 s | 0.20 s / 0.46 s |
  | of it: models / sounds / sheets | 1.08 / 0.38 / 0.10 s | 0.09 / 0.10 (beside) / 0.04 s |
  | example, debug on lavapipe: game made | 2.72 s | 0.28 s |
  | stress project: game made | 2.21 s | 0.30 s |
  | editor (debug): project's models / Play tab's game | 2.15 s / 0.58 to 1.6 s | 0.85 s / 0.22 to 0.31 s |
  | village, 20 s: atlas pages used, pages cleared, new poses a second at the end | 8 of 8, 5 to 6, 30 to 56 | 4 of 8, 0, 2 to 11 |
  | stress map, 24 s: renders, pages cleared | 4,785, 45 | 2,918, 3 |

  **Decided while building.** The atlas thrashed because the looping clips play on the clock at
  their fps: the kit's idle is 10 s at 8 fps (80 frames per look and facing), sitting 85 to 128,
  the axe idle of work 135, so one loop of the village needs about 950 poses where 8 pages held
  about 580 in frames sized for the figure's whole reach; the pose keys repeat (whole frame
  numbers). Cutting each pose to what it draws halves its room and fits the village without
  changing a picture (big poses with their own texture and portraits keep their frame). No
  stand-ins: what isn't loaded when it is needed is read then (a wait of milliseconds, rare after
  the map's needs). `quantize` isn't repeated work: the textures it reduces are the 80 props'
  Meshy JPEGs, never stored reduced; loaded on demand they cost 0.09 to 0.12 s, so no cache on
  disk. Struck: *First poses* (rendering the visible ones behind the fade-in, GPU skinning): a
  pose costs 0.22 to 0.58 ms (release), the first frame 21 to 66 ms with its 24; worth it only
  with *Scaling*'s numbers. Sounds are still decoded when muted (side by side it is 0.1 s,
  beside the models). Not measured: the test Mac, a browser with a GPU.

  **Goal.** A game starts in well under a second on the example and does not start slower
  because the project has a thousand assets its first map never shows.

  **Design.**
  - **On demand:** a model, an item's model, a sheet is loaded when something first asks for it
    (a map's entities and their definitions' states, the party, what the HUD shows), not all at
    start. What a map needs is known when it is entered: load that, then the rest in the
    background or never. The editor's thumbnails already ask only for what is on screen
    (`thumbs::boxed`); `render::shared` already keeps what is loaded between the editor and Play.
  - **In parallel:** reading and parsing (glTF, PNG / JPEG decode, the texture reduced to 32
    colours, `model::compact`) are pure functions of bytes: worker threads (the standard
    library's scoped threads; no new dependency unless measuring says so) hand finished `Model`s
    and `Image`s to the main thread, which alone creates textures. `Model` and `Image` must be
    `Send` (`ItemMesh` holds a `RefCell` for its texture: created on the main thread after).
  - **The web** has no threads: the same queue, worked off a few milliseconds a frame behind a
    loading bar, and the first map's needs first.
  - **Meanwhile:** something not loaded yet draws as the mannequin / its icon / nothing for a
    frame or two (as an item's pose over the render budget does today), never as an error.
  - **A cache on disk** (parsed, reduced models keyed by the file's stamp, in the per-user cache
    folder; not in exports' data, or as a build step of the export) only if parsing in parallel
    is not enough: decide by the numbers.
  - **First poses:** `RENDERS_PER_FRAME` spreads pose renders over frames; the first second of a
    map still stutters (6 fps in the editor's Play). Render the visible ones behind the fade-in
    of a map, the most visible first, and measure whether CPU skinning or the render passes cost
    (the backlog's *GPU skinning* is judged here).

  **Engine.** `render/mod.rs` (`Assets`), `render/model.rs` (`Models`), `model.rs`, `sys.rs`
  (reading from a data.pack on a thread: `Pack` reads by seek), `runtime` (map enter), `gfx`
  (textures made from finished images only on the main thread: stated and asserted).

  **Verify.** The loading report before and after (example, stress project, web, lavapipe); the
  golden pictures unchanged; a game whose model file is missing or broken still starts and says
  so; the export with a data.pack; hot reload in a dev play-test.

- [x] Work beside the frame: what threads are for, and what not — `feature/background-work`

  **Goal.** Nothing a player or creator waits for blocks a frame, and the rules for threads are
  written down so they don't spread by accident.

  **Design.**
  - **The rule:** the simulation (`Game::update`: events, scripts, fights, the dice) stays on
    one thread and in one order, or autoplay runs, seeded dice and save games stop being
    repeatable. Threads take work whose result is handed over whole: loading (above), saving,
    searching, encoding.
  - **Candidates, each measured before it is done:** writing a save (the whole `WorldState` as
    RON plus its thumbnail's PNG: an autosave on a map change is felt if it takes more than a
    frame: serialise on the main thread, write and encode beside it, as `project_file.rs` does
    for the editor); screenshots and photo mode's PNG; A* for many walkers at once (a budget of
    nodes a frame and paths kept, before any thread: `path.rs` keeps scratch memory per thread
    already); the ground's chunks built when a map is entered; music decoding (one thread
    exists).
  - **The editor:** *Check the project*, Find usages, search, the unused-files scan and the
    library's listing run on the main thread over every definition and map: measured on the
    stress project, the slow ones become jobs like the export (`exportjob.rs` is the pattern:
    work on a copy, a step, *Stop*). Saving packs the project file on a thread already.
  - **Not done:** a parallel entity update, a render thread, an async runtime in the engine.
    Say so in `Documentation/architecture.md` with the reason (order, the web, wgpu's device
    shared with egui).

  **Engine.** `runtime` (saving), `path.rs`, `ground.rs`; `editor-core` (jobs).

  **Verify.** Frame times across an autosave and a map change (no frame over the budget on the
  example); autoplay runs byte-equal in their status lines before and after (seeded); the web
  game.

  **Done** (2026-12-01). Measured first, the biggest first (release, NVIDIA, a quiet machine; the
  numbers in `Documentation/architecture.md` §8, the rule and its reasons in §4 *Work beside the
  frame*): a save's file and thumbnail and photo mode's PNG go to one writer thread
  (`runtime/writer.rs`; a quick save's frame 15 -> 3 ms, a photo's 66 -> 2.2); the next map is read
  and its tile grids made while the screen fades out (`runtime/mapread.rs`), the ground's blocked
  tiles found a chunk at a time and its chunk textures copied by rows, a minimap's picture of the
  map drawn three bands a frame (forest -> Wilds: the worst frame 149 -> 17.4 ms). The editor: the
  project check an agent's write returns is memoised by what it reads (`projectcheck.rs`;
  `place_entity` 18.4 -> 8.2 ms on an empty map, 26.5 -> 16.5 on 3,500 things), *Clean up unused
  files* looks on a thread (41 to 54 ms -> 2). Seeded runs: the same status lines and save files
  (what differs between two runs of the old runner differs alike). Not done, by the numbers: A*
  (at most 0.036 ms a frame with 1,000 walkers), *Check the project*'s other checks (30 ms), the
  first search's index (25 ms), *Find usages* (12 ms), the Library tab's first frame (55 to 70 ms,
  its pictures: *Loading*'s), music decoding (*Loading*'s). The web game: built and linted, not
  run.

- [x] Scaling: the loops that touch everything — `feature/scaling`

  **Goal.** A map ten times the village still runs at 60 fps on integrated graphics.

  **Design.** From the stress project's profile, in the order it shows: the occupancy grid
  rebuilt every frame from every entity (rebuild when something solid moved, or update by
  entity); loops over all entities for things few have (schedules, crops, spawners, barks,
  lights: keep lists by what an entity has); characters far from the hero (a coarser step for
  schedules out of sight; no pose renders for what isn't drawn); drawing sorted every frame
  (only what is in view is sorted and drawn: check that culling comes before the sort); string
  ids looked up in `Database` by linear search on hot paths (`db.item(id)`, `db.prop(id)`: an
  index built once); allocations per frame (status strings, `Vec`s built to be iterated once).
  Nothing here is done without its line in the profile.

  **Engine.** `runtime/mod.rs`, `occupancy.rs`, `defs.rs` (lookups), `render`.

  **Verify.** The stress project before and after; the example's golden pictures and autoplay
  status lines unchanged.

  **Done** (2026-12-01). The profile's two lines, the biggest first: collision's narrow phase asks
  only who the occupancy lists near each block of 4 x 4 tiles (`patrol` 4.09 -> 0.43 ms a frame),
  and the clock's question who waits for the hour finds placed entities by an index by uid
  (`clock` 1.99 -> 0.13 ms). The stress project, release, same session (medians; `measure.sh`):

  | | NVIDIA before | after | Intel iGPU before | after |
  |---|---|---|---|---|
  | standing: frame / update (ms) | 8.8 / 7.0 | 2.4 / 1.2 | 9.9 / 7.6 | 3.6 / 1.8 |
  | walking: frame / update (ms) | 8.8 / 7.0 | 2.4 / 1.2 | 10.0 / 7.9 | 3.3 / 1.6 |

  Three seeded runs of the example (a walk in the village, a fight with `seed 1`, a day with
  `settime`, `RUSTPG2D_FIXED_STEP`) give the same status lines before and after. Not done, by the
  profile: the occupancy rebuilt by what moved (0.27 ms a frame, 0.09 of it the new list of who
  stands where), lists by what an entity has, a coarser step far from the hero, the sort and
  `Database` lookups (each under 0.2 ms; `db.item` / `prop` / `character` / `sheet` have an
  index already, `DefIndex`), the clock asked only when an Hour trigger's hour passed (0.13 ms).
  Found outside the engine:
  `place_entity` of the agent server saves, refreshes the references and checks the whole
  project per call (11 ms on an empty 200 x 200 map, 52 ms with 3,500 entities): for *Easier*.

- [x] Easier: the ways in and the long ways round — `feature/easier`

  **Goal.** The most common things a creator does take fewer steps and fewer words to know,
  found by doing them, before the tutorials write the long ways down.

  **Design.**
  - **Ten tasks, timed and counted** in the window by someone who has not built the feature (an
    agent with the manual only, then the user): a new game to a walking hero; a second map joined
    by a door; a shopkeeper; a locked chest with a key elsewhere; a quest of two steps; an enemy
    that drops loot; a spell on the hero; a house built and furnished; German added; the game
    exported. For each: clicks, typed words, dead ends, what had to be looked up. The three worst
    are mended here, the list goes to *Learning* as the tutorials' order.
  - **Recipes instead of fields** where the count says so: *Make it a shopkeeper* / *a locked
    door* / *a container* / *a quest giver* / *a light that can be lit* as one choice that sets
    the fields and events (today a preset is an asset of the starter library a new thing starts
    from, *New… › as one of the asset library*: check what exists and what creators still build by
    hand).
  - **What to do next:** the Overview's checklist, empty pages' next step, and Problems' *Fix*
    buttons looked at again against the ten tasks; every refusal says what to do instead.
  - **Less to choose from:** menus and pages counted (the Map menu's about 48 entries, the
    settings pages' fields, *Show all fields*): what a new creator never needs moves behind
    *More* or advanced, by the tasks' evidence, not by taste.
  - **For those who build with agents:** `mcp_build` (a whole game by tools alone) repeated with
    a model that knows nothing of the project: where it guesses wrong, the tool's description or
    its error says more.
  - **For us:** CLAUDE.md split (the script words' reference into a file of its own that is
    read when needed; the rules stay), so sessions and people find the rule in it.

  **Engine.** None (`studio`, `editor-core`, the starter library's *Merchant*, the manual).

  **Verify.** The ten tasks again, counted; UI tests for the recipes; the user's own pass.

  **Done** (2026-12-01, by an agent with the manual; the user's own pass is still to come). The
  ten tasks in the window, scripted with real clicks and typing in a new game made with the
  basics (clicks, besides typing and Ctrl+N / F5 / E; a dead end = a way the window offers that
  doesn't lead there, or something one has to know that it doesn't say):

  | # | Task | Before | After |
  |---|---|---|---|
  | 1 | A new game to a walking hero | 2 clicks, its name, F5, E | the same: short already |
  | 2 | A second map joined by a door (transition zones) | 11; the other map's tool had to be picked again although the bar said it waited | 9 |
  | 3 | A shopkeeper (*as one of the asset library*) | 17; dead end: the library's *Merchant* sold nothing; the shop's stock behind two folds (*Items*, the new entry) | 10 (*Merchant* trades); a shop by hand 5 instead of 7 |
  | 4 | A locked chest, its key on another map | 22; dead end: the chest's own container started empty (no state to open to: its lid never opened, nothing said why) | 20, the lid opens |
  | 5 | A quest of two steps | 9 to giver and steps (+6 in the form for step 1 *has the key*); the designer said "It Nothing starts it" beside "Given by Tilda" | 9 (+6); the designer says only what holds now |
  | 6 | An enemy that drops loot (*Giant Rat*) | 16; a new loot line at 0 % never dropped | 13, the line drops |
  | 7 | A spell on the hero | ~25; dead end: the hero's *Class* in its form is ignored for the player; the event's pickers offered no library class or spell before a Library trip | 15 (*When the map is entered*: *Set class*, *Learn spell*, both *From library*); the hero's tab says the way |
  | 8 | A house built and furnished | dead end: *House* refused a new game ("make a prop with a Building shape first"); ~10 with a Library trip; furnishing a room ~20 (counted from its steps, not run to the end) | the house 4 (*Built like* offers the library's houses); furnishing not shortened |
  | 9 | German added | 2 to the table, then each of 58 texts typed | the same |
  | 10 | The game exported | 2 (*Publishing*, *Export*) | the same |

  Mended: the house in a new game, the forms' folded lists (an empty list's *+ Add* on its row, a
  new entry open, a loot line at 100 %), a placed thing's own starting as its definition's, the
  other map's Zones tool readied for a transition, the hero's class said where one adds it, the
  map Inspector's pickers offering the library, the quest designer's stale lines, the *Merchant*.
  *For us*: CLAUDE.md 133 KB -> 47 KB, its reference in `Documentation/dev/` (`editor-script.md`
  kept complete against `run_script` by a test, `workspace-map.md` against the source files,
  `game-autoplay.md`). The order for *Learning*'s tutorials, the longest first: 8, 7, 4, 3, 6, 2,
  5, 9, 10, 1. Struck, with the reason: *recipes* (*Make it a shopkeeper*, *a locked door*…): the
  library's presets (merchants, *Locked Chest*, *Old Chest*) cover the starts, and the counts left
  (a lock's key, a shop's stock, a step's *has an item*) are fields a recipe would still ask for;
  *less to choose from*: the Map menu (48 entries) and the settings pages were never opened on
  the ten tasks, so the evidence names nothing to move; *agents*: `mcp_build` with a model that
  knows nothing of the project wasn't run (it needs such a model's session, not this one).
  Still long and left for *Learning* or later: a step's *done when the player has an item* only
  in the form; a house's inside (an interior map, its portals and furniture: not counted);
  translating 58 texts one by one; the map Inspector's small panel (a container's fields need
  scrolling there).

- [x] Weak spots and pitfalls — `bugfix/weak-spots`

  **Goal.** The things that bit during 0.36.0 and 0.36.1, and the ones a reading found, mended
  or fenced.

  **Design.**
  - **Known gaps** (`Documentation/architecture.md` §8, carried over from 0.36.0 and 0.36.1): the
    behaviour ones mended or kept there with the reason (the fifteen id fields renames don't
    follow, a turned bed's use spot, someone lying untinted, an undone library add leaving its
    pictures, full paths in the log and the Problems list, library assets without translations).
    *Done (`bugfix/weak-spots-gaps`):* renames follow all fifteen fields (`Renamer::follow`: not
    collected as dependencies; `NOT_FOLLOWED` empty); a turned prop's use spot and its user's
    facing turn with it (`PropDef::use_spot_facing`, `tests/play/furniture.rs`); someone lying keeps
    their tint (the same test: 1.7 % of the pixels round the bed differed invisible, 12 % now); an
    undone library add takes the files it copied away (`history::Extra::Copied`); the Problems list
    writes `~`; the Library tab turns a prop's model. Kept with the reason in §8: the carry
    animation (art), sounds and buildings not shared with the Play tab (no numbers asking for it),
    pictures in the Inspector's pickers (UI of its own), library assets' translations (a redesign:
    bundles carrying `lang/`, the starter translated first), an item's model standing still in the
    Library tab, the terminal's full paths (on purpose).
  - **Tools that trip (seen 2026-11-30):** the `starter_history` example reads every local
    branch (`git log --branches`) and writes other branches' unmerged work into the history:
    it takes the current branch and the tags only. Opening `assets/starter_library` as a
    project and saving rewrites its `project.ron`: saving leaves a file alone whose content
    means the same (or the starter's `project.ron` is brought up to date once). A CHANGELOG with
    only *Maintenance* under *Unreleased* fails `the_changelog_is_cut_into_releases_and_the_news_counted`:
    a release with nothing for creators is allowed. The figure kit's full build takes 20 to 30
    minutes for any change: built per file by what changed (hashes per output in the manifest).
    *Done (`bugfix/weak-spots`):* `starter_history` reads `git log HEAD --tags=v*` (the file
    unchanged on the branch); the starter's `project.ron` brought up to date once, as content
    (test `the_starter_folder_saved_again_is_the_same`: project.ron and every defs file); *What's
    new* leaves out a release with only *Engine* / *Maintenance* notes; the kit's build smooths
    only what changed (`smoothed_from` per output; `--full`; `--check` unchanged): a gear change
    rebuilt in 74 s instead of 72 minutes (a loaded machine), the outputs those of a full build.
  - **"The game never panics on bad data":** about 90 `unwrap` / `expect` / `panic!` in
    `runtime` and `render` outside tests: each read; those that bad data, a missing file or a
    script can reach become a logged error. A fuzz-like test: the example with random
    definitions' fields emptied, ids broken and files missing must start, enter each map and
    play ten seconds. *Done:* 43 outside tests (58 in tests): 2 reachable by a save (a stack of
    none put on, `equipment.rs`: now logged), 10 only by a mistake in the code (the companion
    window's, the options' row, a patrol's walk, the model shaders'), 31 can't fail; `tests/play/bad_data.rs`
    (two seeded rounds, 40 run once: no panic found beyond those two).
  - **Scripts:** a script may run 2,000,000 operations per call: a slow hook each frame is a
    slow game with no hint why. Time per function in `RUSTPG2D_PERF` and in the Play tab's
    Console; a warning in *Script errors* when one call takes more than a few milliseconds.
    *Done:* `script.rs` times calls per function with `RUSTPG2D_PERF` and in dev games; over
    4 ms once per function in *Script errors*; `[perf] scripts …` lines (not yet a Console
    command of its own).
  - **Save games:** `WorldState` is one RON document with about 80 fields, each new one needing
    its serde default by hand; a test that every field of a 0.35 save and of a save from each
    release since loads exists for 0.35 only: a save of every release kept as a fixture, and a
    round trip (save, load, save: equal) on the example after ten minutes of autoplay. *Done:*
    saves of 0.36.0 and 0.36.1 made by their own games (`saves_of_the_releases_since_0_35_load`);
    `tests/play/save_round_trip.rs` after two minutes of play (it found a save during the load's fade
    writing no map: delayed until the map is entered, *The hero's rules and a save while loading*).
  - **Memory:** every model, and the pictures of every sheet, stay loaded for the game's life;
    the atlas has a size limit (`model_atlas_mb`), the rest has none: measured on the stress
    project, with *Loading*'s on-demand as the cure and a way to let go of a left map's assets.
    *Done (`bugfix/weak-spots-gaps`; debug, NVIDIA; `Documentation/architecture.md` §8 *Memory*):*
    the memory only grew, to everything the definitions name once *Loading* had read all models
    beside the frame (example 1,045 to 1,059 MB, stress project 1,264 to 1,283). A model's texture
    is held once (it was twice), and above 192 MB of loaded models entering a map lets go of those
    neither it nor the map before shows (`Models::let_go`, `malloc_trim` after it) and stops the
    loading beside the frame: example 675 to 736 MB after the first map change, stress project 907
    to 937; a map whose models were let go is entered in 5 to 170 ms (debug, at the black point).
    `[perf] let_go`, `held`, `mem … swap_mb` lines; test
    `models_only_a_left_map_needed_are_let_go_and_come_back` (no GPU), a scripted tour of the
    example with `RUSTPG2D_MODELS_MB=0` (pictures on return looked at). Not done: the sheets'
    pictures (131 MB on the example, 260 on the stress project: which a map needs isn't known from
    its entities), a release build's map entry, the web game.
  - **Big files:** `Game`'s 150 fields and the 4,900 lines of `runtime/mod.rs`; `shell.rs`'s
    6,900: no rewrite, but the parts that every change touches and that conflict in merges (the
    `Shell` / `Viewer` field lists, `run_script`'s one `match`, `Game::status`) get a shape in
    which two branches can add a line without meeting (a table or a registration per module).
    *Done (`bugfix/weak-spots-shape`):* the merges replayed (`git merge-tree`) named the spots:
    `Game::status` is `runtime/status.rs`, a field a line (the manual's `17-testing.md` describes
    it a field a line too); the pages and workshops are one `Pages` borrowed whole by `Viewer`,
    `Shell { … }` / `Viewer { … }` a field a line; the pages' script words are the table
    `crates/studio/src/words.rs`; the editor's `mod` lines sorted. Output unchanged byte for byte
    (game and editor runs compared); two branches each adding a page, a word and a status field
    merged without a conflict. Left alone with the reason in `Documentation/architecture.md` §8
    (*Where branches meet*): `runtime/mod.rs` and `Game`'s fields (what a later split would be),
    the `Tab` matches, the game's autoplay commands, CHANGELOG / ROADMAP conflicts.
  - **Tests that depend on the machine:** the golden pictures' tolerances, clock-timed UI tests
    (one flaked on CI in 0.36.0), tests that install the whole starter library: listed, timed,
    and the timed ones made independent of the clock. *Done:* listed and timed (912 tests);
    the map history's merging of quick edits takes a moment handed in, the drops handed between
    windows don't expire in tests; the slow ones (a game made per case in `on_top.rs`, the
    starter pack built whole) are named in the report, not yet made cheaper.
  - **Dependencies:** wgpu, winit and egui move together by hand; what happens when egui moves
    to a wgpu the engine's shaders don't pass is written down as a procedure (a branch that
    tries the next egui each release of it, as *Library updates* did for glam). *Done:* the
    steps in `Documentation/architecture.md` §1.
  - **Platforms nobody runs daily:** Windows and macOS are checked at releases only, the web by
    one headless run: the smoke run on a release's Windows and macOS packages in CI (they start,
    a map draws, `status` prints) instead of by hand.
    *Done (`bugfix/weak-spots-platforms`):* `scripts/ci/package-smoke.sh` (bash: Linux, macOS, Git
    Bash on Windows; a time limit on every run, pictures checked for more than one colour) and
    ci.yml's advisory jobs *Windows package* (the zip on `windows-latest`, WARP allowed with
    `RUSTPG2D_ALLOW_SOFTWARE=1`), *macOS package* (the signed app's zip, `codesign --verify`, the
    runner's Metal) and *Web game* (the AppImage's editor exports the example, headless Chrome with
    SwiftShader plays it); *Packages* runs the same script on the AppImage. Run here on Linux
    only (release binaries, a package made with `xtask dist`); the Windows and macOS jobs and
    the web job first run on the next release pull request (or *Actions › CI › Run workflow*).

  **Engine.** Small and scattered (error handling, timing, tests, tools).

  **Verify.** Each bullet names its test or run; the fuzz-like test in `cargo test`.

- [x] Windows as something put on a wall — `feature/wall-windows`

  **Goal.** A window is placed on a wall, whatever the wall is made of, instead of being a wall
  piece of its own with its own texture; by day it is dark glass or lets light in, at night it
  glows or goes dark.

  **Found (the user, 2026-11-30).** In the tavern, the bakery and similar interiors the wall
  pieces with a window (`plaster_window`, `lit_window`, `stained_glass_window` and their `_thin` /
  `_side` forms) have another texture than the wall beside them, so every window shows as a patch.

  **Design.**
  - **First read what exists:** the interior walls are block props (`PropDef.block`, drawn by
    `draw_block`, cut down by `iso::hides`), and a window today is a block with its own picture;
    buildings from measurements already have `Opening`s (doors and windows by `WallSide`, placed
    with *Click a wall for a window*); `window_glow` is a prop of its own. Decide from that which
    of two shapes costs less: (a) a window as a decoration that stands ON a wall block, the way
    wares stand on a counter since 0.36.1 (it follows the wall when it is cut down or fades, by
    position, no new field), drawn on the wall's face; or (b) block walls taking `Opening`s like
    buildings do. (a) is expected to be the smaller one and works for any wall.
  - **Placing:** in the map view a window is put on a wall with one click and snaps to the wall's
    face and to a sensible height (see the next item); it turns with the wall's side; the Build
    tool's *doors: window* does the same for walls it builds.
  - **By the hour:** a window's look and light follow the clock without events: by day a little
    daylight falls in through it indoors (a soft light at the window, only where the map's
    lighting isn't *Bright*), in the evening an outdoor window of a lived-in house glows warm
    (what `lit_window` / `window_glow` do by hand today), late at night it goes dark. As content
    where possible (a prop's states switched by the Hour trigger a definition may carry, a light
    per state); an engine addition only if states by the hour for scenery without a uid can't be
    done so.
  - **The example:** every window of the tavern, bakery, apothecary, shop and houses replaced
    (the walls behind become plain wall pieces of the room's material); the old window wall props
    stay in the library for projects that use them, marked as old in their names, or are removed
    if nothing but the example used them (the clean-up's rule).

  **Decided while building (2026-11-30, `feature/wall-windows`, content only).**
  - **Why the patches:** a wall piece draws one 64 × 64 picture of `painted_walls.png` on each of
    its faces (`iso::draw_block`), and the window pieces' pictures paint their own wall round the
    window: `plaster_window*` (frame 14) a rougher plaster with stones showing and a beam down the
    left and along the top, where *Plaster panel* (12) has only the top beam and the tavern's
    walls are *Timber frame* (21); `lit_window*` (18) and `stained_glass_window*` (19) a brown stone
    beside the blue-grey *Grey stone wall* (11). No other texture or brightness is involved.
  - **Shape (a) works as content for the back walls:** the windows are 3D props whose model lies
    off the ground (`Models::in_the_air`), so `Game::supports` takes the wall piece under the
    middle of their hitbox as what they stand on and the drawing order (`iso::order`: a point at
    the wall's foot after the wall's box) draws them right after it, behind whoever walks in front.
    Four looks (*Window*, *Leaded window*, *Stained-glass window*, *Shuttered window*) built by
    `scripts/art/props/windows.py`, scenery, no states. Facing south: hitbox 32 × 12 (not 8: the
    Build tool's `is_wall` would take a 3D prop 32 × ≤ 8 on the 32 grid for a wall piece), snap 32,
    the model's back 6 px south of the hitbox's middle = on the face; its feet a point on the
    wall's foot line, after the wall's box (nobody's feet come within 10 px of a wall, so a point
    is enough for those in front). Facing east: a second prop *(on a west wall)*, snap 8, put on
    the 8 px cell just east of the wall; its hitbox 4 × 40 lies wholly east of the wall pieces and
    is ordered as a box (a point there was drawn over a hero standing in front of the window's
    north half: points go by depth); so it stands on nothing (its middle isn't in the piece), which
    only matters when a west wall is cut down. **R** can't serve: scenery snaps to the grid by its
    feet, which a quarter turn doesn't move, so one prop can't reach both faces. Placing an *object* (an entity) puts its
    feet 1 px north of the tile's edge (`grid::snap_feet`, `FEET_INSET`): it is then ordered before
    the wall and hidden behind it, which is one more reason windows stay scenery for now.
  - **The example:** all 29 window pieces of 14 interiors (also the mill, smithy, stone house,
    chapel and the cottages) and the library's room structures (`room_bedroom`, `room_small`,
    `room_tavern`, `room_bakery`, `room_chapel`) have the room's plain piece with a window on it.
    The nine old window pieces stay in the example and the library, named *… wall piece (old…)*:
    the Build tool's *doors: window* still puts them in (Rust), and the editor's tests pick one.
  - **Not by content (waiting for the maintainer):** a window on a wall that is cut down in front
    of the hero falls with the wall's height and is drawn on the floor below the stub (seen:
    `on_top=window_plain@7,7>plaster_panel_thin:stub`); the hour (scenery has no uid and no events,
    and an object window can't be placed on the face, see above); the Build tool placing these
    windows. The dusk and night models are built by the script but not used.

  **Done (2026-12-01, `feature/wall-windows-hours`, approved 2026-11-30).**
  - **Prop states by the hour** (engine): `PropState.hours: Option<[f32; 2]>`; `PropDef::shown_state`
    = the chosen state when it isn't the first, else the first state whose hours hold the clock.
    The runtime looks once an in-game minute (`runtime/hours.rs`): placed props take it as their
    state (`RtEntity::by_hour`; `set_prop_state` clears it and wins; a state the clock set isn't
    saved), scenery in its state bits (put back before the map is cached), and only the scenery
    whose shown state changed has its light taken again. `prop_acts` doesn't count such states (a
    window stays scenery); the map view shows the hour's states while its light is on.
  - **One prop per look, turned for a west wall:** the *on a west wall* forms are gone; the windows'
    hitbox is 40 x 12 (ordered as a box both ways: facing east it lies 12 x 40 inside the wall, so
    `supports` takes the piece it lies on, which the cut-wall rule below needs), and the editor puts
    them on walls itself (`build::hangs_on_wall`, `Workspace::wall_mount`, `build::mount_on`): a
    click on a wall piece's tile or on the floor tile in front of it, any form of wall; **R** picks
    the wall at a corner and moves a selected window to the other wall of its corner; the agents'
    `place_objects` does the same. No placed window in the example was a west-wall form.
  - **By the hour (content):** *dusk* (18 to 21) and *night* (21 to 6) states with their models;
    a soft warm daylight on the floor side by day, a weaker one at dusk, none at night. The
    example's interiors with windows are *Outdoor* (darkness 0.5) instead of *Bright*; candle stands
    added where a room had no light of its own; the chapel stays *Dark*. *Later (2026-12-01,
    `feature/dark-rooms`, the maintainer: "the darkness in buildings should be near realistic"):*
    all 14 interiors, the chapel too, are *Outdoor* at darkness 0.9, with candle stands by doors,
    beds and tables and wall torches where people work (the wall torch hangs on walls now:
    footprint 32 x 12 on the 32 px grid, its model moved onto the wall's face by
    `scripts/art/props/wall_torch.py`, gone with a cut wall); none is windowless, so none is *Dark*.
    *Outdoor*'s night is a moonlit blue even at 1.0 (`lighting::ambient`): a room's corners can't
    be nearly black under it (an engine question: a night colour per map). *Done (2026-12-01,
    `feature/night-colour`, approved: "a night color per map is a great idea"):* `MapLighting.night_color`
    (moonlight `#1a2147` = the old numbers when not set, not written into map files); the 14
    interiors are `#05050a` at darkness 0.9, a candle stand added before Tilda's counter (its front
    had no light at all).
  - **The Build tool's *Doors › A window*** puts the chosen window on the clicked piece's face;
    right-click takes it off; one step each. The nine old window pieces are gone from the example
    and the starter library (nothing used them; older projects keep their own definitions, so their
    maps load as before).

  **Left:** *things on a block's face go down with it* (in `Game::draw`'s `follow`: a thing whose
  model reaches below the top of the block it stands on isn't drawn while the block is cut to its
  stub, instead of being lowered; wares on a counter's top stay lowered), on the cut-away branch's
  code. Turned windows now stand on their piece, so `supports` needs no change for them.

  **Verify.** Each interior before and after, by day, evening and night, with the hero behind a
  wall that is cut down (the window goes with it); a new room built with the Build tool and
  windows put on it; a 0.36.1 project with the old window walls still loads and looks as before.

- [x] Small things the village showed — `bugfix/village-small-things`

  **Goal.** Three faults seen while playing the example (the user, 2026-11-30), each found at its
  cause, since the same props and rules are in every creator's game.

  **Design.**
  - **Windows too high on outdoor walls:** on many buildings the windows sit a bit high. Find
    whether it is the buildings' `Opening` height (a default of `BuildingShape`, or each
    building's own numbers), the window picture's place in the atlas, or the houses that are
    Meshy models. Fix the default and the example's and the library's buildings; say which
    buildings can't be changed by numbers.
  - **A brown line above the doors of the white houses:** a strip of another colour over the
    door: likely the door picture's top row, the lintel drawn from a neighbouring atlas tile
    (bleeding at the picture's edge), or the opening cut a pixel taller than the door's picture.
    Look at it enlarged, on every wall look that has a door.
  - **A right-click on Tilda's shop door sometimes reads the sign:** from the village side the
    right-click now and then activates the sign in front of the house instead of entering. The
    pointer's rule (`mouse::click_target`, `Game::reacts`, the items' and props' click boxes) picks
    the sign when its box and the door's overlap on screen: the thing whose drawn picture is under
    the pointer should win over one whose box merely reaches there, and a door (a transition) over
    scenery beside it. Find the pointer places where it goes wrong first (a scripted sweep of
    `hover` over the door's tiles printing `marked=`), then fix the rule, not the sign's place; a
    test with that door and sign.

  **Decided while building.**
  - *Windows:* the cause was each building's own numbers: 24 × 24 windows 36 px up on 64 px walls
    end at 60, 16 px above the doors' tops and under the eaves (a 0.8 roof with 6 px overhang drops
    them to 59.2), which hid the windows' tops. Now 20 px up, tops level with the doors' (the
    chapel's tall windows 26 and 30 up); the editor's defaults for a building with nothing to copy
    are one pair of constants (`build.rs` `DOOR_SIZE` 28 × 44, `WINDOW_SIZE`, `WINDOW_SILL` = 20;
    they were 26 × 40 with windows 20 × 20 at 26 or 24 × 24 at 24). No village building with
    windows is a Meshy model (the windmill, the watchtowers and the bell tower are, with no windows
    to move); the library-only townhouse, brick shop and stone tower have taller walls and were left.
  - *The brown line:* the white houses' door picture (`painted_openings` frame 0) had its top row
    opaque brown edge to edge, over see-through corners; those pixels are see-through now. The
    stone and purple doors have no such row; the atlas pads every picture with its own edge.
  - *The pointer:* the cause was the rule, not the sign's box: the pointer looked at the ground
    under the drawn door (inside the house), so a right-click walked beside the house, and the
    walk's end used what stood in front of the hero, the sign when coming from the west. Now
    `Game::pick`: what is drawn in front wins (`iso::drawn_over`, the drawing order), nothing behind
    a building's walls and roof (`building::Placed::sight`), a prop by its rendered picture
    (`prop_drawn_rect`), and a building's door drawn there is its doorway (`marked=door@X,Y`).

  **Engine.** The pointer's rule (small, `runtime/mouse.rs`); the buildings' defaults or atlas if
  the cause is there; otherwise content. Done: `mouse.rs` (`pick`, `building_under`, `under`,
  `entity_print`), `building.rs` (`Placed`: doors seen and the sight line's hit), `iso::drawn_over`,
  `build.rs`'s defaults; autoplay `hoverpx` / `rclickpx` for the sweeps.

  **Verify.** Pictures of the outdoor walls and doors before and after, enlarged; the sweep over
  Tilda's door giving the door at every place the door is drawn; the other doors with something
  in front of them (the tavern, the chapel) tried the same way.

  **Done.** The test `crates/engine/tests/play/doors.rs` (fails on 0.36.1's rule): the pointer over 99
  places of Tilda's drawn door marks the door or the sign drawn over its edge, never a tile; a
  right-click from five places walks into the shop; the tavern's, bakery's, smithy's,
  apothecary's and chapel's doors marked and walked into. Scripted sweeps before / after over
  those six doors; right-clicks from beside the sign read it with the old rule (7 of 9) and enter
  with the new (9 of 9).

- [x] Two weapons: a light weapon in the left hand — `feature/dual-wielding`

  **Goal.** The SRD's two-weapon fighting is in the rules (`TurnAct`'s off-hand attack asks
  `Game::both_light`), but nobody can get there: the left hand (`EquipSlot::Offhand`) takes only
  what is made for it, a shield or a light, and a weapon's slot is `Weapon` (the user, 2026-11-30).
  A character can hold a weapon in each hand, and the bonus attack follows from it.

  **Design.**
  - **Equipping:** a one-handed melee weapon can go into the left hand: dragged onto the slot in
    the character window, and from the item's menu as *Hold in the left hand*. Not a two-handed
    one, and not while the right hand holds a two-handed one (the rule that already empties the
    other hand). A shield and a second weapon exclude each other, as they share the slot. The
    same for companions (their window) and for characters by definition (`CharacterDef`'s
    equipment), so an enemy can fight with two daggers.
  - **The rules as the SRD has them:** the bonus-action attack only when both weapons are light
    (as today), no ability modifier on its damage unless negative, a thrown light weapon may be
    thrown instead; drawing or stowing both. The fighting style *Two-Weapon Fighting* adds the
    modifier (check whether the class data's `FeatureEffect` already says so and whether it is
    read). The left hand's weapon gives no Armor Class, and a magic weapon's bonus counts for the
    hand it is in.
  - **Seen:** the left hand's weapon is drawn on the left hand bone (`hands.rs` already puts the
    off-hand item there), sheathed with the other out of fights; the off-hand attack plays an
    attack animation of its own side if the model has one, else the usual one. The fight's action
    bar says why the bonus attack is greyed out (*Both weapons must be light*, as today).
  - **The AI:** a character holding two light weapons uses the bonus attack (`turns/ai.rs`).
  - **Content:** a pair for the example to try it with (two daggers or shortswords on a rogue-like
    companion or a bandit), and the manual's fighting chapter.

  **Engine.** Asked for by the user as a gap in the rules (2026-11-30): equipping a weapon into
  `EquipSlot::Offhand` (`runtime/equipment.rs`, `inventory_ui.rs`, `companion_ui.rs`), the
  off-hand attack's damage and style, the AI's use of it. No format change: the slot exists.

  **Verify.** Autoplay: two daggers equipped (`slotdrag`), `status`'s `held=` showing both hands,
  a fight with `turn attack` then the bonus attack, the roll log's damage without the modifier
  and with the fighting style; a longsword refused for the left hand with its reason; a
  two-handed weapon emptying the left hand; a shield replacing the second weapon; a 0.36.1 save
  with a shield loading as before; pictures of the figure with both weapons.

- [x] The cut-away: only the walls that really hide the hero — `bugfix/wall-cut-away`

  **Goal.** Too many walls are lowered when the hero stands behind one (the user, 2026-11-30).
  Today `render::iso::hides` cuts every block that is not wholly north or west of the hero and
  within six tiles on the screen: half a room's walls drop when one stretch covers the figure.
  Only what is in front of the hero, as the camera sees it, goes down.

  **Design.**
  - **Measure by what is drawn:** a block is cut when its drawn box (the prism over its
    footprint, `iso::prism_cover`, which the see-through props already use) covers the hero's
    figure, with a margin of about a tile around the figure so the hero and the tile they walk
    to next stay in view. No fixed radius.
  - **A run, not teeth:** a wall is a row of blocks: a cut that takes single blocks out of a row
    looks broken, so neighbours of a cut block in the same straight run go down with it for a
    tile or two, the cut ending in a step. Try both (the bare rule, and with the run) in pictures
    and keep the one that reads better; say which.
  - **Steady:** no flicker while walking along a wall: a block that was cut stays cut until the
    hero is clearly out from behind it (a little hysteresis, or the margin larger for going back
    up).
  - **What stands on a wall** (0.36.1's rule: windows, shelves, torches) follows its own block as
    it does now, and so do the windows of *Windows as something put on a wall*.
  - **Also where it matters besides the hero:** in a fight the one whose turn it is; a click
    target behind a wall stays reachable as today.

  **Engine.** `render/iso.rs` (`hides`), `Game::block_cut`; small. The status's `walls=` keeps
  counting drawn / cut blocks, which is the measure.

  **Verify.** The example's interiors (the house, the tavern, the bakery, Tilda's shop) with the
  hero at the same places before and after: pictures side by side and `walls=` counts, fewer cut
  each time and the hero never covered; a walk along a south wall filmed in steps without
  flicker; a fight behind a wall; the test `on_top.rs` still passing.

- [x] The hero's rules and a save while loading — `feature/hero-rules`

  **Done.** Four engine changes the maintainer approved (2026-12-01). *A save during the fade
  after loading is delayed*: F5, the menu's saves, *Save and exit* and `Game::save_game` asked for
  before the loaded (or new) game's map is entered wait for it (`Game.save_waiting`) and are
  written as it is entered, instead of writing `current_map: ""` (test `play/save_while_loading.rs`).
  *A slot for `equip()` and the Equip action*: `equip(target, item, slot)` and the action's
  *Slot* (`Option<EquipSlot>`, `#[serde(default)]`) put a light melee weapon into the left hand
  (`hands::slot_refusal` says why not in the log); the event sheet's sentence names the hand
  (tests `equip_slot.rs`, `equip_takes_a_slot`, `a_slot_asked_for_says_why_it_refuses`). *The
  hero from the player character with the creator off*: its class (subclass, picks; `cantrips` /
  `spells` learned), level and stat block's scores, proficiencies and damage resistances, as
  `recruit` does for a party member; hit points, armor class and speed stay derived (test
  `hero_from_definition.rs`); the hero's tab, its *Rules* card and the *Hero & party* page say
  which holds. *The smoke run's loading limit*: 600 ms kept (lavapipe debug 283 to 343 ms after
  loading on demand), the factor 6 unchanged.

  **Decided while building.** The class's starting equipment isn't given without the creator: the
  player character's own equipment is. A slot the item doesn't go in puts nothing on (the old
  behaviour for an item without a slot), logged as `[events] Equip: …`.

  **Then: all of the hero's stats** — `feature/hero-all-stats` (the maintainer, 2026-12-01: "let
  the game editor decide and set all the stats for a character, then treat it as a normal SRD
  character"; the editor decides race, stat block and equipment). *Done.* Besides class, level,
  scores and proficiencies: the race of the form (else of its look's body) with its traits, speed,
  darkvision, languages and resistances; of the stat block the hit points as the starting maximum
  (`WorldState.hero_own` = `HeroOwn`, serde default: the offset to what the rules give, so levels
  add to it and saves keep it), the speed, darkvision and senses, the languages it names,
  resistances, immunities, vulnerabilities and condition immunities. Ignored for the hero and said
  so on its tab and *Rules* card: the stat block's AC (gear and class), attacks, multiattack, CR /
  XP, actions, legendary actions, spellcasting, size and other speeds. The project check warns
  when, with the creator off, the player character has no Class or no Stat block (tests
  `hero_from_definition.rs`, `a_plain_hero_without_the_creator_is_said`, the chardoc test).

## 0.37.0 — A new look

The pixel look goes (the user's decision of 2026-12-01): games made with R(ust)PG2D look like the
classic isometric role-playing games of around 2000, with a painted, realistic world and small
realistic figures, smooth at any zoom, instead of pixel art. Everything changes with it: the
world (ground, buildings, props, nature, interiors, effects, light), the characters and the
interface (fonts, windows, icons). It comes before the rest of what was planned as 0.37.0 (*A
world to explore*, now 0.38.0), so corpses, the world map and round ground are built in the new
look from the start; the parchment maps, already being built, open the release. The look is the
genre's, the art is R(ust)PG2D's own: nothing is copied from an existing game.

**The grid stays and hides (the user, 2026-12-01).** Tiles are not given up: the square grid
carries the rules (the SRD's 5-foot squares in a fight, collision, paths, the fog of war, zones)
and stays for them. What goes is the rule that a tile is 32 pixels: a tile becomes a unit of the
world, and the picture has as many pixels per tile as the look needs. Nothing looks like a grid
any more (the ground painted freely, walls and buildings at any angle and round, the squares
shown only in a fight, where the player needs them).

Agreed (the user, 2026-12-01): the whole look, interface included; where the characters come from
is decided after the look study, from pictures; the study may spend up to 600 Meshy credits
(balance 2,568 before it).

**After the study (the user, 2026-12-01): a step back.** The study (272 credits; its sheets and
notes are summarised in *The look study* below) showed the smooth world and Meshy figures that fit
the genre, and a price of 20,000 to 24,000 credits for the whole library, 16,000 of it for
creatures, people and the items they hold and wear. So the release does the world and leaves the
rest as placeholders:
- **Now, in the new look:** nature, ground, buildings and interiors, drawn by the smooth
  renderer (the study's variant A: plain smooth 3D with a key light, with C's stronger ground
  shadows and a light colour grade; no painterly filter, no outline).
- **Kept as they are and declared placeholders in the documentation:** the voxel characters,
  creatures and people, held and worn items, props, icons and effects. They are replaced in a
  later release, when their source and its cost are settled; a creator can replace any of them
  in their own project today.
- **The voxel figures get finer:** the plan of *Finer figures and better shading* is taken up
  again (more voxels per figure, better shading), so the placeholders sit better in the smooth
  world.
- Freely licensed figure packs were looked at and set aside: the realistic ones don't exist, and
  the stylised ones are a different look or (Quaternius' licence of 2026-08-28) may not be passed
  on inside a library of assets.

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [x] Maps and the bestiary drawn on parchment — `feature/parchment-maps`, `feature/parchment-journal`

  **Goal.** The map screen, the minimap and the bestiary look like something from the game's
  world: drawn in ink on parchment. Today the map's ground is drawn from straight above while
  buildings and props are drawn isometric on it, which looks wrong, and the bestiary is a plain
  window.

  **Design.**
  - **A drawn map:** a map's picture is made from what the map holds, not from the game's
    drawing: the parchment as the ground, the terrain as muted washes by material (water, grass,
    road, stone, sand: a colour per material, the creator's to change), inked outlines where
    water, roads and walls end, small drawn symbols for buildings, trees, rocks and doors (by a
    prop's kind and size; a prop may name its symbol or none), names of places in a script font.
    Seen from straight above, north up: a drawn map needs no second view of the models, which
    settles the question of the isometric map picture planned first.
  - **Fog of war** is blank parchment with a soft inked edge; quest markers and the player's mark
    are ink symbols; zoom and drag on the map screen (M) stay, the picture made over several
    frames when a map is entered (0.36.2) too.
  - **The minimap** is the same drawing, small, in a parchment frame (the user, 2026-12-01), and
    **hides on a key:** the minimap plugin (`plugins/minimap`) gets a key that hides and shows it
    (default N, a plugin parameter), remembered in the save. If a plugin can't bind a key today,
    the engine addition is a generic one: a plugin's own key bindings (name, default key, script
    function), listed in Options › Controls.
  - **The bestiary:** a parchment page per creature: the creature as a tinted sketch (its pose
    drawn in ink tones with a wash of its colours), its name and text in the script font, its
    numbers as a ruled table; the journal's other pages take the same paper.
  - **From the skin:** the parchment, the ink and wash colours, the symbols and the script font
    are parts of the UI skin (`runtime/skin.rs`, a project's fonts), so a project swaps them (a
    star chart, a blueprint); the starter library ships one fantasy set. A project without them
    keeps today's look.

  **Decided (the user, 2026-12-01, after the look study of three variants).** *Variant B, ink
  only*: the map is drawn in ink on parchment without colour washes, terrain told by line work
  (water as fine wave lines inside an inked shore, roads as double lines, paving and squares as
  stipple, fields as ruled lines, forest as tree symbols, walls and fences as lines, buildings as
  outlined footprints with roof hatching), labels in an italic script, a title cartouche with the
  map's name, a compass rose, a key only if it doesn't crowd; one dark sepia ink and a red ink for
  the player's mark, the quests' marks and their labels. The minimap gets the same look and zooms
  to fit small maps (an interior fills the minimap instead of sitting small in its middle). Fog of
  war is blank parchment with a soft edge. The bestiary will be variant B too. Also decided that
  day: the parchment map replaces the game's picture of the map for every project, without a
  setting to keep the old look (the release's compatibility rule above); the props' map symbol
  and the materials' map kind with their *Auto* guesses as proposed; fonts under an open licence
  only (IM FELL English, SIL OFL); the minimap's key is a keyboard key only (controllers leave in
  0.38.0).

  **Engine.** `runtime/worldmap.rs` (`map_picture_step`, `draw_minimap`) drawing the map from its
  data with symbols; `runtime/journal.rs` (the bestiary's page, a sketch shader or a tinted
  pose); skin parts and a font role; a symbol field on props; plugin key bindings if missing;
  `status` `minimap=shown|hidden`.

  **Example.** The example and the starter library get the parchment set and the minimap plugin
  updated; the manual's pictures of the map screen and the journal retaken.

  **Verify.** Pictures of the map screen and the minimap on the village, the forest, the mine and
  a house, and of bestiary pages, before and after; the player's mark on the right spot at four
  corners of a map; autoplay `press n` twice with `status`; fog and markers still right.

  **Done (part 1, 2026-12-01: the map screen and the minimap).** `runtime/parchment.rs` over
  `mapdraw.rs` draws every map in ink on parchment (variant B) from its data: the ground by
  `MaterialDef::map_kind` through an ink shader (soft masks per band from the ground cells, so
  shores and roads curve; water-lining from a depth field that runs on under bridges), the props
  by `PropDef::map_symbol` (both with *Auto* guesses, set on the library's and the example's
  definitions), names placed greedily with leader lines (a dropped one shows under the pointer),
  red pin and flags, cartouche, compass, fog as paper with a smoky edge. The skin's `map` (paper,
  inks, symbols) and the font role `map` (IM FELL English Italic built in, its OFL in the
  runner's licence file) are the shared parts the journal's pages can use next; the starter's
  *Wood* and *Stone* skins carry a parchment and a drawn symbol sheet. The minimap fits small maps;
  N hides and shows it (the engine's *Minimap* action rather than a plugin key: plugins can't
  bind keys, and a plugin key binding system was more than this needed), kept in the save,
  `status` `minimap=`. Not built: a key (legend) on the map screen. **Remains (part 2):** the
  bestiary and the journal's pages on parchment (the creature as a tinted sketch, the script
  font, numbers as a ruled table), with their pictures before and after.

  **Done (part 2, 2026-12-01: the journal and the bestiary).** The journal (`runtime/journal.rs`,
  the roll log in `runtime/rolls.rs`) is drawn on the skin's paper in its inks and the map
  lettering: title and pages' names as lettering, the open one red and underlined; the bestiary in
  variant B as the user chose it (no colour): the list with counts, the name, the description, a
  framed **ink sketch** beside a ruled table (armour class, hit points, speed, challenge, size,
  defeated), the abilities in a ruled row, attacks, traits and drops; Quests, Dialogs, People
  (portraits framed, tinted toward the paper) and Rolls on the same paper, their keys, mouse and
  scrolling unchanged. The sketch (`render/sketch.rs`) is made from the creature's 3D model, not
  from its small picture: `Models::still` renders the idle pose whole at twice the page's size
  (colours, normals, depth), an animal from its side (head left, wings and tail in view), an upright
  figure three quarters from the front; a CPU filter outlines it (smoothed silhouette, wider away
  from the light), lines depth steps and colour areas, hatches the shadows; made once per creature
  and kept. Fitted by its drawn bounds (at most five times the game's size), so every creature is
  whole in its frame (*The bestiary's pictures inside their frames*, 0.38.0, done here). The
  window grew to 840 x 540; `status` `journal=`. Weak spots: the figure kit's humans are smooth,
  featureless shapes in ink (their faces are texture detail the filter barely lines); tiny
  creatures (a snake, a sprite) stay small in the frame by the size limit; a texture with strong
  stripes (the cow) gets stripes of colour lines.

- [x] The look study — `study/new-look` (a scratch branch, never merged)

  **Done (2026-12-01).** Four scenes (the village by the shop, the shop's interior, a forest
  fight, the village at night) as today's look against three variants drawn by a prototype of
  smooth rendering; the hero, a villager, a guard, a troll and a giant rat as Meshy figures and
  as an openly licensed pack beside the voxel kit; mock-ups of the HUD, a dialog, the inventory
  and the character sheet. 272 Meshy credits (balance 2,296 after it).

  **Decided from it (the user, 2026-12-01).**
  - **Rendering:** variant A (plain smooth 3D: linear filtering, full-colour textures, a key
    light) with variant C's stronger ground shadows and a light colour grade; no painterly filter
    (it smears detail and the interface), no outline (invisible at this size).
  - **The world now, the rest as placeholders** (the release's intro).
  - **Resolution (the user agreed, 2026-12-01):** the view scales with the window (a tile 96 x 48
    pixels at 720p, 144 x 72 at 1080p) up to the art's own detail (about 1440p); above that it
    shows more of the world, up to a limit (about one and a half times the normal view), and
    only then scales again; ultrawide screens get more world at the sides; a *view size* option
    for the player (closer, normal, wider) and a separate interface scale.

  **Found by it.**
  - What the art needs at that scale: 4 texels per world pixel for the ground (128 a tile edge),
    512-pixel textures for props, 1024 for figures, poses rendered at the view's scale instead of
    a fixed one; texture repetition of the ground is the most visible flaw (anti-tiling), walls
    show seams between atlas cells (padding), plain plaster walls read as boxes (painted wall
    and roof pictures, ambient shade).
  - Costs in a debug build: memory about double (the example 825 MB to 1,600 MB), the example's
    frame time unchanged, the stress project's 3.3 to 4.1 ms a frame becoming 5.3 to 6.6; the
    example on disk 85 MB to 317 MB.
  - The only full-quality originals of the earlier Meshy art (49 props, 88 nature pictures, 42
    ground materials, about 440 MB) lay in the git-ignored `scripts/art/meshy/work/` of the
    maintainer's checkout alone; a copy is in `~/Documents/Meshy/work` since 2026-12-01. The buildings' wall, roof and
    opening pictures have no originals and are painted anew.
  - Meshy's prices: a model 30 credits, a picture 6, a rig 5, a clip 3.

- [x] The smooth renderer — `feature/smooth-render`

  **Goal.** The engine draws the world as the study's variant A with stronger shadows and a light
  grade: no pixel grid, at any zoom.

  **Design.**
  - **Models and poses:** drawn at the view's scale (not a fixed one), supersampled, with
    premultiplied alpha, linear filtering and mipmaps; textures in full colour (the reduction to
    32 colours goes for new art; `compact` keeps sizes sane); atlas cells padded (no seams on
    walls); the pose atlas' budget raised and measured (it thrashed in the prototype).
  - **Light:** a key light with sky and ground ambient in the model shader, ambient shade where
    things meet the ground, soft ground shadows at variant C's strength, a colour grade and a
    slight vignette as a last pass; the light map, weather, lit windows and effects at the
    picture's resolution.
  - **Ground:** the materials' textures at 4 texels a world pixel, wide soft edges where
    materials meet, and anti-tiling (the repetition of a texture broken up by rotation, offset
    or a second layer).
  - **The placeholders in it:** the voxel figures, creatures, held and worn items, props, icons
    and effects are drawn by the same renderer, smoothly scaled, as what they are; nothing is
    filtered to hide that they are voxel or pixel art.
  - **World units:** a tile is a unit of the world, no longer 32 pixels: positions, hitboxes,
    building measures, light radii and the script API count in world units (a tile = 1, or
    feet: decided when the item starts), `project::TILE_SIZE` goes, and the picture's pixels per
    tile is the renderer's affair. The grid keeps the rules (combat's squares, collision, paths,
    fog, zones) and is drawn only in a fight.
  - **The view's size:** as decided (*The look study*, Resolution): scaling with the window up
    to the art's detail, then more world within a limit, the *view size* option; the interface
    scale is the interface item's.
  - Compatibility is not kept (*Compatibility until 1.0.0*): maps and definitions are converted
    once by a script in the repository, older projects are not opened.

  **Decided while building (2026-12-02).**
  - **World units: the world pixel stays the unit, 32 to a tile.** Positions, hitboxes, building
    measures, light offsets and the script API keep counting in world pixels (`project::TILE_SIZE`
    stays as *world pixels per tile*); what goes is that a world pixel is a screen pixel: the view's
    scale follows the window and nothing is drawn on a pixel grid. Converting every stored number
    to tiles or feet would change every map, definition and save, and 0.35's files in
    `crates/engine/tests/fixtures/` (which the tests must keep loading, and which are changed only
    with the user's word) would then load with wrong sizes: that conversion, with its script,
    needs the user's decision on the fixtures and is left as a proposal.
  - The view's rule as decided, with the numbers: `iso::normal_scale` (480 projected world pixels
    high, the art's detail at 1440, at most 1.5 times more world, measured by the width below 16:9);
    the view size option *Closer* (1.25) / *Normal* / *Wider* (0.8) replaces the zoom and the
    project's pixel scale. The interface scale is the interface item's (not built here).
  - Pose density in steps of √2 (2 to 11.3), at or a ninth under the view's: 2 at 720p, 4 from
    1080p on; the atlas's default 128 MB (8 pages of 2048).
  - The ground: a material's density is its own field (`MaterialDef::texels`, 1 for today's
    128 px textures, 4 for the new art), not one number for all; *Crisp* edges and `edge_pixel`
    went (read as *Soft*). Wide soft edges by cubic B-spline weights over 4 x 4 cells (continuous,
    about half a tile wide), anti-tiling by a shifted, mirrored copy blended by noise and a slow
    brightness variation, the water rim of `study/new-art-2` for every soft material with a rim.
  - Shadows: still models' 0.8 blurred, pictures' 0.65 in four soft copies, figures' blobs 0.55,
    contact patches 0.45; the grade: a gentle S-curve, warm lights, cool shadows, 6 % more colour,
    a 20 % vignette; the editor's map view is not graded.
  - The 32-colour reduction of model textures went for every model (load and import); colour
    features keep working on textures of few colours (the kit's).

  **Engine.** `render/model.rs`, `render/ground.rs`, `render/lighting.rs`, `model.rs`, `gfx`'s
  filtering and a post pass, `project::TILE_SIZE` and what counts in pixels, the camera. The
  study's prototype (`study/new-look`, `render/smooth.rs`, switched by environment variables) is
  read for what worked, not merged.

  **Verify.** The study's four scenes drawn by the engine match variant A with the stronger
  shadows; the perf baseline retaken on the example and the stress project (memory and the pose
  atlas within budgets that are written down); every kept picture retaken after looking; the
  web game and the software renderer run it.

  **Done (2026-12-02).** The world is drawn as variant A with C's shadows and a grade, no pixel
  grid at any size, no switch back: poses at the view's density (`render::model::pose_px`, steps of
  √2), supersampled 2 x 2, premultiplied, without the outline, under a key light with a sky and
  ground ambient and an ambient shade near the ground; model textures in full colour with mipmaps;
  sprites linear with their clear pixels bled, sheets up to 8x; the ground at each material's
  density with mipmaps, anti-tiling, wide soft edges and the water rim; buildings' atlas cells
  padded; stronger, softer ground shadows; a colour grade and a vignette (`render/grade.rs`); the
  view follows the window as decided, with the view size option. Checked: unit tests (the view's
  rule, the pose densities, settings, the atlas), the kept pictures retaken after looking
  (`house.png`, `map_house.png`, `screen_item.png`, `screen_map.png`), the game at 1280 x 720,
  1920 x 1011 and 3760 x 1011 on the GPU and at 2560 x 1440 and 3840 x 2160 on lavapipe in a
  container (the village by day, at dusk and at night, the shop, the forest, a fight, the map
  screen and the journal: parchment unchanged pixel for pixel, the title, the pause menu), the
  three view sizes and the option in the menu, the editor's map tabs, a prop's and a character's
  tab and the Play tab; numbers in the architecture's *Measured baselines*.
  **Weak spots:** world units stay world pixels (see *Decided while building*: the conversion
  needs the user's word on the fixtures); the HUD and windows don't scale with the window (tiny at
  4K: the interface item's scale); real windows taller than 1011 pixels couldn't be made on the
  1080-high desktop here, so 1440p and 2160p were seen on the software renderer only; the editor's
  map view isn't graded; today's 128 px ground textures, pixel-art sprites and icons look soft
  magnified (placeholders until the art comes); plain plaster walls still read as boxes (the
  art's painted walls); loading takes 80 to 150 ms more (bleeding and mipmaps on the CPU); colour
  features need textures of few colours now that nothing reduces them; the light map stays at half
  the screen's resolution (it is soft); the web game was run only to its title screen (headless
  Brave, SwiftShader: drawn smooth and graded).

- [x] egui 0.38 — `feature/egui-0.38`

  **Goal.** The editor moves to eframe / egui 0.38, egui_dock 0.23 and egui_kittest 0.38 (wgpu and
  glow move with them: the engine draws on egui-wgpu's device). Compatibility with older files is
  not kept (*Compatibility until 1.0.0*).

  **Decided while building.** egui-wgpu 0.38 still uses wgpu 30, winit 0.30 and glow 0.17, so
  `crates/gfx`, the engine and the game did not change. egui 0.38's default row spacing is 4
  pixels (was 3): lists and forms are a little taller; kept as egui has it. The manual's inline
  code uses egui's own code look (`RichText::code`: rounded and padded) now that
  `Visuals::code_bg_color` is gone.

  **Done (2026-12-03).** The editor's port: `ColorImage`'s pixels and size through its methods,
  textures' `resolution`, the manual's inline code; one UI test scrolls to a button the taller
  rows moved below its list. The eleven kept main screens were looked at and taken anew (rows
  taller, nothing else); the map canvas stayed pixel for pixel, the engine's house passed as kept.
  The new set passes on the NVIDIA card and on lavapipe (an Arch container).

  **Order.** After the smooth renderer (the maintainer's word of 2026-12-02): both rework the same
  drawing code, so they are not done at once.

  **Touch points.** The workspace's versions, `crates/gfx` (the wgpu version), the studio's kept
  screens (`crates/studio/tests/golden/screen_*.png`: looked at one by one before they are kept
  anew), Dependabot's egui group.

  **Verify.** The gate, the smoke run, the kept screens on the card and on lavapipe, the editor in
  the window by a script, the web and Windows clippy.

- [x] The world's art: nature, ground, buildings, interiors — `feature/new-art-world`

  **Goal.** The ground materials, the buildings, the interiors' walls and floors and the nature
  of the starter library and the example in the new look.

  **Budget (the user, 2026-12-01).** Up to 1,350 Meshy credits for these four parts (the study's
  estimates: ground about 400, buildings about 270, interiors about 180, nature 0 to 500), of a
  balance of 2,296; within it nothing needs asking or reporting beforehand. The spend is written
  down per part all the same, and the work stops at the limit.

  **Design.** By part, each with its pictures for the user:
  - **First:** the Meshy originals imported in full quality where they exist (88 nature
    pictures, 42 ground materials: no credits). They are backed up in the maintainer's
    `~/Documents/Meshy/work` (2026-12-01, with the look study's models beside them); new
    generations are copied there too.
  - **Ground and water:** painted textures at the new density that repeat without showing it,
    for every material of the library; water with its flow.
  - **Buildings:** painted wall, roof and opening pictures (doors, windows) for the buildings
    from measurements, at the new resolution; chimneys; the lit windows' pictures.
  - **Interiors:** wall blocks, floors, windows put on walls, doors.
  - **Nature:** trees, bushes, rocks, plants, as models or pictures as each reads best.
  - What a part can't have in the new look yet is listed, not hidden.

  **Verify.** Per part: contact sheets, the village, forest, mine and interiors before and
  after, by day and at night; the starter library and the example identical; the library's size.

  **Done (2026-12-02).** The art painted in three passes (`~/Documents/Meshy/new-look/finished`,
  `finished-pass2`, `finished-pass3`; later passes win; 816 + 96 + 42 = **954 credits** of the
  1,350, balance 1,297; nothing spent by the import) is in the starter library and the example,
  put in with the editor's agent server in repository mode, no engine change. *Ground and water:*
  every material at `texels: 4` (1024 x 1024; the liquids four frames of 512 x 512, the canal and
  the dungeon's water animated now), water's rim wet earth (86, 72, 50), new `leaf_litter` (9,788
  forest cells by the study's rule) and `forge_flagstones` (the smithy, *Straight*), the pond's
  `jetty_wooden` (flat) over `plank_deck`. *Buildings:* a sheet per wall, roof, base, chimney,
  door and window picture (`sprites/buildings/`, scale 8), a stone base course (9 px) on every
  building that had none but the brick ones, their editor pictures rendered anew. *Interiors:*
  one variant per wall block (`sprites/interiors/`), doors, rugs and runners, the four windows put
  on walls as their painted pictures on a thin board (twelve models made by a script). *Nature:*
  the 39 painted props and the lily pads, and the 33 other pictures of the earlier Meshy batch
  (veins, rubble, barrels, signs, graves…) from their full-quality originals at 8x. The old
  `painted_walls`, `painted_openings`, `painted_large` and `biomes` are gone. The pictures are
  256-colour PNGs (libimagequant, dithered) where they keep 38 dB: the library grew from 122 to 174
  MB instead of 238, the example from 87 to 123 MB. Sheets before and after (village, pond, river,
  square, forest, mine, the depths and all fourteen interiors, day and night, 720p and 1080p) were
  looked at; the manual's screenshots are redone by a later item.
  **Weak spots:** the `_b` anti-tiling variants and the water's ripple maps are not used (no
  material field takes a second texture or a detail map); the three variants of each wall block
  are one per prop (a prop has one picture); the stained-glass window's glass is dark and barely
  lights at night (`building::lit_picture` finds 1 % of it coloured enough), so the chapel's
  windows lost their colour; the new oaks are slimmer and the forest reads thinner; the forest's
  plank bridge is close in tone to the new dark path; open water is dark and calm, nearly black in
  the mine's depths; the water rim's shallows tint teal; plank floors are busier than before; the
  cost (debug build, 1280 x 720, `RUSTPG2D_PERF=1`): making the game 235 ms before, 1,075 ms after
  (sheets 121 to 271 ms, materials 3 to 44 ms, buildings 25 to 675 ms), memory at the start 891 to
  1,640 MB (sheets 134 to 259 MB, materials 2 to 113 MB, other CPU-side pictures 86 to 426 MB), the
  steady frame unchanged (16.7 ms with vsync, about 1 ms of drawing), but **the first sight of the
  village's buildings stutters**: their poses take 1.2 to 1.5 s to render once (a frame of 1,663 ms
  on entering, one of 1,160 ms soon after; 94 ms before), each building's atlas of 8x pictures being
  large (an engine proposal, not made: build buildings' atlases at the poses' density, at most 4
  pixels a world pixel, or their mipmaps beside the frame). For that stall the smoke run's *map
  change with its autosave* (a step east 1.5 s after loading a save in the village) fails: the step
  falls into the long frame (with 5 s it passes; master passes with 1.5 s). **Not in the new look
  yet** (placeholders, as decided): the voxel figures and creatures, held and worn items, the 3D
  props (furniture, lamps, stalls, crates…), pixel-art props without new art (other doors, prison
  bars, torches, crops, the campfire…), icons and effects.

- [x] The voxel figures, finer — `feature/finer-figures`

  **Goal.** The placeholder figures sit better in the smooth world: faces, hands and gear that
  read, and shading that gives them form.

  **Decided (the user, 2026-12-01).** The plan of before the new look, taken up again: finer
  figures and better shading on the voxel figure kit, at the same size on screen; not another
  style.

  **Design.**
  - **A short look study first:** the hero, a villager and a monster in the smooth village as
    the kit is, at a finer grain (more voxels per figure), with better shading (the renderer's
    key light and ambient shade on the voxels, the texture's ramps used for form), and both: the
    user picks.
  - **Then the kit:** the picked look applied by the kit's scripts (`scripts/art/kit`): pieces,
    races, the cast, gear and creatures rebuilt, colour features and worn equipment kept; the
    thumbnails, the creator's preview and the bestiary's sketches follow.
  - **Costs watched:** vertices, the poses' size in the atlas, the kit's build time.
  - No Meshy credits.

  **Engine.** None beyond the smooth renderer's lighting; the kit is scripts and content.

  **Verify.** The study's pictures; contact sheets of every kit figure (`model_sheet`); the
  stress project's numbers.

  **A death clip for the kit's figures** (the maintainer's word of 2026-12-02): when the kit is
  rebuilt for the finer figures its script gives every figure a `die` clip (a fall to the ground),
  so the voxel people fall as the demo figures do (`runtime/bodies.rs`) instead of vanishing. Until
  then a figure without the clip is gone at once.

  **Decided (the user, 2026-12-03).** Variant D of the look study: the finer grain (B: two voxels to
  each of the first kit's, round shapes, faces, hands, hems) with the occlusion baked in (C); one
  engine change approved for it: glTF vertex colours (`COLOR_0`) read and multiplied in.

  **Done (2026-12-03).** The engine draws vertex colours (every draw path: figures and pieces, held,
  carried and lying items, icons; a test builds a painted model and loads, compacts and fits it).
  The kit's scripts build look D: `figure.py` at `R` = 4 (names of head pieces keep the first grain's
  head size, `R0`), `smooth.py` smooths at the first grain's scale and back, takes out spikes and
  bakes the occlusion into `COLOR_0`, `build.py` smooths in four Blender processes with a cache by
  hash, `creatures.py` sculpts at `GRAIN` 2, `clips.py` makes `Die_<build>_<m|f>` (and `_front`).
  Everything rebuilt into the starter library and the example. Costs: a hero with clothes and hair
  7,826 -> 20,015 vertices, a goblin 5,246 -> 14,489, the wolf 2,789 -> 8,498; the kit's files in
  the library 44 -> 86 MB, in the example 34 -> 65 MB; a full build 23 minutes (four Blender
  processes); the example's models load in 45 ms instead of 32, the game takes 108 MB more at
  start, its frames are as fast as before.

  **Decided while building.**
  - The gear and the wares stay voxels at the first grain (they are small in the hands and on
    counters; smoothing them costs build time and size for nothing seen).
  - The shade is ambient occlusion per vertex in the rest pose, against the pieces a piece is worn
    with, multiplied under the flat colours: colour features still swap exact texture colours.
  - The brows are hair-coloured, so the bodies have a *hair* feature of their own.
  - Creatures are remeshed at their sculpts' grain (`coarse` 2): the same shapes after decimating,
    in a quarter of the Blender time; some (spiders, crabs, deer, goat, shark...) come out of the
    gentle smoothing, whose thin legs survive.
  - The goblin's ears are thick enough everywhere that the smoothing keeps them.
  - A figure with a tail falls onto its face (`_front`): the tail has no bones, and under a back it
    stuck into the ground.
  - Quadruped creatures take their template's `Die`; the other templates have none, and those
    creatures still vanish when defeated.
  - `apply.py` leaves a character on a demo figure (the giant rats keep `demo_rat`); the example's
    unused `giant_rat` model and `rat.glb` went with `--used-creatures`.

- [x] Four demo figures in the example — `feature/demo-figures`

  **Decided (the user, 2026-12-01).** The look study's Meshy figures are used in the example to
  show what the engine can draw: the giant rat, the troll, the guard and the villager. The hero
  stays the voxel figure (worn equipment and the creator's choices don't show on a Meshy body).
  The missing animation clips were bought the same day while the study's rigs were alive (up to
  100 credits; the files in `~/Documents/Meshy/look-study-2026-12-01/demo-clips`).

  **Goal.** Four realistic, animated figures in the example beside the voxel placeholders.

  **Design.** After the smooth renderer: the four models imported in full quality (clips reduced
  to their animation: Meshy's clip files each carry the whole mesh), their clips mapped to the
  game's animations, held items in their hands (the guard's spear), sizes and hitboxes checked.
  The giant rat replaces the model of every giant rat (forest fights), the troll becomes one
  creature of the example (a place for it: the mine or the wilds), the guard and one villager
  replace their voxel figures. The rat has no Meshy rig (it uses a rig template): what its
  animations lack is made on the template. They go to the starter library as demo assets; the
  documentation names them as the look the placeholders will be replaced by.

  **Engine.** None expected beyond the smooth renderer; if outfit pieces bound to a model id
  draw on a replaced body (seen in the study), the pieces are taken off these characters. The
  death clips play since `feature/death-animation` (2026-12-02): map `die` (the guess on import
  takes `dying_backwards` / `Dead`) and a defeated figure falls in it, a downed or knocked-out one
  lies in its last frame (`runtime/bodies.rs`); tried with the guard and the troll on a scratch
  copy, under today's renderer.

  **Verify.** Contact sheets of the four in every facing and animation; the village, a forest
  fight with rats and the troll's place in pictures; a fight won and lost against each (hurt and
  death clips play).

  **Done (2026-12-02).** No credits spent, no engine change. `scripts/art/meshy_figures.py` makes
  each person two files from Meshy's: the figure (texture 1024 px JPEG, no tangents, byte weights:
  about 1.0 to 1.3 MB) and its clips alone with the keys they need (about 180 KB for six or seven
  clips; Meshy's were 3.7 to 4.5 MB each). Models `demo_guard` (walk, idle, a slash as `attack` /
  `attack_1h`, `attack_thrust`, `idle_spear`, hurt, die), `demo_villager` (walk, idle, the jab as
  `attack` / `attack_unarmed`, hurt, die, sit; Meshy's sleep clip lies beside a bed, so it is not
  mapped and she is laid down as the kit's figures are), `demo_troll` (walk, idle, the smash as
  `attack` / `attack_unarmed` with its blow at 0.33, hurt, `roar`, die) and `demo_rat` (the Meshy
  rat at 1024 px on `rig_quadruped`, its 18 joints moved onto the rat's legs, head and tail). The
  rat's die is made on the template: `rig_quadruped` has a **Die** clip now (legs give, it rolls
  onto its side; `scripts/art/rigs/templates.py`, the other four clips unchanged key for key; the file 103 to 135 KB),
  mapped by the template and by `demo_rat` (the library's other animals don't map it yet).
  Heights: guard 41.5, villager 38.5, troll 54 (x 1.5 by the troll race: 81 px, about twice a
  person; set on `demo_troll`, not the race, so no other troll changes; first 41, which read barely
  taller than the hero in the mine), rat 24 at
  the giant rats' size 75 (the kit rat looked longer; 24 gives a body about a tile long); the
  hitboxes stay the definitions' (20 x 12, the troll 22 x 12 x 1.5, the rat 24 x 16 x 0.75), which
  fit. **In the example:** the Town Guard (village, uid 121) and Grumbold, the cave troll of the
  mine (uid 20), wear the demo figures as their placed look (their definitions stay the kit's, so
  the library's guard, villager and cave troll are unchanged); the village woman is a character of
  her own, **Mother Sorrel** (forest, uid 65, tile 55,13; definition `herb_woman`, *Herb Woman*,
  in the library too, with no triggers); both giant rat
  definitions use `demo_rat` (the library's too; the badger, weasel and wererat keep the kit rat).
  **The troll's place: the mine**, because Grumbold is already its creature there (a boss with his
  health bar and music), while the wilds' bridge troll is not placed anywhere. Outfit pieces fit
  model ids, so nothing of the kit draws on the new bodies; the guard's uniform and helmet don't
  show (painted on), his spear is in his hands. **Seen in play** (scratch copies, autoplay): the
  guard with his spear on the road and as a companion in a forest fight, the villager figure on a
  night round and asleep in a bed at the tavern (on Dagny, before Mother Sorrel), rats in
  the forest, Grumbold in the mine; won against each (the hurt clip on damage, then the fall:
  the guard and the villager backwards, the troll onto his face, the rat onto its side, then the
  body fades) and lost against each (the guard's thrust, the villager's jab, the troll's smash and
  the rat's bite fell the hero). **The villager is Mother Sorrel**: first Ida wore it, then Dagny
  (the user's word of 2026-12-02: Ida went back to her kit figure, she sweeps and a sweep clip for
  the kit comes on another branch); a night-watch guard who looked like a peasant woman was wrong,
  so Dagny went back to her kit figure too (2026-12-03) and the village woman became a new
  character: an old herb woman who lives alone in Whisperwood, standing among the toadstools beside
  the mine path (west of it, out of the goblins' and rats' sight: her first spot by the bridge path
  started a goblin fight when talked to). Her dialog is on the placed character (story logic stays
  off the definition): two lines, then a choice; *Take it, with thanks* gives one Herbal Remedy and
  sets the flag `sorrel_remedy`, after which she only says her rule; *I have no need* leaves the
  offer open. The guard's `attack_thrust` / `idle_spear` she borrowed for Dagny's spear are no
  longer mapped on `demo_villager`. **Weak spots:** the guard holds his spear level at the hip as the
  kit's people do; the dark rat and troll are hard to see in the dark mine and under a fight's
  tile marks and at night; the villager's clean win and loss were played with a placed guard in the
  villager's look on a scratch copy. Grumbold's hitbox stays the cave troll's (22 x 12 x 1.5): the larger figure is only
  drawn larger, so where he stands and walks in the mine is as before; his fights were played again. **Cost** (debug build, `RUSTPG2D_PERF=1`, before and after
  measured in turns on a busy machine): a demo figure loads in 13 to 22 ms on the loading thread
  (the kit's troll 5, rat 4); making the game in the village 1,353 to 1,545 ms after against 1,388
  to 1,945 before (noise); memory at the start 1,545 to 1,565 MB against 1,605 to 1,645 (the kit's
  guard and villager bodies with their pieces weren't loaded then; Ida and Dagny are on the kit's
  villager and guard again since, so the village loads the kit's woman's body again), the pictures held on the
  CPU +7 MB; in the forest and the mine +5 to +25 MB. The example grows by 5 MB (120 to 125 MB),
  the starter library likewise. The engine test `crates/engine/tests/play/death.rs` took the example's
  giant rat as the figure *without* a die clip; it takes the wolf now (the user's word), and checks
  it is a foe before and gone after.

- [x] The interface in the new look — `feature/new-ui`

  **Decided (the user, 2026-12-01).** The interface is redone in this release too (it was set
  aside with the placeholders for a moment), with a painted window skin. The current item, spell
  and status icons are reused in it and named as placeholders with the rest (*Placeholders said
  plainly*).

  **Decided while building (2026-12-03, `feature/new-ui`).** The fonts are built into the engine
  (`fonts::BUILTIN`, about 1.2 MB of every game binary), not starter content: a game without fonts
  of its own gets them, after its own fonts and before ProggyClean. They are made from the official
  downloads by `scripts/fonts/build.py`: static instances (Cinzel SemiBold, Alegreya, Alegreya Sans
  Regular and Medium, EB Garamond Medium) cut to Latin, Greek and Cyrillic; Noto Serif CJK JP and SC
  cut to the characters of the engine's own language files (290 and 370 KB), so the runtime's texts
  need no project font in any of the nine languages. A game's own Japanese and Chinese texts take
  the starter's Noto Serif CJK, cut to JIS X 0208 and GB 2312 (2.1 MB each), which replace Fusion
  Pixel's Japanese and Simplified Chinese forms (5.1 MB each); Korean and Traditional Chinese keep
  Fusion Pixel. A sixth font role, *Numbers* (EB Garamond: the HUD's hit points, damage numbers).
  The skin was painted with Meshy (text to image, Nano Banana 2, two pictures: 12 of the 200
  credits): a window frame and a button, cut by `scripts/art/ui/leather_skin.py` into the frame and
  six parts (button, hover, the selection marker, a bar's frame, the name plate, a section).
  `NineSlice.scale` became a fraction (0.2: the 1024 px painting drawn small and smooth, from its
  sheet's mipmaps); a skin part `section` for panels inside a window (the inventory's sides) keeps
  them from showing a second heavy frame. The interface scale is gfx's `set_ui_scale` (the screen's
  points divided again; text rasterized at the drawn size): *Auto* = the window against 1280 x 720,
  at most what keeps the 960 x 700 character window on screen. Layouts: no more columns padded with
  spaces (`text::split_label`), labels shrink before they are cut, menu rows 44 px, the creator
  640 px tall with its buttons above the hint. The example's title logo (a pixel sign) and the
  pixel icons stay as placeholders. `RUSTPG2D_OFFSCREEN=WxH` draws the game off screen at an exact
  size for the pictures (the desktop here is 3840 x 1080).

  **Goal.** Windows and text that belong to the smooth world.

  **Design.**
  - **Fonts:** open-licensed smooth fonts as the built-in fonts for the HUD, dialogs and
    lettering (the study's choice, all under the SIL OFL: Cinzel for titles, Alegreya and
    Alegreya Sans for text, EB Garamond for numbers, Noto Serif CJK for Japanese and Chinese;
    together they cover Latin-1 and the nine languages; their licence files shipped beside
    them and in exported games' licence text). The Latin-1 limit of the pixel font goes.
  - **A painted window skin** as the starter's default (`runtime/skin.rs`: panels, buttons,
    tabs, bars, the cursor, the title screen), as nine-slice parts with thin borders, in the
    study's mock-up's direction (dark leather and metal); the parchment of maps and journal is
    its paper. Projects swap it as today.
  - **An interface scale** (a setting; a default by the window's size), separate from the
    view's size.
  - **Layouts** of the HUD, dialogs, the inventory, the character sheet, shops, the creator and
    the menus gone through with the new fonts' metrics in all nine languages.
  - The editor is not part of it (it keeps its own look).

  **Budget (the user, 2026-12-01).** Up to 200 Meshy credits for the skin's painted parts
  (pictures at 6 credits each, with second tries); the fonts and the engine work cost none.
  Painted icons (600 to 3,600 for 704 items, spells and conditions) are not part of this item:
  the pixel icons stay, drawn at a size that suits the painted windows.

  **Engine.** `runtime/text.rs` and `fonts.rs` (the built-in fonts and roles), `runtime/skin.rs`
  and the skin's definition (nine-slice parts), the windows' layouts, a setting.

  **Verify.** Every window of the game in pictures at 1280 x 720, 1920 x 1080 and 3840 x 2160;
  the texts of all nine languages fit; the interface scale at three values.

- [x] No pointer highlight during a cut-scene — `bugfix/cutscene-pointer`

  **Seen (the user, 2026-12-03).** In the example's opening cut-scene the camera travels across
  the village and the resting pointer frames every tile and prop it passes over.

  **Goal.** While a cut-scene plays nothing is framed under the pointer; it comes back by itself
  when the scene ends, with nothing for the content to switch on again.

  **Engine (agreed, 2026-12-03).** `Game::pointer_mark` (`runtime/mouse.rs`) marks nothing while
  `cutscene_active()`, as it does while the mouse rests or a window is open; the planned path's
  dots and the click ring drawn beside it (`draw_mouse_world`) likewise. Whether clicks are
  ignored during a cut-scene is checked in the same pass and said. With the interface hidden by H
  the highlight stays (cut-scenes only, unless the user says otherwise).

  **Verify.** A test (`marked=` is `-` during a cut-scene and a tile again after it); the
  village's opening in pictures with the pointer over the square; a click during the scene.

  **Done (2026-12-03).** As agreed: `pointer_mark` marks nothing and `draw_mouse_world` draws
  nothing while a cut-scene plays. Clicks were already ignored (the game takes none while the
  event runner is busy), which is also why the mark never went away by itself: the pointer's
  three seconds of rest are only counted where clicks are handled. Test
  `crates/engine/tests/play/cutscene_pointer.rs` (it fails without the fix).

- [x] Cancel after the window's close button — `bugfix/close-cancel`

  **Seen (the user, 2026-12-03).** Closing the game's window by its button asks *Exit the
  game?* (save and exit, exit without saving, cancel); *Cancel* did nothing.

  **Engine (agreed, 2026-12-03).** `crates/gfx/src/window.rs`: the close button's press
  (`Wishes::quit_requested`) was kept from frame to frame, so the game was asked to close again
  every frame and the question opened again the moment *Cancel* closed it. It is told for one
  frame now (`Wishes::kept`).

  **Done (2026-12-03).** Test `a_close_request_is_said_once`; in the window: the close button
  pressed by a WM_DELETE_WINDOW message, `menu=confirmclose`, *Cancel* chosen, `menu=-` and
  still so a second later.

- [x] Tests and the smoke run, tightened — `feature/test-cleanup`

  **Asked (the user, 2026-12-03).** The test suite and the smoke run grew with every release and
  take long: see whether they can be tightened, by combining tests or by removing what is
  deprecated.

  **Goal.** The same things checked in less time, locally and in CI's *Build, lint, test* and
  *Runtime smoke*.

  **Design.**
  - **Measured first:** the time of every test binary and of the slowest tests (compile and run
    apart), of every step of `scripts/ci/smoke.sh`, and of CI's jobs by step; the list of what is
    checked twice (a unit test and a smoke step, two tests that load the example for one
    assertion each) and of what tests something that is gone.
  - **Then, by what the numbers say:** tests that each start a game or load the example for one
    check share a start; integration tests that are each a binary of their own are put into
    fewer binaries where linking is the cost; smoke steps that repeat a test or each other are
    joined; tests of removed features go. Nothing that is the only check of a behaviour is
    removed: every removal is listed with what still covers it.
  - The fixtures (`crates/engine/tests/fixtures/`) are not touched without the user's word.

  **Verify.** Before and after: the times above, the number of tests, and the list of removed
  or joined tests with their cover; the gate; CI's times on the pull request.

  **Done (2026-12-03).** Measured on CI (five pull requests: *Build, lint, test* 829 to 1,442 s,
  its `cargo test` 558 to 1,010 s, of it the fifteen game tests about 525 s, doors alone 250 s;
  *Runtime smoke* 188 to 237 s, of it the agent's game 145 to 161 s), locally (NVIDIA) and in a
  container of four cores with lavapipe and Xvfb as CI has. Nothing was removed (no test checks
  something that is gone; nothing is `#[ignore]`d); 1,002 tests before and after.
  - The fifteen engine tests that start a game are one binary, `crates/engine/tests/play/`
    (`main.rs`, `common.rs`: each test in a process of its own, four at a time, its settings
    and scratch copy under `target/tmp`); `compat` and `editor_play` stay apart. Every test
    keeps its name under its file's module (`doors::a_door_drawn_under_the_pointer_is_the_door`).
    Links: fifteen (39 s of compile jobs) to one (13 s). They draw at 640 x 360 but `headless`
    (its kept picture) and `furniture` (pixels of the screen); `doors` and `cover` play one game
    and load a save per place, `doors` and `counters` wait for what they wait for. Lavapipe, four
    cores: 478 to 149 s (doors 232 to 32 s alone); NVIDIA: 56 to 18 s.
  - `every_command` keeps what it read while a file's size and times stay: 8.7 to 3.7 s.
  - Smoke: `mcp_build` plays in a window of 640 x 360 (in the container 93 to 31 s); the title
    run also checks the clean exit, the map run also the clock. In the container 159 to 89 s,
    locally 71 to 67 s.
  - Tests that left folders in the temporary folder remove them.
  - The whole suite in the container: about 175 s of test runs (CI before: about 600 s); the
    CI times of the pull request are still to be seen.
  - Broken on purpose and caught: a door's walk stopped short (doors, after a loaded save and
    `until`), the cover always on (cover, its third place, loaded), an undo writing a byte
    wrong (`every_command`), a test given another test's name or a name of none (`play`'s
    harness), the joined smoke runs on the wrong map and clock.

- [x] Placeholders said plainly — `feature/placeholders-documented`

  **Goal.** Nobody takes the voxel and pixel art for the engine's final look.

  **Design.** The README, the manual (the chapters on characters, items, the library and
  publishing) and the starter library's own description say which parts are placeholders
  (characters, creatures and people, held and worn items, props, item, spell and status icons,
  effects), that they are
  replaced in a later release, and how a creator replaces them in a project today (model
  import, *Generate art*, their own packs and what their licences must allow). The Library tab
  marks placeholder assets with a word. The README's and the manual's pictures are retaken in
  the new look.

  **Verify.** The texts read through; the Library tab's mark in a picture; a search for claims
  that contradict it.

  **Decided while building.** The mark is the tag `placeholder` on single assets, carried by the
  starter pack's manifest (`PackManifest::asset_tags`, by `kind:id`, read from the starter folder's
  `editor/meta.ron`, which the Library tab writes in repository mode); the Library tab shows the
  word beside a tagged asset and in its close look (`LibAsset::placeholder`), so a library gets
  the marks with the starter pack's update and a creator's own tag `placeholder` marks their
  assets the same way. Marked: every 3D model but the demo figures (`demo_*`), the rigs and the 3D
  windows; the characters and races on those models; every item, spell and animation (their icons,
  models and visuals are stand-ins); props with a placeholder model or a small painted picture;
  the icon, portrait, effect and title-logo sheets (2,246 of 2,808 assets). The example project
  keeps no tags of its own (its assets show the mark in the library they came from). No release
  is named for the replacements: the texts say *a later release*.

  **Done (2026-12-03).** The texts (README, the manual's chapters 01, 05, 06, 11, 14), the mark
  (test `the_starter_carries_its_folders_asset_tags`, the Library tab's UI test; in the window:
  the starter installed as a pack into a fresh library, every level 3 spell and Fireball's close
  look marked), the game's 24 pictures and the editor's taken again, and the kept pictures'
  tolerances tightened (the house by parts; the stale pictures of the house and of an item's tab
  now fail on the card).

## 0.38.0 — A world to explore

More reasons to walk around, and a world larger than its maps (the user's request of 2026-12-01;
planned as 0.37.0 first and moved behind *A new look* the same day, so it is built in that look).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

The defaults in the items below are agreed (the user, 2026-12-01): a corpse decays after 90
minutes of game time or when its map is left, its left-behind loot a day later, quest items never;
the minimap's key N; the world map as places and routes with the creator's encounter tables and
events; the bestiary fitted by what a creature draws. Added the same day, after 0.36.2's
release: the map screen, the minimap and the bestiary drawn as on parchment (instead of the
isometric map picture planned first; the minimap too); mounts and vehicles for travel on the
world map only, owned or as paid passage, ships for rivers and the sea; round ground (lakes,
clearings) here, round buildings in 0.40.0 (the parchment item itself stayed in 0.37.0).

- [x] Corpses that are looted — `feature/lootable-corpses`

  **Goal.** A defeated creature stays where it fell and holds its loot; nothing is scattered on
  the ground at once.

  **Design.**
  - **The corpse:** a defeated character with loot (its loot table rolled once, the items it
    carried and wore that drop) stays on its map lying down and works as a container: the pointer
    frames it, E or a right-click opens the loot window (*Take all*, item by item), as a chest
    does. An empty corpse isn't framed.
  - **Decay:** a corpse disappears when the player leaves the map, or after a while in game time
    (default 90 minutes; a project setting, 1 to 2 hours is the intent). What is still in it then
    lies on the ground where it lay, as today's drops do.
  - **Loot on the ground goes too:** such left-behind loot disappears a full game day later
    (project setting), except quest items, which stay until taken. Items the player dropped or a
    creator placed on a map are not touched.
  - **Fights and companions:** a knocked-out creature is no corpse; a downed companion neither.
    Summons and creatures marked as leaving nothing (`CharacterDef` loot empty, nothing carried)
    leave no corpse to open, only the body for the decay time.
  - **Saves:** corpses, what they hold and the time they have left are saved with the map's state
    (`WorldState`, serde defaults: an old save has none). Returning to a map after the decay time
    finds the loot on the ground, after a day more nothing but quest items.
  - **Scripts and events:** a trigger *When looted* on a character's definition or a placed one,
    and `corpses()` / `loot_left(uid)` for scripts, if content needs them (decide with the user
    when the item starts).

  **The lying state exists** (`feature/death-animation`, 2026-12-02; `runtime/bodies.rs`): a
  defeated character is inactive at once (out of fights, targets, occupancy) and keeps a
  `RtEntity.fall` (`Fall { t, stays }`): drawn in its model's `die` clip, then in its last frame;
  without `stays` it fades and goes after the clip (`BODY_FADE`), with `stays` it lies on for as
  long as the runtime keeps it. A corpse sets `stays` (in `Game::body_falls`, called from
  `defeat_how`) and clears it at decay; it needs saving of its own (the fall isn't saved: a body
  is not restored on loading or entering a map today), and a model without a `die` clip gets no
  body (the white burst): the corpse of such a figure needs a look of its own (the turned idle of
  `draw_lying`).

  **Engine.** Corpses as lootable containers in the runtime (`runtime/combat.rs` `drop_loot`,
  `npc_items.rs`, the container window), decay by the world's clock, the ground loot's lifetime,
  two project settings, `status` fields `corpses=` and `ground_loot=`.

  **Example.** The forest's giant rats and the mine's creatures leave corpses; one quest item
  dropped by a creature shows the exception.

  **Decided while building (2026-12-03, `feature/lootable-corpses`).** The user said yes to the
  trigger *When looted* and to `corpses()` / `loot_left(uid)` when the item started.
  - A corpse is an entity of its own (`runtime/corpses.rs`; `WorldState.corpses` per map, uids
    from `state::CORPSE_UID_BASE`), not the defeated character kept: spawned characters are
    removed once inactive and their uids repeat after loading. Its contents are a container
    (`WorldState.containers`), so the loot window, *Take all* and saving are the chest's. What it
    still wears is drawn on it until taken (`corpse_worn`).
  - *Quest item* is a new field `ItemDef.quest` (the form's *Basics*): the engine had no mark
    for quest items.
  - *When looted* (`TriggerOn::Looted`) fires when the hero closes the corpse's window having
    taken something (once per opening), with the corpse as its source; a placed character's own
    triggers are looked up through `Corpse.of`.
  - Left-behind loot is a dropped pile with `DroppedItem.loot_at` (the hour it was left);
    `ground_loot_hours` counts from then. A knocked-out foe's loot and all loot with
    `corpse_minutes` 0 are left-behind loot too (they used to stay for ever); `ground_loot_hours`
    0 keeps them.
  - An emptied corpse, or one of a creature that had nothing, still lies as a body for its time
    (`corpses=` lists it with 0 items) but isn't framed or opened.
  - The script API's version went to 0.38 (`script_api::API_VERSION`), as the new functions are
    `[since "0.38"]`.

  **Verify.** Autoplay: a fight won, the corpse opened and half emptied, `settime +2` (the rest
  on the ground), `settime +24` (gone, the quest item still there); leaving the map and coming
  back; a save in between loaded. Pictures of a corpse framed and of its window.
  Checked 2026-12-03 on a scratch copy of the example: the wolf spider in the mine's depths
  (with a wolf pelt added to its loot in the copy) fought and won, framed, opened, the coins
  taken, closed (*When looted* set a flag), `corpses()` / `loot_left` answering; `settime +2` and
  `+24`; the quick save loaded with the corpse, its four items and its minutes; the map left and
  entered again; the mine's bats (no `die` clip) lying `laid`; a diseased rat knocked out and the
  guard downed as a companion, neither a corpse. The game test `corpses::a_corpse_holds_the_loot_until_its_time_is_up_and_the_quest_item_stays`.

- [x] A world map and travel — `feature/world-map-editor` (parts 1 to 3: `feature/world-map`, `feature/world-map-encounters`, `feature/world-map-vehicles`)

  **Goal.** Creators design a whole world: a world map with places on it, and journeys between
  them on which things happen.

  **Plan (2026-12-04, the maintainer agreed; the engine changes of this block are approved).**
  Four pull requests, each playable on its own:
  1. **Data and play** (`feature/world-map`): `defs/world_maps.ron` (`worldmaps::WorldMapDef`:
     the picture, places, routes as lines through points with their time, terrain and needs: a
     flag and / or an item), the zone kind *World exit*, the action *Open world map* and the
     script functions, the travel screen on parchment (the journey plays by itself, a key skips
     it, nothing stops it yet; the clock and the survival rules run over its hours),
     `WorldState` (known places, the place the party is at, the journey under way: saved), the
     editor's ordinary form and project check, the example's region with a harbour reached only by
     travel.
  2. **Encounters and events on the way** (`feature/world-encounters`): a route's encounter table
     and its battle maps per terrain, events at a point of the journey or by chance; the journey
     stops for them and goes on.
  3. **Mounts and vehicles** (`feature/world-vehicles`): `defs/vehicles.ron`, the kinds a route
     allows, passage sold by a place, owned vehicles where they were left, upkeep; the example's
     horse, boat, ship and island.
  4. **The editor's document** (`feature/world-document`): the picture with places dragged onto it
     and routes drawn, each with its form; world places in the World view.
  Part 1's shapes are the ones the later parts add fields to: `Route` gets `encounters`,
  `events` and `vehicles`, `Place` gets `passage`, `Journey` gets `vehicle` (all with serde
  defaults), so nothing of part 1 changes shape.

  **Design.**
  - **The world as a definition:** a world map is a picture (or a painted map) with *places* (a
    name, a point, the game map and spawn it leads to, shown from the start or once discovered)
    and *routes* between places (the days or hours a journey takes, the terrain, what it needs:
    a flag, an item, a kind of vehicle). A project may have several (a continent, a region). In
    play it is drawn on parchment as the maps are (*Maps and the bestiary drawn on parchment*).
  - **In play:** leaving a map by a *World exit* zone (or a script) opens the world map; the
    player picks a place they know a route to and the journey plays: the party's mark moves along
    the route, the clock advances by the route's time, survival rules apply (food, water, the
    forced march, 0.32's rules).
  - **Random encounters, by the creator:** a route (or its terrain) has an encounter table as
    encounter zones have (`srd/encounter.rs`: entries, difficulty, the chance per day or per
    stretch); a rolled encounter stops the journey on a small battle map of that terrain (a map
    the creator names per terrain) and the journey goes on after it, or the party flees back.
  - **Events on the way, by the creator:** a route can carry events at a point of the journey or
    by chance (a common event or a script function: a merchant met, a storm, a choice), run with
    the ordinary event system; they may change the journey (delay, turn back, a detour place
    discovered).
  - **The editor:** a world map is a document: the picture, places dragged onto it, routes drawn
    between them, each with its form; the World view (every map and the ways between them) shows
    world places beside transitions. The project check names places that lead nowhere and routes
    with a missing map.
  - **Mounts and vehicles, for travel only** (the user, 2026-12-01): a definition with a kind
    (land: a horse, a cart; river: a boat; sea: a ship), a speed, what it carries (party size,
    load), its price, a picture for the world map and an encounter table of its own (a ship's:
    pirates, a storm, a sea monster; rolled on the routes it travels beside or instead of the
    route's table, the creator's choice per vehicle). **Upkeep is optional** (the user,
    2026-12-01): a project setting turns it on (off by default), and then each vehicle's
    definition says what a day costs (fodder, a crew's pay: money or items, the creator's
    numbers), paid while travelling and, if the creator wants, while it waits. A route says which kinds can
    travel it: a road on foot or mounted, a river only by boat, the sea only by ship. They are
    never ridden on ordinary maps or in fights.
  - **Owned or as passage:** a vehicle is bought (a shop's ware, a quest's reward, a script) and
    then stays at the place where the party left it (a ship in its harbour: a journey by sea
    starts where the ship lies); a place can also sell passage for one journey (a fare by the
    route's length) or hire out mounts. The world map shows where the party's vehicles are; the
    party's mark is the horse, the cart or the ship while travelling, and the journey takes the
    vehicle's time.
  - **Not here:** airships and flying mounts (*Backlog*).

  **Engine.** A new definitions file for world maps (places, routes, encounter tables, events) and
  one for vehicles, a zone kind and an action / script function to open the world map and to
  travel, the travel screen in the runtime, `WorldState` (known places, the journey under way,
  the vehicles owned and where they are), the editor's document and the vehicles' forms. A large
  item: split into pull requests when it starts (data and play; encounters and events; mounts and
  vehicles; the editor's document), with a short plan for the user first.

  **Example.** Emberbrook's region: the village, the forest, the mine and one new far place
  reached only by travel, with an encounter table on the road and one event on the way; a horse
  for hire in the village, a river boat, and a harbour whose ship sails to an island.

  **Decided while building part 1 (2026-12-04).**
  - Points are measured in the world map's own size (*Width* / *Height*, 1024 x 768 by default);
    with a picture its size in pixels is the natural choice, and the picture is stretched over it.
  - A place is known from the start unless *Known* is off; it becomes known when the party enters
    its map, travels there, opens the world map there or a script says so (`know_place`).
    `WorldState.known_places` holds only what was learnt.
  - Routes are travelled both ways. *Days*: 8 hours walked a day, the rest a camp ending in a long
    rest's effects; *Hours*: walked in one go (the forced march counts past 8 hours). Meals come
    from the bag at each midnight on the road (items whose use nourishes), when food and water
    count.
  - One action, *Open world map*, with *Travel to* for a journey started by the story (it ignores
    what the route needs; no route = there at once) instead of two actions; the scripts'
    `open_world_map` and `travel_to` queue it.
  - The journey's animation takes 2 to 8 real seconds whatever its hours; E, Esc or a click skips
    it. Quick save and load work on the travel screen; a loaded journey opens the screen again.
  - World maps are project content, not library assets (no `library_send` of them); the picture is
    exported with the game.
  - The editor's form is the ordinary one (no preview yet: part 4's document).
  - A camp's long rest is its last eight hours (the evening before it counts as awake), so camps a
    day apart are each a long rest; the party's mark follows the way walked and stands still at
    night.
  - The World view already draws a world exit's routes as ways (red, *world exit*: from the exit
    to each place a route leads to); part 4 adds the world places themselves.
  - Meals on the road give back what the use leaves (the empty waterskin).

  **Built (part 1, 2026-12-04, on `feature/world-map`, not merged yet).** The play tests
  `travel::a_journey_to_the_harbour_takes_its_hours_and_survives_a_save` and
  `travel::a_road_of_days_camps_each_night_with_a_long_rest`, the project check's
  `world_maps_and_their_exits_are_checked`; scripted runs of the game (the road sign, the closed
  hill path, a journey saved and loaded, a road of two days) and of the editor (the form, a place
  and a route added, the check's messages, the World view).

  **Decided while building part 2 (2026-12-04).**
  - The chance is per *stretch* of so many hours (*Every*: 24 = per day), rolled one stretch at a
    time as the party gets there (`Journey.rolls`: saved, seeded by `srd::dice`), the hour it
    happens rolled inside the stretch; a road shorter than a stretch rolls its share of the chance
    (1 − (1 − p)^(hours / every)). A route's own table wins over its terrain's.
  - The battle map is named per terrain on the world map (`terrains`: the routes' terrain text,
    an empty one for every other), with the party's spawn point and the foes' zone (`foes` when
    empty); the monsters stand on its tiles within reach of the hero (a fight takes in who stands
    within 12 tiles), else round the party.
  - **How the player goes on (the maintainer's question):** the battle map's *World exit* zone
    (its world may stay empty) is the way on once the monsters are beaten, after looting; a toast
    says so. Stepping into it while monsters stand, or getting away in the fight, is the flight:
    back to the start place, the hours walked counted again, nothing more rolled. A battle map
    without a World exit goes on at once after the fight (a warning in the check).
  - The fight starts after the arrival's autosave, so that save holds the monsters still to fight
    (`Journey.fight.group`) and a load starts the fight again; saves during fights and while an
    event on the way runs are refused (so a save with the storm's question open is not possible).
  - Events run once a journey; *Once* = once a game (`WorldState.fired`). The journey waits until
    the action runner, dialogs, shops and windows are done; what scripts change takes effect then.
  - No new action: `journey_delay`, `journey_turn_back`, `journey_detour` (and `journey_to`) are
    script functions the event sheet runs with *Run script*.
  - A detour leaves from where the party stands, straight to the new place, in the hours that were
    left (or as many as given); the place becomes known. A turned-back journey takes the hours it
    took to get there.

  **Built (part 2, 2026-12-04, on `feature/world-map-encounters`, not merged yet).** The play
  tests `roadside::an_encounter_on_the_road_is_fled_then_won_and_the_journey_goes_on` and
  `roadside::the_storm_on_the_road_delays_the_journey_or_takes_it_to_the_wilds`, the unit tests
  `the_chance_per_day_counts_over_the_road`, `encounter_tables_come_from_the_route_or_its_terrain`,
  `a_journey_turns_back_or_takes_a_detour` and the check's
  `encounters_and_events_on_the_way_are_checked`; the travel tests of part 1 forbid encounters
  and leave the storm out explicitly. Scripted runs of the game (an encounter won and the journey
  finished, one fled, the storm both ways, the battle map's autosave loaded and finished) and of
  the editor (the form's encounters, events and terrains, the World view, the check). The example:
  the coast road's encounters, the battle map *The Wayside*, the storm and *the Wilds* as a place.
  Parts 3 (vehicles: `Route.vehicles`, a vehicle's own table can sit beside `Encounters`) and 4
  (the document) are next.

  **Built (part 3, 2026-12-04, on `feature/world-map-vehicles`, not merged yet).** Decisions:
  vehicles are library assets whose picture is a sheet's frame (the library carries the sheet);
  a route with no kinds is a road (`foot` and `land`); two places may have several routes and the
  way's kind picks one, the story's `travel_to` the foot route first; passage and hire are both
  a fare for one journey (per hour of the route's own time, a day = 24 hours, at least 1 cp; hire
  only changes the word); the way picked by default is the first that isn't refused (on foot,
  yours, passage); on a vehicle the forced march doesn't count; upkeep is paid up front for each
  day begun of a journey, a waiting day not paid is owed and the next journey with it waits until
  all of it can be paid; the ship's table replaces the sea lane's (*Instead*), the battle map of
  the terrain "sea" is the new *Ship deck*. Tested: the play tests `vehicles::*` (horse's hours and
  fare; the boat left where its journey ended, not offered at the isle, a save on the brook loaded;
  the sea lane closed without a ship and without the fare, travelled there and back; the ship's own
  encounter; upkeep paid, owed and paid off), the unit tests `routes_take_the_kinds_they_name`,
  `the_time_with_a_speed_and_the_fare`, `the_tables_chosen_with_a_vehicle`,
  `vehicles_owned_and_the_journeys_vehicle_are_saved` and the check's
  `vehicles_and_passage_are_checked`; scripted runs of the game binary (the horse, the boat bought
  from Finn's stall, the ship to Gull Isle and back, Maren and the chest, the pirates' fight on the
  deck, upkeep with the rule on, a save in part 2's format finished) and of the editor (the
  vehicle's form, the check). Part 4 can build on: `Place.passage` and `Route.vehicles` (to show
  and edit on the document), the vehicles' pictures (`thumbs.rs` draws them) and
  `WorldMapDef::routes_between` / `route_for` (several routes between two places).

  **Built (part 4, 2026-12-04, on `feature/world-map-editor`, not merged yet).** The editor only
  (no engine change): a world map's tab is its picture (`studio/src/worlddoc.rs`) with the places
  added by a click and dragged, routes drawn from a place through points to a place, points added
  (double click), dragged and removed (right button), the Outliner and the selected one's form
  beside it, the world map's own form with nothing selected; every change a command of
  `editor-core/src/worldedit.rs` (`world.*`, the agents' `edit_world_map`), one step each, a drag
  one step when let go. Decisions: routes lying together are picked by clicking the same spot
  again (and in the Outliner); a place's id is renamed with its routes and passages but refused
  while a map, a definition or a script names it (the name is what players read); the world
  commands stay out of the menu bar (the palette has them); the World view's world map cards
  show the places and where they lead. The check adds places off the picture or on one spot, a
  route with one end, ids twice and a place nothing reaches. Tested: `worldedit::tests::*`,
  `what_a_drawn_world_map_gets_wrong_is_checked`, `worlddoc::ui_tests::*` (add, drag and undo, a
  route with a point, the brook and the coast road picked apart, delete), the golden
  `screen_world_map`; the editor driven by its script words on a scratch copy (a place added,
  dragged, named, a route drawn and its point moved, the two routes picked, undo / redo, saved,
  reopened, checked, the World view's place opening its map) and the game travelling the new
  route. The example's coast road moved off the brook near the village.

  **Verify.** Autoplay: a journey from the village to the far place (`status`: place, clock,
  rations), one with a seeded encounter fought and the journey continued, one with the event's
  choice; a journey on a hired horse (shorter), one by an owned ship found again in the harbour
  where it was left, a sea route refused without a ship; a save in the middle of a journey
  loaded; the editor's document driven by its script
  words; pictures of the world map in play and in the editor.

- [x] The bestiary's pictures inside their frames — `bugfix/bestiary-pictures`

  **Done in 0.37.0** with *Maps and the bestiary drawn on parchment* (part 2,
  `feature/parchment-journal`): the bestiary's picture is an ink sketch rendered from the pose's
  drawn bounds (wings, tails, what it holds and wears counted), as large as the frame allows and at
  most five times the game's size, standing on the frame's ground line; the test
  `every_creature_of_the_starter_library_fits_its_frame` (`crates/engine/tests/play/bestiary.rs`)
  renders every starter creature and checks the drawing lies inside the frame.

  **Goal.** The journal's bestiary shows each creature whole, inside its picture frame; today
  large and wide creatures stick out of it.

  **Design.** The creature's pose is fitted to the frame by what it draws (its drawn bounds, as
  poses are cut to since 0.36.2), scaled down when larger and never scaled up beyond the game's
  size, centred on its feet line; wings, tails and held weapons count. Clipped to the frame as a
  last resort.

  **Engine.** `runtime/journal.rs` (the bestiary page's picture) and the pose's bounds from
  `render/model.rs`; a fix.

  **Verify.** Pictures of the bestiary page for a small, a tall, a wide and a winged creature
  (giant rat, ogre, wolf, dragon) with nothing outside the frame; a test that the drawn rectangle
  lies inside the frame for every creature of the starter library.

- [x] Lit windows fade with their house — `bugfix/faded-lit-panes`

  **Found (2026-12-01, while checking 0.36.2).** When the hero walks into a doorway and the house
  fades to show them, its lit window panes stay at full brightness on the faded house.

  **Goal.** A lit pane is as faded as the building it belongs to.

  **Design.** The pane drawn over a window (`building::lit_picture`, the world pass) and its
  second drawing over the light map (`LightPass::draw_with_panes`) take the building's fade as
  their strength; the pool on the ground stays (the light is still on inside).

  **Decided while building (2026-12-04).** On master the world pass already drew the pane at the
  windows' glow times the building's fade (`Assets::draw_lit_windows` was given the cover's alpha),
  and the light pass takes a pane's strength from its mark in the screen's alpha (1 − strength), so
  `LitPane` needs no strength of its own. The fault was the mark's start: the faded building, drawn
  with the usual blending just before its panes, leaves alpha² + 1 − alpha (0.77 at the cover's
  0.35) under them, and the mark multiplied that, so the light pass lit the pane at about half
  (0.50 at 0.35, 0.70 at 0.6). The pane is now drawn by `LitPane::draw_marked`, which sets the
  alpha under it to 1 first (`lighting::pane_base`, an alpha-only draw), then the pane and its mark
  as before: the light pass lights it at exactly its strength. `building.rs` is unchanged.

  **Engine.** `render/lighting.rs` (`LitPane::draw_marked`, `pane_base`), `render/mod.rs`
  (`Assets::draw_lit_windows` draws through it); a fix.

  **Verify.** A picture at night of the hero in the shop's doorway (the house faded, its panes
  with it) beside one of the hero in front of it; a test that a pane's strength follows its
  building's fade.

  **Done (2026-12-04).** Reproduced on master in the game (a crafted save at 22:00 in the shop's
  doorway, village tile 58,26, `cover=1`, against one a step in front of it, `cover=0`): the
  panes' brightest quarter 117 on the faded shop against 205 in front; 100 after the fix. The test
  `lit_panes::a_lit_pane_is_as_see_through_as_its_house` (engine, `tests/play`, GPU) draws a wall
  see-through at 1, 0.6 and 0.35, its pane at the same strength and the light pass in full
  darkness, and reads the pane back: its share of the lit picture is the wall's alpha (0.70 at
  0.6 before the fix). Pictures: `target/lit-panes/` (not kept in git).

  **Drawn once (2026-12-04, `bugfix/lit-pane-mark`).** The pane was still painted twice: in the
  world pass (its colour, which the light map then darkened but not to nothing where the night
  isn't black) and again by the light pass, so a faded or half-lit pane came out brighter than its
  strength. `lighting::pane_mark` now writes the screen's alpha only (`color_write` alpha alone),
  and the light pass alone draws the pane: its share of the lit picture is exactly its strength.
  No marked pane is left undrawn: windows glow only where `lighting::ambient` is some darkness, and
  the game and the map view's *Light* then always run the light pass (test
  `windows_glow_only_where_the_light_pass_runs`). Measured in the game (the panes' brightest
  quarter, the shop's two street windows, 1280 x 720): the faded shop at 22:00 99 before, 89 after;
  at dusk (19:33) in front 160 to 153, faded 90 to 79; at midnight 126 to 122; at full night in
  front 204 both. The test `lit_panes::a_lit_pane_is_drawn_once_at_its_strength` lights a pane over
  a dark wall at dusk (0.69 of red where 0.575 belongs before). Pictures: `target/lit-panes-mark/`.

- [x] Plugins bind their own keys — `feature/plugin-keys`

  **Goal.** A plugin can have keys of its own, so it can add things a player switches or opens
  (the user's request of 2026-12-01; the minimap's N key had to become an engine action in 0.37.0
  because plugins can't bind keys).

  **Design.**
  - **Declared by the plugin:** a plugin lists its key bindings beside its parameters: a name
    the player reads (translated like other plugin texts), a default key (with modifiers), and
    the script function it calls; optionally when it counts (exploring only, also in a fight,
    also while a window is open) and whether it fires once per press or while held.
  - **For the player:** the bindings appear in Options › Controls under the plugin's name and are
    rebound and reset like the engine's keys; clashes with engine keys and other plugins are
    shown there; the player's choices are saved with the other controls.
  - **For the creator:** the editor's plugin page shows a plugin's keys with their defaults, the
    project can change a default or turn a binding off, and the project check names clashes of
    defaults. A plugin's script can ask whether its key is down and what it is called now (for a
    hint such as "Press N").
  - **Keyboard only** (mouse and keyboard only since 2026-12-01: no pad buttons).
  - **The minimap's key moves back** into the minimap plugin as its first user, and the engine's
    own action for it goes.

  **Engine.** `plugins.rs` (the bindings in a plugin's definition), `runtime/input.rs` and the
  controls page (`settings.rs`, the Options menu), two script functions (`plugin_key_down(name)`,
  `plugin_key_label(name)`; the `API` table and the manual's `08-scripting.md`), the editor's
  plugin page, the project check; autoplay presses them like any key.

  **Example.** The minimap plugin's N; one more small plugin in the starter library that shows
  the idea (a quick-look at the quest log on a key).

  **Verify.** Autoplay: the plugin's key pressed with `status`, rebound in Options and pressed
  again, a clash shown; a save and the settings loaded again; the editor's plugin page driven by
  its script words; a UI test of the controls page with a plugin's rows.

  **Decided while building.** A key is a chord: one key with Ctrl, Shift or Alt (`alt+m`); a plain
  key counts with Shift held (Shift is the run key) but not with Ctrl or Alt. A clash is a key the
  game's action or another plugin key has where both count (`exploring` / `fights` / `always`,
  `runtime/input.rs` `clashes_with`); a chord with Alt also clashes with the action on its plain
  key, which fires as well. The project's other defaults (`PluginRef.keys`: a key, `""` none,
  `"off"`) and the player's choices (`Settings::plugin_keys`) are kept by `plugin/name`. Held keys
  call their function every frame and once more when let go (or when they stop counting), so the
  function reads `plugin_key_down` to know which. Three small additions beyond the block: a HUD
  element's `hide_flag` (the minimap hides by the saved flag `minimap_hidden`, so
  `WorldState.minimap_hidden` went), `quest_log()` for the quest glance, and plugin texts falling
  back on the game's own translations (the starter plugins' key names).

  **Done (2026-12-04).** Keys in `plugin.ron` (`KeyDef`), the game's Controls page (rows under the
  plugin's name; rebind, Del clears, reset, clashes in orange with their line, saved), the
  editor's plugin page (`plugins key ID NAME KEY|none|off|-`), the project check's clash warnings,
  `plugin_key_down` / `plugin_key_label` / `quest_log`; the Minimap plugin 1.2 has N, the new
  Quest glance plugin holds O (both in the example). Checked by the play test
  `plugin_keys::a_plugins_key_is_listed_rebound_saved_and_pressed`, unit tests in `input.rs`,
  `plugins.rs`, editor-core's `plugins.rs`, the UI test in `pluginspage.rs`, and scripted runs of
  the game (N, O held, J's clash, Alt+M, B saved and loaded in a second run) and the editor.

- [x] Round ground: lakes, clearings, plazas — `feature/round-ground`

  **Goal.** A creator paints round and curved features of the ground: a round lake, a clearing,
  a circular plaza, a winding shore that doesn't show its cells.

  **Design.** The ground is painted in cells finer than a tile and its edges are shaped by the
  ground shader, so this is tools and edges, not a new format: a round brush with a size, circle
  and ellipse tools (filled and as a ring: dragged from the middle, snapping to tiles with a
  key), a smoothing stroke that rounds a painted edge, and edges that stay round where two
  materials meet (the shader's stair-steps softened for the materials that ask for it, e.g.
  water and paths, as a material's setting). Collision of water follows the painted cells as
  today. Zones get a circle shape if they don't have one (a round clearing's encounter zone).

  **Decided while building (2026-12-04).** The pictures asked for an edge setting, but only for
  hard edges: a painted circle of a *Soft* material (water with its rim, dirt, flagstones) is
  already round in the shader (the B-spline share over 4 x 4 cells plus noise), while a *Straight*
  one (stone tiles, carpet) shows every cell's step. So `ground::Edge` got a third variant,
  **Round** (no new field: a hard edge at half of a Gaussian share over the 5 x 5 cells round the
  nearest cell, σ 0.9 cells; the B-spline share tried first left circles faceted), and no material
  of the starter library changed, so the kept pictures stay. The round brush with a size was there
  already (*Brush*, *Round*); **Circle** and **Ellipse** are drags from the middle (the ellipse to a
  corner of its box), *Filled* or *Ring* (a band as wide as the brush centred on the edge), snapped
  to half tiles by *On tiles* or **Ctrl**. **Smooth** is a majority filter over a disc of 2.5 cells,
  stroked like the brush; agents get it as `map.smooth` and `paint_ground`'s `smooth` beside
  `ellipses` and `rings`. Zones had no circle shape: `Zone.shape` (`ZoneShape::Rectangle | Round`,
  the ellipse in the rectangle) lives in the map's RON part, written only when round; entering and
  leaving, spawners' and encounters' tiles, fishing spots' water, ambience's fade, drops' blocked
  tiles and the fish shadows follow it; traps are still found and disarmed by their rectangle
  (they spring at the round edge). In the example the pond is a water circle (radius 5 tiles) in a
  sand ellipse, its fishing spot a round 10 x 10 zone, and the round clearing is the forest's wolf
  hollow (a grass circle with a tall-grass edge, its trees removed, the encounter zone round), so
  the clearing has a use; the manual's pictures that show them were taken again.

  **Engine.** The editor's terrain tools (`editor-core/src/mapedit.rs`, the map view's Terrain
  tool, `map.*` commands for agents: `map.circle`, `map.ellipse`), a material's edge setting in
  `render/ground.rs` if the pictures ask for it. Map files unchanged.

  **Example.** The village's pond made round, a round clearing in the forest.

  **Verify.** Pictures of a round lake, a ring path and an ellipse at three sizes in the editor
  and in the game; a test that a circle painted by command fills the cells of its disc; older
  maps draw as before (the kept pictures).

  **Done (2026-12-04).** Tests: `ground::tests::ellipses_and_rings_take_the_cells_of_their_area`,
  `smoothing_rounds_corners_and_keeps_straight_edges`, in `mapedit`
  `circles_ellipses_and_smoothing_are_steps_of_the_ground` (a circle painted by command takes exactly its disc's cells; undo, redo,
  rings, snapping), `map::transition` `a_round_zone_leaves_out_its_corners`, the commands in
  `every_command.rs`, the map view's `the_tools_offer_what_they_place` (Round zones, Circle with
  Ring, Smooth). In the window (editor script, real drags): a circle, a ring with Ctrl, three
  ellipses, a smoothing stroke and a round zone, each undone and redone. In the game: a round
  trigger zone entered and left at its round edge (its rectangle's corner tile stood on without
  *Enter*), the pond's round shore walked against from several sides, a trout caught from the
  pond's shore, the wolf hollow's monsters spawned inside its circle. The kept pictures are
  unchanged. Pictures in `target/round-ground/` of the main checkout.

## 0.39.0 — In three dimensions

The world is drawn as a 3D scene, and it still looks as it does: the same isometric view, the
same painted look (the user's request of 2026-12-04: "remove the 2d drawing stuff and move to
full 3D without losing the 2d isometric look"; it came from asking for shadows that follow the
time of day). Today every model is rendered into a picture, cached in atlas pages and the
pictures are sorted and composed by hand (`render/model.rs`: poses, `pose_px`, the pages;
`render/iso.rs`: the depth order, cover and hiding; the ground shadow rendered into the pose along
a fixed sun, `SHADOW_SHEAR`). With one scene and a depth buffer the sorting, the special cases
around it and the cache go, and shadows and light become the scene's own.

What it is not: the interface, fights, rules, events, scripts and the editor outside the map view
stay as they are; the camera stays orthographic at today's angle (a view that turns is not part
of this release: see the study's questions).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

**How it lands.** The study is one branch and stops for the user. The parts after it replace the
renderer under a running game: decide with the user after the study whether they go on one
long-lived branch with a draft pull request, as *The Studio* did (`feature/studio`), or part by
part into `master` behind a setting that picks the renderer until the last part removes the old
one. Read wgpu's documentation for what each part uses before writing it (shadow maps, depth
formats, what WebGL2 lacks): the session's knowledge of it is not to be trusted.

- [ ] A study: the village in 3D beside the village today — `feature/3d-study`

  **Goal.** The user sees the same view of the village drawn both ways and decides, with the
  frame times beside the pictures, whether the release is built and how.

  **Design.**
  - **A second way of drawing behind a switch** (an environment variable, not a setting; nothing
    of it ships): an orthographic camera at the view's angle and scale, a depth buffer, the
    ground as a mesh with today's materials, buildings, props and trees as their meshes drawn
    live, figures as today's cached pictures on upright cards (their skinning is a later part).
  - **The look:** the cel shading, the key light and the colour grade of today's poses as
    shaders on the live meshes; edges as soft as the 2 x 2 supersampled pictures (MSAA or a
    supersampled target: measure both).
  - **One shadow map** for the sun, its direction and height from the hour: the village at 7, 12
    and 18 o'clock and by night, shadows on the ground, on walls and on figures' cards.
  - **Numbers:** a frame's time by `RUSTPG2D_PERF=1` both ways in the village and on the stress
    project (`scripts/perf/stress.py`), on the user's card, on lavapipe, and the web game in a
    headless browser (WebGL2); memory with and without the atlas pages.
  - **Questions it answers for the user:** is the look kept (pictures side by side, with a
    difference picture); is the web game fast enough, and if not what it drops (shadows first);
    what happens to props and decorations that are flat pictures (upright cards, or replaced by
    models); whether a view that turns is wanted later (it decides how walls are cut away); one
    long-lived branch or parts behind a setting.

  **Engine.** A scratch module beside `render/` and what `crates/gfx` lacks for it (a depth
  target, a camera with a projection of its own, a pass that draws meshes with instances); no
  format changes; nothing an exported game uses.

  **Verify.** The pictures and the table of numbers in `target/3d-study/` and a short report;
  the kept pictures and every test unchanged with the switch off. **Stop here for the user.**

- [ ] The scene: a camera, a depth buffer, still things drawn live — `feature/3d-scene`

  **Goal.** Buildings, props, trees, scatter and items on the ground are meshes in one scene; what
  stands in front of what is the depth buffer's answer.

  **Design.**
  - `crates/gfx`: depth targets, mesh buffers kept on the card, instanced drawing (trees,
    scatter, fences), culling by the view's rectangle.
  - The engine's scene pass replaces the pictures of still models: no pose, no page, no density
    step for them; zooming draws the same meshes.
  - What the depth order did by hand goes through depth: joined buildings (`Model::occluder`,
    `shadowless`), props behind walls, `PropDef.picture_offset`'s order.
  - Roofs and walls that fade or are cut away when the hero is inside or behind
    (`iso::hides`, the fade): by clip planes or a fade value in the shader, looking as today.
  - Flat pictures (picture props, decorations, held things that stayed pictures) as upright
    cards in the same scene, writing depth, so nothing is sorted apart.
  - Lit windows, the light map and the weather keep working over the new pass.

  **Engine.** `crates/gfx` (depth, meshes, instances), `render/mod.rs`, `render/model.rs` (still
  models), `render/iso.rs` (order, hiding), `building.rs`, the editor's map view (`scene.rs`).

  **Verify.** The kept pictures looked at old, new and difference before each is blessed; the
  smoke run; frame times as in the study; the editor's map view, its picking and its tools.

- [ ] Figures: skinning on the card — `feature/3d-figures` (takes the backlog's *Skinning on the GPU*)

  **Goal.** Characters, monsters and what they wear and hold are skinned meshes in the scene; the
  pose cache is gone.

  **Design.** Bones as a buffer per figure, skinning in the vertex shader, gear and held items
  attached to their bones; colour features (`recolor.rs`) as today's 32-colour texture per
  figure; the hit flash, fading and tints as shader values; thumbnails, the bestiary, the
  character workshop and `model_sheet` render through the same pass into a picture. WebGL2's
  limits on bones per draw are read first.

  **Engine.** `render/model.rs`, `render/character.rs`, `crates/gfx/src/models.rs`,
  `thumbs.rs`, the examples `model_sheet` / `model_check`.

  **Verify.** The contact sheets of every kit figure before and after; a fight with many
  figures timed; memory without the atlas pages.

- [ ] The ground as a mesh — `feature/3d-ground`

  **Goal.** The ground, its blended edges, water and the round shapes of *Round ground* are part
  of the scene and receive shadows.

  **Design.** `render/ground.rs`'s materials and edge blending on a mesh by chunk (the map's
  `GroundChunk`s), receiving the shadow map; water, shore and fish (`fish.rs`) over it; the
  fight's tile marks, zones, paths and the editor's overlays drawn on the ground with depth so
  a wall hides them where it should. Height stays flat: hills and bridges are not part of this
  release (note what the mesh would need for them).

  **Engine.** `render/ground.rs`, `fish.rs`, the overlays in the runtime and the map view.

  **Verify.** The kept pictures; the pond, the shore and a fight's marks by day and night.

- [ ] The sun, shadows and lights — `feature/3d-light`

  **Goal.** Shadows follow the time of day and fall on everything; lamps light what stands near
  them.

  **Design.**
  - **The sun:** direction and height from the hour and the map's lighting (outdoors: east in
    the morning, high at noon, west in the evening, long shadows at the ends of the day, none
    at night but the moon's faint one); indoor and dungeon maps a fixed light; a map's setting
    switches the moving sun off, a project's the shadows' softness.
  - **One shadow map** fitted to the view, soft edges, drawn only when something moved or the
    sun stepped; the sheared shadows (`SHADOW_SHEAR`, `draw_prop_shadow`, `contact_shadow`)
    leave. Flat cards cast their picture's shape.
  - **The models' own light follows the sun** (it was baked from the north-west): the cel
    shader takes the sun's direction, so the lit side and the shadow agree.
  - **Lamps and torches:** the light map's circles become lights in the scene's shader within
    a budget per screen (the nearest count; the rest stay circles); no shadows from them in
    this release.
  - **The web game:** shadows are a quality step it may drop (decided by the study's numbers);
    the player's Options get the step.

  **Engine.** `render/lighting.rs`, the scene's shaders, `MapLighting` (new fields with
  defaults), the Options menu, `status` fields for the sun and the shadow step.

  **Example.** The village from dawn to night in the manual's pictures.

  **Verify.** Pictures at 7, 12, 18 o'clock and by night, inside the house and in the mine;
  the kept pictures at their fixed clock; frame times with every step of the quality setting.

- [ ] The old drawing leaves — `feature/3d-cleanup`

  **Goal.** One way of drawing is left, described and measured.

  **Design.** Removed: the pose cache and its pages (`pose_px`, `PX_STEPS`, the page budget and
  its setting), the depth sort and its special cases, the sheared shadows, the switch between
  the renderers; what only they used in `crates/gfx`. Listed for the user before removal, as in
  *The Studio*'s part 11: anything a creator can see or set (a setting, a field of a definition
  that only the old drawing read). `Documentation/architecture.md` (the renderer's sections
  written again), the workspace map, the manual's pictures retaken, CLAUDE.md's notes on poses
  and pages, the perf notes with new numbers.

  **Verify.** Every kept picture blessed after being looked at; the whole gate; the smoke run of
  the packages on their platforms when the release is cut; the stress project's frame times
  beside 0.38's.

## 0.40.0 — Finer shapes

Round buildings, more builds for the kit's figures (the user's request of 2026-12-04), and the
engine becomes mouse and keyboard only (the user's requests of 2026-12-01). *Finer figures and better shading*, planned here first, is part of *A new look*
(0.37.0).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] Round buildings: towers and round rooms — `feature/round-buildings`

  **Goal.** A creator builds a round tower, sees it from outside with a cone roof and walks
  around inside its round room.

  **After *In three dimensions* (0.39.0).** The item was written for the renderer of pictures;
  read it again when it starts: with the world as a 3D scene the round wall, the cone roof and
  the cut-away are meshes and the depth buffer's work, and what *Engine* names below is smaller.

  **Design.**
  - **A look study first:** one tower outside (round wall, cone roof, a door, two windows) and
    its interior (a round room with a curved wall that is cut away in front of the hero), as
    pictures in the village, before anything else is built.
  - **Outside:** a building's footprint may be round or an ellipse (`BuildingShape`: a shape
    beside its rectangle; walls as a ring of segments, a cone or dome roof, openings placed by
    angle); its collision is the round footprint; lit windows, the fade when the hero is behind
    it and doors work as for box buildings.
  - **Inside:** curved interior walls (block walls are squares on the tile grid today): a wall
    drawn along a curve with the room's material, cut away like straight walls, with windows and
    torches put on it; the floor painted with *Round ground*'s tools.
  - **Other round things** fall out of it or are noted for later: a round well house, a
    lighthouse, an arena; round stairs are not part of it.

  **Engine.** `building.rs` (shape, mesh, openings, sight and hiding), collision and the occupancy
  grid for a round footprint, the interior walls' drawing and cut-away (`iso::hides`), the Build
  tool. Formats: new fields with defaults; decide with the user when the item starts whether
  curved interior walls are a new prop kind or a property of block walls.

  **Example.** A wizard's tower at the village's edge with two round floors.

  **Verify.** Pictures of the tower from outside by day and night and of both floors inside with
  the hero in front of and behind the wall; collision walked around the tower by autoplay; the
  kept pictures of box buildings unchanged.

- [ ] Body types: more builds for the kit's figures — `feature/body-types`

  **Decided (the user, 2026-12-04).** "The current body is a bit slim for paladins, fighters,
  and other martial classes. We should introduce additional body types for the player to choose."

  **Goal.** In the character creator the player picks a build for the hero beside race and sex,
  and a fighter or a paladin can look like one: broad shoulders, a deep chest, strong arms and
  legs. Creators give their villagers, guards and smiths a build the same way.

  **Design.**
  - **A look study first:** the human hero and heroine in three builds (the one of today, an
    athletic one, a broad heavy one) in plain clothes and in plate, standing in the village and
    in a fight beside each other, with a dwarf and an elf as the extremes; the user picks the
    builds and their names before the kit is rebuilt. Proposed: *slender* (today's), *athletic*,
    *broad*; a fourth (*stout*: a round belly, for innkeepers and merchants) if the study shows
    it reads at 80 pixels.
  - **Builds are the kit's, not a stretched model:** `scripts/art/kit` builds each race and sex
    in each build (`figure.py`: widths of the shoulders, chest, waist, hips, limbs and neck by
    build; height stays the race's), on the same skeleton with the shared clips fitted as today
    (`shared_clips`). Decide after *In three dimensions* (0.39.0) whether a build may instead be
    the same mesh with scaled bones once figures are skinned on the card: cheaper, and gear fits
    by itself, but the kit's sculpted shapes are lost; the study shows both for one figure.
  - **Gear fits every build:** outfits, armour, cloaks, belts and backpacks are built per build
    (`gear.py`; a piece's `fits` already names its bodies), hair, beards and hats stay one per
    head. The number of built pieces is counted before the rebuild (races x sexes x builds x
    outfits) and the library's size said; the build runs with at most four Blender workers
    (the machine's rule).
  - **The creator:** the look step offers the builds of the chosen race and sex by name (a
    race's `bodies` per sex hold several today already; a build needs a name the player reads,
    translated) and suggests one for the chosen class (a class may name its usual build; the
    player is free to change it). A saved hero keeps its body; today's saves keep today's.
  - **Rules:** a build is a look only: no ability scores, size or speed follow from it.
  - **Creators:** a character's form offers the builds its model's race has; the character
    workshop's presets come in each build.

  **Engine.** Content first (the kit's scripts, the starter library's models, the races'
  `bodies`). Likely additions, to confirm when the item starts: a name for a body shown to the
  player (`ModelDef` or the race's list), a class's suggested build (`ClassDef`), and the
  creator's row for it; new fields with defaults.

  **Example.** The example's guards and the smith in the broad build, the innkeeper stout if that
  build is made; the hero's default stays today's.

  **Verify.** Contact sheets of every race, sex and build in plain clothes and in the heaviest
  armour (no body showing through gear, hands on weapons, the shared clips without stretched
  limbs); the creator walked through by autoplay for each build with its picture; a fight with
  mixed builds; a 0.38 save loads with its hero unchanged; the library's size before and after.

- [ ] Mouse and keyboard only: controllers leave — `feature/no-controllers`

  **Decided (the user, 2026-12-01).** As a CRPG engine R(ust)PG2D is played with mouse and
  keyboard only from now on. Every piece of code written for controllers is removed completely;
  the plans for touch controls and for publishing on phones are dropped (*Shipping*, 0.42.0).

  **Goal.** No controller code, settings, texts or documentation left; nothing that pretends a
  gamepad works.

  **Design.**
  - **Out of the engine:** the `gilrs` dependency (and the `libudev` it needs on Linux: the
    packages' and CI's lists, the Flatpak's and AppImage's libraries), the web game's Gamepad
    API (`gfx/src/web.rs`, the `web-sys` features), the gamepad's part of `runtime/input.rs`
    (buttons, sticks, the mapping of actions to buttons), button glyphs (`runtime/glyphs.rs`),
    the controller rows of Options › Controls and their settings (`settings.rs`), the cursor
    moved by a stick, vibration if any, and what menus, the action bar, the creator, the text
    box, skills and minigames do for a pad only.
  - **Out of the content and the API:** script functions, event conditions and plugin parameters
    that name a gamepad or a button (a removed script function goes into `script_api::REMOVED`
    with its keyboard replacement, so a script that calls it is told what to use); dialog codes
    that show a button's glyph show the key's instead.
  - **Touch:** the platform layer's touch events have no reader after this; they are removed with
    it unless something of the mouse path uses them.
  - **Texts:** the nine language files lose the controller lines; the manual (`15-players-guide.md`,
    `09-gameplay.md`, `14-publishing.md`, `06-characters.md`, `07-events.md`, `08-scripting.md`,
    `17-testing.md`), the README and the autoplay reference lose every mention; autoplay's pad
    commands go.
  - **Settings and saves:** old settings files with controller entries load (the entries are
    ignored and not written again).
  - **Said plainly:** the manual's publishing chapter and the README say mouse and keyboard only.
    Consoles are not supported, and the Steam Deck counts as one (the user, 2026-12-01): a game
    made with R(ust)PG2D is not offered as a controller or Deck game, and *Steamworks* (0.42.0)
    sets nothing up for it.

  **Engine.** A removal across `runtime/input.rs`, `settings.rs`, `glyphs.rs`, `menu.rs`,
  `actionbar.rs`, `creator.rs`, `input_box.rs`, `skills.rs`, `minigame.rs`, `sys.rs`,
  `crates/gfx` (web), `crates/game`, `editor-core/src/package.rs`, `xtask`'s packaging, the
  workflows' package lists.

  **Verify.** `grep -ri gamepad\|gilrs\|controller` finds nothing but unrelated words; the
  packages no longer carry or ask for libudev (the AppImage in `debian:bookworm-slim`, the
  Flatpak); every control still works by mouse and keyboard (the smoke run, the autoplay runs of
  menus, a fight, the creator, a minigame); Options › Controls has no empty section; a 0.36
  settings file with pad entries loads.

## 0.41.0 — Learning

A way in for new creators: tutorials and small games to learn from (moved from 0.35.0 on
2026-11-23, behind *The Studio* on 2026-11-26, so that they teach the new editor, behind
*A world to explore* on 2026-12-01 and behind *Finer shapes* the same day).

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

## 0.42.0 — Shipping

Steam, signed downloads and a web game that starts sooner (called *Everywhere* until 2026-12-01:
touch controls, phones in the browser and Android were dropped then, the user's decision: the
engine is mouse and keyboard only).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] The web game's download size — `feature/web-download-size` (moved from the backlog)

  **Goal.** A web export starts sooner.

  **Design.** Today `data.pack` is fetched whole before the game starts, and the 3D models are
  the larger part of it.
  - Models become separate files, fetched on map enter (the player's model and those of the
    map's characters) and when a character first needs one (the game loads models on demand
    since 0.36.2).
  - `data.pack` keeps everything else and shows its download progress.
  - Desktop stays as it is.

  **Engine.** `sys.rs` (web), the web files of the export (`web/`), `release::export_web`, model
  loading in `render/model.rs`.

  **Verify.** Headless Brave: start, walk, talk; the start download size measured before and
  after.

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
    Windows, macOS, web;
  - performance on big maps;
  - the manual read through, with every screenshot current;
  - the problems list empty for the example and the samples.

  Release candidates (`1.0.0-rc.N`) follow until nothing blocks; then 1.0.0.

  **Engine.** Fixes only.

  **Verify.** The checklist above, recorded in the release pull request.

## Backlog (unscheduled ideas)

- **The rest of the new look** (set aside on 2026-12-01 after the look study, until their source
  and cost are settled; the voxel and pixel art stays as placeholders meanwhile): realistic
  characters, people and creatures (Meshy figures fit the genre: about 10,000 credits for the
  cast, worn equipment needs fitted pieces, colours need masks; no realistic openly licensed
  cast was found); models for held and worn items (about 6,000 credits); props (about 2,200);
  painted icons (600 to 3,600) and effects (up to 720); and then what leaves with the pixel look (the
  32-colour reduction, the voxel kit, the pixel editor, the pixel font and skin), listed for
  the user's OK first. Ways to bring the cost down: the example's cast first, one model per
  creature family, fewer items that show.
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
- **Airships and flying mounts** over the world map (0.38.0's *A world map and travel* has mounts,
  boats and ships); a world-map mode with a smaller character walking it at a different scale.
- **An assistant inside the editor** (left out of 0.36): a chat panel that works on the project
  through the agent tools. Needs a decision on whose account and key it uses; the agent server
  for outside agents exists.
- **Linked structures** (left out of 0.36): placed copies of a structure that follow when the
  structure changes. Structures are stamps today; this needs the map to remember what was placed.
- **Consoles:** need publisher programmes; not planned.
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
- **The example's tavern** (content, found while 0.36.1 was finished): its two floors don't line
  up (the stairs up stand at the ground floor's north wall, 14,2-14,3, the stairwell down on
  `tavern_upper` at 14,11 near its south side): moving the stairwell means moving its portal and
  spawn.
