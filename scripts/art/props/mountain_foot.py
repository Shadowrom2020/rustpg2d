"""The mountain's foot and the old mine's mouth: smooth rock with the library's own stone painted on it.

  blender -b --factory-startup -P scripts/art/props/mountain_foot.py -- LIBRARY OUT_DIR [PIECE...]

LIBRARY is the starter library (`assets/starter_library`): the rock's paint is cut from the *Boulder*'s own texture
(`models/boulder_3d.glb`: its grain and its lichen), the moss from the same texture, the ground it sinks into from the
*Forest floor* and *Dirt* materials, the timber from *Plank deck*. Writes OUT_DIR/<model>.glb (`mine_mouth_3d`,
`mountain_foot_low_3d`, `mountain_foot_mid_3d`, `mountain_foot_high_3d`, `mine_rails_3d`, `ore_cart_3d`) and
OUT_DIR/report.json (each model's height in world pixels for its model definition, its size and triangles).
The same bytes each run (fixed seeds; Cycles bakes with a fixed seed).

How a piece of rock is made:
- a density field in world pixels (x east, y up, z south; the origin the middle of the footprint on the ground): a mass
  that rises from a scree apron at the south edge to a crest near the north edge and falls away behind it, its sides
  torn by noise; layered (the height is terraced along tilted beds, so faces break into steps and ledges), split by
  near-vertical cracks (the edges of a Voronoi pattern), its upper parts leaning south a little (overhangs), rough
  with small noise. The mine's mouth has a sheer face with a tunnel cut back into it.
- turned into a mesh (surface nets), smoothed a little and reduced to a few thousand triangles (Blender's decimate);
  rubble lies along the base (small rough stones);
- painted by baking: the boulder's grain projected from three sides (so it runs as the boulders' does), darker toward
  the north and up the mass, moss and forest floor on what faces the sky, the base blending into the forest floor,
  the cracks and hollows darkened by ambient occlusion (the shade is in the texture; the scene's sun adds its own),
  the tunnel black toward its back. Timber (posts and lintels a little crooked), rails and the cart are boxes and
  cylinders painted the same way.

A piece may be mirrored when placed. Put the files into the example and the starter library through the editor
(`write_asset`, `upsert_def` of the model definitions with the printed heights), render the props' pictures with the
editor's `model_sheet` and `library_send` the props with `replace`; then write the starter history.
"""
import json
import math
import os
import sys

import bmesh
import bpy
import numpy as np

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
LIB, OUT = argv[0], argv[1]
ONLY = set(argv[2:])
TEX = 1024           # the baked texture's side
TILE = 32.0          # world pixels in a tile (the file's unit)
# The baked key light (Blender axes: x east, y north, z up): from the north-west and high; the shade it leaves.
_k = np.array([-0.55, 0.45, 1.0])
KEY = tuple(_k / np.linalg.norm(_k))
KEY_BASE, KEY_GAIN = 0.7, 0.45
ROCK_GAIN = 1.85     # the boulder's paint is dark until the scene's light falls on it: as bright as the boulders
NORMAL_UP = 1.1      # the file's normals are bent this far toward the sky, so the scene's sun lights every face alike

# ------------------------------------------------------------------ noise (numpy, the same numbers each run)


def _hash(ix, iy, iz, seed):
    h = (ix.astype(np.int64) * 73856093) ^ (iy.astype(np.int64) * 19349663) ^ (iz.astype(np.int64) * 83492791) ^ (seed * 2654435761)
    h = h & 0xFFFFFFFF
    h = ((h >> 16) ^ h) * 0x45D9F3B & 0xFFFFFFFF
    h = ((h >> 16) ^ h) * 0x45D9F3B & 0xFFFFFFFF
    h = (h >> 16) ^ h
    return (h & 0xFFFFFF) / float(0xFFFFFF)


def noise3(x, y, z, seed):
    """Value noise in 0..1 on a unit lattice, smoothly interpolated."""
    x, y, z = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float), np.asarray(z, float))
    x0, y0, z0 = np.floor(x), np.floor(y), np.floor(z)
    tx, ty, tz = x - x0, y - y0, z - z0
    tx, ty, tz = tx * tx * (3 - 2 * tx), ty * ty * (3 - 2 * ty), tz * tz * (3 - 2 * tz)
    x0, y0, z0 = x0.astype(np.int64), y0.astype(np.int64), z0.astype(np.int64)
    out = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (tx if dx else 1 - tx) * (ty if dy else 1 - ty) * (tz if dz else 1 - tz)
                out = out + w * _hash(x0 + dx, y0 + dy, z0 + dz, seed)
    return out


def fbm3(x, y, z, seed, octaves=3):
    total, amp, norm = 0.0, 1.0, 0.0
    for o in range(octaves):
        f = 2.0 ** o
        total = total + amp * noise3(x * f + o * 17.3, y * f + o * 5.1, z * f + o * 11.7, seed + o)
        norm += amp
        amp *= 0.5
    return total / norm


def voronoi2(x, z, cell, seed):
    """Distances to the nearest and the second nearest of jittered points on a grid of `cell`: (F1, F2)."""
    gx, gz = np.floor(x / cell).astype(np.int64), np.floor(z / cell).astype(np.int64)
    f1 = np.full(x.shape, 1e9)
    f2 = np.full(x.shape, 1e9)
    cid = np.zeros(x.shape)
    zero = np.zeros_like(gx)
    for dx in (-1, 0, 1):
        for dz in (-1, 0, 1):
            cx, cz = gx + dx, gz + dz
            px = (cx + 0.15 + 0.7 * _hash(cx, zero, cz, seed)) * cell
            pz = (cz + 0.15 + 0.7 * _hash(cx, zero + 1, cz, seed)) * cell
            d = np.hypot(x - px, z - pz)
            f2 = np.where(d < f1, f1, np.minimum(f2, d))
            cid = np.where(d < f1, _hash(cx, zero + 2, cz, seed), cid)
            f1 = np.minimum(f1, d)
    return f1, f2, cid


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def smax(a, b, k):
    h = np.clip(0.5 + 0.5 * (a - b) / k, 0.0, 1.0)
    return a * h + b * (1 - h) + k * h * (1 - h)


# ------------------------------------------------------------------ the fields


class Rock:
    """The parameters of one piece of rock."""

    def __init__(self, w, d, top, seed, crest=0.8, lean=6.0, talus=10.0, mouth=False, rise=0.85, plateau=1.3, lump=0.45, flank=0.62):
        self.w, self.d, self.top, self.seed = w, d, top, seed
        self.crest, self.lean, self.talus, self.mouth = crest, lean, talus, mouth
        self.rise, self.plateau, self.lump = rise, plateau, lump   # the slope's curve, how flat its top, how lumpy
        self.flank = flank                                         # where across the mass its ends start to fall


FACE = 18.0            # the mine mouth's face: z of the sheer front (south of it the sill)
OPEN_W, OPEN_H = 15.0, 44.0   # the opening: half its width, its height at the middle
TUNNEL_BACK = -2.0     # how far back the tunnel goes (z)


def tunnel_inside(x, y, z):
    """How far inside the tunnel a point is (> 0 inside), in px."""
    arch = OPEN_H - 9.0 * (np.abs(x) / OPEN_W) ** 2
    return np.minimum(np.minimum(OPEN_W - np.abs(x), arch - y), z - TUNNEL_BACK)


def field(r, X, Y, Z):
    """Density (> 0 inside the rock) at the points X, Y, Z (world px)."""
    s = r.seed
    top = r.top
    # Warp the ground plan with height: noise, and the upper rock leaning south (overhangs facing the view).
    lean = r.lean * smoothstep(0.25, 1.0, Y / top) ** 1.3
    wx = 9.0 * (fbm3(X / 30, Y / 30, Z / 30, s + 1) - 0.5)
    wz = 9.0 * (fbm3(X / 30 + 9.1, Y / 30, Z / 30, s + 2) - 0.5) - lean
    xs, zs = X + wx, Z + wz
    # Blocks: the rock is jointed (a Voronoi pattern of near-vertical clefts), each block a little higher or lower.
    f1, f2, cid = voronoi2(xs + 0.3 * Y, zs * 1.3 + 0.15 * Y, 22.0, s + 6)
    if r.mouth:
        behind = FACE - zs                                   # px behind the face
        rise = smoothstep(-2.0, 4.0, behind) * (0.68 + 0.32 * smoothstep(0.0, 46.0, behind))
        back = 1.0 - smoothstep(r.d / 2 + 6.0, r.d / 2 + 22.0, -zs)
        e = np.abs(xs) / (r.w / 2)
        across = (1.0 - 0.45 * smoothstep(0.32, 1.0, e)) * (1.0 - smoothstep(0.96, 1.15, e + 0.15 * (fbm3(xs / 20, 0, zs / 20, s + 3) - 0.5)))
        lumps = 0.86 + 0.28 * fbm3(xs / 30, 0.0, zs / 30, s + 4)
        H = top * rise * back * across * lumps
    else:
        sn = (r.d / 2 - zs) / r.d                              # 0 at the south edge, 1 at the north edge
        along = smoothstep(0.0, r.crest, sn) ** r.rise
        back = 1.0 - smoothstep(r.crest + 0.1, 1.1, sn)
        e = np.abs(xs) / (r.w / 2)
        across = 1.0 - smoothstep(r.flank, 1.1, e + 0.3 * (fbm3(xs / 24, 0, zs / 24, s + 3) - 0.5))
        lumps = 1.0 - r.lump / 2 + r.lump * fbm3(xs / 36, 0.0, zs / 36, s + 4)
        H = top * np.minimum(1.0, r.plateau * along * across * lumps) * back * (0.85 + 0.15 * lumps)
    H = H + (cid - 0.5) * 0.12 * top * smoothstep(2.0, 0.25 * top, H)
    # Ledges: the height in steps (flat tops, steep risers), the steps' height varying.
    step = 11.0 + 4.0 * fbm3(xs / 50, 0, zs / 50, s + 5)
    k = H / step
    fr = k - np.floor(k)
    H = (np.floor(k) + smoothstep(0.4, 0.95, fr)) * step + 0.3 * fr * step
    F = H - Y - 1.5
    # Cracks: the clefts between the blocks.
    F = F - 5.5 * np.exp(-((f2 - f1) / 2.0) ** 2) * smoothstep(4.0, 12.0, Y) * (1.0 - smoothstep(0.75, 1.0, Y / top))
    # Roughness.
    near = smoothstep(-1.0, 4.0, H)
    F = F + near * (3.0 * (fbm3(X / 9, Y / 9, Z / 9, s + 7) - 0.5) + 1.3 * (noise3(X / 3.5, Y / 3.5, Z / 3.5, s + 8) - 0.5))
    # Scree apron along the base.
    if r.talus > 0:
        if r.mouth:
            behind = FACE - zs
            apron = smoothstep(-14.0, 6.0, behind) * r.talus
            apron = apron * (smoothstep(OPEN_W - 2, OPEN_W + 10, np.abs(xs)) * 0.85 + 0.15)
            ea = np.abs(xs) / (r.w / 2)
        else:
            sn = (r.d / 2 - zs) / r.d
            apron = smoothstep(-0.12, 0.3, sn) * (1.0 - smoothstep(r.crest + 0.05, 1.0, sn)) * r.talus
            ea = np.abs(xs) / (r.w / 2)
        apron = apron * (1.0 - smoothstep(0.85, 1.08, ea)) * (0.55 + 0.9 * fbm3(xs / 14, 0, zs / 14, s + 9))
        Ft = apron - Y - 1.0 + smoothstep(0.5, 3.0, apron) * 1.6 * (noise3(X / 3, Y / 3, Z / 3, s + 10) - 0.5)
        F = smax(F, Ft, 3.0)
    if r.mouth:
        t = tunnel_inside(X, Y, Z) + 1.2 * (noise3(X / 4, Y / 4, Z / 4, s + 11) - 0.5)
        F = np.minimum(F, -t)
    return F


# ------------------------------------------------------------------ surface nets


CORNERS = np.array([(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)], float)
EDGES = [(a, b) for a in range(8) for b in range(a + 1, 8) if np.abs(CORNERS[a] - CORNERS[b]).sum() == 1]


def surface_nets(F, origin, h):
    """A quad mesh of the surface F = 0 (F > 0 solid) on a grid of step h: (vertices, quads)."""
    nx, ny, nz = F.shape
    c = [F[int(a):nx - 1 + int(a), int(b):ny - 1 + int(b), int(cc):nz - 1 + int(cc)] for a, b, cc in CORNERS]
    acc = np.zeros(c[0].shape + (3,))
    cnt = np.zeros(c[0].shape)
    for a, b in EDGES:
        fa, fb = c[a], c[b]
        m = (fa > 0) != (fb > 0)
        t = np.where(m, fa / np.where(m, fa - fb, 1.0), 0.0)
        p = CORNERS[a][None, None, None, :] + t[..., None] * (CORNERS[b] - CORNERS[a])[None, None, None, :]
        acc += np.where(m[..., None], p, 0.0)
        cnt += m
    active = cnt > 0
    idx = -np.ones(c[0].shape, np.int64)
    idx[active] = np.arange(active.sum())
    cell = np.argwhere(active).astype(float)
    verts = (cell + acc[active] / cnt[active][:, None]) * h + origin
    solid = F > 0
    quads = []
    # an edge along `axis` between two grid points of different sign: a quad of the four cells round it (their
    # orientation is put right afterwards, `outward`)
    for axis in range(3):
        sl0 = [slice(None)] * 3
        sl1 = [slice(None)] * 3
        sl0[axis] = slice(0, -1)
        sl1[axis] = slice(1, None)
        a, b = solid[tuple(sl0)], solid[tuple(sl1)]
        diff = a != b
        o1, o2 = [ax for ax in range(3) if ax != axis]
        # the edge must have cells on all four sides
        e = np.argwhere(diff)
        e = e[(e[:, o1] >= 1) & (e[:, o2] >= 1) & (e[:, o1] <= F.shape[o1] - 2) & (e[:, o2] <= F.shape[o2] - 2)]
        if len(e) == 0:
            continue
        ring = []
        for d1, d2 in ((0, 0), (1, 0), (1, 1), (0, 1)):
            cc = e.copy()
            cc[:, o1] -= 1 - d1
            cc[:, o2] -= 1 - d2
            ring.append(idx[cc[:, 0], cc[:, 1], cc[:, 2]])
        ring = np.stack(ring, 1)
        flip = a[e[:, 0], e[:, 1], e[:, 2]]
        if axis == 1:
            flip = ~flip
        ring[flip] = ring[flip][:, ::-1]
        quads.append(ring[(ring >= 0).all(1)])
    return verts, np.concatenate(quads)


# ------------------------------------------------------------------ Blender helpers


def clear():
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for coll in (bpy.data.meshes, bpy.data.materials, bpy.data.images):
        for d in list(coll):
            if d.users == 0:
                coll.remove(d)


def to_bl(p):
    """Game axes (x east, y up, z south) to Blender's (x east, y north, z up)."""
    p = np.asarray(p, float)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], -1)


def mesh_object(name, verts, faces):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in to_bl(verts)], [], [tuple(int(i) for i in f) for f in faces])
    me.validate()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def select_only(ob):
    for o in bpy.context.scene.objects:
        o.select_set(False)
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob


def apply_mods(ob):
    select_only(ob)
    for m in list(ob.modifiers):
        bpy.ops.object.modifier_apply(modifier=m.name)


def tri_count(ob):
    return sum(len(p.vertices) - 2 for p in ob.data.polygons)


def reduce(ob, target):
    n = tri_count(ob)
    if n > target:
        m = ob.modifiers.new("dec", "DECIMATE")
        m.ratio = target / n
        m.use_collapse_triangulate = True
        apply_mods(ob)


def smooth(ob, iters, factor=0.5):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    for _ in range(iters):
        bmesh.ops.smooth_vert(bm, verts=bm.verts, factor=factor, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    bm.to_mesh(ob.data)
    bm.free()


def join(obs, name):
    select_only(obs[0])
    for o in obs[1:]:
        o.select_set(True)
    bpy.ops.object.join()
    ob = bpy.context.view_layer.objects.active
    ob.name = name
    return ob


def box(name, size, at, rot=(0, 0, 0), bevel=0.0, seed=0, rough=0.0, segs=1):
    """A box in game px (size x, y, z; at = the middle of its bottom), turned by rot (degrees about game x, y, z)."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co.x *= size[0]
        v.co.y *= size[2]
        v.co.z = (v.co.z + 0.5) * size[1]
    if segs > 1:
        bmesh.ops.subdivide_edges(bm, edges=bm.edges, cuts=segs - 1, use_grid_fill=True)
    if bevel > 0:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=bevel, segments=1, affect="EDGES")
    if rough > 0:
        for v in bm.verts:
            p = np.array([v.co.x, v.co.y, v.co.z]) + seed * 7.0
            v.co.x += rough * (noise3(p[0] / 3, p[1] / 3, p[2] / 3, 50 + seed) - 0.5)
            v.co.y += rough * (noise3(p[0] / 3, p[1] / 3, p[2] / 3, 60 + seed) - 0.5)
            v.co.z += rough * 0.5 * (noise3(p[0] / 3, p[1] / 3, p[2] / 3, 70 + seed) - 0.5)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    # rot about game axes: game x = bl x, game y = bl z, game z = -bl y
    ob.rotation_mode = "XYZ"
    ob.rotation_euler = (math.radians(rot[0]), -math.radians(rot[2]), math.radians(rot[1]))
    ob.location = tuple(to_bl(at))
    select_only(ob)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    return ob


def cylinder(name, r, length, at, axis="x", segs=12, r2=None):
    """A cylinder of radius r along game x or z (its middle at `at`)."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=segs, radius1=r, radius2=r2 if r2 is not None else r, depth=length)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    ob.rotation_euler = (0, math.radians(90), 0) if axis == "x" else (math.radians(90), 0, 0)
    ob.location = tuple(to_bl(at))
    select_only(ob)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    return ob


def stone(name, r, at, seed, squash=0.6):
    """A small rough stone (rubble), sunk a little into the ground."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0)
    rng = np.random.RandomState(seed)
    sx, sz = r * (0.8 + 0.5 * rng.rand()), r * (0.8 + 0.5 * rng.rand())
    for v in bm.verts:
        k = 0.75 + 0.5 * _hash(np.array([int(v.co.x * 9)]), np.array([int(v.co.y * 9)]), np.array([int(v.co.z * 9)]), seed)[0]
        v.co.x *= sx * k
        v.co.y *= sz * k
        v.co.z *= r * squash * k
    bmesh.ops.rotate(bm, verts=bm.verts, cent=(0, 0, 0), matrix=__import__("mathutils").Matrix.Rotation(rng.rand() * 6.28, 3, "Z"))
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    p = np.array(at, float)
    p[1] += r * squash * 0.35
    ob.location = tuple(to_bl(p))
    select_only(ob)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    return ob


def tag(ob, kind):
    """Every face of ob gets the material slot of `kind` (set up later)."""
    ob["kind"] = kind
    return ob


# ------------------------------------------------------------------ the textures


def load_px(path):
    img = bpy.data.images.load(os.path.abspath(path))
    w, h = img.size
    px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)
    bpy.data.images.remove(img)
    return px


def glb_texture(path):
    """The first image embedded in a .glb (the boulder's painted texture), as pixels."""
    import struct
    import tempfile
    b = open(path, "rb").read()
    n = struct.unpack_from("<I", b, 12)[0]
    j = json.loads(b[20:20 + n])
    off = 20 + n
    bl = struct.unpack_from("<I", b, off)[0]
    data = b[off + 8: off + 8 + bl]
    im = j["images"][0]
    bv = j["bufferViews"][im["bufferView"]]
    raw = data[bv.get("byteOffset", 0): bv.get("byteOffset", 0) + bv["byteLength"]]
    ext = ".png" if "png" in im.get("mimeType", "") else ".jpg"
    tmp = os.path.join(tempfile.gettempdir(), "mountain_foot_src" + ext) if not OUT else os.path.join(OUT, "_src" + ext)
    with open(tmp, "wb") as f:
        f.write(raw)
    px = load_px(tmp)
    os.remove(tmp)
    return px


def resize(px, size):
    h, w = px.shape[:2]
    yi = (np.arange(size) * h / size).astype(int)
    xi = (np.arange(size) * w / size).astype(int)
    # a box filter first when shrinking a lot
    return px[yi][:, xi]


def crop(px, box):
    """box in picture coordinates (left, top, right, bottom) of a picture whose rows run bottom first."""
    h = px.shape[0]
    l, t, r, b = box
    return px[h - b:h - t, l:r]


def tileable(px, size):
    a = resize(px, size)[..., :3]
    s = np.roll(np.roll(a, size // 2, 0), size // 2, 1)
    t = np.linspace(-1, 1, size)
    d = np.maximum(np.abs(t)[:, None], np.abs(t)[None, :])
    m = np.clip((1 - d) / 0.45, 0, 1)[..., None]
    m = m * m * (3 - 2 * m)
    out = np.ones((size, size, 4), np.float32)
    out[..., :3] = a * m + s * (1 - m)
    return out


def contrast(px, k):
    m = px[..., :3].mean(axis=(0, 1), keepdims=True)
    px[..., :3] = np.clip(m + (px[..., :3] - m) * k, 0, 1)
    return px


def image(name, px):
    h, w = px.shape[:2]
    img = bpy.data.images.new(name, w, h, alpha=False)
    img.pixels.foreach_set(px.astype(np.float32).ravel())
    img.pack()
    return img


def textures():
    """The pictures the rock is painted with: name -> Blender image (tileable)."""
    bould = glb_texture(os.path.join(LIB, "models", "boulder_3d.glb"))
    mats = os.path.join(LIB, "materials", "painted")
    t = {
        "grain": contrast(tileable(crop(bould, (45, 610, 320, 870)), 512), 1.5),
        "lichen": contrast(tileable(crop(bould, (575, 330, 760, 515)), 512), 1.2),
        "moss": tileable(crop(bould, (340, 880, 450, 985)), 256),
        "floor": tileable(load_px(os.path.join(mats, "forest_floor.png")), 512),
        "dirt": tileable(load_px(os.path.join(mats, "dirt.png")), 512),
    }
    plank = tileable(load_px(os.path.join(mats, "plank_deck.png")), 512)
    rgb = plank[..., :3]
    grey = rgb.mean(axis=2, keepdims=True)
    plank[..., :3] = (rgb * 0.25 + grey * 0.75) * np.array([1.0, 0.92, 0.8]) * 0.92   # old, grey-brown timber
    t["wood"] = plank
    return {k: image("tex_" + k, v) for k, v in t.items()}


# ------------------------------------------------------------------ the paint (a node tree baked to one texture)


def nodes_for(mat):
    mat.use_nodes = True
    nt = mat.node_tree
    for n in list(nt.nodes):
        nt.nodes.remove(n)
    return nt, nt.nodes, nt.links


def tri_tex(nt, img, scale, blend=0.3, coord=None):
    """An image projected from three sides (box projection) at `scale` (repeats per px) on object coordinates."""
    N, L = nt.nodes, nt.links
    if coord is None:
        coord = N.new("ShaderNodeTexCoord").outputs["Object"]
    sc = N.new("ShaderNodeVectorMath")
    sc.operation = "SCALE"
    L.new(coord, sc.inputs[0])
    sc.inputs["Scale"].default_value = scale
    tx = N.new("ShaderNodeTexImage")
    tx.image = img
    tx.projection = "BOX"
    tx.projection_blend = blend
    tx.interpolation = "Cubic"
    L.new(sc.outputs[0], tx.inputs["Vector"])
    return tx.outputs["Color"]


def attr(nt, name):
    a = nt.nodes.new("ShaderNodeAttribute")
    a.attribute_name = name
    return a


def mix(nt, a, b, fac, blend="MIX"):
    m = nt.nodes.new("ShaderNodeMix")
    m.data_type = "RGBA"
    m.blend_type = blend
    nt.links.new(fac, m.inputs["Factor"]) if not isinstance(fac, float) else None
    if isinstance(fac, float):
        m.inputs["Factor"].default_value = fac
    nt.links.new(a, m.inputs[6]) if not isinstance(a, tuple) else None
    if isinstance(a, tuple):
        m.inputs[6].default_value = a
    nt.links.new(b, m.inputs[7]) if not isinstance(b, tuple) else None
    if isinstance(b, tuple):
        m.inputs[7].default_value = b
    return m.outputs[2]


def math_node(nt, op, a, b=None, clamp=False):
    m = nt.nodes.new("ShaderNodeMath")
    m.operation = op
    m.use_clamp = clamp
    for i, v in enumerate((a, b)):
        if v is None:
            continue
        if isinstance(v, (int, float)):
            m.inputs[i].default_value = v
        else:
            nt.links.new(v, m.inputs[i])
    return m.outputs[0]


def sep(nt, color):
    s = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(color, s.inputs[0])
    return s.outputs


def finish(nt, color, ao_dist, ao_pow):
    """color times ambient occlusion, into an emission (what is baked)."""
    N, L = nt.nodes, nt.links
    ao = N.new("ShaderNodeAmbientOcclusion")
    ao.samples = 16
    ao.inputs["Distance"].default_value = ao_dist
    aop = math_node(nt, "POWER", ao.outputs["AO"], ao_pow)
    aoc = math_node(nt, "ADD", math_node(nt, "MULTIPLY", aop, 0.72), 0.28)
    col = mix(nt, color, aoc, 1.0, "MULTIPLY")
    # the form's shade: a soft light from the north-west and above, as the scene's sun and the painted props have it
    geo = N.new("ShaderNodeNewGeometry")
    d = N.new("ShaderNodeVectorMath")
    d.operation = "DOT_PRODUCT"
    L.new(geo.outputs["Normal"], d.inputs[0])
    d.inputs[1].default_value = KEY
    lam = math_node(nt, "MAXIMUM", d.outputs["Value"], 0.0)
    key = math_node(nt, "ADD", math_node(nt, "MULTIPLY", lam, KEY_GAIN), KEY_BASE)
    col = mix(nt, col, key, 1.0, "MULTIPLY")
    em = N.new("ShaderNodeEmission")
    L.new(col, em.inputs["Color"])
    out = N.new("ShaderNodeOutputMaterial")
    L.new(em.outputs[0], out.inputs["Surface"])
    return em


def rock_material(tx):
    """The rock: the boulder's grain and lichen, tinted per vertex (`tint`), moss / floor / dirt by masks (`mask`)."""
    mat = bpy.data.materials.new("rock")
    nt, N, L = nodes_for(mat)
    coord = N.new("ShaderNodeTexCoord").outputs["Object"]
    grain = tri_tex(nt, tx["grain"], 1 / 44.0, 0.35, coord)
    lichen = tri_tex(nt, tx["lichen"], 1 / 70.0, 0.35, coord)
    big = N.new("ShaderNodeTexNoise")
    big.inputs["Scale"].default_value = 0.025
    big.inputs["Detail"].default_value = 3.0
    L.new(coord, big.inputs["Vector"])
    vary = math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", big.outputs["Fac"], 0.35, ), 1.6, True)
    rock = mix(nt, grain, lichen, vary)
    tint = attr(nt, "tint").outputs["Color"]
    rock = mix(nt, rock, tint, 1.0, "MULTIPLY")
    m = sep(nt, attr(nt, "mask").outputs["Color"])
    # moss: the mask broken up by a fine noise
    fine = N.new("ShaderNodeTexNoise")
    fine.inputs["Scale"].default_value = 0.22
    fine.inputs["Detail"].default_value = 4.0
    L.new(coord, fine.inputs["Vector"])
    edge = math_node(nt, "ADD", m[0], math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", fine.outputs["Fac"], 0.5), 0.9))
    moss_f = math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", edge, 0.32), 4.0, True)
    moss = tri_tex(nt, tx["moss"], 1 / 26.0, 0.3, coord)
    moss = mix(nt, moss, (0.78, 0.84, 0.62, 1.0), 1.0, "MULTIPLY")
    col = mix(nt, rock, moss, moss_f)
    floor_f = math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", math_node(nt, "ADD", m[1], math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", fine.outputs["Fac"], 0.5), 0.7)), 0.4), 4.0, True)
    floor = tri_tex(nt, tx["floor"], 1 / 64.0, 0.2, coord)
    col = mix(nt, col, floor, floor_f)
    dirt = tri_tex(nt, tx["dirt"], 1 / 64.0, 0.2, coord)
    dirt = mix(nt, dirt, (0.55, 0.5, 0.45, 1.0), 1.0, "MULTIPLY")
    col = mix(nt, col, dirt, m[2])
    geo = N.new("ShaderNodeNewGeometry")
    pt = math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", geo.outputs["Pointiness"], 0.5), 1.6)
    pt = math_node(nt, "ADD", pt, 1.0)
    col = mix(nt, col, pt, 1.0, "MULTIPLY")
    finish(nt, col, 7.0, 1.0)
    return mat


def wood_material(tx):
    mat = bpy.data.materials.new("wood")
    nt, N, L = nodes_for(mat)
    coord = N.new("ShaderNodeTexCoord").outputs["Object"]
    w = tri_tex(nt, tx["wood"], 1 / 40.0, 0.15, coord)
    tint = attr(nt, "tint").outputs["Color"]
    col = mix(nt, w, tint, 1.0, "MULTIPLY")
    finish(nt, col, 4.0, 1.3)
    return mat


def flat_material(name, rgb, grainy=0.25, tx=None):
    """A colour (iron, the tunnel's dark) with a little of the rock's grain in it."""
    mat = bpy.data.materials.new(name)
    nt, N, L = nodes_for(mat)
    coord = N.new("ShaderNodeTexCoord").outputs["Object"]
    g = tri_tex(nt, tx["grain"], 1 / 20.0, 0.3, coord)
    col = mix(nt, (rgb[0], rgb[1], rgb[2], 1.0), g, grainy, "OVERLAY")
    tint = attr(nt, "tint").outputs["Color"]
    col = mix(nt, col, tint, 1.0, "MULTIPLY")
    finish(nt, col, 4.0, 1.2)
    return mat


# ------------------------------------------------------------------ per-vertex paint


def set_color_attr(me, name, rgb):
    if name in me.color_attributes:
        me.color_attributes.remove(me.color_attributes[name])
    a = me.color_attributes.new(name, "FLOAT_COLOR", "POINT")
    c = np.ones((len(me.vertices), 4), np.float32)
    c[:, :3] = rgb
    a.data.foreach_set("color", c.ravel())


def vert_arrays(me):
    n = len(me.vertices)
    co = np.zeros(n * 3)
    me.vertices.foreach_get("co", co)
    no = np.zeros(n * 3)
    me.vertices.foreach_get("normal", no)
    co, no = co.reshape(n, 3), no.reshape(n, 3)
    # back to game axes
    g = np.stack([co[:, 0], co[:, 2], -co[:, 1]], 1)
    gn = np.stack([no[:, 0], no[:, 2], -no[:, 1]], 1)
    return g, gn


def paint_rock(ob, r):
    """Tint (darker toward the north and up the mass, warm and cool beds, iron stains) and masks (moss, forest floor,
    dirt) per vertex."""
    me = ob.data
    p, n = vert_arrays(me)
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    s = r.seed
    north = np.clip((r.d / 2 - z) / (r.d + 20.0), 0, 1)
    up = np.clip(y / max(r.top, 1.0), 0, 1)
    dark = ROCK_GAIN * (1.0 - 0.55 * smoothstep(0.15, 1.0, north * 0.75 + up * 0.45))
    bed = fbm3(x * 0.0 + 3.0, y / 7.0 + 0.04 * x, z * 0.0, s + 20, 2)
    warm = np.stack([1.08 + 0.12 * (bed - 0.5), 1.0 + 0.02 * (bed - 0.5), 0.86 - 0.10 * (bed - 0.5)], 1)
    stain = smoothstep(0.72, 0.9, fbm3(x / 9.0, y / 40.0, z / 9.0, s + 21)) * 0.35
    _, _, cid = voronoi2(x + 0.3 * y, z * 1.3 + 0.15 * y, 22.0, s + 6)
    block = 0.88 + 0.24 * cid                                   # each block of the rock a little lighter or darker
    streak = 0.84 + 0.16 * smoothstep(0.25, 0.65, fbm3(x / 4.0, y / 45.0, z / 4.0, s + 25))   # water stains down the faces
    tint = warm * (dark * block * streak)[:, None]
    tint = tint * (1 - stain[:, None]) + stain[:, None] * np.array([0.62, 0.48, 0.36]) * dark[:, None]
    # moss on what faces the sky (ledges), more low down and in the south; floor on the broad gentle tops
    sky = smoothstep(0.25, 0.7, n[:, 1])
    moss = sky * (0.35 + 0.65 * fbm3(x / 16, y / 16, z / 16, s + 22)) * (1.05 - 0.45 * up)
    side_moss = smoothstep(0.1, 0.45, n[:, 1]) * smoothstep(0.62, 0.78, fbm3(x / 10, y / 10, z / 10, s + 23)) * 0.8
    moss = np.maximum(moss, side_moss)
    floor = smoothstep(0.82, 0.96, n[:, 1]) * smoothstep(0.45, 0.7, fbm3(x / 22, y / 22, z / 22, s + 24))
    floor = np.maximum(floor, 1.0 - smoothstep(0.5, 3.5, y))                  # the base sinks into the forest floor
    dirt = 0.0 * y
    if r.mouth:
        inside = tunnel_inside(x, y, z)
        mouthful = (np.abs(x) < OPEN_W + 2.5) & (y < OPEN_H + 2.0) & (z > TUNNEL_BACK - 4.0)
        deep = np.where(mouthful, smoothstep(FACE + 1.0, FACE - 4.0, z), 0.0) * np.maximum(smoothstep(-3.0, 0.5, inside), 0.7)
        tint = tint * (1.0 - 0.95 * deep[:, None])
        moss = moss * (1.0 - smoothstep(-6.0, 0.0, inside))
        sill = (np.abs(x) < OPEN_W + 4) & (z > FACE - 6)
        dirt = np.where(sill, 1.0 - smoothstep(1.0, 6.0, y), 0.0) * (1 - deep)
        floor = np.where(sill, 0.0, floor)
    set_color_attr(me, "tint", np.clip(tint, 0, 4))
    set_color_attr(me, "mask", np.stack([np.clip(moss, 0, 1), np.clip(floor, 0, 1), np.clip(dirt, 0, 1)], 1))


def paint_plain(ob, rgb=(1, 1, 1), dark_inside=None):
    me = ob.data
    p, n = vert_arrays(me)
    c = np.tile(np.asarray(rgb, float), (len(p), 1))
    if dark_inside is not None:
        c = c * dark_inside(p)[:, None]
    set_color_attr(me, "tint", c)
    set_color_attr(me, "mask", np.zeros((len(p), 3)))


# ------------------------------------------------------------------ bake and export


def bake_and_export(ob, name, tex_size=TEX):
    select_only(ob)
    me = ob.data
    # UVs
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(55), island_margin=0.004, area_weight=0.0, scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.004, rotate=True)
    bpy.ops.object.mode_set(mode="OBJECT")
    img = bpy.data.images.new(name + "_tex", tex_size, tex_size, alpha=False)
    for mat in me.materials:
        nt = mat.node_tree
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = img
        nt.nodes.active = t
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = 24
    sc.cycles.seed = 7
    sc.render.bake.margin = 6
    sc.view_settings.view_transform = "Standard"   # (the picture is written as baked, not through a film look)
    sc.view_settings.look = "None"
    bpy.ops.object.bake(type="EMIT")
    # the baked picture as the only material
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
    # world px -> tiles
    ob.scale = (1 / TILE, 1 / TILE, 1 / TILE)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    for poly in me.polygons:
        poly.use_smooth = True
    nv = np.zeros(len(me.vertices) * 3)
    me.vertices.foreach_get("normal", nv)
    nv = nv.reshape(-1, 3) + np.array([0.0, 0.0, NORMAL_UP])
    nv /= np.linalg.norm(nv, axis=1, keepdims=True)
    me.normals_split_custom_set_from_vertices([tuple(v) for v in nv])
    me.validate()
    path = os.path.join(OUT, name + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_image_format="JPEG",
                              export_jpeg_quality=88, export_apply=True, export_normals=True, export_texcoords=True,
                              export_materials="EXPORT", export_yup=True, export_extras=False, export_animations=False,
                              export_skins=False, export_morph=False)
    img.save_render(os.path.join(OUT, name + "_tex.png")) if os.environ.get("MOUNTAIN_FOOT_KEEP_TEX") else None
    lo = np.min([v.co[:] for v in me.vertices], 0) * TILE
    hi = np.max([v.co[:] for v in me.vertices], 0) * TILE
    info = dict(height=round(float(hi[2] - lo[2]), 1), width=round(float(hi[0] - lo[0]), 1), depth=round(float(hi[1] - lo[1]), 1),
                triangles=tri_count(ob))
    print(f"{name}: {info}")
    return info


# ------------------------------------------------------------------ the pieces


def rock_mesh(r, h=1.6, target=3200, margin=26.0):
    xs = np.arange(-r.w / 2 - margin, r.w / 2 + margin + h, h)
    ys = np.arange(-2 * h, r.top * 1.35 + 12, h)
    zs = np.arange(-r.d / 2 - margin, r.d / 2 + margin + h, h)
    X, Y, Z = np.meshgrid(xs, ys, zs, indexing="ij")
    F = field(r, X, Y, Z)
    # under the ground: what is above it continues down (no floor faces), except in the tunnel (a floor there)
    ground = np.searchsorted(ys, 0.0)
    above = F[:, ground:ground + 1, :]
    if r.mouth:
        tun = tunnel_inside(X[:, ground:ground + 1, :], 1.0, Z[:, ground:ground + 1, :]) > 0
        above = np.where(tun, 1.0, above)
    F[:, :ground, :] = np.repeat(above, ground, axis=1)
    # the field closes at the grid's sides and top
    F[0], F[-1], F[:, -1], F[:, :, 0], F[:, :, -1] = -1, -1, -1, -1, -1
    v, q = surface_nets(F, np.array([xs[0], ys[0], zs[0]]), h)
    ob = mesh_object("rock", v, q)
    outward(ob)
    # drop what lies under the ground
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bad = [f for f in bm.faces if max(vv.co.z for vv in f.verts) < -0.5]
    bmesh.ops.delete(bm, geom=bad, context="FACES")
    loose = [vv for vv in bm.verts if not vv.link_faces]
    bmesh.ops.delete(bm, geom=loose, context="VERTS")
    # remove small islands (floating bits of noise)
    bm.to_mesh(ob.data)
    bm.free()
    drop_islands(ob, 400)
    smooth(ob, 2, 0.4)
    reduce(ob, target)
    for vv in ob.data.vertices:
        if vv.co.z < 0:
            vv.co.z = min(vv.co.z, -0.3)
    return ob


def outward(ob):
    """Turn the faces so their normals point out of the rock (the signed volume positive; the open bottom lies at the
    ground, far from the middle, so the sum still says which way they face)."""
    me = ob.data
    vol = sum(p.center.dot(p.normal) * p.area for p in me.polygons)
    if vol < 0:
        me.flip_normals()
        me.update()


def drop_islands(ob, min_faces):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.faces.ensure_lookup_table()
    seen = set()
    kill = []
    for f in bm.faces:
        if f.index in seen:
            continue
        stack, group = [f], []
        seen.add(f.index)
        while stack:
            g = stack.pop()
            group.append(g)
            for e in g.edges:
                for h in e.link_faces:
                    if h.index not in seen:
                        seen.add(h.index)
                        stack.append(h)
        if len(group) < min_faces:
            kill += group
    bmesh.ops.delete(bm, geom=kill, context="FACES")
    bm.to_mesh(ob.data)
    bm.free()


def rubble(r, seed, count, band):
    """Stones along the base: in the apron to the south (and beside the face for the mouth)."""
    rng = np.random.RandomState(seed)
    obs = []
    for i in range(count):
        x = (rng.rand() - 0.5) * r.w * 1.05
        if r.mouth:
            if abs(x) < OPEN_W + 3:
                x = np.sign(x + 1e-6) * (OPEN_W + 3 + rng.rand() * 8)
            z = FACE + 2 + rng.rand() * band
        else:
            z = r.d / 2 - rng.rand() * band
        rr = 1.4 + rng.rand() ** 2 * 4.2
        obs.append(tag(stone("st%d" % i, rr, (x, 0.0, z), seed * 100 + i), "rock"))
    return obs


def material_setup(ob, mats, kinds):
    """ob joined from parts tagged by kind: one material slot per kind, faces assigned by the parts' tags (kept in a
    face attribute before joining)."""
    me = ob.data
    me.materials.clear()
    for k in kinds:
        me.materials.append(mats[k])
    a = me.attributes.get("kind_i")
    if a is not None:
        vals = np.zeros(len(me.polygons), np.int32)
        a.data.foreach_get("value", vals)
        me.polygons.foreach_set("material_index", vals)


def stamp(ob, kinds, kind):
    me = ob.data
    if "kind_i" not in me.attributes:
        me.attributes.new("kind_i", "INT", "FACE")
    me.attributes["kind_i"].data.foreach_set("value", np.full(len(me.polygons), kinds.index(kind), np.int32))


def build_rock_piece(name, r, tx, mats, extra=None, rubble_n=14, target=3200):
    clear_scene_objects()
    kinds = ["rock", "wood", "iron", "void"]
    rock = rock_mesh(r, target=target)
    paint_rock(rock, r)
    stamp(rock, kinds, "rock")
    parts = [rock]
    stones = rubble(r, r.seed, rubble_n, 9.0 if not r.mouth else 10.0)
    for st in stones:
        paint_rock(st, r)
        stamp(st, kinds, "rock")
    parts += stones
    if extra:
        for ob, kind, rgb in extra():
            if kind == "rock":
                paint_rock(ob, r)
            else:
                paint_plain(ob, rgb)
            stamp(ob, kinds, kind)
            parts.append(ob)
    ob = join(parts, name)
    material_setup(ob, mats, kinds)
    return bake_and_export(ob, name)


def clear_scene_objects():
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for d in list(bpy.data.meshes):
        if d.users == 0:
            bpy.data.meshes.remove(d)


def mouth_extra():
    """The timber of the mine's mouth (two frames, the front one a little crooked), its rails and sleepers."""
    out = []
    W = (1.0, 0.97, 0.92)
    zf = FACE + 1.0
    # front frame: posts lean in a little, the lintel sags to one side
    out.append((box("post_w", (5.0, OPEN_H + 1.0, 5.0), (-OPEN_W + 1.0, 0, zf), rot=(1.5, 4, -2.2), bevel=0.6, seed=1, rough=0.9, segs=3), "wood", W))
    out.append((box("post_e", (5.0, OPEN_H - 1.0, 5.0), (OPEN_W - 1.0, 0, zf), rot=(-1.0, -3, 1.6), bevel=0.6, seed=2, rough=0.9, segs=3), "wood", (0.92, 0.9, 0.86)))
    out.append((box("lintel", (2 * OPEN_W + 10.0, 5.5, 6.5), (0.5, OPEN_H - 2.5, zf + 0.3), rot=(0, 2, 2.0), bevel=0.7, seed=3, rough=1.0, segs=4), "wood", (0.95, 0.92, 0.88)))
    # a wedge and a short brace under the lintel
    out.append((box("wedge", (4.0, 3.0, 4.0), (-OPEN_W + 3.5, OPEN_H - 5.5, zf + 1.0), rot=(0, 15, 8), bevel=0.4, seed=4, rough=0.5), "wood", (0.8, 0.77, 0.72)))
    # a board pinned to the rock west of the frame: the *Wall lantern* hangs on it when placed one tile west of the
    # mouth's middle (its backplate lies 22 px south of this model's middle)
    out.append((box("board", (7.0, 36.0, 2.2), (-32.0, 0, 20.6), rot=(0, 3, 1.5), bevel=0.4, seed=8, rough=0.6, segs=3), "wood", (0.9, 0.86, 0.8)))
    out.append((box("peg", (1.6, 1.6, 3.0), (-32.0, 30.0, 22.0)), "iron", (0.6, 0.6, 0.6)))
    # the second frame, back in the dark
    zb = FACE - 12.0
    out.append((box("post_w2", (4.0, OPEN_H - 6.0, 4.0), (-OPEN_W + 2.0, 0, zb), rot=(0, 0, -1), bevel=0.5, seed=5, rough=0.6), "wood", (0.07, 0.065, 0.06)))
    out.append((box("post_e2", (4.0, OPEN_H - 6.0, 4.0), (OPEN_W - 2.0, 0, zb), rot=(0, 0, 1), bevel=0.5, seed=6, rough=0.6), "wood", (0.07, 0.065, 0.06)))
    out.append((box("lintel2", (2 * OPEN_W, 4.0, 4.5), (0, OPEN_H - 9.0, zb), rot=(0, 0, -1.2), bevel=0.5, seed=7, rough=0.6), "wood", (0.06, 0.055, 0.05)))
    # the back of the tunnel: black
    out.append((box("void", (2 * OPEN_W + 2, OPEN_H + 2, 2.0), (0, 0, TUNNEL_BACK + 0.5)), "void", (1, 1, 1)))
    # rails from the dark out to the sill (the Rail stub goes on from the prop's edge)
    mid = FACE - 3.0
    for k, xr in enumerate((-8.0, 8.0)):
        out.append((box("rail%d" % k, (1.8, 2.2, mid - TUNNEL_BACK), (xr, 0.8, (mid + TUNNEL_BACK) / 2)), "iron", (0.15, 0.15, 0.15)))
        out.append((box("rail%do" % k, (1.8, 2.2, FACE + 15.0 - mid), (xr, 0.8, (FACE + 15.0 + mid) / 2), segs=2), "iron", (0.8, 0.78, 0.76)))
    for i, zz in enumerate(np.arange(TUNNEL_BACK + 4.0, FACE + 14.0, 7.5)):
        lit = 0.12 + 0.88 * smoothstep(FACE - 6.0, FACE + 4.0, zz)
        out.append((box("sleeper%d" % i, (24.0, 1.6, 4.0), ((i % 2 - 0.5) * 1.2, 0, zz), rot=(0, (i * 37 % 7 - 3) * 1.2, 0), bevel=0.3, seed=10 + i, rough=0.5), "wood", (0.7 * lit, 0.66 * lit, 0.6 * lit)))
    return out


def rails_piece(tx, mats):
    clear_scene_objects()
    kinds = ["rock", "wood", "iron", "void"]
    parts = []
    # ballast: a low bed of gravel under the sleepers
    rng = np.random.RandomState(31)
    for i in range(26):
        x = (rng.rand() - 0.5) * 26
        z = -30 + rng.rand() * 52
        st = stone("g%d" % i, 1.0 + rng.rand() * 1.3, (x, -0.6, z), 300 + i, squash=0.45)
        paint_plain(st, (0.72, 0.7, 0.66))
        stamp(st, kinds, "rock")
        parts.append(st)
    for i, zz in enumerate(np.arange(-28.0, 26.0, 7.5)):
        last = zz > 18
        b = box("sl%d" % i, (26.0 if not last else 20.0, 1.8, 4.2), ((i % 3 - 1) * 0.8 + (3 if last else 0), 0, zz), rot=(0, (i * 53 % 9 - 4) * 1.3 + (14 if last else 0), 0), bevel=0.35, seed=20 + i, rough=0.6)
        paint_plain(b, (1.0, 0.96, 0.9) if i % 2 else (0.86, 0.82, 0.78))
        stamp(b, kinds, "wood")
        parts.append(b)
    # rails: the west one ends broken short, the east one bent up at its end
    for xr, z0, z1 in ((-8.0, -31.5, 14.0), (8.0, -31.5, 24.0)):
        b = box("r%.0f" % xr, (2.0, 2.4, z1 - z0), (xr, 1.6, (z0 + z1) / 2), segs=3)
        paint_plain(b, (0.8, 0.78, 0.76))
        stamp(b, kinds, "iron")
        parts.append(b)
    b = box("bent", (2.0, 2.2, 7.0), (8.0, 2.4, 26.5), rot=(-24, 0, 0))
    paint_plain(b, (0.85, 0.6, 0.45))
    stamp(b, kinds, "iron")
    parts.append(b)
    b = box("piece", (2.0, 2.0, 8.0), (-11.0, 0.6, 22.0), rot=(0, 28, 0))
    paint_plain(b, (0.85, 0.62, 0.5))
    stamp(b, kinds, "iron")
    parts.append(b)
    ob = join(parts, "mine_rails_3d")
    material_setup(ob, mats, kinds)
    return bake_and_export(ob, "mine_rails_3d", 512)


def cart_piece(tx, mats):
    clear_scene_objects()
    kinds = ["rock", "wood", "iron", "void"]
    parts = []
    L, Wd, H0, H1 = 26.0, 16.0, 5.0, 17.0     # length (x), width (z), the tub's bottom and rim
    # the tub: planks on four sides, a little flared, its bottom
    th = 1.6
    for side in (-1, 1):
        b = box("long%d" % side, (L, H1 - H0, th), (0, H0, side * (Wd / 2 - th / 2)), rot=(side * -8, 0, 0), bevel=0.3, seed=40 + side, rough=0.4, segs=2)
        paint_plain(b, (1.05, 1.0, 0.94))
        stamp(b, kinds, "wood")
        parts.append(b)
        b = box("end%d" % side, (th, H1 - H0, Wd - 1.0), (side * (L / 2 - th / 2), H0, 0), rot=(0, 0, side * 8), bevel=0.3, seed=44 + side, rough=0.4, segs=2)
        paint_plain(b, (0.95, 0.9, 0.85))
        stamp(b, kinds, "wood")
        parts.append(b)
    b = box("bottom", (L - 1, 1.6, Wd - 1), (0, H0, 0))
    paint_plain(b, (0.8, 0.76, 0.7))
    stamp(b, kinds, "wood")
    parts.append(b)
    # iron bands round the tub and its rim
    for x in (-L / 2 + 3.5, L / 2 - 3.5):
        for side in (-1, 1):
            b = box("band", (2.2, H1 - H0 + 0.6, 0.8), (x, H0 - 0.2, side * (Wd / 2 + 0.25)), rot=(side * -8, 0, 0))
            paint_plain(b, (0.9, 0.9, 0.92))
            stamp(b, kinds, "iron")
            parts.append(b)
    for side in (-1, 1):
        b = box("rim", (L - 1.0, 1.2, 1.2), (0, H1 - 0.4, side * (Wd / 2 + 0.8)))
        paint_plain(b, (1.1, 1.1, 1.12))
        stamp(b, kinds, "iron")
        parts.append(b)
    # wheels and axles
    for x in (-L / 2 + 6, L / 2 - 6):
        for side in (-1, 1):
            c = cylinder("wheel", 3.6, 1.8, (x, 3.6, side * (Wd / 2 - 1.0)), axis="z", segs=14)
            paint_plain(c, (0.8, 0.8, 0.84))
            stamp(c, kinds, "iron")
            parts.append(c)
        c = cylinder("axle", 0.9, Wd, (x, 3.6, 0), axis="z", segs=6)
        paint_plain(c, (0.6, 0.6, 0.64))
        stamp(c, kinds, "iron")
        parts.append(c)
    # the ore heaped in it
    rng = np.random.RandomState(77)
    for i in range(22):
        x = (rng.rand() - 0.5) * (L - 7)
        z = (rng.rand() - 0.5) * (Wd - 6)
        hgt = H1 - 3.5 + 4.0 * (1 - (2 * x / L) ** 2) * rng.rand()
        st = stone("ore%d" % i, 1.8 + rng.rand() * 1.6, (x, hgt, z), 700 + i, squash=0.7)
        gold = rng.rand() < 0.18
        paint_plain(st, (1.25, 1.0, 0.45) if gold else (0.62, 0.6, 0.58) if i % 2 else (0.75, 0.7, 0.64))
        stamp(st, kinds, "rock")
        parts.append(st)
    ob = join(parts, "ore_cart_3d")
    material_setup(ob, mats, kinds)
    return bake_and_export(ob, "ore_cart_3d", 512)


def main():
    os.makedirs(OUT, exist_ok=True)
    clear()
    tx = textures()
    mats = {
        "rock": rock_material(tx),
        "wood": wood_material(tx),
        "iron": flat_material("iron", (0.30, 0.30, 0.32), 0.35, tx),
        "void": flat_material("void", (0.012, 0.011, 0.01), 0.0, tx),
    }
    pieces = {
        "mine_mouth_3d": lambda: build_rock_piece("mine_mouth_3d", Rock(96, 64, 72, 11, lean=3.5, talus=9.0, mouth=True), tx, mats, mouth_extra, rubble_n=12, target=3600),
        "mountain_foot_low_3d": lambda: build_rock_piece("mountain_foot_low_3d", Rock(128, 64, 36, 101, crest=0.72, lean=2.5, talus=9.0), tx, mats, rubble_n=16, target=3000),
        "mountain_foot_mid_3d": lambda: build_rock_piece("mountain_foot_mid_3d", Rock(128, 64, 56, 102, crest=0.78, lean=3.5, talus=10.0), tx, mats, rubble_n=14, target=3400),
        "mountain_foot_high_3d": lambda: build_rock_piece("mountain_foot_high_3d", Rock(96, 64, 92, 103, crest=0.9, lean=4.5, talus=11.0, rise=1.5, plateau=1.05, lump=0.8, flank=0.3), tx, mats, rubble_n=12, target=3600),
        "mine_rails_3d": lambda: rails_piece(tx, mats),
        "ore_cart_3d": lambda: cart_piece(tx, mats),
    }
    report = {}
    rp = os.path.join(OUT, "report.json")
    if ONLY and os.path.exists(rp):
        report = json.load(open(rp))
    for name, make in pieces.items():
        if ONLY and name not in ONLY:
            continue
        report[name] = make()
    with open(rp, "w") as f:
        json.dump(report, f, indent=1, sort_keys=True)


main()
