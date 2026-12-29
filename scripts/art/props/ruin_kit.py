"""The castle ruin kit (a look study): broken walls, an arch, a fallen arch, towers, a stair into the air, pillars and
rubble, built stone by stone in Blender in two looks.

  blender -b -t 4 --factory-startup -P scripts/art/props/ruin_kit.py -- LIBRARY OUT_DIR [PIECE...]

LIBRARY is the starter library (`assets/starter_library`; the stones' grain is the *Boulder*'s own texture, as the
cliffs' is). Writes OUT_DIR/a/<piece>.glb and OUT_DIR/b/<piece>.glb (look A: grey weathered ashlar, sharp broken
edges, moss; look B: warm sandstone rubble masonry, rounded, more overgrown) and OUT_DIR/<look>/ruin_kit_report.json
(each model's height in world pixels for its model definition, its footprint, its triangles). PIECE names a piece
(`ruin_wall_3d`) or one look of it (`a:ruin_wall_3d`); none = all. The same bytes each run (fixed seeds).

Units: world pixels (a tile 32); x east, y up, z south; a piece's origin is the middle of its footprint on the ground
and it faces south. Walls are 24 px thick; runs are 64 px (2 tiles) long and end at x = -32 and +32, so they meet.

It builds on `mountain_foot.py` (read as a module without its `main`): its noise, its node helpers and its bake in Cycles.
"""
import json
import math
import os
import struct
import sys
import tempfile

_here = os.path.dirname(os.path.abspath(__file__))
_src = open(os.path.join(_here, "mountain_foot.py")).read().split("\ndef main():")[0]
exec(compile(_src, os.path.join(_here, "mountain_foot.py"), "exec"), globals())   # helpers, `argv`, `LIB`, `OUT`, `ONLY`

import mathutils

KEY_BASE, KEY_GAIN, NORMAL_UP = 0.84, 0.24, 0.55
T = 24.0          # a wall's thickness
WHOLE = 80.0      # a whole wall's height (a hero is about 41 px; the town wall's walk is 64)


def lin(rgb):
    """An sRGB colour 0..255 as linear values."""
    return np.array([((c / 255.0 + 0.055) / 1.055) ** 2.4 for c in rgb])


class Look:
    def __init__(self, key, stone, mortar, hues, course, length, bevel, segments, jitter, moss, ivy, tufts, sharp):
        self.key, self.stone, self.mortar, self.hues = key, stone, mortar, hues
        self.course, self.length, self.bevel, self.segments = course, length, bevel, segments
        self.jitter, self.moss, self.ivy, self.tufts, self.sharp = jitter, moss, ivy, tufts, sharp


LOOKS = {
    "a": Look("a", stone=(150, 146, 134), mortar=(92, 87, 76), hues=[(1.0, 1.0, 1.0), (0.9, 0.93, 0.96), (1.08, 1.04, 0.95), (0.8, 0.8, 0.79), (1.14, 1.13, 1.09)],
              course=9.0, length=19.0, bevel=0.8, segments=1, jitter=0.45, moss=0.6, ivy=0.35, tufts=0.5, sharp=True),
    "b": Look("b", stone=(188, 146, 100), mortar=(142, 118, 86), hues=[(1.0, 1.0, 1.0), (1.08, 0.94, 0.82), (0.92, 0.92, 0.9), (1.12, 1.08, 0.98), (0.84, 0.76, 0.7)],
              course=8.5, length=13.5, bevel=1.9, segments=1, jitter=1.15, moss=0.8, ivy=1.0, tufts=1.0, sharp=False),
}


class Piece:
    """What a piece is made of: faces with their kind (0 stone, 1 mortar, 2 leaf) and a colour of their own."""

    def __init__(self, L, seed):
        self.L = L
        self.rng = np.random.RandomState(seed)
        self.verts, self.faces, self.kinds, self.tints = [], [], [], []

    def r(self, a=0.0, b=1.0):
        return a + (b - a) * self.rng.rand()

    def add_bm(self, bm, kind, tint):
        base = len(self.verts)
        bm.verts.index_update()
        for v in bm.verts:
            self.verts.append((v.co.x, v.co.y, v.co.z))
            self.tints.append(tint)
        for f in bm.faces:
            self.faces.append([base + v.index for v in f.verts])
            self.kinds.append(kind)
        bm.free()

    def stone_tint(self):
        h = self.L.hues[self.rng.randint(len(self.L.hues))]
        return np.array(h) * self.r(0.88, 1.1)

    def hexa(self, c, kind=0, tint=None, bevel=None, jitter=None, cut=None):
        """A block from eight corners (the bottom four counter-clockwise seen from above: (x0,z1) (x1,z1) (x1,z0) (x0,z0),
        then the top four the same way), jittered, its edges bevelled; `cut` = (point, normal) takes away what lies on
        the normal's side (a broken face)."""
        L = self.L
        j = L.jitter if jitter is None else jitter
        bm = bmesh.new()
        vs = [bm.verts.new(tuple(np.array(p, float) + (self.rng.rand(3) - 0.5) * 2 * j * np.array([1.0, 0.6, 1.0]))) for p in c]
        for ids in ((0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)):
            bm.faces.new([vs[i] for i in ids])
        bm.normal_update()
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        if cut is not None:
            geom = list(bm.verts) + list(bm.edges) + list(bm.faces)
            res = bmesh.ops.bisect_plane(bm, geom=geom, plane_co=cut[0], plane_no=cut[1], clear_outer=True)
            edges = [e for e in bm.edges if len(e.link_faces) == 1]
            if edges:
                bmesh.ops.holes_fill(bm, edges=edges)
            if len(bm.faces) < 4:
                bm.free()
                return
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        b = L.bevel if bevel is None else bevel
        if b > 0 and kind == 0:
            short = min((e.calc_length() for e in bm.edges), default=1.0)
            bmesh.ops.bevel(bm, geom=list(bm.edges), offset=min(b, short * 0.33), segments=L.segments, profile=0.6, affect="EDGES", clamp_overlap=True)
        self.add_bm(bm, kind, self.stone_tint() if tint is None else tint)

    def box(self, x0, x1, y0, y1, z0, z1, **kw):
        self.hexa([(x0, y0, z1), (x1, y0, z1), (x1, y0, z0), (x0, y0, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)], **kw)

    def block(self, centre, size, yaw=0.0, pitch=0.0, roll=0.0, **kw):
        """A loose block, turned any way (degrees)."""
        m = mathutils.Euler((math.radians(pitch), math.radians(yaw), math.radians(roll)), "XYZ").to_matrix()
        hx, hy, hz = [s / 2 for s in size]
        local = [(-hx, -hy, hz), (hx, -hy, hz), (hx, -hy, -hz), (-hx, -hy, -hz), (-hx, hy, hz), (hx, hy, hz), (hx, hy, -hz), (-hx, hy, -hz)]
        self.hexa([tuple(np.array(m @ mathutils.Vector(p)) + np.array(centre)) for p in local], **kw)

    def boulder(self, centre, radius, squash=0.65, kind=0):
        """A rough lump: the hull of random points."""
        bm = bmesh.new()
        n = 11 if self.L.sharp else 14
        for _ in range(n):
            d = self.rng.rand(3) - 0.5
            d = d / max(np.linalg.norm(d), 1e-6) * radius * self.r(0.7, 1.1)
            bm.verts.new((centre[0] + d[0], centre[1] + d[1] * squash, centre[2] + d[2]))
        res = bmesh.ops.convex_hull(bm, input=bm.verts)
        junk = list({v for v in res["geom_interior"] + res["geom_unused"] if isinstance(v, bmesh.types.BMVert)})
        bmesh.ops.delete(bm, geom=[v for v in junk if v.is_valid and not v.link_faces], context="VERTS")
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        if not self.L.sharp:
            bmesh.ops.bevel(bm, geom=list(bm.edges), offset=radius * 0.1, segments=1, affect="EDGES", clamp_overlap=True)
        self.add_bm(bm, kind, self.stone_tint())

    # ---- vegetation

    def tuft(self, x, y, z, size=1.0):
        """A tuft of grass: a few bent blades."""
        g = np.array([0.95, 1.15, 0.7]) * self.r(0.8, 1.25)
        for _ in range(9):
            a, lean, h = self.r(0, 6.283), self.r(1.0, 4.0) * size, self.r(4.0, 9.0) * size
            px, pz = x + self.r(-2.5, 2.5) * size, z + self.r(-2.5, 2.5) * size
            sx, sz = math.cos(a + 1.57) * 0.8 * size, math.sin(a + 1.57) * 0.8 * size
            bm = bmesh.new()
            v = [bm.verts.new(p) for p in ((px - sx, y, pz - sz), (px + sx, y, pz + sz), (px + math.cos(a) * lean, y + h, pz + math.sin(a) * lean))]
            bm.faces.new(v)
            self.add_bm(bm, 2, g)

    def leaf(self, p, normal, size, tint):
        n = np.array(normal, float)
        n /= np.linalg.norm(n)
        t = np.cross(n, (0.0, 1.0, 0.0) if abs(n[1]) < 0.9 else (1.0, 0.0, 0.0))
        t /= np.linalg.norm(t)
        u = np.cross(n, t)
        a = self.r(0, 6.283)
        e1, e2 = math.cos(a) * t + math.sin(a) * u, -math.sin(a) * t + math.cos(a) * u
        e1 = e1 + n * self.r(-0.35, 0.35)
        pts = [p + e1 * size, p + e2 * size * 0.55 + n * 0.6, p - e1 * size * 0.8, p - e2 * size * 0.55 + n * 0.6]
        bm = bmesh.new()
        v = [bm.verts.new(tuple(q)) for q in pts]
        bm.faces.new(v)
        self.add_bm(bm, 2, tint)

    def ivy(self, origin, along, normal, width, height, much=1.0):
        """Ivy climbing a face from `origin` (its foot): runners that wander upwards, leaves along them."""
        if self.L.ivy <= 0:
            return
        o, a, n = np.array(origin, float), np.array(along, float), np.array(normal, float)
        runners = int(round(width / 7.0 * much * self.L.ivy))
        for _ in range(runners):
            u, v = self.r(0.0, width), 0.0
            top = height * self.r(0.35, 1.0)
            tone = self.r(0.8, 1.2)
            while v < top:
                for _ in range(5):
                    p = o + a * (u + self.r(-4.0, 4.0)) + np.array((0.0, max(0.5, v + self.r(-2.0, 3.0)), 0.0)) + n * self.r(0.8, 2.6)
                    self.leaf(p, n + np.array((0.0, 0.5, 0.0)), self.r(1.5, 2.8), np.array([0.7, 1.0, 0.55]) * tone * self.r(0.75, 1.3))
                v += 3.6
                u = min(max(u + self.r(-3.0, 3.0), 0.0), width)

    def scree(self, x0, x1, z0, z1, count, size=(2.0, 5.0)):
        for _ in range(count):
            s = self.r(*size)
            self.boulder((self.r(x0, x1), s * 0.3, self.r(z0, z1)), s)

    def growth(self, x0, x1, z0, z1, count):
        for _ in range(int(round(count * self.L.tufts))):
            self.tuft(self.r(x0, x1), 0.0, self.r(z0, z1), self.r(0.8, 1.2))


# ------------------------------------------------------------------ masonry


def profile(points):
    """A top line through (x, height) points."""
    xs, hs = [p[0] for p in points], [p[1] for p in points]
    return lambda x: float(np.interp(x, xs, hs))


def wall(P, x0, x1, top, z0=-T / 2, z1=T / 2, hole=None, ragged=True, base=0.0, along=None, cap=False):
    """A stretch of wall from x0 to x1, its stones laid in courses up to the top line `top(x)`. `hole(y)` = (left, right)
    of an opening at height y, or None. `along` = a function (x, y, z) -> (x, y, z) that puts the wall elsewhere.
    Stones at the broken top are cut aslant (look A) or left out and rounded (look B)."""
    L = P.L
    put = along or (lambda x, y, z: (x, y, z))

    def block(a, b, y0, y1, za, zb, **kw):
        P.hexa([put(*q) for q in ((a, y0, zb), (b, y0, zb), (b, y0, za), (a, y0, za), (a, y1, zb), (b, y1, zb), (b, y1, za), (a, y1, za))], **kw)

    y, k = base, 0
    top_max = max(top(x) for x in np.linspace(x0, x1, 80))
    while y < top_max - L.course * 0.35:
        hc = L.course * (1.0 if L.sharp else P.r(0.8, 1.25))
        x = x0
        first = L.length * (0.5 if k % 2 else 1.0) * P.r(0.8, 1.2)
        while x < x1 - 0.1:
            ln = first if x == x0 else L.length * P.r(0.65, 1.35)
            b = min(x1, x + ln)
            if x1 - b < L.length * 0.4:
                b = x1
            spans = [(x, b)]
            if hole is not None:
                h = hole(y + hc * 0.5)
                if h is not None:
                    spans = [s for s in ((x, min(b, h[0])), (max(x, h[1]), b)) if s[1] - s[0] > 2.0]
            for a, c in spans:
                mid = (a + c) / 2
                t = top(mid) + (P.r(-0.35, 0.35) * L.course if ragged else 0.0)
                if y + hc * 0.45 > t:
                    continue
                broken = ragged and y + hc * 1.5 > top(mid) and top(mid) < top_max - 1.0
                over = P.r(-0.5, 0.5) * (0.6 if L.sharp else 1.4)
                za, zb = z0 - over * 0.6, z1 + over * 0.6
                cut = None
                if broken and L.sharp:
                    slope = (top(c) - top(a)) / max(c - a, 1.0)
                    nx = -slope + P.r(-0.45, 0.45)
                    nz = P.r(-0.3, 0.3)
                    pt = put(mid, y + hc * P.r(0.55, 0.95), 0.0 if (za + zb) == 0 else (za + zb) / 2)
                    nv = np.array(put(mid + nx, y + 1.0, (za + zb) / 2 + nz)) - np.array(put(mid, y, (za + zb) / 2))
                    cut = (pt, tuple(nv))
                gap = 0.35
                jj = L.jitter * (1.8 if broken and not L.sharp else 1.0)
                block(a + gap, c - gap, y + gap * 0.6, y + hc - gap * 0.6, za, zb, cut=cut, jitter=jj)
                if cap and not broken and y + hc * 1.45 > t:
                    block(a + gap, c - gap, y + hc, y + hc + 2.6, z0 - 1.8, z1 + 1.8)
            x = b
        # the mortar core behind this course
        x = x0
        while x < x1 - 0.1:
            b = min(x1, x + 5.0)
            mid = (x + b) / 2
            h = hole(y + hc * 0.5) if hole is not None else None
            if y + hc * 1.15 < top(mid) and not (h is not None and h[0] - 3.0 < mid < h[1] + 3.0):
                block(x, b, y, y + hc, z0 + 2.2, z1 - 2.2, kind=1, tint=np.ones(3), jitter=0.0)
            x = b
        y += hc
        k += 1


def arch_ring(P, cx, spring, radius, width, z0, z1, n=11, keep=None):
    """The voussoirs of a round arch."""
    for i in range(n):
        if keep is not None and not keep(i):
            continue
        a0, a1 = math.pi * i / n + 0.012, math.pi * (i + 1) / n - 0.012
        q = lambda r, a: (cx - r * math.cos(a), spring + r * math.sin(a))
        r0, r1 = radius, radius + width * (1.0 if P.L.sharp else P.r(0.85, 1.15))
        pts = [q(r0, a0), q(r0, a1), q(r1, a1), q(r1, a0)]
        c = [(pts[0][0], pts[0][1], z1), (pts[1][0], pts[1][1], z1), (pts[1][0], pts[1][1], z0), (pts[0][0], pts[0][1], z0),
             (pts[3][0], pts[3][1], z1), (pts[2][0], pts[2][1], z1), (pts[2][0], pts[2][1], z0), (pts[3][0], pts[3][1], z0)]
        P.hexa(c, jitter=P.L.jitter * 0.4)


def round_wall(P, r_in, r_out, top, hole=None, a_from=0.0):
    """A round wall: stones as wedges, course by course; `top(angle)` in degrees (0 = east, 90 = south)."""
    L = P.L
    y, k = 0.0, 0
    top_max = max(top(a) for a in range(0, 360, 3))
    while y < top_max - L.course * 0.35:
        hc = L.course * (1.0 if L.sharp else P.r(0.8, 1.25))
        step = math.degrees(L.length * 1.05 / r_out)
        a = a_from + (step / 2 if k % 2 else 0.0)
        end = a + 360.0
        while a < end - 0.5:
            b = min(end, a + step * P.r(0.7, 1.3))
            if end - b < step * 0.4:
                b = end
            mid = ((a + b) / 2) % 360.0
            t = top(mid) + P.r(-0.35, 0.35) * L.course
            skip = hole is not None and hole(mid, y + hc * 0.5)
            if y + hc * 0.45 <= t and not skip:
                broken = y + hc * 1.5 > top(mid) and top(mid) < top_max - 1.0
                ro = r_out + P.r(-0.4, 0.4) * (1.0 if L.sharp else 2.2) + max(0.0, 14.0 - y) * 0.14
                ri = r_in + P.r(-0.5, 0.5)
                g = math.degrees(0.3 / r_out)
                q = lambda r, d, h: (r * math.cos(math.radians(d)), h, r * math.sin(math.radians(d)))
                c = [q(ro, b - g, y + 0.2), q(ro, a + g, y + 0.2), q(ri, a + g, y + 0.2), q(ri, b - g, y + 0.2),
                     q(ro, b - g, y + hc - 0.2), q(ro, a + g, y + hc - 0.2), q(ri, a + g, y + hc - 0.2), q(ri, b - g, y + hc - 0.2)]
                cut = None
                if broken and L.sharp:
                    pt = q((ro + ri) / 2, mid, y + hc * P.r(0.55, 0.95))
                    tang = (-math.sin(math.radians(mid)), 0.0, math.cos(math.radians(mid)))
                    s = P.r(-0.5, 0.5)
                    cut = (pt, (tang[0] * s, 1.0, tang[2] * s))
                P.hexa(c, cut=cut)
            a = b
        d = 0.0
        while d < 360.0:
            mid = d + 5.0
            if y + hc * 1.15 < top(mid % 360.0) and not (hole is not None and any(hole((mid + o) % 360.0, y + hc * 0.5) for o in (-7.0, 0.0, 7.0))):
                q = lambda r, dd, h: (r * math.cos(math.radians(dd)), h, r * math.sin(math.radians(dd)))
                ro, ri = r_out - 2.4, r_in + 2.0
                P.hexa([q(ro, d + 10, y), q(ro, d, y), q(ri, d, y), q(ri, d + 10, y), q(ro, d + 10, y + hc), q(ro, d, y + hc), q(ri, d, y + hc), q(ri, d + 10, y + hc)],
                       kind=1, tint=np.ones(3), jitter=0.0)
            d += 10.0
        y += hc
        k += 1


def fallen(P, x0, x1, z0, z1, n, size=(10.0, 7.0, 8.0), heap=0.0):
    """Squared blocks lying about, some leaning on the ground."""
    for i in range(n):
        s = np.array(size) * P.r(0.75, 1.2)
        tilt = P.r(-24.0, 24.0)
        P.block((P.r(x0, x1), s[1] * 0.38 + P.r(0.0, heap), P.r(z0, z1)), s, yaw=P.r(0, 180), pitch=tilt, roll=P.r(-18.0, 18.0))


# ------------------------------------------------------------------ the pieces


def p_wall(P):
    wall(P, -32, 32, profile([(-32, WHOLE), (32, WHOLE)]), ragged=False, cap=True)
    # the parapet's stumps: the battlements that are left
    for x, h in ((-26.0, 12.0), (-6.0, 8.0), (20.0, 13.0)):
        wall(P, x - 6, x + 6, profile([(x - 6, WHOLE + 2.6 + h), (x + 6, WHOLE + 2.6 + h * 0.7)]), base=WHOLE + 2.6, z0=-T / 2, z1=-T / 2 + 10)
    wall(P, -32, 32, lambda x: 9.0, z0=T / 2, z1=T / 2 + 3, ragged=False)
    P.ivy((-30, 0, T / 2 + 1), (1, 0, 0), (0, 0, 1), 26, 58, 0.9)
    P.growth(-30, 30, T / 2 + 2, T / 2 + 7, 7)
    P.scree(-28, 28, T / 2 + 3, T / 2 + 9, 4, (1.5, 3.0))


def p_wall_broken(P):
    top = profile([(-32, WHOLE), (-18, WHOLE - 3), (-12, 62), (-3, 58), (3, 36), (12, 45), (20, 30), (32, 34)])
    wall(P, -32, 32, top)
    wall(P, -32, 6, lambda x: 9.0, z0=T / 2, z1=T / 2 + 3, ragged=False)
    P.ivy((-30, 0, T / 2 + 1), (1, 0, 0), (0, 0, 1), 20, 52, 0.8)
    fallen(P, 0, 30, T / 2 + 5, T / 2 + 14, 5)
    P.scree(-10, 30, T / 2 + 2, T / 2 + 15, 14)
    P.scree(-26, 30, -T / 2 - 12, -T / 2 - 2, 8)
    P.growth(-30, 30, T / 2 + 2, T / 2 + 12, 9)


def p_wall_low(P):
    top = profile([(-32, 22), (-22, 26), (-12, 10), (-2, 9), (6, 19), (16, 17), (24, 8), (32, 12)])
    wall(P, -32, 32, top)
    fallen(P, -20, 24, T / 2 + 3, T / 2 + 10, 3, (9.0, 6.0, 7.0))
    P.scree(-28, 28, -T / 2 - 8, T / 2 + 10, 14, (1.5, 3.5))
    P.growth(-30, 30, -T / 2 - 6, T / 2 + 9, 12)


def p_wall_end(P):
    top = profile([(-32, WHOLE), (-22, WHOLE - 6), (-14, 56), (-6, 52), (2, 34), (10, 27), (18, 17), (26, 8), (32, 6)])
    wall(P, -32, 30, top)
    fallen(P, 6, 30, -T / 2 - 6, T / 2 + 12, 7, (10.0, 7.0, 8.0))
    P.scree(2, 34, -T / 2 - 6, T / 2 + 14, 16)
    P.ivy((-30, 0, T / 2 + 1), (1, 0, 0), (0, 0, 1), 24, 48, 0.8)
    P.growth(0, 32, -T / 2 - 8, T / 2 + 14, 10)


def p_corner(P):
    # a corner of two runs, the footprint 64 x 64, the walls in its north and west: the inside of the corner faces the view
    # (with the walls in the north and east the nearer one would hide the other whole)
    north = -32.0 + T
    west = -32.0 + T / 2
    wall(P, -32, 32, profile([(-32, WHOLE + 8), (-14, WHOLE + 8), (-4, WHOLE - 6), (10, 66), (20, 50), (32, 46)]), z0=-32, z1=north)
    wall(P, north, 32, profile([(-8, WHOLE + 4), (6, 64), (16, 52), (24, 30), (32, 26)]), along=lambda x, y, z: (west + z, y, x))
    P.ivy((-4, 0, north + 1), (1, 0, 0), (0, 0, 1), 34, 52, 0.8)
    P.ivy((north + 1, 0, -6), (0, 0, 1), (1, 0, 0), 24, 36, 0.8)
    fallen(P, -4, 18, 2, 24, 5)
    P.scree(-8, 28, -6, 26, 14)
    P.growth(-8, 30, -6, 30, 12)


def p_window(P):
    half, sill, spring = 11.0, 30.0, 54.0

    def hole(y):
        if y < sill or y > spring + half + 4.0:
            return None
        if y <= spring:
            return (-half, half)
        w = math.sqrt(max((half + 4.0) ** 2 - (y - spring) ** 2, 0.0))
        return (-w, w)
    wall(P, -32, 32, profile([(-32, 58), (-24, WHOLE - 6), (-10, WHOLE + 4), (10, WHOLE + 2), (20, 66), (32, 62)]), hole=hole)
    arch_ring(P, 0.0, spring, half, 6.0, -T / 2 - 1.5, T / 2 + 1.5, n=7)
    for sx in (-1, 1):
        for y0 in (sill, sill + 12.0):
            P.box(min(sx * half, sx * (half + 5)), max(sx * half, sx * (half + 5)), y0 + 0.4, y0 + 11.6, -T / 2 - 1.2, T / 2 + 1.2)
    P.box(-half - 7, half + 7, sill - 5, sill, -T / 2 - 3, T / 2 + 3)
    P.ivy((6, 0, T / 2 + 1.5), (1, 0, 0), (0, 0, 1), 24, 66, 0.9)
    P.scree(-28, 28, T / 2 + 2, T / 2 + 12, 7)
    P.growth(-30, 30, T / 2 + 2, T / 2 + 8, 7)


def p_arch(P):
    # 4 tiles wide: piers 32 px wide, the way 2 tiles wide
    spring, r = 42.0, 32.0

    def hole(y):
        if y <= spring:
            return (-r, r)
        if y > spring + r + 9.0:
            return None
        w = math.sqrt(max((r + 8.0) ** 2 - (y - spring) ** 2, 0.0))
        return (-w, w)
    top = profile([(-64, 62), (-52, 66), (-44, 92), (-20, 90), (-8, 86), (6, 88), (22, 84), (34, 72), (46, 56), (64, 48)])
    wall(P, -64, 64, top, hole=hole, z0=-14, z1=14)
    arch_ring(P, 0.0, spring, r, 9.0, -16, 16, n=13)
    for sx in (-1, 1):
        a, b = sorted((sx * (r - 2.5), sx * (r + 12)))
        P.box(a, b, spring - 5, spring, -17.5, 17.5)
        a, b = sorted((sx * r, sx * 64.0))
        wall(P, a, b, lambda x: 9.0, z0=14, z1=17, ragged=False)
        wall(P, a, b, lambda x: 9.0, z0=-17, z1=-14, ragged=False)
    P.ivy((-63, 0, 15), (1, 0, 0), (0, 0, 1), 28, 60, 1.0)
    P.ivy((44, 0, 15), (1, 0, 0), (0, 0, 1), 18, 34, 0.8)
    P.scree(-62, -38, 17, 26, 6)
    P.scree(38, 62, 17, 26, 9)
    fallen(P, 40, 60, 19, 27, 3)
    P.growth(-64, -34, 16, 24, 6)
    P.growth(34, 64, 16, 24, 6)


def p_arch_fallen(P):
    spring, r = 42.0, 32.0
    wall(P, -64, -r, profile([(-64, 34), (-52, 56), (-44, 62), (-36, 50), (-32, 46)]), z0=-14, z1=14)
    wall(P, r, 64, profile([(32, 22), (40, 34), (50, 26), (64, 14)]), z0=-14, z1=14)
    # what is left of the ring on the west side
    arch_ring(P, 0.0, spring, r, 9.0, -16, 16, n=13, keep=lambda i: i < 2)
    P.box(-r - 12, -r + 2.5, spring - 5, spring, -17.5, 17.5)
    # the rest of it came down forward and lies flat in the way, still an arch in outline
    for i in range(2, 13):
        a = math.pi * (i + 0.5) / 13
        x, z = -(r + 5.0) * math.cos(a), 4.0 + 36.0 * math.sin(a)
        slip = P.r(0.5, 4.0) * (1.0 if i > 7 else 0.4)
        P.block((x + P.r(-slip, slip), 4.0 + P.r(-0.5, 0.8), z + P.r(-slip, slip)), (8.6, 9.0, 13.0), yaw=90.0 - math.degrees(a) + P.r(-7, 7) * slip / 2,
                pitch=P.r(-7, 7), roll=P.r(-7, 7))
    fallen(P, -24, 28, -22, 4, 7, (11.0, 7.5, 9.0))
    P.scree(-30, 34, -24, 26, 20, (1.5, 3.5))
    P.ivy((-63, 0, 14.5), (1, 0, 0), (0, 0, 1), 28, 44, 1.0)
    P.growth(-34, 38, -26, 40, 16)


def p_tower(P):
    def top(a):
        pts = [(0, 118), (35, 74), (65, 62), (95, 70), (120, 108), (150, 140), (180, 146), (215, 142), (235, 150), (262, 132), (285, 144), (320, 138), (360, 118)]
        return float(np.interp(a, [p[0] for p in pts], [p[1] for p in pts]))

    def hole(a, y):
        d = lambda c: abs((a - c + 180) % 360 - 180)
        if y < 40 and d(78) < 15 - max(0.0, y - 26) * 0.6:
            return True                      # the doorway
        for c, lo in ((135, 62), (45, 34), (190, 90), (105, 96), (270, 60)):
            if d(c) < 4.5 and lo < y < lo + 22:
                return True                  # slits
        return False
    round_wall(P, 40.0, 56.0, top, hole)
    # the dark inside: a floor of rubble
    P.scree(-28, 28, -28, 28, 22, (4.0, 9.0))
    # a string course where an upper floor lay, and the corbels left of the battlements
    for a in range(140, 300, 24):
        q = math.radians(a)
        P.block((59.0 * math.cos(q), 118.0, 59.0 * math.sin(q)), (10.0, 5.0, 8.0), yaw=-a)
    for k, (lo, hi) in enumerate(((150, 196), (207, 250))):
        round_wall_band(P, 56.0, 60.0, 122.0, 127.0, lo, hi)
    for a0 in (125, 150, 175):
        q = math.radians(a0)
        P.ivy((56.8 * math.cos(q), 0.0, 56.8 * math.sin(q)), (math.sin(q), 0, -math.cos(q)), (math.cos(q), 0, math.sin(q)), 16, 82, 0.9)
    q = math.radians(30)
    P.ivy((56.8 * math.cos(q), 0.0, 56.8 * math.sin(q)), (math.sin(q), 0, -math.cos(q)), (math.cos(q), 0, math.sin(q)), 18, 40, 0.9)
    fallen(P, 2, 56, 50, 66, 8)
    P.scree(-4, 62, 46, 68, 20)
    for a in range(0, 360, 17):
        q = math.radians(a)
        if not 55 < a < 100:
            P.tuft(60.0 * math.cos(q), 0.0, 60.0 * math.sin(q), P.r(0.7, 1.1) * P.L.tufts + 0.2)


def round_wall_band(P, r0, r1, y0, y1, lo, hi):
    a = lo
    while a < hi - 1:
        b = min(hi, a + 13.0)
        q = lambda r, d, h: (r * math.cos(math.radians(d)), h, r * math.sin(math.radians(d)))
        P.hexa([q(r1, b, y0), q(r1, a, y0), q(r0 - 1, a, y0), q(r0 - 1, b, y0), q(r1, b, y1), q(r1, a, y1), q(r0 - 1, a, y1), q(r0 - 1, b, y1)])
        a = b


def p_tower_stump(P):
    def top(a):
        pts = [(0, 44), (30, 24), (60, 10), (95, 8), (125, 26), (160, 52), (200, 62), (230, 46), (265, 58), (300, 38), (330, 52), (360, 44)]
        return float(np.interp(a, [p[0] for p in pts], [p[1] for p in pts]))
    round_wall(P, 40.0, 56.0, top)
    P.scree(-30, 30, -30, 34, 30, (3.0, 9.0))
    fallen(P, -10, 40, 34, 66, 9)
    P.scree(-20, 46, 40, 68, 18)
    P.growth(-36, 36, -36, 36, 26)
    for a in range(0, 360, 21):
        q = math.radians(a)
        P.tuft(61.0 * math.cos(q), 0.0, 61.0 * math.sin(q), 0.9)
    q = math.radians(155)
    P.ivy((56.8 * math.cos(q), 0.0, 56.8 * math.sin(q)), (math.sin(q), 0, -math.cos(q)), (math.cos(q), 0, math.sin(q)), 24, 40, 1.0)


def p_stair(P):
    # 4 tiles long, 1 wide: climbing from the west up to nothing at 72; the lower half stands on masonry, the upper on the
    # half of an arch whose other half is gone, so there is air under the end
    n, x0, x1, rise = 10, -62.0, 46.0, 72.0
    run, up = (x1 - x0) / n, rise / n
    cx, spring, r, band = 40.0, 0.0, 42.0, 10.0

    def under(x):
        return max(0.0, up * math.floor((x - x0) / run) + 0.5)

    def hole(y):
        outer = r + band - 1.0
        if y >= spring + outer:
            return None
        return (cx - math.sqrt(outer ** 2 - max(y - spring, 0.0) ** 2), 200.0)
    wall(P, x0, 34.0, under, z0=-14, z1=13, hole=hole, ragged=False)
    arch_ring(P, cx, spring, r, band, -15, 15, n=15, keep=lambda i: i < 7)
    for i in range(n):
        a, b, h = x0 + i * run, x0 + (i + 1) * run, up * (i + 1)
        cut = None
        if i == n - 1:
            b += 5.0
            cut = ((b - 3.0, h - 3.0, 0.0), (1.0, -0.35, 0.45))
        P.box(a, b + 2.0, max(0.0, h - up - 1.0), h, -16, 16, cut=cut, jitter=P.L.jitter * 0.5)
    fallen(P, 26, 58, -14, 20, 7, (10.0, 7.0, 10.0))
    P.scree(22, 62, -18, 22, 16)
    P.ivy((-40, 0, 14.5), (1, 0, 0), (0, 0, 1), 22, 22, 0.9)
    P.growth(-60, 0, 17, 22, 6)


def pillar(P, x, z, h, broken=False):
    P.box(x - 11, x + 11, 0, 6, z - 11, z + 11)
    P.box(x - 9.5, x + 9.5, 6, 9, z - 9.5, z + 9.5)
    y, drum = 9.0, 13.0
    while y < h - 1:
        top = min(h, y + drum)
        last = top >= h - 1
        c = bmesh.new()
        n = 14
        vs = []
        for yy in (y + 0.25, top - 0.25):
            for i in range(n):
                a = 2 * math.pi * i / n
                lift = P.r(-5.0, 3.0) if broken and last and yy > y + 1 else 0.0
                vs.append(c.verts.new((x + 8.2 * math.cos(a), yy + lift, z + 8.2 * math.sin(a))))
        for i in range(n):
            j = (i + 1) % n
            c.faces.new((vs[i], vs[n + i], vs[n + j], vs[j]))
        c.faces.new([vs[i] for i in range(n)])
        c.faces.new([vs[n + i] for i in reversed(range(n))])
        bmesh.ops.recalc_face_normals(c, faces=c.faces)
        bmesh.ops.bevel(c, geom=list(c.edges), offset=P.L.bevel * 0.7, segments=1, affect="EDGES", clamp_overlap=True)
        P.add_bm(c, 0, P.stone_tint())
        y = top
    if not broken:
        P.box(x - 9.5, x + 9.5, h, h + 3, z - 9.5, z + 9.5)
        P.box(x - 12, x + 12, h + 3, h + 9, z - 12, z + 12)


def p_pillar(P):
    pillar(P, 0, 0, 62)
    P.ivy((-6, 0, 8.6), (1, 0, 0), (0, 0, 1), 12, 34, 1.2)
    P.growth(-12, 12, 10, 14, 4)


def p_pillar_broken(P):
    pillar(P, -6, -3, 30, broken=True)
    for i, x in enumerate((8.0, 20.0)):
        P.block((x, 6.0, 5.0 + i * 3), (12.0, 11.5, 11.5), yaw=-14 + i * 30, roll=4)
    P.scree(-14, 26, -10, 14, 8, (1.5, 3.5))
    P.growth(-14, 24, -9, 12, 6)


def heap(P, rx, rz, h, lumps, blocks):
    for i in range(lumps):
        a, d = P.r(0, 6.283), math.sqrt(P.r())
        x, z = math.cos(a) * d * rx, math.sin(a) * d * rz
        s = P.r(3.0, 7.0) * (1.0 - 0.35 * d)
        P.boulder((x, max(s * 0.3, h * (1.0 - d * d) * P.r(0.5, 0.95)), z), s + (1.0 - d) * h * 0.18)
    for i in range(blocks):
        a, d = P.r(0, 6.283), P.r(0.2, 1.0)
        x, z = math.cos(a) * d * rx, math.sin(a) * d * rz
        P.block((x, 3.0 + h * (1.0 - d) * 0.9, z), (P.r(8, 12), P.r(5, 7), P.r(6, 9)), yaw=P.r(0, 180), pitch=P.r(-28, 28), roll=P.r(-28, 28))
    P.scree(-rx - 3, rx + 3, -rz - 2, rz + 4, int(lumps * 0.5), (1.0, 2.6))
    P.growth(-rx - 2, rx + 2, -rz, rz + 3, int(lumps * 0.25))


def p_rubble_s(P):
    heap(P, 11, 9, 5, 12, 2)


def p_rubble_m(P):
    heap(P, 25, 20, 14, 46, 8)


def p_rubble_l(P):
    heap(P, 45, 30, 28, 110, 20)


def p_blocks(P):
    for x, y, z, yaw, roll in ((-16, 4.5, 2, 8, 0), (-2, 4.5, -5, -26, 0), (-10, 12.5, -1, 34, 7), (16, 4.0, 7, 61, -5), (20, 5.5, -8, -12, 22)):
        P.block((x, y, z), (15.0, 9.0, 10.0), yaw=yaw, roll=roll)
    P.scree(-26, 28, -12, 14, 9, (1.5, 3.0))
    P.growth(-26, 28, -10, 14, 8)


# name -> (builder, footprint in px, what blocks the way, what it hides)
PIECES = {
    "ruin_wall_3d": (p_wall, (64, 24)),
    "ruin_wall_broken_3d": (p_wall_broken, (64, 24)),
    "ruin_wall_low_3d": (p_wall_low, (64, 24)),
    "ruin_wall_end_3d": (p_wall_end, (64, 24)),
    "ruin_corner_3d": (p_corner, (64, 64)),
    "ruin_window_3d": (p_window, (64, 24)),
    "ruin_arch_3d": (p_arch, (128, 32)),
    "ruin_arch_fallen_3d": (p_arch_fallen, (128, 32)),
    "ruin_tower_3d": (p_tower, (128, 128)),
    "ruin_tower_stump_3d": (p_tower_stump, (128, 128)),
    "ruin_stair_3d": (p_stair, (128, 32)),
    "ruin_pillar_3d": (p_pillar, (20, 20)),
    "ruin_pillar_broken_3d": (p_pillar_broken, (40, 20)),
    "ruin_rubble_s_3d": (p_rubble_s, (32, 24)),
    "ruin_rubble_m_3d": (p_rubble_m, (64, 48)),
    "ruin_rubble_l_3d": (p_rubble_l, (96, 64)),
    "ruin_blocks_3d": (p_blocks, (64, 32)),
}


# ------------------------------------------------------------------ paint and export


def glb_texture(path):
    """`mountain_foot`'s, through a file of this run's own: two builds into one folder would meet on its fixed name."""
    with open(path, "rb") as f:
        b = f.read()
    n = struct.unpack_from("<I", b, 12)[0]
    j = json.loads(b[20:20 + n])
    data = b[20 + n + 8:]
    im = j["images"][0]
    bv = j["bufferViews"][im["bufferView"]]
    raw = data[bv.get("byteOffset", 0): bv.get("byteOffset", 0) + bv["byteLength"]]
    with tempfile.NamedTemporaryFile(suffix=".png" if "png" in im.get("mimeType", "") else ".jpg") as f:
        f.write(raw)
        f.flush()
        return load_px(f.name)


def grain_images():
    """The boulder's grain as a grey picture about 0.5 (kept as numbers, not as a colour)."""
    bould = glb_texture(os.path.join(LIB, "models", "boulder_3d.glb"))
    out = {}
    for name, box, k in (("grain", (45, 610, 320, 870), 1.0), ("lichen", (575, 330, 760, 515), 1.0)):
        g = tileable(crop(bould, box), 512)[..., :3].mean(axis=2)
        g = np.clip(0.5 + (g / g.mean() - 1.0) * 0.55 * k, 0.05, 0.95)
        px = np.ones((512, 512, 4), np.float32)
        px[..., :3] = g[..., None]
        img = bpy.data.images.new("ruin_" + name, 512, 512, alpha=False)
        img.colorspace_settings.name = "Non-Color"
        img.pixels.foreach_set(px.ravel())
        img.pack()
        out[name] = img
    return out


def materials(L, tx):
    mats = []
    for kind, name in enumerate(("stone", "mortar", "leaf")):
        mat = bpy.data.materials.new("ruin_" + name)
        nt, N, Lk = nodes_for(mat)
        coord = N.new("ShaderNodeTexCoord").outputs["Object"]
        base = {0: L.stone, 1: L.mortar, 2: (86, 112, 46)}[kind]
        col_in = tuple(lin(base)) + (1.0,)
        tint = attr(nt, "tint").outputs["Color"]
        col = mix(nt, col_in, tint, 1.0, "MULTIPLY")
        if kind < 2:
            grain = tri_tex(nt, tx["grain"], 1 / 40.0, 0.3, coord)
            lichen = tri_tex(nt, tx["lichen"], 1 / 90.0, 0.3, coord)
            for g in (grain, lichen):
                two = N.new("ShaderNodeVectorMath")
                two.operation = "SCALE"
                Lk.new(g, two.inputs[0])
                two.inputs["Scale"].default_value = 2.0
                col = mix(nt, col, two.outputs[0], 1.0, "MULTIPLY")

            def noise(scale, detail):
                t = N.new("ShaderNodeTexNoise")
                t.inputs["Scale"].default_value = scale
                t.inputs["Detail"].default_value = detail
                Lk.new(coord, t.inputs["Vector"])
                return t.outputs["Fac"]
            geo = N.new("ShaderNodeNewGeometry")
            height = sep(nt, coord)[2]
            # dark streaks of weather running down, and damp at the foot
            stretch = N.new("ShaderNodeVectorMath")
            stretch.operation = "MULTIPLY"
            Lk.new(coord, stretch.inputs[0])
            stretch.inputs[1].default_value = (1.0, 1.0, 0.12)
            sn = N.new("ShaderNodeTexNoise")
            sn.inputs["Scale"].default_value = 0.12
            sn.inputs["Detail"].default_value = 3.0
            Lk.new(stretch.outputs[0], sn.inputs["Vector"])
            streak = math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", sn.outputs["Fac"], 0.52), 3.0, True)
            col = mix(nt, col, (0.62, 0.58, 0.52, 1.0), math_node(nt, "MULTIPLY", streak, 0.75), "MULTIPLY")
            damp = math_node(nt, "SUBTRACT", 1.0, math_node(nt, "MULTIPLY", height, 1.0 / 22.0), True)
            col = mix(nt, col, (0.66, 0.66, 0.56, 1.0), damp, "MULTIPLY")
            # moss on what faces the sky and, in patches, up from the ground
            up = sep(nt, geo.outputs["Normal"])[2]
            sky = math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", up, 0.45), 2.0, True)
            foot = math_node(nt, "SUBTRACT", 1.0, math_node(nt, "MULTIPLY", height, 1.0 / 30.0), True)
            where = math_node(nt, "ADD", math_node(nt, "MULTIPLY", sky, 0.85), math_node(nt, "MULTIPLY", foot, 0.55))
            where = math_node(nt, "MULTIPLY", where, L.moss)
            patch = math_node(nt, "ADD", where, math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", noise(0.07, 6.0), 0.55), 3.2))
            moss_f = math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", patch, 0.2), 2.5, True)
            mn = math_node(nt, "ADD", math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", noise(0.45, 3.0), 0.5), 2.4), 1.0)
            moss = mix(nt, tuple(lin((92, 110, 44))) + (1.0,), mn, 1.0, "MULTIPLY")
            col = mix(nt, col, moss, moss_f)
            # the corners worn pale, the clefts dark
            pt = math_node(nt, "ADD", math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", geo.outputs["Pointiness"], 0.5), 1.2), 1.0)
            col = mix(nt, col, pt, 1.0, "MULTIPLY")
        finish(nt, col, 9.0 if kind < 2 else 4.0, 1.0)
        mats.append(mat)
    return mats


def bake(ob, name, out_dir, tex_size):
    select_only(ob)
    me = ob.data
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(62), island_margin=0.0, area_weight=0.0, scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.0016, rotate=True, margin_method="FRACTION")
    bpy.ops.object.mode_set(mode="OBJECT")
    img = bpy.data.images.new(name + "_tex", tex_size, tex_size, alpha=False)
    for mat in me.materials:
        t = mat.node_tree.nodes.new("ShaderNodeTexImage")
        t.image = img
        mat.node_tree.nodes.active = t
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = 12
    sc.cycles.seed = 7
    sc.render.bake.margin = 2
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    bpy.ops.object.bake(type="EMIT")
    px = np.array(img.pixels[:], dtype=np.float32).reshape(tex_size, tex_size, 4)
    px[..., 3] = 1.0
    img.pixels.foreach_set(px.ravel())
    out = bpy.data.materials.new(name)
    nt, N, L = nodes_for(out)
    t = N.new("ShaderNodeTexImage")
    t.image = img
    bs = N.new("ShaderNodeBsdfPrincipled")
    bs.inputs["Roughness"].default_value = 0.95
    bs.inputs["Metallic"].default_value = 0.0
    L.new(t.outputs["Color"], bs.inputs["Base Color"])
    o = N.new("ShaderNodeOutputMaterial")
    L.new(bs.outputs[0], o.inputs["Surface"])
    me.materials.clear()
    me.materials.append(out)
    for a in list(me.color_attributes):
        me.color_attributes.remove(a)
    # flat faces, their normals bent a little to the sky so the north and west sides don't go black
    nv = np.zeros(len(me.loops) * 3)
    me.corner_normals.foreach_get("vector", nv)
    nv = nv.reshape(-1, 3) + np.array([0.0, 0.0, NORMAL_UP])
    nv /= np.maximum(np.linalg.norm(nv, axis=1, keepdims=True), 1e-6)
    me.normals_split_custom_set([tuple(v) for v in nv])
    path = os.path.join(out_dir, name + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_image_format="JPEG", export_jpeg_quality=86,
                              export_apply=True, export_normals=True, export_texcoords=True, export_materials="EXPORT", export_yup=True,
                              export_extras=False, export_animations=False, export_skins=False, export_morph=False)


def build(name, L, out_dir):
    clear()
    tx = grain_images()
    fn, foot = PIECES[name]
    P = Piece(L, 500 + sum(map(ord, name)))
    fn(P)
    verts = np.array(P.verts, float)
    ob = mesh_object(name, verts, P.faces)
    me = ob.data
    assert len(me.polygons) == len(P.kinds), "a face was dropped"
    mats = materials(L, tx)
    for m in mats:
        me.materials.append(m)
    me.polygons.foreach_set("material_index", np.array(P.kinds, np.int32))
    for p in me.polygons:
        p.use_smooth = False
    set_color_attr(me, "tint", np.array(P.tints, np.float32))
    area = sum(p.area for p in me.polygons)
    bake(ob, name, out_dir, 2048 if area > 40000 else 1024)
    lo = np.min([v.co[:] for v in me.vertices], 0)
    hi = np.max([v.co[:] for v in me.vertices], 0)
    info = dict(height=round(float(hi[2] - lo[2]), 1), width=round(float(hi[0] - lo[0]), 1), depth=round(float(hi[1] - lo[1]), 1),
                footprint=list(foot), triangles=tri_count(ob))
    print(f"[ruin] {L.key} {name}: {info}")
    return info


def main_kit():
    for key, L in LOOKS.items():
        out_dir = os.path.join(OUT, key)
        os.makedirs(out_dir, exist_ok=True)
        rp = os.path.join(out_dir, "ruin_kit_report.json")
        report = json.load(open(rp)) if ONLY and os.path.exists(rp) else {}
        for name in PIECES:
            if ONLY and name not in ONLY and f"{key}:{name}" not in ONLY:
                continue
            report[name] = build(name, L, out_dir)
            with open(rp, "w") as f:
                json.dump(report, f, indent=1, sort_keys=True)


main_kit()
