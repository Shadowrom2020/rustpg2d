# 8. Scripting

R(ust)PG games are mostly built in the editor: maps, characters, items, triggers and their
actions. **Scripts** are for everything the editor's actions can't express on their own:
conversations that remember what was said, counters, quests with conditions, ability checks
and spells, traps and other effects.

Scripts are written in [Rhai](https://rhai.rs/book/), a small scripting language with a syntax
close to Rust and JavaScript. This chapter covers how scripts fit into a game, the rules they
follow, and every function the engine provides.

## Contents

1. [A first script](#a-first-script)
2. [Where scripts live](#where-scripts-live)
3. [How scripts are run](#how-scripts-are-run)
4. [Script hooks](#script-hooks)
5. [Immediate and queued functions](#immediate-and-queued-functions)
6. [Game state: flags and variables](#game-state-flags-and-variables)
7. [Targets and `SELF`](#targets-and-self)
8. [Positions, numbers and text](#positions-numbers-and-text)
9. [Writing scripts in the editor](#writing-scripts-in-the-editor)
10. [API reference](#api-reference)
11. [Recipes](#recipes)
12. [API versions](#api-versions)
13. [Limits, errors and debugging](#limits-errors-and-debugging)
14. [Rhai in five minutes](#rhai-in-five-minutes)

---

## A first script

A shrine that does nothing until the player has accepted a quest, and then lights up:

```rust
fn shrine_touch() {
    if !flag("quest_accepted") {
        say("It seems dormant.");
        return;
    }
    say("Ancient runes begin to glow!");
    set_flag("shrine_lit", true);
    set_state("self", "glowing");
    emit("shrine_lit");
}
```

To use it, give the shrine prop a trigger in the editor: **On Interact**, action **Run script**,
function `shrine_touch`. When the player presses E in front of the shrine, the game calls the
function.

## Where scripts live

- Scripts are the `*.rhai` files in the project's `scripts/` folder (in the example project:
  `example_project/scripts/main.rhai`). Edit them in the editor (*Story › Scripts* in the Project
  browser: each file opens in a tab), or with any text editor.
- All files are loaded together when the game starts, as if they were one file. A function in
  one file can call a function in another, and every function name must be unique in the
  project. (If two files define the same name, the file that comes later alphabetically wins.)
- Put only **functions** (and comments) at the top level of a file. Statements outside functions
  don't keep values between calls; keep lasting state in [flags and variables](#game-state-flags-and-variables).
- **Visual scripts** (`defs/visual_scripts.ron`): script functions built from nodes instead of
  typed (*since 0.35*; a visual script's tab in the editor, see [Visual scripts](20-visual-scripts.md)). Saving the definitions writes every visual
  script's function into `scripts/visual_scripts.rhai`, so they are called like any function
  (triggers' *Run script*, hooks, menus, spells, other scripts). That file is made by the editor:
  don't edit it, it is written again. A visual script with problems (a missing function, a value
  of the wrong kind) is written as a function that does nothing and prints why. AI agents write
  them with `upsert_def` (kind `visual_scripts`; `describe_def` shows the format).
- Scripts are part of an exported game ([Publishing](14-publishing.md)).
- **Asset library and packages**: a spell or other asset that uses scripts can go into
  the asset library or a `.rpgpack` package together with its functions. The editor asks which
  functions to copy, with the ones the asset needs (and everything they call or pass on as a
  callback) ticked. A project that takes the asset gets the functions appended to
  `scripts/library.rhai`; functions it already has are kept. Keep a spell's functions
  self-contained (helpers they call, no project-specific flags) so they work in other games.

## How scripts are run

The game never runs a script on its own. Something in the game calls a script **function**:

| Caller | Set up in the editor | How the function is called |
|---|---|---|
| **Run script** action | Any trigger: on a map, zone, character, prop, item pickup or an item's *On use* | `name()`, `SELF` = the trigger's owner |
| **Script** condition | The *If all of* list of any trigger, or an *If* action | `name()`, must return `true` / `false` |
| Spell with the **Script** effect | *Rules › Spells* | `name()` when the spell is cast |
| `then_call("name")` | In a script | `name()` after the actions queued before it |
| `aim("name")` | In a script | `name(x, y)` with the target the player clicked |
| `fly(…, "name", …)` | In a script | `name(x, y)` when the flying effect arrives |
| **Script hook** | the *Scripts & plugins* page | `name(map)` where the engine decides something: a hit's damage, a price, an item use… ([Script hooks](#script-hooks)) |

Triggers fire on these events: **Interact** (the player presses E in front of an entity, or
right-clicks it), **Enter** / **Leave** (a zone), **Use item**, **Map enter**, **Custom event**
(sent by `emit`), **Defeat** (a character was defeated), **Unlock** / **Lock** (a prop's lock).
Loading a saved game does not fire *Map enter*.

A script function called by a trigger runs in the middle of that trigger: the actions the
function queues run **before** the trigger's remaining actions.

### Conditions

A function used as a **Script** condition decides whether a trigger runs. It must return a
`bool`, and the last expression of a function is its result:

```rust
fn has_enough_coins() {
    item_count("coin") >= 10
}
```

A condition should only look at the game, not change it. Actions it queues (`say`, `teleport`,
…) are thrown away.

## Script hooks

A **script hook** lets a script change what the engine itself does: how much damage a hit deals,
what a merchant charges, whether an item may be used. Register the function in the *Scripts &
plugins* page: under the hook, pick the function (or *+ New function* writes one for it into
`scripts/hooks.rhai`), its priority, and switch it off without taking it out. The engine calls the
function with a **map** that describes what is about to happen; the function returns the map
changed, or nothing (`()`) to leave it as it is.

```rust
// Hook "damage": every hit on a character hurts twice as much (not the player).
fn double_damage(m) {
    if m.target != "player" {
        m.amount *= 2;
    }
    m
}
```

- **Several functions on one hook** run by priority, lower numbers first (equal ones in the
  order listed); each gets the map the one before returned.
- **Only registered hooks are called**: a project without hooks pays nothing for them.
- **Hooks must be quick**: they run in the middle of the engine's work (every hit, every price
  in a shop), with a limit of about 200,000 operations per call. A hook that runs out stops with
  an error and the map stays as it was.
- **Hooks can use the whole API**: read flags and variables, change them (`set_var`,
  `give_item` take effect at once) and queue actions (`say`, `teleport`…), which run after the
  current ones.
- The editor's *Problems* list warns about a hook the engine doesn't know and errs about a
  function that doesn't exist; `status` prints how often each hook ran (`hooks=`).

| Hook | The map | What it changes |
|---|---|---|
| `damage` | `attacker`, `target`, `target_def`, `amount`, `crit` | A hit on the player or a character: `amount` is the damage after resistances; set it (0 = no damage). `attacker` is `"player"` for the player's own hits, else `""`; `target` is `"player"` or the character's name, `target_def` its definition. Poison and burning aren't hits. |
| `heal` | `target`, `amount` | Healing of the player or a character (items, spells, *Heal* actions); 0 = none. |
| `item_use` | `item`, `cancel`, `user` | The hero or a party member uses an item from its bag (also equipping it; `user`: `"player"`, the member's name): `cancel = true` stops it. |
| `xp` | `amount` | Experience the player is about to gain (or lose). |
| `level_up` | `level`, `hp`, `mana`, `who` | What reaching `level` gives the hero or a party member (`who`: `"player"`, the member's name; members since 0.45): HP healed (max HP follows *Experience and levels*). `mana` is always 0 and does nothing (spells use slots since 0.30). |
| `buy` | `item`, `price`, `merchant` | The price of one item in a merchant's stock. Asked when the trade window opens and after each trade, so the window shows it. `merchant` is the merchant's name on the map. |
| `sell` | `item`, `price`, `merchant` | What a merchant pays for one item; -1 = not interested (it may be -1 coming in, too). |
| `craft` | `recipe`, `count`, `cancel` | Making a recipe: `count` results per make; `cancel = true` stops it ("You can't make that now."). |
| `map_enter` | `map`, `from` | The player arrived on `map` (`from` is `""` after loading or a new game). Nothing to change: queue actions. |
| `new_game` | (empty) | A new game starts, before the start map is entered: give items, set flags and variables. |
| `save` | `slot` | The game is about to be saved; variables set here are saved with it. |
| `load` | `slot` | A game was loaded. |
| `language` | `code` | The player chose another language in the options (`code`: `"de"`; 0.44), the menu still open: make texts a script keeps (`set_text`) again in it. Nothing to change. |
| `menu_open` | `menu`, `cancel` | `"pause"`, `"character"`, `"skills"`, `"spells"`, `"journal"` or `"map"` is about to open: `cancel = true` keeps it shut. |
| `damage_number` | `value`, `kind`, `text`, `color`, `size` | A damage number appears (`kind`: `"hit"`, `"crit"` or `"hurt"` = the player's side hurt): change its `text`, `color` (a colour name or `"#rrggbb"`; `""` = the usual) or `size` (× the usual). Asked once per number. |
| `effect_apply` | `target`, `effect`, `strength`, `seconds`, `cancel` | A status effect (`"poison"`, `"stun"`…) is about to start on `"player"` or a character: change its strength or length, or cancel it. |
| `party_join` | `name`, `own`, `map`, `start`, `def` | A character joined the party, whichever way (0.44): `own` is true for a member the player made on the step *Your party*, which has no events of its own; `map` is the map it joined on; `start` is true for the members picked on *Your party* joining at a new game's start, when the game shows no toasts: `if m.start { return; }` keeps a join line quiet then; `def` is its character definition's id (a member the player made: one the game made for it). Nothing to change: queue actions. |
| `party_leave` | `name`, `own`, `map`, `start`, `def` | A party member left, whichever way (0.44), as `party_join` (`start` is always false). A member the player made waits where it left: `wait_at(m.name, "tavern", "inside")` sends it to a tavern. Nothing to change: queue actions. |
| `waiting_talk` | `name`, `own`, `cancel` | The player talks to a character waiting for the party (`wait_at`, or a member the player made who left) that has no talk of its own: the engine asks whether it joins again; `cancel = true` and the function says something of its own instead. |

The SRD rules may later add hooks for rolls, checks, saving throws, initiative, turns,
rests and spells.

The example uses five. Villagers who count the player a friend (five hearts) sell 10 % cheaper and pay 10 % more
(`friend_buy_price` and `friend_sell_price` in `main.rhai`, on the `buy` and `sell` hooks). Three in `party.rhai` speak for
party members: a line from one who joins (`party_join_line` on `party_join`), and for a member the player made, the tavern it
goes to when it leaves and what it says when asked back (`party_leave_own` on `party_leave`, `party_waiting_own` on
`waiting_talk`).

## Whoever speaks

Since 0.44 a script run by an event reads **the one who set the event off**: a party member who talks to someone, walks
into a zone, opens, searches or uses something, or uses an item (walked alone, or leading the party's walk: *Make
leader*); else the hero. `speaker()` tells who it is. Inside such an event the functions that read or change "the
player" mean that member: its bag (`has_item`, `item_count(item)`, `give_item`, `take_item`; coins stay the party's
purse), its hit points (`player_hp`, `player_max_hp`), its abilities, proficiencies and checks (`ability`, `modifier`,
`is_proficient`, `check`, `passive`), its spells (`knows_spell`, `cast_spell(spell)` casts with its slot on itself), its
level and classes (`level`, `class`, `subclass`, `class_level`, `classes`), feats (`has_feat`, `feats`), attunement
(`attuned`, and since 0.45 `attune`, `end_attunement`, `item_charges`, `set_item_charges`), race (`player_race`), conditions (`has_condition(id)`, since 0.45 `exhaustion`,
`set_exhaustion`, `has_curse`, `concentrating`), saving throws (`save`), hit dice (`hit_dice`) and Heroic Inspiration
(`give_heroic_inspiration`…; all since 0.45) and alignment (`alignment`, `alignment_law`,
`alignment_morality`, `alignment_is`), sex (`player_sex`, `is_female`, `is_male`, `{speaker:sir|madam}` in texts) and
contagions (`has_disease`, `infect`, `cure_disease`); a member worships no god (`god()` is `""`, `worships(..)` false).
What belongs to the party stays the party's: money, quests, flags, variables, reputation, experience; and what only the
hero has: the god, `set_alignment`, `give_feat`. Functions given a target (`item_count(item, target)`,
`give_item_to`, `heal_character`, `"player"` in `cast_spell(spell, target, free)`) mean that target as before.
Everywhere else (the console, hooks, the clock, a map entered) the hero is meant, as before 0.44.

## Immediate and queued functions

This is the most important rule of R(ust)PG scripting.

- **Immediate** functions read or change the game state at once, while the function runs:
  `flag`, `set_flag`, `get_var`, `set_var`, `add_var`, `item_count`, `has_item`, `give_item`,
  `take_item`, and all functions that only read something (`player_hp()`, `hour()`, `modifier(…)`,
  …).
- **Queued** functions don't do anything while the function runs. They add an action to a queue,
  and the game performs the queue **after the function has returned, in order**: `say`,
  `choice`, `teleport`, `move_by`, `wait`, `heal`, `start_quest`, `play_sound`, `fly`, … (the
  [reference](#api-reference) marks every queued function).

Some queued actions **block** the queue until they are finished: a dialog waits for the player,
`choice` waits for an answer, `move_by` waits until the character arrived, `wait` waits, and
`teleport` waits for the screen fade. The game keeps running meanwhile (enemies still move), but
the queue only continues afterwards.

Because of this, the function itself never sees the result of a queued action:

```rust
fn ask() {
    choice("Buy a potion for 5 coins?", ["Yes", "No"], "buy");
    // Wrong here: the player hasn't answered yet, "buy" still has its old value.
    then_call("after_ask");          // runs once the answer is in
}

fn after_ask() {
    if get_var("buy") == 0 {         // 0 = the first option, "Yes"
        if item_count("coin") >= 5 {     // check first: take_item takes what there is
            take_item("coin", 5);
            give_item("potion", 1);
            say("Here you are.");
        } else {
            say("You can't afford it.");
        }
    }
}
```

`then_call("name")` queues a call of another function. Use it to continue after anything that
blocks: an answer, a dialog, a walk.

`queue_set_var(name, value)` is the queued twin of `set_var`: it changes a variable at its place
in the queue, e.g. after a dialog.

## Game state: flags and variables

Everything a game must remember lives in the **save game**. Scripts keep their state in two
kinds of named values, shared with the editor's actions and conditions:

- **Flags**: yes / no. `flag("met_elder")`, `set_flag("met_elder", true)`. Unset flags are
  `false`.
- **Variables**: whole numbers. `get_var("rats_defeated")`, `set_var("gold_owed", 30)`,
  `add_var("rats_defeated", 1)`. Unset variables are `0`.

Names are free text; pick clear ones (`pest_rats`, `mira_talks`). They appear in the editor's
flag and variable suggestions as soon as a script uses them.

Rhai variables (`let x = …`) only live while a function runs. Anything that must survive until
the next call, or a save and load, goes into a flag or variable.

The rest of the game state (inventory, quests, abilities, proficiencies, spells, spell slots, opened chests, defeated
enemies, …) is saved too, and scripts change it through the API functions.

## Targets and `SELF`

Functions that act on an entity take a **target**:

- `"self"` — the entity that owns the trigger which called the script (the shrine above);
- `"player"` — the player;
- any other text — the entity with that **name** on the current map (set the name in the
  editor's Inspector, e.g. `mira`, `guard`).

`SELF` is a number: the owner's id (uid), or `-1` when there is no owner (spells,
callbacks). `say(SELF, "…")` shows the owner's name as the speaker. `SELF` is only visible in the function the
trigger calls; a helper function it calls doesn't see it, so pass it on as an argument
(`helper(SELF, …)`). The target `"self"` works everywhere.

## Positions, numbers and text

- **Positions** are in **tiles**: `x` from the left, `y` from the top of the map. Fractions are
  allowed: `10.5` is the middle of tile 10. `player_x()` / `player_y()` are where the player's
  feet are; the player's chest is about `player_y() - 0.7`.
- **Radii** and **speeds** are in tiles (tiles per second), **times** in seconds.
- Positions, radii, speeds and times can be integers or decimals (`light_at(3, 4.5, 2, 10)`).
  Counts, amounts, hit points, levels, quest stages and tile offsets are **whole numbers**
  (`give_item("coin", 3)`, `heal(2)`, `move_by("mira", 2, 0)`). Rhai doesn't convert decimals
  to integers by itself; use `to_int()` if needed: `heal((max / 2.0).to_int())`.
- **Ids** (items, maps, spawn points, sounds, quests, proficiencies, spells, textures, prop states)
  are strings exactly as the definitions' ids: `give_item("potion", 1)`.
- **Text placeholders** work in `say`, `choice` and with `text(…)`:
  - `{player}` — the player's name;
  - `{leader}` — the name of the one who leads the party: the hero's, unless a party member leads (*since 0.44*);
    as a dialog's speaker it shows the leader's portrait;
  - `{sir|madam}` — the first word for a male player character, the second for a female one
    (`{his|her}`, `{hero|heroine}`, …);
  - `{speaker}` — the name of the one who speaks for the party (a member, else the hero), and
    `{speaker:sir|madam}` the word by that one's sex (*since 0.44*);
  - `{name}` — the value of the variable `name`, e.g. `"You have defeated {rats_defeated} giant rats."`;
  - `{key:ACTION}` — the key the player uses for an action (as set on the Controls page), as
    text: `"Press {key:interact} to talk."` says "Press E". Action
    ids: `confirm` (also `interact`), `attack`, `character`, `skills`, `spells`, `map`, `journal`,
    `switch_weapon`, `command`, `quick1` … `quick8` and the others of the Controls page.
- **Translations**: the texts of `say(…)` and `choice(…)` are looked up in the game's language
  files (`lang/<code>.ron`, the *Languages* page) like dialogs in triggers, by the
  exact text before the placeholders are filled in. Write a text as **one string with
  placeholders**, `say("Mira", "Hi, {player}! You came {visits} times.")`, not glued together
  (`"Hi, " + player_name() + "!"`): a glued text only exists while the game runs, so the
  translation template can't list it and no translation matches it.
- **Feet and pounds**: functions take and return the rules' units (`fall(20)` is 20 feet,
  `carried_weight()` pounds, `npc_stat(target, "speed")` feet). What the game itself shows players
  follows their language (metres and kilograms in every language but English: *Feet or metres* in
  [Languages](12-languages.md#feet-or-metres)); a number a script puts into a text is shown as it
  is, so write the unit into each translation of that text.

## Writing scripts in the editor

![The script editor](../images/editor-script.webp)

*Story › Scripts* in the Project browser lists the script files; a click opens one in a tab, with
its functions as an outline beside the text (a click jumps to one). **+ New script** creates a
file. The text is checked as you type; *Save all* (Ctrl+S) writes it.

- **Completion**: while you type, the editor suggests engine functions (with their parameters),
  your own functions, keywords and `let` variables. Ctrl+Space shows all suggestions; ↑ ↓ choose,
  Tab or Enter accept, Esc closes.
- **Arguments**: inside the quotes of an id argument the editor offers exactly what fits:
  items for `give_item("`, maps and then that map's spawn points for `teleport(`, textures
  for `fly(` and `effect(`, script functions for `then_call(`, `aim(` and `fly`'s callback, quests,
  sounds, flags, variables and targets. Right after `(` or `,` the list opens at once and
  accepting inserts the id with its quotes.
- **Parameter hint**: the line above the editor shows the call around the cursor with the current
  parameter highlighted and a short description, for engine functions and your own functions.
- **Ctrl+click** a function name to jump to its definition, also in another file.
- **Find** (Ctrl+F, with the text chosen in the script if any): finds as you type and marks every
  place in the text; Enter or F3 goes to the next, Shift with them to the one before, *Same case*
  makes upper and lower case count, Escape closes the bar. **In all scripts** lists the places in
  every script of the project (file, line and the line's text); a click goes there, in another
  file's tab too.
- **Problems**: what doesn't compile, ids that don't exist in the project (a misspelled item, a
  missing spawn point, an unknown texture) and calls of functions that neither your scripts, an
  enabled plugin, the engine nor Rhai have are said at their line, underlined in red; the project
  check says them too. (Not checked: a function of a module, `m::f()`, and one you ask for first with
  `is_def_fn("f", 0)`.)
- **Renames**: renaming an item, map, sound or texture in the editor also updates the ids in
  scripts, where they are passed directly to an API function.

### Trying scripts while the game runs

Play-tests started from the editor (F5 / F6, the Play tab) run the game with `--dev`:

- **Hot reload**: saving a script (Ctrl+S in its tab, or any editor writing
  `scripts/*.rhai`) reloads all scripts within half a second; a toast says *Scripts reloaded*.
  Triggers, conditions and spells use the new functions from then on. If a file has an error,
  the game keeps running the previous scripts and shows the error (toast and console) until it
  is fixed.
- **Console** (F4): pauses the game and takes commands. `call FN` runs a script function,
  `give ITEM [N]` / `take ITEM [N]`, `money CP` / `pay CP`, `flag NAME on|off`, `var NAME V`, `settime H`,
  `teleport MAP SPAWN`, `hp N`, `hurt N` (damage on the hero), `xp N`, `effects`, `status`, `times [N]` (the script functions that
  took the most time, see *Slow calls* below), `reload`, `clear`, `help`. Any other
  line is run as Rhai with your functions available, and its value is printed:

  ```text
  > item_count("coin")
  12
  > set_flag("shrine_lit", true)
  > give_item("potion", 3); quest_stage("pest_control")
  1
  ```

  `print(...)` output and script errors appear in the console too. Up / Down bring back earlier
  lines, Esc clears the line (and closes the console when it is empty), F4 closes it. Actions
  that take time (dialogs, teleports, walking) run once the console is closed.
- **In the editor's Play tab** the same console is a panel under the game (*Console* on its bar,
  with a line to type), and **Script errors** lists what went wrong in the scripts while the game
  ran (a file that doesn't compile, a call that failed, a line of the Console or of *Run in the
  game…* that failed, as `console LINE: …`): a click on one opens the script at its line (for a
  console line, the line of the project's function it failed in). A script's outline runs a function in the game (right-click it, **Run in the game…**; a
  function with parameters asks for their values).

Exported games ignore `--dev`: players never get the console.

---

## API reference

*(queued)* marks functions that add an action to the queue (see
[Immediate and queued functions](#immediate-and-queued-functions)). All others act immediately
or only read something. Names in `code` are parameters; overloads are listed separately.

### Flags and variables

| Function | Description |
|---|---|
| `flag(name)` | Whether a flag is set (`false` if it was never set). |
| `set_flag(name, value)` | Sets (`true`) or clears (`false`) a flag. |
| `get_var(name)` | Value of a variable (`0` if unset). |
| `set_var(name, value)` | Sets a variable to a whole number. |
| `add_var(name, amount)` | Adds to a variable (negative subtracts). |
| `queue_set_var(name, value)` | Sets a variable when the queue reaches it, e.g. after a dialog. *(queued)* |
| `get_text(name)` | A **text variable** (`""` if unset): a name or a word, shown by `{name}` in texts like number variables (a text variable wins over a number variable of the same name). |
| `set_text(name, value)` | Sets a text variable; saved. |
| `input_number(text, var, min, max)` | Asks the player for a whole number between `min` and `max` in a window with `text`, and puts it into variable `var`; the event waits. *(queued)* |
| `input_text(text, var, max_length)` | Asks the player for a text (a name, a password) of at most `max_length` letters, prefilled with the text variable's value, and puts it into text variable `var`; the event waits. *(queued)* |

```rust
fn name_the_horse() {
    input_text("What will you call your horse?", "horse", 12);
    say("{horse} snorts happily.");
}
```

### Inventory

| Function | Description |
|---|---|
| `item_count(item)` / `item_count(item, target)` | How many of an item the player carries; for a coin, how many of it the purse could pay (the hero keeps money as a value, not coins). With a target: how many of an item one of the party carries, in their own bag and worn or held: `"player"` = the hero (as `item_count(item)`), a party member's name, or `"self"` on the member's own triggers, e.g. `item_count("rope", "dagny")`. `-1` when that is no party member on this map. Each member has an inventory of their own: move things with `take_item_from` and `give_item_to` (below), e.g. `take_item_from("dagny", "rope", 1); give_item_to("bram", "rope", 1);` hands a rope from Dagny to Bram (both queued: a count read in the same script still sees the old one). *(the target since 0.44)* |
| `has_item(item)` | Whether the player carries at least one (in an event a party member set off: that member, [whoever speaks](#whoever-speaks)). |
| `give_item(item, count)` | Gives items to the player (coins go into the purse; in an event a party member set off: into its bag). Returns how many did **not** fit into the inventory (`0` = all fit). |
| `take_item(item, count)` | Takes up to `count` items from the player (in an event a party member set off: from its bag; also from the equipment slots; coins from the purse, by their worth). Returns how many were taken, which can be fewer: check `item_count` first when the player must pay. |

### Money

Money is the SRD's five coins (since 0.31): items with a *coin worth* in copper pieces (copper 1,
silver 10, electrum 50, gold 100, platinum 1000). These functions count every coin the player
carries and give change in the fewest gold, silver and copper pieces, so a script never adds up
coins itself.

| Function | Description |
|---|---|
| `money()` | The player's money in copper pieces: every coin carried by its worth. *(since 0.31)* |
| `give_money(cp)` | Gives money in the fewest gold, silver and copper pieces: `give_money(250)` = 2 gp 5 sp. *(since 0.31)* |
| `take_money(cp)` | Takes money from the player's coins and gives the change back; `false` (nothing taken) when they have less. *(since 0.31)* |
| `eat(days)` | The player eats this many days' worth of food (a ration = 1, a meal = 0.5): what *Food and water* counts when the project's rules turn it on (the *Rules* page). *(since 0.32)* |
| `drink(days)` | The player drinks this many days' worth of water (a waterskin = 0.5, a well = 1), counted like `eat`. *(since 0.32)* |
| `carried_weight()` / `carried_weight(target)` | Pounds the player carries: the bag and what they wear and hold (the purse weighs nothing). Their capacity is STR × 15 (`carrying_capacity()`). With a target: pounds one of the party carries: `"player"`, a party member's name or `"self"`; a member's own bag and gear only (what one carries never counts for another). `-1` when that is no party member on this map. *(since 0.32; the target since 0.44)* |
| `carrying_capacity()` / `carrying_capacity(target)` | The carrying capacity in pounds of the hero, or of a party member (`"player"`, a name, `"self"`; `-1` for none): STR × 15, by the SRD 5.2.1 half for a Tiny creature, twice for Large, four times for Huge, eight times for Gargantuan (a member's STR and size from its stat block). Over it one moves at 5 ft, over twice it not at all. *(since 0.44)* |
| `fall(feet)` | The player falls this many feet (a trapdoor, a collapsing floor): 1d6 bludgeoning per 10 ft (at most 20d6) into the roll log, prone for a moment; they stay where they are. *(since 0.32)* |
| `in_chasm(who)` | Whether `"player"`, `"self"` (also `SELF`) or a character on this map (name or uid) lies at the bottom of a chasm it fell into (a ground material with a *Depth*, see the manual's *Chasms and ravines*). *(since 0.42)* |
| `is_chasm(x, y)` | Whether tile (x, y) of this map is a chasm: its ground is a material with a depth, no deck (a bridge) carries walkers over it, and the collision layer doesn't paint it walkable. *(since 0.42)* |
| `climb_out(who)` | `"player"`, `"self"` or a character at the bottom of a chasm tries to climb out: Strength (Athletics) DC 10 up to 20 ft deep, DC 15 deeper; one with a climbing speed or flying needs no roll. In a fight only on its turn, and it takes all its movement; on success it stands on the rim it fell from (or the nearest free square). *(queued, since 0.42)* |
| `format_money(cp)` | A sum as it reads in the player's language: `format_money(150)` = `"1 gp 5 sp"`. Put it into a text variable (`set_text`) to show it in a dialog. *(since 0.31)* |

```rust
fn buy_map() {
    if take_money(500) {                   // 5 gp
        give_item("treasure_map", 1);
        say("Here, mind the dragons.");
    } else {
        set_text("price", format_money(500));
        say("That's {price}, friend.");
    }
}
```

A temple's service for a dead party member is such a function too ([Gameplay › Death in the
party](09-gameplay.md#death-in-the-party); the example's priests share a longer one, `raise_fallen`, in
`scripts/faith.rhai`): a priest raises the first of the fallen for a fee, if the party brought the body.

```rust
fn raise_service(priest) {
    let fallen = dead_members();
    if fallen.len() == 0 { return; }
    let name = fallen[0];
    if !has_body(name) {
        say(priest, "Bring me the body, and I can help.");
    } else if take_money(60000) {          // 600 gp, in copper
        play_sound("magic_heal");
        revive(name, 0);                   // 0 = all hit points
        say(priest, "It is done.");
    } else {
        say(priest, "The offering is 600 gold pieces.");
    }
}
```

#### Magic items

Magic items (since 0.31; see *Magic items* in [Gameplay](09-gameplay.md)) work by their
definition. These functions let a story attune the hero or play with an item's charges.

| Function | Description |
|---|---|
| `attuned(item)` | Whether the hero is attuned to the magic item. *(since 0.31)* |
| `attune(item)` | Attunes the hero ([whoever speaks](#whoever-speaks)) to a magic item they carry at once: no hour passes, else the rules are those of T in the window. `false` when they don't have it, it needs no attunement, it is for other classes or races (`attune_by`; until 0.45 not asked), they are attuned to it already, or to three items. A cursed item curses them ([Gameplay › Curses](09-gameplay.md#curses)). *(since 0.31)* |
| `knocked_out(name)` | Whether a fight knocked out a character of this name (or definition id) instead of killing it: the player chose *Knock out* at its finishing blow. A bandit to bring in alive: `if knocked_out("Bandit Chief") { … }`. *(since 0.32)* |
| `end_attunement(item)` | Ends the hero's attunement to a magic item; `false` when they weren't attuned, or while a cursed item's curse binds them. *(since 0.31)* |
| `item_charges(item)` | The charges left on the hero's first stack of a magic item (worn first, then the bag); `-1` when they don't have it or it has no charges. *(since 0.31)* |
| `set_item_charges(item, charges)` | Sets the charges left on the hero's first stack of a magic item (at most its charges); `false` when they don't have it or it has no charges. *(since 0.31)* |

```rust
fn shrine_blessing() {
    if item_charges("wand_of_magic_missiles") == 0 {
        set_item_charges("wand_of_magic_missiles", 7);
        say("The wand hums with new power.");
    }
}
```

### Player

| Function | Description |
|---|---|
| `player_name()` | The name the player chose. |
| `player_sex()` | `"male"` or `"female"`: the speaker's (*since 0.44*: a member who speaks, else the hero). |
| `player_race()` | The player's race id (*Characters › Races*), e.g. `"elf"`, or a project's own subrace's (a *Player race* condition for its race matches it too); `""` without one. |
| `knows_language(language)` | Whether the hero speaks a language (`"dwarvish"`, `"elvish"`…): their race's, the creator's picks and their background's. *(since 0.28)* |
| `has_resistance(damage)` | Whether the hero resists a damage type (`"fire"`, `"poison"`…): their race's, a dragonborn's ancestry. *(since 0.28)* |
| `background()` | The hero's background id (*Characters › Backgrounds*), `""` without one. *(since 0.28)* |
| `alignment()` | The hero's alignment (in an event a party member set off: that member's) as words: `"lawful good"`, `"neutral"`, `"chaotic evil"`…; `""` when the hero has none (the creator's *Alignment* step switched off, `set_alignment("")`). *(since 0.42)* |
| `alignment_law()` | The law axis of it: `"lawful"`, `"neutral"` or `"chaotic"`; `""` without an alignment. *(since 0.42)* |
| `alignment_morality()` | The morality axis of it: `"good"`, `"neutral"` or `"evil"`; `""` without an alignment. *(since 0.42)* |
| `alignment_is(test)` | Whether the hero's alignment passes a test, as the condition *Alignment is…* does: the whole (`"lawful good"`), one axis (`"good"`, `"any good"`, `"chaotic"`) or a set (`"lawful or neutral good"`); `!alignment_is("evil")` = not evil. A hero without an alignment passes none. *(since 0.42)* |
| `set_alignment(alignment)` | Sets the hero's alignment: `set_alignment("chaotic good")`, `set_alignment("neutral")`; `""` = none. *(queued, since 0.42)* |
| `set_alignment_law(law)` | Moves the hero's alignment on the law axis only (`"lawful"`, `"neutral"`, `"chaotic"`), the morality kept; a hero without one starts from Neutral. *(queued, since 0.42)* |
| `set_alignment_morality(morality)` | Moves it on the morality axis only (`"good"`, `"neutral"`, `"evil"`): `set_alignment_morality("evil")` after a dark deed. *(queued, since 0.42)* |
| `god()` | The id of the god the hero worships (*Characters › Gods*), `""` for none. *(since 0.42)* |
| `worships(god)` | Whether the hero worships that god; `worships("")` = any god at all. *(since 0.42)* |
| `set_god(god)` | The hero worships that god now; `""` = none (an unknown id is refused with a line in the log). *(queued, since 0.42)* |
| `god_alignment(god)` | A god's alignment as words (`"lawful good"`; `""` for an unknown god or one without): a priest compares it with `alignment()`, e.g. Brother Ansel in the example's chapel (`scripts/faith.rhai`). *(since 0.42)* |
| `race_choice(choice)` | What the hero picked for a racial choice in the creator, as an array: `race_choice("elven-lineage")` = `["drow"]`, `race_choice("draconic-ancestry")` = `["draconic-ancestry-red"]`; empty when nothing was picked. *(since 0.28)* |
| `carry(target, prop)` | A character (or `"player"`) carries a prop in both hands, e.g. `carry("player", "crate")` (a prop with a 3D model is shown in front of the chest; one drawn from a picture isn't); while carrying it holds nothing else and the player can't attack. *(queued)* |
| `stop_carrying(target)` | Puts down what a character carries. *(queued)* |
| `player_carrying()` | The prop the player carries (`""` = none). |
| `player_faction()` | The player's faction id (the *World* page's factions): their race's, else the player character's; `""` without one. |
| `standing(faction)` | The player's standing with a faction, -100 to 100. It starts at 100 for the player's own faction, 50 for friendly, 0 for neutral and -50 for hostile factions (the attitude table); at -20 or below the faction's characters attack the player. |
| `change_standing(faction, amount)` | Raises the standing (a negative amount lowers it); the faction's characters turn hostile or calm down at once. *(queued)* |
| `set_faction(target, faction)` | A character on this map (`"self"`, a name) or `"player"` joins a faction; `""` = back to its own (the placed character's, its definition's, its race's). Saved; who attacks whom changes at once. *(queued)* |
| `faction_of(target)` | The faction id a character belongs to now: `"player"`, `"self"` (also `SELF`) or a name on this map; `""` = none. |
| `is_female()` / `is_male()` | The speaker's sex (*since 0.44*; else the player character's). |
| `player_hp()` | Current hit points (in an event a party member set off: that member's). |
| `player_max_hp()` | Maximum hit points. |
| `player_x()` / `player_y()` | Position in tiles (fractional; the feet). |
| `player_facing()` | `"up"`, `"down"`, `"left"` or `"right"`. |
| `heal(amount)` | Restores hit points; a negative amount hurts the player. *(queued)* |
| `heal_character(name, amount)` | Restores a character's hit points (a companion, any character with HP; `"player"` = the player); a negative amount hurts it. *(queued, since 0.27)* |
| `current_map()` | Name of the current map. |
| `set_home(map, owned)` | Makes a map one of the player's homes (`true`) or no longer (`false`): furniture items can be placed there ([Gameplay › Homes and furniture](09-gameplay.md#homes-and-furniture)). Saved with the game. |
| `is_home(map)` | Whether a map is one of the player's homes. |

### Dialogs and flow

| Function | Description |
|---|---|
| `say(text)` | Shows a dialog box and waits for the player. *(queued, blocks)* |
| `say(speaker, text)` | Dialog with a speaker name. The dialog shows the speaker's portrait when the name fits a character: `"{player}"` (or the player's name) for the hero's own lines, a character on the map or a character definition otherwise (*Dialog portraits* in the README). *(queued, blocks)* |
| `say(entity, text)` | Dialog with an entity's name as speaker: `say(SELF, "…")`. *(queued, blocks)* |
| `say_at(at, text)` / `say_at(at, speaker, text)` | Dialog at the `"top"`, `"middle"` or `"bottom"` of the screen. Every dialog text may hold message codes: `{c:gold}…{/c}` colour, `{i:item}` an icon, `{w:0.5}` a pause, `{s:2}` the typing speed, `{name:…}` the name box ([Events](07-events.md#message-codes)). *(queued, blocks)* |
| `say(speaker, text, options)` | The same with options: `#{ mood: "worried" }` shows the speaker's portrait for that mood (a *Moods* entry of its character definition) for this line, e.g. `say("Elder Rowan", "The lights are back...", #{ mood: "worried" });`; `#{ emote: "joy" }` shows an emotion over the speaker's head while the line is up (the speaker found like an `emote` target, also by its character's name). Also `say(SELF, text, options)`. *(queued, blocks)* |
| `emote(target, emotion)` | Shows an emotion over a character's head for 2.5 s: a small animated icon that follows it. `emotion` is an animation of a sprite sheet of the kind *Emotions* (the starter set: `surprise`, `confused`, `anger`, `joy`, `love`, `embarrassed`, `sad`, `fear`, `sleepy`, `thinking`, `idea`, `music`, `sweat`, `annoyed`). `target`: `"player"`, `SELF` / `"self"`, a placed character's name, or a character's display name. *(queued)* |
| `emote(target, emotion, options)` | Like `emote()`; options `#{ seconds: 4 }` (below 0: until `clear_emote`), `wait: true` (the following actions wait until it is over), e.g. `emote("guard", "surprise", #{ wait: true, seconds: 1.2 });` *(queued)* |
| `clear_emote(target)` | Takes the character's emotion away. *(queued)* |
| `carried_items()` | The ids of the items the hero carries, worn and held first, then the bag, each once: `for id in carried_items() { ... }`. In an event a party member set off: that member's. A dead member's body is not among them. *(since 0.48)* |
| `item_title(item)` | An item's name as players read it, in their language (`""` when there is no such item). *(since 0.48)* |
| `item_weight(item)` | What one of an item weighs, in pounds. *(since 0.48)* |
| `used_item()` | The item the player used on the trigger's owner, in a script its *Use item* trigger runs (`""` for other events): one trigger for any item can tell them apart, e.g. gifts. |
| `self_name()` | The name of the placed character or prop whose trigger runs the script (`"tomas"`; `""` if it has none): one script on a definition's trigger can tell its characters apart. |
| `self_text()` | What the placed prop or character whose trigger runs the script says where it stands: its *Text* in the map's Inspector (`""` if it has none). A definition's event reads it, so one sign definition says something else at every place: `let t = self_text(); if t != "" { say(t); }` (the library's signs and notice boards do this). *since 0.36* |
| `is_consumable(item)` | Whether an item is used up when used. When a *Use item* trigger reacts to a consumable item, the game has already taken one, so a script that takes the item itself checks this first. |
| `bark(target, text)` | A short line in a speech bubble over a character's head (`"player"` too) that doesn't stop play, e.g. `bark(SELF, "Fresh bread!");`. It stays for 2 to 7 s by its length; placeholders work and the line is translated like dialogs. *(queued)* |
| `bark(target, text, seconds)` | Like `bark()`, for `seconds`. *(queued)* |
| `rush_to(target, to)` | A fighting character (*Chase* behaviour) runs to where another character (or `"player"`) is, following it for 15 s along the way around trees and walls, and fights whoever it sees on the way: `rush_to("outlaw_1", SELF);` when a chief calls his men. *(queued)* |
| `mood(target, mood)` | A character's portrait shows that mood (its definition's mood portrait) from now on, until changed or the running event is over; `""` = its usual portrait. `target`: a character on the map, or a character definition's id or name. *(queued)* |
| `choice(text, options, var)` | Asks a question with answers `["Yes", "No"]`; the chosen index (0 = first) goes into variable `var`. *(queued, blocks)* |
| `choice_shown(text, options, shown, var)` | Like `choice()`, offering only the answers whose entry in `shown` is `true` (`[true, alignment_is("good"), alignment_is("evil"), true]`; a missing entry: shown); the variable gets the answer's own number, the hidden ones counted, or -1 when none is shown (nothing is asked then). *(since 0.42)* *(queued, blocks)* |
| `wait(seconds)` | Pauses the queue. *(queued, blocks)* |
| `then_call(function)` | Calls another script function when the queue gets there. *(queued)* |
| `call_common(id)` | Runs a common event's actions ([Definitions › Common events](05-database.md#common-events)) when the queue gets there, e.g. `call_common("quest_reward");`. *(queued)* |
| `emit(event)` | Fires a custom event: triggers *On Custom event* with that name run before the rest of the queue. *(queued)* |
| `text(text)` | Returns the text with [placeholders](#positions-numbers-and-text) filled in. |
| `random(n)` | A random whole number from `0` to `n - 1`. |

### Maps and entities

| Function | Description |
|---|---|
| `teleport(map, spawn)` | Moves the player to a spawn point on a map (also the current one). *(queued, blocks)* |
| `set_active(target, active)` | Shows or hides an entity. Hidden entities don't collide or react. Saved. *(queued)* |
| `set_state(target, state)` | Switches a prop to one of its states (its look, solid or not). Saved. A broken one (a door broken open) put into another state is whole again (since 0.48). *(queued)* |
| `set_locked(target, locked)` | Locks or unlocks a prop without a key (unlocking applies its *on unlock* effect; an unlocked **door** stays closed until someone opens it). Locking closes it; a broken one is whole again then (since 0.48). *(queued)* |
| `is_locked(target)` | Whether a prop on this map (`SELF`, a name) is locked; `false` for props without a lock. |
| `move_by(target, dx, dy)` | Walks a character by whole tiles. *(queued, blocks until it arrives)* |
| `face(target, direction)` | Turns a character: `"up"`, `"down"`, `"left"`, `"right"`. *(queued)* |
| `patrol(target)` | Starts the character's own patrol route (set in the editor). *(queued)* |
| `patrol(target, points)` | Patrols the given waypoints `[[x, y], [x, y], …]` (whole tiles); one point = walk there and stay. *(queued)* |
| `stop_patrol(target)` | Stops a patrol: the character stands where it is. *(queued)* |
| `stop_schedule(target)` | The character stops following its daily schedule (set in the editor) and stays where it is. Saved. *(queued)* |
| `sleep(hours)` | The player sleeps (camping, an inn keeper's "Rest"): the screen fades, the clock moves on, HP and spell slots are restored, timed effects end, then *Woke up* triggers run. Refused with enemies nearby. *(queued, blocks)* |
| `is_sitting()` / `is_sleeping()` | Whether the player sits on furniture / lies in a bed (or the night is passing). |
| `lockpick(dc, var)` | Picks a lock in a custom puzzle: a DEX (Thieves' Tools) check against the DC; 1 (picked) or 0 goes into the variable, e.g. `lockpick(15, "vault"); then_call("vault_result");`. Until 0.27 the lockpicking game. *(queued)* |
| `pick_pocket(name)` | The one who acts tries the pocket of that character: a DEX (Sleight of Hand) check against its passive Perception ([Picking pockets](09-gameplay.md#picking-pockets)). Unnoticed they get all its coins, else one of the first thing it carries. Its *Pocket picked* or *Pocket: caught* triggers say how it went *(queued)* *(since 0.45)*. |
| `near(x, y, tiles)` | What stands within so many tiles of tile x, y (`0` = on the whole map), the nearest first: an array of maps with `target` (`"#uid"`, which every function that takes a target understands), `uid`, `kind` (`"character"`, `"prop"`, `"item"` lying on the ground, `"corpse"`), `id` (its definition's), `title`, `x`, `y`, `distance` (tiles), `toward` (`"north"` … `"north-west"`, `"here"`), `state` and `states` (a prop's), `type` (a creature's: `"beast"`), `mind` (its Intelligence), `hostile`, `party`, `alive`, `locked`, `lockable` (it has a lock) and `magic`: `for t in near(x, y, 6) { if t.states.contains("lit") { set_state(t.target, "lit"); } }`. *(since 0.46)* |
| `use_thing(target)` | Works a thing from afar as if the player used it (a door, a lever, a chest: *Mage Hand*); its *Interact* triggers run. *(queued, since 0.46)* |
| `reveal_map(x, y, tiles)` | Uncovers the map around tile x, y on the minimap and the map window, as if the hero had been there. *(since 0.46)* |
| `turn_hostile(target)` | A character on this map turns hostile to the party for 24 hours of the world: it fights or runs off the map as *When it turns hostile* of its definition says ([Characters](06-characters.md#who-fights-and-who-flees)), and its *Turns hostile* triggers run. Saved. *(queued, since 0.46)* |
| `calm_down(target)` | A character that turned hostile calms down: its faction's standing and its definition decide again. *(queued, since 0.46)* |
| `send_home(target, map, spot)` / `send_home(target, map, spot, options)` | Sends a character home, healed and calm, out of the fight it may be in: to a spawn point, a piece of furniture (a bed it lies in) or a tile `"x,y"` of a map (`""` = this one), e.g. `send_home("elder", "house", "elders_bed", #{ hour: 7.0 });`. It stays there, its daily routine off, until the clock next shows `hour` (without it: until it is sent elsewhere); `heal: false` leaves it as hurt as it is, `calm: false` as hostile. The same character all the while: name, quests, events ([Events](07-events.md)). Saved. *(queued, since 0.46)* |
| `unlock_achievement(id)` | Unlocks an achievement (*Story › Achievements*) for the player: a toast, kept across save games. *(queued)* |
| `achievement_unlocked(id)` | Whether the player has unlocked an achievement (in any game). |
| `open_store(name, title, slots)` | Opens a **store** of the party's under a title: a chest's window for a bag that lies on no map. It is opened from anywhere and saved with the game, e.g. `open_store("wagon", "The wagon", 24)`. `slots` (1 to 64) is its limit: how many stacks it holds. The store is made when there is none of that name yet; made smaller later, it keeps the slots that hold something. Beside it stands the bag of the hero, or of the party member who set the event off. *(after the event, saved; since 0.48)* |
| `has_store(name)` | Whether the party has a store of that name, empty or not. *(since 0.48)* |
| `fetch_item(item)` | One of an item comes into the hero's bag (in an event a party member set off: that member's) from wherever it lies without anybody carrying it, on any map. Returns where it was: `"store"` (a store of the party's), `"chest"` (a container that was opened, or a corpse) or `"ground"` (dropped there); `"full"` when it lies somewhere but the bag has no free slot; `""` when it lies nowhere: somebody has it, a merchant too, or there is none. *(immediately, saved; since 0.48)* |
| `open_crafting(station)` | Opens the crafting window with the recipes of a station (*Items › Recipes*), e.g. `open_crafting("alchemy")` on an alchemy table's trigger. *(queued)* |
| `open_crafting(station, title)` | The same with a window title, e.g. `open_crafting("anvil", "Smithy")`. *(queued)* |
| `can_craft(recipe)` | Whether the player has the ingredients (and the tools and proficiency it needs) to make a recipe once. |
| `follow(target)` | The character joins the player as a companion: it follows from map to map and fights hostile characters near the player. Only placed, friendly characters can. Saved. *(queued)* |
| `stop_following(target)` | The companion leaves: on its own map it stays where it is, elsewhere it goes back to where it is placed. *(queued)* |
| `is_companion(name)` | Whether the character with that name follows the player. |
| `companion_count()` | How many companions follow the player. |
| `join_party(target)` | The character joins the party: the same as `follow(target)` (both names stay). Not when the party is full (the setting *The party's size* under *Hero & party*): then nothing changes and the game says so. One that isn't on this map comes to the hero from wherever it is: a character waiting (`wait_at`), a member the player made, or a character placed on any map, by its name or its definition's id. A member with a class who joins below the hero's level is given exactly the least experience of the hero's level (with experience and levels on); its new levels' choices wait in the level-up window. *(queued, since 0.44)* |
| `leave_party(target)` | The party member leaves: the same as `stop_following(target)`. A member the player made on the step *Your party* waits where it left (`wait_at` sends it elsewhere). *(queued, since 0.44)* |
| `wait_at(target, map, spawn)` | A character who isn't in the party waits from now on at a spawn point of a map: by name (a ready-made character, a member the player made, one waiting already) or `"self"` (the script's owner, e.g. in its *Left the party* event, also when it just headed home to another map). Its placement stays away (its schedule off) and it stands there, on that map or this one, until it joins again; `join_party(name)` asks it from any map, and talked to without talk of its own it asks whether it joins again ([Gameplay › Building the party](09-gameplay.md#building-the-party)). Not a party member (`leave_party` first) nor a dead one. E.g. in a *Left the party* event: `let taverns = [["tavern", "inside"], ["dock_tavern", "door"]]; let t = taverns[random(2)]; wait_at("self", t[0], t[1]);`. *(queued, saved; since 0.44)* |
| `wait_at(target, map)` | `wait_at` at the map's first spawn point. *(queued, saved; since 0.44)* |
| `is_own_member(name)` | Whether the character with that name is a party member the player made on the step *Your party* (in the party or not). *(since 0.44)* |
| `waiting_members()` | The characters waiting for the party away from their place, as `#{ name, map, at, own }`: `at` is the spawn point, `""` for one waiting where it left, `own` true for a member the player made. E.g. `for w in waiting_members() { log(w.name + " waits on " + w.map); }`. *(since 0.44)* |
| `party_size()` | How many characters the party holds now, the hero included (a lone hero: 1). Summoned creatures don't count. *(since 0.44)* |
| `party_max()` | The most the party holds, the hero included: the setting *The party's size* (4 unless the game says otherwise). *(since 0.44)* |
| `party_full()` | Whether the party is full, so nobody more can join, e.g. `if party_full() { say("Scout", "You've company enough."); } else { join_party("scout"); }`. *(since 0.44)* |
| `leader()` | The name of the one who leads the party: `"player"` for the hero (the default), else the member's name. Outside fights the ability checks made for the party (`check`, `contest`, `passive`, `modifier`, `is_proficient` of skills and tools, the *Ability check* action, locks, traps, searching) are the leader's, and the roll log names them; saving throws stay everyone's own. *(since 0.44)* |
| `set_leader(target)` | Makes a party member lead (by name; `"self"` = the script's owner) or the hero again (`"player"`), as the player does in the member's window: not one who is down or dead. A check right after it is already the new leader's. A member who leads and leaves the party, dies or goes down hands the lead back to the hero. Saved. *(immediately, since 0.44)* |
| `walk_alone(target)` | Outside fights, the player walks that party member alone (by name; `"self"` = the script's owner), or the hero alone (`"player"`), as a left click on its row does: the others stay where they are, and the walked one is the one who acts (E, talking, chests, traps, zones). `"party"` is the same as `walk_together()`. Not a member who is down; a map change ends it. Not saved ([Gameplay › Walking alone](09-gameplay.md)). *(queued, since 0.44)* |
| `walk_together()` | The whole party walks again, the members following the hero. *(queued, since 0.44)* |
| `walking()` | Who the player walks: `"party"` (the whole party, the default), `"player"` (the hero alone) or the member's name. *(since 0.44)* |
| `speaker()` | Who set the running event off ([whoever speaks](#whoever-speaks)): a party member's name (the one who talked, walked into the zone, used the item), else `"player"` (the hero, and events nobody in particular set off: the clock, a map entered), e.g. `if speaker() == "fen" { say("Sage", "Ah, the gnome."); }`. *(since 0.44)* |
| `set_formation(id)` | The formation the party walks in outside fights ([Gameplay › Formations](09-gameplay.md)): `"columns"` (two columns, the default), `"wedge"`, `"file"` (single file), `"diamond"`, or the player's own `"own1"` / `"own2"`. The leader walks in front and the formation turns with the way it walks; fights start where everyone stands. Returns false (and says why on the log) for an unknown id. Saved. *(immediately, since 0.44)* |
| `formation()` | The id of the formation the party walks in (`"columns"` unless another was chosen). *(since 0.44)* |
| `set_own_formation(n, slots)` | Sets the player's own formation `n` (1 or 2) to `slots`, `[[column, row], ...]`: one per party member in the party's order (the leader's first, then the hero unless it leads, then the members as they joined), columns from -3 to 3 across the way the leader walks (+ = to its right), rows from 0 (the front) to 7 back; at least as many slots as the party holds (*The party's size*), at most 8, no two on one tile and nobody in front of the leader's. E.g. `set_own_formation(1, [[0, 0], [-1, 0], [1, 0], [0, 1]])`: one on each side of the leader and one behind. Returns false (and why on the log) when the slots don't fit. Saved. *(immediately, since 0.44)* |
| `is_dead(name)` | Whether the party member with that name died: it is no member any more, and magic or `revive()` brings it back ([Gameplay › Death in the party](09-gameplay.md#death-in-the-party)). *(since 0.44)* |
| `dead_members()` | The names of the party members who died, the first to die first: `for n in dead_members() { ... }`. *(since 0.44)* |
| `revive(name)` / `revive(name, hp)` | Brings a dead party member back without its body, as a temple's priests do: with 1 hit point, or `hp` (0 = all). It stands where its body lies on this map, else beside the hero, with what the body still held (its body is gone then); it joins the party again if there is room, else it stays on its own map or heads home. Returns false when nobody of that name is dead. *(queued, saved; since 0.44)* |
| `has_body(name)` | Whether a dead party member's body is at hand: carried by the hero or a party member, or lying on this map (a spell such as Raise Dead needs it). *(since 0.44)* |
| `keep_body(name, days)` | A dead party member's body keeps for `days` from now (0.5 is half a day), wherever it is: it doesn't decay, and that time doesn't count for the time limits of the magic that brings back the dead (*Gentle Repose*). For one that keeps already the longer of the two counts. Returns false when nobody of that name is dead, or `days` is 0 or less. *(immediately, saved; since 0.48)* |
| `order(target, order)` | Tells a companion (or `"all"`) what to do, like the player's orders menu (B): `"attack"` (fight enemies near the player, the default), `"defend"` (only what hunts the player or the companion), `"passive"` (no fighting, back away from enemies), `"stay"` (wait where it is, fighting what comes close) or `"follow"`. Saved. *(queued)* |
| `order_of(name)` | How a companion fights: `"attack"`, `"defend"` or `"passive"` (`""` if no companion has that name). |
| `is_staying(name)` | Whether a companion was told to stay where it is. |
| `open_companion(target)` | Opens a companion's window — its gear and bag next to the player's inventory — once the running event is over, e.g. after a dialog's "Let me see your gear". *(queued)* |
| `follow_schedule(target)` | The character follows its daily schedule again: it heads for the stop of the current hour. *(queued)* |
| `open_shop(target)` | Opens a merchant's trade window. *(queued)* |
| `add_stock(target, item, count)` | Adds items to a merchant's stock (a new line at the item's value), e.g. what a villager produced. *(queued)* |
| `set_stock(target, item, count)` | Sets how many of an item a merchant has; `0` removes it from the stock. Unlimited lines stay unlimited. *(queued)* |
| `stock_of(target, item)` | How many of an item a merchant on the map has (`999` for unlimited, `0` if none or no merchant). |
| `defeated_count(character)` | How many characters of a definition the player has defeated (the bestiary's count), e.g. `defeated_count("giant-rat")`. |
| `hp_of(target)` | A character's HP right now: `"player"`, `"self"` (or `SELF`) or the name of a character on this map; `-1` if there is none (or it can't be hurt). |
| `corpses()` | The [corpses](09-gameplay.md#corpses-and-loot) lying on this map (defeated characters holding their loot), as an array of uids, the oldest first. *(since 0.38)* |
| `loot_left(corpse)` | How many items a corpse on this map still holds (`0` = emptied), by its uid from `corpses()` or `SELF` in its *Looted* trigger; `-1` when there is no such corpse (it went, or it lies on another map). *(since 0.38)* |

A character's *HP below %* trigger runs when its HP falls below that share of its max HP and it
survives the hit, e.g. a boss calling for help at half its HP. It runs again if the character
is healed above the threshold and falls below it once more; tick *once* to prevent that.

```rust
fn ogre_hurt() {                      // the ogre's "HP below 30 %" trigger runs this
    say(SELF, "You will pay for that!");
    if hp_of(SELF) < 3 { apply_condition("self", "frightened", 10); }   // and runs off
}
```

A character's *Looted* trigger runs when the hero closes its corpse's loot window having taken
something from it; `SELF` is then the corpse, so `loot_left(SELF)` says what is still in it:

```rust
fn chief_looted() {                   // the bandit chief's "Looted" trigger runs this
    if loot_left(SELF) == 0 { set_flag("chief_stripped", true); }
    let left = 0;
    for c in corpses() { left += loot_left(c); }
    if left > 0 { say("", "There is more to take here."); }
}
```

#### World maps and travel

[World maps](09-gameplay.md#world-maps-and-travel) (*World › World maps* in the Project
browser) have places and the routes between them; the party travels on their travel screen.
Place ids are the ids of a world map's places.

| Function | Description |
|---|---|
| `open_world_map(world)` | Opens the travel screen of a world map, the party at the place whose map this is (else where it was last on that world map). *(queued, since 0.38)* |
| `open_world_map(world, place)` | The same with the party at `place`, which becomes known. *(queued, since 0.38)* |
| `travel_to(world, place)` | The journey to `place` starts at once along the route from where the party is, whatever the route needs (a ferry paid, a guide hired); with no route between them the party arrives there at once. *(queued, since 0.38)* |
| `travel_by(world, place, vehicle)` | The journey to `place` with a [vehicle](09-gameplay.md#mounts-and-vehicles) (its id): a vehicle of the party's of that definition lying where it is, else the passage on one sold there (a captain selling the passage in a dialog). Its fare or upkeep is paid ("Paid …"), its own encounters and rules apply, and it fades: the map goes black as the ship casts off before the travel screen shows the journey, and the screen goes black before the place's map comes in. No such way, a closed route or too little money: only a message (the travel screen's reason), nothing is paid. *(queued, since 0.41)* |
| `passage_fare(world, place)` | The fare in copper pieces of the passage sold where the party is to `place` (from the world map's own numbers, as the travel screen says it); `-1` when none is sold there. *(since 0.41)* |
| `passage_hours(world, place)` | The hours that passage takes; `-1` when none is sold there. *(since 0.41)* |
| `know_place(world, place)` | Makes a place known: it shows on the travel screen with its routes to other known places (a map bought, a rumour heard). Saved. *(since 0.38)* |
| `knows_place(world, place)` | Whether the party knows a place: known from the start, or discovered since (visited, named by a World exit, `know_place`). *(since 0.38)* |
| `world_place()` | The id of the place the party is at on a world map: where it last travelled to, or the place whose map it entered; `""` for none. *(since 0.38)* |
| `journey_to()` | The id of the place the journey under way ends at; `""` when the party isn't travelling. *(since 0.38)* |
| `journey_delay(hours)` | Delays the journey under way: the party waits so many hours (on the clock, meals at midnight as on the road) before it walks on: a storm, a broken wheel. Saved. *(since 0.38)* |
| `journey_turn_back()` | Turns the journey under way back: the party walks back to the place it started from, taking the hours it took to get here; nothing more happens on the way. Saved. *(since 0.38)* |
| `journey_detour(place)` | Ends the journey under way at another place of its world map (a detour): the party goes straight there from where it is, in the hours that were left, and the place becomes known; `false` without a journey or such a place. Saved. *(since 0.38)* |
| `journey_detour(place, hours)` | The same, the way there taking `hours`. *(since 0.38)* |
| `give_vehicle(vehicle)` | The party gets a [vehicle](09-gameplay.md#mounts-and-vehicles) (a horse, a boat, a ship), lying at the place of a world map where the party is. Saved. *(queued, since 0.38)* |
| `give_vehicle(vehicle, world, place)` | The same, the vehicle lying at `place` of the world map `world` (a ship waiting in a harbour). *(queued, since 0.38)* |
| `take_vehicle(vehicle)` | The party loses a vehicle it owns (sold, sunk): the one lying where the party is, else the first of that definition. *(queued, since 0.38)* |
| `has_vehicle(vehicle)` | Whether the party owns a vehicle of that definition. *(since 0.38)* |
| `vehicles()` | The vehicles the party owns, as their definitions' ids (one each, the oldest first). *(since 0.38)* |
| `vehicle_place(vehicle)` | The id of the place where the party's vehicle lies (the first of that definition); `""` when it owns none. *(since 0.38)* |
| `journey_vehicle()` | The vehicle the journey under way is made with (its id); `""` on foot or when the party isn't travelling. *(since 0.38)* |

The `journey_` functions are for the [events on the way](09-gameplay.md#encounters-and-events-on-the-way)
of a route: its event runs while the journey waits, and what they change takes effect when the
journey goes on. A question asked there (`choice`) is answered after the function has run, so the
answer is read in the function `then_call` names:

```rust
fn old_sailor() {                     // a character's Talk trigger runs this
    say(SELF, "There's a harbour down the coast. I'll mark it on your map.");
    know_place("emberbrook_region", "harbour");
}

fn ferry() {                          // the ferryman takes the party across at once
    if take_money(500) { travel_to("emberbrook_region", "harbour"); }
}

fn captain() {                        // a captain sells the passage on her ship
    let fare = passage_fare("emberbrook_region", "isle");
    if fare < 0 { say(SELF, "We don't sail there from here."); return; }
    if money() < fare { say(SELF, "The fare is " + fare + " copper. Come back with it."); return; }
    travel_by("emberbrook_region", "isle", "ship");   // pays the fare, casts off
}

fn coast_storm() {                    // a route's event on the way runs this
    choice("A storm comes in from the sea.", ["Wait it out", "Take the trail inland"], "storm");
    then_call("coast_storm_answer");
}

fn coast_storm_answer() {
    if get_var("storm") == 0 { journey_delay(3); } else { journey_detour("wilds"); }
}
```

### Cut-scenes

A cut-scene is a timeline (*Story › Cut-scenes*; [Events › Cut-scene
timelines](07-events.md#cut-scene-timelines)) or an ordinary script function, played with
`cutscene("name")` or the trigger action *Play cutscene* (a cut-scene of that id first, else the
function). While it plays the HUD is hidden, black bars slide in at the top and bottom,
and the player and the other characters wait (no input, no wandering or attacking) until the
function's queued actions are done: walks, dialogs, waits, sounds, … Afterwards the HUD is back
(also if the player had hidden it with H before, it stays hidden). A cut-scene started from
another one becomes part of it. Holding Space fast forwards a playing cut-scene, scripted or a timeline
([Events › Cut-scene timelines](07-events.md#cut-scene-timelines)): eight steps a frame, lines going on by
themselves, choices waiting.

| Function | Description |
|---|---|
| `cutscene(function)` | Plays a cut-scene: the timeline of that id, else a script function of that name. *(queued)* |
| `walk_to(target, x, y)` | Walks a character (`"player"` too) onto tile `x`, `y` in a straight line, through walls and whatever else stands in the way: one `walk_to` for each corner goes round them. *(queued, blocks until it arrives)* |
| `approach(target, other)` | Walks a character up to another one in a straight line, through walls and whatever else stands in the way, stopping a tile before it (along the longer axis); then both face each other. *(queued, blocks)* |
| `place(target, x, y)` | Puts a character on tile `x`, `y` at once: `"player"`, `SELF`, a placed character's name, or a character definition's id (the first on the map of that definition: one placed without a name, as a spawner's, e.g. `place("giant-rat", 12, 8)`). Saved for NPCs. *(queued)* |
| `camera_to(x, y)` | Pans the camera to tile `x`, `y` over a second (easing in and out) and waits. It stays there while the event or cut-scene runs, then glides back to the player; a map change returns it at once. *(queued)* |
| `camera_to(x, y, options)` | Options `#{ seconds: 2, easing: "in_out", zoom: 2, wait: false }`: easing `linear`, `in`, `out` or `in_out`; zoom 1 = usual, 2 = twice as close (0.25 to 4); `wait: false` goes on at once, e.g. a pan while a title card shows. *(queued)* |
| `camera_follow(target)` / `camera_follow(target, options)` | Pans to a character (`SELF`, a name) and follows it as it walks; the same options. *(queued)* |
| `camera_reset()` / `camera_reset(seconds)` | Pans back to the player (0.8 s, or `seconds`; 0 = at once) and waits. *(queued)* |
| `scroll_text(text)` / `scroll_text(text, options)` | Rolls text up the screen over black and waits until it has gone (credits, a story intro): `"\n"` starts a line, a line starting with `"# "` is a heading; holding confirm speeds it up, cancel skips it. Options `#{ speed: 40, background: "#102030" }` (screen pixels per second; a colour name, `"#rrggbb"`, `"#rrggbbaa"` or `[r, g, b, a]`, see-through shows the map). Translated like dialogs; from a custom title screen entry it rolls over the title screen. *(queued, blocks)* |
| `dim(amount, seconds)` | Darkens the scene to `amount` (0 = normal, 1 = deep night) over `seconds`, so that lights (`light_at`, glowing effects, lamps) show even by day. A cut-scene's end brightens it again; not saved. *(queued)* |

`move_by`, `face`, `say`, `choice`, `wait`, `teleport`, `play_sound`, `play_music` and every other
queued function work in cut-scenes as everywhere. Scripted walks go straight to their target
and ignore walls and characters, so a scene can't get stuck - plan the paths. Tile positions are
the editor's tile coordinates (shown in the corner of a map's tab).

A cut-scene made on a timeline is played from its tab (*Play from here*); a scripted one with the
*Play cutscene* action. The game started with `--cutscene FN` plays one without the map's *Map
enter* triggers.

### Enemy spawners

| Function | Description |
|---|---|
| `disable_spawners(map)` | Switches off every enemy spawner of a map (`""` = the current one). The characters they spawned on the current map vanish; nothing spawns there any more. Saved. *(queued)* |
| `disable_spawners(map, zone)` | The same for one spawner zone, by its name. *(queued)* |
| `enable_spawners(map)` | Switches all of a map's spawners on again. *(queued)* |
| `enable_spawners(map, zone)` | Switches on a spawner zone that was switched off by name. *(queued)* |
| `defeat_enemies()` | Defeats every hostile character on the current map at once, like in combat: their loot drops and their *Defeated* triggers run (e.g. quest counters); in a fight they leave it, which ends when no foe is left. *(queued)* |

### Equipment and carried items of characters

Every humanoid character has equipment (Clothing, Head, Body, Weapon, Left hand) and carried items.
What NPCs wear and hold counts in combat (an equipped weapon replaces the definition's; they
hold it in their hands), and everything they wear and carry is dropped when they are defeated.
Changes are saved with the game.

| Function | Description |
|---|---|
| `equip(target, item)` / `equip(target, item, slot)` | Puts an item into its slot (clothing, armor, weapon, left hand, backpack); what was worn there goes to the character's carried items. For `"player"` the item comes from the inventory (or is given). With a slot, named as `unequip()` names them, it goes there: `"offhand"` (the left hand) takes a shield, a light, or a light melee weapon for fighting with two weapons, `"ring2"` the second ring. A slot that doesn't take the item puts nothing on, and the log says why (a two-handed or heavy weapon in the left hand). A two-handed weapon and what the left hand holds don't go together: the other goes to the carried items. *(queued; the slot since 0.36)* |
| `unequip(target, slot)` | Takes off what is worn in `"clothing"`, `"head"`, `"body"`, `"weapon"`, `"offhand"`, `"tool"`, `"back"`, `"neck"`, `"cloak"`, `"belt"`, `"feet"`, `"hands"`, `"ring"`, `"ring2"` or `"ammo"` (the whole ammunition stack) (into the carried items; the player: the inventory; a backpack whose slots hold items that don't fit elsewhere stays on). *(queued)* |
| `give_item_to(target, item, count)` | Adds items to what a character carries (the player: the inventory). A party member gets only what its bag holds (since 0.44): the rest is dropped at its feet, and a message says its bag is full. *(queued)* |
| `take_item_from(target, item, count)` | Takes items from what a character carries. *(queued)* |

```rust
fn guard_upgrade() {
    equip("guard", "axe");          // the spear goes to his carried items
    equip("guard", "dagger", "offhand"); // a second weapon in the left hand
    unequip("guard", "head");       // so does the helmet
    give_item_to("guard", "coin", 5);
}
```

### Interface

The player hides and shows the HUD (status frame, clock, action bar and the buttons) with **H**.
Scripts can do the same, e.g. for a cut-scene. Dialogs, choices and windows the player opens
are still shown. Not saved: a loaded game always starts with the HUD visible.

| Function | Description |
|---|---|
| `hide_ui()` | Hides the HUD. *(queued)* |
| `show_ui()` | Shows it again. *(queued)* |
| `shake(seconds)` | Shakes the screen as hard as a hit on the player, fading out (earthquakes, explosions, a boss landing). *(queued)* |
| `shake(seconds, strength)` | The same with a strength: `1` = like a hit, `2` = twice as hard. *(queued)* |

#### Pictures

A picture over the game: a full-body painting of a character the first time the player meets
them, a letter, a map, a poster. The picture is a texture drawn whole (*Art & sound ›
Textures*; its frame size doesn't matter). It is drawn at its own size (or `scale`), and scaled down
to fit the window when it is larger, keeping its proportions. A **scrolling** picture taller than
the window keeps the window's width instead and pans slowly from the top down and back up, resting
a second at each end, until it is closed; the arrow keys and the mouse wheel scroll it
by hand.

By default the event **waits** until the player closes the picture (E, Space, Enter, a click or
Esc). With `wait: false` the event goes on at once and the picture stays under the following
dialogs until `hide_image()` or the end of the event, so a character can talk in front of their
portrait.

| Function | Description |
|---|---|
| `show_image(texture)` | Shows the picture; the event waits until the player closes it. *(queued)* |
| `show_image(texture, options)` | Options `#{ wait: false, scroll: true, speed: 60, scale: 2 }`: `wait` (default `true`), `scroll` (default `false`), `speed` of the scroll in screen pixels per second (default 40), `scale` (default 1; 2, 3 … for small pixel art). *(queued)* |
| `hide_image()` | Takes the picture away. *(queued)* |

```rust
fn meet_tilda() {
    show_image("tilda_full", #{ scroll: true });     // waits until the player closes it
    show_image("tilda_portrait", #{ wait: false });  // stays behind the lines below
    say("Tilda", "Well, hello there, {player}.");
    say("Tilda", "First time in my shop?");
}                                                    // the portrait goes when the event ends
```

#### Move routes

`move_route(target, steps)` / `move_route(target, steps, options)` walk a character (or
`"player"`) through a list of steps written as short texts; the event waits until it is done
([Events › Move route](07-events.md#actions)):

| Step | Does |
|---|---|
| `"move up 2"` | Two tiles up (`up`, `down`, `left`, `right`) |
| `"toward 1"`, `"away 1"` | Tiles toward / away from the player |
| `"turn left"`, `"turn random"`, `"face player"` | Turns |
| `"wait 0.5"` | Waits |
| `"jump 1,0"` | Jumps one tile right (`"jump 0,0"`: on the spot) |
| `"speed 2"` | Twice its usual speed for the rest of the route |
| `"anim wave 1.5"` | Plays a clip of its 3D model for 1.5 s |
| `"sound blip"`, `"script name"` | Plays a sound, runs a function |
| `"through on"` / `"through off"` | Walks through walls and characters, or not |

Options `#{ repeat: true` (again and again; the event doesn't wait) `, skip: false` (wait until a
taken tile is free instead of leaving the step out) `, wait: false }`. *(queued)*
A route stands while any window, menu or dialog is open, and goes on after it; only the routes the running event itself
started go on under its dialogs (`wait: false`, then `say(…)`: someone walks while the line is read, and the next line too).

```rust
fn guard_greets() {
    move_route("guard", ["toward 3", "face player", "jump 0,0"]);
    say("Guard", "Welcome to Emberbrook!");
    move_route("guard", ["move up 2", "turn random", "wait 2"], #{ repeat: true });
}
```

#### Timers

A named countdown, shown at the top of the screen or hidden; when it runs out it runs a function
and / or fires a custom event. Timers pause while any window, menu or dialog is open (the inventory, the map, a script's
window…), and are saved.

| Function | Description |
|---|---|
| `timer_start(name, seconds)` | Starts (or restarts) a hidden timer that runs nothing at the end. *(immediately)* |
| `timer_start(name, seconds, options)` | Options `#{ shown: true, run: "function", event: "name" }`. *(immediately)* |
| `timer_left(name)` | Seconds left (0 when it isn't running). |
| `timer_stop(name)` | Stops it; nothing runs. *(immediately)* |

```rust
fn start_race() {
    timer_start("race", 60, #{ shown: true, run: "race_lost" });
}

fn race_lost() {
    say("Too slow! Try again.");
}

fn reach_goal() {
    if timer_left("race") > 0 {
        timer_stop("race");
        give_item("coin", 20);
    }
}
```

#### Screen tint, flash and fades

| Function | Description |
|---|---|
| `tint_screen(color, seconds)` | Colours the whole screen over `seconds`: a colour name, `"#rrggbb"` (a light tint), `"#rrggbbaa"` (`aa` = how strongly) or `[r, g, b, a]`. Stays until changed; saved. *(queued)* |
| `clear_tint(seconds)` | Takes the tint away over `seconds`. *(queued)* |
| `flash_screen(color, seconds)` | A flash fading out over `seconds`; left out when the player turned off screen effects. *(queued)* |
| `fade_out(seconds)` / `fade_out(seconds, color)` | Fades to black (or a colour) and waits; stays across map changes until `fade_in`; dialogs show over it. *(queued)* |
| `fade_in(seconds)` | Fades back in and waits. *(queued)* |

```rust
fn night_falls() {
    fade_out(1.0);
    teleport("village", "start");
    tint_screen("#2030a0", 0);       // a blue night tint
    fade_in(1.0);
    flash_screen("white", 0.4);      // lightning
}
```

#### Picture layers

Up to 100 pictures at once on numbered layers, above the map and below the HUD, moved, faded,
rotated and tinted with easing ([Events › Picture layers](07-events.md#picture-layers)). Saved with
the game.

| Function | Description |
|---|---|
| `picture_show(layer, texture, x, y)` | Shows a texture (a frame of it, when it is a sprite sheet) on a layer (1 to 100), x, y screen pixels from the top left corner. *(queued)* |
| `picture_show(layer, texture, x, y, options)` | Options `#{ frame: 0, anchor: "center", on_map: true (x, y = a map tile), scale: 4, opacity: 0, rotation: 45, tint: "gold" (a colour name, "#rrggbb" or [r, g, b]), blend: "add" }`. *(queued)* |
| `picture_move(layer, options)` | Moves it: `#{ x, y, scale, opacity, rotation, tint` (the targets; the others stay) `, seconds: 1, easing: "in_out"` (`linear`, `in`, `out`, `in_out`) `, wait: true }`. *(queued)* |
| `picture_erase(layer)` | Takes it away (0 = all). *(queued)* |

```rust
fn title_card() {
    picture_show(1, "title_logo", 0, -80, #{ anchor: "center", scale: 4, opacity: 0 });
    picture_move(1, #{ opacity: 1, seconds: 1.5, wait: true });
    wait(2.0);
    picture_move(1, #{ opacity: 0, y: -100, seconds: 1, easing: "in", wait: true });
    picture_erase(1);
}
```

#### HUD elements and windows

Scripts can put their own pieces on the HUD: a coin counter, a quest tracker, a boss's health
bar. An element is set **once**: it stays on the screen and follows the game by itself (texts
fill in their placeholders every frame, bars read their values every frame), it is **saved** with
the game, and it hides with the HUD (H, cut-scenes). Setting an element again with the same id
replaces it. Elements use the HUD font and the skin's colours ([UI skins](05-database.md#ui-skins)).

`x` and `y` are pixels from the element's **anchor**, counted inwards: from the top left corner
unless the options say `anchor: "top_right"` (or `top`, `left`, `center`, `right`, `bottom_left`,
`bottom`, `bottom_right`); with `top`, `center` and `bottom` the element is centred and `x` moves
it sideways.

| Function | Description |
|---|---|
| `hud_text(id, x, y, text)` | A line. Placeholders are filled in every frame: `{coins}` (a variable), `{item:coin}` (how many of an item the player has), `{player}`. Translated like dialogs. *(immediately)* |
| `hud_text(id, x, y, text, options)` | Options `#{ anchor: "top_right", size: 24, color: "gold" }` (a colour name of the dialog codes or `"#rrggbb"`). *(immediately)* |
| `hud_image(id, x, y, texture, frame)` | A texture (a frame of it, when it is a sprite sheet), drawn at 2x. *(immediately)* |
| `hud_image(id, x, y, texture, frame, options)` | Options `#{ anchor: "bottom_left", scale: 3 }`. *(immediately)* |
| `hud_bar(id, x, y, width, value, max, color)` | A bar filled to `value` of `max`, each a variable name, a number, `"hp:NAME"` (a character's HP on this map; `"hp:player"`) or `"max_hp:NAME"`. *(immediately)* |
| `hud_bar(id, x, y, width, value, max, color, options)` | Options `#{ anchor: "top", label: "Grumbold" }` (a name over the bar). *(immediately)* |
| `hud_minimap(id, x, y, size)` | A small map around the player in a square of `size` pixels, drawn like the map screen (M): in ink on parchment, with the fog of war, the quests' flags and the player's pin, 24 tiles across (a smaller map whole, as large as it fits; since 0.37). N hides and shows it. *(immediately, since 0.27)* |
| `hud_minimap(id, x, y, size, options)` | Options `#{ anchor: "bottom_right", tiles: 32 }` (how many tiles across). *(immediately, since 0.27)* |
| `hud_remove(id)` | Takes an element away. *(immediately)* |
| `hud_clear()` | Takes every element away. *(immediately)* |

A **window** is a panel in the middle of the screen with a title and rows: lines of text,
pictures and buttons. It pauses the game; Up / Down or the pointer choose a button, E, Enter or a
click press it, Esc closes the window. A button runs a script function and
the window stays open: the function can open it again with the same id to show new values (the
selection stays), or close it. What the function opens itself (a dialog, a number asked, rolling text, a picture, a rest, a
sleep) lies over the window and takes the keys and the mouse until it is done. A pause-menu entry of your own
([Title screen and menus](05-database.md#title-screen-and-menus)) can open a window as a page of
the pause menu. Windows aren't saved.

| Function | Description |
|---|---|
| `window_open(id, title, rows)` | Opens the window. `rows`: an array of strings (lines; placeholders filled in), `#{ image: "texture", frame: 0 }` (pictures) and `#{ button: "Label", run: "function" }` (buttons). *(after the function)* |
| `window_close()` | Closes it. *(after the function)* |

```rust
fn show_coins() {
    hud_image("coin_icon", 16, 16, "items", 3, #{ anchor: "top_right" });
    hud_text("coins", 52, 22, "{item:coin}", #{ anchor: "top_right", color: "gold" });
}

fn boss_bar() {
    hud_bar("boss", 0, 40, 320, "hp:Grumbold", "max_hp:Grumbold", "red", #{ anchor: "top", label: "Grumbold" });
}

fn status_page() {
    window_open("status", "Your journey", [
        "Coins: {item:coin}",
        "Days on the road: {days}",
        #{ button: "Rest a while", run: "rest_a_while" },
        #{ button: "Close", run: "close_status" },
    ]);
}

fn rest_a_while() {
    add_var("days", 1);
    status_page();       // the same id: the window shows the new value
}

fn close_status() {
    window_close();
}
```

### Saving

The game autosaves to the *Autosave* slot after every map change (once the new map's *Map
enter* triggers and cut-scenes are done), and a defeated player can continue from the newest
save. Scripts can add autosaves at important moments, e.g. after a boss fight or a quest step.

| Function | Description |
|---|---|
| `autosave()` | Saves the game to the *Autosave* slot as soon as the running event — its dialogs, waits or cut-scene — has finished, so a save never captures half an event. *(queued)* |

### Plugins

[Plugins](18-plugins.md) are add-ons with their own scripts and settings. Their functions share
one name space with the project's.

| Function | Description |
|---|---|
| `plugin_param(plugin, name)` | A plugin's parameter as the project set it in the *Plugins* window, else the plugin's default: a number (whole numbers come as integers), `true` / `false` or a text; `()` when the plugin is off or has no such parameter. *(immediately, since 0.27)* |
| `plugin_key_down(name)` | Whether a [plugin's key](18-plugins.md#keys) is held now where it counts (its `when`: walking around, also in fights, also with a window open). `name` is the key's name in `plugin.ron`, or `"plugin/name"` when two plugins use the same name. *(immediately, since 0.38)* |
| `plugin_key_label(name)` | What a plugin's key is called now, as the player bound it in Options › Controls: `"N"`, `"Alt+Q"`; `""` when it has no key. For a hint: `hud_text("hint", 20, 60, "Hold " + plugin_key_label("glance") + " to glance at the quests")`. *(immediately, since 0.38)* |
| `api_version()` | The script API version of this engine, e.g. `"0.29"`: what a script or plugin may count on ([API versions](#api-versions)). *(immediately, since 0.27)* |

### Quests

| Function | Description |
|---|---|
| `start_quest(quest)` | Starts a quest. *(queued)* |
| `advance_quest(quest)` | Moves a quest to its next stage. *(queued)* |
| `set_quest_stage(quest, stage)` | Sets a quest's stage (0 = the first). *(queued)* |
| `complete_quest(quest)` | Completes a quest. *(queued)* |
| `fail_quest(quest)` | Fails a quest. *(queued)* |
| `cancel_quest(quest)` | Cancels a quest: it leaves the open quests, gives nothing and can't be begun again. One that wasn't begun can't be begun any more. *(queued, since 0.46)* |
| `quest_stage(quest)` | Current stage (`-1` = not started). |
| `quest_active(quest)` | Whether the quest is running. |
| `quest_done(quest)` | Whether the quest is completed. |
| `quest_cancelled(quest)` | Whether the quest was cancelled, by its giver's death or `cancel_quest`. *(since 0.46)* |
| `quest_log()` | The active quests, newest first as the journal lists them: an array of maps `#{ id, title, goal, stage }` (`goal` = the current stage's objective). Title and goal are as written: a HUD line (`hud_text`) or a window translates them and fills their `{placeholders}`. *(since 0.38)* |

### Time of day

| Function | Description |
|---|---|
| `hour()` | Time of day in hours, `0` to `24` (`13.5` = half past one in the afternoon). |
| `is_night()` | Whether it is night (dark on outdoor maps). |
| `is_sneaking()` | Whether the player is sneaking (the sneak key: Left Ctrl or V). |
| `set_hour(hour)` | Sets the time of day, e.g. `set_hour(22)`. No time goes by: nothing runs down. *(queued)* |
| `pass_time(hours)` | Lets hours of the world's time go by at once, e.g. `pass_time(3)` or `pass_time(0.5)`, past midnight too: the clock moves on, crops grow, and conditions, spells, shapes and [everything else that lasts](09-gameplay.md#time-of-day) run down, as on a journey. Nobody rests. *(queued)* *since 0.45* |
| `day()` | The in-game day: `0` on the first day; midnight and sleeping move it on. For things that happen once a day (see the recipe *A stall that sells what was made*). |

### Weather

Each map has its own weather (map settings: clear, rain, snow or fog, with a strength). Scripts
and the *Set weather* action change it; the change is kept in the save game, so the map keeps
that weather until it is set again. Weather names: `"none"`, `"rain"`, `"snow"`, `"fog"`, and
`"default"` = back to the map's own weather.

| Function | Description |
|---|---|
| `set_weather(kind)` | Weather of the current map at a medium strength (`0.6`). *(queued)* |
| `set_weather(kind, intensity)` | The same with a strength from `0` to `1`, e.g. `set_weather("rain", 0.8)`. *(queued)* |
| `set_map_weather(map, kind, intensity)` | Weather of another map, e.g. `set_map_weather("forest", "fog", 0.5)`. *(queued)* |
| `weather()` | The current map's weather: `"none"`, `"rain"`, `"snow"` or `"fog"`. |
| `weather_intensity()` | Its strength (`0` to `1`). |

```rust
fn storm_rolls_in() {
    if weather() != "rain" {
        say("Dark clouds gather over the hills.");
        set_weather("rain", 0.9);
    }
}

fn lift_the_curse() {
    set_weather("default");             // back to whatever the map has
    set_map_weather("forest", "none", 0);
}
```

Each map has its own **wind** too (map settings: *Wind*, the way it blows and its strength; since 0.42):
it drifts and ruffles still water, sways the trees and slants the rain. Heavy rain makes it stronger,
none blows inside a building or in a cave. Scripts and the *Set wind* action change it, kept in the
save game like the weather. Ways are degrees on the map: `0` north (up the map), `90` east, `180`
south, `270` west; strengths `0` (calm) to `1` (a storm).

| Function | Description |
|---|---|
| `set_wind(toward, strength)` | The wind of the current map, e.g. `set_wind(90, 0.8)`: a strong wind toward the east. *(queued)* *(since 0.42)* |
| `set_map_wind(map, toward, strength)` | The wind of another map, e.g. `set_map_wind("harbour", 270, 0.6)`. *(queued)* *(since 0.42)* |
| `reset_wind()` | The current map's wind back to the map's own. *(queued)* *(since 0.42)* |
| `wind_toward()` | The way the wind blows on the current map now (degrees). *(since 0.42)* |
| `wind_strength()` | How strong it blows now (`0` to `1`; heavy rain makes it stronger, `0` indoors). *(since 0.42)* |

```rust
fn gale() {
    set_weather("rain", 1.0);
    set_wind(250, 1.0);                 // a storm from the east, driving the rain westward
}
```

### Sound

| Function | Description |
|---|---|
| `play_sound(sound)` | Plays a sound once. *(queued)* |
| `play_sound(sound, options)` | Plays it with options `#{ volume: 0.5, pitch: 1.5, pan: -1 }`: volume times the sound's own; pitch 1 = as it is, 2 = an octave higher (and twice as fast), 0.5 = an octave lower (0.25 to 4); pan -1 = left, 0 = both sides, 1 = right. A pitched or panned sound is made once and kept, e.g. a coin sound a little higher each time: `play_sound("pickup", #{ pitch: 1.0 + 0.1 * get_var("streak") });` *(queued)* |
| `play_music(sound)` | Switches the looping music; `""` stops it. *(queued)* |
| `play_music(sound, seconds)` | Crossfades to the music over `seconds`: the old track fades out while the new one fades in. *(queued)* |
| `play_music_effect(sound)` / `play_music_effect(sound, options)` | Plays a music effect (a fanfare) once: the music ducks under it and comes back after. Options `#{ wait: true }`: the event waits until it is over. The project's sounds name a *level up* and a *victory* fanfare the game plays by itself. *(queued)* |

### Rules (SRD 5.2.1): dice, abilities and checks

Every roll follows the SRD 5.2.1 ([Gameplay › Rules](09-gameplay.md#rules-srd-521)). Checks and saving
throws roll at once: their result is shown on screen (when the project shows checks), kept in the
journal's *Rolls* page, and a *Check passed* condition sees the last one. What to roll is written as
a skill (`"persuasion"`, `"sleight-of-hand"`), an ability (`"str"` … `"cha"`) or an ability with a
tool (`"dex:thieves-tools"`, `"int:smiths-tools"`).

| Function | Description |
|---|---|
| `roll(dice)` | Rolls dice such as `"2d6+3"`, `"1d20+DEX"` or `"8d6"` (`STR` to `CHA` = the hero's ability modifier, `PROF` = the proficiency bonus) and returns the total; the roll goes into the roll log. *(immediately, since 0.28)* |
| `check(what, dc)` | An ability check of the hero (outside fights of the party member who leads: `leader()`; in an event a party member set off: that member's, [whoever speaks](#whoever-speaks)) against a DC: d20 + the ability modifier, + the proficiency bonus when proficient in the skill or tool; `true` on a success, e.g. `if check("persuasion", 13) { … }`. *(immediately, since 0.28)* |
| `check(what, dc, mode)` | Like `check`; mode `"advantage"` or `"disadvantage"` rolls two d20s and keeps the higher or the lower. *(immediately, since 0.28)* |
| `trap_state(name)` | The state of the trap of the zone or prop of that name on this map: `"armed"`, `"found"` (noticed, still armed), `"disarmed"`, `"sprung"`; `""` without such a trap. *(since 0.32)* |
| `disarm_trap(name)` | Disarms the trap of the zone or prop of that name on this map (a lever, a hidden switch): it no longer springs. *(since 0.32)* |
| `change_shape(who, form)` | The character `who` (its name or `"self"`) takes the shape of the character definition `form` and keeps its hit points ([Events › Shapes](07-events.md#shapes)): a lycanthrope's animal. `""` as the form brings back its own. *(queued, since 0.35)* |
| `change_shape(who, form, keep_hp)` | Like `change_shape`; `keep_hp` false gives the shape hit points of its own (its definition's, in full) and brings the old ones back with its own shape; at 0 in the shape it is itself again, the rest of the damage taken from the old ones. *(queued, since 0.35)* |
| `own_shape(who)` | The character `who` in another shape is itself again. *(queued, since 0.35)* |
| `poison(target, item)` | Exposes the hero (`"player"`), the script's owner (`"self"`) or a character to the poison of an item: its Constitution save, then its damage and conditions ([Gameplay › Poisons](09-gameplay.md#poisons)); a bystander is left alone. A drugged ale, a gas trap. *(since 0.32)* |
| `infect(disease)` | Exposes the speaker (*since 0.44*; else the hero) to a magical contagion (*Rules › Contagions*): its saving throw, then its onset ([Gameplay › Magical contagions](09-gameplay.md#magical-contagions)); nothing while that one is immune to it after an earlier one. A dirty well, a sick villager's cough. *(since 0.32)* |
| `cure_disease(disease)` | Ends the speaker's (*since 0.44*; else the hero's) magical contagion (`""` = every one); its exhaustion stays for rests to take away. A healer, a remedy. *(since 0.32)* |
| `has_disease(disease)` | Whether the speaker (*since 0.44*; else the hero) has the magical contagion, incubating or sick (`""` = any). *(since 0.32)* |
| `curse(target, name)` | Curses the hero (`"player"`), the script's owner (`"self"`) or a character with a curse of that name until magic ends it ([Gameplay › Curses](09-gameplay.md#curses)): *Remove Curse*, *Greater Restoration*, `remove_curse`. It shows as a condition; what it does is up to the game's events (`has_curse`). *(queued, since 0.42)* |
| `curse(target, name, seconds)` | Like `curse`, for that many seconds (`0` = until magic ends it). *(queued, since 0.42)* |
| `remove_curse(target)` | Ends every curse on the hero, the owner or a character, as *Remove Curse* does; the hero's attunement to cursed magic items ends with it. *(queued, since 0.42)* |
| `has_curse(name)` | Whether the hero has the curse of that name (a cursed item's curse is named by the item's id; `""` = any curse). *(immediately, since 0.42)* |
| `prop_hp(target)` | A prop's hit points as an object (its name or `"self"`); `-1` without object statistics (*Object* in the prop form). *(since 0.32)* |
| `damage_prop(target, amount)` | Damages a prop with object statistics past its damage threshold; at 0 hit points it breaks (disappears or takes its broken state, its lock gone, its *Defeated* triggers fire). *(since 0.32)* |
| `damage_prop(target, amount, damage_type)` | Like `damage_prop`, of a damage type (`"fire"`); poison and psychic do nothing to objects. *(since 0.32)* |
| `search_roll()` | The total of the hero's last search (the action bar's *Search*: a Perception roll), `-1` before the first; the *Search found* condition compares it. *(since 0.32)* |
| `passive(what)` | The passive check of the hero (outside fights of the party member who leads): 10 + the bonus, +5 with advantage, −5 with disadvantage (dim light for Perception, poison…), 0 when looking in darkness; `-1` for an unknown name. The *Passive check* condition compares it. *(immediately, since 0.32)* |
| `group_check(what, dc)` | A group check: the hero and every companion on the map roll against the DC (into the roll log); `true` when at least half succeed. *(immediately, since 0.32)* |
| `contest(what, name)` | A contest: the hero's check against the same check of a character on the map with a stat block (`"self"` = the script's owner); `true` when the hero's total (outside fights the leader's) is higher (a tie isn't a win). *(immediately, since 0.32)* |
| `contest(what, name, against)` | Like `contest`, the character rolling another check: `contest("stealth", "Guard", "perception")`. *(immediately, since 0.32)* |
| `save(ability, dc)` | A saving throw of the hero (`"dex"`, `"wis"`, …) against a DC; `true` on a success. *(immediately, since 0.28)* |
| `save(ability, dc, mode)` | Like `save`, with advantage or disadvantage. *(immediately, since 0.28)* |
| `modifier(what)` | The hero's bonus: an ability's modifier (`"str"`), a skill's or ability:tool's check bonus with proficiency (outside fights the leader's), or a saving throw's (`"save:dex"`, always the hero's). *(since 0.28)* |
| `ability(ability)` | The hero's ability score, 1 to 30 (`"str"`, `"dex"`, `"con"`, `"int"`, `"wis"`, `"cha"`). *(since 0.28)* |
| `set_ability(ability, score)` | Sets one of the hero's ability scores (1 to 30). *(immediately, since 0.28)* |
| `proficiency()` | The hero's proficiency bonus by level: +2 at levels 1-4, +3 at 5-8 … +6 at 17-20. *(since 0.28)* |
| `is_proficient(what)` | Whether the hero is proficient in a skill (`"stealth"`), a tool (`"thieves-tools"`) or a saving throw (`"save:dex"`); for skills and tools outside fights: the leader. *(since 0.28)* |
| `set_proficient(what, on)` | Makes the hero proficient in a skill, tool or saving throw (`true`), or takes it away. *(immediately, since 0.28)* |
| `armor_class()` | The hero's armor class by the SRD: the body armor's (10 + the DEX modifier without), a shield's bonus, unarmored defense, magic. *(since 0.28)* |
| `hit_dice()` | The hit dice the hero has left (one per level; resting spends and regains them). *(since 0.28)* |
| `npc_stat(target, field)` | A value of a character's SRD stat block: `"str"` to `"cha"`, `"ac"`, `"hp"`, `"speed"` and `"darkvision"` (feet) or `"xp"`; target `"self"` (also `SELF`) or a name on this map. `-1` when it has no stat block. *(since 0.28)* |

**Removed in 0.28** with the skill tree: `skill_points()` and `give_skill_points(amount)`. Scripts
that call them stop with an error at that line (the script check reports it).

### Spells

Spells are the SRD's (since 0.30): casters cast them with spell slots by their class level
([Gameplay › Spellcasting](09-gameplay.md#spellcasting)).

| Function | Description |
|---|---|
| `knows_spell(spell)` | Whether the hero (in an event a party member set off: that member) knows a spell (a cantrip, a known spell, the spellbook's) or has it prepared. |
| `learn_spell(spell)` | Teaches the hero a spell, only when their class's list has it (the SRD's rule: a wizard adds it to the spellbook). *(queued)* |
| `spell_slots(level)` | How many spell slots of a level (1-9) the hero has at their class level. *(since 0.30)* |
| `spell_dc()` | The hero's spell save DC, what a creature's saving throw against their spells must reach; in a spell's script (and any event a party member set off) that member's. *(since 0.46)* |
| `slots_left(level)` | The hero's spell slots of a level left until a rest. *(since 0.30)* |
| `restore_slots()` | Gives the hero all their spell slots back (a potion, a shrine). *(since 0.30)* |
| `prepare_spell(spell)` | Prepares a spell for a preparing caster (cleric, druid, paladin, wizard) as far as their count allows (the spells a class always has prepared don't count, since 0.45); `false` when it can't. It only fills a free place and takes no spell off, so it uses up none of the changes a long rest or a level allows, as on the *Spells* tab. *(since 0.30)* |
| `is_prepared(spell)` | Whether the hero has the spell prepared. *(since 0.30)* |
| `concentrating()` | The id of the spell the hero concentrates on, `""` when none. *(since 0.30)* |
| `cast_spell(spell)` | The hero casts a spell outside a fight on themselves, with a slot; in an event a party member set off, that member casts it on itself with its own slot (since 0.44). *(queued; since 0.30)* |
| `cast_spell(spell, target, free)` | The hero casts a spell on `"player"` or a character on this map; `free` = without a slot (a scroll, the story's casting: a priest's blessing). *(queued; since 0.30)* |
| `teach_spell(target, spell)` | Teaches a party member a spell when its class's list has it; it casts it in fights when the player plays its turns. *(queued)* |
| `npc_knows_spell(target, spell)` | Whether a character on the map knows a spell (a party member's class spells, `teach_spell`, a scroll given to it). |

A scroll or spell book handed to a party member teaches it the spell when its class's list has
it; a scroll that is used up when read is used up.

### Experience and levels

These only matter in projects with *Experience and levels* enabled (the *Hero & party* page). Defeated
characters give the experience set in their definition (*Combat › Experience*), completed quests their
*Experience reward*; enough experience raises the level, which adds max HP as set in the
project, and the SRD proficiency bonus grows with it (+3 at level 5, +4 at 9, +5 at 13, +6 at 17). *Defeat all enemies* / `defeat_enemies()` gives no experience.

| Function | Description |
|---|---|
| `xp()` / `xp(target)` | All the experience points the player has gained; with a target, a party member's by its name (`xp("dagny")`), counted from the level it had when it joined; `-1` when no party member has that name. *(the target since 0.42)* |
| `level()` | The player's level (`1` = the first); in an event a party member set off, that member's. |
| `xp_for_level(level)` | The least experience a character of that level (1 to 20) has, by the SRD's table: `xp_for_level(3)` is `900`. *(since 0.42)* |
| `give_xp(amount)` / `give_xp(amount, target)` | Gives experience; enough of it raises the level, possibly several at once. Negative takes experience away, but the level never drops. Without a target it goes to the hero (shared with the party members who level, as experience from fights is). With a target the **amount comes first and who gets it last**, `give_xp(50, "dagny")` ("give 50 XP to Dagny", unlike most functions here, which name the target first): a party member by its name, or `"self"` on the member's own triggers, gains it alone and levels up from it as the hero does (its hit points, its choices waiting in the level-up window); the hero's experience stays as it was. Someone who is no party member gets nothing (the script error log says so). *(queued; the target since 0.42)* |

```rust
fn trainer_talk() {
    if level() < 3 {
        say(SELF, "Come back when you have seen a few more fights.");
        return;
    }
    say(SELF, "You have grown strong. Take this lesson.");
    give_xp(50);
}
```

**A new party member at the hero's level.** A character's *Joined the party* trigger
([Events](07-events.md#the-events)) runs when it joins, whichever way. A *Run script* action there can call a function like this one,
for a character with the id `scout`: it gains just the experience it lacks to stand at the hero's
level, never more, so a hero of level 3 gets a level 3 member (its new levels' choices wait in the
level-up window), and it says a line. A *Left the party* event can call a line on parting the same way.

```rust
fn scout_joined() {
    // What the hero's level takes, less what the member has: 0 or less when it is level with them already.
    let lacking = xp_for_level(level()) - xp("scout");
    if lacking > 0 {
        give_xp(lacking, "scout");
    }
    say("Scout", "Good. I was starting to rust.");
}
```

### Conditions

The SRD's conditions on the hero or a character ([Gameplay › Conditions](09-gameplay.md#conditions-and-damage)):
`blinded`, `charmed`, `deafened`, `frightened`, `grappled`, `incapacitated`, `invisible`,
`paralyzed`, `petrified`, `poisoned`, `prone`, `restrained`, `stunned`, `unconscious` and
`exhaustion` (levels 1 to 6). Weapons give them on hit and hostile characters on touch (set in their
forms); these functions apply and remove them like the *Apply condition* / *Remove condition*
actions. The hero's are saved; a character's last until the map is left. Applying one that is
running keeps the longer duration; exhaustion adds a level.

| Function | Description |
|---|---|
| `apply_condition(target, condition, seconds)` | A condition on `"player"`, `"self"`, a placed character's name or a character definition's id (the first on the map of that definition: one placed without a name, e.g. `apply_condition("giant-rat", "prone", 6)`), for `seconds` (0 = until it is removed or a rest ends it). *(queued, since 0.28)* |
| `apply_condition(target, condition, seconds, options)` | Like above with [options](#options-maps): `save` and `dc` (`#{ save: "con", dc: 12 }`: the target's saving throw keeps it off), `damage` and `type` (`"1d4"` of a damage type every round of 6 seconds, the first at once; `type: "heal"` heals instead), `level` (exhaustion levels). Condition `""` = only the damage or healing. *(queued, since 0.28)* |
| `remove_condition(target, condition)` | Ends a condition on a target found as by `apply_condition` (all levels of exhaustion); `""` or `"all"` = every condition and the damage per round. *(queued, since 0.28)* |
| `has_condition(condition)` | Whether the hero has it (`"any"` = any condition). *(since 0.28)* |
| `has_condition(target, condition)` | Whether `"player"`, `"self"` (or `SELF`) or a character on this map has it. *(since 0.28)* |
| `srd_attribution()` | The SRD 5.2.1's attribution (CC BY 4.0) when the project uses SRD content (*The SRD's content in the game* on the *Rules* page), else `""`: for credits a script rolls. *(since 0.28)* |
| `exhaustion()` | The hero's exhaustion level (0-6). *(since 0.28)* |
| `set_exhaustion(level)` | Sets it (0 = none; 6 is death). Each level takes 2 off every d20 test (checks, saves, attack rolls, initiative, death saves) and 5 ft off the speed (SRD 5.2.1). *(immediately, since 0.28)* |
| `give_heroic_inspiration()` | Gives the hero **Heroic Inspiration** (SRD 5.2.1): one at a time, so `false` when the hero holds it already. It rerolls the hero's first failed d20 test (or, with the option *Keep it*, the one the player arms it for). A quest's reward, a deed a story praises. *(immediately, since 0.42)* |
| `has_heroic_inspiration()` | Whether the hero holds Heroic Inspiration. *(since 0.42)* |
| `take_heroic_inspiration()` | Takes it away unspent; whether there was one. *(immediately, since 0.42)* |
| `short_rest()` | Opens the rest window: the hero and the party members spend hit dice (since 0.44 the members too). *(queued, since 0.28)* |
| `long_rest()` / `long_rest(hours)` | A long rest of 8 (or `hours`) hours, like sleeping, for the hero and every party member: full HP, all the hit dice back, one level of exhaustion less (SRD 5.2.1); conditions with a shorter duration over. *(queued, since 0.28)* |
| `hours_until_long_rest()` | Hours until a long rest gives its benefits again (one a day, SRD 5.2.1: it begins at least 16 hours after the last one ended), e.g. 9.5; 0.0 when one is possible now. *(since 0.46)* |
| `start_combat()` | Starts a [turn-based fight](09-gameplay.md#health-and-combat) with the hostile characters within 12 tiles of the player; their allies and the party join (the *Start fight* action). Nothing without any, or during a fight. *(queued, since 0.29)* |
| `in_combat()` | Whether a fight is going on. *(since 0.29)* |
| `combat_round()` | The round of the fight going on (1 = the first; 0 = no fight). *(since 0.29)* |
| `class()` | The hero's (in an event a party member set off: that member's) [class](09-gameplay.md#classes-and-levels) id (*Characters › Classes*), e.g. `"fighter"`; `""` without one. With [several classes](09-gameplay.md#multiclassing) the first one; `classes()` lists all. *(since 0.30)* |
| `classes()` | The hero's classes as their ids, the first one first: `["fighter", "wizard"]` after [multiclassing](09-gameplay.md#multiclassing); empty without a class. *(since 0.42)* |
| `subclass()` | The hero's subclass id (`"champion"`, `"thief"`), `""` before they chose one. *(since 0.30)* |
| `class_level()` / `class_level(class)` | The hero's level in their (first) class (0 without a class); `level()` is the character level, all classes together. With a class: the level in that one of their classes, `class_level("wizard")` (0 when it is not one of theirs). *(since 0.30; with a class since 0.42)* |
| `resource(resource)` | Uses left of one of the hero's class resources: `resource("rage")`, `resource("ki")`, `resource("second-wind")`, `resource("lay-on-hands")` (its hit points); 0 without it. A short rest gives back those that recharge on one, a long rest all. *(since 0.30)* |
| `has_feature(feature)` | Whether the hero has a class feature or a racial trait at their level, by its id (*Characters › Classes*, the class's features; the race's traits): `has_feature("second-wind")`, `has_feature("thieves-cant")`; chosen options count too (a subclass's); a feat taken there is `has_feat`. In an event a party member set off: that member's (`speaker()`, *since 0.45*). *(since 0.30)* |
| `has_feature(feature, target)` | The same for one of the party by name: `"player"` = the hero, a party member's name, `"self"` in a member's own events; false when nobody of that name is in the party. `has_feature("thieves-cant", "Wren")`. *(since 0.45)* |
| `give_feat(feat)` | The hero takes a **feat** (SRD 5.2.1; *Rules › Feats*), whatever its prerequisite asks; one it has already only when the feat is *Repeatable*. What the feat asks to choose (an ability score increase, Skilled's proficiencies) takes the first options: the first abilities it allows (Strength first) still below its maximum, the first skills and tools the hero lacks. A background's origin feat, a reward, a story's gift: `give_feat("alert")` (the *Give feat* action). *(queued, since 0.42)* |
| `has_feat(feat)` | Whether the hero has taken a feat: at a level-up, in the creator or given (`has_feat("alert")`). *(since 0.42)* |
| `feats()` | The feats the hero has taken, as their ids (a repeatable one as often as it was taken). *(since 0.42)* |
| `level_up_pending()` | Whether level-up choices (the hero's or a party member's) wait for the level-up window. *(since 0.30)* |
| `set_class(target, class)` | Gives the hero (`"player"`) or a party member on this map a class: its saving throws and proficiencies; the choices of the levels it has open the level-up window (the *Set class* action). *(queued, since 0.30)* |
| `set_class(target, class, level)` | Like above, at this level: its experience and hit points follow (the hero too since 0.45). `set_class("scout", "ranger", level())` makes the character `scout` a ranger at the hero's level. *(queued, since 0.30)* |

```rust
fn swamp_gas() {
    if !has_condition("poisoned") {
        say("The air here burns in your throat.");
    }
    // A CON saving throw (DC 12) keeps it off; 1d4 poison damage every round for 12 seconds.
    apply_condition("player", "poisoned", 12, #{ save: "con", dc: 12, damage: "1d4", type: "poison" });
}

fn holy_water() {
    remove_condition("player", "all");
    apply_condition("player", "", 18, #{ damage: "2", type: "heal" });   // 2 HP a round, 3 rounds
}
```

### Spell effects: targeting, flying effects, animations, damage

Use these to build spells (and traps, cut-scenes, …) in scripts.

| Function | Description |
|---|---|
| `aim(function)` | Starts magic targeting: the cursor turns into a crosshair, and the player's next click (on an enemy or any spot) calls `function(x, y)` with the target. X fires straight ahead (5 tiles), right-click or Esc cancels. *(queued)* |
| `fly(texture, x, y, function)` | A sprite sheet's frames, animated, fly from the player to point `x, y`, turned in its direction, then calls `function(x, y)` (`""` = call nothing). *(queued)* |
| `fly(texture, x, y, function, options)` | Like above with [options](#options-maps): `speed`, `frames` or `tag`, `fps`, `scale`, `light`, `color`. *(queued)* |
| `effect(texture, x, y)` | Plays the frames of a sprite sheet once, centered on `x, y` (explosions, sparkles); an [animation](05-database.md#animations)'s id plays the animation there. *(queued)* |
| `effect(texture, x, y, options)` | Like above with options: `frames` or `tag` (a named animation, e.g. `#{ tag: "explode" }`), `fps`, `scale`, `light`, `color`, `shake` (seconds the screen shakes as it starts). *(queued)* |
| `damage_area(x, y, radius, damage)` / `damage_area(x, y, radius, damage, damage_type)` | Damages every hostile character within `radius` tiles of `x, y`, of a damage type when one is given (`"fire"`, `"cold"`…: resistances halve it, immunities stop it). Never hurts the player, the party or peaceful characters. *(queued; the damage type since 0.28)* |
| `damage_around(damage, radius)` / `damage_around(damage, radius, damage_type)` | The same around the player. *(queued; the damage type since 0.28)* |
| `douse(x, y, radius)` | Water falls within `radius` tiles of tile `x, y`: the fires on creatures and things there go out. *(queued; since 0.46)* |

A spell's *Script* part calls its function with the caster (`"player"` or a name), the aimed tile
(`x`, `y`) and the slot level, after the slot is spent; `aim` is for triggers and items that let the
player pick a spot.

A flying effect doesn't collide with anything on its way: it acts only at its target.

### Light and healing

| Function | Description |
|---|---|
| `player_light(radius, seconds)` | A light around the player for a while. *(queued)* |
| `player_light(radius, seconds, options)` | With options `color` and `flicker`. *(queued)* |
| `light_at(x, y, radius, seconds)` | A light at a point for a while; it fades out during its last second. *(queued)* |
| `light_at(x, y, radius, seconds, options)` | With options `color` and `flicker`. *(queued)* |
| `heal_area(x, y, radius, amount)` | Heals the player and friendly (not hostile) characters within `radius` tiles of `x, y`. *(queued)* |

Lights only show where it is dark: on *Dark* maps and on *Outdoor* maps at night.

### Options maps

Some functions take an optional last argument, a Rhai object map `#{ key: value, … }`. Unknown
keys are ignored, missing keys use the default.

| Key | Used by | Meaning | Default |
|---|---|---|---|
| `speed` | `fly` | Tiles per second | `8` |
| `frames` | `fly`, `effect` | `[first, last]` frame of the sprite sheet | all frames |
| `frame` | `fly`, `effect` | A single frame | — |
| `tag` | `fly`, `effect` | A named animation of the sprite sheet (the texture's *Animations*): its frames and speed replace `frames` / `fps` | — |
| `fps` | `fly`, `effect` | Frames per second (`fly` loops, `effect` plays once) | `12` |
| `scale` | `fly`, `effect` | Size factor (`2` = twice the frame size) | `1` |
| `light` | `fly`, `effect` | Radius of a glow in tiles (an effect's glow fades with it) | `0` (none) |
| `color` | `player_light`, `light_at`, `fly`, `effect` | `[red, green, blue]`, each `0`–`255` (for `fly` / `effect`: the glow's color) | cool white (player), warm white (`light_at`), fire orange (glows) |
| `flicker` | `player_light`, `light_at` | `true` = flickers like a flame | `false` |

```rust
fly("fireball", x, y, "fireball_hit", #{ speed: 9, fps: 14, light: 2.5 });
light_at(x, y, 3, 10, #{ color: [80, 255, 120], flicker: true });
```

### Constants

| Name | Description |
|---|---|
| `SELF` | Id (uid) of the entity that owns the calling trigger, `-1` if there is none. |

### Built into Rhai

Rhai's own functions work too, for example `print(…)` (writes to the game's console),
`to_string()`, `to_int()`, `to_float()`, `abs()`, `floor()`, `round()`, `len()` on strings and
arrays, `push` on arrays. See the [Rhai book](https://rhai.rs/book/).

---

## Recipes

### A character who remembers

```rust
fn mira_talk() {
    add_var("mira_talks", 1);
    let n = get_var("mira_talks");
    if n == 1 {
        say("Mira", "Hi! I'm Mira. " + player_name() + ", right?");
    } else if flag("shrine_lit") {
        say("Mira", "You lit the shrine? I want to be a {hero|heroine} like you!");
    } else {
        say("Mira", "Talked to me " + n + " times now. You must be bored!");
    }
}
```

### A stall that sells what was made

What a villager produces can reach their stall: here Finn's catch. The fisher's *Interact* trigger
(he is a merchant) runs `restock_catch` before his shop opens. Every day since the last restock adds
`per_day` trout, up to `max` in stock; the days are counted with `day()`, so the stall fills up even
when the player wasn't in the village at dawn. The variable remembering the day is per merchant
(`SELF` is passed on, see [Targets and `SELF`](#targets-and-self)).

```rust
fn restock_from_activity(owner, item, per_day, max) {
    let key = "stocked_day_" + owner + "_" + item;
    let days = day() - get_var(key);
    if days > 0 {
        let add = days * per_day;
        let room = max - stock_of("self", item);
        if add > room {
            add = room;
        }
        if add > 0 {
            add_stock("self", item, add);
        }
        set_var(key, day());
    }
}

fn restock_catch() {                    // the fisher's Interact trigger runs this
    restock_from_activity(SELF, "trout", 5, 12);
}
```

### Counting defeated enemies for a quest

The giant rat's **Defeat** trigger runs `rat_defeated`:

```rust
fn rat_defeated() {
    add_var("rats_defeated", 1);
    if quest_active("pest_control") && quest_stage("pest_control") == 0 {
        add_var("pest_rats", 1);
        if get_var("pest_rats") >= 5 {
            set_quest_stage("pest_control", 1);   // "Go back to Tilda"
        }
    }
}
```

### An ability check

The example's shrine reads its carvings with an Intelligence (Religion) check the first time it is
examined; `check` rolls at once and says whether the roll met the DC:

```rust
fn shrine_touch() {
    if !flag("shrine_studied") {
        set_flag("shrine_studied", true);
        if check("religion", 12) {
            say("The carvings tell of Emberbrook's old harvest rite.");
            give_xp(15);
        } else {
            say("Weathered carvings cover the stone. Their meaning escapes you.");
        }
    }
}

// A trap: a Dexterity saving throw, and 1d6 damage when it fails.
fn trap_sprung() {
    if !save("dex", 13) {
        heal(-roll("1d6"));
    }
}
```

### A scripted spell

A spell with a **Script** part, function `meteor` (*Rules › Spells*), using the sprite sheets
`fireball` (4 frames, flying to the right) and `explosion` (8 frames). The SRD's Fireball needs no
script (its parts are a DEX save for half and fire damage in a 20 ft sphere); a script is for what
the parts can't say:

```rust
fn meteor(caster, x, y, slot) {        // the caster, the aimed tile, the slot level
    play_sound("fireball");
    fly("fireball", x, y, "meteor_hit", #{ speed: 9, fps: 14, light: 2.5 });
}

fn meteor_hit(x, y) {
    play_sound("explosion");
    effect("explosion", x, y, #{ fps: 14, scale: 2.4, light: 5, shake: 0.3 });
    damage_area(x, y, 2, 5, "fire");
    light_at(x, y, 2, 4, #{ color: [255, 120, 50], flicker: true });   // embers
}
```

### A healing spell with a visible effect

(`sparkle` stands for a sprite sheet of your own.)

```rust
fn cast_mending() {
    let x = player_x();
    let y = player_y();
    effect("sparkle", x, y - 0.7, #{ scale: 1.5, light: 3 });
    heal_area(x, y, 2, 4);             // the player and friendly characters nearby
}
```

### A trap that explodes when the player walks in

A zone with an **On Enter** trigger (*once*) running `trap`:

```rust
fn trap() {
    let x = player_x();
    let y = player_y();
    play_sound("explosion");
    effect("explosion", x, y, #{ scale: 2, light: 4 });
    heal(-3);                          // damage_area never hurts the player
}
```

### A short scripted scene

```rust
fn guard_steps_aside() {
    hide_ui();                      // a clean screen while it plays
    say(SELF, "Halt! ... Oh, it's you. Go ahead.");
    move_by("self", 1, 0);
    face("self", "left");
    then_call("gate_open");
}

fn gate_open() {
    set_state("gate", "open");
    play_sound("creak");
    show_ui();
}
```

### A cut-scene: a messenger arrives

A cut-scene as a script (the example's intro is a [timeline](07-events.md#cut-scene-timelines)
instead): a *Map enter* trigger, *once*, with the action *Play cutscene* → `messenger_arrives`:

```rust
fn messenger_arrives() {
    place("player", 0, 30);         // at the west edge of the map
    face("player", "right");
    wait(0.8);
    walk_to("player", 5, 30);       // in along the road
    wait(0.4);
    approach("guard", "player");    // the guard comes over
    say("Guard", "Halt, traveller! ... {player}? Thank the stars, you came!");
    say("Guard", "Please, talk to Elder Rowan at once - he is waiting by the well.");
}
```

### A cut-scene with light: the shrine awakens

The example's forest shrine (its *Interact* trigger runs `shrine_touch()`, which plays this the
first time): the clearing darkens so the lights show by day, the statues and the shrine light
up, two bursts of magic roll out, and the forest's spawners go quiet.

```rust
fn shrine_awakening() {
    face("player", "up");
    say("You lay your hand on the cold stone. It begins to hum under your fingers...");
    dim(0.8, 1.5);
    play_sound("chime");
    wait(1.6);
    let blue = #{ color: [120, 200, 255], flicker: true };
    light_at(47.5, 20.5, 1.5, 8, blue);         // a glow in the crystal
    wait(0.8);
    light_at(44.5, 20.2, 2.5, 7, blue);         // the statues' eyes
    light_at(50.5, 20.2, 2.5, 6.6, blue);
    wait(0.6);
    set_state("shrine", "glowing");
    effect("magic_burst", 47.5, 20.5, #{ scale: 1.5, fps: 14, light: 5, color: [140, 210, 255] });
    wait(0.5);
    effect("magic_burst", 47.5, 20.5, #{ scale: 3.5, fps: 9, light: 9, color: [170, 230, 255] });
    wait(1.0);
    say("Ancient runes flare up! A wave of light rolls out from the shrine.");
    disable_spawners("forest");
    set_flag("shrine_lit", true);
    dim(0, 2);
    wait(1.5);
}
```

### A fountain that heals once

```rust
fn fountain() {
    if flag("fountain_used") {
        say("The water is still.");
        return;
    }
    set_flag("fountain_used", true);
    light_at(player_x(), player_y() - 1, 3, 3, #{ color: [120, 200, 255] });
    heal(player_max_hp());
    say("You feel refreshed.");
}
```

---

## API versions

The script API has a version, R(ust)PG's MAJOR.MINOR (`0.32`); `api_version()` returns it.
Functions added since versions were kept say *since 0.27* (or later) in this reference, so a script
or a [plugin](18-plugins.md) knows what it may count on; a plugin names the version it needs
(`api` in its `plugin.ron`) and isn't loaded by an older engine.

A **deprecated** function still works, but has a better replacement: the reference says which. The
editor's completion marks it, and the script check (while typing in a script's tab, the project check, the agent
server's `check_script`) warns about every call with the line and what to use instead.

A **removed** function is gone: a call of it stops the script with *Function not found*, and the
game's error line, like the script check, says what replaces it. Removed in 0.36: `mana()` (use
`slots_left(level)`), `add_mana(amount)` (`restore_slots()`), `apply_effect(target, effect,
strength, seconds)` (`apply_condition(target, condition, seconds, options)`: `"poison"` is
`apply_condition(target, "poisoned", seconds, #{ damage: "1d4", type: "poison" })`, `"stun"` is
`"stunned"`, `"slow"` is `"restrained"`) and `skill(skill)` (`is_proficient(skill)`, which says
`true` / `false` instead of `1` / `0`). Removed in 0.42: `set_skill(skill, level)` (use
`set_proficient(skill, on)`), `cure(target, effect)` and `cure(target)` (`remove_condition(target,
condition)`; `"all"` ends every condition), `has_effect(effect)` (`has_condition(condition)`),
`heal_npc(name, amount)` (`heal_character(target, amount)`) and `set_frame(target, frame)` (a
prop's frame offset: `set_state(target, state)`). Since 0.42 the conditions are named only by
their own names: 0.27's effect names (`"poison"`, `"stun"`, `"slow"`, `"haste"`…) are no longer
read as conditions.

- **Until 1.0** a function may still change or go away; the CHANGELOG says so in a *Breaking:*
  line.
- **From 1.0** a deprecated function keeps working until 2.0.

## Limits, errors and debugging

- **Sandboxed**: scripts can't read or write files, open network connections or start programs.
  They only see the game through the functions above.
- **Operation limit**: a single call may run about two million operations (a script hook about
  200,000). An endless loop is stopped with an error instead of freezing the game. Call depth is limited to 64 nested
  function calls.
- **Slow calls** *(since 0.36.2)*: the game stands still while a script runs, and a frame has
  16.6 ms for everything, so a function called often (a hook, a parallel common event, a timer's)
  that takes long makes the whole game stutter. In a play-test (the Play tab, *Own window*, a game
  started with `--dev`) every call is timed: when a third call of a function takes more than
  4 ms, or one call a whole frame (16.6 ms), **Script errors** lists `calling NAME(): slow, 3 calls
  took more than 4 ms, the longest N ms …` (once per function; a click opens its script; a single
  slow call may be the computer's doing and is not listed). Do less in one call (fewer loops over characters, tiles or items, stop a
  loop once it found what it looks for), or spread the work over several calls. With
  `RUSTPG_PERF=1` the game also prints the functions that took the most time about once a
  second: `[perf] scripts calls=N ms=T top: NAME:calls/total/worst ms …`. The console's
  **`times [N]`** *(since 0.39)* lists them whenever asked (in the Play tab's *Console* too): the
  calls and milliseconds since the count began, then the `N` (10) functions that took the most
  time, each with its calls, its total and its longest call; `times clear` counts again from now
  (with `RUSTPG_PERF=1` the count begins again with each `[perf]` line).
- **Errors never crash the game**. A script error (a typo in a function name, a wrong argument
  type, calling a function that doesn't exist) is printed on the game's console as
  `[script] error: …` and the call is skipped; the game goes on. It is also listed in the Play tab (*Script errors*, *Messages*)
  and written into the game's log (`log.txt` beside its saves).
- **Syntax errors** are reported by *Save & check* in the editor (and on the console when the
  game starts). A file with a syntax error is not loaded at all, so its functions are missing.
- **`print(…)`** writes `[script] …` to the console: start the game from a terminal to see it.
  A play-test started from the editor writes to the terminal the editor was started from.
- **Argument types matter**: a function expecting a whole number doesn't accept `2.5`, and a
  missing argument is an error. The parameter hint in the editor shows what a function expects.
- **Reserved words**: Rhai reserves some words for itself, among them `var`, `go`, `fn`, `let`,
  `const`, `this`, `in`, `match`, `static`. That's why variables are read with `get_var`, not `var`. Don't
  use reserved words as function or variable names.
- **Changes need a new game start**: the game loads scripts when it starts; restart the
  play-test after editing a script.

## Rhai in five minutes

```rust
// Comments start with // (or /* ... */).
fn greet(name) {                    // a function with a parameter
    let msg = "Hello, " + name;      // a local variable
    if name == "Mira" {
        msg += "!";
    } else if name.len() > 10 {
        msg += ", what a long name.";
    }
    msg                             // the last expression is the result
}

fn count_to_five() {
    let total = 0;
    for i in 1..=5 {                 // 1, 2, 3, 4, 5
        total += i;
    }
    while total > 10 { total -= 3; }
    total
}

fn lists_and_maps() {
    let items = ["coin", "potion"];  // an array
    items.push("apple");
    for it in items { print(it); }
    let opts = #{ speed: 9, light: 2.5 };   // an object map
    print(opts.speed);
    print(`Template strings: ${items.len()} items`);
}
```

- Numbers: `5` is an integer, `5.0` a decimal. `7 / 2` is `3`; `7.0 / 2.0` is `3.5`. Convert
  with `to_int()` / `to_float()`.
- Strings join with `+`, and numbers can be added to strings: `"Count: " + n`.
- Comparison `==`, `!=`, `<`, `>=`; logic `&&`, `||`, `!`.
- `return` leaves a function early; `return value;` returns a value.
- Functions can't see variables of other functions; pass values as parameters or store them in
  flags and variables.

The [Rhai book](https://rhai.rs/book/) explains the whole language.
