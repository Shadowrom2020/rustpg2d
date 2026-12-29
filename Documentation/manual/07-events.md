# 7. Events

Most of a game's logic needs no programming. It's made of **triggers**:

> **When** something happens (the event), **if** all conditions hold, **do** these actions.

A villager who talks when the player presses E, a door that opens with a key, a quest step when a
zone is entered, a reward when a boss is defeated: all triggers. When the editor's actions aren't
enough, a trigger runs a script ([Scripting](08-scripting.md)).

## Where triggers live

Triggers belong to an **owner**, and each owner receives only some events:

| Triggers of | Events they can react to |
|---|---|
| a **map** (map settings, nothing selected) | *Map enter*, *Woke up*, *Time reached*, *Fight starts*, *Fight ends*, *Fell into a chasm*, *Custom event* |
| a **zone** (trigger area) | *Enter*, *Leave*, *Interact*, *Searched*, *Trap sprung*, *Trap disarmed* (trap zones), *Custom event* |
| a **character** (placed, or its definition) | *Interact*, *Use item*, *Defeat*, *HP below %*, *Fight starts*, *Fight ends*, *Searched*, *Map enter*, *Time reached*, *Looted*, *Joined the party*, *Left the party*, *Fell into a chasm*, *Pocket picked*, *Pocket: caught*, *Turns hostile*, *Would have died*, *Custom event* |
| a **prop** (placed, or its definition) | *Interact*, *Use item*, *Unlocked*, *Locked*, *Woke up* (beds), *Searched*, *Defeated* (broken), *Trap sprung*, *Trap disarmed* (trapped props), *Custom event* |
| an **item lying on a map** | *Interact*, *Use item*, *Custom event* |
| an **item definition's** *On use* | *Use item* |

The editor offers only the events that can reach a trigger where it is. A placed thing runs its
definition's triggers first, then its own. Edit them in the map's Inspector (placed things, zones,
the map itself with nothing selected) or in a definition's form (its *Events*).

### Whoever speaks

Since 0.44 an event is read as **the one who set it off**, the *speaker*: the party member who talks to someone,
walks into a zone, opens, unlocks, searches or loots something, springs or disarms a trap, or uses an item, when the
player walks that member alone or it leads the party's walk (*Make leader*); else the hero. The conditions and actions
marked *the speaker's* below read and change that one: its bag, hit points, class, spells, alignment, checks. What
belongs to the party stays the party's (money, quests, flags, variables, reputation, experience), and so does what only
the hero has (god). A member's sex and contagions are its own (*since 0.44*: *Player sex*, *Has contagion*, *Expose to
contagion* and *End contagion* read and change the member who speaks). Events nobody in particular sets off (the clock, a
map entered, a fight's start, a character's defeat) are the hero's. In a text `{speaker}` is the speaker's name and
`{speaker:sir|madam}` the first word for a male speaker, the second for a female one (`{player}` and `{sir|madam}`
stay the hero's: greet the one in front of you with `{speaker}`, speak of the hero with `{player}`), and when
a member asks a question the dialog box says its name before the answers. A quest's offer and its *Talk* steps are talks too: a
step's conditions (*carrying the flour*) and what it gives or takes are the speaker's. A script run by the event reads
the speaker too: `speaker()` and [Scripting › Whoever speaks](08-scripting.md#whoever-speaks).

So a quest item in the hero's bag isn't found when a member talks: walk the whole party (the hero leading), or let
the event check the party (a *Script* condition with `item_count(item, "player")`).

### The event sheet

Wherever there are triggers, the editor shows them as an **event sheet**: each trigger a block of
rows to read, *When* its event, *If* its conditions, *Do* its actions, every row one line that says
what it does ("Give 2 x Healing Potion", "Elder: "Welcome, traveller.""). A click opens a row to
change its fields; it closes again with another click.

- **+ Add an event…**, **+ Add a condition…** and **+ Add an action…** offer what fits there,
  with a search field at the top; actions in the groups this chapter lists them in (*Talking*,
  *Game state*, *Entities and the world*, *Cut-scenes and effects*, *Rules (SRD 5.2.1)*, *Magic*).
  The events are those of the table above, and for a prop those of what it is: *Unlocked* and
  *Locked* only with a lock (its definition's or its own), *Woke up* only for a bed, *Trap sprung*
  and *Trap disarmed* only for a trapped prop or a trap zone, *Defeated* only for a prop that can
  break. An event's **When** offers the same: what can come to it there. A kind set before that
  can't (copied from a zone, say) is kept, marked *(kept: it doesn't come here)*, until another
  is picked.
- A row is **dragged** to another place in its list, or into another list of the same thing:
  an action from one event to another, into an *If*'s branch or out of it (a condition likewise);
  let go on a row it goes before it, on a list's *+ Add…* line at its end. A **right-click** on it
  opens its menu: *Move up*, *Move down*, *Duplicate*, *Copy*, *Cut*, *Paste above* (once something
  was copied), *Switch off* (actions) and *Delete*; *Paste* at the end of a list puts what was
  copied there, also from another character, another map. **x** removes a row.
- **Several rows at once:** Ctrl+click rows to choose them (again: let go of one), Shift+click
  for every row from the last one clicked (one list at a time; a line of talk is chosen by its
  number). The menu then acts on all of them (*Copy 3 actions*, *Cut*, *Delete*, *Move up*,
  *Duplicate*, *Switch off*), and dragging one of them takes them all: each is one step of the
  history. A plain click lets go of them.
- **Switch off** keeps an action where it stands but the game skips it, to try what happens
  without it: its line is struck through and starts *(off)*. *Switch on* gives it back as it was.
  (In the files it is the action wrapped in *Switched off*, `{"Off": {"action": …}}`; older
  versions of the engine don't know it.)
- **Conversations** read as talk: a *Dialog* is a line with who speaks (*+ Line*), a *Choice* its
  answers (*+ Answer*) side by side where there is room for them (one under the other in a narrow
  Inspector), each answer with what it leads to (*+ then…*) under it, and *+ only if…* to give the
  answer conditions (it is offered only while they hold; its line in the list says them: *Help (if …)*). While a line is written (or
  its number is clicked), the **game's own dialog box** shows it beside the row: drawn by the game
  with the project's skin, fonts, message codes and the speaker's portrait, the text typed out,
  a question with its answers. It waits while a game runs in the Play tab (both would share the
  game's look).
- **Try it** (in a placed thing's Inspector) plays the game on its map at once with that event
  raised for it: the quickest way to see what a trigger does. Only the event the button is on
  plays, when its conditions hold (an event that plays once is then kept as played, as in the
  game); the thing's other events, its definition's too, wait. The definition's events, shown
  read only under the thing's own (*From its definition (…)*), have a *Try it* each too: it
  plays that one event of the definition for this thing alone. A prop's or a character's own tab
  has *Try it* on its events as well: it plays the event for a placed one of it (on the start map
  first, else the first map it stands on), the hero beside it. One placed nowhere is tried too:
  the game starts where it starts (the start map's spawn point, with the test setup), a stand-in
  of the definition appears on a free tile beside the hero (in front of the hero when that tile
  is free), and the event plays for it. The stand-in is in that game alone: no map, no save and
  no step of the history gets it. The
  Play tab's bar says what was tried, and when nothing ran, that its conditions don't hold in
  that game.

### The Flags and variables page

*Story › Flags and variables* lists every flag, variable and text variable of the game with how
often it is **set** (an action, a script's `set_flag`) and **read** (a condition, `flag(…)`, and
a `{name}` placeholder in a line players read: *"You owe me {debt} coins"* reads the variable
`debt`; a placeholder reads the text variable of that name when there is one, else the number).
One only ever set or only ever read is marked: mostly a name typed two ways. Open one for every
place it stands, each a link; **Rename everywhere** follows it through definitions, maps, scripts
and the placeholders in their texts, as one step.

### The events

| Event | When it happens |
|---|---|
| **Interact** | The player presses E at the entity (in front of them), or inside the zone. Picking up an item lying on the map happens by itself on Interact. |
| **Enter** / **Leave** | The player walks into / out of a trigger zone. *Since 0.47* a teleport on the same map, or a fall's landing, counts as walking in and out (loading a save or arriving from another map inside a zone doesn't; events that teleport from zone to zone run each zone's *Enter* once). |
| **Use item** | The player uses an item (or a particular one) on the entity in front of them. If nothing reacts, the item's own *On use* triggers run. |
| **Map enter** | The player arrives on the map. Not when a save game is loaded: loading resumes the game. A character's own *Map enter* triggers (since 0.35) run in both cases, as the map is loaded with the character on it: what they change about it, such as its [shape](#shapes), isn't kept in save games. |
| **Custom event** | An *Emit event* action or `emit("name")` with that name. It reaches the map, all zones and all active entities on the map. |
| **Defeat** | The character's HP reached 0, or the prop (with object statistics) broke. |
| **HP below %** | The character fell below that share of its HP and survived the hit. |
| **Looted** | The hero closed the loot window of the character's [corpse](09-gameplay.md#corpses-and-loot) having taken something from it: every time, or with *Once* the first time only. Its definition's triggers and the placed character's; `SELF` is the corpse (`loot_left(SELF)` says what it still holds). A note found on a bandit, a quest step done when the chief's ring is taken. *Since 0.38* |
| **Joined the party** / **Left the party** | The character became a member of the hero's party / stopped being one, whichever way: the *Companion* action, `follow()` / `stop_following()` in a script, or (left) knocked out when the project sends fallen companions home. Its definition's triggers and the placed character's, once for each join and each leave; not when a saved game is loaded or a map is entered with the party already together. On *Left the party* the character is back on its own map (or on its way there), its schedule taking it where the hour wants it. A line said on joining or parting, a newcomer brought up to the hero's level (`give_xp(xp_for_level(level()) - xp("dagny"), "dagny")`: [Scripting](08-scripting.md#experience-and-levels)). *Since 0.42* |
| **Unlocked** / **Locked** | The prop's lock was opened with its key, or locked again. |
| **Woke up** | The player woke up after sleeping: the map's triggers (anywhere on it) and the bed's own. |
| **Searched** | The player used *Search* on the [action bar](09-gameplay.md#the-action-bar): a Perception roll, then the *Searched* triggers of the zones they stand in and of the props and characters within 2 tiles. Pair it with *Search found* (the roll against a DC); "You find nothing." when none runs. *Since 0.32* |
| **Trap sprung** / **Trap disarmed** | The [trap](09-gameplay.md#traps) of the zone or prop sprang on the hero (walked in, used, a disarming failed by 5 or more) / was disarmed (by the hero, or by *Disarm trap*). An alarm bell, guards coming, a hidden door opening once the plate is safe. *Since 0.32* |
| **Pocket picked** / **Pocket: caught** | Someone of the party tried the character's [pocket](09-gameplay.md#picking-pockets): it noticed nothing (also when nothing was in it), or it caught the hand (it has said so over its head by then). The one who tried is the one who set it off. *Since 0.45* |
| **Turns hostile** | The character became hostile to the party: its faction's standing fell to -20, the player attacked it, or an event turned it ([Characters › Who fights and who flees](06-characters.md#who-fights-and-who-flees)). *Since 0.46* |
| **Would have died** | Something would have killed or felled the character, whose definition says *Cannot die*: it stays on 1 hit point, and the event decides what comes of it ([Characters › Someone who can't die](06-characters.md#someone-who-cant-die)). Blows that land together run it once. *Since 0.46* |
| **Time reached** | The clock reached that hour (12.0 = noon, 5.5 = 5:30) while the player is on the map, every day; also when time jumps past it by sleeping or *Set time*. The map's triggers, and since 0.35 those of the characters on it (a lycanthrope at dusk). |
| **Fight starts** / **Fight ends** | A [turn-based fight](09-gameplay.md#health-and-combat) started on the map / is over (won or fled; not when lost: the *defeated* menu comes). The map's triggers, and a character's own when it takes part (a boss's words when its fight starts; one that joins later fires *Fight starts* as it joins). |
| **Fell into a chasm** | Someone fell into a [chasm](09-gameplay.md#chasms-and-ravines) (pushed, shoved, swept in by a spell, or no longer flying over one): the map's triggers for anyone who falls, a character's own when it is the one falling. It runs as the fall begins, before the damage, and also for a fall into a deadly chasm (the character is lost right after, and still counts as defeated for quests). `in_chasm("player")` / `in_chasm(SELF)` tell who lies at the bottom afterwards. *Since 0.43* |

## Conditions

All conditions of a trigger must hold; each can be negated (*not*). Comparisons are *=, ≠, <, ≤, >,
≥*.

| Condition | Checks |
|---|---|
| **Flag set** | A flag (yes / no) was set |
| **Variable** | A variable (a whole number) compared with a value |
| **Has item** | The speaker carries at least so many of an item, in its bag or worn (coins: the party's purse; *the speaker's* since 0.44) |
| **Player HP** | The speaker's HP compared with a value (*the speaker's* since 0.44) |
| **Prop state** | A prop is in a state (*open*, *lit*…) |
| **Quest** | Not started, active, completed, failed, cancelled (its giver died, *since 0.46*), at a stage, at a stage or later |
| **Timer** | A timer's seconds left compared with a value (a timer that isn't running has 0: *> 0* = running) |
| **Text variable** | A text variable equals a text (*any case*: "Rosehill" = "rosehill"; an empty text = the variable is empty) |
| **Player sex** | Male or female: the speaker's (*since 0.44*; a member's is its definition's *Sex*, else by its body) |
| **Player race** | The speaker's race (*since 0.44*), e.g. goblin; a race holds for its subraces too (a project's own: the SRD 5.2.1's species have none) |
| **Has money** | The hero's money (every coin carried, in copper pieces: 1 gp = 100) compared with an amount (*≥ 500* = at least 5 gp). Pair it with *Take money*: the example's Greta and the stone house do |
| **Is attuned** | The speaker (*since 0.44*) is attuned to a magic item ([Gameplay › Magic items](09-gameplay.md#magic-items)) |
| **Was knocked out** | A fight knocked out a character of this name (or definition id) instead of killing it: the player chose *Knock out* ([Gameplay › Health and combat](09-gameplay.md#health-and-combat)) |
| **Has class** | The speaker's (*since 0.44*) class or subclass ( *fighter*, *champion*; empty = any class) at a level compared with a number (*≥ 3*); false without a class. With several classes (multiclassing) any of them counts, at the hero's level in it; empty compares the character level |
| **Has feat** | The speaker (*since 0.44*) has taken a [feat](09-gameplay.md#feats) (at a level-up, in the creator or given): *alert*, *grappler*. *Since 0.42* |
| **Alignment is** | The speaker's (*since 0.44*) [alignment](09-gameplay.md#alignment-and-gods) passes a test: ticked law words (lawful, neutral, chaotic) and morality words (good, neutral, evil), none ticked on an axis = any. *Lawful* + *good* = lawful good; *good* alone = any good; *lawful* and *neutral* + *good* = lawful or neutral good; negated *evil* = not evil. A hero without an alignment passes none (nothing ticked: has one at all). `alignment_is("any good")` in scripts. *Since 0.42* |
| **Worships** | The hero worships a [god](09-gameplay.md#alignment-and-gods) (a party member who speaks worships none: false, *since 0.44*; *Characters › Gods*; empty = any god, negated: none). `worships("solenna")` in scripts. *Since 0.42* |
| **Has feature** | The speaker has a class feature or a racial trait at its level, by its id: *thieves-cant* (a rogue's), *second-wind*; a subclass's and chosen options count. `has_feature("thieves-cant")` in scripts. The way to give a line or an answer only to those who understand it. *Since 0.45* |
| **Faction standing** | The player's standing with a faction (-100 to 100) compared with a value; at -20 or below its characters attack the player |
| **Time of day** | Between two hours; wraps around midnight (20 to 6 = at night) |
| **Proficient in** | The hero is proficient in a skill, tool or saving throw (`stealth`, `thieves-tools`, `save:dex`; skills and tools outside fights: the party member who leads; a member who speaks: its own, *since 0.44*). Until 0.27 *Skill level* |
| **Check passed** | The last ability check or saving throw (an *Ability check* action, a lock, crafting, `check()` in a script) succeeded, by at least a number (0 = just succeeded) |
| **Has contagion** | The speaker (*since 0.44*) has the [magical contagion](09-gameplay.md#magical-contagions), incubating or sick (empty = any): a healer's offer, a worried villager. Until 0.42 *Has disease*. *Since 0.32* |
| **Search found** | The hero's last search (a Perception roll) reached a DC: for *Searched* triggers (`search_roll()` in scripts). *Since 0.32* |
| **Passive check** | The passive check (the hero's, outside fights the leader's; a member who speaks: its own, *since 0.44*) of a skill, ability or ability:tool (10 + the bonus, +5 with advantage, −5 with disadvantage: dim light for Perception; 0 looking in darkness) is at least a DC: something noticed without rolling, e.g. on a zone's *Enter* ([Gameplay › Checks outside fights](09-gameplay.md#checks-outside-fights)). *Since 0.32* |
| **Knows spell**, **Player level** | Character progress (*the speaker's* since 0.44) |
| **Player has condition** | Poisoned, prone, exhausted… (or any condition) of the speaker (since 0.44); until 0.27 *Player has effect* |
| **Defeated count** | How many of a character kind the player has defeated (the bestiary's count) |
| **Pose** | A character is sitting, lying, at furniture or on its feet |
| **Script** | A script function returning yes / no |

## Actions

Actions run in order. *Dialog*, *Choice*, *Wait*, the walking actions and *Play cutscene* pause the
list until they finish; the rest happen at once. Actions that change an entity name a **target**:
`self` (the trigger's owner), `player`, or a placed entity's **name**. What actions change is kept
across map changes and in save games.

**Talking**
- **Dialog**: a line of text with a speaker. **Choice**: a question with options; the chosen
  option's number (0, 1, 2…) goes into a variable that later conditions check. An answer may have
  **conditions of its own** (since 0.42; *Shown if* in the files, a list an answer): it is offered only
  while all of them hold (an answer only a good hero gets: *Alignment is good*). The answers left out
  keep their numbers, so the variable always gets the answer's own number whatever was shown; when no
  answer is left the question isn't asked and the variable is set to -1. Brother Ansel in the
  example's chapel asks this way: *Tell me of Brookwen.*, *I want to help Emberbrook.* (only for a good
  hero), *What is in the offering box?* (only for an evil one), *Farewell.* Scripts do the same with
  `choice_shown(text, options, shown, var)` ([Scripting](08-scripting.md)).
- **Set mood**: the portrait mood a character shows ([Characters](06-characters.md#dialog-portraits-and-moods)).
- **Show emotion** / **Clear emotion**: an icon over a character's head (below).
- **Bark (speech bubble)**: a short line over a character's head that doesn't stop play (below).
- **Carry prop**: a character (or the player) carries a prop in both hands (empty = puts it
  down); while carrying it holds nothing else and the player can't attack. A prop with a 3D model
  is shown upright in front of the chest, turned with the figure (no side longer than about a
  third of the figure); a prop drawn from a picture is carried but not shown. A model with the
  clips `carry` and `walk_carry` (the figure kit's people, since 0.38) holds it in both arms,
  standing and walking.

**Game state**
- **Set flag**, **Set variable** (= or +=), **Give item**, **Take item**, **Heal player** (negative
  hurts), **Heal character**, **Give experience**, **Quest** (start, advance, set stage, complete, cancel,
  fail), **Unlock achievement**, **Autosave**. *Give item* and *Take item* are *the speaker's* (since 0.44): a member who talks, uses
  an item (unpacking a pack in its window)… gets the items in its own bag and gives them from it (coins still go to
  and come from the party's purse; what doesn't fit is lost, as for the hero, and a message says so). *Heal player* heals the speaker.
- **Give money**, **Take money** (gp / sp / cp): the hero's coins, with change in the fewest gold,
  silver and copper pieces and a toast ("Got 2 gp 5 sp", "Paid 5 sp"). *Take money* takes nothing
  when the hero has less: check *Has money* first. The project needs coins (items with a *Coin
  worth*).
- **Fall** (feet): the hero falls (a trapdoor, a collapsing floor): 1d6 bludgeoning per 10 ft, at
  most 20d6, into the roll log, and prone for a moment; they stay where they are (move them with
  *Teleport*, or use a *Drop* zone).
- **Eat / drink** (food days, water days): what the hero ate and drank today for *Food and water*
  (the *Rules* page): a ration is 1 day of food, a meal half a day, a waterskin half a
  day of water, a well a whole day. Put it on a food item's *Use* trigger (beside its *Heal*) or a
  well's. With the rule off it does nothing.
- **Change standing**: raises or lowers the player's standing with a faction (the *World*
  page's factions); at -20 or below its characters attack the player, above it they calm
  down at once.
- **Set faction**: a character on this map (*target*: `self`, a name) or `player` joins a faction;
  empty = back to its own (the placed character's, its definition's, its race's). Saved; who
  attacks whom changes at once ([Characters › Factions](06-characters.md#factions)).
- **Turn hostile** (since 0.46): a character turns hostile to the party for a day of the world and fights or runs as
  its definition says; with *hostile* off it calms down ([Characters › Who fights and who
  flees](06-characters.md#who-fights-and-who-flees)).
- **Send home** (since 0.46): a character goes to a **spot** of a **map** (empty = this one): a spawn point, a piece of furniture by its
  name (a bed it lies in) or a tile `x,y`. It leaves the fight it is in, its daily routine rests, and it stays there **until** an hour of the
  clock (the next time the clock shows it, at least an hour off; empty = until it is sent elsewhere), then takes up its day where its
  schedule has it. **Heal** makes it whole, **Calm** ends its anger at the party. It is the same character all the while: its name, its
  quests, its friendship and its events. Not for party members. `status` prints it in `waiting=`.
- **If / Else**: conditions and two action lists, for branches inside one trigger.
- **Emit event**: raises a custom event for other triggers. **Run script**: calls a script function.

**Entities and the world**
- **Set active** (show / hide an entity), **Set prop state**, **Set locked**,
  **Use a thing from afar** (a door, a lever, a chest works as if the player had used it, 0.46), **Move** (walk by
  tiles), **Face**, **Teleport** (the player to a map's spawn point).
- **Open world map**: the travel screen of a world map, with the party at its *Place* (empty = the
  place whose map this is). *Travel to* a place starts the journey there at once, whatever the
  route needs (a ferry paid for, a cart ride): the clock moves on by the route's time and the
  place's map is entered; without a route the party is simply there
  ([Gameplay › World maps and travel](09-gameplay.md#world-maps-and-travel)). *Since 0.38*
  With **By** (a vehicle, since 0.41) the journey is made with it: a vehicle of the party's lying
  where it is, else the passage on one sold there, its fare or upkeep paid and its encounters
  rolled; the map fades out as it casts off and the travel screen fades out as it arrives. No such
  way or too little money: only a message (the script's `travel_by`).
- **Give vehicle** / **Take vehicle**: the party gets a [vehicle](09-gameplay.md#mounts-and-vehicles)
  (a horse, a boat, a ship), waiting at the *Place* of the *World* map (both empty: where the party
  is), or loses one it owns (the one waiting where the party is, else the first). *Since 0.38*
  A route of a world map has **events on the way** of its own (not triggers: its *Events* list in
  the world map's form): each runs a *Common event* (its actions as here) or a script function when
  the journey gets to its point or by chance, with *Conditions* like a trigger's and *Once* like a
  trigger's *Once*. The journey waits while they run; to delay it, turn it back or end it elsewhere
  their *Run script* calls `journey_delay`, `journey_turn_back` or `journey_detour`
  ([Gameplay › Encounters and events on the way](09-gameplay.md#encounters-and-events-on-the-way)).
- **Equip item**, **Unequip slot**, **Give item to character**, **Take item from character**.
  *Equip item*'s *Slot* puts it somewhere else than its own slot: a light melee weapon into the
  *Offhand* (the left hand: fighting with two weapons), a ring into *Ring2*; a slot that doesn't
  take the item puts nothing on (the log says why). *The slot since 0.36*
- **Patrol**, **Schedule** (follow / stop), **Companion** (joins / leaves), **Companion order**,
  **Open companion window**.
- **Change shape**: a character takes another character definition's shape, or its own again (a
  lycanthrope's animal; [below](#shapes)). *Since 0.35*
- **Rush to (fighters)**: a character with *Chase* behaviour runs to where another character (or
  the player) is, following them for 15 seconds, and fights whoever it sees on the way. In the
  example the bandit chief's *Lads, to me!* brings his two men out of the trees to him.
- **Open shop**, **Shop stock** (add to or set a merchant's stock), **Open crafting**,
  **Pick a lock (DEX check)** (a DEX (Thieves' Tools) check against a DC; 1 or 0 into a variable),
  **Pick a pocket (DEX check)** (since 0.45: the one who acts tries the pocket of a character, DEX (Sleight of Hand) against its passive
  Perception; its *Pocket picked* or *Pocket: caught* events say how it went),
  **Sleep** (hours).
- **Let time pass** (*since 0.45*: hours of the world's time go by at once, half an hour too: the clock moves on, past midnight as well, and everything that lasts runs down, as on a journey; nobody rests; `pass_time(hours)` in scripts), **Set time of day** (turns the clock only: nothing runs down), **Set weather**, **Set wind** (since 0.42: a map's wind, the way it blows in degrees, 0 north, 90 east, and its strength 0 calm to 1 a storm; none set = back to the map's own; kept in the save game), **Spawners on / off**, **Defeat all enemies**. (*Defeat all enemies* during a fight takes the defeated foes out of it; the fight ends when none is left.)

**Cut-scenes and effects**
- **Play cutscene** (a [cut-scene](#cut-scene-timelines) or a script function), **Run alongside** (its actions run next to the event's, which goes on at once), **Walk to tile** (in a straight line, through walls and whatever else stands in the way: one for each corner goes round), **Walk up to character** (the same), **Place at tile**, **Dim the
  scene**, **Show / hide UI**, **Wait**.
- **Move route**: a character (or the player) walks a list of steps, added with one button each:
  *Move* (tiles in a direction), *Toward player* / *Away from player* (tiles), *Turn*, *Face
  player*, *Turn at random*, *Wait*, *Jump* (tiles away, or 0, 0 on the spot; a hop over anything
  in between), *Speed* (times its usual speed, for the rest of the route), *Animation* (a clip of
  its 3D model for some seconds), *Sound*, *Through walls* (on / off) and *Script*. **Skip
  blocked**: a step whose tile is taken (a wall, a prop, someone) is left out; off, it waits until
  the tile is free. **Repeat**: from the start again (the event doesn't wait for it); **Wait**:
  the event goes on when it is done. A new route replaces the character's current one; routes end
  when the map changes. The example's guard hops for joy in the intro. Under every window, menu and dialog a
  route **stands** (since 0.45): whoever is in the middle of a step or a jump ends it under a dialog or a window like the
  inventory, and the route goes on when it is closed. One exception: **while a dialog of a scene is read, the routes that
  scene started go on**, so someone can walk off or hop while a line is on the screen: *Move route* with *Wait* off, then
  *Dialog*. The scene's next line comes when the last one is read, also while they still walk; with *Wait* on it comes when they
  are there. Patrols, schedules and routes other events began stand meanwhile, and so does the scene's own once the scene is over.
  **In a fight** the whole route of someone who doesn't fight, its waits and jumps as its steps, goes on in the six seconds
  a round gives the world (since 0.45); only while an event runs does it go on at once, for the fight waits for the event.
- **Camera**: the camera pans to **a tile**, to **a character** it then follows (*self* or a name),
  or back to **the player**, over some seconds with an easing, and can **zoom** (1 = usual, 2 =
  twice as close); **Wait** holds the event until it is there. It stays where the event put it
  while the event or cut-scene runs, then glides back to the player by itself; a map change
  returns it at once. The example's intro pans over the village to Elder Rowan while the title card
  shows.
- **Scroll text**: text rolls up the screen over a background colour (credits, a story intro):
  centred lines, those starting with `# ` as headings in the skin's highlight colour; speed in
  screen pixels per second; a see-through background shows the map. The event waits until the last
  line has gone; holding confirm speeds it up, cancel skips it. It also works from a custom title
  screen entry.
- **Play sound** (with volume, pitch and pan), **Play music** (with a crossfade time), **Play music
  effect** (a fanfare: the music ducks under it and comes back after; *Wait* holds the event until
  it is over), **Shake the screen**.
- **Call common event**: runs a common event's actions here, as if they stood in this list
  ([Definitions › Common events](05-database.md#common-events)).
- **Show image** / **Hide image**: a picture over the game (below).
- **Show picture**, **Move picture**, **Erase picture**: picture layers, moved and faded (below).
- **Input number**: a window asks the player for a whole number (from, to, at most so many digits;
  typed, or Up / Down by one and Left / Right by ten) and puts it into a variable.
  **Input text**: asks for a text (at most so many letters; typed, the window starts with the
  current value) and puts it into a **text variable**, which `{name}`
  shows in any text like a number variable. The event waits for the answer. The example's
  Whisperwood shrine has a riddle stone (*Input number*: the answer 7), and the old stone house
  asks for its name once it is yours (*Input text*, shown as `{house_name}`).
- **Start timer** / **Stop timer**: a named countdown, **shown** at the top of the screen (minutes
  and seconds, the last ten in red) or hidden; when it runs out it runs a script function and / or
  fires a custom event. **Timers pause while any window, menu or dialog is open** (since 0.45 under the inventory, the
  journal, the map, a shop, a script's window… too, not only the pause menu and dialogs) and are saved: a timed puzzle
  waits while the player looks into the bag. So does the world's clock. Starting one again restarts it; *Stop timer*
  ends it without running anything. The example's *Hot Soup* errand (Greta, in the tavern) starts a shown timer in its first quest step: Elder Rowan's
  *Talk* step only counts while the timer runs, and running out calls `soup_gone_cold()`, which
  fails the quest.
- **Tint screen** (a colour over the whole screen, its opacity = how strongly, changing over some
  seconds; it stays until changed and is saved; opacity 0 takes it away), **Flash screen** (a
  colour fading out: lightning, a spell; left out when the player turned off screen effects),
  **Fade out** / **Fade in** (cover the screen with a colour and uncover it; a fade-out lasts
  across map changes until *Fade in*, so a *Teleport* between them changes maps unseen; dialogs
  and the HUD stay over it). The tint goes over the world and the pictures, under the HUD.
- **Play effect** (a sprite sheet's frames once, or an [animation](05-database.md#animations) by its id), **Fly effect to point** (a sprite sheet's frames, animated, as a projectile that calls a script on
  arrival), **Light at point**, **Light around player**, **Damage area**, **Damage around player**
  (both with a damage type: fire, cold…), **Heal area**, **Put out fires** (*since 0.46*: the fires on creatures and things within a radius go out), **Aim (then run script)**.

**Rules (SRD 5.2.1)**
- **Ability check**: rolls a check of the speaker (*since 0.44*: a member who talks rolls its own; nobody in particular:
  outside fights the party member who leads) against a DC (5 very easy, 10 easy, 15 medium, 20
  hard): a skill (`persuasion`), an ability (`str`) or ability:tool (`dex:thieves-tools`), normal or
  with advantage / disadvantage, and runs its **On a success** or **On a failure** actions. The
  result shows on screen, goes into the journal's *Rolls* page, and *Check passed* sees it later.
- **Saving throw**: the same with an ability's saving throw (`dex`, `wis`…): the speaker's (the hero's when nobody in
  particular set the event off).
- **Damage prop** (a prop, damage, type): damages a prop with object statistics past its damage
  threshold (poison and psychic do nothing); at 0 hit points it breaks: its lock is gone, it
  disappears or takes its broken state, its *Defeated* triggers fire (a collapsing barricade, a
  trap smashing a crate). `damage_prop()` in scripts.
- **Disarm trap** (a trap zone or trapped prop on this map, by name): disarms it for good, as the
  hero would (a lever beside the plate, a key that locks the mechanism); its *Trap disarmed*
  triggers fire. `disarm_trap()` in scripts. *Since 0.32*
- **Group check** (what, DC): the hero and every companion on the map roll; when at least half
  succeed, the **On a success** actions run, else **On a failure** (sneaking past a camp together).
  Companions roll with their stat blocks, under their names in the *Rolls* page.
- **Contest** (the hero's check, a character, its check): the hero's roll against a character's
  (by name, *self* = the trigger's owner; it needs a stat block) of the same check or another one
  (Athletics against Athletics; Stealth against Perception); the higher total wins, a tie isn't a
  win: **If the hero wins** or **Otherwise**. Both rolls go into the *Rolls* page.
- **Roll dice**: rolls an expression (`2d6+STR`, `1d20`, `8d6`; `STR` to `CHA` = the hero's
  modifier, `PROF` = the proficiency bonus) into a variable.
- **Set proficiency**: makes the hero proficient in a skill, tool or saving throw, or takes it
  away. (*Give skill points* and *Add mana*, which did nothing since the SRD rules, are gone
  since 0.42, as is *Set frame*, a prop's frame offset: props switch states with *Set state*.)
- **Apply condition**: a [condition](09-gameplay.md#conditions-and-damage) on the player or a
  character (poisoned, prone, exhaustion with its levels…) for some seconds (0 = until removed),
  with an optional **saving throw** that keeps it off (ability and DC) and **every round** damage
  of a type or healing (`1d4` fire, `2` healing), and a **boon or bane** for as long (a die on
  attacks or saves, AC, speed, a resistance, advantage against poison: the library's Antitoxin).
  *None* as the condition = only the per-round part or the boon. The character is found by its
  placed name, else as the first on the map of the character definition of that id (one placed
  without a name, as a spawner's). Until 0.27 *Apply effect*.
- **Expose to contagion** (a contagion, *its saving throw* or none): the speaker (*since 0.44*; else the hero) meets a
  [magical contagion](09-gameplay.md#magical-contagions): a dirty well, a sick villager's cough; it
  waits for its onset (nothing while that one is immune to it). `infect()` in scripts. Until 0.42
  *Expose to disease*. *Since 0.32*
- **End contagion** (a contagion, empty = every one): ends the speaker's (*since 0.44*; else the hero's) contagion; its exhaustion stays
  for rests to take away. A healer, a remedy. `cure_disease()` in scripts. Until 0.42 *Cure
  disease*. *Since 0.32*
- **Expose to poison** (a character or the player, an item with a *Poison* section): its
  Constitution save, then its damage and conditions ([Gameplay › Poisons](09-gameplay.md#poisons)):
  a drugged ale, a gas trap, a poisoned well; a bystander (a character that doesn't take part in fights) is left
  alone. `poison()` in scripts. *Since 0.32*
- **Remove condition**: one condition, or all of them with their damage per round (the character
  found as by *Apply condition*). Until 0.27
  *Cure effect*.
- **Lift curse** (the player or a character): ends every [curse](09-gameplay.md#curses) on it, as
  *Remove Curse* does; the hero's attunement to cursed magic items ends with it. `remove_curse()` in
  scripts (`curse()` gives one). *Since 0.42*
- **Climb out** (the player or a character): one at the bottom of a [chasm](09-gameplay.md#chasms-and-ravines) tries to climb out (Strength (Athletics), DC 10 up to 20 ft deep, 15 deeper; a climber or a flier needs no roll); in a fight only on its turn, taking its movement. `climb_out()` in scripts. *Since 0.43*
- **Short rest**: opens the rest window, where the hero spends hit dice; an hour passes.
- **Long rest** (hours, 8): like sleeping without a bed: full HP, all the hit dice back, one level of
  exhaustion less (SRD 5.2.1); conditions with a duration shorter than the rest are over ([Gameplay › Rests](09-gameplay.md#rests)).
- **Heroic inspiration** (since 0.42): the speaker (*since 0.44*: a member who talks) gains [Heroic Inspiration](09-gameplay.md#heroic-inspiration) (SRD 5.2.1;
  one at a time: nothing when the hero has it already). A reward for something heroic; `give_heroic_inspiration()` in a script.
- **Give feat** (since 0.42): the hero takes a [feat](09-gameplay.md#feats) (SRD 5.2.1), whatever its prerequisite asks; one
  it has already only when the feat is repeatable. What it asks to choose takes the first options. `give_feat("alert")` in a script.
- **Set alignment** (since 0.42): the hero's [alignment](09-gameplay.md#alignment-and-gods), on both axes or one (the other
  kept: *morality evil* after a dark deed); neither = none. `set_alignment("chaotic good")`, `set_alignment_morality("evil")` in scripts.
- **Set god** (since 0.42): the god the hero worships (empty = none): a vow at a temple. `set_god("solenna")` in scripts.
- **Start fight**: a [turn-based fight](09-gameplay.md#health-and-combat) with the hostile
  characters within 12 tiles of the player (their allies and the party join); nothing without any.
  An ambush: *Set active* shows the bandits, *Start fight* begins it.
- **Set class** (target, class, level): gives the hero (*player*) or a party member on this map a
  [class](09-gameplay.md#classes-and-levels): its saving throws and proficiencies; the choices of the
  levels it has open the level-up window. *Level* 0 keeps the level; a higher one comes
  with the experience and hit points to match, for a party member who joins and (since 0.45) for the hero.

In the example, Tilda's quest reward offers "Ask for a bit more": an *Ability check* (Persuasion,
DC 13) whose success gives ten more coins. Brom the smith, on his stool at the tavern in the evening,
offers an arm-wrestle for a gold piece: a *Contest* of Athletics against his (his entity's stat block
has STR 16). A zone by the forest clearing's plaza has a *Passive check* (Perception 13): by day the
hero notices some lost gold pieces in the grass, at night (dim light) they walk past, unless a
*Search* finds them (*Searched* with *Search found* 13; a flag keeps them found once). The mine's
lower chamber hides a miner's stash behind a loose stone (*Searched*, *Search found* 15).

**Magic**
- **Learn spell** (only when the speaker's class lists the spell; *the speaker's* since 0.44), **Teach spell** (a party member
  whose class lists it).
- **Cast spell** (spell, target, free): the speaker (*since 0.44*; else the hero) casts a spell outside a fight on
  *player* (the hero), a character on this map or, with no target, itself; with a slot unless *free* (a scroll, the story's casting: a priest's
  blessing). Story-only spells act only this way.

AI agents get every event, condition and action with its fields as JSON ([below](#the-json-form-ai-agents-hand-written-files)).

## How triggers run

- **Every** trigger whose event matches and whose conditions hold runs, in order: a definition's
  triggers before a placed entity's own, each list from top to bottom.
- All conditions are checked **before** any action runs. A trigger that sets a flag doesn't stop
  another trigger of the same moment that checks that flag: give such triggers conditions that
  exclude each other (*Flag set* on one, *not Flag set* on the other).
- **once** makes a trigger run a single time per save game.
- Texts may use `{player}` (the player's name), `{leader}` (the name of the one who leads the party: the hero unless a member leads; as a speaker, their portrait), `{sir|madam}` (by the player's sex), `{speaker}` and `{speaker:sir|madam}` (the speaker's name and the word by its sex, *since 0.44*),
  `{variable}` (a variable's value) and `{key:interact}` (the key of an action, as the player
  set it: "E"; any action id such as `attack`, `journal`, `map`
  works, `interact` is the same as `confirm`). In a speaker, `{self}` is the owner's name. Item
  descriptions understand `{key:…}` too ("press {key:interact} to cast").

### Message codes

Dialog and Choice texts may also carry **message codes**, in the same braces:

| Code | What it does |
|---|---|
| `{c:gold}…{/c}` | Colours the text up to `{/c}`. Colour names: `white`, `gray`, `red`, `green`, `blue`, `cyan`, `yellow`, `gold`, `orange`, `purple`, `pink`, `brown`, plus the names the game's UI skin adds ([UI skins](05-database.md#ui-skins)); or `#rrggbb`. |
| `{i:room_key}` | Shows an item's icon inside the line (the item's id). |
| `{w:0.5}` | Pauses the typing for that many seconds (up to 60). |
| `{s:2}` | Types the rest of the line at that speed: 2 = twice as fast, 0.5 = half as fast. |
| `{name:A voice}` | Shows another name in the name box (and the dialog log). |
| `{at:top}` | Shows the box at the `top`, `middle` or `bottom` (the usual place) of the screen. |

Example: `Here's the {i:room_key} {c:gold}key{/c} to your room.{w:0.4} Sleep well!`

- The action's form has a row above the text: the box's place, **Colour** and **Icon** menus and
  **Pause**, each inserting its code at the cursor. A preview below the text shows the colours,
  icons and pauses, and names anything in braces that isn't a valid code.
- Pressing E while the text types out still shows all of it at once, pauses included.
- The dialog log (journal) and Choice options show the text without codes.
- A leading `{at:…}` isn't part of the text translators see. The other codes are: a translation
  keeps them (*Problems* warns when one is missing, and about unknown codes and icons of items that
  don't exist).
- Scripts: `say_at("top", speaker, text)`, or the codes inside any `say` text.

## Common patterns

### A character with something new to say

Two *Interact* triggers on the character:

1. *Interact*, if **not** *Flag set* `met_mira`: *Dialog* "Hi! I'm Mira.", *Set flag* `met_mira`.
2. *Interact*, if *Flag set* `met_mira`: *Dialog* "Hello again, {player}."

Because both are checked before either runs, the first conversation shows only the first trigger.

### A reward that happens once

*Interact* on a chest-like prop, **once**: *Dialog* "You found 20 coins.", *Give item* `coin` 20,
*Set prop state* `self` `open`. For real containers, tick *Lootable container* in the prop instead.

### A locked door

Give the door prop a lock (its form's *Lock*): the key item, *on unlock: switch to state
open*. Put the key somewhere: in a chest, a shop, an item lying on a map, or a *Give item* action.
An *Unlocked* trigger on the door can add a line or a sound.

### A quest

Describe it as a quest definition ([Definitions › Quests](05-database.md#quests)): the giver, the
offer, each step (talk to someone, reach a place, conditions that hold) with actions when it starts
and when it is done, and the rewards. The game plays it; the giver needs no triggers. The example's
quests are all built this way (Elder Rowan's two, Tilda's, Mira's, Bram's, Ida's, Brom's and the
elven herbalist's).

Triggers still take part where a quest needs more than the editor describes:

- something the player does elsewhere counts: the clues three villagers give for Mira's cat (their
  *Interact* triggers run `cat_clue()`, which adds to `cat_clues`; the quest's step is done when
  `cat_clues` >= 2);
- a map changes during a step: a *Map enter* trigger with the *Quest* condition (*active at
  stage*) puts the cart's outlaws or the lost cat there;
- a quest is started from somewhere else: Greta's tavern menu starts *Rumours at the Tavern* with
  the *Quest* action (**start**); the quest has no giver, its steps and rewards still play.

The *Quest* action (**advance**, **set stage**, **complete**, **fail**) and condition work on these
quests too, and their step actions and rewards run whichever way a quest moves on.

### A shop after a greeting

A merchant whose *Talking opens the shop* is off: *Interact*: *Dialog* "Welcome!", *Choice* "Buy
something?" (Yes / No) into `shop`, *If* `shop` = 0: *Open shop* `self`.

### Shapes

**Change shape** gives a character on the map (`self` = the trigger's character, or
its name) the shape of a character definition until it is changed back: a new look, stat block,
speed, attacks and triggers (the shape's definition's), the same name, side and conditions. An empty
shape brings back its own. With **keeps its hit points** (the default) the hit points go with it
into the shape and back, as with the SRD's shapechangers; dying in the shape, it dies in its own (its
loot and *Defeat* triggers are its own definition's). Without it the shape has hit points of its own, its
definition's in full, and the old ones come back with its own shape; at 0 in the shape it is itself again, and what is left
of the damage is taken from the old ones: for a story's transformation that is to be beaten twice. (Neither is the SRD
5.2.1's *Wild Shape* or *Polymorph*, which give temporary hit points: they are class actions and spells.) Shapes aren't kept in save games:
a map loaded again shows everyone in their own shape, and their *Map enter* triggers set the shape
again. `change_shape()` and `own_shape()` in scripts. *Since 0.35*

The starter library's **lycanthropes** carry it as content: the werewolf, wererat, werebear,
wereboar and weretiger each have a human form that turns into its animal form at dusk (*Time
reached* 20:00), when the map is entered at night (*Map enter* with *Time of day* 20 to 6) and when
a fight starts (*Fight starts*); the animal form turns back at dawn (*Time reached* 6:00) and when a
fight ends by day. Place the human form; adding it from the library brings the animal form along.

### Emotions over heads

**Show emotion** puts a small animated icon over a character (or the player): surprise, joy, anger,
a thinking "...", a sleepy "Zz" and so on. It pops up, follows the character while it walks, bobs a
little and fades out.

| Setting | Effect |
|---|---|
| **target** | `self`, `player`, a placed character's name |
| **emotion** | The name of an animation of a sprite sheet of the kind *Emotions* (the starter library has 14: `surprise`, `confused`, `anger`, `joy`, `love`, `embarrassed`, `sad`, `fear`, `sleepy`, `thinking`, `idea`, `music`, `sweat`, `annoyed`) |
| **seconds** | 0 = 2.5 s; -1 = until **Clear emotion** |
| **wait until it is over** | The event goes on only afterwards (a beat before a line) |

Put it right before a *Dialog* to show how the speaker feels while they talk. Characters also show
emotions by themselves when *Automatic emotions* is on (the *Look & feel* page): enemies are
surprised when they notice the player, confused when they lose them and afraid when they flee;
sleepers snore; companions are happy when they learn a spell. In the example, the guard is surprised
to see you arrive, Tilda is glad to meet you, Elder Rowan dozes, thinks before he tells you about the
lights and is happy when you return, and Pip is relieved when the remedy works.

### Barks: lines in passing

**Bark (speech bubble)** shows a short line in a speech bubble over a character (or the player):
"Fresh bread!", "Cold tonight...". Unlike a *Dialog* it opens no dialog box and doesn't stop the
player or the event; the bubble follows the character, pops up and fades out.

| Setting | Effect |
|---|---|
| **target** | `self`, `player`, a placed character's name |
| **lines** | One line per row: one of them is said, at random, never the same one twice in a row. Placeholders (`{player}`, `{sir\|madam}`) work, and the lines are translated like dialogs |
| **seconds** | 0 = by the line's length (2 to 7 s) |

When a character barks is up to the trigger: an *Hour* map trigger (the baker calling out at dawn),
a *Trigger* zone the player walks through (the stalls of a market), an *If* on the weather or a
variable. A character says one line at a time; a new bark replaces the old one. A character more
than 12 tiles from the player, or not on the map (away on its daily routine), says nothing. In scripts:
`bark("Tilda", "Fresh bread!")`.

In the example, Oswin the crier calls the news in the square in the morning and afternoon, the guard
calls the hours at night, Tomas offers apples at the market (and grumbles when it rains),
Finn shushes you at the pier, the elder looks up from his book, and Bram, Brom and Greta greet you
in the bakery, the smithy and the tavern: *Hour* map triggers, *Trigger* zones by their stops and
*Map enter* triggers indoors.

### A picture when you first meet someone

**Show image** draws a texture whole over the game, for a full-body painting of a character, a
letter, a map or a poster:

| Setting | Effect |
|---|---|
| **picture** | The texture (*New…* › Texture › *from a file* takes a PNG of any size, the frame size doesn't matter) |
| **Wait until closed** | On: the event goes on once the player closes the picture (E, a click or Esc). Off: it stays **behind** the following dialogs until *Hide image* or the end of the event, so a character can talk in front of their portrait |
| **Scroll** | A picture taller than the window keeps the window's width and pans slowly down and back up; the arrow keys and the mouse wheel scroll it by hand |
| **size** | 1 = the picture's own pixels (painted art); 2, 3… for small pixel art. A picture larger than the window is scaled down to fit, keeping its proportions, and drawn smoothly |

The example's Tilda shows both the first time you enter her shop: her full figure, scrolling, then
her portrait behind her greeting. Her first *Interact* trigger (with *not Flag set* `met_tilda`):
*Set flag* `met_tilda`, *Show image* `tilda_full` (wait, scroll), *Show image* `tilda_portrait`
(no wait), *Dialog*, *Dialog*. The portrait goes when the conversation ends and her shop opens.

### Picture layers

For title cards, a portrait sliding in, a glowing rune over a door: up to 100 pictures at once,
each on a numbered **layer** (higher numbers are drawn over lower ones), above the map and below
the HUD. They are saved with the game, a move in progress included.

**Show picture** puts a picture on a layer (replacing what it showed):

| Setting | Effect |
|---|---|
| **layer** | 1 to 100 |
| **picture**, **frame** | A texture and its frame (when it is a sprite sheet) |
| **place** | On the screen: x, y pixels from an **anchor** (`top_left` … `center` … `bottom_right`; counted inwards from the edges, like HUD elements: with `center` at 0, 0 the picture sits in the middle). **On the map**: x, y are a map tile and the picture's middle sits on it, moving with the map |
| **look** | Size (x 2 for small pixel art), opacity (0 to 1), rotation (degrees), tint (multiplies its colours; white = as drawn), **Additive** (adds its light: glows, magic) |

**Move picture** changes a picture over some **seconds** with an **easing** (*linear*, *in*:
starts slowly, *out*: ends slowly, *in_out*): tick the values to change (place, size, opacity,
rotation, tint); the others stay. **Wait** makes the event wait until the move is done.
**Erase picture** takes a layer's picture away (layer 0: all of them).

The example's intro shows the *Emberbrook* sign as a title card: *Show picture* (layer 1, anchor
center, size x 4, opacity 0), *Move picture* (opacity 1 over 1.5 s, wait), *Wait*, *Move picture*
(opacity 0), *Erase picture*. Scripts: `picture_show`, `picture_move`, `picture_erase`
([Scripting](08-scripting.md#pictures)).

### A cut-scene

*Play cutscene* plays a **cut-scene** (see below), or a script
function of that name ([Scripting › Cut-scenes](08-scripting.md#cut-scenes)), with the HUD hidden
and black bars in.

## Cut-scene timelines

![The intro on its timeline](../images/editor-timeline.webp)

A cut-scene (*Story › Cut-scenes* in the Project browser, saved in `defs/cutscenes.ron`) is a timeline instead
of a script: **tracks** of **cues**, each cue an ordinary action at a moment in seconds.

| Track | Its cues |
|---|---|
| **Actor** (the player or a character by name) | *Walk to tile*, *Walk up to character*, *Place at tile*, *Face*, *Show emotion*, *Bark*, *Move route*, *Set mood*, *Set active* |
| **Camera** | *Camera*, *Shake the screen* |
| **Dialog** | *Dialog*, *Choice*, *Wait*, *Run script* |
| **Sound and music** | *Play sound*, *Play music*, *Play music effect* |
| **Pictures and screen** | *Show / Move / Erase picture*, *Tint screen*, *Flash screen*, *Fade out / in*, *Dim the scene*, *Play effect*, *Set weather*, *Set wind* |

A cue **waits** (the default for dialogs, walks, waits and fades) or **runs alongside**. A cue that
waits holds the scene until it is done (a dialog until the player closes it, a walk until the
walker arrives): the cues after it come that much later. One that runs alongside starts at its
moment and the scene goes on (a pan while a title card fades in).

**Editing.** A cut-scene's tab shows its timeline above the form: one row per track, the cues as
boxes at their time. Drag a cue to move it in time, click it to change its action, its time and
*Waits* below; a click on a track's name opens its menu, which adds one of the actions that fit
it at the playhead (and, for an actor, changes whose track it is); **+ Track** adds a new row. A
character has one track: a second one for the same character is refused (its cues go on the one
it has). Click or drag along the time axis to move the **playhead**: **Show its map** puts the
cut-scene's map above the timeline (the timeline keeps the larger share), where each actor stands
at that moment (a ring with its name; a thinner ring while it walks) and the camera's frame. The
preview doesn't play animations and doesn't count waits for dialogs.

**Play from here** play-tests the cut-scene from the playhead: what happened before that moment
is done at once (walkers stand where they were going, the camera and pictures are where they
moved to; dialogs, sounds and emotions are left out), then it plays on, in the Play tab.

*Play cutscene* (and `cutscene("id")` in scripts) takes the cut-scene's id. The example's intro
(the village's *Map enter* trigger, *once*) is the cut-scene `intro`: the player walks in from
the west edge while the camera pans over the village and the *Emberbrook* sign fades in and out,
then the guard comes over, hops for joy and talks.

**Fast forward.** The player may hold **Space** while a cut-scene plays (the lower black bar says
*Hold Space: fast forward*, brighter while it is held): the world runs eight steps a frame (walks,
waits, the camera, fades and cues all eight times as fast, each step as an ordinary frame's, so nothing
jumps), a dialog line shows whole at once and goes on by itself after a short moment, and a *Choice*
always waits for the player. Keys and clicks count only once per frame meanwhile, and Space keeps its
other meanings outside cut-scenes. The example's intro takes about thirty seconds read line by line, a
few with Space held.

The action **Run alongside** (*Cut-scenes and effects*) runs its own list of actions next to the
event's: the event goes on at once. Cut-scenes use it for cues that don't wait.

## The Events graph

![The Events graph of Whisperwood](../images/editor-events.webp)

**Events graph** in a map's bar (or *Map › Events graph*) opens the map's events as a graph in
a tab of its own, *Events: village*:

- first **who has events**: the map itself, its zones and what is placed on it; next to each its
  **events**, with *When …*, their conditions (*If …*) and their actions in the same words as the
  event sheet (an event a placed thing has from its definition says *Event of its definition*);
- then the **script functions** they run, with their dialog lines, choices, events, flags and
  teleports read from the script;
- and the **maps** they lead to.

The lines show how things connect (the legend above the graph says the same): **grey** an event
of who has it, **green** runs a script function, **orange** raises an event that other events
listen for, **blue** sets a flag or variable (or keeps a choice's answer) that conditions and
scripts test, **purple** a teleport, portal or transition to another map. A line that comes from
an action starts at that action's line.

The graph shows, it doesn't edit: **a click on a card goes where it is edited**. Who has events and
their events open the map with that thing selected (its Inspector edits its events), a script
function opens its script at the function, a map opens that map. *Everything on the map* /
*Only what is selected* switches between the whole map and only what the events of the thing
selected on the map lead to; *Functions: those the map reaches / all* also shows the functions
nothing on the map runs. *Find* dims the cards that don't have what is typed (a name, a flag, a
word of a line) and moves the view to the first card that has it (*1 of 3* beside the field);
**Enter** goes on to the next. Drag a card to move it (*Arrange* lays them out again); drag the background or
turn the wheel to move the view, Ctrl+wheel zooms. The pointer on a card lights its lines.

## The JSON form (AI agents, hand-written files)

AI agents ([chapter 13](13-ai-agents.md)) write triggers as JSON, and the definition files hold
them in the same structure:

```json
{"on": "Interact",
 "conditions": [{"cond": {"Quest": {"quest": "pest_control", "check": "NotStarted", "stage": 0}}, "negate": false}],
 "actions": [{"Dialog": {"speaker": "Elder", "text": "Slimes in the cellar again, {player}…"}},
             {"Choice": {"speaker": "Elder", "text": "Will you help?", "options": ["Yes", "Later"], "var": "help"}},
             {"If": {"conditions": [{"cond": {"Var": {"name": "help", "op": "Eq", "value": 0}}, "negate": false}],
                     "then": [{"Quest": {"quest": "pest_control", "op": "Start", "stage": 0}}], "otherwise": []}}],
 "once": false}
```

Every event, condition and action has a JSON form like these; the agent server's
`events_reference` tool prints all of them with example values (always matching the running
editor), the events each owner accepts, and the operators (`Eq`, `Ne`, `Lt`, `Le`, `Gt`, `Ge`;
quest checks `NotStarted`, `Active`, `Completed`, `Failed`, `AtStage`, `StageAtLeast`, `Cancelled`; quest
operations `Start`, `Advance`, `SetStage`, `Complete`, `Fail`, `Cancel`; variable operations `Set`, `Add`).
A `"target"` names `self` (the trigger's owner), `player` or a placed entity's name. Agents send
triggers to `set_triggers`, `add_trigger`, `place_entity` / `update_entity` (`triggers`),
`add_zone` (`triggers`) and `upsert_def` (`triggers` / `on_use`); `set_triggers` refuses events
the owner can't receive ([Where triggers live](#where-triggers-live)).
