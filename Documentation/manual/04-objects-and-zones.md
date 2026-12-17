# 4. Objects and zones

## Objects: props, characters and items on a map

What stands on a map and does something is an **object**: a placed copy of a definition.

- **Props**: chests, doors and gates, lamps, furniture, crafting stations, farm plots, ore veins,
  trees to chop. (A prop that only stands there is placed as [scenery](03-maps.md#scenery).)
- **Characters**: villagers, merchants, enemies, animals.
- **Items**: things lying on the ground to be picked up. Pressing E on one picks it up.

### Placing

1. Choose **Place** (N).
2. In its panel on the left, pick what to place: a search box (name or id) and the kinds *All*,
   *Characters*, *Props*, *Items*, *Structures*, *Scatter sets*. The panel says what the picked
   prop will be: an object (it does something: events, a state besides its first such as a lamp
   that is lit or out or a lever, a container, a lock, a use, something to gather, a trap, an
   object that breaks, or ticked **Interactive when placed** in its definition: a sign, a notice
   board) or scenery. A game without any of a kind offers
   *New…*; the asset library has ready-made ones (*Asset library* under *Game* in the Project
   browser, or *New…* › *as one of the asset library*).
3. Click the map. Characters, items and props that keep to the grid snap to the tile; props that
   turn freely (since 0.42: furniture, chests, barrels) go where you click
   ([Maps › Placed freely](03-maps.md#placed-freely)); hold **Shift** for free placement of anything,
   **Ctrl** for whole tiles, **Ctrl+Shift** for half tiles. Big props snap by
   their footprint (props an even number of tiles wide stand on a tile edge). **R** turns the next
   one a quarter, or 15 degrees when it turns freely (**Alt+R** one degree, **Shift+R** back). The status bar says what was placed and on which tile; for scenery it ends in
   a **Make interactive** button: a sign put down as scenery becomes a thing of the map with one
   click, to give it a name and what it says.
4. **Right-click, Esc or *Stop* ends placing.**

In the game, the pointer frames in yellow only what a click or E does something with. A prop placed
as an object is framed when it has a use of its own (an event waiting for *Interact* or *Use item*,
things in it, a lock, a door, a seat or a bed, something to gather, a farm plot), when its
definition is *Interactive when placed* or climbable, when you gave it a name where it is placed,
when it holds a trap the hero noticed, or when it is a counter someone keeps. An object with only
other events (a search, a fight) or none, such as tables placed as objects, gets no frame, and E
passes it by: give it a name or tick *Interactive when placed* to make players look at it.

The **Outliner** above the Inspector lists everything placed on the map (characters, objects,
items, scenery, zones; searched): click one to select it on the map.

Each row has an **eye** and a **lock** at its right end (shown under the pointer, and always while they are set), and
each group (*Characters*, *Objects*, *Scenery*, *Zones*…) one for all its rows. A **hidden** thing
isn't drawn on the map and can't be clicked there (hide the trees to work on the ground under them);
a **locked** one is drawn, but a click or a drag on the map goes through it to what lies beneath (a
house you don't want to move by accident). A scenery row is every piece of that prop. Both are your
view only: kept per map in the editor's notes (`editor/meta.ron`, so they are there after a
restart), never in the map or the game, and no step of the history. The Outliner's **...** menu has
*Show all* and *Unlock all*. Selected from the Outliner, a hidden thing is still selected and
changed in the Inspector; AI agents work on everything, hidden or not. Editor scripts: `mapact
hide|show|lock|unlock` for the selection.

The Outliner's **Lights** group lists what gives light on the map: placed lamps, braziers and
fires, characters carrying a light, and scenery that glows (by what it is, *Street Lamp x 12*).
A light hidden by its eye (here or in its own group) gives no light in the view either, so the
map at night shows what it looks like without it. The map's bar has **Layers**: the painted
ground, scenery, and characters, objects and items, switched off and on (what is switched off is
neither drawn nor clicked), and **Light and darkness** (the map at an hour, with its lights) and
**Fog and weather**, the same switches as *Light* and *Weather* on the bar, and **Parallax
layers** (the map's pictures behind and over it, [Maps › Parallax layers](03-maps.md#parallax-layers)),
and **Walls whole** (since 0.41): inside a building (a map lit *Indoors*) the near walls of its rooms are
drawn low, as the game draws them, with the windows on them left out; ticked, they stand whole, to build
them ([Maps › Inside a building](03-maps.md#inside-a-building)).

### Selecting and moving

With the **Select** tool (V), click an object to select it and drag it to move it. A selected
thing is outlined in gold along its shape (since 0.42; a box before), also when it is turned or
stands behind something; the thing under the pointer is outlined in white. Things lying flat on the
ground (a rug, a sign painted on the floor) keep a frame. Clicking again on
the same spot picks the next of the things stacked there. Esc lets go of the selection. **Ctrl+D**
duplicates it (a tile to the east), **Delete** deletes it, **R** turns it (15 degrees when it turns
freely, **Alt+R** one degree, **Shift+R** back). A dragged prop that turns freely goes where the
pointer takes it; **Ctrl** puts it on whole tiles, **Ctrl+Shift** on half tiles, **Shift** anything
free to the pixel (a Ctrl or Shift *click* on a selected thing still takes it out of the selection; a
drag moves it). Its Inspector has
**Feet x**, **Feet y** and **Angle** for exact numbers.

**Several at once:** **Shift+click** or **Ctrl+click** adds a thing or zone to the selection (or
takes it out again); a **drag on empty ground** selects everything inside the box (*Picks* in the
map's bar says what a box takes: characters, objects and items, scenery, zones). Dragging one of the
selected moves them all together; **Delete**, **Ctrl+D**, **Ctrl+C** / **Ctrl+X** / **Ctrl+V** act
on all of them. Each of these is one step of the history. The Inspector then offers *Duplicate*,
*Delete*, *In a row* / *In a column* (in line with the first one selected), **Replace with…**
(another definition of their kind, each where it stands, with its name and events) and *Save as
structure*. **Alt+drag** selects a region of tiles instead ([Maps › Copying, cutting and pasting
regions](03-maps.md#copying-cutting-and-pasting-regions)).

### The Inspector

The right panel shows the selected object: its name and what it is (*Character at tile 34, 22*),
**Edit definition** (opens what every one of them is), *Turn*, *Duplicate*, *Delete*, *Replace
with…* and, for a prop, *Make scenery*; for a prop with states its **State** when the map is first
entered (a gate that starts *open*). Then its form:

| Section | What it's for |
|---|---|
| **Placed here** | Its **Name** (like `guard` or `cellar_door`: actions and scripts address objects by this name, so give one to everything an event should talk to), **Facing**, **Active** (hidden ones can be shown later with the *Set active* action, e.g. a reward that appears), a character's **Faction**, a stack's count. A prop whose definition's events read what each placed one says (the library's **sign** and **notice board**: their event shows it with `self_text()`, [Scripting](08-scripting.md)) has **What it says here** first: type the sign's words, and it says them when used, without an event of its own (a placed sign that has its own event leaves it empty, or both show). Other props have it under *Show all fields*. |
| **Daily life** (characters) | A patrol route (*Add waypoints*: clicks on the map), a daily schedule, an activity ([Characters](06-characters.md)). |
| **Its own, instead of the definition's** | What this one has differently: a prop's container, lock, loot and light; a character's **Behavior** (it stands still, wanders or chases: the villager who wanders elsewhere stays at the well here; while it has none, the line under it says what its definition does), look, equipment, carried items, portrait, shop, loot, stat block and light. Left empty, the definition's counts. **+ Add** starts it as the definition's (since 0.36.2): a chest's own container keeps the definition's slots and the state it opens to (its lid still opens), a merchant's own shop its stock; then change what differs. (A *Behavior* of its own starts standing still: it is there to differ.) |
| **Events** | Its own events, *in addition to* its definition's, as an event sheet (its pickers, like every picker of the Inspector,  offer the asset library's assets too, with their pictures, as a definition's form does: a *Learn spell*'s spell picked *From library* comes into the project). Under them, **From its definition (Statue)**: the definition's events, which play for this one too, read only and folded (open one to read its conditions and actions as sentences); *Change them in Statue* opens the definition's tab, and each has its own *Try it*. A definition without events shows nothing there. See [Events](07-events.md). |

What happens to an object during the game (a prop's state, a door unlocked, a character defeated,
an object hidden) is kept across map changes and in save games.

## Zones

Zones are rectangles on a map, invisible in the game. Choose **Zones** (Z), pick the kind in its
panel, and drag a rectangle; drag a zone to move it, its corners to size it. The Inspector shows its
name, kind, place, events and (spawners) the loot of what it spawns.

A zone can also be **Round** (since 0.38): the circle or ellipse that fits in its rectangle, for a
round clearing's encounter, a pond's fishing spot or a plaza's trigger. Pick *Round* above the
kinds in the Zones panel before dragging, or change *Shape* in the Inspector later. A round zone is
entered and left at its round edge; spawners and encounters put their characters only on tiles
whose middle is inside it, a fishing spot takes only those tiles as its water, an ambience fades
from its round edge and characters keep off a round drop's tiles. A round trap springs, is found
and disarmed at its round edge, and shows as its circle or ellipse once found.

| Zone | What it does |
|---|---|
| **Spawn** (a spawn point) | A named place where the player can arrive: the project's start, the target of a portal or a *Teleport* action. Usually one tile. |
| **Portal** | Entering it moves the player to a spawn point on a map (target map and spawn from dropdowns). Good for doors into houses. **Left by its door** (since 0.41): walking onto it doesn't leave; using the door that stands in it or touches it (E in front of it, or a right-click on it) does, once it is unlocked. Inside a building this is the way out: a *Front Door* in the wall, the portal on the floor in front of it (characters on their schedules still go out and come in there), the spawn one arrives at on the same tile. |
| **Trigger** (an area) | Runs its triggers when the player enters it, leaves it or presses E inside it. Good for "you feel watched" moments, quest steps and traps. |
| **Spawner** | Keeps a group of characters alive inside it (below). |
| **Encounter** | Spawns a group of monsters, listed or picked for the party's level ([below](#encounters)). |
| **Transition** | One end of a two-way link between maps (below). |
| **Fishing spot** | Water where the player can fish ([Gameplay › Fishing](09-gameplay.md#fishing)). |
| **Drop** | A pit or a ledge's edge, its **height** in feet: the player walking in falls (1d6 bludgeoning per 10 ft, at most 20d6, and prone for a moment) and **lands on** the nearest spawn of that name, on this map or another (*Lands on map* empty = this one), or with no spawn on the first open tile past the zone. Running at it, or walking 10 ft up to it, jumps it when it is no wider than the hero's Strength score in feet (half without a run-up). Characters keep off it; fliers cross it in fights ([Maps › Climbing, jumping and falling](03-maps.md#climbing-jumping-and-falling)). |
| **Trap** | A hidden trap of the SRD (since 0.32): a pressure plate, a pit's cover, a tripwire. **Preset** fills the fields from the SRD 5.2.1's sample traps (collapsing roof, falling net, fire-casting statue, hidden pit, poisoned darts, poisoned needle, rolling stone, spiked pit) as written for levels 1-4; *Scales with the hero's level* makes it spring by the SRD's table for higher levels; change anything after. **Found by** Perception or Investigation against its **DC** (0 = it can't be found): the hero notices it within 2 tiles by their passive score, or by a *Search*. **Disarm** DC: DEX with Thieves' Tools, E standing in or beside the found trap (0 = it can't be disarmed, 1 = made safe without a check once found). When it springs: an **Attack** roll against the hero's armor class (0 = none) or a **Saving throw**, the **damage** and its type (half on a successful save when *half on a success* is ticked), rolled *times* over (the darts' `1d3`), **Then (after a hit) a save** with its own damage (the darts' poison), a **condition**, a **Fall** (1d6 per 10 ft, prone when it hurt) and the **Text** shown. **Armed again** after hours, or *again* at the next turn until it sprang so many times in all (0 = no limit), or it is sprung for good. Walking in springs an armed trap, found or not; companions and other characters don't, and nothing springs in a fight. Its triggers also react to *Trap sprung* and *Trap disarmed* ([Gameplay › Traps](09-gameplay.md#traps)). |
| **Ambience** | A looping sound heard here: full **volume** inside the zone, fading to nothing **fades over** that many tiles around it (0 = only inside). Birds over a meadow (a zone over the whole map), a river along its banks, a tavern's murmur over the room. Zones with the same sound play it once, at the loudest; different sounds mix, and they fade in and out as the player walks. Players set their loudness with *Options › Sound › Ambience volume* ([Art and sound › Soundscapes](10-art-and-sound.md#soundscapes-and-footsteps)). |
| **World exit** | Opens the travel screen of a **world map** (since 0.38) when the player walks in, with the party at its **place** there (the road out of the village, a harbour's pier). Leaving the screen without travelling puts the player beside the zone ([Gameplay › World maps and travel](09-gameplay.md#world-maps-and-travel)). |

*Zone areas* in the map's bar shows or hides zones on the map.

## Map transitions

There are four ways to connect maps:

**Map transition zones** are the easiest: a two-way exit, e.g. where a road leaves the map.

1. Choose **Zones** (Z) and the kind **Transition**.
2. Drag over the exit on this map. The map's bar says that it waits for its other side.
3. Open the other map and drag the other end there (where the road arrives): its **Zones** tool is
   ready, with *Transition* picked (since 0.36.2).

The two are linked: each leads to the other. Entering one moves the player one tile inside the
other end (away from the map edge, so they don't bounce back). **Link…** in a transition's Inspector
starts the same for one that exists. The **World view** draws every way between maps (a world exit as
a way for each route of its travel screen, and one to the battle map of a route that meets monsters) and shows the ones that lead nowhere in red. Drag a card to move it: one let go on another is pushed to the nearest
free place. Click a way to see which it is; double-click it to open its map at its zone.

**Portals** are one-way: they send the player to a named spawn point. Doors into buildings are
usually a portal outside and a portal inside, each leading to a spawn point next to the other.

**Edge transitions** (the map's settings, nothing selected: *Beyond the edges*): link a whole edge (north, south, east, west)
to another map. Walking off that edge moves the player onto the other map, keeping their position
along the edge plus an optional offset. Good for open worlds made of map pieces.

**World exits** lead to a **world map** instead: the travel screen, where the party picks a place
and travels the route there, its time passing on the clock (a *World exit* zone above, [Gameplay ›
World maps and travel](09-gameplay.md#world-maps-and-travel)). A place may be reached only this way.

## Enemy spawners

A **Spawner** zone keeps a group of characters alive: choose the character, how many, and the
respawn mode:

| Respawn | Behaviour |
|---|---|
| **Never** | Defeated characters stay dead, also in save games. |
| **Every time the map is entered** | The group is complete again whenever the player comes back. |
| **After time** | Each defeated character returns *Minutes* later by the game's clock (60 = an hour of game time), however that time passes: walking around, sleeping, resting, travelling, a fight's rounds. A paused game doesn't count. |

Characters appear on random walkable tiles inside the zone, never right next to the player, and
never while a fight is running on the map: who is due comes back once the fight is over. Waiting
returns are not saved: a saved game loaded, or the map entered again, has the group complete. Their
*Defeated* triggers come from the character's definition. A spawner can have its own **loot table**
(*Loot of spawned characters*), which every character it spawns uses instead of its own.

The *Spawners on / off* action and the scripts `disable_spawners(map)` / `enable_spawners(map)` switch
spawners off and on (saved); a switched-off spawner's characters vanish. Characters placed directly
on a map (not by a spawner) stay dead once defeated.

## Encounters

An **Encounter** zone spawns a group of monsters when the map is entered, on random walkable tiles
inside it (never right next to the player), and respawns them like a spawner (*Never*, *Each time
the map is entered*, *After time* in minutes of the game's clock). It lists **monsters** with counts and has a **difficulty**:

- **Fixed group:** the listed monsters, as many as listed (2 wolves and a giant rat).
- **Easy, Medium, Hard, Deadly:** the list is a pool, and the counts are at most how many of each.
  The group is picked within the party's **XP budget**: the most expensive monster that fits
  first, then others at random until nothing more fits (at least one, at most eight). The pick is
  the same for a map and zone every time.

The budget is the engine's own (not the SRD 5.2.1's *XP Budget per Character* table): every party member (the hero
and the companions on the map) at the hero's level L is worth the experience of one monster of
challenge **L/8** (easy), **L/4** (medium), **L/2** (hard) or **L** (deadly), from the SRD's
challenge → XP table:

| Hero's level | Easy | Medium | Hard | Deadly |
|---|---|---|---|---|
| 1 | 25 XP | 50 XP | 100 XP | 200 XP |
| 4 | 100 XP | 200 XP | 450 XP | 1,100 XP |
| 8 | 200 XP | 450 XP | 1,100 XP | 3,900 XP |

A companion doubles it, two triple it. A monster is worth its *Experience* (the SRD's XP for its
challenge, from its stat block); defeating it gives that XP to the hero. The SRD's monsters are in the
asset library ([Characters › Monsters](06-characters.md#monsters)): *New…* › Character › *as one of
the asset library* brings one into a project, then name it in the zone. An encounter's *Loot of spawned characters* works like a
spawner's. `status` prints `encounters=` (each zone with its difficulty, budget and group).

In the example every group of monsters is an encounter, so a lone level-1 hero meets few and a
party or a higher level more: a *Hard* one of wolves and giant rats waits in Whisperwood's north-east
corner under the mountain (*wolf_hollow*: up to two wolves and two rats, 150 XP at most: Moderate for a lone level 2 hero), the rat den (*rat_den*, Medium: two giant rats at level 1, three at level 2 and after) in the west and the goblin
camp (Medium: two goblin archers at most, and the poisoner who stands there) are Medium, and
the mine has Easy ones of giant rats and bats. The Wilds' fifty groups work the same way.

## Loot

Characters that can be defeated have a **loot table** (*Loot* in the character's form): each line is
an item, a drop chance in percent and an amount (min–max); every line rolls on its own. A placed
character can have its own (*Its own, instead of the definition's*), and a spawner can override it
for everything it spawns. What drops
lands on the ground where the character fell and stays there, also across map changes and in save
games, until picked up. Characters also drop what they wear and carry.

In the example, the rat den's giant rats drop coins and apples, goblin archers arrows and coins, and the forest's
goblin camp has its own richer table.
