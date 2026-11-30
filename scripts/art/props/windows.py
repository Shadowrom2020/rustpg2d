"""python3 scripts/art/props/windows.py OUT_DIR: the 3D models of the windows put on walls (the props
*Window*, *Leaded window*, *Stained-glass window*, *Shuttered window* and their *on a west wall*
forms), built from voxels with the figure kit's mesh writer, the same bytes each run.

A window is a relief that lies on a wall's face: a frame, panes, a sill, no wall of its own, so it
shows the wall it is put on (any material) around it. Units: two voxels to a world pixel, as the
kit's gear; the models' definitions draw them 48 px tall (`height: 48`, `stand: 96`: the walls'
height), so the window sits where it is built: its sill 14 px above the floor (the stained glass's
8 px). Being off the ground, the model is "in the air": the game draws it right after the wall
piece under its hitbox's middle (`Game::supports`).

- **Facing south** (`window_<look>_3d.glb`, a prop 32 x 12 px that snaps to 32 px like the thin
  walls): the model's origin is the middle of the prop's hitbox, 6 px north of its feet, and the
  window's back lies at z = +12 voxels: on the south face of the wall piece whose tile it is put on
  (a thin wall's, a whole tile's), where its feet are. (Not 8 px deep: the Build tool takes a 3D
  prop 32 px wide, at most 8 deep and on the 32 px grid for a wall piece, `build::is_wall`.)
- **Facing east** (`window_<look>_side_3d.glb`, a prop 4 x 40 px that snaps to 8 px like the thin
  walls' *north to south* pieces): the same window turned to look east. It is put on the 8 px cell
  just east of the wall (the floor tile's first 8 px), so its hitbox lies wholly east of the wall
  piece and is long enough (40 px) to be ordered as a box: drawn after the wall, before whoever
  stands east of it, wherever along the wall. Its origin is 4 px east of the wall's face and 20 px
  north of its feet: the window's back lies at x = -8 voxels (the face), its middle 8 voxels south
  of the origin (16 px north of the feet: the middle of a piece when the feet are on a tile's
  bottom edge).

Each look comes in three moments of the day: `day` (clear glass with the sky in it), `dusk`
(glass gone deep blue with the last light) and `night` (dark glass); the window props use the day
models, the others are there for a window that follows the clock (ROADMAP.md, *Windows as something
put on a wall*). The day model's file has no moment in its name.

Put them into the example and the starter library through the editor (`write_asset`, `upsert_def`
of the models and the props, then `library_send` of the props with `replace`) and write the starter
history."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "kit"))

from kitlib import StaticMesh, Vox, X, Y, Z  # noqa: E402
import numpy as np  # noqa: E402

# Where the window lies (voxels): its back on the wall's face (south: half the hitbox's 12 px depth
# south of its middle; east: 4 px west of the middle of a hitbox put just east of the wall), the
# east-facing window's middle this far south of its origin, its sill this high above the floor.
FACE_SOUTH, FACE_EAST, EAST_SHIFT = 12, -8, 8
SILL_Y = 28

WOOD, WOOD_LIGHT, WOOD_DARK = "#5e4228", "#7a5636", "#3e2a1c"
STONE, STONE_LIGHT, STONE_DARK = "#8c867c", "#a8a296", "#6a655c"
LEAD = "#34343a"
SHUTTER, SHUTTER_LIGHT, SHUTTER_DARK = "#4d6a3c", "#5f7f4a", "#344a28"
FLOWERS = ["#c84a4a", "#e0c050", "#d070b0"]
LEAVES = "#4a7a3a"

# The glass of each moment: (main, highlight, deep).
GLASS = {
    "day": ("#8fb6cc", "#d4e8f0", "#6c94ac"),
    "dusk": ("#4a5c86", "#8a7aa0", "#34426a"),
    "night": ("#232c40", "#34405a", "#181e2c"),
}
LEADED = {
    "day": ("#a9c4b8", "#d8e8de", "#88a69a"),
    "dusk": ("#4e6276", "#7c8496", "#3a4a5e"),
    "night": ("#252e36", "#36424c", "#1a2028"),
}
# Stained glass: red, blue, yellow, green, as the sun shines through them, at dusk and at night.
STAINED = {
    "day": ["#e0483c", "#4a78e0", "#f4cc50", "#5cb058"],
    "dusk": ["#7a3438", "#34447e", "#8c7440", "#365e40"],
    "night": ["#3a1c22", "#1c2442", "#463a24", "#1c3024"],
}


class Face:
    """The window seen from the front: per cell (u across from the left, v up from the bottom) its
    colour and how many voxels it stands out of the wall."""

    def __init__(self, w, h, sill=SILL_Y):
        self.w, self.h, self.sill = w, h, sill
        self.cells = {}

    def put(self, u, v, color, depth):
        if 0 <= u < self.w and 0 <= v < self.h:
            self.cells[(u, v)] = (color, depth)

    def rect(self, u0, u1, v0, v1, color, depth):
        for u in range(u0, u1):
            for v in range(v0, v1):
                self.put(u, v, color, depth)

    def vox(self, side):
        """The voxels: facing south (back on z = FACE_SOUTH) or east (back on x = FACE_EAST)."""
        v = Vox(np.zeros(3), X, Y, Z, 1.0, None)
        for (u, w), (color, depth) in self.cells.items():
            across = u - self.w // 2
            for d in range(depth):
                if side:
                    # Seen from the east the window's left is its south end (z grows to the south).
                    v.set(FACE_EAST + d, self.sill + w, EAST_SHIFT - across - 1, color)
                else:
                    v.set(across, self.sill + w, FACE_SOUTH + d, color)
        return v


def panes(f, u0, u1, v0, v1, glass, streak=True):
    """Glass from u0..u1, v0..v1 (one voxel deep), a highlight running across it as a diagonal
    streak, darker along its top edge (the frame's shadow)."""
    main, hi, deep = glass
    for u in range(u0, u1):
        for v in range(v0, v1):
            c = main
            if v >= v1 - 2:
                c = deep
            elif streak and 3 <= (u - u0) + (v - v0) - (v1 - v0) // 2 <= 5:
                c = hi
            f.put(u, v, c, 1)


def plain(moment):
    """Four panes in a wooden frame on a wooden sill with a few flowers on it: the houses' window
    (the look of the buildings' window picture)."""
    w, h = 40, 50
    f = Face(w + 8, h)
    x0 = 4
    glass = GLASS[moment]
    # The sill: wider than the frame, standing out further.
    f.rect(0, w + 8, 0, 3, WOOD_DARK, 5)
    f.rect(1, w + 7, 3, 4, WOOD_LIGHT, 5)
    # The frame.
    f.rect(x0, x0 + w, 4, h, WOOD, 3)
    f.rect(x0 + 1, x0 + w - 1, h - 2, h, WOOD_LIGHT, 3)
    panes(f, x0 + 3, x0 + w // 2 - 1, 7, h // 2 + 1, glass)
    panes(f, x0 + w // 2 + 1, x0 + w - 3, 7, h // 2 + 1, glass)
    panes(f, x0 + 3, x0 + w // 2 - 1, h // 2 + 3, h - 3, glass)
    panes(f, x0 + w // 2 + 1, x0 + w - 3, h // 2 + 3, h - 3, glass)
    # Flowers in a box on the sill.
    for i, u in enumerate(range(x0 + 4, x0 + w - 4, 6)):
        f.put(u, 4, LEAVES, 6)
        f.put(u + 1, 4, LEAVES, 6)
        f.put(u, 5, FLOWERS[i % 3], 6)
        f.put(u + 1, 5, FLOWERS[i % 3], 6)
    return f


def leaded(moment):
    """A narrower, taller window of small diamond panes in lead, in a dark wooden frame on a stone
    sill: a hall's, a chapel's side window, an old house's."""
    w, h = 36, 56
    f = Face(w + 6, h)
    x0 = 3
    main, hi, deep = LEADED[moment]
    f.rect(0, w + 6, 0, 3, STONE_DARK, 5)
    f.rect(1, w + 5, 3, 4, STONE, 5)
    f.rect(x0, x0 + w, 4, h, WOOD_DARK, 3)
    f.rect(x0 + 1, x0 + w - 1, h - 2, h, WOOD, 3)
    # One mullion down the middle, the diamonds of lead on both lights.
    f.rect(x0 + w // 2 - 1, x0 + w // 2 + 1, 4, h, WOOD_DARK, 3)
    for u in range(x0 + 3, x0 + w - 3):
        if x0 + w // 2 - 1 <= u < x0 + w // 2 + 1:
            continue
        for v in range(7, h - 3):
            a, b = (u + v) % 8, (u - v) % 8
            if a == 0 or b == 0:
                f.put(u, v, LEAD, 2)
            else:
                f.put(u, v, deep if v >= h - 5 else (hi if (a + b) % 8 == 3 and moment == "day" else main), 1)
    return f


def stained(moment):
    """A tall window with a round arch in a stone surround, its glass in colours held by lead: a
    chapel's, a hall's. Taller than the others: its sill 8 px above the floor, its arch 45 px up."""
    w, h = 40, 74
    f = Face(w + 6, h, sill=16)
    x0 = 3
    colors = STAINED[moment]
    f.rect(0, w + 6, 0, 3, STONE_DARK, 5)
    f.rect(1, w + 5, 3, 4, STONE, 5)
    r = w / 2
    cx = x0 + w / 2
    spring = h - int(r)                   # where the arch starts
    for u in range(x0, x0 + w):
        for v in range(4, h):
            du = u + 0.5 - cx
            dv = v + 0.5 - spring
            inside = v < spring or du * du + dv * dv <= r * r
            if not inside:
                continue
            glass = v >= 8 and abs(du) <= r - 4 and (v < spring or du * du + dv * dv <= (r - 4) ** 2)
            if not glass:
                f.put(u, v, STONE_LIGHT if dv > 0 and du < 0 else STONE, 3)
                continue
            # Cells of eight by eight voxels with lead between them; the colours in a pattern.
            gu, gv = int(u - x0 - 4), int(v - 8)
            if gu % 8 == 0 or gv % 8 == 0:
                f.put(u, v, LEAD, 2)
            else:
                f.put(u, v, colors[(gu // 8 + 3 * (gv // 8)) % 4], 1)
    return f


def shuttered(moment):
    """A small window of two panes with its wooden shutters open on both sides: a cottage's, a
    farmhouse's."""
    gw, h = 28, 44
    sw = 13
    f = Face(gw + 2 * sw + 4, h)
    x0 = sw + 2
    glass = GLASS[moment]
    f.rect(x0 - 2, x0 + gw + 2, 0, 3, WOOD_DARK, 5)
    f.rect(x0 - 1, x0 + gw + 1, 3, 4, WOOD_LIGHT, 5)
    f.rect(x0, x0 + gw, 4, h, WOOD, 3)
    panes(f, x0 + 3, x0 + gw // 2 - 1, 7, h - 3, glass)
    panes(f, x0 + gw // 2 + 1, x0 + gw - 3, 7, h - 3, glass)
    # The shutters: planks with dark gaps, a brace across, lying flat on the wall.
    for s0 in (0, x0 + gw + 2):
        for u in range(s0, s0 + sw):
            for v in range(6, h):
                c = SHUTTER_DARK if (u - s0) % 4 == 3 else (SHUTTER_LIGHT if (u - s0) % 4 == 0 else SHUTTER)
                f.put(u, v, c, 2)
        for v in (12, h - 8):
            f.rect(s0, s0 + sw, v, v + 2, SHUTTER_DARK, 3)
    return f


LOOKS = {"plain": plain, "leaded": leaded, "stained_glass": stained, "shuttered": shuttered}
MOMENTS = ["day", "dusk", "night"]


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for look, make in LOOKS.items():
        for moment in MOMENTS:
            face = make(moment)
            for side in (False, True):
                name = "window_" + look + ("" if moment == "day" else "_" + moment) + ("_side" if side else "") + "_3d"
                mesh = StaticMesh()
                face.vox(side).emit(mesh)
                info = mesh.export(os.path.join(out, f"{name}.glb"))
                lo, hi = info["lo"], info["hi"]
                print(f"{name}: {info['vertices']} vertices, {len(info['colors'])} colours, x {lo[0] / 2:.1f}..{hi[0] / 2:.1f} px, "
                      f"z {lo[2] / 2:.1f}..{hi[2] / 2:.1f} px, {lo[1] / 2:.1f}..{hi[1] / 2:.1f} px above the floor")


main()
