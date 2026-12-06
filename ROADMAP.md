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
   2026-12-01) and a world to explore (corpses, a world map, round ground), then the world drawn in three dimensions
   with the isometric look kept (a 3D scene with a depth buffer instead of pictures sorted by
   hand, and shadows that follow the sun, with the known weak spots mended: 0.39.0, the user's requests of 2026-12-04 and 2026-12-05; not released on its own), then finer
   shapes (round buildings, better heads and more builds for the figures, controllers leaving, the new name R(ust)PG, a bed's long rest and the weak spots that remained: 0.40.0, released with 0.39.0's work), then a way in for new creators,
   then the platforms
   (*Shipping*: Steam and signed downloads, just before 1.0.0; mouse and keyboard only, no
   controllers, touch or phones: the user's decisions of 2026-11-23 and 2026-12-01).
6. **1.0.0:** the formats freeze.

Behind us: everything up to *A world to explore*, the last six released as pre-releases
(`v0.35.0-alpha.1`, *A New View*: the isometric view and visual scripts; `v0.36.0-alpha.1`, *The
Studio*: the new editor and platform layer; `v0.36.1-alpha.1`, *Finishing touches*: what testing
the Studio by hand turned up; `v0.36.2-alpha.1`, *Solid ground*: loading, scaling, memory, the
weak spots, dark rooms and lit windows; `v0.37.0-alpha.1`, *A new look*: the smooth renderer, the
world's painted art, finer voxel figures, the painted interface, maps and the journal on
parchment; `v0.38.0-alpha.1`, *A world to explore*: lootable corpses, world maps with travel,
encounters and vehicles, plugin keys, round ground). Their record is [CHANGELOG.md](CHANGELOG.md); how the result works and why, with
what is still open (*Known gaps*), is [Documentation/architecture.md](Documentation/architecture.md);
the notes written while they were built are in git history (`ROADMAP.md` before its clean-ups of
2026-11-30 and 2026-12-05).
Next: *In three dimensions* (0.39.0).

Each version has a theme, and items may move between versions.

Almost every item below changes the engine. The user agreed to the direction with this roadmap,
and each item's *Engine* line names the addition. When an item starts, confirm its details with
the user in a short plan before changing Rust code (CLAUDE.md, *Content first*). Build whatever
can be content as content: the library and example parts of each item.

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
of this release: "Maybe later, not in 0.39.0", the user, 2026-12-06; *Backlog*).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

**No release of its own** (the user, 2026-12-06: "We won't release 0.39.0. We'll wait until 0.40.0 is
finished."): its work is on `master` (pull request #419 and the weak spots' #408 to #418) and is
released with 0.40.0; the CHANGELOG's *Unreleased* carries both until then.

**How it lands.** All at once (the user, 2026-12-06: "Let's do it all at once"): one long-lived
branch, `feature/three-dimensions` (from the study's branch, AGENTS.md), as *The Studio* was
(`feature/studio`). Every part below is a commit on it, not a pull request of its own, and the
branch merges into `master` once, when `3d-cleanup` is done. A draft pull request for CI is opened
when the user says so. Until `3d-cleanup` the old drawing stays the default and the new one is
switched on by the environment variable `RUSTPG2D_3D=1` (the web game: `?3d=1`): the kept
pictures and the tests hold with it off, nothing of it is a setting that ships. `master` is
merged into the branch from time to time; what isn't 3D work (*The weak spots*, fixes) still
reaches `master` by its own short branches. Read wgpu's documentation for what each part uses
before writing it (shadow maps, depth formats, what WebGL2 lacks): the session's knowledge of it is
not to be trusted.

**The user's answers to the study** (2026-12-06):
- **Build the release:** "Yes".
- **The web game and software adapters** (lavapipe, SwiftShader, WARP) start without smoothing and
  without shadows; the player's Options offer *Shadows* and *Smoothing* as two settings: "Okay".
- **Props that are flat pictures** stay upright cards during the drawing parts and are replaced by
  models afterwards, in this release ("Let's replace them later in 0.39.0": the item *The picture
  props become models*).
- **A view that turns:** "Maybe later, not in 0.39.0" (*Backlog*).
- **How it lands:** "Let's do it all at once" (above).

The last item, *The weak spots*, is not part of the 3D work: it mends what *Known gaps* lists
(the user's request of 2026-12-05), in small pull requests beside and after the parts.

- [x] A study: the village in 3D beside the village today — `feature/3d-study`

  **Goal.** The user sees the same view of the village drawn both ways and decides, with the
  frame times beside the pictures, whether the release is built and how.

  **Design.**
  - **A second way of drawing behind a switch** (an environment variable, not a setting; nothing
    of it ships): an orthographic camera at the view's angle and scale, a depth buffer, the
    ground pass of today with a flat shadow receiver over it (the ground as a mesh is its own
    part), buildings, props and trees as their meshes drawn live, figures as today's cached
    pictures on upright cards (their skinning is a later part).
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

  **What it found** (2026-12-05; the pictures in the main checkout's `target/3d-study/`: the
  square, the street, the pond, a wall with the faded house, the forest in a fight, old / new /
  difference, the square at 2560 x 1440, the hours 7, 12, 18 and 23, shadow crops):
  - **The look is kept:** every mesh lands on its picture's pixel (a test pins the camera against
    `View::to_screen`); the pictures differ in shadows and light only (> 32 of 255 on 9 % of the
    square's pixels with the sun of the hour, 3 % with today's sun). Today's key light (from the
    south) and the baked shadows (from the west) never agreed; with the hour's sun they do.
  - **Frame times** (release, `RUSTPG2D_PERF=1`, the square): the user's NVIDIA card 1280 x 720
    0.8 ms in 3D (MSAA 4x, shadows) against 1.3 ms today, 2560 x 1011 2.1 against 1.7 ms; the
    stress project 3.6 against 3.4 ms (the update dominates); lavapipe 76 ms against 38 (MSAA
    about 18 ms, the shadow map about 17 ms; both off 42 ms); the web game on the card 1.0 against
    1.3 ms, on SwiftShader 159 against 102 ms (both off 116 ms). MSAA over a supersampled target:
    the same edges, 0.3 to 0.7 ms less.
  - **Memory:** the 3D adds 3.5 to 6.5 MB of meshes and 42 to 48 MB of targets at 720p (with
    the 2048² shadow map); the atlas pages it frees come with skinned figures (2 to 3 pages of
    16 MiB).
  - **Wrong in it:** the fading house drawn as a dither, still casting its shadow; a figure
    standing inside a prop (an NPC in a sack on the square) hidden by the prop's mesh where
    today's sort draws it in front; lit windows off; projectiles, effects, the hit flash, crops
    and beds drawn under the scene; faint stripes on south walls with today's sun; a hanging sign
    on the bakery's wall shown in 3D and not in 2D. Fight marks, the weather, the light map and
    the grade work over the scene as today; the editor's map view was untouched.
  - **The modules** `gfx::scene` (meshes kept on the card, instances, a depth buffer, a shadow
    map, MSAA or a supersampled target) and `render/scene3d.rs` (capturing today's draw calls into
    the scene) are what `3d-scene` starts from.

- [x] The scene: a camera, a depth buffer, still things drawn live — `feature/3d-scene` (on `feature/three-dimensions`)

  **Goal.** Buildings, props, trees, scatter and items on the ground are meshes in one scene; what
  stands in front of what is the depth buffer's answer.

  **Design.**
  - **Starts from the study's modules:** `gfx::scene` (depth targets, mesh buffers kept on the
    card, instanced drawing, a shadow map, MSAA) and `render/scene3d.rs` (today's draw calls
    captured into the scene), grown into the engine's scene pass behind `RUSTPG2D_3D=1`; the old
    drawing stays the default until `3d-cleanup`. Culling stays the runtime's loop over what
    stands in the view.
  - The engine's scene pass replaces the pictures of still models: no pose, no page, no density
    step for them; zooming draws the same meshes.
  - What the depth order did by hand goes through depth: joined buildings (`Model::occluder`,
    `shadowless`), props behind walls, `PropDef.picture_offset`'s order.
  - Roofs and walls that fade or are cut away when the hero is inside or behind
    (`iso::hides`, the fade): a fade value per instance; faded solids drawn after the opaque
    ones, blended, without writing depth, casting no shadow (the study's dither looked heavier
    than today's fade).
  - Flat pictures (picture props, decorations, held things that stayed pictures) as upright
    cards in the same scene, writing depth, so nothing is sorted apart. A card's depth is its
    feet's, so a figure standing inside a prop is drawn in front of it as today.
  - Lit windows, projectiles, effects, the hit flash, crops and beds drawn in the scene, not
    under it; the light map, the weather, the fight's marks and the grade keep working over it.
  - The editor's map view and the Play tab draw through the same pass (the switch on), picking
    by what is drawn.

  **Engine.** `crates/gfx` (`scene.rs`), `render/scene3d.rs` (the scene pass), `render/mod.rs`,
  `render/model.rs` (still models), `render/iso.rs` (order, hiding), `building.rs`, the
  editor's map view (`scene.rs`).

  **Verify.** With the switch on, pictures beside today's: the square, the street, behind a
  house so the fade shows, a fight with a spell's effect, the map view in the editor, the Play
  tab; frame times on the square as in the study; with the switch off the kept pictures, every
  test and the smoke run unchanged.

  **Built (2026-12-06, on `feature/three-dimensions`).** What is drawn flat while the scene
  collects (arrows, flying spells, the hit flash, a figure in a bed) is kept by `gfx` as
  triangles and placed in its anchor's upright plane; a flat thing's depth follows the depth
  order (`card_bias`: in front of earlier flat things it covers and of a box it stands in, behind
  later boxes, 10 to 48 world pixels toward the camera), so the goblin on his sack looks as
  today; faded props and blocks are drawn last, blended once, still casting their shadow (the
  coordinator's choice of 2026-12-06: a house's shadow stays while the hero is behind it); lit windows'
  panes are marked in the screen's alpha against the scene's depth; a 3D prop's drawn rectangle
  (hover, the fade's cover) comes from its mesh's box; the editor's map view and the Play tab
  draw through the pass; a software renderer and the web game start without MSAA and shadows.
  Pictures in `target/3d-scene/` of the main checkout. Left for later parts: the picture
  props' own shadows without the shadow map (`3d-light`), the editor's picking still by the
  hitbox guess (as today, in both ways), the night's moonlight on walls (`3d-light`).

- [x] Figures: skinning on the card — `feature/3d-figures` (skinning on the GPU, once a backlog idea)

  **Goal.** Characters, monsters and what they wear and hold are skinned meshes in the scene; the
  pose cache is gone.

  **Design.** Bones as a buffer per figure, skinning in the vertex shader, gear and held items
  attached to their bones; colour features (`recolor.rs`) as today's 32-colour texture per
  figure; the hit flash, fading and tints as shader values; thumbnails, the bestiary, the
  character workshop and `model_sheet` render through the same pass into a picture. WebGL2's
  limits on bones per draw are read first. It comes right after the scene: figures as cards of
  cached poses keep the atlas pages (where the memory and `pose_render`'s time go) and are what
  looks least right under a moving sun (flat light, a turned silhouette as their shadow).

  **Engine.** `render/model.rs`, `render/character.rs`, `crates/gfx/src/models.rs`,
  `thumbs.rs`, the examples `model_sheet` / `model_check`.

  **Verify.** The contact sheets of every kit figure before and after; a fight with many
  figures timed; memory without the atlas pages.

  **Built (2026-12-06, on `feature/three-dimensions`, behind `RUSTPG2D_3D=1`).**
  - **The bones' form: a float texture.** wgpu's WebGL2 limits (`Limits::downlevel_webgl2_defaults`)
    allow no storage buffers, uniform blocks of 16 KiB (256 bones, one figure a draw), 16 vertex
    attributes; Rgba32Float textures can be read unfiltered in a vertex shader. So every figure's
    bones go into one texture (`gfx::scene` `send_bones`: three texels a bone, 1024 wide, grown by
    powers of two), the instance names where its bones start, and the figures of one mesh stay one
    instanced draw; four joints and weights a vertex (two attributes more).
  - **What is skinned:** the body, its pieces (hair, outfits: their bind fitted to the body's bones),
    held, hip and back items and the carried prop (one bone each), each a `FigureMesh` kept on the
    card; colour features are the figure's texture as before.
  - **Live poses** (`model::Live`, `Cell::live`) take the atlas cells' place with the switch on: the
    bones of a pose, its bounds and its picture's camera, cached as the cells were (2,048 kept, 300
    frames); no pose is rendered into a page (`[perf]`: `atlas=pages=0 … poses=0 live=…`, status
    `models=0/0`). A tint is the instance's, see-through figures are drawn as faded props, the hit
    flash is the same mesh again in its colour; sitting without a clip is the figure cut off below
    the part drawn (`Lay::Cut`), lying in a bed or on the ground without a clip lays it on its back
    where the picture lay (`Lay::Lie`); corpses play their `die` clip as before. Figures don't ride:
    vehicles move on the travel screen only. Wild shape and summons are other looks of the same.
  - **The game's windows** (portraits, the creator, the character window, the journal) draw a live
    figure through a scene pass of their own into a picture (`scene3d::figure_picture`: today's key
    light, no shadows).
  - **Kept as today, for `3d-cleanup`:** the editor's thumbnails (`thumbs.rs`), the Library tab's
    pictures, the character workshop, the bestiary's sketches (`Models::still`), `Models::sheet` /
    `bust_image` / `check` (the agents' `model_sheet`, `model_check`, a game's exported busts) and
    the examples `model_sheet` / `model_check` still render poses into pages or pictures with today's
    renderer, so every kept picture and the default drawing are unchanged (moving them would change
    the kept pictures).
  - **Tests:** `a_skinned_figure_stands_where_its_picture_stood` (GPU: the mannequin on the
    pixels its picture covered, the flash in its colour, sitting cut off, lying down); the
    example `figure_sheets` draws a project's characters both ways with the difference.
  - **Measured** (pictures in `target/3d-figures/` of the main checkout; release builds, 1280x720
    off screen, the user's NVIDIA card, while another agent built beside it, so single frames vary):
    the starter library's 308 figures and the example's 31 differ from their pictures in at most 1.5 %
    of the pixels by more than 32 of 255 (edges, the cow's spots); a fight of 30 (the stress
    project's arena) 0.8 ms a frame today, 0.9 ms skinned; the square 1.5 to 1.9 ms today, 1.1 to
    1.7 ms skinned, its slowest frames 7 to 23 ms today (poses rendered), 3 to 9 ms skinned; the
    stress project's 200 x 200 map 14.5 ms today (231 frames over 16 ms, pose renders), 5.7 ms
    skinned (53); the graphics memory of the square 1,037 MB today (733 poses on 2 pages), 779 MB
    skinned (688 live poses, 7.5 MB); the web game on the GPU 1.4 ms today, 1.3 ms skinned.
  - **Found:** the kit figures are heavy meshes (about 32,000 triangles each: the square's 10
    figures are 320,000 of its 377,000), which a software renderer feels: lavapipe 61 ms today, 138
    ms skinned on the square (no MSAA, no shadows); a level of detail, or the kit's figures
    simplified, belongs to `3d-cleanup` or the kit. A new live pose skins its mesh once on the CPU
    for its bounds (`posed`, `shot`: about half a millisecond), without the page budget: a crowd
    coming into view costs up to 15 ms in a frame (the stress map), still less than today's renders.

- [x] The ground as a mesh — `feature/3d-ground`

  **Goal.** The ground, its blended edges, water and the round shapes the Terrain tool paints
  (circles, ellipses, *Round* edges: 0.38) are part of the scene and receive shadows.

  **Design.** `render/ground.rs`'s materials and edge blending on a mesh by chunk (the map's
  `GroundChunk`s), receiving the shadow map; water, shore and fish (`fish.rs`) over it; the
  fight's tile marks, zones, paths and the editor's overlays drawn on the ground with depth so
  a wall hides them where it should. Height stays flat: hills and bridges are not part of this
  release (note what the mesh would need for them). Until it is done the study's flat shadow
  receiver over today's painted ground gives the ground its shadows (they looked right in the
  study): this part is for the marks behind walls and later heights, not for the look.

  **Engine.** `render/ground.rs`, `fish.rs`, the overlays in the runtime and the map view.

  **Verify.** The kept pictures; the pond, the shore and a fight's marks by day and night.

  **Built (2026-12-06, on `feature/three-dimensions`, behind `RUSTPG2D_3D=1`).**
  - **The ground in the scene:** each chunk in view is a quad of the scene (`gfx::scene`
    `Kind::Terrain`) whose fragments run the 2D ground shader's own functions (`render/ground.rs`
    `ground_wgsl!`, shared word for word: the cells' texture, the materials' atlas and table, the
    noise in the scene's group 3), so materials, soft, straight and round edges, rims, water's flow
    and the round ground the Terrain tool paints are exactly today's (plain ground differs by under
    1 of 255 on the square, the stream, the pond, the mine and the Gull Isle's rings); the sun's
    shadow map darkens it as it did the receiver plane, which is gone when the ground is given.
    "A mesh by chunk" is one quad a chunk: with the ground flat a finer mesh would carry nothing.
  - **A layer of the screen** (`gfx::layer_target`: alpha as coverage; `set_screen_target`):
    what lies on the ground (flat decorations, the ground shadows, the fish, the map border's fade:
    `scene3d::flats_begin`) is laid into the terrain under everything standing. What is marked on
    it (a fight's tiles, reach and path, the areas, the pointer's tile, traps; the editor's grid,
    zones, brush and tools) is drawn after the scene, over everything standing, as today.
  - **Unchanged:** the switch off draws as before (the kept pictures pass); the minimap, the map
    screen (identical in both) and the editor's picking (painted cells land on the same tiles).
  - **The marks as today** (pictures `forestfight12`, `minefight`, `edpaint`): first built hidden by
    what stands in front (the coordinator's first choice); the forest fight's reach tiles and path were
    lost under the tree crowns, so they went back to today's way (the coordinator's correction of
    2026-12-06): drawn over everything standing in the game and the editor, as the pictures today
    and in 3D show.
  - **Hills and bridges** would need: heights per cell corner in the chunks (a mesh with vertices,
    normals for the sun), the flats and marks as decals projected onto that mesh instead of
    pictures of the screen (a flat picture lands wrong on a slope), picking through the heights
    (`iso::View::to_world` assumes the ground at 0), the shadow map's region fitted to the heights,
    and walking on them; marks on slopes would need a depth to be drawn at.
  - **Tests:** `the_ground_lies_in_the_scene_and_takes_the_shadows`,
    `marks_go_over_what_stands_and_flats_under_it` (GPU).
  - **Measured** (pictures in `target/3d-ground/` of the main checkout; release builds, 1280x720
    off screen, the user's NVIDIA card): the square 1.2 ms a frame today, 1.1 to 1.2 ms in 3D
    (4 chunks, 108 draws); the stress project's 200 x 200 map 2.9 ms today, 3.1 to 3.6 ms in 3D, its
    slowest frame after loading 18 to 20 ms today, 8.6 ms in 3D; lavapipe on the square 38 ms today,
    59 ms in 3D (no shadows, no MSAA); the web game on the GPU (no shadows, no MSAA by default) 1.4 ms today, 1.1 ms in 3D.

- [x] The sun, shadows and lights — `feature/3d-light`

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
  - **The study already has** the hour's sun, the moon, warmer low light, soft edges (3 x 3
    PCF) and a slope-scaled offset against acne; what is left is drawing the map only when
    something moved or the sun stepped (every frame costs nothing on a card, 17 ms on lavapipe)
    and the map setting: a fixed sun at today's direction (the study's `today` mode) for a
    creator who wants today's light.
  - **Two settings in the player's Options:** *Shadows* and *Smoothing* (MSAA 4x). The web game
    and software adapters (lavapipe, SwiftShader, WARP) start with both off (the user,
    2026-12-06; the study: both on cost a software renderer twice today's frame, both off 13 %
    more).
  - **A faded thing's shadow** (looked at in `3d-ground`, left for this part): a market stall
    faded over the hero reads darker and heavier at noon than today, because it keeps casting
    (as a faded house does, the coordinator's choice of 2026-12-06) and the noon sun puts the
    awning's whole shadow under it, over its counter and the hero; today's sheared shadow of the
    stall is light, falls beside it, and today's hero is never shadowed. Physically right, but the fade is a view aid. To choose here,
    with the sun's directions: (a) as it is; (b) faded things cast at their fade's strength (the
    shadow map then needs a second value per texel, or a second map for what is faded: about a
    third more shadow pass); (c) a faded *prop* stops casting while a faded *block* or building
    keeps it (no cost; the stall's shadow then vanishes while the hero stands under it).

  **Engine.** `render/lighting.rs`, the scene's shaders, `MapLighting` (new fields with
  defaults), the Options menu, `status` fields for the sun, shadows and smoothing.

  **Example.** The village from dawn to night in the manual's pictures.

  **Verify.** Pictures at 7, 12, 18 o'clock and by night, inside the house and in the mine;
  the kept pictures at their fixed clock; frame times with every step of the quality setting.

  **Built (2026-12-06, on `feature/three-dimensions`, behind `RUSTPG2D_3D=1`).**
  - **The sun** (`scene3d::Sky::of`, `sun`): on an *Outdoor* map east at 6, south and 50° high at
    noon (first 62°, see the follow-ups), west at 20, warmer and weaker low; two hours from rising and setting the key light and
    its colour go over to today's and the shadows to the moon's (0.35 strong, from the
    south-west): the night is today's (the moon lighting walls of its own made it brighter and
    bluer). Rooms and caves, and a map with **The sun stands still** (`MapLighting.fixed_sun`,
    the map settings' Lighting, `set_map_settings`), keep today's direction at every hour.
    **Shadows' softness** (`ProjectConfig.shadow_softness`, *Look & feel*, 0 to 3, 1 as drawn)
    widens the filter. `status`: `sun=day|moon|fixed|inside@AZIMUTH/HEIGHT`, `shadows=`,
    `smoothing=`.
  - **One shadow map drawn when needed:** a hash of what casts (meshes, pictures, places, tints)
    and of the light (the sun in steps of two minutes of the clock); figures' bones alone every
    third frame. Standing in the house on lavapipe it is drawn in 1 of 4 frames (145 of 600),
    28 ms a frame against 36 ms drawn every frame; where somebody walks in view (the square, the
    pond) it is drawn nearly every frame, as before (90 and 73 ms either way).
  - **Faded things cast at their fade's strength** (the coordinator's choice (b)): the shadow
    pass leaves out that share of a faded thing's texels in a fixed 4 x 4 pattern, which the
    filtered lookup reads as a fainter shadow (no second map). Cost: none measurable (lavapipe,
    the hero under the faded stall, the map drawn every frame: 89 to 96 ms a frame with it, 94 to
    97 ms without, three rounds each in turns; the card about 1 ms either way).
  - **Without shadows** (the Options, software renderers, the web game): the soft patches stay
    under figures, 3D props, items and blocks (a hitbox patch), picture props keep their
    sheared shadows; with shadows on they all give way to the map.
  - **Lamps** (`scene3d::lamps`, the shader's `lamps`): the 8 lamps of the light map nearest the
    view are handed to the scene; a face turned to one is lit up to a quarter more than its
    circle, one turned away down to 0.55 of it, the lamp's own torch or lantern as its circle; the
    circles keep their reach (a ratio to the light map, which still lights the ground). A lamp
    on a wall stands at its offset's height (`Light.under`, `height`). No shadows from lamps.
  - **Options › Graphics › Shadows and Smoothing** (runtime texts in the nine languages, the
    simplified Chinese font cut again for 阴影 and 抗锯齿): shown only with the switch on, since
    they change nothing in today's drawing; software renderers and the web game start with both
    off; the environment's `RUSTPG2D_3D_SHADOWS` / `RUSTPG2D_3D_AA` still win.
  - **Tests:** `the_sun_follows_the_clock` (also: the night's key is today's, no jump at 6 and
    20, a fixed sun is today's), `the_shadow_map_is_drawn_when_needed_and_faded_things_cast_faintly`,
    `a_lamp_lights_the_face_turned_to_it`, `the_shader_has_room_for_the_lamps` (GPU but the last).
  - **Pictures** in `target/3d-light/` of the main checkout: the square, the street, the forest and
    the pond at 7, 12, 18 and 23 o'clock today beside 3D (`*-hours-sheet.png`), the house at noon
    and night and the mine (`inside-sheet`, `lamps2-sheet`), lamps on walls and figures at night
    (`lamp-sheet`), the fixed sun (`fixed-sheet`), shadows off beside on and the Options page
    (`shadowsoff-sheet`), the editor's map view with Light at 7, 12, 18 and 22 o'clock
    (`ed-light-sheet`), the web game (`web-sheet`); the manual's `game-3d-day.webp`.
  - **Follow-ups** (the coordinator's choices of 2026-12-06, for the maintainer to judge on the
    pictures `noon-sheet.png` and `contact-sheet.png` in `target/3d-light/`): the noon sun 50° high
    (`scene3d::NOON`; 62° put short shadows behind things, 55° between; 50° turned 30° west of south
    was tried too and read no better), the ground under the sun's shadow 0.78 dark
    (`GROUND_SHADE`, was 0.62: today's models' ground shadows are 0.8), and a faint patch under
    figures, props, items and blocks also with the sun's shadows (`CONTACT_WITH_SUN`, 0.45 of its
    strength without them). *The sun stands still* keeps 57° from the west-south-west: that is the
    height `SHADOW_SHEAR` gives (a point `h` upright pixels high goes `SHADOW_SHEAR * h` aside in
    the upright drawing, `UPRIGHT` = √2 screen pixels a world pixel at zoom 1, `iso::unproject` of
    that run is (0.636, -0.141) world pixels per world pixel of height: 0.652, atan(1 / 0.652) =
    56.9°); its shadows read shorter only by being lighter, which the darker ground fixed.
  - **Measured** (release, 1280x720 off screen, the square at noon standing; another session's
    builds shared the machine, so single runs vary by a tenth): the user's NVIDIA card today 1.3 ms
    a frame; in 3D without shadows 1.2 (no smoothing), 1.2 (MSAA), 1.3 ms (drawn twice as large),
    with shadows 1.0, 1.1 and 1.7 ms; the stress project's 200 x 200 map 2.7 to 2.8 ms today, 3.4
    to 6.2 ms in 3D with shadows and MSAA (its update alone went from 1.4 to 2.4 ms between runs).
    Lavapipe: today 30 ms, 3D as it starts there (no shadows, no MSAA) 53 ms, with MSAA 139 ms,
    with shadows 89 to 96 ms (somebody walks in view); the house 23 ms without shadows, 28 ms with.
    The web game (Brave headless, the card through ANGLE): today 1.4 ms, 3D as it starts there
    (no shadows, no MSAA, the patches under what stands) 1.7 ms, with `3d_shadows=1` 1.9 ms;
    SwiftShader 3D 223 ms (as it starts: shadows and smoothing off).

- [x] The picture props become models — `feature/3d-props` (the user's answer of 2026-12-06)

  **Goal.** Props that stand as upright pictures are models in the scene: lit by the sun from its
  side, casting their own shapes, seen from the view's angle as everything else.

  **Built** (merged into `feature/three-dimensions` on 2026-12-06). Of the example's 196 props 144
  are models now (11 buildings, 41 drawn from pictures: the trees, the walls' blocks, rugs, doors
  at exits), of the starter library's 240, 163 (14 buildings, 63 from pictures). By script
  (`scripts/art/props/painted.py`, turned shapes and slabs painted with the picture itself): the 24
  painted ones (barrels, pots, keg, signs, lamps, candle stand, brazier, graves, lever, ropes,
  dungeon torch). By image to 3D from the painted pictures, fitted to their outlines: the rocks and
  crystals, the farm, village, cave and mine props with a model for each state that looks
  different (haystack, sacks, treasure, oven, forge, campfire, beehive, the five ore veins…), the
  herbs and bushes (berry bush brightened to its picture), the library's 17 snow, desert, swamp and
  ruin props. Stay pictures: the **trees** (60,000 in the wilds, not started: their models wait for
  a pilot and the wilds' frame time), the **herb bush** (two tries came out sparser and browner),
  **reeds** and **tumbleweed** (thin, read as well as cards), the cobweb on its wall; and what only
  lies **flat** (the doors and the cave entrance at exits, which showed nothing as models; bones,
  animal skull, dune grass, snow drift, lily pads). **Credits:** 2,046 of the 2,500 granted (balance
  2,280). **Glow:** the lit states' painted flames, lamps, crystals and mushrooms are marked
  emissive (`scripts/art/props/mark_glow.py`, factor 0.6, a warm and a cool rule, thresholds kept
  per model in `MARKED`), so they stay bright in the dark as their pictures did. **Pictures:**
  every prop's picture rendered again from its model (`Models::sheet` sizes a still model's cell by
  `sheet_cell`: wide models keep their sides; 18 grew).

  **Design.**
  - **What there is** (counted by the study, 2026-12-05): of the example's 196 prop
    definitions 66 are upright pictures (94 models, 17 blocks, 11 buildings, 8 flat); of the
    starter library's 240, 93 (96 models, 28 blocks, 14 buildings, 9 flat); placed on the
    village, 374 of 553 props are upright pictures. Most are scatter, plants, sacks, crates,
    signs and barrels.
  - **The order:** the definitions most placed and most seen first (the village's scatter and
    market goods), then the rest of the example's, then the starter library's. Flat props (lying
    on the ground) stay pictures on the ground.
  - A picture prop that gets no model stays a card: nothing breaks for a creator's own pictures.
  - **Proposal: how the models are made** (written 2026-12-06 for the maintainer, nothing made, no
    Meshy call; the maintainer decides). Three ways, each compared with what stands beside the new
    models:
    - **Meshy** (the 0.35 batches' way: a concept picture, image-to-3D, fitted in Blender: squared
      to the grid, the front found by comparing outlines, scaled to a height in pixels). The 51
      Meshy props there are (crate, chest, well, hay bale, woodpile, grindstone, the stalls, the
      statue, the tent, the sign, the keg rack, the wall torch…) are about 3,000 triangles with a
      512-pixel painted texture; new ones from the same source match them best. Price: a model 30
      credits, a concept picture 6 (36 a model; the painted pictures, already at the view's angle
      and 8 pixels a world pixel, may do as image-to-3D's input without a concept: 30, to be tried
      on two props first). The 0.35 batches cost 280 credits for 12 props and about 1,560 for 40
      with their state models (25 to 40 a prop). Work: about a day per 20 to 25 models with their
      states (generating, the fit in Blender with up to 8 workers at about a minute a model,
      looking at each in the game and the Library tab, sending to the library). The 0.35 fit
      script is not in the repository (only `scripts/art/meshy_figures.py`; the work folder
      `scripts/art/meshy/work/` is git-ignored): found in the maintainer's `~/Documents/Meshy/` or
      written again (half a day).
    - **Simple shapes painted with today's pictures, by script** (no credits): a picture on a thin
      board as `scripts/art/props/windows.py` writes it (doors and what hangs on walls, shop signs'
      boards), lathe shapes for round things (barrels, kegs, pots, candle stands, lamps, braziers)
      and outlines extruded for flat ones (tombstones, crosses, signposts), textured from the
      prop's own painted picture; numpy writes the GLB, no Blender. The same colours as today;
      plainer outlines than Meshy's keg rack or crate beside them; the paint's own light is baked
      in from the old fixed light, so the script evens it out before the sun lights it. Work: the
      tool about a day, then 15 to 30 minutes a prop.
    - **The figure kit's way, a small prop kit** (`scripts/art/kit/kitlib.py` voxels, `smooth.py`
      in Blender, its baked shade; no credits): flat colours, rounded, as the kit's people, the
      stairs and the item models (`item_barrel`, `item_sack`, `item_brazier`, `item_flower_pot`:
      400 to 700 triangles). Beside the Meshy crate, well and stalls they read as toys, and the
      wilds' 60,000 trees in it would set the whole map's look. Work: the kit about two days, then
      30 to 60 minutes a prop; Blender's smoothing with up to 8 workers.
  - **The picture props by kind**, starter library / example / placed on the example's maps (of
    the latter: village, wilds, elsewhere), with the way proposed for each (Meshy counts one model
    per family: a size is a scale, a snowy or desert or ore colour a recolouring by script):
    - **Trees** (11 / 8 / 61,110: 321, 60,210, 579; `oak_tree` 39,882, `pine_tree` 20,682,
      `big_oak` 178, `oak_crown` 150, `big_pine` 138, `small_pine` 74, `apple_tree` 6; only in
      the starter: `dead_tree`, `snowy_pine`, `snowy_small_pine`; placed nowhere: `palm_tree`).
      Meshy: oak (young and big), pine (young, big, small), apple, palm, dead tree, and two stumps
      for the felled states = 7 models, 252 credits (the example's 216); the snowy pines a
      recolouring; `oak_crown` (the wilds' canopy pieces) gone into the oak or left a card, to be
      seen. Ask Meshy for about 1,500 triangles (the scene draws a model's copies as instances,
      but the wilds have 60,000) and measure the wilds on the card and on lavapipe with the first
      tree before the rest.
    - **Plants, mushrooms, cacti** (16 / 9 / 99: 13, 0, 86; `toadstools` 61 in the forest,
      `glow_mushrooms` 15 in the mine's depths, `berry_bush` 8, `herb_bush` 6; only in the
      starter: `bog_mushrooms`, `reeds`, `dune_grass`, `frozen_bush`, the small and round cactus,
      `tumbleweed`). Meshy: 15 models (`frozen_bush` the berry bush recoloured) and 4 picked
      states (herb, feverleaf, bitterroot, mushroom patch) = 19, 684 credits (the example's 13,
      468); reeds and dune grass may stay cards (thin blades read as well).
    - **Rocks and cave** (14 / 5 / 1,558: 2, 1,531, 25; `small_rock` 1,531 in the wilds; only in
      the starter: the snow and desert rocks, ice block, snow drift, rubble, the two pillars, the
      swamp's log and stump). Meshy: rock (small and boulder; snow and desert recoloured), cave
      rock, stalagmite, small stalagmites, ice block, snow drift, rubble, pillar (broken and
      sandstone), log, stump = 10, 360 credits (the example's 4, 144).
    - **Crystals and ore veins** (7 / 7 / 15, all in the mine). Meshy: a crystal cluster (the blue
      one recoloured), a vein rock (five ores by recolouring its spots) and its mined state = 3,
      108 credits.
    - **Containers and goods** (11 / 11 / 47: 13, 2, 32; `barrel` 17, `flower_pot` 9,
      `flour_sacks` 9). By script: barrel, fish barrel, keg, pot (and its broken state), flower
      pot. Meshy: sack, flour sacks, haystack, cat basket, beehive (and its state), treasure = 7,
      252 credits (all Meshy: 13, 468).
    - **Lights and fire** (6 / 6 / 56: 14, 1, 41; `candle_stand` 36 in 14 interiors,
      `street_lamp` 14). By script: candle stand, street lamp, brazier, their lit and unlit states
      by a texture edit of the flame. Meshy: campfire, oven, forge = 3, 108 credits (all Meshy:
      216).
    - **Signs and markers** (9 / 8 / 10; only in the starter: `snowman`). By script: signpost, the
      four shop signs (a bracket and the painted board), the lever's two positions, the bell rope.
      Meshy: scarecrow, snowman = 2, 72 credits (the example's 36).
    - **Graves and bones** (5 / 3 / 10; only in the starter: `skull_pile`, `animal_skull`). By
      script: tombstone, grave cross. Meshy: bones, skull pile, animal skull = 3, 108 credits (the
      example's 36).
    - **On walls** (12 / 8 / 19; the wooden doors 10, arched doors 3): the doors, wall lantern,
      candle ledge, cobweb, climbing rope and cave entrance as painted boards on the wall's face,
      as the windows are (script, no credits); `dungeon_torch` takes the Meshy `wall_torch_3d`
      already there; `stone_chimney` a block.
    - **Left as they are** (2 / 1 / 0): `window_glow` (a light's glow, nothing upright to model),
      `drain_grate` (lies on the ground: made flat).
  - **What it costs, put together** (credits at 36 a model; without concept pictures a sixth
    less):
    - the proposal (Meshy for nature, soft and heaped things, fire with its masonry; script for
      the rest): about 1,950 credits for all, about 1,370 for the example's (trees, plants, rocks,
      crystals, the soft goods first: the trees alone are 97 % of what is placed); about 35 props
      by script, about two days; the Meshy part about four days with the starter's;
    - everything by Meshy: about 2,520 credits, the example's about 1,940;
    - everything by script: no credits, about five to seven days, and the nature in a look of its
      own (the voxel kit's) or as plain painted shapes.
  - **To decide before it starts:** which way (or the mix proposed); the credits (the balance is
    the maintainer's to look at); a pilot of two Meshy models (an oak and a barrel, at most 72
    credits) to judge the look and the wilds' frame time; whether the starter-only props follow
    in the same item or later.

  **Engine.** None expected (a model on a definition is what a 3D prop is); the library's and the
  example's definitions change as content. A lamp's lit and unlit states share one model only if
  a state may name the same model with another texture; otherwise two models (to be checked).

  **Example.** The village's picture props as models.

  **Verify.** The village with the switch on before and after (the square, the street, the
  market); the starter library's consistency tests; every changed definition's picture in the
  Library tab.

- [x] The old drawing leaves — `feature/3d-cleanup`

  **Goal.** One way of drawing is left, described and measured.

  **Built.** First half (the coordinator's assignment of 2026-12-06): the 3D drawing the default in
  the game, the editor and the web game; the Options' *Shadows* and *Smoothing* shown always (off
  on software adapters and in the web game); the pictures the editor and the tools keep
  (thumbnails, the Library tab, the workshops, `Models::sheet` / `bust_image`, `model_sheet`, the
  bestiary's sketches through `Models::still`) drawn by the scene's pass (`scene3d::live_picture`,
  `live_stills`; the shader's `Still` modes); the see-through cover asks what is drawn
  (`Assets::prop_cover`); an item's 3D model turns in the Library tab's detail; skinned normals turn
  by the inverse transpose; a figure is lifted out of the ground (`scene3d::out_of_ground`); the
  cover asks a falling or lying body as its pose was drawn; a thread that drew gives its device
  back before the process exits (the smoke run's exit crash). Second half (the maintainer's
  answers of 2026-12-06: noon sun 50°, indoor shadows "3D as built", the old drawing removed,
  software renderers slower accepted, picture props "Mixed" on `feature/3d-props`): removed the
  switch (`RUSTPG2D_3D`, `?3d=`), the pose atlas and its pages (`pose_px`, `PX_STEPS`,
  `set_detail`, the page budget and *Character pose memory*, `ProjectConfig::model_atlas_mb`: an
  old `project.ron` naming it loads, serde ignores the field), the sheared shadows
  (`SHADOW_SHEAR`, `draw_prop_shadow`; inside and fixed maps have the fixed sun, `FIXED_SUN`,
  257°/57°), the joined buildings' occluders, `iso::prism_cover`, the one-draw size warning (the
  scene draws `u32` indices; the loader still refuses more than 65,535 vertices), the developer
  variables `RUSTPG2D_MODEL_DEBUG`, `RUSTPG2D_3D_SUN`, `RUSTPG2D_3D_LAMPS`, `figure_sheets`, and in
  `crates/gfx` the 3D camera's depth-tested plain drawing with the render targets' depth buffers
  and `Comparison` (`Camera3D` only makes a matrix). Kept: the depth sort (`card_bias` needs the
  order), `RUSTPG2D_3D_AA` / `_SHADOWS` / `_SHADOW_SIZE` (to compare on one machine). Poses: live
  in the game (`LIVE_PER_FRAME` 6, `LIVE_KEEP` 2,048), pictures for the editor and the tools
  (`Models::picture`, `PICTURES_MB` 96, `RENDERS_PER_FRAME` 24); item icons through
  `scene3d::parts_picture`. `PropDef::shadow` honoured in 3D (`casts_no_shadow`: no shadow-map
  cast, no contact patch; test `what_casts_no_shadow_leaves_the_ground_lit`): the example's doors,
  window glow, torch, windows and wares cast none (pictures before and after:
  `target/3d-cleanup/doors/` of the main checkout). `render/study3d.rs` is `render/scene3d.rs`.
  Measured (release, 1280 x 720, `architecture.md` §8 *One way of drawing*): the square 1.2 / 1.1 ms a frame (0.38's drawing 1.4 / 1.2), the stress map 3.1 ms (3.2 / 2.8; its worst frame 7.6 to 9.4 ms against 21), memory at the start as before; lavapipe 21 to 22 ms in the house (0.38's 10.5 to 11.5), 50 ms at the pond and on the square (34 to 80). The 23 maps shot again against the first half's: only the windows on walls, the wares on counters and torches differ (they cast no shadow now). The manual's pictures taken again (done 2026-12-06, after the props, the fonts and the logo were merged in; each looked at beside the one it replaced): 34 of them, `banner.webp`; the editor's `editor-map`, `editor-character`, `editor-model`, `editor-prop`, `editor-item`, `editor-library`, `editor-lighting`, `editor-builder`, `editor-round-ground`, `editor-play`, `editor-schedule`, `editor-test-setup`; the game's `game-3d-day`, `game-night`, `game-combat`, `game-conditions`, `game-class-actions`, `game-spell-area`, `game-dialog`, `game-fishing`, `game-hearth`, `game-items`, `game-title` (the new logo), `game-character`, `game-road-encounter` (now a wolf on the coast road after the storm), `game-levelup`, `game-rest`, `game-sheet`, `game-shop`, `game-shop-coins` (the shop window 18 pixels taller with the new fonts), `game-spells`, `game-crafting`, `journal-bestiary`. New shot scripts for those made by hand before: `game/3d-day.txt` with `day.py`, `game/road-encounter.txt`. Taken and left as they were (nothing this branch draws changed in them): `editor-animations`, `editor-events`, `editor-world`, `game-creator-*`, `game-travel*`, `game-map`.

  **Design.** Removed: the pose cache and its pages (`pose_px`, `PX_STEPS`, the page budget and
  its setting), the depth sort and its special cases, the sheared shadows, the switch between
  the renderers; what only they used in `crates/gfx`. Listed for the user before removal, as in
  *The Studio*'s part 11: anything a creator can see or set (a setting, a field of a definition
  that only the old drawing read). `Documentation/architecture.md` (the renderer's sections
  written again), the workspace map, the manual's pictures retaken, CLAUDE.md's notes on poses
  and pages, the perf notes with new numbers.
  - **The tools move to the live pass** (the coordinator's choice of 2026-12-06, from
    `3d-figures`): the editor's thumbnails, the character workshop, `model_sheet` /
    `model_check`, the busts and the bestiary still render poses into pictures; they draw the
    live figure instead, and their kept pictures are blessed after being looked at.
  - **Proposal for the user: lighter figure meshes** (not decided; from `3d-figures`'
    numbers). The kit's figures are about 32,000 triangles each (the square's 10 figures are
    320,000 of its 377,000 triangles), which a card doesn't feel (the square 1.1 to 1.7 ms) but a
    software renderer does (lavapipe 138 ms skinned against 61 ms today, the web game on
    SwiftShader 131 ms). *Made where:* the kit's smoothing (`scripts/art/kit/smooth.py`) already
    decimates every piece to at most its `faces`; a second decimation of the same smoothed mesh
    to about an eighth (some 4,000 triangles a figure) written as a second mesh of the same
    `.glb` (one file, one rig: the skin's weights carry over), and `model::compact` keeps both.
    A creator's own models (Meshy, imported) get it on import the same way, or none. *Chosen
    how:* per figure each frame, the low mesh when the figure stands under about 48 pixels high
    on screen, and always on a software adapter (`gfx` knows it: `RUSTPG2D_ALLOW_SOFTWARE`'s
    check) or with the Options' quality at its lowest. *What it would save:* the square's
    triangles from 377,000 to about 100,000; on lavapipe the figures are most of the frame's
    work, so it should come near today's 61 ms (to be measured, not promised); on a card
    nothing a player sees. *Costs:* a kit rebuild with Blender (every figure and piece smoothed
    again), the figures' mesh bytes in the starter pack larger by about an eighth, a pop where a
    figure crosses the threshold (with the threshold that low it is a few pixels).

  **Verify.** Every kept picture blessed after being looked at; the whole gate; the smoke run of
  the packages on their platforms when the release is cut; the stress project's frame times
  beside 0.38's.

- [x] The weak spots — `feature/weak-spots` (the user's request of 2026-12-05); what was still open on 2026-12-06 went to 0.40.0 (*The weak spots that remain*)

  **Goal.** What `Documentation/architecture.md` lists under *Known gaps* as behaviour, and in
  the example and the tools, is mended or looked at again, as 0.36.2's *Weak spots* did for
  0.36.1: the list is shorter when the release is cut, and each line that stays says why.

  **Progress.** A branch a group, stacked in this order: `feature/weak-spots-content`,
  `feature/weak-spots-behaviour`, `feature/weak-spots-translations`, `feature/weak-spots-editor`,
  `feature/weak-spots-gaps`, `feature/weak-spots-figures`.
  - *Content and tools*: done (`feature/weak-spots-content`): the intro's first cue one tile east
    of `road_to_the_coast`; `dwarf_merchant` merged into `dwarf` (the plain dwarf's model kept, the
    placed trader *borli* the same uid), gone from the example, the starter library and the figure
    kit's cast (its sources' hash only: no output changed); the shot scripts' `#head` lines and
    the manual's pictures of the village's new paths taken again; the coast road's storm asks
    `journey_vehicle()` (the horse shies), the example's use of it.
  - *Behaviour*: done (`feature/weak-spots-behaviour`): round trap zones by their round edge
    (`ZoneShape::tiles_from`); the fight's cursor (the cause: the pointer's last place began at
    0,0); the Play tab's `interface=` was a fault (read outside the game's screen); a legend on the
    map screen (every built-in language, the CJK fonts cut again); the quest designer's step done
    with an item (`quest has`); `times` in the console; the Inspector's container fields fit by
    the form's narrow margin (the panel stays 350 px); the editor script's `panel NAME SHARE`
    (the maintainer's yes of 2026-12-06) in the shot scripts. *The world map's unplayed paths*
    too: `world_paths` (the example's use of `journey_vehicle` is the coast road's storm; the
    other vehicle functions have no natural place in its story).
  - *Translations*: done (`feature/weak-spots-translations`): library assets carry their texts'
    translations (a bundle's `lang`, in a pack's manifest as an optional part: the pack format
    stayed; merged into the languages a project has, never over its own; every language into a
    library; the starter's update and history compare them by language); classes and their
    features collected for translation; German for the example's classes and for every asset of
    the starter library (3209 texts, none left); a language added later fills the empty
    translations of the assets a project took from the library with the library's. Both *Known
    gaps* lines are gone. Then lengths and weights in the player's units (the maintainer's
    decision of 2026-12-06: every language but English metric, by the SRD's conversions: 5 ft =
    1.5 m, 1 lb = 0.5 kg, 1 mile = 1.5 km), the example's and the starter's German in them,
    abbreviations, dice and a spell's casting time and damage types translated.
  - *The editor and the checks*: done (`feature/weak-spots-editor`): the Log tab (`Shell::log`,
    paths as `~`; the terminal's full paths a decision in §5); pictures in the map Inspector's
    pickers' library lists, figures looked at; sounds shared with the Play tab measured (under a
    millisecond of a play-test's wait: not shared, the numbers in *Known gaps*); Korean and
    Traditional Chinese measured (the numbers went to the maintainer), then taken after all (see
    *Fonts and the logo* below); the never
    checked: the agent server on lavapipe alone, the cover on every map, a long fight's clock
    (a play test, `long_fight`), items on the ground in a release build, a 0.35 library updated
    through the starter pack; what only hands reach is `Documentation/dev/hand-tests.md`.
  - *The gaps found on the way*: done (`feature/weak-spots-gaps`, the maintainer's "We should
    close the gaps you find"): a spell's components and duration translated (the example and the
    starter in German, `V, G, M`); condition badges in every built-in language; decimals in the
    language's mark (`lang::number`); hit points down to a lowered maximum; one English word said
    by place (`lang::tr_ui_in`: *None*, *Light*); `mcp_smoke`'s `library_send` check by what
    arrived; the `packs` line with an update's counts; a game written in German has German menus
    (a fault: the own language dropped the runtime's translation); `cover=` names what faded, the
    four maps looked at again (a fade beside the hero, not over him, is in *Known gaps*).
  - *Figures*: done but for the item model turning in the Library tab (left to the 3D branch)
    (`feature/weak-spots-figures`, before `3d-figures`: clips only, nothing drawn differently):
    every rig template has a *Die* (`templates.py` `about`: turns about the world's axes); held
    clips `carry` / `walk_carry` and `rest_spear` / `walk_spear`, chosen by the runtime
    (`held_anim` in `runtime/paperdoll.rs`), made for the kit's rig and, on its own skeleton, for
    the demo guard (`clips.py held`). The other seven built-in languages got their own words for
    *None* and the concentration mark on the same branch.
  - *Fonts and the logo*: done. Noto Serif CJK KR and TC in the starter library, named in the
    manual and the agents' help (#415, `feature/weak-spots-fonts`); a fallback font no longer
    draws the Latin text again: the project's fonts come before the built-in fallbacks for the
    characters they have (`text::role_chain`, #416, `bugfix/latin-before-fallbacks`); the
    example's logo redrawn, *Emberbrook* lettered in Cinzel, on the title screen and in the intro
    (#417, `feature/emberbrook-logo`).

  **Design.** One pull request per group, each small; a group that doesn't touch the drawing may
  be built at any time beside the parts above, the others after the part that changes them.
  - **Content and tools (no engine change, at any time):** the intro's first cue moved off the
    *World exit* zone `road_to_the_coast`; the two dwarf definitions merged (the user's decision of
    2026-12-05): the old mine's merchant, placed as `dwarf_merchant`, becomes `dwarf` (left
    without a place when Saltmere's harbourmaster got a definition of its own in 0.38), which
    takes the shop, the trader's name and description; `dwarf_merchant` and its model leave the
    example and the starter library (a **Breaking:** line; `starter_history`, `lang/de.ron`
    without leftovers). The placed merchant keeps its uid: its definition is changed, it is not
    deleted and placed again; `manual-shots/head.txt`'s
    divider drag found by the divider's name, not a fixed height, and a `#head` line in the shot
    scripts that lack one.
  - **Behaviour (small engine fixes, at any time):** traps in a round zone found and disarmed by
    its round shape; the fight cursor's one frame on the hero's tile at the hero's first turn
    (find the cause first); the Play tab's `interface=auto:0.50:32x32` looked into (a fault or
    not); a key of the symbols on the map screen; a quest step's *done when the player has an
    item* in the quest designer; the script times as a command of the Play tab's Console; the
    map Inspector's panel wide enough for a container's fields.
  - **Figures (with or after `3d-figures`):** a `die` clip for the creatures on the rig
    templates without one (today a white burst, and a corpse lying as its standing pose); a
    carry clip for the kit's rig (a carried prop has none); the guard's spear held upright at
    rest; an item's model turning in the Library tab's detail (it becomes a mesh like the
    others).
  - **The painted world (with or after `3d-ground` and `3d-light`, which change how each is
    seen):** a material's second texture and detail map, so the ground's `_b` variants and the
    water's ripple maps are used; the stained-glass window's glass lighting at night with its
    colours; open water lighter, the mine's depths not black, the shallows' teal; the forest's
    plank bridge told from the dark path; the dark rat and the troll seen in the mine, by night
    and under a fight's tile marks; the forest read again with the slimmer oaks (more of them or
    undergrowth); the wall block's three painted variants (a prop with more than one picture, or
    three props scattered as a set). Each is judged on pictures before and after, by the user
    where the look changes.
  - **Gone with the 3D scene (only checked):** the stall at the first sight of the village's
    buildings (their atlases of 8x pictures are no longer rendered).
  - **The bestiary's ink sketches:** the kit's humans with their faces lined, tiny creatures
    larger in the frame, the striped textures without colour stripes (the filter's thresholds
    per kind of picture).
  - **The world map's unplayed paths, as play tests:** an encounter by plain chance (a fixed
    seed), a route event as a common event and by chance, `journey_turn_back`, turning back with
    a vehicle, the seats and load refusals, *Give vehicle* / *Take vehicle* as a quest's reward,
    and `take_vehicle`, `has_vehicle`, `vehicles`, `vehicle_place`, `journey_vehicle` in a
    script of the example.
  - **Translations (the largest group; pull requests of its own):** a library asset carries its
    texts' translations (a bundle's `lang/` part, merged into the project's language files when
    the asset is taken, as its script functions are into `library.rhai`; sent back with
    `library_send`), and the starter library's ~700 assets get their German, so a translated
    game has no warnings for library assets; the class features' texts (`ClassDef`, about 580 of
    the SRD's) are collected by `lang::content_texts` and translated into German in the example
    and the starter library (the user's "keep translation for later" of 2026-12-04 ends here).
  - **The editor:** pictures in the map Inspector's reference pickers' library lists (the
    library's pictures beside the project's, as the Library tab's `LibPictures`), figures among
    them looked at; the window's log (`Shell::log`) shown in a panel, with paths as `~` there
    (the terminal's lines keep full paths on purpose: they go into bug reports, and that is
    then a decision in §5, not a gap).
  - **Sounds and building models shared between the editor and its Play tab** as models and
    pictures are (`render::shared`): measured before and after; building models after
    `3d-scene`, which changes what a building's model is.
  - **Korean and Traditional Chinese in a smooth font:** Noto Serif CJK's Korean and Traditional
    Chinese beside the Japanese and Simplified Chinese (`scripts/fonts/build.py`); say the
    download's growth to the user before it is taken, and what a subset of the runtime's and a
    game's own texts costs instead.
  - **Never checked, now checked.** By scripts and CI, whatever they reach: the agent server
    without a window on a software renderer without `RUSTPG2D_ALLOW_SOFTWARE`; the see-through
    cover on every map of the example; a long fight's effect on crops in rain and on hunger;
    the items on the ground and their frame times in a release build; a library filled by an
    older editor updated through the starter pack (a copy made for the test, never the user's);
    windows taller than 1011 pixels on the user's card; `mcp_build`'s job given to a model that
    knows nothing of the project; exports for Windows and macOS from the Publishing page run
    under Wine and on the test Mac (when the user provides it), with the loading report and the
    baselines there. A real Meshy job on the Generate art page costs credits: ask first. What
    only hands and ears reach becomes **a list for the user**, a line a check with what to look
    for (`Documentation/dev/hand-tests.md`): a Windows machine with a graphics card (DirectX
    12, the message boxes, file dialogs, the CJK font search), sound by ear on the desktop and
    in a browser, the web game on a real card, torn-off windows across two monitors and under
    Wayland, the ten tasks (§5). What the user ticks leaves *Known gaps*; what they find
    becomes fixes of this item.

  **Engine.** The fixes above, each generic and small: say each group's Rust changes to the
  user in a short plan before making them (CLAUDE.md, *Content first*). `MaterialDef` gains its
  second texture and detail map (new fields with serde defaults, their section in `schema.rs`);
  a library bundle gains its `lang/` part (`library.rs`, `packs.rs`: raise `packs::FORMAT` if
  the pack format changes); no other format change.

  **Touch points.** `runtime/traps.rs`, `runtime/combat.rs` (the cursor), `studio/src/play.rs`
  (the Console, `interface=`), the map screen (`runtime/mapread.rs`), the quest designer
  (`studio/src/questshop.rs`), `mapview.rs` (the Inspector's width), `render/ground.rs` and the
  materials, `building::lit_picture`, the bestiary's sketches (`render/sketch.rs`),
  `scripts/art/` (clips), `scripts/studio/manual-shots/`,
  `example_project/` and `assets/starter_library/` (with `starter_history`),
  `lang.rs`, `library.rs`, `packs.rs`, `scripts/fonts/build.py`, `studio/src/shell.rs` (the
  log), `Documentation/architecture.md` (*Known gaps* brought up to 0.39.0).

  **Verify.** A test or a scripted run with a picture for each line mended (the trap in a round
  zone, the cursor's first frame, the clips on a contact sheet by `model_sheet`, the chapel by
  night, the mine); the world map's play tests; the kept pictures blessed after being looked
  at; a German game made from library assets without a translation warning (`lang.rs`'s tests);
  *Known gaps* holds only what is still so, each remaining line with its reason.

## 0.40.0 — Finer shapes

Round buildings, better heads and more builds for the kit's figures (the user's requests of
2026-12-06 and 2026-12-04), the engine becomes mouse and keyboard only (the user's requests of
2026-12-01) and gets its new name, R(ust)PG, a bed gives a long rest, and the weak spots 0.39.0 left are mended (the user's requests of
2026-12-06). 0.39.0 (*In three dimensions*) has no release of its own: 0.40.0 is the release of both. *Finer figures and better shading*, planned here first, shipped with *A new look*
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
    torches put on it; the floor painted with the Terrain tool's circles and ellipses.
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

- [ ] Better heads: faces and the shape of the head — `feature/better-heads`

  **Decided (the user, 2026-12-06).** "The heads of the humanoid characters are a bit awkward":
  "the facial features are strange looking and the overall shape of the head is too round".

  **Goal.** The kit's humanoids have heads that read as heads: a face whose eyes, nose, mouth and
  brow sit and look right at the game's size, in the creator, in portraits and in the bestiary,
  and a skull that is no ball: a jaw, a chin, cheekbones, a neck that carries it.

  **Design.**
  - **A look study first:** today's heads of the human hero and heroine, an elf, a dwarf and
    the kit's other humanoid races, close up and at the game's size (front, three quarters,
    side), beside two or three reworked variants each; the user picks before the kit is rebuilt.
    It says what makes today's faces strange (where the features sit, their size, the painted
    texture against the shape) with pictures, not guesses.
  - **The shape:** `scripts/art/kit` (`figure.py`'s head) builds the skull from a jaw and a
    cranium, not one rounded block: narrower at the chin, cheekbones, a brow ridge, ears where
    they belong; each race keeps what tells it apart (the dwarf's broad jaw, the elf's long
    face).
  - **The face:** eyes, nose, mouth and brows as shape where the size carries it and as paint
    where it does not; the same face in the portrait, the creator and the game.
  - **What sits on a head fits the new one:** hair, beards, helmets, hats and hoods are built
    against the head (`gear.py`, the hair styles); every piece is on the contact sheets.
  - **Together with *Body types*:** both rebuild the same figures. The two studies are shown
    together and the kit is rebuilt once (at most four Blender workers: the machine's rule).
  - **Not the Meshy figures:** the demo guard and other generated models keep their heads; the
    study says whether any of them stands out beside the new kit heads.

  **Engine.** Content first (the kit's scripts, the starter library's and the example's models,
  their pictures). No format change expected; the colour features that match exact texture
  colours (skin, hair) must still find theirs (`model_info`).

  **Example.** Every kit figure of the example and the starter library with its new head; the
  hero's portrait and the creator's previews.

  **Verify.** Contact sheets of every race and sex, bare-headed and with each hair style, beard,
  helmet and hat (nothing showing through, nothing floating); the creator walked through by
  autoplay with its pictures; the dialog portraits and the bestiary's sketches; the shared clips
  (a head that turns and nods without the neck breaking); the kept pictures blessed after being
  looked at; the manual's pictures of figures taken again.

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

- [ ] The engine is renamed R(ust)PG — `feature/rename-rustpg`

  **Decided (the user, 2026-12-06).** "We actually need a new name for the game engine... as
  it's not 2D anymore": "Change the name to R(ust)PG in the next version (0.40.0)". 0.39.0 is
  still released as R(ust)PG2D.

  **Goal.** Nothing a creator, a player or a developer reads or types says "2D": the engine is
  R(ust)PG, the editor R(ust)PG Studio.

  **Design.**
  - **Ask first (the item's first step):** the technical name (proposed: `rustpg`, as `rustpg2d`
    followed `rust2d` at 0.5.0), and what happens to what the user and creators already have
    under the old name. Both are the maintainer's decisions; neither is taken yet.
  - **Names in the code:** the crates and binaries (`rustpg2d-engine`, `-game`, `-editor`,
    `-editor-core`), the `RUSTPG2D_*` environment variables, the log prefixes, the test homes.
  - **Files and folders:** the project file's extension (`.r2dproject`) and the packs', the
    per-user folders (`~/.config/rustpg2d`, the library under `~/.local/share/rustpg2d`, their
    Windows and macOS places), the web game's storage keys. An editor under the new name finds
    what lies under the old one and takes it over as a copy: the user's data is never moved or
    deleted without a backup, and the folders of the name before (`rust2d`) stay untouched as
    they are today.
  - **Packages:** the Flatpak id, the AppImage's, the Windows zip's and the macOS app's names,
    the starter pack's download, `SHA256SUMS`; the release workflow and `xtask`.
  - **The repository:** renamed on GitHub by the maintainer (old links redirect); the links in
    the README, the manual, the editor's *Download it* and the changelog's compare links.
  - **Texts:** the README and its banner, the manual, architecture, CLAUDE.md and AGENTS.md, the
    built-in language files, the editor's About, the credits line of exported games.
  - Compatibility is not kept before 1.0.0, but a project, a save and a library of 0.39 are
    still opened: the rename changes names, not formats.

  **Engine.** A mechanical change across the workspace; `paths.rs` (the folders, with the take
  over), `project_file.rs` (the extension: the old one still opened), `packs.rs`, `release.rs`,
  `crates/packaging`, `crates/xtask`, the workflows.

  **Verify.** The full gate; `scripts/ci/smoke.sh` and `package-smoke.sh`; an editor of the new
  name started on a scratch home that holds 0.39's settings, library and a project: all found,
  the old folders unchanged; an exported game for Linux, Windows and the web run; `grep` finds
  the old name only where history is told (the changelog, architecture's decisions).

- [ ] A bed gives a long rest of 8 hours — `feature/bed-long-rest`

  **Decided (the user, 2026-12-06).** "Sleeping in a bed should count as a long rest, it should
  take 8 hours instead of sleeping until 7:00".

  **Goal.** The hero lies down in a bed, 8 hours pass from that moment, and the hero wakes with
  everything a long rest gives by the rules (hit points, half the hit dice, spell slots and
  class resources, a level of exhaustion less), whatever the hour.

  **Design.**
  - **Look first** at what a bed does today: every bed of the example and the starter library
    has `sleep_until: 7.0`, and the script functions `sleep(hours)` and `long_rest()` already
    are a long rest of 8 hours; say whether a bed's sleep is a long rest at all or only heals.
  - **A bed's sleep is the long rest** (one code path with `long_rest()`), 8 hours long; the
    rules' limits hold for it as for any long rest (one in 24 hours, if the rules enforce it;
    hunger and thirst, upkeep, crops and schedules see 8 hours pass).
  - **`sleep_until`:** ask the maintainer whether the field goes (a **Breaking:** line) or stays
    as an option a creator may set, with the example's and the starter's beds on 8 hours.
  - The *Woke up* trigger, the fade and the companions' rest stay as they are; the text the
    player reads says how long the hero slept.

  **Engine.** Small: the bed's interaction in the runtime calls the long rest; the field's
  default or removal; the built-in texts in every language.

  **Example.** The beds of the example and the starter library, sent to the library again.

  **Verify.** Autoplay: a hurt hero without spell slots lies down at 14:00 and wakes at 22:00
  restored (`status`: the hour, hit points, `resources=`, `effects=`); a second sleep inside 24
  hours as the rules say; an inn's bed and the hero's own; the players' guide and the manual's
  gameplay chapter.

- [ ] The weak spots that remain — `feature/weak-spots-2` (the user's request of 2026-12-06)

  **Decided (the user, 2026-12-06).** "add the weak spots to 0.40.0 too. also add a fix for the
  speech bubble". What 0.39.0's item *The weak spots* left open, and what the 3D work found.

  **Goal.** As 0.39.0's item: *Known gaps* in `Documentation/architecture.md` is shorter when
  0.40.0 is cut, and each line that stays says why.

  **Design.** A branch a group, each small; the groups as 0.39.0's item describes them, read
  again now that the world is a 3D scene.
  - **A speech bubble with the HUD hidden:** with the interface hidden (H, `ui_hidden`) a
    character's bark is still drawn, half see-through (seen on the town crier at 18:00 while the
    manual's pictures were taken). Find first whether master before the 3D work did the same;
    the maintainer asked for a fix: hidden with the HUD, whole when shown. `runtime/barks.rs`.
  - **The painted world:** a material's second texture and detail map (the ground's `_b`
    variants, the water's ripple maps); the stained-glass window lighting at night with its
    colours (a glowing part now: `mark_glow.py`); open water lighter, the mine's depths not
    black, the shallows' teal; the forest's plank bridge told from the dark path; the dark rat
    and the troll seen in the mine, by night and under a fight's tile marks; the forest read
    again with the slimmer oaks; the wall block's three painted variants. Judged on pictures
    before and after, by the user where the look changes.
  - **The bestiary's ink sketches:** faces lined, tiny creatures larger in the frame, the striped
    textures without colour stripes (after *Better heads*, which changes the faces).
  - **The props the 3D work left:** trees, the herb bush, reeds and tumbleweed stay pictures
    (generated models came out sparser than the paintings): a pilot of hand-built or
    script-built models, or a decision that they stay; the lever's two states told apart; the
    ice block, the frozen bush and the small cactus against their pictures; props that only lie
    flat drawn from a model too (the Flat layer draws pictures only: doors as exit markers,
    bones); the glow's thresholds per model looked at again where specks show (forge, hearth,
    the candle ledge's wax).
  - **Speed where there is no graphics card:** software renderers and the web game run at about
    half of 0.38's frame rate (lighter figure meshes, proposed in `3d-cleanup`); the first frame
    on the village square (about 280 ms).
  - **Never run on the 3D scene:** the web game, lavapipe and Windows after the glowing parts;
    macOS at all (the test Mac, when the user provides it); DirectX 12 (Wine's shader compiler
    can't: a Windows machine with a card, the user's hand test); the Windows editor; exports for
    Windows and macOS from the Publishing page; the library-only props in a running game;
    `mcp_build`'s job given to a model that knows nothing of the project.
  - **The world map's unplayed paths:** read `world_paths` against 0.39.0's list (turning back
    with a vehicle, seats and load refusals, vehicles as a quest's reward) and add what is
    missing.
  - **Small ones noted on the way:** *Drop item* and *Orders (companions)* both on G; the
    Japanese Controls row *Interact / confirm*; an upright spear's butt at the knees; the web
    runner not exiting on `quit` when headless; `mcp_build` fragile under load.
  - **The user's hand tests** (`Documentation/dev/hand-tests.md`): what they tick leaves *Known
    gaps*, what they find becomes fixes of this item.

  **Engine.** Each group's Rust changes said to the user in a short plan before they are made
  (CLAUDE.md, *Content first*). `MaterialDef`'s second texture and detail map as 0.39.0's item
  says; no other format change expected.

  **Verify.** A test or a scripted run with a picture for each line mended; the bubble with the
  HUD hidden and shown; the checks named under *Never run* with their numbers; *Known gaps*
  holds only what is still so.

## 0.41.0 — Learning

A way in for new creators: tutorials and small games to learn from (moved from 0.35.0 on
2026-11-23, behind *The Studio* on 2026-11-26, so that they teach the new editor, behind
*A world to explore* (0.38.0) on 2026-12-01 and behind *Finer shapes* the same day).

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
  one turn (`ISO_TURN`) and meshes turn without work; what doesn't: the cards (picture props until
  *The picture props become models*), the painted ground's edges (until *The ground as a mesh*)
  and the walls cut away by `iso::hides`, which would need the view's direction. Cheapest after
  0.39.0, when figures, props and the ground are meshes.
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
