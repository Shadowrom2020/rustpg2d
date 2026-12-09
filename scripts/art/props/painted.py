"""python3 scripts/art/props/painted.py OUT_DIR [PROP...]: 3D models of the props that stood as painted
pictures, made from those pictures (the same bytes each run; needs numpy and Pillow).

A model is put together from simple shapes measured on the prop's painted picture (`pictures/<prop>.png`
beside this script: the picture the example showed before, the frame of each state): a turned shape (`lathe`: barrels, pots,
lamp posts, ropes) whose radius at each height is read off the picture's outline, upright cylinders
and boxes, slabs (a flat outline with a thickness: tombstones, crosses, signs, candelabra) and cards
(crossed cut-out pictures: flowers, flames). Every shape is painted by projecting the picture onto
it from the isometric view the picture was painted from (seen from the south-east and 30 degrees
above, `render::iso`): from that view the model shows the picture's paint where the picture had
it, and the sides the picture can't show take the paint of the side it shows (mirrored across the
view). The picture's own light (painted from the upper left) is evened out across each row first,
so the scene's sun lights the model instead. What glows in the picture (a lamp's glass, a flame) is
marked as the model's emissive texture by `mark_glow.py` beside this script (the table GLOW).

Units: tiles (32 world pixels; the definitions give each model its height in world pixels). The
model stands on the ground at the origin, the middle of the prop's footprint, its front (the side
the picture showed) toward the south-east, as the picture faced the view.

Put them into the example and the starter library through the editor's agent server (`write_asset`
of the models, `upsert_def` of the model definitions and of the props with their `model` and their
states' models, `library_send` with `replace`), render the props' pictures from them and write the
starter history.
"""
import json
import math
import os
import struct
import sys
import zlib

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import mark_glow  # noqa: E402  (beside this script)

ROOT = os.path.normpath(os.path.join(HERE, "..", "..", ".."))
PICTURES = os.path.join(HERE, "pictures")
GENERATOR = "R(ust)PG scripts/art/props/painted.py"

COS30 = math.cos(math.radians(30))
R2 = math.sqrt(2.0)


# ------------------------------------------------------------------ the view


def project(p):
    """World pixels (x east, y up, z south) -> the picture's upright units (x right, y down), the
    origin at the feet: what `render::iso` does to a standing thing, divided by its sqrt(2)."""
    p = np.asarray(p, float)
    return np.stack([(p[..., 0] - p[..., 2]) / R2, (p[..., 0] + p[..., 2]) / (2 * R2) - COS30 * p[..., 1]], -1)


VIEW = np.array([1.0, 0.0, 1.0]) / R2  # toward the camera, on the ground


def mirrored(p):
    """The point seen in the view's place: a point on the back of a shape mirrored to its front."""
    p = np.asarray(p, float)
    d = p[..., 0] * VIEW[0] + p[..., 2] * VIEW[2]
    return p - 2 * np.minimum(d, 0)[..., None] * VIEW


# ------------------------------------------------------------------ pictures


class Picture:
    """A frame of a painted picture: RGBA, `scale` picture pixels per world pixel, and where the
    world's origin lies in it (`anchor`, picture pixels: set by `fit`)."""

    def __init__(self, name, frame=0, scale=None, frames=None):
        path = os.path.join(PICTURES, name + ".png")
        im = np.asarray(Image.open(path).convert("RGBA")).astype(np.float32) / 255.0
        n = frames or 1
        w = im.shape[1] // n
        self.rgba = im[:, frame * w:(frame + 1) * w].copy()
        self.scale = scale or 8
        self.mask = self.rgba[:, :, 3] > 0.5
        self.anchor = None

    def rows(self):
        ys = np.where(self.mask.any(1))[0]
        return ys.min(), ys.max()

    def span(self, row):
        """The opaque columns of a row (first, last) or None."""
        xs = np.where(self.mask[int(row)])[0]
        return (xs.min(), xs.max()) if len(xs) else None

    def half_width(self, row):
        s = self.span(row)
        return 0.0 if s is None else (s[1] - s[0] + 1) / 2.0 / self.scale

    def even_light(self, strength=0.7, rows=None):
        """Evens out the painted light across each row (a straight line fitted to its brightness
        from left to right), so a lit left side and a shaded right side become alike."""
        lo, hi = rows or self.rows()
        for y in range(lo, hi + 1):
            xs = np.where(self.mask[y])[0]
            if len(xs) < 4:
                continue
            c = self.rgba[y, xs, :3]
            lum = c @ np.array([0.3, 0.59, 0.11])
            t = (xs - xs.mean()) / max(1.0, xs.std())
            k = np.polyfit(t, lum, 1)
            want = k[1] / np.maximum(1e-3, k[1] + k[0] * t)
            f = 1.0 + strength * (np.clip(want, 0.6, 1.7) - 1.0)
            self.rgba[y, xs, :3] = np.clip(c * f[:, None], 0, 1)

    def texture(self, cutout=False):
        """The picture as a texture: the colours spread outward from the painted pixels, so a
        sample at an edge finds paint; opaque unless `cutout` (cards keep their outline)."""
        rgb = self.rgba[:, :, :3].copy()
        have = self.mask.copy()
        for _ in range(12):
            if have.all():
                break
            acc = np.zeros_like(rgb)
            cnt = np.zeros(have.shape)
            for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)):
                h = np.roll(np.roll(have, dy, 0), dx, 1)
                acc += np.roll(np.roll(rgb * have[..., None], dy, 0), dx, 1)
                cnt += h
            grow = (~have) & (cnt > 0)
            rgb[grow] = acc[grow] / cnt[grow][:, None]
            have = have | grow
        a = self.mask.astype(np.float32) if cutout else np.ones(self.mask.shape, np.float32)
        return np.concatenate([rgb, a[..., None]], -1)

    def uv(self, p):
        """Texture coordinates of world points: projected into the picture."""
        q = project(p) * self.scale + self.anchor
        h, w = self.mask.shape
        return np.stack([q[..., 0] / w, q[..., 1] / h], -1)


# ------------------------------------------------------------------ meshes


class Mesh:
    """Triangles with normals and texture coordinates, in world pixels; one texture."""

    def __init__(self):
        self.pos, self.nor, self.uvs, self.idx, self.cut = [], [], [], [], []

    def tri_list(self, pos, nor, uv, faces, cut=False):
        """Adds triangles, each turned so its front (counter-clockwise) faces its vertices'
        normals; `cut` ones take the picture's outline (cut out where it is clear)."""
        pos = np.asarray(pos, np.float64)
        nor = np.asarray(nor, np.float64)
        faces = np.asarray(faces, np.int64).reshape(-1, 3)
        a, b, c = pos[faces[:, 0]], pos[faces[:, 1]], pos[faces[:, 2]]
        flip = (np.cross(b - a, c - a) * (nor[faces[:, 0]] + nor[faces[:, 1]] + nor[faces[:, 2]])).sum(1) < 0
        faces[flip] = faces[flip][:, [0, 2, 1]]
        base = sum(len(p) for p in self.pos)
        self.pos.append(pos.astype(np.float32))
        self.nor.append(nor.astype(np.float32))
        self.uvs.append(np.asarray(uv, np.float32))
        self.idx.append(faces + base)
        self.cut.append(np.full(len(pos), cut))

    def triangles(self):
        return sum(len(i) for i in self.idx)

    def bounds(self):
        p = np.concatenate(self.pos)
        return p.min(0), p.max(0)

    def stand(self):
        """Moves the model onto the ground at the origin: its lowest point at height 0, its
        footprint's middle at the origin (only for shapes whose paint doesn't follow the anchor:
        slabs and cards)."""
        lo, hi = self.bounds()
        shift = np.array([-(lo[0] + hi[0]) / 2, -lo[1], -(lo[2] + hi[2]) / 2], np.float32)
        self.pos = [p + shift for p in self.pos]


def painted(pic, pts, normals, faces, mesh, back=True):
    """Adds faces whose vertices take the picture's paint (the back ones mirrored to the front)."""
    pts = np.asarray(pts, float)
    normals = np.asarray(normals, float)
    look = pts
    if back:
        away = (normals[:, 0] * VIEW[0] + normals[:, 2] * VIEW[2]) < -1e-6
        look = np.where(away[:, None], mirrored(pts), pts)
    mesh.tri_list(pts, normals, pic.uv(look), faces)


def ring_mesh(pic, mesh, rings, segments=20, top=True, axis="y", centre=(0.0, 0.0, 0.0)):
    """A turned shape: `rings` = [(along, radius)] from bottom to top along `axis` ("y" upright,
    "x" lying east-west), closed by a cap at the top end (and at both ends lying)."""
    c = np.asarray(centre, float)
    ang = np.linspace(0, 2 * math.pi, segments + 1)
    pts, nor, faces = [], [], []

    def place(a, r, th):
        if axis == "y":
            return c + np.array([r * math.cos(th), a, r * math.sin(th)])
        return c + np.array([a, r * math.sin(th), r * math.cos(th)])

    def radial(th):
        if axis == "y":
            return np.array([math.cos(th), 0.0, math.sin(th)])
        return np.array([0.0, math.sin(th), math.cos(th)])

    n = len(rings)
    for k, (a, r) in enumerate(rings):
        # The normal leans with the slope between the neighbouring rings.
        a0, r0 = rings[max(0, k - 1)]
        a1, r1 = rings[min(n - 1, k + 1)]
        slope = (r0 - r1) / max(1e-6, a1 - a0)
        for th in ang:
            v = radial(th) + (np.array([0, slope, 0]) if axis == "y" else np.array([slope, 0, 0]))
            pts.append(place(a, r, th))
            nor.append(v / np.linalg.norm(v))
    m = segments + 1
    for k in range(n - 1):
        for s in range(segments):
            i0, i1, j0, j1 = k * m + s, k * m + s + 1, (k + 1) * m + s, (k + 1) * m + s + 1
            faces += [(i0, j0, i1), (i1, j0, j1)]
    if axis == "y":
        # Painted all round from the band the picture shows well: the sides it shows edge-on
        # (more than 60 degrees from the view) and the back take the paint folded back from there.
        pts = np.asarray(pts)
        q = pts - c
        rel = (np.degrees(np.arctan2(q[:, 2], q[:, 0])) - 45.0 + 180.0) % 360.0 - 180.0
        rel = np.where(np.abs(rel) > 60.0, np.sign(rel) * (120.0 - np.abs(rel)), rel)
        r = np.hypot(q[:, 0], q[:, 2])
        th = np.radians(rel + 45.0)
        look = c + np.stack([r * np.cos(th), q[:, 1], r * np.sin(th)], -1)
        mesh.tri_list(pts, nor, pic.uv(look), faces)
    else:
        painted(pic, pts, nor, faces, mesh)
    ends = [(-1, 1)] if top else []
    if axis == "x":
        ends = [(0, -1), (-1, 1)]
    for k, sign in ends:
        a, r = rings[k]
        if r <= 1e-3:
            continue
        cap = [place(a, 0, 0)] + [place(a, r, th) for th in ang]
        up = np.array([0, sign, 0]) if axis == "y" else np.array([sign, 0, 0])
        f = [(0, i + 2, i + 1) for i in range(segments)]
        painted(pic, cap, [up] * len(cap), f, mesh, back=False)


def box_mesh(pic, mesh, lo, hi, turn=0.0):
    """A box from corner `lo` to `hi` (world pixels), turned `turn` degrees about the up axis."""
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    t = math.radians(turn)
    rot = np.array([[math.cos(t), 0, math.sin(t)], [0, 1, 0], [-math.sin(t), 0, math.cos(t)]])
    corners = np.array([[x, y, z] for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])])
    quads = [((0, 1, 3, 2), (-1, 0, 0)), ((4, 6, 7, 5), (1, 0, 0)), ((0, 4, 5, 1), (0, -1, 0)), ((2, 3, 7, 6), (0, 1, 0)), ((0, 2, 6, 4), (0, 0, -1)), ((1, 5, 7, 3), (0, 0, 1))]
    for q, n in quads:
        if n[1] < 0:
            continue  # (Its bottom stands on the ground.)
        p = corners[list(q)] @ rot.T
        nn = np.asarray(n, float) @ rot.T
        painted(pic, p, [nn] * 4, [(0, 1, 2), (0, 2, 3)], mesh)


def slab_mesh(pic, mesh, thickness, cell=1.0, rows=None, cols=None, turn=45.0):
    """A flat outline with a thickness: the picture's outline (in rows `rows`, columns `cols`)
    as an upright plate facing the view (`turn` 45: toward the south-east), its faces the
    outline's cells (runs of them along each row; both faces show the picture as the view sees
    the front), walls along its edges. `cell` world pixels a step of the outline. The anchor must
    be set (`slab_anchor`)."""
    s = pic.scale
    lo, hi = rows or pic.rows()
    c0, c1 = cols or (0, pic.mask.shape[1] - 1)
    step = max(1, int(round(cell * s)))
    h, w = pic.mask.shape
    gy = np.arange(lo, hi + 1, step)
    gx = np.arange(c0, c1 + 1, step)
    grid = np.array([[pic.mask[y:y + step, x:x + step].mean() > 0.5 for x in gx] for y in gy])
    t = math.radians(turn)
    across = np.array([math.cos(t), 0, -math.sin(t)])  # the plate's width: right on the picture
    normal = np.array([math.sin(t), 0, math.cos(t)])  # out of its face, toward the view
    ax, ay = pic.anchor
    half = thickness / 2.0
    pa, pn = project(across), project(normal)

    def world(px, py, d):
        """Picture pixel (px, py) of the front face (half the thickness toward the view), moved
        to depth d: the plate's width read off the picture's x, its height off the rest."""
        u = ((px - ax) / s - half * pn[0]) / pa[0]
        y = (ay + s * (u * pa[1] + half * pn[1]) - py) / (COS30 * s)
        return u * across + np.array([0.0, y, 0.0]) + d * normal

    gh, gw = grid.shape
    for j in range(gh):
        i = 0
        while i < gw:
            if not grid[j, i]:
                i += 1
                continue
            k = i
            while k < gw and grid[j, k]:
                k += 1
            a, b, top, bot = gx[i], gx[k - 1] + step, gy[j], gy[j] + step
            uv = np.array([[a, bot], [b, bot], [b, top], [a, top]], float) / np.array([w, h])
            for d, n in ((half, normal), (-half, -normal)):
                q = [world(a, bot, d), world(b, bot, d), world(b, top, d), world(a, top, d)]
                mesh.tri_list(q, [n] * 4, uv, [(0, 1, 2), (0, 2, 3)])
            i = k
    # The walls along the outline, runs of cells merged.
    filled = np.pad(grid, 1)
    for direction in ("up", "down", "left", "right"):
        dy, dx = {"up": (-1, 0), "down": (1, 0), "left": (0, -1), "right": (0, 1)}[direction]
        edge = filled[1:-1, 1:-1] & ~filled[1 + dy:gh + 1 + dy, 1 + dx:gw + 1 + dx]
        if direction in ("up", "down"):
            for j in range(gh):
                i = 0
                while i < gw:
                    if not edge[j, i]:
                        i += 1
                        continue
                    k = i
                    while k < gw and edge[j, k]:
                        k += 1
                    py = gy[j] + (0 if direction == "up" else step)
                    a, b = gx[i], gx[k - 1] + step
                    nrm = np.array([0, 1.0 if direction == "up" else -1.0, 0])
                    pts = [world(a, py, half), world(b, py, half), world(b, py, -half), world(a, py, -half)]
                    uvy = (py + (step / 2 if direction == "up" else -step / 2)) / h
                    uv = [[a / w, uvy], [b / w, uvy], [b / w, uvy], [a / w, uvy]]
                    f = [(0, 2, 1), (0, 3, 2)] if direction == "up" else [(0, 1, 2), (0, 2, 3)]
                    mesh.tri_list(pts, [nrm] * 4, uv, f)
                    i = k
        else:
            for i in range(gw):
                j = 0
                while j < gh:
                    if not edge[j, i]:
                        j += 1
                        continue
                    k = j
                    while k < gh and edge[k, i]:
                        k += 1
                    px = gx[i] + (0 if direction == "left" else step)
                    a, b = gy[j], gy[k - 1] + step
                    nrm = across * (-1.0 if direction == "left" else 1.0)
                    pts = [world(px, a, half), world(px, b, half), world(px, b, -half), world(px, a, -half)]
                    uvx = (px + (step / 2 if direction == "left" else -step / 2)) / w
                    uv = [[uvx, a / h], [uvx, b / h], [uvx, b / h], [uvx, a / h]]
                    f = [(0, 1, 2), (0, 2, 3)] if direction == "left" else [(0, 2, 1), (0, 3, 2)]
                    mesh.tri_list(pts, [nrm] * 4, uv, f)
                    j = k


def slab_anchor(pic, thickness, rows=None, cols=None, turn=45.0):
    """The anchor for a slab standing on the ground: the lowest painted row of its part is the
    front edge of its foot, its middle across is the middle of its foot."""
    s = pic.scale
    lo, hi = rows or pic.rows()
    c0, c1 = cols or (0, pic.mask.shape[1] - 1)
    m = pic.mask[lo:hi + 1, c0:c1 + 1]
    ys = np.where(m.any(1))[0]
    last = ys.max()
    foot = np.where(m[max(0, last - 3):last + 1].any(0))[0] + c0
    t = math.radians(turn)
    pn = project(np.array([math.sin(t), 0, math.cos(t)]))
    pic.anchor = np.array([(foot.min() + foot.max() + 1) / 2, lo + last + 1 - thickness / 2 * pn[1] * s])


def card_mesh(pic, mesh, box, crossed=True):
    """Cut-out pictures standing upright: the picture's rectangle `box` (x0, y0, x1, y1 in picture
    pixels) as a card facing the view at its place, and a second one across it."""
    x0, y0, x1, y1 = box
    s = pic.scale
    ax, ay = pic.anchor
    h, w = pic.mask.shape
    uv = np.array([[x0, y1], [x1, y1], [x1, y0], [x0, y0]], float) / np.array([w, h])
    for turn in ((45.0, -45.0) if crossed else (45.0,)):
        t = math.radians(turn)
        across = np.array([math.cos(t), 0, -math.sin(t)])
        n = np.array([math.sin(t), 0, math.cos(t)])
        mid = ((x0 + x1) / 2 - ax) / s
        centre = mid * np.array([math.cos(math.radians(45)), 0, -math.sin(math.radians(45))])

        def at(px, py):
            return centre + ((px - (x0 + x1) / 2) / s) * across + np.array([0, (ay - py) / (COS30 * s), 0])

        q = [at(x0, y1), at(x1, y1), at(x1, y0), at(x0, y0)]
        mesh.tri_list(q, [n] * 4, uv, [(0, 1, 2), (0, 2, 3)], cut=True)
        mesh.tri_list(q, [-n] * 4, uv, [(0, 2, 1), (0, 3, 2)], cut=True)


def lathe_rings(pic, top=None, bottom=None, step=1.0, keep=0.25):
    """The radius at each height of a turned shape read off the picture's outline between rows
    `top` and `bottom` (its whole height by default): returns the rings (height, radius) in world
    pixels and sets the picture's anchor (the base's middle). Rings that a straight line between
    their neighbours would give within `keep` pixels are left out."""
    s = pic.scale
    lo, hi = pic.rows()
    top = lo if top is None else top
    bottom = hi if bottom is None else bottom
    # The base: its front point is the outline's lowest; its middle lies half its radius higher.
    r0 = pic.half_width(bottom)
    for _ in range(4):
        r0 = max(pic.half_width(bottom - int(round(0.5 * r0 * s)) - k) for k in range(3))
    base = bottom - 0.5 * r0 * s
    cols = [pic.span(y) for y in range(int(base) - 2, int(base) + 1)]
    cx = np.mean([(c[0] + c[1] + 1) / 2 for c in cols if c])
    pic.anchor = np.array([cx, base])
    # The top: the outline's highest row is the back of the top's circle.
    rt = pic.half_width(top + 1)
    for _ in range(4):
        rt = pic.half_width(top + int(round(0.5 * rt * s)))
    top_row = top + 0.5 * rt * s
    rings = []
    y = base
    while y >= top_row - 1e-6:
        rings.append(((base - y) / (COS30 * s), pic.half_width(round(y))))
        y -= step * s
    rings.append(((base - top_row) / (COS30 * s), rt))
    rings[0] = (0.0, rings[0][1])
    # Simplified: rings a straight line would give are left out.
    out = [rings[0]]
    for k in range(1, len(rings) - 1):
        a, b = out[-1], rings[k + 1]
        f = (rings[k][0] - a[0]) / max(1e-6, b[0] - a[0])
        if abs(a[1] + f * (b[1] - a[1]) - rings[k][1]) > keep:
            out.append(rings[k])
    out.append(rings[-1])
    return out


def fit_anchor(pic, mesh):
    """Puts the picture's anchor so the model's projected outline sits where the picture's does:
    its lowest point on the outline's lowest row, centred across."""
    lo, hi = pic.rows()
    p = project(np.concatenate(mesh.pos))
    cols = np.where(pic.mask.any(0))[0]
    pic.anchor = np.array([(cols.min() + cols.max() + 1) / 2 - (p[:, 0].min() + p[:, 0].max()) / 2 * pic.scale, hi + 1 - p[:, 1].max() * pic.scale])


# ------------------------------------------------------------------ writing


def png(rgba):
    a = (np.clip(rgba, 0, 1) * 255 + 0.5).astype(np.uint8)
    h, w = a.shape[:2]
    raw = b"".join(b"\x00" + a[y].tobytes() for y in range(h))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def write_glb(path, mesh, pic):
    """Writes the model with the picture as its texture: the opaque picture above, the cut-out
    one below when a part is cut out (the texture coordinates follow)."""
    pos = np.concatenate(mesh.pos) / 32.0
    nor = np.concatenate(mesh.nor)
    nor = nor / np.maximum(1e-9, np.linalg.norm(nor, axis=1))[:, None]
    uv = np.concatenate(mesh.uvs).astype(np.float64)
    cut = np.concatenate(mesh.cut)
    texture = pic.texture()
    if cut.any():
        texture = np.concatenate([texture, pic.texture(cutout=True)], 0)
        uv[:, 1] = np.where(cut, 0.5 + uv[:, 1] / 2, uv[:, 1] / 2)
    idx = np.concatenate(mesh.idx).reshape(-1)
    if len(pos) > 65535:
        raise SystemExit(f"{path}: {len(pos)} vertices, more than the engine draws in one piece")
    img = png(texture)
    blob = bytearray()
    views, accs = [], []

    def add(data, kind, comp, count, target=None, minmax=False):
        while len(blob) % 4:
            blob.append(0)
        off = len(blob)
        blob.extend(data)
        v = {"buffer": 0, "byteOffset": off, "byteLength": len(data)}
        if target:
            v["target"] = target
        views.append(v)
        if kind is None:
            return len(views) - 1
        a = {"bufferView": len(views) - 1, "componentType": comp, "count": count, "type": kind}
        if minmax:
            a["min"] = [float(x) for x in pos.min(0)]
            a["max"] = [float(x) for x in pos.max(0)]
        accs.append(a)
        return len(accs) - 1

    ap = add(pos.astype(np.float32).tobytes(), "VEC3", 5126, len(pos), 34962, True)
    an = add(nor.astype(np.float32).tobytes(), "VEC3", 5126, len(nor), 34962)
    at = add(uv.astype(np.float32).tobytes(), "VEC2", 5126, len(uv), 34962)
    ai = add(idx.astype(np.uint16).tobytes(), "SCALAR", 5123, len(idx), 34963)
    vi = add(img, None, None, 0)
    doc = {
        "asset": {"version": "2.0", "generator": GENERATOR},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "prop", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": ap, "NORMAL": an, "TEXCOORD_0": at}, "indices": ai, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0.0, "roughnessFactor": 1.0}, "alphaMode": "MASK", "alphaCutoff": 0.5, "doubleSided": False}],
        "textures": [{"source": 0, "sampler": 0}], "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"bufferView": vi, "mimeType": "image/png"}],
        "buffers": [{"byteLength": len(blob)}], "bufferViews": views, "accessors": accs,
    }
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    while len(blob) % 4:
        blob.append(0)
    out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(blob)) + struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)
    with open(path, "wb") as f:
        f.write(out)


# ------------------------------------------------------------------ the props


def turned(name, frame=0, frames=1, segments=20, even=0.7, scale=None, top=None, cards=None, crossed=True):
    """A turned shape the picture's outline gives (a barrel, a pot, a lamp post), from row `top`
    down (the whole outline by default); what stands above it (fish, flowers, flames: the rows
    `cards`, from the top of the picture) as cut-out cards through its middle."""
    pic = Picture(name, frame, scale=scale, frames=frames)
    pic.even_light(even)
    mesh = Mesh()
    ring_mesh(pic, mesh, lathe_rings(pic, top), segments)
    if cards:
        cols = np.where(pic.mask[cards[0]:cards[1]].any(0))[0]
        card_mesh(pic, mesh, (cols.min(), cards[0], cols.max() + 1, cards[1]), crossed)
    return pic, mesh


def raised(name, bowl, legs, frame=0, frames=1, segments=16, scale=None, cards=None):
    """A bowl on legs (a brazier): the bowl turned from the rows `bowl` (top, bottom) and lifted
    on legs, the legs (the rows from `legs` down) a slab `legs[1]` thick, flames above as a card."""
    pic = Picture(name, frame, scale=scale, frames=frames)
    pic.even_light(0.7)
    s = pic.scale
    rings = lathe_rings(pic, bowl[0], bowl[1])
    # The bowl's base stood on the ground: lift it by the legs' height (the feet's front row).
    last = pic.rows()[1]
    lift = (last + 1 - pic.anchor[1]) / (COS30 * s)
    pic.anchor = pic.anchor + np.array([0.0, lift * COS30 * s])
    mesh = Mesh()
    ring_mesh(pic, mesh, [(a + lift, r) for a, r in rings], segments)
    slab_mesh(pic, mesh, legs[1], rows=(legs[0], last))
    if cards:
        cols = np.where(pic.mask[cards[0]:cards[1]].any(0))[0]
        card_mesh(pic, mesh, (cols.min(), cards[0], cols.max() + 1, cards[1]), False)
    return pic, mesh


def flat(name, thickness, frame=0, frames=1, scale=None, turn=45.0, parts=None, even=0.5, back=None):
    """A flat thing standing upright (a sign, a door, a candelabrum): the picture's outline as a
    slab `thickness` world pixels thick, its face toward the view (`turn` 45) or along a world
    axis (0: its width running east, 90: running north); `parts` = [(rows, cols, thickness)]
    gives pieces of their own thickness instead (a lever's block and handle). `back`: its back
    this far south of the origin (a sign hung on a wall north of it) instead of centred."""
    pic = Picture(name, frame, scale=scale, frames=frames)
    pic.even_light(even)
    mesh = Mesh()
    pieces = parts or [(None, None, thickness)]
    slab_anchor(pic, max(p[2] for p in pieces), turn=turn)
    for rows, cols, thick in pieces:
        slab_mesh(pic, mesh, thick, rows=rows, cols=cols, turn=turn)
    mesh.stand()
    if back is not None:
        lo, _ = mesh.bounds()
        mesh.pos = [p + np.array([0.0, 0.0, back - lo[2]], np.float32) for p in mesh.pos]
    return pic, mesh


def lying(name, radius, length, stand, segments=20):
    """A barrel lying east-west on a stand (a keg): a bulging cylinder `radius` and `length`
    world pixels, its middle `stand` above the ground, on two cradles; the picture is fitted
    over the shape's outline."""
    pic = Picture(name)
    pic.even_light(0.5)
    h = radius + stand
    rings = [(-length / 2, radius * 0.86), (-length / 4, radius * 0.97), (0.0, radius), (length / 4, radius * 0.97), (length / 2, radius * 0.86)]

    def build():
        mesh = Mesh()
        ring_mesh(pic, mesh, rings, segments, axis="x", centre=(0.0, h, 0.0))
        for x in (-length * 0.3, length * 0.3):
            box_mesh(pic, mesh, (x - 1.5, 0, -radius * 0.8), (x + 1.5, stand + 2, radius * 0.8))
        return mesh

    pic.anchor = np.array([0.0, 0.0])
    fit_anchor(pic, build())
    return pic, build()


def made(out_dir, model_id, built):
    pic, mesh = built
    path = os.path.join(out_dir, model_id + ".glb")
    write_glb(path, mesh, pic)
    if model_id in GLOW:
        glowing, _, _, _ = mark_glow.mark(open(path, "rb").read(), **GLOW[model_id])
        with open(path, "wb") as f:
            f.write(glowing)
    lo, hi = mesh.bounds()
    return dict(model=model_id, triangles=mesh.triangles(), height=round(float(hi[1]), 1), width=round(float(hi[0] - lo[0]), 1), depth=round(float(hi[2] - lo[2]), 1))


# Each prop: [(state or "" for the first, model id, builder)].
PROPS = {
    "barrel": [("", "barrel_3d", lambda: turned("barrel"))],
    "fish_barrel": [("", "fish_barrel_3d", lambda: turned("fish_barrel", top=48, cards=(0, 96), crossed=False))],
    "pot": [("", "pot_3d", lambda: turned("pot", 0, 2)), ("broken", "pot_broken_3d", lambda: flat("pot", 8.0, 1, 2))],
    "flower_pot": [("", "flower_pot_3d", lambda: turned("flower_pot", top=88, cards=(0, 110)))],
    "keg": [("", "keg_3d", lambda: lying("keg", 10.0, 22.0, 4.0))],
    "street_lamp": [("", "street_lamp_3d", lambda: turned("street_lamp", 0, 2, segments=12, scale=2)), ("off", "street_lamp_off_3d", lambda: turned("street_lamp", 1, 2, segments=12, scale=2))],
    "candle_stand": [("", "candle_stand_3d", lambda: flat("candle_stand", 2.5, 0, 2, scale=2)), ("out", "candle_stand_out_3d", lambda: flat("candle_stand", 2.5, 1, 2, scale=2))],
    "brazier": [("", "brazier_3d", lambda: raised("brazier", (12, 40), (36, 10.0), 0, 2, scale=2, cards=(0, 20))), ("out", "brazier_out_3d", lambda: raised("brazier", (18, 40), (36, 10.0), 1, 2, scale=2))],
    "signpost": [("", "signpost_3d", lambda: flat("signpost", 3.0))],
    "sign_tavern": [("", "sign_tavern_3d", lambda: flat("sign_tavern", 2.5, turn=0.0, back=4.5))],
    "sign_bakery": [("", "sign_bakery_3d", lambda: flat("sign_bakery", 2.5, turn=0.0, back=4.5))],
    "sign_smithy": [("", "sign_smithy_3d", lambda: flat("sign_smithy", 2.5, turn=0.0, back=4.5))],
    "sign_apothecary": [("", "sign_apothecary_3d", lambda: flat("sign_apothecary", 2.5, turn=0.0, back=4.5))],
    "lever": [("", "lever_3d", lambda: flat("lever", 0, 0, 2, parts=[((0, 96), None, 3.0), ((80, 207), None, 14.0)])), ("on", "lever_on_3d", lambda: flat("lever", 0, 1, 2, parts=[((0, 96), None, 3.0), ((80, 207), None, 14.0)]))],
    "bell_rope": [("", "bell_rope_3d", lambda: turned("bell_rope", segments=10))],
    "climbing_rope": [("", "climbing_rope_3d", lambda: turned("climbing_rope", segments=8, scale=2))],
    "tombstone": [("", "tombstone_3d", lambda: flat("tombstone", 6.0))],
    "grave_cross": [("", "grave_cross_3d", lambda: flat("grave_cross", 3.0))],
    # (wooden_door, arched_door, dungeon_door and cave_entrance: maps lay them in the Flat layer as exit
    # markers, where since 0.40 their models lie on their backs.)
    "wooden_door": [("", "wooden_door_3d", lambda: flat("wooden_door", 4.0, scale=2, turn=0.0))],
    "blue_door": [("", "blue_door_3d", lambda: flat("blue_door", 6.0, scale=2, turn=90.0))],
    "arched_door": [("", "arched_door_3d", lambda: flat("arched_door", 6.0, scale=2, turn=90.0))],
    "dungeon_door": [("", "dungeon_door_3d", lambda: flat("dungeon_door", 6.0, scale=2, turn=90.0))],
    "cave_entrance": [("", "cave_entrance_3d", lambda: turned("cave_entrance", segments=16, scale=2, even=0.5))],
    "dungeon_torch": [("", "dungeon_torch_3d", lambda: flat("dungeon_torch", 4.0, scale=2))],
}

# The models whose painted glow (a lamp's glass, a flame) is marked as glTF's emissive, by `mark_glow.py`'s
# rules (warm: bright red-yellow texels); the states that are out or off don't glow.
GLOW = {
    "street_lamp_3d": {},
    "brazier_3d": {},
    "candle_stand_3d": {},
    "dungeon_torch_3d": {"min": 205},
}


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    out_dir = sys.argv[1]
    only = sys.argv[2:]
    os.makedirs(out_dir, exist_ok=True)
    report = {}
    for prop, models in PROPS.items():
        if only and prop not in only:
            continue
        report[prop] = [dict(state=st, **made(out_dir, mid, build())) for st, mid, build in models]
        print(prop, json.dumps(report[prop]))
    # What was made, for putting it into a project: each prop's models with their heights.
    path = os.path.join(out_dir, "report.json")
    old = json.load(open(path)) if os.path.exists(path) else {}
    old.update(report)
    with open(path, "w") as f:
        json.dump(old, f, indent=1)


if __name__ == "__main__":
    main()
