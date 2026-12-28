# The complete test: the editor

Part 2 of *The complete test* (ROADMAP.md, *0.45.0: A firm base*): the editor tried on purpose,
2026-12-23, on `develop` at `c39b7848`. The walk that does it runs again:
`scripts/editor-walk/run.sh WORK` (see `scripts/editor-walk/README.md`). The findings
below were as described on that day; all were fixed on 2026-12-23, each says how.

Run on: Linux, the NVIDIA card, the editor's windows on a headless `mutter` (Wayland) the walk
starts itself. The pictures of the findings are kept in
`target/kept-pictures/complete-test-editor/` of the main checkout (not committed).

## Findings

Severity: **high** = work can go to the wrong place or be lost; **medium** = says something wrong or
says nothing where the creator needs it; **low** = looks wrong, unhelpful, or a gap in the script.
Each has a check in the walk (stage given), unless said: since the fix a `FAIL` there says it is back.

### E1. A transition whose first side was undone leaves the editor on the wrong map (high)

- **Reproduce** (stage 04): `map.new walk 30 20 grass`; Zones tool, kind Transition, drag a zone on
  *walk*; `edit.undo`; `map.open village`; Zones tool, Transition, drag a zone; then `map.place prop
  chest 10 10` (or the *Map* menu's commands).
- **Expected:** after the undo nothing waits for another side; the village's zone is the first side.
- **Happened:** the bar still says "walk: transition_1 waits for its other side". The drag on the
  village says `walk has no zone "transition_1"` and leaves *walk* as the map being worked on while
  the *village* tab is in front (`status`: `focus=map:village map=walk`). The next command placed the
  chest on *walk*, unseen. Opening the village again (`map.open village`) puts it right. The new
  village zone stays, linked to nothing. `Workspace::link_transitions`
  (`editor-core/src/world.rs`) returns early without opening the map it came from.
- **Pictures:** `E1-link-waits.png`, `E1-wrong-map.png`.
- **Fixed** 2026-12-23: an undone, deleted or renamed first side waits no more
  (`Workspace::transition_waits`); `link_transitions` checks both zones before it changes either and
  always returns to the map worked on; the zone just drawn is then the first side.

### E2. `mapzone` cannot name a kind of two words (low, hook needed)

- **Reproduce** (stage 04): `mapzone Fishing spot`, then drag.
- **Expected:** the Fishing spot kind. **Happened:** `"Fishing" is not a kind of zone` (quotes do not
  help); the same for *World exit*. The walk clicks the panel's button instead.
- **Fixed** 2026-12-23: `mapzone` takes every word up to an ending `round` as the kind.

### E3. The Project browser's filter has no name (low, hook needed, accessibility)

- **Reproduce** (stage 11): `labels Filter`. **Expected:** a text field with a name, as every
  control should have. **Happened:** none; the script (and a screen reader) can only reach it by
  place.
- **Fixed** 2026-12-23: it is called *Filter the project*, the filter over a kind's cards *Filter
  the items* (and so on).

### E4. After a run through the find bar Ctrl+Z no longer takes typing back (low)

- **Reproduce** (stage 05): `tab script:main.rhai`; `clickon The script`; `press ctrl+end`; type a
  line; `press ctrl+z`, `press ctrl+y`; `find open WORD`, `find next`, `find all`, `find case on`,
  `find hit 1`, `find prev`, `find close`; `clickon The script`; `press ctrl+z` twice.
- **Expected:** the typed line is taken back. **Happened:** it stays; at least once the toast said
  `Undo: nothing to undo`. Each part alone works; which combination does it was not narrowed down,
  and it was not tried by hand.
- **Picture:** `E4-undo-after-find.png`.
- **Fixed** 2026-12-23: two faults of the script's tab. (1) A click right after the find bar closed
  hit the space below the last line, for the view glides down to the end of the text as it grows; the
  text then had no keyboard and Ctrl+Z was the project's undo ("nothing to undo"). A click below the
  last line is one into the text now, at its end. (2) egui's text field counts each place of the
  cursor (a click, what the find bar chose) that lasts a second as a step of its own, so Ctrl+Z
  stepped through those with the text unchanged; it now goes on to the nearest step with another text.

### E5. A call of a function that does not exist is not reported (medium)

- **Reproduce** (stage 05): add `fn walk_calls() { no_such_function() }` to `main.rhai`, save,
  `check.problems`. **Expected:** a problem at its line. **Happened:** "no problems" on the script's
  tab and 0 errors in the project check; it fails only in play. The manual (*Writing scripts in the
  editor*) promises only compile errors and unknown ids, so this is a gap, not a broken promise.
- **Picture:** `E5-unknown-call.png`.
- **Fixed** 2026-12-23: such a call is an error in the script's tab, the project check and
  `check_script` (`script_refs::unknown_calls`: known are the project's scripts, its enabled
  plugins, the script API and Rhai's own functions).

### E6. The Play tab's Console spreads an error line's words apart (low)

- **Reproduce** (stage 06, picture only, no check): Play tab, Console, run `no_such_thing()`.
- **Expected:** the line set as the others. **Happened:** wide gaps between the words of the red
  line.
- **Picture:** `E6-console-spaced.png`.
- **Fixed** 2026-12-23: the Console and the errors beside it are laid out from the left; egui's
  columns justify their lines.

### E7. Installing a pack says "0 added, 0 already present" (low)

- **Reproduce** (stage 07): share `item potion` and `spell fireball` of the example as a pack, then
  `packs file PACK`, `packs same keep`, `packs install` into a library that has the starter set.
- **Expected:** what was there already is counted (the look before says `0/7/1`: 7 the same, 1
  differing). **Happened:** `Installed Walk pack 1.0.0: 0 added, 0 already present`.
- **Fixed** 2026-12-23: what was there the same is counted, what is there with other content is
  named (`MergeReport::kept_own`).

### E8. `mcp_smoke` fails one check on a copy of the example (low, the test client)

- **Reproduce** (stage 09): `mcp_smoke PORT headless` on a copy of `example_project`, as its own
  doc comment says. **Expected:** all PASS. **Happened:** `FAIL library_add of everything the filters
  pick: nothing of the library fits that the project hasn't yet` (the example has every level 3
  spell). The smoke run only walks it on `mcp_build`'s game, where it passes.
- **Fixed** 2026-12-23: the check's fault, not the example's: `library_add` rightly refuses when the
  project has them all, and `mcp_smoke` expects that then.

### E9. A filter that finds nothing leaves an empty heading (low)

- **Reproduce** (stage 11): type `zzzz` into the Project browser's filter. **Expected:** "nothing
  matches" or the like. **Happened:** one collapsed heading *Game* and nothing else.
- **Picture:** `E9-filter-nothing.png`.
- **Fixed** 2026-12-23: *Nothing in the project matches "zzzz".* and no empty heading; scripts,
  *World view* and *Flags and variables* are found on their own too.

### E10. F1 on seven settings pages opens the top of chapter 5 (medium)

- **Reproduce** (stage 11): `tab settings:rules`, F1 (`help topic`); the same for Hero & party,
  World, Look & feel, Title & menus, Languages, Scripts & plugins. **Expected:** help about that
  page. **Happened:** `05-database.md`, *5. Definitions*. Game and Sound open their own parts.
- **Picture:** `E10-help.png`.
- **Fixed** 2026-12-23: each settings page has its part of the manual (`help_topic`; a test goes
  over all pages). *Look & feel* and *Title & menus* stay in chapter 5, at their own sections.

### E11. History does not say which definition a tag or a deletion was of (low)

- **Reproduce** (stage 11): `meta.tag item potion walk`, `defs.delete item apple force`, History tab.
- **Expected:** the item named, as for a changed field ("Potion of Healing: Value").
  **Happened:** "Tag · definitions", "Delete definition · definitions".
- **Picture:** `E11-history.png`.
- **Fixed** 2026-12-23: the step is named by the definition: *Potion of Healing: tag "walk"*,
  *Apple: deleted*.

### E12. The Overview's text is cut off in a small window (low)

- **Reproduce** (stage 11, picture only): `size 900 600` on the Overview. **Happened:** the tour
  descriptions run out of the panel ("...talk to them in the gam").
- **Picture:** `E12-overview-small.png`.
- **Fixed** 2026-12-23: the tours' rows wrap.

### E13. 3D model cards repeat the same names (low)

- **Reproduce** (stage 11, picture only): `tab kind:model`. **Happened:** many cards read `Slim`,
  `Strong`, `Heavy` with nothing to tell them apart without opening or hovering.
- **Picture:** `E13-model-cards.png`.
- **Fixed** 2026-12-23: cards whose name several have show the id under it.

### E14. The test setup takes a party member that does not exist (low)

- **Reproduce** (stage 11): `testsetup party nobody_at_all on`, *Test setup*. **Expected:** refused,
  or marked as unknown. **Happened:** `party1`, shown as any companion; no warning.
- **Picture:** `E14-testsetup.png`.
- **Fixed** 2026-12-23: `testsetup party` refuses a name nobody on the maps has, the window marks
  one.

### E15. A new game made with the home screen's defaults starts with a warning (low)

- **Reproduce** (stage 11): `project new PATH`, `check.problems` (the home screen has *Players make
  their own character* unticked by default). **Expected:** 0 warnings in a game just made.
  **Happened:** 1 warning, the player's character has no class and no stat block.
- **Picture:** `E15-new-project.png`.
- **Fixed** 2026-12-23: the hero of the basics is a level 1 fighter with a stat block; the class
  comes along from the library.

### E16. An export whose AppImage failed counts as done (medium)

- **Reproduce** (stage 10): Publishing page, Linux + AppImage, without the AppImage runtime cached
  and no network, *Export*. **Expected:** said as failed, where it is seen. **Happened:** `status`
  says `result=done`; the status bar names the Linux folder only; the red line "AppImage failed:
  could not download ..." is below the edge of the page in a 1280 x 800 window.
- **Picture:** `E16-appimage-failed.png`.
- **Fixed** 2026-12-23: the export ends as failed, its first line says which package and why, and
  the page scrolls to it once.

### E17. `mapbuild level up NAME` takes only the first word of the name (low, script)

- **Reproduce** (no check): `mapbuild level up Walk attic`; `status` shows `build=level:...:up:Walk`.
- **Fixed** 2026-12-23: the name is every word after `up` / `down`.

### E18. A plugin's whole-number parameters are shown with a decimal (low)

- **Reproduce** (stage 03, picture only): *Scripts & plugins* of the example: *Days per season*
  `28.0`, *Quests shown at most* `5.0`.
- **Picture:** `E18-plugin-parameters.png`.
- **Fixed** 2026-12-23: whole numbers are written as such.

### E19. not used

### E20. `help open FILE` leaves the Help tab behind (low, script)

- **Reproduce** (stage 11): from the Overview, `help open 01-getting-started.md`; `status` keeps
  `focus=overview`, so a `shot` shows the Overview. `help open` needs `tab help` after it.
- **Fixed** 2026-12-23: it brings the Help tab in front.

### E21. `names open flag NAME` reports a name that does not exist as opened (low, script)

- **Reproduce** (stage 11): `names open flag nobody_at_all`: `open=flag:nobody_at_all`.
- **Fixed** 2026-12-23: it says `not opened: there is no flag "..."`.

Also seen, not counted: `pick 99` prints nothing; the game *Own window* starts goes on running after
the editor has quit (the walk stops it); the example has three sounds and a texture that nothing
uses (the clean-up offers them).

## Coverage

"Stage" is the file of `scripts/editor-walk/stages/`: 01 shell, 02 kinds, 03 pages, 04 map,
05 events, 06 play, 07 library, 08 commands, 09 agents, 10 exports, 11 findings, 12 words, 13 clips.

### Pages and tabs

| Page or tab | Stage | Note |
|---|---|---|
| Home screen, Overview, Project browser, Go to anything, command palette | 01 | |
| Problems, History (undo / redo), Help and F1, themes, UI scale, window layout, torn-off tabs | 01 | |
| Preferences, Log | 01 | opened; not every preference changed |
| Settings: Game, Hero & party, Rules, World, Look & feel, Title & menus, Sound, Languages, Scripts & plugins | 03 | one or a few settings changed and undone on each; not every field |
| Flags and variables, factions, hooks, start, clean-up, tours, test setup, encounter, watch, New..., dropped file, delete and rename windows | 03 | |
| Generate art | 03, 09 | with `RUSTPG_MESHY_FAKE`; no real request |
| AI agents | 03, 08 | server started and stopped; no tool call over the window's server |
| Publishing | 10 | |
| Library tab, packs, Share window, sources | 07 | |
| World view, a world map's tab | 04 | |
| Map tab, structure tab, events graph | 04 | |
| Script tab, visual script tab, timeline, dialog preview | 05 | the dialog preview only through `status` and the picture |
| Play tab | 06 | |

### Definition kinds (`Tab::Kind`)

Cards, list, one definition opened, one field changed, saved, checked and undone (files byte for
byte as before), stage 02: texture, item, prop, character, sound, quest, structure, spell, recipe,
achievement, race, model, material, scatter, skin, common_event, background, class, disease,
cutscene, animation, visual_script, world_map, vehicle, feat, god. `font`: cards and list only (the
example defines none). Table view: item, character, spell, sound.

### Map tools

| Tool | Stage | Note |
|---|---|---|
| Select (by name, drag, region, duplicate, delete, turn, hide, lock, copy, paste, cut, route, stops, row, column) | 04 | row and column only run, result not checked |
| Terrain (brush, line, rectangle, circle, ellipse, fill, erase, pick) | 04 | smooth and Water's way: run, not checked for an effect |
| Place (character, prop, item, structure, scatter, along a line, search) | 04 | |
| Build (walls, door in a wall, room, round room, house, round house, roof, window, save as structure, level) | 04 | the level: only that the tool takes a room's floor; no new map was checked |
| Zones (all eleven kinds, round, move) | 04 | two kinds also through the panel |
| Collision; what is shown; view and zoom; Outliner; Inspector; *Try it*; `mapshot` | 04, 05 | |
| New map, resize, delete with undo, the refusals | 04 | |

### Script words

Every word of `run_script` (the table in `words.rs`) is used at least once:

| Words | Stage |
|---|---|
| wait, status, shot, quit, where, labels, clickon, click, press, type, size, goto, tab, project | all |
| above, closeothers, closetab, closewindow, crumbs, keys, layout, leave, log, menubar, palette, panel, pick, pin, unpin, prefs, tearoff, tearback, windows, windowshot, back, forward, help | 01 |
| field, setting | 02, 03, 06, 07 |
| agents, art, cleanup, defask, dropfile, encounter, factions, find, findsetting, hooks, lang, names, new, plugins, publish, start, testsetup, titlepreview, toasts, tour, watch | 03, 05, 07, 10 |
| maptool, mapclick, mapdrag, maphover, mapview, mapopt, mapplace, mapalong, mapzone, mapground, mapbuild, mapselect, mapact, mapshot, graph, worldclick, worlddrag, worldplace, worldmap | 04 |
| anim, char, icon, itemshop, model, nodes, pixels, prop, quest, sound, spell, texture, timeline, hover, wheel | 05 |
| key, keyhold, pause, resume, play, playkeep, playstep, playspeed, playflag, playvar, playstate, playinspect, playconsole, playerrors | 06 |
| library, packs, pickanswer | 07 |
| allfields, bulk, hoveron, drag, draghold, dragrelease, maprelease | 12 |

Used is not the same as covered: a word's sub-words were not all run.

### Commands (`editor-core/src/commands.rs`)

Stage 08 reads the lists of `crates/editor-core/tests/every_command.rs` (113 commands) and runs each
once through the window: every one of `UNDONE` and `UNCHANGED`, and of `NOT_RUN` `file.close_project`,
`map.new`, `map.hide`, `map.show`, `map.lock`, `map.unlock`, `assets.render_prop`,
`assets.render_icons`, `assets.compact_models`, `agent.start`. `packs.share`, `packs.install` and
`packs.get` run in stage 07 (share and install through the window; `packs.get` against a source that
does not answer). Left to the test alone: `map.level` (stage 04 uses the Build tool's *Level*).
Whether undo restores the files byte for byte is checked by the test, not by the walk.

### The agent server

`mcp_build ... walk` (81 PASS) and `mcp_smoke` on the example (30 PASS), without a window.
The server has 87 tools, the manual's chapter names the same 87. The examples call 45; stage 09
calls the other 42 once each: add_trigger, art_apply, art_jobs, art_redo, art_result, art_settings,
clear_region, compact_models, def_template, delete_def, delete_file, delete_map, edit_frames,
edit_world_map, encounter_difficulty, erase_objects, events_reference, fields, find_usages, fit_rig,
generate_art, get_def, get_object, import_model, kit_build, list_defs, list_scripts, model_check,
model_info, model_sheet, place_objects, read_script, redo, remove_entity, remove_zone, rename_file,
scale_encounter, scripting_api, set_collision, share_model_clips, texture_colors, update_entity.
Once each with one set of arguments; several only to their refusal (`kit_build`: no kit in a scratch
run; `delete_def`, `delete_file`, `remove_zone`). The art tools ran against the fake.

### Exports

| Kind | Stage 10 |
|---|---|
| Linux folder, zip | built (2928 files, 496 MB), the exported game started twice (title; a map), quit, pictures |
| Flatpak bundle | built; not installed or run |
| AppImage | not built: its runtime is a download, which the walk blocks; that the export is said as failed is checked (E16) |
| Windows, macOS | only that the page says the runner is missing; not exported |
| Cancel | run |

## Not covered

- Every field of every form, every condition and action of an event sheet, every preference.
- Dragging things by the mouse from the library or the browser onto maps and fields, folders by drag,
  tabs dragged between windows, carrying an asset over another window.
- File dialogs (a scripted run answers them, none was opened).
- A library filled by an older starter offered the newer one (the update view with something in it).
- *Own window* refusing a game binary of another build.
- Tool calls over the window's agent server, `screenshot_editor` in a window.
- X11, a software renderer, a small screen other than 900 x 600, a very big project.
- Anything by hand: all of it was scripted.
