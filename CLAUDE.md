# CLAUDE.md

Instructions for Claude Code sessions on **R(ust)PG2D**, a 2D isometric RPG engine with an editor
(Rust; wgpu, winit and egui; Linux, Windows, macOS and the web). The shared rules for everyone — branching concept, checks
before merging, commit messages — are in AGENTS.md and apply in full:

@AGENTS.md

## The editor

The editor is the package and binary `rustpg2d-editor` (folder `crates/studio`, an eframe window:
egui on wgpu) over `crates/editor-core` (its logic). How it is built, driven and tested:

- **The editor's logic is `crates/editor-core`** (no UI, no window needed), with its tests. Its
  agent server runs without a window:
  `target/debug/rustpg2d-editor --headless [<project>] --mcp PORT [--seconds N]` (set
  `RUSTPG2D_FOLDER_PROJECTS=1 RUSTPG2D_REPO=0` and the scratch `RUSTPG2D_EDITOR_CONFIG` /
  `RUSTPG2D_LIBRARY` for tests; without a project it starts with none open and the tool
  `create_project` makes one, which the window too adopts: `McpState.made`), driven by `target/debug/examples/mcp_smoke PORT headless` or any
  MCP client. `target/debug/examples/mcp_build WORK [PORT]` (`crates/studio/examples/mcp_build.rs`,
  in the smoke run) is an agent's whole job: it makes a scratch library (the starter installed) and
  home under WORK, starts that server without a project, makes the empty project WORK/game with
  `create_project`, builds *Lantern Glen*
  with the tools only (two maps joined, library assets, a chest with states, an item, a character
  with a dialog and choice, a two-step quest, a script on an event, German), checks it, pictures
  both maps and plays it through with `play_test` (`WORK/glen.png`, `grove.png`, `play-end.png`);
  PASS / FAIL lines like `mcp_smoke`. Without a window it asks for a graphics device of its own (`gfx::init_headless`; a
  software renderer only with `RUSTPG2D_ALLOW_SOFTWARE=1`): with one `screenshot_map`,
  `model_sheet` and `model_check` work, without one they say so (`editor_state`: `Pictures:
  drawn|none`); the window's agent server is the script word `agents start PORT`. Every command
  of the registry needs its line in `mcp/coverage.rs` (`TOOLS` / `NOT_FOR_AGENTS`) and in
  `tests/every_command.rs` (`UNDONE`, `UNCHANGED` or `NOT_RUN`), or those tests fail. Started in the repository's root without `RUSTPG2D_REPO=0` it is in repository mode:
  `--headless example_project` edits the real example and `library_send` the real starter
  library (see *Example content*).
- **The window is `crates/studio`** (binary `rustpg2d-editor`): the shell (`shell.rs`: dock,
  Project browser, command palette, Go to anything, Problems, History, Overview) and the game in
  a tab (`play.rs`). Definitions have forms made from the field schema (`form.rs` over
  `editor-core/src/schema.rs`); pictures of assets are the engine's own textures shown by egui
  (`thumbs.rs`: `Thumbs::of(kind, id)`, `sprite`, `figure`; ask through `thumbs::boxed` so only
  what is on screen is fetched); `Tab::Kind` (script `tab kind:item`) is everything of a kind
  as cards or a list. A map is a tab (`mapview.rs`: `MapView` per map with camera, tool,
  selection; `scene.rs` draws it with the engine's renderer into a `gfx::Screen`, the Outliner
  and the Inspector's form beside it); a placed thing's Inspector shows its definition's events read only under its own (`sheet::set_inherited`), each with *Try it* (`clickon Try it #K`: the placed ones first, then the definition's); a prop's or a character's own tab has *Try it* too (`clickon Try it`: the event played for a placed one, `Workspace::placed_one`, start map first; placed nowhere: for a stand-in beside the hero on the start map, `Workspace::start_tile`, `Game::add_stand_in`, in that game alone); what changes a map is in `editor-core/src/mapedit.rs` (also `create_map` / `resize_map` / `delete_map`: commands `map.new NAME [W H] [GROUND]`, `map.resize W H` (on a structure's map `@structure:ID` it resizes the structure), `map.delete_map NAME [force]` (a whole map: never the start map, one led to or named only with `force`; one step of the history, `Extra::Written` writing the file back on undo, a copy in `editor/backup/<time>/maps/`; `map.delete` deletes placed things); `new map` opens *New…* on a map).
  `RUSTPG2D_STUDIO_SCRIPT="wait 2; status; tab def:item:potion; goto elder; pick 0; palette
  rename; map.open house; edit.undo; tab play; shot /path/a.png; quit" target/debug/rustpg2d-editor
  <project> [--map M --spawn S]` drives it: `shot` = the whole window, a line that is no script
  word is a command of the editor (`crates/editor-core/src/commands.rs`; a word with spaces in double quotes: `defs.make prop file:"/a b/c.png" Name`, `commands::words`); set the scratch
  `RUSTPG2D_EDITOR_CONFIG` / `RUSTPG2D_LIBRARY` / `RUSTPG2D_SETTINGS_DIR`, `RUSTPG2D_REPO=0` and
  `RUSTPG2D_FOLDER_PROJECTS=1` for test runs (a window a script drives keeps the keyboard whatever window has the system's focus; `status`'s first line adds `notices=N` while the bar of what a load left out shows, `Workspace.notices`). The script can use the window for real: `click X Y`,
  `click X Y ctrl|shift`, `click X Y right` (menus), `hover X Y`, `drag X1 Y1 X2 Y2`, `draghold X1 Y1 X2 Y2` / `dragrelease` (a drag kept held between them: `wait`, `windowshot`, `status` meanwhile; a place outside the main window, in its points, is over another window: `windows places`, an asset carried there lights up the field or map under it), `wheel DY` (at the pointer), `type TEXT`, `press Enter|Escape|Tab|…` (also chords: `press ctrl+f`, `press ctrl+shift+p`: modifiers held, the key; Ctrl+C/X/V become egui's Copy/Cut/Paste, Ctrl+V pasting what the editor copied last), `tearoff TAB [X Y W H]` (*Move to a new window*), `tearback TAB|WINDOW|all`, `windows` (`windows=[1:map:village 2:play] pinned=[…] front=main|K`), `pin TAB` / `unpin TAB` / `closeothers TAB`, `closetab TAB` (its cross, in whichever window: the Play tab's last view closed stops its game, `play=none`; the `[status]` line's `sounding=N` = the playings of sounds heard now, game and editor), `windows places` (`places=[main:X,Y,WxH K:X,Y,WxH …]`: each window's inside on the screen, so a `drag` from the main window can be let go over a torn-off one at screen point minus main's corner; a tab let go there joins the group under the pointer, `windows::put_at`, and an asset is handed over by `dragref::carry`), `above TAB BESIDE` (TAB above BESIDE, both in view: for a `drag` from one to the other), `windowshot K PATH` (a torn-off window through ImageMagick `import`: eframe takes no picture of immediate viewports), `layout [use|save|delete NAME]` (`[Standard,Maps,Writing,Wide] own=[…]`), `crumbs` (`Items > Potion of Healing`), `menubar` (the menus shown `| more=[…]`), `size W H`;
  controls by their name instead of coordinates (`labels.rs`: egui's accessibility tree of the running window, the names the UI tests use): `clickon LABEL… [#K] [ctrl|shift|right]`, `hoveron LABEL… [#K]`
  (exact name, else its start; a field over its row's label, a usable control over a greyed-out one; several: refused with their places, `#K` = the K-th in reading order), `where LABEL…` (`[where] X,Y WxH Role "name"` each), `labels [TEXT]` (the named controls on screen; only what shows, canvases' controls where they are drawn; a control covered by a window or modal at its middle is left out; a colour well is named by its row's label, a value's parts `<Label> red|green|blue|alpha` or `<Label> 1|2`, a translation's field `Translation of <text…>`, a World view card by its map's name; the `[world]` status adds `picked=MAP:ZONE|- cards=[MAP@X,Y …]`, a way is picked by `click X Y` on its line, a second quick click opens its map at its zone);
  `field KIND ID /POINTER VALUE` changes a field without the UI, `allfields on|off` = *Show all
  fields*, `setting /POINTER VALUE` changes one of the game's settings (tabs `settings:rules`,
  `settings:hero-party`…; the value is JSON: `setting /player "hero"`), the map view by tiles (a whole number is a tile's middle):
  `mapclick X Y [ctrl|shift|right|double]`, `mapdrag X1 Y1 X2 Y2 [alt]` (alt with the Select tool: a region of tiles, copied and pasted with its ground), `maphover X Y` (real pointer
  input), `mapview CX CY ZOOM`, `maptool select|terrain|place|build|zones|collision` (a tool's panel moves the map's picture: `wait 0.5` before the next `mapclick`, or it lands beside the tile; with the map's tab not shown they say so and do nothing), `mapopt
  grid|zones|collision|light|weather|parallax|ground|scenery|things on|off [HOUR]`, `mapplace KIND ID` (character, prop, item, structure, scatter), `mapzone KIND`,
  `mapground MATERIAL|erase [brush|line|rect|fill] [WIDTH] [square] [snap]`,
  `mapbuild walls [WALL] | room [WALL|-] [FLOOR|-] [all] [roof] | house [LOOK|-] [STOREYS] | roof [LOOK|-] [gable|hip|shed|flat] [paint|fill] | doors door|window|gap [PROP] | make | clear | save [house=PROP] NAME`
  (the Build tool's choices; then `mapdrag` / `mapclick [right]` build: walls follow the pointer, so drag them along one axis; `save` = the *House* panel's house built last, or `house=PROP`, saved as a structure with its wings), the map's operations as commands without the pointer (`map.place KIND ID X Y`, `map.paint`, `map.zone`, `map.delete`, `map.move`, `map.set THING /POINTER JSON`, `map.walls`…: `editor-core/src/mapcmds.rs`; THING = `e12`, `z3`, a name, `X,Y`, `PROP@X,Y` (scenery), `X,Y+WxH` (a region), none = the selection; what a command selects reaches the map's view through `Workspace.picked`; `map.copy|cut|paste` and the view's Ctrl+C / X / V share `Workspace.clip`; the Map menu shows them in submenus, `shell::MAP_SUBMENUS`),
  `mapselect NAME`, `mapact delete|duplicate|turn|interactive|scenery|copy|cut|paste|row|column|route|stops|hide|show|lock|unlock|try K` (`try K`: event K of the selected thing alone, played at once (`Game::raise_one`); `try def K`: its definition's event K; `try NAME`, e.g. `try Interact`: every event of it waiting for that, as the game raises it; prints `[try] …`) (`route`: the map's clicks add waypoints to the selected character's patrol; `stops`: they add stops to its daily schedule (a click on a prop with a use spot: a stop there), the Inspector's *Add stops on the map*; `hide|show|lock|unlock`: the Outliner's eye and lock for the selection, kept in `editor/meta.ron`; the `[mapview]` status adds `at=X,Y` (the tile in the middle of the view) and `stops=eUID|- hidden=N locked=N parallax=on|off:LAYERS`, and `size=WxH` after `map=`), `mapshot X Y W H PATH [ZOOM]` (a picture of
  tiles as agents get it; `status` adds a `[mapview]` line and `[said]`, the editor's last message), a script's tab `script:main.rhai` (`click` into the text, `type`, `press`; `status` adds `[script] file:saved|changed:problemsN:functionsN[:suggestions …][:line=N]` (`:line=` while a line gone to is marked)), the Flags and variables page `names` (`names open flag|variable|text NAME`, `names rename KIND OLD NEW`; `status` adds `[names]`), the Publishing page `publish` (`publish name|out VALUE`, `publish linux|windows|macos|web|zip|pack|appimage|flatpak on|off`, `publish check` = the pre-flight, `publish go` exports; test on a scratch `out`), a cut-scene's timeline (its tab `def:cutscene:ID` in front: `timeline` prints `ID@secs/length Nt Nc [actor@x,y~ …] cam=`, `timeline time SECS`, `timeline cue TRACK CUE`, `timeline add TRACK ACTION LABEL`, `timeline map` = its map above, `timeline play`), a structure's tab `def:structure:ID` (the structure as a map of its own, named `@structure:ID`: showing the tab makes it the map in front, so `maptool`, `mapplace`, `mapclick`, `mapdrag`, `mapground`… work on it: its own tiles start at 1, 1, the tiles around them are room for what hangs over its edge, and there is no Zones tool; what is done there is a step of the definitions), a spell's tab `def:spell:ID` (`spellshop.rs`: `spell` prints `ID shape=sphere|cylinder|cube|cone|line|none size=Nft|- range=self|touch|Nft|sight tiles=N aim=DX,DY[ out_of_range]`, the tiles a fight hits (`SpellDef::area_tiles`); `spell aim DX DY` (tiles from the caster) / `spell aim -` (straight ahead); `status` adds `[spell]` while its tab is in front), a sound's tab `def:sound:ID` (`sound play|loop|stop`, `sound volume PERCENT|loopfrom SECS|loopto SECS|end` (the waveform's handles: `SoundDef.loop_from` / `loop_to`); `sound` prints `ID file= length= playing|looping|stopped[ muted] volume= loop=FROM-TO|end`), a sprite sheet's tab `def:sheet:ID` (`sheet cut ACROSS DOWN`, `sheet frame K`; `sheet` prints `ID picture=WxH frames=AxD each=WxH frame= tags=[…]`), a prop's workshop (its tab `def:prop:ID` in front: `prop` prints `ID state= facing= dark= hitbox=WxH [spot=X,Y] [light=R] [building=Roof:WxD:doors/windows/chimneys]` and where each handle is in the window, `nw@X,Y ne@ se@ sw@ spot@ reach@`, for `drag`; `prop state NAME`, `prop turn`, `prop dark on|off`, `prop usual light|picture`, `prop add door|window|chimney` (a building's *Add a door* / *Add a window* / *Add a chimney*; *Render its pictures* = the command `assets.render_prop ID`, the prop's icon from its model; its measures and openings by number: `field prop ID /building/ridge "NorthSouth"`, `/building/openings/K/at`…), `prop user on|off` (*Someone using it* at the use spot), `prop put door|window|-` (*Click a wall for a door / window*: the next click on a wall), `prop ridge` (turned), `prop look PROP` (*Copy the look of…*), `prop footprint W D`, `prop measures building|box W D H`, `prop meshy`, `prop size N` (how tall its 3D model is shown in pixels: the model's own height, `Workspace::model_height`); the status adds `model=ID size=H` for a prop with a model, `lightat=X,Y` / `picture=X,Y` when moved, `user=sit|lie|stand|off`, a building's `roof=RIDGE:pitch=:overhang=` and `placing=door|window`, and the handles `lightat@`, `picture@`, `ridge@`, `overhang@`, `openK@`, `size@`), the pixel editor of a sheet's tab, and of a ground material's `def:material:ID` (its texture, seamless: pixels beside the frame are its own again) (`pixels` prints `ID closed` or `ID frame=K WxH tool= colors=a/b saved|changed used=N [sel=X,Y+WxH [floating]] canvas@X,Y zoom=Z`: pixel (px, py) is at window X + (px + 0.5) * Z, Y + (py + 0.5) * Z for `click` / `drag`; `pixels ground on|off` (a material's *On the ground*; status `ground=`), `pixels open|close|frame K|addframe|dupframe|tool pencil|eraser|fill|line|rectangle|pick|select|color RRGGBB[AA] [2]|dot X Y [2]|line|rect X1 Y1 X2 Y2 [2]|fill X Y [2]|select X1 Y1 X2 Y2|select -|undo|redo|copy|cut|paste|flip|clear|nudge DX DY|replace FROM TO [all]|zoom N|fit|save`; with a selection copy, cut, flip, clear, fill and replace keep to it, `paste` floats (at the selection's corner, the frame's without one; `nudge` or a `drag` from inside it moves it; `select -`, a click or another tool sets it down); `file.save_all` saves painted pictures too), a 3D model's workshop (its tab `def:model:ID` in front: `model` prints `ID ok|problemsN|not loaded clips=N rig=own|TEMPLATE@TURN|none [joints=N] anims=[walk=Clip@fps …] missing=[…] shown=ANIM` (`joints=` = the rig template's joints moved by hand); `model play ANIM CLIP|-`, `model fps ANIM N`, `model guess`, `model rig TEMPLATE|- [TURN]`, `model joint JOINT DX DY DZ` (a joint of the rig template moved: across, up, to the front in parts of the model's height; set, not added) / `model joint JOINT -` (put back), `model face front|left|back|right|turn`, `model anim NAME`, `model check` = the check's lines, `!` before a problem, `model clips FILE` = a file of clips added, `model share SOURCE [ANIM…] [replace]` = another model's clips taken; `model view front|side|top`, `model jointat JOINT` (where a joint is drawn, for `drag`), `model mirror`, `model hit ANIM 0..1|-` (*Where the blow lands*), `model colour RRGGBB`, `model feature RRGGBB NAME|-`; the status adds `view= hits=[anim@t …] features=[name:N …] [colour=]`), an animation's stage (its tab `def:animation:ID` in front: `anim` prints `ID length=S at=S playing|paused[ loop] cels=N emitters=N flashes=N sounds=N heard=[…]` (the sounds started while it played, also muted); `anim time SECS|play|pause|loop on|off`), an item's workshop (its tab `def:item:ID` in front: `itemshop` prints `ID model=FILE|- hold= size= at= icon=SHEET:FRAME anim= said=`; `itemshop model FILE.glb`, `itemshop hold estimate|turnhandle|turnfront|flip|at FRACTION|style NAME|size PX`, `itemshop icon` (the command `assets.render_icons SHEET ITEM…` = many at once onto `sprites/SHEET.png`, same model = same frame), `itemshop anim idle|walk|attack`, `itemshop face front|left|back|right|turn`), a character's workshop (its tab `def:character:ID` in front: `char` prints `ID model= facing= anim= parts=[slot:piece …] colors=[feature:rrggbb …] slots=N features=N`; `char model ID`, `char part SLOT ID|-|own`, `char color FEATURE RRGGBB|-`, `char random`, `char from CHARACTER` (*Start from…*: its model, pieces and colours), `char wear SLOT ITEM|-` (status adds `wears=[slot:item …]`), `char face front|left|back|right|turn`, `char anim walk|idle|attack|hurt`, `char library ID` (*Start from…* a library character, with what it needs), `char doc` (the whole character: rules, talk, shop, loot, placed ones), `char goto K` (the K-th placed one, from 0, on its map); status adds `libpictures=N`), a visual script's canvas (its tab `def:visual_script:ID` in front: `nodes` prints `ID:nodes/links:problems[:palette] sel={…}`, `nodes add KIND X Y` (0.35's kinds: `if`, `value:num`, `math:add`, `call:FUNCTION`…; prints the node's id), `nodes link FROM OUT TO IN`, `nodes value NODE INPUT VALUE`, `nodes select N…`, `nodes delete|group|copy|paste [X Y]`, `nodes box X1 Y1 X2 Y2 [add]` (the Shift+drag box), `nodes fit`, `nodes code` = the Rhai with its problems; the status adds `view=X,Y+WxH`), packs on the Library tab (`packs` prints `installed=N sources=N pending=TITLE VERSION new/same/differing SAME|- said=…`; `packs file PATH` = a pack file looked at, `packs starter` = the starter library this editor has, looked at as a pack, `packs same keep|replace|copy`, `packs take KIND ID` / `packs delete KIND ID` (an update: the pack's version of what was changed here, what the pack dropped), `packs install`, `packs cancel`, `packs project` (prints the project's assets older than the library's packs) / `packs project PACK [kind:id…]` (takes the library's version), `packs add ADDRESS` / `packs remove ADDRESS` = a source; looking at and installing run as a job beside the window (`packjob.rs`): `packs wait` (until it is done), `packs stop` (before it writes), the status adds `job=WHAT:STEP[:writing]|-`; the commands `packs.share FOLDER TITLE VERSION kind:id… [author:… licence:…]`, `packs.look FILE`, `packs.install FILE [keep|replace|copy]`, `packs.source ADDRESS`, `packs.get ADDRESS ID [keep|replace|copy]`, `packs.list` do the same without the page; `dropfile` takes a pack too; sources and what *Share…* remembers are in the editor's settings: a scratch `RUSTPG2D_EDITOR_CONFIG`; the official source, first in the list, is the release's `index.ron`: `RUSTPG2D_STARTER_URL=<folder>` (a folder `xtask starter-pack` wrote) moves it there for tests), translations on the Languages page (its tab `settings:languages`: `lang add CODE`, `lang open CODE`, `lang set K TRANSLATION…` = the K-th text without a translation, `lang update|clean|save|close`, `lang remove CODE`, `lang play CODE|-`; `lang` prints `own= langs=[de:done/total …] table=CODE:missing=N/M:saved|changed said= play= font=-|looking|none|FONT`: the font found for letters the editor's font lacks), the settings pages' blocks (`factions [add NAME…|name ID NAME…|id OLD NEW|remove ID|set A B hostile|neutral|friendly]` prints `factions=[id:name …] player=ID table=[a/b:attitude …]`; `hooks [add HOOK FUNCTION|new HOOK|on|off K|priority K N|function K F|up|down K|remove K]` (K = the entry's place in the settings' list, from 0; `new` refuses, as *+ New function* does in a toast, while a tab of `hooks.rhai` has changes not saved: `Shell::unsaved_scripts`) prints `hooks=[hook:function:priority:on|off …]`; `start [MAP [SPAWN]|spawn]` (`spawn` = *Add a spawn point*) prints `start=MAP@SPAWN spawns=[name@x,y …]`), the event sheet's dialog-box preview (`status` adds `[dialog] shown|waiting|none made=N[ line=SPEAKER:TEXT][ error=…]`), plugins on the Scripts & plugins page (`plugins add ID` = from the library, `plugins file PATH`, `plugins remove ID`, `plugins on|off|up|down ID`, `plugins set ID NAME VALUE…|-`; `plugins` prints `[id:on|off:version …] said=`), the clean-up of unused files (`cleanup open`, `cleanup pick KEY on|off` (keys `sound:ID`, `file:PATH`), `cleanup delete|keep|cancel`; prints `closed` or `TICKED/ALL[:leaving]` and a line an entry; `:leaving` = offered when the project is left (not for a project made in this window, nor with fewer than `cleanup::OFFER_FROM` unused things; what a new game started with, `AssetMeta::basics`, never), and any answer goes on leaving; the copy goes beside the project: a scratch one), *Delete…* and *Rename…* of a definition, and of a map from its menu in the Project browser (`defask delete|rename KIND ID` = their windows as the buttons open them, `KIND` `map` too, `defask cancel`; `defask` prints `-`, `delete:KIND:ID:PLACES` or `rename:KIND:ID:NAME>NEW:ID>NEW:PLACES[:why not]`; in the window click *Delete anyway*, *Rename*, *Cancel*, *More*), a map's events graph (`map.graph` opens its tab; `graph` with it in front prints `MAP nodes= edges= focus= functions= search=`; `graph dump`, `graph focus entity UID|zone UID|-`, `graph functions all|map`, `graph find TEXT|-`, `graph next` (the next card that has it; the status adds `hit=K/N` while searching), `graph click NODE` (a node as the dump names it: `owner entity 118`, `fn talk`), `graph view X Y ZOOM`), a quest's designer (its tab `def:quest:ID` in front: `quest` prints `ID giver=GIVER@MAP:X,Y offer=asks|says|silent|started|none steps=N[1:has:key 2:flag:NAME 3:talk:WHO …] rewards=ITEM*N,…,Nxp next=IDS problems=E/W said=`; `quest add JOURNAL…`, `quest up N`, `quest remove N`), a change of many as a kind's table makes it (`bulk KIND ID,ID… FIELD set|add|percent|formula VALUE…`; FIELD = key, label or its start), a script's find bar (its tab in front: `find open TEXT…|next|prev|case on|off|all|hit K|close`; the `[script]` line adds `:find=TEXT:K/N[:all=TEXT:M]`), the shell's comforts (`back` / `forward` = the documents looked at, `status` adds `nav=K/N`, and `jobs=[…]` while something runs beside the window: an export, a pack job, art, the project file written; `toasts` prints the toasts that show, `(undo)` / `(refused)`, `toasts undo` = the newest's Undo; tab `prefs` = Preferences: `prefs` prints `theme= scale= keys=`, `prefs theme dark|light|system`, `prefs scale N` (percent); `keys` prints the changed shortcuts, `keys set COMMAND SHORTCUT|-`, `keys reset [COMMAND]`; commands only the window does: `view.back`, `view.forward`, `view.commands`, `view.zoom_in|zoom_out|zoom_reset`, `view.reset_layout`, `edit.preferences`, `play.title`, `play.here`, `help.topic`; theme, size, shortcuts and layout are written into the scratch `RUSTPG2D_EDITOR_CONFIG`'s `editor.ron`), the settings pages' helpers (`titlepreview` = the Title & menus page's preview: `shown|hidden|held|waiting WxH rebuilt=N live=L ms=M`, `held` while the Play tab has a game; `findsetting TEXT…` prints the hits `K page pointer label`, `findsetting pick K` goes there and marks the field, command `settings.find TEXT`; `publish icon PATH|-`; `publish go` starts the export on its thread, `publish wait`, `publish cancel`, the publish status's `result=running:STEP K/N|done|cancelled|failed icon=file|portrait|model|emblem:WxH`; the `help` status adds `pictures=N [zoom=FILE]`), more of the tours and labels (`tour did` = *I did it* for a step the game's own window can't show; the `tour` line may end `[outside] [finished=ID,…]`; tours are kept per project in the scratch `RUSTPG2D_EDITOR_CONFIG`; a last word `label` after a label means the row's label, not its field: `hoveron Stack size label; press F1`; `labels` / `where` end a checkbox with `(checked)` / `(not checked)`; the `[game]` status line ends with `consolelines=N scripterrors=N inspected=DEF#UID|- playsize=WxH`, the game's screen in its points, at least 1024 x 720: a smaller tab is scaled; with a saved size other than 100 % the script's `size W H` is in points), leaving with unsaved changes (`closewindow` = the window's close button, which asks; `quit` never asks; `leave` prints `-|quit|close|open|new`, `leave save|discard|stay` answers; the `project …` words refuse while something is unsaved), files another program changed (`watch` prints `clean|changed:FILES`, also script tabs whose file changed under unsaved changes, `changed:scripts/hooks.rhai`; `watch reload|keep` answers the bar and those tabs' bars), the AI agents page `agents` (`agents start [PORT]`, `agents stop`, `agents autostart on|off`, `agents copy claude|cursor|desktop|ask`; `agents` prints `off|ADDRESS calls=N autostart= copied=`), guided tours (`tour start first-map|talking-character|a-quest`, `tour skip`, `tour end`; `tour` prints `ID done/steps [x - .] now=STEP at=X,Y (CONTROL) [wait=TAB]`: the place and name of the control it points at (`click` it), the tab the step is done in while that isn't in view), the Help tab `help` (the manual; `help topic` = F1: the part for the tab in front, `help open FILE [ANCHOR]`, `help search TEXT…`, `help hit K`, `help back`, `help news [K]` = *What's new* (alone: as its button, the news then count as seen in the scratch `RUSTPG2D_EDITOR_CONFIG`); prints `chapter=FILE|news:VERSION at=ANCHOR hits=N [field=LABEL]`; F1 with the pointer on a field's label (`hover X Y; press F1`) is about that field), the Generate art page `art` (`art` prints `kind= id= cost= left= key=yes|no jobs=N` and a line a job; `art kind icon|portrait|image|model|creature|gear|prop|clips`, `art id ID`, `art describe TEXT…`, `art for CHARACTER`, `art attack NAME`, `art extras A,B`, `art draw` = the job started with its cost confirmed, `art redo JOB PICTURE`, `art add JOB [ID]`, `art from SHEET|-` (*Model it from* a figure sheet), `art turn JOB DEG` (a finished 3D result turned; status `from=`, `turned=JOB@DEG:N`); **only with `RUSTPG2D_MESHY_FAKE=<dir>`** (`picture.png`, 3D: `views.png`, `model.glb`, `rig.glb`, `clips.glb`), or a real key spends credits), the Library tab `library` (opened by the command `assets.library [KIND]` = *Assets › Asset library*, Ctrl+L, the Project browser's *From the library…*, a kind's page's *Add from the library…*; `library tick KIND ID`, `library tick all` (what is shown that the project hasn't: *Tick all shown*), `library untick all`, `library add` (ONE step; what the project has under the same id is left out), `library look KIND ID|-` (an asset's detail), `library filter pack|licence|tag VALUE|-` (`pack own` = your own), `library filter KEY VALUE…|-` (the kind's own filters, `editor-core/src/libfilter.rs` `FILTERS`: `library kind spell; library filter level 3`, a value as kept or as it reads), `library filter -` (every filter off), `library search TEXT|-`, `library only on|off`, `library kind KIND|-`, `library tag KIND ID TAG [off]`; `library` prints `[library] assets=N kind=KIND|- shown=N ticked=N detail=KIND:ID|- filters= facets=level:3,…|- figures=N said=… asking=`; `library send KIND ID` = a definition's *Send to library* (sent at once, or its window asks when the library has some of it in another version: the status adds `asking=KIND:ID,…|-`), `library send replace|copy|cancel` answers it; `packs share` = *Packs › Share as a pack…* (opens it, prints `assets=N[kind:id,…] title= id= version= by= licence= out= holds= done=`), `packs share pick KIND ID on|off|title TEXT…|version V|author TEXT…|licence TEXT…|out FOLDER|write|close`; the command `packs.share` without words opens the window; set `RUSTPG2D_LIBRARY` to a scratch folder), projects (`project new PATH [sex:male|female|ask] [creator:on|off] [map:WxH]` = with the basics from the asset library as the home screen makes one, the home screen's other questions optional (as today without them: the player chooses the sex, no creator, 40 x 30), `project empty PATH [same words]`, `project open PATH`, `project example` = the home screen's *The example game*: the bundled example's copy in `~/rustpg2d` (a build from source has none: it says so), `project close`; set `HOME` to a scratch folder: new projects default to `~/rustpg2d`), the Play tab: `play
  title|start|here|again|window|MAP X Y [setup]` (a word with a tile after it is a map, also a map called `start`; without `setup` the map's *Map enter* events run and may move the hero), `key NAME` (a tap: one frame), `keyhold NAME SECS` (walking; keys move along the screen, so `down` goes to the tile at x+1, y+1), `pause` / `resume`, `playstep`,
  `playspeed N`, `playflag NAME on|off`, `playvar NAME VALUE`, `playstate on|off`, `playinspect
  on|off|place|definition` (`place` / `definition` answer the menu an Inspect click opened), `playconsole` (the Play tab's Console: prints its last lines; `playconsole LINE…` runs one, `playconsole on|off` shows it), `playerrors` (prints `[scripterror] K: …`, also a failed Console or *Run in the game* line as `console LINE: …`; `playerrors K` goes to the K-th's script), `playkeep [-]` (the running game's state as the test setup; `testsetup` prints it, `testsetup open|close` = its window (*Test setup…*), `testsetup level N|class ID|-|item ID N|flag NAME on|off|var NAME N|-|quest ID STAGE [done]|-|hour H|-|day N|party NAME on|off|clear` changes it (`day N` = the calendar's, 1 on the first day: stored as N - 1, the engine's days passed); `status` adds the game's
  own line in full as `[game]`), `new [KIND]` opens the *New…* gallery (`defs.make KIND [from:ID|library:ID|file:PATH] NAME` makes one
  without it; `library:ID` = starting as that asset of the library, with what it needs; `file:PATH` = from a `.glb` (a prop, or a 3D model for characters) / `.png` (a prop, a sheet, ground) / `.ogg` / `.ttf` (a font); `dropfile PATH` = a file dropped on the window: *New…* with it; `pickanswer PATH` = what the next *Browse…* file dialog answers: a scripted run never opens a real one, `click` the button after it). Form behaviour is tested in `form.rs` (`ui_tests`: egui_kittest clicks and types
  through AccessKit; every control must have a name, so pass a row's label id on with
  `labelled_by`).
- **The field schema** (`crates/editor-core/src/schema.rs`): shapes come from the engine's types
  (feature `schema` of the engine: every serde type also derives `schemars::JsonSchema` through
  `#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]`; give a new serde type that
  line too, a type with a hand-written serde impl gets its schema in `engine/src/schema.rs`).
  Doc comments on fields and variants are the forms' help texts: write them so a creator can
  read them. The editor's tables are in `schema.rs`: `LABELS`, `SECTIONS` (a new field of a
  definition needs its section: test `every_field_has_its_section`), `REFERENCES` (a new field
  holding an id: test `references_agree_with_renames` prints the line to add; it must also be
  followed in `refactor.rs`, or go to `NOT_FOLLOWED`), `FILES` (the fields that name a file of the project: a form puts *Browse…* beside them), `NAMES` (flags, variables, script
  functions… offered where typed; a field naming a flag or variable must be there: the Flags and
  variables page and its rename find them through it), `PAGES` (the settings' pages: a new field of `ProjectConfig`
  needs its page, test `every_setting_is_on_one_page`), `UNITS` (a number's unit and range: test
  `units_are_on_number_fields`), `CHOSEN_NAMES` (names only chosen from what the project has: a
  recipe's tools, `Gather.tool`, `ItemDef.wear`), `LEFT_OUT_DEFAULTS` (defaults schemars doesn't
  write). Hand-made editors plug into the form by type (`form::body`: `StatBlock` = `statblock.rs`)
  or by field (`form::hand_made`: `ClassDef.levels` = `classlevels.rs`). `schema::describe` /
  `holds` feed the agents' `fields` tool and `def_template`, and `schema::reference_markdown` the
  manual's `21-field-reference.md`: after a schema change `RUSTPG2D_BLESS=1 cargo test -p
  rustpg2d-editor-core reference_chapter` writes it again (test `reference_chapter_is_the_schema`).
- **The engine draws through `crates/gfx`** (wgpu, winit, kira), which keeps macroquad's drawing
  names: `use gfx::prelude::*` where `macroquad::prelude` was. Shaders are WGSL
  (`gfx::material`). The game is drawn into a picture (`gfx::Screen`); `gfx::with_screen` draws
  it into any view with its own input, `gfx::init_headless` / `gfx::window::run_headless` draw
  without a window (tests, `model_sheet`).
- **How the editor came to be:** the rewrite *0.36.0 — The Studio* (merged on 2026-11-30 from the
  long-lived branch `feature/studio`, pull request #356). What was decided while building it, and
  what is still open, is in `Documentation/architecture.md` (§5, *Known gaps* in §8); the part by
  part notes are in git history (`ROADMAP.md` before its clean-up of 2026-11-30). Its recipes are
  in the *Coding guide* below.
- **Checks that draw:** `cargo test` runs `crates/engine/tests/headless.rs` (the example's house
  off screen against `tests/golden/house.png`; `RUSTPG2D_BLESS=1` rewrites the picture, look at
  it first), the map view's picture of the house against `crates/studio/tests/golden/map_house.png`
  (`mapview::ui_tests::the_canvas_draws_the_house_as_the_kept_picture`), the editor's main screens
  against `crates/studio/tests/golden/screen_*.png` (`studio/src/snapshots.rs`: the real `Shell::ui`
  in an `egui_kittest` harness, drawn by egui's renderer on the engine's device, 1280 x 800 at scale
  1; the home screen, Overview dark and light, an item's tab, the items' cards, Rules, Library,
  Problems, History, a script, the house's map tab; a new screen = a `compare(&mut h, NAME, …)`
  there) and the dialog box of `dialogpreview::tests` (`RUSTPG2D_DIALOG_SHOT=FILE` writes its
  picture); each is skipped without a graphics adapter unless `RUSTPG2D_GPU_TESTS=1`. The studio's
  pictures go through `studio/src/golden.rs`: a pixel differs when a channel is off by more than the
  tolerance, a picture fails above a share of such pixels (the editor's own screens 16 / 0.05 %, with
  the engine's drawing in them 24 / 1.5 %, the canvas alone 24 / 3 %: one set passes on NVIDIA and
  on lavapipe, measured 2026-11-30: byte for byte on the card that wrote them, at most 0.71 % on
  lavapipe (the item icons' nearest-filtered edges), 0 % of the editor's own screens); every
  comparison prints `[golden] NAME: …` (`--nocapture`); a failure writes `NAME.new.png` and
  `NAME.diff.png` (red = differs) beside the kept one (git-ignored) and names them;
  `RUSTPG2D_BLESS=1` rewrites them all (look at each before committing). Nothing in them may change
  between runs: no real paths (`shell::name_place` says a scratch folder by a fixed name), no clocks
  (the harness's steps; gfx's clock a fixed step), fps said as 60, the editor's version covered
  (`Harness::mask`, magenta). Lavapipe without installing it: the test binary in a container
  (`archlinux` + `vulkan-swrast`, or `ubuntu:22.04` + `mesa-vulkan-drivers` as CI) with
  `RUSTPG2D_ALLOW_SOFTWARE=1 RUSTPG2D_GPU_TESTS=1`. Comparing with 0.35: `scripts/studio/shots.sh GAME OUT` with both runners, then
  `scripts/studio/compare.py BASE NEW SHEET.png` (`RUSTPG2D_FIXED_STEP` makes the frames equal;
  the 0.35 runner needs a macroquad patched for it, see `Documentation/architecture.md` §7).
- **Environment:** `RUSTPG2D_ALLOW_SOFTWARE=1` lets the game draw on a software renderer (Xvfb,
  containers); `RUSTPG2D_GFX_INFO=1` prints the adapter; `RUSTPG2D_PERF=1` prints the loading report and a frame's time by system as `[perf]` lines (game, editor, Play tab; `engine/src/perf.rs`, the manual's `17-testing.md`), `scripts/perf/measure.sh PROJECT OUT.md` takes the numbers the same way each time and `scripts/perf/stress.py WORK` makes the big project to take them on; `RUSTPG2D_VSYNC=0`;
  `RUSTPG2D_WAYLAND=1` (windows are X11 by default on Linux).

## Working with the user

- **Content first.** Every request (features, fixes, editor workflows) is solved with the
  engine's own tools: event triggers, conditions and actions, Rhai scripts, definitions (items,
  props with states, characters, skills / spells with a *Script* effect, recipes, quests,
  achievements, shops, loot), zones, structures, materials, decorations and scatter sets, art and sounds. The result goes into
  the starter asset library, and into the example project when it should be seen in play (see
  *Content route* below). **Before changing Rust code (`crates/`), stop and ask the user**: say
  what the content route can't do and propose the smallest generic engine addition (a script
  function, an action / condition, a definition field) on which the feature is then built as
  content. This holds for fixes too: a broken quest is content; an engine bug is a proposal.
  Library or example data that is plainly wrong is fixed as content without asking.
- The user asks for features in one or two sentences and expects them **working in the
  running binaries**, not just compiling. Verify every feature end to end (scripted runs +
  screenshots, see *Verification*) and report what was tested; say plainly what wasn't.
- Pick sensible defaults instead of asking (Rust changes excepted, see *Content first*), and
  mention them in the summary. Ask only when a
  decision really is the user's (e.g. which of two incompatible behaviours they want).
- **Branches:** follow AGENTS.md (GitHub Flow: `master` is the only long-lived branch). Before any
  change: `git branch --show-current` and `git status`. Work on `feature/<name>` or
  `bugfix/<name>` created from an up-to-date `master`; never commit to `master` directly — it is
  protected on GitHub, so pushes to it are refused and everything goes through pull requests. The
  user also commits and opens pull requests themselves, so fetch first and expect branches to
  have moved.
- **Commit, push, open / merge pull requests only when asked.** "Merge" = push the branch,
  `gh pr create --base master`, wait for CI (`gh pr checks --watch`), `gh pr merge --merge`, then
  `git checkout master && git pull`. A release = `release/X.Y.Z` from `master` (SemVer: MINOR for
  features, PATCH for fixes) with the version bump + dated CHANGELOG section, PR into `master`,
  merge; the Release workflow tags and publishes the AppImage / Flatpak / Windows / macOS
  downloads. Nothing is merged back. Never tag by hand.
- The user's own data must not be changed without a backup: their projects (e.g. `~/Test`),
  released games (`~/releases`), the asset library (`~/.local/share/rustpg2d/library`) and
  `example_project/saves/`. Test on copies in the session scratchpad instead.
- `ROADMAP.md` holds the planned releases and their work items with design notes. When the
  user asks for the next feature or names a roadmap item, start from its block, follow *How to
  work from this roadmap* there and keep the item's status up to date.
- **Documentation:** `README.md` is the landing page (pitch, screenshots, highlights, download,
  build); the **Creator's Manual** (`Documentation/manual/`, one chapter per area, index in its
  `README.md`) describes every user-visible feature and how to use it: keep it up to date with
  every change creators or players see (controls in `15-players-guide.md`, editor tools and forms
  in their chapters, game systems in `09-gameplay.md`). Add a README highlight only for notable
  features. Keep the manual's `08-scripting.md` current with every script API change (tests fail
  when an engine script function is missing there or in the `API` table of
  `engine/src/script_api.rs`, and its code
  examples must compile), `07-events.md` with every event, condition and action,
  `13-ai-agents.md` with every agent server tool (a test) and `17-testing.md` with every
  autoplay command (a test). `Documentation/architecture.md` is the only document outside the
  manual (for developers of the engine).
  Screenshots live in `Documentation/images/` as lossless WebP (taken with autoplay / editor
  scripts on a scratch copy of the example).

## Workspace map

`Documentation/architecture.md` explains how these pieces work together (the runtime's frame,
the data model, formats and compatibility rules, caveats); keep it current when the architecture
changes. The modules:

```
crates/gfx/src/         the platform layer (0.36): lib.rs (the context, begin / end frame, with_screen), batch.rs
                        (the draw list: draw calls with their projection, one render pass per run into the same
                        picture), texture.rs (Image, Texture2D, RenderTarget, Screen, read-backs), material.rs
                        (WGSL materials, declarations generated), camera.rs, shapes.rs, text.rs (+ atlas; macroquad's
                        code), input.rs (Input: fed by the window or an embedder), window.rs (winit: desktop and
                        the web's canvas), audio.rs (kira), web.rs (the browser's services), time.rs, gpu.rs
crates/editor-core/src/ the editor without its UI: workspace.rs (Workspace: project, open maps, selection, view,
                        status), doc.rs (MapDoc + undo), history.rs (definitions' undo: history_frame), timeline.rs (the one history over definitions and maps: `Workspace::begin` names a step), meta.rs (the
                        creator's folders, tags, notes, favourites, and the pack an asset came from with what the project keeps of that pack: editor/meta.ron, `Workspace::meta_edit`, `packs_used`, `add_pack_credits`; a map's things hidden and locked in the Outliner, by `mark_of` (`e12`, `z3`, `s:oak`), no step of the history: `view_marks` / `set_view_marks` / `clear_view_marks`), schema.rs (the
                        field schema: shapes from the engine's types + labels, sections, id fields), rename.rs,
                        refs.rs, search.rs, problems.rs, mapops.rs, mapedit.rs (what changes the open map, a step each; `placed_one` = a placed one of a definition, start map first, and `beside` = a free tile next to it, for *Try it*), events.rs (triggers, conditions and actions in words; the actions' groups), scripts.rs (a script editor's logic: context, suggestions, typing, painting, issues; `error_place` / `Workspace::script_error_place` = a game's script error as its file and line), names.rs (flags, variables, text variables: where each is set and read, rename everywhere), export.rs + package.rs (the game's export with its pre-flight; AppImage / Flatpak), cutscene.rs (a cut-scene at a moment: where its actors are, the camera), fromfile.rs (new definitions from files: a .glb or .png as a prop, a .png as a sheet or as ground, a sound file as a sound, a .ttf / .otf as a font), plugins.rs (a project's plugins: rows with their plugin.ron, added from the library or a file, removed with the folder kept aside, on / off, parameters, order), cleanup.rs (clean up unused files over the engine's unused.rs: Cleanup with its picks, cleanup_find / cleanup_apply, what is kept remembered in the editor's settings; `files::config_dir_here` gives a test settings of its own: the core's tests never touch the real ones), langs.rs (translations: Workspace::languages = how far each is, LangTable = a language's texts being translated, written as lang/<code>.ron), structdoc.rs (a structure worked on as a map of its own, MARGIN tiles larger on every side (own_tiles): open_structure, sync_structures = finished changes into the definition and the map rebuilt when the definition changed, resize_structure), packs.rs (packs in the editor, free functions under the Workspace's: `preview_of`, `install_into`, `update_in`, `record_installed`, `record_starter` (a library filled before 0.36), `starter_news` (said once: `packs.ron`'s `told`); pack_preview, install_pack into the library with SameId::Keep / Replace / Copy and the record `packs.ron`, update_pack = a newer version asset by asset over starter_update::plan / apply with the pack's history `packs/<id>/history.ron` and a backup of the library first, share_pack = a selection as a pack file + its index entry, read_index / download = sources by web address or folder; `sources` = the official one (`official_source`: the release's `index.ron`, `starter::official_index`) unless removed, then the creator's, `add_source` / `remove_source` in the editor's settings; commands `packs.share|look|install|source|get|list`), pixels.rs (a picture painted a frame at a time: PixelDoc with its tools, frame operations and own undo; `seamless` = a material's texture, wrapped at the frame's edges), tours.rs (guided tours as data: TOURS, each Step with its Check of the project's state, its anchors (the controls to point at, the nearest first) and its Place (the tab it is done in); TourRun::done / current / tab), manual.rs (the Creator's Manual built in: chapters() from Documentation/manual, parse = Markdown into blocks, search, topic = a chapter's section by words; a test keeps the manual's links valid; releases() = the changelog's newest versions for *What's new*; drawable = what the editor's font lacks written plainly: a studio test draws every chapter, so a new sign in the manual needs its line there), modelcheck.rs (a 3D model looked over: Workspace::model_checked = the engine's check with the clips its files hold and what is missing, model_play / model_guess / model_rig = the fixes; `model_height` = how tall it is shown, one step; `sync_models` = loaded models following their definitions after undo / redo), looks.rs (a character's look: the colour features and piece slots of its model, what another model changes), graph.rs (a map's events graph: who has events, their events, script functions, maps; edges owns / calls / event / state / travel; `Workspace::events_graph`, a `Card` a node in the event sheet's words, `Graph::dump`), visualedit.rs (a visual script's canvas without its UI: the palette's entries, linking, adding, copying, grouping), settingsfind.rs (*Find a setting*: every setting and the fields inside them with page, pointer and the groups on the way; `Workspace::find_setting`), exportjob.rs (the export as a job on a thread: `Workspace::export_job`, progress and cancel; `Workspace.exporting` makes saving wait; `Staging` = each step written into `.<slug>-export-<pid>` beside the target and moved in whole, leftovers cleared by the next export), build.rs of the crate (the manual's pictures built in: `manual::picture`), words.rs (counted nouns: `plural`, `count_of`, `counted`), quests.rs (a quest told from the project: `Workspace::places`, `quest_story` with lines that lead somewhere and worries; `quest_add_step` / `quest_move_step` / `quest_remove_step`), bulk.rs (one field of several definitions: `BulkOp`, `Workspace::bulk_change`, the Rhai formula of x), scriptfind.rs (text in scripts: `find_in`, `Workspace::find_in_scripts`), build.rs (the Build tool: walls, rooms, houses, roofs, openings; sync_buildings; a building by hand: `building_opening_at`, `building_look`, `prop_from_measures`, `houses_here` / `save_house_as_structure`),
                        mapcmds.rs (the map view's operations as the commands `map.place|scenery|row|scatter|paint|paint_line|paint_rect|fill|collision|zone|delete|duplicate|move|turn|align|replace|interactive|make_scenery|copy|cut|paste|waypoint[_remove]|stop[_remove]|spot|set|settings|link|save_structure|walls|room|house|roof|opening|take_opening|take_wall|hide|show|lock|unlock|open_structure|resize_structure`; things by words `e12`, `z3`, NAME, `X,Y`, `PROP@X,Y`, `X,Y+WxH`, none = the selection; `Workspace.clip` the one map clipboard, `Workspace.picked` what a command selected, for the view), gamesettings.rs (the settings pages beyond forms: factions (`names::NameKind::Faction`), hooks, where the game starts, `add_start_spawn`, `map_picture`, `says_own_text`), chardoc.rs (a character as one document: rules, day, talk, shop, loot, every placed one; `Workspace::character_doc`), packjob.rs (packs looked at, installed and updated on a thread as `exportjob.rs` does: on a copy of the library handed back with `Workspace::library_changed`, step, download progress, stop until it writes),
                        testsetup.rs (what a test-play starts with: kept per project, written as a save),
                        world.rs (the maps and the ways between them: survey_world, link_transitions), models.rs, library.rs (the asset library as the workspace uses it: library_to_project, make_from_library, start_with_basics, library_look = one library asset with what it needs as a workspace to draw pictures from; the Library tab's `library_assets`, `library_detail`, `library_tag`, `bring_from_library`, `library_pictures`, `picture_ready`; `look_from_library` over `library_merge`; `LibState::check_news`; `library_add_many` = *Add N to the project*, one step), libfilter.rs (the library filtered by what a kind is about: `FILTERS` = per kind the fields that make filters (a JSON pointer and how it reads: a value, its first word, set or not, which of some fields hold something, the id's start), labels and value words from the field schema; `offers` = the values the library's assets of a kind have, with counts; `LibQuery` = kind, search, pack / licence / tag and the kind's own filters, all "and"; the Library tab, its script words and `library_list` / `library_add` share it), starter.rs (where the starter library comes from; `open_library` fills a new library once by installing it, records an old one, leaves the starter's own folder alone), art/ (Meshy
                        jobs), project_file.rs (projects are one file, <name>.r2dproject = the data.pack format: a working copy
                        in <data>/rustpg2d/work (`<RUSTPG2D_EDITOR_CONFIG>/work` in tests), packed again on a thread
                        when it changed, `.r2dwork` record, recovery, "(changed N)" copies; folders are converted on
                        open unless RUSTPG2D_FOLDER_PROJECTS=1), files.rs (settings = <config>/editor.ron, recent, the bundled
                        example of packaged R(ust)PG2D = packed into ~/rustpg2d/example_project.r2dproject), repo_mode.rs (repository
                        mode: started in a checkout, the editor works on example_project and the starter library), mcp/ (the agent server:
                        tools.rs = the catalogue, exec*.rs (exec_packs.rs = the `pack_*` tools), coverage.rs = each tool against the command registry (`TOOLS`, `NOT_FOR_AGENTS`; a test), play.rs, watcher.rs, server.rs), tests/every_command.rs (every command applied, saved, undone and saved: byte for byte), srd_import.rs (the SRD 5.1 import from a
                        5e-database checkout, pinned SRD_COMMIT: races, subraces, traits, choices, the 334 monsters as library characters
                        (import_monsters; update_monsters_in = the example's), backgrounds, the 12 classes (import_classes: feature_effects
                        maps feature indexes to effects, starting equipment to library items); run by hand as the example
                        `cargo run -p rustpg2d-editor-core --example srd_import -- CHECKOUT`, in the library only for its tests)
crates/studio/src/      the editor (package and binary rustpg2d-editor): main.rs (the eframe window, the RUSTPG2D_STUDIO_SCRIPT
                        runner `run_script`; `--headless [PROJECT] --mcp PORT` = the agent server without a window), shell.rs (dock, browser, palettes, tabs), form.rs (forms from the
                        field schema; a tab narrower than `form::NARROW_BELOW` (640) draws its form narrow: `is_narrow` / `set_narrow`), thumbs.rs (pictures of assets from the engine's textures), gallery.rs (New…),
                        sheet.rs (the event sheet: every list of triggers / conditions / actions in a form as When / If / Do rows), scriptedit.rs (a script's tab), namespage.rs (Flags and variables), publish.rs (Publishing), timeline.rs (a cut-scene's timeline, in its tab), nodesview.rs (a visual script's canvas, in its tab), artshop.rs (a sound played, its waveform with loop points and volume, and a sprite sheet cut into frames, at the top of their tabs; `SoundStage::listen` = play / loop / stop only, for the Library tab), pixeledit.rs (the pixel editor under a sprite sheet's picture and at the top of a ground material's tab: the canvas, tools, colours, the wheel zooming at the pointer, *On the ground*), modelshop.rs (the model workshop at the top of a 3D model's tab: the model playing its animations, the check's problems, each animation's clip picked, rig templates, the skeleton from the front / side / top with joints dragged, *Mirror*, *Where the blow lands*, *Colours on the model*), animshop.rs (an animation's stage at the top of its tab: a straw dummy with the animation drawn as the game draws it, a strip of time), itemshop.rs (the item workshop at the top of an item's tab: its 3D model in the hero's hand, where and how it is held, its icon rendered), charshop.rs (the character workshop at the top of a character's tab: the figure animated, its model, pieces and colours picked, *Start from…* the project's or the library's characters (`LibPictures`), the whole character's cards), spellshop.rs (a spell's area at the top of its tab: the tiles it covers on the isometric grid, the caster, the aim), propshop.rs (the prop workshop at the top of a prop's tab: the prop on a stage, its hitbox, use spot and light dragged, someone using it, a building's ridge, eaves and openings dragged), librarypage.rs (the Library tab: pictures, filters by pack / licence / tag, an asset's detail, drags onto maps and the browser), tourpanel.rs (a tour being followed: its window, the frame around the control to use; a control a tour points at calls `tourpanel::mark(ui, "tool:Terrain", rect)` (one scrolled out of view says nothing), in a form `mark_here` under the scope the Inspector sets (`thing:add:event`); every tab marks `tab:NAME` while it is drawn), helpview.rs (the Help tab: the manual's chapters, search, links, *What's new*, a field asked about; `Shell::help_topic` = what F1 opens), pluginspage.rs (plugins at the top of the Scripts & plugins page), cleanupwin.rs (the *Clean up unused files* window), defwin.rs (*Delete…* and *Rename…* of a definition or a map as windows: where a used one is used (a map's: `Workspace::map_usages`), a new name and under *More* a new id), setupwin.rs (*Test setup…*: what a test-play starts with, as a form), langpage.rs (translations at the top of the Languages page: the languages, a language's table, the language play-tests start in), agentspage.rs (the AI agents page: the agent server started and stopped, the set-up for an agent's program copied, the calls), packspage.rs (packs on the Library tab: a pack shown before it is installed, the installed ones, sources read beside the editor, the job line with *Stop*; the *Share…* window), gamepages.rs (the settings pages' own blocks: *Where the game starts*, the factions' table, the hooks; script words `factions`, `hooks`, `start`), statblock.rs (a stat block's editor in the forms: template, abilities, attacks / actions / traits as cards), classlevels.rs (a class's levels as a table: features, numbers, spell slots), dialogpreview.rs (the line of talk being written, drawn by a silent game's `Game::draw_dialog_preview`: asked for by the sheet, painted by the shell after the dock), artpage.rs (the Generate art page: the form, the account, the jobs; a UI test must never click *Draw it*), pick.rs (the system's file dialogs: `pick::browse` = a *Browse…* button, the answer taken by its `Key` in a later frame; `answer_next` for tests), labels.rs (the script's controls by name: an egui plugin keeping each frame's AccessKit nodes, their places from `read_response`; `clickon`, `where`, `labels`),
                        mapview.rs (a map's tab: view, tools, Outliner, Inspector; buildtool.rs = the Build tool's panel) over scene.rs (a map drawn as the game does),
                        windows.rs (tabs torn off into windows of the system: `Windows`, `Torn` with a dock of its own drawn as an immediate egui viewport; `take_floating` turns egui_dock's floating windows into them; `put_back`, `pinned_left`), dragref.rs (assets dragged from the browser onto a form's reference field; `released::<T>(resp, accept)` = a drop zone's payload, only of its type; `carry` = a drop let go over another window handed to it), pictures.rs (the home screen's pictures of the projects, `<config>/pictures`), layout.rs also: presets, windows and pins in the kept text, a layout per project (`EditorSettings.layouts`, `layout_presets`, `recent_docs`, and the pickers' *Last used*: `EditorSettings.recent_picks` by project and kind, `form::note_pick`),
                        worldview.rs (every map and the ways between them), graphview.rs (a map's events graph in its tab `graph:MAP`: cards on an egui Scene, a click = `Ask::GoTo`; `on_screen` maps a card's place to the window for tests),
                        nav.rs (back and forward: the documents looked at), toasts.rs (toasts with Undo: `toasts::say` / `refuse` for buttons that change much; commands get theirs in `Shell::run`), prefs.rs (the Preferences tab: theme, size of everything; `prefs::dark()` / `ok_color` for colours that follow the theme), keys.rs (`Keymap` = every shortcut through one lookup, `KeySheet` = the shortcut sheet with rebinding; `Shell::invoke` does a command as its menu entry), layout.rs (the dock's arrangement kept in the editor's settings), titlepreview.rs (the title screen as the game draws it on the Title & menus page), findsetting.rs (the search at the top of the settings pages), questshop.rs (the quest designer at the top of a quest's tab), bulkbar.rs (the bar of a kind's table while rows are chosen), golden.rs + snapshots.rs (tests only: kept pictures compared, the main screens drawn), play.rs (the game in a panel: its bar = `Bar`, the State panel = `StatePanel`, both tested without a GPU, the *Console* and *Script errors* panels, the Inspect click's menu (*Its place on MAP* / *Its definition*), *Run in the game*); examples/mcp_smoke.rs
crates/engine/src/      library: everything shared by game and editor
  defs.rs               Database: sheets, items, props (+states, container, lock, anim),
                        characters (+shop), sounds (+loop_from / loop_to: SoundDef::loop_region), quests, structures; serde formats of defs/*.ron
  skills.rs             SkillSettings (project: magic), SpellDef (SRD 5.1 spells: level, SpellCast, SpellRange, Area/Shape (`SpellDef::area_tiles(origin, point)` = the tiles it hits, for fights and the editor's preview),
                        components, concentration, classes, parts: Vec<SpellPart>, story_only, SpellVisual; projects
                        below RULES_VERSION are refused);
                        runtime/spells.rs (slots by class level, known / prepared / spellbook, concentration, scrolls,
                        casting out of fights, level-up picks), runtime/turns/casting.rs (Cast in fights: targets,
                        areas, resolve_spell, buffs in AC / speed / rolls); buffs = srd::conditions::Buff on ActiveCondition
  srd/                  the SRD 5.1 rules: equipment.rs (armor_class, weapon / armor proficiency, coins: change,
                        format_cp, FOCUS; ItemDef srd / cost_cp / weight / coin_cp, Weapon category + properties,
                        Armor category / base_ac / dex_max / str_min, RULES_VERSION 4;
                        runtime/equipment.rs, runtime/money.rs = the purse, shops in coins), magic_items.rs (MagicItem =
                        ItemDef.magic: rarity, attunement (MAX_ATTUNED 3), bonus, effects = FeatureEffect, charges +
                        recharge at dawn (ItemStack.spent), ItemSpell, use_parts; SRD text parsers; runtime/magic_items.rs:
                        items in effect folded into hero_traits / who_traits, WorldState.attuned / ability_base, dawn,
                        spells from items in the Cast window; EquipSlot::WORN = neck, cloak, belt, feet, hands, two rings), dice.rs (expressions `2d6+STR`, seedable thread-local Rng: `seed`,
                        RUSTPG2D_SEED, autoplay starts at 1; advantage / disadvantage), abilities.rs (six abilities,
                        modifier, proficiency bonus, the 18 SKILLS and the TOOLS by SRD index id, proficiency_id),
                        check.rs (Spec = what a check rolls: skill / ability / ability:tool / save; RollRecord = the
                        encounter.rs (Difficulty, EncounterEntry, the SRD's
                        XP_BY_CR, budget = own formula, pick within it, seed_of); combat.rs (pure rules of fights: FEET_PER_TILE, AttackSituation / odds, attack rolls, crit_dice,
                        Cover::of_lines, DeathSaves, step_cost); statblock.rs StatAttack + multiattack;
                        roll log); conditions.rs (Condition, ConditionSpec / ActiveCondition = WorldState.effects and
                        RtEntity.effects, rules(); 0.27's status effects read through reprs; runtime/effects.rs, rest.rs =
                        short / long rest); damage.rs (DamageType, Defenses); rules.rs (rules.ron = the SRD's
                        texts of conditions, damage types, languages, alignments, abilities, skills + its race /
                        background ids, written by srd_import; ATTRIBUTION / ATTRIBUTION_FILE, srd_content(db),
                        ProjectConfig.srd); statblock.rs (StatBlock = CharacterDef.stats / EntityInstance.stats; npcs.ron = the
                        SRD's 35 NPC templates, written by srd_import: npc_template(id)); RulesSettings (ProjectConfig.rules: the new hero's scores, proficiencies, show
                        checks), RULES_VERSION (ProjectConfig.rules_version). WorldState.abilities /
                        proficiencies / rolls + check() / roll_dice(); runtime/rolls.rs shows checks, the journal's
                        Rolls page, status rolls= abilities= prof= profs=
  races.rs              RaceDef (defs/races.ron): bodies per sex, creator looks, proficiencies (no max HP / speed / defense since 0.36: walk_ft, hp_per_level, traits; adopt_old_speeds converts 0.35's speed percent on load)
                        (RaceDef.skills), size, SRD data (parent = subrace's race, merged(), ability_bonuses,
                        walk_ft, size_category, darkvision_ft, languages, resistances, traits, choices
                        (RaceChoice/ChoiceKind), colors); build_hero (creator picks -> scores, proficiencies,
                        languages, resistances); runtime/races.rs applies them (WorldState.player_race)
  backgrounds.rs        BackgroundDef (defs/backgrounds.ron: proficiencies, language_choices, equipment, feature),
                        LANGUAGES / language_label (runtime key language:<id>)
  classes.rs            ClassDef (defs/classes.ron: hit die, saves, proficiencies, skill choices, equipment, levels 1-20
                        with features + numbers, subclasses), ClassFeature (FeatureEffect = the passive vocabulary +
                        Resource / Act (ActEffect, ActCost) / riders, FeatureChoice), HeroClass (class, subclass, picks: WorldState.class, CharacterDef.class + level,
                        Companion.class), ClassTraits::of (effects at a level); runtime/classes.rs (hit die, AC, speed,
                        training for checks, member_block = a classed party member's stat block, set_class_of),
                        runtime/levelup.rs (the level-up window over WorldState.levelups; autoplay `levelup`)
  achievements.rs       AchievementDef (defs/achievements.ron), Progress = the player's unlocks
                        (achievements.ron next to settings.ron, not in save games)
  crafting.rs           RecipeDef (defs/recipes.ron): result, ingredients, station, skill level;
                        missing / craft / fits
  structure.rs          StructureDef::capture / place (ground cells + decorations + clear marks +
                        collision + entities; editor-only, placing writes ordinary ground / decor)
  project.rs            ProjectConfig (project.ron), defs loading/saving (DEFS list, parse_defs),
                        TILE_SIZE = 32, CharacterCreation / SexChoice, made_before_035 / refuse_before_035 (MADE_BEFORE_035:
                        projects older than 0.35 are refused)
  settings.rs           player options (Options menu): ~/.config/rustpg2d/<game>/settings.ron,
                        RUSTPG2D_SETTINGS_DIR overrides the folder (set it to a scratch dir in tests)
  render/character.rs   Anim (what a character does: walk, idle, attack, hurt, extra clips) and the look /
                        equipment of a placed character. Characters are 3D models: an Appearance =
                        model + colors (feature name -> colour); Models::look_of resolves it (model, else
                        the built-in mannequin, models/mannequin*.glb embedded in the engine); render/recolor.rs maps a model's feature shades onto
                        the chosen colour by brightness. ModelDef.playable / female = offered by the
                        creator. Old figure sheets (`kind: Body`) load as plain sprites.
  hands.rs              held items: in_hands() = what is in which Hand (the weapon or a tool in use, the left
                        hand's item, by their kind; a carried prop fills both); render/model.rs
                        puts their 3D models (ItemDef.model) on the hand bones (an item without one isn't
                        shown), held_tip = a held item's far end; carried_model() = a carried prop's 3D
                        model (its first state's), drawn upright in front of the chest at most ARMFUL of
                        the figure's height (render/model.rs carried_prop; a painted prop isn't drawn).
                        Items on the ground: model::lying_rotation (long along the ground, flat on its face,
                        else standing, from the hold data), render/model.rs lying_id(item) = a still model
                        made on first draw (LYING_SCALE, LYING_MIN), Assets::draw_item / draw_item_contact /
                        item_rect (the game, the editor's scene); without a model the icon
  (pieces)              figures from pieces: ModelDef.part (ModelPart: slot, style, fits, hides, offer) = a model worn
                        by others, ModelDef.parts = a figure's own pieces, ModelDef.stand = the figure's height when
                        its file is only its head, Appearance.parts (slot -> piece id or style, NO_PART), ItemDef.wear
                        = the style shown while worn (Gear.worn); render/model.rs parts_of (own < chosen < worn, hides),
                        pieces skinned with the body's pose (Model::bind_to / skin_on) and drawn in the same pass,
                        feature colours by name with the body's defaults; creator rows Hair style / Beard
                        (CHOSEN_SLOTS); Models::sheet / check (agent tools model_sheet, model_check), oversize
                        (DRAW_VERTICES) -> Models.warnings; status parts=
  model.rs              3D character models: Model::load (gltf crate: skinned mesh, nodes, skin, clips,
                        texture downsized), add_clips (more files of the same rig), pose (root motion
                        removed), skin (CPU), facing_of (clip alignment); render/model.rs renders poses
                        off screen (cel shader, outline, held items on quads at the hand bones, busts)
                        into cached atlas pages (Models in Assets; PoseReq / Cell / Gear); ModelDef in
                        defs/models.ron, Appearance.model
  ground.rs             painted ground: MaterialDef (defs/materials.ron), Ground = chunked 8 px cells (a
                        map material slot + 1), brushes (paint_circle / line / flood_fill), MaterialTable
                        (walking per cell, tiles blocked when half their cells are, footsteps);
                        render/ground.rs draws it with a GLSL ES 100 shader (cell textures, atlas,
                        material table texture, crisp / soft edges, rims, flow)
  building.rs           buildings from measurements: PropDef.building (BuildingShape: walls on the hitbox, Gable / Hip /
                        Shed / Flat roof, ridge, pitch, overhang, tiled pictures in one atlas, Opening doors / windows by
                        WallSide, chimneys) -> build() = a still Model (units = tiles, x east, y up, z south), registered as
                        model `@building:<prop>` (Models::add_buildings / rebuild_building; PropDef::model_at gives it);
                        BuildingShape.walls = false: a roof alone; joins = joined buildings (build_joined: the roof runs
                        on into the other's, their shape is Model::occluder = depth-only geometry, Model::shadowless)
  decor.rs              decorations: Decor (a prop's picture at a pixel position; Flat / Sorted / Above),
                        Map.decor_defs + Map.decor, DecorIndex (by chunk), DecorLook, ScatterDef
                        (defs/scatter.ron); the runtime
                        draws them sorted with characters and puts solid ones into the occupancy base
  hooks.rs              script hooks: HookDef (ProjectConfig.hooks: hook, function, priority, enabled), HOOKS (names, map
                        fields, docs), HookTable; ScriptHost::call_hook (map in, changed map or () out, under
                        HOOK_OPERATIONS); runtime/hooks.rs Game::hook / hooked at the call sites (damage, heal,
                        item_use, xp, level_up, buy / sell (shop_ui price cache), craft, map_enter, new_game,
                        save, load, menu_open, effect_apply); status hooks=
  plugins.rs            plugins: plugins/<id>/ (plugin.ron = PluginDef: version, api, parameters (ParamDef / ParamKind /
                        ParamValue), hooks, title / pause entries, hud; scripts/, defs/ with files relative to
                        the folder), ProjectConfig.plugins (PluginRef: id, enabled, parameter values, load order);
                        apply (the game adds the enabled ones in Game::new: hooks, menus, missing defs; scripts via
                        ScriptHost::set_extra_dirs, plugin_param), `pack` = a plugin shared as a pack of its own (`Pack::of_plugin`, id
                        `plugin.<id>`), `from_file` reads such packs and 0.35's `.r2dplugin`, install / remove; the editor's plugins.rs / pluginspage.rs (the
                        Scripts & plugins page; `plugins …` script words); status plugins=
  dialog_codes.rs       message codes in dialog / choice texts ({c:gold}…{/c}, {i:item}, {w:0.5}, {s:2},
                        {name:…}, {at:top}): split / plain / unknown_codes; runtime/ui.rs types and
                        draws them (codes become private-use marks that survive wrapping)
  fog.rs                fog of war: Explored (tiles per map, saved as a compact string), REVEAL_RADIUS
  fonts.rs              project fonts: FontDef (defs/fonts.ron: TTF / OTF, pixel grid, scale, licence),
                        FontRoles (ProjectConfig.fonts: ui / dialog / hud / title + fallbacks), Coverage
                        (ttf-parser cmap), builtin_covers (ProggyClean = Latin-1 + €); runtime/text.rs
                        draws with them (text::role guards, runs split per character by font)
  menus.rs              the title screen and pause menu: TitleScreen (ProjectConfig.title: background map
                        at a tile / hour or a picture, logo, music, darkening, entries, align, panel),
                        PauseMenu (ProjectConfig.menu), MenuEntry (built-in + Custom = a script function),
                        ProjectConfig.credits; runtime/menu.rs builds its rows from them (empty = built in)
  pictures.rs           picture layers: Picture / PictureLook / PictureMove / PictureTargets, Easing, Blend
                        (WorldState.pictures, saved); runtime/pictures.rs runs Show / Move / Erase picture
                        and draws them above the map, below the HUD
  routes.rs             move routes: RouteStep (move, toward / away, turn, wait, jump, speed, anim, sound,
                        through, script; summary / parse); runtime/routes.rs runs them (Action::MoveRoute,
                        routes end with the map, hop drawing, route clips)
  common_events.rs      CommonEventDef (defs/common_events.ron): name, CommonTrigger (Call | Parallel{flag} |
                        Autorun{flag}), actions; Action::CallCommon inserts them; runtime/common.rs runs the
                        parallel ones (own ActionRunner each, Game.common_runs) and queues autorun ones
  camera.rs             CameraAim (Player | Tile | Follow) of Action::Camera; runtime/camera.rs pans / zooms
                        (Game.cam, camera_focus feeds Game::camera; back to the player when the event is
                        over); runtime/scroll_text.rs = Action::ScrollText (modal overlay, also on the title)
  runtime/input_box.rs  Input number / Input text: the window, its input, status input=; WorldState.texts = text
                        variables ({name} placeholders, Cond::TextVar, get_text / set_text)
  timers.rs             timers: Timer (left, shown, function / event at the end), tick, clock
                        (WorldState.timers, saved); runtime/timers.rs counts down (not in menus / dialogs),
                        draws shown ones, queues their end; Cond::Timer
  screen_fx.rs          Tint screen / Fade out / Fade in: Overlay (a colour changing over seconds), ScreenFx
                        (WorldState.screen, saved); runtime/juice.rs draws them (+ the unsaved flash)
  script_ui.rs          script UI data: HudElement / HudKind (text, image, bar, minimap: runtime/worldmap.rs draw_minimap from the map screen's picture) / Anchor (WorldState.hud, saved),
                        Source (a bar's value: variable, number, hp:NAME, max_hp:NAME), ScriptWindow /
                        WindowRow / WindowRequest (WorldState.window_request, not saved); runtime/script_hud.rs
                        draws the HUD elements and the modal script window
  skin.rs               UI skins: SkinDef (defs/skins.ron: nine-slice pictures of sheet frames, colours,
                        dialog colour names; every part optional), ProjectConfig.skin; runtime/skin.rs
                        draws every window frame, button, cursor, toast, HUD frame, bar and window text
                        colour (each call takes the place's built-in colour: no skin = unchanged look)
  state.rs              WorldState = save game (flags, vars, inventory, quests, shops,
                        player name/sex/look), Sex, expand_text() placeholders
  map/                  Map (painted ground, decorations, collision, objects), zones (spawn, portal,
                        trigger, spawner, encounter, transition), io.rs = map file format (postcard ground /
                        decor + RON `Meta`; versions 1 / 2 (tile maps) are refused)
  events/               GameEvent, TriggerOn, Cond, Action (mod.rs; Action::Off = an action switched off, skipped); ActionRunner (runner.rs)
  script.rs             Rhai engine and the script API
  unused.rs             unused assets: models / sheets / sounds / materials / fonts nothing names (other defs, config,
                        maps' Meta as RON strings, script + plugin text as substrings; used assets add theirs until
                        stable; playable models, pieces fitting used bodies, mannequin, emotions sheets by rule; rig_*
                        = tools) + stray files in asset folders; slim (release::game_files: exports leave them out),
                        delete (backup first); the editor's cleanup.rs / cleanupwin.rs (Assets menu, when a project is left)
  script_refs.rs        ids inside scripts: string arguments of API calls (API_IDS), used for
                        renames (rename_in_script) and the editor's script check
  runtime/              Game: mod.rs (loop, actions, drawing), charwin (the tabbed character window:
                        Character = inventory_ui, Sheet (SRD character sheet) / Spells = skills; C/I, K, L, Tab), cutscene (Play
                        cutscene: HUD off, bars, walk_to / approach / place), combat (HP, damage outside fights, defeat, HUD), turns/ (SRD
                        turn-based fights: Game.fight = Combat (not saved), start / join / end, initiative, the walk with
                        opportunity attacks, attacks, combat_damage, death saves; actions.rs = TurnAct + the SRD's actions;
                        ai.rs; ui.rs = order / action bars, overlays, cursor, log, input; features.rs = class actions
                        (the bar's Class entry, uses in WorldState.spent / Companion.spent, rests), riders, reactions,
                        ClassFx (rage…), ai_class_step; casting.rs = spells (Aim::Cast(spell, slot)); status combat= / death_saves= / resources= / class_fx=,
                        autoplay `turn …` = Game::turn_command, `turn class ACT`, `turn cast SPELL [NAME|X Y] [slot N]`, `turn aim`, `turn log`), equipment, locks,
                        inventory_ui, shop_ui, crafting_ui (Open crafting window; quality steps roll a check), achievements (checks, toasts), minigame (fishing; locks are DEX checks in locks.rs), furniture (sitting, sleeping: PropDef.use_spot), gather (gathering props with a tool, regrowing prop states), farm (farm plots: planting seeds, crops growing, harvest), activities (characters seen fishing / hammering / reading at their spot), crafting_ui also checks RecipeDef.station_state against the station prop (cooking fires), orders (companion orders menu, G / pad LB: AI fights / I command, stay, follow, gear), companion_ui (a companion's window: gear, bag, the player's inventory), npc_use (characters use the items they carry: potions when critical, cures, buffs; companion ammo), healing ("heal whom?" choice for heal spells / items with ItemDef.use_on, companions' HUD rows, Action::HealCharacter), journal, creator, patrol (routes; walk_to_tile = A* walking shared with schedule = daily routines, stops on other maps = visitors, furniture), companions (follow, carried across maps via WorldState.companions, Companion.ai = the AI plays their turns), lights (light sources,
                        clock), skills (skill bonuses, spells, aiming, K screen), fx (Fly /
                        Effect actions: scripted flying sprites and one-shot animations), menu (title/pause/options),
                        worldmap (M map screen), paperdoll (drawing characters: Game::look, model poses),
                        npc_items (NPC equipment / carried items: combat, drops, saved changes), mouse,
                        spawner (spawner and encounter zones: groups, SpawnerRt.group, encounter_group = the budget pick;
                        status encounters=), ui (dialogs, toasts), input (+ injection for autoplay), barks (speech
                        bubbles over heads), soundscape (Ambience zones, footsteps by material), stealth (sneaking:
                        Act::Sneak toggle, light at the player, enemies' player_sight, unaware = surprised), movement (Drop
                        zones: falls, running jumps as a player route; climbable walls with PropDef.climb_dc;
                        status fall= / climbing=), survival (srd/survival.rs in play: the load (carried weight, plain
                        rule or variant encumbrance -> speed, Training.heavy_load), food and water at each day's end,
                        the forced march, fast pace = -5 passive Perception; RulesSettings options; status survival= / load=),
                        checks (checks outside fights: Training.sight from the light at the hero + darkvision,
                        Training.help from companions, group checks, contests via WorldState; status senses=),
                        actionbar (the action bar outside fights: BarEntry lists, Make camp;
                        the quick bar is gone; status bar=), objects (props as SRD objects: PropDef.object,
                        breaking by the swing, forcing in locks.rs, RtEntity.obj_hp; status objects=), traps
                        (srd/traps.rs TrapSpec on ZoneKind::Trap / PropDef.trap, WorldState.traps by map/uid: noticing
                        once a second, Search, E disarms, springing; status traps=), poisons (srd/poisons.rs
                        PoisonDef on ItemDef.poison: coating the weapon (WorldState.coating, AttackSpec.poison),
                        expose_to_poison (Action::Poison), poison saves' advantage, wake_poisoned; status coating=),
                        diseases (diseases.rs DiseaseDef in defs/diseases.ron, WorldState.diseases: catching from
                        HitRider.disease / ExposeDisease, onset, the course in long rests, healing blocked, fits when
                        hurt, sight penalty via Training.sight_penalty; status diseases=),
                        turns/monster_actions.rs (StatBlock actions / legendary / regeneration / pack_tactics in
                        fights: save actions as synthetic spells with Game.action_dc, recharge, legendary actions
                        after turns, Legendary Resistance in who_check, troll regeneration; status monster_fx=),
                        turns/vision.rs senses (sense_of / perceives: stat block senses text, Buff::Sense and
                        FeatureEffect::Sense for the hero; stealth.rs sense_tiles for noticing outside fights),
                        turns/reactions.rs (make_attack = attack_with: protection_before the roll, hit_reaction
                        (Shield, StatBlock::parry, Uncanny Dodge, Deflect) then land_attack, hurt_reaction =
                        Hellish Rebuke; the hero's asked in MenuKind::Reaction (Combat.pending_react holds the
                        attack; settings.auto_reactions = by rule); status react=), shapes.rs (WorldState.shape =
                        HeroShape: hero_form_block stands in via who_block(Player) and the hero's AC / speed /
                        max HP / attacks; RtEntity.shape keeps the old entity (Polymorph), RtEntity.summon
                        (SpellPart::Summon: AI companions, join fights); ActEffect::Shape = Wild Shape; Action::ChangeShape / change_shape() =
                        change_shape (NpcShape.keep_hp: shared hit points, defeat_how reverts first: lycanthropes; characters' own
                        triggers also get Hour / MapEnter, MapEnter also on loading); the
                        beast window MenuKind::Shape / BarPick::Shape; status shape= summons=)
  quest.rs, inventory.rs, entity.rs, path.rs (A*), render/ (Assets, chunked tile renderer;
                        shared.rs = what the editor and its Play tab load alike (models' `Core`, items' `ItemCore`, sheets' `SheetPicture`) shared by weak
                        references keyed by definition + file stamps; `shared::enable` (Workspace with a GPU), off in the game binary;
                        loading.rs = loading beside the frame (0.36.2): `run_side_by_side` (scoped threads over a list), `Loader` (a queue
                        worked off by background threads, on the web a few ms a frame; asked twice = made once); the game's models
                        load on demand (`Models::lazy`: the first map's needs side by side, `runtime/needs.rs` lists them; the rest beside
                        the frame; `Models::get` loads one not arrived yet when asked), the editor's all at once (`Models::load_shared`, side by side);
                        lighting.rs = day/night ambient, LightPass light map, tile_lights;
                        parallax.rs = Map.parallax image layers behind / over the map;
                        iso.rs = the isometric view: project (x − y, (x + y) / 2), View (ground camera turned 45°
                        and squashed, upright cameras at feet, above() for screen overlays), order (depth by
                        feet, big footprints box to box), border_fade; Game::view / camera / upright; model.rs
                        ELEVATION 30° + ISO_TURN; keys move along the screen (screen_dir_to_world); draw_block = PropDef.block
                        walls as boxes, hides = the cut-away: a block whose drawn box covers the hero (Game::block_cuts once a frame, with_runs, HOLD); status view= … walls=)
  packs.rs              packs (0.36): the one file format (`.r2dpack`, a zip: pack.ron = PackManifest, assets/ = a
                        Bundle, plugins/, previews/, history.ron; FORMAT); Pack::from_bytes also reads 0.35's asset
                        packages, plugin files and the starter library file as packs; SourceIndex / IndexEntry =
                        what a source offers (size and SHA-256 checked); starter_from_dir = the starter library's
                        folder as the pack `rustpg2d.starter` (`starter_file_name`: rustpg2d-starter-library-X.Y.Z.r2dpack)
  library.rs            asset library + .r2dpack bundles (open_library only opens or makes an empty one: nothing comes
                        in by itself; OLD_STARTER_STAMP recognises a library filled before 0.36); refactor.rs = id renames / refs_of_*;
                        starter_update.rs = a pack's update asset by asset (StarterHistory, plan, apply, backup);
                        starter_pack.rs = 0.35's starter library file (.r2dlib), read only
  release.rs            standalone game export (Platform:
                        Linux / Windows / MacOS = <Name>.app, data in Contents/Resources; export_web;
                        packed = data.pack, else a loose data folder; bundled_root mounts the pack);
                        pack.rs = the data.pack format (scrambled index + files; Pack reads by seek);
                        macsign.rs = ad-hoc signing of exported macOS apps (CodeResources + code
                        directories, no Mac needed); hash.rs = SHA-256 / SHA-1 / Base64
  lang.rs               languages: lang/<code>.ron (texts = content, ui = runtime texts; built-in runtime texts in
                        engine/lang/<code>.ron: de, fr, es, pt-br, it, pl, ru, ja, zh-hans; builtin_ui), tr (content, used by expand_text + translate_db), tr_ui (runtime
                        texts, `{}` templates), content_texts / template (translation templates);
                        runtime/text.rs = the draw_text / measure_text the runtime imports (translating)
  sys.rs                the game's file / clock access: native std::fs (+ a mounted data.pack), web =
                        in-memory files from data.pack + localStorage (web/rustpg2d.js plugin); use it,
                        not std::fs, in game code
  web/                  index.html of exported web games (the runner pair comes from `cargo xtask-web`)
  desktop.rs            Windows start-up of game and editor (attach console, panic message box);
                        icon.rs = window icons, hero_icon (icon.png, else the player portrait) /
                        fit_icon / emblem (also the packages' icons; exports write the icon as
                        icon.png, the editor renders the player model's bust when there is no
                        portrait: editor-core's Workspace::model_icon)
  paths.rs              per-user folders per platform (XDG / %APPDATA%, %LOCALAPPDATA%, %USERPROFILE% /
                        ~/Library/Application Support, ~/Library/Caches); under_test() = a cargo test binary's own home
  glibc_compat.rs       math functions newer glibc re-versioned, defined in the engine so the game
                        and editor binaries need only glibc 2.34 even when built on a rolling
                        release (check: `readelf -V target/release/rustpg2d-game`, weak needs don't count)
crates/game/src/main.rs game binary: CLI args, window, RUSTPG2D_AUTOPLAY script runner
crates/packaging/       AppImage (pinned type2 runtime + squashfs via backhand) and Flatpak bundles
                        (flatpak CLI, or `flatpak-spawn --host` inside a sandbox) from an AppSpec;
                        glibc_needed (ELF version needs); re-exports the engine's icon.rs
crates/xtask/           `cargo xtask check-version | check-branch | release-notes` (no engine, builds in
                        seconds) and `cargo xtask-dist` (feature `dist`: toolkit AppImage + Flatpak, Windows
                        zip, macOS app folder + tar to sign on a Mac, the starter library as a pack
                        (rustpg2d-starter-library-X.Y.Z.r2dpack; also `xtask starter-pack [DIR]`) and `index.ron`
                        beside it = the official source of packs, published with the release)
.github/                workflows/ci.yml (required checks; scripts/ci/needed.sh = what a job has to do: nothing for a
                        merge already tested or a change of documents alone, master's cache filled), workflows/release.yml (merging a release PR =
                        tag + GitHub Release with the packages of the merged PR's CI run),
                        workflows/builds.yml (release builds of every platform in parallel: macOS per
                        architecture, Linux + xtask, web, Windows), workflows/macos-app.yml (codesign +
                        zip of the app the Packages job assembled), both called by ci.yml and release.yml,
                        actions/packages (assembly: llvm-lipo, xtask dist, smoke test; no compiling),
                        dependabot, PR / issue templates
assets/starter_library/ the editor's starter asset library: a library folder (project.ron, defs/,
                        sprites/, materials/, tilesets/ (pictures of converted tiles), sounds/, fonts/,
                        scripts/library.rhai) = the example's assets + extras; beside it starter_history.ron
                        (every version ever shipped: the `starter_history` example writes it). Not built into
                        the editor: releases ship it as the pack rustpg2d-starter-library-X.Y.Z.r2dpack
                        (engine packs::starter_from_dir, written by `xtask dist` / `xtask starter-pack`), editor-core's
                        starter.rs finds it (RUSTPG2D_STARTER_PACK=<file>|installed, repository
                        folder, the installed pack `<data>/rustpg2d/starter/starter-library.r2dpack` (0.35's .r2dlib
                        read too), a dev build's source folder), fills a new library with it once, and
                        the Library tab takes it as a pack (packspage.rs: *Take the one this editor has*,
                        or *Download it* from the release, checked against its SHA256SUMS)
example_project/        the example game, plain project files (edit them through the editor / its
                        AI agent server, see *Example content*)
scripts/art/rigs/       templates.py: the rig templates (Blender: skeleton, stand-in mesh, Walk / Idle /
                        Attack / Hurt) -> models/rig_*.glb of the example and the starter library
scripts/art/kit/        the figure kit: the starter library's voxel people built by script (README.md = style
                        guide, served as the agent resource rustpg2d://docs/figure-kit): kitlib.py (skeleton from
                        rig/human.glb, voxel blocks with merged faces, the .glb writer), figure.py (a build's body,
                        outfits, hair, beards, headwear, cloak as separate meshes on the same bones), kit.py (builds,
                        heads, pieces, the cast as definitions over the heads' files, items' shown styles), gear.py (item
                        models: weapons, shields, tools, backpacks, each with its hold point, direction and front; and every
                        other item by family: FAMILY_GEAR = `item_<what>` files from parameterised builders (flask, scroll,
                        tome, fruit, coins, gem, ring_band, pendant, key, wand, sack, coil, folded, helm, boots, case, …) with
                        their hold style), items.py (ITEMS: item id -> model file or `prop:<id>`), icons.py (`plan LIBRARY` = the editor script rendering the
                        icons other things share onto icons_<family> sheets, `sync PORT LIBRARY` = the example takes them; test
                        different_things_have_different_icons), creatures.py
                        (animals and monsters sculpted in voxels with the joints of their rig template; kit.py CREATURE_MODELS =
                        models over those files by size and colour, MONSTERS / MONSTER_CAST = the library characters that use them), build.py (--out DIR, --check; writes
                        manifest.json, compared by the test the_figure_kit_is_built_and_applied in crates/editor-core/tests/content.rs), apply.py PORT
                        (through an editor's agent server: files, model defs, items' wear, every item's model by items.py, race bodies, the
                        monsters' models; `--used-creatures --used-items` for the example, `--gear-only` = kit_build of the gear alone). After a change:
                        build, apply to the example (repository mode) and to the starter library (opened as a project),
                        then the starter_history example.
```

## Coding guide

- Match the surrounding style: long lines (~160 chars) are normal here, `///` doc comments on
  items, short comments that explain *why*. Rust 2021; clippy must pass with `-D warnings`.
- Errors: `anyhow::Result` with `.context(...)` in IO code; the game never panics on bad
  data — log with `eprintln!` (prefix like `[game]`, `[events]`) and carry on.
- Don't add dependencies without a good reason. The stack: wgpu 30 (the version egui-wgpu uses:
  the editor hands its device to `gfx`), egui / eframe 0.37 (the editor), winit 0.30, kira 0.12 (without its default
  features), fontdue 0.9, glam 0.34 (`scalar-math`: the vertex layout needs unaligned `Vec4`; projections and views
  come from `glam::camera`, a test in `gfx/src/camera.rs` pins their matrices),
  image 0.25 (PNG, JPEG), wasm-bindgen (xtask's `wasm-bindgen-cli-support` must be the same
  version: a test), lewton 0.10, postcard + lz4_flex, ron, rhai, zip 9, png 0.18 (`imageio.rs`); the editor's file dialogs are
  `rfd` 0.18 (`xdg-portal`), as the 0.35 editor's.
- **Compatibility** (maps, defs and save games of older versions load). Until 1.0.0 this is the default, not an
  absolute: a break is allowed only when keeping compatibility costs more than the feature, or makes it impossible.
  The user must agree to the break, and it comes with a conversion where possible (ROADMAP.md, *Compatibility until
  1.0.0*). From 1.0.0 on it is a hard rule, with a migration for every format change. The default rules:
  - New variants of `Action`, `TriggerOn`, `Cond`, `ZoneKind`, `OnUnlock` are **appended**
    at the end (map files store variant indices).
  - New fields get `#[serde(default)]` (or `default = "fn"`). New map object fields go in the
    RON `Meta` in `map/io.rs`. The postcard part of a map
    (`Core3`: `Ground` / `GroundChunk`, `Decor`)
    is stored by position without defaults and is frozen: a new property goes into `Meta`, or the
    format version is bumped with a reader for the old one.
  - Projects older than 0.35 are refused (`project::made_before_035`); 0.35 is the bridge that converts them.
  - Save games are `WorldState` RON: every new field needs a serde default.
  - `crates/engine/tests/fixtures/` holds 0.35's files (the example's defs and village at v0.35.0-alpha.1, a 0.35 quick save)
    and an older `project.ron` for the refusal; `cargo test -p rustpg2d-engine --test compat` must keep loading them. When a format
    changes, add the previous release's file as a fixture (its README says how); never edit one.
- Tiles are always 32 px; sizes in code are in pixels at that size (`Game::u()` = ts/16 scales
  effects). Rhai reserves `var`, hence `get_var` / `set_var`.
- Game UI (the built-in font, ProggyClean) has Latin-1 only (ä, ö, ü, ß, é, · work): no `∞`, `▲`, `✔`, `–`, `“` in `draw_text`.
  New runtime texts: draw them with the runtime's `draw_text` (`runtime/text.rs`, already imported in
  the runtime files) and add a line to every built-in language file, `engine/lang/de.ron` and the eight others (whole
  English string, `{}` for values; a test fails until each file has it).
  Content that is already translated (dialog lines, names) goes through `text::draw_plain` / `measure_plain`;
  never call `gfx`'s text functions directly in the runtime (they skip the project's fonts). A new HUD / dialog
  drawing function starts with `let _font = text::role(Role::Hud | Role::Dialog);`. Window chrome
  (panels, buttons, tabs, selection, toasts, HUD frame and bars) and window text colours go through
  `runtime/skin.rs` (`skin::panel`, `skin::button_picture` / `button_fill`, `skin::cursor`,
  `skin::normal()` / `dim()` / `highlight()` / `text(kind, builtin)`), never colour literals of their own. Projects without fonts
  still draw everything in ProggyClean, so runtime texts stay Latin-1. The editor draws with
  egui's default fonts and no icon font: its controls are words (pictures of assets come from
  `thumbs.rs`). No emoji and no arrows (`→`, `▲`, `✔`) in any string the editor draws: the font
  lacks them and a UI test stops at a missing glyph; text from the manual or the changelog goes
  through `manual::drawable`.
- Borrows in the editor's UI: the dock's tabs are drawn by `Viewer` (`impl egui_dock::TabViewer`
  in `shell.rs`), which borrows the fields of `Shell` it needs one by one; what a tab wants from
  the window (a tab opened, a thing gone to, a command run, a project left) it pushes as an `Ask`,
  which `Shell::ui` handles after the dock is drawn. A page or workshop is a struct with
  `show(&mut self, ui, ws, …)`, `status` and `word` (*Adding something to the editor* below).

- In scripted runs: build first (`cargo build -p rustpg2d-editor`: the script runs the binary, not the sources); the
  shell is zsh, where a glob that matches nothing (`rm -rf $S/x*`) aborts the whole line; an empty project to test on is
  the script's `project empty $S/p1` (`project new $S/p1` = with a hero and grass, which needs a library with the starter
  set); the 0.35 editor's files are in git history (`git show v0.35.0-alpha.1:crates/editor/src/FILE`).
- Something that changes the project is one step of the history: `ws.begin("What was done")` before changing, or
  `ws.begin_unnamed(..)` inside a function a command may wrap.
- A report on finished work says, in this order: what works now; what was tested and how (test names, what was done in
  the window); what was **not** tested; anything found wrong outside the task. Never "should work". A failed CI job's log:
  `gh api --allow-escape-sequences repos/Shadowrom2020/rustpg2d/actions/jobs/<JOB>/logs`.

### Adding something to the editor: the usual four places

1. **Logic** in `crates/editor-core/src/<area>.rs` as `impl Workspace { pub fn … }`, returning
   `Result<String, String>` (what was done, or why not, in a sentence). A unit test beside it on a
   project made with `crate::files::create_project(&dir)` in `std::env::temp_dir()`.
   A test that writes the editor's settings calls `crate::files::config_dir_here(Some(dir))` first.
2. **UI** in `crates/studio/src/<name>.rs`: a struct with `show(&mut self, ui, ws, …)`,
   `status(&self, ws) -> String` (one line for scripts) and `word(&mut self, ws, args) ->
   Result<(), String>` (the script's words). Copy the shape of `pluginspage.rs` (a block on a
   settings page), `itemshop.rs` (a block at the top of a definition's tab) or `cleanupwin.rs`
   (a window).
3. **Wiring** in `crates/studio/src/shell.rs`: a field of `Shell`, the same field borrowed in
   `Viewer` (two places: the struct and where `Viewer { … }` is built in `Shell::ui`), the call
   where it is shown (`Viewer::definition` for a definition's tab, `Viewer::settings` for a
   settings page, `impl TabViewer for Viewer` for a tab of its own), and a `*_word` function.
   What a tab's UI wants from the window goes through the `Ask` enum (handled in `Shell::ui`).
4. **Script word** in `crates/studio/src/main.rs`: `mod <name>;` at the top, and one line in
   `run_script`: `"word" => println!("[word] {}", self.shell.word_word(&cmd[1..])),`.

A **new tab** also needs: a variant of `Tab`, its `title` and `name`, `tab_named`, the list in
`show_tab` (`find_tab_from`), and `help_topic` (which manual chapter F1 opens).

### UI tests

`egui_kittest`, in a `#[cfg(test)] mod ui_tests` at the end of the UI file. The harness draws
a page's `show` and you click by label:

```rust
let mut h = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(|ui, s: &mut State| s.page.show(ui, &mut s.ws), state);
h.run();
h.get_by_label("Add calendar").click();
h.run_steps(3);
assert_eq!(h.state().ws.plugins_status(), "…");
```

- `Workspace::new(dir, editor_core::Gpu::No)`: no graphics device. Anything that needs loaded
  models or textures does nothing there; test that part in the window and say so.
- A file dialog never opens in a test: `crate::pick::answer_next(path)` says what the next one
  answers.
- `get_by_label` panics when two things have the label. Use `query_all_by_label(..).next()` or
  give your control its own name.

### Things that already exist (use them, do not write them again)

| You need | It is |
|---|---|
| A sentence for an event, a condition, an action | `editor_core::events::trigger_summary`, `condition_summary`, `action_summary` |
| The script functions of the project, what a script calls | `rustpg2d_engine::script_refs`, `ws.refs` (`editor_core::refs::Refs`) |
| A picture of a definition, a sprite, a figure in a pose | `crate::thumbs::Thumbs` (`of`, `sprite`, `pose`), `crate::charshop::draw_figure` |
| A *Browse…* button | `crate::pick::browse(ui, Key::…, label, title, want, start)` |
| Going to a definition, a map, a place in a script | `Ask::Open(Tab::…)`, `Shell::go_to(&Target)` |
| A pannable, zoomable canvas with cards and lines | `crates/studio/src/worldview.rs` |
| A strip of time with marks, a playhead, play / pause | `crates/studio/src/timeline.rs` |
| What the project doesn't use | `editor_core::cleanup` (`ws.cleanup_find()`) |
| Whether anything is unsaved; saving everything | `Shell::unsaved()`, `Shell::run("file.save_all")` |
| A path shown to the creator (the home folder as `~`), read back from a field | `crate::shell::said_path` (tests' named places, else `editor_core::files::said_path`), `editor_core::files::said_text` (paths inside a message), `editor_core::files::typed_path` |
| Work on a thread beside the window, with its step and *Cancel* / *Stop* | `editor_core::exportjob` (the export), `editor_core::packjob` (packs: on a copy of the library) |
| A picture of a library asset | `Workspace::library_look_of` / `library_look`, `charshop::LibPictures` (a list), `Workspace::library_pictures` (the Library tab) |
| A map changed without the pointer, by words | the `map.*` commands of `editor_core::mapcmds` (`ws.run_line("map.place prop chest 30 40")`) |

### Content route (the default for every feature)

1. **Look up what exists**: the script API (`engine/src/script_api.rs`,
   `Documentation/manual/08-scripting.md`), the event system (`events/mod.rs`: `TriggerOn`, `Cond`,
   `Action::templates()`; `Documentation/manual/07-events.md`), the definition forms, the agent server's
   tools (`Documentation/manual/13-ai-agents.md`).
2. **Build it** on a scratch copy of the example project, then in `example_project/` through the
   editor or its AI agent server (`write_script` + `check_script`, `upsert_def`, `write_asset`,
   `capture_structure`, map and trigger tools). Hang script functions on assets (an item's, prop's
   or character's definition triggers, a skill / spell *Script* effect): the library carries the
   functions an asset needs (`library.rs`, `Bundle::collect_with_scripts` into
   `scripts/library.rhai`), so a feature travels as assets. Story-specific logic of the example
   (quest steps, dialogs) goes on placed entities, zones and map triggers instead, so the
   definitions stay reusable.
3. **Put it into the starter library** with `library_send {assets, replace: true}`: feature
   assets keep their scripted triggers and functions. `drop_script_triggers: true` is only for
   example assets whose definition triggers run the example's story scripts (see *Example
   content*). Keep `lang/de.ron` complete.
4. **Verify** with autoplay and screenshots like any feature (*Verification*).
5. **Document**: the manual chapter of the area (saying it is library content), CHANGELOG *Unreleased*.

When the user approved an engine change, the addition is generic and small, and the feature
itself is still built as content on top of it. The checklist below is for that case.

### Where a new feature usually has to touch (approved engine changes)

- **New `Action` / `Cond` variant:** `events/mod.rs` (variant at the end, `label()`,
  `templates()`), the action's group in `editor-core/src/events.rs` (`ACTION_GROUPS`: a test fails
  until it is in one) and, when it deserves words of its own, its line in `action_summary` /
  `condition_summary` there (the event sheet's rows), execution in `runtime/mod.rs` (`execute`) or `Condition::eval` /
  `runner::conditions_met`; its fields in the event sheet are a form made from the field schema
  (`studio/src/sheet.rs` over `form.rs`: doc comments on the variant's fields are its help, a field
  holding an id needs its line in `schema.rs`'s `REFERENCES`, a flag or variable its line in
  `NAMES`), `refactor.rs` if it references ids, and a Rhai function in `script.rs` if useful.
- **New script function:** register it in `script.rs` and add it to the `API` table in
  `engine/src/script_api.rs` (parameters with their `Arg` kinds, description, `[since "X.Y"]` = the
  release's MAJOR.MINOR and *since X.Y* in its manual row; a renamed one keeps the old name with
  `[deprecated "new(args)"]` and a **Deprecated** manual row, tests check both); a removed function goes into `script_api::REMOVED` (name, release, replacement): the script check and the game's error line then name the replacement — that one table
  drives the editor's completion, the agent server's API resource, renames and the script check
  (id arguments), translation templates (text arguments) and the flag / variable collectors; a
  test fails until `Documentation/manual/08-scripting.md` describes it too. Note `go` and a few other words
  are reserved in Rhai.
- **New definition fields:** `SheetDef`, `ItemDef`, `PropDef`, `CharacterDef` and `MaterialDef`
  implement `Default` by hand (= the serde defaults; the test `defaults_match_the_file_format`
  pins it) and `fresh(id)` (the editor's value for a new one): add the field to both, and literals
  elsewhere use `..Default::default()`. The editor's form is made from the field schema: give
  the field a doc comment (its help), its section in `editor-core/src/schema.rs` (`SECTIONS`: a
  test), a label in `LABELS` when the field's name doesn't say it, and its line in `REFERENCES`
  (an id), `FILES` (a file) or `NAMES` (a flag, a variable) as it holds one. Then renames in
  `refactor.rs`, and dependencies in `refs_of_*` so library export carries what it needs.
- **New defs file:** `project.rs` (`DEFS`, load, save), `release.rs` (exported files),
  `library.rs` (`Database` literals).
- **Player-facing text:** run it through `WorldState::expand_text` (`{player}`,
  `{sir|madam}`, `{var}`) like dialogs, choices and quest texts.
- **Example content:** `example_project/` and `assets/starter_library/` are plain
  files (the generator that once wrote them was removed in 0.11.0), and the place where new
  features are built (*Content route*). Edit them with the editor
  and its AI agent server (`Documentation/manual/13-ai-agents.md`) in **repository mode**
  (`editor-core/src/repo_mode.rs`: started from the repository's root, `example_project/` is opened
  as a folder and the starter library is the asset library): `target/debug/rustpg2d-editor
  --headless example_project --mcp PORT --seconds 3600` from the repository root, or the window
  (`target/debug/rustpg2d-editor` with `RUSTPG2D_STUDIO_SCRIPT="agents start PORT; wait 3600; quit"`,
  which also answers map screenshots), plus scratch `RUSTPG2D_SETTINGS_DIR` /
  `RUSTPG2D_EDITOR_CONFIG`, and drive it with an MCP client (as `crates/studio/examples/mcp_smoke.rs`
  does). Writes save at once into the real files, so work on a branch. New art / sounds:
  draw or render them (e.g. a Python / PIL script in the scratchpad), then `write_asset` +
  `upsert_def`; new structures: build them on a map, `capture_structure`. Every example asset
  must also be in the starter library, identical (test `starter_library_has_every_example_asset`, `crates/editor-core/tests/content.rs`):
  send new or changed ones with `library_send {assets, replace: true}`, adding
  `drop_script_triggers: true` for assets whose definition triggers run the example's story scripts.
  Library-only assets: open the starter folder itself as a project (`RUSTPG2D_FOLDER_PROJECTS=1
  rustpg2d-editor assets/starter_library`, or `--headless assets/starter_library --mcp PORT`). Keep `lang/de.ron` complete and without leftovers
  (`translation_template de`, `write_translation`; tests in `lang.rs`). Existing entities keep
  their uids (saves reference them): add new ones, don't delete and recreate.
- **Testing hooks:** add autoplay commands and editor script words (`run_script` in
  `crates/studio/src/main.rs`) and extend `Game::status()` so the feature can be verified from a
  script.

## Verification

```sh
cargo build --workspace            # ALWAYS after engine changes: the editor's play-test and
                                   # scripted game runs use target/debug/rustpg2d-game
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown -p rustpg2d-game -- -D warnings  # the web game (CI's required job runs it)
cargo clippy --locked --target x86_64-pc-windows-gnu -p rustpg2d-game -- -D warnings   # the game for Windows (so does CI's required job)
cargo test --workspace
cargo build --release --workspace  # keep release binaries current too (export, user runs)
```

**Repository mode:** an editor started with the repository root as its current folder and no
project argument opens the real `example_project/`, and without `RUSTPG2D_LIBRARY` its library is
the real starter library. Test runs always pass a scratch project and set `RUSTPG2D_LIBRARY` (or
`RUSTPG2D_REPO=0`); in repository mode the editor says so when it starts (`[editor] repository
mode: …`).

Use the session scratchpad for everything temporary: copy `example_project` (minus `saves/`)
there and test on the copy. Set `RUSTPG2D_MUTE=1` and `RUSTPG2D_SETTINGS_DIR=<scratch>/settings` (the game's Options menu saves there), and for the editor
`RUSTPG2D_EDITOR_CONFIG=<scratch>/cfg RUSTPG2D_LIBRARY=<scratch>/lib` (project files' working copies then go to
`<scratch>/cfg/work`). The editor converts a project folder it opens into `<folder>.r2dproject` beside it: fine for a scratch
copy; set `RUSTPG2D_FOLDER_PROJECTS=1` to work on the folder itself.

- **Smoke run:** `scripts/ci/smoke.sh` (after `cargo build -p rustpg2d-game -p rustpg2d-editor`
  and `cargo build -p rustpg2d-editor --example mcp_smoke --example mcp_build`: `--example` builds
  only the examples, not the binaries) runs the game and the editor on a scratch
  copy of the example project and checks `status` fields (the editor: its agent server without a
  window, a game built from an empty project through it and played (`mcp_build`), and the window
  opening a map); CI runs it under Xvfb on every pull
  request (*Runtime smoke*, on the binaries *Build, lint, test* built with the repository's dev profile and no debug info:
  `CARGO_PROFILE_DEV_DEBUG=0 cargo build --workspace --bins --examples` makes the same ones). `WORK=<dir>` keeps its logs, `PORT=` picks the agent server's port.
- **Game:** `RUSTPG2D_AUTOPLAY="wait 1; press e; hold right 0.5; rclick 6 3; type Name; shop buy 0; close; status; shot /path/a.png; quit" target/debug/rustpg2d-game <project> [--no-title] [--map M --spawn S | --pos X,Y]` (`--pos` is in pixels: tile × 32 + 16).
  Commands: `wait`, `press` (`press shift+g` holds Shift; `press`, `pad`, `click`, `rclick`, `clickenemy` and `talkto` wait while the screen fades, `Game::fading()`, at most a second), `hold`, `keydown KEY` / `keyup [KEY]` (held across commands), `turn move X Y|attack NAME|action dash|…|end|ai NAME on|off|fast|start` (play a fight's turn; `status` prints `combat=` round:who:moved/speed:A|B…[order] and `death_saves=`), `levelup [FEATURE VALUE[,V] …]` (the first waiting level-up's choices; alone = first options; `status` prints `class=` hero[member=class…] and `levelup=` who:level…(open)), `pad BUTTON[+BUTTON]` / `padhold BUTTON SECS` (gamepad: `a b x y lb rb lt rt select start ls rs up down left right`; `status` prints `pad=` and `shake=` (seconds left, `off` when disabled); `weather=` kind:intensity(map|set), particles, rain sound volume); `schedule=` name:stop-time[>map](walking|inside|elsewhere|stopped)[:sit|:lie]@x,y per scheduled character; `pose=` sit|lie|stand#uid while on furniture; `climbing=` on a ladder; `gather=` def:hits/needed, `crops=` seed:stage/stages|ripe@x,y, `activities=` name:kind@x,y (characters at work now), `held=` who:item@R|L|B or who:item@back (what the player and nearby characters hold or wear on the back), `parts=` who:style+style (the pieces their figures show: hair, outfit, headwear; worn items that are *Shown as* a style take the slot), `bag=` used/slots (the player's inventory), `anims=` who:walk|idle|strike|windup|swing|block|… (`walk@se` etc. for a diagonal walker; `>attack_thrust` etc. when the equipment chose a weapon animation), `barks=` who:line (speech bubbles showing), `ambience=` sound:loudness (ambience zones heard, also muted; footsteps are in `sounds=`), `markers=` quest@x,y or quest>map@x,y (quest markers; empty when the option is off), `offers=` quest@name (characters on the map with a quest to offer now: the quest designer's givers), `captions=` [text, <left, right>] (Options › Accessibility › Captions; settings live in `$RUSTPG2D_SETTINGS_DIR/<game-slug>/settings.ron`, e.g. `(text_size: 2, captions: true, high_contrast: true, hold_repeat: true)`), `battle=` off|on:secs[characters in combat] and `music_fade=` gain[>next] (battle stance, battle music; `held=` shows `@hip` for a sheathed weapon, `@hipL` for the left hand's second weapon), `photo=` off|on:zoom:hour[:hidden]@x,y and `photo_last=` (photo mode: `press p`, `press e` takes a picture, `press lbracket`/`rbracket` the hour, `wheel` zooms; set `RUSTPG2D_PHOTOS_DIR=<scratch>` or pictures land in the real Pictures folder), `talk=` NAME@x,y:front|beside|- (what E reaches when nothing is right in front), `moves=` NAME:static|wander|chase@x,y (placed characters with a behaviour of their own: `EntityInstance.behavior`), `clock=` DAY:HH:MM:SS[+OWEDs] (the world's clock to the second; in a fight it stands still and each round's end adds six seconds, `srd::combat::RoundClock`; `+OWEDs` = what the world outside the fight hasn't played out yet: characters not in it, timers, spawners run on that, `Game::round_passed`), `toasts=` ["text@y" …] (the toasts showing, "Achievement unlocked: NAME" first: one stack at the top middle below the shown timers, `Game::toasts_top`), `shot` pictures are opaque (alpha set to 255), `sneak=` on|off:light0..1:sight10=tiles[:stealth=ROLL] (sneaking, the light at the player, how far a 10-tile enemy sees them, the Stealth roll its passive Perception must reach; toggle with `press v` / `pad ls`), `friends=` Name:points (`friend_<name>` variables; journal People page: `press j; wintab people`), `models=` poses/pages/most p/renders r/total/evictions e (3D characters; `RUSTPG2D_MODEL_DEBUG=1` shows the atlas; `model_atlas_mb` in project.ron sets its size), `parallax=` NbehindMabove (layers drawn), `ground=` material/count (the painted ground under the feet), `lang=` the current language code (start with `--lang CODE`; the project must offer it), `fonts=` role:font|builtin and `missing_glyphs=` (characters no font had), `music_loop=` whole|stretched|plain|- (gapless music), `sounds=` the last six sound effects started (also when muted), `props=` def:state@x,y (props not in their first state), `day=`; `hooks=` hook:calls (script hooks run), `plugins=` the loaded plugins (editor status: id:on|off:version), `factions=` playerfaction[faction:standing …]{name=faction[*] …} (`-` without factions; the braces list characters with a faction other than their definition's, `*` = set in play; `foes=` = characters hostile to the player); `aim=heal:<name>` while choosing whom to heal (`-` otherwise); `achievements=` unlocked ids (menu page `achievements`); `companions=` name:hp/max[:down][:defend|:passive][:stay][:fighting]@x,y, `orders=` who:choice while the orders menu (G) is open, `compwin=` name[bag] while a companion window is open (`slot` / `slotdrag` then take `gear`, `bag`, `player`), `click`/`rclick X Y` (tiles), `hover X Y` (the pointer over a tile, no click; `status` prints `marked=` NAME#UID@x,y|tile@x,y|- = what the pointer frames: `Game::reacts`, the one rule E's `front_used` asks too; `-` once it rested 3 s), `rhold X Y SECS` (right button held), `clickenemy`, `talkto NAME` (right-click a named character where it stands), `slot`,
  `slotdrag` (`slotdrag player 1 out` drags a stack out of the window), `shop buy|sell N`, `type`, `close` (the game window's close button: asks to exit, and an E then saves and quits; leave a shop with `press escape`), `settime H` / `settime +H` (H hours later: days pass, props regrow), `seed N` (the SRD dice repeat; `RUSTPG2D_SEED=N`; autoplay starts at seed 1, the web game's `?autoplay=` too), `learn|cast|call ID` (call runs a script function), `console LINE` (a developer console line; the game needs `--dev`, which editor play-tests pass: hot reload + F4 console; `status` starts with `dev=off` or `dev=on console=open|closed reloads=N reload_error=B`), `opt ROW prev|next|row` (Options page arrows), `hud window|map` (the character window button / map), `wintab character|sheet|spells` (click a tab of the open character window, or `graphics|sound|gameplay|accessibility` of Options (`menu=options:TAB`); keys `c`, `i`, `k`, `l`, `tab` too), `press h` (hide / show the HUD; status prints `ui_hidden=`; `menu=` the open menu page, e.g. `defeated` after a death, and `autosave=` none / pending / saved; `cutscene=` the playing cut-scene; start with `--cutscene FN` to preview one without the map's Map enter triggers), `minigame bite` (press E when a fish bites; `status` prints `minigame=`; locks are DEX checks), `waitturn [SECS]` (until the hero's turn in a fight; `turn menu` / `turn pick K` answer the Kill / Knock out window; `status` prints `knocked_out=`), `rolls=` the last six SRD rolls (`persuasion:16/12:ok`, `2d6:7`), `abilities=` / `prof=` / `profs=` (the hero's scores, proficiency bonus, proficiencies), `statblocks=` name:template:hp/ac (characters within 8 tiles with an SRD stat block), `effects=` / `npc_effects=` conditions (`poisoned:11.2`, `exhaustion2`), `rest=` closed|short:left/level (R on the sheet opens the short rest), `craft K` (Make button of recipe row K in the open crafting window; `status` prints `crafting=`), `mapbtn close|zoomin|zoomout|center`, `drag X1 Y1 X2 Y2` / `wheel DY` (screen pixels), `status`,
  `spawners`, `shot`, `quit`. `status` prints player, creator, quests, shop, map, tile, hp,
  vars, inventory, flags; it starts with `dev=…` and `fps= frame_ms=avg/worst update_ms= draw_ms=
  astar=searches/nodes` (since the previous `status`; `RUSTPG2D_PERF=1` logs a `[perf]` line per second, with the systems' times). Load a crafted save with `press f9` from `<project>/saves/quick.ron`
  (a minimal `WorldState` RON) to start in a specific situation; loading never fires *Map enter*
  triggers, so a crafted save starts quietly.
- **Editor:** `RUSTPG2D_STUDIO_SCRIPT="wait 2; map.open village; status; shot /path/b.png; quit" target/debug/rustpg2d-editor <project>`
  with the scratch folders above; the script's words (real clicks, typing and keys in the window,
  the map view by tiles, each page's and workshop's words) and the status lines they print are in
  *The editor* at the top of this file, and in `run_script` (`crates/studio/src/main.rs`); a line
  that is no script word is a command of the editor (`crates/editor-core/src/commands.rs`). Find a
  control's place in a screenshot (crop it with PIL when small). Its agent server: `agents start
  PORT` in the window, `--headless [PROJECT] --mcp PORT` without one; drive it with
  `crates/studio/examples/mcp_smoke.rs` (`mcp_build.rs` builds a game; both share the client
  helpers of `examples/common/mod.rs`) or a small Streamable-HTTP client (POST JSON-RPC with
  `Accept: application/json, text/event-stream`, `initialize` returns `Mcp-Session-Id`,
  `tools/call`; `play_test` opens a game window).
- **Editor UI tests** (part of `cargo test`): `egui_kittest` in a `#[cfg(test)] mod ui_tests` at
  the end of each UI file of `crates/studio/src` (`form.rs` for forms, `sheet.rs`, `pluginspage.rs`,
  `librarypage.rs`…): the harness draws a page's `show` over a `Workspace::new(dir, Gpu::No)` (no
  graphics device: what needs loaded models or textures is tested in the window) and clicks and
  types through egui's AccessKit tree (`get_by_label`, `query_all_by_label`, `type_text`); every
  control has a name (`labelled_by`, or `widget_info` as `Named` in `pluginspage.rs` does), and
  `pick::answer_next` answers a file dialog. Add a test there for new UI behaviour.
- **Packages a game is exported as** (the Publishing page: `publish appimage|flatpak on`, `publish
  out <scratch>`, `publish go`): the AppImage runs directly, a Flatpak goes into
  `FLATPAK_USER_DIR=<scratch>` with `flatpak install --user --no-deps --bundle` and `flatpak run
  --user --runtime=org.freedesktop.Sdk//25.08 …`; remove the `~/.var/app/<id>` folder a test run
  creates; older distros: the AppImage in `debian:bookworm-slim` via docker with the X11 socket,
  `--ipc=host`, `LIBGL_ALWAYS_SOFTWARE=1`, `--appimage-extract-and-run`.
- **Web game:** `rustup target add wasm32-unknown-unknown`, `cargo build --release --target
  wasm32-unknown-unknown -p rustpg2d-game`, then `cargo xtask-web` (wasm-bindgen's step: writes
  `target/web/rustpg2d-game.wasm` + `.js`), export with the Publishing page (`publish web on; publish go`; without an editor: `cargo run
  -p rustpg2d-engine --example export_web -- PROJECT OUT`), serve the folder with
  `python3 -m http.server PORT --bind 127.0.0.1` (background) and open it headless with a
  scratch profile: `brave --headless=new --user-data-dir=<scratch> --use-angle=swiftshader
  --enable-unsafe-swiftshader --enable-logging=stderr --v=0 "http://127.0.0.1:PORT/index.html?autoplay=<url-encoded script>"`
  (or Firefox: `firefox --headless --no-remote --profile <scratch>` with `user.js`
  `devtools.console.stdout.content=true`). `status` lines and `shot NAME` (`[shot] NAME
  data:image/png;base64,…`) come out in the browser console; decode the base64 into a PNG.
  A second run with the same profile tests what was saved (`localStorage`).
- **Windows builds:** cross-compile in a throwaway container (`rust:1-bookworm` +
  `gcc-mingw-w64-x86-64` + `rustup target add x86_64-pc-windows-gnu`; scratch `CARGO_HOME` /
  `CARGO_TARGET_DIR`, `--user $(id -u)`), never on the host. Run the exes with Wine and a scratch
  `WINEPREFIX`; on this machine Wine's EGL fails on the NVIDIA GPU, so use `env -u WAYLAND_DISPLAY
  __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json LIBGL_ALWAYS_SOFTWARE=1`.
  Paths for the game under Wine: `Z:/…` (shots, project folders).
- **macOS:** the universal runner and editor can only be built on a Mac (README, *Building on macOS*);
  the Linux editor finds the runner as `target/release/rustpg2d-game-macos`, `cargo xtask-dist`
  the pair in `target/macos/` (then sign `dist/macos/R(ust)PG2D.app` on the Mac with
  `codesign --force --deep --sign -`, as CI does). When the user provides a test Mac
  over SSH (see memory), sync the tree with `rsync` (without `target`, `.git`,
  `example_project/saves`), build there, copy the runner back, export with the Publishing page (`publish macos on; publish go`), copy
  the zip over, unpack with `ditto -xk`, check `codesign --verify --deep --strict` and run
  `<Name>.app/Contents/MacOS/<slug>` with `RUSTPG2D_AUTOPLAY` (the window shows on the Mac's
  screen; macOS has no `timeout`: `perl -e 'alarm 60; exec {$ARGV[0]} @ARGV' EXE`, the block
  form, or a path with spaces is split). Stop apps you `open`ed with `pkill -f`. The editor runs
  there the same way (`RUSTPG2D_STUDIO_SCRIPT`, scratch `HOME` / config / library); a scripted run
  never opens a file dialog (`pickanswer PATH` answers the next *Browse…*), but one opened by hand
  is modal on macOS. The test Mac's display is 1080p (no Retina).
- **Windows editor:** like the game (cross-build `-p rustpg2d-editor -p rustpg2d-game`, Wine);
  put `rustpg2d-game-linux`, `rustpg2d-game-macos` and the wasm next to the exes for exports.
  Wine ignores `USERPROFILE` (the example copy lands in the scratch prefix's user folder).
- 3D models without a project: `cargo run -p rustpg2d-engine --example model_sheet -- OUT.png
  MODEL.glb [--clips F.glb] [--shared F.glb] [--stand UNITS] [--part PIECE.glb]… [--template T.glb [--turn DEG]] [--height PX] [--anims walk,idle] [--clip ANIM=CLIP]`
  renders the animations in all four facings as the game draws them (a contact sheet; `--clip` maps
  another animation name to a clip, e.g. a weapon animation).
- Look at screenshots with the Read tool; crop with PIL when details matter. Lighting:
  `RUSTPG2D_LIGHTMAP_DEBUG=1` draws the raw light map instead of multiplying it.
- Dialog text types out over time: wait ~2.5 s before reading a screenshot, and the first `E`
  only completes the text, the second closes it.

## Pitfalls seen before

- Collision and planning read the per-frame occupancy grid (`runtime/occupancy.rs`, rebuilt at
  the start of `update` and when a map is entered): code that pushes an entity or sets
  `body.pos` directly by more than a tile (spawns, teleports, standing up) calls `occupy(i)`;
  steps through `try_move` need nothing.
- Pixel ↔ tile maths goes through `grid.rs` (`feet_tile`, `feet_spot`, `snap_feet`,
  `tiles_of_rect`, `line_tiles`); don't write `/ ts` with a home-made offset.
- In the script API table (`engine/src/script_api.rs`) `Arg::Line` marks a line players read
  (collected for translation, shown translated); `Arg::Text` is any other string (zone, order,
  mood names). Picking the wrong one puts zone names into translation templates or hides dialogs
  from them.

- The editor shares loaded models, item models and sheet pictures with its Play tab (`render::shared`, keyed by file stamps): code that
  writes or deletes a project file the game loads calls `rustpg2d_engine::render::shared::forget(&path)` after the write.
- Only the main thread makes textures (gfx's context is a thread-local there; elsewhere `get_context` panics): work on a
  thread (`render::loading`) makes `Image`s and other CPU data and hands them over; code in `render/model.rs` asks for a model
  through `Models::get` / `item`, never the `loaded` / `items` maps directly (in the game a model may not have arrived yet).
- egui refuses textures wider or taller than 2048 px (the pixel editor refuses larger pictures:
  `pixels::MAX_SIDE`; the Generate art page shrinks its previews): keep generated sheets under that, e.g. `items.png` is full at 61
  icons; new icons go on their own sheet (`food.png`).
- The project was called **rust2d** until 0.5.0 (technical name now `rustpg2d`; the local checkout
  may still be `~/Projects/rust2d`). The user's old folders under that name
  (`~/.config/rust2d`, `~/.local/share/rust2d`, `~/rust2d/releases`) are their data: never
  delete or rename them; nothing reads them any more. Test runs still set
  `RUSTPG2D_SETTINGS_DIR`, `RUSTPG2D_LIBRARY`, `RUSTPG2D_EDITOR_CONFIG` (and `HOME` for the
  example copy), or they read and write the user's real settings and library.
- `rustpg2d_engine::paths::under_test()`: a cargo test binary (an executable in a `deps` folder)
  gets a home of its own under the temp folder (`rustpg2d-under-test-<pid>`) and ignores `HOME`,
  the XDG variables, `APPDATA` and the like, so tests of any crate never reach the real per-user
  folders (the `RUSTPG2D_*` variables a test sets still count). Scripted runs of the built
  binaries (`RUSTPG2D_STUDIO_SCRIPT`, `RUSTPG2D_AUTOPLAY`, `--headless`) are not test binaries:
  they still need the scratch variables.
- egui's `dnd_release_payload::<T>()` takes the dragged payload whatever its type and eats a drop
  meant for another zone: a drop zone takes its payload with `crate::dragref::released::<T>(resp,
  accept)` (only of its type, only when `accept` says yes), never `dnd_release_payload`; drops let
  go over another window arrive through it too.
- A game binary older than the engine can't read new map data (`Unexpected variant …`);
  the editor's `play_test` warns and the Play tab's *Own window* refuses when `rustpg2d-game --engine-build`
  differs (`export::runner_check`), and *Export game* refuses a
  runner whose `ENGINE_BUILD_TAG` (in the binary's bytes, `release::runner_build`) differs. Rebuild
  the workspace, and the web runner (`cargo build --release --target wasm32-unknown-unknown -p
  rustpg2d-game`) before web exports.
- `example_project/saves/` may contain the user's saves — never delete, overwrite or
  commit it (it is git-ignored).
- Libraries take nothing by themselves: a new one is filled once by installing the starter pack
  (`editor-core/src/starter.rs` `open_library`, listed as *came with the editor*); a library filled
  before 0.36 (it has a `starter.stamp`, no record) is recorded as having it, its assets untouched
  (`packs::record_starter`); the starter's own folder, opened as the library in repository mode,
  is left alone. Newer starter assets arrive only as the pack's update, which the creator looks at
  first (the Library tab, asset by asset: `packs.rs` `update_in` / `update_pack`; the editor says
  once that it has a newer one: `starter_news`, `packs.ron`'s `told`). The update needs
  `assets/starter_history.ron` to know every shipped
  version: after changing the starter library run `cargo run -p rustpg2d-editor-core --example
  starter_history` (the test `starter_history_covers_the_starter` in `editor-core/src/starter.rs` fails until then;
  the starter library's own consistency is `starter_library_is_consistent` in `crates/editor-core/tests/content.rs`).
- `gfx`'s `Image::export_png` flips vertically (as macroquad's did: right for `get_screen_data`, whose rows come bottom first).
- Characters are 3D models (figures were removed in 0.18; their sheets load as plain sprites). Colour
  features match exact colours of a model's 32-colour texture: `model_info` tells where each colour
  sits on the model (0 = feet, 1 = top) to keep the hair's browns apart from the boots'. Meshy files
  are big: models are compacted on import (`model::compact`, through `editor-core/src/models.rs`). The
  editor doesn't carry the starter library: a dev build reads `assets/starter_library`
  directly; to test what users get, write the pack (`cargo run -p xtask --features dist --
  starter-pack <scratch>`) and run with `RUSTPG2D_STARTER_PACK=<file>`, or `=installed` (only the
  pack installed in `<library>/../starter/`); `packs starter` shows the starter library this editor
  has as a pack (the Library tab's *Take the one this editor has*), *Download it* fetches the
  release's (`RUSTPG2D_STARTER_URL=http://127.0.0.1:PORT/<dir with SHA256SUMS and the pack>` for
  a test). Raise `packs::FORMAT` when the pack format itself changes (readers refuse a newer one);
  `starter_pack::FORMAT` is 0.35's starter file's and stays (a 0.35 editor refuses the new pack
  plainly).
- Interaction: E checks the tile in front of the player (also across a counter / solid
  tile for NPCs); right-click walks there first. Place test players accordingly.
