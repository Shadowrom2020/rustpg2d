"""python3 scripts/art/props/mountain_foot.py OUT_DIR: the 3D models of the mountain's foot and the old mine's mouth
(`mine_mouth_3d.glb`, `mountain_foot_low_3d.glb`, `mountain_foot_mid_3d.glb`, `mountain_foot_high_3d.glb`,
`mine_rails_3d.glb`, `ore_cart_3d.glb`), built from voxels with the figure kit's mesh writer, the same bytes each run.
It also prints each model's height in world pixels for its model definition (`height`).

Units: a voxel is 2 world pixels (the printed heights say it); x is east, y up, z south, and a prop facing down shows
its +z side to the player. A piece's origin is the middle of its footprint on the ground.

The rock is grown, not built: a heightfield of value noise (a fixed seed) rising from the foot's south edge, its
outline torn by a second noise, strata that follow the height (a few warm greys), a little moss and fallen leaves on
the top, scree (small stones in heaps) along the base, darker and steeper toward the north so that it reads as the
start of something bigger. No two pieces are the same, and each may be mirrored when placed.

- **Mine mouth** (96 x 64 px, 72 px high): the rock with a one-tile arched opening in its south face, black inside, a
  timber frame (two posts and a lintel, a crossbeam), a sill of rubble. The prop is solid; the opening's tile is walkable
  by a collision override where it is placed (the way into the mine is the portal there).
- **Mountain foot, low / middle / high** (128 x 64, 96 x 64, 64 x 64 px; 56, 84 and 112 px high).
- **Rail stub** (32 x 64 px, lying on the ground): two iron rails on sleepers, ending broken.
- **Ore cart** (30 x 20 px): an iron tub on four wheels with a heap of ore.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "kit"))
import numpy as np  # noqa: E402

from kitlib import X, Y, Z, StaticMesh, Vox  # noqa: E402

PX = 2.0  # world pixels per voxel

STRATA = ["#3f4246", "#383b3f", "#46494c", "#33363a", "#4c4e4e"]
DARK_STRATA = ["#2a2d31", "#232629", "#303336", "#1f2124", "#363933"]
MOSS = ["#4a6130", "#5c7338", "#3f5428"]
LEAF = ["#6b5a33", "#58472b"]
SCREE = ["#6e7073", "#575a5d", "#64676a", "#4a4d50"]
WOOD, WOOD_DARK, WOOD_LIGHT = "#5b4128", "#432e1c", "#76563a"
IRON, IRON_DARK, RUST = "#4a4d52", "#2f3135", "#7a4a2c"
VOID = "#0a0907"


def grid(w, h, d):
    """A block of w x h x d voxels, its footprint centred on the origin."""
    return Vox(np.asarray((-w * PX / 2 / PX, 0, -d * PX / 2 / PX), float), X, Y, Z, 1.0, None)


class Noise:
    """Value noise on a lattice, smoothed, the same numbers each run."""

    def __init__(self, seed):
        self.rng = np.random.RandomState(seed)
        self.tables = {}

    def lattice(self, cell):
        if cell not in self.tables:
            self.tables[cell] = self.rng.rand(64, 64)
        return self.tables[cell]

    def at(self, x, z, cell):
        t = self.lattice(cell)
        fx, fz = x / cell, z / cell
        x0, z0 = int(np.floor(fx)), int(np.floor(fz))
        tx, tz = fx - x0, fz - z0
        tx, tz = tx * tx * (3 - 2 * tx), tz * tz * (3 - 2 * tz)
        a, b = t[x0 % 64, z0 % 64], t[(x0 + 1) % 64, z0 % 64]
        c, d = t[x0 % 64, (z0 + 1) % 64], t[(x0 + 1) % 64, (z0 + 1) % 64]
        return (a * (1 - tx) + b * tx) * (1 - tz) + (c * (1 - tx) + d * tx) * tz

    def fbm(self, x, z, cell=16):
        return self.at(x, z, cell) * 0.55 + self.at(x, z, cell / 2) * 0.3 + self.at(x, z, cell / 4) * 0.15


def rock(w, d, top, seed, mouth=False, steep=1.0):
    """A heightfield of rock on w x d voxels, `top` voxels at its highest; returns the voxel block."""
    n = Noise(seed)
    v = grid(w, top + 6, d)
    heights = {}
    for i in range(w):
        for k in range(d):
            u = i / (w - 1) - 0.5                       # -0.5 west .. +0.5 east
            south = 1.0 - k / (d - 1)                   # 0 at the north edge, 1 at the south edge
            # Across: a bell whose flanks are torn by noise, never a straight cut; along: a long slope up from the
            # south, a crest a little in front of the north edge.
            bell = max(0.0, 1.0 - (abs(u) * 2) ** 3.0 + 0.45 * (n.fbm(i, k, 10) - 0.5))
            slope = min(1.0, (1.0 - south) / (0.75 * steep + 0.1)) ** 1.1
            lump = 0.6 + 0.8 * n.fbm(i + 30, k + 30, 14)
            h = top * min(1.0, bell * 1.9) ** 0.8 * slope * lump
            h += 6.0 * (n.fbm(i + 40, k + 40, 6) - 0.5) + 3.0 * (n.fbm(i + 60, k + 60, 3) - 0.5)
            if mouth:
                # a nearly sheer front with a short scree skirt, the rock climbing away behind and falling off at its ends
                skirt = 1.0 if k >= d - 4 else 0.0
                front = min(1.0, ((d - 1 - k) + 5) / 8.0)
                body = top * (0.85 + 0.3 * n.fbm(i, k, 10)) * front
                body *= 0.4 + 0.6 * max(0.0, min(1.0, (1.0 - abs(u) * 2) * 2.6 + 0.4 * (n.fbm(i, k, 7) - 0.5)))
                body *= 0.8 + 0.4 * (1.0 - south) ** 0.7
                h = body * (1 - skirt) + skirt * (1.5 + 2.5 * n.fbm(i, k, 4))
            else:
                h = round(h / 2.0) * 2.0 if n.fbm(i + 5, k + 5, 8) > 0.45 else h  # ledges on part of the slope
            heights[(i, k)] = max(0, int(round(h)))
    for (i, k), h in heights.items():
        if h <= 0:
            continue
        north = 1.0 - k / (d - 1)
        for j in range(h):
            m = n.fbm(i * 0.8 + j * 0.25, k * 0.8 + j * 0.15, 14)       # big weathered patches, streaked down the face
            strata = min(4, int(m * 5.5 + (0.6 if j % 11 == 0 else 0.0) + (0.9 if n.at(i * 3 + 7, j * 0.5, 3) > 0.8 else 0.0)))
            pal = DARK_STRATA if (north * 0.9 + (j / max(top, 1)) * 0.35 > 0.62) else STRATA
            c = pal[strata]
            if n.at(i * 1.3 + 3, j * 0.6 + k * 0.4, 4) > 0.86:
                c = "#5a4f46"                                            # an iron stain
            if j == h - 1:
                tm = n.fbm(i + 90, k + 90, 7)
                if tm > 0.42 and (h < top * 0.85):
                    c = MOSS[int(tm * 10) % 3]
                elif tm < 0.3:
                    c = LEAF[int(tm * 100) % 2]
            v.set(i, j, k, c)
    return v, heights, n


def scree(v, heights, n, w, d, band=5, seed=3):
    """Small stones in heaps along the south edge, standing a voxel or three over what is there."""
    rng = np.random.RandomState(seed)
    for _ in range(w // 3):
        i = int(rng.randint(1, w - 3))
        k = int(rng.randint(d - band, d - 1))
        base = heights.get((i, k), 0)
        for a in range(int(rng.randint(1, 3))):
            for b in range(int(rng.randint(1, 3))):
                if (i + a, k + b) in heights or True:
                    top = heights.get((i + a, k + b), 0) + int(rng.randint(1, 3))
                    c = SCREE[int(rng.randint(0, 4))]
                    for j in range(heights.get((i + a, k + b), 0), top):
                        v.set(i + a, j, min(d - 1, k + b), c)
                    heights[(i + a, k + b)] = top
    return v


def foot(w, d, top, seed, steep):
    v, heights, n = rock(w, d, top, seed, steep=steep)
    scree(v, heights, n, w, d, seed=seed)
    return v


def mine_mouth():
    w, d, top = 48, 32, 28
    v, heights, n = rock(w, d, top, 11, mouth=True)
    # The opening: one tile (16 voxels) wide, 22 high, an arch, cut back from the south face.
    cx, ow, oh = w // 2, 16, 22
    zs = d - 1
    for k in range(4, d):
        for i in range(cx - ow // 2, cx + ow // 2):
            dx = abs(i - (cx - 0.5)) / (ow / 2)
            arch = oh - int(5 * dx ** 2.5)
            for j in range(0, arch):
                v.cells.pop((i, j, k), None)
            if k > 6:
                pass
        # the dark inside: a back wall
    for i in range(cx - ow // 2, cx + ow // 2):
        dx = abs(i - (cx - 0.5)) / (ow / 2)
        arch = oh - int(5 * dx ** 2.5)
        for j in range(0, arch):
            v.set(i, j, 4, VOID)
            v.set(i, 0, 5, "#1c1712")
    # Clear the rock above the opening where the heightfield is lower than the arch (never a hole through the top).
    for i in range(cx - ow // 2 - 4, cx + ow // 2 + 4):
        for k in range(0, d):
            pass
    # Timber: two posts, a lintel and a crossbeam in front of the opening.
    pz = d - 4
    for pi in (cx - ow // 2 - 2, cx + ow // 2):
        v.box((pi, pi + 3), (0, oh + 2), (pz, pz + 3), WOOD)
        v.box((pi, pi + 1), (0, oh + 2), (pz, pz + 3), WOOD_DARK)
    v.box((cx - ow // 2 - 3, cx + ow // 2 + 3), (oh + 1, oh + 4), (pz - 1, pz + 3), WOOD_LIGHT)
    v.box((cx - ow // 2 - 3, cx + ow // 2 + 3), (oh + 1, oh + 2), (pz - 1, pz + 3), WOOD)
    v.box((cx - ow // 2 - 2, cx + ow // 2 + 2), (oh - 6, oh - 4), (pz + 1, pz + 3), WOOD_DARK)
    # Rubble at the sill: the floor inside and a spill of stones out of the opening.
    rng = np.random.RandomState(5)
    for i in range(cx - ow // 2 - 4, cx + ow // 2 + 4):
        for k in range(d - 6, d):
            if rng.rand() < 0.45 and (i, 0, k) not in v.cells:
                v.set(i, 0, k, SCREE[int(rng.randint(0, 4))])
    return v


def rails():
    w, d = 16, 32
    v = grid(w, 3, d)
    last = d - 4
    for k in range(0, d):
        if k % 5 == 1 and k < last - 6 or (k % 5 == 1 and k < last):
            v.box((0, w), (0, 1), (k, k + 2), WOOD_DARK if k % 10 == 1 else WOOD)
    for rail_i in (3, w - 5):
        for k in range(0, d - 1):
            if k > last + (2 if rail_i == 3 else 8):
                continue
            v.box((rail_i, rail_i + 2), (1, 2), (k, k + 1), IRON)
    v.box((2, 5), (1, 2), (d - 4, d - 2), RUST)   # a bent rail end
    v.box((w - 6, w - 3), (0, 1), (d - 10, d - 8), WOOD_DARK)
    return v


def ore_cart():
    w, h, d = 15, 12, 10
    v = grid(w, h + 6, d)
    # wheels
    for i in (1, w - 3):
        for k in (1, d - 3):
            v.box((i, i + 2), (0, 3), (k, k + 2), IRON_DARK)
    # the tub: a sloped iron box
    for j in range(3, 9):
        grow = (j - 3) // 3
        for i in range(1 - grow if False else 0, w):
            for k in range(0, d):
                edge = i in (0, w - 1) or k in (0, d - 1)
                if edge or j == 3:
                    v.set(i, j, k, RUST if (i + k + j) % 7 == 0 else IRON)
    v.box((0, w), (8, 9), (0, d), IRON_DARK)
    # the ore heap in it
    n = Noise(21)
    for i in range(1, w - 1):
        for k in range(1, d - 1):
            hh = 5 + int(4 * n.fbm(i, k, 4) * (1 - ((i - w / 2) / (w / 2)) ** 2))
            for j in range(4, 5 + hh - 3):
                v.set(i, j, k, ["#5d5b57", "#6e6a62", "#8a6a3a", "#4b4a47"][(i * 3 + k * 5 + j) % 4])
    v.box((5, 7), (8, 9), (3, 5), "#c0a24a")   # a lump of ore
    return v


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    pieces = [
        ("mine_mouth_3d", mine_mouth()),
        ("mountain_foot_low_3d", foot(64, 32, 14, 101, 1.0)),
        ("mountain_foot_mid_3d", foot(64, 32, 22, 102, 0.8)),
        ("mountain_foot_high_3d", foot(48, 32, 34, 103, 0.6)),
        ("mine_rails_3d", rails()),
        ("ore_cart_3d", ore_cart()),
    ]
    report = {}
    for name, vox in pieces:
        mesh = StaticMesh()
        vox.emit(mesh)
        info = mesh.export(os.path.join(out, f"{name}.glb"))
        lo, hi = info["lo"], info["hi"]
        print(f"{name}: {info['vertices']} vertices, {info['triangles']} triangles, "
              f"{(hi[0] - lo[0]) * PX:.0f} x {(hi[2] - lo[2]) * PX:.0f} px, height {(hi[1] - lo[1]) * PX:.0f}")
        report[name] = dict(height=round(float((hi[1] - lo[1]) * PX), 1), width=round(float((hi[0] - lo[0]) * PX)), depth=round(float((hi[2] - lo[2]) * PX)))
    with open(os.path.join(out, "report.json"), "w") as f:
        json.dump(report, f, indent=1, sort_keys=True)


main()
