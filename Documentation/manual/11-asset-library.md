# 11. The asset library

The **asset library** is your own collection of ground materials, scatter sets, textures,
sounds, items, props, characters, structures, spells and recipes, shared by all your projects. Build something
once, use it in every game.

## What's in it

The library is filled from the **starter asset library**, a pack of its own for each version
([Getting started › The starter asset library](01-getting-started.md#the-starter-asset-library)):
the first time the editor opens a new, empty library it installs the starter library it has into
it, as it installs any pack; with none at hand the library starts empty and the Library tab offers it
([Updating the library](#updating-the-library)). The
**starter set** holds all of the example
game's art (the village's buildings and some 60 props, its villagers, children and animals in both
sexes, goods, recipes, sounds and music, structures, its ground materials and scatter sets) plus the
**desert, mountain, city and dungeon** pieces of the former tilesets (materials such as oasis
water, hardpan, frozen lake, canal and plaza; walls, pillars and furniture as props), more characters (hero, elder, wizard
and sorceress, nomads, nobles, bandits, skeletons, elves, dwarves, orcs (and their chief), a troll, a dwarf
trader and an elven herbalist, a wolf, a bat and a ghost; the six races of the example; every humanoid in a male and a
female version) and more structures (town
houses, city walls, dungeon rooms). **Five landscapes** each have their props, ground, scatter sets
and structures: **snow** (snowy pines, snow-capped rocks, ice, frozen bushes, a snowman), the
**desert** (cacti, sandstone rocks and broken pillars, tumbleweed, a skull, dune grass, sandstone
tiles), **caves** (stalagmites, glowing mushrooms and blue crystals that give light, cave rock),
the **swamp** (reeds, lily pads, a dead tree, a fallen log, a mossy stump, bog mushrooms, mud) and
**dungeons** (rubble, broken pillars, a skull pile). The starter library
also includes the SRD's 160 spells that act in play (the example's with their icons; Fireball with its flying sprite sheet
and explosion), a **Locked Chest** (DC 12 to
pick), and
fonts: **Noto Serif CJK** for Japanese, Simplified Chinese, Traditional Chinese and Korean
(smooth, cut to the common characters: JIS X 0208, GB 2312, Big5 level 1 and KS X 1001),
**Fusion Pixel** in its Korean and Traditional Chinese forms
(pixel fonts that cover all of Chinese, Japanese and Korean) and **monogram** (a pixel font: Latin,
Cyrillic, Greek), and four UI skins: **Leather** (the example's, painted: dark tooled leather in
iron and bronze), **Wood**, **Stone** and **Classic** (the built-in look, to copy)
([Definitions › UI skins](05-database.md#ui-skins)).

**The new look's art (since 0.37).** The world's ground, buildings, interiors and nature are
painted for the smooth renderer: every **ground material** is a seamless texture of 1024 x 1024
at 4 texture pixels a world pixel (the liquids four animated frames of 512 x 512); the
**buildings** take wall, roof, base course, chimney, door and window pictures at 8 pixels a world
pixel from the textures named after them (`wall_plaster_cream`, `wall_fieldstone`, `wall_brick`,
`wall_timber_frame`, `roof_clay`, `roof_slate`, `roof_thatch`, `base_stone`, `door_plank`,
`window_casement`…; also `roof_shingle`, `chimney_brick`, `door_barn`, `door_double` and
`window_leaded` for buildings of your own), and every building has a stone base course but the
brick ones; the **wall blocks** of rooms and dungeons (plaster, timber frame, ashlar, brick,
rubble, rock, hedge, the window blocks; the thin plaster, timber frame and grey stone panels in
three pictures each, as three props: `plaster_panel_thin`, `plaster_panel_thin_b`,
`plaster_panel_thin_c` and their `_side` ones; mix them along a wall so it doesn't repeat), the
doors, rugs and carpet runners and the windows put on walls are painted at the same density; the **trees, bushes, rocks and plants** (and the earlier
pictures of props such as ore veins, now from their full-quality originals) are pictures at 8
pixels a world pixel, as large in the world as before; the props that were such pictures until
0.39 (barrels, pots, the keg, street lamps, candelabra, braziers, signs and the signpost, the lever
(its knob red when off, green when on), ropes, tombstones and grave crosses, the doors, the cave
entrance, the dungeon torch) are **3D models made from those pictures**, painted with them as the view saw them, their icons rendered
from the models (the wooden, arched and dungeon doors and the cave entrance lie flat on the floor
at exits, as decorations in the *Flat* layer: since 0.40 their models lie there on their backs; the signpost, the
lever, the dungeon torch, the candle stands, the broken pot and the four doors are modelled as real volumes since
0.42, with a thickness, by `scripts/art/props/solids.py`); the
rocks and crystals (boulder, small and cave rock, stalagmites, the purple and the blue crystal) and
the farm, village, cave and mine props (haystack, sacks, treasure pile, big cactus, cat basket,
scarecrow, toadstools, glowing mushrooms, bread oven, forge, beehive, campfire, mushroom patch, the
ore veins), the herbs and bushes (berry bush, feverleaf, bitterroot, moonpetal) and the library's
snow, desert, swamp and ruin props (snowy rock, ice block, snowman, frozen bush, cacti, desert rock,
pillars, swamp stump and log, bog mushrooms, rubble, skull pile, wall lantern, candle ledge, purple
arched door) are 3D models generated from their pictures, a model for each state that looked
different (the forge lit and out, a vein mined out, a herb picked); the **pines** (the big pine,
the young pine and the small pine with all their shapes, the snowy pine and the small snowy pine) and
the **reeds** are 3D models built by a script from their paintings (`scripts/art/props/trees.py`: the
painting itself on upright cards round the trunk, so from the front a tree shows its painted
outline, and tiers of branches cut from it that give the crown depth from above; a felled pine's
stump is a model of its own); the **oaks** (the big oak and the young oak with all their shapes, the
autumn oak) are built by the same script, their crown as clumps of leaves cut from the painted crown;
the **spruces** (*Spruce*, *Young Spruce*, with their stumps) are built from their paintings too (the painting on crossed half-cards, with a trunk); the other trees (birches, willows, the apple, palm and dead trees), the herb bush and the
tumbleweed stay pictures, as do the props that lie flat
(bones, animal skull, dune grass, snow drift, lily pads); and a
**Wooden jetty** lies flat over water. The rest is not in the new look yet: those assets are
**placeholders** ([below](#placeholders)). The figure kit's people and creatures were made finer in 0.37 (round limbs, hands and faces, the
shade of folds and hollows baked into the models, a fall when defeated), at the same size on
screen; their files take 77 MB of the library (33 MB before).
Four **demo figures** show the look the figures will be replaced by: realistic Meshy models of a
guard, a village woman, a troll and a giant rat (`demo_guard`, `demo_villager`, `demo_troll`,
`demo_rat`; the library's giant rats use the rat, its *Herb Woman* the village woman), with their clips down to a fall when defeated
([Characters › Demo figures](06-characters.md#demo-figures)).

Nothing comes into the library by itself afterwards: a newer editor's starter library brings its
new and changed assets (more assets, redrawn art, new animations, better values) only as an update
you look at first.

### Updating the library

The starter library is a **pack** like any other ([Packs](#packs)). When the editor filled your
library from it, it is listed there as the installed *Starter asset library*, *came with the
editor*. A library an editor before 0.41.0 filled is offered the starter library **whole** instead:
the editor says so once when it opens it (*Your asset library was filled by a version of R(ust)PG
before 0.41.0…*), takes the starter out of its list of packs (nothing else in it is touched) and the
Library tab offers it as a pack that isn't installed (*Take the one this editor has*): what the library
lacks comes in, your own assets stay, and starter assets you changed are replaced only if you choose
so (*Replace* for assets under the same id; *Keep*, the default, leaves them). When the editor carries a newer one, it **says so once** (a line in the status bar and a
toast, not a window: *This editor has the starter library X; your asset library has Y…*), and
**Update to X (this editor has it)** shows it as an update. A library without it offers it (*Take
the one this editor has*, or *Download it*: the file of this editor's version, checked against the
release's checksums), and afterwards a newer version of it like any newer pack. What a newer version would do is shown before
anything is done:

- **New**: assets your library doesn't have; they are added.
- **Updated**: newer versions of assets you never changed; they are replaced (definition,
  picture or sound, and the script functions they need).
- **Changed by you and in the pack**: assets you edited that the new version changed too. Your
  version stays unless you tick it.
- **No longer in the pack**: assets earlier versions had and this one dropped. Ticked ones are
  deleted. One that other assets in your library still use can't be ticked: it is greyed, with what
  still needs it. One that only other dropped assets use goes together with them (its box names them,
  and ticking it ticks them).

Before anything is replaced, what the update overwrites or deletes is copied beside the library
(`<folder>.bak-…`: the definitions, the script functions, the list of packs, the pack's own folder
and the pictures, sounds and models it replaces or deletes, with a `README.txt`); what was done names
the copy. To undo it, copy that folder's contents back over the library. Your projects aren't touched by it: *In this
project* on the same side then lists the project's assets that are older than the library's and
updates them, as one step (what you changed in the project stays unless ticked).

How it tells your edits from older versions: the library keeps what each version of a pack shipped
(`packs/<id>/history.ron`; for the starter library the editor knows every version it shipped since
0.41.0, `assets/starter_history.ron`); an asset that matches one of them was never changed by
you.

The library lives in `~/.local/share/rustpg/library` (Windows: `%LOCALAPPDATA%\rustpg\library`;
macOS: `~/Library/Application Support/rustpg/library`). `RUSTPG_LIBRARY` moves it. An installed
starter library file is `starter/starter-library.rpgpack` beside it.

## Placeholders

Since 0.37 R(ust)PG draws a painted, realistic world in the manner of the classic isometric
role-playing games, and the starter library's **ground, buildings, interiors and nature** are
painted for it. The rest of the starter library is not in that look yet. These assets are
**placeholders**, stand-ins kept as they were until their art comes **in a later release**:

- **characters, creatures and people**: the voxel figures of the figure kit, their pieces (hair,
  outfits) and the races' bodies, and the pixel dialog portraits;
- **held and worn items**: the item models in the hands and on the body;
- **props**: the 3D props (furniture, lamps, the candles on a table, the market stalls and their wares, crates, chests,
  gates…) and the small painted props of the first batch (doors, torches, lanterns, the campfire,
  the counter…);
- **item, spell and status icons**;
- **effects**: the spells' and blows' pictures and animations;
- and in the example, its pixel title logo.

The Library tab marks the starter library's placeholders with the word **Placeholder** beside the
name (and in an asset's close look): the 3D models, textures, characters, races, items, props,
spells and animations whose look is a stand-in. The tag `placeholder` behind the word is the
starter pack's, so **Tag** › *placeholder* lists them all. A library filled by an editor before 0.37 gets the marks with the starter library's update to
0.37. The four **demo figures** ([above](#whats-in-it)) are not placeholders: they show the look the
figures will be replaced by. A placeholder works in every way (it can be placed, held, worn, cast
and exported); only its look will change. When a later release brings its art, the library offers
it as an update ([Updating the library](#updating-the-library)), and a project keeps what it has
until you take the new version into it.

**Replacing a placeholder in your game today.** Your project doesn't have to wait: everything in it
is yours to change, and nothing in the library changes with it.

- **Your own 3D models**: *New…* › *3D model* › *from a file* takes a `.glb` (Blender, Mixamo,
  Meshy…) as a character's figure, a prop's model or an item's model; then point the character's
  *Model*, the prop's *3D model* or the item's model (*Another file…* in the item workshop) at it
  ([Characters › How characters look](06-characters.md#how-characters-look)).
- **Your own pictures**: icons and portraits are picture files of their own (since 0.42): *Draw…*,
  *Browse…* or *From library…* at the top of the item's, spell's, achievement's or character's tab
  ([Database › Icons](05-database.md#icons)); props' pictures on the map are textures: give the texture
  another *Image* (*Browse…*) or paint over it (*Paint*) ([Art and sound](10-art-and-sound.md#new-assets)).
  Assets taken from the library or a pack bring their icon files (`icons/…`) with them. A file replaced under its
  own name is used by everything that uses it.
- **Generate art** with your own Meshy account: 3D characters and creatures, item and prop
  models, item icons and portraits ([Art and sound › Generate art](10-art-and-sound.md#generate-art-with-meshy)).
  What you may do with what Meshy makes is set by Meshy's terms for your account.
- **Packs** of other creators ([Packs](#packs)), or your own: the Library tab shows each pack's
  licence and credit line before you take anything from it.

Whatever its source, the art's **licence** must allow what a game does with it: be shipped inside
your game for anyone to download (packed into its data file, its files made smaller on import), be
changed (recoloured, cut, scaled), and, if you sell the game, be used commercially; when it asks for
credit, the credit line goes into your game's credits (the Publishing page's *Packs in this game*
offers the packs' lines). To pass the art on to other creators in a pack of your own, its licence
must also allow handing it on as assets: some licences allow art in finished games only, not in a
collection of assets. The starter library itself is under the MIT licence, placeholders included:
your game may ship them.

## Taking assets into a project

![The Library tab: the starter library's spells filtered to level 3, all the project lacks ticked with Tick all shown, Fireball looked at closely, each marked Placeholder](../images/editor-library.webp)

The **Library tab** opens from **Assets › Asset library** (**Ctrl+L**), from **From the library…**
at the top of the Project browser, from **Add from the library…** on a kind's page (*Show all*:
it opens on that kind's assets) and from the Overview's *Ready-made assets*. It shows what the library
holds with a **picture** of each (an item's icon, a prop's picture, a character standing, a ground
material, a structure, a sound as a waveform's bars drawn from its name; only what is on screen is
drawn), by kind with how many of each (*All*, *Characters*, *Items*…), searched (names, ids and tags), with the pack each came from; what the
project has already is marked (a click opens the project's one). Three **filters** narrow it:
**Pack** (a pack installed, or *Your own*: what you sent from a project), **Licence** (as the packs
say) and **Tag** (the packs' tags and your own); *Any* shows everything again.

With a kind picked, its **own filters** follow, a row each, offering only the values the library's
assets of that kind have, with how many have each (a filter with many values, such as a monster's
challenge rating, is a list to open):

| Kind | Filters |
|---|---|
| Spells | Level (0 = a cantrip), School, Class, Concentration, Ritual |
| Items | Kind (weapon, armour, magic, used up, food, poison, tool, money, teaches a spell, seed, light, bag, furniture), Rarity, Magic (yes / no), Worn on, Weapon (simple / martial) |
| Characters | Challenge rating, Type (beast, humanoid, dragon…), Size, Hostile |
| Props | Does (holds things, locks, door, gives light, sat or lain on, gathered, farm plot, climbed, trap, building, counter) |
| Sounds | Sort (music, ambience, fanfare, effect: by the id's start) |
| 3D models | Piece for (hair, outfit…), Playable |
| Recipes | Station |

Filters picked together must all fit (*Level 3* and *Evocation*: the level 3 evocation spells), and
so must the search and the pack, licence and tag filters. The line under them says how many are
shown (*21 shown of 160 spells*). **Tick all shown** ticks everything shown that the project
doesn't have yet, also what is further down than the list draws; **Untick all** clears the ticks.
So all the spells of level 3 come into a game with *Spells › Level: 3 › Tick all shown › Add 21 to
the project*.

A click on an asset's picture **looks at it closely** beside the list: a large picture (a character
or a model turns, a prop's and an item's 3D model too, an item as it lies on the ground; a sound
can be played), the pack it is from with its version, author,
**licence** and **credit line**, its tags, what comes along with it (pictures, sounds, models, what
it uses, script functions) and *Add it to the project*. Tags of your own go on there (*Add the tag*;
or on everything ticked: *Tag them*) and come off with *TAG (take off)*; they are kept in the
library's `editor/meta.ron`.

Tick what you want and **Add N to the project**: they come with **everything they need** (their
textures, ammunition, keys, sounds, models and script functions), as **one step** of the
history: one undo takes all of them back. What the project has under the same id already stays as
it is and is left out (it says how many). What they need that the project has with identical
content is reused; a file name or id taken by something different gets a `_2` suffix, and all
references follow. Their texts' **translations** come along into the languages the project
offers (the starter library has German for all its assets), without replacing one the project has
([Languages › Translations from the asset library](12-languages.md#translations-from-the-asset-library)).
**Drag a picture onto a map** to put a character, prop, item or structure there: it comes into the
project with what it needs and stands where it was let go, as one step (an undo takes both back);
one the project has already is placed as the project's. Dragged onto the **Project browser**, any
asset comes into the project with what it needs.

A single asset also comes in from *New…* (*as one of the asset library*), and a problem about
something missing offers *Take it from the library* when the library has it.

## Putting assets into the library

**Send to library** in a definition's header sends it (with everything it needs) to the library;
**Share…** writes it as a pack file instead ([Packs](#packs)). What the library has exactly as it is
is skipped, and what it needs that the library has already stays the library's own (send that one
itself to change it there). When the library has the asset in another version, a window names it
and asks: **Replace them** (the project's versions take their place; what is overwritten is copied
beside the library first, as for a pack), **Add as copies** (beside the library's under new ids, such
as `axe_2`) or **Cancel**. The asset's translations go along from every language file of the project
(into the library's `lang/` folder), and packs carry them too. Library assets are always used as
last saved. To work on the library's own assets, open its folder as a project (*Open a project* ›
*A folder…*).

## Packs

A **pack** (`.rpgpack`) is the one way to share assets with other creators: a file with a title, a
version, who made it, a licence and a credit line, pictures of what it holds, and its assets,
script functions and plugins. The Library tab's **Packs and sources** side:

- Reading a pack, comparing it with the library, installing and updating it happen **beside the
  window**: the page says the step (*Reading the pack*, *Comparing it with the library*, *Writing
  what it brings*, a download's progress) and stays usable; **Stop** ends it before it writes (from
  then on it finishes, so nothing is left half-written).
- **A pack file** (*From a file…*, or dropped on the window) or one from a source is **shown before
  anything is installed**: what it holds, what in it runs (script functions, plugins), how much is
  new to the library, there as it is, or there under the same id but different, and for those the
  choice (replaced by the pack's, kept, or brought in as copies; what is replaced is copied beside
  the library first). The packs it needs that aren't installed are named.
- **Installed packs** are listed with what they brought and where from.
- **Sources**: a web address or a folder of packs with its index (*Add source*); each pack it offers
  can be installed or updated (downloaded, checked against its size and SHA-256, then shown as
  above). The first one is the **official source**, *R(ust)PG's own packs*: the downloads of this
  editor's release, whose `index.ron` offers the starter library of that version. It can be
  removed like any other; adding its address again brings it back.
- **Share…** in a definition's header (or *Packs › Share as a pack…* for several: the same window with
  the project's assets to tick, searched and by kind, starting with the definition in front) writes
  them as a pack, with what they need, under a title, version, author and licence, into a folder
  (*Browse…*), and lists it in the folder's `index.ron`: the folder is a source as it is, or uploaded
  anywhere.

AI agents do the same with `pack_list`, `pack_look`, `pack_install`, `pack_share`,
`pack_source_add`, `pack_source_remove` and `pack_to_project` ([AI agents](13-ai-agents.md#packs-and-sources)).

An asset taken from a pack remembers it, and the Publishing page lists the packs in the game with
their licences and credit lines, to put into the game's credits ([Publishing](14-publishing.md)).

There is one file kind: a plugin shared on its own and the starter library are packs too (the
release's `rustpg-starter-library-X.Y.Z.rpgpack`). Packs written before 0.41.0 (pack format 1, and
0.35's asset packages, `.r2dplugin` plugin files and `.r2dlib` starter library files) are refused
with one message ([Older projects](01-getting-started.md#older-projects)).

## Plugins

The library also keeps **plugins** (its `plugins/` folder): add-ons a project uses without copying
them in ([Plugins](18-plugins.md)). The *Scripts & plugins* page adds them to a project. The starter library brings four: a calendar,
hard mode, a minimap and damage-number styles ([The starter plugins](18-plugins.md#the-starter-plugins)).
A newer starter library's update brings newer versions of them with it.

## The SRD 5.2.1 data

The starter library's races (SRD 5.1 then: they are the SRD 5.2.1's nine species since 0.42, written by hand from the document, with the backgrounds Acolyte, Criminal, Sage and Soldier),
the twelve classes with their subclasses, levels, features and spellcasting ([Characters ›
Classes](06-characters.md#classes); the features that act get their effects from a table in the
import, the starting equipment is the SRD's: the first option of each choice, a focus for casters
that would start without one), the SRD's spells ([Gameplay ›
Spellcasting](09-gameplay.md#spellcasting): attacks, saves, damage and healing from the data,
conditions, boons, light and Knock from a table in the import; the import leaves out the 151
story-only spells (and their mentions in monsters, races, classes and magic items) and Comprehend Languages, Tongues, Detect Poison and Disease, Detect Evil and Good, Animal Friendship, Dream, Plane Shift and Control Water, so the library has the 159 that act in play; a spell the library
had keeps its icon and look, and one it made act stays as it is), the monsters (334 of SRD 5.1 then; since
0.42 the SRD 5.2.1's 330, their blocks written from the document by a script of the work on it, renamed ones under
their new ids and the 18 new ones on kit figures of their kind: [Characters ›
Monsters](06-characters.md#monsters); every damage part of an attack, and what a hit does read from its
text: 67 attacks with more damage of other types, 85 effects on a hit in 65 attacks, such as a save
against a condition or poison, or a grapple's escape DC; the 36 casters' spellcasting from the
structured data: caster level, ability, DC, attack bonus, slots and spells, innate ones with their
uses a day) and the equipment with the five coins: 201 of the 207 items of the SRD 5.2.1's equipment chapter
and 40 more of the SRD 5.1's list ([Gameplay › Equipment and money](09-gameplay.md#equipment-and-money) says which:
weapons with their category,
properties, dice and ranges, armor with its armor class, tools, gear, packs that unpack their
contents, mounts and vehicles as plain items; generic icons by kind (cut from the importer's own `srd/gear.png` into each item's `icons/items/<id>.png`); library
items that stand for an SRD item, such as the iron sword for the longsword or the chainmail for
chain mail, take its numbers and keep their name and look, and the coin becomes the gold piece), and the
magic items ([Gameplay › Magic items](09-gameplay.md#magic-items): rarity, attunement, charges and their
recharge from the SRD's text, a table in the import for the rules of about half of them, the others story
items; magic weapons and armor are a copy of the library's item for their base, with its look, others get
generic icons by kind (from the importer's `srd/magic.png`); the SRD's generic +1 / +2 / +3 entries are the *Bonus* of any
item, and six ready-made ones come with it: +1 Longsword, Dagger, Shortbow, Arrows, Chain Mail and Shield,
as well as a Silvered Dagger and Silvered Arrows (the SRD's silvering);
spell scrolls are items that *teach* a spell; the library's potion and Elixir of Strength became the Potion of Healing and the Potion of Hill Giant Strength, keeping their ids, look and price) came from the **SRD 5.1** (CC BY 4.0) until 0.41, through the data of
[5e-bits/5e-database](https://github.com/5e-bits/5e-database), pinned to a commit; since 0.42 they follow the
**SRD 5.2.1**, written from the document by the work on it. The old import is a
tool of the repository (it reads the SRD 5.1: running it today would bring the 5.1's data back); running it again updates what it wrote and keeps what the library added
(models, factions, sizes, colours; a character that already has a monster's id keeps its look,
behaviour, triggers and loot and takes the SRD's stat block, and a character with a monster's stat
block keeps its numbers and gains the SRD's size, type, speeds, senses and texts, and its attacks the
SRD attack's other damage and effects on a hit). Run from the
repository, it also gives the example's characters, classes and equipment the same data (the
example gets the items its classes start with, the coins and the magic items it shows) and wrote the SRD 5.1's NPC stat
blocks into the engine (`crates/engine/src/srd/npcs.ron`; since 0.42 they are the SRD 5.2.1's 26 humanoids as the
starter library has them: commoner, guard, bandit, tough, warrior veteran…): the
templates of the [stat blocks](06-characters.md#stat-blocks), and the SRD's own words for
conditions, damage types, languages, alignments, abilities and skills (`rules.ron`: the editor's
hover texts; tests keep the engine's lists equal to the SRD's). A second run writes the same files.
The starter library has *The SRD's content in the game* ticked and carries `SRD-5.2.1-ATTRIBUTION.txt`
([The SRD 5.2.1 rules](19-srd-rules.md#the-licence-what-your-game-needs)).

```sh
git clone https://github.com/5e-bits/5e-database /tmp/5e-database
git -C /tmp/5e-database checkout a6212beb4b278917c2cff41c2b04c4ef4f3e0d6f
cargo run -p rustpg-editor-core --example srd_import -- /tmp/5e-database [library or project folder]
```

## Scripted assets

Spells with a *Script* effect, and items, props and characters whose triggers run scripts,
need their script functions. *Send to library* and *Share…* take them along: the asset's function
and everything it calls or passes on (`aim("…")`, `fly(…, "…")`, `then_call("…")`), and the
textures, sounds and items the functions use by id. A pack says what in it runs before it is
installed.

In the library the functions live in `scripts/library.rhai`. Adding such an asset to a project
appends its functions to the project's `scripts/library.rhai`; functions the project already has are
kept as they are. Keep a feature's functions self-contained (helpers they call, no flags of one
particular story) so they work in every game. Story logic, such as quest steps and dialogs, belongs on
placed characters, zones and map triggers, so the definitions themselves stay reusable. The
library's **sign** and **notice board** show how: their definition's *Interact* event runs
`read_placed_text`, which says the placed one's own text (*What it says here* in the map's
Inspector, `self_text()`), so every sign says something else without an event of its own.
