"""python3 scripts/art/props/graves.py OUT_DIR: the 3D models of the graveyard's *Tombstone* and *Grave Cross*
(`tombstone_3d.glb`, `grave_cross_3d.glb`) as real volumes, built from voxels with the figure kit's mesh
writer (`scripts/art/kit/kitlib.py`; needs numpy), the same bytes each run. (`painted.py` made them as the
old picture on a flat card: a sliver seen from the side.)

Units: 64 voxels to a tile (half a world pixel each), x east, y up, z south; the model stands on the ground
at the middle of its footprint. Both models are as big on the map as the painted ones were.

- **Tombstone** (37 x 62 voxels = 18.5 x 31 px, 15 voxels deep): a plinth of dark weathered stone, a slab
  9 voxels thick with a rounded top, an engraved cross cut into both faces (so it reads from the south
  and the north), a lighter worn edge, darker rain streaks, a chipped corner and moss on its lower west
  side and the plinth's top.
- **Grave cross** (33 x 65 voxels = 16.5 x 32.5 px): a wooden cross whose beam is 6 voxels square, in
  planks of two browns, bound with a rope at the crossing, on a small stepped mound of earth with a stone
  at its foot.

Colours are few and patches are coarse on purpose: a model of plain colours gets a palette texture of its
own (at most 32 colours) and every patch costs triangles. It prints each model's triangles and the
`height` for its model definition (the mesh's extent in world pixels).

Put them into the example and the starter library through the editor's agent server (`write_asset` of the
models, `upsert_def` of the model definitions, `assets.render_prop` for the props' pictures,
`library_send` with `replace`) and write the starter history."""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "kit"))
import numpy as np  # noqa: E402

from kitlib import X, Y, Z, StaticMesh, Vox  # noqa: E402

S = 1.0 / 64.0  # a voxel in tiles

STONE, STONE_LIGHT, STONE_DARK = "#8d8a7e", "#a6a291", "#716f66"
STREAK = "#7c7a6f"
PLINTH, PLINTH_LIGHT, PLINTH_DARK = "#5d5a52", "#6f6c62", "#48463f"
CUT, CUT_DEEP = "#55534b", "#3d3b35"
MOSS, MOSS_DARK, MOSS_LIGHT = "#5f7a3a", "#475f2b", "#7e9648"
WOOD, WOOD_LIGHT, WOOD_DARK = "#7a5636", "#8e6841", "#5e4128"
ROPE, ROPE_DARK = "#b39a6a", "#8a744c"
EARTH, EARTH_DARK, EARTH_LIGHT = "#76593a", "#5f4630", "#8a6c48"
PEBBLE = "#85816f"


def grid(w, d):
    """A grid of w x d voxels on the ground, centred; cell (i, j, k): x i, up j, z k."""
    return Vox(np.array([-w / 2, 0.0, -d / 2]) * S, X, Y, Z, S, None)


def tombstone():
    W, D, H = 37, 15, 62
    PH = 7                                   # the plinth
    SW, SD = 31, 9                           # the slab
    v = grid(W, D)
    # The plinth: a wider block, its top edge lighter, moss on its top at the west end.
    for i in range(W):
        for k in range(D):
            for j in range(PH):
                c = PLINTH_DARK if j < 2 else PLINTH
                if j == PH - 1:
                    c = PLINTH_LIGHT
                v.set(i, j, k, c)
    for i in range(0, 10):
        for k in range(0, 4):
            v.set(i, PH - 1, k, MOSS_DARK)
    for i in range(W - 7, W):
        for k in range(D - 4, D):
            v.set(i, PH - 1, k, PLINTH_DARK)
    # The slab, 31 wide, rounded top.
    i0, k0 = (W - SW) // 2, (D - SD) // 2
    r = SW / 2.0
    arch0 = H - r                            # where the half circle starts
    for j in range(PH, H):
        half = r if j + 0.5 <= arch0 else math.sqrt(max(0.0, r * r - (j + 0.5 - arch0) ** 2))
        for i in range(SW):
            if abs(i + 0.5 - r) > half:
                continue
            for k in range(SD):
                v.set(i0 + i, j, k0 + k, STONE)
    # Chipped corner (north-east, top of the arch's shoulder) and a worn lower west corner.
    for (i, j) in ((i0 + SW - 1, PH), (i0 + SW - 2, PH), (i0 + SW - 1, PH + 1), (i0, PH), (i0, PH + 1)):
        for k in range(k0, k0 + SD):
            if (i, j, k) in v.cells and (k - k0) % 3 != 1:
                del v.cells[(i, j, k)]
    cells = v.cells

    def paint(i, j, k, c):
        if (i, j, k) in cells:
            cells[(i, j, k)] = c

    # The worn rim: the slab's outline one voxel in is lighter on both faces; the outer edge darker below.
    for (i, j, k), c in list(cells.items()):
        if j < PH or c != STONE:
            continue
        if (i, j + 1, k) not in cells and j > H - 14:
            cells[(i, j, k)] = STONE_LIGHT
    # Rain streaks: dark vertical runs from the top down, in coarse columns, on both faces.
    for ci, depth in ((i0 + 6, 18), (i0 + 23, 14)):
        for j in range(H - 8 - depth, H - 8):
            for k in (k0, k0 + SD - 1):
                for i in (ci, ci + 1):
                    paint(i, j, k, STREAK)
    # The engraved cross, cut into both faces: two voxels deep at its middle (the cut's floor darker).
    cx = i0 + SW // 2
    cy = PH + 32                             # the crossing's height
    cross = [(cx - 1, cx + 1, cy - 20, cy + 14), (cx - 7, cx + 8, cy + 4, cy + 7)]
    for (a, b, lo, hi) in cross:
        for i in range(a, b):
            for j in range(lo, hi):
                for k, step in ((k0, 1), (k0 + SD - 1, -1)):
                    if (i, j, k) in cells:
                        del cells[(i, j, k)]
                    paint(i, j, k + step, CUT_DEEP)
    # Moss: the lower west side and the base of the slab, thicker at the foot, a little on the shoulder.
    for j in range(PH, PH + 8):
        for i in range(i0, i0 + 14 - (j - PH)):
            for k in range(k0, k0 + SD):
                paint(i, j, k, MOSS_DARK if j < PH + 3 else MOSS)
    for j in range(PH + 8, PH + 12):
        for i in range(i0, i0 + 3):
            for k in (k0, k0 + SD - 1):
                paint(i, j, k, MOSS_LIGHT)
    for i in range(i0 + SW - 8, i0 + SW):
        for k in range(k0, k0 + SD):
            paint(i, PH, k, MOSS_DARK)
            paint(i, PH + 1, k, MOSS)
    for i in range(i0 + 3, i0 + 9):
        for k in range(k0, k0 + 3):
            paint(i, H - 7, k, MOSS)
    return v


def grave_cross():
    W, D, H = 34, 34, 65
    v = grid(W, D)
    cx = W // 2
    # The mound: three flat steps, a disc each, earth lighter on the top step, a stone at its foot.
    for j, (rad, c) in enumerate(((15.5, EARTH_DARK), (15.5, EARTH_DARK), (12.5, EARTH), (12.5, EARTH), (9.5, EARTH_LIGHT), (9.5, EARTH_LIGHT))):
        for i in range(W):
            for k in range(D):
                dx, dz = abs(i + 0.5 - W / 2), abs(k + 0.5 - D / 2)
                if max(dx, dz) <= rad and dx + dz <= rad * 1.5:
                    v.set(i, j, k, c)
    for i in range(cx + 5, cx + 11):             # a small stone at its south-east foot
        for k in range(D - 11, D - 5):
            for j in range(0, 4):
                if (i - cx - 8) ** 2 + (k - (D - 8)) ** 2 <= 9 - j:
                    v.set(i, j, k, PEBBLE)
    foot = 6
    # The post, 6 x 6, from the mound's top up to the top of the model, in planks of two browns.
    ps, pk = cx - 3, D // 2 - 3
    for j in range(foot - 2, H):
        for i in range(ps, ps + 6):
            for k in range(pk, pk + 6):
                c = WOOD_DARK if (i == ps or k == pk) else WOOD
                v.set(i, j, k, c)
    # The beam: 30 wide, 6 high and 6 deep, through the post, its ends cut square, one end lighter.
    by = 40
    for i in range(cx - 15, cx + 15):
        for j in range(by, by + 6):
            for k in range(pk, pk + 6):
                c = WOOD_LIGHT if j > by + 2 else WOOD
                v.set(i, j, k, c)
    # The rope: a binding round the crossing, two turns and a loose end hanging on the south face.
    for j in (by - 1, by + 6):
        for i in range(cx - 4, cx + 4):
            for k in range(pk - 1, pk + 7):
                if i in (cx - 4, cx + 3) or k in (pk - 1, pk + 6):
                    v.set(i, j, k, ROPE)
    for j in range(by - 6, by):
        v.set(cx + 1, j, pk + 6, ROPE_DARK)
        v.set(cx + 1, j, pk + 7, ROPE)
    return v


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, vox in (("tombstone_3d", tombstone()), ("grave_cross_3d", grave_cross())):
        mesh = StaticMesh()
        vox.emit(mesh)
        info = mesh.export(os.path.join(out, f"{name}.glb"))
        lo, hi = info["lo"], info["hi"]
        print(f"{name}: {info['vertices']} vertices, {info['triangles']} triangles, {len(info['colors'])} colours, "
              f"{(hi[0] - lo[0]) * 32:.1f} x {(hi[2] - lo[2]) * 32:.1f} px footprint, height {hi[1] * 32:.1f} px")


main()
