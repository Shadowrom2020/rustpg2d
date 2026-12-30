# 3. Maps

A map is one area of the game world: a village, a house's inside, a forest, a dungeon level, up to
1024 × 1024 tiles of 32 × 32 pixels large. Its ground is **painted** with materials (grass, a road,
a pond), trees, rocks, walls and buildings stand on it as **scenery**, and objects (props that do
something, characters, items) and zones are placed on it. The tile grid remains for what needs whole squares:
collision overrides, route planning, zones and positions in events and scripts.

## Creating and switching maps

- **A new map**: *New…* (**Ctrl+N**) › *Map*, or **+ New map** under *World › Maps* in the Project
  browser: a name (letters, digits, `_` and `-`), a size in tiles (40 x 30 to start with) and the
  ground it starts with. It opens in a tab of its own.
- **Opening one**: a click in the Project browser (*World › Maps*), **Go to anything** (Ctrl+P), a
  card of the **World view** (every map and the ways between them), or a link anywhere that names
  it. Each open map is a tab; several can be side by side.
- With nothing selected, the Inspector shows the map itself: its **Size** (*Resize* keeps the top
  left where it is; one step, undone as one) and its settings: the **Title** (the name players see
  on the map screen, at its exits and in the save list; empty = the map's name with a capital,
  e.g. *Tavern*), the **Background** colour shown outside the map and where no ground is painted,
  the light and weather, the map's **Music** (a looping sound; empty keeps whatever is playing; a saved game remembers the track, since 0.45),
  its **Battle music** (*Project's*: the one on the *Sound* page; *None*: the map's music plays on
  in fights; or a track of its own), what lies beyond its edges and its events. **Rename** a map
  with *Edit › Rename*, or *Rename…* in its menu in the Project browser (a right click on it under
  *World › Maps*): every reference in the project follows.
- **Deleting a map**: *Delete…* in the same menu. A map nothing leads to goes at once; one that
  other maps' transitions, portals or edges lead to, or that events, definitions (a cut-scene's
  map, a teleport), scripts or the title screen name, asks first in a window that lists each place
  (a click goes there) with *Delete anyway* and *Cancel*: deleted anyway, they lead nowhere and the
  project check lists them. The start map is never deleted (make another the start map on the
  *Game* page first). Deleting is one step of the history: *Undo* writes the map's file back. A
  copy of the file is also kept in the project's `editor/backup/<time>/maps/`, so a map deleted
  in an earlier session can be put back by hand into `maps/`. Editor scripts and agents: the
  command `map.delete_map NAME [force]`, the agent tool `delete_map`, the script word `defask
  delete map NAME`.

![The World view: every map of the example and the ways between them](../images/editor-world.webp)

## Painted ground

The map's **painted ground** is a grid of 8 × 8 pixel cells (four per tile side), each holding a **material** ([Definitions › Materials](05-database.md#materials)): grass,
dirt, sand, water, cobblestone, snow… The game draws it with a shader that shapes where two
materials meet, so painted roads, shores and meadows have natural, uneven edges instead of tile
edges:

- **Soft** materials (grass, dirt, sand, water, snow, forest floor) fade into their neighbour over
  about half a tile, the edge wandering with noise (*Raggedness*: how ragged it is close up);
  since 0.37 every natural material is soft (0.36's *Crisp* pixel edges are drawn soft);
- **Straight** materials (wooden floor, stone tiles, carpet, rug) follow the 8 px cells exactly,
  with straight lines and square corners; their rim is a border (the gold edge of the carpet);
- **Round** materials (since 0.38) have a hard edge like straight ones, drawn along the painted
  shape smoothed: a circle stays round instead of showing the cells' steps, a diagonal is a line,
  corners are a little rounded (a round plaza, a curved paved path, a round rug); soft materials
  are round already, so this is for paved and woven ground;
- the material with the higher **priority** is drawn over the other where they meet (water over
  sand over grass), and a **rim** draws a fringe just outside a material's edge (the band of wet
  earth round the starter library's water), and a **shore fade** turns a material toward a colour for a
  few tiles inside its border (the water's shallows, lighter and greener toward the land);
- a **second texture** in soft patches and a large **detail picture** of light and dark keep a big
  meadow or beach from showing its texture's repeat (the starter library's grass, meadow, sand and
  dirt, the example's village and harbour); the starter library's natural ground has a painted
  variant of its picture as its second texture (dirt, cobblestone, forest floor, leaf litter, tall
  and flower grass, snow, mud, the cave floor), and its liquids a ripple map laid small as their
  detail picture (water, swamp water, the waterfall pool, dungeon water, the canal, lava); floors
  laid along the cells keep one picture;
- **water** (since 0.41, a material *drawn as water*: [Definitions › Materials](05-database.md#materials))
  is drawn by its depth, the distance from its bank: clear over its bed at the bank, deep and dark
  in the middle, the sky and what stands at it mirrored, ripples drifting or running along a
  stream's course, foam at the banks and round what stands in it, rings in the rain and the lamps'
  streaks at night. Its picture, animation and flow are no longer drawn. Since 0.42 water that
  reaches no edge of the map (a pond, a lake, a moat) is **still**: only the map's wind ruffles it;
  water that leaves the map runs toward where it leaves, and the Terrain tool's **Water's way**
  sets the way of any body of water (below). A material that is *the sea* rolls in swell and waves
  and breaks in surf on every shore (see [Materials](05-database.md#materials));
- **moving** materials flow (*Flow*: the texture drifts, a river) or play **animation frames**
  (*Animation*: the example's rippling water, the starter library's lava, swamp water and
  waterfall pool), in the editor as in the game.

Painted ground **collides** by its cells: water stops walking exactly at its drawn edge (shots fly
over it: *Low*), a *Solid* material stops walking, shots and sight. Route planning (click-to-move,
characters) counts a tile as blocked when half its cells are; a thin wall (a `*_thin` piece along a tile's side)
blocks only the step across it, so the floor beside an inner wall is walked on and a room behind it is reached
through its door (fights still count the wall's tile closed). Collision painted on the
[Collision tool](#collision) wins over the ground (*walkable* frees a tile, *solid* blocks it).
Footsteps play the material's sound.

The starter library brings materials for grass, meadow, forest floor, dirt, farmland, sand, snow,
cobblestone, flagstones, stone tiles, wooden floor, carpet, rug, water, earth, cave floor and the
void, the animated **lava**, **swamp water** and **waterfall pool**, **mud**, natural **cave rock**,
**sandstone tiles**, and those its converted tile structures needed. Since 0.37 they are the new
look's painted ground (library content): textures of 1024 x 1024 at 4 texture pixels a world pixel
(eight tiles a repeat; the plaza, carpet and rug smaller patterns), the liquids (water, swamp
water, waterfall pool, lava, the canal and the dungeon's water) four animated frames of 512 x 512,
the **chasm materials** ([Chasms and ravines](#chasms-and-ravines)), plus **leaf litter** (the brown forest floor under trees and beside paths, which blends into the
green *Forest floor*) and **forge flagstones** (a dark, sooty indoor floor for a smithy). A map
uses at most 64 materials.

### The Terrain tool

**Terrain** (P) paints the ground. Its panel on the left lists the project's materials (searched)
and **Erase (no ground)**: click one, then paint on the map:

| Mode | Use |
|---|---|
| **Brush** | Click or drag a brush: **Round**, or **Square** for straight edges |
| **Line** | Drag from one end to the other: a road or a stream as wide as the brush |
| **Rectangle** | Drag from one corner to the other: a filled rectangle (a floor, a carpet, a field) |
| **Circle** | Drag from the middle outwards: a round lake, a clearing, a plaza |
| **Ellipse** | Drag from the middle to a corner of the box round it: an oval pond, a long meadow |
| **Smooth** | Drag along a painted edge: its steps and sharp corners are rounded off (as wide as the brush) |
| **Fill** | Click: the connected area of the same material (or of no ground) |

*Brush width* is in tiles; **[** and **]** change it. **On tiles** puts rectangle corners, the
square brush and line ends on the 32 px tile grid; off, they follow the 8 px cells. A rectangular
carpet: *Carpet*, *Rectangle*, drag over the floor. **Shift** erases (no ground: the background
shows), the **right button** takes the material under the pointer. Each stroke is one step of the
history.

*Circle* and *Ellipse* paint **Filled** or as a **Ring** (a round path, a sand shore round a pond,
a hedge of flowers): the ring is as wide as the brush, centred on the shape's edge. Their middle
and size follow the 8 px cells; with **On tiles**, or with **Ctrl** held while dragging, they snap
to the tiles (the middle on a tile's corner or centre, the size in half tiles). The outline shows
what will be painted before the button is let go. A round lake: *Water*, *Circle*, drag from the
middle; then *Sand*, *Circle*, *Ring*, the same middle a little wider, for the shore. *Smooth*
takes the material most of the cells round each cell have, so a painted corner turns round and a
ragged edge even, while a long straight edge stays where it is.

![A round lake with a ring path round it and three oval ponds, painted with the Circle and Ellipse modes](../images/editor-round-ground.webp)

**Water's way** (since 0.42) is the last mode of the Terrain tool and needs no material: **drag
along a body of water** the way it runs downstream (a brook, a river), and it runs so from there
to where it leaves; **click** one to see how it runs in the panel, where *Still* makes it a pond
(only the wind moves it), *Its own way* takes its way away again (still when it reaches no edge of
the map, else toward where it leaves the map) and *Runs north* … *Runs north-west* set it by the
compass. The mode draws every way set on the map: an arrow downstream, a ring for still water.
Each body of water has one way (a new one replaces the old), kept as a point in the water and a
bearing in the map's settings (*The water's ways*), so repainting the water keeps it while the point
stays wet. Each is a step of the history. In the example the brook runs south through the village
and the forest. Agents and scripts set it with the command `map.water_way X Y DEGREES|south…|still|auto`.

AI agents paint the ground with `paint_ground` (circles, ellipses, rings, strokes, polygons,
smoothing) and `fill_ground` ([chapter 13](13-ai-agents.md)), or with the commands `map.circle`,
`map.ellipse` and `map.smooth`; editor scripts with `maptool terrain`, `mapground MATERIAL|erase
[brush|line|rect|circle|ellipse|smooth|fill] [WIDTH] [square] [snap] [ring]` and then `mapdrag` /
`mapclick` ([Testing](17-testing.md)).

**Castle ruins** (starter library, category *Ruins*): building props in two looks, grey ashlar with moss
and sandstone (the ids of the second end in `_sandstone`, its names in *, sandstone*). There are walls
(whole, overgrown, broken, low, low and overgrown, a crumbled end), the two runs of a corner, a window
wall, a chimney stump, a round tower and its stump, a stair that leads nowhere (it is solid and not
walked on), pillars (whole, broken, fallen), rubble and fallen blocks, a fallen gate, and two openings.
Three structures of each look use them: *Ruined gate*, *Ruined wall with tower* and *Ruined keep*. Two
pieces go with the grey look only, made with Meshy: *Ruin statue, headless knight* (a knight with a
sword on a plinth, one tile) and *Ruin statue, fallen king's head* (2 tiles wide, as high as a
person).

An opening to walk through is put together from three props on one row, so that nobody walks through
its stones: the **gate arch** is *Ruin gate pier, left* (1 x 1 tile), *Ruin gate arch* (2 x 1, not
solid: the hero walks under it) and *Ruin gate pier, right* (1 x 1); the **doorway** is *Ruin doorway,
left jamb*, *Ruin doorway lintel* and *Ruin doorway, right jamb*, a tile each. Place them side by side
in that order; turned (**R**), turn all three alike and keep the order as seen from the piece's front.
The *Ruined gate* and the *Ruined keep* have them ready. In the example, a ruined watchtower with the
statue before it stands in the wilds south-east of the signpost by the way in.

## Scenery

Trees, rocks, flowers, fences, walls and buildings stand on a map as **scenery**: props drawn as
pictures or models anywhere on the map (pixel positions, not tiles). A piece of scenery has its
prop's look, hitbox, solidity (*Low* included), light and *Ladder* flag, but no name, states,
events or interaction, so a map can hold tens of thousands of them (a 1024 × 1024 forest of 67 000
trees runs at full speed). A prop that does something (a door, a chest, a tree to chop) is placed
as an **object** instead ([Objects and zones](04-objects-and-zones.md)).

Each piece lies on a **layer**: *Flat* (on the ground, under everyone: rugs, puddles), *Sorted* (in
front of or behind characters by its feet: trees, rocks, walls, houses) or *Above* (over everyone:
treetops, roofs, arches); a prop that *lies flat on the ground* is *Flat* by itself. A prop with
a 3D model on the *Flat* layer lies on the ground under everyone: its model laid on its thinnest
side (an upright door on its back, a door marking an exit), pressed flat and lit as the ground,
casting no shadow (since 0.40).

**Place** (N) puts everything down: pick a prop, a character, an item, a structure or a scatter
set in its panel (searched, by kind), then click the map. What a prop is decides how it goes down:
a prop that only stands there becomes scenery, one that does something becomes an object. For
scenery the panel offers:

- **Layer**: *Its own* (the prop's), *Flat*, *Sorted* or *Above*;
- **Mirror at random**: each one placed is mirrored half of the time;
- **Turned · Turn** (or **R**) for props with a 3D model: the next ones a quarter further, their
  hitbox with them; a prop that **turns freely** 15 degrees further (**Alt+R** one degree, **Shift+R**
  back; see [Placed freely](#placed-freely));
- a prop with a grid of its own (walls, fences: *Snap to*) is put down **in a row** by dragging;
- **Along a line**: any prop dragged along a line, each piece turned to it ([Along a line](#along-a-line));
- **Shift** places off the grid, where the pointer is; **Ctrl** on whole tiles, **Ctrl+Shift** on half tiles.

**A house's door that can be locked.** A house draws its own doors, and a *portal* zone behind one leads inside. To lock such a
door, put the starter library's *Arched front door* on that doorway (on a house whose door is the arched stone one, such as *Small
stone house*): it covers the drawn door and looks like it, takes a key and a difficulty for picking, and stands open once unlocked.
Another door prop there (*Front Door* is for the walls of rooms) would show as a second door.

### Placed freely

Since 0.42 furniture stands where it would really stand: a shelf flush against a wall, a table turned
to the room, a chest set askew. A prop with a 3D model **turns freely**, by any angle, unless it
belongs to a grid: buildings and blocks, doors and windows, wall pieces and what hangs on walls
(anything with *Snap to*), seats, beds and workstations (a spot someone walks to, sits, lies or works
at), counters, decks, ladders and farm plots keep their **quarter turns**, so that characters still
find their spots. Containers (chests, barrels) turn freely: E opens them from the tile in front.

- **Placing and dragging**: a prop that turns freely and scenery without *Snap to* go where the pointer
  is, to the pixel; characters, items and what keeps the grid go on tiles as before. **Shift** places
  or drags anything free, **Ctrl** on whole tiles, **Ctrl+Shift** on half tiles.
- **Turning**: **R** 15 degrees, **Alt+R** one degree, **Shift+R** back; a quarter for what keeps the grid.
- **Exact numbers**: the Inspector of a placed thing or piece of scenery has **Feet x** and **Feet y**
  (world pixels: a tile is 32) and, for one that turns freely, **Angle** (degrees). Each change is one
  step of the history.
- **Commands** (the command palette, AI agents, editor scripts): `map.put X Y` puts the selection's
  feet there, `map.angle DEGREES` turns it to an angle, `map.turn [DEGREES]` turns it further; X and
  Y in tiles where a whole number is the tile's middle, a fraction is free (`map.put 12.3 7.9`) and
  `NNpx` is world pixels; `map.place`, `map.scenery` and `map.move` take fractions too.

### Along a line

Since 0.43 the Place tool puts a prop down **along a line**: rock faces of cliff pieces, a fence across a
field, a hedge along a road. Pick a prop, switch on **Along a line** in the panel, then drag from one end
of the line to the other: the pieces it will place show where they will stand while you drag, at the angle
they will have, and letting go places them, all of them one step of the history.

- **Corners in one go**: click instead of dragging. Each click sets a corner; the line so far and the
  pieces show, with a fainter part from the last corner to the pointer. A **double click** sets the last
  corner and places the whole line (or **Enter** places the corners set so far), all of it one step of
  the history. **Backspace** takes the last corner back, **Esc** lets go of them all. A press let go
  within a few pixels of where it went down is a click; anything longer is a drag.
- Each piece is **turned so its long side follows the line** (the long side of its hitbox) and its middle
  stands on the line; **R** turns them further (180 degrees: the other face out). A prop that keeps
  quarter turns (anything with *Snap to*, a block or a door, such as the fences and hedges) runs **along
  rows and columns**: a slanted line is held to the row or the column it runs along most (each part of a
  line with corners from the corner before), so the pieces stand in a straight row instead of a
  staircase; the preview shows the held line, and the status says so when it was held. Pieces made for
  slanted lines (cliff pieces) turn freely and follow any angle.
- **Spacing**: how far apart the pieces stand at most, in tiles; 0 is each piece's own length. The pieces
  are spread evenly from one end to the other, so the row ends at both ends without a gap (they come a
  little closer when the line isn't a whole number of pieces long).
- The ends go on half tiles, so two lines meet exactly at a **corner**; **Shift** puts them anywhere. At
  a corner the two rows meet at their middles: deep pieces overlap inside the corner and leave a wedge
  open outside it, which a corner piece (or a rock) covers.
- What is placed is scenery or objects as Place chooses it; the pieces stay selected, to move or delete them
  together.
- **Command** (the palette, AI agents, scripts): `map.along prop ID X1 Y1 X2 Y2 [X3 Y3 …] [STEP] [turn
  DEG] [scenery|thing]`: more points make corners (an L in one step), an odd number left over is the
  spacing (tiles, or `NNpx`); points as `map.place` reads them. At most 500 pieces a line. A prop that
  keeps quarter turns is held to rows and columns there too, and the answer says *held to rows and
  columns* when a point moved. Agents also
  have it as `place_objects {along}` ([AI agents](13-ai-agents.md)).

**Blocking**: a turned prop stops characters by its true, turned footprint; for finding a way it
takes every tile whose inside (2 pixels in from the edges) that footprint overlaps, as an upright
one does, so a shelf turned a little against a wall takes the tiles it stands on and no more. In the
game it is drawn, lit, shadowed, outlined under the pointer and clicked as it stands. Structures keep
the angles of what is in them; copying and pasting do too.

A **scatter set** is brushed on: its props at random, keeping their spacing (*Forest*, *Rocks*,
*Wild plants*; [Definitions › Scatter sets](05-database.md#scatter-sets)); *Brush width* sets its size. A set that stands
*against walls* (since 0.46: *Clutter before houses*) dresses only the walls of the buildings under the brush, doors left free.
Each click or stroke is one step. Scenery is selected like anything else (a click, a box with the
Select tool) and deleted with **Delete**; *Make interactive* in its Inspector turns a piece into an
object (a name, events, states), *Make scenery* an object back into scenery. With *Blocked tiles*
on in the map's bar, solid things show what they block (red; yellow: low).

### Building walls, rooms and houses

The **Build** tool (**B**) puts up walls, rooms, houses and roofs by dragging, and doors and windows
by clicking. Its left panel picks the mode, the wall and the rest:

- **Walls**: drag, and the wall follows the mouse along the tile edges, round corners too (with
  **Shift**: a straight line from where the drag began). Thin walls and fences (the `*_thin`
  walls, *Fence section*) stand on the edges, north-to-south runs are the same wall turned a
  quarter (corners meet by themselves); thick walls (a town's stone wall, a hedge) fill the tiles
  the mouse passes. Pieces that stand there already are kept. **Right-click** a piece to take it
  away. The whole drag is one step. *Door in the middle* (since 0.41; *None* by default) puts that
  door into the middle piece of the wall just dragged: a wall between two rooms with its door, in
  one drag.
- **Room**: drag the floor. It is painted with the chosen *Floor* material and gets its back walls
  (north and west), open to the viewer like the example's interiors, or with *Walls on all four
  sides* all four, a doorway left in the middle of the south wall. *With a roof* puts a roof over
  it (the *Roof* mode's kind and look). With all four sides (since 0.41) *Door in the south wall*
  puts a door there instead of the doorway (*None* closes the wall), and *Windows on the outer
  walls* puts that window on its north and west walls where they face outside (one every three
  pieces), so a room of a house is drawn in one drag: four walls, its floor, its door, its windows. **Round** (since 0.40) paints the floor in the **ellipse**
  inside the dragged rectangle (a circle when it is square) and stands a **round room** on it: a
  ring of the chosen wall's look, 16 px thick and as high as the wall's block, with a doorway
  to the south and no roof (the two switches *Walls on all four sides* and *With a roof* are left
  out). Rooms of one size and look share one prop (*Round room of Stone wall (12x12)* in the
  Definitions; its form changes the wall's thickness, the doorways and the windows, see
  [Definitions › Props](05-database.md#props)). In play the pieces of the ring in front of the
  hero go down to a kerb as the straight walls do, and the doorway lets the hero through.
- **House**: drag the footprint, pick a *Look* (any building prop) and the *Storeys* (1 to 3: each
  further one 48 px higher, with windows of its own). A new building prop is made in that look, as
  big as the rectangle (its door in the middle of the front, windows along the walls, a chimney
  when the look has one) and placed there; the prop's form changes its doors, windows and roof
  ([Definitions › Props](05-database.md#props)). A project without a building of its own (a new
  game) lists the **asset library's houses** under *Built like* (and *Roofed like*) instead
  (since 0.36.2): a click takes one into the project, with what it needs, as the look (one step
  of the history), and the drag builds at once. **Drag a house against another one** (or
  start the drag inside it) and it becomes a **wing** of that one: as high and in its look, the two
  props are *joined* (*Joined to* in their forms), and where a ridge points into the other house its
  roof runs on until it meets that one's: an L- or T-shaped house under one roof. Each is still a
  prop of its own (its own hitbox, drawn in front of or behind characters by it); a placed house
  that others use as well gets a copy of its own first. **Round** (since 0.40) builds a **tower**
  in the ellipse inside the dragged rectangle instead: a round wall in the look's walls, a
  **Roof** of *Cone* (the default), *Dome* or *Flat*, a door to the south and windows about every
  80 px of the wall (three to eight), no chimneys. A round house is never a wing and is never joined to
  its neighbours; a **tower of two storeys** (*Storeys*) has two rows of windows.
- **Roof**: a roof alone (building props with *Roof only*) over walls you built, in the chosen look
  and kind (gable, hip, shed, flat), as high as the tallest wall under or beside it (else the
  chosen wall). *Draw* says how: **Rectangle** (drag: a roof at once), **Paint** (paint its tiles
  by hand, any shape: an L, a T, a cross; a drag that starts on a marked tile clears, right-click
  clears one) or **Inside walls** (click inside a house of walls: its tiles and those of its
  walls are marked). **Build roof** (or Enter) cuts the marked tiles into rectangles, biggest
  first, and roofs them joined, each smaller part's ridge pointing into the bigger part it meets,
  so their roofs run into each other in valleys. It doesn't block the way; in play it fades out
  like anything else in front of the hero, so the hero stays visible inside.
- **Doors**: click a **house's wall** to put a door or window there (the house's own door and
  window pictures and heights, else a window's top level with a door's; a window clicked high on
  the wall sits that high: an upper floor's), or click a
  **wall piece** to put a *Door* in its place (a door prop placed as an entity, so it opens in
  play), a *Gap* (a doorway, the piece taken away) or a *Window* on it: the window chosen in the
  panel (*Window*, *Leaded window*… see *Windows* below) goes on the face of the piece the pointer
  is on, in its middle, turned to face east on a west wall; the piece stays. (A wall piece with a
  window painted in, where a project has one, takes the piece's place instead.)
  **Right-click** a house's door or window, a door put into a wall (the wall piece comes back) or a
  window on a wall piece to take it away. On a **round** house or room a click puts the door or
  window where it was clicked **by its angle round the wall** (0 degrees is south, 90 east: *Angle
  round the wall* in the prop's form); a round room's door is a doorway through the ring and its
  windows go on the inside (a click on the roof of a tower says *that is the roof: click a wall*).
  The doorway of a round room is 48 px wide at first (64 on an even width of the room: a hero standing in the middle of the tile on either side walks through it straight); one that
  is no whole tile wide and does not line up with a tile column is walked through with the keys but
  not by a click on the other side, so make it two tiles (64 px) wide where the hero is to click
  through. With a floor, the room's tiles at the doorway and the one in front of it outside are
  floored whole, so on a map whose ground is *Darkness* (the interiors' usual look, solid) the
  hero can walk out through it. The ground further out stays solid: free the tiles where an exit
  portal stands with the Collision tool (*force walkable*), as the example's *Wizard's tower* does.

- **Level** (since 0.41): click a room's floor where a stair is to go, *Up* or *Down*: a new map
  is made as the level above or below (named in *The new level's map name*, else after this map with
  `_upper` or `_cellar`), as big as this one, its room as big as all of this map's rooms together in
  the same wall and floor (windows on its outer walls going up, the chosen *Window*; none below
  ground), lit *Indoors* like this one. A stair joins the two (*Stairs up* here, *Stairs down* there,
  or the other way round; taken from the asset library when the project lacks them), each with a
  portal on it to a spawn beside the other's (`to_NAME` / `from_NAME`), so the hero goes up and down
  with the usual short fade. Going up takes two tiles of floor north of the click (the stair's
  flight). This map's part is one step of the history; the new map is written at once (as *New map*
  is); `map.delete_map` takes it away again.

Each wall, floor, house, roof and door is one step of the history, the building props it made or
changed included. To keep what you built as a piece to place again, select it (a box with the Select
tool, or **Alt+drag** a region) and use **Save as structure** in the Inspector. Editor scripts:
`maptool build`, then `mapbuild walls [WALL] [door=DOOR] | room [WALL|-] [FLOOR|-] [all] [roof] [round] [door=DOOR] [window=WINDOW] | level up|down [NAME] | house
[LOOK|-] [STOREYS] [round] [cone|dome|flat] | roof [LOOK|-] [gable|hip|shed|flat] [paint|fill] | doors door|window|gap
[PROP] | make | clear`, then `mapdrag X1 Y1 X2 Y2` or `mapclick X Y [right]` (tiles). The commands
`map.house X Y W H LOOK|- [STOREYS] round [cone|dome|flat]` and `map.room X Y W H WALL|- FLOOR|- round`
build the round ones without the pointer; `map.walls WALL X Y X Y… door DOOR`, `map.room X Y W H
WALL FLOOR all door DOOR window WINDOW` and `map.level X Y up|down [NAME] [window W] [wall W] [floor F]`
the rest.

![The Build tool's Room mode with its Round switch: a round room and a round house under a cone roof, dragged on a new map](../images/editor-round-build.webp)

The example's *Wizard's tower* (since 0.40) is one: a round house at the southern edge of Emberbrook with a cone roof, whose door (on its south side, set 10 px into the wall: an opening with a straight plank door at its back) leads through a portal to a round room on the ground floor, where a *Front Door* stands in the doorway and leads out again (E or a right-click on it) and, up its stairs, to a second one and, since 0.41, up another stair to a third, *Aurelian's Study* (the maps `wizard_tower`, `wizard_tower_upper` and `wizard_tower_top`, lit *Indoors* by their candles; the props *Wizard's tower* and *Wizard's tower, ground floor* / *upper floor* are in the starter library too).

![The wizard's tower in Emberbrook by day](../images/game-wizard-tower.webp)

**Rooms** are drawn open to the viewer: a thin wall along the north and west sides of the floor,
nothing in front. The starter library's thin walls (*Grey stone wall (thin)*, *Plaster panel
(thin)*, *Timber frame (thin)*… and their *thin, north to south* versions; since 0.43 *Ship's side (thin)* and *Ship's side with a porthole (thin)*, dark planking between ribs for a cabin or a hold below deck) stand on a tile's edge:
the north wall's pieces on the bottom edge of the tiles above the floor (a row along them), the
west wall's on the right edge of the tiles left of it (they snap to 8 px: place them at the tile's
right edge). Fill the tiles behind them with *Black void* (flat, solid). The example's interiors
are built this way.
**Windows** are put on a wall, whatever it is made of: the starter library's *Window* (four panes
in a wooden frame with a sill), *Leaded window* (small diamond panes), *Stained-glass window* (leaded
glass under a round arch in a stone frame, taller, for a chapel or a hall) and *Shuttered window*
(green shutters open on both sides) are 3D props without a wall of their own, so the wall piece they
hang on shows all round them (since 0.37 each is a painted picture of the new look on a thin board, a picture for day, dusk
and night: library content). Place one as scenery with one click on a **wall piece's tile, or on the floor tile in
front of it** (south of a north wall, east of a west wall): it goes on the wall's face in the middle
of that piece, its sill 14 px above the floor (the stained glass 8 px), facing south on a north wall
and turned to face east on a west wall; the ghost shows where it goes. Where a click could mean
both (a room's corner) **R** (or *Turn*) picks the wall: facing south the north wall, facing east
the west wall; **R** with a placed window selected moves it to the other wall of its corner (else
it turns where it stands). It works on whole-tile wall blocks too, and the Build tool's *Doors*
mode puts them on the walls it builds (above). A window is drawn right after the wall it lies on,
behind whoever walks in front of it, and blocks nothing. **By the hour** its glass changes: clear
by day, glowing with the evening sky at dusk (18:00 to 21:00), dark at night (21:00 to 6:00; states by the clock,
[Definitions › Props](05-database.md#props)); by day and at dusk a soft light falls into the room
in front of it (seen where the map isn't *Always bright*), at night none. The example's interiors
(the chapel too) are lit *Indoors* for that ([Inside a building](#inside-a-building)): their
hearths, ovens, the forge, candle stands and wall torches light them at night. On
a wall that is **cut down** in front of the hero (an inner wall between the hero and the viewer) a
window goes down with it: it isn't drawn while its piece is a stub (its light stays) and is back
once the hero steps out from behind the wall.
**Torches** hang on walls the way windows do (since 0.36.2): place *Wall Torch* with one click on a
wall piece's tile or on the floor tile in front of it, and it goes on the wall's face in the middle of
that piece, facing south on a north wall and turned to face east on a west wall (**R** picks the wall at
a corner). A **house** takes it the same way on its **south** and **east** walls (the two the view shows):
click the tile in front of the wall or the row of the house just inside it, and it hangs where you clicked
along the wall, on the tile's middle (a house's west and north walls are not offered, nor round towers or
a roof alone; a wall piece under the click goes first). It gives light a little in front of the wall,
doesn't block the floor, its *out* state is burnt out, and like a window it goes down with a wall piece
that is cut down in front of the hero (its light stays). **Shift** while clicking puts it where the pointer
is instead. What hangs on a house is drawn on the wall as it stands there (since 0.46): out with an upper storey that
stands over the street, and with a wall that leans or bulges; its place on the map stays the one on the wall's line.
**Shop signs** (*Tavern Sign*, *Bakery Sign*, *Smithy Sign*, *Apothecary Sign*, library content) are
hanging signs: an arm comes out of the wall and the board hangs under it, above head height, with its emblem
on both faces. They hang on walls as the torch does: with the **Place** tool one click on the tile in front of
a house's south or east wall (or of a wall piece) puts the plate on the wall, turned to come out of it, at the
clicked tile along the wall; move it along the wall until it is clear of the windows. The board is at a right
angle to its wall, so the view shows one of its faces at a slant either way: on a south wall the face looking east,
on an east wall the face looking south, both with the emblem. A placed sign is selected by the ground under it or
in the Outliner, not by its board.
E or a click on a shop sign (starter library content, no engine feature) says the name written on it: the placed sign's
*Text* in the Inspector (the *Tavern Sign* of the example's village says *The Copper Kettle*, the one at the dock tavern
*The Drowned Anchor*), so a creator who places a sign gives it a name without scripting; the definition's one *Interact*
event runs `read_placed_text()`, as the *Sign* and the notice board do. A sign with no text says nothing.
**Lights to put out and light again** (0.41, starter library content: props with an *out* state and an
*Interact* event, no engine feature): E or a click on a *Candle Stand*, a *Wall Torch*, *Candles on a table*,
*Three candles on a table*, a *Fireplace*, a *Brazier*, a *Wall lantern* (its panes go dark) or a *Candle ledge*
(its candles lose their flames) puts it out (its *out* state: no light, no flame) and
lights it again; at a *Kitchen Hearth*, a *Bread Oven* or the *Forge* E asks whether to use it, put the
fire out or leave it, and lights an out fire again. A torch or a table's candles put down as scenery
can't be put out: *Make interactive* in the Inspector turns it into a placed prop (the same prop on the
same spot and facing), the example's houses and the library's floor plans have theirs placed that way, so every
house can go dark ([Lamps inside](#lighting)).
**Fences** work the same: *Fence section* runs east to west on a tile's bottom edge, and north to
south it is the same section turned a quarter (**R**, or what the **Build** tool's *Walls* lay along
a north-south edge). Every section carries a post at both ends, shared with its neighbour: runs end
on a post and corners need nothing more. A fence blocks the tile on its north or west side, so leave
a row and a column free inside an enclosure along its south and east fences. The library's *Fence,
vertical*, *Fenced flower garden*, *Animal pen* and *Graveyard* structures are built this way;
*Fence section (north to south)* is the older piece standing across a tile's middle.
**Wares** lie on counters: the starter library's *Wares* props (*Wares: loaves and rolls*,
*Wares: potions and vials*, *Wares: tools and seeds*… three to six things each, built by the figure
kit from the items' models) are placed as scenery **on a counter's tile** (they snap to the tiles
as the *Counter* does) and their things lie on its top, in front of whoever keeps it. **R** turns
one a quarter, so the same wares look different on another tile. They do nothing: nobody picks
them up, the pointer doesn't frame them, they don't block walking, and E or a click across the
counter still reaches the keeper; leave the tile in front of the keeper free all the same. The
*on a stall* ones (*Wares: trout on a stall*, *Wares: a loaf and a pie on a stall*) sit at a
market stall's height: place them with **Shift** (off the grid) on the stall's front edge.
**Candles on a table** and **Three candles on a table** (0.41, starter library) are the same kind of
scenery at a table's height (the *Tavern table*'s top): candles in brass dishes whose flames glow, and
a candle's flickering light (4.5 tiles) that lights the table and the room round it. Place them
with **Shift** on a table's top, beside what lies there (the example's tavern and harbour tavern
have them on every table). Scenery
whose 3D model is raised off the ground (wares, things on a table) **stands on** the counter or
the 3D prop under the middle of its hitbox and follows it: when the hero stands behind a counter
and it is cut down to a stub, its wares lie on the stub; when a stall turns see-through over the
hero, its wares fade with it. What reaches below a block's top (a window on a wall's face) lies on
its face, not on its top: it goes with the block while the block is cut down. Nothing needs
setting for this.

AI agents place them with `place_objects`, `scatter` and `erase_objects` ([chapter 13](13-ai-agents.md)).

## Maps from older versions

Maps are read when R(ust)PG 0.45.0 or later wrote them (map format 5). A map of an earlier version
is refused with one message, as its project is ([Older projects](01-getting-started.md#older-projects)).

## Collision

What blocks movement comes from the painted ground (*Solid* and *Low* materials, by their cells)
and from solid scenery, objects and characters (by their hitboxes). The **Collision** tool (C)
overrides it per tile: the **left button** paints *force solid*, the **right button** *force
walkable* (a gap in a wall of scenery, a bridge over painted water), **Shift** goes back to the
ground's own rule. *Blocked tiles* in the map's bar shows it all over the map (red: blocked,
yellow: low, green: opened by hand). A thin wall or fence along a tile's side shows as a thick orange
line on that side (since 0.41): as in the game, its tile is walked and only the step across the line
is blocked; the agents' `get_map` lists these edges and the schedule check walks round them the same
way ([AI agents](13-ai-agents.md)).

### Low and high obstacles

Solid things come in two heights. **High** ones (walls, tree trunks, statues, market stalls) stop
walking, arrows, bolts and the sight of enemies. **Low** ones (fences, rocks, mushrooms, water,
tables, barrels, chairs) stop only walking: the player and the archers in the game shoot over them,
and enemies see across them. Which materials are low is set per material (its form's *Walking: Low*), which props are
low per prop (its form's *Low*, also for their
scenery); everything solid is high unless it is marked low. With *Blocked tiles* shown, low cells
and hitboxes are yellow, high ones red, and a tile painted *force solid* with the Collision tool
counts as high.

## Copying, cutting and pasting regions

With the **Select** tool, **Alt+drag** selects a rectangle of tiles (anywhere, also over things);
a yellow frame shows it, and the Inspector says how big it is and what stands in it.

- **Ctrl+C** (*Copy* in the Inspector) copies it with its ground: the painted ground, the scenery and
  the characters, objects and items whose feet stand in it, and the blocked tiles (zones are not
  copied).
- **Ctrl+X** (*Cut*) copies it and empties it; **Delete** (*Empty it*) only empties it.
- **Ctrl+V** puts it down with its north-west tile under the pointer (the map's right-click menu:
  *Paste here*), as one step of the history. A pasted region replaces the scenery in its rectangle,
  so trees don't stand in a pasted house. Pasted things keep their events; named ones get a free
  name (`guard` becomes `guard_2`). The pasted region is selected, ready to be pasted again.

The clipboard stays when you open another map, so regions move between maps. Things selected by a
click or a box are copied without the ground under them. The region's Inspector also has **Save as
structure**.

## Structures

Structures are ready-made pieces placed with one click: houses, wall and fence pieces, rooms,
ponds, groves, a plaza, a market row, and a piece of each landscape: a *Frozen pond* and a
*Snowy grove*, an *Oasis* and a *Desert ruin*, a *Cave chamber* and a *Crystal grotto*, a *Mine entrance in a mountain's foot*, a *Swamp
pool* and a dungeon's *Collapsed hall*. A structure paints ground, places scenery, sets collision
overrides (e.g. a walkable door) and places its objects (a shop's sign and barrel, a room's chest).
Tiles it marks *clear* lose the map's scenery first, so no tree stands in a room.

**Placing**: **Place** (N), *Structures* in its panel (searched, with their pictures). Pick one: it
follows the pointer half see-through as it would land (its ground, scenery and things, drawn as in
its own tab, with its outline), and a click places it with its middle there. Each placement is one
step.
Placed structures are ordinary ground, scenery and objects.

**A house of the Build tool** (since 0.36): the *House* mode's panel has **Save a house as a
structure**: the house (the one built last first, a house of several wings as one), a name and *With
the ground*; it saves the tiles under the house and its wings with its walls, roof, doors and windows
and what stands on them, and the structure's tab opens. Editor script: `mapbuild save NAME…`
(`mapbuild save house=PROP NAME…` for another house of the map).

The starter library's **Presets** (category; since 0.36) are structures that bring several things
at once: *Market trader with stall* is a merchant with her shop behind a produce stall, a crate and a
barrel. *New…* › Structure › *as one of the asset library* brings the structure with the character,
her shop's items and the props; placed on a map, she trades from behind the stall in play.

**Capturing your own**: select what should be in it (a box with the Select tool, or **Alt+drag** a
region of tiles), then **Save as structure** in the Inspector: a name, and *With the ground* (untick
it for things that should stand on any ground, a market stall, a camp). Its ground, the scenery and
things standing in it and its blocked tiles become the structure; with the ground, placing it
clears the area's scenery first.

**Editing a structure**: its tab (*World › Structures* in the Project browser; *New…* › Structure
for a new one) is the structure itself as a small map, drawn as in the game, with every tool of a
map but Zones: paint its ground, place and move things, build walls and roofs, set blocked tiles;
**R** turns. Its own tiles start at 1, 1; the tiles around them are room for what hangs over its
edge. What is done there is a step of the history like any change of a definition, and the
structure's pictures follow. The Inspector shows its size (*Resize*) and what is selected.

The example has 35 structures (pieces of nature and the buildings of the village); the starter
library adds town houses, a brick shop, a watchtower, city walls, fences, hedges, a plaza, a market,
a canal, a campsite and dungeon rooms, corridors and a prison cell. Their buildings are building
props (*Stone house*, *Thatched cottage*, *Timber-framed hall*, *Chapel*, the library's *Town house
(blue roof)*, *Brick shop* and *Stone watchtower*, whose windows light up at night by themselves:
[Lighting](#lighting)), the lookout tower the *Watchtower* model, the dungeon rooms standing walls with torches
hung on them, their trees the painted tree props.

## Map settings

Select nothing (Esc) and the Inspector shows the map's settings.

### Lighting

| Setting | Effect |
|---|---|
| **Always bright** | The default: no darkness. Its *Darkness* and *Night colour* aren't used (the editor hides them). |
| **Outdoor (day & night)** | Bright by day, darker at night by the map's *Night darkness*, with warm dusk and dawn, towards its *Night colour*. The game shows the time of day. |
| **Dark (dungeon, cave)** | Constant darkness; at 100 % only light sources show anything. |
| **Indoors** | The inside of a building (since 0.41): no sun and no sun shadows; a dim fill (16 %) where nothing lights, daylight through the windows by the hour, lamps and fires. Its *Darkness* and *Night colour* aren't used (the editor hides them). Its rooms' near walls are drawn low ([Inside a building](#inside-a-building)). |

#### Inside a building

A map lit **Indoors** (since 0.41) is the inside of a building, and its walls make **rooms**: a room
is floor closed all round by wall pieces (props drawn as blocks at least 40 px high, thin or whole)
and doors, found by itself when the map is entered and again when its walls change. One gap to the
map's edge and it is no room. What the view looks at from the south-east hides behind a room's
**near walls** (its south and east walls, and an inner wall with a room north or west of it): those
are drawn as a low course (6 px) that shows where the wall runs, and what hangs on them (windows,
torches) isn't drawn. The far walls (north and west) stand whole. An **inner wall** (a room on both
sides) of a room the hero isn't in stands whole too (since 0.41), with what hangs on it, so the
rooms beside the hero's read as rooms; it goes down to its low course while the hero is in the room
behind it, and stays low wherever it would cover the floor of the hero's room or something the
pointer can use (someone, a chest, a lever); what is left standing of it shorter than two and a half
tiles beside a piece that went low (a corner pillar, the end of a wall the rest of which went low) goes
low too, so no lone stub stands among low walls (a short wall with nothing low beside it, between a door
and a corner, stands). The change comes at once as the hero steps through a
door (no easing), and a wall that would hide the hero is cut down as outside.
A door that is the way out (in a portal *left by its door*, [Objects and zones](04-objects-and-zones.md))
stands whole in its low wall, to be seen and clicked; the starter library's *Door* and *Front
Door* are 3D models (a frame filling the wall's thickness and height, a leaf that swings open)
that turn to fit a wall running either way. The editor draws the walls the same way; *Walls whole*
under **Layers** stands them up to build them.

**Light inside:** no sun shines and nothing casts the sun's shadow. Where nothing lights it a room
has a dim fill (16 % of the light), so its corners are dark. **Windows** let in the day: a prop
whose *Lets in light* (`window`) is above 0 (the library's windows: *Window* 1, *Leaded* 0.9,
*Stained glass* 0.6, *Shuttered* 0.5) lights its room by day as much as its windows let in
together (at most a third), a band of sky light falls on the floor in front of it, and where the
sun stands on its outside a **patch of sunlight** shaped like the window (its mullions in it)
falls through it onto the floor (and a little up the far wall), moving with the hour (in the
morning from the east, in the afternoon from the west) and warm at dusk; rain dims it, at night
the windows give nothing but a hint of moon. Lamps, candles and fires light it as on any map.
With *Shadows* on (Options › Graphics) the nearest one or two lamps or sunlit
windows to the hero cast shadows of what stands in their light (a lamp's from just over its top,
so the lamp itself casts none). No rain or snow falls inside; the map's own *Weather* is the
weather outside its windows (rain dims the daylight and is heard, softer). A **round room** (a
building with a *Round room's wall thickness*) is a room too: what its ring of wall closes is one
room whatever its doorway opens on, and its windows (openings with a sill) let in the day as a
window prop of strength 1 does (since 0.41: the wizard's tower's floors take daylight through theirs).

**Walking through doors:** a click's route (left or right button) goes through a closed door that
isn't locked, and the door opens as the hero comes to it and stays open (a locked one is gone round,
or opened with E; the way-out door is used, not walked through). A right-click on someone or
something ends the walk on its side of a wall: someone lying in a bed against a wall is reached
from the room the bed is in, not from the tile beyond the wall. A click lands on a thing where its
picture is: the floor beside a tall thing (a stair, a bookshelf, a door) is floor, even where the
rectangle round the thing's picture reaches over it. A click on the face of a wall standing whole
lands on the floor at its foot, in the room the view sees, not on the floor of the room hidden
behind it.

**Rooms, doors and levels in the example** (since 0.41): Emberbrook's houses are divided by thin
walls into rooms with *Door*s between them (a bedroom off the main room in the elder's, the old
stone house, the farmhouse, the mill and Oswin's cottage, a back room in Finn's cottage and
Tilda's shop (her bedroom: at night she sleeps in its bed), Bram's kitchen and bedroom behind the bakery's shop, Wren's bedroom behind the
apothecary's, the smithy's bedroom and store either side of the forge, the Copper Kettle's kitchen
behind the bar), each lit by its own windows or candles, and the people's days lead through those
doors. A level is a map of its own, joined by a stair with a portal on each side: the Copper
Kettle's **cellar** (a stair behind the bar; kegs, barrels and a store room locked with Greta's
keys) and the farmhouse's (sacks and barrels by candlelight) have no windows, only lamps; the
wizard's tower has a third floor (*Aurelian's Study*, up a stair from the second); and the *Grey
Heron* at Brindle Cove has a hatch on its deck down to a low cabin below deck. The chapel has a
**sacristy** (since 0.41): the north end of its east wing behind a door beside the altar, with the
vestments chest, a shelf of registers and a table of candles, and a door on to Brother Ansel's room
south of it, where his bed now stands. The Build tool's
*Level* mode makes such a level in one click, the interiors check in Problems finds a room
without a way out, a window on an inner wall or a stair without a way back.

**Floor plans** (since 0.41, starter library content): whole furnished insides as structures in the
category *Floor plans*, to stamp onto an interior map and change: a cottage (`plan_cottage`), a town
house (`plan_town_house`), a farmhouse (`plan_farmhouse`), a shop with the keeper's quarters
(`plan_shop`, `plan_apothecary`), workshops (`plan_smithy`, `plan_bakery`), a tavern and its inn
floor (`plan_tavern`, `plan_inn_rooms`), a chapel with its sacristy
(`plan_chapel`), a tower room (`plan_tower`), a warehouse with its office (`plan_warehouse`) and a
manor (`plan_manor`: hall, study, kitchen, parlour and two bedrooms). A second plan of each kind
(`plan_cottage_b` with a bed behind a curtain, `plan_town_house_b`, `plan_farmhouse_b`, `plan_shop_b`,
`plan_apothecary_b`, `plan_smithy_b`, `plan_bakery_b`, `plan_tavern_b` with its kitchen through a
doorway, `plan_inn_rooms_b` with a corridor and four guest rooms, `plan_chapel_b`, `plan_tower_b` the
tower's upper floor, `plan_warehouse_b`, `plan_manor_b`) and two cellars without windows
(`plan_cellar`, `plan_cellar_b`, with a stair up) came in a later part of 0.41. Each is divided into rooms with
doors, windowed and lit, without people, names, locks or anything in its chests; the map they go on
is lit *Indoors*, and a portal *left by its door* in front of the front door makes it the way out (a
cellar's or an upper floor's way out is its stair). The south wall runs along the plan's last row: stamped
against the map's foot or solid ground, the floor before it stays walkable.

Light comes from props (per state, so a lamp can be lit or off; as scenery too), characters, items (a lantern in the hand, a torch on the ground), any placed entity, and
the player's equipped light. Each light has a radius in tiles, a colour, a strength and optionally a
flicker. A light lies on the ground around a point: by default north of a prop by two thirds of its
picture's height, a little north of a character's feet; *Its place (east, south)* (since 0.36) puts
it elsewhere, in pixels from the place of what carries it (a lantern on a post's arm, the hearth
at the back of a range). A prop's states can follow the clock (*By the clock* in its states,
[Definitions › Props](05-database.md#props)): the windows' glass and their light change at dusk
and at night by themselves. **Lit windows** (since 0.36.2): the windows of buildings (props
*Built from walls and a roof*, their openings with a sill) glow warm from inside as the world
darkens, from dusk on and fully from 21:00 until the house goes to bed (they fade from 23:30 and
are dark from 0:30 until the next dusk) on an *Outdoor* map, always on a *Dark* one,
never on an *Always bright* one: the pane shows its clear glass turned to lamplight (stained
glass glows in its own colours) with its frame dark against it, untouched by the darkness where
it is seen (a person or a roof in front of it covers it; while the house turns see-through over the
hero, in its doorway or behind it, its panes fade with it), and a pool of warm light falls on the
ground in front of it, out from the wall by the height of the window (left out where a building hides that ground in the view, so a window
on a far wall doesn't light its own roof). Nothing is
placed for it: where each window is comes from its opening (wall, place, size, sill) and from how
the building stands and is turned, so it moves with the window. A house nobody lives in stays
dark: untick *Windows lit at night* in its *Building* section ([Definitions ›
Props](05-database.md#props)). **Lamps inside** (since 0.41): once the hero has been inside a
building (the map its door leads to: a *Portal* or *Transition* zone in its front wall's row or
the tile before it, the nearest building's when two stand close), its windows follow the lights
in there as the hero left them: with every lamp, candle and hearth out (props with a light in
their state; scenery that has a light, as a *Wall Torch* placed as scenery, can't be put out and
keeps it lit: the example's and the floor plans' torches are placed props, which E puts out) its windows stay dark at night, and they glow again once a light is lit and the hero
has seen it. A house with more floors (an upper floor, a cellar: maps lit *Indoors* that the stairs of its door's map
lead to, since 0.41) stays lit while a light burns on any floor the hero has been on. A lamp whose state follows the
clock (a state with *Hours*) lights the windows outside at its hours, without the hero going in again; a floor the
hero has never been on doesn't count. This is kept in the save game. A building never entered, or whose door leads
nowhere *Indoors*, glows by the hour as above. The *Window glow* prop (an invisible light placed by hand beside a
window, which older projects use) is still in the library; on a building with lit windows it
would glow twice. An interior lit *Outdoor* is light by day and gets darker at night
like the world outside (the example's houses until 0.41, now *Indoors*: a room is dark at
night where no light reaches, with a candle stand by the door, the beds and the tables, a wall
torch where people work, the hearth or the oven). The *Night colour* (since 0.36.2, a colour well
beside *Night darkness*) is what an *Outdoor* map's unlit places turn to at midnight with the
darkness at 100 % (less darkness stays between it and the day): moonlight, a deep blue, unless
the map says otherwise, which keeps a village readable at night; nearly black suits rooms, where
no moon shines in (the example's interiors: `#05050a`, a room is nearly black at night where no
lamp reaches, the faintest cool tint left so the lit area's edge isn't cut hard). A room without
windows (a cellar, a crypt) is *Dark*, dark by day too; *Dark* and *Always bright* maps don't use
the night colour (the editor hides the field there). **Light** in the map's bar (with the hour beside it) shows darkness and lights in the
editor, and the states props show at that hour.

**The sun** (the world is drawn in three dimensions): on an *Outdoor* map it goes round with the clock, rising in the east at 6, 50° high in the south
at noon (its shadows falling beside what stands, as the pictures always had them), setting in the
west at 20, its light warmer and its shadows longer
near the horizon; by night the moon casts a faint shadow and the darkness, the lamps and the lit
windows are as described above. Lamps and torches light the faces of what stands near them that
are turned to them, and less the ones turned away. **The sun stands still** (a tick under the
lighting) keeps it where the engine's pictures always had it, high in the west-south-west with the
shadows falling east as long as they always were, at every hour (the day and the night still follow the clock); maps that don't
follow the clock (rooms, caves) always have that light. How soft the shadows' edges are is the
project's (*Shadows' softness* on the *Look & feel* page: 1 as drawn, 0 sharp, up to 3 hazy).
A faint dark patch under figures, props, items and walls grounds them beside the sun's shadow.
Players can switch the shadows off (Options › Graphics › *Shadows*); the patches ground what
stands then, at their full strength.

![The example's square drawn in three dimensions at 7, 12, 18 and 23 o'clock](../images/game-3d-day.webp)

![The village with Light on at 22:00](../images/editor-lighting.webp)

The clock itself is set on the *World* page (day length, the hour new games start at); see
[Gameplay › Time of day](09-gameplay.md#time-of-day).

### Weather

*Clear*, *Rain*, *Snow* or *Fog*, with a *Strength*. Rain falls in streaks with splashes, darkens
the map a little and plays a rain sound (players set its loudness with *Options › Sound › Ambience
volume*); snow drifts down; fog drifts over the map in soft clouds. Particles are drawn over the lit
scene, dimmer at night, with lamps showing through. **Weather** in the map's bar shows it in the
editor. The *Set weather* action and the scripts `set_weather` /
`set_map_weather` change it during the game; the change is kept in save games.
Rain puts out [fires](09-gameplay.md#burning) on creatures and things after a round (since 0.46); snow and fog don't.

**Wind** (since 0.42): which way it blows (*Blows toward*, degrees on the map: 0 north, 90 east,
180 south, 270 west) and its **Strength** (0 calm, 0.25 a breeze, the default, 0.6 a strong wind,
1 a storm). It drifts and ruffles the water (still water nearly a mirror when calm, choppy with
white caps in a storm), sways the trees and bends them in a storm, slants the rain and drives the
snow and the fog. Heavy rain raises it toward a storm. Nothing blows on a map lit *Indoors* or
*Dark*. The *Set wind* action and the scripts `set_wind` / `set_map_wind` change it during the
game, kept in save games like the weather.

In the example, an eerie fog hangs over Whisperwood until the shrine is lit, and it rains in the
Wilds.

### Parallax layers

Images that move at their own speed: **behind the map** (a sky or an abyss, seen where no ground
is painted and past the map's edge) or **over the map** (cloud shadows, mist). Each layer
has a texture (drawn whole) and:

| Setting | Meaning |
|---|---|
| **Follows** x / y | 100 % moves with the ground, 0 % is fixed to the screen, in between looks far away |
| **Drift** | Pixels per second, for clouds that move by themselves |
| **Offset**, **Repeat** x / y, **Size**, **Opacity** | Placement, tiling, scale and transparency |

The map's tab draws them as the game does; **Parallax layers** in its *Layers* menu hides them
while you work on the map underneath (since 0.36).

Their order in the list is the drawing order. The map's tab draws them as the game does. In the example,
cloud shadows drift over the Wilds and dark mist moves far below the mine's chasm.

### The level a map is meant for

**Meant for level** (*Balance*, since 0.47) is the level you expect the party to have on this map (0: not said). The game never reads
it: the [Balance page](04-objects-and-zones.md#the-balance-page) measures the map's fights against it, and an encounter zone without a
level of its own is rated by it.

### Map screen and fog of war

The in-game map screen (M) and the minimap show the map **drawn in ink on parchment** (since
0.37), seen from straight above, north up, made from what the map holds rather than from the game's
picture of it:

- **the ground** by its material's kind (a material's *On the map*, [Definitions ›
  Materials](05-database.md#materials)): water as an inked shore with lines following it and wave
  strokes in the open, its lines running on under a bridge's planks; roads between two lines;
  paving dotted; fields ruled; floors with faint boards; rugs hatched; sand and gravel dotted;
  rough rock hatched; *void* (the darkness round a room, a chasm) left blank with its edge drawn as
  a wall, hatched on the outside. Grass, meadows and forest floor are plain paper. The cells of the
  painted ground are followed, so a shore or a road curves as it was painted;
- **the props** by their *On the map* ([Definitions › Props](05-database.md#props)): buildings
  as their footprint with the roof hatched along its ridge (a round building, a tower, as the *Tower*
  symbol of the legend, since 0.40: a round room stays off the map, being walls and a floor),
  walls, fences, doors with their swing,
  furniture outlined, and symbols for trees, conifers, bushes, rocks, wells, signs, landmarks,
  graves, towers, windmills, campfires, stalls and caves. A dense wood is thinned to the trees a
  map maker would draw;
- **names**: the doors into buildings name the map they lead to under the building ("The Copper
  Kettle"), other ways out say where they go ("to Whisperwood", with an arrow at the map's edge),
  the active quests are red flags with their titles. Names keep off each other, the title's
  cartouche and the compass; one with no room shows when the pointer is over its place.
  The map's title stands in a cartouche, a compass rose points north, and a legend under the
  cartouche names the symbols the map shows (with the player's pin and a quest's flag).

Tick **Fog of war** and it only shows what the player has explored: about six tiles around
everywhere they have walked; the rest is blank parchment with a soft, smoky inked edge, and exits
show only once found. Explored areas are kept in the save game.

The paper, the inks, the symbols and the lettering come from the UI skin and the fonts
([Definitions › UI skins](05-database.md#ui-skins), [Fonts](05-database.md#fonts)); a project
without them gets the game's own (plain paper, dark sepia and red ink, simple symbols, IM FELL
English Italic). The starter library's skins *Wood* and *Stone* bring a parchment and a sheet of
drawn symbols (`map_paper`, `map_symbols`), and the example uses them.

### Edge transitions and map triggers

*Edge transitions* let the player walk off a map's edge into the next map, and *map triggers* react
to the player arriving, waking up or the clock reaching an hour. See
[Objects and zones › Map transitions](04-objects-and-zones.md#map-transitions) and
[Events](07-events.md).

## Ladders

A prop with the **Ladder** flag (in the prop's form), placed as scenery, can be climbed by the
player: only up and down move, slower, and the hero is seen from behind and can't attack. Ladders
aren't solid, but other characters keep off them. A ladder's top can lead onto a platform or to
another map through a portal. The example's two watchtowers at the east gate are built this way
(roof and front rail over everyone, the lookout deck walkable, the braces solid; the library has them as the
structure *Lookout Tower*).

## A mountain's foot and a mine mouth

For the edge of a map where rock rises out of the forest the library has *Mine mouth in rock* (a
3 by 2 tiles mass of rock with a one-tile opening in its south face: a dark tunnel going back into the rock
behind a timber frame, rails running out of it, and a board on the rock west of it where a *Wall lantern* hangs
when placed one tile west of the mouth's middle; the prop is solid, so the opening's two tiles are made walkable
with collision overrides and the portal to the mine goes there), three *Mountain foot* pieces (low, middle,
high: rock rising in ledges from a scree apron, steeper and darker toward its back; they are placed side by
side and behind each other, with other offsets and flipped, so that the outline is never the same twice), a
*Rail stub* (lying on the ground, ending broken), an *Ore cart* and the scatter set *Mountain foot bits*
(stones, rubble and boulders for its base). The structure *Mine entrance in a mountain's foot* stamps them
together with their ground and the lantern; the example's forest has it on its north edge (the mine's way in),
reached by a track from the forest path. They are models made in Blender by `scripts/art/props/mountain_foot.py`,
painted with the *Boulder*'s stone so that they sit with the boulders beside them. It is library content.

## Cliffs and mountain borders

Rock that rises out of the ground is placed as pieces, **along a line** ([Along a line](#along-a-line)): the
Place tool's *Along a line* (or `map.along`) turns every piece to the line, so a face can run in any direction.
The starter library has the pieces (library content; they are models made by `scripts/art/props/cliff_kit.py`,
painted with the *Boulder*'s stone like the mountain's foot above, and none of them is a wall of *Snap to* or a
block: they turn freely, so a slanted line is one smooth row and not a staircase):

| Piece | Size | Use |
|---|---|---|
| **Cliff face** (A, B, C) | 2 tiles long, 93 to 99 px (about 3 tiles) high | the rock face of a ledge or a plateau: three looks of the same length, so a row never repeats; beds, joints and ledges differ |
| **Cliff face (low)** | 2 tiles long, 49 px | a step down in a row, a low ledge, the foot of a rise |
| **Cliff face (end)** | 2 tiles long, tapering | where a row stops: the face runs out into the ground (turn it 180 degrees or mirror it for the other end) |
| **Cliff corner** | a pillar 40 px across, 93 px high | the outside of a corner (below) |
| **Mountain ridge** (A, B, snow) | 4 tiles long, 3.5 deep, 176 to 238 px high | the side of a mountain: rock rising from a scree apron to a crest, a few cone pines on its slopes |
| **Mountain peak** | 4 by 4 tiles, 232 px | a map's corner, or the end of a row of ridges |
| **Hill** (A, B) | 4 tiles long, 2.5 deep, about 50 px | low grassy land for a map's near sides |

**Placing a face.** Drag the line along the foot of the face (or `map.along cliff_a 18 6 26 6`): the pieces are
spread evenly from end to end and overlap by half a tile, and their ends are the same plain section, so a row
reads as one rock face. Mix the three looks by placing short stretches of each; a piece turned 180 degrees
(`turn 180`) shows the other side. The face is toward the **south** when the line runs from west to east and toward
the **east** when it runs from south to north: draw the line so that the face looks toward the player's side.
Every piece blocks walking by its true, turned footprint and sight too (it is no *low* prop).

**A corner.** Two rows that meet at a point leave a wedge open on the outside of the corner (the pieces meet at their
middles). Put a *Cliff corner* on the corner point: it covers the wedge and closes the rock. Inside the corner the
two rows overlap and need nothing.

**Where tall rock belongs.** The view looks from the south-east, so a tall piece is *in front of* whoever stands
north or west of it, and a prop that covers a figure is drawn see-through (the same fade as a wall's). A mountain
seen from the near side would fade as a whole into a grey veil over half the screen. Therefore:

- **Mountains and cliffs stand on the far sides of a map, north and west** (the upper two edges of the picture), where
  nothing but the sky is behind them; there they close a valley in. A row of ridges is placed with its line on
  the map's first row of tiles (the crest rises beyond the edge). Leave a gap where a way leads out (a brook, a road, an
  exit), with a peak or the end of the row on each side.
- **On the near sides (south and east) the map ends with nothing, or with the low *Hill* pieces**, which are low
  enough to hide hardly anything and never fade over a hero in a way that matters; no tall piece goes there.
- A cliff face inside a map (a ledge, a plateau's rim) may stand anywhere a figure behind it is not an
  everyday sight; one that is in front of a hero simply fades as props do, and the hero is seen through it.
- There is no backdrop beyond the far edge: the map ends in the background colour. Raised land is made of pieces,
  never of paint (the ground has no height).

The example shows them: Whisperwood has a mountain along its north edge behind the mine, and a cliff face
east of the mine.

Where to put them and what to keep clear: [Laying out dramatic land](#laying-out-dramatic-land).

## Piers and bridges

A pier or a bridge is built of props **walked on** (since 0.40; *Walked on* in the prop's form,
[Definitions › Props](05-database.md#props)): their top is a floor above the ground, and whoever
stands on them is drawn up there, with their shadow on the planks, the deck's own shadow on the
water under it and the railings in front of or behind them as they stand. The game's rules stay on
the flat map: walking, paths, fights and saves go by tiles as everywhere, so what makes a pier
walkable over water is its tiles, painted **Walkable** with the Collision tool (the water stays
water: deep along the pier, fish under it). Problems warns about a deck standing on tiles nobody
can step on. Over a chasm no paint is needed: the deck carries walkers over it ([Chasms and
ravines](#chasms-and-ravines)).

The starter library has the kit (wood on piles, from `scripts/art/props/pier_kit.py`), all 3D
models that turn in quarters (**R**):

| Prop | What it is |
|---|---|
| **Pier deck** | A tile of pier, two tiles wide, 12 px over the water, its piles under its back end. A row of them, turned to run along the pier, is the pier. |
| **Pier end** | The last tile, with piles at both ends. |
| **Pier ramp** | The way up from the quay: from the ground at its back to the deck's height at its front (turn it so its front meets the deck). |
| **Pier railing** | A tile of railing (not solid: the water beside the pier is what stops walkers), lifted onto the deck it stands on: put its middle just inside the deck's edge. |
| **Bollard** | A mooring post standing in the water beside a deck, its head above the planks. |
| **Pier pile** | A pile alone, for more under a long deck or an old pier's stumps. |
| **Plank bridge** | An arched bridge three tiles wide and long, 10 px high in its middle, railings along both sides: over a brook of two tiles. |
| **Long plank bridge** | The same bridge five tiles long, 14 px high in its middle: over a stream of three tiles, its ends on the banks. |

The structures *Pier start* (the ramp on the quay), *Pier section* (a tile of pier over water, its
tiles walkable) and *Pier end* (with its railing) build a pier tile by tile, *Brook bridge* a
bridge over a brook two tiles wide and *Stream bridge* the long one over a stream three tiles wide
(Structures palette, *Piers and bridges*). The example's harbour
piers, the forest's bridge over the brook and the village's two bridges over its stream are built
so.

- Things on a deck stand on it: a lamp's light shines from its top, an item dropped there lies on
  the planks, a fight's tiles, rings and path, the pointer's marks, quest markers and health bars
  rise with whoever is there. A click goes to where the top is seen.
- The edge of a deck is the edge of its walkable tiles: nobody falls off, and the water beside it
  stops walkers as it stops them on the shore. Fishing from a pier casts into a fishing spot zone
  ahead of the angler, as from the shore (keep the zone on the water beside the pier).
- A jump's hop is drawn over the height under the jumper's feet. Arrows, bolts, thrown weapons and
  spell bolts fly in a straight line from the shooter's hand to the target's chest, wherever each
  stands: from the pier down to the quay, from a bridge's top to the bank and back (see
  [Gameplay](09-gameplay.md)). The marks of traps stay at the ground's height.
- A low landing stage can stay flat: the village pond's jetty is a picture lying on planks painted
  over the water.

## Chasms and ravines

A hole in the ground is painted like any ground, with a material that has a **Chasm depth**
([Database › Materials](05-database.md); the rules are in [Gameplay › Chasms and ravines](09-gameplay.md#chasms-and-ravines)).
The starter library has five (library content: the engine only knows the depth, the floor and the
*A fall kills* switch; the values are the library's choice):

| Material | Depth | Floor | A fall |
|---|---|---|---|
| **Deep chasm** (`chasm_deep`) | 100 ft (640 px) | dark | kills, no corpse, no loot |
| **Ravine** (`ravine`) | 10 ft (64 px) | earth and rock | 1d6 damage, prone, climbed out (DC 10) |
| **Lava chasm** (`chasm_lava`) | 15 ft (96 px) | glowing lava | 1d6, then 10d10 fire on landing and each turn: for a low-level hero as good as deadly, yet it is not *A fall kills*, so fire resistance, flying or a quick climb still count |
| **Water gorge** (`gorge_water`) | 15 ft (96 px) | water | 1d6, halved by a DC 15 Athletics or Acrobatics check; climbed out (DC 10) |
| **Mine chasm** (`chasm_mine`) | 150 ft (800 px) | dark | kills, for mines and caves: the built-in rock walls catch the torches' light at the top and fade into the dark |

To make one: paint it with the Terrain tool (circles, polygons, rectangles) over the ground, then
clear the trees and rocks standing on it. Two rules of the look decide its shape:

- **Width.** The rim nearest the camera (south-east) hides a creature at the bottom unless the
  chasm runs about **1.2 tiles for every tile of depth** toward the camera from where it lies:
  a ravine 10 ft deep (2 tiles) needs 3 tiles of width, one 15 ft deep 4; a deadly chasm needs no
  visible bottom and may be any width. Whoever falls in a narrower one still gets the *Climb out*
  menu, but is not seen down there.
- **The jump.** A hero jumps as far as their Strength in feet: leave one narrow neck of two tiles
  (10 ft) in a ravine you want to be leapt, and the click on the far side offers *Jump across*.

**A bridge** is the library's *Plank bridge* (3 tiles long) or *Long plank bridge* (5 tiles) as a
decoration or a placed object, and needs **no collision paint** over a chasm: a prop walked on
carries whoever walks on it over the chasm's tiles under it (the tiles whose middle it covers), so
the hero, companions and monsters walk onto it from the bank, across and off at the other end, and
nobody falls from its deck (pushed off its side, one falls as anywhere else). Over a ravine of
three tiles' width (rows 4 to 6, say) place the long bridge so that its two ends rest on the banks,
a row of bank under each end (placing a decoration puts its **south** end at the point you give: the
example's, for the ravine across rows 4 to 6 at x 20 to 22, stands at x 21.5, y 8). Clear the
collision overrides of trees you cut down (*Auto*), or the bridge's approach stays solid.

What the collision layer means on a chasm's tile: **Solid** keeps everyone out and the tile is still
the chasm's (whoever is pushed in falls, and it is drawn as the hole); **Walkable** makes the tile
ground, walked over thin air: the project check warns about such a tile no bridge covers (paint
left from before, or an invisible bridge: put a bridge there). Over water, a pier's or a bridge's
tiles still need the *Walkable* paint ([Piers and bridges](#piers-and-bridges)): only a chasm is
bridged by the deck itself.
The example's Whisperwood has such a ravine across its north-west corner (a bridge in the middle,
a neck to jump on its west side, a chest on the far bank), the mine's rats' cavern a **Mine chasm**
along its north side.

## Laying out dramatic land

Chasms, cliffs and mountains are scenery round a flat map: nobody walks on the height, and the camera never
moves, so **where** you put them decides whether they look grand or get in the way. This is advice on the
layout; what the pieces are, the numbers and the rules are in [Cliffs and mountain borders](#cliffs-and-mountain-borders),
[Chasms and ravines](#chasms-and-ravines), [Along a line](#along-a-line) and
[Gameplay › Chasms and ravines](09-gameplay.md#chasms-and-ravines). Every point below has its reason in the view:
the camera looks from the **south-east** toward the **north-west** and never turns, so north and west are the two
upper edges of the picture (the far sides) and south and east the two lower ones (the near sides). A prop that
covers somebody is drawn see-through (the same fade as a wall's).

![Whisperwood's north edge: mountains on the far side, the ravine with its bridge, the mine mouth in the rock](../images/guide-far-mountains.webp)

### Tall things stand on the far sides

- **Mountains, tall cliff faces and mountain peaks go along the north and west edges.** Behind them there is
  only sky, and nobody can stand north of them, so they never cover a figure. They close a valley in, as the
  picture shows: mountain pieces with pines on their slopes behind the mine, beyond the ravine and its bridge.
- **Never put a tall piece on the south or east.** It stands between the camera and everyone north of it, and fades as
  a whole: a grey veil over half the screen, with the hero a ghost behind it (the left of the picture below). It is the
  one mistake that makes a map look broken.
- **What goes on the near sides instead:** nothing (the map simply ends: the background colour starts at the
  edge), the low **Hill** pieces (about 50 px: they hide hardly anything, the right of the picture below), water, or a chasm that
  runs into the map's edge (it gets a rock face there). A near side that stops with a few hills reads as open
  land, not as an unfinished map.

![Left: a mountain ridge south of the hero fades into a grey veil over him. Right: two low hills on the near side hide nothing](../images/guide-near-side.webp)

- **A cliff face inside the map** (a ledge, the rim of a plateau) may stand anywhere, but whoever is north or west of
  it is seen through it. Run the ways people walk **in front of** it (south or east of it), not behind it:
  a road behind a cliff row is a road the player cannot see the hero on.
- **Leave a gap for what leaves the map**: a road, a brook or an exit through a row of mountains is a gap with a peak
  or the end of the row on each side. Two rows placed a little behind one another (staggered) read as depth;
  one dead-straight row reads as a wall.
- **At night** the mountains stay readable (moonlit grey, nothing lights them), and a chasm's mouth goes black but
  its rim stays visible. Light the places where the player has to see an edge: a lantern or a torch near a rim
  lights the wall and the lip (the mine's rats' cavern does it), and lava glows by itself.

### Ravines: let the far wall show

The wall on the camera's side of a chasm is never seen: only the far wall and the floor are. So a ravine reads as
a ravine when the player sees its **far wall** over a good stretch.

![Two ravines four tiles wide: left along the picture's slanting lines, right straight up and down the picture](../images/guide-ravine-runs.webp)

- **Run a ravine along one of the map's two axes**, west to east or north to south, which on the screen are the
  two slanting directions: the far wall is a long band of rock above the floor (left in the picture).
- A ravine that runs **diagonally along the tiles** is straight up and down on the screen (right). It still reads, but
  its walls are narrow strips at both sides and the floor looks like a slot, so it looks narrower than it is and
  its rounded ends look like a pit. Use it for a pit or the last stretch of a gorge, and keep the long runs on the
  axes. (Only these two runs were looked at; curves are the Terrain tool's, and the walls follow every curve.)
- **Width follows depth.** A shallow chasm shows its floor only when it is about 1.2 tiles wide for every tile of
  depth toward the camera: 3 tiles for the *Ravine* (10 ft), 4 for a 15 ft one (more in
  [Chasms and ravines](#chasms-and-ravines)). A deep, deadly chasm needs no visible floor and may be as narrow as you like.
  Whoever falls into a ravine narrower than that still climbs out, but is not seen down there.
- **Keep the rim in sight before a fight happens beside it.** A fight on a ravine's edge is fought with pushes
  and falls, so the player must see the edge first: no tree, rock or tall prop on the camera's side of the rim where
  a fight is likely (it hides the lip, or fades over the fighters), and, at night, a light by the rim.
- **Bridges** are the library's *Plank bridge* (3 tiles) and *Long plank bridge* (5 tiles); the long one over a
  ravine of three tiles, its ends on the banks (the manual's section has the numbers; no collision paint is needed).
  A bridge is the way, not the only way: leave the player a road that doesn't pass it, or make the bridge a place
  worth fighting on: nobody falls from its deck by walking, only when pushed off its side.
- **Where to offer a jump.** The hero jumps as far as their Strength in feet (5 ft a tile): a neck of **two tiles**
  (10 ft) in a ravine is a jump for a hero with Strength 10 or more (from standing, half as far; a wider neck asks for more, the game
  offers *Jump across* only when the chasm is not wider than the hero can leap, and when there is no way round or the way round is a lot longer). Put a reward on the far side of a jump (the example's chest) and a bridge somewhere else.
- **Deadly or shallow, and tell the player.** A *Deep chasm* kills with no corpse and no loot; a *Ravine* costs
  hit points and a climb. The look differs (a dark void against a floor of earth and rock), but say it too: a
  **sign** (the library's *Sign* prop) at the head of the path, a character's line in a dialog, or a hero's *bark*
  ([Events](07-events.md): *Bark*) the first time the hero comes near. A deadly drop beside a path that nothing
  warns about is the player's lost hero.

### Cliff rows

![A cliff row with its corner: a face running west to east, a corner pillar, and a face running south to north ending in a tapering end](../images/guide-cliff-row-corner.webp)

- **Place with *Along a line*** ([Along a line](#along-a-line)): choose the cliff piece, switch *Along a line* on and
  drag the line; the pieces you will place show while you drag (the faint ghosts below) and one **Undo** takes the
  whole row back.

![The Place tool with Along a line: a row of cliff faces shown as ghosts while the line is dragged](../images/guide-along-preview.webp)

- **The face looks the way the line is drawn**: toward the south when the line runs west to east, toward the east when
  it runs south to north. Draw it so the face looks to where the player walks.
- **Change the variant along a row**: three faces (A, B, C) of one length, a **low** face for a step, so place a
  few pieces of each in turn (several short `map.along` lines or a click for each corner) and no repeat is seen.
- **End it, and close the corner.** A row stops with the *end* piece (turned 180 degrees at the row's other end), and
  the outside of a corner gets the *Cliff corner* pillar on the corner point, which covers the wedge the two rows
  leave open (the corner and the end are both in the picture above).
- **Keep ways and edges free.** Every cliff piece blocks walking by its footprint and sight: leave the gaps where roads
  and exits cross, and keep a tile of the usual walking way clear in front of the face. Switch on **Blocked tiles** in
  the map's bar: the cliff's footprint is red, and you see the ways that stay open (the *Problems* check warns
  about a tile painted *Walkable* over a chasm that no bridge covers).

![The same rows with Blocked tiles on: red lines mark what the pieces block](../images/guide-blocked-tiles.webp)

### Mountain borders

- **Two rows, staggered**: a row of *Mountain ridge* pieces on the map's first row of tiles, and a second, shorter row
  of the other look a little inward or further along, so the crest line breaks up. Put the **peak** at the corner
  where the north row meets the west row, or at the end of a row beside a gap.
- **The gap**: for a river or a road leave a gap of a tile or two between the rows, a peak or the end on each side; the
  mine's mouth stands at such a place in Whisperwood, with its track.
- **Mountains are not a place**: nobody walks on them, and nothing is behind them. A mountain's job is the edge of
  the world. Height someone has to climb is a *Ladder* or a *Rough rock wall* ([Climbing, jumping and
  falling](#climbing-jumping-and-falling)) set into a cliff face.

### Checklist

1. Tall pieces only north and west. The south and east end plainly, with hills, water or nothing.
2. Roads and everything the player must see pass in front of a face, not behind it.
3. Ravines along the map's axes; width about 1.2 tiles per tile of depth; the far wall in view.
4. Rims in sight, lit at night, with no prop on the camera's side where a fight may come.
5. A bridge, a neck of two tiles for a jump, and a reward that is worth either; nothing deadly without a sign.
6. Cliff rows: variants mixed, an end piece, a corner pillar, gaps for exits; *Blocked tiles* checked.
7. Walk it as the hero, at night too, and on a fight's first round: the editor's *Play* button.

## Ships

A ship you can walk on is built the way a pier is: props **walked on** ([Piers and bridges](#piers-and-bridges)) standing
on a flat sea map. The starter library has the pieces (library content: nothing in the engine knows a ship), made in
Blender by `scripts/art/props/ship_deck_kit.py` (the *Grey Heron*'s hull, mast and gangplank, `ship_kit.py`, are older and
stay as they are):

| Piece | What it is |
|---|---|
| **Cog's hull** (`cog_hull`) | A merchant cog, 8 x 3 tiles of open deck (24 px over the water, *Flat*). With **Cog's stern castle** (`cog_castle`: its roof a deck 52 px up, 4 x 3 tiles, a rail round it but for the near side and a gap where the stairs land; a door and windows in its walls), **Cog's stairs** (`cog_stairs`, a *Ramp* up to the castle), two **Cog's castle rail** pieces (`cog_castle_rail0`, `cog_castle_rail1`: the castle's near rail), **Cog's mast** (`cog_mast`: states *furled* and *set*) and four **Cog's near rail** pieces (`cog_rail0`..`3`). The example's `ship_deck` is this ship. |
| **Two-master's hull** (`two_master_hull`) | 16 x 4 tiles of main deck, no castle. With **Quarterdeck** (`two_master_quarterdeck`, a raised deck 42 px up with the helm's wall, a cabin door and windows, its rail round it), **Forecastle** (`two_master_forecastle`, 36 px), two **Stairs** (`two_master_stairs_aft`, `two_master_stairs_fore`), the **Mainmast** and **Foremast** (`two_master_main_mast`, `two_master_fore_mast`: states *furled* and *set*) and the near rails (`two_master_rail_main0`..`3`, `two_master_rail_aft0`..`1`, `two_master_rail_fore0`). |
| **Ship's wheel** (`ship_wheel`) | The helm, for either ship. Its wheel faces the stern: the helmsman stands behind it, astern, looking toward the bow (east, as the hulls face). Place it on the centre line of the raised deck at the stern, about one and a half tiles forward of the stern rail (the cog: tile 14.25, 15.75; the two-master: 15.75, 16.25), and leave its tiles unpainted (it is solid). |
| **Deck hatch** (`deck_hatch`), **Deck lantern** (`deck_lantern`) | Fittings for any ship. The hatch is one tile square and interactive: place it with its feet on a tile's bottom edge (the example's: x 688, y 511, tile 21, 15) so its picture, its tile and the click agree, and give the *placed* hatch a *Teleport* trigger to the hold's map (the example's `ship_deck` hatch leads to `cog_hold`, whose ladder leads back; its two triggers ask the script condition `cog_hatch_shut` of `scripts/harbour.rhai`: shut, the hero barks instead). The lantern has a warm flickering light (the sea mirrors it as long streaks at night). |

How to lay one out:

1. A sea map (a material that is *the sea*, [Maps › Weather](03-maps.md#weather) for the wind), lit **Outdoor** so it has a
   day and a night; the lanterns are what lights the deck after dark. Make it larger than the ship (44 x 34 tiles for the
   cog): a small map shows its own edge.
2. Place the hull as a decoration (its anchor is the south edge of its deck: tile row of the deck's last row plus one) and
   paint the deck's tiles **Walkable** with the Collision tool, the sea stays water. Keep a tile only when a body round its
   middle (10 px) stays **4.5 px inside the planking both at the tile's middle and 12 px toward the bow**: the bow narrows
   fast, and a tile measured at its middle alone lets the hero stand in the bow's rail. Leave out the tiles past a raised
   deck's front wall (the forecastle's), and those beside a raised deck's edge but where its stairs land.
   `blender --background --python scripts/art/props/ship_deck_kit.py -- --tiles` prints the tiles for both hulls.
   **A tile painted Walkable is walkable whatever stands on it**: leave the tiles under deck clutter (barrels, crates,
   the wheel) unpainted, or the hero walks through them.
3. **The near (south) rail is pieces of its own.** The engine fades a prop that covers somebody, as a whole model. A hull
   with its south rail in it fades **entirely** (planks under the hero's feet too) when someone, a foe in a fight above
   all, stands at the south edge. So the hulls' models leave their south rail out along the open deck, and the rail
   comes as tile-long pieces (the *near rail* props, *low*, 64 px each) placed along it: only the piece in front of
   someone fades. Their footprint must lie **inside the hull prop's hitbox** (half its depth: 64 px for the two-master, 48
   for the cog) or the deck does not lift them. The example's `ship_deck` shows it: the cog's pieces stand at tile
   x 17, 19, 21 and 23, 16.875 deep (the deck's centre line, 15.5, plus 44 px); the castle's two at x 13 and 15, as deep.
4. **Stairs are a *Ramp* prop** laid over the main deck (turn it with *angle* 90 or 270 so its high end meets the raised
   deck): where decks overlap the engine takes the highest, so the hero climbs tile after tile. The quarterdeck, the
   forecastle and the cog's castle are walkable pieces of their own at their height; paint their tiles walkable too
   (the cog's castle stands astern of the hull, at tile 14, 17: its tiles are x 12 to 15, rows 14 to 16).
5. **Sails stay furled** on a deck you walk or fight on: a set sail hides the stairs and the middle of the deck from
   the fixed view. The masts have the state *set* for a cut-scene or a script: give the placed mast an event of its
   own, *Custom event* `sail_set` with *Set prop state* `self` = `set`, and fire it with `emit("sail_set")`, as the
   harbour's captain does for the *Grey Heron*. (A name on the mast would reach it too, `set_state("mast", "set")`,
   but a named prop is a thing to click: the pointer would mark the mast.)
6. The ship does not move (no bob or roll: the sea does); a hero cannot fall overboard (the edge is the edge of the
   walkable tiles). The map screen and the minimap draw a hull as a ship, pointed at its bow (the hulls' *On the map* is
   *Ship*, [Database › Props](05-database.md)); a raised deck outside the hull's footprint (the cog's castle) is a
   hatched *Bridge*, the others are left off. What stands on a deck leaves the sea round the hull alone.
7. **A ship as a journey's battle map** (the example's sea lane from Brindle Cove to Gull Isle stops on `ship_deck` for a
   fight): once the deck is clear the journey waits while the party is on another map (the hold), and goes on when the
   party comes back and takes the way out, the *World exit* zone `stern` on the castle. Another map entered while
   monsters still stand ends the stopped journey, so the example's hatch stays shut while a fight is on (`in_combat()`:
   the hero says so).

The hold is a map of its own (the example's `cog_hold`), reached through the hatch; the cabin door is part of the model
only. A real redesign of the hold and the cabin (a ship's ribs and walls) is planned.

## Climbing, jumping and falling

Maps are flat (decks only raise what is drawn: [Piers and bridges](#piers-and-bridges)), so height
is built from three pieces (the SRD's movement rules):

- **Climbable walls and ropes:** a *Ladder* prop with an **Athletics DC** (in its form) is a
  wall the hero has to climb: stepping onto it rolls Athletics against the DC (on screen and in the
  roll log). A success climbs it like a ladder, at the ladder's slower speed; a failure finds no hold, and
  the hero can try again two seconds later. DC 0 is a plain ladder. The tiles under it need to be
  walkable (paint them *walkable* with the Collision tool when the wall is solid rock). The
  library has the **Rough rock wall** (DC 12) and the **Climbing rope** (no check).
- **Drops:** a *Drop* zone ([Objects and zones › Zones](04-objects-and-zones.md#zones)) over a
  pit or along a ledge's edge. Paint it dark (the *Abyss* material) and its tiles *walkable* with
  the Collision tool, so the player can step in. Walking in is a fall of the zone's height: 1d6
  bludgeoning per 10 ft (at most 20d6), prone for a moment, then the landing. That is a spawn on
  this map or another (a lower chamber, the level below), or with none the tile past the zone.
  Characters keep off drops, and the click-to-walk path goes round them.
- **Jumps:** running (Shift) at a drop, or walking 10 ft up to it, the hero leaps it when it is no
  wider than their Strength score in feet (half from standing): a hop over to the first free tile
  past it, or one beside it. A wider gap is a fall. A **click** (left or right) on the far side of a
  drop the hero can't walk round plans the jump too: the path runs up to the gap straight (two tiles and the edge) and
  over it, then on to the clicked spot; without room for that a standing jump, half as far; a gap too wide is "Can't get there."
  Give each side three tiles of floor before the gap, walls and solid things not counted (a vein or a rock may be wider
  than its tile), or a way round for the weak.
- **In fights** nobody steps into a drop, but walkers long-jump it as part of their move (the same
  distances, a run-up of two tiles walked straight at it this turn), and a fight ends when no foe
  can get at the party any more ([Gameplay › Fights](09-gameplay.md)).
- **Fliers** (a stat block with a fly speed: bats, birds, dragons) cross drops, water and other low
  obstacles in fights; walls and tall props still stop them.

The example's mine has both: the shaft in Grumbold's lair drops 20 ft into a chamber whose
rough rock wall leads back up (a tunnel from the entrance hall leads there on foot: followers do not climb), and a 10-ft crack, twelve tiles long, splits the way from the rats'
cavern to the nest (run to jump it; it is long, so those strong enough have room to land beside each other; a plank bridge at its south end
carries the others, on walkable tiles the drop zones leave out).
