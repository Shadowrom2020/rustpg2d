# R(ust)PG architecture

How the engine, its platform layer, the game runner and the editor fit together: the technology,
the data model, how a frame is drawn, the runtime, the editor and its agent server, the file
formats and their compatibility rules, the verification tooling, and the caveats worth knowing.
Written for people (and agents) changing the code; the [Creator's Manual](manual/README.md) is the
user manual, [CLAUDE.md](../CLAUDE.md) the working rules and the module-by-module map.

This describes R(ust)PG since *0.36.0 — The Studio* (the rewrite of the editor and of the
engine's platform layer, released as `v0.36.0-alpha.1`; [CHANGELOG.md](../CHANGELOG.md) is the
record of what each release changed): the engine draws, plays sound and reads input through a
crate of its own (`crates/gfx`), and the editor is `crates/studio` (package and binary
`rustpg-editor`) over `crates/editor-core`. The 0.35 editor (`crates/editor`, macroquad and egui
0.31) was deleted at the switch-over (2026-11-28); its files are in git history at tag
`v0.35.0-alpha.1`. The notes written while 0.35 and 0.36 were built (what was tried, measured and
verified, part by part) are in git history too: `ROADMAP.md` before its clean-up of 2026-11-30.
Those of 0.36.2 (*Solid ground*), 0.37 (*A new look*) and 0.38 (*A world to explore*) are
`ROADMAP.md` before its clean-up of 2026-12-05 (`git show bf7a69ef:ROADMAP.md`); the names of
their items (*Loading*, *Scaling*, *Weak spots*, the look study…) used below are found there.
Those of 0.39 (*In three dimensions*: `3d-scene`, `3d-figures`, `3d-ground`, `3d-light`, the picture
props as models, `3d-cleanup`, *The weak spots*) are `ROADMAP.md` before its clean-up of 2026-12-06
(`git show 5105ebea:ROADMAP.md`).
Those of 0.39 to 0.41 as released together (*In three dimensions*, *Finer shapes*, *A world more beautiful*: round buildings, heads, body types,
the rename, the bed's rest, the weak spots, water, the people, the kit's bodies, figures from base meshes, the port town, interiors, the
forest's ways, the web game, the graphics limits) are `ROADMAP.md` before its clean-up of 2026-12-14 (`git show ed632665:ROADMAP.md`).
What is still true of them is written below, beside what it concerns; what is still open is
under *Known gaps* (§8).

## 1. Technology

| Crate | Lines (0.36) | Role |
|---|---|---|
| `crates/gfx` | ~5 300 | the platform layer: device, draw list, textures and screens, WGSL materials, cameras, shapes, text, input, the window loop, sound |
| `crates/engine` | ~94 000 | library shared by game and editor: definitions, maps, save games, the runtime (`runtime/`), rendering, scripting |
| `crates/content` | ~5 000 (0.45) | what the editor and the toolkit's tasks do with a project's content and the game does not: the asset library's bundles, packs, updates, unused assets, exports (0.45: until then in the engine) |
| `crates/game` | ~700 | the game binary: command line, window, the `RUSTPG_AUTOPLAY` runner |
| `crates/editor-core` | ~31 000 | the editor without a UI: the workspace, commands, the one undo history, the field schema, the agent (MCP) server |
| `crates/studio` | ~26 000 | the editor (package and binary `rustpg-editor`): the eframe window, its tabs, forms, map view and the game in a tab |
| `crates/packaging` | ~500 | AppImage and Flatpak bundles from an `AppSpec` |
| `crates/checkout`, `crates/checkout-filled` | ~400 (0.45) | the example's files that are the starter library's, put in place (no dependencies); the dev-dependency whose build script does it for tests |
| `crates/xtask` | ~800 | `cargo xtask check-version / check-branch / fill-example / release-notes`, `cargo xtask-dist` |

Rust 2021, the toolchain pinned in `rust-toolchain.toml` (`rust-version` 1.100), clippy with
`-D warnings`. The stack, as `Cargo.toml` and `Cargo.lock` have it:

- **Platform layer** (`crates/gfx`): **wgpu 30** (the version egui-wgpu 0.38 uses, so the editor can hand its device to the engine), **winit 0.30**,
  **fontdue 0.9** (the rasteriser macroquad used, so glyphs keep their pixels), **glam 0.34**
  (`scalar-math`: the vertex layout needs unaligned `Vec4`), **bytemuck**, **image 0.25** (PNG and
  JPEG decoding), **quad-rand 0.2** (re-exported as `gfx::rand`: the same numbers for the same seed
  as macroquad's `rand`), **kira 0.12** without its default features (cpal, ogg, vorbis, wav, pcm:
  the realtime thread priority would want D-Bus), **pollster 1**. Shapes, text with its glyph atlas, cameras,
  colours and rectangles are macroquad's own code (MIT OR Apache-2.0,
  `crates/gfx/LICENSE-macroquad-MIT`), and the drawing API keeps macroquad 0.4's names: the engine
  imports `gfx::prelude::*` where it imported macroquad's prelude.
- **Engine:** **rhai 1.27** (the scripting language, `script/`); **serde + ron 0.12** for every
  text format (project, definitions, map objects, saves, settings, translations); **postcard +
  lz4_flex** for the binary part of map files; **png 0.18** (`imageio.rs`) for pictures the engine
  and editor decode and write themselves (textures are decoded by gfx's `image`); **lewton 0.10**
  decodes Ogg Vorbis music so loops can be gapless; **gltf 1** (3D models), **ttf-parser 0.25**
  (which characters a project font has), **libm** (the math functions newer glibc re-versioned,
  `glibc_compat.rs`, so release binaries built on a rolling distribution still need only glibc
  2.34); **zip 9**; with the feature
  `schema` **schemars 1** and **serde_json** (the editor's forms).
- **Editor core:** **rmcp 3** + **tokio** + **axum 0.8** + **schemars** + **serde_json** (the agent
  server), **ureq 3** with rustls (the starter library's download, Generate art with Meshy),
  **rustpg-packaging**.
- **Editor window** (`crates/studio`): **eframe 0.38** (egui 0.38, its wgpu renderer, X11 and
  Wayland), **egui_dock 0.23** (panels and tabs), **rfd 0.18** (file dialogs through the desktop
  portal on Linux), **winit 0.30** (only to ask eframe's event loop for X11). Tests:
  **egui_kittest 0.38**, and an rmcp client for `examples/mcp_smoke.rs`.
- **xtask:** **zip** and the packaging crate (feature `dist`).
  **packaging:** **backhand 0.25** (the AppImage's squashfs).
- Targets: Linux (AppImage, Flatpak), Windows (MinGW cross-build), macOS (universal app, signed
  ad hoc). Backends: Vulkan on Linux and Windows, Metal on macOS (0.42.0: no DirectX 12, no OpenGL;
  §3, *The backends*). Desktop only: the web game (`wasm32-unknown-unknown`, WebGL 2) left on 2026-12-10
  (the user's decision: every feature that touched the graphics card or threads needed a second,
  reduced path for the browser).

Build profiles (`Cargo.toml`): `dev` compiles our crates at opt-level 1 and dependencies at 2, so
debug builds play at full speed. CI's required *Build, lint, test* job builds with that profile,
without debug info: the tests spend their time in the workspace's own code, which at opt-level 0
took 6.5 minutes of tests and at 1 takes about one (2 minutes more to compile); the release-only
*Windows* and *macOS* jobs set both levels to 0. `release` uses thin LTO, one codegen unit and
strips symbols; it does not abort on panic, because gfx's `audio.rs` catches a panic of the sound
device.

Updates of these crates: wgpu and winit stay at the versions egui-wgpu uses and move with
egui by hand; Dependabot brings egui's crates as one group, and the crates `gfx` took over from
macroquad (glam, fontdue, quad-rand, image, kira) as the group `gfx-platform`, whose majors and 0.x
minors (which break too) come as one pull request expected to need porting (glam 0.30 to 0.34 moved
the projections into `glam::camera`; `camera::tests::matrices_stay_the_same` pins the matrices as
0.30 made them, bit for bit but for a perspective camera nothing draws with).

**When egui moves to another wgpu** (Dependabot's `egui` group pull request, or by hand): wgpu
and winit follow egui-wgpu, and a new wgpu brings a new naga, whose WGSL validation may refuse
a shader the engine has (`gfx::material`, the engine's `render/` materials: refused when the
pipeline is made, so at the first frame that draws with it, not when compiling). The steps:

1. A branch `feature/egui-X.Y` from `master` (or Dependabot's branch): egui, eframe, egui-wgpu,
   egui_dock, egui_kittest at X.Y; wgpu and winit at the versions `cargo tree -i wgpu`
   (`-i winit`) shows egui-wgpu X.Y uses, so `Cargo.lock` holds one of each.
2. `cargo build --workspace`, then port what changed in `crates/gfx` (device, surface, pipeline
   and texture descriptors) and in the studio's `egui_wgpu` calls (textures handed to egui:
   `play.rs`, `mapview/`, `thumbs.rs`, the workshops; `snapshots.rs`' renderer).
3. The shaders: `RUSTPG_GPU_TESTS=1 cargo test --workspace` on a graphics card and on lavapipe
   (CLAUDE.md, *Checks that draw*): every material is made by the engine's headless test, the map
   view's and the editor's kept pictures; a refused shader fails them with naga's message. Fix the
   WGSL (usually a stricter rule: a type, an attribute, a uniform's layout), not the validation.
   The kept pictures must still pass within their tolerances; never bless them to get a port
   through.
4. The other targets: clippy for `x86_64-pc-windows-gnu`, and *Actions › CI › Run workflow* on
   the branch for the macOS and Windows jobs.
5. **When a shader can't be made to pass** (a feature the new naga refuses that the engine needs,
   or a wgpu bug): don't merge. Close the pull request, add an `ignore` for that egui version to
   `.github/dependabot.yml` (the `egui` group's crates, `versions: ["X.Y.*"]`) with a comment
   saying why, keep the branch, and try again with each later egui release (as glam 0.30 to 0.34
   waited on the cameras' port), the `ignore` removed then. Write the state in §8 *Known gaps*
   while it lasts.
6. Merged: the versions in this section's stack list, the CHANGELOG's *Maintenance*.

## 2. Data model

**Project** = a folder: `project.ron` (`ProjectConfig`: the `engine_version` that wrote it, name,
player, inventory size, magic, the SRD `rules`, languages, …), `defs/*.ron` (seventeen lists, `project::DEFS`), `maps/*.map`, `textures/`, `materials/`, `tilesets/` (pictures of converted tiles),
`sounds/`, `scripts/*.rhai`, `lang/<code>.ron`, the editor's own `editor/meta.ron` (§5) and the
ignored `saves/` (of a project kept as a folder; a project file's saves lie elsewhere, §5). `Project::load` reads it
all into `Database` (`defs/database.rs`), one `Vec` per kind, referenced by string ids everywhere
(`refactor.rs` knows every reference for renames and library exports: `refs_of_*`).

**Maps** (`map/`): `Map` = size (up to 1024×1024 tiles of 32 px), the painted ground, decorations,
a collision grid (per-tile overrides), entities, zones, edge links, triggers and settings (music,
lighting, fog, weather, parallax). The **painted ground** (`ground.rs`): `Map.ground`, chunked in
32×32-tile chunks, one byte per
8 px cell = a slot in `Map.materials` plus one (0 = none), a uniform chunk stored as one value;
`MaterialDef`s (`defs/materials.ron`) say how a material looks and walks. `render/ground.rs` draws
it every frame with a WGSL shader (why without texture arrays: §8, *Known gaps*; per chunk a 132 × 132 cell texture
with a border of two of the neighbours' cells, the materials' textures, second textures and detail
pictures in one atlas, no texture arrays, the per-material table in a 128 × 16 texture; edges from
B-spline coverage of the cell centres, warped by noise). A material's *shore fade* needs each
cell's distance to the material's border: it is found on the CPU when a chunk's cell texture is
made (`ground::distances_inside`, an exact Euclidean distance transform over the cell texture and
the shore's reach round it, so neighbouring chunks agree to the cell and no seam shows) and kept in
the texture's green channel in quarter cells, smoothed in the shader by the same B-spline weights
as the edges. Cells of a material that *lies over its neighbours* (a deck) count as inside for
the transform and carry its distance, so a pier is no shore. A chunk's texture is made again when it or a neighbour is painted (the editor's
strokes) and when a shore's reach or a material's *lies over* changes; no map data or format changed for it, and chunks of
open water all round take the whole reach without the transform. The
runtime collides hitboxes with the cells and plans routes on tiles blocked by half their cells
(`MaterialTable`). A zone may be round (`Zone.shape`, 0.38: the ellipse in its rectangle, written
into the map's RON part only when round, so no format changed): entering and leaving, spawners'
and encounters' tiles, fishing spots' water, ambience's fade, drops' blocked tiles and fish
shadows follow it (traps don't: §8, *Known gaps*). **Decorations** (`decor.rs`) are `Map.decor`: a prop slot (`Map.decor_defs`), feet
position in pixels, flip, state and layer (the state's two high bits are a quarter turn, `Decor::turn`,
for props that turn: a 3D model, `PropDef.model`;
drawn by `Assets::draw_prop`, which game and editor share, a model standing on its hitbox's middle; placed
props turn by their `facing`, and `PropDef::hitbox_facing` / `DecorLook::rect_at` turn their hitboxes;
**props placed freely** (0.42) add degrees beyond the quarter: `EntityInstance.angle` and `Decor.angle` (−44 to 45,
`decor::split_degrees`; the facing or the turn bits stay the nearest quarter, so old data means what it meant and use
spots keep their side). A decoration's angle is a field of its record in the map file (`map/io.rs` `FileDecor`, since map format 5). Only a prop that
`PropDef::turns_freely` honours it (a model and not `keeps_grid`: no building, block, door, window, snap grid, use or
work spot, deck, counter, ladder or plot). The model's yaw is `render::turned_yaw` (facing yaw − angle); the hitbox
turns about its middle (`grid::Turned`): movement tests the true box (separating axes, `Body::overlaps`), everything
else that wants a rectangle (picking, cover, contact shadows, the occupancy grid's broad phase) its bounds, and route
planning blocks the tiles whose inner square (`grid::TILE_INSET`) the turned box overlaps (`Turned::covered_tiles`,
`Occupancy::add_turned`); a turned piece cuts no thin edges;
props with `PropDef.block` are drawn as boxes in window pixels by `iso::draw_block`, ordered by their
whole footprint and cut to `iso::STUB` when they hide the hero: `Game::block_cuts` decides once a
frame for every block, and the block, what stands on it and the status's `walls=` read that one
answer. A block is cut when `iso::hides` finds its drawn box (`iso::block_outline`, the prism over
its footprint) overlapping the hero's figure with `iso::KEEP_*` room around it (in a fight also the
figure whose turn it is), measured on the screen with no fixed radius; one cut last frame gets
`iso::HOLD` more room (no flicker along a wall); `iso::with_runs` then lowers the next piece of the
same straight run in front of the figure (`iso::RUN`), so the cut ends in a step, not in teeth). A
prop that isn't solid whose 3D model is in the air (`Models::in_the_air`: wares lying on a counter's
top) *stands on* the block or the grounded 3D prop whose footprint holds the middle of its hitbox
(`Game::supports`, worked out per frame from where things are, no field, so no format changed): it
is drawn that much lower while the block is cut down (onto the stub; lowered rather than hidden,
which left a bare stub and made the wares pop away) and takes the see-through cover of the prop
under it (status `on_top=`). The middle of its hitbox picks the support, not its feet, which may
lie on the edge between two counter tiles; a torch on a wall stands in front of the wall and isn't
touched. One whose model's lowest point (`Models::lowest`, kept from the model's bounds at load)
lies more than 2 px (`ON_TOP_SLACK`) below its block's top lies on the block's *face*, not on its
top (a window on a wall piece, its hitbox's middle inside the piece either way it is turned): it
isn't drawn while the block is cut (`on_top=…:hidden`; the pointer skips it, its light stays, so a
room's light doesn't jump as the hero walks along a wall). What stands on something is drawn right
after it (`iso::after_holders` over the drawing order): a window's feet are its wall piece's, their
depths tie, and by footprints alone either could come first (a window placed as a prop came before
its wall and was hidden behind it). A prop's picture can be moved off its place (`PropDef.picture_offset`: its shadow and
clicked area move with it) and its light put where it sits on the ground (`LightSpec.offset`;
unset, the old rule: north of the prop by two thirds of its picture's height, which in the
isometric view lies beside a lamp); neither turns with a prop turned a quarter, and neither does
its use spot. A prop's 3D model is as tall as its `ModelDef.height`, not a size on the prop (one
size for one thing: a model several props share changes for all of them). **States by the clock**
(`PropState.hours`, 0.36.2): `PropDef::shown_state(chosen, hour)` is the state shown, the chosen
one when it isn't the first, else the first whose hours hold the clock. The runtime looks once an
in-game minute (`runtime/hours.rs`, `Game::follow_the_hour`): placed props get it as their
`state` with `RtEntity::by_hour` set (an event's or script's `set_prop_state` clears it and wins;
`persist` saves the first state for a state the clock set, so saves hold nothing new), scenery
in `Map.decor`'s state bits (the placed byte kept in `Loaded.hours` and put back before the map
goes into the cache), and the lights of such scenery are kept apart from `tile_lights` and taken
again only when a shown state changed. The editor's `Scene.hour` (the map view's hour while its
light is on) shows the same; `Workspace::prop_acts` doesn't count states with hours, so a window
stays scenery. Windows, torches and shop signs hang on walls by the editor's placing alone (`build::hangs_on_wall`,
`Workspace::wall_mount`, `build::mount_on`): their feet on the piece's foot (facing south) or 6 px
west of its east face (turned east), the hitbox 40 × 12 (a window; 32 × 12 a torch or a sign) so it is ordered as a box either way.
Without a wall piece there, `Workspace::house_mount` puts them on a house's south or east face the same way, at the
clicked place along it (a building with walls that isn't round; placed things through `Workspace::entity_place`). The runtime indexes decorations by chunk (`DecorIndex`), draws the
Sorted ones in the depth-sorted list with characters, and marks the solid ones once per map in the
occupancy grid's base (`Occupancy::keep_as_base`, `OCC_DECOR` for the collision's broad phase;
tiles painted *walkable* are taken out again). The file (`map/io.rs`) is `MAGIC` + version + lz4 of
a postcard `Core` (name, size, collision, a RON string `Meta` with everything else, the materials,
the ground and the decorations). A decoration's record and a ground chunk have a length-prefixed block of spare bytes each
(empty today): a property that comes later is written there without a new format. An object of `Meta` that can't be read is cut
out of its text and said, and the rest is read (`parse_meta`).

**Older files.** Everything a version before 0.45.0 wrote is unsupported (the maintainer's decision of
2026-12-24: one break for the findings A4, A5, A6 and A23 of §9; the one before it, of 2026-12-15, was
0.41.0): every file carries the number of its format, and an older one is refused with one message,
`project::MADE_BEFORE_045`:

| File | Number | Begins with |
|---|---|---|
| `project.ron` (a project, a library) | `format`: `project::PROJECT_FORMAT` 2 (0.41 to 0.44 wrote none) | |
| a map | `map::io::FORMAT_VERSION` 5 | `RPGMAP` (`R2DMAP` before) |
| a save | `state::SAVE_VERSION` 4 | |
| a pack (`.rpgpack`) | `packs::FORMAT` 3 | a zip with `pack.ron` |
| `data.pack`, `.rpgproject` | part of the magic | `RPGPAK2\0` (`R2DPAK1\0` before) |

A project goes by `format` alone (`project::made_before_045`, `refuse_older`: the game, the editor's `Workspace::new` and its
folder conversion), not by `engine_version`, which says which version wrote it and is there to be read. The other numbers are
looked at by `io::decode`, `WorldState::from_ron`, `PackManifest::fits`, `engine/src/pack.rs` (the old beginnings are known only
to refuse them) and `packs::check_is_pack` (0.35's shared files). There is no converter, and no reader of an older layout or
name is left. An asset library of an older editor is the one exception: it is read (below).
Unknown fields are still ignored when a file is read (no `deny_unknown_fields`), and fields this
version's writer leaves out when they hold their default keep `serde(default)`. The editor says the
unknown ones since 0.45 (`editor-core/src/unknownfields.rs`): the project check lists those of
`project.ron`, the definitions and the maps' objects as warnings, and the agent server's tools name
those in what they are given.

**Save games** (`state.rs`, `state/parts.rs`): `WorldState` as RON in `saves/<slot>.ron` (plus `autosave`), a part for each
side of the adventure. Everything the player can change lives here; nothing else is persisted.

| Part | Struct | Holds |
|---|---|---|
| `place` | `Place` | the map, the feet, the way they look, the chasm the hero lies in |
| `clock` | `Clock` | hour, day, the last dawn; the play time and the seconds short limits count |
| `hero` | `CharacterState` | what every member of the party has (below) |
| `person` | `HeroPerson` | what only the hero has: name, race, background, look, scores, proficiencies, feats, choices |
| `party` | `PartyState` | the members, who leads, the formation, the dead and the waiting, level-ups, the purse |
| `story` | `Story` | flags, variables, texts, timers, fired once-triggers, quests, standing, bestiary, the dialog log |
| `travel` | `TravelState` | world maps: known places, the journey, vehicles and their upkeep |
| `maps` | `MapsState` | by map name: entity states, containers, shops, dropped things, corpses, spawners, traps, furniture, fog, weather… |
| `dice` | `DiceLog` | the roll log |
| `on_screen` | `OnScreen` | tint, pictures and HUD elements events and scripts put there |

`version` and `saved_at` stand beside them. Not saved are `asks` (what a script asked of the game, taken after it) and `speaking`
(`{speaker}`). A field goes into the part it belongs to, with its default; only `place` has none.
What the hero and a party member have alike is one struct (`character.rs`, 0.45): `CharacterState` (class and
levels, experience, hit dice spent, temporary hit points, resources, prepared spells and slots, concentration,
shape, attuned items, conditions, coating, contagions, food and water, the bag and the gear), as `WorldState::hero` and as
`Companion::sheet`; in the file too it is one value each, `hero: (…)` and `sheet: (…)`. A field both have goes into
`CharacterState`; one only the hero or only a member has stays with `WorldState` or `Companion`. The bag and the gear are in it
too: a member's things stand nowhere else while it is of the party (`npc_items` has those of everybody else by the map and uid
they are placed at; `NpcItems::packed` makes a member's of them as it joins). A member gets its number as it joins
(`WorldState::add_member`).

**Settings** (`settings.rs`): per user and game, `~/.config/rustpg/<game>/settings.ron`
(`RUSTPG_SETTINGS_DIR` overrides). Achievements unlocked go next to it. `<game>` is the name's
slug (`paths::slug`: `r-ust-pg2d-example` for a name with brackets), which stays as it is because
players' settings folders are named by it.

**Asset library** (`content/src/library.rs`; this and the next blocks, down to the exported games, are the crate `rustpg-content`): a project folder without maps at
`~/.local/share/rustpg/library` (`RUSTPG_LIBRARY` overrides). The editor's starter set is the
committed folder `assets/starter_library/`. Releases publish it as a pack,
`rustpg-starter-library-X.Y.Z.rpgpack` (`packs::starter_from_dir`: id `rustpg.starter`, its
plugins and `history.ron`; written by `xtask dist` with the `index.ron` that offers it).
`crates/editor-core/src/starter.rs` finds
it (`RUSTPG_STARTER_PACK`, the checkout's folder, an installed file beside the library, a
development build's source folder; the Library tab downloads it from the release, checked against
its `SHA256SUMS`). A new library is filled once by installing it as a pack; nothing comes into a
library by itself afterwards (`library::open_library` only opens or makes an empty one), so what
an editor carries never changes a library behind the creator's back. A library
an editor before 0.41.0 filled (no `engine_version` in its `project.ron`) has the starter taken out of
its `packs.ron` (`packs::forget_starter`, its assets stay) and is stamped: the Library tab then offers
the starter whole, as a pack not installed (an install asks what to do with assets of the same id), and
the editor says so once (`starter::news`, which also says once when it has a newer starter). One of 0.41.0 to 0.44.0 (an
`engine_version`, no `format`) recorded the starter as `rustpg2d.starter`: `packs::take_over_starter` puts the record and its history
under the present id as the library is opened, so the starter's update is offered asset by asset.
New and changed starter assets arrive as the pack's update (`starter_update.rs`): it compares the library with the starter set using
`assets/starter_history.ron` (fingerprints of every definition, file and script
function a starter set shipped since 0.41.0: `cargo run -p rustpg-editor-core --example
starter_history` adds the working tree's set to it, `--reset` started it again from 0.41.0's state on
2026-12-15; a test keeps it current), replaces untouched assets, asks about edited
and retired ones, and backs the library folder up first. An item's own 3D model is one of the
item's files (`starter_update::own_files`), and a file missing from a library counts as untouched,
so the next update brings it back.

**Packs** (`content/src/packs.rs`, 0.36) are the one file format shared work travels in: a `.rpgpack` is a zip
of `pack.ron` (`PackManifest`: id, title, author, version, licence, what it needs), `assets/` (a
`Bundle`: definitions, their files and script functions), `plugins/<id>/`, `previews/` and an
optional `history.ron`; a plugin shared alone (`Pack::of_plugin`) and the starter library are packs
too. Packs of a format below 3 (before 0.45.0) and 0.35's asset packages, plugin files (`.r2dplugin`) and
starter library files (`.r2dlib`) are refused with the one message.
The Library tab reads, compares and installs a pack on a thread (`editor-core/src/packjob.rs`, as
`exportjob.rs` exports: a copy of the library, the changed one handed back). A source (a web
address or a folder) offers packs through a `SourceIndex` with each pack's size and SHA-256. The
editor's side is editor-core's `packs.rs`: installing into the library (record `packs.ron`, same
ids kept, replaced or copied), updating a pack asset by asset over `starter_update::plan` /
`apply` (the starter library is the pack `rustpg.starter`), sharing a selection, reading sources.
One format for everything shared means one way to look at, install, update and credit it; the
file itself says whether it is a pack (`packs::check_is_pack`), not its name. Sources need no accounts and no server of ours: an `index.ron`
on any static web space (a GitHub release, pages) or in a folder. An editor's official source
(`packs::official_source`) is the release folder of its own version, not "latest", so the starter
it is offered is the one made for it (releases before 0.36.0-alpha.1 have no index). *Share…*
writes `<id>.history.ron` beside the index with what earlier versions in that folder shipped, so
an update may skip versions. Installing or updating backs up what it touches
(`packs::backup_touched`), and a retired asset is deleted only together with the retired ones that
use it. Where a project's asset came from is noted in its `editor/meta.ron` (`AssetMeta.origin`:
the pack and version; `Meta.packs`: title, author, licence and credit line), so the Publishing
page can credit a pack after the library is gone. A pack carries the tags of single assets
(`PackManifest::asset_tags` by `kind:id`, read from the folder's `editor/meta.ron`): the starter's
`placeholder` tag (0.37: every voxel and pixel asset that a later release replaces) reaches a
library with the pack and its updates, and the Library tab shows the word beside such an asset, the
same for a creator's own tag. A project's assets follow a newer pack in the
library as one step (`Workspace::project_updates`, `update_project_from`): files it overwrites go
into `editor/backup/<time>/` first (an undo brings definitions back, not files), nothing is ever
deleted from a project, and when two packs brought the same id the one installed last counts.

**Visual scripts** (`visual.rs`, `defs/visual_scripts.ron`): a `VisualScript` is one Rhai function
as nodes and links between their pins (flow and typed values). The node catalogue comes from the
script API table: its return types (`-> Kind` / `=> Kind` for functions that also act, checked
against Rhai's own signatures with the `metadata` feature in tests) decide whether a call is a step
on the flow or a value node. `function_code` walks the flow from *Start*, writes value nodes into
the expressions that use them and a step's used result into a `let`, and checks types, missing
functions, circles and results used before their step (a broken function is written as a stub).
`Project::save_defs` writes `scripts/visual_scripts.rhai`; the game only ever runs that Rhai. Ids
typed into inputs are references by the API argument kinds (renames, library export). In the
editor a visual script is a tab like any definition: editor-core's `visualedit.rs` holds what the
canvas does (the palette from the API table grouped by the manual's sections, read from
`08-scripting.md` at build time, with a test that every function has a section; linking with type
checks, adding, copying, grouping into a function), and `studio/src/nodesview.rs` draws it on an
`egui::Scene`.

**Unused assets** (`content/src/unused.rs`): models, textures, sounds, materials and fonts count as used when their
id appears as a string in the other definition lists (each `defs/` list serialized as RON), the
project config, a map's `Meta` (plus its materials and decoration props) or, as a substring, in a
script or plugin file; used assets add their own strings until nothing changes (rig templates,
footstep sounds), and a few are used by rule (playable models, pieces fitting a used body, the
mannequin, emotions textures). Reading every list as text keeps new fields covered without a
reference walker (a test fails when a `DEFS` list has no text). `release::game_files` leaves the
unused out of exports; editor-core's `cleanup.rs` deletes them after a backup (the *Clean up
unused files* window, `studio/src/cleanupwin.rs`).

**Exported games** (`content/src/release.rs`) carry the project's files as `data.pack` (the engine's `pack.rs`), or loose in
a `data` folder when the export says so. The pack is a header, a postcard index (path,
offset, length) and the files, XOR-scrambled with a position-keyed SplitMix64 stream (against
casual eyes, not protection). `paths::bundled_root` opens it, reads only the index and
mounts it in `sys` as the `data` folder: `sys::read` / `exists` / `files_in` serve paths under it
from the pack (reading a file by seeking) and fall back to the disk, so the rest of the engine
doesn't know whether a game is packed. Plugin files use the same format, read whole
(`pack::read_all`).

**The SRD 5.2.1 rules** (`srd/`; the SRD 5.1 until 0.41): `dice.rs` parses and rolls dice expressions (`2d6+STR`) with a
seedable xorshift generator, each game's its own (*A game's own*, §4; `seed`, `RUSTPG_SEED`; automated runs start at 1),
`abilities.rs` has the six abilities, modifiers, the proficiency bonus by level, the 18 skills and
the SRD's tools by their SRD index ids, `check.rs` resolves what a check rolls (`Spec`: a skill, an
ability, `ability:tool`, a saving throw) and the `RollRecord` of the roll log. The hero's
`abilities`, `proficiencies` and `rolls` live in `WorldState`, which rolls with them
(`WorldState::check` / `roll_dice`), so the runner, scripts and the game share one path; the
game shows new rolls by `WorldState.dice.roll_count` (`runtime/rolls.rs`). Locks (`LockSpec::pick_dc`)
and recipe quality steps (`QualityStep::dc`) read the old skill levels through `serde(from)`
reprs. Races carry their SRD data (`races.rs`: a subrace's `parent`, `RaceDef::merged` /
`Database::race_full`, `build_hero` turns the creator's picks into scores, proficiencies, languages
and resistances; since the SRD 5.2.1 a trait may belong to a choice's option and a level, `RaceTrait::active`,
and `hero_traits` takes only the active ones, with a race's spells cast with its *Spellcasting* choice) and
backgrounds are a definition kind of their own (`backgrounds.rs`: the 5.2.1 shape, three abilities whose
increase the creator places as `choices["background-abilities"]`, an Origin feat given at the start with its
picks, gold instead of the equipment); a feat's `spells` (`feats::spell_effects`) become class actions with a
long-rest resource each, cast through `ActEffect::Spell` with the feat's ability (`Game.resolving.ability`); both
are written from the SRD 5.2.1 document since 0.42 (the import that read the SRD 5.1's data from
5e-database was removed then); the creator (`runtime/creator/`) has one page for the background and the scores
(since 0.42: the increase shows beside each score as it is placed, `Page::Background`, its left column
`origin_left`; a placement or a point that would pass 20 is refused, `passes_20`), with the race's choices and
expertise on it; darkvision lifts the ambient light (`render::lighting::darkvision`). `RefKind::Skill` is no definition: it names a proficiency. A project of 0.27 (a skill tree) is refused with every other file before 0.41.0.

Levels and the hero's hit points are SRD too (`progression.rs`): the XP table, `max_hp(level, CON,
rolls, per_level)`. `CharacterState::hp_rolls` keeps what each level's hit die gave (missing = the
average, so saves of 0.27 load) and the runtime derives the max HP from them and the current CON
modifier (`Game::player_max_hp`) instead of storing it; `hit_dice` counts the dice left (`None` =
the level). Stat blocks (`srd/statblock.rs`) are data on `CharacterDef::stats` / `EntityInstance::stats`
(the placed one wins, `Game::stat_block`); the SRD's NPC templates are `srd/npcs.ron`, built into
the engine (`include_str!`, parsed once), written from the SRD 5.2.1 document. Fights fight with them
(below); the script host gets them as a list per script call (`set_stat_blocks`, `npc_stat`). Since 0.42
(`feature/srd-fields`) they are a character's only fighting numbers: `CharacterDef::combatant` says whether it fights
at all (hit points, can be hurt; it was `max_hp` above 0, which old files still read through `combatant_or_hp`), and
one without a stat block fights as `srd::commoner()` (`Game::who_block`; `problems.rs` warns with a quick fix). A
weapon keeps only the SRD's fields and the look's `long` (old files' `reach` above 1.4, `long_or_reach`); the swing
outside fights takes `Weapon::swing_time` and `reach_tiles`.

Diseases (`diseases.rs`, `defs/diseases.ron`, `RefKind::Disease`; the SRD 5.2.1's *magical
contagions*, the code keeps the older word) are data too: `DiseaseDef` says what the symptoms do
and how the saves of its course run, after long rests or daily at dawn; the hero's are
`CharacterState::diseases` (`ActiveDisease`: onset, DC, successes, the last dawn, hit points lost), with
`CharacterState::immune_until` after one that grants immunity, run by `runtime/diseases.rs` (onsets and
dawn saves each frame, rest saves in `long_rest_effects`, fits in both damage paths). A monster gives
one through its stat block rider's `disease`. Curses (`runtime/curses.rs`) are no definitions: a
curse is a `Buff::Curse { name }` effect whose source is `curse:NAME`, so several stand side by side,
until `lift_curses` (Remove Curse, Greater Restoration, `Action::LiftCurse`) ends them; a
`MagicItem::cursed` item gives one named by its id on attunement and holds the attunement while it
lasts.

Classes (`classes.rs`, `defs/classes.ron`, `RefKind::Class`) are data: `ClassDef` with its levels
(features, flattened numbers), subclasses and `ClassFeature`s whose `FeatureEffect`s the engine
acts on (the importer's mapping table decides which) and whose `FeatureChoice`s the level-up window
asks for. `ClassTraits::of(class, level, HeroClass)` adds the effects up for a level and the picks
made; the runtime asks it whenever a number depends on the class (`runtime/classes.rs`:
`class_armor_class`, `class_speed_ft`, `who_traits` for fighters, `refresh_training` for the
`srd::check::Training` that checks read: expertise, half proficiency, reliable talent, save
advantage). The hero's `HeroClass` is `CharacterState::class` and their hit die replaces the d10
(`progression::max_hp_die`). Party members carry theirs on `CharacterDef::class` / `level` and,
once they joined, on the saved `Companion::sheet` (xp, level, hp rolls); `member_block` builds their
stat block from class, level and gear, which fights use instead of the definition's. Level-ups with
choices wait in `WorldState.party.levelups` (`player` or a member's home `map:uid`, since a companion's
runtime uid changes from map to map) for `runtime/levelup.rs`'s window, which opens only when no
fight, event or dialog runs.

A party member's state lives in its saved `Companion` (0.44, `runtime/hitpoints.rs`, `survival.rs`; its `CharacterState`, 0.45): its
conditions and weapon's poison (`effects`, `coating`; everyone else's conditions are `RtEntity.person.own_effects`: ask
`Game::effects_of`), hit points (`hp`), `temp_hp`, `hit_dice_spent` and its own `survival` day. Everyone else's hit points are
`RtEntity::own_hp`, a member's in a shape with hit points of its own (*Change shape* without keeping them) too: `runtime/hitpoints.rs` asks and
changes them by `Who` (`who_hp`, `set_hp`, `gain_hp`), and nothing is copied when a map is left or entered. (The fight's
`ClassFx::temp_hp` serves characters who are no members.) Members don't regenerate: hit points come back by the short rest's
hit dice (one row per member, `rest.rs`), the long rest (`long_rest_of`, for the hero as well) and healing.

The features that act are effects too: `Resource` (a pool of uses: a count, a class number, an
ability modifier, per level; back after a short or long rest), `Act` (a class action with its cost,
resource and `ActEffect`) and riders (Sneak Attack, Stunning Strike, Uncanny Dodge…), collected by
`ClassTraits` as `resources`, `acts` and `riders`. `runtime/turns/features.rs` runs them: the uses
spent live in `CharacterState::spent` (the most comes from the traits each time,
so a level-up raises it), what lasts within a fight in the `Fighter`'s `ClassFx` (rage, frenzy,
reckless, an inspiration die, Sacred Weapon, temporary hit points of characters who are no party member; not saved), once-per-turn marks
in `Combat::once`. The fight's code calls in at fixed points: `make_attack` (buffs, inspiration,
rider damage, the target's reaction, on-hit saves), `combat_damage` (rage's resistance, temporary
HP, Relentless Rage, then `after_damage`: Dark One's Blessing, Retaliation), `who_check`
(rage's advantage, inspiration and Indomitable on a failed save), `begin_turn` (rage upkeep,
Survivor) and the AI's `ai_class_step`.

The rules of play follow the SRD 5.2.1 since 0.42 (part 1 of the move). Exhaustion is a number, not a list of
disadvantages: `conditions::rules` gives `d20_penalty` (2 a level) and `speed_less_ft` (5 a level), taken off in the
three places every d20 test goes through (`WorldState::check` for the hero's checks and saves, `who_check_once` and
`buffed` in a fight, initiative and death saves), and off the speed in `who_speed`, `speed_factor` and
`npc_speed_factor`; `exhaustion_death_check` (once a frame) ends whoever reaches level 6, whatever gave it. Heroic
Inspiration (`runtime/inspiration.rs`) is a flag of `WorldState` with an *armed* flag beside it: the same three places
ask `WorldState::spend_inspiration` after a failed roll and roll once more (the first roll stays in the roll log).
Grapple and shove are the Unarmed Strike's options (`act_on`: one attack of the Attack action, the target's save
against `unarmed_dc`), Hide keeps its total in `Fighter::hide_total`, and a turn's slot spell is `Turn::slot_spent`.

Feats (`feats.rs`, part 2 of the move) are definitions of their own (`defs/feats.ron`). A class feature whose choice is
`FeatureChoice::Feat { category, any }` offers the feats the character qualifies for (`FeatDef::refusal` over a
`Candidate`: level, scores, a Fighting Style feature, spellcasting, the feats held); the pick is stored with the feature's
other picks in `HeroClass::picks` as `feat:<id>` followed by what the feat asked (`ability:str` a point, skill or tool
ids), so the hero, a party member and a classed character take and keep them the same way; `feats::raise` adds the
points to the scores (to the feat's maximum) where the old ability score improvement did. A feat given outright
(`give_feat`, later a background) goes into `WorldState.person.feats`. `feats::add_traits` puts a taken feat's effects into
`ClassTraits` (`hero_traits`, `who_traits`), so a feat acts through the features' vocabulary; the six effects added for
feats are read where the rule acts: `InitiativeProficiency` in `roll_initiative`, `SavageAttacker` and `HitOnMiss` in
`land_attack` / `make_attack` (once a turn: `Combat::once`), `GrappleAdvantage` in the attack's odds, `IgnoreResistance`
in `combat_damage_parts`, `SlotChance` in `spend_slot`. The level-up window's rows grow with the pick: a feat chosen in
the first row adds its own rows after it (`level_rows`), so the window's picks are kept by row and cut back when a
row's options change.

The hero's alignment and god (0.42) are two fields of `WorldState` (`alignment`, `god`) that no rule reads: the creator
sets them (`Page::Beliefs`, shown when `CharacterCreation::alignment` asks or the project has gods; a class of
`CharacterCreation::god_classes` is held there until it has a god, and a hero who takes such a class later gets the
level-up row `god`, `faith::GOD_PICK`), the condition *Alignment is…* (`alignment::matches`: lists of law and morality
words, empty = any, so one variant covers the whole, an axis and a set; negation gives "not evil") and *Worships* test
them, the actions *Set alignment* / *Set god* and the script functions change them. `Alignment` is one enum of the
nine plus `Unaligned` (not two optional axes) so a stat block, a god and the hero share it and a form shows one list;
its reader takes the variant's name and the SRD's words, which `StatBlock.alignment` held as free text before 0.42
(other text reads as `Unaligned` rather than losing the stat block). Gods (`gods.rs`) are a definition kind
(`RefKind::God`) but not a library kind: the SRD has none, so they are a project's own, like quests. A pantheon is the
name its gods share (`GodDef::pantheon`), not a definition, since it holds nothing else. A dialog's choice has no
per-option conditions: a choice that follows the alignment is a *Choice* per case inside an *If*, or a script that
writes each `choice()` whole (the example's `scripts/faith.rhai`).

The classes are the SRD 5.2.1's since 0.42 (part 4 of the move): every class takes its subclass at level 3, and every
caster prepares by its table (`spellcasting.prepared_spells`, `ClassDef::prepared_at`; `CasterKind::Known` stays for a
project's own classes, and a `Pact` caster with the number prepares too: `ClassDef::prepares`). A spell taken off the
prepared list spends one of `WorldState::prepare_swaps` (`Spellcasting::swap`: any after a long rest, one after it, one
at a level-up; `ANY_SWAPS` = 99 for a new hero, renewed by `renew_prepare_swaps` from `rest_slots` and `level_up`);
always prepared spells (`AlwaysPrepared`, a feature's `FeatureChoice::Spells` picks: `feature_spells`) don't count, and
a ritual is cast from what is prepared or, for a wizard, from the spellbook (`ritual_ready`). Options of a feature are
offered from their own level and when the features they `requires` are held (`level_rows`), which is how the warlock's
invocations work. The additions of this part: `Recharge::OneOnShortRest` (Channel Divinity, Wild Shape, Second Wind,
Rage: one use back after a short rest in `rest_resources`), `FeatureEffect::PersistentRage`, `ExtraDamage::reckless`
(Frenzy), `Act::spend` (several uses at once), `ActEffect::Power` (dice of divine power by level: Divine Spark,
Wholeness of Body, Quivering Palm), `ActTarget::Tile` (a teleport, chosen on the map: `use_class_act_at`), several
`Basic` acts joined by commas (Patient Defense with Focus: Disengage and Dodge).

**Multiclassing** (0.42, part 4b): the hero's first class is `CharacterState::class`, the classes taken later are
`CharacterState::more_classes` in the order taken, each with its `HeroClass::level`; the first class has the levels the
others don't (`WorldState::class_levels`), so a save of one class needs nothing new. A party member's are
`CharacterState::more_classes` the same way. Everything per class goes through `Game::who_classes(who)`: the traits are
`ClassTraits::of_classes` (each class's features by its own level, merged: the most attacks, a resource of two classes
kept twice in `resources` with its `resource_from` (class, level) so `resource_max` takes the larger, riders with their
`rider_levels`, class actions with their `ClassAct::level`, `hp_extra` for hit points by a class's levels;
`ClassTraits::level` is then the character level), class numbers through `who_number` (the class that has the number,
at its level). `level_up` gives the level to `levelled_class` and records it on the `PendingLevel::class`; the window's
*Class* row (`levelup.rs`, `class_options`: the prerequisites `ClassDef::multiclass_ok`) can move it
(`move_level`: the levels, that level's hit point roll by the new die), and its other rows follow the class picked
(`reaching_class`: the class level reached, later pending levels of the same class not counted). Spellcasting goes
through `casting_classes`: slots by the class's own table for one Spellcasting class, `classes::MULTICLASS_SLOTS` by
the summed `ClassDef::caster_levels` for several, Pact Magic's apart (`pact_apart`, `CharacterState::pact_spent`); prepared
spells per class by `assign_prepared` (a spell to the first class with it on its list and room) and cast with that
class's ability (`spell_class_ability` sets `cast_ability` around `spell_on`). Hit dice by their sides:
`hit_dice_pool`, `CharacterState::hit_dice_spent`.

Spells (`skills.rs`) are the SRD's since 0.30: a `SpellDef` carries the SRD's fields and its
mechanics as `SpellPart`s. A class's `Spellcasting` says how it has its spells; slots
come from its level table (`spellcasting.spell_slots_level_N`), spent ones live in
`CharacterState::slots_spent` (rests reset them), known spells in
`CharacterState::spells`, prepared ones in `prepared` (empty = the first ones it
may prepare). `runtime/spells.rs` answers who casts what (`cast_options`: spell and slot pairs),
concentration (`CharacterState::concentration`, the hero's and party members', saved; a foe's in `Skills`), scrolls and
casting outside fights; `runtime/turns/casting.rs` resolves a cast in or out of a fight
(`resolve_spell`: attack or save, then the parts per target). What a spell leaves on a creature is an
`ActiveCondition` with the spell as its `source` (`spell@caster`), either a condition or a
`Buff`, so concentration ending removes it everywhere and the conditions' ticking ends it; the fight
code reads buffs in `who_ac` / `armor_class`, `who_speed`, `make_attack`, `who_check` and
`combat_damage`.

Equipment is the SRD's since 0.31: `ItemDef` has `srd` (the SRD index it is), `cost_cp`, `weight`
and `coin_cp`; `Weapon` a `WeaponCategory`, `WeaponProperty`s, versatile dice and a thrown range;
`Armor` an `ArmorCategory` (Clothing gives no AC), `base_ac`, `dex_max`, `str_min` and Stealth
disadvantage. `srd/equipment.rs` holds the pure rules (`armor_class`, `armor_proficient`,
`weapon_proficient`, `change`, `format_cp`, the `FOCUS` list); `runtime/equipment.rs` applies them to
the hero (AC, training, the STR minimum through `hero_speed_ft`, `Training::armor_untrained` and
`stealth_disadvantage` that `WorldState::check` reads) and `turns/attack.rs` `weapon_spec` builds the
attack (finesse, versatile, reach, thrown, heavy, loading). Money is coins: `WorldState.party.coins` (the
project's coin ids by worth, filled when the world is prepared, not saved) lets `money_cp`, `pay_cp`
(smallest coins first, change back, refused when the change wouldn't fit) and `give_cp` work in
copper pieces; a shop whose currency has a `coin_cp` prices in cp (`ShopSpec::price`), others keep
counting their one currency item.

Magic items (0.31) are `ItemDef::magic` (`srd/magic_items.rs` `MagicItem`). Their passive effects are
`FeatureEffect`s, the class features' vocabulary: `runtime/magic_items.rs` collects the items in effect
(equipped in any slot but the tool, attuned when they need it) and `hero_traits` / `who_traits` fold
them into the `ClassTraits` with `add_effects`, so everything that reads traits (AC formulas,
resistances, speed, evasion, riders) sees them; a hero without a class gets traits only when an item
has effects. Flat bonuses (`BonusTo`) are read at the sites that add up a number (`armor_class`,
`weapon_spec`, `member_block`, `spell_dc`, `Training::save_bonus` in `Spec::modifier`). Ability scores
of items and potions raise `WorldState.person.abilities` in place once a frame (`refresh_item_abilities`);
`ability_base` holds the hero's own while they are raised, so code that changes scores goes through
`WorldState::base_abilities_mut`. Charges are per stack: `ItemStack::spent` (never merged; kept by
`Inventory::add_stack`, `take_from_slot`, transfers and `DroppedItem::spent`); `check_dawn` compares
the dawns passed with `WorldState.clock.last_dawn`. Using an item builds a throw-away `SpellDef` from its
`use_parts` and resolves it like a spell; a spell cast from an item sets `Game.resolving.item`
(`spell_dc` reads its DC) and is cast like a scroll (the action, no slot), the charges spent after it.

Conditions (`srd/conditions.rs`) replaced the status effects of 0.27: `ConditionSpec` (what weapons,
touches, actions and scripts apply: a condition, seconds, exhaustion levels, a saving throw,
damage or healing per round of 6 s) and `ActiveCondition` (the hero's and a member's in `CharacterState::effects`,
anyone else's in `RtEntity.person.own_effects`); both read 0.27's `{kind, strength, seconds}` through `serde(from)`
reprs, and `Condition`'s `#[serde(other)] Any` catches old effect names that have no condition.
`rules(list)` sums up what a list does (disadvantage, failing saves, speed, acting, lying down…);
`WorldState::check` applies the hero's, `runtime/effects.rs` ticks them and the runtime reads
`rules` where it moves, attacks, notices and draws. `srd/damage.rs` has the 13 damage types and
`Defenses::apply`; hits carry their type (`combat::Blow::damage_type`, projectiles,
`hurt_player_by`) and meet the hero's defenses (`player_defenses`: race, armor, petrified) or a
stat block's. Rests are `runtime/rest.rs` (the short rest's window, `long_rest_effects`, which a
night's sleep in `furniture.rs` runs). A bed's sleep is the long rest of 8 hours since 0.40 (the user, 2026-12-06: "Sleeping in a bed should count as a long rest, it should
take 8 hours instead of sleeping until 7:00"; 2026-12-07: "Let the sleep until as an option, but make the long rest the default in the example"):
before, a bed's sleep already was a long rest for any sleep of an hour or more (the *Sleep* action, the same `pass_time` and
`long_rest_effects` as the script's `long_rest()`), only its length was "until 7:00" (from 6:00 an hour, from 14:00 seventeen). The bed's
question now answers with the *Long rest* action of 8 hours; `UseSpot::long_rest` (*Long rest (8 hours)*, on by default, written only when off)
switches it, off the bed sleeps until its `sleep_until` hour as before. The rule of one long rest in 24 hours is the existing one (a long rest
starting less than 16 hours after the last one ended passes its time and gives nothing: "You rested less than a day ago."); the text says how
long the hero slept, and "You feel rested." only when the rest gave its benefits. `srd/rules.rs` builds in `rules.ron` (the SRD's texts and
its race / background ids, kept by hand like `npcs.ron`); `srd::ATTRIBUTION` goes into
every export (`release.rs`, the packages) and, with `ProjectConfig::srd`, the Credits page and
`srd_attribution()`.

**Translations** (`lang.rs`): `lang/<code>.ron` with `texts` (content: dialogs, names, quest texts,
collected by `content_texts`, classes and their features too) and `ui` (runtime strings; English is
the key). The game swaps the `Database` for a translated copy (`translate_db`). Lengths, weights
and distances the runtime writes go through `lang::feet` / `pounds` / `miles`: feet, pounds and
miles in English, the SRD's metric editions in every other language (5 ft = 1.5 m, 1 lb = 0.5 kg,
1 mile = 1.5 km; `LangFile::units`, `lang::metric_for`, set with the language by
`Game::set_language`), the words and the decimal mark from the `ui` entries `unit:m`… and
`unit:decimal`. Rules, data and scripts stay in feet and pounds.

Library assets carry the translations of their own texts: a `Bundle`'s `lang`
(`library.rs`, the texts `lang::asset_texts` finds in its definitions and scripts, taken from the
source's `lang/*.ron`) travels in a pack's manifest (an optional field: older readers skip it, so
the pack format stayed) and in a library folder as `lang/<code>.ron`. `Bundle::merge_lang` writes
it into the target's language files: into a project only the languages it has, never over a
translation the project has (an asset sent back with *replace* or an update overwrites); into a
library every language (`every_language`). The starter's update compares them too:
`AssetHistory.lang` keeps each shipped version's fingerprints by language
(`starter_update::lang_fingerprints`), so a translation the creator changed counts as an edit.
A language added afterwards (`Workspace::export_translation`: *Add*, *Update from the game*,
`translation_template`) fills its empty translations from the library's `lang/<code>.ron` for the
texts of the library assets the project holds (`Workspace::library_translations`, never over one
the project has; no library is made for it).

## 3. The platform layer (`crates/gfx`)

The engine was written against macroquad 0.4. Since 0.36 it draws, plays sound and reads input
through `crates/gfx`, which offers the same names and behaviour (`draw_rectangle`,
`draw_texture_ex`, `draw_mesh`, `set_camera`, `render_target`, `Texture2D`, `Image`, `Material`,
`is_key_pressed`, `get_time`, `screen_width`…): the runtime's files changed their imports and the
shaders, not their logic. The engine left macroquad so that the game can be drawn inside the
editor (map views, previews, the Play tab) on the device eframe made, and so that the editor is
no longer held at egui 0.31 by `egui-macroquad`; keeping macroquad's names and its own code for
shapes, text and cameras (below) kept layout and glyph pixels as they were. What differs is
underneath.

**The context** (`lib.rs`). Everything the drawing, input and time functions work on is one
`Context` in a thread-local: the device (`gpu.rs`: device, queue, a nearest and a linear sampler,
the bind group layouts), the draw list (`batch.rs`), what "the screen" is right now, the current
`Input`, the camera stack, the fonts, the clock and the window's wishes (fullscreen, cursor, size,
quit). It is set up by `gfx::init(device, queue, w, h, conf)` with a device made elsewhere (the
editor passes eframe's), by `gfx::init_headless(w, h)` with a device of its own and no window
(tests, `model_sheet`), or by the window. The device asks for wgpu's downlevel limits
(`gpu::device_descriptor`: `Limits::downlevel_defaults` with the adapter's largest textures): four bind groups, 16 sampled textures and 16 KiB of
uniforms a binding a stage, storage buffers, which every Vulkan and Metal driver offers.
The editor asks eframe for the same device (`studio/src/main.rs` `window`: its `wgpu_options` call
`device_descriptor`), so what the engine draws there needs nothing more. With `RUSTPG_OFFSCREEN=WxH` (scripted runs)
there is no eframe and no window: `studio/src/offscreen.rs` runs the same `Studio` frame by frame on a device of
`gpu::headless_parts` and draws it with egui's renderer into a `gfx::Screen`. An adapter that lacks any of
it, or storage buffers in the vertex stage (the figures' bones, §4), is refused with a sentence that names
what it lacks (`gpu::lacks`); a software adapter (llvmpipe, lavapipe, SwiftShader) too unless
`RUSTPG_ALLOW_SOFTWARE=1` (tests, CI). `RUSTPG_GFX_INFO=1` prints the adapter, its backend, the
surface's formats and the device's limits (also off screen and in the editor).

**The backends** (0.42.0, `gpu::backends`): Vulkan on Linux and Windows, Metal on macOS, and nothing
else. wgpu is built without its DirectX 12 and OpenGL / GLES backends (`crates/gfx/Cargo.toml`: no
default features; the editor's eframe takes `wgpu_no_default_features`, since its `wgpu` feature turns
on egui-wgpu's defaults, which are every backend), and every instance is made with
`gpu::instance_descriptor` (the window's, `headless_parts`', and the editor's eframe setup), whose
backends are the platform's own; `WGPU_BACKEND` may narrow them (to none: the message that no
graphics driver was found), never widen them. Why: the maintainer has no Windows machine and tests the
Windows game under Proton, which runs its Vulkan path, so the backend tested is the one players get;
an OpenGL fallback would have been the software Mesa path players are never to get. A Windows
machine without a Vulkan driver gets the message box of `engine/src/desktop.rs` (a graphics driver
with Vulkan is needed). Left in: the editor's *tests* on Windows still compile DirectX 12 and GLES
(egui_kittest's `wgpu` feature names them; a dev-dependency, never in a shipped binary), and their
instance is Vulkan's all the same.

**The end** (`gfx::close`). The device is destroyed while the process is still whole: the window's
`run` and `run_headless` drop the program's future (the game, and with it its textures), then the
window's surface, then the context (`gfx::close`: the pipelines' threads joined, the GPU waited on);
the game first lets go of what the engine keeps in thread-locals between frames
(`rustpg_engine::runtime::release_graphics`: the 3D scene, the water's and the parchment's pictures,
the blends; its fonts and its skin's pictures go with it), the editor does both when its window has closed and
at the end of `--headless`. A thread that drew and ends gives its context up the same way
(`free_ended`). Left to `exit`, the NVIDIA driver was sometimes still compiling a pipeline on a
worker of its own (a cold shader cache: a fresh `HOME`) while its library's exit handler tore its
state down, and the game crashed as it ended (`double free or corruption`, a segmentation fault:
about one run in ten to twenty; the back traces of the core dumps all had a `libnvidia-gpucomp`
worker compiling and the main thread in `exit` in `libEGL_nvidia` / `libGLX_nvidia`). With the
device destroyed first the driver's workers are gone before `exit` (gdb: no driver thread is left
at `exit`). Measured 2026-12-10 (debug build, RTX 4060, `RUSTPG_OFFSCREEN=1280x720`, a fresh `HOME` a
run): 300 starts and quits each on the title screen, on the village and in the middle of a map
change's fade, none crashed; started on the forest and quit three seconds later, 30 runs: 8 crashed
before (6 aborts, 2 segmentation faults), none after; the editor's Play tab on the forest closed, or the editor quit with it running, 30 times
each, none crashed.

**A frame.** `begin_frame` moves the clock on, empties the camera stack, resets the draw list and
puts a clear to black at its start; every drawing function ends in `Batch::geometry`, which adds
triangles to the list; `end_frame` sends the list to the GPU (`flush`) and ends the input's frame
(what was pressed or released this frame is over). The list is a port of macroquad's `quad_gl.rs`
in what starts a new draw call (another texture, material, mode, clip, viewport or target), with
two differences: a draw call keeps the projection and model matrix it was made under, so changing
the camera sends nothing to the GPU (macroquad flushed at every camera change, and the isometric
view changes it for every upright thing), and clearing is an entry of the list. A material's draw
call keeps a copy of its uniform block and textures as they were. `flush` writes all vertices and
32-bit indices into one vertex and one index buffer (a base vertex a draw call showed no gain; meshes still come with 16-bit indices, 65,535 vertices each), one 256-byte uniform block per
draw call bound at a moving offset, then makes **one render pass per run of commands into the same
picture** (a clear at the start of a run becomes the pass's load operation) and submits one command
encoder. Anything that reads a texture back flushes first. `frame_stats()` tells the last flush's
draw calls, passes, vertices and CPU milliseconds; the game's `status` prints them as
`gpu=CALLS/PASSES:MS`.

**OpenGL's conventions are kept** where the engine counts on them. Projections are made in OpenGL's
clip space (y up, depth −1..1) and the flush converts them (depth to 0..1). Render targets are drawn
upside down (`TargetInner::flip`), because the engine's cameras and texture coordinates expect it;
viewports count from the bottom left and clips from the top left, as macroquad's did. The screen
is drawn 1/128 pixel lower, so that an edge exactly through pixel centres lands on the row OpenGL
chose (the UI's half-pixel box outlines). Every picture is `Rgba8Unorm` without sRGB conversion,
and the window's surface is drawn through a format without sRGB encoding, so colours arrive as
OpenGL drew them.

**Screens.** Everything is drawn into a picture, a `Screen` (`texture.rs`: a render target that is
not flipped, and the scale between its pixels and the points `screen_width()`
answers in). The window copies the context's screen onto its surface after each frame (one
triangle, nearest filtering). `gfx::with_screen(screen, input, f)` flushes, swaps the given screen
and input in as the current ones, runs `f`, flushes again and swaps them back: what `f` draws lands
in that picture, `screen_width()` is its width, and the key and mouse functions answer from that
input. That is how the editor draws a running game, its map views and its previews (§5), and why
several screens, and several games, can live in one process. `Screen::texture().view()` is the
wgpu view another renderer shows. Reading back: `Texture2D::get_texture_data` copies into a mapped
buffer (it waits for the GPU). `get_screen_data` still returns the screen bottom row first, as macroquad's
did, and `Image::export_png` still turns it over: autoplay `shot`, photo mode and save thumbnails
work unchanged.

**The window** (`window.rs`). A program is a future whose loop ends each turn with
`next_frame().await`, as macroquad programs are. `gfx::window::run(conf, main)` opens a winit
window, makes the device for its surface, and polls the future once per frame between
`begin_frame` and `end_frame`; then it applies the program's wishes and presents the screen.
Natively a frame is drawn whenever the events are through (`about_to_wait` with
`ControlFlow::Poll`) and presenting waits for the display (`Conf::vsync`; the runner turns it off
for `RUSTPG_VSYNC=0`). On Linux the window is X11 where there is an X server, also under Wayland
through XWayland, as macroquad's were: a Wayland compositor hands a covered window no frames, and a
scripted run behind other windows would stand still (measured on GNOME with the NVIDIA driver: a
Wayland window waiting for the display drew 55 to 59 frames a second with 40 ms hitches, a covered
one none). `RUSTPG_WAYLAND=1` asks for Wayland. With
`prevent_quit()` the close button only sets `is_quit_requested()` (the game then asks whether to
save), for one frame (`Wishes::kept`: a press kept from frame to frame asked again at once, and the
question's *Cancel* did nothing). `run_headless(w, h, main)` polls such a future without a window, as fast as frames come.

**Materials** (`material.rs`). Shaders are WGSL. `load_material` writes the declarations in front
of a shader's source from what the material declares (the uniform block with `Projection`,
`Model`, `_Time` and the material's own uniforms in order; group 1 the draw call's texture and
sampler; group 2 each of the material's textures; the vertex input with position, texture
coordinates, colour and a free `normal`), so a shader and its uniform layout can't disagree; a
shader holds only its output struct and `vs_main` / `fs_main`. Pipelines are made per material
and draw mode, and dropped with their material; the plain drawing has no depth buffer (0.39: the
3D camera's depth-tested drawing, which only the old pose renderer used, went; `Camera3D` only
makes a matrix, and depth is the 3D scene's, `gfx::scene`). The engine's shaders are files (`render/shaders/*.wgsl`, read with
`include_str!`; `gfx::material::check_material` validates one without a device, in tests): the painted ground
(`render/ground.rs`), the scene's (`render/scene3d/`), a picture's shape in white (`runtime/juice.rs`); the light map's multiply
(`render/lighting.rs`) and additive pictures (`runtime/pictures.rs`) are blend states over
`DEFAULT_SHADER`.

**Text** (`text.rs`, `text/atlas.rs`) is macroquad's code over fontdue: glyphs are rasterised per
size into an atlas texture, laid out as macroquad laid them out, and packed anew in the same order when it grows. The built-in font is ProggyClean
(`crates/gfx/src/ProggyClean.ttf`, Latin-1 only); `load_ttf_font_from_bytes` loads a project's
fonts. The engine's text layer (`runtime/text.rs`, `fonts.rs`) sits on top of it (§8).

**Sound** (`audio.rs`) is kira's mixer behind macroquad's mixer's API, which the engine's
`audio.rs` was written for: a `Sound` is decoded whole (`load_sound_from_bytes`, kira's
`StaticSoundData`: WAV, Ogg Vorbis) or streamed from its file's bytes (0.42: `stream_sound_from_bytes`,
kira's `StreamingSoundData` over a cursor, made again for every playing: each playing decodes on a
thread of its own a little ahead of what is heard; its loop region repeats to the frame, as a test
reading the mixer's output through a backend of its own shows), `play_sound` starts it once or looped
(kira's loop region) at a volume (turned into decibels), and `stop_sound` / `set_sound_volume` reach
every playing of it; `sounds_held` sizes both kinds, `is_playing` tells whether one is heard. There is no pitch and no pan. The
device opens with the first sound loaded; one that can't be opened, or panics while opening, means
silence. The engine's side is unchanged (§8, *Audio*).

**Input** (`input.rs`). An `Input` is fed with events (keys named by what they type in the
keyboard's layout, as miniquad's key codes were; typed characters; mouse buttons, position and
wheel; a finger on a touch screen as the left mouse button) and read through the module's
functions; positions are fed in pixels and read in points, and `end_frame` forgets what went down or
up this frame. The window feeds the context's own; an application that embeds the engine feeds one
of its own and makes it current with `with_screen`. The game is played with mouse and keyboard only
(0.40.0 removed gamepads and gilrs: the user's decision of 2026-12-01).
Autoplay's injected keys and mouse are also the engine's (`keys.rs`, `runtime/input.rs`: `inject`,
`inject_mouse`, `inject_text`), above gfx.

**Time** (`time.rs`): the clock moves at `begin_frame`; `get_time`, `get_frame_time`, `get_fps`.
`set_fixed_step` makes every frame take the same time whatever the real clock says
(`RUSTPG_FIXED_STEP` in the runner, the headless test), so two runs draw the same frames.

**No web game.** Until 0.41 the game was also built for the browser (`wasm32-unknown-unknown`,
WebGL 2 through wgpu's GL backend, files in `localStorage`, `cargo xtask-web`, the Publishing
page's web export). The user removed it on 2026-12-10: every feature that touched the graphics card
or threads needed a second, reduced path for the browser. R(ust)PG is desktop only (Linux, Windows,
macOS); git history before that date has the web code.

## 4. The runtime (`crates/engine/src/runtime/`)

`Game` (`mod.rs`; its jobs beside it, a file each) owns the project (with the translated `Database` and the original), `Assets`,
`Audio`, `world: WorldState` (what gets saved), `loaded: Loaded` (the current map's runtime state:
map, per-tile `solid` and `ladder` flags, the `entities`, tile lights) and, a field each, what every system keeps between
frames: a struct in the system's file (`events: firing::Events` with the `ActionRunner`, `map_change: entermap::MapChange` with
the last four maps, `saving`, `party`, `resolving`, `windows`, `view`, `painters`, `hud`…; the struct `Game` lists them by
subject). A new timer or cache goes into its system's struct, not into `Game`. A `Game` has no window of
its own: it draws on whatever is the screen and reads whatever is the input (§3), so the runner,
the editor's Play tab and the headless test all run the same `Game`.

`RtEntity` is a struct per character, prop or dropped item on the current map: kind,
definition id, uid, `Body` (feet position, facing, hitbox, speed, animation timer), state, hit points, and the parts only some
have, each a `Rare<T>` on the heap: `fighter` (weapon, blow, health bar), `routine` (schedule, patrol, work, seat, visitor),
`person` (look, things, faction, conditions), `prop` (what grows, lock, damage), `lying` (falls, corpses), `ai`, `follow`. A part
that isn't there reads as its defaults and is made by the first write (`e.lying.fall = …`); a loop that writes to everybody
every frame asks `Rare::get_mut` first. **Indices are valid within a frame only;
anything that lives longer stores a uid.** Uid ranges: placed entities are small numbers, spawned
characters start at `1 << 30`, companions at `0x5000_0000`, visitors (scheduled characters from
other maps) at `0x5800_0000`, furniture the player placed at `0x5C00_0000`, corpses at
`0x5E00_0000` (`state::CORPSE_UID_BASE`), dropped items at `0x6000_0000`. `persist(i)` writes an entity's
state back into `world.entities[map]`. A corpse (0.38, `runtime/corpses.rs`) is an entity of its
own, saved in `WorldState.maps.corpses` with its contents as a container under its uid, not the
defeated character kept: a spawned character is taken out once defeated and spawned uids repeat
after loading.

### A game's own

The drawing functions, `lang::tr`, `keys::act_pressed` and `dice::die` take no game: they use what is in place on the thread. What
belongs to a game is kept in it (`runtime/look.rs`, `Own`) and put in place while it runs: its `Look` (the skin with its colour names,
the fonts, the language and units, high contrast, the text's size), its `keys::Keys` (the player's bindings, the plugins' keys), its
dice (`srd::dice::Dice`) and `gfx::rand`'s numbers, the swing of its figures' cloth (`render::sway::Cloth`) and its 3D scene
(`render::scene3d::Own`: the player's *Shadows*, *Smoothing* and *Water reflections*, the meshes of its assets, what the last frame
drew; the pipelines are the context's, shared). `Game::new` sets
them up in place; `Game::frame`, `update`, `draw`, `status` and every other public function of `Game` that may ask for them begin
with `let _in = self.put_in_place();`, whose guard takes them out at the end (also through a panic; nested calls do nothing). It is the
way `gfx::with_screen` lends a view. So several games run in one process, each with its own (the Play tab, the title's and the
dialog's preview; `tests/play/two_games.rs`), and outside a game's turn the thread's own holds: English, the built-in look without
fonts, the default keys, the scene of the editor's map view. Code outside `Game` that wants a game's (the autoplay's words, a test that seeds the dice after the game is
made) holds `Game::put_in_place()` itself; `Game::seed(n)` seeds both kinds of random numbers. A game starts from the dice its thread
has then, so `RUSTPG_SEED` and a `dice::seed` before `Game::new` hold for it, and the thread goes on with others. Not a game's: the keys,
mouse and text an autoplay injects.

### What a new game, a load and a map change clear

What is saved is `WorldState`; what goes with the map is `Loaded`, made anew by every map entered. The rest of `Game` is kept between
frames and saved nowhere, so whoever changes the game or the map has to clear it. A new game (also the one behind the title
screen) goes through `reset_world`, a load through `load_game`, both through `forget_game_left` (`saves.rs`: another
world has come, nothing of the one left may touch it), then through `enter_map_now` (`entermap.rs`) as a map change does; that clears less, because
the same game goes on. **C** cleared, **–** kept, *(m)* cleared a moment later by entering the map; the last column is why a map
change keeps it, or what was wrong until 0.45. `runtime/changes_tests.rs` pins the rows that can be seen as a table of its own.

| State (field of `Game`) | new | load | map | Why |
|---|---|---|---|---|
| `world` | C | C | – | the game itself; a load's is the save's |
| `loaded` (map, entities, indexes) | C *(m)* | C *(m)* | C | the hero's own entity stays: `forget_game_left` ends its emote, bark, fighting timers, lying and walk; its facing is kept across maps |
| `events.runner`, `pending`, `common`, `side` | C | C | – | a scene goes on on the next map. *Fault:* new games kept all but the runner, so an event queued in the game left ran in the new one |
| `events.routes` | C | C | C | routes end with the map |
| `events.zones_inside` | C *(m)* | C *(m)* | C | the map's zones |
| `cutscene` | C | C | – | a scene over several maps. *Fault:* its bars and dimming stayed on the title screen |
| `quest_watch` | C | C | – | refreshed by a timer; the uids and hops of another game are not its own (*fault* of both) |
| `saving`: `slot` | C | the save's | – | |
| `saving`: `autosave_pending`, `resuming` | C | C, set | set, used | entering a map asks for the autosave |
| `saving.writer`, `waiting` | – | – | – | files on their way to the disk are finished |
| `map_change.cache` | C | C | – | the maps kept hold the game's state |
| `roadside` | C | C | – | an encounter's own map is a map change. Its test word `mode` stays. *Fault* of new games |
| `fight`, `turns.opening`, `turns.clock` | C | C | C, wound down | leaving a map ends the fight with all its end does. *Fault:* a load kept it, and `enter_map_now` wound it down in the loaded world (a round, or 1 to 4 hours, on its clock; the hero up with 1 hit point) |
| `turns.fast`, `hero_ai`, `juice.crit_mode` | – | – | – | words of a test |
| `combat` (cooldowns, sneaking, swing) | C | C | – | who sneaks sneaks on through a door. *Fault:* sneaking came along into another game |
| `resolving` | C | C | – | the mode chosen for the next spell. *Fault* of both |
| `skills`: window, aim, light, `monster_spent` | C | C | – | a spell's light is carried along; the monsters' spent slots name their map |
| `skills.npc_concentration` | C | C | C | by uids of the map. *Fault:* on the next map another creature concentrated |
| `areas` | C | C | C, ended | *Fault* of new games and loads: a cloud lay on the same map of another game. *Fault* of map changes: a wall's tiles and pieces stayed in the map kept in the cache |
| `battle`: threat, wins | C | C | – | the fight's music fades by itself |
| `battle.peace` | – | – | – | the track of the map before plays on where a map has none |
| `item_use`, `gathering`, `moves` | C | C | – | of the moment; what is carried is counted anew each frame |
| `game_over` | C | C | – | |
| `party`: walking, formation, questions | C | C | – | the party goes on as it walked (who walks alone with nobody left is the party). *Fault:* an unanswered *Leave … behind?* held every map change of a new game |
| `your_party.picked` | C | C | – | given to the new game after the reset |
| `chasms` | C | C | the leap | *Fault:* a leap's goal was walked to on the next map; a new game kept all of it |
| `furniture` | C | C | the seat | *Fault:* the question at a chair, answered in another game |
| `locks`: menu, note, targets | C | C | C | by uids of the map (*fault* of map changes) |
| `locks.jams` | C | C | – | name their map, and the hour they end (*fault:* of another game's clock) |
| `trap_look`, `spawning` | – | C *(m)* | C *(m)* | fractions of a second; the spawners are the map's |
| `npc_doors` | C | C | C, closed | |
| `speaking` | C | C | – | an event's moods last as long as it runs |
| `ui` (dialog, toasts) | C | C | – | what is said goes on over the change |
| `windows` | C | C | the picture | *Fault:* a script's window, a rest, an input stayed open over a load, the travel screen over a new game |
| `inv` | C | C | the container | its uid is another thing's on the next map |
| `shop`, `crafting` | C | C | C | *Fault* of all three: a merchant's or a bench's uid |
| `journal`, `worldmap` (open), `bar` | C | C | – | shown for a new game over the old one's (*fault*); the drawn map is compared with what it shows |
| `hud.hidden` | C | C | – | an event hides it for a journey over maps. *Fault:* hidden on the title screen |
| `mouse.order` | C | C | C | a walk to a tile of the map |
| `cam`, `effects` | C | C | C | |
| `shown`, `juice` | C | C | the numbers | they stand where the map was hit (*fault:* they rose on the next one) |
| `seen.rolls` | the world's | the world's | – | *Fault:* a loaded save's old rolls were shown again |
| `seen.magic`, `seen.clock` | C | C | – | looked at anew |
| `menu`, `creator`, `your_party.builder` | – | – | – | they are what starts the other game, and close themselves |
| `ach` | – | – | – | the player's, not a game's |
| `project`, `assets`, `audio`, `scripts`, `settings`, `lang`, `factions`, `hooks`, `plugins`, `races`, `other_maps`, `photo`, `captions`, `view`, `painters`, `dev`, `perf`, `own` | – | – | – | the project's, the player's or the program's; `other_maps` and `races` are made from the project's files, the same in every game |

New state that isn't saved gets its line here, and its clearing in `forget_game_left`, in `enter_map_now` or in both.

### Messages

The game never panics on bad data: it says so and carries on. `say!(Events, "…")` (`engine/src/say.rs`) prints `[events] …` on the
error output, as the `eprintln!` it replaced (0.45), and keeps the line in a `List` with its `Kind`, the play time and its `Place`: the map,
the thing whose event was running (`Game::execute` notes it with `say::about`) or that the caller names (`say!(Game, at e.said_as(),
"…")`), and the script function (`ScriptHost::call_inner`, `say::in_function`). A list keeps 400 lines; one said again within the last 16
is counted, not kept twice, so an event that tries each frame doesn't push the rest out.
**Whose they are:** the game's, exchanged with its look (`look::Own`), because two games in the editor must not mix theirs.
A list in place when a game is made becomes the game's, so the runner and the Play tab put one in place before they
read the project, and its `[defs]` lines are the game's too. Threads that load take the asker's list along (`say::carried`, `run_side_by_side`,
`Loader::background`). Without a list in place (the editor's own messages) lines go to one of the process, `say::outside()`. `gfx` lies
below the engine and hands its warnings over (`gfx::logging::listen`).
**The log:** the runner opens `log.txt` beside the saves (`begin_log`, before the window: a project that can't be read is in it), and
everything said in the process is written there line by line; a line said over and over at 1, 10, 100… times; at 4 MB it says so and
ends (what went wrong first tells most), but a panic is always written (`say::log_panics`, a hook before the one there was). The
editor opens none: its lines are on the terminal, the Play tab's game in *Messages* (`studio/src/playmessages.rs`, places through
`Workspace::said_place`). Answers are no messages and stay prints: `status`,
`[autoplay]`, `[perf]`, scripts' `print`, a tool's usage.

### Frame

The runner (`crates/game/src/main.rs`) is a future run by `gfx::window::run`: each turn it applies
the autoplay script's step, calls `Game::frame` and ends with `next_frame().await`. `Game::frame` is
`step(get_frame_time())` then `draw()`; `step(real)` runs
`update(dt)` with `dt` = the frame time capped at 50 ms (variable step); during a cut-scene a longer
frame is played as up to four such steps (`runtime::frame_steps`), so a scene keeps real time down to
5 frames a second, while play keeps one capped step (a slow frame slows the game, rather than jumping
a fight's or a walker's movement). A host that shows the game
itself calls `step` (several times a frame to fast-forward, with part of the time for slow motion)
and `draw` on its own. `update` runs, in order:

1. summoned creatures that vanished last frame leave the entity list (`RtEntity::gone`: nothing
   holds an entity's index at this point, as it may deep inside a fight's damage), the occupancy
   grid, screen shake, thumbnail capture, the script-side player mirror;
2. the screens that pause the world (`update_screens`, below): the first one open takes the keys and the frame's update
   ends there. What came before goes on beneath it: sounds and music, screen shake and tints, pictures, the camera, rolls
   and captions said; all that follows stands. The world's time stands under every screen, a window of play too
   (`Game::time_stands`, asked once at the frame's start): timers, move routes, the clock, the seconds of play Revivify
   counts, a parallel event's waits, what a fight's rounds gave. Not while an event plays that would wait for them for ever:
   on a journey, or begun from one of the game's own windows, which takes no key until it is over. And the move routes the
   running event started go on under its own dialogs (`Game::scene_talks`, `RouteRun::scene`);
3. play time, the bodies' falls (`bodies.rs`: a figure lying down starts its `die` clip, one
   up again stands, a defeated one's body goes after its clip), achievements, the clock (`advance_hours`, crops regrow), *Time reached* triggers,
   corpses and left-behind loot that go by the clock (`corpses.rs`; a corpse's *Looted* triggers when its window closed with things taken);
   in a fight the clock stands still and each round's end adds six seconds
   (`srd::combat::RoundClock`, `Game::round_passed`); the world outside the fight (characters
   not in it, timers) runs on what the rounds gave (`wdt`), not on the frame's time; spawners
   count the clock itself (`update_spawners`) and bring nobody back while a fight runs;
4. debug toggle, quick save / quick load;
5. the fade state machine (`finish_transition` switches the map at full black);
6. pending events, autosave, game over;
7. the windows of play (dialog, companion, formation, shop, crafting, journal, skills, inventory) take input first, each telling the
   next what it took, then the mouse (`mouse.rs`: click-to-move with A*, right-click
   interact, clickable UI);
8. the action runner (taken out with `mem::take`; actions queued meanwhile are appended);
9. `frozen` = runner busy, fading or `modal()` (an open screen that says `Rule::StopsPlay`);
10. `update_turns` while a fight is on, `update_player`, fog reveal, `update_entities`,
    `update_combat` (timers; outside fights the Attack key), projectiles, spawners, effects and
    weather, gathering.

`update_entities` handles every character by priority: scripted `move_target`, a fighter's
turn (it only walks its `move_target`), item use, speed effects, companion, chase AI,
schedule, activity, patrol, then a wander fallback. The chase AI (`ai.rs`) notices: a hostile
character that notices the player or a companion calls `start_combat`.

Damage outside a fight never ends the game by itself (0.42, the SRD 5.2.1's dying): `hurt_player_by` and
`damage_entity` call `falls_outside_fight` (`turns/begin.rs`) when the hero or a companion reaches 0 HP, which opens a
`Combat` whose order holds only the party (the hero and the companions near, `Side::Party`; no foes, so no *Combat
start* / *Combat end* triggers): the fight's machinery then rolls the death saves (`Turn::save_due`, one a
`SAVE_PAUSE` apart so each is seen), takes healing and first aid, and `check_over` ends it when nobody is dying
(`wind_down` makes the stable come to after 1d4 hours; a dead hero is game over). Foes that notice the party join it as
any fight. A knocked-out foe (`RtEntity.lying.wakes`, the world's hour it comes to and whether it was hostile) is woken by
`knocked_out_wake` each frame (`combat.rs`). The real-time fights' leftovers (projectiles that hit, knockback, a flat
*Defense* outside fights, the sneak attack's double damage) are gone: projectiles are only looks.

**Turn-based fights** (`runtime/turns/`, SRD 5.2.1) live in `Game.fight: Option<Box<Combat>>`, which
is never saved (`write_save` refuses during a fight, the autosave waits; `enter_map` ends one).
`start_combat` gathers the fighters within 12 tiles (`Fighter`: `Who`, a uid, the
side, initiative, death saves, Dodge / hidden / reaction / readied / grapple state), snaps them to
tile middles, sorts them by d20 + DEX; later hostiles `join_fight` at the end of the order. Each
turn (`begin_turn`: conditions tick a round, death saves, standing up from prone) has a `Turn`
economy; `update_turns` walks the current fighter along its path a tile per move target
(opportunity and readied attacks on each step), runs the AI (`ai.rs`, one step per pause) or the
player's input (`ui.rs`). Attacks are `AttackSpec`s (the hero's weapon, a stat block's attacks, a
derived block for characters without one) rolled by `srd/combat.rs` (pure: `odds`, `attack`,
`crit_dice`, `Cover::of_lines`, `DeathSaves`); `combat_damage` applies them through the target's
defenses and the `damage` hook, and `strike_entity` / `hurt_player_by` route every other damage
(scripts, spells, areas) there while a fight is on. All three end in `damage_taken` (Warding Bond's share, the
concentration save), and `npc_shape_takes` gives a character in another shape its own back at 0; a spell's shape (Polymorph) lives on its
temporary hit points and ends in `soak_temp_hp` when they are gone. Party members at 0 HP fall (unconscious, death
saves), others die (`defeat`). `check_over` ends the fight when no enemy fights on, or loses it
when nobody of the party stands and those down are stable. Movement reach is a Dijkstra over
tiles (`reachable`: foes block, allies are passed, diagonals past free corners, difficult materials
cost double), cover counts lines from the attacker's tile middle to the target tile's corners
through walls, high obstacles and creatures.

**Spawners and encounters** (`runtime/spawner.rs`) share `SpawnerRt`: a zone, a group (a
character id per member), respawn countdowns. A countdown (`Respawn::After { minutes }`) is
minutes of the game's clock: `update_spawners` takes what `WorldState::total_hours` moved on since
its last frame (`Game.spawning.clock`, set when the map is entered), so time slept, rested,
travelled or given by a fight's rounds counts and a paused game (the clock stands) doesn't; while
`Game::fight` is set nobody due appears (the countdown goes on), and nobody appears within
`MIN_PLAYER_DIST` tiles of the hero (who is due tries again each frame). Countdowns are not saved:
the group is full again when the map is entered. A spawner's group is its `count` of one character; an
encounter's (`ZoneKind::Encounter`) is its list, or with a difficulty a group `srd/encounter.rs`
picks from it within the party's XP budget (`budget`: the hero's level and the companions on the
map; `pick` seeded by `seed_of(map, zone)`, so a map shows the same group every visit), computed
when the map is entered (`setup_spawners`). `missing_member` decides which member a respawn
brings back. The SRD's monsters are no engine data: they are starter library
characters (written from the SRD 5.2.1 document in 0.42), and `RulesText::monsters` lists their ids for `srd_content`.
A target is a `Who` (`Ai::target`; `in_party` says whether it is one of the party): factions
(`factions.rs`, `ProjectConfig::factions`) become a `factions::Table` (faction index per
`RtEntity::faction`, hostility as a bit matrix) when the game starts, so `npc_foes` / `foes` are
lookups. `RtEntity::hostile` stays the one flag "hostile to the player" every system reads; it is
computed by `hostile_to_player` (the *Hostile* box and the player's standing, `WorldState.story.standing`)
and recomputed by `refresh_hostility` when a standing or the player's race changes. A death is somebody's
doing while `Game::blamed` runs (`Resolving::killer`; a round's burn: `ActiveCondition::by`; a failed death save: `MonsterFx::felled_by`), and
`kill_costs_standing` asks it when a character is defeated. A character's
faction id (`Game::faction_id`) is what *Set faction* gave it (`RtEntity.person.faction_set`, saved as
`EntityState::faction`), else the placed character's own (`EntityInstance::faction`), else its
definition's or race's (`Database::faction_of`); the player's is `WorldState.person.faction`, else
their race's. `set_faction` recomputes the one character (`apply_faction`), or all of them for
the player. Projectiles
remember whether their shooter was hostile to the player and its faction, so they hit only foes.
A fight's shots are only their look (the roll decided): each flies a straight line through the air
(`combat::shot_line`: a ground point and a height at both ends) from the shooter's hand to the
target's chest, as the live pose of the moment has them (`model::Cell::hands` / `chest`, world
pixels from the feet: the hand bones' grips, the spine's upper bone; a figure without hands its front
at the chest's height), on a deck over its top (`Game::body_points`); it is drawn at the ground point
under it (its depth) lifted by its height (`grid::HEIGHT`), turned along its way on the screen.
Walking characters share `walk_to_tile` (`patrol.rs`): an A* path (`path.rs`, budget per
waypoint), one tile at a time through `try_move`, with re-planning when blocked and giving up
after a few seconds. The player moves through `try_move` too: solid tiles, solid entities and the
player block; ladders block characters and are climbed by the player (vertical only, slower).

The view is isometric (`render/iso.rs`): the world stays a square grid of tiles of 32 world pixels
(maps, collision, pathfinding, the fight grid and saves know nothing of the view), and a world point
lands at (x − y, (x + y) / 2) on the screen, a tile being a 64 × 32 diamond at zoom 1. The zoom
(`View::scale`, screen pixels per projected world pixel) follows the window (0.37, the user's rule
of 2026-12-01: `iso::normal_scale`): the height over `VIEW_HEIGHT` (480: a tile 96 × 48 at 720,
144 × 72 at 1080) up to `DETAIL_HEIGHT` (1440, the art's detail), then constant while a taller window
shows more of the world up to `MORE_WORLD` (1.5 times: at 2160), then growing again; a window
narrower than 16:9 is measured by its width. `Game::view_scale` takes it in the screen's physical
pixels and multiplies the player's `Settings::view_size` (closer 1.25, normal, wider 0.8); a
camera action's zoom and photo mode's multiply that. A world pixel is therefore no screen pixel:
everything drawn in the world is filtered (no pixel grid). The world pixel stayed the unit of
positions, hitboxes, building measures, light offsets and the script API (0.37 had planned tiles or
feet): counting in another unit would change every stored number of maps, definitions and saves,
and files of earlier versions would load with wrong sizes (a proposal in the roadmap's *Backlog*). `Game::view` (an `iso::View`: target,
zoom, window size; kept for the frame in `frame_view`, so mouse picking between frames sees what
is on the screen) gives two kinds of camera:

- the ground camera (`Game::camera`): a `Camera2D` turned 45° and squashed to half height. All
  that lies flat is drawn through it in world coordinates (ground, flat decorations and flat props,
  the fight's tiles and areas, the light map, the mouse's tile), and its inverse is the mouse
  picking of the ground;
- upright cameras (`View::upright(feet)`, `Game::upright(feet, ..)`): unturned, at √2 × the zoom,
  with `feet` where the ground camera shows them. Everything that stands (characters, props,
  sorted decorations, projectiles, and the overlays drawn at offsets from feet: health bars,
  emotes, effects) is drawn through the camera of its own feet, so its drawing code keeps
  its world coordinates. Screen-space overlays (speech bubbles, quest markers, damage numbers)
  take `View::above(feet, height)`.

Changing the camera per upright thing is cheap because gfx keeps each draw call's projection
instead of flushing (§3). Depth: `iso::order` sorts by `x + y` of the feet; props whose footprint (`PropDef::hitbox` at the
feet) is wider than about a tile are ordered box to box against the rest (the one wholly west or
north of the other is farther), so a character beside a building's side is drawn right. A
footprint has a `base` (how high its underside is: `iso::Footprint::raised`, `PropDef::raised_by`),
so a roof alone (a building without walls) rests at its height and comes after the wall pieces and
people under it, which went by their feet before. What stands in front of the hero, their
companions or nearby foes turns see-through. The cover (0.39) asks what is
drawn (`Assets::prop_cover`): points over the figure's front (8 x 8, the body as tall as it stands
in the world, `scene3d::Body`; a body falling or lying, over the visible faces of its pose's box as
the last frame drew it, `scene3d::drawn_figure`) are covered where one of the model's triangles lies nearer the
camera (`scene3d::model_cover`, the box first, then the still mesh's triangles in the view's axes)
or where the upright picture stands nearer (its anchor plus `CARD_DEPTH`, as the scene draws it)
and is not clear there (`scene3d::card_cover`, the sheet's image in memory, or in the game its
`scene3d::AlphaMask`: a bit a pixel, alpha over a half); more than 15 % fades
it. A heap of sacks beside the hero, the air between a fence's rails, a picture's clear margin
fade nothing; legs behind the rails do (the old drawing's cover, which asked the prism over a
prop's ground and faded the mill's flour sacks beside the hero, left in 0.39). Walls and counters drawn as blocks are
cut down to a stub where they hide the hero instead (`iso::hides`, `Game::block_cuts`); there is no see-through option
for them. Entities
are picked on the screen (`entity_screen_rect`: the click rect standing at the feet). Keys and the
stick move along the screen (`iso::screen_dir_to_world`: up = the map's north-west); click to walk
is unchanged. Figures are rendered 30° from above and turned `ISO_TURN` (−45°) against the world.
The editor's map view (`studio/src/scene.rs`) uses the same `iso::View` (`Look::iso`, `None` while
the tab's *From above* switch is on): `Look::ground` is its ground camera, so marks drawn in world
coordinates and the pointer's `Look::to_world` need nothing else; `Scene::standing(feet, ..)` wraps
what stands in its upright camera, and `Scene::entities_at` picks entities on the screen.

`draw` runs: the view, parallax layers behind, the painted ground, flat decorations, the map
border's fade, fish shadows, flat props, figures' blob shadows, the contact shadows of 3D props and blocks (`Assets::draw_prop_contact`: `iso::contact_shadow` on the model's footprint, `Models::ground_rect`; none when `PropDef::shadow` is off), then entities, the player, sorted decorations and what
flies in depth order (collected by the scene, `scene3d::begin` to `finish`: the shadows of what stands are the sun's), combat / the fight's tiles / gathering /
activity / FX / mouse overlays, decorations above everyone, parallax above, the light pass when it is dark or the weather tints, weather, the save
thumbnail, the debug overlay, the fade, HUD, then the screens by their `Layer`: travel, the game's own window, the map, the choices, (a
picture that waits for nobody, captions, toasts,) the level-up, (the red of a defeat,) the creator or the menu, a
script's window with the input box and the rest, the dialog, rolling text, the picture an event waits for, fishing and sleep, (captions
again over those two, achievements' cards,) the console.

**The screens are one list** (`runtime/screens.rs`, 0.45): `Screen` names the 27 from the topmost down, the order they are asked for the keys
and, backwards, the one they are drawn in; each one's entry says whether it is open, how it is asked, its layer and drawing, whether plugins' keys count under it, and what it
holds back (`Rule`: the world, the running event, a journey's event, toasts, the HUD over a map change's black, Esc / M / P). `update_screens`, `draw_screens`, `modal`, `inventory_open`, `full_window_open`, `hud_under_fade`, `plugin_key_place`,
`ActionHost::blocked`, `road_event_busy`, `can_photo` and the map's and the menu's opening read it. A new one is an entry there;
only a window of play also has its call in `update`, among the others that hand the keys on (7), and `update_screens` ends at an open one: what lies under it isn't asked. What opens by a key opens over no other screen
(`Rule::KeepsKeys`), so two are open at once only when a script, an event or the game opens the second: it lies over what it was
opened from. `runtime/screens_tests.rs` pins the order, and what goes on beneath each, on a real game.

The windows share their building blocks in `runtime/ui.rs`: `ScrollList` (selection, scrolling,
double-click; the trade, crafting and menu lists), `slot_grid` with `DragState` (the item slots of
the inventory and companion windows, one drag-and-drop state machine), `draw_item_detail` (the
item footer), dialogs and toasts. A new window composes these instead of copying a loop.

**What the hero can use** is one rule, `Game::reacts(i)`: characters and items always; a prop when
it has a use of its own (`mouse::prop_has_use`: an event waiting for *Interact* or *Use item*, a
container, a lock, a door, a use spot, gathering, a farm plot), was made usable by hand
(`mouse::prop_made_usable`: `PropDef.interactive`, climbable, or a name given where it is placed),
holds a trap the hero noticed, or is a counter someone keeps. The pointer's yellow frame, a
right-click and E (`front_used`) all ask it, so the key and the frame agree and players aren't sent
clicking on scenery. Events waiting for something else (a search, a fight, the clock) don't make a
prop marked, and a breakable object isn't marked for that alone (the attack key strikes, not a
click). Besides what stands in front of the hero, E reaches the nearest talker beside them
(`Game::talker_near`: by tiles through `grid::line_tiles` and `blocks_shot`, never behind, not
between two corners; a Trigger zone's Interact event and fishing first; companions never); solid
props and scenery that aren't low between the hero's feet and the target's hitbox stop E and the
right-click (`Game::walled_off`). Counters and fences are talked over: `Game::talked_across(from,
tile)` (a solid tile, prop or decoration with a friendly character with something to say straight
beyond it; a mute passer-by isn't turned) is asked by E and, through the free tile in front, by the
pointer (`mouse::pick`), so a counter's frame names its keeper. **What the pointer finds** is what
is drawn there (`Game::under`): among the things whose picture is under it (a prop's rendered
picture, `Assets::prop_drawn_rect`; an item's box of at least 0.75 of a tile; a tile for a
character) the one drawn last in the isometric order (`iso::drawn_over`, the order the frame is drawn
in, `Game::entity_print`), and none behind the building the line of sight meets first
(`Game::building_under` over `building::Placed::sight`: its walls and roof from the game's angle;
a building see-through now hides nothing). When nothing that does something is in front, a
building's door drawn there (`Placed::doors`: openings without a sill on the walls the view shows)
is the door: its doorway, the tile just inside it where the map's portal is (else the one in front),
is marked (`marked=door@X,Y`) and walked into. While a cut-scene plays the pointer marks nothing
and its path and click ring aren't drawn (`pointer_mark`, `draw_mouse_world`: `cutscene_active`);
clicks are ignored then anyway (none is taken while the event runner is busy), and the pointer's
three seconds of rest are counted only where clicks are handled, so the mark never went by itself.

### Work beside the frame

**The rule:** the simulation is one thread and one order. `Game::update` (events, scripts, fights,
the dice, the clock, every entity) runs on the thread that draws, in the order above, every frame:
that is what makes autoplay runs and seeded dice repeat and a save game mean the same on every
machine. A thread only takes work whose result is handed over whole, at a point of the frame the
main thread chooses, and touches nothing of the `Game` meanwhile:

| Work | Where | Handed over |
|---|---|---|
| Writing a save game (its RON serialised on the main thread), its thumbnail (the screen read back on the main thread, made small and encoded beside it), photo mode's PNG (encoded and written beside it) | `runtime/writer.rs`: one writer thread, made with the first job, doing the jobs in the order given; each file written whole (`sys::write`: beside it, then renamed) | what failed (a toast) and where a photo went, taken at the start of `update`; loading a save, listing and deleting saves, `status`'s `autosave=` and the end of the game (`Game::finish_writes`, the writer's `Drop`) wait for the jobs handed over, so a game closed right after a save has it whole, and one killed meanwhile has the old file or the new one; `Game::save_game` (the API, tests) returns once its file is written, the player's saves (`save_beside`) don't wait |
| Reading the next map and making its tile grids (`ground::TileGrids`: the collision layer and the painted ground's blocked tiles) | `runtime/mapread.rs`: a thread started when the fade-out begins | at the black point (`Game::take_map`), waiting only for what is left |
| Making the 3D scene's pipelines (each kind of draw, for the smoothing chosen and without it, the shadow passes) | `gfx::scene::prepare` (two `gfx-pipelines` threads, started by `Game::prepare_drawing` at the start of `Game::new`; a wgpu device makes pipelines on any thread) | kept by the pass's shader (`gfx::scene::Shader`), which every `Scene` of that WGSL shares; a frame that needs one being made waits for that thread, one not begun is made there |
| The ground's atlas of a map's materials (the pictures packed, their mipmaps: `Image::mips`, each level halved in bands of rows on threads side by side, `Image::half`) | `render::ground::build_atlas` on a thread: beside the loading of the sheets and models (`Game::new`, once the materials are decoded) and during a map change's fade-out (`runtime/arrival.rs`) | `GroundRenderer::adopt` sends it to the card (`Texture2D::from_mips`) |
| A map change's still models round the arrival (posed, skinned, their textures bled with their mipmaps) | `runtime/arrival.rs`: a `rustpg-arrival` thread during the fade-out, once the loader brought the map's models | a few milliseconds' worth a frame to the card (`scene3d::adopt_model`) |
| A map change's recoloured textures of its figures and their items (`Models::texture_jobs`) | `runtime/arrival.rs`: a `rustpg-arrival-textures` thread during the fade-out, the jobs side by side on it (`loading::run_side_by_side`, cores but one, at most eight; 0.42) | adopted a few milliseconds a frame |
| The minimap's picture of the map about to be shown: its decorations' signs sorted and thinned, the masks of every band of its ground (`runtime/minipre.rs`, 0.42) | a `rustpg-minimap` thread on a copy of the map's ground and decorations and plain tables of the definitions, started at the start and in a map change's fade-out (`Game::start_minimap_pre`, which also makes the picture on the card) | it is also given the props the map places as they will stand (`build_placed`'s way) and merges and thins them in, with the walls' joins: when the props placed on entering are those, the map's first frame takes its list as it is; else it merges the props placed now into the decorations' (`mapdraw::merge_things`; thinned again only when a placed one is a tree) |
| Loading: pictures and the first map's models side by side, the other models beside the frame, sounds beside the models (*Rendering and assets*) | `render/loading.rs` (`Loader`, `THREADS_BESIDE`), `Audio::load` | whole pictures and models, taken by the main thread, which alone makes textures |
| The editor: packing the project file, the export, packs, the clean-up's look through the project | `project_file.rs`, `exportjob.rs`, `packjob.rs`, `cleanup.rs` (`CleanupScan`: on copies of the settings and definitions) | polled by the window; a script or an agent waits |
| The agent server | a tokio thread (`mcp/server.rs`) | tool calls run on the main thread between frames |

**Spread over frames instead:** GPU work, which belongs to the thread that owns the device. The
minimap's picture of a map is drawn three bands (rows of ground chunks) a frame after a map change,
those nearest the hero first (`parchment.rs`, `ink_picture_step`, 0.42): a band is whole once its
paper and ground ink and its neighbours' are drawn and then every thing that may reach into it, in
their order by the feet, clipped to the band's rows, so each pixel ends as when the bands were drawn
from the top (a band's ground, then the things of the band above: test `tests/play/minimap.rs`). It
shows once the bands it shows round the hero are whole (a band's edge may show for some frames while
the rest fills in), and is kept once all are; the map screen (M) draws its own at once when it opens
or its zoom changes. The screen's read-back for a
thumbnail stays on the main thread (the first read-back of a program, which sets up the memory
it is read into, is done while the game is made, `warm_read_back`, where no frame waits for it).

**Not done, and why:**
- **A parallel entity update.** Entities read and change each other (collision, fights, the
  occupancy, events they raise); any split by thread changes the order, and the order is what
  makes runs repeatable.
- **A render thread.** The device is wgpu's, and in the editor it is egui's (`gfx::init` takes
  eframe's device and queue); gfx's draw list is a thread-local `Context`.
- **An async runtime in the engine.** The game loop is a future the window polls; work beside the
  frame is on threads of the standard library (`writer.rs`, `mapread.rs`, `render/loading.rs`),
  which needs none.
- **A* on a thread or with a budget.** The stress project's 1,000 walkers spend under 0.03 ms a
  frame in it (`astar` in `[perf] systems`): nothing to win.

### Maps, events, scripts

Map changes: `transition(map, arrival)` starts a fade; `finish_transition` → `take_map` (cache or
disk) → `enter_map`: the furniture the player placed there joins the map's entities (as placed
props, so containers, locks and states find it by uid), the old map's patrols are persisted, `solid` / `shot` come from the collision
overrides and the ground (`MaterialTable::apply_to_tiles`), ladders and lights from decorations, entities are built (placed ones with their saved state, companions,
visitors, dropped items), scheduled characters are placed where their day says, the arrival spot
is made free, spawners and regrowth run, music starts, *Map enter* fires. `load_game` replaces the
world and re-enters the save's map the same way, without *Map enter* (`adopt_world` brings an old
save up to date; `StartOptions.load` = `--load FILE` does the same in `Game::new`, for the editor's
*Play from here with the test setup*, whose save editor-core's `testsetup.rs` writes:
`write_test_save`, `testplay.ron` in the editor's settings folder). Between `load_game` (or
`reset_world` for a new game) and the map entered at the fade's black point, `loaded.map.name`
is empty and the world's map and the hero's place are not yet the running game's: a save asked
for then (F5, the menu, *Save and exit*, `Game::save_game`) waits in `Game.saving.waiting` and is
written right after `enter_map` (0.36.2; before, it wrote `current_map: ""`, which can't be
loaded); `wants_quit` waits for it too.

A new game with the character creator off makes the hero from the player character's definition
(`begin_as_player_definition` in `runtime/races.rs`, from `prepare_world`, after `begin_as_race`
with the form's race or its look's body's): the class (subclass and picks) and level as `recruit`
does for a classed party member (the levels whose choices the definition doesn't make wait for the
level-up window), the stat block's scores (final), proficiencies and languages into the world, and
what the hero's rules don't derive into `WorldState.person.own` (`HeroOwn`: the maximum hit points
as an offset to `player_max_hp`'s rule, so levels add to the set value; the walking speed,
darkvision and senses text, resistances / immunities / vulnerabilities and condition immunities,
read by `hero_speed_ft`, `darkvision_ft`, `sense_of`, `player_defenses`, `apply_player_effect`).
Armor class stays the gear's and class's; the stat block's attacks, actions, spellcasting, CR, size
and other speeds are ignored for the hero (its tab and *Rules* card say so), and the class's
starting equipment isn't given: the player character's own equipment is. The project check warns
when, with the creator off, the player character has no class or no stat block.

**World maps** (0.38, `worldmaps.rs`, `runtime/travel.rs`) sit above the maps: a `WorldMapDef`
(`defs/world_maps.ron`) is a picture measured in points, its `Place`s (a map and a spawn each, at a
point) and `Route`s (two places, the points between them, a time in hours or days, a terrain and
`Needs`). The travel screen is a modal state like the map screen (`Game.windows.travel`, `update_travel`
before `update_world_map`, the world paused, quick save and load inside it); it opens from a
`ZoneKind::WorldExit` (appended) on entering it, from `Action::OpenWorldMap` (appended; its
`travel_to` starts the journey at once, the needs ignored) and from the scripts' functions, which
queue that action. What the party knows and where it is are `WorldState.travel.known_places` (places
beyond those `known` from the start), `world_place` and `journey` (all serde defaults: older saves
load). `discover_places_here` runs at the end of entering a map. A journey is a `Journey { hours,
done }` advanced by `journey_step` in steps cut at midnights and, on a route in days, at each
day's end (`Route::walked_between`: 8 hours walked, the rest a camp ending in
`long_rest_effects`); each step moves the clock (`advance_hours`, the crops' watering), counts the
march (`survival::march_hours`, the forced march's saves) and the survival rules
(`update_survival`, after `travel_meals` has fed the party from the bag before midnight). The
animation takes 2 to 8 real seconds whatever the hours; a key or a click finishes it. A loaded
save with a journey has no screen: `update_travel` opens it again once the map is entered and the
fade is over, and the journey goes on. Arriving is a plain `transition` to the place's map and
spawn; leaving the screen without travelling puts the hero beside the exit zone (`beside_point`)
and takes the zones he stands in as entered, so the exit doesn't fire again. Places, routes and
exits are checked by editor-core's `problems.rs` (`world_map_problems`; a world map leads to its
places' maps in the reachability of maps).

**Encounters and events on the way** (0.38, part 2; `runtime/roadside.rs`) hang off the journey's
steps: `journey_step` ends its steps at `road_next_point` (a point event's hour, a stretch to roll,
an hour something rolled happens at) and calls `road_points`, which runs what is due and stops the
journey for it. The chances are `Journey.rolls` (`Roll { what, next, at }`: `what` empty for the
encounters, else a chance event's id), rolled lazily one stretch of `every` hours at a time with
`srd::dice` (`roll_stretch`: the stretch's share of a chance per `every` hours, `1 − (1 − p)^(len /
every)`; the hour it happens at is rolled inside the stretch), so a save between stretches keeps
what was rolled and a seeded game rolls the same. The table is the route's `Encounters`, else its
terrain's (`WorldMapDef::encounters_of`); `RoadEncounters` (not saved: tests and autoplay) forces
or forbids it. An encounter picks its group as an encounter zone does (`encounter_group_seeded`,
seeded from the dice) and stores it in `Journey.fight` (`RoadFight`: battle map, spawn, foes zone,
the group still standing, `clear`); the party goes to the battle map by a plain `transition`, and
`road_map_entered` (from `enter_map_now`) places the monsters as entities `spawned_by` the
reserved `ROAD_FOES` (never saved one by one: `road_sync` writes who still stands into the fight
before a save) on tiles of the foes zone within reach of the hero (`JOIN_TILES`). The fight starts
in `update_roadside` once the fade is over, after the arrival's autosave, so loading that save
starts it again. A won fight sets `clear`; the battle map's *World exit* zone (`road_exit_entered`,
asked before `open_travel`) then takes the road on (`fight` cleared: `update_travel` opens the
screen again as for a loaded journey), and with foes standing it is a flight, like getting away in
the fight (`turns::next_turn` sets `roadside.got_away`) or a step onto it during the fight
(`update_walk`): `Journey::turn_back` reverses the walked part of the line, `back` stops all
further rolls and events. Leaving the battle map any other way ends the journey. Events
(`RouteEvent`: `When::Share` / `After` / `Chance`, a common event and / or a script function,
conditions, `once` keyed `world:WORLD/ROUTE/ID` in `WorldState.story.fired`) are pushed to the action
runner; `roadside.event` holds the journey (and refuses saves: it isn't saved) until the runner,
dialogs and windows are done. Their functions change the journey through `Journey::delay_by` (a
`delay` waited before walking on), `turn_back` and `detour` (the walked line plus a straight leg to
the new place: `line`, `leg_share`, `leg_from` keep the mark's way drawn and the share of the way
the point events count in). No new `Action` was needed: the event sheet runs the functions with
*Run script*.

**Mounts and vehicles** (0.38, part 3; `vehicles.rs`, `runtime/vehicles.rs`) live only on world
maps: a `VehicleDef` (`defs/vehicles.ron`, a library asset whose picture is a file of its own, which the
library carries) has a `kind` (`land`, `river`, `sea` or the creator's own word) and a
`Route` lists the kinds that travel it (`vehicles`, empty = `foot` and `land`: a road), so two
places may be joined by several routes and the way's kind picks one (`WorldMapDef::route_for`; the
story's `travel_to` takes the foot route first). The party's vehicles are `WorldState.travel.vehicles`
(`OwnedVehicle`: definition, world, place, upkeep days `owed`), each waiting at a place; a journey
made with one carries `Journey.vehicle` (`JourneyVehicle`: owned or passage, what was paid) and
`vehicle_arrived` moves the owned one to the journey's end (also when turned back, to its start).
A place sells `Passage` (a fare per hour of the route's own time, days counting 24 hours; `hire`
only changes the word). The travel screen offers the ways (`ways_there`: on foot, each owned
vehicle waiting here, each passage, each with its route, hours = route hours / speed, cost and why
it is refused: seats, load, money); `Travel.way` is the one chosen (default: the first not refused,
in that order), and confirming pays (`pay_way`) before `start_journey`. On a vehicle the forced
march doesn't count; the camps of a route in days stay. The encounter tables of a journey are
`encounters_of(route, vehicle)`, the one place that chooses: the route's (else its terrain's)
under the roll `""`, the vehicle's under `@vehicle` (`VEHICLE_ROLL`), beside or instead of it
(`TableUse`); both are rolled as before and fought on the terrain's battle map. Upkeep
(`RulesSettings.upkeep`, off by default) is paid up front for each day begun on a journey (plus
the days owed), and with `Upkeep.waiting` at each midnight for each vehicle that waits
(`update_upkeep`, `WorldState.travel.upkeep_day`); a day that can't be paid is owed, and the vehicle's
next journey is refused until all of it can be. New fields and the `GiveVehicle` / `TakeVehicle`
actions (appended) have serde defaults: saves of parts 1 and 2 load without vehicles.

**The world map's document** (0.38, part 4; the editor only, the engine's types unchanged) is a
world map's tab (`studio/src/worlddoc.rs`): the picture on a pan-and-zoom `worldview::Canvas` in
the world map's own points, the places and routes drawn over it, the Outliner and a form from the
field schema beside it (`schema::PLACE_SECTIONS`, `ROUTE_SECTIONS`; the world map's own form shows
`WORLD_MAP_OWN_SECTIONS`, which leaves places and routes to the document). Every change is a
function of `editor-core/src/worldedit.rs` (`Workspace::world_place_add` … `world_thing_set`),
also the commands `world.*` and the agents' `edit_world_map`: `world_change` clones the
definition, changes it and names the step, so a change is one step of the definitions' history; a
drag keeps where the dragged thing is in the view and changes the definition once, when it is let
go. Hit tests are in screen points (a place 10, a point 7, a line 7); several routes under the
pointer are cycled by clicking the same picture point again. A place's id is renamed with its
routes' ends and the passages, and refused while anything outside the world map names it
(`world_place_users`: zones, triggers and entities of every map, definitions and quoted script
text), as following those would need the renames of `refactor.rs` for a pair (world, place). The
world commands are left out of the menu bar (the palette has them). The project check's
`document_problems` adds what drawing gets wrong; the World view's `survey_world_maps` gives each
world map a card with its places and where each leads, and world-exit ways (`Link.via`) are drawn
to their place on that card, once per zone and place.

Events: `fire(event, source)` collects matching triggers (definition, instance, companion and
visitor triggers), checks `once` keys in `world.fired` and the conditions, and pushes the actions
to the `ActionRunner` (`events/runner.rs`). The runner handles waits, `If`, variables and items
itself and sends the rest to `Game::execute`, which answers Continue, Block (a dialog, a walk) or
Insert (more actions). Scripts (`script/`) run in a Rhai engine limited to 2 million operations
and 64 call levels; the `WorldState` is moved into the script context and back around each call.
Queued script functions (`say`, `walk_to`, …) become actions on the runner; immediate ones read and
change state directly. An action switched off in the editor is the variant `Action::Off { action }`
(appended, rather than a field on every action): the runner skips it, and `walk` / `walk_mut`
enter it so renames still follow. A line run in the developer console that fails is kept with the
script errors (`ScriptHost::report`, as `console LINE: …`). With `RUSTPG_PERF` and in dev games
(the Play tab, `--dev`) every call is timed per function (`[perf] scripts` lines); a function whose
third call takes more than `SLOW_CALL_MS` (4 ms), or one call a whole frame, is named once in the
script errors, since a slow hook each frame otherwise makes a slow game with no hint why.
Each queued action carries an `ActionCtx` (the trigger's owner, the item used, and since 0.44 its `subject`: who set
the event off, a `Who` or nobody, from `Game::actor()` for talks, zones, locks, searches and
loot, from the item's user for *Use item*; `runtime/speaker.rs`). The subject travels with the actions a choice, an `If`
or a script inserts. Conditions about a character go through `ActionHost::member_condition`, which answers them from an
`events::speaker::Speaker` (a snapshot of the member: bag, block, spells, classes, alignment) and leaves the party's
(flags, money, quests) to `Cond::eval` on the `WorldState`; actions that give, take, heal, teach or cast act on the
member. Scripts get the same snapshot (`ScriptHost::set_speaker`): the "player" functions read it and `give_item` /
`take_item` queue the actions that change the member's bag. `WorldState.speaking.name` (not saved) is the name `{speaker}`
expands to. The hero's own things a member lacks (sex, god, contagions) stay the hero's.
Script hooks (`hooks.rs`, `ProjectConfig::hooks`) turn this around: the engine calls them.
`Game::hook(name, map)` (`runtime/hooks.rs`) runs the functions of a hook in priority order (an
entry switched off, `HookDef.enabled`, is skipped) through
`ScriptHost::call_hook` (200 000 operations each), passing each the map the one before returned, and
pushes the actions they queue onto the runner (kept even while the runner runs: `update` appends the
stand-in runner's queue). Call sites check `hooked(name)` before building a map, so unregistered
hooks cost nothing. Shop prices are drawn every frame, so `buy` / `sell` run when the trade window
opens and after each trade, into a price cache (`ShopUi::hooked`) that `shop_rows` reads.

Plugins (`plugins.rs`) are folders `plugins/<id>/` beside the project's own content. The editor
never merges them: its Scripts & plugins page (`studio/src/pluginspage.rs` over editor-core's
`plugins.rs`) adds, removes, orders and configures them (`ProjectConfig::plugins`). The game merges the
enabled ones when it starts (`plugins::apply` at the top of `Game::new`): their hooks join the
project's, their menu entries the title and pause menus, their definitions the database where the
project has no definition of that id (file paths made relative to the project), and their script
folders are compiled after the project's (`ScriptHost::set_extra_dirs`, also on hot reload);
`plugin_param` reads the parameters. Exports add the enabled folders' files; libraries get the
starter's plugins in `open_library` (`plugins::sync_from_files`, by version).

A plugin's **keys** (`PluginDef::keys`, 0.38) are the game's bindings beside the engine's actions
(`keys.rs`'s `Act`), kept apart because they are content: `plugins::game_keys` gives the
enabled plugins' keys with the project's defaults (`PluginRef::keys`: another key, or `off`),
`Game::new` hands them to `input::set_plugin_keys`, and the player's choices are `Settings::plugin_keys`
(`plugin/name` -> a key with its modifiers, an `input::Chord`). Each frame `runtime/plugin_keys.rs`
says where the player is (`input::place`: exploring, a fight, a window, or none in menus, dialogs,
events and while typing) before the windows take the keys, and calls the function of each binding
pressed there (a held one every frame and once when let go) at once, its queued actions going to
the event runner. Clashes are counted where both keys count (`Act::places` against `KeyWhen`): on
the Controls page with the player's keys, in `release::check` with the defaults
(`input::default_clashes`). A key is a chord, one key with Ctrl, Shift or Alt: a plain key counts
with Shift held (Shift is the run key) but not with Ctrl or Alt, and a chord with Alt also clashes
with the action on its plain key, which fires as well. The minimap's N, an engine action in 0.37, is the Minimap plugin's key
since: its HUD element hides while a flag is set (`HudElement::hide_flag`).

Quests described in the quest editor (`QuestDef::giver`, `offer`, `steps`, `rewards`) are played
by `runtime/quests.rs` as ordinary actions: talking to a character (`interact_entity`, after its
own *Interact* triggers) pushes a Talk step's lines plus a *Quest* advance / complete, or the offer
(dialogs, a *Choice*, an *If* with *Quest* start; built by `QuestDef::offer_actions`), or the
giver's line; Conditions steps are checked every 0.25 s while the runner is idle; Reach steps on a
zone *Enter* or an interaction with the stage's target. Every quest change goes through
`quest_changed` (`runtime/journal.rs`), whose `Step::Insert` runs `QuestDef::follow_up` right after
the *Quest* action: the old step's done actions, the new step's start actions, the rewards.

### Rendering and assets

**The world in three dimensions** (0.39, *In three dimensions*; `render/scene3d/` over
`gfx::scene`): the one way the game and the editor's map view draw. The frame still
walks what stands on the map in its depth order (`Game::draw`, the editor's `scene.rs`), but between
`scene3d::begin` and `finish` nothing standing is drawn: it is collected, `set_anchor` numbering each
thing in that order. 3D props and buildings are their meshes (`scene3d::prop`, kept on the card once
per model, `Models::still_mesh`), blocks are boxes with their picture on each face, props drawn as
pictures and everything else upright are cards in the upright plane at their feet (`card`), figures
and 3D items on the ground are their live poses (`figure`: `Cell::live`, the pose's bones skinned on
the card, `Models::figure_mesh`), lit windows' panes are marks, and what is drawn flat then (arrows,
spells, the hit flash, a figure in a bed, crops) is captured as triangles
(`gfx::scene::begin_capture`). `finish` draws them through `gfx::scene` (one draw per model with its
copies as instances, 32-bit indices so a mesh of any size is one draw, a depth buffer, 4x MSAA or a
picture twice as large) into a picture of its own laid over the screen; the camera is the isometric
view's own projection (`view_matrix`), so a mesh lands where a picture of it would. The ground is part
of the scene (`ground`: its chunks with their materials and edges, the 2D ground's own shader
functions), and what lies flat on it (flat decorations, ground patches, the fish) goes into a picture
the screen's size (`flats_begin`) laid into the terrain. A prop drawn from a model while the flats are drawn (the map's *Flat* layer, a flat prop) is no picture: `Assets::draw_prop` hands it to `scene3d::lying`, and `begin` takes it into the scene as a mesh lying on the ground (`lying_matrix`: turned about its box's middle so its thinnest measure is upright, pressed to `LYING_HEIGHT`, 0.6 px; lit as the ground faces the sky, `vs_main`'s `extra.z` −1; casting no shadow, and left out of what pushes cards forward). What is marked on the ground (a fight's
tiles, zones, traps, the editor's tools) is drawn after the scene, over everything. The depth buffer
decides what the depth order decided by hand, with two exceptions that keep the look of the pictures:
what is faded over the hero is drawn after everything, blended once, and a card drawn after another
one in the depth order is pushed toward the camera just far enough to be in front (`card_bias`); that
is why the depth sort stays (`draw_sort`). **Water** (0.41, `render/water/`, a material with
`MaterialDef.water`) is drawn by depth instead of by its picture. A field of the map's water (a
texel a ground cell, 8 px, on every map, since 0.41) is made on a thread beside the frames
(`GroundRenderer::water_field`, keyed by the ground's edition and a hash of the decorations' places
(0.42: `Ground::edition` is which ground it is, a number a ground gets when it is made or read and its
copies keep, and its last edit, a number no other edit of any ground in the program gets; so whether
the ground changed is one comparison a frame, where the key hashed every chunk's counter before); the
arrival starts it during the fade-out, `Game::prepare_drawing` waits until something of it can be
drawn, `GroundRenderer::water_drawable`; the game's first map and the pictures of a map wait for the
detailed one). It is kept by blocks of 16 x 16 texels: only the
blocks with water or a deck and a ring of eight round them hold numbers, each on a page of 18 x 18
(a texel of its neighbours round it, so the card's filtering at a block's edge reads what one texture
over the whole map would), the dry ones share page 0; a table at the texture's corner (a texel a
block) says where each block's page lies, and the shader looks it up (`field_page`). The numbers are
the same as one texture over the whole map would hold (a test compares them texel by texel), at most
48 MB (else a texel for 2, 4… cells; the Wilds take 34 MB, the harbour 0.6). On a map larger than 512
cells a side a coarse field (8 cells a texel, 30 ms) comes first: the arrival shows the map with it,
and the detailed one replaces it when it is done (0.6 to 0.8 s on the Wilds). The coarse field's
banks are up to a texel of 64 px off (stepped shallows, foam out in the water), so it is drawn as
water of one depth with no foam (its flow, material and bed kept), and the detailed one's depth near
the banks, shallows and foam fade in over 0.6 s from that (`Field::detail_from`, carried in the
globals' field flag). The two fields are never blended as pictures: that would bind both, and the
scene's eight texture slots are all used. Meanwhile the last field of the same map stays. When only the
decorations change (the editor's map edits; in the game they don't change), the field keeps its
numbers and only the blocks within reach of what moved are made again on the thread
(`Made::restand`; a test: mended equals made anew), then their pages alone go to the card. When the
ground changes in the editor (its map view calls `GroundRenderer::mend_water`: the field is kept with
a copy of the ground it was made of, `water::build_to_mend`, with room for an eighth more pages), the
frame asks the map's ground for the chunks whose last edit differs from the copy's
(`Ground::changes_since`, a comparison a chunk) and hands them to the thread, which mends the field
(`Made::regrid`, 0.42): it takes the changes into its copy, finds the blocks whose sampled values
changed, and makes again, with the same code as a whole field, every *island* of blocks they belong to
(the field's blocks joined by their sides). An island is the unit because the numbers of a texel
depend only on its own island (the distance runs, the neighbours, the walks through the water that
give a water body its flow's way and the ground seen through it never cross a block outside the
field), and the flow of a water body needs the whole body: so a stroke at a river's bank makes that
river's island again, and nothing else; a stroke that reaches no block of the field nor its ring makes
nothing again. The blocks round what changed take or give back their pages (a free one from the room
left; none left: the field is made anew of the copy, on the thread), their borders are refreshed, what
stands in the water is mended as above, and only the pages and the table that changed go to the card
(`Field::mended`, the same texture). Undo sets the cells back through the same edits, so it mends the
same way. Tests: `regrid_is_making_anew` (strokes, undo, random strokes: mended equals made anew a texel
for a texel, the pages it says changed are all that changed) and the play test
`a_ground_stroke_mends_the_field_on_the_card` (the field read back from the card). Measured on
2026-12-15 (debug, NVIDIA, the Wilds: 65,528 decorations, 18,163 blocks in 125 islands, the largest
1,065): a stroke at the largest island's bank 80 to 116 ms on the thread and 2 to 6 ms of upload in the
frame (was 857 to 983 ms and 25 ms, plus 1.6 to 1.9 ms copying the ground in the frame), a stroke far
from the water 14 ms and nothing sent; the key 0.11 ms a frame (the decorations' hash; was 0.8 to 0.96
ms). In the game the ground doesn't change and the field is made whole as before. The
numbers: the signed
distance to the bank and to what stands in the water (exact Euclidean distance transforms,
`ground::distances_to_outside`), a stream's share of its width (faster in the middle), its
direction along its own course (the structure tensor of the bank distance, so its middle line shows no
herringbone), how much it runs (the fourth byte, 0.42) and the material and the bed's material (the
nearest bank's ground; beside a sea with surf the land's texels hold the sea's material, so the surf
runs up the sand). Decks count as water. **Which way the water runs** (0.42, `water::flow_ways`, the
maintainer's decisions of 2026-12-18): the bodies of water (texels joined by their sides, in the map's
order) each get an outlet, and the course's direction is turned toward it along the cheapest walk
through the water (`through`, an integer Dijkstra, costs 5 and 7): a body the creator marked still
(`Map::water_ways`, `WaterFlow::Still`) and one that reaches no edge of the map and has no way set (a
pond, a lake) is still, only the wind moving it (the circling of 0.41 came from a walk that met
itself); a way set (`WaterFlow::Toward`, a point and a bearing: one arrow a body, kept in the map's RON
`Meta`, the study's proposal A) takes as outlet the water farthest ahead of it from its point; without
one, a body with a wide part and fewer than two stretches at the map's edge runs toward its widest
place (a brook into its pond), else toward its south-east edge stretch (a river crossing the map).
Runs = 1 in a stream's width, 0 beyond `STREAM.1` (wide water never runs). The ways are hashed into the
field's key, so setting one makes the field again. **The wind** (0.42, `map::Wind`, a map setting with
the weather's override in `WorldState.maps.wind`, *Set wind*, `set_wind`; heavy rain raises it,
`Wind::with_weather`; none indoors or in the dark, `Wind::blowing`): the scene's water row 1 holds its
way, row 5 its strength (and whether the map has a sea with surf); it drifts the ripples (faster and
choppier with white caps as it rises), sways the trees (`scene3d`'s `swayed`: faster, farther and a
lean along the wind in a storm) and slants the rain and drives snow and fog (`render/weather.rs`,
`rain_velocity`). **The sea** (`WaterLook::sea`, atlas row 10's green: 0 no sea, 128 a sea without
surf, 255 with): a long swell travelling with the wind, waves coming in toward every shore, a deeper
blue far out and a haze at the map's edge; with `surf` (on by default) the waves break into white water
along the shore, run up the bank and leave it wet (`sea_shore`, the land side of the shore, lit at
night only by the moon and the lamps). The scene shader's `surface` hook (the 2D ground shader's is
plain) mixes the bed seen through the shallows into the deep colour, two drifting ripple layers (the
flow along the field's direction, the wind's drift on still water), foam at the banks, the sky of the hour with a sun glint (rows of
the scene's globals; not in caves or under a roof), rain rings, and, with the player's *Water
reflections*, a half-size picture of what stands drawn again mirrored under the water's plane (a
second `gfx::scene::Scene`, its view flipped, no lamps or shadows, `mirror_cut` throwing away what is
under water) broken by the ripples; that pass runs only when the field says water is on screen.
What stands in water fades below the waterline (`submerge`). The lamps' streaks are a side pass
(`Kind::Glow`, the chunk quads with `fs_glow`) added after the light map (`scene3d::draw_glow`), so
the night doesn't dim them. The water output is divided by the terrain's shading beforehand so the
blend between water and bank stays linear (the zigzag shore of the study was the bank's shading
switched off where water was evaluated). The device's limits (§3): 16 textures in the fragment
stage, of which group 3 holds eight (`gfx::scene::EXTRAS`, all used), `textureSampleLevel` and
`textureLoad` only. **Decks** (0.40, `decks.rs`, `runtime/decks.rs`): the ground
stays one flat plane and every rule stays on the flat map's tiles (collision, paths, occupancy, fights,
saves); only the drawing rises over a prop walked on (`PropDef::walk_on`: a height, a shape along its
facing, `decks::profile`). `Decks::of_map` takes a map's scenery decks when it is entered and
`refresh_decks` adds its placed ones with the occupancy each frame (nothing at all in a project
without such props: `Loaded::deck_defs`). After `set_anchor` the draw calls `scene3d::raise(h)` with
the height under what is drawn (`Game::drawn_lift`: a figure or item at its feet, a prop at its
footprint's middle, never a deck itself), and `finish` moves that thing's meshes, boxes, cards, loose
triangles and figure up by it in world space (`Capture::lifts`); a card's depth key keeps the
unraised feet, so the depth order is the flat map's. What is drawn on the ground in screen space (a
fight's tiles and path, the pointer's marks, quest markers, bars over heads, areas) goes up by
`decks::lift(h)` on the ground (`Game::on_deck`, `deck_shift`, `above`); a lamp's light by
`decks::raised_light`; the camera's target by the hero's deck. The pointer finds the top it sees
(`Decks::seen_at`: the ground point whose raised top is under the screen point, a few steps along a
ramp or an arch; the nearest wins), in the game (`mouse_world_at`, `seen_on_screen`) and in the
editor's map view (`scene.rs`'s `decks`, `mapview/input.rs`). Walking onto a deck over water needs its
tiles *Walkable* (`CollisionOverride`); Problems warns (`problems.rs`, `deck_problems`). **The sun** (`Sky::of`, `sun`): on an *Outdoor* map east
at 6, 50° high in the south at noon, west at 20, the moon's faint shadow by night; a map whose sun
stands still (`MapLighting.fixed_sun`) and maps inside have the fixed sun (`FIXED_SUN`: compass 257°,
57° up, the direction the pictures before 0.39 laid their shadows in; `status`: `inside@257/57`). A
shadow map from the sun (2048², drawn again only when something in it moved or the sun stepped), the
ground under it `GROUND_SHADE` dark; a faint patch under what stands beside it (`contact_share`), at
full strength without the sun's shadows. A prop whose `PropDef::shadow` is off (a door in its wall,
a window's glow, wares on a stall) casts none: its `set_anchor` is followed by `casts_no_shadow`,
which keeps its mesh, box or card out of the shadow map, and it gets no contact patch
(`draw_prop_contact`). Lamps light the faces turned to them (`lamps` in the shader, over the light
map's circles). **What glows** (glTF emissive): `Model::load` reads a material's
`emissiveTexture` times its `emissiveFactor` (and `KHR_materials_emissive_strength`, a feature of the
`gltf` crate) into `Model::emissive`, an image over the same UVs as the colour texture (for a model
without textures a palette row beside its parts' texels; a model whose materials glow nowhere has
none), which `model::compact` keeps (the first material with an emissive texture wins, as the colour
texture's first). The emissive travels with its texture (`Texture2D::set_emissive`, set by
`model_texture`), so no mesh, instance or draw carries anything new: the scene's main pass binds
group 1 as the texture and its emissive (`Gpu::scene_layout`, `Texture2D::scene_bind_group`; the
downlevel limits allow four groups, all used), a draw without one a black 1 x 1 texture, and `fs_solid` / `fs_faded`
add `emitted` after `solid_light`: past the sun, the ambient, the lamps' faces and the shadow map, but
still under the light map's multiply. So a glowing part fares as a prop drawn as a picture does
(`fs_card`: lit by none of the scene's light, only darkened by the sun's shadow, then multiplied by the
light map, in whose circle a lit prop stands), which is how the pictures' lamps and fires stayed
bright. No bloom, no extra pass; adding black leaves a model without emissive byte for byte as
before. **Faces seen edge-on** (0.41): a thin card of a model (the half-cards of
`scripts/art/props/trees.py`'s crowns: four round the axis, turned in quarters, so two stand
along the view on every placed copy) seen nearly edge-on was rasterised as a one-pixel sliver of its
texels squeezed together, a faint line down the crown. `fs_solid`, `fs_cut` and `fs_faded` drop a
fragment whose face's geometric normal (`edge_on`: the cross of the world point's derivatives) is
within `EDGE_ON` (0.06) of square to the camera's direction (`Globals.camera`; none in the shadow
views, whose camera is zero). Nothing is culled in the scene, so a closed mesh's faces behind a
grazing one fill its few pixels; the shadow passes are left as they are. Kept by
`scene3d::tests::a_card_seen_edge_on_leaves_no_line`; the forest's frames per second were the same
within the noise of a shared card. **Wind** (0.41): a prop with `PropDef::wind` (world pixels its
top sways; the model trees, snowy pines and reeds) is drawn by `prop_in_wind`; `finish` puts the
sway, the foot's height and the model's height into the instance's `skin` (unused by still meshes;
zero for everything else and on a map lit *Indoors*), and `vs_main` and `vs_shadow` move each point
sideways (`swayed`) by the sway times its height's share squared, two slow waves phased by where the
prop stands, on `Globals.time.x` (the frame's clock: a fixed step repeats it exactly in tests and
kept pictures). A state with a model of its own (a stump) is drawn still (`Assets::draw_prop`). The
normals, the boxes the cover and the clicks use stay the still model's: the sway is a few pixels.
Kept by `scene3d::tests::a_prop_in_the_wind_sways_from_its_foot`. *Shadows* and *Smoothing* are the player's (Options › Graphics, `set_choices`): on
with a graphics card, off on a software renderer; `RUSTPG_3D_AA`, `RUSTPG_3D_SHADOWS` and
`RUSTPG_3D_SHADOW_SIZE` override them for a run, to compare on one machine. Outside the scene a live
pose is drawn through a pass of its own (`figure_picture`: the game's windows, portraits, the
creator), and the pictures the editor and the tools keep (thumbnails, the workshops,
`Models::sheet`, `bust_image`, item icons, the bestiary's sketches through `Models::still`) are
drawn by the same pass into a picture of their own or read back (`live_picture`, `parts_picture`,
`live_stills`), lit as the game's windows light figures (the shader's `Still::Lit`), without a ground
shadow. A model's frame (`layout`) is a figure's, 1.1 times its height wide; a pose's picture grows
past it by what sticks out, and `Models::sheet` (the props' pictures, `model_sheet`) gives a still
model cells as large as it draws (`sheet_cell`), a figure twice its frame. **What left with `3d-cleanup`** (0.39): the old drawing (`RUSTPG_3D=0`): poses rendered at the view's density into an atlas of pages drawn as sprites (`pose_px`,
`PX_STEPS`, the page budget `ProjectConfig::model_atlas_mb`, *Character pose memory*), the sheared
ground shadows of pictures and still models (`SHADOW_SHEAR`, `draw_prop_shadow`), the joined
buildings' depth-only occluders (`Model::occluder`, `shadowless`), `iso::prism_cover`, the draw
limits of one model (`DRAW_VERTICES`, `oversize`), and the developer variables only it used
(`RUSTPG_MODEL_DEBUG`, the atlas shown; `RUSTPG_3D_SUN`, the sun's mode; `RUSTPG_3D_LAMPS`).

**Chasms** (0.43, `render/chasm.rs`, the look study of 2026-12-18 in `target/kept-pictures/chasm-study/`): a material
with `MaterialDef.depth` > 0 is a hole. Its fields (`depth` in world px, `floor` = `ChasmFloor` Dark / Lava / Water,
`deadly`, `fall_dc` 12, `wall_texture`) are ordinary `#[serde(default)]` fields of the RON material, nothing in the
map's postcard part changed. It is unwalkable by the simplest rule: `MaterialDef::walking()` says *Low* for a chasm
whatever `walk` holds, and `MaterialTable::of_defs` takes that, so the tiles block walking and routes but not sight and
shots (and `map_kind` *Auto* is *Void* for the map screen). The ground shader (`fs_terrain`) discards the chasm's cells
(the material table's info row 13 = the chasm flag and floor code; `chasm_mask` follows the soft edge's line so the rim
and the walls meet); the floor is drawn as Terrain instances at −depth (a rectangle a run of chasm cells, per chunk;
`chasm_floor`: dark, lava with the material's own picture and its glow, or water through `water_surface` with the
mirror off, `sunk`); the walls are Solid meshes built on the CPU by marching squares over the 8 px cells, a chunk at
a time (`build_chunk`): rows from the rim down (`ROW` 14 px), each pushed out by noise growing from nothing at the rim
to `ROUGH` px at depth (tapered near the map's border so the edge skirt stays straight), normals smoothed with a
ring of one square of the neighbour chunks so chunks meet without a seam, a vertex shared by key. Between two chasm
materials the wall starts at the shallower floor. A skirt (a flat wall down to the deepest floor) only where a chasm
cell lies on the map's edge. The walls are textured triplanar (`chasm_wall`: the wall picture or the built-in rock,
`rock_picture`, made once a project on the CPU, 512 px of Worley facets and grain, with a second copy blended in by
noise to hide its repeat) and darkened with depth; lava lights them from below in the glow pass (`water.wgsl` `fs_glow`,
also at night). The cache (`Chasms`) is keyed per chunk by an FNV hash of the 3 x 3 chunks' `Ground::chunk_edit`
(the unique edit number of a chunk), so a stroke in the editor builds only the chunks round it again. The scene's
plane under the chunks lies below the deepest floor on a chasm map, the shadow box (`light_matrix`) reaches down to
it so the sun's shadows fall in, the chunks seen are widened north and west by 1.25 x the depth (the camera sits to
the south-east: a sunk point shows 1.73 x its depth further toward it), and what is sunk past the map's south and east
edges is discarded (`chasm_past_edge`, the map's size in the globals' `earth.w` / `key_color.w`). Measured on
2026-12-18 (debug, NVIDIA, 1280 x 720): a ravine of 14,508 wall vertices builds in 6 to 9 ms (the study's walls had
81k), a two-chunk stroke in the editor 5.7 to 9.2 ms; the built-in rock 109 ms once (debug); the frame's scene3d
0.15 to 0.18 ms with the chasm on screen, 0.16 ms on the same map without it.

**Why the map stays flat** (0.43, decided by the user on 2026-12-18 after a study of walkable 3D terrain, prototype `feature/depth-study`, not built on):
walkable height (cells per tile per level, a height field beside the map, a cut round the hero under a bridge) brought too many problems, so dramatic land is scenery round
a flat map: chasms and ravines (above), cliff and mountain pieces placed *Along a line* (`map.along`) as an unwalkable border, bridges as walkable props, and a ship as walkable
props on a flat sea. Left out on purpose: raised areas built from paint, a backdrop beyond the far edge (the map ends in the background colour), hills that never fade (they fade
like any prop; a never-fading one would need a prop field), and tall mountains on the near sides (they fade over the hero as a grey veil, the worst picture of the study).

**Falls into chasms** (0.43 part 2, `runtime/chasms.rs`): `ground::chasm_tiles` makes `Loaded.chasms` (a tile is a chasm
when at least half its cells are and the collision layer leaves it *Auto*; a bridge's tiles are not). Every push goes
through `force_move` (spells, waves, cages) or `push_away` (shove, Push mastery), which stop at the edge and hand the
creature to `pushed_to_chasm` with an `Edge` (no save, a DC of the push's, the chasm's own); the fall is
`fall_into_chasm` (falling dice of `movement::fall_dice`, the *Fell* trigger, then either `lost_in_chasm` =
`combat::defeat_gone`, a defeat without corpse, or a creature at the bottom: `WorldState.place.in_chasm` /
`EntityState.in_chasm` = the rim it fell from, saved). At the bottom it is sunk in the drawing (`decks.rs` lift minus
the depth), frozen outside fights, and in fights reachable stays its own square and `chasm_apart` takes melee,
opportunity and readied attacks away. In fights a chasm tile is one more gap of `reachable`'s long jump (so the AI
jumps it like any drop); the hero's moves over one are asked first (`offer_fight_jump`). Outside fights the hero's
leap is planned by `mouse::plan_leap` (straight runs of chasm tiles in four directions, a run-up of two tiles) and
played by the existing route jump (`RouteStep::Jump`). A flying hero's collision and routes ignore chasm tiles
(`tile_solid_flying`); NPC fliers outside fights do not (their routes are the plain walker's). A safety net
(`over_chasms`) drops a non-flier found over a chasm cell (a flight that ended there).

**The smooth renderer** (0.37, the look study's variant A with variant C's shadows and grade): no
texture of the world is sampled nearest any more (since 0.39 figures are meshes in the scene, above);
textures' and pictures' card textures are linear (`render::texture`),
their clear pixels given the colour beside them when decoded (`Image::bleed`, so filtering draws no
fringe), sheets of 2x and more with three mipmap levels (`sheet_texture`; `TextureDef::scale` up to
`SHEET_SCALE_MAX` 8). The ground (`render/ground.rs`) packs each material's frames into a slot of
its own size (a power of two up to 1024, `slot_for` / `pack`, halving the largest pictures until the
atlas fits the device's largest texture) with four mipmap levels; the shader samples a material at
`MaterialDef::texels` texels per world pixel, filtered by hand (four fetches of the level the
screen's footprint asks for, wrapping inside the frame), breaks its repetition on soft materials (a
shifted, mirrored copy blended in by noise 90 world pixels across, brightness varying by noise 230
across), and shapes edges from the 4 × 4 cells around the pixel (cubic B-spline weights per
material, so a soft edge fades over about half a tile, wobbled by noise only between none and all,
which keeps it continuous where the cells are all one material and the shader takes its short way);
*Straight* materials keep the cell under the pixel; *Round* ones (0.38) cut a hard edge at half of a Gaussian-weighted share over the 5 × 5 cells round the nearest cell (σ 0.9 cells: the cubic B-spline share of the 4 × 4 cells, tried first, left circles faceted), anti-aliased by the screen's footprint, their rim a border just outside; a soft material with a rim gets a firmer edge, a
band of the rim's colour and lighter shallows (the look study's water rim). The cell textures carry
two cells of the neighbours' border (132 × 132). The patches under what stands are soft: figures'
blobs 0.55, props' contact patches 0.45, both at `CONTACT_WITH_SUN` (0.45) of that beside the sun's
shadows (0.39: the shadow map casts every other shadow). After the light pass and the weather,
`render/grade.rs` copies the screen (`gfx::screen_copy`: a texture-to-texture copy into one texture
kept the screen's size) and draws it back through a grade (a gentle S-curve, warmer lights, cooler
shadows, 6 % more colour, a vignette of 20 % at the corners), before saves' thumbnails, photos and
the HUD; the editor's map view is not graded.

**Texture detail follows the view** (0.42, `render/detail.rs`): the game keeps on the card only the mipmap levels
the map view can show. A `detail::Plan` is the player's *Texture detail* (`settings::TextureDetail`) and the view's
scale in physical screen pixels per world pixel (`iso::normal_scale` × *View size* × the camera's zoom, photo mode's
zoom; in eighth octaves rounded up, with 2 % to spare). The ground's atlas (`build_atlas`) halves each picture as
often as `Plan::ground` says, from its density (`MaterialDef::texels`, the second texture's and the detail
picture's derived), the levels its shader would never pick (it rounds `log2(density / scale)`: halving the picture
and its density in the info table gives the same pixels; whole frames only, `fit_skip`). A model's texture
(`Loaded::detail_skip`) leaves out the levels a figure never needs for one texel per screen pixel where it stands
largest: its density is measured from its mesh (`texel_density`: per triangle, the lower tenth by area, palette points
left out) per world pixel at its height and the largest scale a character draws it at (`Models::drawn_most`), the
upright footprint √2 larger than the ground's (`Plan::standing`); recoloured looks are recoloured first and reduced
after (`TextureJob::make`, `Levels::of` with a first level of its own). The plan is part of the atlas's key, of a
texture's key and of a pose's, so another plan makes them again. Close views draw at full detail while they show
(`Models::set_close`: the dialog's bust of 72 points and more, the creator's figure, the paper doll); their textures
go 120 frames after the last. A model that let go of its picture (no colour features, `Loaded::lets_go`) has only its
map texture then: the close view draws that one, asks for the full one (`CLOSE_WANTED`), and `Models::close_textures`
reads the picture again beside the frame as a plan change does (in the frame on a fixed clock); such a texture goes
120 frames after no close view showed its model (`CLOSE_REREAD`: the hero's HUD portrait, a close view in every frame,
would keep it otherwise). `Game::follow_detail` takes a finer plan at once and a coarser one after two seconds
(`detail::next`) or at a map change (`settle_detail`). An atlas whose only change is the plan is made on a thread
(`GroundRenderer::remade`) while the one before is drawn, and not at all when the plan leaves out the same levels of
every picture (`Measure`, `skips`: the key only takes the new plan). The models follow the plan the same way
(`Models::follow_plan`, each frame from `begin_frame`): they draw with the plan they last *took* (`APPLIED`, by
thread), and every texture on the card keeps how it was made (`Loaded::recipes`: its look without the detail
(`base_key`), the levels left out, the size drawn, its colours), so a new plan lists the textures it wants with other
levels (`remake_jobs`), makes them on a thread (`remade`: a picture let go of is read again through the loader's own
work, `Models::rework`, the model's file as `Need::Model` reads it), sends them to the card three a frame
(`ADOPT_PER_FRAME`) and only then takes the plan (`take_plan`): poses of the plan before are forgotten (live ones 30
frames later: a figure past the frame's budget of new poses shows one of them meanwhile), the textures another of the
same look replaces go, and `detail_stamp` tells the scene's still meshes to take their new textures. A texture kept
with other levels than the plan wants (made by a job asked for before) marks the models stale and is made again the
same way. A remake no longer wanted is told to stop. On a fixed clock (`detail::fixed_clock`, `RUSTPG_FIXED_STEP`)
both are made in the frame, for pictures that are the same every run. The editor, its Play tab (`shared::enabled`)
and tests use `Plan::FULL`. An atlas made for another plan goes to the card a part a frame (`ground.rs` `Upload`, at
most 24 MB a frame; the whole village's at full detail took 16 ms of a debug build's frame, now six frames of about
2 ms), the one before drawn until all of it is there; on a fixed clock in the frame, as before.

*The project's textures* (`render/texturedetail.rs`; until 0.42 called sprite sheets, `sheetdetail.rs`): gfx's `Texture2D` has a logical size (`from_mips_as`): a texture made
smaller than its picture says the picture's size in `width()` / `height()`, so every source rectangle, the cards'
texture coordinates and the sizes draw code counts with stay in the picture's pixels (`reduction()` says by how much;
the sheets' half-texel inset follows it, `inset_for_sheet`). At load `texturedetail::sort` reads what names each sheet
(`refactor::textures_named`, the renaming pass collecting, on a copy of the definitions with the props' pictures, beds'
covers, crops and buildings' pictures taken out): a sheet only props' pictures, covers and crops name, of 2 texels per
world pixel or more, follows the plan (`Follows::skip` = `Plan::standing` of its scale, held to levels that keep its
frames on whole texels; padded to whole texels first with clear pixels of the edge's colour; its mipmaps are the
whole texture's from the first kept on, no further, or the sun's shadow of a tree, alpha-tested, loses its gaps). A
sheet only buildings' pictures name (their walls, roofs and openings, read from their files by `building.rs`) gets no
texture at load (`SheetPicture::texture` is a `OnceLock`): it is made when something first draws it, in that frame
(`made_now`, `map step=sheet_on_the_spot`: a script showing it). (Until 0.42 the pictures of prop states drawn as 3D
models waited so too, 239 sheets of the example: such a state names no sheet now, below.)
Anything else naming a sheet (windows, the skin, portraits, icons, the title) keeps it whole; *Show image* shows a
reduced sheet from its smooth copy, whole. `Assets::follow_sheet_plan` (from `follow_detail` each frame) makes the
textures that leave out other levels at a new plan on a thread (from the picture in memory or its file), sends three
a frame to the card in place of the ones before (`Arc::get_mut` on the picture: the game's are its own); a finer plan
reaches every texture made. In the example 263 of 439 sheets wait (the 24 sheets only buildings name among them,
46 MB, never drawn: their textures were never sampled), 42 follow the plan. Not reduced: building atlases (their
`DENSITY` of 4 is 1.8 / 1.3 / 0.9 texels a screen pixel at 720p / 1080p / 1440p, so *Automatic* can't leave a level
out; *Half* and *Quarter* could, but a finer plan would then have to build every building of the map again from its
files), item models, the interface's sheets.

**Maps on parchment** (0.37, `runtime/parchment.rs` over `mapdraw.rs`): the map screen and the
minimap are no picture of the game's drawing any more but a drawing made from the map's data, north
up, from straight above, into a render target at twice the pixels per tile it is shown at (lines
drawn as shapes come out smooth at half size; the map screen's at its zoom, made again when the
zoom changes, the minimap's at its own). Per band of 32 tile rows: the paper (the skin's
`MapLook::paper` repeated, or paper the game makes from the paper colour), then the ground: the
CPU turns the band's ground cells (plus a margin of four tiles, the map's edge repeated there)
into three RGBA masks, a channel per kind (`MaterialDef::map_kind`: water with bridges, ways,
paving, fields; floors, rugs, sand, rock; void, bridges, and the chamfer depth into water and into
void in tiles), softened about a third of a tile so the cells' steps curve; an ink shader samples
them filtered, so every line is the 0.5 level of a mask or a depth, as wide in shown pixels as it
should be (`fwidth`), the patterns (waves, dots, ruling, hatching, planks along the depth) in
picture pixels and the edges moved a little by noise as a hand would. Then the props as `Thing`s
by their feet (`PropDef::map_symbol`): shapes for buildings (hitbox = footprint, roof hatched along
the ridge), walls (pieces' shared edges left out, `open_edges`), fences, furniture, doors, bridges;
frames of the skin's symbol sheet (`MapLook::symbols`, `MapSymbol::PICTURES` order; or a sheet the
game draws once in the inks) for the rest, trees thinned (`mapdraw::things`). What is drawn on the
screen over it: names in the map lettering (`Role::Map`: the project's font, else IM FELL English
Italic built in, `text::LETTERING_FONT`, then the windows' font for letters it lacks) with a paper
halo, placed greedily apart (`place_labels`; a dropped one shows under the pointer), the quests'
red flags, the player's red pin, cartouche, compass; the fog of war as a second shader drawing the
paper again where the fog texture (one texel a tile, filtered) says unexplored, with a smoky band
at its edge. The minimap fits a map smaller than its tiles across whole (`minimap_view`).

**The journal on parchment** (0.37, `runtime/journal.rs`, `runtime/rolls.rs`): the same paper,
inks and lettering (`parchment::draw_paper`, `worn_edge`, `Role::Map` for every text of the
window), the pages' names as lettering with the open one in red ink; layout constants in pixels,
the heading's sizes fitted per language (`heading_with`, tested against the nine languages' strings
with the lettering font's own advances). The bestiary's picture is an ink sketch
(`render/sketch.rs`), made once per creature and look on the main thread and kept as a texture in
the journal (`Journal::sketches`): `Models::still` puts the idle pose together as every pose
is (`posed`: the body, the pieces it wears, what it holds, carried),
turns it (`sketch_yaw`: by the pose's own extent, animals from the side), takes its drawn bounds
seen 18° from above, and renders it at twice the shown size, as large as the frame's room allows
(at most `MAX_SCALE` times the game's size), into three targets read back (unlit colours,
normals, depth with its own near and far; drawn by the scene's pass, `scene3d::live_stills`, the
shader's `Still` modes). `sketch::ink` then draws on the CPU: the silhouette
smoothed and outlined (wider on the side away from the light), lines where the depth steps
toward the viewer and between strongly different colour areas, diagonal hatching whose width
grows with the shadow (crossed where darkest), small dark spots filled, shrunk by two. The fit is
by construction (the picture is the drawn bounds); `tests/play/bestiary.rs` renders every starter
creature and checks it. The People page reads the project's maps once for the friends' looks
(`find_faces`) and draws their busts tinted toward the paper.

`render/ground.rs` draws the ground (above), textures draw at their feet (`Assets::draw_texture_at`;
decorations by chunk, `DecorIndex::near`). Characters are 3D models (below); figure sheets of 0.17
load as plain textures. `render/lighting.rs` renders the lights into a
half-resolution target (ambient colour, one additive glow per light in view) and multiplies it
over the scene. The ambient colour comes from one function, `lighting::ambient(MapLighting, hour)`
(the light pass, the map view's *Light*, stealth's `light_level`): *Outdoor* goes from white
towards the map's `night_color` (moonlight `MapLighting::MOONLIGHT` = the fixed numbers of before
0.36.2, not written into map files) by darkness × (1 − daylight), with the warm dusk and dawn tint.
Lit windows (0.36.2, `BuildingShape::lit_windows`) are worked out from a building's openings
(`building::Placed::windows`): each casts a small light on the ground outside (left out where a
building hides that ground on the screen, `building::map_glows`, so a far wall's window doesn't light
its own roof), and its pane is only marked over the window in the world pass, in the screen's alpha
and no colour (`Assets::draw_lit_windows`; 0 = the pane shows: `lighting::pane_mark`, by
`LitPane::draw_marked`, at its strength: the windows' glow times how see-through its building is
drawn, faded over the hero; the alpha under it is set to 1 first, `lighting::pane_base`, since a faded
building drawn there left less and the pane would be lit brighter than its house); whatever stands in
front of it, drawn later, writes its alpha back. The multiply leaves the screen's alpha alone, and
`LightPass::draw_with_panes` then draws the panes, their picture's glass lit
(`building::lit_picture`), where the alpha says they show (and sets it back to 1), so they keep their
colours at night exactly where they are seen, without a depth buffer. A pane is drawn once (until
2026-12-04 the world pass painted its colour too, which the light map darkened but not to nothing,
so a half-lit or faded pane counted twice). Windows glow only on a map with darkness
(`window_light` is 0 where `ambient` is `None`), and the game and the map view's *Light* run the
light pass whenever there is darkness, so no marked pane goes undrawn. `Assets::load` loads every sheet and material texture up front (materials' average
colours for overviews; the pictures decoded side by side, the textures made on the main thread); a
missing image becomes a checkerboard. The game's own binary (`Assets::load_for_game` with sharing off: the
editor's Play tab keeps everything, its pictures are the editor's) holds a picture once (0.42, *Pictures held once*):
once a sheet's texture is made it keeps of its image only its size (`SheetPicture::width` / `height`), a mask of its
drawn pixels for the sheets props show (`SheetPicture::cover`, made beside the decoding) and the whole image for the
sheets of buildings' doors and windows (`Assets::lit_sheet` lights them from it at night; small pictures);
`render::keeps` decides. *Show image* draws a sheet without mipmaps with its own texture and reads a mipmapped one's
file again for its smooth copy (`Assets::smooth_copy`). The ground materials' pictures are let go of once the first
map's atlas is begun (`Assets::let_go_of_ground_pictures`; their colours and frames stay, a picture that didn't load
stays as its stand-in, so it is said once): `AtlasInputs::files` (`ground::GroundFiles`) names their files and
`ground::build_atlas` reads those its map needs again on its thread (`map step=ground_read`), holding them only while
it is made; the way back to the map before takes its atlas kept on the card (`KEEP_ATLASES`). The editor (`Assets::load`) reads every 3D model too, side by
side, since it lists every model's problems; the game (`Assets::load_for_game`) reads them on
demand (*Loading and threads* below). In the editor's process
(`render::shared::enable`, called by `Workspace` with a graphics device) loaded things are shared:
a sheet's picture (`SheetTex` derefs to an `Arc<SheetPicture>`: texture and image, which the game alone lets go of) and a model's
`Core` (`Loaded` derefs to an `Arc<Core>`: the mesh, clips, texture, fit; its own pose textures and
binds stay per owner) are kept in `shared::Cache`s by id with what they were made from (the
definition, a rig template's, each file's modified time, length and path: `shared::Stamp`) as weak
references. A later load (the Play tab's `Game::new`, the editor's own `reload_assets`) takes them
when nothing changed and reads the rest; nothing is kept that no one holds. A model changed in the
editor (`Models::set_def`) is copied first (`Arc::make_mut`). Items' 3D models are shared the same
way since 0.36.2 (`ItemMesh` derefs to an `Arc<ItemCore>` kept by file and stamp; its texture is
per owner). Sounds and building models are not shared: each `Game` makes its own. Sharing took the
time a play-test in the editor needs to make its game on the example from 2.0 s to 0.16 s (measured
before every item had a 3D model; 0.78 s since, 0.22 to 0.31 s with 0.36.2's loading, most of it
the sounds). Code that writes a file the game loads calls
`sys::file_changed(path)` after the write (the stamp counts it by `sys::changes_of`, so a rewrite of the same length
with the old modified time is still read again). The game's own binary never enables it: it loads as before.

**Loading and threads** (0.36.2). The simulation (`Game::update`) runs on one thread in one order;
loading is done beside it, and its results are handed over whole. **Only the main thread makes
textures**: gfx's context is a thread-local of the thread that opened the window (`get_context`
panics anywhere else, a test in `gfx/src/texture.rs` keeps it so), so workers make CPU data only
(`Image`s, a model's `Core`, an item's `ItemCore`, decoded sounds) and the main thread makes the
textures from it (`texture_for`, `SheetTex`, an item's texture when first drawn). The pieces:
`threads.rs` and `render/loading.rs` (`run_side_by_side` = scoped threads of the standard library over a list,
`threads_now` = the cores less one, at most 8; `Loader` = a queue of things to make, worked off by
background threads (`THREADS_BESIDE` = 2); a thing asked for is made once: still queued, the asker makes it; being
made, the asker waits for that worker; a failure is handed over like a result and said once).
`Game::new` reads the first map before the pictures, `runtime/needs.rs` lists what it shows (its
characters' models with their pieces and held or worn items, its props in every state, the items
on it, its scenery, the player), and `Assets::load_for_game` decodes the sheets and materials side
by side and makes `Models::lazy`: the mannequin at once, the first map's needs side by side (its
buildings among them), every other model and item model queued beside the frame (`Models::begin_frame`
takes what arrived). The building props' models are never queued beside the frame: a `BuildingKit`
(the building props, the sheets their pictures are on, the loader's reader) builds one on the
loading threads when a map that shows it is needed (`Need::Model("@building:…")` from `needs.rs`, by
`need` / `need_beside` / `get` like any model), exactly the model `add_buildings` makes at once: a
building depends only on the definitions (its shape, the shapes of the buildings it joins, read from
the props, not from built models) and the sheets' pictures. The sheets it decodes and the pictures it
cuts are kept while the buildings asked for are being built (a map's houses share walls and roofs)
and let go of once they are all in (`Models::building_arrived`); a building is let go of with a left
map's models and built again when needed again. With `RUSTPG_LOAD=asked` (`loading::only_asked`: the engine's
play tests set it, `tests/play/common.rs` `start`) nothing is queued for later maps and a sheet's file
is read for its size alone until something draws it (`waiting_picture`; one whose drawn pixels a prop's cover asks for
is still decoded). The play tests also draw most frames for nobody (`gfx::set_unseen`, said by
`common::frames`): the game updates and draws in every frame, so what its drawing finds out (the
outline, what the pointer finds, the cover) is as ever, but the card gets no work for the screen's
picture (`Batch::flush` leaves the screen and its layers out, `scene3d::finish` the scene, `lighting.rs`
and `grade.rs` their passes); pictures of their own are still made. Each thirtieth frame is drawn whole;
a test that reads the screen (`common::picture`, which refuses an unseen frame) says
`common::see_every_frame`, the tests about loading (`start_whole`) have every frame drawn, and
`RUSTPG_PLAY_SEEN=1` does it for all. A saved game's thumbnail and a photo are always drawn. The editor loads a model when it is first shown
(`Assets::load_on_demand`, `Models::on_demand`: nothing queued beside the frame, buildings built by the
kit as in the game): a map tab asks for its map's needs side by side before its first frame
(`needs::map_needs` with the inactive things the editor draws too), a character's card for its look's
(`needs::look_needs`) beside the window (`need_beside`, the card drawn when they arrived:
`thumbs::Thumbs::figure`, which asks for a repaint), every other question loads its model through
`get`. The definitions are the editor's to change (`Models::set_def`): a model not loaded yet is
loaded with the definition of the moment it is read, one edited while a worker read it is made over
when it arrives (`made_model`). Loading the art again (`Workspace::reload_assets`) loads the models
that were loaded (`Models::loaded_needs`) at once again, the shared cache (`render::shared`) giving
back those whose files did not change. What asked every model before asks without loading them: the
project check reads the animations of a model not loaded from its file's JSON chunk
(`model::clip_names_in_file`, cached by the file's stamp in `Problems`), `Models::error_of` says a
model's load error only once it was tried, and `Models::check_all` (`check.models`) reads every
model on the loading threads and keeps nothing. `RUSTPG_MODELS=all` loads everything at once
(`Assets::load`, `Models::load_shared`) as before. Each `Models` question about a model (`has`, `look_of`, `frame_size`, `pose`…)
goes through `Models::get`, which loads one not arrived yet there and then (`OnceCell` slots per
id), so every answer is the one a model loaded at once gives, whatever the threads did; entering
a map (`enter_map`) loads its needs side by side first (`Models::need`); once the loaded models
hold more than `LET_GO_ABOVE_MB`, entering a map lets go of those neither it nor the map before
shows and loads nothing more beside the frame (`Models::let_go`, §8 *Memory*); loading beside the
frame also stops as soon as what arrived holds more than that, a map about to be entered still
getting what it asked for (`Models::take_arrived`: with the buildings no longer all built at the
start, a game starting in a small map read every model of the project before the next map). A model without colour
features has one texture for every look and every body it is worn on (`texture_key`), so the game's own
binary (`Models::lazy` without `shared::enabled`) takes its picture out of the `Core` it alone holds into
its `Loaded` (`Loaded::with_picture`; a core still held elsewhere keeps it) and lets go of it once that
texture is made (`Loaded::keep_texture`, from `texture_for`, `adopt_texture`, `adopt_still_texture`; a
building's mipmaps made ready where it was built go with it). Everything reads the picture through
`Loaded::image`; a model let go of is read again from its files, picture included. A model with colour
features keeps its picture (a look may recolour it at any time), as the editor and its Play tab keep
every one. The sounds' headers are
read on a scoped thread beside the pictures and models (`Audio::load`, itself side by side); a sound
goes to the mixer only when it first plays (§8, *Audio*). `Pack` reads a data.pack's file by seek with its own file
handle, so workers read packed games too.
A texture's `SheetTex` cuts frames in image pixels (`frame_w`, `src_rect`) but every draw function
draws them at `world_size()` = image size / `TextureDef::scale`, so high-resolution (2x) textures
take the same place as 1x ones; code that needs a frame's size in the world uses `world_size()`
or `texture_size()`, never `frame_w` (the editor's thumbnails take a frame's part of the texture in
image pixels, `SheetTex::region`).
What a character does is an `Anim` (`render/character.rs`: walk, idle, attack, hurt, an extra clip);
`paperdoll.rs` picks it (`player_anim`, `npc_anim`: attack phase, `RtEntity.fighter.hurt`, moving,
breathing) and `Game::look` / `Models::look_of` say which model draws it: the look's model, else the
mannequin (built into the engine,
`models/mannequin*.glb`, unless the project has its own). Held items (`hands.rs`): `in_hands` says
what is in which `Hand` (the weapon or the tool of an activity, the left hand's item, or a carried
prop in both); an item is drawn only as its 3D model (`ItemModel`; without one it is held, not
shown). A carried prop is drawn as its own model (`hands::carried_model`: its first state's) by
`render/model/posed.rs`'s `carried_prop`: upright in front of the chest at the hands' height, at its map
size but no side longer than `ARMFUL` of the figure, turned with the figure's facing (not the
clip's own turn); a prop drawn from a picture isn't shown. What a figure plays for what it holds
is chosen in the runtime, not by the renderer (`runtime/paperdoll.rs` `held_anim`, 0.38): carrying,
`carry` standing and `walk_carry` walking; out of a fight with a long weapon in hand
(`Weapon::long`), `rest_spear` and `walk_spear`; each only where the model maps it
(`model::HELD_ANIMS`, offered by the editor), else the plain idle and walk (the arms swing on
beside a carried prop). They play as an `Anim::Extra` on the clock, as `sneak` does, and the walks
turn toward a diagonal as the plain walk. The kit's clips (`clips.py`: `Carry`, `Walk_carry`,
`Rest_spear`, `Walk_spear`) are its idle and walk with the arms placed: a *Grip* item lies along the
fist's thumb axis, so `Rest_spear` turns the right fist's thumb up, its forearm no steeper than 30
degrees down (`out_of_fist` turns an axis running back along the forearm round), and keeps the
fists more than 0.3 of the height apart (closer, a long weapon in both hands lies along the line
between them). An activity's tool is drawn in the hand like any held item; the *Read*
activity draws its flat book only when its tool isn't an item with a 3D model
(`runtime/activities.rs`, `flat_book`). For items `render/model/`
builds each hand's frame (grip point, thumb-side grip axis, forearm direction) and
`model::hold_rotation` turns the item's handle direction and front onto it by its `HoldStyle`
(*Grip*: grip axis and forearm; *Upright*: up and the facing; *Hang*: down and the facing; *Strap*:
up and the facing turned outward). `model::estimate_hold` guesses grip, handle and front from the
mesh along its `main_axes` (the tightest rectangle in its main plane), with slice widths from
triangles clipped to each slice. A pose's frame is the model's standard frame grown by whatever
sticks out of it (a spear, a swung arm; in steps of 8 px): `Cell::base` is the standard frame inside
the cell, so map drawing (anchored at the feet) is unchanged and UI boxes (`draw_in`, `draw_part`,
the editor's previews) show the standard frame at their size, held items reaching past it.
**A model's texture** goes to the card when it is first drawn (`texture_for`, `model_texture`: its colour bled into the clear texels, six mipmap levels, its emissive's levels). It wraps as the glTF sampler of its first textured material says (`Model::wrap`, `model::texture_wrap`, gfx's `Wrap` and a sampler per wrap), but only along an axis whose texture coordinates leave 0..1: a model made against the clamping the engine did before keeps it (0.41). For buildings that work is done where they are built instead (0.40, *The weak spots that remain*; the game builds a building when a map that shows it is needed since 0.42, the editor all at the start): `add_buildings` builds their meshes and pictures, then makes each a model with its texture bled and its further levels (`Levels`, `Image::mip_chain`, `building_core`) side by side on the loading threads, `BuildingKit::build` the same for one building on a loading thread; the first frame that draws one only uploads them (`Texture2D::from_mips`) and drops the levels. Measured on the village square (release, `RUSTPG_PERF=1`, a crafted save, three runs each, 2026-12-09): the first frame 249 to 259 ms before, 160 to 163 after (a first cold run 385; these with the change's first version, which held the full levels), and on a busier machine 332 to 338 before against 210 to 211 with the version kept; the buildings' step at the start 43 to 47 ms longer by 33 to 50 ms, side by side; about 30 to 60 MB more held until the buildings are drawn. Other models' textures (a Meshy prop's 1024² about 4 ms) were still made when first drawn; since 0.41 those of the props and decorations in and round the view are made while a map is entered (*The first frame*, below), the rest when first drawn: their levels would be held as long as a model is, for every model loaded.
**The first frame** (0.41). What only the first drawing of a game or of a map used to make is made
before it, behind the loading or the fade, so no frame after either is longer than an ordinary
one by more than a few milliseconds (measured in §8, *Measured baselines*). While the game is made
(`Game::new`): the scene's pipelines on two threads from its first line (`Game::prepare_drawing`;
a cold driver cache took 300 to 600 ms for the terrain's alone, in the first frame; the water's
reflections draw with the one-sample ones, made there too: measured on 2026-12-15 with a cold cache,
NVIDIA and Mesa's Intel driver, on 28 cores and on two, the 29 pipelines were made before the
first frame and no frame of the village's first 40 s made one, `load pipelines_ready`,
`draw step=pipeline_on_the_spot`; the editor makes them the same way when it starts since 0.42, where
its first map tab made seven on the spot, 840 ms, and its first reflections three, 19 ms), the first
map's ground atlas on a thread beside the sheets and models (`Assets::load_for_game_with` calls
back once the materials are decoded); entering a map (`enter_map`, `Game::prepare_view` in
`runtime/arrival.rs`) makes the ground in view (its atlas when none was made ahead, the chunks'
cell textures, the water's field) and the still models in and round the view (their shapes for
the see-through cover on the loading threads, `scene3d::prepare_models`; meshes and textures to the
card); last, the game's first frame is drawn once and thrown away (`Game::draw_ahead`: the scene's
first pass, the live figures' first poses, the HUD's letters), its picture covered by the first
real one. A map change does the same during its fade-out, a step a frame (`Game::prepare_arrival`:
the map read beside the frame, its atlas on a thread, its models asked of the loader first, then
the still meshes round the arrival on a thread and sent to the card a few milliseconds a frame,
the recoloured textures of the figures it places and of the items they hold made on a thread too,
`Models::texture_jobs`, side by side on that thread since 0.42, and adopted a few milliseconds a
frame, its water field, its minimap's picture begun: `runtime/minipre.rs`). The map's models are
those of what it places, the creatures its spawners and encounters can place included
(`needs::Needs::map`, 0.42; the editor's list of a map's needs leaves those out). Only what needs
another part waits for it: the models and the water field are begun in the step after the map is
taken, beside the atlas (0.42: the field's kinds of the materials come from their definitions,
`ground::atlas_kinds`, the same as the atlas's), and the arrival is ready once all of them are,
the atlas on the card included. `RUSTPG_PERF` says each stage as it is reached (`map
step=arrival_stage`); measured on 2026-12-15 (release, NVIDIA) the textures' thread was the longest
part into the village and the harbour (about 0.5 s of the 0.75 with its jobs one after the other;
side by side the arrival takes about 0.3 s), the atlas into the forest and the Wilds. What is left of
them when the map is entered is made side by side in `prepare_view` (`Game::figures_ready`). While
the fade covers the screen (`COVERED`, 90 % black) a frame makes live poses only for 4 ms
(`Models::set_covered`: a figure not posed yet shows its fallback for a frame or two behind the
black, and nothing at all once the budget is spent), the models the maps left behind are let go of
in the update after the one that entered the map (`let_go_due`; at the start at once), and the
freed pages go back to the system on a thread. The screen stays black up to `ARRIVAL_WAIT` (1 s) longer when that isn't
done at the black point (a debug build reads the village in about 300 ms, more than the fade's
0.25 s); during that black nothing but the fade runs (`Game::update` returns after `fade_out`:
no keys, no windows opened, no time passing), and the frame drawn ahead puts the screen's
interface scale back as it found it (the editor's dialog preview draws into the same screen). Kept by `tests/play/first_frame.rs` (no clocks: the frames after the game is made and after
a map change make no pipeline of their own, `gfx::scene::made_on_the_spot`; a map entered has its
ground and models in view made before its first frame, `Game::ground_ready`, `models_ready`).
**The loading sign** (0.41, `runtime/loadsign.rs`): when the black after the fade-out lasts longer
than `ProjectConfig::loading_sign.after` (0.5 s), the title of the map ahead (`Game::map_title`,
translated) and three dots lit in turn fade in over it (0.3 s), drawn through `skin` with the HUD's
font, and fade out with the next map's fade-in; status `loading_sign=MAP:A`. `RUSTPG_ARRIVAL_HOLD`
(`Game::hold_arrival`) keeps every change's black at least that long, for scripted pictures and
`tests/play/loading_sign.rs` (fixed steps, no clock). While a map change's fade covers the screen
(`Game::hud_under_fade`: its cover above 0, no window of the game's own open) the HUD layer (the
portrait and bars, the companions' rows, the clock, the script's HUD elements with the minimap, the
timers, the action bar and the buttons: `Game::draw_hud_layer`) is drawn before the black instead of
after it, so it fades out and in with the map; `the_hud_goes_with_the_black_of_a_map_change` reads
the screen in the black. Measured without a hold (debug, the runs of
*A map change's first second* in §8): the arrival is ready 60 to 160 ms after the black, so the
sign showed in none of the 9 changes to the village and the forest; before those changes one of
the 9 waited 518 ms and would have shown it.
**Items on the ground** (dropped, placed, loot) are drawn from their 3D model too, as a still model
`@lying:<item>` made from the item's mesh when it is first drawn, a live pose in the scene casting
the sun's shadow, with a faint contact patch (`Assets::draw_item`, `draw_item_contact`, `item_rect`:
the box it is pointed at in, at least 0.75 of a tile), shared by the game and the editor's map view;
without a model the icon is drawn. How an item
lies is derived, not a field (`model::how_it_lies`, `lying_rotation`, from its hold data and its
mesh): **long** (its length more than twice the rest, not hung or worn on the back: a sword, a key,
a scroll) along the ground on its widest side; **flat** (its thinnest measure under 0.55 of the
middle one: a shield, a book, a coin) on its face, the front up; **else it stands** (a potion, a
lantern, a backpack), the handle up (a *Hang* item's down), the front to the viewer. It is drawn a
quarter larger than in the hand (`LYING_SCALE`), its longest side at least 10 px (`LYING_MIN`: a
ring at hand size can't be seen), turned 20° from the screen's axes; placed items turn with their
*Facing*. Item icons are rendered from the models by the same rule (`Models::render_item_icon`,
through the scene's pass, `scene3d::parts_picture`, outlined and un-premultiplied for the file;
each into its own file `icons/items/<id>.png`, the command `assets.render_icons ITEM…` many at once), so icon, model
and the thing on the ground agree; the content test `different_things_have_different_icons` lets items share a
picture (the same pixels) only when they share a model.
**Icons are picture files** (0.42, `icons.rs`): an item's `icon`, a ranged weapon's `projectile`, a spell's and an
achievement's `icon`, a character's `portrait` and `moods`, a vehicle's `picture`, the settings' `player_portrait` and a
placed character's own `portrait` each name a PNG of the project (at most 64 x 64; `icons/<kind>/<id>.png` by default),
no frame of a sheet. The 0.41 sheets that held only icons (`items`, `icons_*`, `spell_icons`, `portraits`, …: 21 in the
example, 24 in the starter library) were cut into files once and removed. A file is the unit everything already moves
by: the library's bundles and packs carry it (`library::asset_files` through `icons::named`, renamed `_2` on a clash
like any file), the starter's update compares it per asset (`starter_update::own_files`), exports take every PNG in
`icons/`, the cleanup counts a named one used and an unnamed one stray (`unused::ASSET_DIRS`), a rename moves the file
at the default place (`Workspace::icon_follows_rename`). The game reads them all at load (`render/icons.rs`: decoded
beside each other on the loading threads, packed in rows, tallest first, onto pages of at most 2048 x 2048 with 2 px
between them and the edges bled; one draw call a page, linear filtering) and draws them through
`Assets::draw_icon_in` (a grey square with a lighter frame stands in for a missing one: no error at load, the
editor's Problems list names it). They are not part of the texture detail plan (always whole) and not shared through
`render::shared`: the Play tab builds its game from the files, so a picture saved in the editor shows the next time it
starts. Shots: `runtime/combat.rs` `ShotLook` is a spell's frames (`fxp_*` sheets, animated, unchanged) or a weapon's
picture, drawn rotated at its own size in world pixels (the slim arrow 22 x 5; before, a 32 x 32 frame).
**Textures and sprite sheets** (0.42, *Sprites are textures*): what was a "sprite sheet" in every name is a
*texture*, a picture file the engine draws: `TextureDef` in `defs/textures.ron`, files in `textures/`, `TextureRef`
(`texture`, `frame`, `w`, `h`), `RefKind::Texture` ("texture"), `Arg::Texture` / `IdKind::Texture` in the script API,
fields that name one called `texture` (props' and states' `texture`, crops' stages, `ParallaxLayer`, `Picture`,
`TitleLogo`, `NineSlice`, `Cel`, `FxSprite`, the *Show image* / *Show picture* actions). A texture cut into frames that are
played or picked (effects, emotions, a skin's parts, a crop's stages) is still called a sprite sheet in texts, and
`FxSprite` (the frames of a sprite sheet animated by *Play effect* / *Fly effect to point*) keeps its name. No aliases
are read: a project of 0.41 names `sprites/` and `sheet:` and has to be renamed by hand (CHANGELOG, **Breaking**). The
map format kept its number: maps store these names only in the RON part (`Meta`), and the example's were rewritten.
**A prop drawn as a model has no texture** (0.42): `PropDef.texture` / `PropState.texture` (a frame of a texture, drawn on the
map) are only for states without a model (`model_at(k)` empty: painted trees, flat decals, markers; a block's faces); a
state drawn as a model, a building's included, names none (both default empty, left out of the file). The prop's
`picture` is a file like an icon (`icons/props/<id>.png`, up to `icons::PROP_MAX_SIDE` = 256; `RefKind::Prop` is one of
`icons::KINDS`, so the icon block, renames, the library and packs carry it) that only the editor shows: `icons::files`,
what the game packs, and exports leave it out. Without one the editor's thumbnail is its model (`Thumbs::of`: the
model's still pose, the same as a `Model`'s card); *Render from model* (`assets.render_prop`,
`Workspace::render_prop_pictures`) renders the first state's model at twice the world's density into the file. What
read the picture's *size* reads the model now: `Assets::prop_height` (the box the hitbox and `ModelDef.height` make on
the screen, as `prop_rect` has it, the model needn't be loaded) and `prop_lift` (two thirds of it: where a light without
its own `offset` sits); the gathering bar stands over `prop_drawn_height` (the mesh's highest point taken over the model's middle, `scene3d::drawn_top`: a tree's crown cards reach higher on the screen at their clear back corners than the painted top); housing's footprint of a flat model prop is its
hitbox. The example's and the starter's lamps got their light's `offset` written at the conversion, so every light sits
where it sat. A model that fails to load (`Models::error_of`) is drawn as an opaque magenta box on the hitbox, `ModelDef.height`
high (`Assets::draw_stand_in`, `scene3d::block` without a texture), said once (`[render] prop …`, `Assets::stand_ins`)
and in the editor's Problems; one still loading draws nothing.
3D characters (`model.rs`, `render/model/`): a character is drawn from the rigged glTF of its
`ModelDef`. `Model::load` keeps the skinned mesh, the node tree, the
skin's joints with their inverse bind matrices and the clips (`add_clips` adds those of other files,
matched by node name); `pose` samples a clip (stepped at the clip's fps by the caller) into world
matrices and removes the root's horizontal motion. `render::model::Models` puts a pose together
once (`PoseReq`: look, `Gear`, animation, time, facing): the mesh turned to the facing plus the
clip's alignment (`facing_of`: square to the hips and shoulders) and `ISO_TURN`, the pieces it wears,
the held items' models at the hand bones (the grip axis is the hand bone's thumb-side axis, found in
the rest pose; laid out by `hands::held_with`) and a carried prop, seen 30° from above (busts: 20°,
close-ups of the head bone). What it gives is a `Cell` (`Cell::drawn`, `feet`: the pose's box in
the model's standard frame, `layout` at `PX` = 2 image pixels per world pixel). **Live** in the
game (`Models::set_live(true)`) and while the scene captures: `Cell::live` holds the meshes
(`FigureMesh`: a model's, a piece's, an item's, kept on the card once) and their bones, which the
scene's shader skins (`vs_skin`, every figure's bones of a frame in one storage buffer, three
`vec4` rows a bone: `gfx::scene`); a live pose
is kept by its key (model, colours, gear, animation, frame,
facing) and costs a few kilobytes of bones. **A picture** for the editor and the tools
(`Models::picture`, at the density asked; `pose` when not live): the same parts drawn once by the
scene's pass into a render target of its own (`scene3d::live_picture`), premultiplied by its alpha,
kept until the pictures take `PICTURES_MB` (96 MB), the one drawn from longest ago going first; at
most `RENDERS_PER_FRAME` (24) new ones a frame, a pose not drawn yet showing a nearby one. Vertex
colours: since 0.37 `Model::load` reads a primitive's `COLOR_0` into `SkinVertex::color`, white where
it has none, and every path that makes vertices of a model passes it on (a pose's body and pieces,
carried props, held and lying items through `ItemCore::colors`, item icons, rig fits, still models),
so texture × vertex colour shows a shade baked into the vertices, the figure kit's ambient occlusion,
while colour features still recolour the texture's exact colours. A model's mesh has 16-bit vertex
numbers: `Model::load` refuses one of more than 65,535 vertices. Model textures load in full colour,
downsized to `model::TEXTURE_MAX` (1024; 0.36 reduced them to 32 colours), and go to the GPU with
mipmaps and their clear texels bled (`model_texture`); colour features pick exact shades of them
(`recolor.rs`: each shade by its brightness relative to the feature's middle shade), so a model
with features keeps a texture of few colours (the figure kit's); models without textures get a
palette texel per material. A feature with a **mask** (0.41, `ColorFeature::mask`) works on painted
textures instead: the mask picture is read where the model loads (`feature_masks`, with the masked
texels' mean colour), and `texture_for` tints the masked texels by chosen / mean per channel
(`tint_masked`), blended by the mask. **Shared textures and tight files** (0.41): `ModelDef::texture` names a
picture of the project (`models/textures/<digest>.jpg|png`) that `render::model::read_one` reads with `model::texture_file`
(decoded and downsized exactly as a texture inside a file is) in place of the file's own; the file's image then has only a
`uri` (for other programs; the engine reads the definition's picture) and no bytes. It is one of `ModelDef::files`, so it
travels with the model (library, packs, the starter's update, the slim export, renames). `model::tighten` stores a file more
tightly without changing what it shows: a linear or step track's keys that the kept keys round them give again, sampled as
`model::sample` does, within `KEY_TURN` (5e-5 rad) or `KEY_MOVE` (1e-5 of the largest translation or scale in the file; translations were what moved joints most) of
the track's own are left out (first and last always stay, so a clip's length is kept), rotations become glTF's normalized
shorts (`read_clips` makes rotations read from integers unit again), all of it in one new buffer view (tracks with the same
kept times share their time accessor): a joint of the starter's figures moves by at most 1.4e-4 of the figure's height (test
`tightened_clips_pose_the_same`), a body's clip file keeps 44 % of its bytes; meshes, skins, textures and weights are copied byte for byte and what nothing reads
goes. `model::compact` (imports) tightens the same way and no longer re-encodes a texture that is small enough. The command
`assets.compact_models` (agent tool `compact_models`, run by the kit's `apply.py` after every build) tightens every model,
clip and item file of a project and moves a texture that several model files carry byte for byte into one shared picture
(`model::inner_texture`, `texture_outside`); a file one of whose models already names a texture is left as it is. The agent tool's
`files` (`Workspace::compact_model_files`) limits all of it to the files named: `apply.py` gives it the kit's, so a project's own
model files are not touched. On the
kit's figures (2026-12-13) that took the starter library's model files from 572 MB to 415 MB plus 9 MB of shared pictures (the outfits of the three
builds of a body each carried the body's painted 1024 px texture; the clip files' keys were sampled every frame).
**Builds by bone scaling** (`ModelDef::bone_scales`) are kept
as one matrix per scaled node (`Core::shape`, `shape_of`: a scale about the joint across the bone,
in bind space, moved into the bone's own space) that `Core::skin_world` multiplies into the pose's
world transforms for skinning only: the body's and its pieces' bones (live and CPU), never the
joints that hands, grips, the back and the hips are read from. `ModelDef::grip` moves the hands'
grip point (`hand_grip`) along the forearm and toward the palm (`HandBone::palm`).
**Cloth that swings** (0.41, `ModelDef::sway`, `render/sway.rs`): a piece's bones named `Sway…` are
chains hanging from a body bone (`sway::rig_of`, kept in `Core::rig`). A pose (`Models::posed`,
`sway_pose`) carries each chain's points where the body alone would take them, the colliders (rods on
named body bones, radius in parts of the height) and the chains settled at rest (`sway::settle`: 60 fixed
steps), so every picture of a pose shows the cloth hanging. Live poses are shared between figures (their
key has no owner), so the swing is per figure at draw time: `scene3d::figures` asks
`sway::live_bones(owner, piece, …)` for each part with chains of a figure drawn under an owner
(`sway::owner`, set by the runtime round the hero and each entity), which steps that figure's own
points in the world's pixels at a fixed 1/120 s (at most 8 steps a frame; Verlet: carried whole with
the fastening, feeling only a share of its speeding up and slowing down, damping, gravity, a pull back
to the built shape without speed, lengths, links between neighbouring chains, collisions without speed;
a closed skirt's point leaves a standing collider outward, from the skirt's middle at its height to its own place round it,
while no collider lies flat: a sitter's lap keeps the side rule of `collide`)
and turns the chain's bones onto them. A figure not drawn for 0.5 s, one whose fastening jumped half its
height (teleport, map change, sitting down), a mirrored one, or time going back starts settled again; a
turn carries the cloth round but for at most 0.9 rad of lag. Nothing is saved; the `[perf]` span is
`sway` (about 0.15 ms a frame for some 45 cloaked figures in a debug build, 2026-12-10).
The starter library's humans use all three (0.41): figures made from supplied base meshes by the kit
(`scripts/art/kit/meshfigures.py`): a body file of head and hands with a painted texture and a strip of
plain colours below its picture (so an outfit that shows skin and cloth is one textured primitive: the
engine gives a model either a texture or a palette), the skin a masked feature, the clothing colour a
masked feature over its swatch, outfits with the skin under them dropped, one clip file per body.
**Buildings** (`building.rs`) are props with a `BuildingShape`: `building::build` makes a still
`Model` (`Model::still`: one joint, no clips; units are tiles, x east, y up, z south, the origin in
the footprint's middle) from the hitbox, walls, roof planes, door and window quads and chimney
boxes, each face cut along its picture's size (`clip`, Sutherland-Hodgman) so every piece maps
onto one cell of a packed texture atlas; `Models::load` registers it as `@building:<prop>` (the game
builds it when a map that shows it is needed, `BuildingKit`)
(`PropDef::model_at` names it), and the editor builds one again when its definition changes
(editor-core's `Workspace::sync_buildings` calls `Assets::rebuild_building`, pictures from the
loaded sheets, which rebuilds the buildings joined to it too). A shape without `walls` is a roof alone.
A building made with nothing to copy takes editor-core's `build.rs` defaults (`DOOR_SIZE` 28 x 44,
`WINDOW_SIZE` 24 x 24, `WINDOW_SILL` = the door's height less the window's): the windows' tops are
level with the doors', since higher on a 64 px wall the eaves hid them (0.36.2). **Joined buildings** (`BuildingShape.joins`: the
other prop and its footprint's offset) stay separate props, so each keeps its own hitbox for
collision and depth order; `building::build_joined` runs a roof whose ridge points into the other
building on until it meets that one's roof (`roof_ends`), no wider than the other's footprint; the
scene's depth buffer hides what of it lies inside the other, so the pair looks like one building
(before 0.39 each picture carried the other's shape as a depth-only occluder). A building's atlas (`building::Atlas::pack`)
gives each picture a border of `PAD` (4) pixels, the tiled pictures' (walls, roofs, gables, bases,
trim) continuing from their other side, so filtered drawing shows no seams. **Round buildings**
(0.40, `BuildingShape.round`): the walls stand on the ellipse inside the hitbox (`round_geometry`:
bands of curved wall, the pictures tiled in whole copies round it), the roof a cone or a dome
(`roof_of`: a gable, hip or shed roof is built as a cone, a box building with a round kind gets a hip),
openings by `Opening.angle` (degrees from the south toward the east; `side` and `at` unused), bent on
the curve; never joined. Collision and planning take the ellipse, not the hitbox's corners
(`DecorLook::round`, `grid::ellipse_overlaps`, `decor::covered_tiles`: a tile is blocked where its
inner square overlaps the ellipse), the contact shadow is the ellipse too. **Round rooms**
(`room_wall` > 0 with `round`): no roof, a ring of wall that thick (`room_geometry`; the editor's
defaults `ROOM_WALL` 16 and `ROOM_HEIGHT` 48 sit beside the 48 px wall blocks), its doors (sill 0)
gaps with the wall above, its windows on the inner face. The model is built in sectors of about a
tile of arc (`room_sectors`), each twice, whole and as a kerb (`Model::parts`: part 2k and 2k+1;
the scene draws a part with `scene3d::prop_part`, its own bounds for depth): the game and the
editor's map view draw a room as its sectors (`Drawn::Sector`), each sorted by its own piece of
ground (`Placed::sectors`), and a sector covering the hero goes down to its kerb with its ring
neighbours like a run of wall blocks (`Game::block_cuts`, counted in `walls=`). What stops is the
ring (`grid::Ring`: `holds`, `overlaps`, `crossed`, `covered_tiles`; a doorway tile is free only
where a walker of `DOORWAY_FIT` fits, so a narrow doorway at a slant is walked by keys but not
planned through); rooms have no fade, no door picking, no lit windows, no contact shadow, and stay
off the ink map (a round building is drawn there as its ellipse, *Auto* a tower). A building placed
mirrored is drawn with width and depth swapped about its middle, and its hitbox is too
(`DecorLook::rect_at`, `Placed::footprint`; before 0.40 the hitbox wasn't, and the hero walked into
a mirrored house's wall); so are its door under the pointer, the order it is drawn in and the lit windows' cover
(`Placed::sight_at` / `hides_at`: the mirror is the swap of x and y about the middle, which keeps the line of sight). Items' 3D models (`ItemDef.model`) load with the character models and are drawn in the
pose's scene, turned so their handle lies on the hand's grip axis. Unrigged models with a rig
template (`ModelDef.rig`) are fitted when they load (`Model::fit_rig`): the mesh is turned, the
template's joints are stretched from the template mesh's bounds over the model's (per axis) plus
the hand-moved offsets, joint translations are solved down the tree keeping the template's
rotations (so its clips mean the same), each vertex is bound to the four nearest bones
(1 / distance⁴) and the clips' translations are rescaled to the height. `Loaded` keeps the
unfitted mesh and the template, so a changed rig (the model workshop's fixes, an agent's) refits
without reading files (`Models::set_def`).

**Figures from pieces.** A model with `ModelDef.part` is a piece (hair, an outfit, a helmet): it is
never a figure of its own, it is worn. `parts_of` decides what a figure shows, per slot: its own
pieces (`ModelDef.parts`), replaced by the look's choices (`Appearance.parts`: a piece's id, a
style, or none) and then by worn items whose `ItemDef.wear` names a style (`Gear.worn`); a piece's
`hides` removes other slots. In `render`, the figure's pose is computed once; each piece is skinned
with those node transforms through `Model::bind_to` (its joints as the figure's nodes of the same
names, cached per figure) and drawn with the figure, with its own palette texture, recoloured by
the same feature names (a piece takes the figure's feature default before its own). The pose key
includes the pieces. A figure whose file is only its head sets `ModelDef.stand`, the whole
figure's height, which the frame, the scale and the hand grip use. The starter library's
playable races are built this way by `scripts/art/kit` (the figure kit: voxel blocks on the
hero's skeleton, one shared clip file fitted to each build by `shared_clips`). The kit's creatures
are unrigged sculpts with a rig fit (`ModelDef.rig`: a template and where its joints go). Since 0.37
(the look study's variant D, the user's choice) the kit builds finer figures: `figure.py` at `R` = 4
voxels to the first grain's one (head pieces keep their names by the first grain's size, `R0`),
smoothed at the first grain's scale, with an ambient occlusion per vertex in the rest pose (against
the pieces worn with it) baked into `COLOR_0`, multiplied under the flat colours so colour features
still swap exact texture colours; the brows are hair-coloured, so bodies have a *hair* feature.
Gear and wares stay voxels of the first grain (small in hands and on counters: smoothing costs
build time and size for nothing seen); creatures are remeshed at their sculpt's grain. Every kit
figure has a `Die_<build>_<m|f>` clip (`_front` for a figure with a tail, which has no bones and
stuck into the ground under a back); every rig template has a *Die* (`rig_quadruped`'s since 0.37,
the others' since 0.38: `templates.py` turns the hips in the world's axes, `about`, as Blender keys
a bone in its own leaning ones). The
Meshy demo figures (`demo_*`) are made by `scripts/art/meshy_figures.py` into two files each, the
figure (a 1024 px JPEG texture, byte weights) and its clips alone (Meshy's clip files each carry
the whole mesh).
`Models::portrait_facing` says which way a still picture shows a look best (the side of a model
much longer than wide; the 0.35 editor's thumbnails used it, the new editor's figures face the
viewer).

The editor shows pictures of poses without copying them: `studio/src/thumbs.rs` registers the
picture's wgpu texture with egui-wgpu (`register_native_texture`) and paints the pose's part of it
(§5, *Pictures of assets*).

**Interiors** (0.41). A map lit `LightMode::Indoors` is a building's inside. `rooms.rs` finds its
rooms once (on entering, `Loaded.rooms`; the editor per drawn frame of an *Indoors* map) by a flood
fill over the tiles: a wall piece (`rooms::is_wall`: a block at least 40 px high, or a door) stops
the crossings between tile middles its footprint lies across; what reaches the map's edge is
outside. A wall piece with a room north or west of it is a *near wall*: `Game::block_cuts` ORs it
into the cut (the 6 px `iso::STUB`, doors `iso::DOORWAY`), and what stands on its face goes with
it (`supports`); a door in a portal left by its door (`rooms::way_out`) is never cut. An inner
wall (`Rooms::sides`: a room on both sides) whose room behind isn't the hero's (`Game::hero_room`,
held through a doorway's tile, which is in no room) stands whole (`Rooms::whole_beside`,
`Game::stands_whole`) unless its box (`iso::covers`) is drawn over a tile middle of the hero's room
or the feet of something that reacts to a click (not blocks, not doors); what covers the hero is cut
by `iso::hides` as anywhere. No easing: the cut is binary everywhere (a stub's height, a window on
its face hidden or not), so the walls change at once as the hero crosses a door. The whole walls of
the frame are kept (`Game.view.walls_standing`) for the pointer: a click or a mark on a wall's face
takes the floor at its foot (`Game::floor_seen`, `mouse::foot_in_front`: along the line of sight,
world `(1, 1)`, to where it leaves the footprint), not the hidden room's floor;
`tests/play/inner_walls.rs` keeps both. The light: no sun (`Sky.indoors`, the sun's strength 0), the
ambient `lighting::INDOOR_FILL` (0.16), and `render/interior.rs` turns the windows (props with
`PropDef.window`, their opening from the model's span, their inside from `Rooms::inward`) into
per-room fills and floor patches (the sky's band; the sun's patch, the opening's corners carried
along the sun's rays to the floor, stopped at the room's end) that `LightPass::draw_indoors`
draws into the light map before the lamps. The scene's shader knows the 4 patches nearest the view
and the 2 shadow casters (`Globals.indoor`, `patches`, `casters`, the block now 2048 bytes): its
`lamps()` ratio lights surfaces by their side and drops a caster's share where its shadow map says
the point is hidden. The casters are drawn into the two halves of the sun's shadow map, unused
inside (`gfx::scene::ShadowView`: a viewport and globals of their own per view, in bind group 2
as the sun's): a lamp by a perspective camera looking straight down from just over its top, a
sunlit window by an orthographic one along the sun over its patch. Cost: at most two extra shadow
views, each a quarter of the sun's map's texels, redrawn only when what they see moves (the
redraw hash includes their matrices); none with shadows off (no shadow map then). Levels stay maps of their own; the change fades 0.25 s out and 0.25 s in (`FADE_TIME`).
A round room (`BuildingShape::room_wall`) bounds the fill by its ring (`Rooms::rings`, `Rooms::from_parts`: a
tile whose middle is in the wall is wall, a step through it is stopped; its doorways count closed, so the inside
is one room; the interiors check takes a doorway as a way out), and its openings with a sill are windows of
strength 1 (`interior::ring_windows`, `Placed::room_windows`; the game keeps them on entering, `Loaded.ring_windows`).
A click's route goes through closed doors that aren't locked or a way out (`Game::hero_doors`), each opened as the
hero comes to it (`hero_open_door`); a route to a thing ends where the hero isn't walled off from it
(`walled_off_from`).
A door prop without a leaf to work: its first state `open` makes a doorway (`Game::always_open`: E passes it by), a
shut state that blocks nothing and an `open` state a curtain (`Game::walked_through`: `update_npc_doors` opens it
when anyone's body overlaps it and closes it as a character's door, `CLOSE_AFTER` after it is clear). Someone on
furniture (`Game::furniture_of`) is reached from any tile beside the furniture's footprint (`plan`, `in_reach`).
The daylight fills of `render/interior.rs` reach `BEYOND` (3) tiles past a room's floor to the north and west, the
ground the far walls take their light from.
The way out of a building is a door in its wall: `ZoneKind::Portal.by_door` isn't taken by walking
onto it; `Game::use_door` on a door touching it leaves (`door_way_out`), and schedules keep using
the zone's middle tile (`exit_to`).

**Why the water, the figures, the people and the town are as they are** (0.40 and 0.41: what the user decided, with their words where
the roadmap kept them; how each works is in the paragraphs above).

*Water.* The user, 2026-12-08: "Water I want a better water, with the illusion of depth and simple reflection. Also should water flow
more freely instead of the crude animations it has now". A look study of the harbour, the village stream and the forest brook (three
variants, by day, dusk and night, still and in motion) came first; the user, 2026-12-09: "Water: Sounds good, do it like you suggested.
Including the reflections as a player option. Engine additions approved." Variant A is the water for everyone (depth from the bank's
distance, the bed seen through the shallows, foam, the waterline, two drifting ripple layers and a stream's flow along its own course, the
sky of the hour, rain rings, the lamps' streaks, no sky in caves and under roofs), variant B adds the reflections as *Options > Graphics >
Water reflections* (on with a card, off on a software renderer, drawn only when water is on screen), variant C was dropped. No depth is
stored: the ground stays flat and a map needs no new painting. The study's weak spots were mended (dusk no longer black-brown, the brook
green without the herringbone, the harbour's shoreline without steps, the pond without the olive ring, the mine pool without the seam).
The water's field on large maps (the user, 2026-12-10: the field job, detail where there is water on any map size, off the main thread,
no format change, no new dependency): the Wilds' arrival is about half a second longer (the field takes 0.8 to 1.2 s) and has no frame
over 20 ms from the water (225 to 285 ms before); the field by blocks equals the whole map's texel by texel (a test), and the play test
`water_field` keeps it.

*The heads, the bodies, the tails.* The user, 2026-12-06: "The heads of the humanoid characters are a bit awkward": "the facial features are
strange looking and the overall shape of the head is too round". After four rounds of pictures the voxel heads gave way to heads made from
Meshy reference busts (2026-12-08; `scripts/art/kit/meshyhead.py`), which the base meshes replaced in turn (below). The kit's bodies became
light meshes (`lowpoly.py`: sections swept along the bones, modelled caps and joins, one subdivision, no voxel step) by the user's word of
2026-12-08, after a kit build ran a Blender out of memory (the voxel route's fine mesh costs 2 to 6.5 GB a process): "The arms seem to be mere
tubes that loosely attach to the torso, let's give the figures real shoulders. The hands are quite ugly too, we should remodel them a bit"
("agreed add this to 0.41.0"); chosen after two study rounds: the shoulder of variant B, four fingers, the empty fist closed tighter (a slit
where a handle sits, no second hand shape, no finger bones: the rig is shared by every clip), bust and chest at an anatomy reference's heights for
both sexes ("The breasts of some female bodies seem to be too low on the chest. We should remoddel the bodies from a proper reference",
and "maybe the male bodies should also be remoddeled with a reference": both sexes were). The tails ("Due to the head rework, tieflings and
dragonborn seem to have lost their tails. This should be fixed in 0.41.0") are part of those bodies, under every outfit, with a slit in the
tailed cloaks, and are a piece with a sway chain on the base-mesh figures (`tails.py`). The kit's creatures are light meshes too (51 of the
58 sculpts, `beasts.py` over `lowbeast.py`, about 1,000 to 9,500 triangles each against the smoothed sculpts' 16,000, the dragons about 10,000;
same skeletons, clips, heights and colour features); the centaur, the drider, the earth elemental, the worm, the tiger, the snake and the
cobra stayed sculpted voxels (the humanoid's upper body waits; the others' light versions were no better), and so did the kit's own heads (their
faces are painted in the smoothing).

*Figures from the user's base meshes* (the user, 2026-12-09, after a pilot): "1. go 2. unfortunately I cant add hand bones 3. meshy forbids
nudity 4. clips should be there now 5. remove the face choice for now 6. woman is there now - go now, tell me when you need more models".
No new meshes and no hand bones: the kit dresses the supplied meshes (`bodies.py`, `meshbody.py`, `meshclips.py`, `meshfigures.py`,
`garments.py`, `headpieces.py`, the meshes in `scripts/art/kit/base/`), the engine learned masked colour features, builds by bone scales, the
grip point and running. Both meshes come with one identical set of twenty clips (Meshy exports at most twenty): sweeping stays the kit's
clip, felling plays `Right_Hand_Sword_Slash`, mining `Heavy_Hammer_Swing` (aimed at a rock face: `Aimed_Heavy_Hammer_Swing`), each with its
stroke mark, `Axe_Breathe_and_Look_Around` is the stance with a weapon drawn, sitting takes the better of `sit_straight` and the kit's
`Sit`; the two-handed chop is the kit's own (`meshclips.chop`). After the user's look of 2026-12-10: "The cloak is strange, normally it would
fall over the shoulder and be locked somewhere on the front on the neck or upper chest. The hooded cloak: the hood isn't really connected to
the cloak. Long hair and beard look like they are just painted onto the base mesh" (the cloak is a yoke on the shoulders closed by a brooch at
the throat, the hood grows out of its neckline), then "many hair styles look odd because there is no hair behind the ears", "Beards grow on
the face and they hang down from the face, beards don't stick to the neck", "mining and chopping should get an animation", long beards "look
somehow wrong" (beards, long hair and the ponytail hang on sway chains like the cloaks and skirts; gathering plays the model's `mine` or `chop`
clip by the tool's kind, `runtime/gather.rs`). `ModelDef.held_scale` draws what small folk hold smaller; every body has a `sleep` clip and the
engine turns and moves a sleeper so the head lies on the pillow. The plate is one Meshy-made suit fitted to every body (`meshyarmour.py`),
hair, beards and the open helmet are Meshy-made pieces fitted by `meshyhair.py`. Who may wear a beard (the maintainer, 2026-12-13): elves of
every kind none, half-elf and halfling men may, dwarves of both sexes may, human, half-orc, gnome and tiefling men may, dragonborn and the
other women none (the elves' four beard pieces are no longer made: `bodies.grows_beards`; the monsters' `kit_beard_*` are as they were);
hoods are made without the shoulder cape everywhere (the maintainer, 2026-12-14: `meshyhair.cut_level`, `tuck`, the dragonborn's
`headpieces.HOOD_COWL` 0), so no engine addition was needed for a cape over plate. The mouth is read off each head's painted face
(`meshyhair.painted_mouth`) and a beard opened round it (`mouth_open`). The creatures were deferred (the maintainer, 2026-12-12: "We'll do
the creatures later. Let's concentrate on the playable races first"); the orcs stay the Meshy models they are.

*Body types.* The user, 2026-12-04: "The current body is a bit slim for paladins, fighters, and other martial classes. We should introduce
additional body types for the player to choose." Decided by the maintainer on 2026-12-11 and 12 after a pilot on the base meshes: no new
meshes (the kit reshapes the 18 bodies, `reshape.py`, same skeleton, shared clips, the strong and heavy builds holding the arms out a little in
their standing, walking, running, sneaking and hit clips), three builds, *slim* (the present body), *strong* and *heavy* (heights stay the
race's; the creator's *Body* row lists the build alone: "Slim", "Strong", "Heavy", the dwarves' and half-orcs' lightest "Sturdy"; German
*Schlank*, *Kräftig*, *Füllig*, *Stämmig*; editor lists showing models by name show these few names for many models), the plate scaled per
build, outfits, cloaks, belts and backpacks built per build, hair, beards and hats one per head. Dwarves and half-orcs keep their present,
already muscular body as their lightest. A build is a look only: no ability score, size or speed follows from it. The three builds cost 229 MB
in the starter library (482 to 703 MB; the example 420 to 640 MB), above the 190 MB estimate the maintainer had accepted; "Let's compress it
now" (2026-12-13) took them back: clips' keys the others give again left out and rotations as 16-bit numbers (`model::tighten`), each body's
painted texture one shared picture for its outfits in all three builds (`ModelDef.texture`, `models/textures/`), both by `compact_models`,
which the kit's `apply.py` runs after a build: the library 732 MB to 583 MB, the example 668 MB to 519 MB, nothing looks different. Measured
and left: the builds' outfits could share their triangles and UVs (about 16 MB, needs buffers in files of their own) and lz4 on disk (a
quarter of what is left; the downloads are deflated already). The plate on the dwarves and half-orcs was fitted on the sturdy body and moved
as the body moved into the build, then given the build's forms (`meshyarmour.follow`, `shape_torso`; the half-orcs' arms and legs thickened,
`thicken_limbs`; the dwarf women's strong and heavy plate with the men's forms, `bodies.BUILD_PLATE_FOLLOW_BY`); the fit's count of body
points more than 1 cm out of the plate was misleading (it counted hidden points between the thighs and under the faulds), counting only
points facing the plate it was 1.2 to 2.5 % on the half-orcs (humans 2.0), 1.9 to 3.3 % on dwarf men and 3.0 to 4.4 % on dwarf women before the
build's forms were given, and afterwards 1.3 to 2.5 % on the half-orcs and 3.1 to 4.0 % on the dwarf women's strong and heavy builds.
Seated, the strong and heavy forearms sank into the lap: each build has its own sit with the arms turned out. The user closed the rest on
2026-12-14 as good enough (the cut round a beard's mouth, the dwarf women's heavy plate, the half-orc women's ponytail tip through the
backplate, a tiefling's horns through the iron helmet).

*Controllers, the name, the web.* Mouse and keyboard only (the user, 2026-12-01: "As a CRPG engine R(ust)PG2D is played with mouse and keyboard
only from now on"; consoles are not supported and the Steam Deck counts as one, so a game is not offered as a controller or Deck game and the
Steam item sets nothing up for it). 0.40 removed `gilrs` and its `libudev`, the gamepad's part of `runtime/input.rs`, `glyphs.rs` (it became
`hints.rs`: the hint lines that name the keys, `draw_hint`, `key_text`, `expand_keys`), the Controls page's controller rows and the pad's
autoplay commands; nothing in the script API, the events, the plugins or the content named a pad, so `script_api::REMOVED` gained nothing;
a finger on a touch screen stays the left mouse button; *Previous tab* (it had only the gamepad's LB) keeps its row without a default key
(Tab goes round); an old `settings.ron` with pad entries loads, ignores them and does not write them again. The name (the user, 2026-12-06:
"We actually need a new name for the game engine... as it's not 2D anymore": "Change the name to R(ust)PG in the next version (0.40.0)"):
the technical name is `rustpg`, the display names R(ust)PG and R(ust)PG Studio; crates, binaries, `RUSTPG_*` variables (the old ones are not
read), log prefixes, test homes, packages and application ids are renamed; what lies under the old name is taken over as a copy
(`paths::own_folder`: `<config|data|cache>/rustpg2d` into `rustpg` once, the old folder untouched, a failed copy leaving an empty folder;
the folders of `rust2d` are never read), project files are written `.rpgproject` and packs `.rpgpack` (the `.r2dproject` and `.r2dpack` of
before opened as they did until 0.42 refused everything before 0.41.0), the starter library's pack id stayed `rustpg2d.starter` until 0.45. The web game left on 2026-12-10 by the
user's word, every Rust change it needed approved ("do them all" for what it had held back, *Known gaps*); the desktop downloads go to itch.io.

*The world's people.* The user, 2026-12-08: "the smith brom isn't hitting the ambos correctly. We should look at the animations and behavior
of all NPCs so the world behaves correctly". An audit of everyone (55 characters, 119 lines of schedule and activity, 2026-12-09), content
mended the same day (the tavern's sitters, the beds' pillows, the benches, farm stops, the bakery's work, Ansel's book and bed, the cow and
the sheep), kit clips made (`Forge_`: the smith's one-handed blow onto the anvil's face, the hammer down as the sparks fly; `Hoe_`: the blade
into the ground where the soil flies; `Sit_`: upright, hands on the thighs, one seat height for every build; `Knead_`), then the engine parts the
user approved on 2026-12-09 ("People: Do the engine parts"): effects from the tool's tip at the clip's stroke mark (`ClipMap::hit`), an
activity's own animation and its prop (`Activity::anim`, `at`), a prop's work spot (`PropDef::work_spot`: the anvil, the dough table, the
millstone), the kind *Working*, the status line `work=`, and the schedule check (Problems and the test `the_examples_schedules_can_be_walked`).
The sitters were content: the seats' spots and the chairs' heights (24 world pixels) follow the kit's seat height, the starter's stools are 12
px high with spots centred on the seat. The audit again after the new figures (2026-12-11; 125 stops of the scheduled and placed characters,
114 right, 11 mended: the dock workers' carry stops had empty arms, one stood in the lane so that another stuck behind him for an hour) found two
engine leftovers, built on 2026-12-11: a character without colours of its own wears its body's default colour everywhere (a visitor on
another map was built again from its placement in other colours), and a carried prop is kept by saves (`EntityState::carrying`) and may be
placed (`EntityInstance::carrying`).

*The weak spots that remain* (the user's request of 2026-12-06 and "also tackle the weak spots", "yes to all" of 2026-12-08). The speech bubble
with the interface hidden: bubbles were never asked whether it is hidden, before the 3D work too (the half see-through look was a bubble's
fade at its end); hidden by the player (H) they go and come back with the interface, hidden by a script (`hide_ui()`) or a cut-scene they stay,
since the scene's people still speak (`barks_shown=`, the play test `barks`). A material's second texture and detail map (`MaterialDef::second_texture`,
`detail`): the `_b` variants of the soft natural ground are second textures (floors along the cells keep one picture: their boards would show twice),
the liquids' ripple maps detail pictures three or four tiles across, a third picture for the thin panels and the grey stone wall (`*_c`
props, about one in five placed), six trees in the forest's four gaps; two looks of the water and the shallows were made (A taken, B paler and
sandier). The orders menu opens with B (the roadmap had planned O: B is what was built), *Drop item* stays on G. Every path of the world
map's list is played by the play test `world_paths` (an encounter and a route event by plain chance on seeded dice, a route event running a
common event and turning the boat back, the seats and load refusals, the quests' rewards, the captain's passage): no path was found broken. The
trees: the user's word of 2026-12-09 (models for the pine and the reeds, another round for the oak "Oak: apply", the herb bush stays a
picture). The bestiary's ink sketches got lined faces, larger tiny creatures and striped textures without colour stripes (`render/sketch.rs`).
Hezrou, Nalfeshnee and the ogre zombie keep `brute` until the user supplies models.

*Interiors.* The user, 2026-12-08: "Interiors mostly have two walls nowadays, We should draw them complete with 4 walls (not obscuring the
characters) and look into interior lighting. The interior lighting shouldn't come from the sun, it should come from the lights and windows in
the building", and: "Rooms and doors: Building interiors should be divided more realistically with rooms and doors, stairs and levels (where
applicable). The variety of different houses for different purposes should be displayed"; "The town interiors should also be reworked in
0.41.0". After the study (2026-12-09): "Interiors: Walls always low, windows vanish 6px stub, Light inside by windows and lamps, corners should
be dark 0.16 is okay. nearest one or two lamps or windows cast a shadow. a shaped patch following the hour. maps of their own, short fade". On
the first pictures: "Some walls have a black gap between the ground and the wall. I guess this is due to the exit door. We should remove
this 'extra' floor tile and add a clickable door to exit the building", the chapel's black gap between its two rooms ("a wall can divide the
building into rooms without that black gap"), and "also keep in mind that I wanted doors between rooms that can be opened, closed and locked. I
would suggest a 3D model with two states that can be turned to fit every wall". Verified on 2026-12-12 and 13 on scratch copies: every kind of
house of the example walked by rooms, doors and stairs and seen at 8:00, 12:00 and 22:00, a locked inner door, the days of Hask, Bram, Oswin and
Greta stop by stop, all 28 floor plans stamped into an empty project (none with a problem from the interiors check, each walked: the test
`walkable_interiors`), the click walker (the example's interiors 62 of 67 hops, the floor plans 87 of 99: what is left are targets drawn over by
a whole inner wall or a door, the one-tile ways into side rooms that candle stands close in `plan_apothecary_b`, `plan_chapel_b`,
`plan_manor_b` and `plan_shop`, a guest room without Dagny's key), a lamp put out and lit again inside at night, rain on an interior (none falls
inside, the light about the same), the hero and a companion behind low walls; about 1 ms a frame in the dock tavern, the tavern, the chapel and
the village off screen on the card (vsync off; no figure was recorded for before the *Indoors* light).

*The port town and the forest's ways* (content, 0.41). The user, 2026-12-08: "The Harbor should be a real fantasy city. I want to replace the
makeshift harbor with a fantasy port town that shows the potential and capabilities of the engine. I'd also like a real ship lying in port
players can board over a plank, speak with the captain and book a fare to another place (island or another town)". *Brindle Cove* is the
example's harbour map rebuilt in place (its characters, quests, fishing spot and stalls kept their uids): a walled town with towers, two
gates, wall walks and stairs, the Long Quay with the *Grey Heron* moored along it, a canal with bridges, districts, a lighthouse; the *Drowned
Anchor* is a map of its own; the captain sells the passage to Gull Isle by a dialog (`harbour.rhai`: `passage_fare`, `passage_hours`,
`travel_by`, no new engine function), the ship and the walls are Blender kits in the starter library (`scripts/art/props/ship_kit.py`,
`town_wall_kit.py`). The forest's ways (the user, 2026-12-08: "The entrance to the mine and the wilds in the forest map need a rework too. I
would like to move the wilds zoning spot to the north-east of the forest map ... The entrance to the old mine should be moved to the northern
edge of the forest map too, it should look like a small mountain with a mine entrance in it"; then "Forest: I meant the maps own corner"): the
wilds exit is the forest map's own north-east corner (x62-63, y2-4), reached by a track from the forest path east of the bridge, north to a fork
with a sign (34,13), east along y 10-11; the mountain's foot stands on the north edge (x31-41, y0-6) with the mine portal at (36,5); on the
wilds the arrival is the western edge (3,508) with the arrival camp; a fast-travel signpost stays at the old camp (spawn `camp`, which
`scripts/perf/measure.sh` uses). The pieces are `scripts/art/props/mountain_foot.py` (the structure *Mine entrance in a mountain's foot*).

## 5. The editor (`crates/editor-core`, `crates/studio`)

**Three layers.** The engine holds the data, the game and the renderer (beside it `crates/content`: the asset library,
packs, unused assets and exports, which the game never needs). `crates/editor-core` is
everything the editor knows and does without a UI (it does not depend on egui): the workspace, the
commands, the one history, the field schema, search, problems, renames, the project file, packs,
the agent server. `crates/studio` is the window (package and binary `rustpg-editor`): an eframe
application whose tabs, forms and map views work on editor-core's
`Workspace`. Three ways in reach the same workspace: the window, the editor script
(`RUSTPG_STUDIO_SCRIPT`) and the agent server.

**What every screen is judged by** (the principles the editor was rebuilt on; a change keeps them):
1. one workspace, no modes: maps, assets, scripts and settings are documents in tabs, side by
   side, arranged freely and remembered;
2. found in two clicks without searching: everything has one obvious place in the Project browser,
   searching (Ctrl+P) is the shortcut, not the only way;
3. every reference is a link: wherever an id is shown it has a picture, opens on a click, and its
   picker can make what is missing in place;
4. every operation is a command: it has a name, can be undone, can get a shortcut, and is reached
   from the palette, the editor script and the agent server alike;
5. work is never lost: one undo history, a working copy saved as you go, recovery after a crash,
   *Undo* on a toast instead of "Are you sure?";
6. help is where the creator is: every field explains itself, every empty place says what to do
   next, every problem is shown where it is and offers its fix;
7. seen as the game shows it: every preview is drawn by the game's own renderer, and the game plays
   inside the editor;
8. old concepts leave the UI: nothing is offered that the isometric, 3D-figure, SRD engine no
   longer uses (hence no top-down view and no minimap in the map tab: maps are edited as the game
   shows them, the World view shows every map). The controls are words: there is no icon font.

**The ten tasks** a new creator does were counted in the window (0.36.2, 2026-12-01: by an agent
with the manual only, real clicks and typing in a new game made with the basics; clicks besides
typing and Ctrl+N / F5 / E, after what the count mended): 1. a new game to a walking hero, 2 clicks,
its name, F5, E; 2. a second map joined by a door, 9; 3. a shopkeeper (*as one of the asset
library*: the *Merchant*), 10, by hand 5; 4. a locked chest with its key on another map, 20; 5. a
quest of two steps, 9 (+6 in the form for a step's *has an item*); 6. an enemy that drops loot,
13; 7. a spell on the hero, 15; 8. a house built, 4, furnished, about 20 a room (counted from its
steps); 9. German added, 2, then each text typed (58 in that game); 10. the game exported, 2. The
longest first as counted before the mending (8, 7, 4, 3, 6, 2, 5, 9, 10, 1) is the order of the
tutorials (ROADMAP, *Learning*).
Left out by the count's evidence: recipes (*Make it a shopkeeper*, *a locked door*…), since the
library's presets (merchants, *Locked Chest*, *Old Chest*) cover the starts and what is left (a
lock's key, a shop's stock, a step's item) are fields a recipe would ask for too; and hiding what
new creators never need, since the Map menu (48 entries) and the settings pages were never opened
on the ten tasks. What stays long is under *Known gaps* (§8).

**The workspace** (`workspace.rs`) is an open project with its definitions, the map being worked on
(`doc`, a `MapDoc` with its edits) and the other open maps with their histories (`parked`), the
structures open as maps (`struct_docs`, `structdoc.rs`: a structure worked on as a map of its own,
`@structure:ID`, a margin larger on every side), the selection, camera and view options of the
map worked on, the asset library's state, the problems, search and usages, Generate art's jobs,
the agent server, the file watcher, and what the window tells agents (`looking_at`, `asking`).
`Workspace::open_path(path, Gpu)` opens a project file or folder (below). `Gpu::Yes` loads the
textures and models (`Assets`), which needs gfx set up on the thread; `Gpu::No` (tests, the
headless agent server without a graphics device) loads no pictures and draws nothing. Projects of an older format
(`format`, before 0.45.0) are refused with one message naming 0.45.0.

**Commands** (`commands.rs`). Every operation that can be done by name is one `Command` of the
list `COMMANDS`: an id (`group.name`: `file.save_all`, `edit.rename`, `defs.make`, `map.new`,
`packs.install`, `agent.start`…), a title, a default shortcut, the words it takes, one sentence
of help, and whether it changes the project. `Workspace::run(id, args)` / `run_line("map.open
house")` run one; its answer (or what kept it from running) becomes the status line, and what it
changed is one history entry under its title. The window's menu bar and command palette are made
from the list, and the editor script runs any line that isn't one of its own words as a command.
The window takes over a few that open something of its own (`assets.cleanup`, `file.close_project`,
`map.graph`: `Shell::run`). Agent tools are a list of their own (`mcp/tools.rs`): they describe
themselves to a model and take structured parameters, and change the project through the same
workspace. The map view's operations are commands too (`mapcmds.rs`): they name things by words
(`e12`, `z3`, a name, `X,Y`, `PROP@X,Y`, `X,Y+WxH`) or take the selection, and their step keeps
the name the function gives it (*Place Elder*, not *Place*: `Workspace::unname`). They have no
default shortcuts: the map view handles Delete, Ctrl+D and R itself, and a global binding would
take those keys from text fields. Deleting a whole map is `map.delete_map`, not `map.delete`
(which deletes placed things: one typo from losing a map); the start map is never deleted, not
even with `force`, and what names a deleted map is left pointing at nothing for the check to list.

**One history** (`timeline.rs`). Every undoable change is a `Change` in the order it was made: where
(the definitions and settings, or a map by name), a label ("Rename item", "Paint ground"), and
whether it belongs to the change before it (`joined`: a built house is a new prop and a thing on a
map, two linked transitions a change of each map; they are undone together). *Undo* takes back the
latest change wherever it was; a document can undo its own latest. Underneath are two kinds of
steps: the definitions' (`history.rs`: `Workspace::history_frame` compares the definitions and
settings with its last look and turns a difference into a step that keeps only the lists that
changed, or the one definition; typing into the same field within 1.5 s is one step; renames undo
by renaming back, since they rewrite maps and scripts on disk) and each map's (`doc.rs`: `Edit`s of
collision, ground cells, decorations, objects, the whole map, or a group). **Changes are observed,
not funnelled:** forms, tools and agents change things directly and `history_frame` notices the new
steps; `begin(label)` names what comes next (commands do it with their title, agents with
`Agent: TOOL`). A drag over many frames is one step (`shell::hold_step`). A script's text has the
text field's own undo, not the project's; the creator's notes (`meta.rs`, `editor/meta.ron`:
folders, tags, notes, favourites) are written at once but are steps of the history (tagging thirty
props mustn't ask to save the project; what was noted about something deleted is kept until the
file is next written, so undoing the deletion finds it again). A few changes are written to the
project at once and undone by writing back, because holding closed maps and scripts as unsaved
documents would be a larger rebuild: a rename (definitions, map files, scripts, with a `.bak` of
each), *Use another…*, a deleted map (`Extra::Written` carries the file; a copy also goes into
`editor/backup/<time>/maps/`, since the history ends with the session); their messages say
"(written to the project)". A painted picture has its own undo like a script's text (Ctrl+Z is
the picture's while the pointer is over it; unsaved pictures count as unsaved changes); what a
Generate art job made is written at once (it cost credits) and is still a step. Undoing a change
to pictures reads only those pictures again (reading every asset took 1.8 s on the example);
materials and sounds still read everything. Undone means byte for byte: removed scenery goes back
where it stood, and an empty `editor/meta.ron` is removed. Hiding and locking things in the
Outliner and arranging the World view's cards are the creator's view, kept in `editor/meta.ron`
but no steps of the history.

**The field schema and the forms.** With the feature `schema` every serde type of the engine derives
`schemars::JsonSchema` (`#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]`); types with
a hand-written format get theirs in `engine/src/schema.rs`. The schema is the data *as written*:
fields in order, what each holds, enum variants, defaults, and each field's doc comment, which is
the form's help text. editor-core's `schema.rs` reads it (`of_kind`, `project`, `entity`, `zone`,
`trigger`, `map_settings`; `tidy_schema` makes an `Option` one control with a way to say "none")
and adds what only the editor knows, in tables: `LABELS`, `SECTIONS` (test
`every_field_has_its_section`), `REFERENCES` and `NOT_FOLLOWED` (the fields that name another
definition; test `references_agree_with_renames` renames every kind through made-up values and
fails unless the table lists exactly the texts that changed), `FILES` (fields naming a file of the
project), `NAMES` (flags, variables, script functions) and `PAGES` (the settings' pages; test
`every_setting_is_on_one_page`). A form (the folder `studio/src/form/`) edits a definition's JSON value
(`Workspace::def_value`), choosing the control by the field's shape (a choice for an enum, a picker
for an id, lists with add, remove and move, groups that fold); the workspace turns the value back
into the definition and refuses what isn't one (`set_def_value`), and `history_frame` makes the
step. Parts with an editor of their own are plugged in: the event sheet (`sheet.rs`) for every
list of triggers, the workshops at the top of an asset's tab (props, items, characters, models,
animations, sheets, sounds, the pixel editor), each over a part of editor-core that is tested
without a window (`events.rs`, `pixels.rs`, `modelcheck.rs`, `looks.rs`, `visualedit.rs`,
`scripts.rs`…). Scripts are read by one lexer (`script_refs::lex` in the engine): editor-core's
`scripts.rs` (highlighting, suggestions, the problems of a text) and the reference finder work on
its tokens.

The shape is derived, not written, because a hand-written table per kind would repeat some 300
types and go stale with every engine change, while `schemars` reads the same serde attributes the
files are written with; without the feature the engine is as before. Where `schemars` writes no
default (a field read as `true` when left out), `LEFT_OUT_DEFAULTS` gives it, so a form shows what
the game reads. Every field that names a definition follows its renames (`NOT_FOLLOWED`, for a
field that couldn't yet, is empty since 0.36.2): the fifteen that didn't (a quest in *Quest*
actions and conditions, an achievement, spells in *Learn spell* and class features, a buff's
skill, a subrace's race, a route's sound, the camp item, a schedule's map…) are renamed through
`Renamer::follow`, which renames without listing them as what a library asset needs (what it
carries is as it was). Fields that *make* a name (a prop's
*First state*, `ItemDef.tool`, `ModelPart.style`) are typed with the names in use offered; fields
that *use* one the project has (a state of that prop, a tool kind, a style: `CHOSEN_NAMES`) are
choices. A hand-made editor is plugged into the form by type (`form::body`) or by field
(`form::hand_made`), so it stands wherever the field stands. A picker's *+ New…* opens the new
definition's own tab; an asset brought from the library by a picker comes in with the field's
change as one step, with the library's pictures in its list (the Library tab's `LibPictures`,
lent to definition tabs and to the map Inspector: `mapview::Parts.library`); a picker's *Last used* is the editor's, per project (`EditorSettings
.recent_picks`), not part of the project. Categories are derived from what a thing is
(`defs::categories`), so a project never sorted by hand is sorted already; the creator's folders
(shared across kinds) and tags come on top.

**Events** are shown by the event sheet (`sheet.rs`), which reads the values as the files hold
them (JSON, as the forms do): one piece of code for every place a list of events can be, and a
kind the summaries don't know still gets a line. Its palette offers what the engine's templates
offer (*End cut-scene* is kept by old data but not offered). A
conversation is how the sheet shows talk, not a view of its own: lines and questions are the
*Say* / *Choice* actions they were, and a branch is an *If* that asks for one answer. Rows are
chosen within one list, and a drag between lists moves within the outermost list shown, so an
event's rows never land in another owner's. A field is a flag or a variable because the field
schema says so (`schema::NAMES`), in scripts because the script API's argument kinds say so: the
Flags and variables page, its survey and its rename are one walk over the values as the files hold
them (an action sets, a condition reads; `{name}` placeholders read a text variable). Renaming onto
a name that exists is refused (the two could not be parted again). The events graph is for reading
and going to: a click leads to where the thing is edited.

**One device for the engine and egui.** The window is eframe with its wgpu renderer
(`eframe::Renderer::Wgpu`); `Studio::new` hands eframe's device and queue to `gfx::init`, so every
texture and screen the engine makes is a wgpu texture egui-wgpu can show by registering its view
(`register_native_texture`). Each egui frame (`Studio::ui`) begins and ends a gfx frame around the
UI: `gfx::begin_frame`, the script's next commands, the agents' calls (`mcp_drain`), the shell's
UI (which draws the engine's views as it lays them out, each inside `gfx::with_screen`, whose
flushes submit the engine's work before eframe paints), the agents' screenshots, `gfx::end_frame`,
and a request for the next frame (the game and the agents move on by themselves). The window is
X11 where there is an X server, as the game's (`RUSTPG_WAYLAND=1`).

**The shell** (`shell.rs`): panels and documents as tabs that can be arranged (egui_dock): the
Project browser, documents in the middle, Problems and History below, a menu bar made from the
command list, the status bar; the command palette (Ctrl+Shift+P) and *Go to anything* (Ctrl+P, the
core's search). A `Tab` is the browser, the Overview (the home screen while no project is open),
Play, a settings page, everything of a kind, a definition, a map, the World view, a map's events
graph, a script, Flags and variables, Publishing, the Library, Generate art, Help or AI agents. The
asset library is a tab of this program (`librarypage.rs`, packs in `packspage.rs`), not a second
process. File dialogs (`pick.rs`, rfd) run beside the window, which keeps drawing; the answer is
taken by a key in a later frame. The pages' and workshops' state is one struct, `Pages`
(`Shell::pages`), which `Viewer` borrows whole; their script words are a table of their own
(`words.rs`). Both are shaped so that two branches adding a page each don't meet (§8, *Where
branches meet*). `shell.rs` keeps the window itself (`Shell`, `ui`, `run`, the tabs, `Ask`); the menu bar, the palette, leaving a
project, the layouts and the older pages' words are `impl Shell` blocks in files of their own (`menus.rs`, `palette.rs`, `leaving.rs`,
`layouts.rs`, `pagewords.rs`), and the Project browser, the Overview, the home screen, Problems, History, a kind's page, the settings' pages and a
definition's tab are `impl Viewer` blocks in theirs (`browser.rs`, `overview.rs`, `homepage.rs`, `problemspage.rs`, `historypage.rs`,
`kindpage.rs`, `settingspage.rs`, `definitionpage.rs`): they draw with nearly everything `Viewer` lends.

**Maps in the editor.** A map's tab is a `MapView` (the folder `mapview/`: its camera, tool and selection;
two tabs of two maps each have their own); the map pressed on becomes the workspace's `doc`, the one
commands and agents act on (`Workspace::open_map`). The view draws the map with the engine's
renderer into a `gfx::Screen` of the tab's size in pixels, inside `with_screen` (`scene.rs`: the
ground, flat things, then everything standing in depth order, isometric or from straight above),
and egui shows that texture. What lies on the ground (zones, the grid, blocked tiles, frames) is
drawn by the engine in the same pass with the ground camera; names and handles are egui's, painted
over the picture, so they stay sharp at any zoom. Above `OVERVIEW_THRESHOLD` visible tiles the map
is drawn as its `Overview`. What changes a map is editor-core's: `mapedit.rs` (placing, moving,
painting, zones, a new map, a resize; a step each), `build.rs` (the Build tool: walls, rooms, houses,
roofs, openings), `structdoc.rs`. Without a graphics adapter nothing is drawn. `MapView::shot` draws
a rectangle of tiles off screen for an agent's `screenshot_map`. What a prop is decides how it is
placed, not which tool was picked first (`Workspace::prop_acts`: one that does something, or has
`PropDef.interactive`, as an object; one that only stands there as scenery; either can be turned
into the other). Scenery has no number, so a selected piece is told by what it is
(`Selection::Scenery` holds the decoration). The tools' and the view's switches have different
words (*Zones* the tool, *Zone areas* the switch), since controls are found by name. What the
Outliner hides isn't drawn, picked or lit (a hidden lamp gives no light). Maps are linked where
the ways are, by drawing a Transition zone on each (`Workspace::link_transitions`; dragging one
World view card onto another couldn't say where on either map the way is). The Build tool builds
wherever it is dragged (where a building stands is the creator's choice); a room of thick walls
stands around the floor dragged, and for a roof found *Inside walls* a door closes a room, an open
doorway doesn't. *Round* (Room and House modes, 0.40) takes the ellipse inside the dragged rectangle:
a round house (`build_round_house`, `round_house_shape`: a door to the south, windows round it, never
a wing) or a round room (`build_round_room`: the floor by `Ground::paint_ellipse`, one prop
`round_room_N` a size and look shared by the rooms built like it). The Doors mode and the prop
workshop put a round building's openings in by angle (`build::round_hit` = the line of sight meeting
the round wall or a room's ring, `Placed::angle_of`, `building_opening_angle`).
Building models follow their definitions (`Workspace::sync_buildings`), and after an undo or redo
the loaded models follow theirs (`sync_models`).

**The game in a tab** (`play.rs`). A `PlayView` holds a `Game`, its own `Screen` and its own
`gfx::input::Input`; the game is made inside `with_screen`, because it sizes things by its screen.
The game reads the project's files, like the runner, so starting it saves everything first; the
pictures and models the editor has loaded from the same files come along without being read again
(*Rendering and assets*: `render::shared`). *Try it* raises one event of a thing (`Game::raise_one`
with `EventAt::Own(k)` / `Definition(k)`: its conditions, its run-once key and the queue as a
raised event's), the script's `mapact try NAME` every event waiting for it (`Game::raise`). Each
frame the screen is resized to the tab (in physical pixels, at egui's pixels per point), the tab's
egui events become the game's input (keys and text while the pointer is over the tab, releases
always, buttons, wheel, the pointer in pixels), and the game runs inside `with_screen`: at normal
speed `Game::frame`, otherwise `Game::step` as often as the speed asks (none while paused, one for
a single step) and then `Game::draw`. Alt+click, or the inspect switch, asks
`Game::thing_under_pointer` instead of clicking. The script's `key` and `keyhold` feed the same
`Input`. *Own window* starts the real runner beside the editor with the same start (`--dev`,
`--map`, `--pos`, `--load` for a test setup), after `export::runner_check` (the runner's
`--engine-build` must be the editor's: else it refuses). Cut-scenes play from the timeline's playhead
(`StartOptions::cutscene_at`). A game without a Play tab in any window is stopped at the start of
the next frame (`Shell::stop_play`: its sounds and music end with it); a tab hidden behind another
or torn off plays on. A test setup is made by playing (play to where the test starts, keep the
state); its form only changes one. *Try it* on a definition placed nowhere plays its event for a
stand-in beside the hero on the start map (`Game::add_stand_in`), which only that running game
has: no map file, save or step. The title screen's preview (`titlepreview.rs`) and the line of talk
being written (`dialogpreview.rs`) are drawn by silent games of their own (`StartOptions.silent`),
beside the Play tab's game if one runs: each game's skin, fonts, language, keys and dice are its own
(*A game's own*, §4; until 0.45 the previews waited for the Play tab's game to end). A rebuild of the title preview, half a second after the last change, took 1.5 to 2.7 s on
the example.

**Workshops** are the top of an asset's tab, above its form, so a number typed below moves the
picture above and there is one place a thing is made in. A prop's stage is a map of its own with
the prop placed on it, drawn by the map view's scene code (what the workshop shows is what a map
shows); its camera holds still while a handle is dragged and fits again when it is let go; a
hitbox's corner changes the width on both sides (the hitbox stays centred, as the engine has it);
someone at the use spot is drawn by the game's own `Assets::draw_on_furniture`. A figure preview
is as large as the figure stands tall, feet on one spot, and fits twice the further reach of the
figure standing (a wolf is longer than tall). A model's check is the engine's (`Models::check`,
which agents' `model_check` reads too), its fixes are the editor's; a changed model is taken by
the loaded one as it is (`Models::set_def`), only another skeleton reads files again. A structure
(`structdoc.rs`) is its definition; its map is a way to change it: a finished change on the map is
a step of the definitions' history, an undo or a form changing the definition builds the map
again, and the map's own undo isn't the editor's (the definitions' history keeps whole
definitions, so a map as the history would have put back structures from before changes it never
saw). A structure's map has no file, is not listed, played from or part of the World view, and is
a tile larger on every side (`MARGIN`), because what a structure holds may lie past its tiles. The
pixel editor paints one frame at a time (nothing runs into the next icon of a sheet); a seamless
texture answers for its copies (`PixelDoc::wrapped`: a pixel beside the frame is the one it comes
back in at). A dropped file opens *New…* with a guess and the file's name filled in rather than
making something at once. A new thing from the library is looked at as a small project of its own
(`Workspace::library_look`, without loading the library's 300 models), keeps the library's id when
its name is the one the library files it under, and leaves no copy of the library's asset beside
it. Presets are the library's assets (a chest, a door with a lock, a lamp, a merchant), and a
preset of several assets is a structure (*Market trader with stall*), not code in the editor.
Pictures other than PNG are copied in as PNG (`fromfile::import_picture`): projects hold one
picture format. A loop region is the sound's (`SoundDef.loop_from` / `loop_to`), honoured
wherever it plays; the Library tab's sound player only listens, since a library asset isn't a
project's definition. Generate art is a page, not a window, because jobs take minutes.

**The Library tab** filters by what a kind is about from one table, `libfilter::FILTERS`: per kind
the fields that filter (a JSON pointer into the definition and how it reads: a value, its first
word, set or not, which of some fields hold something, the id's start), with labels and value
words from the field schema, so a kind gets filters without code of its own (a test checks every
pointer is a field of its kind; sounds are sorted by their id's start, since no field says what a
sound is for). The values offered are those the library's assets have, with counts; one value per
filter, numbers as a choice of the values that occur (spell levels and challenge ratings are few
and read better as words than as a range); filters combine with "and" (`LibQuery`, shared by the
tab, its script words and the agent tools `library_list` / `library_add`). The list draws only the
rows in view (it drew 10 frames a second with every row; 55 to 60 now). *Add N to the project* is
one step (`Workspace::library_add_many`), quick enough to need no job.

**Problems** are not checked again by themselves as assets change: a check took 90 to 150 ms on the
example, a stall after every pause in typing. The list dims with *The project changed since this
check* and *Check again*; the window checks once by itself a few frames after a project opens, and
a fix from the list checks again at once. A fix never guesses a deletion: there is no *Remove the
reference* (what removing means differs by where the name stands), only *Create it*, *Take it from
the library*, *Use another…*, *Choose one…* and fixes of one step (`problems::QuickFix`).

**Help** (`manual.rs`, `helpview.rs`) has the manual built in (a packaged editor has it without
files beside it, and it is exactly that editor's manual), read by a small Markdown reader of its own
rather than a crate: it needs anchors as the manual's links write them, links that lead to another
chapter of the tab and a search that knows a line's section (a test keeps every link leading
somewhere). A field's longer help is the manual's, found by the field's label. A tour's step is
ticked by what the project is like (`tours.rs`) and pointed at by the window (`tourpanel`); the only
things the window tells a tour are that a map's tab was looked at and the game started.

**Settings pages** keep `ProjectConfig`'s shape and group its fields (`schema::PAGES`). A faction's
id is a name like a flag's (`names::NameKind::Faction`, renamed by the same walk). A font for
Japanese, Chinese and Korean in the translation table is found, not shipped: the project's fonts
first, then the computer's (no new dependency; UI tests never load one). An export is written beside
its place and moved in whole (`exportjob::Staging`), so quitting, a crash or *Cancel* never leaves a
half-written game where the last one was; a Linux export of the example takes about 7.5 s on its
thread. The clean-up of unused files is offered on leaving from the project as it is on disk
(nothing is saved by the offer); looking through the example takes about 2 s, in which the window
stands still. Paths the editor shows write the home folder as `~` (`files::said_path`, `said_text`;
`typed_path` reads it back), not on Windows. Decided (2026-12-06): what a person reads in the window
says `~` (the status line, the toasts, the **Log tab**, `logpage.rs`: `Shell::log`, every command's
line this session, newest first, with a filter and *Copy*), while the editor's terminal lines
(`[editor] …`, `[models] …`) keep the full paths on purpose: they go into bug reports, where the
real path tells.

**Pictures of assets** (`thumbs.rs`). Nothing is drawn again for the UI: egui shows the engine's
own textures with the part that is the asset's: a sheet's frame, the picture a pose was drawn
into by the scene's pass (`Thumbs::figure`, `pose`; `Models::picture`), a material's texture. One exception: egui
blends colours already multiplied by their alpha and the engine keeps them apart, so a sheet shown
in the UI gets a multiplied copy the first time (soft edges would get bright fringes). Textures not
shown for 600 frames are given back to egui-wgpu. Structures are drawn as small maps of their own
into screens; the animation
stage (`animshop.rs`) paints egui meshes over the sheets' textures from the engine's
`animations.rs`, which works cels and particles out from the time alone.

**Project files** (`project_file.rs`): a project is one `<name>.rpgproject` in the `data.pack`
format. The editor never works inside it: `ProjectFile::open` unpacks it into a working copy
(`<data>/rustpg/work/<stem>-<hash of the path>`, or `<RUSTPG_EDITOR_CONFIG>/work` in tests) and
`Workspace::open_path` opens that folder as `project.root`, so the forms, the agent server,
play-tests and exports all keep working on plain files. A `.rpgwork` record in the working copy
holds the file's size and mtime and a fingerprint of the copy's files (paths, sizes, mtimes) at the
last unpack or pack; it decides at open whether the copy can be reused (also recovering work saved
after the last pack) or must be unpacked afresh (an unpacked copy of another state is set aside,
never deleted). Every two seconds (and after a save) the fingerprint is compared and, when it
differs, a thread packs the copy into a temporary file and renames it over the project file; the
record notes the temporary file as `pending` before the rename (a rename keeps size and mtime), so
an editor stopped between the two steps still recognises the file. A project file whose size or
mtime changed behind the editor's back isn't overwritten: the work goes to
`<name> (changed N).rpgproject`. **Save games** are no part of it (0.45, `playsaves.rs`): `pack::project_files` leaves `saves/` out of
the file and the fingerprint, and `ProjectFile::open` gives the project a folder of its own,
`<data>/rustpg/games/<id>/saves` (`<RUSTPG_EDITOR_CONFIG>/games` in tests), which the engine is told
by `project::set_saves_dir(root, …)` (a folder a project root, so several projects can be open in
one process) and the runner by `--saves DIR`. The id is `ProjectConfig::id`, written into
`project.ron` when the file is made or first opened, so a moved or renamed file finds its saves;
the folder's `belongs-to.ron` names the file it was opened as, and a second file with the id while
that one is still there is a copy: it gets a new id and starts without saves. A `saves/` found in the working copy
(files of before 2026-12-24) is copied there, nothing overwritten (`quick (2)`), and then removed.
Closing a project and quitting write it at once
(`Workspace::finish_project_file`, also from eframe's `on_exit`). Project folders are converted on
open (`<folder>.rpgproject` beside them), only once they load: a folder whose `project.ron` can't be
read leaves nothing behind, and every message about a project's files names the file the creator
can mend, never the hidden working copy (`project_file::creator_words`: "inside My
Game.rpgproject: maps/start.map"). `RUSTPG_FOLDER_PROJECTS=1` opens folders as they are,
which the smoke script's agent part relies on. **Repository mode** (`repo_mode.rs`): an editor
whose current folder is a checkout of the repository sets `RUSTPG_LIBRARY` (unless set) to the
starter library, so library writes land in `assets/starter_library/`, and opens
`example_project/` as a folder, not converted; the starter source folder never gets the starter
set applied (`starter::open_library`), which would bring back deleted assets. `RUSTPG_REPO=0`
turns it off. Started without a project, the window opens the checkout's `example_project` in
repository mode, else the home screen (`repo_mode::project_to_open`).

**The example's files that are the library's** (`crates/checkout`, 0.45): git keeps the 3,115 models, pictures and sounds the
example shares with the starter library only in `assets/starter_library/`. `example_project/.gitignore` lists them, so one file says
what is filled in and what git must not take, and `rustpg_checkout::fill` puts them in place as hard links (copies where there are
none). The game and the editor call it when the folder they open is a checkout's example (`fill_opened`; any other project costs a
look for the list), the scripts through `scripts/fill-example.sh`, `xtask dist` before it packages (the packages hold real files, not
the list), and the tests by the dev-dependency `rustpg-checkout-filled`, whose build script cargo runs again when a file is missing
or changed. What was filled in is noted in `.example_filled` (git-ignored: size, time, path): a file still as it was put follows the
library after a `git pull`, a file changed in the example is left alone and named. A write must never go *through* a link: the engine's
and the editor's writers rename a new file over the old one (test `writing_a_linked_file_leaves_the_librarys_alone`), and text
(definitions, scripts, translations), which people edit in place, is never on the list. A program that opens a linked picture and writes
into it changes the library's file with it; `git status` shows that. `cargo xtask fill-example --list` writes the list
again after a change of either side; `the_example_lists_what_it_has_from_the_starter_library` says when that is due.

**The agent server** (`mcp/`) is an MCP server (rmcp, Streamable HTTP on `127.0.0.1:7743/mcp` by
default) on a tokio thread of its own (`server.rs`). Tool calls travel to the main thread as
`AgentRequest`s and are executed against the workspace between frames (`Workspace::mcp_drain`: up
to 40 calls or 8 ms per frame), so a tool sees the editor's state like a user action; each call is
one history entry named after the tool, a tool that panics answers with an error and leaves the
editor running, and every write saves the project (`mcp_after_write`). Screenshots are answered by
whoever draws (`mcp_answer_shots` with a callback): in the window `MapView::shot` renders the tiles
asked for. A picture of the whole window (`screenshot_editor`) is taken out of the queue
(`mcp_window_shots`), asked of eframe as a screenshot, and answered when the picture arrives with
the next frame (`mcp_answer_shot`); without a window it says there is none. `play_test` (`play.rs`) plans the run on
the main thread, then runs the sibling `rustpg-game` binary with an autoplay script on the agent
thread and returns its status lines and screenshots; it warns when the runner's `--engine-build`
differs from the editor's (`export::runner_check`, the same check *Own window* refuses with). A file watcher (`watcher.rs`) compares the project's files once a second
(mtime and size) and reloads what changed on disk when the editor has no unsaved edits to it,
else asks. The tools are declared once in `tools.rs` (`mcp_tools!`: description, annotations,
parameters and the workspace function each one runs); the `Call` enum, the tool names and the
dispatch are generated from that block, and `mcp/coverage.rs` checks them against the command
registry. **Without a window**, `rustpg-editor --headless [PROJECT] [--mcp PORT] [--seconds N]`
asks for a graphics device of its own (`gfx::init_headless`; a software renderer only with
`RUSTPG_ALLOW_SOFTWARE=1`): with one it opens the project as `Gpu::Yes` and draws map pictures,
model sheets and checks off screen as the window does, without one as `Gpu::No`, and those tools
say so (`editor_state`: `Pictures: drawn|none`). It starts the server and loops: drain the calls,
answer screenshots, check the files and the project file once a second. Play-tests still start the
game. The server belongs to the editor, not to a project: it stays on when another project is
opened. `create_project` works only while no project is open (an agent never takes the person's
open project away), with an absolute path that doesn't exist or is empty; the window rebuilds
itself around a project an agent made (`McpState.made`). The agents' `undo` takes back map steps
only.

**The editor script** (`RUSTPG_STUDIO_SCRIPT`, `main.rs`) drives the real window. Its input words
(`click X Y [ctrl|right]`, `hover`, `drag`, `wheel`, `type`, `press`) become egui events that join
the window's own input (`raw_input_hook`), a batch a frame, so they go through the same widgets a
person uses; `mapclick` / `mapdrag` / `maphover` do it by tiles of the map view. Other words call
the window's functions (`tab`, `palette`, `goto`, `field KIND ID /POINTER VALUE` = a form's field,
`setting`, the workshops' and pages' words), `shot` saves the whole window
(`ViewportCommand::Screenshot`), `status` prints `[status]` and one line per part in view (`[game]`,
`[mapview]`, `[script]`…), `quit` ends without asking, `closewindow` is the close button, and any
other line is a command (`map.open village`, `edit.undo`). CLAUDE.md lists the words.

**The 0.35 editor** (macroquad and egui 0.31 through egui-macroquad) was deleted at the
switch-over (2026-11-28); its UI-free files had been copied into editor-core and adapted, with
their tests. Its code is in git history (`git show v0.35.0-alpha.1:crates/editor/src/FILE`).

## 6. Formats and compatibility rules

Until 1.0.0 compatibility is not kept (the maintainer's decision of 2026-12-01: ROADMAP.md,
*Compatibility until 1.0.0*): a feature is built the simplest way, and what stops loading is a
**Breaking:** line in the CHANGELOG; what costs nothing (the rules below) is still done, and from
1.0.0 on every format change comes with a migration. The break in force: everything a version
before 0.45.0 wrote (projects, maps, saves, packs) is refused with one
message, `project::MADE_BEFORE_045` (§2, *Older files*; decided on 2026-12-24). What the rules mean
per format:

- **RON structs** (definitions, map `Meta`, saves, settings, project): new fields get
  `#[serde(default)]` (or `default = "fn"`); never rename a field without an alias; variants of
  enums stored by name (`Action`, `Cond`, `TriggerOn`, `ZoneKind`, `OnUnlock` in v2 maps and in
  definitions) may be added anywhere by format, but are **appended** by convention. A new serde type also derives `schemars::JsonSchema` under the
  feature `schema`, or the editor's forms can't show it.
- **postcard** (map `Core`, `FileDecor`, `Ground`, `GroundChunk`): positional and without defaults. **These
  structs are frozen**: a new property of a map goes into the RON `Meta`, one of a decoration or a ground chunk into its spare
  block, or the format version is raised.
- **Game packs** (`data.pack`, and project files `.rpgproject`): the 8-byte magic `RPGPAK2\0` carries the version; a game refuses
  a pack with another magic, which is fine because a pack is only ever read by the runner it was
  exported with (the export checks `ENGINE_BUILD_TAG`). Project files are read by later editors:
  the format (and the keystream, pinned by a test) must not change without a new magic and a
  reader for the old one.
- **Packs** (`.rpgpack`, `packs.rs`): `packs::FORMAT` is the version of the pack format itself; a
  reader refuses packs of a newer format instead of half-reading them, and of an older one (below
  3, before 0.45.0) with the one message; 0.35's asset packages, plugin files and starter library
  files are refused with it too (`packs::check_is_pack`).
- **Saves**: `WorldState`'s fields all default but its `place`; unknown fields are ignored, so a newer save loads in
  an older game minus what it does not know. `SAVE_VERSION` (4 since 0.45) is written into every
  save; a save without it or below it is refused with the one message (`WorldState::from_ron`).
  `state::tests::minimal_save_loads_with_defaults` loads the smallest save
  (`tests/fixtures/saves/minimal.ron`) with every other field defaulted; `tests/play/
  save_round_trip.rs` plays the example a while, saves, loads and saves again and wants the same
  file (it found a save during the load's fade writing no map), and `tests/play/bad_data.rs`
  starts the example spoiled a little differently each seeded round (definitions, fields, ids and
  files broken or missing) and plays every map without a panic (0.36.2).
- **Libraries**: a library takes nothing by itself; a changed starter set reaches it only as the
  starter pack's update, asset by asset, which the creator looks at first (§2, *Asset library*); a
  library of an editor before 0.41.0 is offered the starter whole instead, one of 0.41.0 to 0.44.0 keeps its record under the
  pack's present id.
  Regenerate `starter_history.ron` whenever the starter set changes (the test says so); it keeps
  the fingerprints of versions this code can no longer read.
- **Script API**: functions are never removed or change meaning within a major version; a new one
  is registered in its section's file in `script/` and described once in the `API` table of `script_api.rs` (parameter
  kinds: `Arg::Id` for ids, `Arg::Line` for a line players read, `Arg::Text` for other words),
  which drives the editor's completion, renames, the script check, translation templates and the
  flag / variable collectors; the manual's chapter 8 (`Documentation/manual/08-scripting.md`) must describe it too (a test checks).

## 7. Verification tooling

| Tool | What it drives | Where it runs |
|---|---|---|
| `RUSTPG_AUTOPLAY="…"` | the game: key presses, clicks, saves, `status` (a line with every runtime state field), screenshots | every feature is verified with it; `Documentation/manual/17-testing.md` |
| `RUSTPG_STUDIO_SCRIPT="…"` | the editor's real window: clicks, typing and keys through egui's input, the map view by tiles, forms' fields, pages and workshops, any editor command, `status`, `shot` | the same; CLAUDE.md lists the words |
| `crates/studio/examples/mcp_smoke.rs` | a real MCP client against the agent server (`PORT`, or `PORT headless` against `--headless`): tools, resources, prompts, painting with undo, `write_asset`, `upsert_def`, `capture_structure`, `library_send`, `play_test` | the smoke script; by hand with a scratch library |
| `crates/studio/examples/mcp_build.rs` | an agent's whole job through the agent server: an empty project (and a scratch library and home) it makes and starts `--headless` on itself, a small game built with the tools only (maps joined by a transition, library assets and packs, a prop with states, an item, a character with a dialog and choice, a two-step quest, a script on an event, a translation), the project check, map pictures, and `play_test` playing it through (read from `status`) | the smoke script; by hand (`mcp_build WORK [PORT]`) |
| `cargo test --workspace` | unit tests: formats, library merges, scripting, translations, starter-library consistency, the field schema's tables; `crates/engine/tests/play/headless.rs` (in the binary `play` with the other tests that start a game, each in a process of its own) plays the example's house for 90 frames without a window and compares the screen with `tests/golden/house.png` (`RUSTPG_BLESS=1` writes it anew; skipped without a graphics adapter unless `RUSTPG_GPU_TESTS=1`); `crates/editor-core/tests/workspace.rs` works on a scratch copy of the example without a window (a change undone and saved leaves every file byte for byte, one history over maps and definitions, renames, building, placing); the studio's `ui_tests` modules click and type through egui's AccessKit tree with `egui_kittest` on workspaces opened `Gpu::No` (every control needs a name); kept pictures of the editor (`crates/studio/tests/golden/`): the map canvas (`map_house.png`) and the main screens (`screen_*.png`, `studio/src/snapshots.rs`: the real `Shell::ui` in an `egui_kittest` harness on a copy of the example, rendered by `egui_kittest`'s `wgpu` renderer on the device `gfx` draws with, so the engine's canvas, figures and asset pictures are in them), compared by `studio/src/golden.rs` with a channel tolerance and a share of differing pixels per picture (one set passes on NVIDIA and on lavapipe), a failure writing `NAME.new.png` and `NAME.diff.png` beside the kept one, `RUSTPG_BLESS=1` writing them anew | CI on every pull request, with Vulkan's software renderer (`RUSTPG_GPU_TESTS=1`, `RUSTPG_ALLOW_SOFTWARE=1`) |
| `scripts/ci/smoke.sh` | the game on a scratch copy of the example project (title, a map, the clock, an old save, quick save, a map change with its autosave, a turn-based fight, loading within its kept time: `LOAD_KEPT_MS` x `LOAD_FACTOR`), the editor's agent server without a window driven by the MCP smoke client, and the editor in a window opening a map (the folder becoming a project file) and quitting cleanly | CI's *Runtime smoke* job (Xvfb, lavapipe) on every pull request, running the binaries *Build, lint, test* built and uploaded before its tests (so it runs when a test fails too); locally with a display |
| `scripts/ci/package-smoke.sh` | a release's packages as packaged: the game (title screen and a clean exit, a map with `status` and its picture), the editor's agent server without a window (initialize, the tools, a map drawn off screen), the editor's window opening a map and quitting cleanly. A picture passes with 8 colours or more and none on more than 97 % of it; every run has a time limit (GNU `timeout`, Perl's `alarm` on macOS, a watchdog) | CI on release PRs and manual runs: *Packages* (the AppImage, Xvfb + lavapipe), *macOS package* (the signed app, `macos-latest`, paravirtual Metal); locally on any build on Linux or macOS (bash, curl, Python 3). The Windows zip has none since 0.42.0 (Vulkan only; GitHub's Windows runners have no Vulkan device): it runs under Proton by hand |
| `RUSTPG_PERF=1` (`engine/src/perf.rs`) | the loading report (each step of starting the game, the ten slowest models, the first frame, the poses settled, resident memory, the poses kept), map changes, saves, fight rounds, and once a second the frame's time by system (`perf::span` around occupancy, schedules, patrols, A*, sorting, live poses and pictures made, the scene, drawing by kind), as `[perf]` lines; the editor's project open, first map tab and Play | by hand; `measure.sh`; the smoke script's loading check |
| `scripts/perf/measure.sh` + `stress.py` | a project played the same way each time (standing, walking, a fight's round, a map change there and back with its autosave; three runs, the medians) on the GPU, the integrated GPU (presenting to a headless Weston, `scripts/perf/in-weston.sh`: the desktop's compositor won't take its buffers; it stands in for weak graphics beside lavapipe) or lavapipe, those two in a container (`scripts/perf/measure.Dockerfile`), debug or release; `stress.py` makes the big project through the agent server (a seed; not shipped) | by hand, for the numbers below (§8, *Measured baselines*) |
| `scripts/studio/shots.sh` + `compare.py` | the renderer comparison set: the same autoplay runs with two runners (`RUSTPG_FIXED_STEP`: every frame a sixtieth of a second), compared picture by picture. 0.35's runner honours the fixed step only with a macroquad patched for it (built in a scratch worktree of `v0.35.0-alpha.1`); against the new renderer the UI screens came out identical and world scenes 0.0 to 0.5 % of pixels apart, single pixels along rotated edges | by hand (0.35 against the new renderer) |
| CI (`.github/workflows/ci.yml`) | *Branch policy*, *Build, lint, test* on every PR; *Version*, the release builds (`builds.yml`: every platform at once), *Packages* (assembles AppImage/Flatpak/Windows/macOS, an Xvfb smoke run of game and editor), *Windows*, *macOS*, *macOS app*, and the macOS app's smoke run on a Mac (*macOS package*: `package-smoke.sh`, advisory) on release PRs (`release/X.Y.Z`); a merge into master with the tested tree only reports | GitHub Actions |
| Release workflow | on a version without its tag (a merged release PR): publishes the packages of the merged PR's CI run (builds them only when they are gone), tags | pushes to master |

**The kept pictures' tolerances** (`studio/src/golden.rs`) were measured, not guessed: a pixel
differs when a channel is off by more than the tolerance, a picture fails above a share of such
pixels: the editor's own screens 16 per channel / 0.05 %, screens with the engine's drawing in them
24 / 0.1 %, the items' cards (nearest-filtered icons) 24 / 1.5 %, the map canvas alone 24 / 0.5 %
(tightened on 2026-12-03 from 1.5 % and 3 %, which let a stale `screen_item.png`, 0.21 % off, pass).
On the NVIDIA card that wrote them the pictures come back byte for byte; on lavapipe (measured
2026-12-03 in Arch's and Ubuntu 24.04's containers, which agree) `screen_items` is 0.58 % off (the
icons' edges; Ubuntu 22.04's, CI's, was 0.71 % on 2026-11-30), `screen_item` 0.005 %, the canvas
0.04 %, everything else 0 %. The game's `house.png` (`engine/tests/play/headless.rs`) is compared
by parts with the same channel tolerance of 24: the whole picture, the hero's panel, the clock, the
action buttons and the corner buttons 0.5 % each, the hero 1 %, the minimap 5 % (lavapipe: 0.08 %
whole, 2.3 % on the minimap, 0 % elsewhere; the card: byte for byte; the stale picture of
`3e6ac1fe` fails with 2.9 % whole and 22 to 45 % on the HUD's parts). They are rendered with `egui_kittest`'s `wgpu` feature on gfx's device
(`gfx::gpu::headless_parts`), not its `snapshot` feature, which would have brought three crates and
a second bless variable. Nothing in them may change between runs: paths through named places,
fps said as 60, the version masked, gfx's clock on a fixed step.

**CI's shape and its reasons** (measured 2026-11-30 over the pull requests' runs): a pull request
costs about 9 to 13 runner minutes (it was about 22): *Build, lint, test* 7 to 11 minutes with a
warm cache (its tests about one), *Runtime smoke* 2 more. `master` fills its own cache: the merge's
push looks it up (`lookup-only`) and compiles without testing only when there is none for the
`Cargo.lock`, so a new branch starts warm (a cold job took 16 to 21 minutes). A pull request that
changes only documents no check reads reports its checks as passed without running them
(`scripts/ci/needed.sh`; the manual, `CHANGELOG.md`, the workflows and the pictures are read by
tests or built in, so they still run). Tried and dropped: unoptimized workspace binaries for the
smoke (too slow for its timed steps), a build of its own in the smoke job (3 minutes sooner, twice
the runner minutes), optimizing only the dependencies (the tests took 4.8 minutes, not one);
`cargo nextest` (the tests take a minute), mold or lld (`rust-lld` links already). The platform
jobs (*Windows*, *macOS*, *Release builds*) run only for release pull requests and can't have warm
caches (a release branch reads only `master`'s, and filling those at every merge would cost a Mac
and a Windows runner each time); a release-shaped run takes 20 to 28 minutes, most of it the macOS
builds, whose time varies with the runner (the same build took 7 and 19 minutes).

## 8. Caveats and performance characteristics

Known properties of the current implementation (see the CHANGELOG for what each release changed):

- The ground is one quad per visible chunk with the ground shader; decorations near the view are
  drawn one quad each, and consecutive quads of the same texture share a draw call (with 0.35's
  renderer, 125 000 decorations on the 1024 × 1024 Wilds drew in under half a millisecond of CPU).
  Above `OVERVIEW_THRESHOLD` visible tiles (60,000) the editor draws a map as its `Overview`, one
  pixel per tile (the ground's colour, the colour of the decorations standing on the tile,
  refreshed when they change). Entities outside the view (with a margin for tall props) are
  skipped.
- Text uses the fonts built into the engine (`fonts::BUILTIN`, since 0.37: Alegreya Sans, Alegreya,
  Cinzel, EB Garamond, IM FELL, Noto Serif CJK cut to the runtime's texts; about 1.2 MB of the game
  binary) after the project's own, and gfx's ProggyClean last, measured per draw. The game draws
  its windows at an interface scale of their own (gfx's `set_ui_scale`: the screen's points
  divided again; `Game::interface_on` before the HUD, 1 for the world; text is rasterized at the
  drawn size, so it stays sharp). *Auto* is the window against the 1280 x 720 the layouts were
  made for (0.6 to 4, `settings::auto_interface_scale`); no size is drawn larger than keeps the
  960 x 700 character window on screen (`largest_interface_scale`). The runtime's `draw_text` / `measure_text` (`runtime/text.rs`) look every string up in
  the language's runtime texts first (`lang::tr_ui`, a hash lookup; English copies nothing);
  `draw_plain` / `measure_plain` draw content that is translated already. With project fonts
  (`ProjectConfig.fonts`, `defs/fonts.ron`) a string is split into runs: each character goes to the
  first font of the current role's chain (`text::role`: ui, dialog, hud, title, map, number; then the
  fallbacks; then the role's built-in fonts, `fonts::builtin_chain`; then ProggyClean; a role without a font of the project: its built-in fonts,
  the fallbacks, the built-in CJK fonts: `text::role_chain`) whose character map (`fonts::Coverage`, read with ttf-parser
  once at start) has it, and each run is drawn with `draw_text_ex`. Pixel fonts are drawn at whole
  multiples of their grid (`FontDef::draw_size`) with Nearest filtering. Without project fonts the
  calls go straight to gfx. Wrapping is `text::wrap` / `wrap_counted` (lines and
  the characters each uses, for text that types out): pieces split at spaces and, in Chinese and
  Japanese, between characters except before closing / after opening punctuation (`breaks_anywhere`,
  kinsoku sets), measured with `measure_plain`.
- Dialog message codes (`dialog_codes.rs`) are kept in the text through translation and
  `expand_text` (which leaves `{x:…}` alone). The dialog box (`runtime/ui.rs`, `Dialog::new`)
  replaces each colour / icon / pause / speed code with a private-use character (U+F0000 + its
  index), so the codes' places survive `text::wrap_with` (a code measures nothing, an icon a
  square) and the typing counts them; drawing switches colour at them and records icon spots that
  `Game` fills with item icons. `{name:…}` and `{at:…}` are applied when the box opens; a leading
  `{at:…}` is split off before the translation lookup (`split_box_at`), and `lang::content_texts`
  leaves it out the same way.
- The title screen and the pause menu (`menus.rs`: `ProjectConfig.title`, `.menu`, `.credits`) are
  built by `runtime/menu.rs::rows()` from their entry lists; an empty list is the built-in one
  (`TitleScreen::DEFAULT`, `PauseMenu::DEFAULT`), so old projects keep their menus. A custom entry
  is `Row::Custom(function)`: the pause menu closes and queues `Action::RunScript`; the title screen
  stays open and steps the action runner once at once (menus pause the game, so instant actions run
  and waiting ones stay queued). The title's map is loaded behind it at start and on *Quit to main
  menu* (`title_map`, `Game::title_scene`: camera tile, held hour, music); a picture background and
  the logo are sheets drawn in `draw_menu`.
- Picture layers (`pictures.rs`): `WorldState.on_screen.pictures` by layer, each with its look and a move
  in progress (`PictureMove`: from, to, elapsed, easing), advanced in `update` and drawn in
  `runtime/pictures.rs` after the world, its lighting and weather (screen pictures by
  `script_ui::Anchor`, map pictures through the camera), before the fades and the HUD; additive
  blending uses a material made once.
- Script UI (`script_ui.rs`): HUD elements live in `WorldState.on_screen.hud` (by id, saved), set by the
  script functions directly on the world the script holds; `runtime/script_hud.rs` draws them every
  frame with the HUD (texts through `expand_text`, bars reading `script_ui::Source`: a variable, a
  number, `hp:NAME` / `max_hp:NAME` of a character on the map). `window_open` / `window_close`
  write `WorldState.asks.window` (`#[serde(skip)]`); the game takes it after scripts ran (once
  per frame, and right after a window button's function) into `Game.windows.script`, a modal panel
  whose update runs before the menus. A button pushes `Action::RunScript` and steps the action
  runner once, so a function that reopens the window refreshes it at once.
- Audio (`audio.rs`) works over gfx's sound functions (§3), which know only volume and looping, as
  macroquad's mixer did. Loading reads only each file's headers (`check_format`, `header_frames`: its
  format and length; one that can't be read is an error then, `Audio::errors`); a sound is handed to the
  mixer the first time it plays (`Audio::sound`, kept in `made`): a WAV up to `STREAM_WAV_BYTES` (256 KiB)
  is decoded whole there and then (0.01 to 0.34 ms for the example's effects in a debug build), every Ogg
  Vorbis file and longer WAV is streamed (opening it takes 0.5 to 0.8 ms; decoding an Ogg whole took 2 to
  57 ms), so the first play never waits for a decode and nothing is decoded beside the frame. A file
  damaged past its headers is said the first time it plays (`Made::Broken`). Streamed sounds no longer
  heard that aren't the music, an ambience loop, the music effect or the preview are let go once a second
  (`let_go`, from `tick_music`); sounds decoded whole stay. Muted (`RUSTPG_MUTE`) nothing reaches the
  mixer and no sound device is opened. The rest: *Play sound*'s pitch and pan are rendered into stereo variants
  (`pitch_pan`) cached by id, pitch and pan; music is prepared for gapless loops by `loop_ready`
  (resampled to 44.1 kHz and stretched to whole mixer buffers of `MIX_BUFFER_FRAMES`), a
  preparation made for quad-snd's gap at the loop point that still runs on kira; *Play music*'s
  crossfade keeps the old track playing in `music_out` while both gains move; a music effect sets
  `effect` and `duck` (the music's extra gain) in `tick_music`, which `update_battle_music` calls
  once a frame. The project's `sfx.level_up` / `sfx.victory` are played as music effects
  (`progression.rs`, `battle.rs`: `Battle.won` counts the player's defeats in a fight).
- The camera (`Game::camera`) looks at `camera_focus()`: the player, or a `CamMove` of the
  *Camera* action (`runtime/camera.rs`: from the focus it had, eased toward a point or an entity,
  with a zoom multiplying the view scale). `update_camera` sends it back to the player once the
  main runner is idle, no cut-scene plays and the move arrived. *Scroll text*
  (`runtime/scroll_text.rs`) is a modal overlay updated before the menus, so it also rolls over
  the title screen.
- Common events (`common_events.rs`, `defs/common_events.ron`): *Call common event* returns
  `Step::Insert` of the event's actions with the caller's `ActionCtx`. `runtime/common.rs` runs
  after the main runner each frame: parallel events keep one `ActionRunner` each in
  `Game.events.common` (dropped when the flag is cleared, cleared on load); an autorun event is
  pushed into the main runner while it is idle and its flag is set, so it freezes the player like
  any running event.
- Animations (`animations.rs`, `defs/animations.ron`): an `AnimationDef`'s cels, emitters,
  flashes and sounds are pure functions of the time (`Cel::pose`, `Emitter::particles`: each
  particle's start, direction and speed hash from its number), so the editor's animation stage
  (`studio/src/animshop.rs`, egui meshes over the sheets' textures) and the game draw the same. `runtime/animations.rs`
  keeps `Game.effects.anims` (id, point, target, age; flashes and sounds started as the age passes them,
  dropped after `length`) and `tint_flashes` (a target's figure drawn again through the hit-flash
  shader in the flash's colour). `spawn_effect` plays an animation when the sheet id names one
  (*Play effect*, `effect()`, spell impacts); `AttackSpec.anim` (from `Weapon.hit_anim` /
  `StatAttack.anim`) plays in `land_attack`, `ItemDef.use_anim` in `use_item_now` /
  `use_item_on`, a class `Act`'s `anim` in `use_class_act`. A field that names a sheet or an
  animation reports both kinds as references; `Database::refs_of` keeps the one that exists.
- Cut-scene timelines (`cutscenes.rs`, `defs/cutscenes.ron`): a `CutsceneDef` holds tracks of
  `Cue`s (time, wait, an `Action`). *Play cutscene* looks the id up first and plays
  `CutsceneDef::actions(from)`: the cues sorted by time with *Wait* actions between them, cues
  that don't wait wrapped in `Action::Parallel`, which starts a side `ActionRunner`
  (`Game.events.side`, updated after the main runner in `runtime/common.rs`; cleared on load). A
  start time (`--cutscene-at`, `Game.events.cutscene_from`) turns the earlier cues into their end state
  (`catch_up`: walks become *Place*, moves take 0 s, dialogs and sounds drop out). In the editor,
  editor-core's `cutscene.rs` works out where the actors are and what the camera frames at a moment
  (walks at the walker's speed, pans over their seconds; a dialog takes no time), the map's tab
  shows it while the timeline (`studio/src/timeline.rs`) is in view, and *Play from here* plays the
  cut-scene in the Play tab from the playhead.
- UI skins (`skin.rs`: `SkinDef` in `defs/skins.ron`, `ProjectConfig.skin` = the game's) are drawn
  by `runtime/skin.rs`, the one place window chrome comes from: `panel`, `section` (a panel inside a window), `dialog_box`, `name_box`,
  `hud_frame`, `button_picture` / `button_fill`, `cursor`, `toast_box`, `bar` (HP, spell slots, XP) and
  `text(kind, builtin)` for window texts. Every function takes the colour its place always used and
  returns it unchanged unless the skin sets that part, so the built-in look stays pixel for pixel
  (high contrast always draws the built-in look: `cur()` returns the empty skin then). `install`
  runs once at game start; it resolves the skin's pictures to textures (sheet frames) and hands its
  colour names to `dialog_codes::set_skin_colors`. Pictures are nine-slices
  (`render::draw_nine_slice`, rectangle maths in `skin::nine_parts` / `repeats`). `skin::draw_preview`
  draws a sample of a skin (the 0.35 editor's skin form showed it; the new editor doesn't call it
  yet). World drawing (markers, damage numbers, speech bubbles) is not skinned.
- The hot definition lookups (`db.item(id)`, `prop`, `character`, `texture`) go through
  an id index that verifies its hits and falls back to a scan, so an index left stale by an
  in-place edit is slower, never wrong; `Database::reindex` refreshes it.
- Characters are 3D models drawn live in the scene (`render/model/`, `render/scene3d/`):
  - The game reads a model when something first needs it (*Loading and threads*, §4): the first
    map's before the game starts, side by side, the rest beside the frame while it plays; the
    editor reads all of them when it opens a project, side by side. The example's models are about
    34 MB of GLB in 398 definitions and 224 item models (the village needs 108 of them at the start); a project
    with more assets doesn't start slower, it loads more beside the frame.
  - A pose (model, colours, gear, animation frame at the clip's fps, facing and `turn`) is put
    together once and kept live: its meshes stay on the card once per model, the pose keeps only its
    bones (a few kilobytes), and the scene's shader skins them every frame. Looping animations play
    on the clock at their clip's fps, so a character standing in view asks for every frame of its
    idle clip in turn (the kit's idle is 10 s at 8 fps, 80 poses per look and facing): each is bones,
    not a picture. At most `LIVE_PER_FRAME` (6) new ones are made a frame (about half a millisecond
    each), a figure meanwhile showing the nearest moment of the same pose; `LIVE_KEEP` (2,048) are
    kept, past it those not asked for in the last 300 frames go (before 0.39 an atlas of rendered
    pictures, 8 pages at the default, was cleared again and again on the village). Still pictures of poses (the editor's
    thumbnails and workshops, contact sheets, busts) are drawn through the scene's pass into
    pictures of their own, at most `RENDERS_PER_FRAME` (24) a frame, kept until they take
    `PICTURES_MB` (96 MB), the one drawn from longest ago going first.
  - Walkers on a diagonal are drawn turned an eighth from their four-way `Facing` (`PoseReq::turn`,
    from `Body::heading`, the last frame's step; `ProjectConfig::eight_facings`): their walk poses
    double, the facing itself (interaction, maps, saves) stays four-way.
  - Recoloured model textures (one per model and colour set, `Loaded::textures`) are never evicted:
    bounded by the looks actually drawn. `status` prints `models=` live poses / pictures kept /
    pictures drawn this frame / in all / let go of; `RUSTPG_PERF=1` the `poses` line once they
    settled.
- Pathfinding (`path.rs`) runs on the tile grid with a node budget per search and tells "no
  route" from "out of budget"; walkers (`patrol.rs::walk_to_tile`, shared by patrols, schedules,
  companions and chasers walking home) re-plan once per blockage and give up after four seconds.
  Planning and the broad phase of collision read the per-frame occupancy grid
  (`runtime/occupancy.rs`); code that moves an entity by more than a tile within a frame calls
  `occupy(i)`.
- Two collision grids per map: `Loaded::solid` (walking) and `Loaded::shot` (shots and sight:
  tiles with half their cells of a *Solid* material, not *Low*; a tile painted *force solid*
  counts). Movement tests the cells under a hitbox exactly (`tile_solid_cells`).
  Solid props that aren't `low` add `OCC_HIGH` to the occupancy grid; `Game::blocks_shot` reads
  both and is what projectiles and `line_clear` (aiming, enemy and companion line of fire, enemy
  sight) use.
- Pixel ↔ tile conversions follow `grid.rs` (feet one pixel above the tile's bottom edge; props an
  even number of tiles wide stand on a tile edge).
- `status` prints frame timing (`fps=`, `frame_ms=`, `update_ms=`, `draw_ms=`), the last flush's
  draw calls, passes and CPU time (`gpu=`) and the number of path searches (`astar=`) since the
  previous `status`; `RUSTPG_PERF=1` logs them every second.
- Files are written whole or not at all (`sys::write`: temporary file + rename; the editor's `files::write_file` over
  `sys::write_synced` puts it on the disk first). A definition
  entry or a map object that can't be read is left out with a log line, and the editor backs the
  file up before it could save without it and says what was left out in a bar until it is
  dismissed (`Workspace.notices`).
- A graphics adapter is needed: players on a software renderer get a message, not a slow game
  (`RUSTPG_ALLOW_SOFTWARE=1` lets tests through). The editor's forms and pages are tested
  without one (`egui_kittest` on `Gpu::No` workspaces: no textures, sounds or models); what draws
  (the map view, the game in a tab, the workshops' pictures) is tested through editor script runs
  in the real window and the headless golden picture. The game, the editor's agent server and the
  editor's window run in CI (`scripts/ci/smoke.sh`).
- **Earlier measurements** (an NVIDIA RTX 4060 on Linux with Vulkan, debug builds unless said;
  loading, frames and where they go are in *Measured baselines* below; more in §3 to §5 and §7
  beside what they measure):
  - a frame of the forest map: 0.8 ms of CPU drawing and 1.5 ms sending 1,377 draw calls in 6
    passes (with macroquad, which flushed at every camera change, 4.7 ms); without vsync the forest
    runs at about 600 frames a second, the house at 4,000;
  - fifty items on the village square: as icons 60 fps (16.7 ms a frame, the worst 20.6), drawing
    1.2 ms; as 3D models 59 fps (16.9, the worst 36.1), drawing 1.7 ms, 50 more poses in the atlas;
  - the editor's map view of the village (80 x 60 tiles, 130 things, 475 pieces of scenery) draws in
    0.4 to 1.9 ms of CPU a frame; the editor holds 60 fps with six maps open, one of them 1024 x 1024;
    its resident memory settles at about 1.4 GB over 33 restarts of the Play tab;
  - on the test Mac (M2, Metal) the game holds 60 fps in the house and the village, but handing a
    village frame to Metal takes about 5 ms (0.3 ms with Vulkan on Linux): worth a look before big
    maps;
  - the starter library (2,681 assets) is read with its filters' values in 96 ms, a library of 6,991
    in 144 ms; 42 assets with what they need are added to a project in 155 ms, 125 spells in 223 ms;
    the Flags and variables survey of the example (55 names) takes 0.09 s.
- A game binary older than the engine cannot read new map data. The editor's own Play tab runs the
  game inside the editor and can't differ; the agent server's `play_test` compares
  `rustpg-game --engine-build` with its own fingerprint (the sources and `.ron` files of the engine and of `gfx` plus the versions of
  the crates that define the file formats) and warns. Every runner also carries the fingerprint as
  `ENGINE_BUILD_TAG` in its bytes, so the exports check runners they can't run (other
  platforms) and refuse one built from another engine.

### Measured baselines

**The first frame** (0.41, taken 2026-12-10; a debug build, the RTX 4060 shared with other work, off screen at 1280
x 720 without vsync, `RUSTPG_PERF=1`, every run with a fresh scratch home, so the driver's shader cache starts cold;
three runs each, the median and the runs; *before* = the same branch before the change):

| | before | after |
|---|---|---|
| village: the first frame itself (ms) | 1047 (1047 / 1104 / 1042) | 5.9 (5.6 / 5.9 / 5.9) |
| village: the first frame, since the start (ms) | 3042 (3722 / 3042 / 2944) | 2270 (2350 / 2265 / 2270) |
| village: the game made, since the start (ms) | 1937 (2675 / 1937 / 1901) | 2264 (2344 / 2258 / 2264) |
| forest: the first frame itself / since the start (ms) | 1066 (1002 / 1066 / 1068) / 2886 | 4.3 (4.3 / 5.2 / 3.3) / 2154 |
| tavern: the first frame itself / since the start (ms) | 682 (674 / 690 / 682) / 2446 | 3.6 (3.4 / 3.8 / 3.6) / 1942 |
| tavern to village (the map read beside, not kept): the worst frame of its first second (ms) | 538 (586 / 538 / 534) | 32.2 (31.4 / 32.2 / 35.3) |
| village to tavern (kept in the cache) | 100 (99.4 / 100 / 105) | 4.6 (5.7 / 4.3 / 4.6) |
| tavern to village again (kept) | 330 (345 / 330 / 324) | 46.1 (45.8 / 46.5 / 46.1) |
| tavern to forest | 561 (561 / 542 / 566) | 46.0 (48.5 / 46.0 / 43.5) |
| forest to tavern | 104 (96.3 / 105 / 104) | 3.7 (3.9 / 3.4 / 3.7) |
| made ready during the fade (ms; the fade is 250): to the village, again, to the forest | - | 394, 103, 475 |

The game is made 0.1 to 0.3 s later (the frame drawn ahead, 75 to 110 ms, and pipelines it waits for) and its first
frame is shown 0.5 to 0.8 s sooner. What is left in the first frame of a map change (the frame the map is entered
in, behind the black): entering it (15 to 25 ms), the live figures' first poses (`pose_live`, 12 to 16 ms) and the
cover and HUD; the first map change to the village and to the forest keeps the screen black 0.15 to 0.25 s longer
than the fade (`ARRIVAL_WAIT`). The `before` binary ended with a crash at exit in 4 of its 15 runs (exit codes 139 and 134,
`double free or corruption`), the changed one in none of these 15 and in 2 of about 40 runs while it was
built: the crash was older than this change, and is mended since by destroying the device before the process
ends (§3, *The end*).

**A map change's first second** (0.41, taken 2026-12-10, the same way: `RUSTPG_PERF=1`, a cold driver cache, three
runs each; the village from a crafted save (F9), then to the tavern and back; the tavern to the forest and back;
*before* = the branch with only the new `[perf]` parts, *after* = with the figures' textures made during the
fade, the poses' time budget behind the black, the let-go in the next update, the freed pages given back on a
thread and the look's size read without loading its model; runs started only while no other game used the card,
which another session shared):

| | before | after |
|---|---|---|
| the first frame on the tavern (ms) | 3.7 (3.1 / 3.7 / 11.9) | 3.4 (3.4 / 2.1 / 4.1) |
| to the village after the load: the worst frame of its first second (ms) | 59.8 (28.7 / 59.8 / 69.0) | 10.3 (9.1 / 10.3 / 11.9) |
| to the village again | 44.2 (43.2 / 44.2 / 75.5) | 9.3 (9.3 / 11.3 / 8.6) |
| tavern to forest | 42.0 (41.0 / 42.0 / 59.2) | 17.2 (15.7 / 17.2 / 23.2) |
| back to the tavern | 3.9 (3.9 / 3.1 / 6.9), 6.5 | 3.0 (3.0 / 2.9 / 3.2), 4.5 (3.9 / 96.9 / 4.5) |
| made ready, since the fade began (ms; the fade is 250): village, again, forest | 507, 100, 466 | 310, 84, 360 |
| the worst frame of the whole run (ms): village runs, forest runs | 71.9, 42.0 | 20.4, 17.2 |

The 96.9 ms frame is drawing alone with no part named (update 0.2 ms), as the stalls seen while another game
drew on the card; the slowest named frames left are the fade-out's steps (`prepare_arrival`, the water field 16
to 18 ms). The black after the fade is not longer: the arrival is ready 60 to 160 ms after the fade has reached
black instead of 200 to 520.

**One way of drawing** (0.39, `3d-cleanup`, taken 2026-12-06; release builds, the RTX 4060, off screen
at 1280 x 720 without vsync, `RUSTPG_PERF=1`, ten seconds standing after loading, two runs each;
*0.38's drawing* = the old drawing of the same branch before it left (`RUSTPG_3D=0`, the pose
atlas and the sheared shadows: 0.38's renderer), *3D* = the scene with MSAA and the sun's shadows):

| | 0.38's drawing | 3D, old drawing still there | 3D alone |
|---|---|---|---|
| the village square: frame avg / worst (ms) | 1.4 / 4.9, 1.2 / 3.7 | 1.3 / 4.0, 1.2 / 3.8 | 1.2 / 3.5, 1.1 / 3.4 |
| the stress map (200 x 200, 3,508 entities): frame avg / worst (ms) | 3.2 / 21.2, 2.8 / 21.3 | 3.2 / 11.0, 3.1 / 7.7 | 3.1 / 7.6, 3.1 / 9.4 |
| the square: game made (ms), resident memory then (MB) | 487, 412; 1,242, 1,242 | 453, 424; 1,230, 1,241 | 372, 416; 1,235, 1,232 |
| the stress map: game made (ms), resident memory then (MB) | 642, 560; 1,549, 1,540 | 589, 548; 1,550, 1,543 | 615, 550; 1,552, 1,543 |
| lavapipe (release, Xvfb; 3D without shadows and smoothing, as a software renderer starts): the house / the pond / the square (ms a frame) | 11.5, 10.5 / 33.8, 50.7 / 33.5, 79.8 | 22.7, 23.1 / 50.8, 70.1 / 51.3, 88.6 | 21.2, 22.3 / 50.4, 50.4 / 50.5, 50.0 |

The square's scene: 92 solids of 24 models, 57 blocks, 339 cards, 10 figures (1,605 bones), 108
draws, 377,000 triangles (the figures 320,000 of them), 14 to 17 MB of meshes on the card, 48 MB of
the scene's own pictures; its live poses after 20 s: 692 made, 7.6 MB of bones, no picture of a
pose. On a card the scene costs nothing against 0.38's drawing; a software renderer pays for the
figures' triangles (the maintainer accepted it on 2026-12-06; lighter figure meshes were a proposal in
the roadmap). Measured on 2026-12-15 (release, llvmpipe of Mesa 26.3.1 on 6 cores, 1280 x 720 off screen) a software frame is the
rasteriser's `draw_submit` almost alone, and the figures are not what it costs: the village's start view (9 figures, 182,833 triangles)
24 ms, its corner (2 figures, 70,593 triangles) 20 to 34 ms, the forest (2 figures, 117,570 triangles) 14 to 21 ms. So the lighter
heads and hair were not built; the grade pass (1.2 to 1.9 ms in the village) and the wind (0.06 ms) gave nothing to gain either
(*Known gaps*, also for the half of the frames that take 55 to 89 ms there).

**The smooth renderer** (0.37, taken 2026-12-02 with `scripts/perf/measure.sh`, three runs each, the
medians; debug builds on the RTX 4060, load averages about 3; *before* = master's binary of the same
day, *after* = the branch's; both windows 1280 x 720, where the view's density is the old one, 2 image
pixels per world pixel; then the branch alone at 1920 x 1011, the tallest window the desktop gave):

| | example before | after | stress before | after |
|---|---|---|---|---|
| load: sheets (ms; their clear pixels bled, mipmaps from 2x) | 40 | 119 | 72 | 225 |
| load: models (ms; no 32-colour reduction any more) | 143 | 35 | 214 | 61 |
| load: first frame itself (ms; ground atlas with mipmaps, poses) | 27 | 102 | 21 | 62 |
| idle: frame avg / worst (ms) | 0.9 / 4.2 | 1.0 / 6.2 | 3.1 / 11.6 | 3.3 / 12.1 |
| walking: draw (ms) | 0.5 | 0.9 | 1.1 | 1.4 |
| fight: frame avg (ms) | 1.7 | 2.0 | 0.3 | 0.5 |
| resident memory on the start map (MB) | 725 | 710 | 798 | 883 |
| pose atlas (textures in use, big poses' own counted; poses) | 11 of 1024 (487) | 2 of 2048 (493) | 7 of 1024 (1,625) | 2 of 2048 (1,619) |

At 1920 x 1011 (density 2.83: twice the image pixels of 0.36's poses) the forest of the example runs
at 1.2 to 1.3 ms a frame (draw 0.9), the stress project's 200 x 200 map at 3.1 to 3.4 ms (draw 1.4 to
1.6) with 2,400 poses on 5 of the 8 pages (80 of 128 MB) and no page cleared, resident memory about
1,020 MB when the game is made (930 before at 720p). The look study's prototype (all poses at 6 image
pixels per world pixel, 2 x 2 supersampled, 8 pages of 2048) had found about double the memory and 5.3
to 6.6 ms a frame on the stress project: rendering at the view's density instead keeps the atlas at
a quarter to a half of that and the frame within 0.3 ms of 0.36's. What grew is loading: bleeding
sheets' clear pixels and making mipmaps (CPU, at load) cost the example 80 ms and the stress project
150 ms; the 32-colour reduction that went saves about as much on the models.

**The world's painted art** (0.37, 2026-12-02; debug build, 1280 x 720, `RUSTPG_PERF=1`, the
example before and after): the game made in 235 ms before, 1,075 ms after (sheets 121 to 271 ms,
materials 3 to 44, buildings 25 to 675); resident memory at the start 891 to 1,640 MB (sheets 134 to
259 MB, materials 2 to 113, other pictures held on the CPU 86 to 426); the steady frame unchanged
(about 1 ms of drawing). The first sight of the village's buildings costs a frame of 1.2 to 1.5 s
(94 ms before): each building's atlas of 8x pictures is large (*Known gaps*). The pictures are
256-colour PNGs (libimagequant, dithered) where they keep 38 dB: the starter library grew from 122
to 174 MB instead of 238, the example from 87 to 123 MB.

**The finer figures** (0.37, 2026-12-03, look D): a hero with clothes and hair 7,826 to 20,015
vertices, a goblin 5,246 to 14,489, the wolf 2,789 to 8,498; the kit's files 44 to 86 MB in the
starter library, 34 to 65 MB in the example; a full build of the kit 23 minutes in four Blender
processes (otherwise it smooths only what changed, by a cache of hashes); the example's models
load in 45 ms instead of 32, the game takes 108 MB more at the start, its frames are as fast.

**After 0.36.2's loading** (*Loading and threads*, §4; taken 2026-12-01 on the same machine with
`scripts/perf/measure.sh`, three runs each, the median and the best in brackets, load averages 2 to
5 unless said; the before column is the 0.36.1 binary measured the same hour, the table further
down is its first measuring):

| | before | after |
|---|---|---|
| example release NVIDIA: game made (ms) | 1718 (1672) | 228 (199) |
| of it: 3D models (ms) | 1125 (1080) | 115 (90): the village's 108 models and item models |
| of it: sounds (ms) | 385 (378) | 107 (102), beside the models: 0 ms waited |
| of it: sheets (ms) | 104 (95) | 40 (38) |
| first frame, since the start (ms) | 1964 (1955) | 464 (457) |
| resident memory when the game is made (MB) | 834 to 836 | 699 to 730 (the rest of the models arrive beside the frame: the same as before once all are read) |
| example debug NVIDIA: game made / first frame (ms) | 2593 (2500) / 2852 (2764) | 319 (316) / 622 (576) |
| example debug lavapipe: game made (ms) | 2833 (2719) | 343 (283) |
| stress release NVIDIA: game made / first frame (ms) | 2226 (2208) / 2551 (2505) | 344 (296) / 613 (571) |
| editor, debug, project opened: its models (ms; load 15 to 18) | 2153 | 854 (every model, side by side) |
| editor's Play tab, debug: game made (ms; load 15 to 18) | 576 and 1603 (item models read again: 94 and 467) | 307 and 218 (shared; the sounds are the longest step) |
| village, 20 s standing after loading (release; load 20 to 33): atlas | 8 of 8 pages, 5 and 6 cleared, 969 and 1040 renders | 4 of 8 pages, none cleared, 798 and 657 renders |
| the same, new poses a second at the end / `pose_render` ms a frame | 30 to 56 / 0.15 | 2 to 11 / 0.005 |
| stress map, 24 s (release): renders, pages cleared, poses held | 4785, 45, 696 | 2918, 3, 2077 |

Frames, the map change (the wilds read and entered, 0.15 to 0.23 s in one frame) and the walk are
unchanged, and so are the pictures but for single pixels: a pose drawn scaled (half size in the
world) samples its page exactly on the edge between two of its pixels, and which one wins depends on
where the pose lies in its page, which cutting it moves (3 pixels of a rat's tail on a 1280 x 720
screenshot; the kept pictures: `screen_item` 0.019 % of its pixels, none by more than 24, the rest
as on the commit before). Seeded autoplay runs (a village walk, a map change there and back) give
the same `status` lines and, after a fixed wait, the same screenshot (the map change's but for that
rat's 3 pixels); a fight's differ between two runs of 0.36.1 already. The poses still don't settle by `poses_settled`'s rule (at most three new ones in a
second) within 20 s on either map: walkers keep turning to new directions.

**Before 0.36.2's loading:** taken 2026-12-01 with `scripts/perf/measure.sh` (three runs each, medians; loading also the best
of the three in brackets: other work on a shared machine only ever adds time) on a desktop with
a 20-core Intel Core i7-14700T, an NVIDIA RTX 4060, the CPU's integrated Intel UHD 770 (Mesa,
presenting to a headless Weston in a container) and lavapipe (Mesa 26.3, in a container), Linux,
Vulkan, without vsync. The machine was shared with other builds: load averages of 2 to 13 on its
28 threads during these runs (up to 110 in earlier passes, which are not used); loading varied up
to two-fold between runs, frames within about 30 %. *Example* = `example_project` (start map the
village, 80 x 60, 130 entities); *stress* = the project `scripts/perf/stress.py` makes (seed 1:
the 200 x 200 start map with 3,508 entities: 1,000 characters (500 on schedules, 400 patrolling,
100 wandering), 2,000 props (289 lights, 311 to gather, 100 soil plots), 500 items, two spawners;
the whole starter library: 532 models, 704 items). Not measured: the test Mac (not available).

| | example debug NVIDIA | example release NVIDIA | example release Intel iGPU | example debug lavapipe | example release lavapipe | stress debug NVIDIA | stress release NVIDIA | stress release Intel iGPU |
|---|---|---|---|---|---|---|---|---|
| game made (ms) | 2597 (2500) | 3246 (1800) | 1934 (1838) | 2132 (2116) | 2933 (1784) | 2853 (2786) | 2143 (1895) | 1887 (1878) |
| of it: 3D models | 1809 (1760) | 2015 (1125) | 1260 (1213) | 1499 (1483) | 1957 (1162) | 2015 (1941) | 1410 (1228) | 1244 (1238) |
| of it: sounds | 484 (456) | 731 (450) | 410 (392) | 385 (382) | 582 (407) | 470 (456) | 422 (384) | 356 (356) |
| of it: sheets | 129 (119) | 268 (95) | 128 (121) | 108 (106) | 223 (101) | 192 (187) | 177 (163) | 167 (166) |
| of it: item models | 85 (82) | 117 (56) | 56 (54) | 73 (72) | 83 (55) | 100 (100) | 65 (57) | 59 (58) |
| of it: map read + entered | 2 + 41 | 2 + 66 | 1 + 30 | 1 + 33 | 1 + 43 | 14 + 26 | 11 + 22 | 10 + 19 |
| first frame, since the start (ms) | 2915 (2768) | 3914 (2132) | 2058 (1927) | 2256 (2234) | 3169 (1885) | 3179 (3084) | 2434 (2178) | 2006 (1998) |
| first second: worst frame (ms) | 24 | 65 | 91 | 666 | 1083 | 29 | 22 | 90 |
| standing: frame avg / worst (ms) | 1.5 / 10.9 | 2.4 / 15.9 | 1.2 / 5.9 | 11.3 / 41.6 | 13.4 / 45.8 | 12.1 / 19.8 | 8.9 / 21.2 | 7.9 / 14.3 |
| standing: update / draw (ms) | 0.1 / 0.8 | 0.1 / 1.2 | 0.0 / 0.5 | 0.1 / 1.0 | 0.1 / 1.0 | 9.7 / 1.6 | 6.5 / 1.2 | 6.2 / 1.1 |
| walking: frame avg / worst (ms) | 2.6 / 15.2 | 1.0 / 15.8 | 1.2 / 5.4 | - | - | 12.0 / 23.2 | 12.6 / 27.6 | 8.0 / 14.2 |
| a fight: fighters, the first round (ms) | 4, 1867 | 4, 1851 | - | - | - | 30, 2401 | 30, 2570 | - |
| map change there: worst frame (ms) | 514 | 560 | - | - | - | 15 | 23 | - |
| map change back: worst frame (ms) | 7 | 22 | - | - | - | 50 | 37 | - |

The table is from before 0.36.2's *Scaling*. After it (`feature/scaling`, taken 2026-12-01 the
same way, release builds, three runs, medians, the best in brackets; load averages 1 to 2 on the
NVIDIA runs, 3 to 12 on the integrated GPU's), the stress project's start map, before and after
side by side in the same session:

| stress, release | NVIDIA before | NVIDIA after | Intel iGPU before | Intel iGPU after |
|---|---|---|---|---|
| standing: frame avg / worst (ms) | 8.8 (8.2) / 17.7 | 2.4 (2.4) / 10.7 | 9.9 (9.1) / 17.9 | 3.6 (2.5) / 11.5 |
| standing: update (ms) | 7.0 (6.4) | 1.2 (1.2) | 7.6 (7.1) | 1.8 (1.3) |
| walking: frame avg / worst (ms) | 8.8 (8.1) / 15.8 | 2.4 (2.4) / 10.1 | 10.0 (9.1) / 17.1 | 3.3 (3.3) / 12.1 |
| walking: update (ms) | 7.0 (6.3) | 1.2 (1.2) | 7.9 (7.0) | 1.6 (1.6) |
| `patrol` / `clock` / `occupancy` standing (ms a frame) | 4.09 / 1.99 / 0.18 | 0.43 / 0.13 / 0.27 | - | - |
| a fight of 30: the first round (ms) | 2367 | 2250 | - | - |

The example's map change goes from the forest to the wilds (1,024 x 1,024: read 62 to 104 ms,
entered 169 to 195 ms) and back; the stress project's from its start map to a 40 x 40 one and back.
Each autosave after it costs 25 to 30 ms in one frame (the screen read back 19 to 22 ms, the
thumbnail 6 ms, the save's RON and its writing under 4 ms). Lavapipe draws the stress project at
57 to 60 ms a frame (debug; update 13, drawing 6: the rest is rasterising), and its first frames
take 0.5 to 1.1 s. Memory (resident, Linux): 830 to 850 MB after loading the example, 1.0 GB the
stress project (0.36.2: see *Memory* below); the pose atlas is full (8 of 8 pages of 1024 x 1024 at the default
`model_atlas_mb`) on both within 20 s. The editor (example, release and debug alike): its window
in 0.22 s, the project opened in 1.7 to 2.0 s (models 1.4 to 1.65 s; 620 to 660 MB), a map tab drawn
in 29 to 45 ms (710 to 750 MB), the Play tab's game made in 0.23 to 0.33 s (models shared: 1 ms;
item models read again: 53 to 79 ms; sounds decoded side by side: 0.1 s; 1.1 GB), its first frame
in 35 to 57 ms.

After 0.36.2's *Work beside the frame* (`feature/background-work`, taken 2026-12-01, release, NVIDIA,
the old and the new runner one after the other, three times each, load averages 1 to 4; the
example; the stress project for the editor):

| | before (best / median) | after (best / median) |
|---|---|---|
| forest -> Wilds: the worst frame of the change (ms) | 139 / 149 | 17.4 / 17.4 |
| that frame's parts (ms) | read 25 to 30, grids 50, entering 15, the minimap's picture 40 to 55 | the map taken 0 (read while fading out), entering 7; the minimap's picture 3 a frame over 11 frames |
| a quick save's frame, the program's first / a later one (ms) | 14.3 / 15.3, 5.4 | 3.0 / 3.0, 2.6 |
| a photo's frame, the first / a later one (ms) | 63.7 / 66.0, 54.4 / 55.2 | 2.2, 2.2 |
| editor: an agent's `place_entity`, empty 200 x 200 map / start map with 3,500 things (ms a call, median of 500) | 18.4 / 26.5 (of it the project check 11.6) | 8.2 / 16.5 (1.5) |
| editor: *Check the project*, the first / a second time (ms) | 42 / 42 | 43 / 32 |
| editor: *Clean up unused files* opened (ms in one frame) | 41 to 54 | 2 (the look runs beside the window) |

Beside the frame (the writer thread): a save's file 0.1 to 0.3 ms, its thumbnail made and encoded
2.7 to 4.2 ms, a photo (1280 x 720) encoded and written 55 to 62 ms. A* stays on the main thread: the stress
project's 1,000 walkers spend at most 0.036 ms a frame in it (the second their schedules start),
0.002 ms otherwise. Still in one frame on the stress project, and not threaded: *Check the
project*'s other checks (30 ms), the first *Go to anything* search building its index (25 to
27 ms), *Find usages* (12 to 13 ms), the Library tab's first frame (55 to 70 ms: its pictures).

**Memory** (0.36.2's *Weak spots*, taken 2026-12-01; debug build, NVIDIA, this machine shared with
other builds: `[perf] mem` says `swap_mb` beside `rss_mb`, since a machine short of memory swaps
the game's cold pages and its resident size falls while it holds them all the same). The example
toured through its 19 maps by the console's `teleport` (3 s each, the forest first) and back; the
stress project a minute on its start map (every model loaded beside the frame meanwhile), then the
outskirts, the arena, the start map, the outskirts. `held` is the estimate of `Assets::held`:

| | before | after |
|---|---|---|
| example: resident when the game is made (MB) | 824 | 806 |
| example: resident once every model is loaded beside the frame (MB) | 1045 to 1059, to the end | peak 1025, then 675 to 736 after the first map change |
| example: models and item models held (MB) | 301 (409 + 224 loaded; 267 with the texture held once) | 30 to 97 (48 to 169 + 17 to 42) |
| example: entering a map whose models are loaded / were let go (ms) | 0.7 to 1.2 / - | 0.3 to 1 / 5 to 170 (its needs read at the black point) |
| example, `RUSTPG_MODELS_MB=0` (every change lets go): resident, peak (MB) | - | 736, 783; two maps' models 22 to 67 MB, each let go in 1 to 8 ms |
| stress project: resident when made / once everything is loaded (MB) | 934 / 1264 to 1283 | 906 / peak 1227, then 907 to 937 |
| stress project: models held (MB) | 332 (559 + 667; 296 with the texture held once) | 98 (153 + 345: what the start map shows) |

Why: every model and item model stayed loaded for the game's life, and *Loading* reads all of them
beside the frame, so a game's memory was bounded only by its definitions: the example's 409 models
and 224 item models held about 300 MB besides the pictures, the whole library's 330 MB. Two cures,
the smallest that do it: a model's texture was held twice (the mesh's and the core's copy: 11 % of
the models' memory), and `Models::let_go` (`runtime/needs.rs` `let_go_of_left_maps`, after a map
is entered) lets go of every model and item model neither the map entered nor the one before shows,
once the loaded ones hold more than `LET_GO_ABOVE_MB` (192 MB; `RUSTPG_MODELS_MB` for a run), and
stops the loading beside the frame: from then on a map's models are read side by side when it is
entered (`Models::need`), anything else when asked for. The map before keeps its models (a step
back through a door costs nothing), and below the budget nothing goes, so a game of a few maps
never reads a model twice. The budget counts the CPU side (`Models::held_bytes`): since the game lets
go of the pictures of models without colour features once their textures are made (0.42, *Loading and
threads*), the village's models hold 370 MB at `game_made` instead of 484, still above it, so the
example lets go on every map change as before; it was left at 192 MB. glibc keeps what the loading threads freed in their arenas; `malloc_trim`
after a let-go (`sys::give_back_memory`) is what makes the resident size fall (without it the tour
ended at 1,026 MB with 128 MB held). It was not enough for hours of play:
glibc's limit for a block of its own rises with each large block let go, and each loading thread gets an arena of its own, so the
models' pictures came to lie in 30 arenas between smaller things that outlive them, and the memory grew with every map change;
since 0.45 `sys::keep_memory_together` (called by `desktop::startup`: the game and the editor) holds the limit at 256 KB and
the arenas at four. Live poses are bones, kept; pictures of poses stay until
they take `PICTURES_MB`. Not let go: the sheets' pictures (131 MB on the example,
260 on the stress project, as image and texture: the UI, icons and effects draw from any of them,
and which a map needs isn't known from its entities) and the ground materials (2 to 3 MB). Not
measured: a release build's map entry after a let-go (the debug numbers above).

**Where the time goes** (what *Loading*, *Work beside the frame* and *Scaling* start from):

- **A frame of the stress project** (release, NVIDIA, standing: 8.9 ms = update 6.5 + drawing 1.2
  + handing over; `RUSTPG_PERF`'s `systems` line, ms a frame; gdb samples of the debug build):
  1. `patrol` 3.5 ms (debug 6.2) for 400 patrolling characters: nearly all of it in `try_move` ->
     `rect_blocked_by`, whose narrow phase scans every entity (`entities.iter().any`) whenever the
     occupancy grid says something solid is near, so every moving character pays for all 3,508
     entities (30 of 48 samples in a frame). *Scaling*: the grid's cells know only *that*
     something stands there, not *who*. **Since 0.36.2** the occupancy also lists who stands near
     each block of 4 x 4 tiles (every entity, solid or not, a tile larger on every side, at the
     rebuild and when `occupy` is told); the narrow phase asks those, the entities added to the
     list since, and every entity only when the list was cut since the rebuild: 0.43 ms.
  2. `clock` 1.9 ms (debug 2.1): `check_clock` asks every entity every frame whether it waits for
     the hour (`listens`), and each asking finds its placed instance in `map.entities` by a linear
     search of the uid: 3,508 squared comparisons a frame for a map without a single Hour trigger
     (11 of 48 samples). *Scaling*: only when the hour changed, and an index by uid (`listens` is
     used elsewhere too). **Since 0.36.2** an index by uid (`Loaded::placed`, made again when the
     map's placed entities change): 0.13 ms, still once per entity a frame (asking only when the
     hour changed would need every Hour trigger's hour, companions' and visitors' included: not
     worth it at this size).
  3. New poses: `pose_render` 0.4 ms standing, several ms walking (24 a frame at most); the atlas
     is full and evicts, so poses are drawn again and again: 5,000 renders in 20 s on the stress
     map (48 pages cleared), 874 to 926 in the village, 50 to 90 a second while people walk, and
     the renders never stop climbing (`poses_settled ms=never` within 20 s on both maps). *Loading*
     (*First poses*): the atlas's size and the pose keys (each animation frame, facing and turn of
     the walk is a pose). 0.36.2: the keys repeat (whole frame numbers of the clip); the atlas was
     too small for one loop of the looping clips (the kit's idle is 80 frames, sitting up to 128,
     per look and facing) with every pose in a frame of the figure's whole reach; poses now keep
     only what they draw (the table above).
  4. The rest is small: drawing standing things without new poses 0.2 ms, overlays 0.24, the
     occupancy rebuild 0.18, 289 lights 0.14, shadows 0.05, cover 0.04, the depth sort 0.03 ms
     (culling before the sort works); `wander` 0.15, `chase` 0.16, `schedule` 0.09, A* under
     0.03 ms (searches are budgeted). A fight of 30: 2.4 to 2.6 s for the AI's 29 turns without
     pauses, frames under 7 ms. The budget of 16.6 ms on integrated graphics holds for the stress
     project (7.9 ms standing, the worst 14.3), but its update grows with every entity of the
     map, not with what is in view.
- **Loading the example** (release, best of three: 1.8 s to the game, 2.1 s to the first frame,
  0.24 to 0.3 s of it the window):
  1. 3D models 1.1 to 1.2 s (62 %): in the debug build's samples 36 of 60 were in
     `model::read_image`, 34 of them in `quantize`, each model's texture reduced to 32 colours by
     median cut on every start; the slowest are `windmill_3d` and `watchtower_3d` (30 to 50 ms).
     *Loading*: in parallel and only what is needed, or kept reduced. 0.36.2: the textures reduced
     are the 80 props' Meshy JPEGs (512 or 1024 pixels, 20,000 to 180,000 colours each; the kit's
     figures have none, their colours are materials), which aren't stored reduced, so nothing is
     reduced twice; loaded on demand and side by side the first map's take 0.09 to 0.12 s, so the
     cache on disk the item allowed wasn't made.
  2. Sounds 0.39 to 0.45 s for 53, decoded one after the other also with `RUSTPG_MUTE=1` (the
     editor's Play decodes them side by side: 0.1 s). 0.36.2: side by side in the game too, beside
     the models.
  3. Sheets 0.1 s (306 pictures), item models 0.05 s, buildings 0.02 s, the map 0.03 to 0.07 s.
     In the editor's Play the item models are read again while the models are shared (0.36.2:
     shared).
  4. A map change to a big map stalls a frame for 0.5 s (reading, entering, the first frame) and
     the autosave adds 25 to 30 ms to one frame: *Work beside the frame*. 0.36.2: the map is read
     while the screen fades out, the minimap's picture drawn over frames, the save written beside
     the frame: 17 ms and 3 ms (the table above).
- **Making the stress project through the agent server** (`stress.py`, debug editor): 93 s.
  `place_entity` took 11 ms a call on the empty 200 x 200 map and 52 ms with 3,500 entities on it,
  because every write saves, refreshes the references and runs the project check, which loads the
  start map: a script placing thousands one by one is quadratic. The script places each 40 x 40
  block on a small staging map and stamps it as a structure (its calls still went from 16 to 36 ms
  as the big map filled). 0.36.2: the check is asked again only when what it reads changed
  (`projectcheck.rs`): 8.2 and 16.5 ms a call in a release editor (18.4 and 26.5 before).

### Where branches meet

Several branches are often worked on at once (by agents too) and merged one after another, so
the places every change touches decide how often a merge stops. Replaying the merges up to
0.36.2 (`git merge-tree` on each merge's two parents) showed them: `Game::status` (one `format!`
string of 149 parts and its arguments: every new field changed the same line; 35 of the 92
commits on `runtime/mod.rs` since 0.27), the one-line `Shell { … }` and `Viewer { … }` literals
and the field lists before them (49 and 37 of the 121 commits on `shell.rs` since 0.35), the arms
of `run_script`'s `match` (69 of the 91 commits on the editor's `main.rs`) and its `mod` lines,
appended where the last one was. They now have a shape in which an addition is a line of its own,
in a place that depends on what is added, not at the end of a list:

- `Game::status` is `runtime/status.rs`: a field a line, a new one beside the fields it belongs
  with; the manual's description of the line (`17-testing.md`) is a field a line too (a
  paragraph's lines are joined by a space, so it reads the same).
- The editor's pages and workshops are `Pages` (one field each, alphabetical, `Default`), borrowed
  whole by `Viewer`; `Shell { … }` and `Viewer { … }` are written a field a line.
- The script's words are `words.rs`'s table (alphabetical; a new page's adapter lives in the
  page's own file, the window's own words in `windowwords.rs`; until 0.45 those were a `match`).
- The editor's `mod` lines are in alphabetical order.

What still meets: two additions beside the same neighbour (two status fields after `clock=`, two
pages whose names sort together), `Shell`'s and `Game`'s own field lists, the `Tab` enum's
matches (`title`, `name`, `tab_named`, `help_topic`: new tabs are rare), the game's autoplay
commands (`crates/game/src/words.rs`, an alphabetical table since 0.45: 2 of the 11 commits since 0.35 added one, no conflict seen),
and the documents everyone writes into: `CHANGELOG.md` (the most frequent conflict: two entries
added at the end of the same section) and `ROADMAP.md` (*Done* notes and status marks). For those
the cure would cost more than the conflicts do: `merge=union` in `.gitattributes` keeps both sides'
lines, right for two added entries but silently wrong for two edits of the same entry (it keeps
both versions; one of the replayed CHANGELOG conflicts was such an edit), and changelog fragments
collected at the release are a step every release would need. Resolve them by keeping both sides.

`runtime/mod.rs` was split by job for 0.45.0 (A8 below: `execute.rs`, `entermap.rs`, `drawing.rs`…): it
keeps the struct, `new` and the frame's order. `Game`'s own fields (182) were left as they are; a later split
would move `execute`'s long arms into their systems' files, and the fields would become the systems' own state structs (a fight's, the UI's, the clock's), each owned
by its module, so that a new system adds one field of its own type instead of several.

### Review for 0.45.0

Written on 2026-12-23 for ROADMAP.md's *The architecture, revised*, by reading the code of `develop` at `ff87452a` and
counting it. Nothing was built, run or timed for it: a cost named here was measured by someone earlier (then the place
is given), seen in the CHANGELOG, or follows from the code. Line counts are of whole files; "without tests" leaves out what
stands from the last `#[cfg(test)]` on.

Not read, or only by its outline (function names and sizes): most pages and workshops of `crates/studio`, `srd/`, the inside
of `gfx` and of the drawing code, the agent tools beyond the write path, the Python of the figure kit, the CI
workflows, and most of the manual. Build times were not measured.

**The code today:**

| Crate | Lines in `src` | Its parts |
|---|---|---|
| `engine` | 153,030 | `runtime/` 71,908, `render/` 22,992, `srd/` 5,868, the rest (definitions, formats, scripts, packs, exports…) |
| `studio` | 48,603 | |
| `editor-core` | 47,327 | |
| `gfx` | 7,192 | |
| `game` | 1,039 | |
| `xtask`, `packaging` | 793, 537 | |

The direction of the crates holds: `gfx` knows nothing of the game, `editor-core` has no UI, the game binary is thin. Reading
bad data is in good shape too: outside tests the engine has 70 `unwrap()`, 20 `expect(` and no `panic!` in about 113,000 lines
of code. What is wrong is mostly inside the engine crate: two kinds of party character, files and structs
that everything meets in, and tools of the editor living in the game's library.

#### Findings

Sorted by value for the price. Size: **S** under a day, **M** days, **L** a week or more. *Mark* is the maintainer's:
`now`, `backlog` or `leave`.

| Id | Finding | Size | Risk | Mark |
|---|---|---|---|---|
| A1 | A member's concentration is lost on loading, and its number changes between maps | S | low | now |
| A2 | The editor writes many project files in place, not whole or not at all | S | low | now |
| A3 | Saving definitions writes all 27 lists, and says nothing to its caller when it fails | S | low | now |
| A4 | The hero and a party member are two kinds of thing | L | high | now |
| A5 | The map file's frozen part lacks a field and is patched around | S | medium | now |
| A6 | Readers for formats that are refused anyway | S | low | now |
| A7 | A mistyped or unknown field is ignored silently | S to M | low | now |
| A8 | `runtime/mod.rs` holds nine jobs | M | low | now |
| A9 | The editor's tools live in the engine crate | M | low | now |
| A10 | CI runs no test of the party | S | low | now |
| A11 | Nineteen modal screens are a chain of early returns | M | medium | now |
| A12 | The play tests each load the whole example | M | medium | now |
| A13 | `studio/src/shell.rs` is the window and many of its pages | M | low | now |
| A14 | About 1,900 lines of shader code are Rust strings | S to M | low | now |
| A15 | `render/model.rs` is a cache, a loader and a poser | M | medium | now |
| A16 | The other large files | M | low | now |
| A17 | `Game` has 182 fields, `WorldState` 125, `RtEntity` 74 | M | medium | now |
| A18 | The look, language and keys are globals of a thread | M to L | medium | now |
| A19 | Small leaks between the layers | S | low | now |
| A20 | Messages are printed, not kept | M | low | now |
| A21 | Three functions that are lists written as code | S to M | low | now |
| A22 | The figure kit has no dry run | M | low | now |
| A23 | Old names inside the formats | S | low | now |
| A24 | The example and the starter library are the same files twice | M | medium | now |
| A25 | This document is history and description in one | M | none | |
| A26 | The engine is one crate | L | medium | measured: stays |

**A1. A member's concentration is lost on loading, and its number changes between maps.**
*What:* the hero's concentration is saved (`WorldState::concentration`), a member's is not: `Skills::npc_concentration`
(`runtime/skills.rs`) is a map by runtime uid that `init_skills` clears whenever a world is prepared. A member's runtime uid is
`COMPANION_UID_BASE` plus its place in `world.companions` (`build_companions`, `make_companion` in `runtime/companions.rs`),
so it is another one after somebody before it in the list left or died and the map changed; `npc_concentration` and the sources of
spell effects (`bless@UID`, `spell_source` in `turns/casting.rs`) and `Skills::light_on` keep the old one.
*Costs today:* after loading, a member's Bless goes on with nobody concentrating on it (the effects are saved), and
the member can hold a second spell. After a leave and a map change its spell no longer ends when it is hurt or falls, and the next
who joins gets the old number and with it the concentration. Read, not reproduced.
*Change:* a number of its own in `Companion`, given on joining and never used again; the concentration saved there beside
`spent` and `slots_spent`. *Risk:* saves gain fields (defaulted). A play test beside `party_state`: cast, save, load, dismiss
another member, change the map. It is also the first step of A4.
*Resolved (2026-12-23):* reproduced, both parts, and fixed: `Companion::number` (from `WorldState::next_member`) makes a member's runtime
uid on every map, `Companion::concentration` is saved, summoned creatures have uids of their own; play tests `party_concentration`.

**A2. The editor writes many project files in place.**
*What:* `sys::write` (engine) writes beside the file and renames, so a file is whole or untouched. `editor-core` has 38 plain
`fs::write` calls outside tests, among them the project's own files: `compact_model_files` (`models.rs`, every model of
the project), a rename's undo (`swap_written` in `rename.rs`), the pixel editor (`pixels.rs`), the frame and asset tools
(`mcp/exec_defs.rs`). `engine/src/library.rs` has seven more. The compaction also skips a file it cannot read
without a word (`let Ok(bytes) = … else { continue }`).
*Costs today:* a crash or a full disk during a compaction leaves a cut model, and the next saved project file holds it.
*Change:* one function `Workspace::write_file(rel, bytes)` that writes whole, calls `render::shared::forget` (22 calls in
`editor-core` do that by hand) and tells the file watcher; plain writes only for scratch files. *Risk:* small; the
crate's tests cover the callers. A test could refuse new `fs::write` calls outside a list.
*Resolved (2026-12-23):* `files::write_file` (over `sys::write_synced`: a hidden file beside it, on the disk before the rename) writes every project
file of `editor-core` and `studio`, `sys::write` those of `content/src/library.rs` and `plugins.rs` (the engine's until A9); the test `project_files_are_written_whole` refuses new plain writes.

**A3. Saving definitions writes all 27 lists, and says nothing to its caller when it fails.**
*What:* `Project::save_defs` (`engine/src/project.rs`) is one hand-written `write_ron` per entry of `DEFS`, by index, with no look at
what changed. `Workspace::save_defs` (called at 40 places in `editor-core`) then clones the whole database and returns nothing; a
failure is a status line. `save_all` is the same, and `mcp_after_write` finds out by asking whether `defs_dirty` is still set.
*Costs today:* one changed item serialises and renames every list; the watcher sees them all as new. (The example's `place_entity` was
measured at 8.2 ms a call, 16.5 on the stress map: *Measured baselines*. The part of `save_defs` in a definition's
write was not measured; `RUSTPG_PERF=1` prints `after_write_save`.)
*Change:* `write_ron` compares the text with the file and leaves an equal one alone; `save_defs` is a loop over a table of (name,
reader, writer) that `load` uses too, and both `save_*` return a `Result`. *Risk:* a new list needs one line instead of three;
`every_command` and the project tests catch a forgotten one.
*Resolved (2026-12-23):* `write_ron` leaves a file that holds its text already alone; `Project::save_defs` is one list of the definitions' names (`load`
keeps its own), writes what it can and names what failed; `Workspace::save_defs`, `save_map` and `save_all` return a `Result` their callers pass on.

**A4. The hero and a party member are two kinds of thing.**
*What:* `turns::Who` is `Player` or `Npc(uid)`. `Who::Player` stands on 377 lines in 53 engine files, and 183 functions branch on it
(28 in `turns/mod.rs`, 18 in `spells.rs`, 15 in `turns/actions.rs`, 14 in `turns/features.rs`). Behind it are four stores:
- the hero's: about 45 of `WorldState`'s 125 fields, and `Game::player`, a bare `Body`;
- a member's saved part: `state::Companion` (31 fields, about 22 of them twins of the hero's: `class`, `xp`, `prepared`,
  `slots_spent`, `hit_dice_spent`, `survival`, `diseases`…);
- a member's things: `WorldState::npc_items` and `npc_spells`, by the map and uid it was placed with;
- a member's running part: `RtEntity` and its `Link`. `sync_companion_hp` copies hit points, conditions and coating back into
  `Companion`, `build_companions` out of it.

Beside `Who` there are `Mover`, `Walking`, `Subject`, `Foe` and `Walker` for nearly the same question, and `Speaker`
(`events/speaker.rs`), a snapshot made for each condition. The files that exist only for members come to 5,413 lines. Some of that is the party
itself (formation, the builder, death); some is the hero's code again: `next_ammo` and `member_next_ammo` in `equipment.rs`
differ only in whose bag they read, as do `spend_ammo` and `member_spend_ammo`; `inventory_ui.rs` (1,127 lines) and `companion_ui.rs`
(1,004) are two windows for a bag and its gear.
*Costs today:* each rule is written twice or forgotten once. From the CHANGELOG of 0.44.0 and *Unreleased*: a member's cast menu
showed the hero's spells; members could not unpack starter packs or wear backpacks; conditions, temporary hit points and poison ended on
every map change; contagions struck only the hero; packs in a member's window could not be opened with the mouse. A1 is one more.
*Change,* in steps that each merge alone with the tests green:
1. Stable member numbers and saved concentration (A1).
2. A struct `CharacterState` for the twin fields. `Companion` embeds it; `WorldState` groups the hero's fields into one. No
   behaviour changes; the save's layout does (`SAVE_VERSION` 4, a **Breaking:** line, `tests/fixtures/saves` with the maintainer's word).
3. `Game::sheet(who)` and `sheet_mut(who)` return it. The `who_*` functions and the pairs of `spells.rs`, `turns/features.rs`,
   `diseases.rs` and `magic_items.rs` lose their branches, one file a commit.
4. One bag and one set of gear: `Inventory` and `Equipment` inside `CharacterState`. `npc_items` stays for characters who are not in
   the party. The `member_*` twins of `equipment.rs`, `npc_items.rs` and `member_use.rs` go.
5. One window: `companion_ui.rs` becomes the inventory window opened for somebody.
6. The hero gets an entity: `Game::player` becomes an `RtEntity` in the list with a reserved uid, and `Who`, `Mover`, `Subject`
   and `Foe` become that uid. `WorldState` keeps `leader`. The biggest step: `self.player` is used at 238 places.
7. `Speaker` becomes a reference to `CharacterState`, and the copying of `sync_companion_hp` and `build_companions` goes.

*Size:* 1 is S; 2, 3, 4 and 5 are M each; 6 is L. *Risk:* high in 4 and 6 (saves, script API meaning, drawing order, the AI's
targets). What catches it: the 18 `party*` play tests (5,098 lines), `save_round_trip`, `house.png`; before 3, a play test that does
the same things with the hero and with a member and compares their `status`. Steps 1 to 5 are worth having without 6.

*Steps 1 to 5 done (2026-12-24);* 6 and 7 below. The play test is `twins` (`tests/play/twins.rs`). Step 2: `character.rs`, 22 fields;
other than planned the save kept its layout and `SAVE_VERSION` 3 (*Save games* above). Step 3: `Game::sheet` / `sheet_mut`
(`runtime/companions.rs`) in the four files. Rules only the hero had, mended on the way: *Arcane Recovery* for a
member, a cursed item that curses and holds a member, an item only a race attunes to.
Step 4: `inventory` and `equipment` in `CharacterState`; `runtime/things.rs` asks and changes what somebody wears and carries by
who. A member's entity holds none of it (`RtEntity::things` is for everyone else, saved in `npc_items`); who leaves the party takes
its things back there (`NpcItems::unpacked`). The hero's rules a member lacked: ammunition put on by using it, a full backpack held
against a script, charges kept, object interactions in a fight. Step 5: `runtime/inventory_ui.rs` (what the window does) and
`inventory_draw.rs` (how it lies and looks) are opened for a `Who`, with another's bag or a container beside it; `companion_ui.rs` is gone.
Left as real differences then (what is left today: *Resolved* below):
- ability scores, proficiency, level, multiattack and race: the hero's own fields, a member's stat block and definition (`who_abilities`,
  `who_prof`, `caster_abilities`, `who_class_level`, `multiattack_of`, `breath_action`, `may_attune`'s race);
- known spells: a set on `WorldState`, a list on `Companion` (`known_of`, `add_known`, `known_spells`); hit points and what 0 of them means (contagions);
- using an item: `use_item` for the hero, `member_use_outside` / `member_use_item` for a member (whose event it is, "self" in the script API, and how
  its toasts are said): the window has two ways there;
- rules a member still lacks, each needing a field or a decision: the number of prepared spells changed after a rest
  (`WorldState::prepare_swaps`: a member changes them at any time) and the thing a mishap gives (`item_mishap`).

*Step 6 done, 7 in part (2026-12-24).* Step 6: the hero's entity is `Entities::hero` (`runtime/who.rs`), and `Who` is a runtime uid, the
hero's the reserved `HERO_UID`, which no map, save or script sees (scripts say `"player"`; the save kept its layout and `SAVE_VERSION` 3).
Asked by who (`body`, `who_pos`, `entities.who`), the hero is found as anybody; the list's loops and indices are the others', as nearly all of
them ask about the others and the hero stays when the map changes (`take_hero`): other than planned, no place *in* the list. `Subject`, `Foe`,
`Walker` and the `Who` of `emotions.rs` and `barks.rs` are gone; `Mover` is a `Who` with whether it is walked, `Walking` the party or one alone.
One `walk_to_tile`, one `follow`, one formation order serve everyone. `player` as a bare name of a branch stood on 367 lines of 62 files
before and `HERO` on 328 of 61 now; 177 functions branched on it, 121 do (counted by one script, so other than above).
Step 7: a member's conditions and weapon's poison stand in its `CharacterState` alone (`effects_of`, `who_conditions`), copied nowhere;
who joins brings its conditions there, who leaves and stays takes them back on its entity. *Left of 7 then:* the hit points, which run on the member's entity (as everyone's
in a fight) and are written into `Companion::hp` by `sync_companion_hp` and read by `build_companions`; and `Speaker`, still a snapshot: a script
borrows the world while conditions are asked. Real differences that stay after 6, each with its reason beside it in the code: hit points and
name (`who_hp`, `who_name`), a chasm's rim (the hero's is saved with the world), the pose and gear by what the player does (the keys, a tool,
a seat), the hero's place in the drawing order (`Drawn::Player`), the hero's shape, death saves and the end of the game.

*The save's layout resolved (2026-12-24):* `SAVE_VERSION` 4: `CharacterState` is one value in the file, the hero's `hero: (…)` and a member's
`sheet: (…)`; `write_flat` and `read_flat` are gone, and with them the reading of a member's things from `npc_items` and of members without a
number. Left of the finding then: the hit points' copying and `Speaker` (*Left of 7* above).

*Resolved (2026-12-24):* the rest of step 7 and what the steps before had left.
- Hit points stand in one place each (`runtime/hitpoints.rs`): the hero's and a member's on the sheet, everyone else's on the entity
  (`RtEntity::own_hp`). Nothing copies them; `sync_companion_hp` is gone, `Companion::hp` too. That was a defect as well: entering a map or
  loading gave a hurt member back what its classes give above its stat block.
- `Speaker` names the member (its place in `companions`) and is read on its sheet; it keeps only what is worked out with the definitions.
  A reference it can't be: a script owns the world while it runs and Rhai's functions are `'static` (`events/speaker.rs`, its first lines).
- Using an item is one function by who (`use_item`, `runtime/item_use.rs`), in a fight and outside one; so are the survival rules and the
  meals on the road (`survival.rs`; `member_state.rs` is gone), a condition given (`give_condition`: immunities, saving throw, script
  hook), the class set (`set_class`), a level gained, long rests, hit dice, attuning (`Attuner`), masteries, inspiration, prepared spells'
  changes and mishaps. The twin test (`tests/play/twins.rs`) does them with both.
- Counted by one script (code without comments, strings and tests; the counts above were taken by others): `HERO` stood on 310 lines and
  stands on 264; 165 functions branched on the hero, 132 do.

What stays different is meant to, each with its reason beside it in the code:
- *who they are:* the hero's scores, race, proficiencies and level are his own fields, raised for good; a member's come from its definition
  and what its levels add (`who_block`, `who_abilities`, `who_prof`, `race_of`, `caster_abilities`), so his attacks, armor class and rolls are
  worked out from his training, a member's from its block (`attack_specs`, `offhand_specs`, `who_ac`, `who_check_once`,
  `mastery_allowed`: a block without proficiencies masters any weapon). His most hit points are worked out when asked for, a member's kept on
  its entity (`who_max_hp`, `max_hp_changed`, `end_symptoms`);
- *what the game is about:* the hero's death ends it (`dies`, `lost_in_chasm`, `player_defeated`), his hours unconscious pass at once where a
  member lies them out (`expose_to_poison`, `wind_down`), and his first day is still to be eaten for where a member joins fed
  (`update_survival`);
- *who plays them:* the hero reads a scroll when the player says so, a member by itself when it gets one (`bag_add`, `companion_reads`); the
  pose and gear by the keys, the camera, the drawing order; a member's shape and chasm rim are its entity's too (`pick_shape`, `chasm_rim`);
- *what they are called:* `"player"` for scripts, "You …" for players (`said_of`, `named`, `who_key`). Some script functions mean the hero by
  their documentation whoever speaks (`armor_class`, `slots`, `resource`, `set_ability`…): their meaning is the script API's, not a rule's.

**A5. The map file's frozen part lacks a field and is patched around.**
*What:* a map (`map/io.rs`, `FORMAT_VERSION` 4) is a postcard record, `Core3`, read by position, with everything else in `Meta` as
RON. Free turning of scenery (0.42) did not fit `FileDecor`, so angles are a list of (index, angle) in `Meta::decor_angles`.
`Meta` also has a twin, `MetaLenient`, for damaged files: a new field is written at seven places in that file.
*Costs today:* little. After 1.0.0 the record cannot change without a migration for good.
*Change:* once, late in 0.45 to 0.47: the angle into the record, a spare length-prefixed block per decor entry and per chunk, and
`MetaLenient` made from `Meta` by a macro or read through `RawValue` as the definitions are. `FORMAT_VERSION` 5, the shipped maps written again.
*Risk:* every map file changes; the fixtures and `house.png`, `map_house.png` catch a wrong reader. Decide *World units in tiles or
feet* (ROADMAP.md, *Backlog*) before it: it would change the same numbers.
*Resolved (2026-12-24):* map format 5 (`RPGMAP`): the angle is a field of a decoration's record, each decoration and each ground chunk has a
length-prefixed spare block, and `MetaLenient` and `Meta::decor_angles` are gone (an object that can't be read is cut out of the RON text by its
place, `parse_meta`, so a new field is written once). The 33 maps of the example were written again by a program that read each file with the
old reader and the new one and compared every field of `Map` (33 equal, 0 differ); it went in the next commit with the reader of format 4. The
starter library has no maps (its structures are RON). Distances are in pixels as before: *World units in tiles or feet* was not decided first.

**A6. Readers for formats that are refused anyway.**
*What:* everything before 0.41.0 is refused, yet these read it: `SpecRepr` and `ActiveRepr` (`srd/conditions.rs`, 0.27's effects),
`long_or_reach` and `combatant_or_hp` (`defs.rs`), the aliases `Easy`, `Medium`, `Hard` and `Deadly` (`srd/encounter.rs`). The shipped items
and characters no longer use the two of `defs.rs`.
*Costs today:* a reader's guess about old words hides a mistake in new ones, and the forms' schema needs hand-written parts for them.
*Change:* remove them with their tests; check first by loading the example, the starter library and the fixtures. *Risk:* a file somewhere
still uses one: `content.rs` tests catch it for what ships. `Condition`'s `#[serde(other)] Any` is better kept, but said (A7).
*Resolved (2026-12-24):* those are gone with their tests, and the others of the kind: the SRD's words in `Alignment`'s reader (stat blocks until 0.42;
a word that is none of the nine is an error now), a companion's number given later (`number_members`), and what read a member's things from their old
place (A4). Nothing that ships used one. A condition's unknown name still reads as `Any`, and is said: once a run by the game (`[events] condition
"Posioned" is none of the SRD's`), with the name that is meant by the project check and the agent tools (`unknownfields.rs`).

**A7. A mistyped or unknown field is ignored silently.**
*What:* no type denies unknown fields, by decision (*Unknown fields are still ignored*, §2). Entries that cannot be read are
reported; a field that nobody reads is not.
*Costs today:* a hand or an agent writing `heal_dice` for the right name gets a definition that loads and does nothing. A newer
project in an older editor loses fields on the next save without a word.
*Change:* the editor compares a file's field names with the schema (`editor-core/src/schema.rs` knows them all) and lists the unknown
ones under Problems; the agent tools' replies say them. The game goes on ignoring them. *Risk:* false alarms for flattened or hand-written
types; a test that the example gives none.
*Resolved (2026-12-24):* `editor-core/src/unknownfields.rs` walks a file's data beside the field schema and gives a warning a field, with the
nearest known name ("items.ron, potion: unknown field `max_stak` (did you mean `max_stack`?)"): `project.ron`, every list of `defs/`, and
the objects and settings in the maps' files (`map::io::load_with_meta`, read once with the map). RON is read by a small reader of its own,
since `ron::Value` drops the names of enum variants. `upsert_def`, `edit_world_map` and the tools that patch or set objects, zones, triggers, map settings and
project settings name what nobody reads in their reply. The example and the starter library have none (`the_example_and_the_starter_have_no_unknown_fields`),
nor has the game `mcp_build` makes. The engine's loading is as it was. (With A6: the older names are gone, a test finds a second name of a
field or a flattened one, and a condition that is none of the SRD's is said with the one that is meant.)

**A8. `runtime/mod.rs` holds nine jobs.**
*What:* 6,736 lines, almost no tests. The longest functions: `execute` 727 lines, `draw` 581, `new` 391, `update` 380,
`update_player` 202, `enter_map_now` 200.
*Costs today:* it is where branches meet (*Where branches meet* above) and the file every session reads first.
*Change:* move, not rewrite; `impl Game` blocks in files of their own under `runtime/`:

| New file | From `mod.rs` |
|---|---|
| `entity.rs` | `Body`, `RtEntity`, `Loaded`, `new_rt_entity`, `build_entities`, `build_placed`, `update_entities` |
| `entermap.rs` | `fade_out`, `take_map`, `enter_map`, `enter_map_now`, `transition`, `finish_transition` |
| `collide.rs` | `tile_solid`, `rebuild_occupancy`, `rect_blocked_by`, `free_spot`, `try_move` |
| `firing.rs` | `zones_at`, `collect`, `check_clock`, `raise`, `fire` |
| `interact.rs` | `update_player`, counters, reach, facing, `interact_entity`, using items |
| `saves.rs` | `save_game`, `write_save`, `update_autosave`, `adopt_world`, `load_game` |
| `drawing.rs` | the camera, `draw`, `draw_decor*`, `update_cover`, `draw_entity`, `draw_debug` |
| `execute.rs` | `impl ActionHost for Game` |

`mod.rs` keeps the struct, `new`, `frame`, `step`, `update`: about 1,500 lines. `execute` can then lose its long arms to their systems. *Risk:*
none for behaviour; a merge with any open branch is painful, so do it when none is open. The workspace map's lines move with it.
*Resolved (2026-12-24):* the eight files of the table and `timing.rs` (frame times, the loading report, memory: `RUSTPG_PERF`'s lines), every line moved as
it was: `mod.rs` went from 6,786 lines to 1,505 (the struct, `new`, `frame`, `step`, `update`, the language, `modal`), `drawing.rs` has 1,255,
`interact.rs` 834, `entity.rs` 822, `execute.rs` 815, `entermap.rs` 417, `collide.rs` 382, `firing.rs` 296, `saves.rs` 287, `timing.rs` 239; the paths outside are the
same. `new` and `update` stay as long as they were (the maintainer's decision). `execute` was split on 2026-12-25 by the editor's groups of actions
(`execute/talking.rs`, `state.rs`, `world.rs`, `scenes.rs`, `rules.rs`, `magic.rs`; `execute/mod.rs` keeps what comes before every action, the line that hands each on
and the rest of `ActionHost`), every arm as it was.

**A9. The editor's tools live in the engine crate.**
*What:* `engine/src` holds modules the runtime does not need: `library.rs` (1,572 lines), `refactor.rs` (1,602), `release.rs`
(836), `starter_update.rs` (788), `packs.rs` (706), `macsign.rs` (501), `unused.rs` (476), `structure.rs` (409), `starter_pack.rs` (72): 6,962
lines. The threads that hold them there are thin: the game takes `bundled_root`, `user_saves_dir` and `slug` from `release`; the
definitions take `RefKind` and `unique_id` from `refactor`; `plugins.rs` writes and reads its own pack through `packs`.
*Costs today:* a change to the asset library rebuilds the runtime, and its place says nothing about who may call it.
*Change:* a crate `crates/content` between `engine` and `editor-core` (whoever needs it without the editor: `xtask`'s starter pack). `RefKind`
stays in the engine, the three functions of `release` go to `paths.rs`, plugin packing goes with `packs`. *Risk:* imports only;
the compiler finds them.
*Resolved (2026-12-24):* the crate `crates/content` (`rustpg-content`, 5,056 lines): `library.rs`, `packs.rs`, `starter_pack.rs`, `starter_update.rs`,
`unused.rs`, `release.rs`, `macsign.rs`, as they were and with their tests, and `plugins.rs` with a plugin's packing (`pack`, `from_file`) and, since 2026-12-24, its installing and removing (`install`, `install_from`, `remove`, which only the editor calls). `editor-core`,
`studio` and `xtask`'s `dist` depend on it, the engine does not (nor on `zip` any more), and `packaging` needs none of it. To the engine's `paths.rs` went `slug`,
`bundled_root`, `user_saves_dir` and `DATA_DIR`; the build's fingerprint (`ENGINE_BUILD_TAG`) stayed, so a change to the library no longer makes a game binary old.
Two of the nine stayed: `refactor.rs`, because the text above missed two threads: every definition names what it refers to with its walk (`Def::refs`, `refs_of_*`),
and the game asks the same walk for the texture detail (`textures_named`, `render/texturedetail.rs`); and `structure.rs`, though no runtime code calls it yet: it is methods of the
engine's `StructureDef`, which another crate can't add without a trait made for that, and *Dungeons generated from structures* (ROADMAP.md, *Backlog*) would call it in play (the maintainer's decision of 2026-12-24: it stays).
`engine/src` went from 151,696 lines of Rust to 146,677. Measured with `cargo build --timings -j 6 -p rustpg-game` after `touch crates/engine/src/lib.rs`, the engine's unit, three
builds each on a machine doing other work too: incremental 7.6, 6.9, 6.8 seconds before, 5.8, 5.0 after (its first had to build everything and is left out); without
incremental compilation (`CARGO_INCREMENTAL=0`) 153, 165, 164 before, 128, 116, 144 after. 3 % fewer lines do not explain all of that: part of it is the machine's load.
What is certain: a change to the library, packs or exports no longer compiles the engine or the game.

**A10. CI runs no test of the party.**
*What:* `crates/engine/tests/play` has 193 tests; `scripts/ci/play-tests.txt` names eight for CI: the only fight is
`roadside`'s, none is about a party member or a rest. The other 185 run only where somebody runs `cargo test` before merging.
*Costs today:* 0.44's own system can break on `develop` unseen when that step is skipped or cut short.
*Change:* add `party_state`, one test of `party_fights` and one full fight to the list; measure the minutes. *Risk:* CI time and memory (the
runner's 16 GB, AGENTS.md); smaller with A12.
*Resolved (2026-12-23):* three tests of the party joined the list (eleven of 195 now): `party_join::joining_and_leaving_…`, a member in a fight
(`party_fights::a_companion_goes_by_her_name_…`) and a party saved and loaded (`party_concentration::a_member_still_concentrates_…`); alone
they take 1.1 to 1.6 seconds each with a graphics card, their time on CI's software renderer is not measured yet.

**A11. Nineteen modal screens are a chain of early returns.**
*What:* `Game::update` asks photo mode, creator, party builder, picture, minigame, sleep, heal pick, orders, lock menu, chasm menu,
action bar, script window, input box, rest, level-up, scroll text, menu, travel and world map one after the other, each
returning when it is open. What is drawn over what is a second list in `draw`, and what counts as open a third (`modal()`).
*Costs today:* a new window is three edits whose orders must agree, and what still runs under each window (music, clock, messages) depends on its
place in the chain.
*Change:* an enum `Screen` with the order, and for each: is it open, update, draw, what goes on beneath. The three lists become
loops over it. *Risk:* the order is behaviour; a unit test that pins today's order before the change, and the play tests of the windows.
*Resolved (2026-12-24):* `runtime/screens.rs`, one entry a screen (§4: twenty that stop the world, the console among them, and seven
windows of play); not three lists but twelve were kept by hand, and read it now. `screens_tests.rs` was written first, on the code as it was, and passed
unchanged after. One thing it showed was mended: the timers counted on under the pause menu, against the manual. Left as they were:
timers count on under every other screen but a dialog; move routes and a fight's rounds' time go on
beneath them too; the formation window doesn't keep the HUD over a map change's black as the other windows do; plugins' exploring keys count
under the chasm's menu, as no other choice lets them.
*Mended (2026-12-24):* by four rules the maintainer agreed to. The world's time stands under all 27 (`Game::time_stands`; the
clock did not under the seven windows of play either, and an event that would wait for it for ever goes on). One order: the list
goes from the topmost down, asked so and drawn backwards, and `update_screens` ends at an open window of play. The chasm's menu
shuts out the exploring keys. The formation window keeps the HUD, and `update_crafting_ui` is told when it or a member's window
took the input. Two exceptions came after: a scene's own move routes go on under its dialogs, and the dialog
lies over a script's window and the title screen, where `update_title_dialog` alone goes on.

**A12. The play tests each load the whole example.**
*What:* the 193 tests stand in processes of their own, at most four at once (`tests/play/common.rs`), because the look, language
and keys are globals (A18). Most work on the example project (494 MB in git); the party alone has 18 files that each start a game.
*Costs today:* 77 of them took 75 minutes on CI's software renderer (AGENTS.md), so CI runs eight.
*Change:* a small project under `tests/fixtures/` (two maps, one figure kit body, a dozen definitions) made by a script, for every test about
rules; the example only for tests about the example. Then several checks per start. Print each test's seconds (`common.rs`
already does) and begin with the slowest ten. *Risk:* tests lose the accidents the big project gives them; keep the ones that found bugs there.
*Resolved (2026-12-24):* no second project: a test's game loads only what it asks for (`RUSTPG_LOAD=asked`, §4; set by `common::start`, the tests
about loading use `start_whole`). All of them on a graphics card, two at once: 1,107 processor seconds instead of 1,691 (219 seconds instead
of 251, on a machine doing other work too); a test in a small room about 500 MB instead of 700, on a software renderer 740 to 970 instead of 1,270 to 1,300. One in the
village gains next to nothing (2.3 GB there either way): there its price is its frames, not its loading. CI's list grew from eleven to 27 of 225; the
sixteen take 73 seconds on four cores of lavapipe here, on CI's machine they are not measured yet.
The same day: of the frames a test only waits through the card draws one in thirty (`gfx::set_unseen`, §4). With a graphics card that is little:
the formation tests 2.7 seconds instead of 2.95, all of them within what another build beside them changes (249 and 253 seconds against 318 and
249); what it saves on a software renderer, for which it was made, is not measured yet.

**A13. `studio/src/shell.rs` is the window and many of its pages.**
*What:* 7,118 lines, 6,095 without tests. `Viewer`'s part (from line 3,930) draws whole pages: `browser`, `overview`, `problems`,
`history`, `settings`, `kind` (278 lines), `home`, `visual_script`… while every other page has a file.
*Costs today:* one of the files every editor change touches (121 commits from 0.35 to 0.36.2, *Where branches meet*).
*Change:* `browser.rs`, `overview.rs`, `problemspage.rs`, `kindpage.rs` and `homepage.rs` as page structs like the others; `menus.rs`
(`menus`, `menu_body`, `crumbs`), `palette.rs`, `leaving.rs` and `layouts.rs` as further `impl Shell` files; the tests with
their pages. Left: the struct, `ui`, `run`, tabs and `Ask`, about 2,500 lines. *Risk:* low; the kept pictures `screen_*.png` and the UI
tests cover these very pages.
*Resolved (2026-12-24):* moves only, every line as it was: `shell.rs` went from 7,217 lines (6,144 without tests) to 3,425 (2,941).
As `impl Viewer` blocks: `browser.rs` (422 lines), `overview.rs` (262), `homepage.rs` (301, with `Home`), `problemspage.rs` (258), `historypage.rs` (28),
`kindpage.rs` (463), `settingspage.rs` (97) and `definitionpage.rs` (493: the definition's tab and those built on it, a cut-scene, a structure, a
visual script, a world map). Not page structs: the larger ones draw with seven to ten of the things `Viewer` borrows and they call each other, so a
struct would only take them all as arguments; none has state for `Pages`. As `impl Shell` blocks: `menus.rs` (445), `palette.rs` (145),
`leaving.rs` (406), `layouts.rs` (226) and `pagewords.rs` (447: what the script's words of the older pages do). Eight files took their tests
along. Left in `shell.rs` beside the struct, `ui`, `run`, tabs and `Ask`: the windows torn off, starting the game, the *New…* gallery's
window, the Play, script and map tabs.

**A14. About 1,900 lines of shader code are Rust strings.**
*What:* WGSL in raw strings: `render/scene3d.rs` 845 lines, `render/water.rs` 511, `render/ground.rs` 389,
`runtime/parchment.rs` 189, partly joined by macros (`ground_wgsl!`, `water_wgsl!`).
*Costs today:* no highlighting, error lines that count from the string's start, and a third of `scene3d.rs`'s bulk.
*Change:* `render/shaders/*.wgsl` through `include_str!`; the macros become `concat!` of files. *Risk:* small; the pictures and
`the_shader_has_room_for_the_lamps` catch it. In a debug build they could be read again while the game runs.
*Resolved (2026-12-23):* the engine's shaders are files in `render/shaders/` (10), `gfx`'s in `gfx/src/shaders/` (2), read with `include_str!`; the
scene's is `scene.wgsl` + `ground.wgsl` + `water.wgsl` joined by `concat!`, the 2D ground's `ground.wgsl` between two pieces of its own. The tests
`every_shader_file_validates` (engine, `gfx`) put each together and validate it with naga, without a graphics device; `build.rs` fingerprints them with the sources.

**A15. `render/model.rs` is a cache, a loader and a poser.**
*What:* 5,707 lines, 4,525 without tests; `Models` has 120 functions.
*Costs today:* loading, texture detail and posing share one struct, so the rule *ask through `Models::get`* (CLAUDE.md,
*Pitfalls*) has to be known instead of being the only way.
*Change:* a folder `render/model/`: `gear.rs` (`Gear`, `PoseReq`), `loading.rs` (`Need`, `Made`, `Models::install`, `take_arrived`,
letting go), `detail.rs` (`Remake`, `follow_plan`, `Levels`, close views), `buildings.rs` (`BuildingKit`), `stills.rs`
(`StillMesh`, `StillJob`, `TextureJob`), `posed.rs` (`Posed`, `Shot`). `loaded` and `items` become private to `loading.rs`.
*Risk:* medium: the order of letting go and arriving is delicate; its tests are in the file and move along.
*Resolved (2026-12-23):* the folder `render/model/`, every line moved as it was: `mod.rs` (610 lines: `Models`, `Loaded`, `Core`, the pose cache, the
frame's begin), `loading.rs` (913), `posed.rs` (813), `textures.rs`, `pictures.rs`, `detail.rs`, `gear.rs`, `items.rs`, `info.rs`, `buildings.rs`, `stills.rs`, `tests.rs`;
the paths outside are the same. *And (2026-12-24):* `loaded` and `items` are the private fields of `loading.rs`'s `Store`, so asking through `Models::get` / `item` is the only way;
what `mod.rs`, `detail.rs` and `buildings.rs` need besides has a function of its own there that says why (`loaded_or_awaited`, `all_loaded_now`, `put_building`, `drop_buildings`).

**A16. The other large files.** Each is a move without a change of behaviour; do one when its area is worked on.

| File (lines, without tests) | Split |
|---|---|
| `studio/src/mapview.rs` (4,452), done | `mapview/input.rs` (`input_frame`, 563 lines, `keys`), `draw.rs` (`draw_map`, 527), `inspector.rs` (476), `panels.rs`, `along.rs` |
| `engine/src/defs.rs` (4,051) | `defs/items.rs`, `props.rs`, `characters.rs`, `models.rs`, `shops.rs`, `database.rs`; `pub use` keeps the paths |
| `render/scene3d.rs` (3,604) | after A14: `capture.rs` (what is asked), `finish.rs` (`finish` alone is 596 lines), `cover.rs` |
| `runtime/turns/mod.rs` (3,492) | `who.rs` (the `who_*` functions, most of which A4 removes), `begin.rs` (starting and joining), `attack.rs`, `downed.rs`, `command.rs` (`turn_command`) |
| `runtime/creator.rs` (2,931, no unit tests) | `creator/pages.rs` (what a page offers), `rules.rs` (points, picks, increases), `draw.rs`; the rules then get unit tests |
| `render/water.rs` (2,295) | the field's making (`Grid`, `Made`, `Sampling`) apart from its drawing |
| `studio/src/form.rs` (2,215), done | the pickers and the combo of variants apart from the rows |

*The engine's rows done (2026-12-24):* moves only, every line as it was, every path outside as before (lines with tests).
- `defs.rs` (4,018) is `defs/`: `mod.rs` (154: lights, sounds), `items.rs` (900), `props.rs` (981), `buildings.rs` (227), `characters.rs` (224), `models.rs`
  (508), `textures.rs` (165), `shops.rs` (210, with loot), `database.rs` (728).
- `render/scene3d.rs` (3,720) is `render/scene3d/`: `mod.rs` (769), `capture.rs` (487), `finish.rs` (1,007), `cover.rs` (427), `sky.rs` (190), `pictures.rs` (141),
  `tests.rs` (749: those that draw).
- `runtime/turns/mod.rs` went from 3,529 to 648 (`Combat`, whose turn it is): `begin.rs` (359), `walking.rs` (512), `attack.rs` (1,037), `downed.rs` (184), `ending.rs`
  (190), `command.rs` (457) and `asked.rs` (200: the `who_*` functions; not `who.rs`, which `runtime/` has since A4).
- `runtime/creator.rs` (2,931) is `runtime/creator/`: `mod.rs` (1,121: the state, what a key and a click do, the hero made), `pages.rs` (453), `rules.rs` (373), `draw.rs`
  (1,006). The rules' unit tests: `tests.rs` (2026-12-24).
- `render/water.rs` (2,492) is `render/water/`: `mod.rs` (350: the field on the card, the frame's numbers), `making.rs` (1,431), `tests.rs` (719).

*`mapview.rs` done (2026-12-24).* Every line moved as it was, blocks of `impl MapView`: `studio/src/mapview.rs` (5,693 lines,
4,470 without tests) is the folder `mapview/` (5,899 and 4,616): `mod.rs` (888 lines, 696 without tests: the struct, `Tool`, `Drag`, `Ask`, `Parts`, `show`, the
camera, what is under a point), `draw.rs` (937, 868), `input.rs` (906, 785: `input_frame`, `keys`, the right button's menu), `inspector.rs` (949, 667),
`outliner.rs` (514, 353), `panels.rs` (444, 293), `along.rs` (392, 217), `bar.rs` (316, 253), `press.rs` (247: what a press places, builds or paints),
`acts.rs` (306, 237: `act`, turning, *Try it*). The tests moved with their code; the kept picture's, `the_canvas_draws_the_house_as_the_kept_picture`,
stays in `mapview::ui_tests`. Its two longest functions, `input_frame` and `draw_map`, are as long as before: taking them apart is no move. No other
file of the editor is over 2,500 lines without tests except `shell.rs` (A13).

*`form.rs` done (2026-12-24).* Every line moved as it was: `studio/src/form.rs` (2,811 lines, 2,179 without tests) is the folder `form/`
(2,982 and 2,295): `mod.rs` (291: what a form is given and answers, `Cx`, `Ask`, `Pictures`, `Said`, `take`; `definition_ui`, `sections_ui`,
`page_ui`), `rows.rs` (674, 600 without tests: a field under its label, groups, lists and maps, an enum's fields, where the editors of
their own plug in, `hand_made` and `body`), `inline.rs` (384, 308: the controls that fit on a row, by what they hold; a table's cell),
`pickers.rs` (664, 406: an id's picker, a name typed or picked, a choice of texts, *Last used*, the library's), `labels.rs` (314, 275: the label with its help
and menu, the widths, a group's header, controls' names), `variants.rs` (117, 82: an enum's kinds), `problems.rs` (156, 134: the
place in the value, what the check found there), `summary.rs` (121, 82: a folded row's words), `plain.rs` (117: a value without a schema) and
`tests.rs` (144: the harnesses the files' `ui_tests` share, two tests of a whole form). `crate::form::X` is the same path for all that is used outside;
the constants and `thread_local!` values stand with the functions that use them. The longest function, `rows::body`, is as long as before.

*Resolved (2026-12-24):* all seven files of the table are split, by moves only; what each file holds is in the notes above.

**A17. `Game` has 182 fields, `WorldState` 125, `RtEntity` 74.**
*What:* flat lists in which a system's state is several neighbours. `Game` holds a few system structs already (`skills`, `ui`,
`fight`), and most systems keep loose fields.
*Costs today:* any function may change anything; what must be cleared on a map change or a load is known only to `enter_map_now` and
`prepare_world` (A1 is such a miss).
*Change:* a struct per system, in its file, with `entering_map()` and `new_world()` of its own, called from one list. `WorldState`'s hero
part goes with A4's step 2. `RtEntity`: the parts only characters or only props have into two boxed structs. *Risk:* medium for `WorldState` (the
save's layout: before 1.0.0 or never), low for the others.
*Resolved (2026-12-24):* fields moved and the ways to them followed; nothing plays differently.
- `Game` has 66 fields instead of 179 (three had gone with A4): 136 loose ones went into 25 new structs, each in its system's file (§4; the list is in
  `Documentation/dev/workspace-map.md`), two more (the pointer's order and mark) into `MouseState`, which was there. What belongs to
  the whole game stays loose (project, assets, sound, world, map, scripts, settings, `game_over`), and so do systems that have one field only: a struct of their own
  already (`skills`, `chasms`, `bar`, `menu`…), `fight`, or a single list or timer (`areas`, `npc_doors`, `trap_look`, `cam`, `fullscreen`).
- `WorldState` has 14 fields instead of 97: `version`, `saved_at`, ten parts (§2, *Save games*) and two things that are not saved (`asks`, `speaking`).
  `SAVE_VERSION` stays 4 (0.45.0 is one break); a save from while 0.45.0 was made has no `place` and is refused, not half read.
- `RtEntity` has 36 fields instead of 73 and takes 312 bytes instead of 2,040: `Rare<T>` parts on the heap (§4), made only for who has
  something in them. In the example's village none of the 102 props has one; each of the 31 characters has three (`person`, `routine`,
  `fighter`). Test `the_common_entity_is_small`.

Not done of the change proposed: one list that clears every system for a new map or a new world. `enter_map_now`, `reset_world` (a new game) and
`load_game` clear in their own order and not the same things, so one list would change what happens; only `Effects` has its `entering_map()`.

Measured before and after (2026-12-24, `scripts/perf/measure.sh` on the example, debug builds, medians of three runs, another job running
beside): the first frame 1948 and 1903 ms after the start, an idle frame 2.1 and 2.1 ms, a walking frame 2.2 and 2.0 ms, a frame of a fight 3.5 and
3.3 ms, the map change's worst frame 40.8 and 37.0 ms: no change that stands out of the runs' spread.

**A18. The look, language and keys are globals of a thread.**
*What:* the crates have 71 thread-local values and many statics. Of the thread-local ones these belong to a game, not to a
thread: `runtime/skin.rs` `ACTIVE`, `runtime/text.rs` `SET`, `lang.rs` `CURRENT` and `METRIC`, `runtime/input.rs` `BINDINGS` and
`PLUGIN_KEYS`, the dice's `STATE`, `runtime/ui.rs` `CONTRAST` and `TEXT_SCALE`, and `scene3d`'s `STATE` and `LAMPS_NOW`.
`gfx`'s context is one too; there it is the design (one window, one device) and is fine.
*Costs today:* two games in the editor disturb each other, so the title's and the dialog's preview wait while the Play tab
runs (§5); each play test needs its own process (A12).
*Change:* a struct `Look` (skin, fonts, language, units, contrast, scale) and one `Keys`, owned by `Game` and put in place at the start of
`frame` and taken out at its end, as `gfx::with_screen` does with a view. The drawing functions keep their signatures. The dice
become a field. *Risk:* a path that draws outside `frame` (the editor's previews) misses its look; `screen_*.png` and
`dialogpreview::tests` catch those.
*Resolved (2026-12-24):* `runtime/look.rs` (§4, *A game's own*): `Look` (skin with its colour names, fonts, language, units, contrast,
the text's size), `keys::Keys` (the player's bindings, the plugins' keys and the player's choice of them), the dice, and with
them gfx's random numbers (one generator for the process until then) and the swing of the figures' cloth (kept by who wears it: two
games' heroes shared it). Every public function of `Game` that may ask for them puts them in place and takes them out; `Game::put_in_place` does
it for code outside. No drawing path outside a game asked for a look: the previews are games, the map view and the pictures of
assets write no text with the runtime's. `tests/play/two_games.rs` runs two games in one process, their frames in turn, and compares
each with itself alone. The title's and the dialog's preview no longer wait for the Play tab.
The 3D scene is a game's too (`scene3d::Own`: `STATE`, `LAMPS_NOW` and the rest of a frame, the models' shapes, the choices of
*Shadows*, *Smoothing* and *Water reflections*, a value of the process until then): each keeps its own meshes, which two games
threw away for one another every frame, and its `status` (`water=`) and the pointer (`drawn_figure`) ask its own last frame. The
pipelines are shared (the context's). The map view draws with the thread's scene, at the device's defaults. `turn_command` puts the
game in place itself. On purpose the process's: the keys, mouse and text an autoplay injects.
*Found with it:* a font's glyph atlas was packed anew in a `HashMap`'s order when it grew, so its size and the letters' edges changed from
run to run, and a glyph missing a row's end by one pixel doubled it (`gfx/src/text/atlas.rs`, test `the_same_glyphs_make_the_same_atlas`).

**A19. Small leaks between the layers.**
*What:* `render/mod.rs` `wrap_text` calls `runtime::text`; `state.rs` asks `runtime::hints` for a key's name, `script.rs` and
`release.rs` ask `runtime::input` for plugin keys and clashes; `building.rs`, `decks.rs` and `audio.rs` take thread helpers, view
constants and lights from `render`; `library.rs` (five times) and `unused.rs` call `render::shared::forget`.
*Costs today:* none a player sees; they stand in the way of A9 and A26.
*Change:* key names and bindings into a module `keys.rs` below both; `render::loading`'s thread helpers into `threads.rs`; the view's
constants (`iso::HEIGHT` and its like) into `grid.rs`; `forget` into `sys.rs` as "this file changed", to which the shared pictures
listen. *Risk:* low, the compiler finds them.
*Resolved (2026-12-24):* as proposed, and three more of the kind: `Light`, `daylight` and `is_night` (buildings, decks, scripts) are
`light.rs`, the mannequin's id (the unused assets) is `model.rs`'s, `render::wrap_text`, which only passed on to `runtime::text`, is gone.
The whole keyboard is `keys.rs` (scripts ask whether a plugin's key is held); `runtime/input.rs` has the mouse and typed text and hands
the keys on to the runtime. `forget` is `sys::file_changed`, heard by `sys::changes_of`.
What holds now (nothing outside comments names an upper layer; `grep -rnE 'crate::(render|runtime)' crates/engine/src` outside the two folders
finds only doc links):

| Layer | Modules | May ask |
|---|---|---|
| ground | `sys`, `threads`, `paths`, `perf`, `hash`, `pack`, `imageio`, `grid`, `keys`, `lang`, `light` | `gfx`; one another; the definitions' types (`keys`: a plugin's `KeyDef`, `light`: a `LightSpec`, `lang`: what has texts) |
| the game's data and rules | `defs`, `map`, `project`, `state`, `events`, `script`, `srd`, `refactor`, `building`, `decks`, `audio`, `model` and the other files beside them | the ground, one another |
| `render` | the drawing of figures, ground, light, water | the two below |
| `runtime` | the game: `Game`, its windows | all three |
| `crates/content` | libraries, packs, export | the data and the ground; neither `render` nor `runtime` |


**A20. Messages are printed, not kept.**
*What:* outside tests the engine has 227 `eprintln!`, `editor-core` 28, under about 50 prefixes. The engine's `Result`s are `anyhow`'s;
`editor-core` mostly returns `Result<_, String>` made for reading aloud. That division is sound; the prints are what gets lost.
*Costs today:* on Windows a game started by a click has no terminal (`desktop.rs`). In the Play tab a creator sees script errors, which the
game collects, and not the `[events]` or `[travel]` line that explains a silent event.
*Change:* `perf.rs` has a neighbour `say.rs`: `say!(Events, "…")` prints as today, keeps the last few hundred lines with their
kind, and the Play tab lists them (with the place, where known). The game writes them beside its saves. *Risk:* low; the smoke run greps some lines, so the
text stays.
*Resolved (2026-12-24):* `say.rs` (§4, *Messages*): the engine's 223 prints, `gfx`'s 11, `editor-core`'s 29, the editor window's 10,
`content`'s 2 and the runner's one are `say!` (in `gfx` `logging::warn!`) with the text they had; a game keeps its last 400 with kind, play time, map, thing
and script function, also those of its loading threads; `status` counts them (`said=`), the autoplay's `said` prints them. The
Play tab lists them (*Messages*) and the runner writes them to `log.txt` beside the saves, with a panic's message. Test `every_message_is_said`
finds an `eprintln!` that comes back.

**A21. Three functions that are lists written as code.**
*What:* `register_api` (`script.rs`) is one function of 1,179 lines with 379 `register_fn`; the window's `word`
(`studio/src/main.rs`) has 664, the game's `step` for autoplay (`game/src/main.rs`) 577.
*Costs today:* a function of this size is compiled as one piece again for any change in it, and is hard to review.
*Change:* `register_api` by the sections the `API` table has (party, items, time, windows…), each a function in `script/`; the
other two as tables like `words.rs`. *Risk:* low; `api_table_is_complete` compares the table with what is registered.
*Resolved (2026-12-24):* moves only, the bodies as they were. `register_api` is 17 lines that call `register` of fifteen files in `script/`, one
a section of the manual's chapter 8 (the `API` table itself has no sections): `vars.rs`, `items.rs`, `player.rs`, `dialog.rs`, … The window's `word` is
a look into the one table of `studio/src/words.rs` (118 words: those of the pages, and the window's own, whose functions are in
`studio/src/windowwords.rs`); the game's `step` a look into `game/src/words.rs` (76 words). Both tables are alphabetical by test, and the tests
that every word is documented read them.

**A22. The figure kit has no dry run.**
*What:* `scripts/art/kit` is 31,226 lines of Python around Blender. Building (`build.py`, or the agent tool `kit_build` in
`editor-core/src/mcp/kit.rs`) and applying (`apply.py`, a client of the agent server, once per project) are separate, and what applying
changes is seen afterwards.
*Costs today:* that a build changed a figure it should not have is found afterwards, in `git status` or a picture; the example and the starter library are applied separately and must end up equal.
*Change:* one command: build, show a table (new, changed, unchanged by the manifest's hashes, with sizes), apply to both on `--yes`. It
stays Python beside the editor: creators do not have the kit, and the engine should not know it. *Risk:* low; `manifest.json` already
holds the hashes.
*Resolved (2026-12-24):* `scripts/art/kit/sync.py`: builds (or takes `--built DIR`), applies with `apply.py` to copies of the example
and the library in `target/kit-sync/`, checks that the kit's assets came out equal, prints what differs from the real folders (files and
definitions, with sizes and totals) and writes only with `--yes`. It compares what applying made, not the manifest's hashes alone, so
the definitions and the items `apply.py` changes are in the table too.

**A23. Old names inside the formats.**
*What:* maps begin with `R2DMAP`, packed data with `R2DPAK1`; the starter pack's id is `rustpg2d.starter` (`packs::STARTER_ID`).
*Costs today:* nothing. After 1.0.0 they stay for ever.
*Change:* with A5, in the same break. *Risk:* the library's record of the installed starter goes by its id: it needs the take-over or
stays as it is.
*Resolved (2026-12-24):* maps begin with `RPGMAP`, `data.pack` and `.rpgproject` with `RPGPAK2`, the starter pack is `rustpg.starter` (`packs::FORMAT` 3). A
library of 0.41.0 to 0.44.0 takes its record of the starter over (`packs::take_over_starter`). The old names are known only to refuse a file or
to take the record over; the user's old folders (`paths::own_folder`) are taken over as before.

**A24. The example and the starter library are the same files twice.**
*What:* of the example's 494 MB in git, 486 MB (3,048 different files) are byte for byte in the starter library (558 MB) too; git
stores such a file once, a checkout twice. All files of the checkout come to 1.32 GB.
*Costs today:* each worktree of an agent costs 1.3 GB, each kit change is made and checked twice, and a test exists only to keep both equal.
*Change:* the example keeps its maps, story and `defs`, and a small list of the library assets it uses; the repository mode and the
packaging fill in the files (hard links in a checkout). *Risk:* medium: the example is opened as a plain folder by tests, tools and CI; every
one of them needs the filling step.
*Resolved (2026-12-24):* `crates/checkout` fills 3,115 files (489 MB) that git no longer has in the example from the list
`example_project/.gitignore`: §5, *The example's files that are the library's*. The files of a checkout take 829 MB on the disk
where they took 1,318 MB (hard links counted once). The 18 text files both have (definitions, a script, the plugins, the sounds' credits) stay in both.
`starter_library_has_every_example_asset` stays for the definitions.

**A25. This document is history and description in one.**
*What:* 3,531 lines before this review. §4 explains many systems by the order in which they came to be, §8 keeps measurements of
0.36 to 0.42.
*Costs today:* its statements go stale unseen (the list below), and a session pays for reading it.
*Change:* what is true now stays, a sentence of why where it matters; the measurements into a file of their own under `Documentation/dev/`; the
history is in git and the CHANGELOG. A test that every code name in backticks exists (this review did it once with a script and found the
gone ones quickly). *Risk:* none for the code.

**A26. The engine is one crate.**
*What:* 153,030 lines are one unit for the compiler; with the feature `schema` on (the editor) and off (the game alone).
*Costs today:* a change to a definition or to the shop's window compiles all of it again. How long that takes was not measured.
*Change:* after A9 and A19, measure with `cargo build --timings`. If it pays: `rules` (definitions, maps, saves, `srd`,
events, scripts) under `engine` (`render`, `runtime`). *Risk:* medium: every `pub(crate)` between the halves becomes public; the gain is
unknown. Not before the measurement.
*Resolved (2026-12-25), by measurement: the engine stays one crate.* On the development machine (debug build, `-j 6`, 150,103 lines), after a touch of one
engine file (`runtime/hitpoints.rs`, `render/iso.rs`, `defs/items.rs`: the same within a second) `cargo build --workspace --timings` takes 17 s: the
engine 10 s (its metadata is there after 7 s, so what depends on it starts then), `editor-core` 5 s, the editor 4 s, the game 2 s, `content` under 1 s;
the game alone (`-p rustpg-game`) 15 s, the editor alone 18 s, a touch of `gfx` 18 s, a touch of the editor's `shell.rs` 5 s. Split in two halves, a
change to the upper half (`render`, `runtime`) would at best halve the engine's 10 s, and everything above is built again as today (the editor's Play
tab holds a `Game`): 12 s of 17 at the very best (under a third less, and an estimate), nothing for a change to the lower half, against every
`pub(crate)` between the halves made public. The rule was a third (the maintainer, 2026-12-23: split only if a one-line change builds a third faster).

#### Decisions of the documents that no longer hold

To be mended with *Documents kept true and short*; nothing below was changed now.

`Documentation/architecture.md`:

| Where | It says | The code |
|---|---|---|
| The head | CLAUDE.md is the module-by-module map | `Documentation/dev/workspace-map.md` is |
| §1, the crates' table | the line counts of 0.36 | the table above |
| §2, *Project* | `defs/*.ron` are seventeen lists | `project::DEFS` has 27 |
| §2, gods | a dialog's choice has no per-option conditions | `Action::Choice` has `shown_if` (0.42) |
| §2, *Conditions* | both read 0.27's effects | the readers are there, the files that hold them are refused (A6) |
| §4, scripts and speakers | sex and contagions stay the hero's | `Speaker` has the member's sex, race and contagions; only the god is the hero's |
| §4, the frame's order | a handful of modal screens | put right with A11 |
| §4, *Loading and threads* | "Each `Models` question…" | the sentence stands there twice |
| §5 and §7 | CLAUDE.md lists the editor's script words | `Documentation/dev/editor-script.md` does |
| §8, *Caveats*, models | the editor reads all models when it opens a project | each when first shown, since 0.42 (§4 says so) |
| §8, *Where branches meet* | `runtime/mod.rs` has 5,400 lines, `Game` 137 fields | 6,736 and 182 (put right with A8) |
| §8, *Known gaps* | as of 0.38.0 | read again entry by entry before 1.0.0 |

`Documentation/dev/workspace-map.md`:
- Maps of versions 1 and 2 are refused: all below 4 are.
- The figures' bones are in a texture: in a storage buffer (`send_bones` in `gfx/src/scene.rs`).
- The orders menu opens with "B / pad LB": there are no controllers any more.
- The editor loads its models all at once: when first shown.
- `package-smoke.sh` runs on Linux, Windows and macOS: not on Windows since 0.42.0.
- Files it does not name, by a search for the file's name: `editor-core`'s `interiorcheck.rs`, `frame_ops.rs`, `art/convert.rs`,
  `mcp/exec_defs.rs`, `mcp/exec_maps.rs`; the engine's `runtime/photo.rs`, `housing.rs`, `markers.rs`, `captions.rs`, `detect.rs`,
  `companion_magic.rs`, `turns/ai_cast.rs`, `render/weather.rs`, `render/fish.rs`, `item_category.rs`, `script_api.rs`, `imageio.rs`;
  `gfx`'s `color.rs`, `conf.rs`, `logging.rs`, `prelude.rs`. (Some may be described without their file's name.)

`AGENTS.md`, `scripts/ci/play-tests.txt` and `scripts/ci/engine-tests.sh`: 97 play tests; there are 193 (put right with A10: 195). `AGENTS.md`: the map's `Core3`
rule and the version rules agree with the code. `CLAUDE.md`: nothing untrue found in what was compared (the formats' numbers, the
module names, the tables of `schema.rs`); its commands were not run. `ROADMAP.md`, this item: `runtime/mod.rs` has 6,736 lines,
not 6,640.

#### The target picture for 1.0.0

**Crates,** each knowing only those above it:

| Crate | Is |
|---|---|
| `gfx` | the window, the card, sound, input. No word of the game. Its context stays one per thread. |
| `engine` | definitions, maps, saves, events, scripts, the SRD's rules; `render`; `runtime`. One crate, unless a measurement says otherwise (A26). |
| `content` | what is done to a project from outside: library, packs, unused things, exports, signing (A9; renames stayed in the engine, whose definitions name their references with the same walk) |
| `game` | starts the engine; autoplay |
| `editor-core` | `Workspace`: every change a command or a tool makes, one step of the history each; the agent server |
| `studio` | draws `editor-core`'s state and sends it commands |
| `packaging`, `xtask` | the release's packages and the repository's tasks |

**Layers inside the engine,** from the bottom: files and threads (`sys`, `paths`, `perf`); data (`defs`, `map`, `state`, `srd`,
`events`, `script_api`), which neither draws nor reads a key; `render`, which draws what it is told and asks nothing of a running
game; `runtime`, which knows them all. A `use crate::runtime` below `runtime` is a mistake, and a test can say so.

**A character** is one thing. `CharacterState` holds what it is and has: class, level, scores, hit points, conditions, bag, gear,
spells, rests, contagions. Every member of the party has one in the save, the hero included; the hero is the member the
story is about and the leader by default, nothing else. On a map a character is an entity with a number that stays its own; whoever is not in the
party gets a state from its definition when it needs one. "Who acts" is `Game::actor()` and gives that number. A
rule takes a character, never "the player or else".

**Where state lives:**

| State | Place | Lifetime |
|---|---|---|
| The adventure: party, flags, clock, quests, what changed on maps | `WorldState` | saved |
| The map now: entities, occupancy, rooms | `Loaded` | until the next map |
| A system's own: a fight, an open window, a timer | the system's struct, a field of `Game` | says itself what a new map and a new world clear |
| Look, language, keys, dice | `Game`, in place while it draws a frame | the game's |
| Textures, models, read files | caches in `render`, by the file's stamp | until nothing needs them |
| The device, the mixer | `gfx` | the process |

Nothing that belongs to one game is a static or a thread-local value.

**What the editor may call:** the engine's data and `content` freely; `render` for pictures and the map view; of `runtime` only
the door it uses today: `Game`, `StartOptions`, the event test (`EventAt`, `EventOwner`, `Pointed`), `needs`, `release_graphics`. That list
could be a module `runtime::editor`. `studio` changes a project only through `Workspace`, and `Workspace` writes files only through one
function (A2) that says whether it worked.

**Public from 1.0.0 on,** kept or migrated:
- the files: `project.ron`, `defs/*.ron`, maps, saves, packs, the project file, `lang/*.ron`, each with its version in it;
- the script API (`API_VERSION`, *Deprecated* and `REMOVED` in `script_api.rs`), the events' actions and conditions and their
  meaning;
- plugins: `PluginDef`, hooks;
- the agent tools' names and parameters (new ones may come; a changed one keeps its old form for a release).

**Free to change at any time:** every Rust item (the crates are not published), the autoplay's and the editor script's words and the `status`
line (tests' tools, not a promise), the shaders, the caches, the figure kit, the editor's settings and layouts.

**The format break before the freeze** should be one, not five: A4's step 2 (saves), A5 (maps), A23 (names), A6 (old
readers), and the decision about world units. The first three belong in one release with one **Breaking:** line; from the next on a
fixture of each file kind is kept per release and must load.

### Known gaps

What is known not to work, or was never checked, as of 0.38.0 and `feature/three-dimensions` (each
still so in the code or the content on 2026-12-06; read again line by line against the code on 2026-12-11,
`feature/weak-spots-3`: the bestiary's sketches, the water's still ripples and the grazed curtain left). Behaviour (0.36.2's *Weak spots* mended the
others of 0.36.1: renames follow every id field, a turned bed's use spot turns, someone lying keeps
their tint, an undone library add takes its files away, the Problems list writes `~`, the Library
tab turns a prop's model; `3d-cleanup` turns an item's model there too and took the pose atlases):
- Texture detail (0.42, `render/detail.rs`): the atlases made for plans photo mode's zoom passed through run to their
  end on their threads (only the last is taken). With the sun's
  shadows, a picture taken after a change of plan may show an animated figure's shadow at another moment (a texture
  swapped redraws the shadow map, which only bones moving redraws every third frame): seen in photo mode's zoom,
  0.2 % of its pixels; without shadows it equals *Full*. Not measured with a window made larger (an off-screen game
  can't change its size; the option and photo mode's zoom take the same way). Buildings' atlases are not reduced
  (73 MB in the village, 159 MB in the harbour at 720p: see above); a sheet the game makes when first drawn costs that
  frame its decoding (none seen in the village, the forest and the harbour). On a fixed clock (`RUSTPG_FIXED_STEP`, the scripted runs' pictures) a remake runs in the frame,
  so a scripted arrival in the forest says about 0.8 s (0.3 s on the real clock).
- The editor's memory (0.42, models loaded when first shown): opening another project still makes the
  new one's pictures before the old one is dropped (`Shell::open_now`, so a project that fails to open
  leaves the old one open): the switch's peak holds both projects' sheets and materials (about 0.9 GB for
  the example), no longer their models. A model once loaded stays loaded while the project is open:
  closing a map tab or a workshop lets go of nothing. The project check's clip warnings for models not
  loaded read the file's animation names only, so a clip a model's rig can't play is said once it is
  loaded. The dialog box preview makes a new game when the look changes but keeps the picture it
  registered with egui until the project closes (a stale preview possible in between).
- Decks (0.40) raise only the drawing: traps' marks and zones stay at the ground's height (shots fly
  from hand to chest in the air: `combat::shot_line`, `Cell::hands` / `Cell::chest`), a figure's blob shadow (without the sun's shadow map: software
  renderers) is left out on a deck rather than drawn on the water under it, and
  the ground stays one flat plane (no hills: they would need the flats as decals on a heightfield,
  and the picking with them).
- Sounds and building models are made again by every game, not shared with the editor (§4), and
  that stays: measured on 2026-12-06 (the example, a debug build, `RUSTPG_PERF=1`), the sounds
  take 158 to 172 ms on the first play and 98 to 113 ms on `play again`, all of it beside the
  models (the game waited 0.0 to 0.6 ms for them; its whole making 204 to 356 ms), and the editor
  never decodes the project's sounds itself, so sharing them would save under a millisecond of the
  time a play-test waits. (Since 0.42 loading reads only the sounds' headers: 4 ms for the example's
  53; see *Audio* above.) Buildings are meshes of the scene since 0.39, made by every game from
  their definitions (their textures' levels made side by side at the start, `Levels`), not shared
  either.
- A project's own fonts carry no language: in a game offering two CJK languages (Japanese and
  Traditional Chinese, say) the first fallback that has a character draws it in both, so one of
  them shows the other's forms of the shared characters (the built-in fonts pick by language). It
  stays until a project asks for it: a font would need a language field of its own.
- What the ten tasks (§5) left long: a house's inside (an interior map, its portals and
  furniture) wasn't counted; a translation is typed text by text (the user's own pass over the ten
  tasks is a hand test).
- The world's painted art (0.37; placeholders aside; looked at again in 0.41's weak-spots work, the variants, ripples, water, glass, panels
  and the forest's gaps mended there): the
  floors laid along the cells (planks, tiles, the forge's flagstones) keep one picture, their `_b`
  variants unused (blended in patches their boards and joints would show twice); the
  forest reads as an open woodland (evenly spaced trees, the slimmer oaks' small crowns), its few
  gaps filled, not made denser; plank floors are busier than before. The mended looks (the second textures, the lighter water with sage
  shallows, the chapel's glowing glass, the third picture of the thin panels and the grey stone wall) wait for the user's look in the
  game, their sheets were not kept.
- A dark tree faded to 35 % over grass
  reads as gone rather than see-through (the forest's pines, models since 0.41; `COVER_ALPHA` in
  `runtime/drawing.rs`): one fade for everything that covers the hero, kept so the hero is always seen.
- What the web game held back, looked at again on 2026-12-10 after it left (`feature/graphics-limits`;
  numbers and pictures measured on an RTX 4060 off screen at 1280 x 720 and checked on the Intel
  iGPU, the village square, the harbour, the Wilds' pond and a forest fight, three runs each, the
  dev and the release profile: frame times the same within the noise, pictures the same):
  - *Lifted:* the device asks for `Limits::downlevel_defaults` instead of WebGL 2's (§3), the least a
    card must offer now: four bind groups, 16 sampled textures and 16 KiB of uniforms a binding a
    stage, four storage buffers a stage, the vertex stage among them (every Vulkan, Metal and
    DirectX 12 driver; an OpenGL-only driver may not, and is refused with what it lacks). The
    figures' bones went from a float texture to a storage buffer (simpler: no rows, padding or
    modulo addressing; not faster: the scene's time a frame stayed at 0.5 to 0.7 ms either way).
  - *Lifted in 0.41:* the water's field at 1,024 texels a side (on the Wilds a texel a tile, no foam
    on the banks). It is made on a thread, by blocks where there is water, a texel a cell on every map
    (*Rendering and assets*, **Water**); a decoration's change mends the blocks round it. Still open: a change of the ground
    itself (painting water in the editor) makes the whole field again on the thread (the old one is
    drawn meanwhile), and a map whose water would take more than 48 MB gets a coarser texel.
  - *Kept, nothing to win:* eight extras (`gfx::scene::EXTRAS`: every slot used, by every map alike;
    a new texture to bind would raise it, the device takes 16), the ground without texture arrays
    (the materials' textures differ in size and frames, an array's layers don't; the atlas filters by
    hand inside each slot, no seam or bleed shows: arrays would mean a new packing, mipmaps per layer
    and a new shader for no visible change), and the draw list's 32-bit indices into one buffer (no
    base vertex, no cost seen). (gfx's `load_sound_from_bytes`, a future only for the browser's
    asynchronous decoder, is a plain function since 0.42.0.)
- Round buildings (0.40) leave out: free rotation of props (a torch on a curved wall turns to the nearest quarter), round stairs, string
  courses and bands along the curve, click routes through a slanted narrow doorway (a doorway two tiles wide always works, a narrower one is
  walked with the keys) and collision of a round building placed as an object (it keeps its box).
- The figures from base meshes (0.41; what is still so after the user closed the rest on 2026-12-14): the engine turns the axe's blade with
  the forearm, so at the chop's blow its edge faces mostly down (the right elbow out to the side turns it some 25 degrees toward the trunk's
  side, not more without changing the blade's path; the left hand holds the haft within 0.1 to 3.2 cm of it through the whole clip); the
  dwarves' hood over plate shows a few spots of the pauldrons' raised edges at its hem; the dragonborn woman's helm, measured as the man's now,
  still comes down over her brow; a seated figure's tail hangs through the chair's back to the floor, a sleeper's lies inside the mattress and a
  seated figure's cloak reaches the floor behind the seat (furniture is no sway collider); a sleeper's robe shows the legs through it in places;
  the plate of the races other than the dwarves and half-orcs is widened per build, not reshaped; the hats (straw, chef, wizard) are still the
  kit's scripted pieces; the weights of the light creatures' joints can't be set where the mesh is made (the engine weighs the skin itself by the
  nearest bones; a field in the model would be a proposal).
- The kit's old creatures: the quadrupeds' light bodies are rather tube-like from the side (the horse most) and the wolf's muzzle long; the
  sculpted voxels that stayed are listed in ROADMAP's *Backlog* (*Figures after 0.41.0*).
- The example's forest: the mountain's foot and the mine's mouth are voxel rock (blocky close up), and the goblin archers attack anyone on the
  forest path at the bridge's east end, where the track to the wilds starts (also before 0.41).
- The repository is still `Shadowrom2020/rustpg2d` on GitHub (renaming it is the maintainer's; every link to it is as it was: the README, the
  manual's download links, the editor's *Download it* address in `starter.rs`, the changelog's compare links, the workflows' and CLAUDE.md's
  `gh api` paths, the Windows readme in `xtask`), and whether the Flatpak id `io.github.Shadowrom2020.rustpg` is registered the way the old one was.

What 0.39's three dimensions (`feature/three-dimensions`, 2026-12-06) opened:
- Software renderers pay for the scene, accepted by the maintainer on 2026-12-06,
  measured again on 2026-12-09 after the low-poly kit (release build, 1280 x 720, lavapipe in a
  container under Xvfb, three runs of the village square, 3D without shadows and smoothing as a
  software adapter starts): the square 37 to 48 ms a frame (0.38: 34 to 80; 0.39's first measuring:
  50), 216,707 triangles in 97 draws with 8 figures; the house 18 ms (0.38: 10.5 to 11.5; 22 to 23
  at 0.39's first measuring), 60,097 triangles; the forest in a fight 71 ms, 210,186 triangles in
  400 draws. About four fifths of a frame was charged to the grade pass (`draw_grade` 29 to 38 ms of the
  square's 37 to 48; the scene's own CPU work `scene3d` 0.7 to 0.9 ms): it was the world's drawing sent to
  the software renderer by the grade's screen copy, so the cost is the card's work, not the engine's nor the
  grade's. Since 2026-12-09 the report sends it under a span of its own first, `draw_submit` (the house on
  lavapipe in the debug build: `draw_grade` 11.4 to 11.7 ms before; after, `draw_submit` 10.9 to 14.9 ms and
  `draw_grade` 0.6 to 0.8 ms). The first frame on the
  square takes 829 ms there (394 ms on the NVIDIA card). The figures' triangles
  are still most of it (before the low-poly kit 320,000 of the square's 377,000; not counted again); the playable heads
  and their hair were what was left to lighten. The figures have been made from the user's base meshes since
  (0.41's *Figures from meshes*). The lighter mesh was a proposal on 0.42.0's list (ROADMAP, *Lighter drawing*), **not built**
  after the measuring of 2026-12-15 below: the kit's second, lighter
  mesh (smoothing writes a mesh of about an eighth, some 4,000 triangles, into the same `.glb`: one rig, the weights carried over;
  `model::compact` keeps both, an imported model gets one on import or none), drawn when a figure stands under about 48 pixels high, always on a
  software adapter and at the Options' lowest quality. To be measured, not promised: lavapipe's frame near 0.38's, on a card nothing a player
  sees. Costs: a kit rebuild, the figures' bytes larger by about an eighth, a pop of a few pixels at the threshold. Measured on 2026-12-09
  after the low-poly kit (debug build, NVIDIA, vsync off, three runs each): the village square's scene went from 246,148 to 216,707 triangles
  (8 figures) and its frame from 1.1 to 1.2 ms to 1.0 ms; the bodies and outfits halved (an outfit about 8,000 triangles instead of 16,000),
  but the playable heads and their hair (the Meshy busts, 7,000 to 11,000 each) carried most of a figure then.
  **Measured again on 2026-12-15** (release build of `develop` at `91e3c178`, llvmpipe of Mesa 26.3.1 in a container on 6 cores, 1280 x 720 off
  screen, `RUSTPG_PERF=1`): a software frame is `draw_submit`, the rasteriser, almost alone: 24 ms in the village's start view (9 figures,
  617 bones, 182,833 triangles), 20 to 34 ms in the village's corner (2 figures, 70,593 triangles), 14 to 21 ms in the forest (2 figures,
  117,570 triangles). Seven more figures and 112,000 more triangles cost about 4 ms: the figures' triangles are not what a software frame
  costs, so lighter heads and hair are not built (the one change that would have touched the look). The grade pass took 1.2 to 1.9 ms in the
  village (7.4 ms in the forest's average) and stays dropped as an idea; the wind (`sway`) 0.06 ms for 72 calls, nothing to gain. Half the
  frames are much slower for a reason not found (below).
- Seen on a software renderer and not explained (2026-12-15, the measuring above): about half the frames take 55 to 89 ms in `draw_submit`
  instead of 14 to 34 ms, in the village and the forest alike, whatever the figures. It concerns only tests and CI (players' machines are
  refused a software renderer).
- The pines (big, young and small with their shapes, the snowy ones) and the reeds are models built
  from their paintings by `scripts/art/props/trees.py` (four half-cards of the painting round the
  axis, branch tiers cut from it, a trunk; 104 to 216 triangles, the stumps 78 to 118, the reeds 16).
  The spruces (`spruce`, `spruce_young`: 64 triangles each, stumps 118) are models built by `trees.py`'s `spruce`: the painting on a crossed star of half-cards and a real trunk, colours brightened and warmed to the painting's. The oaks (big and young, all shapes, the autumn oak) are models too (226 triangles: the painting on four
  half-cards, a trunk and boughs, eighteen clumps of leaves cut from the painted crown). The other trees
  (the willows, the palms, `oak_crown`)
  and the tumbleweed stay pictures (the user's choice of 2026-12-09: models for the pines, reeds and oaks; 2026-12-17: the birches, dead trees, apple trees and the herb bush became models by `trees.py`'s `LATER` table, the willows and palms stay pictures), lit by the sun as cards and not from its side: the tumbleweed (thin, reads
  as well as a card); dune grass lies flat. A card standing edge-on to the view no longer draws as a sliver (0.41: faces seen nearly edge-on are dropped,
  *Faces seen edge-on*). The model trees, the snowy pines and the reeds sway in the wind (0.41, `PropDef::wind`: the
  vertex stage of the still models' pass, `scene3d`'s `swayed`, the shadows with them); the pictures stay still. A model stands on the middle of its hitbox, a picture
  on its front edge: a placed pine stands half its hitbox's depth further back than its picture did
  (8 px for the big pine, 16 px for the small pines' tile). The wilds' load with the pine models was
  measured on the card only.
- The glow of a prop's model (emissive texels) is marked by `scripts/art/props/mark_glow.py` with
  thresholds chosen per model by eye (`MARKED`: a warm, a cool or a stained-glass rule, `--green` for
  flames by brick); a new or changed lamp, fire or crystal is marked by hand again, and a creator's own model
  glows only if its glTF says so.
- Interiors (0.41) left open: a thin wall cuts the edge it stands on, not its tile, for the walks that plan by A*
  (the hero's clicks, characters' schedules, companions, routes: `decor::mark_thin_edges`, `Occupancy::step_cut`,
  `path::find_path_cut`), but fights still close a thin wall's tile when a room lies across (`turns::terrain_closed`
  with `Occupancy::thin`: a fight's moves go tile by tile without edges) and a closed door still takes its tile (the
  editor agrees with the game since 2026-12-13: `decor::mark_solid_tiles` leaves a thin wall's tile and
  `decor::walk_grids` gives the edges, which the collision view draws as lines on the tiles' sides, `get_map` lists as
  `cut edges` and the schedule check walks round with `path::reachable`, the A* search's own steps); a door the hero opened on a click's route stays
  open, as one opened with E does (`Game::hero_open_door`: only the doors characters open close by themselves,
  `update_npc_doors`; the player's are the player's to close). A curtain opens only for feet in its opening since 2026-12-11 (`Game::opening_entered`). A prop is found under the pointer by its
  rectangle cut by its footprint's near edges (`mouse::upright_holds`) and, with its model loaded, by its box's
  hull on the screen (`Assets::prop_pick_holds`; a door by its model's triangles), not by its picture's pixels: what a
  wide crown leaves empty inside its box still marks it. A house's windows outside follow its lights inside as the
  hero last saw them (`WorldState.maps.lit_inside`, noted every frame on a map lit *Indoors*), on every floor of it the
  hero has been on (since 2026-12-13: the insides its door's map leads to and theirs in turn, `WorldState.maps.inside_ways`
  noted on entering, `Game::floors_of`), and lamps whose state follows the clock by their hours
  (`WorldState.maps.lit_hours`, followed outside once an in-game minute, `Game::windows_follow_the_hour`). Still not
  covered: a floor the hero has never been on counts for nothing (its lamps aren't known without loading its map),
  scenery with a light (a wall torch placed as scenery) can't be put out and keeps a house lit, and the lights of
  characters and items inside don't count. No event or script changes a prop on a map that isn't loaded (`set_state`
  and the prop actions find their target on the current map, where the note is taken every frame), so nothing put
  out or lit elsewhere is missed. A click on the face of a wall standing whole means the floor at its
  foot in front (`Game::floor_seen`), whatever room lies behind it: checked on 2026-12-12 for the stamped plans'
  side rooms (`plan_apothecary_b` from its east room, `plan_manor_b`'s north-west bedroom from the hall and the
  dining room), the clicks there named the floor before the wall, which was walked to or, in `plan_apothecary_b`,
  is a strip behind the herb rack and the alchemy table that the hero (24 x 16 px) can't walk into, by clicks or keys
  (the starter plan's furniture: content); a tall prop or a door drawn over the floor behind it (the manor's hearth, a bedroom door) is what a
  click there picks.

Never checked (not checked since 0.36.0 unless said). (The list of checks by hand, `Documentation/dev/hand-tests.md`, was gone through by the
maintainer for 0.43.0 and removed on 2026-12-21.)
- a real Windows machine with a graphics card: the game and the editor ran under Wine (on Wine's
  Vulkan, 2026-12-09), in CI's build and test jobs, and from 0.36.2's release pull request until
  0.42.0 as packaged on a Windows runner's WARP (DirectX 12; that job left with DirectX 12 in 0.42.0:
  the Windows game draws with Vulkan only and is run under Proton by hand) and on a Mac runner's
  paravirtual Metal (`package-smoke.sh`); no kept picture was compared on Metal or on Windows (those
  CI jobs have no adapter that may draw and skip them); exports for Windows and macOS from the Publishing page, an
  exported `.app` run on a Mac, the Windows message boxes (a refused project, a missing graphics
  driver), file dialogs, `create_project`'s paths and the CJK font search on Windows and macOS;
- sound by ear: every check ran muted or into a null device
  (loop regions, the animation stage's sounds, the game stopping with its Play tab are known from
  `status` counts);
- torn-off windows with a real mouse across two monitors, under Wayland, on macOS or Windows
  (scripts drive one pointer in the main window; only testing by hand reaches these); a drag that
  begins in a torn-off window;
- the Generate art page with a real Meshy job (key, balance, Meshy's progress; agents'
  `generate_art` ran real jobs in 0.36.1) and the figure-sheet job;
- a real user's existing library, filled by an editor before 0.41.0, offered the starter pack whole
  (on a scratch library made the old way: 2026-12-15);
- since 0.36.1: the items on the ground and their frame times on Windows and macOS (in a release
  build on Linux, 2026-12-06: 80 different items on the village's square drawn as their lying
  models; the first second there made 141 poses instead of 62, its slowest frame 189 to 276 ms
  against 189 to 200 ms without them; then 60 fps, a frame's drawing 1.2 to 1.4 ms against 1.5 ms,
  the slowest frame of ten seconds 17.4 ms against 18.6 to 20.8 ms);
- since 0.36.2: the loading report and the baselines on the test Mac; `mcp_build` driven by a
  model that knows nothing of the project; the user's own pass over the ten tasks (§5);
- since 0.37: real windows taller than 1011 pixels (1440p and 2160p were seen on lavapipe only);
- since 0.41: the interiors' frame times on a software renderer, and a frame time of the *Indoors* light against the sun's before it (none was
  recorded: about 1 ms a frame on the card) (the figures' frame times on a software renderer were measured on 2026-12-15, *Known gaps*);
- since 0.39: the scene (its shadow map, MSAA, the lamps in its shader, live poses) never ran on
  a Mac: the macOS package job runs on release pull requests only, and the test Mac was not used.
  (It ran on the Windows binaries under Wine, on Wine's Vulkan, and on lavapipe on 2026-12-09:
  below. DirectX 12, never checked, is gone since 0.42.0.)
- since 0.42.0: a Windows machine without a Vulkan driver (the message box was read in the code, not
  seen), and the Windows game under Proton (the user's);

Checked on 2026-12-09 (the runs *Never run on the 3D scene* named, `feature/weak-spots-runs`; release
builds of `develop` at the low-poly kit, on the RTX 4060 desktop, scratch homes, settings and
libraries; the pictures and logs are not tracked):
- **The web game** ran too (title, creator, the village by day and at night); it left in 0.41, and
  its numbers are in this file's history (`git show 698a41b8:Documentation/architecture.md`).
- **Lavapipe** (the container of `scripts/perf/measure.Dockerfile`; mount the binaries at a path
  of their own, `-v target/release:/b:ro`: the same path as on the host did not show the folder inside
  the container): the numbers above; the editor's kept pictures (`snapshots`, `mapview::ui_tests::
  the_canvas_*`, `dialogpreview`: 5 tests, the worst `screen_items` 0.580 % of 1.0 % allowed, `map_house`
  0.288 % of 0.5 %) and the engine's `headless::the_example_draws_without_a_window` (`house.png`
  0.078 % of 0.5 %, the minimap 2.263 % of 5 %) all pass with `RUSTPG_ALLOW_SOFTWARE=1
  RUSTPG_GPU_TESTS=1`.
- **Windows binaries under Wine 11.23** (cross-built in a throwaway `debian:trixie` container with
  `gcc-mingw-w64-x86-64`, the host's 1.100.1 toolchain mounted read only and the crates vendored with
  `cargo vendor`, so the container needs no network but for `apt`; release, 5 min 32 s; a scratch
  `WINEPREFIX` made with `WINEDLLOVERRIDES="mscoree,mshtml="`, without it `wineboot` waited on its
  Mono prompt for six minutes): `scripts/ci/package-smoke.sh` with wrapper scripts that start the
  exes passes all ten checks (the game's title, a clean exit, a map and its picture; the editor's
  agent server and its off screen picture of the village, its window opening the village, a clean
  exit). wgpu took Wine's Vulkan on the NVIDIA card, not DirectX 12 (`[gfx] NVIDIA GeForce RTX 4060
  (Vulkan, DiscreteGpu …)`), so DirectX 12 is still unchecked. The village square at night drew its
  lit windows and lamps; frames 1.3 ms at the title and 4.6 ms in the village at night (through
  XWayland), the first frame 430 ms, the game made in 836 ms.
- **The exports of the Publishing page**, run: the Linux folder's game and the AppImage (also
  without `--appimage-extract-and-run`) reach the title and the village in 0.57 to 0.59 s, the Windows
  export under Wine in 0.89 s (the exports: Linux 461.2 MB, Windows 458.8 MB, AppImage 302.7 MB). The macOS export is refused
  before it starts, in a sentence that names the missing `rustpg-game-macos` and where it goes (the
  pre-flight's `stop`), as designed without a Mac runner; no macOS app was made or run.
- **Props that exist only in the starter library** (the ice block, the small and the round cactus,
  the candle ledge, the frozen bush, the snowman, the snowy rock, the desert rock, bog mushrooms, the
  swamp log and stump, a skull pile, an animal skull, rubble, the wall lantern, the small and the tall
  snowy pine, dune grass, tumbleweed, reeds, lily pads, the broken, the stone and the sandstone pillar,
  a cobweb, the dead tree, the snow drift: 27 of them) in a project made with `project new`, added
  through the Library tab's words, placed with `map.place`, the map's lighting set to *Outdoor*
  (`map.settings /lighting/mode Outdoor`) and the calendar plugin added (a project made with
  `project new` has neither, so it stays bright at every hour): all 27 draw, by day and at 23:00,
  at 0.6 to 0.7 ms a frame. At night the wall lantern lights its patch of grass; the candle ledge's
  three candles stayed grey and unlit (its model had no flames at all): fixed afterwards
  (`candle_flames.py`, the glow rule in `mark_glow.py`, a light of its own).
- Model sheets of the troll, the ogre and the cow (`model_sheet`, release, GPU): all three load and
  play walk, idle, attack and hurt. None of them stands on a map of the example, so they were not
  seen in a running game.

Checked on 2026-12-06 (never checked before): the agent server without a window on a machine whose
only Vulkan device is lavapipe, without `RUSTPG_ALLOW_SOFTWARE` (an Arch Linux container):
`editor_state` says `Pictures: none` and names the software renderer, `screenshot_map` and
`screenshot_editor` say why they can't, every other tool of `mcp_smoke` answers; the see-through
cover on every map of the example (the hero walked a few steps each way on each: on 12 of the 23
`cover=` went above 0; on 8 of them the picture shows what faded in front of him, a stool, a sack,
a chair, a crate, a grindstone, nothing faded that shouldn't; on the other 11 nothing stood in
front of where he walked; the forest, the wayside, the mill and the mine again at noon, `cover=`
naming what faded, a picture in photo mode with the hero and one with him hidden: the forest's two
pines in front of him fade, which at 35 % over the grass reads as gone, and the mine's walk had
reached the forest's same pines; the mill's bed and candle stand fade over him; the mill's flour
sacks and, in the first walk, a wayside fence section faded beside him, not over him, *Known
gaps*); a long fight's clock, rain and
hunger (a play test, `long_fight`: forty rounds are four minutes, the rain's half again for the
crops, one day's hunger).
