# Props drawn by script

Pictures and models of starter-library props that are made by a script rather than by Meshy or the
figure kit's figures. Each writes the same bytes every run; put the result into the example and the
starter library through the editor (`write_asset`, `upsert_def`, then `library_send` with `replace`)
and write the starter history.

- `python3 scripts/art/props/counter.py OUT.png`: the *Counter* block's picture (`counter_painted`).
- `python3 scripts/art/props/stairs.py OUT_DIR`: the 3D models of *Stairs up* and *Stairs down*
  (`stairs_up_3d.glb`, `stairs_down_3d.glb`), voxels written with the figure kit's mesh writer
  (`scripts/art/kit/kitlib.py`; needs numpy).
- `python3 scripts/art/props/windows.py OUT_DIR`: the 3D models of the windows put on walls (*Window*,
  *Leaded window*, *Stained-glass window*, *Shuttered window*: `window_<look>_3d.glb`, facing south;
  the props turned to face east lie on a west wall), reliefs of voxels that lie on a wall's face,
  written with the figure kit's mesh writer (needs numpy). It also writes each look at dusk and at
  night (`window_<look>_dusk_3d.glb`, `…_night_3d.glb`: darker glass), the models of the props'
  *dusk* and *night* states, which follow the clock (`PropState.hours`).
- `blender -b --factory-startup -P scripts/art/props/pier_kit.py -- example_project/materials/painted/plank_deck.png OUT_DIR`:
  the pier and bridge kit (*Pier deck*, *Pier end*, *Pier ramp*, *Pier pile*, *Bollard*, *Pier railing*,
  *Plank bridge*, *Long plank bridge*: `pier_*_3d.glb`, `bridge_span_3d.glb`, `bridge_span_long_3d.glb`), boxes and posts in Blender on one wood texture
  made from the *Plank deck* material (`pier_kit_atlas.png`, embedded in each model as a JPEG); it prints
  each model's height for its model definition. The props walked on carry `walk_on` (the manual's
  *Props*: decks, piers and bridges).
