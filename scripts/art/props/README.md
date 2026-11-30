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
  *Leaded window*, *Stained-glass window*, *Shuttered window* and their *on a west wall* forms:
  `window_<look>_3d.glb`, `window_<look>_side_3d.glb`), reliefs of voxels that lie on a wall's face,
  written with the figure kit's mesh writer (needs numpy). It also writes each look at dusk and at
  night (`window_<look>_dusk_3d.glb`, `…_night_3d.glb`: darker glass) for windows that follow the
  clock; nothing uses those yet (ROADMAP.md, *Windows as something put on a wall*).
