"""python3 scripts/art/props/doors.py OUT_DIR: the 3D models of the doors put into walls (the props *Door*
and *Front Door*, each shut and open: `door_room_3d.glb`, `door_room_open_3d.glb`, `door_front_3d.glb`,
`door_front_open_3d.glb`; since 0.41 the *Doorway*, the room door's frame alone, `doorway_3d.glb`, and the
*Curtain*, drawn and gathered: `curtain_3d.glb`, `curtain_open_3d.glb`), built from voxels with the figure
kit's mesh writer, the same bytes each run.

A door is a frame with a leaf: the frame (two posts and a lintel, a threshold) fills the wall's whole
thickness and height, so it closes the gap in a wall on both faces and on top; the leaf is a plank door
that fills the opening. Units: two voxels to a world pixel, as the windows; the models' definitions draw
them 48 px tall (`height: 48`, `stand: 96`: the walls' height).

The model faces south: its origin is the middle of the prop's hitbox (32 x 8 px, snapping to 32 px like the
thin walls, a thin wall piece's footprint: the door's feet are the wall piece's feet), on the ground. The
frame is 64 voxels wide, 16 deep (z from -8 to +8: the hitbox) and 96 tall. The opening is 48 voxels (24 px)
wide and 84 voxels (42 px) tall; the leaf fills it, 4 voxels thick (a threshold 1 px high on the ground).

- **shut**: the leaf in the opening, hinged on the west post, the handle on the east side.
- **open**: the leaf swung a quarter turn on its hinge toward the south (the way the model faces: the
  room side of a door), standing along the west post, so the opening is free. It reaches 23 px past the
  frame's south face; the hitbox stays the frame's (the open state is not solid).

The props turned to face another way turn the model and the hitbox together (`PropDef::turns`), so one door
fits a wall running in any direction (east and west: the leaf swings toward the east or west).

- **Door** (`door_room`): a light wooden frame, a leaf of vertical planks with two battens, strap hinges
  and an iron latch handle on both faces.
- **Front door** (`door_front`): a darker, heavier frame (a thicker lintel), a leaf of dark planks with three
  iron bands riveted across it, strap hinges and an iron ring on both faces.

Put them into the example and the starter library through the editor (`write_asset`, `upsert_def` of the
models and the props, then `library_send` of the props with `replace`) and write the starter history."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "kit"))

from kitlib import StaticMesh, Vox, X, Y, Z  # noqa: E402
import numpy as np  # noqa: E402

HALF_W, HALF_D, TALL = 32, 8, 96      # the frame (voxels): x -32..32, z -8..8, y 0..96
OPEN_W = 24                           # the opening is x -24..24
LEAF_T = 2                            # half the leaf's thickness

LOOKS = {
    "room": dict(
        frame="#6e4c2e", frame_light="#8a6440", frame_dark="#4a3220", lintel=12, threshold="#4a3220",
        plank=["#9a7248", "#8c6640"], seam="#5e4228", batten="#7a5636", batten_dark="#4e3624",
        iron="#2c2c32", iron_light="#4a4a52", bands=[], rivets=False, ring=False,
    ),
    "front": dict(
        frame="#3e2a1c", frame_light="#5a3e28", frame_dark="#2a1c12", lintel=16, threshold="#2a1c12",
        plank=["#5c3f28", "#523822"], seam="#2e1f14", batten="#4a3220", batten_dark="#2e1f14",
        iron="#2a2c30", iron_light="#5c5f66", bands=[(10, 18), (40, 48), (68, 76)], rivets=True, ring=True,
    ),
}


def grid():
    return Vox(np.zeros(3), X, Y, Z, 1.0, None)


def frame(v, look):
    """Two posts, a lintel, a threshold: the wall's whole thickness. The faces carry a lighter casing
    along the opening's edge, so the frame reads as a frame on both faces."""
    c = look
    lintel_y = TALL - c["lintel"]
    # Posts and lintel in one block of wood.
    v.box((-HALF_W, -OPEN_W), (0, TALL), (-HALF_D, HALF_D), c["frame"])
    v.box((OPEN_W, HALF_W), (0, TALL), (-HALF_D, HALF_D), c["frame"])
    v.box((-OPEN_W, OPEN_W), (lintel_y, TALL), (-HALF_D, HALF_D), c["frame"])
    # The threshold: a low sill across the opening.
    v.box((-OPEN_W, OPEN_W), (0, 2), (-HALF_D, HALF_D), c["threshold"])
    # The casing: a lighter band 2 voxels wide round the opening on both faces, the top edge lighter.
    for k in (HALF_D - 1, -HALF_D):
        v.box((-OPEN_W - 3, -OPEN_W), (2, lintel_y + 3), (k, k + 1), c["frame_light"])
        v.box((OPEN_W, OPEN_W + 3), (2, lintel_y + 3), (k, k + 1), c["frame_light"])
        v.box((-OPEN_W - 3, OPEN_W + 3), (lintel_y, lintel_y + 3), (k, k + 1), c["frame_light"])
    # The foot of each post and the lintel's top: darker.
    v.box((-HALF_W, -OPEN_W), (0, 3), (-HALF_D, HALF_D), c["frame_dark"])
    v.box((OPEN_W, HALF_W), (0, 3), (-HALF_D, HALF_D), c["frame_dark"])
    v.box((-HALF_W, HALF_W), (TALL - 2, TALL), (-HALF_D, HALF_D), c["frame_dark"])


def leaf_cells(look):
    """The leaf in its own coordinates: u across from the hinge (0..48), y up, t through its thickness
    (-2..2, +t the south face); a dict of (u, y, t) to a colour. The same on both faces."""
    c = look
    top = TALL - c["lintel"]
    cells = {}
    for u in range(2 * OPEN_W):
        plank = u // 8
        for y in range(2, top):
            for t in range(-LEAF_T, LEAF_T):
                col = c["plank"][plank % 2]
                if u % 8 == 7 or u % 8 == 0 and u > 0:
                    col = c["seam"]
                # A knot or two, so the planks are not flat colour.
                if (u * 7 + y * 3) % 61 == 0 and 0 < u % 8 < 7:
                    col = c["seam"]
                cells[(u, y, t)] = col
    for sign in (1, -1):                                 # the south face, the north face
        def layer(n):
            return LEAF_T + n if sign > 0 else -LEAF_T - 1 - n
        for lo, hi in c["bands"]:
            for u in range(2 * OPEN_W):
                for y in range(lo, hi):
                    cells[(u, y, layer(0))] = c["iron"] if (y - lo) % 8 else c["iron_light"]
            if c["rivets"]:
                for u in range(3, 2 * OPEN_W, 9):
                    cells[(u, (lo + hi) // 2, layer(0))] = c["iron_light"]
        if not c["bands"]:
            # Two battens (a room door's), across the planks near the top and the bottom.
            for u in range(2 * OPEN_W):
                for y in list(range(12, 18)) + list(range(top - 22, top - 16)):
                    cells[(u, y, layer(0))] = c["batten"] if (y % 6) else c["batten_dark"]
        # Strap hinges on the hinge side, in iron.
        for y0 in ((22, top - 28) if not c["bands"] else (3, top - 8)):
            for u in range(0, 14):
                for y in range(y0, y0 + 3):
                    cells[(u, y, layer(1))] = c["iron"]
            cells[(13, y0 + 1, layer(1))] = c["iron_light"]
        # The handle on the free side: a latch (room door) or a ring (front door).
        if c["ring"]:
            cx, cy, r = 38, 52, 5
            for u in range(cx - r, cx + r + 1):
                for y in range(cy - r, cy + r + 1):
                    if r - 1.6 <= ((u - cx) ** 2 + (y - cy) ** 2) ** 0.5 <= r + 0.4:
                        cells[(u, y, layer(2))] = c["iron_light"]
            for u in range(cx - 1, cx + 1):
                for y in range(cy + r - 1, cy + r + 2):
                    cells[(u, y, layer(2))] = c["iron"]
        else:
            for u in range(40, 44):
                for y in range(40, 44):
                    for n in range(1, 4):
                        cells[(u, y, layer(n))] = c["iron"]
            for u in range(36, 44):
                for y in range(41, 43):
                    cells[(u, y, layer(3))] = c["iron_light"]
            for u in range(39, 45):
                for y in range(38, 46):
                    cells[(u, y, layer(1))] = c["iron_light"]
    return cells


def door(look_name, opened):
    look = LOOKS[look_name]
    v = grid()
    frame(v, look)
    for (u, y, t), col in leaf_cells(look).items():
        if not opened:
            # In the opening, hinged on the west post: u runs east, t south.
            v.set(-OPEN_W + u, y, t, col)
        else:
            # A quarter turn about the hinge toward the south: u runs south from the frame's south
            # face, t runs west (the leaf's south face looks at the post).
            v.set(-OPEN_W + 2 - LEAF_T - t, y, HALF_D + u, col)
    return v


# The curtain's cloth: a deep red wool with its folds in two shades, on an iron rod under the lintel.
CLOTH = ["#7a2a26", "#69231f", "#8c3430"]
CLOTH_HEM = "#4e1a17"
ROD = "#2c2c32"


def doorway():
    """The room door's frame alone: an opening in a wall with nothing in it."""
    v = grid()
    frame(v, LOOKS["room"])
    return v


def curtain(opened):
    """The room door's frame with a curtain on a rod under the lintel: drawn across the opening (in
    folds, a hand's width above the threshold), or gathered to both posts and tied back."""
    look = LOOKS["room"]
    v = grid()
    frame(v, look)
    top = TALL - look["lintel"]
    # The rod across the opening, just under the lintel, in the middle of the wall's thickness.
    v.box((-OPEN_W, OPEN_W), (top - 3, top - 1), (-1, 1), ROD)
    if not opened:
        for x in range(-OPEN_W, OPEN_W):
            fold = (x + OPEN_W) // 4
            # Folds stand out a voxel to either side in turn; the cloth hangs to 6 voxels above the floor.
            z0 = -2 if fold % 2 == 0 else -1
            col = CLOTH[fold % 3]
            v.box((x, x + 1), (6, top - 3), (z0, z0 + 2), col)
            v.box((x, x + 1), (6, 9), (z0, z0 + 2), CLOTH_HEM)
    else:
        for side in (-1, 1):
            # A bunch of cloth against each post, tied back at two thirds of its height.
            x0, x1 = (-OPEN_W, -OPEN_W + 9) if side < 0 else (OPEN_W - 9, OPEN_W)
            for x in range(x0, x1):
                fold = (x - x0) // 3
                v.box((x, x + 1), (4, top - 3), (-3, 3), CLOTH[fold % 3])
            v.box((x0, x1), (4, 7), (-3, 3), CLOTH_HEM)
            v.box((x0, x1), (44, 47), (-4, 4), "#b08a3a")      # the tie-back cord
    return v


def export(v, out, name):
    mesh = StaticMesh()
    v.emit(mesh)
    info = mesh.export(os.path.join(out, f"{name}.glb"))
    lo, hi = info["lo"], info["hi"]
    print(f"{name}: {info['vertices']} vertices, {len(info['colors'])} colours, x {lo[0] / 2:.1f}..{hi[0] / 2:.1f} px, "
          f"z {lo[2] / 2:.1f}..{hi[2] / 2:.1f} px, {lo[1] / 2:.1f}..{hi[1] / 2:.1f} px above the floor")


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for look in LOOKS:
        for opened in (False, True):
            export(door(look, opened), out, "door_" + look + ("_open" if opened else "") + "_3d")
    export(doorway(), out, "doorway_3d")
    export(curtain(False), out, "curtain_3d")
    export(curtain(True), out, "curtain_open_3d")


main()
