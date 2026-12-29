# The playthrough

The example project played by scripted runs (`RUSTPG_AUTOPLAY`), part 1 of the roadmap item
*The complete test*. What was found: `Documentation/dev/complete-test-game.md`.

```sh
cargo build -j 6 -p rustpg-game
scripts/playthrough/run.sh WORK            # every stage in order, on a fresh copy of the example
scripts/playthrough/run.sh WORK 07-        # one stage (or several, by name prefix) on the WORK of an earlier run
```

WORK gets `proj/` (the copy, never with `example_project/saves/`), `saves/` (the save each stage
leaves), `shots/STAGE/` (pictures: look at them, a picture nobody looked at checks nothing),
`logs/STAGE.log`, `home/`, `settings/`. `BIN=DIR` takes another game binary. Every stage runs with
scratch `HOME`, `RUSTPG_SETTINGS_DIR`, `RUSTPG_MUTE=1`, `RUSTPG_OFFSCREEN=1280x720` and a fixed
frame step. A stage starts from its own save alone (`saves/` of the copy is emptied first), so it
can be run again by itself once the stages it starts from have run. Each begins with `seed N`, and the
same seed gives the same dice, loot and wanderers (since 0.45), so a fight goes the same way in every run; a change of the
game or its content that rolls one die more can still turn a stage's fight around: then it needs another seed.

A whole run takes several minutes; a stage 2 to 60 seconds on the machine it was written on (debug
build, the graphics card). The directives of a stage file (`@from`, `@save`, `@expect` …) are
described at the top of `play.py` (`@at MAP X Y` stands the hero of the copied save on a tile). Most stages use `--dev` and the console (teleport, XP, money,
`heal_character`), so they check what happens at a place, not every walk to it.

| Stage | Starts from | Covers |
|---|---|---|
| 01-title-and-creator | new | title, every step of the character creator, the party builder page |
| 02-party-builder | new | the party: two of the library's characters, one made and removed, one more; the intro |
| 03-elder-quest | 02 | the elder's quest taken, the gate key from the chest |
| 04-shops-village | 03 | Tilda (buy, sell, filter, bag), Brom, Wren, Greta; two quest offers |
| 05-soup-and-gate | 04 | Hot Soup delivered, the locked east gate, into Whisperwood |
| 06-fight-rats | 05 | the rat den by hand (turns, spells, class action) and by the AI, a potion on a downed member |
| 07-rest-and-shrine | 06 | short rest, the shrine's cut-scene |
| 08-turn-ins | 07 | Strange Lights and Pest Control turned in (haggle), the offering quest taken |
| 09-cat-and-remedy | 08 | Lost Cat, Herbal Remedy and Festival Bread taken, clues asked |
| 10-biscuit-journal | 09 | Biscuit found, Lost Cat completed, the journal's tabs |
| 11 to 14-maps-* | new | all 33 maps, each teleported to and pictured (not walked) |
| 15-death-raised | 10 | a member dies, the body is taken, Brother Ansel raises him for 600 gp |
| 16-leave-and-find | 15 | a member sent to wait at a tavern, found and taken back |
| 17-level-up | 16 | XP to level 4, every level-up window of all four, the sheet |
| 18-fights-forest | 17 | the raided cart's outlaws (AI) |
| 19-fights-camps | 06 | goblin camp, wolf hollow, bandit chief (before the shrine clears the forest) |
| 20-fights-mine | 17 | mine rats, the troll Grumbold, the depths' bats and spiders |
| 21-travel | 17 | map screen, a road journey with encounter and storm, the passage to Gull Isle |
| 22-windows | 17 | character, sheet, spells, journal, map, formation, companion, leader, rest, class list, alchemy |
| 23, 24-options | 17 | every option changed once, read back after a restart |
| 25-title-and-menus | 17 | title entries (load, achievements, credits, continue), save, load, village life, achievements, photo mode |
| 26-lang-* | 17 | title, inventory, shop, dialog box, choice and fight HUD in each of the nine languages |
| 27-offering | 10 | the honey offering made at the shrine and told to the elder |
| 28-home | 17 | Home in Emberbrook: the house bought, named, unlocked and cleared, a chair placed |
| 29-remedy, 30-bread | 28, 29 | Herbal Remedy (herbs, alchemy, Pip) and Festival Bread (flour, the oven) completed |
| 31-rumours | 30 | Tavern Rumours: a round, Brom, the mine, the locket |
| 32-elves, 33-wolves, 34-elves-done | 31 on | Friend of the Elves: the herbalist, a wolf pack, a pelt taken from a wolf (the second given) and both turned in |
| 35-shops-more | 34 | every shop 04 left out, bought from and sold to; the rowing boat bought |
| 36-spider-lair, 37-orc-camp | 17 | the spider lair, the orc camp |
| 38-level5, 39-reaction | 17, 38 | level 5 for all four; a reaction taken by hand |
| 40 to 43 | 38 or 06 | the hero's death and Continue; knock out; fleeing; a fight across the ravine |
| 44-ship-fight | 38 | a fight on the passage to Gull Isle |
| 45-crafting, 46-long-rest, 47-home-bed | 38, 45, 28 | every crafting station; camp, inn and own bed |
| 48-gather-farm-fish, 49-vehicles-climbing | 38 | mining, felling, farming, fishing; boat, horse, stairs, rope |
| 50 to 52 | 38 | stealth, traps, locks; a contagion of the hero's and a member's, healed by Brother Ansel; the ravine and the rope |
| 53-saves, 54-controls, 55-option-choices | 38 | save slots, delete, quit questions; rebinding and resets; every choice of the options |
| 56-member-alone, 57-own-member | 38, new | a member walked alone; a self-made member |
| 58-friends | 09 | Ida attacked on purpose: the question left alone, then answered; her death cancels her quest |
| 59-pickpocket | 09 | caught three times in Ida's pocket: she turns hostile, the standing with the humans falls by 5 |
| 60, 61, 62-elder* | 09 | the elder can't die (*Cannot die*, sent home by his *Would have died* event): struck outside a fight, by exhaustion and by "defeat all enemies" (at home, talked to, back next day), by an area spell in a fight; a monster's fight beside him |
| 63-home-bed-rest | 28 | the own bed: a long rest; a second sleep within a day passes the hours and gives nothing |
| 64-pointer-words | 38 | what only the pointer does: a vein mined with the button held, an item dragged from bag to bag, a description scrolled, the map's buttons, a foe pointed at and struck by a click, critically |
| 65-old-mine-chest | 10 | the old mine's trapped chest: opened by Edda alone (its window, her bag), by the hero, whom its trap fells (no fight); back over the shaft by a click, and jumped by the keys |
| 66-depths-magmin | 17 | the magmin by the pool in the depths (its burst, its fire) |
| 67-burning-chest | 17 | the old mine's chest set alight with alchemist's fire in a fight: it burns each round and breaks; a flask at a rat (its save) |
| 68-fight-jump | 17 | the old mine's crack jumped in a fight, from beside the straight way to it, and the movement it takes |
