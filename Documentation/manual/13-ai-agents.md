# 13. AI agents

The editor has a built-in **AI agent server**. It lets an AI assistant such as Claude Code, Cursor or
Claude Desktop work in your open project: read and draw maps, place characters, write triggers,
quests and scripts, create art and sounds, translate, and play-test the result. You keep the editor
open and watch; every change appears at once and is one undo step (Ctrl+Z).

## Starting the server and connecting

The **AI agents** page (under *Game* in the Project browser; *Agent › Start the agent server* does the
same): **Start** listens on `http://127.0.0.1:7743/mcp` (Streamable HTTP; the *Port* is adjustable,
*Start it with the editor* remembers the choice in the editor's settings). The page shows ready-made
set-ups for the agents' programs, each with *Copy the set-up*, and a first thing to ask (*Copy*):

| Client | Configuration |
|---|---|
| Claude Code | `claude mcp add --transport http rustpg http://127.0.0.1:7743/mcp` |
| Cursor, VS Code | `.cursor/mcp.json` / `.vscode/mcp.json`: `{"mcpServers": {"rustpg": {"url": "http://127.0.0.1:7743/mcp"}}}` |
| Claude Desktop, other stdio-only clients | `{"mcpServers": {"rustpg": {"command": "npx", "args": ["-y", "mcp-remote", "http://127.0.0.1:7743/mcp"]}}}` (needs Node.js) |

The page also lists every call the agents made (tool, time, ok / error, the parameters). The server
keeps running when another project is opened in the window. Without a window (a server, a
container): `rustpg-editor --headless PROJECT --mcp PORT`; without `PROJECT` (`rustpg-editor
--headless --mcp PORT`) it starts with no project open and an agent makes one with
`create_project`. A `PROJECT` that can't be opened (nothing there, or made by a version this one no
longer reads) is said, the server doesn't start and the exit code is 1, as when the port is taken; an
editor that ran until `--seconds N` was over ends with 0. Editor script words for tests: `agents
start [PORT]`, `agents stop`, `agents autostart on|off`, `agents copy claude|cursor|desktop|ask`;
`agents` prints `off` or the address and the number of calls.

**Security.** The server binds to the loopback address only and has no authentication:
anything on the same computer that can reach the port can edit the open project. Stop the
server when you don't use it; don't forward the port.

## Asking

Then ask in plain words, for example: "Add a fisherman to the village who sells trout in the morning
and fishes at the pond in the afternoon", or "Build a small cave map behind the waterfall with three
bats and a chest".

## Conventions the tools share

- **Coordinates are tiles**: origin top-left, x to the right, y down. Rectangles are `x, y, w, h`.
  An entity's position is the tile its feet stand on (`tile_x` / `tile_y` in its JSON; the engine
  keeps pixels in `x` / `y`). Tiles are 32 px.
- **`map`** may be omitted in map tools: then the map open in the editor is meant. Naming another
  map saves the open one and opens the named one (the editor follows the agent).
- **The ground** is painted in 8 px cells (four per tile side) with materials; **decorations**
  (trees, rocks, walls) stand at pixel positions, given in tiles with fractions (`[3.5, 4]` = the
  middle of tile 3's bottom edge… of row 3).
- **Ids** are strict. An unknown id is an error that lists known ids containing the text.
- **JSON shapes** are serde's form of the engine's types: externally tagged enums
  (`"Spawn"`, `{"Portal": {"target_map": "village", "target_spawn": "start"}}`,
  `{"Dialog": {"speaker": "Elder", "text": "Hello, {player}."}}`). What `get_def`,
  `get_object` and `events_reference` return is valid input for `upsert_def`, `update_*` and the
  trigger tools. Patches are JSON merge patches (RFC 7396): fields replace, `null` removes, nested
  objects merge, arrays replace.
- **Writes** validate first (ids, files, trigger events allowed for the owner), then apply, save
  the project, refresh the editor's suggestions and return what changed plus the project check's
  warnings. Each write is one undo step; `undo` / `redo` then `save` are tools too.
- **Unknown fields are named** (since 0.45): a field nobody reads in what `upsert_def`, `edit_world_map`,
  `place_entity`, `update_entity`, `add_zone`, `update_zone`, `set_triggers`, `add_trigger`, `set_map_settings`
  or `set_project_config` is given is left out, and the reply says so with the name that may be meant:
  *Warning: unknown field `max_stak` (did you mean `max_stack`?): nothing reads it, so it was left out*. The rest is
  written. `problems` lists the ones standing in the project's files.
- **Replies are bounded**: grids at most 80x50 tiles per call (ask for regions), listings paged by
  200 rows (`offset`), text cut at 48 k characters, images at most 1280 px and 6 per play-test.
- Writes are refused while the editor waits for the person to answer its *Unsaved changes*
  question, and the tools that read or change the project need one open (without one, the
  editor's home screen, `create_project` makes one).
- **A new project**: `create_project` makes one while no project is open (the editor's home
  screen, or `--headless` started without one) and opens it. Without the basics (`basics: false`)
  it has one map, `start`, with a spawn zone `start`: make it the first map with `rename` (kind
  `map`), `resize_map` and `fill_ground`, or make others and `delete_map` it once another is the
  start map. `crates/studio/examples/mcp_build.rs` in the source builds a whole small game that
  way, from `create_project` on, with the tools alone, and plays it through.

## Tools

### Project and session
| Tool | Does |
|---|---|
| `create_project {path, name, basics, map, creator, sex}` | Only while no project is open: a new project at `path` (absolute; a project file ending in `.rpgproject`, or a new or empty folder when the editor keeps projects as folders), set up as the home screen's *A new game*: with the basics from the asset library (ground, a hero who is the player's character, a few props and items, grass) unless `basics` is `false`, the first map `map` = `[w, h]` tiles (40 x 30), the character creator (`creator`), the hero's sex (`ask`, `male`, `female`). Opened at once (the window shows it). Refused when `path` exists and isn't empty; nothing is written outside it but the editor's own working copy of a project file. |
| `project_info` | Name, start map / spawn, player, languages, every map with size and spawns, definition counts, scripts, the editor's state, the project check. Start here. |
| `editor_state` | Open map, selection, unsaved changes, undo / redo, open script, last status message, server state. |
| `save` | Saves the open map, definitions and pixel art (writes already save). |
| `undo {steps}` / `redo {steps}` | Steps on the open map (then unsaved: call `save`). |
| `set_project_config {patch}` | project.ron: `name`, `start_map`, `start_spawn`, `player`, `language`, `languages`, `day_minutes`, `start_hour`, `inventory_size`, `creation`, `sfx`, `battle_music`, `skills`, `progression`, `dialog_portraits`, `hooks` (script hooks: `[{hook, function, priority}]`), `plugins` (`[{id, enabled, parameters}]`, the plugins' folders are made in the editor's Plugins window), `srd` (`true`: the game uses SRD 5.2.1 content, such as the library's races and stat blocks, and its credits carry the attribution; the project check asks for it), … (`tile_size` can't change). |

### Reading maps
| Tool | Does |
|---|---|
| `list_maps` | Size, materials, decoration / entity / zone counts, spawns and where each map leads. |
| `get_map {map, x, y, w, h, collision, ground, objects, triggers, decor_kind, decor_from}` | A region as text: the collision grid with column / row rulers (`#` blocked by the ground or decorations, `.` free, `S` / `W` overrides), then, where thin walls stand (since 0.41), their cut edges: `cut edges (…):` and a line a row, `row 5: S 2-6 9; E 4` (the tiles whose south side, `S`, or east side, `E`, a thin wall stands on: the tile is free, `.` in the grid, as the game walks it, the step across that side is blocked; a north or west side is the neighbour's south or east), the painted ground (the material in each tile's middle, `a=grass, b=dirt`; `.` none), the decorations (a count per prop and layer, then each one `D prop @x,y`, 200 a call in rows from the top: `decor_from N` lists from the N-th on, the reply says where the next page starts; `decor_kind "pine"` only those whose prop id contains it) and the objects there (`E uid kind def "name" @x,y …`, `Z uid "name" kind @x,y wxh`). Whole map when it fits 80x50; with `collision: false, ground: false` (no grids) a region or a whole map of any size. `triggers: true` adds the map's own triggers as JSON (what `set_triggers` with owner `{"map":true}` replaces). |
| `get_object {map, uid}` | An entity or zone as JSON. |
| `view_image {kind, id, grid}` | The PNG of a texture (`texture`, with cell borders drawn in; small images are shown enlarged) or a material's texture (`material`); with `item`, `spell`, `achievement`, `character` (its portrait) or `vehicle` the definition's icon file, four times its size. |
| `edit_frames {texture, op, frame, row, to_row, dx, dy, from, to, scope}` | Frame operations on a texture's image: `copy_row` / `clear_row`, `duplicate` (a frame into the next column), `nudge` (move a frame's pixels), `replace_color` (`from` → `to` in a `frame`, `row` or the whole `texture`). Writes the PNG and reloads the art. |
| `import_model {path, clips_for}` | Imports a rigged 3D character model (`.glb` from Meshy, Blender, Mixamo…) into `models/` as a new model, its clips matched to the animations by name; with `clips_for`, adds the file's clips to that model. Characters then use it with `upsert_def` `appearance: {model}`. Saves. |
| `model_info {model, bones}` | A 3D model: triangles, bones, hands, its clips with their lengths, the clip each animation plays, its rig template, whether it glows (its emissive texture), and its texture's colours (the shades for colour features: `upsert_def` model `features`, each `{name, shades, colors, default}`), the clips made for it and the one being made with its keys, and of a piece how it is moved, turned and sized on its bone (since 0.47), of a figure its build: the bones made wider or deeper (since 0.47; `upsert_def` model `bone_scales`), and of a model the figure kit made what was changed by hand on it: clips, pieces moved, proportions (since 0.47). `bones: true` lists every bone (since 0.47): its parent, its place at rest and where its own X, Y and Z point, which is what `clip_key` turns about, with `can reach` for those `reach` can put in a place. With `clip` or `at` too, each bone's numbers at the moment `at` (seconds, left out = 0) of that clip (left out = the one being made): `turn [x, y, z]`, `move [x, y, z]` for the hips and any bone moved from its rest place, and `reach [x, y, z]` for an end of a limb, the same numbers `clip_key` takes, `*` where the bone has a key. |
| `model_sheet {model, anims, facings, moments, parts, worn, weapon, offhand, back, colors, zoom, clip, at, views}` | A picture of a 3D model as the game draws it: a contact sheet with a row per animation (default `idle`, `walk`, `attack`) and `moments` moments of it per facing. `parts` (slot → a piece's id or style, `-` = none) changes what the figure wears, `worn` lists items whose *Shown as* style shows, `weapon` / `offhand` are held, `back` is a backpack, `colors` sets colour features (`RRGGBB`). A piece is shown on the first figure it fits; on another one: `model` that figure, `parts` the piece. A piece that doesn't sit right is moved on its bone with `upsert_def` of the model (since 0.47): `part: {fitted: [{bone: "Head", offset: [x, y, z], turn: [x, y, z], scale}]}`, offsets along the bone's axes in parts of the figure's height, turns in degrees; with `body: ID` for that figure alone ([A piece that doesn't sit right](06-characters.md#a-piece-that-doesnt-sit-right)). Look at it after building or changing a model. With `clip` (since 0.47) it shows one clip by its name instead, also one being made and not saved: `at` are moments in seconds (a column each, at most 8), `views` the sides it is seen from as `[yaw, elevation]` in degrees (a row each, at most 4; `[0, 0]` = from the front, `[90, 0]` = its front to the right, `[0, 90]` = from above), with what `weapon`, `offhand`, `back` and `worn` give it where the game has it. |
| `clip_edit {model, op, name, from, length, fps, plays}` | Makes an animation clip for a model with a skeleton of its own (since 0.47; [Making an animation](06-characters.md#making-an-animation)). `op`: `new` (a clip `name` that starts from the standing pose), `copy` (clip `from` as `name`), `open` (one made before), `save` (into `models/<file>_made.glb` beside the model; every other model drawn from the same file has the clip too), `discard`, `delete`, `mirror` (left and right changed over in the whole clip), `undo` / `redo` (its last change); without `op` only `length` (seconds), `fps` and `plays` (the animations that play it from now on, as it was made: not turned to the front; it must be saved) are set. Until it is saved a clip is only in the editor, one a model; the answer lists its keys. |
| `clip_key {model, at, op, bones, whole, names, from_clip, from_at, to}` | Keys of that clip at the moment `at` (seconds), one step of its undo a call. `set` (the default): `bones` = `[{bone, turn: [x, y, z], move: [x, y, z], reach: [x, y, z]}]`, degrees round the bone's own axes from its rest, `move` = its place from its rest place (parts of the model's height): mostly for the hips, any other bone leaves its joint. `reach` puts a hand, a foot or a paw in a place (parts of the model's height from the floor between its feet: x to its left, y up, z to the front): the two bones above it turn for it and are keyed too; out of reach, the answer says where it ended. `turn_by`, `move_by` and `reach_by` in place of them go on from how the bone is at `at`: so many degrees more round its own axes as they lie there, so far on from its place. `whole: true` keys nothing at `at`: the difference the pose makes there is given to every key those bones have (a clip carried over has one in every frame), their number stays. `paste` / `paste_mirrored`: the whole pose of `from_clip` (left out = this clip) at `from_at`, mirrored = left and right changed over. `remove`: the keys of `names` (left out = every bone's) there; `move`: those keys to the moment `to`. |
| `carry_clips {model, from, from_library, from_file, bones, guess, clips, replace}` | Carries clips of the model `from` over to `model`, whose skeleton may have other bones (since 0.47; [Carrying clips from another model](06-characters.md#carrying-clips-from-another-model)). In place of `from` (exactly one of the three) `from_library` names a model of the asset library and `from_file` a `.glb` on the disk with a skeleton and clips, with or without a mesh; neither is taken into the project. Without `clips` no clip is written: the answer is which bone goes by which (guessed by names and by shape, each with how it was found), the bones without a partner, and the source's clips. `bones` = `{bone of model: bone of the source, or null}` sets pairs by hand, kept in the project while they differ from the guess; `guess: true` lets go of them first. `clips` = `[{clip, name, plays}]` are written into `model`'s made clips (`clip_edit` `open` edits them), each played by the animation `plays`; a name taken gets a number, or with `replace` the made clip of that name is replaced. Models drawn from one file share its made clips: one that is there already, carried the same way, is only mapped, not written twice, and every model of that file lists it; the answer says what was written and what was there. Look at the result with `model_sheet` `clip`. One undo step. |
| `model_check {model}` | Checks a 3D model: its vertices and triangles against what the engine draws in one piece, its colours and colour features, its bones, hands and animations, its finest detail against a pixel of the drawn figure, and for a piece the bones the figures it fits lack. Lines starting with `!` are problems. A model that is no figure (a chest, a tree) is asked for no hands and no animations. For a figure's model `still lacks:` follows (since 0.47): the animations this project asks of it that have no clip, each with who asks, a clip that would fit and what the game does meanwhile; those it has; the bones held items hang on ([What a model still lacks](06-characters.md#what-a-model-still-lacks)). |
| `kit_build {ids}` | Builds models of the **figure kit** (the scripted figures of the starter library, sculpted in voxels and smoothed: bodies, outfits, hair, beards, headwear, cloaks, wings, and the creatures with their rig fits; none named = all) with the kit's `build.py` and puts them into the project: the files under `models/`, the figures' and pieces' definitions, and for the kit's item models (weapons, shields, tools, backpacks, and every other item by family: potions, food, coins, armour folded…) how the items that use them are held. Needs the kit's sources (`scripts/art/kit`: the editor started in the R(ust)PG repository, or `RUSTPG_KIT=<folder>`), `python3` with numpy and Blender (the smoothing of the figures: about eight seconds a model, so name the ids you changed). The build runs beside the editor, which goes on meanwhile, for at most an hour (`RUSTPG_KIT_TIMEOUT` seconds in the editor's environment); the call answers when the files are in the project. Saves. |
| `fit_rig {model, template, turn, joints}` | Animates an unrigged model (an animal, a monster) with a rig template (`rig_quadruped`, `rig_dragon`, `rig_bird`, `rig_flyer`, `rig_blob`, `rig_floating` or any rigged model; `-` removes it): its skeleton is stretched over the model and its walk, idle, attack and hurt play. `turn` (degrees) makes the model face the front first; `joints` (`[{joint, offset}]`, offsets in parts of the height, x right, y up, z front) moves single joints. Returns the fitted joints. Saves. |
| `share_model_clips {model, from, anims, replace}` | Lets a rigged model play another rigged model's animations (same bone names, e.g. two Meshy figures): the clip files they come from become its shared clips, fitted to its bones when it loads, mapped with the same clips and hit points. `anims` = the names to copy (e.g. the weapon animations `attack_2h`, `block_shield`; omitted: every animation from the source's clip files); animations the model has keep their clips unless `replace`. Saves. |
| `compact_models {files}` | Makes the project's 3D model files smaller without changing how anything looks: animation keys that the keys round them give again are left out and rotations are kept as 16-bit numbers, and a texture several model files carry alike goes into one picture under `models/textures/` that their models share (the model's `texture`). `files` (project paths, `models/x.glb`) limits it to those model files: only they are stored tightly and share a texture among themselves, nothing else of the project is changed; omitted, every model file is. Rewrites the files at once (undo doesn't bring them back) and saves; says how many kilobytes it saved. The figure kit's `apply.py` runs it after a build, on the kit's files. |
| `texture_colors {texture}` | The exact colours of a texture's image, most used first, with pixel counts (for `edit_frames` `replace_color`). |
| `screenshot_map {map, x, y, w, h, zoom, grid, collision, zones}` | A PNG of the region as the editor draws it. |
| `screenshot_editor` | A PNG of the whole editor window. |

### Writing maps (one undo step each)
| Tool | Does |
|---|---|
| `create_map {name, width, height, fill}` | A new map, its ground filled with the material `fill` (optional), saved and opened. |
| `paint_ground {map, material, circles, lines, polygons, rects, ellipses, rings, smooth}` | The painted ground ([Maps › Painted ground](03-maps.md#painted-ground)) with a material (`""` erases): `circles` = `[x, y, radius]`, `lines` = `{points: [[x, y], …], width}` (roads, streams), `polygons` = `[[x, y], …]` filled, `rects` = `[x, y, w, h]` (floors, carpets), `ellipses` = `[x, y, half width, half height]` filled (a round lake, an oval clearing), `rings` = `[x, y, half width, half height, width]` (a band along an ellipse's edge: a path or a shore round a pond), then `smooth` = `[x, y, radius]`: the painted edges there rounded, whatever their material (since 0.38); all in tiles, fractions allowed. One undo step. The commands `map.circle`, `map.ellipse` and `map.smooth` do the same one shape at a time. |
| `fill_ground {map, material, x, y}` | Fills the connected area of the same material (or of no ground) at a point. |
| `place_objects {map, prop, points, line, layer, flip, angle, along, step, turn, things}` | Decorations ([Maps › Decorations](03-maps.md#scenery)): a prop as a picture at feet `points` (`[x, y]` in tiles), and / or a `line` `[x1, y1, x2, y2]` of it on its grid; `layer` `Flat` \| `Sorted` (default) \| `Above`; `angle` in degrees (since 0.42: any angle for a prop that turns freely, quarter turns for one that keeps the grid). Since 0.43 `along` `[[x, y], …]` (tiles, two points or more; more make corners) places it [along a line](03-maps.md#along-a-line) instead: each piece turned so its long side follows the line and `turn` degrees more, spread evenly at most `step` tiles apart (default: the piece's own length, the long side of its hitbox), as scenery or, with `things: true`, as placed things (default: as the Place tool chooses); a prop that keeps quarter turns (fences, hedges) is held to rows and columns, each part of a slanted line along the row or the column it follows most (the answer says *held to rows and columns*); at most 500 pieces (the command `map.along`). A window that hangs on walls goes onto the wall piece at its point (on the piece's tile or the floor tile in front of it), turned to its face (since 0.36.2); without a piece there, onto a house's south or east wall at that place along it (torches, shop signs). One undo step. |
| `scatter {map, set, circles, seed}` | A scatter set's props at random inside `circles` (`[x, y, radius]` in tiles), keeping their spacing (forests, flowers, rocks). |
| `erase_objects {map, circles, prop}` | Removes the decorations inside `circles` (all, or one prop's). |
| `set_collision {map, cells, rect, value}` | `solid`, `walkable` or back to `auto`. |
| `clear_region {map, x, y, w, h}` | Removes the ground, the decorations and entities and the overrides in a rectangle. |
| `resize_map {map, width, height}` | Keeps the top-left area. |
| `delete_map {map, force}` | Deletes a whole map: its file goes, a copy is kept in the project's `editor/backup/`, and the editor's *Undo* (Ctrl+Z) brings it back (the `undo` tool takes back steps on the open map only). Never the start map; one that other maps' transitions, definitions, scripts or the settings name is refused with the list of those places unless `force` (they then lead nowhere: the project check lists them). |
| `place_entity {map, kind, def, x, y, feet, angle, name, facing, state, count, patch}` | A prop, character or item pickup; returns its uid and JSON. `feet` `[x, y]` in tiles with fractions (since 0.42) puts its feet exactly there instead of on tile `x`, `y` (`[30.25, 40.9]`); `angle` turns a prop that turns freely by any number of degrees. Like the editor, a prop an even number of tiles wide stands on the tile edge between `x` and `x + 1` (covering both); its `tile_x` then reads `x + 1`. A prop that hangs on walls (a wall torch) at a tile on or in front of a wall piece's or a house's south or east wall goes onto that wall, turned to its face (`facing` `right` picks the east wall at a corner). |
| `update_entity {map, uid, patch}` | Merge patch (`tile_x` / `tile_y` move it, `x` / `y` put its feet in world pixels, `angle` the degrees beyond its `facing` for a prop that turns freely; `uid` is fixed). |
| `remove_entity {map, uid}` | |
| `add_zone {map, name, kind, x, y, w, h, triggers, loot, round}` | `round: true` makes it the circle or ellipse that fits in its rectangle (since 0.38; `update_zone` with `{"shape": "Round"}` or `"Rectangle"` changes it). `kind`: `"Spawn"`, `"Trigger"`, `{"Portal": {target_map, target_spawn, by_door}}` (`by_door: true`: left by using the door standing in it, not by walking on, since 0.41), `{"Spawner": {character, count, respawn}}` (`respawn`: `"Never"`, `"OnEnter"` or `{"After": {"minutes": 60.0}}`, minutes of the game's clock, not real time; an `Encounter`'s the same), `{"Transition": {target_map, target_zone}}`, `{"FishingSpot": {rod}}`, `{"Drop": {height_ft, target_map, target_spawn}}`, `{"WorldExit": {world, place}}` (since 0.38: opens a world map's travel screen; the world map and its place must exist, or both are `""` on a world map's battle map: its way on, [Gameplay](09-gameplay.md#encounters-and-events-on-the-way)). A taken name gets a suffix. |
| `update_zone {map, uid, patch}` / `remove_zone {map, uid}` | |
| `encounter_difficulty {map, zone, size, level}` | How hard an encounter zone is for a party by the SRD 5.2.1's XP budget (since 0.44): its monsters' XP (the group that party meets: the listed one, or the one a zone with a difficulty picks for it), the budgets Low / Moderate / High for the party and the word (Low, Moderate, High, or Deadly past High), then a `zone=… rating=… budgets=L/M/H group=[…]` line. By default the game's party size and the zone's own `level` (the level it is meant for, else its map's `party_level`, else 1). |
| `scale_encounter {map, zone, aim, size, level, apply}` | Scales an encounter zone to a party (since 0.44): more or fewer of the monsters it lists, at least one of each and never other kinds, the XP total nearest to the budget of `aim` (`Low`, `Moderate`, `High`) without passing it (at most about two monsters a member; a zone with a difficulty at most eight and the aimed difficulty set). Without `apply` it says the new numbers (`proposal=giant-rat:4>8 xp=100>200 rating=moderate`); `apply: true` changes the zone as one step of the history. |
| `link_maps {map, rect, to_map, to_rect, name}` | A pair of transition zones between two maps (the other map is changed where the editor has it open, as a step of its own; one that isn't open is written to disk directly). |
| `set_triggers {map, owner, triggers}` / `add_trigger {map, owner, trigger}` | `owner`: `{"map": true}`, `{"entity": UID}`, `{"zone": UID}` or `{"def": {"kind": "item"\|"prop"\|"character", "id": …}}`. Events must suit the owner (`events_reference`); ids in actions and conditions must exist; functions not defined yet are warnings. |
| `set_map_settings {map, patch}` | `background`, `music`, `battle_music` (`null` = the project's, `""` = none, or a sound), `lighting {mode: Bright\|Outdoor\|Dark\|Indoors, darkness, night_color, fixed_sun}` (`night_color` `"#rrggbb"`: an *Outdoor* map's night, moonlight blue `#1a2147` when left out; `fixed_sun` `true`: the sun of the world drawn in three dimensions stands still), `fog`, `weather {kind: None\|Rain\|Snow\|Fog, intensity}`, `wind {toward, strength}` (compass degrees, 0 north and 90 east; 0 calm, 0.25 a breeze, 1 a storm: since 0.42), `parallax`, `edges {north\|south\|east\|west: {target_map, offset, depth} \| null}`, `party_level` (the level the party is meant to have there, 0 = not said: only the editor reads it, since 0.47), `water_ways [{at: [x, y], way: "Still" \| {Toward: degrees}}]` (a point in a body of water in tiles and how it runs; the command `map.water_way X Y DEGREES\|still\|auto` sets one body's: since 0.42). |
| `place_structure {map, structure, x, y}` | Stamps a structure (ground, decorations, collision, entities). |
| `capture_structure {map, x, y, w, h, id, name, category, ground}` | A new structure from a map region: its painted ground (`ground: false` leaves it out), decorations, collision overrides and entities. |
| `rename {kind, old, new}` | A definition or map and every reference to it, scripts included. |

### Definitions
| Tool | Does |
|---|---|
| `list_defs {kind, filter, offset}` | `textures`, `items`, `props`, `characters`, `sounds`, `quests`, `structures`, `spells`, `recipes`, `backgrounds`, `classes` (hit die, subclasses, features by level), `achievements`, `races`, `models`, `materials`, `scatter`, `fonts`, `skins` (UI skins: their pictures and colours; `def_template skins` explains the fields, `set_project_config {skin}` picks the game's), `common_events` (named action lists: *Call common event*, parallel / autorun while a flag is set), `cutscenes` (timelines: tracks of timed cues, each an action that waits or runs alongside; `def_template cutscenes` explains them), `animations` (cels, particle emitters, flashes and sounds at moments; `def_template animations` explains them and where they play), `world_maps` (since 0.38: a picture with places and the routes between them; `def_template world_maps` explains them), `vehicles` (since 0.38: mounts and vehicles for journeys on world maps, their kind, speed, price, picture, own encounters and upkeep; `def_template vehicles` explains them and passage), `feats` (since 0.42: the SRD 5.2.1's talents with their category, prerequisite, ability score increase and effects; `def_template feats` explains them and where they are taken), `gods` (since 0.42: a project's own gods, not library assets: name, title, alignment, domains, pantheon, holy symbol `icons/gods/ID.png`; `def_template gods` explains them, the creator's god step and the condition and action for them): id and key facts per line. |
| `get_def {kind, id}` | JSON. |
| `def_template {kind, id}` | A complete new definition to fill in, with each field described from the editor's field schema (its label, what it holds with its unit, the ids it names, its default) and notes on how they work together. |
| `fields {of, pointer, depth}` | The fields of a kind of definition (`items`, `props`…), of a placed `entity`, a `zone`, a map's `map_settings`, a `trigger` or the game's `settings`, from the editor's field schema, as its forms show them: a line each with the label, what it holds (unit, range, the ids it names, its choices), what it is for and its default; `pointer` (`/weapon`, `/stats/attacks/0`) lists the fields inside one. The manual's [Field reference](21-field-reference.md) is the same list. |
| `upsert_def {kind, def, merge}` | Create or replace (or merge fields into) a definition; checks referenced ids, image / sound files and the definition's own triggers; materials, textures and sounds reload the editor's pictures. |
| `edit_world_map {world, changes}` | Since 0.38: draws on a world map as its document in the editor does, a change at a time, each one step of the history (the first that fails stops the rest): `{"do": "place_add", x, y, name}`, `place_move {place, x, y}`, `place_remove {place}` (its routes go too), `place_rename {place, new_id}` (refused while a map, a definition or a script names the place), `route_add {from, to, points: [[x, y]…]}` (a second route between the same places is drawn beside the first), `route_remove {route}`, `route_rename {route, new_id}` (passages follow), `point_add {route, x, y, point}` (before point `point`, counted from 1; without it on the nearest stretch), `point_move {route, point, x, y}`, `point_remove {route, point}`, `set {place \| route, pointer, value}` (one field: `"/known"`, `"/time"`, `"/encounters"`…). Picture coordinates: 0, 0 is the picture's top left corner. Says what each change did. |
| `find_usages {kind, id}` | Every place a definition (or a map: kind `map`) is used: placed entities and spawners, map / zone / entity triggers, other definitions, script lines, project settings, each with its map and uid, definition or script line. |
| `delete_def {kind, id, force}` | Refuses while definitions, maps or scripts use it unless `force`; files are kept. |
| `write_asset {path, base64 \| source}` | Writes an image (`.png`) or sound (`.wav`, `.ogg`) under `textures/`, `materials/` (ground textures) or `sounds/`, an icon (`.png`, at most 64 x 64) under `icons/` (`icons/items/ID.png`, `icons/spells/`, `icons/achievements/`, `icons/portraits/`, `icons/shots/`: name it in the definition's `icon`, `portrait` or a weapon's `projectile`; a prop's picture, at most 256 x 256, under `icons/props/`, named in its `picture`: what the editor shows of a prop drawn as a 3D model, which names no `texture`), a 3D model or clip file (`.glb`) under `models/` as it is (unlike `import_model`, which also creates the model's definition), or a font (`.ttf`, `.otf`) or its licence text (`.txt`) under `fonts/` — from Base64 or by copying a file on this computer — after checking that it decodes, and reloads the art. Replacing a file updates every definition that uses it; a new file needs a definition (`upsert_def`). |
| `rename_file {path, to, force}` | Renames or moves a file of the project's asset folders (`textures/`, `models/`, `sounds/`, `materials/`, `fonts/`, `tilesets/`; the same file type, never over another file). The definitions and the settings that name it follow; a script or plugin that mentions it can't be followed, so the rename is refused then unless `force` (the reply names them). One step of the editor's *Undo*. |
| `delete_file {path, force}` | Deletes a file of the asset folders. Refused while a definition, the settings, a script or a plugin names it, unless `force` (they then name a file that is gone: `problems` lists them). A copy is kept in the project's `editor/backup/<time>/` and *Undo* brings it back. |
| `events_reference {what}` | Allowed events per owner, every condition and action as JSON with example values. |

### Scripts
| Tool | Does |
|---|---|
| `list_scripts` | Files in `scripts/` with their functions. |
| `read_script {file, from_line, to_line}` | |
| `write_script {file, text, force}` | Writes a whole `.rhai` file (refuses to overwrite a dirty file open in the editor unless `force`), then checks it. |
| `check_script {file}` | Compile errors, unknown ids (items, maps, quests, …), calls of functions that are nowhere, duplicate functions. |
| `problems {severity, area, models}` | The editor's *Problems* list: everything broken in the project (unknown ids in definitions, maps and scripts, missing files, broken portals, script errors, unreachable maps, characters without a body, untranslated texts), each with its place; `severity` `error` / `warning`, `area` `project`, `definitions`, `maps`, `scripts` or `translations`. The editor reads a 3D model when it is first shown, so a model that doesn't load is said once it was asked for; `models: true` reads every 3D model and item model once and adds which don't load (the command *Check every 3D model*, `check.models`). |
| `scripting_api {filter}` | Every engine function with parameter kinds and description, plus the project's functions. The resource `rustpg://docs/scripting` is the full reference. |

### Languages
| Tool | Does |
|---|---|
| `translation_template {code}` | Adds the language and writes `lang/<code>.ron` with every text (existing translations kept; empty ones of assets taken from the library filled with the library's). |
| `read_translation {code, missing_only, offset}` | Original → translation pairs. |
| `write_translation {code, texts, ui, name}` | Merges translations in (new texts of the project become keys first). |

### Play-testing
`play_test {script, map, spawn, pos, from_start, title, lang, timeout_secs}` saves everything and
runs the game (`rustpg-game … --dev`) with an autoplay script: commands separated by `;` such as
`wait 2`, `press e`, `hold right 1`, `click 6 3`, `type Name`, `status`, `shot NAME` — see the
resource `rustpg://docs/autoplay` ([Testing your game](17-testing.md)). `quit` is appended. What it saves lands in the
project's own saves folder outside the project file, which `project_info` names (loaded there again by the next one). The reply has the game's output lines
(`[autoplay] …` status lines with the player's position, hp, quests, inventory, flags, …: kept
whole, other lines are cut at 600 characters; the newest lines when there are many) and the
screenshots as images. The game opens a real window on the person's screen for the run.

### Asset library
| Tool | Does |
|---|---|
| `library_list {kind, filter, filters, only_new, offset}` | Ready-made assets (materials, scatter sets, textures, items, props, characters, sounds, fonts, UI skins, common events, structures, skills, spells, recipes) with what each needs and whether it is in the project. `filter` looks for words in ids, names and tags; with a `kind` the reply starts with the kind's own filters and the values its library assets have (`filter level (Level): 0 = 0 (a cantrip) (24), 1 (37), …`), and `filters` picks by them, all together: `{"kind": "spell", "filters": {"level": "3", "school": "evocation"}}`, the Library tab's filters ([Asset library › Taking assets into a project](11-asset-library.md#taking-assets-into-a-project)). |
| `library_info {kind, id}` | One asset as JSON with its dependencies. |
| `library_add {assets: [{kind, id}]}` or `{kind, filters, filter}` | Copies assets with everything they need (textures, sounds, script functions, the translations of their texts into the languages the project has, never over one it has) into the project, as one step of the history: those named, or everything of the kind the filters pick that the project hasn't yet (`{"kind": "spell", "filters": {"level": "3"}}`: all the library's level 3 spells). What the project has under the same id stays as it is. |
| `library_send {assets: [{kind, id}], replace, drop_script_triggers, replace_dependencies}` | Sends project assets with everything they need (and their texts' translations from every language file of the project) to the library. An id the library has already gets a numbered copy, or with `replace` its definition, files and script functions are updated. Only the assets named are sent over the library's: what they need that the library has already stays as the library has it (name it too to send it), unless `replace_dependencies` (it is then replaced, or copied, too: for a texture the project extended with the frames a new prop shows). `drop_script_triggers` leaves the triggers of items, props and characters that run the project's script functions behind (story scripts stay with the game). The library is `$RUSTPG_LIBRARY` or the user's own one. |

### Packs and sources
Packs are how assets travel between projects and people ([Asset library › Packs](11-asset-library.md)):
a pack file (`.rpgpack`) holds definitions with their files and script functions, plugins and
preview pictures under a manifest (id, title, version, author, licence and its credit line, the
packs it needs). Packs are installed into the asset library; a project takes assets from there. A
source is a web address of an `index.ron` or a folder with one; the official source (R(ust)PG's
release, with the starter library) is listed first unless it was removed.

| Tool | Does |
|---|---|
| `pack_list {read_sources}` | The installed packs (id, title, version, what they hold, where they came from) and the sources, each read for what it offers: the newest version of each pack this editor can use, its size, whether it is installed. `read_sources: false` lists the addresses only (nothing is fetched). |
| `pack_look {file \| source, pack}` | A pack before anything changes: its manifest, the packs it needs and which are missing, what it holds and what in it runs, its assets new to the library, the same as the library's and differing under the same id, and for an installed pack what this version changes asset by asset. A pack of a source is downloaded and checked against its index. |
| `pack_install {file \| source, pack, same}` | Installs a pack into the asset library (an installed one is updated asset by asset). `same`: what happens to an asset the library has with other content: `keep` (default), `replace` (a backup of the library first) or `copy` (the pack's comes in under a new id). |
| `pack_share {folder, title, version, id, author, licence, attribution, description, assets: [{kind, id}], plugins}` | Writes project assets (with what they need) as a pack file into a folder and lists it in the folder's `index.ron`: the folder is a source. |
| `pack_source_add {address}` / `pack_source_remove {address}` | Adds a source to the editor's list (read once to check it) or takes one off it (what was installed from it stays; the official one comes back when its address is added again). |
| `pack_to_project {pack, assets}` | Copies an installed pack's assets (all, or the `[{kind, id}]` named) with what they need into the project, remembered as that pack's work and version. Saves. |

### Drawing art
With a Meshy key on the *Generate art* page, agents draw art in the project's style the way the
page does ([Art and sound › Generate art](10-art-and-sound.md#generate-art-with-meshy)).
Pictures cost the person's credits: `generate_art` without `confirm_credits` only names the price,
so an assistant asks before it spends, and the session's budget holds for agents too. Every job
also shows on the editor's *Generate art* page (*asked for by an agent*).

| Tool | Does |
|---|---|
| `art_settings` | Whether a key is set (never the key), the model and its price per picture, the session's budget and what is left, character sizes and attacks, which sheets set the style. |
| `generate_art {kind, id, description, attack, portrait_for, female, from, extras, confirm_credits}` | Starts a job (3D: `model` = a rigged and animated 3D character, `female` for a woman, `extras` for work clips (`craft`, `farm`, `chop`, `sleep`), `from` = a figure sprite sheet in the four-facing layout (an old figure) to model instead of drawing a turnaround picture; `creature` = an unrigged model (also `from`; animate it with `fit_rig`); `gear` = the 3D model of the item `id`: with a `description` from a clean picture drawn first (its icon as the reference), else from its icon; pictures: `icon`, `portrait`, `image`, `portrait_for`: the character whose dialog portrait it becomes) and returns its number at once; refuses unless `confirm_credits` equals the price (the refusal lists the steps' prices), or past the budget. |
| `art_jobs` | Every job of the session: its pictures and their progress, credits, done or failed, added as which asset. |
| `art_result {job}` | A finished job as images: the converted art (characters: the 16-row sheet) and Meshy's raw pictures, to judge before adding it. |
| `art_apply {job, id}` | Adds it to the project: an `icon` as the item's icon file `icons/items/ID.png` (the item made when there is none), a `portrait` as its character's `icons/portraits/CHARACTER.png` (both made at most 64 x 64), an `image` as a texture; 3D jobs: the files under `models/` (made smaller), the 3D model and a character using it, or the item's model (check it with `model_info`). Saves. |
| `art_redo {job, picture, confirm_credits}` | Draws one picture (`walk`, `attack`, `picture`) again and converts again; in 3D jobs (`views`, `model`, `rig`, `clips`) makes that step and the steps after it again. |

In a chat this reads like: *"Make an orc shaman with a skull staff for the swamp camp."* The
assistant checks `art_settings`, tells you the price (about 50 credits for a 3D character with a
spell attack), starts the job once you agree, watches `art_jobs`, looks at `art_result`, redoes a
bad step if you want, and adds it with `art_apply`, then places the new character on a map.

## Resources and prompts

Resources: `rustpg://docs/mcp` (this chapter), `rustpg://docs/scripting`
([Scripting](08-scripting.md)), `rustpg://docs/events` ([Events](07-events.md)),
`rustpg://docs/autoplay` ([Testing your game](17-testing.md)), `rustpg://docs/figure-kit` (the
figure kit's style guide: how the library's voxel people are built), `rustpg://project` (the project
summary). Prompts: `design_quest (theme, giver, reward)` and `build_map (name, setting, width,
height, connect_to)` — step-by-step instructions over the tools above. `design_quest` describes the
whole quest in its definition (`upsert_def quests`: giver, offer, steps, rewards; `def_template
quests` shows every field), as the quest editor does: no triggers on the giver.

## Files changed on disk

Agents (and other programs) may also write the project's files directly: in the working copy of
the open project file, whose folder `project_info` names (the editor writes the project file again
within two seconds of a change). The editor checks
`project.ron`, `defs/*.ron`, `maps/*.map`, `scripts/*.rhai` and `lang/*.ron` once a second:
when a changed file has no unsaved edits in the editor, it is read again with a note in the
status line (definitions, the maps that are open, the open script, the map list). When it has, a
bar at the top asks *Take the files' version* (your unsaved changes there are dropped) or *Keep
mine* (saving later overwrites the file). The editor's own saves never trigger this. Editor script:
`watch` prints `clean` or `changed:<files>`, `watch reload|keep` answers the bar.

## Troubleshooting

- *Port in use*: pick another port on the page; clients then need the new URL.
- *403*: the server accepts requests addressed to `127.0.0.1` / `localhost` only (Host header).
- *play_test: game not found*: the game runner must sit next to the editor (packaged downloads do;
  from source run `cargo build -p rustpg-game`). A warning about a different engine build means
  the game was built from another engine version than the editor: rebuild it (the Play tab's
  *Own window* refuses such a game).
- *screenshot_editor: no window*: an editor started with `--headless` has no window to take a
  picture of; `screenshot_map` and `get_map` show maps.
- *Flatpak*: the editor's sandbox has network access, so the port is reachable from the host;
  the game for play-tests runs inside the sandbox like F5 does.
- *the editor did not answer within 120 s*: the editor's main thread was busy or blocked (a
  modal dialog, a long reload). The call is not cancelled; it may still run later. The limit is
  `RUSTPG_MCP_TIMEOUT` seconds in the editor's environment. `play_test` and `kit_build` run beside the editor
  and have limits of their own (`timeout_secs`; `RUSTPG_KIT_TIMEOUT`); a session stays open while they run
  (as long as the kit's limit, at least an hour, and ten minutes more), so their answer arrives.
- *internal error in TOOL … panicked*: a bug in the tool (please report it with the call). The
  editor keeps running; the call's undo step is closed, so read the map or definition again.
- Nothing works: is a project open? `project_info` says so.
