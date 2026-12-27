"""python3 scripts/art/props/spell_objects.py OUT_DIR [MODEL...]: the 3D models of the objects spells make (a lasting area's
`prop`, standing on each of its tiles while the spell lasts), voxels (the ice: facets) written with the figure kit's mesh writer
(`scripts/art/kit/kitlib.py`; needs numpy), the same bytes every run, as `solids.py` does:

- `force_bars_3d`: a tile of Forcecage's bars: a frame of pale force at the foot and the top, nine slender bars standing
  between them; it glows.
- `prismatic_light_3d`: a tile of Prismatic Wall: a pillar of light in seven layers, red at the foot to violet at the
  top; it glows.
- `ice_wall_3d`: a tile of Wall of Ice: slanting columns of ice packed close, jagged at the top; their pattern goes on over the
  tile's edges, so tiles side by side in any direction are one wall. It glimmers.
- `tsunami_wave_3d`: a tile of Tsunami's wall of water: a deep blue body rising to a curling crest of foam.

Units: 64 voxels to a tile (half a world pixel each), x east, y up, z south; a model stands on the ground at the middle of
its footprint. It prints each model's triangles and the `height` for its model definition."""
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "kit"))
import numpy as np  # noqa: E402

from kitlib import X, Y, Z, StaticMesh, Vox  # noqa: E402

S = 1.0 / 64.0
EMISSIVE = 0.75

FORCE, FORCE_LIGHT = "#8fc8ff", "#d4ecff"
PRISM = ("#e0302a", "#f08a24", "#f2d630", "#4cbf4a", "#3a7ee0", "#4b3fb0", "#9a46d0")
ICE = ("#4f86ad", "#6ea6c8", "#93c4dc", "#bfe0ee", "#e6f5fb")
WATER_DEEP, WATER, WATER_LIGHT, FOAM = "#1d4f7a", "#2a6f9e", "#4c96c2", "#e8f4f8"


def grid(w, d):
    o = -(w / 2.0) * S * np.asarray(X, float) - (d / 2.0) * S * np.asarray(Z, float)
    return Vox(o, X, Y, Z, S, None)


def force_bars():
    v = grid(64, 64)
    # a frame round the tile's edge at the foot and at the top, 3 voxels thick
    for j0, j1 in ((0, 3), (61, 64)):
        for i in range(64):
            for k in range(64):
                if i < 3 or i >= 61 or k < 3 or k >= 61:
                    for j in range(j0, j1):
                        v.set(i, j, k, FORCE_LIGHT)
    # nine bars, three by three, 3 x 3 voxels each
    for bi in (6, 30, 55):
        for bk in (6, 30, 55):
            v.box((bi, bi + 3), (3, 61), (bk, bk + 3), FORCE)
    return v


def prismatic_light():
    v = grid(48, 48)
    band = 12
    for n, c in enumerate(PRISM):
        j0 = n * band
        # each layer a little narrower than the one under it
        m = n
        v.box((m, 48 - m), (j0, j0 + band), (m, 48 - m), c)
    return v


def tsunami_wave():
    v = grid(64, 64)
    for i in range(64):
        for k in range(64):
            # the body rises toward the north (the crest at the back), the crest curls forward over it
            h = 40 + (63 - k) * 30 // 63
            for j in range(h):
                c = WATER_DEEP if j < 16 else (WATER if j < h - 8 else WATER_LIGHT)
                v.set(i, j, k, c)
            if k < 14:
                for j in range(h, h + 6):
                    v.set(i, j, k, FOAM)
    # foam streaks down the front
    for i in range(2, 64, 9):
        v.box((i, i + 3), (28, 40), (60, 64), FOAM)
    return v


def cut(poly, p, n):
    """The part of the polygon `poly` (points of the plane) on the side of `p` that `n` points away from."""
    out = []
    for a, b in zip(poly, poly[1:] + poly[:1]):
        da, db = np.dot(a - p, n), np.dot(b - p, n)
        if da <= 0:
            out.append(a)
        if (da < 0 < db) or (db < 0 < da):
            out.append(a + (b - a) * (da / (da - db)))
    return out


class IceWall:
    """Columns of ice: the cells round points scattered over the tile and, the same ones, over the tiles beside it."""

    def emit(self, mesh):
        rng = np.random.default_rng(12)
        # the points in a loose 4 x 4 grid; how high each column stands (tiles), which way its top slants, its tint
        sites = [np.array([(i + 0.5 + rng.uniform(-0.36, 0.36)) / 4, (k + 0.5 + rng.uniform(-0.36, 0.36)) / 4]) for i in range(4) for k in range(4)]
        tall = [rng.uniform(1.0, 1.5) for _ in sites]
        slant = [rng.uniform(-0.55, 0.55, 2) for _ in sites]
        lean = [rng.uniform(-0.05, 0.05, 2) for _ in sites]
        tint = [int(rng.integers(0, 2)) for _ in sites]
        every = [(n, q + np.array([dx, dz])) for n, q in enumerate(sites) for dx in (-1, 0, 1) for dz in (-1, 0, 1)]
        square = [np.array(c, float) for c in ((0, 0), (0, 1), (1, 1), (1, 0))]
        for n, q in every:
            cell = list(square)
            for _, r in every:
                if len(cell) > 2 and not np.allclose(r, q):
                    cell = cut(cell, (q + r) / 2, r - q)
            if len(cell) < 3:
                continue
            self.column(mesh, q, cell, tall[n], slant[n], lean[n], tint[n])

    def column(self, mesh, q, cell, tall, slant, lean, tint):
        def at(p, f):
            """Point `p` of its outline, `f` of the way up: it tapers toward its own middle, which may lie in the next tile (the two
            parts of a column cut by the tile's edge stay together)."""
            w = q + (p - q) * (1 - 0.24 * f) + lean * f
            y = f * (tall + (float(np.dot(p - q, slant)) if f == 1 else 0.0))
            return np.array([w[0] - 0.5, y, w[1] - 0.5])

        def face(pts, color):
            n = np.cross(pts[1] - pts[0], pts[2] - pts[0])
            size = np.linalg.norm(n)
            if size > 1e-9:
                pts = pts if len(pts) == 4 else [*pts, pts[2]]
                mesh.prims.setdefault(tuple(int(color[i:i + 2], 16) for i in (1, 3, 5)), []).append((pts, n / size, None))

        bands = (0.0, 0.3, 0.72, 1.0)
        for a, b in zip(cell, cell[1:] + cell[:1]):
            for k, (f, g) in enumerate(zip(bands, bands[1:])):
                face([at(a, f), at(b, f), at(b, g), at(a, g)], ICE[k + tint])
        top = [at(p, 1.0) for p in cell]
        for a, b in zip(top[1:], top[2:]):
            face([top[0], a, b], ICE[4])


def ice_wall():
    return IceWall()


MODELS = {"force_bars_3d": force_bars, "prismatic_light_3d": prismatic_light, "ice_wall_3d": ice_wall, "tsunami_wave_3d": tsunami_wave}
GLOWS = {"force_bars_3d": (FORCE, FORCE_LIGHT), "prismatic_light_3d": PRISM, "ice_wall_3d": ICE}
# (Light of its own, less than the others: it glimmers.)
FAINT = {"ice_wall_3d": 0.12}


def glow(path, colours, much=EMISSIVE):
    """Gives the materials of `colours` an emissive factor equal to their colour: rewrites the glb's JSON."""
    b = open(path, "rb").read()
    jl = struct.unpack("<I", b[12:16])[0]
    j = json.loads(b[20:20 + jl])
    rest = b[20 + jl:]
    lit = {c.lower() for c in colours}
    for m in j["materials"]:
        if m["name"].lower() in lit:
            m["emissiveFactor"] = [round(c * much, 6) for c in m["pbrMetallicRoughness"]["baseColorFactor"][:3]]
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    out = b[:12] + struct.pack("<I", len(js)) + b[16:20] + js + rest
    out = out[:8] + struct.pack("<I", len(out)) + out[12:]
    open(path, "wb").write(out)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "."
    only = sys.argv[2:]
    os.makedirs(out, exist_ok=True)
    for name, build in MODELS.items():
        if only and name not in only:
            continue
        mesh = StaticMesh()
        build().emit(mesh)
        path = os.path.join(out, f"{name}.glb")
        info = mesh.export(path)
        if name in GLOWS:
            glow(path, GLOWS[name], FAINT.get(name, EMISSIVE))
        lo, hi = info["lo"], info["hi"]
        print(f"{name}: {info['triangles']} triangles, {(hi[0] - lo[0]) * 32:.1f} x {(hi[2] - lo[2]) * 32:.1f} px footprint, "
              f"height {round(hi[1] * 32, 1)} px")


main()
