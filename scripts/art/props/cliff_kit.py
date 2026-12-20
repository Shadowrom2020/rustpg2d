"""The cliff and mountain kit: rock faces to place along a line, mountains for a map's far borders, low hills.

  blender -b --factory-startup -P scripts/art/props/cliff_kit.py -- LIBRARY OUT_DIR [MODEL...]

LIBRARY is the starter library (`assets/starter_library`; the rock is painted with the *Boulder*'s own texture, as the
mountain's foot is). It builds on `mountain_foot.py` (its density fields' helpers, surface nets, the bake in Cycles with
the grain projected from three sides *by world size*, so the texture is as fine on a steep face as on a ledge and there is
no stretching): this file is read as a module, without its `main`.

Writes OUT_DIR/<model>.glb and OUT_DIR/cliff_kit_report.json (each model's height, size and triangles, for its model
definition and the props' hitboxes). The same bytes each run (fixed seeds).

Pieces (game px; x east, y up, z south, the origin the middle of the footprint on the ground; a piece faces south, the
editor turns it to the line it is placed along: `map.along prop ID X1 Y1 X2 Y2`):
- `cliff_a_3d`, `cliff_b_3d`, `cliff_c_3d`: a rock face 64 px long (the hitbox: 64 x 24) and 93 to 99 high, three variants whose
  beds, joints and ledges differ. Their ends (the model reaches 8 px past the hitbox on each side) are the same plain
  section in all, so any two meet as one face; the pieces overlap by 16 px when placed a hitbox length apart.
- `cliff_low_3d`: the same face, 49 high, for a step in the row or a low ledge.
- `cliff_end_3d`: the face's end: it tapers off to the ground at its east end (turn 180 degrees and put it at the other
  end of a row, or mirror it).
- `cliff_corner_3d`: a pillar of rock 44 across (hitbox 40 x 40), 93 high, for the outside of a corner of two rows (they
  meet at their middles and leave a wedge open there).
- `mountain_ridge_a_3d`, `_b_3d`, `_c_3d` (with snow on the crest): a mountain side 128 px long, 112 deep and 176 to 238 high,
  rising from its south edge to a crest at the north, with a few cone pines on its slopes; the ends are the same plain section
  too (the model reaches 12 px past the hitbox on each side).
- `mountain_peak_3d`: a peak 128 x 128 and 232 high with snow, for the corner where two borders meet.
- `hill_a_3d`, `hill_b_3d`: a low hill 128 px long and 80 deep, about 50 high, grassy, for the near sides of a map (low enough that
  a hero behind one is hardly covered: a prop that covers a hero is drawn see-through, and nothing in a prop's definition
  turns that off).

Put the files into the example and the starter library through the editor (`write_asset`, `upsert_def` of the model
definitions with the printed heights and of the props), then `library_send` the props with `replace`, and write the
starter history.
"""
import json
import math
import os
import sys

_here = os.path.dirname(os.path.abspath(__file__))
_src = open(os.path.join(_here, "mountain_foot.py")).read().split("\ndef main():")[0]
exec(compile(_src, os.path.join(_here, "mountain_foot.py"), "exec"), globals())   # helpers, `argv`, `LIB`, `OUT`, `ONLY`

HEAD = 0.0


def smin(a, b, k):
    return -smax(-a, -b, k)


# ------------------------------------------------------------------ the fields


class Face:
    """A rock face along x: its front toward the south (+z)."""

    def __init__(self, top, seed, hx=40.0, face=8.0, back=-14.0, taper=False, beds=(15.0, 8.0), rough=1.0):
        self.top, self.seed, self.hx, self.face, self.back = top, seed, hx, face, back
        self.taper, self.beds, self.rough = taper, beds, rough


def face_field(c, X, Y, Z):
    s, top = c.seed, c.top
    ax = np.abs(X)
    env = 1.0 - smoothstep(c.hx - 20.0, c.hx - 4.0, ax)         # 1 in the middle, 0 at the ends: the ends are all alike
    amp = 0.18 + 0.82 * env
    # beds: horizontal layers, wavy and of changing thickness, each one set back or forward a little
    yb = Y + 0.05 * X + 9.0 * (fbm3(X / 38.0, Y / 24.0, 0.0, s + 3) - 0.5)
    step = c.beds[0] + c.beds[1] * fbm3(X / 90.0, Y / 70.0, 0.0, s + 4)
    k = yb / step
    kf = np.floor(k)
    fr = k - kf
    bed = (_hash(kf.astype(np.int64), np.zeros(kf.shape, np.int64), np.zeros(kf.shape, np.int64), s + 5) - 0.5) * 8.0
    lip = 2.2 * smoothstep(0.5, 1.0, fr) - 1.0 * smoothstep(0.0, 0.25, fr)
    zf = c.face + amp * c.rough * (bed + lip + 15.0 * (fbm3(X / 34.0, Y / 34.0, 3.3, s + 1) - 0.5) + 2.6 * (noise3(X / 9.0, Y / 9.0, 1.7, s + 6) - 0.5))
    zf = zf - 0.07 * Y                                          # the face leans back
    tal = 6.0 * (1.0 - smoothstep(0.0, 15.0, Y)) ** 1.6 * (0.7 + amp * (0.9 * fbm3(X / 12.0, 0.0, 0.0, s + 7) - 0.45))
    zf = zf + tal
    # the top wanders (long waves; the ends stay at the plain height)
    top = c.top * (1.0 + 0.2 * amp * (fbm3(X / 45.0, 0.0, Z / 40.0, s + 2) - 0.5) * 2.0)
    if c.taper:
        t = smoothstep(c.hx - 36.0, c.hx - 2.0, X)              # the east end falls to the ground
        top = top * (1.0 - 0.9 * t) + 5.0 * t
        zf = zf - 9.0 * t
    F_face = zf - Z
    F_back = Z - (c.back + amp * (7.0 * (fbm3(X / 24.0, Y / 26.0, 7.7, s + 11) - 0.5) * 2.0 - 0.05 * Y))
    F_top = top - Y
    F_end = c.hx - ax
    F = smin(smin(F_face, F_back, 3.0), smin(F_top, F_end, 4.0 if not c.taper else 8.0), 5.0)
    # joints: the vertical clefts between blocks and a few horizontal ones, cut into the face
    f1, f2, cid = voronoi2(X + 0.12 * Y, Y * 0.2 + 0.0 * Z, 25.0, s + 8)
    F = F - amp * 4.2 * np.exp(-((f2 - f1) / 1.8) ** 2) * smoothstep(3.0, 12.0, Y)
    F = F + amp * (2.6 * (fbm3(X / 7.0, Y / 7.0, Z / 7.0, s + 9) - 0.5) + 1.0 * (noise3(X / 3.0, Y / 3.0, Z / 3.0, s + 10) - 0.5))
    return F


class Pillar:
    def __init__(self, top, seed, radius=16.0):
        self.top, self.seed, self.radius = top, seed, radius


def pillar_field(c, X, Y, Z):
    s = c.seed
    r = np.hypot(X, Z)
    ang = np.arctan2(Z, X)
    yb = Y + 8.0 * (fbm3(X / 30.0, Y / 22.0, Z / 30.0, s + 3) - 0.5)
    step = 12.0 + 5.0 * fbm3(X / 40.0, 0.0, Z / 40.0, s + 4)
    k = yb / step
    kf = np.floor(k)
    fr = k - kf
    bed = (_hash(kf.astype(np.int64), np.zeros(kf.shape, np.int64), np.zeros(kf.shape, np.int64), s + 5) - 0.5) * 5.0
    R = c.radius + bed + 2.2 * smoothstep(0.5, 1.0, fr) + 7.0 * (fbm3(X / 22.0, Y / 24.0, Z / 22.0, s + 1) - 0.5) * 2.0 - 0.06 * Y
    R = R + 4.0 * (1.0 - smoothstep(0.0, 14.0, Y)) ** 1.6
    top = c.top * (0.92 + 0.12 * fbm3(X / 20.0, 0.0, Z / 20.0, s + 2))
    F = smin(R - r, top - Y, 6.0)
    f1, f2, cid = voronoi2(X + Z * 0.3, Y * 0.62 + Z * 0.0, 22.0, s + 8)
    f3, f4, _ = voronoi2(Z - X * 0.3, Y * 0.62, 22.0, s + 18)
    F = F - 3.0 * (np.exp(-((f2 - f1) / 1.6) ** 2) + np.exp(-((f4 - f3) / 1.6) ** 2)) * smoothstep(3.0, 12.0, Y)
    F = F + 2.6 * (fbm3(X / 7.0, Y / 7.0, Z / 7.0, s + 9) - 0.5) + 1.0 * (noise3(X / 3.0, Y / 3.0, Z / 3.0, s + 10) - 0.5)
    return F


class Mass:
    """A mountain side, a peak or a hill, long along x; the south edge at z = +d/2."""

    def __init__(self, top, seed, kind="ridge", hx=76.0, d=112.0, crest=0.78, rise=1.35, lump=0.5, gully=0.35, snow=False, pines=0, warp=14.0, step=22.0, talus=12.0, grass=0.0):
        self.top, self.seed, self.kind, self.hx, self.d = top, seed, kind, hx, d
        self.crest, self.rise, self.lump, self.gully, self.snow, self.pines = crest, rise, lump, gully, snow, pines
        self.warp, self.step, self.talus, self.grass = warp, step, talus, grass


def mass_field(m, X, Y, Z):
    s, T, d = m.seed, m.top, m.d
    ax = np.abs(X)
    env = 1.0 - smoothstep(m.hx - 26.0, m.hx - 8.0, ax)
    amp = 0.2 + 0.8 * env
    wx = amp * m.warp * (fbm3(X / 40.0, Y / 40.0, Z / 40.0, s + 1) - 0.5) * 2.0
    wz = amp * m.warp * (fbm3(X / 40.0 + 9.1, Y / 40.0, Z / 40.0, s + 2) - 0.5) * 2.0
    xs, zs = X + wx, Z + wz
    sn = (d / 2 - zs) / d                                        # 0 at the south edge, 1 at the north edge
    if m.kind == "peak":
        r = np.hypot(xs / 1.0, zs / 1.0)
        u = np.clip(1.0 - r / (d * 0.5 + 6.0), 0.0, 1.0)
        prof = u ** m.rise
        lumps = 1.0 - m.lump / 2 + m.lump * fbm3(xs / 46.0, 0.0, zs / 46.0, s + 4)
        H = T * np.minimum(1.0, 1.25 * prof) * (0.8 + 0.2 * lumps)
        # a spur or two: ridges running down from the top
        ang = np.arctan2(zs, xs)
        spurs = 0.78 + 0.22 * np.cos(ang * 3.0 + 1.5 * fbm3(xs / 60.0, 0.0, zs / 60.0, s + 11)) * (1.0 - u * 0.4)
        H = H * np.where(u > 0.0, spurs, 1.0)
    elif m.kind == "hill":
        prof = np.clip(1.0 - ((sn - 0.5) / 0.5) ** 2, 0.0, 1.0) ** m.rise
        lumps = 1.0 - m.lump / 2 + m.lump * fbm3(xs / 50.0, 0.0, zs / 50.0, s + 4)
        H = T * prof * (0.75 + 0.25 * lumps * (0.3 + 0.7 * amp) + 0.0)
    else:
        along = smoothstep(0.0, m.crest, sn) ** m.rise
        back = 1.0 - smoothstep(m.crest, m.crest + 0.26, sn)
        # the crest wanders; gullies run down the fall line
        crest_h = 0.72 + 0.28 * (0.3 + 0.7 * amp) * fbm3(xs / 70.0, 0.0, zs / 90.0, s + 4) / 0.6
        gul = 1.0 - m.gully * amp * smoothstep(0.35, 0.75, fbm3(xs / 17.0 + 0.1 * zs, 0.0, zs / 85.0, s + 3)) * smoothstep(0.1, 0.5, sn)
        H = T * np.minimum(1.0, 1.08 * along * crest_h) * gul * back
    # beds: the height in steps, softened, their lines wavy
    step = m.step + 8.0 * fbm3(xs / 90.0, 0.0, zs / 90.0, s + 5)
    k = (H + 9.0 * (fbm3(xs / 34.0, 0.0, zs / 34.0, s + 12) - 0.5)) / step
    fr = k - np.floor(k)
    stairs = (np.floor(k) + smoothstep(0.55, 0.97, fr)) * step
    H = H * 0.62 + stairs * 0.38 if m.kind != "hill" else H
    F = H - Y - 1.5
    # blocks and clefts
    f1, f2, cid = voronoi2(xs + 0.3 * Y, zs * 1.3 + 0.15 * Y, 40.0, s + 6)
    F = F - 7.0 * np.exp(-((f2 - f1) / 3.2) ** 2) * smoothstep(8.0, 30.0, Y) * (1.0 - smoothstep(0.8, 1.0, Y / T)) * (0.0 if m.kind == "hill" else 1.0)
    near = smoothstep(-1.0, 4.0, H)
    rr = 0.5 if m.kind == "hill" else 1.0
    F = F + near * rr * (5.0 * (fbm3(X / 16.0, Y / 16.0, Z / 16.0, s + 7) - 0.5) + 1.6 * (noise3(X / 5.0, Y / 5.0, Z / 5.0, s + 8) - 0.5))
    # a scree apron along the south foot
    if m.talus > 0 and m.kind != "peak":
        apron = smoothstep(-0.08, 0.2, sn) * (1.0 - smoothstep(m.crest * 0.7, m.crest, sn)) * m.talus
        apron = apron * (0.55 + 0.9 * fbm3(xs / 20.0, 0, zs / 20.0, s + 9))
        Ft = apron - Y - 1.0
        F = smax(F, Ft, 4.0)
    return F


# ------------------------------------------------------------------ meshes


def mass_mesh(fn, c, xr, top, zr, h, target, smooth_n=2, drop=400):
    xs = np.arange(-xr, xr + h, h)
    ys = np.arange(-2 * h, top * 1.25 + 12, h)
    zs = np.arange(zr[0], zr[1] + h, h)
    X, Y, Z = np.meshgrid(xs, ys, zs, indexing="ij")
    F = fn(c, X, Y, Z)
    ground = np.searchsorted(ys, 0.0)
    F[:, :ground, :] = np.repeat(F[:, ground:ground + 1, :], ground, axis=1)
    F[0], F[-1], F[:, -1], F[:, :, 0], F[:, :, -1] = -1, -1, -1, -1, -1
    v, q = surface_nets(F, np.array([xs[0], ys[0], zs[0]]), h)
    ob = mesh_object("rock", v, q)
    outward(ob)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bad = [f for f in bm.faces if max(vv.co.z for vv in f.verts) < -0.5]
    bmesh.ops.delete(bm, geom=bad, context="FACES")
    loose = [vv for vv in bm.verts if not vv.link_faces]
    bmesh.ops.delete(bm, geom=loose, context="VERTS")
    bm.to_mesh(ob.data)
    bm.free()
    drop_islands(ob, drop)
    smooth(ob, smooth_n, 0.4)
    reduce(ob, target)
    for vv in ob.data.vertices:
        if vv.co.z < 0:
            vv.co.z = min(vv.co.z, -0.3)
    return ob


# ------------------------------------------------------------------ the paint


class Look:
    """What the paint needs of a piece."""

    def __init__(self, top, seed, d, snow=False, grass=0.0, dark_north=True, gain=1.0):
        self.top, self.seed, self.d, self.snow, self.grass, self.dark_north, self.gain = top, seed, d, snow, grass, dark_north, gain
        self.mouth = False


def paint(ob, L):
    me = ob.data
    p, n = vert_arrays(me)
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    s = L.seed
    up = np.clip(y / max(L.top, 1.0), 0, 1)
    north = np.clip((L.d / 2 - z) / (L.d + 20.0), 0, 1) if L.dark_north else 0.0 * y
    dark = ROCK_GAIN * L.gain * (1.0 - 0.45 * smoothstep(0.1, 1.0, north * 0.6 + up * 0.5))
    bed = fbm3(x * 0.0 + 3.0, y / 9.0 + 0.05 * x, z * 0.0, s + 20, 2)
    warm = np.stack([1.07 + 0.14 * (bed - 0.5), 1.0 + 0.02 * (bed - 0.5), 0.86 - 0.12 * (bed - 0.5)], 1)
    stain = smoothstep(0.7, 0.9, fbm3(x / 11.0, y / 50.0, z / 11.0, s + 21)) * 0.4
    _, _, cid = voronoi2(x + 0.3 * y, z * 1.3 + 0.15 * y, 24.0, s + 6)
    block = 0.92 + 0.16 * cid
    streak = 0.82 + 0.18 * smoothstep(0.25, 0.65, fbm3(x / 4.0, y / 55.0, z / 4.0, s + 25))
    tint = warm * (dark * block * streak)[:, None]
    tint = tint * (1 - stain[:, None]) + stain[:, None] * np.array([0.62, 0.48, 0.36]) * dark[:, None]
    sky = smoothstep(0.25, 0.7, n[:, 1])
    moss = sky * (0.35 + 0.65 * fbm3(x / 18.0, y / 18.0, z / 18.0, s + 22)) * (1.05 - 0.55 * up)
    side_moss = smoothstep(0.1, 0.45, n[:, 1]) * smoothstep(0.62, 0.78, fbm3(x / 10.0, y / 10.0, z / 10.0, s + 23)) * 0.8
    moss = np.maximum(moss, side_moss)
    floor = smoothstep(0.82, 0.96, n[:, 1]) * smoothstep(0.45, 0.7, fbm3(x / 24.0, y / 24.0, z / 24.0, s + 24))
    floor = np.maximum(floor, 1.0 - smoothstep(0.5, 3.5, y))
    if L.grass > 0:
        g = smoothstep(0.55, 0.85, n[:, 1]) * (0.6 + 0.6 * fbm3(x / 20.0, y / 20.0, z / 20.0, s + 26))
        floor = np.maximum(floor, np.clip(g * L.grass, 0, 1))
        moss = np.maximum(moss, 0.5 * floor)
    if L.snow:
        # snow on the upper parts that face the sky, the line wandering with the noise
        line = 0.66 + 0.1 * (fbm3(x / 26.0, y / 26.0, z / 26.0, s + 27) - 0.5)
        sn_ = smoothstep(line, line + 0.12, up) * smoothstep(0.1, 0.5, n[:, 1] + 0.3 * (fbm3(x / 9.0, y / 9.0, z / 9.0, s + 28) - 0.5))
        sn_ = np.clip(sn_ * 1.1, 0, 1)
        white = np.array([3.2, 3.3, 3.55])
        tint = tint * (1 - sn_[:, None]) + sn_[:, None] * white
        moss = moss * (1 - sn_)
        floor = floor * (1 - sn_)
    set_color_attr(me, "tint", np.clip(tint, 0, 4))
    set_color_attr(me, "mask", np.stack([np.clip(moss, 0, 1), np.clip(floor, 0, 1), np.zeros_like(y)], 1))


def pine_mesh(name, x, z, y0, h, r, seed):
    """A cone pine (two closed cones, the upper one smaller) standing at (x, y0, z), as an object."""
    rng = np.random.RandomState(seed)
    segs = 7
    verts, faces = [], []
    rot = rng.rand() * 6.28
    for (dy, rr, hh) in ((0.0, r, h * 0.62), (h * 0.36, r * 0.68, h * 0.64)):
        base = len(verts)
        for k in range(segs):
            a = rot + 2 * math.pi * k / segs
            verts.append((x + math.cos(a) * rr, y0 + dy, z + math.sin(a) * rr))
        verts.append((x, y0 + dy + hh, z))
        tip = base + segs
        for k in range(segs):
            faces.append((base + k, base + (k + 1) % segs, tip))
        faces.append(tuple(base + k for k in range(segs)))
    ob = mesh_object(name, np.array(verts), faces)
    # (the two cones are made with one winding: `outward` turns both by the sign of the volume)
    outward(ob)
    return ob


def scatter_pines(rock, m, count, seed):
    """Cone pines on the gentler slopes of the rock (where it faces the sky enough, between the foot and the tree line)."""
    rng = np.random.RandomState(seed)
    me = rock.data
    p, n = vert_arrays(me)
    sel = np.where((n[:, 1] > 0.5) & (p[:, 1] > 5.0) & (p[:, 1] < m.top * 0.58) & (np.abs(p[:, 0]) < m.hx - 16.0) & (p[:, 2] > -m.d / 2 + 10.0))[0]
    out = []
    taken = []
    rng.shuffle(sel)
    for i in sel:
        if len(out) >= count:
            break
        q = p[i]
        if any(np.hypot(q[0] - t[0], q[2] - t[2]) < 13.0 for t in taken):
            continue
        # fewer high up
        if rng.rand() > 1.0 - 0.8 * q[1] / (m.top * 0.58):
            continue
        h = 26.0 + rng.rand() * 20.0 - 10.0 * q[1] / m.top
        r = 7.0 + rng.rand() * 3.0
        taken.append(q)
        out.append(pine_mesh("pine%d" % len(out), q[0], q[2], q[1] - 3.0, h, r, seed * 31 + len(out)))
    return out


def pine_paint(ob, seed):
    me = ob.data
    p, n = vert_arrays(me)
    rng = np.random.RandomState(seed)
    k = 0.7 + 0.5 * rng.rand()
    up = np.clip((p[:, 1] - p[:, 1].min()) / max(p[:, 1].max() - p[:, 1].min(), 1.0), 0, 1)
    col = np.stack([0.42 + 0.25 * up, 0.62 + 0.2 * up, 0.38 + 0.1 * up], 1) * k * 0.85
    set_color_attr(me, "tint", col)
    set_color_attr(me, "mask", np.zeros((len(p), 3)))


def pine_material(tx):
    mat = bpy.data.materials.new("pine")
    nt, N, L = nodes_for(mat)
    coord = N.new("ShaderNodeTexCoord").outputs["Object"]
    g = tri_tex(nt, tx["grain"], 1 / 14.0, 0.3, coord)
    col = mix(nt, (0.10, 0.19, 0.09, 1.0), g, 0.35, "OVERLAY")
    tint = attr(nt, "tint").outputs["Color"]
    col = mix(nt, col, tint, 1.0, "MULTIPLY")
    finish(nt, col, 5.0, 1.0)
    return mat


# ------------------------------------------------------------------ the pieces


def build(name, fn, c, look, mats, xr, zr, h, target, pines=0, smooth_n=2):
    clear_scene_objects()
    kinds = ["rock", "pine"]
    rock = mass_mesh(fn, c, xr, look.top, zr, h, target, smooth_n)
    paint(rock, look)
    stamp(rock, kinds, "rock")
    parts = [rock]
    if pines:
        for k, pn in enumerate(scatter_pines(rock, c, pines, look.seed)):
            pine_paint(pn, look.seed + k)
            stamp(pn, kinds, "pine")
            parts.append(pn)
    ob = join(parts, name)
    material_setup(ob, mats, kinds)
    return bake_and_export(ob, name, tex_size=BAKE.get(name, TEX))


BAKE = {}


def main_kit():
    os.makedirs(OUT, exist_ok=True)
    clear()
    tx = textures()
    mats = {"rock": rock_material(tx), "pine": pine_material(tx)}

    def cliff(name, top, seed, **kw):
        c = Face(top, seed, **kw)
        L = Look(top, seed, 28.0, dark_north=False)
        return lambda: build(name, face_field, c, L, mats, 40.0 + 20.0, (-26.0, 36.0), 1.2, 2600)

    def mount(name, top, seed, snow=False, pines=0, hx=76.0, d=112.0, kind="ridge", target=6500, h=3.0, **kw):
        m = Mass(top, seed, kind=kind, hx=hx, d=d, snow=snow, pines=pines, **kw)
        L = Look(top, seed, d, snow=snow, grass=kw.get("grass", 0.0), dark_north=(kind == "ridge"), gain=0.86 if kind != "hill" else 0.95)
        BAKE[name] = 2048 if top > 100 else 1024
        return lambda: build(name, mass_field, m, L, mats, hx + 18.0, (-d / 2 - 20.0, d / 2 + 24.0), h, target, pines)

    def corner(name, top, seed):
        c = Pillar(top, seed)
        L = Look(top, seed, 28.0, dark_north=False)
        return lambda: build(name, pillar_field, c, L, mats, 34.0, (-34.0, 34.0), 1.2, 2200)

    pieces = {
        "cliff_a_3d": cliff("cliff_a_3d", 88.0, 201),
        "cliff_b_3d": cliff("cliff_b_3d", 88.0, 202, beds=(12.0, 8.0)),
        "cliff_c_3d": cliff("cliff_c_3d", 88.0, 203, beds=(19.0, 7.0), rough=1.2),
        "cliff_low_3d": cliff("cliff_low_3d", 46.0, 204, beds=(9.0, 5.0)),
        "cliff_end_3d": cliff("cliff_end_3d", 88.0, 205, taper=True),
        "cliff_corner_3d": corner("cliff_corner_3d", 92.0, 206),
        "mountain_ridge_a_3d": mount("mountain_ridge_a_3d", 210.0, 301, pines=22, crest=0.78),
        "mountain_ridge_b_3d": mount("mountain_ridge_b_3d", 190.0, 302, pines=26, crest=0.7, rise=1.2, gully=0.45),
        "mountain_ridge_c_3d": mount("mountain_ridge_c_3d", 240.0, 303, snow=True, pines=18, crest=0.82, rise=1.5, gully=0.4),
        "mountain_peak_3d": mount("mountain_peak_3d", 260.0, 304, snow=True, pines=18, kind="peak", hx=64.0, d=128.0, rise=1.0, talus=0.0),
        "hill_a_3d": mount("hill_a_3d", 38.0, 401, kind="hill", pines=6, d=80.0, rise=0.9, lump=0.45, grass=1.0, talus=0.0, h=1.6, target=2800),
        "hill_b_3d": mount("hill_b_3d", 34.0, 402, kind="hill", pines=3, d=80.0, rise=1.1, lump=0.7, grass=0.9, talus=0.0, h=1.6, target=2800),
    }
    report = {}
    rp = os.path.join(OUT, "cliff_kit_report.json")
    if ONLY and os.path.exists(rp):
        report = json.load(open(rp))
    for name, make in pieces.items():
        if ONLY and name not in ONLY:
            continue
        report[name] = make()
    with open(rp, "w") as f:
        json.dump(report, f, indent=1, sort_keys=True)


main_kit()
