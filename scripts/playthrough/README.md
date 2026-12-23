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
can be run again by itself once the stages it starts from have run.

A whole run takes a few minutes; a stage 2 to 25 seconds on the machine it was written on (debug
build, the graphics card). The directives of a stage file (`@from`, `@save`, `@expect` …) are
described at the top of `play.py`. Most stages use `--dev` and the console (teleport, XP, money,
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
