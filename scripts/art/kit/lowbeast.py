"""The kit's creatures as light meshes (0.41): modelled directly, as the bodies are (`lowpoly.py`), not sculpted in voxels and smoothed.

A creature is a cage of quads in the sculpt's own units (`creatures.py`: voxels of the first grain, x to the creature's left, y up, z to
its front, standing on y = 0): its body, neck, head, limbs and tail are sections swept along the joints of its rig template (`tube`), its
eyes, nose and paws small round shapes (`blob`), its wings, fins and ears thin shaped surfaces (`slab`), horns, claws and teeth tapering
tubes. The cage is subdivided once (Catmull-Clark: `lowpoly.subdivide`), coloured by zones after that (`paint`), and its shade is baked by
Blender (`lowbeast_ao.py`) as the bodies' is. The file is unrigged as before: the engine fits the creature's rig template to it (the joints
where `want` says, `creatures.nudges`), and binds each vertex to its nearest bones; the colours are the materials, so a model's colour
feature recolours them as it did the voxel creature.

`beasts.py` holds the creatures themselves (one builder each, `BEASTS`); `build_files` writes them for build.py."""
import math
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kitlib  # noqa: E402
from maker import MAKER  # noqa: E402
from kitlib import Bin, write_glb  # noqa: E402
from lowpoly import Poly, orient, subdivide, triangles, vertex_normals  # noqa: E402

Y = np.array([0.0, 1.0, 0.0])
Z = np.array([0.0, 0.0, 1.0])
X = np.array([1.0, 0.0, 0.0])


def unit(v):
    v = np.asarray(v, float)
    n = np.linalg.norm(v)
    return v / n if n > 1e-12 else v


def shade(h, k):
    r, g, b = kitlib.rgb(h)
    return "#%02x%02x%02x" % tuple(max(0, min(255, int(v * k))) for v in (r, g, b))


def mix(a, b, t):
    ra, rb = kitlib.rgb(a), kitlib.rgb(b)
    return "#%02x%02x%02x" % tuple(int(round(x + (y - x) * t)) for x, y in zip(ra, rb))


class Cage(Poly):
    """A creature's cage: quads (and n-gon caps) with a colour each; no weights (the engine binds the creature to its template)."""

    def __init__(self):
        super().__init__(["root", "u", "c", "s"])
        self.tags = []          # (a face's part: paint() can ask for it)

    def pt(self, p, u=0.0, a=0.0):
        """A point; (u, a) where it lies on its part: the share along a tube and the angle round it (0 at its side, pi/2 on top),
        carried through the subdivision (as the bodies' weights are) so colour zones follow the surface's own lines."""
        self.P.append(np.asarray(p, float))
        self.W.append(np.array([1.0, u, math.cos(a), math.sin(a)]))
        return len(self.P) - 1

    def face(self, ids, color, tag=""):
        self.f(ids, color)
        self.tags.append(tag)

    def merge(self, other):
        super().merge(other)
        self.tags += other.tags


def _sec(s):
    """A section: (half width, top, bottom, squareness, waves: lobes round it); a number is a circle, (w, h) an ellipse, (w, top, bottom) an egg."""
    if np.isscalar(s):
        return (float(s), float(s), float(s), 2.0, 0.0)
    s = tuple(float(v) for v in s)
    if len(s) == 2:
        return (s[0], s[1], s[1], 2.0, 0.0)
    if len(s) == 3:
        return s + (2.0, 0.0)
    if len(s) == 4:
        return s + (0.0,)
    return s


def frames(pts, hint=None):
    """Tangents, lateral and up axes along a path; `hint` is the 'up' the sections keep (default: world up, or the front for a path
    that runs up and down)."""
    pts = np.asarray(pts, float)
    n = len(pts)
    T = []
    for i in range(n):
        a, b = pts[max(i - 1, 0)], pts[min(i + 1, n - 1)]
        T.append(unit(b - a))
    T = np.array(T)
    if hint is None:
        mean = unit(pts[-1] - pts[0])
        hint = Z if abs(mean @ Y) > .75 else Y
    hint = np.asarray(hint, float)
    out = []
    for t in T:
        lat = np.cross(hint, t)
        if np.linalg.norm(lat) < 1e-6:
            lat = np.cross(Z if abs(t @ Z) < .9 else Y, t)
        lat = unit(lat)
        up = unit(np.cross(t, lat))
        out.append((t, lat, up))
    return out


def ring(m, c, lat, up, sec, n, rot=0.0, u=0.0):
    w, top, bot, sq, wave = _sec(sec)
    e = 2.0 / sq
    ids = []
    for k in range(n):
        th = 2 * math.pi * k / n + rot
        cs, sn = math.cos(th), math.sin(th)
        x = w * math.copysign(abs(cs) ** e, cs)
        y = (top if sn >= 0 else bot) * math.copysign(abs(sn) ** e, sn)
        if wave:
            x, y = x * (1 + wave * math.cos(7 * th)), y * (1 + wave * math.cos(7 * th))
        ids.append(m.pt(np.asarray(c, float) + lat * x + up * y, u, th))
    return ids


def tube(m, pts, secs, color, n=8, caps=("round", "round"), hint=None, tag="", offs=None, rot=None):
    """Sections `secs` swept through the points `pts`. `caps` per end: "round" (a little dome), "flat", "point" (pulled to a tip) or None
    (open: an end buried in the body). `offs`: per point, (x, y) of the section's centre off the path in its own axes."""
    pts = [np.asarray(p, float) for p in pts]
    if np.isscalar(secs) or (isinstance(secs, tuple) and len(pts) != len(secs)):
        secs = [secs] * len(pts)
    F = frames(pts, hint)
    rings = []
    for i, (p, s) in enumerate(zip(pts, secs)):
        t, lat, up = F[i]
        if offs is not None:
            p = p + lat * offs[i][0] + up * offs[i][1]
        rings.append(ring(m, p, lat, up, s, n, rot[i] if rot is not None else 0.0, i / max(len(pts) - 1, 1)))
    for a, b in zip(rings, rings[1:]):
        for k in range(n):
            m.face([a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]], color, tag)
    for end, kind in ((0, caps[0]), (-1, caps[1])):
        if not kind:
            continue
        t, lat, up = F[end]
        sgn = -1 if end == 0 else 1
        w, top, bot, sq, wave = _sec(secs[end])
        p = pts[end] + (lat * offs[end][0] + up * offs[end][1] if offs is not None else 0)
        last = rings[end]
        if kind in ("round", "point"):
            k = .5 if kind == "round" else .12
            push = (min(w, (top + bot) / 2) * (.45 if kind == "round" else 1.4))
            cap = ring(m, p + sgn * t * push, lat, up, (w * k, top * k, bot * k, sq, wave), n, 0.0, 0.0 if end == 0 else 1.0)
            for j in range(n):
                q = [last[j], last[(j + 1) % n], cap[(j + 1) % n], cap[j]]
                m.face(q if sgn > 0 else q[::-1], color, tag)
            last = cap
        m.face(last if sgn > 0 else last[::-1], color, tag)
    return rings


def blob(m, c, r, color, n=8, k=6, axis=None, up=None, tag=""):
    """A round shape: an ellipsoid of half sizes r (along x, y, z of `axis`'s frame: across, up, along) as `k` sections."""
    c = np.asarray(c, float)
    rx, ry, rz = (r, r, r) if np.isscalar(r) else r
    axis = unit(axis if axis is not None else Z)
    pts, secs = [], []
    for i in range(k):
        a = -1 + 2 * (i + .5) / k
        s = math.sqrt(max(1 - a * a, 0.02))
        pts.append(c + axis * rz * a * 1.04)
        secs.append((rx * s, ry * s, ry * s))
    return tube(m, pts, secs, color, n, ("flat", "flat"), hint=up, tag=tag)


def box(m, lo, hi, color, bevel=.8, tag="", n=12, sq=7.0):
    """A box from `lo` to `hi` with rounded edges (`bevel` wide): a square section swept along x with rings close to its ends."""
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    c = (lo + hi) / 2
    w, h = (hi[2] - lo[2]) / 2, (hi[1] - lo[1]) / 2
    xs = [lo[0], lo[0] + bevel * .5, lo[0] + bevel, c[0], hi[0] - bevel, hi[0] - bevel * .5, hi[0]]
    k = [1 - bevel * .9 / max(min(w, h), 1e-6), 1 - bevel * .15 / max(min(w, h), 1e-6), 1, 1, 1, 1 - bevel * .15 / max(min(w, h), 1e-6), 1 - bevel * .9 / max(min(w, h), 1e-6)]
    return tube(m, [(x, c[1], c[2]) for x in xs], [(w * f, h * f, h * f, sq) for f in k], color, n, ("flat", "flat"), hint=Y, tag=tag)


def horn(m, pts, r0, r1, color, n=6, tag="horn", flat=1.0, base=None):
    """A tapering curved horn, claw, tooth or spike from radius r0 to a point (its base open: set into the body; `base` "flat" closes
    it)."""
    k = len(pts)
    secs = [(max(r0 + (r1 - r0) * i / (k - 1), .05), max(r0 + (r1 - r0) * i / (k - 1), .05) * flat) for i in range(k)]
    return tube(m, pts, secs, color, n, (base, "point"), tag=tag)


def curve(pts, k):
    """k points along a Catmull-Rom spline through `pts`."""
    P = [np.asarray(p, float) for p in pts]
    P = [2 * P[0] - P[1]] + P + [2 * P[-1] - P[-2]]
    seg = len(P) - 3
    out = []
    for i in range(k):
        u = i / (k - 1) * seg
        j = min(int(u), seg - 1)
        t = u - j
        p0, p1, p2, p3 = P[j:j + 4]
        out.append(.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (-p0 + 3 * p1 - 3 * p2 + p3) * t ** 3))
    return out


def slab(m, grid, th, color, tag="", up=None):
    """A thin surface with a little thickness (a wing's skin, a fin, an ear): `grid` rows x columns of points; `th` its thickness (a
    number, or a function of the row and column share). Closed all round."""
    G = np.asarray(grid, float)
    R, C = G.shape[:2]
    N = np.zeros_like(G)
    for i in range(R):
        for j in range(C):
            du = G[min(i + 1, R - 1), j] - G[max(i - 1, 0), j]
            dv = G[i, min(j + 1, C - 1)] - G[i, max(j - 1, 0)]
            N[i, j] = unit(np.cross(du, dv))
    if up is not None and np.mean(N.reshape(-1, 3) @ np.asarray(up, float)) < 0:
        N = -N
    top = [[m.pt(G[i, j] + N[i, j] * (th(i / (R - 1), j / (C - 1)) if callable(th) else th) / 2) for j in range(C)] for i in range(R)]
    bot = [[m.pt(G[i, j] - N[i, j] * (th(i / (R - 1), j / (C - 1)) if callable(th) else th) / 2) for j in range(C)] for i in range(R)]
    for i in range(R - 1):
        for j in range(C - 1):
            m.face([top[i][j], top[i + 1][j], top[i + 1][j + 1], top[i][j + 1]], color, tag)
            m.face([bot[i][j], bot[i][j + 1], bot[i + 1][j + 1], bot[i + 1][j]], color, tag)
    edge = [(0, j) for j in range(C)] + [(i, C - 1) for i in range(1, R)] + [(R - 1, j) for j in range(C - 2, -1, -1)] + [(i, 0) for i in range(R - 2, 0, -1)]
    for a, b in zip(edge, edge[1:] + edge[:1]):
        m.face([top[a[0]][a[1]], top[b[0]][b[1]], bot[b[0]][b[1]], bot[a[0]][a[1]]], color, tag)
    return top, bot


def membrane(m, root, front, back, color, th, rows=4, cols=5, sag=0.0, tag=""):
    """A wing's or a fin's skin: from the line `root` (a list of points along the body) out to the edge, its leading edge `front` and its
    trailing edge `back` (lists of points from root to tip, the same count as rows)."""
    grid = []
    front = [np.asarray(p, float) for p in front]
    back = [np.asarray(p, float) for p in back]
    for i in range(len(front)):
        row = []
        for j in range(cols):
            t = j / (cols - 1)
            p = front[i] * (1 - t) + back[i] * t
            row.append(p - Y * sag * math.sin(math.pi * t) * (i / max(len(front) - 1, 1)))
        grid.append(row)
    return slab(m, grid, th, color, tag)


def mirror(m):
    """Adds the cage's mirror image in x (build one side, then this) — faces reversed so they still face out."""
    n = len(m.P)
    for p, w in list(zip(m.P, m.W)):
        m.P.append(np.array([-p[0], p[1], p[2]]))
        m.W.append(np.array([w[0], w[1], -w[2], w[3]]))
    for f, c, t in list(zip(m.F, m.FC, m.tags)):
        m.face([i + n for i in f[::-1]], c, t)


# ---------------------------------------------------------------- after the cage
def finish(m):
    """The cage subdivided once: a Cage again (faces keep colour and part)."""
    orient(m)
    s = subdivide(m)
    out = Cage()
    out.P, out.W, out.F, out.FC = s.P, s.W, s.F, s.FC
    out.tags = [t for t, f in zip(m.tags, m.F) for _ in f]
    return out


def centroids(m):
    P = np.array(m.P)
    return np.array([P[f].mean(0) for f in m.F])


class At:
    """Faces' centres for a colour zone's test: x, y, z, and u, c, s (the share along its part, the cosine and sine of the angle round)."""

    def __init__(self, m):
        P, W = np.array(m.P), np.array(m.W)
        C = np.array([P[f].mean(0) for f in m.F])
        U = np.array([W[f].mean(0) for f in m.F])
        self.x, self.y, self.z = C[:, 0], C[:, 1], C[:, 2]
        self.u, self.c, self.s = U[:, 1], U[:, 2], U[:, 3]
        self.p = C


def paint(m, pred, color, on=None, tag=None):
    """Recolours the faces for which `pred(at)` holds (`At`: arrays); only those of colours `on` / of the part `tag` when given."""
    hit = np.asarray(pred(At(m)), bool)
    for i in np.nonzero(hit)[0]:
        if on is not None and m.FC[i] not in on:
            continue
        if tag is not None and not (m.tags[i] == tag or (isinstance(tag, (tuple, list, set)) and m.tags[i] in tag)):
            continue
        m.FC[i] = color


def bounds(m):
    P = np.array(m.P)
    return P.min(0), P.max(0)


def write(m, path, ao=None):
    """Writes the subdivided cage as the creature's `.glb`: unrigged, a primitive per colour, smooth normals, the baked shade as COLOR_0."""
    P = np.array(m.P, float)
    T, TC = triangles(m)
    N = vertex_normals(P, T)
    out = Bin()
    prims, mats = [], []
    nv = nt = 0
    for color in sorted(set(TC)):
        tri = T[[i for i, c in enumerate(TC) if c == color]]
        used = np.unique(tri)
        remap = np.full(len(P), -1)
        remap[used] = np.arange(len(used))
        idx = remap[tri].reshape(-1)
        attrs = {"POSITION": out.add(P[used].astype(np.float32), "VEC3", 5126, 34962, True), "NORMAL": out.add(N[used].astype(np.float32), "VEC3", 5126, 34962)}
        if ao is not None:
            c = np.repeat(np.asarray(ao, float)[used][:, None], 3, axis=1)
            acc = out.add(np.round(np.c_[c, np.ones(len(c))].clip(0, 1) * 255).astype(np.uint8), "VEC4", 5121, 34962)
            out.accs[acc]["normalized"] = True
            attrs["COLOR_0"] = acc
        prims.append({"attributes": attrs, "indices": out.indices(idx.tolist(), len(used)), "material": len(mats)})
        rgb = kitlib.rgb(color)
        mats.append({"name": color, "pbrMetallicRoughness": {"baseColorFactor": [round(c / 255, 6) for c in rgb] + [1.0], "metallicFactor": 0.0, "roughnessFactor": 1.0}})
        nv += len(used)
        nt += len(tri)
    if nv > kitlib.MAX_VERTICES or nt > kitlib.MAX_TRIANGLES:
        raise SystemExit(f"{path}: {nv} vertices and {nt} triangles, more than the engine draws in one piece")
    doc = {"asset": {"version": "2.0", "generator": MAKER + " (light creature)"}, "scene": 0, "scenes": [{"nodes": [0]}],
           "nodes": [{"name": os.path.basename(path)[:-4], "mesh": 0}], "meshes": [{"primitives": prims}], "materials": mats,
           "buffers": [{"byteLength": len(out.data)}], "bufferViews": out.views, "accessors": out.accs}
    write_glb(path, doc, out.data)
    return dict(vertices=int(nv), triangles=int(nt), colors=sorted(set(TC)))


def bake(meshes, blender, tmp, reach):
    """The baked shade of finished cages (one Blender process): a grey per vertex each."""
    arrays = {"n": np.array(len(meshes))}
    for k, (m, r) in enumerate(zip(meshes, reach)):
        arrays[f"P{k}"] = np.array(m.P, np.float32)
        arrays[f"T{k}"] = triangles(m)[0].astype(np.int32)
        arrays[f"ctx{k}"] = np.array([], np.int32)
        arrays[f"reach{k}"] = np.array(float(r))
    job, res = f"{tmp}/beasts.npz", f"{tmp}/beasts_ao.npz"
    np.savez(job, **arrays)
    r = subprocess.run([blender, "-b", "--factory-startup", "-P", f"{HERE}/lowbeast_ao.py", "--", job, res], capture_output=True, text=True)
    if r.returncode != 0 or not os.path.exists(res):
        raise SystemExit(f"baking the creatures' shade failed:\n{r.stdout[-1500:]}\n{r.stderr[-1500:]}")
    got = np.load(res)
    return [got[f"ao{k}"] for k in range(len(meshes))]
