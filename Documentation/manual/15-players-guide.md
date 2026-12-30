# 15. The player's guide

How a game made with R(ust)PG is played. Use it to write your game's own instructions, or point your
players here. The games are played with the mouse and the keyboard; controllers are not supported.

The world is seen isometrically: from the south-east and from above, the ground's squares as
diamonds. The movement keys follow the screen: up walks up the screen (the map's north-west), and
two keys together walk along the diamonds' edges.

## Keyboard and mouse

These are the default keys; players change them in *Options › Gameplay › Controls*.

| Key | Action |
|---|---|
| Arrows / WASD (Shift = run) | Move (up = up the screen) |
| E / Enter | Interact, talk, advance a dialog: what is in front, else someone (or a sign) with something to say right beside you, in front first (you turn to them); never through a wall or a closed door between you, however thin (over low things such as a counter or a fence) |
| X | Attack: starts a fight with an enemy in sight; outside fights a swing at a tree or a vein |
| T | Attack someone friendly: the one the pointer is on, else the one in front of you or right beside you. It always asks first |
| Left Ctrl / V | Sneak on / off (see below) |
| Q | Switch weapon (bare hands, then the weapons you own) |
| 1–8 | In a fight: the turn's actions on the bar |
| F | The action bar: Left / Right choose an entry, E opens it, Esc leaves |
| Space | End the turn (in a fight) |
| Space (hold) | Fast forward a cut-scene: the world runs eight times as fast, its lines show whole and go on by themselves after a moment (a choice still waits for you); the lower black bar says *Hold Space: fast forward* |
| C / I | The character window: character sheet and inventory |
| K / L | The character window's *Sheet* tab (your character sheet: scores, saving throws, skills, armor class, hit points, conditions, languages, features and traits; R there: short rest) and *Spells* tab (your spellbook: slots, prepare with P, cast with Enter; for casters: your class's table says how many spells you prepare, your subclass's always prepared ones come on top, and taking one off the list waits for what your class allows: any after a long rest for a cleric, druid or wizard, one after a long rest for a paladin or ranger, one at each level gained for a bard, sorcerer or warlock; a new hero chooses freely). Up / Down or the mouse wheel move through the features and the spells |
| Tab / Shift+Tab | Next / previous tab of the open window (*Previous tab* has Shift+Tab until you give it a key) |
| J | Journal: *Quests*, *Bestiary*, *Dialogs*, *People* (the villagers you made friends with, in hearts), *Rolls* (your last checks and dice rolls) |
| M | The map screen |
| N | Hide or show the minimap (the *Minimap* plugin's key, in games that have it) |
| O (hold) | Glance at the active quests and their goals (the *Quest glance* plugin's key, in games that have it) |
| B | Companion orders (your band) (with companions along; also the action bar's *Party*) |
| Z / R | Outside fights, with a party: *Walk alone: next* (walk the next member alone, then the hero) and *Walk as a party* (everyone follows again); see *Walking alone* below |
| Y | Outside fights: *Next formation* (two columns, wedge, single file, diamond, your two own ones); see *Formations* below |
| G | Outside fights: the *Formation window* (choose the formation, edit your own two); see *Formations* below |
| H | Hide or show the interface (speech bubbles go with it) |
| P | Photo mode (see below) |
| F5 / F9 | Quick save / quick load |
| Esc | Pause menu; closes windows; in a fight it takes back what you were aiming (a target or tile for an attack or spell) before it opens the menu |
| Left click | Walk to the tile, attack (start a fight with) the enemy under the cursor, advance a dialog |
| Right click | Walk to the character, item or prop under the cursor and interact with it; on open floor only walk there |
| Click / right-click a party row | The rows under your portrait (your own above your members'): a click walks that one alone (again: the whole party), a right click opens its window (yours: the character window); in a fight a click opens the window too |

A **coloured outline** around the thing under the pointer (since 0.42; a box before) means "this
does something": pale gold for what can be used, steel blue for something locked, red for a foe when
it is your turn in a fight. It follows the thing's shape, also when it is turned or partly hidden.
Outlined are characters, items on the
ground, and the props a click or E uses (a chest, a door, a bed or a seat, a sign, a lever, a tree
to chop, a farm plot, a trap you noticed, a market stall someone keeps, a fallen foe's corpse
that still holds something). Scenery and furniture
without a use (a table, a barrel) get no outline: the pointer shows the tile under it instead, and a
right-click there walks to that tile as on open ground (a right-click on open floor uses nothing the hero faces on arriving: not a pew or a door beside the tile). E in front of such a prop passes it by and
talks to whoever is near. The pointer finds what is drawn where it is, the thing in front first: a
sign standing before a house is found where its picture is, the house's door where the door is
drawn (the outline then shows its doorway, and a right-click, or a left one, walks in), and nothing
behind a house is found through its walls.

Characters behind a counter (one solid tile between, in a straight line) are talked to across it,
with E or a right-click. The pointer on the counter in front of someone with something to say (a
shopkeeper, an innkeeper) outlines them, and a right-click there walks to the counter's front and
talks to them across it, as E does from there. A right-click on a market stall talks to the merchant keeping it (inside,
behind or in front of it), always from the stall's front: the hero walks round to face them across
the counter. When nobody keeps the stall, it says so ("No one is tending the fish stall right
now.").

**Climbing, jumping and falling:** walk onto a ladder, rope or rough wall to climb it (up and
down only, slower); a rough wall needs an Athletics check, and when you find no hold, try again a
moment later. Walking into a pit or over a ledge is a fall (damage by its height, a moment prone).
Run at a narrow crack (Shift, or a few steps up to it) to jump it: you clear your Strength score
in feet, half from standing (a Thief of level 3 their Dexterity score, and climbs without a check). A **chasm** is never walked into: click its far side and, when it is
narrow enough, you are asked *Jump across* or *Stay* (arrows and Enter, or a click); the hero walks
the run-up and leaps. Pushed toward one, you may catch the edge; fallen into a shallow one, choose
*Climb out* (an Athletics check, again after a slip); in a fight it takes your move. After *Stay*,
a click or E down there asks again. A comrade above within 30 ft (9 m) with a rope in their bag lets it down: the check has
advantage (your own rope doesn't help you while you are the one down there; carry one in another member's bag).

**Formations:** your party walks behind its leader (you, unless you made a member lead) in a formation: two columns,
a wedge, a single file, a diamond or one of your own two. Y steps to the next one. The formation turns as the leader
turns; at doors and in corridors the members fall in behind the leader and spread out again where there is room. It
is only for walking: a fight begins where everyone stands. When a member leads, the keys and clicks move that member
and you follow in your slot.

**The formation window** (G, or *Formation...* in the orders menu, B; not in a fight): the row of buttons at the top
shows every formation as a little pattern of dots for your party (the leader's dot is the bright one, your own two carry
their numbers 1 and 2; point at one for its name); a click chooses it. Below is the grid your party stands on, the
front at the top (the arrow marks the way you walk), each member's portrait on its place, the leader in front. Your
own two formations are edited there: drag a portrait to another tile and its place moves; drop it on another portrait
and the two swap. Nobody may stand in front of the leader: such a move is refused. *Reset* gives an own formation its
first shape back. The predefined four can't be changed. Changes count at once and are saved with the game. Tab (or
the arrow keys) steps through the formations, Esc, G or the x closes the window; the game waits while it is open.

**Walking alone:** with members in your party, a click on a member's row under your portrait (or Z, which steps
through the members and then you) lets you walk that one alone, to scout ahead or open a door while the others wait
where they stand. Its row is lit; the keys and clicks move it, the camera follows it, and E and right-clicks are its:
it talks, opens doors, chests and corpses (what you take goes into its own bag, shown beside them), picks things up, springs the traps it
walks into and falls where it steps over an edge. It does everything you do out there, with its own things: it
climbs ladders and walls, jumps pits and chasms, sits down and lies down in a bed (a movement key gets it up), chops,
mines, plants and fishes with its own tools and seeds into its own bag, opens locks with its own key or thieves' tools
and rolls its own checks, carries its own torch and sees the dark with its own eyes. It also casts and uses things as
itself: the action bar's
*Cast*, *Class* and *Use* lists, and the *Sheet* and *Spells* tabs (K / L) are its own (its spells and slots, its
features, its bag). Click its row again (or R, or your own row and then R) and the whole party follows you again. Taking a map's exit brings everyone along and ends it; so does the walked one going
down. Sneak is still on or off for the whole party.

### In the windows

- **Character window**: arrows or a click select (on the character sheet the arrows move between
  the slots around the figure, right from the right column into the inventory); Enter, a
  double-click or a right-click uses or equips; drag items onto or off the equipment slots, or out of the window to
  drop them; Shift with Enter, U, a double-click or a right-click holds a
  **light weapon in the left hand** (a dagger, a shortsword, a handaxe; dragging it onto *Left
  hand* does too): one in each hand gives you the off-hand attack in fights; G drops the selected stack (Shift+G one item). A **backpack** in the *Backpack* slot
  gives you more inventory slots; to take it off, first make room for what lies in its slots.
  The row of small slots under the figure takes **rings, an amulet, a cloak, a belt, boots and
  gloves or bracers**. The **Ammo** slot under the left hand holds a whole stack of ammunition:
  bows, crossbows, slings and blowguns shoot it first when it is their kind (+1 Arrows into it to
  shoot them); without it they take plain ammunition of their kind from the bag. **T** attunes you to the selected magic item (an hour passes; at most three,
  not in a fight) or ends it; attuned items show a gold dot. **A companion's window** is this one opened for the
  companion, with your bag beside its own: the same keys and clicks, for its things (G drops at its feet, T attunes the
  companion), and **Make leader** lets that companion lead the party (since 0.44): outside fights
  the checks made for the party (talking someone round, picking a lock, searching) are then theirs. **Take the lead
  back** in the same window makes you the leader again; a leader who leaves, dies or falls hands the lead back to you.
  **Each companion carries for themselves** (since 0.44): under its bag the window shows what it carries against what
  it can (*Carried*, gold when over: it then drags along at 5 ft and falls behind; over twice it, it can't move).
  With two or more companions, the names above the right-hand panel show another companion's bag there instead of
  yours (click a name, or Tab through them): drag a stack over (or click one on the right) to hand it straight from one companion to the other.
  **Companions use their own things** (since 0.44, outside fights too): a double-click or Enter on an item of a companion's bag uses
  it as you would (a starter pack unpacks into its bag, a potion asks whom to heal, a scroll is read) or puts it on.
  Its sheet has a **back** slot for a backpack and an **Ammo** slot: its bag is as big as your inventory without a
  backpack, and grows with the one it wears (it stays on while its extra slots hold things).
  **Furniture** (in a home of yours) is placed in front of you when used; E at it later asks
  whether to use it or pick it up again.
- **Shop**: click *Buy* or *Sell* (or double-click a row, or Enter / E) to trade one, Shift for ten;
  Left / Right switch between the merchant's goods and your items. The **tabs** above each list
  filter it (*All*, *Weapons*, *Armor*, *Tools*, *Gear*, *Magic*, those it has things for): click
  one, Tab / Shift+Tab step through them, 1-6 pick one. Prices read in coins (`1 gp 5 sp`) and
  are paid from your purse. **Money** isn't carried as coins in your bag: it is a value on the
  character sheet (*Money* on the Character and the Sheet tab), and coins you pick up or are given
  go straight into it. The shop's bottom right shows it too. A party member walked alone (or leading) trades from its
  own bag with the party's purse: the right-hand list's title says whose (*Fenwick's items*); click the title to pass
  the trading to the next of the party near the merchant.
- **Who speaks**: a party member walked alone or leading talks for the party; when it answers a question, its name
  shows before the answers, and what the talk gives or takes goes into or out of its own bag.
- **Loot window**: click a stack to take it (right-click: one), click your own to store it; T takes
  everything; Tab switches side. A defeated foe's **corpse** opens it too (E, or a right-click on
  it): it holds the foe's loot and gear until you leave the map or a while of game time has
  passed; then what is left lies on the ground, for about a day (quest items stay).
- **Crafting window**: *Make* (or Enter / E) makes one, Shift up to ten.
- **Long texts scroll** (since 0.42): a description longer than its box (an item's in the character, companion,
  loot and shop windows and the crafting window's footer, a spell's on the *Spells* tab, a feature's on the *Sheet*,
  the level-up window's, the character creator's descriptions of species traits, class features, backgrounds, feats,
  spells and the store's items) shows a thin scroll bar at its right instead of being cut. Turn the mouse wheel with
  the pointer over the text, drag the bar's thumb (or click the bar), or press Page Up / Page Down (the details panel
  of the character window says so at its top right). Another selection starts at the top again.
- **Map screen**: arrows or dragging scroll; the wheel and + / − zoom; Space centres on you.
- **Travel screen** (a world map, opened by walking onto a road out of the land or by the story):
  the arrow keys or a click pick a place; E, *Travel* or a second click travels there (the clock
  moves on by the road's hours; with food and water on, meals come from your bag); Esc or the close
  button leaves without travelling. While travelling, E, Esc or a click skips to the arrival.
  Where there is more than walking (your horse or boat, a ship's passage, a horse for hire), the
  ways are listed under the place with their hours and cost: Tab or a click picks one; the fare is
  paid when you set out. Quick save and quick load work here too.
- **Journal**: Tab or Left / Right switch tabs; the *Dialogs* and *Rolls* tabs scroll with Up / Down,
  PgUp / PgDn, Home / End.
- **Level-up window** (opens by itself when a level brings choices or new features, for the hero and
  then each party member with a class, once no fight, dialog or cut-scene is going on): Up / Down
  select a row, Left / Right (or a click on a row's left or right half) change its choice, Enter /
  E goes to the next row and on *Done* confirms. The selected choice's rules text shows above the
  rows. With **multiclassing** (since 0.42) the first row is *Class*: the class your last level
  went to is chosen already; Left / Right give the level to another of your classes, or to a new
  one whose prerequisites you meet (13 in its primary ability and in your classes'), and the rows
  below change to that class's level. The sheet then shows each class with its level
  (*Fighter 3 / Wizard 2*) and the hit dice by their sides. Where a feat is chosen the first row picks it (its category, prerequisite and text show
  above the rows); *Ability Score Improvement* adds two rows of +1 (the same ability twice = +2).

## Checks and locks

Games made with R(ust)PG follow the SRD 5.2.1 rules: when something is uncertain (persuading a
merchant, reading old carvings, picking a lock), the game rolls a d20, adds your ability modifier
and, if you are proficient in the skill or tool, your proficiency bonus, and compares the total
with a difficulty (DC). A line at the top of the screen says how it went ("Persuasion: 14 vs DC 13
- success"), and the journal's *Rolls* tab keeps the last fifty. Your character sheet is the
*Sheet* tab (K): scores, saving throws and skills (a dot marks the ones you are proficient in),
armor class, hit points and hit dice, languages and proficiencies; Up / Down picks one of your
class's features, your race's traits and your feats and shows what it does. A human gets Heroic
Inspiration after every long rest; a race's or a feat's spells (Magic Initiate's, a tiefling's) are
in the action bar under *Class*, in fights and outside them, and on the *Spells* tab, a level 1 spell once a long rest
without a spell slot.

Your **hit points** are the red bar at the top left (`34 / 44`; temporary hit points after them, `+4`,
are lost first and end with a long rest); your **armor class** is beside your name above it (`AC 16`). Every level adds a d10's worth plus
your Constitution modifier (6 + CON in most games).

**Conditions** show as badges under your hit points (`PSN 9` = poisoned for 9 more seconds,
`PRN` prone, `EXH2` exhaustion level 2, `CTG` a magical contagion, `CUR` a curse) and on the sheet; characters carry theirs over their heads.
Poison and fear give disadvantage on your checks, prone makes you crawl, stunned and paralyzed hold
you still, blindness narrows what you see (in a fight on the blinded one's own turn); a saving throw can keep one off when it shows up.

**Resting**: press R on the sheet for a **short rest** when no enemy is near: spend hit
dice (each heals d10 + CON) and an hour passes, also for spells and conditions that last. Your companions rest with you: the window has a row for you and one
for each of them, with their hit points and hit dice; Enter or a click on a row spends one of that one's dice.
Sleeping in a bed is a **long rest** of 8 hours,
whatever the hour you lie down: full hit points and spell slots, all your hit dice back and one
level of exhaustion less, for you and every companion. Only one long rest a day counts: sleeping again sooner passes the hours
without them. The bed and *Make camp* tell you before how many hours are missing, and let you sleep anyway, take a short rest or leave it. Nobody heals just by waiting: after a fight, rest, use your hit dice,
drink a potion or let a healer work. A companion's poisoning, exhaustion and temporary hit points stay with it from map
to map and in saved games, as yours do.

**The action bar** at the bottom of the screen is how you do things outside fights: **Use** (potions,
food, scrolls), **Cast** (your spells), **Class** (Second Wind, Lay on Hands…), **Search** (look around for hidden things: a Perception
roll), **Rest** (a short rest,
or **Make camp** for a night's rest anywhere: you need a **bedroll** and no enemies near), **Sneak**
and **Party** (your companions' orders). Click an entry, or press F and choose with the
arrows. In a fight the bar becomes the turn's actions.

**What you carry** weighs: the sheet shows *Carried* (`42 / 240 lb`; your capacity is STR × 15;
in every language but English the game shows metric units, `21 / 120 kg`, and lengths in metres:
5 ft = 1.5 m).
Above the capacity you drag the load at a crawl, above twice it you can't move at all: drop
something. Some games are stricter (a heavy load slows you down sooner and makes you clumsy) and
some need **food and water**: eat a day's food and drink a day's water every day (*Food / water today*
on the sheet), or you grow exhausted. Each companion needs its own and eats from its own bag (Enter on a ration in its
window): give it provisions before a long road. A full waterskin is half a day of water; a well fills the empty
ones. Running fast makes you less watchful (passive Perception −5), and walking more than eight
hours between nights' sleep can tire you out.

**Seeing**: at night you notice less (Perception at disadvantage), and in a dark cave without a light
you see nothing at all: carry a torch. Elves and dwarves see in the dark. A companion who knows a
skill helps with your checks of it. One night's sleep a day refreshes you; a second right after
doesn't.

Crates, chests and doors can be **smashed**: Attack (X) next to one (a sturdy door shrugs off weak blows); in a fight choose *Attack*, then the crate. What is of wood or cloth can be set on fire, by a flask of alchemist's fire (X throws it) or a spell like *Fire Bolt*; E beside it puts the fire out, in a fight *Help*. When you point at a chest or door that is locked, its outline turns steel blue and *Locked* shows
above it. Press E on it (or click it) and a small menu offers what can work: *Use the* key, *Pick
the lock* (a Dexterity check with Thieves' Tools: you need **thieves' tools** in your bag), *Cast
Knock*, *Force it open* (a Strength check), each with its DC, and *Leave it*. Up / Down and Enter or
a click choose; Esc or a right-click leaves it. If a lock holds, give it ten minutes before you try
again.

**Traps**: dungeons hide pits, pressure plates and needles in locks. Coming within two tiles of
one, a sharp eye (Perception) or a clever mind (Investigation) may notice it: "You spot a trap."
and a red outline on the floor, or a red mark over a chest. Light helps; in the dark you see
nothing. *Search* looks around on purpose. Walk around a found trap, or stand next to it and press
E to disarm it with your **thieves' tools** (a Dexterity check: fail badly and it springs). A found
trapped chest is disarmed first; press E again to open it.

**Poisons**: use a vial of injury or contact poison (from the inventory or *Use* on the action
bar) to coat your piercing or slashing weapon, or your arrows; the next hit poisons the target. In
a fight that is your bonus action, so you can still attack in the same turn. Antitoxin gives you advantage on saving throws against poison for an
hour.

**Magical contagions**: a rat's bite or foul water can make you sick: some time later "You feel
sick". A contagion can keep rests from healing you, wear you out, blind you or shrink your health.
Most are fought off with saving throws after rests (or at dawn); otherwise find a healer (Brother
Ansel at the chapel) or a cleric's *Lesser Restoration*.

**What is around a monster**: in a fight, coloured ground around a creature is dangerous: red burns whoever is there when the creature's turn
ends, green sickens or frightens whoever starts a turn there, brown is slow to cross, gold gives its allies heart. Some monsters (mephits,
magmins, a balor) burst when they die and hurt everyone near. The page of a monster you have defeated names it under *Around it* (Journal ›
*Bestiary*).

**Curses**: a cursed magic item binds you once you attune to it (you can't end the attunement),
and other curses may follow you: a mummy's fist, a lamia's touch, a *Hex*. A curse shows as `CUR` among your conditions; *Remove Curse* or
*Greater Restoration* ends it with all it brought.

**Weapons and armor**: the item's line in the character window tells its dice and properties
(`1d8 (1d10) · Versatile`: more damage with the left hand free) or its armor class (`Heavy armor ·
AC 16 · STR 13`). Armor you aren't trained in makes you clumsy (disadvantage on Strength and
Dexterity rolls and attacks) and stops your spells; heavy armor without the Strength it needs
slows you. A caster needs a component pouch or a focus for spells with material components.

**Weapon mastery**: barbarians, fighters, paladins, rangers and rogues master some kinds of weapons
(the item's line names its mastery: `Mastery: Topple`). On the character sheet (K) press M, or click
*Weapon mastery (M)*, for the list: pick a kind to master it, pick a chosen one to give it up (after
a long rest: a barbarian or fighter one, the others any). Until you choose, the weapons you hold use
the free places. In a fight the log tells when a mastery acts: a maul's Topple knocks a foe prone, a
warhammer's Push drives it back, a dagger's Nick lets the left hand strike without the bonus action.

**Magic items**: the item's line tells its rarity, whether it needs attunement and its charges
(`Uncommon · 5/7 charges`). Worn magic items work while you wear them (and are attuned to them, when
they need it). Drink a potion with Use; use a wand outside a fight to cast its spell, or pick its
spell in the *Cast* window in a fight (it spends charges, not spell slots). Charges come back at
dawn.

## Fighting

![A fight against two wolves: the turn order at the top, the reachable tiles, the cursor on a wolf with the chance to hit, the action bar](../images/game-combat.webp)

A fight starts when an enemy notices you, or when you attack one (X, or a click on it). Everyone
near rolls **initiative**; the **turn order** bar at the top shows who acts when, with everyone's
hit points (green: your side, red: your enemies). Then everyone acts **in turns**, on the tiles of
the map (a tile is 5 feet, 1.5 m). Take your time: while you fight, the world's clock stands still, and
each round moves it on by six seconds (people elsewhere in the village, timers, the time of day).
Outside fights too the world waits while a window is open: no clock and no countdown runs while you look into the bag or the map.

**Your turn** (and each companion's, unless you handed it to the AI; a gold ring on the ground, seen in the dark too, marks whose turn it is):

- **Move** up to your speed (30 ft = 9 m = 6 tiles; the blue tiles show where you reach, the green ones where a jump takes you; they show in the dark too): move the
  **cursor** with the arrows (or point with the mouse) and press E / Enter (or click). The line
  shows the way. Walking away from an enemy next to you lets it strike at you (an **opportunity
  attack**), even a single step, unless you *Disengage* first; stepping around it (staying next to
  it) is safe. Tiles that would provoke it are tinted red, and so is the line.
- **Attack**: E / Enter (or a click) on an enemy attacks it, walking next to it first when it isn't
  in reach. The box at the cursor shows its hit points and armor class, your **chance to hit** and
  its **cover**.
- **Friends** are safe from you unless you choose otherwise: an attack aimed at one, or a spell whose area lies over one, asks
  first, and *Leave it* is chosen already. Say yes and they are your enemies for a day: villagers run and are gone for some hours,
  guards fight, and a quest whose giver dies is cancelled ([Gameplay ›
  Attacking someone friendly](09-gameplay.md#attacking-someone-friendly)).
- **The action bar** at the bottom: 1–8 or a click picks an action, Tab / Shift+Tab select one and
  X uses the selected one. One **action** a turn: *Attack* (with a spear, dagger or javelin it asks
  **Strike** or **Throw**; a thrown weapon lands next to the target and you fight bare-handed until
  you walk onto it again or draw another one: C opens the character window in a fight; one weapon
  change or door a turn is free, the next takes your action, a shield takes the action, armor can't be changed), *Cast* (a window lists the spells you can cast now,
  each slot level a row; ↑/↓ or the mouse choose, E / Enter takes it, Esc closes; the line above
  the bar then tells the slot, the area and the save; an area spell is drawn on the tiles under the
  cursor), *Class* (a window with your class's actions: *Rage*, *Second Wind*, *Action Surge*,
  *Flurry of Blows*, *Lay on Hands*, *Channel Divinity*, *Wild Shape*…, those you can't use now greyed; E / Enter or a click then uses
  it on you or on whoever the cursor is on; one that goes somewhere, as *Misty Step* from your species or a feat,
  asks for the tile: move the cursor there and press E), *Dash* (move twice as far), *Disengage* (leave without opportunity attacks),
  *Dodge* (attacks against you get disadvantage until your next turn), *Help* (a companion's next
  attack against an enemy next to you gets advantage; on a fallen companion next to you it is first
  aid: your healer's kit or a Medicine check makes them stable), *Hide* (a Stealth check: hidden enemies can't
  find you to attack), *Ready* (a window: strike the first enemy that comes within reach, or hold a
  spell for the first enemy that comes within its range; the spell's slot is spent now), *Search* (find hidden
  enemies), *Grapple* and *Shove* (wrestle an enemy next to you, at most one size larger: grappled
  can't move and is dragged along when you walk, at half speed; *Grapple* on it again lets go;
  shoved is knocked down or pushed away). When a monster's bite or tentacle holds you, *Grapple* turns into
  **Escape** (Athletics or Acrobatics against its escape DC). Using an item from the inventory takes the action too, drinking a potion only the bonus action;
  you can give a potion to a companion right next to you (a fallen one gets back up). Items on
  the ground (loot, a thrown spear): right-click them, or E with the cursor on them, to pick them up
  (free; you walk up first when they lie farther away), or walk over them.
  **Doors**: E, a click or a right-click on a shut door opens it, a right-click on an open one shuts it (you walk up first; one a turn is
  free, a weapon drawn counts too, the next takes your action). A locked one opens with its key in your bag, for your action; without it, it stays shut in a
  fight. One someone stands in stays open. Goblins and werewolves open doors, wolves and other wild animals don't, nor does one that travels with you.
  One **bonus action**: *Off-hand* attacks with the weapon in your left hand after you attacked
  (both weapons must be light; its damage has no ability modifier unless you know the fighting
  style *Two-Weapon Fighting*; a dagger or a handaxe can also be thrown with it), and the class
  actions that are bonus actions. A rogue of level 3 takes *Steady Aim* before moving (advantage on the next attack, no
  movement this turn), and a Thief picks a lock, disarms a trap or uses an item with it (*Fast Hands*). A **smite spell** you know or prepared (*Divine Smite*, *Shining Smite*) is
  cast right after a melee hit: the Reaction window offers each once (a paladin's *Divine Smite (no slot)*
  once a long rest, else with a slot) or *Pass*. A spell that lasts and
  can be used again (*Spiritual Weapon*, *Flaming Sphere*, *Vampiric Touch*…) has a row *again* in
  the Cast window: it costs no slot. The
  line above the bar shows the movement left and whether the action, the bonus action and your
  **reaction** (an opportunity attack) are still free.
- **End the turn** with Space or *End turn*. A right-click cancels an aimed action.

The **fight log** at the bottom left tells every roll (`Alex > Goblin: d20 (14) +5 = 19 vs AC 15:
hit`); the journal's *Rolls* tab keeps them. A natural 20 is a **critical hit** (the damage dice
twice).

**Your party:** when a fight starts, every party member on the map takes part, however far away it stands
(also one you told to stay): it walks towards the fight on its turn. You play every party member's turn as you play the hero's. On a member's turn the
camera goes to it, its row under your portrait lights up and the line above the action bar starts
with its name; you see the enemies as it sees them. Its items are its own: C / I (or a click on its
row) opens its gear and bag, and a double-click or Enter uses an item (a potion is its bonus action; who else stands next to it can have it instead: you are asked whom to heal).
After the fight the camera comes back to the hero. A member's reactions ask you as the hero's do (the
Reaction window names it), its bow shoots its own arrows, its race's actions (a dragonborn's breath) are
in its Class window, and a druid member takes a beast's shape with its own Wild Shape. Summoned creatures fight on their own, and so do
enemies: casters cast, archers step back, goblins hide, and a bandit may shove you down for its friends.

**Seeing:** the screen shows what the one whose turn it is sees: an elf's or a dwarf's darkvision brightens the cave on their turn, and a blinded one's
turn is dark, the others' aren't. Enemies you can't see (in darkness without darkvision, deep in fog, invisible) are
drawn faded with a "?" over them: your attacks at them have disadvantage, theirs at you advantage.
*Hide* needs a bush, dim light, darkness or good cover.

**Kill or knock out?** When your melee hit would drop an enemy to 0 hit points, a window asks:
*Kill*, or *Knock out* (it lies unconscious and stays alive; you still get its experience and
loot; after an hour it comes to, on 1 hit point). ↑/↓ and E / Enter or a click choose; the window waits for your answer.
A kill is remembered: your standing with the dead one's faction falls a little, and more when one of its friends sees who did it.
Knocking out costs you nothing.

**At 0 hit points** you fall unconscious and roll a **death saving throw** at the start of each of
your turns: 10 or more is a success. Three successes and you are stable, three failures and you
die; a 20 gets you back up. A companion's healing gets you up too, first aid (*Help*) makes you
stable. A hit that leaves as much damage as your hit point maximum after you drop to 0 kills you at
once (massive damage). If nobody of your side is left
standing, the fight is lost. When the fight is won, those still down get up. **Outside a fight**
the same holds: a trap, a fall, a poison or a burn that drops you to 0 hit points doesn't end the game at once; you
roll your death saves where you lie, one a round, while you lead a companion to help: next to you it gives first aid by
itself, its potion or healing spell gets you up. Three successes and you come to after a few hours, three failures and the
game is over.

**A companion who dies** (three failed death saves, or massive damage) is dead: it leaves the party and its body
lies where it fell. Open it as any corpse (E or a right-click) to take its things; click the body's own slot to
carry the body (it goes into your bag and weighs what the character weighs; hand it to another companion in their
window). Drop it from a bag to lay it down again, anywhere. A body left lying decays when you leave the map or after a
while, and the things it held fall to the ground. *Revivify* (within a minute of play) and *Raise Dead* (within ten
days) bring the companion back, cast at its body (in a fight at its square; outside fights stand next to it or carry
it); *True Resurrection* needs no body: it asks whom to bring back. Back, the companion joins you again if the party
has room.

**Jumping and getting away:** outside fights, run (Shift) or walk two tiles straight at a pit or a
crack and you leap it, clearing your Strength score in feet; clicking (left or right) on the far
side does the same when there is no way round. In a fight you can leap a pit or a crack as part of
your move: walk two tiles straight at it, and you clear your Strength score in feet (half from
standing). The green tiles past it are those a jump reaches: click one, and the run-up is walked for you; from right at the
edge of a wide one there may be too little movement for it: start farther back, or Dash (over a chasm you are asked *Jump across* first). A fight
also ends when you get 15 tiles away from every foe, or when none of them can reach you any more
(they can't walk round or jump the gap, fly or shoot: a strong one takes a run-up and comes after you).

You can't save during a fight; the game autosaves when it is over.

**Sneak**: Left Ctrl or V switches sneaking on and off; *Sneaking*
shows under your HP bar. You walk at half speed and quietly and roll Stealth once: enemies in sight
of you (less far in the dark: at night, in dark places, away from torches and lamps; your own
lantern or light spell gives you away) notice you only when their passive Perception reaches your
roll. One you bump into notices you anyway. E beside someone who means no harm asks whether you talk to them or pick their
  pocket ([Picking pockets](09-gameplay.md#picking-pockets)); one who catches your hand is on guard, and who was fond of you is
  less so. Attack while sneaking: enemies whose passive Perception
is below your party's Stealth are **surprised** and roll their initiative with disadvantage, and if none noticed you,
your first attack has advantage. A shot or a combat spell from where enemies haven't noticed you
(far away, in the dark, around a corner) surprises them too. Starting a fight by an attack, a shot
or a spell (*Cast* in the action bar or the Spells tab), your move waits for your first turn,
already aimed at that enemy. Monsters you can't see can surprise you too.

**Hints name your keys.** The help lines at the bottom of windows and menus (drawn a little
smaller, or in two lines, when a long translation doesn't fit the window) name the keys you play
with, the ones you chose in *Options › Gameplay › Controls* included.

## Menus

- **Character creator** (after *New game*, when the game has one), step by step: Up / Down
  choose a row, Left / Right change it, Enter goes on, Esc goes back a step.
  1. *Who*: type a name, then your race (its size, speed and traits show under the picture), sex, body (when the race offers more than one: the starter library's races offer three builds per sex, slim, strong and heavy; a look only, no ability follows from it), hair style and beard (when the game offers some) and colours (skin, hair, clothing…).
  2. *Class*: your class, its skills and level 1's choices (a fighting style, a domain…).
  3. *Background and ability scores* (one step: your background raises your scores): your
     background, then your scores (the standard array placed for your class, point buy with 27
     points, or 4d6 rolls; Left / Right swap or raise a score), each with your background's
     increase beside it, the total and its modifier. The *Increase* row (Left / Right) or a click
     on a *+2* / *+1* / *+0* moves the increase: +2 and +1, or +1 to each of the background's three
     abilities, never above 20. On the right its equipment or 50 GP, your two languages beside
     Common, what your race lets you choose (a lineage, a size, a skill…) and a rogue's expertise.
  4. *Feats*: your background's Origin feat (and a human's second one) with its choices: Magic
     Initiate's two cantrips, its level 1 spell and the ability you cast them with, Skilled's three
     skills or tools.
  5. *Spells* (casters): pick your cantrips and spells (a wizard's spellbook) with Enter or a click.
  6. *Alignment and god* (when the game asks): your alignment (Lawful good to Chaotic evil, Neutral at
     first) and the god you worship, or none; the god's holy symbol, title, alignment, domains and
     story show beside them. A cleric (or another class the game names) must choose a god before
     going on; nothing in the rules follows from either, but the people of the world may notice.
     Both show on your character sheet (K), the alignment after your race, the god beside your level.
  7. *Starting equipment*: your class's starting equipment is already chosen; start with it, or
     swap parts of it (Left / − puts one back and frees its price, Right / Enter / + buys one; the
     tabs, Tab or 1-6 filter the list); what you don't spend stays in your purse. Enter on *Start adventure*
     starts the game.
- **Your party** (after the character creator, when the game offers it): the arrow keys or the mouse choose a card,
  Enter or a click takes that character into your party or leaves it out again; up to the party's size, you
  included, or nobody. *Create a member* (when the game lets you) runs the creator again for a companion of your own,
  with every step yours has: its alignment and god, its spells, and its own starting store, whose purchases go into
  its bag (what it doesn't spend goes into your purse). Esc on its first step returns without one; *Remove* takes one
  off again. *Begin* starts the game with the party (they join quietly), *Back* or Esc returns to the creator. Characters you didn't take stay in the world and can be asked later; a
  companion who leaves waits somewhere, and talking to one asks whether it joins again.
- **Title screen**: *New game*, *Continue* (the latest save), *Load game*, *Options*, *Achievements*
  (if the game has them), *Exit*. A game may order them differently, leave some out, add a
  *Credits* page (Up / Down or the wheel scroll it) and entries of its own.
- **Pause menu** (Esc): *Resume*, *Photo mode*, *Save game* (a new save, its name typed over the one offered, or overwrite one), *Load game* (every
  save with a small picture of the world, the map, the play time and its age; Del deletes), *Options*,
  *Save and quit*, *Quit* (after a confirmation); here too a game may change the entries. The questions before
  something is lost (*Overwrite*, *Delete*, *Quit*) start on *No* or *Cancel*.
- Closing the window while playing asks *Save and exit*, *Exit without saving* or *Cancel*.

## Options

The Options page has four tabs: Tab moves to the next one, a click picks one. *Reset tab to defaults* at the bottom of each tab resets only that tab's options.

| Tab | Option | Choices |
|---|---|---|
| Graphics | Fullscreen | On / off |
| | View size | *Closer*, *Normal* or *Wider*: how much of the world the view shows (a quarter larger, or a fifth smaller, than normal). The view itself follows the window's size: a tile is 96 × 48 pixels in a window 720 pixels high and 144 × 72 at 1080; from 1440 on a taller window shows more of the world (up to half again as much at 2160), and a wide window shows more at its sides |
| | Interface size | How large the windows, menus, the dialog box and the HUD are drawn, apart from the world (since 0.37): *Auto* (the default) follows the window, 100 % in a window of 1280 × 720, 150 % at 1920 × 1080, 300 % at 3840 × 2160, down to 60 % in a small window; or 75 % to 400 % chosen. A size too large for the window is drawn at the largest that keeps every window on screen, shown in brackets beside it |
| | Shadows | On / off: the sun's and the moon's shadows on everything, or soft dark patches under what stands. On with a graphics card; off on a software renderer, where they cost much |
| | Smoothing | On / off: smooth edges (4x multisampling). On with a graphics card, off on a software renderer (as *Shadows*) |
| | Water reflections | On / off (since 0.41): what stands at the water (houses, trees, piles, people) mirrored in it, broken by its ripples. Off, the water still mirrors the sky. On with a graphics card, off on a software renderer (as *Shadows*) |
| | Texture detail | *Automatic* (the default), *Full*, *Half* or *Quarter* (since 0.42): how fine the pictures of the ground, the 3D models and the painted pictures standing on the map (trees, bushes, rugs) are kept on the graphics card. *Automatic* keeps only what the window and the *View size* can show (never less than one texel a screen pixel, so it looks as *Full*) and saves a few hundred MB of the card's memory in a small window; a larger window, *Closer* or photo mode's zoom take finer pictures at once, a smaller view coarser ones a couple of seconds later or at the next map change. *Full* keeps every picture whole; *Half* and *Quarter* leave out at least one or two levels, each half the size of the one before (never less than one texel a world pixel): softer, for cards with little memory. The dialog's portrait, the character creator's and the character window's figure are always drawn at full detail; the interface's pictures, fonts and icons are never reduced |
| | Shake & flash | The screen shake and red flash when hurt, shakes from explosions, and the short pause when a blow lands |
| | Show FPS | On / off |
| Sound | Master, Music, Effects, Ambience volume | In 10 % steps (ambience = the rain and the sounds of places: birds, rivers, a tavern's murmur) |
| Gameplay | Text speed | Slow, Normal, Fast, Instant |
| | Damage numbers | On / off: the numbers that rise from hits |
| | Quest markers | On / off: markers over quest targets, arrows at the screen's edge and pins on the map |
| | Reactions | *Ask*: a fight pauses and asks when the hero or a party member can react (*Shield*, *Hellish Rebuke*, *Uncanny Dodge*…); *Auto*: the game decides by rule for the whole party |
| | Heroic Inspiration | *Auto*: a Heroic Inspiration the hero holds rerolls their first failed d20 test by itself; *Keep it*: it waits until you arm it (in a fight the class window's row *Heroic Inspiration*, outside one the action bar's *Class* list) ([Gameplay › Heroic Inspiration](09-gameplay.md#heroic-inspiration)) |
| | Language | The game's languages |
| | Controls… | Every action with its keys: Enter, then a key, adds one (up to three per action); Del clears; *Reset to defaults*. Below them the game's plugins' keys under each plugin's name (the minimap's N): Enter, then a key (Ctrl, Shift or Alt may be held with it: *Alt+Q*), sets it; Del clears it. A key used twice where both count shows orange, and the line under the list says what else it does (*N is also Minimap (show / hide)*) |
| Accessibility | Text size, Captions, High contrast, Hold to repeat | **Text size** *Normal* / *Large* / *Larger* (125 %, 150 %: dialogs and choices, messages, speech bubbles, captions, the item details); **Captions** (what sounds and music are heard, written at the bottom left with `<` / `>` for the side a sound came from; at the top right while a window is open); **High contrast** (black panels with bright borders, plain white text, outlined damage numbers); **Hold to repeat** (holding Attack keeps attacking at the weapon's speed, holding E, or the right mouse button on a tree or a rock, keeps chopping or mining) |

Options are saved per game and kept between sessions and save games: in `~/.config/rustpg/<game>/settings.ron` on Linux, `%APPDATA%\rustpg\<game>` on Windows, `~/Library/Application Support/rustpg/<game>` on macOS. Achievements are kept there too, not in save games.

## Photo mode

P, or *Photo mode* in the pause menu, stops the world (characters, weather, the clock) and hides
the interface; the camera is yours. A bar at the bottom names the controls (it isn't in the
pictures):

| Keys | |
|---|---|
| Arrows / WASD (Shift: faster), drag with the mouse | Move the camera over the map |
| Wheel, + / − | Zoom (0.5× to 3×) |
| [ / ] | Another hour's light (only for the pictures: the clock is back when you leave) |
| H | Hide yourself |
| E / Enter / Space | Take a picture |
| Esc / P | Leave photo mode |

Pictures are PNG files at the window's size, named after the game and the moment
(`Emberbrook-2026-11-15_10-05-18.png`), in your Pictures folder: `~/Pictures/<game name>` on
Linux (or wherever `XDG_PICTURES_DIR` points, e.g. `~/Bilder`), `Pictures\<game name>` on Windows,
`~/Pictures/<game name>` on macOS; when that can't be written, a `photos` folder next to the save
games.

## Where saves are kept

| System | Save games |
|---|---|
| Linux | `~/.local/share/<game-name>/saves` (Flatpak: `~/.var/app/<app id>/data/<game-name>/saves`) |
| Windows | `%APPDATA%\<game-name>\saves` |
| macOS | `~/Library/Application Support/<game-name>/saves` |

(A game played in the editor saves in the editor's own folder for that project: [The
editor › Play-testing](02-the-editor.md#play-testing).)

### When something goes wrong: the log

The game writes what it finds wrong into the file `log.txt` in that folder, also when it stops with an error: the first lines say the
game, its version and your graphics card, then each message with the time you had played and the place. Each start begins the file
anew, so copy it before you start again, and send it along when you report a problem to the game's maker. (It may name
folders of your computer.) A game that writes no log: chapter 17, `RUSTPG_LOG`. *(Since 0.45.)*
