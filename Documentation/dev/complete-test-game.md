# The complete test: the game

Part 1 of the roadmap item *The complete test* (0.45.0): the example played by scripted runs
(`scripts/playthrough/`, its README says how). Run on 2026-12-23 on the debug build of the branch
as made from `develop` (after 0.44.0-beta.1), Linux, the graphics card, off screen at 1280 x 720.
The first pass (stages 01 to 26) ran whole with 255 checks passed, 0 failed, 261 s; the second (27 to
57) added what it had left out. A whole run of all stages from a fresh copy: 65 stages, 475 checks passed, 0 failed, 644 s (twice before that run, a few stages failed on where villagers stood, since changed).

A passing stage says that its `status` checks held, not that nothing is wrong: several findings
below show up in runs that pass. The pictures were looked at, mostly as contact sheets at a third
to two thirds of their size, so small text was only checked where a finding was suspected. Nothing
was mended: no Rust code and no content changed.

Pictures of the findings: `target/kept-pictures/complete-test-game/` of the main checkout
(untracked).

## Covered

| Area | Covered | By stage | Not covered |
|---|---|---|---|
| Maps (33) | all teleported to and pictured; village, house, forest, mill, chapel, tavern, shop, mine, depths, cog hold, ship deck and others also played | 11 to 14, 27 to 57 | walking through most doors and map edges |
| Quests (10 in the file) | all ten completed: Strange Lights, Pest Control, Hot Soup, Lost Cat, the honey offering, Herbal Remedy, Festival Bread, Home in Emberbrook, Elven Trust, Tavern Rumours | 03 to 10, 27 to 34 | the other choices of each quest |
| Ending | the example has no end of its story: after the tenth quest the game simply goes on; the credits are opened from the title | 25 | nothing to reach |
| Shops | Tilda, Brom, Wren, Greta, Finn (with the rowing boat), Beth, Snik, Jorun, Borli, Bram, the harbour's trader, the Elven herbalist; Hask's ale by a choice; Oswin has no shop; Ansel sells no goods (his revival: 15) | 04, 26, 32, 35, 56 | a second sale of anything; Nerys in the tide temple |
| Fights | rat den, cart outlaws, goblin camp, wolf hollow, bandit chief, mine rats, troll, bats and spiders, spider lair, orc camp, road encounter (won with the console since the AI can lose it, G17), ship deck, wolf pack; a reaction taken by hand (Shield, Uncanny Dodge); knock out; the hero's death, then Continue; fleeing by the World exit; a fight across the ravine | 06, 18 to 21, 33, 36, 37, 39 to 44 | an opportunity attack taken by hand, a counterspell-like reaction, the defeated menu's other rows |
| Party life | built in the builder, played, a member dead, carried, raised; sent to wait, found, taken back; leader; a member walked alone: talking and answering, shop with its own bag, crafting, mining, sneak, search, picking a lock; a self-made member keeps its name and answers | 02, 06, 15, 16, 22, 56, 57 | a revival spell, a second temple, formations by dragging, a member sleeping, resting or climbing alone |
| Growth, rest, craft | levels 1 to 5 with every window (5: a fighter and a wizard), short rest with a member's die, long rests in camp, at the inn, in the own bed; a thing made at every station (smelter, campfire, anvil, mill, sawhorse, alchemy, oven); mining, felling, farming, fishing | 07, 17, 22, 29, 30, 38, 45 to 48 | level 6 and above |
| Travel | map screen, road journey with encounter and storm, passage to Gull Isle, a ride and the rowing boat (refused with four aboard) | 21, 49 | a passage back, camps on the road |
| Other play | ravine: catching the edge, falling, climbing out with a comrade's rope, a member falling and climbing; stairs and the depths' rope; stealth, search, a pit walked into, the dart plate sprung and disarmed, a lock picked and one forced; a contagion caught, rested against and cured; a home and a chair | 28, 49 to 52 | jumping a chasm, swimming, *Disarm* of a found pit (the search failed), casting a healing spell outside a fight |
| Windows and menus | title, creator, builder, character, sheet, spells, journal, map, formation, companion, shop, alchemy, rest, level-up, loot, pause, save (two new slots, overwriting), load (a chosen slot), delete, both quit questions, achievements, village life, options, controls (rebind, clear, reset), photo mode (its file), credits | 01, 02, 10, 15, 22 to 26, 53, 54 | the confirmations answered *Yes* for quitting |
| Settings | every row of the four tabs stepped twelve times (past every choice), one tab reset, read back after a restart | 23, 24, 54, 55 | what each value looks like in play |
| Save and load | a quick save after each story stage and loading it in the next, Continue, a chosen slot from the list | all, 25, 53 | loading an autosave |
| Languages | de, es, fr, it, ja, pl, pt-br, ru, zh-hans: title, character window, shop, dialog, choice, fight HUD; title, dialog and character window of all nine looked at again at full size | 26 | other windows per language; text size *Larger* per language |

The pictures of stages 26 (title, dialog, character window), 27 to 57 that carry text were looked
at at full size (stages 55's twenty-three as one sheet at 0.78 of their size); the first pass's
other pictures at reduced size only. In the nine languages nothing is cut off; the dialog, the date
under the clock and the items are the example's content, translated only into German. The hint
line at the foot of the character window shrinks to about 8 px (Russian: two lines).

## Findings

All of them were fixed on 2026-12-23, after the runs described above (the column *Fixed* says how); the pictures of
G17 to G28 afterwards are in `target/kept-pictures/g-fixes-2/`.

Severity: **medium** = a player loses something or is stopped; **low** = wrong or ugly but play
goes on.

| No. | Severity | What | How to reproduce | Expected / happened | Picture | Fixed |
|---|---|---|---|---|---|---|
| G1 | low | Class feature texts end with a stray "(text)" | 01, the creator's Class step (Fighting Style); 17, the sheet. 16 occurrences in `defs/classes.ron`, the same in the starter library | rules text / "... another one (text)." | `G1-text-suffix.png` | 2026-12-23: the "(text)" taken out of the class features, example and library |
| G2 | low | Speech bubbles cover each other and run under the clock | 03 (village square), 14 (dock tavern) | readable bubbles / one over another; one behind the date | `G2-overlapping-barks.png`, `G2-bark-under-clock.png` | 2026-12-23: bubbles are placed beside each other and the HUD |
| G3 | low | The east gate's lock window is titled with the prop's technical name | 05, right-click the gate | "Gate" / "Vertical Double Gate" | `G3-gate-technical-name.png` | 2026-12-23: the gate's definition is called "Gate" |
| G4 | low | A right-click order still pending when a fight starts is carried out after it | 06 with `rclick 8 34` instead of `click 8 34` | the order is dropped / after winning, Edda's chat opens by itself | `G4-talk-after-fight.png` | 2026-12-23: a pending order is dropped when a fight starts |
| G5 | medium | A game saved inside a cleared encounter zone (`respawn: OnEnter`) starts the fight again on loading | stage 06 without its last teleport (save in the forest's rat den), then load | a quiet loaded game / the rats are back and attack; Fenwick went down on load | none | 2026-12-23: a save keeps who of each encounter zone was left and the countdowns |
| G6 | low | The held greatsword sticks out level in front of the figure, through things | 05, 07 | carried clear of the body and the scenery / a long bar ahead of the hero | `G6-greatsword.png` | 2026-12-23: two-handed weapons are slung across the back out of fights |
| G7 | medium | Whoever stands behind the green bread stall can't be seen or clicked; the stall doesn't fade for them | village, 08:00 to 12:00, `talkto mira` (tile 34,24 / 36,23) | the quest giver is seen and clicked / the click lands on the stall (the baker's lines, or "No one is tending the bread stall right now.") | `G7-mira-behind-stall.png` | 2026-12-23: a prop hiding someone who has something to say turns see-through and lets the click through |
| G8 | medium | A party member's chat asks "Send X to wait at a tavern?" with *Yes* preselected | talk to a member, press E through the line and again | the harmless answer is preselected, or a confirmation / two presses of E send the member away (happened twice while writing the stages) | `G8-party-chat-default.png` | 2026-12-23: the question starts on "No, stay with us" (content) |
| G9 | low | A click on a small animal picks the party member standing a tile below it | 10, `talkto biscuit` in the mill | Biscuit / Milo's chat | `G9-click-picks-member.png` | 2026-12-23: of two characters under the pointer the one whose figure is there, a much smaller one first |
| G10 | low | Toasts are drawn over open windows and hide their text | 17 (sheet), 23 (options) | windows stay readable / "level 3!" and achievement cards across the text | `G10-toasts-over-sheet.png` | 2026-12-23: toasts and cards wait while a window is open |
| G11 | medium | The spells of the hero's feat (Magic Initiate: Light, Sacred Flame, Cure Wounds) can't be cast outside a fight, and the Spells tab says "Your class casts no spells." | 22: `press c; wintab spells`, and `bar class` | listed and castable (a healing spell out of a fight) / *Only in a fight*, the tab empty | `G11-feat-spells-only-in-fight.png` | 2026-12-23: the spells of a feat or a race are on the bar's Class list and the Spells tab |
| G12 | low | The *Show FPS* counter is drawn over the calendar's date | 23, then 24 | two places / one on the other | `G12-fps-over-date.png` | 2026-12-23: the counter stands below the date |
| G13 | low | In German the controls list keeps English key names (Left, Right Shift, Up, Down), and after switching language the calendar's date stays English until a load | 23, *Sprache* then *Steuerung...* | German / mixed | `G13-german-controls.png` | 2026-12-23: key names in every built-in language, script hook `language` for the calendar |
| G14 | low | The achievements list counts its two buttons as entries ("1-7 of 12" under "4/10") | 25 | "of 10" / "of 12" | `G14-achievements-count.png` | 2026-12-23: the achievements alone are counted |
| G15 | low | The fight's line of movement, Action, Bonus and Reaction has no backing and can't be read over bright ground | 21 or 26, the road fight on the Wayside | readable / yellow on sand | `G15-action-line-on-sand.png` | 2026-12-23: the line has a backing |
| G16 | low | The level-up window's *Done* button is a flat navy box, unlike the other buttons of the skin | 17 | the skin's button / navy | `G16-done-button.png` | 2026-12-23: *Done* is the skin's button |
| G17 | low | The same script and seed don't give the same fight (`seed N` sets the SRD dice, not everything a fight draws on; cause not looked for) | stage 06 several times | equal results / the hero ends with 2, 6 or 12 hit points | none | 2026-12-23: the AI's reachable tiles are kept in the tiles' order (a hash map's differs in every run, and of equally good tiles it took the first), and `seed N` seeds the second random numbers (loot, wanderers) too |
| G18 | medium | The manual promises a diseased giant rat in the mine and Brother Ansel healing the sick for 25 gp (`09-gameplay.md`, *Magical contagions*); the example has neither, nothing inflicts or ends a contagion in it | read `defs/`, `scripts/`, the maps | the content is there / no contagion can be caught in play | none | 2026-12-23: a diseased rat stands in the mine's rat nest again (*Diseased Giant Rat*, example and library); Brother Ansel did heal for 25 gp all along, by a trigger of the placed character, which reading the definitions and scripts doesn't show |
| G19 | low | A loot window left open across a map change stays, and shows whatever has the same uid on the new map (an empty "Statue" chest); it blocks clicks | stage 50 without its `clickpx` after forcing the mine chest, then `console teleport("forest", "west")` | the window closes / "Statue" loot window | `50-picked.png` | 2026-12-23: entering a map closes the loot window |
| G20 | low | Shop windows of two villagers are titled with definition names | 35 | the trader's name / "Merchant (female)", "Farmer (female)" | `35-market-trader-title.png` | 2026-12-23: the title is the placed trader's name, else the definition's; the harbour's trader has a title of its own (*Market Stall*) |
| G21 | low | The anvil lists two rows named alike (forge and upgrade of the sword) | 45 | the rows tell apart / two "Iron Sword / Fine Iron Sword" rows | `stage-45-crafting-anvil.png` | 2026-12-23: recipes of a station with the same result say from what |
| G22 | low | The ship's battle map has no room for the sixth monster of its encounter | 44, the log | six fight / "battle map ship_deck: room for 5 of the 6 monsters" | none | 2026-12-23: the deck's zone for the monsters is a column of tiles wider (content) |
| G23 | low | The *SHI* badge stays for some seconds after fleeing out of the fight | 42 | gone with the fight / still shown | `stage-42-flee-back.png` | 2026-12-23: what holds a round or less ends with the fight |
| G24 | low | A contagion shows only as the badge *CTG*; the hero's sheet names it nowhere (Conditions: "None") | 51 | the sheet says what the hero has / "None" | `51-disease-sheet.png` | 2026-12-23: the sheet's *Conditions* name it |
| G25 | low | Item descriptions keep the rule book's cross-references ("Appendix B", "described later in this section", "in this section"), 5 places in `defs/items.ron` | 56, a member's bag, the Amulet or the Book | game text / references to a book the player hasn't | `56-member-bag-appendix.png` | 2026-12-23: the sentences taken out, example and library, German too |
| G26 | low | *Overwrite*, *Delete* and *Quit without saving* have *Yes* / *Quit* preselected, so a double press loses a save or progress | 53 | the harmless row preselected / the destructive one | `53-delete-yes-preselected.png` | 2026-12-23: the harmless answer is preselected |
| G27 | low | The character window covers the action bar partly: cut button labels stick out below it | 22 or 26, `press c` | covered whole or left clear / half words under the window | `G27-character-window-over-bar.png` | 2026-12-23: the bar is hidden while the window lies over it (the simpler of the two: the window keeps its size) |
| G28 | low | Leaving a road fight through the World exit logs `[travel] no world map ''` | 42, the log | no error line / the line | none | 2026-12-23: the edge of a battle map on the road is no World exit to look a map up for |

Smaller things seen, not looked into: the elder is "Elder" in the soup's dialog and "Elder Rowan"
elsewhere; Tilda's portrait doesn't look like the picture of her shown on the first visit. G9 showed
again: members in the way took clicks meant for a door, a bush or a prop. Interface size offers 400%
at 1280 x 720 and shows "400% (100%)".
Walking villagers also take clicks meant for another (Snik's and Jorun's shops in stage 35 open by the
console, `open_shop`, since a passer-by stood in the way in most runs). Because of G17 a
few stages left their fight or a random drop to the console (21's two fights, 30's third sack of
flour, 33's pelts); since its fix they play them.

## Hooks needed (a script can't see or do it)

| No. | What | Added |
|---|---|---|
| H1 | `talkto NAME` says nothing when its right-click lands on something else or the target is off screen; a script only notices by the dialog that never came. | 2026-12-23: `talkto` prints `failed: …` |
| H2 | No word clicks a slot of the loot window by what it holds; taking a body used a screen point (`clickpx 535 303`, stage 15). | 2026-12-23: `lootslot ITEM` |
| H3 | `status` has `image=` and `pictures=[]`, both empty while a `ShowImage` picture is on screen (stage 04, Tilda's first visit). | 2026-12-23: `image=` said it already, the manual didn't |
| H4 | `bar ENTRY` / `barpick K` act although the pause menu is open (the short rest window opened over it), so a script that lost track goes on as if nothing happened. | 2026-12-23: both refuse under the pause menu |
| H5 | `use ITEM` prints "used" also when the use was refused ("There's no room there.", stage 28). | 2026-12-23: `use` prints `used` or `refused: …` |
| H6 | `talkto` can't reach someone lying or off screen (Pip in bed: a screen point, `rclickpx 640 270`, stage 29). | 2026-12-23: `talkto` clicks where the figure is drawn, a lying one too, and says when that is off the screen |
| H7 | No word takes or opens the nearest body; the tile differs from fight to fight. | 2026-12-23: `lootbody [ITEM]` |
| H8 | No word exposes a party member to a contagion (`console infect` is always the hero), so a member's sickness could not be played. | 2026-12-23: `console infect WHO ID` |
