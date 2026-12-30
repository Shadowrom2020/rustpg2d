# 17. Testing your game

Besides playing it, a game can be **driven by a script**: the game runner presses keys, clicks,
waits, takes screenshots and prints its state. That is how the editor's AI agents play-test
(`play_test`, [chapter 13](13-ai-agents.md)), and how you can check that a quest still works after
a change without playing it through by hand. From a terminal:

```sh
RUSTPG_AUTOPLAY="wait 1; talkto tilda; wait 3; status; shot /tmp/tilda.png; quit" \
  rustpg-game path/to/project --no-title --map shop --spawn entrance
```

`--no-title` skips the title screen; `--map` / `--spawn` (or `--pos X,Y` in pixels) start
somewhere specific; `--dev` adds the developer console and live script reloading
(play-tests from the editor use it); `--cutscene ID` plays a cut-scene (or a script function) at the
start without the map's *Map enter* triggers (those that run *once* count as run: the map's intro
doesn't play when the hero comes back), `--cutscene-at SECS` from that moment of its timeline
(the timeline's *Play from here*); `--load FILE` starts from a save file (the editor's *Play from
here with the test setup* writes one); `--saves DIR` keeps the save games and the log in that folder
(the editor's play-tests of a project file name the project's own); `--lang CODE` plays in a language the game offers, or in one
the engine has built in (`de`, `es`, `fr`, `it`, `ja`, `pl`, `pt-br`, `ru`, `zh-hans`: its menus and
windows in it, the game's content as written; `status` prints `lang=`). A crafted save in `saves/quick.ron` loaded with `press f9`
starts in a precise situation (loading never fires *Map enter* triggers; what it leaves out has its
default: without `abilities` the hero has 10 in each). The smallest one is
`(version: 4, place: (map: "village", pos: (1104.0, 816.0), facing: Up))`; the rest stands in parts beside `place`: `clock` (`hour`,
`day`), `hero` (class, level, experience, hit points, spells, conditions, bag and gear; a party member's in its `sheet`), `person` (the
hero's `name`, `race`, `abilities`, `proficiencies`…), `party` (`members`, `leader`, `money`…), `story` (`flags`, `vars`, `quests`…),
`travel` (world maps) and `maps` (what changed on them). A save made with F5 shows them all.

What a script can't hear or see is still tested by hand: the sound by ear, the game on another
platform or on a big screen with a real graphics card. Keep a list of such checks for your game, a line a check
with what to look for, and go through it before a release.

## How a script runs

The game runner plays a script when it is started with `RUSTPG_AUTOPLAY="cmd; cmd; …"` —
the editor's play-tests from agents (`play_test`) and the project's own test runs use it. Commands
are separated by `;`, words by spaces; they run in order, each `wait` and `hold` taking its time,
everything else one frame. Output goes to stdout: `[autoplay] …` lines from `status`, the game's
own `[game]` / `[events]` messages, and `error:` lines. (The messages also go into the game's log file,
`RUSTPG_LOG` below, and `said` prints them again.)

## Commands

| Command | Does |
|---|---|
| `wait SECS` | Waits (dialog text types out over ~2.5 s; wait before reading it). |
| `press KEY[+KEY]` | Presses keys for one frame: letters, `enter`, `escape`, `space`, `tab`, `up` `down` `left` `right`, `f1`…`f12`, `shift+g` (Shift held). `e` interacts / confirms (first press completes a dialog page's text, the second closes it), `escape` opens the pause menu, `c`/`i` the character window, `k` skills, `l` spells, `m` the map, `h` hides the HUD, `x` attacks, `f5` quick-saves, `f9` quick-loads, `q` swaps weapons. While the screen fades (the start, a map change) a press waits until it is over (at most a second), like `click`, `rclick`, `clickenemy` and `talkto`: the frozen world would ignore it. `press KEY now` doesn't wait: what a player presses during the fade, e.g. `press f9; press f5 now` (a quick save while the loaded game fades in). |
| `hold KEY SECS` | Holds keys (movement: `hold right 0.5` walks about one tile per 0.2 s). |
| `keydown KEY[+KEY]` / `keyup [KEY]` | Holds keys while the next commands run (`keydown f; wait 0.3; shot …; keyup`); `keyup` without a key lets go of all. |
| `click X Y` / `rclick X Y` | Left / right click on tile (X, Y) of the map; right-click walks there. |
| `hover X Y` | Moves the pointer over tile (X, Y) without a click; it rests there afterwards. `status` then says what it marks (`marked=NAME#UID@X,Y` a thing, `door@X,Y` a building's door drawn there (its doorway), `tile@X,Y`, `hud` over a part of the HUD; within three seconds: a resting pointer marks nothing, and nothing is marked while a window is open or a cut-scene plays). |
| `hoverpx X Y` / `clickpx X Y` / `rclickpx X Y` | The pointer at screen point (X, Y), the pixels of a `shot`: rests there, clicks or right-clicks there. For what is drawn upright at a place (a door on a wall), where `hover` and `rclick` take the ground's tile, and for a window's controls (the character creator's arrows). |
| `rhold X Y SECS` | Right-click tile (X, Y) and keep the button down for SECS seconds (*Hold to repeat* on a tree or a rock). |
| `clickenemy` | Clicks the nearest enemy. |
| `lock key\|pick\|knock\|force\|leave\|N` | Clicks that row of the open lock menu (since 0.42; N counts from 0). `status` prints `lock_menu=NAME#UID:CHOICES>SELECTED` while it is open (`key`, `pick:DC`, `knock`, `force:DC`, `leave`, joined by `,`, then the selected one; `-` when closed), `lock_note="TEXT"` while a lock's popup shows (`""` without one) and `outline=` what the pointer's outline marks (`usable`, `locked`, `foe`, `door` for a building's doorway, `-`). |
| `lead` | Clicks the leader button of the open companion window (since 0.44): *Make leader* makes that member lead the party, *Take the lead back* (it leads already) gives the lead to the hero again; `status` prints `leader=`. |
| `select NAME\|player\|party` | Walks one of the party alone (since 0.44): a member by name, the hero (`player`), or the whole party again (`party`), as the scripts' `walk_alone(NAME)` / `walk_together()` do; the keys, `click` / `rclick` / `talkto`, `press e` and `hold` then act for that one. `status` prints `walking=`. |
| `formation NAME` | The party walks in that formation (since 0.44): `columns`, `wedge`, `file`, `diamond`, `own1` or `own2`, as the scripts' `set_formation(NAME)` does; an unknown name is said as `[script] set_formation: …`. `status` prints `formation=`. |
| `formwin open\|close\|pick ID\|drag NAME COL ROW\|reset` | The formation window (since 0.44): `open` presses its key (*Formation window*, G; in a fight it doesn't open), `close` and `reset` click its close button and *Reset* (shown on an own formation), `pick ID` clicks a formation's button (`columns`, `wedge`, `file`, `diamond`, `own1`, `own2`), `drag NAME COL ROW` drags a member's portrait (`player` the hero's) to grid tile COL ROW (columns −3 to 3, rows 0 to 7 back from the front). `status` prints `formwin=`. |
| `partyrow NAME\|player [right]` | Clicks a party row under the HUD's panel (since 0.44; the rows show while members are on the map, the hero's first): a member's by name, or the hero's (`player`). The left button walks that one alone (on the one walked alone already: the whole party again; in a fight it opens the window), `right` opens its window (the hero's: the character window). Waits for a fade as `click` does. |
| `bagtab player\|NAME` | Clicks a name above the right-hand panel of the open companion window (since 0.44; the row shows when the party has another member besides the hero and the window's own): `player` shows the hero's inventory there, a member's name that member's bag, so `slot player N` / `slotdrag bag N player M` then hand items to and from that member; `status` prints `compwin=` with `>NAME[bag]`. |
| `chasmmenu jump\|climb\|stay\|N` | Clicks that row of the open chasm menu (since 0.43: *Jump across* / *Climb out* or *Stay*; N counts from 0). `status` prints `chasm_menu=jump:10ft@X,Y>jump` (the jump's length and landing tile) or `climb:dc10>climb` while it is open (`climb:dc10:rope>climb` when a comrade's rope gives the climb advantage, since 0.44), the selected row after `>`; `-` closed. |
| `chasm push NAME DX DY [TILES] [dc N]` / `chasm climb [NAME]` / `chasm fall NAME X Y` / `chasm at X Y` / `chasm lift NAME` | Chasms by hand (since 0.43; NAME `player` or a character's name, definition or `combat=` name): `push` moves NAME TILES (1) squares in direction (DX, DY) against its will, as a shove does (the catch-the-edge save against DC N, without `dc` the chasm's own); `climb` tries to climb out now (in a fight: the fighter whose turn it is, its movement); `fall` drops NAME into the chasm tile (X, Y) as from its square (no save); `at` prints the chasm there (`DEPTH/FLOOR/DEADLY/DC`, `-` none); `lift` how high NAME is drawn, `lift=L pose_low=P` (world pixels: L its feet lifted by a deck or Levitate, sunk by a chasm's floor, negative; P the lowest point of the pose it shows now over its feet, as the screen shows it: about -3 for a figure standing, more for a flyer hovering, `-` without a model drawn). A bystander (no combatant) is neither pushed nor dropped: `NAME is a bystander`. Prints `[autoplay] chasm …: moved N\|climbed\|slipped\|fell\|lift=…\|WHY chasm=…` with the status field after it. |
| `type TEXT` | Types text (the character creator's name field). |
| `hud window\|map` | Clicks the HUD's character-window or map button. |
| `wintab character\|sheet\|spells` | A tab of the open character window (`skills` = `sheet`; also `graphics`, `sound`, `gameplay`, `accessibility` on the Options page, and the journal's tabs). |
| `slot player\|chest\|bag\|equip N [right\|double]` / `slotdrag A B` / `slotdrag player N out` | Slots of the inventory window: click / move / drop. `player` is the hero's bag, `chest` a container's slots, `equip` what is worn; in a party member's window `bag` is its own bag, `player` the bag beside it, `equip` its gear in the same order as the hero's (since 0.45). |
| `lootslot ITEM [right\|double]` | Clicks the slot of the open loot window (a chest's, a body's) that holds ITEM, by its id or its name (`lootslot potion`, `lootslot Gate Key`); a click takes the stack, `right` one of it. Prints the slot, or why not (`no loot window open`, `nothing called 'X' in it (it holds …)`). *(0.44)* |
| `lootbody [ITEM]` | Walks to the nearest body that still holds something (that holds ITEM, by its id) and opens it, as a right-click on it does; one that nobody gets to is passed over. Prints whose body and its tile, or why not (`no body with something in it to get to`, `no body holding 'wolf_pelt' to get to`, `refused: a fight, a window, a dialog or an event is on`). *(0.45)* |
| `bar ENTRY` / `barpick K` | The action bar outside fights: activate an entry (`use`, `cast`, `class`, `search`, `rest`, `sneak`, `party`, a custom entry's function), pick row K of the open list. `press f` focuses the bar. While the pause menu is open both print `refused, the pause menu is open` and do nothing. |
| `shop buy\|sell N` | Row N of the open shop (under its filter tab); `status` shows each list's trade buttons as `shop=… buttons=word@SIZE:WIDTH\|price@SIZE:WIDTH` (the merchant's, then the player's: with "Buy" / "Sell" or the prices alone, all rows alike, their font size and width). |
| `shop bag` | Clicks the title of the open shop's right-hand list: the trading passes to the next of the party standing near the merchant (the hero, then the members); `status` shows whose bag it is as `shop=… bag=player\|NAME` *(0.44)*. |
| `increase ABILITY` | Clicks the background's increase beside an ability (`str`, `dex`, `con`, `int`, `wis`, `cha`; one of the background's three) on the character creator's *Background and ability scores* step: its +1 becomes the +2, a +2 becomes +1 to each, an ability without one takes the +1; `status` shows the placement in the creator's `picks[background-abilities=…]` and the scores in `total`, a refusal (a score above 20) as ` msg:…`. |
| `filter TAB [sell]` | Clicks a filter tab (`all`, `weapons`, `armor`, `tools`, `gear`, `magic`) of the open shop's merchant list (with `sell` the player's) or of the character creator's store; `status` shows `shop=… tabs=all/WEAPONS/…:ROWS\|…` (the chosen tab in capitals, the rows it shows) and the creator's `tab:TAB/ROWS`. |
| `opt ROW prev\|next\|row` | The Options page's arrows. |
| `minigame bite` | Press E when a fish bites (the fishing game; the lockpicking game of 0.27 and older became a DEX check). |
| `waitturn [SECS]` | Waits (at most SECS, default 30) until it is the hero's turn in a fight, ready to act: nothing walking on screen, no Kill / Knock out question open, nothing of an attack still to be shown (`shown=`), the hero not standing up (`bodies=` `player:rising@P`). Fast AI turns (`turn fast on`) take varying time; this keeps a script in step. |
| `waitparty [SECS]` | As `waitturn`, for any turn the player plays: the hero's or a party member's (since 0.44 the player plays every member's turns). `combat=` says whose (its second field: `player` or the member's name), `camera=` is `follow:NAME` on a member's turn. |
| `answer` | E as `press e` while a dialog box is open (a line goes on, a choice takes the option selected, the first unless keys moved it), else nothing: a script that waits through a fight answers what its events say without talking to anyone afterwards. *(0.44)* |
| `waitpeace [SECS]` | Waits (at most SECS, default 30) until no fight is on: none began, or the one going on ended (won, fled, or the game is over). With every turn given to the AI (`turn ai NAME on`, `turn ai player on`) it waits for a fight's end. *(0.44)* |
| `waitmap NAME [SECS]` | Waits (at most SECS, default 30) until the hero is on the map NAME and the screen has faded in: after a save was loaded (`press f9`) or a step over a map's edge. A map change takes as long as the machine needs (many seconds on a software renderer); this keeps a script in step where a fixed `wait` is too short on one machine and wasted on another. Keys held with `keydown` stay held meanwhile (`keydown right; waitmap forest; keyup right` walks over the edge however slow the frames are). Says `waitmap: 'NAME' never came` when the time is over. |
| `craft K` | The Make button of recipe row K in the open crafting window; `status` shows `crafting=STATION [RECIPES] sel=K msg="…" by=player\|NAME` (who crafts, from whose bag: whoever opened the station; 0.44). |
| `mapbtn close\|zoomin\|zoomout\|center` | Buttons of the map screen. |
| `travelclick PLACE\|travel\|close\|way:ID` | The open travel screen of a world map: clicks a known place (by its id: a first click picks it, a second travels), its *Travel* button, its close button or one of the ways to the place picked (`way:foot`, `way:own:VEHICLE`, `way:passage:VEHICLE`, as `travel=`'s `ways=` names them; hire is `passage:` too). Keys work too: arrows pick, `press tab` picks the next way, `press e` travels or skips the journey, `press escape` leaves. *(0.38)* |
| `drag X1 Y1 X2 Y2` / `wheel DY` | Mouse drag / wheel in screen pixels (the map screen; a drag from a point to itself is a click there). Pixels of a `shot`, whatever the interface size. |
| `desc wheel DY [NAME]` / `desc drag FRAC [NAME]` | A window's text that scrolls in its box (an item's, a spell's, a feature's description…; NAME as `desc_scroll=` names it, without: the first with a bar): the pointer over its box and a wheel step there (negative = down), or the bar's thumb dragged to FRAC of the way (0 = the top, 1 = the end). Page Up / Page Down: `press pageup`, `press pagedown`. *(0.42)* |
| `console LINE` | A developer console line (the game runs with `--dev` in play-tests): `call FN`, `give ITEM N`, `take ITEM N`, `money CP`, `pay CP` (*Give money* / *Take money* in copper pieces), `charges ITEM N` (a magic item's charges left), `flag NAME on\|off`, `var NAME V`, `settime H`, `teleport MAP SPAWN`, `hp N`, `infect WHO ID` (a contagion caught without its saving throw by `player` or by a party member by the name it is placed with: `infect milo rat_bite_fever`; since 0.45), `hurt N` (N damage on the hero: temporary hit points go first), `xp N`, `times [N]` / `times clear` (the script functions that took the most time), `reload`, or any Rhai expression. |
| `detail auto\|full\|half\|quarter` | Sets the player's texture detail (Options › Graphics › Texture detail) for the run, not saved (`texture_detail=`; `RUSTPG_TEXTURE_DETAIL` overrides it). *(0.42)* |
| `reflections on\|off\|auto` | Switches the water's reflections (Options › Graphics › Water reflections) on or off, or back to the device's default (`water=`). *(0.41)* |
| `settime H` / `settime +H` | Sets the clock / lets H hours pass (days pass, props regrow, conditions and spells run down). |
| `seed N` / `learn ID` / `cast ID` / `call FN` | Make the SRD dice roll the same from here on (also `RUSTPG_SEED=N`; automated runs start with seed 1) and, since 0.45, everything else left to chance (loot, where monsters appear, who wanders where): with `RUSTPG_FIXED_STEP` the same script plays the same fight every time; learn / cast a spell (a spell with modes, `SpellPart::Mode`, opens the action bar's list of them first: `barpick K` casts it in mode K; a travel spell, `SpellPart::Travel`, opens the list of places: `barpick K` goes), call a script function. |
| `crit always\|never\|chance` | The hits of the player's side in fights: always critical, never, or by the dice again. |
| `encounters always\|never\|rolled` | Encounters on the way of a world map's journeys: every stretch of a route with an encounter table meets one, none ever does, or the dice decide again (with `seed N` the same each run; `road_encounters=`). *(0.38)* |
| `attackanswer yes\|no` | Clicks an answer of the open question before a friendly being is attacked (`press t` beside one opens it, or an attack, spell or class action aimed at one in a fight). `status` prints `attack_ask=`. *(0.46)* |
| `attune ITEM` / `unattune ITEM` | The hero attunes to a magic item they carry (an hour passes; outside fights, at most three) / ends it; prints `[autoplay] attune ITEM: ok` or why not. *(0.31)* |
| `prepare SPELL` / `unprepare SPELL` | The hero, or the party member who acts (`actor=`, since 0.45), prepares a spell / takes it off the prepared list, as the Spells tab's P (taking one off is a change of prepared spells: `swaps=`); prints `[autoplay] prepare SPELL: ok` or why not. *(0.42)* |
| `mastery [choose KIND \| drop KIND \| open \| tactical push\|sap\|slow\|off]` | The hero's Weapon Mastery as the character sheet's list (K, then M) chooses it: `choose longsword` takes a kind of weapon (its SRD name, else the item's id) into a free place, `drop KIND` gives one up (a change a long rest allows), `open` opens the list, `tactical` sets Tactical Master's property (in a fight on a party member's turn that member's own, since 0.44); alone it prints the `masteries=` field. Prints `[autoplay] mastery ARGS: ok FIELD` or why not. *(0.42)* |
| `use ITEM` / `equip ITEM` | Uses an item from the bag as a double-click does (a potion's effect, a wand's spell: its Cast window in a fight; gear is put on) / puts a worn or held item on (a ring into a free ring slot); `use` prints `used`, or `refused: …` with what the game said (`refused: There's no room there.`) when nothing came of it (since 0.45; until then always `used`), `equip` `ok` or why not. While a party member acts (`actor=`, walked alone) and carries ITEM, `use` uses it from that member's own bag (since 0.44: a pack unpacks into it, a potion asks whom to heal). *(0.31)* |
| `turn …` | Plays the current turn of a fight (prints `[turn] LINE: ok` or why not): `turn move X Y` (walk to a reachable tile; `jump offered` when the walk leaps a chasm and the hero is asked first: `chasmmenu jump`), `turn reach X Y` (the feet of movement the way there costs, `:jump` after them when it leaps a gap, `-` out of reach; since 0.47), `turn attack NAME [strike|throw]` (attack, walking into reach first; a foe too far for this turn's walk: walks as near as the turn goes, round walls and fences, and prints `closer` (since 0.42; before, it stood still); since 0.45 `Action used` and the like when it can't, before `ok`; `throw` throws a weapon that can be thrown, as *Attack › Throw*), `turn attack X Y [throw]` (the wall on that tile that attacks can break, *Wall of Ice*, since 0.45; else the object there, since 0.46: a crate, a chest), `turn action magic|class|attack` (opens the choice window; `cast` is the old name of `magic`), `turn menu` (its rows: `cast[>0:Fire Bolt | 1:Fireball!No spell slot left]`, `>` selected, `!` greyed with why; after picking a spell with modes the *Which way?* window: `mode[>0:Acid | 1:Cold…]`; a travel spell of one action is aimed at a free tile in a fight, `turn cast teleport 3 8`, as *Misty Step* (since 0.42; before, it opened *Where to?*); `turn aim teleport` shows the squares it reaches), `turn pick K` (picks row K), `turn action dash\|disengage\|dodge\|hide\|search`, `turn action ready` (the Ready window: the attack or a spell, then `turn pick K`), `turn help\|grapple NAME` (`help` on a fallen ally: first aid; `grapple` on the one it holds: lets go), `turn help X Y` (puts out the burning object there, since 0.46), `turn offhand NAME [strike\|throw]` (the bonus attack with the light weapon in the left hand after the Attack action: a strike next to NAME, else a throw of a thrown one; `strike` / `throw` choose), `turn release` (lets go of the creature it grapples), `turn shove NAME prone\|push`, `turn cast SPELL [NAME | X Y] [slot N] [mode M]` (a spell at a fighter or a tile, at a slot level, in mode M of a spell with modes: its name with `_` for spaces, `toward_you`, or its number, else the first; without a target at the cursor's aim; `slot 0` for a spell of level 1 or higher uses it *again* without a slot while an earlier casting lasts, as Spiritual Weapon), `turn aim SPELL [slot N] [X Y]` (aims it and puts the cursor on the tile: the area shows, for screenshots), `turn class ACT [NAME | X Y] [mode N]` (a class action by its id, one that casts a spell with modes in its mode N from 0, since 0.46; at a tile X Y for one that moves the user there (Misty Step, Cloud's Jaunt): `rage`, `second-wind`, `action-surge`, `flurry-of-blows`, `lay-on-hands finn`…; without NAME on the hero, the nearest foe or the most hurt ally it fits), `turn use ITEM` (on the hero's turn from the inventory; on a party member's turn from that member's own bag, since 0.44: a potion its Bonus Action, a scroll aimed as a spell and cast with `turn cast SPELL …` without a slot, a wand opens the Cast window, anything else its Utilize action), `turn door X Y` (opens the shut door there or shuts the open one, walking next to it first; since 0.48), `turn give NAME` (the current fighter gives a healing potion it carries to NAME, an ally at 0 HP next to it: its Bonus Action; the hero's from the bag, a companion's from its own; since 0.42), `turn end`, `turn log [N]` (the fight log's last N lines, default 8), `turn specs` (the hero's attacks as a fight rolls them, also outside fights; on a party member's turn that member's, since 0.44: `Longsword:+4:1d10+2:melee1`, `:finesse`, `:dis`, `ranged16/64`; the left hand's bonus attacks follow, marked `:offhand`: `Dagger:+4:1d4:melee1:finesse:offhand`; `:mastery=nick` when the hero's Weapon Mastery covers the weapon); `turn ai NAME on\|off` (a test word: the AI plays a party member's turns, also in the fight going on, so a test lets them pass; not saved, and a map change gives them back to the player, who plays every member since 0.44; `turn ai player on` gives the hero's turns and reactions to the AI too, for measuring fights, since 0.44), `turn inspire` (arms the hero's Heroic Inspiration as the class window's row does, also outside fights, on a party member's turn that member's own since 0.44: `ok` or `No Heroic Inspiration`), `turn fast [off]` (the AI's turns without pauses), `turn start` (the *Start fight* action). NAME is what `combat=` prints (several of a name: the nearest to whose turn it is), else the name shown in the game (a definition's: `turn attack Goblin Archer`, words with spaces) or the definition's id (`goblin`; since 0.43); `nearest` is the nearest foe still standing (since 0.42). |
| `levelup [FEATURE VALUE[,VALUE] …]` | Makes the choices of the first waiting level-up (the hero's or a party member's) and closes it (prints `[levelup] LINE: WHO:LEVEL {picks}`): `levelup subclass champion`, `levelup fighter-fighting-style feat:defense`, `levelup rogue-expertise-1 stealth,thieves-tools`, `levelup fighter-ability-score-improvement-1 feat:ability-score-improvement,ability:str,ability:dex` (a feat: `feat:ID`, then a value for each row it adds: `ability:ID` a point of its increase, a skill or tool id for Skilled; `feat:grappler,ability:str`). The level to another class (multiclassing): `levelup class wizard` (only when the level-up offers it: the prerequisites met, multiclassing on). A class that must choose a god, taken by a hero without one, adds the row `god` (since 0.42): `levelup class cleric god solenna`. Alone it takes the first options, as do the rows of features not named; picks for features of another level or values not offered are left out (listed as *not offered*). The status field `levelup=` shows what waits. |
| `builder pick NAME\|K` / `builder remove NAME\|K` / `builder create` / `builder begin` / `builder back` | Clicks a control of the step *Your party* after the character creator (since 0.44): a ready-made character's card by its name, definition id or number from 1 (picked, or dropped again; a card scrolled out of view is scrolled to first, as the wheel would), *Remove* beside a member the player made (by its name or number), *Create a member* (the creator again, for the new member), *Begin*, *Back*. Prints `[autoplay] builder: no …` when the control isn't there. The status field `creator=` says what the page shows. |
| `alignment [WORDS]` | Sets the hero's alignment (since 0.42): `alignment lawful good`, `alignment neutral`; one axis alone, the other kept: `alignment chaotic`, `alignment evil`; `alignment none` takes it away. Alone it says it. Prints `[autoplay] alignment WORDS: ok lawful-good:LG` (the status field `alignment=`) or why not. |
| `god [ID]` | The hero worships the god `ID` (since 0.42; `god none` = none; an id the project lacks is refused). Alone it says it. Prints `[autoplay] god ID: ok solenna:LG` (the status field `god=`). |
| `spawners` | Prints the spawner zones' state. |
| `window W H` | Asks for a game window of W x H pixels (the view follows its size: `view=`, `view_size=`). The desktop's own screen limits what it gets: a window larger than the screen may come out smaller (`view_size=` says what it got). *(0.37)* |
| `close` | The open window's close button. |
| `talkto NAME` | Right-clicks the character named NAME (the rest of the command: `talkto Warden Elm`) where it is drawn now, also someone lying in a bed or on the ground (since 0.45): the player walks there and talks (characters that wander). Prints `talkto: failed: 'NAME' …` when the click lands on something else (`is behind 'edda'…`) or on nothing (`is off the screen`, `is under a part of the interface`): the click is made all the same. |
| `status` | Prints one `[autoplay]` line with the game state (below). |
| `said [KIND]` / `said clear` | Prints the messages the game kept (the last 400: what it found wrong, why an event did nothing), the newest last, a line each: `[said] 12.3 s  village, Mira  [events] Show emotion: no character 'x' (3 times)`: the play time, the map, whose event or which thing, the script function if one ran, the kind, the text, how often it was said in a short while. With KIND only those (`events`, `travel`, `script`, `game`…: the word in brackets); `[said] nothing` when there are none, so a test can check that an event said why it did nothing. `clear` forgets them. `status` counts them as `said=`. *(0.45)* |
| `shot NAME` | A PNG screenshot (play_test returns it as an image), opaque as players see the screen (a dimmed window's see-through pixels are made solid). |
| `quit` | Ends the run (play_test appends it). |

A fresh game starts with the title screen unless `--no-title` (play_test's default): then it
begins on the chosen map and spawn, with the map's *Map enter* triggers and cut-scenes
(`cutscene=` in `status` while one plays; `press e` advances its dialogs, `keydown space` fast forwards it
until `keyup space`).

## The `status` line

`[autoplay]
dev=on|off
fps=N
frame_ms=avg/worst
update_ms=N
draw_ms=N
gpu=CALLS/PASSES:MS
astar=searches/nodes …
said=KIND:N,…|-
menu=title|pause|options:TAB|…|-
autosave=none|pending|saved
cutscene=NAME dim=N fast=on|off|-
ui_hidden=…
battle=off|on:SECS[who in combat]
music_fade=GAIN[>next][<old:GAIN] (`<old:GAIN` while a crossfade fades the old track out)
music_effect=-|ID:SECS_LEFT@DUCK|-@DUCK (a fanfare playing and how loud the music is under it)
captions=[text, <left, right> …]
photo=off|on:ZOOMx:HHh[:hidden]@x,y [photo_last=PATH]
window=closed|…
journal=closed|quests:SEL:ID|bestiary:SEL:ID[:sketch=WxH]|dialogs:scroll=N/MAX|people:N:faces=F|rolls:scroll=N/MAX (the open journal page: the chosen quest or creature (`sketch=` once its ink sketch is made, its size in pixels), how far a log is scrolled up from the newest line, how many friends and how many of them have a portrait)
npcs=[…]
shots=-|[NAME:X,Y+H>X,Y+H@P …] (NAME: a spell's sprite sheet, or the name of a weapon's shot picture without `.png`, `arrow` for `icons/shots/arrow.png`; arrows, bolts, thrown weapons and spell bolts flying: where one started and where it ends, the ground point under it in tiles and its height over it in world pixels, and how much of the way it has flown; they fly in a straight line from the shooter's hand to the target's chest, past it on a miss: over its head or beside its shoulder as the screen shows it)
worldmap=closed|{open zoom=Z center=X,Y fog=true|false explored=N key=-|ROW,…} (the map screen: its zoom, the tile in the middle, the explored tiles; the key it draws, its rows in order: `tree`, `conifer`, `bush`, `rock`, `well`, `sign`, `landmark`, `grave`, `tower`, `windmill`, `campfire`, `stall`, `cave`, `you`, `quest`; `-` without one)
minimap=shown|hidden|none (the HUD's first minimap: `hidden` while its `hide_flag` is set, as the Minimap plugin's key N sets it, kept in the save; `none` without one)
travel=-|{open world=W at=P pick=P [fade=cast_off|arrive] route=R hours=H [way=WAY cost=CP ways=WAY,…]} (the travel screen of a world map: where the party is, the place picked and the route there with its hours, or `closed="why"` when that route is closed (on the way only the journey's `route` and `hours`: its fare was paid); `fade=` while a journey by a vehicle casts off (the map fading out, then the screen in) or arrives (the screen fading out before the place's map), 0.41; where there is more than walking, the way picked, what it costs in copper and the ways offered: `foot`, `own:VEHICLE`, `passage:VEHICLE`)
journey=-|{route=R from=A to=B progress=0.45 left=3.3h [vehicle=V(own|passage) [paid=CP]] [delay=2.0h] [back] [stop=event:ID] [stop=encounter fight=MAP:difficulty:budget[monster …] [clear]] [rolls=encounter@NEXT/AT,vehicle_encounter@NEXT/AT,EVENT@NEXT/AT] [ran=EVENT,…]} (a journey under way, also in a save: the hours it waits, turned back, the vehicle it is made with and what was paid for it (fare and upkeep), stopped for the route's event running or an encounter fought on a battle map (the monsters still standing; `clear` once won), the chances rolled stretch by stretch (the hour the next stretch is rolled at, the hour what came up happens or `-`), the events that ran)
road_encounters=rolled|always|never (encounters on the way: by the dice, or forced / forbidden by autoplay `encounters`)
world_place=WORLD/PLACE|- (where the party is, or was last, on a world map)
places=WORLD:a,b;OTHER:c|- (the known places of each world map; `-` without world maps)
spell_marks=SPELL>MAP@X,Y,…|- (the places travel spells marked, `word-of-recall>village@560,912`: a spell's *Travel* with *mark*, kept in the save; since 0.42)
vehicles=V@WORLD/PLACE[:owed=N],…|- (the vehicles the party owns and the place each waits at, with the days of upkeep owed)
upkeep=off|on,paid=CP (the vehicles' upkeep: off, or on with the copper paid for it in this game)
skills={spells={..}
slots=1:LEFT/MOST,2:… (several casting classes: the Multiclass Spellcaster table's, Pact Magic's included)
pact=LEVEL:LEFT/MOST|- (Pact Magic's slots kept apart when the hero also has another class's Spellcasting; `-` otherwise)
prepared=[…]
prepare_max=N (how many level 1+ spells it prepares: its class table's number, several classes' added up; always prepared ones don't count)
swaps=N (changes of prepared spells left: 99 = any, after a long rest or for a new hero; 1 for the classes that change one after a long rest or at a level-up)
concentration=SPELL:SECS|-
dc=N
spell_attack=+N
spellbook=WHO[SPELL,…]SLOTS (the Spells tab of the character window: whose it is, `player` or the party member who acts as `actor=` names it, the spells it lists and that one's slots left, `fen[fire-bolt,light,mage-armor]1:1/2`) *(0.44)* …}
xp=N
level=N
effects=[poisoned:11.2 exhaustion2 ongoing:1d4fire:5.0 …]
npc_effects=[name:condition… …]
ai=[def:hunting|fleeing|regroup|returning@x,y …]
bestiary=[…]
dialog_log=N
time=HH:MM
light=Bright|Outdoor|Dark|Indoors (the map's *Lighting*)
room=N/COUNT:TILES|- (inside a building, a map lit *Indoors*: the room the hero stands in, of how many the map has, its size in tiles, `2/3:48`; `-` outside every closed room or on other maps)
indoor=windows:N,patches:N,sun:N,casters:N|- (inside a building: its windows, the patches of daylight they let in now, how many of those are the sun's own, and the lights that cast shadows in the last frame, the nearest one or two lamps or windows; `-` on other maps)
lit_windows=GLOWING/ALL[,out:MAP|MAP…] (the buildings on the map whose windows glow now, of those whose windows light at night; `out:` the insides the hero left with every light out, on any map (those with lamps that follow the clock: out at this hour): a building keeps its windows dark while every floor of it the hero has seen is out)
sun=day|moon|fixed|inside@AZIMUTH/HEIGHT (the light the world is drawn in: the sun of the hour, the moon by night, `fixed` on a map whose sun stands still, `inside` on a map that doesn't follow the clock (both in the sun that stands still, `inside@257/57`); the compass direction toward it, 0 north, 90 east, and its height in degrees)
shadows=on|off (the sun's shadows (Options › Graphics › Shadows), or the soft patches under what stands without them)
smoothing=msaa|ss|none (smooth edges, Options › Graphics › Smoothing: 4x MSAA, or drawn twice as large with `RUSTPG_3D_AA=ss`)
water=reflections|plain|- (water on screen in the last frame: drawn with what stands mirrored in it (Options › Graphics › Water reflections, `RUSTPG_3D_REFLECTIONS=0`), plain (the sky's colour only), or none on screen)
water_field=PX|coarse:PX|making|- (the map's water field, made beside the game: world pixels a texel of the one drawn (8: a texel a ground cell), its coarse field drawn while the detailed one is made on a large map, `making` before either arrived, `-` without water; `+mending` while a newer one is made) *(0.41)*
weather=kind:intensity …
wind=DEGdeg:STRENGTH(map|set) (the wind blowing on the map now: the way toward it blows, 0 north, 90 east, and its strength 0 calm to 1 a storm, raised by heavy rain, 0 inside a building or in a cave; `set` when *Set wind* or `set_wind` overrides the map's own) *(0.42)*
cloth=FULL+LIGHT+HELD:SWING (the sheets of cloth, skirts and cloaks, moved in the last frame: in the finest steps, in coarser ones, and held as they hang out of sight; then how fast the hero's swings against the body in standing heights a second, `-` when the hero wears none) *(0.46)*
companions=[…] (each party member `NAME:HP/MAX[:down][:defend|:passive][:stay][:fighting][:inspiration|:inspiration_armed][:hd=LEFT/ALL][:temp=N][:conc=SPELL]…@X,Y`; `:inspiration` its own Heroic Inspiration held, `:inspiration_armed` armed with *Keep it*, since 0.44; `:hd=` its hit dice left of all, `:temp=` its temporary hit points, since 0.44; `:conc=` the spell it concentrates on, since 0.45)
party=N/MAX (the characters in the party now, the hero included, and the most it holds: *The party's size* under *Hero & party*; summoned creatures don't count) *(0.44)*
dead=-|NAME:WHERE,… (the party members who died, since 0.44, and where each one's body is: `lying@X,Y` on this map at that tile, `lying>MAP` on another map, `carried>WHO` in the hero's bag (`player`) or a member's (its name as scripts use it), `kept` in a container, `gone` decayed or lost; a space in a name as `_`) *(0.44)*
waiting=-|NAME@MAP:SPAWN|NAME@MAP:X,Y,… (the characters waiting away from where they are placed, since 0.44: sent there by the script function `wait_at` (at that spawn point), or a member the player made who left the party (at the tile where it left); one sent home by *Send home* ends with `(home:H.Hh)`, the hours until it takes up its day again, or `(home)`, 0.46; a space in a name as `_`) *(0.44)*
own=-|NAME[bg=BACKGROUND;al=AL;god=GOD],… (the members the player made on the step *Your party*, since 0.44.0: the background, the alignment's short form (`LG`) and the god the creator chose for each, `-` for none; a space in a name as `_`) *(0.44)*
leader=player|NAME (who leads the party: the hero, or the party member's name as scripts address it; outside fights the checks made for the party are the leader's) *(0.44)*
walking=party|player|NAME (who the keys and the clicks walk outside fights: the whole party, the hero alone, or the party member walked alone by its name as scripts address it; a map change and loading a game give `party`) *(0.44)*
actor=player|NAME (who acts now, `Game::actor`: in a fight the one whose turn the player plays, outside fights the party member walked alone or leading the walk, else the hero; the action bar's Use, Cast and Class lists and the character window's Sheet and Spells tabs are its own) *(0.44)*
formation=ID:HEADING;NAME#K@X,Y=STATE;… (the party's formation, since 0.44: its id (`columns`, `wedge`, `file`, `diamond`, `own1`, `own2`) and the way the leader walks (`E` along the map's x, `S` along its y, `NE`…), then each of the walking order: its name as scripts address it (`player` for the hero, a space as `_`), its place K in the order (0 = the leader), the tile of its slot and `lead` (the leader), `in` (on its slot), `going` (on its way there), `trail` (filing in behind the leader in a narrow place), `blocked` (no way found, it waits a moment) or `wait` (one of the party walks alone)) *(0.44)*
formwin=closed|ID[:edit];NAME@C,R;… (the formation window, since 0.44: `closed`, or the formation it shows (the chosen one; `:edit` for an own one, which can be dragged) and each of the party in its order on its grid tile: column −3 to 3, row 0 (the front) to 7; `player` for the hero, a space as `_`) *(0.44)*
loads=NAME:POUNDS/CAPACITY[:dragging|:over],…|- (each party member's own load, as `load=` says the hero's: what its bag and gear weigh against its carrying capacity by its STR and size; `dragging` over the capacity (5 ft), `over` over twice it (no moving); a space in a name as `_`; `-` without members) *(0.44)*
memberbags=NAME:USED/SLOTS[+BACKPACK],…|- (each party member's bag: the slots its things take and how many it has, the hero's base inventory size and the slots of the backpack it wears, `fen:9/30+small_backpack`; `-` without members) *(0.44)*
stores=[NAME:USED/SLOTS[ITEMxN,…], …] (the party's stores, which lie on no map (`open_store`): the slots used, how many it has, and what it holds, `"secret-chest:2/12[ropex1,potionx3]"`) *(0.48)*
membercoating=NAME:POISON>ITEM[xN][:SECONDSs],…|- (the poison each party member coated its own weapon or ammunition with, as `coating` says the hero's; `-` none) *(0.44)*
player="Name|Sex|model"
race=id(walkFEET,hp±N/level,sizeN,SIZE,traits:a+b)|- (the race's speed, HP per level, its drawn size, its size category (`Medium`, `Small`: a human's or tiefling's choice), and the traits that act for the hero: those of the lineage picked and of the levels reached, `traits:drow+drow-5+…`, `-` without)
factions=playerfaction[faction:standing …]{name=faction[*] …}|-
hooks=[hook:calls …]|- (how often each script hook ran its functions; `-` without hooks)
plugins=[id …] (the plugins the game loaded, in order)
plugin_keys=[plugin/name:KEY:CALLS[!clash…][*] …] (the plugins' keys: the key as bound now (`-` = none), how often it called its function, `!` and what else the key does where it counts (an action's id, another plugin key's id), `*` while a held key is down)
plugin_keys_at=exploring|fight|window|none (where the player is for plugins' keys: `none` in menus, dialogs, events, while typing)
creator="Name|race|Sex|figure colors{feature:RRGGBB …} parts{slot:piece …} rows Name/Race/…" (or, on the step *Your party* after it, since 0.44: `party N/SIZE cards[NAME*,NAME] own[NAME,…] sel:card:NAME|remove:NAME|create|begin|back[ create][ msg:…]`: the party so far against its size, the ready-made characters offered (`*` the picked ones), the members the player made, what the keys have selected, ` create` when players may make members, and the line shown beside the buttons; a nested creator for a member adds ` for:member` to its own field)
quests=[id:stage:Status …] (`Active`, `Completed`, `Failed`, `Cancelled`)
attack_ask=NAME,…:leave|attack (the open question whether to attack friends: who, and the answer selected now; `-` without one) *(0.46)*
turned=NAME:hostile|flees|fled:HOURSh,… (who on this map turned hostile to the party, runs from it, or fled the map, and the hours of the world it lasts; `-` nobody) *(0.46)*
achievements=[…]
minigame=…
actorpose=-|sit#UID@X,Y:FACING|lie#…|stand#… (the pose of the one walked on furniture: a member walked alone sitting or lying, the furniture's uid, its feet in world pixels and the way it looks; the hero's own as `pose` says it while the hero walks) *(0.44)*
climbing=true|false (the one walked on a ladder, a rope or a wall: the hero, or a member walked alone since 0.44; `true:dc12` on a wall with a check)
deck=-|H/N|-/N (what is walked on above the ground, piers and bridges: the height of the deck under the hero's feet in world pixels, `12.0/9`, `-/9` off them, with how many decks the map has; `-` on a map without any)
props=[def:state@x,y]
crops=[…]
doors=[name:open|closed[:locked]@x,y …]
homes=[map …]
furniture=[map:prop@x,y …]
activities=[name:kind@x,y …] (characters at work now: the kind of their activity, the tile)
work=[who:kind:anim>clip@thing[+spot]/stop:facing …] (what each character at work does and at what: the activity's kind, the animation it plays and the model's clip for it (`-` without one), the prop it works at (`-` for none; `+spot` while it stands on the prop's work spot), the stop's hour (`-` for an activity of its own, all day) and where it faces: `brom:craft:craft>Forge_medium_m@anvil+spot/07:00:up`)
lang=CODE
units=metric|imperial:"SPEED" (the units the game's texts show lengths and weights in, metric for every language but English, and the hero's speed as the character sheet writes it: `metric:"9 m"`, `imperial:"30 ft"`)
fonts=[role:font …] (the roles `ui`, `dialog`, `hud`, `title`, `map`, the maps' lettering, and `number`, numbers in windows and the HUD: the project's font of the role, else the one built into the game, `sans`, `serif`, `sans_medium`, `title`, `lettering` or `numbers`; `builtin` = none of them, ProggyClean)
missing_glyphs=N (characters no font had, drawn as empty boxes)
skin=default|ID[:contrast][!texture:frame …] (the UI skin: `:contrast` while high contrast shows the built-in look instead, `!texture:frame` per picture that wasn't found)
menu_rows=[label …] (the open menu page's rows, the selected one starting with `>`)
title_bg=map:NAME@X,Y|spawn:HOUR|-|picture:TEXTURE (the title screen's background)
hud=[id:text:"…"|image:TEXTURE#FRAME|bar:VALUE/MAX|minimap:SIZExTILES@anchor+x,y[:hidden] …] (the HUD elements scripts set, plugins' as plugin/id; `:hidden` while its `hide_flag` is set)
image=TEXTURE:wait|behind[:scroll@Y/MAX[:hand]]|- (the picture of a *Show image* action or `show_image()`: `wait` until the player closes it, `behind` the dialogs that follow; a scrolling one with how far it is down, `:hand` once the player scrolled)
pictures=[layer:texture@x,y:opacity[>] …] (picture layers; `>` while moving)
screen=-|tint:r,g,b,a;flash:a;cover:a (screen tint, flash, fade)
loading_sign=-|MAP:A (the sign on a long map change's black: the map it names and how much of it shows, 0..1, the black counted in; 0.41)
timers=[name:seconds[+shown] …]
input=-|number:VAR=typed|text:VAR="typed" (the open Input number / Input text window; answer it with `type`, `press backspace`, `press enter`)
texts={name: "value" …} (text variables)
routes=[who:step/steps:summary[+repeat] …] (move routes)
common=[parallel:ID autorun:ID …] (common events running by themselves: parallel ones with a running queue, autorun ones whose flag is set)
camera=player|tile:X,Y|follow:NAME[@ZOOMx][>] (what the camera looks at; `>` while it moves; in a fight `follow:NAME` on the turn of the party member NAME, since 0.44; outside fights `follow:NAME` while the member NAME walks alone, as `walking=` names it)
view=iso:ZOOM@X,Y
view_size=closer|normal|wider:WxH (the player's view size, Options › Graphics, and the screen in pixels: the view's zoom follows the screen's size, `render::iso::normal_scale`)
interface=auto|chosen:SCALE:WxH (the interface size, Options › Graphics: *Auto* or a chosen one, the scale the windows, menus and HUD are drawn at, and the screen in the interface's points, what their layouts have; at most what keeps the largest windows on screen)
texture_detail=OPTION:sSCALE|full:ground=N:sheets=N0/N1/N2/N3:later=N:model18=N:models=N0/N1/N2/N3:other=N[:making] (Options › Graphics › Texture detail and the plan the textures are made with now: the option (`auto`, `half`, `quarter`) and the view's scale it was chosen for (physical screen pixels per world pixel, in eighths of an octave rounded up; photo mode's zoom counts), or `full`; the top levels left out of a ground picture of 4 texels per world pixel; the sprite sheets drawn on the map (props' and decorations' pictures, beds' covers, crops) by the levels their textures leave out now: none, one, two, three, and `later=` the sheets whose texture the game makes only when something first draws it (the buildings' wall, roof and opening pictures; 0 in the editor's Play tab); the levels left out of a model of 18; the models with a texture on the card by the levels their texture leaves out now: none, one, two, three; `other=` their textures still kept from another detail, 0 once a change has settled (the close views' while they show); `:making` while the textures are made again for the plan beside the frame, the ones before drawn meanwhile)
walls=DRAWN/CUT (the isometric view: its zoom, screen pixels per projected pixel, and the tile in its middle; the props drawn as blocks last frame, a round room's sectors among them, and how many were cut down in front of the hero)
cover=N[def@x,y|…] (props, trees and buildings see-through now because they cover the hero, a companion or a foe; in brackets which, by definition and tile)
on_top=-|PROP@X,Y>UNDER:stub|hidden|ALPHA,… (scenery standing on a counter or a stall that follows it now: drawn on the stub of a counter cut down in front of the hero, `hidden` for one on a wall's face (a window) gone with its cut wall, or as see-through as the stall under it; entries separated by `|`)
scroll=-|ROLLED/TOTAL (Scroll text: pixels rolled of the whole way; `keydown e` speeds it up, `press escape` skips it)
desc_scroll=-|NAME:TOP/MAX,… (the windows' texts longer than their box, drawn last frame with a scroll bar: the box (`item` the details panel of the character, companion and loot windows, `shop`, `recipe` the crafting footer, `spell` the Spells tab, `feature` the Sheet, `levelup`, the creator's `species`, `class-feature-N`, `level-option`, `trait`, `background`, `background-feat`, `feat-background`, `feat-species`, `pick`, `creator-spell`, `store-item`), the first line shown and the last it can be; `-` when none has a bar) *(0.42)*
script_window=ID["line", "[texture]", "<Button>", …]|- (the window a script opened; the selected button starts with `>`)
map=NAME
tile=(X,Y)
hp=Some(N)
temp_hp=N (the hero's temporary hit points: lost before hit points, the higher of two counts, gone after a long rest; Wild Shape gives the druid level)
vars={…}
inv={item: count …}
bag=used/slots
flags={…}
music=…
dialog=true|false
dialog_text="…" (the open dialog's text without message codes)
dialog_options=["…", …] (the open question's answers as offered, after the alignment of whoever speaks or anything else a script chose them by; `[]` without a question; since 0.42)
dialog_by=-|NAME (the party member who answers the open question, shown in the box before the answers: whoever set the event off; `-` for the hero or no question; since 0.44)
busy=true|false
enemies=N
sounds=[…]
foes=[name:hp/max@x,y …]
combat=off|ROUND:WHO:MOVED/SPEED:A|-B|-[:ai][:aim=attack|cast:SPELL@SLOT|class:ACT|…][:menu=cast|class|attack|finish|ready:SEL/ROWS]@X,Y[+player:12/12 -goblin:7/7 -giant-rat:0/7 …] (a fight: the round, whose turn, its feet moved of its speed, whether its action (A) and bonus action (B) are still free, `:ai` when the AI plays it, the aimed action and the cursor's tile; then the turn order: `+` the player's side, `-` the enemies, `x` out of the fight, `!` down at 0 HP; after the name `~` surprised in round 1 (it rolled initiative with disadvantage), `^attack` / `^SPELL` readied, `>NAME` grappling NAME, `<NAME` inside NAME, which swallowed it (since 0.48), `[2x2]` a big creature's space, `#squeezed`, `*stop3` the turns in a row Time Stop still gives it (since 0.42), `$1:4,2:3` a casting monster's spell slots left per level)
death_saves=[name:SUCCESSES/FAILURES[:stable] …]
bodies=-|who:dying@P|body|falling@P|lying|laid|down,… (who falls or lies: `dying@P` defeated, P per cent through its model's `die` clip; `body` defeated, the clip over, lying until it has faded; `falling@P` knocked out, a companion downed, prone, unconscious or down at 0 HP, the clip playing; `lying` its last frame held; `laid` lying without a `die` clip, its standing pose on its side; `down` at 0 HP without a `die` clip, standing; `rising@P` standing up again, its fall played back, P per cent through it (the hero, and since 0.43 every figure with a `die` clip: a fight waits for it before the figure acts); the hero as `player`)
corpses=-|NAME#UID@X,Y:ITEMS:MIN[:open],… (the corpses on this map, `runtime/corpses.rs`: the character's name, else its definition; the corpse's uid; its tile; how many items it still holds; whole minutes of game time before it goes; `:open` while its loot window is open)
ground_loot=-|ITEMxN@X,Y:LEFT,… (loot left behind on this map's ground by corpses that went and knocked-out characters: LEFT the game hours before it goes, one decimal; `stays` for a quest item, `never` when the project keeps it; what the player dropped isn't listed)
emotes=[who:emotion …]
barks=[who:line …]
barks_shown=true|false (the speech bubbles are drawn: false while the player has hidden the interface with H; a script's hide_ui() and a cut-scene keep them)
ambience=[sound:loudness …]
friends=[Name:points …]
marks_shown=true|false (the quest markers and the `!` over quest givers are drawn: false while the interface is hidden, with H, `hide_ui()` or in a cut-scene, and while Options > Quest markers is off)
markers=[quest@x,y | quest>map@x,y …] (quest markers shown: at the target's tile, or at the exit to its map; empty when switched off) (variables friend_<name>, the journal's People page) (the ambience loops heard here, also when muted; footsteps show in
sounds=)
numbers=[3 6! -2 miss …]
shown=N:SECS[:throw][:pile][:asked]|- (what is seen and heard of fights' attacks waiting for their blows: how many things, the seconds until the last; `throw` = a thrown weapon still seen in the hand, `pile` = its pile not drawn until it lands, `asked` = an attack's look set aside while a question before its swing is open)
anims=[player:walk|idle|attackN|strike|hurt name:… (characters within 8 tiles; `>attack_thrust` etc. when their weapon or shield chose a weapon animation; a diagonal walker adds its direction: walk@se, @sw, @nw, @ne)]
held=[who:item@R|L|B who:item@back …] (what the player and characters within 8 tiles of the hero or of a member walked alone hold (a gathering stroke's axe or pick too), in which hand (a carried prop too); `@back` = a backpack worn or a two-handed weapon slung out of combat, `@hip` = a one-handed weapon sheathed out of combat, `@hipL` = the left hand's second weapon sheathed at the other hip)
parts=[who:style+style …] (the pieces the figures of the player and of characters within 8 tiles show: hair, outfit, headwear…, by style; worn equipment that is *Shown as* a style replaces the figure's own piece; on furniture as the figure shows there: in bed only its clothes)
models=live/pictures/pictures drawn this frame r/pictures drawn in all/pictures let go of d
rolls=[persuasion:16/12:ok, dex:thieves-tools:9/12:fail:nat1, 2d6:7 …]
abilities=STR15,DEX14,…
prof=+2
profs=athletics,perception,…
sheet=RACE|STR15,…|bg:BACKGROUND|lang:common,…|res:poison,…|dv:FEET|speed:FEET|choices:id=pick+pick;…|level:N|ac:N|init:+N|hp:NOW/MAX|hd:LEFT/LEVEL|cond:poisoned:4.0+exhaustion2
statblocks=[name:template:hp/ac …]
encounters=[zone:difficulty:budget[member …]=XP:low|moderate|high|deadly …] (each encounter zone's group, its XP and how hard that is for the party on the map at the hero's level by the SRD 5.2.1's budgets, `deadly` past High; since 0.44)
class=-|CLASS[/SUBCLASS]:LEVEL[+CLASS[/SUBCLASS]:LEVEL…][NAME=CLASS[/SUBCLASS]:LEVEL[+…] …]
feats=-|FEAT,…[NAME=FEAT,… …]
alignment=-|WORDS:AB (the hero's alignment, `lawful-good:LG`, `neutral:N`; `-` for none; since 0.42)
god=-|ID:AB (the god the hero worships with the god's alignment, `solenna:LG`; `ID:?` for an id the project lacks; since 0.42)
levelup=-|WHO:LEVEL …[(open)]
rest=closed[:long:HOURS]|short:LEFT/LEVEL[:long:HOURS]>WHO
hit_dice=LEFT/LEVEL[:dSIDES:LEFT/MOST,…]
exhaustion=0|LEVEL:d20-N:speed-FEETft
inspiration=none|held|armed
resources=WHO:ID:LEFT/MAX,…
class_fx=WHO:rageN:frenzy:reckless:inspN:sacredN:tempN,…
money=CP|-
weapon=SRD:CATEGORY:PROPERTY+…:prof|noprof|-
masteries=KIND:PROPERTY,+KIND:PROPERTY…/N:changes=N[:tactical=PROPERTY]|-
armor=BODY+SHIELD[:heavy][:untrained]
attuned=ITEM,…|-
charges=ITEM:LEFT/MAX,…|-
ammo=-|ITEM:COUNT[>ITEM:LEFT(slot|bag)|>none]
knocked_out=NAME@MAP,…|-
out_cold=NAME:HOURSh,…|-
sight=NAME:clear|dim:REASON|unseen:REASON,…|-
eyes=NAME[:darkvision][:blind]`
(3D models: `live` = the poses of figures in the world, their bones skinned on the graphics card each frame; `pictures` = still pictures of poses kept for windows, portraits and the editor, drawn at most 24 a frame and let go of, the oldest first, above 96 MB)
(`numbers=`: the last six damage numbers, `!` = critical, `-` = the player or a companion hurt; the text a `damage_number` hook gave when it changed it.
A fight's attack is decided on its roll, but what is seen of it comes when the attacker's blow lands, 0.1 to 0.25 s later (a shot's after its
flight): until `shown=` is `-` again, `hp=`, `combat=` and `foes=` already have the new hit points and the log the line, while `numbers=`, a
target's `hurt` in `anims=` and a fall in `bodies=` are still to come and the HUD shows the hit points as they were. A thrown weapon is in
`held=` until it leaves the hand, and its pile on the ground is drawn from its arrival (the inventory has it from the roll; `shown=` says `throw` and `pile` while they wait). A
question at the roll (Kill or Knock out, Divine Smite, the hero's Shield or Parry) opens before the attacker's swing: its `strike` in `anims=`
starts on the answer; the hero's Hellish Rebuke is asked when the blow lands. A fight waits for the hero's own fall (knocked prone,
unconscious: about a second) before the next turn. `waitturn` waits for it; `turn fast on` shows everything at once.)
(`effects=`: the hero's conditions with the seconds left (none = until removed; `+1d4poison` = damage every round, `ongoing:` = only that);
`rest=` the short rest's window, open with the hero's hit dice, and the hours since the last long rest; open, `>WHO` the
row chosen (`player`, a party member's name, `done`: Up / Down move it, Enter spends that one's hit die, since 0.44);
`hit_dice=` the hero's hit dice left of their level (a long rest gives them all back), with classes of different hit dice also by their sides (`2/2:d10:1/1,d6:1/1`);
`exhaustion=` the hero's level of exhaustion and what it does by the SRD 5.2.1 (`2:d20-4:speed-10ft`: every d20 test 4 less, speed 10 feet less), `0` without;
`inspiration=` the hero's Heroic Inspiration: `none`, `held`, or `armed` (the next failed d20 test is rolled again; with *Auto* a held one is armed at once);
`sheet=`: the hero's race, scores, background, languages, resistances, darkvision and speed in feet, the creator's choices, the level, armor class, the initiative bonus (Alert's proficiency counted), hit points, hit dice and conditions;
`statblocks=`: the characters within 8 tiles that have an SRD stat block, the definition id when unnamed and `-` for a block made by hand, `class-ranger` for a party member's block from its class;
`class=`: the hero's class, subclass and level (several classes joined by `+`, each with its own level: `fighter:1+wizard/evocation:3`), then in brackets the party members on the map with a class;
`alignment=` and `god=`: the hero's alignment and god ([Gameplay › Alignment and gods](09-gameplay.md#alignment-and-gods));
`feats=`: the feats the hero has taken (ids, at level-ups, in the creator or given; a repeatable one as often as taken), then in brackets the party members on the map with feats (`archery[Finn=defense]`), `-` when the hero has none;
`resources=`: the class resources of the hero (`player`) and the party members on the map, their uses left of the most (`player:rage:2/3`);
`class_fx=`: what class features keep going in a fight: rounds of rage left, a frenzy, Reckless Attack, Steady Aim until its attack roll (`steady`), a Bardic Inspiration die held, Sacred Weapon's rounds, temporary hit points;
`money=`: the hero's purse in copper pieces (`-` without coins);
`weapon=`: the weapon in hand, its SRD item, category, properties and whether the hero is proficient;
`masteries=`: the hero's Weapon Mastery: the kinds chosen with their mastery property (`longsword:sap`), those a free place takes from the weapons in hand marked `+` (`+dagger:nick`), how many kinds the class gives, the changes a long rest left (`changes=1`) and Tactical Master's property when one is set; `-` without the feature;
`armor=`: the body armor's and the shield's category (`heavy-armor+shield`), `:heavy` when its Strength is missing (10 ft slower), `:untrained` without its proficiency;
`attuned=`: the magic items the hero is attuned to;
`charges=`: the hero's magic items with charges, the charges left on the fullest stack of the most;
`ammo=`: the stack in the Ammunition slot (`-` = empty), then with a ranged weapon in hand what its next shot takes and how many are left there (`slot` or `bag`), `>none` when it has none (the hero's; a party member's bow takes its own, since 0.44: `turn attack NAME strike` then says `Out of ammunition`);
`loot=`: the loot window open (a chest's, a body's): who looks into it and what it holds (`edda:[coinx8,potionx1]`, the hero `player`), else `-`;
`sight=`: each foe in the fight as the one of the party sees it whose eyes the screen shows (`eyes=`), with why when not clearly (`dark`, `dim`, `fog`, `foliage`, `invisible`, `blind`, `inside` one that is inside a creature, or anybody else seen from there, since 0.48);
`eyes=`: whose eyes the screen shows (since 0.48: `player` or a member's name; in a fight the one of the party whose turn it is, on the others' turns the one who acted last), `:darkvision` when they see the dark as dim, `:blind` while the screen is dark around a blinded one;
`knocked_out=`: the characters fights knocked out instead of killing them (the name, else the definition id, and the map);
`out_cold=`: the knocked-out characters still lying on this map and the world's hours until they come to (`Bandit:0.6h`; since 0.42);
`levelup=`: the level-ups waiting for their choices (`player:4`, a party member by name: `finn:3`), `(open)` while the window shows the first;
`creator=` while the creator is open ends with `pN/PAGES STEP METHOD base … total … picks[…] bg:BACKGROUND feats[id(picks) …] langs[…] class:CLASS(skills)[level-1 choices] spells[…] gold:LEFT/GOLD cart[item:n …] tab:TAB/ROWS align:WORDS|- god:ID|-` (`picks` the racial choices with `background-abilities=str+str+con` (how the background's increase is placed) and `languages=…` (those chosen); `bg:` the background, `(gold)` when its 50 GP are taken instead of its equipment; `feats` the background's and a human's *Versatile* feat with their picks, `magic-initiate(list:cleric,casting:wis,spell:guidance,…)`; `langs` every language the hero will know; the store's filter tab and how many rows it shows) and ` msg:…` while a line shows under the step (`STEP` = who, class, background (the background and the ability scores: one step since 0.42), feats, spells, beliefs (alignment and god, since 0.42: `align:lawful-good`, `god:solenna`), store; gold in copper pieces))
(`rolls=`: the last six SRD rolls, oldest first: a check or saving throw as `what:total/DC:ok|fail` with `:nat20` / `:nat1` when the d20 showed it, a dice roll as `dice:total`;
`abilities=` the hero's six scores, `prof=` the proficiency bonus, `profs=` the hero's proficiencies)
(`factions=`: the player's faction and standing with every faction of the project, then in braces the characters on the map whose faction isn't their definition's (`*` = changed in play by *Set faction*), `-` without factions;
`foes=` lists the characters hostile to the player)

The useful fields for checking content: `map` and `tile` (where the player is), `dialog` (a
dialog is open), `clock` (the world's clock to the second, `DAY:HH:MM:SS` with the days passed; in a fight `+Ns`, the seconds the ended rounds gave the world outside the fight that it hasn't played out yet: the clock stands still in a fight and goes on six seconds a round), `toasts` (the toasts showing at the top middle and where each box starts, `["Achievement unlocked: Seasoned@16", "Game loaded@88", …]`: one stack below the shown timers, none over another; at most four show at once (since 0.44), the next wait as `TEXT@queued` and come when one goes; those that were there before a window or the menu was opened wait as `TEXT@held` until it is closed), `talk` (what E reaches when nothing is right in front: `NAME@x,y:front|beside`, `-` = nobody), `outline` (the colour of the outline round what the pointer marks, since 0.42: `usable`, `locked`, `foe` in a fight on the hero's turn, `door` a building's doorway, `-` nothing), `lock_menu` (the open lock menu: `NAME#UID:key,pick:12,force:15,leave>key`, the choices and the selected one; `-` closed), `lock_note` (a lock's popup showing now, quoted: `"The lock holds."`; the lock's own *Locked text* after ` / ` when the popup gives another reason first: `"The lock won't give. Try again later. / An iron-banded chest."`), `marked` (what the pointer outlines: `NAME#UID@x,y` for a thing a click does something with, its name else its definition; `tile@x,y` for plain ground or scenery and props without a use; `hud` while the pointer is over a part of the HUD (the hero's panel, the minimap, the action bar…: nothing in the world is framed or clicked there); `-` while the pointer rests, a window, the pause menu or the map screen is open, or a fight runs (its cursor is in `combat=`)), `moves` (placed characters
with a behaviour of their own: `NAME:static|wander|chase@x,y`), `fx` (effects playing: `fly:TEXTURE@x,y`, `once:TEXTURE[…]`, `light@x,y`, and
`anim:ID@x,y:SECONDS` for an animation at a tile point, with the seconds it has played), `cutscene`, `quests` (quest id → stage), `inv`, `flags`, `vars`, `hp`,
`props` (props not in their first state), `npcs` (characters on the map and their gear),
`enemies`, `menu` (`defeated` after a death), `autosave`, `schedule` (scheduled characters:
`name:stop-time[>map](walking|inside|elsewhere)[:sit|:lie]@x,y`), `sounds` (the last six sound
effects started, also when the game is muted: a bell or an animal's call), `climbing` (the
player is on a ladder: `true`, `true:dc12` on a climbable wall with a check, `false`), `fall` (the last fall's
height and damage, `20ft:7`, `-` without one; `:jump` while the hero is in the air), `chasm` (since 0.43: who lies at the bottom of a chasm on this map, `player@X,Y<RX,RY` with the tile and the rim it fell from, `:climbing` while the hero climbs, joined by `,`, then ` last=` the last chasm event: `caught:NAME:dc13`, `failed:NAME:dc13`, `fell:NAME:20ft:7`, `lava:NAME:55`, `lost:NAME`, `climbed:NAME:dc10` (`dc0`: no roll needed), `slipped:NAME:dc10` (both with `:rope` after them when a comrade's rope gave the check advantage, since 0.44), `jump:NAME:X,Y>X,Y`, `over:NAME` (fell without a save: no longer flying), `-`; `- last=-` nothing), `chasm_menu` (the open chasm menu, as `chasmmenu` says), `survival` (food and water eaten and drunk today, the days without food and the hours of the march: `food:1.00 water:0.50 unfed:0 march:3.2h`, the parts whose rule is on; `-` with both off), `membersurvival` (since 0.44: the same for each party member on the map, `fen:food:1.00 water:0.50 unfed:0`, a member a comma; `-` without members or with both rules off), `load` (pounds carried / capacity, `:dragging` or `:over` when it slows the hero), `bar` (the action bar: `fight`, or `explore[use,cast,…]` with `:focus=ENTRY` and `:open=ENTRY[>0:Potion|1:Fire Bolt!Only in a fight]`: the open list's rows, `>` selected, `!why` greyed), `search` (the total of the last search, `-` before one), `objects` (damaged or broken props with object statistics: `name:hp/max@x,y`), `burning` (since 0.46: the props on fire, `box@5,4`, the definition's id for one without a name; empty without), `traps` (the trap zones and trapped props on the map: `name:armed|found|disarmed|sprung@x,y`, unnamed ones by their uid), `coating` (the poison on the hero's weapon or ammunition: `POISON>ITEM[xHITS]:SECONDSs`, `xHITS` the hits it still poisons when more than one (Basic Poison on arrows: `x3`), without seconds when it lasts until delivered; `-` without), `diseases` (the hero's magical contagions: `id:onset@HOURS` incubating, `id:sick:DC/SUCCESSES/-HP` sick, SUCCESSES the saves won so far; `-` without), `memberdiseases` (since 0.44: the same for each party member on the map who has one, `Edda[test-plague:sick:30/0/-4];Fen[sewer-plague:onset@20.5]`; `-` when none has), `curses` (the names of the hero's curses, a cursed item's by its id: `berserker-axe`; `-` without), `monster_fx` (the fighters with special abilities: `name:spent(Fire_Breath):legendary3:resist2:regen[:down][:stopped]`; `-` outside fights), `react` (the reactions the Reaction window asks for now, `shield|pass`, `hellish_rebuke|pass`, `smite_spell|pass` after a melee hit with a smite spell to cast, `@NAME` after them when a party member is asked (`shield|pass@lin`, since 0.44); `-` when it is closed; `turn menu` reads and `turn pick K` answers it, also on others' turns), `shape` (the hero's beast shape, `player>wolf:11/11:7199s`, a party member's Wild Shape `lin>wolf:17/17:3600s` (since 0.44), and characters' `orc>owl:1/1`; `-` without; `turn pick K` / `barpick K` choose the beast in the window), `detect` (what the hero's Detect Magic / Poison / Evil and Good senses within 30 ft, `[locked_chest@16,33]`; `-` without such a boon), `areas` (lasting spell areas, `spirit-guardians:49:600s@12,8` = the spell, its tiles, seconds left, the tile it was aimed at (since 0.42); a spell-made object adds its decorations before the `@`, `forcecage:8:600s+8cage@14,6` (`cage` for a cage); `-` without), `auras` (since 0.46: what is around the creatures of the fight, a death burst that waits too, `hobgoblin@14,6:Fire_Aura:25` = the creature as `combat` names it, the aura, its tiles; `-` without), `summons` (summoned creatures, `dire-wolf:37/37:3600s`, `owl:1/1:-` without a time limit; `-` without), `senses` (the light at the hero for checks by sight, `light:bright|dim|dark`, `:darkvision`; then who of the party helps with which skill, `help:survival=Fisher`, `help:-`; then the hero's special senses from spells and items, `see:truesight120,see_invisibility`), `foes` (the hostile characters on the map with their HP and tile:
whether a shot hit), `combat` (the fight going on: whose turn, the movement and
action left, the turn order with hit points) and `death_saves` (who is down at 0 HP and how their
death saving throws stand; since 0.42 also outside fights, while `combat=` stays `off`), `bodies` (who falls in its `die` clip or lies on the ground: a defeated
figure is out of the fight, the foes and the occupied tiles at once, its body only drawn), `emotes` (emotions shown over heads now; `player:joy`), `ground` (the painted material under the
player's feet and how many materials the map uses: `sand/9`, `-/0` without painted ground).

For performance checks: `fps`, `frame_ms` (average / worst frame), `update_ms` and `draw_ms`
(average time of the two halves of a frame), `gpu` (the last frame's draw calls and render
passes, and the milliseconds it took to hand them to the graphics card) and `astar` (path
searches and the nodes they expanded), all since the previous `status`, so `wait 10; status`
measures ten seconds. `RUSTPG_VSYNC=0` lets frames come as fast as they can, and
`RUSTPG_FIXED_STEP=0.0166667` makes every frame take that long whatever the real clock says, so
a scripted run draws the same frames every time (for comparing pictures). `RUSTPG_OFFSCREEN=WxH`
draws the game off screen at exactly W x H pixels, without a window (pictures of a window size the
desktop can't open: `shot` works as usual; since 0.37), and since 0.45 a scripted run of the editor
(`RUSTPG_STUDIO_SCRIPT`) the same way. `RUSTPG_ARRIVAL_HOLD=SECONDS` keeps the
screen black at least that long in every map change (as if the next map took that long to make
ready), so a scripted run shows the loading sign (`loading_sign=`; since 0.41).
`RUSTPG_TEXTURE_DETAIL=auto|full|half|quarter` sets the player's *Texture detail* for a run (Options ›
Graphics; tests and the editor's Play tab draw at *Full* without it; `texture_detail=`; since 0.42); on a fixed
clock (`RUSTPG_FIXED_STEP`) a ground atlas for another detail is made in the frame, not on a thread, so
its pictures are the same every run. `RUSTPG_GFX_INFO=1` makes the game and the editor say what they
draw with, as `[gfx]` lines on the terminal's error output: the graphics card, the backend (`Vulkan` on
Linux and Windows, `Metal` on macOS: the only ones since 0.42; `WGPU_BACKEND` can't choose another, a
name that leaves none gets the message that no graphics driver was found), its type and driver, and the
device's limits. `RUSTPG_STRICT_SAVES=1` refuses a save with a field nothing reads (mistyped, or in the wrong part) and
names it, for saves written by hand for a test; without it the game passes over such fields (since 0.45). `RUSTPG_LOG=0` keeps the game from writing its log, `RUSTPG_LOG=PATH` writes it to another file: without it
the game writes what it says into `log.txt` beside its save games (a project run from its folder: `<project>/saves/log.txt`; one run
by the editor from a project file: `~/.local/share/rustpg/games/<project>/saves/log.txt`, see
[Play-testing](02-the-editor.md#play-testing); an exported game: [Where saves are kept](15-players-guide.md#where-saves-are-kept)),
begun anew at each start: the game's name, the engine's version and build, the graphics card, then every message as it comes
(so a crash leaves them) with its play time and place, and a crash's own message; at most 4 MB (since 0.45; the editor
writes none). `RUSTPG_ALLOW_SOFTWARE=1` lets a software renderer (lavapipe, llvmpipe, SwiftShader)
draw, for tests on a machine without a graphics card; players never get one. With
`RUSTPG_PERF=1` the game also logs the frame fields of the last second (without `astar=`: the
path searches are in its `systems` line) as a `[perf] … poses=N entities=N fight=N round=N map=NAME` line (`poses`: poses of 3D models made in that second, live ones and pictures)
every second; it doesn't change what `status` measures. It also logs the script
functions that took the most time as `[perf] scripts calls=N ms=T top: NAME:calls/total/worst ms …`
(chapter 8, *Slow calls*).

## Measuring loading and frames

`RUSTPG_PERF=1` makes the game say what loading took and where a frame's time goes, as lines starting
with `[perf]`, one fact a line in `key=value` words (on the terminal's error output). Nothing is
measured or printed without it.

| Line | What it says |
|---|---|
| `load step=NAME ms=N …` | a step of starting the game: `project_read`, `window_icon` (`title=` what the window is titled), `plugins`, `map_read` (the first map is read first: what it shows is loaded first), `sheets`, `icons` (every icon file the definitions name, decoded side by side and packed onto large pictures: `icons=` how many, `icon_pages=` onto how many, `icon_atlas=WxH` the first one's size, `icons_ms=` how long), `materials` (the ground's pictures: `known=` how many weren't decoded, their colours kept from an earlier start), `models` (the 3D models and item models the first map shows, side by side: `first=` how many it needs, `later=` how many more are loaded beside the frame while the game plays; the first map's buildings among them), `buildings` (`n=` the building props' models of the project, `built=` those the first map shows, built in the `models` step; the others are built when a map that shows them is about to be entered, and let go of with a map's other models), `assets` (the steps before together), `sounds` (the sound files' headers read beside the pictures and models, nothing decoded: `waited_ms=` how much longer than them they took), `fonts`, `scripts`, `setup`, `enter_map`, and `game_made` (all of making the game, `at_ms=` since the program started). The editor loads every model when it opens a project (side by side) and says `models` and `item_models` for all of them |
| `load model id=ID ms=N` | the ten 3D models that took longest to load (of those loaded before the game started) |
| `sound_made id=ID streamed=0\|1 ms=N` | a sound handed to the mixer the first time it plays, in the frame that plays it: a short WAV decoded whole (`streamed=0`), music, ambience and every Ogg Vorbis file streamed (`streamed=1`), and how long that took |
| `models needed=N loaded_now=N ms=N waiting=N` | a map is entered: how many models it shows, how many of them weren't loaded yet and were loaded now (side by side), how long that took, how many are still waiting to be loaded beside the frame |
| `models rest_stopped held_mb=N asked=N` | the models loaded beside the frame came to hold more than 192 MB (`RUSTPG_MODELS_MB`) before a map was entered again: nothing more is loaded beside the frame but what a map about to be entered asked for (`asked=`, still to come); a map then loads what it shows when it is entered |
| `load window_ready ms=N`, `load loop_start ms=N` | since the program started: the window is there, the game starts running |
| `load first_frame ms=N took_ms=N made=N` | the first frame: when it was done, how long it took, how many poses of 3D models it made (live ones and pictures) |
| `load frame=K work_ms=N present_ms=N` | the first five frames: the game's own work and the wait for the screen |
| `load pipelines_ready ms=N frames=N made=N on_the_spot=N` | since the program started: every pipeline of the 3D scene asked for ahead (each kind of draw for the smoothing chosen and with one sample: the shadows, the water's reflections) is made, after how many frames, how many there are, and how many a frame had to make itself or wait for by then |
| `draw step=pipeline_on_the_spot ms=N pass=main\|mirror n=N` | a frame's scene (`main`) or its water's reflections (`mirror`) needed pipelines not made yet and made or waited for `n=` of them there: how long that pass took (in the editor too) |
| `load poses_settled ms=N frames=N made=N` | when the first second began in which at most three new poses had to be made: everything in view is drawn (`never` when that doesn't happen within 20 seconds) |
| `mem at=WHEN rss_mb=N peak_mb=N swap_mb=N heap_mb=N` | the memory the game holds (Linux; `n/a` elsewhere) once the game is made, once the poses settled, on entering each map (`at=map:NAME`) and once the models loaded beside the frame are all in (`at=loaded`: at the first frame when a map entered let go of models, since nothing is loaded beside the frame then); `swap_mb=` what of it the system swapped out (a machine short of memory swaps what wasn't used lately: the resident size falls, the game holds it all the same); `heap_mb=` what the memory allocator has handed out and not got back, the game's own and the graphics driver's (since 0.45): when `rss_mb` + `swap_mb` grows from visit to visit of a map and `heap_mb` does not, the rest is freed memory the allocator still keeps |
| `held at=WHEN sheets=N sheets_cpu_mb=N sheets_gpu_mb=N sheets_map_gpu_mb=N sheets_unmade=N materials_mb=N models=N items=N cpu_mb=N pictures_mb=N gpu_mb=N` | what the loaded pictures and 3D models hold (estimates), said with each `mem` line but the one of the settled poses: the sheets' pictures in memory and on the graphics card (a picture several sheets share once, every level of a texture's mipmaps; the game keeps in memory only the masks of what props show and the pictures of doors and windows), of that on the card the sheets drawn on the map that follow the texture detail (`sheets_map_gpu_mb`), and the sheets with no texture made yet (`sheets_unmade`: made when something first draws them, *0.42*), the ground materials' pictures with their second textures and details (the game holds them only until the first map's atlas is begun), the models and item models loaded now, their meshes, clips and pictures (`cpu_mb`; the game keeps a model's picture only while something reads it again: until its texture is made, for good when it has colour features), of that the models' pictures and the mipmaps made ready of them (`pictures_mb`), the textures made from them as the card holds them (`gpu_mb`: every mipmap level and the glow, a texture two models hold once) |
| `held_more at=WHEN map_mb=N map_runtime_mb=N occupancy_mb=N maps_kept=N maps_kept_mb=N ground_gpu_mb=N water_cpu_mb=N water_gpu_mb=N mapscreen_gpu_mb=N fonts=N fonts_cpu_mb=N fonts_gpu_mb=N sounds=N sounds_mb=N streamed=N streamed_mb=N music_prepared_mb=N textures=N textures_gpu_mb=N detail=PLAN` | the rest that can be sized, beside each `held` line (estimates in MB from the lengths of what is held): the map (its ground, decorations, collision, placed things), what the game keeps for it (the walking and sight grids, the live entities, the decorations' index), the occupancy grid, the maps kept for the way back, the ground's material atlases and chunk textures on the card, the water fields in memory and on the card, the map screen's and the minimap's pictures and the fog, the fonts' glyph atlases (the fonts' outlines not counted), the sounds handed to the mixer so far (a sound goes there the first time it plays: `sounds_mb` the samples of those decoded whole, `streamed` how many of them are streamed, music and ambience, and `streamed_mb` their files' bytes) and the music loops prepared beside the game, and every texture alive on the card, the ones above included (what the named kinds leave of it: the 3D scene's targets and shadow map, the skin, portraits), and the texture detail's plan they were made with (`detail=`, as `texture_detail=` says it: `auto:s2.38`, `full`). Not sized: the compiled scripts, the mixer's own buffers |
| `let_go map=NAME models=N items=N mb=N kept_mb=N ms=N` | entering a map let go of the 3D models and item models neither it nor the map before shows, because the loaded ones held more than 192 MB (`RUSTPG_MODELS_MB=N` sets that for a run): how many went, about how much they held, how much the rest holds; from then on nothing more is loaded beside the frame, a map's models are loaded when it is entered |
| `poses live=N live_made=N live_kb=N pictures=N pictures_mb=N dropped=N` | once the poses settled: the live poses of 3D models kept (their bones skinned on the graphics card each frame), how many were made in all, what their bones take; the still pictures of poses kept (windows, portraits), what they take and how many were let go of to stay under 96 MB |
| `map step=read …`, `map step=enter ms=N map=NAME entities=N`, `map step=change ms=N map=NAME` | a map change: taking the map (read while the screen faded out: what was left to wait for), entering it, both together; `map step=enter_PART` its parts (`solid`: the walking grids, `entities`, `decor`, `decor_index`, `hours`, `placed`, `arrive`, `music`) |
| `map step=ground_read ms=N n=N` | the ground's pictures a map's atlas needs read again from their files, on the thread that makes the atlas while the screen fades (the game holds none of them once the first map's atlas is begun): how many, how long |
| `map step=ground_pack ms=N pictures=N halved=N`, `map step=ground_copy ms=N size=WxH`, `map step=ground_mips ms=N levels=N` | the rest of making a ground atlas, on its thread (at the start, during a map change's fade-out, for another texture detail): the pictures measured and packed (`halved=`: the levels the texture detail and the card's largest texture left out, together), the pictures copied into the atlas, its mipmaps |
| `map step=ground_adopt ms=N size=WxH` | a ground atlas sent to the graphics card, every level (on the main thread: at the start, in a fade-out frame) |
| `map step=arrival_stage ms=N map=NAME stage=STAGE` | a map change's preparation during the fade-out (`Game::prepare_arrival`), each stage once, `ms=` since the fade began: `read` (the map read beside the frame was taken and its atlas begun; `read_atlas_kept`: none needed), `minimap` (its minimap's picture begun: its picture on the card, what it shows made on a thread), `water` (its water field begun), `models_asked`, `models_loaded`, `atlas` (its atlas on the card), `stills_made` and `textures_made` (the threads making the still meshes round the arrival and the figures' textures are done), `uploaded` (all of them sent to the card), `water_drawable` (something of its water can be drawn; said when the step gets there, so it can come later than the field); `arrival_ready` follows when all are |
| `map step=model_on_the_spot ms=N id=ID` | a 3D model a frame needed that hadn't arrived yet, loaded there and then (the frame waited for it; the creatures a map's spawners and encounters place are on the map's list since 0.42); `model_on_the_spot` in the `systems` line too |
| `map step=water_ready ms=N map=NAME mended=true\|false kind=KIND … field=WxH px=N` | a map's water field made or mended beside the frame, how long since it was asked for (`field=none`: no water): `kind=made` made whole, `decor` mended round decorations that moved (`blocks=0 pages=N`), `ground` mended for the ground painted in the editor (`blocks=N` the blocks made again, the islands of blocks the strokes reached; `pages=N` sent to the card again, `table` when the table of the blocks' pages changed; ` anew` when its texture had no room for the pages it needed and it was made whole again) |
| `map step=minimap_ahead ms=N map=NAME` | the HUD minimap's picture of a map about to be shown begun (at the start, in a map change's fade-out): its picture on the card made, what it shows given to a thread |
| `map step=minimap_made ms=N map=NAME things=N bands=N` | that thread done: the decorations' signs sorted and thinned, the ground's masks of every band (`bands=`; 0 when the ground shows nothing) |
| `map step=minimap_shown ms=0 map=NAME frames=N` | the minimap shows on the map: the bands round the hero are whole, `frames=` after its picture was begun (the bands nearest the hero are drawn first) |
| `map step=minimap_whole ms=0 map=NAME frames=N bands=N` | the minimap's picture whole, `frames=` after it was begun |
| `map first_second map=NAME frames=N worst_ms=N made=N` | the first second on a map: its frames, the slowest of them, the poses made |
| `save step=STEP ms=N slot=NAME` (`serialise`, `handed`, `screen_read`, `thumbnail_handed`) | saving (an autosave too), in the frame: the save game made and handed to the writer, then its picture read from the screen and handed over |
| `save step=beside_KIND ms=N` (`file`, `thumbnail`, `photo`) | the writer beside the game: a save's file written, a thumbnail made small, encoded and written, a photo encoded and written (no frame waits for these) |
| `load step=read_back ms=N` | making the game reads the screen back once, so the first save's thumbnail doesn't pay for setting that up |
| `frame slow ms=N update_ms=N draw_ms=N map=NAME PART=MS …` | a frame over its sixtieth of a second: where its time went, the parts that took 1 ms or more |
| `fight round=N fighters=N ms=N` | a fight's round is over: how long it took |
| `detail plan=PLAN was=PLAN ground4=N standing8=N standing18=N` | the texture detail's plan changed (the window, the *View size*, photo mode's zoom, the option: a finer plan at once, a coarser one once asked for two seconds or at a map change): the plan and the one before (as `texture_detail=` says them), and the top levels it leaves out of a ground picture of 4 texels per world pixel and of models of 8 and 18 |
| `detail step=textures ms=N made=N read_again=N` | the models' textures made again for another plan, on a thread beside the frame (the ones before drawn until all are sent to the card, three a frame: `detail_adopt` in the `systems` line): how long, how many, how many models read their picture again from their files (a model without colour features lets go of it once its texture is made) |
| `detail step=ground_atlas ms=N plan=PLAN` | the ground's atlas made again for another plan, on a thread of its own (the atlas before is drawn until it is ready): how long that took |
| `map step=ground_upload ms=N frames=N size=WxH` | that atlas sent to the card a part a frame (at most 24 MB a frame, `ground_upload` in the `systems` line; the one before drawn until all of it is there): the milliseconds of all its frames together, how many frames |
| `detail step=sheets ms=N made=N read_again=N` | the textures (of the project, `textures/`) drawn on the map made again for another plan, on a thread beside the frame (the ones before drawn until all are sent to the card, three a frame: `detail_sheets` in the `systems` line): how long, how many, how many read their picture again from their files |
| `map step=sheet_on_the_spot ms=N file=FILE` | a texture of the project whose card texture the game makes only when first drawn (a building's picture, the picture of a prop drawn as a 3D model) drawn after all, its texture made there and then from its file (the frame waited for it; `sheet_on_the_spot` in the `systems` line) |
| `systems frames=N NAME=MS/CALLS …` | once a second beside the frame line: how many milliseconds a frame each part of the game took, the largest first, and how often it ran in that second (a part inside another counts in both: `pose_live` inside `draw_standing`, `astar` inside `entities`) |

The parts: `occupancy` (who stands where), `entities` (characters moving; inside it `schedule`,
`patrol`, `chase`, `wander` and `astar`, the path searches), `clock` (the hour's events: who
waits for them), `events`, `quests`, `player`,
`combat`, `fight` (turns), `spawners`, `barks`, `fx`, `gather`, `sound`; drawing:
`draw_minimap_picture` (a minimap's picture of the map, made a few bands a frame after a map
change, those round the hero first; inside it `minimap_begin` (a new picture begun:
`minimap_target` its picture on the card, `minimap_things` the decorations', props' and walls'
signs and the ground's kinds, inside it `minimap_merge` (the props placed now merged in) and
`minimap_walls` (the walls' joins); most of these made in the fade-out since 0.42,
`minimap_ahead`),
`minimap_bands` (the bands drawn: `minimap_symbols` the signs' picture, made once,
`minimap_masks` and `minimap_masks_upload` a band's masks of the ground and their textures) and
`minimap_fog`; the map screen's picture has the same parts inside `map_ink_screen`), `map_ink_screen` (the map screen's picture, made when it opens or its zoom changes), `draw_ground`, `draw_collect` (what is near the view), `draw_flat`, `draw_shadows`,
`draw_sort` (the depth order), `draw_cover` (what fades in front of the hero), `water_key` (whether the
map's water field is still the one drawn: a comparison for the ground, a hash of the decorations'
places), `water_changes` (the ground's chunks changed since the field was made, for its mend),
`water_inputs` (the map's ground copied for a field made whole), `water_upload` (a field sent to the
card), `water_mirror` (the water's reflections drawn), `draw_standing`
(characters, props, items; `pose_live` = live poses of 3D models made, `pose_picture` = pictures of poses drawn), `draw_overlays` (inside it `overlay_combat`, `overlay_emotes`,
`overlay_activities` (gathering and work), `overlay_fx` (effects and animations), `overlay_mouse` (the pointer's
marks and outlines, traps), `overlay_decor` (the decorations drawn over everything) and `overlay_parallax`),
`draw_lights`, `draw_weather`, `draw_submit` (the world's drawing sent to the graphics card, with
`RUSTPG_PERF` alone: on a software renderer most of a frame's time; without the report the colour
grade's copy of the screen sends it), `draw_grade` (the colour grade and vignette), `draw_hud`.

The editor says `editor window_ready`, `editor step=project_open` (with the same `load step=`
lines for the project's pictures; its 3D models are read when first shown: `models needed=N` lines),
`editor first_map_tab` (the first map drawn in a tab), `mem` and `held` lines (with
`textures=N textures_gpu_mb=N`: every texture alive on the graphics card) at `project_open`,
`first_map_tab`, `play_game_made` and `project_closed` (a project closed, or left for another;
`RUSTPG_MODELS=all` makes it read every model when a project opens, as before 0.42) and, for the Play tab, `play step=project_read`, `play step=game_made` and its first frames
(`play step=frame0` …). A frame of the window over its sixtieth of a second says `editor frame
slow ms=N script_ms=N agents_ms=N ui_ms=N looking=TAB PART=MS …` (the script's words, the agents' tool
calls, drawing; then the parts above that took 1 ms or more), once a second `editor systems frames=N
NAME=MS/CALLS …` (as the game's `systems` line: the map view's water and scene among them), each line of an editor script `editor word=WORD ms=N`, and each write of an
agent what came after the change: `editor step=after_write_save|after_write_refs|after_write_watch|after_write_check
ms=N` (saving, the suggestions, the file watcher, the project check).

Two scripts of the repository take the same numbers every time:

- `scripts/perf/measure.sh PROJECT OUT.md` plays PROJECT (a copy) three times in each of five
  ways (loading and standing on the start map, walking, a fight's round, a map change there and
  back with its autosave) with `RUSTPG_PERF=1 RUSTPG_VSYNC=0 RUSTPG_MUTE=1` and writes the medians into
  OUT.md (the least of the runs and each run's value beside them, the slowest models, the parts of a frame), the logs into
  `OUT.md.d/`. `BIN=target/release` takes the release build; `RENDERER=igpu` the integrated
  graphics and `RENDERER=lavapipe` the software renderer, both in a container
  (`scripts/perf/measure.Dockerfile`; the integrated graphics present to a headless Weston,
  `scripts/perf/in-weston.sh`, since the desktop shows only what the card driving it draws).
- `scripts/perf/stress.py WORK` makes a big game through the editor's agent server: a 200 x 200
  map with about a thousand characters on daily schedules, patrols or wandering, two thousand
  props (lights, trees and veins to gather, soil plots), five hundred items on the ground, two
  spawners, every asset of the starter library, a second map to change to and an arena where a
  fight of thirty starts (`--seed` makes the same game again). `measure.sh WORK/game OUT.md` then
  measures it.

## Tips for play-tests

- Park the mouse first (`drag 2 2 2 2`), or the real pointer over the window moves the menu
  selection.
- Talk to a character: stand next to them facing them (`hold right 0.3`), `press e`, `wait 2.5`,
  `press e` (completes the text), `wait 0.5`, `press e` (closes), then `status`.
- A `Choice`: `press down` / `press up` select, `press e` confirms.
- Start at a precise tile with `pos` (play_test) instead of walking there.
- Keep runs short (`timeout_secs`): the game window is on the person's screen meanwhile.
