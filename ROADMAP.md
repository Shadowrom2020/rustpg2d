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
   2026-12-01) and a world to explore (corpses, a world map, round ground), then the world drawn in three dimensions
   with the isometric look kept (a 3D scene with a depth buffer instead of pictures sorted by
   hand, and shadows that follow the sun, with the known weak spots mended: 0.39.0, the user's requests of 2026-12-04 and 2026-12-05; not released on its own), then finer
   shapes (round buildings, better heads and more builds for the figures, controllers leaving, the new name R(ust)PG, a bed's long rest and the weak spots that remained: 0.40.0, released with 0.39.0's work), then a world more beautiful (water with depth, reflections and a free flow, people who work, sit and walk believably, figures with real shoulders and hands, the harbour as a port town with a ship to board, interiors with four walls, rooms, levels and their own light, and the forest's ways to the wilds and the mine: 0.41.0, the user's requests of 2026-12-08), then the engine itself made faster and tidier now that the browser no longer holds it back (*Engine optimization*, 0.42.0: threads, refactorings, the ideas gathered there; the user's request of 2026-12-10), then ground that rises and falls (*More depth to the world*, 0.43.0: mountains, dunes, ridges and ravines, waterfalls and glaciers, rocks and hills to climb; the user's request of 2026-12-14), then a way in for new creators,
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
2026-11-30, 2026-12-05 and 2026-12-06).
Done and waiting for their release with 0.41.0: *In three dimensions* (0.39.0) and *Finer shapes* (0.40.0, but for what its two open items say). Next: *A world more beautiful* (0.41.0), then *Engine optimization* (0.42.0).

Each version has a theme, and items may move between versions.

Almost every item below changes the engine. The user agreed to the direction with this roadmap,
and each item's *Engine* line names the addition. When an item starts, confirm its details with
the user in a short plan before changing Rust code (CLAUDE.md, *Content first*). Build whatever
can be content as content: the library and example parts of each item.

## 0.39.0 — In three dimensions (done, released with 0.41.0)

The world is drawn as a 3D scene and still looks as it did: the same isometric view, the same
painted look (the user's request of 2026-12-04: "remove the 2d drawing stuff and move to full 3D
without losing the 2d isometric look"). All of it is on `master` (pull request #419 from the
long-lived branch `feature/three-dimensions`, and *The weak spots*' #408 to #418).

**No release of its own** (the user, 2026-12-06: "We won't release 0.39.0. We'll wait until 0.40.0 is
finished."; then 0.40.0 got none either, see below): it is released with 0.40.0 and 0.41.0 as 0.41.0; the CHANGELOG's
*Unreleased* carries all three until then.

- [x] A study: the village in 3D beside the village today — `feature/3d-study`
- [x] The scene: a camera, a depth buffer, still things drawn live — `feature/3d-scene`
- [x] Figures: skinning on the card — `feature/3d-figures`
- [x] The ground as a mesh — `feature/3d-ground`
- [x] The sun, shadows and lights — `feature/3d-light`
- [x] The picture props become models — `feature/3d-props`
- [x] The old drawing leaves — `feature/3d-cleanup`
- [x] The weak spots — `feature/weak-spots` (what was still open on 2026-12-06 is 0.40.0's *The weak spots that remain*)

What was built is in [CHANGELOG.md](CHANGELOG.md) (*Unreleased*, *In three dimensions*); how it
works, what was measured and what it left open in
[Documentation/architecture.md](Documentation/architecture.md) (§4 *Rendering and assets*: *The
world in three dimensions*; §8 *Measured baselines* and *Known gaps*). The items' notes (designs,
what was tried, the proposals for making the props' models, the pictures looked at) are in git
history: `git show 5105ebea:ROADMAP.md`.

What the user decided on the way and still holds: software adapters start
without shadows and smoothing, the Options offer both (the web game that was named here left in 0.41.0); a view that turns is "Maybe later, not in
0.39.0" (*Backlog*); every language but English shows metric units.

## 0.40.0 — Finer shapes

Round buildings, better heads and more builds for the kit's figures (the user's requests of
2026-12-06 and 2026-12-04), the engine becomes mouse and keyboard only (the user's requests of
2026-12-01) and gets its new name, R(ust)PG, a bed gives a long rest, and the weak spots 0.39.0 left are mended (the user's requests of
2026-12-06). 0.39.0 (*In three dimensions*) has no release of its own: 0.40.0 is the release of both. *Finer figures and better shading*, planned here first, shipped with *A new look*
(0.37.0).

**No release of its own** (the user, 2026-12-08: "we could just commit everything into develop, skip the release for
0.40.0 and start 0.41.0 right away"): 0.40.0's work stays on `develop`, 0.41.0 is built on top of it there, and
0.41.0 is the release of 0.39.0, 0.40.0 and 0.41.0 together; the CHANGELOG's *Unreleased* carries all three until
then. What is still open in the one unticked item below (*Body types*: the three builds are built; a class's
suggested build waits for 0.42.0 by the user's word of 2026-12-13, the workshop's presets remain) is done within 0.41.0, before its release; *The weak spots that remain* is ticked.

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [x] Round buildings: towers and round rooms — `feature/round-buildings`

  **Goal.** A creator builds a round tower, sees it from outside with a cone roof and walks
  around inside its round room.

  **Design (as built).**
  - **Round is a property of a building** (`BuildingShape.round`): the footprint is the ellipse
    inside the hitbox (a circle when square); the walls are a ring of segments drawn round, the
    roof `Cone` or `Dome` (appended to `RoofKind`; a round building shows a box roof as a cone, a
    box building shows Cone and Dome as a hip roof), openings by `Opening.angle` (degrees, 0 =
    south, 90 = east) instead of side and place; a round building is never joined to another and
    has no chimneys by default.
  - **A round room is a round building with a wall thickness** (`BuildingShape.room_wall`, px; 0 =
    a tower): no roof, a ring of sectors about a tile of arc each, doorways as gaps in the ring,
    windows on the inside. Its cut-away goes by sectors: the ones in front of the hero (and their
    neighbours) go down to a kerb as wall blocks do (`walls=N/C`). It is placed as scenery; no new
    prop kind, no map format change. Doors in a room are doorway gaps (no door props on curves);
    torches and candles on a curved wall are ordinary props placed beside it.
  - **Collision follows the round wall** for scenery (planning and walking test the ellipse, or
    the ring with its gaps); a round building placed as an object keeps its box. A tower fades when
    the hero is behind it and its windows light at night as a house's do; the ink map draws it as
    a tower (legend *Tower*) and leaves rooms off it.
  - **The editor:** the Build tool's *Room* and *House* modes have *Round* (the ellipse in the
    dragged rectangle; a tower's roof is Cone, Dome or Flat), the *Doors* mode places by the angle
    clicked, the prop's workshop drags openings round the ring and draws the ellipse; commands
    `map.house … round [cone|dome|flat]` and `map.room … round`.
  - **Left out:** free rotation of props (a torch on a curved wall turns to the nearest quarter),
    round stairs, string courses and bands along the curve, click routes through a slanted narrow
    doorway (a doorway two tiles wide always works; a narrower one is walked with the keys),
    collision of a round building placed as an object.

  **Engine.** `building.rs` (round shape, mesh, openings, sectors, sight and hiding),
  `grid::Ring` and the occupancy grid for the round footprint, the sectors' cut-away
  (`iso::hides`), the Build tool and the prop workshop. Formats: new fields with defaults.

  **Example.** *Done:* the wizard's tower at the village's southern edge (tile 39, 53) with two
  round floors (`wizard_tower`, `wizard_tower_upper`), its owner Aurelian, and its props in the
  starter library.

  **Verify.** *Done:* pictures of the tower from outside by day and night and of both floors with
  the hero in front of and behind the wall (`target/round-buildings/`), collision walked around the
  tower by the play tests (`round_buildings.rs`), the kept pictures of box buildings unchanged.

- [x] Better heads: faces and the shape of the head — `feature/better-heads`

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

  **Status (2026-12-08, on `feature/meshy-heads`: done).** The voxel heads of 2026-12-07 were replaced, by
  the user's choice after four rounds of pictures, by heads made from Meshy reference busts
  (`scripts/art/kit/meshyhead.py`, `meshyhead_bl.py`, `meshypieces_bl.py`): the nine playable races, men and
  women (half-elf and gnome with heads of their own), hair, beards and headwear built round each, the
  outfits' collars round their necks, a tiefling's horns dark brown (`HORN_DARK`, `HORN_TIP`). Applied to
  the starter library and the example by `build.py` (which takes the Meshy files, `KIT_MESHY`) and
  `apply.py`; pictures in `target/meshy-heads-pilot/` (not in git).

  **Known flaws, for a later pass:**
  - the tiefling man: small skin flecks on the hood's back, the helmet's back and the wizard's hat's front;
  - a thin edge of scalp at the helmet's horn openings (both tieflings);
  - a small skin-coloured lump behind each horn's root (both tieflings);
  - long hair ragged round the horns (the tiefling man);
  - the dragonborn hood's fold when the head turns 60 degrees, and the dragonborn helmet's uneven front;
  - long hair and the mohawk at close range;
  - the leather armour's ring at the boots;
  - the tailed races (tiefling, dragonborn) have no tail on these heads: 0.41.0's item.

- [x] Body types: more builds for the kit's figures — `feature/body-types`

  **Done (2026-12-14).** Marked done by the user on 2026-12-14 for 0.41.0's release; what its status notes name as open waits on 0.42.0's list or in the backlog.

  **Decided (the user, 2026-12-04).** "The current body is a bit slim for paladins, fighters,
  and other martial classes. We should introduce additional body types for the player to choose."

  **Goal.** In the character creator the player picks a build for the hero beside race and sex,
  and a fighter or a paladin can look like one: broad shoulders, a deep chest, strong arms and
  legs. Creators give their villagers, guards and smiths a build the same way.

  **Decided (the maintainer, 2026-12-11 and 12, after a pilot of the builds on the base meshes,
  `target/body-builds/page.html`).**
  - **No new meshes:** the kit reshapes the base meshes of *Figures from base meshes* (`scripts/art/kit`), on the same skeleton
    with the shared clips as today. The look study of the first plan is done; its proposed names (*slender*, *athletic*,
    *broad*, *stout*) are replaced by the three below.
  - **Three builds:** *slim* (the present body), *strong* and *heavy*. Heights stay the race's.
  - **The plate is scaled per build** (the Meshy-made suit of `meshyarmour.py`); outfits, cloaks, belts and backpacks are
    built per build as before (`gear.py`; a piece's `fits` already names its bodies), hair, beards and hats stay one per head.
  - **Dwarves and half-orcs keep their present, already muscular body as their lightest** and get no lean one.
  - **Size:** about 190 MB more in the library is accepted; compressing the library's files is an idea for later (*Engine
    optimization*). **Done 2026-12-13** (the maintainer: "Let's compress it now"; `feature/library-size`): clips' keys the
    others give again left out and rotations as 16-bit numbers (`model::tighten`), each body's painted texture one shared
    picture for its outfits in all three builds (`ModelDef.texture`, `models/textures/`), both by `compact_models`, which the
    kit's `apply.py` runs after a build: the library 732 MB -> 583 MB, the example 668 MB -> 519 MB, nothing looks different.
    Not done (measured, left): the builds' outfits share their triangles and UVs (about 16 MB, needs buffers in files of
    their own) and lz4 on disk (a quarter of what is left; the downloads are deflated already).

  **Design (what still holds).**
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

  **Status (2026-12-12, not ticked: built, the class's suggestion and the workshop's presets open).** Built on
  `feature/body-types`: the kit reshapes each of the 18 base-mesh bodies into a strong and a heavy build (`reshape.py`; 36 bodies
  `<body>_strong` / `_heavy`, figures `hero_strong`…), with their own outfits, cloak, tail, plate (widened per build before the fit)
  and the long head pieces (long and shoulder-length hair, ponytail, long beard, hood); short hair, short beards and hats are shared
  through their `fits`. The heavy and strong builds hold the arms out a little in their standing, walking, running, sneaking and hit
  clips (a small clip file of their own). The races list the three builds per sex, so the creator's *Body* row is back with no
  engine change (since 2026-12-13 the build alone: "Slim", "Strong", "Heavy", the dwarves' and half-orcs' lightest "Sturdy"; German
  *Schlank*, *Kräftig*, *Füllig*, *Stämmig*; editor lists showing models by name show these same few names for many models); the cast: guards and
  smith strong, innkeeper, baker and miller heavy. Measured: 229 MB more in the starter library (482 to 703 MB) and as much in
  the example (420 to 640 MB), above the 190 MB estimate. Seated, the strong and heavy forearms sank into the thicker lap
  and chest: mended on `feature/figure-follow-ups` (2026-12-13: each build's own sit with its arms turned out until its forearms are
  no deeper in the lap than its body's). The dwarves' and half-orcs' three builds looked alike in plate: on `feature/figure-touches`
  (2026-12-13) their builds' plate follows the body and takes the build's forms (strong: broad pauldrons, deep chest; heavy: round
  over the belly; the men's builds read apart, the women's less), the other races' stays widened. On `feature/plate-touches`
  (2026-12-13) the dwarf women's strong and heavy plate take the men's forms too (`bodies.BUILD_PLATE_FOLLOW_BY`: strong with the
  men's broad pauldrons and deep chest, heavy rounder over the belly; their breastplate line kept), and the half-orcs' plate
  thickens the arms and legs per build (`meshyarmour.thicken_limbs`, a raised yoke over the shoulders, the faulds back at the seat). Open: a class's suggested build (needs a `ClassDef` field and the creator's
  choice: an engine change to ask for), the character workshop's presets in each build, a character form offering only its race's
  builds. The first attempt (2026-12-07, on `feature/better-figures`) built four builds of the old voxel bodies; those left with them.

- [x] Mouse and keyboard only: controllers leave — `feature/no-controllers`

  **Decided (the user, 2026-12-01).** As a CRPG engine R(ust)PG2D is played with mouse and
  keyboard only from now on. Every piece of code written for controllers is removed completely;
  the plans for touch controls and for publishing on phones are dropped (*Shipping*, 0.45.0).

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
    it unless something of the mouse path uses them (it does: see below).
  - **Texts:** the nine language files lose the controller lines; the manual (`15-players-guide.md`,
    `09-gameplay.md`, `14-publishing.md`, `06-characters.md`, `07-events.md`, `08-scripting.md`,
    `17-testing.md`), the README and the autoplay reference lose every mention; autoplay's pad
    commands go.
  - **Settings and saves:** old settings files with controller entries load (the entries are
    ignored and not written again).
  - **Said plainly:** the manual's publishing chapter and the README say mouse and keyboard only.
    Consoles are not supported, and the Steam Deck counts as one (the user, 2026-12-01): a game
    made with R(ust)PG2D is not offered as a controller or Deck game, and *Steamworks* (0.45.0)
    sets nothing up for it.

  **Decided while building.**
  - **Touch:** a finger on a touch screen is the mouse's left button in gfx (`Input::touch`: a tap
    is a click; the web game, where a phone's or a tablet's browser could click through it, left in 0.41.0); that
    stays. What had no reader goes: the list of fingers (`gfx::input::touches`, `Touch`) and the
    switch that turned the mouse's part off.
  - **`glyphs.rs` became `hints.rs`:** without the button pictures what is left are the hint
    lines that name the keys (`draw_hint`, `draw_hint_in`, `key_text`, `expand_keys`).
  - **Nothing in the script API, the events, the plugins or the content named a pad:**
    `script_api::REMOVED` gains nothing; `{key:ACTION}` (dialogs, item descriptions) already said
    the key without a pad, and the `{pad:BUTTON}` token of hints is no token any more. The example
    and the starter library are unchanged.
  - ***Previous tab*** had only the gamepad's LB: it keeps its row on the Controls page without a
    default key (Tab goes round; players may give it one). The manual's "Tab / Shift+Tab" in the
    shop, the creator's store and the fight's bar is older than this item: Shift+Tab is Tab there.

  **Engine.** A removal across `runtime/input.rs`, `settings.rs`, `glyphs.rs`, `menu.rs`,
  `actionbar.rs`, `creator.rs`, `input_box.rs`, `skills.rs`, `minigame.rs`, `sys.rs`,
  `crates/gfx` (web), `crates/game`, `editor-core/src/package.rs`, `xtask`'s packaging, the
  workflows' package lists.

  **Verify.** `grep -ri gamepad\|gilrs\|controller` finds nothing but unrelated words; the
  packages no longer carry or ask for libudev (the AppImage in `debian:bookworm-slim`, the
  Flatpak); every control still works by mouse and keyboard (the smoke run, the autoplay runs of
  menus, a fight, the creator, a minigame); Options › Controls has no empty section; a 0.36
  settings file with pad entries loads.
  Checked on 2026-12-07: the grep finds the CHANGELOG's older releases, this block, the settings
  test and unrelated words (crumbles, vibrations, rumble); `cargo tree -i gilrs` / `-i libudev-sys`
  find nothing and `ldd` of the game and the editor names no libudev; the smoke run passes; autoplay
  in the example: the title and Options by keys and by clicks, Options › Gameplay without *Button
  style*, every row of Controls with its keys (none empty but *Previous tab*), a key's capture prompt,
  a 0.36 `settings.ron` with `pad` / `pad_style` loading with its keys and written again without
  them, the creator through its five steps to the game, a fight's turn ended by Space and an attack,
  fishing cast, struck and reeled by E, photo mode's line, a dialog, an item description's
  `{key:interact}` as E (pictures in `target/no-controllers/`). Not checked here: the packages in
  their containers (AppImage in Debian 12, the Flatpak), the web game in a browser, Windows, macOS.

- [x] The engine is renamed R(ust)PG — `feature/rename-rustpg`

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

  **Done (2026-12-07).** Decided by the maintainer: the technical name is `rustpg`, the display
  names R(ust)PG and R(ust)PG Studio, and what lies under the old name is taken over as a copy.
  Crates, binaries, `RUSTPG_*` variables (the old ones are not read), log prefixes, test homes,
  packages, the Flatpak and games' application ids (`...rustpg`, `org.rustpg.<game>`), the
  agent server's name and `rustpg://` resources, the texts and the example's and the starter
  library's credits are renamed. `paths::own_folder` copies `<config|data|cache>/rustpg2d` into
  `rustpg` once (the old folder untouched, said once as `[paths] …`; a failed copy: an empty
  folder); project files are written `.rpgproject`, packs `.rpgpack`, working copies' records
  `.rpgwork`, and `.r2dproject` / `.r2dpack` files open as before; the web game reads its old
  `localStorage` keys once. The starter library's pack id stays `rustpg2d.starter` (stored in
  libraries). **Stays for the maintainer:** renaming the repository on GitHub (every link to
  `Shadowrom2020/rustpg2d` is as it was: README, the manual's download links, the editor's
  *Download it* address in `starter.rs`, the changelog's compare links, the workflows' and
  CLAUDE.md's `gh api` paths, the web page's comment, the Windows readme in `xtask`); and, in the
  Flatpak's case, whether the id `io.github.Shadowrom2020.rustpg` is registered the way the old
  one was. Not tried here: the packages in their containers, Windows, macOS, the web game in a
  browser.

- [x] A bed gives a long rest of 8 hours — `feature/bed-long-rest`

  **Decided (the user, 2026-12-06).** "Sleeping in a bed should count as a long rest, it should
  take 8 hours instead of sleeping until 7:00". And (2026-12-07): "Let the sleep until as an
  option, but make the long rest the default in the example".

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
  - **`sleep_until` stays** (the maintainer, 2026-12-07) behind a switch of the bed's
    *Furniture*: `UseSpot::long_rest` (*Long rest (8 hours)*), on by default (also for beds saved
    before, written only when off); off, the bed sleeps until its *Sleep until* hour as before,
    a long rest too when it lasts an hour or more. No **Breaking:** line: everything still loads.
  - The *Woke up* trigger, the fade and the companions' rest stay as they are; the text the
    player reads says how long the hero slept ("You slept 8 hours.", then "You feel rested." only
    when the rest gave its benefits).

  **Decided while building.** What a bed did before: its sleep already was the long rest (the
  *Sleep* action, the same `pass_time` → `long_rest_effects` path as `long_rest()`, for any sleep
  of an hour or more), only its length was "until 7:00" (from 6:00 an hour, from 14:00 seventeen).
  Now the bed's question answers with the *Long rest* action of 8 hours, `long_rest()`'s own; the
  rule of one long rest in 24 hours is the existing one (a long rest starting less than 16 hours
  after the last one ended passes its time and gives nothing: "You rested less than a day ago.").

  **Engine.** Small: the bed's interaction in the runtime calls the long rest; the field's
  default; the built-in texts in every language.

  **Example.** Nothing to change: the beds of the example and the starter library are long rests
  by the field's default (none keeps an hour), so their files and the library stay as they are.

  **Verify.** Autoplay: a hurt hero without spell slots lies down at 14:00 and wakes at 22:00
  restored (`status`: the hour, hit points, `resources=`, `effects=`); a second sleep inside 24
  hours as the rules say; an inn's bed and the hero's own; the players' guide and the manual's
  gameplay chapter.

- [x] The weak spots that remain — `feature/weak-spots-2` (the user's request of 2026-12-06)

  **State (2026-12-11, `feature/weak-spots-3`):** every group and added line is done but what needs the
  user's hands, eyes or word, or another platform: *The painted world* waits for the user's look at its
  sheets; *Speed where there is no graphics card*: the lighter figure meshes are a proposal for the user
  to decide (the buildings' textures on the loading thread and the grade's own measuring are done); *Never
  run*: DirectX 12 and a real Windows machine with a card, macOS (the test Mac), `mcp_build`'s job by a model
  that knows nothing of the project; *the user's hand tests* (`Documentation/dev/hand-tests.md`); the
  female and male base meshes were supplied and are used (*Figures from meshes*). The third round's
  findings (a visitor's colours, a carried prop in saves, a grazed curtain, lone wall stubs, stall keepers,
  a wool cloak and hood, sleepers in their clothes) are mended on `feature/weak-spots-3`; *Known gaps* read
  again line by line.

  **Decided (the user, 2026-12-06).** "add the weak spots to 0.40.0 too. also add a fix for the
  speech bubble". What 0.39.0's item *The weak spots* left open, and what the 3D work found.

  **Goal.** As 0.39.0's item: *Known gaps* in `Documentation/architecture.md` is shorter when
  0.40.0 is cut, and each line that stays says why.

  **Design.** A branch a group, each small; the groups 0.39.0's item left (its text:
  `git show 5105ebea:ROADMAP.md`), read again now that the world is a 3D scene.
  - **A speech bubble with the HUD hidden:** with the interface hidden (H, `ui_hidden`) a
    character's bark is still drawn, half see-through (seen on the town crier at 18:00 while the
    manual's pictures were taken). Find first whether master before the 3D work did the same;
    the maintainer asked for a fix: hidden with the HUD, whole when shown. `runtime/barks.rs`.
    *Done* (`feature/weak-spots-bubble`): bubbles were never asked whether the interface is
    hidden, before the 3D work too; the half see-through look was a bubble's fade at its end.
    Hidden by the player (H) the bubbles go and come back with the interface; hidden by a script
    (`hide_ui()`) or a cut-scene they stay, since the scene's people still speak (`barks_shown=`,
    the play test `barks`).
  - **The painted world:** a material's second texture and detail map (the ground's `_b`
    variants, the water's ripple maps); the stained-glass window lighting at night with its
    colours (a glowing part now: `mark_glow.py`); open water lighter, the mine's depths not
    black, the shallows' teal; the forest's plank bridge told from the dark path; the dark rat
    and the troll seen in the mine, by night and under a fight's tile marks; the forest read
    again with the slimmer oaks; the wall block's three painted variants. Judged on pictures
    before and after, by the user where the look changes.
    *Built, waiting for the user's look* (`feature/weak-spots-painted`): the engine part was there
    already (`MaterialDef::second_texture` / `detail`, 0.40's shore fade work): the `_b` variants
    of the soft natural ground are second textures (floors along the cells keep one: their boards
    would show twice), the liquids' ripple maps detail pictures three or four tiles across; the
    water lighter (gamma 0.8) with sage shallows (two looks made: A taken, B paler and sandier);
    the chapel's window picture brighter in its glass and its window models glowing in their
    colours (`mark_glow.py --stained`; a stronger B made); a third picture for the thin panels and
    the grey stone wall (`*_c` props, about one in five placed); six trees in the forest's four
    gaps (it reads as an open woodland: said in *Known gaps*); the forest's bridge reads apart
    since 0.39's 3D bridge (nothing changed); frame times the same within this machine's noise.
    The sheets: `target/weak-spots-painted/page.html` (not tracked).
  - **The bestiary's ink sketches:** faces lined, tiny creatures larger in the frame, the striped
    textures without colour stripes (after *Better heads*, which changes the faces).
    *Done* (`5d2ac764`, `render/sketch.rs`).
  - **The props the 3D work left:** trees, the herb bush, reeds and tumbleweed stay pictures
    (generated models came out sparser than the paintings): a pilot of hand-built or
    script-built models, or a decision that they stay; the lever's two states told apart; the
    ice block, the frozen bush and the small cactus against their pictures; props that only lie
    flat drawn from a model too (the Flat layer draws pictures only: doors as exit markers,
    bones); the glow's thresholds per model looked at again where specks show (forge, hearth,
    the candle ledge's wax).
    *Trees, after the pilot (the user, 2026-12-09: models for the pine and the reeds, another round
    for the oak, the herb bush stays a picture):* **done** for the pines and the reeds: every pine
    of the example and the starter library (big, young and small pines with all their shapes, the
    two snowy pines) and the reeds are models built from their paintings by
    `scripts/art/props/trees.py` (104 to 216 triangles, the stumps 78 to 118, the reeds 16), the
    felled pines' stumps too; the spruces (`spruce`, `spruce_young`) are models too (2026-12-10,
    `feature/weak-spots-props`; then on `feature/spruce-cards`, the maintainer's variant D of the spruce study: the painting on a crossed star of half-cards and a real trunk, 64 triangles each, stumps 118; the lever, ice block, frozen
    bush, small cactus and the glows (forge, hearth, candle ledge) were looked at again and are mended since
    `533e30a8` and `acfada0b`: checked in the game by day and night). The oak's second round (the user, 2026-12-09: "Oak: apply") is **done**: the big and
    the young oak, their five shapes each and the autumn oak are models (`trees.py`: the painting on
    half-cards, a trunk and boughs, eighteen clumps of leaves from the painted crown; 226 triangles,
    the stumps 78 to 118), felling and regrowing as before; the study's pale patches and the pines'
    thin trunk stick mended; the faint line down some crowns from edge-on cards is **done** (2026-12-10,
    `feature/walls-hud-trees`, approved: any model's faces seen nearly edge-on are dropped, `scene3d::edge_on`). Stays: the herb bush, the tumbleweed, the dead oak, the birches and
    willows as pictures. Wind sway is **done** (2026-12-10, `feature/walls-hud-trees`, approved: `PropDef::wind`, the
    model trees, snowy pines and reeds sway in the scene's vertex stage; the pictures stay still).
  - **Speed where there is no graphics card:** software renderers run at about
    half of 0.38's frame rate; the first frame on the village square (about 280 ms: the
    buildings' textures made on the loading thread is the proposal in *Known gaps*).
    *Waits for 0.41.0 (the user, 2026-12-08: "skip the 2nd, lighter figure mesh for now and wait what 0.41.0
    brings"):* if *Kit body refinements* builds the kit as low-poly meshes, the figures are light already and
    this is dropped; it is looked at again after that item's study.
    *Measured after *Kit body refinements* (2026-12-09, debug build, NVIDIA, vsync off, three runs each):*
    the village square's scene went from 246,148 to 216,707 triangles (8 figures) and its frame from
    1.1 to 1.2 ms to 1.0 ms. The bodies and outfits halved (an outfit about 8,000 triangles instead of
    16,000), but the playable heads and their hair (the Meshy busts, 7,000 to 11,000 each, not rebuilt)
    now carry most of a figure, so the proposal is **not dropped**: a lighter mesh of the heads and
    their hair is what would still pay.
    *Measured again 2026-12-09 (release, three runs):* lavapipe 37 to 48 ms on the square (216,707 triangles),
    18 ms in the house, 71 ms in the forest's fight; the web game on SwiftShader 112 to 227 ms; four fifths of
    a software frame is the grade pass waiting for the renderer (`architecture.md` *Known gaps*).
    *Proposal, not decided: lighter figure meshes.* The kit's figures are about 32,000 triangles
    each (the square's 10 figures are 320,000 of its 377,000). The kit's smoothing
    (`scripts/art/kit/smooth.py`) writes a second mesh of about an eighth (some 4,000 triangles)
    into the same `.glb` (one rig, the weights carried over; `model::compact` keeps both, an
    imported model gets one on import or none); drawn when a figure stands under about 48 pixels
    high, always on a software adapter and at the Options' lowest quality. To be measured, not
    promised: lavapipe's frame near 0.38's; on a card nothing a player sees. Costs: a kit
    rebuild (shared with *Better heads* and *Body types* if it comes after them), the figures'
    bytes larger by about an eighth, a pop of a few pixels at the threshold.
  - **Never run on the 3D scene:** the web game, lavapipe and Windows after the glowing parts;
    macOS at all (the test Mac, when the user provides it); DirectX 12 (Wine's shader compiler
    can't: a Windows machine with a card, the user's hand test); the Windows editor; exports for
    Windows and macOS from the Publishing page; the library-only props in a running game;
    `mcp_build`'s job given to a model that knows nothing of the project.
    *Run on 2026-12-09* (`feature/weak-spots-runs`; numbers and what was seen in `Documentation/architecture.md`
    §8, *Known gaps*, *Checked on 2026-12-09*): the web game (title, village, a walk, day and night; no fight
    reached: no console there), lavapipe (the game and the kept pictures, all pass), the Windows game and editor
    under Wine (the package smoke passes; on Wine's Vulkan, so not DirectX 12), the exports of the Publishing
    page for Linux (AppImage and folder), Windows (under Wine) and the web run, macOS refused plainly without a
    runner, 27 library-only props by day and at night (found: the candle ledge has no glow at night). Still
    never run: DirectX 12, macOS, a real Windows machine, `mcp_build`'s job by a model that knows nothing.
  - **The world map's unplayed paths:** read the play test `world_paths` against this list and
    add what is missing: an encounter by plain chance (a fixed seed), a route event as a common
    event and by chance, `journey_turn_back`, turning back with a vehicle, the seats and load
    refusals, *Give vehicle* / *Take vehicle* as a quest's reward.
    *Done* (`feature/weak-spots-paths`, 2026-12-10): every path of the list is played by `world_paths`
    (an encounter and a route event by plain chance on seeded dice, a route event running a common event
    and turning the boat back, the seats and load, the quests' rewards); the port town's paid passage too:
    the example's captain talked to, refused, declined, paid and sailing with her mast set and furled again
    (`the_example_captain_sells_the_passage_to_gull_isle_by_her_talk`), `travel_by` and *Open world map*
    with *By* taking the party's boat, refused for its seats, the hired horse refused without its fare and
    ridden with it, `passage_fare` / `passage_hours` (`travel_by_and_an_event_take_the_partys_boat_and_a_hired_horse_for_its_fare`).
    No path was found broken.
  - **Small ones noted on the way:** *Drop item* and *Orders (companions)* both on G; the
    Japanese Controls row *Interact / confirm*; an upright spear's butt at the knees; `mcp_build` fragile under load
    (the web runner not exiting on `quit` when headless left with the web game, 2026-12-10).
    *Done:* the orders on B, *Drop item* stays on G; the upright spear stands on the ground at rest
    (`fea124d7`); `mcp_build` waits on conditions and asks again (`89822ddd`); the web runner left with the
    web game (0.41.0); the Japanese rows with the full-width slash (05ac8c27),
    and on 2026-12-10 (`feature/weak-spots-paths`) the same four rows in Simplified Chinese, which had the
    same lopsided half-width slash; the row checked in all nine built-in languages.
  - **The user's hand tests** (`Documentation/dev/hand-tests.md`): what they tick leaves *Known
    gaps*, what they find becomes fixes of this item.

  **Engine.** Each group's Rust changes said to the user in a short plan before they are made
  (CLAUDE.md, *Content first*). `MaterialDef` gains its second texture and detail map (new
  fields with serde defaults, their section in `schema.rs`); no other format change expected.
  **Approved (the user, 2026-12-08: "also tackle the weak spots", "yes to all"):** a material's second
  texture and detail map (`MaterialDef`, the ground shader); flat-lying props drawn from a model (the
  Flat layer of `render/scene3d.rs`); the buildings' textures made on the loading thread; *Orders
  (companions)* moved from G to O by default; the Japanese Controls row *Interact / confirm*; the web
  runner exiting on `quit` when headless; the play test `world_paths` extended (test code); `mcp_build`
  waiting and retrying under load. Order: the content groups first (the painted world, the props the 3D
  work left, the runs never made), the bestiary's sketches, the spear and the software renderers' speed
  after the low-poly bodies are applied.
  Added with the user's word on 2026-12-08 ("1. Fix it 2. Fix that too 3. do it"): the flaky play test
  `shots::a_shot_turned_by_shield_flies_past` made deterministic; the autoplay console's `place` finding a
  character by its definition's id; the editor's `kit_build` tool no longer breaking off after five minutes
  (and `apply.py` saying so plainly on an empty reply).
  Added with the user's word on 2026-12-09 ("1. yes … 11. fix"): the bestiary's sketches in
  `render/sketch.rs` (faces get their lines, tiny creatures fill more of the frame, striped textures no
  longer drawn as colour stripes); and the engine faults found on the way, each looked into first and
  mended the smallest way: a project made with `project new` never getting night, `--lang ja` falling
  back to English on the example, a dragonborn's ancestry colour recolouring the clothing, the software
  renderers' speed (the grade pass). Content of the same day: trees as models (pine and reeds; the oak
  another round; the herb bush stays a picture), cows on the farm, the grips of crossbows and rods, a look
  at the intro cutscene that never ended in a scripted run. Hezrou, Nalfeshnee and the ogre zombie keep
  `brute` until the user supplies models; heads and hair stay as they are; the manual's pictures and the
  README banner are retaken once, at the end of 0.41.0.
  Added the same day ("Add a fast forward option by holding space", "Fix the findings"): a cut-scene
  fast-forwarded while Space is held (`runtime/cutscene.rs`); a content test that every hair and beard
  piece carries its `hair` colour feature; the kit's gear script brought in step with the crossbows' grips.
  The user supplies a female and a male base mesh for the torsos (plain meshes; the kit's rig stays).
  And ("1. yes 2. approved"): a cut-scene no longer waiting for characters that are away and never move
  (`blocked()` in `runtime/mod.rs`); the frame's time measured so the world's drawing is not charged to the
  grade pass; the cow's stray patches looked into.

  **Verify.** A test or a scripted run with a picture for each line mended; the bubble with the
  HUD hidden and shown; the checks named under *Never run* with their numbers; *Known gaps*
  holds only what is still so.

## 0.41.0 — A world more beautiful

The world's look, a piece at a time (the user's request of 2026-12-08: "move 0.41.0 back and
create a new 0.41.0: A world more beautiful"; *Learning* and *Shipping* moved back by one). More
items are added as the user names them. It is built on `develop` on top of 0.40.0's work and is the release
of 0.39.0, 0.40.0 and 0.41.0 together (the user, 2026-12-08; see 0.40.0's *No release of its own*).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [x] Water: depth, reflection and a free flow — `feature/water`

  **Done (2026-12-09, `feature/water`).** After the study (`target/water-study/page.html`) the user decided on 2026-12-09:
  "Water: Sounds good, do it like you suggested. Including the reflections as a player option. Engine additions approved."
  Built as the study's variant A for everyone (depth from the bank's distance, the bed seen through the shallows, foam at
  banks and round what stands in the water, the waterline on what stands in it, two drifting ripple layers and a stream's
  flow along its own course, the sky of the hour with a glint, rain rings, the lamps' streaks after the light map, no sky
  in caves and under roofs) and variant B as *Options › Graphics › Water reflections* (on with a card, off on a software
  renderer; drawn only when water is on screen; the web game, once named here, left in 0.41.0); variant C dropped. `MaterialDef.water` (`WaterLook`),
  `render/water.rs` (the map's water field, the shader), `status` `water=`, autoplay `reflections on|off|auto`. Content:
  *Sea water*, *Brook water*, *Cave water* in the example and the starter library; the library's liquids drawn as water.
  The study's weak spots mended: dusk no longer black-brown, the brook green without the herringbone, the harbour's
  shoreline without steps, the pond without the olive ring, the mine pool without the seam. The pictures and the frame
  times are in `target/water/page.html`.

  **Decided (the user, 2026-12-08).** "Water I want a better water, with the illusion of depth
  and simple reflection. Also should water flow more freely instead of the crude animations it
  has now".

  **Goal.** Water that reads as water: shallow and clear at the bank, deep and dark further
  out, the sky and what stands at the bank mirrored in it, and a surface that moves without
  steps or a visible repeat.

  **Today.** Water is a ground material like grass (`render/ground.rs`): one painted texture of
  four frames stepped by the clock (`MaterialDef::frames`, `fps`) and slid as a whole
  (`scroll`), with a rim band and a shore fade (`rim`, `shore`: the distance to the bank is
  already in the cell texture). Nothing is seen through it or in it, and the starter library's
  ripple maps are unused (*Known gaps*).

  **Design.** The defaults below are the session's proposal, not yet the user's: a look study
  comes first and the user chooses from its pictures.
  - **A look study first** (as for the painted look and the 3D scene): the harbour, the
    village stream and the forest brook, each today and in two or three variants, by day, at
    dusk and at night, still and in motion (a short clip or a strip of frames). It also
    measures a frame's time on the card and on the web game.
  - **Depth:** the colour and clearness follow the distance from the bank: at the edge the bed
    (sand, pebbles: a bed texture of the material) shows through, wobbling a little with the
    surface; further out it darkens to the deep colour. Piles, rocks and a boat's hull fade
    below the surface instead of being cut off at it. No real depth is stored: the ground
    stays flat, and a map needs no new painting.
  - **Reflection, simple:** the sky's colour of the hour and the weather, a glint toward the
    sun or the moon, and the mirrored shapes of what stands at or over the water (trees,
    piers, bridges, buildings, lamps and lit windows at night, figures), broken up by the
    surface's movement and fading with depth of view. One cheap way is chosen in the study (a
    mirrored drawing of the scene's models into a smaller picture, or the screen's own picture
    read mirrored); weak cards may get sky and glint only (the web game, once named here, left in 0.41.0; a player's
    option under *Graphics*).
  - **Flow:** the stepped frames and the sliding texture leave. The surface is two or three
    layers of ripples (the unused ripple maps) moving across each other and bent by noise, so
    it never repeats or jumps. A still water (pond, harbour) drifts gently with the wind; a
    stream runs in its direction, faster in the middle than at the bank, and turns with its
    bed (the direction found from the water's own shape, with the material's `scroll` as the
    creator's word where they want it otherwise). Foam where it meets the bank, piles and
    rocks; rings where rain falls and where a figure wades or a bobber lands.
  - **Creators:** a material's *Water* section in its form (colours of the shallows and the
    deep, how far the bank's clearness reaches, the bed's texture, ripple size and speed,
    reflection strength); the starter library's water, deep water, swamp and lava-like
    materials set up with it, so a project gets it by updating the pack.
  - **What stays:** fishing spots, shallows walked through, decks and bridges over water, the
    minimap's and the world map's water.

  **Engine.** To confirm with the user in a short plan after the study: `MaterialDef.water:
  Option<Water>` (the section above; `frames` / `fps` / `scroll` keep working for materials
  without it), the water's surface drawn in the 3D scene after the ground with the scene's
  depth, and the mirrored picture. **Breaking:** the look of every map with water.

  **Touch points.** `render/ground.rs` (the material's share, the shore distance),
  `render/scene3d.rs` (the pass, what is mirrored), `gfx::material` (WGSL, WebGL2's limits),
  `render/lighting.rs` and the weather (sun, moon, rain rings), `defs.rs` + `schema.rs`
  (`SECTIONS`, `FILES`, `UNITS`), the editor's map view (`scene.rs` draws with the same pass),
  the player's options, the golden pictures with water in them.

  **Example.** The harbour, the village stream and pond, the forest brook, the mine's depths
  (dark, still, a lamp's glint).

  **Verify.** The study's places again with the built water, by day, dusk, night and in rain;
  a strip of frames a second apart shows no jump and no repeat; a figure wading, the bobber,
  a boat and the piers' piles; frame times against the study's (`RUSTPG_PERF=1`) on the card,
  on lavapipe and in the web game; the editor's map view; the manual's materials chapter and
  its pictures.

- [x] The world's people: what every character does, and how it looks — `feature/living-people`

  **Decided (the user, 2026-12-08).** "the smith brom isn't hitting the ambos correctly. We
  should look at the animations and behavior of all NPCs so the world behaves correctly".

  **Goal.** Whoever is watched in Emberbrook does something believable: the hammer lands on
  the anvil, the broom on the floor, the sitter on the chair; nobody works at thin air, walks
  into a wall, stands in a doorway all day or sleeps beside the bed.

  **Design.** The defaults are the session's proposal.
  - **An audit first, of everyone:** each character of the example followed through a whole
    day with the clock run fast (`RUSTPG_AUTOPLAY`, the schedule's and the activities' status
    lines), a close picture at every stop and of every activity (`ActivityKind`: craft, farm,
    chop, mine, sweep, fish, read), of sitting, sleeping, eating, keeping a stall, patrolling,
    and of the monsters' and animals' idling. The result is a table, a line a character and
    stop: where they stand and face, what the tool or hand meets, whether the clip and its
    effect (sparks, chips, dust, the bobber) fall on the same moment, how they get there and
    away. The user sees the table and the worst pictures before the mending starts.
  - **Brom at the anvil** is the first line: where he stands and faces against the anvil's
    top, which hand holds the hammer, the clip's lowest point against the anvil's height, the
    sparks' place and moment.
  - **Mending, content first:** a stop moved or turned, a use spot or a work spot on the prop
    (`PropDef::use_spot`), a schedule's hours, the clip chosen for an activity, a tool given
    to the hand. What the kit's clips can't show (a hammer blow that ends at a set height, a
    two-handed sweep) is a new or mended clip of the kit (`scripts/art/kit`).
  - **What content can't mend is proposed, not built:** likely candidates are an activity
    aimed at a thing (the character stands at the prop's work spot, faces it, and the stroke
    ends on its top whatever the heights), effects timed by the clip instead of the clock, and
    a status line that says for each character what it does and at what. Each is put to the
    user with the audit's pictures (CLAUDE.md, *Content first*).
  - **It stays so:** a check that walks the example's schedules and fails when a stop can't be
    reached or an activity has nothing to work at, and the same as a line in the editor's
    Problems for a creator's own project.
  - **After the new figures:** the audit's pictures are taken with the figures of 0.40.0
    (*Better heads*, *Body types*) in place: other builds reach differently.

  **Engine.** None decided; the audit's proposals, each confirmed by the user.

  **Status.** Audit done 2026-12-09 (55 characters, 119 lines, the table and pictures in `target/living-people/page.html`), content mended
  the same day: the tavern's sitters, the beds' pillows, the benches, Hal's, Beth's and Wren's farm stops, Jorun's and Bram's work
  (standing, no hammer clip), Ansel's book and bed, the cow and the sheep, Finnick's chair. What remains: Brom's blow at the anvil, a
  hoe clip that reaches the ground, kneading and grinding clips (kit clips), the engine proposals (an activity aimed at a thing, effects
  timed by the clip, a status line per character), the schedule check and its Problems line, and a look again at the sit clip, which
  leans forward (small children on chairs, a Down-facing sitter drawn in front of its seat); the audit after the new figures.
  Kit clips made the same day (`feature/people-clips`, the pictures in `target/people-clips/page.html`): `Forge_` (the smith's
  one-handed blow onto the anvil's face, the hammer down as the sparks fly; the Smith's Hammer a hand hammer; Brom's anvil 3 px
  nearer), `Hoe_` (the blade into the ground where the soil flies), `Sit_` (upright, hands on the thighs, one seat height for every
  build: Lotte sits on her chair) and `Knead_` (made, played by no activity: an activity plays its kind's clip and every kind but
  *Read* throws its own effect). Still open: the kneading's wiring (an activity's own clip, or a kind without an effect), the
  sparks' place (drawn over Brom's head when he faces Up, about 40 px from the hammer), effects timed and placed by the clip, an
  activity aimed at a thing (the anvil's face is beyond a smith's reach from the tile in front: the blow bends far over it), the
  status line per character, the schedule check, the Down-facing sitter drawn in front of its seat.
  Engine parts done the same day (`feature/people-engine`, approved by the user 2026-12-09: "People: Do the engine
  parts"; the pictures in `target/people-engine/page.html`): effects from the tool's tip at the clip's stroke mark
  (`ClipMap::hit`; the kit's `Forge_` and `Hoe_` marked), an activity's own animation and its prop (`Activity::anim`,
  `at`), a prop's work spot (`PropDef::work_spot`: the anvil, the dough table and the millstone; the anvil back where it
  stood), the kind *Working* (Bram and Jorun knead), the status line `work=`, the schedule check (Problems and the test
  `the_examples_schedules_can_be_walked`; the chapel's table moved off Ansel's way). The sitters were content: the
  seats' spots sat a Down-facing sitter on the seat's front edge and a sideways one beside its seat, and the chairs'
  seats stood above the kit's seat height (chairs 24 world pixels high now, spots over the seats). Still open: the
  audit again after the new figures; the starter's stools and pews keep their old spots (unused in the example,
  not checked); a `knead` row in the model check's list of extra animations.
  Audit again after the new figures done 2026-12-11 (`feature/living-people-2`; 125 stops of the example's scheduled and
  placed characters, a picture of each, before and after, in `target/living-people-2/page.html`; 114 right as they were, 11
  mended). Found and mended (content): the dock workers' carry stops had empty arms (the harbour map's triggers give Wat,
  Brannoc and Nell a crate with *Carry prop*, Nell from 11:00 to 17:00), Wat stood in the lane so that Nell stuck behind him
  for an hour (his stop moved to the stack's east side), and the starter's stools stood 6 px above the kit's seat height with
  spots at their front edge (12 px high now, spots centred on the seat like the chairs'; the pew and the bench were right; six
  stops in the dock tavern sit on stools); the model check lists `knead`. Everything else showed the hammer on the anvil's face,
  the hoe in the soil, hands at the dough and the millstone, the broom on the floor, sitters on their seats and sleepers with
  the head on the pillow. Leftovers, engine proposals (not built): a character *visiting* another map is built again from its
  placement and wears other colours there (the dock workers' green and red in the dock tavern against the blue they wear at
  home), so a visitor should keep its home look; a placed character can't start out carrying a prop (the crate is set by the
  harbour's *Map enter* and *Hour* triggers, so a game loaded from a save inside the harbour shows empty arms until the
  next trigger): a *Carries* field on a character's placement, or the carried prop kept in saves.
  Both leftovers were built on `feature/weak-spots-3` (2026-12-11): a character without colours of its own wears its
  body's default colour everywhere, and a carried prop is kept by saves (`EntityState::carrying`) and may be placed
  (`EntityInstance::carrying`). Nothing else of the lists above is recorded as open but the starter's pews and its unchecked stools' spots.

  **Touch points.** `runtime/activities.rs`, `schedule.rs`, `patrol.rs`, `furniture.rs`,
  `barks.rs`, `render/scene3d.rs` (held tools), the example's characters, schedules and maps,
  the starter library's props (work and use spots), the kit's clips, `editor-core` `problems.rs`.

  **Example.** Everyone in Emberbrook, the harbour, the farm and the mine; the starter
  library's working props.

  **Verify.** The audit's table again after the mending, every line with its picture; Brom's
  blow as a strip of frames from two sides; a whole day run through without a character
  stuck (the check above); the manual's chapter on schedules and activities.

- [x] Kit body refinements: real shoulders, better hands — `feature/kit-body`

  **Done (2026-12-09, `feature/kit-body`).** The kit's bodies and every outfit are light meshes
  (`lowpoly.py`): shoulder variant B, four fingers, the fist closed round the grip line, outfits for
  each playable head; the gear and the hair and headwear of the kit's own heads are light meshes made
  from their voxels (`lightgear.py`); cloaks remade over both shoulders. Applied to the starter library
  and the example; the study's sheets are in `target/kit-body-study/` (`study.html`). Still smoothed
  voxels: the kit's own heads (goblin, goblin_scout, brute, skeleton, skeleton_f, giant, fiend, imp,
  kobold: their faces are painted in the smoothing, a light mesh would lose them) and the 58 sculpted
  creatures (a later item). Weak spots left: a pendant's chain (the amulet) still wobbly; a hand
  swinging back in the walk touches the cloak's edge; the cloak's collar shows as a ring from the side;
  a skeleton's bones slimmer than before (crossbows: their grips moved to the stock's middle, 2026-12-09:
  the models of the crossbows, spear and lance are built for them now, **grips done**).


  **Decided (the user, 2026-12-08).** "The arms seem to be mere tubes that loosely attach to
  the torso, let's give the figures real shoulders. The hands are quite ugly too, we should
  remodel them a bit".

  **Goal.** A figure's arm grows out of its body: a shoulder with a rounded cap, a collarbone
  line and an armpit, an upper arm and forearm with a little shape, and a hand that reads as
  a hand at the creator's close-up and still holds a tool at game size.

  **Today.** The kit's limbs are sections swept along the bones (`scripts/art/kit/figure.py`):
  the arm is a tube that starts at the shoulder joint beside the torso, whose outline ends in
  a slope to the neck; the hand is a flat slab with slits for fingers and a thumb block.

  **Design.** The defaults are the session's proposal.
  - **A look study first,** on three builds (a slight one, the standard, a broad one) and both
    sexes, bare and in a shirt, plate and a robe: today beside two or three variants, at rest,
    arms raised, reaching forward and swinging a hammer, close and at game size. The user
    chooses before the kit is rebuilt.
  - **Shoulders:** a deltoid cap over the joint that belongs to torso and arm both; the
    collarbones and the shoulder blades meeting it; the chest's and the back's muscles running
    into the upper arm, so there is an armpit and no gap or step when the arm lifts. The
    skin's weights round the joint are painted for it (a raised arm must not pinch or fold
    the chest), tried in every clip the kit has.
  - **Arms:** a little taper and swell (upper arm, elbow, forearm, wrist) by build, stronger
    on the broad builds, slighter on the slight ones and on women.
  - **Hands:** remodelled: a palm with a heel, a thumb set off at its own angle, four fingers
    with knuckles, slightly curled at rest; a fist and a grip that really close round a
    handle (the grip clips of `clips.py` and the engine's *Grip* items lay tools along the
    thumb: that line must stay where it is, or every held item moves). Fingers stay one piece
    each unless the study shows that game size needs fewer; no finger bones are added unless
    the user wants them (the rig is shared with every clip).
  - **Clothes and armour follow:** sleeves, pauldrons, gloves and gauntlets are rebuilt round
    the new shoulder and hand, for every build.
  - **Built as low-poly meshes, not from voxels** (agreed by the user on 2026-12-08, after a
    kit build ran a Blender out of memory: "agreed add this to 0.41.0"). Today every piece
    starts as voxel blocks, is voxel-remeshed finely, smoothed and reduced to its triangle
    budget (`smooth.py`); the fine mesh in between costs 2 to 6.5 GB a Blender process. The
    new bodies and their outfits are modelled directly as light meshes instead: sections
    swept along the bones, modelled caps and joins, one level of subdivision for roundness,
    edge loops where the joints bend; no voxel step, no reduction. The look study builds one
    body and one outfit both ways (the look, the bending at shoulder, elbow and knee, the
    triangles, the build's memory and time), and the user decides there. Gear, creatures,
    hair and headwear follow piece by piece afterwards (both routes write the same kind of
    file); the Meshy heads stay reduced from their dense meshes, a head a process.
  - **With the other figure work:** built on the kit as 0.40.0 leaves it (*Better heads*,
    *Body types*), and before the lighter second mesh and the bestiary and manual pictures
    are redone, so those are made once. The audit of *The world's people* uses these figures.

  - **Chosen (the user, 2026-12-08, after the look study's two rounds; `target/kit-body-study/study.html`,
    scripts in `scripts/art/kit/lowpoly.py` and `scripts/art/kit/bodystudy/`):** the kit is built as
    low-poly meshes; the shoulder of variant B as in round 2 (the standard build a little sturdier,
    between round 2's and the voxel kit's); hands with four fingers; the empty fist closed tighter
    (a slit where a handle sits; no second hand shape, no finger bones); bust and chest at the
    reference's heights for both sexes (*Bodies remodelled from a proper reference*, done with this
    rebuild as one).

  **Engine.** None expected (art built by the kit's scripts, applied to the starter library
  and the example); a change to the rig or to how items are gripped would be proposed first.

  **Touch points.** `scripts/art/kit/figure.py` (torso, arms, hands, outfits), `kitlib.py`
  (weights, proportions), `smooth.py`, `gear.py`, `clips.py` (grips), `build.py` / `apply.py`,
  the kit's manifest, the starter library's and the example's figures and held items.

  **Verify.** The study's poses again on the rebuilt kit, every build and both sexes; each
  clip as a contact sheet (`model_sheet`) looked at for pinching at the shoulder; a sword, a
  bow, a hammer, a broom, a fishing rod and a shield in the hand, close; the creator's
  previews and a village scene at game size; triangle counts and the game's frame time
  against today's.

- [x] Kit creatures as light meshes — `feature/creatures-lowpoly`

  **Done (2026-12-09, `feature/creatures-lowpoly`).** 51 of the 58 sculpted creature files are light meshes
  modelled directly like the bodies (`scripts/art/kit/beasts.py` over `lowbeast.py`): sections swept along the
  bones, heads with a snout, a lower jaw, ears, horns, eyes and teeth, wings and fins as thin surfaces, paws,
  hooves and claws, one subdivision, the shade baked (`lowbeast_ao.py`); same skeletons (rig templates), clips,
  heights, colours and colour features. About 1,000 to 9,500 triangles each (the dragons about 10,000), against
  the smoothed sculpts' 16,000. Applied to the starter library and the example; the comparison page is
  `target/creatures-lowpoly/page.html` (a local build product). **Still sculpted voxels:** the centaur and
  the drider (a humanoid's upper body: they wait for an item on the humanoid creatures, with the kit's own
  heads: goblins, skeletons, the brute…), and the earth elemental, the worm, the tiger, the snake and the cobra
  (their light versions were no better: a pebbled base, a stack of rings, wide bands for stripes, coils cutting into
  each other). **Weak spots left:** the quadrupeds' bodies are still rather tube-like from the side (the horse most), the wolf's muzzle long. The
  engine weighs the skin itself (the nearest bones), so a joint's weights can't be set where the mesh is made;
  that would need a field in the model (proposal, not made).

- [x] Bodies remodelled from a proper reference: the women's, and the men's with them — `feature/female-bodies`

  **Done with *Kit body refinements* (2026-12-09, `feature/kit-body`):** both sexes' bodies and every
  outfit rebuilt with the reference's landmarks (`lowpoly.py` `REF`), every build and race.


  **Decided (the user, 2026-12-08).** "The breasts of some female bodies seem to be too low
  on the chest. We should remoddel the bodies from a proper reference". And, the same day:
  "maybe the male bodies should also be remoddeled with a reference" (a maybe: the study
  shows the men remodelled too, and the user says there whether they are rebuilt).

  **Goal.** The kit's women have believable bodies in every build: the chest where it sits
  on a real ribcage, shoulders, waist, hips and legs in proportion to one another, the same
  under a shirt, a dress, leather and plate.

  **Today.** The female bodies are the kit's own shapes (`scripts/art/kit/figure.py`), made
  without a reference; on some builds the breasts sit too low on the chest. Which builds and
  races, and by how much, is the first thing the study measures.

  **Design.** The defaults are the session's proposal.
  - **A reference first:** proportions of the female figure taken from an anatomy reference
    for artists (landmarks as shares of the body's height: collarbones, the chest's line,
    the ribcage's lower edge, waist, hips, crotch, knees), written down as a table the kit's
    script reads, for each build and adapted to each race's stature (dwarf, halfling and
    gnome are no scaled-down humans). A Meshy body as a shape reference, as the heads were
    made, is an option the study offers with its credits; it needs the user's word.
  - **A look study,** before the kit is rebuilt: today beside the remodelled bodies, every
    build, front, three-quarter and side, bare (the kit's underclothes) and in a shirt, a
    dress, leather armour and plate, close and at game size; the user chooses.
  - **The body:** the chest set on the ribcage at the reference's height and shaped by build
    (never the same shape scaled), the ribcage, waist and hips remodelled with it, the back
    and the shoulder blades to match; modest and plain, as the rest of the kit.
  - **Clothes and armour follow:** every outfit is rebuilt round the new body, so cloth
    drapes from the chest and armour has room without a moulded shape.
  - **Built as low-poly meshes, not from voxels:** as *Kit body refinements* says (one
    decision at the one study): the remodelled bodies and the outfits round them are
    modelled directly as light meshes, with the reference's landmarks as the sections'
    places.
  - **With the other figure work:** together with *Kit body refinements* (one study, one
    rebuild of the outfits, if the user agrees), on the kit as 0.40.0 leaves it, and before
    the lighter second mesh and the bestiary and manual pictures are redone.
  - **The men's bodies:** the same reference work for the male figure (its own table of
    landmarks: shoulders' width, the chest, ribcage, waist, hips, the legs' length), and the
    same sheets in the study, today beside remodelled, every build and race. Rebuilt with
    the women's when the user says so at the study; then every outfit is rebuilt once for
    both.

  **Engine.** None expected (art built by the kit's scripts, applied to the starter library
  and the example).

  **Touch points.** `scripts/art/kit/figure.py` (the female torso, the outfits), `kitlib.py`
  (proportions by build and race, weights), `smooth.py`, `gear.py`, `build.py` / `apply.py`,
  the kit's manifest, the starter library's and the example's figures.

  **Verify.** The study's views again on the rebuilt kit, every build and race; each clip as
  a contact sheet (`model_sheet`) looked at for the chest and the waist when walking,
  running, bending and swinging; every outfit on every build; the creator's previews and a
  village scene at game size; triangle counts against today's.

- [x] Tails back on tieflings and dragonborn — `feature/tails`

  **Done with *Kit body refinements* (2026-12-09, `feature/kit-body`):** the tail is part of the
  tiefling's and the dragonborn's light bodies, both sexes, every build, under every outfit; their
  cloaks are built for each tailed head with a slit for the tail. The kit's fiend, imp and kobold keep
  the tails of their voxel head files (not looked at again in this pass).


  **Decided (the user, 2026-12-08).** "Due to the head rework, tieflings and dragonborn seem
  to have lost their tails. This should be fixed in 0.41.0".

  **Goal.** Every figure of a tailed race has its tail again: tieflings, dragonborn, and the
  kit's fiend, imp and kobold if they lost theirs the same way; in every build, for both
  sexes, under every outfit.

  **Today.** The kit grows the tail out of the body its own heads are built with
  (`scripts/art/kit/figure.py`: `body(tail=True)` and `tail()`, asked for by the race in
  `kit.py`; a tailed figure has a death clip of its own, `clips.die_name`). The figures of
  *Better heads* (0.40.0) stand on the Meshy heads' bodies, which are built without it.

  **Design.** The defaults are the session's proposal.
  - **The tail as the body's own part again,** for the bodies the new heads stand on: the
    tiefling's slim with its tip, the dragonborn's thick at the root and tapering, in the
    figure's skin colour (the tiefling's tip dark as its horns), sized by build.
  - **It moves:** the tail's bones and their sway in the walk, run, idle and fight clips,
    and the death clip, tried as they were made; nothing stiff.
  - **Clothes make room:** robes, dresses and cloaks let the tail out or fall over it
    without it cutting through, armour's skirt plates too; checked for every outfit.
  - **With the body work:** built with *Kit body refinements* and the bodies from a
    reference (the tail is part of the body those rebuild, as a low-poly mesh if that route
    is chosen), so it is made once. If the user wants the tails sooner, the voxel route can
    put them back on the 0.40.0 bodies as they are.

  **Engine.** None expected (art built by the kit's scripts, applied to the starter library
  and the example).

  **Touch points.** `scripts/art/kit/figure.py` (`body`, `tail`), `meshyhead.py` and the
  body the Meshy heads are built on, `kit.py` (the races), `clips.py` (the tail's motion,
  the death clips), `build.py` / `apply.py`, the starter library's and the example's
  figures.

  **Verify.** Each tailed race, both sexes, every build: back and side views bare and in
  every outfit; contact sheets (`model_sheet`) of walk, run, idle, attack and die looked at
  for the tail's motion and for cloth cut through; in the game at game size from behind,
  and in the creator's preview; the bestiary's fiend, imp and kobold.

- [x] Figures from base meshes: the humans first, the other races when their meshes come — `feature/figures-from-meshes`

  **Done (2026-12-14).** Marked done by the user on 2026-12-14 for 0.41.0's release; what its status notes name as open waits on 0.42.0's list or in the backlog.

  **Decided (the user, 2026-12-09, after the pilot `target/meshy-figure/page.html`).** "1. go 2. unfortunately I cant add hand
  bones 3. meshy forbids nudity 4. clips should be there now 5. remove the face choice for now 6. woman is there now — go now,
  tell me when you need more models". Rust changes approved where needed, each small and generic. Later the same day: both
  meshes come with one identical set of twenty clips (Meshy exports at most twenty: the set for every race); sweeping stays
  the kit's clip, felling plays `Right_Hand_Sword_Slash`, mining `Heavy_Hammer_Swing` (each with its stroke mark),
  `Axe_Breathe_and_Look_Around` stays the stance with a weapon drawn, sitting takes the better of `sit_straight` and the
  kit's `Sit`. Nothing merges into `develop` until the pair is complete and the user has looked at it.

  **Status (2026-12-09): the human pair built, not merged.** Engine: masked colour features, builds by bone scales, the grip
  point, running (`f9db1258`). Kit: `bodies.py` (a table per body), `meshbody.py`, `meshclips.py`, `meshfigures.py`,
  `garments.py`, `headpieces.py`; `build.py --mesh`, `apply.py --mesh`; the base meshes in `scripts/art/kit/base/`. The
  starter library and the example: `hero`, `heroine`, their builds and the 52 people of the cast on them on the new bodies,
  every outfit, a cloak, hair, beards and headwear for them; the kit's human files removed. There was no face choice to
  remove (the creator offers hair and beard only). Pictures: `target/figures/page.html`.

  **Second pass on the clothing (2026-12-10).** Garments draped over a smoothed body (standing off, gathered at the belt, rims
  at cuffs, collars and necklines), armour with its own forms, shade baked into the cloth, skirts lying on the lap when
  sitting, panels and the cloak with thickness, folds and curve, long hair and beard with volume; the body decimated before
  it is dressed (`meshsimplify.py`): outfits 4.5–7.5 k triangles (were 10–24 k). Before and after on the page.

  **Races and cloth that swings (2026-12-10).** Dwarves, elves, half-elves, halflings and gnomes from the user's meshes
  (`feature/figure-races`, merged into this branch), the engine's sway chains (`ModelDef.sway`) on every race's cloak, robe
  and dress, develop merged in. Mends: the cloak's sides tucked behind the arms (no arm through its front edge), its collar
  on each body's own neck and shoulders, above the ankles on the short races; long hair and the ponytail over the widest
  back (the plate's backplate); mining aimed at a rock face (`Aimed_Heavy_Hammer_Swing`); a sway collider round a chain's
  fastening narrowed, not ignored. Half-elves measured: as tall as humans. Pictures: `target/figures/races.html`.

  **Seventh pass (2026-12-10).** Half-orcs (new ids `half_orc`, `half_orc_f`: the orcs keep `orc` / `orc_f`), tieflings and
  dragonborn from the user's meshes, applied to the example and the starter library; horns found on the mesh and cut round
  (`meshprep.horn_mask`, `headpieces.room_for`), tusks kept free of beards, dragonborn without hair or beards and with an
  open cap; green and deep-red skin masks; beards' root line at the jaw's angle, the long beard finer (5 x 6 chains). The
  old kit's hair and beards fitted to the new heads as a pilot (pictures only, not applied: the maintainer chooses). Open:
  tails (the meshes have none), the orcs on half-orc bodies (a proposal on the page). Pictures: `races.html#pass7-hair`,
  `#pass7-races`.

  **Fifth pass (2026-12-10), after the user's look:** "The cloak is strange, normally it would fall over the shoulder and be
  locked somewhere on the front on the neck or upper chest. The hooded cloak: the hood isn't really connected to the cloak.
  Long hair and beard look like they are just painted onto the base mesh". The cloak is a yoke lying on the shoulders,
  closed by a brooch at the throat and open below, falling straight; the hood grows out of its neckline (its cowl on the
  yoke); hair and beards are shells and masses with volume and locks, a long beard a body of hair; the helmet encloses
  pointed ears (the hood did); `ModelDef.held_scale` (approved) draws what small folk hold smaller; every body has a `sleep`
  clip (the lie-down's end on a mattress) and the engine turns and moves a sleeper so its head lies on the pillow
  (approved); the ore veins have a work spot. Pictures: `target/figures/races.html#pass5`.

  **Sixth pass (2026-12-10), after the user's look:** "many hair styles look odd because there is no hair behind the ears";
  "Beards grow on the face and they hang down from the face, beards don't stick to the neck"; the cloak without the hood
  has "strange creases near the back of the neck"; "mining and chopping should get an animation"; long beards "look somehow
  wrong": beards as hair with a simple physics simulation, as the cloaks and skirts have. The hairline runs to the ear's root
  and on behind the ear (the root found on the mesh); beards grow from the face above the jaw's line only and hang from it;
  long beards, long hair and the ponytail hang on sway chains (no engine change: chains anchored on the head bone, colliders
  on torso, neck and shoulders); the cloak's nape is draped flat; gathering plays the model's `mine` / `chop` clip by the
  tool kind (approved engine change, `runtime/gather.rs`). Pictures: `target/figures/races.html#pass6`.

  **Status (2026-12-12): merged into `develop`; the item stays open for what is listed below.** All nine playable races,
  man and woman each (18 bodies), are built from the maintainer's base meshes, with every build, outfit and the people of the
  cast on them; the kit's old files of these races are gone from the starter library and the example. The plate armour is a
  Meshy-made suit fitted to every body by `scripts/art/kit/meshyarmour.py` (`feature/meshy-armour`); hair, beards and the open
  helmet are Meshy-made pieces fitted by `scripts/art/kit/meshyhair.py` (`feature/meshy-hair`): short, long, shoulder length,
  bob and braid hair, short, long and dwarf beards, a rigid open helmet (the dragonborn's an open helm for the snouted head).
  The sixth, seventh and later passes above are in the CHANGELOG (*Unreleased*, *Figures*).
  Done on `feature/old-figures-leave` (2026-12-12): the old figures left (the playable bodies' bone-scaled builds, the orcs'
  builds and the cloaks nobody wore: 149 model definitions and 89 files each), and the cast got its own looks (24 characters
  and 23 placed people: hair, beards, skin, clothing colours, outfits by work); the dresses' dark hems, a sleeper's skirt and the
  tabard through a half-orc's cloak mended.

  Done on `feature/meshy-pieces-2` (2026-12-12): the Meshy bun, mohawk (a narrow crest to the nape), men's ponytail and hood (placed
  whole, its cape under the cloak) fitted to every head; tails on
  tieflings and dragonborn (`tails.py`, a piece with a sway chain); a clearer chest line and waist on the women's breastplate; the
  halfling's long beard shorter.

  **Open.**
  - ~~A two-handed chop clip~~: done on `feature/figure-follow-ups` (2026-12-13, `meshclips.chop`, every body). Mended on
    `feature/figure-touches` (2026-12-13): the left hand was up to 17 cm off the haft (the left arm, fully stretched, couldn't reach a
    place higher up the haft than the right hand; seen from behind it hung beside it); it holds the haft below the right hand now, near
    its end, within 0.1 to 3.2 cm of it on every body through the whole clip (the swing's arc bulges out to the right half as far). Left:
    the engine turns the axe's blade with the forearm, so at the blow its edge faces mostly down (the right elbow out to the side turns
    it some 25 degrees toward the trunk's side, not more without changing the blade's path); mining keeps the hammer's swing.
  - ~~The hood's cape over plate~~: the maintainer's choice (2026-12-14) was hoods without the shoulder cape everywhere: done on
    `feature/hood-no-cape` (`meshyhair.cut_level`, `tuck`; the dragonborn's `headpieces.HOOD_COWL` 0), so no engine addition is needed.
    The dwarves' hood over plate still shows a few spots of the pauldrons' raised edges at its hem, as before; the dragonborn woman's helm, measured as the man's now,
    still comes down over her brow; a seated tail hangs through the chair's back to the floor and a sleeper's lies inside the mattress (furniture is no collider).
  - ~~Beards over the mouth~~: mended on `feature/plate-touches` (2026-12-13): the head marks took the nose's underside for the lips on
    the Meshy heads with flat lower faces; the mouth is now read off each head's painted face (`meshyhair.painted_mouth`) and the beard
    opened round it (`mouth_open`): on every head allowed a beard the moustache's lower edge sits within 5 mm of the upper lip in the middle (a dwarf
    man strong's long beard 9 mm above it) and covers neither the mouth nor its corners (table and pictures on `target/plate-touches/page.html`); the cut edges are a little sharp
    seen close.
  - ~~Who may wear a beard~~ (the maintainer's rule, 2026-12-13): elves of every kind none, half-elf and halfling men may, dwarves of
    both sexes may, human, half-orc, gnome and tiefling men may, dragonborn and the other women none. Only the elves broke it: on
    `feature/plate-touches` their beard pieces were no longer offered; on `feature/hood-no-cape` (2026-12-14) the four pieces
    (`elf_m_beard_short`, `_long`, `elf_m_strong_beard_long`, `elf_m_heavy_beard_long`, 863 KB together) are no longer made
    (`bodies.grows_beards`) and left the library and the example (the drow's figure, an elf's, wore none). The monsters' kit beards (`kit_beard_*`, e.g. on `skeleton_f`, the goblins and the giants) are left as they were.
  - Hats (straw, chef, wizard) are still the kit's scripted pieces.
  - ~~The plate on dwarves and half-orcs~~ (looked at 2026-12-13): the fit's "body out by more than 1 cm" (half-orc man
    strong 15.5 %, dwarf woman heavy 14.9 %) counts hidden body points, never drawn, that lie behind a plate face between the thighs
    and under the faulds; counting only points facing the plate it is 1.2 to 2.5 % on the half-orcs (humans 2.0), 1.9 to 3.3 % on
    dwarf men and 3.0 to 4.4 % on dwarf women (the bust and belly under the breastplate). Mended on `feature/figure-touches`
    (2026-12-13): their strong and heavy builds' plate is fitted on the sturdy body and moved as the body moved into the build, then
    given the build's forms (`meshyarmour.follow`, `shape_torso`): strong broader in the pauldrons and deeper in the chest, heavy round
    over the belly; the men's three builds now read apart in plate, the women's less (their strong and heavy plates change modestly). Facing points out by more than 1 cm: dwarves 2.7 -> 2.3, 3.2 -> 2.9,
    3.9 -> 3.6, 4.4 -> 4.0 %, half-orc man strong 2.6 -> 2.5 %; worse on the half-orc man heavy (1.7 -> 2.4 %) and woman strong
    and heavy (2.2 -> 3.2, 1.3 -> 1.8 %: at the shoulders' tops and the thighs' tops, under the gorget and the faulds, not drawn).
    Mended on `feature/plate-touches` (2026-12-13): the half-orcs' builds' plate thicker in the arms and legs, a raised yoke, the
    heavy woman's faulds back at the seat: half-orc man heavy 2.4 -> 1.70 %, woman strong 3.2 -> 1.9 %, woman heavy 1.8 -> 1.3 %
    (the earlier 1.72, 2.17, 1.28 %); nothing comes through in walk, attack and sit. The dwarf women's strong and heavy plate take
    the men's forms (pauldrons, chest, belly): 3.6 -> 3.1 % and 4.0 -> 4.0 %. Left: the other races' builds are widened as before.
  - A seated figure's cloak still reaches the floor behind the seat (a chair is no sway collider); the skirt's hem and the robe's
    lap are better (a seated dress hangs over the shins), a sleeper's robe still shows the legs through it in places.
  - New builds for the playable bodies (the bone-scaled ones left); children's and old people's bodies for the cast.
  - **Deferred by the maintainer (2026-12-12):** the look of the old creatures (goblins, troll, ogre, herb woman, tiger,
    snake): "We'll do the creatures later. Let's concentrate on the playable races first". The orcs stay the Meshy models they are.

- [x] The harbour becomes a port town, with a ship to board — `feature/port-town`

  **Done (merged into `develop` on 2026-12-10).** The harbour is *Brindle Cove*, a walled port town
  (112 x 76: walls with towers, the West Gate and the barred Hill Gate, wall walks and stairs, the Long
  Quay with the *Grey Heron* moored along it, piers, a canal with bridges, market, temple, rich quarter,
  docks, fishers' shacks, a lighthouse); the *Drowned Anchor* with its taproom as a map of its own;
  Captain Isolde Varr sells the passage to Gull Isle (`harbour.rhai`: `passage_fare`, `travel_by`); the
  ship and the city walls are Blender kits (`scripts/art/props/ship_kit.py`, `town_wall_kit.py`). The
  plan below is kept as it was written.

  **Decided (the user, 2026-12-08).** "The Harbor should be a real fantasy city. I want to
  replace the makeshift harbor with a fantasy port town that shows the potential and
  capabilities of the engine. I'd also like a real ship lying in port players can board over a
  plank, speak with the captain and book a fare to another place (island or another town)".

  **Goal.** The example's showpiece: a fantasy port town a player wants to walk through and a
  creator wants to take apart, and at its quay a ship that is a place: up the gangplank, a
  word with the captain, a fare paid, and the voyage ends somewhere else.

  **Today.** `harbour.map` is a quay with a pier, a few stalls and a moored rowing boat; the
  ship is the vehicle `ship` of the world map (passage bought on the travel screen, 0.38),
  with `ship_deck.map` and `gull_isle.map` as separate maps.

  **Design.** The defaults are the session's proposal; a plan with a sketch of the town goes
  to the user before it is built.
  - **A plan and a look study first:** the town's layout as a drawn plan (districts, streets,
    the waterfront, where the ship lies, the gates and the ways to the village and the world
    map), a list of what has to be made new, and two or three mood pictures of the waterfront
    built roughly. The user chooses and corrects before the building starts.
  - **The town,** built with what the engine has and showing it off: a waterfront with stone
    quays, piers and cranes (the raised decks of 0.40.0), warehouses, a harbour master's
    office, a lighthouse (a round tower), a market square with stalls that keep hours, a
    tavern and an inn with rooms, a temple, a shipwright's yard, town houses in rows with
    upper floors, narrow lanes, bridges over a canal, town walls with a gate, street lamps
    and lit windows at night, gulls and harbour sounds. Districts differ: the rich quarter,
    the docks, the fishers' shacks.
  - **Its people** live by the clock: dockers loading, fishers landing their catch, a watch
    on patrol, merchants, sailors on shore leave in the tavern, children, a crier; schedules
    and activities as *The world's people* leaves them. A few quests of the town's own
    (a smuggled crate, a missing sailor, a debt at the tavern) and its shops' wares.
  - **New art** as kits in the starter library, so a creator builds a port of their own:
    town house and warehouse wall sets and roofs, quay and canal edges, a crane, crates,
    barrels, nets, ropes, a lighthouse top, market awnings, a town wall and gate. Made as the
    other props are (scripts; Meshy only with the user's word for the credits).
  - **The ship in port:** a real hull lying at the quay, seen from the town (masts, furled
    sails, rigging, a figurehead), with a gangplank from the quay to its deck that is walked
    over (a ramp deck). The main deck is part of the town's map; below decks (the captain's
    cabin, the hold) are rooms entered by a hatch and a door.
  - **The captain and the fare:** talking to the captain offers the places the ship sails to
    with their fares (in the example: Gull Isle, and a second town or island, small but
    real, so there is somewhere to arrive); paying starts the voyage: the ship casts off (a
    short scene), the journey runs as a world map journey does (hours pass, a chance of an
    event at sea), and the party steps off the same ship's deck at the other port. The way
    back is booked the same way there. A fare the party can't pay, a sailing that waits for
    the tide (a set hour), and a quest that needs the passage are in the example.
  - **Built on what exists:** the world map's passages and journeys (0.38), vehicles, zones,
    dialogs with choices, cutscenes. Whether a dialog can offer and sell a passage today is
    looked up first; if not, the smallest addition is proposed (likely one script function
    or action: start a journey by a named passage from here, paid or free).
  - **What happens to the old harbour:** it is replaced; its characters, quests, fishing
    spot and stalls move into the town with their uids kept (saves name them). The village's
    way to the harbour leads to the town's gate.
  - **Size and speed:** the town is the example's largest map; its loading time and frame
    time are measured against the village's (`scripts/perf/measure.sh`).

  **Engine.** None decided. Candidates to put to the user with the plan: the dialog-sold
  passage above; a ship as a structure with a walkable deck over water, should the decks of
  0.40.0 not carry it; anything the town's size shows up.

  **Touch points.** The example's maps (`harbour.map` replaced, `ship_deck.map`,
  `gull_isle.map`, a new port), `world_maps.ron`, `vehicles.ron`, characters, quests, shops
  and scripts; the starter library's new kits and structures (`scripts/art/props/`);
  `runtime/travel.rs`, `worldmap.rs`, `vehicles.rs`, `decks.rs` for what is looked up;
  `lang/de.ron`; the manual's pictures and the README's.

  **Example.** This item is the example.

  **Verify.** A walk through every district by day and by night with pictures; every
  character's day (the people check); each quest played through by autoplay; the voyage out
  and back, with too little money, at the wrong hour and from a save made at sea; the
  town's loading and frame times; the German translation complete; the manual's chapter on
  travel and the example's tour updated.

- [x] Interiors: four walls, rooms and levels, and their own light — `feature/interiors`, `feature/interiors-2`

  **Done (2026-12-14).** Marked done by the user on 2026-12-14 for 0.41.0's release; what its status notes name as open waits on 0.42.0's list or in the backlog.

  **Parts 1 to 3 are merged into `develop`** (part 1 on 2026-12-10 with `bugfix/interiors-mends`, part 2 `feature/interiors-2`,
  leftovers `feature/interiors-leftovers`, part 3 `feature/interiors-3` on 2026-12-11; the *Status* paragraphs below say what each
  built). Built: four walls with the near ones low, *Indoors* light, doors as models, houses left by their door, rooms divided by
  use with inner doors, doorways and curtains (the dock tavern divided), 28 floor plans in the starter library with two cellars,
  cellars closed by walls, the round room's far wall, a sleeper or sitter reached from beside the furniture, wall stubs going low.
  **Not ticked** because the *Verify* list at the end is not run in full (see the last *Status*).
  **2026-12-13:** what that left is done on `feature/finish-041`: the editor's collision view, `get_map` and the schedule check know a
  thin wall as a cut edge; lamps on every seen floor and lamps lit by the clock count for the windows; the wall lantern and the
  candle ledge can be put out; every floor plan and example interior is walked by a test (`walkable_interiors`); the editor's 206
  tests and the 77 play tests pass on lavapipe. Ticked by the user after their look.

  **Decided (the user, 2026-12-08).** "Interiors mostly have two walls nowadays, We should
  draw them complete with 4 walls (not obscuring the characters) and look into interior
  lighting. The interior lighting shouldn't come from the sun, it should come from the lights
  and windows in the building". And the same day: "Rooms and doors: Building interiors should
  be divided more realistically with rooms and doors, stairs and levels (where applicable).
  The variety of different houses for different purposes should be displayed".

  **Goal.** A house is a house inside: rooms for what is done in them, doors between them,
  stairs to a cellar or an upper floor where the building has one, and a smithy that is laid
  out unlike a bakery or a rich merchant's home. A room is a room: closed on all four sides, with the near walls never in the way
  of who stands behind them, and lit by its lamps, its fire and its windows: warm pools of
  light, dim corners, daylight falling in through the panes and gone at night.

  **Today.** The example's interiors are built with their two far walls only (the near ones
  would hide the room), and an interior map is lit *always bright* (`MapLighting`) or by the
  scene's sun as outdoors, with its shadows; walls drawn as blocks are cut down to a stub
  where they hide the hero (`iso::hides`, `Game::block_cuts`), nowhere else.

  **Design.** The defaults are the session's proposal.
  - **A look study first,** on the tavern, the smithy and a small house: today beside the
    variants below, by day, at dusk and at night, with the hero behind a near wall and
    with people on both sides of it. The user chooses the way near walls are shown and the
    light's mood before the rooms are rebuilt.
  - **Four walls:** every room is built closed. The two near walls (toward the viewer) are
    shown so nothing is hidden; the study compares (a) near walls always low (a knee-high
    course with the doors' and windows' frames marked on it), (b) near walls whole where
    nobody and nothing of use stands behind, opened where they would hide the hero, a
    companion, a character or what the pointer is over, (c) near walls as a fine outline
    only. Doors and windows in near walls stay usable and readable; walls between two rooms
    of one map behave the same, so the room the hero is in is the one seen into.
  - **Rooms and doors:** an interior is divided as its use asks, not one hall with furniture
    along the walls: a shop with its sales room, a store room behind and the keeper's
    quarters; a tavern with its taproom, kitchen, cellar and guest rooms upstairs; a farmhouse
    with one big kitchen-living room and a sleeping chamber; a smithy open to the forge with
    a small room behind; a chapel's nave and sacristy; a merchant's house with a hall, a
    study and bedrooms; a poor cottage of one room. Inner walls with doors that open and
    close (and lock: a private room is a place a quest or a thief cares about), doorways
    and curtains where there is no door. People use the rooms by the clock: the baker in the
    bakehouse before dawn, the innkeeper's family upstairs at night.
  - **Stairs and levels,** where the building has them from outside (a second row of
    windows, a tower, a cellar hatch): stairs and ladders that are walked, each level a map
    or a floor of one map as the engine does it best (looked up first: today upper floors
    are maps of their own, joined by portals, as the tavern's and the wizard's tower's); the
    study shows whether the level below can be glimpsed down a stairwell and whether a
    level change needs a fade at all. Inside and outside agree: the floor plan fits the
    building's footprint and its doors and windows sit where the outside shows them.
  - **A variety of houses:** floor plans as structures in the starter library, a few of each
    kind (cottage, farmhouse, town house, shop with living quarters, workshop, tavern and
    inn, chapel, warehouse, tower, manor), each furnished for its purpose, so a creator
    stamps a whole believable inside and changes it. The example shows them all: the
    village's houses, and the port town's (*The harbour becomes a port town*), which is built
    with these.
  - **Light from inside:** an interior no longer takes the sun. Its light is (1) its light
    sources (lamps, candles, a hearth, a forge: warm, flickering where they burn, off when
    put out), with shadows from the nearest few; (2) its windows: by day each lets in
    daylight of the hour and the weather as a soft pool on the floor and the wall opposite,
    at dusk orange, at night moonlight or none, and nothing through closed shutters; (3) a
    low fill so nothing is pitch black unless the creator wants it. A room without window
    or lamp is dark. Which side a window is on comes from the building, not from a guess:
    an interior knows where its outside is.
  - **Seen from outside** nothing is lost: the lit windows of 0.36.2 and the buildings made
    see-through keep working, and a lamp put out inside darkens its window outside.
  - **Creators:** the Build tool makes closed rooms (walls on four sides, a door where the
    portal is); a map's *Lighting* gains *Indoors* (lights and windows) beside bright, day
    and night, and dark; a window prop says how much light it lets in; the map view shows
    near walls as the game does, with a switch to see them whole; an inner wall and a door
    in it are placed as easily as an outer one, and a floor above or below is made and joined
    from the building's tab. A check names a room with no light at all, and one that no door
    leads into.
  - **The town's interiors are reworked in this release** (the user, 2026-12-08: "The town
    interiors should also be reworked in 0.41.0"): every inside of Emberbrook as it stands
    today (`tavern` and `tavern_upper`, `smithy`, `shop`, `bakery`, `apothecary`, `chapel`,
    `mill`, `farmhouse`, `house`, `stone_house`, `home_mira`, `finn_cottage`,
    `crier_cottage`, `wizard_tower` and its upper floor, `wayside`) is laid out anew with
    rooms, doors and levels as above, not only given its missing walls; what stands and who
    lives in them keep their uids, and the quests and schedules that name a spot inside are
    moved with it and played through again.
  - **The example and the library:** every interior of the example rebuilt closed and lit
    (the tavern and its upper floor, the smithy with the forge's glow, the shop, the bakery's
    oven, the chapel's stained glass, the houses, the mill, the wizard's tower, the cabin of
    the ship); the starter library's room structures the same.

  **Engine.** To confirm with the user in a short plan after the study: what rooms, inner
  doors and levels need beyond today's walls, doors and portals (looked up first; none may
  be needed); how near walls are opened (an extension of the block cut to every wall piece and to whoever stands behind);
  the *Indoors* lighting (window light as area lights from the window props, shadows for a
  few lights, no sun pass); `MapLighting::Indoors` and a window's light on `PropDef`.
  **Breaking:** the look of every interior; maps set to *always bright* stay so until
  changed.

  **Touch points.** `render/scene3d.rs`, `render/lighting.rs`, `render/iso.rs` (`hides`),
  `runtime/lights.rs`, `map/mod.rs` (`MapLighting`), `defs.rs` + `schema.rs`, the editor's
  Build tool and map view (`editor-core/src/build.rs`, `mapedit.rs`, `studio/src/scene.rs`),
  `problems.rs`, the example's interior maps, the starter library's wall sets, windows and
  room structures, the golden picture of the house (`tests/golden/house.png`, the map
  view's and the house's tab: looked at, then blessed).

  **Decided after the study (the user, 2026-12-09).** "Interiors: Walls always low, windows
  vanish 6px stub, Light inside by windows and lamps, corners should be dark 0.16 is okay.
  nearest one or two lamps or windows cast a shadow. a shaped patch following the hour. maps of
  their own, short fade". And on the first pictures: "Some walls have a black gap between the
  ground and the wall. I guess this is due to the exit door. We should remove this 'extra' floor
  tile and add a clickable door to exit the building." / "Also in the chapel, between the two
  rooms is a black gap, this could be removed and a wall can divide the building into rooms
  without that black gap." / "also keep in mind that I wanted doors between rooms that can be
  opened, closed and locked. I would suggest a 3D model with two states that can be turned to fit
  every wall".

  **Status (2026-12-09, `feature/interiors`; part 1).** Built: rooms by a flood fill (`rooms.rs`); the near
  walls always low (6 px), what hangs on them gone, far walls whole, in the game and the editor's
  map view (*Walls whole* to build); `LightMode::Indoors` (no sun, fill 0.16, window daylight as
  room fills, sky bands and sun patches shaped like the window that follow the hour, warm at dusk,
  none at night, rain dims; `PropDef.window`); shadows from the nearest one or two lamps or sunlit
  windows (halves of the sun's shadow map, bind group 2); the
  level change's fade 0.25 s out and 0.25 s in (`FADE_TIME`), levels stay maps of their own; the
  *Door* and *Front Door* as turnable 3D models with open / closed states and locks; houses left
  by a door in the wall (`Portal.by_door`), floors to the walls, the chapel one building with a
  door between its rooms; the example's fourteen interiors and the library's room structures
  closed, windowed, lit and *Indoors*. Remaining (part 2): rooms divided by use with inner doors (taproom,
  kitchen, store, bedrooms…), the variety of houses and floor plans as structures in the library,
  the tavern's and the smithy's new layouts, stairs to cellars, the wizard's tower (a picture room,
  left *Always bright*) and the ship's cabin, the Build tool making closed rooms with a door where
  the portal is, the check for a room without light or without a way in, the fill strip south of a
  room being walkable (the south wall's hitbox blocks its tile row).

  **Status (2026-12-10, `feature/interiors-2`).** Built: the Build tool's *Walls* with a door in the
  middle, *Room* with a door in its south wall and windows on its outer walls, the *Level* mode (a
  new map above or below joined by a stair and portals; `map.level`); the interiors check in
  Problems (`interiorcheck.rs`: no way out, a door to nowhere, no light, a window on an inner wall
  with *Take it away*, a stair with no way back with *Add the way back*). The example: eleven
  houses divided into rooms with doors (bedrooms, the bakery's kitchen and the baker's room, the
  apothecary's, the smithy's bedroom and store, the tavern's kitchen), floors after their owners,
  schedules walked through the doors; the tavern's and the farmhouse's cellars (lamp-lit, a store
  room locked with Greta's keys); the wizard's tower lit *Indoors* with a third floor; the *Grey
  Heron*'s cabin below deck. Remaining: floor plans as structures in the starter library (a few of
  each kind), a merchant's house or manor, curtains and doorways, the chapel's sacristy and the
  wayside not reworked, the tower's round rooms take no daylight through their windows (no
  rooms of wall pieces there), the fill strip south of a room.

  **Status (2026-12-10, `feature/interiors-leftovers`).** Built: the round rooms are rooms and their windows let
  in the day (the wizard's tower); a click's route goes through closed doors that aren't locked and ends on the
  target's side of a wall (the crier's cottage: a right-click on Oswin in bed stopped beyond the bedroom wall);
  props are found under the pointer by their upright shape over their footprint, not their picture's rectangle
  (the floor beside the cabin's stair); the chapel's sacristy with Ansel's room south of it; thirteen floor plans
  in the starter library (*Floor plans*, the warehouse and the manor new). For the maintainer to choose: back rooms
  with their inner walls whole while the hero is in another room, pictures beside today's (a study patch, not
  built in). Remaining: curtains and doorways, the wayside, the fill strip south of a room, more than one floor
  plan of most kinds, a cellar plan (the example's cellars are closed by the map's edge, not by a wall).

  **Status (2026-12-11, `feature/interiors-3`).** Built: doorways and curtains (a door prop whose first state is
  `open` is a doorway, E passes it by; a door prop not solid when shut with an `open` state is a curtain, pushed
  open by whoever walks into it and falling shut behind them: `runtime/doors.rs`; the starter library's *Doorway*
  and *Curtain*); the Drowned Anchor (the dock tavern) divided: a store room behind a curtain, Hask's room behind a
  door, his day walked through both (the *Wayside* is the road's battle map, no house: the dock tavern was the
  undivided interior left and was taken instead); a thin wall along the map's foot or solid ground leaves the
  floor before it walkable (the fill strip south of a room: `decor::on_closed_edge`); the example's cellars closed
  by a wall to the south; someone in bed or seated reached from any tile beside the furniture (Oswin's *Can't get
  there* from beside the bed's head, reproduced by a test, the cause was the route's goal: only tiles beside the
  sleeper's feet); a round room's far wall evenly lit by day (the tower in an empty project); a second floor plan
  of each kind and two cellar plans (fifteen new, 28 in all). Back rooms' inner walls whole while the hero is
  elsewhere were already built on `feature/walls-hud-trees` (`a7adb102`). Left: a thin inner wall still takes the
  whole tile row it stands in from route planning (planning goes by tiles).

  **Left (2026-12-12).** The design above is built but for one gap: a thin inner wall still takes the whole tile row it stands in
  from route planning (planning goes by tiles). The *Verify* lines below are not recorded
  as run line by line; the statuses name doors, curtains, locks, households' days and floor plans walked, but never these, which
  are to be run (or struck by the maintainer) before the item is ticked: the study's rooms again at four hours of the day and in
  rain, a lamp put out and lit again seen from inside and from outside, a windowless cellar, each floor plan stamped from the
  library into an empty project, the frame times of the tavern against today's on the card and on lavapipe.

  **Verified (2026-12-12, `feature/interiors-verify`; page `target/interiors-verify/page.html` of that session).** Run on scratch copies
  with the autoplay and the editor's script, pictures looked at: every kind of house of the example walked by rooms, doors and stairs
  (the tavern with its upper floor and cellar, the farmhouse and its cellar, the wizard's tower to its top and back, the cabin's ladder,
  the dock tavern) and seen at 8:00, 12:00 and 22:00 (windows' patches by day, none at night, the windowless cellars lit by lamps only);
  a locked inner door (the cellar's store room: refused without Greta's keys, opened with them; Greta passes her locked bedroom door
  in the inn with the key, the door staying closed and locked); the days of Hask, Bram, Oswin and Greta stop by stop (in bed at night,
  doors closed behind them); all 28 floor plans stamped from the library into an empty project, each with a portal by its door, none
  with a problem from the interiors check, each walked and pictured; frame times on the card (about 1 ms a frame in the dock tavern, the
  tavern, the chapel and the village, off screen, vsync off: no figure was recorded for before); the editor's map view of three
  interiors, the Build tool's *Room*, *Walls* and *Level* once each, the example's check clean. Mended as content: the cellar stairs of
  the tavern and the farmhouse, and the way back up, had no *Interact* trigger (clicking a stair did nothing: they have one now),
  Greta and the keg rack shut the tavern's kitchen off from the cellar stairs (the rack stands at the west wall), the mill's bedroom
  door opened onto its exit mat (the exit zone is two tiles now). **Left, for the maintainer (engine):** a click's route into a room
  behind a thin inner wall still fails (the known gap above: the shop's east nook, the mill's bedroom, the stamped plans' side rooms:
  *Can't get there*, while `walk_to` and the keys get there); a door's pick shape covers the floor behind it (the small bedrooms
  behind a door in a west wall: a click on their floor toggles the door instead of walking); a right click on a door two tiles or more
  away does nothing. Not run: rain and a lamp put out and lit again (the study's list), a companion behind a near wall, lavapipe.

  **Mended (2026-12-12, `feature/interiors-verify`; page `target/interiors-clicks/page.html` of that session).** A thin wall cuts the
  edge it stands on, not its tile, for the hero's clicks, characters' days, companions and routes (fights keep the tile closed); doors
  are picked on their model, props on their box's outline, a faded front door not at all; a right-click on open floor only walks (it
  sat the hero on a chapel pew and took them out of a house from the tile before its door); a walk that loses its way says so; feet
  keep off a tile's own thin walls only (the bakery plan's gap by the counter); the tavern's keg rack at the kitchen's east end. The
  right click on a far door and *Level* on a divided room did not fail when run again (the latter's refusal was a click off the room).
  The click walker again: the example's interiors 62 of 67 hops (5 left: targets drawn over by a whole inner wall or a door, the
  shop's back room behind Tilda, a guest room without Dagny's key), the 28 floor plans 87 of 99 (77 before; left: candle stands in
  the one-tile ways into side rooms of `plan_apothecary_b`, `plan_chapel_b`, `plan_manor_b` and `plan_shop`, the rest targets drawn
  over). Run and pictured: a lamp put out and lit again inside at night, rain set on an interior (no rain inside, the light about the
  same), the hero and a companion in the house's bedroom behind its low walls, Greta behind the kitchen's. **Left:** a lamp put out
  inside doesn't darken the house's windows outside (not built: they glow by the hour); the floor plans' blocked ways (content);
  lavapipe not run.

  **Finished (2026-12-12, `feature/interiors-finish`; page `target/interiors-finish/page.html` of that session).** A house's
  windows outside follow its lights inside: once the hero has been in the map its door leads to (`building::door_owner`), a
  house left with every lamp, candle and hearth out stays dark at night and glows again when one is lit (`WorldState::lit_inside`,
  kept in saves; `status` `lit_windows=`); a house never entered glows by the hour. Run and pictured on a copy of the example at
  22:00 outside Mira's house (lit by its fireplace and a candle stand only): lit, put out inside, outside dark, after a save and a
  fresh load still dark, lit again and glowing, the neighbours glowing throughout; the other example houses keep a wall torch as
  scenery, which can't be put out, so they keep glowing (content, not changed: *done afterwards* in `feature/lamps-to-put-out`, the
  candles, torches and fires got *out* states and an *Interact* event, the example's and the floor plans' torches became placed props,
  and `plan_apothecary_b`'s herb rack moved to the north wall so the strip is open). The three click cases of the last status were
  run again and are no faults: in `plan_apothecary_b` the pointer over the north-east room's floor from the east room is on that
  room's far wall standing whole, the click means the floor at its foot, a strip the herb rack and the alchemy table close off
  (the hero's box can't pass between them: the plan's furniture, content); in `plan_manor_b` the bedroom floor east of the bed is
  behind the hall's west wall standing whole (the click walks to the hall floor at its foot) and the floor by the bed's head behind
  the bedroom door's model (the door is used); the floor behind the manor's hearth is covered by the hearth's model on the screen.
  **Left:** lavapipe and the frame times on it not run; the editor's collision view, `get_map` and the schedule check still show a
  thin wall's whole tile blocked (architecture §8); the strip `plan_apothecary_b`'s furniture closes off (content).

  **Example.** All interiors, as above.

  **Verify.** The study's rooms again as built, at four hours of the day and in rain; the
  hero, a companion and a character behind each near wall, and a door and a window in one
  used; a lamp put out and lit again, inside and seen from outside; a windowless cellar;
  every kind of house walked through door by door and floor by floor, a locked inner door,
  a household's day (who is in which room at which hour), each floor plan stamped from the
  library into an empty project;
  frame times of the tavern against today's on the card and on lavapipe;
  the editor's map view; the manual's chapters on building and on light.

- [x] The forest's ways out: the wilds to the north-east, the mine in a mountain's foot — `feature/forest-ways`

  **Decided (the user, 2026-12-08).** "The entrance to the mine and the wilds in the forest
  map need a rework too. I would like to move the wilds zoning spot to the north-east of the
  forest map, the hero then travels to the wilds map and appears on the western edge of the
  wilds map. some stuff must be moved on the wilds map then. The entrance to the old mine
  should be moved to the northern edge of the forest map too, it should look like a small
  mountain with a mine entrance in it (like the foot of a mountain, just a few tiles wide and
  more natural)".

  **Goal.** The forest's two ways on read as places: a track that leaves the forest to the
  north-east and comes out on the wilds' western edge, and on the forest's northern edge the
  foot of a mountain with the old mine's mouth in it.

  **Design.** The user's words fix the places; the rest are the session's defaults. A small
  plan (the two maps from above with the old and the new spots marked) is shown first.
  - **The way to the wilds:** the forest's exit zone moves to its north-east corner, with a
    track leading to it from the forest path (a signpost where it forks, the trees thinning
    toward the edge). On the wilds map the arrival is on the western edge, facing east; the
    way back is there too. What stands in the way or belonged to the old arrival is moved:
    the spawn and the return zone, the camp or whatever marked the old entry, monsters and
    encounter zones so that nobody is attacked on arriving (the breathing room the forest's
    path got in 0.40.0's fixes), paths and scatter so that the west edge reads as where one
    comes from. Entities keep their uids; nothing a save names is deleted.
  - **The mine's mouth:** on the forest's northern edge a few tiles of mountain foot: rock
    rising out of the forest floor with scree, boulders and roots at its base, darker and
    steeper toward the map's edge so it reads as the start of something bigger, the mine's
    mouth set into it with timber props, a rail stub and a cart, a lantern, old tailings. It
    looks grown, not built: irregular in outline, a few tiles wide. Made from what the
    library has (rock materials, cliff and boulder props, the round ground of 0.38); a new
    piece or two (a mine mouth set in rock, a cliff foot kit) if the look needs them, and
    those go into the starter library as a structure *Mine entrance in a mountain's foot*.
  - **The old spots** are cleared and grown over (trees, undergrowth), the path that led to
    them rerouted; the village's and the world map's ways that name the forest's exits still
    arrive where they should; quests, the crier's hints and dialogs that say where the mine
    or the wilds lie ("east of the bridge") are read through and corrected, in German too.
  - **Old saves:** a save made on the old spots still loads with the party somewhere
    walkable (compatibility is not kept before 1.0.0, but a save standing in a tree is
    avoided where it costs nothing).

  **Engine.** None (content: maps, zones, props, a structure).

  **Touch points.** `forest.map`, `wilds.map`, `mine.map` (its exit's target), the example's
  scripts, quests and dialogs naming the places, `world_maps.ron` if a route names a spot,
  `lang/de.ron`, the starter library (new pieces, the structure), the smoke and performance
  scripts' forest positions (`scripts/ci/smoke.sh`, `scripts/perf/measure.sh`,
  `scripts/studio/shots.sh`), the manual's pictures of the forest.

  **Example.** This item is the example.

  **Verify.** By autoplay: from the village through the forest to the wilds and back, and
  into the mine and out, each arrival pictured; the mountain's foot by day, at dusk and at
  night, close and at game size; no fight within the first seconds of arriving in the wilds;
  the quests that send the hero to the mine or the wilds played through; the smoke run.

  **Done (2026-12-09).** The user's decision: "Forest: I meant the maps own corner": the wilds exit
  is in the forest map's own north-east corner (x62-63, y2-4), reached by a track that leaves the
  forest path east of the bridge, north to a fork with a sign (34,13), east along y 10-11; the
  mountain's foot stands on the north edge (x31-41, y0-6) with the mine portal at (36,5); the old
  rock slab is grown over; on the wilds map the arrival is on the western edge (3,508) with the
  arrival camp, the way back a gap in the border wall; a fast-travel signpost stays at the old camp
  (*The Wilds, the old camp*, spawn `camp` for `scripts/perf/measure.sh`); the *practice* fight moved
  away; the world map is left alone. New voxel pieces by `scripts/art/props/mountain_foot.py`
  (mine mouth, three foot pieces, rail stub, ore cart, the scatter set and the structure *Mine
  entrance in a mountain's foot*) are in the starter library; the forest brook's water is lighter
  and bluer. Known: the pieces are voxel rock (blocky close up); the goblin archers attack anyone on
  the forest path at the bridge's east end (also before this item), where the track starts.

- [x] The web game leaves — `feature/no-web-game`

  **Decided (the user, 2026-12-10).** R(ust)PG is for the desktop only: Linux, Windows and macOS. The
  web game goes completely; every Rust change it needs was approved.

  **Goal.** No web game left: no code split by target, no web dependencies, no web export, no web
  checks in CI, no documents that promise one; the desktop exactly as before.

  **Why.** The browser held the desktop back: the 3D scene kept to WebGL2's limits (the downlevel
  limits, bones in a texture, no texture arrays for the ground, a small water field), threads and
  sounds were split in two everywhere (a loading screen, sounds decoded one by one before the title,
  `localStorage` beside files), and its software path was the slowest place the game ran (112 to
  227 ms a frame on SwiftShader, 2026-12-09). Its own roadmap item (*The web game's download size*,
  in *Shipping*) is dropped with it.

  **Design.** Remove, never redesign: the `wasm32` branches, gfx's browser backend, the engine's web
  storage and loading screen, the export (`publish web`, `release::export_web`, the web runner and its
  page, `cargo xtask-web`, `wasm-bindgen-cli-support`), CI's web jobs and checks, the texts only the
  web game drew, and the documents. What the browser held back on the desktop stays as it is and is
  listed in `Documentation/architecture.md` §8 *Known gaps* (*Held back by the web game*).

  **Done (2026-12-10).** All of the above; `Cargo.lock` has 20 crates fewer. **Breaking:** games can
  no longer be exported for the browser; the desktop downloads go to itch.io instead.

- [x] Graphics without the browser's limits — `feature/graphics-limits`

  **Decided (the user, 2026-12-10).** Lift what the web game held back on the desktop ("do them all"),
  each where it is a clear win and safe on Vulkan, Metal and DirectX 12; Rust changes approved.

  **Done (2026-12-10).** The device asks for `Limits::downlevel_defaults` (the game, the headless path
  and the editor's eframe device alike; an adapter that lacks it is refused with what it lacks), and
  the figures' bones are a storage buffer instead of a float texture (simpler; pictures and frame times
  the same). Kept, with the reasons in `Documentation/architecture.md` §8 *Known gaps*: the water's
  field at 1,024 texels a side (lifted since by *The water's field on large maps*, below), the
  eight extras (all used, no map needs more), the ground without texture arrays (no seam to mend).
  **Breaking:** a driver without storage buffers in the vertex stage is refused.

- [x] The water's field on large maps — `feature/water-field`

  **Decided (the user, 2026-12-10).** The water field job: detail where there is water on any map size,
  made off the main thread and ready with the map, mended locally when decorations change, smaller maps
  unchanged; no format change, no new dependency; Rust approved.

  **Done (2026-12-10).** The field is kept by blocks of 16 x 16 texels (only those with water and a ring
  round them, each on a page with a texel of its neighbours; a table says where each page lies), a texel
  a cell on every map (the Wilds 34 MB, at most 48, else coarser), made on a thread (a coarse field first
  on maps over 512 cells a side), started by the arrival and waited for with the rest; a decoration's
  change mends the blocks within reach of it. Measured: entering the Wilds had a 225 to 285 ms frame and
  has none over 20 ms from the water; the arrival there is about half a second longer (the field takes
  0.8 to 1.2 s). Tests: the field by blocks equals the whole map's texel by texel, mending equals making
  anew, the play test `water_field`. Left: painting the ground still makes the whole field again (on the
  thread).

## 0.42.0 — Engine optimization

The engine made faster and tidier, now that it is a desktop engine only (the user's request of
2026-12-10: "as we now removed the web version we should plan refactorings and performance
improvements through threading … introduce a new Roadmap item before that: Engine optimization.
There we'll consolidate ideas for improvements to the game engine"; *Learning* and *Shipping*
moved back by one for it). Until 0.41.0 every graphics and threading idea needed a second,
reduced path for the browser; that reason is gone (0.41.0's *The web game leaves* and *The
graphics limits after the web game*).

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
  - *Lighter meshes for heads and hair* (the proposal of 0.40.0's *Speed where there is no
    graphics card*, not decided): on a software renderer the figures' triangles are most of a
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
    thread now competes with the first frame (0.41.0's *The water's field on large maps*).
  - *Tests and tools:* the play test `bad_data::spoiled_projects_start_and_play_without_panicking` is timing-dependent under a full
    parallel test run; the game's `status` field `held=` lists nothing for the hero with a weapon equipped;
    `scripts/art/kit/apply.py --mesh` fails when the editor was started with a relative project path unless it is run from the
    repository's root; the `model_sheet` tool draws no colour features or sway on pieces (the `figure_sheet` tool does).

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
  - *Most play tests leave CI* (the user, 2026-12-14: "I guess we could remove the most play tests from the CI and run only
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

  - *The kit rebuilds every stored file again:* with the scripts of 2026-12-13 some of the base dwarf woman's pieces (`hair_long`,
    `hair_short`, `beard_long`, the helmet) come out 0.02 to 4.9 cm off the library's on a few vertices (probably a hair work cache
    copied from an earlier job); the library's files were kept. Find the cause, so a full `build.py --mesh` gives the stored bytes;
    `lowpoly.py` and `creatures.py` checked for reading the compacted files (16-bit normalized accessors) as `meshbody.Glb.acc` now does.

  **Water: a set direction, still water, the sea** (the user, 2026-12-13: "Water flow direction. I want to be able to set the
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

  **Content and rules that wait for this release** (not engine speed; noted here so they are not lost).
  - *The ship's deck* (`ship_deck`, the example's map of the sea crossing) is too simple (the user, 2026-12-13: "The ship deck
    map is a bit too simple I think, we should enhance it in the next version"): a look study first (masts and rigging, rail,
    hatches, cargo, a cabin door, the sea round it), then built as content.
  - *A room for Tilda to sleep in* (the user, 2026-12-13: "Tilda's shop doesn't have a room for tilda to sleep in. We should
    change that in 0.42.0"): the example's `shop` gets a bedroom (its back room divided, or a floor above), her bed there and
    her schedule's night spent in it; the starter library's shop floor plan the same where it lacks one.
  - *A class suggests a build* (moved here from 0.40.0's *Body types* by the user, 2026-12-13): a fighter or a paladin starts the
    creator on *Strong*; it needs a field on the class definition (a small engine addition, to be confirmed in a short plan).

  **The rules move to the SRD 5.2** (the user, 2026-12-14: "another roadmap item for 0.42.0 migration to the SRD 5.2"). Not
  engine speed; the rules follow the SRD 5.1 since 0.28 (classes, spells, monsters, equipment, combat: the library's
  definitions and the engine's rules code). A study first, then a plan weighed with the user, because it changes what
  players build and what saves hold.
  - *First a comparison, from the document itself* (the SRD 5.2 as Wizards of the Coast publishes it under CC BY 4.0; read
    it, do not write from memory): chapter by chapter what differs from what the engine and the starter library do today, as
    a table of *same*, *changed* (how) and *new*. The areas to expect: the kinds of people (there called species) and what a
    background gives, each class's features by level and its subclass, weapons and their mastery properties, feats, the
    spells' texts and lists, conditions and exhaustion, resting, monsters' stat blocks, magic items, the wording of actions.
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

  **How ideas arrive.** From *Known gaps* in `Documentation/architecture.md`, from what a job
  finds outside its task, from the user's play tests, and from measurements. A line an idea: what,
  where, the number or the picture, who found it and when.

## 0.43.0 — More depth to the world

Ground that rises and falls (the user's request of 2026-12-14: "move 0.43.0 back and add another intermediate step:
More depth to the world. Today maps are flat, in the future I'd like to have 3D maps (like mountains, desert dunes and
so on.) Waterfalls, glaciers, climbable rocks and hills. Ridges and ravines and geological features like that";
*Learning* and *Shipping* moved back by one for it).

**This section is the request and what it touches, not yet a plan.** A study comes first (pictures of the proposals on a
copy of the example, as 0.39.0's and 0.41.0's studies were), the user chooses, and what is chosen becomes items in the
roadmap's usual shape (*Goal, Design, Engine, Touch points, Verify*). It is engine work throughout: each part confirmed
with the user in a short plan (CLAUDE.md, *Content first*).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] A study: what height means in this engine — `feature/depth-study`

  **Where it stands.** The world is drawn in three dimensions since 0.39.0 (a camera, a depth buffer, the ground as a
  mesh, the sun's shadows), but every map's ground lies in one plane: a tile is 32 world pixels on a flat grid, and the
  grid is what walking, path finding, the occupancy of tiles, lines of sight, fights' distances, zones, the light map,
  the water's field, the minimap and the editor's tools all read. Height exists only as storeys of a building (a
  floor above another, reached by stairs) and as what stands on the ground.

  **What the user named, as the study's list.**
  - *Shapes of the land:* mountains, hills, desert dunes, ridges, ravines, cliffs, terraces, valleys; the coast and a
    river's banks cut into it.
  - *Water on it:* waterfalls, rapids, a lake in a hollow, a river that runs downhill (0.42.0's *Water: a set direction,
    still water, the sea* decides how a flow's direction is set: the two are planned together, and a slope may give the
    direction by itself).
  - *Ice and rock:* glaciers, snowfields, scree, rock faces.
  - *Moving on it:* hills walked up and down, rocks and faces climbed (a check, a skill or a tool, as the rules say),
    ledges dropped from, falls and their damage, what blocks and what only slows.

  **Questions the study answers with pictures and numbers.**
  - *The land is a 3D shape, not a height on the flat map* (the user's direction, 2026-12-14: "imagine a bridge over a small
    ravine and a way beneath it... or a ravine thats hundreds of meters deep. I guess it would be best to not store the
    height itself, instead we have a 3D landscape that's walkable. Higher ground is reched by climbing or walking there.
    The mesh body and the terrain interact by collision detection. Falling would be physics and the SRD rules"). So a
    height at each ground cell is out (no way under a bridge, no overhang); the study starts from a landscape mesh.
  - *What "walkable" reads* (proposed in answer, not decided): the mesh is the truth for shape, drawing and for a body
    that falls or slides; the walkable places are derived from it as cells on its surfaces with their height, more than
    one above another where there is a bridge or a ledge. Walking, path finding, zones, events and the SRD's squares
    (movement in a fight, ranges, areas, cover, who is adjacent) read the cells; a slope is cells that step, a climb a
    link between cells that costs a check, a fall starts where a cell ends. The other way, free movement by collision
    alone with the rules measuring distances on the mesh, is shown beside it with what it does to fights and events.
  - *Falling:* the body drops along the mesh until it lands and the SRD decides the damage from the distance: gravity and
    a landing test of the engine's own; a physics library only if the study shows what needs one (sliding scree, rolling
    rocks, pushed things).
  - *Under and over:* the way beneath a bridge and the bottom of a deep ravine are hidden in the fixed view: what is cut
    away or faded (as roofs are), or a view that follows the hero's level; the pointer finding a place where another lies
    above or below.
  - *Where it lives and how it is made:* a map's landscape as a mesh of its own beside the map (a new part of the format,
    old maps flat), sculpted in the editor, imported, or a sculpted base with rock, cliff and bridge pieces placed on it;
    which of these the editor gets first.
  - *What the isometric view does with it:* a hill hides what is behind it, and a click must find the tile under the
    pointer on a slope; what is cut away or faded so the hero is seen (as walls and roofs are today), and whether the view
    may still not turn (0.39.0's decision).
  - *Rules on a slope:* movement cost, high ground in a fight, lines of sight and cover over a ridge, ranges measured
    along the ground or through the air, falling.
  - *What follows the ground:* props, buildings (a foundation or a levelled plot), fences and walls stepping down a
    slope, roads, scatter sets, shadows, the light map, weather (snow above a height), sounds.
  - *The editor:* raise, lower, smooth and level tools, a cliff tool, a height shown on the canvas, the Outliner's and
    the agents' `map.*` words, old maps opening flat.
  - *What it costs:* the ground's mesh and the water's field on large maps (the Wilds: 1,024 tiles a side), path finding
    with height, memory (0.42.0's measurements are the baseline).

  **Content when the engine has it.** The example gets land to show it: the mine's mountain as a mountain, the forest's
  ways rising to the wilds, a waterfall, a ridge with a view, a rock to climb; the starter library the materials, cliff
  and rock pieces and scatter sets for mountains, dunes and ice.

  **A guide for creators: level design on land with height** (the user, 2026-12-14: "as a general rule for the content side
  of the 3D terrain we could write a guide for game creators on how to avoid pifalls with isometric maps and 3D terrain
  (for example by good level design) raied terrain away from the camera and stuff like that"). A chapter of the manual,
  written with the study's pictures and kept as the rule the example's own maps follow. What the engine can't solve, a
  map's layout avoids:
  - *High ground away from the camera:* land rises toward the back of the view (north and west of where the hero
    walks), so a mountain is a backdrop and not a wall in front of the hero; what stands toward the camera stays low
    or is cut away.
  - *Ways that stay seen:* a path below a cliff runs on the cliff's far side from the camera or far enough from its
    foot; a ravine is entered along its length where the view looks into it, not across it; the way under a bridge is
    short and straight.
  - *Height that reads:* steps and slopes with a clear edge, lighter ground on top and darker faces, shadows that fall
    toward the camera; where a climb is possible it looks like one (a rope, handholds, a broken face).
  - *Fights and falls:* room on a ledge for the squares a fight needs, edges a player sees before they are fallen from,
    no place where a click lands on the wrong level.
  - *To be gathered in the study:* each pitfall with a picture of it going wrong and of the layout that avoids it; the
    editor's *Problems* naming the ones it can find (a walkable place hidden from the view, a ledge too narrow to fight
    on) is an idea to weigh there.

  **Or a view that turns** (the user, 2026-12-14: "an alternative could be a rotatable camera view"). Shown in the study
  beside the guide: with a turning view a way hidden behind a hill is a key press away, and the guide has less to carry.
  It would reverse 0.39.0's decision (no turning view), made before height. Since 0.39.0 the world is a 3D scene with live
  figures and models, so most of it draws from any side; to be found in the study is what still assumes one direction
  (expected, not checked: what is drawn as a picture or card facing the camera, the cut-away of walls and roofs and the
  interiors' low walls, the light map, the water's look, the minimap and the movement keys that would turn with the view,
  the kept pictures). Two sizes to compare: four steps of 90 degrees (the isometric look kept exactly, everything seen
  from four known sides) and a free turn (every side of every model seen). What a turn does not solve stays the guide's:
  the way under a bridge, a fight that reads without turning the view each round.

  **Not decided:** everything above; the size of the release (it may be more than one, as 0.39.0 to 0.41.0 were).

## 0.44.0 — Learning

A way in for new creators: tutorials and small games to learn from (moved from 0.35.0 on
2026-11-23, behind *The Studio* on 2026-11-26, so that they teach the new editor, behind
*A world to explore* (0.38.0) on 2026-12-01, behind *Finer shapes* the same day and behind
*A world more beautiful* on 2026-12-08: it was 0.41.0 until then; behind *Engine optimization* on
2026-12-10: it was 0.42.0 until then; behind *More depth to the world* on 2026-12-14: it was 0.43.0
until then).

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

## 0.45.0 — Shipping

Steam and signed downloads (called *Everywhere* until 2026-12-01: touch controls, phones in the
browser and Android were dropped then, the user's decision: the engine is mouse and keyboard only;
the web game left on 2026-12-10, 0.41.0's *The web game leaves*).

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
- **The example's tavern** (content, found while 0.36.1 was finished): its two floors don't line
  up (the stairs up stand at the ground floor's north wall, 14,2-14,3, the stairwell down on
  `tavern_upper` at 14,11 near its south side): moving the stairwell means moving its portal and
  spawn.
