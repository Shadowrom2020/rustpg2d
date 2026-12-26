# 16. Troubleshooting

**The editor or the game doesn't start, or shows a message about the graphics driver.**
R(ust)PG needs Vulkan on Windows and Linux and Metal on macOS (on Windows DirectX 12 alone is not
enough since 0.42); a software renderer alone isn't enough. Install the graphics card's current
driver from its maker (NVIDIA, AMD, Intel: it brings Vulkan); in a
virtual machine, turn on 3D acceleration. See [Getting started](01-getting-started.md#installing).

**A game stops, or does something strange, and nothing says why.**
Its log does: `log.txt` beside its save games ([The player's guide](15-players-guide.md#when-something-goes-wrong-the-log)). While
you make the game, *Messages* on the Play tab's bar lists the same lines, each with a link to its place;
the log of a game in its *Own window* is beside the project's saves ([Play-testing](02-the-editor.md#play-testing)).

**Windows says "Windows protected your PC" / macOS says "Apple could not verify…".**
R(ust)PG and the games it exports aren't signed with a publisher certificate. Windows: *More info ›
Run anyway*. macOS: *System Settings › Privacy & Security › Open Anyway*. See
[Getting started](01-getting-started.md#installing) and [Publishing](14-publishing.md).

**The file dialogs don't open on Linux.**
They need a running xdg-desktop-portal (standard on GNOME and KDE desktops). You can always type the
path instead. On macOS a file dialog is modal: the editor waits until it closes.

**Problems says the project uses SRD 5.2.1 content.**
The project has races, backgrounds or stat blocks of the SRD, whose licence (CC BY 4.0) asks for an
attribution in the game. Tick *The SRD's content in the game* on the *Rules* page: the Credits page then
carries it. See [The SRD 5.2.1 rules](19-srd-rules.md#the-licence-what-your-game-needs).

**A banner says a file could only be read in part.**
An entry of a definitions file or a map object couldn't be read (a typo from a hand edit, or written
by a newer version). The editor left it out and backed the file up next to itself (`items.ron.bak`,
`village.map.bak`). Fix the entry in the file: the editor reads it again when it changes. See
[The editor](02-the-editor.md#files-the-editor-can-only-read-in-part).

**A banner says files changed on disk.**
Another program (or an AI agent) changed project files while you had unsaved edits to them. Choose
*Take the files' version* to read the new files (your unsaved changes there are dropped) or *Keep
mine* to keep your edits (saving writes them over the files).

**The status bar says changes were recovered, or work was set aside.**
*Recovered changes made after … was last written*: the editor stopped (a crash, a power cut) right
after you saved, before it wrote the project file; your saved work was in its working copy and is
in the project file again. *The project file changed since it was last open here; the work there
was set aside in …*: the project file was replaced (e.g. by an older copy) while it was closed,
and its last working copy held changes the file doesn't have. Nothing is deleted: the named folder
holds those files; open it with *Open project folder…* to get them into a project file of their
own. See [Getting started › Projects are one file](01-getting-started.md#projects-are-one-file).

**A project file "(changed 1)" appeared beside mine.**
Something else changed the project file while the editor had it open (another editor on the same
file, a sync tool), so the editor saved your work as that copy instead of overwriting the other
change. Open both and keep the one you want.

**The export refuses a game runner "built from another engine".**
In a source build, the runner for that platform is older than the editor; a game exported with it
might not read your maps. Rebuild it with the command the message names (e.g.
`cargo build --release --target x86_64-pc-windows-gnu -p rustpg-game` for Windows). The release
downloads always ship matching runners.

**Enemies I placed don't come back.**
Characters placed directly on a map stay defeated. Use an [enemy spawner](04-objects-and-zones.md#enemy-spawners)
for enemies that return.

**A trigger runs twice / two conversations show at once.**
Every trigger whose conditions hold runs, and conditions are checked before any action. Give such
triggers conditions that exclude each other ([Events › How triggers run](07-events.md#how-triggers-run)).

**A script doesn't see the answer to a choice.**
`choice` and `say` are queued and run after your function returns; continue with `then_call`
([Scripting](08-scripting.md#immediate-and-queued-functions)).

**Music has a short gap at the loop.**
Use Ogg Vorbis or WAV at 44.1 kHz; the engine makes the loop seamless, and a track whose length is a
multiple of 4096 samples plays exactly as it is.

**My asset library didn't get the newest starter assets.**
The library only gains assets it doesn't have yet, so your edits are never overwritten. Changed
ones come as an update: the Library tab's *Packs and sources* offers the starter library's newer
version and shows what it would change ([The asset library › Updating the
library](11-asset-library.md#updating-the-library)). To start over from the newest starter set,
back up the library folder, delete it and open the editor.
