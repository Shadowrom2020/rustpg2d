# CLAUDE.md

Instructions for Claude Code sessions on **R(ust)PG**, an isometric RPG engine with an editor
(Rust; wgpu, winit and egui; Linux, Windows and macOS: desktop only since 0.41, the web game left on 2026-12-10). The shared rules for everyone — branching concept, checks
before merging, commit messages — are in AGENTS.md and apply in full:

@AGENTS.md

Reference read when it is needed (the rules below stay here):

| File | Holds |
|---|---|
| `Documentation/dev/editor-script.md` | Every word of the editor's script (`RUSTPG_STUDIO_SCRIPT`) and what its `status` prints (test `every_script_word_is_in_the_reference`) |
| `Documentation/dev/workspace-map.md` | The crates and their modules: what lives where (test `the_workspace_map_names_real_files`) |
| `Documentation/dev/game-autoplay.md` | The game's autoplay commands and `status` fields as sessions use them (the manual's `17-testing.md` is complete: test `autoplay_docs_are_complete`) |
| `Documentation/dev/test-coverage.md` | The coverage map of the tests by names: which files each kind of test reaches and what nothing names (`scripts/coverage/map.py` makes its tables again) |
| `Documentation/architecture.md` | How the pieces work together, decisions, known gaps (test `the_architecture_names_real_things`: every file, type and function it names exists) |
| `Documentation/dev/measurements.md` | The latest measured numbers of each kind (loading, frames, memory, builds), with date and how taken; a new one replaces the old one there |
| `Documentation/manual/` | What creators and players see |

## The editor

The editor is the package and binary `rustpg-editor` (folder `crates/studio`, an eframe window:
egui on wgpu) over `crates/editor-core` (its logic). How it is built, driven and tested:

- **The editor's logic is `crates/editor-core`** (no UI, no window needed), with its tests. Its
  agent server runs without a window:
  `target/debug/rustpg-editor --headless [<project>] --mcp PORT [--seconds N]` (set
  `RUSTPG_FOLDER_PROJECTS=1 RUSTPG_REPO=0` and the scratch `RUSTPG_EDITOR_CONFIG` /
  `RUSTPG_LIBRARY` for tests; without a project it starts with none open and the tool
  `create_project` makes one, which the window too adopts: `McpState.made`), driven by `target/debug/examples/mcp_smoke PORT headless` or any
  MCP client. `target/debug/examples/mcp_build WORK [PORT]` (`crates/studio/examples/mcp_build.rs`,
  in the smoke run) is an agent's whole job: it makes a scratch library (the starter installed) and
  home under WORK, starts that server without a project, makes the empty project WORK/game with
  `create_project`, builds *Lantern Glen*
  with the tools only (two maps joined, library assets, a chest with states, an item, a character
  with a dialog and choice, a two-step quest, a script on an event, German), checks it, pictures
  both maps and plays it through with `play_test` (`WORK/glen.png`, `grove.png`, `play-end.png`);
  PASS / FAIL lines like `mcp_smoke`; with `walk` after the port it then walks `mcp_smoke`'s tools on that game (the smoke run's way). Without a window it asks for a graphics device of its own (`gfx::init_headless`; a
  software renderer only with `RUSTPG_ALLOW_SOFTWARE=1`): with one `screenshot_map`,
  `model_sheet` and `model_check` work, without one they say so (`editor_state`: `Pictures:
  drawn|none`); the window's agent server is the script word `agents start PORT`. Every command
  of the registry needs its line in `mcp/coverage.rs` (`TOOLS` / `NOT_FOR_AGENTS`) and in
  `tests/every_command.rs` (`UNDONE`, `UNCHANGED` or `NOT_RUN`), or those tests fail. Started in the repository's root without `RUSTPG_REPO=0` it is in repository mode:
  `--headless example_project` edits the real example and `library_send` the real starter
  library (see *Example content*).
- **The window is `crates/studio`** (binary `rustpg-editor`): the shell (`shell.rs`: the window, its dock
  and tabs; `menus.rs`, `palette.rs`, `leaving.rs`, `layouts.rs` are more of `impl Shell`; `browser.rs`, `overview.rs`, `homepage.rs`,
  `problemspage.rs`, `historypage.rs`, `kindpage.rs`, `settingspage.rs`, `definitionpage.rs` are pages as `impl Viewer`) and the game in
  a tab (`play.rs`). Definitions have forms made from the field schema (the folder `form/` over
  `editor-core/src/schema.rs`); pictures of assets are the engine's own textures shown by egui
  (`thumbs.rs`: `Thumbs::of(kind, id)`, `texture`, `figure`; ask through `thumbs::boxed` so only
  what is on screen is fetched); `Tab::Kind` (script `tab kind:item`) is everything of a kind
  as cards or a list. A map is a tab (the folder `mapview/`: `MapView` per map with camera, tool,
  selection in `mod.rs`, its input, drawing, Outliner, Inspector and panels in a file each; `scene.rs` draws it with the engine's renderer into a `gfx::Screen`, the Outliner
  and the Inspector's form beside it); a placed thing's Inspector shows its definition's events read only under its own (`sheet::set_inherited`), each with *Try it* (`clickon Try it #K`: the placed ones first, then the definition's); a prop's or a character's own tab has *Try it* too (`clickon Try it`: the event played for a placed one, `Workspace::placed_one`, start map first; placed nowhere: for a stand-in beside the hero on the start map, `Workspace::start_tile`, `Game::add_stand_in`, in that game alone); what changes a map is in `editor-core/src/mapedit.rs` (also `create_map` / `resize_map` / `delete_map`: commands `map.new NAME [W H] [GROUND]`, `map.resize W H` (on a structure's map `@structure:ID` it resizes the structure), `map.delete_map NAME [force]` (a whole map: never the start map, one led to or named only with `force`; one step of the history, `Extra::Written` writing the file back on undo, a copy in `editor/backup/<time>/maps/`; `map.delete` deletes placed things); `new map` opens *New…* on a map).
  The window is driven by `RUSTPG_STUDIO_SCRIPT` (real clicks, keys and typing, controls by
  name, the map view by tiles, every page's and workshop's words, the `status` lines): every
  word is in **`Documentation/dev/editor-script.md`** (a test fails when `run_script` knows a word
  it lacks). Form behaviour is tested in the files of `form/` (`ui_tests`, their harnesses in `form/tests.rs`: egui_kittest clicks and types
  through AccessKit; every control must have a name, so pass a row's label id on with
  `labelled_by`).
- **The field schema** (`crates/editor-core/src/schema.rs`): shapes come from the engine's types
  (feature `schema` of the engine: every serde type also derives `schemars::JsonSchema` through
  `#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]`; give a new serde type that
  line too, a type with a hand-written serde impl gets its schema in `engine/src/schema.rs`).
  Doc comments on fields and variants are the forms' help texts: write them so a creator can
  read them. The editor's tables are in `schema.rs`: `LABELS`, `SECTIONS` (a new field of a
  definition needs its section: test `every_field_has_its_section`), `REFERENCES` (a new field
  holding an id: test `references_agree_with_renames` prints the line to add; it must also be
  followed in the engine's `refactor.rs`, or go to `NOT_FOLLOWED`), `FILES` (the fields that name a file of the project: a form puts *Browse…* beside them), `NAMES` (flags, variables, script
  functions… offered where typed; a field naming a flag or variable must be there: the Flags and
  variables page and its rename find them through it), `PAGES` (the settings' pages: a new field of `ProjectConfig`
  needs its page, test `every_setting_is_on_one_page`), `UNITS` (a number's unit and range: test
  `units_are_on_number_fields`), `CHOSEN_NAMES` (names only chosen from what the project has: a
  recipe's tools, `Gather.tool`, `ItemDef.wear`), `LEFT_OUT_DEFAULTS` (defaults schemars doesn't
  write). Hand-made editors plug into the form by type (`form::body`: `StatBlock` = `statblock.rs`)
  or by field (`hand_made` in `form/rows.rs`: `ClassDef.levels` = `classlevels.rs`). `schema::describe` /
  `holds` feed the agents' `fields` tool and `def_template`, and `schema::reference_markdown` the
  manual's `21-field-reference.md`: after a schema change `RUSTPG_BLESS=1 cargo test -p
  rustpg-editor-core reference_chapter` writes it again (test `reference_chapter_is_the_schema`).
- **The engine draws through `crates/gfx`** (wgpu, winit, kira), which keeps macroquad's drawing
  names: `use gfx::prelude::*` where `macroquad::prelude` was. Shaders are WGSL files, `render/shaders/*.wgsl`
  (`gfx::material`). The game is drawn into a picture (`gfx::Screen`); `gfx::with_screen` draws
  it into any view with its own input, `gfx::init_headless` / `gfx::window::run_headless` draw
  without a window (tests, `model_sheet`).
- **How the editor came to be:** the rewrite *0.36.0 — The Studio* (merged on 2026-11-30 from the
  long-lived branch `feature/studio`, pull request #356). What was decided while building it, and
  what is still open, is in `Documentation/architecture.md` (§5, *Known gaps* in §8); the part by
  part notes are in git history (`ROADMAP.md` before its clean-up of 2026-11-30). Its recipes are
  in the *Coding guide* below.
- **Checks that draw:** `cargo test` runs `crates/engine/tests/play/headless.rs` (the example's house
  off screen against `tests/golden/house.png`; `RUSTPG_BLESS=1` rewrites the picture, look at
  it first), the map view's picture of the house against `crates/studio/tests/golden/map_house.png`
  (`mapview::ui_tests::the_canvas_draws_the_house_as_the_kept_picture`), the editor's main screens
  against `crates/studio/tests/golden/screen_*.png` (`studio/src/snapshots.rs`: the real `Shell::ui`
  in an `egui_kittest` harness, drawn by egui's renderer on the engine's device, 1280 x 800 at scale
  1; the home screen, Overview dark and light, an item's tab, the items' cards, Rules, Library,
  Problems, History, a script, the house's map tab; a new screen = a `compare(&mut h, NAME, …)`
  there) and the dialog box of `dialogpreview::tests` (`RUSTPG_DIALOG_SHOT=FILE` writes its
  picture); each is skipped without a graphics adapter unless `RUSTPG_GPU_TESTS=1`. The studio's
  pictures go through `studio/src/golden.rs`: a pixel differs when a channel is off by more than the
  tolerance, a picture fails above a share of such pixels (the editor's own screens 16 / 0.05 %, with
  the engine's drawing in them 24 / 0.1 %, the items' cards 24 / 1.5 %, the canvas alone 24 / 0.5 %:
  one set passes on NVIDIA and on lavapipe, measured 2026-12-03: byte for byte on the card that wrote
  them, at most 0.58 % on lavapipe (the item icons' nearest-filtered edges; 0.71 % on CI's Ubuntu 22.04 on 2026-11-30 and 1.008 % on 2026-12-18),
  0 % of the editor's own screens); the game's `house.png` is compared by parts
  (`engine/tests/play/headless.rs` `PARTS`: the HUD's parts 0.5 %, the hero 1 %, the minimap 5 %); every
  comparison prints `[golden] NAME: …` (`--nocapture`); a failure writes `NAME.new.png` and
  `NAME.diff.png` (red = differs) beside the kept one (git-ignored) and names them;
  `RUSTPG_BLESS=1` rewrites them all (look at each before committing). Nothing in them may change
  between runs: no real paths (`shell::name_place` says a scratch folder by a fixed name), no clocks
  (the harness's steps; gfx's clock a fixed step), fps said as 60, the editor's version covered
  (`Harness::mask`, magenta). Lavapipe without installing it: the test binary in a container
  (`archlinux` + `vulkan-swrast`, or `ubuntu:22.04` + `mesa-vulkan-drivers` as CI) with
  `RUSTPG_ALLOW_SOFTWARE=1 RUSTPG_GPU_TESTS=1`. Comparing with 0.35: `scripts/studio/shots.sh GAME OUT` with both runners, then
  `scripts/studio/compare.py BASE NEW SHEET.png` (`RUSTPG_FIXED_STEP` makes the frames equal;
  the 0.35 runner needs a macroquad patched for it, see `Documentation/architecture.md` §7).
- **Environment:** `RUSTPG_ALLOW_SOFTWARE=1` lets the game draw on a software renderer (Xvfb,
  containers); `RUSTPG_GFX_INFO=1` prints the adapter; `RUSTPG_PERF=1` prints the loading report and a frame's time by system as `[perf]` lines (game, editor, Play tab; `engine/src/perf.rs`, the manual's `17-testing.md`), `scripts/perf/measure.sh PROJECT OUT.md` takes the numbers the same way each time and `scripts/perf/stress.py WORK` makes the big project to take them on; `RUSTPG_VSYNC=0`; `RUSTPG_LOG=0|PATH` (the game's log, by default `log.txt` beside its saves: `<project>/saves/`, so the real `example_project` gets one there; a `.rpgproject`'s play-tests save and log outside the file, in `<data>/rustpg/games/<project id>/saves`, `playsaves.rs`); `RUSTPG_MODELS=all` makes the editor load every 3D model when it opens a project (as before 0.42; by default a model is loaded when first shown);
  `RUSTPG_WAYLAND=1` (windows are X11 by default on Linux);
  `RUSTPG_OFFSCREEN=WxH` draws scripted runs of the game and of the editor (0.45, `studio/src/offscreen.rs`) without any window:
  use it for every run that needs no real one; `RUSTPG_STRICT_SAVES=1` refuses a save with a field nothing reads (on in the play
  tests, unit tests and the smoke run).

## Working with the user

- **Content first.** Every request (features, fixes, editor workflows) is solved with the
  engine's own tools: event triggers, conditions and actions, Rhai scripts, definitions (items,
  props with states, characters, skills / spells with a *Script* effect, recipes, quests,
  achievements, shops, loot), zones, structures, materials, decorations and scatter sets, art and sounds. The result goes into
  the starter asset library, and into the example project when it should be seen in play (see
  *Content route* below). **Before changing Rust code (`crates/`), stop and ask the user**: say
  what the content route can't do and propose the smallest generic engine addition (a script
  function, an action / condition, a definition field) on which the feature is then built as
  content. This holds for fixes too: a broken quest is content; an engine bug is a proposal.
  Library or example data that is plainly wrong is fixed as content without asking.
- The user asks for features in one or two sentences and expects them **working in the
  running binaries**, not just compiling. Verify every feature end to end (scripted runs +
  screenshots, see *Verification*) and report what was tested; say plainly what wasn't.
- Pick sensible defaults instead of asking (Rust changes excepted, see *Content first*), and
  mention them in the summary. Ask only when a
  decision really is the user's (e.g. which of two incompatible behaviours they want).
- **Branches:** follow AGENTS.md (`master` is the only long-lived branch and holds what was
  playtested; a version's features are collected on `develop`). Before any
  change: `git branch --show-current` and `git status`. Work on `feature/<name>` or
  `bugfix/<name>` created from an up-to-date `develop` (none yet: create it from `master` and push
  it); never commit to `master` or `develop` directly — `master` is
  protected on GitHub, so pushes to it are refused and it takes pull requests only. The
  user also commits and opens pull requests themselves, so fetch first and expect branches to
  have moved.
- **Commit, push, open / merge pull requests only when asked.** "Merge" (a feature or fix) = run
  the checks of *Verification* locally (CI does not run for it), `git checkout develop && git merge
  --no-ff <branch> && git push`, delete the branch. `develop` itself goes into `master` only when
  the user has playtested it and says so: `gh pr create --base master --head develop`, wait for CI
  (a background loop over `gh pr view --json statusCheckRollup`: `gh pr checks --watch` returns at
  once while no check is registered), `gh pr merge --merge`, then
  `git checkout master && git pull`. A release = `release/X.Y.Z` from `master` (SemVer: MINOR for
  features, PATCH for fixes) with the version bump + dated CHANGELOG section, PR into `master`,
  merge; the Release workflow tags and publishes the AppImage / Flatpak / Windows / macOS
  downloads. Nothing is merged back. Never tag by hand.
- The user's own data must not be changed without a backup: their projects (e.g. `~/Test`),
  released games (`~/releases`), the asset library (`~/.local/share/rustpg/library`, and `~/.local/share/rustpg2d/library` it was copied from) and
  `example_project/saves/`. Test on copies in the session scratchpad instead.
- `ROADMAP.md` holds the planned releases and their work items with design notes. When the
  user asks for the next feature or names a roadmap item, start from its block, follow *How to
  work from this roadmap* there and keep the item's status up to date.
- **Documentation:** `README.md` is the landing page (pitch, screenshots, highlights, download,
  build); the **Creator's Manual** (`Documentation/manual/`, one chapter per area, index in its
  `README.md`) describes every user-visible feature and how to use it: keep it up to date with
  every change creators or players see (controls in `15-players-guide.md`, editor tools and forms
  in their chapters, game systems in `09-gameplay.md`). Add a README highlight only for notable
  features. Keep the manual's `08-scripting.md` current with every script API change (tests fail
  when an engine script function is missing there or in the `API` table of
  `engine/src/script_api.rs`, and its code
  examples must compile), `07-events.md` with every event, condition and action,
  `13-ai-agents.md` with every agent server tool (a test) and `17-testing.md` with every
  autoplay command (a test); `Documentation/dev/editor-script.md` with every word of the editor's
  script (a test). `Documentation/architecture.md` and the references in `Documentation/dev/` are the only
  documents outside the manual (for developers of the engine and the editor).
  Screenshots live in `Documentation/images/` as lossless WebP (taken with autoplay / editor
  scripts on a scratch copy of the example).

## Workspace map

What lives where (every crate and module, with the functions to start from) is
**`Documentation/dev/workspace-map.md`**; `Documentation/architecture.md` explains how the
pieces work together (the runtime's frame, the data model, formats and compatibility rules,
caveats). Keep both current when the code's layout or its architecture changes (a new module: its
line in the map; the tests `the_workspace_map_names_real_files` and `the_architecture_names_real_things` fail when what they
name is gone). Write in the architecture document what is true today, in place of what was: history belongs in git and the CHANGELOG. The crates: `crates/engine` (the game and everything shared), `crates/gfx` (the platform
layer), `crates/content` (what is done to a project's content outside the game: the asset library, packs,
unused assets, exports; the engine must not depend on it), `crates/editor-core` (the editor without its UI, its agent server in `mcp/`),
`crates/studio` (the editor's window, binary `rustpg-editor`), `crates/game` (the game binary and
its autoplay), `crates/packaging`, `crates/checkout` (the example's files that are the starter library's, put in place), `crates/xtask`; content in `assets/starter_library/` and
`example_project/`; the figure kit and rig scripts in `scripts/art/`.

## Coding guide

- Match the surrounding style: long lines (~160 chars) are normal here, `///` doc comments on
  items, short comments that explain *why*. Rust 2021; clippy must pass with `-D warnings`.
- Errors: `anyhow::Result` with `.context(...)` in IO code; the game never panics on bad
  data — say it with `say!(Kind, "…")` (`engine/src/say.rs`; prints `[game] …`, `[events] …` and keeps the line for the Play tab,
  the autoplay's `said` and the game's log; `rustpg_engine::say!` in the other crates, `logging::warn!` in `gfx`) and carry on. Never
  `eprintln!` outside tests (test `every_message_is_said`); work handed to a thread that may say something: `spawn(say::carried(…))`.
- Don't add dependencies without a good reason. The stack: wgpu 30 (the version egui-wgpu uses:
  the editor hands its device to `gfx`), egui / eframe 0.38 (the editor), egui_dock 0.23, egui_kittest 0.38, winit 0.30, kira 0.12 (without its default
  features), fontdue 0.9, glam 0.34 (`scalar-math`: the vertex layout needs unaligned `Vec4`; projections and views
  come from `glam::camera`, a test in `gfx/src/camera.rs` pins their matrices),
  image 0.25 (PNG, JPEG), lewton 0.10, postcard + lz4_flex, ron, rhai, zip 9, png 0.18 (`imageio.rs`); the editor's file dialogs are
  `rfd` 0.18 (`xdg-portal`), as the 0.35 editor's.
- **Compatibility** is not kept until 1.0.0 (the user's decision of 2026-12-01; ROADMAP.md, *Compatibility until
  1.0.0*): build a feature the simplest way; old looks and settings are replaced, older project, map and save files
  may stop loading. What breaks goes on a **Breaking:** line in the CHANGELOG; the fixtures are changed or removed only
  with the user's word. From 1.0.0 on it is a hard rule, with a migration for every format change. The rules below
  cost nothing and are still followed where they do:
  - New variants of `Action`, `TriggerOn`, `Cond`, `ZoneKind`, `OnUnlock` are **appended**
    at the end (map files store variant indices).
  - New fields get `#[serde(default)]` (or `default = "fn"`). New map object fields go in the
    RON `Meta` in `map/io.rs`. The postcard part of a map
    (`Core`: `Ground` / `GroundChunk`, `FileDecor`)
    is stored by position without defaults and is frozen: a new property goes into `Meta`, that of a decoration or a
    ground chunk into its length-prefixed spare block, or the format version is raised.
  - Everything before 0.45.0 is refused with one message (`project::MADE_BEFORE_045`, decided 2026-12-24): `project.ron`
    carries `format` (`project::PROJECT_FORMAT` 2; a lower one or none is older: `project::made_before_045` / `refuse_older`;
    `engine_version` only says who wrote it), saves `SAVE_VERSION` 4, maps `map::io::FORMAT_VERSION` 5, packs `packs::FORMAT` 3,
    `data.pack` and `.rpgproject` the magic `RPGPAK2`; a lower number is refused. There is no
    converter: raise the number when a format breaks, so older files are refused plainly instead of half-read.
  - Save games are `WorldState` RON: every new field needs a serde default. What the hero and a party member both have is a
    `CharacterState` (`character.rs`): `hero: (…)` in the save, a member's `sheet: (…)`.
    Everything else goes into the part it belongs to (`state/parts.rs`: `place`, `clock`, `person`, `party`, `story`, `travel`,
    `maps`, `dice`, `on_screen`), not on `WorldState` itself.
  - `crates/engine/tests/fixtures/` holds the smallest save (`saves/minimal.ron`, every other field defaulted), the
    smoke run's save (`saves/save-current.ron`) and a two-bone model; its README says what each is for. Never edit one
    without the user's word.
- A tile is always 32 world pixels; sizes in code are in world pixels (`Game::u()` = ts/16 scales
  effects), which are no screen pixels: the view's scale follows the window (`render::iso::normal_scale`,
  the player's *View size*). The world is drawn in three dimensions (`render/scene3d/`: figures are live
  poses skinned on the card; the editor's and the tools' pictures of poses are drawn by the same pass,
  `Models::picture`; a prop with `PropDef::shadow` off casts none). Rhai reserves `var`, hence `get_var` / `set_var`.
- Game UI draws with the fonts built into the engine (`fonts::BUILTIN`, 0.37: Latin with every accent, Greek, Cyrillic, general punctuation, the CJK of the runtime's own texts); no emoji and no `∞` / `✔` in `draw_text`. A new Japanese or Chinese runtime text needs `scripts/fonts/build.py` run again (test `the_builtin_fonts_cover_the_runtime_texts`).
  New runtime texts: draw them with the runtime's `draw_text` (`runtime/text.rs`, already imported in
  the runtime files) and add a line to every built-in language file, `engine/lang/de.ron` and the eight others (whole
  English string, `{}` for values; a test fails until each file has it).
  Content that is already translated (dialog lines, names) goes through `text::draw_plain` / `measure_plain`;
  never call `gfx`'s text functions directly in the runtime (they skip the project's fonts). A new HUD / dialog
  drawing function starts with `let _font = text::role(Role::Hud | Role::Dialog);`. Window chrome
  (panels, buttons, tabs, selection, toasts, HUD frame and bars) and window text colours go through
  `runtime/skin.rs` (`skin::panel`, `skin::button_picture` / `button_fill`, `skin::cursor`,
  `skin::normal()` / `dim()` / `highlight()` / `text(kind, builtin)`), never colour literals of their own. ProggyClean is only
  the last resort for a character no font has. Layouts are measured (`measure_plain`, `fit_size`, `fit_plain`): never pad
  with spaces for columns (`text::split_label` splits an old padded line). The editor draws with
  egui's default fonts and no icon font: its controls are words (pictures of assets come from
  `thumbs.rs`). No emoji and no arrows (`→`, `▲`, `✔`) in any string the editor draws: the font
  lacks them and a UI test stops at a missing glyph; text from the manual or the changelog goes
  through `manual::drawable`.
- Borrows in the editor's UI: the dock's tabs are drawn by `Viewer` (`impl egui_dock::TabViewer`
  in `shell.rs`), which borrows the fields of `Shell` it needs one by one, and the pages' and
  workshops' state (`Shell::pages`, a `Pages`) whole; what a tab wants from
  the window (a tab opened, a thing gone to, a command run, a project left) it pushes as an `Ask`,
  which `Shell::ui` handles after the dock is drawn. A page or workshop is a struct with
  `show(&mut self, ui, ws, …)`, `status` and `word` (*Adding something to the editor* below).

- In scripted runs: build first (`cargo build -p rustpg-editor`: the script runs the binary, not the sources); the
  shell is zsh, where a glob that matches nothing (`rm -rf $S/x*`) aborts the whole line; an empty project to test on is
  the script's `project empty $S/p1` (`project new $S/p1` = with a hero and grass, which needs a library with the starter
  set); the 0.35 editor's files are in git history (`git show v0.35.0-alpha.1:crates/editor/src/FILE`).
- Something that changes the project is one step of the history: `ws.begin("What was done")` before changing, or
  `ws.begin_unnamed(..)` inside a function a command may wrap.
- A report on finished work says, in this order: what works now; what was tested and how (test names, what was done in
  the window); what was **not** tested; anything found wrong outside the task. Never "should work". A failed CI job's log:
  `gh api --allow-escape-sequences repos/Shadowrom2020/rustpg2d/actions/jobs/<JOB>/logs`.

### Adding something to the editor: the usual four places

1. **Logic** in `crates/editor-core/src/<area>.rs` as `impl Workspace { pub fn … }`, returning
   `Result<String, String>` (what was done, or why not, in a sentence). A unit test beside it on a
   project made with `crate::files::create_project(&dir)` in `std::env::temp_dir()`.
   A test that writes the editor's settings calls `crate::files::config_dir_here(Some(dir))` first.
2. **UI** in `crates/studio/src/<name>.rs`: a struct with `show(&mut self, ui, ws, …)`,
   `status(&self, ws) -> String` (one line for scripts) and `word(&mut self, ws, args) ->
   Result<(), String>` (the script's words). Copy the shape of `pluginspage.rs` (a block on a
   settings page), `itemshop.rs` (a block at the top of a definition's tab) or `cleanupwin.rs`
   (a window).
3. **Wiring** in `crates/studio/src/shell.rs`: a field of `Pages` in its alphabetical place
   (`Viewer` borrows `Pages` whole: nothing else to add for it; `Shell` and `Viewer` keep only
   what belongs to the window and the editor), and the call where it is shown, as
   `self.pages.<name>` (`Viewer::definition` in `definitionpage.rs` for a definition's tab, `Viewer::settings` in
   `settingspage.rs` for a settings page, `impl TabViewer for Viewer` for a tab of its own). What a tab's UI wants from
   the window goes through the `Ask` enum (handled in `Shell::ui`).
4. **Script word**: `mod <name>;` in its alphabetical place in `crates/studio/src/main.rs`; in
   the page's own file `pub fn script_word(shell: &mut crate::shell::Shell, args: &[String]) ->
   String` (the page's `word` on `shell.pages.<name>`, then its `status`, or `failed: …`); its line
   `("word", Page(|s, _, a| crate::<name>::script_word(s, a))),` in the alphabetical table of
   `crates/studio/src/words.rs` (printed as `[word] …`; a test keeps it in order); and its entry
   in `Documentation/dev/editor-script.md` (`- \`word …\` what it does, what it prints`: a test
   fails without it).

Each of these is a line in a list of a line an entry, kept in alphabetical order, or a file of the
page's own: two branches that each add a page meet only when their names are neighbours.

A **new tab** also needs: a variant of `Tab`, its `title` and `name`, `tab_named`, the list in
`show_tab` (`find_tab_from`), and `help_topic` (which manual chapter F1 opens).

### UI tests

`egui_kittest`, in a `#[cfg(test)] mod ui_tests` at the end of the UI file. The harness draws
a page's `show` and you click by label:

```rust
let mut h = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(|ui, s: &mut State| s.page.show(ui, &mut s.ws), state);
h.run();
h.get_by_label("Add calendar").click();
h.run_steps(3);
assert_eq!(h.state().ws.plugins_status(), "…");
```

- `Workspace::new(dir, editor_core::Gpu::No)`: no graphics device. Anything that needs loaded
  models or textures does nothing there; test that part in the window and say so.
- A file dialog never opens in a test: `crate::pick::answer_next(path)` says what the next one
  answers.
- `get_by_label` panics when two things have the label. Use `query_all_by_label(..).next()` or
  give your control its own name.

### Things that already exist (use them, do not write them again)

| You need | It is |
|---|---|
| A sentence for an event, a condition, an action | `editor_core::events::trigger_summary`, `condition_summary`, `action_summary` |
| The script functions of the project, what a script calls | `rustpg_engine::script_refs`, `ws.refs` (`editor_core::refs::Refs`) |
| A picture of a definition, a texture's frame, a figure in a pose | `crate::thumbs::Thumbs` (`of`, `texture`, `pose`), `crate::charshop::draw_figure` |
| A *Browse…* button | `crate::pick::browse(ui, Key::…, label, title, want, start)` |
| Going to a definition, a map, a place in a script | `Ask::Open(Tab::…)`, `Shell::go_to(&Target)` |
| A pannable, zoomable canvas with cards and lines | `crates/studio/src/worldview.rs` |
| A strip of time with marks, a playhead, play / pause | `crates/studio/src/timeline.rs` |
| What the project doesn't use | `editor_core::cleanup` (`ws.cleanup_find()`) |
| Whether anything is unsaved; saving everything | `Shell::unsaved()`, `Shell::run("file.save_all")` |
| A path shown to the creator (the home folder as `~`), read back from a field | `crate::shell::said_path` (tests' named places, else `editor_core::files::said_path`), `editor_core::files::said_text` (paths inside a message), `editor_core::files::typed_path` |
| Work on a thread beside the window, with its step and *Cancel* / *Stop* | `editor_core::exportjob` (the export), `editor_core::packjob` (packs: on a copy of the library) |
| A picture of a library asset | `Workspace::library_look_of` / `library_look`, `charshop::LibPictures` (a list), `Workspace::library_pictures` (the Library tab) |
| A map changed without the pointer, by words | the `map.*` commands of `editor_core::mapcmds` (`ws.run_line("map.place prop chest 30 40")`) |

### Content route (the default for every feature)

1. **Look up what exists**: the script API (`engine/src/script_api.rs`,
   `Documentation/manual/08-scripting.md`), the event system (`events/mod.rs`: `TriggerOn`, `Cond`,
   `Action::templates()`; `Documentation/manual/07-events.md`), the definition forms, the agent server's
   tools (`Documentation/manual/13-ai-agents.md`).
2. **Build it** on a scratch copy of the example project, then in `example_project/` through the
   editor or its AI agent server (`write_script` + `check_script`, `upsert_def`, `write_asset`,
   `capture_structure`, map and trigger tools). Hang script functions on assets (an item's, prop's
   or character's definition triggers, a skill / spell *Script* effect): the library carries the
   functions an asset needs (`crates/content/src/library.rs`, `Bundle::collect_with_scripts` into
   `scripts/library.rhai`), so a feature travels as assets. Story-specific logic of the example
   (quest steps, dialogs) goes on placed entities, zones and map triggers instead, so the
   definitions stay reusable.
3. **Put it into the starter library** with `library_send {assets, replace: true}`: feature
   assets keep their scripted triggers and functions. `drop_script_triggers: true` is only for
   example assets whose definition triggers run the example's story scripts (see *Example
   content*). Keep `lang/de.ron` complete.
4. **Verify** with autoplay and screenshots like any feature (*Verification*).
5. **Document**: the manual chapter of the area (saying it is library content), CHANGELOG *Unreleased*.

When the user approved an engine change, the addition is generic and small, and the feature
itself is still built as content on top of it. The checklist below is for that case.

### Where a new feature usually has to touch (approved engine changes)

- **New `Action` / `Cond` variant:** `events/mod.rs` (variant at the end, `label()`,
  `templates()`; an action also in `plays_on_title()`, whose match names every one: one the title screen can't play is
  skipped there, and `Documentation/manual/05-database.md` lists those), the action's group in `editor-core/src/events.rs` (`ACTION_GROUPS`: a test fails
  until it is in one) and, when it deserves words of its own, its line in `action_summary` /
  `condition_summary` there (the event sheet's rows), execution in `runtime/execute/` (its name in the group's line of `execute` in `mod.rs`, its arm in the group's file: a test) or `Condition::eval` /
  `runner::conditions_met`; its fields in the event sheet are a form made from the field schema
  (`studio/src/sheet.rs` over `studio/src/form/`: doc comments on the variant's fields are its help, a field
  holding an id needs its line in `schema.rs`'s `REFERENCES`, a flag or variable its line in
  `NAMES`), `refactor.rs` if it references ids, and a Rhai function in `script/` if useful.
- **New script function:** register it in its section's file in `engine/src/script/` and add it to the `API` table in
  `engine/src/script_api.rs` (parameters with their `Arg` kinds, description, `[since "X.Y"]` = the
  release's MAJOR.MINOR and *since X.Y* in its manual row; a renamed one keeps the old name with
  `[deprecated "new(args)"]` and a **Deprecated** manual row, tests check both); a removed function goes into `script_api::REMOVED` (name, release, replacement): the script check and the game's error line then name the replacement — that one table
  drives the editor's completion, the agent server's API resource, renames and the script check
  (id arguments), translation templates (text arguments) and the flag / variable collectors; a
  test fails until `Documentation/manual/08-scripting.md` describes it too. Note `go` and a few other words
  are reserved in Rhai.
- **New definition fields:** `TextureDef`, `ItemDef`, `PropDef`, `CharacterDef` and `MaterialDef`
  implement `Default` by hand (= the serde defaults; the test `defaults_match_the_file_format`
  pins it) and `fresh(id)` (the editor's value for a new one): add the field to both, and literals
  elsewhere use `..Default::default()`. The editor's form is made from the field schema: give
  the field a doc comment (its help), its section in `editor-core/src/schema.rs` (`SECTIONS`: a
  test), a label in `LABELS` when the field's name doesn't say it, and its line in `REFERENCES`
  (an id), `FILES` (a file) or `NAMES` (a flag, a variable) as it holds one. Then renames in
  `refactor.rs`, and dependencies in `refs_of_*` so library export carries what it needs.
- **New screen or window of the game:** one entry of the list in `runtime/screens.rs` (`screens!`, from the topmost
  down: its place is both when it is asked for the keys and what it lies over, a test; time stands under every one): whether it is open, its update, its drawing and layer, whether plugins' keys count, and what it
  holds back (`Rule`: the world, the running event, toasts, the HUD, Esc / M / P). The frame's update, the drawing, `modal`
  and the other questions read that list: no second list is edited (only a window of play, `InPlay`, also has its call in
  `Game::update`, among the others that hand the keys on). Then its lines in `runtime/screens_tests.rs` (how it is
  opened, its place in the orders, its row of the table: the test prints it).
- **New defs file:** `project.rs` (`DEFS`, load, save); in `crates/content/src`: `release.rs` (exported files),
  `library.rs` (`Database` literals).
- **Player-facing text:** run it through `WorldState::expand_text` (`{player}`,
  `{sir|madam}`, `{var}`) like dialogs, choices and quest texts.
- **Example content:** `example_project/` and `assets/starter_library/` are plain
  files (the generator that once wrote them was removed in 0.11.0), and the place where new
  features are built (*Content route*). Edit them with the editor
  and its AI agent server (`Documentation/manual/13-ai-agents.md`) in **repository mode**
  (`editor-core/src/repo_mode.rs`: started from the repository's root, `example_project/` is opened
  as a folder and the starter library is the asset library): `target/debug/rustpg-editor
  --headless example_project --mcp PORT --seconds 3600` from the repository root, or the window
  (`target/debug/rustpg-editor` with `RUSTPG_STUDIO_SCRIPT="agents start PORT; wait 3600; quit"`,
  which also answers map screenshots), plus scratch `RUSTPG_SETTINGS_DIR` /
  `RUSTPG_EDITOR_CONFIG`, and drive it with an MCP client (as `crates/studio/examples/mcp_smoke.rs`
  does). Writes save at once into the real files, so work on a branch. New art / sounds:
  draw or render them (e.g. a Python / PIL script in the scratchpad), then `write_asset` +
  `upsert_def`; new structures: build them on a map, `capture_structure`. Every example asset
  must also be in the starter library, identical (test `starter_library_has_every_example_asset`, `crates/editor-core/tests/content.rs`):
  send new or changed ones with `library_send {assets, replace: true}`, adding
  `drop_script_triggers: true` for assets whose definition triggers run the example's story scripts.
  The models, pictures and sounds both have are in git once, in the library: `example_project/.gitignore` lists them and
  `rustpg_checkout::fill` (`crates/checkout`) puts them into the example as hard links, by itself when the game, the editor, a
  test or a script of `scripts/` starts. After adding, sending or changing such a file: `cargo xtask fill-example --list`, then
  `git add` / `git rm --cached` what it prints (test `the_example_lists_what_it_has_from_the_starter_library`; `git status` doesn't
  show a changed listed file). A file is dropped from the example by taking its line out of the list. Never write *into* a file
  there (PIL's `save`, `open(path, "w")`, `cp` over it): it may be a link, and the library's file would change with it; write
  beside it and rename, or use the editor's tools, which do.
  Library-only assets: open the starter folder itself as a project (`RUSTPG_FOLDER_PROJECTS=1
  rustpg-editor assets/starter_library`, or `--headless assets/starter_library --mcp PORT`). Keep `lang/de.ron` complete and without leftovers
  (`translation_template de`, `write_translation`; tests in `lang.rs`). Existing entities keep
  their uids (saves reference them): add new ones, don't delete and recreate.
- **Testing hooks:** add autoplay commands and editor script words (a line in the tables
  `crates/game/src/words.rs` and `crates/studio/src/words.rs`) and extend `Game::status()` so the
  feature can be verified from a script: a field is a line in `runtime/status.rs`, put beside the
  fields it belongs with (not at the end), its `*_status` function in its system's file, and a
  line of its own in the status paragraph of the manual's `17-testing.md` (a field a line).

## Verification

```sh
cargo build --workspace            # ALWAYS after engine changes: the editor's play-test and
                                   # scripted game runs use target/debug/rustpg-game
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --target x86_64-pc-windows-gnu -p rustpg-game -- -D warnings   # the game for Windows (CI's required job runs it)
cargo test --workspace
cargo build --release --workspace  # keep release binaries current too (export, user runs)
```

**Repository mode:** an editor started with the repository root as its current folder and no
project argument opens the real `example_project/`, and without `RUSTPG_LIBRARY` its library is
the real starter library. Test runs always pass a scratch project and set `RUSTPG_LIBRARY` (or
`RUSTPG_REPO=0`); in repository mode the editor says so when it starts (`[editor] repository
mode: …`).

Use the session scratchpad for everything temporary: run `scripts/fill-example.sh` (git has only a part of the example's
files, a fresh worktree too), copy `example_project` (minus `saves/`) there and test on the copy. Set `RUSTPG_MUTE=1` and `RUSTPG_SETTINGS_DIR=<scratch>/settings` (the game's Options menu saves there), and for the editor
`RUSTPG_EDITOR_CONFIG=<scratch>/cfg RUSTPG_LIBRARY=<scratch>/lib` (project files' working copies then go to
`<scratch>/cfg/work`, their play-tests' saves to `<scratch>/cfg/games/<project id>/saves`). The editor converts a project folder it opens into `<folder>.rpgproject` beside it: fine for a scratch
copy; set `RUSTPG_FOLDER_PROJECTS=1` to work on the folder itself.

- **Smoke run:** `scripts/ci/smoke.sh` (four starts of the game, two of the editor, 15 PASS lines; after `cargo build -p rustpg-game -p rustpg-editor -p xtask`
  and `cargo build -p rustpg-editor --example mcp_build`: `--example` builds
  only the examples, not the binaries) runs the game and the editor on a scratch
  copy of the example project and checks `status` fields (the editor: its agent server without a
  window, a game built from an empty project through it and played (`mcp_build`), and the window
  opening a map); CI runs it under Xvfb on every pull
  request (*Runtime smoke*, on the binaries *Build, lint, test* built with the repository's dev profile and no debug info:
  `CARGO_PROFILE_DEV_DEBUG=0 cargo build --workspace --bins --examples` makes the same ones). `WORK=<dir>` keeps its logs, `PORT=` picks the agent server's port.
- **Game:** `RUSTPG_AUTOPLAY="wait 1; press e; hold right 0.5; status; shot /path/a.png; quit" target/debug/rustpg-game <project> [--no-title] [--map M --spawn S | --pos X,Y]`
  (`--pos` is in pixels: tile × 32 + 16). Every command and `status` field: the manual's
  `Documentation/manual/17-testing.md` (complete: a test), with the notes sessions use most in
  **`Documentation/dev/game-autoplay.md`** (crafted saves with `press f9`, fades, photo mode's folder).
- **Editor:** `RUSTPG_STUDIO_SCRIPT="wait 2; map.open village; status; shot /path/b.png; quit" target/debug/rustpg-editor <project>`
  with the scratch folders above; the script's words (real clicks, typing and keys in the window,
  the map view by tiles, each page's and workshop's words) and the status lines they print are in
  `Documentation/dev/editor-script.md`, and in the table `crates/studio/src/words.rs`; a line
  that is no script word is a command of the editor (`crates/editor-core/src/commands.rs`). Find a
  control's place in a screenshot (crop it with PIL when small). Its agent server: `agents start
  PORT` in the window, `--headless [PROJECT] --mcp PORT` without one; drive it with
  `crates/studio/examples/mcp_smoke.rs` (`mcp_build.rs` builds a game; both share the client
  helpers of `examples/common/mod.rs`) or a small Streamable-HTTP client (POST JSON-RPC with
  `Accept: application/json, text/event-stream`, `initialize` returns `Mcp-Session-Id`,
  `tools/call`; `play_test` opens a game window).
- **Editor UI tests** (part of `cargo test`): `egui_kittest` in a `#[cfg(test)] mod ui_tests` at
  the end of each UI file of `crates/studio/src` (those of `form/` for forms, `sheet.rs`, `pluginspage.rs`,
  `librarypage.rs`…): the harness draws a page's `show` over a `Workspace::new(dir, Gpu::No)` (no
  graphics device: what needs loaded models or textures is tested in the window) and clicks and
  types through egui's AccessKit tree (`get_by_label`, `query_all_by_label`, `type_text`); every
  control has a name (`labelled_by`, or `widget_info` as `Named` in `labels.rs` does), and
  `pick::answer_next` answers a file dialog. Add a test there for new UI behaviour.
- **The release's own packages** are run by CI on Linux and macOS (release pull requests and
  manual runs: *Packages* on Linux, *macOS package*; AGENTS.md)
  with `scripts/ci/package-smoke.sh` (the game's title and a map with its picture, the editor's
  agent server drawing a map off screen and its window opening one). The Windows zip is not (since
  0.42.0 the game and the editor draw with Vulkan only on Windows, and GitHub's Windows runners have
  no Vulkan device): it is run under Proton. By hand only what CI doesn't run: the Windows zip, games exported for
  Windows and macOS (below), the editor's own exports on those platforms, a real graphics card.
  The script runs locally on any package or build: `GAME=… EDITOR=… EXAMPLE=… WORK=<scratch>
  scripts/ci/package-smoke.sh`.
- **Packages a game is exported as** (the Publishing page: `publish appimage|flatpak on`, `publish
  out <scratch>`, `publish go`): the AppImage runs directly, a Flatpak goes into
  `FLATPAK_USER_DIR=<scratch>` with `flatpak install --user --no-deps --bundle` and `flatpak run
  --user --runtime=org.freedesktop.Sdk//25.08 …`; remove the `~/.var/app/<id>` folder a test run
  creates; older distros: the AppImage in `debian:bookworm-slim` via docker with the X11 socket,
  `--ipc=host`, `LIBGL_ALWAYS_SOFTWARE=1`, `--appimage-extract-and-run`.
- **Windows builds:** cross-compile in a throwaway container (`rust:1-bookworm` +
  `gcc-mingw-w64-x86-64` + `rustup target add x86_64-pc-windows-gnu`; scratch `CARGO_HOME` /
  `CARGO_TARGET_DIR`, `--user $(id -u)`), never on the host. Run the exes with Wine and a scratch
  `WINEPREFIX` (or Proton, as the user does); the Windows game draws with Vulkan only (0.42.0: no
  DirectX 12, no OpenGL), through Wine's own Vulkan. (The old hint for Wine's EGL on the NVIDIA GPU,
  `__EGL_VENDOR_LIBRARY_FILENAMES=…50_mesa.json LIBGL_ALWAYS_SOFTWARE=1`, was for the OpenGL path, which is gone.)
  Paths for the game under Wine: `Z:/…` (shots, project folders).
- **macOS:** the universal runner and editor can only be built on a Mac (README, *Building on macOS*);
  the Linux editor finds the runner as `target/release/rustpg-game-macos`, `cargo xtask-dist`
  the pair in `target/macos/` (then sign `dist/macos/R(ust)PG.app` on the Mac with
  `codesign --force --deep --sign -`, as CI does). When the user provides a test Mac
  over SSH (see memory), sync the tree with `rsync` (without `target`, `.git`,
  `example_project/saves`), build there, copy the runner back, export with the Publishing page (`publish macos on; publish go`), copy
  the zip over, unpack with `ditto -xk`, check `codesign --verify --deep --strict` and run
  `<Name>.app/Contents/MacOS/<slug>` with `RUSTPG_AUTOPLAY` (the window shows on the Mac's
  screen; macOS has no `timeout`: `perl -e 'alarm 60; exec {$ARGV[0]} @ARGV' EXE`, the block
  form, or a path with spaces is split). Stop apps you `open`ed with `pkill -f`. The editor runs
  there the same way (`RUSTPG_STUDIO_SCRIPT`, scratch `HOME` / config / library); a scripted run
  never opens a file dialog (`pickanswer PATH` answers the next *Browse…*), but one opened by hand
  is modal on macOS. The test Mac's display is 1080p (no Retina).
- **Windows editor:** like the game (cross-build `-p rustpg-editor -p rustpg-game`, Wine);
  put `rustpg-game-linux` and `rustpg-game-macos` next to the exes for exports.
  Wine ignores `USERPROFILE` (the example copy lands in the scratch prefix's user folder).
- 3D models without a project: `cargo run -p rustpg-engine --example model_sheet -- OUT.png
  MODEL.glb [--clips F.glb] [--shared F.glb] [--stand UNITS] [--part PIECE.glb]… [--template T.glb [--turn DEG]] [--height PX] [--anims walk,idle] [--clip ANIM=CLIP]`
  renders the animations in all four facings as the game draws them (a contact sheet; `--clip` maps
  another animation name to a clip, e.g. a weapon animation).
- Look at screenshots with the Read tool; crop with PIL when details matter. Lighting:
  `RUSTPG_LIGHTMAP_DEBUG=1` draws the raw light map instead of multiplying it.
- Dialog text types out over time: wait ~2.5 s before reading a screenshot, and the first `E`
  only completes the text, the second closes it.

## Pitfalls seen before

- `Game`'s fields are a struct per system, defined in the system's file (`turns::Turns`, `companions::Party`, `screens::Windows`…; the
  list is in `Documentation/dev/workspace-map.md`): a new field goes into its system's struct, on `Game` itself only what is the whole game's.
- `RtEntity`'s parts that only some have (`fighter`, `routine`, `person`, `prop`, `lying`…) are `Rare<T>`: reading one that isn't there gives
  the defaults, writing makes it (on the heap). A loop that writes to every entity each frame asks `get_mut()` first, or every prop gets one.
- Collision and planning read the per-frame occupancy grid (`runtime/occupancy.rs`, rebuilt at
  the start of `update` and when a map is entered): code that pushes an entity or sets
  `body.pos` directly by more than a tile (spawns, teleports, standing up) calls `occupy(i)`;
  steps through `try_move` need nothing.
- Pixel ↔ tile maths goes through `grid.rs` (`feet_tile`, `feet_spot`, `snap_feet`,
  `tiles_of_rect`, `line_tiles`); don't write `/ ts` with a home-made offset.
- In the script API table (`engine/src/script_api.rs`) `Arg::Line` marks a line players read
  (collected for translation, shown translated); `Arg::Text` is any other string (zone, order,
  mood names). Picking the wrong one puts zone names into translation templates or hides dialogs
  from them.

- The editor shares loaded models, item models and texture pictures with its Play tab (`render::shared`, keyed by file stamps): code that
  writes or deletes a project file the game loads calls `rustpg_engine::sys::file_changed(&path)` after the write.
- A game's language, fonts, skin, units, contrast, text size, key bindings, dice and 3D scene are its own (`runtime/look.rs`),
  in the thread's place only while one of its functions runs: a new public function of `Game` that draws, says a text, asks for
  a key or what the last frame drew, or rolls dice begins with `let _in = self.put_in_place();`. A test that calls such things
  from outside holds `let _in = game.put_in_place();`, and seeds with `game.seed(N)` (or `dice::seed` before `Game::new`).
- Only the main thread makes textures (gfx's context is a thread-local there; elsewhere `get_context` panics): work on a
  thread (`render::loading`) makes `Image`s and other CPU data and hands them over; code in `render/model/` asks for a model
  through `Models::get` / `item` (the maps are private to `loading.rs`: in the game a model may not have arrived yet).
- egui refuses textures wider or taller than 2048 px (the pixel editor refuses larger pictures:
  `pixels::MAX_SIDE`; the Generate art page shrinks its previews): keep generated textures under that (icons and portraits are files
  of their own since 0.42, at most 64 x 64).
- The project was called **rust2d** until 0.5.0, **rustpg2d** until 0.39.0 (technical name now `rustpg`; the local
  checkout may still be `~/Projects/rust2d`). The user's old folders under those names
  (`~/.config/rust2d`, `~/.local/share/rust2d`, `~/rust2d/releases`; `~/.config/rustpg2d`,
  `~/.local/share/rustpg2d`, `~/rustpg2d`) are their data: never delete or rename them. Nothing reads the
  `rust2d` ones any more; the `rustpg2d` ones are read once, by the take-over: when `rustpg` does not exist
  in a config, data or cache place and `rustpg2d` does, `paths::own_folder` copies it (the old folder stays
  as it is). A scripted run therefore never starts from a real `HOME` (it would copy the user's library).
  Test runs still set
  `RUSTPG_SETTINGS_DIR`, `RUSTPG_LIBRARY`, `RUSTPG_EDITOR_CONFIG` (and `HOME` for the
  example copy), or they read and write the user's real settings and library.
- `rustpg_engine::paths::under_test()`: a cargo test binary (an executable in a `deps` folder, or from cargo 1.100 on in `build/PACKAGE/HASH/out`: `paths::is_test_binary`, with a test that fails when cargo moves them again)
  gets a home of its own under the temp folder (`rustpg-under-test-<pid>`) and ignores `HOME`,
  the XDG variables, `APPDATA` and the like, so tests of any crate never reach the real per-user
  folders; the homes of test runs that ended are removed when the next test binary starts (`paths::sweep_test_homes`) (the `RUSTPG_*` variables a test sets still count). Scripted runs of the built
  binaries (`RUSTPG_STUDIO_SCRIPT`, `RUSTPG_AUTOPLAY`, `--headless`) are not test binaries:
  they still need the scratch variables.
- A test keeps its files in `rustpg_engine::paths::test_scratch("tag")` (`rustpg-under-test-<pid>/scratch/<tag>`), never in a folder of its own under
  `std::env::temp_dir()`: it is removed when the test's thread ends, passed or panicked, and what a stopped run leaves is swept with the home when the
  next test binary starts (a copy of the example is some 500 MB, and `/tmp` may be memory). The tag is one word, unique in its test binary; what several
  tests share goes into `under_test()` itself, because a scratch folder ends with the test that asked for it.
- egui's `dnd_release_payload::<T>()` takes the dragged payload whatever its type and eats a drop
  meant for another zone: a drop zone takes its payload with `crate::dragref::released::<T>(resp,
  accept)` (only of its type, only when `accept` says yes), never `dnd_release_payload`; drops let
  go over another window arrive through it too.
- A game binary older than the engine can't read new map data (`Unexpected variant …`);
  the editor's `play_test` warns and the Play tab's *Own window* refuses when `rustpg-game --engine-build`
  differs (`export::runner_check`), and *Export game* refuses a
  runner whose `ENGINE_BUILD_TAG` (in the binary's bytes, `release::runner_build`) differs. Rebuild
  the workspace before exports.
- `example_project/saves/` may contain the user's saves — never delete, overwrite or
  commit it (it is git-ignored).
- Libraries take nothing by themselves: a new one is filled once by installing the starter pack
  (`editor-core/src/starter.rs` `open_library`, listed as *came with the editor*); a library filled
  before 0.41.0 (no `engine_version` in its `project.ron`) loses its starter record, its assets untouched
  (`packs::forget_starter`), and is offered the starter whole (said once: `starter::older_news`); one of 0.41.0 to 0.44.0
  has its record moved to the pack's present id `rustpg.starter` (`packs::take_over_starter`) and gets updates as usual; the starter's own folder, opened as the library in repository mode,
  is left alone. Newer starter assets arrive only as the pack's update, which the creator looks at
  first (the Library tab, asset by asset: `packs.rs` `update_in` / `update_pack`; the editor says
  once that it has a newer one: `starter_news`, `packs.ron`'s `told`). The update needs
  `assets/starter_history.ron` to know every version shipped since 0.41.0: after changing the starter library run `cargo run -p rustpg-editor-core --example
  starter_history` (the test `starter_history_covers_the_starter` in `editor-core/src/starter.rs` fails until then;
  the starter library's own consistency is `starter_library_is_consistent` in `crates/editor-core/tests/content.rs`).
- `gfx`'s `Image::export_png` flips vertically (as macroquad's did: right for `get_screen_data`, whose rows come bottom first).
- Characters are 3D models (figures were removed in 0.18; their sheets load as plain textures). Colour
  features match exact colours of a model's 32-colour texture: `model_info` tells where each colour
  sits on the model (0 = feet, 1 = top) to keep the hair's browns apart from the boots'. Meshy files
  are big: models are compacted on import (`model::compact`, through `editor-core/src/models.rs`). The
  editor doesn't carry the starter library: a dev build reads `assets/starter_library`
  directly; to test what users get, write the pack (`cargo run -p xtask --features dist --
  starter-pack <scratch>`) and run with `RUSTPG_STARTER_PACK=<file>`, or `=installed` (only the
  pack installed in `<library>/../starter/`); `packs starter` shows the starter library this editor
  has as a pack (the Library tab's *Take the one this editor has*), *Download it* fetches the
  release's (`RUSTPG_STARTER_URL=http://127.0.0.1:PORT/<dir with SHA256SUMS and the pack>` for
  a test). Raise `packs::FORMAT` when the pack format itself changes (readers refuse a newer one,
  and an older one with the one message).
- Interaction: E checks the tile in front of the player (also across a counter / solid
  tile for NPCs); right-click walks there first. Place test players accordingly.
