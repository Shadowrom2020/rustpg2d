# Props drawn by script

Pictures and models of starter-library props that are made by a script rather than by Meshy or the
figure kit's figures. Each writes the same bytes every run; put the result into the example and the
starter library through the editor (`write_asset`, `upsert_def`, then `library_send` with `replace`)
and write the starter history.

- `python3 scripts/art/props/counter.py OUT.png`: the *Counter* block's picture (`counter_painted`).
- `python3 scripts/art/props/stairs.py OUT_DIR`: the 3D models of *Stairs up* and *Stairs down*
  (`stairs_up_3d.glb`, `stairs_down_3d.glb`), voxels written with the figure kit's mesh writer
  (`scripts/art/kit/kitlib.py`; needs numpy).
- `python3 scripts/art/props/hanging_signs.py OUT_DIR [tavern|bakery|smithy|apothecary]`: the 3D models of
  the village's four shop signs (`sign_<shop>_3d.glb`) as real hanging signs: a wall plate, an iron arm
  that comes out of the wall (`facing: Down`: south), a brace, two hangers and a board with a thickness
  at a right angle to the wall, the shop's emblem on both faces (cut from `pictures/sign_*.png` and
  straightened). The model hangs in the air (a 16 x 15.5 px board, its lowest point 39 px: a figure's hair, 41 px, just touches it; the walls are
  64 px high and the roof's overhang hides the arm's root); it prints each model's `height` for the
  model definition (the mesh's own extent). The props' hitbox is 20 x 36: the origin is the hitbox's middle, 18 px north of the feet, and the wall is 2 px south of it, so a click on the tile in front of a building's wall (the Place tool puts the feet in the tile's middle, 16 px from the wall) hangs the sign on that wall. Their pictures (`sprites/prop_pictures/sign_*.png`) are rendered from the models by `assets.render_prop`.
  (`painted.py` no longer makes them.)
- `python3 scripts/art/props/windows.py OUT_DIR`: the 3D models of the windows put on walls (*Window*,
  *Leaded window*, *Stained-glass window*, *Shuttered window*: `window_<look>_3d.glb`, facing south;
  the props turned to face east lie on a west wall), reliefs of voxels that lie on a wall's face,
  written with the figure kit's mesh writer (needs numpy). It also writes each look at dusk and at
  night (`window_<look>_dusk_3d.glb`, `…_night_3d.glb`: darker glass), the models of the props'
  *dusk* and *night* states, which follow the clock (`PropState.hours`).
