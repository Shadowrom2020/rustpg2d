# The R(ust)PG Creator's Manual

This manual is for everyone who makes games with R(ust)PG: what each part of the editor does,
how the game systems work, and how to put them together. It assumes no programming; the scripting
chapter introduces scripts for when you want them.

New here? Read [Getting started](01-getting-started.md) and [The editor](02-the-editor.md), then
open the example project and look at how Emberbrook is built while you read the chapters that
interest you.

## Contents

1. [Getting started](01-getting-started.md): install, the home screen, the example project, a new project, a first play-test
2. [The editor](02-the-editor.md): the window, tools and shortcuts, saving, play-testing, project files
3. [Maps](03-maps.md): painted ground, decorations, maps from older versions, collision, structures, copy and paste, map settings, laying out chasms, cliffs and mountains
4. [Objects and zones](04-objects-and-zones.md): placing props, characters and items, the inspector, zones, map transitions, spawners
5. [Definitions](05-database.md): items, props, materials, scatter sets, textures, sounds, fonts, quests, recipes, achievements, project settings
6. [Characters](06-characters.md): the character builder, the player and the character creator, behaviour, routines, merchants, companions, portraits
7. [Events](07-events.md): triggers, conditions and actions, cut-scenes, the Events graph
8. [Scripting](08-scripting.md): Rhai scripts, the script editor, live reload, the console, and every script function with recipes
9. [Gameplay systems](09-gameplay.md): combat, levels, the SRD 5.2.1 rules (abilities, checks), conditions, damage types, rests, magic, inventory, crafting, farming, fishing, lockpicking, furniture, time of day, achievements
10. [Art and sound](10-art-and-sound.md): textures and sprite sheets, the pixel editor, new assets, sounds and music
11. [The asset library](11-asset-library.md): shared assets, the Library tab, packs and sources, scripted assets
12. [Languages](12-languages.md): translating a game
13. [AI agents](13-ai-agents.md): letting an AI assistant work in the editor, and every tool it gets
14. [Publishing](14-publishing.md): exporting for Windows, macOS and Linux, itch.io
15. [The player's guide](15-players-guide.md): controls, menus and options, as your players see them
16. [Troubleshooting](16-troubleshooting.md): common problems and their fixes
17. [Testing your game](17-testing.md): driving the game from a script (autoplay), the `status` line
18. [Plugins](18-plugins.md): add-ons with their own scripts, hooks, menu entries, HUD and settings; using, making and sharing them
19. [The SRD 5.2.1 rules](19-srd-rules.md): how the rules work in the engine, what is simplified, and what the SRD's licence asks of your game
20. [Visual scripts](20-visual-scripts.md): script functions built from nodes on a canvas, without typing code
21. [Field reference](21-field-reference.md): every field of every kind of definition, of placed things, zones, maps and the game's settings, with what it holds and what it is for (made from the editor's field schema)

## For developers

[Architecture](../architecture.md) explains how R(ust)PG works inside: the engine, the game
runner and the editor, the file formats and their compatibility rules. It is meant for people who
change R(ust)PG itself.

## Words used in this manual

| Word | Meaning |
|---|---|
| **Project** | A game being made, kept as one file (`<name>.rpgproject`) with its settings, definitions, maps, scripts, images and sounds; a project's folder can be opened too and is turned into a project file |
| **Map** | One area of the game world: painted ground and decorations on a grid of 32 × 32 pixel tiles |
| **Material** | What a map's ground is painted with: grass, dirt, water… (a repeated texture) |
| **Scenery** | A prop that only stands on a map, without a name or events: a tree, a rock, a wall, a house (*decorations* in the map files) |
| **Texture** | A picture file the game draws: a prop's picture, a skin's parts, a title or parallax picture |
| **Sprite sheet** | A texture cut into frames of one size: effects, emotions, a crop's stages |
| **Definition** | A thing of the game with a form of its own: an item, a prop, a character, a quest… |
| **Entity** | A definition placed on a map: a chest, a villager, a coin on the ground |
| **Zone** | A rectangle on a map: a spawn point, a portal, a trigger area, a spawner… |
| **Trigger** | *When* something happens, *if* conditions hold, *do* actions |
| **Asset library** | Your collection of assets shared by all projects |
| **Game runner** | The program that plays a game; exported games are a copy of it with the project's data |
