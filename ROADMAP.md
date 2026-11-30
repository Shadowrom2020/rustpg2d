# R(ust)PG2D roadmap

Planned features of R(ust)PG2D, grouped into themed releases, with the design decisions and the
code hook points already worked out so that a session can start an item without re-exploring the
codebase. What is shipped is in [CHANGELOG.md](CHANGELOG.md); the rules for branches, versions
and releases are in [AGENTS.md](AGENTS.md); coding and verification rules in [CLAUDE.md](CLAUDE.md).

Status marks: `[ ]` open · `[~] feature/<branch>` in progress · `[x]` done, waiting for the release.
Shipped versions are not listed here: CHANGELOG.md is their record.

## Compatibility until 1.0.0

The user's policy (2026-11-16): until 1.0.0, compatibility is wanted but not absolute.

- **Stay compatible where it is reasonable.** The usual rules come first. Append new enum
  variants, give new fields serde defaults, put new map object fields in `Meta`, and add a
  fixture of the last release when a format changes. Most items below need nothing more.
- **Break compatibility only when it costs too much.** That means keeping it would take more
  work than the feature itself, would bend the feature's design (two ways of storing one thing,
  dead fields), or the feature can't be built compatibly at all.
  - The break is part of the item's engine proposal, so the user agrees to it before the work
    starts.
  - The item records the break in a *Decided while building* paragraph.
- **A break comes with a way across where possible.** The editor converts older projects on
  open, with a backup, as `migrate.rs` and `convert_tiles.rs` already do.
  - What can't be converted (usually save games) goes on a **Breaking:** line in the release's
    CHANGELOG section.
  - The manual says what creators have to do.
- **From 1.0.0 on, compatibility is a hard rule again** (see the *1.0.0* section):
  - everything made with any 1.x release loads in later 1.x releases;
  - every format change comes with a migration step;
  - script functions are deprecated rather than removed until 2.0.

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
5. **Compatibility** follows *Compatibility until 1.0.0* below. The default is still CLAUDE.md's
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
   user's request of 2026-11-26), then what its testing by hand turned up (*Finishing touches*,
   0.36.1, 2026-11-30), then the project looked over for what can be easier, faster and less
   fragile (*Solid ground*, 0.36.2, the user's request of 2026-11-30), then a way in for new
   creators, then the platforms
   (*Everywhere* moved to just before 1.0.0 on 2026-11-23, the user's decision).
6. **1.0.0:** the formats freeze.

Each version has a theme, and items may move between versions.

Almost every item below changes the engine. The user agreed to the direction with this roadmap,
and each item's *Engine* line names the addition. When an item starts, confirm its details with
the user in a short plan before changing Rust code (CLAUDE.md, *Content first*). Build whatever
can be content as content: the library and example parts of each item.

## 0.35.0 — A New View

Scripts without code, and the move from top-down to an isometric 2.5D view in the tradition of
the western RPGs (Baldur's Gate, Planescape: Torment).

- [x] Visual scripts — `feature/visual-scripts-model`, `feature/visual-scripts-canvas`,
  `feature/visual-scripts-groups`

  **Goal.** Creators who don't write code build script functions from nodes: function nodes with
  input and output connectors wired together, turned into Rhai automatically. Node groups become
  new functions. (The user's request, 2026-11-23; answers in the session: nodes to Rhai only, its
  own mode tab, merge each part after CI.)

  **Design.**
  - **The asset:** a *visual script* (`defs/visual_scripts.ron`) is one script function: its id
    (the Rhai function's name), a label, parameters and an optional return value, the nodes (kind,
    position, the values typed into unconnected inputs) and the links between their pins.
  - **Pins:** flow pins (white: what runs next) and value pins typed *number*, *yes / no*, *text*,
    *list*, *options* or *any*; text pins that name something (an item, a sound, a map…) offer the
    project's ids as the API table's argument kinds do.
  - **Nodes:**
    - every script API function (the API table, grouped by the manual's sections): functions without
      a result are steps on the flow; queries (`has_item`, `flag`, `player_hp`) are value nodes
      without flow pins; the few with a result that also act (`check`, `roll`, `give_item`,
      `take_money`…) are steps with a value output;
    - flow: *Start* (the parameters), *Return*, *If*, *Sequence*, *Repeat* (with the count), *For
      each* (a list);
    - values: a typed value, maths, comparisons, and / or / not, joining texts, local variables
      (set / get);
    - calls of other visual scripts (groups) and of text script functions by name;
    - comments.
  - **Rhai:** every visual script becomes a `fn` in `scripts/visual_scripts.rhai`, written whenever
    the definitions are saved (marked generated: edit the nodes). Value nodes are written into the
    expressions that use them, a value used twice or made by a step goes into a `let`. The game
    runs it like any script: triggers, hooks, menus, spells and plugins call visual scripts by name.
    Nodes only turn into Rhai, not back; *Convert to text script* moves a function into a text
    script for good.
  - **Checks:** missing inputs, loops in values, types that don't fit, a name taken by the API or
    another function: shown on the nodes and in *Problems*; such a script is written as a stub
    that does nothing (with a warning in the log).
  - **The editor:** a *Nodes* mode tab: the visual scripts on the left; the canvas (pan, zoom,
    drag nodes, drag from a pin to another to link, right-click or Space for the node palette with
    search, Delete, undo, copy / paste); the selected node's inputs and the generated Rhai on the
    right.
  - **Groups:** select nodes, *Group into a function*: a new visual script with the cut links as
    its parameters and (at most one) result, replaced by a call node; *Open* goes into it.
  - **Renames and the library:** ids typed into node inputs are references (renames rewrite them,
    library export carries them), a visual script travels as an asset with the scripts it calls.

  **Engine.** `visual.rs` (model, node catalogue, code generation, checks), the defs file and its
  plumbing (project, release, library, refactor, agent server kinds), return types and the
  "acts" mark in the API table (a test checks them against Rhai's own signatures). The game's
  runtime is unchanged.

  **Example.** A few library functions rebuilt as visual scripts (e.g. a fountain that heals
  once, an ability check that opens a door), used in the example project.

  **Progress.** Part 1 (`feature/visual-scripts-model`): the asset, the code generation, the
  checks, renames and library, return types in the API table; agents write visual scripts with
  `upsert_def` (kind `visual_scripts`). Part 2 (`feature/visual-scripts-canvas`): the *Nodes* tab (list, canvas, palette, typed
  values, problems, the Rhai beside it, *Convert to text script*), Problems and quick search,
  manual chapter 20. Part 3 (`feature/visual-scripts-groups`): *Group into a function*
  (`visual::group`: parameters from the links coming in, one flow in and out, at most one result),
  *Open*, copy / paste / duplicate; the example's `ansel_blessing` and `rat_defeated` rebuilt as
  visual scripts (and in the starter library); visual scripts travel through the library as assets
  (a trigger running one brings it, it brings the text functions it calls).

  **Verify.** Unit tests of the code generation (every node kind, nesting, groups) that compile
  the result with Rhai; editor UI test of the canvas basics; the example's visual scripts run in
  autoplay; editor screenshots of the Nodes tab.

- [x] Isometric view — `feature/iso-view`, `feature/iso-editor`, `feature/iso-props`,
  `feature/iso-walls`

  **Goal.** The game and the editor show the world isometric instead of top-down: diamond tiles,
  upright characters, buildings and furniture seen from the south-east and above. (The user's
  request, 2026-11-23; answers in the session: isometric **replaces** top-down, diamond tiles,
  buildings and furniture as rendered 3D models, a look study first.)

  **The look study** (2026-11-23, a throwaway copy in the scratchpad, no repository change):
  - Turning the game's `Camera2D` 45° and squashing it to half height projects everything drawn
    flat: the painted ground, flat decorations, rugs, bridges, the fight's grid and areas, the
    light map, and mouse picking (through the camera's inverse).
  - Upright things (characters, trees, lanterns, stalls) drawn unturned at their projected feet
    and sorted by `x + y` look right; round things (trees, rocks, barrels) work as pictures.
  - Characters only need the model camera at 30° (was 20°) and turned 45°.
  - The 11 example buildings as voxel houses on their props' footprints, rendered from the same
    angle, sit right in the village and hide what is behind them.
  - Found: interior wall pieces and counters become staircases; HP bars and other overlays are
    squashed; one sort point per building fails beside its sides; keys move along the map's
    axes; characters look small at zoom 1.

  **Design.**
  - **The world doesn't change:** square tiles of 32 px, maps, collision, pathfinding, the
    fight grid, zones, events, scripts and saves stay as they are. Only drawing and input change.
  - **The projection:** world (x, y) to screen (x − y, (x + y) / 2), so a tile is a 64 × 32
    diamond at zoom 1; characters and models are rendered at the same scale. Flat things
    (ground, flat decorations, rugs, grid, areas, lights, weather on the ground, fog of war) go
    through the projected camera; upright things are drawn at their projected feet in one
    batch (positions transformed on the CPU, not a camera per object as in the study).
  - **Depth order:** characters, projectiles and small props by `x + y` of their feet; props
    with a footprint (buildings, counters, beds) by their footprint box against the others (the
    usual isometric box order), so a character beside a building's side is drawn right.
  - **Upright overlays:** HP bars, names, speech bubbles, quest markers, damage numbers, the
    aim cursor's labels stand at the projected point above the head.
  - **Controls:** keys and the stick move relative to the screen (up = up the screen, the map's
    north-west), with eight facings drawn (the saved `Facing` stays four values; the renderer
    already turns walkers in eighths). Click to walk is unchanged.
  - **Characters:** the model camera at 30° and turned 45°; the atlas caches the same way.
  - **Props as 3D models:** `PropDef.model` (a static `.glb`) is rendered by the character
    renderer (cel shading, palette, outline) from the isometric angle and cached in the atlas;
    each state can name its own model. A placed prop turns in four steps (a decoration's
    `rotation` in the map's `Meta`, `flip` read as a quarter turn on old maps). Props without a
    model keep drawing their picture upright, so old projects still show everything.
  - **Walls and interiors:** wall sets (`PropDef.pieces` by neighbour mask) get one 3D segment
    per piece; walls south and east of the player, within a few tiles, are cut down to a low
    stub (or shown see-through, an option), so rooms read like the classic isometric interiors.
  - **The editor:** the map canvas uses the same projection for drawing, painting, placing,
    zones (diamond outlines), selection, regions, structures and the schedule editor; a
    *View › Top-down* toggle keeps a flat overview for painting large areas. The world map
    screen and the minimap stay top-down overviews.
  - **Map edges:** filler props (`black_void`, `dungeon_void`) are flat, so a room's floor ends
    in a straight diamond edge (upright, they made the zig-zag seen in the study); the map's
    border fades into the background over about a tile, as the old games' areas did.
  - **Old projects:** nothing is converted on disk; their square-cornered pictures stand upright
    until a model replaces them. Library assets keep their ids, so *Update asset library* brings
    the new models; *Problems* lists props shown as pictures that look square-cornered (their
    footprint is wider than a tile).

  **Engine.** `render/mod.rs` (the projection, upright batch, depth order), `runtime/mod.rs`
  `draw` and `camera`, overlays (`barks.rs`, `markers.rs`, `quests.rs`, `turns/ui.rs`,
  `juice.rs`), `runtime/input.rs` (screen-relative moves), `render/model.rs` (elevation, the
  turn, static prop models, four rotations), `decor.rs` + `map/io.rs` (`rotation` in `Meta`),
  `defs.rs` (`PropDef.model`, per-state models), the editor's `canvas.rs` and tools. Autoplay
  `status` prints `view=`; the map files' format is unchanged.

  **Progress.** Part 1 (`feature/iso-view`): the game's projection (`render/iso.rs`: ground camera,
  upright cameras at the feet, depth order with footprints), overlays standing or placed above the
  feet, screen picking of entities, keys / stick / fight cursor / photo camera along the screen,
  figures at 30° turned to the diamonds, flat filler props, the border fade, `status view=`.
  *Decided while building:* each standing thing is drawn through its own upright camera (one draw
  call each) instead of a CPU-transformed batch: their drawing code keeps its world coordinates.
  Part 2 (`feature/iso-editor`): the editor's canvas through the same view (tools, zones, previews
  and the grid on the diamonds; entities, decorations, ghosts and outlines upright in depth order;
  picking on the screen; arrow keys and dragging along the screen), *View › Top-down* (I).
  Part 3 (`feature/iso-props`): `PropDef.model` / `PropState.model` drawn through the figure
  renderer (`Assets::draw_prop`, origin at the hitbox's middle, frames grown for wide objects),
  `PropDef.turns` (pictures from four sides), turns by the placed prop's `facing` and, for
  decorations, the two high bits of `Decor.state` (`Decor::turn`; *decided while building*: the
  map format and older readers stay as they are), hitboxes turned, R in the editor.
  Part 4 (`feature/iso-walls`): `PropDef.block` draws walls and counters as boxes on their hitbox
  with their picture on the faces (`iso::draw_block`), ordered by the whole footprint, cut to a stub
  in front of the hero (`iso::hides`); the library's and the example's walls and the counter are
  blocks. *Decided while building:* blocks instead of a 3D model per wall piece (no art needed, the
  existing wall pictures become the faces; kit-made wall pieces can still come with the art); the
  cut-away is always a stub (no see-through option yet).

  **Verify.** Unit tests of the projection (world ↔ screen round trip, picking) and of the
  depth order (a character beside a building's side, behind it, in front of it); autoplay on a
  scratch copy: walking with keys in all eight directions, a fight with areas, a night with
  lights, an interior with cut walls, an old project with pictures only; editor scripts painting,
  placing and selecting on the projected canvas; screenshots of each.

- [x] Isometric art with Meshy — `feature/iso-art-pilot`, `feature/iso-art`

  **Goal.** The starter library's and the example's ground materials, buildings, props and
  nature for the isometric view, made with Meshy where it is strong. (The user's request,
  2026-11-23.)

  **The look** (the user's choice after the pilot, 2026-11-23): painted and more realistic, still a
  bit retro, like the Infinity Engine games. Buildings and props are pre-rendered with light: a
  sky and a high warm sun from the north-west, soft shadows cast on the ground and kept in the
  picture, at twice the world's pixel density. Ground materials are painted textures; trees,
  rocks and plants are painted pictures at the same angle and light; the kit's figures get
  smoother shapes and painted textures (item *Painted figures* below).

  **The pilot** (304 credits): the red cottage and the chapel, a market stall, well, anvil,
  tavern table, bed and cart, and grass, cobblestone, wood floor and water. Concepts drawn from
  a voxel blockout (angle, footprint, door side) and the old picture (materials) keep shape and
  door; Meshy's models fit automatically (squared to the grid, the side facing south chosen by
  comparing the outline with the concept). Learned: props sized by guessed footprints come out
  small (the well), so props get a real size in metres against a 1.75 m character; Meshy's
  textures carry their own light, so renders add light gently (no studio shading on top); the
  outline can't tell a symmetric house's front from its back, so the colours are compared too;
  the grass needs another try.

  **What Meshy makes, and what not** (the library's 247 props and 46 materials, counted
  2026-11-23):

  | Kind | Count (example) | Route | Credits each |
  |---|---|---|---|
  | Buildings | 11 (11) | concept picture (2 tries) + image-to-3D | 4 + 4 + 30 = 38 |
  | Props with corners: stalls, furniture, workshops, carts, wells, statues, signs… | 70 (67) | concept picture + image-to-3D | 4 + 30 = 34 |
  | Ground materials | 46 (30) | painted texture from the current one, made seamless, up to 256 px | 6 |
  | Modular pieces: walls, roofs, fences, doors, railings, stairs | 74 (48) | the figure kit, by script (they must line up on the grid exactly, Meshy's models don't) | 0 |
  | Round or thin things: trees, rocks, plants, barrels, lamps, signposts | 82 (56) | painted pictures: image-to-image from the current picture, at the isometric angle and light | 4 to 6 |
  | Variants (chairs, stools and beds per facing, trapped / locked chests) | 10 | turns and states of one model | 0 |

  **Budget.** About 418 (buildings) + 2,380 (props) + 410 (nature) + 276 (materials) = 3,484
  credits, plus about 15 % for redraws: 4,000. The account has 5,476 after the pilot
  (2026-11-23). Spending always asks first: every batch's cost is shown and confirmed.

  **The pipeline** (`scripts/art/meshy/`, beside the character scripts; key and work folder as
  there):
  - `iso_cast.py`: each asset's id, kind, footprint (from the prop's hitbox), height class and
    description; the current top-down picture is its reference.
  - **Concept:** image-to-image (Nano Banana 2.1) with the current picture and the style
    references (the approved pilot building, a kit figure rendered isometric): "isometric
    three-quarter view from the south-east, 30° from above, medieval fantasy, painted
    textures, one object centred on plain white, no ground, no shadow"; buildings with the
    door in the middle of the front (south) wall, where the map's portal is.
  - **Model:** image-to-3D (`should_texture`, `should_remesh`; 3,000 triangles for props,
    8,000 for buildings, under the engine's 32k vertices per piece).
  - **Fit** (Blender headless): squared to the grid, the side facing south chosen by outline and
    colours against the concept, scaled to its size in metres (buildings: to their footprint),
    standing on 0, the origin at the front edge's middle (the decoration's point), compacted.
  - **Render** (Blender Cycles, headless): the isometric camera, sky and sun, a ground that only
    catches shadows, at 2 pixels per world pixel; the picture's anchor (where the decoration's
    point lies) is written beside it. Props that turn get four pictures. The engine draws them
    like any picture with an anchor, so the game needs no lighting of its own for them.
  - **Materials:** painted, made seamless (cross-faded with a half-turned copy), 64 to 256 px so
    the repeat isn't visible.
  - **Nature:** image-to-image from the current picture with the rendered props as style
    references (angle, light, shadow), background removed, anchored at the foot.
  - `gen.py`'s state file keeps every task id: a rerun never pays twice.
  - **Apply** through the editor's agent server (`write_asset`, `upsert_def` with the model,
    `library_send {replace: true}`), the starter history regenerated.
  - **Look check:** `model_sheet` renders each batch isometric in four turns as a contact sheet;
    a model that doesn't fit is redrawn once, then built by the kit instead.
  - **Order:** the pilot, then the example's buildings and props, then its materials, then the
    library-only assets.

  **Editor.** *Assets › Generate art…* gets a *Prop / building* kind with the same steps
  (concept, model, fit), so creators make their own props the way the library's were made.

  **Example.** All its buildings, props and materials replaced under the same ids (maps keep
  their placements; buildings' footprints are their hitboxes, so collision and portals stay);
  interiors rebuilt with kit walls.

  **Verify.** Every model passes `model_check`; the example's maps screenshot isometric
  (village, forest, the tavern, the mine) and played through in autoplay; *Update asset
  library* on a scratch copy of an older library brings the new models.

  **Changed 2026-11-24 (the user's choice).** Ordinary buildings are no Meshy models: they are
  built from parts in the editor (cheaper, and creators make their own; the chapel too, see below).
  One-offs (the windmill, the bell tower, the watchtower), props with corners, nature and the ground stay with
  Meshy (about 3,000 credits); fences, walls, railings and stairs are kit pieces. The figures'
  retexture waits until the account is topped up.

  **Progress.** Part 1 (`feature/buildings`): `PropDef.building` (`BuildingShape`: walls on the
  hitbox, gable / hip / shed / flat roofs, tiled pictures, doors, windows, chimneys) made into a
  still 3D model by `building.rs` and drawn like a prop's model; the prop form's *Building* section
  (plan with clicks, live preview, *Copy the look of…*); the example's and the library's ten houses
  and the chapel as buildings with the existing wall and roof pictures (the pilot's Meshy chapel was
  tried: its texture smudges the door and the stained glass; big models keep 512 px textures). *Decided while building:* one generated model per building prop instead of
  tile pieces, so maps, hitboxes and portals stay; the editor can't run Blender, so the engine
  builds the mesh. The example's interiors got thin back walls (library `*_thin` / `*_thin_side`
  props; the old two rows of wall blocks became black filler) and the *Front Door* became a thin
  block that covers a building's own door (the user's feedback, 2026-11-24). Part 2
  (`feature/cover`): ground shadows of still 3D models, the see-through cover (props in front of the
  hero, companions and nearby foes fade); part 3 (`feature/fences`): fences and hedges as thin
  blocks along their line (*decided while building:* blocks with the existing pictures instead of
  kit 3D pieces: they line up exactly and need no art). Part 4 (`feature/iso-art-batch1`, the
  user's choice of a smaller first batch, 2026-11-24): the windmill, the bell tower, three stalls,
  the notice board, the statue and the bench (280 credits: 10 concepts at 4, 8 models at 30; balance
  5,146), plus the pilot's well, anvil and tavern table; the scripts and results are kept in
  `scripts/art/meshy/work/iso_batch1/` (git-ignored). *Learned:* concepts whose front faces east
  (the bench, the notice board) need a quarter turn after fitting; hitboxes stay, the model's front
  edge goes to the feet. The user decides how to go on: "do 1 and 2" (the rest of the props, then
  nature and ground). Part 5 (`feature/iso-art-props`): 40 more props and 6 state models (1,564
  credits; balance 3,582); turned copies for chairs, stools, beds, the chest variants and the east
  gate; flames stay pictures. *Learned:* the outline can't tell a chest's front from its back, so
  every model is checked by eye against its concept (four needed a manual turn). Part 6
  (`feature/iso-art-nature`): 72 painted pictures and 18 state pictures (368 credits; balance 3,214),
  cut out, scaled to the old picture's height, the foot at the frame's bottom middle. The pictures' shadows came later (`feature/picture-shadows`: drawn at run time, the picture
  sheared along the sun, rather than baked: no anchor field needed). Part 7 (`feature/iso-art-ground`): 42 painted ground textures
  (172 credits incl. a second grass; balance 3,042) from the old tile repeated 4 x 4 as the
  reference, so every stone and plank keeps its size; 128 px, seamless by cross-fading with a
  shifted copy. Later parts (2026-11-24/25): ground shadows of 3D props and the see-through cover (#325),
  fences and hedges (#326), the east gate, wall torches and the mine (#331, #332), fences, posts, soil
  plots and crops as models (#333), structures edited and drawn as in the game (#334), obsolete 2D art
  and tools removed (#335-#337), pictures rendered from models (#339), the Build tool (#340, #341),
  pictures casting shadows (#342). Part 8 (`feature/iso-art-finish`, 252 credits; balance 2,686): the
  last top-down art painted (fire and light props per state, doors, cave mouth, dungeon bits), painted
  textures for every wall block and the buildings' walls, roofs, doors and windows, a livelier grass,
  rock cliffs; the pilot's cart and market stall as models; the library's town house, brick shop,
  watchtower, lookout tower, dungeon rooms, prison cell, fences and hedge rebuilt; tile-era pieces
  retired. Part 9 (`feature/art-prop-kind`): *Generate art* gets the *Prop / building 3D model*
  kind (concept, image-to-3D, stood on the ground and sized to the hitbox in the editor: no Blender
  needed). Done 2026-11-25. Afterwards (`feature/iso-weak-spots`, 16 credits; balance 2,670): plaster
  textures repainted, railing and prison bars as kit-built 3D pieces, rock cliffs as a rocky 3D tile,
  picture shadows starting under the painted thing (props seemed to float).

- [x] Painted figures — `feature/painted-figures`

  **Goal.** Characters that match the painted, lit world while keeping what the kit gives:
  one shared skeleton and clips, swappable hair, beards, outfits and worn armour, the creator's
  choices. (The user's choice, 2026-11-23: kit figures painted, not Meshy characters and not the
  voxel look.)

  **Design.**
  - **Shapes:** the kit builds bodies and pieces as smooth low-poly meshes (lofted limbs, torso
    and head shapes on the same joints) instead of voxel blocks; builds, slots and piece names
    stay, so definitions, saves and the creator keep working.
  - **Textures:** each body and piece gets UVs from the kit and a painted texture from Meshy's
    retexture with the original UVs kept (a style prompt plus the pilot's renders as style
    reference), so the texture fits the skinned mesh the kit wrote. Colour features keep working:
    the recolour maps the texture's shades of a feature onto the chosen colour.
  - **Light:** the character renderer lights figures like the pre-rendered props (sky, sun from
    the north-west, soft shading, a soft shadow), at the isometric camera (30°, turned 45°).
  - **Monsters:** the kit's creatures get the same treatment (smooth shapes, painted textures).

  **Engine.** `render/model.rs` (textured lighting instead of the cel step, the shadow), the kit
  scripts (`kitlib.py` smooth meshes and UVs, `figure.py`, `creatures.py`), a retexture step in
  `scripts/art/meshy/`.

  **Progress.** Part 1 (`feature/painted-figures`, no credits): the kit's shapes smoothed by Blender
  after the voxel build (`scripts/art/kit/smooth.py`: welded, remeshed, Laplacian-smoothed; hair,
  beards and hats together with a plain head of their size; a fallback to gentle smoothing, then to
  voxels, where a thin part would melt; colours by the nearest voxel face, weights carried over),
  applied to the library and the example; soft lighting in the model shader, a softer outline, a
  shadow under figures. *Decided while building:* smoothing the voxel sculpts instead of lofting new
  shapes in `kitlib.py`, so every build, piece and creature stays as it is designed. Next: the
  painted textures (Meshy retexture with the original UVs: needs the kit to write UVs, and credits).
  Part 2, the painted textures, was tried and dropped (2026-11-26, the user's decision; 20 credits,
  balance 2,634): the human head and the commoner's clothes got UVs (Blender smart project) and a
  Meshy retexture with the original UVs (10 credits each). At the game's size (about 70 px) the gain
  was small: Meshy's painting added folds, a collar and a belt but moved the colours (the blue tunic
  went dark teal, the face darker), and the kit's own colours with only Meshy's light and shade
  looked almost like the plain figures. The item ends with part 1.

  **Verify.** Kit tests (manifest, vertex limits); `model_sheet` contact sheets of every build
  and piece; autoplay: the creator with hair and outfit choices, equipped armour shown, a fight;
  screenshots next to the painted props.

## 0.36.0 — The Studio

The editor rewritten from the ground up, on a new foundation, to be the best possible place to
make a game in (the user's request, 2026-11-26: "the editor works, but is not intuitive and the UI
lacks convenience"). Everything old goes; libraries, architecture and compatibility may change.

**Decided with the user (2026-11-26).**
- **Foundation:** the editor is an eframe application (the current egui) drawing with wgpu. The
  engine's renderer leaves macroquad, so that the game draws inside the editor (map views,
  previews, a play panel) and the editor is no longer held at egui 0.31 by `egui-macroquad`.
- **Older projects:** the new editor opens projects saved by 0.35, through one conversion. Every
  converter for older versions is removed. 0.35 is the bridge: an older project is opened and
  saved there first. (Corrected 2026-11-30, the maintainer's word: 0.35.0 stays an alpha, and
  `v0.35.0-alpha.1` is the bridge version; no 0.35.0 final is cut.)
- **Sharing:** one pack format, and online sources the editor browses and installs from.
- **One long-lived branch,** `feature/studio`, merged into `master` once at the end (an agreed
  exception to AGENTS.md's short-lived branches).
  - A draft pull request into `master` is opened with the first push, so CI runs on every push.
  - `master` takes only bugfixes meanwhile; merge `master` into the branch after each.
  - The parts below are worked in order, each on this branch. A part is done when the branch
    builds, passes clippy and the tests, and its *Verify* is done; mark it then.
  - The old editor does not survive part 1 (it needs macroquad). Until the new one can do the
    work, look things up in the old code on `master` (`git show master:crates/editor/src/…`) and
    edit example content with a 0.35 editor in a `master` worktree, merged in as above.

**What every screen is judged by.**
1. **One workspace, no modes.** Maps, assets, scripts and settings are documents in tabs, side by
   side; panels are arranged freely and remembered.
2. **Found in two clicks, without searching.** Everything has one obvious place in the Project
   browser. Searching (Ctrl+P) is the shortcut, not the only way.
3. **Every reference is a link.** Wherever an id is shown it has a picture, opens on a click, and
   its picker can create what is missing in place.
4. **Every operation is a command:** it has a name, can be undone, can get a shortcut, and is
   reachable from the command palette, the editor script and the agent server alike.
5. **Work is never lost:** one undo history, a working copy saved as you go, recovery after a
   crash, *Undo* on a toast instead of "Are you sure?".
6. **Help is where the creator is:** every field explains itself, every empty place says what to
   do next, every problem is shown where it is and offers its fix.
7. **Seen as the game shows it:** every preview is drawn by the game's own renderer, and the game
   plays inside the editor.
8. **Old concepts leave the UI:** nothing is offered that the isometric, 3D-figure, SRD engine no
   longer uses.

Read the current documentation of eframe / egui, wgpu, winit and the audio library when part 1
starts and pin the versions then (looked up on 2026-11-26, APIs not read: egui / eframe 0.37,
wgpu 30, winit 0.31 beta, kira 0.12). wgpu's version is the one `egui-wgpu` uses.

- [x] Part 1: The engine on wgpu — `feature/studio`

  **Goal.** The engine draws, plays sound and reads input through a layer of its own instead of
  macroquad: the game looks and plays as in 0.35, and can be drawn into any number of views inside
  another application.

  **Design.**
  - **A new crate, `crates/gfx`:** the window and its events (winit), drawing (wgpu), text
    (fontdue, the rasteriser macroquad used, so glyphs keep their pixels), sound (kira; `lewton`
    still decodes music for the gapless loops of `audio.rs`), keys, mouse, touch and gamepads
    (`gilrs`; the browser's Gamepad API on the web), and files (`sys.rs`).
  - **Port by a look-alike API.** The runtime's calls keep their names and meaning
    (`draw_rectangle`, `draw_line`, `draw_circle`, `draw_triangle`, `draw_texture_ex`, `draw_mesh`,
    `set_camera`, `render_target`, `Texture2D`, `Image`, `Color`, `Rect`, `Vec2`, `KeyCode`,
    `get_time`, `screen_width`…), offered by the engine over a *current frame* (what is being drawn
    into, with which input). The runtime's files change their imports, not their logic. Tidying the
    API afterwards is not part of this item.
  - **The game is handed its world:** `Game` takes its input and its render target from the
    caller (`screen_width` is the target's width), so several games and views can live in one
    process, and none needs a window. The game binary is a winit loop around it; autoplay's input
    injection is the same path.
  - **Shaders in WGSL:** the painted ground (`render/ground.rs`), the figures' cel shader and
    outline (`render/model.rs`), the light map (`render/lighting.rs`), picture blend modes
    (`runtime/pictures.rs`), the screen effects (`runtime/juice.rs`) and the one in
    `runtime/mod.rs`. CPU skinning and the atlas pages of `render/model.rs` stay as they are.
  - **Web:** wasm-bindgen with wgpu's WebGL2 backend (WebGPU where the browser has it); the web
    side of `sys.rs` moves to web-sys (storage, the fetch of `data.pack`, the query string),
    replacing `web/mq_js_bundle.js` and `web/rustpg2d.js`; `xtask` builds the web runner (the
    bindgen step as a library, no tool to install). Rhai gets its default features back there.
  - **No software rendering for players:** a software adapter (llvmpipe, lavapipe, WARP) gets the
    existing message box, as today; `RUSTPG2D_ALLOW_SOFTWARE=1` lets tests and CI through.
  - **A device from outside:** `gfx` can be given the device and queue eframe created, and can
    make its own without a window (tests, the headless agent server's thumbnails).
  - **Screenshots:** autoplay `shot`, photo mode and save thumbnails read back from the target
    (no more vertical flip).
  - **Gone:** macroquad, miniquad, egui-macroquad, the `image` 0.24 pin and macroquad's own png.

  **Progress.** `crates/gfx` (device, the draw list, textures and render targets, materials in
  WGSL, cameras, shapes, text, input, the window loop on winit, sound on kira); the engine and
  the game on it (imports and the seven shaders; nothing else of the 101 files changed); the
  comparison set (`scripts/studio/shots.sh`, `compare.py`, `RUSTPG2D_FIXED_STEP`); the web game
  (wasm-bindgen, WebGL 2, `cargo xtask-web`, the browser's services in `gfx::web`). Done on the
  maintainer's word (2026-11-29), with two things never checked: a real Windows machine (DirectX
  12; Wine only) and somebody listening to the sound (on the desktop or in a browser). (`builds.yml`
  and `xtask dist` build the web pair; the manual CI runs of part 12 passed with it.)

  **2026-11-29: Rhai has its default features on every target again** (`crates/engine/Cargo.toml`:
  one plain dependency; the web adds Rhai's `wasm-bindgen` feature, which turns on getrandom's
  `wasm_js`, so hash seeds come from the browser and the clock from `performance.now()`); `std` +
  `no_time` are gone, so `timestamp()` / `.elapsed` work in the web game. The lock changes only for
  wasm32; wasm-bindgen stays at 0.2.130 (the xtask test passes). Verified: a probe script (floats,
  integers, maps, strings, sort, dice, `timestamp`) and the example's `ansel_blessing`,
  `drink_from_well` and `count_coins`, called through autoplay with `seed 1`, give the same texts,
  variables, flags, bag, rolls, HP and money on the desktop and in headless Brave (the web game
  exported with `export_web`); before and after on the web differ only in the clock. The runner is
  17,095,992 bytes after wasm-bindgen (52 KB less than before), 5.5 MB with gzip. Not checked:
  sound in a browser, a real graphics card in a browser (SwiftShader only).

  **Decided while building.**
  - **Draw calls wait for the frame's end.** macroquad sent them to the GPU at every camera
    change; the isometric view changes the camera per upright object. Each draw call keeps the
    projection it was made under, and one render pass is made per run of draw calls into the
    same picture. Clearing is an entry of the list.
  - **Everything is drawn into a picture** (`gfx::Screen`), which the window copies to its
    surface: the same path for the game, the editor's views and tests, and screenshots are a
    read-back. All pictures are `Rgba8Unorm` (no sRGB conversion, as OpenGL drew).
  - **OpenGL's conventions are kept where the engine counts on them:** render targets are drawn
    upside down (the engine's cameras and texture coordinates expect it), clip space depth is
    converted from -1..1, and the screen is drawn 1/128 pixel lower so that lines exactly between
    two pixel rows land on the row OpenGL chose (the UI's box outlines). `get_screen_data` still
    comes bottom row first and `export_png` still turns it over (so the note above about the
    flip is not done: tidying that API is left for later).
  - **macroquad's own code is reused** for shapes, text, the glyph atlas, cameras, colours and
    rectangles (MIT OR Apache-2.0; `crates/gfx/LICENSE-macroquad-MIT`), so layout and glyph
    pixels are the same. `quad-rand` stays as `gfx::rand`.
  - **Material shaders** get their declarations (uniform block, textures, vertex input) written
    in front by `load_material` from the declared uniforms, so a shader and its uniform layout
    can't disagree.
  - **X11 windows on Linux where there is an X server** (also under Wayland, through XWayland),
    as macroquad's were; `RUSTPG2D_WAYLAND=1` asks for a Wayland window. Measured on GNOME
    Wayland with the NVIDIA driver: a Wayland window waiting for the display misses frames (55 to
    59 a second with 40 ms hitches), and a covered one gets none at all, so a scripted run with
    the window behind others would stand still. Frames are drawn when the events are through;
    presenting waits for the display.
  - **The web game draws with WebGL 2 only,** not WebGPU: reading a picture back at once
    (screenshots, save thumbnails, photo mode) is a `readPixels` on wgpu's WebGL context
    (`Texture2D::get_texture_data`); wgpu's own read-back needs a turn of the browser's event
    loop, which the engine's callers don't give. WebGPU would need those callers to wait.
  - **32-bit indices into one vertex list:** WebGL 2 can't add a draw call's first vertex
    itself. Meshes still come with 16-bit indices (65,535 vertices each).
  - **The web runner is a pair** (`rustpg2d-game.wasm` + `rustpg2d-game.js`, written into
    `target/web` by `cargo xtask-web`: wasm-bindgen's second step as a library); the export
    copies both. The JavaScript files of `crates/engine/web` are gone: storage, the clock, the
    query string, gamepads, downloads and fetching are Rust (`gfx::web`). On the web the sound
    device opens with the player's first key or click (browsers allow it only then); loops
    started before (the music) start with it.
  - **The old editor** is out of the workspace (`exclude` in `Cargo.toml`, gone with it at the switch-over: there is none now) and stays in the tree
    to read until its parts are rebuilt.

  **Engine.** This part is the engine: `crates/gfx`, every `use macroquad` (101 of the engine's
  201 files, 82 of them in `runtime/`), `crates/game/src/main.rs`, `audio.rs`, `sys.rs`, `web/`,
  `release.rs` (the web export's files), `desktop.rs`, `glibc_compat.rs` checks, `xtask`
  (`dist`, the web build), the CI apt lines and the Flatpak permissions (ROADMAP step 11).

  **Verify.**
  - A fixed set of autoplay screenshots (title, village by day and night, a dungeon, a fight, the
    character window, a dialog, the shop, the map screen, weather) taken with 0.35 and with the new
    renderer, compared picture by picture; differences explained or fixed.
    *Done 2026-11-26 on Linux (Vulkan, NVIDIA): 18 pictures, both runners stepping a sixtieth
    of a second per frame (0.35 with a patched macroquad in a scratch worktree). The UI screens
    are identical; world scenes differ in 0.0-0.5 % of pixels, single pixels along rotated
    edges. No dialog or shop picture in the set yet.*
  - `status` frame times on the forest map, old against new (`RUSTPG2D_PERF=1`).
    *Done 2026-11-26 (debug builds, RTX 4060): both hold 60 frames a second with the worst
    frame near 20 ms. The CPU's share of a forest frame went from 4.7 ms (drawing, with a flush
    per camera change) to 0.8 ms drawing + 1.5 ms sending 1,377 draw calls in 6 passes; without
    vsync (`RUSTPG2D_VSYNC=0`) the forest runs at about 600 frames a second, the house at 4,000.
    `status` prints `gpu=CALLS/PASSES:MS`.*
  - `scripts/ci/smoke.sh` (the game half) passes; sound heard: music loop, a fade, footsteps.
    *The game half passes (2026-11-26); the editor's checks are skipped while there is no
    editor. Sound: the game opens its stream at the system's sound server and `status` shows the
    village music as a whole loop; nobody has listened yet.*
  - Linux (AppImage on Debian 12, glibc ≤ 2.34), Windows under Wine (try this first: Wine's
    graphics were fragile on this machine), the test Mac, the browser (headless Brave, saves kept
    across runs).
    *The browser: done 2026-11-26 (headless Brave on SwiftShader, the example exported with
    `cargo run -p rustpg2d-engine --example export_web`): the title screen draws as on the
    desktop, `status` and `shot` come out in the console, a changed option is still there in a
    second run with the same profile. Not checked: sound in a browser, a real graphics card
    (SwiftShader ran at 8 to 30 frames a second), the download size (the runner is 17 MB before
    compression, macroquad's was smaller).
    Linux: done 2026-11-26 in a Debian 12 container without a graphics card (release build):
    the game needs glibc 2.34 as before (five more math functions in `glibc_compat.rs`), refuses
    to start on the software renderer with a plain message, and runs on it with
    `RUSTPG2D_ALLOW_SOFTWARE=1`. Not checked: the packaged AppImage (there is no editor to
    package yet).
    Windows: done 2026-11-26 under Wine (MinGW build from a container): the game draws through
    Vulkan on the real graphics card, without the software-OpenGL workaround Wine needed
    before; its picture of the house matches Linux's. Not checked: a real Windows machine
    (DirectX 12).
    macOS: done 2026-11-26 on the test Mac (M2, macOS 27.2, Metal; a debug build made there):
    the game holds 60 frames a second in the house and the village, its picture of the house
    differs from Linux's in 0.2 % of pixels, and the new editor window shows the game in its
    panel. Handing a village frame to Metal takes about 5 ms there (0.3 ms with Vulkan on
    Linux): worth a look before big maps. Not checked: an exported `.app` (the export needs the
    editor), sound.*
  - Tests render without a window: one golden picture each for ground, a figure, text.
    *Done 2026-11-26 as one picture: `crates/engine/tests/headless.rs` loads the example's
    house, plays 90 frames without a window and compares the screen with
    `tests/golden/house.png` (ground, figures, text, the UI's skin). Skipped without a graphics
    adapter unless `RUSTPG2D_GPU_TESTS=1`; CI runs it on Vulkan's software renderer.*

- [x] Part 2: The editor core — `feature/studio`

  **Goal.** Everything the editor knows and does, without any UI: one place that the windows, the
  editor script and the agent server all work through.

  **Design.**
  - **A new crate, `crates/editor-core`** (no egui). The **workspace**: the project (settings,
    definitions), the open maps (loaded when first needed), the library, what is selected in each
    document.
  - **Commands.** Every change to the project is a command the workspace runs: *paint ground*,
    *place a prop*, *set a field of a definition*, *rename an id*, *install a pack*. A command has
    an id, a title, parameters, and leaves an undo record.
    - One history for everything, replacing the map's (`doc.rs`) and the definitions'
      (`db_undo.rs`). Undo in a document undoes that document's last change; a history panel
      shows all of it. Typing in a field stays one step (the coalescing of `db_undo.rs`).
    - Definition changes are recorded as patches (`mcp/patch.rs`), map changes as the edits of
      `doc.rs`.
    - The **command registry** lists them all: the palette, shortcuts, the script and the agent
      tools are generated from it or checked against it.
  - **Questions it answers:** search (`search.rs`), usages and renames (`refactor.rs`), the
    problems of the project, kept current as assets change instead of on request (`problems.rs`),
    unused assets (`unused.rs`).
  - **Services:** the project file and its working copy (`project_file.rs`), files changed on disk
    (`mcp/watcher.rs`), imports (models, pictures, sounds, fonts), thumbnails (rendered off screen
    by the game's renderer, cached by content), background jobs (art, packing, downloads).
  - **Three ways in, one behaviour:** the UI (part 3), the editor script
    (`RUSTPG2D_EDITOR_SCRIPT`) and the agent server (`mcp/`, moved here) issue the same commands.
    The agent server also runs without a window: `rustpg2d-editor --headless PROJECT --mcp PORT`.
  - **Editor data in the project:** `editor/` in the project file holds what only the editor
    needs (folders, tags, notes, favourites, layouts, where an asset came from). Exports leave it
    out.

  **Progress.** `crates/editor-core`, from the UI-free files of the 0.35 editor:
  - the workspace (`workspace.rs`: a project folder or file, several open maps each with its
    history, saving, the status line, the selection and view of the map worked on; with or
    without a graphics adapter), map documents (`doc.rs`), the definitions' undo (`history.rs`),
    renames (`rename.rs`), the project file, the editor's settings and recent list, repository
    mode, the starter library (`starter.rs`);
  - reference lists (`refs.rs`), search and usages (`search.rs`), the problems list
    (`problems.rs`), map operations tools and agents share (`mapops.rs`), 3D models
    (`models.rs`), the asset library's transfers (`library.rs`), Generate art's jobs (`art/`);
  - **the agent server** (`mcp/`, all 71 tools): it runs without a window, `rustpg2d-studio
    --headless PROJECT --mcp PORT`. The smoke client passes against it (reads, painting with
    undo, saving, pictures of sheets, writing art, definitions, placing, capturing a structure,
    sending to the library, a play-test); only `screenshot_map` answered then that it needs a
    window (since 2026-11-29 it is drawn on a graphics device without one, see below).
    `scripts/ci/smoke.sh` and CI run it.
  Tests on a scratch copy of the example, without a window: a change undone and saved leaves
  every file byte for byte, two maps stay open with their changes, a rename reaches maps and
  scripts and undoes; the 0.35 tests of the copied files (40 in all, among them "the manual
  names every agent tool").
  - **one history** (`timeline.rs`): the definitions' steps and each open map's in the order
    they were made, each with a name; *Undo* takes back the latest wherever it was, a document
    can undo its own latest change. Agents' writes are entries named after the tool.
  - **the command registry** (`commands.rs`): `Workspace::run("edit.rename", …)` /
    `run_line("map.open house")`; the first thirteen commands (save, undo, redo, rename, open
    and close a map, search, usages, the project check, reload, the agent server).
  (The editor script's command lines, the clean-up of unused files, structures' capture and the
  clipboard came with later parts; the Tiled and Aseprite imports were removed in part 11.)
  **2026-11-29: the part's open items.**
  - **The map view's operations are commands** (`editor-core/src/mapcmds.rs`, entries at the end
    of `commands.rs`; the registry went from 44 to 87): `map.place`, `scenery`, `row`, `scatter`,
    `paint`, `paint_line`, `paint_rect`, `fill`, `collision`, `zone`, `delete`, `duplicate`, `move`,
    `turn`, `align`, `replace`, `interactive`, `make_scenery`, `copy`, `cut`, `paste`, `waypoint`,
    `waypoint_remove`, `stop`, `stop_remove`, `spot`, `set` (an Inspector field by JSON pointer),
    `settings`, `link`, `save_structure`, `walls`, `room`, `house`, `roof`, `opening`,
    `take_opening`, `take_wall`, `hide`, `show`, `lock`, `unlock`, `open_structure`,
    `resize_structure`. Things are named by words (`e12`, `z3`, a name, `X,Y` = what stands on a
    tile, `PROP@X,Y` = scenery, `X,Y+WxH` = a region); without words a command works on the
    selection. They are in the palette and the editor script; the Map menu holds them in submenus
    (part 6).
  - **The agent tools are checked against the registry** (`mcp/coverage.rs`): `TOOLS` gives each
    agent tool (79 with part 4's `fields`) the commands it does or `Own(what it runs)`, `NOT_FOR_AGENTS` the reason for
    each command no tool does; the test `the_tools_are_checked_against_the_commands` fails on a
    tool without a line, a command in neither list and a name that is neither.
  - **Pictures without a window:** `--headless` asks for a graphics device (`gfx::init_headless`;
    a software renderer only with `RUSTPG2D_ALLOW_SOFTWARE=1`); with one it runs as `Gpu::Yes`
    and answers `screenshot_map` with `MapView::shot` between `begin_frame` / `end_frame`, and
    `model_sheet` / `model_check` work; without one it says why at the start and refuses as
    before. `editor_state` says `Pictures: drawn` or `Pictures: none`.
  - **Every command applied, undone and saved leaves the files byte for byte**
    (`crates/editor-core/tests/every_command.rs`, on a copy of the example). It found two faults,
    both mended: undo put removed scenery back at the end of the map's list (`remove_one` used
    `swap_remove`; `Edit::Decor` now remembers where removed pieces stood), and undoing a tag left
    an empty `editor/meta.ron` (`Meta::save` removes the file, and `editor/` when empty).
  The problems are still not checked again by themselves as assets change (the design's wish):
  part 3 decided against it (a check takes 90 to 150 ms on the example) and dims the list with
  *Check again* instead.

  **2026-11-28:** the file watcher no longer takes the editor's own save for another
  program's change when a change follows the save before it looks again (`file.save_all;
  edit.undo` in one frame showed the bar *Another program changed…*): saving the definitions
  and maps notes the files written (`Workspace::watch_note_defs`, the map's path after
  `save_doc`), where before only the defs being clean at the next look hid the save. Test
  `mcp::watcher::tests::a_change_right_after_saving_is_no_change_on_disk`.
  **2026-11-28, found by the walkthrough:**
  - A project folder becomes a project file only once it loads: a folder whose `project.ron` can't be read leaves nothing beside it (no `.r2dproject`, no working copy, no recent entry), and every message about a project's files names the file the creator can mend (`project_file::creator_words`: "inside My Game.r2dproject: maps/start.map", "project.ron, line 2"), never the hidden working copy.
  - A rename and *Use another…* stay written to the project at once (decided: holding closed maps and scripts as unsaved documents is a larger rebuild than the fix), but honestly: their messages say "(written to the project)", the leave question says so, and *Use another…* is undone with the files it wrote (`Extra::Written`), as a rename is by renaming back.
  - Verify: `a_folder_that_does_not_load_leaves_nothing_behind`, `working_copy_paths_are_said_in_the_creators_words`, `a_rename_is_written_at_once_and_undo_writes_it_back`, the undo part of `a_broken_reference_is_fixed_by_making_what_is_missing_or_taking_it_from_the_library`; in the window a broken folder opened from the home screen said "…/broken1/project.ron, line 2: Expected string" and left nothing, mended it converted and opened.

  **Decided while building.**
  - **Changes are observed, not funnelled:** forms and tools change the definitions directly
    and the history turns the difference into a step (as 0.35's did), so a widget needn't
    know about commands. Named commands wrap that for the palette, scripts and agents.
  - **Projects older than 0.35 are refused** with a message naming 0.35 already here (the
    converters themselves leave in part 11).
  - **The UI-free files of the 0.35 editor are copied over and adapted,** not rewritten: their
    tests come along. What they kept of the window is plain state on the workspace that the
    window fills in (`looking_at`, `asking`, the open script's text).
  - **Screenshots are answered by whoever draws** (`mcp_answer_shots` with a callback); the old
    way (frame the canvas, grab the window two frames later) is gone.
  - **A map command's step keeps the name its function gives it** (*Place Elder*, not *Place*:
    `Workspace::unname` in `timeline.rs`); its words name things by number, name, tile or region,
    and without words it takes what is selected (2026-11-29).
  - **No default shortcuts for the map commands:** the map view handles Delete, Ctrl+D and R
    itself, and a global binding would take those keys from text fields.
  - **Undone means byte for byte:** removed scenery goes back where it stood, and an empty
    `editor/meta.ron` is removed, so the byte-for-byte test can hold for every command.
  - **A new command needs its lines in two tests:** `mcp/coverage.rs` (a tool does it, or why
    agents go without it) and `tests/every_command.rs` (`UNDONE`, `UNCHANGED` or `NOT_RUN`).

  **Engine.** None beyond part 1. The crate takes over the logic of the old `app.rs`, `doc.rs`,
  `db_undo.rs`, `maps.rs`, `multisel.rs`, `clipboard.rs`, `structures.rs`, `search.rs`,
  `problems.rs`, `cleanup.rs`, `project_file.rs`, `files.rs`, `import/`, `art/` (jobs) and `mcp/`.

  **Verify.** Tests without a window: every command applied to a copy of the example and undone
  leaves the files byte for byte as they were; `mcp_smoke` against the headless server; the test
  that `13-ai-agents.md` names every agent tool passes with the 0.35 catalogue.
  - *Done 2026-11-29:* `tests/every_command.rs` walks the registry: 48 commands that change the
    project applied, saved (the files change), undone, saved (byte for byte), the setup undone
    too; 29 that change nothing run with the files unchanged; 10 not run, each with its reason.
    `map_commands_name_things_by_words_and_work_on_what_is_selected` covers the words, the
    selection and refusals; `the_tools_are_checked_against_the_commands`. `mcp_smoke 7795
    headless` passes every check and checks a map picture when a device is found (71,082 colours
    in the integration run; the CI smoke under its own settings drew pictures too); with
    `WGPU_BACKEND=dx12` (no device) `Pictures: none` and a plain refusal. In the window: a script
    ran `map.place`, `map.paint_rect`, `map.zone`, `map.walls stone_wall`, `map.set 30,40 /name
    visitor`, `map.move` / `map.turn visitor` and seven undos (History 7/0, then 0/7).
    Not checked: headless on a machine with only a software renderer and without
    `RUSTPG2D_ALLOW_SOFTWARE`, Windows and macOS.

- [x] Part 3: The shell — `feature/studio`

  **Goal.** The window creators work in: one workspace where everything is a tab, with the ways to
  get anywhere and do anything.

  **Design.**
  - **Layout:** the Project browser on the left, documents in the middle (tabs, split side by
    side), the Inspector on the right, Problems / Output / Help at the bottom, a status bar (save
    state, background jobs, problem counts). Docking with `egui_dock` or `egui_tiles` (choose when
    starting; it must tear panels off into windows). Presets (*Mapping*, *Writing*, *Data*) and
    the creator's own layout, remembered per project.
  - **Several windows:** any panel or document can be dragged out into an OS window of its own
    (a map on one screen, an item on the other). The asset library is a panel of this program,
    not a second process.
  - **Home** (no project open): recent projects with a picture of their title screen, *New
    project* (blank, the example, samples), *Open*, *Learn*, what is new in this version, the
    state of the starter pack.
  - **Overview** (the first document of a project): the game's card, a **checklist to a playable
    game** worked out from the project (a start map, a hero, a title screen, no problems, an
    export), the documents last worked on, a notes list.
  - **Getting around:** back / forward (Alt+Left / Right), breadcrumbs, pinned tabs, favourites
    (a star on any asset), *Go to anything* (Ctrl+P: maps, assets, script functions, characters on
    maps, dialog lines, settings, with previews), the **command palette** (Ctrl+Shift+P), a
    shortcut sheet with rebinding (from the backlog).
  - **Drag and drop:** files dropped on the window are imported by kind (pictures, `.glb`,
    sounds, fonts, packs); assets are dragged from the browser onto maps and into fields.
  - **Look:** a theme of its own (light and dark, a UI scale setting), one set of parts used
    everywhere: toolbars, property rows, cards, id chips, empty states, toasts with *Undo*.
  - **Settings** (the editor's own): appearance, shortcuts, saving, the agent server, the Meshy
    account, pack sources.

  **Progress.** `crates/studio` (binary `rustpg2d-studio` until it replaces the 0.35 editor), an
  eframe window (egui 0.37) on the engine's wgpu device, over `editor-core`'s workspace:
  - `shell.rs`: panels and documents as tabs that can be arranged (egui_dock): the Project
    browser on the left (the fixed groups with their kinds and counts, a filter), documents in
    the middle, Problems and History below; a menu bar made from the command list; the status
    bar (status line, saved or not, problem counts, frames a second);
  - the command palette (Ctrl+Shift+P; a command that takes words gets them typed after its id)
    and *Go to anything* (Ctrl+P, the core's search); Ctrl+S, Ctrl+Z, Ctrl+Y;
  - documents so far: the Overview with the checklist to a playable game, a definition (its
    usages as links, and its file entry as text until part 4's forms), a map (its facts until
    part 6's view), and **Play** (`play.rs`: the game in a tab, a `gfx::Screen` of the tab's
    size shown as an egui texture, the tab's keys and pointer as the game's input, 60 frames a
    second);
  - the agent server runs in the window too (calls between frames);
  - `RUSTPG2D_STUDIO_SCRIPT`: `wait`, `status` (`tabs=`, `focus=`, `history=`, `problems=`,
    `palette=`), `shot` of the whole window, `tab NAME`, `palette TEXT` / `goto TEXT` / `pick N`,
    `key`, `pause`, `resume`, `quit`, and any command line of the editor (`map.open village`).
  - **The home screen** (the Overview while no project is open, and its *Another project*
    section otherwise): *A new game* (its name, where it is kept: `~/rustpg2d/<name>` as a
    project file) makes a project and opens it: with *the basics from the asset library*
    unless that is unticked (ground to paint with, scatter sets, a wall and a fence, a hero
    who is the player's character, a few items and props, grass on the first map:
    `Workspace::start_with_basics`, the 0.35 wizard's starter assets), so Play shows a hero
    on grass at once; *Open a project* by where it is; the
    projects worked on lately; the bundled example in a packaged R(ust)PG2D. Another project
    opens in the same window (`Shell::switch_project`). *Close this project* leads back to the
    start. Where a new game is kept, a project
    file and a project's folder are also picked in the system's file dialog (*Browse…*, *A
    folder…*; a project picked opens at once), and so is the folder a game is published
    into. Started without a project (and not in a checkout with its example), the editor
    shows the home screen and nothing else.
  - **File dialogs** (`studio/src/pick.rs`, the `rfd` crate through the desktop portal on
    Linux, as the 0.35 editor's): a dialog runs beside the editor, which keeps drawing; who
    asked takes the answer by a key in a later frame; one dialog at a time (the buttons
    wait meanwhile); on macOS the dialog is modal. A scripted run and a test never open one:
    `pickanswer PATH` (`pick::answer_next`) says what the next answers.
  - **Unsaved changes are asked about** (2026-11-28, STUDIO_PLAN.md task 1): closing the
    window, *Close this project* (and *File › Close project*, which before closed the project
    under the open tabs without asking), opening or making another project with something unsaved
    (definitions, maps, scripts, painted pictures, a translation table) shows *There are changes
    that aren't saved* (a modal: `Shell::leave` with a `Leaving`, `leaving_ui`): **Save and go
    on**, **Don't save** (what isn't saved is dropped, the files stay as they were), **Stay**
    (also Escape). The window's close is cancelled while it asks (`ViewportCommand::CancelClose`).
    A script's `quit` never asks; `closewindow` is the window's close button, `leave` prints what
    is asked and `leave save|discard|stay` answers; the script's `project …` words still refuse
    while something is unsaved. The project file is also written when the editor ends
    (`on_exit`: before, it was written on a thread a moment after a save, and a quit at once
    could leave only the working copy).

  **2026-11-28:** the status line's message is cut short with an ellipsis where its right-hand
  part (saved, the problems' counts, fps) begins, the whole message on hover (seen at 900 x
  600). The Problems tab says *The project changed since this check.* with *Check again* and
  dims its list once anything changed after the check (a step of the history, an undo or redo,
  a script saved, files read again); the status bar's counts are dimmed then. The check is not
  rerun by itself: it took 90 to 150 ms on the example (dev build; 90 to 135 in a release build), a visible
  stall after every pause in typing. A fix from the list checks again at once and is no change
  since (`refresh_problems` notices the steps made before it first). Test
  `shell::ui_tests::the_problems_list_says_when_the_project_changed_since_its_check`.
  **2026-11-28:** the Overview's counts in words, *1 disease*, *3 3D models*, *1 UI skin*
  (`shell::count_of`, `lower`); the Project browser's group shows no cross that does nothing
  (egui_dock's disabled *close all tabs* cross is drawn transparent); started without a project
  the window has no Problems / History panel: it comes with the first project. Tests
  `counts_of_a_kind_read_as_words`, `the_problems_and_history_panel_comes_with_a_project`.
  **2026-11-28:** a definition's tab follows its rename (and back with the rename's undo) and
  closes when the definition is deleted (an undo that brings it back doesn't open it again; a
  map's tab and its events graph follow a map's rename too): the workspace notes what was
  renamed or deleted (`Workspace::gone`, also an agent's `delete_def`), the window's tabs follow
  once a frame and after each command. A tab whose definition went another way (its file
  changed outside) still says *… is gone (renamed or deleted)*. Without a project the status
  bar shows neither the problems' counts nor *saved*. Tests
  `a_definitions_tab_follows_its_rename_and_closes_when_it_is_deleted`,
  `the_status_bar_counts_problems_and_says_saved_only_with_a_project`; in the window
  `edit.rename item bread loaf` left the tab `def:item:loaf`, `defs.delete item potion force`
  closed its tab and `edit.undo` didn't open it; `project close` left only the fps.

  **2026-11-28, found by the walkthrough:**
  - The project check lists every quest's worries as the quest designer shows them (errors as errors, each leading to the quest, nothing doubled on the quest's tab), so Problems, the status bar, the Overview and the agents' `problems` agree with the quest's tab.
  - A new game from the basics checks with nothing to say: a piece (hair, beard, outfit) is warned about only when it fits none of the project's figures and is no item's shown style (the basics carry every body's pieces of the styles their items are shown as); the Problems list puts errors before warnings across areas, and more than 20 of a kind fold behind *and N more of this kind*.
  - Before its first check the status bar says *not checked* (a button that checks), and the window checks a project by itself a few frames after it opened (about 0.2 s on the example: every quest is told once, from what one gathering found).
  - No script word panics on missing words any more (a bare `publish` did, and `mapclick` with no map's tab shown made egui panic on a pointer at no place): the word table is `Studio::word`, and a test feeds every word alone and with one junk word through a frame of egui, and the map words with the map not shown.
  - Verify: `a_new_game_with_the_basics_checks_with_nothing_to_say`, `errors_come_first_and_many_of_a_kind_fold`, `the_check_lists_what_the_quests_tab_worries_about`, `the_status_bar_counts_problems_and_says_saved_only_with_a_project`, `every_script_word_survives_missing_words`; in the window `project new` checked by itself to `problems=0/0` (first frame: *not checked*), and the tester's quest with its giver taken away showed one error in Problems and on its tab.

  **Decided while building.**
  - The new editor grows in `crates/studio` (the old one keeps `crates/editor`, with the
    starter library's files, until the switch-over), over `editor-core` when that exists.
  - Its window is X11 where there is an X server, like the game's (`RUSTPG2D_WAYLAND=1`).

  **Engine.** None. New: `crates/studio` (the eframe application over `editor-core`), the dock,
  the theme, `ui.rs`' icon helpers carried over.

  **2026-11-28 (the comforts):** back and forward through the documents looked at
  (`nav.rs`: the arrows at the left of the menu bar, Alt+Left / Alt+Right, the mouse's side buttons,
  `view.back` / `view.forward`; a closed tab opens again, a map gets its selection back); toasts
  (`toasts.rs`: a step made by a command or by a button that changes much, with *Undo* while it is
  the latest step; refusals in red; typing in forms, map tools and workshop handles make none);
  *Edit › Preferences…* (`prefs.rs`: light / dark / as the system, the size of everything 75 to
  200 % with Ctrl+Plus / Ctrl+Minus / Ctrl+0, the editor's colours looked at in the light theme);
  every shortcut through one lookup (`keys.rs`: `Keymap`, the shortcut sheet with rebinding, clashes
  asked, only the changed ones kept, shown in the menus and the palette; F1, F5, F6, Ctrl+Shift+P are
  commands now; map tools' and the pixel editor's keys stay their own); the layout kept (`layout.rs`:
  the panels' places and sizes in the editor's settings, *View › Reset layout*). Tests:
  `shell::ui_tests::back_and_forward_go_through_the_documents_looked_at`,
  `a_deletion_is_said_in_a_toast_whose_undo_brings_it_back`,
  `the_preferences_set_the_theme_and_the_size_and_keep_them`,
  `a_shortcut_given_on_the_preferences_works_at_once_and_clashes_are_asked`,
  `the_layout_is_found_again_after_a_restart_and_reset`, `nav::tests`, `keys::tests`, `layout::tests`.
  In the window: nav 4/4, 2/4, 3/4; a deletion's toast undone; the village, an item, a script, a
  visual script, the events graph, the World view, a cut-scene in the light theme; panels moved,
  the editor restarted, the same. Not seen in light: the animation stage, the Play tab with a game
  running. (A definition's tab no longer stays open after the definition is deleted:
  `Workspace::gone`, used in `studio/src/shell.rs`.)

  **2026-11-29 (the rest of the shell, on the maintainer's word that every open item is built):**
  tabs torn off into windows of the system (`windows.rs`: egui viewports drawn at once on the same
  wgpu device, so maps and the Play tab draw there too; egui_dock 0.22 has only windows inside the
  dock area, so the shell turns those into viewports and notes a tab let go outside its window). A
  tab becomes a window when dragged out of its window, dropped where no group takes it, or with
  *Move to a new window* in its menu; it goes back with *Back into the main window* or when its
  window is closed; let go over another window it moves there. The windows are kept with the
  layout. Layouts per project, presets *Standard / Maps / Writing / Wide* and the creator's own
  under a name (*Window* menu; `layout.rs`). Breadcrumbs under the menu bar (group > kind > name,
  links). Pinned tabs (left of their group, no cross, not closed by *Close others*, back with the
  project). The Overview's *Last worked on* and *Notes*. Assets dragged from the browser into a
  form's reference field (`dragref.rs`: the right kind taken as one step, a wrong kind refused
  visibly). The menu bar folds what has no room into *More*. Pictures of the projects on the home
  screen (`pictures.rs`: the start map, drawn when a project is left or first saved, kept in
  `<config>/pictures`). The animation stage's strip in the theme's colours. Scripts send key
  chords (`press ctrl+shift+p`; Ctrl+C / X / V as copy, cut and paste events). Verify:
  `shell::ui_tests` (a tab torn off and back and kept, a pinned tab, the breadcrumbs, the
  Overview's lists, the menu bar's *More*, layouts by name and per project, an asset dropped on a
  field), `layout::tests`, `windows::tests`, `dragref::tests`, `pictures::tests`; in the window a
  map and the Play tab with a running game torn off (`tearoff`, a script `drag` past the window's
  edge) and back after a restart, Ctrl+C / Ctrl+V on a map's selection, Ctrl+F, Ctrl+P,
  Ctrl+Shift+P from the script, *More* at 900 px / 150 %, the light theme of the animation stage
  and the Play tab. Limits then: a tab couldn't be dropped onto a group inside another window
  (egui_dock's drag and drop works within one `DockState`), an asset couldn't be dragged into
  another window's field (egui's pointer belongs to one window); both were mended on 2026-11-29
  (`windows::put_at`, `dragref::carry`: part 12, part 6). Eframe still takes no screenshot of such
  a window (the script's `windowshot` uses ImageMagick). By
  hand only: a real mouse, two monitors, Wayland, macOS and Windows.

  **2026-11-29 (the part closed):** the part's old list of what was open, checked against the code:
  pictures of the projects (`pictures.rs`), layouts with presets (`layout.rs`), tabs torn off
  (`windows.rs`), back / forward (`nav.rs`), favourites (the browser's *Favourites* group, the
  Inspector's *Favourite*: `meta.rs`), the shortcut sheet with rebinding (`keys.rs`), the light
  theme and the size of everything (`prefs.rs`), toasts (`toasts.rs`), the editor's settings
  (*Edit › Preferences…*, which leads to the agent server's, the Meshy account's and the pack
  sources' pages) and `egui_kittest` tests were built. Still unbuilt were three things of the
  Design and the wizard's questions, now built:
  - **Progress.** *A new game* asks what the 0.35 wizard asked: *Players make their own character*,
    *The hero* (*Chosen by the player*, *Always male*, *Always female*) and *The first map* (width x
    height in tiles, 8 to 1024). `editor_core::library::NewGame` carries the form's answers and
    `Workspace::set_up_new_game` makes them so: the start map resized before the basics paint it,
    its spawn point in the middle, `CharacterCreation.enabled` and `.sex` set, a female hero with
    the basics gets the heroine's figure and the name *Heroine* (as the 0.35 wizard did); `Ask::NewProject`
    and `Leaving::New` carry a `NewGame`. The script's `project new PATH` / `project empty PATH` take
    `sex:male|female|ask`, `creator:on|off`, `map:WxH` (and `basics:on|off`) anywhere after the word.
    The home screen's **Learn**: *The Creator's Manual*, *What's new in VERSION*, *The asset library*,
    and the starter library this editor has (`starter::found`). The status bar names **what runs
    beside the window** (an export with its step, a pack looked at or installed, art being
    generated, the project file written), a click shows its page; the status line's `jobs=[…]`.
  - **Decided while building.** The defaults are what a new game was before these were asked:
    the basics, no creator, the player choosing the sex (male without the creator; the form says
    so beside it), 40 x 30 tiles (the 0.35 wizard had the creator on). The wizard's default
    name, pixel scale and inventory size stay settings pages only. **Icons** of the theme are not
    built: the editor's controls are words (decided for the whole editor: no icon font). The
    Design's *saving* setting has nothing to set (saves are asked for with Ctrl+S, unsaved changes
    are asked about, the project file is packed by itself), and its *samples* on the home screen
    are the roadmap's *Sample projects*.
  - **Verify.** `library::tests::a_new_game_is_made_as_asked` (the defaults as before; a female
    hero on 64 x 48 tiles with the spawn point at 32, 24 and grass to the new edge, the heroine's
    figure; the creator on in an empty project; 4 x 40 refused; the script's words),
    `shell::ui_tests::a_new_game_on_the_home_screen_asks_what_the_wizard_asked` (the form's
    defaults, *Always female*, the creator ticked, the basics unticked, 24 x 16 by the spin
    buttons, *Make it*'s `NewGame`, the project made so; *Learn*'s three links). In the window:
    `project new … sex:female creator:off map:64x48` said *the map start 64 x 48 tiles, the hero
    is always female*, the map's Inspector *64 x 48 tiles*, Play put *Heroine* on grass
    (`player="Heroine|Female|heroine"`); on the home screen typed and clicked (`clickon Its name`,
    *Players make their own character*, the width and height typed): *Own game* 30 x 20 with the
    creator, and Play from the title screen, Enter, showed *Create your character* with *Male* /
    *Female*; an export's line in the status bar (*Exporting: Linux 0/1*, `jobs=[Exporting:_Linux_0/1]`,
    gone when done); without a project *The Creator's Manual* and *The asset library* opened the
    Help and Library tabs. Not tried: a pack job's and an art
    job's line (the same code; art needs credits).

  **Verify.** `egui_kittest`: open the example, open three documents, split, tear one off, restart
  and find the layout again; Ctrl+P and the palette reach a map, an item and a command.
  Screenshots of Home, Overview and a mixed layout in both themes.
  - The home screen, in the window: the project closed (the start with *A new game*, *Open a
    project* and the scratch game under *Worked on lately*); a new project made in a scratch
    folder (project.ron, defs, a start map, a script) and opened; its start map in a tab, where
    the Build tool says that an empty project has no building to build like yet; the example
    opened in the same window and the new project again.
  - A new game's basics: `a_new_project_starts_with_the_basics_of_the_library` (made, filled
    and read again from its files: called what was typed, the hero the player's character
    with a figure and hit points, every one of the 25 basics, grass on the first map, what
    they need with them). In the window: a new project, Play: the hero on grass with 12 hit
    points, walking. (Before, an empty project played a yellow box with none: found when a
    merchant in one wouldn't answer.)
  - Unsaved changes: `leaving_with_unsaved_changes_asks_and_each_answer_does_what_it_says`
    (the modal's three buttons on a changed project: stay keeps it open and changed, *Don't
    save* closes it with its file as before, *Save and go on* writes then closes, quitting is let
    through; saved, nothing is asked). In the window on a scratch copy of the example, with a
    potion's value changed: *Close this project* clicked, the question, Escape and *Stay* stay
    (`dirty=true`), *Don't save* closes with `defs/` equal to the example's, *Save and go on*
    writes `value: 99` and closes; the window's close (`closewindow`) asks *before you quit*,
    *Stay* keeps it, *Save and go on* saves and the editor ends; a recent project clicked asks,
    *Don't save* opens the other project and leaves the first one's files alone; a scripted
    `quit` with the change unsaved ends the run at once (4 s) and writes nothing.

- [x] Part 4: The Project browser and asset editors — `feature/studio`

  **Goal.** The Database, restructured: every kind of thing has an obvious place, lists show what
  they hold, and an asset's editor shows the asset.

  **Design.**
  - **Fixed groups** at the top (so a thing is always in the same place), the creator's folders
    and tags inside them:
    - **Game:** Overview and the settings pages (part 5).
    - **World:** maps, the World view (part 6), structures, ground materials, scatter sets.
    - **Objects:** props, by what they are (furniture, nature, buildings, containers, doors,
      lights, crops…).
    - **Characters:** characters (people, creatures), races, classes, backgrounds, factions.
    - **Items:** items by category (`item_category.rs`), recipes.
    - **Rules:** spells, diseases.
    - **Story:** quests, cut-scenes, common events, achievements, scripts, visual scripts, flags
      and variables (part 7).
    - **Art & sound:** 3D models, pictures (sprite sheets), animations, sounds and music, fonts,
      UI skins.
    - **Languages** and **Plugins.**
  - **Lists:** as a list, a grid of thumbnails or a table (`db_table.rs`); sorted and filtered by
    category, tag, *has problems*, *unused*, *from pack…*; several selected at once for tagging,
    moving, duplicating, sending to the library, deleting.
  - **An asset is a document:** a header (picture, name, id with rename, tags, where it came
    from, how often it is used), its sections, a live preview beside them (the prop as the game
    draws it with its states, the item in a figure's hand, the character moving, a spell's area),
    and *Used by* at the end.
  - **The field schema.** One table per kind of definition describes every field: its label, its
    help text, how it is edited (text, a line players read, a number with its range and unit, a
    choice, a reference to a kind, a dice expression, a colour, a list…), its section, whether it
    is basic or advanced, its default. From that one table come:
    - the form, the table view's columns and bulk editing;
    - *Find a setting* (a field by its name, across all forms and settings pages);
    - the mark on fields changed from their default, and *Reset*;
    - problems shown at the field;
    - the field descriptions agents get, and the manual's reference tables (a test compares).

    A test fails when a serde field of a definition is missing from its table. What a table can't
    express (triggers, stat blocks, building shapes, class levels, schedules) stays a hand-made
    editor plugged into it.
  - **One picker** for every reference: search, thumbnails, the last used, filters, **+ New…**
    (made from a template, edited in a side panel, back to the field) and **From library…**
    (fetched with what it needs).
  - **New…** (Ctrl+N): pick the kind, then where it starts from (blank, a copy, the library, a
    file, Meshy), with a preview.

  **Progress.** Every definition of every kind is edited in a form made from the field schema.
  - **The schema** (`editor-core/schema.rs`) has two sources. The *shape* comes from the engine's
    own types: with the feature `schema` every type that is written to a file derives a JSON
    Schema (`engine/schema.rs`; `cargo run -p rustpg2d-engine --features schema --example schema
    -- item` prints one), which gives a definition's fields in their order, what each holds, an
    enum's variants, the value a file may leave out, and the field's doc comment as its help.
    What only an editor knows is in three small tables there: `LABELS` (where the field's name
    doesn't say it), `SECTIONS` (the sections of each kind's form, `~` = for advanced use) and
    `REFERENCES` (the fields that hold an id, with the kinds they may name).
  - **The form** (`studio/form.rs`): sections that fold; a label and help (on hover) for every
    field; a choice for an enum, with the variant's fields under it and what fits kept when the
    kind changes; a picker for an id (what it names, missing ones in red, a search, *none*,
    *+ New…*, *Open*); a row for fixed-size values; nothing-or-something as *+ Add* / *Remove*;
    lists with add (of an enum: from the searchable list of its variants), remove, move; named
    entries; colours. Fields a file leaves out are shown with their default, so a form shows
    everything a definition can have; what still holds its default is dimmed, so what was set
    stands out, and a label's menu (right-click) has *Back to the default*. *Show all fields*
    adds the advanced ones. Every control is named by its label (AccessKit).
  - `editor-core`: `def_value` / `set_def_value` (a definition as data and back, refused with
    the reason when it isn't one), `new_def`, `duplicate_def`, `delete_def` (refused while
    something uses it), the commands `defs.new` (Ctrl+N), `defs.duplicate`, `defs.delete`. What
    is typed but isn't valid yet stays in the form with the reason. Every change is a history
    entry. A header with Rename, Duplicate, Delete, Find usages and *Used by* as links.
  - **Pictures** (`studio/thumbs.rs`): egui shows the engine's own textures, nothing is drawn
    or copied a second time: an item's or spell's icon and a prop's picture are their cells of
    their sheet, a character, model or race is the pose the game's model atlas renders (the part
    the figure covers: `Cell::drawn`, new in the engine), a material its texture. They are in
    the browser's rows, in an asset's header, in the pickers' lists, and beside a sprite's
    fields, where *Pick the frame…* shows the sheet's frames to click. Only what is on screen is
    asked for, so a list of hundreds costs what it shows.
  - **Everything of a kind** in a tab (*Show all* in the browser, script `tab kind:item`): cards
    with pictures or a list, with a filter and *+ New*.
  - **Categories told from what a thing is** (`editor_core::defs::categories`): items by the
    SRD's categories (`item_category.rs`), props by what they do (walls and buildings, doors,
    containers, furniture to use, lights, gathering and farming, traps, things that react,
    scenery), characters by creature type, spells by level, models (playable, figures, pieces,
    rig templates), structures by their category, sheets by kind. The browser lists a kind
    under them; a kind's tab filters by one.
  - **The creator's own order** (`editor-core/meta.rs`, `editor/meta.ron` in the project; the
    game never reads it, exports leave it out): a folder (`Village/People`), tags, notes and a
    favourite mark per definition or map. In an asset's header (*Favourite*, the folder, the
    tags with *+ Tag*, *Notes*); in the browser (*Favourites* first, a kind's folders before
    its categories, the filter also finds tags and folders); in a kind's tab (tags to filter
    by, folder and tags in the list). Commands `meta.tag`, `meta.untag`, `meta.folder`,
    `meta.favorite`, `meta.notes`. Written at once, no unsaved state; every change is a step of
    the one history; a rename takes what was noted along, a copy starts with folder and tags.
  - **Several at once:** in a kind's tab Ctrl+click chooses cards (a box per row in the list);
    the chosen are tagged, untagged, moved to a folder, made favourites or deleted together
    (one history step for the notes; a deletion is refused per asset while it is used).
  - ***New…*** (Ctrl+N, every *+ New*, a picker's *+ New…*; `studio/gallery.rs`): the kinds as
    the browser groups them, each with a sentence on what it is (`defs::about`); a name, from
    which the id is made (`defs::id_from_name`, numbered when taken); it starts blank or as a
    copy of another, picked from a list with pictures. `Workspace::make_def` and the command
    `defs.make KIND [from:ID] NAME` do the same without the window. One history step.
  - **What is wrong, and what nothing uses:** after the project check, an asset with a problem
    has a mark in the browser and on its card, its header says what is wrong, and a kind's tab
    shows *with problems* alone. *unused* (sheets, models, sounds, materials, fonts: what the
    clean-up of unused files looks at) shows what no definition, map, setting or script names.
  - **A kind as a table:** a row per definition, a column per field that fits into a cell (the
    schema says which; *Columns* picks, the first section's by default), cells changed in
    place with the forms' controls, a click on a column's head sorts by it. A change in a
    chosen row is made in every chosen row, as one history step.
  - **Bulk change in a kind's table** (2026-11-28; `editor-core/src/bulk.rs`,
    `studio/src/bulkbar.rs`): one field of all chosen rows set, added to, changed by a
    percentage or by a formula of x, as one step named for what it did; tests
    `bulk::tests::bulk_changes_set_add_percent_and_formula_each_one_step`,
    `bulkbar::ui_tests::the_item_table_sorts_and_sets_three_prices_in_one_undo_step`. (0.35's
    Shift+click range of rows came on 2026-11-29.)
  - **Names in use** (`schema::names`, table `NAMES`): where a flag, a variable, a script
    function, a faction, a prop's state, a target, a crafting station or an emotion is typed,
    a button beside the field lists the ones the project uses (`Workspace::refs`); a new one
    is typed.
  - The browser's fixed groups with a *+ New* per kind (part 3's shell); while something is
    typed into its filter, what fits is shown open and the rest is out of the way.
  - Script: `field KIND ID /POINTER VALUE` changes a field as the form does; `click X Y`,
    `hover X Y`, `wheel DY`, `type TEXT`, `press KEY` are real input in the window (eframe's
    input hook), `size W H`, `allfields on|off`.
  - **Clean up unused files** (`editor-core/src/cleanup.rs`, `studio/src/cleanupwin.rs`;
    *Assets › Clean up unused files*, `cleanup`): the project is saved, then what nothing
    names is listed (definitions with the files only they use, and files no definition
    names) with its size, to tick; *Delete the ticked* puts a copy beside the project
    (`<name>-backup-cleanup`) and deletes, *Keep all* deletes nothing; what stays unticked is
    remembered for the project and comes unticked the next time. The definitions' steps
    leave the History with it (`forget_defs_steps`: they would bring deleted definitions
    back without their files; the same now when definitions are read again from disk).
    **Offered when the project is left** (2026-11-28, STUDIO_PLAN.md task 2): quitting,
    closing the project, opening or making another (after the question about unsaved changes,
    if any) first shows the window with *Before you go: this project has files nothing uses*
    when the project **as it is on disk** has unused things it didn't keep
    (`Workspace::cleanup_offer`: nothing is saved by it, and what is deleted goes from the
    files, so changes dropped with *Don't save* stay dropped). Each way out (*Delete the
    ticked*, *Keep all*, the window's close) goes on with leaving, once; *Keep all* remembers
    them, so the next close asks nothing. A scripted `quit` never offers it; `cleanup` prints
    `TICKED/ALL:leaving` while it is the offer. Looking through the example takes about two
    seconds, in which the window stands still (only when leaving).
  **2026-11-29: what was still open.**
  - **Stat blocks** have an editor of their own (`studio/src/statblock.rs`, plugged in from
    `form::body` for the type `StatBlock`): the SRD template picked from a list (pointing at one
    says what it fills in), the six abilities in a row with their modifiers, AC, HP, speed,
    darkvision, attacks per action, XP, hit dice, challenge and senses together, attacks,
    saving-throw actions and traits as cards (*Edit*, *x*, *+ Add*), the rest under *More of the
    stat block*. **Class levels** are a table (`studio/src/classlevels.rs`, through
    `form::hand_made` for `ClassDef.levels`): a row per level 1 to 20, a menu of the class's
    features to tick, a column per number (the class's own, then Cantrips, Spells known, Slots 1
    to 9), *Add levels up to 20*, *+ Add a number*. (Buildings by hand are part 8's.)
  - **A prop's states:** a field that names a state of the prop in question (a prop's own state
    fields, a recipe's station state) is a choice among that prop's states
    (`schema::names_own_state`, `form::prop_states_of`, `Refs.prop_states`).
  - **Tool kinds and piece styles:** a recipe's tools, `Gather.tool` and `ItemDef.wear` are
    choices among what the project has (`schema::CHOSEN_NAMES`, `Names::Tool` / `Names::Style`);
    a look's `Appearance.parts` offers the styles too (`STYLES_TOO`).
  - **Units and ranges** (`schema::UNITS`: px, tiles, ft, s, h, min, rounds, cp, lb, %, DC, deg,
    MB, slots…, with ranges): a number shows its unit and is held to its range.
  - **Problems at the field:** `Workspace::problem_field` finds the JSON pointer a problem is
    about; the form colours the label red or yellow and says the sentence under the field with
    *Create it* / *Take it from the library* (through `form::take_extra` and
    `Shell::form_extra`); inside a folded group it is said under the group.
  - ***unused* items, props and characters** (`Workspace::unused_placeables`: definitions,
    settings, map entities, zones, triggers, decorations and scripts looked through; coins and the
    player's character count as used).
  - **Folders as a tree** in the Project browser with drag and drop (a definition onto a folder,
    or onto the kind's head to take it out; a folder onto a folder; one step each:
    `Workspace::meta_move_folder`).
  - ***New…* drawn by Meshy** for items (an icon), characters and models (a figure), sheets (a
    picture) and props (made blank, then its model): it opens *Generate art* set up for it and
    starts nothing (`gallery::Outcome::Meshy`).
  - ***From library…* at the top of every picker**; a typed search also finds library assets
    after the project's own; the asset comes in with what it needs in the same step as the field
    change (one undo takes both back).
  - **The schema for agents and the manual:** `schema::describe` / `holds`; `def_template` lists
    every field from the schema; a new agent tool `fields {of, pointer, depth}` (definitions,
    entity, zone, settings, map_settings, trigger); the manual's chapter
    `21-field-reference.md` is made from the schema (`schema::reference_markdown`; test
    `reference_chapter_is_the_schema`, `RUSTPG2D_BLESS=1` writes it again).
  - ***Find a setting*** also finds the fields of every definition's form
    (`settingsfind::def_fields`, pointers like `item:/max_stack`): a hit opens the definition of
    that kind in front (or an open one, else the kind's first) and marks the field. ***From
    pack*** filters a kind's tab by the pack each asset came from. **Shift+click ranges** in the
    table (as sorted), the list and the cards (`bulkbar::choose_range`).
  - **The round trip of every kind:** a plain field of each kind changed, saved, read again,
    every definition compared (`tests/workspace.rs`).
  - **A picker's *Last used*** (2026-11-29, second round): the five ids of its kind picked last,
    newest first, each with its picture, at the top of every reference picker while nothing is
    searched (rows named `Last used: <label>`; `form::note_pick`, `RECENT_PICKS`); a pick counts
    whether clicked, dragged onto the field or brought from the library. Kept per project in the
    editor's settings (`EditorSettings.recent_picks`: project, kind, ids), loaded with the
    project and written by `layout::Keeper` beside `recent_docs` at most once a second.
  - **A spell's area beside its form** (`studio/src/spellshop.rs`, at the top of a spell's tab):
    the tiles it covers on the isometric grid with the caster and the aimed tile, and a sentence
    (*15 ft cone: 11 tiles covered*), redrawn as *Range* and *Area* change; a click on a tile aims
    there, *Straight ahead* puts the aim back, an aim out of range is said in red. The tiles are
    the fights': the point rule moved out of `Game::area_tiles` into `SpellDef::area_tiles(origin,
    point)` (also a sphere on the caster and a cube in front of it), which both call (no format
    change). Script `spell` (its tab in front).
  - **Pictures in *From library…*** (the being-mended list's): a picker's library list shows each
    asset's picture from the Library tab's own, asked for only while its row is on screen
    (definition tabs and settings pages; the map Inspector's pickers still list names only).
  - **A definition's tab narrower than 640 points draws its form narrow** (`form::NARROW_BELOW`,
    `is_narrow` / `set_narrow`), as the Inspector does, so the event sheet's buttons stay in view.
  Nothing of the design is left (a prop with its states, an item in a hand and a moving
  character are part 8's workshops).

  **2026-11-28:** a change made in a form, or by the script's `field` / `setting`, is named in
  the History by what the form knows: *Small red-roofed cottage: Ridge*, *…: States, an
  entry added* / *removed* / *moved*, *Game settings: It starts on* (worded so since the
  entry below)
  (`form::Said`, `form::take`, `Workspace::def_step_name`, `schema::Node::label_at`); typing a
  name letter by letter stays one step with one name, the definition's name as it was before.
  Tests `form::ui_tests::a_change_in_a_form_is_named_in_the_history_by_its_definition_and_field`,
  `schema::tests::labels_and_help`.
  **2026-11-28:** a form's step is named by the field alone: *Small red-roofed cottage:
  Ridge*, *…: States, an entry added* (*removed*, *moved*), *Game settings: It starts on* (a
  label that is a phrase read badly before *changed*). Tests
  `a_change_in_a_form_is_named_in_the_history_by_its_definition_and_field` and the prop
  workshop's updated; `summaries` pins the stops' and patrols' titles.
  **2026-11-28:** a quest's *Giver* showed the example's `tilda` in red as *(missing)*: the
  engine takes a placed character's name there as well as a character definition's id
  (`runtime/quests.rs`), the form took only ids. `schema::PLACED_NAMES` (a quest's giver, a talk
  step's character, *Was knocked out*'s name) offers the characters placed on the project's maps
  first (*tilda  (placed, merchant_f)*, *Open* goes to its character), then the definitions; a
  name is missing only when neither has it. A quest marker's target (`QuestTarget.name`) offers
  the names placed on the maps, characters, props and zones (`Names::Placed`). Renames still
  follow the three as definition ids. Tests `a_quests_giver_is_a_placed_character_or_a_definition`,
  `placed_names_are_character_references`; in the window `tab def:quest:pest_control` shows
  *tilda  (placed, merchant_f)* and its list *Placed on a map* (ansel, bakery_cat…).

  **2026-11-28, found by the walkthrough:**
  - What a new game starts with is noted as such (`AssetMeta::basics` in `editor/meta.ron`): never offered by the clean-up when the project is left, listed unticked under *Came with the new game* when the window is opened on purpose; and the clean-up isn't offered at all for a project made in this window or with fewer than five unused things (`cleanup::OFFER_FROM`).
  - *Delete…* and *Rename…* are windows (`studio/src/defwin.rs`, script `defask`): a used definition lists every place that uses it as a link (maps, quests, other definitions, scripts) with *Delete anyway* / *Cancel*, an unused one goes at once with the toast's Undo; *Rename* takes a new name and under *More* a new id with how many places follow; the header's buttons, the browser's context menu and the Defs menu open them.
  - Verify: `the_basics_a_new_game_came_with_are_not_offered`, `the_clean_up_is_offered_once_on_leaving_and_keep_all_is_not_asked_again`, `deleting_a_used_definition_says_where_it_is_used`, `renaming_takes_a_name_and_under_more_an_id`; in the window *Delete…* on the tester's Bram listed the quest and both placed Brams, the Defs menu and a right-click in the browser opened the same window.

  **Decided while building.**
  - *The shape is derived, not written.* A hand-written table per kind would repeat ~300 types
    and go stale with every engine change. `schemars` reads the same serde attributes the files
    are written with, so the form can't disagree with the format; without the feature the engine is
    as before (the game never calls it).
  - *The reference table is checked against the engine's renames.* The test
    `references_agree_with_renames` makes up values with everything in them (every field, every
    variant, every text an id), renames each kind through them with `refactor::rename_in_db` /
    `rename_in_map`, and fails unless `REFERENCES` lists exactly the texts that changed, with
    the lines it should have. A new id field in the engine can't be forgotten in the form.
  - *Found on the way:* fifteen fields name a definition but aren't followed by renames (a
    quest in *Quest* actions and conditions, an achievement, spells in *Learn spell* and class
    features, a subrace's race, a route's sound, the camp item, a schedule's map…): the table
    `NOT_FOLLOWED`. They get pickers; renaming those ids still leaves them behind, as in 0.35.
    The schema walk (`schema::texts`) can replace the hand-written rename and usage passes;
    that belongs to part 11's clean-up, with a test of its own.
  - *Pictures are the engine's textures, not copies.* egui gets the sheet's texture and the
    part that is the sprite, or the model atlas's page and the pose's part. One exception: egui
    blends colours already multiplied by their alpha, the engine keeps them apart, so a sheet
    shown in the UI gets a multiplied copy the first time (else soft edges get bright fringes).
  - *Categories are derived first, tags come on top.* A project that was never sorted by hand
    is sorted already; the creator's folders and tags refine it.
  - *Notes aren't "unsaved changes".* `editor/meta.ron` is written when it changes, like the
    editor's own settings: tagging thirty props mustn't ask to save the project. Undo still
    covers it (a step keeps what was noted before). What was noted about something deleted is
    kept until the file is next written, so undoing the deletion finds it again.
  - *Help is the doc comment for now.* It was written for developers; where it reads badly for
    creators it gets a line in the tables (or a better comment).
  - *A hand-made editor is plugged into the form, not beside it* (2026-11-29): by its type
    (`form::body`: `StatBlock`) or by its field (`form::hand_made`: `ClassDef.levels`), so it
    stands where the field stands in every form that has one.
  - *What makes a name stays typed, what uses one is a choice:* a prop's *First state*,
    `ItemDef.tool` and `ModelPart.style` are typed (with the names in use offered); the fields
    that name a state, a tool kind or a style the project already has are choices.
  - *A folder belongs to every kind:* the creator's folders are shared across kinds, so moving
    one moves it for all of them, as one step.
  - *An asset from the library comes in with the field's change,* as one step, so one undo takes
    both back.
  - *A drop zone takes only its own payload:* egui's `dnd_release_payload` takes a payload of any
    type and eats a drop of the wrong one; since 2026-11-29 every zone takes its drop through
    `dragref::released::<T>(resp, accept)` (the folders checked `has_payload_of_type` first).
  - *The field reference is generated, not written:* `21-field-reference.md` is the schema as
    Markdown and a test fails when they differ; the agents' `fields` tool and `def_template` read
    the same schema.
  - *A picker's *+ New…* opens the new definition's own tab*, not a side panel as the design
    said: the tab is where a definition is edited, with its workshop, and the picker's field
    already names the new one.
  - *The last used are the editor's, per project,* like the documents worked on last: no part of
    the project, and another project's aren't offered.
  - *A spell's preview is aimed straight ahead, just past its area,* not at its full range (a
    150 ft Fireball would be a strip too thin to see); its tiles come from the function the fights
    use.

  **Engine.** The schema tables (in `editor-core`, beside the definitions' use) and
  `editor/meta.ron` (folders, tags, notes, origin per asset). Definition formats unchanged.

  **Verify.** The schema coverage test. `egui_kittest`: for every kind, change a field, save,
  reload (the old `ui_tests.rs` cases carried over); a picker's *+ New…*; bulk tagging. Screenshots
  of the browser, a grid, a table and three asset documents.
  - Done so far: `every_field_has_its_section` (all 24 kinds), `references_agree_with_renames`;
    `form.rs`'s UI tests through AccessKit (sections and advanced fields, a choice picked from
    its list, an id picked by searching and opened, a field put back to its default from its
    label's menu; egui_kittest also fails any control without a name).
  - A scripted run in the window on a copy of the example, with real clicks: the Iron Sword's
    *Used on* opened and *Ally* clicked, *Teaches* opened, "fire" typed, *Fire Bolt* clicked: two
    history entries, saved, `items.ron` has `use_on: Ally` and `teaches: "fire-bolt"`, two undos
    take them back. Hovering *Stack size* shows its help; the wheel scrolls the form.
  - Pictures, looked at in the window: the cards of all items, props, characters (people and
    creatures each filling their card) and materials; the browser filtered by "sword" with its
    icons; the Elder's header and portrait; the Iron Sword's *Pick the frame…* with the chosen
    frame marked; the model picker's list with figures. `tests/headless.rs` checks `Cell::drawn`
    on the hero's pose. Categories: the browser's Props and Items under their categories, the
    Props tab with *Containers* clicked (5 of 187); test
    `definitions_are_put_into_categories_by_what_they_are`. Names in use: the Goblin Archer's
    *Faction* lists the project's eight, one clicked is a history entry; test
    `made_up_names_are_known_where_they_are_typed`.
  - The creator's order: `tests/workspace.rs` (`tags_and_folders_are_written_follow_renames_and_undo`:
    commands, the file, a copy, a rename, five undos, a redo) and `meta.rs`'s tests. In the
    window: the Potion's header with its folder, tag and notes; *Favourites* in the browser;
    three items chosen with Ctrl+click, *Tag…*, "quest" typed, Enter: one step *Tag 3 items*,
    three entries in `editor/meta.ron`, undone and redone.
  - Problems and unused, in the window: the Iron Sword taught a spell that doesn't exist:
    *with problems (1)* shows it alone with a red mark, its header says "refers to spell
    "no_such_spell", which doesn't exist"; a sheet made and named by nothing is under *unused
    (1)*. The script's `field` now reaches fields a file leaves out and refuses a field the
    kind doesn't have (`Node::at`).
  - The table, in the window: the items with Name, Description, Stack size and Value; sorted by
    Value downwards (Ring of Protection 4000 first); Gate Key and Bronze Key ticked, 77 typed
    into one's Value: both have 77, one step *Change value of 2 items*, one undo.
  - *New…*: `a_new_definition_is_made_from_its_name` (blank, numbered id, a copy, a quest's
    title, undo). In the window: *Item*, "Moon Blade" typed, *as a copy of another item*, the
    Hunting Bow clicked (its picture beside the list), *Create*: the tab of `moon_blade` opens,
    one history step, and after saving `items.ron` has it with the bow's values.
  - The clean-up on leaving: `what_is_offered_on_leaving_is_what_is_on_disk_and_was_not_kept`
    (offered from the files, *Keep all* not offered again, the offer saves nothing, deleting
    leaves the editor's unsaved copy alone) and
    `the_clean_up_is_offered_once_on_leaving_and_keep_all_is_not_asked_again` (the window's
    line and *Keep all* by click, then closed; opened again, closed without asking; unsaved
    changes asked first, *Don't save*, the clean-up after, *Delete*: quit, the dropped name not
    written). In the window on a scratch copy of the example: closed with nothing unused: no
    window; a sound `Old bell` made and saved, *Close this project* clicked: *Clean up unused
    files* with *Before you go…*, `1/1:leaving`, *Keep all*: closed, opened again and the
    window closed: the editor ended without asking; another copy with a sound, the window
    closed, *Delete the ticked*: the file in `game-backup-cleanup/sounds/`, gone from the
    project, the editor ended.
  - The open items (2026-11-29): tests `units_are_on_number_fields`,
    `reference_chapter_is_the_schema` (also the agents' descriptions),
    `a_problem_is_found_at_its_field`,
    `items_props_and_characters_nothing_places_or_names_are_unused`,
    `a_folder_moves_into_another_with_what_is_in_it_as_one_step`, `a_range_is_chosen_from_the_row_before`,
    `modifiers_and_what_a_template_fills`, `columns_come_in_the_order_of_a_class_table`,
    `every_kind_keeps_a_changed_field_through_saving_and_nothing_else_changes`; UI tests
    `numbers_show_their_unit_and_names_are_chosen_from_what_the_project_has`,
    `a_problem_is_said_at_its_field_with_its_fix`, `a_picker_brings_an_asset_from_the_library`,
    `a_stat_block_is_filled_from_a_template_and_changed_in_its_rows_and_cards`,
    `a_class_has_its_levels_as_a_table_of_features_numbers_and_slots`,
    `a_new_one_drawn_by_meshy_opens_generate_art_without_starting_anything`; the bulk bar's range
    by Shift+click, *Find a setting* finding *Stack size* from the Game page with the field marked
    in the item in front. In the window on a scratch copy: the guard's stat block (template,
    ability row, cards), the wizard's level table, the chest's *Open state* offering closed and
    open, units (0.35 s, 1.20 tiles, 65.00 deg, 8 slots, 0 DC, 20.00 px), the Iron Sword teaching
    a missing spell (red label, the sentence and *Create it* under the field), a picker's *From
    library…* bringing *Heal* with `fx_heal` (one step, one undo), folder drags (onto a folder, a
    row onto a folder, a row onto the kind's head) with `editor/meta.ron` checked after each,
    *unused (4)*, *From pack*, four rows by Shift+click, *New…* drawn by Meshy opening Generate art
    with nothing started, *Find a setting* "stat block" opening a character with *Stat block*
    marked, and the stat block inside the character's tab after the merge. The headless agent
    server's `fields` for items, a zone's `/kind/Spawner` and the settings' `/title/logo`. Not
    checked: a folder dragged onto the kind's head (unit test only), *Take it from the library*
    at a field in the window, the Meshy flow for props, characters and sheets (items only; no job
    started), *From library…* in the map Inspector's pickers, the class table's features menu and
    typing into its cells in the window.
  - Second round (2026-11-29): `form::ui_tests::a_picker_offers_the_last_used_first`,
    `a_pickers_library_list_shows_the_librarys_pictures_of_what_is_on_screen`,
    `spellshop::tests::the_tiles_drawn_are_the_ones_a_fight_hits` (cone, ranged sphere, Self cube,
    diagonal line), `the_script_aims_and_says_what_is_covered`,
    `charshop::ui_tests::the_whole_characters_cards_keep_to_the_tabs_width`. In the window: two
    sheets picked on the Iron Sword's *Sheet*, then *Last used* listing them newest first, still
    there after a restart (the Potion's picker), `recent_picks` in `editor.ron`; Burning Hands 11
    tiles, 8 aimed diagonally, aimed by a real click and put back; Fireball 61 tiles drawn 6 tiles
    away, 21 with its feet set to 10; a recipe's *Result* picker's *From library…* with the items'
    icons. Not checked: figure pictures (characters, models) in a picker's library list; the map
    Inspector's pickers show the library's names only. Found, a question for the maintainer: the
    engine's cone (`Area::tiles`) aimed diagonally hits 8 tiles in a checkered shape where a
    straight 15 ft cone hits 11; the preview shows it as fights have it.

- [x] Part 5: Game settings and rules — `feature/studio`

  **Goal.** The settings of the game and its rules have a home of their own instead of one long
  form among the Database's tabs.

  **Design.**
  - **Pages** of the *Game* group, each a document with previews where there is something to see:
    - **Game:** name, icon, window size, where it starts, credits.
    - **Hero & party:** the player's character, the character creator (what it offers, the
      starting kit), the bag's size, what happens to a companion at 0 hit points.
    - **Rules:** the SRD options (scores, proficiencies, shown checks, encumbrance, food and
      water, reactions), magic, experience and levels; the SRD attribution's state.
    - **World:** the length of a day and the starting hour, factions (as a table of standings),
      money, map titles.
    - **Look & feel:** fonts by role, the UI skin, dialog portraits, emotions, facings.
    - **Title & menus:** the title screen with a live preview, the pause menu, the action bar.
    - **Sound:** the game's sounds, battle music.
    - **Languages:** the languages offered, and a **translation table** (every text beside its
      translations, missing ones first) next to the template export.
    - **Scripts & hooks:** the hooks; plugins and their parameters.
    - **Publishing:** the export as a page: targets, ids, icons, remembered; a check before
      exporting (problems, missing translations, unused files, attribution).
  - They are forms of the field schema, so *Find a setting* reaches them.

  **Progress.** The pages exist, as forms of the field schema.
  - `schema::PAGES`: nine pages (Game · Hero & party · Rules · World · Look & feel · Title &
    menus · Sound · Languages · Scripts & plugins), each the fields of the project's settings
    it shows, with labels of their own; a test keeps every setting on exactly one page.
  - The *Game* group of the Project browser lists them under the Overview; the browser's
    filter finds a page by a setting's name. A page is a tab (`settings:rules` for scripts)
    with the same controls as a definition's form: pickers for the start map, the player's
    character, the skin, the sounds; defaults dimmed; *Show all fields*.
  - `Workspace::config_value` / `set_config_value` (refused with the reason when it isn't
    valid settings); a change is a step of the history (*Change the game's settings*). Script:
    `setting /POINTER VALUE`.
  - **Publishing** (`studio/src/publish.rs` over `editor-core/src/export.rs` and
    `package.rs`; the *Game* group's last entry, tab `publish`): the game's name, the folder
    it goes into (`releases` beside the project), Linux / Windows / macOS / Web, a zip of
    each, one `data.pack` or loose files, on Linux an AppImage and a Flatpak bundle (app id,
    runtime), the icon. Under it the pre-flight: what stands in the way (a runner that is
    missing or was built from another engine than the editor, a project without maps, a bad
    app id) in red, what is worth knowing (the project not checked yet, a debug runner, a
    glibc too new for older distributions) in yellow, and what will be written where with
    the folder the saves go to. *Export* is there once nothing stands in the way.
  - **Translations** (`editor-core/src/langs.rs`, `studio/src/langpage.rs`; at the top of
    the *Languages* page, `lang`): the languages the game is offered in, each with how many
    of the game's texts it has (`Workspace::languages`); a language added by its code, or
    by a click for the nine the engine has its own menus in (the project is saved, the
    language's file written with every text); *Translate…* opens its table: the texts
    players read at the left, the translation typed at the right, searched, *Only what
    isn't translated*, the language's own name, translations of texts the game no longer has
    taken out by a click, *Update from the game*. A table that was typed into is saved with
    everything (Ctrl+S). *Play in it* starts the game from its title in that language, and
    play-tests keep starting in it (*Play-tests start in*). *Take off the list* leaves the
    file. Japanese, Chinese and Korean are drawn with a font found for them (the project's,
    else the computer's: 2026-11-29).
  - **Plugins** (`editor-core/src/plugins.rs`, `studio/src/pluginspage.rs`; at the top of the
    *Scripts & plugins* page, `plugins`): the project's plugins as cards (name, version,
    author, what it does; on / off; up / down in the order; *Remove*, its folder kept under
    `editor/backup`), each parameter by its label with the control its kind takes (a number
    in its range, a switch, a text, one of the project's sheets / sounds / items / maps) and
    *Default* when it was set; a parameter set to its default isn't kept. *Add a plugin*:
    the asset library's that the project lacks (or has older: *Update to…*), or a plugin
    file. The raw list of the settings is under *Show all fields*.
  Still open: nothing of the design. (Built since, see the notes below: the title preview, the
  translation table, the plugins' parameters, the game's icon, *Find a setting*, the folder
  picker and the export on a thread; on 2026-11-29 the factions' table, the hooks with their
  functions, the start's spawn picked among the start map's, CJK in the translation table, the
  pre-flight's translations and unused files, exports written beside their place and moved in.)

  **Engine.** `ProjectConfig` keeps its shape; the pages group its fields. One field came with
  the hooks' page (2026-11-29): `HookDef.enabled` (serde default true, left out of the file while
  true; `HookTable` skips an entry switched off).

  **Decided while building (2026-11-29).**
  - **A faction's id is a name like a flag's** (`names::NameKind::Faction`): *Change the id*
    follows it through definitions, maps and scripts with the walk the Flags and variables page's
    rename uses; that page leaves factions out (`survey_names`).
  - **A font for Japanese, Chinese and Korean is found, not shipped:** the project's fonts first,
    then the computer's; no new dependency, and the UI tests never load one.
  - **An export is written beside its place and moved in whole**, so quitting, a crash or
    *Cancel* never leaves a half-written game where the last one was.

  **2026-11-28 (what the design still owed):** *Title & menus* shows the title screen as the
  game draws it (`studio/src/titlepreview.rs`: a second game at 1280 x 720 made from the unsaved
  settings; logo, rows, side, panel, darkening and credits are handed over at once, another
  background, skin or font rebuilds it half a second after the last change, 1.5 to 2.7 s on the
  example, in the frame; silent through the engine's new `StartOptions.silent`; while the Play tab
  has a game it waits, because skin, fonts and language are globals of the engine). *Find a
  setting* (`editor-core/src/settingsfind.rs`, `studio/src/findsetting.rs`): every setting of
  every page by label, group, help or page, at the top of each settings page, as `settings.find`
  and in Go to anything; a hit opens its page, unfolds the way, scrolls to the field and frames
  it. Publishing shows the game's icon with where it comes from, *Pick a picture…* and *Use the
  hero's portrait*. The export runs on a thread (`editor-core/src/exportjob.rs`) with its step, a
  bar and *Cancel* between steps; saving waits meanwhile (the example for Linux: about 7.5 s, the
  window answering). Tests: `the_preview_is_made_at_once_then_half_a_second_after_the_last_change`,
  `what_the_title_reads_as_it_draws_needs_no_new_game`,
  `a_setting_is_found_by_its_label_its_help_and_its_group`,
  `a_setting_is_found_from_any_page_and_its_field_marked`,
  `the_games_icon_is_picked_from_a_picture_and_put_aside_again`,
  `the_export_runs_on_its_thread_and_says_its_steps`,
  `a_cancelled_export_stops_between_steps_and_leaves_nothing_half_written`,
  `saving_waits_while_the_game_is_exported`. Not tested then: Cancel in the window, exports for
  Windows / macOS / the web through the job, quitting during an export (a half-written folder
  could be left), whether a changed start hour shows in the preview (all but Windows and macOS
  done on 2026-11-29, below).

  **2026-11-29 (what was still open):** *World* shows the factions as a table of how they stand to
  each other (a combo a cell, set both ways; the player's faction marked, with the standing the
  player starts at with each; *+ Add a faction*, its id made from the name; a faction's menu:
  *Rename*, *Change the id* followed everywhere (definitions, maps, scripts, the settings' list
  and table) as one step through `names::NameKind::Faction`, *Remove* saying what still names
  it). *Scripts & plugins* lists every hook with what it does and what its map holds, its
  functions picked from the project's, priority, on / off (`HookDef.enabled`, an engine field
  with a serde default), earlier / later, *Take out*, *+ Run a function* and *+ New function* (a
  stub with the map's fields as comments written into `scripts/hooks.rhai` and registered);
  entries for hooks the engine doesn't know are warned about. *Game* starts with *Where the game
  starts*: the start map, its spawn picked from that map's spawns, the place on the map's picture
  (a pixel a tile: the start gold, other spawns framed), *Show the map*, *Add a spawn point* when
  the start's isn't there. The raw `start_map`, `start_spawn`, `factions` and `hooks` fields went
  under *Show all fields* (`~` in `schema::PAGES`; *Find a setting* marks them *(advanced)*).
  (`editor-core/src/gamesettings.rs`, `studio/src/gamepages.rs`; script words `factions`, `hooks`,
  `start`.) A language's table finds a font for letters the editor's font lacks, on a thread: the
  project's fonts (those the game's roles name first), else the computer's font folders
  (fontconfig's on Linux, `%WINDIR%\Fonts` and the user's on Windows, the three of macOS; names
  that mean CJK first), added to egui after its own (`FontPriority::Lowest`): the table says
  which font draws them, or that none was found (`langs::system_font_with`,
  `project_font_with`; the `lang` status's `font=`). The pre-flight names each offered
  language's texts without a translation (*Translate them*) and the files nothing uses with their
  size (*Clean up unused files*): `Preflight.leads`. Every export step is written into
  `.<slug>-export-<pid>` beside the target and moved in when whole (`exportjob::Staging`, which
  removes the folder however the export ends; leftovers of a process that is gone, checked
  through `/proc` on Linux, or an hour old elsewhere, are cleared by the next export); a folder of
  the target's name that isn't an earlier export is refused before anything is written
  (`release::is_earlier_export`).

  **Verify.** `egui_kittest`: a change on each page saved and reloaded. Screenshots of Rules,
  Title & menus and Publishing. An export from the page runs.
  - Done so far: `every_setting_is_on_one_page`; `settings_change_as_data_are_saved_and_undone`
    (a setting of seven pages changed, an invalid one refused with the reason, saved, read by a
    second workspace, one undo). In the window: the Rules and World pages looked at;
    `setting /day_minutes 30` and `/rules/show_checks false` are two history steps, in
    `project.ron` after saving, undone twice; `/nonsense` is refused.
  - Publishing: `the_preflight_says_what_stands_in_the_way_of_an_export` (nothing ticked and
    no name are stops and nothing would be written; this computer's platform with where the
    game and its saves go; a missing runner said, and nothing written; a bad Flatpak app
    id), the packaging glue's three tests, `publish::ui_tests` (the page filled in from the
    project, a second platform ticked, the app id following the name, no name stopping it).
    In the window: a release runner older than the editor refused with the reason (now a
    stop of the pre-flight); with a current one the example exported for Linux as
    *Emberbrook* (707 files, 99 MB: the program, `data.pack`, the licenses, a zip), and the
    exported game started on the village. Not run here: Windows, macOS, web, AppImage and
    Flatpak from the new page (the engine's and the packaging crate's code is 0.35's).
  - *Done 2026-11-29:* tests `gamesettings::tests::*` (factions added, set against each other,
    renamed everywhere, removed; hooks registered, ordered, switched off, a new function whose
    stub compiles; the start a spawn of the start map and one added where there is none, one
    step, undone), `gamepages::ui_tests::*` (a faction typed and a cell picked, a hook's new
    function and off, the start picked among the start map's spawns),
    `the_preflight_names_missing_translations_and_unused_files_with_where_to_mend_them`,
    `a_step_is_written_beside_the_target_and_moved_in_whole` (also a leftover of a process that is
    gone, and a folder that isn't an earlier export refused),
    `a_font_for_what_the_editors_font_lacks_is_found_in_the_project_or_on_this_computer`,
    `hooks::tests` (a hook switched off isn't called). In the window on a scratch copy: the Game
    page's start block with its picture, the World page's table (9 factions, 2 added,
    `forest_folk/bandits:hostile`), `hooks new damage` writing `on_damage`; `lang add ja` and two
    translations drawn with `NotoSansCJK-Regular.ttc`; the pre-flight's notes and both links
    (`clickon Translate them #1` opened the Languages page; *Clean up unused files* listed
    `sheet:held 1 KB`); the title preview with the title's own hour unset darker at start hour 22
    than at 12. Exports from the page with the release editor and real runners: *Cancel* by a
    real click (Linux written whole, 710 files, 99.5 MB; *Web, AppImage, Flatpak not written*; no
    hidden folder left), then Linux (710 files, 99.5 MB, a zip), web (92.1 MB, a zip), AppImage
    (86.3 MB) and Flatpak (82.6 MB), each run (the folder and the AppImage on the village at 60
    fps, the Flatpak installed into a scratch `FLATPAK_USER_DIR`, the web game in headless Brave
    to the character creator); the editor killed 6.4 s into a Linux export: the earlier
    export's `data.pack` unchanged, the leftover cleared by the next export; a normal `quit`
    during an export waits for it. Not checked: Windows and macOS exports (only the pre-flight's
    refusal of runners of another engine), the font search on Windows and macOS, a project's own
    CJK font found first (only the "none" case is unit-tested), the faction menu's *Rename* and
    *Change the id* and the hook rows' order, priority and function by real clicks (core tests and
    script words), a CJK font staying added after the table is closed.

- [x] Part 6: The map workspace — `feature/studio`

  **Goal.** Building the world is direct: fewer tools that do more, everything on a map listed
  and reachable, and the game playing in the editor.

  **Design.**
  - **Maps are documents:** several open, side by side, each with its view and selection.
  - **Tools, regrouped:**
    - **Select** (V): click, box, move, turn, duplicate with handles on the canvas; align.
    - **Terrain** (P): ground materials with brush, line, rectangle, fill.
    - **Place** (N): one palette for props, characters, items, structures and scatter sets, also
      fed by dragging from the Project browser. A prop is placed as scenery; *Make interactive*
      in the Inspector turns it into an object with states and triggers, and back. Creators no
      longer choose between "Entities" and "Decorations" before placing (the map still stores
      decorations and entities).
    - **Build** (B): walls, rooms, houses, roofs, doors and windows, as today.
    - **Zones** (Z): every kind of zone, and map transitions as part of it.
    - **Collision** (C): the overlay edited by hand.
  - **Outliner:** everything on the map in a list (characters, objects, zones, lights), with
    search, hide, lock, rename; layers switched on and off (ground, decorations, objects, zones,
    collision, light, fog).
  - **Right-click anything:** *Edit definition*, *Find usages*, *Play from here*, *Save as
    structure*, *Replace with…*.
  - **Inspector:** what the placed thing changes against its definition is marked and can be
    reset; its events in the editor of part 7.
  - **Map settings** as a panel (light, weather, music, parallax, fog, edges); time of day and
    weather previews on the canvas's own bar.
  - **The World view:** every map as a card with its picture, the transitions as arrows between
    them; drag from one map to another to link them; maps nothing leads to are marked.
  - **Play inside the editor:** a Play panel runs the game in this process, on the same renderer:
    from the start, from here, from a test setup (`testplay.rs`); pause, step, speed.
    - While it runs, a **State** panel shows flags, variables, quests, the party and the bag, and
      changes them.
    - Clicking a character or prop in the running game opens its definition or its place on the
      map.
    - Scripts reload while it runs; the console is a panel; script errors link to their line.
    - *Play in its own window* (the real runner) stays for the last check.
  - The top-down view stays as a view option unless the user removes it in part 11.

  **Progress.** A map is a tab with its view, tools, Outliner and Inspector.
  - **The view** (`studio/src/mapview.rs` over `scene.rs`): the map drawn by the engine's
    renderer into a picture of its own, as the game shows it (painted ground, scenery,
    everyone standing in depth order, buildings, shadows), with the darkness and lights of an
    hour, the weather, the grid, zones and blocked tiles as options, and *From above*. The
    wheel zooms around the pointer; the middle button, Space with the left one, or the arrow
    keys move it; *Fit* (Home) shows the whole map. Each open map keeps its own camera,
    selection and tool; maps side by side each draw their own picture.
  - **Select** (V): click, Shift / Ctrl+click for several, a box dragged over empty ground;
    drag to move (one thing snaps as it does when placed, several move by tiles), R turns,
    Ctrl+D duplicates, Del deletes; a click on what is selected goes on to the thing behind
    it; a double click opens the definition (a portal: its other map); the right button has
    the same as a menu. A zone is picked by a click, so a drag inside a big one still draws
    a box; the selected zone has corners to drag.
  - **Terrain** (P): the materials with their pictures; brush (round or square), line,
    rectangle and fill, *On tiles* or on the ground's cells; Shift erases, the right button
    picks the material under the pointer, [ and ] size the brush. A stroke is one step named
    by its material (*Paint Cobblestone*).
  - **Place** (N): characters, props, items, structures and scatter sets in one searched list
    with pictures; the pick follows the pointer as a ghost and is put down by clicks (Shift:
    off the grid, R turns it first). **A prop that only stands there is placed as scenery; one
    that does something** (events, states, a container, a lock, something to gather…) **as an
    object**, and the list says which. Scenery with a grid of its own (walls, fences) is
    dragged out as a row; a scatter set is brushed on; a structure shows its footprint.
    A character, prop, item or structure can also be dragged out of the Project browser
    onto a map.
  - **Scenery is a thing like any other:** selected by a click (then dragged: a house isn't
    moved by a drag meant for something else), boxed, moved, turned, duplicated, deleted; the
    Inspector has its layer, mirroring and shown state, and ***Make interactive*** turns it
    into an object on the same spot (***Make scenery*** back, while the object has nothing of
    its own). Big things (a house, a wall) are hit by their shape, not by their picture's
    frame. The Outliner lists scenery by what it is (*Young Oak x 311*: a click selects them
    all); *Picks* says what the Select tool takes.
  - **Zones** (Z): every kind the engine has, listed from the field schema with its help; a
    drag makes one, named after its kind.
  - **Collision** (C): left blocks, Shift gives a tile back to the ground's own rule, the
    right button opens it.
  - **Outliner:** the map's characters, objects, items and zones, searched; a click selects
    and brings into view.
  - **Inspector:** the selected thing's form from the field schema, with the sections that
    mean something for what it is (a prop has no schedule, a character no lock); what it
    doesn't set itself is dimmed like a default; *Edit definition*, *Turn*, *Duplicate*,
    *Delete*. Zones the same, with their place in tiles.
  - **The core** (`editor-core/src/mapedit.rs`): placing, moving, turning, duplicating,
    deleting, zones, scenery, the ground, scatter strokes, structures and the Inspector's
    data, each one step of the history with a name (*Place Town Guard*, *Move elder*, *Add a
    spawn zone*, *Scatter Forest*). `snap_map` / `commit_map` make one step of whatever
    changed between them, objects and scenery alike.
  - **Agents see maps again:** `screenshot_map` is answered from the same drawing, without
    the map's tab being shown.
  - **Layers:** the painted ground, scenery, and characters, objects and items are each
    switched off and on (*Layers*); what is hidden can't be picked either.
  - **Save as structure:** several things selected (a house with its fence, boxed) are
    saved with the ground under them as a structure by the name typed (`tiles_of`,
    `save_as_structure`); the menu's *Find usages* shows where a thing's definition is
    placed and named.
  - **A character's day on the map:** the selected character's patrol route (numbered
    waypoints, arrows the way it walks) and daily schedule (dashed, each stop with its
    hour) are drawn.
  - **Map settings:** with nothing selected the Inspector is the map's own form (light and
    weather, music, what lies beyond its edges, its events), from the field schema
    (`MapSettings`, new in the engine: what a map is besides its ground and what stands on
    it).
  - **Transitions are drawn on both maps:** a Transition zone drawn on one map waits for its
    other side (the bar says so); the next one drawn on another map makes the two each
    other's (`Workspace::link_transitions`, a step of each map called *Link house and
    village*). *Link…* on a transition's Inspector makes an existing one wait.
  - **The World view** (`studio/src/worldview.rs`, the *World* group's first entry, tab
    `world`): every map as a card with its picture (a pixel a tile), in columns by how many
    maps lie between it and the start map; portals, transitions and edges as arrows from
    where they start to where they arrive; a way that leads nowhere and a map nothing leads
    to are marked and say why; a click opens the map, cards can be dragged
    (`Workspace::survey_world`).
  - **Play inside the editor** (`studio/src/play.rs`): *Play from here* in the map's menu
    starts the game in the Play tab with the hero on that tile (everything is saved first);
    F5 from the title screen, F6 on the map being worked on. The tab's bar: *Restart*,
    *Pause*, *Step* (a sixtieth of a second), the clock at 1/4 to 4 times, *Inspect* (a
    click on a character, a prop or an item in the running game opens what it is; Alt+click
    at any time), *State*, *Own window* (the real runner, started the same way).
  - **The State panel:** the running game's map, day and hour, flags, variables, quests,
    party and bag, searched and changed while it runs (a flag ticked off, a variable
    dragged, a quest's stage, an item given).
  - **The test setup** (`editor-core/src/testsetup.rs`): *Keep as the test setup* takes what
    the running game holds (the hero's level and class, the bag, flags, variables, quests,
    the clock, the party); *Play from here with the test setup* loads a game in progress
    with it on the tile, so the map's *Map enter* events (an intro) don't run. Kept per
    project in the editor's settings. **Its form** (2026-11-28, STUDIO_PLAN.md task 7;
    `studio/src/setupwin.rs`): *Test setup…* in the Play tab's bar opens a window with the
    level, the class (the forms' picker), the hour and day (or the project's start hour), and
    lists of items (picker and count), flags and variables (typed, with the ones in use
    offered), quests (picker, stage, done) and the party (placed characters' names offered),
    each with *+ Add* / *Remove*; every change is kept at once (`set_test_setup`: not a step
    of the history); *Forget it*. Script `testsetup` (and `open` / `close`).
  - **The Build tool** (B; `editor-core/src/build.rs`, the panel in `studio/src/buildtool.rs`):
    *Walls* painted along the tile edges (thin walls and fences) or tile by tile (thick
    ones), round corners, Shift for a straight line; a *Room* dragged as its floor, with
    its back walls or all four and a doorway, a floor material and a roof if wanted; a
    *House* dragged as its footprint: a new building prop in the look of a chosen one with
    one to three storeys, its door in the front, windows along the walls, and a wing of the
    house it is dragged against (one roof over both); a *Roof* alone as a rectangle, or over
    tiles painted by hand or found inside walls with a click, any shape, cut into joined
    parts; *Doors*: a door, a window or a gap clicked into a wall piece or a house's wall.
    The right button takes a wall piece, a door or a window away again. Each is one step:
    Ctrl+Z takes a house back with the prop that was made for it.
  - **Copy, cut and paste** (Ctrl+C, Ctrl+X, Ctrl+V, the map's menu): what is selected
    (characters, objects, items, scenery, zones) is put down under the pointer, on the same
    map or another one, with new numbers and names that are free there
    (`Workspace::copy_objects`, `paste_objects`). **A region of tiles** (2026-11-28,
    STUDIO_PLAN.md task 9): Alt+drag with the Select tool selects one (`Selection::Region`,
    a yellow frame on the ground; 0.35's region drag, which the new map tab had not brought
    over); copied, it is captured as a structure is (`StructureDef::capture` with the ground:
    painted ground, scenery, blocked tiles, the things whose feet stand in it; zones not, as
    in 0.35) and pasted with `MapDoc::place_structure` as one step, named things under free
    names, what falls off the map left out, the pasted region selected. Deleting a region
    empties it (`MapDoc::clear_region`), so *Cut* works on one. Its Inspector: *Copy*, *Cut*,
    *Empty it*, *Save as structure*. Script `mapdrag X1 Y1 X2 Y2 alt`.
  - **Replace with…** (Inspector): another definition of its kind in a thing's place, where
    it stands, with its name and events; several selected at once. **In a row / In a
    column** put several things in line with the first one selected.
  - **A placed prop's state** is picked among its definition's states.
  - **A character's day on the map:** *Add waypoints* makes the map's clicks add to its
    patrol route (the right button takes the last one away); waypoints and the stops of its
    daily schedule are dragged where they are drawn.
  - **The World view's cards lie where they were left** (noted in `editor/meta.ron` with
    the creator's folders and tags; *Tidy* forgets the places).
  - **A new map, a map's size** (`mapedit.rs`: `create_map`, `resize_map`; the agents'
    `create_map` and `resize_map` tools run the same): *Map* in *New…* (name, width and
    height in tiles, the material its ground is filled with: grass when the game has it) and
    *+ New map* in the Project browser; the map's Inspector has *Size* with *Resize* (one
    step; the top left stays, ground and scenery beyond the new edges go). Commands
    `map.new NAME [W H] [GROUND]`, `map.resize W H`. (Missing until part 10's empty places
    asked for them; an agent's `create_map` also closed the map in front, no longer.)
  **2026-11-29: the last open points.** **The console and script errors as panels** of the Play
  tab (`play.rs`; the engine's `Game::console_lines`, `Game::script_errors`, the errors of a
  failed reload kept): *Console* (the developer console's lines, a line to type and *Run*) and
  *Script errors (N)* (red, opened by itself when a new one comes; a click opens the script at
  its line: `Workspace::script_error_place` / `scripts::error_place`, the file that didn't
  compile or the innermost function called). **An Inspect click** opens a small menu: *Its place
  on MAP* (its map's tab with it selected) or *Its definition* (a thing spawned in play has only
  that); the menu opens on the click's release (on the press, the release closed it again: mended
  in the integration). **Lights in the Outliner** (a *Lights* group: placed lamps, characters
  carrying light, glowing scenery by kind, each with eye and lock) and *Layers* *Light and
  darkness* (with the hour) and *Fog and weather*, the same switches as the bar's; **a hidden lamp
  gives no light** in the view (`Scene::lights` takes the view's `Hide`: what the Outliner hides
  or a layer switches off). **The canvas's picture kept:** the test
  `the_canvas_draws_the_house_as_the_kept_picture` draws the example's house with `MapView::shot`
  (grid, blocked tiles, zones) and compares it with `crates/studio/tests/golden/map_house.png` (3 %
  tolerance; `RUSTPG2D_BLESS=1` rewrites it; skipped without a graphics adapter unless
  `RUSTPG2D_GPU_TESTS=1`; egui_kittest's wgpu snapshots are not among the dependencies).
  **One clipboard for maps** (integration): the view's Ctrl+C / X / V and the commands
  `map.copy` / `map.cut` / `map.paste` share `Workspace.clip` (the shell's own clipboard is gone).
  **A command's selection reaches the view:** `Workspace.picked` holds what a command selected on
  a map (a paste, a duplicate, a move: all of it), which that map's view takes as its selection
  (it used to overwrite `ws.sel` every frame). **The Map menu** keeps the map's own commands (open,
  new, resize, events graph, close, settings, link) and puts the other 41 in submenus *Place*,
  *Ground*, *Selection*, *Routes*, *Build*, *Structure*, *Outliner* (`shell::MAP_SUBMENUS`; test
  `the_map_menu_keeps_its_commands_in_submenus`: eight entries or fewer at the top).

  **2026-11-28:** *Test setup…*: two rows with a picker (two items, an item and a quest) no
  longer share an egui id (the red *First use of widget ID* warnings); `testsetup` and its
  status print the day as the window's field shows it (from 1).
  **2026-11-28:** the map's bar stays one line: short of room, *Weather*, *Blocked tiles*,
  *Zone areas*, *Grid* and *Light* (with its hour) fold into a *Show* menu, then the events
  graph and the zoom into *More*; only with everything folded does it wrap (`BarFit`, measured
  on the frames before; seen at 1600, 1100 and 800 points wide with *Light* on). A
  schedule's stops in the Inspector are titled by hour and place (*07:00 at 30, 23*, *15:00
  at bench_west*, *20:30 at guest_bed in house*), a patrol by its waypoints (*4 waypoints ·
  Ping pong*). The World view cuts a card's name to the card's width (whole on hover) and
  leaves out the size below it when, zoomed out, the cards lie too close for both.
  **2026-11-28:** the Inspector's changes are steps named as the definitions' forms name
  theirs: *elder: Facing*, *Zone bark_well: Width*, *village: Darkness* (the map's settings),
  *guard: Triggers* (`Workspace::object_step_name`; named before the change, so a new name typed
  is a change of the old one). *Test setup…*'s day is the calendar's as the game shows it (the
  calendar plugin's *Spring 1* on the first day): the window's field, `testsetup day N` and the
  summary show the engine's days passed + 1 and store N - 1 (`TestSetup::calendar_day`); the
  line above (*from 1*) showed 0 and 1 both as day 1. Tests
  `the_inspectors_steps_are_named_by_what_changed`, the Outliner's and the event's tests updated,
  `the_day_is_the_calendars_and_stored_as_days_passed`; in the window the History read *village:
  Darkness*, *Zone bark_well: Width*, *elder: Facing* after those three changes (made with
  `clickon`), and a test-play from a setup of day 3 had `day=2` and the HUD's *Windday, Spring 3*.
  **2026-11-28:** the three points this part still had open. **Hiding and locking in the
  Outliner:** every row has an eye and a lock (drawn on hover and while set; named *Hide elder*,
  *Lock elder*, *Hide all Characters* for tests), each group one for all its rows; a scenery row
  (*Young Oak x 311*) is every piece of that prop. Hidden: not drawn, not hit by a click, a box
  or the hover frame, its name and zone area not shown; locked: drawn, but clicks and drags go
  through it. The creator's view only: kept per map in `editor/meta.ron` (`AssetMeta::hidden` /
  `locked`, keys `e12`, `z3`, `s:oak`; `Workspace::set_view_marks`, `clear_view_marks`), written at
  once, no step of the history (an undone note keeps the view as it is now:
  `Meta::keep_view_of`, the World view's card places too), never in the map file; a deleted
  thing's marks go with it. The Outliner's *...* menu: *Show all*, *Unlock all*. Script `mapact
  hide|show|lock|unlock`, `[mapview]` `hidden=N locked=N`. **A structure's ghost:** the Place
  tool draws the structure under the pointer half see-through as it lands (its ground, scenery
  and things, with its outline): the structure made into its small map once
  (`structdoc::as_map`, as its tab shows it) and drawn with the view moved to where its corner
  falls, again only when its definition changes. No red: placing a structure refuses no place
  (what falls off the map is left out). **Schedule stops by clicking the map:** *Add stops on
  the map* under the Inspector's *Daily life › Schedule* (a button a form's owner asks for under
  a field: `form::FieldButton`), or `mapact stops`: each click adds a stop on the tile an hour
  after the latest one (08:00 the first; 0.35 added two hours), a click on a prop with a use spot
  (bed, chair, bench) makes the stop go to that prop by name (an unnamed one gets a free name in
  the same step); the right button takes the last stop away; Esc or the button again ends it;
  one step a stop, *tomas: a stop at 12:00* (`Workspace::add_stop`, `remove_stop`). Waypoints and
  stops aren't added at once.

  **Decided while building.**
  - **The world is drawn by the engine, the editor's marks by both.** What lies on the ground
    (zones, the grid, blocked tiles, frames) is drawn in the same pass with the ground's
    camera; names and handles are egui's, so they stay sharp at any zoom.
  - **A map's view state lives with its tab**, not in the workspace: two tabs of two maps
    each have a camera, a tool and a selection. The map pressed on becomes the one being
    worked on (commands and agents act on it).
  - **The tools' and the view's switches are different words** (*Zones* the tool, *Zone
    areas* the switch): the UI test that clicks them by name found the two *Zones* buttons.
  - **What a prop is decides how it is placed**, not which tool was picked first:
    `Workspace::prop_acts`. The creator can still turn either into the other.
  - **Scenery has no number**, so a selected piece is told by what it is (`Selection::Scenery`
    holds the decoration); moving it changes the selection with it.
  - **The game in the tab reads the project's files**, like the runner: playing saves first.
    Its clock is the tab's: `Game::step` (new) moves the game on by hand, several times a
    frame to fast-forward; `Game::thing_under_pointer` (new) says what a click would open.
  - **A test setup is made by playing**, not by filling in a form first: play to where the
    test starts, keep the state. (Its form came later, for changing one: 2026-11-28.)
  - **A value that may be left out is one control with a way to say "none"**, also when it
    is plain text or a number: the schema the forms read writes `Option<String>` like every
    other optional thing (`tidy_schema`). The map's fight music showed it: it was a bare
    text field, it is a sound picker now, and the rename check found that renames follow it.

  - **Changes one action makes in two places are one step** (`Change::joined` in the
    timeline): a built house is a new prop and a thing on the map, two linked transitions
    are a change of each map. Undo and redo take them together; the History panel still
    lists both.
  - **Building models follow their definitions** (`Workspace::sync_buildings`): a shape
    changed in a form, or brought back by undo, is built again where it is looked at. The
    0.35 editor did that from each place that changed one.
  - **Undoing a change to pictures reads those pictures**, not every asset: a built house
    comes and goes with the picture rendered of it, and reading everything took 1.8 s on
    the example (measured). Materials and sounds still read everything.
  - **Maps are linked where the ways are**, by drawing the two transition zones; linking by
    dragging one card of the World view onto another was dropped: it could not say where on
    either map the way is.
  - **Arranging the World view is no step of the history:** a card's place is written at
    once and changes nothing of the game.
  - **A room of thick walls stands around the floor that was dragged**, and its roof reaches
    over the walls. In 0.35 thick walls stood on the floor's own north and west tiles and
    one tile past its corner. Thin walls stand on the floor's edges as before.
  - **A door in a wall closes the room** for *Inside walls*; a doorway left open doesn't
    (the room's own *With a roof* doesn't need the walls closed).
  - **What was built is saved as a structure with the Select tool** (a box around it, *Save
    as structure*): the Build tool's own *Built here* area of 0.35 is gone.
  - **A roof alone is drawn after what stands under it** (agreed 2026-11-27): in 0.35 and in
    the game, wall pieces in the southern and eastern rows under a roof were drawn over its
    eaves, and someone in that corner of the room over the roof, because things with
    overlapping footprints went by their feet. `iso::Footprint` has a `base` now (how high
    its underside is: a building without walls rests at its *height*), and what is raised
    comes after what stands under it. With the hero inside, the roof is cut away as before.
  - **One clipboard for a map's things** (2026-11-29): the view's keys and the commands share
    `Workspace.clip`, so what was copied by one is pasted by the other.
  - **What a command selected is handed to the view** (`Workspace.picked`), which owns the
    selection of its map; the view no longer overwrites what a command just selected.
  - **The Map menu stays short:** the map's own commands at the top, what works on things on it
    in submenus (a test holds the top to eight entries).
  - **What the view hides gives no light either**, so hiding a lamp shows the room without it.
  - **Where a building stands is the creator's choice** (the maintainer, 2026-11-30): the Build
    tool doesn't refuse a house over water or anything else; it builds where it is dragged.

  **Engine.** `Game` embeddable (part 1). The canvas draws through the engine's renderer into a
  texture, as the old `canvas.rs` drew on the screen. Added for the Play tab: `Game::step`
  (devices and one update, what `frame` does before drawing) and `Game::thing_under_pointer`.
  For the Build tool: `Assets::load_sheet` (one picture read again, a built house's, instead
  of every asset); `iso::Footprint::raised` and `PropDef::raised_by` (the draw order of roofs).
  For the Play tab's panels (2026-11-29): `Game::console_lines` and `Game::script_errors` (the
  errors of a failed reload kept).

  **Found by the walkthrough (2026-11-28 / 29):** a prop with one state besides its first (a
  lamp, a lever) is placed as a thing (the test counted the states wrongly); placing says what
  and on which tile, scenery with a *Make interactive* button on the status line; a new count in a
  list starts at 1 and a 0 says what it means; quests are listed by title; the bar's *Show* and
  *More* are menu buttons with a triangle (*Show* lit while a folded switch is on), checked at
  100 / 125 / 150 % and 1500 / 1100 / 900 px; the light theme gives checkboxes, fields and buttons
  an edge and no black scroll bar; the Inspector scrolls only up and down; every list's buttons,
  fold triangles, sections and menu entries have names of their own. Tests
  `placing_says_what_and_where_and_scenery_offers_make_interactive`,
  `a_new_entry_counts_one_and_what_zero_means_is_said`,
  `no_two_controls_of_the_overview_share_a_name_and_menus_are_named_by_their_titles`. Open: at
  150 % and 900 px the window's own menu bar loses *Help* and *Play* off its right end.

  **Verify.** Editor script: each tool on a scratch copy (paint, place, turn, link two maps),
  `status` fields as today; the Play panel started from a tile, a flag set in the State panel
  changes a dialog; `egui_kittest` snapshot of the canvas with the Outliner. Frame times of the
  canvas on the largest map.
  - Done so far: `things_are_placed_changed_and_removed_on_a_map_step_by_step` (the core:
    placing on the grid, refusals, the Inspector's round trip, a zone cut to the map,
    copies, six named steps undone to a clean map); `egui_kittest` on the tab without a
    graphics adapter (`mapview::ui_tests`: the Outliner selects, the form shows a
    character's sections and not a prop's, a typed name is a step, *Delete* and undo; the
    tools' lists arm what is clicked). In the window on a copy of the example, by real
    clicks at tiles (`mapclick`, `mapdrag`): a guard placed, dragged two tiles, turned,
    duplicated, a spawn zone drawn, collision painted with both buttons, each undone by its
    name; the village by night with its lamps, from above, the house fitted. The village
    (80 x 60 tiles, 130 things, 475 pieces of scenery) draws in 0.4 to 1.9 ms a frame (CPU).
    The agents' smoke client passes with `screenshot_map` answered (725 x 459 px).
  - `scenery_ground_scatter_and_structures_are_steps_of_a_map` (a rock as scenery, made
    interactive and back, refused while it has a name; moved scenery told by its new place;
    a rectangle of cobblestone on tiles; two scatter dabs as one step; a structure; all
    undone to the map as it was). `mapview::ui_tests`: the Terrain list picks a material;
    the Outliner's *Young Oak x 311* selects them all, *Make interactive* and *Make scenery*
    are two named steps. In the window: a cobblestone stroke, a pond as a rectangle on
    tiles, a field as a line, a fill; an oak, a row of fence, a forest brushed on, a small
    cottage, a chest (placed as an object); a tree picked by a click and dragged three
    tiles; twelve steps undone by their names.
  - Playing, in the window: started on a village tile (the intro runs, as in a new game);
    `shrine_lit` set and `mira_talks` given a value through the State's functions, both in
    the game's own status, the achievement that waits for the flag unlocked at once; kept
    as the test setup (`L1:items0:flags2:vars1…`) and there again in the next game, which
    starts without the intro; paused, the game's clock stands at 08:08 through a second and
    a half and one step, runs eight game minutes in two seconds at 4x and none to speak of
    at 1/4; the elder answers E; an *Inspect* click on a market stall opens the stall's
    definition. The setup's form: `what_is_set_in_the_form_is_the_test_setup` (level 3 by
    AccessKit, a row added and the potion picked from the list, a flag typed: the same in
    `test_setup()`; *Forget it*: nothing kept). In the window on a scratch copy: *Test
    setup…* open, level 3, a potion and `shrine_lit` set (the window shows them),
    `play village 20 20 setup`: the game's status has `level=3`, `shrine_lit` among its flags
    and the potion in its bag. `a_crafted_save_has_the_setup_and_finds_the_party` (and a running game's
    state gives the setup back). Not shown: a line of dialog changing with a flag set in
    the panel (the scripted hero did not get to face the walking child whose line it is).
  - `the_world_is_surveyed_and_two_maps_are_linked` (the example: 19 maps all reached from
    the village, no way that leads nowhere; two unlinked transitions are two problems,
    linked they are a pair, as two steps named *Link house and village*; the map being
    worked on stays). `references_agree_with_renames` covers the map's settings (music,
    fight music, an edge's map, a parallax layer's sheet). In the window: a transition
    drawn in the house and one in the village link themselves; the World view shows 19 maps
    and 38 ways; the village's settings in the Inspector; the elder's day (07:00 by the
    well, 13:00 on the bench) drawn on the square. `mapview::ui_tests`: 311 oaks selected
    and saved as *Oak grove*, undone by its name. A Town Guard dragged from the Project
    browser's row onto the village stands where it was let go.
  - `things_are_copied_to_another_map_replaced_and_put_in_a_row`,
    `a_characters_route_and_day_are_changed_on_the_map`,
    `a_maps_card_place_is_noted_with_the_creators_order`; `mapview::ui_tests`: two
    characters put in a row, copied and pasted, one replaced by a guard picked from the
    searched list, all undone. In the window: the elder copied in the village and pasted
    there and in the house (undone by its name); four clicks add waypoints 5 to 8 to the
    guard's route, the right button takes the last away, one is dragged, Esc ends; the
    chest's Inspector offers its states; a card of the World view dragged lies there after
    a restart. Not done by real keys: Ctrl+C / Ctrl+V (the script calls what they call).
  - A region copied with its ground: `a_region_is_copied_with_its_ground_and_pasted_as_one_step`
    (a 3 x 3 patch of stone with a blocked tile and a named barrel, copied and pasted at
    10, 10: the stone, the blocked tile and `barrel_2` there, one step, undone in one; over
    the map's edge what fits; a region deleted is emptied in one step). In the window on a
    scratch copy: `mapdrag 25 18 28 20 alt` selects `r25,18:4x3` (the frame on the ground,
    the Inspector's *4 x 3 tiles*), *Copy*, the pointer at 33, 26, *Paste*: "Pasted a region
    of 4 x 3 tiles with its ground", the grass corner of the source now on the cobbles there;
    `edit.undo` "Undid: Paste a region of 4 x 3 tiles", the cobbles back.
  - The roof's order: `a_roof_alone_is_drawn_after_what_stands_under_it` (wall pieces in
    its southern and eastern rows and someone inside near that corner are covered; what
    stands in front of it is still in front). In the window: a room of timber walls with
    its roof, no wall top over the eaves; played with the hero inside, the roof and the
    front walls are cut away around him.
  - The Build tool: `walls_rooms_houses_and_roofs_are_built_as_one_step_each` (a thin wall
    round a corner, a piece taken away, a room of thick walls with a floor on a free site,
    its inside found once the doorway is walled up, a window piece and a door put in and
    taken out, a two-storey house undone and redone as one, a wing joined to it, an L of
    roof in two joined parts, a roof as high as the walls under it; all undone to the map and
    the definitions as they were), the 0.35 tool's eight unit tests (`build::tests`), and
    `mapview::ui_tests` (the panel's lists pick a wall and a look, marked tiles get their
    roof with *Build roof*, one undo takes it and its props away). In the window by real
    drags and clicks at tiles (`mapbuild`, `mapdrag`, `mapclick … right`): a stone wall, a
    room of plaster panels closed by four drags, a door and a window clicked into it, its
    12 tiles found by a click inside and roofed, the door taken out again; rooms of stone
    and timber walls with a floor and a roof; a painted L of roof built with Enter; a
    two-storey cottage; a stone house with a wing over one roof and a window clicked into
    its wall. Not shown: a built house played in the game from the editor (it is the same
    prop data 0.35's tool made).
  - Hidden, locked, a structure's ghost, stops by clicks (2026-11-28):
    `meta::tests::hidden_and_locked_things_are_kept_in_meta_and_leave_with_the_thing` (two
    things and a prop's scenery marked, written to `editor/meta.ron`, no step; an undone note
    keeps them; deleted, the marks go; *Unlock all*; the map file knows nothing),
    `mapview::ui_tests::things_are_hidden_and_locked_in_the_outliner_and_clicks_go_through_them`
    (the elder hit where he stands until his eye or lock is set, *Show all*, a group's eye,
    `mapact show`, no step), `schedule_stops_are_added_on_the_map_one_step_each` (a tile, then a
    chair placed for it: the stop goes to the chair, now named; refusals; the right button; all
    undone), `the_schedules_button_makes_the_maps_clicks_add_stops`. In the window on a scratch
    copy: the village's oaks (311 pieces) and both oak objects hidden from the searched
    Outliner, the trees gone from the picture, `hidden=3`, `meta.ron` with `s:oak_tree`; a
    garden, a pond and a small cottage followed the pointer half see-through, the pond placed
    where its ghost was; tomas's *Add stops on the map* clicked, two tiles and the west bench
    clicked: stops 21:00, 22:00 and *23:00 at bench_west*, the right button took the last away,
    the History read *tomas: a stop at 21:00* … *tomas: the stop at 23:00 taken away*. Not seen
    then: a hidden lamp's light (the light preview still lit it: mended 2026-11-29).
  - The last points (2026-11-29): `mapview::ui_tests::lights_are_listed_and_a_hidden_lamp_gives_no_light`
    (a brazier's eye, the group's eye, the scenery layer), the canvas's golden picture (looked
    at), the mapview test that a view's copy, a command's paste and the command's selection all
    reach the view, `the_map_menu_keeps_its_commands_in_submenus`. In the game on a scratch copy:
    a two-storey house built with the Build tool's core stands in the village with door, windows
    and roof and stops the hero; a dialog line under an *If* on a flag changes once the flag is
    set while playing (the console's `flag`, as the State panel writes it). In the window
    (integration run): the *Script errors* panel after a sign's event ran with *Try it*, a click
    on the error opening `signs.rhai`; *Console* running `give potion 2`; the Inspect menu's *Its
    place on village* and *Its definition*; the *Lights* group with 20 lights, a brazier hidden
    and its glow gone, the Layers menu; `shrine_lit` set through the State panel's field; a house
    built on a new map and played; Ctrl+C / Ctrl+V in the view, then `map.paste` from the same
    clipboard with the command's selection shown and undone. Not seen: a character's line
    changing with a flag set in the State panel (villagers walking past took the E).
  - Mended in the second round (2026-11-29): a thing gone to (Inspect's *Its place on MAP*, Go to
    anything, problems, usages) is centred in the view, zoomed in to at least 80 % (`MapView::go_to`;
    an Outliner click still moves the view only when the thing is out of it; the `[mapview]`
    status's `at=X,Y` = the tile in the middle: `at=28.0,18.0` at 0.60 became `at=34.0,22.5` at
    0.80 after *Its place on village*; no unit test: the canvas needs a GPU); drop zones take only
    the payload they accept (`dragref::released::<T>`: the map view called
    `dnd_release_payload::<FromLibrary>` first, which takes any type, so a definition dragged
    from the Project browser onto a map was lost; test
    `dragref::tests::a_drop_of_another_type_is_left_for_the_zone_that_takes_it`, in the window the
    potion dragged onto the village placed); assets dragged onto a map or a field in a torn-off
    window are taken there (`dragref::carry`: the system gives the release to the window the drag
    began in, the shell hands the payload to the window under the pointer; test
    `a_drop_handed_from_another_window_is_taken_where_it_was_let_go`; in the window a potion from
    the browser dropped on a torn-off recipe's *Result*). Not checked: drags that start in a
    torn-off window and a real mouse (the script's pointer is the main window's); the target field
    doesn't light up while an asset is carried over another window.
    **2026-11-30: it lights up now.** While an asset dragged in one window is carried over
    another, the window it is dragged in works out where its pointer is in the other from the
    screen places (`windows places`) and hands that to it as a hover each frame
    (`dragref::over`, the shell's `dragged_outside` / `window_at`); there a field under that
    point shows the green / red frame (and the refusal beside it) as in the main window
    (`dragref::hover_payload` in `onto`), and so does a map: green for what it puts down, red
    for anything else (a map in the main window too, which showed nothing before). Both windows
    are drawn again while it is there. A drop let go on a map in another window lands on the
    tile where it was let go (`dragref::elsewhere`: the map took the other window's last pointer
    place). The script holds a drag with `draghold X1 Y1 X2 Y2` and lets go with `dragrelease`.
    Test `dragref::tests::a_drag_of_another_window_lights_up_the_field_under_its_pointer_here`;
    in the window the potion from the browser held over a torn-off recipe's *Result* framed it
    green, over its *Skill* red with "This field names a skill or proficiency, not an item" (and
    refused when let go), a barrel held over the torn-off village framed the map green and was
    placed at the tile let go on. Still not checked: a drag begun in a torn-off window (the
    script's pointer is the main window's) and a real mouse. **The `[mapview]` status** says the
    map's size (`size=80x60`).
- [x] Part 7: Events, conversations and scripts — `feature/studio`

  **Goal.** What happens in the game is as easy to write and to read as it is to place a prop.

  **Design.**
  - **The event sheet** replaces the trigger editor (`widgets.rs`): *When* / *If* / *Do* as rows
    with a one-line summary each, opened in place; drag to reorder, fold, select several, copy
    between characters and maps; the action palette searched and grouped as `07-events.md`;
    *Try it* plays from here with the trigger fired.
  - **Conversations:** runs of *Say* and *Choice* actions shown as a conversation: who speaks
    (with the portrait), the branches of a choice side by side, conditions on them; written like
    a script, line after line. Beside it the game's own dialog box drawing the selected line
    (fonts, skin, message codes). Stored as the actions they are.
  - **Flags and variables:** a page listing every flag, variable and text variable with where it
    is set and where it is read (the API table's collectors and `refactor.rs`), a note for each,
    and rename.
  - **Scripts:** files in tabs, the functions of a file as an outline, completion and
    documentation from the API table, errors at the line, *Go to* for ids, a function run in the
    Play panel.
  - **Documents of their own:** the map's Events graph (`graph.rs`) and visual scripts
    (`nodes.rs`) on one node canvas, the cut-scene timeline, the animation editor, the quest
    designer.

  **Progress.** The event sheet (`studio/src/sheet.rs` over `editor-core/src/events.rs`): every
  list of triggers, conditions and actions in every form is shown by it (a placed character's
  Inspector, a zone, the map's own events, a definition, the branches of an *If*).
  - **An event is a line**, *When the player uses it or talks to it, if the flag met_elder is
    not set · 3 actions*, opened as **When** (the event and what it names), **If** (its
    conditions; none: *always*) and **Do** (its actions), with *Only once* under them.
  - **A condition or an action is a line that says what it does** (`events::action_summary`,
    `condition_summary`, `trigger_summary`): *Elder: "Welcome, traveller."*, *Give 2 x Healing
    Potion*, *It changes to the state lit*, *If the flag … is not set: 2 actions, else 1*,
    definitions by their names. Kinds without words of their own show their name and plain
    values. A click opens the row in place with its fields (one row of a list at a time).
  - **Rows are dragged** to another place in their list; a row's menu moves it up and down,
    duplicates, copies, cuts, pastes above and deletes; *Paste* beside *+ Add…* puts the
    copied row at the end of any list of its kind: another event, another character,
    another map. Whole events are copied the same way.
  - **+ Add an action…** is a searched palette in the manual's groups (Talking, Game state,
    Entities and the world, Cut-scenes and effects, Rules, Magic), each kind with the engine's
    own comment as its help and starting as the engine's template (a count of 1, not 0).
    **+ Add an event…** offers the events that reach that owner, the likeliest first, as
    sentences. Lists of events are open in a form also while they are empty.
  - **Scripts in tabs** (`studio/src/scriptedit.rs` over `editor-core/src/scripts.rs`; the
    Project browser's *Story › Scripts*, with *+ New script*): a file with its colours and
    line numbers, its functions as an outline, suggestions while typing (the script API with
    its documentation, the project's own functions, and inside a string argument the ids it
    can name: items by id and name, maps, a map's spawn points, flags, states…), the
    signature of the call being written with the current parameter marked, brackets and
    quotes closed, new lines indented, Ctrl+click on a function to go to it (also into
    another file). The text is checked a moment after typing stops: ids that aren't there,
    functions named in strings that no script defines, what the compiler says, each
    underlined and listed with its line. Scripts are saved with everything (Ctrl+S, before
    playing); a problem of the project check that is in a script opens its tab at the
    place; a file changed outside (a rename, an agent, another program) is taken, or asked
    about when the tab has changes of its own.
  - **Conversations are written in the sheet**, line after line: a *Dialog* row is who
    speaks (typed, or picked from who has spoken here and the names that fill themselves in;
    a character of that name shows its face) and what is said, changed where it stands;
    *+ Line* adds the next one, spoken by the other of two people who take turns. A
    *Choice* is a line that *asks*, with its answers under it and under each answer what it
    leads to (lines, any actions, another question): the *If* behind the question that
    asks for that answer, made by *+ then…* and shown there instead of as a row of its own.
    Taking an answer away takes what it leads to with it and moves the later answers up.
  - **Try it** on an event of a placed thing, a zone or the map (the Inspector): the game
    starts in the Play tab with the hero beside the thing (in the zone) and the event raised
    a moment later, with the test setup's flags and things, so what the event does is seen
    at once; when its conditions don't hold in that game, the bar says that nothing ran.
  - **The cut-scene timeline** (`studio/src/timeline.rs` over `editor-core/src/cutscene.rs`;
    at the top of a cut-scene's tab): a row per track with its cues as boxes on a time axis
    (waiting ones blue, the others green, close ones stacked in lanes); a click or a drag on
    the axis moves the playhead; a cue is picked with a click, moved in time by dragging and
    changed under the rows (when, whether it waits, its action's fields); a track's name
    adds cues at the playhead from what that kind of track offers. *Show its map* puts the
    map's tab above the timeline, looking at the moment: each actor where it is then (a
    ring with its name, thin while walking) and the camera's frame. *Play from here* plays
    the cut-scene in the Play tab from the playhead.
  - **Flags and variables** (`studio/src/namespage.rs` over `editor-core/src/names.rs`;
    *Story › Flags and variables*, tab `names`): every flag, variable and text variable with
    how often it is set and read; one that is only ever set or only ever read is marked
    (mostly a name typed two ways); a note for each, kept in `editor/meta.ron`. The one
    opened lists every place it stands (a definition, a placed thing, a zone, a map's own
    events, a script's line), each a link there, and *Rename everywhere* follows it through
    definitions, maps and scripts as one step, undone by renaming back.
  - **Visual scripts on a canvas** (`studio/src/nodesview.rs` over
    `editor-core/src/visualedit.rs`; a visual script's tab): its name, parameters and result
    as a form on the left, its nodes in the middle, and on the right what the selected node
    does, what is wrong (a click shows the node) and the Rhai the game runs. The background
    dragged moves the view, Ctrl+wheel zooms; a node is moved by its title (every selected
    one with it), linked by dragging from a pin to another, and a link let go in empty space
    opens the palette with the nodes that take it. Right-click or Space opens the palette at
    the pointer: searched, in the manual's sections (flow, values, maths, the project's
    visual scripts and script functions, the script API). An input without a link is typed
    into the node (a number, a tick, a text; an id from what the project has); Delete takes
    the selected nodes away, Ctrl+C / Ctrl+V / Ctrl+D copy them with the links between
    them, *Group into a function* (Ctrl+G) makes them a visual script of their own, called
    in their place; a node that calls a visual script opens it with a double click.
  - **The quest designer and find in scripts** (2026-11-28; `editor-core/src/quests.rs`,
    `studio/src/questshop.rs`, `editor-core/src/scriptfind.rs`, `studio/src/scriptedit.rs`): a
    quest's tab starts with the quest told from the project (giver and where it stands, how it
    is offered, each step's target counted on the maps, rewards, before and after, what would
    keep a player from finishing it), every place a link, and 0.35's step buttons (*Add a
    step*, *Up*, *Remove* keeping a step's line, marker and *Done when* together). A script's
    tab has Ctrl+F (find as typed, Enter / F3, *Same case*, Escape) and *In all scripts* (file,
    line, text; a click goes there). Found on the way, open: the quest form's *Giver* field
    shows a placed character's name (`tilda`) in red as missing: it is treated as a character
    definition's id (mended 2026-11-28, see the notes of this part).
  **2026-11-29: what was still open.** **Rows into another list** of the same thing (another
  event; into or out of an *If*'s branch; never an *If* into its own branch; stale drags
  refused): every list knows its JSON pointer under the outermost list shown, and rows dropped
  into another are moved there as one change (`CrossMove`, `move_across`); a drop on a row
  inserts before it, on a list's *+ Add* line at its end. **Several rows at once:** Ctrl+click and
  Shift+click choose rows of one list (a line of talk by its number); the menu acts on all of
  them (*Copy 2 actions*, *Cut*, *Delete*, *Move up / down*, *Duplicate*, *Switch off*) and a drag
  takes them all, one step each; the clipboard holds several rows. **An *off* mark:** *Switch
  off* wraps an action in `Action::Off { action }` (appended; the runner skips it, `walk` /
  `walk_mut` enter it so renames follow, labelled *Switched off*, not in the palette); the row is
  struck through and starts *(off)*; *Switch on* takes it out again. **The *When* inside an
  event** (`sheet::when_row`, `form::choice_fields`) offers what *+ Add an event…* offers for
  that owner; a kind already set that can't reach it is kept and marked *(kept: it doesn't come
  here)*. **Conversations:** a question's answers stand in columns when each gets 220 points,
  else one under the other; while a *Dialog* or *Choice* line is written (or chosen), the game's
  own dialog box draws it under the row (skin, fonts, message codes, the speaker's portrait, the
  answers: `studio/src/dialogpreview.rs` over the engine's new `Game::draw_dialog_preview`, a
  silent game of its own; it waits while a game runs in the Play tab, as the title preview does).
  **`{name}` placeholders** in the texts of definitions and maps and in scripts' string arguments
  count as reading the text variable of that name (when one exists, else the variable) and follow
  *Rename everywhere*. **A function run in the game:** a script outline's right-click *Run in the
  game…* (a function with parameters asks for their values: `3`, `"Ann"`) saves the script and
  calls it in the console of the Play tab's game 0.8 s later (a game on the start map is started
  when none runs); what comes back shows in *Console*. **Visual scripts:** Shift+drag on the
  background draws a box that selects the nodes it touches (Ctrl adds), the view holding still;
  *Fit all* above the canvas, and Home (`visualedit::boxed` / `bounds`).
  **2026-11-29, second round:** ***Try it* in a prop's or a character's own tab** (the only kinds
  with definition events): the event is played for a placed one of the definition
  (`Workspace::placed_one`, the start map first; `Game::raise_one` with `EventAt::Definition`),
  the hero on a free tile beside it (`mapedit::beside`, shared with the Inspector). A definition
  placed nowhere can't be tried from its tab: a toast says to place it first (a stand-in would
  need an engine function to add a thing to a running game). **2026-11-30:** it can: the game
  starts where it starts (`Workspace::start_tile`: the start map's spawn point, with the test
  setup) and a stand-in of the definition is put on a free tile beside the hero, in front of
  them when that one is free, facing them (`Game::add_stand_in`, the engine's one addition: a
  runtime entity of a spawn uid made as spawners make theirs, `occupy` called), then the event
  is raised for it. Only the running game has it: no map file, save or step of the history.
  Tests: the engine's `editor_play` (the stand-in's event plays, an unknown definition gets none,
  the map file stays without it), `mapedit::map_tests::a_definitions_events_are_tried_for_a_placed_one_of_it`
  (`start_tile`); in the window a new prop *Talking barrel* (from the barrel, an Interact event
  saying a line) placed nowhere: *Try it* played the village with the barrel beside the hero and
  its line in the dialog box, the history at 0/0 and no map file naming it. **A script's line gone to is
  marked:** a clicked script error, a problem or a function puts the caret past the line's
  indent, scrolls there and marks the line for 4 seconds (a band and a bar in the margin; typing
  ends it; the `[script]` status adds `:line=N`). **The *Run … in the game* window** opens in the
  middle of the window, at least 380 points wide. **Open script tabs follow what the editor
  writes** (`scripts_rev`, raised by the file watcher too): every open script tab, in view or not,
  compares itself with its file; an unchanged one takes the new text, one with changes shows its
  *Take the file's* / *Keep mine* bar, and saving it is refused with a toast until that is
  answered (`watch` lists such scripts, `watch reload|keep` answers them). Still open, found on
  the way: errors of a *Run in the game* call show only in the Console, not under *Script
  errors*; `hook_new_function` refuses while the script is unsaved but reads `ws.db`, which knows
  only the script tab shown last (and its refusal can be scrolled out of view on the Scripts &
  plugins page). Nothing of the design is left.
  **2026-11-30: done.** A line run in the developer console that fails (typed into the
  Play tab's *Console*, or *Run in the game…*) is a script error too: the engine keeps it with
  the others as `console LINE: …` (`ScriptHost::report`), so *Script errors* lists it, the
  status counts it in `scripterrors=` and a click opens the script at the line of the project
  function it failed in (`scripts::error_place` reads Rhai's `in call to function '…'`); the
  Console still shows it once. Tests: the engine's `editor_play` (`console_command("boom()")`),
  `scripts::tests::a_script_error_of_the_game_leads_to_its_file_and_line`; in the window
  `boom_test()` (a `throw` on line 3) run with *Run in the game…*: `scripterrors=1`, the panel
  opened by itself, `playerrors 1` went to `boom.rhai` line 3.
  **+ New function** gets the scripts open in tabs with changes not saved from the shell
  (`Shell::unsaved_scripts`, every tab's own state, shown or not) and refuses while `hooks.rhai`
  is one of them, in a red toast (`toasts::refuse`) besides its line on the page; the script's
  `hooks new` asks the same.
  Tests: `gamesettings::tests::hooks_are_registered_ordered_switched_off_and_get_a_new_function`,
  `gamepages::ui_tests::a_hook_gets_a_new_function_and_is_switched_off` (the toast), the
  shell's `a_script_the_editor_writes_is_taken_by_its_tab_or_asked_about`; in the window
  `hooks.rhai` typed into, the Scripts & plugins page in front: *+ New function* for *damage*
  refused in a toast, `hooks=` unchanged.
  - **An animation is seen and played in its tab** (2026-11-28, STUDIO_PLAN.md task 6;
    `studio/src/animshop.rs`, 0.35's `anim_editor.rs` preview): a stage of 260 x 220 with a
    straw dummy and the animation at the playhead drawn as the game draws it at twice its size
    (each cel's frame at its pose from `Cel::pose`, additive ones adding their light; the
    particles as round dots; a flash of the target tints the dummy, one of the screen the
    stage), *Play*, *Pause*, *From the start*, *Loop* (on), and a strip of time with a row a
    kind (bars for what lasts, a mark with its name for a sound, a ruler, the playhead dragged
    or clicked). The form below stays the editor; the stage reads the definition every
    frame. Sounds are not played. 0.35's tint mixed egui's premultiplied colour values and
    darkened the dummy where a white flash should brighten it: mixed unmultiplied now.
  - **The events graph's logic** (2026-11-28, STUDIO_PLAN.md task 3; `editor-core/src/graph.rs`,
    0.35's `graph.rs` without its window): `Workspace::events_graph(map, all_fns, focus)` =
    the map as it is being edited (else its file) and the saved script files, built into
    nodes (who has events, their events, the script functions reached, the maps led to) and
    edges (owns, calls, event, state, travel, from the action row they start at), and a
    `Card` a node: its heading, what it is, its lines in the event sheet's words
    (`events::trigger_summary` / `condition_summary` / `action_summary`: 0.35's own short
    summaries are not carried over), with `first_row` where the actions begin. `Graph::dump`
    is its text form (`trigger entity 12 #0 | Event: When … | …`, `calls trigger entity 12
    #0 [row 1] -> fn talk`).
  - **The events graph's tab** (2026-11-28, STUDIO_PLAN.md task 4; `studio/src/graphview.rs`):
    *Events graph* in a map's bar, or *Map › Events graph* (`map.graph`), opens *Events:
    village* (`Tab::Graph`). Cards in four columns (0.35's layout: an owner's events beside
    it, functions and maps level with what leads to them) on an `egui::Scene`; lines in five
    colours with a legend, from the action's line where they start there; the pointer on a
    card lights its lines. A click on a card goes where it is edited (`Shell::go_to`: the map
    with the thing selected, the script at the function, the map); **nothing is edited in the
    graph**. *Everything on the map | Only what is selected* (the selection of the map's tab),
    *Functions: those the map reaches | all*, *Find* (dims the cards without it), *Arrange*;
    cards dragged keep their place for the session. Made again only when the definitions, the
    maps' history, the scripts or the choices change. F1: chapter 7's *The Events graph*
    (rewritten for the tab). Script `graph` (its tab in front): `MAP nodes= edges= focus=
    functions= search=`; `graph dump|focus entity UID|zone UID|-|functions all|map|find
    TEXT|-|click NODE|view X Y ZOOM`.

  **2026-11-28:** the event sheet's and the events graph's words say a number as it was
  typed (*Wait 0.4 s*, not the `f32` widened to 0.4000000059604645; test
  `events::tests::lines_say_what_happens`).
  **2026-11-28:** the event sheet names its steps in its own words through the forms' `Said`
  (`Said::sheet`: over the words of a field inside a row it opened, an inner sheet's kept):
  *guard: an event added (When it is defeated)*, *an action added to When the player uses it or
  talks to it (Give item)*, *a condition removed (…)*, *an action moved*, *Dialog changed*,
  *Once of When … changed*; it said *guard: Triggers* for all of them. (Within a second the
  Inspector's changes of one thing are still one step, as typing is.)
  **2026-11-28:** a visual script's *Name* and *Description* fill the panel beside the canvas
  (a narrow form: short labels, fields as wide as the panel); the Rhai there has a solid
  scroll bar for its long lines (dragged in the window). The events graph keeps small text
  sharp below 100 %: a card's text is laid out at its size on the screen, in whole pixels,
  and scaled back into the scene (`graphview::Crisp`), so `_` and `-` no longer fall between
  pixels (`to_house`, *cut-scene* at 80 % and 50 %).

  **Decided while building.**
  - **The sheet reads the values as the files hold them** (JSON, as the forms do), so it is
    one piece of code for every place a list of events can be, and a kind the summaries
    don't know yet still gets a line.
  - **The palette offers what the engine's templates offer**: *Give skill points* and *End
    cut-scene* are not in them (old data keeps them and shows them).
  - **The sheet's clipboard is the editor's own**, kept while it runs; it holds one row of
    each kind (an event, a condition, an action).
  - **A conversation is not a view of its own**: it is how the sheet shows talk, so a line,
    a question and what follows them are written where every other action is, in every
    place events are edited. It stays the actions it was: a branch is an *If* that asks for
    one answer, and an *If* that asks for more is a row like any other.
  - **A visual script is a tab like any definition**, not a mode with its own list as in
    0.35: the Project browser's *Story › Visual scripts* lists them, *New…* makes one, and
    its form (name, parameters, what it gives back) stands beside its canvas.
  - **A drag is one step of the history** (`shell::hold_step`): a node moved over many
    frames, or a cue on the timeline, is undone with one Ctrl+Z, the way typing on in one
    field is one step.
  - **The canvas's thinking is in the core** (what the palette offers and for which link,
    linking with its type checks, adding, copying, grouping): tested without a window, and
    what the script's words and the canvas both call.
  - **A cut-scene's timeline is part of its tab, and its map is a tab beside it**, not a
    window over the map view as in 0.35: the map's tab shows a cut-scene's moment for as
    long as the timeline is in view, so the two are arranged like any other two tabs.
  - **The camera's frame is drawn as the screen's**: in the game's view a rectangle on the
    ground is a diamond on the screen, so the frame is the game's window around the
    camera's middle at the size this view shows the world.
  - **A field is a flag or a variable because the field schema says so** (`schema::NAMES`,
    the table the forms' suggestions use), in scripts because the script API's argument
    kinds say so: the page, the survey and the rename are one walk over the values as the
    files hold them, so a new action that names a flag is found once that table knows it.
    An action sets, a condition reads.
  - **Renaming onto a name that exists is refused**: the two would become one, and renaming
    back could not part them again.
  - **A rename is written at once** (definitions, map files, scripts with a `.bak` of each
    changed file), as the rename of an id is.
  - **A script's text has its own undo** (the text field's, Ctrl+Z while writing): it is not
    a step of the project's history, as in 0.35. The tab keeps what was typed until it is
    saved or the editor closes.
  - **The script editor's thinking is in the core** (where the cursor is, what to suggest,
    what typing adds, how a script is painted, what is wrong in a text): tested without a
    window, and there for agents.

  - **Try it plays the one event** (`Game::raise_one`, since the second walkthrough's mends; it
    first raised the event as the game does, and the script's `mapact try NAME` still does). It starts from
    the test setup (a game in progress), so a map's intro doesn't play first.
  - **A switched-off action is a variant, not a field** (2026-11-29): `Action::Off { action }` is
    appended to `Action` as the compatibility rules ask (maps keep their triggers in the RON
    `Meta`, by the variant's name); only versions older than this branch can't read a file that
    holds one.
  - **The line being written is drawn by the game**, not imitated: a silent game of the dialog
    preview's own draws it with the project's skin, fonts and portraits, in the main window and in
    each torn-off one.
  - **Several rows are chosen within one list**; a drag between lists moves within one root (the
    outermost list shown), so an event's rows never land in another owner's.

  **Engine.** `ScriptHost::compile_check` is no longer for tests only (a script is checked
  before it is saved). `Game::raise(event, owner)` (with `EventOwner`): raises the event a
  trigger waits for as if it had just happened to a thing, a zone or the map, for *Try it*.
  2026-11-29: `Action::Off { action: Box<Action> }` (appended; a row switched off while testing),
  `Game::draw_dialog_preview` (`runtime/portraits.rs`, `ui.rs`: the dialog box drawn for a line
  and its answers), `Ui::reveal_dialog` / `take_dialog` / `put_back_dialog`.

  **Verify.** `egui_kittest`: build a trigger with a condition and three actions, reorder, copy to
  another character, undo; write a conversation with a choice and play it; rename a flag from its
  page (script and triggers follow). Screenshots.
  - Done so far: `events::tests` (every action the engine offers is in exactly one group and
    has a line, every event and condition has one, fifteen lines word for word);
    `sheet::ui_tests` (an event built from the lists: a condition, three actions from the
    grouped palette, a row closed and moved from its menu, duplicated, the event copied to
    a prop's list and removed; rows keep their place when one is moved, pasted or removed);
    `an_event_added_in_the_inspector_is_a_step_of_the_map` (a guard gets *When it is
    defeated* and *Give experience* from the searched palette, the step named *guard: an event
    added (When it is defeated)*; undone, he is as he was);
    `sheet::ui_tests::the_sheet_names_what_it_did_in_its_own_words` (an event, an action and a
    condition added, an action moved, the condition deleted, a line typed: each named, never
    *Triggers*; 2026-11-28). In
    the window: the campfire's four events read as sentences, one opened with its *If* and
    three *Do* rows, an action opened in place, the palette searched for "stat"; the guard's
    events in the Inspector and the list of events to add.
  - The timeline: `cutscene::tests` (0.35's: cues close together stack in lanes; the preview
    walks actors and pans the camera); `timeline::ui_tests` (a cue picked by its box, its
    *Waits* changed, a track added for the guard, a cue for him from the track's menu at
    the playhead, deleted, *Play from here* asked for at 2.5 s). In the window on the
    example's intro (5 tracks, 17 cues): at 7.6 s the hero at 3.5, 30 and the guard at 7, 30
    walking, the camera at 0, 30, shown on the village above the timeline; a *Face* cue
    added and undone by its name; played from 7.6 s, the Play tab shows the two meeting and
    the hero's line.
  - *Try it*: `an_event_of_a_placed_thing_is_tried_from_beside_it` (the Inspector's button
    asks for the game on a free tile beside the guard with his event). In the window: the
    guard's event tried from the map; the Play tab opens with the hero west of him and his
    line "Halt! Oh, it's you, Alex…" in the game's dialog box.
  - Conversations: `a_choices_answers_lead_to_their_branches` (branches found per answer,
    a second question in the same variable keeping its own, where a new branch goes, an
    answer taken away with its branch and the later ones moved up, speakers taking turns);
    `a_conversation_is_written_line_by_line_with_a_question_and_its_answers` (three lines
    typed, the third the first speaker's again, a question with two answers, *+ then…*
    making the branch behind it with a variable made up, a line written into the branch).
    In the window: a conversation of two lines, a question with two answers and what each
    leads to, read as written; put on the square's signpost and tried from the map, it
    plays in the game: the line, the question, and after the first answer "Take this
    potion." with the speaker's portrait.
  - Flags and variables: `names::tests` (names in a script by what each call does with
    them; a flag renamed where it is a flag, a text of the same letters left alone);
    `flags_and_variables_are_surveyed_and_renamed_everywhere` (the example: 55 names
    surveyed in 0.09 s, every flag the pickers offer among them; `shrine_lit` renamed in
    its 9 places, the event of the same name a script raises kept, a fresh look at the
    files agreeing; a note following a second rename; all undone, the script as it was);
    `namespage::ui_tests` (searched, opened, a place followed to the house's chest, a note
    typed, renamed from its row). In the window: the page with 24 flags, 27 variables, 4
    text variables, 13 marked; a rename and its undo by the script's words.
  - Scripts: `scripts::tests` (the 0.35 editor's tests of the cursor's context and of the
    suggestions, how a script is painted, brackets closed and lines indented, a suggestion
    taken); `scriptedit::ui_tests` (a script's functions as its outline, an item that isn't
    there said with its line, the text put right and saved, the project knowing its new
    functions, a compile error at its line; a file changed outside taken, or asked about
    and kept). In the window: the example's `main.rhai` (50 functions), `give_item("po`
    typed after a line: six items offered by id and name, the signature with *item* marked,
    then *count*; Enter takes the first; Ctrl+S writes the file.
  - Visual scripts: `visualedit::tests` (the palette in the manual's sections, links that
    replace what an input had and refuse wrong types, nodes added, linked, copied and found
    for a dragged link); `nodesview::ui_tests` (a node added from the searched palette at
    the pointer, linked by a drag from pin to pin, its item typed in, the Rhai saying so;
    moved by its title as one step; Delete taking it and its link but never Start; undone).
    In the window on the example's *Brother Ansel's blessing* (16 nodes, 15 links): read on
    the canvas with its Rhai beside it; a node moved (one step), `give_item` added from the
    palette and linked from Start by a drag, a link let go in empty space offering only what
    takes it, Delete and undo; three nodes grouped into a function of their own (the Rhai
    calls it), saved: `scripts/visual_scripts.rhai` holds both and the game starts with them.
  - The events graph's logic: `the_edges_follow_the_data_and_focus_keeps_what_one_owner_leads_to`
    (a made-up village: each of the five kinds of edges where the data says, from the right
    row; *focus* on the elder keeps the zone and map it reaches and drops the well nothing
    reaches; the cards' words) and `the_village_of_the_example_has_a_graph` (62 who, 330
    lines of dump, every edge between nodes with cards; `RUSTPG2D_GRAPH_DUMP=1` prints it).
  - The events graph's tab: `the_cards_are_drawn_and_a_click_goes_where_the_thing_is_edited`
    (a guard whose event runs a function that raises an event the map listens for, which
    leads to a map: six cards by their labels, three lines; pointer clicks on the guard, the
    function, the map and the event give the guard on the map, the script at 0, the map; lines
    end at cards, an action's line is known, no card lies on another). In the window on the
    example's village: *Events graph* clicked in the map's bar: 222 cards, 108 lines; zoomed
    out (`graph view -20 -20 0.35`, and further down) the columns are orderly, no card on
    another, the portals' lines run straight to their maps; at 100 % the texts read clearly
    (at 89 % thin strokes of `_` and `i` were lost: the first look is at 100 % since). A
    click on the map's first event showed the village; `graph click owner entity 118` showed
    the village with the elder selected; `graph click fn mira_talk` opened `main.rhai` at
    `mira_talk`; *Only what is selected* on the elder: 11 cards (its event, its definition's
    two, `friend_chat` and the functions it calls); *Find* "gift" dimmed all but the gift
    event, whose lines to `give_gift` and `friend_takes_gifts` stay lit; F1 opened *The Events
    graph*. How it looks: a long column of the village's 22 map events and 60 owners, readable
    card by card; functions called by functions loop out to the right of their column, a
    bundle on busy ones (`friend_chat`).

  - The animation's stage: `the_strip_shows_every_part_and_the_playhead_moves_with_the_time`
    (sparks, a flash and a sound: the status counts them and the length; `anim time 0.2`,
    *Play* / *Pause*, a click at the strip's end = its last moment, *From the start*). In the
    window on a scratch copy: `slash` at 0.05 / 0.15 / 0.3 s (the arc, the dummy shining white
    under the flash, the sparks after), `fire` and `ice` at 0.1 / 0.3 / 0.6 s; a cel's size
    changed with `field`: the arc smaller at once. The game on the same copy (`--map house
    --dev`, `console effect("slash", 7.5, 7.5)`, shots at the same moments): the same frames
    at the same moments; the game draws them at its camera's zoom (the stage at 2x), and
    additive parts over the house's floor look oranger than over the stage's green.
  - The quest designer and find in scripts: `quests::tests::the_strange_lights_are_told_with_giver_key_shrine_and_reward`,
    `pest_control_counts_the_giant_rats_through_the_script_that_counts_them`,
    `every_quest_of_the_example_is_told_and_a_broken_one_is_worried_about`,
    `steps_are_added_moved_and_removed_with_their_markers_each_one_step`;
    `questshop::ui_tests::the_quest_designer_tells_the_quest_leads_to_the_giver_and_adds_a_step`;
    `scriptfind::tests::text_is_found_in_a_script_and_in_all_of_them`;
    `scriptedit::ui_tests::ctrl_f_finds_in_the_script_and_in_all_scripts`. In the window:
    *The Strange Lights* and *Pest Control* told, a click on Tilda's line opened the shop with
    her selected, a broken giver shown as two errors; `add_var` found in main.rhai and in all
    scripts, a click opened visual_scripts.rhai at line 27. Not run in the window: Ctrl+F by
    real keys (the script's `press` sends no modifiers).
  - The open points (2026-11-29): `sheet::ui_tests`
    `rows_are_chosen_together_copied_switched_off_and_dragged_into_another_event` (real Ctrl and
    Shift clicks, *Copy 2 actions*, *Paste*, off and on, a real drag of three rows into another
    event as one step), `rows_move_between_lists_of_one_root_and_never_into_themselves`,
    `a_questions_answers_stand_side_by_side_and_the_line_is_shown_in_the_games_box`,
    `the_kind_of_an_event_offers_what_reaches_it_and_keeps_what_is_set`, the rows-keep-their-place
    test with several rows and *Switch off*;
    `nodesview::ui_tests::a_box_drawn_with_shift_selects_and_fit_all_shows_every_node`;
    `scriptedit::ui_tests::a_function_is_run_in_the_game_with_its_arguments_asked_for`;
    `names::tests` (placeholders in texts, a placeholder counting as reading in the survey);
    `scripts::tests::a_script_error_of_the_game_leads_to_its_file_and_line` (real Rhai errors);
    `visualedit::tests` (a box takes the nodes it touches);
    `runner::tests::a_switched_off_action_is_skipped_and_read_back_from_its_file`;
    `dialogpreview::tests::the_line_is_drawn_by_the_games_own_dialog_box` (a GPU test; its picture
    looked at: the Elder's portrait, the name box, *Will you help? > Yes / No* in the skin;
    `RUSTPG2D_DIALOG_SHOT=FILE` writes it). In the game: a common event with `Off(SetFlag …)`
    then `SetFlag …` ran the second only. In the window (integration run): a row struck through
    as *(off)*, *Copy 2 actions* from Ctrl and Shift clicks, the dialog box under a chosen line
    and while one is typed, the *pest_control* quest's answers side by side, *Fit all* and
    `nodes box`, *Run in the game…* without parameters (`count_coins`) and with them
    (`restock_from_activity`), the call in the Console. Not seen in the window: rows dragged into
    another event (UI test only), *Switch off* then *Try it* on the same event, a real Shift+drag
    on the node canvas (the script's `drag` holds no keys), the *When* list inside an event, the
    dialog preview inside a torn-off window scrolled to (`[dialog] shown`, but the window opens at
    its top).
  - Second round (2026-11-29): `mapedit::map_tests::a_definitions_events_are_tried_for_a_placed_one_of_it`,
    `scriptedit::ui_tests::a_line_gone_to_has_the_caret_and_is_marked`, the run test asserting
    the window's middle, `shell::ui_tests::a_script_the_editor_writes_is_taken_by_its_tab_or_asked_about`.
    In the window: the chicken's tab, `clickon Try it`: the Play tab showed its "Bok bok... bok?";
    `signs.rhai` broken, a placed sign's event run with `mapact try def 0`, the error clicked in
    *Script errors*: `line=4`, the caret on the line; `restock_from_activity()`'s window in the
    middle; `hooks.rhai` hidden and unchanged took two *+ New function* stubs, changed and hidden
    behind `main.rhai` showed its bar, `watch` printed `changed:scripts/hooks.rhai`, *Save all*
    didn't write over it, after `watch keep` it saved.

- [x] Part 8: Workshops — `feature/studio`

  **Goal.** Making a prop, a structure or a character is done on the thing itself, not in number
  fields.

  **Design.**
  - **The prop workshop:** the prop large, as the game draws it. On it: the hitbox dragged by its
    corners, the anchor, the spot it is used from, the light's place and reach. The states as a
    strip, each with its preview.
    - **Starts from:** a model file dropped in, a picture, measurements (a building: ridge,
      overhang and openings dragged on the preview), a copy, Meshy.
    - **What it is:** presets fill the fields and triggers of a *Container*, *Door with a lock*,
      *Light*, *Seat*, *Bed*, *Crop*, *Gathering spot*, *Sign*, *Trap*. Presets are templates in
      the library (content), so more can be added and shared.
  - **Structures:** select on a map, *Save as structure*; a structure opens as a document on the
    map canvas (as 0.35 does); its thumbnail renders itself; houses of the Build tool save the
    same way.
  - **The character workshop:** one document for look (model, pieces, colours), rules (stat block
    or class), day (schedule, route), talk, shop, loot; presets *Villager*, *Merchant*, *Guard*,
    *Companion*, *Monster* (from the library's SRD monsters).
  - **Items, spells, quests:** templates in *New…* (*Weapon*, *Potion*, *Key*, *Scroll of…*).
  - **Import helpers:** a model's check (size, rig, clips, what is missing and its fix), a
    sound's loop heard, a picture's frames cut.
  - **Pictures:** the pixel editor as a document (icons, seamless material textures).
  - **Generate art:** a panel with the jobs, opened from each workshop's *Generate…*.

  **Engine.** None planned; the presets are library content (*Content route*). Added for the
  editor: `audio::load_one(path)` (one sound file decoded with its length, to be listened to
  without loading every sound of the project). 2026-11-29: `SoundDef.loop_from` / `loop_to`
  (seconds, serde default, not written at 0; `SoundDef::loop_region`), `gfx::audio::set_loop_region`,
  `Assets::draw_on_furniture` (someone using furniture, shared by the runtime and the prop
  workshop), `building::ridge_along_x` made public.

  **Progress.**
  - **The prop workshop** (`studio/src/propshop.rs`; at the top of a prop's tab, above its
    form): the prop large on a few tiles, drawn by the game's renderer as a placed one is
    (its picture or model, its shadow, a building's walls and roof). On the picture: the
    hitbox as its outline on the ground (red when that state is in the way, green when not)
    with its corners to drag, the spot it is used from as a ring with the way its user
    looks, and the light's reach as a circle with a point to drag. Its states are a strip of
    pictures above; the one picked is the one shown, *+ State* adds one that starts as a
    copy of the first. *Turn* shows a prop that turns a quarter further, *In the dark* shows
    it at night, lit by its own light, from far enough away to see the whole reach. Drags
    go in steps of four pixels (a quarter of a tile for the light), Shift pixel by pixel.
    The light's middle (a dot in a ring) is dragged to where it sits on the ground, and the
    foot of a prop drawn as a picture (a cross) to where the picture stands on its hitbox,
    a pixel of the picture at a time; *Light / Picture back to its usual place* undo that.
    **A building by numbers** (2026-11-28): the form's *Building* section already had every
    measure of `BuildingShape` (height, roof, ridge, pitch, overhang, pictures, openings with
    side, place, size, sill and picture, chimneys, joins), and a change already built the
    model again for the stage (`sync_buildings` in `history_frame`); what was missing: the
    *Walls* box showed unticked for every building (schemars writes no default for a field
    read as `true` but not written while it is, so the form took it as off and it could never
    be turned off; the ten such fields now get theirs from `schema::LEFT_OUT_DEFAULTS`: the
    walls, a prop's shadow, a sheet's scale, a sprite's cells, a font's scale, a race's size, the title's
    panel, eight facings, the pose atlas), and a door or window added with its picture: *+
    Add* under *Openings* makes one with none, at the wall's end. The workshop now says above
    the picture what the building is (*Gable roof, 160 x 160 pixels, 1 door, 3 windows, no
    chimney*) with **Add a door** and **Add a window** (`Workspace::building_opening`: like
    the last of its kind, else 0.35's sizes, on the south wall in the middle of its widest
    free stretch; one step). 0.35's plan to click openings into, *Copy the look of…* and the
    footprint as two numbers beside the walls were not built then (they came on 2026-11-29, see
    below).
  - **The character workshop, the look** (`studio/src/charshop.rs` over
    `editor-core/src/looks.rs`; at the top of a character's tab): the figure large as the
    game draws it, with what it wears and holds, turning or seen from one side, walking,
    standing, striking, hurt. Beside it the look as things to pick: the model from cards of
    the project's figures (searched; another model's colours and pieces replace the old
    one's), each slot the model can wear a piece in with the pieces that fit (*the model's
    own*, *None*, a piece), and each colour feature of the model and its pieces as swatches
    of the colours it offers, *As drawn*, any other colour, and *Random colours*. Under
    them what it wears and holds: a box per slot with the item's picture (weapon, left hand,
    head, body, clothing, backpack; *More slots* for a tool, ammunition and what is worn
    besides); a click offers the items that go there as cards, searched, and *Nothing*; the
    figure wears and holds it at once. **Start from…** (2026-11-28, STUDIO_PLAN.md task 10):
    the project's other characters as cards with their figures, searched; the one clicked
    lends its look (model, pieces, colours: the `Appearance`) as one step, nothing else
    (0.35's chooser also copied the equipment and offered the library's characters).
  - **A new thing can start as an asset of the library** (*New…*, the third way beside
    *blank* and *a copy*; `Workspace::make_from_library`, command `defs.make KIND library:ID
    NAME`): the library's assets of that kind are listed, searched; the one picked comes
    into the project with what it needs (pictures, sounds, models, the script functions its
    events call) under the name typed, with its own id, as one step. Without a name it is
    added as it is. So the library's chest, door, lamp, bed, crop or merchant is the
    template a new one is made from, and a template of one's own is an asset sent to the
    library. The one picked is shown beside the list as the library has it: a prop's
    picture, an item's icon, a character's figure.
  - **A sound is heard and a sheet is cut where they are defined** (`studio/src/artshop.rs`):
    a sound's tab starts with *Play*, *Loop* (to listen for the seam) and *Stop*, its length
    and file, a bar while it plays, and what is wrong with a file that can't be played. A
    sprite sheet's tab starts with its picture under the grid its frames are cut by, their
    numbers on them: *across* and *down* cut it again (the frame's size follows; pixels
    that belong to no frame are said), a click picks a frame, its animations are listed and
    the one picked plays beside the picture; *+ Animation from this frame* adds one to the
    end of its row.
  - **A new thing starts from a file** (`editor-core/src/fromfile.rs`; *New…*, the fourth
    way; command `defs.make KIND file:PATH NAME`): a file dropped on the editor's window
    opens *New…* with it, named after the file. A 3D model (`.glb`) becomes a prop that
    shows it: stood on the ground in the middle of its footprint, one tile wide and as deep
    as the model, its pictures for lists drawn from it. A picture (`.png`) becomes a prop
    standing on its lower edge with the sprite sheet that holds it (a large picture is
    shown smaller, through the sheet's scale; its hitbox starts as wide as the foot of what
    is painted: a tree's trunk, not its crown), or a sprite sheet alone. A sound (`.ogg`,
    `.wav`) becomes a sound. The file is copied into the project; the new thing's tab
    opens, a prop's with its workshop. *Browse…* picks the file in the system's file dialog
    (`studio/src/pick.rs`) instead; a new thing without a name yet is named after it.
  - **Generate art** (`studio/src/artpage.rs` over `editor-core/src/art/`; the page *Generate
    art* of the Game group, tab `art`): what Meshy is asked for with the creator's own
    account: an item's icon, a portrait, a painted picture, a 3D character, a creature, an
    item's or a prop's 3D model, more clips for a model. What a kind is made for is picked
    (the item, the prop, the model, the character a portrait is of), not typed; the kind's
    options (attack, a woman, extra animations) follow it. The button says what the job
    costs and asks a second time (*Ask a second time before spending*); what stands in the
    way is said before it is tried (no key, the session's budget, what the request lacks).
    The account (key, balance, the model that draws, the budget) folds away once a key is
    there. Jobs are listed with their steps' progress, the result's picture, *Again* for a
    step with its cost, and *Add to project*, which writes the files, makes the definitions
    and opens what it became. *Generate art…* in a prop's, item's, character's or rigged
    model's tab opens the page with that thing filled in.
  - **The pixel editor** (`studio/src/pixeledit.rs` over `editor-core/src/pixels.rs`; *Paint*
    under a sprite sheet's picture): the frame picked in the picture, large, on a chequered
    ground, painted pixel by pixel: pencil, eraser, fill, line, rectangle, colour picker (keys
    B E G L R I), the first colour on the left button and the second on the right, swapped
    with X; the picture's own colours as swatches, then a few to start from. What is drawn
    stays inside the frame. The frame as a whole is copied, pasted into another, mirrored,
    emptied and moved a pixel at a time. The picture has its own undo (the buttons, or
    Ctrl+Z with the pointer over it), as a script's text has; *Save picture*, or saving
    everything, writes the file, and the sheet shows the new picture everywhere at once.
    A ground material's tab has the same editor for its texture, **across its seams**: the
    texture is shown with part of itself again on every side (a little darker), a stroke
    that leaves on one side comes in on the other, a fill goes on through the edges, and
    *Left / Up / Down / Right* move the seam into the middle; an animated material's frames
    are picked there. Saved, the ground of every open map shows it at once
    (`Assets::load_material`). The picture is shown as large as fits, or closer with *+*
    (it scrolls then). **+ Frame** and **Duplicate** (2026-11-28, STUDIO_PLAN.md task 8;
    `PixelDoc::add_frame`): an empty frame, or a copy of the one painted in, after the last
    (a sheet of one row grows by a frame to the right, one of several rows by a row), painted
    in next; a step of the picture's undo; refused for a ground's texture (its material counts
    its frames) and for a picture that would be wider or taller than 2048 pixels. The editor
    follows the sheet's frame picker only when the picked frame changes, so a new frame stays
    the one painted in until the picture is saved and the picker knows it. **A selection**
    (2026-11-28; `PixelDoc::select`, the tool *Select*, key S): a rectangle of the frame
    dragged (cut to the frame, also a seamless texture's), drawn as a dashed frame; copy, cut,
    paste, *Mirror*, *Clear* (Delete), the fill, the colour replaced in the frame and the
    nudge (Shift and an arrow key, as 0.35) keep to it. What is pasted, or the selection's
    pixels moved (nudged or dragged from inside it), floats on the frame until it is set down:
    a click, Escape, another tool, another frame, saving. Set down, it replaces the pixels
    under it, see-through ones too (0.35's paste did the same with a frame). The paste and
    its moves are one step of the picture's undo. A whole frame copied and pasted without a
    selection replaces the frame as before. (0.35's "selection" was the frame a click
    picked, which the sheet's frame picker is here; a rectangle of pixels is new.)
  - **The model workshop** (`studio/src/modelshop.rs` over `editor-core/src/modelcheck.rs`;
    at the top of a 3D model's tab): the model as the game draws it, turning or from one
    side, playing whichever of its animations is clicked (a piece is shown on a figure it
    fits). Beside it what the check found (`Models::check`: its size against what one draw
    takes, its palette, colour features that match no colour, a missing clip for one of the
    four animations every figure plays, a piece's bones a body lacks), the problems first,
    the rest folded under *What it is*. The fixes are at hand: each animation's clip is
    picked from the clips its files hold (with their lengths) instead of typed, and how
    fast it is drawn; *Guess from the clips' names* maps every animation without a clip
    ("Walking" for walk, "Hit_Reaction" for hurt); *+ Animation* adds one of the kinds the
    game knows (work, rest, weapon stances, sneaking) with its likeliest clip; a model
    without a skeleton is offered the rig templates (four legs, a bird, a flyer…: its
    animations come with the skeleton) and *Turn it* until it faces the front. A `.glb`
    also becomes a 3D model for characters (*New… › 3D model › from a file*, or dropped):
    copied in, made smaller, its animations guessed, its tab open on what is missing.
    **More clips** (2026-11-28, STUDIO_PLAN.md task 5) under the animations of a model with a
    skeleton of its own: *Add a file of clips…* (a `.glb` copied into `models/`, played by
    the model: `Workspace::use_model_file` with clips) and *Take clips from another model…*
    (a model with a skeleton of its own and animations, its animations ticked (all at first),
    *Replace the ones it has* off at first, *Take them*: `Workspace::share_clips`, which
    takes only clips whose bones the model has and says what it took, kept and couldn't).
    Both are 0.35's and write the definitions at once with the file (said in their hover
    texts). The list of models offers every one with a skeleton of its own, the rig templates
    first; whether their bones fit is found out on *Take them*.
    **Joints moved by hand** (2026-11-28): under the skeleton's row of a model on a rig
    template, *Joints of the skeleton (N moved)* lists the template's joints by name, each
    with three numbers (across, up, to the front, in parts of the model's height, as 0.35's
    `JointNudge`), the moved ones marked, *Reset* for one and *Reset all joints*
    (`Workspace::model_joint`, `model_joints_reset`, `rig_joints`). A change is one step (a
    drag of a number too); the model is fitted again from what is kept (`Models::set_def`),
    so the preview shows it as it moves, without reading files. The numbers are set, not
    added to (0.35's `modeljoint` added). 0.35's views of the skeleton with joints dragged on
    them and its *Mirror left and right* came on 2026-11-29 (see below).
  - **A structure is worked on as a map** (`editor-core/src/structdoc.rs`; a structure's
    tab): its tab is the structure itself as a small map of its size, with every tool of a
    map: paint its ground, place and move things, build walls and roofs on it, set blocked
    tiles; the Outliner lists what it holds and the Inspector changes what is selected.
    With nothing selected the Inspector has its name, its category and its width and depth
    in tiles (smaller cuts off what stood on the tiles that go). Every finished change is a
    step of the editor's history under the name of what was done (*Place Chest*, *Paint
    Dirt*); its picture, and the structure the Place tool puts down, follow at once. A new
    structure (*New… › Structure*) starts as a few empty tiles to build on. Around its own
    tiles (outlined) its map has a tile of room for what hangs over its edge: the example's
    garden has a fence a pixel off its western side, which stands there and can be moved;
    what is put there is part of the structure, ground painted and tiles blocked there are
    not (they go again, and the editor says why). The Zones tool isn't offered: a structure
    holds no zones.
  - **Structures have pictures** (`thumbs.rs`): a structure is placed on a map of its own
    and drawn as a map is (its ground, what lies and stands on it), once and again when it
    changed, two a frame: its card in *Structures*, in the Place tool's palette and at the
    top of its tab. (Saving a selection of a map as a structure and placing one are part 6.)
  - **The item workshop** (`studio/src/itemshop.rs`, at the top of an item's tab; the script's
    `itemshop`): an item's own 3D model taken from a `.glb` (*From a file…*: copied into the
    project, the hold point found from its shape), the game's hero shown with it where its
    kind puts it (the hand, the arm, the back), standing, walking or striking, from four
    sides; *Find where it is held*, *Other end*, *Turn the handle*, *Turn the front*, how
    it is held (grip, upright, hanging, strapped, on the back), its length in pixels, how
    far along it the hand is; *Render its icon* draws the model as the inventory icon. What
    these do is 0.35's (`models.rs`: `use_item_model`, `item_hold`, `render_item_icon`),
    written at once with the model's file, not steps of the history.
  **2026-11-29: the workshops' open items.**
  - **Someone at the use spot** (`propshop.rs`): the mannequin sits, lies or stands at a
    furniture's spot as the game draws someone using it (the drawing moved from the runtime into
    `Assets::draw_on_furniture`, which the runtime calls now); *Someone using it* hides it.
  - **Buildings by hand:** the ridge dragged up or down for the pitch (a click turns it), the
    eaves' corner for the overhang, each door or window along its wall; *Click a wall for a door /
    window* puts one where the wall is clicked (`Workspace::building_opening_at`); *Copy the look
    of…* lists the other buildings with their pictures (`building_look`); the footprint as width
    and depth.
  - **Start from** in the prop workshop: *Measurements…* makes a building or a box of the width,
    depth and height typed (`Workspace::prop_from_measures`); *Drawn by Meshy…* opens Generate art
    for it (`Ask::Art`).
  - **JPEG and WebP** are taken and copied in as PNG (`fromfile::import_picture`; the `image`
    crate's `jpeg` and `webp` features in editor-core); *Browse…* offers them.
  - **A house saved as a structure from the Build tool** (its *House* panel:
    `Workspace::houses_here`, `save_house_as_structure`, joined wings included).
  - **The model workshop** (`modelshop.rs`, `modelcheck.rs`): the skeleton seen as points from
    the front, the side or the top, a rig template's joints dragged there (one step a drag);
    *Mirror* gives the right joints the left ones' moves (`model_joints_mirror`); *Where the blow
    lands*: a strip per attack or block animation, dragged, the preview at that moment
    (`model_hit`); *Colours on the model*: a colour clicked marks the height it sits at and can be
    made part of a feature (`model_feature_color`).
  - **The whole character as one document** (`editor-core/src/chardoc.rs`,
    `Workspace::character_doc`): rules, day, talk, shop and loot, and every placed one on every
    map (a click opens its map at it). ***Start from…* the asset library** with pictures
    (`Workspace::look_from_library` over `library_merge`, which keeps id renames; the models,
    pieces and items it needs come along; `charshop::LibPictures` keeps 32 pictures, one more
    looked at a frame, never dropping one still on screen).
  - **A preset of several assets, as content:** the starter library's structure *Market trader
    with stall* (category *Presets*: `merchant_f` with her shop behind `stall_produce`, a crate and
    a barrel); `starter_history.ron` written again.
  - **A sound's volume and loop points:** the engine's `SoundDef.loop_from` / `loop_to` (seconds,
    serde default, left out at 0; `SoundDef::loop_region`, `gfx::audio::set_loop_region`), applied
    to every sound and the gapless music loops; the sound's tab shows the waveform with both ends
    to drag, a volume slider and *Whole sound*.
  - **The pixel editor:** the wheel over the picture zooms a step keeping the pixel under the
    pointer (Shift+wheel scrolls); a ground material shows *On the ground*, a tiled patch in the
    game's view beside the canvas.
  - **Generate art:** *Model it from* a figure sheet with its three views shown
    (`art_figure_sheets`, `art_figure_views`); a finished 3D job's model as a turnable point cloud
    (*Turn left* / *Turn right*, dragged) before *Add to project*. (*From Meshy* in *New…* came with
    part 4.)
  **2026-11-29, second round.**
  - **How tall a prop's 3D model is shown:** a yellow handle at the model's top over the middle of
    the hitbox, with a line to the ground, dragged up or down (2 px steps, Shift 0.5), one step a
    drag (*Chest (3D): its size*); the line under the picture says *model N px tall*. It is the
    model's own `ModelDef.height` (`Workspace::model_height`: no engine field, the loaded model
    takes it without reading files); after an undo or a redo the loaded models follow their
    definitions (`sync_models`; an undone change of a model, its joints or clips included, stayed
    on screen before).
  - **Pictures in *New…*'s list of the library's assets:** each row with the Library tab's picture
    (`LibPictures` through `Pics.lib` / `Pictures::library`), asked for only while it is on screen.
  - **The whole character's cards keep to the tab** (`charshop::cards_in_rows`: rows counted from
    the tab's width, one under the other when narrow), with the narrow form of part 4.
  - **Someone lying in a bed lies along it in every facing** (engine: `render::lie_direction` turns
    the bed's facing, a direction on the ground, into the isometric screen's; the sleeper 10 px
    above the floor); the example's and the starter library's `bed` and `inn_bed` use spot moved
    from (0, -17) to (0, -6) so the head rests on the pillow (`starter_history` written again).
  - **A picture made a prop or a sheet** (`defs.make … file:`) no longer reads a placeholder
    `sprites/<file>.png` (the sheet is made with its picture in one go), and command words take
    double quotes (`commands::words`: `defs.make prop file:"/a b/Oak tree.jpg" Old oak`; the
    script runner joins words with single spaces, so several spaces inside quotes become one).
  - **`map.resize` on a structure's map resizes the structure** (1 to 64 tiles, one step).
  Nothing of the design is left.

  **2026-11-28:** a chimney is added in the prop workshop like a door or a window: *Add a
  chimney* (`Workspace::building_chimney`, script `prop add chimney`) puts one like the last
  chimney (its picture, size, rise and distance from the ridge), else 14 x 14 rising 14 as the
  0.35 editor's, along the ridge where it has the most room; one step (tests
  `build::tests::a_chimney_is_added_like_the_last_where_the_ridge_has_room`,
  `propshop::ui_tests::a_buildings_window_and_chimney_are_added_and_its_ridge_turned_by_number`).
  **2026-11-28:** *Add a chimney* on a building without one gives it the walls' picture (it
  was drawn plain grey); test `a_chimney_is_added_like_the_last_where_the_ridge_has_room`.

  **Decided while building.**
  - **The workshop is the top of the prop's tab, not a tab of its own**: the picture and the
    form show the same prop, so a number typed below moves the outline above and the other
    way round, and there is one place a prop is made in.
  - **The stage is a map of its own with the prop placed on it**, drawn by the map view's
    scene code: what the workshop shows is what a map shows, also for kinds of props that
    get their own way of being drawn later.
  - **The camera holds still while something is dragged** and fits again when it is let go:
    a view that zooms out as the hitbox or the light grows moves the picture under the
    pointer (the first version did: a light dragged from 3 tiles ran away to 16).
  - **The figure is as large as it stands tall, on its feet**: a pose's frame is roomy and
    grows with what is held, so the preview scales by the height of the figure standing
    still and puts its feet on one spot; a spear or a swung arm reaches as far as the box. A
    wolf is longer than tall, and its head reaches further from its feet than its tail: the
    preview also fits twice the further reach of the figure standing still, front and side.
  - **The definition is what is true of a structure, its map is a way to change it**: a
    finished change on the map is taken into the definition as a step of the definitions'
    history, and an undo, a form or an agent changing the definition builds the map again.
    The map's own undo history is not part of the editor's. (The first plan, the map as the
    history and the definition following silently, can't work: the definitions' history
    keeps whole definitions, so an older step undone would have put back a structure from
    before changes it never saw.)
  - **A structure's map has no file and is no map of the project**: it is not saved as one,
    not listed, not part of the world view, not played from (*Play from here* and *Try it*
    are not offered there); it is open for as long as its tab is.
  - **What was done on the map is a step of its own**, whatever has the keyboard: the
    definitions' history joins changes made while one field has it (typing), which made a
    chest placed and a path painted right after one step. Only typing into a field of
    something placed there joins the step before.
  - **A structure's map is a tile larger on every side than the structure**: what a
    structure holds may lie outside its tiles (placing one puts it there too), and a map of
    exactly its size could neither show nor hold that. So a structure's own tiles start at
    1, 1 on its map (`structdoc::MARGIN`, `own_tiles`), and everything standing on the map
    is the structure's, at places counted from its own corner. What lies further out than
    that tile is kept as it is, unseen.
  - **A seamless texture answers for its copies**: a pixel asked for beside the frame is the
    one it comes back in at (`PixelDoc::wrapped`), so strokes, fills, the preview of a line
    and the pointer's mark work on the copies shown around it without knowing of them. A
    small texture is shown with half of itself around, one over 64 pixels with a quarter:
    it needs the room for itself.
  - **Generate art is a page, not a window over the others**: jobs take minutes, and the
    page with its list stays where it is while a prop or a map is worked on; a workshop's
    *Generate art…* leads there and *Add to project* leads back to the thing.
  - **What a job made is written at once** (its files and the definitions, as in 0.35): it
    cost credits, and a crash before the next save shouldn't lose it. It is a step of the
    history all the same.
  - **A picture's undo is its own**, like a script's text: the definitions' history keeps
    definitions, not files, and a picture isn't in the project until it is saved. Ctrl+Z is
    the picture's while the pointer is over it (`pixeledit::has_pointer`), the project's
    elsewhere; *unsaved changes* counts painted pictures, and saving everything writes them.
  - **One frame at a time, and nothing leaves it**: a sheet is frames side by side, and a
    stroke that ran into the next frame would paint a second icon by accident. The frame is
    the one picked in the sheet's picture above, so there is one place a frame is picked.
  - **A model's check is the engine's, its fixes are the editor's**: what a model needs is
    asked of the loaded model (`Models::check`, the agents' `model_check`), so the workshop
    and an agent read the same lines; the workshop adds the ways out. A model changed there
    is taken by the loaded one as it is (`Models::set_def`); only another skeleton reads the
    project's art again.
  - **A dropped file opens *New…*, it doesn't make something at once**: what a file should
    become is a guess (a picture is a prop most of the time, a sheet sometimes), and the
    thing needs a name; the guess and the file's name are filled in, so Enter is enough.
  - **A prop from a 3D model is a change like the others** (`Workspace::show_prop_model`):
    its model's file and the pictures drawn from it are in the project's folder at once, its
    definitions are saved when the project is, and undone they are gone (the files stay, for
    *Clean up unused files*). The first version saved the definitions at once, as the 0.35
    editor did for generated models: that also saved whatever else waited to be saved.
  - **The library asset picked in *New…* is looked at as a small project of its own**
    (`Workspace::library_look`: it and what it needs, read from the library's folder when it
    is picked; `Shell::lib_look` with pictures of its own): its picture is drawn as a
    project's is, a figure included, without loading the library's 300 models for a list.
    (The rows of the list got pictures after all on 2026-11-29: the Library tab's
    `LibPictures` draws only what is on screen and keeps a few, so a list of hundreds costs
    what it shows.)
  - **Named like the library files it, a new thing from the library is that asset**: *Hero*
    from the library's `hero` is `hero`, not a `hero_2` beside nothing.
  - **Presets are the library's assets, not a list of their own**: *New… › as one of the
    asset library* makes a prop that is a container, a door with a lock, a light or a seat
    by starting from one that is, with its events, sounds and script functions. What was
    planned as presets per kind (*Container*, *Door*, *Villager*, *Potion*…) is then content
    of the starter library, which anyone can add to, instead of code in the editor.
  - **The library's own asset doesn't stay beside the new one**: only what was asked for
    is in the project afterwards (the new one and what it needs); one the project had
    already is left as it is, and the new one is a copy of the project's.
  - **Two fields the engine gained for the workshop** (agreed 2026-11-27): `LightSpec.offset`
    (where a light sits on the ground, pixels east and south of what carries it; not set =
    the rule it had: north of a prop by two thirds of its picture's height) and
    `PropDef.picture_offset` (pixels right and down that a prop's picture is moved from
    standing with its lower edge's middle on the prop's place; its shadow and its clicked
    area move with it). Both are optional, not written when unset, and files of before
    load as they were. Neither turns with a prop turned a quarter, as its use spot doesn't.
    In the isometric view the old rule puts a lamp's light beside the lamp (north on the
    ground is up and to the right on the screen): with its own place the glow lies around
    the lamp's head.
  - **A corner drags the width on both sides**: the hitbox stays centred on where the prop
    stands, as the engine has it; the southern corners change the width only.
  - **Someone at the use spot is drawn by the code the game uses** (2026-11-29:
    `Assets::draw_on_furniture`), so the workshop shows exactly what the game does, also where the
    game's rule looks wrong (a bed facing up drew its user standing: the rule was mended in the
    engine on 2026-11-29).
  - **A prop's model size is its model's height, not a field of the prop** (2026-11-29): the
    engine draws a prop's model as tall as its `ModelDef.height` already; a scale on the prop would
    be a second size for the same thing. A model several props share changes for all of them (its
    hover says so).
  - **A multi-asset preset is a structure of the starter library** (*Market trader with stall*),
    not code: placed, it brings the trader, her shop, the stall and its goods.
  - **A picture other than PNG is copied in as PNG**: the engine reads one picture format.
  - **A loop region is the sound's, not the music player's:** set on the definition, every
    place that plays the sound (music, ambience, effects) honours it.

  **Verify.** Editor script and `egui_kittest`: a prop from a `.glb` to a placed, opened chest
  without typing a number; a house saved as a structure and placed on another map; a merchant
  from the preset trades in the Play panel. Screenshots of each workshop.
  - Done so far: `propshop::ui_tests` (the chair's north-east corner dragged east: wider in
    steps of four, as deep as before, one step named *Change the prop Chair*; its use spot
    dragged south, a step of its own; *+ State* adds a copy of the first and shows it; all
    undone, the chair as it was; the campfire's reach dragged in the dark grows by what the
    drag is on the ground, the camera not zooming out under it). In the window: the chest
    with its outline and shadow, the chair with its use spot, the campfire lit in the dark
    with its light and reach; the chest's corner dragged (28 to 64 pixels wide, 16 deep as
    before) and undone, the chair's spot dragged and the chair turned, the campfire's reach
    dragged from 3 to 5 tiles and undone; the cottage as a building with its roof, turned.
  - The three paths above, end to end:
    - *A prop from a `.glb` to a placed, opened chest*: in the window `Sea_chest.glb`
      dropped, Enter, a container with two potions given to it (by the script's `field`
      word: in the form it is *+ Add* at *Container* and the items picked), placed on the
      village, played from the test setup beside it: E opens the *Sea chest* with its potions.
    - *A house saved as a structure and placed on another map*:
      `a_house_of_the_build_tool_is_saved_as_a_structure_and_placed_on_another_map` (a 5 x 4
      house built on an empty map, selected, saved as *Farmhouse*, placed on another map:
      the same building stands there; opened as a map of its own it is as saved).
    - *A merchant from the library trades in the Play panel*: in the window a new, empty
      project; *Hero* and *Trader Joan* (the library's outfitter) made from the library, the
      hero named on *Hero & party*, the trader placed on the map, played: walking into her
      and E opens the *Outfitter* shop with its stock and prices (her items and their
      pictures came along).
  - The known limits of the steps above, seen to: `structdoc` tests (the garden's fence a
    pixel off its edge is on its map; a chest put on the tiles around a structure's own is
    part of it, ground painted there goes again without a step), the structure's tab without
    a Zones tool (`a_structure_is_worked_on_as_a_map…`); in the window the garden with all
    four sides of its fence, a barrel put beside it, undone. File dialogs: the gallery's
    *Browse…* answered by `pick::answer_next` in `the_new_gallery_starts_from_a_dropped_file`;
    in the window the home screen's *A folder…* answered with the scratch project opens it.
    A scripted run never opens a real dialog; the maintainer tried them by hand on
    2026-11-27 (the home screen's, *New…*'s): they open and answer. The library's owlbear and anvil shown in
    *New…* when picked; a wolf's side inside the character preview; a prop from a `.glb`
    not saved until the project is, undone and redone (`fromfile` test).
  - The pixel editor: `pixels` tests (a stroke that runs out of the frame sets only its
    pixels, the frame beside it untouched; rectangle, fill, eraser; undone step by step back
    to the file's picture; a frame copied, pasted, mirrored, moved, recoloured, saved and
    read again), `a_frame_is_painted_with_the_pointer_and_saved` (*Paint*, a colour of the
    palette, a pencil stroke dragged along a row: one step; the second frame picked and
    filled; undo, redo, *Save picture*: the file holds it). In the window: the apple of the
    example's item icons painted with the script's pointer (a stroke dragged, the ground
    filled), saved with everything, the file changed and the sheet's picture with it.
  - Frames added: `a_frame_is_added_or_duplicated_and_undone_in_one_step` (a copy of the
    second frame as the third, an empty fourth, one undo each; two rows grow by a row; 2048
    pixels refused; a ground's texture refused). In the window on a scratch copy: the
    fireball sheet (4 x 1), its last frame picked, `pixels dupframe`: "A copy of the frame
    added: frame 5 of 5", saved: the file is 160 x 32, the sheet's tab says `frames=5x1`,
    and the fifth frame's pixels are the fourth's.
  - A selection: `a_selection_is_cut_pasted_moved_and_set_down_in_one_step` (a rectangle
    over the edge cut to the frame; cut; pasted it floats with the frame under it unchanged,
    moved twice, set down: one step; undo brings back the cut block; pixels moved and another
    frame picked: set down in their own), `fill_mirror_clear_and_replace_keep_to_the_selection`
    (also a seamless texture: moved out over its edge, nothing comes back in),
    `a_rectangle_is_selected_cut_pasted_and_dragged_with_the_pointer` (the *Select* button, a
    rectangle dragged, Ctrl+X, *Paste*, dragged from inside it 7 right and 5 down, Escape,
    two undos back to the start; Delete; a click drops it). In the window on a scratch copy:
    the key of the example's item icons, its bow selected with the script's pointer (white
    dashed frame), *Cut* and *Paste* clicked, dragged down and right (the floating piece in an
    orange dashed frame), Escape: set down over the key's teeth; two `pixels undo`: `saved`.
  - A material's texture across its seams: `a_seamless_texture_is_painted_across_its_edges`
    (a stroke out over the right edge comes back in on the left of the same frame, the
    animation's other frame untouched; a line down and one across leave one area, which a
    fill reaches all of; moved half a frame, what leaves comes in), `a_materials_texture_is_
    painted_across_its_seam` (the second frame picked, a stroke dragged onto the copy beside
    it, *Save picture*: the file holds both ends). In the window: a red stroke over the right
    edge of the example's grass (128 x 128), continuous across the seam in the copies;
    saved with everything, the village's ground shows it at once, in every repeat.
  - Generate art, **without Meshy** (`RUSTPG2D_MESHY_FAKE`; no credits were spent and no
    real request was sent): `a_workshop_fills_the_form_and_a_finished_job_is_added_to_the_
    project` (opened for a prop: its kind and the prop, *Draw it: 33 credits*; for a
    character: a portrait of it; a finished icon job listed with its result, *Add to
    project*: the sheet and the item are there, as a step, and the item's tab is asked for;
    the test never clicks *Draw it*). In the window with the fake folder: an icon drawn,
    shown and added as an item; *Generate art…* clicked in the Tavern Sign's tab, the page
    with the prop and its cost, drawn (a picture and a model), added: the prop shows the
    model. **Not seen: a real job** (the key field, the balance, Meshy's own progress).
  - The light's place and the picture's foot: engine tests (`a_light_sits_where_its_spec_
    says_else_by_the_rule`, `defaults_match_the_file_format`: unset they are not written and
    old files read), `a_lights_place_and_a_pictures_foot_are_dragged_and_put_back` (the
    street lamp's picture moved by ten pixels of its own for a drag of ten at the zoom shown,
    its light's middle dragged in steps of four with its reach point following, each a
    step; both put back with their buttons: the lamp as it was). In the window: the lamp in
    the dark with its light dragged from beside it onto its head, its picture dragged off
    its hitbox and undone.
  - A building by numbers:
    `a_buildings_door_and_window_are_added_and_its_ridge_turned_one_step_each` (a cottage with one door: a window of 24 x 24 at 33 pixels, in the widest free
    stretch of the south wall; a door like the first, at 127; the ridge turned through the
    definition's value as the form does; three steps, undone one by one; a barrel is "no
    building"), `defaults_left_out_of_the_schemas_are_put_back` (walls, shadow, a sprite's
    cells, a sheet's scale, eight facings, the atlas, the title's panel: what serde reads is
    what the form shows), `a_buildings_window_is_added_and_its_ridge_turned_by_number` (the
    workshop over the form, as the tab has them: *Gable roof, 160 x 160 pixels, 1 door, 3
    windows, no chimney*, `building=Gable:160x160:1/3/0`; *Add a window*: one like the others
    where the front wall has room, four windows said; *Ridge* picked *North south* in the
    form; *Walls* ticked; two steps, undone: as it was). In the window on a scratch copy: the
    small red-roofed cottage, its form scrolled to *Building* (every measure there, *Openings
    4* with each one's side, *Walls* ticked after the fix, unticked before it); `field prop
    cottage_red_small /building/ridge "NorthSouth"`: the stage's roof turned at once; then by
    clicks: *Add a window* (a fourth window at the front's left end, "A window on the south
    wall, 18 pixels from its west end", `building=Gable:160x160:1/4/0`), *Ridge* opened and
    *North south* clicked (the roof turned on the stage), History with both steps, saved
    (`ridge: NorthSouth`, the window `at: 18.0` in `props.ron`), both undone: the cottage as
    it was.
  - The model workshop: `modelcheck` tests (the hero lacks nothing; walking without a clip
    is said and guessed back from the clips' names; a clip picked by hand, an animation of
    its own added and removed; a creature without its rig template lacks all four animations
    and has them again with it, turned a quarter), `modelshop::ui_tests` (the missing
    animation said, its clip picked from the list, *Guess from the clips' names*; the rig
    templates offered to a model without a skeleton;
    `a_missing_animation_is_taken_from_a_model_with_the_same_skeleton`: the heroine without
    *attack*, *Take clips from another model…*, *Human* picked from the list (the rig templates
    offered too), all but *Attack* unticked, *Take them*: "heroine plays hero's attack", the
    same clip as the hero's, in `models.ron` at once). In the window on a scratch copy: the
    heroine's attack taken away (`model check`: "! no clip for the animation attack"),
    `model share hero attack`: "heroine plays hero's attack", `ok`; `model clips` with a
    copy of `kit_clips.glb` from outside the project: copied to `models/more.glb`, under
    `clip_files`, "heroine plays the 14 clip(s) of models/more.glb"; the panel opened by
    clicks, its list of models seen. In the window, end to end: the wolf's
    file as `Moor_hound.glb` made a 3D model (four things to see to, no skeleton), the
    four-legged template picked (nothing missing, it walks in the preview), a new character
    given that model, placed on the village and seen standing there in the Play tab.
  - Joints moved by hand: `a_joint_of_a_rig_template_is_moved_by_hand_and_put_back` (the
    dog's head a tenth of its height up: one step named *Dog: the joint Head moved*, the
    fitted skeleton's head that much higher at once; set again, undone; no move takes it off
    the list; *Antenna* refused ("the rig template rig_quadruped has no joint …"), a model
    without a template too; all put back in one step),
    `a_joint_of_the_rig_template_is_moved_by_numbers_and_reset` (*Joints of the skeleton (18
    moved)* opened, *Head up* set to 0.1, `joints=18` in the status; *Reset Head*: 17 moved;
    *Reset all joints*: no `joints=` any more). In the window on a scratch copy: the dog
    walking seen from the left, its left front leg's three joints and its head moved by
    `model joint` (the leg drawn bent up and forward at once); the panel opened by a click,
    the *Up* of *FrontPaw_L* dragged 100 pixels to the right with the pointer (0.016 to
    0.215, one step *Dog: the joint FrontPaw_L moved* in History, in `models.ron` after
    saving); `model joint FrontPaw_L -` (17 moved), `edit.undo` (18), *Antenna* and a number
    that is none refused in words.
  - Sounds and sheets: `a_sheet_is_cut_into_frames_and_gets_an_animation` (a picture of
    96 x 64 as one frame cut 3 x 2: frames of 32 x 32, one step; the fourth frame clicked,
    an animation from it to its row's end; a cut that leaves a pixel over says so). In the
    window: the emotions sheet with its 3 x 14 grid, a frame picked, its 14 animations
    listed; the items sheet cut 4 x 4 and undone; the creak's tab: 0.30 s, played, looped
    and stopped by the script's words (sound was switched off for the run: not heard).
  - From a file: `fromfile::tests` (files told apart by their names; a picture four tiles
    wide: a prop on a sheet at scale 2 with the copied file, one step, undone to what was;
    a tree standing on its trunk's width; the same picture as a sheet alone; a `.glb`: a
    prop with its model file and a depth from the model; a sound; what can't be, refused);
    `the_new_gallery_starts_from_a_dropped_file` (a picture dropped is a prop to be, named
    after its file; as a sound it is refused with what it can become, as a sheet made; a
    file that isn't there said). In the window: `Smiths_anvil.glb` dropped, Enter: the
    prop's tab with the anvil on its stage (32 x 28 hitbox), its picture in the header,
    placed on the village; a painted tree's picture dropped: the prop with its shadow.
  - A structure as a map: `structdoc::tests` (every structure of the example goes through a
    map and back with the same things at the same places, also the garden's fence outside
    its tiles; opened and looked at, nothing changes and nothing is a step; a chest placed
    is in the definition as one step *of the definitions*, undone and redone with its map
    following, three placed in a row three steps, saved with the definitions and without a
    map file; a new name leaves the map, another size rebuilds it, deleted it closes);
    `a_structure_is_worked_on_as_a_map_with_its_facts_in_the_inspector` (its facts instead
    of a map's settings, its name typed as one step, a piece of scenery deleted from map
    and definition, undone). In the window: the garden as a map; a chest placed and a dirt
    path painted (two steps, each undone), saved (18 pieces of scenery still, no map file),
    placed on the village with its chest; a new *Hut* sized 6 x 5, painted and furnished.
  - Structures: in the window the example's 37 structures as cards with their pictures
    (cottages with their roofs, walls and fences, furnished rooms on their floors, the
    fishing dock on its water, the lookout tower).
  - New from the library: `a_new_one_starts_as_a_library_asset_under_its_own_name` (the
    library's owlbear as *Grumpy*: its own id, the model it is drawn with in the project,
    no owlbear beside it, one step, undone to exactly what was; without a name added as it
    is; a copy of the chest the project has; what isn't there refused);
    `the_new_gallery_offers_the_library_and_asks_for_one_of_it` (the third way with how
    many there are, what the project has marked, searched, picked, named, asked for). In
    the window: *New character* offering 378 of the library; `defs.make character
    library:owlbear Grumpy` opening Grumpy's tab with the owlbear's figure, and its undo.
  - The character's look: `looks::tests` (a figure's slots by name with the pieces that fit
    it, a piece bringing its colour features once each; another model dropping the old
    one's colours and pieces; random colours being offered ones); `charshop::ui_tests` (the
    guard: no headwear from the slot's list, his clothing in an offered colour and as drawn
    again, seen from the left striking; his weapon's slot offering the weapons, another one
    picked as a step *Change what Town Guard wears*, taken off, undone; another model from
    the searched cards; all undone); `slots_offer_the_items_that_fit_them`.
    In the window: the guard with his spear, five slots and two colour features; without
    headwear (his helmet stays: he wears one as equipment, which takes the slot) and in
    green, striking seen from the left; the cards of the project's figures.
  - *Start from…*: in `a_characters_pieces_colours_and_model_are_picked`, the elder's card
    found by searching (the guard himself isn't offered), clicked: the guard's look is the
    elder's, one step *Change the look of Town Guard*; `char from elder` the same; `char from
    guard` refused. In the window on a scratch copy: the villager's tab, *Start from…*,
    "guard" typed (Town Guard and its female version, with pictures), Town Guard clicked:
    `model=guard`, its own clothes still worn; `edit.undo` "Undid: Change the look of
    Villager": `model=villager` again.
  - The open items (2026-11-29): unit tests
    `an_opening_is_put_where_clicked_and_a_buildings_look_is_copied` (also measurements),
    `a_house_and_its_wing_are_saved_as_a_structure_from_the_build_tool`, JPEG and WebP cases in
    `fromfile`, `left_joints_are_mirrored_the_blow_placed_and_a_colour_made_a_feature`,
    `a_character_is_told_with_its_rules_talk_shop_loot_and_places`,
    `a_character_takes_the_look_of_a_library_character_with_what_it_needs`; UI tests
    `a_buildings_ridge_eaves_and_openings_are_dragged_and_a_door_put_where_clicked`,
    `a_seat_shows_someone_using_it_and_a_prop_starts_from_measurements`,
    `a_joint_is_dragged_on_the_skeleton_mirrored_and_a_colour_made_a_feature`,
    `where_the_blow_lands_is_dragged_and_put_back`,
    `a_character_starts_from_a_character_of_the_asset_library`,
    `the_whole_character_is_one_document_with_links_to_where_it_stands`,
    `a_sounds_loop_is_dragged_on_its_waveform_and_its_volume_set`,
    `the_wheel_zooms_at_the_pointer_and_a_ground_texture_shows_on_ground`,
    `a_figure_sheet_is_picked_to_model_from_and_a_3d_result_turned`. In the window on scratch
    copies: the chair with the mannequin sitting; the cottage's ridge dragged (pitch 0.8 to 1.3),
    its eaves (overhang 6 to 16), a door put by clicking the front wall, the stone house's look
    copied; a JPEG became `sprites/Oak_tree.png` with its prop; a house built on a new map and
    saved as `test_farm`; the dog's *Head* dragged on the side view; the merchant's `char doc`,
    *Start from…* with the library's wolves as cards with pictures, `char library owlbear`; the
    preset *Market trader with stall* placed on a new map and played: E at the stall opened the
    merchant's shop (the Verify's merchant from a preset); `music_village`'s waveform with a loop
    of 4.5 to 30 s and the volume at 70 %; the grass with *On the ground*, the wheel from zoom 5
    to 6 keeping the pointer's pixel; Generate art with `RUSTPG2D_MESHY_FAKE` only: a prop job
    drawn and its model turned. Not checked: a loop region heard (every run muted), a real Meshy
    job or figure-sheet job, how dragging joints on the front and top views feels with a real
    mouse (on the front a dog's joints overlap: the topmost gets the drag), the loop region on the
    web or Windows, library pictures on a slow disk; the wheel keeps the pointer's pixel only once
    the picture is larger than its room.
  - Second round (2026-11-29): `propshop::ui_tests::a_models_size_is_dragged_on_the_picture_as_one_step_and_undone`,
    `gallery::ui_tests::the_librarys_list_has_the_pictures_of_the_rows_on_screen`,
    `charshop::ui_tests::the_whole_characters_cards_keep_to_the_tabs_width` (1000, 620 and 300
    wide), `lying_follows_the_bed_in_every_facing`,
    `commands::tests::a_word_with_spaces_is_written_in_double_quotes`,
    `structdoc::tests::map_resize_on_a_structures_map_resizes_the_structure`. In the window: the
    chest's model dragged from 22 to 38 px (`size@798,422`), undone (drawn at 22 again), redone,
    `prop size 40`; *New…* as one of the library for props (231), characters (378) and items, a
    sword searched and picked; the chicken's tab at 1600, 1000 and 700 points wide with the event
    sheet's buttons inside; a prop and a sheet from a `.jpg` and a prop from a `.glb`, quoted paths
    with spaces, no `[assets]` error; `cottage_small` resized from 5 x 5 to 9 x 7 with `map.resize`.
    In the game: the house's bed (facing up) `pose=lie#7`, the sideways one `pose=lie#12`, down and
    right on a scratch copy, a tavern character asleep at night. Not checked: a game played with a
    resized model (it reads the same field). Found, not mended: turning a placed bed doesn't turn
    its use spot (offset and facing are the definition's); the lying figure is drawn untinted.

- [x] Part 9: Library and sharing — `feature/studio`

  **Goal.** What a creator makes can be given to others, and what others made can be found,
  installed and kept up to date, from inside the editor.

  **Design.**
  - **One pack format** replaces asset packages (`.r2dpack`), the starter library file (`.r2dlib`)
    and plugin files (`.r2dplugin`). A pack has a manifest (id, title, author, version, licence
    with its attribution text, description, tags, the engine versions it fits, preview pictures,
    the packs it needs) and holds assets with their files and script functions, plugins, and
    templates. Packs and plugin files made with 0.35 can still be installed.
  - **The library** is the installed packs and the creator's own assets. Its panel shows packs as
    cards (preview, version, *update available*) and assets with filters (kind, tag, pack,
    licence), large previews (a model turning, a sound playing), and *Add to project* naming what
    comes along.
  - **Updates:** a project remembers which pack and version each asset came from. The editor
    offers what changed per asset: added, updated, edited by you, retired (`starter_update.rs`,
    for every pack).
  - **The starter library is a pack** (`rustpg2d.starter`), installed and updated the same way;
    `starter_pack.rs`, `starter_ui.rs`, `library_update.rs` and `starter_history.ron` fold into it.
  - **Sources:** a source is a web address with an index file: the packs it offers, each with its
    manifest, download address, size and SHA-256. The editor lists sources (the project's own one
    with the starter pack is preset), browses and searches them, installs and updates, and checks
    every download's SHA-256. No accounts, no server of ours: any static web space works (a GitHub
    repository's pages or releases).
  - **Before installing:** a pack with scripts or plugins says so and lists the functions.
  - **Share…** on any selection (assets, a structure, a plugin): the pack is put together with
    what the selection needs (`library::deps`, the script functions dialog), the manifest filled
    from what was entered last time, previews rendered, and written as a file together with its
    index entry. *Export source folder* writes an index and the packs for a folder to upload.
    A pack file dropped on the editor is installed.
  - **Same id twice:** the same content is skipped; different content asks: replace, keep, or
    install as a copy under a new id (renamed inside the pack).
  - **Licences reach the game:** the packs a game uses are listed with their attribution on the
    Publishing page and offered for the credits.

  **Engine.** `packs.rs` out of `library.rs`, `starter_pack.rs`, `plugins.rs` (pack / unpack) and
  `starter_update.rs`; the origin of assets in `editor/meta.ron`; `xtask` writes the starter pack
  and the official index; HTTPS with `ureq` as `art/meshy.rs` and the starter download do.

  **Progress.** A first step, over the library as it is (no new format yet): the **Library
  tab** (`studio/src/librarypage.rs`; the *Game* group's *Asset library*, tab `library`)
  lists what the library holds by kind with how many of each, searched, with what the
  project has already marked (a click opens the project's one); what is ticked is added to
  the project with what it needs, as one step (`Workspace::library_to_project`). A
  definition's tab has *Send to library* (`project_to_library`).
  - **The pack format** (`engine/src/packs.rs`): a pack file (`.r2dpack`, a zip) is
    `pack.ron` (`PackManifest`: format, id, title, author, version, licence, attribution,
    description, tags, the oldest engine it fits, the packs it needs, its previews),
    `assets/manifest.ron` with `assets/files/…` (the definitions, their files and script
    functions, as 0.35's asset packages held them: `Bundle::manifest_text` /
    `from_manifest`), `plugins/<id>/…`, `previews/…` and an optional `history.ron`.
    `Pack::from_bytes` tells the file kinds apart by what is inside and reads the three of
    0.35 as packs with a made-up manifest (`legacy`): an asset package, a plugin file
    (`plugin.<id>`), the starter library file (`rustpg2d.starter`, with its plugins and
    history). A pack of a newer format or for a newer engine is refused with the reason;
    `Pack::code` lists what in it runs (script functions, plugins). A source's index
    (`index.ron`, `SourceIndex`): each pack's manifest, file, size, SHA-256 and what it
    holds; `IndexEntry::check` refuses a download that isn't the file named; `newest` offers
    the newest usable version of each pack.
  - **Packs in the editor's core** (`editor-core/src/packs.rs`, commands `packs.*`):
    `pack_preview` says what a file is and what installing it would do (what the library
    doesn't have, has as it is, has under the same id but different; what in it runs; the
    packs it needs that aren't there; the version installed); `install_pack` puts its
    assets, files and script functions into the library with the same id *kept*,
    *replaced* or brought in as a *copy* under a new id, its plugins into the library's
    `plugins/`, its previews under `packs/<id>/`, and records it in the library's
    `packs.ron` (manifest, the assets it brought under the ids they have there, where it
    came from); a pack that needs one that isn't installed is refused. `share_pack` writes
    a selection of the project with what it needs as `<id>-<version>.r2dpack` into a folder
    and lists it in the `index.ron` there, so the folder is a source as it is or uploaded.
    `read_index` / `download` read a source by web address or folder; a download is checked
    against the index's size and SHA-256. Commands: `packs.share FOLDER TITLE VERSION
    kind:id… [author:… licence:… plugin:…]`, `packs.look FILE`, `packs.install FILE
    [keep|replace|copy]`, `packs.source ADDRESS`, `packs.get ADDRESS ID [keep|replace|copy]`,
    `packs.list`.
  - **Packs in the window** (`studio/src/packspage.rs`): the Library tab has two sides,
    *Assets* and *Packs and sources*. A pack file picked (*From a file…*) or dropped on the
    window, or fetched from a source, is **shown before anything is installed**: its title,
    version, author and licence, its credit line, what it holds, a warning naming what in
    it runs (script functions, plugins), how much of it is new to the library, there as it
    is, or there under the same id but different, and for those the choice (replaced by
    the pack's, kept, brought in as copies; an update starts on *replaced*, a first install
    on *kept*); a pack that needs one that isn't installed says which. The installed packs
    are listed with what they brought and where from (*Forget* takes one off the list).
    **Sources** are kept in the editor's settings: an address or a folder added, *See what
    it offers* reads its index beside the editor, each pack offered with *Install…* /
    *Update…* (downloaded beside the editor, checked, then shown as above). ***Share…***
    in a definition's tab opens a window: title (the id follows it), version, by whom,
    licence (the usual ones to pick, any other typed), credit line, description, the folder
    it is written into; it says what the pack holds with what the selection needs, writes
    the pack with pictures of what was shared and its entry in the folder's index, and
    remembers who shares and where for the next time.
  - **Where an asset came from, and whose work is in the game** (`editor-core/src/meta.rs`):
    an asset added to a project from the library is noted as its pack's (`AssetMeta.origin`:
    the pack's id and the version it came as; a copy of it keeps that), and the project
    keeps what it needs to know of the pack itself (`Meta.packs`: title, author, licence,
    credit line), so the library it came from may be gone by the time the game goes out.
    The Publishing page lists *Packs in this game* with their licences, how many assets of
    each are in use and their credit lines; one button puts the lines the game's credits
    don't hold yet at their end (a step), and until then the pre-flight says which are
    missing.
  - **Updates, asset by asset** (`Workspace::update_pack`, over `starter_update::plan` /
    `apply`, which the starter library's update was written for and which work for any
    pack): the library keeps what each installed version of a pack shipped
    (`packs/<id>/history.ron`: fingerprints of definitions, files and script functions), and
    a pack written by *Share…* carries what its earlier versions in that folder shipped
    (`<id>.history.ron` beside the index), so skipping versions is fine. A newer version
    looked at says what it **adds**, what it **updates** (the library has those as an
    earlier version shipped them), what was **changed here and by the pack** (kept unless
    ticked) and what the pack **no longer has** (kept unless ticked; not offered while
    something needs it). The library's folder is copied beside itself before anything is
    replaced (`<folder>.bak-…`), also on a first install that replaces what the library has
    differently; what was done names the copy.
  - **The starter library as a pack** (`rustpg2d.starter`): *Packs and sources* offers it
    while it isn't one in the library: *Take the one this editor has* (the checkout's
    folder, an installed file) or *Download it* (the file of the editor's version from its
    release, checked against the release's `SHA256SUMS`). It is shown like any pack; since a
    library has had the starter's assets without their being a pack, its first install is
    judged asset by asset with the starter's own history (what was changed here stays
    unless ticked), and from then on it is listed, with its plugins, and updated like the
    others. Nothing is copied or replaced when the library has everything as it is.
    (Until 2026-11-29 the release shipped the `.r2dlib` file, read as this pack, and the library
    took the starter's new ids by itself when it was opened; both ended then, see below.)
  - **A project's assets follow their pack** (`Workspace::project_updates`,
    `update_project_from`): *Packs and sources* starts with *In this project* when the
    library has another version of a pack than the project's assets came as: which are
    updated (the project has them as the pack shipped them), which were changed in the
    project too (kept unless ticked), what they need that the project lacks. *Update the
    project's* is one step of the history; pictures, sounds and models that are overwritten
    are put into the project's `editor/backup/<time>/` first (an undo brings definitions
    back, not files). Assets the project has exactly as the library does are just noted as
    that version. Nothing is ever deleted from a project. When two packs brought the same
    id into the library, an asset is the work of the one that shipped it as it is there
    (of several, the one installed last).
  - **More of the window**: a kind's list shares everything chosen as one pack (*Share…*
    beside *Tag…*, *Delete*); the *Share…* window offers the project's plugins to tick (who
    installs the pack is told that it runs); a pack's preview pictures are shown where it
    is looked at and on the installed packs' cards.
  - **An item's own 3D model is the item's file** (a bug older than this part, found by
    following a tour on a library that had taken the starter as a pack: 20 files were not
    there, the swords', bows' and backpacks' models, and a new game with the basics could
    not be made). `starter_update::own_files` left an item's model out, so an update never
    wrote it (0.35's *Update asset library* had the same gap; there new assets came another
    way). It lists it now; a file that is missing in a library counts as untouched, so the
    next update brings it back; the starter's history was written again with those files
    (its tool and its test are the editor-core's now: `cargo run -p rustpg2d-editor-core
    --example starter_history`, `starter_history_covers_the_starter`). Tests:
    `an_items_own_model_file_comes_and_goes_with_the_item`, `every_file_of_the_starter_
    belongs_to_an_asset`, `an_empty_library_takes_the_whole_starter_as_a_pack` (the real
    starter library into an empty one: every file its assets name is there, and a new game
    gets its basics from it; it fails without the fix).
  **2026-11-29: the part's open items.**
  - **The library takes nothing by itself:** the engine's `library::open_library` only opens a
    library or makes an empty one (`STARTER_RULES`, the stamp and `add_missing` on opening are gone;
    `OLD_STARTER_STAMP` is kept to recognise old libraries; `starter_update`'s pending file is
    gone). editor-core's `starter::open_library` fills a new library once by installing the
    starter pack (listed as *came with the editor*; no backup when only new assets come in) and
    records a library filled before 0.36 (`starter.stamp`, no record) as having it
    (`packs::record_starter`; its assets untouched; the editor's version when it matches, else
    "an earlier version"). The starter's own folder, opened as the library in repository mode, is
    left alone. A newer starter in the editor is said once per version, as a status line and a
    toast (`packs::starter_news`, `packs.ron`'s `told`; `LibState::check_news`) and comes only as
    the pack's update, which can now also be taken when only the version number differs.
  - **Packs are read and installed beside the window** (`editor-core/src/packjob.rs`, modelled on
    `exportjob.rs`): looking at a pack (bytes, a file, the starter, or a download first), comparing
    it with the library, installing or updating, each on a copy of the library handed back
    (`Workspace::library_changed`); a job says its step and a download's progress and can be
    stopped until it starts writing. `packs.rs` became free functions (`preview_of`,
    `install_into`, `update_in`, `record_installed`) under the Workspace's (the agent tools are
    unchanged). *Take the one this editor has* passes the starter's `Pack` as it is (no 60 MB zip
    made and read again).
  - **One pack format:** the starter library is written as a pack, `packs::starter_from_dir`
    making `rustpg2d-starter-library-X.Y.Z.r2dpack` (tagged `starter`, MIT; `xtask starter-pack`
    / `dist` write it with its `index.ron`); the installed one is
    `starter/starter-library.r2dpack` (0.35's `.r2dlib` still read). A plugin shared alone is a
    pack (`Pack::of_plugin`, `plugins::pack`: id `plugin.<id>`, tagged `plugin`);
    `plugins::from_file` reads packs and `.r2dplugin`, `add_plugin_file` takes every plugin in a
    pack and *From a file…* on the plugins page takes `.r2dpack`. `starter_pack.rs` only reads
    0.35's file (its writer is for tests); `sync_from_files` is gone. The workflows, `SHA256SUMS`,
    `gh release create` and the Packages action use `.r2dpack` (part 12). `starter_pack::FORMAT`
    is unchanged: a 0.35 editor never fetches another version's starter, and given the new file
    by hand it says "not a starter library file (no starter.ron)".
  - **The Library tab shows the assets** (`librarypage.rs`; editor-core `library.rs`: `LibAsset`,
    `library_assets`, `library_detail`, `library_tag`, `bring_from_library`, `library_pictures`,
    `picture_ready`): pictures only for what is on screen (sheets and materials from a library
    workspace when first shown; figures and structures from `library_look`, one new a frame, the
    unused let go); filters by pack (*Your own* too), licence and tag (the packs' manifests' tags
    and the creator's own, kept in the library's `editor/meta.ron`); a click on a picture opens the
    asset's detail (a large picture, characters, models and races turning; a sound player
    (`SoundStage::listen`: play, loop, stop only); pack, version, author, licence, credit line,
    description, tags to add or take off, what comes with it, *Add* or *Open*). A picture dragged
    onto a map brings the asset in and places it as one step (`mapview.rs`); onto the Project
    browser it brings it in (`Shell::library_drop`).
  - **0.35's files**: fixtures in `crates/engine/tests/fixtures/packs/` (an asset package, a
    plugin file and a starter library file of 0.35, made from the tag's files in 0.35's formats by
    `make_packs.py`, which uses none of this version's code); test
    `compat.rs` `shared_files_of_0_35_0_are_read_as_packs`.
  **2026-11-28:** `editor-core/src/starter.rs`'s comments say where the starter library is
  taken now (the Library tab's packs: *Take the one this editor has*, *Download it*, a file)
  instead of 0.35's *Assets › Starter asset library…* window; its `install` / `Download` are
  that window's and unused now.

  **2026-11-28:** **the official source.** `xtask dist` (and `xtask starter-pack`) writes
  `index.ron` beside `rustpg2d-starter-library-X.Y.Z.r2dlib` (`.r2dpack` since 2026-11-29;
  `dist::starter_index`: one
  `IndexEntry` of the file as the editors read it as a pack, its size, SHA-256 and what it holds);
  the Packages action checks it names the file, CI keeps it with the downloads, the Release
  workflow puts it in `SHA256SUMS` and uploads it. The editor's sources start with
  `packs::official_source()` = the release download folder of its own version (the constant the
  starter download uses, `starter::official_index`; `RUSTPG2D_STARTER_URL` moves both, a folder
  too) unless the creator removed it (`EditorSettings::official_source_removed`; adding its
  address again brings it back); the Library tab shows it as *R(ust)PG2D's own packs*. Not
  "latest": an editor reads its own version's index, so the starter it is offered is the one made
  for it (a version released before this has no index: reading it says the address answered 404).
  **2026-11-28, found by the walkthrough:** the starter library that filled the library (a first start) is recorded as the installed starter pack, *came with the editor*; a library filled before that is recognised on open without touching its assets, recorded as an earlier version when it isn't the editor's; the page lists it, offers *Update to X (this editor has it)* when the editor carries a newer one, and no longer offers *Take the one this editor has* then. Verify: `the_starter_that_filled_a_library_is_an_installed_pack`; in the window a fresh library listed *Starter asset library … 2681 assets … came with the editor*, and with its record set to 0.30.0 the update was offered and shown.

  **Agents** have packs and sources (part 12).

  **Decided.** Packs keep the extension `.r2dpack` (the maintainer, 2026-11-28): one name for
  the new format and 0.35's asset packages; the file itself says which it is
  (`packs::kind_of`).
  - **A library is filled once, then only updated when asked** (2026-11-29): what the editor
    carries never changes a library behind the creator's back; a newer starter is said once and
    taken as an update like any pack's.
  - **A pack job works on a copy of the library** and hands the changed one back, so the window
    keeps drawing and a stopped job changes nothing; once it writes, it finishes.
  - **The release's starter library is an ordinary pack;** the file of 0.35 is still read, and
    `starter_pack::FORMAT` stays, so a 0.35 editor refuses the new file plainly instead of
    half-reading it.
  - **The library's own tags are the creator's,** kept in the library's `editor/meta.ron` beside
    the tags the packs' manifests bring.
  - **The Library tab's sound player only listens** (`SoundStage::listen`): dragging volume and
    loop points changes a project's definition, which a library asset isn't.

  **Verify.** A source served from the scratchpad (`python3 -m http.server`): browse, install,
  a version 2 offered and applied, a changed asset kept, a wrong SHA-256 refused. A shared pack
  installed into a fresh library and used in a new project. The starter pack installed through
  the same path. A 0.35 `.r2dpack` and `.r2dplugin` installed.
  - The core, in tests (`editor-core` `packs`): the example's chest and guard shared (the
    guard's model and its file come along), the folder read as a source, the pack looked at
    (all new), installed into an empty library, listed, read again from the library's
    files; a version 1.1 with a renamed chest: differing, kept, replaced, the first version
    brought in as a copy under a new id; a pack that needs a missing one refused; a changed
    file refused; a pack forgotten.
  - **Over HTTP with the real editor** (`python3 -m http.server` on the shared folder, a new
    empty library, a new project): `packs.source` lists *Market things 1.0* as not
    installed, `packs.get` installs its 29 assets, a *Watchman* and a *Strongbox* are made
    from the library's guard and chest in the new project; version 1.1 is offered
    (*installed: 1.0*), looked at (1 differing), applied with the library's chest kept,
    then with it replaced; with a byte of the served file changed the download is refused
    for its SHA-256.
  - In the window: `a_selection_is_shared_in_the_window_and_the_pack_looked_at_and_installed`
    (the window for the chest: its title typed anew, the id following; the pack written;
    the file looked at: by whom, the licence, *New to the library*, nothing installed yet;
    *Install it*: the library has the chest; looked at again: installed already, *Not now*;
    a file that is no pack says so). With the real editor on an empty library: *Share…*
    clicked in the chest's tab, the author typed, *Write the pack*; on the Library tab the
    file looked at (4 new), installed, listed (*Chest · version 1.0 · by Anna · CC BY 4.0*);
    its folder added as a source, *See what it offers*: *Anna's packs* with the chest as
    installed; the source is there again after a restart.
  - Updates: `an_update_replaces_what_is_untouched_and_asks_about_what_was_changed_or_retired`
    (1.0 with a chest and a barrel installed; 1.1 renames the chest, adds a sign, drops the
    barrel: looked at, the chest is *updated*, the sign *added*, the barrel *retired*; with
    the library's chest changed it is *changed by you* and an update keeps it, with a copy
    of the library made first; taken after all and the barrel deleted; the barrel's picture
    is then the only thing still offered to go). In the window test the same with the tick
    *Take the pack's prop chest*. With the real editor: the library's chest renamed by hand,
    1.1 shared with a barrel more, the update panel (*New in it (2)*, *Changed by you and
    by the pack (1)*), the chest ticked, *Update it*: the library has the pack's chest and a
    `.bak-…` copy lies beside it.
  - The starter as a pack: `the_starter_library_comes_in_as_a_pack_over_what_a_library_has_
    of_it` (a small starter file over a library that has its assets already: nothing to do,
    installed without a copy of the library, on the list; the next version renames its
    crate: updated in a library that left it alone, kept in one that changed it). With the
    real editor: *Take the one this editor has* on a library made the old way (2,681 assets
    all there as they are; installed, listed with its four plugins); ***Download it*** on
    another library: the 61 MB file of 0.35.0-alpha.1 fetched from the GitHub release,
    checked, shown (2,675 new, the chest there *changed by you and by the pack*), installed.
  - A project's assets: in the update test another project takes the chest while the
    library has 1.0, the library goes on to 1.1: the project is told (*1.0 -> 1.1, updates
    chest*), nothing is touched before; updated, its chest is the pack's and noted as 1.1,
    as one step; undone, it is the chest of 1.0 again. With the real editor: a new project
    with the library's chest, the library updated to 1.1, *In this project* on the Library
    tab, updated: the project's chest is *Sea chest*. (Found there: a library that also had
    the starter as a pack noted the chest as the starter's, which ships the very same
    chest: now the pack that came in last is taken.) Sharing: the window with *Calendar*
    ticked writes a pack with the plugin, which says that it runs when looked at; pictures
    on the pack looked at and on its card.
  - Origins and credits: in the `packs` core test the chest added to another project from
    the library is noted as *market-things 1.0*, its copy too; the credit line is missing
    from the credits, added once, and the project still knows after saving and reading
    again. `the_packs_in_the_game_are_listed_and_their_credit_lines_added` (the Publishing
    page lists *Heroes · by Anna · CC BY 4.0 · 1 asset* with its credit line, the pre-flight
    names it as missing; the button adds it to the credits as a step, and nothing is left).
  - The format: `packs` tests in the engine (a pack with an item, its sheet and file, a
    script function, a plugin and a preview written and read again as it was, its manifest
    alone read without unpacking; bad ids and versions, a newer format, a newer engine and
    a missing file refused; a 0.35 asset package and plugin file read as packs and written
    again as packs of now; the starter library's `.r2dlib` read as `rustpg2d.starter` with
    its 100+ props, plugins and history; an index with two versions offers 1.10 before 1.0,
    names the file's address, and refuses another file and a changed byte).
  - Done so far: `librarypage::ui_tests` (the owlbear searched among 2,683 assets, ticked
    among the characters, added with its model as one step, marked as in the project and
    opened from there, undone). In the window: the same on a scratch library, the owlbear's
    tab with its picture afterwards. From nothing to play: a new project, a guard, the stone
    house and grass from the library (30 assets with what they need), the ground painted, a
    house built, the guard placed, *Play here*: the game shows them (and a placeholder for
    the hero: an empty project has none; the Overview's checklist now leads to where each
    missing step is done).
  - The official source (2026-11-28): `xtask` `dist::tests::the_starter_library_is_offered_by_an_
    index_beside_it` (the index written beside the starter file of this version reads back as
    a source's index: one entry, `rustpg2d.starter`, the file's name, size and SHA-256; the
    folder read by `editor_core::packs::read_index` and the file downloaded and checked through
    it); `packs::tests::the_agent_tools_share_look_install_and_take_a_pack_into_a_project` (the
    official source listed first, removed, added back). In the window: `xtask starter-pack`
    into a scratch folder, the editor started with `RUSTPG2D_STARTER_URL` at it and a fresh
    settings folder: *Packs and sources* lists *R(ust)PG2D's own packs*, *See what it offers*
    reads *Starter asset library version 0.35.0-alpha.1 by R(ust)PG2D* with what it holds. Not
    run: the Release workflow uploading `index.ron`, and reading it from GitHub (no release has
    one yet).
  - The open items (2026-11-29): tests `a_plugin_is_shared_as_a_pack_of_its_own`, the starter
    file's test extended, `shared_files_of_0_35_0_are_read_as_packs`,
    `the_starter_fills_a_new_library_once_and_comes_later_only_as_its_update`,
    `packjob::tests::a_pack_is_looked_at_and_installed_beside_the_window`,
    `a_job_stopped_before_it_writes_changes_nothing`,
    `a_library_asset_dropped_on_a_map_comes_in_and_stands_there_as_one_step`,
    `the_library_is_filtered_by_pack_licence_and_tag_and_an_asset_looked_at_closely`, the packs
    page's UI tests moved to the jobs, `cargo test -p xtask --features dist`. In the window on a
    scratch copy with a scratch library: a new library filled with 2,681 assets, listed as *came
    with the editor*, no backup; a stamped old library recorded with `props.ron` byte for byte
    unchanged; with the record set to 0.30.0 the news said once (toast and status line) and not on
    the next start; an older library missing a prop offered *New in it (1): prop barrel*, the job
    showed its step and wrote it; a job stopped: *Stopped: nothing was changed.*; the release's
    layout (`xtask starter-pack` and `SHA256SUMS`) served over HTTP with `RUSTPG2D_STARTER_URL`:
    the official source's `index.ron` read, the `.r2dpack` installed from it, *Download it*
    checked against `SHA256SUMS`; the three 0.35 fixtures looked at, the asset package and the
    plugin installed, and the real 0.35.0-alpha.1 `.r2dlib` from the GitHub release (61 MB,
    SHA-256 checked) looked at; the Library tab's pictures of characters, items and materials,
    the detail, the sound player; a real drag of the snowman onto the village (placed, both steps
    undone), a drag onto the Project browser (brought in). The integration run installed the
    starter pack into a scratch library and placed a library prop by a drag in the main window.
    Not run: the Release workflow, the Packages action and CI's upload of `.r2dpack` and
    `index.ron` (the workflow changes were read, not run), reading `index.ron` from GitHub,
    Windows, macOS, the packaged AppImage, a real user's existing library, a drag into a torn-off
    window. The asset detail turns characters, models and races, not other kinds' models.

- [x] Part 10: Help and guidance — `feature/studio`

  **Goal.** A new creator gets from an empty project to a playable game without leaving the
  editor to find out how.

  **Design.**
  - **The manual inside:** a Help panel shows the Creator's Manual (shipped in the editor, so it
    works offline), searched, and opened by F1 at the chapter for whatever has the focus.
  - **Fields explain themselves:** the schema's help text on hover and, longer, in the Help panel.
  - **Empty places say what to do next:** an empty list, map or page names what belongs there and
    offers the action.
  - **Problems with fixes:** the list is always current and grouped; an entry goes to its place,
    and where it can, offers the fix (*Create the missing item*, *Pick another*, *Remove the
    reference*). Fields with a problem are marked.
  - **Guided tours:** a tour is a list of steps kept as data. Each step points at the control to
    use and is ticked when the command behind it ran. The first three: *Your first map*, *A
    character who talks*, *A quest*. The Learning release writes its tutorials as tours.
  - **Agents:** the agent server as today, with a button that copies the set-up for an agent.
  - **What's new** after an update.

  **Engine.** None. Tours and the manual's anchors are data in the editor crate.

  **Progress.**
  - **The manual inside** (`editor-core/src/manual.rs`, `studio/src/helpview.rs`; the tab
    *Help*, `help`): the 21 files of `Documentation/manual` are built into the editor
    (`include_str!`) and cut into blocks by a small Markdown reader of its own (headings
    with their anchors, paragraphs with bold, italic, code and links, lists, tables, fenced
    code, pictures as their captions). The tab has the chapters at the left, a search over
    all of them (sections whose title has every word first, then lines), the chapter with
    *In this chapter* to jump to a heading and *Back*; links between chapters lead on, web
    links open in the browser. **F1** opens it at the part for what is in front
    (`Shell::help_topic`: a chapter's file and words one of which the section's heading
    has, so the mapping survives the manual being rewritten): a map by its tool (*The
    Ground tool*, *Collision*, zones, placing), a definition or a kind's list by its kind,
    scripts, flags and variables, Publishing, the Library, Generate art, Problems.
  - **Problems with fixes**: the Problems tab groups its entries by where they are
    (definitions, maps, scripts…) with how many of each. An entry that says something
    doesn't exist (a broken reference; `Problem::missing`) offers ***Create it*** (an empty
    definition under exactly that id, opened to fill in) and, when the asset library has
    one of that id, ***Take it from the library*** (with what it needs); each is a step and
    checks the list again. (A field that names something missing was marked already, and
    its picker picks another.)
  - **Guided tours** (`editor-core/src/tours.rs`, `studio/src/tourpanel.rs`): a tour is data:
    its steps, each with what to do, how (the names of what to click), the control the
    editor points at, the check that ticks it, and where the manual says more. A step is
    ticked by what the project is like, compared with how it was when the tour began (a map
    is open, its ground was painted, something more stands on it, nothing waits to be
    saved, the game was started, a new character, one more on the map, someone on the map
    has a Say or a Choice, a new quest, its first stage rewritten, an event that starts
    it), and only once the steps before it are done or skipped: a tour is followed in
    order, in the creator's own way (a command, a key, a click all count). The three first
    ones: *Your first map*, *A character who talks*, *A quest*. They are offered on the
    Overview (*Learn by doing*); a small window at the lower right lists the steps, shows
    the one at hand with *Read about it* (the manual at that part) and *Skip this step*,
    and a pulsing frame is drawn around the control to use: the map's tools, a kind in
    the Project browser, the Play menu, the saved mark (`tourpanel::mark`: a control says
    where it is). At its end a tour offers the others.
  - **Fields explain themselves in the Help tab**: a field's label says so to the window
    (`form::pointed_field`, `asked_field`): **F1** with the pointer on it, or *About this
    field* in its menu (right-click; *Back to the default* is there too), opens the Help tab
    with the field's label and what the schema says it is for above the places the manual
    names it, the chapter about the form in front first, the best of them opened.
  - **Empty places say what to do next**: a kind's tab with nothing in it (what the kind is,
    *New…*, *Take some from the asset library*), a map's Outliner with nothing on the map
    (*Place something*, *Paint its ground*: the tools), the Place tool's list when the game
    has nothing to place, the Problems tab before the check ran (what it looks for) and
    after it found nothing (*Play*), the World view of one map (how a second is made and
    joined). (The Flags and variables page, History, the art jobs, packs and the agents' list
    said theirs already.)
  - **Agents** (`studio/src/agentspage.rs`; the tab *AI agents*, `agents`): the server
    started and stopped with its port and *Start it with the editor* (the editor's settings:
    now read by this editor too), the set-up for each kind of program
    (`editor_core::mcp::Client`: Claude Code's command line, the JSON for Cursor and VS Code,
    the JSON for Claude Desktop through `mcp-remote`) with *Copy the set-up* and where it
    goes, a first thing to ask to copy, and the calls the agents made. A test keeps the
    set-ups the same as the manual's chapter 13. The server belongs to the editor, not to a
    project: it stays on when another project is opened (it was dropped with the workspace).
  - **What's new**: the changelog is built in like the manual (`manual::releases`: its
    newest eight versions). The editor's settings remember the version whose news were
    looked at (`seen_version`); a newer editor says so once on the Overview (and on the home
    screen) with *What's new* and *Not now*. An editor that starts for the first time has
    no news. *What's new* is the last entry of the Help tab's chapters, with the versions to
    pick from.
  - **Tours point nearer and lead back**: a step names several controls, the nearest to the
    deed first, and the first that is in view gets the frame (`Step::anchors`): *Character*
    in *New…* once that is open (the list it is in while it is scrolled away), else the
    kind in the Project browser (the group's header while the group is folded); the Place
    tool's *Characters*; in the Inspector of the thing selected *+ Line* once it has an
    event, else *+ Add an event…*, else (scrolled away) the Inspector itself. A control
    that is scrolled out of view says nothing (`tourpanel::mark` asks the Ui), so the frame
    is never drawn where nothing is. A step knows the tab it is done in (`Step::place`: the
    map's, the new quest's): while that tab isn't in view the window says *This is done in
    another tab* with *Show the map start*. *Open a map* is ticked once a map's tab was in
    view (a project opens its start map without showing it). The window is moved by its
    title and starts beside the place a map's Inspector has.
  - **Use another…** (Problems): beside *Create it*, an entry about something that doesn't
    exist offers the ones of its kind that do (searched); everything that named the missing
    one names the one picked (`Workspace::use_another`: definitions, settings, maps on disk
    and open, scripts, as a rename writes them).
  - **Choose one…** (Problems, 2026-11-28, STUDIO_PLAN.md task 12): *No player character is
    set* offers the project's characters, *The start map '…' does not exist* its maps
    (searched); the one picked becomes the game's setting as one step
    (`Problem::choice`, which knows the two texts of the export's pre-flight;
    `Workspace::choose_setting`), and the check runs again.
  - **Fixes of one step** (2026-11-29; `problems::QuickFix`, `Problem::quick_fixes`,
    `Workspace::quick_fix`): *The start map has no spawn point '…'* offers *Add a spawn point* (a
    1 x 1 Spawn zone of that name on the start map's free tile nearest its middle, avoiding solid
    ground and scenery, placed things and zones other than Trigger or Ambience; map and setting
    one step; the check looks at the open, unsaved map, so the entry goes at once); a plugin
    that needs a newer script API offers *Switch it off* (its files and values stay) and, when the
    asset library has that plugin with an API this engine runs, *Take the library's version*. A
    map nothing leads to and a quest nobody gives lead to their place: there is no one step that
    mends them. **Fields with a problem are marked** at the field since part 4's 2026-11-29 items.
    The manual has a chapter more, *Field reference* (`21-field-reference.md`, made from the
    field schema: part 4), built in like the others (22 files with the index). (The manual's pictures were retaken in the
    new editor on 2026-11-28, commit bdee32b, and are built into it.)
  - **The Help tab opens where it was left** (2026-11-28, STUDIO_PLAN.md task 11): the
    chapter's file and the heading last gone to are kept in the editor's settings
    (`EditorSettings::help_at`), written when they change (*What's new* isn't a place to
    come back to); a new editor opens the tab there (`HelpView::restored`, in `Shell::open`:
    a Help view made anywhere else, a test's, writes nothing).

  **2026-11-28 (faults seen while the manual's pictures were taken):** chapter 18's title
  carries its number, *18. Plugins*, as Help's list of chapters shows the others; the test
  `every_chapter_is_there_with_its_sections_and_links_that_lead_somewhere` keeps every chapter
  numbered.

  **Decided while building.**
  - **A Markdown reader of our own, not a crate**: the manual uses a small part of Markdown,
    and the editor needs what a general renderer doesn't give by itself: anchors as the
    manual's links write them, links that lead to another chapter of the tab, a search that
    knows the section a line is in. A test keeps every link of the manual leading to a
    chapter and a heading that exist (it found one line of chapter 17 that Markdown read as
    a link: now in code marks).
  - **The manual is built in, not read from a folder**: a packaged editor has it without
    files beside it, and it is the manual of exactly that editor.
  - **What the editor's font can't draw is written plainly** (`manual::drawable`): the manual
    and the changelog are written for the web; the editor's font has no arrows, no signs
    like the square root, no Japanese or Chinese. Arrows and signs become what they mean
    (`->`, `Up`, `>=`), a language's name in such writing becomes `…`. A test draws every
    chapter and every version's news and stops at a character without a glyph, so what is
    written later can't bring boxes into the Help tab.
  - **A field's longer help is the manual's, found by its label**: the schema has one text a
    field (the engine's doc comment, shown on hover). The Help tab shows that text and looks
    the label up in the manual; where the manual still calls a field by its 0.35 name it
    finds less (the rewrite of part 12 uses the forms' labels).
  - **A new map and a map's size were missing in the new editor** (found while writing the
    empty places: nothing could be offered for "make another map"). Both are in now: see
    part 6.
  - **No *Remove the reference***: what removing means differs by where the name stands (an
    entry of a list, an action of an event, a field that must name something), and a wrong
    guess deletes more than was meant. *Use another…* and *Create it* mend the reference;
    the entry's place is a click away for taking it out by hand.
  - **A step is ticked by the project, pointed at by the window**: which control is in view
    is the window's knowledge (`tourpanel`), what was done the project's (`tours.rs`); the
    one thing the window tells a tour is that a map's tab was looked at and that the game
    was started.

  **2026-11-28:** the Help tab shows the manual's pictures: the 40 pictures of
  `Documentation/images` are built in (`editor-core/build.rs`, `manual::picture`; the `image`
  crate's `webp` feature), each at most the column's width with its caption, decoded once in
  view, a click shows it at full size. Tests `every_picture_the_manual_shows_is_built_in_and_decodes`,
  `the_manuals_pictures_are_shown_as_they_come_into_view`.

  **Found by the walkthrough (2026-11-28 / 29):** the tours tick game steps on what the Play
  tab's game shows (a dialog, the quest taken / completed: `Workspace::seen`), the game's own
  window offers *I did it*; *A quest* makes a quest that can be finished (the giver picked, a step
  added in the designer, taken and finished in play); tours are kept per project in the editor's
  settings and say *Done* on the Overview. A Play tab smaller than 1024 x 720 of the game's points
  shows the game scaled down to fit; counted words through `editor_core::words`; *What's new*
  leaves out the Engine and Maintenance notes and calls an unreleased build "Coming in the next
  version"; the manual's chapters 1 and 2 were checked against the editor. Tests `tours::tests::*`,
  `tourpanel::ui_tests::a_step_played_in_the_games_own_window_is_ticked_by_hand_and_tours_are_kept_after_a_restart`,
  `words::tests::counted_nouns_agree_with_their_number`; all three tours played through in the
  window on a fresh project. Open, for the maintainer's word: the library's talkable characters
  wander (48 of them); E reaches only a character straight ahead, so a wanderer that stepped aside
  can't be talked to; a sign's definition has nothing that tells it from a rock when placed.
  The maintainer answered these on 2026-11-29: see *The second walkthrough* in part 12.

  **Verify.** Each tour followed on a fresh project by `egui_kittest`, ending with a play-test
  that starts. F1 from five places opens the right chapter. A broken reference fixed from the
  Problems panel.
  - Tours: `tours` tests (on a new project with the library's basics, *Your first map*
    step by step: opened, painted, a barrel placed, saved, played; saving counts only once
    the steps before it do; steps skipped. *A character who talks*: a villager from the
    library, placed, given a line. *A quest*: made, its first stage rewritten, handed out
    by her. Every step's help names a chapter of the manual), `a_tour_shows_its_steps_
    points_at_the_control_and_ticks_what_is_done` (begun from the offer, the step at hand
    with how, *Read about it*, the next step pointing at a marked control, skipped, ended).
    **In the window, the first tour followed to its end** on a new game: the Overview's
    *Learn by doing*, the frame around *Terrain*, then *Place*, the saved mark and the Play
    menu as each step was done by the script's map words, *Play here* starting the game:
    5 of 5. **The second tour followed to its end by real clicks and keys** on a new game:
    the frame around *Maps* in the browser, the map opened by a click; *New…*, the frame
    around *Character*, a name typed, Enter; the character's tab in front, so the window
    said *This is done in another tab*: *Show the map start* clicked; the frame around
    *Place*, then around the tool's *Characters*; the character picked and put down by a
    click on the map; the frame around the Inspector, after scrolling around *+ Add an
    event…*, the event picked from its menu, the frame around *+ Line*, clicked; F6: 5 of
    5. Of the third, in the window: the frame around *Quest* in *New…* (around the list
    before it was scrolled there), the quest made, its tab left (*wait=def:quest:…*), its
    stage rewritten: 2 of 4; its other steps use the second tour's controls. **The
    play-test of a tour was started, nobody played it.**
  - A broken reference fixed from the Problems panel: `a_broken_reference_is_fixed_by_
    making_what_is_missing_or_taking_it_from_the_library` (a recipe naming two items that
    aren't there: the apple taken from the library with its icon's sheet, the stew made
    empty under its id; no entry is left; undone, the stew is missing again). In the
    window: a recipe's result set to a *ghost_pie*, the entry under *Definitions (1)*,
    *Create it* clicked: the item's tab opens, no error is left.
    *Use another…*: the same test goes on (a recipe, an item lying on the map and a
    script's `give_item` name a stew that isn't there: all three name the apple after it,
    the map's file and the script's among them); in the window a recipe's result named a
    *moon_potion*, *Use another…* clicked, *poti* typed, Enter: the recipe's file names the
    potion, no error is left.
  - This step's: `the_server_is_started_and_its_set_up_copied_for_each_program`,
    `every_program_gets_a_set_up_that_names_the_address` (also against the manual's chapter
    13); `the_changelog_is_cut_into_releases_and_the_news_counted`, `whats_new_is_a_chapter_
    of_its_own_and_a_field_is_explained`, `every_chapter_and_every_release_is_drawn_in_
    characters_the_font_has`; `a_fields_label_tells_the_window_what_was_asked_about`. In
    the window: the AI agents page with the smoke client connected (17 calls listed, the
    set-ups naming port 7811), the server still on after *Close this project* and another
    project opened; a config folder of an older editor: the banner, *What's new*, the
    version remembered, no banner after; a first start: no banner; F1 on *Stack size* and
    *About this field* from the menu of *Consumable* (a right-click); an empty game: a
    kind without definitions, the Problems tab before and after the check, a map made
    through *New…* (typed, Enter), its empty Outliner, *Resize* and its undo.
  - *Choose one…*: `the_player_character_and_the_start_map_are_chosen_from_the_list` (both
    entries know what they ask for; a map that doesn't exist refused; each chosen, "The
    start map is start now"; checked again: neither is said). In the window on a scratch
    copy with the start map set to "nowhere": the error with *Choose one…*, "village" typed,
    Enter: "The start map is village now", the check finds nothing, `project.ron` says
    `start_map: "village"`; with no player: the warning, "hero" typed: `player: "hero"`.
  - The Help tab's place: `the_help_tab_opens_where_it_was_left` (never opened: the first
    chapter; a heading of chapter 3 written; *What's new* not; a new view there; a view
    that isn't the window's writes nothing). In the window with a scratch config: `help open
    07-events.md the-events-graph`, quit; the next start's Help tab shows *The Events graph*
    (`chapter=07-events.md at=the-events-graph`), the file's `help_at` naming it.
  - Fixes of one step (2026-11-29): `problems::tests::a_missing_spawn_point_and_a_plugin_too_new_are_fixed_in_one_step`.
    In the window on a scratch copy: *Add a spawn point* by a real `clickon` ("village has the
    spawn point harbour at tile 40, 30"), undone and redone; *Switch it off* for a plugin with
    api 99.0 ("future is switched off"). (The first try said "village has no free tile": every
    zone counted as taken; mended and run again.) Not run: *Take the library's version*'s
    install (the button's logic is tested).
  - Done so far: `manual` tests (Markdown cut into blocks and spans; all 21 chapters with
    their sections, every internal link leading somewhere; a search finds *Painted ground*
    by its title and lockpicking in the gameplay chapter; a topic's section, else the
    chapter's top), `the_manual_is_read_searched_and_its_links_followed`. In the window, F1
    (the script's `help topic`) from eight places: a map with the Terrain tool (*The Ground
    tool*), with Collision (*Collision*), a character (chapter 6), a script (chapter 8, at
    60 frames a second on the longest chapter), Publishing (14), the Library (11), an item
    (*Items* of chapter 5), a cut-scene (*A cut-scene* of chapter 7); a search for fishing
    opened *Fishing* in chapter 9.

- [x] Part 11: Old things leave — `feature/studio`

  **Goal.** Nothing remains that only older versions needed, in the code or in the UI.

  **Design.**
  - **Removed without asking** (the user's decision on older projects): the 16 px migration
    (`migrate.rs`), the tile converter (`convert_tiles.rs`, `old_tiles.rs`, `io::decode_tiles`,
    the v1 / v2 map readers and `EntityV1`), the 0.27 skill tree conversion (`srd_convert.rs`),
    the rust2d folder adoption (`legacy.rs`), the upgrade steps of definitions (`SpellDef::upgrade`,
    `ItemDef::upgrade`, rules versions below the current one, 0.27's status effects), the legacy
    `Appearance.body`, `PropDef.pieces`, the conversion of project folders on open, the fixtures of
    versions before 0.35 and their tests.
  - **Listed to the user before removal** (their rule of 2026-11-24 for tools): pictures held in
    the hand without a model, what is left of sprite-sheet figures and props, the top-down view,
    Meshy's 2D kinds. **Decided already (2026-11-28): the Tiled import and the Aseprite import
    are dropped** (they aren't in the new editor; `SheetDef.tags` stays).
  - **One conversion, 0.35 → 0.36,** run by the editor on open with a backup copy beside the
    project: everything this release reshapes (editor data, pack origins, whatever the parts
    above recorded under *Decided while building*). The game and the editor refuse older projects
    with a message that names 0.35. (Turned out: see Progress.)
  - **Save games** of 0.35 load where the fields allow it; it is not promised (**Breaking**).
  - **Fixture:** the example project as of the `v0.35.0-alpha.1` tag, for the conversion's test. (Turned out: see Progress.)

  **For the maintainer's word** (written 2026-11-28, STUDIO_PLAN.md task 13; nothing is
  removed until the maintainer says so). Counts are of `example_project` and the starter
  library on this branch.
  - **Pictures held in the hand without a model** (`ItemDef.held`, `PropDef.carry`: a
    `hands::HeldSprite` = a picture, its hold point and orientation mark; `hands.rs`, 273
    lines; `render/model.rs` draws them on quads at the hand bones and `paperdoll.rs` asks
    for them; the schema's forms show the fields). Used: 11 items of the example and 17 of
    the library have a held picture, **every one of them also its own 3D model**, which is
    what is drawn (the picture is only the fall-back for an item without a model); no prop
    has `carry`. A creator loses: an item without a 3D model shown in the hand as a flat
    picture (it would be held invisibly, as an empty hand); a carried prop as a picture.
  - **What is left of sprite-sheet figures and props**: `SheetKind`'s old kinds (`Body`,
    `Hair`, `Beard`, `Outfit`, `Armor`, `Held`) read as plain sprites; `Appearance.body` (a
    0.17 figure's id, read as the model named like it); `PropDef.pieces` (already on the list
    removed without asking); `PropDef.turns` (four pictures of a prop from four sides) and
    `PropDef.anim` (a prop's picture cycling through frames: a torch). Used: none of them,
    in either (0 old sheet kinds, 0 characters with `body`, 0 props with `turns`, `anim` or
    `pieces`). **Props drawn from a picture are not leftovers**: 103 of the example's 187
    props and 142 of the library's 231 are painted pictures (the isometric art); 73 / 75
    have a model, 11 / 14 are buildings. A creator loses: a prop that shows four drawn
    sides as it is turned, and an animated picture prop (a 3D model or a sheet's animation
    in an *Effect* does it instead).
  - **The top-down view**: the game is always isometric (`render/iso.rs`); top-down is only
    the map tab's *From above* switch (`ViewOpts.topdown`, `scene::Look::topdown`, and the
    `iso` flag passed through `Assets::draw_prop` / `prop_rect`). A creator loses: placing and
    painting seen straight from above (handy for exact rows and ground on large maps).
  - **Meshy's 2D kinds**: in the new editor these are *Icon* (an item's 32 x 32 icon),
    *Portrait* (a dialog portrait) and *Image* (a painted picture for *Show image*), turned
    into game art by `art/convert.rs` (`fit`, `keep_figure`, `place`, `shrink`): **all in
    use** (the example's item icons, portraits and the intro's pictures were made that way).
    0.35's 2D figure sheets (walk and attack grids) were not brought over; what remains of
    them is the Python pipeline `scripts/art/meshy/` (the 2D figures of 0.16 / 0.17). A
    creator loses, if the three kinds go: generated icons, portraits and pictures; if only
    the old pipeline goes: nothing in the editor.

  **Progress.** 2026-11-28: the maintainer answered the list above: "everything should be
  removed if it is not needed anymore, held items should be models to make the look
  consistent", and "the top-down view can be removed too if it's not needed for maps or minimap
  in the game. Creators should work with the isometric view for wysiwyg". Removed the same day:
  **pictures held in the hand** (`ItemDef.held`, `PropDef.carry`, `hands::HeldSprite`, the
  picture path of `hands.rs` (`held_with`, `HeldLayer`, `lay`, `Grip`), `render/model.rs`'s
  quads at the hand bones and `Assets::draw_held_sprite`; `hands::in_hands` says what is in which
  hand; an item without a 3D model is held but not shown; a carried prop is held, not drawn: it
  was only ever a picture) and the `held` blocks of the example's 11 and the library's 17 items
  (all have models; the `held` sheet is now used by nothing, kept as art); **what was left of
  sprite-sheet figures and props** (`Appearance.body`, `PropDef.pieces`, `PropDef.turns`,
  `PropDef.anim` with `FrameAnim`; the old `SheetKind` kinds were already read as `Sprite`;
  `Models::pose` and friends no longer take the sheets; the agent tool `edit_frames` lost its
  figure-grip leftovers); **the map tab's top-down view** (`ViewOpts.topdown`, `Look::topdown`,
  *From above*, `mapopt above`, the `iso` flag and the `time` of `Assets::draw_prop` /
  `prop_rect` / `draw_prop_shadow`; the game's map screen and minimap untouched); **the 0.16 /
  0.17 Meshy pipeline** (`scripts/art/meshy/`; its git-ignored `work/` folders, the maintainer's
  generated art, stay). Old files with these fields load (the fields are skipped: a test in
  `defs.rs`, the compat fixtures). The rest of the part (the conversions removed without asking,
  `convert_035.rs`) is still to do.

  2026-11-28 (second half): the removals without asking are done (commits `ffbcec7..c52d39b`).
  Gone: `legacy.rs` (nothing reads the `rust2d` folders any more), `migrate.rs` (the 16 px
  migration, `Bundle::rescale`, `io::save_tiles`), `convert_tiles.rs` and `old_tiles.rs` (the
  tile converter; map format versions 1 and 2 with `EntityV1` and `decode_tiles`;
  `StructureDef.tilesets` / `layers`; the conversion of old libraries and packages),
  `srd_convert.rs` (`refactor::srd_upgrade_db` / `_map`, `old_level_dc`, the lock and quality-step
  reprs) and the definitions' upgrade steps (`SpellDef::upgrade`, `SpellEffect`, `SpellDef.effect`,
  `ItemDef::upgrade`, 0.27's status effects in `ConditionSpec` / `ActiveCondition`, the old aliases
  of `Condition`). In their place `project::made_before_035(root)` / `refuse_before_035(root)` with
  `MADE_BEFORE_035` ("This project was made with a version before 0.35. Open and save it with
  R(ust)PG2D 0.35 first."): the game, the editor and the asset library refuse a project with
  `defs/tilesets.ron`, a tile size other than 32 (0 = not written counts as 32) or a rules version
  below 4; maps of format version 1 or 2 are refused when loaded; packages and libraries of tiles
  or 16 px art are refused when read. What it cannot detect: a project of 0.31 to 0.34 looks like a
  0.35 one and loads like one. **No 0.35 to 0.36 conversion was needed**, so there is no
  `convert_035.rs` and no version stamp: the example of v0.35.0-alpha.1 loads with nothing left
  out; what this release reshaped loads through serde defaults (`editor/meta.ron`,
  `LightSpec.offset`, `PropDef.picture_offset`) or is read and dropped (`held`, `carry`, `body`,
  `pieces`, `turns`, `anim`, `effect`). Project folders are still converted into project files on
  open (0.35's behaviour, kept). Fixtures (`crates/engine/tests/fixtures/`) are now 0.35's
  (`project-0.35.0/`, `maps/village-0.35.0.map`, `saves/save-0.35.0.ron` written by the 0.35 game)
  plus `project-0.27.0/project.ron` for the refusal test, `saves/minimal.ron` and
  `model_two_bones.glb`; the compat tests are `definitions_of_0_35_0_load`,
  `definitions_of_0_35_0_round_trip`, `map_of_0_35_0_loads`, `projects_before_0_35_are_refused`,
  `save_of_0_35_0_loads`, `minimal_save_loads_with_defaults`, `tile_maps_are_refused` and
  `only_32_px_packages_are_read`; `starter_history` keeps the fingerprints of versions it can no
  longer read; `scripts/ci/smoke.sh` loads the 0.35 save. **Left for a follow-up** (not on the
  list above): `SpellDef.mana` / `cooldown` / `skill`, `RaceDef` `max_hp` / `speed` / `defense` and
  `SkillSettings.max_mana` / `mana_regen` (values from before the SRD rules); `upgrade_states` /
  `upgrade_instance` and `OnUnlock::Open` (prop frame offsets turned into states); the deprecated
  script functions `apply_effect` and `skill()`; `SAVE_VERSION` below 2, the old inventory map
  reader and `migrate_equipment` in `state.rs`.

  2026-11-28 (third): the follow-up list. **Gone:** `SpellDef.mana` / `cooldown` / `skill` (read by
  nothing in play; all 0 / "" in the example, the library and the 0.35 fixture),
  `SkillSettings.max_mana` / `mana_regen`, and with them the whole dead mana pool (`npc_max_mana`
  was always 0): `CharacterDef.max_mana` / `mana_regen`, `Progression.mana_per_level`, the saves'
  `Companion.mana` (`WorldState.mana` stays, unread: the 0.35 save fixture has `mana: 20.0` and
  `save_of_0_35_0_loads` writes it again unchanged), the runtime's `Link.mana`, the companions' mana bar and
  the companion window's mana / spells lines (never shown), nine unused mana texts of the built-in
  languages; *Add mana* left the action templates (the variant stays, as `GiveSkillPoints` did).
  `upgrade_states` / `upgrade_prop_states` / `upgrade_instance` (no prop of the example, the
  library, the 0.35 fixture or a map has a frame offset or an `Open` lock; for 0.35 data the
  calls when placing did nothing); `OnUnlock::Open` stays in the enum and works as before;
  `state_of_offset` stays (saves from before named states). Old saves: the `version < 2` step of
  `adopt_world`, the `{item: count}` inventory reader, `equipped` with `migrate_equipment`
  (`saves/minimal.ron` loads by serde defaults alone and stays as it is). The Build tool's `iso`
  flag (`build_pick`, `take_wall`, `put_opening`, `take_opening`, `sight_hit`; `build::LIFT` and
  `pick_height` are public for the tests' isometric clicks). Stale comments of the macroquad era;
  `desktop.rs` recognises wgpu's and `gfx`'s "no graphics driver" (`graphics_failure`) in a panic
  and in `fatal`. The web game builds again (part 11's removals had left `#[cfg]` lines in front of
  `decor` and `model`) and links without `--allow-undefined` (checked: no `env` imports). **Gone on the maintainer's word (2026-11-29):** `RaceDef.max_hp` / `speed` / `defense` (the
  hero's speed is the race's `walk_ft`; toughness from ability increases, `hp_per_level` and
  traits; the `race=` status is `id(walkFEET,hp+-N/level,sizeN)`). 0.35's races load: the old
  fields are skipped, and an old speed in percent becomes `walk_ft` when the race has none
  (`races::adopt_old_speeds`, nearest 5 ft, logged `[defs]`); the extra HP and the defense are
  dropped. The example's and library's goblin (35 ft, Small, +2 DEX -2 CON, darkvision 60), orc
  (+2 STR +2 CON, darkvision 60) and troll (25 ft, +4 STR +4 CON, *Thick Hide* = AC 12 + DEX,
  darkvision 60; kept Medium: a Large hero squeezes in 2x2) carry it in SRD fields; the world's
  goblins, orcs and trolls fight with their stat blocks as before. The script functions `mana()`,
  `add_mana()`, `apply_effect()` and `skill()` (`script_api::REMOVED`: the script check reports a
  call as an error with its replacement, the game's error line too; nothing in the example, the
  library or plugins called them), `conditions::from_effect`, and `WorldState.mana` (the 0.35 save
  loads; its `mana` is dropped). Verify: autoplay with the hero as goblin / orc / troll / human
  (speed 35 / 30 / 25 / 30, the troll's AC 14), the creator with hill-dwarf / high-elf / human, a
  script calling `mana()` (the error with its hint), `check_script` on `skill()`.
  **A carried prop is drawn** (`hands::carried_model`, `render/model.rs` `carried_prop`): its own
  model upright in front of the chest, turned with the figure, at most `ARMFUL` (0.36) of the
  figure's height; a painted prop is carried, not shown. There is no carry animation: the arms
  keep swinging beside it.

  **Engine.** The removals above (no `convert_035.rs`: see Progress); a carried prop drawn as its
  model.

  **Verify.** Run on 2026-11-28: `cargo test --workspace` passes; `scripts/ci/smoke.sh` passes
  (13 checks); the game reaches the village of a scratch copy of the example and the editor opens
  it; a project with 0.27's `project.ron` is refused by the game (exit 1, the message), by the
  headless editor (exit 1) and by the editor in a window (the message as its status, on the home
  screen). Not tested: a release build, the Windows message box, the web game, a real old library
  or old pack opened in the running editor.
  The follow-up (2026-11-28, third): `cargo test --workspace` (689 tests; new or changed:
  `hands::tests::a_carried_prop_is_shown_by_its_model`, `defs::tests::prop_states_and_frame_offsets`,
  `inventory::tests::reads_saves`, `desktop::tests::graphics_failures_are_recognised`,
  `skills::tests::old_skill_settings_still_load`, `walls_rooms_houses_and_roofs_are_built_as_one_step_each`
  with isometric clicks, `the_line_of_sight_meets_the_nearest_face`; the compat tests untouched,
  the headless golden picture unchanged), clippy and `scripts/ci/smoke.sh` (13 checks) pass. In
  the game (a scratch copy of the example, the 0.35 save moved to the village square, `--dev`,
  `console carry("player", "crate")`): the crate's model in front of the chest standing and
  walking in four directions, behind the body when the hero faces away, gone after
  `stop_carrying`; `held=` names it. The web game builds (release, wasm32) without
  `--allow-undefined`; not run in a browser. Not tested: the Windows message box (no Windows
  build made), the Build tool clicked by hand in the editor's window.

- [x] Part 12: Tests, documentation, switch-over — `feature/studio`

  **Goal.** The new editor replaces the old one completely, and the rules for working on it are
  true again.

  **Design.**
  - **The parity table:** every feature of the 0.35 editor (its menus, the 126 editor script
    commands (counted 2026-11-30: 0.35's `run_script_cmd` had 270 top-level script words), the agent tools, the manual's editor chapters) with its place in the new editor or
    *removed* and why. Made when part 3 starts, kept in this item, ticked as parts land. The
    branch merges when no row is open.
  - **The editor script** runs commands from the registry and can click: controls are found by
    their label through the accessibility tree, in the live program. `status` keeps the fields
    the smoke run and `17-testing.md` use.
  - **UI tests:** `egui_kittest` over the whole program, with snapshot pictures of the main
    screens. The patched-egui workaround of CLAUDE.md is gone.
  - **Agent server:** the 0.35 catalogue plus tools for packs and sources; `13-ai-agents.md`.
  - **CI and packages:** the apt lines (Vulkan for the Xvfb runs), `smoke.sh`, the web build, the
    release builds, `xtask dist`, Dependabot's ignore list (the egui pins are gone; egui's crates
    move together as a group).
  - **Documentation:** the manual's editor chapters rewritten and every editor screenshot taken
    again; `architecture.md`; CLAUDE.md's workspace map, coding guide and verification sections;
    AGENTS.md; the README; the CHANGELOG with its **Breaking** lines.
  - **The merge:** the draft pull request is made ready and merged; 0.36.0 is cut when the user
    asks. (2026-11-30, the maintainer: when this part is done the branch merges and 0.36.0 is
    released as an alpha, `0.36.0-alpha.1`, like 0.33 to 0.35.)

  **The task list `STUDIO_PLAN.md`** (written 2026-11-28 for agents that took one task a
  session: fourteen tasks, one for each row that was open below) was finished and removed on
  2026-11-29; its recipes went into CLAUDE.md (*Adding something to the editor*). Mentions of
  "STUDIO_PLAN.md task N" in the parts' notes mean that list (in git history).

  **Progress.** **The first run of every platform job** (2026-11-28, manual CI run 46186386109 on
  `46b13a5`): the release builds for Linux, Windows, both macOS architectures and the web, the
  Packages job with its smoke tests, the macOS job and the signed macOS app passed. The Windows
  test job failed on one test (a plugin's kept-aside place was said with backslashes there):
  mended; cargo stops at the first failing test binary, so what would have run after it on
  Windows was not known until the next run. The two later manual runs (the last, 46201646545 on
  2026-11-29) passed every job: Windows build and tests, macOS both architectures, web,
  Packages and the macOS app. **Agent tools for packs and sources** (2026-11-28; `editor-core/src/mcp/
  exec_packs.rs` over `packs.rs`, the reach of the `packs.*` commands): `pack_list` (installed
  packs, the sources with what each offers; `read_sources: false` fetches nothing), `pack_look`
  (a file or a source's pack: manifest, needs, what it holds and runs, new / same / differing
  assets, an update's plan), `pack_install` (`same: keep|replace|copy`), `pack_share`,
  `pack_source_add` / `pack_source_remove`, `pack_to_project` (an installed pack's assets, all or
  named, into the project with their origin); `13-ai-agents.md` lists them. Tests
  `packs::tests::the_agent_tools_share_look_install_and_take_a_pack_into_a_project`,
  `docs_list_every_tool`; `mcp_smoke` shares the scratch project's chest and potion into
  `shared-pack` beside the scratch library, looks at the file, installs it, lists it, adds and
  removes the folder as a source (`scripts/ci/smoke.sh` passed whole, 78 tools).
  **CI and packages** (2026-11-28): the release builds, `xtask dist` (one
  constant `EDITOR` = `rustpg2d-studio` until the switch-over), the AppImage / Flatpak / Windows
  zip / macOS app and their smoke tests ship the new editor. The Packages job checks the home
  screen, a map opened in the bundled example, the starter library read as a pack, and the agent
  server without a window; `smoke.sh` the editor in a window opening `village` and writing the
  project file. The Packages apt line moved to Vulkan (lavapipe) with `RUSTPG2D_ALLOW_SOFTWARE=1`.
  Dependabot: egui's crates are one group; wgpu, winit and glow stay at egui-wgpu's versions. Run
  locally: smoke.sh, xtask dist, the AppImage and the Flatpak. The Windows and macOS builds of
  the studio ran in manual CI runs (see the first run below; the last, 46201646545 on
  2026-11-29, passed every job); the Release workflow itself has not run. Found on the way, **mended 2026-11-28**: started without an argument outside the
  repository the editor opened `example_project` of the current folder (the Windows zip's
  example would have been converted in place): now only repository mode opens the checkout's
  example (`repo_mode::project_to_open`), else the home screen; the Windows build gets
  `windows_subsystem`, `desktop::startup` (the console it was started from, a panic's message
  box) and `desktop::fatal`; the window has the emblem as its icon; the script word `project
  example` opens the bundled example's copy. The agent server's name stays `rustpg2d-editor`
  (agents' set-ups and the CI know it) and its version was already the workspace's
  (`CARGO_PKG_VERSION`; a test pins it). **`architecture.md`** (2026-11-28) describes this
  branch. Found by it, **mended 2026-11-28**: *Own window* of the Play tab checks the runner's
  engine build (`export::runner_check`, shared with `play_test`, which warns) and refuses a
  runner of another engine; the agent tool `screenshot_editor` answers with the window's
  picture (taken with the next frame; without a window it says so). A carried prop (*Carry prop*),
  not drawn since held pictures left, is drawn as its model again (part 11, 2026-11-28). **The parity table, first written 2026-11-28** from the 0.35 editor's menus
  and its script commands (each command is a feature the tests reached). *there* = in the new
  editor; *partly* = what is missing is named; *open* = not there yet; *decide* = leaves only
  with the maintainer's word (part 11). Rows are ticked here as they close.

  | 0.35 | In the new editor | State |
  |---|---|---|
  | **Projects**: new (wizard), open file / folder, close, recent, the example copy, project files packed | Home screen, `project …`; the wizard's choices (hero's sex, creator, map size) asked by *A new game* (2026-11-29) and settings pages later | there |
  | Save all, undo / redo (maps and Database apart) | `file.save_all`, one History | there |
  | Unsaved changes asked about (save / discard / stay) when the editor or a project closes | *There are changes that aren't saved* when the window closes, the project is closed, another is opened or made (2026-11-28) | there |
  | Files changed on disk by another program: reload or keep (`watchanswer`) | read again when nothing unsaved is in the way, else a bar asks (*Take the files' version* / *Keep mine*); `watch`. (It did nothing for a map that was open: fixed, 2026-11-28) | there |
  | **Map**: new map, resize | *New…* › Map, the Inspector's *Size* (2026-11-28) | there |
  | Open, save, fit, rename a map; several maps | tabs, World view | there |
  | Tools: select / multi-select / move / duplicate / delete, ground, collision, zones, transitions drawn and linked, place (characters, props, items, decorations, scatter, structures), build | Select, Terrain, Collision, Zones, Place, Build | there |
  | A region of tiles copied / cut / pasted with its ground | Alt+drag selects a region; Ctrl+C / X / V with its ground, one step (2026-11-28) | there |
  | Structures: captured, placed, edited as a map of their own | *Save as structure*, Place, the structure's tab | there |
  | Schedules and patrol routes edited on the map | Inspector + dragged on the map | there |
  | View: grid, collision, zones, lighting at an hour, weather, parallax | the map's bar; parallax layers in its *Layers* menu, `mapopt parallax` (2026-11-30) | there |
  | View: top-down | — | removed (the maintainer, 2026-11-28): maps are edited in the game's isometric view |
  | View: minimap | — | removed (the maintainer, 2026-11-28): the World view shows every map |
  | **Database**: 25 tabs, search, item categories, table, sort, bulk change, undo | Project browser, kind tabs, forms from the schema; the table's bulk change by value, number, percent or formula of x as one step (2026-11-28) | there |
  | Project settings (one long form) | the *Game* pages | there |
  | *Browse…* in a form: a sheet's picture, a sound's file, a material's texture, a font's file and its licence copied in | *Browse…* beside every field that names a file (`schema::FILES`); *New…* from a file also for ground (a picture) and fonts (2026-11-28) | there |
  | Languages: translation template exported, play-test in a language | *Translations* on the Languages page: languages with how far each is, a language added, its table (every text, its translation typed beside it), *Play in it* (2026-11-28) | there |
  | Plugins window: add from a file or the library, on / off, order, parameters, export, to the library, remove | *Plugins* on the *Scripts & plugins* page: each with what it is, on / off, order, its parameters by name with the control that fits, *Remove* (its files kept aside), added from the library or a plugin file; out of the project they go as part of a pack (*Share…*) (2026-11-28) | there |
  | Clean up unused files (definitions nothing uses, stray files; a backup first; offered on close) | *Assets › Clean up unused files* (`assets.cleanup`): the list to tick, a copy beside the project, what is kept remembered (2026-11-28); offered when the project is left: quitting, closing, opening or making another (2026-11-28) | there |
  | **Events**: trigger editors | the event sheet | there |
  | Events graph (a map's triggers, scripts and maps as a graph) | *Events graph* in a map's bar: its own tab, a click leads where the thing is edited (2026-11-28). **Decided (2026-11-30):** the graph is for reading and going to; events are edited in the event sheet a click leads to (0.35's pencil inside the graph isn't built: part 7's design promised a graph to read, not to edit) | there |
  | Quest designer: summary (giver, follow-up, steps, rewards), giver / offer / steps / objects / rewards, + Step | the quest told in words over a quest's form, with links, problems and the step buttons (2026-11-28) | there |
  | Scripts: editor with completion, check, API help | script tabs | there |
  | Scripts: find | Ctrl+F in a script's tab, *In all scripts* (2026-11-28; 0.35 had no find) | there |
  | Visual scripts | the canvas in their tab | there |
  | Cut-scene timeline, scrubbed on the map, played from here | the timeline in their tab | there |
  | Animation editor (cels, emitters, flashes and sounds on a time line, played) | the stage and its strip of time over the form (2026-11-28); its sounds played at their marks while it plays (2026-11-30) | there |
  | Flags and variables | the *Flags and variables* page (new) | there |
  | **Art**: pixel editor (frames, tools, nudge, replace colours, seamless) | under a sheet's picture, a material's tab; frames added and duplicated, a rectangle selected (2026-11-28) | there (2026-11-28) |
  | Sounds played | the sound's tab | there |
  | 3D models: import, animations' clips, rig templates, check | model workshop; more clip files and clips taken from another model, a rig template's joints moved by numbers (2026-11-28) | there (2026-11-28) |
  | An item's 3D model: imported, its hold point and front set, shown in the hand, its icon rendered | the item workshop at the top of an item's tab (2026-11-28): the hero holding it, standing, walking, striking; *From a file…*, *Find where it is held*, *Other end*, *Turn the handle*, *Turn the front*, how it is held, its length, where along it the hand is, *Render its icon* | there |
  | Character editor: model, pieces, colours, equipment, random colours, new from a model / a file / Meshy | character workshop, *New…*, Generate art; *Start from…* another character of the project (2026-11-28) or of the asset library (2026-11-29) | there |
  | A prop's pictures rendered from its 3D model (0.35's script word `propictures`) | when a model is given and a building changes, as before; *Render its pictures* in the prop workshop, the command `assets.render_prop` (2026-11-30) | there |
  | Props: pictures, states, hitbox, light, building shape | prop workshop + form; a building's measures and openings by numbers in the form, *Add a door* / *Add a window* / *Add a chimney* in the workshop (2026-11-28) | there (2026-11-28) |
  | Generate art (Meshy), its settings and budget | the Generate art page | there |
  | Import… Tiled maps, Aseprite sheets | — | removed (the maintainer, 2026-11-28); their code leaves with the old editor (part 11), their sections with the manual's rewrite |
  | **Library**: browse, add to project, send to library (with its script functions), its own window | Library tab; *Send to library*; no second process | there |
  | Asset packages, plugin files, the starter library file; update asset library; starter download | packs (one format, sources, updates asset by asset) | there |
  | **Play**: here / from start / title screen, in a language, with a test setup | Play tab, own window; the language on the Languages page; the setup made by playing or in its form (*Test setup…*, 2026-11-28) | there |
  | Hot reload and the developer console in a play-test | the Play tab's game runs as a developer's (F4 opens its console; seen 2026-11-28); *Console* and *Script errors* as panels of the Play tab, an error leading to its script (2026-11-29) | there |
  | **Export**: Linux, Windows, macOS, web, zip, data pack, AppImage, Flatpak, the game's icon | Publishing page | there |
  | **Other**: quick search, find usages, problems | Go to anything, *Used by*, Problems with fixes | there |
  | AI agent server window | the *AI agents* page; `--headless` | there |
  | Editor settings | on the pages they belong to (art, agents, packs) | there |
  | Developer tools kept in the old crate: the SRD import (`srd_import`), the starter's history tool, UI tests, `mcp_smoke` | the editor-core's examples `srd_import` and `starter_history` with their tests (2026-11-28); `mcp_smoke` is the studio's | there |

  **Engine.** None.

  **The manual's rewrite** (STUDIO_PLAN.md task 14, a chapter at a time, in the plan's order):
  - Chapter 2, *The editor* (2026-11-28): the window as it is now (tabs that are arranged,
    the menus made from the commands, the command palette, the Project browser's groups, the
    Overview, Problems and History, F1), a map's tab (its tools and keys, the Outliner and
    Inspector, Alt+drag for a region), the window's keys, one history and the question on
    leaving, Go to anything, *Used by*, the Problems tab with its fixes, the Play tab and its
    bar, another project from the Overview, the clean-up as it works now (offered on leaving),
    the bar for files changed on disk. 0.35's that the new editor doesn't have, left out:
    the mode tabs and the ribbon, the minimap, Ctrl+M (go to a map), Ctrl+PgUp / PgDn
    (previous / next map), the status bar's tile, zoom and map size (the map tab shows the
    tile under the pointer in its corner), the Problems window's filter by severity and area,
    the *Repository* badge, play-tests from the selected spawn point.
  - The other chapters (2026-11-28): 1, 3 to 7, 10 to 14, 18 and 20 rewritten where they name
    the editor; 8, 9, 15, 16, 17 and 19 checked (their *Database › …* places now the settings
    pages and the definitions' forms; old projects converted by 0.35). Chapter 5 is now
    *Definitions* (its file and anchors kept); the Tiled and Aseprite sections are gone. What
    0.35 had and the new editor hasn't, so the manual no longer describes it: of maps, the map
    dropdown, Ctrl+M and Ctrl+PgUp / PgDn, the decorations' *Erase* brush (scenery is selected
    and deleted), the Build tool's own *Save as structure*, a structure's *Done* / *Cancel* bar
    (its tab is the structure), *Add from library…* in the palettes, a switch for parallax
    layers (there since 2026-11-30); of objects, the palette's *Recent* row and [ ] stepping, *Place more like this*,
    *Go to <map>* on a portal, a Transition tool of its own (drawn with Zones); of definitions,
    a sprite chooser that drags over cells, *Edit
    art* and *+ New blank icon*, the UI skin's preview, the title screen's sketch and *Play title
    screen* (F5 does it), the material's *Preview next to* / *Swap*, *Draw a new one* and *Size*,
    the factions' *Members* list, the item preview held by any model and its *Numbers*; of
    characters, joints of a rig template dragged by hand, *Customize this one…* (the Inspector's
    fields instead), schedule stops added by clicking the map; of scripts, *Save & check*, *+
    Cutscene* and *Play as cutscene* for a function, the *Play cutscene* action's *Preview*; of
    the pixel editor, the *Select frame* tool, the frame grid, the live preview of a row, *Paste
    mirrored*; of the library, its own window (open its folder as a project instead) and the
    *Script functions* dialog; of plugins, *Export…* as `.r2dplugin` and *Send to library*
    (packs carry them); of languages, the editor drawing CJK with the project's fonts. The
    install table of chapter 1 still names 0.35's downloads (`rustpg2d-editor`): it changes with
    the new editor's packaging (this part).

  **Content checks** (2026-11-28): the three content checks (`starter_library_is_consistent`,
  `starter_library_has_every_example_asset`, `the_figure_kit_is_built_and_applied`) run again, as
  `crates/editor-core/tests/content.rs`; they read the checkout's starter folder, never an
  installed pack. All three passed at once: the example and the library agree (the coin's
  difference is its `count_coins` story trigger, which the test allows). `starter_history` no
  longer looks for the pre-0.11 `starter.r2dpack`; the README, manual chapter 1, the pull
  request template and `mcp_smoke`'s header name `rustpg2d-studio`.

  **The switch-over** (2026-11-28): the starter library and its history moved out of the old
  editor's folder to `assets/` at the repository's root (`assets/starter_library/`,
  `assets/starter_history.ron`, by `git mv`, unchanged); every reader followed (editor-core's
  `starter.rs`, `repo_mode.rs`, the content tests and examples, the engine's tests, `xtask dist`,
  the figure kit's `creatures.py`, `.gitignore`), and `starter_history` reads the old folder too
  for commits before the move (its run changed nothing). The 0.35 editor, `crates/editor`, was
  deleted (99 files, 61 210 lines; its code stays in git history at tag `v0.35.0-alpha.1`) with
  `exclude` in `Cargo.toml`. The new editor took the old one's name: package and binary
  `rustpg2d-editor` (folder `crates/studio`; the window's title and `RUSTPG2D_STUDIO_SCRIPT`
  stay), the window's app id / X11 class is `rustpg2d-editor` like the AppImage's desktop entry,
  and `xtask dist`, the workflows, the Packages action, `smoke.sh`, the README, the manual and the
  notes follow. CLAUDE.md describes one editor (*The editor*; the 0.35 script commands, the
  Asset Library window and the patched-egui workaround are gone), AGENTS.md, STUDIO_PLAN.md and
  `architecture.md` too; chapter 1's install table names the right download now. All of it:
  1 037 files changed, about 330 insertions and 61 551 deletions (most of them the deletion; the move is
  892 renames).
  **2026-11-28:** the editor script finds controls by their label through the accessibility
  tree, in the live program: `clickon LABEL… [#K] [ctrl|right]`, `hoveron`, `where LABEL…`,
  `labels [TEXT]` (`studio/src/labels.rs`). A scripted run switches egui's AccessKit tree on and
  an egui plugin (`output_hook`) keeps each frame's named nodes; their places come from egui's
  record of the widgets (`read_response`: clipped to what shows, a canvas's places turned into
  the window's, so the events graph's cards are found where they are drawn). Exact name first,
  else the one whose name starts with it; of a field and its row's label the field, of a greyed
  out control and another the other; several: refused with their places, `#K` picks one.
  `scripts/studio/manual-shots/headc.txt` (the head of 13 of them) and `dbtable.txt` click by
  label, with the same pictures (`dbtable` now has the three rows chosen it meant to; the old
  coordinates chose one); `testsetup.txt`'s click on the map has no label and stays. Found on
  the way: `manual-shots/run.sh` looked for the repository one folder too high. Test
  `labels::tests::a_control_is_found_by_its_name_exactly_then_by_its_start_then_by_number`; in
  the window `clickon Terrain` on a map tab gave `[mapview] … tool=terrain`, `clickon Check the
  project` ran the check (*0 error(s), 0 warning(s)*). The desktop entries of the AppImage and
  the Flatpak (and of exported games) name the window's class, `StartupWMClass=` the command
  (`rustpg2d-editor`; a game's window takes its executable's name), so a Flatpak's window
  groups with its entry (`packaging`'s `desktop_and_metainfo`, xtask's
  `the_packages_name_the_editor`).

  **2026-11-29 (what the parts' open items brought to this part):**
  - **Tests:** `crates/editor-core/tests/every_command.rs` (every command applied, undone and
    saved, byte for byte: part 2), `mcp/coverage.rs` (the agent tools against the command
    registry), `every_kind_keeps_a_changed_field_through_saving_and_nothing_else_changes`
    (`tests/workspace.rs`), `reference_chapter_is_the_schema`, `compat.rs`
    `shared_files_of_0_35_0_are_read_as_packs` with 0.35's asset package, plugin file and
    starter library file in `crates/engine/tests/fixtures/packs/` (written by `make_packs.py` in
    0.35's formats), and two pictures compared on a graphics device:
    `crates/studio/tests/golden/map_house.png` (the map canvas) and the dialog box of
    `dialogpreview::tests`. The integration's full run: 853 tests passed (studio 153, editor-core
    203 + 3 + 2 + 19, engine 449 + 7 + 1 + 1, gfx 2, packaging 5, xtask 6, doc tests 2), clippy
    clean, `scripts/ci/smoke.sh` 13 of 13.
  - **Tests never reach the real per-user folders:** `rustpg2d_engine::paths::under_test()` gives
    a cargo test binary (a program in a `deps` folder) a home of its own under the temp folder
    (`rustpg2d-under-test-<pid>`), and the per-user folders ignore `HOME`, `XDG_*`, `APPDATA`
    and the like there (the `RUSTPG2D_*` scratch variables a test sets still count). Scripted runs of the built binaries are not test binaries: they still need the scratch
    variables.
  - **The manual's field reference:** `Documentation/manual/21-field-reference.md` is made from
    the field schema (part 4) and listed in the manual's index; chapters 1 to 8, 10 to 15, 18 and
    20 describe the parts' new features.
  - **CI and packages for `.r2dpack`:** `ci.yml` and `release.yml` upload
    `dist/rustpg2d-starter-library-*.r2dpack`; the release's check, `SHA256SUMS` and `gh release
    create` name it; the Packages action checks the file holds `pack.ron` and reads it with
    `packs file …; packs wait`. The Packages action with these changes passed in manual CI run
    46315036122 on `ddfadbd` (every platform job); the Release workflow has not run yet.
  - **The test window keeps the keyboard:** a window a script drives reports itself focused and
    ignores the system's `WindowFocused(false)` (`studio/src/main.rs`), so the map view's Ctrl+C /
    Ctrl+V and a field being typed into work in scripted runs whatever window has the system's
    focus.

  **Mended in the second round (2026-11-29).** The list of misbehaviours found by the
  integration run is done; each is recorded in its part (4: library pictures in pickers, narrow
  forms; 6: things gone to centred, drop zones, assets dropped in torn-off windows; 7: a script's
  line marked, the *Run* window centred, script tabs following writes, *Try it* in a definition's
  tab; 8: the character's cards, beds, `defs.make … file:`, `map.resize` on a structure). Of this
  part's own:
  - **What a load left out is said** (`Workspace.notices`: definition entries or map objects
    that couldn't be read, lost when the file is saved again after its backup): a warning bar under
    the menus, each with *Dismiss*; the status line adds `notices=N` (test
    `shell::ui_tests::what_a_load_left_out_is_said_until_dismissed`; in the window a broken entry
    of `items.ron`, then *Dismiss*; not checked: a map with an unreadable object).
  - **A tab let go over another window joins the group under the pointer** (`windows::put_at`:
    egui_dock had already made it a floating window of its own in that frame; test
    `a_tab_put_where_it_was_let_go_joins_the_group_there`); the script word `windows places`
    prints each window's place on the screen, so a script's `drag` from the main window can end
    over a torn-off one (in the window: the World tab dragged onto a torn-off window,
    `windows=[1:names,world]`).
  - **The web game's automated runs roll the same dice:** on wasm32 `srd/dice.rs` starts at seed 1
    when the page's address begins with `?autoplay=` (two web runs and the desktop all rolled
    `religion:13/12:ok`; `seed 2` gave 19 on both; one roll compared: the web game can't start on
    a map).
  - **An autoplay press at the start is no longer lost:** the game binary's autoplay holds
    `press`, `pad`, `click`, `rclick`, `clickenemy` and `talkto` while the screen fades
    (`Game::fading()`: the 0.25 s fade-in froze the world while the first, slow frames passed), at
    most a second of game time (test `a_press_waits_for_the_fade`; `press e`, `wait 0.1; press e`,
    `wait 0.3; press e` beside a bed all open the sleep question now; an `rclick` at the start not
    run again).
  - **Clippy for the web game is clean again** (`audio.rs`' `mut` allowed on wasm32 only,
    `render/shared.rs`' `forgotten` native only): the required CI job's `cargo clippy --locked
    --target wasm32-unknown-unknown -p rustpg2d-game -- -D warnings` passes. **`model_sheet` says
    what is missing** without a graphics device, and that `RUSTPG2D_ALLOW_SOFTWARE=1` lets it
    render on llvmpipe or lavapipe. **The unused held-items sheet** (`sprites/held.png`, sheet
    `held`) left the example and the starter library (`starter_history` written again).
  - The gates of the three merged branches: build, clippy and every test passed (855 tests in
    the engine fixes' run), `scripts/ci/smoke.sh` 13 of 13.

  **2026-11-30 (Documentation: the pictures):** every picture in `Documentation/images` was looked
  at; all 40 are used (README, manual), none was removed. The 18 editor pictures of 2026-11-28
  stayed. **Taken again in the isometric view** (they showed the top-down game of before 0.35),
  under their names: the banner and the 21 game pictures (title, dialog, the creator's class,
  ability scores, spells and store, character window, sheet, short rest, spellbook, level-up,
  conditions, fishing, a fight, class actions, a spell's area, the map screen, night, the shop
  twice, crafting). They are scripted like the editor's: `scripts/studio/manual-shots/game.sh
  SCRATCH NAME…` runs the game binary with the autoplay script `game/NAME.txt` on a copy of the
  example with fixed frames and seeded dice; most start from a save made in play by the
  `game/make-*.txt` scripts (a fighter, a cleric, a wizard, a barbarian, a rogue, through the
  creator and the console: `fighter.ron`…) with `#set` lines that move it (map, place, hour, hit
  points). The banner is the market square without the HUD with the title panel over it (as
  before: drawn by a script with the monogram font, 1280 x 400). **New** (the tools the manual
  describes without a picture): `editor-home` (*The home screen*), `editor-library` (*Taking
  assets into a project*, the starter library installed as a pack: `library_install.txt`),
  `editor-play` (*Play-testing*: the game with a test setup and the State panel),
  `editor-prefs` (*Preferences*), `editor-prop` (*Props*: a building in the workshop),
  `editor-model` (06, the model workshop: the wolf on the four-legs rig), `editor-sound`
  (*Sounds*: a loop on the waveform), `editor-spell` (*Spells*: Fireball's area) and `editor-quest`
  (*Quests*); `run.sh` takes `LIB=`, `HOMEDIR=` and `PROJECT=` for the pictures that show
  folders (`home.txt` says how). The events graph, visual scripts, timeline, World view,
  Publishing, Help, item, character and pixel editor pictures were there. Found while taking
  them: the Library tab and the home screen's *Worked on lately* show full paths (the home
  screen's *Kept in* writes `~`), and a game window's `shot` keeps the frame's alpha (the shop and
  crafting windows' shots are see-through where the dimmed backdrop is: flattened when
  converted).

  **Still open (2026-11-29):** the test
  `findsetting::ui_tests::a_setting_is_found_from_any_page_and_its_field_marked` failed once in a
  full parallel run and passed alone and in two more full runs (mended in `07451b9`: the found
  field's mark ran out while a slow machine drew the test's frames; not shared state). (`smoke.sh` now sets the XDG folders as well as `HOME`.) Questions for the maintainer: whether the Build tool should refuse a house
  standing over water (part 6: it doesn't), and whether a cone aimed diagonally should hit what a straight one
  does (the engine's `Area::tiles` gave a diagonal 15 ft cone 8 tiles in a ragged shape, a
  straight one 11: part 4). Both answered on 2026-11-30 (below).

  **A game built by an agent (2026-11-30).** Progress: `crates/studio/examples/mcp_build.rs`
  does an agent's whole job through the agent server and is a check of the smoke run: it makes
  an empty project (`files::create_project`, what `project empty` makes), a scratch library
  (filled with the starter as a new library is: a build from source takes
  `assets/starter_library`) and home, starts `rustpg2d-editor --headless` on them itself, and
  builds *Lantern Glen* with the tools alone: library materials, scatter sets, the hero and the
  elder's look (`library_add`), structures and the chest's models from the starter pack
  (`pack_to_project`); the empty project's `start` map renamed, resized and filled as the glen,
  its road and meadows painted, a cottage and a pond placed, woods scattered; a second map, the
  grove, with a camp, joined by `link_maps`; an item, a prop with states (a chest that opens and
  gives the key), a character (Warden Elm) whose placed entity has a dialog with a choice that
  starts a two-step quest (the key, then the grove), a script (`write_script`, `check_script`)
  run by the grove's *Map enter*; German (`translation_template`, `write_translation`); then
  `problems` without errors, a picture of each map and `play_test`: the hero talks, takes the
  quest, opens the chest, crosses into the grove, the quest is done with its 50 XP, all read
  from the `status` lines; a second run in German. About 40 s here; the play-tests' games run
  with `RUSTPG2D_FIXED_STEP` so a slow software renderer walks as far in a `wait`. Found and
  **mended**: `link_maps` lost the transition on a map the editor held open behind the one in
  front (its next save wrote over the disk's copy: now it changes the open map, a step of its
  own; `mcp_load_map` reads open maps too; test
  `mcp::exec_maps::tests::linking_reaches_a_map_open_behind_the_one_in_front`); `play_test` cut
  every line at 600 characters, and a `status` line has the map, quests, inventory and flags at
  its end, after about 2,000: an agent could not judge any play-test (now `[autoplay]` lines are
  kept whole, the newest lines within the reply's bound; test
  `mcp::play::tests::status_lines_reach_the_agent_whole`); the autoplay's `talkto` took one word
  of a name (`talkto Warden Elm` now); `set_project_config` didn't name `srd`, which the project
  check asks for as soon as library characters bring SRD content; `place_objects` sent agents to
  `add_entity`, which doesn't exist; the project check's messages named the 0.35 editor's
  *Database* tabs. Decided: the check builds on the empty project's `start` map (renamed) because
  no tool, and no command of the editor, deletes a map; the example starts its own editor (so it
  owns every scratch folder) and shares its client helpers with `mcp_smoke` in
  `examples/common/mod.rs`; the dialog is the warden's placed entity's triggers, not the quest's
  offer, so Say and Choice are the event sheet's own actions. Left as findings: **no tool makes
  a project** (an agent needs the person, or the script word `project empty`, first) and **no
  tool or command deletes a map** (both came on 2026-11-30: `create_project`, `map.delete_map` /
  `delete_map`, below); the library's assets bring no translations (the starter
  library has none), so a translated game keeps warnings for them.

  **Still open in this part after the switch-over:** the merge itself (the draft pull request
  #356 made ready, at the maintainer's word); the Release workflow has not run in CI yet (the
  first release pull request, now with the `.r2dpack`); the Windows and macOS builds have, in
  manual runs, the last (46315036122 on `ddfadbd`) with the `.r2dpack` changes and every platform
  job passing. The Design's snapshot pictures of the main screens are done (2026-11-30, below).
  (The agent server's tools for packs and sources came on 2026-11-28.)

  **2026-11-30: snapshot pictures of the main screens** (the Design's *UI tests* line).
  - **Progress.** `crates/studio/src/snapshots.rs` draws the window's own `Shell::ui` in an
    `egui_kittest` harness (1280 x 800 points at scale 1) on a scratch copy of the example and
    compares eleven screens with `crates/studio/tests/golden/screen_*.png`: the home screen,
    the Overview dark and light, an item's tab (the item workshop's hero holding the iron sword,
    the form), the items as cards, the Rules page, the Library tab over a library of four assets
    made in the test, the Problems panel after a check and the History panel after two steps (as
    the standard layout has them, below the documents), `main.rhai`'s tab, the house's map tab
    with a chest selected (tools, the engine's canvas, Outliner, Inspector). `golden.rs` is the
    one comparison for them and `map_house.png` (a channel tolerance, a share of differing
    pixels, `[golden]` lines with what was measured, `NAME.new.png` + `NAME.diff.png` beside the
    kept one on a failure, git-ignored, `RUSTPG2D_BLESS=1`). The Play tab's bar and State panel
    became `play::Bar` and `play::StatePanel` and have `ui_tests` without a GPU (buttons by name,
    their states, what they ask of the window; the State panel over a `WorldState`: counts,
    search, a flag set and cleared, an item given, *Keep as the test setup*, *Forget it*).
    `editor-core/tests/workspace.rs` opens 0.35's fixtures (`project.ron`, `defs/`, the village)
    as a whole project: nothing left out, the village open, the check (it finds only what the
    fixtures lack: the other maps, the scripts, the plugins' folders, `lang/de.ron`, a font's
    licence file, and the quest worries these cause), saved whole and read back equal.
  - **Decided while building.** `egui_kittest`'s `wgpu` feature, not `snapshot`: the pictures are
    rendered by its `WgpuTestRenderer` but on the device `gfx` draws with (`gfx::gpu::headless_parts`
    gives instance, adapter, device and queue; a `RenderState` with a fresh `Renderer` each
    harness), so the engine's canvas, figures and asset pictures appear as in the window; the
    `snapshot` feature would have brought `dify`, `open` and `tempfile` and `UPDATE_SNAPSHOTS`
    beside `RUSTPG2D_BLESS`, and no crate came in (`Cargo.lock` gains only edges). The harness
    wraps each frame in `gfx::begin_frame` / `end_frame` as `Studio::ui` does (without it the item
    workshop's figure was not drawn) with gfx's clock on a fixed step. What changes from run to run
    is kept out: paths through `shell::said_path` with places a test names (`name_place`: the
    project's location on the Overview, the library's on the Library tab, the home screen's
    *Kept in*), fps said as 60, the home screen's two lines naming the editor's version covered
    by a magenta mask (a release would otherwise change the picture). Tolerances from
    measurement: the editor's own screens 16 per channel / 0.05 % of pixels, screens with the
    engine's drawing 24 / 1.5 %.
  - **Verify.** On this machine (NVIDIA RTX 4060, Vulkan) the pictures came back byte for byte in
    two runs. On lavapipe (the test binary in containers: Arch's Mesa with LLVM 23, and Ubuntu
    22.04's `mesa-vulkan-drivers` with LLVM 15, CI's own) the same numbers in both: 0 % of the
    editor's own screens off by more than 16, `screen_items` 0.71 % off by more than 24 (the
    nearest-filtered item icons' edges, seen in its diff picture), `screen_map` 0 %,
    `screen_item` 0.005 %, `screen_library` 0.007 %, `map_house` 0.006 %. CI's test step already
    sets `RUSTPG2D_GPU_TESTS=1` and `RUSTPG2D_ALLOW_SOFTWARE=1` with `mesa-vulkan-drivers`: no
    change to the workflow. Not run: Windows (DX12) and macOS (Metal) with a graphics card (the
    pictures may differ more there; their CI jobs have no adapter that may draw and skip);
    `RUSTPG2D_FOLDER_PROJECTS=1` in the test's environment changes the home screen's *Kept in*.

  **The switch-over (2026-11-30).** Every design bullet of this part is built: no row of the
  parity table is open, the editor script clicks by label, eleven main screens are compared with
  kept pictures, the agent server has 0.35's catalogue and more (and a game built through it from
  an empty project is part of the smoke run), CI and the packages ship the new editor, the
  manual's chapters and every picture show the program as it is. The maintainer tested the editor
  by hand ("it looks okay") and asked for the merge and for 0.36.0 as an alpha: the pull request
  #356 is merged into `master`, then `release/0.36.0-alpha.1` is cut. CLAUDE.md's and AGENTS.md's
  paragraphs about the long-lived branch became history. What the testing by hand turned up
  beyond this is *0.36.1 — Finishing touches*.

  **The last round (2026-11-30).** The maintainer answered the open questions and approved the
  engine changes named here (2026-11-30, "fix the cones"):
  - **Cones and lines have no gaps in any direction** (engine, `skills.rs`): a cone is the tiles
    its shape (a trapezoid from the caster's middle, a tile wide there and widening by as much as
    it goes) covers most, as many as the same cone straight ahead covers by its tiles' middles
    (`straight_cone_count`), more only where tiles tie, so it stays symmetrical; the coverage is
    exact (the shape clipped to each tile, `covered_part`). Straight ahead nothing changed (a
    test compares it with the old rule); along a diagonal a 15 ft cone covers 12 tiles (was 8),
    30 ft 30, 60 ft 98 (96 straight). A line (`line_tiles`) is one tile wide and
    as many tiles in every direction, each touching the one before at a side or a corner (15 ft:
    3 straight ahead and 3 along a diagonal). **Decided by the maintainer (2026-11-30):** a
    one-tile-wide line with the straight count, rather than both tiles at every corner (which
    doubled a diagonal line's tiles). Tests
    `skills::tests::cones_are_solid_and_as_large_in_every_direction` (15, 30, 60 ft in all eight
    directions and five aims in between: no gaps, never the caster's tile, symmetrical, never
    narrowing by more than a tile, within two tiles of the straight count) and
    `lines_have_no_gaps_in_any_direction`; `spellshop::tests::the_tiles_drawn_are_the_ones_a_fight_hits`
    checks the diagonal cone and line. In the window: Burning Hands' tab, `spell aim 1 1` (*15 ft
    cone: 12 tiles covered*, a solid wedge), `spell aim 2 1` (11). In the game, on a scratch map of
    grass with the hero a level 1 wizard at 5,5 and six giant rats at 1,1 / 2,0 / 0,2 / 3,2 / 2,3
    / 3,3 from him: `turn cast burning-hands 6 6` rolled five DEX saves (the old shape reached
    only the rat at 1,1), the rat at 3,3 kept 7/7.
  - **Decided (no code):** where a building stands is up to the creator (part 6, *Decided*; the
    open question is gone); 0.35.0 stays an alpha and `v0.35.0-alpha.1` is the bridge for older
    projects (the line under *Decided with the user* corrected; the refusal, "Open and save it
    with R(ust)PG2D 0.35 first.", still reads right, and chapter 1 of the manual names the release
    0.35.0-alpha.1); the window's title stays "R(ust)PG2D Studio"; 0.36.0 is released as an alpha
    (*The merge*, above).
  - **The CHANGELOG's *Removed (Breaking)*** checked against the code: *Mana* said `mana()` /
    `add_mana()` stay and the hero's mana stays in saves; both are gone (`script_api::REMOVED`,
    no `WorldState.mana`; only the `level_up` hook's `mana`, always 0, stays). Added: the Tiled and
    Aseprite imports, 0.35's sharing files read but no longer written, what the 0.35 editor had
    and the new one hasn't (this part's list, less what came back since: the title screen's
    preview, *Play title screen*, schedule stops clicked on the map), and the graphics
    requirement (DirectX 12 / Vulkan / Metal instead of OpenGL 3).
  - **Stale words in the documents** (grep of `Documentation/` and the README for OpenGL,
    macroquad, top-down, the Database, the library window, `RUSTPG2D_EDITOR_SCRIPT`, `.r2dlib`
    as written): the README says isometric, what the skin's previews really are (the title
    screen's and the dialog line's, no preview of its own) and the real graphics requirement;
    chapter 14 names Vulkan, DirectX 12 and the web runner pair instead of OpenGL and macroquad's
    loader; chapter 16 the graphics drivers and *Take the files' version* (the bar's button;
    "reload" is no button); chapter 5 the Place tool's *On the ground* layer instead of the
    Decorations tool; chapter 19 difficult terrain from props, monsters' special actions and big
    creatures' spaces in fights, no "no breath weapons" (dragonborn breathe), areas on the grid;
    `architecture.md` describes 0.36, not "this branch"; AGENTS.md and CLAUDE.md say isometric.
  - **The program names its new places** (messages that named 0.35's): the export's warning
    about a missing font (*Fonts, under Art & sound in the Project browser*), the problems'
    factions (*the World page*), fonts (*the Look & feel page*) and translations (*the Languages
    page*), Meshy's key and budget (*the Generate art page, Your Meshy account*), the agent
    server without a project (*its home screen*), the script API's descriptions of
    `player_race()`, `background()`, `class()`, `call_common()` and `infect()` (the Project
    browser's groups), the *Nourish* action's help (*the Rules page*), the log line of *Set
    faction*, and the form help of a sheet's tags and a prop's *Flat*, *Difficult* and *Climb*
    (no Aseprite, no decorations: scenery); `21-field-reference.md` written again. No runtime
    text the game draws changed (no language file needed a line).
  - **Dead code gone:** `Workspace.library_mode` (the 0.35 Asset Library window's workspace;
    nothing set it: its checks in the problems, the art jobs, the agent server's watcher and
    `mcp_need_project` and the shell's first check went with it) and `ViewOpts.minimap` (the
    map editor's minimap, removed on 2026-11-28; nothing read it).
  - **Two parity gaps closed:** a prop's pictures rendered from its 3D model
    (`Workspace::render_prop_pictures`, which nothing called) are still needed: they are the
    prop's icon in the editor and the size the game measures (a lamp's light, a bed's place),
    and they went stale when a prop's model changed in its field or file. It is now the command
    `assets.render_prop [PROP]` (a step of the history, not saved at once; refused without a
    graphics device or a loaded model) and *Render its pictures* in the prop workshop of a prop
    drawn as a model. **Decided:** the command is `assets.render_prop` rather than
    `props.render`, so it sits in the *Assets* menu beside *Reload art and scripts* instead of
    a menu of its own for one entry. Parallax layers can be switched off in the map's *Layers*
    menu (*Parallax layers*) and by `mapopt parallax on|off`; the `[mapview]` status adds
    `parallax=on|off:LAYERS`. The animation stage plays its sounds as the playhead passes their
    marks (once each, also round a loop and at the very end; not with `RUSTPG2D_MUTE`; files
    read once per stage); `anim` adds `heard=[…]`. The events graph stays for reading and going
    to (decided, see the parity table). Tests `animshop::ui_tests::its_sounds_are_played_when_the_playhead_passes_their_marks`,
    `mapview::ui_tests::parallax_layers_are_switched_in_the_layers_menu`, the command lists of
    `every_command.rs` (`NOT_RUN`: it needs a graphics device) and `mcp/coverage.rs`. In the
    window on scratch copies: a scratch map given a layer of the spell icons over it (through
    the agent server's `set_map_settings`): *Layers* › *Parallax layers* clicked hid it
    (`parallax=off:1`), `mapopt parallax on` showed it again; the chest's model changed to the
    fish stall's in its field kept the chest as its icon, *Render its pictures* showed the stall
    and `edit.undo` undid *Render a prop's pictures*; the slash animation played 1.5 s:
    `heard=[hit,swing,hit,swing,hit,swing]`. Not heard by anybody: the sounds themselves (runs
    with `RUSTPG2D_MUTE`).
  - **Small faults:** the Play tab's *Script errors (N)* switched on drew its red count on the
    selection's blue; switched on it takes the selected button's own text colour now (red only
    while off), readable in both themes (in the window: a play-test, a failing console line,
    the button on and off in the dark and the light theme, looked at). Stale notes here corrected: the Packages action ran with
    the `.r2dpack` changes (manual run 46315036122 on `ddfadbd`, every platform job passed), the
    `findsetting` test was mended in `07451b9` (a timer, not shared state), there is no
    `exclude` in `Cargo.toml` any more, and 0.35 had 270 top-level script words (the design's
    126). AGENTS.md's CI table and *Checks before merging* and CLAUDE.md's *Verification* name the
    required job's clippy of the game for wasm32 and x86_64-pc-windows-gnu.

  **Integration and five small things (2026-11-30).** The branches `agent/p12-snapshots` and
  `agent/p12-agentbuild` merged; then:
  - **Progress.** *The Outliner* puts each row's and each group's eye and lock at the row's right
    end (clear of the floating scroll bar, which took the lock's clicks there): the label follows
    the fold arrow without the gap the two hidden marks left. *The Library tab* draws a sound's
    picture box as nine bars of a waveform made from its id (`thumbs::sound_bars`; the same for a
    sound every time, no file read). *The map canvas* moves a zone's or a thing's name label that
    would show only in part wholly inside the canvas (`mapview::inside`): "to_village >
    village:house_door" read "e:house_door" at the left edge. *Maps are deleted*:
    `Workspace::delete_map` / `map_usages`, the command `map.delete_map NAME [force]`, *Rename…*
    and *Delete…* in a map's menu in the Project browser (defwin's window lists the places:
    other maps' transitions, portals, edges and triggers, definitions, scripts, the start map,
    the title screen's background), the agent tool `delete_map`. *Agents make projects*: the
    tool `create_project {path, name, basics, map, creator, sex}`, `rustpg2d-editor --headless`
    without a project, the window rebuilding itself around a project an agent made
    (`McpState.made`, `Shell::adopt_workspace`); `mcp_build` makes its empty project that way.
  - **Decided while building.** The whole-map command is `map.delete_map`, not `map.delete`:
    that name deletes placed things already (agents' `erase_objects`, `remove_entity`, …), and a
    word that deleted a whole map when it named one would be one typo from losing it. A deleted
    map is a step of the definitions' history carrying the file (`Extra::Written`, as *Use
    another…* does): *Undo* writes it back and lists the map again, *Redo* takes it again and
    closes it (`swap_written` keeps `maps` and the open maps in step); a timeline step can't hold
    a map's existence otherwise (a map's own steps live in its open document). A copy also goes
    into `editor/backup/<time>/maps/` (as plugins and pack installs keep theirs), since the
    history ends with the session; `every_command.rs` leaves `editor/backup/` out of its
    snapshots for that reason. The start map is never deleted, not even with `force` (the game
    couldn't begin); what names a deleted map is left pointing at nothing and the check lists
    it, as a definition deleted anyway. `find_usages` of a map now also finds the definitions
    naming it (a rename of a copy compared list by list) and the title screen. The agents'
    `undo` takes back map steps only: their tool description says the editor's *Undo* brings a
    deleted map back. `create_project` works only while no project is open (an agent never
    takes the person's open project away); the path must be absolute, a `.r2dproject` file
    unless folders are allowed (a path without the ending would have written beside it), and
    is refused when it exists and isn't empty; the only other writes are the editor's working
    copy of a project file and its recent list. The two parts of a step stay separate commits.
  - **Verify.** Tests `mapview::ui_tests::a_label_is_kept_inside_the_canvas`,
    `mapedit::map_tests::a_map_is_deleted_as_a_step_unless_it_starts_the_game_or_is_led_to`,
    `defwin::ui_tests::deleting_a_map_says_what_leads_to_it`,
    `mcp::exec_maps::tests::an_agent_deletes_a_map`,
    `mcp::exec_maps::tests::an_agent_makes_a_project_when_none_is_open` (also with
    `RUSTPG2D_FOLDER_PROJECTS=1`), the command and tool lists of `every_command.rs` and
    `mcp/coverage.rs`; `screen_map.png` and `screen_library.png` blessed anew for the Outliner,
    the label and the sound bars (looked at). In the window on a scratch copy of the example:
    the Outliner hovered (marks at the right end), the house's labels at three views near the
    canvas's edges, *World › Maps › house* right-clicked, *Delete…* listing four places (the
    elder's and Tomas's events on the village, its portal `to_house`, the quest
    `strange_lights`), *Delete anyway*, the toast with *Undo*, `edit.undo` bringing it back; the
    window on its home screen with `agents start`, a Python client calling `create_project`
    (a relative path refused; *Bramble Hollow* made with the basics, 24 x 18, the hero female,
    the window showing its Overview), a second `create_project` refused, `create_map` cave,
    `link_maps`, `delete_map` refused for the start map and for the led-to cave, then deleted
    with `force` and the check listing the transition that leads nowhere; `mcp_build` against
    `--headless` without a project, every check passed.
    Not tested: the Windows and macOS file dialogs and paths for `create_project` (none open; a
    Windows path's absoluteness is the standard library's), a deleted map's *Redo* in the
    window (in the tests only), the sound bars in the light theme.

  **Verify.** The parity table has no open row. The example built from an empty project by an
  agent through the server reaches a play-test (done 2026-11-30: `mcp_build`, every check passed,
  in `smoke.sh`). `scripts/ci/smoke.sh` whole. The packages of every
  platform start (the release pull request's *Packages* check, run by hand on the branch before
  the merge).

  The packaging faults mended on 2026-11-28 were checked with the tests
  `repo_mode::tests::without_a_project_only_a_checkout_opens_its_example`,
  `files::tests::the_example_is_copied_into_the_home_folder_once`,
  `export::tests::a_runner_of_another_engine_is_refused` (fake runners: another build, one too old
  to answer, none) and `mcp::server::tests::the_server_is_named_with_the_workspace_version`, and
  in the window: started with no argument and `RUSTPG2D_REPO=0` beside an `example_project`
  (`project=-`, the folder untouched), the editor copied next to such a folder (the Windows zip's
  layout: the home screen; `project example` packed it into `~/rustpg2d/example_project.r2dproject`
  and opened it), *Own window* with a fake runner of another build (refused, the sentence in the
  message line) and with the real one (the game ran), and `mcp_smoke` against the window's agent
  server (`screenshot_editor`: a 1500x800 picture of the window) and the headless one (it says
  there is no window). Not seen: the Windows build (it can't be built here) and the window's icon
  (a `shot` shows no title bar).

  **The second walkthrough (2026-11-29)** went through the workshops, events and scripts, the
  library and packs, languages, the agent server with a real client, the World view, settings,
  publishing and staying power on a fresh project and a copy of the example: no blocker, the first
  walkthrough's mends hold, 60 fps with six maps open (1024 x 1024 among them), 185 steps undone
  and redone, no growth of memory in a minute idle or in play. What it found was mended in three
  batches. Decided while mending: *Send to library* asks when the library has an asset in another
  version; pack installs and updates back up only what they touch (`packs::backup_touched`), and a
  dropped asset is deleted only with the dropped ones that use it (`Retired.with`);
  `export::runner_stops` is the one check of the runners, for the pre-flight and the export job;
  a form's default for a field the file leaves out comes from the schema with
  `LEFT_OUT_DEFAULTS` for what schemars leaves out (test
  `a_field_left_out_shows_what_the_game_reads`); the event list is by owner and by what a prop is
  (`events::TriggerPlace`); enabled plugins count on the Flags and variables page; *Add a window*
  picks between the two walls the view shows; a tour's steps about the project's state untick when
  their check fails again. Mended after the maintainer's word (2026-11-29): *Try it* plays the one event
  (`Game::raise_one`, `EventAt::Own` / `Definition`; `mapact try NAME` still raises all), and a
  play-test takes the editor's loaded models and sheet pictures (`render::shared`: weak references
  by definition and file stamps, on only in the editor) and decodes sounds on threads: 2.0 s ->
  0.16 s on the example; RSS settles at about 1.4 GB over 33 restarts (the Play tab's egui texture
  is freed now). Also approved and built: `EntityInstance.behavior` (a placement's own behaviour,
  in `Meta`), E reaching the nearest talker beside the hero (`Game::talker_near`: by tiles through
  `grid::line_tiles` and `blocks_shot`, no squeezing between two corners, never behind; a Trigger
  zone's Interact event and fishing before those beside; companions never; status `talk=` /
  `moves=`), and `PropDef.interactive` (honoured by `prop_acts`; set on sign, notice_board,
  stairs_up, stairs_down; graves and hanging shop signs stay scenery). Left open: building models
  and item meshes are built per game and sounds aren't shared; a definition's events are shown
  under a placed thing's own in the Inspector, read only, each with *Try it* (`sheet::Inherited`,
  `EventAt::Definition`; ui test
  `a_placed_things_definition_events_are_shown_under_its_own_and_tried_alone`), and what the editor
  writes is forgotten by the shared cache (`render::shared::forget`: the stamp counts it; called at
  every editor write and the engine's library / clean-up writes; `editor_play.rs` checks a
  same-length rewrite with the old modified time put back); the game's slug of a name with
  brackets (`r-ust-pg2d-example`) stays, since players' settings folders are named by it. (A
  sign's text per placement, a thin wall inside one tile and the *Kind* choice inside an event
  were left open here too; mended 2026-11-29, below and in part 7.)
  **Mended 2026-11-29:** `EntityInstance.text` (serde default, left out when empty; collected for
  translation by `lang::content_texts`) and the script function `self_text()` (since 0.36; the
  engine's `API_VERSION` is 0.36, and `versions_and_deprecations_are_documented` keeps `since` no
  newer than it): the library's sign and notice board run `read_placed_text`
  (`scripts/signs.rhai` in the example, `library.rhai` in the starter library) on Interact and say
  a placement's *What it says here*, which the Inspector shows first for such props
  (`Workspace::says_own_text`; other props have it under *Show all fields*); the wilds' troll
  bridge sign (uid 470, kept) uses it instead of its own Dialog event, with the same string, so
  its German stays. When a placement has both a text and an event of its own, both run (the
  manual says to leave the text empty then). E's reach and the right-click's stop at solid props
  and scenery that aren't low between the hero's feet and the nearest point of the target's
  hitbox (`Game::walled_off`, `grid::segment_crosses`); counters and fences are still talked over.
  Verified: `script::tests::a_definitions_event_reads_what_its_placement_says`,
  `grid::tests::a_line_crosses_a_thin_wall_but_not_beside_it`,
  `gamesettings::tests::a_prop_whose_events_read_its_placements_text_is_known`; in the game on a
  scratch map with a thin plaster panel between the hero and a sign, `talk=-` and two E presses
  open nothing; an open sign beside the hero, `talk=open_sign@5,7:beside`, then its placement's
  text in a dialog; in the window `mapselect walled_sign` shows *What it says here* first.

## 0.36.1 — Finishing touches

What the maintainer noticed while testing the Studio by hand (2026-11-30), fixed before the work
on *Learning* goes on. Fixes and polish only: nothing here changes a format.

- [x] The game stops with its last Play tab — `bugfix/play-tab-close`

  **Goal.** Closing the Play tab ends the play-test: no music from a game nobody sees.

  **Design.**
  - **Closing:** when the last view of the running game goes (the Play tab closed, its torn-off
    window closed without the tab going back to the main window, the project left), the game is
    stopped as *Stop* does: its sounds and music end, its state is dropped.
  - **Not closing:** a Play tab that is only hidden behind another tab, or moved to another
    window, keeps its game (and its music) as today.

  **Engine.** None expected (`studio/src/play.rs`, `shell.rs`: where a tab is closed; the game's
  audio already ends with *Stop*).

  **Verify.** A UI test (the tab closed: `play` is gone); in the window with the sound on: play,
  close the tab, silence; the `[game]` status line gone; torn off and closed by its cross.

  **Done 2026-11-30.** One rule at the start of the window's frame (`Shell::ui`, beside "a sound
  stops when its tab is closed"): a game (or its error) without a Play tab in any window is
  stopped (`Shell::stop_play`: the `PlayView` dropped, its sounds with it; the message line says
  so). It covers the tab's cross in the main window and in a torn-off one, a layout without the
  tab, and leaving the project (the shell is made anew). Hidden behind another tab or torn off it
  plays on; a torn-off window closed by its own cross puts its tabs back, the game with them.
  Script word `closetab TAB` (the tab's cross, in whichever window); the `[status]` line gained
  `sounding=N` (`gfx::audio::playing()`: playings of sounds heard now, game and editor).
  *Verified:* GPU test `snapshots::the_game_stops_with_its_last_play_tab` (behind another tab:
  plays on; closed: gone; torn off and closed there: gone; the window closed: back with its
  game); in the window with sound on (into ALSA's null device of a scratch `~/.asoundrc`):
  `sounding=2` and music `music_village` while playing, behind the Overview still 2, after a real
  click on the tab's cross, after `closetab play` in the main window and in a torn-off one, and
  after `project close`: `sounding=0 | play=none`. *Not verified:* by ear.

- [x] The elder's book — `bugfix/elder-book`

  **Goal.** The book the elder of the example holds looks like a book held in a hand.

  **Design.**
  - **The model:** the kit's book (`scripts/art/kit/gear.py`) looked at in the elder's hand in
    every facing and while walking: its size against the figure, its hold point and direction,
    its front; rebuilt where it is wrong (an open book lying on the palm, or a closed one held by
    its spine).
  - **Content route:** built by the kit's script, applied to the example and the starter library
    (`apply.py`), the starter history written.

  **Engine.** None.

  **Verify.** `model_sheet` contact sheet of the elder with the book; game screenshots of the
  elder in four facings; the item workshop's picture of the book.

  **Done (2026-11-30).** *What was wrong:* the kit had no book, and the elder held no item: his
  7:00 schedule stop in the square (village entity 118) has the activity *Read*, for which the
  engine (`runtime/activities.rs`) draws a flat open book of rectangles over his chest, facing
  the screen whatever way he faces, held by no hand (gone when he faces up). *What was done
  (content only):* a book in the kit (`gear.py` `book`: 16 x 10 x 4 voxels, leather covers,
  cream pages, gilt bands and an emblem; held *Hang*, by its top edge, the front cover away from
  the body); the SRD item `book` got the model (8 px, *Hang*; `kit_build` set its hold point,
  direction and front), sent to the starter library; the elder (entity 118, uid kept) carries a
  book in his left hand (the placed character's equipment: his garb and the book) and his 7:00
  stop lost its *Read* activity, so he stands in the square with the book. *Decided:* the reading
  is given up rather than the engine changed: a *Read* activity with the book as its tool would
  show the 3D book and the flat one together. The smallest engine change to have both: the
  *Read* activity draws its flat book only when it has no tool (its tool, an item with a model,
  is already drawn in the hand). Seated (the tavern at 18:00) and in bed nothing is held, as for
  everyone. *Verified:* game screenshots of the elder at his stop facing down, left, right and
  up, before and after, walking (`held=[… "elder:book@L"]`, `anims=["elder:walk@sw"]`) and
  seated in the tavern; `model_sheet` of the elder with the book (idle, walk, four facings); the
  item workshop (`itemshop`: `model=models/book.glb hold=Hang size=8`); the kit applied with
  `kit_build` of the book (the rest of `apply.py` changes nothing here) and its manifest written
  (`build.py --check` of everything on this machine reproduces every other output byte for byte;
  the book's entry and the sources' hash are new); the manual's `game-dialog` picture taken
  again; the content tests. *Not verified:* the book's icon is still the old picture
  (`srd_gear` 35; *An icon for every item* may render one from the model).

  **Reading again (2026-11-30, `bugfix/elder-reads`).** The maintainer asked for an open book and
  the elder reading correctly, so the reading came back with the smallest engine change named
  above. *Content:* the kit's gear gains an open book (`gear.py` `open_book`: two covers spread,
  cream page blocks with lines of text, a ribbon down the gutter; 20 x 14 voxels, held *Hang* on
  the right hand under the right half, its direction and front tipped 25 degrees so the pages face
  the reader whatever the arm does); the kit makes its first clip of its own (`clips.py`: `Read`,
  the rig's idle with both hands brought to points fixed to the chest by a two-bone solve and the
  neck and head bowed; written into `kit_clips.glb`, mapped as `read` on every kit figure:
  `kit.CLIPS`); the starter library's item `open_book` (*Open book*, not sold, the book's icon)
  with that model (10 px, *Hang*); the elder's 7:00 stop has *Read* again with `open_book` as its
  tool, and his closed book moved from the left hand to the right (the weapon slot), which the
  activity's tool takes the place of while he reads: walking and talking he carries it closed, at
  his stop he reads the open one, never both. *Engine:* `runtime/activities.rs` draws the flat
  book only when the *Read* activity's tool isn't an item with a 3D model (`flat_book`, test
  `a_reader_holding_a_book_model_shows_no_flat_book`); readers without such a tool look as before.
  *Verified:* game screenshots of the elder at his stop facing down, left, right and up (the stop's
  facing changed on a scratch copy), talked to (he turns with the closed book) and walking to the
  bench at 13:00; the same stop without a tool still shows the flat book; `model_sheet` of the
  elder playing `read` with the open book; the kit's manifest and `build.py --check`.

- [x] Items on the ground are 3D — `feature/items-in-the-world`

  **Goal.** An item lying in the world is drawn from its 3D model like everything around it, not
  as a flat icon.

  **Design.**
  - **Drawing:** a dropped or placed item with a model (`ItemDef.model`) is drawn as that model
    lying on the ground, through the renderer props and held items use (pose atlas, cel shader,
    shadow), sorted with characters. An item without a model keeps its icon until it has one.
  - **How it lies:** a per-item *lying* pose (turned flat, a small tilt) from the hold data the
    item workshop already sets; a field only if that isn't enough.
  - **Content:** every item of the starter library that can lie in the world gets a model (the
    kit's `gear.py`: many exist for held items; food, potions, scrolls, coins, gems, keys and the
    adventuring gear are new), applied to the example too.
  - **The editor:** the map view and the Place tool's palette show the same.

  **Engine.** Small: the draw path of items on the ground (`runtime/`, `render/model.rs`), the
  editor's `scene.rs`; perhaps one field with a serde default. Ask before more than that.

  **Verify.** The example's items on the ground in game screenshots (day, night, behind a wall's
  cut-away); picking up and dropping; the map view; frame times with fifty items on a map; the
  content tests.

  **Done 2026-11-30.** *Engine (small, no field):* `model::lying_rotation` works out how an item
  lies from its hold data and its shape: **long** (its length more than twice the rest, and not
  hung or worn on the back: a sword, a staff, a key, a scroll) along the ground on its widest side;
  **flat** (its thinnest measure under 0.55 of the middle one: a shield, a book, a coin, a ring, a
  folded tunic) on its face, the front up; **else it stands** (a potion, an apple, a lantern, boots,
  a backpack), the handle up (a *Hang* item's down), the front to the viewer. `render::model` makes
  an item's still model `@lying:<item>` from its own mesh when it is first drawn (a quarter larger
  than in the hand, `LYING_SCALE`, its longest side at least 10 px, `LYING_MIN`, along the screen
  with a 20° tilt), drawn through the pose atlas with the still models' sheared shadow;
  `Assets::draw_item` / `draw_item_contact` (the props' contact shadow) / `item_rect` (the box it
  is pointed at in, at least 0.75 of a tile) serve the game (`draw_entity`, the shadows' pass,
  `entity_click_rect`) and the editor's `scene.rs` (map view, the Place tool's ghost); without a
  model, or before its pose is rendered (the frame's budget), the icon as before. Placed items turn
  with their *Facing*. *Content:* the kit's `gear.py` builds every other item by family (618
  `item_*` files, 7 MB in the library; families and parameters in the kit's README), `items.py`
  maps each item to its file (`prop:<id>`: a furniture item is its prop's 3D model at about two
  thirds of its size; the rug, a painted prop, a rolled rug of the kit); `apply.py` gives the
  items their models (`--gear-only`, `--used-items`); the test `the_figure_kit_is_built_and_applied`
  lets the example leave out gear it doesn't use (`gear: true` in the manifest). Items with a
  model: starter library 56 of 703 before, 682 after (all but the 21 mounts, vehicles and
  stabling: `NOT_IN_THE_WORLD`); the example 22 of 224 before, all 224 after (196 files). Shared
  models: only magic versions of a weapon, shield or armour (+1, *of venom*, the named swords). *Held
  items:* `in_hands` is unchanged (weapon or tool in use, the left hand's item, the back): rings,
  coins and potions are never in a hand; the new left-hand lights (candle, lamp, bullseye lantern)
  show in the hand, and the activity tools mortar and tongs in an NPC's. *Decided:* lying is
  derived, no field; tiny things are drawn at least 10 px long (a ring at hand size, 3 px, can't
  be seen); rings with a stone, boots and potions read better standing or as the rule puts them,
  so the builders were shaped for the rule (thin ring bands, boots toes sideways, coins a flat
  pile). *Verified:* the engine test `items_lie_flat_long_or_standing_by_their_shape`; contact
  sheets of all 631 kit-modelled items in the game on a plain map in photo mode (13 sheets, fixed
  coins, rings, cards, rations, rope, saddles, boots, horns, the lamp); the example in the game:
  ten items on the square by day and at 23:00 (the lantern lit), items in the tavern on the rug
  with the front walls cut away, a dropped potion (`slotdrag player 0 out`: `dropped=[potionx2…]`),
  `hover` on a helmet (`marked=iron_helmet#…`, the yellow frame round it) and a right-click picking
  it up (`dropped=[]`, in `inv`), the loot of the forest's rats and goblins after
  `defeat_enemies()` (coins, a sword, a tunic, a potion lying where they fell); the editor's map
  view with nine items placed and the Place tool's ghost; the character workshop with a candle in
  the left hand and the dagger at the hip; frame times with fifty items on the square (debug build,
  this machine's GPU): icons 60 fps, 16.7 / 20.6 ms, draw 1.2 ms; models 59 fps, 16.9 / 36.1 ms,
  draw 1.7 ms, `models=601/17/8p` (50 small poses more in the atlas); the content tests, the
  starter history, the gate. The manual's new picture `game-items` (`manual-shots/game/items.txt`).
  The web build (on `feature/item-icons`, the same drawing): the example with ten items placed on
  a plain map, exported (`export_web`) and played in headless Brave on SwiftShader: the items
  lying in 3D, `models=76/1/8p`. *Not verified:* Windows and macOS, the release build's frame
  times.

- [x] An icon for every item — `feature/item-icons`

  **Goal.** No two different things share an icon: a bedroll, a waterskin and a crowbar each
  look like themselves in the inventory.

  **Design.**
  - **The list:** every item of the starter library grouped by the icon it uses (sheet and
    frame); every group with more than one kind of thing is work.
  - **The icons:** rendered from the item's 3D model where it has one (the item workshop's
    *icon*, so icon and model agree), drawn by script otherwise; on new sheets under 2048 px
    (the old sheets are full).
  - **Variants** of one thing (a +1 sword and a sword) may share a picture with a mark.

  **Engine.** None (content: sheets, definitions, the starter history).

  **Verify.** A test that fails when two items of different base kinds share an icon; the
  inventory, a shop and the action bar in screenshots; the Library tab's pictures.

  **Done 2026-11-30.** *The list:* before, the starter library's 703 items used 193 pictures, 55
  of them shared by 565 items (`srd_magic` 13: 70 wondrous items; `srd_gear` 15: 43 pieces of gear,
  the bedroll, the waterskin and the crowbar among them; every potion one picture, every ring
  another, all body armour three); the example's 224 items 143 pictures, 24 shared. *After:* 667
  pictures, 13 shared, each only by versions of one thing drawn from the same model (the named
  swords and +1 longsword, the magic shields, the +1 and silvered daggers, the maces of
  disruption, smiting and terror…); the example 223, one shared. *How:* the icons are rendered
  from the models (`Models::render_item_icon`), turned by how the item lies
  (`model::how_it_lies`, split from `lying_rotation`): long things up-right as before, flat things
  face on and tipped back (a long flat one, a fish or a knife, diagonally), the rest standing,
  turned 30° and seen 15° from above. A batch: the command `assets.render_icons SHEET ITEM…`
  (`Workspace::render_item_icons`: a sheet of its own, 16 a row, at most 1024 so under 2048 px;
  items turned alike share a frame). The kit's `icons.py plan` writes the editor script (items whose
  picture another model's item shares, and those already rendered), run in the window on the
  starter library: nine sheets by family (`icons_potions` 57 items, `icons_jewellery` 89,
  `icons_books` 25, `icons_food` 3, `icons_armour` 97, `icons_weapons` 46, `icons_magic` 90,
  `icons_gear` 108, `icons_world` 21; 536 items); `icons.py sync` gives the example the sheets
  its items show (eight) and their icons through its agent server. Hand-drawn icons only one thing
  had stay (the example's food, potion, apple, coins…). The mounts, vehicles, ships and stabling
  got models for this (the kit's `animal`, `vehicle`, `ship`, `hay_bale`: 21 files), so every
  item of the library has one now. `srd_magic` is no longer shown by any item: the example drops it,
  the library keeps it (the SRD import's generic icons). *Decided:* one rule for icons and lying;
  no per-family render settings were needed beyond it (thin things, a crowbar, a wand, a quill,
  read as lines with their tips; tried at inventory size). *Verified:* the test
  `different_things_have_different_icons` (`crates/editor-core/tests/content.rs`: items sharing a
  picture share a model, in the library and the example); the GPU test
  `items_icons_are_rendered_onto_a_sheet_of_their_own` (studio `itemshop.rs`); the engine test
  `items_on_the_ground_are_still_models_lying_as_their_shape_says`; contact sheets of the nine
  sheets; the inventory in the game with a bedroll, a waterskin, a crowbar, a tinderbox, rope,
  rations, a scroll, a vial, a quill; Tilda's shop and the creator's store (every weapon its own
  icon now); the action bar's *Use* list (it shows names, no icons); the Library tab's item list;
  the manual's pictures `game-character`, `game-shop`, `game-shop-coins`, `game-creator-store`
  taken again. *Not verified:* Windows and macOS; icons of items a creator adds (they render one
  with *Render its icon*).

- [x] The example's interiors — `bugfix/example-interiors`

  **Goal.** The tavern and Tilda's shop look right: counters that are counters, a fireplace on
  its wall.

  **Design.**
  - **The tavern's counter:** its texture fades to black: the counter's model and texture mended
    (or rebuilt by the kit) so it is lit like the furniture around it.
  - **Tilda's shop** still uses tables as its counter: replaced with the shop counter; talking
    and trading across it keeps working (E reaches across a counter).
  - **The tavern's fireplace** stands away from the wall: placed flush to the back wall, its
    light and its use spot moved with it.
  - **Content route:** maps and props changed through the editor in repository mode; existing
    entities keep their uids; changed assets sent to the starter library, the starter history
    written.

  **Engine.** None.

  **Verify.** Game screenshots of both rooms, by day and by night; buying from Tilda and the
  tavern's keeper across their counters in autoplay; the content tests.

  **Done (2026-11-30).** *What was wrong:* the counter is no model but a block (`counter`,
  *Drawn as a block* 20 px) showing frame 20 of `painted_walls`, a wall's picture whose top
  eighth (stretched over the block's top) was nearly black and whose lower half was dark brown
  to black, so the counter's top was black and its front faded to black (the bakery's and the
  apothecary's counters too). Tilda's counter was ten `small_table` decorations (no uids: scenery)
  on row 4. The hearth (entity 5, `hearth`, a painted picture) stood with its feet at y 127, its
  hitbox 47 px in front of the north wall. *What was done:* a picture painted for the block
  (`sprites/painted/counter.png`, sheet `counter_painted`: a light top band, a lip's shadow, a
  panelled front on a plinth; drawn by a script, flat colours) given to the `counter` prop and
  sent to the starter library; the ten small tables replaced by ten `counter` decorations on the
  same spots; the hearth moved to 400, 92 (its hitbox against the wall; the picture, which is not
  drawn in strict iso, stands on the floor line there; 16 px east so the window beside it shows),
  its light and cooking moving with it (it has no use spot). Maps changed through the editor in
  repository mode; no uids changed. *Verified:* game screenshots of the tavern and the shop at
  12:00 and 22:30 before and after (the interiors are lit *Bright*, so night looks like day),
  the bakery and the apothecary; autoplay bought an apple from Tilda (`talkto tilda`, `shop=Some("Tilda's
  Wares …")`, apple 4 -> 5) and an ale from Greta across the tavern's counter, a right-click on
  the moved hearth opens its cooking (`crafting=Some("cooking …")`); the content tests; the
  manual's `game-shop` picture taken again (its minimap shows the counter). *Not verified:* the
  editor's map view of the changed maps by eye.

  **The hearth turned (2026-11-30, `bugfix/tavern-hearth`).** *Why it looked sideways:* not the
  placed hearth's facing but the definition: the `hearth` picture (`sprites/painted/hearth.png`,
  both states) was painted with its arch on the lower-right face, which in the isometric view is
  the east face, the narrow (16 px) side of its 60 x 16 hitbox; against the north wall the fire
  faced along the wall. A painted prop doesn't turn (`PropDef::turns`: models, buildings and
  blocks only) and a placed entity isn't mirrored, so the turn is in the definition: the picture
  mirrored (both frames; the long face with the arch now faces south, as the `fireplace`'s does),
  `picture_offset` 19, 10.5 so the mirrored picture stands on its hitbox (it spans the same width
  of wall as before: the window beside it still shows) and the light's place 4, -16 (the fire at
  the hearth's back; the default, two thirds of the picture's height north, lay behind the wall).
  The hearth is used only by the tavern's entity 5 (uid and place kept); no library structure uses
  it; the `fireplace`s (farmhouse, Mira's home, the stone house, `room_tavern`) already face their
  rooms. Sent to the starter library, the starter history written. *Verified:* game screenshots
  of the tavern at 12:00 and 20:00 before and after, and at 20:00 on a test copy lit *Dark*;
  walking into the hearth from the south stops at its front, walking along its front passes in
  front of it, E in front of it and a right-click on it open the cooking window; the editor's
  `screenshot_map` of the tavern. No manual picture shows the tavern's hearth.

  **The hearth in 3D, the fireplaces on their walls (2026-11-30, `bugfix/hearth-and-fireplace`).**
  The maintainer, after playing: "the hearth in the tavern has a totally wrong perspective, it
  seems to be oddly askew"; "the fireplace in the stone house should be attached to the back
  wall". *Why it was askew:* the mirrored painting was drawn for another view; its front edge lay
  flatter than the walls' 2:1 lines and its side face climbed the other way, so no turn, mirror or
  offset of the picture could fit it. No 3D model of the example or the library fitted (the
  smelter is a narrow furnace). *What was done:* one *Prop / building 3D model* job through the
  editor's agent server (`generate_art` kind `prop`, id `hearth`, a description of a fieldstone
  kitchen hearth with an arched opening on its long front, a log fire, a hanging pot, a mantel
  beam and a chimney stub, the old picture as reference): 33 credits (3 the concept, 30 the
  model), the balance 2,634 before and 2,601 after; added with `art_apply` (`models/hearth_3d.glb`,
  compacted to 32 colours), then 64 px tall (fitting the hero's 40.5 and the walls' 48) on a
  54 x 42 hitbox. The *out* state's model `hearth_out_3d` is the same file with the texture's
  fire colours (bright and orange: flames, embers, the glow on the bricks inside) turned into ash
  and soot of the same lightness, by a script in the session's scratch (no credits); the default
  state keeps the light (offset 0, -20: at the fire), the out state has none, as before. The
  tavern's entity 5 (uid kept) stands at 412, 106: its hitbox's back on the north wall's line,
  east enough that the window shows; the painted sheet `hearth_painted` and its picture were
  removed from the example and the library (nothing else used them); pictures rendered from the
  models (`hearth_picture`, both states). The `fireplace`'s picture (a 36 x 15 px box painted at
  nearly the right angle) sat with its lowest corner at the hitbox's front middle, 17 px west of
  where it belongs: *Picture moved by* 16, 9 puts it on its hitbox; and every placed one stood
  in the second row, its hitbox's back 47 px in front of the wall (stone house uid 3, farmhouse
  uid 3, Mira's home uid 5, and `room_tavern`'s): their feet moved from y 127 to 80, the hitbox's
  back on the wall's line, nothing else in the rooms moved. Sent to the starter library
  (`hearth`, `fireplace`, `room_tavern`), the starter history written from a bare clone of only
  this branch and the tags. *Verified:* game screenshots of the tavern by day and at 20:00, the
  hearth lit, put out (a console `set_state` on a test copy with the entity named) and relit with
  a log (the dialog, `lights=` 3 / 2 / 3, `props=["hearth:out@12,3"]`); E in front of it and a
  right-click on it open the cooking window; walking along the wall stops at its side, the hero
  in front of it and beside it; each fireplace room before and after; the editor's
  `screenshot_map` of the tavern and the stone house. The manual's new picture `game-hearth`.
  *The fireplace's own look:* its mantel's front edge is still a little flatter than the walls'
  lines (a painted picture); a 3D model like the hearth's (about 33 credits) would make it exact.

  **The stairs and the fireplace in 3D (2026-11-30, `bugfix/tavern-stairs`).** The maintainer:
  "the stairs to the upper floor in the tavern are flat on the ground, that doesn't match the
  isometric look", then "place the stairs as planned and move the chest, the fireplace should also
  become a 3d model". *Stairs:* only the tavern's pair used the flat 32 x 64 picture (sheet
  `stairs`); no staircase model existed, so `scripts/art/props/stairs.py` builds two from voxels
  with the figure kit's mesh writer (no credits): `stairs_up_3d`, a closed wooden flight of eight
  steps (30 x 64 px, the top step at the walls' 48 px, 70 px with its handrail on posts along the
  west side), and `stairs_down_3d`, a stairwell (a frame, steps going down into the dark to the
  south, a railing on its north side; 32 x 32 px, 20 px). `stairs_up` is solid with a 30 x 64
  hitbox; the tavern's entity 25 (uid kept) stands on 14,2-14,3 with its back on the north wall
  and its east side on the east wall, its foot at the portal on 14,4 (`to_upstairs` and the spawn
  `from_upstairs` on 14,6 unchanged); its Interact trigger still climbs too. The chest (uid 6,
  unnamed, no triggers, named by no script, quest or dialog) moved from 14,3 to 14,7, which was
  free. `stairs_down` (not solid, 32 x 32) stays where it was on `tavern_upper` (entity 13, its
  portal on the same tile, entered from the west). *Fireplace:* one Meshy prop job (33 credits:
  balance 2,601 before, 2,568 after), shown 38 px tall on a 40 x 22 hitbox, the out state's model
  `fireplace_out_3d` recoloured as the hearth's, the light at the fire (0, -10), *Picture moved by*
  gone; the four placed ones (stone house, farmhouse, Mira's home, `room_tavern`) at y 86, their
  backs on the wall's line, uids kept. The sheets `stairs` and `fireplace_painted` with their
  pictures removed from the example and the library (nothing else used them); pictures rendered
  from the models; sent to the starter library, the starter history written from a bare clone of
  only this branch and the tags. *Verified:* the tavern's both floors and each fireplace room by
  day and at 20:00 before and after; the hero going up (a right-click on 14,4: `map=tavern_upper`)
  and down (a right-click on 14,11: `map=tavern`), standing at the foot and beside the flight
  (drawn in front of it), the chest opened at 14,7 (its eight things), the stone house's fireplace
  put out (console `set_state` on a test copy) and relit with a log (`lights=` 1 / 0 / 1, the
  dialog); the editor's `screenshot_map` of both tavern floors. The manual's `game-hearth` taken
  again (the stairs beside the hearth).

- [x] A fight's rounds on the clock — `bugfix/fight-clock`

  **Goal.** The world's time follows the SRD in a fight: a round is six seconds.

  **Design.**
  - **In a fight** the world's clock stands still: however long the players think about a turn,
    no time of the day passes.
  - **At the end of every round** the clock goes on by six seconds of the world's time.
  - **At the end of the fight** the clock runs again as before.
  - **What hangs on the clock** follows it: the hour and the light, schedules of characters not
    in the fight, timers, regrowing props and crops, conditions and effects counted in the
    world's time outside fights. Durations counted in rounds stay rounds.
  - **Saves:** nothing new is saved (a fight isn't saved).

  **Engine.** Small: where the clock is advanced (`runtime/`, the lights' clock) asks whether a
  fight runs; the round's end in `runtime/turns/` adds the six seconds. The status line's clock
  shows it.

  **Verify.** A unit test (three rounds = eighteen seconds, whatever the frames took); autoplay:
  `status` before a fight, after waiting inside a turn, after two rounds and after the fight; a
  timer and a scheduled character seen standing still while a fight runs elsewhere on the map.

  **Done 2026-11-30.** "Six seconds of the world's time" is six seconds on the world's clock
  (`6 / 3600` of an hour), not six real seconds at the clock's pace (with the default 24-minute
  day a real second is a world minute): `srd::combat::RoundClock` (`round_over` adds them,
  `take` plays them out). The clock's step in `Game::update` asks whether a fight runs;
  `Game::round_passed` (`turns/`) is called when a round ends (`next_turn`) and once more when
  the fight goes (`wind_down`) if a turn of its last round had begun (`Combat::begun`): the round
  a fight ends in counts whole, a round the party got away at the start of doesn't. What hangs on
  the clock (hour and light, regrowth, crops through `water_crops`, hunger, diseases, *Time
  reached*) follows by itself. *Decided:* what runs on real seconds outside the fight (characters
  not in it with their schedules, patrols, wandering and doors, timers, spawners, a light spell's
  glow) runs on `wdt`, the seconds the rounds gave, a frame at a time: between rounds they stand
  still, after each they walk on for six seconds (a walk can't jump); what a fight's last rounds
  gave and wasn't played yet, timers and spawners take at once when it ends, walkers go on from
  where they stand. Fighters, animations, weather, the fight's UI, `play_time` and parallel
  common events keep the frame's time. Nothing new is saved. Status `clock=DAY:HH:MM:SS[+OWEDs]`.
  *Verified:* unit test `srd::combat::tests::three_rounds_are_eighteen_seconds`; autoplay on the
  village (a crafted quick save at 06:58, a shown 60 s timer, the goblin Snik made hostile with
  `set_faction`): before the fight `clock=0:07:00:51`, the hero's turn 07:00:52, after 5 s inside
  the turn still 07:00:52 with the timer at 59.4 and Elder, Wren and Ida (walking their
  schedules) where they were; round 2: 07:00:58 `+6.0s`, 8 s later the owed played out (timer
  53.4, the walkers moved on); round 3: 07:01:04; the fight ended (`defeat_enemies()`) in round 3:
  3 s later 07:04:11 (the clock running again) and the timer at 38.4 (eighteen seconds for the
  three rounds); screenshot looked at. *Not verified:* a long fight's effect on crops in rain and
  on hunger (they follow the clock's own code).

  **The hero hidden behind a stall (2026-11-30, `bugfix/counters-and-cover`).** Seen when the
  finished branches were checked together, in a fight on the village; older than 0.36.1 (master
  does it, and outside fights too). Standing just behind the bread stall (40,25 or 39,24) the
  hero was drawn behind the stall and wholly hidden by it, and the stall didn't fade (`cover=0`;
  the fight's grid drawn over the stall only made it look see-through). *Cause:* the see-through
  cover asked `Assets::prop_rect` where a 3D prop is drawn, a guess from its hitbox: the stall's
  hitbox is its counter row (92 x 24), its model's awning and back stand over the two rows behind
  it, so the guess missed the hero there. A fight's start (and `place`) puts the feet at the
  tile's middle, half a tile further back than a walk there usually ends, which is why it showed in
  fights. *Done:* the cover asks where the model's picture really is (`Assets::prop_drawn_rect`:
  the rendered pose's `Cell::drawn`, `Models::drawn_rect`) and only counts the part of it a model
  over its ground can cover (`Assets::prop_ground` = the model's whole extent seen from above,
  `render::iso::prism_cover`: the prism from that diamond up to the picture's top, sampled over
  the body), so a big building's picture box doesn't fade over someone beside its diamond.
  Pictures keep their rectangle. For every prop and decoration that turns see-through, in and out
  of fights. *Verified:* tests `render::iso::tests::a_prism_covers_its_silhouette_not_its_corners`
  and `a_stall_turns_see_through_over_the_hero_behind_it` (`crates/engine/tests/cover.rs`, GPU: the
  stall fades at 40,25 and 39,24, not with the hero in front of it at 39,29; it fails on the code
  before); before / after pictures with the old and the new binary, out of a fight at 40,25,
  39,24, 41,24 (the stall), 46,21 (behind a house), 30,30 (beside the chapel), 8,20, 9,20, 8,19,
  13,23, 22,16, 23,15 (trees and bushes), 37-39,19-20 (the fish stall), and in a fight at 40,25,
  39,24 and 45,21: the hero hidden before at the bread stall only, seen through the faded stall
  after; everywhere else the same before and after. *Not verified:* maps other than the village.

- [x] Only props that do something are marked — `bugfix/passive-props-unmarked`

  **Goal.** The yellow frame under the pointer means "this does something": a prop that reacts to
  nothing isn't marked, so players aren't sent clicking on scenery.

  **Design.**
  - **Marked:** a prop a click or E does something with: an event of its own or of its
    definition waiting for an interaction, a container, a door or lock, a seat or bed, a
    gathering spot or farm plot, a crafting station, a trap that was noticed, something to climb,
    an object that can be broken while that is what a click does.
  - **Not marked:** every other prop (scenery, furniture without a use): no frame, no change of
    the pointer, and a right-click walks to the tile as on plain ground.
  - **One rule:** what E reaches in front of the hero and what the pointer marks ask the same
    function, so the key and the frame agree. A prop made interactive by hand
    (`PropDef.interactive`, a placement's mark) counts as doing something.

  **Engine.** Small (`runtime/mouse.rs` and what E reaches: one function that says whether a prop
  reacts).

  **Verify.** A unit test of the rule over the example's props; autoplay with the pointer over a
  chest and over a plain table (a status field for what is marked) and screenshots of both.

  **Done 2026-11-30.** `Game::reacts(i)` (`runtime/mod.rs`) is the one rule: characters and
  items always; a prop when it has a use of its own (`mouse::prop_has_use`: an event waiting for
  *Interact* or *Use item*, a container, a lock, a door, a use spot, gathering, a farm plot), was
  made usable by hand (`mouse::prop_made_usable`: *Interactive when placed*, climbable, or a name
  given where it is placed: "a placement's mark"), holds a trap the hero noticed, or is a counter
  someone keeps. The pointer's frame (`pointer_mark`), a right-click (`used_under`: a table in
  front of a chest lets the chest be clicked, a lone table is plain ground) and E (`front_used`,
  also what a right-click on a tile uses on arriving) ask it. *Decided:* events that wait for
  something else (a search, a fight, the clock) don't make a prop marked, and `inert_prop` (what
  counters and E pass by) now looks only at those waiting for a use; breakable objects aren't
  marked for that alone (a click doesn't strike: the attack key does); E in front of a counter
  nobody keeps but someone stands near talks to its keeper, as a right-click does. Autoplay `hover
  X Y`; status `marked=NAME#UID@x,y|tile@x,y|-`. *Verified:* unit test
  `runtime::mouse::tests::only_the_example_props_that_do_something_are_marked` (chests, beds,
  doors marked; tavern and small tables, kegs, crates placed without a use not); autoplay in the
  tavern: `hover 14 3` = `marked=chest#6@14,3` with the yellow frame, `hover 4 7` (a tavern table)
  = `marked=tile@4,7` with only the tile's outline (both screenshots looked at); a right-click on the table walked beside it, E there did
  nothing; a right-click on the chest opened it; talking to Tilda across her shop still works.
  *Not verified:* a noticed trap's prop and a kept counter by pointer (covered by the rule's code
  only).

  **A counter someone keeps, by mouse (2026-11-30, `bugfix/counters-and-cover`).** Checking the
  finished branches together showed the tavern's and Tilda's counters (decorations since *The
  example's interiors*, no props) unmarked: `reacts` only knew a counter *prop*, so the pointer on
  the counter tile in front of Greta gave `marked=tile@3,4` and a right-click walked beside the
  counter and talked to no one, while E from the front reached her across it. *Done:*
  `Game::talked_across(from, c)` is the one rule for both: tile `c` is what E reaches across (a
  solid tile, a solid prop or decoration) and a friendly character with something to say
  (`talker`) stands straight beyond it. E facing a counter asks it; the pointer asks it through
  `counter_tile_keeper` (the free tile in front, the hero's own first) in `mouse::click_target`,
  which the frame and the clicks share (a counter prop stands for its keeper there too, so the
  frame names the keeper). A right-click on such a tile is `Goal::Across(keeper, front)`: walk to
  that tile, talk across. *Decided:* E no longer turns a mute passer-by across a counter (they
  have nothing to say; the mouse would otherwise frame anyone beside a fence). *Verified:* test
  `a_counter_someone_keeps_by_mouse_and_by_key` (`crates/engine/tests/counters.rs`, GPU: hover,
  right-click and E in the tavern and the shop; it fails on the code before); autoplay: tavern
  `hover 3 4` = `marked=greta#23@3,3` with her frame, `hover 5 4` = `tile@5,4`, `rclick 3 4` walks
  to 3,5 and Greta talks, through to `shop=Some("Innkeeper …")`; shop `hover 6 4` =
  `marked=tilda#3@6,3`, `rclick 6 4` walks to 6,5 and Tilda's picture and talk start; screenshots
  looked at.

- [x] Small things the last pictures showed — `bugfix/studio-small-things`

  **Goal.** Three small faults seen while the documentation's pictures were retaken.

  **Design.**
  - **Paths:** the Library tab and the home screen's *Worked on lately* print full folder paths,
    while *Kept in* writes `~`: the home folder is written as `~` everywhere the editor shows a
    path.
  - **The game's `shot`** keeps the frame's transparency: pictures of dimmed windows (a shop,
    crafting) come out partly see-through. A screenshot (autoplay's and photo mode's) is opaque.
  - **Toasts over each other:** "Game Loaded" and a level-up's toast drawn at the same place at
    the same time: toasts queue or stack.

  **Engine.** Small (`gfx` read-back or the shot's writer; the runtime's toasts).

  **Verify.** A UI test of the path's text; a shot of the shop window with no transparent pixel;
  a save loaded with a level-up waiting, in a screenshot.

  **Done 2026-11-30.** *Paths:* `editor_core::files::said_path` (the home folder as `~`, not on
  Windows), `said_text` (every path inside a message) and `typed_path` (a field's `~` read back);
  the shell's `said_path` falls back to it. Used by *Worked on lately* (and the example's hover),
  *Kept in*, the Library tab and the Overview (already through `said_path`), the Publishing page's
  folder, *Share…*'s folder and its *Written:* line, "Opened …", the status line and the toasts;
  the fields that show `~` read it back. *Shots:* the game's `shot` sets every pixel's alpha (the
  frame's blending left it below 255 under dimmed windows); photo mode already did. *Toasts:*
  they were stacked among themselves, but the "Achievement unlocked" toasts and the shown timers
  were drawn at the same top-middle place: a level-up that unlocks *Seasoned* right after a load
  covered "Game loaded". Now one stack (`Game::toasts_top`): shown timers, then achievement
  toasts, then the others; status `toasts=["text@y" …]`. *Verified:* UI test
  `shell::ui_tests::the_home_screen_writes_the_home_folder_as_a_tilde`, unit test
  `files::tests::paths_say_the_home_folder_as_a_tilde`; in the window: a project made under the
  scratch home showed `~/rustpg2d/tilde_demo` under *Worked on lately* and `~/rustpg2d/my-game` in
  *Kept in* (screenshot looked at), "Make it" with *Kept in* `~/rustpg2d/tilde-two` made the
  project in the home folder; the shop window's `shot` has alpha 255 everywhere (PIL); the rogue's
  save loaded, levelled to 5 with the level-up window answered: `toasts=["Achievement unlocked:
  Seasoned@16", "Game loaded@88", "Level 4!  +7 HP@128", "Level 5!  +7 HP@168"]` and the
  screenshot shows them one under the other; two shown timers put "Game saved" at 100, below
  them. *Not verified:* paths on Windows and macOS; the editor's messages that never reach the
  status line or toasts (the log panel, problems) still print full paths.

- [x] CI, faster and leaner — `feature/ci-faster`

  **Goal.** A pull request's checks take clearly less time, and nothing that is checked today
  stops being checked.

  **Design.**
  - **Measure first:** the time of every job and step over the last runs (*Build, lint, test*,
    *Runtime smoke*, the platform and package jobs of a release pull request): where the minutes
    go.
  - **To look at:** what the cache keeps and whether it is hit; the workspace compiled more than
    once in a job (clippy, the tests, the game's clippy for wasm32 and windows-gnu); the smoke job
    building binaries the test job built already; the apt installs; slow tests (the one that
    installs the whole starter library took a minute and a half); whether a change of documents
    alone needs the whole run; jobs that can run side by side.
  - **Rules that stay:** the required checks stay required; a release's packages are built from
    the merged commit's tree.

  **Engine.** None (`.github/workflows/`, `scripts/ci/`, perhaps tests that set up less).

  **Verify.** Times before and after on the same commit; one release-shaped run through every
  platform job; a red test still turns the check red.

  **Done (2026-11-30).** Measured first over the last pull-request runs (`gh run view --json jobs`,
  the jobs' logs). Where the minutes went: the tests themselves (about 6.5 minutes of a 10-minute
  *Build, lint, test*: everything unoptimized, so the editor's tests took 170 s, the drawing test
  61 s, editor-core's 44 s, `every_command` 39 s, the engine's 39 s); *Runtime smoke* compiling the
  editor twice (the examples' dev-dependencies change the features of shared crates, so the second
  `cargo build` compiled the engine, editor-core and the editor again: 4 + 4 minutes); and cold
  caches: `master` never saved one (its push only reports), and a pull request's cache is its own,
  so every new branch (Dependabot's, the release's) compiled everything (16 to 21 minutes a job).
  Queueing was a few seconds.

  | | before | after |
  |---|---|---|
  | *Build, lint, test*, warm cache | 7.6 to 10.2 min (the last three about 10) | 7.4 and 11.2 min (the second on a slower runner: every step 1.6 to 1.8 times longer) |
  | the tests' run (in that job) | 6.5 min | 0.6 to 1 min |
  | *Runtime smoke*, warm cache | 10 to 13 min of its own | 1.6 to 2.0 min after the test job (all green at 9.5 and 12.9) |
  | a pull request, runner minutes (warm) | about 22 | 9.4 and 12.8 |
  | *Build, lint, test*, cold cache | 16 to 20 min | 17.3 to 20.7 min (rare now: `master`'s cache) |
  | *Runtime smoke*, cold cache | 20 to 21.5 min | 1.7 to 2.1 min after the test job |
  | smoke cache / test cache | 1.1 to 1.9 GB / 0.8 GB | none / 0.8 GB |
  | release-shaped run (every job), cold | 25.6 min (#360) | 23.5 and 28.5 min (the macOS x86_64 build: 19.7 and 23.5 of them) |
  | release-shaped run, warm | 17 to 20 min (feature/studio's manual runs) | 20.7 min (the macOS builds: 14 to 15 of them) |

  Runs on `feature/ci-faster`: 46379481035 (the first change set, every platform job), 46383844247
  (cold) and 46387200529 (warm) of the profile chosen, 46389058192 and 46389190082 (`master`'s
  cache found, and missing: compiled and saved without testing), 46392049228 (a failing test turns
  *Build, lint, test* red; *Runtime smoke* still ran on the binaries), and the final state's runs
  through every job: 46394996028 (all caches of the branch deleted first) and 46399611573 (warm).

  **Decided while building.**
  - *Build, lint, test* uses the repository's dev profile (the workspace at opt-level 1, the
    dependencies at 2) without debug info. Optimizing only the dependencies (workspace at 0) took
    the tests from 6.7 to 4.8 minutes; the workspace's own code is what the tests spend their time
    in, so opt-level 1 (about 2 minutes more to compile) brings them to a minute.
  - *Runtime smoke* runs the binaries *Build, lint, test* built (an artifact, uploaded before the
    tests, so the smoke runs also when a test fails) and compiles nothing; built with the tests'
    features in one `cargo build --workspace --bins --examples`, so the tests reuse the libraries.
    Unoptimized workspace binaries were tried and are too slow for the smoke's timed steps (the
    agent smoke client timed out). One `cargo build` of binaries and examples in the smoke job
    itself was tried too (5.5 to 6.3 minutes warm, in parallel): faster to report by 3 minutes,
    but twice the runner minutes.
  - `master` fills its cache: the merge's push looks the cache up (`lookup-only`, nothing
    downloaded) and compiles without testing only when `master` has none for the `Cargo.lock`.
  - A pull request that changes only documents no check reads skips the work and reports the
    checks as passed (`scripts/ci/needed.sh`; the manual, `CHANGELOG.md`, the workflows and
    pictures are read by tests or built in, so they are checked).

  **Not done.** `cargo nextest`: the tests run in about a minute now, so running test binaries in
  parallel saves too little for a new tool. No mold or lld: Rust 1.99 links with `rust-lld` on
  Linux already. No change to the platform jobs (*Windows*, *macOS*, *Release builds*): they run
  for release pull requests only, and their caches can't be warm (a release branch reads only
  `master`'s caches, and filling those on every merge would cost a Mac and a Windows runner each
  time); the macOS builds' time varies with the runner (the same build took 7 and 19 minutes).
  Apt installs (20 seconds) are left as they are. **No CHANGELOG entry yet:** an `## Unreleased`
  section holding only *Maintenance* fails the editor-core test
  `the_changelog_is_cut_into_releases_and_the_news_counted` (*What's new* leaves *Maintenance* and
  *Engine* out, and the test wants every release to say something); the entry goes in with the
  next creator-facing change, or after `manual::releases` skips a release with nothing to show
  (a Rust change, not made without the maintainer's word).

- [x] Library updates — `feature/dependency-updates`

  **Goal.** The crates the engine and the editor are built on are current, each update looked at
  and tested, not taken blindly.

  **Design.**
  - **Dependabot's open pull requests:** #357 (postcard, lz4_flex, anyhow, zip) and #359
    (pollster 1.0) passed; #358 (glam 0.30 to 0.34) fails to build.
  - **glam 0.30 to 0.34:** glam's changelog read for what replaced the removed constructors, `gfx`
    moved over; `scalar-math` stays (the vertex layout needs unaligned `Vec4`).
  - **postcard and lz4_flex** write the maps: the compat tests and the golden pictures decide.
  - **The rest of the tree:** `cargo update` for what Dependabot's groups leave, majors nobody
    proposed read once; wgpu, winit and glow stay at egui-wgpu's versions.
  - **Dependabot's rules:** glam (and the other crates `gfx` took over from macroquad) grouped or
    limited so a major comes as one pull request that is expected to need work.

  **Engine.** `crates/gfx` (glam's new names); otherwise versions only.

  **Verify.** The whole gate with the golden and snapshot pictures, the web build, one
  all-platform CI run; frame times as before.

  **Progress.** 2026-11-30, on the branch (not pushed yet):
  - **glam 0.30 to 0.34:** 0.31 made matrix methods take `&self` and dropped `Vec2::angle_between`,
    0.33.2 moved the view and projection constructors into the `camera` module (deprecated on
    `Mat4`), 0.34 removed the old ones; the code used only `Mat4::orthographic_rh_gl`,
    `perspective_rh_gl` and `look_at_rh` of those (`gfx/src/batch.rs`, `camera.rs`), now
    `glam::camera::rh::proj::opengl::{orthographic, perspective}` and
    `glam::camera::rh::view::look_at_mat4`. kira already used glam 0.34, so the tree has one glam
    again. `scalar-math` kept.
  - **The proof:** `camera::tests::matrices_stay_the_same` pins the screen's projection (three
    sizes), the models' orthographic cameras and two 2D cameras with the values glam 0.30 gave
    (committed first, passing on 0.30): all bit for bit the same on 0.34 except the perspective
    camera, which nothing draws with, one unit in the last place off at 60 degrees (glam now takes
    the cotangent as cos / sin, 0.30 as 1 / tan). `house.png` and the editor's
    `crates/studio/tests/golden/*.png` pass unchanged with `RUSTPG2D_GPU_TESTS=1`.
  - **The others:** pollster 0.4 to 1.0 (`block_on` as before); lewton 0.9 to 0.10 (a major nobody
    proposed: the example's 15 Ogg files decode to the same samples, hashed before and after; it
    drops smallvec 0.6 and maybe-uninit from the tree); `cargo update`: postcard 1.2.0, lz4_flex
    0.14.2, zip 9.9.0 (on macOS it brings nix 0.32 beside gilrs' 0.31: harmless), anyhow 1.0.105
    and the lock file's other patch releases. The compat tests load 0.35's maps, definitions and save.
  - **Left:** glow 0.18 (stays with wgpu's), matchit and walrus-macro (pinned by axum and
    wasm-bindgen-cli-support); wgpu, winit, egui's crates and wasm-bindgen 0.2.130 unchanged.
    No other direct dependency has a newer major.
  - **Dependabot:** a group `gfx-platform` (glam, fontdue, quad-rand, image, kira) takes their
    major and minor versions (a 0.x minor breaks too) into one pull request expected to need
    porting, before the routine `cargo-minor` group, which keeps their patches; wasm-bindgen's
    crates move together.

  **Verify (done).** clippy (workspace, wasm32 game, windows-gnu game), `cargo test --workspace`
  with `RUSTPG2D_GPU_TESTS=1` (all pass), the release build (strong glibc needs at most 2.34), the
  web build and the exported example in headless Brave (title over the village, the character
  creator's 3D figures), the smoke script (all checks), the editor's map and character tabs and a
  game shot in the village looked at. Frame times in the village, release game, vsync off, six
  runs each interleaved: idle 0.8-0.9 ms before and after, walking 0.7 ms both, draw 0.3-0.4 ms
  both. **Not yet:** the all-platform CI run (needs the branch pushed).

- [x] The library, easier to find and to take from — `feature/library-take-many`

  **Goal.** A creator finds the library at once and takes many things in one go: "all spells of
  level 3 into my game".

  **Design.**
  - **Finding it:** an entry in the menu bar, *From the library…* at the top of the Project
    browser and on every kind's page (opens the Library tab filtered to that kind); the Overview
    names it.
  - **Filters by what a kind is about:** a spell's level, school and classes; an item's kind and
    rarity; a monster's challenge rating and type; drawn from the definitions' own fields through
    the field schema, so a kind gets its filters without code of its own.
  - **Tick all shown / untick all**, a count of what is ticked, and *Add N to the project* as
    today (with what they need, as one step of the history).
  - **Script and agents:** the script's `library` words and the agent tools take the same filters.

  **Engine.** None (`editor-core/src/library.rs`, `studio/src/librarypage.rs`).

  **Verify.** A UI test (spells filtered to level 3, all ticked, added: the project has exactly
  those, undone in one step); in the window the same by hand; a library of several thousand
  assets stays quick.

  **Done 2026-11-30** (approved by the maintainer the same day). **Built:** *Assets › Asset
  library* (the command `assets.library [KIND]`, **Ctrl+L**: it was free), *From the library…* at
  the top of the Project browser (the *Asset library* row left the *Game* group of pages: the
  button sits above all the kinds, where assets are looked for), *Add from the library…* on every
  kind's page (and the empty page's *Take some from the asset library*, the Overview's *Somebody
  to talk to*) opening the Library tab on that kind, the Overview's *Ready-made assets* with *Open
  the asset library*. The filters are one table, `editor-core/src/libfilter.rs` `FILTERS`: per kind
  the fields that filter, as a JSON pointer into the definition and how it reads (a value; its
  first word; set or not; which of some fields hold something; the id's start), labels and value
  words from the field schema (a variant's label, "0 (a cantrip)" from the help's "0 = …", a
  field's label), a test that every pointer is a field of its kind. Spells: level, school, class,
  concentration, ritual; items: kind (weapon, armour, magic, used up, food, poison, tool, money,
  teaches a spell, seed, light, bag, furniture), rarity, magic, worn on, weapon category;
  characters: challenge rating, type (the SRD type's first word), size, hostile; props: does
  (holds things, locks, door, gives light, sat or lain on, gathered, farm plot, climbed, trap,
  building, counter); sounds: sort (music_ / amb_ / fanfare_ / else effect: no field says it);
  3D models: piece for, playable; recipes: station. Values offered = those the library's assets
  of the kind have (a value left out of a file is the schema's default), with counts, in their
  own order (a choice's variants, numbers by size with "1/4" as a quarter, else by words); a filter
  of up to 12 values is a row of buttons, more is a list (challenge rating). Filters combine with
  "and" (`LibQuery`, shared by the tab, its words and the agent tools). The values are read with
  the list, once a library change (`LibAsset::facets`, from the same serialisation the names came
  from), the kind's offers once a kind change. *Tick all shown* (what the project hasn't, also
  further down), *Untick all*, "N shown of M spells", *Add N* = `Workspace::library_add_many`: one
  step, what the project has under the same id is left out and said. **Decided:** one value per
  filter (levels 1 to 3 at once was left out: the maintainer's example is one level); number
  fields as a choice of the occurring values (spell levels and challenge ratings are few and
  read better as words than as a range); the list is drawn only where it is in view
  (`show_rows`, rows of one height), which also removed the cut at 400 rows a kind; no job on a
  thread (adding is quick, see below). Agent tools: `library_list {kind, filters, only_new}` starts
  with the kind's filters and their values; `library_add {kind, filters}` adds all they pick.
  **Verified:** tests `libfilter::tests::every_filter_reads_a_field_of_its_kind`,
  `the_starter_library_offers_its_values_and_the_filters_combine`,
  `library::tests::many_library_assets_are_added_as_one_step`, the UI test
  `librarypage::ui_tests::all_the_level_3_spells_are_ticked_and_added_as_one_step` (a scratch
  library of levels 1 to 3: Spells, Level: 3, Tick all shown, Add 3: exactly those with the
  sheet one's icon is on, one undo), the other Library tab tests, `every_command`, the coverage and
  docs tests; `mcp_smoke` lists the level 3 spells and adds them by filters. In the window
  (scratch library with the starter library installed): the example's copy got the 20 level 3
  spells it lacked (it had Fireball) by Spells › Level: 3 › Tick all shown › Add 20, 42 assets
  with what they need in 155 ms, its spells file then held exactly the library's 21 level 3
  spells; one *Edit › Undo* gave back its definitions byte for byte; an empty project got all 21.
  The menu entry, Ctrl+L, the browser's button, a kind's page's button and the Overview's line were
  clicked. Speed: the starter library (2,681 assets) is read with its filters' values in 96 ms,
  a library of 6,991 (its spells and items six times) in 144 ms, once; the tab showing all of
  them draws at 55 to 60 fps (before the list was drawn only in view: 10 fps); 125 spells were
  added in 223 ms. **Not verified:** the tab on Windows and macOS; copied pictures of what an undo
  took back stay in the project's folders (as for one asset before; the clean-up finds them).

- [x] Wares on the counters — `feature/wares-on-counters`

  **Goal.** "Some wares on the counters throughout the whole village map would bring more life to
  the game": what each seller sells lies on their counter or stall.

  **Design.** Content only: wares as scenery on the counters' tiles, built by the figure kit from
  the items' models; the tavern and the maps with a fireplace or hearth left for later (another
  branch was changing them).

  **Engine.** None.

  **Done (2026-11-30).** *What content could do:* a decoration of a prop with a 3D model is drawn
  from that model with its origin in the middle of the prop's hitbox, and the model is drawn as
  built: geometry above its origin stands that high (the wall torch already hangs this way). So a
  model whose things lie at the counter's height, on a prop with a 32 x 32 hitbox, placed with the
  counter's feet, lies on the counter's top. Its footprint is a point (smaller than 1.25 tiles) on
  the counter's front edge, so the iso order puts it after the counter's box and after the keeper
  behind it (nearer the viewer by depth), before whoever stands at the counter. Scenery has no
  uid, is never framed by the mouse (`Game::reacts` asks entities), and a prop that isn't solid
  stops neither walking nor E or a click across the counter (`talked_across` asks the counter's
  tile). A model whose lowest point is off the ground casts no ground shadow (the engine's rule),
  right for things on a table. The 3D stalls of the village already show wares in their models
  (cabbages, pumpkins and tomatoes; a tray of fish on ice and a basket; loaves, rolls and a jug),
  so they got little. *Decided:* groups instead of single items (one ware = three to six things,
  one prop, one model, one pose a facing: eleven definitions where single items would have been
  about fifty, and a counter tile costs one pose), tried on Tilda's counter first and looked at.
  The kit's new `wares.py`: every thing lies as the engine lays a dropped item (`how_it_lies`
  ported: long along the top, flat on its face, the rest standing as built), turned a little each,
  a quarter larger than in the hand like items on the ground, raised to the surface (`COUNTER` 20
  px: the `counter` block; `STALL` 28 px: the stalls' tops, measured on their models: 27.5 to
  28.5 px); every ware model `stand` 64, `height` 32 (the gear's voxel = half a world pixel). Torches
  for sale don't burn (their flame left out). The wares sell what the shops' stocks hold: Tilda
  (`wares_travel` lantern, small pack, two torches, a bandage; `wares_tools` hammer, tongs, dagger,
  wheat and pumpkin seeds; `wares_clothes` green and red tunics, leather cap, iron helmet;
  `wares_scrolls` Fireball tome, two scrolls, healing potion, antidote; `wares_apples` a basket of
  apples, two apples, carrot and wheat seeds), Bram (`wares_bread` two loaves, a festival loaf, a
  basket of rolls; `wares_pies` two apple pies, flour, a loaf), Wren (`wares_potions` two healing
  potions, antidote, alchemist's fire, antitoxin and acid vials; `wares_herbs` mortar, two bunches
  of herbs, two mushrooms, a bandage), the stalls (`wares_fish_stall` two trout and a grilled one,
  `wares_bread_stall` a loaf and an apple pie). Counter wares snap 32 (placed like the counter);
  stall wares snap 0, placed at the stall's front edge (fish stall 1288, 704 on its free right part;
  bread stall 1261, 896 in front of its loaves). Laid out: shop (Tilda at 6,3) on the counter row 4
  at x 1 travel, 2 clothes, 4 tools, 8 apples, 10 scrolls (5 to 7, in front of her, free); bakery
  (Bram at 4,4 from 09:00) row 5 at x 2 bread, 6 pies, 7 bread turned a quarter (4 free); apothecary
  (Wren at 5,4) row 5 at x 3 potions, 7 herbs, 8 potions turned (4 to 6 free); the produce stall left
  as its model is (full). `apply.py` writes the wares' props (`give_wares`); their pictures rendered
  from the models (`assets.render_prop`); German names; sent to the starter library; the kit built
  in full once (`manifest.json`). The smithy has no counter (Brom sells from his own list), so it
  has none. *Found:* (1) a counter in front of the hero is cut down to a stub when the hero stands
  behind it (`iso::hides`); the wares on it stay at the counter's height and float over the stub.
  Tilda's counter can't be got behind (the row runs wall to wall); the bakery's and the
  apothecary's can (their ends are open), so walking behind them shows it. (2) A stall turning
  see-through over the hero behind it fades alone: its wares stay solid. Both need the engine: the
  smallest generic addition would be scenery that *stands on* what is under it (a decoration whose
  hitbox lies on a block or a 3D prop takes that thing's cut-down height and its see-through
  cover), or a height for decorations of models (`raised` px, the counter's then dropping to the
  stub's) which would also let one ware model serve counters and stalls. *Verified:* game pictures
  of the shop, the bakery, the apothecary and the two stalls before and after at 12:00 and the
  market at 23:22 (the manual's `game-night`), crops enlarged; the pointer over every dressed
  counter tile frames the tile or the keeper, never a ware (`marked=`); E across the shop's,
  bakery's and apothecary's counters and a right-click on Tilda's counter tile reach the keeper
  (her shop opened); walking along the shop's counter and through the market as before; the hero
  behind the bread stall still makes it see-through (`cover=1`); frame times in the village and the
  shop without vsync the same before and after (village 1.2 ms, draw 0.6 ms; poses 600 to 604); the
  editor's map view of the village shows them; the manual's `banner`, `game-dialog`, `game-night`
  and `game-items` taken again (the stalls in them). The tavern's counter is left for later (row 4,
  x 1 to 6, Greta at 3,3).

  **Wares follow their counter (2026-11-30, `bugfix/wares-follow-their-counter`).** The
  maintainer approved the engine addition for the two flaws found above, and drinks for the
  tavern. *Engine:* no field, nothing in the formats: what stands on what is worked out every
  frame from where things are (`Game::supports`). A prop that isn't solid, not a block and not
  flat, whose 3D model is in the air (`Models::in_the_air`: a still model without a ground
  footprint, the rule that already decides its missing ground shadow), stands on the block or the
  grounded 3D prop whose footprint holds the middle of its own hitbox (where its model stands).
  While that block is cut down in front of the hero (`Game::block_cut`, factored out of
  `draw_block`) it is drawn `block - STUB` world pixels lower (its upright camera moved by that
  height times `iso::HEIGHT`), on the stub; it is drawn with the lower of its own and its support's
  see-through alpha, so it fades with a stall. *Decided:* lowered rather than hidden (both tried
  and looked at in the bakery: hidden leaves a bare stub and the wares pop away; lowered keeps
  them on the counter, as if it were lower); the middle of the hitbox, not the feet, picks the
  support (a counter ware's feet lie on the edge between two counter tiles, its middle on one;
  a stall ware's middle lies inside the stall's 24 px deep row). A torch on a wall stands in front
  of the wall, not on it, and isn't touched (the mine's six torches: `on_top=-` from eight places,
  walls cut in five). Status `on_top=PROP@X,Y>UNDER:stub|ALPHA,…` (`|` between). *Tavern:* the kit's
  `wares_drinks` (two mugs of ale, a tankard, a pitcher, a bottle) and `wares_supper` (a board with
  bread and cheese, a bowl of pumpkin stew, a grilled trout: Greta sells ale, bread, cheese, stew,
  grilled trout, pie), built, applied, pictures rendered, German names, in the starter library.
  *Verified:* GPU test `crates/engine/tests/on_top.rs` (the bakery from behind and in front, the
  bread stall from behind and in front; it fails on the code before: no follower); game pictures
  of the bakery (hero at 1,3), the apothecary (1,3) and the tavern (5,3, a scratch copy) from behind
  their counters, the wares on the stubs; the bread and fish stalls with the hero behind them
  (`on_top=…:0.35`, the wares faded with the stall).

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
  With *An icon for every item* / *Items on the ground are 3D* (0.36.1) every item has a model: 224
  in the example, 703 in a game that takes the whole library.
- **One thread does everything in the game.** Threads exist only in the editor (export, packs,
  the project file, art jobs, the agent server, file dialogs) and for one sound decode. The drawing
  context is thread-local (`gfx`), Rhai is used single-threaded, and the web game has no threads
  at all: what is moved off the main thread must also work spread over frames.
- **Big single files and objects.** `Game` has about 150 fields and `runtime/mod.rs` 4,900 lines;
  `WorldState` about 80 fields; the editor's `shell.rs` 6,900 lines, `mapview.rs` 4,200. CLAUDE.md is
  130 KB, most of it one paragraph of the editor's script words.
- **Tools that trip:** see *Weak spots* below (three agents hit two of them on one day).

- [ ] Measured first: a profile of loading and of a frame — `feature/perf-baseline`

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

- [ ] Loading: only what is needed, and not one after the other — `feature/loading`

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

- [ ] Work beside the frame: what threads are for, and what not — `feature/background-work`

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

- [ ] Scaling: the loops that touch everything — `feature/scaling`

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

- [ ] Easier: the ways in and the long ways round — `feature/easier`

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
    the fields and events (0.36.0's behaviour presets as library templates were planned in part
    8: check what exists and what creators still build by hand).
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

  **Engine.** None expected (`studio`, `editor-core`, the library's templates, the manual).

  **Verify.** The ten tasks again, counted; UI tests for the recipes; the user's own pass.

- [ ] Weak spots and pitfalls — `bugfix/weak-spots`

  **Goal.** The things that bit during 0.36.0 and 0.36.1, and the ones a reading found, mended
  or fenced.

  **Design.**
  - **Tools that trip (seen 2026-11-30):** the `starter_history` example reads every local
    branch (`git log --branches`) and writes other branches' unmerged work into the history:
    it takes the current branch and the tags only. Opening `assets/starter_library` as a
    project and saving rewrites its `project.ron`: saving leaves a file alone whose content
    means the same (or the starter's `project.ron` is brought up to date once). A CHANGELOG with
    only *Maintenance* under *Unreleased* fails `the_changelog_is_cut_into_releases_and_the_news_counted`:
    a release with nothing for creators is allowed. The figure kit's full build takes 20 to 30
    minutes for any change: built per file by what changed (hashes per output in the manifest).
  - **"The game never panics on bad data":** about 90 `unwrap` / `expect` / `panic!` in
    `runtime` and `render` outside tests: each read; those that bad data, a missing file or a
    script can reach become a logged error. A fuzz-like test: the example with random
    definitions' fields emptied, ids broken and files missing must start, enter each map and
    play ten seconds.
  - **Scripts:** a script may run 2,000,000 operations per call: a slow hook each frame is a
    slow game with no hint why. Time per function in `RUSTPG2D_PERF` and in the Play tab's
    Console; a warning in *Script errors* when one call takes more than a few milliseconds.
  - **Save games:** `WorldState` is one RON document with about 80 fields, each new one needing
    its serde default by hand; a test that every field of a 0.35 save and of a save from each
    release since loads exists for 0.35 only: a save of every release kept as a fixture, and a
    round trip (save, load, save: equal) on the example after ten minutes of autoplay.
  - **Memory:** every model, and the pictures of every sheet, stay loaded for the game's life;
    the atlas has a size limit (`model_atlas_mb`), the rest has none: measured on the stress
    project, with *Loading*'s on-demand as the cure and a way to let go of a left map's assets.
  - **Big files:** `Game`'s 150 fields and the 4,900 lines of `runtime/mod.rs`; `shell.rs`'s
    6,900: no rewrite, but the parts that every change touches and that conflict in merges (the
    `Shell` / `Viewer` field lists, `run_script`'s one `match`, `Game::status`) get a shape in
    which two branches can add a line without meeting (a table or a registration per module).
  - **Tests that depend on the machine:** the golden pictures' tolerances, clock-timed UI tests
    (one flaked on CI in 0.36.0), tests that install the whole starter library: listed, timed,
    and the timed ones made independent of the clock.
  - **Dependencies:** wgpu, winit and egui move together by hand; what happens when egui moves
    to a wgpu the engine's shaders don't pass is written down as a procedure (a branch that
    tries the next egui each release of it, as *Library updates* did for glam).
  - **Platforms nobody runs daily:** Windows and macOS are checked at releases only, the web by
    one headless run: the smoke run on a release's Windows and macOS packages in CI (they start,
    a map draws, `status` prints) instead of by hand.

  **Engine.** Small and scattered (error handling, timing, tests, tools).

  **Verify.** Each bullet names its test or run; the fuzz-like test in `cargo test`.

## 0.37.0 — Learning

A way in for new creators: tutorials and small games to learn from (moved from 0.35.0 on
2026-11-23, and behind *The Studio* on 2026-11-26, so that they teach the new editor).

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
  - **Guided tours:** each tutorial is also a tour inside the editor (0.36, *Help and guidance*:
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
  index of community packs: a pack source (0.36, *Library and sharing*) kept in a repository,
  preset in the editor beside the official one, with the rules for getting a pack listed.

  **Engine.** None. These are the user's settings and decisions.

  **Verify.** None.

## 0.38.0 — Everywhere

Touch screens, phones, Steam and signed downloads. The engine lines below name the platform layer
of 0.36 (`crates/gfx`: winit, wgpu), which replaced macroquad.

- [ ] Touch controls — `feature/touch`

  **Goal.** The game plays on touch screens: tablets, phones in the browser, and touch laptops.

  **Design.**
  - **When:** `settings.touch` is `auto`, `on` or `off`; `auto` switches on at the first touch.
  - **Controls:**
    - a virtual stick on the left half;
    - buttons: attack, interact, menu, plus configurable ones;
    - tap a tile to walk there and interact (right-click does this for the mouse today);
    - tap a UI row to click it;
    - long press = right-click;
    - pinch to zoom in photo mode.
  - **Look:** buttons in the skin's style.

  **Engine.** `runtime/input.rs` (the touch events of `crates/gfx`), `mouse.rs`, UI hit tests;
  autoplay `touch X Y`, `touchhold`, `swipe`.

  **Verify.** Autoplay touch commands: walk, talk, fight, shop and menus; screenshots of the
  buttons; `status` prints `touch=`.

- [ ] Mobile web — `feature/mobile-web`

  **Goal.** Web exports work on phones.

  **Design.**
  - **Phone basics:** touch (from above), a full-screen button, a web manifest (installable, with
    the icon), a landscape hint, UI scale for small screens, sound unlocked by the first tap.
  - **Download size** (moved from the backlog): today `data.pack` is fetched whole before the
    game starts, and the 3D models are 29 of the example's 46 MB.
    - Models become separate files, fetched on map enter (the player's model and those of the
      map's characters) and when a character first needs one.
    - `data.pack` keeps everything else and shows its download progress.
    - Desktop stays as it is.

  **Engine.** `sys.rs` (web), the web files of the export (`web/`), `release::export_web`, model
  loading in `render/model.rs`.

  **Verify.** Headless Brave with a phone viewport and touch emulation: start, walk, talk.
  Measure the start download size before and after.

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

- [ ] Android export — `feature/android`

  **Goal.** Games as Android apps.

  **Design.**
  - **Runner:** the game on Android through winit's `android-activity` and wgpu (Vulkan, GLES
    for older devices), packaged by `xtask` in CI; check the tools of the day when it starts.
  - **Export:** writes an APK / AAB with the game's `data.pack` in its assets, the icon and the
    app id, signed with the creator's keystore.
  - **Controls:** touch, from above.
  - **iOS:** stays in the backlog (it needs a Mac and an Apple developer account).

  **Engine.**
  - `sys.rs`: Android paths (saves in the app's data folder);
  - `release.rs`: `Platform::Android`;
  - a CI job.

  The riskiest item of the road. If it grows too big, it moves after 1.0.

  **Verify.** The example on an Android emulator (`emulator -no-window`, `adb exec-out screencap`):
  start, walk, save, load.

## 1.0.0 — Stable

The promise creators need for a commercial release: what works with 1.0 keeps working through
1.x.

- [ ] Format review and the migration chain — `feature/format-freeze`

  **Goal.** Every format is versioned, and every change from here on comes with a migration.

  **Design.**
  - **Versions:** every file format gets a version number: `project.ron` (`format`), the defs
    files, maps (`FORMAT_VERSION` exists) and saves (`WorldState.version` exists).
  - **Migration chain:** `migrate.rs` gets one step per format change (N → N+1), run on open with a
    backup and a report. Save games get their own chain at load.
  - **Review before freezing:** every format is reviewed once. Pre-1.0 leftovers kept only for
    compatibility (the legacy `body` of `Appearance`, `EntityV1`) become migration steps where a
    conversion can replace them.
  - **Old versions:** decide which pre-1.0 versions 1.0 still opens. The default is: projects of
    0.36 and later through the migration chain (0.36 removed every older converter and opens 0.35
    projects through one conversion). Confirm with the user.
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
    Windows, macOS, web, and Android if shipped;
  - performance on big maps;
  - the manual read through, with every screenshot current;
  - the problems list empty for the example and the samples.

  Release candidates (`1.0.0-rc.N`) follow until nothing blocks; then 1.0.0.

  **Engine.** Fixes only.

  **Verify.** The checklist above, recorded in the release pull request.

## Backlog (unscheduled ideas)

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
- **iOS export:** needs a Mac and an Apple developer account; after Android (0.37).
- **RPG Maker MV / MZ importer** (moved from 0.32, 2026-11-16: R(ust)PG2D follows the SRD rules,
  not the JRPG model): maps and art through the tile converter, the database mapped onto SRD
  definitions where it fits, events onto triggers; the RTP's files skipped (licensed for RPG
  Maker only). The full design block is in git history (ROADMAP.md, 0.32.0).
- **Vehicles:** a boat, a ship, an airship over the world map; a world-map mode with a smaller
  character and a different scale.
- **Gamepad remapping in the editor's play panel** (the shortcut sheet went into 0.36, *The
  shell*).
- **An assistant inside the editor** (left out of 0.36): a chat panel that works on the project
  through the agent tools. Needs a decision on whose account and key it uses; the agent server
  for outside agents exists.
- **Linked structures** (left out of 0.36): placed copies of a structure that follow when the
  structure changes. Structures are stamps today; this needs the map to remember what was placed.
- **Skinning on the GPU** (left out of 0.36): figures are skinned on the CPU and cached in atlas
  pages; with wgpu the skinning could move into a shader.
- **Consoles:** need publisher programmes; not planned.
- **Visible helmets, hats, backpacks and quivers** (moved from 0.20.0):
  - item models on the head and back bones of the 3D characters (`HoldStyle::Head` / `Back`;
    `Gear` with head and back items);
  - placed in `render/model.rs` like held items;
  - needs new Meshy item models (about 33 credits each; ask first);
  - the full design block is in git history (ROADMAP.md, 0.20.0).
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
  - tile variants per season (autumn / winter tiles without repainting);
  - crops by season and snow in winter;
  - a *Season is* condition and `season()`;
  - the full design block is in git history (ROADMAP.md, 0.20.0).
