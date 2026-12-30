# 5. Definitions

Every kind of thing in your game is a **definition**: an item, a prop, a character, a sound, a
quest… A map places copies of them; the definition says what they are. They are listed in the
**Project browser** by what they are (*Objects*, *Characters*, *Items*, *Rules*, *Story*, *Art &
sound*, and under *World* the materials, scatter sets, building styles and structures), and each opens in a tab of
its own. Within a kind your folders come first, as a **tree** (`Village/People` inside `Village`);
a kind with more than fit on a screen is grouped by what they are too (items by category,
characters by creature type). The one in front is marked there, and one just made is shown: its
group opened, scrolled to.

**Folders by dragging**: drag a definition from the list onto a folder to put it in, or onto its
kind's head (*Items (224)*) to take it out of its folder; drag a folder by its head onto another
folder to move it there with everything in it and the folders inside it (onto the kind's head: to
the top). A folder is yours across kinds: moving `Village/People` moves the characters, items and
props in it alike. Each drop is one step of the history; folders are kept in `editor/meta.ron`.

![A definition's tab: the villager's character form](../images/editor-character.webp)

## Working with definitions

A definition's tab has a **header**: its picture, name, kind and id, and the buttons **Rename…**
(a window: its name, and under *More* its id, which changes everywhere: maps, also those not open,
events, other definitions, the settings and the scripts, only the exact arguments of script
functions; changed script files keep a `.rhai.bak` backup), **Duplicate…**, **Delete…** (one that
nothing uses goes at once, and the toast's *Undo* brings it back; for one that is used a window
lists every place that uses it, each a link, with **Delete anyway**, one step of the history after
which those places show up in the project check, and **Cancel**; a kind's table deletes those
chosen only where nothing uses them), **Share…** (as a pack,
[The asset library](11-asset-library.md)), **Send to library**, **Find usages** and, where
Meshy can draw it, **Generate art…** ([Art and sound](10-art-and-sound.md#generate-art-with-meshy)); then the
creator's own order: **Favourite**, a **Folder**, **Tags** (*+ Tag*) and **Notes**, kept in the
project for you (the game never reads them). After a project check, what is wrong with it is said
there too. **Used by** lists every place that names it, each a link.

Under the header, some kinds have a **workshop**: a prop's stage, a character's figure, a 3D
model's animations, an item in the hero's hand, an animation played, a sound, a texture cut into
frames, a cut-scene's timeline, a visual script's canvas ([Art and sound](10-art-and-sound.md),
[Characters](06-characters.md)). Then the **form**:

- Its fields come in **sections** that fold; every field has a label, and its help on hover
  (**F1** with the pointer on the label, or *About this field* in the label's menu, opens it in the
  Help tab). *Show all fields* adds the ones for advanced use.
- A field the file leaves out shows its **default, dimmed**, so what was set stands out; *Back to
  the default* in a label's menu (right-click) sets it back.
- A field that names another definition is a **picker**: what it names (in red when it doesn't
  exist), a searchable list with pictures, *none*, **+ New…** (makes one and comes back) and
  **Open**. **From library…** at the top of its list shows what the asset library has of that kind
  that the project hasn't, with their pictures (what is typed into its search finds them too, after the project's own):
  the one picked comes into the project with what it needs (its pictures, sounds, models, script
  functions) in the same step as the field's change, so one undo takes both back. **Last used**
  (since 0.36) at the top of the list, while nothing is typed into its search, has the few of that
  kind picked last in this project (newest first; the editor remembers them per project with its
  own settings), so the usual ones needn't be searched for.
- A field that names a file has **Browse…**; a flag, a variable, a script function or a faction is
  typed, or picked from the ones the project already uses: **Pick from N** beside it lists them. A field that names a **state of the prop in
  question** (a container's state when opened, what gathering leaves, a lock's state when
  unlocked; a recipe's station's state) is a choice among that prop's own states. Where a field
  takes **a kind of tool** some item is (a recipe's tools, gathering) or **a piece style** some 3D
  model piece has (an item's *Shown as*), it is a choice among the ones the project has; the item's
  own *Tool* and the piece's own *Style* are typed, as they make the names up. A look's pieces
  offer the styles beside the pieces.
- **Numbers show their unit** in the field (`32 px`, `30 ft`, `0.35 s`, `1.20 tiles`, `8 slots`,
  `12 DC`, `50 %`) and keep to their range (an hour 0 to 24, an ability score 1 to 30, a chance 0 to
  100 %); the manual's [Field reference](21-field-reference.md) lists every field with its unit.
- After a **project check**, a field something is wrong with is marked: its label in red (an error)
  or yellow (a warning) and the problem's sentence under it, with the Problems list's fixes where it
  has them (*Create it*, *Take it from the library* for a definition that doesn't exist). A problem
  inside a group that is folded is said under the group.
- Lists have *+ Add*, *Remove* and a menu to move or copy an entry; a list of events is an
  [event sheet](07-events.md). An empty list that is folded (*Items none*: a shop's stock, a loot
  table, a container's contents) has its **+ Add** on its row (since 0.36.2), as a missing group's
  is (*Shop none + Add*), and an entry just added opens with its fields, so the first thing a new
  list holds is one click away. A new loot line starts at a chance of 100 %.
- Two parts have an editor of their own: a **stat block** (a character's SRD numbers: the **SRD
  template** it starts from, picked from the SRD's NPCs with what each fills in on hover, the
  template's numbers then changed freely; the six **abilities** in a row with their modifiers;
  armor class, hit points, speed, darkvision, attacks per action, experience, hit dice, challenge
  and senses together; **attacks**, **actions with a saving throw** and **traits** as cards with a
  line on each, *Edit* opening its fields, *+ Add* and *x*; the rest under *More of the stat
  block*) and a class's **levels** (a table of levels 1 to 20: the **features** gained at each,
  ticked from the class's features; a column per number the class has at its levels: its own
  (rages, sneak attack dice, focus points), then *Cantrips*, *Prepared spells* and the spell slots
  *Slots 1* to *Slots 9*; *Add levels up to 20*, *+ Add a number* for a new column).
- Every change is a step of the one history (Ctrl+Z), and is written with *Save all* (Ctrl+S).
  What is typed but isn't valid yet stays in the form with the reason, until it is.

**New ones**: **Ctrl+N**, *+ New* beside a kind in the Project browser, or *+ New…* in a picker,
opens **New…**: the kinds as the browser groups them, each with a sentence on what it is; a name
(the id is made from it); and how it starts: *blank*, *as a copy* of another (picked from a list
with pictures), *as one of the asset library* (picked from a list with the library's pictures, as
the Library tab shows them; it comes with what it needs: pictures, sounds, models, script
functions), *from a file* (a `.glb` model, a `.png` picture, a sound, a font), or
**drawn by Meshy** for an item (its inventory icon), a character or a 3D model (a figure with its
animations), a texture (a painted picture) or a prop (made blank first, then its 3D model):
the [Generate art](10-art-and-sound.md#generate-art-with-meshy) page opens set up for it with the
name as its description. Nothing is drawn or spent until you start the job there.

**Find a setting** (the search at the top of every page of the game's settings, and the command
`settings.find`) also finds the **fields of every definition's form** by their label, their help
or their section (*stack size*, *weapon damage type*, *prop hitbox*): picked, it opens the
definition of that kind in front (or one open, else the kind's first), opens the groups on the way
and marks the field for a moment.

### A kind's tab

*Show all* beside a kind in the Project browser opens **everything of that kind** in a tab: **cards**
with pictures, a **list**, or a **table**. A filter (name, id, tag, folder), its **categories**
(items by the SRD's categories: weapons, armor, ammunition, gear, tools, magic items, *Other*; props
by what they do; characters by creature type; spells by level…), *Favourites*, tags to filter by,
**with problems** (after a project check), **unused** (textures, models, sounds, materials and
fonts nothing names; items, props and characters that no map places and nothing names: no
definition, setting, map event or script mentions them; money and the player's character are used
by the game itself) and **From pack** (only what came from one pack of the
[asset library](11-asset-library.md), as `editor/meta.ron` remembers it). **Ctrl+click** chooses
several cards (a box per row in the list), **Shift+click** all of them from the one clicked before
(in the order shown; in the table as it is sorted): the chosen are tagged, moved to a folder, made
favourites or deleted together.

### The table view

![Items in the table view, sorted by cost](../images/editor-db-table.webp)

The **table** shows one row per definition and a column per field that fits in a cell (*Columns*
picks them; the first section's at first). Cells are changed in place with the forms' controls; a
click on a column's title **sorts** by it (again: the other way round). **Chosen rows** (the box at
a row's start) are changed together: a change in one of them is made in all of them, as one step.
While rows are chosen, a bar over the table changes **one field of all of them**: pick the field
(the column sorted by is offered first), then **set to** a value, **add** a number (a negative one
takes away), **add percent** (`10` adds a tenth, `-25` takes a quarter away) or **a formula of x**
(a Rhai expression of the field's value: `(x * 1.1).round()`), and *Change N*. Whole numbers are
rounded and kept within what the field takes (a cost doesn't go below 0); a text, a tick or a
choice can only be set. It is one step of the history, named for what it did (*Cost (copper) of 3
items set to 50*), and one undo takes it back. A value that doesn't fit changes nothing and says why.

### Choosing textures

A field that holds a picture of a texture (a prop's state, a crop's stage) shows the picture
beside it; **Pick the frame…** shows the texture's frames to click. The texture's own tab paints it
pixel by pixel ([Art and sound › The pixel editor](10-art-and-sound.md#the-pixel-editor)).

### Icons

Since 0.42 every icon is a picture file of its own (a PNG of at most 64 x 64 pixels; 32 x 32 is
usual): an item's **Icon**, a spell's, a feat's, an achievement's, a character's **Portrait** and its moods'
portraits, a vehicle's **Picture**, the player's portrait in the settings and a ranged weapon's
**Projectile** (the shot that flies, below). Their usual place is `icons/<kind>/<id>.png`
(`icons/items/`, `icons/spells/`, `icons/feats/`, `icons/achievements/`, `icons/portraits/`, `icons/vehicles/`, `icons/gods/` (a god's holy symbol),
`icons/shots/`). The top of such a definition's tab shows its icon with three buttons:

| Button | What it does |
|---|---|
| **Draw…** | Opens the pixel editor on the icon's file; a definition without one first gets a blank picture of 32 x 32 at its usual place, or the picture already there (one step of the history: undo takes the file and the field back). *Save picture* (or *Save all*) writes it; the cards, lists and pickers show it at once. |
| **Browse…** | A PNG of at most 64 x 64 picked on this computer is copied to the usual place (`icons/items/<id>.png`; a picture already there is replaced, undo puts it back) and becomes the icon. |
| **From library…** | The asset library's definitions of that kind with an icon, by name (with a filter): the one clicked has its picture copied in the same way. |

The field itself (under *Basics*) names the file and has its own *Browse…* (a file picked is copied
into the kind's folder under its own name). An item, a spell or an achievement without an icon (or
whose file is missing) shows a plain grey square in the game, and the [Problems list](02-the-editor.md#finding-things)
names it (*it has no icon*, *its icon … isn't there*, *… is no PNG picture*, a picture larger than
64 x 64). Renaming a definition moves its icon at the usual place with it (`icons/items/lantern.png`
becomes `lamp.png`). The game puts all the icons it loads onto a few large pictures when it
starts (decoded beside each other; `RUSTPG_PERF=1` says how many, how large and how long: the
`icons` step of [Testing › Loading](17-testing.md)); the Play tab reads them again each time it
starts a game, so a changed icon shows there at once.

## Items

| Section | Settings |
|---|---|
| **Basics** | Name, description, **Stack size** (how many fit in one inventory slot), **Value** (the default shop price in the shop's currency), **Consumed when used**, **Food** (healing that the *Cooking* skill improves) |
| **SRD** | **SRD item**: which item of the SRD's equipment it is (`longsword`, `chain-mail`, `thieves-tools`, `component-pouch`): proficiency by the weapon's name, the tools rules. **Cost** in gp / sp / cp (what shops whose currency is a coin ask; 0 = its *Value* in the currency), **Weight** in lb (carrying limits come later), **Money**: a coin's worth (copper, silver, electrum, gold, platinum piece; *not money*) ([Gameplay › Equipment and money](09-gameplay.md#equipment-and-money)). **Uses**: how often it can be used, counted like charges (a healer's kit: 10; used up after the last; 0 = no count). **Silvered**: a silvered weapon or ammunition gets through resistances to nonmagical attacks "that aren't silvered" |
| **Icon** | The inventory picture: a PNG file of the project, at most 64 x 64 ([Icons](#icons)) |
| **Use on** | *Player* (the default), *Player or companion* (asks whom to heal when a companion is around) or *Companions* |
| **Magic item** | Rarity; **Attunement** (required, and *by* whom: class or race ids, `spellcaster`; empty = anyone); **Bonus** (+1 to +3: a weapon's or ammunition's attack and damage, armor's or a shield's AC); **Charges** and what comes back **at dawn** (dice such as `1d6+1`, `all`), *may crumble* (the last charge rolls a d20); **Cursed** (since 0.42: attuning to it curses the hero, and the attunement can't be ended until *Remove Curse* or *Greater Restoration* lifts the curse, [Gameplay › Curses](09-gameplay.md#curses)); **Spells cast from it** (spell, charges, slot level, *up to* a higher slot for one more charge per level, its own DC); **Effects while worn or held** (the class features' effects as RON: `Bonus(to: Ac, amount: 1)`, `AbilityScore(ability: Str, score: 21)`, `Resistance(types: ["fire"])`, `CheckAdvantage(skill: "stealth")`, `Darkvision(feet: 60)`, `Sense(sense: Truesight, feet: 120)`…); **Using it**: spell parts (healing, boons, conditions) and how long they last (seconds, or since 0.46 *Use lasts (minutes, dice)*), on *everyone within* so many feet, for so many *charges*; *Used while worn* (a ring, a cloak) makes it a thing its wearer switches on, an action, and off, a bonus action or with *Ending it is free* nothing. Without any of them it is a story item ([Gameplay › Magic items](09-gameplay.md#magic-items)) |
| **Poison** | The SRD's poisons (since 0.32): a **Preset** fills the fields from the SRD's poisons (the SRD 5.2.1's: Basic Poison, Assassin's Blood … Wyvern Poison); **Kind**: *Injury* and *Contact* poisons coat the weapon in hand (or the ammunition of a bow) when used, an injury poison as a Bonus Action in a fight, *Ingested* and *Inhaled* ones are given by the *Expose to poison* action; the **CON save**'s DC (0 = no save: Basic Poison), its **damage** (poison) with *half on a success* or *full damage whatever the save* (the Potion of Poison); the conditions **on a failed save** and those **failed by 5 or more** (Spider's Sting's sleep); how long **a coating lasts** (0 = until a hit delivers it) and the **pieces of ammunition a dose coats** (Basic Poison: 3) ([Gameplay › Poisons](09-gameplay.md#poisons)) |
| **Equipment** | *None, Weapon, Helmet, Body armor, Left hand, Clothing, Tool, Backpack* or *Worn item* (a ring, amulet, cloak, belt, boots, gloves or bracers: its slot in *Worn on*) (below) |
| **Seed** | Makes it plantable on farm plots: growth stages with a texture and hours each, and the harvest ([Farming](09-gameplay.md#farming)) |
| **Magic** | **Teaches spell**: a spell scroll (consumed) or book: a wizard copies the spell, another caster whose class lists it casts it once from a scroll, nobody else can use it |
| **Furniture** | **Places prop**: using the item in one of the player's homes puts this prop on the free tile in front; picking the prop up gives the item back ([Homes and furniture](09-gameplay.md#homes-and-furniture)) |
| **Light** | Glows while equipped or while lying on the ground (lanterns, torches) |
| **3D model** | What the item looks like in the world: lying on the ground (every item, since 0.36.1) and held or worn by characters (weapons, left-hand items, tools, backpacks; below) |
| **Animations** | Weapons and left-hand items: the animations characters play attacking, standing, walking and blocking with it (`attack_2h`, `idle_bow`, `block_shield`…); empty = estimated from its kind, shown beside the field with how many models have each ([Characters › Weapon animations](06-characters.md#weapon-animations)). *Estimate animations* empties them again |
| **On use** | Triggers that run when the player uses the item: heal, give something, run a script ([Events](07-events.md)) |

**The starter library's items are placeholders in their look:** their icons (pixel art, 32 x 32)
and their 3D models (voxels, held, worn and lying) stay until their art comes in a later release;
only the look is a stand-in. The Library tab marks them *Placeholder*. A game gives an item its
own look today: another *Icon* (a picture of your own: *Draw…* or *Browse…*, or one made by *Generate art*), another 3D
model (*Another file…* in the item workshop, or *Generate art*'s *Item 3D model*)
([The asset library › Placeholders](11-asset-library.md#placeholders)). The same holds for the
spells' icons and effects and for most props (the 3D ones and the small painted ones).

**Equipment kinds:**

- **Weapon**: its **Damage dice** (the SRD's, `1d8`; the wielder's ability modifier is added; empty =
  1d4, an improvised weapon's), melee or ranged (**Projectile**: a picture
  file of the shot, drawn pointing right, at its own size in world pixels (a tile is 32): the
  starter library's slim arrow is 22 x 5, the bolt 15 x 5, the dart 12 x 5, the blowgun needle
  10 x 3 (`icons/shots/`, drawn by `scripts/art/shots.py`); range and long range in tiles of 5 ft, ammo item). The damage has a **damage type** (slashing, piercing, fire…:
  resistances halve it; untyped = none applies). The SRD's **Category** (*Simple*, *Martial*: the
  proficiency it needs) and **Properties** (finesse, versatile, light, heavy, two-handed, reach,
  thrown, ammunition, loading; hover each for what it does), its **Mastery** (the SRD 5.2.1's mastery property: Cleave,
  Graze, Nick, Push, Sap, Slow, Topple or Vex, used by characters with Weapon Mastery: [Gameplay](09-gameplay.md)), the **Two-handed dice** of a versatile
  weapon and the **Thrown range** in feet of a thrown one. **Long** is only the look: carried in
  both hands while the left one is free, never at the hip, and thrust with (the spear, the
  quarterstaff and the polearms); in fights a weapon reaches 5 ft, 10 ft with the *Reach* property.
  Weapons with the **Two-handed** property (bow, crossbow, greataxe) can't be used with a shield or
  a light. A weapon can apply a **condition on hit** (poisoned, prone…, with a saving throw and
  damage every round: [Gameplay › Conditions](09-gameplay.md#conditions-and-damage)). **Bursts, saving throw** (since 0.46) makes it a flask that bursts: only thrown, its dice alone, and a creature
  that is hit makes that save (DC 8 + Dexterity modifier + proficiency bonus) for half the damage and no condition ([alchemist's fire, acid and holy water](09-gameplay.md#burning)). **Harms only creature types** (since 0.46: `undead`, `fiend`, holy water's) makes a hit on any other creature or on an object do nothing. A hit is
  critical on a natural 20 (the SRD's: the dice twice and a big yellow number). Since 0.42 a weapon
  has no damage number, cooldown, swing reach and arc, knockback or critical chance of the
  real-time fights any more: how long a swing at a tree takes follows its properties.
- **Helmet**, **Body armor**: the SRD's **Category** (*Clothing*: no armor class, *Light*,
  *Medium*, *Heavy*), its **Armor class** with the DEX it allows (*+ DEX*, *+ DEX (max 2)*, *no
  DEX*), the **STR needed** (below it the wearer is 10 ft slower), **Stealth** disadvantage and
  **resistances**: damage types its wearer takes half damage from. Helmets are clothing (since
  0.31: they gave defense before; since 0.42 armor has no *Defense* or speed change of its own).
- **Left hand**: shields (category *Shield*: what they add to the armor class, +2 for the SRD's)
  or lights (a lantern, a torch: category *Clothing*, and give the item a *Light*).
- **Clothing**: outfits.
- **Backpack**: goes into the Back slot and shows on the character's back (its 3D model, held *On
  the back*); **Extra inventory slots** = how many more slots the player's inventory has while it is
  worn (the example's backpacks: 6, 12, 24).

- **Tool**: a *Tool kind* (`rod`, `pickaxe`, `hammer`, `hoe`…) for activities, gathering, fishing
  and crafting recipes. Held in the right hand while used.

Worn items count in play and show only in a model's art. **Held items are drawn in the hands**
of characters: the weapon in the right hand, shields and lights in the left, bows in the left,
two-handed weapons in both, a tool in the right hand while it is used. An item is shown in the hand
as its **3D model** (below); an item without one is held but not shown (since 0.36: pictures in
the hand are gone, so every held thing looks the same). Only what is in a hand or on the back is
shown: a ring, an amulet or a potion with a model is not held.

**Lying on the ground** (dropped, placed on a map, a defeated foe's loot) an item with a 3D model is
drawn from it like the props around it (since 0.36.1): sorted with characters and props, lit, with
its shadow, a quarter larger than in the hand and at least 10 world pixels long (a ring or a coin
can be seen and pointed at). How it lies follows from how it is held: a long thing (a sword, a
staff, a key) lies along the ground on its widest side, a flat one (a shield, a book, a coin, a
folded tunic) on its face, the rest stands (a potion, an apple, a lantern, boots); placed on a map
it turns with its *Facing*. An item without a model shows its icon, bobbing a little, as before.
Every item of the starter library has a model (the figure kit's, built by family: [Characters ›
The figure kit](06-characters.md#how-characters-look)), and since 0.36.1 an icon of its own: the
icons the SRD's gear used to share (a bedroll, a waterskin and a crowbar were one picture) are
rendered from the models (since 0.42 each a file of its own, `icons/items/<id>.png`); a +1
dagger shows the dagger's picture. Icons drawn by hand that only one thing had stay.

**On the figure › Shown as** (clothing, armour, boots, gloves, cloaks and headgear, when the
project has pieces) names the
**style** a character's figure shows while it wears the item: an armour, a helmet, a cloak. Each
figure wears its own piece of that style ([Characters › Pieces](06-characters.md#pieces-hair-outfits-and-shown-equipment));
figures without one look as before.

The **item workshop** at the top of an item's tab gives it a 3D model (*From a file…*: a `.glb` of
the item alone, copied into `models/`) for characters made of 3D models ([Characters › 3D
models](06-characters.md#how-characters-look)). Choosing one sets everything from the item's kind and
the model's shape; then look at the hero holding it (seen from four sides or turning, standing,
walking or attacking with the item's animations) and correct it:

| Setting | What it does |
|---|---|
| **Held** | *On the back* (backpacks): on the upper back, against the back of the body, its top up and its front (pockets, a bedroll) facing away; *Estimate* puts the hold point at the middle of its flatter side. *Grip*: in the fist, the handle through it and the item's front (a blade's edge, an axe's head, a bow's back) where the knuckles point; swords, axes, tools, bows. Two-handed items lie along both fists when they are together, else in the right hand. *Upright*: held up, the handle pointing up whatever the arm does (torches, staffs). *Hang*: hanging from the hand by its top (lanterns, buckets). *Strap*: on the forearm, its face turned out and forward, its top up (shields). Changing it estimates the item again. |
| **Its length** | The whole model's length in world pixels (a character is about 40 tall: a sword 24, a spear 44). |
| **The hand is** | Where along its length the hand holds it, from the handle's end to the far end. |
| **Find where it is held** | Hold point, handle and front guessed from the shape again: along the model's length (also when it lies diagonally, like an icon) a thin stretch at one end is the handle (when both ends are thin, the shorter: a sword's grip rather than its blade), held 40 % along it; the front is where its head sticks out, else its wider side. By kind, bows are held upright at their middle, shields at the middle of their back, lanterns at their top. |
| **Turn the handle** | The handle runs along the model's next main direction (its length, width, thickness, both ways): press until it lies in the hand. |
| **Turn the front** | A quarter turn about the handle: the edge, the head or the shield's face points another way. |
| **Other end** | The other end is the handle. |
| **Render its icon** | Draws the model into a 32 x 32 inventory icon (the file `icons/items/<id>.png`) and makes it the item's icon, turned as the item lies on the ground (since 0.36.1): long things (weapons, tools, staffs) point up-right with their face to the viewer, flat ones (a coin, a ring, a book, folded clothes) show their face tipped back a little (a long flat one, a fish or a knife, diagonally), everything else stands, turned a little and seen from a little above (a potion, boots, a bag, a horse); a lantern hangs. Many items at once: the command `assets.render_icons ITEM…` renders each one's icon into its own file. |

The form's *3D model* fields hold the values behind the buttons in the model's own coordinates: the
hold point, the direction from it toward the far end, and the front (`0 0 0`: the wider side
across the handle). Models made of plain-coloured materials without textures work too, and a model's vertex colours (glTF `COLOR_0`, since 0.37) are multiplied into its colours.

A hand's **grip axis** is the line a handle runs through the closed fist. Two-handed things run
along the line through both fists.

![An item's tab: the battle axe's 3D model and how it is held](../images/editor-item.webp)

## Props

![A prop's tab: the red-roofed house, a building, in its workshop with the handles of its ridge, eaves, doors and windows](../images/editor-prop.webp)

![The forge in its workshop from any side: its hitbox with the letters of its sides, its light over the front edge and the numbers beside it](../images/editor-prop-view.webp)

| Section | Settings |
|---|---|
| **Picture** | What the editor shows of the prop (since 0.42): its cards, the pickers, the map's palette, the Library tab and packs. One picture file of its own, at the top of its tab like an item's icon ([Items](#items)): `icons/props/<id>.png`, up to 256 x 256 pixels, with **Draw…** (the pixel editor on it; a blank one made first), **Browse…** (a PNG copied in), **From library…** (a library prop's picture) and, for a prop drawn as a 3D model, **Render from model** (its first state's model as the game shows it facing south, into its picture file; the command `assets.render_prop PROP`, a step of the history). Without one the editor shows the prop's model itself (or its texture). The game never shows it (it draws props on the map) and exports leave it out. The starter library's and the example's props drawn as models have one rendered from their models. |
| **States** | Every prop has a list of named states, each with its own 3D model or texture and whether it blocks movement (an iron gate: *closed*, *open*, *destroyed*; a shrine: *dormant*, *glowing*). The first is the default. *+ Add state*, *Make default*, the arrows and ✖ organise them; renaming a state updates placed props and triggers. **By the clock (from, to)** (since 0.36.2): a state with hours is shown while the game's clock is in them, by every placed copy and every piece of scenery of the prop, without events (a window's glass by day, at dusk, at night; shutters closed at night); 20 to 6 runs over midnight, and when no state's hours hold the clock the first state shows. Its look and light come with it (for a placed object also whether it blocks; scenery blocks as its first state does). A state set by an event or a script (*Set prop state*, `set_state`) wins over the hours until the prop is set back to its first state, and so does a state chosen for scenery in the map's Inspector; nothing of it is saved (after loading the clock decides again). A prop whose other states all have hours stays scenery when placed. The map view shows the hour's states while its *Light and darkness* is on (at the hour beside it). |
| **3D model** | Per state: a 3D model shown instead of the picture (since 0.35). It is drawn in the world's 3D scene like the figures; its origin is the middle of the hitbox on the ground, and the model's *Height* is its size in world pixels (a person is about 40, a cart 37). In the prop's workshop (since 0.36) the yellow handle above the middle of the hitbox is the model's top: dragged up or down it makes the model taller or shorter (in steps of 2 px, Shift: half pixels; one step of the history a drag); the line under the picture says how tall it is. It is the model's own *Height*, so every prop and character showing that model changes with it. States without their own model show the default state's. A placed copy **turns** in quarters: *Facing* in the map's Inspector or **R** with it selected, and with the Place tool **R** (or *Turn*) before placing; its hitbox turns with it. It casts a shadow on the ground. (Unless its *Shadow* is off.) Most of the starter library's furniture and village props are 3D models (`<prop>_3d`, states with their own look `<prop>_<state>_3d`): chests, chairs, beds, tables, shelves, racks, gates, stalls, the windmill, the bell tower and more. Things with flames (ovens, forges, braziers, campfires, candles, lamps) are 3D models too, with a model for their *out* state (some trees, plants and flat decals are still painted pictures); the wall torch, the kitchen hearth and the fireplace have one for theirs as well (`wall_torch_out_3d`, `hearth_out_3d`, `fireplace_out_3d`: the same hearth or fireplace with its fire turned to ash); *Stairs up* is a wooden flight that rises a storey (solid: the floor's way up is a portal at its foot) and *Stairs down* a stairwell with a railing (not solid: walked into), both built by `scripts/art/props/stairs.py`; the windows put on walls (*Window*, *Leaded window*, *Stained-glass window*, *Shuttered window*, turned to face east on a west wall: [Maps › Rooms](03-maps.md#building-walls-rooms-and-houses)) are flat 3D models lying on a wall's face, with *dusk* and *night* states by the clock, built by `scripts/art/props/windows.py`; the walls and blocks, the buildings' walls, roofs, doors and windows show painted textures. A prop drawn as a model or a building names **no texture** (since 0.42: its *Picture on the map* is only for props drawn as pictures); its *Picture* above is what the editor shows of it. How high its light sits, when the light has no place of its own, follows its model's *Height* and its hitbox (two thirds of the box they make on the screen; the starter library's lamps and candles have their light's place set); a gathering bar stands over the model as drawn. A model that doesn't load is drawn as a plain magenta box on the hitbox (opaque, never faded over the hero), as high as the model's *Height*, and said once (`[render]`) and in the editor's Problems (once the editor was asked for the model: shown, or *Check › Check every 3D model*). |
| **Drawn as a block** | Walls and counters: the prop is drawn as a box on its hitbox, this many world pixels high (since 0.35; a person is about 40), with its picture on the faces and the picture's top band on the top, so a row of pieces is one wall. The top is drawn darkest, so paint the picture's top eighth light: it is the counter's top or the wall's coping (the starter library's *Counter* has a picture painted that way). Blocks that hide the hero are cut down to a stub in the game, what lies on their top drawn on the stub, what hangs on their face (a window) gone with them ([The view](09-gameplay.md#the-view)). |
| **Building** | *Built from walls and a roof* (since 0.35): a house, a hall, a barn built from its measurements, drawn as a 3D model the engine makes (no 3D modelling needed). The hitbox is its **footprint** (width east to west, depth north to south; a tile is 32 px, a person about 40 px tall); *Height* is the walls' height to the eaves; the **roof** is *Gable* (two slopes, the walls rising to the ridge at both ends), *Hip* (four slopes), *Shed* (one slope, high at the north or west) or *Flat*, its ridge along the longer side or east-west / north-south, its *Pitch* (1 = 45 degrees) and *Overhang*. Pictures are tiled over it: *Walls*, *Roof* (its top towards the ridge; empty = one of its style's), *Gables* (the walls' when empty), a *Base* band along the bottom (with a height) and the *Trim* along the roof's edges (the roof's, darker, when empty). All of it is set by numbers in the form's *Building* section, and the workshop at the top of the prop's tab shows the building as the game draws it as soon as a number changes (*Turn* shows it from the other sides). Above the picture the workshop says what it is (its roof, its footprint, how many doors, windows and chimneys) and has **Add a door** and **Add a window**: a window goes where the walls the game shows (the front, south, and the east wall) have the most room between their doors, windows and corners, the front on a tie; a door goes on the front while it fits there, else on the east wall; each like the last of its kind (its picture, size and sill), else a door of 28 × 44 or a window of 24 × 24, 20 px up (its top level with the door's: a window much higher hides its top under a 64 px wall's eaves); each is a step of the history. **On the picture** (since 0.36, seen unturned): the dot on the **ridge** dragged up or down makes the roof steeper or flatter, a click on it turns the ridge the other way; the dot at the front corner of the **eaves** dragged out or in sets the overhang; each **door and window** has a dot that drags it along its wall. **Click a wall for a door** / **for a window** puts one where a wall is clicked next (like the last of its kind; click the button again, or Escape, to stop). The **footprint** is also two numbers beside them (*width*, *depth*: the hitbox), and **Copy the look of…** lists the project's other buildings with their pictures: the one picked lends its walls' height, roof (kind, pitch, overhang) and every picture, also its doors', windows' and chimneys'; the footprint, the ridge's way and where the openings are stay this one's. **Add a chimney** puts one on the roof along the ridge where it has the most room, like the last chimney (its picture, size, how far it rises and how far off the ridge), else one of 14 × 14 rising 14 px just north (or west) of the ridge. Under *Openings* in the form each door and window has its wall (*Side*), its place along it (*At*: from the west or north end), its size, its *sill* (0 = a door) and picture, with *+ Add*, the arrows and × to remove one; under *Chimneys* each chimney its place, size and how far it rises above the roof. *Walls* unticked leaves the walls out: the roof alone at the walls' height, over a room of wall props (the Build tool's *Roof* mode makes these). *Joins* lists the buildings it is joined to (the Build tool's *House* mode joins a house dragged against another): where a ridge points into the other building its roof runs on into that one's, and each hides what the other covers; the × unjoins them. **Windows lit at night** (since 0.36.2, on by default): its windows glow warm from inside when the map gets dark, with a little light on the ground under each, worked out from the openings ([Maps › Lighting](03-maps.md#lighting)); untick it for an empty or abandoned house. **Round** (since 0.40): the footprint is the **ellipse** inside the hitbox (a circle when it is square), its walls a ring drawn round (a tower), its collision the round wall (as scenery; a round building placed as an *object* keeps its box), its roof *Cone* (a pointed one, as high as its *Pitch* times the smaller radius) or *Dome* (a rounded one) beside *Gable*, *Hip*, *Shed* and *Flat* (a round building shows a roof of a box kind as a cone, a box building shows *Cone* and *Dome* as a hip roof); it is never joined to another building, and it fades when the hero is behind it and lights its windows at night like any house. Each door and window of a round building has an **Angle round the wall** (degrees, 0 = south, 90 = east) instead of its side and place, and the workshop's dots drag them round the ring. A door of a round building is a picture bent along the curve unless it is **Set into the wall** (px, since 0.42): then the wall is opened that deep over the door's width and height, its sides and the underside of its top lined with the wall (and the base), and the door's picture stands flat and straight at the back, as a door in a thick stone wall (the example's wizard's tower and lighthouse: 10 px, the plain plank door). **Round room's wall thickness** (px; 0 = a tower, more = an **open round room without a roof**, which the Build tool's *Room* with *Round* makes): the ring is built of pieces about a tile of arc each, as high as *Height*; its doors are doorways (a door prop as wide as the doorway can stand in it, as the example's tower's *Front Door* in its 32 px doorway, with the portal left by its door) that a walker passes where it fits (a doorway two tiles, 64 px, wide can always be walked through, a narrower one only when the walker lines up with it), its windows are on the inside; the pieces in front of the hero go down to a kerb as wall blocks do, and torches or candles by the wall are ordinary props. A round room is no tower on the ink map. Placed copies turn in quarters like props with a model; the editor shows the built model as its picture (or its *Picture* file). The starter library's and the example's houses and the chapel are buildings (their doors where the maps' portals are). A building can be about 600 px around (width plus depth). **Style** (since 0.46): how it is made, one of the project's [Styles of buildings](#styles-of-buildings); **How uneven** in place of its style's (off: as the style says; 0 = straight, 1 = as an old house); **Leaves out of its style**: parts it does without (its own walls, no turret…). Its **Roof** picture is its own whatever the style: a building that names one keeps it, weathered and uneven as its style makes roofs; left empty, it shows one of its style's roofs, another from place to place. A building without a style has natural walls (they lean and bulge a little, the ridge sags) with its own pictures and nothing built on; *How uneven* 0 makes the straight box of before 0.46. **Each placed building is one of its own**: how it leans, and what its style leaves open, is chosen from the place it stands at, and stays so; moved, it is another. Its doors and windows, its footprint and what stops a walker are where the numbers say. |
| **Starts from** | Above the workshop's picture (since 0.36): **Measurements…** makes the prop a **building** (walls and a roof in the look of the project's first building, a door like its doors in the middle of the front) or a **box** (drawn as a block with its picture on the faces, in the way) of the width, depth and height typed, as one step; **Drawn by Meshy…** opens [Generate art](10-art-and-sound.md#generate-art-with-meshy) for it (nothing is spent until a job is started there). A prop that shows nothing yet says so there. |
| **From any side** | The workshop shows a prop drawn as a 3D model from any side, on a ground of tiles (since 0.47): a drag beside the marks turns it, the right button moves it, the wheel with Ctrl zooms, and *As the game sees it*, *From above*, *From the front* and *From the side* are the usual views. What the form holds as numbers lies on the model as marks that are dragged, each with its letter or name: the **hitbox** by its sides (N, E, S, W) and corners (red: in the way in this state, green: walked through), the **use spot** and the **work spot** (feet, and an arrow the way they look), the **light** and its **reach** (a ring on the ground, with the glow shown), the model's **height**. Marks move in steps of 4 px (the reach a quarter of a tile), with Shift pixel by pixel; a drag is one step of the history. The numbers beside the picture are the same ones as the form's below: typed in either place, the marks follow. A model stands on the middle of its hitbox, so a side dragged widens both sides alike. The use spot, the work spot and the light are measured from the middle of the hitbox's front (south) edge, so they move along when its depth changes. A light above that edge (*south* below 0) shines from that high up, one at 0 or more low on the ground before the prop. The **anchor** (a cross) is where the prop's place on the map is: the front edge's middle. For a model it follows from the hitbox and is only shown; the turn is a placed copy's own. A prop without a use spot of its own (a chest) shows the four places beside it the hero uses it from, faintly. Pick a state above the picture to step through them, each with its own model and light. **In the game** shows the prop as before, in the game's own light, with someone using it; a building opens there, since its ridge, eaves, doors and windows are dragged on that picture, and a prop drawn as a flat picture has only that one (its picture is dragged on it). |
| **Size and hitbox** | *Size (cells)* for props made of several frames of their texture (a 2 × 2 double gate, a 3 × 4 oak), and the collision box (e.g. only the trunk), so the player walks behind big crowns. |
| **Counter (a market stall)** | Using it (E, right-click) talks to whoever keeps it, from its front, across it: a merchant (a character with a shop) right beside it or up to two tiles straight in front of or behind it, or anyone standing in it. Its own triggers run only when nobody keeps it: the starter library's stalls (*Fish Stall*, *Bread Stall*, *Produce Stall*, *Market Stall*) have an *Interact* trigger with a dialog such as "No one is tending the fish stall right now." A prop that does nothing itself acts like a counter anyway. |
| **Shadow** | On by default: the prop casts a shadow from the sun (on the ground, walls and what stands near) and has a soft patch on the ground where it stands. Off for a door set in its wall, a window's glow and props that are only light (the library's *Window glow*, the doors, the wares on stalls): it casts none (since 0.39 for 3D props and blocks too). |
| **Sways in the wind** | A prop drawn as a 3D model sways gently in the wind (since 0.41): how far its top moves to and fro, in world pixels (0 = still; the starter library's oaks, pines and spruces 3, the young and small ones 2.5, the reeds 2). The sway grows with the height, so the foot stays put, and neighbours sway out of step; the shadow sways along. Since 0.42 it follows the map's **Wind** ([Maps › Weather](03-maps.md#weather)): along the way it blows, faster and farther as it rises, and bent along it in a storm; calm leaves the trees nearly still. A state with a model of its own (a felled tree's stump) stands still, and nothing sways on a map lit *Indoors*. Pictures don't sway. |
| **Picture moved by** | For props drawn as pictures (since 0.36): pixels to the right and down that the picture is moved from standing with the middle of its lower edge on the prop's place (the middle of the hitbox's front edge). For a picture whose foot is elsewhere: a leaning tree, a sign hanging beside its post, room painted under a base. Its shadow moves with it. |
| **Lies flat on the ground** | Rugs, mats, puddles: drawn under everyone, like *Flat* scenery, instead of sorted with characters by its feet (a table placed on a rug stands on it). Placed as scenery (the Place tool), it goes on the *On the ground* layer; as furniture it may lie under other things ([Homes and furniture](09-gameplay.md#homes-and-furniture)). The starter library's rugs and carpet runners have it. |
| **Difficult terrain** / **Obscures** | In fights its tiles (as a decoration or placed) cost double movement (undergrowth, rubble) / are lightly obscured: fighters there are seen dimly and can hide (bushes, tall grass, reeds). See [Gameplay › Health and combat](09-gameplay.md#health-and-combat). |
| **Low** | While solid, the prop stops walking but not shots or sight (barrels, chairs, crates, fences). Solid props that aren't low stop arrows and bolts where their hitbox is (a tree at its trunk); see [Maps › Low and high obstacles](03-maps.md#low-and-high-obstacles). |
| **Lets in light** | A window (since 0.41): above 0 it lets the day into a building's room on a map lit *Indoors* (how much: 1 a plain window, the starter library's leaded 0.9, stained glass 0.6, shuttered 0.5, up to 4): the room's fill of daylight, a band of sky light in front of it and the sun's patch through it by the hour ([Maps › Inside a building](03-maps.md#inside-a-building)). Its own light (a state's) isn't lit inside, the window's day is. |
| **Door** | E opens it (its state named `open`, which doesn't block) and closes it (back to its first state). With a lock (*Lockable* or a placed door's own lock: its key, a lockpicking difficulty, *relock*) it stays shut until the key or a lockpick opens it; with the key, closing it locks it again. Villagers on their routes open unlocked doors, and locked ones whose key they carry (their inventory), and close them behind them ([Doors](09-gameplay.md#doors)). The starter library's *Door* (`room_door`) and *Front Door* (`front_door`) are 3D models (since 0.41, `scripts/art/props/doors.py`): a frame that fills a thin wall's thickness and height and a leaf, shut and swung open (`door_room_open_3d`), placed in a wall's gap as an object (hitbox 32 × 8 like a thin wall piece) and turned to fit a wall running either way; in a portal *left by its door* it is a way out of the building ([Maps › Inside a building](03-maps.md#inside-a-building)). |
| **Ladder** | Placed as a decoration, the player climbs where it stands (slower, facing up); characters keep off it. With an **Athletics DC** it is a climbable wall or rope: stepping onto it takes an Athletics check against it, a failure finds no hold for two seconds ([Maps › Climbing, jumping and falling](03-maps.md#climbing-jumping-and-falling)). |
| **Walked on** | A deck, a pier, a bridge or a ramp (since 0.40): its top is a floor above the ground, **Height** world pixels up (12 = a pier's deck over the water, about knee high), its **Shape** along the way it faces *Flat*, a *Ramp* (from the ground at its back up to the height at its front), an *Arch* (the height in its middle, the ground at both ends: a bridge) or a *Sag* (the height at both ends, *Dip* lower in the middle: a rope bridge); a **Footstep sound** of its own (empty: the ground's). Whoever stands on its hitbox is drawn standing on its top, and so is what stands or lies there: dropped things, barrels, lamps (their lights too), the marks of fights and of the pointer. Only the drawing rises: walking is still on the map's tiles, so the tiles under it must be walkable, over water painted *Walkable* with the Collision tool (Problems warns when they aren't). See [Maps › Piers and bridges](03-maps.md#piers-and-bridges). |
| **Snap to** | Placed as a decoration it sits on a grid of 8, 16 or 32 pixels (walls, fences). |
| **On the map** | What the prop is on the map screen and the minimap, drawn in ink (since 0.37, [Maps › Map screen](03-maps.md#map-screen-and-fog-of-war)): *Tree*, *Conifer*, *Bush*, *Rock*, *Well*, *Sign*, *Landmark*, *Grave*, *Tower*, *Windmill*, *Campfire*, *Stall*, *Cave* (symbols), *Building* (the footprint, its roof hatched along the ridge), *Wall*, *Fence*, *Furniture* (its outline), *Door*, *Bridge*, *Ship* (a ship's hull: its footprint drawn as a hull pointed at the bow, turned with the prop; *Auto* never picks it), or *None* (left off: pots, candles, lamps). *Auto* (the default) decides from the prop: a building; a door; a block that isn't low (a wall piece); a thin, low, solid piece on the grid (a fence piece); something gathered with an axe (a tree) or a pickaxe (a rock); something that hides who stands in it (a bush); furniture, a counter, a container, a farm plot or a low block; anything else is left off. The starter library's and the example's trees, rocks, wells, signs and landmarks say what they are. |
| **Lockable** | A default lock for every copy: the key item, whether the key is *used up* or *stays*, what happens when unlocked (disappear, or switch to a state such as *open*), the locked / unlocked messages, *Can be locked again with the key*, and a **Lockpicking** difficulty. A lock without a key item is a door that simply opens. |
| **Object** | *Can be broken*: the SRD's object statistics (since 0.32). *Material* sets the armor class (cloth 11, glass 13, wood 15, stone 17, iron 19, mithral 21, adamantine 23), *Size* and *Resilient* the hit points (tiny 2 / 5, small 3 / 10, medium 4 / 18, large 5 / 27); *Armor class* and *Hit points* override them (0 = by the tables); a hit below the *Damage threshold* does nothing; *Force DC* lets a locked one be forced open with Strength (Athletics); *When broken* it disappears or takes a state (a door's *open*, a crate's *broken*); a door broken open can't be shut again, and [monsters break doors](09-gameplay.md#doors-in-a-monsters-way) that keep them from the party. Objects ignore poison and psychic damage ([Gameplay › Objects](09-gameplay.md#objects)). |
| **Trap** | *Trapped*: the same fields as a [Trap zone](04-objects-and-zones.md#zones) (since 0.32), starting from the poisoned needle. It springs when the prop is used (E: opening, unlocking, sitting) unless the hero found and disarmed it first; found, E disarms it before anything else, and the next E uses the prop. The starter library's *Old Chest* (`chest_trapped`, a needle in its lock) and *Dart statue* (`dart_statue`, the look for a dart trap zone in front of it) ([Gameplay › Traps](09-gameplay.md#traps)). |
| **Lootable container** | Slots (each kind of item in it takes one; 0 = one slot), starting contents (a new entry is one of the item), *Opens only if* conditions with a locked message, and the state to switch to when first opened. Contents are saved. |
| **Furniture** | Makes it sittable or a bed ([Gameplay › Furniture](09-gameplay.md#furniture-sitting-and-sleeping)). The workshop shows **someone using it** (since 0.36; *Someone using it* hides them): the mannequin at the spot it is used from, sitting, lying or standing at it as the game draws a user, so the ring under it is dragged to where that looks right. |
| **Work spot** | Since 0.41: where a character working *at* this prop stands, and the way it faces there (*Offset* from the prop's feet in world pixels, turned with a turned prop; *Facing*): an activity naming the prop in its *At* puts the worker there ([Characters › Activities](06-characters.md#activities)). The starter library's anvil, dough table and millstone have one. |
| **Gathering** | Mined or picked with a tool ([Gathering and mining](09-gameplay.md#gathering-and-mining)). |
| **Farm plot** | Takes seeds ([Farming](09-gameplay.md#farming)). |
| **Light** | A light per state: a lamp lit in *lit* and dark in *off*. |
| **Triggers** | Triggers every copy of the prop runs ([Events](07-events.md)). |

The *Set prop state* action and `set_state(target, "name")` switch states during the game, the
*Prop state* condition checks them, and the current state is saved (a state the clock shows is
not: see *By the clock* above).

**Locks in the game**: interacting with a locked prop checks the inventory for the key, uses it up if
so set, and unlocks it: a chest then opens, a gate disappears or switches state. Since 0.42 the
player chooses how in a lock menu (the key, picking, Knock, forcing, or leaving it:
[The lock menu](09-gameplay.md#the-lock-menu-since-042)); a locked prop's pointer outline is steel blue. *Can be locked again* lets the player close and lock an opened gate
again while carrying the key (not while someone stands in it). The *Unlocked* and *Locked again*
events and the *Set locked* action react to and control locks. A lock with a **Pick DC** can be
picked instead: a DEX (Thieves' Tools) check ([Lockpicking](09-gameplay.md#lockpicking)).
The starter library's **Locked Chest** is a chest with a DC 12 lock and no key.

## Characters

Characters have the most settings: look and equipment, behaviour, combat values, an SRD stat block (an editor of its
own: the SRD template it starts from, the abilities in a row, attacks and actions as cards; see *Working with
definitions* above), loot, a shop, a portrait and moods. They have their own chapter: [Characters](06-characters.md).

## Races

Humans, goblins, elves…: each race's bodies, the looks the creator offers, what a player of the
race gets (HP per level, proficiencies), its size, and its SRD data (subrace,
ability increases, speed in feet, darkvision, languages, resistances, colours, traits, choices):
the SRD 5.2.1's nine species, goliath and orc among them.
See [Characters › Races](06-characters.md#races).

## Backgrounds

What the hero did before the adventure, in the SRD 5.2.1's shape: three ability scores to raise
(+2 / +1 or +1 each), an Origin feat, two skills and a tool, starting items or 50 GP instead (and
languages to choose, for a project's own). The creator offers them on its *Background* step. See
[Characters › Backgrounds](06-characters.md#backgrounds).

## Classes

The SRD 5.2.1's twelve classes: hit die, saving throws, proficiencies, skills to choose, starting
equipment (option A), **starting gold** (option B, `155`; dice such as `5d4x10` give their
average: what a new hero spends in the starter store when the project has one), the **ability order** (where the creator places the standard array:
`int, con, dex…`), the **suggested build** (the body the creator starts the hero on: `strong` for the
fighter, paladin and barbarian), subclasses and their features by level. Its **Levels** are a table, one row a
level from 1 to 20: the features gained there (a menu ticks them among the class's features) and a
column per number (*Slots 1* to *Slots 9*, *Cantrips*, *Prepared spells*, the class's own numbers such
as *Rage count* or *Focus points*), each cell changed in place. The creator offers them on its *Class*
step;
characters have one as party members. See [Characters › Classes](06-characters.md#classes).

## Feats

Talents a character takes (SRD 5.2.1, since 0.42; *Rules › Feats* in the Project browser,
`defs/feats.ron`). A feat has:

| Field | What it is |
|---|---|
| **Category** | *Origin* (a background gives one, a human's *Versatile* another; `give_feat` too), *General* (taken where a class gives *Ability Score Improvement*, from level 4), *Fighting Style* (a fighter's, paladin's or ranger's *Fighting Style* feature) or *Epic Boon* (level 19). |
| **Spells it teaches** | Magic Initiate's: the class lists to choose from (*cleric*, *druid*, *wizard*; a background may have chosen one), how many **cantrips** and **level 1 spells**, the abilities they may be cast with (empty: INT, WIS or CHA). The player picks them where the feat is taken; the cantrips are class actions at will, each level 1 spell one cast a long rest without a slot (and always prepared). |
| **Description** | What the player reads when choosing it: the level-up window and the creator show it beside the choice, with the category and the prerequisite. |
| **Prerequisite** | What a character needs: a **level** (0 = any), an ability score (**abilities**, one of which must reach **score**: Grappler's Strength or Dexterity 13) and a **feature** (*Fighting Style* or *Spellcasting*). A feat whose prerequisite the character misses is not offered. |
| **Repeatable** | It can be taken again (Ability Score Improvement, Skilled, Magic Initiate); any other feat once. |
| **Ability increase** | **Points** of +1 the player places when taking it, on the **abilities** listed (any when empty), never above **max** (0 = 20; an epic boon: 30). Ability Score Improvement: 2 points (+2 to one score or +1 to two). |
| **Proficiencies** | Skills or tools of the player's choice it makes them proficient in (Skilled: 3). |
| **Effects** | What it does in play: the effects class features use (*Fighting style*, *Sense*, *Bonus*…) and those made for feats: *Initiative proficiency* (Alert), *Savage attacker*, *Grapple advantage* (Grappler), *Ignore resistance* (types), *Slot chance* (a spell slot kept on a die, Spell Recall), *Hit on miss* (Combat Prowess). |
| **Icon** | `icons/feats/<id>.png` (see [Icons](#icons)). |

Where feats are taken: a class feature whose **Choice** is *Feat* offers the feats of its category the
character qualifies for (with *Any* the others it qualifies for after them: the document's *Ability
Score Improvement* and *Epic Boon* features say "or another feat of your choice"). The pick is kept with
the feature's choices; renaming a feat follows it there. The starter library has the document's 17 feats:
Alert, Magic Initiate, Savage Attacker, Skilled (origin); Ability Score Improvement, Grappler (general);
Archery, Defense, Great Weapon Fighting, Two-Weapon Fighting (fighting style); the boons of Combat
Prowess, Dimensional Travel, Fate, Irresistible Offense, Spell Recall, the Night Spirit and Truesight
(epic boons). Some of them do in play only part of what their text says (*Alert*'s initiative but not
its swap): see [Gameplay › Feats](09-gameplay.md#feats). The script
functions `give_feat`, `has_feat` and `feats()`, the condition *Has feat* and the action *Give feat*
work with them ([Scripting](08-scripting.md), [Events](07-events.md)).

## Contagions

The SRD's magical contagions (since 0.32 as diseases, SRD 5.2.1 since 0.42; *Rules › Contagions* in the
Project browser, `defs/diseases.ron`): the **save against catching it** (ability and DC; 0 = caught
without one), **symptoms after** dice of hours or days, then what it does while the hero is sick:
**exhaustion** levels (*rests don't lower it*), **healing** (*only by magic*, *none from long
rests*, *half from hit dice*), a **hit point maximum** that drops by dice every 24 hours (at 0 the
hero dies), a **condition while sick** (*magic that ends the condition ends it*: Sight Rot's
blindness), **a fit when hurt** (a save at its DC, else damage and a condition: Cackle Fever's
laughter; not for damage of the fit's own type, and *only with exhaustion* when ticked), and how it
is fought off **after each long rest** or **daily at dawn**: *until ended* (no saves),
*saves move exhaustion* (a failure adds a level, a success takes one; at none it is over), *ends
after successful saves* (that many). **Immunity days**: how long it can't be caught again once it
ended (Cackle Fever: a year). The starter library has the SRD 5.2.1's Cackle Fever, Sewer Plague and
Sight Rot and the game's own Rat-Bite Fever (no monster of the library gives it since the SRD 5.2.1's monsters). See [Gameplay › Magical
contagions](09-gameplay.md#magical-contagions).

## Factions

Who fights whom: the factions (an id and a name) and the **attitudes** between them, on the
**World** page of the game's settings as a **table**: a row and a column a faction, each cell how
the two stand to each other (*hostile*, *neutral*, *friendly*; one cell sets both ways), the
player's faction marked, and the standing the player starts at with each (their own: 100; hostile
-50, neutral 0, friendly 50 from how a faction stands to theirs). **+ Add a faction** by its name
(its id is made of it); a faction's name in the table opens its menu: **Rename** (what players
read), **Change the id** (every character, race, placed character, event and script that names it
follows, one step) and **Remove** (says what still names it). A race, a character definition or a placed character joins
one by its *Faction* field (a placed one's in the map's Inspector), which offers the factions in
use. Below the table, **Standing lost for an unseen kill** (1) and **Standing lost for a witnessed kill** (5) say what
it costs the player when the party kills one of a faction's characters; 0 = nothing. The table's last column, **Kills don't
matter**, is for a faction that nobody holds a kill against (wild beasts, monsters): no standing is lost for it. See
[Characters › Factions](06-characters.md#factions).

## Materials

Ground materials painted on maps ([Maps › Painted ground](03-maps.md#painted-ground)).

| Setting | Meaning |
|---|---|
| **Texture** | A seamless picture under the project (up to 1024 × 1024 px, sizes in steps of 8), repeated over the ground. It is drawn smoothly at any size, and its repetition is broken up on soft materials (a second, shifted copy blended in by large-scale noise, and its brightness varying slowly) |
| **Texture pixels per world pixel** | How dense the texture is laid (since 0.37): 1 = a 128 px texture covers four tiles (0.36's textures); the new look's painted ground in the starter library has 4 (a 1024 px texture over eight tiles, 128 texture pixels a tile edge) |
| **Second texture** | A second seamless picture mixed into the first in soft patches that wander over the ground (since 0.40): dry grass among green, damp or golden sand among dry, so a large area no longer shows the first picture's repeat. It covers as much ground as one repeat of the first picture (a picture half as large is drawn coarser, which is enough at the usual zoom). **Patch size** says how large the patches are (about one patch and one gap across this many tiles, 8 by default), **Second texture's share** how much of the ground they take (0 = none, 0.5 = about half, 1 = all of it) |
| **Detail picture** | A grey picture laid very large over the ground and multiplied in (since 0.40): mid grey (128) changes nothing, lighter parts brighten the ground, darker ones darken it, so the ground gets slow changes of light and dark that hide its repeat. Use a soft, cloudy picture that joins itself at its edges (256 × 256 px is plenty); **Detail size** is how many tiles it covers along its side (16 by default). Several materials may share one. Laid small it is detail seen close up instead: the starter library's liquids carry their ripple maps so, three or four tiles across (grey around mid grey, a sixth lighter and darker) |
| **Edge** | *Soft*: a wide fade into the neighbour, wandering with noise (natural ground; 0.36's *Crisp* reads as this); *Straight*: exactly along the 8 px cells, square corners (floors, carpets, plazas; the converted tile materials); *Round* (since 0.38): a hard edge like *Straight* along the painted shape smoothed, so circles and curves stay round and corners are a little rounded (a round plaza, a curved paved path, a round rug) |
| **Raggedness** | How ragged a soft edge is close up, 0–4 px (0 = smooth curves) |
| **Priority** | Where two materials meet, the higher one is drawn over the other |
| **Rim** | A fringe of a colour and width drawn just outside the edge (the shore round water: on a soft material the edge is firmer, the rim a band just outside it and the material a little lighter just inside, as shallow water); on a *Straight* or *Round* material a border up to 4 px (the carpet's gold edge) |
| **Shore fade** | A colour the material turns toward near its border with any other ground, fading out over a **width** in tiles (up to 15) into the open, by a **strength** (0 to 1: how far toward the colour it goes right at the border; since 0.40). Water reads shallow and lighter near the land and deep in the middle; lava could cool at its banks, a swamp clear up. It follows the painted shoreline smoothly (the distance to the border is measured over the cells, not by tiles), also while painting in the editor, and is separate from the rim (which stays a band outside the edge). The fade is strongest right at the border and falls off quickly, so a narrow brook keeps its own colour in the middle. A material that *lies over its neighbours* (below) is no border |
| **Lies over its neighbours** | For a deck, a pier or a bridge painted over water (since 0.40): the shore fades of the materials round it go on under it as if it weren't there, so the water along a pier stays deep instead of turning shallow. The starter library's *Plank deck* has it |
| **Walking** | *Walkable*; *Solid* (blocks walking, shots and sight: cliffs, a void); *Low* (blocks walking only: water, a chasm) |
| **Footsteps** | The sound of each step on it |
| **Flow** | The texture drifts this many pixels per second (flowing water) |
| **Animation** | How many **frames** the texture holds side by side (each one seamless; laid in rows of a square of up to 1024 × 1024 px) and how many are shown **per second**: rippling water, bubbling lava. Works together with *Flow* |
| **Drawn as water** | Since 0.41: the material is drawn as water instead of by its picture (the picture, its animation and its flow are kept for the map screen and for older editors). Water is deep and dark away from the bank and clear over its **bed** near it (the ground seen through it: by default the ground at the nearest bank, or a material named here), mirrors the sky of the hour with a glint of the sun (not in caves or under a roof), shows what stands at or over it mirrored when the player's *Water reflections* are on (Options › Graphics), carries two layers of ripples that drift with the map's wind (since 0.42: a calm makes it nearly a mirror, a storm choppy with white caps), or run along a stream's own course (faster in its middle) when it has a **flow**, foams at the banks and round what stands in it (piles, a boat, a rock), lets what stands in it fade below the waterline, takes rings where rain falls and long streaks of the lamps and fires near it at night. Its settings: **Deep colour** and **Shallow colour**, **Clearness** (how far from the bank, in pixels, the bed still shows: a murky pond 12, a clear brook 30), **Flow** (pixels a second in a stream's middle; 0 = still; since 0.42 water that reaches no edge of the map stays still, water that leaves it runs toward where it leaves, and the map view's *Water's way* sets any body's way: [Maps › Painted ground](03-maps.md#painted-ground)), **The sea** (since 0.42: a long swell and waves rolling in, deeper blue, white caps in a strong wind; the starter library's *Sea water* is the sea), **Surf on its shores** (on by default for the sea: the waves break in foam along every shore, run up the sand and leave it wet, by day and at night; off for a sea that lies calm against a harbour wall), **Foam** (0 to 1) and **Reflect** (how strongly it mirrors, 0 to 1). Nothing is painted for the depth: it is the distance from the bank, measured on the map when it is entered and again while its ground or scenery changes (a deck over water counts as water). The starter library's water, sea water, brook, cave water, swamp water, waterfall pool, canal, oasis and dungeon water are drawn so; lava is not water |
| **Chasm** | Since 0.43: a **Chasm depth** above 0 (in world pixels; the form shows it in the editor's length unit, 32 px = one tile, 1.5 m) makes the material a hole in the ground: where it is painted the ground is cut out, its floor sunk that deep, and rock walls go down from the rim to it, rough at depth and smooth at the rim, darker the deeper they go; the sun's shadows fall into it. Two chasm materials side by side get a wall between them from the shallower floor down. The **Chasm floor** is *Dark* (nothing to be seen down there), *Lava* (glowing, by day and at night, the walls lit from below) or *Water* (drawn as water: the material's own water settings when *Drawn as water* is on, else a dark, still water of its own; it mirrors no sky down there). **Wall picture** is a seamless picture for the walls (empty: a built-in rock). Where a chasm meets the map's edge a rock face closes it off. A chasm can't be walked on whatever its *Walking* says (it counts as *Low*: seen and shot across, a bridge or a deck painted over it is walked on as usual), and the map screen draws it as *Void* when *On the map* is *Auto*. **A fall kills** makes it deadly (no corpse, no loot), else a fall deals falling damage by the depth; **Save DC to catch the edge** (12 by default) is the Dexterity save of one pushed toward it when the push has no DC of its own ([Gameplay › Chasms and ravines](09-gameplay.md#chasms-and-ravines)) |
| **On the map** | How the ground is drawn on the map screen and the minimap (since 0.37, [Maps › Map screen](03-maps.md#map-screen-and-fog-of-war)): *Plain* (nothing: grass, meadows, snow), *Water* (shore, lines following it, waves), *Road* (between two lines), *Paving* (two lines, dotted), *Field* (ruled), *Floor* (faint boards), *Rug* (hatched), *Sand* (dots), *Rock* (short hatching), *Void* (blank, its edge drawn as a wall: the darkness round a room, a chasm) or *Bridge* (planks; the water's lines run on under it). *Auto* (the default) guesses: water that moves and can't be walked is *Water*, ground that can't be walked otherwise is *Void*, a floor laid along the cells (*Straight* or *Round* edge) is *Floor*, the rest *Plain*. The starter library's materials say what they are |

**Painting the texture**: a material's tab has the pixel editor at its top (*Paint*), with the
texture as one seamless picture shown with part of itself again on every side: a stroke that leaves
it on one side comes back on the other, so the seams can be painted away where you see them; *Left* /
*Up* / *Down* / *Right* move a seam into the middle. An **animated** material shows one frame at a
time: the frame painted is picked above the canvas. Saved (*Save picture*, or Ctrl+S), the ground of
every open map shows it at once. A new material with its texture: *New…* › Ground material ›
*from a file* (a `.png`) ([Art and sound › The pixel editor](10-art-and-sound.md#the-pixel-editor)).

## Scatter sets

The props a scatter set brushes on at random with the Place tool ([Maps › Scenery](03-maps.md#scenery)):

| Setting | Meaning |
|---|---|
| **Props** | Prop ids and how often each comes (a weight: 2 comes twice as often as 1) |
| **Density** | Decorations per tile under the brush (0.05: a sparse wood, 0.5: flowers) |
| **Spacing** | The least distance between two of them, and from what is there already |
| **Layer** | *Flat*, *Sorted* or *Above* |
| **Mirror half of them** | Every other one at random is mirrored left to right |
| **Against walls** | Since 0.46: only at the foot of buildings' walls (the two the view shows), turned to face away from them and a little askew. Doors, ways to other maps and what stands there already are left free, and nothing overlaps; *Density* counts for each tile of wall. One dab over a whole village dresses all its houses |

The starter library brings *Forest* (oaks and pines, each in several shapes, with birches, spruces, a willow
now and then and, rarely, an autumn oak and a dead tree), *Grove* (light birch woods), *Rocks* and *Wild plants*, and for other
landscapes *Snowy woods* and *Snow ground*, *Desert plants* and *Desert stones*, *Cave floor*,
*Swamp growth* and *Swamp water plants* (lily pads and reeds, for the water itself) and *Dungeon
debris*; before walls, *Clutter before houses* (wood piles, barrels, benches, flower pots) and *Clutter before quay houses*.

## Styles of buildings

How a kind of house is made (since 0.46; *World* › *Building styles* in the browser): a building names its style (*Built as* above
its picture in the prop's workshop, or *Building* › *Style* in its form, [Props](#props)), so a village can be all of one, a port of another, or a street mixed. The style's card, the building's workshop and
the map show the result at once.

| Setting | Meaning |
|---|---|
| **How uneven**, **Lean** | 0 = straight, 1 = as an old house: walls bulge, edges wave, ridges sag; how far the walls lean, times the usual |
| **Walls draw in upwards**, **Round roofs bend over** | How much walls draw in toward the eaves (0.06: a heavy, sloping wall); how far a round tower's roof draws in and bends over at its tip |
| **Walls**, **Upper walls and gables** | Pictures: each building shows one of each list, chosen from its place. Empty: the building's own |
| **Roofs** | Pictures: each building that names no *Roof* picture shows one of them, chosen from its place. A building that names one keeps it: a red roof, a chapel's slate, thatch |
| **Upper storey begins at**, **stands out** | Where an upper storey begins (px; 0 = none) and how far it stands out over the lower one, on beams. Only on buildings with 26 px of wall above it: give the building the height, and windows up there |
| **Timber frame**, the **timbers'** and the **sills', lintels' and brackets' picture** | *Upper* (the upper storey and the gables) or *Whole*; the timbers' picture, and that of sills, lintels, rafters and brackets |
| **Stones' picture**, **Stones along the foot**, **Large stones at the corners**, **Buttresses** | Single stones along the foot and out of the plaster (0 to 1), larger ones at the corners, and how many of the buildings have buttresses |
| **Where the plaster fell**, **Weathered** | Bare places in the plaster (pictures see-through round the edge); damp at the foot, dark under the eaves, streaks under the windows, moss on the roof |
| **Ivy**, **Ivy picture** | How many buildings have ivy (0 to 1), and the tuft it is made of |
| **Openings that get a frame**, **Shutters' boards** | Pictures of doors and windows that have no frame of their own: these get a sill, a lintel and shutters of the boards named |
| **Window of dormers, turrets and bays**, **A dormer for every**, **Turrets**, **Bay windows** | The window in them; a dormer for every so many px of the roof's length; how many of the buildings have a corner turret (only those wide enough) and one of their windows as a bay |
| **Porches over doors**, **Crooked stone chimneys' height**, **Rafters' ends show** | How many have a small roof over the door; how far crooked stone chimneys rise, times what the building says (0 = its own plain ones); whether rafters' ends show |

The starter library brings two: **Crooked storeys** (a lower storey of stone, brick or limewash, an upper one of plaster in dark
timber standing out over the street, steep roofs with dormers, tall chimneys: the example's Emberbrook) and **Heavy stone and
timber** (thick walls of field stone drawing in, corner stones, buttresses, corner turrets: the example's Brindle Cove). Their
walls want a height of about 90 px. The materials they mix are textures of the library too (`wall_rough_stone`,
`wall_limewash_white`, `wall_daub`, `wall_boards_grey`, `roof_shingle_old`, `timber_dark`…) and suit any building. A new
picture in a style is shown by every building of it. Buildings joined to each other lean and bulge less, so their roofs still meet; a
roof alone and a round room stay straight.

## Textures

A texture is a picture file of the project that the game draws (since 0.42; before, every one was
called a sprite sheet): a prop's picture on the map, a block's faces, a skin's parts, a title,
logo or parallax picture. Divided into frames of one size it is a **sprite sheet**: an effect's
animation, emotions, a crop's stages. A texture of one frame is drawn whole. Textures live in the
project's `textures/` folder and are listed in `defs/textures.ron`; characters are 3D models, and
icons and portraits are picture files of their definitions ([Icons](#icons)).

| Setting | Meaning |
|---|---|
| **Image**, **Frame size** | The picture and the size of one frame (in image pixels) |
| **Scale** | 1× for a picture with a pixel per world pixel; 2× to 8× for high-resolution art: the frames are drawn at half (an eighth) of their pixel size, so 64 × 96 frames fill a 32 × 48 place at 2×; the new look's painted pictures have 8× ([Art and sound › High-resolution textures](10-art-and-sound.md#high-resolution-textures)) |
| **Kind** | *Emotions* (every animation is an emotion shown over heads, [Events › Emotions over heads](07-events.md#emotions-over-heads)) or plain *Texture* (anything else) |
| **Animations** | Named frame ranges (*+ Animation from this frame* at the top of the texture's tab, or made here): a sprite sheet's animations for the *Effect* and *Fly* actions |
| **Used by** | Which items, props and characters use the texture |

A texture's tab paints it with *Paint* ([Art and sound](10-art-and-sound.md#the-pixel-editor)).

## Sounds

Each sound has an id, a file (WAV or Ogg Vorbis, copied into `sounds/` by *Browse…*) and a volume.
Its tab plays it (*Play*, *Loop*, *Stop*), shows its **waveform** and the **Volume** as a slider.
**Loop from** / **Loop to** (since 0.36; seconds into the file, 0 = its start / its end) are the part
a loop repeats when it plays as music or ambience: what comes before *Loop from* plays once, as an
intro. On the waveform the part is lighter, with its two ends to drag (Shift: finer); *Loop* plays
it as the game loops it, and *Whole sound* loops all of it again. **Caption**: what it sounds like (*Door creaks*, *Dog barks*; for music
the track's name), shown to players who turn on *Captions* (Options › Accessibility) while it plays,
translated like dialogs; empty for sounds that need none (footsteps, menu blips). Sounds are used by the *Play sound* and *Play music* actions, a map's
music, the game's built-in sounds (the *Sound* page) and scripts. See
[Art and sound › Sounds and music](10-art-and-sound.md#sounds-and-music).

![The village music's waveform: the loop from 6.4 s to the end lighter, its ends to drag](../images/editor-sound.webp)

## Fonts

Fonts the game can draw its texts with (TTF or OTF, copied into `fonts/` by *Browse…*). Choose
which texts use which font on the *Look & feel* page. Without fonts of its own a game draws with
the **fonts built into it** (since 0.37), smooth fonts under the SIL Open Font License 1.1 whose
licences exported games carry in `rustpg-LICENSE.txt`:

| Built-in font | For |
|---|---|
| **Alegreya Sans** (Juan Pablo del Peral, Huerta Tipográfica) | Windows and menus; its *Medium* weight for the HUD |
| **Alegreya** (the same) | Dialogs, speech bubbles and captions |
| **Cinzel** (Natanael Gama) | The game's name on the title screen |
| **EB Garamond** (Georg Duffner, Octavio Pardo) | Numbers, and the letters the others lack |
| **IM FELL English Italic** (Igino Marini) | The **map lettering**: the names on the map screen, the map's title there and the journal's pages ([Gameplay › Quests, journal, bestiary](09-gameplay.md#quests-journal-bestiary-and-dialog-log)) |
| **Noto Serif CJK** JP and SC (Adobe) | Japanese and Chinese, cut to the characters of the game's own texts (menus, windows, messages) |

Together they draw the game's own texts in all nine of its languages, Latin with every accent,
Greek and Cyrillic. A game's own texts in Japanese, Chinese or Korean need a font that has their
characters: the starter library's **Noto Serif CJK** has the common ones in four forms, Japanese
(JIS X 0208), Simplified Chinese (GB 2312), Traditional Chinese (Big5 level 1) and Korean (KS X
1001: every Hangul syllable of everyday writing and the Hanja). A role's own font comes first, then the fallbacks, then the
built-in fonts of the role, then ProggyClean (the old pixel font, as a last resort); a role without a font of the project
draws with its built-in fonts first and takes the fallbacks for the characters those lack (before the built-in CJK fonts). In a Chinese
translation a character both built-in CJK fonts have takes its Chinese form; among the project's
own fonts the first in that order that has a character draws it, so a game in Traditional Chinese
puts `noto_serif_cjk_tc` before the other CJK fonts in its fallbacks.

| Field | Meaning |
|---|---|
| **File** | The font file, relative to the project |
| **Pixel size** | For a pixel font: the size its pixels are drawn for (its grid, e.g. 12). Texts are drawn at whole multiples of it, so they stay crisp; 0 = a smooth font, drawn at any size |
| **Scale** | How big it is drawn against the built-in font (1 = the size the game asks for). Raise it for a font that looks small, lower it for one that looks big; a pixel font then snaps to its grid |
| **Baseline** | Moves the letters down (+) or up (-) by a part of the text size, for a font that sits higher or lower than the built-in one |
| **Licence** | The font's licence text (a file in `fonts/`): exported games carry it with the font, as most font licences (the SIL Open Font License, for one) ask |
| **Credit** | Who made it and under which licence |

Below the form a sample shows the font with Latin, Cyrillic, Greek, Japanese, Chinese and Korean
text, and how many characters it has. The fonts the project uses also become fallbacks of the
editor's own font, so its forms show those scripts too. The project check (Problems) warns when a text of the game or of one of
its translations has characters no font of the project covers (players would see empty boxes).

## UI skins

A UI skin restyles the game's windows and menus, the dialog box, the HUD and the toasts without
code. Pick the one the game uses on the *Look & feel* page; without one the game has its
built-in dark blue look. The example uses the **Leather** skin (since 0.37: dark tooled leather
in iron and bronze, painted), and the starter library adds **Wood**, **Stone** and **Classic** (the
built-in look as a skin, to copy and change).

Every part of a skin is optional: a part left empty keeps the built-in look, so a skin can change
just the text colours, or just the frames. **High contrast** (the players' *Options ›
Accessibility*) always shows the built-in high-contrast look instead.

**Pictures** are frames of a texture drawn as *nine-slices*: the four corners keep their size,
the edges and the middle stretch between them (or repeat, with *Repeat*), so one small picture
frames a window of any size. Each picture has a **Corner** (the corners' size in the picture's
pixels) and a **Pixel size** (screen pixels per picture pixel; whole numbers keep pixel art crisp,
2 = as the game's 16 px art is drawn). A painted picture is drawn smaller than it is (since 0.37:
a fraction such as 0.2 draws a 1024 px frame's 112 px corners 22 px wide), smoothly; give its
texture a *Scale* of 2 or more so it gets its smaller copies (mipmaps) and stays clean.

| Picture | Where |
|---|---|
| **Window frame** | Every window and menu panel: inventory, character, skills, journal, shop, crafting, map, pause menu, options, minigames |
| **Section** | A panel inside a window: the inventory's two sides in the character window (empty: the window frame; since 0.37) |
| **Dialog box** | The dialog and choice box (empty: the window frame) |
| **Name box** | A box for the speaker's name on the dialog box's top edge (empty: the name stays inside the box, as built in) |
| **HUD panel** | The panel with the hero's portrait and bars (empty: the window frame, or the built-in gold frame) |
| **Button**, **Button under the pointer** | Buttons, window tabs, close buttons; the second also marks the open tab |
| **Cursor** | The selected row of menus, lists and choices, and the selected inventory slot |
| **Toast** | The short messages at the top of the screen |
| **Around the HP / spell slot / experience bar** | Frames around the HUD's bars (the mana bar's parts draw the spell slots' pips) |

**Colours** replace the built-in ones where they are switched on: the panels' **background** and
**border** (for windows without a frame picture), the fills of buttons, the cursor and toasts, the
toast text, the texts (**Normal**, **Dim** for hints and descriptions, **Highlight** for the
selected row, **Disabled**, **Title** for window titles and the speaker's name, **Positive** and
**Negative** for good and bad news such as *enough coins* / *not enough*), and the HUD's
bars. **Colour names for dialogs** add names to the dialog colour codes ([Events › Message
codes](07-events.md#message-codes)): a skin that defines *ember* lets dialogs write
`{c:ember}…{/c}`, and a built-in name (*gold*, *red*…) can get another shade.

**Maps on parchment** (since 0.37) are the parts the map screen, the minimap and the journal are
drawn with ([Maps › Map screen](03-maps.md#map-screen-and-fog-of-war), [Gameplay › Quests, journal, bestiary](09-gameplay.md#quests-journal-bestiary-and-dialog-log)): the **Paper** (a seamless picture
repeated under the map; empty = plain paper of the paper colour, with a little grain), the
**Paper colour** (also the fill of symbols that cover what lies under them), the **Ink** (built in:
dark sepia) and the **Red ink** (the player's pin, the quests' flags and their names; the journal's open page, failed
quests and rolls, the player's answers), and the
**Map symbols**: the first frame of a sprite sheet whose frames hold, in this order, a tree, a
conifer, a bush, a rock, a well, a sign, a landmark, a grave, a tower, a windmill, a campfire, a
stall and a cave, drawn as they are (see-through round them; empty = simple shapes drawn by the
game in the inks). A star chart or a blueprint is another set of these. The starter library's
*Wood* and *Stone* skins have its parchment (`map_paper`) and its drawn symbols (`map_symbols`,
13 frames of 128 px).

Play (F5) shows it on the game's own windows. The project check (Problems) warns about a picture
without a texture, a corner larger than half its picture, and a project skin that doesn't
exist.

## Title screen and menus

The **Title & menus** page designs the screen players see first (*Title*) and the menu Esc opens
(*Menu*). Without settings both are the built-in ones.

At the top of the page the title screen is shown **as the game draws it** (at 1280 x 720, made from
the settings as they are, saved or not). What the title reads while it is drawn follows at once:
the logo and its place, the entries, the menu's side and panel, the darkening, the game's name.
Another background (a map, its tile or hour, a picture), skin or font makes the preview again half
a second after the last change (on the example that takes one to three seconds in a debug build).
It plays no sound and takes no keys; the pointer lights up the row under it. It shows beside a game
running in the Play tab too: each has its own look, fonts and language.

- **Background**: *A map* (empty = the start map) with the tile the **camera** looks at, the
  **hour** it shows (the clock stands still there) and **Drift** (the camera wanders slowly), or *A
  picture* (a texture drawn whole, covering the window).
- **Logo**: a texture drawn instead of the game's name, its middle at a place given as parts
  of the window (x 0.5, y 0.17 = centred, near the top) and a scale (pixel art: whole numbers).
- **Music**: empty = the background map's music. **Darken**: how much the background is darkened
  behind the menu (built in: 55 % over a map, 20 % over a picture).
- **Menu**: left, centre or right, on a panel or floating over the background.
- **Entries**: a list (empty = the built-in ones); move them up and down, remove them, and
  *+ Add* adds *New game*, *Continue*, *Load game*, *Options*, *Achievements* (shown only when the
  game has achievements), *Credits* and *Exit* to the title screen;
  *Resume*, *Photo mode*, *Save game*, *Load game*, *Options*, *Achievements*, *Credits*, *Save and
  quit* and *Quit* to the pause menu. A **custom entry** has a label (translated like dialogs), a
  line under it, and the script function it runs. In the pause menu, the menu closes and the
  function runs as from an event (dialogs included). On the title screen, the title stays: what the
  function does at once (variables, sounds, a toast) happens, and a dialog, a question, a number asked,
  a picture or *Scroll text* it opens lies over the title and is read and answered there. When it is closed, and after a
  *Wait*, the function's next action follows. Some actions need a game that runs and are **skipped** on the title screen: the
  log (and the Play tab) says which, and the function goes on with its next action. They are what walks somebody (*Move*, *Move
  route*, *Patrol*, *Walk to tile*, *Walk up to character*, *Rush to*, *Fall*, *Climb out*), *Teleport*, *Sleep*, *Let time pass*, *Pick a pocket*, *Use a thing from afar*, *Short rest* and
  *Long rest*, *Start fight*, *Cast spell*, *Aim*, *Fly effect to point*, *Damage around player*, *Damage area*, *Put out fires*, *Expose to
  poison*, *Start timer*, *Autosave*, *Turn hostile*, *Send home*, and the windows of play (*Open shop*, *Open crafting*, *Open companion window*, *Open world
  map*). A cut-scene plays without its skipped actions. The example's title screen has a custom *Credits* entry that runs
  `roll_credits()`, which rolls its credits up the screen with `scroll_text`.
- **Credits** (on the *Game* page): the text of the Credits page, which a menu with a *Credits* entry shows (scrolling
  with Up / Down or the wheel). It is translated like dialogs.
- **The SRD's content in the game** (on the *Rules* page): the game uses SRD races, backgrounds or stat blocks; the Credits page
  then ends with the SRD's attribution and `srd_attribution()` returns it (the example's
  `roll_credits` shows it through a `{credits_srd}` text variable). The project check asks for it
  when the project has SRD content ([The SRD 5.2.1 rules](19-srd-rules.md#the-licence-what-your-game-needs)).

**F5** plays the game from its real title screen. The project check (Problems) reports a missing map,
picture, logo, music or script function, a title screen without *New game*, and a *Credits* entry
without credits text.

![The example's title screen: Emberbrook's market square at dusk under its logo](../images/game-title.webp)

## Quests

The quest editor describes a whole quest in one place: who gives it and when, what the giver says,
each step, and the rewards. The game plays it by itself: the giver needs no triggers.

![Pest Control's tab: who gives it and where Tilda stands, how it starts, the rewards, and each step with where its giant rats are](../images/editor-quest.webp)

**The quest in words.** At the top of a quest's tab the quest is told from what the project
holds, with a summary line ("Given by Elder Rowan · after The Strange Lights · 3 steps · 25 x
Coin, 300 XP"):

- **Who gives it**: the giver's character and **where it stands** (map and tile; a click goes
  there and selects it), or what starts a quest without a giver (the events and script lines,
  each a link).
- **How it starts**: when the giver offers it (its *Offered when* conditions, the quest it comes
  after), what it says first and the question with its answers.
- **Steps**: each step's journal line, how it is done, and what it wants **counted on the maps**:
  for an item, where it lies (on which map, in which chest), who sells or drops it; for a talk,
  where that character stands; for *defeated*, how many of the character are placed and brought
  by spawners, on which maps; for a flag or variable, every place that sets it, and when that is
  a script function run when a character is defeated (Tilda's giant rats: `rat_defeated()`),
  those characters counted too. Its marker and where it points. A line that names a place is a
  link there.
- **Rewards** and **before and after**: the quests it follows and those that follow it (offered
  once it is done, or started by it).
- **What could go wrong**: a giver nobody placed, a step whose item, character or marker doesn't
  exist, an item nothing gives, a flag nothing sets, too few monsters, a quest nothing starts, and
  what the project check found for it.

**Add a step** (with its journal line), and each step's **Up** and **Remove**, keep a step's
journal line, marker and *Done when* together (in the form below they are three lists); a new
last step of a given quest is done by talking to the giver again. A quest made new has no steps
yet (and a giver's lines to offer it): pick its **Giver**, then *Add a step*, and it can be played
through, the giver offering it and taking it back. Under the steps, **Step N is done when the
player has** a number of an item (picked from the project's items) and **Set** make that step move
on as soon as the player carries them (the form's *Done when › these conditions hold › Has item*;
it replaces how the step was done).

**Quest:** an id, a **title** and a **description** (shown in the journal).

**Giver and offer**

| Setting | Meaning |
|---|---|
| **Giver** | Who offers the quest when talked to: a placed character's name (just that one, e.g. `ida`) or a character definition (every character placed from it). Its list offers the characters placed on the maps first (*tilda  (placed, merchant_f)*), then the definitions; a name that is neither is shown as *missing*. Empty: Quest actions and `start_quest()` start it, as before |
| **shown as** | The giver's name in the quest's dialogs (empty: its character's name, which may be a generic one such as *Merchant*) |
| **Offered when** | Conditions (as in triggers) besides not being started yet. A **follow-up** quest has *Quest › completed* with the first one |
| **Offering it** | The giver's dialog boxes, the **question** with its two **answers** and what the giver says **after accepting** and **after declining** (the quest is offered again next time). Without a question the quest starts after the lines. `{player}`, `{sir\|madam}`, `{speaker}`, `{speaker:sir\|madam}` and `{var}` work as in dialogs |
| **Goes on when its giver dies** | Off (the default): when the giver dies and nobody else gives the quest, it is **cancelled** (since 0.46): out of the open quests, no rewards, and it can't be begun any more. On: it stays open, for quests that somebody else ends. The quest's tab says under its giver what a death would do |

**Steps:** one card per step, in order. A step's text is its objective in the journal
(`{name}` shows variable `name`, e.g. "Defeat giant rats ({pest_rats}/5)"). It is **done when**:

| Done when | |
|---|---|
| **the player talks to…** | a character (a placed name or a definition; empty = the giver, e.g. "Return to Elder Rowan"): it says its lines (*shown as* its name), then the step is done. **Only when** takes conditions, e.g. *Has item* for a hand-in (take the item with a *Take item* action when the step is done); **until then, leads to** is where the marker points while they don't hold (what to fetch or make first: the cart with the flour, the oven), the character's place (*Leads to*) once they do |
| **the player reaches the marker target** | the player enters the zone, or interacts with the character or prop named under *Leads to* |
| **these conditions hold** | checked all the time: has an item, defeated so many, a variable or flag, another quest… The whole party counts (*since 0.44*, the members on the hero's map): *Has item* adds up what the hero and the members carry (coins are the party's purse anyway), and *Proficient in*, *Knows spell*, *Player level*, *Has class*, *Is attuned*, *Passive check* and *Has feat* hold when the hero or any member meets them; the others read the world as before |
| **triggers or scripts move it on** | the *Quest* action or `advance_quest()` and friends, as before |

Each step can also **lead to** a place: a map and the name of a placed character, prop or zone
there, for its **quest marker** ([Gameplay › Quest markers](09-gameplay.md#quest-markers); a talk
step's character gets one anyway when it is on the map). **The giver says meanwhile** is the
giver's line while the step is current. **When the step starts** and **When it is done** take
actions, as in triggers: *Run script* for anything a script does, *Give item*, *Set flag*, *Set
active*… After the last step the quest is completed.

**Quest objects**: placed items, props and characters that only exist for the quest (a map and
their name there), e.g. the raided cart and its flour sacks, or a lost locket. They are hidden
until the quest is started, then there once while it is active: taken items stay taken. One the
player never saw stays hidden once the quest is over. The project check reports an object that
isn't placed under that name.

**Rewards**, given when the quest is completed, whatever completes it: items with counts,
**experience** (with experience and levels on), and **also** any actions (an *Ability check* for
a haggle, like Tilda's in the example). The
starter library's script function `quest_thanks()` (*Run script*) makes the giver like the player
more: it runs with the giver as `self`, as do the steps' actions while the giver is on the map. The
journal shows the giver and the rewards.

A character offers its quests **after** its own *Interact* triggers (a first greeting, a shop's
welcome), not while it lies in bed; one with a quest to offer has a **!** over its head. The
character's *Used by* lists the quests it gives.

Triggers and scripts still drive quests too: the **Quest** action (*start*, *advance to the next
stage*, *set stage*, *complete*, *fail*), the **Quest** condition (*not started*, *active*,
*completed*, *failed*, *cancelled*, *active at stage*, *at stage or later*) and the quest script functions. The
steps' actions and the rewards run whichever way a quest moves on. See
[Events › A quest](07-events.md#a-quest).

## Spells, recipes and achievements

A **spell** has a level (0 = a cantrip), school, casting time (action, bonus
action, reaction or minutes), range (self, touch, feet, sight), an **area** (sphere, cylinder, cube,
cone or line and its size), components, a duration in rounds with **concentration** and **ritual**,
the **classes** whose list has it, **story only** (only events and scripts cast it), its **parts**
(what it does, in order: a spell attack or a saving throw, then damage and healing by slot level as
`1:1d10,5:2d10` with `MOD` for the spellcasting modifier, temporary hit points, a condition, the
number of targets, a boon or bane, light, unlocking, *ends* conditions (the first of those ticked
the target has: Lesser Restoration, Protection from Poison), a magical contagion, every curse (*Remove Curse*, *Greater Restoration*), a script function `(caster, x, y, slot)`), its
**look** (a projectile, an impact effect (a sprite sheet) and its scale or an [animation](#animations), a sound) and an icon.

A condition, a boon or a bane that lasts **one round** (a part's *Rounds* 1, or a spell of one round or without a duration) ends
when its **Until** says (since 0.45): *Source end*, the default, holds through the caster's next turn (the SRD's *until the end
of your next turn*: Color Spray), *Source start* ends as that turn begins (*until the start of your next turn*: Shield, Ray of
Frost), *Target start* and *Target end* go by the next turn of the one who has it. Of several rounds it only says whose turns
are counted. The class actions and hits that give a condition (Turn Undead, Stunning Strike), a stat block's save actions and
its attacks' effects have the same field.

What a target that **makes** the save gets stands after an **On save** part (since 0.45: *Flesh to Stone*, *Ray of
Enfeeblement*); an **Only** part's *Hp over* is for those with more hit points than that (*Power Word Stun*).

More parts and fields since 0.45: **Ends** says what ends the spell on a target before its time, *damage* or *another's action*
(*Sleep*, *Hypnotic Pattern*); **Spares** names the creature types that always make its saves (*Flesh to Stone*: constructs);
**Repeat**'s *Saves that decide* asks for so many of a kind (*Flesh to Stone*, *Contagion*: 3); a **Lasting**
area *Acts at the end of a turn* instead of at its start (with *repeat* also on whoever enters it: *Moonbeam*, *Grease*), and with *Rolls* the spell's later uses move it (*Flaming Sphere*).
**Moved (with Again)** moves the whole area by so many feet with the spell's *Again* (*Moonbeam*: 60) or turns a line from the caster (*Gust of Wind*);
**Acts on whoever comes in** says whether being pushed, thrown or pulled into the area counts as entering it (*However they come in*, the usual), only walking
in does (*Only walking in themselves*: *Spike Growth*, "moves into or within") or coming in does nothing (*Not on coming in*: *Stinking Cloud*).
*moves* lets a cloud drift away from the caster each turn, as it does a wall; **Nobody sees through it** is for a wall that can be walked through (*Wall of
Fire*); **Gone after damage in all** ends it after so much damage dealt (*Guardian of Faith*: 60).

More parts, each for one sentence of a spell's text (since 0.45):

| Part | What it is for |
|---|---|
| **Area grows** | The radius is so many feet more for each slot level above the spell's own (*Fog Cloud*: 20). |
| **Raise max HP** | The hit point maximum and the hit points rise by the dice for the spell's duration (*Aid*, *Heroes' Feast*). |
| **Short rest** | The targets have a short rest's benefits, each once until its next long rest (*Prayer of Healing*). |
| **Save of** | Creatures of these types, or of this size and larger, *fail* the save, or make it with *disadvantage* or *advantage* (*Blight*: plants fail). |
| **Escape** | The spell's condition ends when the target's action, a Strength (Athletics) check against the spell's DC, breaks free (*Entangle*, *Web*). |
| **Willing** | One of the caster's side lets it happen and makes no save (*Calm Emotions*). |
| **Seen** | Nothing happens to a target that can't see it (*Hypnotic Pattern*). |
| **Near first** | The other targets are within so many feet of the first, not of the caster (*Chain Lightning*: 30). |
| **Only at whom the caster sees** | "A creature you can see": one the caster can't see is no target ("You can't see them") and is left out of an area (*Hold Person*, *Bane*). With *Teleport*, since 0.48: only to a place the caster sees (*Misty Step*), as the next part says it. |
| **Only at a place the caster sees** | "A point you can see", "an unoccupied space that you can see": the tile aimed at, the middle of an area. Refused ("You can't see them") while the caster is blinded, into darkness or fog, and behind walls, tall props or a shut door; an open door or a low thing (a counter, a fence) lets sight through (*Call Lightning*, *Guardian of Faith*, *Mass Cure Wounds*). Whom the area takes may be unseen, other than with *Only at whom the caster sees*. *Cast only*: used again on a later turn the place may be unseen (*Arcane Hand*). Since 0.48. |
| **Not on the caster** | The caster is no target and their own area doesn't take them (*Entangle*, *Warding Bond*). |
| **Lasts longer from a higher slot** | So many rounds from a slot level on, and the slot level from which the spell needs no concentration (*Hex*, *Dominate Person*, *Bestow Curse*). |
| **Reach** | Its range by the caster's level (a cantrip) or the slot's (*Spare the Dying*: 30 ft at level 5, 60 at 11, 120 at 17). |
| **Later** | More damage at the end of the target's next turn, once and without another save (*Acid Arrow*, *Vitriolic Sphere*). |
| **Leaps** | On two equal damage dice it leaps to another foe within so many feet (*Chromatic Orb*). |
| **Breached** | The parts after it act where a broken section of the spell's wall stood (*Wall of Ice*); a **Lasting** wall has *Hit points a ten-foot section*, their armor class, and what they are immune and vulnerable to. |
| **No return** | Whom the spell holds *Apart*, out of the world, stays away for good when it is of these creature types and the caster concentrated for the whole duration (*Banishment*). With **At once** nobody waits for that: whoever fails the spell's saving throw is gone for good there and then, without a body and with everything it carried, and counts as defeated (*Imprisonment*; without creature types every creature). The hero, party members and those who can't die stay. |
| **Ignites** | Objects of cloth or wood start burning: those in its area, the one its bolt is aimed at, the one its ball of fire is rolled against (*Fireball*, *Fire Bolt*, *Flaming Sphere*; since 0.46). *Hurts every object in its area*: they take the spell's damage too (*Meteor Swarm*). |

More fields: an **Attack**'s *Half damage on a miss*; **Again**'s *One thing at a time* (*Arcane Hand*) and *Once its target is down* (*Hex*: only then, on a later turn, on a new creature; *In the turn it fell already*: *Hunter's Mark*); a **Push**'s *Feet more per point of the modifier*; a
**Mode**'s *From slot level*; **Only**'s *Up to size* and *Only one it holds*; **Ends**' *Its own side is hurt*. More buffs: *Commanded* (a word of *Command*),
*Indifferent*, *Interposed* (half cover against one foe), *Attacks on* (disadvantage against the caster), *Falters* (a save each turn or only the Dodge
action), *Check loss* (dice off ability checks), *Quarry* (in a *Mark* part: found with Advantage) and *Burning* (on fire until it is put out: in an attack's
or an action's *after*, or a weapon's *On hit*).

A **Buff** has *Dice by slot level* (*Magic Weapon*: 1, 2, 3; *Conjure Minor Elementals*: 2d8 to 7d8), and **Kill** *To 0 hit points instead of dead*.

**Repeat** has *Its own damage dice* where they are not the spell's first (*Weird*: 5d10) and *Damage only, no save* (*Ensnaring Strike*). Two more buffs:
*More max HP*, and *Confused*, which rolls *Confusion*'s d10 at the start of each turn.
Since 0.46: **Mend** (a point of rust off the target's gear, or a damaged object beside it whole), **Repeat**'s *Skill* and *DC* (a check instead of the save, *Maze*: Investigation, 20), **Shape**'s
*Types* and *Not* (which creatures it may become), and a **Script** with a range in feet is aimed at a tile. Buffs:

| Buff | What it does |
|---|---|
| **Apart** | Out of the world for the others: nothing passes between it and anybody else, either way (*Etherealness*, *Maze*, *Resilient Sphere*). |
| **Blinks** | A d6 at the end of each of its turns in a fight: on 4 or more it is *Apart* until its next one. |
| **Harmless** | It makes no attacks and casts no spells (*Gaseous Form*). |
| **Skill advantage** | Advantage on checks of one skill (*Thaumaturgy*'s voice: Intimidation). |
| **Check floor** | The d20 of checks with an ability counts at least so much (*Glibness*: Charisma, 15). |
| **Carries** | So many pounds more to carry (*Floating Disk*: 500). |
| **Disguised** | Those hostile only for a faction's standing or a grudge leave the hero's party alone, unless their passive Investigation reaches the spell's DC. |
| **Truthful** | Its Deception fails in a contest (*Zone of Truth*). |
| **Natural weapon** | Its Unarmed Strikes deal these dice, with its spellcasting ability if that is better (*Alter Self*). |

**Advantage** has *Only* (the abilities it counts for: *Gaseous Form*'s Strength, Dexterity and Constitution).

A poison's *An action wakes a sleeper* is for *Essence of Ether* and *Spider's Sting*. A class action may name what pays
for it when its own uses are gone (*Used up: paid from*: Intimidating Presence from *Rage*).

**Then a save** asks whoever took the spell's damage for a saving throw that takes nothing off it: the parts after it are for
those who fail (*Heat Metal*: Constitution, then the disadvantage). With *Drops the metal it holds* one that fails drops the metal weapon in its hand
and is spared the rest, unless it wears metal armor. **Repeat**'s *Stays after the full duration* makes the condition last for good
when the caster concentrates for the spell's whole duration (*Flesh to Stone*); its *Save again when hurt* asks for the save whenever the
target takes damage, with *Not at its turns* only then (*Dominate Person*). **Ends**' *Only from the caster's side* counts only damage
the caster or its allies do (*Charm Person*), and **Save**'s *Advantage in a fight with the caster* is for "if you or your allies are fighting
it". Damage parts that follow each other are one hit of their sum (*Flame Strike*: fire and radiant). A feature's or trait's *Condition immunity* can
hold only *Only while raging* (Mindless Rage).

**Lower max hp** takes hit points off the target's maximum on a failed save: *As much as the damage taken* from the parts before it
(*Harm*; *Only damage of type* counts one kind), or dice, and *Never below* a number (*Harm*: 1; 0 = down to nothing, and the
target dies). It comes back with a long rest, or through a **Cure** part with *Gives back lowered maximum HP* (*Greater
Restoration*); the buff **Max hp kept** keeps it from being lowered (*Aura of Life*).

**Targets** with a count of 0 takes any number (*Mass Heal*); with an **area** it takes so many in it of the caster's choice: foes for a spell
that harms, else friends (*Slow*: 6; *Weird*: 0). **Heal**'s *Divided among them* makes its dice one amount for all of them (*Mass Heal*). A **line**'s
*Width* is 5 feet when 0. New buffs: **Save bonus** (a number on saves, all or one ability's), **One attack** (the Attack action
gives one) and **Somatic fails** (a chance that a spell with gestures fails), all three *Slow*'s (since 0.45).

A spell with an area shows it at the top of its tab (since 0.36): the tiles it covers drawn on the
game's isometric grid, with the caster (the blue ring) and the tile it is aimed at (outlined), as
*Range* and *Area* are changed below. They are the tiles a fight hits: a sphere or cylinder of a
spell with range *Self* lies around the caster, one cast at a distance around the tile aimed at; a
cube of a *Self* spell stands in front of the caster; cones and lines start at the caster toward the
aim. A click on a tile aims there (a cone or a line turns toward it, a sphere moves onto it; one too
far for the range is said in red), **Straight ahead** aims it as at first: ahead, as far as the
range reaches but just past the area, so a Fireball at 150 ft is drawn near enough to see.

![Fireball's tab: its 20 ft sphere on the isometric grid, aimed straight ahead of the caster](../images/editor-spell.webp)

Spells, recipes
and achievements belong to the game systems they drive: [Spellcasting](09-gameplay.md#spellcasting),
[Crafting](09-gameplay.md#crafting-cooking-and-blacksmithing) and
[Achievements](09-gameplay.md#achievements).

## Animations

![The Fire animation on its stage, above its form](../images/editor-animations.webp)

An animation is what shows where something lands: a sword's hit, a spell's impact, a potion
drunk, a class action. An animation (`defs/animations.ron`) is built from four kinds of
parts, each at a moment in seconds from the start:

- **Cels:** frames of a sprite sheet (all, or first to last) at a speed, played once or more,
  with an offset from the point it plays at (the middle of the target's body), a size, a turn and
  an opacity. *Additive* adds its light to what is under it (fire, sparks). *Light* puts a light
  around it. *Moves to* makes it move, grow, turn and fade to other values over its time.
- **Particles:** an emitter sends a number of them at once or over a time, from a point or an
  area, in a direction with a spread, at a speed (some slower at random). Each lives a while,
  shrinking and changing colour, pulled down by gravity (negative: they rise like flames).
- **Flashes:** the target's figure shines in a colour, or the whole screen flashes (players can
  turn screen effects off).
- **Sounds** at their moments.

An animation's tab shows it at the top on a **stage**: a straw target dummy with the animation
played over it the way the game draws it, twice as big (the cels' frames, the particles, a
flash tinting the dummy or the whole stage). *Play*, *Pause*, *From the start* and *Loop*; beside
them a **strip of time** with a row for each kind of part (pictures, particles, flashes, sounds:
a bar for what lasts, a mark with its name for a sound); click or drag on it to look at a
moment. While it plays, its sounds are played as the playhead passes their marks (since 0.36).
The parts are edited in the form below (each list with *+ Add*); a change shows on the stage at
once.

Where they play:

| Where | Field |
|---|---|
| A weapon's hits in turn-based fights, on the target | the weapon's *Hit animation* (item form) |
| A stat block attack's hits (monsters) | the attack's *Hit animation* (*on a hit*) |
| An item used (a potion), on whoever uses it | the item's *Use animation* |
| A spell's impact | the spell's *Look › impact*: an animation id in place of a sprite sheet |
| A class action (Rage), on whom it is used | the class feature's action (`anim`; the agent server or the file) |
| Events and scripts | *Play effect* and `effect("id", x, y)` take an animation id in place of a sprite sheet |

The starter library has **slash** (on the slashing weapons), **fire** (Fire Bolt), **ice** (Ray of
Frost), **heal** (Cure Wounds, the healing potions), **thunder** (Shocking Grasp) and **buff**
(Heroism, the potion of heroism, the barbarian's Rage). Animations are assets: they go to the
library and into packages with the textures and sounds they use.

## Common events

A **common event** is a list of actions with a name, kept once and used in many places: a reward
routine, a shop greeting, a scene several characters start. Its form has the same action editor
as a trigger, and **Runs**:

- **Only when called**: the action *Call common event* (in any trigger, a quest's steps or
  rewards, another common event) runs its actions right there, as if they stood in that list, with
  the caller's *self* (so `self_name()` and `"self"` targets mean the caller); a script calls it
  with `call_common("id")`.
- **Parallel while flag**: while the flag is set, its actions run again and again beside play, in a
  queue of their own (put a *Wait* in it; it doesn't run down while a window or dialog is open); clearing the flag stops it at once. For a clock that
  ticks, a rain dance, a bell every minute.
- **Autorun while flag**: while the flag is set, its actions run whenever no other event is
  running, and the player waits for them. Clear the flag in its actions to end it, or it starts
  again. For a scene that should begin as soon as something happened, wherever the player is.

Parallel and autorun events run on every map (not on the title screen) and start from the top
again after loading a game. Renaming a common event fixes every *Call common event*, and assets
sent to the library take the common events they call along. The example's quests share one:
`quest_reward` (the hero cheers, and the giver likes them more), called by the rewards of seven
quests.

## Cut-scenes

A cut-scene is made on a timeline: tracks for actors, the camera, dialogs, sound and the screen,
each with actions at moments in seconds. Its tab shows the timeline above its form; its map is
shown beside it with everyone where they are at the playhead, and *Play from here* plays it in
the Play tab from the playhead. [Events › Cut-scene
timelines](07-events.md#cut-scene-timelines) describes them. Cut-scenes belong to the project's
story: they aren't sent to the asset library.

## The game's settings

The game's own settings are pages under *Game* in the Project browser, each a tab: **Game** (its
name, where it starts, credits), **Hero & party** (the player's character and
portrait, the character creator, the bag, the party's size and how it is built (the step *Your party*: [Gameplay › Building the party](09-gameplay.md#building-the-party)), companions, levels), **Rules** (the SRD's options,
magic), **World** (the day's length, the hour new games start at, factions and what killing one of theirs costs, the maps' titles),
**Look & feel** (the UI skin, fonts, dialog portraits, emotions, facings, the shadows' softness in
the world drawn in three dimensions, the sign on a long map change), **Title & menus** (the
title screen, the pause menu, the action bar), **Sound** (the game's own sounds, battle music),
**Languages** ([Languages](12-languages.md)), **Scripts & plugins** (hooks and plugins) and
**Publishing** ([Publishing](14-publishing.md)).

**Where the game starts** (at the top of *Game*): the start map picked from the maps and the spawn
point from that map's spawn points, the place shown on a picture of the map (the start gold, the
map's other spawn points framed); *Show the map* opens it. A start map without that spawn point
offers *Add a spawn point*. **Hooks** (on *Scripts & plugins*, under the plugins): every moment the
engine calls script functions at, each with what it is and what its map holds; the functions it
runs, each picked from the project's script functions, with its priority, on or off, earlier or
later among equal priorities, and *Take out*; **+ Run a function** adds one, **+ New function**
writes a function for that hook into `scripts/hooks.rhai` (what its map holds as comments) and runs
it there (not while `hooks.rhai` is open in a tab with changes not saved: a toast says to save it
first) ([Scripting › Script hooks](08-scripting.md#script-hooks)). The raw lists are under *Show
all fields*.

**Find a setting**: the search field at the top of every page (and *Settings › Find a setting*)
finds a setting on any page by its name, by what its help says or by the group it is in, down to
the fields inside a setting (the title screen's logo, the SRD's *Camp item*). Each hit says its page
and group; a click (or **Enter** for the first) opens the page, unfolds the groups on the way,
scrolls to the field and frames it for a moment. A setting for advanced use switches *Show all
fields* on. It finds the fields of the definitions' forms too (*Items › Basics*, *Props ›
Shape*), after the settings that fit as well (see *Working with definitions*). What the pages hold:

| Setting | |
|---|---|
| **Project** | Name; start map and start spawn; inventory slots; the clock's **day length** (real minutes per in-game day, default 24; 0 = time stands still) and the hour **new games start at** |
| **Player character** | The character definition the player is, and the **player portrait** |
| **Character creator** | Whether it's shown at a new game, the player character's sex (*Player chooses*, *Always male*, *Always female*), the default name, the playable models and the default model per sex (the colour rows come from the models' colour features), the **ability score** methods (standard array, point buy, 4d6) and the **starter store** (a character whose shop stock a new hero buys gear from with the class's starting gold; the example's *Outfitter*) ([Characters › The player](06-characters.md#the-player-character-and-the-character-creator)) |
| **Dialog portraits** | Show the speaker's portrait in dialogs (on by default) |
| **Eight facings** | Characters walking diagonally are drawn turned diagonally (on by default); off, they show the four facings only (fewer poses to render) |
| **Rules (SRD 5.2.1)** | The ability scores and proficiencies a new hero starts with (until the character creator sets them; *Standard array* = 15 14 13 12 10 8), and whether checks show a line on screen ([Gameplay › Rules](09-gameplay.md#rules-srd-521)); *Survival and travel*: *Food and water* and *Forced march* (both off by default; the carrying capacity always counts: [Gameplay › Survival and travel](09-gameplay.md#survival-and-travel)); *Camp item*: what *Make camp* needs in the bag (`bedroll`; empty = nothing); *Upkeep of vehicles*: whether vehicles cost their upkeep (off by default; [Gameplay › Mounts and vehicles](09-gameplay.md#mounts-and-vehicles)); *Multiclassing*: whether a level-up may go to another class (on by default; [Gameplay › Multiclassing](09-gameplay.md#multiclassing)) |
| **Magic** | *Spells tab for every hero* (else only casters and heroes who know spells see it); spells use slots since 0.30 |
| **Experience and levels** | On / off, the highest level (up to 20), **Hit points per level** (*Average*: the hit die's average, or *Rolled*: the die, each plus CON); the SRD's XP table is shown ([Gameplay › Experience and levels](09-gameplay.md#experience-and-levels)) |
| **Game sounds** | The sounds the game plays by itself: pickups, attacks, hits, dialogs, doors |
| **Script hooks** | Script functions the engine calls to change what it does: a hit's damage, healing, item use, experience, levels, prices, crafting, entering a map, a new game, saving, loading, opening menus, status effects; hook, function and priority ([Scripting › Script hooks](08-scripting.md#script-hooks)) |
| **Languages** | The language the game is written in, translations, *Play-test in* ([Languages](12-languages.md)) |
| **Title screen** | What players see first: the background (a map, with the tile the camera looks at, the hour and a slow drift, or a picture), a logo, the music, how dark the background gets, the menu's place, and its entries ([Title screen and menus](#title-screen-and-menus)) |
| **Pause menu** | The pause menu's place and entries |
| **Action bar** | The action bar's entries outside fights, in order (built in: Use, Cast, Class, Rest, Sneak, Party; custom entries run a script function; [Gameplay › The action bar](09-gameplay.md#the-action-bar)) |
| **Credits** | The text of the Credits page |
| **Look** | The **UI skin** of the game's windows, menus, dialog box and HUD; *Built in* = the dark blue look ([UI skins](#ui-skins)) |
| **Fonts** | Which font the **windows and menus**, the **dialogs** (and speech bubbles, captions), the **HUD** (bars, the action bar, toasts, clock, damage numbers), the **title** (the game's name on the title screen), the **map lettering** and the **numbers** use; empty = the built-in fonts of the role ([Fonts](#fonts)); numbers without a font of their own use the HUD's. **Fallbacks**: fonts tried in order for a character the role's font lacks, before the built-in font (a Japanese font for a Japanese translation) ([Fonts](#fonts)) |
