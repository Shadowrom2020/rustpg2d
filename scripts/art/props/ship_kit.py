"""The ship kit: a single-masted merchant ship's hull with its deck, rails and stern castle, its mast with the sail
furled and set, and a gangplank, built in Blender on one texture made from the *Plank deck* material's picture
(planks, tarred hull planks, painted wood, dark wood, mast wood) and a woven sail cloth and rope drawn here.

  blender -b --factory-startup -P scripts/art/props/ship_kit.py -- PLANK_DECK.png OUT_DIR

(PLANK_DECK.png: `example_project/materials/painted/plank_deck.png`). Writes `ship_kit_atlas.png` and the model
`ship_gangplank_3d.glb` (until 0.43 also the hull and its mast, furled and set: see `PIECES`), and prints each model's height (the `height` of its model definition: one model
unit is one world pixel). The same bytes each run.

Units: world pixels (a tile 32). The pieces are built as they lie, the bow to the east: x east, y south (game), h
up; in the file x east, y up, z south, as a prop facing down shows its model. Each piece's origin is the middle of
its footprint on the ground:

- The hull's footprint is its open deck, 12 tiles long and 4 wide (384 x 128, from the stern castle to where the bow
  narrows; its middle a tile east of the hull's); the hull reaches past it (the bow to the east, the stern castle to
  the west, the sides a little beyond the deck) and 10 px below the water. Its
  deck's top is 24 px over the water (`walk_on` Flat 24); the side toward the quay (north) has a gap in the rail
  amidships for the gangplank.
- The mast stands on the deck (it is drawn raised by the deck it stands on): 230 px high, the yard across the
  ship, the shrouds down to the rails and a stay to the bowsprit (it stands 20 px east of the hull's middle).
- The gangplank (2 tiles long, 1 wide) rises from the quay at its north end to 24 px at its south end
  (`walk_on` Ramp 24).

Put them into the example and the starter library through the editor (`write_asset`, `upsert_def` of the models
and the props, then `library_send` of the props with `replace`) and write the starter history."""
import math
import os
import sys

import bmesh
import bpy
import numpy as np

TEX = 4.0  # atlas texels per world pixel
ATLAS = 1024
# Regions of the atlas: (first row from the top, rows).
DECK, HULL, PAINT, DARK, MAST, SAIL, ROPE = (0, 192), (192, 256), (448, 64), (512, 128), (640, 128), (768, 192), (960, 64)

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
rng_state = [4242]


def rnd():
    rng_state[0] = (rng_state[0] * 1103515245 + 12345) % (1 << 31)
    return rng_state[0] / float(1 << 31)


def blur_rows(a, k):
    """A box blur along the rows (down each column), k rows wide."""
    out = np.zeros_like(a)
    pad = np.concatenate([a[-k:], a, a[:k]], axis=0)
    c = np.cumsum(pad, axis=0)
    out[:] = (c[2 * k:2 * k + a.shape[0]] - c[0:a.shape[0]]) / (2 * k)
    return out


def make_atlas(plank_png, out_png):
    """The kit's one texture (1024 x 1024, top rows first here): deck planks, tarred hull planks, painted wood
    (a faded ochre-red), dark wood, mast wood (the planks' grain without their seams), sail cloth and rope."""
    src = bpy.data.images.load(os.path.abspath(plank_png))
    w, h = src.size
    px = np.array(src.pixels[:], dtype=np.float32).reshape(h, w, 4)[::-1, :, :3]  # top rows first
    bpy.data.images.remove(src)
    if w != ATLAS:
        idx = (np.arange(ATLAS) * w / ATLAS).astype(int)
        px = px[:, idx]
    grey = px.mean(axis=2, keepdims=True)
    atlas = np.zeros((ATLAS, ATLAS, 3), dtype=np.float32)
    r0, n = DECK
    atlas[r0:r0 + n] = px[0:n] * np.array([1.04, 1.0, 0.93])
    r0, n = HULL
    atlas[r0:r0 + n] = (px[256:256 + n] * 0.46 + grey[256:256 + n] * 0.08) * np.array([0.95, 0.86, 0.78])
    grain = blur_rows(px, 14)  # the wood's colour without the planks' ends
    r0, n = PAINT
    t = grain[600:600 + n].mean(axis=2, keepdims=True)
    atlas[r0:r0 + n] = np.clip(np.array([0.62, 0.24, 0.14]) * (0.55 + 0.9 * t), 0, 1)
    r0, n = DARK
    atlas[r0:r0 + n] = grain[300:300 + n] * 0.42 * np.array([0.95, 0.85, 0.75])
    r0, n = MAST
    atlas[r0:r0 + n] = grain[700:700 + n] * 0.88 * np.array([1.05, 0.95, 0.82])
    # Sail cloth: cream canvas, a weave of fine threads, seams down the cloths every 64 texels, a little dirt.
    r0, n = SAIL
    yy, xx = np.mgrid[0:n, 0:ATLAS].astype(np.float32)
    weave = 0.035 * np.sin(xx * 1.9) * np.sin(yy * 2.1) + 0.02 * np.sin(xx * 0.37 + yy * 0.11)
    seam = np.exp(-((xx % 64.0) - 1.5) ** 2 / 2.0) * 0.12
    noise = np.array([[rnd() for _ in range(64)] for _ in range(12)], dtype=np.float32)
    big = np.kron(noise, np.ones((n // 12 + 1, ATLAS // 64)))[:n, :ATLAS] * 0.06
    base = 0.86 + weave - seam - big
    atlas[r0:r0 + n] = np.clip(np.stack([base * 0.97, base * 0.92, base * 0.80], axis=2), 0, 1)
    # Rope: hemp, its strands twisted (diagonal stripes).
    r0, n = ROPE
    yy, xx = np.mgrid[0:n, 0:ATLAS].astype(np.float32)
    strand = 0.5 + 0.5 * np.sin((xx + yy * 1.4) * 0.55)
    base = 0.30 + 0.16 * strand
    atlas[r0:r0 + n] = np.stack([base * 1.0, base * 0.84, base * 0.60], axis=2)
    out = np.ones((ATLAS, ATLAS, 4), dtype=np.float32)
    out[..., :3] = np.clip(atlas, 0, 1)
    img = bpy.data.images.new("ship_kit_atlas", ATLAS, ATLAS, alpha=False)
    img.pixels[:] = out[::-1].ravel().tolist()  # (Blender's rows run bottom first)
    img.filepath_raw = os.path.abspath(out_png)
    img.file_format = "PNG"
    img.save()
    return img


def material(atlas):
    m = bpy.data.materials.new("ship_wood")
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = atlas
    tex.interpolation = "Linear"
    tex.extension = "REPEAT"
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.85
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.15
    return m


def B(gx, gy, h=0.0):
    """Game coordinates (x east, y south, h up) in Blender's (y north)."""
    return (gx, -gy, h)


def clip_cells(pts, uvs, wrap_v=True):
    """Cuts a face (3D points with texture coordinates) at whole texture coordinates, each piece's coordinates moved
    into 0..1: the game samples a model's texture clamped to its edge (it doesn't repeat), so a face whose
    coordinates ran past 1 would smear the texture's last row instead of repeating it. Returns [(pts, uvs)]."""
    def clip(poly, axis, value, keep_above):
        out = []
        for i in range(len(poly)):
            p, q = poly[i], poly[(i + 1) % len(poly)]
            pin = (p[1][axis] >= value) if keep_above else (p[1][axis] <= value)
            qin = (q[1][axis] >= value) if keep_above else (q[1][axis] <= value)
            if pin:
                out.append(p)
            if pin != qin:
                t = (value - p[1][axis]) / (q[1][axis] - p[1][axis])
                out.append((tuple(p[0][k] + (q[0][k] - p[0][k]) * t for k in range(3)), tuple(p[1][k] + (q[1][k] - p[1][k]) * t for k in range(2))))
        return out
    poly = list(zip(pts, uvs))
    us, vs = [uv[0] for uv in uvs], [uv[1] for uv in uvs]
    eps = 1e-6
    cells_u = range(math.floor(min(us) + eps), max(math.ceil(max(us) - eps), math.floor(min(us) + eps) + 1))
    cells_v = range(math.floor(min(vs) + eps), max(math.ceil(max(vs) - eps), math.floor(min(vs) + eps) + 1)) if wrap_v else [0]
    pieces = []
    for ku in cells_u:
        for kv in cells_v:
            piece = clip(clip(poly, 0, ku, True), 0, ku + 1, False)
            if wrap_v and piece:
                piece = clip(clip(piece, 1, kv, True), 1, kv + 1, False)
            if len(piece) >= 3:
                pieces.append(([p for p, _ in piece], [(uv[0] - ku, uv[1] - (kv if wrap_v else 0)) for _, uv in piece]))
    return pieces


class Builder:
    """Faces gathered into one mesh, each with uvs into a region of the atlas: u runs along (texels, repeating),
    v across within the region."""

    def __init__(self):
        self.bm = bmesh.new()
        self.uv = self.bm.loops.layers.uv.new("UVMap")

    def face(self, pts, uvs, region, out=None):
        """A face through game points `pts` with (along, across) world-pixel coordinates `uvs` in `region`, its
        normal turned toward `out` (a direction in game coordinates: the game draws both sides of a face but lights
        it by its normal)."""
        r0, n = region
        off = rnd() * 300.0
        coords = [((off + a * TEX) / ATLAS, 1.0 - (r0 + 0.5 + min(max(c * TEX, 0.0), n - 1.0)) / ATLAS) for a, c in uvs]
        for piece, cs in clip_cells(pts, coords, wrap_v=False):
            verts = [self.bm.verts.new(B(*p)) for p in piece]
            f = self.bm.faces.new(verts)
            for loop, uv in zip(f.loops, cs):
                loop[self.uv].uv = uv
            if out is not None:
                f.normal_update()
                o = B(*out)
                if f.normal.x * o[0] + f.normal.y * o[1] + f.normal.z * o[2] < 0:
                    f.normal_flip()

    def box(self, lo, hi, region, grain="x"):
        """An axis-aligned box from lo to hi (game coordinates), its texture's grain along `grain`."""
        (x0, y0, z0), (x1, y1, z1) = [min(a, b) for a, b in zip(lo, hi)], [max(a, b) for a, b in zip(lo, hi)]
        P = lambda x, y, z: (x, y, z)
        lo3 = {"x": x0, "y": y0, "z": z0}

        def uvq(pts):
            # along: the grain's axis where the face holds it, else its first axis; across: the other one
            vary = [k for i, k in enumerate("xyz") if len({p[i] for p in pts}) > 1]
            along_k = grain if grain in vary else vary[0]
            across_k = [k for k in vary if k != along_k][0]
            ix = {"x": 0, "y": 1, "z": 2}
            return [(p[ix[along_k]] - lo3[along_k], p[ix[across_k]] - lo3[across_k]) for p in pts]
        quads = [
            ([P(x0, y1, z0), P(x1, y1, z0), P(x1, y1, z1), P(x0, y1, z1)], (0, 1, 0)),  # south
            ([P(x1, y0, z0), P(x0, y0, z0), P(x0, y0, z1), P(x1, y0, z1)], (0, -1, 0)),  # north
            ([P(x1, y1, z0), P(x1, y0, z0), P(x1, y0, z1), P(x1, y1, z1)], (1, 0, 0)),  # east
            ([P(x0, y0, z0), P(x0, y1, z0), P(x0, y1, z1), P(x0, y0, z1)], (-1, 0, 0)),  # west
            ([P(x0, y1, z1), P(x1, y1, z1), P(x1, y0, z1), P(x0, y0, z1)], (0, 0, 1)),  # top
            ([P(x0, y0, z0), P(x1, y0, z0), P(x1, y1, z0), P(x0, y1, z0)], (0, 0, -1)),  # bottom
        ]
        for q, out in quads:
            self.face(q, uvq(q), region, out)

    def beam(self, a, b, r, region, sides=6):
        """A round spar of radius r from game point a to b."""
        a, b = np.array(a, float), np.array(b, float)
        d = b - a
        length = float(np.linalg.norm(d))
        d /= length
        up = np.array([0.0, 0.0, 1.0]) if abs(d[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
        e1 = np.cross(d, up)
        e1 /= np.linalg.norm(e1)
        e2 = np.cross(d, e1)
        ring = [(math.cos(2 * math.pi * k / sides), math.sin(2 * math.pi * k / sides)) for k in range(sides)]
        circ = 2 * math.pi * r
        for k in range(sides):
            c0, s0 = ring[k]
            c1, s1 = ring[(k + 1) % sides]
            p0 = a + r * (c0 * e1 + s0 * e2)
            p1 = a + r * (c1 * e1 + s1 * e2)
            q1 = b + r * (c1 * e1 + s1 * e2)
            q0 = b + r * (c0 * e1 + s0 * e2)
            v0, v1 = circ * k / sides, circ * (k + 1) / sides
            mid = (c0 + c1) / 2 * e1 + (s0 + s1) / 2 * e2
            self.face([tuple(p0), tuple(p1), tuple(q1), tuple(q0)], [(0, v0), (0, v1), (length, v1), (length, v0)], region, tuple(mid))
        for end, sign in ((a, -1), (b, 1)):
            pts = [tuple(end + r * (c * e1 + s * e2)) for c, s in ring]
            if sign < 0:
                pts = list(reversed(pts))
            self.face(pts, [(r * (1 + c), r * (1 + s)) for c, s in (ring if sign > 0 else list(reversed(ring)))], region, tuple(sign * d))

    def finish(self, name, mat):
        bmesh.ops.remove_doubles(self.bm, verts=self.bm.verts, dist=0.0001)
        self.bm.normal_update()
        me = bpy.data.meshes.new(name)
        self.bm.to_mesh(me)
        self.bm.free()
        me.materials.append(mat)
        for p in me.polygons:
            p.use_smooth = False
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


# ---- the hull ----

DECK_TOP = 24.0
KEEL = -10.0
STERN_X, BOW_X = -300.0, 330.0
BEAM = 74.0  # half the breadth at the rail
RAIL = 11.0  # the bulwark's height over the deck's edge
CASTLE_X = -196.0  # the stern castle's forward face
CASTLE_TOP = DECK_TOP + 38.0
GANGWAY = (-30.0, 30.0)  # the gap in the north rail
STATIONS = 64
HULL_SHIFT = 32.0  # the open deck's middle, east of the hull's (world pixels)
SECTION = 9


def station_x(i):
    return STERN_X + (BOW_X - STERN_X) * i / STATIONS


def half_breadth(x):
    """Half the hull's breadth at x at the rail: full amidships, a flat transom astern, a fine bow."""
    t = (x - STERN_X) / (BOW_X - STERN_X) * 2 - 1
    if t < 0.25:
        return BEAM * (1 - 0.20 * ((0.25 - t) / 1.25) ** 2)
    u = (t - 0.25) / 0.75
    return BEAM * max(0.0, 1 - u ** 2.1) ** 0.62


def sheer(x):
    """The height of the deck's edge (the top of the side planking under the rail): rising to bow and stern."""
    t = (x - STERN_X) / (BOW_X - STERN_X) * 2 - 1
    return DECK_TOP + 2.0 + 14.0 * max(0.0, (t - 0.55) / 0.45) ** 2 + 4.0 * max(0.0, (-t - 0.8) / 0.2) ** 2


def section(x, s):
    """A point of the hull's side at x: s from 0 (the keel) to 1 (the edge), (half-breadth, height)."""
    b, z = half_breadth(x), sheer(x)
    return b * (s ** 0.33) * (0.75 + 0.25 * s), KEEL + (z - KEEL) * s


def hull_sides(b):
    xs = [station_x(i) for i in range(STATIONS + 1)]
    for side in (-1, 1):
        for i in range(STATIONS):
            x0, x1 = xs[i], xs[i + 1]
            for k in range(SECTION):
                s0, s1 = k / SECTION, (k + 1) / SECTION
                (y00, z00), (y01, z01) = section(x0, s0), section(x0, s1)
                (y10, z10), (y11, z11) = section(x1, s0), section(x1, s1)
                # the top band painted, the one under it a dark wale, the rest tarred planks
                region = PAINT if k == SECTION - 1 else DARK if k == SECTION - 2 else HULL
                # across: the height up the side (within its region)
                lo = KEEL if region == HULL else z00
                pts = [(x0, side * y00, z00), (x1, side * y10, z10), (x1, side * y11, z11), (x0, side * y01, z01)]
                uvs = [(x0, z00 - lo), (x1, z10 - lo), (x1, z11 - lo), (x0, z01 - lo)]
                if side < 0:
                    pts, uvs = list(reversed(pts)), list(reversed(uvs))
                b.face(pts, uvs, region, (0, side, 0))
    # The transom: the flat stern, its planks across.
    x = xs[0]
    pts = [(x, -section(x, s)[0], section(x, s)[1]) for s in [k / SECTION for k in range(SECTION + 1)]]
    pts += [(x, section(x, s)[0], section(x, s)[1]) for s in [k / SECTION for k in range(SECTION, -1, -1)]]
    for k in range(SECTION):
        a0, a1 = pts[k], pts[k + 1]
        c1, c0 = pts[len(pts) - 2 - k], pts[len(pts) - 1 - k]
        b.face([a0, c0, c1, a1][::-1], [(a0[1], a0[2] - KEEL), (c0[1], c0[2] - KEEL), (c1[1], c1[2] - KEEL), (a1[1], a1[2] - KEEL)][::-1], HULL, (-1, 0, 0))


def deck(b):
    """The deck's planks along the ship, six px wide, from the transom to the bow, inside the rail."""
    width, gap = 6.0, 0.5
    n = int(2 * BEAM / width) + 1
    xs = [station_x(i) for i in range(STATIONS + 1)]
    for j in range(n):
        y0 = -BEAM + j * width + gap / 2
        y1 = y0 + width - gap
        across = rnd() * (DECK[1] / TEX - width - 1)
        for i in range(STATIONS):
            xa, xc = xs[i], xs[i + 1]
            if xa < CASTLE_X - 2 and xc < CASTLE_X - 2:
                continue  # under the stern castle
            ia, ic = half_breadth(xa) - 3.5, half_breadth(xc) - 3.5
            if ic <= 0.5 and ia <= 0.5:
                continue
            ya0, ya1 = max(y0, -ia), min(y1, ia)
            yc0, yc1 = max(y0, -ic), min(y1, ic)
            if ya1 <= ya0 and yc1 <= yc0:
                continue
            ya1, yc1 = max(ya1, ya0), max(yc1, yc0)
            za, zc = DECK_TOP, DECK_TOP + max(0.0, sheer(xc) - sheer(0.0)) * 0.6 if xc > 150 else DECK_TOP
            za = DECK_TOP + max(0.0, sheer(xa) - sheer(0.0)) * 0.6 if xa > 150 else DECK_TOP
            pts = [(xa, ya1, za), (xc, yc1, zc), (xc, yc0, zc), (xa, ya0, za)]
            uvs = [(xa, across + ya1 - y0), (xc, across + yc1 - y0), (xc, across + yc0 - y0), (xa, across + ya0 - y0)]
            b.face(pts, uvs, DECK, (0, 0, 1))
    # the deck's edge seen inside the rail (the waterway): dark wood from the deck up to the side's top
    for side in (-1, 1):
        for i in range(STATIONS):
            xa, xc = xs[i], xs[i + 1]
            ya, yc = side * (half_breadth(xa) - 3.5), side * (half_breadth(xc) - 3.5)
            za, zc = sheer(xa), sheer(xc)
            pts = [(xa, ya, DECK_TOP - 1), (xa, ya, za), (xc, yc, zc), (xc, yc, DECK_TOP - 1)]
            uvs = [(xa, 0), (xa, za - DECK_TOP + 1), (xc, zc - DECK_TOP + 1), (xc, 0)]
            if side > 0:
                pts, uvs = pts[::-1], uvs[::-1]
            b.face(pts, uvs, DARK, (0, -side, 0))


def bulwark(b):
    """The rail round the ship: an outer and an inner face of planks, a cap rail on top, posts inside; a gap in
    the north rail amidships for the gangplank."""
    xs = [station_x(i) for i in range(STATIONS + 1)]
    for side in (-1, 1):
        for i in range(STATIONS):
            xa, xc = xs[i], xs[i + 1]
            if side < 0 and xc > GANGWAY[0] and xa < GANGWAY[1]:
                continue
            ba, bc = half_breadth(xa), half_breadth(xc)
            za, zc = sheer(xa), sheer(xc)
            outer = [(xa, side * ba, za), (xc, side * bc, zc), (xc, side * bc, zc + RAIL), (xa, side * ba, za + RAIL)]
            inner = [(xa, side * (ba - 3.0), za), (xa, side * (ba - 3.0), za + RAIL), (xc, side * (bc - 3.0), zc + RAIL), (xc, side * (bc - 3.0), zc)]
            uo = [(xa, 0), (xc, 0), (xc, RAIL), (xa, RAIL)]
            ui = [(xa, 0), (xa, RAIL), (xc, RAIL), (xc, 0)]
            if side < 0:
                outer, uo, inner, ui = outer[::-1], uo[::-1], inner[::-1], ui[::-1]
            b.face(outer, uo, HULL, (0, side, 0))
            b.face(inner, ui, HULL, (0, -side, 0))
            top = [(xa, side * (ba + 0.8), za + RAIL), (xc, side * (bc + 0.8), zc + RAIL), (xc, side * (bc - 3.8), zc + RAIL + 1.2), (xa, side * (ba - 3.8), za + RAIL + 1.2)]
            ut = [(xa, 0), (xc, 0), (xc, 4.6), (xa, 4.6)]
            if side < 0:
                top, ut = top[::-1], ut[::-1]
            b.face(top, ut, DARK, (0, 0, 1))
            if i % 3 == 0 and ba > 8:
                yy = side * (ba - 4.5)
                b.box((xa - 1.5, yy - 1.5, za), (xa + 1.5, yy + 1.5, za + RAIL + 0.6), DARK, grain="z")
    # the ends of the gap: stout posts
    for x in GANGWAY:
        bb = half_breadth(x)
        b.box((x - 2.5, -bb - 1.0, sheer(x)), (x + 2.5, -bb + 4.0, sheer(x) + RAIL + 4.0), DARK, grain="z")
    # the transom's rail
    x = STERN_X
    bb = half_breadth(x)
    b.box((x - 1.0, -bb, sheer(x)), (x + 3.0, bb, sheer(x) + RAIL), HULL, grain="y")


def castle(b):
    """The stern castle: a cabin of planks under a raised deck with a rail, windows astern and to the sides, a
    door forward (east) onto the main deck."""
    x0, x1 = STERN_X + 2.0, CASTLE_X
    bb = half_breadth(x1) - 2.0
    # walls: the forward face and the sides (the hull's sides carry it astern)
    b.box((x1 - 3.0, -bb, DECK_TOP - 1.0), (x1, bb, CASTLE_TOP), HULL, grain="y")
    for side in (-1, 1):
        for i in range(STATIONS):
            xa, xc = station_x(i), station_x(i + 1)
            if xa >= x1:
                break
            xc = min(xc, x1)
            ba, bc = half_breadth(xa) - 0.5, half_breadth(xc) - 0.5
            za, zc = sheer(xa) + RAIL, sheer(xc) + RAIL
            pts = [(xa, side * ba, za - 1), (xc, side * bc, zc - 1), (xc, side * bc, CASTLE_TOP), (xa, side * ba, CASTLE_TOP)]
            uvs = [(xa, 0), (xc, 0), (xc, CASTLE_TOP - zc), (xa, CASTLE_TOP - za)]
            if side < 0:
                pts, uvs = pts[::-1], uvs[::-1]
            b.face(pts, uvs, HULL, (0, side, 0))
    bs = half_breadth(STERN_X) - 0.5
    pts = [(STERN_X + 1.0, bs, sheer(STERN_X) + RAIL - 1), (STERN_X + 1.0, -bs, sheer(STERN_X) + RAIL - 1), (STERN_X + 1.0, -bs, CASTLE_TOP), (STERN_X + 1.0, bs, CASTLE_TOP)]
    b.face(pts, [(bs, 0), (-bs, 0), (-bs, 20), (bs, 20)], HULL, (-1, 0, 0))
    # its deck: planks across, and a moulding under its edge
    width = 6.0
    k = 0
    x = x0
    while x < x1:
        xe = min(x + width - 0.5, x1)
        bw = half_breadth(x) - 1.0
        b.face([(x, bw, CASTLE_TOP), (xe, bw, CASTLE_TOP), (xe, -bw, CASTLE_TOP), (x, -bw, CASTLE_TOP)], [(bw, 2), (bw, 7.5), (-bw, 7.5), (-bw, 2)], DECK, (0, 0, 1))
        x += width
        k += 1
    b.box((x1 - 4.0, -bb - 1.5, CASTLE_TOP - 3.0), (x1 + 1.5, bb + 1.5, CASTLE_TOP + 0.6), PAINT, grain="y")
    # its rail: posts and a cap rail round three sides
    for side in (-1, 1):
        y = side * (bb - 1.0)
        for x in np.arange(x0 + 6.0, x1, 18.0):
            b.box((x - 1.4, y - 1.4, CASTLE_TOP), (x + 1.4, y + 1.4, CASTLE_TOP + 12.0), DARK, grain="z")
        b.box((x0 + 3.0, y - 2.0, CASTLE_TOP + 12.0), (x1 - 1.0, y + 2.0, CASTLE_TOP + 14.0), DARK, grain="x")
    for y in np.arange(-bb + 6.0, bb, 16.0):
        b.box((x1 - 2.6, y - 1.4, CASTLE_TOP), (x1 + 0.2, y + 1.4, CASTLE_TOP + 12.0), DARK, grain="z")
    b.box((x1 - 3.0, -bb, CASTLE_TOP + 12.0), (x1 + 1.0, bb, CASTLE_TOP + 14.0), DARK, grain="y")
    # the door forward, and lanterns beside it
    b.box((x1 - 0.5, -9.0, DECK_TOP), (x1 + 1.5, 9.0, DECK_TOP + 26.0), DARK, grain="z")
    b.box((x1 + 1.5, -10.5, DECK_TOP + 26.0), (x1 + 2.5, 10.5, DECK_TOP + 28.0), PAINT, grain="y")
    # windows: dark panes with painted frames, astern and along the sides
    for y in (-40.0, -14.0, 14.0, 40.0):
        b.box((STERN_X - 0.8, y - 7.0, DECK_TOP + 14.0), (STERN_X + 1.2, y + 7.0, DECK_TOP + 26.0), PAINT, grain="y")
        b.box((STERN_X - 1.4, y - 5.0, DECK_TOP + 16.0), (STERN_X + 0.6, y + 5.0, DECK_TOP + 24.0), ROPE, grain="y")
    for side in (-1, 1):
        for x in (-262.0, -230.0):
            yb = side * (half_breadth(x) + 0.3)
            b.box((x - 7.0, yb - 1.0, DECK_TOP + 20.0), (x + 7.0, yb + 1.0, DECK_TOP + 30.0), PAINT, grain="x")
            b.box((x - 5.0, yb - 1.6, DECK_TOP + 22.0), (x + 5.0, yb + 1.6, DECK_TOP + 28.0), ROPE, grain="x")


def fittings(b):
    """The bowsprit, a hatch with its grating, a capstan, the rudder's head astern and a gilded stripe of paint."""
    bx = BOW_X - 6.0
    b.beam((bx - 40.0, 0.0, sheer(bx) + 2.0), (BOW_X + 70.0, 0.0, sheer(bx) + 26.0), 3.4, MAST)
    b.box((BOW_X - 46.0, -6.0, sheer(BOW_X - 46.0)), (BOW_X - 34.0, 6.0, sheer(BOW_X - 46.0) + 10.0), DARK, grain="z")
    # the hatch: a coaming and a grating of crossed battens
    hx, hw, hd = 70.0, 44.0, 36.0
    b.box((hx - hw / 2, -hd / 2, DECK_TOP), (hx + hw / 2, hd / 2, DECK_TOP + 5.0), DARK)
    for x in np.arange(hx - hw / 2 + 4.0, hx + hw / 2 - 2.0, 6.0):
        b.box((x - 1.0, -hd / 2 + 2.0, DECK_TOP + 4.0), (x + 1.0, hd / 2 - 2.0, DECK_TOP + 6.0), DECK)
    for y in np.arange(-hd / 2 + 4.0, hd / 2 - 2.0, 6.0):
        b.box((hx - hw / 2 + 2.0, y - 1.0, DECK_TOP + 5.0), (hx + hw / 2 - 2.0, y + 1.0, DECK_TOP + 6.5), DECK, grain="x")
    # the capstan forward
    cx = 200.0
    b.beam((cx, 0.0, DECK_TOP), (cx, 0.0, DECK_TOP + 14.0), 7.0, DARK, sides=10)
    b.beam((cx, 0.0, DECK_TOP + 14.0), (cx, 0.0, DECK_TOP + 17.0), 9.0, MAST, sides=10)
    for a in range(4):
        ang = a * math.pi / 4
        b.beam((cx - 18 * math.cos(ang), -18 * math.sin(ang), DECK_TOP + 12.0), (cx + 18 * math.cos(ang), 18 * math.sin(ang), DECK_TOP + 12.0), 1.3, MAST, sides=4)
    # coiled rope on the deck by the mast and a cleat rail
    for (x, y) in ((-40.0, -50.0), (110.0, 50.0)):
        b.beam((x, y, DECK_TOP), (x, y, DECK_TOP + 3.0), 7.0, ROPE, sides=10)
    # the rudder's blade at the stern, standing out of the water
    b.box((STERN_X - 7.0, -3.0, KEEL), (STERN_X - 1.0, 3.0, sheer(STERN_X) - 4.0), DARK, grain="z")
    # a stripe along the side over the water (a painted strake)
    for side in (-1, 1):
        for i in range(STATIONS):
            xa, xc = station_x(i), station_x(i + 1)
            ya, za = section(xa, 0.62)
            yc, zc = section(xc, 0.62)
            pts = [(xa, side * (ya + 0.4), za), (xc, side * (yc + 0.4), zc), (xc, side * (yc + 0.6), zc + 2.2), (xa, side * (ya + 0.6), za + 2.2)]
            uvs = [(xa, 0), (xc, 0), (xc, 2.2), (xa, 2.2)]
            if side < 0:
                pts, uvs = pts[::-1], uvs[::-1]
            b.face(pts, uvs, PAINT, (0, side, 0))


def piece_hull(b):
    hull_sides(b)
    deck(b)
    bulwark(b)
    castle(b)
    fittings(b)
    # The prop's footprint is the open deck alone (from the castle to where the bow narrows), whose middle lies
    # HULL_SHIFT east of the hull's own: the model's origin moves there.
    for v in b.bm.verts:
        v.co.x -= HULL_SHIFT


# ---- the mast (stands on the deck: its foot at 0) ----

MAST_H = 230.0
YARD_Z = 176.0
YARD_HALF = 78.0
HULL_X = -20.0  # the hull's middle seen from the mast (the mast stands 20 px east of it)


def mast_common(b):
    b.beam((0.0, 0.0, -2.0), (0.0, 0.0, MAST_H - 30.0), 5.0, MAST, sides=8)
    b.beam((0.0, 0.0, MAST_H - 34.0), (0.0, 0.0, MAST_H), 3.4, MAST, sides=8)
    # the top: a platform at the doubling, a cap and a pennant
    b.box((-9.0, -9.0, MAST_H - 36.0), (9.0, 9.0, MAST_H - 33.0), DARK)
    b.box((-2.5, -2.5, MAST_H), (2.5, 2.5, MAST_H + 3.0), DARK)
    b.face([(0.0, 0.0, MAST_H - 4.0), (0.0, 0.0, MAST_H - 12.0), (26.0, 3.0, MAST_H - 9.0)], [(0, 0), (0, 8), (26, 4)], PAINT, (0, 1, 0))
    # the yard across the ship
    b.beam((0.0, -YARD_HALF, YARD_Z), (0.0, YARD_HALF, YARD_Z), 2.6, MAST, sides=6)
    # a boom for the foot of the sail
    # shrouds: from the doubling down to the rails on both sides, three a side
    for side in (-1, 1):
        for k, dx in enumerate((-30.0, -12.0, 6.0)):
            top = (0.0, side * 4.0, MAST_H - 36.0)
            foot = (dx + HULL_X * 0.0, side * 68.0, 12.0)
            b.beam(top, foot, 0.7, ROPE, sides=4)
        # ratlines across the shrouds, every 14 px up
        for z in np.arange(26.0, MAST_H - 50.0, 14.0):
            f = (z - 12.0) / (MAST_H - 36.0 - 12.0)
            y = side * (68.0 + (4.0 - 68.0) * f)
            xa = -30.0 + (0.0 + 30.0) * f
            xb = 6.0 + (0.0 - 6.0) * f
            b.beam((xa, y, z), (xb, y, z), 0.5, ROPE, sides=3)
    # the stays: forward to the bowsprit's end, aft to the stern castle
    b.beam((2.0, 0.0, MAST_H - 6.0), (BOW_X + 66.0 - 20.0, 0.0, 26.0 + 24.0), 0.8, ROPE, sides=4)
    b.beam((-2.0, 0.0, MAST_H - 6.0), (CASTLE_X - 20.0 - 10.0, 0.0, CASTLE_TOP - DECK_TOP + 14.0), 0.8, ROPE, sides=4)
    # the halyard and lifts to the yard's ends
    for side in (-1, 1):
        b.beam((0.0, 0.0, MAST_H - 2.0), (0.0, side * (YARD_HALF - 4.0), YARD_Z + 2.0), 0.5, ROPE, sides=3)


def piece_mast(b):
    """The sail furled on its yard: a roll of canvas lashed with ropes."""
    mast_common(b)
    b.beam((2.5, -YARD_HALF + 6.0, YARD_Z - 3.0), (2.5, YARD_HALF - 6.0, YARD_Z - 3.0), 4.6, SAIL, sides=8)
    for y in np.arange(-YARD_HALF + 14.0, YARD_HALF - 8.0, 18.0):
        b.beam((2.5, y - 1.0, YARD_Z - 3.0), (2.5, y + 1.0, YARD_Z - 3.0), 5.2, ROPE, sides=8)


def piece_mast_set(b):
    """The sail let down: a square sail hanging from the yard, full of wind (bellied forward), sheeted to the
    rails; made of horizontal cloths."""
    mast_common(b)
    top, foot = YARD_Z - 2.0, 44.0
    rows, cols = 12, 14
    def pt(r, c):
        f = r / rows  # 0 at the yard, 1 at the foot
        w = YARD_HALF - 4.0 + 8.0 * f  # a little wider at the foot
        y = -w + 2 * w * c / cols
        z = top + (foot - top) * f
        belly = 16.0 * math.sin(math.pi * f) ** 0.9 * (1 - (2 * c / cols - 1) ** 2) ** 0.7
        return (4.0 + belly, y, z)
    for r in range(rows):
        for c in range(cols):
            p00, p01, p11, p10 = pt(r, c), pt(r, c + 1), pt(r + 1, c + 1), pt(r + 1, c)
            # along: across the ship; across: down the sail, kept within the cloth's region by rows
            ac = lambda p: (p[1] + YARD_HALF, ((top - p[2]) % 44.0))
            uvs = [ac(p00), ac(p01), ac(p11), ac(p10)]
            # (a row's v must not wrap inside it)
            v0 = (top - p00[2]) % 44.0
            uvs = [(u, v0 + (top - p[2]) - (top - p00[2])) for (u, _), p in zip(uvs, (p00, p01, p11, p10))]
            b.face([p00, p01, p11, p10], uvs, SAIL, (1, 0, 0))
    # the sheets from the sail's lower corners down to the rails
    for side in (-1, 1):
        b.beam(pt(rows, 0 if side < 0 else cols), (-10.0, side * 70.0, 14.0), 0.7, ROPE, sides=4)


# ---- the gangplank ----

def piece_gangplank(b):
    """A board 22 px wide and two tiles long with cleats across, rising from the quay (north) to the deck (south),
    and a rope rail on its east side."""
    half = 32.0
    top = DECK_TOP + 1.0
    prof = lambda y: max(0.4, top * (y + half) / (2 * half))
    y0, y1 = -half - 4.0, half + 6.0
    th = 2.0
    for (ya, yb) in ((y0, y1),):
        pa, pb = prof(ya), prof(yb)
        pts = [(-11.0, ya, pa), (11.0, ya, pa), (11.0, yb, pb), (-11.0, yb, pb)]
        b.face(pts[::-1], [(ya, 0), (ya, 22), (yb, 22), (yb, 0)][::-1], DECK, (0, 0, 1))
        for x in (-11.0, 11.0):
            side = [(x, ya, pa - th), (x, yb, pb - th), (x, yb, pb), (x, ya, pa)]
            if x > 0:
                side = side[::-1]
            b.face(side, [(0, 0), (80, 0), (80, th), (0, th)] if x < 0 else [(0, th), (80, th), (80, 0), (0, 0)], DARK, (x, 0, 0))
    for y in np.arange(y0 + 6.0, y1 - 2.0, 8.0):
        p = prof(y)
        b.box((-10.0, y - 1.0, p - 0.2), (10.0, y + 1.0, p + 1.2), DARK, grain="x")
    # a rope rail on two stanchions, east side
    for y in (y0 + 4.0, y1 - 6.0):
        b.box((10.0, y - 1.0, prof(y)), (12.0, y + 1.0, prof(y) + 18.0), DARK, grain="z")
    b.beam((11.0, y0 + 4.0, prof(y0 + 4.0) + 17.0), (11.0, y1 - 6.0, prof(y1 - 6.0) + 17.0), 0.8, ROPE, sides=4)


# Since 0.43 only the gangplank is a prop of the library: the one-piece hull and its masts gave way to the cog of
# `ship_deck_kit.py` (their builders stay here: `piece_hull`, `piece_mast`, `piece_mast_set` build them again when
# named below).
PIECES = {
    "ship_gangplank_3d": piece_gangplank,
}


def main(plank_png, out_dir):
    os.makedirs(out_dir, exist_ok=True)
    atlas_png = os.path.join(out_dir, "ship_kit_atlas.png")
    for name, fn in PIECES.items():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        rng_state[0] = 4242 + sum(map(ord, name))
        atlas = make_atlas(plank_png, atlas_png)
        b = Builder()
        fn(b)
        ob = b.finish(name, material(atlas))
        bpy.ops.object.select_all(action="DESELECT")
        ob.select_set(True)
        path = os.path.join(out_dir, name + ".glb")
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_apply=True,
                                  export_image_format="JPEG", export_jpeg_quality=86, export_tangents=False)
        zs = [v.co.z for v in ob.data.vertices]
        print(f"[kit] {name} height {max(zs) - min(zs):.2f} from {min(zs):.2f} to {max(zs):.2f} size x{ob.dimensions.x:.1f} y{ob.dimensions.y:.1f} tris {sum(len(p.vertices) - 2 for p in ob.data.polygons)}")


if __name__ == "__main__":
    if len(argv) != 2:
        print(__doc__)
        sys.exit(1)
    main(argv[0], argv[1])
