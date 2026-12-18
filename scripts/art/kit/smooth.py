"""blender -b -P smooth.py -- JOBS.json: smooths built kit models in place (the painted figures' shapes)
and bakes their shade into vertex colours.

JOBS.json is a list of {"file": PATH, "mode": "body"|"head_piece", "head": PATH, "scale": K,
"faces": N, "context": [PATHS], "reach": R, "coarse": C}: build.py writes it.
- body: heads, outfits (the bodies), cloaks, wings and creatures: remeshed and smoothed strongly,
  so blocks become round limbs, heads and muzzles;
- head_piece: hair, beards and hats, smoothed together with a plain head of their size (`head`),
  so a cap follows a round skull; only the part over the piece is kept.
Every model is checked against its voxels: where the smoothing melted a thin part away (a brim, a
wing, a tail tip) it is done again gently, and failing that the voxel model is kept.
The bones and their weights are carried over from the voxels; every face keeps the exact plain
colour of the nearest voxel face, so the engine's palette and colour features work unchanged.

- **The scale:** Blender's Laplacian smoothing gives no weight to faces under a fixed area, so a
  model finer than the kit's first grain is smoothed scaled up by `scale` (its voxel then as large
  as that grain's) and scaled back afterwards: every grain is smoothed as the first one was.
- **No thorns:** after the Laplacian, rounds of plain averaging take out the single vertices it
  pulls far out where the remesh left thin triangles; the shape stays.
- **`coarse`:** the remesh's cell as a share of its default (1). The creatures take 2, their
  sculpts' grain: remeshed as finely as at the first grain, the Laplacian (nearly all of the time)
  works on a quarter of the faces, and the shape after decimating is the same.
- **At most `faces` faces** (decimated), so a piece stays well under the engine's limit.
- **The shade:** ambient occlusion in the rest pose, as a grey per vertex (`COLOR_0`, which the
  engine multiplies in): each vertex looks out over the hemisphere of its normal (the sky counts
  more than the ground) and what it sees of the model and of the `context` models (the pieces it
  is worn with, as voxels) within `REACH` darkens it; smoothed over its neighbours; a vertex
  facing down loses a little more. The colours themselves stay the plain kit colours (a model left
  as voxels gets no shade).

Prints one `SMOOTHED file mode vertices triangles` line per model (mode: strong, gentle, voxel)."""
import json
import math
import os
import sys

import bmesh
import bpy

from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
FACES = 2500
# The shade: how far a vertex looks (model units of the first grain's figures: about a hand; a
# creature's are voxels), how strongly what it sees darkens it, how much darker a vertex facing
# straight down is, and the darkest it gets.
REACH, STRENGTH, UNDER, DARKEST = 0.16, 1.25, 0.12, 0.62
RAYS = 96


def weld(me):
    """Closes the cracks of merged voxel faces: splits open edges at the open vertices lying on them
    (T-junctions), merges doubles, then fills the holes left where a piece lies against the body
    (the inside of a hair cap), so the voxel remesh sees a closed volume."""
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    key = lambda v: (round(v[0], 4), round(v[1], 4), round(v[2], 4))  # noqa: E731
    for _ in range(30):
        # Open vertices by the axis line they lie on (voxel edges run along the axes).
        lines = {}
        for v in {v for e in bm.edges if e.is_boundary for v in e.verts}:
            k = key(v.co)
            for a in range(3):
                rest = tuple(k[i] for i in range(3) if i != a)
                lines.setdefault((a, rest), []).append(v)
        changed = False
        for e in [e for e in bm.edges if e.is_boundary]:
            if not e.is_valid:
                continue
            p, q = e.verts[0].co, e.verts[1].co
            d = q - p
            axis = max(range(3), key=lambda i: abs(d[i]))
            if any(abs(d[i]) > 1e-5 for i in range(3) if i != axis):
                continue
            k = key(p)
            rest = tuple(k[i] for i in range(3) if i != axis)
            lo, hi = sorted((p[axis], q[axis]))
            inner = [v for v in lines.get((axis, rest), []) if lo + 1e-5 < v.co[axis] < hi - 1e-5 and v not in e.verts]
            if inner:
                v = min(inner, key=lambda v: abs(v.co[axis] - p[axis]))
                t = (v.co[axis] - p[axis]) / d[axis]
                _, nv = bmesh.utils.edge_split(e, e.verts[0], t)
                nv.co = v.co.copy()
                changed = True
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        if not changed:
            break
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=0)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()


def voxel_size(me):
    """The kit voxel's edge in this model's units: its shortest edge."""
    lens = [(me.vertices[e.vertices[0]].co - me.vertices[e.vertices[1]].co).length for e in me.edges]
    return min(x for x in lens if x > 1e-6)


def tree(me):
    return BVHTree.FromPolygons([v.co.copy() for v in me.vertices], [list(p.vertices) for p in me.polygons])


def apply(o, kind, **kw):
    md = o.modifiers.new(kind.lower(), kind)
    for k, v in kw.items():
        setattr(md, k, v)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier=md.name)


def load(path, scale=1.0):
    """The armature and the mesh of a kit file (the importer's bone shapes removed), the mesh scaled
    by `scale` about its own origin."""
    before = set(bpy.context.scene.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.context.scene.objects if o not in before]
    for o in [o for o in new if o.type == "MESH" and o.name.startswith("Icosphere")]:
        new.remove(o)
        bpy.data.objects.remove(o, do_unlink=True)
    arm = next((o for o in new if o.type == "ARMATURE"), None)
    mesh = next(o for o in new if o.type == "MESH")
    if scale != 1.0:
        mesh.data.transform(Matrix.Scale(scale, 4))
    return arm, mesh


def shape(m, head, vox, strength, faces, coarse=1.0, keep=None, heavy=True):
    """A smoothed copy of mesh object `m` (with `head` for head pieces) at `strength` 1 (strong) or 0
    (gentle); None when nothing is left."""
    s = m.copy()
    s.data = m.data.copy()
    bpy.context.scene.collection.objects.link(s)
    for md in list(s.modifiers):
        s.modifiers.remove(md)
    s.vertex_groups.clear()
    s.parent = None
    s.matrix_world = m.matrix_world.copy()
    if head is not None:
        bm = bmesh.new()
        bm.from_mesh(head.data)
        bm.from_mesh(m.data)
        bm.to_mesh(s.data)
        bm.free()
    weld(s.data)
    bpy.ops.object.select_all(action="DESELECT")
    s.select_set(True)
    if strength == 1 and head is not None:
        apply(s, "REMESH", mode="VOXEL", voxel_size=vox * 0.49 * coarse)
        apply(s, "LAPLACIANSMOOTH", lambda_factor=1.5, iterations=50, use_volume_preserve=True, use_normalized=True)
        apply(s, "SMOOTH", factor=1.0, iterations=20)
    elif strength == 1:
        apply(s, "REMESH", mode="VOXEL", voxel_size=vox * 0.36 * coarse)
        apply(s, "LAPLACIANSMOOTH", lambda_factor=1.5, iterations=80 if keep is not None and heavy else 30, use_volume_preserve=True, use_normalized=True)
        apply(s, "SMOOTH", factor=1.0, iterations=50 if keep is not None and heavy else 20)
    else:
        apply(s, "REMESH", mode="VOXEL", voxel_size=vox * 0.2 * coarse)
        apply(s, "LAPLACIANSMOOTH", lambda_factor=0.6, iterations=10, use_volume_preserve=True, use_normalized=True)
        apply(s, "SMOOTH", factor=0.5, iterations=10)
    if head is not None:
        # Only the part over the piece, lifted a little off the head.
        th, tm = tree(head.data), tree(m.data)
        bm = bmesh.new()
        bm.from_mesh(s.data)
        far = [f for f in bm.faces if (tm.find_nearest(f.calc_center_median())[3] or 9e9) > (th.find_nearest(f.calc_center_median())[3] or 9e9) - vox * 0.13]
        bmesh.ops.delete(bm, geom=far, context="FACES")
        for v in bm.verts:
            v.co += v.normal * vox * 0.18
        relax_edge(bm)
        bm.to_mesh(s.data)
        bm.free()
    if len(s.data.polygons) == 0:
        bpy.data.objects.remove(s, do_unlink=True)
        return None
    if keep is not None:
        # (the dense, smooth surface before the decimation: the face's new vertices are put back on it, see face_split)
        d = s.copy()
        d.data = s.data.copy()
        keep[:] = [d]
    apply(s, "DECIMATE", ratio=min(1.0, faces / max(1, len(s.data.polygons))))
    return s


def relax_edge(bm, rounds=40):
    """The cut edge of a piece (a hair line, a hat's or a hood's rim) follows the voxels it was cut along, in steps; relaxed along itself
    (alternately shrinking and growing, so the rim keeps its length) it runs as a smooth line."""
    edges = [e for e in bm.edges if e.is_boundary]
    if not edges:
        return
    nb = {}
    for e in edges:
        a, b = e.verts
        nb.setdefault(a, []).append(b)
        nb.setdefault(b, []).append(a)
    for r in range(rounds):
        f = .5 if r % 2 == 0 else -.53
        new = {}
        for v, ns in nb.items():
            c = sum((n.co for n in ns), Vector()) / len(ns)
            new[v] = v.co + (c - v.co) * f
        for v, p in new.items():
            v.co = p


def strays(m, s, vox):
    """The share of the voxel model's vertices outside the smoothed surface and farther than 2.5
    voxels from it: a part melted away. (Vertices inside it are hidden anyway: the legs under a
    skirt.)"""
    t = tree(s.data)
    far = 0
    for v in m.data.vertices:
        loc, normal, _, dist = t.find_nearest(v.co)
        if loc is None or (dist > 2.5 * vox and (v.co - loc).dot(normal) > 0):
            far += 1
    return far / max(1, len(m.data.vertices))


def finish(m, s, arm):
    """Colours, weights and the armature of the voxel model `m` onto smoothed `s`."""
    s.data.materials.clear()
    for mt in m.data.materials:
        s.data.materials.append(mt)
    t = tree(m.data)
    src = [p.material_index for p in m.data.polygons]
    for p in s.data.polygons:
        hit = t.find_nearest(p.center)
        if hit[2] is not None:
            p.material_index = src[hit[2]]
    bpy.context.view_layer.objects.active = s
    bpy.ops.object.shade_smooth()
    for g in m.vertex_groups:
        s.vertex_groups.new(name=g.name)
    dt = s.modifiers.new("dt", "DATA_TRANSFER")
    dt.object = m
    dt.use_vert_data = True
    dt.data_types_verts = {"VGROUP_WEIGHTS"}
    dt.vert_mapping = "POLYINTERP_NEAREST"
    dt.layers_vgroup_select_src = "ALL"
    dt.layers_vgroup_select_dst = "NAME"
    bpy.ops.object.modifier_apply(modifier="dt")
    if arm is not None:
        s.parent = arm
        am = s.modifiers.new("Armature", "ARMATURE")
        am.object = arm


def face_uv(job, k, mw, co, up=None):
    """(u, v) in the head's cells (u sideways from the middle, v up from the chin's row) of a point of the mesh (Blender's axes: the
    model's x, y, z are Blender's x, z, -y)."""
    f = job["face"]
    w = mw @ co
    V = f["V"] * k
    return (w.x - f["o"][0] * k) / V - f["n"] / 2, (w.z - f["o"][1] * k) / V


def face_split(s, job, k, m, dense=None):
    """Style E: the face's triangles are split where the face map (face.py) has an edge, until they are `face_min` cells across: the
    shape does not change, only the number of triangles where the map needs them (red-green: a triangle with its three edges split
    becomes four, with two three, with one two; no triangle gets a crack or no area). Returns how many triangles it added."""
    import numpy as np
    import face as FM
    f = job["face"]
    sc = f["n"] / 22.0
    lab = FM.face_map(f)
    cell = f["V"] * k
    mw = s.matrix_world
    bm = bmesh.new()
    bm.from_mesh(s.data)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.verts.ensure_lookup_table()
    verts = [mw @ v.co for v in bm.verts]
    tris = [tuple(v.index for v in fc.verts) for fc in bm.faces]
    bm.free()
    # (the colour of the voxel face nearest each triangle before it is split: a split triangle keeps it, so a tusk stays whole)
    tm = tree(m.data)
    src = [p.material_index for p in m.data.polygons]
    mats = []
    for (a, b, c) in tris:
        hit = tm.find_nearest((verts[a] + verts[b] + verts[c]) / 3)
        mats.append(src[hit[2]] if hit[2] is not None else 0)
    parent = list(range(len(tris)))
    before = len(tris)
    tusks = False

    def odd_colours(a, b, c):
        """Does the voxel model's colour change inside the triangle (a tusk's edge)? Only for heads with tusks."""
        pts = [verts[a], verts[b], verts[c], (verts[a] + verts[b] + verts[c]) / 3]
        ids = {src[tm.find_nearest(p)[2]] for p in pts if tm.find_nearest(p)[2] is not None}
        return len(ids) > 1
    mid = {}
    ouv = {}

    def uv_of(i):
        if i not in ouv:
            ouv[i] = face_uv_w(job, k, verts[i])
        return ouv[i]

    def midpoint(i, j):
        key = (i, j) if i < j else (j, i)
        m = mid.get(key)
        if m is None:
            m = mid[key] = len(verts)
            p = (verts[i] + verts[j]) / 2
            if onto is not None:
                loc, _, _, dist = onto.find_nearest(p)
                if loc is not None and dist < cell * .8:
                    p = loc                              # (back on the smooth surface the decimation took the curve from)
            verts.append(p)
        return m
    min_edge = job.get("face_min", .16) * cell
    sub = job.get("sub", 0)
    onto = None
    if dense is not None:
        dmw = dense.matrix_world
        onto = BVHTree.FromPolygons([dmw @ v.co for v in dense.data.vertices], [list(p.vertices) for p in dense.data.polygons])
    for it in range(9 + sub):
        want = set()
        for (a, b, c) in tris:
            if it < sub:
                want |= {(i, j) if i < j else (j, i) for i, j in ((a, b), (b, c), (c, a))}       # (the first rounds split every triangle)
                continue
            pa, pb, pc = verts[a], verts[b], verts[c]
            n = (pb - pa).cross(pc - pa)
            if n.y > -0.02 * n.length:
                continue
            uv = [uv_of(a), uv_of(b), uv_of(c)]
            us, vs = [p[0] for p in uv], [p[1] for p in uv]
            if max(abs(x) for x in us) > FM.U_MAX * sc or min(vs) < 0 or max(vs) > FM.V_MAX * sc:
                continue
            if not (FM.mixed(lab, min(us), max(us), min(vs), max(vs), sc) or (tusks and odd_colours(a, b, c))):
                continue
            for i, j in ((a, b), (b, c), (c, a)):
                if (verts[i] - verts[j]).length > min_edge:
                    want.add((i, j) if i < j else (j, i))
        if not want:
            break
        out = []
        par = []
        key = lambda i, j: (i, j) if i < j else (j, i)  # noqa: E731
        for t, (a, b, c) in enumerate(tris):
            before_n = len(out)
            sa, sb, sc_ = key(a, b) in want, key(b, c) in want, key(c, a) in want
            cnt = sa + sb + sc_
            if cnt == 0:
                out.append((a, b, c))
                par.append(parent[t])
                continue
            # rotate so that the split edges come first: (a, b) is split
            while not (sa and (cnt == 3 or (cnt == 1) or (cnt == 2 and sb))):
                a, b, c = b, c, a
                sa, sb, sc_ = sb, sc_, sa
            if cnt == 3:
                x, y, z = midpoint(a, b), midpoint(b, c), midpoint(c, a)
                out += [(a, x, z), (x, b, y), (z, y, c), (x, y, z)]
            elif cnt == 1:
                x = midpoint(a, b)
                out += [(a, x, c), (x, b, c)]
            else:
                x, y = midpoint(a, b), midpoint(b, c)            # a-x-b-y-c, c-a unsplit
                out += [(x, b, y)]
                if (verts[a] - verts[y]).length < (verts[x] - verts[c]).length:
                    out += [(a, x, y), (a, y, c)]
                else:
                    out += [(a, x, c), (x, y, c)]
            par += [parent[t]] * (len(out) - len(par))
        tris = out
        parent = par
    inv = mw.inverted()
    me = s.data
    me.clear_geometry()
    me.from_pydata([tuple(inv @ v) for v in verts], [], tris)
    me.update()
    if tusks:
        # (each small triangle takes the colour of the voxel face nearest it)
        pmat = []
        for (a, b, c) in tris:
            hit = tm.find_nearest((verts[a] + verts[b] + verts[c]) / 3)
            pmat.append(src[hit[2]] if hit[2] is not None else 0)
        s["pm"] = pmat
    else:
        s["pm"] = [mats[p] for p in parent]
    return len(tris) - before


def add_cones(s, job, k):
    """The face spec's `cones` (tusks, horns, spikes: a path of model-unit points with a radius at each, and a colour) joined to the mesh as
    tubes ending in a point: real geometry that the voxel smoothing would have melted. Their faces take the cone's colour (face_paint), their
    weights those of the head under them. Returns [(first polygon, polygons, colour)]."""
    spec = job["face"].get("cones") or []
    me = s.data
    inv = s.matrix_world.inverted()

    def world(p):
        """A point of the model (units) as a vertex of the mesh (Blender's axes: the model's x, y, z are Blender's x, z, -y)."""
        return inv @ (Vector((p.x, -p.z, p.y)) * k)

    def model(q):
        """The inverse of `world`."""
        w = s.matrix_world @ q
        return Vector((w.x, w.z, -w.y)) / k
    made = []
    if not spec:
        return made
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.normal_update()
    surface = BVHTree.FromBMesh(bm)                       # (the finished surface before any tube: what a `snap` tube follows)
    unit = (world(Vector((1, 0, 0))) - world(Vector((0, 0, 0)))).length
    seg = 10
    for t in spec:
        before = len(bm.faces)
        pts = [Vector(p) for p in t["path"]]
        if t.get("snap") is not None:
            # a tube that lies on the surface (a mouth's seam, nostrils): each point moved to the nearest point of the smoothed surface, then
            # `snap` (model units) out along its normal, so it is sunk evenly however far the smoothing moved the surface
            loc = []
            for p in pts:
                hit = surface.find_nearest(world(p))
                loc.append(hit[0] + hit[1].normalized() * t["snap"] * unit if hit[0] is not None else None)
            pts = [p if q is None else model(q) for p, q in zip(pts, loc)]
            for _ in range(3):                            # (evened out: the surface's small bumps would make the line wobble)
                pts = [pts[0]] + [(a + 2 * b + c) / 4 for a, b, c in zip(pts, pts[1:], pts[2:])] + [pts[-1]]
        rings = []
        for q, (p, r) in enumerate(zip(pts, t["radii"])):
            tan = (pts[min(q + 1, len(pts) - 1)] - pts[max(q - 1, 0)]).normalized()
            ref = Vector((0, 0, 1)) if abs(tan.z) < .9 else Vector((1, 0, 0))
            e1 = tan.cross(ref).normalized()
            e2 = tan.cross(e1).normalized()
            r = max(r, 1e-6) if q < len(pts) - 1 else 0.0
            rings.append([bm.verts.new(world(p + e1 * (r * math.cos(2 * math.pi * i / seg)) + e2 * (r * math.sin(2 * math.pi * i / seg)))) for i in range(seg)])
        for q in range(len(rings) - 2):
            for i in range(seg):
                a, b = rings[q][i], rings[q][(i + 1) % seg]
                c, d = rings[q + 1][(i + 1) % seg], rings[q + 1][i]
                bm.faces.new((a, b, c))
                bm.faces.new((a, c, d))
        tip = bm.verts.new(world(pts[-1] + (pts[-1] - pts[-2]) * .15))
        for i in range(seg):
            bm.faces.new((rings[-2][i], rings[-2][(i + 1) % seg], tip))
        made.append((before, len(bm.faces) - before, t["color"]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    me.update()
    pm = s.get("pm")
    if pm is not None:
        s["pm"] = list(pm) + [0] * (len(me.polygons) - len(pm))
    return made


def face_uv_w(job, k, w):
    f = job["face"]
    V = f["V"] * k
    return (w.x - f["o"][0] * k) / V - f["n"] / 2, (w.z - f["o"][1] * k) / V


def face_paint(s, job, k, cones=()):
    """Style E, after the colours and weights are carried over: every face of the face region takes the colour the face map has at
    its centre (the kit's exact EYE, EYE_WHITE, HAIR, MOUTH and LIP colours; a material of each is made when the head has none)."""
    import face as FM
    from figure import EYE, EYE_WHITE, HAIR, LIP, MOUTH
    f = job["face"]
    sc = f["n"] / 22.0
    lab = FM.face_map(f)
    from figure import DRAGON_EYE, IVORY
    colours = {FM.EYE: EYE, FM.WHITE: EYE_WHITE, FM.BROW: HAIR, FM.MOUTH: MOUTH, FM.LIP: LIP, FM.YELLOW: DRAGON_EYE, FM.IVORY: IVORY}
    spec = job["face"]
    race = spec.get("race")
    # (only the colours this head's map draws get a material: the hair's brows, a person's lips, a goblin's yellow, a troll's ivory)
    wanted = {"goblin": (FM.EYE, FM.MOUTH, FM.YELLOW, FM.IVORY), "troll": (FM.EYE, FM.WHITE, FM.MOUTH), "skull": (FM.EYE,), "dragon": (FM.EYE, FM.MOUTH, FM.YELLOW)}.get(race, (FM.EYE, FM.WHITE, FM.BROW, FM.MOUTH, FM.LIP))
    colours = {l: c for l, c in colours.items() if l in wanted}
    extra = sorted({c["color"] for c in spec.get("cones", [])})
    me = s.data
    index = {}
    for i, mt in enumerate(me.materials):
        index[mt.name.split(".")[0]] = i
    for name in list(colours.values()) + extra:
        if name not in index:
            mt = me.materials[0].copy()
            mt.name = name
            c = [int(name[i:i + 2], 16) / 255 for i in (1, 3, 5)]
            if mt.use_nodes:
                for nd in mt.node_tree.nodes:
                    if nd.type == "BSDF_PRINCIPLED":
                        nd.inputs["Base Color"].default_value = (c[0], c[1], c[2], 1.0)
            mt.diffuse_color = (c[0], c[1], c[2], 1.0)
            me.materials.append(mt)
            index[name] = len(me.materials) - 1
    mw = s.matrix_world
    count = {}
    pm = s.get("pm")
    if pm is not None and len(pm) == len(me.polygons):
        for p in me.polygons:
            p.material_index = pm[p.index]
    for p in me.polygons:
        if p.normal.y > -0.02:
            continue
        pts = [me.vertices[i].co for i in p.vertices]
        c = p.center
        samples = [c] + [(c + q) / 2 for q in pts] + [(q + pts[(j + 1) % len(pts)]) / 2 for j, q in enumerate(pts)]
        uv = [face_uv(job, k, mw, q) for q in samples]
        u, v = uv[0]
        if abs(u) > FM.U_MAX * sc or not (0 <= v < FM.V_MAX * sc):
            continue
        if "zmax" in spec and -(mw @ c).y / k > spec["zmax"]:
            continue                                     # (a dragon's snout, in front of its eyes)
        # (the colour most of the face lies in: a sliver whose centre only touches a stroke stays skin)
        ls = [int(FM.label_at(lab, a, b, sc)) for a, b in uv]
        top = max(set(ls), key=lambda x: (ls.count(x), x == 0))
        l = top if ls.count(top) * 2 > len(ls) else 0
        if l:
            p.material_index = index[colours[l]]
            count[l] = count.get(l, 0) + 1
    for first, n, name in cones:
        for p in me.polygons:
            if first <= p.index < first + n:
                p.material_index = index[name]
    return count


def lighter_copy(got, arm, share):
    """A copy of the smoothed mesh with about `share` of its triangles, as a second mesh object named `<name>.lod` (an option: KIT_LOD=1 in
    build.py): the same armature, the weights carried over by the decimation, the same materials and shade."""
    lod = got.copy()
    lod.data = got.data.copy()
    lod.name = got.name + ".lod"
    lod.data.name = got.data.name + ".lod"
    bpy.context.scene.collection.objects.link(lod)
    for md in list(lod.modifiers):
        lod.modifiers.remove(md)                          # (the armature goes back on after the decimation)
    tris = sum(len(p.vertices) - 2 for p in lod.data.polygons)
    bpy.context.view_layer.objects.active = lod
    bpy.ops.object.mode_set(mode="OBJECT")
    md = lod.modifiers.new("lod", "DECIMATE")
    md.ratio = max(.02, min(1.0, share * (tris / max(1, len(lod.data.polygons)))))
    bpy.ops.object.modifier_apply(modifier=md.name)
    if arm is not None:
        lod.parent = arm
        am = lod.modifiers.new("Armature", "ARMATURE")
        am.object = arm
    return lod


def directions(n=RAYS):
    """Fixed directions over the sphere (a Fibonacci spiral): the same rays for every vertex."""
    g = math.pi * (3 - math.sqrt(5))
    out = []
    for i in range(n):
        z = 1 - 2 * (i + .5) / n
        r = math.sqrt(1 - z * z)
        out.append(Vector((math.cos(g * i) * r, math.sin(g * i) * r, z)))
    return out


def shade(s, others, reach):
    """The baked shade of `s` (rest pose) against itself and `others`: a colour attribute, grey."""
    verts, polys = [], []
    for o in [s] + others:
        mw = o.matrix_world
        base = len(verts)
        verts += [mw @ v.co for v in o.data.vertices]
        polys += [[base + i for i in p.vertices] for p in o.data.polygons]
    bvh = BVHTree.FromPolygons(verts, polys)
    me = s.data
    mw = s.matrix_world
    nmat = mw.to_3x3().inverted().transposed()
    dirs = directions()
    occl, downs = [], []
    for v in me.vertices:
        nrm = (nmat @ v.normal).normalized()
        o = mw @ v.co + nrm * reach * .025
        tot = hit = 0.0
        for d in dirs:
            cos = d.dot(nrm)
            if cos <= .05:
                continue
            w = cos * (.6 + .4 * d.z)          # (Blender's up is +Z: the sky counts more)
            tot += w
            loc, _, _, dist = bvh.ray_cast(o, d, reach)
            if loc is not None:
                hit += w * (1 - dist / reach) ** .5
        occl.append(hit / max(tot, 1e-6))
        downs.append(max(0.0, -nrm.z))
    # Smoothed over the neighbours (twice): no speckles.
    nb = [[i] for i in range(len(me.vertices))]
    for e in me.edges:
        a, b = e.vertices
        nb[a].append(b)
        nb[b].append(a)
    for _ in range(2):
        occl = [sum(occl[q] for q in nb[i]) / len(nb[i]) for i in range(len(occl))]
    attr = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    for i, (oc, dn) in enumerate(zip(occl, downs)):
        f = max(DARKEST, min(1.0, 1 - STRENGTH * oc - UNDER * dn))
        attr.data[i].color = (f, f, f, 1.0)
    me.color_attributes.active_color = attr


def smooth(job):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    k = job.get("scale", 1.0)
    faces = job.get("faces", FACES)
    head = None
    if job["mode"] == "head_piece":
        _, head = load(job["head"], k)
        bpy.data.objects.remove(_, do_unlink=True) if _ else None
        for md in list(head.modifiers):
            head.modifiers.remove(md)
    arm, m = load(job["file"], k)
    names = {mt.name: mt.name.split(".")[0] for mt in m.data.materials}
    vox = voxel_size(m.data)
    if head is not None:
        # (The head's rest pose: the same skeleton, so model space matches.)
        head.parent = None
    got, how = None, "voxel"
    keep = [] if job.get("face") else None
    # (a head is rounded the most; one with a thin tail or ears the smoothing would melt is rounded less, then gently)
    for strength, label, heavy in ((1, "strong", True), (1, "strong", False), (0, "gentle", False)):
        if not heavy and label == "strong" and not job.get("face"):       # (nothing lighter to try for what has no face)
            continue
        s = shape(m, head, vox, strength, faces, job.get("coarse", 1.0), keep, heavy)
        if s is not None and strays(m, s, vox) < 0.02:
            got, how = s, label
            break
        if s is not None:
            bpy.data.objects.remove(s, do_unlink=True)
    if got is None:
        return "voxel", len(m.data.vertices), sum(len(p.vertices) - 2 for p in m.data.polygons)
    added = face_split(got, job, k, m, keep[0] if keep else None) if job.get("face") else 0
    cones = add_cones(got, job, k) if job.get("face") else ()
    finish(m, got, arm)
    if job.get("face"):
        print("FACE", job["file"], "added", added, face_paint(got, job, k, cones), flush=True)
    # The shade, against the pieces it is worn with (the head of a head piece).
    others = [head] if head is not None else []
    for c in job.get("context", []):
        a2, m2 = load(c, k)
        for md in list(m2.modifiers):
            m2.modifiers.remove(md)
        m2.parent = None
        others.append(m2)
        if a2 is not None:
            bpy.data.objects.remove(a2, do_unlink=True)
    shade(got, others, job.get("reach", REACH) * k)
    for o in others:
        bpy.data.objects.remove(o, do_unlink=True)
    if k != 1.0:
        got.data.transform(Matrix.Scale(1 / k, 4))
    bpy.data.objects.remove(m, do_unlink=True)
    got.name = os.path.splitext(os.path.basename(job["file"]))[0]
    for mt in got.data.materials:
        mt.name = names.get(mt.name, mt.name)
    bpy.ops.object.select_all(action="DESELECT")
    got.select_set(True)
    if arm is not None:
        arm.select_set(True)
    if job.get("lod"):
        lod = lighter_copy(got, arm, job["lod"])
        lod.select_set(True)
    bpy.ops.export_scene.gltf(filepath=job["file"], export_format="GLB", use_selection=True, export_animations=False, export_yup=True, export_apply=False,
                              export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_texcoords=False, export_tangents=False)
    return how, len(got.data.vertices), sum(len(p.vertices) - 2 for p in got.data.polygons)


def main():
    jobs = json.load(open(sys.argv[sys.argv.index("--") + 1]))
    for job in jobs:
        how, nv, nt = smooth(job)
        print("SMOOTHED", job["file"], how, nv, nt, flush=True)


if __name__ == "__main__":
    main()
