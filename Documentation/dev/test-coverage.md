# The coverage map of the tests

Which parts of the code the tests plausibly reach, and what nothing names: part of the roadmap
item *The complete test* (0.45.0). Made on 2026-12-24 by `scripts/coverage/map.py`
(Python 3, standard library, about 20 seconds):

```sh
python3 scripts/coverage/map.py                  # the tables below, on stdout
python3 scripts/coverage/map.py --write Documentation/dev/test-coverage.md   # them, into this file
python3 scripts/coverage/map.py --full           # every test by name, no "+N"
python3 scripts/coverage/map.py --why FILE       # for one source file: which test names what
python3 scripts/coverage/map.py --name NAME      # which test files hold a word
```

`--write` replaces only the part between the two `map:` comments; the text above and the reading
below are written by hand and describe the run of that date.

## Read this first: what the map is

**It is a map by names. No coverage tool ran, no line was executed or counted.** A test
*reaches* a file when something it says leads to a name of that file. So:

- A name match is not an executed line. A reached file may have most of its functions never run.
- An unnamed file may run all the time. Drawing, input handling, the fights' inner parts and
  everything a frame does by itself are run by every play test and playthrough stage without any
  test naming them (the list of unreached files says who calls each).
- Nothing says whether a test **checks** what it reaches.

What a test can name:

- **Rust test code** (unit tests, `crates/*/tests/`, the play tests): public functions called
  (`name(`, `.name(`, `::name`), public types, module paths (`building::`), `Action::X`, script
  functions written in its strings, `status` fields (`x=` in a string, or a helper such as
  `field(&game, "x")`), editor commands in its strings.
- **Playthrough stages**: autoplay words (followed to the handler in `crates/game/src/words.rs`,
  through the queues of its `main.rs`), script functions in `console` lines, `status` fields of
  `@expect` lines.
- **Editor-walk stages**: the editor's script words (followed to their handler and page), `tab`
  names (to what draws that tab), commands, agent tools.
- **`mcp_smoke` / `mcp_build`** (the *agent* column): the tools they name.

A script function is followed one step, to the file that registers it, what that calls, and the
`runtime/execute.rs` arm of each action it queues. Nothing is followed further. A test only
reaches its own crate and the crates it depends on.

**Names that are not used** (the rule for common names): a public function name counts only when
it is at least four letters long, is public in exactly one source file of the workspace, and is
not in the script's `STOP` list (names the standard library, glam or egui use too: `new`, `load`,
`insert`, `lerp`, `status`, `word` and so on). A public type name counts when it is defined once
and has four letters. A call does not count in a test file that defines a function of that name.
A module path counts when the file's stem is unique, else only with its parent (`runtime::classes`).
A false "reached" is still possible (a method of another type with the same name); a false
"not named" is likely for code used only through a short or common name.

**Searched for data** (variants): every `.ron` and every map of `example_project/`, its `.rhai`
files, the manual's Rhai examples, the tests. Maps are binary (an LZ4 block over a postcard
record); the script unpacks them, and their objects and triggers are RON text inside, so they are
searched whole. Not read: save games, `.glb` models, pictures, `saves/` anywhere.

**Columns.** *lines* = lines of the file without its `#[cfg(test)]` items (comments and blank
lines included). *unit* = `#[test]` functions of the file and of its own test modules. Test-only
files have no row.

## A short reading

As run on 2026-12-24.

**Without any `cargo test`.** 39 files with 7,933 of 220,992 lines have no unit test and are
named by no unit, integration or play test. Most are the game's runtime: what only the scripted
runs see, or nothing names.

**The ten largest untested areas** (lines of files that no `cargo test` names):

| Area | lines | files | otherwise seen by |
|---|---:|---|---|
| The fight by turns: its menu and HUD, the AI's turns, monsters' actions, questions, the end | 2,223 | `runtime/turns/{ui,menu,ai,monster_actions,asked,ending}.rs` | run by fights of play tests and stages, never named |
| The character creator's pages and rules | 827 | `runtime/creator/{pages,rules}.rs` | stage 01 (one human fighter); since 2026-12-24 the rules' unit tests (`runtime/creator/tests.rs`) |
| The editor's script words of the window | 804 | `studio/src/windowwords.rs` | the walk (it is the walk's own hook) |
| The AI outside turns: notice, chase, rush | 603 | `runtime/ai.rs` | nothing |
| A kind's cards and table in the editor | 463 | `studio/src/kindpage.rs` | walk 02, 11, 12; the screen snapshot |
| Quests in the game: talk, reach, steps, offers | 361 | `runtime/quests.rs` | the stages' quests, unnamed |
| The map view's button presses | 247 | `studio/src/mapview/press.rs` | run by the map view's UI tests and the walk, unnamed |
| The frame's times (`RUSTPG_PERF`) | 239 | `runtime/timing.rs` | nothing |
| The agent server's pack tools | 220 | `editor-core/src/mcp/exec_packs.rs` | `mcp_build` |
| A home and its furniture | 209 | `runtime/housing.rs` | stage 28 |

**What each crate leans on.**

| Crate | leans on |
|---|---|
| `engine` | unit tests of the rules and formats (769), 233 play tests, the playthrough. CI runs only the play tests of `scripts/ci/play-tests.txt`; all run in the checks before merging |
| `content` | its unit tests (38) and editor-core's `content.rs` |
| `editor-core` | unit tests (274), `every_command.rs` and `content.rs`, the walk and the agent clients for the tools |
| `studio` | `egui_kittest` UI tests and screen snapshots (241), the walk for everything that needs the window; no play or integration test names it |
| `game` | 3 unit tests; the playthrough and the smoke run (the autoplay is itself the test hook) |
| `gfx` | unit tests (17) and what the play tests and snapshots draw through it |
| `checkout`, `packaging`, `xtask` | unit tests only (and CI's package jobs, which this map does not read) |

Three more things the lists say: a third of the script API (120 of 312 functions) is called by no
script, play test, stage or manual example; 37 of 120 actions, 13 of 30 conditions and 4 of 21
triggers are used by neither the example, a play test nor a stage; 35 editor commands are run by
the sweep `every_command.rs` alone (it checks that they run and undo, not what they make).

**Twenty tests worth writing first**, the most untested code first:

1. A play test that plays one fight by the pointer and keys: opens Magic, Item, Class and Ready in the fight menu, picks a row of each and reads `combat=` (`turns/menu.rs`, `turns/ui.rs`).
2. A play test that runs every action no test, example or stage uses (37) from one test map's triggers and reads the `status` field or state each changes (`runtime/execute.rs` and what it calls).
3. A play test that calls every script function nothing calls (92, then the 28 only unit tests call) on a test map and fails on any script error line (`script/`).
4. A play test that walks the creator to a wizard and a cleric with each ability method and each choice list, and reads the made hero's abilities and spells (`creator/pages.rs`, `creator/rules.rs`).
5. A play test that leaves a fight wholly to the AI against monsters with a breath weapon, a spell list and an on-hit effect, and reads `monster_fx=` and `areas=` (`turns/ai.rs`, `turns/monster_actions.rs`).
6. A play test in which an enemy notices the hero, chases round a wall, loses sight and goes home, and a schedule's `rush_to` (`runtime/ai.rs`).
7. A play test that reads every `status` field no test or stage reads (68) after setting up what it reports (weapon, armour, music, wind, bestiary, offers and the rest).
8. A UI test of a kind's tab: the cards and the table, the filter, a sort, choosing several and the bulk bar (`studio/src/kindpage.rs`).
9. A play test of one quest from its offer mark to its reward: talk step, reach step, gather step, a follow-up offered (`runtime/quests.rs`, `markers.rs`).
10. A play test in which the questions of a fight are answered by hand (a reaction, a save's reroll, knock out) and the fight ends each way (`turns/asked.rs`, `turns/ending.rs`).
11. A play test with a trap that springs and one that is disarmed, and a fall into a chasm, each with its trigger setting a flag (`TrapSprung`, `TrapDisarmed`, `Fell`, `runtime/traps.rs`).
12. A play test of the 13 conditions no data uses, each true and false on one test map (`Condition::eval`).
13. A UI test of the map view's presses: each tool clicked and dragged, one step of the history each (`studio/src/mapview/press.rs`).
14. A unit test of each pack tool of the agent server on a scratch library: list, look, install, share, add and remove a source (`mcp/exec_packs.rs`).
15. A play test that buys a home, names and unlocks it and places furniture, then loads the save (`runtime/housing.rs`).
16. An integration test that reads back what each of the 35 sweep-only editor commands made (the walls, the opening, the pasted region), beyond their undo.
17. A play test with `RUSTPG_PERF=1` that checks the `[perf]` report of a few frames in and out of a fight (`runtime/timing.rs`).
18. A play test that uses the objects in the world and an animated prop: lever, sign, a played animation (`runtime/objects.rs`, `animations.rs`).
19. A play test that searches and detects (a secret found, Detect Magic's marks) and reads `detect=` (`runtime/detect.rs`).
20. A walk line (or UI test) for the script word `playmessages`, the one word nothing uses, and an autoplay run of the ten words only documents name (`bagtab`, `clickenemy`, `crit`, `desc`, `hoverpx`, `learn`, `mapbtn`, `reflections`, `rhold`, `slotdrag`).

## The tables

<!-- map:begin -->
### Totals by crate

| Crate | files | lines without tests | unit tests | files with unit tests | reached by play / integration / stage / walk / agent | 200+ lines nothing reaches |
|---|---:|---:|---:|---:|---|---:|
| `engine` | 319 | 130067 | 769 | 180 | 201 / 52 / 59 / 2 / 22 | 9 |
| `content` | 9 | 3653 | 38 | 8 | 0 / 4 / 0 / 1 / 0 | 0 |
| `editor-core` | 83 | 38976 | 274 | 71 | 0 / 38 / 0 / 19 / 8 | 0 |
| `studio` | 85 | 38719 | 241 | 73 | 0 / 0 / 0 / 37 / 0 | 1 |
| `game` | 2 | 1346 | 3 | 2 | 0 / 0 / 2 / 0 / 0 | 0 |
| `gfx` | 22 | 6835 | 17 | 10 | 12 / 6 / 2 / 0 / 2 | 0 |
| `checkout` | 1 | 252 | 4 | 1 | 0 / 1 / 0 / 0 / 0 | 0 |
| `checkout-filled` | 2 | 28 | 0 | 0 | 0 / 0 / 0 / 0 / 0 | 0 |
| `packaging` | 1 | 437 | 5 | 1 | 0 / 0 / 0 / 0 / 0 | 0 |
| `xtask` | 2 | 679 | 8 | 2 | 0 / 0 / 0 / 0 / 0 | 0 |

Read: 100 files of play tests (233 tests), 6 other integration test files, 65 playthrough stages, 12 editor-walk stages, 3 agent clients.

## 1. Modules against tests

*unit*: tests in the file or in its own test modules. *others*: how many other files' unit tests name it. *play*, *integration*: test files. *stages*, *walk*: the stage numbers. *agent*: `mcp_smoke` / `mcp_build`. `+N`: N more (`--why FILE` lists them with the names).

### `crates/engine`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `build.rs` | 56 |  |  |  |  |  |  |  |
| `src/achievements.rs` | 94 | 1 |  |  |  |  |  |  |
| `src/alignment.rs` | 255 | 4 | 3 | party_speaker |  |  |  |  |
| `src/animations.rs` | 298 | 3 | 1 | bad_data |  |  |  |  |
| `src/audio.rs` | 1082 | 11 | 4 | said |  |  |  |  |
| `src/backgrounds.rs` | 121 | 2 | 2 |  |  |  |  |  |
| `src/building.rs` | 1747 | 20 | 6 | doors mirrored_door |  |  |  |  |
| `src/camera.rs` | 29 | 1 | 2 |  |  |  |  |  |
| `src/character.rs` | 168 | 1 | 5 |  |  |  |  |  |
| `src/classes.rs` | 1235 | 9 | 11 | classes damage desc_scroll +23 | editor-core/content |  |  |  |
| `src/common_events.rs` | 62 | 1 |  | world_paths |  |  |  |  |
| `src/crafting.rs` | 169 | 5 | 3 |  |  |  |  |  |
| `src/cutscenes.rs` | 190 | 3 | 5 | barks |  |  |  |  |
| `src/decks.rs` | 235 | 6 |  |  |  |  |  |  |
| `src/decor.rs` | 606 | 7 | 18 | inner_walls on_top party_world +2 | editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/defs/buildings.rs` | 227 |  | 11 | round_buildings | editor-core/workspace |  |  |  |
| `src/defs/characters.rs` | 202 | 2 | 15 | bestiary carried chasms +5 | editor-core/content |  |  |  |
| `src/defs/database.rs` | 673 | 2 | 79 | aim_escape attack_clips bad_data +27 | editor-core/content editor-core/walkable_interiors editor-core/workspace +1 |  |  |  |
| `src/defs/items.rs` | 777 | 8 | 42 | attack_clips equip_slot hazards +7 | editor-core/content |  |  |  |
| `src/defs/mod.rs` | 116 | 1 | 41 | attack_clips bestiary carried +13 | editor-core/content editor-core/every_command editor-core/walkable_interiors +2 |  |  |  |
| `src/defs/models.rs` | 471 | 2 | 18 | bestiary corpses death | editor-core/content engine/editor_play |  |  |  |
| `src/defs/props.rs` | 853 | 7 | 46 | furniture lit_windows party +4 | editor-core/every_command editor-core/walkable_interiors editor-core/workspace +1 |  |  |  |
| `src/defs/shops.rs` | 147 | 3 | 3 | corpses |  |  |  |  |
| `src/defs/textures.rs` | 137 | 2 | 27 | round_buildings | engine/editor_play |  |  |  |
| `src/desktop.rs` | 110 | 1 |  |  |  |  |  |  |
| `src/dialog_codes.rs` | 229 | 4 | 19 | party_speaker party_walk round_buildings +1 |  |  |  | mcp_build |
| `src/diseases.rs` | 234 | 1 | 1 | party_ends twins | editor-core/content |  |  |  |
| `src/entity.rs` | 413 | 3 | 44 | aim_escape attack_clips carried +50 | editor-core/every_command editor-core/walkable_interiors editor-core/workspace +1 |  |  |  |
| `src/events/mod.rs` | 1744 | 11 | 44 | aim_escape attack_clips barks +60 | editor-core/workspace engine/editor_play | 03 04 05 06 07 08 +33 |  | mcp_build |
| `src/events/runner.rs` | 245 | 7 | 16 | barks damage outside_fights +7 |  | 15 46 47 50 |  |  |
| `src/events/speaker.rs` | 126 | 1 | 9 | interior_clicks party_carry party_death +11 |  | 06 45 46 48 50 51 |  |  |
| `src/factions.rs` | 175 | 3 | 4 |  |  |  |  |  |
| `src/feats.rs` | 433 | 5 | 2 |  |  |  |  |  |
| `src/fog.rs` | 107 | 1 | 1 |  |  |  |  |  |
| `src/fonts.rs` | 325 | 6 | 36 |  |  |  |  |  |
| `src/formation.rs` | 245 | 4 |  | formation_window |  |  |  |  |
| `src/glibc_compat.rs` | 68 |  |  |  |  |  |  |  |
| `src/gods.rs` | 69 | 2 |  |  |  |  |  |  |
| `src/grid.rs` | 360 | 8 | 10 |  | editor-core/every_command editor-core/walkable_interiors |  |  |  |
| `src/ground.rs` | 1398 | 14 | 12 | chasms loose_ends water_field | editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/hands.rs` | 146 | 6 | 2 | equip_slot party_members party_world +1 |  |  |  |  |
| `src/hash.rs` | 130 | 1 | 2 |  | editor-core/content |  |  | mod |
| `src/hooks.rs` | 114 | 2 | 2 | party_builder |  |  |  |  |
| `src/icon.rs` | 139 | 1 | 3 |  |  |  |  |  |
| `src/icons.rs` | 194 | 2 |  | party_death |  |  |  |  |
| `src/imageio.rs` | 96 | 3 | 30 | bestiary headless two_games | editor-core/content engine/editor_play |  |  | mod |
| `src/inventory.rs` | 298 | 7 | 14 | corpses mastery outside_fights +14 |  | 52 56 |  |  |
| `src/item_category.rs` | 399 | 3 | 1 |  |  |  |  |  |
| `src/keys.rs` | 929 | 5 | 2 | aim_escape bad_data barks +41 |  | 01 02 03 04 05 06 +47 |  |  |
| `src/lang.rs` | 927 | 11 | 8 | own_language party_carry twins +2 |  |  |  |  |
| `src/lib.rs` | 101 |  |  |  |  |  |  |  |
| `src/light.rs` | 71 |  | 8 |  |  |  |  |  |
| `src/map/io.rs` | 353 | 15 | 8 | aim_escape attack_clips carried +49 | editor-core/content editor-core/every_command editor-core/workspace |  |  |  |
| `src/map/mod.rs` | 611 | 4 | 44 | aim_escape attack_clips carried +50 | editor-core/content editor-core/every_command editor-core/walkable_interiors +2 |  |  |  |
| `src/map/transition.rs` | 404 | 5 | 18 | chasms damage hazards +10 | editor-core/every_command editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/mapdraw.rs` | 515 | 11 | 4 |  |  |  |  |  |
| `src/menus.rs` | 313 | 3 | 4 |  |  |  |  |  |
| `src/model.rs` | 2054 | 23 | 90 | (common) bad_data bestiary +22 | editor-core/content editor-core/every_command editor-core/walkable_interiors +3 |  |  | mcp_build |
| `src/pack.rs` | 256 | 4 | 6 |  |  |  |  |  |
| `src/path.rs` | 207 | 5 | 81 | (common) bad_data bestiary +22 | editor-core/content editor-core/every_command editor-core/walkable_interiors +3 |  | 08 | mcp_build mcp_smoke mod |
| `src/paths.rs` | 264 | 6 | 5 | (common) |  |  |  |  |
| `src/perf.rs` | 199 | 2 | 9 |  |  |  |  |  |
| `src/pictures.rs` | 195 | 2 |  |  |  |  |  |  |
| `src/plugins.rs` | 577 | 4 | 7 |  |  |  |  |  |
| `src/progression.rs` | 98 | 4 | 1 | multiclass party party_join |  |  |  |  |
| `src/project.rs` | 823 | 4 | 81 | aim_escape asked_only attack_clips +93 | editor-core/content editor-core/every_command editor-core/walkable_interiors +2 |  |  |  |
| `src/quest.rs` | 429 | 6 | 8 | world_paths |  |  |  |  |
| `src/races.rs` | 476 | 8 | 3 | creator | editor-core/content |  |  |  |
| `src/refactor.rs` | 1295 | 12 | 71 |  | editor-core/content editor-core/every_command editor-core/workspace |  |  |  |
| `src/render/character.rs` | 79 |  | 4 |  |  |  |  |  |
| `src/render/chasm.rs` | 661 | 8 | 3 |  |  |  |  |  |
| `src/render/detail.rs` | 200 | 5 | 3 |  |  |  |  |  |
| `src/render/fish.rs` | 63 | 1 |  |  |  |  |  |  |
| `src/render/grade.rs` | 48 |  |  |  |  |  |  |  |
| `src/render/ground.rs` | 1418 | 4 | 2 | water_field |  |  |  |  |
| `src/render/icons.rs` | 235 | 1 |  |  |  |  |  |  |
| `src/render/interior.rs` | 376 | 4 | 3 |  |  |  |  |  |
| `src/render/iso.rs` | 540 | 16 | 7 |  |  |  |  |  |
| `src/render/lighting.rs` | 368 | 6 | 1 | lit_panes |  |  |  |  |
| `src/render/loading.rs` | 260 | 4 | 3 |  |  |  |  |  |
| `src/render/mod.rs` | 1547 | 5 | 25 | asked_only bestiary headless +3 | engine/editor_play |  |  |  |
| `src/render/model/buildings.rs` | 181 |  | 3 |  |  |  |  |  |
| `src/render/model/detail.rs` | 336 |  | 1 |  |  |  |  |  |
| `src/render/model/gear.rs` | 327 |  | 8 | bestiary headless |  |  |  |  |
| `src/render/model/info.rs` | 218 |  | 4 |  | engine/editor_play |  |  |  |
| `src/render/model/items.rs` | 228 |  | 2 |  |  |  |  |  |
| `src/render/model/loading.rs` | 913 |  | 8 | asked_only bestiary | engine/editor_play |  |  |  |
| `src/render/model/mod.rs` | 608 | 33 | 12 | bestiary chasms headless |  |  |  |  |
| `src/render/model/pictures.rs` | 360 |  | 1 | headless |  |  |  |  |
| `src/render/model/posed.rs` | 803 |  | 1 | shots |  |  |  |  |
| `src/render/model/stills.rs` | 179 |  | 1 |  | engine/editor_play |  |  |  |
| `src/render/model/textures.rs` | 489 |  | 7 |  | editor-core/content |  |  |  |
| `src/render/parallax.rs` | 39 |  |  |  |  |  |  |  |
| `src/render/recolor.rs` | 51 | 1 | 1 |  |  |  |  |  |
| `src/render/scene3d/capture.rs` | 465 | 1 | 12 | outside_fights party_formation |  |  |  |  |
| `src/render/scene3d/cover.rs` | 339 | 3 | 1 |  |  |  |  |  |
| `src/render/scene3d/finish.rs` | 938 | 2 | 3 |  |  |  |  | mcp_build mcp_smoke |
| `src/render/scene3d/mod.rs` | 800 | 18 | 8 | two_games | engine/editor_play |  |  |  |
| `src/render/scene3d/pictures.rs` | 141 |  | 1 |  |  |  |  |  |
| `src/render/scene3d/sky.rs` | 151 | 1 | 2 |  |  |  |  |  |
| `src/render/shared.rs` | 93 |  | 2 |  | editor-core/content editor-core/every_command engine/editor_play |  |  |  |
| `src/render/sketch.rs` | 435 | 5 | 1 | bestiary |  |  |  |  |
| `src/render/sway.rs` | 521 | 8 |  |  |  |  |  |  |
| `src/render/texturedetail.rs` | 345 | 4 | 6 | damage formation_window loading_sign +4 |  |  |  |  |
| `src/render/water/making.rs` | 1431 |  | 2 |  |  |  |  |  |
| `src/render/water/mod.rs` | 348 | 10 | 1 | water_field | editor-core/workspace |  |  |  |
| `src/render/weather.rs` | 230 | 3 |  |  |  |  |  |  |
| `src/rooms.rs` | 362 | 4 | 2 | save_round_trip | editor-core/workspace |  |  |  |
| `src/routes.rs` | 137 | 1 |  |  |  |  |  |  |
| `src/runtime/achievements.rs` | 156 |  | 1 |  |  |  |  |  |
| `src/runtime/actionbar.rs` | 574 |  | 1 | outside_fights party_full party_speaker +3 |  |  |  |  |
| `src/runtime/activities.rs` | 334 | 3 |  |  |  |  |  |  |
| `src/runtime/ai.rs` | 603 |  |  |  |  |  |  |  |
| `src/runtime/animations.rs` | 173 |  |  |  |  |  |  |  |
| `src/runtime/areas.rs` | 570 | 2 |  | spell_pieces |  |  |  |  |
| `src/runtime/arrival.rs` | 441 |  |  | first_frame |  |  |  |  |
| `src/runtime/barks.rs` | 232 | 2 | 1 | barks |  |  |  |  |
| `src/runtime/battle.rs` | 101 |  | 1 |  |  |  |  |  |
| `src/runtime/bodies.rs` | 342 | 4 |  | attack_clips corpses death +2 |  |  |  |  |
| `src/runtime/camera.rs` | 179 |  | 4 | party_formation party_played party_walk |  |  |  |  |
| `src/runtime/captions.rs` | 127 |  | 3 |  |  |  |  |  |
| `src/runtime/charwin.rs` | 270 |  | 2 | bad_data party_carry playthrough_finds +1 |  | 10 17 22 23 24 26 +4 |  |  |
| `src/runtime/chasms.rs` | 1110 | 1 | 1 | attack_clips chasms loose_ends +1 |  | 52 |  |  |
| `src/runtime/checks.rs` | 279 |  | 1 | hero_from_definition outside_fights party_death +3 |  |  |  |  |
| `src/runtime/classes.rs` | 607 |  | 1 | classes faith hero_from_definition +5 |  |  |  |  |
| `src/runtime/collide.rs` | 373 |  | 1 | scaling |  |  |  |  |
| `src/runtime/combat.rs` | 1385 | 3 | 3 | damage hazards outside_fights +9 |  | 15 29 31 46 47 48 +3 |  |  |
| `src/runtime/common.rs` | 103 |  |  | aim_escape asked_only attack_clips +95 |  |  |  | mcp_build mcp_smoke |
| `src/runtime/companion_magic.rs` | 97 |  |  |  |  |  |  |  |
| `src/runtime/companions.rs` | 862 |  | 2 | formation_window outside_fights party +16 |  | 02 15 16 |  |  |
| `src/runtime/corpses.rs` | 316 | 1 |  | chasms corpses party_death +1 |  | 15 33 |  |  |
| `src/runtime/crafting_ui.rs` | 470 |  | 2 | party_speaker playthrough_finds |  | 22 29 30 45 56 |  |  |
| `src/runtime/creator/draw.rs` | 1007 |  |  | creator |  |  |  |  |
| `src/runtime/creator/mod.rs` | 1121 |  | 1 | creator faith party_builder +1 |  |  |  |  |
| `src/runtime/creator/pages.rs` | 454 |  |  |  |  | 04 |  |  |
| `src/runtime/creator/rules.rs` | 373 |  |  |  |  |  |  |  |
| `src/runtime/curses.rs` | 94 |  |  | hazards twins |  |  |  |  |
| `src/runtime/cutscene.rs` | 257 |  | 15 | bad_data barks cutscene_pointer +9 |  |  |  |  |
| `src/runtime/dead_members.rs` | 467 |  |  | party_death |  | 15 |  |  |
| `src/runtime/decks.rs` | 170 |  |  | chasms decks shots |  |  |  |  |
| `src/runtime/detect.rs` | 97 |  |  |  |  |  |  |  |
| `src/runtime/dev.rs` | 449 |  | 1 | aim_escape attack_clips carried +57 | engine/editor_play | 03 04 05 06 07 08 +37 |  |  |
| `src/runtime/diseases.rs` | 411 |  |  | damage hazards party_ends +2 |  | 51 |  |  |
| `src/runtime/doors.rs` | 269 |  | 2 | curtains interior_clicks |  |  |  |  |
| `src/runtime/drawing.rs` | 1205 |  | 1 | chasms click_walk corpses +27 |  | 03 04 05 06 07 08 +31 |  |  |
| `src/runtime/effects.rs` | 374 |  | 1 | attack_clips chasms damage +15 |  |  |  |  |
| `src/runtime/emotions.rs` | 165 |  | 14 | barks said |  |  |  | mcp_build |
| `src/runtime/entermap.rs` | 422 |  | 13 | aim_escape attack_clips bad_data +61 |  | 03 04 05 06 07 08 +31 |  |  |
| `src/runtime/entity.rs` | 857 |  | 23 | carried cutscene_wait damage +25 |  | 35 52 56 |  | mcp_build |
| `src/runtime/equipment.rs` | 523 |  | 2 | equip_slot outside_fights party_carry +11 |  | 52 56 |  |  |
| `src/runtime/execute.rs` | 817 |  | 29 | aim_escape attack_clips barks +56 | editor-core/workspace | 03 04 05 06 07 08 +33 |  | mcp_build |
| `src/runtime/factions.rs` | 142 |  | 3 | death outside_fights |  |  |  |  |
| `src/runtime/faith.rs` | 100 |  |  | faith party_builder |  |  |  |  |
| `src/runtime/farm.rs` | 147 |  |  | long_fight party_world |  |  |  |  |
| `src/runtime/feats.rs` | 68 |  |  | creator feats party_builder |  |  |  |  |
| `src/runtime/firing.rs` | 299 |  |  | cutscene_wait faith party_ends +5 | engine/editor_play |  |  |  |
| `src/runtime/formation.rs` | 547 | 1 |  | formation_window party_builder party_formation |  |  |  |  |
| `src/runtime/formwin.rs` | 496 | 1 | 1 | formation_window |  | 22 |  |  |
| `src/runtime/furniture.rs` | 438 |  | 13 | furniture party party_ends +2 |  |  |  |  |
| `src/runtime/fx.rs` | 293 |  | 11 | barks click_walk furniture +12 |  |  |  |  |
| `src/runtime/gather.rs` | 277 | 2 |  | corpses lit_windows locks +3 |  |  |  |  |
| `src/runtime/healing.rs` | 554 | 1 | 6 | aim_escape corpses damage +11 |  | 15 22 46 47 50 57 |  |  |
| `src/runtime/hints.rs` | 136 | 1 |  |  |  |  |  |  |
| `src/runtime/hooks.rs` | 52 |  | 2 |  |  |  |  |  |
| `src/runtime/hours.rs` | 123 | 1 | 1 |  |  |  |  |  |
| `src/runtime/housing.rs` | 209 |  |  |  |  | 28 |  |  |
| `src/runtime/hud_buttons.rs` | 119 |  |  |  |  |  |  |  |
| `src/runtime/image.rs` | 151 | 3 | 2 | counters round_buildings |  |  |  |  |
| `src/runtime/input.rs` | 78 |  | 1 | aim_escape bad_data barks +54 |  | 02 22 28 53 57 |  |  |
| `src/runtime/input_box.rs` | 158 |  | 1 | bad_data |  |  |  |  |
| `src/runtime/inspiration.rs` | 134 |  |  | faith outside_fights party_members |  |  |  |  |
| `src/runtime/interact.rs` | 820 | 1 | 1 | world_paths |  |  |  |  |
| `src/runtime/interiors.rs` | 228 | 1 |  | inner_walls |  |  |  |  |
| `src/runtime/inventory_draw.rs` | 620 | 1 |  | desc_scroll party_carry |  |  |  |  |
| `src/runtime/inventory_ui.rs` | 791 |  | 3 | corpses desc_scroll outside_fights +14 |  | 15 22 33 52 56 |  |  |
| `src/runtime/journal.rs` | 1132 | 1 | 4 | tab_keys two_games |  |  |  |  |
| `src/runtime/juice.rs` | 327 |  |  | attack_clips |  |  |  |  |
| `src/runtime/levelup.rs` | 799 |  | 1 | classes damage faith +10 |  | 17 19 38 |  |  |
| `src/runtime/lights.rs` | 391 | 1 | 1 | classes curtains lit_windows +2 |  |  |  |  |
| `src/runtime/loadsign.rs` | 92 |  |  | loading_sign |  |  |  |  |
| `src/runtime/lockmenu.rs` | 442 |  | 1 | interior_clicks locks party_world |  | 05 28 50 56 |  |  |
| `src/runtime/locks.rs` | 226 |  | 2 |  |  |  |  |  |
| `src/runtime/look.rs` | 149 |  | 3 | own_language playthrough_finds said +5 |  |  |  |  |
| `src/runtime/magic_items.rs` | 574 |  |  | hazards party_full party_potion +6 |  | 06 28 45 |  |  |
| `src/runtime/mapread.rs` | 50 |  |  |  |  |  |  |  |
| `src/runtime/markers.rs` | 167 |  |  |  |  |  |  |  |
| `src/runtime/mastery.rs` | 313 | 2 |  | mastery |  |  |  |  |
| `src/runtime/member_state.rs` | 274 | 2 |  | party_state |  |  |  |  |
| `src/runtime/member_use.rs` | 252 |  | 11 | party party_carry party_ends +3 |  |  |  |  |
| `src/runtime/menu.rs` | 1780 | 2 | 2 | aim_escape bad_data headless +5 |  | 01 07 22 23 40 46 +6 |  |  |
| `src/runtime/minigame.rs` | 420 | 1 | 1 |  |  |  |  |  |
| `src/runtime/minipre.rs` | 120 | 1 |  |  |  |  |  |  |
| `src/runtime/mod.rs` | 1386 | 3 | 19 | (common) aim_escape asked_only +93 | engine/editor_play | 01 02 03 04 05 06 +51 |  |  |
| `src/runtime/money.rs` | 80 |  |  | playthrough_finds |  | 53 |  |  |
| `src/runtime/mouse.rs` | 1242 | 4 | 3 | chasms click_walk corpses +18 |  | 01 02 03 04 05 06 +51 |  |  |
| `src/runtime/movement.rs` | 260 | 1 | 1 | hazards party_world |  |  |  |  |
| `src/runtime/needs.rs` | 180 | 1 | 1 |  |  |  |  |  |
| `src/runtime/npc_items.rs` | 132 |  | 2 | equip_slot party_full party_members +4 |  |  |  |  |
| `src/runtime/npc_use.rs` | 171 | 1 |  |  |  |  |  |  |
| `src/runtime/objects.rs` | 139 |  |  |  |  |  |  |  |
| `src/runtime/occupancy.rs` | 324 | 6 | 1 |  |  |  |  |  |
| `src/runtime/orders.rs` | 282 |  | 1 |  |  |  |  |  |
| `src/runtime/paperdoll.rs` | 358 |  |  | attack_clips carried outside_fights +2 |  |  |  |  |
| `src/runtime/parchment.rs` | 1444 |  | 1 | minimap plugin_keys |  |  |  |  |
| `src/runtime/party_builder.rs` | 603 |  | 3 | party_builder |  | 02 57 |  |  |
| `src/runtime/patrol.rs` | 345 |  | 63 |  |  |  |  |  |
| `src/runtime/photo.rs` | 226 | 1 | 2 |  |  |  |  |  |
| `src/runtime/pictures.rs` | 137 |  | 1 |  |  |  |  |  |
| `src/runtime/plugin_keys.rs` | 91 |  |  | plugin_keys |  |  |  |  |
| `src/runtime/poisons.rs` | 290 |  |  | attack_clips hazards party_state +2 |  |  |  |  |
| `src/runtime/portraits.rs` | 245 | 1 | 19 | party_speaker party_walk round_buildings +1 |  |  |  | mcp_build |
| `src/runtime/progression.rs` | 306 |  | 4 | attack_clips chasms console_place +3 |  | 38 |  |  |
| `src/runtime/quests.rs` | 361 |  |  |  |  |  |  |  |
| `src/runtime/races.rs` | 300 | 1 |  | feats furniture hero_from_definition +4 |  |  |  |  |
| `src/runtime/rest.rs` | 327 |  | 2 | classes furniture party_state +1 |  | 46 47 |  |  |
| `src/runtime/roadside.rs` | 455 | 1 | 1 | intro roadside travel +2 |  | 21 26 42 44 49 |  |  |
| `src/runtime/rolls.rs` | 158 |  |  | world_paths |  |  |  |  |
| `src/runtime/routes.rs` | 346 |  | 11 | party party_ends party_speaker |  |  |  |  |
| `src/runtime/saves.rs` | 294 |  |  | attack_clips carried chasms +38 |  |  |  |  |
| `src/runtime/schedule.rs` | 349 | 2 | 1 | cutscene_wait party_members party_walk +4 |  |  |  |  |
| `src/runtime/screens.rs` | 308 |  | 12 | party party_ends party_speaker |  | 01 02 03 04 05 06 +51 |  |  |
| `src/runtime/script_hud.rs` | 279 |  | 1 | hud_pointer |  |  |  |  |
| `src/runtime/scroll_text.rs` | 98 |  | 1 |  |  |  |  |  |
| `src/runtime/shapes.rs` | 739 | 2 | 1 | damage party_members spell_pieces +1 |  |  |  |  |
| `src/runtime/shop_ui.rs` | 1012 | 1 | 2 | counters doors interior_clicks +2 |  | 04 32 35 56 |  |  |
| `src/runtime/shown.rs` | 292 |  | 3 | attack_clips loose_ends minimap +1 |  |  |  |  |
| `src/runtime/skills.rs` | 1148 |  | 4 | classes damage desc_scroll +6 |  |  |  |  |
| `src/runtime/skin.rs` | 639 | 1 | 19 |  | editor-core/workspace |  |  |  |
| `src/runtime/soundscape.rs` | 129 | 1 |  |  |  |  |  |  |
| `src/runtime/spawner.rs` | 384 | 3 | 1 | chasms fight_cursor loose_ends +3 |  | 03 04 05 06 07 08 +31 |  |  |
| `src/runtime/speaker.rs` | 106 |  | 13 | party party_ends party_speaker |  |  |  |  |
| `src/runtime/spells.rs` | 1363 |  | 1 | chasms classes damage +5 |  |  |  |  |
| `src/runtime/status.rs` | 280 |  | 27 | aim_escape attack_clips bad_data +91 |  | 01 02 03 04 05 06 +35 | 06 |  |
| `src/runtime/stealth.rs` | 176 |  |  | party_world |  | 50 56 |  |  |
| `src/runtime/survival.rs` | 263 |  |  | party_carry party_death playthrough_finds +2 |  |  |  |  |
| `src/runtime/text.rs` | 480 | 7 | 3 |  |  |  |  |  |
| `src/runtime/things.rs` | 368 |  | 12 | outside_fights party party_carry +11 |  | 52 56 |  |  |
| `src/runtime/thumbs.rs` | 95 | 1 |  |  |  |  |  |  |
| `src/runtime/timers.rs` | 76 |  |  |  |  |  |  |  |
| `src/runtime/timing.rs` | 239 |  |  |  |  |  |  |  |
| `src/runtime/traps.rs` | 451 |  |  | hazards party_walk traps |  |  |  |  |
| `src/runtime/travel.rs` | 1250 |  | 5 | intro roadside save_round_trip +4 | editor-core/workspace | 21 26 42 44 49 |  |  |
| `src/runtime/turns/actions.rs` | 1083 | 3 |  |  |  |  |  |  |
| `src/runtime/turns/ai.rs` | 360 |  |  |  |  |  |  |  |
| `src/runtime/turns/ai_cast.rs` | 306 | 1 |  |  |  |  |  |  |
| `src/runtime/turns/asked.rs` | 200 |  |  |  |  |  |  |  |
| `src/runtime/turns/attack.rs` | 1019 | 1 | 1 |  |  |  |  |  |
| `src/runtime/turns/begin.rs` | 346 | 1 | 1 | aim_escape attack_clips damage +20 |  |  |  |  |
| `src/runtime/turns/casting.rs` | 1733 | 2 |  |  |  |  |  |  |
| `src/runtime/turns/command.rs` | 458 |  |  | aim_escape attack_clips bad_data +25 |  | 06 18 19 20 21 26 +9 |  |  |
| `src/runtime/turns/downed.rs` | 184 |  |  | party_death |  |  |  |  |
| `src/runtime/turns/ending.rs` | 190 |  |  |  |  |  |  |  |
| `src/runtime/turns/features.rs` | 1362 | 1 | 1 | party_carry party_members spells +1 |  |  |  |  |
| `src/runtime/turns/mastery.rs` | 198 | 1 |  |  |  |  |  |  |
| `src/runtime/turns/menu.rs` | 542 |  |  |  |  |  |  |  |
| `src/runtime/turns/mod.rs` | 650 |  |  | (common) attack_clips damage +9 |  | 02 03 05 07 08 09 +19 |  |  |
| `src/runtime/turns/monster_actions.rs` | 324 |  |  |  |  |  |  |  |
| `src/runtime/turns/reactions.rs` | 538 | 1 |  | damage party_builder party_fights +3 |  | 39 |  |  |
| `src/runtime/turns/throwing.rs` | 259 | 1 | 1 |  |  |  |  |  |
| `src/runtime/turns/ui.rs` | 607 |  |  |  |  |  |  |  |
| `src/runtime/turns/vision.rs` | 198 | 2 |  | party_played |  |  |  |  |
| `src/runtime/turns/walking.rs` | 478 | 3 | 2 |  |  |  |  |  |
| `src/runtime/ui.rs` | 1039 | 1 | 75 | party party_ends party_speaker +2 |  | 02 03 04 05 06 07 +40 |  | mcp_build |
| `src/runtime/vehicles.rs` | 339 | 1 |  | vehicles world_paths |  | 35 49 |  |  |
| `src/runtime/waiting.rs` | 431 |  | 2 | party_builder |  | 16 57 |  |  |
| `src/runtime/walking.rs` | 399 |  |  | damage mastery party_concentration +8 |  | 10 28 29 30 31 38 +9 |  |  |
| `src/runtime/weather.rs` | 78 |  |  | long_fight |  |  |  |  |
| `src/runtime/who.rs` | 118 | 2 | 13 | chasms damage equip_slot +8 |  |  |  |  |
| `src/runtime/worldmap.rs` | 568 | 1 | 1 | bad_data map_key |  |  |  |  |
| `src/runtime/writer.rs` | 213 | 3 | 3 |  | editor-core/content |  |  |  |
| `src/say.rs` | 444 | 7 | 19 | damage equip_slot outside_fights +18 |  | 10 28 29 30 31 35 +11 |  | mcp_build |
| `src/schema.rs` | 75 | 1 |  |  |  |  |  |  |
| `src/screen_fx.rs` | 90 | 2 |  |  |  |  |  |  |
| `src/script/dialog.rs` | 85 |  | 14 | barks said | editor-core/workspace |  |  | mcp_build |
| `src/script/entities.rs` | 108 |  | 5 | click_walk corpses damage +19 |  | 03 04 05 06 07 08 +31 |  |  |
| `src/script/items.rs` | 153 |  | 9 | equip_slot hazards interior_clicks +18 |  | 06 35 45 46 48 50 +4 |  |  |
| `src/script/levels.rs` | 54 |  | 2 | classes feats hp_max +5 |  |  |  |  |
| `src/script/mod.rs` | 866 | 26 | 13 | party party_ends party_speaker |  |  |  | mcp_build mcp_smoke |
| `src/script/party.rs` | 151 |  | 1 | damage formation_window outside_fights +21 |  | 10 28 29 30 31 38 +9 |  |  |
| `src/script/player.rs` | 82 |  | 4 | carried damage outside_fights |  | 15 46 47 50 |  |  |
| `src/script/quests.rs` | 40 |  | 1 | map_key party_ends world_paths |  |  |  |  |
| `src/script/rules.rs` | 140 |  | 4 | aim_escape attack_clips classes +29 |  |  |  | mod |
| `src/script/scenes.rs` | 140 |  | 2 | barks console_place damage +2 |  | 43 45 46 47 48 50 +2 |  |  |
| `src/script/spells.rs` | 87 |  | 4 | chasms damage respawn +1 |  |  |  |  |
| `src/script/system.rs` | 22 |  | 3 |  |  |  |  |  |
| `src/script/time.rs` | 23 |  | 1 | lit_windows long_fight |  |  |  |  |
| `src/script/travel.rs` | 46 |  | 2 | intro roadside travel +2 |  | 21 26 42 44 49 |  |  |
| `src/script/vars.rs` | 49 |  | 5 | corpses party party_builder +11 | editor-core/workspace |  |  | mcp_build |
| `src/script/windows.rs` | 75 |  | 1 |  |  |  |  |  |
| `src/script_api.rs` | 680 | 7 | 1 |  |  |  |  |  |
| `src/script_refs.rs` | 665 | 9 | 4 |  |  |  |  |  |
| `src/script_ui.rs` | 185 | 3 | 3 | hud_pointer |  |  |  |  |
| `src/settings.rs` | 249 | 3 | 9 | two_games | editor-core/every_command |  |  |  |
| `src/skills.rs` | 996 | 11 | 6 | hazards party_carry spell_pieces +1 | editor-core/content |  |  |  |
| `src/skin.rs` | 373 | 4 | 3 | two_games |  |  |  |  |
| `src/srd/abilities.rs` | 344 | 4 | 17 | chasms classes damage +22 |  |  |  |  |
| `src/srd/check.rs` | 295 | 6 | 3 | damage | editor-core/content editor-core/workspace |  |  |  |
| `src/srd/combat.rs` | 358 | 10 | 2 |  |  |  |  |  |
| `src/srd/conditions.rs` | 1045 | 15 | 8 | damage furniture hazards +11 | editor-core/content |  |  |  |
| `src/srd/damage.rs` | 165 | 1 | 7 |  |  |  |  |  |
| `src/srd/dice.rs` | 298 | 4 | 35 | aim_escape attack_clips bad_data +41 |  | 21 26 42 44 49 |  | mod |
| `src/srd/encounter.rs` | 296 | 4 | 3 | respawn |  |  |  |  |
| `src/srd/equipment.rs` | 107 | 3 |  | faith world_paths |  |  |  |  |
| `src/srd/magic_items.rs` | 263 | 5 | 1 | hazards spell_pieces |  |  |  |  |
| `src/srd/mod.rs` | 70 | 3 | 43 | aim_escape attack_clips bad_data +50 | editor-core/content |  |  | mod |
| `src/srd/objects.rs` | 165 | 1 | 1 |  |  |  |  |  |
| `src/srd/poisons.rs` | 214 | 1 | 2 | attack_clips | editor-core/content |  |  |  |
| `src/srd/rules.rs` | 132 | 3 | 1 |  |  |  |  |  |
| `src/srd/statblock.rs` | 507 | 3 | 13 | chasms classes damage +22 | editor-core/content |  |  |  |
| `src/srd/survival.rs` | 159 | 3 | 1 |  |  |  |  |  |
| `src/srd/traps.rs` | 324 | 1 | 3 | damage hazards outside_fights +2 |  |  |  |  |
| `src/state.rs` | 1874 | 23 | 43 | corpses equip_slot furniture +38 |  | 06 45 46 48 50 51 +2 |  | mcp_build mod |
| `src/structure.rs` | 302 | 3 | 1 |  |  |  |  |  |
| `src/sys.rs` | 195 | 1 | 42 | bad_data death furniture +13 | editor-core/content editor-core/workspace engine/editor_play |  |  |  |
| `src/threads.rs` | 47 | 1 | 1 |  |  |  |  |  |
| `src/timers.rs` | 53 | 1 | 1 |  |  |  |  |  |
| `src/vehicles.rs` | 222 | 3 | 3 | world_paths |  |  |  |  |
| `src/visual.rs` | 985 | 8 | 14 |  | editor-core/content editor-core/workspace |  |  | mcp_build mod |
| `src/worldmaps.rs` | 712 | 8 | 19 | party party_ends party_speaker +3 |  |  |  |  |

### `crates/content`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/lib.rs` | 18 |  |  |  |  |  |  |  |
| `src/library.rs` | 1121 | 13 | 6 |  | editor-core/content |  |  |  |
| `src/macsign.rs` | 365 | 2 | 1 |  |  |  |  |  |
| `src/packs.rs` | 552 | 7 | 34 |  | editor-core/content editor-core/every_command editor-core/walkable_interiors +1 |  | 07 08 |  |
| `src/plugins.rs` | 40 | 1 | 1 |  | editor-core/every_command |  |  |  |
| `src/release.rs` | 598 | 3 | 3 |  | editor-core/workspace |  |  |  |
| `src/starter_pack.rs` | 48 | 2 |  |  |  |  |  |  |
| `src/starter_update.rs` | 519 | 7 | 3 |  |  |  |  |  |
| `src/unused.rs` | 392 | 3 | 2 |  |  |  |  |  |

### `crates/editor-core`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `build.rs` | 21 |  |  |  |  |  |  |  |
| `src/along.rs` | 186 | 4 | 1 |  |  |  |  |  |
| `src/art/agent.rs` | 125 |  |  |  |  |  | 09 |  |
| `src/art/convert.rs` | 339 | 2 |  |  |  |  |  |  |
| `src/art/jobs.rs` | 380 |  | 1 |  |  |  |  |  |
| `src/art/meshy.rs` | 182 | 2 |  |  |  |  |  |  |
| `src/art/mod.rs` | 801 | 4 | 2 |  |  |  |  |  |
| `src/assetfiles.rs` | 186 | 3 |  |  |  |  |  |  |
| `src/build.rs` | 1949 | 14 | 2 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/bulk.rs` | 239 | 2 | 1 |  |  |  |  |  |
| `src/chardoc.rs` | 143 | 1 | 1 |  |  |  |  |  |
| `src/cleanup.rs` | 270 | 3 | 2 |  | editor-core/every_command |  |  |  |
| `src/commands.rs` | 1410 | 4 | 28 |  | editor-core/content editor-core/every_command editor-core/workspace +1 |  | 01 02 03 04 05 06 +4 | mcp_build |
| `src/cutscene.rs` | 195 | 2 |  |  |  |  |  |  |
| `src/defs.rs` | 285 | 2 | 27 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/doc.rs` | 405 | 5 | 3 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/encounter.rs` | 290 | 4 | 1 |  |  |  |  |  |
| `src/events.rs` | 659 | 5 | 1 |  |  |  |  |  |
| `src/export.rs` | 455 | 3 | 2 |  | editor-core/workspace |  |  |  |
| `src/exportjob.rs` | 327 | 5 | 1 |  | editor-core/workspace |  |  |  |
| `src/files.rs` | 368 | 5 | 75 |  | editor-core/content editor-core/every_command |  |  |  |
| `src/frame_ops.rs` | 114 | 1 |  |  |  |  |  |  |
| `src/fromfile.rs` | 270 | 3 | 5 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/gamesettings.rs` | 467 | 4 | 3 |  |  |  |  |  |
| `src/graph.rs` | 589 | 2 | 3 |  | editor-core/every_command |  | 04 |  |
| `src/history.rs` | 464 | 4 | 69 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/icons.rs` | 236 | 2 |  |  |  |  |  |  |
| `src/interiorcheck.rs` | 357 | 2 |  |  | editor-core/workspace |  |  |  |
| `src/langs.rs` | 293 | 3 | 2 |  |  |  |  |  |
| `src/lib.rs` | 82 |  |  |  |  |  |  |  |
| `src/libfilter.rs` | 384 | 2 | 1 |  |  |  |  |  |
| `src/library.rs` | 791 | 6 | 11 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/looks.rs` | 186 | 4 | 1 |  |  |  |  |  |
| `src/manual.rs` | 545 | 6 | 5 |  |  |  |  |  |
| `src/mapcmds.rs` | 942 | 1 | 7 |  | editor-core/every_command |  | 01 04 08 |  |
| `src/mapedit.rs` | 1935 | 9 | 17 |  | editor-core/every_command editor-core/workspace |  | 04 08 |  |
| `src/mapops.rs` | 86 |  |  |  |  |  |  |  |
| `src/mcp/coverage.rs` | 159 | 1 |  |  |  |  |  |  |
| `src/mcp/exec.rs` | 393 |  | 23 |  | editor-core/workspace |  | 02 09 | mcp_build mcp_smoke mod |
| `src/mcp/exec_defs.rs` | 1604 |  | 22 |  | editor-core/every_command editor-core/workspace |  | 01 09 11 | mcp_build mod |
| `src/mcp/exec_maps.rs` | 1248 | 4 | 1 |  |  |  | 02 04 08 09 | mcp_build mod |
| `src/mcp/exec_packs.rs` | 220 |  |  |  |  |  |  | mcp_build mod |
| `src/mcp/grid.rs` | 174 | 3 | 1 |  |  |  |  |  |
| `src/mcp/kit.rs` | 155 | 3 | 1 |  |  |  | 09 | mod |
| `src/mcp/mod.rs` | 330 |  | 5 |  |  |  |  | mcp_build mod |
| `src/mcp/patch.rs` | 102 | 2 |  |  |  |  |  |  |
| `src/mcp/play.rs` | 233 | 2 |  |  |  |  |  |  |
| `src/mcp/server.rs` | 198 | 2 | 2 |  |  |  |  |  |
| `src/mcp/tools.rs` | 1304 | 2 | 5 |  |  |  |  |  |
| `src/mcp/watcher.rs` | 305 | 2 | 2 |  |  |  |  |  |
| `src/meta.rs` | 548 | 4 | 6 |  | editor-core/every_command editor-core/workspace |  | 01 02 11 |  |
| `src/modelcheck.rs` | 400 | 5 | 1 |  | editor-core/every_command |  |  |  |
| `src/models.rs` | 824 | 5 | 1 |  |  |  | 08 |  |
| `src/names.rs` | 595 | 5 | 1 |  | editor-core/workspace |  |  |  |
| `src/package.rs` | 88 | 3 | 2 |  |  |  |  |  |
| `src/packjob.rs` | 201 | 2 |  |  |  |  |  |  |
| `src/packs.rs` | 856 | 6 | 6 |  | editor-core/every_command |  | 07 08 |  |
| `src/pixels.rs` | 669 | 7 | 2 |  |  |  |  |  |
| `src/plugins.rs` | 321 | 2 | 2 |  |  |  |  |  |
| `src/problems.rs` | 1734 | 18 | 13 |  | editor-core/every_command editor-core/workspace |  | 01 02 03 05 07 11 |  |
| `src/project_file.rs` | 509 | 6 | 3 |  | editor-core/every_command |  |  |  |
| `src/projectcheck.rs` | 115 | 1 | 1 |  |  |  |  |  |
| `src/quests.rs` | 879 | 5 | 1 |  |  |  |  |  |
| `src/refs.rs` | 340 |  | 14 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/rename.rs` | 320 | 1 | 7 |  | editor-core/every_command editor-core/workspace |  | 01 |  |
| `src/repo_mode.rs` | 85 | 2 |  |  | editor-core/content editor-core/walkable_interiors |  |  |  |
| `src/schedulecheck.rs` | 188 | 2 |  |  | editor-core/content |  |  |  |
| `src/schema.rs` | 1714 | 13 | 8 |  | editor-core/workspace |  |  |  |
| `src/scriptfind.rs` | 88 | 1 |  |  |  |  |  |  |
| `src/scripts.rs` | 585 | 8 |  |  |  |  |  |  |
| `src/search.rs` | 517 | 4 | 12 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/settingsfind.rs` | 203 | 1 | 1 |  | editor-core/every_command |  | 03 |  |
| `src/starter.rs` | 339 | 3 | 2 |  |  |  |  |  |
| `src/structdoc.rs` | 250 | 6 | 1 |  | editor-core/walkable_interiors |  |  |  |
| `src/testsetup.rs` | 211 | 2 | 2 |  |  |  |  |  |
| `src/timeline.rs` | 288 |  | 2 |  | editor-core/every_command editor-core/workspace |  | 01 02 11 |  |
| `src/tours.rs` | 411 | 3 | 1 |  | editor-core/every_command |  |  |  |
| `src/unknownfields.rs` | 436 | 9 | 1 |  | editor-core/content |  |  |  |
| `src/visualedit.rs` | 396 | 4 | 1 |  |  |  |  | mcp_build mcp_smoke |
| `src/words.rs` | 54 | 1 | 6 |  | editor-core/every_command editor-core/workspace |  | 01 02 03 05 07 08 +1 |  |
| `src/workspace.rs` | 610 | 1 | 94 |  | editor-core/every_command editor-core/workspace |  | 01 02 04 05 06 08 +1 |  |
| `src/world.rs` | 316 |  |  |  | editor-core/workspace |  |  |  |
| `src/worldedit.rs` | 505 | 4 | 2 |  | editor-core/every_command |  | 04 |  |

### `crates/studio`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/agentspage.rs` | 190 | 2 |  |  |  |  |  |  |
| `src/animshop.rs` | 341 | 2 |  |  |  |  |  |  |
| `src/artpage.rs` | 637 | 4 |  |  |  |  | 01 03 |  |
| `src/artshop.rs` | 474 | 2 |  |  |  |  |  |  |
| `src/browser.rs` | 388 | 1 |  |  |  |  |  |  |
| `src/buildtool.rs` | 560 | 3 | 1 |  |  |  |  |  |
| `src/bulkbar.rs` | 106 | 2 |  |  |  |  |  |  |
| `src/charshop.rs` | 767 | 5 |  |  |  |  |  |  |
| `src/classfeatures.rs` | 398 | 3 | 1 |  |  |  |  |  |
| `src/classlevels.rs` | 194 | 2 |  |  |  |  |  |  |
| `src/cleanupwin.rs` | 162 | 1 |  |  |  |  |  |  |
| `src/definitionpage.rs` | 455 | 1 |  |  |  |  | 01 02 04 05 12 |  |
| `src/defwin.rs` | 234 | 3 |  |  |  |  |  |  |
| `src/dialogpreview.rs` | 131 | 1 | 1 |  |  |  |  |  |
| `src/dragref.rs` | 169 | 4 |  |  |  |  |  |  |
| `src/encounterblock.rs` | 208 | 2 |  |  |  |  | 03 |  |
| `src/findsetting.rs` | 199 | 1 | 1 |  |  |  | 03 |  |
| `src/form.rs` | 2181 | 22 | 8 |  |  |  |  |  |
| `src/gallery.rs` | 398 | 3 | 1 |  |  |  |  |  |
| `src/gamepages.rs` | 383 | 3 |  |  |  |  | 03 05 06 |  |
| `src/graphview.rs` | 526 | 1 | 1 |  |  |  |  |  |
| `src/helpview.rs` | 501 | 5 |  |  |  |  | 01 |  |
| `src/historypage.rs` | 28 |  |  |  |  |  | 01 11 |  |
| `src/homepage.rs` | 186 | 2 | 1 |  |  |  |  |  |
| `src/iconblock.rs` | 222 | 2 |  |  |  |  | 05 09 |  |
| `src/itemshop.rs` | 222 | 2 |  |  |  |  |  |  |
| `src/keys.rs` | 396 | 2 |  |  |  |  |  |  |
| `src/kindpage.rs` | 463 |  |  |  |  |  | 02 11 12 |  |
| `src/labels.rs` | 244 | 1 |  |  |  |  |  |  |
| `src/langpage.rs` | 419 | 1 |  |  |  |  | 03 |  |
| `src/layout.rs` | 396 | 4 | 4 |  |  |  | 01 |  |
| `src/layouts.rs` | 118 | 2 | 1 |  |  |  | 01 |  |
| `src/leaving.rs` | 282 | 2 | 2 |  |  |  | 01 |  |
| `src/librarypage.rs` | 924 | 9 | 1 |  |  |  | 01 07 |  |
| `src/logpage.rs` | 93 | 1 |  |  |  |  | 01 |  |
| `src/main.rs` | 574 | 7 |  |  |  |  | 01 02 03 04 05 06 +6 |  |
| `src/mapview/acts.rs` | 237 | 1 |  |  |  |  |  |  |
| `src/mapview/along.rs` | 217 | 3 |  |  |  |  |  |  |
| `src/mapview/bar.rs` | 253 | 2 |  |  |  |  |  |  |
| `src/mapview/draw.rs` | 868 | 2 |  |  |  |  |  |  |
| `src/mapview/input.rs` | 785 | 2 |  |  |  |  |  |  |
| `src/mapview/inspector.rs` | 667 | 8 |  |  |  |  |  |  |
| `src/mapview/mod.rs` | 696 | 4 | 8 |  |  |  |  |  |
| `src/mapview/outliner.rs` | 353 | 3 |  |  |  |  |  |  |
| `src/mapview/panels.rs` | 293 | 3 |  |  |  |  |  |  |
| `src/mapview/press.rs` | 247 |  |  |  |  |  |  |  |
| `src/menus.rs` | 368 | 3 |  |  |  |  |  |  |
| `src/modelshop.rs` | 826 | 7 |  |  |  |  |  |  |
| `src/namespage.rs` | 204 | 2 |  |  |  |  | 01 02 03 04 05 06 +5 |  |
| `src/nav.rs` | 131 | 1 |  |  |  |  |  |  |
| `src/nodesview.rs` | 793 | 2 |  |  |  |  |  |  |
| `src/overview.rs` | 187 | 2 |  |  |  |  | 11 |  |
| `src/packspage.rs` | 1133 | 3 | 1 |  |  |  |  |  |
| `src/pagewords.rs` | 447 |  | 2 |  |  |  | 01 02 03 04 05 06 +5 |  |
| `src/palette.rs` | 145 |  | 1 |  |  |  | 01 03 |  |
| `src/pick.rs` | 152 |  | 5 |  |  |  |  |  |
| `src/pictures.rs` | 86 | 1 |  |  |  |  |  |  |
| `src/pixeledit.rs` | 709 | 4 | 1 |  |  |  | 05 |  |
| `src/play.rs` | 834 | 3 | 1 |  |  |  | 06 |  |
| `src/playmessages.rs` | 184 | 2 |  |  |  |  |  |  |
| `src/pluginspage.rs` | 356 | 2 |  |  |  |  | 03 07 |  |
| `src/prefs.rs` | 272 |  | 3 |  |  |  | 01 |  |
| `src/problemspage.rs` | 181 | 2 |  |  |  |  | 01 |  |
| `src/propshop.rs` | 1120 | 7 |  |  |  |  |  |  |
| `src/publish.rs` | 478 | 5 |  |  |  |  | 01 02 03 04 05 06 +5 |  |
| `src/questshop.rs` | 261 | 2 |  |  |  |  | 02 03 05 |  |
| `src/scene.rs` | 725 |  | 1 |  |  |  |  |  |
| `src/scriptedit.rs` | 929 | 7 |  |  |  |  | 05 |  |
| `src/settingspage.rs` | 93 |  |  |  |  |  | 01 03 07 11 |  |
| `src/setupwin.rs` | 230 | 2 |  |  |  |  | 03 06 11 |  |
| `src/sheet.rs` | 1211 | 10 |  |  |  |  |  |  |
| `src/shell.rs` | 2946 | 13 | 18 |  |  |  | 01 03 05 06 07 10 |  |
| `src/spellshop.rs` | 186 | 2 |  |  |  |  |  |  |
| `src/statblock.rs` | 245 | 2 |  |  |  |  |  |  |
| `src/subclasses.rs` | 302 | 2 |  |  |  |  |  |  |
| `src/thumbs.rs` | 494 | 2 | 12 |  |  |  |  |  |
| `src/timeline.rs` | 323 | 1 |  |  |  |  |  |  |
| `src/titlepreview.rs` | 192 | 3 |  |  |  |  | 03 |  |
| `src/toasts.rs` | 211 |  | 1 |  |  |  |  |  |
| `src/tourpanel.rs` | 324 | 2 |  |  |  |  | 03 |  |
| `src/windows.rs` | 261 | 3 | 52 |  |  |  |  |  |
| `src/windowwords.rs` | 804 |  |  |  |  |  | 01 02 03 04 05 06 +6 |  |
| `src/words.rs` | 202 |  | 5 |  |  |  | 01 02 03 04 05 06 +6 |  |
| `src/worlddoc.rs` | 767 | 5 | 1 |  |  |  | 04 |  |
| `src/worldview.rs` | 622 | 3 |  |  |  |  | 04 |  |

### `crates/game`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/main.rs` | 537 | 2 |  |  |  | 01 02 03 04 05 06 +51 |  |  |
| `src/words.rs` | 809 | 1 |  |  |  | 01 02 03 04 05 06 +51 |  |  |

### `crates/gfx`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/audio.rs` | 304 | 2 | 18 |  |  |  |  |  |
| `src/batch.rs` | 619 |  | 2 |  |  |  |  |  |
| `src/camera.rs` | 284 | 1 | 4 | lit_panes unseen_frames |  |  |  |  |
| `src/color.rs` | 272 | 1 | 28 | headless hero_from_definition lit_panes +3 | editor-core/content | 02 57 |  |  |
| `src/conf.rs` | 32 |  | 5 |  |  |  |  |  |
| `src/gpu.rs` | 255 | 1 | 3 |  |  |  |  |  |
| `src/input.rs` | 263 |  | 3 | bad_data chasms click_walk +41 |  | 02 03 04 05 06 07 +41 |  |  |
| `src/lib.rs` | 341 | 1 | 21 | (common) headless two_games +1 | engine/editor_play |  |  | mcp_build mcp_smoke mod |
| `src/logging.rs` | 41 |  | 1 |  |  |  |  |  |
| `src/material.rs` | 402 | 1 | 4 |  |  |  |  |  |
| `src/math.rs` | 6 |  | 3 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/models.rs` | 26 |  |  |  |  |  |  |  |
| `src/prelude.rs` | 17 |  | 13 | bad_data bestiary chasms +53 | editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/rand.rs` | 32 |  | 1 | two_games |  |  |  |  |
| `src/rect.rs` | 162 | 1 | 41 | bestiary cutscene_pointer furniture +6 | editor-core/every_command editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/scene.rs` | 996 |  | 2 | first_frame |  |  |  |  |
| `src/shapes.rs` | 421 |  | 1 | lit_panes unseen_frames |  |  |  |  |
| `src/text.rs` | 605 |  | 2 |  |  |  |  |  |
| `src/text/atlas.rs` | 169 | 1 |  |  |  |  |  |  |
| `src/texture.rs` | 897 | 7 | 14 | (common) asked_only formation_window +7 |  |  |  | mod |
| `src/time.rs` | 79 |  | 3 | (common) | engine/editor_play |  |  |  |
| `src/window.rs` | 612 | 1 | 1 | headless hud_pointer lit_panes +2 |  |  |  |  |

### `crates/checkout`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/lib.rs` | 252 | 4 |  |  | editor-core/content |  |  |  |

### `crates/checkout-filled`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `build.rs` | 23 |  |  |  |  |  |  |  |
| `src/lib.rs` | 5 |  |  |  |  |  |  |  |

### `crates/packaging`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/lib.rs` | 437 | 5 | 1 |  |  |  |  |  |

### `crates/xtask`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/dist.rs` | 378 | 2 |  |  |  |  |  |  |
| `src/main.rs` | 301 | 6 | 1 |  |  |  |  |  |

## 2. What nothing names

### Source files with 200+ lines that no test of any kind reaches (10)

After each: the files whose code (tests aside) calls into it by these names, *reached* ones first (a `*`): with one of those the file is very likely run through it, without being named by a test.

- `crates/engine/src/runtime/turns/ui.rs` (607): `engine/src/runtime/achievements.rs` *, `engine/src/runtime/actionbar.rs` *, `engine/src/runtime/drawing.rs` * +3
- `crates/engine/src/runtime/ai.rs` (603): `engine/src/runtime/combat.rs` *, `engine/src/runtime/companions.rs` *, `engine/src/runtime/entity.rs` * +4
- `crates/engine/src/runtime/turns/menu.rs` (542): `engine/src/runtime/actionbar.rs` *, `engine/src/runtime/magic_items.rs` *, `engine/src/runtime/mod.rs` * +9
- `crates/engine/src/runtime/creator/rules.rs` (373): `editor-core/src/cleanup.rs` *, `engine/src/runtime/creator/draw.rs` *, `engine/src/runtime/creator/mod.rs` * +1
- `crates/engine/src/runtime/quests.rs` (361): `engine/src/runtime/drawing.rs` *, `engine/src/runtime/entermap.rs` *, `engine/src/runtime/firing.rs` * +4
- `crates/engine/src/runtime/turns/ai.rs` (360): `engine/src/runtime/areas.rs` *, `engine/src/runtime/chasms.rs` *, `engine/src/runtime/companions.rs` * +20
- `crates/engine/src/runtime/turns/monster_actions.rs` (324): `engine/src/runtime/status.rs` *, `engine/src/runtime/turns/actions.rs` *, `engine/src/runtime/turns/attack.rs` * +4
- `crates/studio/src/mapview/press.rs` (247): `studio/src/mapview/input.rs` *, `studio/src/mapview/mod.rs` *
- `crates/engine/src/runtime/timing.rs` (239): `engine/src/runtime/mod.rs` *, `engine/src/runtime/turns/mod.rs` *
- `crates/engine/src/runtime/turns/asked.rs` (200): `engine/src/runtime/areas.rs` *, `engine/src/runtime/charwin.rs` *, `engine/src/runtime/chasms.rs` * +57

### Script functions no `.rhai` file, play test, stage or manual example calls (120 of 312)

Defined in the table of `crates/engine/src/script_api.rs` (the line in brackets).

- **Not called by a unit test either (92):** `ability` (321), `advance_quest` (615), `alignment` (384), `alignment_law` (385), `alignment_morality` (386), `api_version` (563), `attuned` (550), `background` (274), `call_common` (440), `camera_follow` (453), `camera_reset` (455), `camera_to` (451), `class` (374), `class_level` (376), `classes` (378), `clear_tint` (446), `climb_out` (343), `combat_round` (373), `concentrating` (350), `contest` (314), `cure_disease` (298), `damage_around` (416), `damage_prop` (309), `defeated_count` (398), `disarm_trap` (296), `eat` (334), `fall` (340), `feats` (383), `group_check` (313), `has_curse` (303), `has_disease` (299), `has_feat` (382), `has_feature` (380), `has_heroic_inspiration` (366), `has_resistance` (273), `hide_image` (476), `hud_clear` (472), `hud_minimap` (469), `in_chasm` (341), `input_number` (438), `is_chasm` (342), `is_locked` (571), `is_male` (288), `is_night` (291), `is_own_member` (593), `is_prepared` (349), `is_sneaking` (292), `is_staying` (561), `journey_to` (510), `knocked_out` (554), `knows_language` (272), `knows_place` (508), `knows_spell` (329), `learn_spell` (330), `level_up_pending` (395), `mood` (559), `npc_knows_spell` (429), `order_of` (542), `own_shape` (306), `passive` (312), `play_music_effect` (568), `player_carrying` (278), `player_facing` (482), `player_faction` (279), `player_race` (271), `player_sex` (270), `plugin_key_label` (284), `prepare_spell` (348), `proficiency` (323), `prop_hp` (308), `queue_set_var` (258), `race_choice` (275), `resource` (379), `restore_slots` (347), `rush_to` (556), `say_at` (496), `search_roll` (311), `set_alignment` (388), `set_alignment_law` (389), `set_alignment_morality` (390), `set_stock` (431), `shake` (399), `spell_slots` (345), `stop_carrying` (277), `subclass` (375), `take_heroic_inspiration` (367), `teach_spell` (428), `trap_state` (295), `walk_together` (601), `weather_intensity` (405), `world_place` (509), `worships` (392)
- **Called by unit tests only (28):** `aim` (483), `armor_class` (326), `autosave` (538), `can_craft` (584), `change_standing` (281), `clear_emote` (545), `companion_count` (588), `enable_spawners` (536), `faction_of` (286), `follow_schedule` (613), `hit_dice` (327), `is_proficient` (324), `is_sitting` (577), `is_sleeping` (578), `lockpick` (579), `npc_stat` (328), `player_light` (418), `reset_wind` (408), `set_faction` (285), `set_map_wind` (407), `set_proficient` (325), `sleep` (576), `slots_left` (346), `stop_patrol` (575), `stop_schedule` (612), `unlock_achievement` (580), `wind_strength` (410), `wind_toward` (409)

### Autoplay words no test, stage, script or document uses (0 of 77)

Defined in `crates/game/src/words.rs`.

- none (the manual's `17-testing.md` names every word: a test sees to it)

Only documents name them, nothing runs them (10): `bagtab`, `clickenemy`, `crit`, `desc`, `hoverpx`, `learn`, `mapbtn`, `reflections`, `rhold`, `slotdrag`.

### `status` fields no test or stage reads (68 of 220)

Written in `crates/engine/src/runtime/status.rs` (the line in brackets), or by the part it calls (the file after it). * = a unit test reads it.

- `achievements` (125), `runtime/achievements.rs`
- `activities` (137), `runtime/activities.rs`
- `ai` (80), `runtime/ai.rs`
- `ambience` (209), `audio.rs`
- `ammo` (244), `runtime/equipment.rs`
- `armor` (241), `runtime/equipment.rs`
- `astar` (53), `runtime/timing.rs`
- `battle` (202), `runtime/battle.rs` *
- `bestiary` (81), `runtime/journal.rs`
- `captions` (205), `runtime/captions.rs`
- `charges` (243), `runtime/magic_items.rs`
- `class_fx` (237), `runtime/turns/features.rs`
- `common` (162), `runtime/common.rs`
- `console` (52), `runtime/dev.rs`
- `day` (139)
- `detect` (267), `runtime/detect.rs`
- `dialog_log` (82)
- `dropped` (109)
- `emotes` (206), `runtime/emotions.rs`
- `encounters` (226), `runtime/spawner.rs`
- `exhaustion` (234), `runtime/inspiration.rs`
- `factions` (117), `runtime/factions.rs` *
- `fonts` (148)
- `friends` (210), `runtime/journal.rs`
- `ground` (144), `runtime/collide.rs` *
- `hooks` (118), `runtime/hooks.rs` *
- `indoor` (88), `runtime/interiors.rs`
- `interface` (165), `runtime/menu.rs` *
- `markers` (212), `runtime/markers.rs`
- `menu_rows` (151), `runtime/menu.rs`
- `minigame` (126), `runtime/minigame.rs`
- `models` (219) *
- `monster_fx` (263), `runtime/turns/monster_actions.rs`
- `moves` (269), `runtime/entity.rs`
- `music` (193)
- `music_effect` (204), `audio.rs`
- `music_fade` (203), `audio.rs`
- `music_loop` (194), `audio.rs`
- `objects` (256), `runtime/objects.rs`
- `offers` (213), `runtime/quests.rs`
- `orders` (170), `runtime/orders.rs`
- `parallax` (140) *
- `patrol` (95), `runtime/patrol.rs`
- `photo` (61), `runtime/photo.rs`
- `pictures` (155), `runtime/pictures.rs` *
- `places` (73), `runtime/travel.rs`
- `plugin_keys_at` (121), `runtime/plugin_keys.rs`
- `plugins` (119)
- `reload_error` (52), `runtime/dev.rs`
- `reloads` (52), `runtime/dev.rs`
- `routes` (161), `runtime/routes.rs`
- `screen` (156), `runtime/juice.rs`
- `script_window` (154), `runtime/script_hud.rs`
- `scroll` (168), `runtime/scroll_text.rs`
- `shadows` (91)
- `shake` (83), `runtime/juice.rs`
- `skills` (77), `runtime/skills.rs`
- `smoothing` (92)
- `sounds` (195) *
- `sun` (90)
- `texts` (160)
- `texture_detail` (166), `runtime/menu.rs`
- `timers` (158), `runtime/timers.rs`
- `title_bg` (152), `runtime/menu.rs`
- `water` (93) *
- `weapon` (239), `runtime/equipment.rs`
- `wind` (56), `runtime/weather.rs`
- `work` (138), `runtime/activities.rs`

### Editor script words no test, walk stage or script uses (1 of 119)

Defined in `crates/studio/src/words.rs`.

- `playmessages`

### Editor commands (113) no test, walk stage or script names

Defined in `crates/editor-core/src/commands.rs` (the line in brackets). `crates/editor-core/tests/every_command.rs` runs 99 of them (that they run and undo), the others are in its `NOT_RUN` list.

- **Not run at all (0):** none
- **Run by the sweep alone (35):** `assets.cleanup` (679), `assets.reload` (665), `check.models` (644), `help.topic` (777), `map.align` (976), `map.angle` (958), `map.close` (552), `map.collision` (904), `map.copy` (1012), `map.cut` (1021), `map.duplicate` (931), `map.fill` (886), `map.interactive` (994), `map.make_scenery` (1003), `map.open_structure` (1228), `map.opening` (1165), `map.paint` (832), `map.paint_line` (841), `map.put` (967), `map.replace` (985), `map.resize_structure` (1237), `map.roof` (1156), `map.row` (805), `map.save_structure` (1111), `map.scatter` (823), `map.set` (1084), `map.settings` (1093), `map.spot` (1075), `map.stop` (1057), `map.stop_remove` (1066), `map.take_opening` (1174), `map.turn` (949), `map.waypoint` (1039), `map.waypoint_remove` (1048), `world.place_move` (1257)

### Agent server tools `mcp_smoke` / `mcp_build` do not call (42 of 87)

Listed in `crates/editor-core/src/mcp/tools.rs` (the line in brackets). `*` = the editor walk's stage 09 (or another stage) calls it.

- `add_trigger` (1129) *, `art_apply` (1060) *, `art_jobs` (998) *, `art_redo` (1063) *, `art_result` (1057) *, `art_settings` (995) *, `clear_region` (1090) *, `compact_models` (1039) *, `def_template` (1150) *, `delete_def` (1165) *, `delete_file` (1237) *, `delete_map` (1096) *, `edit_frames` (1051) *, `edit_world_map` (1159) *, `encounter_difficulty` (1114) *, `erase_objects` (1084) *, `events_reference` (1168) *, `fields` (1153) *, `find_usages` (1162) *, `fit_rig` (1045) *, `generate_art` (1054) *, `get_def` (1147) *, `get_object` (1018) *, `import_model` (1027) *, `kit_build` (1042) *, `list_defs` (1144) *, `list_scripts` (992) *, `model_check` (1036) *, `model_info` (1030) *, `model_sheet` (1033) *, `place_objects` (1078) *, `read_script` (1171) *, `redo` (1006) *, `remove_entity` (1105) *, `remove_zone` (1120) *, `rename_file` (1234) *, `scale_encounter` (1117) *, `scripting_api` (1183) *, `set_collision` (1087) *, `share_model_clips` (1048) *, `texture_colors` (1024) *, `update_entity` (1102) *

Neither the clients nor a walk stage: none.

### `Action`, `Cond` and `TriggerOn` variants that neither the example, a play test nor a stage uses

Defined in `crates/engine/src/events/mod.rs`. Searched: every `.ron` and every map (unpacked) of `example_project/`, the play tests, the playthrough stages. After each: where else it is found.

- **Action** (37 of 120):
  - `Aim` (unit tests)
  - `Approach` (manual examples, unit tests)
  - `Autosave` (unit tests)
  - `Camera` (unit tests)
  - `ClimbOut` (nowhere)
  - `Companion` (unit tests)
  - `DamageAround` (nowhere)
  - `DamageProp` (nowhere)
  - `DisarmTrap` (nowhere)
  - `EndCutscene` (nowhere)
  - `ErasePicture` (manual examples)
  - `Fall` (nowhere)
  - `FlashScreen` (manual examples)
  - `Fly` (unit tests)
  - `GroupCheck` (nowhere)
  - `HealArea` (manual examples, unit tests)
  - `HeroicInspiration` (nowhere)
  - `HideImage` (nowhere)
  - `LearnSpell` (nowhere)
  - `LightAt` (unit tests)
  - `Lockpick` (unit tests)
  - `MovePicture` (manual examples)
  - `MoveRoute` (manual examples)
  - `Off` (unit tests)
  - `Parallel` (unit tests)
  - `PlayerLight` (unit tests)
  - `Roll` (unit tests)
  - `Schedule` (unit tests)
  - `SetAlignment` (nowhere)
  - `SetSkill` (nowhere)
  - `SetWind` (unit tests)
  - `ShowPicture` (manual examples)
  - `Sleep` (unit tests)
  - `StartTimer` (nowhere)
  - `StopTimer` (nowhere)
  - `TeachSpell` (nowhere)
  - `TintScreen` (manual examples)
- **Cond** (13 of 30):
  - `Attuned` (nowhere)
  - `CheckPassed` (unit tests)
  - `FactionStanding` (nowhere)
  - `HasEffect` (unit tests)
  - `HasFeat` (nowhere)
  - `KnockedOut` (nowhere)
  - `KnowsSpell` (unit tests)
  - `PlayerHp` (unit tests)
  - `PlayerRace` (unit tests)
  - `PlayerSex` (nowhere)
  - `Skill` (nowhere)
  - `TextVar` (unit tests)
  - `Timer` (nowhere)
- **TriggerOn** (4 of 21):
  - `CombatEnd` (starter library, unit tests)
  - `Fell` (nowhere)
  - `TrapDisarmed` (nowhere)
  - `TrapSprung` (nowhere)
<!-- map:end -->
