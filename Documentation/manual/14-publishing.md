# 14. Publishing

The **Publishing** page (under *Game* in the Project browser) writes a game that runs without the
editor, for **Linux**, **Windows**, **macOS** and the **Web**. Tick the platforms; every editor
exports for all four, also without the other systems.

A game made with R(ust)PG2D is played with the **mouse and the keyboard only**, like the
computer role-playing games it is made for. Controllers are not supported, nor are consoles; the
Steam Deck counts as one: don't offer your game as a controller or Steam Deck game.

![The Publishing page with its pre-flight](../images/editor-publish.webp)

**Before it goes out** says, as you change the page, what would stop the export (a start map that
doesn't exist, missing files, a game runner of a ticked platform that isn't there or was built from
another engine version, the web runner too) and what is worth a look (an unset player character, credit lines
of packs that aren't in the credits yet, each offered language with texts that have no translation
yet: *Translate them* opens the Languages page, and the files nothing in the game uses, how many and
how big, which the export leaves out: *Clean up unused files*), and what will be written where; *Check the project* runs
the whole project check. **Export** saves everything, then writes the game while you go on
working: the page says what is being written (*Writing Linux (1 of 3)*) with a bar, and the status
bar says when it is done or what went wrong. Under the button each line of the result says what was
written (green), what is worth knowing and what failed (red); when a later part fails, what was
written before it is listed as written. **Cancel** stops it once the part being written is
finished: what was written is whole, the rest isn't started. While the game is written, saving
waits (the export reads the project's files); save once it is done. An earlier export in the same
place is replaced; other folders are never touched. Each part is written into a hidden folder
beside its place (`.<game-name>-export-…`) and moved there once it is whole, so an editor closed
(or a computer that went off) in the middle of an export leaves the earlier export as it was; the
next export into that folder clears what was left (on Windows and macOS once it is an hour old).

**Packs in this game** lists the packs of the asset library the game's assets came from, with
their licences, how many of their assets are in use and their credit lines; *Add its credit line to
the credits* (or *Add N credit lines…*) puts the missing lines at the end of the game's credits
([The asset library › Packs](11-asset-library.md#packs)).

## What you get

The page suggests a `releases` folder beside the project file (*Browse…* picks another).

```
releases/<game-name>/                   Linux: the game, data.pack, README.txt, rustpg2d-LICENSE.txt, SRD-5.1-ATTRIBUTION.txt
releases/<game-name>-windows/           Windows: <game-name>.exe, data.pack, README.txt, the license
releases/<game-name>-macos/             macOS: <Game Name>.app, README.txt, the license
releases/<game-name>-web/               Web: index.html and its files
releases/<game-name>-linux.zip          (optional, to share; also -windows, -macos, -web)
releases/<game-name>-x86_64.AppImage    (optional, Linux package)
releases/<game-name>.flatpak            (optional, Linux package)
```

Each bundle holds only the images, sounds and fonts the game uses (the fonts of the *Look & feel* page
with their licence texts) and the folders of the [plugins](18-plugins.md) that are on,
never the project's save games. 3D models, sprite sheets, sounds, materials and fonts the project
defines but nothing uses stay out with their definitions and files (the same list as [*Assets › Clean up
unused files*](02-the-editor.md#cleaning-up-unused-files)), and so do rig templates no model uses. A plugin that needs a newer R(ust)PG2D stops the export until it is
switched off or R(ust)PG2D is updated. The game
executable is the R(ust)PG2D game runner; it runs the data next to it and titles its window with the
game's name.

### One data file

The game's files (maps, definitions, scripts, translations, images, sounds, models) are packed into
one file, **`data.pack`**, next to the game (in a macOS app: in `Contents/Resources`). The game reads
the pack's table of contents when it starts and each file from the pack when it needs it, so a big
game starts as fast as from a folder. The pack is scrambled: a text or image editor shows noise
instead of your dialogs and art. That keeps casual eyes out, but it is not protection: anyone
who knows R(ust)PG2D's format can unpack it.

To ship the files loose, untick **The game's files in one file (data.pack)**: the game
then gets a `data` folder (in a macOS app `Contents/Resources/data`), as exports before 0.20 did.
Players can look into it and change files, e.g. to translate the game themselves. The web export is
always packed. A game finds either one; if both are there, the `data` folder wins.

## Linux

Players unpack the folder (or the zip) and start the game. It runs on x86_64 with **glibc 2.34 or
newer** (Debian 12, Ubuntu 22.04, Fedora 35, RHEL 9 and later) and needs a graphics driver with
Vulkan, X11 or Wayland and ALSA. Save games go to `~/.local/share/<game-name>/saves`.

Two optional packages, built from the bundle:

- **AppImage**: one file that runs on most distributions. Players make it executable
  (`chmod +x`) and start it; without FUSE, `--appimage-extract-and-run` works. The editor writes it
  itself; only the official AppImage runtime is downloaded once (checked against a pinned SHA-256).
- **Flatpak bundle**: a sandboxed single file. Players install it with
  `flatpak install --user <game>.flatpak` and start it from the app menu. Building it needs the
  `flatpak` command on your machine. Set the **app id** (default `org.rustpg2d.<game>`) and the
  **runtime** on the page; keep the app id the same for updates, or players' saves stay with the
  old app. The game gets a window, sound, devices (the GPU) and the player's Pictures
folder (photo mode's pictures), nothing else.

Both get a desktop entry and an **icon**: the project's `icon.png`, else the player's portrait
drawn large, else the head and shoulders of the player character's 3D model, else R(ust)PG2D's
emblem. Every export (Linux, Windows, macOS) also puts that icon into the game's data as `icon.png`,
so the game's own window shows it in the title bar and taskbar.

The page's **Icon** row shows the icon the export will use and where it comes from. **Pick a
picture…** takes a PNG and copies it into the project as `icon.png` (next to `project.ron`; one you
put there yourself counts the same); **Use the hero's portrait** puts that file aside again (into
`editor/backup/`). The game's window shows the icon at 16, 32 and 64 px, a macOS app at 128, 256 and
512 px, the AppImage and the Flatpak take the picture as it is: a square picture of 256 px or more
suits all (one that isn't square is centred on a square with see-through sides).

## Windows

Players unzip the folder and double-click `<game-name>.exe` (Windows 10 / 11, 64-bit). Save games go
to `%APPDATA%\<game-name>\saves`. The game isn't code-signed, so Windows SmartScreen shows "Windows
protected your PC" the first time: *More info*, *Run anyway* (the README in the bundle says so).
Without DirectX 12 or Vulkan (a virtual machine without 3D
acceleration) the game says so in a message box.

## macOS

The bundle is an application, `<Game Name>.app`, for macOS 11 or newer on Apple Silicon and Intel. Its
icon is the same as the packages' (see above). Players unzip it, drag it into
*Applications* and open it. Save games go to `~/Library/Application Support/<game-name>/saves`.

The export signs the app ad hoc (it passes `codesign --verify`), but it isn't signed with an Apple
developer certificate nor notarized. So macOS may refuse the first start of a downloaded copy ("Apple
could not verify…"): the player opens *System Settings › Privacy & Security* and chooses *Open
Anyway* (on macOS 14 and older: right-click the app, *Open*), or runs
`xattr -dr com.apple.quarantine "/Applications/<Game Name>.app"`. The README in the bundle explains it.

## Web and itch.io

The web export writes `releases/<game-name>-web/` (`index.html`, the game runner as WebAssembly,
`rustpg2d-game.wasm`, with the JavaScript that starts it, `rustpg2d-game.js`, and `data.pack` with all
of the game's files; it draws with WebGL 2) and,
with *.zip*, `<game-name>-web.zip` with those files at its root.

**On itch.io**: create a project with *Kind of project: HTML*, upload the zip, and tick *This file
will be played in the browser*. A window size of 1280 × 720 fits the game well.

To try a web export locally, serve the folder (browsers don't run WebAssembly from `file://` pages),
e.g. run `python3 -m http.server` in it and open http://localhost:8000.

In the browser:

- it runs in current Firefox, Chrome, Brave, Edge and Safari with WebGL: a loading screen, then the
  title screen;
- save games, settings and achievements stay in the player's browser (per site and game folder);
  clearing the site data deletes them;
- sound starts with the first click or key press (browsers block it before);
- it is played with the mouse and the keyboard, as on the desktop (a tap on a touch screen
  counts as a click, but nothing more is made for touch);
- the title screen has no *Exit* (players close the tab); the developer console and script reloading
  aren't available;
- the download is about 12 MB.

## From a source build

The release downloads ship every game runner. In a source build, build the runners first
(`cargo build --release --workspace`, plus the web and Windows runners described in the
[README](../../README.md#building-from-source)). The export picks `target/release/rustpg2d-game` and
warns when only a debug build exists; the web runner is what `cargo xtask-web` writes into `target/web`
(after `cargo build --release --target wasm32-unknown-unknown -p rustpg2d-game`), the Windows runner a
cross build in `target/x86_64-pc-windows-gnu/release`. A runner can also be put beside the editor's
program (`rustpg2d-game.exe`, `rustpg2d-game-macos`, `rustpg2d-game.wasm` with its `.js`), where the
release downloads keep them; the pre-flight names the folder. It refuses a runner built from another
engine version than the editor before anything is written, and names the command that rebuilds it,
because such a game could fail to read the project.

## Placeholder art in your game

Much of the starter library's art is a **placeholder** for now: the voxel figures of characters,
creatures and people, the items they hold and wear, many props, the item, spell and status icons,
the effects, and the example's pixel title logo
([The asset library › Placeholders](11-asset-library.md#placeholders)). A game may ship them as
they are (they are under the MIT licence like the rest of the starter library), but they are not
the engine's final look: a later release replaces them. A game you export keeps the art it was
exported with; the new art reaches your project only when you take the library's update into it.
Before you publish, look through what your game shows: the Library tab marks every placeholder
(the word *Placeholder*, the tag filter *placeholder*), and anything of it can be replaced in the
project by your own models and pictures, by *Generate art*, or by a pack whose licence allows it
to be shipped in a game (and sold, if you sell yours), with its credit line in your credits.

## Your game, your license

Games made with R(ust)PG2D are licensed however you decide; R(ust)PG2D sets no terms for your maps,
art, scripts or story. The game executable is the R(ust)PG2D game runner, released under the MIT
License, so every export includes the engine's license as `rustpg2d-LICENSE.txt`. That's all the MIT
License asks for. The game runner's rules include text of the SRD 5.1 (CC BY 4.0), so every export
also carries its attribution, `SRD-5.1-ATTRIBUTION.txt`; a game that uses SRD races, backgrounds or
stat blocks shows it in its credits too ([The SRD 5.1 rules](19-srd-rules.md#the-licence-what-your-game-needs)).
The example project's art and music are MIT-licensed too, so you may use them in
your games. Fonts keep their own licences: an export carries each font's licence text (the
font's *Licence* field), which the SIL Open Font License and most others ask for.
