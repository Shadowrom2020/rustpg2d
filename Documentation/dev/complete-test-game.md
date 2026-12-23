# The complete test: the game

Part 1 of the roadmap item *The complete test* (0.45.0): the example played by scripted runs
(`scripts/playthrough/`, its README says how). Run on 2026-12-23 on the debug build of the branch
as made from `develop` (after 0.44.0-beta.1), Linux, the graphics card, off screen at 1280 x 720.
A whole run from a fresh copy: 34 stages, 255 checks passed, 0 failed, 261 s.

A passing stage says that its `status` checks held, not that nothing is wrong: several findings
below show up in runs that pass. The pictures were looked at, mostly as contact sheets at a third
to two thirds of their size, so small text was only checked where a finding was suspected. Nothing
was mended: no Rust code and no content changed.

Pictures of the findings: `target/kept-pictures/complete-test-game/` of the main checkout
(untracked).

## Covered

| Area | Covered | By stage | Not covered |
|---|---|---|---|
| Maps (33) | all, teleported to and pictured; village, house, forest, mill, chapel, tavern, shop and a few more also played | 11 to 14 | walking through most doors and map edges |
| Quests | Strange Lights, Pest Control, Hot Soup, Lost Cat completed; the honey offering, Herbal Remedy, Festival Bread taken | 03, 05, 07 to 10 | completing the last three; Home in Emberbrook, Elven Trust, Tavern Rumours |
| Ending | the credits from the title | 25 | no end of the story was looked for or reached |
| Shops | Tilda (buy, sell, filter, bag), Brom, Wren, Greta | 04, 26 | Finn, Hal and Beth, Jorun, Ansel, Oswin, the wild herbalist, the dock tavern |
| Fights | rat den (by hand and AI), cart outlaws, goblin camp, wolf hollow, bandit chief, mine rats, troll, bats and spiders, road encounter | 06, 18 to 21 | ship deck, the wilds' spawners and orc camp, the spider lair, reactions and opportunity attacks by hand, knock out, the hero's death |
| Party life | built in the builder, played, a member dead, carried, raised; sent to wait, found, taken back; leader | 02, 06, 15, 16, 22 | a revival spell, a second temple, own formations by dragging, walking one alone apart from a short use |
| Growth, rest, craft | level 1 to 4 with every window, short rest, the alchemy window | 07, 17, 22 | long rest, inns, level 5 and above, a craft that succeeds, the other stations, gathering, fishing |
| Travel | map screen, road journey with encounter and storm, passage to Gull Isle | 21 | vehicles, the way back, fleeing, camps |
| Windows and menus | title, creator, builder, character, sheet, spells, journal (all tabs), map, formation, companion, shop, alchemy, rest, level-up, loot, pause, save, load, achievements, village life, options, controls, photo mode, credits | 01, 02, 10, 15, 22 to 26 | saving into a new slot, deleting a save, taking a photo's file, rebinding a key, *Reset* rows, the quit questions |
| Settings | every row of the four tabs changed once, read back after a restart | 23, 24 | every choice of a row |
| Save and load | a quick save after each story stage and loading it in the next, Continue from the title, the load list | all, 25 | loading a chosen slot from the list |
| Languages | de, es, fr, it, ja, pl, pt-br, ru, zh-hans: title, character window, shop, dialog, choice, fight HUD; no missing glyphs (`missing_glyphs=0`) | 26 | other windows per language; text size *Larger* per language |
| Other play | | | swimming, climbing, jumps, chasms, traps, lock picking, stealth, casting outside fights, plants and decorating |

## Findings

Severity: **medium** = a player loses something or is stopped; **low** = wrong or ugly but play
goes on.

| No. | Severity | What | How to reproduce | Expected / happened | Picture |
|---|---|---|---|---|---|
| G1 | low | Class feature texts end with a stray "(text)" | 01, the creator's Class step (Fighting Style); 17, the sheet. 16 occurrences in `defs/classes.ron`, the same in the starter library | rules text / "... another one (text)." | `G1-text-suffix.png` |
| G2 | low | Speech bubbles cover each other and run under the clock | 03 (village square), 14 (dock tavern) | readable bubbles / one over another; one behind the date | `G2-overlapping-barks.png`, `G2-bark-under-clock.png` |
| G3 | low | The east gate's lock window is titled with the prop's technical name | 05, right-click the gate | "Gate" / "Vertical Double Gate" | `G3-gate-technical-name.png` |
| G4 | low | A right-click order still pending when a fight starts is carried out after it | 06 with `rclick 8 34` instead of `click 8 34` | the order is dropped / after winning, Edda's chat opens by itself | `G4-talk-after-fight.png` |
| G5 | medium | A game saved inside a cleared encounter zone (`respawn: OnEnter`) starts the fight again on loading | stage 06 without its last teleport (save in the forest's rat den), then load | a quiet loaded game / the rats are back and attack; Fenwick went down on load | none |
| G6 | low | The held greatsword sticks out level in front of the figure, through things | 05, 07 | carried clear of the body and the scenery / a long bar ahead of the hero | `G6-greatsword.png` |
| G7 | medium | Whoever stands behind the green bread stall can't be seen or clicked; the stall doesn't fade for them | village, 08:00 to 12:00, `talkto mira` (tile 34,24 / 36,23) | the quest giver is seen and clicked / the click lands on the stall (the baker's lines, or "No one is tending the bread stall right now.") | `G7-mira-behind-stall.png` |
| G8 | medium | A party member's chat asks "Send X to wait at a tavern?" with *Yes* preselected | talk to a member, press E through the line and again | the harmless answer is preselected, or a confirmation / two presses of E send the member away (happened twice while writing the stages) | `G8-party-chat-default.png` |
| G9 | low | A click on a small animal picks the party member standing a tile below it | 10, `talkto biscuit` in the mill | Biscuit / Milo's chat | `G9-click-picks-member.png` |
| G10 | low | Toasts are drawn over open windows and hide their text | 17 (sheet), 23 (options) | windows stay readable / "level 3!" and achievement cards across the text | `G10-toasts-over-sheet.png` |
| G11 | medium | The spells of the hero's feat (Magic Initiate: Light, Sacred Flame, Cure Wounds) can't be cast outside a fight, and the Spells tab says "Your class casts no spells." | 22: `press c; wintab spells`, and `bar class` | listed and castable (a healing spell out of a fight) / *Only in a fight*, the tab empty | `G11-feat-spells-only-in-fight.png` |
| G12 | low | The *Show FPS* counter is drawn over the calendar's date | 23, then 24 | two places / one on the other | `G12-fps-over-date.png` |
| G13 | low | In German the controls list keeps English key names (Left, Right Shift, Up, Down), and after switching language the calendar's date stays English until a load | 23, *Sprache* then *Steuerung...* | German / mixed | `G13-german-controls.png` |
| G14 | low | The achievements list counts its two buttons as entries ("1-7 of 12" under "4/10") | 25 | "of 10" / "of 12" | `G14-achievements-count.png` |
| G15 | low | The fight's line of movement, Action, Bonus and Reaction has no backing and can't be read over bright ground | 21 or 26, the road fight on the Wayside | readable / yellow on sand | `G15-action-line-on-sand.png` |
| G16 | low | The level-up window's *Done* button is a flat navy box, unlike the other buttons of the skin | 17 | the skin's button / navy | `G16-done-button.png` |

Smaller things seen, not looked into: the elder is "Elder" in the soup's dialog and "Elder Rowan"
elsewhere; Tilda's portrait doesn't look like the picture of her shown on the first visit.

## Hooks needed (a script can't see or do it)

| No. | What |
|---|---|
| H1 | `talkto NAME` says nothing when its right-click lands on something else or the target is off screen; a script only notices by the dialog that never came. |
| H2 | No word clicks a slot of the loot window by what it holds; taking a body used a screen point (`clickpx 535 303`, stage 15). |
| H3 | `status` has `image=` and `pictures=[]`, both empty while a `ShowImage` picture is on screen (stage 04, Tilda's first visit). |
| H4 | `bar ENTRY` / `barpick K` act although the pause menu is open (the short rest window opened over it), so a script that lost track goes on as if nothing happened. |
