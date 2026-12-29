# 2. The editor

![The editor with the village map open](../images/editor-map.webp)

## The window

The editor is one window of **tabs** that can be arranged: drag a tab by its title to another
place, or to an edge of another tab to split the room between them. Where the panels are is
kept for the next start, for each project ([Layouts and windows](#layouts-and-windows);
[Preferences](#preferences) puts it back as it was at first). Any tab can also be **torn off**
into a window of its own: a map on one screen, an item on the other. From top to bottom:

- **The menu bar**: the arrows *Back* and *Forward* first, then *File* (save all, close the
  project), *Edit* (undo, redo, rename, preferences), *View* (back, forward, the command palette,
  larger, smaller, reset layout), *Defs* (a new definition, duplicate, delete), *Packs* (share and
  install packs), *Meta* (tags, folders, favourites, notes), *Map* (open, new, resize, the events
  graph, close, the map's settings, a link to another map, and in submenus what changes what is on
  it: *Place*, *Ground*, *Selection* (copy, cut and paste share one clipboard with Ctrl+C / Ctrl+V
  in the map view, and what a command makes is selected there), *Routes*, *Build*, *Structure*,
  *Outliner*), *Find* (go to anything, find usages), *Settings* (find a setting of the game),
  *Check* (check the project), *Assets*
  (the **asset library**, Ctrl+L; reload art and scripts, clean up unused files), *Agent* (the AI agent server), *Help* (the
  manual for what is in front), **Play** (from the title screen, on this map, again) and
  **Window** (the [layouts](#layouts-and-windows), the windows torn off). Every
  entry is also in the **command palette** (**Ctrl+Shift+P**): type a few letters of what you
  want to do; it shows each command's shortcut. Where the bar has no room for every menu (a
  narrow window, a large size of everything), the last ones move into **More** at its end, each
  as a submenu there: nothing is out of reach at any size.
- **The breadcrumbs** under the menu bar say where the document in front is: its group of the
  Project browser, its kind and its name (`Characters > Elder`, `World > Maps > village`,
  `Settings > Rules`). Each part is a link: the kind opens all of that kind as a tab, the group and
  the name show it in the Project browser.
- **The Project browser** on the left: everything in the game in fixed groups, the same place for
  the same kind of thing. *Game* holds the game's own pages (the Overview, Game, Hero & party,
  Rules, World, Look & feel, Title & menus, Sound, Languages, Scripts & plugins,
  Generate art, AI agents, Publishing); *World* the World view, the [Balance page](04-objects-and-zones.md#the-balance-page), the maps, structures, ground
  materials and scatter sets; then *Objects*, *Characters*, *Items*, *Rules*, *Story* and *Art &
  sound* with their kinds and how many there are. A click opens it as a tab, *+ New* beside a
  kind makes one. The filter at the top keeps what fits; **From the library…** under it opens
  the [asset library](11-asset-library.md#taking-assets-into-a-project), where ready-made assets
  are taken from (a kind's page, *Show all*, has *Add from the library…*: the library's assets of
  that kind). **Drag** a row onto a form's field that
  names one of its kind (an item onto a recipe's result, a character onto a quest's giver): the
  field lights up green and takes it when you let go, one step to undo. A field of another kind
  lights up red, says what it names beside the pointer and refuses it. Characters, objects, items
  and structures can also be dragged onto a map to put them down there.
- **The documents** in the middle: the **Overview** (the checklist to a playable game, the guided
  tours, where the ready-made assets are (*Open the asset library*), what is in the project, the documents you worked on last in this project, the **notes**
  you wrote on its assets, each a link to it, another project), a map, a definition with its form
  and its workshop, a script, a settings page, the World view, the Play tab, the Help tab, each as
  a tab.
- **Problems** and **History** below (see [Finding things](#finding-things) and [Saving and
  undo](#saving-and-undo)).
- **Log** (*View › Log*, opened when you want it, beside Problems and History): what every command
  of this session did or said, newest first, a refusal in red. Type a few words into its *Filter*
  to see only those lines; *Copy* puts the lines shown on the clipboard, for a bug report or a
  note. Paths are written with your home folder as `~`, as the status bar writes them.
- **The status bar** says what was done last, whether everything is saved, how many errors and
  warnings the last check found (both with a project open; *not checked* before the first check,
  a button that checks), and the frames a second. What runs beside the editor shows there in
  its own colour while it runs (*Exporting: …*, a pack being read or installed, *Generating art*,
  *Writing the project file*); a click shows its page. A project is checked by itself a moment after
  it opens. A message too long for the bar ends
  in "…"; rest the pointer on it to read all of it.

**Guided tours** (the Overview's *Learn by doing*: *Your first map*, *A character who talks*, *A
quest*) show their steps in a small window and frame the control to use; nothing is done for you.
A step is ticked when it is done: in the project (a map painted, a quest given a giver), or in the
game in the Play tab (a character talked to, the quest taken and finished). The game in its own
window can't be seen: the step says so and offers *I did it*. A tour goes on where it was after the
editor starts again, and one followed to the end says *Done* on the Overview, where it can be
started again.

![The Overview: the tours, the checklist to a playable game and what is in the project](../images/editor-overview.webp)

**F1** opens the manual in the Help tab at the part about the tab in front (each settings page has
its own); with the pointer on a
field's label it explains that field. The Help tab shows the manual with its pictures (built into
the editor: it works offline), each as wide as the text at most, its caption beneath; a click shows
a picture at its full size (*Close*, Escape or a click beside it puts it away).

**Back and forward**: the editor remembers the documents you looked at, in order, as a browser
remembers pages. The two small arrows at the left of the menu bar, **Alt+Left** / **Alt+Right**
(not while typing in a field) and the mouse's back and forward buttons go back and forward
through them; *View › Back* and *View › Forward* do too. A tab you closed meanwhile opens again;
a map gets back what was selected on it. Going somewhere new after going back forgets the
places ahead, and a definition deleted meanwhile is passed over.

![The Help tab with this chapter](../images/editor-help.webp)

### Layouts and windows

**A tab's menu** (right-click its title):

- **Pin** keeps the tab at the left of its group, marked `|` and bold, without a cross; *Close
  others* passes it over, and it opens again with the project. *Unpin* makes it an ordinary tab.
- **Close others** closes the other tabs of the group, but the pinned ones.
- **Move to a new window** puts the tab into a window of its own, beside the main window, as large
  as its group was. Dragging a tab out of the window, or dropping it where no group takes it, does
  the same where you let go. A map's tab, the Play tab with the game running, a form: everything
  works there as in the main window, with the same shortcuts. In a window of its own a tab's menu
  has **Back into the main window**; closing the window puts all of its tabs back. A tab dragged
  out of such a window and let go over the main window goes back into it; let go over another
  window it moves into that one, into the group it was let go on. An asset dragged from the
  Project browser or the Library tab can be let go on a field or a map in another window too;
  while it is carried over the other window, the field under the pointer there lights up as in
  the main window (green: it takes it, red: it doesn't, with why beside it), and so does a map
  (green where it is put down: a character, a prop, an item, a structure).

The **Window** menu:

- **Layouts**: *Standard* (the Project browser left, Problems and History below), *Maps* (a narrow
  browser and a low strip below: room for the map), *Writing* (the manual and Problems at the right
  of the documents, for scripts, dialogs and quests) and *Wide* (the documents across the whole
  window, the browser, Problems and History sharing a narrow column). They arrange the main
  window: the documents open there go into the layout's documents' place, the windows torn off
  stay as they are.
- **Save this layout**: keeps the arrangement as it is now (the panels, the windows torn off and
  where they stand, the pinned tabs) under a name of yours; it is listed under *Yours* (with
  *Forget*) in every project.
- **Move the tab in front to a new window**, the windows torn off (a click brings one forward) and
  **Bring all windows back**.

Each project keeps its own layout: where the panels are, its pinned tabs, its windows torn off
with what they show. A project opened for the first time starts from the layout you used last.

### A map's tab

A map's tab shows it **isometric**, as the game does: the ground as diamonds, everything standing
upright at its feet. Its bar holds the **tools**, what is shown (the grid, zone areas, blocked
tiles, the light at an hour, the weather), the zoom
and **Events graph** ([Events › The Events graph](07-events.md#the-events-graph)). Where the bar
has no room for all of it (a narrow window, a large size of everything), the switches of what is
shown move into the **Show** menu and then the zoom and the events graph into **More**: buttons
with a small triangle, *Show* lit while a switch in it is on. On the right the
**Outliner** lists what is on the map (characters, objects, items, scenery, zones; searched) and
the **Inspector** under it shows what is selected, or the map itself when nothing is. The active
tool's choices are on the left.

| Key | Tool |
|---|---|
| V | **Select** (the default): select, move and copy things; Alt+drag selects a region of tiles |
| P | **Terrain**: paint the ground with materials (brush, line, rectangle, fill; [ and ] change the size) |
| N | **Place**: characters, objects, items, scenery, structures and scatter sets, picked on the left |
| B | **Build**: walls along tile edges, rooms, houses and roofs ([Maps › Building walls, rooms and houses](03-maps.md#building-walls-rooms-and-houses)) |
| Z | **Zones**: spawn points, portals, transitions, trigger areas, spawners… |
| C | **Collision**: make tiles solid or walkable |

| Input | Action |
|---|---|
| Mouse wheel | Zoom |
| Middle-drag, Space+drag, arrow keys | Move the view (the arrow keys move along the screen) |
| R | Turn the selected thing, or the one about to be placed: 15 degrees for a prop that turns freely, a quarter for anything else; Shift+R back, Alt+R one degree |
| Right-click | A menu at that tile (play from here, paste here, what is selected); with Terrain: pick the material under the pointer |
| G / Home | Toggle the grid / the whole map in view |
| Ctrl+C / Ctrl+X / Ctrl+V | Copy / cut what is selected / paste it under the pointer ([Maps › Copying, cutting and pasting regions](03-maps.md#copying-cutting-and-pasting-regions)) |
| Ctrl+D / Delete | Duplicate / delete what is selected (a region: empties it) |
| Esc | Stop placing or building; else let go of the selection; else back to the Select tool |

Every map remembers where you were looking.

### Keys of the whole window

These are the first shortcuts; each can be changed on the [Preferences](#preferences) page.

| Key | Action |
|---|---|
| Ctrl+S | Save everything: maps, definitions, settings, scripts, painted pictures, translations |
| Ctrl+Z / Ctrl+Y (or Ctrl+Shift+Z) | Undo / redo |
| Ctrl+N | *New…*: a new definition or map, picked from what can be made |
| Ctrl+P | **Go to anything** ([Finding things](#finding-things)) |
| Ctrl+Shift+P | The command palette |
| Alt+Left / Alt+Right | Back / forward through the documents looked at (also the mouse's side buttons) |
| Ctrl+Plus / Ctrl+Minus / Ctrl+0 | Everything larger / smaller / at its normal size |
| Ctrl+Comma | Preferences |
| Ctrl+L | The asset library (the Library tab) |
| F5 | Play from the title screen, in the Play tab |
| F6 | Play on the map in front, where its view looks |
| F1 | The manual, at the part for what is in front |

### Preferences

*Edit › Preferences…* (**Ctrl+Comma**) opens the editor's own settings as a tab, the same for
every project and kept on this computer:

- **Theme**: *Light*, *Dark* or *As the system* (light or dark as the computer is set).
- **Size of everything**: from 75 % to 200 %. **Ctrl+Plus** and **Ctrl+Minus** make everything
  larger or smaller anywhere in the editor, **Ctrl+0** (*View › Normal size*) puts it back to 100 %.
- **Layout**: where the panels are and how large they are is kept when you move or resize them,
  for each project, and found again when the project opens (the documents that were open in the
  main window are not: their place holds the Overview; the pinned tabs and the windows torn off
  are). **Reset layout** (also *View › Reset layout*) puts the Project browser, the documents and
  the Problems and History panel back where they were at first; the documents open now stay. More
  in [Layouts and windows](#layouts-and-windows).
- **Shortcuts**: every command with its shortcut, searched by name or key. Click a shortcut,
  then press the keys it should be (**Escape** leaves it as it is). Keys another command has
  already are asked about: **Replace** (that command has none after) or **Keep**. *Reset* puts one
  back, *Reset all* every one. The menus and the command palette show the shortcuts as you have
  them, and they work at once. A map's tool keys (V, P, N…) and a text field's own keys stay
  theirs; while you type in a field only shortcuts with Ctrl and the function keys count.
- **Elsewhere**: the editor's other settings have pages of their own: the agent server's port and
  start on [AI agents](13-ai-agents.md), the Meshy account on *Generate art*, where packs come from
  on the [Library](11-asset-library.md) tab.

![The Preferences tab: the theme, the size of everything, the layout, the other settings' pages and the shortcuts](../images/editor-prefs.webp)

## Saving and undo

**Ctrl+S** (*File › Save all*) saves everything. A map's tab says *changed* and its title gets a
`*` while it has unsaved changes; the status bar says *unsaved changes* while anything does.
Undoing back to what was saved makes it clean again.

**One history** holds every change, to maps and definitions alike: a stroke of paint, a thing
placed, a structure, a pasted region, a field of a form, a definition made, renamed or deleted,
a setting, and what an AI agent did. **Ctrl+Z** and **Ctrl+Y** step through it, in whatever tab
is in front; the **History** tab lists the steps by name, newest first. A change in a form is
named by the definition and the field: *Small red-roofed cottage: Ridge*, *…: States, an entry
added* (or *removed*, *moved*), *Game settings: It starts on*; a change in a map's Inspector
by what was changed there: *elder: Facing*, *Zone bark_well: Width*, *village: Darkness* (the
map's own settings); a change in an event sheet in its own words: *guard: an event added (When it
is defeated)*, *…: an action added to When the player uses it or talks to it (Dialog)*, *…: a condition removed*, *…: an
action moved*; a tag, a folder or a deletion by whose it was: *Potion: tag "food"*, *Apple:
deleted*. What
you type into one field is one step (until you move to another field), named once. A text field you are typing in keeps Ctrl+Z
for its own text, and a picture being painted has its own undo while the pointer is over it.
Renaming a definition renames it in the maps and scripts too, and its tab follows it; undoing
renames it back. Deleting a definition closes its tab (undoing brings the definition back, not the
tab).

A step that changes much says what it did in a **toast** at the bottom right, for about six
seconds (longer while the pointer rests on it; its cross closes it): a command from a menu, the
palette or a definition's buttons (deleting, duplicating, renaming…), a fix from the Problems
list, assets added from the library, a pack installed or taken into the project, the clean-up of
unused files, a flag or variable renamed everywhere, a change to several definitions at once.
While its step is still the latest of the history the toast has **Undo**. Something refused gets
a toast in red. Typing into a form, painting and placing on a map make none: the status bar says
those, and Ctrl+Z is at hand. At most three toasts show; they never take the keyboard.

Closing the editor, closing the project or opening another one with changes that aren't saved
asks first: **Save and go on**, **Don't save** (what isn't saved is lost; the files stay as they
were) or **Stay**. A rename that changes an id and *Use another…* in Problems change every map and
script that names it, open or not: they are written to the project at once (their toasts say so),
so *Don't save* doesn't take them back; **Undo** does, writing the files back.

**Delete…** on a definition (its tab's button, a right-click in the Project browser, *Defs ›
Delete definition…*) deletes it at once when nothing uses it (the toast's *Undo* brings it back).
When something does, it asks first: *Mara is used in 3 places*, each place a link (a map where she
stands, a quest she gives, another definition, a script), with **Delete anyway** (one step; what
pointed at her shows up in the project check) and **Cancel**. **Rename…** asks for the new name;
under **More** the id can change too, with how many places follow it.

## Finding things

**Go to anything** (**Ctrl+P**, *Find › Go to anything*) opens a search box at the top of the
window. It finds maps, definitions of every kind (by id and name), script functions, the named
characters and objects and the zones of every map, the lines of dialogs and choices, and the
game's settings (by their names: a setting opens its page, as *Find a setting* does). Letters
only need to come in order (`hpot` finds *health_potion*); exact ids and names come first. Arrow
keys and **Enter** (or a click) go there: a map opens, a definition opens in its tab, a function
opens in its script at its line, a character or zone is selected on its map, a dialog line
selects whoever says it. **Esc** closes the box.

**Where something is used**: a definition's tab lists it under **Used by** (the placed copies and
spawners on every map, the events that name it, other definitions, script lines, the settings),
each a link (*Find usages* in its header gives the same list as text, as scripts and AI agents
get it). Look there before deleting or changing a definition.

**Problems** (the tab below the documents; *Check › Check the project*, or **Check the project**
in the tab or on the Overview) lists what is broken in the project, grouped by where it is:

- **errors** (something is missing or can't work): definitions that refer to ids that don't
  exist or whose picture or sound file is missing; placed things whose definition is gone, events
  and loot naming unknown ids or script functions that don't exist, portals and transitions to
  missing maps, spawns or zones, spawners of unknown characters; unknown ids and compile errors
  in scripts; entries a map or definitions file had to leave out when it was loaded (they are lost
  when the file is saved again);
  characters' daily schedules that can't be kept (since 0.41): a stop off its map or on a tile no one
  can walk to from where the character is placed, a stop on furniture its map doesn't have or that has no
  spot to use, an activity *at* a prop the map doesn't have;
- **warnings** (probably not what you meant): maps no portal, transition, map edge, world map, event or
  script leads to from the start map, quests without stages, an activity that works at nothing (a
  smith, a farmer, a woodcutter, a miner or a worker with no *At* and nothing on its tile or in front of it), script functions defined twice,
  untranslated texts and leftover translations per language, and what *Publishing* checks before
  an export (the start spawn, the player character, languages without a file); and on a map lit
  *Indoors* (since 0.41, the **interiors check**): a room with no way out (no door to another room and
  no doorway, on a map that has a way away), a door between two walls with no room on either side,
  a map with no lamp, candle, fire or window (dark but for the dim fill), a window on an inner
  wall (one with a room on both sides: no day comes through it), and a stair or portal up or down
  to another indoor map with nothing there leading back;
  and **unknown fields** (since 0.45): a field in `project.ron`, a file of `defs/` or a map that the game
  doesn't know, mostly a name mistyped in a hand edit or by a tool. It is said where it stands, with the
  name that may be meant: *items.ron, potion: unknown field `max_stak` (did you mean `max_stack`?)*. The game
  ignores such a field, and the editor leaves it out the next time it saves the file: put its value
  under the right name first.

A click on the place goes there: a definition opens, a thing or zone is selected on its map, a
script opens at the line. Errors come first, then warnings, each by area; more than twenty of one
kind are folded behind *and N more of this kind*. A quest's own worries (what its tab says: a
step that waits for a giver it hasn't, nothing that starts it) are in the list too. Some entries have their fix beside them: something that doesn't exist
can be **Created**, **taken from the library** when the asset library has it, or replaced
everywhere by **another** one that exists (*Use another…*); *No player character is set* and a
start map that doesn't exist offer the ones to **choose** from (*Choose one…*). *The start map has
no spawn point* offers **Add a spawn point** (one on the start map's free tile nearest its middle,
named as the setting says: one step), and a plugin that needs a newer script API **Switch it off**
(the game leaves it out anyway; its files and values stay), or **Take the library's version** when
the asset library has one this editor runs. A window on an inner wall offers **Take it away**, and a
stair to a level with no way back **Add the way back** (a spawn beside where the stair arrives and a
portal on it leading back, named `from_…` and `to_…` after the maps). After a fix the project is checked again. The status bar shows the counts of the last check.

Checking everything takes a moment, so it is done once when the project opens and then when you ask. Once something changed after the
check (a field, a map, an undo, a script saved, files another program changed), the tab says
**The project changed since this check.** with **Check again** beside it, and its list and the
status bar's counts are dimmed: what you mended by hand stays listed until you check again.

## Play-testing

![The Play tab: the game in the market square started with a test setup, its bar above, the State panel beside it with the flags, variables and bag](../images/editor-play.webp)

The game runs in the **Play** tab, drawn by the engine as players see it: **F5** starts it from the
title screen, **F6** on the map in front where its view looks; the map's right-click menu starts
it on that tile. Everything is saved first (the game reads the project's files). Its bar:
*Restart* (as it was started, from the title screen, on the start map), *Pause* and *Step*, the
*Speed* (a quarter to four times), *Inspect* (a click on a character, prop or item instead of
playing opens a little menu: **Its place on** its map, the map's tab with it selected, or **Its
definition**; something that came in play, a spawned monster, has only its definition; Alt+click
does it any time), *State* (the running game's flags, variables, quests, party and bag, seen and
changed), **Debug** (what events did, and what can be drawn over the game: *Debugging events* below), **Console** (the developer console under the game: its lines, and a line to type and
**Run**), **Script errors** (what went wrong in the scripts while the game ran, red with their
count, and shown by themselves when a new one comes; a click on one opens the script at its line;
a line run in the Console or by *Run in the game…* that fails is listed there too, as
`console LINE: …`, at the line of the function it failed in; so is a script function whose
calls keep taking more than 4 ms, as `calling NAME(): slow, …`: chapter 8, *Limits, errors and
debugging*), **Messages** (what the game found wrong while it ran, and why an event did nothing: *Show emotion: no character
'Mira'*, *no world map 'north'*, a picture that can't be read; since 0.45. The newest is at the end, with the play time, how often it
was said, and where: a click on the place opens the script function that ran, the character or prop whose event it was on
its map, or the map. *Kind* shows one kind alone, *Clear* forgets them, and **From the own window** shows the log of a game
started with *Own window* instead),
*Test setup…* and *Own window* (the same start in the
game's own window, as players run it: for the last check). *Own window* refuses a game runner
built from another engine version than the editor (a build from source whose game wasn't
rebuilt): the message line says so, and `cargo build -p rustpg-game` mends it.

### Debugging events

*Debug* opens a panel beside the game (since 0.47). At its top are five switches for what is **drawn over the game**, all off at first; they
stay on when the panel is closed, until the game is started again:

| Switch | Draws |
|---|---|
| **Zones and events** | The zones of the map with their names and what their events wait for, placed things with events of their own, and the map's own events, listed at the left edge as they have no place |
| **Hitboxes** | What stops walking: blocked tiles, scenery, and the box of every character, prop and item |
| **Use spots** | Where a seat, a bed or a workplace is used from, and the way its user faces |
| **Ways** | The ways characters are walking now, and where to |
| **Sight and senses** | How far hunting creatures see the party now, by the light, and what they sense without seeing (blindsight, tremorsense, truesight). The filled ring is their sight in the light the hero stands in, the thinner one half of it, which reaches behind walls and trees too, the smallest where they always notice; the label says the tiles. Hearing isn't drawn: the game has no hearing range |

Under them the panel tells what the game's events do:

- **Running now**: the events under way, each with the action it is at and how many are still to come.
- **Changed just now**: every flag, variable, quest, item, sum of coins and so on that changed in the last ten seconds, from what to
  what, and **by event** N; *by no event* is what the player, a fight or the *State* panel did.
- **Last events**: the newest at the top, 200 are kept from the start of the game. A click on the **place** (*village, Mira*) goes to where the
  event is written: the character or zone on its map, the item, the quest. A click on the event itself shows it below.
- **The event** picked: its actions one after another and what each changed, whether an *If* held, which event set it off. **Back** and
  **Forward** go through its actions, and *Until here* says all it had changed by then. This only looks at what was recorded: the game isn't taken back.
- **Flags, Variables and Quests** as they are now, searched by name, those changed in the last ten seconds marked with their event.

Nothing of this is in a game played by itself or exported: neither the record nor the drawings.

What you **save while you play** here, in the Play tab or in *Own window*, is no part of the project file: it goes to a
folder of the project's own, `~/.local/share/rustpg/games/<project>/saves` (Windows: `%LOCALAPPDATA%\rustpg\games\<project>\saves`,
macOS: `~/Library/Application Support/rustpg/games/<project>/saves`), with autosaves, the pictures of the saves and the log of
the own window (`log.txt`). `<project>` is the name the file had when it was made with some letters and digits behind it;
the Overview says the whole path under the file's. A project worked on as a folder (`RUSTPG_FOLDER_PROJECTS=1`) saves in its own `saves/`.

**Closing the Play tab stops the game**: its music and sounds end with it, and opening the tab
again starts a new game. The same happens when the tab goes with a window of its own (closed by
the cross on its tab there) or when the project is left. A Play tab only hidden behind another
tab, or moved into a window of its own, keeps its game running, music and all.

The game's own windows (the shop, the character window, the creator) are laid out for a window
at least 720 high, as the game's window opens. A Play tab smaller than that shows the game larger
and scaled down to fit, the way a small window of the game would show it: nothing is cut off,
only smaller. Make the Play tab larger (or the editor's panels beside it smaller) to see it at
its real size.

### Test-play from here

![The right-click menu and the Test setup window](../images/editor-test-setup.webp)

**Right-click on the map** (with the Select tool) for a menu at that tile:

- **Play from here**: a new game on this tile.
- **Play from here with the test setup**: on this tile with what the test setup says, to test a
  late scene without playing up to it.
- **Test setup…** opens the window (also in the Play tab's bar).

The **test setup** holds the hero's **level** and **class**, **items** (into the bag), **flags**,
**variables**, **quests** at a stage (or done), the **time** (hour and day; off = the project's
start hour; the day as the game counts it, 1 on the first day: a calendar shows *Spring 3* for
day 3) and the **party**: placed characters by name, on any map, who join as companions (a name
nobody on the maps has is marked).
Every change in the window is kept at once (*Forget it* empties it); the Play tab's *State* panel
also keeps what a running game holds as the setup (*Keep as the test setup*). It is kept per
project in the editor's settings (not in the project). The editor writes it as
a save game (in its own settings folder, not among the project's saves) and starts the game with
it, so the map's *Map enter* triggers don't run, as when a game is loaded.

Play-tests run in developer mode:

- **Scripts reload live**: saving a script in the editor reloads it in the running game within
  half a second. A script with an error keeps the previous version running and shows the error.
- **F4 opens the developer console** (with the Play tab in front): give items, set flags and
  variables, jump in time, teleport, call script functions and run any line of script. The bar's
  *Console* shows the same console as a panel under the game, with a line to type. See
  [Scripting › The developer console](08-scripting.md#trying-scripts-while-the-game-runs).
- **Run in the game**: right-click a function in a script's outline. A function with parameters
  asks for their values first (as a script writes them: `3`, `"Ann"`, `true`). The script is
  saved, the call runs in the Play tab's game (started on the start map when none runs) and what
  comes back shows in its *Console*.
- **F3** shows the debug overlay (collision, zones, map edges, hitboxes).
- *Play-tests start in* (the *Languages* page) starts them in another language.

Exported games never have the console.

## Files and folders

Another project is made or opened under **Another project** at the end of the Overview (*Close
this project* there leads back to the start): *A new game* (its name, where it is kept, with the
basics from the asset library or empty, whether players make their own character, the hero's
sex, the first map's size: see [Getting started › A new
project](01-getting-started.md#a-new-project)), *Open a project* by where it is (*Browse…* for a project
file, *A folder…* for a project's folder) and the projects worked on lately. Fields that name a
file (a texture's picture, a sound, a material's texture, a font) have a *Browse…* button; a file
from outside the project is copied into the project's `textures/`, `materials/`, `sounds/` or
`fonts/` folder.

A project is one file, `<name>.rpgproject` (see [Getting started › Projects are one
file](01-getting-started.md#projects-are-one-file)). The Overview shows where it is. While it is
open the editor works on a copy of its files, laid out like this. You rarely need to touch them directly; the editor writes them, and the project file follows
within two seconds.

```
project.ron           the game's name, start map and spawn, player character and settings
defs/                 the definitions: items, props, characters, materials, scatter sets,
                      textures, sounds, fonts, quests, spells, recipes, achievements,
                      structures (text files)
maps/<name>.map       the maps
scripts/*.rhai        the scripts (all files share one namespace)
textures/, materials/ the images (tilesets/: pictures of tiles from before 0.21, used as textures)
sounds/               WAV and Ogg Vorbis files
fonts/                TTF / OTF fonts and their licence texts
lang/<code>.ron       translations
```

The games saved in play-tests are not among them ([Play-testing](#play-testing) says where they are); only a project worked on as
a folder has them in it, in `saves/` (never exported).

All text files are plain RON. To keep a project in version control as files, develop it as a
folder: with the environment variable `RUSTPG_FOLDER_PROJECTS=1` the editor opens project
folders as they are instead of converting them (that is how the example game is kept in
R(ust)PG's own repository).

**Repository mode** (for working on R(ust)PG itself): the editor started with a checkout of the
R(ust)PG repository as its current folder (e.g. `cargo run -p rustpg-editor` in the
repository) opens the repository's `example_project/` directly, as a folder, and uses the starter
library (`assets/starter_library/`) as its asset library: *Send to library*, the
Library tab and the agent server's `library_send` change the repository's files. A project given
on the command line opens instead of the example; `RUSTPG_LIBRARY` still picks another library,
and `RUSTPG_REPO=0` turns the mode off. The starter library isn't filled from a starter set in
this mode (it is the starter set), so assets deleted there stay deleted; after changing it, run
`cargo run -p rustpg-editor-core --example starter_history`. The example's models, pictures and sounds that are the
library's are not in git a second time: opening the example puts them in place. After changing one, or adding one that the
library has too, run `cargo xtask fill-example --list`. Releases publish it as
the pack `rustpg-starter-library-X.Y.Z.rpgpack` with the `index.ron` that offers it
(`cargo xtask-dist` writes them, or `cargo run -p xtask --features dist -- starter-pack DIR` alone).

### Cleaning up unused files

Models, pictures and sounds you add and never use make the project bigger. **Assets › Clean up
unused files** lists what the project has but doesn't use:

- **3D models, textures, sounds, ground materials and fonts** whose id nothing names: no map,
  character, item, prop, race, quest, cut-scene or other definition, no project setting, and no
  script or plugin file (an id that appears anywhere in a script's text counts as used, also inside
  a longer string). A used model's rig template and a used material's footstep sound count as
  used. So do the bodies the character creator offers, pieces (hair, outfits) that fit a used
  body, the mannequin and *Emotions* textures.
- **Stray files** in `textures/`, `models/`, `sounds/`, `materials/`, `fonts/` and `tilesets/` that
  no definition points to (pictures, models, sounds and fonts only: a folder's credits stay).

The project is saved first. Each entry shows its size; everything is ticked at first. **Delete the
ticked** deletes them (a definition goes with its files, unless something used shares them);
**Keep all** deletes nothing. Everything deleted is copied first into a folder beside the project,
`<name>-backup-cleanup` (then `-2`, `-3`…), with the definition files as they were; copy files back
from there to undo. The history is emptied of the definitions' steps (they would bring a deleted
definition back without its files).

When you **close the project or the editor**, or open another project, the same window opens by
itself first if the project has at least five unused assets you haven't kept (not for a project
made in this window, which has nothing to clean up yet; what a new game came with, its ground,
walls and hero, is never offered then, and the window from the Assets menu lists it apart,
unticked, under *Came with the new game*), with *Before you go: this project
has files nothing uses* on top: *Delete the ticked*, *Keep all* or the window's close button, and
the editor goes on (it looks at the project as it is saved: changes left with *Don't save* aren't
written). What you keep (unticked, or *Keep all*) is remembered for the project: it isn't offered
when it closes again, and comes unticked in the window from the Assets menu. Rig templates
(`rig_…` models) are editor tools: they are never offered for deletion.

Exported games leave unused assets out whether or not you clean up (see
[Publishing](14-publishing.md#what-you-get)).

### Files changed outside the editor

The editor watches the project's files (in a project file's working copy). When something else
changes them (another program, an AI agent, a `git pull` in a folder project), it reads them again
by itself if you have no unsaved changes there, also on a map that is open; otherwise a bar at the
top asks: *Take the files' version* or *Keep mine*. A script open in a tab does the same, in view
or not, also when the editor itself writes it (a rename, a plugin): unchanged, it takes the
new text; with changes typed in it, its tab asks *Take the file's* or *Keep mine*, and saving it
waits for the answer, so nothing is written over. A hook's *+ New function* doesn't write into
`hooks.rhai` while a tab of it has changes not saved (shown or not): a toast beside the button
says to save it first.

### Files the editor can only read in part

A definition entry or a map object that can't be read (a typo from editing a file by hand, or
something written by a newer version) is left out instead of stopping the whole project from
loading. A bar under the menus says so until you dismiss it, the Problems tab lists which entry
it was, and the file is backed up next to itself (`items.ron.bak`, `village.map.bak`) before the
editor could save it without that entry. The game
logs the same and runs with the rest. Fix the entry in the original (the backup holds it as it
was): the editor reads a file again when it changes on disk (see above).
