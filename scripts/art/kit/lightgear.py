"""The gear on the light route: every item model (`gear.py`) as a light mesh instead of voxel boxes.

- **The surface.** The item's voxels (its builder in `gear.py`, unchanged: the same shapes, colours and sizes) are turned into one closed,
  rounded surface (`nets`: surface nets on the voxels split in two along each axis, relaxed within each cell), each face in the exact
  colour of the voxel it covers, so an item's colours (and what recolours them) stay as they were. The item's bounds stay exactly the
  voxels' (the points on the outermost planes do not move off them), so the engine draws it at the same scale (it scales an item by its
  longest side) and holds it at the same point.
- **Handles of a real thickness.** In the held gear (weapons, tools, staffs, wands and rods: `HELD`) the handle, the run of thin slices
  round the grip line on both sides of the grip point (`handle`), is taken out of the voxels and modelled as a round tube on the grip
  line itself, `GRIP_CM` across (a sword's, a hammer's, a bow's grip), a long shaft (a staff's, a spear's: `SHAFT_LONG` and longer)
  `SHAFT_CM`, each ring in the colour of its slice (a wrap, a band). The grip point and the grip line are not changed.
- **Units.** An item `size` world pixels long is 2 x size voxels long and a figure 1.70 model units tall is 40 world pixels, so a
  voxel is 1.70 / 80 of a figure's height: 2.125 cm on a figure 1.70 m tall (`VOXEL_CM`), the scale the fist is made at.

`python3 lightgear.py OUT NAME…` writes NAME.glb for each into OUT and prints what each handle became."""
import math
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kitlib  # noqa: E402
from kitlib import Bin, write_glb  # noqa: E402

VOXEL_CM = 170 / 80
GRIP_CM, SHAFT_CM = 3.0, 3.5
SHAFT_LONG = 56          # (voxels: a handle this long or longer is a shaft)
UP, RELAX, SLACK = 1, 30, .55  # (each voxel split in UP along each axis; rounds of relaxing; how far past its cell a point may move)
TAUBIN = (.6, -.64)
SIDES = 10               # (a handle's tube)
# The builders whose items are held in the fist by a handle (gear.py's functions), and the held gear of `gear.GEAR` that has one.
SHIELD_OFF, SHIELD_GRIP = 2, 4.5   # (voxels: how far a shield's board stands off the grip line; half its handle's length)
from figure import LEATHER_DARK, METAL_DARK  # noqa: E402
HELD_BUILDERS = {"sword", "spear", "staff", "axe", "hammer", "pickaxe", "hoe", "broom", "fishing_rod", "torch", "bow", "crossbow", "wand", "rod_of",
                 "staff_of", "dagger", "blade", "club", "mace", "polearm", "axe_of", "hammer_of", "sickle", "javelin", "blowgun", "hand_crossbow",
                 "knife", "shovel", "crowbar", "tongs", "shield"}


def builder_of(name):
    """The `gear.py` function item model `name` is built by (the first one its maker calls), or None."""
    import gear
    make = gear.FAMILY_GEAR[name][0] if name in gear.FAMILY_GEAR else gear.GEAR.get(name)
    if make is None:
        return None
    called = [n for n in make.__code__.co_names if callable(getattr(gear, n, None))]
    return called[0] if called else None


def held(name):
    """Whether item model `name` is held by a handle (gets a modelled one)."""
    return builder_of(name) in HELD_BUILDERS


# How the handle is found and what else is modelled, by builder (and by item model for one of a builder's kinds):
# near: how far from the grip line a handle's voxels may be (a grip three voxels wide is off the line); span: how far from the grip point
# the handle may run (a bow's grip, not its limbs); blade: the blade is modelled (`blade_from`); shield: the board stands off the hand,
# a handle behind it.
OPTS = {"wand": dict(span=3), "club": dict(near=2.2), "mace": dict(near=2.2), "fishing_rod": dict(near=2.2), "bow": dict(span=5, near=1.7), "crossbow": dict(near=2.3, span=5),
        "hand_crossbow": dict(near=3.0, clear=3.6, span=4), "tongs": dict(near=2.4), "sword": dict(blade=True), "dagger": dict(blade=True), "blade": dict(blade=True),
        "knife": dict(blade=True), "spear": dict(blade=True), "javelin": dict(blade=True), "item_pike": dict(blade=True),
        "item_glaive": dict(blade=True), "shield": dict(shield=True)}


def opts_of(name):
    return {**OPTS.get(builder_of(name), {}), **OPTS.get(name, {})}


# ---------------------------------------------------------------------------------------------
# The surface

def nets(cells, up=UP, relax=RELAX, slack=SLACK):
    """The voxels `cells` {(i, j, k): colour} as a closed surface: (P points in voxel units, T triangles, C each triangle's colour)."""
    keys = np.array(list(cells), int)
    cols = list(cells.values())
    palette = sorted(set(cols))
    ci = {c: i for i, c in enumerate(palette)}
    lo = keys.min(0) - 1
    hi = keys.max(0) + 2
    occ = np.full(tuple((hi - lo) * up), -1, np.int16)
    for k, c in zip(keys, cols):
        s = (k - lo) * up
        occ[s[0]:s[0] + up, s[1]:s[1] + up, s[2]:s[2] + up] = ci[c]
    inside = occ >= 0
    ncube = np.array(occ.shape) - 1
    vid = np.full(tuple(ncube), -1, np.int64)
    quads, qcol = [], []
    for d in range(3):
        a, b = (d + 1) % 3, (d + 2) % 3                   # (cyclic: the quad turns round +d)
        sl0 = [slice(None)] * 3
        sl1 = [slice(None)] * 3
        sl0[d] = slice(0, -1)
        sl1[d] = slice(1, None)
        i0, i1 = inside[tuple(sl0)], inside[tuple(sl1)]
        diff = np.argwhere(i0 != i1)
        if not len(diff):
            continue
        out = i0[tuple(diff.T)]                    # the inside is at p (the face looks toward +d), else at p + d
        colour = np.where(out, occ[tuple(sl0)][tuple(diff.T)], occ[tuple(sl1)][tuple(diff.T)])
        corners = []
        for da, db in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
            c = diff.copy()
            c[:, a] += da
            c[:, b] += db
            corners.append(c)
        q = np.stack(corners, 1)                    # (n, 4, 3) cube indices
        q[~out] = q[~out][:, ::-1]
        quads.append(q)
        qcol.append(colour)
    q = np.concatenate(quads)
    qc = np.concatenate(qcol)
    flat = q.reshape(-1, 3)
    uniq, inv = np.unique(flat, axis=0, return_inverse=True)
    Q = inv.reshape(-1, 4)
    P = uniq.astype(float) + 1.0                   # (a cube's middle, in sample units where sample s's centre is s + .5)
    P0 = P.copy()
    ext_lo, ext_hi = P.min(0), P.max(0)
    # (The outermost planes along the longest side keep the bounds there: the engine scales an item by its longest side.)
    pinned = np.zeros_like(P, bool)
    L = int(np.argmax(ext_hi - ext_lo))
    pinned[:, L] = np.isclose(P[:, L], ext_lo[L]) | np.isclose(P[:, L], ext_hi[L])
    # Neighbours along the quads' edges.
    e = np.concatenate([Q[:, [0, 1]], Q[:, [1, 2]], Q[:, [2, 3]], Q[:, [3, 0]]])
    e = np.unique(np.sort(e, 1), axis=0)
    deg = np.bincount(e.ravel(), minlength=len(P)).astype(float)[:, None]
    for k in range(2 * relax):
        # (Taubin's smoothing: a step in, a step out, so a thin part does not shrink away.)
        acc = np.zeros_like(P)
        np.add.at(acc, e[:, 0], P[e[:, 1]])
        np.add.at(acc, e[:, 1], P[e[:, 0]])
        f = TAUBIN[k % 2]
        nP = P + f * (acc / np.maximum(deg, 1) - P)
        off = nP - P0                              # (no point moves further than `slack` from where the voxels put it)
        d = np.linalg.norm(off, axis=1, keepdims=True)
        nP = P0 + off * np.minimum(1, slack / np.maximum(d, 1e-9))
        P = np.where(pinned, P, nP)
    P = lo + P / up
    # Two triangles a quad, along its shorter diagonal.
    d02 = np.linalg.norm(P[Q[:, 0]] - P[Q[:, 2]], axis=1)
    d13 = np.linalg.norm(P[Q[:, 1]] - P[Q[:, 3]], axis=1)
    short = d02 <= d13
    T = np.concatenate([np.where(short[:, None], Q[:, [0, 1, 2]], Q[:, [0, 1, 3]]), np.where(short[:, None], Q[:, [0, 2, 3]], Q[:, [1, 2, 3]])])
    C = np.concatenate([qc, qc])
    return P, T, [palette[c] for c in C]


# ---------------------------------------------------------------------------------------------
# Handles

def _frame(axis):
    a = np.asarray(axis, float)
    a = a / np.linalg.norm(a)
    ref = np.array([0.0, 0, 1]) if abs(a[2]) < .9 else np.array([1.0, 0, 0])
    u = np.cross(a, ref)
    u /= np.linalg.norm(u)
    return a, u, np.cross(a, u)


def handle(cells, grip, axis, near=1.2, clear=3.2, span=None):
    """The handle round the grip line: the slices across the axis (whole voxels along it) from the grip point both ways whose voxels within
    `near` of the line are all there is within `clear` of it (nothing wider attached: a guard, a head, a pommel). Returns (cells taken,
    [(t0, t1, colour)] runs along the axis from the grip point, in voxel units) or None."""
    g = np.asarray(grip, float)
    a, u, w = _frame(axis)
    keys = list(cells)
    c = np.array(keys, float) + .5
    rel = c - g
    t = rel @ a
    r = np.linalg.norm(rel - np.outer(t, a), axis=1)
    st = np.floor(t).astype(int)
    by = {}
    for k, s, rr in zip(keys, st, r):
        if rr <= clear:
            by.setdefault(s, []).append((k, rr))

    def ok(s):
        got = by.get(s)
        return bool(got) and all(rr <= near for _, rr in got) and (span is None or -span <= s < span)
    s0 = int(math.floor(0.0))
    if not ok(s0) and not ok(s0 - 1):
        return None
    start = s0 if ok(s0) else s0 - 1
    lo_s = hi_s = start
    while ok(lo_s - 1):
        lo_s -= 1
    while ok(hi_s + 1):
        hi_s += 1
    taken, runs = set(), []
    for s in range(lo_s, hi_s + 1):
        ks = [k for k, _ in by[s]]
        taken.update(ks)
        colours = [cells[k] for k in ks]
        col = max(set(colours), key=colours.count)
        if runs and runs[-1][2] == col:
            runs[-1][1] = s + 1
        else:
            runs.append([s, s + 1, col])
    if hi_s - lo_s + 1 < 4:
        return None
    return taken, [tuple(rn) for rn in runs]


def tube(grip, axis, runs, radius, sides=SIDES, caps=(True, True)):
    """A round handle on the grip line: (P, T, colours, N per point). The rings at a colour change are doubled (a crisp edge); each end a
    flat cap with a rounded rim."""
    g = np.asarray(grip, float)
    a, u, w = _frame(axis)
    ang = np.arange(sides) * 2 * math.pi / sides
    ring = np.outer(np.cos(ang), u) + np.outer(np.sin(ang), w)
    P, N, T, C = [], [], [], []

    def add_ring(t, r, n_out=None):
        base = len(P)
        for k in range(sides):
            P.append(g + a * t + ring[k] * r)
            N.append(ring[k] if n_out is None else n_out)
        return base

    def band(t0, t1, col):
        b0 = add_ring(t0, radius)
        b1 = add_ring(t1, radius)
        for k in range(sides):
            k1 = (k + 1) % sides
            T.append((b0 + k, b0 + k1, b1 + k1))
            T.append((b0 + k, b1 + k1, b1 + k))
            C.extend([col, col])
    for t0, t1, col in runs:
        band(t0, t1, col)
    # The ends: a bevel ring and a cap, in the end's colour.
    for end, (t, col, sgn) in enumerate(((runs[0][0], runs[0][2], -1), (runs[-1][1], runs[-1][2], 1))):
        if not caps[end]:
            continue
        b0 = add_ring(t, radius)
        b1 = len(P)
        for k in range(sides):
            P.append(g + a * (t + sgn * radius * .35) + ring[k] * radius * .72)
            N.append(unit(ring[k] + a * sgn))
        mid = len(P)
        P.append(g + a * (t + sgn * radius * .42))
        N.append(a * sgn)
        for k in range(sides):
            k1 = (k + 1) % sides
            if sgn > 0:
                T += [(b0 + k, b0 + k1, b1 + k1), (b0 + k, b1 + k1, b1 + k), (b1 + k, b1 + k1, mid)]
            else:
                T += [(b0 + k, b1 + k1, b0 + k1), (b0 + k, b1 + k, b1 + k1), (b1 + k, mid, b1 + k1)]
            C += [col, col, col]
    return np.array(P), np.array(T), C, np.array(N)


def unit(v):
    v = np.asarray(v, float)
    n = np.linalg.norm(v)
    return v / n if n > 1e-9 else v


def vertex_normals(P, T):
    n = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    N = np.zeros_like(P)
    for k in range(3):
        np.add.at(N, T[:, k], n)
    return N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)


# ---------------------------------------------------------------------------------------------
# An item

class Light:
    """An item's light mesh: points, normals, triangles and each triangle's colour (`#rrggbb`), in the item's voxel units."""

    def __init__(self, P, N, T, C):
        self.P, self.N, self.T, self.C = P, N, T, C

    def transformed(self, r, scale=1.0, shift=(0, 0, 0)):
        return Light(self.P @ np.asarray(r).T * scale + np.asarray(shift), self.N @ np.asarray(r).T, self.T, self.C)

    @staticmethod
    def join(parts):
        P, N, T, C, n = [], [], [], [], 0
        for p in parts:
            P.append(p.P)
            N.append(p.N)
            T.append(p.T + n)
            C += list(p.C)
            n += len(p.P)
        return Light(np.concatenate(P), np.concatenate(N), np.concatenate(T), C)

    def export(self, path):
        """One primitive per colour (named as the voxel gear's materials), its points with their own normals."""
        out = Bin()
        prims, mats = [], []
        nv = nt = 0
        C = np.array(self.C)
        for col in sorted(set(self.C)):
            tri = self.T[C == col]
            used, idx = np.unique(tri.ravel(), return_inverse=True)
            pos = self.P[used].astype(np.float32)
            nor = self.N[used].astype(np.float32)
            attrs = {"POSITION": out.add(pos, "VEC3", 5126, 34962, True), "NORMAL": out.add(nor, "VEC3", 5126, 34962)}
            prims.append({"attributes": attrs, "indices": out.indices(idx.astype(np.int64).tolist(), len(pos)), "material": len(mats)})
            rgb = kitlib.rgb(col)
            mats.append({"name": "#%02x%02x%02x" % rgb, "pbrMetallicRoughness": {"baseColorFactor": [round(c / 255, 6) for c in rgb] + [1.0], "metallicFactor": 0.0,
                                                                              "roughnessFactor": 1.0}})
            nv += len(pos)
            nt += len(tri)
        if nv > kitlib.MAX_VERTICES or nt > kitlib.MAX_TRIANGLES:
            raise SystemExit(f"{path}: {nv} vertices and {nt} triangles, more than the engine draws in one piece")
        doc = {"asset": {"version": "2.0", "generator": kitlib.GENERATOR}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "item", "mesh": 0}],
               "meshes": [{"primitives": prims}], "materials": mats, "buffers": [{"byteLength": len(out.data)}], "bufferViews": out.views, "accessors": out.accs}
        write_glb(path, doc, out.data)
        lo, hi = self.P.min(0), self.P.max(0)
        return dict(vertices=nv, triangles=nt, colors=sorted({"#%02x%02x%02x" % kitlib.rgb(c) for c in self.C}), lo=[round(float(v), 4) for v in lo],
                    hi=[round(float(v), 4) for v in hi])


def loft(stations, half_thick, colour, z=0.0):
    """A flat blade along +Y: `stations` [(y, centre x, half width, half the flat's width, the flat's colour)], its cross-section a
    hexagon (a flat or a fuller down the middle, bevels to edges of no thickness), `half_thick` at the spine. Flat shaded: (P, N, T, C)."""
    P, N, T, C = [], [], [], []
    secs = []
    for y, cx, hw, f, fc in stations:
        t = half_thick if hw > 0 else 0.0
        f = min(f, hw * .8)
        secs.append(([(cx - hw, y, z), (cx - f, y, z + t), (cx + f, y, z + t), (cx + hw, y, z), (cx + f, y, z - t), (cx - f, y, z - t)], fc))
    cols = lambda fc: [colour, fc, colour, colour, fc, colour]          # noqa: E731
    for (a, fa), (b, fb) in zip(secs, secs[1:]):
        for k in range(6):
            k1 = (k + 1) % 6
            q = [a[k], a[k1], b[k1], b[k]]
            _face(P, N, T, C, q, cols(fb)[k], centre=(np.mean([p[0] for p in a + b]), (a[0][1] + b[0][1]) / 2, z))
    # The base: a flat cap (it sits in the guard).
    base = secs[0][0]
    for k in range(1, 5):
        _face(P, N, T, C, [base[0], base[k + 1], base[k]], colour, centre=(base[0][0] + 1, base[0][1] + 1, z))
    return np.array(P), np.array(N), np.array(T), C


def _face(P, N, T, C, pts, colour, centre):
    """A flat face (3 or 4 points) facing away from `centre`; degenerate triangles are left out."""
    pts = [np.asarray(p, float) for p in pts]
    tris = [(0, 1, 2)] if len(pts) == 3 else [(0, 1, 2), (0, 2, 3)]
    for tr in tris:
        a, b, c = (pts[i] for i in tr)
        n = np.cross(b - a, c - a)
        if np.linalg.norm(n) < 1e-9:
            continue
        n = n / np.linalg.norm(n)
        m = (a + b + c) / 3
        if np.dot(n, m - np.asarray(centre, float)) < 0:
            b, c = c, b
            n = -n
        base = len(P)
        P += [a, b, c]
        N += [n, n, n]
        T.append((base, base + 1, base + 2))
        C.append(colour)


def blade_from(cells, half_thick=.22, max_width=12):
    """The blade at the top (+Y) of a weapon's voxels: the slices from the tip down whose outermost voxels are of the tip's colours (a
    guard, a socket or a shaft ends it). Returns (cells taken, loft) or None. Each slice's middle and width are the voxels' (their steps
    evened out), its middle band (a fuller) in the colour the voxels have there."""
    by = {}
    for k, c in cells.items():
        by.setdefault(k[1], []).append(k)
    top = max(by)
    tip = {cells[k] for k in by[top]}
    rows, y = [], top
    while y in by:
        ks = by[y]
        xs = sorted({k[0] for k in ks})
        if xs[-1] - xs[0] + 1 > max_width or cells[min(ks)] not in tip or cells[max(ks)] not in tip or len(xs) != xs[-1] - xs[0] + 1:
            break
        edge = {cells[k] for k in ks if k[0] in (xs[0], xs[-1])}
        mid = [k for k in ks if cells[k] not in edge]
        mxs = sorted({k[0] for k in mid})
        rows.append((y, (xs[0] + xs[-1] + 1) / 2, (xs[-1] - xs[0] + 1) / 2, (len(mxs) / 2) if mid else None, cells[mid[0]] if mid else None))
        y -= 1
    if len(rows) < 4:
        return None
    rows.reverse()
    main = cells[max(by[rows[len(rows) // 2][0]])]
    taken = {k for r in rows for k in by[r[0]]}
    # (The steps of the voxels evened out; the tip a point.)
    ys = [r[0] for r in rows]
    cx = np.array([r[1] for r in rows])
    hw = np.array([r[2] for r in rows])
    sm = lambda a: np.convolve(np.r_[a[0], a, a[-1]], [.25, .5, .25], "valid")      # noqa: E731
    # (A blade's middle line is a straight or a bent one: a scimitar's curve, without its steps.)
    yy = np.array(ys, float)
    cx = np.polyval(np.polyfit(yy, cx, 2 if len(ys) > 6 else 1), yy)
    hw = sm(sm(hw))
    st = [(ys[0] - .3, cx[0], hw[0], .35 * hw[0], main)]
    for k, r in enumerate(rows):
        f, fc = (r[3], r[4]) if r[3] else (.35 * hw[k], main)
        st.append((r[0] + .5, cx[k], hw[k], f, fc))
    st.append((ys[-1] + 1.0, cx[-1], 0.0, 0.0, main))
    return taken, loft(st, half_thick, main)


def light(v, grip, axis, front, with_handle=False, opts=None):
    """Voxels `v` (a gear builder's) as a light mesh, with a modelled handle when `with_handle`, a modelled blade or a shield's board off
    the hand as `opts` says. Returns (Light, what the handle became or None)."""
    opts = opts or {}
    cells = {k: c for k, c in v.cells.items()}
    lo = np.array(list(cells), float).min(0)
    hi = np.array(list(cells), float).max(0) + 1
    parts, said = [], None
    if opts.get("shield"):
        # The board stands off the hand (its back clear of the fist round the grip line) on a handle across the grip line.
        cells = {(i, j, k + SHIELD_OFF): c for (i, j, k), c in cells.items()}
        r = GRIP_CM / VOXEL_CM / 2
        P, T, C, N = tube(grip, axis, [(-SHIELD_GRIP, SHIELD_GRIP, LEATHER_DARK)], r)
        parts.append(Light(P, N, T, C))
        for y in (-SHIELD_GRIP, SHIELD_GRIP):
            P, T, C, N = tube((grip[0], grip[1] + y, grip[2]), (0, 0, 1), [(-r * .5, SHIELD_OFF + .3, METAL_DARK)], r * .9, sides=8)
            parts.append(Light(P, N, T, C))
        said = dict(across_cm=GRIP_CM, length_cm=round(2 * SHIELD_GRIP * VOXEL_CM, 1), board_off_cm=round(SHIELD_OFF * VOXEL_CM, 1))
    if opts.get("blade"):
        b = blade_from(cells)
        if b:
            taken, (P, N, T, C) = b
            cells = {k: c for k, c in cells.items() if k not in taken}
            parts.append(Light(P, N, T, C))
    if with_handle:
        h = handle(cells, grip, axis, **{k: opts[k] for k in ("near", "span") if k in opts})
        if h:
            taken, runs = h
            length = runs[-1][1] - runs[0][0]
            cm = SHAFT_CM if length >= SHAFT_LONG else GRIP_CM
            radius = cm / VOXEL_CM / 2
            # (An end of the handle that is the item's end too gets a cap; the other one sits in what it joins.)
            a = np.asarray(axis, float)
            ends = [np.asarray(grip, float) + a * runs[0][0], np.asarray(grip, float) + a * runs[-1][1]]
            free = [bool(np.any(np.isclose(e, lo) | np.isclose(e, hi))) for e in ends]
            rest = {k: c for k, c in cells.items() if k not in taken}
            runs = [list(r) for r in runs]
            # (A joined end runs a little into what it joins; a free one ends with its rounded cap where the voxels did, so the bounds stay.)
            runs[0][0] += radius * .42 if free[0] else -.4
            runs[-1][1] += -radius * .42 if free[1] else .4
            P, T, C, N = tube(grip, axis, runs, radius)
            parts.append(Light(P, N, T, C))
            cells = rest
            said = dict(length_cm=round(length * VOXEL_CM, 1), across_cm=cm, runs=len(runs), free=free)
    if cells:
        P, T, C = nets(cells)
        parts.insert(0, Light(P, vertex_normals(P, T), T, C))
    m = Light.join(parts)
    # The longest side stays the voxels' to the hundredth (the engine scales an item by it): nothing past the voxels' bounds, and along the
    # longest side stretched about the grip point (which stays where it is) to the voxels' length.
    if opts.get("shield"):
        lo[2], hi[2] = min(lo[2], m.P[:, 2].min()), max(hi[2], m.P[:, 2].max())
    m.P = np.clip(m.P, lo, hi)
    L = int(np.argmax(hi - lo))
    got = np.ptp(m.P[:, L])
    if got < hi[L] - lo[L]:
        g = float(np.asarray(grip, float)[L])
        m.P[:, L] = g + (m.P[:, L] - g) * (hi[L] - lo[L]) / got
    return m, said


def build(name):
    """Item model `name` as a light mesh and how it is held: (Light, dict(grip, axis, front), handle note)."""
    import gear
    v, grip, axis, front = gear.GEAR[name]()
    m, said = light(v, grip, axis, front, held(name), opts_of(name))
    return m, dict(grip=[float(c) for c in grip], axis=[float(c) for c in axis], front=[float(c) for c in front]), said


if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name in sys.argv[2:]:
        m, hold, said = build(name)
        st = m.export(f"{out}/{name}.glb")
        print(name, st["triangles"], "triangles", said)
