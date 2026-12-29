#!/usr/bin/env python3
"""The castle ruin kit: broken walls, a gate arch whole and fallen, a doorway, round towers, a stair into the air,
pillars, a chimney and rubble, built stone by stone in two looks (needs numpy and Pillow).

  python3 scripts/art/props/ruin_kit.py LIBRARY OUT_DIR [PIECE...]

LIBRARY is the starter library (`assets/starter_library`; the stones' grain is the *Boulder*'s own texture). Writes
OUT_DIR/ruin_<piece>_<look>_3d.glb (look `a`: grey weathered ashlar, sharp broken stones, moss; look `b`: warm
sandstone rubble masonry, rounder, more overgrown) and OUT_DIR/ruin_kit_report.json (each model's height for its
model definition, its triangles and bytes). PIECE (`wall`, `tower`...) builds only those. The same bytes each run.

Units: world pixels (a tile 32); x east, y up, z south; a model's origin is the middle of its prop's footprint on the
ground and it faces south. Walls are 24 px thick in footprints 32 deep, so runs keep to the tiles.

Every model of a look carries the same atlas picture (painted here from the grain), so the editor's *compact models*
puts it into `models/textures/` once a look. A stone's edges are a chamfer on its two faces, painted along the atlas
cell's rim; its weather and moss on the ground are vertex colours.
"""
import io
import json
import math
import os
import struct
import sys
import zlib

import numpy as np
from PIL import Image

T = 24.0          # a wall's thickness
WHOLE = 80.0      # a whole wall's height (a hero is about 41 px)
RIM = 0.10        # the share of an atlas cell that is a stone's edge
ATLAS = 1024
CW, CH = 128, 64  # an atlas cell
NORMAL_UP = 0.55  # normals are bent to the sky so north and west faces don't go black
KEY = np.array([-0.55, 1.0, -0.45]) / np.linalg.norm([-0.55, 1.0, -0.45])


class Look:
    def __init__(self, key, stone, hues, course, length, chamfer, depth, jitter, moss, ivy, tufts, sharp):
        self.key, self.stone, self.hues, self.course, self.length = key, stone, hues, course, length
        self.chamfer, self.depth, self.jitter, self.moss, self.ivy, self.tufts, self.sharp = chamfer, depth, jitter, moss, ivy, tufts, sharp


LOOKS = {
    "a": Look("a", stone=(194, 189, 175), hues=[(1.0, 1.0, 1.0), (0.95, 0.96, 0.97), (1.05, 1.02, 0.95), (0.87, 0.87, 0.85), (1.09, 1.08, 1.04)],
              course=9.0, length=19.0, chamfer=0.9, depth=0.9, jitter=0.4, moss=0.45, ivy=0.35, tufts=0.5, sharp=True),
    "b": Look("b", stone=(222, 183, 132), hues=[(1.0, 1.0, 1.0), (1.04, 0.96, 0.89), (0.95, 0.95, 0.93), (1.06, 1.05, 0.99), (0.91, 0.86, 0.82)],
              course=8.5, length=14.0, chamfer=1.8, depth=1.6, jitter=1.0, moss=0.65, ivy=1.0, tufts=1.0, sharp=False),
}


# ------------------------------------------------------------------ the atlas


def value_noise(rng, h, w, cell):
    gh, gw = h // cell + 2, w // cell + 2
    g = rng.rand(gh, gw)
    y = np.arange(h) / cell
    x = np.arange(w) / cell
    y0, x0 = y.astype(int), x.astype(int)
    ty, tx = y - y0, x - x0
    ty, tx = ty * ty * (3 - 2 * ty), tx * tx * (3 - 2 * tx)
    a = g[y0][:, x0] * (1 - tx) + g[y0][:, x0 + 1] * tx
    b = g[y0 + 1][:, x0] * (1 - tx) + g[y0 + 1][:, x0 + 1] * tx
    return a * (1 - ty[:, None]) + b * ty[:, None]


def boulder_grain(library):
    b = open(os.path.join(library, "models", "boulder_3d.glb"), "rb").read()
    n = struct.unpack_from("<I", b, 12)[0]
    j = json.loads(b[20:20 + n])
    data = b[20 + n + 8:]
    bv = j["bufferViews"][j["images"][0]["bufferView"]]
    raw = data[bv.get("byteOffset", 0): bv.get("byteOffset", 0) + bv["byteLength"]]
    g = np.asarray(Image.open(io.BytesIO(raw)).convert("L").crop((45, 610, 320, 870)).resize((512, 512), Image.LANCZOS), float)
    return g / g.mean()


class Atlas:
    """Cells of 128 x 64: rows 0-7 stone faces (the last two rows mossy at the foot), 8-11 stone tops (mossed),
    12 leaves, 13 rough stone (rubble), 14 rough stone mossed."""

    def __init__(self, L, grain):
        rng = np.random.RandomState(11 if L.key == "a" else 12)
        img = np.zeros((ATLAS, ATLAS, 3))
        moss_rgb = np.array((106, 114, 66), float)
        for row in range(16):
            for col in range(8):
                gy, gx = rng.randint(0, 512 - CH), rng.randint(0, 512 - CW)
                g = grain[gy:gy + CH, gx:gx + CW]
                g = 1.0 + (g - 1.0) * 0.65
                big = value_noise(rng, CH, CW, 24)
                fine = value_noise(rng, CH, CW, 5)
                if row == 12:
                    c = np.array((92, 122, 48), float) * (0.7 + 0.11 * col) * (0.75 + 0.5 * fine)[..., None]
                else:
                    hue = np.array(L.hues[(row + col) % len(L.hues)])
                    c = np.array(L.stone, float) * hue * (g * (0.86 + 0.28 * big))[..., None]
                    pits = (value_noise(rng, CH, CW, 3) > 0.78)
                    c[pits] *= 0.8
                    yy, xx = np.mgrid[0:CH, 0:CW]
                    u, v = (xx + 0.5) / CW, (yy + 0.5) / CH
                    wob = (fine - 0.5) * 0.05
                    top, left, bottom, right = v + wob < RIM, u + wob < RIM * 0.55, v + wob > 1 - RIM * 1.2, u + wob > 1 - RIM * 0.6
                    if row < 8 or row > 12:
                        c[top | left] *= 1.14
                        c[bottom | right] *= 0.66
                        edge = np.minimum(np.minimum(u, 1 - u) * CW, np.minimum(v, 1 - v) * CH) + (fine - 0.5) * 3
                        c[edge < 2.2] *= 0.55
                    mossy = None
                    if row in (6, 7):
                        mossy = np.clip((v - 0.45) * 2.2 + (big - 0.5) * 2.2 + (fine - 0.5) * 1.2, 0, 1) * min(1.0, L.moss * 1.5)
                    elif 8 <= row < 12:
                        mossy = np.clip((big - (0.84 - 0.45 * L.moss * (0.5 + 0.25 * (row - 8)))) * 4 + (fine - 0.5) * 2.4, 0, 1)
                    elif row == 14:
                        mossy = np.clip((big - 0.55) * 4 + (fine - 0.5) * 2.4, 0, 1) * L.moss
                    if mossy is not None:
                        m = moss_rgb * (0.6 + 0.8 * value_noise(rng, CH, CW, 3))[..., None]
                        c = c * (1 - mossy[..., None]) + m * mossy[..., None]
                img[row * CH:(row + 1) * CH, col * CW:(col + 1) * CW] = c
        out = io.BytesIO()
        Image.fromarray(np.clip(img, 0, 255).astype(np.uint8), "RGB").save(out, "JPEG", quality=84)
        self.jpeg = out.getvalue()

    def cell(self, row, col, u, v):
        """The texture coordinate of (u, v) (0..1, v down) in a cell, a texel inside it."""
        return ((col * CW + 1 + u * (CW - 2)) / ATLAS, (row * CH + 1 + v * (CH - 2)) / ATLAS)


# ------------------------------------------------------------------ the piece


class Piece:
    def __init__(self, L, atlas, seed, over=False):
        self.L, self.A, self.over = L, atlas, over
        self.rng = np.random.RandomState(seed)
        self.solids = []      # (planes) of each stone, to drop the faces that lie against another
        self.faces = []       # (points, uvs, normal, tint, owner)
        self.origin = np.zeros(3)

    def r(self, a=0.0, b=1.0):
        return a + (b - a) * self.rng.rand()

    def tint(self):
        h = np.array(self.L.hues[self.rng.randint(len(self.L.hues))])
        return np.clip(h * self.r(0.86, 1.02), 0, 1.1)

    def face(self, pts, uvs, tint, owner, centre=None):
        pts = [np.asarray(p, float) for p in pts]
        n = np.zeros(3)
        for i in range(len(pts)):
            a, b = pts[i], pts[(i + 1) % len(pts)]
            n += np.array([(a[1] - b[1]) * (a[2] + b[2]), (a[2] - b[2]) * (a[0] + b[0]), (a[0] - b[0]) * (a[1] + b[1])])
        length = np.linalg.norm(n)
        if length < 1e-6:
            return
        n /= length
        if centre is not None and np.dot(n, np.mean(pts, axis=0) - centre) < 0:
            n, pts, uvs = -n, pts[::-1], uvs[::-1]
        self.faces.append((pts, uvs, n, tint, owner))

    def stone(self, c, tint=None, jitter=None, chamfer=True, back=True, moss=0.0, rough=False):
        """A block from eight corners (the bottom four: front left, front right, back right, back left; then the top
        four likewise), jittered; its front and back edges chamfered."""
        L = self.L
        j = L.jitter if jitter is None else jitter
        c = [np.array(p, float) + (self.rng.rand(3) - 0.5) * 2 * j * np.array([0.7, 0.5, 0.8]) for p in c]
        for p in c:
            p[1] = max(p[1], 0.0)
        centre = np.mean(c, axis=0)
        owner = len(self.solids)
        tint = self.tint() if tint is None else tint
        col = self.rng.randint(8)
        side_row = self.rng.randint(6)
        top_row = 8 + self.rng.randint(4)
        if rough:
            side_row, top_row = 13, 14 if self.rng.rand() < L.moss else 13
        elif centre[1] < 26 and self.rng.rand() < L.moss * (0.55 if not self.over else 1.6):
            side_row = 6 + self.rng.randint(2)
        elif self.over and self.rng.rand() < 0.3:
            side_row = 6 + self.rng.randint(2)
        planes = []
        quads = {"front": (0, 1, 5, 4), "right": (1, 2, 6, 5), "back": (2, 3, 7, 6), "left": (3, 0, 4, 7), "top": (4, 5, 6, 7), "bottom": (3, 2, 1, 0)}
        for name, ids in quads.items():
            pts = [c[i] for i in ids]
            n = np.cross(pts[2] - pts[0], pts[3] - pts[1])
            ln = np.linalg.norm(n)
            if ln < 1e-6:
                continue
            n /= ln
            m = np.mean(pts, axis=0)
            if np.dot(n, m - centre) < 0:
                n = -n
            planes.append((n, float(np.dot(n, m))))
        self.solids.append(planes)
        inset = {}
        outline = [p.copy() for p in c]
        do = {"front": chamfer, "back": chamfer and back}
        for name, on in do.items():
            if not on:
                continue
            ids = quads[name]
            pts = [c[i] for i in ids]
            m = np.mean(pts, axis=0)
            n = np.cross(pts[2] - pts[0], pts[3] - pts[1])
            n /= max(np.linalg.norm(n), 1e-6)
            if np.dot(n, m - centre) < 0:
                n = -n
            # the face's own two directions: along its bottom edge and up its sides
            along, up = (pts[1] + pts[2]) - (pts[0] + pts[3]), (pts[2] + pts[3]) - (pts[0] + pts[1])
            wid, hei = np.linalg.norm(along) / 2, np.linalg.norm(up) / 2
            along, up = along / max(np.linalg.norm(along), 1e-6), up / max(np.linalg.norm(up), 1e-6)
            b = min(L.chamfer, wid * 0.25, hei * 0.3)
            signs = ((1, 1), (-1, 1), (-1, -1), (1, -1))
            inset[name] = [pts[k] + along * b * signs[k][0] + up * b * signs[k][1] for k in range(4)]
            for k, i in enumerate(ids):
                outline[i] = c[i] - n * min(L.depth, b * 1.2)
        for name, ids in quads.items():
            row = top_row if name == "top" else side_row
            t = tint * (np.array([1.0 - 0.3 * moss, 1.0, 1.0 - 0.45 * moss]) if name == "top" else 1.0)
            corner = ((0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0))
            inner = tuple((RIM + u * (1 - 2 * RIM), RIM + v * (1 - 2 * RIM)) for u, v in corner)
            if name in inset:
                out = [outline[i] for i in ids]
                self.face(inset[name], [self.A.cell(side_row, col, *q) for q in inner], tint, owner, centre)
                for k in range(4):
                    nk = (k + 1) % 4
                    self.face([out[k], out[nk], inset[name][nk], inset[name][k]], [self.A.cell(side_row, col, *q) for q in (corner[k], corner[nk], inner[nk], inner[k])], tint, owner, centre)
            else:
                self.face([outline[i] for i in ids], [self.A.cell(row, col, *q) for q in inner], t, owner, centre)

    def box(self, x0, x1, y0, y1, z0, z1, **kw):
        self.stone([(x0, y0, z1), (x1, y0, z1), (x1, y0, z0), (x0, y0, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)], **kw)

    def block(self, centre, size, yaw=0.0, pitch=0.0, roll=0.0, **kw):
        """A loose block, turned any way (degrees)."""
        a, b, c = (math.radians(v) for v in (pitch, yaw, roll))
        rx = np.array([[1, 0, 0], [0, math.cos(a), -math.sin(a)], [0, math.sin(a), math.cos(a)]])
        ry = np.array([[math.cos(b), 0, math.sin(b)], [0, 1, 0], [-math.sin(b), 0, math.cos(b)]])
        rz = np.array([[math.cos(c), -math.sin(c), 0], [math.sin(c), math.cos(c), 0], [0, 0, 1]])
        m = rz @ ry @ rx
        hx, hy, hz = [s / 2 for s in size]
        local = [(-hx, -hy, hz), (hx, -hy, hz), (hx, -hy, -hz), (-hx, -hy, -hz), (-hx, hy, hz), (hx, hy, hz), (hx, hy, -hz), (-hx, hy, -hz)]
        self.stone([m @ np.array(p) + np.array(centre) for p in local], **kw)

    def boulder(self, centre, radius, squash=0.65):
        """A rough lump: a jittered twenty-sided stone."""
        t = (1 + 5 ** 0.5) / 2
        v = [(-1, t, 0), (1, t, 0), (-1, -t, 0), (1, -t, 0), (0, -1, t), (0, 1, t), (0, -1, -t), (0, 1, -t), (t, 0, -1), (t, 0, 1), (-t, 0, -1), (-t, 0, 1)]
        f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8),
             (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
        yaw = self.r(0, 6.283)
        cs, sn = math.cos(yaw), math.sin(yaw)
        wob = 0.45 if self.L.sharp else 0.3
        pts = []
        for p in v:
            p = np.array(p, float) / math.hypot(1, t) * radius * self.r(1 - wob, 1.1)
            p = np.array([p[0] * cs - p[2] * sn, p[1] * squash, p[0] * sn + p[2] * cs]) + np.array(centre)
            p[1] = max(p[1], 0.0)
            pts.append(p)
        tint, col = self.tint(), self.rng.randint(8)
        row = 14 if self.rng.rand() < self.L.moss * 0.7 else 13
        owner = len(self.solids)
        self.solids.append([])
        for tri in f:
            q = [pts[i] for i in tri]
            self.face(q, [self.A.cell(row, col, *uv) for uv in ((0.15, 0.85), (0.85, 0.85), (0.5, 0.15))], tint, owner, np.array(centre))

    # ---- vegetation

    def leaf_uv(self, n):
        col = self.rng.randint(8)
        return [self.A.cell(12, col, *q) for q in ((0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8))[:n]]

    def tuft(self, x, y, z, size=1.0):
        for _ in range(7):
            a, lean, h = self.r(0, 6.283), self.r(1.0, 4.0) * size, self.r(4.0, 9.0) * size
            px, pz = x + self.r(-2.5, 2.5) * size, z + self.r(-2.5, 2.5) * size
            sx, sz = math.cos(a + 1.57) * 0.8 * size, math.sin(a + 1.57) * 0.8 * size
            self.face([(px - sx, y, pz - sz), (px + sx, y, pz + sz), (px + math.cos(a) * lean, y + h, pz + math.sin(a) * lean)], self.leaf_uv(3), np.ones(3), -1)

    def ivy(self, origin, along, normal, width, height, much=1.0):
        """Ivy climbing a face from `origin` (its foot): runners that wander upwards, leaves along them."""
        o, a, n = np.array(origin, float), np.array(along, float), np.array(normal, float)
        n /= np.linalg.norm(n)
        L = self.L
        runners = int(round(width / 7.0 * much * (max(L.ivy, 1.0) if self.over else L.ivy)))
        for _ in range(runners):
            u, v = self.r(0.0, width), 0.0
            top = height * self.r(0.35, 1.0)
            tone = self.r(0.8, 1.15)
            while v < top:
                for _ in range(3):
                    p = o + a * (u + self.r(-4.0, 4.0)) + np.array((0.0, max(1.0, v + self.r(-2.0, 3.0)), 0.0)) + n * self.r(0.8, 2.4)
                    size = self.r(2.0, 3.4)
                    nn = n + np.array((0.0, 0.5, 0.0))
                    nn /= np.linalg.norm(nn)
                    t = np.cross(nn, (0.0, 1.0, 0.0) if abs(nn[1]) < 0.9 else (1.0, 0.0, 0.0))
                    t /= np.linalg.norm(t)
                    w = np.cross(nn, t)
                    ang = self.r(0, 6.283)
                    e1 = math.cos(ang) * t + math.sin(ang) * w + nn * self.r(-0.35, 0.35)
                    e2 = -math.sin(ang) * t + math.cos(ang) * w
                    pts = [p + e1 * size, p + e2 * size * 0.55, p - e1 * size * 0.8, p - e2 * size * 0.55]
                    self.face(pts, self.leaf_uv(4), np.clip(np.array([1.0, 1.05, 0.9]) * tone * self.r(0.75, 1.2), 0, 1.2), -1, p - n * 5)
                v += 3.8
                u = min(max(u + self.r(-3.0, 3.0), 0.0), width)

    def scree(self, x0, x1, z0, z1, count, size=(2.0, 5.0)):
        for _ in range(count):
            s = self.r(*size)
            self.boulder((self.r(x0, x1), s * 0.3, self.r(z0, z1)), s)

    def growth(self, x0, x1, z0, z1, count):
        for _ in range(int(round(count * (self.L.tufts + (0.8 if self.over else 0.0))))):
            self.tuft(self.r(x0, x1), 0.0, self.r(z0, z1), self.r(0.8, 1.2))

    # ---- out

    def hidden(self, i, solid_pts):
        pts, _, n, _, owner = self.faces[i]
        if owner < 0:
            return False
        if np.all(np.abs([p[1] for p in pts]) < 1.6):     # lies on the ground
            return True
        m = np.mean(pts, axis=0)
        probes = [m + (p - m) * 0.75 + n * 0.9 for p in pts] + [m + n * 0.9]
        for q in probes:
            inside = False
            for k in solid_pts.get((int(q[0] // 24), int(q[1] // 24), int(q[2] // 24)), ()):
                if k != owner and all(float(np.dot(pn, q)) - d <= 0.05 for pn, d in self.solids[k]):
                    inside = True
                    break
            if not inside:
                return False
        return True

    def glb(self):
        buckets = {}
        for k, planes in enumerate(self.solids):
            if not planes:
                continue
            pts = [p for f in self.faces if f[4] == k for p in f[0]]
            lo, hi = np.min(pts, axis=0) - 2, np.max(pts, axis=0) + 2
            for x in range(int(lo[0] // 24), int(hi[0] // 24) + 1):
                for y in range(int(lo[1] // 24), int(hi[1] // 24) + 1):
                    for z in range(int(lo[2] // 24), int(hi[2] // 24) + 1):
                        buckets.setdefault((x, y, z), []).append(k)
        pos, nor, uv, col, idx = [], [], [], [], []
        for i, (pts, uvs, n, tint, owner) in enumerate(self.faces):
            if self.hidden(i, buckets):
                continue
            bent = n + np.array([0.0, NORMAL_UP, 0.0])
            bent /= max(np.linalg.norm(bent), 1e-6)
            light = 0.86 + 0.24 * max(float(np.dot(n, KEY)), 0.0)
            base = len(pos)
            for p, t in zip(pts, uvs):
                p = np.array([p[0], max(p[1], 0.0), p[2]]) - self.origin * np.array([1, 0, 1])
                w = p + self.origin * np.array([1, 0, 1])
                damp = 1.0 - 0.22 * max(0.0, 1.0 - w[1] / 22.0)
                streak = 0.92 + 0.08 * math.sin(w[0] * 0.23 + 2.1 * math.sin(w[0] * 0.071 + w[2] * 0.11)) + 0.04 * math.sin(w[1] * 0.11 + w[0] * 0.05)
                c = np.clip(tint * light * damp * min(streak, 1.0), 0, 1)
                if owner >= 0 and w[1] < 14:
                    c = c * np.array([0.98, 1.0, 0.94])
                pos.append(p)
                nor.append(bent)
                uv.append(t)
                col.append((*c, 1.0))
            idx += [base + q for k in range(1, len(pts) - 1) for q in (0, k, k + 1)]
        pos = np.array(pos, np.float32)
        assert len(pos) < 65535, f"{len(pos)} vertices"
        blobs = [pos.tobytes(), np.array(nor, np.float32).tobytes(), np.array(uv, np.float32).tobytes(),
                 (np.array(col) * 255 + 0.5).astype(np.uint8).tobytes(), np.array(idx, np.uint16).tobytes(), self.A.jpeg]
        views, data = [], b""
        for k, blob in enumerate(blobs):
            view = {"buffer": 0, "byteOffset": len(data), "byteLength": len(blob)}
            if k < 5:
                view["target"] = 34963 if k == 4 else 34962
            views.append(view)
            data += blob + b"\0" * (-len(blob) % 4)
        n = len(pos)
        doc = {
            "asset": {"version": "2.0", "generator": "ruin_kit.py"},
            "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "COLOR_0": 3}, "indices": 4, "material": 0}]}],
            "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0.0, "roughnessFactor": 0.95}, "doubleSided": True}],
            "textures": [{"source": 0, "sampler": 0}], "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}],
            "images": [{"bufferView": 5, "mimeType": "image/jpeg"}],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": n, "type": "VEC3", "min": [float(v) for v in pos.min(0)], "max": [float(v) for v in pos.max(0)]},
                {"bufferView": 1, "componentType": 5126, "count": n, "type": "VEC3"},
                {"bufferView": 2, "componentType": 5126, "count": n, "type": "VEC2"},
                {"bufferView": 3, "componentType": 5121, "normalized": True, "count": n, "type": "VEC4"},
                {"bufferView": 4, "componentType": 5123, "count": len(idx), "type": "SCALAR"},
            ],
            "bufferViews": views, "buffers": [{"byteLength": len(data)}],
        }
        js = json.dumps(doc, separators=(",", ":")).encode()
        js += b" " * (-len(js) % 4)
        out = struct.pack("<III", 0x46546C67, 2, 28 + len(js) + len(data)) + struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(data), 0x004E4942) + data
        info = dict(height=round(float(pos.max(0)[1] - pos.min(0)[1]), 1), triangles=len(idx) // 3, bytes=len(out))
        return out, info


# ------------------------------------------------------------------ masonry


def profile(points):
    xs, hs = [p[0] for p in points], [p[1] for p in points]
    return lambda x: float(np.interp(x, xs, hs))


def wall(P, x0, x1, top, z0=-T / 2, z1=T / 2, hole=None, ragged=True, base=0.0, along=None, cap=False, course=None, length=None):
    """A stretch of wall from x0 to x1, its stones laid in courses up to the top line `top(x)`. `hole(y)` = (left, right)
    of an opening at height y, or None. `along` = a function (x, y, z) -> (x, y, z) that puts the wall elsewhere.
    Stones at the broken top are cut aslant (look A) or left out (look B)."""
    L = P.L
    put = along or (lambda x, y, z: (x, y, z))
    course, length = course or L.course, length or L.length

    def block(a, b, y0, ya, yb, za, zb, **kw):
        P.stone([put(*q) for q in ((a, y0, zb), (b, y0, zb), (b, y0, za), (a, y0, za), (a, ya, zb), (b, yb, zb), (b, yb, za), (a, ya, za))], **kw)

    y, k = base, 0
    top_max = max(top(x) for x in np.linspace(x0, x1, 80))
    while y < top_max - course * 0.35:
        hc = course * (1.0 if L.sharp else P.r(0.82, 1.22))
        x = x0
        first = length * (0.5 if k % 2 else 1.0) * P.r(0.8, 1.2)
        while x < x1 - 0.1:
            ln = first if x == x0 else length * P.r(0.7, 1.3)
            b = min(x1, x + ln)
            if x1 - b < length * 0.4:
                b = x1
            spans = [(x, b)]
            if hole is not None:
                h = hole(y + hc * 0.5)
                if h is not None:
                    spans = [s for s in ((x, min(b, h[0])), (max(x, h[1]), b)) if s[1] - s[0] > 2.0]
            for a, c in spans:
                mid = (a + c) / 2
                t = top(mid) + (P.r(-0.35, 0.35) * course if ragged else 0.0)
                if y + hc * 0.45 > t:
                    continue
                broken = ragged and y + hc * 1.5 > top(mid) and top(mid) < top_max - 1.0
                over = P.r(-0.5, 0.5) * (0.6 if L.sharp else 1.4)
                ya = yb = y + hc
                if broken and L.sharp:
                    slope = (top(a) - top(c)) / max(c - a, 1.0)
                    tip = max(-0.8, min(0.8, slope + P.r(-0.45, 0.45))) * hc * 0.5
                    cut = y + hc * P.r(0.6, 0.95)
                    ya, yb = min(y + hc, cut + tip), min(y + hc, cut - tip)
                    ya, yb = max(ya, y + 2.0), max(yb, y + 2.0)
                gap = 0.0 if L.sharp else 0.15
                jj = L.jitter * (1.8 if broken and not L.sharp else 1.0)
                block(a + gap, c - gap, y, ya, yb, z0 - over * 0.6, z1 + over * 0.6, jitter=jj, moss=L.moss if broken else 0.0)
                if cap and not broken and y + hc * 1.45 > t:
                    block(a, c, y + hc, y + hc + 3.0, y + hc + 3.0, z0 - 1.8, z1 + 1.8, moss=L.moss * 0.7)
            x = b
        y += hc
        k += 1


def arch_ring(P, cx, spring, radius, width, z0, z1, n=11, keep=None):
    for i in range(n):
        if keep is not None and not keep(i):
            continue
        a0, a1 = math.pi * i / n + 0.006, math.pi * (i + 1) / n - 0.006
        q = lambda r, a: (cx - r * math.cos(a), spring + r * math.sin(a))
        r0, r1 = radius, radius + width * (1.0 if P.L.sharp else P.r(0.88, 1.12))
        pts = [q(r0, a0), q(r0, a1), q(r1, a1), q(r1, a0)]
        P.stone([(pts[0][0], pts[0][1], z1), (pts[1][0], pts[1][1], z1), (pts[1][0], pts[1][1], z0), (pts[0][0], pts[0][1], z0),
                 (pts[3][0], pts[3][1], z1), (pts[2][0], pts[2][1], z1), (pts[2][0], pts[2][1], z0), (pts[3][0], pts[3][1], z0)], jitter=P.L.jitter * 0.4)


def polar(r, d, h):
    return (r * math.cos(math.radians(d)), h, r * math.sin(math.radians(d)))


def round_wall(P, r_in, r_out, top, hole=None, course=None, length=None):
    """A round wall: stones as wedges, course by course; `top(angle)` in degrees (0 = east, 90 = south)."""
    L = P.L
    course, length = course or L.course, length or L.length
    y, k = 0.0, 0
    top_max = max(top(a) for a in range(0, 360, 3))
    while y < top_max - course * 0.35:
        hc = course * (1.0 if L.sharp else P.r(0.82, 1.22))
        step = math.degrees(length * 1.05 / r_out)
        a = step / 2 if k % 2 else 0.0
        end = a + 360.0
        while a < end - 0.5:
            b = min(end, a + step * P.r(0.75, 1.25))
            if end - b < step * 0.4:
                b = end
            mid = ((a + b) / 2) % 360.0
            t = top(mid) + P.r(-0.35, 0.35) * course
            if y + hc * 0.45 <= t and not (hole is not None and hole(mid, y + hc * 0.5)):
                broken = y + hc * 1.5 > top(mid) and top(mid) < top_max - 1.0
                ro = r_out + P.r(-0.4, 0.4) * (1.0 if L.sharp else 2.0) + max(0.0, 14.0 - y) * 0.14
                ri = r_in + P.r(-0.5, 0.5)
                ya = yb = y + hc
                if broken and L.sharp:
                    tip = P.r(-0.35, 0.35) * hc
                    cut = y + hc * P.r(0.6, 0.95)
                    ya, yb = min(y + hc, cut + tip), min(y + hc, cut - tip)
                c = [polar(ro, b, y), polar(ro, a, y), polar(ri, a, y), polar(ri, b, y), polar(ro, b, yb), polar(ro, a, ya), polar(ri, a, ya), polar(ri, b, yb)]
                # front left is the angle b: seen from outside it lies to the left
                P.stone(c, back=False, moss=L.moss if broken else 0.0)
            a = b
        y += hc
        k += 1


def fallen(P, x0, x1, z0, z1, n, size=(10.0, 7.0, 8.0)):
    for _ in range(n):
        s = np.array(size) * P.r(0.75, 1.2)
        P.block((P.r(x0, x1), s[1] * 0.42, P.r(z0, z1)), s, yaw=P.r(0, 180), pitch=P.r(-20.0, 20.0), roll=P.r(-15.0, 15.0), moss=P.L.moss * 0.5)


# ------------------------------------------------------------------ the pieces


def p_wall(P):
    wall(P, -32, 32, profile([(-32, WHOLE), (32, WHOLE)]), ragged=False, cap=True)
    for x, h in ((-26.0, 12.0), (-6.0, 8.0), (20.0, 13.0)):
        wall(P, x - 6, x + 6, profile([(x - 6, WHOLE + 3 + h), (x + 6, WHOLE + 3 + h * 0.7)]), base=WHOLE + 3, z0=-T / 2, z1=-T / 2 + 10)
    P.ivy((-30, 0, T / 2 + 1), (1, 0, 0), (0, 0, 1), 26, 58, 0.9)
    P.growth(-30, 30, T / 2 + 2, T / 2 + 5, 7)
    P.scree(-28, 28, T / 2 + 2, T / 2 + 6, 4, (1.5, 3.0))


def p_wall_overgrown(P):
    p_wall(P)
    P.ivy((-10, 0, T / 2 + 1.5), (1, 0, 0), (0, 0, 1), 40, 84, 1.0)
    P.ivy((30, 0, -T / 2 - 1.5), (-1, 0, 0), (0, 0, -1), 36, 66, 0.9)
    P.ivy((32.8, 0, T / 2 - 2), (0, 0, -1), (1, 0, 0), 18, 70, 0.9)
    P.growth(-30, 30, -T / 2 - 6, -T / 2 - 2, 5)


def p_wall_broken(P):
    wall(P, -32, 32, profile([(-32, WHOLE), (-18, WHOLE - 3), (-12, 62), (-3, 58), (3, 36), (12, 45), (20, 30), (32, 34)]))
    P.ivy((-30, 0, T / 2 + 1), (1, 0, 0), (0, 0, 1), 20, 52, 0.8)
    fallen(P, 0, 30, T / 2 + 5, T / 2 + 14, 5)
    P.scree(-10, 30, T / 2 + 2, T / 2 + 15, 14)
    P.scree(-26, 30, -T / 2 - 12, -T / 2 - 2, 8)
    P.growth(-30, 30, T / 2 + 2, T / 2 + 12, 9)


def p_wall_low(P):
    wall(P, -32, 32, profile([(-32, 22), (-22, 26), (-12, 10), (-2, 9), (6, 19), (16, 17), (24, 8), (32, 12)]))
    fallen(P, -20, 24, T / 2 + 3, T / 2 + 9, 3, (9.0, 6.0, 7.0))
    P.scree(-28, 28, -T / 2 - 6, T / 2 + 9, 14, (1.5, 3.5))
    P.growth(-30, 30, -T / 2 - 4, T / 2 + 8, 12)


def p_wall_low_overgrown(P):
    p_wall_low(P)
    P.ivy((-31, 0, T / 2 + 1.5), (1, 0, 0), (0, 0, 1), 58, 24, 1.3)
    P.ivy((31, 0, -T / 2 - 1.5), (-1, 0, 0), (0, 0, -1), 58, 20, 1.0)
    P.growth(-30, 30, -T / 2 - 6, T / 2 + 9, 8)


def p_wall_end(P):
    wall(P, -32, 30, profile([(-32, WHOLE), (-22, WHOLE - 6), (-14, 56), (-6, 52), (2, 34), (10, 27), (18, 17), (26, 8), (32, 6)]))
    fallen(P, 6, 28, -T / 2 - 4, T / 2 + 10, 7)
    P.scree(2, 32, -T / 2 - 6, T / 2 + 12, 16)
    P.ivy((-30, 0, T / 2 + 1), (1, 0, 0), (0, 0, 1), 24, 48, 0.8)
    P.growth(0, 30, -T / 2 - 8, T / 2 + 12, 10)


def p_corner_north(P):
    wall(P, -32, 32, profile([(-32, WHOLE + 8), (-14, WHOLE + 8), (-4, WHOLE - 6), (10, 66), (20, 50), (32, 46)]))
    P.ivy((-12, 0, T / 2 + 1), (1, 0, 0), (0, 0, 1), 34, 52, 0.8)
    P.scree(-14, 28, T / 2 + 2, T / 2 + 12, 8)
    P.growth(-14, 28, T / 2 + 2, T / 2 + 10, 8)


def p_corner_west(P):
    # the arm that goes south from the corner; it reaches 4 px past its footprint to meet the north run's face
    wall(P, -36, 32, profile([(-36, WHOLE + 4), (-18, 64), (-2, 52), (16, 30), (32, 26)]), along=lambda x, y, z: (z, y, x))
    P.ivy((T / 2 + 1, 0, -28), (0, 0, 1), (1, 0, 0), 24, 36, 0.8)
    fallen(P, T / 2 + 4, T / 2 + 14, -20, 20, 3)
    P.scree(T / 2 + 2, T / 2 + 14, -26, 28, 7)
    P.growth(T / 2 + 2, T / 2 + 10, -26, 28, 6)


def p_window(P):
    half, sill, spring = 11.0, 30.0, 54.0

    def hole(y):
        if y < sill or y > spring + half + 4.0:
            return None
        w = half if y <= spring else math.sqrt(max((half + 4.0) ** 2 - (y - spring) ** 2, 0.0))
        return (-w, w)
    wall(P, -32, 32, profile([(-32, 58), (-24, WHOLE - 6), (-10, WHOLE + 4), (10, WHOLE + 2), (20, 66), (32, 62)]), hole=hole)
    arch_ring(P, 0.0, spring, half, 6.0, -T / 2 - 1.5, T / 2 + 1.5, n=7)
    for sx in (-1, 1):
        for y0 in (sill, sill + 12.0):
            P.box(min(sx * half, sx * (half + 5)), max(sx * half, sx * (half + 5)), y0, y0 + 12.0, -T / 2 - 1.2, T / 2 + 1.2)
    P.box(-half - 7, half + 7, sill - 5, sill, -T / 2 - 3, T / 2 + 3)
    P.ivy((6, 0, T / 2 + 1.5), (1, 0, 0), (0, 0, 1), 24, 66, 0.9)
    P.scree(-28, 28, T / 2 + 2, T / 2 + 10, 7)
    P.growth(-30, 30, T / 2 + 2, T / 2 + 8, 7)


# The gate arch: 4 tiles, piers a tile wide, the way 2 tiles wide. It is three props: the piers (solid) and the ring
# with the wall over the way (walked under). Built in the arch's coordinates; `origin` moves each to its footprint.
SPRING, R, BAND = 42.0, 32.0, 9.0
ARCH_TOP = profile([(-64, 62), (-52, 66), (-44, 92), (-20, 90), (-8, 86), (6, 88), (22, 84), (34, 72), (46, 56), (64, 48)])


def arch_hole(y):
    if y <= SPRING:
        return (-R, R)
    if y > SPRING + R + 8.0:
        return None
    w = math.sqrt(max((R + 8.0) ** 2 - (y - SPRING) ** 2, 0.0))
    return (-w, w)


def arch_pier(P, side):
    P.origin = np.array([48.0 * side, 0, 0])
    a, b = sorted((side * R, side * 64.0))
    wall(P, a, b, ARCH_TOP, hole=arch_hole, z0=-14, z1=14, length=min(P.L.length, 16.0))
    P.box(min(side * (R - 2.5), side * (R + 12)), max(side * (R - 2.5), side * (R + 12)), SPRING - 5, SPRING, -15.5, 15.5)
    P.ivy((side * 63 - (0 if side < 0 else 18), 0, 15), (1, 0, 0), (0, 0, 1), 18, 60 if side < 0 else 34, 1.0)
    x0, x1 = sorted((side * 38, side * 62))
    P.scree(x0, x1, 16, 20, 6)
    P.growth(x0, x1, 15, 19, 6)


def p_arch_west(P):
    arch_pier(P, -1)


def p_arch_east(P):
    arch_pier(P, 1)


def p_arch_top(P):
    wall(P, -32, 32, ARCH_TOP, hole=arch_hole, z0=-14, z1=14)
    arch_ring(P, 0.0, SPRING, R, BAND, -15.5, 15.5, n=13)


def p_fallen_west(P):
    P.origin = np.array([-48.0, 0, 0])
    wall(P, -64, -R, profile([(-64, 34), (-52, 56), (-44, 62), (-36, 50), (-32, 46)]), z0=-14, z1=14, length=min(P.L.length, 16.0))
    arch_ring(P, 0.0, SPRING, R, BAND, -15.5, 15.5, n=13, keep=lambda i: i < 2)
    P.box(-R - 12, -R + 2.5, SPRING - 5, SPRING, -15.5, 15.5)
    P.ivy((-63, 0, 14.5), (1, 0, 0), (0, 0, 1), 28, 44, 1.0)
    P.scree(-62, -36, 16, 20, 5)
    P.growth(-62, -36, 15, 19, 6)


def p_fallen_east(P):
    P.origin = np.array([48.0, 0, 0])
    wall(P, R, 64, profile([(32, 22), (40, 34), (50, 26), (64, 14)]), z0=-14, z1=14, length=min(P.L.length, 16.0))
    P.scree(34, 62, 15, 20, 7)
    fallen(P, 40, 60, 19, 24, 2)
    P.growth(34, 62, 15, 20, 6)


def p_fallen_stones(P):
    # the ring came down forward and lies flat in the way, still an arch in outline
    for i in range(2, 13):
        a = math.pi * (i + 0.5) / 13
        x, z = -(R + 5.0) * math.cos(a), -14.0 + 34.0 * math.sin(a)
        slip = P.r(0.5, 4.0) * (1.0 if i > 7 else 0.4)
        P.block((x * 0.9 + P.r(-slip, slip), 4.0 + P.r(-0.5, 0.8), z + P.r(-slip, slip)), (8.6, 8.0, 13.0), yaw=90.0 - math.degrees(a) + P.r(-9, 9) * slip / 2,
                pitch=P.r(-9, 9), roll=P.r(-9, 9), moss=P.L.moss * 0.4)
    fallen(P, -20, 22, -14, 6, 6, (10.0, 7.0, 9.0))
    P.scree(-30, 30, -16, 22, 18, (1.5, 3.5))
    P.growth(-30, 30, -16, 24, 10)


# The doorway: 3 tiles, jambs a tile wide, the way a tile wide; three props like the arch.
DOOR_TOP = profile([(-48, 58), (-36, 72), (-20, 84), (0, 80), (16, 76), (30, 62), (48, 46)])
DOOR = 56.0


def door_jamb(P, side):
    P.origin = np.array([32.0 * side, 0, 0])
    a, b = sorted((side * 16.0, side * 48.0))
    wall(P, a, b, DOOR_TOP, length=min(P.L.length, 16.0))
    for k in range(4):
        y = k * DOOR / 4
        P.box(min(side * 16, side * 23), max(side * 16, side * 23), y, y + DOOR / 4, -T / 2 - 1.5, T / 2 + 1.5)
    x0, x1 = sorted((side * 22, side * 46))
    P.scree(x0, x1, T / 2 + 2, T / 2 + 7, 4, (1.5, 3.0))
    P.growth(x0, x1, T / 2 + 2, T / 2 + 6, 4)
    if side < 0:
        P.ivy((-46, 0, T / 2 + 1), (1, 0, 0), (0, 0, 1), 20, 50, 0.9)


def p_door_west(P):
    door_jamb(P, -1)


def p_door_east(P):
    door_jamb(P, 1)


def p_door_top(P):
    P.box(-21, 21, DOOR, DOOR + 8, -T / 2 - 2, T / 2 + 2, moss=P.L.moss * 0.5)
    wall(P, -16, 16, DOOR_TOP, base=DOOR + 8, length=14.0)


def p_chimney(P):
    def hole(y):
        if y > 30.0:
            return None
        w = 15.0 if y <= 19.0 else math.sqrt(max(15.0 ** 2 - ((y - 19.0) * 1.25) ** 2, 0.0))
        return (-w, w)
    top = profile([(-32, 30), (-20, 52), (-14, 60), (14, 60), (22, 44), (32, 24)])
    wall(P, -32, 32, top, z0=0.0, z1=12.0, hole=hole)
    wall(P, -32, 32, top, z0=-12.0, z1=0.0)
    for sx in (-1, 1):
        P.box(min(sx * 15, sx * 22), max(sx * 15, sx * 22), 0, 30, 9, 15)
    P.box(-24, 24, 30, 37, 8, 17)
    wall(P, -13, 13, profile([(-13, 128), (-4, 122), (2, 108), (13, 114)]), z0=-12.0, z1=8.0, base=59.0, length=12.0)
    P.box(-13, 13, 0, 2.5, 6, 18, tint=np.array([0.3, 0.28, 0.26]))
    P.scree(-28, 28, 16, 24, 7, (1.5, 3.5))
    P.growth(-30, 30, 14, 22, 5)


def tower_top(a):
    pts = [(0, 118), (35, 74), (65, 62), (95, 70), (120, 108), (150, 140), (180, 146), (215, 142), (235, 150), (262, 132), (285, 144), (320, 138), (360, 118)]
    return float(np.interp(a, [p[0] for p in pts], [p[1] for p in pts]))


def p_tower(P):
    def hole(a, y):
        d = lambda c: abs((a - c + 180) % 360 - 180)
        if y < 40 and d(78) < 15 - max(0.0, y - 26) * 0.6:
            return True                      # the doorway
        return any(d(c) < 6 and lo < y < lo + 22 for c, lo in ((135, 62), (45, 34), (190, 90), (105, 96), (270, 60)))
    L = P.L
    course, length = (11.0, 23.0) if L.sharp else (11.0, 19.0)
    round_wall(P, 40.0, 56.0, tower_top, hole, course=course, length=length)
    P.scree(-28, 28, -28, 28, 16, (5.0, 10.0))
    for a0 in (125, 150, 175):
        q = math.radians(a0)
        P.ivy((56.8 * math.cos(q), 0.0, 56.8 * math.sin(q)), (math.sin(q), 0, -math.cos(q)), (math.cos(q), 0, math.sin(q)), 16, 82, 0.6)
    fallen(P, 4, 50, 50, 62, 6)
    P.scree(-4, 56, 50, 64, 14)
    for a in range(0, 360, 26):
        q = math.radians(a)
        if not 55 < a < 100:
            P.tuft(59.0 * math.cos(q), 0.0, 59.0 * math.sin(q), P.r(0.7, 1.1) * P.L.tufts + 0.2)


def p_tower_stump(P):
    def top(a):
        pts = [(0, 44), (30, 24), (60, 10), (95, 8), (125, 26), (160, 52), (200, 62), (230, 46), (265, 58), (300, 38), (330, 52), (360, 44)]
        return float(np.interp(a, [p[0] for p in pts], [p[1] for p in pts]))
    round_wall(P, 40.0, 56.0, top, course=10.0, length=20.0 if P.L.sharp else 17.0)
    P.scree(-30, 30, -30, 34, 24, (3.0, 9.0))
    fallen(P, -10, 40, 36, 60, 8)
    P.scree(-20, 46, 44, 62, 14)
    P.growth(-36, 36, -36, 36, 16)
    for a in range(0, 360, 30):
        q = math.radians(a)
        P.tuft(59.0 * math.cos(q), 0.0, 59.0 * math.sin(q), 0.9)
    q = math.radians(155)
    P.ivy((56.8 * math.cos(q), 0.0, 56.8 * math.sin(q)), (math.sin(q), 0, -math.cos(q)), (math.cos(q), 0, math.sin(q)), 24, 40, 1.0)


def p_stair(P):
    # 4 tiles long, 1 wide: climbing from the west up to nothing at 72; the lower half stands on masonry, the upper on the
    # half of an arch whose other half is gone, so there is air under the end
    n, x0, x1, rise = 10, -62.0, 46.0, 72.0
    run, up = (x1 - x0) / n, rise / n
    cx, r, band = 40.0, 42.0, 10.0

    def hole(y):
        outer = r + band - 1.0
        if y >= outer:
            return None
        return (cx - math.sqrt(outer ** 2 - y ** 2), 200.0)
    wall(P, x0, 34.0, lambda x: max(0.0, up * math.floor((x - x0) / run) + 0.5), z0=-14, z1=13, hole=hole, ragged=False)
    arch_ring(P, cx, 0.0, r, band, -15, 15, n=15, keep=lambda i: i < 7)
    for i in range(n):
        a, b, h = x0 + i * run, x0 + (i + 1) * run, up * (i + 1)
        if i == n - 1:
            P.stone([(a, h - up - 1, 16), (b + 4, h - up - 1, 16), (b - 2, h - up - 1, -16), (a, h - up - 1, -16),
                     (a, h, 16), (b + 6, h - 1, 16), (b - 1, h - 3, -16), (a, h, -16)], moss=P.L.moss * 0.6)
        else:
            P.box(a, b + 2.0, max(0.0, h - up - 1.0), h, -16, 16, jitter=P.L.jitter * 0.5, moss=P.L.moss * 0.4)
    fallen(P, 26, 56, -12, 12, 7, (10.0, 7.0, 10.0))
    P.scree(22, 60, -14, 16, 16)
    P.ivy((-40, 0, 14.5), (1, 0, 0), (0, 0, 1), 22, 22, 0.9)
    P.growth(-60, 0, 15, 18, 6)


def drum(P, a, b, radius, n=12, tint=None, lift=None):
    """A drum of a column from the middle of one end `a` to that of the other `b`."""
    a, b = np.array(a, float), np.array(b, float)
    axis = (b - a) / np.linalg.norm(b - a)
    e1 = np.cross(axis, (0.0, 0.0, 1.0) if abs(axis[2]) < 0.9 else (1.0, 0.0, 0.0))
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(axis, e1)
    ends = []
    for p, inset in ((a, 0.0), (b, 0.0)):
        ends.append([p + (e1 * math.cos(2 * math.pi * i / n) + e2 * math.sin(2 * math.pi * i / n)) * radius for i in range(n)])
    if lift is not None:
        ends[1] = [p + axis * P.r(*lift) for p in ends[1]]
    tint = P.tint() if tint is None else tint
    col, row = P.rng.randint(8), P.rng.randint(6)
    owner = len(P.solids)
    P.solids.append([])
    centre = (a + b) / 2
    for i in range(n):
        j = (i + 1) % n
        u0, u1 = RIM + (1 - 2 * RIM) * (i % 4) / 4, RIM + (1 - 2 * RIM) * (i % 4 + 1) / 4
        P.face([ends[0][i], ends[0][j], ends[1][j], ends[1][i]], [P.A.cell(row, col, *q) for q in ((u0, 0.96), (u1, 0.96), (u1, 0.04), (u0, 0.04))], tint, owner, centre)
    for k, end in enumerate(ends):
        top = k == 1
        cell = 8 + P.rng.randint(4) if top and abs(axis[1]) > 0.7 else row
        P.face(end, [P.A.cell(cell, col, 0.5 + 0.4 * math.cos(2 * math.pi * i / n), 0.5 + 0.4 * math.sin(2 * math.pi * i / n)) for i in range(n)], tint, owner, centre)


def pillar(P, x, z, h, broken=False):
    P.box(x - 11, x + 11, 0, 6, z - 11, z + 11)
    P.box(x - 9.5, x + 9.5, 6, 9, z - 9.5, z + 9.5)
    y, step = 9.0, 13.0
    while y < h - 1:
        top = min(h, y + step)
        drum(P, (x, y + 0.2, z), (x, top - 0.2, z), 8.2, lift=(-5.0, 1.0) if broken and top >= h - 1 else None)
        y = top
    if not broken:
        P.box(x - 9.5, x + 9.5, h, h + 3, z - 9.5, z + 9.5)
        P.box(x - 12, x + 12, h + 3, h + 9, z - 12, z + 12, moss=P.L.moss * 0.6)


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


def p_pillar_fallen(P):
    pillar(P, -36, 0, 18, broken=True)
    x = -20.0
    for i, (dz, yaw) in enumerate(((0.0, 0.0), (1.5, 4.0), (-1.0, -3.0), (4.0, 16.0))):
        c, s = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
        drum(P, (x, 8.0, dz), (x + 13.5 * c, 8.0 - (i == 3) * 1.5, dz + 13.5 * s), 8.2)
        x += 15.0 + (i == 2) * 2.0
    P.block((44, 4.0, -9), (10.0, 8.0, 10.0), yaw=35, moss=P.L.moss * 0.5)
    P.scree(-30, 46, -11, 12, 10, (1.5, 3.0))
    P.growth(-44, 46, -11, 13, 10)


def heap(P, rx, rz, h, lumps, blocks):
    for _ in range(lumps):
        a, d = P.r(0, 6.283), math.sqrt(P.r())
        x, z = math.cos(a) * d * rx, math.sin(a) * d * rz
        s = P.r(3.0, 7.0) * (1.0 - 0.35 * d)
        P.boulder((x, max(s * 0.3, h * (1.0 - d * d) * P.r(0.5, 0.95)), z), s + (1.0 - d) * h * 0.18)
    for _ in range(blocks):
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
    heap(P, 45, 30, 28, 100, 20)


def p_blocks(P):
    for x, y, z, yaw, roll in ((-16, 4.5, 2, 8, 0), (-2, 4.5, -5, -26, 0), (-10, 12.5, -1, 34, 7), (16, 4.0, 7, 61, -5), (20, 5.5, -8, -12, 22)):
        P.block((x, y, z), (15.0, 9.0, 10.0), yaw=yaw, roll=roll, moss=P.L.moss * 0.4)
    P.scree(-26, 28, -12, 14, 9, (1.5, 3.0))
    P.growth(-26, 28, -10, 14, 8)


PIECES = ["wall", "wall_overgrown", "wall_broken", "wall_low", "wall_low_overgrown", "wall_end", "corner_north", "corner_west", "window",
          "arch_west", "arch_top", "arch_east", "fallen_west", "fallen_stones", "fallen_east", "door_west", "door_top", "door_east",
          "chimney", "tower", "tower_stump", "stair", "pillar", "pillar_broken", "pillar_fallen", "rubble_s", "rubble_m", "rubble_l", "blocks"]


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    library, out, only = sys.argv[1], sys.argv[2], sys.argv[3:]
    os.makedirs(out, exist_ok=True)
    grain = boulder_grain(library)
    path = os.path.join(out, "ruin_kit_report.json")
    report = json.load(open(path)) if only and os.path.exists(path) else {}
    for key, L in LOOKS.items():
        atlas = Atlas(L, grain)
        for name in PIECES:
            if only and name not in only:
                continue
            P = Piece(L, atlas, zlib.crc32(name.encode()) % 100000, over=name.endswith("overgrown"))
            globals()["p_" + name](P)
            data, info = P.glb()
            model = f"ruin_{name}_{key}_3d"
            with open(os.path.join(out, model + ".glb"), "wb") as f:
                f.write(data)
            report[model] = info
            print(f"[ruin] {model}: {info}")
    with open(path, "w") as f:
        json.dump(report, f, indent=1, sort_keys=True)


if __name__ == "__main__":
    main()
