<p align="center">
  <img src="Documentation/images/banner.webp" alt="R(ust)PG: Emberbrook's market square with the title over it" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Shadowrom2020/rustpg2d/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Shadowrom2020/rustpg2d?label=download"></a>
  <a href="https://github.com/Shadowrom2020/rustpg2d/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Shadowrom2020/rustpg2d/actions/workflows/ci.yml/badge.svg?branch=master"></a>
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

# R(ust)PG

**Make the isometric RPG you always wanted to play.** R(ust)PG is a complete toolkit for classic
role-playing games seen at an angle from above: a map and content editor and a fast game engine
written in Rust. Paint your
world, fill it with villagers, monsters and quests, and export a finished game for Windows, macOS
and Linux with one click. Free and open source under the MIT license; the games you
make are yours.

Current version: **0.46.0-alpha.1** (a pre-release) — see the [CHANGELOG](CHANGELOG.md) for what changed, the
[ROADMAP](ROADMAP.md) for what's planned, and the **[Creator's Manual](Documentation/manual/README.md)**
for how to use it all.

<table>
  <tr>
    <td><img src="Documentation/images/game-dialog.webp" alt="Elder Rowan greets the hero in Emberbrook's market square, with his drawn portrait in the dialog box"></td>
    <td><img src="Documentation/images/editor-map.webp" alt="The village map in its tab: the tools above it, the Outliner and the Inspector beside it, the Project browser on the left"></td>
  </tr>
  <tr>
    <td align="center"><em>A living village: about twenty villagers follow their own daily routines</em></td>
    <td align="center"><em>The editor: paint maps, place characters, set up the world</em></td>
  </tr>
  <tr>
    <td><img src="Documentation/images/game-character.webp" alt="The character window with the hero's gear, stats and inventory"></td>
    <td><img src="Documentation/images/editor-builder.webp" alt="The character workshop: the town guard walking with his spear, his pieces, colours and what he wears"></td>
  </tr>
  <tr>
    <td align="center"><em>Equipment, stats and inventory</em></td>
    <td align="center"><em>3D characters in the colours you pick (the voxel figures are placeholders)</em></td>
  </tr>
  <tr>
    <td><img src="Documentation/images/game-fishing.webp" alt="The fisher on the jetty with his rod and line, the hero with sword and shield on the shore"></td>
    <td><img src="Documentation/images/editor-item.webp" alt="The item workshop: the battle axe in the hero's hand as he walks, how it is held, and the item's form"></td>
  </tr>
  <tr>
    <td align="center"><em>Villagers at work, with the tools in their hands</em></td>
    <td align="center"><em>Items held in the hands: pick how, check it in the preview</em></td>
  </tr>
  <tr>
    <td><img src="Documentation/images/game-night.webp" alt="Emberbrook's market at night: the hero with a lantern, the street lamps"></td>
    <td><img src="Documentation/images/editor-events.webp" alt="The events graph: a forest map's events, script functions and the maps it leads to"></td>
  </tr>
  <tr>
    <td align="center"><em>Day and night, dynamic lights, weather</em></td>
    <td align="center"><em>See how your story hangs together in the Events graph</em></td>
  </tr>
</table>

## What you can make

**Worlds**
- Painted maps up to 1024 × 1024 tiles: paint the ground with brushes in materials (grass, roads, water) whose edges blend naturally, and place trees, rocks, walls and houses freely; scatter a forest of tens of thousands of trees in a few strokes.
- Structures: a house, a market row or a dungeon room placed with one click; capture your own from any map.
- Day and night with dynamic lights, rain, snow and fog, parallax skies and cloud shadows, ladders and watchtowers, fog of war.
- Maps drawn in ink on parchment: the map screen and the minimap draw every map from what it holds (shores, roads, buildings, trees as a map maker would), lettered in an old-print italic, with your skin's paper, inks and symbols.

**Stories**
- Events without code: triggers, conditions and actions clicked together in the editor.
- Rhai scripting when you need more, with completion, error checks, live reload and a developer console.
- Cut-scenes, dialogs with drawn portraits and moods, choices, quests with stages, a journal and achievements.
- Show pictures from events and scripts: a full-body painting when you meet someone, a letter, a map; scaled to fit, scrolling when tall.
- Translations built in: export a template, translate it, players pick their language.
- Your own look: UI skins give every window, menu, dialog box and the HUD your frames and colours, seen in the editor's previews of the title screen and of each dialog line as the game draws them; design the title screen (a map at dusk or a picture, your logo and music) and the menus' entries, with entries of your own; scripts add HUD pieces (a coin counter, a boss's health bar) and small windows with buttons.
- Plugins: add-ons with their own scripts, settings, menu entries and HUD that you switch on, configure and update without touching your content; script hooks let them (and your scripts) change damage, prices, healing and more. Plugins bind keys of their own, which players rebind in Options › Controls. The starter library brings a calendar, a minimap, a hard mode, damage-number styles and a quest glance (hold O).
- A Problems list of everything broken in the project (unknown ids, missing files, broken portals, script errors, untranslated texts), each a click away.

**Characters**
- Characters are 3D models drawn smoothly in the world's light: they walk, strike, flinch, sit, sleep and work, fall when defeated, and hold what they carry in their hands.
- New characters imported (Meshy, Blender, Mixamo) or generated with AI from a description; animals and monsters animated with rig templates; colour features (skin, hair, clothing) that NPCs and the player's character creator recolour.
- Villagers with daily schedules who sit on benches, sleep in their beds, visit other maps and work at their spot.
- Enemies that notice you, fight by their SRD stat block, flee when hurt and give up when lured too far.
- Companions who follow you, fight at your command or on their own, carry and use their own gear.

**Gameplay**
- The SRD 5.2.1 rules: ability scores, skills and proficiency, ability checks and saving throws
  (seedable dice, a roll log); **turn-based combat** on the map's tiles (initiative, the action
  economy, attack rolls against AC, cover, opportunity attacks, death saves), the **twelve
  classes** with their subclasses and features to level 20 for the hero and the party (a level-up
  window for their choices; Rage, Action Surge, Sneak Attack, Flurry of Blows, Lay on Hands and the
  rest in the fight's action bar), the SRD's **spells** that act in play (289) with slots, areas on the grid,
  concentration and upcasting, conditions, and the SRD's **equipment**: weapon properties, the
  armor table, tools, packs and money in five coins with change.
- Inventory, shops, chests, keys and locks to pick (a DEX check with thieves' tools).
- Crafting, cooking and blacksmithing, gathering and mining, farming, fishing.
- Played with mouse and keyboard only (no controllers; consoles and the Steam Deck are not supported), named save games with pictures, autosave.

**Shipping**
- Export a standalone game for **Windows, macOS and Linux** from the editor on any of these systems; its files ship packed in one data file.
- Each export also as a zip, ready to upload to **itch.io** as a download; Linux games also as AppImage and Flatpak.

**Building with AI, if you like**
- The editor's built-in [AI agent server](Documentation/manual/13-ai-agents.md) lets Claude Code, Cursor and other assistants read your project, build maps, quests and scripts with you, and play-test the result. Every change shows up in the editor at once and can be undone.
- Generate art with your own [Meshy](https://www.meshy.ai) account: characters with walk and attack animations, item icons, props and portraits in your project's style, from the editor or from your assistant's chat.

## Meet Emberbrook

The download includes a complete example game to play, take apart and build on. **Emberbrook** is
a village that lives by the clock: the baker kneads at dawn and has an ale in the tavern at night,
the smith hammers at his anvil, the old gate guard drills with her greatsword before dawn, and everyone goes home to bed.
Nine quests lead through the village, the haunted Whisperwood with its shrine and an old mine, and
a cave opens onto the vast Wilds. Its art, sounds and music were made for R(ust)PG, and every asset is
also in the editor's asset library for your own games (part of the art is a placeholder: see
[The look, and its placeholders](#the-look-and-its-placeholders)).

<table>
  <tr>
    <td><img src="Documentation/images/game-combat.webp" alt="The hero fights two wolves on a meadow of the Wilds: the turn order, the cursor on a wolf with the chance to hit, the action bar"></td>
    <td><img src="Documentation/images/game-shop.webp" alt="Tilda's shop window with her wares and the player's items"></td>
    <td><img src="Documentation/images/game-map.webp" alt="The map screen: the village drawn in ink on parchment, its houses and ways named"></td>
  </tr>
</table>

## The look, and its placeholders

Since 0.37 R(ust)PG draws a painted, realistic world in the manner of the classic isometric
role-playing games, smooth at any size. The **ground, buildings, interiors and nature** of the
starter library and of Emberbrook are painted for it. The rest is **not the engine's final look**
yet: these parts are **placeholders**, kept until their art comes in a later release:

- characters, creatures and people (the voxel figures, their pieces and the pixel dialog portraits),
- the items they hold and wear,
- many props (furniture, lamps, the market stalls, crates, doors, torches…),
- the item, spell and status icons,
- the effects of spells and blows,
- and Emberbrook's pixel title logo.

Four **demo figures** in the example (the town guard, the cave troll Grumbold, Mother Sorrel the
herb woman and the giant rats) show the look the figures will get. The editor's Library tab marks
every placeholder with the word *Placeholder*. Your game doesn't have to wait: import your own 3D
models and pictures, make them with *Generate art*, or take them from packs whose licence lets you
ship them in a game. The [asset library chapter](Documentation/manual/11-asset-library.md#placeholders)
of the manual says how.

## Download

Every [release](https://github.com/Shadowrom2020/rustpg2d/releases) has the editor, with the game
runners for every platform and the example project, for:

| System | Download | Start |
|---|---|---|
| **Windows** 10 / 11, 64-bit | `rustpg-X.Y.Z-windows-x86_64.zip` | Unzip, start `rustpg-editor.exe`. Not code-signed: SmartScreen needs *More info › Run anyway* once. |
| **macOS** 11 or newer, Apple Silicon and Intel | `rustpg-X.Y.Z-macos.zip` | Unzip, drag *R(ust)PG* into *Applications*. Not notarized: the first start needs *System Settings › Privacy & Security › Open Anyway*. |
| **Linux** x86_64, glibc >= 2.34 (Debian 12, Ubuntu 22.04, Fedora 35, RHEL 9 and later) | `rustpg-X.Y.Z-x86_64.AppImage` or `rustpg-X.Y.Z.flatpak` | `chmod +x` the AppImage and start it, or `flatpak install --user rustpg-X.Y.Z.flatpak`. |

All of them need a graphics driver with Vulkan on Windows and Linux, Metal on macOS (a virtual machine
needs 3D acceleration; DirectX 12 alone is not enough since 0.42). R(ust)PG is for the desktop: there is no web version of the editor or of exported games.

### What your machine needs

Measured with the example game (0.42.0, its largest map, a 1920 x 1080 window); a bigger game of
your own needs more.

| | A game made with R(ust)PG | The editor |
|---|---|---|
| **Processor** | 64-bit x86 (Intel or AMD), or Apple Silicon on macOS | the same |
| **Memory** | 4 GB (the example uses about 1.1 GB) | 8 GB (about 2.7 GB with a large map open) |
| **Graphics** | a card or a processor's built-in graphics with a Vulkan driver (Metal on macOS) and 1 GB of video memory (the example's textures take about 470 MB at 1080p, 640 MB at 1440p and above) | the same, 2 GB of video memory |
| **System** | Windows 10 / 11, macOS 11 or newer, or Linux with glibc >= 2.34 (Debian 12, Ubuntu 22.04, Fedora 35, RHEL 9 and everything later) | the same |

A software renderer (no graphics driver, or a virtual machine without 3D acceleration) is refused
with a message. On a card short of memory, the player's option *Texture detail* (*Half*, *Quarter*)
makes the textures smaller.

The **starter asset library** (everything the example game is made of, plus more: materials,
props, characters, sounds, music, structures, fonts for Chinese, Japanese and Korean) is a download
of its own, the pack `rustpg-starter-library-X.Y.Z.rpgpack` on the same release page. The
editor's Library tab offers to download it (*Packs and sources*, *Download it*) or installs the file
with *From a file…*.

## Your first game in five minutes

1. Start the editor and choose **Example project** on the welcome screen to look around, or
   **New project…** to start your own.
2. The wizard asks for a name, where to keep the project file and a few settings, and opens a first map with a start
   point. Press **F5** to play it right away.
3. Paint ground with the **Ground** tool, scatter trees with **Decorations**, place a house with the **Structures** tool,
   and put a character on the map with the **Entities** tool.
4. Select the character and give it a trigger: *On Interact* → *Dialog* "Welcome, {player}!".
   Press **F5** and talk to it.
5. When you're happy, **File › Export game** writes a game your players can run.

The [Creator's Manual](Documentation/manual/README.md) takes it from there, from the first map to
publishing on itch.io.

## Documentation

| | |
|---|---|
| [Creator's Manual](Documentation/manual/README.md) | Everything for making games: the editor, maps, characters, events, scripting, gameplay systems, art and sound, the asset library, translations, AI agents, publishing, testing |
| [Scripting](Documentation/manual/08-scripting.md) | Every script function with examples (chapter 8 of the manual) |
| [AI agents](Documentation/manual/13-ai-agents.md) | Connecting AI assistants to the editor, and every tool they get (chapter 13) |
| [Architecture](Documentation/architecture.md) | How the engine, the game runner and the editor work inside (for developers of R(ust)PG) |

## Building from source

R(ust)PG builds with the Rust version named in `rust-toolchain.toml` (rustup installs it on first
use). On Linux it also needs the ALSA headers (Debian / Ubuntu: `sudo apt install
libasound2-dev`; Fedora: `alsa-lib-devel`); on Windows the MSVC
toolchain (Visual Studio Build Tools); on macOS the Xcode command line tools
(`xcode-select --install`).

```sh
cargo build --workspace                           # the game runner and the editor
cargo run -p rustpg-editor                      # in the repository: the editor on example_project,
                                                  # with the starter library as its asset library
RUSTPG_REPO=0 cargo run -p rustpg-editor      # the editor as users see it (welcome screen)
cargo run -p rustpg-game                        # play the example
cargo build --release --workspace                 # release builds, used by exports
```

Most of the example's models, pictures and sounds are the starter library's, and git keeps them only there
(`assets/starter_library/`). The game, the editor and the tests put them into `example_project/` by themselves (hard
links); before you use the folder in another way, copy it for example, run `cargo xtask fill-example`.

The editor's exports use the game runner of the machine it runs on and look for the others next to
themselves or in `target/`. Build the ones you need:

- **Windows** (from Linux): `rustup target add x86_64-pc-windows-gnu`, the MinGW-w64 cross compiler
  (`gcc-mingw-w64-x86-64` on Debian / Ubuntu, `mingw-w64-gcc` on Arch), then
  `cargo build --release --target x86_64-pc-windows-gnu -p rustpg-game`.

### Building on macOS

The macOS runner and editor are universal binaries (Apple Silicon and Intel) and can only be built on
a Mac: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`, build
`cargo build --release -p rustpg-editor -p rustpg-game --target aarch64-apple-darwin` and the
same for `x86_64-apple-darwin`, then join each pair with
`lipo -create -output OUT target/aarch64-apple-darwin/release/NAME target/x86_64-apple-darwin/release/NAME`.
`cargo xtask-dist` packages the downloads (see [AGENTS.md](AGENTS.md)).

### Exporting for macOS

Every editor exports macOS games, also without a Mac, from the universal runner. The release
downloads ship it; in a source build on Linux or Windows, copy the universal `rustpg-game` from a
Mac to `target/release/rustpg-game-macos`. Exported apps are signed ad hoc but not notarized: the
[publishing chapter](Documentation/manual/14-publishing.md#macos) explains what players see.

## Contributing

Branches, versions, CI and releases are described in [AGENTS.md](AGENTS.md); [CLAUDE.md](CLAUDE.md)
holds the working rules for coding agents. New features are built as content first: with the
engine's events, scripts and assets, into the starter library and the example project, and the
Rust code changes only when the engine can't do it. Bug reports and ideas are welcome as
[issues](https://github.com/Shadowrom2020/rustpg2d/issues).

## License

R(ust)PG is released under the [MIT License](LICENSE), Copyright (c) 2026 Jürgen Herrmann: the
engine, the game runner, the editor and the example project with its art and music.

**Games made with R(ust)PG** are licensed however their creators decide; R(ust)PG sets no terms
for your maps, art, scripts or story. An exported game's executable is the R(ust)PG game runner,
so every export includes the engine's license as `rustpg-LICENSE.txt`, which is all the MIT
License asks for.

**The rules** follow the System Reference Document 5.2.1: the engine includes SRD text, and every export carries
its attribution ([SRD-5.2.1-ATTRIBUTION.txt](SRD-5.2.1-ATTRIBUTION.txt)):

> This work includes material from the System Reference Document 5.2.1 (“SRD 5.2.1”) by Wizards of the
> Coast LLC, available at https://www.dndbeyond.com/srd. The SRD 5.2.1 is licensed under the Creative
> Commons Attribution 4.0 International License, available at
> https://creativecommons.org/licenses/by/4.0/legalcode.

Part of the data comes from [5e-bits/5e-database](https://github.com/5e-bits/5e-database) (MIT). The manual's
[SRD 5.2.1 rules](Documentation/manual/19-srd-rules.md) chapter says what your game needs.
