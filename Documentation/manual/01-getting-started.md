# 1. Getting started

## Installing

Download the editor for your system from the
[releases page](https://github.com/Shadowrom2020/rustpg2d/releases). Every download contains the
editor, the game runners for all platforms (so you can export games for every system from any of
them) and the example project.

| System | File | How to start it |
|---|---|---|
| **Windows** 10 / 11, 64-bit | `rustpg-X.Y.Z-windows-x86_64.zip` | Unzip it anywhere and start `rustpg-editor.exe`. The program isn't code-signed, so the first start shows *Windows protected your PC*: choose *More info*, then *Run anyway*. |
| **macOS** 11 or newer (Apple Silicon and Intel) | `rustpg-X.Y.Z-macos.zip` | Unzip it, drag *R(ust)PG* into *Applications* and open it. The app is signed ad hoc but not notarized by Apple: the first start needs *System Settings › Privacy & Security › Open Anyway*, or `xattr -dr com.apple.quarantine "/Applications/R(ust)PG.app"` in Terminal. Shortcuts this manual writes with *Ctrl* use *Cmd* on a Mac; the editor shows them that way. |
| **Linux** x86_64 with glibc 2.34 or newer | `rustpg-X.Y.Z-x86_64.AppImage` | `chmod +x` the file and start it. Without FUSE, start it with `--appimage-extract-and-run`. |
| | `rustpg-X.Y.Z.flatpak` | `flatpak install --user rustpg-X.Y.Z.flatpak`, then start *R(ust)PG* from the app menu or with `flatpak run io.github.Shadowrom2020.rustpg`. |

R(ust)PG draws with the graphics card's own interface, and so do the games you export:

| System | It needs |
|---|---|
| **Windows** | A driver with Vulkan: the current driver from the graphics card's maker (NVIDIA, AMD, Intel) brings it. DirectX 12 alone is not enough (since 0.42) |
| **macOS** | Metal (every Mac that runs macOS 11 has it) |
| **Linux** | A driver with Vulkan: Mesa 20 or newer for AMD and Intel graphics, NVIDIA's own driver |

Without one the editor and the game say so instead of starting: a computer that has only a
software renderer gets that message too, and a driver that lacks something they need (storage
buffers, which every Vulkan and Metal driver has) is named with what it lacks. In a virtual machine, turn on 3D acceleration. To build
R(ust)PG yourself instead, see *Building from source* in the [README](../../README.md).

### The starter asset library

The ready-made assets (ground materials, props, characters with their 3D models, items, sounds,
music, structures and fonts: everything the example game is made of, and more) are a download of
their own, the pack `rustpg-starter-library-X.Y.Z.rpgpack` on the same releases page. Its ground, buildings, interiors and
nature are in the new look; its figures, held and worn items, many props, icons and effects are
placeholders until a later release
([The asset library › Placeholders](11-asset-library.md#placeholders)). The
editor installs it as a [pack](11-asset-library.md#packs): the Library tab's *Packs and sources*
offers **Download it** (it fetches the file of the editor's own version, checks it against the
release's `SHA256SUMS` and shows what it brings before installing) or **Take the one this editor
has** (one found beside the editor, or a file you downloaded, e.g. for a computer without
internet). A pack made for a newer R(ust)PG is refused with the version it needs. Its assets go
into your [asset library](11-asset-library.md). When the editor has a starter library of its own
(beside it, or one you installed) and your asset library is new, the first start fills the library
from it: that is the starter pack installed, and the Library tab lists it as such (*came with the
editor*). Later, nothing comes into the library by itself: when the editor brings a newer starter
library it says so once, and the Library tab shows its update before anything changes.

### Where your things are kept

| | Linux | Windows | macOS |
|---|---|---|---|
| Editor settings, recent projects | `~/.config/rustpg` | `%APPDATA%\rustpg` | `~/Library/Application Support/rustpg` |
| Asset library | `~/.local/share/rustpg/library` | `%LOCALAPPDATA%\rustpg\library` | `~/Library/Application Support/rustpg/library` |
| The games saved while you play a project in the editor | `~/.local/share/rustpg/games/<project>/saves` | `%LOCALAPPDATA%\rustpg\games\<project>\saves` | `~/Library/Application Support/rustpg/games/<project>/saves` |
| The installed starter asset library | `~/.local/share/rustpg/starter` | `%LOCALAPPDATA%\rustpg\starter` | `~/Library/Application Support/rustpg/starter` |
| Your projects | wherever you create them | | |

The asset library folder can be moved by setting the environment variable `RUSTPG_LIBRARY`; the
starter asset library then lives in a `starter` folder beside it.

Before 0.40.0 (when the engine was still called R(ust)PG2D) these folders were called `rustpg2d`.
The first time this editor or a game finds no `rustpg` folder in one of these places and a `rustpg2d`
one, it **copies** that folder's contents into the new one (settings, recent projects, the library, the
installed starter library, working copies) and says so once in its log (`[paths] …`). The old folder is
left exactly as it was, so an older editor still finds its things. If the copy fails the program goes on
with an empty new folder. (Project files named `.r2dproject` and packs named `.r2dpack` were written by
versions before 0.41.0, which this one does not read.)

## The home screen

![The home screen: a new game, a project to open, the example worked on lately with its picture, Learn](../images/editor-home.webp)

Started without a project, the editor shows its home screen (with a project open, the same is the
**Another project** section at the end of the Overview):

- **A new game** makes a project (below).
- **Open a project** by where it is: a project file (`.rpgproject`, *Browse…*) or a project's
  folder (*A folder…*).
- **Worked on lately** reopens one with a click, on its name or its picture: a small picture of
  its start map where the hero starts, drawn when the project is closed, another one is opened or
  the editor quits (and when it is saved and has none yet). The pictures are kept beside the
  editor's settings (`pictures/`); a project never left yet says *no picture yet*.

  Wherever the editor shows a path (here, *Kept in*, the Library tab, the Overview, the
  Publishing page, the status line and its messages), your home folder is written as `~`
  (`~/rustpg/my-game.rpgproject`); a field that shows one takes `~` when you type it too. (On
  Windows paths are written in full.)
- **The example game** (in a packaged R(ust)PG) copies the bundled example game to
  `~/rustpg/example_project.rpgproject` (Windows: `%USERPROFILE%\rustpg\example_project.rpgproject`)
  and opens it. Your copy is yours to change; choosing it again later opens it.
- **Learn** leads to *The Creator's Manual* and *What's new* in this version (both in the Help
  tab) and to *The asset library* (the Library tab), and says which starter library this editor
  has. The guided tours want a project: the Overview offers them.

You can also start the editor with a project file (or folder) as its argument.

## Projects are one file

A project is a single file, `<name>.rpgproject`: copy it, mail it or back it up like any document.
While it is open, the editor works on an unpacked copy of it (in `~/.local/share/rustpg/work`,
on Windows `%LOCALAPPDATA%\rustpg\work`, on macOS `~/Library/Application Support/rustpg/work`) and
writes the project file again whenever something was saved there: within two seconds of a save,
and before the project closes or the editor quits. The file is replaced in one step, so a crash
never leaves half a file, and work saved shortly before a crash is recovered the next time the
project opens.

The games you save while playing the project in the editor are not in the file: they lie in a folder of the project's own
(since 0.45; [Play-testing](02-the-editor.md#play-testing) says where), so a project you hand on holds none of them. The project
finds them again after its file was moved or renamed. A copy of the file opened while the first one is still
there is a project of its own: it starts without saves, and the first one keeps its own (so too with a file
*(changed 1)*, below). On another computer
a project starts without saves. Saves an earlier 0.45 kept in the file are moved into that folder when it is opened, and
the status bar says so.

A project folder is turned into a project file when you open it: the editor writes
`<folder>.rpgproject` beside it and opens that. The folder itself is left as it was; delete it once
you no longer need it. Opening the folder again opens the project file made from it. A folder
whose files can't be read is not turned into anything: the editor says which file and line to mend
(*project.ron, line 2: Expected string*) and leaves nothing beside it, so opening the mended folder
converts it then. Messages about a project file name the file inside it (*inside My
Game.rpgproject: maps/start.map*), never the editor's own working copy.

If the project file is changed by something else while it is open (another editor, a sync tool),
the editor doesn't overwrite it: it saves your work as `<name> (changed 1).rpgproject` beside it
and says so in the status line.

## The example project: Emberbrook

The example is a complete small game, built with the same editor you have, and the best way to see
how things are done. Open it, press **F5** to play it from its title screen, and then look at how
it's made: select the villagers on the village's map to see their schedules, open *Story › Quests*
and *Story › Scripts* in the Project browser, and a map's **Events graph** to see what its triggers
do.

What you'll find in it:

- **Emberbrook**, an 80 × 60 village that lives by the clock: a market square with three stalls
  whose sellers come and go, the *Copper Kettle* tavern with guest rooms up its stairs, a bakery, a
  smithy, an apothecary, a chapel with a bell tower and a graveyard, a windmill and a mill, fields,
  an orchard, animals, two watchtowers you can climb and a round wizard's tower at the southern edge
  with two round floors. Every house can be entered; about twenty
  villagers follow daily routines and go to bed in their own homes at night.
- **Whisperwood**, a forest with giant rats, goblin archers, a bandit camp, a shrine at its heart and
  Mother Sorrel, an old herb woman who picks toadstools by the track to the Wilds (a track leaves the
  forest path east of the bridge; a sign at its fork says *Old mine, north. The Wilds, east.*);
  an **old mine** in the foot of a mountain on the forest's north edge, with broad caves to fight in (an entrance
  hall with a dwarf trader, a gallery with rails, a cavern of rats, a long crack in the floor to jump at any of many
  places, with a plank bridge for those who cannot), ore veins, a cave troll's lair with a shaft down to a dark chamber, and below it **The Deep Caves**, lit
  only by glowing mushrooms, with an underground lake and a giant wolf spider's lair;
  and **The Wilds**, reached by the track's east end in the forest's north-east corner, which comes out on the Wilds' western edge,
  a generated 1024 × 1024 map with fifty groups of enemies (giant rats, goblin archers, wolf packs, bat
  swarms), an orc camp with its chief, an ogre guarding a bridge and an elven herbalist who
  wanders between four spots during the day.
- **Nine quests**: *The Strange Lights* (the main quest from Elder Rowan), *Pest Control* (Tilda's
  rat hunt), *The Lost Cat*, *Bread for the Festival*, *The Herbalist's Remedy*, *Rumours at
  the Tavern*, *Friend of the Elves*, *An Offering for the Shrine* and *A Home in Emberbrook*, which
  makes Halvar's old stone house yours to furnish (furniture from the sawhorse and Tilda's shop).
- The SRD 5.2.1 rules (ability checks: a locked chest, the shrine's carvings, haggling with Tilda),
  spells (among them a scripted Fireball), crafting, cooking, blacksmithing, mining, farming,
  fishing, a companion, ten achievements, and a full German translation.

Every asset of the example is also in your asset library, so you can use its art, characters and
structures in your own games.

## A new project

**A new game** on the home screen (or under *Another project* on the Overview):

| Setting | What it does |
|---|---|
| **Its name** | The game's name, shown in its window title. The project file's name follows it (e.g. `knight-tales.rpgproject`). |
| **Kept in** | The project file to make, with its whole path: `~/rustpg/<its name>.rpgproject` at first, following the name until you type another place. *Browse…* picks the folder and the file's name. |
| **Start with the basics from the asset library** | Ground to paint with (grass, meadow, dirt, sand, water, cobblestone, flagstones, wooden floor), the *Forest* and *Rocks* scatter sets, a stone wall and a wooden fence, a hero who is the player's character (a level 1 fighter; his tab changes the class), a few items (a coin, an apple, a potion, a sword, a key) and props (a chest, a sign, a barrel, a well, a boulder), and grass on the first map. Unticked, the project starts empty. |
| **Players make their own character** | Ticked, a new game starts in the character creator (name, look, race, class, abilities). Off at first: the game starts with the hero as you made it. |
| **The hero** | *Chosen by the player* (in the creator; without it the hero is male), *Always male* or *Always female*. A female hero made with the basics has the heroine's figure and is called *Heroine*. |
| **The first map** | Its size in tiles, across and down: 40 x 30 at first, 8 to 1024 each way. The hero starts in its middle. It lies outdoors: day and night come with the clock (its *Lighting* in the map's settings; a new map you make later is always bright until you choose). |

**Make it** makes the project and opens it, ready to play with **F5**: a hero on grass. All of
these can be changed later, with the rest of what a game is (the inventory's
size): the *Game* and *Hero & party* pages, and the map's *Size* in its Inspector.

## Your first ten minutes

A small walk through the most important tools, in a new game made with the basics (above). Each
step links to the chapter with the details. The Overview's three **guided tours** walk the same
way with the editor pointing at each control.

1. **Paint the ground.** Open the first map, *start* (*World › Maps* in the Project browser).
   Choose **Terrain** (P) in the map's bar, pick *Dirt* in the panel on the left, switch to *Line*
   and drag across the grass: a path with natural edges. Choose **Place** (N), *Scatter sets*, the
   *Forest* set, and brush a wood beside it. [Maps](03-maps.md)
2. **Place a house.** A new game has no houses yet: the asset library has dozens. Open *Asset
   library* (in the Project browser's *Game*), find *Small cottage* among the *Structures*, tick it
   and **Add to the project**. Back on the map, **Place**, *Structures*, the cottage, and click on
   the map. [Maps › Structures](03-maps.md#structures)
3. **Add a villager.** **Ctrl+N** (*New…*), *Character*, a name, and *as one of the asset library*:
   a villager (or a farmer, a guard, a merchant) with its figure; **Create**. On the map, **Place**,
   *Characters*, your villager, and click on the map. Esc or the right button stops placing.
   [Characters](06-characters.md), [Objects and zones](04-objects-and-zones.md)
4. **Make it talk.** With the **Select** tool (V), click the villager. In the Inspector on the
   right, under *Events*: **+ Add an event…** › *When the player uses it or talks to it*, then
   **+ Line** in that event and type what they say: `Welcome, {player}!`. [Events](07-events.md)
5. **Play.** Press **F6** to play on this map where the view looks (or *Try it* beside the event),
   walk to the villager and press E. The game runs in the Play tab.
6. **Give the player something.** Add a second action to the event: **+ Add an action…** › *Give
   item*, `coin`, 10, and tick *Only once* under the event so it happens only the first time.
7. **Save.** **Ctrl+S** saves everything.

From here, read [The editor](02-the-editor.md) for the whole window, then whatever your game needs.

## Older projects

This editor and its game read what R(ust)PG 0.45.0 and later wrote. A project's `project.ron` carries
the number of its format (`format`, written whenever its settings are saved; `engine_version` beside it
says which version wrote it), and so do save games, maps and packs. A project, project file, save game,
map or pack of an earlier version is refused with one message: *This was made with a version of R(ust)PG
before 0.45.0, which this version can no longer read.* There is no converter: such a project stays with
the version that made it, and the file is left as it is. (An asset library an older editor filled is the
exception: it is read, and gets the starter library's update as before, see
[The asset library](11-asset-library.md).)
