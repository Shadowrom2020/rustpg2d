"""python3 scripts/art/props/solids.py OUT_DIR [MODEL...]: the 3D models of the eight props that were the old picture pushed
out into a thin slab (`painted.py`'s `flat`: a sliver seen from the side), now real volumes built from voxels with the
figure kit's mesh writer (`scripts/art/kit/kitlib.py`; needs numpy), the same bytes every run, as `graves.py` does:

- `signpost_3d`: a post on a stone foot with three long arrow boards (pointed ends) at three heights on three of its faces, pointing east, west and north.
- `lever_3d`, `lever_on_3d`: a stone base with an iron plate and a pivot, and an iron handle with a red knob leaning
  to the west (off) or with a green knob leaning to the east (on).
- `dungeon_torch_3d`: an iron wall plate with an arm and two rings holding a wooden torch whose rag head burns
  (a small flame, orange round a yellow core; its colours glow: `emissiveFactor` = `EMISSIVE` (0.75) times the colour).
- `candle_stand_3d`, `candle_stand_out_3d`: a candelabra of dark aged brass (a round foot, a slender stem with a vase and a swelling, four thin curved arms
  ending in cups) with five slender candles, lit (small flames: an orange body, a yellow core, a pale tip) and out (a wick
  each). 11.5 px across: the stone house's pointer test hovers where the silhouette is.
- `pot_broken_3d`: the clay pot's foot and the lower part of its wall, jagged at the top and open on one side, with
  shards lying round it (the whole pot is `pot_3d`, a turned model).
- `wooden_door_3d`, `blue_door_3d`, `arched_door_3d`, `dungeon_door_3d`: a door in its frame, as a slab with a real
  depth: a frame (wood, ashlar or voussoirs), a leaf of planks recessed in the opening with iron bands, hinge straps
  and a ring or latch on both faces. The maps lay these in the *Flat* layer as exit markers, where the engine lies a
  model on its thinnest side, front up, pressed to under a pixel (`scene3d::lying`): so the front is +z (the wooden
  door, whose width runs east) or +x (the others, whose width runs north), as the old slabs' were.

Units: 64 voxels to a tile (half a world pixel each), x east, y up, z south; a model stands on the ground at the middle of
its footprint. Every model is as big on the map as the picture slab was. A model of plain colours gets a palette texture
(at most 32 colours). It prints each model's triangles and the `height` for its model definition (the mesh's own extent
in world pixels).

Put them into the example and the starter library through the editor's agent server (`write_asset` of the models,
`upsert_def` of the model definitions, `assets.render_prop` for the props' pictures, `library_send` with `replace`)
and write the starter history."""
import json
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "kit"))
import numpy as np  # noqa: E402

from kitlib import X, Y, Z, StaticMesh, Vox  # noqa: E402

S = 1.0 / 64.0  # a voxel in tiles
EMISSIVE = 0.75  # the share of a flame colour that glows

WOOD, WOOD_LIGHT, WOOD_DARK = "#8a6238", "#a2774a", "#6a4828"
IRON, IRON_LIGHT = "#35383f", "#555961"
STONE, STONE_LIGHT, STONE_DARK = "#9a9486", "#b1ab9b", "#7a7569"
BRASS, BRASS_LIGHT, BRASS_DARK = "#6b5428", "#94763a", "#43331a"
WAX, WAX_SHADE = "#efe6d0", "#d3c6a4"
FLAME_ORANGE, FLAME_YELLOW, FLAME_TIP = "#ff8a22", "#ffc247", "#ffe9a8"
FLAMES = (FLAME_ORANGE, FLAME_YELLOW, FLAME_TIP)


def grid(w, d, ax=X, ay=Y, az=Z, S=S):
    """A grid of w x d voxels (of size S tiles) on the ground, centred; cell (i, j, k): along ax, up, along az."""
    o = -(w / 2.0) * S * np.asarray(ax, float) - (d / 2.0) * S * np.asarray(az, float)
    return Vox(o, ax, ay, az, S, None)


def disc(v, cx, cz, r, j0, j1, color):
    """An octagon of cells (a round disc with few faces) round the middle cell column (cx, cz), j0 to j1 exclusive."""
    for i in range(cx - r, cx + r + 1):
        for k in range(cz - r, cz + r + 1):
            dx, dz = abs(i - cx), abs(k - cz)
            if max(dx, dz) <= r and dx + dz <= r * 1.5:
                for j in range(j0, j1):
                    v.set(i, j, k, color)


# ---------------------------------------------------------------- the signpost
def signpost():
    W = D = 66
    v = grid(W, D)
    c = W // 2
    # A stone foot and a post 6 x 6, its top a little pointed.
    v.box((c - 5, c + 5), (0, 4), (c - 5, c + 5), STONE_DARK)
    v.box((c - 5, c + 5), (3, 4), (c - 5, c + 5), STONE)
    v.box((c - 3, c + 3), (4, 58), (c - 3, c + 3), WOOD)
    v.box((c - 3, c - 1), (4, 58), (c - 3, c + 3), WOOD_DARK)
    v.box((c - 2, c + 2), (58, 60), (c - 2, c + 2), WOOD)
    v.box((c - 2, c + 2), (58, 59), (c - 2, c - 1), WOOD_DARK)
    v.box((c - 1, c + 1), (60, 61), (c - 1, c + 1), WOOD_LIGHT)

    def board(axis, sign, j0, face, tail, length, color, tone):
        """An arrow board 10 high and 3 thick laid on the post's face `face` (+1: the south or east face, -1: the north or west one),
        pointing along `axis` (0: x, 2: z) by `sign`, its tail `tail` voxels behind the post's middle and its tip, ten voxels of
        narrowing, `length` in front of it."""
        for step in range(-tail, length):
            rem = length - 1 - step
            h = min(10, 2 * (rem // 2 + 1))                    # the pointed tip
            lo = j0 + (10 - h) // 2
            a = c + sign * step - (0 if sign > 0 else 1)
            for t in range(3):
                off = (c + 3 + t) if face > 0 else (c - 4 - t)
                pos = (a, off) if axis == 0 else (off, a)
                for j in range(lo, lo + h):
                    v.set(pos[0], j, pos[1], tone if j == lo + h - 1 else (WOOD_DARK if j == lo and h == 10 else color))
        # nails near the tail end and by the post
        for step in (-tail + 2, 2):
            a = c + sign * step - (0 if sign > 0 else 1)
            off = (c + 6) if face > 0 else (c - 7)
            pos = (a, off) if axis == 0 else (off, a)
            v.set(pos[0], j0 + 5, pos[1], IRON)

    board(0, +1, 44, +1, 5, 29, WOOD_LIGHT, "#bf9361")      # east, high, on the south face
    board(0, -1, 29, -1, 5, 29, WOOD, WOOD_LIGHT)           # west, lower, on the north face
    board(2, -1, 14, +1, 5, 27, "#96693c", WOOD_LIGHT)      # north, lowest, on the east face
    return v


# ---------------------------------------------------------------- the lever
def lever(on):
    W, D = 46, 32
    v = grid(W, D)
    cx, cz = W // 2, D // 2
    # The stone base: 38 x 24 x 14, its foot darker, a lighter top, a crack; an iron plate on top with two studs.
    for i in range(4, 42):
        for k in range(4, 28):
            for j in range(14):
                edge = i in (4, 41) or k in (4, 27)
                if j == 13 and edge:
                    continue
                c = STONE_DARK if j < 3 else (STONE_LIGHT if j == 13 else STONE)
                v.set(i, j, k, c)
    v.box((6, 15), (6, 9), (27, 28), STONE_DARK)           # a crack on the south face
    v.box((cx - 8, cx + 8), (14, 16), (cz - 5, cz + 5), IRON)
    v.box((cx - 8, cx - 6), (16, 19), (cz - 5, cz - 3), IRON_LIGHT)
    v.box((cx + 6, cx + 8), (16, 19), (cz + 3, cz + 5), IRON_LIGHT)
    v.box((cx - 8, cx + 8), (14, 15), (cz - 1, cz + 1), "#1f2126")   # the slot the handle moves in
    # The pivot housing and the handle: a rod 3 x 3 leaning 27 degrees, a knob at its end.
    v.box((cx - 4, cx + 4), (16, 21), (cz - 4, cz + 4), IRON_LIGHT)
    lean = 0.5 * (1 if on else -1)
    for t in range(0, 30):
        j = 19 + t
        i = cx + int(round(lean * t))
        v.box((i - 1, i + 2), (j, j + 1), (cz - 1, cz + 2), IRON)
        v.box((i - 1, i), (j, j + 1), (cz - 1, cz + 2), IRON_LIGHT)
    tipj, tipi = 19 + 30, cx + int(round(lean * 30))
    knob, knob_dark = ("#3fae4e", "#2a7a36") if on else ("#c83a30", "#8e2420")
    for i in range(tipi - 4, tipi + 4):
        for j in range(tipj - 3, tipj + 5):
            for k in range(cz - 4, cz + 4):
                v.set(i, j, k, knob_dark if (i == tipi - 4 or k == cz - 4 or j == tipj - 3) else knob)
    v.box((tipi - 2, tipi), (tipj + 3, tipj + 5), (cz - 3, cz - 1), "#f0e8e0")
    return v


# ---------------------------------------------------------------- the dungeon torch
def dungeon_torch():
    W, D = 28, 28
    v = grid(W, D)
    cx = W // 2
    back = 4                                    # the plate's back (north)
    PLATE, PLATE_EDGE = "#4a4d57", "#6a6e78"
    # A wall plate 14 wide and 24 high, its corners cut, rivets at them; a lighter edge.
    for i in range(cx - 7, cx + 7):
        for j in range(18, 42):
            if (i in (cx - 7, cx + 6)) and (j < 20 or j > 39):
                continue
            edge = i in (cx - 7, cx + 6) or j in (18, 41)
            for k in range(back, back + 2):
                v.set(i, j, k, PLATE_EDGE if edge and k == back + 1 else PLATE)
    for (i, j) in ((cx - 5, 20), (cx + 4, 20), (cx - 5, 39), (cx + 4, 39)):
        v.set(i, j, back + 2, IRON_LIGHT)
    # The arm out from the plate to the ring.
    v.box((cx - 1, cx + 1), (28, 30), (back + 2, 14), IRON)
    # The torch: a shaft 5 x 5, wood in two tones, through two rings.
    t0, t1 = cx - 3, cx + 2
    kz = 14
    v.box((t0, t1), (16, 51), (kz, kz + 5), WOOD)
    v.box((t0, t0 + 1), (16, 51), (kz, kz + 5), WOOD_DARK)
    v.box((t1 - 1, t1), (16, 51), (kz, kz + 5), WOOD_LIGHT)
    for j0 in (23, 35):
        v.box((t0 - 1, t1 + 1), (j0, j0 + 3), (kz - 1, kz + 6), IRON)
    # The head: a rag wound on the shaft's top, charred, and a small flame: an orange body round a yellow core, a pale tip.
    v.box((t0 - 1, t1 + 1), (51, 57), (kz - 1, kz + 6), "#4a3324")
    v.box((t0 - 1, t0), (51, 57), (kz - 1, kz + 6), "#33241a")
    v.box((t0, t1), (57, 59), (kz, kz + 5), "#2c1d14")
    mid = kz + 2
    disc(v, cx - 1, mid, 3, 59, 62, FLAME_ORANGE)          # the body, round and 7 wide
    disc(v, cx - 1, mid, 2, 62, 65, FLAME_ORANGE)          # narrower
    disc(v, cx - 1, mid, 1, 65, 68, FLAME_ORANGE)
    disc(v, cx - 1, mid, 1, 63, 67, FLAME_YELLOW)          # the core, yellow, showing at the top
    v.box((cx - 1, cx), (67, 70), (mid, mid + 1), FLAME_YELLOW)
    v.box((cx - 1, cx), (70, 72), (mid, mid + 1), FLAME_TIP)
    return v


# ---------------------------------------------------------------- the candle stand
def candle_stand(lit):
    """A turned candelabra of dark aged brass: a round foot, a slender stem with vase-shaped knobs, four thin curved arms
    (each ending in a cup) and five slender candles, 11.5 px across (as the old one: the pointer test of the stone house
    hovers where the silhouette is)."""
    W = D = 25
    v = grid(W, D)
    c = W // 2

    # The foot, a low dome; the stem a plus of cells (3 wide) with knobs of five.
    disc(v, c, c, 6, 0, 2, BRASS_DARK)
    disc(v, c, c, 4, 2, 4, BRASS)
    disc(v, c, c, 3, 4, 6, BRASS_LIGHT)
    disc(v, c, c, 1, 6, 44, BRASS)
    for j0, r in ((13, 2), (24, 3)):                           # knobs: a swelling and a vase
        disc(v, c, c, r, j0, j0 + 3, BRASS_LIGHT if r == 2 else BRASS)
    disc(v, c, c, 2, 38, 42, BRASS_DARK)
    disc(v, c, c, 3, 44, 46, BRASS)                            # the top dish under the middle candle
    disc(v, c, c, 2, 46, 47, BRASS_LIGHT)

    def jof(d):
        return 29 + round((d - 2) ** 2 / 7.0)

    for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        for d in range(2, 10):
            lo = jof(d - 1) if d > 2 else jof(d)
            for j in range(lo, jof(d) + 2):
                v.set(c + dx * d, j, c + dz * d, BRASS_DARK if j == lo else BRASS)
        ex, ez, j = c + dx * 9, c + dz * 9, jof(9) + 2
        disc(v, ex, ez, 2, j, j + 1, BRASS)                    # the cup
        disc(v, ex, ez, 1, j + 1, j + 2, BRASS_LIGHT)
        candle(v, ex, ez, j + 2, j + 14, lit)
    candle(v, c, c, 47, 60, lit)
    return v


def candle(v, x, z, j0, j1, lit):
    """A slender candle 3 x 3 round the cell (x, z) from j0 to j1, cream wax, a wick or when lit a small flame."""
    v.box((x - 1, x + 2), (j0, j1), (z - 1, z + 2), WAX)
    if lit:
        disc(v, x, z, 1, j1, j1 + 3, FLAME_ORANGE)              # a plus of five cells for the body
        v.box((x, x + 1), (j1 + 3, j1 + 6), (z, z + 1), FLAME_YELLOW)
        v.box((x, x + 1), (j1 + 6, j1 + 8), (z, z + 1), FLAME_TIP)
    else:
        v.box((x, x + 1), (j1, j1 + 1), (z, z + 1), "#2e2216")


# ---------------------------------------------------------------- the broken pot
CLAY, CLAY_LIGHT, CLAY_DARK, CLAY_IN = "#b4683a", "#cc7f4b", "#8e4a2a", "#5d301c"


def pot_broken():
    """The pot's foot and the lower belly of its wall, a pixel to the voxel (the whole pot is turned from a picture): jagged at the
    top, tallest on the north-west and open to the south-east, with shards lying in front of the gap."""
    W = D = 15
    v = grid(W, D, S=2 * S)
    c = W / 2.0

    def radius(j):
        return (4.2, 5.2, 6.0, 6.6, 7.0, 7.2, 7.3, 7.3, 7.1, 6.8, 6.4, 6.0)[min(j, 11)]

    for j in range(0, 12):
        r = radius(j)
        for i in range(W):
            for k in range(D):
                dx, dz = i + 0.5 - c, k + 0.5 - c
                d = math.hypot(dx, dz)
                ang = (math.degrees(math.atan2(dz, dx)) + 360.0) % 360.0
                # the wall's height by angle: tallest toward the north-west, saw-toothed, a low gap on the south-east
                base = 2 + 10 * max(0.0, math.cos(math.radians(ang - 235.0)))
                top = int(base) + ((0, 2, 1)[int(ang // 30) % 3] if base > 5 else 0)
                top = min(top, 12)
                if j >= max(top, 2):
                    continue
                if r - 1.3 <= d <= r:
                    v.set(i, j, k, CLAY_LIGHT if (j == top - 1 and top > 4) else (CLAY_DARK if j < 1 else CLAY))
                elif d < r - 1.3 and j < 2:
                    v.set(i, j, k, CLAY_IN if j == 1 else CLAY_DARK)
    # Shards lying in front of the gap, each a little different.
    for (i0, k0, w, d) in ((10, 11, 3, 2), (5, 12, 2, 2), (12, 8, 2, 3)):
        v.box((i0, i0 + w), (0, 1), (k0, k0 + d), CLAY_LIGHT)
    return v


# ---------------------------------------------------------------- the doors (a pixel to the voxel: S2)
def plank_leaf(v, i0, i1, j0, j1, k0, k1, planks, seam, arch_top=0):
    """A leaf of vertical planks in cells i0..i1, j0..j1 (its top rounded off over `arch_top` rows), k0..k1 deep: four columns
    to a plank, the last of them its seam."""
    n = i1 - i0
    mid = i0 + n / 2.0
    for i in range(i0, i1):
        p = (i - i0) // 4
        c = seam if (i - i0) % 4 == 3 and i != i1 - 1 else planks[p % len(planks)]
        for j in range(j0, j1):
            if arch_top and j >= j1 - arch_top:
                dy = j - (j1 - arch_top) + 0.5
                if abs(i + 0.5 - mid) > (n / 2.0) * math.sqrt(max(0.0, 1.0 - (dy / arch_top) ** 2)):
                    continue
            for k in range(k0, k1):
                v.set(i, j, k, c)


def bands(v, i0, i1, rows, k0, k1, color=IRON, bolt=IRON_LIGHT):
    """Iron bands across a leaf, on both faces (one cell proud of the leaf), a rivet at each end."""
    for (ja, jb) in rows:
        for i in range(i0, i1):
            for j in range(ja, jb):
                for k in (k0 - 1, k1):
                    v.set(i, j, k, color)
        for i in (i0 + 1, i1 - 2):
            v.set(i, (ja + jb) // 2, k0 - 1, bolt)
            v.set(i, (ja + jb) // 2, k1, bolt)


def hinges(v, i0, rows, k0, k1, length=4):
    """Strap hinges from the leaf's left edge (on both faces)."""
    for j in rows:
        for t in range(length):
            for k in (k0 - 1, k1):
                v.set(i0 + t, j, k, IRON)
        v.set(i0 + length - 1, j, k0 - 1, IRON_LIGHT)
        v.set(i0 + length - 1, j, k1, IRON_LIGHT)


def ring_handle(v, ci, cj, k_front, k_back):
    """A plate and a ring on the front face, a latch on the back."""
    for (a, b) in ((0, 1), (-1, 0), (1, 0), (0, -1)):
        v.set(ci + a, cj + b, k_front, IRON)
    v.set(ci, cj, k_front, IRON_LIGHT)
    v.box((ci - 1, ci + 2), (cj, cj + 1), (k_back, k_back + 1), IRON_LIGHT)


def wooden_door():
    """25 x 33 px, 5 deep, width running east, front +z: a wooden frame with a pale stone coping, a leaf of planks with an arched top."""
    W, H, D = 25, 33, 5
    v = grid(W, D, S=2 * S)
    FR, FR_L, FR_D = "#a1642f", "#b87a3e", "#7a4a22"
    ow, spring, top = 17, 19, 29
    cx = W / 2.0
    for i in range(W):
        for j in range(H):
            inside = abs(i + 0.5 - cx) < ow / 2.0 and (j < spring or math.hypot(i + 0.5 - cx, j - spring) < ow / 2.0)
            if j >= top:
                if (i // 3) % 2 == 0 or j == top:
                    for k in range(D):
                        v.set(i, j, k, "#eee6d0" if j == H - 1 else "#d8cfb8")
                continue
            if inside:
                continue
            for k in range(D):
                v.set(i, j, k, FR_L if (i < 1 or i >= W - 1 or j >= top - 1) and k >= D - 1 else (FR_D if k < 1 else FR))
    i0, i1 = int(cx - ow / 2.0), int(cx + ow / 2.0)
    plank_leaf(v, i0, i1, 1, spring + ow // 2, 1, 4, ["#80522c", "#8e5c33", "#744a28"], "#4b2f19", arch_top=ow // 2)
    bands(v, i0, i1, [(7, 9), (19, 21)], 1, 4)
    hinges(v, i0, (8, 20), 1, 4)
    ring_handle(v, i1 - 3, 14, 4, 0)
    return v


def door_stone(v, W, H, ow, spring, rim, stones):
    """A slab of stone with an arched opening ow wide that springs at `spring`: voussoirs round the arch, blocks in a running bond
    below it, the colours alternating by block."""
    D = max(k for (_, _, k) in v.cells) + 1 if v.cells else 6
    cx = W / 2.0
    r_in, r_out = ow / 2.0, ow / 2.0 + rim
    for i in range(W):
        for j in range(H):
            dx = abs(i + 0.5 - cx)
            if j >= spring and math.hypot(dx, j - spring) >= r_out:
                continue
            if dx < r_in and (j < spring or math.hypot(dx, j - spring) < r_in):
                continue
            if j >= spring and math.hypot(dx, j - spring) < r_out:
                ang = math.degrees(math.atan2(j - spring, i + 0.5 - cx)) % 360.0
                c = stones[int(ang // 30) % 2]
            else:
                row = j // 6
                c = stones[((i + (4 if row % 2 else 0)) // 9 + row) % 2]
            for k in range(DEPTH):
                v.set(i, j, k, c)


DEPTH = 6


def blue_door():
    W, H, D = 27, 34, 6
    v = grid(W, D, -Z, Y, X, S=2 * S)
    cx = W // 2
    S1, S2, S3 = "#837a68", "#6f6757", "#968c78"
    ow, oh = 16, 25
    for i in range(W):
        for j in range(H):
            if j >= H - 2 and not (i // 3) % 2:
                continue
            if abs(i + 0.5 - W / 2.0) < ow / 2.0 and 1 <= j < 1 + oh:
                continue
            row = j // 5
            c = (S1, S2, S3)[((i + (3 if row % 2 else 0)) // 5 + row) % 3]
            if 1 + oh <= j < 4 + oh:
                c = S3           # the lintel
            for k in range(D):
                v.set(i, j, k, c)
    i0, i1 = int(W / 2.0 - ow / 2.0), int(W / 2.0 + ow / 2.0)
    plank_leaf(v, i0, i1, 1, 1 + oh, 2, 4, ["#355f94", "#3d6aa2", "#2e5282"], "#1f3558")
    bands(v, i0, i1, [(6, 8), (18, 20)], 2, 4)
    hinges(v, i0, (7, 19), 2, 4)
    ring_handle(v, i1 - 3, 13, 4, 1)
    return v


def arched_door():
    W, H, D = 30, 42, 6
    v = grid(W, D, -Z, Y, X, S=2 * S)
    ow, spring, rim = 18, 26, 6
    global DEPTH
    DEPTH = D
    door_stone(v, W, H, ow, spring, rim, ("#a39d8c", "#7c776a"))
    i0, i1 = W // 2 - ow // 2, W // 2 + ow // 2
    plank_leaf(v, i0, i1, 0, spring + ow // 2, 2, 4, ["#7a5030", "#885a36", "#6c4628"], "#47301c", arch_top=ow // 2)
    bands(v, i0, i1, [(7, 9), (20, 22)], 2, 4)
    hinges(v, i0, (8, 21), 2, 4)
    ring_handle(v, i1 - 3, 14, 4, 1)
    return v


def dungeon_door():
    W, H, D = 31, 43, 6
    v = grid(W, D, -Z, Y, X, S=2 * S)
    ow, spring, rim = 17, 27, 7
    global DEPTH
    DEPTH = D
    door_stone(v, W, H, ow, spring, rim, ("#4f525e", "#3a3c46"))
    i0, i1 = int(W / 2.0 - ow / 2.0), int(W / 2.0 + ow / 2.0)
    plank_leaf(v, i0, i1, 0, spring + ow // 2, 2, 4, ["#3b2a20", "#46322a", "#33241c"], "#1f1511", arch_top=ow // 2)
    bands(v, i0, i1, [(7, 9), (19, 21)], 2, 4)
    hinges(v, i0, (8, 20), 2, 4)
    # a lock plate with a keyhole, and a small barred window over it
    v.box((i1 - 5, i1 - 2), (12, 15), (4, 5), IRON_LIGHT)
    v.box((i1 - 4, i1 - 3), (13, 14), (4, 5), "#14151a")
    cx = W // 2
    v.box((cx - 2, cx + 2), (27, 31), (4, 5), IRON)
    v.box((cx - 1, cx + 1), (28, 30), (4, 5), "#0d0e12")
    ring_handle(v, i0 + 3, 10, 4, 1)
    return v


MODELS = {
    "signpost_3d": lambda: signpost(),
    "lever_3d": lambda: lever(False),
    "lever_on_3d": lambda: lever(True),
    "dungeon_torch_3d": lambda: dungeon_torch(),
    "candle_stand_3d": lambda: candle_stand(True),
    "candle_stand_out_3d": lambda: candle_stand(False),
    "pot_broken_3d": lambda: pot_broken(),
    "wooden_door_3d": lambda: wooden_door(),
    "blue_door_3d": lambda: blue_door(),
    "arched_door_3d": lambda: arched_door(),
    "dungeon_door_3d": lambda: dungeon_door(),
}
# What glows (the flames' colours: the engine reads `emissiveFactor` of a model of plain colours).
GLOWS = {"dungeon_torch_3d": FLAMES, "candle_stand_3d": FLAMES}


def glow(path, colours):
    """Gives the materials of `colours` an emissive factor equal to their colour: rewrites the glb's JSON."""
    b = open(path, "rb").read()
    jl = struct.unpack("<I", b[12:16])[0]
    j = json.loads(b[20:20 + jl])
    rest = b[20 + jl:]
    lit = {c.lower() for c in colours}
    for m in j["materials"]:
        if m["name"].lower() in lit:
            m["emissiveFactor"] = [round(c * EMISSIVE, 6) for c in m["pbrMetallicRoughness"]["baseColorFactor"][:3]]
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    out = b[:12] + struct.pack("<I", len(js)) + b[16:20] + js + rest
    out = out[:8] + struct.pack("<I", len(out)) + out[12:]
    open(path, "wb").write(out)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "."
    only = sys.argv[2:]
    os.makedirs(out, exist_ok=True)
    report = {}
    for name, build in MODELS.items():
        if only and name not in only:
            continue
        mesh = StaticMesh()
        build().emit(mesh)
        path = os.path.join(out, f"{name}.glb")
        info = mesh.export(path)
        if name in GLOWS:
            glow(path, GLOWS[name])
        lo, hi = info["lo"], info["hi"]
        h = round(hi[1] * 32, 1)
        report[name] = h
        print(f"{name}: {info['vertices']} vertices, {info['triangles']} triangles, {len(info['colors'])} colours, "
              f"{(hi[0] - lo[0]) * 32:.1f} x {(hi[2] - lo[2]) * 32:.1f} px footprint, height {h} px")
    with open(os.path.join(out, "report.json"), "w") as f:
        json.dump(report, f, indent=1)


main()
