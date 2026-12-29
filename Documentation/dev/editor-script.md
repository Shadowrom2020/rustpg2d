# The editor's script words

Reference for driving the editor's window from a script (`RUSTPG_STUDIO_SCRIPT`), for sessions
and people verifying editor features. CLAUDE.md holds the rules (scratch folders, verification);
this file holds the words. Every word `run_script` knows has its own entry here: the test
`every_script_word_is_in_the_reference` in `main.rs` fails and names the word until it has one.
The words are one table, `crates/studio/src/words.rs` (`WORDS`, a word a line in alphabetical
order: test `the_word_table_is_in_order`): a `Page(…)` is the word of a page or workshop that
answers with a line (what it does is in the page's own file), a `Window(…)` one of the window's own
(input, tabs, the map view, the Play tab) or one that prints more than an answer (what it does is a
function in `crates/studio/src/windowwords.rs`).

## Running a script

```sh
RUSTPG_STUDIO_SCRIPT="wait 2; status; tab def:item:potion; goto elder; pick 0; palette rename; map.open house; edit.undo; tab play; shot /path/a.png; quit" \
  target/debug/rustpg-editor <project> [--map M --spawn S]
```

- Words are separated by `;`. A line that is no script word is a **command of the editor**
  (`crates/editor-core/src/commands.rs`; a word with spaces in double quotes:
  `defs.make prop file:"/a b/c.png" Name`, `commands::words`).
- Set the scratch `RUSTPG_EDITOR_CONFIG` / `RUSTPG_LIBRARY` / `RUSTPG_SETTINGS_DIR`,
  `RUSTPG_REPO=0` and `RUSTPG_FOLDER_PROJECTS=1` (and `HOME`, `RUSTPG_MUTE=1`) for test runs.
- `RUSTPG_OFFSCREEN=WxH` runs the same without a window (0.45, `offscreen.rs`): the editor draws every frame into a
  picture of W x H pixels at scale 1, nothing opens or flashes on the desktop, no display is needed, and the script
  works as in a window (clicks, keys, typing, `shot`, the map view, the Play tab). What is otherwise: a tab torn off into a
  window of its own is drawn inside the picture, the clipboard is the script's own, links aren't opened,
  and the frame rate is 60 whatever the screen's (`RUSTPG_VSYNC=0`: as fast as it can). *Own window* games
  started from it inherit the variable.
- A window a script drives keeps the keyboard whatever window has the system's focus.
- Build first (`cargo build -p rustpg-editor`): the script runs the binary, not the sources.
- Words that want something not given say so and do nothing: no word panics on what is left out
  (`every_script_word_survives_missing_words`).
- Find a control's place in a screenshot (crop it with PIL when small), or better, by its name
  (`clickon`, `where`, `labels`).

## What `status` prints

`status` prints a `[status]` line (`fps=N`, the shell's state, `sounding=N` = the playings of
sounds heard now, game and editor, then the game's line cut short; the first line adds `notices=N`
while the bar of what a load left out shows, `Workspace.notices`; `nav=K/N` = back and forward;
`jobs=[…]` while something runs beside the window: an export, a pack job, art, the project file
written), and then, when they apply:

- `[game]` the running game's own line in full (its clock, flags, variables…; ends with
  `consolelines=N scripterrors=N messages=on|off:all|KIND:N[:ownwindow] inspected=DEF#UID|- playsize=WxH`, the game's screen in its points,
  at least 1024 x 720: a smaller tab is scaled; with a saved size other than 100 % the script's
  `size W H` is in points); `play=none` without a game.
- `[mapview]` the map in front: `map=NAME size=WxH`, the tool, `at=X,Y` (the tile in the middle of
  the view), `stops=eUID|- hidden=N locked=N parallax=on|off:LAYERS`; after `sel=[…]` come
  `placed=[X,Y@DEG …]` (each selected thing's feet in world pixels and its angle in degrees, `q` after
  the angle when it keeps quarter turns) and `turn=DEG` (how the Place tool's next one is turned);
  after `place=ID` comes `along=off|on:own|on:STEP` (the Place tool's *Along a line*, its spacing in tiles, `own`: each
  piece's own length; 0.43), with `:cornersN` after it while N corners are clicked and the line isn't placed yet.
- `[names]` the Flags and variables page; `[dialog] shown|waiting|none made=N[ line=SPEAKER:TEXT][ error=…]`
  the event sheet's dialog-box preview; `[publish]` the Publishing page (`result=running:STEP K/N|done|cancelled|failed icon=file|portrait|model|emblem:WxH`).
- `[script] file:saved|changed:problemsN:functionsN[:suggestions …][:line=N][:find=TEXT:K/N[:all=TEXT:M]]`
  while a script's tab is in front (`:line=` while a line gone to is marked).
- `[sound]`, `[texture]`, `[spell]`, `[char]`, `[prop]`, `[nodes]` while such a tab is in front (as
  the word of the same name prints).
- `[said]` the editor's last message; `[world] … link=MAP:ZONE|-` the World view (adds
  `picked=MAP:ZONE|- cards=[MAP@X,Y …] worlds=[WORLD:PLACES/ROUTES@X,Y …] place=WORLD:PLACE|-`).
- `[worldmap]` while a world map's tab is in front (as `worldmap` prints it).

## Waiting, pictures, ending

- `wait SECS` waits (1 without a number).
- `status` prints the lines above.
- `shot PATH` a picture of the whole window.
- `windowshot K PATH` a torn-off window through ImageMagick `import` (eframe takes no picture of
  immediate viewports; with `RUSTPG_OFFSCREEN` the part of the picture it is drawn in). Failed when
  the X server has no window of that title within 5 seconds (`wait` a moment after `tearoff`).
- `mapshot X Y W H PATH [ZOOM]` a picture of tiles as agents get it.
- `size W H` the window's size (in points with a saved size other than 100 %).
- `quit` ends at once, never asks.
- `closewindow` the window's close button, which asks when something is unsaved.
- `log [filter TEXT…|-|copy]` opens the Log tab (beside Problems and History) and prints
  `lines=N shown=N filter=TEXT|- copied=N newest=LINE|-` (the lines newest first, paths with the home
  folder as `~`); `filter -` shows every line, `copy` puts the lines shown on the clipboard.
- `leave` prints `-|quit|close|open|new` (what waits for an answer); `leave save|discard|stay`
  answers. The `project …` words refuse while something is unsaved.

## The window for real

- `click X Y [ctrl|shift|right]` a click at a window point (`right`: menus).
- `hover X Y` the pointer there.
- `drag X1 Y1 X2 Y2` a drag.
- `draghold X1 Y1 X2 Y2` a drag kept held until `dragrelease` (`wait`, `windowshot`, `status`
  meanwhile); a place outside the main window, in its points, is over another window
  (`windows places`): an asset carried there lights up the field or map under it.
- `dragrelease` lets go of the held drag.
- `wheel DY` the wheel at the pointer.
- `type TEXT` types into the focused field.
- `press KEY` `Enter|Escape|Tab|…` (any case: `press backspace`, `press end`, `press home`), also
  chords: `press ctrl+f`, `press ctrl+shift+p`, `press ctrl+a` (modifiers held, the key); Ctrl+C/X/V
  become egui's Copy/Cut/Paste, Ctrl+V pasting what the editor copied last. Editing the focused
  text field: `press ctrl+a; press backspace; type NEW`.

## Controls by name

Controls are found by their names in egui's accessibility tree of the running window
(`labels.rs`), the names the UI tests use.

- `clickon LABEL… [#K] [ctrl|shift|right]` clicks the control of that name: the exact name, else
  its start; a field over its row's label, a usable control over a greyed-out one; several are
  refused with their places, `#K` = the K-th in reading order. A last word `label` after a label
  means the row's label, not its field (`hoveron Stack size label; press F1`). A control still
  greyed out after a few frames is not clicked: `[clickon] "Save clip" is disabled: not clicked (X,Y WxH Button "Save clip" (disabled))`.
- `hoveron LABEL… [#K]` the pointer over it (a greyed-out one too, for its tooltip: its line ends with `(disabled)`).
- `where LABEL…` prints `[where] X,Y WxH Role "name"` for each.
- `labels [TEXT]` the named controls on screen: only what shows, canvases' controls where they are
  drawn; a control covered by a window or modal at its middle is left out. A colour well is named
  by its row's label, a value's parts `<Label> red|green|blue|alpha` or `<Label> 1|2`, a
  translation's field `Translation of <text…>`, a World view card by its map's name; a checkbox
  ends with `(checked)` / `(not checked)`. On the World view a way is picked by `click X Y` on its
  line; a second quick click opens its map at its zone.

## Tabs, documents and windows

- `tab NAME` opens a tab (`tab_named` in `shell.rs`): `def:KIND:ID` (`def:item:potion`),
  `kind:item` (everything of a kind as cards or a list, `Tab::Kind`), `map:NAME`, `graph:MAP`,
  `settings:rules`, `settings:hero-party`…, `script:main.rhai`, `overview`, `world`, `names`, `balance`,
  `publish`, `library`, `art`, `help`, `agents`, `prefs`, `play`, `problems`, `history`.
- `panel NAME SHARE` gives the group of panels holding the tab `NAME` (named as for `tab`:
  `project` is the Project browser, `problems`, `overview` the documents' place) `SHARE` of the
  split it stands in (0.05 to 0.95 of its width or height): the divider beside it moved by name,
  the same at any window size and after any layout (`layout::set_share`; after
  `view.reset_layout` the same words give the same panels). Prints `[panel] NAME 0.10 of its
  split`, or `[panel] NAME failed: …` (not in the main window, alone in it).
- `palette TEXT…` the command palette with that typed: prints
  its first eight entries as `[palette] K LABEL | DETAIL`.
- `goto TEXT…` *Go to anything* with that typed (as `palette`).
- `pick K` the K-th entry of the open palette (prints `[palette] answer: …` when it asks back).
- `new [KIND]` opens the *New…* gallery (`defs.make KIND [from:ID|library:ID|file:PATH] NAME`
  makes one without it; `library:ID` = starting as that asset of the library, with what it needs;
  `file:PATH` = from a `.glb` (a prop, or a 3D model for characters) / `.png` (a prop, a texture,
  ground) / `.ogg` / `.ttf` (a font)); `new map` opens *New…* on a map.
- `dropfile PATH` a file dropped on the window: *New…* with it (a pack too).
- `pickanswer PATH` what the next *Browse…* file dialog answers: a scripted run never opens a real
  one; `click` the button after it.
- `field KIND ID /POINTER VALUE` changes a field without the UI.
- `allfields on|off` = *Show all fields*.
- `setting /POINTER VALUE` changes one of the game's settings (the value is JSON:
  `setting /player "hero"`).
- `bulk KIND ID,ID… FIELD set|add|percent|formula VALUE…` a change of many as a kind's table
  makes it (FIELD = key, label or its start).
- `defask delete|rename KIND ID` the *Delete…* / *Rename…* windows of a definition (`KIND` `map`
  too) as the buttons open them; `defask cancel`; `defask` prints `-`, `delete:KIND:ID:PLACES` or
  `rename:KIND:ID:NAME>NEW:ID>NEW:PLACES[:why not]`. In the window click *Delete anyway*,
  *Rename*, *Cancel*, *More*.
- `crumbs` the breadcrumbs (`Items > Potion of Healing`).
- `menubar` the menus shown `| more=[…]`.
- `back` the document looked at before (`status` adds `nav=K/N`).
- `forward` the one after.
- `toasts` prints the toasts that show, `(undo)` / `(refused)`; `toasts undo` = the newest's Undo.
- `tearoff TAB [X Y W H]` *Move to a new window*.
- `tearback TAB|WINDOW|all` back into the main window.
- `windows` prints `windows=[1:map:village 2:play] pinned=[…] front=main|K`; `windows places`
  prints `places=[main:X,Y,WxH K:X,Y,WxH …]`: each window's inside on the screen, so a `drag` from
  the main window can be let go over a torn-off one at screen point minus main's corner; a tab let
  go there joins the group under the pointer (`windows::put_at`), an asset is handed over by
  `dragref::carry`.
- `pin TAB` a tab's menu: *Pin*.
- `unpin TAB` *Unpin*.
- `closeothers TAB` *Close others*.
- `closetab TAB` its cross, in whichever window: the Play tab's last view closed stops its game
  (`play=none`).
- `above TAB BESIDE` TAB above BESIDE, both in view: for a `drag` from one to the other.
- `layout [use|save|delete NAME]` prints `[Standard,Maps,Writing,Wide] own=[…]`.
- `prefs` prints `theme= scale= keys=`; `prefs theme dark|light|system`, `prefs scale N` (percent).
- `keys` prints the changed shortcuts; `keys set COMMAND SHORTCUT|-`, `keys reset [COMMAND]`.
  Theme, size, shortcuts and layout are written into the scratch `RUSTPG_EDITOR_CONFIG`'s
  `editor.ron`. Commands only the window does: `view.back`, `view.forward`, `view.commands`,
  `view.zoom_in|zoom_out|zoom_reset`, `view.reset_layout`, `edit.preferences`, `play.title`,
  `play.here`, `help.topic`.
- `watch` files another program changed: prints `clean|changed:FILES` (also script tabs whose file
  changed under unsaved changes, `changed:scripts/hooks.rhai`); `watch reload|keep` answers the bar
  and those tabs' bars.

## Projects

- `project new PATH [sex:male|female|ask] [creator:on|off] [map:WxH]` with the basics from the
  asset library, as the home screen makes one; the home screen's other questions optional (as
  today without them: the player chooses the sex, no creator, 40 x 30). It needs a library with
  the starter set.
- `project empty PATH [same words]` an empty project.
- `project open PATH`, `project close`.
- `project example` = the home screen's *The example game*: the bundled example's copy in
  `~/rustpg` (a build from source has none: it says so). Set `HOME` to a scratch folder: new
  projects default to `~/rustpg`.

## The map view

By tiles: a whole number is a tile's middle. With the map's tab not shown these say so and do
nothing.

- `mapclick X Y [ctrl|shift|ctrlshift|right|double]` a click on the map (fractions of a tile allowed).
  A tile outside the map view (a small window, a panel over it) isn't reached: `mapclick` and `mapdrag` say so.
- `mapdrag X1 Y1 X2 Y2 [alt|ctrl|shift|ctrlshift] [hold]` a drag held with that key (`hold`: the button stays down at
  the end, for a `shot` of what is being dragged, e.g. the pieces of *Along a line*; `maprelease` lets go) (alt with the Select tool: a region of tiles, copied and pasted
  with its ground). Dragging or placing a thing: none = its own way (a prop that turns freely and
  scenery without a snap grid to the pixel, characters, items and props that keep the grid on tiles),
  `shift` = free to the pixel, `ctrl` = on whole tiles, `ctrlshift` = on half tiles.
- `maphover X Y` real pointer input over a tile.
- `mapview CX CY ZOOM` the view.
- `maptool select|terrain|place|build|zones|collision` a tool (a tool's panel moves the map's
  picture: `wait 0.5` before the next `mapclick`, or it lands beside the tile).
- `mapopt grid|zones|collision|light|weather|parallax|walls|ground|scenery|things on|off [HOUR]` what is
  shown (`walls on`: inside a building the near walls whole, *Walls whole*; off: low, as the game
  draws them; the `[mapview]` line says `walls=whole|low`).
- `mapplace KIND ID` the Place tool's choice (character, prop, item, structure, scatter).
- `mapalong on|off [STEP]` the Place tool's *Along a line* (0.43) and its spacing in tiles (0: each piece's own length,
  the long side of its hitbox); with it on, `mapdrag X1 Y1 X2 Y2` places the prop picked along that line (the ends on
  half tiles, `shift` free), each piece turned to the line and as far again as `turn=` says (a prop that keeps quarter
  turns: the end held to the row or column it runs along most). `mapclick X Y` sets a corner instead (a press let go
  where it went down is a click), `mapclick X Y double` (or a click on the last corner again) sets the last one and
  places the whole line as one step. `mapalong done` places the corners set (as Enter), `mapalong cancel` lets go of
  them (Esc), `mapalong back` takes the last one back (Backspace). The `[mapview]` status line says
  `along=on:STEP|on:own|off`, then `:cornersN` while corners are set.
- `maprelease` the button a `mapdrag … hold` left down goes up where the pointer is.
- `mapzone KIND [round]` the Zones tool's kind (as the panel writes it, also of two words: `mapzone Fishing spot round`), and whether the zones it draws are round (the circle or
  ellipse in the rectangle dragged; the `[mapview]` status line says `zonekind=KIND:round`).
- `mapground MATERIAL|erase [brush|line|rect|circle|ellipse|smooth|fill|water] [WIDTH] [square] [snap] [ring]` the
  Terrain tool (`ring`: circles and ellipses as a band WIDTH tiles wide; `smooth` rounds whatever is
  painted, its MATERIAL word is not used; `water` is *Water's way*, MATERIAL not used either:
  `mapdrag` along a body of water sets the way it runs, `mapclick` picks it for the panel's
  *Still*, *Its own way* and *Runs north…* buttons). `mapdrag` paints: a circle or an ellipse from its middle
  to its edge (`mapdrag … ctrl` snaps it to tiles). The `[mapview]` status line says
  `ground=MATERIAL:MODE:WIDTH[:square][:snap][:ring]`.
- `mapbuild walls [WALL] [door=DOOR] | room [WALL|-] [FLOOR|-] [all] [roof] [round] [door=DOOR|none] [window=WINDOW] | house [LOOK|-] [STOREYS] [round] [cone|dome|flat] | roof [LOOK|-] [gable|hip|shed|flat] [paint|fill] | doors door|window|gap [PROP] | level up|down [NAME…|-] [window=WINDOW] | make | clear | save [house=PROP] NAME`
  the Build tool's choices; then `mapdrag` / `mapclick [right]` build: walls follow the pointer,
  so drag them along one axis; `round`: the *Round* switch of the Room and House modes (the
  ellipse inside the dragged rectangle: a round room, a round house under a cone unless `dome` or
  `flat`); `doors` on a round building puts the door or window in by the angle clicked; `save` =
  the *House* panel's house built last, or `house=PROP`, saved as a structure with its wings.
  The `[mapview]` status line's `build=` says `room:WALL:FLOOR:round` and
  `house:WALL:LOOK:storeysN:round:cone:house=…` for round ones. Since 0.41: `walls … door=DOOR`
  puts that door into the new wall's middle piece (`build=walls:WALL:door=DOOR`); `room … all
  door=DOOR window=WINDOW` puts the door into the south wall (`door=none`: closed) and hangs the
  window on the north and west walls where they face outside (`build=room:WALL:FLOOR:all:door=…:window=…`);
  `level up|down [NAME]` then `mapclick X Y` on a room's floor adds a level (a new map joined by a
  stair there: `build=level:WALL:up:NAME:window=…`).
- `mapselect NAME` selects a placed thing by name.
- `mapact delete|duplicate|turn|turnback|interactive|scenery|copy|cut|paste|row|column|route|stops|hide|show|lock|unlock|try K`
  on the selection (`turn`: 15 degrees on for what turns freely, else a quarter; `turnback` the
  other way, as R and Shift+R; `press alt+r` turns one degree). `try K`: event K of the selected thing alone, played at once
  (`Game::raise_one`); `try def K`: its definition's event K; `try NAME`, e.g. `try Interact`: every
  event of it waiting for that, as the game raises it; prints `[try] …`. `route`: the map's clicks
  add waypoints to the selected character's patrol; `stops`: they add stops to its daily schedule
  (a click on a prop with a use spot: a stop there), the Inspector's *Add stops on the map*;
  `hide|show|lock|unlock`: the Outliner's eye and lock for the selection, kept in
  `editor/meta.ron`.
- The map's operations as commands without the pointer: `map.place KIND ID X Y`, `map.put X Y
  [THING]`, `map.turn [DEGREES] [THING]`, `map.angle DEGREES [THING]` (X Y in tiles: a whole number
  is a tile's middle, a fraction is free, `NNpx` is world pixels), `map.paint`,
  `map.circle MATERIAL|erase X Y RADIUS [ring WIDTH]`, `map.ellipse MATERIAL|erase X Y RX RY [ring
  WIDTH]`, `map.smooth X Y RADIUS` (tiles, fractions allowed; one step each), `map.water_way X Y
  DEGREES|north…|still|auto` (the way the body of water at that tile runs, `Workspace::set_water_way`;
  the map's `water_ways`), `map.zone … [round]`,
  `map.delete`, `map.move`, `map.set THING /POINTER JSON`, `map.walls`…
  (`editor-core/src/mapcmds.rs`); THING = `e12`, `z3`, a name, `X,Y`, `PROP@X,Y` (scenery),
  `X,Y+WxH` (a region), none = the selection; what a command selects reaches the map's view through
  `Workspace.picked`; `map.copy|cut|paste` and the view's Ctrl+C / X / V share `Workspace.clip`;
  the Map menu shows them in submenus (`shell::MAP_SUBMENUS`). Whole maps: `map.new NAME [W H] [GROUND]`,
  `map.resize W H` (on a structure's map `@structure:ID` it resizes the structure),
  `map.delete_map NAME [force]` (never the start map, one led to or named only with `force`; one
  step of the history, `Extra::Written` writing the file back on undo, a copy in
  `editor/backup/<time>/maps/`; `map.delete` deletes placed things).
- *Try it* of a placed thing's events: `clickon Try it #K` (the placed one's events first, then
  the definition's, shown read only under its own: `sheet::set_inherited`); a prop's or a
  character's own tab has *Try it* too (`clickon Try it`: the event played for a placed one,
  `Workspace::placed_one`, start map first; placed nowhere: for a stand-in beside the hero on the
  start map, `Workspace::start_tile`, `Game::add_stand_in`, in that game alone).
- A structure's tab `def:structure:ID` is the structure as a map of its own, named
  `@structure:ID`: showing the tab makes it the map in front, so `maptool`, `mapplace`,
  `mapclick`, `mapdrag`, `mapground`… work on it: its own tiles start at 1, 1, the tiles around
  them are room for what hangs over its edge, and there is no Zones tool; what is done there is a
  step of the definitions.
- `graph` with a map's events graph in front (`map.graph` opens its tab) prints
  `MAP nodes= edges= focus= functions= search=`; `graph dump`, `graph focus entity UID|zone UID|-`,
  `graph functions all|map`, `graph find TEXT|-`, `graph next` (the next card that has it; the
  status adds `hit=K/N` while searching), `graph click NODE` (a node as the dump names it:
  `owner entity 118`, `fn talk`), `graph view X Y ZOOM`.

## The world map document

A world map's tab (`tab def:world_map:ID`, `worlddoc.rs`) is its picture with the places and
routes. By picture coordinates (as places and points have them: 0, 0 is the picture's top left);
with the tab not shown these say so and do nothing.

- `worldclick X Y [double|right]` a click on the picture: with the tool *Select* it picks a place,
  a point of the selected route or a route (the same spot clicked again picks the next route lying
  there); *Add place* adds one; *Draw route* starts at a place, adds a point, ends at a place.
  `double` on a place opens its map, on the selected route's line adds a point; `right` takes the
  selected route's point away, or the last point of the route being drawn.
- `worlddrag X1 Y1 X2 Y2` a drag: a place or a point of the selected route moved (one step when let
  go), else the picture.
- `worldmap` prints `[worldmap] worldmap=ID tool=select|place|route sel=place:ID|route:ID|point:ROUTE:K|-
  places=N routes=N drawing=-|from:PLACE+N zoom=Z shown=yes|no[ pending=THING:WHY]` (also a
  `status` line while such a tab is in front); `worldmap tool select|place|route`, `worldmap select
  place:ID|route:ID|point:ROUTE:K|-` (K from 1), `worldmap fit`, `worldmap zoom Z`, `worldmap
  delete` (the selection; a place with its routes), `worldmap cancel` (Esc: the route being drawn,
  else the selection).
- The changes without the pointer are the commands `world.place_add WORLD X Y NAME…`,
  `world.place_move`, `world.place_remove`, `world.place_rename`, `world.route_add WORLD FROM TO
  [X,Y …]`, `world.route_remove`, `world.route_rename`, `world.point_add WORLD ROUTE X Y [K]`,
  `world.point_move WORLD ROUTE K X Y`, `world.point_remove WORLD ROUTE K`, `world.set WORLD
  place:ID|route:ID /POINTER VALUE` (`editor-core/src/worldedit.rs`; points counted from 1).
- `worldplace WORLD PLACE [double]` clicks a world map's place on the World view (`tab world`): it
  is picked (`[world] … place=WORLD:PLACE`); `double` opens the map it leads to.

## Pages

- `names` the Flags and variables page: `names open flag|variable|text NAME` (prints the page's
  status, or `not opened: …` for a name the game has nowhere), `names rename KIND OLD NEW`; `status` adds `[names]`.
- `publish` the Publishing page: `publish name|out VALUE`,
  `publish linux|windows|macos|zip|pack|appimage|flatpak on|off`, `publish check` = the
  pre-flight, `publish go` starts the export on its thread, `publish wait`, `publish cancel`,
  `publish icon PATH|-` (test on a scratch `out`).
- `lang` translations on the Languages page (tab `settings:languages`): `lang add CODE`,
  `lang open CODE`, `lang set K TRANSLATION…` = the K-th text without a translation,
  `lang update|clean|save|close`, `lang remove CODE`, `lang play CODE|-`; prints
  `own= langs=[de:done/total …] table=CODE:missing=N/M:saved|changed said= play= font=-|looking|none|FONT`
  (the font found for letters the editor's font lacks).
- `encounter [at MAP ZONE|size N|level N|aim low|moderate|high|propose|apply|cancel]` the
  difficulty block of an encounter zone in the map's Inspector (`mapselect ZONE` shows it; `at` points
  it at a zone without the map's tab): the party asked about, the aim, *Propose*, *Apply* (one step of
  the history, *Scale encounter ZONE*), *Cancel*; prints `encounter zone=Z@MAP difficulty= size= level=
  xp= rating=low|moderate|high|deadly budgets=L/M/H group=[…] list=[id:XPxN …] aim= proposal=-|id:OLD>NEW,…
  xp=A>B rating=… said="…"`.
- `balance [view fights|creatures|items|size N|own|level N|own|accept low|moderate|high|marked on|off|find TEXT…|-|sort COLUMN [down]|-|list|go K]`
  the Balance page (`tab balance` shows it; the words work without it): the table, the party asked about (`own`: the game's size, each
  place's level), the hardest acceptable fight, only the marked ones, *Search*, a column by its head (`hit-points`, `lone-hero`); prints
  `balance view= size= level=own|N accept= fights=N marked=N creatures=N items=N rows=N sort=-|COLUMN[:down]`. `list` prints the rows shown, a
  line each (`K: map | place | Too hard|- | level | xp | difficulty | rounds | lone hero | foes`; `-` = empty), `go K` goes where a click on row K does.
- `factions [add NAME…|name ID NAME…|id OLD NEW|remove ID|set A B hostile|neutral|friendly|kills_dont_matter ID on|off]`
  prints `factions=[id:name …] player=ID table=[a/b:attitude …] kills_dont_matter=[id …]`.
- `hooks [add HOOK FUNCTION|new HOOK|on|off K|priority K N|function K F|up|down K|remove K]` (K = the
  entry's place in the settings' list, from 0; `new` refuses, as *+ New function* does in a toast,
  while a tab of `hooks.rhai` has changes not saved: `Shell::unsaved_scripts`) prints
  `hooks=[hook:function:priority:on|off …]`.
- `start [MAP [SPAWN]|spawn]` (`spawn` = *Add a spawn point*) prints `start=MAP@SPAWN spawns=[name@x,y …]`.
- `plugins` on the Scripts & plugins page: `plugins add ID` = from the library,
  `plugins file PATH`, `plugins remove ID`, `plugins on|off|up|down ID`,
  `plugins set ID NAME VALUE…|-`, `plugins key ID NAME KEY|none|off|-` (a plugin's key in this
  game: `alt+q`, no key, turned off, back to the plugin's own); prints `[id:on|off:version …]
  keys=[plugin/name:KEY[!clash…] …] said=` (the enabled plugins' keys, `-` = none, `off`, each
  clash with the game's action or the other plugin key it names, spaces as `_`).
- `titlepreview` the Title & menus page's preview: `shown|hidden|waiting WxH rebuilt=N live=L ms=M`.
- `findsetting TEXT…` prints the hits `K page pointer label`; `findsetting pick K` goes there and
  marks the field (command `settings.find TEXT`).
- `cleanup` the clean-up of unused files: `cleanup open`, `cleanup pick KEY on|off` (keys
  `sound:ID`, `file:PATH`), `cleanup delete|keep|cancel`; prints `closed` or `TICKED/ALL[:leaving]`
  and a line an entry; `:leaving` = offered when the project is left (not for a project made in
  this window, nor with fewer than `cleanup::OFFER_FROM` unused things; what a new game started
  with, `AssetMeta::basics`, never), and any answer goes on leaving; the copy goes beside the
  project: a scratch one.
- `agents` the AI agents page: `agents start [PORT]`, `agents stop`, `agents autostart on|off`,
  `agents copy claude|cursor|desktop|ask`; prints `off|ADDRESS calls=N autostart= copied=`.
- `tour` guided tours: `tour start first-map|talking-character|a-quest`, `tour skip`, `tour end`,
  `tour did` = *I did it* for a step the game's own window can't show; prints
  `ID done/steps [x - .] now=STEP at=X,Y (CONTROL) [wait=TAB]` (the place and name of the control it
  points at: `click` it; the tab the step is done in while that isn't in view), may end
  `[outside] [finished=ID,…]`; tours are kept per project in the scratch `RUSTPG_EDITOR_CONFIG`.
- `help` the Help tab (the manual): `help topic` = F1 (the part for the tab in front),
  `help open FILE [ANCHOR]` (brings the tab in front, as F1 does), `help search TEXT…`, `help hit K`, `help back`, `help news [K]` =
  *What's new* (alone: as its button, the news then count as seen in the scratch
  `RUSTPG_EDITOR_CONFIG`); prints `chapter=FILE|news:VERSION at=ANCHOR hits=N [field=LABEL] pictures=N [zoom=FILE]`;
  F1 with the pointer on a field's label (`hover X Y; press F1`) is about that field.
- `art` the Generate art page: prints `kind= id= cost= left= key=yes|no jobs=N` and a line a job;
  `art kind icon|portrait|image|model|creature|gear|prop|clips`, `art id ID`,
  `art describe TEXT…`, `art for CHARACTER`, `art attack NAME`, `art extras A,B`, `art draw` =
  the job started with its cost confirmed, `art redo JOB PICTURE`, `art add JOB [ID]`,
  `art from SHEET|-` (*Model it from* a figure sheet), `art turn JOB DEG` (a finished 3D result
  turned; status `from=`, `turned=JOB@DEG:N`). **Only with `RUSTPG_MESHY_FAKE=<dir>`**
  (`picture.png`, 3D: `views.png`, `model.glb`, `rig.glb`, `clips.glb`), or a real key spends
  credits.
- `testsetup` what a test-play starts with: prints it; `testsetup open|close` = its window
  (*Test setup…*), `testsetup level N|class ID|-|item ID N|flag NAME on|off|var NAME N|-|quest ID STAGE [done]|-|hour H|-|day N|party NAME on|off|clear`
  changes it (`day N` = the calendar's, 1 on the first day: stored as N - 1, the engine's days
  passed; `party NAME on` is refused when nobody placed on a map is called so).

## The Library tab and packs

The Library tab opens with the command `assets.library [KIND]` (= *Assets › Asset library*,
Ctrl+L, the Project browser's *From the library…*, a kind's page's *Add from the library…*). Set
`RUSTPG_LIBRARY` to a scratch folder.

- `library` prints `[library] assets=N kind=KIND|- shown=N ticked=N detail=KIND:ID|- filters= facets=level:3,…|- figures=N said=… asking=`.
  `library tick KIND ID`, `library tick all` (what is shown that the project hasn't: *Tick all
  shown*), `library untick all`, `library add` (ONE step; what the project has under the same id is
  left out), `library look KIND ID|-` (an asset's detail), `library filter pack|licence|tag VALUE|-`
  (`pack own` = your own), `library filter KEY VALUE…|-` (the kind's own filters,
  `editor-core/src/libfilter.rs` `FILTERS`: `library kind spell; library filter level 3`, a value as
  kept or as it reads), `library filter -` (every filter off), `library search TEXT|-`,
  `library only on|off`, `library kind KIND|-`, `library tag KIND ID TAG [off]`;
  `library send KIND ID` = a definition's *Send to library* (sent at once, or its window asks when
  the library has some of it in another version: the status adds `asking=KIND:ID,…|-`),
  `library send replace|copy|cancel` answers it.
- `packs` prints `installed=N sources=N pending=TITLE VERSION new/same/differing SAME[ update=new:N/updated:N/changed:N/dropped:N take=N delete=N]|- said=…`
  (`update=` for an update, the counts the page shows: *New in it*, *Updated*, *Changed by you and
  by the pack*, *No longer in the pack*; `take=` / `delete=` how many of the last two are ticked);
  `packs file PATH` = a pack file looked at, `packs starter` = the starter library this editor has,
  looked at as a pack, `packs same keep|replace|copy`, `packs take KIND ID` / `packs delete KIND ID`
  (an update: the pack's version of what was changed here, what the pack dropped),
  `packs install`, `packs cancel`, `packs project` (prints the project's assets older than the
  library's packs) / `packs project PACK [kind:id…]` (takes the library's version),
  `packs add ADDRESS` / `packs remove ADDRESS` = a source. Looking at and installing run as a job
  beside the window (`packjob.rs`): `packs wait` (until it is done), `packs stop` (before it
  writes), the status adds `job=WHAT:STEP[:writing]|-`. `packs share` = *Packs › Share as a pack…*
  (opens it, prints `assets=N[kind:id,…] title= id= version= by= licence= out= holds= done=`),
  `packs share pick KIND ID on|off|title TEXT…|version V|author TEXT…|licence TEXT…|out FOLDER|write|close`.
  The commands `packs.share FOLDER TITLE VERSION kind:id… [author:… licence:…]` (without words: opens
  the window), `packs.look FILE`, `packs.install FILE [keep|replace|copy]`, `packs.source ADDRESS`,
  `packs.get ADDRESS ID [keep|replace|copy]`, `packs.list` do the same without the page. Sources and
  what *Share…* remembers are in the editor's settings: a scratch `RUSTPG_EDITOR_CONFIG`; the
  official source, first in the list, is the release's `index.ron`: `RUSTPG_STARTER_URL=<folder>`
  (a folder `xtask starter-pack` wrote) moves it there for tests.

## Workshops and tabs of one kind

Each of these works while its tab is in front.

- A script's tab `script:main.rhai`: `click` into the text, `type`, `press`; `status` adds
  `[script]`.
- `find open TEXT…|next|prev|case on|off|all|hit K|close` a script's find bar (its tab in front;
  the `[script]` line adds `:find=TEXT:K/N[:all=TEXT:M]`).
- `timeline` a cut-scene's timeline (`def:cutscene:ID`): prints `ID@secs/length Nt Nc [actor@x,y~ …] cam=`;
  `timeline time SECS`, `timeline cue TRACK CUE`, `timeline add TRACK ACTION LABEL`,
  `timeline map` = its map above, `timeline play`.
- `spell` a spell's tab `def:spell:ID` (`spellshop.rs`): prints
  `ID shape=sphere|cylinder|cube|cone|line|none size=Nft|- range=self|touch|Nft|sight tiles=N aim=DX,DY[ out_of_range]`,
  the tiles a fight hits (`SpellDef::area_tiles`); `spell aim DX DY` (tiles from the caster) /
  `spell aim -` (straight ahead).
- `sound` a sound's tab `def:sound:ID`: `sound play|loop|stop`,
  `sound volume PERCENT|loopfrom SECS|loopto SECS|end` (the waveform's handles: `SoundDef.loop_from`
  / `loop_to`); prints `ID file= length= playing|looping|stopped[ muted] volume= loop=FROM-TO|end`.
- `texture` a texture's tab `def:texture:ID` (cut into frames: a sprite sheet): `texture cut ACROSS DOWN`, `texture frame K`; prints
  `ID picture=WxH frames=AxD each=WxH frame= tags=[…]`.
- `prop` a prop's workshop (`def:prop:ID`): prints
  `ID state= facing= dark= hitbox=WxH [spot=X,Y] [light=R] [building=Roof:WxD:doors/windows/chimneys]`
  and where each handle is in the window, `nw@X,Y ne@ se@ sw@ spot@ reach@`, for `drag`;
  `prop state NAME`, `prop turn`, `prop dark on|off`, `prop usual light|picture`,
  `prop add door|window|chimney [ANGLE]` (a building's *Add a door* / *Add a window* / *Add a chimney*;
  a round building's door or window at ANGLE degrees round it when given, else where most room is;
  its measures and openings by number: `field prop ID /building/ridge "NorthSouth"`,
  `/building/openings/K/at`…), `prop user on|off` (*Someone using it* at the use spot),
  `prop put door|window|-` (*Click a wall for a door / window*: the next click on a wall),
  `prop ridge` (turned), `prop look PROP` (*Copy the look of…*), `prop footprint W D`,
  `prop measures building|box W D H`, `prop meshy`, `prop size N` (how tall its 3D model is shown in
  pixels: the model's own height, `Workspace::model_height`); the status adds `model=ID size=H` for
  a prop with a model, `lightat=X,Y` / `picture=X,Y` when moved, `user=sit|lie|stand|off`, a
  building's `roof=RIDGE:pitch=:overhang=` and `placing=door|window`, and the handles `lightat@`,
  `picture@`, `ridge@`, `overhang@`, `openK@`, `size@`.
  From any side (`propview.rs`; how a prop with a model opens, a building doesn't) the status ends in
  `view=any yaw= tilt= zoom= anchor=0,Y [uselooks=] [workspot=X,Y worklooks=]`, where each mark is in the window
  (`n@X,Y e@ s@ w@ ne@ se@ sw@ nw@ usespot@ workspot@ light@ reach@ anchor@ height@`, those on the picture) and
  `dragged=MARK` while one is held; on the game's picture in `view=game` and the handles above. `prop view any|game` switches,
  `prop view turn YAW TILT` (0 0 from the front, 0 90 from above), `prop view zoom N`, `prop view state NAME`,
  `prop view hitbox W D`, `prop view usespot X Y [down|left|right|up]`, `prop view workspot X Y [down|left|right|up]` (from the front edge's middle, east and south),
  `prop view light X Y [REACH]` (Y below 0: that high over the front edge) or `prop view light usual`,
  `prop view anchor X Y` (a picture prop's `picture_offset`; a model's follows from its hitbox and it says so), `prop view height N` (the model's),
  `prop view drag MARK A B` (a mark by that many pixels, as a fine drag does: a side or corner outward, A across and B along the depth; a spot east A, south B; the light east A, up B; the reach outward A; the height up A).
- `pixels` the pixel editor of a texture's tab, and of a ground material's `def:material:ID` (its
  texture, seamless: pixels beside the frame are its own again): prints `ID closed` or
  `ID frame=K WxH tool= colors=a/b saved|changed used=N [sel=X,Y+WxH [floating]] canvas@X,Y zoom=Z`:
  pixel (px, py) is at window X + (px + 0.5) * Z, Y + (py + 0.5) * Z for `click` / `drag`;
  `pixels ground on|off` (a material's *On the ground*; status `ground=`),
  `pixels open|close|frame K|addframe|dupframe|tool pencil|eraser|fill|line|rectangle|pick|select|color RRGGBB[AA] [2]|dot X Y [2]|line|rect X1 Y1 X2 Y2 [2]|fill X Y [2]|select X1 Y1 X2 Y2|select -|undo|redo|copy|cut|paste|flip|clear|nudge DX DY|replace FROM TO [all]|zoom N|fit|save`;
  with a selection copy, cut, flip, clear, fill and replace keep to it, `paste` floats (at the
  selection's corner, the frame's without one; `nudge` or a `drag` from inside it moves it;
  `select -`, a click or another tool sets it down); `file.save_all` saves painted pictures too.
- `model` a 3D model's workshop (`def:model:ID`): prints
  `ID ok|problemsN|not loaded clips=N rig=own|TEMPLATE@TURN|none [joints=N] anims=[walk=Clip@fps …] missing=[…] shown=ANIM`
  (`joints=` = the rig template's joints moved by hand); `model play ANIM CLIP|-`,
  `model fps ANIM N`, `model asmade ANIM on|off` (*Keep as made*: the status then has `kept=[ANIM …]` after `anims=`), `model guess`, `model rig TEMPLATE|- [TURN]`, `model joint JOINT DX DY DZ` (a
  joint of the rig template moved: across, up, to the front in parts of the model's height; set,
  not added) / `model joint JOINT -` (put back), `model face front|left|back|right|turn`,
  `model anim NAME`, `model check` = the check's lines, `!` before a problem, `model lacks` = what the model still lacks
  (*What this model still lacks*, as the agents' `model_check` says it), `model make ANIM` (*Make it*: a clip begun that ANIM plays once `model saveclip` saved it),
  `model carry ANIM` (*Carry over…*: the window *Carry clips over* opened for ANIM), `model clips FILE` = a
  file of clips added, `model share SOURCE [ANIM…] [replace]` = another model's clips taken;
  `model view front|side|top`, `model jointat JOINT` (where a joint is drawn, for `drag`),
  `model mirror`, `model hit ANIM 0..1|-` (*Where the blow lands*), `model colour RRGGBB`,
  `model feature RRGGBB NAME|-`; the status adds `view= hits=[anim@t …] features=[name:N …] [colour=] lacks=N|-`
  (`lacks=`: the gaps of a figure's model, `-` for a prop's or a piece).
  The 3D view above them (*From every side*): `model turn YAW ELEVATION` (degrees: yaw 0 = its front to the
  viewer, above it the front goes to the right; elevation 90 = straight from above) or `model turn game`
  (as the game sees it, zoom 1, no pan), `model zoom N` (0.5 to 10), `model pan X Y` (what lies in the picture's middle:
  so far right of and above the model's, in parts of half its size; `pan 0 0` = the whole), `model centre` (*Centre on the bone*: the
  picked one), `model bone NAME|-` (picks a bone),
  `model boneat NAME` (where it is drawn, for `click`), `model bones on|off` (the skeleton over the model), `model holds ITEM|-` (*Holds*: an item of the project by its id, in its hand,
  on its arm or its back; the status then has `holds=ITEM`),
  `model clip NAME|-` (any clip its files hold; `-` = at rest), `model time SECONDS` (stops there),
  `model play` (alone), `model pause`, `model loop on|off`; the status ends with
  `seen=YAW,ELEVATIONxZOOM [pan=X,Y] bone=NAME|- clip=NAME|- at=S/S playing|paused [loop] [bones=off]`.
  *Carry clips over*: `model carryfrom SOURCE` (the window opened with that model of the project), `model carryfrom library ID` (with that model of the asset library), `model carryfrom file PATH`
  (with that `.glb`), `model carryfrom library` / `model carryfrom file` (*The library*, *A file…*: turned to, nothing picked yet; an open window stays what it was opened for; then a card by `clickon NAME`, or `pickanswer PATH` and `clickon Browse…`), `model bonemap` (prints the map: `BONE = PARTNER (how)`, the bones
  without a partner, the source's nothing goes by), `model bonemap BONE PARTNER|-` (a pair set by hand, `-` = unmapped), `model bonemap guess` (*Guess again*),
  `model carryclip CLIP [SECONDS]` (shown on both, stopped there), `model carryturn YAW ELEVATION` (both pictures), `model carrytick CLIP [ANIM|-]` (ticked, with
  the animation that will play it; ticked without one it is unticked), `model carryreplace on|off`, `model carryover [CLIP[=ANIM] …]` (*Carry over*: those clips, else the ticked ones; the
  window closes), `model carryclose`. While it is open the status has `carry=SOURCE paired=N/N on=CLIP@S ticked=CLIP:ANIM,…|-` (`carry=- for=ANIM|- from=project|library|file [listed=N]` before a model is picked;
  SOURCE is `library:ID` or `file:NAME:BONES` for those) after `lacks=`.
  Making a clip there: `model newclip NAME` (from the standing pose), `model copyclip NAME` (of the clip shown),
  `model editclip NAME` (one made before), `model pose X Y Z` / `model move X Y Z` (the picked bone turned, in degrees from how it
  rests / moved, in parts of the model's height from its rest place, at the playhead: shown, not keyed yet), `model gimbal turn|move x|y|z AMOUNT` (the picked bone
  turned by so many degrees about, or moved by so much of the model's height along, one axis of the gimbal, from how it is; a hand, foot or paw takes its limb along), `model axes local|parent` (whose axes those are), `model reach X Y Z` (the picked hand, foot or paw put there, the two bones above it
  following: parts of the model's height from the floor between its feet, x right, y up, z front; the same as a `drag` from `model boneat NAME`,
  where the square on it is; the gimbal's handles are controls named `Turn about X`, `Move along Y`…: `where Turn about X` for a `drag`), `model key` / `model unkey` (the picked bone's key at the
  playhead, with every other bone posed there), `model keyall` (*Apply to all keys*: what is posed, as a difference given to every key of those bones), `model movekey FROM TO` (seconds), `model keyat SECONDS` (where the picked bone's
  key is drawn on the strip, for `click` and `drag`), `model length SECONDS`, `model clipfps N`, `model saveclip`,
  `model discardclip` (also closes a saved one), `model plays ANIM` (the animation plays the saved clip), `model deleteclip NAME`;
  `model copypose` (of the clip shown at the playhead, any clip's or at rest), `model paste` / `model pastemirrored` (as keys of every bone at the playhead
  of the clip edited), `model mirrorclip` (the whole clip), `model undo` / `model redo` (the clip's own steps; `press ctrl+z` with the pointer over the view
  does the same, `clickon Undo in the clip` the button);
  each prints `[model] what was done`. With a pose copied the status goes on with `copied=CLIP@S` (`copied=rest`), while a clip is edited with
  `edit=NAME keys=N rows=N fps=N [axes=local|parent turned=X,Y,Z moved=X,Y,Z] [reach=X,Y,Z] [held=turn|move:AXIS:AMOUNT] facing=DEGREES undo=N redo=N saved|unsaved [posed=BONE,…@S]`
  (`turned=`, `moved=`: the picked bone, in degrees and parts of the model's height from its rest; `held=`: the gimbal's handle while it is dragged, `draghold`; `reach=`: where the picked hand,
  foot or paw is; `facing=`: how far the game turns the whole clip to
  face the front where an animation plays it without *Keep as made*, else 0; `undo=`, `redo=`: the steps in the clip; `posed=`: not keyed yet).
  A piece on its bone (*On its bone*, a piece's tab only; it opens with the bone it is set by picked, in the middle at zoom 1.8; `model bone NAME` picks another): `model fit body ID` (*Seen on*: a figure it
  fits), `model fit move x|y|z N` (parts of the figure's height along the bone's axis) / `model fit turn x|y|z DEGREES` / `model fit size N` (these set the number, the others stay),
  `model fit only` (*Fitted for* this figure alone: a fit of its own, as the piece sits now) / `model fit every` (this figure's is every figure's), `model fit reset` (*Reset*);
  `model gimbal turn|move x|y|z AMOUNT` goes on from how it is, `model axes local|parent` = the piece's axes as it is turned, or the bone's; the gimbal's handles are the same controls. Each is a step
  of the project's history (`edit.undo`), a whole drag one. The status of a piece ends with
  `on=BODY fit=own|every|none by=BONE moved=X,Y,Z turned=X,Y,Z size=N [axes=parent] [held=turn|move:AXIS:AMOUNT]` (`fit=own`: the figure has one of its own; `every`: every figure's).
  A figure's build (*Proportions*, a figure's tab while the clip shown isn't edited): `model build width [BONE] N` / `model build depth [BONE] N` (the picked bone, or BONE, which is
  picked then, N times as wide or deep as built, 0.5 to 2), `model build mirror on|off` (*Mirror to the other side*, on at first), `model build reset` (the picked bone) / `model build reset all`,
  `model build offer on|off` (*Offer it in the character creator* for a new build, on at first), `model build leave on|off` (*and leave … as it was*, on at first), `model build save ID [NAME]` (*Save as a new build…*; without a NAME it is made from the ID). The two bars on the bone are controls named
  `Width of the bone` and `Depth of the bone` (`where Width of the bone` for a `drag`; one that points at the viewer has none), the numbers `Times the width` and `Times the depth`, the list's rows
  `Changed bone BONE`. Each is a step of the project's history, a whole drag one. The status of a figure has `build=N [width=N depth=N] [mirror=off] [offer=off] [leave=off] [stretched=width|depth:N]`
  before `seen=` (the bones changed; the picked one's numbers; the bar while it is dragged, `draghold`).
  *Made by the figure kit* (a model `scripts/art/kit` built; any other says it is none): `model kit` (prints what was changed by hand on it), `model kit putback clips|fits|build` (*Put back as built*: its
  animations' clips, the pieces moved on their bone, its proportions; each a step of the project's history; the buttons are named `Put back as built: clips`…). The status has
  `kit=clips:N,played:N,fits:N,build:N` before `lacks=` (clips made in the editor, animations changed, pieces moved, bones changed), nothing for a model that isn't the kit's.
- `anim` an animation's stage (`def:animation:ID`): prints
  `ID length=S at=S playing|paused[ loop] cels=N emitters=N flashes=N sounds=N heard=[…]` (the
  sounds started while it played, also muted); `anim time SECS|play|pause|loop on|off`.
- `itemshop` an item's workshop (`def:item:ID`): prints
  `ID model=FILE|- hold= size= at= icon=FILE|- anim= said=`; `itemshop model FILE.glb`,
  `itemshop hold estimate|turnhandle|turnfront|flip|at FRACTION|style NAME|size PX`, `itemshop icon`
  (its 3D model's picture written as its icon `icons/items/ID.png`; the command
  `assets.render_icons ITEM…` = many at once), `itemshop anim idle|walk|attack`, `itemshop face front|left|back|right|turn`.
- `icon` the icon at the top of the tab in front (`def:item:ID`, `def:spell:ID`,
  `def:achievement:ID`; a character's portrait, a vehicle's or a prop's picture): prints
  `KIND ID icon=FILE|- there|missing|none said=TEXT|-`, with `; pixels: …` (the pixel editor's line,
  as `pixels`) while *Draw…*'s editor is open; `icon draw` (*Draw…*: a blank 32 x 32 picture made
  at `icons/<kind>/ID.png` when it has none, or the picture already there named, the pixel editor opened on the file), `icon file PATH`
  (*Browse…*: a PNG of at most 64 x 64, a prop's 256 x 256, copied to that place), `icon library ID`
  (*From library…*: the asset library's ID's icon copied in), `icon render` (a prop drawn as a 3D
  model: *Render from model*, the command `assets.render_prop ID`: its picture rendered from the
  model into `icons/props/ID.png`), `icon pixels WORDS…` (the words of `pixels` on the icon's file:
  `icon pixels dot 3 4`, `icon pixels save`).
- `char` a character's workshop (`def:character:ID`): prints
  `ID model= facing= anim= parts=[slot:piece …] colors=[feature:rrggbb …] slots=N features=N`;
  `char model ID`, `char part SLOT ID|-|own`, `char color FEATURE RRGGBB|-`, `char random`,
  `char from CHARACTER` (*Start from…*: its model, pieces and colours), `char wear SLOT ITEM|-`
  (status adds `wears=[slot:item …]`), `char face front|left|back|right|turn`,
  `char anim walk|idle|attack|hurt|die`, `char library ID` (*Start from…* a library character, with
  what it needs), `char doc` (the whole character: rules, talk, shop, loot, placed ones),
  `char goto K` (the K-th placed one, from 0, on its map), `char build strong|heavy|first|-` (the build *Change…*
  offers the figures in: `-` as made, `first` the race's first body), `char preset ID` (figure ID as *Change…* offers
  it in that build: the race's body of the build wearing the figure's pieces); status adds `libpictures=N` and
  `build=as-made|first|BUILD`.
- `nodes` a visual script's canvas (`def:visual_script:ID`): prints
  `ID:nodes/links:problems[:palette] sel={…}`; `nodes add KIND X Y` (0.35's kinds: `if`,
  `value:num`, `math:add`, `call:FUNCTION`…; prints the node's id), `nodes link FROM OUT TO IN`,
  `nodes value NODE INPUT VALUE`, `nodes select N…`, `nodes delete|group|copy|paste [X Y]`,
  `nodes box X1 Y1 X2 Y2 [add]` (the Shift+drag box), `nodes fit`, `nodes code` = the Rhai with its
  problems; the status adds `view=X,Y+WxH`.
- `quest` a quest's designer (`def:quest:ID`): prints
  `ID giver=GIVER@MAP:X,Y offer=asks|says|silent|started|none steps=N[1:has:key 2:flag:NAME 3:talk:WHO …] rewards=ITEM*N,…,Nxp next=IDS problems=E/W said=`;
  `quest add JOURNAL…`, `quest up N`, `quest remove N`, `quest has N ITEM [COUNT]` (step N done
  when the player has COUNT, 1 without it, of item ITEM).
- The event sheet's dialog-box preview: `status` adds `[dialog]`.

## The Play tab

- `play title|start|here|again|window|MAP X Y [setup]` (a word with a tile after it is a map, also
  a map called `start`; without `setup` the map's *Map enter* events run and may move the hero).
- `key NAME` a tap (one frame) for the Play tab's game (never the window's text fields: `press`);
  without a game it prints `[script] no game is running …`.
- `keyhold NAME SECS` walking (keys move along the screen, so `down` goes to the tile at x+1, y+1).
- `pause` the game.
- `resume` it.
- `playstep` one frame of a paused game.
- `playspeed N` its speed.
- `playflag NAME on|off` a flag of the running game.
- `playvar NAME VALUE` a variable of it.
- `playstate on|off` the State panel.
- `playinspect on|off|place|definition` (`place` / `definition` answer the menu an Inspect click
  opened).
- `playconsole` the Play tab's Console: prints its last lines; `playconsole LINE…` runs one,
  `playconsole on|off` shows it.
- `playdebug` the Play tab's *Debug* panel: a line for every change of the last 10 seconds (`[playdebug] changed 1.2 s ago by event 7: flag
  gate_open: off -> on`, `by no event` for the player's own doing), one for each of the last 20 events, the newest last (`event 7: 12.3 s  village, Mira  the player uses it or talks to it
  (set off by 6): Set flag … [flag gate_open: off -> on] | …`), then `on|off overlays=zones,paths|- events=N running=ID:LEFT,…|- changed=N
  event=ID:ACTION/ACTIONS|-`. `playdebug on|off` shows the panel, `playdebug zones|hitboxes|spots|paths|senses|all on|off` what is drawn over the game, `event N|TEXT|-` picks an event
  by its number, or the last one whose line has TEXT, `step K` / `back` / `forward` one of its actions, `goto N|TEXT` goes to where it is written (`gone to`).
- `playerrors` prints `[scripterror] K: …`, also a failed Console or *Run in the game* line as
  `console LINE: …`; `playerrors K` goes to the K-th's script.
- `playmessages` the game's messages shown in the Play tab's *Messages*, a line each (`[playmessages] K: 12.3 s  village, Mira  [events] …`), then
  `all|KIND:N[:ownwindow]`; `playmessages on|off` shows the panel, `kind KIND|-` one kind alone, `clear` forgets them,
  `ownwindow on|off` the log of the game in its own window instead, `playmessages K` goes to the K-th's place (`gone to`).
- `playkeep [-]` the running game's state as the test setup (`testsetup` prints it).
- `status` adds the game's own line in full as `[game]`.
