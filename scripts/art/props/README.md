# Props drawn by script

Pictures and models of starter-library props that are made by a script rather than by Meshy or the
figure kit's figures. Each writes the same bytes every run; put the result into the example and the
starter library through the editor (`write_asset`, `upsert_def`, then `library_send` with `replace`)
and write the starter history.

- `python3 scripts/art/props/counter.py OUT.png`: the *Counter* block's picture (`counter_painted`).
- `python3 scripts/art/props/stairs.py OUT_DIR`: the 3D models of *Stairs up* and *Stairs down*
  (`stairs_up_3d.glb`, `stairs_down_3d.glb`), voxels written with the figure kit's mesh writer
  (`scripts/art/kit/kitlib.py`; needs numpy).
- `python3 scripts/art/props/graves.py OUT_DIR`: the 3D models of the graveyard's *Tombstone* and *Grave Marker*
  (`tombstone_3d.glb`, `grave_marker_3d.glb`) as real volumes, voxels (64 to a tile) written with the figure kit's mesh
  writer (needs numpy): a tombstone with a plinth, a rounded slab of a real thickness, Brookwen's three waves cut into both faces and
  moss; a wooden stele with the waves cut in and filled with river teal, on a stepped mound of earth with a pebble on it. About 1,700 to 1,900 triangles, eight to ten plain colours
  (the palette texture). It prints the models' heights for their definitions (31.0 and 32.5). (`painted.py` no longer makes
  them: it put the old picture on a flat card.) Their pictures (`icons/props/<id>.png`) are `assets.render_prop tombstone` / `grave_marker`.
- `python3 scripts/art/props/hanging_signs.py OUT_DIR [tavern|bakery|smithy|apothecary]`: the 3D models of
  the village's four shop signs (`sign_<shop>_3d.glb`) as real hanging signs: a wall plate, an iron arm
  that comes out of the wall (`facing: Down`: south), a brace, two hangers and a board with a thickness
  at a right angle to the wall, the shop's emblem on both faces (cut from `pictures/sign_*.png` and
  straightened). The model hangs in the air (a 16 x 15.5 px board, its lowest point 39 px: a figure's hair, 41 px, just touches it; the walls are
  64 px high and the roof's overhang hides the arm's root); it prints each model's `height` for the
  model definition (the mesh's own extent). They hang on walls as the wall torch does: the props' hitbox is 32 x 12 with *Snap to* 32, the origin is the hitbox's middle, 6 px north of the feet, and the plate's back is 6 px south of it (`WALL`), on the hitbox's front edge, so the editor puts a sign on a wall piece's face or on a house's south or east wall with one click in front of it (`build::hangs_on_wall`, `Workspace::wall_mount`), turned to come out of it. Their pictures (`icons/props/sign_*.png`) are rendered from the models by `assets.render_prop`.
  (`painted.py` no longer makes them.)
- `python3 scripts/art/props/house_doors.py OUT_DIR`: the 3D models of the *Arched front door*, shut and open
  (`door_house_arched_3d.glb`, `door_house_arched_open_3d.glb`): the houses' door picture `door_arched` as a body of its own, put
  on the doorway of a house that draws that door, so it can be locked and opened. Drawn into the picture `icons/props/house_door_arched.png` by
  `assets.render_prop house_door_arched`.
- `python3 scripts/art/props/windows.py OUT_DIR`: the 3D models of the windows put on walls (*Window*,
  *Leaded window*, *Stained-glass window*, *Shuttered window*: `window_<look>_3d.glb`, facing south;
  the props turned to face east lie on a west wall), reliefs of voxels that lie on a wall's face,
  written with the figure kit's mesh writer (needs numpy). It also writes each look at dusk and at
  night (`window_<look>_dusk_3d.glb`, `…_night_3d.glb`: darker glass), the models of the props'
  *dusk* and *night* states, which follow the clock (`PropState.hours`).
- `blender -b --factory-startup -P scripts/art/props/mountain_foot.py -- assets/starter_library OUT_DIR [MODEL...]`: the 3D
  models of the mountain's foot and the old mine's mouth (*Mine mouth in rock*, *Mountain foot (low / middle / high)*,
  *Rail stub*, *Ore cart*: `mine_mouth_3d.glb`, `mountain_foot_{low,mid,high}_3d.glb`, `mine_rails_3d.glb`,
  `ore_cart_3d.glb`). The rock is a density field (a mass rising from a scree apron, jointed into blocks with ledges,
  clefts and small overhangs; the mouth's tunnel cut into it) made a mesh by surface nets and reduced to a few thousand
  triangles; it is painted by a bake in Cycles with the *Boulder*'s own texture (projected from three sides), moss,
  forest floor and ambient occlusion, its normals bent toward the sky so the scene's sun lights every face alike. The
  timber, rails and cart are boxes and cylinders painted the same way (the *Plank deck* material's wood). It writes
  `report.json` with each model's height for its model definition. The pictures of the props are rendered from
  the models by the editor (`assets.render_prop`, into `icons/props/<id>.png`).
- `blender -b --factory-startup -P scripts/art/props/pier_kit.py -- example_project/materials/painted/plank_deck.png OUT_DIR`:
  the pier and bridge kit (*Pier deck*, *Pier end*, *Pier ramp*, *Pier pile*, *Bollard*, *Pier railing*,
  *Plank bridge*, *Long plank bridge*: `pier_*_3d.glb`, `bridge_span_3d.glb`, `bridge_span_long_3d.glb`), boxes and posts in Blender on one wood texture
  made from the *Plank deck* material (`pier_kit_atlas.png`, embedded in each model as a JPEG); it prints
  each model's height for its model definition. The props walked on carry `walk_on` (the manual's
  *Props*: decks, piers and bridges).
- `blender -b --factory-startup -P scripts/art/props/ship_kit.py -- example_project/materials/painted/plank_deck.png OUT_DIR`:
  the ship kit's *Gangplank* (`ship_gangplank_3d.glb`; its one-piece hull and masts left the library in 0.43 for the cog
  of `ship_deck_kit.py`, their builders are still in the script) on one texture made from the *Plank
  deck* material with a woven sail cloth and rope (`ship_kit_atlas.png`); the gangplank is
  walked on. Faces are cut at whole texture repeats (`clip_cells`): the game samples a model's texture clamped to
  its edge, so a face whose UVs run past 0..1 would smear. It prints each model's height.
- `blender -b --factory-startup -P scripts/art/props/ship_deck_kit.py -- example_project/materials/painted/plank_deck.png OUT_DIR [MODEL...]`:
  the ship's deck kit, built on `ship_kit.py` (loaded as a module: its hull generator, atlas and helpers): a **cog** (`cog_hull_3d`,
  8 x 3 tiles of deck; `cog_castle_3d`, its stern castle, walked on 52 px up, with windows only where it has a wall; `cog_stairs_3d`, a *Ramp*;
  `cog_castle_rail0..1_3d`, the castle's near rail; `cog_mast_3d` / `cog_mast_set_3d`; `cog_rail0..3_3d`), a **two-master**
  (`two_master_hull_3d`, 16 x 4 tiles; `two_master_quarterdeck_3d` 42 px up and `two_master_forecastle_3d` 36 px up, walked on;
  `two_master_stairs_aft_3d` / `_fore_3d`, *Ramp* props; `two_master_main_mast_3d` and `two_master_fore_mast_3d` with `_set_`
  models; the near rails `two_master_rail_main0..3_3d`, `_aft0..1_3d`, `_fore0_3d`) and the fittings `deck_hatch_3d` (a tile square), `ship_wheel_3d` (its wheel on the after side: the helmsman
  stands astern of it), `deck_lantern_3d`. The near (south) rail of a hull along its open deck is left out of the hull model and made as tile-long
  pieces (a hull prop's whole model fades when anyone stands behind any part of it); a piece's footprint is `mid_y` px south of the
  ship's centre line, which must lie inside the hull prop's hitbox (60 for the two-master, 40 for the cog). `MODEL...` names the models to
  build (default: all). It prints each model's height for its model definition (the props: hitboxes cog hull 256 x 96, two-master
  hull 512 x 128, quarterdeck 160 x 128, forecastle 96 x 128, cog castle 128 x 96, stairs 64 x 64 and 32 x 64 (the cog's 32 x 64), masts 16 x 16 solid with a *set* state and
  *Wind sway* 2, rails 64 / 99 / 80 / 96 x 8 *low*, wheel 24 x 16 solid *low*, hatch 32 x 32 *interactive*, lantern 10 x 10 solid
  *low* with a warm flickering light of radius 6 at offset 0, -29). With `-- --tiles` it prints the tiles of both hulls' decks to paint walkable (no models). The manual's *Maps › Ships* has the
  recipe for laying a ship out.
- `blender -b --factory-startup -P scripts/art/props/town_wall_kit.py -- assets/starter_library/textures/buildings/wall_ashlar_grey.png OUT_DIR`:
  the town wall kit (*Town wall* and its back, *Wall tower*, *Gatehouse*, *Wall stair*: `town_wall_3d.glb`,
  `town_wall_back_3d.glb`, `town_wall_tower_3d.glb`, `town_gatehouse_3d.glb`, `town_wall_stairs_3d.glb`), blocks of
  the *Grey ashlar* wall picture, cut at whole repeats the same way; the wall walk and the stair are walked on. It
  prints each model's height. Both kits' pictures are rendered from the models by the editor (`assets.render_prop`,
  made smaller to fit 256 x 256).
- `blender -b -t 4 --factory-startup -P scripts/art/props/cliff_kit.py -- assets/starter_library OUT_DIR [MODEL...]`: the cliff
  and mountain kit (0.43: *Cliff face* A, B, C, low and end, *Cliff corner*, *Mountain ridge* A, B and snow, *Mountain peak*,
  *Hill* A, B: `cliff_{a,b,c,low,end,corner}_3d.glb`, `mountain_{ridge_a,ridge_b,ridge_c,peak}_3d.glb`, `hill_{a,b}_3d.glb`). It
  reads `mountain_foot.py` as a module (its noise, surface nets and Cycles bake) and uses its own density fields: a face along x
  (beds of changing thickness, vertical joints, a leaning front, a scree apron, the top wandering) whose ends are one plain
  section in every variant so pieces overlap into one face; a pillar for corners; a mountain side (a spur-and-gully slope rising
  to a crest, softened steps), a peak and low hills; cone pines scattered on the gentle slopes (mountains and hills). Painted by
  the same bake (the Boulder's grain from three sides by world size, so no stretching on a steep face), a bake of 2,048 pixels for
  the mountains, 1,024 for the rest. The props turn freely (no *Snap to*, no block): hitboxes cliffs 64 x 24 and corner 40 x 40,
  ridges 128 x 112, peak 128 x 128, hills 128 x 80, all solid, map symbol *Rock*; `cliff_kit_report.json` has the heights for the
  model definitions (a model is scaled to its definition's `height`: use the printed one). About 1 minute a cliff piece and 1.5 to
  3 minutes a mountain with four threads.
- `python3 scripts/art/props/trees.py LIBRARY OUT_DIR [PROP...]`: the 3D models of the
  spruces (`spruce`, `spruce_young`) and pines (`big_pine*`, `pine_tree*`, `small_pine*`, `snowy_pine`, `snowy_small_pine`: `<prop>_3d.glb`, and
  `<prop>_stump_3d.glb` for the felled ones' *stump* state) and of the reeds (`reeds_3d.glb`), built from
  their paintings (`sprites/painted/` of a library that has them: since 0.42 the starter library no longer
  does, a prop drawn as a model names no picture; take them from git, `git archive 8fc4852e assets/starter_library/sprites/painted`, the last commit with them): four upright half-cards of the painting round the axis, branch
  tiers cut from it, a trunk; the stump a turned shape painted by `painted.py`'s projection with its roots
  as a crossed card. The spruces are the painting itself on a crossed star of four cards (each in two pieces, the picture's halves) and a trunk up into the crown, 64 triangles, the colours brightened and warmed to the painting's. It writes `report.json` with each model's height for its model definition (named
  after the prop: *Big Pine (3D)*, *Big Pine, stump (3D)*). The oaks (`big_oak*`, `oak_tree*`, `autumn_oak`,
  and their stumps) are built the same way, their crown as clumps of leaves cut from the painted crown. Since 0.42 the birches (`birch`, `birch_young`), the dead trees (`dead_oak`, `dead_leaf`, `dead_young`), the apple trees (`apple_tree*`, with `<prop>_picked_3d.glb` for the picked tree) and the herb bush are built too (the `LATER` table: their sheets are `textures/painted/` of a folder that has them, `git archive c4699d39 example_project/textures/painted`; the willows and palms stay pictures).
- `python3 scripts/art/props/table_candles.py OUT_DIR`: the 3D models of *Candles on a table* and *Three candles
  on a table* (`table_candles_3d.glb`, `table_candles_three_3d.glb`), the figure kit's candle laid out as
  `scripts/art/kit/wares.py` lays out a ware, raised to the tavern table's top (18 px), the flames' material given
  an `emissiveFactor` (the wax a faint one); it prints the model definitions (height 32, stand 64, as the
  wares'). Needs numpy.
- `python3 scripts/art/props/solids.py OUT_DIR [MODEL...]`: the 3D models of eight props that were the old picture pushed
  out into a slab by `painted.py` (`flat`): `signpost_3d`, `lever_3d` / `lever_on_3d`, `dungeon_torch_3d`,
  `candle_stand_3d` / `candle_stand_out_3d`, `pot_broken_3d` (the pot's *broken* state; the whole pot, `pot_3d`, is turned
  by `painted.py`) and `wooden_door_3d`, `blue_door_3d`, `arched_door_3d`, `dungeon_door_3d`, as real volumes of voxels
  written with the figure kit's mesh writer (needs numpy; the same bytes each run): a post with three arrow boards; a lever
  with a stone base, plate, pivot and a handle with a red knob (off) or a green one (on) leaning the other way; a wall plate
  with an arm, two rings and a torch with a flame (the flame's colours glow: `emissiveFactor`); a brass stand with four arms
  and five candles (the out one without flames); the pot's foot and jagged wall with shards; doors with a frame, a recessed
  leaf of planks, iron bands, hinges and a ring on both faces. 350 to 800 triangles each, 4 to 13 plain colours (the
  palette texture). The doors lie on their backs where the maps put them in the *Flat* layer (`scene3d::lying`: on the
  thinnest side, front up, pressed to under a pixel), so the wooden door's front is +z and the others' +x as the old slabs'
  were. It prints each model's triangles and the `height` for its definition and writes `report.json` with the heights.
  Their pictures are `assets.render_prop ID` (run in the editor's window: `icons/props/ID.png`), then `library_send` with `replace` and
  `replace_dependencies`.
- `python3 scripts/art/props/spell_objects.py OUT_DIR [MODEL...]`: the 3D models of the objects spells make (a lasting
  area's *object*, a prop standing on each of its tiles while the spell lasts), voxels written with the figure kit's mesh
  writer as `solids.py` does (needs numpy; the same bytes each run): `force_bars_3d` (*Forcecage*'s bars: a frame of pale
  force with nine slender bars), `prismatic_light_3d` (*Prismatic Wall*: a pillar of light in seven layers, red to
  violet), `ice_wall_3d` (*Wall of Ice*: slanting columns of ice in flat facets, no voxels; their pattern goes on over the
  tile's edges, so tiles side by side in any direction are one wall) and `tsunami_wave_3d` (*Tsunami*: a blue body rising to a
  curling crest of foam); the bars and the light glow, the ice a little (`emissiveFactor`). It prints each model's triangles and
  the `height` for its definition (32, 42, 50.1 and 38). The props `force_bars`, `prismatic_light`, `ice_wall` and
  `tsunami_wave` are not solid; their pictures are `assets.render_prop ID`.
- `python3 scripts/art/props/ruin_kit.py assets/starter_library OUT_DIR [PIECE...]` (Python with numpy and Pillow, no
  Blender): the castle ruin kit of the starter library, 29 pieces in two looks (`ruin_<piece>_a_3d.glb` grey ashlar with
  moss, `..._b_3d.glb` sandstone), built stone by stone under 5,000 triangles each, with vertex colours and one picture per
  look embedded in every model of it. The same input gives the same bytes. It writes each model's height and triangle
  count to `OUT_DIR/ruin_kit_report.json`. Into the library: `write_asset` and `upsert_def` the models (height from the
  report) and props, then `compact_models` on the files, which moves the two embedded pictures into `models/textures/`
  (`ModelDef.texture`); the props' pictures are `assets.render_prop ID`.
