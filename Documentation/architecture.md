# R(ust)PG architecture

How the engine, its platform layer, the game runner and the editor fit together, for people and coding agents who
change the code: the technology (§1), the data (§2), how things are drawn, heard and read from the keyboard (§3), the
running game (§4), the editor and its agent server (§5), the file formats and their rules (§6), the tools that check a
change (§7), and what to watch for, what was decided and what is known not to work (§8).

Other documents hold the rest: [CLAUDE.md](../CLAUDE.md) and [AGENTS.md](../AGENTS.md) the working rules,
[dev/workspace-map.md](dev/workspace-map.md) what every module holds, [dev/measurements.md](dev/measurements.md) the
numbers measured, the [Creator's Manual](manual/README.md) what creators and players see, [CHANGELOG.md](../CHANGELOG.md)
what each release changed. How something came to be is in git history. A test (`the_architecture_names_real_things` in
`crates/editor-core/tests/content.rs`) fails when this document names a file, a type or a function that is gone.

## 1. Technology

A Cargo workspace. Each crate knows only those above it in this table (`crates/checkout` stands alone, for whoever opens
the example):

| Crate | Lines of Rust | Is |
|---|---|---|
| `crates/gfx` | 7,300 | the platform layer: the graphics device, drawing, textures, text, input, the window, sound. It knows nothing of a game |
| `crates/engine` | 153,000 | what the game and the editor share: definitions, maps, saves, events, scripts, the SRD rules, `render/`, `runtime/` |
| `crates/content` | 5,100 | what is done to a project from outside a game: asset library, packs, unused assets, exports, signing |
| `crates/packaging` | 500 | makes AppImage and Flatpak bundles |
| `crates/game` | 1,400 | the game program (`rustpg-game`): command line, window, the autoplay (`RUSTPG_AUTOPLAY`) |
| `crates/editor-core` | 49,000 | the editor without a UI: the open project, commands, the undo history, the field schema, the agent server |
| `crates/studio` | 51,000 | the editor's window (package and program `rustpg-editor`): tabs, forms, map view, the game in a tab |
| `crates/xtask` | 800 | the repository's tasks: `cargo xtask check-version`, `check-branch`, `fill-example`, `release-notes`, `cargo xtask-dist` |
| `crates/checkout`, `crates/checkout-filled` | 400 | puts the example's files that git keeps in the starter library in place (§5); the second does it for tests |

The engine stays one crate: a one-line change to it builds the whole workspace in 17 s, and a split would save under a
third of that while every item shared by the halves had to become public. Inside it the layers are kept by hand: files,
threads and paths (`sys`, `threads`, `paths`, `perf`) lie below the data and the rules (`defs`, `map`, `project`, `state`,
`events`, `script`, `srd`), those below `render`, and all below `runtime`. `render` draws what it is told and asks
nothing of a running game; `crates/content` uses neither `render` nor `runtime`.

Rust 2021; the toolchain is pinned in `rust-toolchain.toml` (1.100), and clippy passes with `-D warnings`. The libraries:

- **Platform layer:** wgpu 30 and winit 0.30, the versions egui's renderer uses, so that the editor can hand its device
  to the engine; fontdue 0.9 (glyphs), glam 0.34 with `scalar-math` (the vertex layout needs an unaligned `Vec4`),
  bytemuck, image 0.25 (PNG, JPEG), quad-rand 0.2 (random numbers), kira 0.12 (sound, without its default features),
  pollster. The shapes, text, camera and colour code is macroquad's (`crates/gfx/LICENSE-macroquad-MIT`), and the drawing
  functions keep macroquad's names.
- **Engine:** rhai 1.27 (scripts), serde with ron 0.12 (every text format), postcard and lz4_flex (the binary part of a
  map), png 0.18, lewton 0.10 (Ogg Vorbis), gltf 1 (3D models), ttf-parser 0.25 (which characters a font has), libm. With
  the feature `schema`, which the editor turns on, also schemars and serde_json (§5, *The field schema*).
- **Content:** zip 9. **Editor core:** rmcp 3, tokio and axum 0.8 (the agent server), ureq 3 with rustls (downloads, Meshy).
- **Editor window:** eframe and egui 0.38, egui_dock 0.23 (tabs), rfd 0.18 (file dialogs); egui_kittest 0.38 in its tests.
- **Packaging:** backhand (the AppImage's file system).

**Targets:** Linux (AppImage, Flatpak), Windows (cross-built with MinGW) and macOS (a universal app, signed ad hoc).
There is no web game: every feature touching the graphics card or threads would need a second, reduced path. Linux
release binaries need glibc 2.34 or later, although they are built on newer systems: `glibc_compat.rs` replaces the
math functions later glibc versions re-versioned, and `cargo xtask-dist` refuses a binary that needs more than 2.35.

**Build profiles** (`Cargo.toml`): `dev` compiles the workspace at opt-level 1 and the dependencies at 2, so a debug
build plays at full speed and the tests run quickly. `release` uses thin LTO and one codegen unit; it does not abort on a
panic, because gfx catches one of the sound device.

**When egui moves to another wgpu.** wgpu and winit follow egui; Dependabot brings egui's crates in one pull request. A
new wgpu may refuse a shader, and only when the pipeline is made, not when compiling. So:

1. Raise egui, eframe, egui-wgpu, egui_dock and egui_kittest together, and wgpu and winit to the versions
   `cargo tree -i wgpu` and `-i winit` show, so that `Cargo.lock` holds one of each.
2. Port `crates/gfx` and the studio's calls of `egui_wgpu` (`play.rs`, `thumbs.rs`, `mapview/`, `snapshots.rs`).
3. Run the tests with `RUSTPG_GPU_TESTS=1` on a graphics card and on the software renderer: they make every material and
   compare the kept pictures (§7). A refused shader is mended in its WGSL; the kept pictures are never blessed to get a
   port through.
4. Run clippy for `x86_64-pc-windows-gnu` and the platform jobs of CI (*Run workflow*).
5. If a shader can't be made to pass, close the pull request, add an `ignore` for that egui version to
   `.github/dependabot.yml` with the reason, write it under *Known gaps* (§8), and try again with egui's next release.

## 2. Data model

### Projects

A **project** is a folder: `project.ron` (`ProjectConfig`: the settings), `defs/*.ron` (the definitions), `maps/*.map`,
`textures/`, `materials/`, `models/`, `icons/`, `sounds/`, `scripts/*.rhai`, `lang/<code>.ron`, `plugins/`, the editor's
notes in `editor/meta.ron`, and `saves/`. A creator sees it as one file, `<name>.rpgproject` (§5, *Project files*).

A **definition** describes a kind of thing: an item, a prop, a character, a spell. Each kind has a list of its own;
`project::DEFS` names the 27 lists. `Project::load` reads them into `Database` (`crates/engine/src/defs/database.rs`), one
`Vec` a kind. Definitions refer to one another by id, a string. `refactor.rs` walks every such reference; the editor's
renames and the library's exports both use that walk. Lookups by id go through an index that checks its answer and falls
back to a search, so an index left stale is slower and never wrong.

### Maps

A **map** (`Map` in `crates/engine/src/map/`) is up to 1024 x 1024 tiles. A tile is 32 world pixels; the *world pixel* is
the unit of all positions and sizes, and says nothing about the screen (§4, *The view*). A map holds:

- the **ground** (`ground.rs`): one byte for each cell of 8 x 8 pixels, naming a **material** (`MaterialDef`: how it
  looks, whether one can walk on it), in chunks of 32 x 32 tiles;
- **decorations** (`decor.rs`): scenery, props that only stand there, each a small record without a number;
- **entities** (`EntityInstance`): the placed props, characters and items that do something, each with a number (`uid`)
  that saves refer to and that therefore never changes;
- **zones** (rectangles or the ellipses in them, `Zone`): doors to other maps, spawners, triggers, regions;
- a collision layer that overrides single tiles, the ways to neighbouring maps, triggers, and settings: light, weather,
  wind, music.

The simulation is flat: every rule works on the tiles and hitboxes seen from above. Hitboxes collide with the cells under
them; route planning treats a tile as blocked when half its cells are (`MaterialTable`).

**Props** (`PropDef`) are the richest kind. What to know of them:

- *Hitbox and drawing.* A prop is drawn from a 3D model (`PropDef::model`, its height in `ModelDef::height`), as a box with
  a picture on each face (`PropDef::block`: wall pieces, counters), as a building (`BuildingShape`), or from a picture that
  stands upright. Only a state without a model names a texture. Where a prop's hitbox lies depends on how it is turned
  (`DecorLook::rect_at`).
- *Turning.* A placed prop faces one of four ways and may add −44 to 45 degrees (`EntityInstance::angle`, a decoration's
  `angle`). Only props for which `PropDef::turns_freely` holds take the extra angle: not buildings, doors or anything tied to
  the grid. Movement tests the turned box itself, picking and drawing order its bounds, route planning the tiles it covers
  (`grid::Turned`).
- *States.* A prop has named states (open, shut, lit), each with a look of its own. A state with `hours` shows itself at
  those hours of the day (`runtime/hours.rs`) unless an event chose another; saves then keep the chosen one.
- *Things on things.* A prop whose model hangs in the air (wares on a counter, a window on a wall) belongs to what stands
  under the middle of its hitbox. That is worked out each frame (`Game::supports`) and stored nowhere.

**Decks** (`decks.rs`) are props one walks on: bridges, piers, a ship. They raise only the drawing. Collision, routes and
fights stay on the flat tiles, and a deck over water needs its tiles marked *Walkable*.

**Why the map is flat.** Walkable height was studied and turned down: height for each cell brings bridges with two
levels, cuts round the hero and another picking into every system. Dramatic land is scenery round a flat map instead:
chasms, cliff pieces along a line, bridges and ships as decks.

### Save games

A save is `WorldState` (`state.rs`, `state/parts.rs`) as RON in `saves/<slot>.ron`. What the player can change lives there
and nowhere else. It has a part for each side of the adventure:

| Part | Struct | Holds |
|---|---|---|
| `place` | `Place` | the map, the hero's feet and facing, the music a script chose |
| `clock` | `Clock` | hour, day, the last dawn, the play time |
| `hero` | `CharacterState` | what the hero has as every party member has it (below) |
| `person` | `HeroPerson` | what only the hero has: name, race, background, look, scores, proficiencies, feats |
| `party` | `PartyState` | the members, the leader, the formation, the dead and the waiting, level-ups, the purse, the stores (bags on no map) |
| `story` | `Story` | flags, variables, timers, triggers that fired, quests, standing with factions, the dialog log |
| `travel` | `TravelState` | known places, the journey, vehicles |
| `maps` | `MapsState` | by map: changed entities, containers, shops, dropped things, corpses, spawners, fog, weather |
| `dice` | `DiceLog` | the rolls |
| `on_screen` | `OnScreen` | pictures, tints and HUD elements that events put there |

`version` and `saved_at` stand beside them; `asks` and `speaking` are of the moment and not saved. A new field goes into the
part it belongs to, with a default; only `place` has none.

`CharacterState` (`character.rs`) is one struct for the hero and for each member (`Companion::sheet`): classes, experience,
hit points, spells, resources, conditions, diseases, food and water, bag and gear. A field both have goes there. A rule
takes a character, never "the hero or else". Some things stay different on purpose: the hero's scores, race and
proficiencies are fields of `HeroPerson`, while a member's come from its definition; the hero's death for good ends the
game; and scripts call the hero `"player"`.

### Settings

What belongs to the player and not to an adventure (`settings.rs`: key bindings, volumes, graphics, text) is kept for each
user and game in `~/.config/rustpg/<game>/settings.ron`, with the achievements beside it. `RUSTPG_SETTINGS_DIR` puts it
elsewhere.

### Asset library

The editor's **asset library** (`crates/content/src/library.rs`) is a project folder without maps, at
`~/.local/share/rustpg/library` (`RUSTPG_LIBRARY` for another). Sending an asset there or taking one into a project copies a
`Bundle`: the definition, everything it refers to, its files, the script functions it calls and its translations.

The **starter library** is what the editor comes with: the committed folder `assets/starter_library/`, published by a release
as a pack. `crates/editor-core/src/starter.rs` finds it. A new library is filled with it once; after that nothing enters a
library by itself. A newer starter arrives as an update the creator looks at asset by asset (`starter_update.rs`).
`assets/starter_history.ron` holds the fingerprint of every version shipped, so an untouched asset is replaced, an edited one
asked about, and a missing file brought back.

### Packs

A **pack** (`.rpgpack`, `crates/content/src/packs.rs`) is the one format shared work travels in: a zip with `pack.ron`
(`PackManifest`: id, title, author, version, licence, needs), `assets/`, `plugins/`, `previews/` and an optional
`history.ron`. A plugin shared alone and the starter library are packs too, so there is one way to look at, install, update
and credit anything. The file itself says whether it is a pack, not its name.

A **source** offers packs: a web address or a folder with an `index.ron` (`SourceIndex`: each pack's size and SHA-256). It
needs no account and no server of ours. The editor's own source is the release folder of its version, not the latest, so
the starter it offers fits it (`packs::official_source`).

Installing backs up what it touches (`packs::backup_touched`) and works on a copy of the library on a thread
(`packjob.rs`). A project notes where its assets came from in `editor/meta.ron` (`AssetMeta::origin`), so the Publishing page
can credit a pack after the library is gone. Updating a project from the library is one step of the history and deletes
nothing.

### Visual scripts

A **visual script** (`VisualScript`, `visual.rs`) is one Rhai function drawn as nodes and links. The nodes come from the table
of script functions. `function_code` writes it as Rhai into `scripts/visual_scripts.rhai` whenever the definitions are saved,
and the game runs only that; there is no way back from Rhai to nodes.

### Unused assets and exports

`crates/content/src/unused.rs` finds models, textures, sounds, materials and fonts nothing uses. It reads every
definition list, map and script as text and looks for the ids. That covers new fields without a walker of its own, at the
price that a word in a script counts as a use. Exports leave the unused out, and the editor's clean-up deletes them after a
backup.

An **exported game** (`release.rs`) is the runner program with the project as `data.pack` (`crates/engine/src/pack.rs`: an
index and the files, scrambled against casual eyes, not protected). `paths::bundled_root` mounts it in `sys`: files under
the data folder are read from the pack, so the rest of the engine doesn't know whether a game is packed. **Every read of a
project's file goes through `sys`** for that reason.

### The SRD rules

The rules follow the System Reference Document 5.2.1. The arithmetic is in `crates/engine/src/srd/` (dice, checks, attacks,
equipment, conditions, encounters), without a game; `runtime/` applies it. Their vocabulary:

- **Who.** `Who` names a creature in play: the hero or an entity by its number. Rules ask the game by it: `Game::who_hp`,
  `who_classes`, `who_traits`, `effects_of`. Members' hit points stand on their saved sheet, everyone else's on the entity
  (`RtEntity::own_hp`); `runtime/hitpoints.rs` is the only place that knows.
- **Stat blocks** (`StatBlock`, `srd/statblock.rs`) are a non-player character's only fighting numbers. A character marked as
  a combatant without one fights as the SRD's commoner. A party member with a class gets its block from class, level and
  gear (`member_block`). The common NPCs' blocks are built in (`srd/npcs.ron`); monsters are assets of the library.
- **Classes, races, backgrounds, feats** (`classes.rs`, `races.rs`, `backgrounds.rs`, `feats.rs`) are definitions. What they
  do is said in one vocabulary, `FeatureEffect`, which magic items use too. `ClassTraits` adds up all effects in force for a
  character, and the runtime reads it wherever a number depends on them. To give a new class or item an ability, use an
  effect that exists; a new effect is read where its rule acts.
- **Several classes:** `CharacterState::class` is the first, `more_classes` the later ones with their levels. Ask through
  `who_classes`, never for "the class".
- **Level-ups** with choices wait in `PartyState::levelups` until no fight, event or dialog runs.
- **Spells** (`skills.rs`, `SpellDef`) are the SRD's fields and a list of `SpellPart`s that say what happens.
  `runtime/spells.rs` decides who can cast what, `runtime/turns/casting.rs` carries it out in a fight and outside. Using a
  magic item or a potion builds a spell of the moment and goes the same way.
- **Conditions** (`srd/conditions.rs`): a `ConditionSpec` says what to apply, an `ActiveCondition` is one in force, with its
  source and who gave it. A spell's lasting effects are active conditions too (`Buff`), so ending a concentration removes
  them everywhere. `conditions::rules` adds up what a list of them does.
- **How long something lasts.** Six seconds are a round. In a fight an effect of a round ends at the start or the end of the
  turn of the one who did it, or of the one who has it: `LastsUntil` says which, and `Game::rounds_run` counts. When hours
  pass (rest, travel, a script), `Game::pass_hours` runs down everything that lasts.
- **After a failed save** an `Aftermath` (`srd/statblock.rs`) says what follows and what ends it: repeated saves, escapes,
  damage each turn, the end of the one who did it.
- **Hit point maximums** are worked out from class, level and Constitution. What takes from them (`MaxHpLoss`) is handled in
  `runtime/max_hp.rs`.
- **Diseases** (`diseases.rs`, the SRD's magical contagions) run by dawns and long rests. **Curses** are conditions whose
  source begins with `curse:`.
- **Money** is counted in copper pieces (`cp`); which items are coins says `ItemDef::coin_cp`.
- **Gods and alignment** (`gods.rs`, `alignment.rs`) change no rule by themselves; events and scripts ask for them.

The SRD's licence asks for its attribution: `srd::ATTRIBUTION` goes into every export and onto the Credits page.

### Translations

English texts are the keys (`lang.rs`). `lang/<code>.ron` holds `texts` (what the creator wrote) and `ui` (the engine's own
words). When the language changes the game takes a translated copy of the `Database`. The engine's words come translated in
`crates/engine/lang/`; a test fails until every language has a new one.

Data, rules and scripts count in feet and pounds. What the player reads goes through `lang::feet`, `lang::pounds` and
`lang::miles`, which write metric units in every language but English, as the SRD's translations do.

## 3. The platform layer (`crates/gfx`)

The engine draws, plays sound and reads input through `crates/gfx`. Its functions have the names of macroquad, the library the
engine was first written for (`draw_rectangle`, `draw_texture_ex`, `set_camera`, `is_key_pressed`, `get_time`); beneath them
are wgpu, winit and kira. The crate exists so that a game can be drawn anywhere: in a window of its own, in a tab of the
editor on the editor's device, or into a picture without a window.

**The context** (`lib.rs`). What the functions work on is one `Context` in a thread-local: the device, the list of what to
draw, the current screen, the current input, cameras, fonts, the clock. Three ways lead to one: the window makes it,
`gfx::init` takes a device made elsewhere (the editor's), and `gfx::init_headless` makes a device without a window (tests,
tools). Because it is a thread-local, **only the thread that has the context can make textures**; `get_context` panics
on any other.

**The device** (`gpu.rs`). Vulkan on Linux and Windows, Metal on macOS, nothing else (`gpu::backends`). The Windows game is
tested under Proton, which runs its Vulkan path, so the backend tested is the one players get; an OpenGL fallback would be
the slow software path. The device is asked for `Limits::downlevel_defaults` and storage buffers in vertex shaders, which
every such driver has; `gpu::lacks` names what is missing. A software renderer is refused unless `RUSTPG_ALLOW_SOFTWARE=1`.
`RUSTPG_GFX_INFO=1` prints the card and its limits.

**Screens.** Everything is drawn into a picture, a `Screen` (`texture.rs`); the window copies its screen onto the surface
after each frame. `gfx::with_screen(screen, input, f)` makes another screen and another input current while `f` runs: what
`f` draws lands in that picture, and the key functions answer from that input. That is how the editor shows a running game,
its map views and its previews, and how several games live in one process.

**A frame.** `begin_frame` moves the clock and clears; drawing functions add triangles to a list (`batch.rs`); `end_frame`
sends the list to the card and ends the frame's input. A new draw call starts when the texture, material, clip or target
changes. Each call keeps the projection it was made under, so changing the camera costs nothing; the isometric view changes
it for every upright thing. Reading a texture back sends the list first. `frame_stats` tells calls and time, and the game's
`status` prints them.

**Conventions.** Projections are written in OpenGL's clip space and converted when sent. Render targets are upside down, and
`get_screen_data` gives the bottom row first, because the code written for macroquad expects both; `Image::export_png` turns
the picture over. Colours are plain 8-bit values without sRGB conversion.

**Materials** (`material.rs`) are shaders in WGSL (`crates/engine/src/render/shaders/`). `load_material` writes the
declarations of uniforms and textures in front of the source from what the material declares, so the two can't disagree.
`check_material` validates a shader without a device, in tests.

**The 3D scene** (`scene.rs`) is a second way of drawing, used only by `render/scene3d/` (§4): meshes that stay on the card,
drawn as instances with a depth buffer, smoothing, a shadow map, and skinned by bones in a storage buffer. Its `Kind`s are
the ways something reaches the picture: solid, an upright card, see-through, the ground, a lit pane, a glow, an outline.
`gfx::scene::prepare` makes its pipelines on threads ahead of the first frame, for making one takes a cold driver up to
half a second.

**The window** (`window.rs`). A program is a future that ends each turn of its loop with `next_frame().await`;
`gfx::window::run` opens the window and polls it once a frame, `run_headless` polls it without a window. On Linux the window
is an X11 one, also under Wayland: a Wayland compositor gives a covered window no frames, and a scripted run behind other
windows would stand still. `RUSTPG_WAYLAND=1` asks for Wayland, `RUSTPG_VSYNC=0` doesn't wait for the display, and
`RUSTPG_OFFSCREEN=WxH` runs the game or the editor without any window.

**The end.** `gfx::close` destroys the device while the process is still whole, after the program has dropped its textures
and the engine what it keeps between frames (`release_graphics`). Left to the process's exit, the NVIDIA driver was
sometimes still compiling a pipeline on a thread of its own and crashed.

**Text** (`text.rs`) draws glyphs from an atlas. The engine's text layer lies above it (§8, *Text*). **Sound** (`audio.rs`) is
decoded whole or streamed from the file's bytes, played once or looped at a volume; it knows no pitch and no pan. A device
that can't be opened means silence. **Input** (`input.rs`) is an `Input` fed with events and read through functions. The
engine is played with mouse and keyboard only; a finger counts as the left button. **Time** (`time.rs`):
`set_fixed_step` (`RUSTPG_FIXED_STEP`) makes every frame take the same time, so that two runs draw the same frames.

## 4. The runtime (`crates/engine/src/runtime/`)

`Game` (`mod.rs`) is a running game. It owns the project, the loaded art and sounds (`Assets`, `Audio`), the adventure
(`world: WorldState`, everything that is saved), the current map (`loaded: Loaded`: the map, its entities, what can be walked
on) and, for each system, one struct with what that system keeps between frames (`events`, `party`, `fight`, `turns`,
`windows`, `mouse`…). Each struct is defined in its system's file. A new timer or cache goes into its system's struct, not
into `Game`. A `Game` has no window: it draws on the current screen and reads the current input (§3), so the runner, the
editor's Play tab and the tests all run the same one.

**Entities.** What stands on the current map (characters, props, items on the ground) is a list of `RtEntity`: what it is,
its uid, its `Body` (position, facing, hitbox, speed), its state. Parts only some have are `Rare<T>`: `fighter`, `routine`,
`person`, `prop`, `lying`. Reading a part that isn't there gives its defaults, writing makes it; a loop that writes to
everybody each frame asks `Rare::get_mut` first. **An index into the list is valid within a frame only. Anything kept
longer stores the uid.** `persist(i)` writes an entity's state into the world. The uids:

| From | Whose |
|---|---|
| small numbers | things placed in the editor |
| `1 << 30` | characters that spawned in play |
| `0x5000_0000` | party members |
| `0x5400_0000` | summoned creatures |
| `0x5800_0000` | visitors: characters whose schedule brings them from another map |
| `0x5A00_0000` | characters waiting to be taken into the party again |
| `0x5C00_0000` | furniture the player placed |
| `0x5E00_0000` | corpses |
| `0x6000_0000` | dropped items |

The hero is the entity with `HERO_UID`, the largest number. It stands apart in the list (`Entities`, `runtime/who.rs`): a loop over
`loaded.entities` sees everybody else, and asking by `Who` finds the hero as anyone. A corpse is an entity of its own with its loot as a container,
not the dead character kept, since a spawned character's uid is used again.

### A game's own

`lang::tr`, `keys::act_pressed`, `dice::die` and the drawing functions take no game: they use what is in place on the
thread. What belongs to one game is kept in it (`Own` in `runtime/look.rs`) and put in place while it runs: its skin, fonts,
language and units, contrast and text size, key bindings, dice, the swing of its figures' cloth, its 3D scene, the messages it
said. **Every public function of `Game` that draws, says a text, asks for a key or rolls dice begins with
`let _in = self.put_in_place();`**; the guard takes it all out again at the end. Code outside `Game` that needs a game's own,
such as a test, holds that guard itself. So several games run in one process, each with its own language and dice.

Outside a game's turn the thread's defaults hold: English, the built-in look, the default keys. `Game::seed` seeds a game's
random numbers; a game starts from the dice its thread has, so `RUSTPG_SEED` holds for it.

### What a new game, a load and a map change clear

`WorldState` is saved, and `Loaded` is made anew by every map entered. Everything else in `Game` is kept between frames and
saved nowhere, so whoever changes the game or the map has to clear it. A new game goes through `reset_world`, a load through
`load_game`; both call `forget_game_left` (`saves.rs`: nothing of the game left may touch the other one) and then, like a map
change, `enter_map_now` (`entermap.rs`). That one clears less, because the same game goes on. There is no single list in
code: each of the three clears in the order its own work needs. **C** cleared, **–** kept, *(m)* cleared a moment later by
entering the map. `runtime/changes_tests.rs` pins the rows a test can see.

| State (field of `Game`) | new | load | map | Why |
|---|---|---|---|---|
| `world` | C | C | – | the adventure; a load's is the save's |
| `loaded` | C *(m)* | C *(m)* | C | the hero's entity stays, its walk, emote and fighting timers end |
| `events`: running, queued, common, side | C | C | – | a scene goes on on the next map |
| `events.routes` | C | C | C | move routes belong to the map |
| `events.zones_inside` | C *(m)* | C *(m)* | C | the map's zones |
| `events.put_in`, `passed` | C | C | C | a teleport's arrival, and the zones its events passed, are the map's |
| `cutscene`, `speaking`, `ui` | C | C | – | a scene and what is said go on over the change |
| `quest_watch` | C | C | – | uids and ways of another game |
| `saving.slot` | C | the save's | – | |
| `saving.autosave_pending`, `resuming` | C | set | used | entering a map asks for the autosave |
| `saving.writer`, `waiting` | – | – | – | files on their way to the disk are finished |
| `map_change.cache` | C | C | – | the maps kept hold the game's state |
| `roadside` | C | C | – | an encounter's battle map is a map change |
| `fight`, `turns` | C | C | C, wound down | leaving a map ends the fight with all its end does |
| `turns.dying` | C | C | C, settled | who lies at 0 HP outside a fight is stable on the next map |
| `combat` | C | C | – | who sneaks sneaks on through a door |
| `resolving` | C | C | – | the mode chosen for the next spell |
| `skills` | C | C | – | a spell's light is carried along |
| `skills.npc_concentration` | C | C | C | by uids of the map |
| `areas` | C | C | C, ended | lasting areas give back the tiles they changed |
| `battle` | C | C | – | the fight's music fades by itself; `peace`, the track before it, stays |
| `item_use`, `gathering`, `moves` | C | C | – | of the moment |
| `game_over` | C | C | – | |
| `dev.record` | C | C | – | what events did (the editor's Play tab only); its clock and numbers go on |
| `party` | C | C | walking alone | the party goes on, and arrives whole |
| `chasms` | C | C | the leap | its goal is a tile of the map |
| `furniture` | C | C | the seat | |
| `locks` | C | C | C | by uids of the map; `jams` name their map and stay |
| `pockets` | C *(m)* | C *(m)* | C | who caught the hero's hand is on guard until the map is left |
| `trap_look`, `spawning` | – | C *(m)* | C *(m)* | the spawners are the map's |
| `npc_doors` | C | C | C, closed | |
| `windows` | C | C | the picture | |
| `inv` | C | C | the container | its uid is another thing's on the next map |
| `shop`, `crafting` | C | C | C | a merchant's or a bench's uid |
| `journal`, `worldmap`, `bar` | C | C | – | |
| `hud.hidden` | C | C | – | an event hides it for a journey over maps |
| `mouse.order` | C | C | C | a walk to a tile of the map |
| `cam`, `effects` | C | C | C | |
| `shown`, `juice` | C | C | the numbers | they stand where the map was hit |
| `seen` | C | C | – | looked at anew |
| `menu`, `creator`, `your_party` | – | – | – | they start the other game and close themselves |
| `ach` | – | – | – | the player's, not a game's |
| the rest: `project`, `assets`, `audio`, `scripts`, `settings`, `factions`, `hooks`, `plugins`, `other_maps`, `view`, `own`… | – | – | – | the project's, the player's or the program's |

New state that isn't saved gets its line here and its clearing in `forget_game_left`, in `enter_map_now` or in both.

### Messages

The game never panics on bad data: it says so and carries on. `say!(Events, "…")` (`crates/engine/src/say.rs`) prints the
line and keeps it with its kind, the play time and its place (map, thing, script function). Each game has its own list, of 400
lines at most, and a line said again shortly after is counted, not kept twice. A thread that may say something is started with
`say::carried`, so its lines reach the list of whoever asked.

The runner writes everything said into `log.txt` beside the saves (`RUSTPG_LOG` moves or stops it). The editor opens no log: its
own lines go to the terminal, a game's to the Play tab's *Messages*. Answers are no messages and stay prints: `status`,
`[autoplay]`, `[perf]`, a script's `print`.

### The record of what events did

`runtime/record.rs`, asked for by the Play tab alone (`Game::record_events`; `Dev::record` is `None` in every other game, and nothing is counted or kept
then). `ActionRunner` tells its host when an action begins and when it is done; between the two the record compares the world with how it was (`Seen`: flags,
variables, quests, bags, coins, the map's things), so a change is found whatever made it: *Set flag*, a script function, a quest's reward. Each event has a number, carried by its
actions in `ActionCtx::event`; actions queued without one get it when their first begins. What changes between two actions belongs to no event, but for
the answer an action waited for. The newest 200 events are kept, 100 actions of each. `runtime/overlays.rs` draws the Play tab's zones, hitboxes, use spots, ways and senses.

### Frame

`Game::frame` is one `step` and one `draw`. A step runs `update(dt)`, with `dt` the frame's time, at most 50 ms: a slow frame
slows the game rather than letting a walker jump. During a cut-scene a longer frame is played as up to four steps
(`frame_steps`), so that a scene keeps real time. The Play tab calls `step` and `draw` itself, for its speeds.

`update` works in this order:

1. Summoned creatures that vanished leave the list, the hour's prop states follow, the occupancy grid is made again (which
   tiles are taken). While the screen is held black for the next map nothing after this runs.
2. What goes on beneath every window: sounds, pictures, the camera, captions, rolls, move routes, timers.
3. The **screens** that stop the world (below). The first one open takes the keys, and the update ends there.
4. The clock, falling bodies, corpses, chasms, hunger, upkeep, achievements, traps noticed.
5. Quick save and load, fades, queued events, the autosave, game over, encounters on a journey.
6. The windows of play, each telling the next whether it took the keys or the mouse; then the mouse's own work.
7. The running event, parallel events, quests, what the party waits for, the cut-scene.
8. Unless something froze play (an event, a fade, a window): conditions, then the fight or the walking, every character,
   projectiles, spawners, weather, gathering.

**Time** stands under every window (`Game::time_stands`), except where an event would wait for it for ever. In a fight the
clock stands still too, and each round's end gives the world six seconds.

**Characters** do the first of these that applies: a move an event asked for, their turn in a fight, following the hero,
hunting a foe, their schedule, their activity, a patrol, wandering. A hostile character that notices the party starts a
fight.

**Drawing** goes from back to front: the parallax behind, the ground, what lies flat, then everything standing in depth order
as one 3D scene; marks on the ground, effects, the light, the weather, the grade; the fade, the HUD, and the screens by their
layer.

**The screens are one list** (`runtime/screens.rs`): 27 entries from the topmost down, the order in which they are asked for
the keys and, backwards, drawn. An entry says whether it is open, how it is updated and drawn, and what it holds back
(`Rule`: the world, the running event, messages, the HUD, the keys that open other windows). Everything that asks "is a window
open" reads this list. Seven of them are windows of play (dialog, formation, shop, crafting, journal, skills, inventory),
which are updated in step 6. A window opened by a key opens over no other; two are open only when an event or the game
opens the second. `runtime/screens_tests.rs` pins the order on a real game.

### The view

The world is a square grid seen from an angle (`render/iso.rs`): a tile is a diamond twice as wide as high, and a world point
(x, y) lands at (x − y, (x + y) / 2). The **scale** (screen pixels for a world pixel) follows the window's height up to 1440
lines; a taller window shows up to one and a half times more of the world before things grow again (`iso::normal_scale`). The
player's *View size* and a camera's zoom multiply it. `Game::view` gives an `iso::View` with two kinds of camera:

- the **ground camera** (`Game::camera`) for what lies flat, in world coordinates; its inverse is the mouse's place on the
  ground;
- an **upright camera** for each thing that stands (`View::upright`), so that its drawing code keeps world coordinates.

**Depth** goes by x + y of the feet (`iso::order`); a wide prop is compared with its whole footprint, so that a character
beside a building's side is drawn right.

**What hides the hero.** Walls drawn as blocks are cut down to a stub of 6 pixels where they cover the hero
(`iso::hides`, `Game::block_cuts`, decided once a frame for everybody who asks), with the next piece of the run, so that the
cut ends in a step. Anything else that covers more than 15 % of the hero, a companion or a near foe turns see-through
(`Assets::prop_cover` asks the model's triangles, not its box).

**What can be used** is one rule, `Game::reacts`: characters and items always; a prop when an event, a container, a lock, a
use spot or the like waits for it. The pointer's mark, the right-click and E all ask it. The pointer finds what is drawn under
it (`Game::under`), the one drawn last first.

### Movement

Pixels become tiles through `grid.rs` only (`feet_tile`, `feet_spot`, `line_tiles`). Movement goes through `try_move`, which
tests the ground's cells exactly and other bodies through the **occupancy grid** (`runtime/occupancy.rs`). That grid is made
again each frame; code that moves an entity by more than a tile at once calls `occupy(i)`. A map has two grids of its own,
`Loaded::solid` for walking and `Loaded::shot` for sight and shots.

Routes are found by A* (`path.rs`) with a budget; its answer tells "no way" from "gave up". Everyone who walks by a route
shares `walk_to_tile` (`patrol.rs`): a tile at a time, a new plan when blocked, giving up after a few seconds. Walls thinner
than a tile cut the edge between two tiles for routes; a fight, which goes by whole tiles, closes the tile.

### Fights

A fight (`runtime/turns/`) is `Game::fight`, never saved: saving is refused meanwhile. `start_combat` gathers who is near,
sets them on tiles and rolls the initiative; `Fighter` holds what each keeps for the fight, `Turn` what is left of the current
turn. The hero's side is played through `turns/ui.rs`, everyone else by `turns/ai.rs`, one step at a time
(a shut door between an enemy and the party: `turns/ai_doors.rs`, whose `door_on_way` also says whether a fight begins and goes on; the doors the player opens and shuts: `turns/doors.rs`; who opens doors at all, in fights and outside: `Game::who_opens_doors`).
Whose eyes the screen shows (the darkness with or without darkvision, a blinded one's circle, foes nobody sees, the walls cut away inside) is `Game::eyes` in `turns/eyes.rs`, for
everything that draws; the rules ask `Game::sees` with the one they mean. The dice are in
`srd/combat.rs`, without a game.

**All damage in a fight goes through `combat_damage_parts`**, whatever it comes from (a script, a spell, a burn); outside a
fight `strike_entity` and `hurt_player_by` deal it. There lie resistances, temporary hit points, features that answer, concentration. Members at 0 hit points
fall and roll death saves; others die. A hero or a member who falls outside a fight (`falls_outside_fight`,
`runtime/turns/dying.rs`) starts none: `Turns::dying` keeps their death saves, `update_dying` rolls them a round apart by the
same `death_save`, and a fight that starts meanwhile takes them over.

**Whoever is inside a creature** (`runtime/turns/swallow.rs`): `StatAction::swallow` lays `Buff::Swallowed { mark }` beside the action's conditions, all of
one source, so they end together. `conditions::apart` is true for it as for *Apart*; who asks about two of them asks `Game::parted(from, to)`, which lets the
swallowed one act on its swallower and nothing else through, and `who_dist` answers 0 or a distance beyond every range. `settle_inside` carries them along each frame
and lets out whoever's creature is dead, gone or in another shape, so no way of dying needs to know of it. The figure isn't collected for drawing.

**What is around a creature** (`runtime/turns/auras.rs`): `StatBlock::auras` says when (`AuraWhen`) and does what a `StatAction` says, made by the same
code as an action's area (`action_area_acts`). Nothing of it is kept but whom an aura has touched this turn (`Combat::aura_hit`): which auras are
there, and which tiles they cover, is asked anew each time, so one ends with its creature by itself. `bursts` is called where something dies
(`dies` in a fight, `strike_entity` outside one), before it leaves the order, and by nothing that removes a creature otherwise.

What is *seen* of a blow comes later than what is *decided*: death, log and experience follow the roll at once, while numbers,
sounds and the fall wait for the swing (`runtime/shown.rs`).

**Factions** (`factions.rs`): whether two characters are foes is looked up in a table made at the start (`factions::Table`).
`RtEntity::hostile` is the one flag "hostile to the player", worked out again when a standing changes. A character killed by
the party costs standing with its faction (`Game::kill_costs_standing`), more when one of the faction saw it, unless the
faction says `kills_dont_matter`. For that somebody must be to blame: code that may kill runs inside `Game::blamed`.

**People who turn hostile** (`runtime/nerve.rs`): a definition's `Nerve` says whether one hostile to the party fights or runs. `Game::keeps_out`
is the one question whether a character stands outside others' fights (no hit points, or one who would run and has no quarrel):
AI, areas, poisons and chasms ask it. What lasts (hostile until, fled until) is kept by where the character is placed
(`MapsState::turned`), so a visitor and a map not entered need nothing more. The party can strike a friend only through
`Game::provoke`, which `runtime/attackask.rs` calls after the player's yes: every way of the player's to aim asks
`Game::ask_before` first, and a friend not provoked is no target and no area takes it. A death goes through `Game::person_died`, which cancels the
quests of a giver nobody replaces (`QuestStatus::Cancelled`; a quest not begun yet goes into `Story::quests_closed`).

**Spawners and encounters** (`runtime/spawner.rs`) place a group in a zone. Its size and kinds may come from the party's
budget (`srd/encounter.rs`), chosen from a number made of map and zone, so that a map shows the same group at every visit.
Countdowns run by the game's clock, and nobody appears during a fight or beside the hero. Entering a map fills its groups
again; a save keeps who was left and the countdowns of the map it was made on (`MapsState::spawners_here`), and for groups that never
return who was killed.

### Work beside the frame

**The rule:** the simulation is one thread and one order. Events, scripts, fights, dice, the clock and every character run on
the thread that draws, in the order above, every frame. That is what makes a seeded run repeat and a save mean the same on
every machine. A thread only takes work whose result is handed over whole, at a point of the frame the main thread chooses,
and touches nothing of the `Game` meanwhile. Only the main thread makes textures (§3), so a thread hands over pictures and
meshes as plain data.

| Work | Where | Handed over |
|---|---|---|
| writing saves, thumbnails, photos | `runtime/writer.rs`, one thread, jobs in order | news at the start of `update`; loading, listing saves and quitting wait for the jobs given |
| reading the next map | `runtime/mapread.rs`, from the start of the fade-out | when the screen is black |
| what the next map draws first: still models, recoloured textures | `runtime/arrival.rs`, during the fade-out | a few milliseconds' worth a frame |
| the ground's atlas of materials | `render/ground.rs` | sent to the card a part a frame |
| the water's field | `render/water/` | when it is done; the map shows a coarse one meanwhile |
| the minimap's picture | `runtime/minipre.rs` | when the map is entered |
| models, pictures, sounds' headers | `render/loading.rs` (`Loader`) | taken each frame |
| the 3D scene's pipelines | `gfx::scene::prepare` | a frame that needs one being made waits for it |
| the editor's exports, packs, project file, clean-up | `exportjob.rs`, `packjob.rs`, `project_file.rs`, `cleanup.rs` | asked by the window each frame |
| the agent server | `mcp/server.rs` | its calls run on the main thread between frames |

A file is written whole or not at all (`sys::write`: beside its place, then renamed over it), so a game killed while saving
leaves the old file or the new one.

Not done, on purpose: characters updated in parallel (they read and change each other, and the order is what repeats), a
render thread (the device may be the editor's), an async runtime, route planning on a thread (it takes too little).

### Changing maps

`transition(map, arrival)` starts a fade of a quarter of a second. During it `Game::prepare_arrival` makes ready what the next
map needs, a step a frame. When the screen is black, `finish_transition` takes the map (the last four are kept,
`MapChange`), and `enter_map` builds it: the changed entities and the furniture the player placed, the party, visitors whose
schedule brings them, dropped things, corpses, spawners; then the music starts and *Map enter* fires. If the map isn't
ready the screen stays black for up to a second more, then what is missing is made at once; after half a second of black the next map's title appears (`runtime/loadsign.rs`).

A load does the same without *Map enter*. Between the load and the map entered, the world and the running map don't fit
together; a save asked for then waits until they do (`saving.waiting`).

### Events and scripts

A **trigger** ties an event (`TriggerOn`: used, entered, defeated, an hour) to conditions (`Cond`) and actions (`Action`).
Triggers hang on definitions, placed things, zones and maps. `fire(event, source)` collects those that match, checks *once*
and the conditions, and puts the actions into the **runner** (`events/runner.rs`). The runner deals with waits, *If* and
variables itself and gives the rest to the game (`runtime/execute/`, a file for each group of actions), which answers with a
`Step`: go on, wait, or do these first. Besides the running event there are side runs beside a scene and parallel **common
events** (`runtime/common.rs`).

Actions carry an `ActionCtx`: whose trigger it is, the item used, and the **subject**, the character who set it off
(`Game::actor`). Conditions and actions about a character act on the subject, so a party member who talks uses their own bag,
spells and skills. They read a `Speaker` (`events/speaker.rs`), a snapshot of that member. Only the god asked for is the hero's.

**Scripts** (`crates/engine/src/script/`) are Rhai functions, called by actions, conditions, hooks and the console. A call may
take two million operations and 64 levels; the world is moved into the script and back round it. A function either reads and
changes the world at once or queues an action (`say`, `walk_to`). The table `API` in `script_api.rs` describes every function
once: the script check, completion, renames, translation, visual scripts and the agent server all read it, and tests fail when
a function is missing there or in the manual. What fails or takes too long in a script is kept with its place and named once.

**Hooks** (`hooks.rs`) are the other way round: the engine calls script functions at certain points (damage, prices, a
condition applied) and takes back the map of values they return. Call sites ask `hooked(name)` first, so an unused hook costs
nothing.

**Plugins** (`plugins.rs`) are folders with hooks, definitions, scripts, menu entries and keys. They are merged into the
running game when it starts, never into the project. Their keys stand beside the engine's own (`keys.rs`): each belongs to a
place (exploring, a fight, a window), and clashes are counted where both count.

**Quests** (`runtime/quests.rs`) described in the quest editor are played as ordinary actions made from the definition. Every
change goes through `quest_changed` (`runtime/journal.rs`), which runs what follows a step.

**Cut-scenes** (`cutscenes.rs`) are tracks of timed actions turned into one list for the runner; those that don't wait run
beside it.

**The hero without the creator** is made from the player character's definition (`begin_as_player_definition`,
`runtime/races.rs`): class, level, scores and equipment. What the rules don't derive goes into `HeroPerson::own`.

### Journeys

A **world map** (`WorldMapDef`, `worldmaps.rs`) is a picture with **places**, each a map and a spawn, and **routes** between
them with a time and a terrain. The travel screen (`runtime/travel.rs`) opens at a *World exit* zone or by an action. A
`Journey` is saved with the hours done; `journey_step` moves it on in steps that end at midnights, camps and things on the
way, with the clock, hunger and forced marches.

**On the way** (`runtime/roadside.rs`): encounters and events are rolled a stretch at a time and stored in the journey, so a
save in between keeps what was rolled. An encounter is an ordinary map change to a battle map; its foes are entities
`spawned_by` the reserved `ROAD_FOES`, and winning or fleeing takes the journey on or back.

**Mounts and vehicles** (`vehicles.rs`, `runtime/vehicles.rs`) exist only on world maps. A `VehicleDef` has a kind (`land`,
`river`, `sea` or a word of the creator's), and a route names the kinds that can take it. The party's vehicles
(`OwnedVehicle`) wait at places; a place can also sell a passage for one journey. The travel screen lists the ways to a place
with hours, cost and what speaks against each. A vehicle may have encounters of its own beside or instead of the route's
(`encounters_of`), and upkeep when the project asks for it.

### Rendering and assets

**The 3D scene** (`render/scene3d/`) is the one way the game and the editor's map view draw a map. Whoever draws walks through
what stands on the map in depth order. Between `scene3d::begin` and `finish` nothing standing is drawn but collected: props
and buildings as meshes, wall blocks as boxes, pictures as upright **cards** at their feet, figures as posed meshes, and what is
drawn flat (arrows, spell effects) as triangles. `finish` draws it all with a depth buffer through `gfx::scene` into a picture
laid over the screen. The camera is the isometric view's own, so a mesh lands where a picture of it would. The depth order is
still needed for cards, which are pushed forward so that a later one stands in front, and for what is see-through, which is
drawn last and once.

**Light.** A map is lit by the sun of the hour (or a fixed one), with a shadow map; by the ambient colour
(`lighting::ambient`, one function for the game, the editor and stealth); and by lamps. The lamps are drawn into a **light map**
(`render/lighting.rs`), a small picture multiplied over the world, and in the scene's shader they light the faces turned to
them: the shader knows the eight lamps nearest the view's middle (`scene3d::LAMPS`) and gives each surface a factor to the light map
(brighter toward a lamp, darker away from it). Where none of the eight reaches, the factor is 1, so the light map, which holds every
lamp, lights a model as the ground beside it; on a map whose ambient is black the last of the eight light from their sides less, so
that no lamp jumps in or out as the view moves. What glows in a model (glTF's emissive texture) is added past the sun and still multiplied by the light map. Lit windows
are marked in the world's pass and drawn after the light map, so they keep their colour at night exactly where they are seen.
The marks of a move (a fight's reachable tiles, way and cursor, the pointer's tile) and the ring of the fighter whose turn it is
are drawn after the light map where there is one; the other fighters' rings before it.
*Shadows*, *Smoothing* and *Water reflections* are the player's choice, off at first on a software renderer.

**Ground** (`render/ground.rs`). The textures of a map's materials are packed into one atlas; a shader finds each pixel's
material from the cells round it, softens or cuts the edges as the material says, and hides the repetition of soft materials.
There are no texture arrays, since the materials' pictures differ in size and frames.

**Water** (`render/water/`) is a material drawn by depth. No depth is stored. A **field** is made from the ground on a thread:
for each cell the distance to the bank, the way the water runs, the material and the bed. It is kept in blocks, only where there
is water. When the editor paints, only the body of water touched is made again (`Made::regrid`), and a test compares it with
a field made anew. A body of water runs toward its outlet at the map's edge, or as the creator's arrow says (`WaterFlow`); one
that reaches no edge is still. The map's wind (`map::Wind`) drives ripples, trees, rain and the sea's swell.

**Chasms** (`render/chasm.rs`, `runtime/chasms.rs`) are materials with a depth. They can't be walked on but seen across. The
shader leaves their cells out, walls are meshes built on the processor for each chunk, and the floor lies at the depth. A
creature pushed over the edge, one whose jump fails or one that stops flying there falls: a deadly chasm kills it and leaves no
body, any other hurts it and keeps it at the bottom until it climbs out.

**The ground stays one flat plane**, for drawing and for every rule. Walkable height was tried and left out: levels of
cells, a height field and bridges over the hero cost more than they gave. Height is scenery round a flat map (chasms, cliff
pieces along the border), with one exception that only the drawing knows. **Decks** (`decks.rs`, `runtime/decks.rs`) are props
walked on (`PropDef::walk_on`): what stands on a bridge is drawn raised by its height, and the pointer finds the raised top,
while collision, paths, fights and saves stay on the flat tiles.

**Interiors** (`rooms.rs`, `render/interior.rs`): on a map lit *Indoors* the rooms are found by a flood fill between wall
pieces. Walls between the viewer and a room are cut down, the wall to a room that the one whose eyes the screen shows isn't in stands whole (`Game::seen_room`). Light comes from
the windows, by the hour, and from lamps; at most two of them near the view cast shadows. A click on a standing wall takes
the floor at its foot, not the hidden room's behind it (`Game::floor_seen`). A way out marked `by_door` (`ZoneKind::Portal`) is
taken by using the door, not by walking onto the zone. Each floor of a house is a map of its own.

**Buildings** (`building.rs`) are props with a `BuildingShape`, built in a `BuildingStyleDef` (`defs/building_styles.rs`; none =
its defaults: natural walls, nothing built on). The mesh is made in steps: a straight house from the measurements; what the
style builds on, as flat boxes and quads (`building/parts.rs`); everything cut finer and each corner moved and coloured by one
field over space (`building/field.rs`), so what touches stays together; windows last, flat, clear of the wall behind
them, and doors set into it: the wall is cut open round a door and its thickness shown as a reveal (`building/doorway.rs`). What a style leaves open is chosen by `Look` from `building::seed`, the prop's id and the place it stands at: **each
place has a model of its own** (`building::place_id`, `@building:prop@x,y`), the prop's plain one stands in where there is none
(pictures in lists, a building still being made). Collision, doors and the light of windows on the ground follow the
measurements, not the bent mesh; the glow of the panes is drawn where the mesh has them, and what hangs on a wall as far out as
the wall stands there (`building/hung.rs`, `Assets::hung_feet`). A roof picture the building names wins over its style's. The pictures are not packed for each
house: `building::Pages` lays out one page (several when it grows past 4096 pixels) for all buildings of a style, from the
definitions alone, so a house's mesh can be made on any thread before a picture is read. Joined buildings stay separate props whose
roofs run into each other. Round ones collide as ellipses, round rooms as rings.

**Figures** (`model.rs`, `render/model/`). A character is a rigged glTF model. `Models` puts a **pose** together from the look,
what is worn and held, the animation, its time and the facing. Hair, clothes and armour are **pieces**, models of their own bound to the
body's bones; held items lie in the hand by their `HoldStyle`. In the game poses are **live**: the meshes stay on the card once
for each model, a pose is only its bones, and the shader skins them. At most six new poses are made a frame, a figure meanwhile
showing the nearest moment. The editor's pictures of poses come from the same pass (`Models::picture`). `paperdoll.rs`
chooses what a character plays.

- *Colours:* a feature (hair, skin, cloth) swaps exact colours of the texture, or tints what a mask picture marks
  (`render/recolor.rs`).
- *Builds* (`ModelDef::bone_scales`) scale bones for the skin only, never the joints that hands and grips are read from. Which way a
  bone's width and depth go is said in one place (`render/model/posed.rs` `bone_across`), which the skin and the workshop's bars on the bone (`editor-core/src/proportions.rs`) both read.
- *Between the poses* (`render/moving.rs`): poses are cached a clip frame each (12 a second for most). A figure of the scene is drawn between
  its last pose and the next (`moving::figure`: bones, cloth, hand and weapon places alike), its turns and changes of clip eased over
  0.14 s. The rules read none of it. Clips are not posed finer instead, since every pose is worked out once and shared by all who strike it.
- *Cloth* comes in two forms. Skirts and cloaks are sheets (`render/cloth.rs`): when a piece is loaded, `Grid::build` lays a grid of points
  over its cloth (the part painted to bones named `Sway…`, or what lies below `Sway::hangs_from`), each a joint its vertices follow,
  so no model file has to be made for it. `Sheet::step` moves the points in the pose's own space round the fastening's middle: a figure walking on carries its
  sheet along, only its change of speed is felt. They are held out of the body's limbs (`Cone`s from `Sway::colliders`; a skirt's thighs and shins measured
  on its own mesh, `limbs_of`; a bent wearer's seat under a cloak), no farther out than they were built (`room_of`). A skirt on one who stands or
  walks spans from leg to leg: its points stay before the plane between the legs, or behind it, in the order of their columns (`Web`).
  A cloak lies on a resting arm as built; the farther an arm points back, the more all of its elbow and forearm pushes (`Rod::keep`), and
  what swings back as high as the shoulders lifts the row the cloak is fastened by (`Sheet::shrug`), which otherwise doesn't move. Hair, beards and tails hang on chains of bones (`render/sway.rs`).
  `moving::care_for` chooses who is moved finely (the hero and the ten nearest, at least 60 pixels tall), who in steps twice as long
  and who, out of sight, not at all. Pictures and figures without an owner show the sheet settled in the pose (`PoseCloth::settled`), the
  same every time. The simulation's clock is the frame's, so a fixed step gives equal pictures. Nothing of it is saved.
- *A piece moved on its bone* (`ModelPart::fitted`, `render/model/fitted.rs`): the fit is one matrix in the space the piece lies in at rest (about the bone's joint, along its axes, offsets in
  parts of the body's height), put before the piece's bones in `posed_in`, which game, pictures and editor all go through. So all of the piece goes with it whatever bones move it, no mesh is copied, and a piece
  without one is posed as if there were none. A sheet of cloth is moved as a whole with its limbs (`Grid::moved`, kept by body), chains hang from the moved place.
- *Unrigged models* take a template's skeleton (`ModelDef::rig`), fitted when they load.
- *Held things* are drawn only when the item has a model. How it lies in the hand comes from its hold data, guessed from the
  mesh on import (`model::estimate_hold`); a carried prop is drawn in front of the chest.
- *Limits:* a model has at most 65,535 vertices, its texture at most 1024 pixels a side. Imports are made smaller without a
  visible change (`model::compact`, `model::tighten`), and several models may share one picture (`ModelDef::texture`).

**Items on the ground** are drawn from the item's model, lying as its shape suggests (`model::how_it_lies`), and icons are
rendered by the same rule. **Icons** are picture files, one for each definition (`icons.rs`), packed onto pages at load. A
**texture** is a picture file the engine draws, whole or cut into frames. A frame's size in the world is
`world_size()`, which counts the texture's scale; `frame_w` is in the picture's pixels. A prop drawn from a model names no
texture, and its `picture` is only for the editor.

**Parchment.** The map screen, the minimap and the journal are drawn in ink on paper from the map's data
(`runtime/parchment.rs`, `mapdraw.rs`), not from the game's picture; the bestiary's sketches are drawn from the models
(`render/sketch.rs`).

**Texture detail** (`render/detail.rs`): the game keeps on the card only the levels of a texture the view can show. A
`detail::Plan` is worked out from the player's choice and the view's scale; when it changes, textures are made again on a
thread and replaced together. On a fixed clock (`RUSTPG_FIXED_STEP`) they are made in the frame, so pictures repeat. The editor
always uses the full plan. Buildings' pictures are not reduced.

### Loading and memory

`Game::new` reads the first map, lists what it shows (`runtime/needs.rs`) and loads that side by side on threads
(`threads.rs`); all other models follow beside the frames. A model is asked for through `Models::get`, which loads one that
hasn't arrived there and then, so no answer depends on what the threads did. The first frame is drawn once ahead and thrown
away, so that everything only a first drawing makes is made behind the loading.

A ground material's picture is needed whole only on a map that shows it, whose atlas is packed from the files on a thread. Every
other use (the map screen, the overview, blending) needs its average colour alone. The game keeps those colours between starts
(`render/keptground.rs`: a small file per project in the cache folder, by each picture's size and time) and decodes at the
start only pictures that changed or that it never saw.

Once the loaded models hold more than 192 MB (`LET_GO_ABOVE_MB`), entering a map lets go of those neither it nor the map before
shows. The game keeps a picture only once: after its texture is made, the copy in memory goes. glibc would keep freed blocks in
its arenas, so `sys::keep_memory_together` gives large blocks back at once and holds the arenas at four, and
`sys::give_back_memory` returns the rest after a let-go; without them the memory grew with every map change.

The editor loads a model when it is first shown and keeps it. In its process pictures and models are shared between the editor
and the game in its tab (`render/shared.rs`), by the files' time and size. **Code that writes a file the game loads calls
`sys::file_changed` after it.** Sounds and buildings are made by each game.

Variables for a run: `RUSTPG_PERF=1` (the loading report and each frame's time by system), `RUSTPG_MODELS=all` (the editor
loads every model at once), `RUSTPG_MODELS_MB`, `RUSTPG_LOAD=asked` (nothing is loaded ahead; the play tests),
`RUSTPG_3D_SHADOWS`, `RUSTPG_3D_AA`, `RUSTPG_ARRIVAL_HOLD`.

## 5. The editor (`crates/editor-core`, `crates/studio`)

`crates/editor-core` is everything the editor knows and does, without a UI: the open project, the commands, the undo
history, the field schema, search, problems, renames, project files, the agent server. `crates/studio` is the window over it.
Three ways reach the same open project: the window, the editor script (`RUSTPG_STUDIO_SCRIPT`) and the agent server.

A change to a screen keeps these principles:

1. There are no modes: maps, assets, scripts and settings are documents in tabs, side by side.
2. Everything has one obvious place in the Project browser, two clicks away; searching (Ctrl+P) is a shortcut, not the only way.
3. Every reference is a link: an id is shown with its picture, opens on a click, and its picker can make what is missing.
4. Every operation is a command: it has a name, can be undone and can be reached from the palette, the script and an agent.
5. Work is never lost: one history, a working copy, *Undo* on a toast instead of "Are you sure?".
6. Help is where the creator is: a field explains itself, an empty place says what to do, a problem offers its fix.
7. A preview is drawn by the game's own renderer.
8. Nothing is offered that the engine no longer uses. Controls are words; there is no icon font.

### The open project

`Workspace` (`workspace.rs`) is an open project: its definitions, the open maps with their edits, the structures open as maps,
the selection, the asset library, the problems, and the agent server. `Workspace::open_path(path, Gpu)` opens it. With
`Gpu::Yes` textures and models can be drawn, which needs gfx set up on the thread. With `Gpu::No` (tests, a server without
a graphics device) nothing is drawn.

**Commands** (`commands.rs`). An operation that can be named is a `Command` in the list `COMMANDS`: an id such as `map.new`, a
title, a shortcut, its words, a sentence of help, and whether it changes the project. `Workspace::run_line("map.open house")`
runs one, and its answer becomes the status line. The menus and the palette are made from the list. The operations of the map
view are commands too (`mapcmds.rs`). They have no default shortcut, since a global one would take Delete or R from text fields.

**One history** (`timeline.rs`). Every undoable change, on a definition or a map, stands in one list, and *Undo* takes back the
latest wherever it was. Below are two kinds of step: those of the definitions (`history.rs`) and those of each map
(`doc.rs`). The definitions' steps are **observed**: forms, commands and agents change data directly, and
`Workspace::history_frame` compares with its last look and makes the step. `ws.begin(label)` names what comes next. Typing into one field
within 1.5 seconds is one step, and so is a drag.

- A rename, *Use another…* and a deleted map are written to the project's files at once and undone by writing back.
- A script's text and a painted picture have an undo of their own.
- A **clip made in the model workshop** (`clipedit.rs`) is edited in memory and written with *Save clip* into a clips-only file beside its
  model, `models/<file>_made.glb`, listed in `ModelDef::clip_files` (`model::put_clip`). File and definition are saved together as one
  step, and undoing it writes the file back. A model's other files are never written.
  The game turns a person's clip as a whole to face the front (`Model::facing_of`, `Core::align`); a mapping with `ClipMap::as_made` doesn't, and has it from the start for
  a clip made here, which the editor always shows unturned (`render/model/posed.rs` `turn_of`). Single keys are no steps of
  the history: the edited clip has its own (`clipedit.rs` `clip_step`), and Ctrl+Z is the clip's while the pointer is over its view, as over a painted
  picture (`pixeledit.rs` `take_undo`). A pose is mirrored by each bone's turn away from its rest, so left and right bones need no mirrored axes. A hand, a foot or a paw
  brought to a place (`limbs.rs` `solve`, called by `clipedit.rs` `clip_drag`) turns the two bones above it: the lower one about the axis it bends about already, then the
  limb the shortest way. A foot keeps its turn in the model's space, a hand goes with the forearm. It only makes keys: the game knows nothing of it.
  The gimbal on the picked bone (`gimbal.rs`) says from the bone's three axes as they are seen what is under the pointer and what a drag comes to; every amount goes out from how the
  bone was when it was taken hold of (`Grip`, `clip_gimbal`), so to and fro ends where it began. A bone other than the hips has keys of its place only once it was moved.
  On a piece's tab the same gimbal changes the piece's fit (`partfit.rs`, `FitGrip`), which is no clip but the definition: ordinary steps of the history, a drag one of them.
- A **clip carried over** from a model with another skeleton (`carry.rs`) becomes such a made clip, one step like it. `Model::clip_carried` (`model/carry.rs`) turns each bone
  away from its rest as its partner turns away from its own, both in the model's space, so neither bones' axes nor names matter; the hips' moves are scaled by their height above
  the lowest joint; an arm is first pointed as the other's rests (A-pose and T-pose), a leg isn't, or the body would leave the ground. The source's turn to the front is in the
  carried keys. The pairs (`bonemap.rs`) are kept in `editor/meta.ron` with the target's model, no step and nothing the game reads. A source that is
  no model of the project (`carryfrom.rs`) is a workspace of its own holding that one model, read where it lies and let go of when the window closes: a library model (`library:ID`) with its files of
  clips, or a `.glb` (`file:NAME:BONES`, the keys their maps are kept under). A file without a mesh gets one in memory, a point on each bone, since the engine reads no model without. `shared_clips` (the same bone names, fitted at
  every load by `Model::add_clips_retargeted`) is another way and untouched by it. No feet are planted.
- The creator's notes, tags and folders (`meta.rs`) are written at once and are steps. What the Outliner hides and where the
  World view's cards lie is kept with them but is no step.

### The field schema and the forms

The engine's types say what the files hold, so the forms are made from the types. With the feature `schema` every serde type
derives `schemars::JsonSchema`, and a field's doc comment is its help text. A hand-written table for some 300 types would go
stale with every engine change. What only the editor knows is in tables of editor-core's `schema.rs`: `LABELS`, `SECTIONS`,
`REFERENCES` (fields that name a definition), `FILES`, `NAMES` (flags, variables, functions), `PAGES` (settings) and
`LEFT_OUT_DEFAULTS`. Tests fail when a field is in none of the tables it belongs to, or when a reference isn't followed by a rename.

A form (`studio/src/form/`) edits the JSON value of a definition and picks a control by the field's shape. The workspace turns
the value back into the definition and refuses what isn't one. Editors made by hand are plugged in by type (`form::body`) or by
field (`hand_made`), so they stand wherever the field stands.

**Events** are shown by one event sheet (`sheet.rs`) wherever a list of triggers can be. **Flags and variables** are found by one
walk over the files' values, guided by `schema::NAMES`; renaming one onto a name that exists is refused, as the two couldn't
be parted again. **Unknown fields** of a hand-edited file are named with the nearest known one (`unknownfields.rs`); the game
ignores them.

### The window

`Studio` is an eframe application on wgpu. It hands eframe's device to `gfx::init`, so every texture the engine makes can be
shown by egui without a copy. A frame of egui begins and ends a gfx frame round the UI, and in between run the script's next
words and the agents' calls.

The shell (`shell.rs`) holds the window, its dock of tabs and what tabs ask for. The tabs are drawn by `Viewer`, which borrows what
it needs from `Shell` and can't change the window while it draws: it pushes an `Ask`, which `Shell::ui` answers afterwards. The
menus, the palette, leaving a project and the older pages are in files of their own. The state of all pages and workshops is one
struct, `Pages`. File dialogs (`pick.rs`) run beside the window; the answer is taken in a later frame.

**A map's tab** is a `MapView` (`mapview/`) with its own camera, tool and selection. It draws with the engine's renderer into a
`gfx::Screen` that egui shows; names and handles are egui's, so they stay sharp at any zoom. What changes a map is in
editor-core: `mapedit.rs`, `build.rs` (walls, rooms, houses, roofs), `structdoc.rs`. The view uses the device's default graphics
options, so a map looks the same for every creator. Above 60,000 visible tiles a map is drawn as an overview of a pixel a tile.
What the Outliner hides is not drawn, picked or lit.

- A **structure** opens as a map of its own, `@structure:ID`. Its definition is what counts: a change on that map is a step of the
  definitions' history, and an undo builds the map again.
- The **World view** shows every map as a card, with the ways between them. A **world map** has its own document (`worlddoc.rs`
  over editor-core's `worldedit.rs`).

**The game in a tab** (`play.rs`) is a `Game` with a screen and an input of its own, made and run inside `with_screen`. Starting it
saves everything, since the game reads files. *Try it* raises one event of a thing; for a definition placed nowhere it uses a stand-in
beside the hero, which only that game has. *Own window* starts `rustpg-game` instead, after `export::runner_check` has compared
the engine builds. The previews of the title screen and of a dialog are silent games of their own.

**Workshops** stand at the top of an asset's tab, above its form, and draw the asset as the game shows it: a prop's stage is a
small map. A preset (a chest, a lamp, a merchant) is an asset of the library, not code. Pictures that aren't PNG are
copied in as PNG.

**Pictures of assets** (`thumbs.rs`) are the engine's own textures. One exception: egui blends colours multiplied by their
alpha, the engine keeps them apart, so a texture shown in the UI gets a multiplied copy. Pictures not shown for 600 frames go.

**The Library tab** filters by one table, `libfilter::FILTERS`: for each kind the fields that filter. A new kind gets filters by a
line there. The agents' `library_list` uses the same query.

**Problems** aren't checked while a creator types, since a check takes about 0.1 s: the list dims with *The project changed since
this check*. A fix never guesses a deletion.

**Help** has the manual built in and read by a small Markdown reader of its own (`manual.rs`). A tour's step is ticked by
what the project is like (`tours.rs`).

**Paths** are shown with the home folder as `~`. The terminal's lines keep full paths, since they go into bug reports.

### The ten tasks

What a creator does first was counted in the window with the manual only, in clicks beside typing:

| # | Task | Clicks |
|---|---|---|
| 1 | a new game to a walking hero | 2 |
| 2 | a second map joined by a door | 9 |
| 3 | a shopkeeper, from the library | 10 |
| 4 | a locked chest with its key on another map | 20 |
| 5 | a quest of two steps | 9 to 15 |
| 6 | an enemy that drops loot | 13 |
| 7 | a spell on the hero | 15 |
| 8 | a house built and furnished | 4, and about 20 a room |
| 9 | a second language added | 2, then each text is typed |
| 10 | the game exported | 2 |

The tutorials (ROADMAP.md, *Learning*) follow in the order 8, 7, 4, 3, 6, 2, 5, 9, 10, 1, the longest first as counted before
the screens were shortened. The counts are of 2026-12-01.

### Project files

A project is one file, `<name>.rpgproject`, in the format of `data.pack` (`project_file.rs`). The editor unpacks it into a
**working copy**, a plain folder in the user's data, and everything works on that folder. Every two seconds and after a save a
fingerprint of the copy (paths, sizes, times) is compared (it is taken only once no file is younger than the file system's clock
step, `sys::TIME_STEP`, so a later write always shows); when it differs, a thread packs the copy and renames the result over the project file. A record in
the copy (`.rpgwork`) says at the next opening whether the copy is the file's, holds work saved after the last packing, or must be
unpacked afresh. A project file changed behind the editor's back is not overwritten: the work goes to
`<name> (changed N).rpgproject`.

**Whether a file changed** is asked in one way (`filestamp.rs`): its size and time in nanoseconds, and a stamp taken while the file
was younger than the clock step isn't trusted: the file is read again. So a file written twice within one step with as many bytes is
seen to be another by the Problems list, the names offered, the project check, the unknown fields and the agents' watcher.

**Saves of play-tests** are not in the file (`playsaves.rs`). They lie in the user's data under the project's id
(`ProjectConfig::id`), so a moved or renamed file finds them; a copy of a file that is still there gets a new id.

A project **folder** is converted on opening, once it loads. `RUSTPG_FOLDER_PROJECTS=1` opens it as it is.

**Repository mode** (`repo_mode.rs`): an editor started in a checkout of this repository opens `example_project/` as a folder and
uses `assets/starter_library/` as its library, so its writes land in the real files. `RUSTPG_REPO=0` turns that off.

**The example's files that are the library's** (`crates/checkout`). Git keeps the models, pictures and sounds that the example shares
with the starter library only in the library. `example_project/.gitignore` lists them, and `rustpg_checkout::fill` puts them
into the example as hard links: the game, the editor, the tests and the scripts call it. **Never write into such a file**, or the
library's changes with it: write beside it and rename, as `sys::write` does. A file changed in the example is left alone and
named. `cargo xtask fill-example --list` writes the list again.

### The agent server

The agent server (`mcp/`) speaks MCP over HTTP at `127.0.0.1:7743/mcp`, on a thread of its own. Its calls are carried out on the
main thread between frames (`Workspace::mcp_drain`, up to 40 calls or 8 ms a frame), so a tool sees what a person sees. A call is one
step of the history, and every write saves the project. A tool that panics answers with an error.

A tool is declared once in `tools.rs` (`mcp_tools!`): description, parameters and the function it runs. `mcp/coverage.rs` holds for
every command the tool that covers it, or why none does; a test fails for a command without a line. `play_test` runs the sibling
`rustpg-game` with an autoplay script. A watcher (`watcher.rs`) looks at the project's files once a second and loads what changed,
or asks when there are unsaved edits to it.

`rustpg-editor --headless [PROJECT] --mcp PORT` runs the server without a window. It asks for a graphics device; without one the
tools that draw say so. The server belongs to the editor and stays when another project is opened. `create_project` works only
while none is open, so an agent never takes away the person's project.

### The editor script

`RUSTPG_STUDIO_SCRIPT` drives the real window: clicks, typing and keys become egui events; other words call a page's functions; a
line that is no word is a command. The words are the table in `crates/studio/src/words.rs`, described in
[dev/editor-script.md](dev/editor-script.md).

## 6. Formats and compatibility rules

Until 1.0.0 compatibility is not kept: a feature is built the simplest way, and what stops loading is a **Breaking:** line in the
CHANGELOG. From 1.0.0 on every format change comes with a migration. What costs nothing is done today: variants are appended, and
fields have defaults.

**Older files are refused, not converted.** What an editor or a game before 0.45.0 wrote gets one message,
`project::MADE_BEFORE_045`:

| File | Marked by | Now |
|---|---|---|
| `project.ron` | `format` (`project::PROJECT_FORMAT`) | 2 |
| map | the magic `RPGMAP` and `map::io::FORMAT_VERSION` | 5 |
| save game | `version` (`SAVE_VERSION`) | 4 |
| `.rpgpack` | `packs::FORMAT` | 3 |
| `data.pack`, `.rpgproject` | the magic `RPGPAK2` | |

When a format breaks, its number is raised, so an older file is refused instead of half read. `engine_version` in `project.ron`
only says who wrote it. The one exception is the asset library: `packs::take_over_starter` moves the record of a library of 0.41.0 to 0.44.0 to
the starter pack's present id, and `packs::forget_starter` offers an older library the starter afresh.

- **RON** (definitions, saves, settings, a map's `Meta`): a field gets `#[serde(default)]` and the type derives
  `schemars::JsonSchema` under the feature `schema`. Enum variants are stored by name and appended by habit. Unknown fields are ignored by the
  game and named by the editor. The tests and the smoke run refuse a save with one (`RUSTPG_STRICT_SAVES=1`).
- **postcard** (a map's `Core`, `Ground`, `GroundChunk`, `FileDecor`) is read by position, without defaults. **These structs are
  frozen.** A property of the map goes into `Meta`, one of a decoration or a ground chunk into its length-prefixed spare
  block; else the version is raised.
- **`data.pack`** is read by the runner it was exported with. Every runner carries a fingerprint of the engine's sources
  (`ENGINE_BUILD_TAG`), and an export refuses a runner whose fingerprint differs. **Project files** are read by later editors, so
  the format and its scrambling may only change with another magic.
- **The script API**: a function is never removed or given another meaning within a major version. A renamed one stays as
  *Deprecated*; a removed one goes into `script_api::REMOVED`, so the error names its replacement.
- **The starter library**: `starter_history.ron` holds the fingerprint of every version shipped, so that an update knows which assets a
  creator changed. It is written again whenever the starter changes (a test says so).

The smallest save (`crates/engine/tests/fixtures/saves/minimal.ron`) must load with every other field defaulted.
`tests/play/save_round_trip.rs` saves, loads and saves again and wants the same file; `tests/play/bad_data.rs` plays the example
with parts of it spoiled and wants no panic.

**From 1.0.0 on these are promises:** the files (project, definitions, maps, saves, packs, project files, translations), the script API, the
events' actions and conditions and what they mean, plugins and hooks, the names and parameters of the agents' tools. **Free to change at
any time:** every Rust item, the words of the autoplay and the editor script, the `status` line, shaders, caches, the figure kit, the
editor's settings.

## 7. Verification tooling

| Tool | What it does | Where it runs |
|---|---|---|
| `RUSTPG_AUTOPLAY` | drives the game: keys, clicks, `status` with the runtime's state, pictures | by hand; the manual's [17-testing.md](manual/17-testing.md) has every command |
| `RUSTPG_STUDIO_SCRIPT` | drives the editor's real window | by hand; [dev/editor-script.md](dev/editor-script.md) |
| `RUSTPG_OFFSCREEN=WxH` | draws such a run of the game or the editor without a window | with both |
| `cargo test --workspace` | unit tests; the editor's `ui_tests`, which click and type through egui's accessibility tree; the play tests | before every merge; CI |
| `crates/engine/tests/play/` | play tests: a game started and played, each in a process of its own | all by hand; CI those of `scripts/ci/play-tests.txt` |
| `crates/studio/examples/mcp_smoke.rs` | an MCP client that walks the agent server's tools | the smoke run |
| `crates/studio/examples/mcp_build.rs` | builds a small game with the agents' tools only and plays it through | the smoke run |
| `scripts/ci/smoke.sh` | starts the game four times and the editor twice on a copy of the example | CI's *Runtime smoke*; by hand |
| `scripts/ci/package-smoke.sh` | the same idea for a release's packages | CI on release pull requests (Linux, macOS); by hand |
| `scripts/playthrough/`, `scripts/editor-walk/` | the example played to its end; every page and tool of the editor | by hand |
| `RUSTPG_PERF=1`, `scripts/perf/` | loading and frame times; `measure.sh` takes them the same way each time, `stress.py` makes a big project | by hand; [dev/measurements.md](dev/measurements.md) |
| `scripts/studio/shots.sh`, `compare.py` | pictures of two runners from the same autoplay, compared | by hand |

`shots.sh` sets `RUSTPG_FIXED_STEP`, which makes every frame a sixtieth of a second. The runner of 0.35 obeys it only when built with
a macroquad patched for it.

**What repeats and what doesn't.** A seeded run (`RUSTPG_SEED`) on a fixed step gives the same dice and the same pictures. Two runs on
the real clock don't.

**The play tests** load only what they ask for (`RUSTPG_LOAD=asked`), and of the frames that only pass time the card draws one in thirty
(`gfx::set_unseen`). A test that reads the screen says `common::see_every_frame`.

**Kept pictures.** `crates/engine/tests/golden/house.png` is the game, `crates/studio/tests/golden/` the editor's screens and
its map view. A pixel differs when a channel is off by more than a tolerance; a picture fails above a share of such pixels
(`studio/src/golden.rs`; the game's in `tests/play/headless.rs`, part by part). One set of pictures passes on an NVIDIA card and on
Mesa's software renderer, whose differences the shares were measured from. `RUSTPG_BLESS=1` writes them anew: look at each before
committing. Nothing in them may change between runs: no real path, no clock, no version.

**A graphics device** is needed to draw. A software renderer is refused, so that a player gets a message and not a slow game;
`RUSTPG_ALLOW_SOFTWARE=1` lets tests through. Tests that draw are skipped without a device unless `RUSTPG_GPU_TESTS=1`.

**CI** is described in [AGENTS.md](../AGENTS.md). The reasons for its shape:

- One job compiles and tests, and the smoke run uses its binaries: a build of its own would double the minutes.
- Pull requests read only the caches of `master`, so a merge fills them when `Cargo.lock` changed.
- The platform builds run for release pull requests only; they start without a cache and take most of the time.
- The software renderer keeps textures in main memory, so CI runs the editor's tests each in a process of its own and at most two play tests at a time.
- `scripts/ci/needed.sh` skips the checks for changes to documents no test reads.

## 8. Caveats, decisions and gaps

### Caveats

**Text.** The runtime draws with `draw_text` and `measure_text` of `runtime/text.rs`, which look the string up in the language's texts.
What is translated already (dialog lines, names) goes through `draw_plain` and `measure_plain`. Never call gfx's text functions in the
runtime: they skip the project's fonts. A string is cut into runs, each drawn with the first font of the current role
(`text::role`) that has the characters: the project's fonts, then the built-in ones (`fonts.rs`). Chinese and Japanese
lines may break between characters.

**Interface scale.** Windows are laid out for 1280 x 720 points, and `settings::auto_interface_scale` scales them to the real
window. Text is rasterized at the size it is drawn.

**Dialog codes** (`dialog_codes.rs`), such as `{c:gold}`, stay in the text through translation. The dialog box replaces each by one private
character, so wrapping and the typing count it as one place.

**Window chrome** comes only from `runtime/skin.rs`. Each function takes the colour its place would use and returns it unless the project's
skin sets that part. High contrast always draws the built-in look.

**Menus** (`menus.rs`, `runtime/menu.rs`): an empty list of entries means the built-in menu. While the title screen is open actions run
only as far as `Action::plays_on_title` allows; the others are skipped with a message.

**What a script shows** (`script_ui.rs`): HUD elements are saved with the world, a script's window is not. A button of it runs its
function at once, so a function that opens the window again refreshes it. **Picture layers** (`pictures.rs`) are saved too.

**Animations** (`animations.rs`) are pure functions of the time, so the editor's stage and the game draw the same. Where an animation is
played, the id may name an animation or a texture: a new field that names one must report both.

**Audio** (`audio.rs`). Loading reads only a file's headers; a sound goes to the mixer when it first plays. Short WAV files are decoded
whole, everything else is streamed. Music gets a version that loops without a gap. With `RUSTPG_MUTE=1` no sound device is
opened.

**The camera** follows the player unless a *Camera* action moves it, and comes back once the event that moved it has ended.

**Lookups by id** (`db.item(id)` and the like) use an index that checks its hit and falls back to a search. After an edit in place it
is slower, never wrong; `Database::reindex` makes it fresh.

**Walking and shots have a grid each** on a map: `solid`, and `shot` for shots and sight. A low prop stops only walking.

**Path searches** have a budget of nodes and tell "no route" from "out of budget". A walker plans again once when it is blocked and gives
up after four seconds.

**Tiles and pixels** are converted by `grid.rs` only. A creature's feet stand one pixel above the tile's lower edge.

**Damaged data.** A definition or a map object that can't be read is left out with a message. The editor makes a copy of the file before it
could save without it, and says so.

### Where branches meet

Several branches are often merged one after another. What every change touches has therefore a shape in which an addition is a line of its
own, placed by what it is and not at the end:

- `runtime/status.rs` and its paragraph in the manual: a field a line, beside the fields it belongs with;
- the words of the autoplay and of the editor script: tables in alphabetical order;
- `Pages` (`shell.rs`) and the `mod` lines: alphabetical;
- a system's state: a struct in the system's own file, one field of `Game`.

Conflicts remain in `CHANGELOG.md` and `ROADMAP.md`, where everyone writes. Keep both sides by hand: git's `merge=union` would also keep both
versions of one entry that was edited twice.

### What the 0.45.0 review changed and decided

For 0.45.0 the code was read against this document, which gave the findings A1 to A26. ROADMAP.md and some comments name them by number; the full text of each is in git history
(`git show c7e47071:Documentation/architecture.md`). What a reader needs to know of it:

**The hero is a member of the party like the others.** All keep their state in one `CharacterState` and rules ask by `Who` (A4). Differences
that remain are meant: the hero's own numbers are worked out from his training, a member's from its stat block; the hero's
death ends the game; scripts call him `"player"`.

**State has an owner.** What belongs to one game is a field of `Game` (or of a system's struct on it), never a static or a thread-local
that outlives a frame (A17, A18). What is saved is in `WorldState`'s parts. There is no single list that clears every system: a new game, a
load and a map change clear different things in their own order, and the table in §4 says which.

**The screens are one list** (`runtime/screens.rs`, A11): who gets the keys, what lies over what, and what stands still follows from it.

**The formats were broken once** (A4, A5, A6, A23): saves, maps, packs and names together, so that 1.0.0 can keep them. No reader of older
files is left.

**Unknown fields are the editor's business** (A7). The game ignores them, so a newer file still plays; the editor names them.

**The engine stays one crate** (A26, §1), with its layers kept by hand (A19). `crates/content` was taken out of it (A9). Renames
(`refactor.rs`) stayed, since they walk the definitions as the engine reads them, and so did structures (`structure.rs`), which a game may place in play.

**The play tests use the example** and load only what they need (A12), instead of a second, smaller project to keep up.

**The example's shared files are in git once** (A24, §5). The figure kit stays Python scripts beside the editor; `scripts/art/kit/sync.py` shows
what a build would change before it writes (A22). The scripts are the source, and the editor's changes on what they build lie over it: clips, fits and
proportions are fields of the definitions, so `scripts/art/kit/built.json` keeps what the kit built last, and what differs from it was made by hand. A build
is merged three ways with it (`editor-core/src/kitmade.rs` `merged`, `byhand.py` for the scripts), and the workshop shows and undoes the difference
(`kit_changes`, `kit_put_back`). The engine knows nothing of the kit.

**Left as it is, on purpose:** `Game::new` and `Game::update` stay long, since their order is what they say; the shaders repeat
`VertexOutput`; the editor's map view draws with default graphics options.

### Known gaps

What is known not to work, or was never tried, on 2026-12-26. Plans are in ROADMAP.md: 0.46.0 (*More beautiful*) holds the cloth, the
rebuilt figure kit, the buildings, and commoners who fight or flee.

**Rules and play**
- Not built, each needing a system of its own: playing the body a ghost possesses (the ghost itself is gone meanwhile), an aboleth's command over the charmed, webs and
  ropes that can be cut, whirlwinds and gelatinous cubes that carry their victims.
- Three deaths cost no standing with a faction, since nobody is blamed for them: by a trap, by a fall down a drop, and by a script's
  damage. The last is meant so (the manual says it). A push into a chasm does count.
- In a fight a thin wall closes its whole tile, and so does a closed door; elsewhere a thin wall cuts only the edge it stands on.
- A door that the hero opened on a click's route stays open.

**Drawing**
- Decks raise only what stands on them: a trap's mark and a zone stay at the ground's height. Without the sun's shadows a figure on a deck has
  no shadow at all.
- What covers the hero fades to 35 %. A dark tree over grass then looks gone rather than see-through.
- Round buildings can't have stairs or bands along the curve. One placed as an object stops with its box. A slanted doorway narrower than
  two tiles is walked with the keys, not planned through.
- Furniture doesn't push cloth away: a seated figure's cloak runs through the chair.
- A runner's heel, thrown up behind, shows through the lower part of a cloak or a robe for a moment.
- The windows of a house seen from outside follow the lamps inside as the hero last saw them. A floor never visited counts for nothing,
  nor do the lights of characters and items, and a lamp placed as scenery can't be put out.
- A click finds a prop by the outline of its box, not by its picture: the empty part of a wide crown counts.
- A water field that would take more than 48 MB gets coarser. The pictures of buildings aren't reduced by *Texture detail*.
- A creator's own model glows only when its file says so. The library's glow was marked by rules chosen by eye
  (`scripts/art/props/mark_glow.py`), so a new lamp is marked by hand.
- A project's font has no language. A game in Japanese and Chinese with fonts of its own shows one language's forms in both.

**Memory and speed**
- The NVIDIA driver (620.85.02) keeps about 300 bytes for every frame drawn off screen and never frees them. With a window it doesn't
  happen, so it concerns long scripted runs only.
- About half the frames on the software renderer take two to three times as long as the others; the reason is unknown. Only tests and CI use it.
- The editor keeps every model it has loaded until the project is closed. While another project is opened, the pictures of both are held.

**The editor**
- The dialog box's preview may show the look before the last change for a moment.
- The project check knows only the names of the clips of a model that isn't loaded, so a clip its skeleton can't play is said once it is.
- The GitHub repository is still called `Shadowrom2020/rustpg2d`, and links name it so.

**Never tried**
- The game and the editor on a real Windows machine (they ran under Wine), one without a Vulkan driver among them.
- Games exported for Windows and macOS on those systems, apart from a Windows export under Wine.
- The 3D scene on a Mac, beyond CI's package run on a virtual device.
- Sound by ear in scripted checks: they run muted.
- Torn-off windows with two monitors, under Wayland and on macOS. File dialogs and the search for a Japanese or Chinese font on Windows and macOS.
- The *Generate art* page with a real Meshy job; the agents' tool ran some.
