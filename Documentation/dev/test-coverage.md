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
`runtime/execute/` arm of each action it queues. Nothing is followed further. A test only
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

As run on 2026-12-25, after the first ten of the twenty tests below were written (before them, on 2026-12-24: 39
files with 7,933 lines without any `cargo test`, 120 of 312 script functions, 37 of 120 actions and 68 `status` fields
that nothing used).

**Without any `cargo test`.** 22 files with 3,232 of 221,693 lines have no unit test and are
named by no unit, integration or play test.

**The largest of them** (lines of files that no `cargo test` names):

| Area | lines | files | otherwise seen by |
|---|---:|---|---|
| The editor's script words of the window | 804 | `studio/src/windowwords.rs` | the walk (it is the walk's own hook) |
| The character creator's rules | 373 | `runtime/creator/rules.rs` | run by the play tests `creator` and `creator_casters`, unnamed (its functions are the runtime's own) |
| The AI's turns in a fight | 360 | `runtime/turns/ai.rs` | run by the play test `fight_by_ai`, unnamed for the same reason |
| The map view's button presses | 247 | `studio/src/mapview/press.rs` | run by the map view's UI tests and the walk, unnamed |
| The agent server's pack tools | 220 | `editor-core/src/mcp/exec_packs.rs` | `mcp_build` |
| A fight's end | 190 | `runtime/turns/ending.rs` | run by the play test `fight_answers`, unnamed |
| Played animations of props | 173 | `runtime/animations.rs` | nothing by name |
| The HUD's buttons | 152 | `runtime/hud_buttons.rs` | nothing by name |

**What each crate leans on.**

| Crate | leans on |
|---|---|
| `engine` | unit tests of the rules and formats (773), 280 play tests, the playthrough. CI runs only the play tests of `scripts/ci/play-tests.txt`; all run in the checks before merging |
| `content` | its unit tests (38) and editor-core's `content.rs` |
| `editor-core` | unit tests (274), `every_command.rs` and `content.rs`, the walk and the agent clients for the tools |
| `studio` | `egui_kittest` UI tests and screen snapshots (244), the walk for everything that needs the window; no play or integration test names it |
| `game` | 3 unit tests; the playthrough and the smoke run (the autoplay is itself the test hook) |
| `gfx` | unit tests (17) and what the play tests and snapshots draw through it |
| `checkout`, `packaging`, `xtask` | unit tests only (and CI's package jobs, which this map does not read) |

Two more things the lists say: 13 of 31 conditions and 3 of 21 triggers are used by neither the example, a play test
nor a stage; 35 editor commands are run by the sweep `every_command.rs` alone (it checks that they run and undo, not
what they make).

**Twenty tests worth writing first**, the most untested code first. The first ten are written (2026-12-25; the play
tests in `crates/engine/tests/play/`):

1. *Written:* `fight_menu.rs`, fights played through the menu by the pointer and by the keys (`turns/menu.rs`, `turns/ui.rs`; the bar has no Item entry).
2. *Written:* `every_action.rs`, the 37 actions nothing used.
3. *Written:* `every_function.rs`, the 120 script functions nothing called.
4. *Written:* `creator_casters.rs`, the creator walked to a wizard and a cleric.
5. *Written:* `fight_by_ai.rs`, fights left wholly to the AI (a breath, a spell list, an on-hit effect, regeneration).
6. *Written:* `hunts.rs`, a chase round a wall, the way home, a watchman called from his schedule.
7. *Written:* `every_field.rs`, the 68 `status` fields nothing read.
8. *Written:* `studio/src/kindpage.rs`, `ui_tests`: a kind's cards, list and table.
9. *Written:* `quest_story.rs`, a quest from its offer to its reward, and the marker over a step's target.
10. *Written:* `fight_answers.rs`, a fight's questions and its ends (`turns/reactions.rs`, `turns/ending.rs`), and how long Shield holds.
11. A play test with a trap that springs and one that is disarmed, and a fall into a chasm, each with its trigger setting a flag (`TrapSprung`, `TrapDisarmed`, `Fell`, `runtime/traps.rs`).
12. A play test of the 13 conditions no data uses, each true and false on one test map (`Condition::eval`).
13. A UI test of the map view's presses: each tool clicked and dragged, one step of the history each (`studio/src/mapview/press.rs`).
14. A unit test of each pack tool of the agent server on a scratch library: list, look, install, share, add and remove a source (`mcp/exec_packs.rs`).
15. A play test that buys a home, names and unlocks it and places furniture, then loads the save (`runtime/housing.rs`).
16. An integration test that reads back what each of the 35 sweep-only editor commands made (the walls, the opening, the pasted region), beyond their undo.
17. A play test with `RUSTPG_PERF=1` that checks the `[perf]` report of a few frames in and out of a fight (`runtime/timing.rs`).
18. A play test that uses the objects in the world and an animated prop: lever, sign, a played animation (`runtime/objects.rs`, `animations.rs`).
19. A play test that searches and detects (a secret found, Detect Magic's marks) and reads `detect=` (`runtime/detect.rs`).
20. A walk line (or UI test) for the script word `playmessages`, the one word nothing uses, and an autoplay run of the eight words only documents name (`bagtab`, `clickenemy`, `crit`, `desc`, `hoverpx`, `mapbtn`, `rhold`, `slotdrag`).

## The tables

<!-- map:begin -->
### Totals by crate

| Crate | files | lines without tests | unit tests | files with unit tests | reached by play / integration / stage / walk / agent | 200+ lines nothing reaches |
|---|---:|---:|---:|---:|---|---:|
| `engine` | 347 | 143871 | 821 | 189 | 254 / 59 / 75 / 2 / 24 | 6 |
| `content` | 9 | 3712 | 40 | 8 | 0 / 4 / 0 / 1 / 0 | 0 |
| `editor-core` | 84 | 39513 | 288 | 72 | 0 / 38 / 0 / 19 / 8 | 0 |
| `studio` | 94 | 39149 | 248 | 82 | 0 / 0 / 0 / 37 / 1 | 1 |
| `game` | 2 | 1383 | 5 | 2 | 0 / 0 / 2 / 0 / 0 | 0 |
| `gfx` | 22 | 6843 | 17 | 10 | 12 / 6 / 2 / 0 / 2 | 0 |
| `checkout` | 1 | 252 | 4 | 1 | 0 / 1 / 0 / 0 / 0 | 0 |
| `checkout-filled` | 2 | 28 | 0 | 0 | 0 / 0 / 0 / 0 / 0 | 0 |
| `packaging` | 1 | 437 | 5 | 1 | 0 / 0 / 0 / 0 / 0 | 0 |
| `xtask` | 2 | 680 | 8 | 2 | 0 / 0 / 0 / 0 / 0 | 0 |

Read: 136 files of play tests (468 tests), 6 other integration test files, 71 playthrough stages, 12 editor-walk stages, 3 agent clients.

## 1. Modules against tests

*unit*: tests in the file or in its own test modules. *others*: how many other files' unit tests name it. *play*, *integration*: test files. *stages*, *walk*: the stage numbers. *agent*: `mcp_smoke` / `mcp_build`. `+N`: N more (`--why FILE` lists them with the names).

### `crates/engine`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/achievements.rs` | 94 | 1 |  |  |  |  |  |  |
| `src/alignment.rs` | 255 | 4 | 4 | every_action every_function party_speaker |  |  |  |  |
| `src/animations.rs` | 298 | 3 | 1 | bad_data |  |  |  |  |
| `src/audio.rs` | 1082 | 11 | 4 | every_field every_function said |  |  |  |  |
| `src/backgrounds.rs` | 121 | 2 | 3 |  |  |  |  |  |
| `src/building.rs` | 1813 | 28 | 7 | doors mirrored_door | editor-core/content |  |  |  |
| `src/building/atlas.rs` | 299 |  | 1 |  |  |  |  |  |
| `src/building/doorway.rs` | 143 |  | 1 |  |  |  |  |  |
| `src/building/field.rs` | 256 |  |  |  |  |  |  |  |
| `src/building/foot.rs` | 62 |  |  |  |  |  |  |  |
| `src/building/hung.rs` | 83 |  | 2 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/building/look.rs` | 224 |  | 1 |  |  |  |  |  |
| `src/building/parts.rs` | 851 |  |  |  |  |  |  |  |
| `src/camera.rs` | 29 | 1 | 3 | every_action every_function |  |  |  |  |
| `src/character.rs` | 200 | 1 | 6 | every_function hunts twins |  |  |  |  |
| `src/classes.rs` | 1294 | 9 | 12 | areas_and_counts charges_and_rages classes +37 | editor-core/content |  |  |  |
| `src/common_events.rs` | 62 | 1 |  | every_field world_paths |  |  |  |  |
| `src/crafting.rs` | 169 | 5 | 4 |  |  |  |  |  |
| `src/cutscenes.rs` | 190 | 3 | 5 | barks screens |  |  |  |  |
| `src/decks.rs` | 235 | 6 |  |  |  |  |  |  |
| `src/decor.rs` | 709 | 8 | 18 | every_field hunts inner_walls +4 | editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/defs/building_styles.rs` | 223 |  | 1 |  |  |  |  |  |
| `src/defs/buildings.rs` | 242 |  | 12 | round_buildings | editor-core/workspace |  |  |  |
| `src/defs/characters.rs` | 228 | 2 | 15 | bestiary carried chasms +17 | editor-core/content |  |  |  |
| `src/defs/database.rs` | 684 | 2 | 83 | aim_escape attack_clips bad_data +36 | editor-core/content editor-core/walkable_interiors editor-core/workspace +1 |  |  |  |
| `src/defs/items.rs` | 778 | 9 | 43 | attack_clips cloth curses_and_ways +18 | editor-core/content |  |  |  |
| `src/defs/mod.rs` | 118 | 1 | 43 | attack_clips bestiary carried +29 | editor-core/content editor-core/every_command editor-core/walkable_interiors +2 |  |  |  |
| `src/defs/models.rs` | 498 | 2 | 19 | bestiary corpses death | editor-core/content engine/editor_play |  |  |  |
| `src/defs/props.rs` | 853 | 7 | 38 | faction_kills furniture lit_windows +3 | editor-core/every_command editor-core/walkable_interiors editor-core/workspace +1 |  |  |  |
| `src/defs/shops.rs` | 147 | 3 | 3 | corpses |  |  |  |  |
| `src/defs/textures.rs` | 137 | 2 | 27 | round_buildings | engine/editor_play |  |  |  |
| `src/desktop.rs` | 112 | 1 |  |  |  |  |  |  |
| `src/dialog_codes.rs` | 229 | 4 | 19 | every_field every_function party_speaker +4 |  |  |  | mcp_build |
| `src/diseases.rs` | 234 | 1 | 1 | party_ends twins | editor-core/content |  |  |  |
| `src/entity.rs` | 413 | 3 | 46 | aim_escape areas_and_counts attack_clips +68 | editor-core/every_command editor-core/walkable_interiors editor-core/workspace +1 | 58 |  |  |
| `src/events/mod.rs` | 1871 | 11 | 47 | aim_escape another_game areas_and_counts +94 | editor-core/workspace engine/editor_play | 03 04 05 06 07 08 +41 |  | mcp_build |
| `src/events/runner.rs` | 250 | 7 | 7 | barks bursts_and_auras charges_and_rages +16 |  | 15 46 47 50 63 |  |  |
| `src/events/speaker.rs` | 161 | 1 | 12 | areas_and_counts curses_and_ways damage +23 |  | 06 33 45 46 48 50 +1 |  | mod |
| `src/factions.rs` | 178 | 3 | 4 | every_function faction_kills friends |  |  |  |  |
| `src/feats.rs` | 433 | 5 | 2 | curses_and_ways monster_spells slots_and_sight +1 |  |  |  |  |
| `src/fog.rs` | 107 | 1 | 1 |  |  |  |  |  |
| `src/fonts.rs` | 325 | 6 | 42 |  |  |  |  |  |
| `src/formation.rs` | 245 | 4 |  | formation_window |  |  |  |  |
| `src/glibc_compat.rs` | 68 |  |  |  |  |  |  |  |
| `src/gods.rs` | 69 | 2 | 1 |  |  |  |  |  |
| `src/grid.rs` | 360 | 8 | 10 |  | editor-core/every_command editor-core/walkable_interiors |  |  |  |
| `src/ground.rs` | 1398 | 14 | 11 | chasms every_action every_function +3 | editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/hands.rs` | 146 | 6 | 2 | cloth equip_slot faction_kills +3 |  |  |  |  |
| `src/hash.rs` | 130 | 1 | 2 |  | editor-core/content |  |  | mod |
| `src/hooks.rs` | 114 | 2 | 2 | areas_and_counts every_field party_builder |  |  |  |  |
| `src/icon.rs` | 139 | 1 | 3 |  |  |  |  |  |
| `src/icons.rs` | 194 | 2 |  | party_death |  |  |  |  |
| `src/imageio.rs` | 96 | 3 | 30 | bestiary headless two_games | editor-core/content engine/editor_play |  |  | mod |
| `src/inventory.rs` | 298 | 7 | 16 | corpses fight_answers fight_by_ai +22 |  | 52 56 |  |  |
| `src/item_category.rs` | 399 | 3 | 1 |  |  |  |  |  |
| `src/keys.rs` | 936 | 5 | 2 | aim_escape bad_data barks +49 |  | 01 02 03 04 05 06 +53 |  |  |
| `src/lang.rs` | 946 | 12 | 8 | missing_spells own_language party_carry +5 | editor-core/content | 59 |  |  |
| `src/lib.rs` | 105 | 1 |  |  |  |  |  |  |
| `src/light.rs` | 71 |  | 11 | every_function | editor-core/content |  |  |  |
| `src/map/io.rs` | 353 | 15 | 8 | aim_escape areas_and_counts attack_clips +56 | editor-core/content editor-core/every_command editor-core/workspace |  |  |  |
| `src/map/mod.rs` | 611 | 4 | 45 | aim_escape areas_and_counts attack_clips +67 | editor-core/content editor-core/every_command editor-core/walkable_interiors +2 |  |  |  |
| `src/map/transition.rs` | 404 | 5 | 18 | chasms damage every_action +17 | editor-core/every_command editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/mapdraw.rs` | 515 | 11 | 5 |  |  |  |  |  |
| `src/menus.rs` | 313 | 3 | 4 | every_field screens |  |  |  |  |
| `src/model.rs` | 2063 | 23 | 96 | (common) bad_data bestiary +27 | editor-core/content editor-core/every_command editor-core/walkable_interiors +3 |  |  | mcp_build |
| `src/pack.rs` | 273 | 4 | 9 |  |  |  |  |  |
| `src/path.rs` | 207 | 5 | 85 | (common) bad_data bestiary +27 | editor-core/content editor-core/every_command editor-core/walkable_interiors +3 |  | 08 | mcp_build mcp_smoke mod |
| `src/paths.rs` | 264 | 6 | 5 | (common) |  |  |  |  |
| `src/perf.rs` | 201 | 2 | 9 |  |  |  |  |  |
| `src/pictures.rs` | 195 | 2 |  | every_action every_field every_function |  |  |  |  |
| `src/plugins.rs` | 528 | 4 | 7 |  |  |  |  |  |
| `src/progression.rs` | 98 | 4 | 1 | multiclass party party_join |  |  |  |  |
| `src/project.rs` | 854 | 4 | 86 | aim_escape areas_and_counts asked_only +115 | editor-core/content editor-core/every_command editor-core/walkable_interiors +2 |  |  |  |
| `src/quest.rs` | 455 | 7 | 8 | friends quest_story world_paths |  |  |  |  |
| `src/races.rs` | 476 | 8 | 6 | creator | editor-core/content |  |  |  |
| `src/refactor.rs` | 1326 | 12 | 79 |  | editor-core/content editor-core/every_command editor-core/workspace |  |  |  |
| `src/render/character.rs` | 79 |  | 4 |  |  |  |  |  |
| `src/render/chasm.rs` | 661 | 8 | 1 |  |  |  |  |  |
| `src/render/cloth.rs` | 994 | 7 | 8 | fight_answers fight_by_ai round_buildings | editor-core/content |  |  |  |
| `src/render/detail.rs` | 200 | 5 | 3 |  |  |  |  |  |
| `src/render/fish.rs` | 63 | 1 |  |  |  |  |  |  |
| `src/render/grade.rs` | 48 |  |  |  |  |  |  |  |
| `src/render/ground.rs` | 1418 | 4 | 2 | water_field |  |  |  |  |
| `src/render/icons.rs` | 235 | 1 | 1 |  |  |  |  |  |
| `src/render/interior.rs` | 376 | 4 | 3 |  |  |  |  |  |
| `src/render/iso.rs` | 540 | 16 | 7 |  |  |  |  |  |
| `src/render/lighting.rs` | 368 | 6 | 1 | lit_panes |  |  |  |  |
| `src/render/loading.rs` | 260 | 4 | 3 |  |  |  |  |  |
| `src/render/mod.rs` | 1634 | 5 | 25 | asked_only bestiary headless +3 | engine/editor_play |  |  |  |
| `src/render/model/buildings.rs` | 318 |  | 3 |  |  |  |  |  |
| `src/render/model/clothed.rs` | 206 |  |  |  |  |  |  |  |
| `src/render/model/detail.rs` | 335 |  | 1 |  |  |  |  |  |
| `src/render/model/gear.rs` | 327 |  | 8 | bestiary headless |  |  |  |  |
| `src/render/model/info.rs` | 222 |  | 4 |  | engine/editor_play |  |  |  |
| `src/render/model/items.rs` | 228 |  | 2 |  |  |  |  |  |
| `src/render/model/loading.rs` | 1013 |  | 9 | asked_only bestiary | engine/editor_play |  |  |  |
| `src/render/model/mod.rs` | 666 | 33 | 12 | bestiary chasms headless +1 |  |  |  |  |
| `src/render/model/pictures.rs` | 360 |  | 1 | headless |  |  |  |  |
| `src/render/model/posed.rs` | 798 |  | 1 | fight_by_ai shots |  |  |  |  |
| `src/render/model/stills.rs` | 186 |  | 1 |  | engine/editor_play |  |  |  |
| `src/render/model/textures.rs` | 494 |  | 7 |  | editor-core/content |  |  |  |
| `src/render/moving.rs` | 340 | 2 |  |  |  |  |  |  |
| `src/render/parallax.rs` | 39 |  |  |  |  |  |  |  |
| `src/render/recolor.rs` | 51 | 1 | 1 |  |  |  |  |  |
| `src/render/scene3d/capture.rs` | 469 | 1 | 12 | outside_fights party_formation |  |  |  |  |
| `src/render/scene3d/cover.rs` | 339 | 3 | 1 |  |  |  |  |  |
| `src/render/scene3d/finish.rs` | 942 | 2 | 3 |  |  |  |  | mcp_build mcp_smoke |
| `src/render/scene3d/mod.rs` | 811 | 19 | 10 | two_games | engine/editor_play |  |  |  |
| `src/render/scene3d/pictures.rs` | 143 |  | 1 |  |  |  |  |  |
| `src/render/scene3d/sky.rs` | 151 | 1 | 2 |  |  |  |  |  |
| `src/render/shared.rs` | 93 |  | 2 |  | editor-core/content editor-core/every_command engine/editor_play |  |  |  |
| `src/render/sketch.rs` | 435 | 5 |  | bestiary |  |  |  |  |
| `src/render/sway.rs` | 550 | 8 |  |  |  |  |  |  |
| `src/render/texturedetail.rs` | 347 | 4 | 8 | damage enemies_and_slots fight_by_ai +8 | editor-core/content |  |  |  |
| `src/render/water/making.rs` | 1431 |  | 2 |  |  |  |  |  |
| `src/render/water/mod.rs` | 348 | 10 |  | water_field |  |  |  |  |
| `src/render/weather.rs` | 230 | 3 |  |  |  |  |  |  |
| `src/rooms.rs` | 362 | 4 | 2 | save_round_trip | editor-core/workspace |  |  |  |
| `src/routes.rs` | 137 | 1 | 2 | cloth every_action screens |  |  |  |  |
| `src/runtime/achievements.rs` | 156 |  | 1 | every_field every_function |  |  |  |  |
| `src/runtime/actionbar.rs` | 592 |  | 1 | curses_and_ways missing_spells outside_fights +7 |  |  |  |  |
| `src/runtime/activities.rs` | 334 | 3 |  | every_field |  |  |  |  |
| `src/runtime/ai.rs` | 605 |  |  | every_function hunts |  |  |  |  |
| `src/runtime/animations.rs` | 173 |  |  |  |  |  |  |  |
| `src/runtime/area_ways.rs` | 358 |  |  | curses_and_ways |  |  |  |  |
| `src/runtime/areas.rs` | 821 | 2 | 1 | areas_and_counts bursts_and_auras curses_and_ways +7 |  |  |  |  |
| `src/runtime/arrival.rs` | 442 |  |  | first_frame |  |  |  |  |
| `src/runtime/attackask.rs` | 404 |  | 1 | friends undying_and_rest |  | 58 61 |  |  |
| `src/runtime/barks.rs` | 232 | 2 | 1 | barks pickpocket |  |  |  |  |
| `src/runtime/battle.rs` | 104 |  | 1 | every_field every_function saved_music |  |  |  |  |
| `src/runtime/bodies.rs` | 373 | 4 | 1 | attack_clips corpses death +4 |  |  |  |  |
| `src/runtime/camera.rs` | 179 |  | 5 | every_action every_function party_formation +2 |  |  |  |  |
| `src/runtime/captions.rs` | 127 |  | 3 | every_field |  |  |  |  |
| `src/runtime/charwin.rs` | 270 |  | 2 | bad_data every_field party_carry +2 |  | 10 17 22 23 24 26 +4 |  |  |
| `src/runtime/chasms.rs` | 1128 | 1 | 2 | attack_clips chasms every_action +6 |  | 52 |  |  |
| `src/runtime/checks.rs` | 285 |  | 1 | creator_casters hero_from_definition outside_fights +5 |  |  |  |  |
| `src/runtime/classes.rs` | 564 |  | 1 | classes creator_casters every_action +8 |  |  |  |  |
| `src/runtime/collide.rs` | 374 |  | 1 | every_field scaling |  |  |  |  |
| `src/runtime/combat.rs` | 1459 | 3 | 4 | bursts_and_auras charges_and_rages curses_and_ways +18 |  | 15 29 31 46 47 48 +5 |  |  |
| `src/runtime/common.rs` | 103 |  |  | aim_escape another_game areas_and_counts +131 |  |  |  | mcp_build mcp_smoke |
| `src/runtime/companion_magic.rs` | 97 |  |  | every_action every_field every_function +1 |  |  |  |  |
| `src/runtime/companions.rs` | 876 |  | 3 | areas_and_counts damage every_action +27 |  | 02 15 16 59 |  |  |
| `src/runtime/corpses.rs` | 316 | 1 |  | chasms corpses faction_kills +6 |  | 15 33 58 60 |  |  |
| `src/runtime/crafting_ui.rs` | 470 |  | 2 | missing_spells party_speaker playthrough_finds |  | 22 29 30 45 56 |  |  |
| `src/runtime/creator/draw.rs` | 1066 |  |  | creator |  |  |  |  |
| `src/runtime/creator/mod.rs` | 1225 | 13 | 2 | creator creator_casters faith +3 |  |  |  |  |
| `src/runtime/creator/pages.rs` | 512 |  | 1 | creator_casters |  | 04 |  |  |
| `src/runtime/creator/rules.rs` | 527 |  | 1 |  |  |  |  |  |
| `src/runtime/curses.rs` | 112 |  |  | bursts_and_auras curses_and_ways every_function +2 |  |  |  |  |
| `src/runtime/cutscene.rs` | 257 |  | 6 | bad_data barks cutscene_pointer +8 |  |  |  |  |
| `src/runtime/dead_members.rs` | 472 |  |  | party_death |  | 15 |  |  |
| `src/runtime/decks.rs` | 170 |  |  | chasms decks shots |  |  |  |  |
| `src/runtime/detect.rs` | 98 |  |  | every_field |  |  |  |  |
| `src/runtime/dev.rs` | 450 |  | 1 | aim_escape another_game areas_and_counts +81 | engine/editor_play | 03 04 05 06 07 08 +44 |  |  |
| `src/runtime/diseases.rs` | 401 |  |  | attack_clips every_function hazards +4 |  | 51 |  |  |
| `src/runtime/doors.rs` | 269 |  | 2 | curtains every_function interior_clicks +1 |  |  |  |  |
| `src/runtime/drawing.rs` | 1310 |  | 1 | chasms click_walk cloth +35 |  | 03 04 05 06 07 08 +33 |  |  |
| `src/runtime/effects.rs` | 369 |  | 1 | attack_clips bites bursts_and_auras +31 |  | 60 |  |  |
| `src/runtime/emotions.rs` | 165 |  | 15 | barks every_field every_function +3 |  |  |  | mcp_build |
| `src/runtime/entermap.rs` | 472 |  | 6 | aim_escape another_game areas_and_counts +74 |  | 03 04 05 06 07 08 +35 |  |  |
| `src/runtime/entity.rs` | 842 | 1 | 23 | bursts_and_auras carried cloth +40 |  | 35 52 56 58 59 60 |  | mcp_build |
| `src/runtime/equipment.rs` | 523 |  | 2 | cloth creator_casters equip_slot +18 |  | 52 56 |  |  |
| `src/runtime/execute/magic.rs` | 34 |  |  | chasms classes damage +6 |  |  |  |  |
| `src/runtime/execute/mod.rs` | 157 | 1 |  |  |  |  |  |  |
| `src/runtime/execute/rules.rs` | 117 |  | 2 | aim_escape another_game areas_and_counts +49 |  | 60 62 |  |  |
| `src/runtime/execute/scenes.rs` | 170 |  | 8 | barks cloth cutscene_wait +5 |  |  |  |  |
| `src/runtime/execute/state.rs` | 112 |  | 20 | areas_and_counts bites bursts_and_auras +30 | editor-core/workspace | 15 39 46 47 50 60 +3 |  |  |
| `src/runtime/execute/talking.rs` | 84 |  | 18 | barks carried every_field +6 |  |  |  | mcp_build |
| `src/runtime/execute/world.rs` | 301 |  | 12 | bursts_and_auras click_walk cloth +51 |  | 03 04 05 06 07 08 +39 |  |  |
| `src/runtime/factions.rs` | 275 |  | 3 | death every_field every_function +5 |  | 62 |  |  |
| `src/runtime/faith.rs` | 100 |  |  | creator_casters every_action every_function +2 |  |  |  |  |
| `src/runtime/farm.rs` | 147 |  |  | long_fight party_world |  |  |  |  |
| `src/runtime/feats.rs` | 68 |  |  | creator creator_casters every_function +2 |  |  |  |  |
| `src/runtime/firing.rs` | 325 |  | 17 | cloth curses_and_ways cutscene_wait +32 | engine/editor_play | 35 52 56 59 60 |  | mcp_build |
| `src/runtime/formation.rs` | 550 | 1 |  | formation_window party_builder party_formation |  |  |  |  |
| `src/runtime/formwin.rs` | 496 | 1 | 1 | formation_window |  | 22 |  |  |
| `src/runtime/furniture.rs` | 477 |  | 3 | every_action every_field every_function +4 |  |  |  |  |
| `src/runtime/fx.rs` | 363 |  | 11 | barks click_walk every_action +14 |  |  |  |  |
| `src/runtime/gather.rs` | 287 | 2 |  | corpses curses_and_ways friends +10 |  |  |  |  |
| `src/runtime/healing.rs` | 507 | 1 | 6 | aim_escape areas_and_counts bites +26 |  | 15 22 39 46 47 50 +4 |  |  |
| `src/runtime/hints.rs` | 136 | 1 |  |  |  |  |  |  |
| `src/runtime/hitpoints.rs` | 205 | 1 |  | multiclass party_state twins |  |  |  |  |
| `src/runtime/hooks.rs` | 58 |  | 2 | every_field |  |  |  |  |
| `src/runtime/hours.rs` | 123 | 1 | 1 |  |  |  |  |  |
| `src/runtime/housing.rs` | 213 |  | 1 | twins |  | 28 |  |  |
| `src/runtime/hud_buttons.rs` | 152 |  |  |  |  |  |  |  |
| `src/runtime/image.rs` | 152 | 3 | 2 | counters every_action every_function +2 |  |  |  |  |
| `src/runtime/input.rs` | 78 |  | 1 | aim_escape bad_data barks +65 |  | 02 22 28 53 57 |  |  |
| `src/runtime/input_box.rs` | 158 |  | 1 | bad_data every_function screens |  |  |  |  |
| `src/runtime/inspiration.rs` | 114 |  |  | every_action every_field faith +3 |  |  |  |  |
| `src/runtime/interact.rs` | 714 | 1 | 1 | twins world_paths |  |  |  |  |
| `src/runtime/interiors.rs` | 228 | 1 |  | every_field inner_walls |  |  |  |  |
| `src/runtime/inventory_draw.rs` | 617 | 1 |  | desc_scroll party_carry |  |  |  |  |
| `src/runtime/inventory_ui.rs` | 788 | 1 | 3 | corpses desc_scroll outside_fights +16 |  | 15 22 33 52 56 |  |  |
| `src/runtime/item_use.rs` | 333 |  | 1 | party_carry party_full twins |  |  |  |  |
| `src/runtime/journal.rs` | 1173 | 1 | 4 | every_field pickpocket tab_keys +1 |  |  |  |  |
| `src/runtime/juice.rs` | 340 |  | 9 | attack_clips every_action every_function +1 |  |  |  |  |
| `src/runtime/levelup.rs` | 775 |  | 1 | classes damage faith +12 |  | 17 19 38 |  |  |
| `src/runtime/lights.rs` | 398 | 1 | 1 | classes curtains every_function +5 |  |  |  |  |
| `src/runtime/loadsign.rs` | 92 |  |  | loading_sign |  |  |  |  |
| `src/runtime/lockmenu.rs` | 442 |  | 1 | interior_clicks locks party_world |  | 05 28 50 56 |  |  |
| `src/runtime/locks.rs` | 257 |  | 2 | every_action every_function missing_spells |  |  |  |  |
| `src/runtime/look.rs` | 160 |  | 7 | missing_spells own_language playthrough_finds +6 |  |  |  |  |
| `src/runtime/magic_items.rs` | 535 |  |  | curses_and_ways every_field furniture +9 |  | 06 28 45 |  |  |
| `src/runtime/mapread.rs` | 50 |  |  |  |  |  |  |  |
| `src/runtime/markers.rs` | 167 |  |  | quest_story |  |  |  |  |
| `src/runtime/mastery.rs` | 321 | 2 |  | mastery twins |  |  |  |  |
| `src/runtime/max_hp.rs` | 184 |  |  |  |  |  |  |  |
| `src/runtime/menu.rs` | 1833 | 2 | 2 | aim_escape bad_data bursts_and_auras +12 |  | 01 07 22 23 40 46 +6 |  |  |
| `src/runtime/minigame.rs` | 420 | 1 | 1 | every_field |  |  |  |  |
| `src/runtime/minipre.rs` | 120 | 1 |  |  |  |  |  |  |
| `src/runtime/mod.rs` | 1082 | 4 | 11 | (common) aim_escape areas_and_counts +128 | engine/editor_play | 01 02 03 04 05 06 +57 |  |  |
| `src/runtime/money.rs` | 80 |  |  | creator_casters playthrough_finds |  | 53 |  |  |
| `src/runtime/mouse.rs` | 1269 | 4 | 4 | bursts_and_auras charges_and_rages chasms +25 |  | 01 02 03 04 05 06 +57 |  |  |
| `src/runtime/movement.rs` | 262 | 1 | 1 | every_action every_function hazards +1 |  |  |  |  |
| `src/runtime/needs.rs` | 196 | 1 | 1 |  |  |  |  |  |
| `src/runtime/nerve.rs` | 488 |  | 1 | friends undying_and_rest |  | 58 59 60 |  |  |
| `src/runtime/npc_items.rs` | 133 |  | 2 | cloth equip_slot every_function +8 |  |  |  |  |
| `src/runtime/npc_use.rs` | 171 | 1 |  |  |  |  |  |  |
| `src/runtime/objects.rs` | 162 |  |  | every_action every_field every_function |  |  |  |  |
| `src/runtime/occupancy.rs` | 324 | 6 | 1 |  |  |  |  |  |
| `src/runtime/orders.rs` | 281 |  | 1 | every_field |  |  |  |  |
| `src/runtime/paperdoll.rs` | 358 |  |  | attack_clips carried fight_answers +3 |  |  |  |  |
| `src/runtime/parchment.rs` | 1444 |  | 1 | every_field minimap plugin_keys |  |  |  |  |
| `src/runtime/party_builder.rs` | 614 |  | 4 | party_builder |  | 02 57 |  |  |
| `src/runtime/patrol.rs` | 341 |  | 71 | every_field every_function |  |  |  |  |
| `src/runtime/photo.rs` | 226 | 1 | 2 | every_field |  |  |  |  |
| `src/runtime/pickpocket.rs` | 161 |  |  | pickpocket |  | 59 |  |  |
| `src/runtime/pictures.rs` | 137 |  | 1 | every_action every_field |  |  |  |  |
| `src/runtime/plugin_keys.rs` | 104 |  |  | every_field plugin_keys |  |  |  |  |
| `src/runtime/poisons.rs` | 274 |  |  | attack_clips hazards party_state +3 |  |  |  |  |
| `src/runtime/portraits.rs` | 255 | 1 | 19 | every_field every_function party_speaker +4 |  |  |  | mcp_build |
| `src/runtime/progression.rs` | 297 |  | 4 | attack_clips chasms console_place +4 |  | 38 |  |  |
| `src/runtime/quests.rs` | 376 |  |  | quest_story |  |  |  |  |
| `src/runtime/races.rs` | 325 | 1 | 1 | creator_casters feats furniture +6 |  |  |  |  |
| `src/runtime/rest.rs` | 346 |  | 2 | classes enemies_and_slots furniture +5 |  | 46 47 63 |  |  |
| `src/runtime/roadside.rs` | 462 | 1 | 1 | intro roadside travel +2 |  | 21 26 42 44 49 |  |  |
| `src/runtime/rolls.rs` | 158 |  |  | every_action world_paths |  |  |  |  |
| `src/runtime/routes.rs` | 394 |  | 2 | cloth every_action every_field +1 |  |  |  |  |
| `src/runtime/saves.rs` | 360 |  | 1 | another_game attack_clips carried +50 |  |  |  |  |
| `src/runtime/schedule.rs` | 378 | 2 | 1 | cutscene_wait every_action every_function +8 |  |  |  |  |
| `src/runtime/screens.rs` | 384 |  | 2 | another_game furniture |  | 01 02 03 04 05 06 +57 |  |  |
| `src/runtime/script_hud.rs` | 276 |  | 1 | hud_pointer screens |  |  |  |  |
| `src/runtime/scroll_text.rs` | 98 |  | 1 | screens |  |  |  |  |
| `src/runtime/shapes.rs` | 850 | 2 | 1 | curses_and_ways damage every_function +4 |  |  |  |  |
| `src/runtime/shop_ui.rs` | 1009 | 1 | 2 | counters doors every_function +4 |  | 04 32 35 56 |  |  |
| `src/runtime/shown.rs` | 299 |  | 3 | attack_clips loose_ends minimap +1 |  |  |  |  |
| `src/runtime/skills.rs` | 1153 |  | 4 | bursts_and_auras classes curses_and_ways +14 |  |  |  |  |
| `src/runtime/skin.rs` | 639 | 1 | 20 | friends screens | editor-core/workspace |  |  |  |
| `src/runtime/soundscape.rs` | 129 | 1 |  |  |  |  |  |  |
| `src/runtime/spawner.rs` | 408 | 3 | 1 | bursts_and_auras chasms every_action +16 |  | 03 04 05 06 07 08 +33 |  |  |
| `src/runtime/speaker.rs` | 103 |  | 13 | party party_ends party_speaker +2 |  |  |  |  |
| `src/runtime/spells.rs` | 1613 |  | 1 | chasms classes damage +12 |  |  |  |  |
| `src/runtime/status.rs` | 284 |  | 28 | aim_escape another_game areas_and_counts +127 |  | 01 02 03 04 05 06 +41 | 06 |  |
| `src/runtime/stealth.rs` | 180 |  |  | party_world pickpocket |  | 50 56 |  |  |
| `src/runtime/survival.rs` | 309 | 1 |  | every_function party_carry party_death +4 |  |  |  |  |
| `src/runtime/text.rs` | 480 | 7 | 4 |  |  |  |  |  |
| `src/runtime/things.rs` | 398 |  | 1 | outside_fights party_carry party_death +11 |  | 52 56 |  |  |
| `src/runtime/thumbs.rs` | 95 | 1 |  |  |  |  |  |  |
| `src/runtime/timers.rs` | 76 |  |  | every_action screens |  |  |  |  |
| `src/runtime/timing.rs` | 239 |  |  | every_field |  |  |  |  |
| `src/runtime/traps.rs` | 550 |  |  | every_action every_function hazards +3 |  |  |  |  |
| `src/runtime/travel.rs` | 1210 |  | 5 | every_field intro roadside +5 | editor-core/workspace | 21 26 42 44 49 |  |  |
| `src/runtime/turns/actions.rs` | 1054 | 3 |  |  |  |  |  |  |
| `src/runtime/turns/ai.rs` | 475 |  |  |  |  |  |  |  |
| `src/runtime/turns/ai_cast.rs` | 558 | 1 |  |  |  |  |  |  |
| `src/runtime/turns/asked.rs` | 196 |  |  | every_function hunts |  |  |  |  |
| `src/runtime/turns/attack.rs` | 1221 | 1 | 1 |  |  |  |  |  |
| `src/runtime/turns/auras.rs` | 272 |  |  | bursts_and_auras |  |  |  |  |
| `src/runtime/turns/begin.rs` | 351 | 1 | 2 | aim_escape another_game areas_and_counts +25 |  | 62 |  |  |
| `src/runtime/turns/casting.rs` | 2510 | 2 |  |  |  |  |  |  |
| `src/runtime/turns/command.rs` | 472 |  |  | aim_escape another_game areas_and_counts +52 |  | 06 18 19 20 21 26 +12 |  |  |
| `src/runtime/turns/downed.rs` | 174 |  |  | charges_and_rages party_death slots_and_sight |  |  |  |  |
| `src/runtime/turns/ending.rs` | 201 |  |  |  |  |  |  |  |
| `src/runtime/turns/features.rs` | 1885 | 2 | 2 | charges_and_rages creator_casters failed_saves +8 |  |  |  |  |
| `src/runtime/turns/mastery.rs` | 200 | 1 |  |  |  |  |  |  |
| `src/runtime/turns/menu.rs` | 631 |  |  | curses_and_ways fight_menu |  |  |  |  |
| `src/runtime/turns/mod.rs` | 755 |  |  | (common) another_game areas_and_counts +30 |  | 02 03 05 07 08 09 +23 |  |  |
| `src/runtime/turns/monster_actions.rs` | 639 |  |  | fight_by_ai |  |  |  |  |
| `src/runtime/turns/multi.rs` | 180 |  |  |  |  |  |  |  |
| `src/runtime/turns/orders.rs` | 300 |  |  |  |  |  |  |  |
| `src/runtime/turns/reactions.rs` | 552 | 1 |  | bites damage enemies_and_slots +12 |  | 39 |  |  |
| `src/runtime/turns/said.rs` | 64 |  |  |  |  |  |  |  |
| `src/runtime/turns/throwing.rs` | 307 | 2 | 1 |  |  |  |  |  |
| `src/runtime/turns/ui.rs` | 633 |  |  | fight_menu |  |  |  |  |
| `src/runtime/turns/vision.rs` | 208 | 2 |  | enemies_and_slots failed_saves fight_menu +1 | editor-core/content |  |  |  |
| `src/runtime/turns/walking.rs` | 592 | 4 | 2 | quest_story |  |  |  |  |
| `src/runtime/ui.rs` | 1041 | 1 | 82 | creator_casters every_action every_field +13 |  | 02 03 04 05 06 07 +45 |  | mcp_build |
| `src/runtime/undying.rs` | 44 |  |  |  |  |  |  |  |
| `src/runtime/vehicles.rs` | 339 | 1 |  | vehicles world_paths |  | 35 49 |  |  |
| `src/runtime/waiting.rs` | 580 |  | 2 | every_action party_builder undying_and_rest |  | 16 57 60 61 |  |  |
| `src/runtime/walking.rs` | 411 |  | 2 | damage every_function mastery +10 |  | 10 28 29 30 31 38 +10 |  |  |
| `src/runtime/weather.rs` | 78 |  |  | every_action long_fight |  |  |  |  |
| `src/runtime/who.rs` | 118 | 2 | 5 | attack_clips chasms classes +21 |  | 58 |  |  |
| `src/runtime/worldmap.rs` | 568 | 1 | 1 | bad_data map_key |  |  |  |  |
| `src/runtime/writer.rs` | 213 | 3 | 3 |  | editor-core/content |  |  |  |
| `src/say.rs` | 444 | 7 | 19 | cloth curses_and_ways damage +34 |  | 10 28 29 30 31 35 +14 |  | mcp_build |
| `src/schema.rs` | 75 | 1 |  |  |  |  |  |  |
| `src/screen_fx.rs` | 90 | 2 | 1 | every_action every_function |  |  |  |  |
| `src/script/dialog.rs` | 85 |  | 14 | barks every_action every_field +3 | editor-core/workspace |  |  | mcp_build |
| `src/script/entities.rs` | 169 |  | 5 | areas_and_counts bites bursts_and_auras +43 |  | 03 04 05 06 07 08 +38 |  |  |
| `src/script/items.rs` | 155 |  | 9 | areas_and_counts cloth curses_and_ways +32 |  | 06 33 35 45 46 48 +5 |  |  |
| `src/script/levels.rs` | 56 |  | 2 | classes every_action every_function +9 |  |  |  |  |
| `src/script/mod.rs` | 946 | 26 | 13 | party party_ends party_speaker +1 |  |  |  | mcp_build mcp_smoke |
| `src/script/party.rs` | 151 |  | 1 | areas_and_counts damage every_action +29 |  | 10 28 29 30 31 38 +11 |  |  |
| `src/script/player.rs` | 82 |  | 4 | bursts_and_auras carried charges_and_rages +12 |  | 15 46 47 50 62 63 |  |  |
| `src/script/quests.rs` | 42 |  | 1 | every_function friends map_key +3 |  |  |  |  |
| `src/script/rules.rs` | 149 |  | 4 | aim_escape another_game areas_and_counts +52 |  | 59 60 62 |  | mod |
| `src/script/scenes.rs` | 140 |  | 2 | barks bursts_and_auras cloth +17 |  | 29 43 45 46 47 48 +5 |  |  |
| `src/script/spells.rs` | 92 |  | 4 | bursts_and_auras chasms classes +11 |  |  |  |  |
| `src/script/system.rs` | 22 |  | 3 | every_field every_function saved_music |  |  |  |  |
| `src/script/time.rs` | 24 |  | 1 | curses_and_ways every_action every_field +11 |  |  |  |  |
| `src/script/travel.rs` | 46 |  | 2 | every_function intro roadside +3 |  | 21 26 42 44 49 |  |  |
| `src/script/vars.rs` | 49 |  | 5 | classes corpses every_action +22 | editor-core/workspace | 60 61 62 |  | mcp_build |
| `src/script/windows.rs` | 75 |  | 1 | every_function screens |  |  |  |  |
| `src/script_api.rs` | 694 | 7 | 1 | every_function |  |  |  |  |
| `src/script_refs.rs` | 665 | 9 | 4 |  |  |  |  |  |
| `src/script_ui.rs` | 185 | 3 | 3 | every_action every_field every_function +2 |  |  |  |  |
| `src/settings.rs` | 249 | 3 | 9 | every_field two_games | editor-core/every_command |  |  |  |
| `src/skills.rs` | 1442 | 13 | 8 | bites bursts_and_auras curses_and_ways +12 | editor-core/content |  |  |  |
| `src/skin.rs` | 373 | 4 | 3 | every_function faction_kills fight_menu +1 |  |  |  |  |
| `src/srd/abilities.rs` | 344 | 4 | 18 | areas_and_counts bites bursts_and_auras +45 |  |  |  |  |
| `src/srd/check.rs` | 303 | 6 | 3 | damage | editor-core/content editor-core/workspace |  |  |  |
| `src/srd/combat.rs` | 358 | 10 | 2 |  |  |  |  |  |
| `src/srd/conditions.rs` | 1586 | 17 | 8 | areas_and_counts bites bursts_and_auras +31 | editor-core/content | 01 02 03 04 05 06 +57 |  |  |
| `src/srd/damage.rs` | 165 | 1 | 8 | bites every_field every_function +4 | editor-core/content |  |  |  |
| `src/srd/dice.rs` | 298 | 4 | 28 | aim_escape areas_and_counts attack_clips +49 |  | 21 26 42 44 49 |  | mod |
| `src/srd/encounter.rs` | 296 | 4 | 3 | every_field respawn |  |  |  |  |
| `src/srd/equipment.rs` | 107 | 3 |  | failed_saves faith follow_ups +4 |  |  |  |  |
| `src/srd/magic_items.rs` | 298 | 5 | 2 | twins |  |  |  |  |
| `src/srd/mod.rs` | 70 | 3 | 36 | aim_escape areas_and_counts attack_clips +81 | editor-core/content | 59 60 |  | mod |
| `src/srd/objects.rs` | 165 | 1 | 1 |  |  |  |  |  |
| `src/srd/poisons.rs` | 218 | 1 | 2 | attack_clips time_passes | editor-core/content |  |  |  |
| `src/srd/rules.rs` | 132 | 3 | 1 |  |  |  |  |  |
| `src/srd/statblock.rs` | 940 | 4 | 13 | areas_and_counts bites bursts_and_auras +46 | editor-core/content |  |  |  |
| `src/srd/survival.rs` | 159 | 3 | 1 |  |  |  |  |  |
| `src/srd/traps.rs` | 324 | 1 | 3 | damage every_action every_field +6 |  |  |  |  |
| `src/state.rs` | 1568 | 25 | 42 | areas_and_counts cloth corpses +62 |  | 06 33 45 46 48 50 +3 |  | mcp_build mod |
| `src/state/parts.rs` | 398 |  | 3 |  |  |  |  |  |
| `src/strict.rs` | 234 | 1 |  |  |  |  |  |  |
| `src/structure.rs` | 302 | 3 | 1 |  |  |  |  |  |
| `src/sys.rs` | 250 | 2 | 46 | bad_data bites death +18 | editor-core/content editor-core/workspace engine/editor_play |  |  |  |
| `src/threads.rs` | 47 | 1 | 1 |  |  |  |  |  |
| `src/timers.rs` | 53 | 1 | 1 | screens |  |  |  |  |
| `src/vehicles.rs` | 222 | 3 | 3 | world_paths |  |  |  |  |
| `src/visual.rs` | 985 | 8 | 17 |  | editor-core/content editor-core/workspace |  |  | mcp_build mod |
| `src/worldmaps.rs` | 712 | 8 | 9 | every_action travel vehicles +1 |  |  |  |  |

### `crates/content`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/lib.rs` | 18 |  |  |  |  |  |  |  |
| `src/library.rs` | 1130 | 15 | 6 |  | editor-core/content |  |  |  |
| `src/macsign.rs` | 365 | 2 | 1 |  |  |  |  |  |
| `src/packs.rs` | 552 | 7 | 34 |  | editor-core/content editor-core/every_command editor-core/walkable_interiors +1 |  | 07 08 |  |
| `src/plugins.rs` | 89 | 1 | 1 |  | editor-core/every_command |  |  |  |
| `src/release.rs` | 598 | 3 | 3 |  | editor-core/workspace |  |  |  |
| `src/starter_pack.rs` | 48 | 2 |  |  |  |  |  |  |
| `src/starter_update.rs` | 519 | 7 | 3 |  |  |  |  |  |
| `src/unused.rs` | 393 | 3 | 2 |  |  |  |  |  |

### `crates/editor-core`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `build.rs` | 21 |  |  |  |  |  |  |  |
| `src/along.rs` | 186 | 4 | 1 |  |  |  |  |  |
| `src/art/agent.rs` | 125 |  |  |  |  |  | 09 |  |
| `src/art/convert.rs` | 339 | 2 |  |  |  |  |  |  |
| `src/art/jobs.rs` | 380 |  | 1 |  |  |  |  |  |
| `src/art/meshy.rs` | 182 | 2 |  |  |  |  |  |  |
| `src/art/mod.rs` | 820 | 5 | 2 |  |  |  |  |  |
| `src/assetfiles.rs` | 186 | 3 |  |  |  |  |  |  |
| `src/build.rs` | 1945 | 14 | 2 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/bulk.rs` | 239 | 2 | 1 |  |  |  |  |  |
| `src/chardoc.rs` | 143 | 1 | 1 |  |  |  |  |  |
| `src/cleanup.rs` | 270 | 3 | 2 |  | editor-core/every_command |  |  |  |
| `src/commands.rs` | 1410 | 4 | 31 |  | editor-core/content editor-core/every_command editor-core/workspace +1 |  | 01 02 03 04 05 06 +4 | mcp_build |
| `src/cutscene.rs` | 195 | 2 |  |  |  |  |  |  |
| `src/defs.rs` | 286 | 4 | 28 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/doc.rs` | 405 | 5 | 3 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/encounter.rs` | 290 | 4 | 1 |  |  |  |  |  |
| `src/events.rs` | 670 | 5 | 1 |  |  |  |  |  |
| `src/export.rs` | 455 | 3 | 2 |  | editor-core/workspace |  |  |  |
| `src/exportjob.rs` | 327 | 5 | 1 |  | editor-core/workspace |  |  |  |
| `src/files.rs` | 369 | 6 | 78 |  | editor-core/content editor-core/every_command |  |  |  |
| `src/frame_ops.rs` | 114 | 1 |  |  |  |  |  |  |
| `src/fromfile.rs` | 270 | 3 | 5 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/gamesettings.rs` | 477 | 4 | 3 |  |  |  |  |  |
| `src/graph.rs` | 589 | 2 | 3 |  | editor-core/every_command |  | 04 |  |
| `src/history.rs` | 465 | 4 | 72 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/icons.rs` | 236 | 2 |  |  |  |  |  |  |
| `src/interiorcheck.rs` | 357 | 2 |  |  | editor-core/workspace |  |  |  |
| `src/langs.rs` | 293 | 3 | 2 |  |  |  |  |  |
| `src/lib.rs` | 83 |  |  |  |  |  |  |  |
| `src/libfilter.rs` | 384 | 2 | 1 |  |  |  |  |  |
| `src/library.rs` | 791 | 6 | 11 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/looks.rs` | 186 | 4 | 1 |  |  |  |  |  |
| `src/manual.rs` | 545 | 6 | 5 |  |  |  |  |  |
| `src/mapcmds.rs` | 942 | 1 | 7 |  | editor-core/every_command |  | 01 04 08 |  |
| `src/mapedit.rs` | 1930 | 9 | 17 |  | editor-core/every_command editor-core/workspace |  | 04 08 |  |
| `src/mapops.rs` | 86 |  |  |  |  |  |  |  |
| `src/mcp/coverage.rs` | 159 | 1 |  |  |  |  |  |  |
| `src/mcp/exec.rs` | 396 |  | 30 |  | editor-core/workspace |  | 02 09 | mcp_build mcp_smoke mod |
| `src/mcp/exec_defs.rs` | 1627 |  | 23 |  | editor-core/every_command editor-core/workspace |  | 01 09 11 | mcp_build mod |
| `src/mcp/exec_maps.rs` | 1245 | 4 | 1 |  |  |  | 02 04 08 09 | mcp_build mod |
| `src/mcp/exec_packs.rs` | 220 |  |  |  |  |  |  | mcp_build mod |
| `src/mcp/grid.rs` | 174 | 3 | 1 |  |  |  |  |  |
| `src/mcp/kit.rs` | 155 | 3 | 1 |  |  |  | 09 | mod |
| `src/mcp/mod.rs` | 330 |  | 5 |  |  |  |  | mcp_build mod |
| `src/mcp/patch.rs` | 102 | 2 |  |  |  |  |  |  |
| `src/mcp/play.rs` | 236 | 2 |  |  |  |  |  |  |
| `src/mcp/server.rs` | 198 | 2 | 2 |  |  |  |  |  |
| `src/mcp/tools.rs` | 1304 | 2 | 5 |  |  |  |  |  |
| `src/mcp/watcher.rs` | 305 | 2 | 2 |  |  |  |  |  |
| `src/meta.rs` | 548 | 4 | 6 |  | editor-core/every_command editor-core/workspace |  | 01 02 11 |  |
| `src/modelcheck.rs` | 411 | 5 | 1 |  | editor-core/every_command |  |  |  |
| `src/models.rs` | 824 | 5 | 1 |  |  |  | 08 |  |
| `src/names.rs` | 595 | 5 | 1 |  | editor-core/workspace |  |  |  |
| `src/package.rs` | 88 | 3 | 2 |  |  |  |  |  |
| `src/packjob.rs` | 201 | 2 |  |  |  |  |  |  |
| `src/packs.rs` | 856 | 6 | 6 |  | editor-core/every_command |  | 07 08 |  |
| `src/pixels.rs` | 669 | 7 | 2 |  |  |  |  |  |
| `src/playsaves.rs` | 206 | 9 | 1 |  |  |  |  |  |
| `src/plugins.rs` | 321 | 2 | 2 |  |  |  |  |  |
| `src/problems.rs` | 1737 | 18 | 13 |  | editor-core/every_command editor-core/workspace |  | 01 02 03 05 07 11 |  |
| `src/project_file.rs` | 561 | 7 | 4 |  | editor-core/every_command |  |  |  |
| `src/projectcheck.rs` | 115 | 1 | 1 |  |  |  |  |  |
| `src/quests.rs` | 883 | 5 | 1 |  |  |  |  |  |
| `src/refs.rs` | 340 |  | 16 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/rename.rs` | 320 | 1 | 8 |  | editor-core/every_command editor-core/workspace |  | 01 |  |
| `src/repo_mode.rs` | 85 | 2 |  |  | editor-core/content editor-core/walkable_interiors |  |  |  |
| `src/schedulecheck.rs` | 188 | 2 |  |  | editor-core/content |  |  |  |
| `src/schema.rs` | 1906 | 13 | 8 |  | editor-core/workspace |  |  |  |
| `src/scriptfind.rs` | 88 | 1 |  |  |  |  |  |  |
| `src/scripts.rs` | 585 | 8 |  |  |  |  |  |  |
| `src/search.rs` | 518 | 4 | 12 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/settingsfind.rs` | 203 | 1 | 1 |  | editor-core/every_command |  | 03 |  |
| `src/starter.rs` | 339 | 3 | 2 |  |  |  |  |  |
| `src/structdoc.rs` | 250 | 6 | 1 |  | editor-core/walkable_interiors |  |  |  |
| `src/testsetup.rs` | 208 | 2 | 2 |  |  |  |  |  |
| `src/timeline.rs` | 288 |  | 2 |  | editor-core/every_command editor-core/workspace |  | 01 02 11 |  |
| `src/tours.rs` | 411 | 3 | 1 |  | editor-core/every_command |  |  |  |
| `src/unknownfields.rs` | 436 | 9 | 1 |  | editor-core/content |  |  |  |
| `src/visualedit.rs` | 396 | 4 | 1 |  |  |  |  | mcp_build mcp_smoke |
| `src/words.rs` | 54 | 1 | 6 |  | editor-core/content editor-core/every_command editor-core/workspace |  | 01 02 03 05 07 08 +1 |  |
| `src/workspace.rs` | 620 | 1 | 96 |  | editor-core/every_command editor-core/workspace |  | 01 02 04 05 06 08 +1 |  |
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
| `src/charshop.rs` | 767 | 6 |  |  |  |  |  |  |
| `src/classfeatures.rs` | 398 | 3 | 1 |  |  |  |  |  |
| `src/classlevels.rs` | 194 | 2 |  |  |  |  |  |  |
| `src/cleanupwin.rs` | 162 | 1 |  |  |  |  |  |  |
| `src/definitionpage.rs` | 455 | 1 |  |  |  |  | 01 02 04 05 12 |  |
| `src/defwin.rs` | 234 | 3 |  |  |  |  |  |  |
| `src/dialogpreview.rs` | 131 | 1 | 1 |  |  |  |  |  |
| `src/dragref.rs` | 169 | 4 |  |  |  |  |  |  |
| `src/encounterblock.rs` | 208 | 2 |  |  |  |  | 03 |  |
| `src/findsetting.rs` | 199 | 1 | 1 |  |  |  | 03 |  |
| `src/form/inline.rs` | 308 | 3 | 1 |  |  |  |  |  |
| `src/form/labels.rs` | 275 | 2 | 1 |  |  |  |  |  |
| `src/form/mod.rs` | 289 | 2 | 13 |  |  |  |  |  |
| `src/form/pickers.rs` | 406 | 8 |  |  |  |  |  |  |
| `src/form/plain.rs` | 117 |  | 2 |  |  |  |  | mcp_build |
| `src/form/problems.rs` | 134 | 1 | 1 |  |  |  |  |  |
| `src/form/rows.rs` | 600 | 2 |  |  |  |  |  |  |
| `src/form/summary.rs` | 90 | 3 |  |  |  |  |  |  |
| `src/form/variants.rs` | 83 | 2 |  |  |  |  |  |  |
| `src/gallery.rs` | 398 | 3 | 1 |  |  |  |  |  |
| `src/gamepages.rs` | 395 | 3 |  |  |  |  | 03 05 06 |  |
| `src/graphview.rs` | 526 | 1 | 1 |  |  |  |  |  |
| `src/helpview.rs` | 501 | 5 |  |  |  |  | 01 |  |
| `src/historypage.rs` | 28 |  |  |  |  |  | 01 11 |  |
| `src/homepage.rs` | 186 | 2 | 1 |  |  |  |  |  |
| `src/iconblock.rs` | 222 | 2 |  |  |  |  | 05 09 |  |
| `src/itemshop.rs` | 222 | 2 |  |  |  |  |  |  |
| `src/keys.rs` | 396 | 2 |  |  |  |  |  |  |
| `src/kindpage.rs` | 464 | 3 |  |  |  |  | 02 11 12 |  |
| `src/labels.rs` | 244 | 1 |  |  |  |  |  |  |
| `src/langpage.rs` | 419 | 1 |  |  |  |  | 03 |  |
| `src/layout.rs` | 396 | 4 | 4 |  |  |  | 01 |  |
| `src/layouts.rs` | 118 | 2 | 1 |  |  |  | 01 |  |
| `src/leaving.rs` | 284 | 2 | 2 |  |  |  | 01 |  |
| `src/librarypage.rs` | 924 | 9 | 1 |  |  |  | 01 07 |  |
| `src/logpage.rs` | 93 | 1 |  |  |  |  | 01 |  |
| `src/main.rs` | 599 | 7 |  |  |  |  | 01 02 03 04 05 06 +6 |  |
| `src/mapview/acts.rs` | 237 | 1 |  |  |  |  |  |  |
| `src/mapview/along.rs` | 217 | 3 |  |  |  |  |  |  |
| `src/mapview/bar.rs` | 253 | 2 |  |  |  |  |  |  |
| `src/mapview/draw.rs` | 869 | 2 |  |  |  |  |  |  |
| `src/mapview/input.rs` | 785 | 2 |  |  |  |  |  |  |
| `src/mapview/inspector.rs` | 667 | 8 |  |  |  |  |  |  |
| `src/mapview/mod.rs` | 702 | 5 | 8 |  |  |  |  |  |
| `src/mapview/outliner.rs` | 353 | 3 |  |  |  |  |  |  |
| `src/mapview/panels.rs` | 293 | 3 |  |  |  |  |  |  |
| `src/mapview/press.rs` | 247 |  |  |  |  |  |  |  |
| `src/menus.rs` | 368 | 3 |  |  |  |  |  |  |
| `src/modelshop.rs` | 826 | 7 |  |  |  |  |  |  |
| `src/namespage.rs` | 204 | 2 |  |  |  |  | 01 02 03 04 05 06 +5 |  |
| `src/nav.rs` | 131 | 1 |  |  |  |  |  |  |
| `src/nodesview.rs` | 793 | 2 |  |  |  |  |  |  |
| `src/offscreen.rs` | 134 |  | 1 |  |  |  |  |  |
| `src/overview.rs` | 190 | 2 |  |  |  |  | 11 |  |
| `src/packspage.rs` | 1133 | 3 | 1 |  |  |  |  |  |
| `src/pagewords.rs` | 447 |  | 2 |  |  |  | 01 02 03 04 05 06 +5 |  |
| `src/palette.rs` | 145 |  | 1 |  |  |  | 01 03 |  |
| `src/pick.rs` | 152 |  | 5 |  |  |  |  |  |
| `src/pictures.rs` | 86 | 1 |  |  |  |  |  |  |
| `src/pixeledit.rs` | 709 | 4 | 1 |  |  |  | 05 |  |
| `src/play.rs` | 834 | 3 | 1 |  |  |  | 06 |  |
| `src/playmessages.rs` | 187 | 2 |  |  |  |  |  |  |
| `src/pluginspage.rs` | 356 | 2 |  |  |  |  | 03 07 |  |
| `src/prefs.rs` | 272 |  | 3 |  |  |  | 01 |  |
| `src/problemspage.rs` | 181 | 2 |  |  |  |  | 01 |  |
| `src/propshop.rs` | 1147 | 7 |  |  |  |  |  |  |
| `src/publish.rs` | 478 | 5 |  |  |  |  | 01 02 03 04 05 06 +5 |  |
| `src/questshop.rs` | 261 | 2 |  |  |  |  | 02 03 05 |  |
| `src/scene.rs` | 731 |  | 1 |  |  |  |  |  |
| `src/scriptedit.rs` | 929 | 7 |  |  |  |  | 05 |  |
| `src/settingspage.rs` | 93 |  |  |  |  |  | 01 03 07 11 |  |
| `src/setupwin.rs` | 230 | 2 |  |  |  |  | 03 06 11 |  |
| `src/sheet.rs` | 1211 | 10 |  |  |  |  |  |  |
| `src/shell.rs` | 2950 | 13 | 20 |  |  |  | 01 03 05 06 07 10 |  |
| `src/spellshop.rs` | 186 | 2 |  |  |  |  |  |  |
| `src/statblock.rs` | 283 | 2 |  |  |  |  |  |  |
| `src/subclasses.rs` | 302 | 2 |  |  |  |  |  |  |
| `src/thumbs.rs` | 499 | 2 | 12 |  |  |  |  |  |
| `src/timeline.rs` | 323 | 1 |  |  |  |  |  |  |
| `src/titlepreview.rs` | 192 | 3 |  |  |  |  | 03 |  |
| `src/toasts.rs` | 211 |  | 1 |  |  |  |  |  |
| `src/tourpanel.rs` | 324 | 2 |  |  |  |  | 03 |  |
| `src/windows.rs` | 261 | 3 | 55 |  |  |  |  |  |
| `src/windowwords.rs` | 846 | 1 |  |  |  |  | 01 02 03 04 05 06 +6 |  |
| `src/words.rs` | 202 |  | 5 |  |  |  | 01 02 03 04 05 06 +6 |  |
| `src/worlddoc.rs` | 767 | 5 | 1 |  |  |  | 04 |  |
| `src/worldview.rs` | 622 | 3 |  |  |  |  | 04 |  |

### `crates/game`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/main.rs` | 562 | 4 |  |  |  | 01 02 03 04 05 06 +57 |  |  |
| `src/words.rs` | 821 | 1 |  |  |  | 01 02 03 04 05 06 +57 |  |  |

### `crates/gfx`

| File | lines | unit | others | play | integration | stages | walk | agent |
|---|---:|---:|---:|---|---|---|---|---|
| `src/audio.rs` | 304 | 2 | 19 |  |  |  |  |  |
| `src/batch.rs` | 619 |  | 2 |  |  |  |  |  |
| `src/camera.rs` | 284 | 1 | 5 | every_action every_function lit_panes +1 |  |  |  |  |
| `src/color.rs` | 272 | 1 | 35 | bursts_and_auras creator_casters every_function +7 | editor-core/content | 02 57 |  |  |
| `src/conf.rs` | 32 |  | 5 |  |  |  |  |  |
| `src/gpu.rs` | 255 | 1 | 3 |  |  |  |  |  |
| `src/input.rs` | 263 |  | 3 | bad_data chasms click_walk +57 |  | 02 03 04 05 06 07 +47 |  |  |
| `src/lib.rs` | 341 | 1 | 24 | (common) headless two_games +1 | engine/editor_play |  |  | mcp_build mcp_smoke mod |
| `src/logging.rs` | 41 |  | 1 |  |  |  |  |  |
| `src/material.rs` | 402 | 1 | 4 |  |  |  |  |  |
| `src/math.rs` | 6 |  | 5 |  | editor-core/every_command editor-core/workspace |  |  |  |
| `src/models.rs` | 26 |  |  |  |  |  |  |  |
| `src/prelude.rs` | 17 |  | 13 | bad_data bestiary chasms +69 | editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/rand.rs` | 32 |  | 1 | two_games |  |  |  |  |
| `src/rect.rs` | 162 | 1 | 41 | bestiary cutscene_pointer furniture +7 | editor-core/every_command editor-core/walkable_interiors editor-core/workspace |  |  |  |
| `src/scene.rs` | 996 |  | 2 | first_frame |  |  |  |  |
| `src/shapes.rs` | 421 |  | 1 | lit_panes unseen_frames |  |  |  |  |
| `src/text.rs` | 605 |  | 2 |  |  |  |  |  |
| `src/text/atlas.rs` | 169 | 1 |  |  |  |  |  |  |
| `src/texture.rs` | 897 | 7 | 15 | (common) asked_only formation_window +8 |  |  |  | mod |
| `src/time.rs` | 79 |  | 5 | (common) | engine/editor_play |  |  |  |
| `src/window.rs` | 620 | 1 | 1 | headless hud_pointer lit_panes +2 |  |  |  |  |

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
| `src/dist.rs` | 379 | 2 |  |  |  |  |  |  |
| `src/main.rs` | 301 | 6 | 1 |  |  |  |  |  |

## 2. What nothing names

### Source files with 200+ lines that no test of any kind reaches (7)

After each: the files whose code (tests aside) calls into it by these names, *reached* ones first (a `*`): with one of those the file is very likely run through it, without being named by a test.

- `crates/engine/src/building/parts.rs` (851): `engine/src/building.rs` *, `engine/src/building/field.rs`
- `crates/engine/src/runtime/turns/ai.rs` (475): `engine/src/runtime/area_ways.rs` *, `engine/src/runtime/areas.rs` *, `engine/src/runtime/chasms.rs` * +29
- `crates/engine/src/runtime/turns/orders.rs` (300): `engine/src/runtime/turns/ai_cast.rs` *, `engine/src/runtime/turns/attack.rs` *, `engine/src/runtime/turns/auras.rs` * +6
- `crates/engine/src/building/field.rs` (256): `engine/src/building.rs` *, `engine/src/building/doorway.rs` *, `engine/src/building/look.rs` * +3
- `crates/studio/src/mapview/press.rs` (247): `studio/src/mapview/input.rs` *, `studio/src/mapview/mod.rs` *
- `crates/engine/src/render/model/clothed.rs` (206): `engine/src/render/model/info.rs` *, `engine/src/render/model/mod.rs` *, `engine/src/render/model/posed.rs` *
- `crates/engine/src/runtime/turns/ending.rs` (201): `engine/src/runtime/chasms.rs` *, `engine/src/runtime/combat.rs` *, `engine/src/runtime/entermap.rs` * +4

### Script functions no `.rhai` file, play test, stage or manual example calls (1 of 324)

Defined in the table of `crates/engine/src/script_api.rs` (the line in brackets).

- **Not called by a unit test either (1):** `cancel_quest` (631)
- **Called by unit tests only (0):** none

### Autoplay words no test, stage, script or document uses (0 of 78)

Defined in `crates/game/src/words.rs`.

- none (the manual's `17-testing.md` names every word: a test sees to it)

Only documents name them, nothing runs them (8): `bagtab`, `clickenemy`, `crit`, `desc`, `hoverpx`, `mapbtn`, `rhold`, `slotdrag`.

### `status` fields no test or stage reads (0 of 224)

Written in `crates/engine/src/runtime/status.rs` (the line in brackets), or by the part it calls (the file after it). * = a unit test reads it.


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

- **Action** (0 of 125): none
- **Cond** (13 of 31):
  - `Attuned` (unit tests)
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
- **TriggerOn** (3 of 25):
  - `Fell` (nowhere)
  - `TrapDisarmed` (nowhere)
  - `TrapSprung` (nowhere)
<!-- map:end -->
