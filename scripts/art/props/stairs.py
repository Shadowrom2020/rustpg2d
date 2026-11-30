"""python3 scripts/art/props/stairs.py OUT_DIR: the 3D models of the props *Stairs up* and *Stairs down*
(`stairs_up_3d.glb`, `stairs_down_3d.glb`), built from voxels with the figure kit's mesh writer, the same
bytes each run.

Units: two voxels to a world pixel, as the kit's gear. The engine draws a model `height` pixels tall
(the models' definitions: 70 and 20) and as wide and deep as that scale makes it; x is east, y up,
z south, and a prop facing down shows its +z side to the room.

- **Stairs up** (30 x 64 px, 48 px to the top step: the walls' height): a closed wooden flight of eight
  steps rising to the north, its foot at the south edge, dark stringers on both sides, a handrail on
  posts along its west side. It stands against an east wall with its top at a north wall; the hero
  walks onto its foot (the tile south of it, where the floor's portal is).
- **Stairs down** (32 x 32 px): a stairwell in the floor seen from above: a wooden frame, the top
  steps going down into the dark toward the south, a railing along its north side with a post at
  each corner. It lies on the floor and doesn't block; the hero walks into it from the west.

Put them into the example and the starter library through the editor (`write_asset`, `upsert_def` of
the models and the props, then `library_send` of the props with `replace`) and write the starter
history."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "kit"))
import numpy as np  # noqa: E402

from kitlib import X, Y, Z, StaticMesh, Vox  # noqa: E402

TREAD, TREAD_EDGE, RISER = "#8a6442", "#a37a52", "#6a4a32"
STRINGER, STRINGER_DARK = "#4e3624", "#3e2a1c"
RAIL, POST = "#704c30", "#5a3c26"
DARK, DARKER, DARKEST = "#3a2a1e", "#251a12", "#120c08"
FRAME = "#5e4228"


def grid(origin):
    return Vox(np.asarray(origin, float), X, Y, Z, 1.0, None)


def stairs_up():
    """Eight steps of 12 x 16 voxels (6 px up, 8 px deep) over 60 x 128 voxels."""
    w, d, steps, rise, run = 60, 128, 8, 12, 16
    v = grid((-w / 2, 0, -d / 2))                      # cell (i, j, k): x i, height j, z k (k = 0 the north end)
    side = 3
    for k in range(d):
        step = (d - 1 - k) // run                      # 0 = the lowest step, at the south end
        top = rise * (step + 1)
        for i in range(w):
            outer = i < side or i >= w - side
            for j in range(top + (3 if outer else 0)):
                if outer:
                    c = STRINGER_DARK if j < 4 else STRINGER
                elif j >= top - 2:
                    c = TREAD_EDGE if (d - 1 - k) % run >= run - 2 else TREAD
                else:
                    c = RISER
                v.set(i, j, k, c)
    # The handrail on the west side: a post on every other step, the rail along the slope.
    rail = 40
    for step in range(0, steps, 2):
        k0 = d - run * step - run // 2 - 2
        top = rise * (step + 1)
        v.box((0, 3), (top, top + rail + (10 if step == 0 else 0)), (k0, k0 + 3), POST)
    v.box((0, 3), (rise * steps, rise * steps + rail + 4), (0, 3), POST)
    for k in range(d):
        line = rise * (d - k) / run + rail - 4         # the slope of the treads' front edges, raised
        y0 = int(round(line))
        v.box((0, 3), (y0, y0 + 4), (k, k + 1), RAIL)
    return v


def stairs_down():
    """A stairwell 64 x 64 voxels: a frame, four steps going down to the south (painted darker the
    deeper they are, a voxel high each so the floor's light doesn't fall into it), a railing on the
    north side."""
    s = 64
    v = grid((-s / 2, 0, -s / 2))
    frame = 4
    shades = [TREAD, DARK, DARKER, DARKEST]
    for i in range(s):
        for k in range(s):
            if i < frame or i >= s - frame or k < frame or k >= s - frame:
                v.set(i, 0, k, FRAME)
                v.set(i, 1, k, FRAME)
            else:
                step = min(3, (k - frame) // 14)       # the top step at the north edge
                edge = (k - frame) % 14 == 0
                v.set(i, 0, k, TREAD_EDGE if edge and step == 0 else shades[step])
    rail, post = 34, 3
    for i0 in (0, s - post):
        v.box((i0, i0 + post), (2, rail + 6), (0, post), POST)
    v.box((s // 2 - 1, s // 2 + 2), (2, rail), (0, post), POST)
    v.box((0, s), (rail, rail + 4), (0, post), RAIL)
    v.box((0, s), (14, 16), (0, 2), RAIL)
    return v


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, vox in (("stairs_up_3d", stairs_up()), ("stairs_down_3d", stairs_down())):
        mesh = StaticMesh()
        vox.emit(mesh)
        info = mesh.export(os.path.join(out, f"{name}.glb"))
        lo, hi = info["lo"], info["hi"]
        print(f"{name}: {info['vertices']} vertices, {info['triangles']} triangles, {hi[0] - lo[0]:.0f} x {hi[1] - lo[1]:.0f} x {hi[2] - lo[2]:.0f} voxels "
              f"= {(hi[0] - lo[0]) / 2:.0f} x {(hi[2] - lo[2]) / 2:.0f} px, {(hi[1] - lo[1]) / 2:.1f} px tall")


main()
