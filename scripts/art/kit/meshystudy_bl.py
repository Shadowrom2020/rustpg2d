"""blender -b -P meshystudy_bl.py -- JOB.json: the look study of hair, beards and headwear on a Meshy head (stage 1, pictures only).

Each item of the job becomes a static GLB in the head's place (no bones: the study's pictures show the rest pose), in the kit's colours:
- hair, method "locks" (A): sculpted masses. Locks are tubes laid over the skull (rays from the head's middle find the scalp) from a parting
  (or, for the ponytail, from the hairline to the tie) to a designed hairline: an edge per azimuth (`hairline`) that keeps the ear free or,
  for long hair, passes over it on purpose. A thin base shell under them closes the gaps, a rim tube along the hairline gives it a clean
  edge; all are joined by a voxel remesh, so the grooves between the locks stay as the hair's strands.
- hair / beard, method "ref" (B): the hair and the beard of the split Meshy dwarf (`split`: its parts, read only) carried onto the head by
  its landmarks (crown, back of the skull, the skull's width; the chin, the mouth, the jaw's width), pushed out of the skin by an even gap
  and cut or gathered into the style.
- beard, method "mask" (A): a shell grown from the face's skin where a beard grows (jaw and cheeks under a cheek line, under the chin, a
  clean edge under the lower lip, the mouth free), thicker at the chin; the long beard adds a hanging volume; the moustache is a piece of
  its own over the upper lip.
- helmet ("kettle", "nasal"): a dome at an even gap over the skull, a rim (kettle hat) or a brow band and nasal bar with cheek plates.
- hood: a cowl at an even gap over the head and ears, down round the neck and over the shoulders (a cape's cone), its face opening framed
  by a turned-back rim, folds round the neck.
Model axes: x (the figure's left), y up, z forward; Blender's are x, -z, y. Everything is worked on K times larger and scaled back."""
import json
import math
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

job = json.load(open(sys.argv[sys.argv.index("--") + 1]))
sys.path.insert(0, job["kit"])
import smooth as SM  # noqa: E402
from figure import CLOTH, CLOTH_DARK, HAIR, LEATHER, METAL, METAL_DARK, TRIM  # noqa: E402

K = 10.0
SMOOTH_MAX = 100000             # the most vertices a remeshed piece keeps into the Laplacian smoothing (memory, see `finish`)


def B(p):
    """A model point as Blender's (x K)."""
    return Vector((p[0] * K, -p[2] * K, p[1] * K))


def Mo(v):
    return np.array([v.x / K, v.z / K, -v.y / K])


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def load_mesh(path, name):
    """A GLB's mesh as one object (x K), rest pose, its modifiers dropped."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == "MESH" and not o.name.startswith("Icosphere")]
    for o in meshes:
        for md in list(o.modifiers):
            o.modifiers.remove(md)
        o.data.transform(o.matrix_world)
        o.parent = None
        o.matrix_world = Matrix.Identity(4)
    for o in new:
        if o not in meshes:
            bpy.data.objects.remove(o, do_unlink=True)
    ob = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.select_all(action="DESELECT")
        for o in meshes:
            o.select_set(True)
        bpy.context.view_layer.objects.active = ob
        bpy.ops.object.join()
    ob.data.transform(Matrix.Scale(K, 4))
    ob.name = name
    return ob


class Head:
    """The head's surface (a BVH) and its landmarks (model units)."""

    def __init__(self, ob, land):
        self.ob = ob
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bm.transform(ob.matrix_world)
        self.tree = BVHTree.FromBMesh(bm)
        P = np.array([[v.co.x, v.co.z, -v.co.y] for v in bm.verts]) / K
        bm.free()
        self.P = P
        L = dict(land)
        self.x0, self.chin = L["x0"], L["chin"]
        self.crown = float(P[:, 1].max())
        self.H = self.crown - self.chin
        H = self.H
        rel = P[:, 0] - self.x0
        top = P[:, 1] > self.chin + .45 * H
        self.back = float(P[top & (np.abs(rel) < .1 * H), 2].min())
        self.front = float(P[(P[:, 1] > self.chin + .5 * H) & (np.abs(rel) < .1 * H), 2].max())           # the brow's front
        if L.get("front") is not None:
            self.front = L["front"]               # (a dragon's: its snout reaches over half the head's height, the brow is behind it)
        # the skull's half width at the temples (no ears: above them)
        tb = P[:, 1] > self.chin + .78 * H
        self.half = float(np.abs(rel[tb]).max())
        self.eye_y, self.mouth_y = L["eye_y"], L["mouth_y"]
        self.brow_y = L.get("brow_y", self.eye_y + .05 * H)
        # the ears: the outermost points at the ears' height, their top, lobe and depth
        eb = (P[:, 1] > self.chin + .25 * H) & (P[:, 1] < self.chin + .75 * H)
        w = np.abs(rel)
        wmax = float(w[eb].max())
        ear = eb & (w > max(self.half + .004, wmax - .03))
        self.ear_top = float(P[ear, 1].max()) if ear.any() else self.chin + .62 * H
        self.ear_low = float(P[ear, 1].min()) if ear.any() else self.chin + .38 * H
        self.ear_z = float(P[ear, 2].mean()) if ear.any() else (self.back + self.front) / 2
        self.ear_out = wmax
        self.C = np.array([self.x0, self.chin + .58 * H, (self.back + self.front) / 2 - .05 * H])

    def ray(self, o, d):
        hit = self.tree.ray_cast(B(o), Vector((d[0], -d[2], d[1])).normalized())
        return None if hit[0] is None else Mo(hit[0])

    def dir(self, az, el):
        return np.array([math.sin(az) * math.cos(el), math.sin(el), math.cos(az) * math.cos(el)])

    def surf(self, d):
        """The skull's surface along d from the middle: the first surface a ray from inside meets (ears and horns grow out of it and are
        not on the ray: hair, helmets and hoods follow the skull)."""
        d = np.asarray(d, float) / np.linalg.norm(d)
        hit = self.ray(self.C, d)
        return hit if hit is not None else self.C + d * .1

    def at(self, az, el, off=0.0):
        d = self.dir(az, el)
        p = self.surf(d)
        n = self.normal(p)
        return p + n * off

    def normal(self, p):
        loc, nrm, _, _ = self.tree.find_nearest(B(p))
        return np.array([nrm.x, nrm.z, -nrm.y]) if nrm is not None else (p - self.C) / np.linalg.norm(p - self.C)

    def el_at_height(self, az, y):
        """The elevation at an azimuth whose surface point lies at height y (searched from below)."""
        lo, hi = -1.2, 1.5
        for _ in range(28):
            mid = (lo + hi) / 2
            if self.at(az, mid)[1] < y:
                lo = mid
            else:
                hi = mid
        return (lo + hi) / 2

    def az_of(self, p):
        return math.atan2(p[0] - self.C[0], p[2] - self.C[2])


def tube(bm, pts, radii, seg=10, flat=None):
    """A closed tube (model points, a radius at each; `flat`: a normal per point, the tube squashed along it to that share)."""
    pts = [np.asarray(p, float) for p in pts]
    rings = []
    for q, (p, r) in enumerate(zip(pts, radii)):
        t = pts[min(q + 1, len(pts) - 1)] - pts[max(q - 1, 0)]
        t /= max(np.linalg.norm(t), 1e-9)
        if flat is not None:
            a = np.asarray(flat[q][0], float)
            a = a - t * (a @ t)
            a /= max(np.linalg.norm(a), 1e-9)
            sq = flat[q][1]
        else:
            a = np.cross(t, [0, 1.0, 0]) if abs(t[1]) < .9 else np.cross(t, [1.0, 0, 0])
            a /= np.linalg.norm(a)
            sq = 1.0
        b = np.cross(t, a)
        ring = []
        for i in range(seg):
            w = p + max(r, 1e-5) * (math.cos(2 * math.pi * i / seg) * a * sq + math.sin(2 * math.pi * i / seg) * b)
            ring.append(bm.verts.new(B(w)))
        rings.append(ring)
    for ra, rb in zip(rings, rings[1:]):
        for i in range(seg):
            bm.faces.new((ra[i], ra[(i + 1) % seg], rb[(i + 1) % seg], rb[i]))
    bm.faces.new(list(reversed(rings[0])))
    bm.faces.new(rings[-1])


def new_obj(name, bm):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def mem(tag):
    """The process's memory now (a line for the log: each step's cost is seen)."""
    rss = next((ln.split()[1] for ln in open("/proc/self/status") if ln.startswith("VmRSS")), "0")
    print(f"MEM {tag} {int(rss) / 1048576:.2f} GB", flush=True)


def thicken(ob, thickness):
    """A surface given a thickness inwards. Never with the even offset: on a decimated or pushed-out surface (faces of no area, vertices on
    one spot) it divides by the cosine of near right angles and throws vertices a hundred heads away (the reference hair once reached 30
    model units, and the remesh that followed took 23 GB)."""
    SM.apply(ob, "SOLIDIFY", thickness=thickness * K, offset=-1, use_even_offset=False)


def guard(ob, voxel):
    """Refuses a voxel remesh that would need more cells than a head piece ever does (a stray vertex far out, a spike, makes the box, and
    OpenVDB's memory with it, explode: a 23 GB Blender once)."""
    co = np.empty(len(ob.data.vertices) * 3)
    ob.data.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    if not np.isfinite(co).all():
        raise SystemExit(f"GUARD {ob.name}: vertices that are not finite")
    lo, hi = co.min(0), co.max(0)
    cells = float(np.prod((hi - lo) / voxel + 1))
    print("GUARD", ob.name, "box", ((hi - lo) / K).round(3).tolist(), "cells %.1fM" % (cells / 1e6), flush=True)
    if cells > 80e6 or ((hi - lo) / K > .7).any():
        raise SystemExit(f"GUARD {ob.name}: the box {((hi - lo) / K).round(3).tolist()} (model units) needs {cells / 1e6:.0f}M cells of {voxel / K}: refused")


def finish(ob, colour, voxel, smooth=4, faces=6000, extra=None):
    """Remeshed into one surface, smoothed a little, decimated, painted one colour (and `extra`: faces whose middle a test picks take
    another colour), exported."""
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    print("CURTAIN before", len(ob.data.vertices), flush=True)
    guard(ob, voxel * K)
    mem("before remesh")
    SM.apply(ob, "REMESH", mode="VOXEL", voxel_size=voxel * K)
    mem(f"remeshed {len(ob.data.vertices)}")
    # (the Laplacian smoothing's solver grows much faster than the mesh: 390,000 vertices took more than 6 GB, the 2.9 million a spiky
    # solidify once gave took 23 GB. Thinned to SMOOTH_MAX vertices first, it stays under 2 GB)
    if smooth and len(ob.data.vertices) > SMOOTH_MAX:
        SM.apply(ob, "DECIMATE", ratio=SMOOTH_MAX / len(ob.data.vertices))
        mem(f"thinned {len(ob.data.vertices)}")
    if smooth:
        SM.apply(ob, "LAPLACIANSMOOTH", lambda_factor=.8, iterations=smooth, use_volume_preserve=True, use_normalized=True)
        mem("smoothed")
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    # (crumbs: parts far smaller than the piece)
    bm.verts.ensure_lookup_table()
    seen, parts = set(), []
    for v in bm.verts:
        if v.index in seen:
            continue
        stack, part = [v], []
        seen.add(v.index)
        while stack:
            u_ = stack.pop()
            part.append(u_)
            for e in u_.link_edges:
                o = e.other_vert(u_)
                if o.index not in seen:
                    seen.add(o.index)
                    stack.append(o)
        parts.append(part)
    big = max(len(p_) for p_ in parts)
    print("CURTAIN parts", len(ob.data.vertices), sorted(len(p_) for p_ in parts)[-5:], flush=True)
    for p_ in parts:
        if len(p_) < .04 * big:
            bmesh.ops.delete(bm, geom=p_, context="VERTS")
    bm.to_mesh(ob.data)
    bm.free()
    if len(ob.data.polygons) > faces:
        SM.apply(ob, "DECIMATE", ratio=faces / len(ob.data.polygons))
    ob.data.materials.clear()
    names = [colour] + ([extra[0]] if extra else [])
    for nm in names:
        mt = bpy.data.materials.new(nm)
        c = [int(nm[i:i + 2], 16) / 255 for i in (1, 3, 5)]
        mt.diffuse_color = (c[0], c[1], c[2], 1)
        mt.use_nodes = True
        for nd in mt.node_tree.nodes:
            if nd.type == "BSDF_PRINCIPLED":
                nd.inputs["Base Color"].default_value = (c[0], c[1], c[2], 1)
        ob.data.materials.append(mt)
    if extra:
        for p in ob.data.polygons:
            if extra[1](Mo(p.center)):
                p.material_index = 1
    ob.data.transform(Matrix.Scale(1 / K, 4))
    ob.data.shade_smooth()
    return ob


def export(ob, path):
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_animations=False, export_texcoords=False)
    print("STUDY", path, len(ob.data.polygons), flush=True)


# ---------------------------------------------------------------- hair A: locks
def hairline(h, style):
    """The hairline's height (model y) by azimuth: a curve of key points (azimuth relative to the ear's, a share of the head's height)."""
    ae = abs(math.atan2(h.ear_out, h.ear_z - h.C[2]))
    t = lambda y: (y - h.chin) / h.H  # noqa: E731
    et, el = t(h.ear_top), t(h.ear_low)
    if style == "long":
        # (the scalp's locks end at the ears' top; from there the hair hangs as a curtain over the ears, `hair_locks`)
        keys = [(0, .80), (.45, .78), (ae - .55, .70), (ae - .3, et + .03), (math.pi, et + .03)]
    elif style == "ponytail":
        # (pulled back: no sideburn, the edge arcs over the ear)
        keys = [(0, .80), (.45, .775), (ae - .55, .68), (ae - .3, et + .04), (ae, et + .07), (ae + .38, et + .02), (ae + .62, .40), (2.5, .33), (math.pi, .31)]
    else:
        keys = [(0, .80), (.45, .775), (ae - .62, .70), (ae - .5, .52), (ae - .38, et + .02), (ae, et + .06), (ae + .38, et + .01), (ae + .62, .40),
                (2.5, .33), (math.pi, .31)]
    xs = [k[0] for k in keys]
    ys = [k[1] for k in keys]

    def y_of(az):
        a = abs((az + math.pi) % (2 * math.pi) - math.pi)
        return h.chin + h.H * float(np.interp(a, xs, ys))
    return y_of


def hair_locks(h, style, part=.3):
    bm = bmesh.new()
    y_of = hairline(h, style)
    H = h.H
    top_thick, edge_thick = .017 * H / .26, .0035
    # the base shell: the scalp above the hairline, thin, so no skin shows between the locks
    for az in np.linspace(-math.pi, math.pi, 73)[:-1]:
        pass
    shell = bmesh.new()
    shell.from_mesh(h.ob.data)
    bmesh.ops.subdivide_edges(shell, edges=shell.edges[:], cuts=2, use_grid_fill=True)
    bmesh.ops.triangulate(shell, faces=shell.faces[:])
    shell.normal_update()
    gone = [v for v in shell.verts if Mo(v.co)[1] < y_of(h.az_of(Mo(v.co))) - .004]
    bmesh.ops.delete(shell, geom=gone, context="VERTS")
    for v in shell.verts:
        v.co += v.normal * .0065 * K
    geom = bmesh.ops.solidify(shell, geom=shell.faces[:], thickness=-.0045 * K)
    me = bpy.data.meshes.new("shell")
    shell.to_mesh(me)
    shell.free()
    bm.from_mesh(me)
    if job.get("debug"):
        dbg = bpy.data.objects.new("shell", me.copy())
        bpy.context.scene.collection.objects.link(dbg)
        dbg.data.transform(Matrix.Scale(1 / K, 4))
        export(dbg, job["out"] + "/debug_shell.glb")
    # the parting (side, on the figure's left) or, for the ponytail, the tie at the back
    xp = h.x0 + part * h.half
    rim = []
    nl = 60
    for az in np.linspace(-math.pi, math.pi, nl + 1)[:-1]:
        y = y_of(az)
        el = h.el_at_height(az, y)
        rim.append((az, el, h.at(az, el, .0035)))
    # the rim: a tube along the hairline (a clean edge)
    pts = [r[2] for r in rim] + [rim[0][2]]
    if style != "long":
        tube(bm, pts, [.0042 if style != "ponytail" else .0036] * len(pts), seg=8)
    # the locks
    rng = np.random.default_rng(3)
    crown_el = 1.2
    whorl = np.array([h.x0 + .25 * h.half, h.crown - .06 * H, h.back + .32 * (h.front - h.back)])
    tie = np.array([h.x0, h.chin + .64 * H, h.back - .007])
    for i, (az, el_h, p_h) in enumerate(rim):
        for sub in (0,):
            if sub and i + 1 < len(rim):
                az = (az + rim[i + 1][0]) / 2 if abs(rim[i + 1][0] - az) < 1 else az
                el_h = h.el_at_height(az, y_of(az))
            a = abs(az)
            # where the lock starts: the parting (front and sides) or the whorl (the back); the ponytail's run from the hairline to the tie
            if style == "ponytail":
                start = h.at(az, el_h, .003)
                end = tie
            else:
                front = math.cos(az)
                if front > -.2:
                    s = (1 - front) / 1.2                                      # (0 at the front, 1 behind the ears)
                    zs = h.front - .06 * H - s * (h.front - h.back) * .55
                    start = np.array([xp, h.crown, zs])
                    start = h.surf(start - h.C) + h.normal(h.surf(start - h.C)) * .003
                else:
                    start = h.surf(whorl - h.C)
                end = h.at(az, el_h, .002)
            n = 18
            d0, d1 = start - h.C, end - h.C
            path, rad, flat = [], [], []
            for k in range(n):
                t = k / (n - 1)
                # (a slerp of the directions from the middle: the lock follows the skull's round)
                a0, a1 = d0 / np.linalg.norm(d0), d1 / np.linalg.norm(d1)
                om = math.acos(max(-1.0, min(1.0, float(a0 @ a1))))
                d = a0 if om < 1e-4 else (math.sin((1 - t) * om) * a0 + math.sin(t * om) * a1) / math.sin(om)
                if style == "ponytail" and t > .85:
                    q = end * 1.0
                    q = start + (end - start) * t if False else None
                p = h.surf(d)
                nrm = h.normal(p)
                thick = edge_thick + (top_thick - edge_thick) * (1 - t) ** 1.2
                r = (.0062 + .0018 * rng.random()) * (1 - .5 * t ** 2) * (H / .26)
                if style == "ponytail":
                    # (thin at the nape's edge, no shelf; fuller towards the tie)
                    thick = .0022 + .0045 * smoothstep(0, .35, t)
                    r *= .55 + .45 * smoothstep(0, .3, t)
                off = thick + r * .3
                path.append(p + nrm * off)
                rad.append(r)
                flat.append((nrm, .62))
            tube(bm, path, rad, seg=8, flat=flat)
    if style == "long":
        curtain(h, bm, y_of, rng)
    if style == "ponytail":
        # the tail: a bundle of locks from the tie down along the nape and the neck (resting on them, not standing off), full at the
        # tie and thinning to loose tips; the tie a leather band
        L = .19 * (H / .26)

        def back_at(y):
            hit = h.ray(np.array([tie[0], y, h.back - .3]), np.array([0, 0, 1.0]))
            return hit[2] if hit is not None else h.back
        for j in range(11):
            ang = 2 * math.pi * j / 11
            o = np.array([math.cos(ang), 0, math.sin(ang) * .8])
            pts, rr = [], []
            for k in range(16):
                t = k / 15
                y = tie[1] - L * t
                R = (.014 + .01 * math.sin(math.pi * min(1.0, t / .6)) * (1 - t)) * (1 - .55 * t ** 1.5)   # (the bundle: swelling under the tie)
                z = tie[2] + (back_at(y) - R * .8 - .002 - tie[2]) * smoothstep(0, .45, t)
                spread = 1 + .5 * smoothstep(.75, 1, t)                               # (the tips part a little)
                pts.append(np.array([tie[0], y, z]) + o * R * .55 * spread)
                rr.append(.009 * (1 - .8 * t ** 1.4) + .0008)
            tube(bm, pts, rr, seg=8)
        tie_bm = bmesh.new()
        tube(tie_bm, [tie + np.array([0, .006, .002]), tie + np.array([0, -.006, -.001])], [.0165, .0165], seg=16)
        tie_ob = new_obj("tie", tie_bm)
        finish(tie_ob, LEATHER, .001, smooth=2, faces=600)
        export(tie_ob, job["out"] + f"/{job['name']}_hair_A_ponytail_tie.glb")
    ob = new_obj("hair", bm)
    return finish(ob, HAIR, .0011, smooth=2, faces=9000)


def curtain(h, bm, y_of, rng):
    """Long hair below the scalp: one hanging sheet from the hairline down to the shoulders, at each azimuth as far out as the widest
    part of the head above it (hair falls from where it rests: over the ears, straight past the jaw), with shallow grooves between the
    locks and a jagged lower edge; open at the face (it frames the cheeks)."""
    H = h.H
    na, ny = 120, 40
    edge = math.acos(.42)                                                     # (the curtain's edge at the face, in front of the ears)
    azs = np.linspace(edge, 2 * math.pi - edge, na)

    def reach(az, y):
        d = np.array([math.sin(az), 0, math.cos(az)])
        o = np.array([h.C[0], y, h.C[2]])
        hit = h.ray(o + d * .4, -d)
        return float(np.hypot(hit[0] - h.C[0], hit[2] - h.C[2])) if hit is not None else 0.0
    nl = 38                                                                   # (locks around)
    lens = rng.random(nl + 2)
    tops, ends, faces_ = [], [], []
    for az in azs:
        back = max(0.0, -math.cos(az))
        face = smoothstep(edge + .55, edge, min(abs(az), abs(2 * math.pi - az)))   # (1 at the face's edge: shorter there, tucked in)
        li = int((az - edge) / (2 * math.pi - 2 * edge) * nl)
        tops.append(y_of(az) + .07)
        ends.append(h.chin - (.045 + .065 * back - .03 * face + .012 * (lens[li] - .5)) * H / .26)
        faces_.append(face)
    T = np.linspace(0, 1, ny)
    Y = np.array([[t0 + (t1 - t0) * t for t in T] for t0, t1 in zip(tops, ends)])
    # how far out the head reaches at each place, then hanging (the widest above carries down), then even round the head (a max
    # and a mean over neighbouring columns: the curtain bows over the ears instead of stepping out at them)
    Rh = np.array([[reach(az, y) for y in Y[i]] for i, az in enumerate(azs)])
    # (and from above: what stands out lower down, the ears, is met by a slope from higher up, not a step: the curtain leans out
    # towards it at 1 in 1.6)
    Rc = Rh.copy()
    for k in range(ny):
        below = Rh[:, k:] - (Y[:, k:k + 1] - Y[:, k:]) / 1.6
        Rc[:, k] = np.maximum(Rh[:, k], below.max(axis=1))
    Rh = np.maximum.accumulate(Rc, axis=1)
    w = 7
    pad = np.pad(Rh, ((w, w), (0, 0)), mode="edge")
    Rm = np.max([pad[k:k + na] for k in range(2 * w + 1)], axis=0)
    pad = np.pad(Rm, ((w, w), (0, 0)), mode="edge")
    Rs = np.mean([pad[k:k + na] for k in range(2 * w + 1)], axis=0)
    Rs = np.maximum(Rs, Rh)
    rows = []
    for i, az in enumerate(azs):
        d = np.array([math.sin(az), 0, math.cos(az)])
        g_ = .5 + .5 * math.cos(2 * math.pi * (az - edge) / (2 * math.pi - 2 * edge) * nl)
        col = []
        for k, t in enumerate(T):
            R = Rs[i, k] + (Rh[i, k] - Rs[i, k]) * faces_[i] * .6               # (tucked in at the face's edge)
            rr = R + .0055 + .01 * t ** 1.5 - .0022 * g_ * t ** .7 - .0045 * (1 - smoothstep(0, .15, t))
            col.append((np.array([h.C[0], Y[i, k], h.C[2]]) + d * rr, d))
        rows.append(col)
    # a closed sheet: the outside, the inside .0075 further in (thinner at the tips), joined round the edges
    outer = [[bm.verts.new(B(p)) for p, d in col] for col in rows]
    inner = [[bm.verts.new(B(p - d * .0075 * (1 - .5 * (k / (ny - 1)) ** 2))) for k, (p, d) in enumerate(col)] for col in rows]
    quad = lambda a, b, c, d: bm.faces.new((a, b, c, d))  # noqa: E731
    for i in range(na - 1):
        for k in range(ny - 1):
            quad(outer[i][k], outer[i][k + 1], outer[i + 1][k + 1], outer[i + 1][k])
            quad(inner[i][k], inner[i + 1][k], inner[i + 1][k + 1], inner[i][k + 1])
        for k in (0, ny - 1):
            a, b = (outer, inner) if k == 0 else (inner, outer)
            quad(a[i][k], a[i + 1][k], b[i + 1][k], b[i][k])
    for i in (0, na - 1):
        for k in range(ny - 1):
            a, b = (outer, inner) if i == 0 else (inner, outer)
            quad(a[i][k], b[i][k], b[i][k + 1], a[i][k + 1])


# ---------------------------------------------------------------- B: from the split Meshy dwarf
def ref_part(path, faces=40000):
    """A part of the split reference, its strands and shells already fused into solid masses (`bl_fuse.py` of the pilot's tools: thinned,
    then a coarse voxel remesh in the reference's units, its head about 1.05 high), thinned again."""
    ob = load_mesh(path, "ref")
    bpy.context.view_layer.objects.active = ob
    print("CURTAIN ref", len(ob.data.polygons), flush=True)
    if len(ob.data.polygons) > faces:
        bpy.context.view_layer.objects.active = ob
        SM.apply(ob, "DECIMATE", ratio=faces / len(ob.data.polygons))
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    P = np.array([[v.co.x, v.co.z, -v.co.y] for v in bm.verts]) / K
    bm.free()
    return ob, P


def push_out(h, ob, gap):
    """Every vertex of `ob` inside the head, or closer than `gap`, moved out along the head's normal to `gap`."""
    for v in ob.data.vertices:
        p = Mo(v.co)
        loc, nrm, _, dist = h.tree.find_nearest(B(p))
        if loc is None:
            continue
        q = Mo(loc)
        n = np.array([nrm.x, nrm.z, -nrm.y])
        inside = (p - q) @ n < 0
        d = dist / K
        if inside or d < gap:
            v.co = B(q + n * gap)


def hair_ref(h, style):
    sp = job["split"]
    ob, P = ref_part(sp["hair"])
    # its skull (the split's landmarks: the skull's top, the brow's front, the skull's half width at the temples, the head's height) onto the
    # head's; the hair's own thickness comes with it
    sc = h.H / sp["H"]
    sx = h.half / sp["half"]
    for v in ob.data.vertices:
        p = Mo(v.co)
        v.co = B(np.array([h.x0 + p[0] * sx, h.crown + (p[1] - sp["top"]) * sc, h.front + (p[2] - sp["front"]) * sc]))
    push_out(h, ob, .005)
    me = ob.data
    bm = bmesh.new()
    bm.from_mesh(me)
    if style == "short":
        # cut at the nape and over the ears; the edge closed
        cut = h.chin + .32 * h.H
        gone = [v for v in bm.verts if Mo(v.co)[1] < cut + .2 * max(0.0, math.cos(h.az_of(Mo(v.co)))) * h.H]
        bmesh.ops.delete(bm, geom=gone, context="VERTS")
    elif style == "ponytail":
        # the hair below the back of the skull gathered to the middle and tied
        tie_y = h.chin + .62 * h.H
        for v in bm.verts:
            p = Mo(v.co)
            if p[1] < tie_y:
                f = smoothstep(tie_y, tie_y - .08, p[1])
                p[0] = h.x0 + (p[0] - h.x0) * (1 - .78 * f)
                p[2] = p[2] + (h.back - .02 - p[2]) * .8 * f
                v.co = B(p)
        gone = [v for v in bm.verts if Mo(v.co)[1] < h.chin + .45 * h.H and math.cos(h.az_of(Mo(v.co))) > -.3]
        bmesh.ops.delete(bm, geom=gone, context="VERTS")
    bm.to_mesh(me)
    bm.free()
    # (the split part is a surface, open where it was cut from the head: given a thickness inwards it is a closed volume to remesh)
    bpy.context.view_layer.objects.active = ob
    thicken(ob, .005)
    return finish(ob, HAIR, .0012, smooth=3, faces=8000)


def beard_ref(h, style):
    sp = job["split"]
    ob, P = ref_part(sp["beard"])
    # its mouth and the brow's front onto the head's; its width by the skull's
    sc = h.H / sp["H"]
    sx = h.half / sp["half"]
    for v in ob.data.vertices:
        p = Mo(v.co)
        v.co = B(np.array([h.x0 + p[0] * sx, h.mouth_y + (p[1] - sp["mouth"]) * sc, h.front + (p[2] - sp["front"]) * sc]))
    push_out(h, ob, .004)
    if style == "short":
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        gone = [v for v in bm.verts if Mo(v.co)[1] < h.chin - .035]
        bmesh.ops.delete(bm, geom=gone, context="VERTS")
        bm.to_mesh(ob.data)
        bm.free()
    bpy.context.view_layer.objects.active = ob
    thicken(ob, .004)
    return finish(ob, HAIR, .0011, smooth=3, faces=7000)


# ---------------------------------------------------------------- beard A: grown from the face
def beard_mask(h, style, tusks=None):
    """A shell grown out of the face: a grid of rays from the head's middle over the jaw, the cheeks and under the chin; out along each
    ray by a thickness that a soft mask gives (the cheek line, the mouth left free with a clean edge under the lower lip, the tusks'
    roots), thicker at the chin. Where the mask is 0 the shell lies just under the skin, so the edge tapers into it."""
    mouth_y, chin = h.mouth_y, h.chin
    H = h.H
    cheek = mouth_y + .17 * H
    lips = min(.14 * H, .5 * h.half)

    def mask(p):
        x, y, z = p[0] - h.x0, p[1], p[2]
        az = abs(h.az_of(p))
        m = smoothstep(1.85, 1.6, az)                                           # (behind the jaw's angle: none on the neck's back)
        # the upper edge: over the upper lip at the front (the nose free), up the cheek, to the sideburn at the ear
        line = float(np.interp(az, [0, .32, .7, 1.75], [mouth_y + .05 * H, mouth_y + .07 * H, cheek, cheek + .2 * H]))
        m *= smoothstep(line + .002, line - .01, y)
        # the lower edge: a little under the chin at the front, along the jaw to its angle (not down the throat)
        low = float(np.interp(az, [0, .9, 1.6], [chin - .08 * H, chin - .03 * H, chin + .12 * H]))
        m *= smoothstep(low - .01, low + .004, y)
        # the ear free (the sideburn runs down in front of it)
        if h.ear_low - .012 < y < h.ear_top + .01:
            m *= smoothstep(1.42, 1.25, az)
        # the mouth free: an ellipse round the lips, a clean edge under the lower lip
        ex, ey = x / lips, (y - (mouth_y - .006 * H)) / (.05 * H)
        if z > h.C[2]:
            m *= smoothstep(.85, 1.15, math.hypot(ex, ey))
        if tusks:
            dt = min(np.linalg.norm(p - np.array(t)) for t in tusks)
            m *= smoothstep(.012, .02, dt)
        return m
    # (rays about 2 mm apart on the face: coarser, the mask's edges come out as stairs of the grid)
    azs = np.linspace(-1.95, 1.95, 180)
    els = np.linspace(-1.35, .45, 120)
    outer, inner = [], []
    bm = bmesh.new()
    for az in azs:
        co, ci = [], []
        for el in els:
            d = h.dir(az, el)
            p = h.surf(d)
            th = (.0035 + .006 * smoothstep(mouth_y, chin, p[1]) * (1.5 if style == "long" else 1)) * mask(p)
            co.append(bm.verts.new(B(p + d * (th - .0012))))
            ci.append(bm.verts.new(B(p - d * .0015)))
        outer.append(co)
        inner.append(ci)
    na, ne = len(azs), len(els)
    for i in range(na - 1):
        for k in range(ne - 1):
            bm.faces.new((outer[i][k], outer[i + 1][k], outer[i + 1][k + 1], outer[i][k + 1]))
            bm.faces.new((inner[i][k], inner[i][k + 1], inner[i + 1][k + 1], inner[i + 1][k]))
    for i in range(na - 1):
        for k, (a_, b_) in ((0, (outer, inner)), (ne - 1, (inner, outer))):
            bm.faces.new((a_[i][k], a_[i + 1][k], b_[i + 1][k], b_[i][k]))
    for i, (a_, b_) in ((0, (inner, outer)), (na - 1, (outer, inner))):
        for k in range(ne - 1):
            bm.faces.new((a_[i][k], a_[i][k + 1], b_[i][k + 1], b_[i][k]))
    if style == "long":
        # the hanging part: rings from under the chin down to the chest, narrowing to a point
        y0 = chin + .02
        cz = h.ray(np.array([h.x0, chin + .005, h.front + .2]), np.array([0, 0, -1.0]))
        cz = cz[2] if cz is not None else h.front - .04
        rings = []
        for k in range(12):
            t = k / 11
            y = y0 - t * .15 * (H / .26)
            hw = (.05 * (1 - t ** 1.6) * (1 + .15 * math.sin(math.pi * min(1, t * 2))) + .003) * (H / .26)
            hd = (.026 * (1 - .6 * t)) * (H / .26)
            zc = cz - hd * .8 - .004 * t
            rings.append([bm.verts.new(B(np.array([h.x0 + hw * math.cos(a), y - .012 * (1 - abs(math.cos(a))) * t, zc + hd * math.sin(a)]))) for a in np.linspace(0, 2 * math.pi, 17)[:-1]])
        for ra, rb in zip(rings, rings[1:]):
            for i in range(16):
                bm.faces.new((ra[i], ra[(i + 1) % 16], rb[(i + 1) % 16], rb[i]))
        bm.faces.new(list(reversed(rings[0])))
        bm.faces.new(rings[-1])
    ob = new_obj("beard", bm)
    return finish(ob, HAIR, .0011, smooth=9, faces=6000)


def moustache(h):
    """Two tapered locks from under the nose out over the upper lip, down at the corners."""
    bm = bmesh.new()
    H = h.H
    for sg in (-1, 1):
        pts, rr = [], []
        for k in range(9):
            t = k / 8
            x = h.x0 + sg * (.006 + t * .11 * H)
            y = h.mouth_y + .045 * H - t * t * .07 * H
            az = math.atan2(x - h.C[0], .3)
            p = h.ray(np.array([x, y, h.front + .2]), np.array([0, 0, -1.0]))
            if p is None:
                continue
            pts.append(p + np.array([0, 0, .004]))
            rr.append(.0065 * (1 - .65 * t) * (H / .26))
        tube(bm, pts, rr, seg=10)
    ob = new_obj("moustache", bm)
    return finish(ob, HAIR, .0009, smooth=2, faces=1500)


# ---------------------------------------------------------------- headwear
def dome(h, gap, cut_y_front, cut_y_back, thick, el_n=26, az_n=56, flare=0.0):
    """A shell at an even gap over the head (rays from the middle, past the ears' tips when they stand out), down to an edge that runs
    from `cut_y_front` at the brow to `cut_y_back` at the nape."""
    bm = bmesh.new()
    rings = []
    azs = np.linspace(-math.pi, math.pi, az_n + 1)[:-1]
    cut = lambda az: cut_y_back + (cut_y_front - cut_y_back) * (.5 + .5 * math.cos(az))  # noqa: E731
    for k in range(el_n):
        t = k / (el_n - 1)
        ring = []
        for az in azs:
            el_c = h.el_at_height(az, cut(az))
            el = el_c + (1.5 - el_c) * t
            d = h.dir(az, el)
            p = h.surf(d)
            # (an even gap over the skull, the ears inside: not less than the ears' reach at their height)
            r = np.linalg.norm(p - h.C) + gap
            q = h.C + d * r
            if flare and k == 0:
                q = q + np.array([math.sin(az), 0, math.cos(az)]) * flare
            ring.append(q)
        rings.append(ring)
    top = h.C + np.array([0, 1, 0]) * (np.linalg.norm(h.surf(np.array([0, 1.0, 0])) - h.C) + gap)
    outer = [[bm.verts.new(B(q)) for q in ring] for ring in rings]
    inner = [[bm.verts.new(B(h.C + (q - h.C) * (1 - thick / np.linalg.norm(q - h.C)))) for q in ring] for ring in rings]
    n = len(azs)
    for rs, rev in ((outer, False), (inner, True)):
        for ra, rb in zip(rs, rs[1:]):
            for i in range(n):
                f = (ra[i], ra[(i + 1) % n], rb[(i + 1) % n], rb[i])
                bm.faces.new(tuple(reversed(f)) if rev else f)
    to = bm.verts.new(B(top))
    ti = bm.verts.new(B(h.C + (top - h.C) * (1 - thick / np.linalg.norm(top - h.C))))
    for i in range(n):
        bm.faces.new((outer[-1][i], outer[-1][(i + 1) % n], to))
        bm.faces.new((inner[-1][(i + 1) % n], inner[-1][i], ti))
    for i in range(n):
        bm.faces.new((inner[0][i], inner[0][(i + 1) % n], outer[0][(i + 1) % n], outer[0][i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm, rings


def helmet(h, variant):
    H = h.H
    gap = .006 + max(0.0, h.ear_out - h.half) * 0          # (an even gap over the skull)
    if variant == "kettle":
        bm, rings = dome(h, gap, h.brow_y + .03 * H, h.chin + .45 * H, .0035)
        # the rim: a wide flared brim round the edge, turned a little down
        r0 = rings[0]
        n = len(r0)
        brim_o = []
        for q in r0:
            d = np.array([q[0] - h.C[0], 0, q[2] - h.C[2]])
            d /= np.linalg.norm(d)
            brim_o.append(q + d * .045 * H / .26 + np.array([0, -.012, 0]))
        top_i = [bm.verts.new(B(q + np.array([0, .002, 0]))) for q in r0]
        top_o = [bm.verts.new(B(q + np.array([0, .002, 0]))) for q in brim_o]
        bot_i = [bm.verts.new(B(q - np.array([0, .002, 0]))) for q in r0]
        bot_o = [bm.verts.new(B(q - np.array([0, .002, 0]))) for q in brim_o]
        for i in range(n):
            j = (i + 1) % n
            bm.faces.new((top_i[i], top_o[i], top_o[j], top_i[j]))
            bm.faces.new((bot_i[j], bot_o[j], bot_o[i], bot_i[i]))
            bm.faces.new((top_o[i], bot_o[i], bot_o[j], top_o[j]))
            bm.faces.new((bot_i[i], top_i[i], top_i[j], bot_i[j]))
        # a comb over the top, front to back
        comb = [h.at(0.0 if t < .5 else math.pi, el, gap + .004) for t, el in [(k / 12, 0) for k in range(13)]]
        pts = []
        for k in range(15):
            el = -.3 + (math.pi + .6) * k / 14
            d = np.array([0, math.sin(el), math.cos(el)])
            p = h.surf(d)
            pts.append(h.C + d * (np.linalg.norm(p - h.C) + gap + .003))
        tube(bm, pts[2:-2], [.004] * len(pts[2:-2]), seg=8, flat=[(np.array([1.0, 0, 0]), .5)] * len(pts[2:-2]))
        ob = new_obj("helmet", bm)
        return finish(ob, METAL, .0012, smooth=1, faces=5000, extra=(METAL_DARK, lambda p: abs(p[0] - h.x0) < .004))
    # nasal helm: a pointed dome to the brow, a brow band, the nasal bar, cheek plates over the ears
    bm, rings = dome(h, gap, h.brow_y + .01 * H, h.chin + .5 * H, .0035)
    band = [q + (q - h.C) / np.linalg.norm(q - h.C) * .003 for q in rings[0]] + [rings[0][0]]
    tube(bm, band, [.005] * len(band), seg=8)
    front_i = int(np.argmin([abs(math.atan2(q[0] - h.C[0], q[2] - h.C[2])) for q in rings[0]]))
    nose_top = rings[0][front_i] + np.array([0, .004, .004])
    nb = [nose_top + np.array([0, -t * .09 * H / .26 * 1.0, .006 * t]) for t in np.linspace(0, 1, 6)]
    tube(bm, nb, [.0055, .006, .0058, .0055, .005, .004], seg=8, flat=[(np.array([0, 0, 1.0]), .45)] * 6)
    # cheek plates: from the band in front of the ears down to the jaw, over the ears' front half
    for sg in (-1, 1):
        pts, rr = [], []
        for k in range(8):
            t = k / 7
            y = h.brow_y - t * (h.brow_y - (h.chin + .12 * H))
            az = sg * (1.15 + .15 * t)
            el = h.el_at_height(az, y)
            p = h.at(az, el, 0)
            r = max(np.linalg.norm(p - h.C), h.ear_out * 0) + gap + .004
            d = h.dir(az, el)
            pts.append(h.C + d * max(np.linalg.norm(p - h.C) + gap + .004, 0))
            rr.append(.03 * (1 - .4 * t) * H / .26)
        tube(bm, pts, rr, seg=12, flat=[(h.dir(sg * 1.2, 0), .18)] * len(pts))
    ob = new_obj("helmet", bm)
    return finish(ob, METAL, .0012, smooth=1, faces=6000, extra=(METAL_DARK, lambda p: p[1] < (h.chin + .5 * H) + ((h.brow_y + .01 * H) - (h.chin + .5 * H)) * (.5 + .5 * math.cos(h.az_of(p))) + .011
                                                                           or abs(p[0] - h.x0) < .007 and p[2] > h.C[2] and p[1] < h.brow_y + .02))


def hood(h, variant):
    """The cowl over the head at an even gap (the ears inside), down round the neck to a cape over the shoulders; the face opening framed by
    a rim; a few folds round the neck."""
    H = h.H
    bm = bmesh.new()
    gap = .012 + max(0.0, h.ear_out - h.half) * .9 if variant != "tight" else .007 + max(0.0, h.ear_out - h.half)
    azs = np.linspace(-math.pi, math.pi, 73)[:-1]
    n = len(azs)
    face_half = .26 * H
    rings = []
    y_top = h.crown + gap
    ys = list(np.linspace(h.chin - .26 * H, y_top, 34))
    shoulder_y = h.chin - .2 * H
    for y in ys:
        ring = []
        for az in azs:
            d = np.array([math.sin(az), 0, math.cos(az)])
            if y > h.chin + .15 * H:
                el = h.el_at_height(az, min(y, h.crown - .01))
                p = h.at(az, el)
                r = math.hypot(p[0] - h.C[0], p[2] - h.C[2])
                ear = max(0.0, h.ear_out - h.half) if h.ear_low - .01 < y < h.ear_top + .02 and abs(math.sin(az)) > .6 else 0.0
                rr = r + gap + ear * .3
                if y > h.crown - .04:
                    rr *= max(.05, math.sqrt(max(0.0, (y_top - y) / (y_top - h.crown + .04))))
            else:
                # under the jaw: the cowl round the neck, widening to the shoulders (a cape's cone)
                t = (h.chin + .15 * H - y) / (h.chin + .15 * H - ys[0])
                base = h.half + gap
                rr = base * (1 + 1.15 * t ** 1.6) + .004 * math.sin(7 * az) * t
            cz = h.C[2] + (.0 if y > h.chin else -.015 * min(1.0, (h.chin - y) / (.2 * H)))
            q = np.array([h.C[0] + d[0] * rr, y, cz + d[2] * rr * (1 if variant != "tight" else .97)])
            ring.append(q)
        rings.append(ring)
    # the face opening: what lies in front and inside an ellipse round the face is left out; its rim turned back (thicker)
    def opening(q):
        if q[2] < h.C[2] + .02:
            return False
        ex = (q[0] - h.x0) / face_half
        ey = (q[1] - (h.mouth_y + .38 * H)) / (.52 * H)
        return ex * ex + ey * ey < 1.0
    # the radii smoothed along the height (no lumps from the ears' and the jaw's outline), the whole cowl closed, then the face opening
    # cut by an elliptic cylinder from the front (a clean edge) and a rolled rim laid round it
    R = np.array([[np.hypot(q[0] - h.C[0], q[2] - h.C[2]) for q in ring] for ring in rings])
    for _ in range(6):
        R[1:-1] = .25 * R[:-2] + .5 * R[1:-1] + .25 * R[2:]
        R = .25 * np.roll(R, 1, 1) + .5 * R + .25 * np.roll(R, -1, 1)
    for k, ring in enumerate(rings):
        for i, q in enumerate(ring):
            d = np.array([q[0] - h.C[0], 0, q[2] - h.C[2]])
            r0 = max(np.linalg.norm(d), 1e-9)
            ring[i] = np.array([h.C[0], q[1], h.C[2]]) + d / r0 * R[k, i]
    V = [[bm.verts.new(B(q)) for q in ring] for ring in rings]
    for k in range(len(V) - 1):
        for i in range(n):
            j = (i + 1) % n
            bm.faces.new((V[k][i], V[k][j], V[k + 1][j], V[k + 1][i]))
    bm.faces.new([V[-1][i] for i in range(n)])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    ob = new_obj("hood", bm)
    thicken(ob, .0045)
    # the bottom ring is open: the cape's lower edge; the opening
    ey0, eh = h.mouth_y + .38 * H, .52 * H
    cb = bmesh.new()
    ring_f, ring_b = [], []
    for t in np.linspace(0, 2 * math.pi, 49)[:-1]:
        x, y = h.x0 + face_half * math.sin(t), ey0 + eh * math.cos(t)
        ring_f.append(cb.verts.new(B(np.array([x, y, h.front + .3]))))
        ring_b.append(cb.verts.new(B(np.array([x, y, h.C[2] + .03]))))
    m_ = len(ring_f)
    for i in range(m_):
        j = (i + 1) % m_
        cb.faces.new((ring_f[i], ring_f[j], ring_b[j], ring_b[i]))
    cb.faces.new(list(reversed(ring_f)))
    cb.faces.new(ring_b)
    bmesh.ops.recalc_face_normals(cb, faces=cb.faces)
    cutter = new_obj("cutter", cb)
    md = ob.modifiers.new("cut", "BOOLEAN")
    md.operation, md.object, md.solver = "DIFFERENCE", cutter, "EXACT"
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier="cut")
    bpy.data.objects.remove(cutter, do_unlink=True)
    # the rim: a soft roll along the cut edge, on the cowl (rays from the front just outside the ellipse)
    dg = bpy.context.evaluated_depsgraph_get()
    tree = BVHTree.FromObject(ob, dg)
    pts = []
    for t in np.linspace(0, 2 * math.pi, 73):
        x, y = h.x0 + face_half * 1.03 * math.sin(t), ey0 + eh * 1.03 * math.cos(t)
        hit = tree.ray_cast(B(np.array([x, y, h.front + .3])), Vector((0, 1.0, 0)))
        if hit[0] is not None:
            pts.append(Mo(hit[0]) + np.array([0, 0, -.002]))
    if len(pts) > 8:
        rb = bmesh.new()
        rb.from_mesh(ob.data)
        tube(rb, pts, [.0055] * len(pts), seg=8)
        rb.to_mesh(ob.data)
        rb.free()
    return finish(ob, CLOTH if variant != "tight" else CLOTH_DARK, .0014, smooth=6, faces=8000)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    head = load_mesh(job["head"], "head")
    h = Head(head, job["land"])
    print("LAND", json.dumps(dict(crown=h.crown, back=h.back, front=h.front, half=h.half, ear_top=h.ear_top, ear_low=h.ear_low, ear_z=h.ear_z,
                                  ear_out=h.ear_out, C=h.C.tolist())), flush=True)
    for it in job["items"]:
        kind, m, st = it["kind"], it.get("method"), it.get("style")
        if kind == "hair":
            ob = hair_locks(h, st) if m == "A" else hair_ref(h, st)
        elif kind == "beard":
            ob = beard_mask(h, st, it.get("tusks")) if m == "A" else beard_ref(h, st)
        elif kind == "moustache":
            ob = moustache(h)
        elif kind == "helmet":
            ob = helmet(h, st)
        elif kind == "hood":
            ob = hood(h, st)
        export(ob, f"{job['out']}/{it['file']}.glb")
        bpy.data.objects.remove(ob, do_unlink=True)


if __name__ == "__main__":         # (meshypieces_bl.py imports the helpers)
    main()
