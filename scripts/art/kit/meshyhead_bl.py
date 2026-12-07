"""blender -b -P meshyhead_bl.py -- JOB.json: one reference head made a kit head (meshyhead.py writes the job and explains it).

1. The bust is read; a mouth it has open is closed (`jaw`: what lies under the line from the hinge to the mouth's slit turns up about the
   hinge, falling off over a few hundredths of the head, the tusks with the lower jaw); it is scaled so the head is as tall as the kit's,
   its chin put on the kit's chin and its skull's middle on the kit's head's middle (`widen`: wider than the reference).
2. It is cut along the plane under the chin and the back of the skull; the kit's neck (rings of `Figure.neck_line`, a tube) is added
   and both are remeshed into one closed surface (`remesh`, model units), the join smoothed where the head meets the neck.
3. Decimated to `faces` triangles; the face is split and painted as the kit's heads are (smooth.py `face_split`, `face_paint`) from
   meshyhead.py's map at the reference's landmarks; the tusks' faces take IVORY.
4. Weighted to the kit's Head and neck bones by height (the neck's bone up to a little under the chin, blended over three voxels), the
   shade baked against the outfit (smooth.py `shade`), and written as a kit head file (armature, one material per kit colour)."""
import json
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix

job = json.load(open(sys.argv[sys.argv.index("--") + 1]))
sys.path.insert(0, job["kit"])
import face as FM  # noqa: E402
import meshyhead as MH  # noqa: E402
import smooth as SM  # noqa: E402
from figure import IVORY, SKIN, V  # noqa: E402

K = 10.0                       # everything is worked on ten times larger (Blender's smoothing ignores very small faces), then scaled back
_maps = {}


def face_map(spec):
    key = json.dumps(spec, sort_keys=True)
    if key not in _maps:
        _maps[key] = MH.make_face_map(spec)
    return _maps[key][0]


FM.face_map = face_map


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def get_co(me):
    co = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    return np.stack([co[:, 0], co[:, 2], -co[:, 1]], 1)            # model axes: x, y up, z forward


def set_co(me, p):
    me.vertices.foreach_set("co", np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1).reshape(-1))
    me.update()


def capsule(p, a, b, r):
    """Distance of points `p` from the segment a-b, less the radius there (< 0 inside the capsule)."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = b - a
    t = np.clip(((p - a) @ d) / max(d @ d, 1e-12), 0, 1)
    q = a + t[:, None] * d
    return np.linalg.norm(p - q, axis=1) - (r[0] + (r[1] - r[0]) * t)


def tusk_caps(job, p):
    """The tusks (both sides) as capsules in the reference's units; a missing depth is the front of the surface at that point."""
    out = []
    for t in job["tusks"]:
        a, b = list(t["a"]), list(t["b"])
        for e in (a, b):
            if e[2] is None:
                near = (np.abs(np.abs(p[:, 0]) - abs(e[0])) < .012) & (np.abs(p[:, 1] - e[1]) < .012)
                e[2] = float(p[near, 2].max()) - t["r"][0] * .7
        for sg in (-1, 1):
            out.append(((sg * a[0], a[1], a[2]), (sg * b[0], b[1], b[2]), t["r"]))
    return out


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    info = dict(name=job["name"])
    bpy.ops.import_scene.gltf(filepath=job["ref"])
    ob = next(o for o in bpy.context.scene.objects if o.type == "MESH")
    ob.data.transform(ob.matrix_world)
    ob.matrix_world = Matrix.Identity(4)
    me = ob.data
    p = get_co(me)
    info["reference_triangles"] = sum(len(q.vertices) - 2 for q in me.polygons)
    # 1. the jaw closed, the tusks with it
    caps = tusk_caps(job, p) if job["tusks"] else []
    tusk = np.zeros(len(p), bool)
    for a, b, r in caps:
        tusk |= capsule(p, a, b, (r[0] * 1.6, r[1] * 1.6)) < 0
    if job.get("jaw"):
        j = job["jaw"]
        hz, hy = j["hinge"]
        mz, my = j["mouth"]
        d = np.array([mz - hz, my - hy])
        d /= np.linalg.norm(d)
        nrm = np.array([d[1], -d[0]])                             # (z, y) pointing below the line
        if nrm[1] > 0:
            nrm = -nrm
        below = (p[:, 2] - hz) * nrm[0] + (p[:, 1] - hy) * nrm[1]
        w = smoothstep(-.015, .025, below) * smoothstep(hz - .04, hz + .1, p[:, 2])
        w = np.where(tusk, np.maximum(w, 1.0), w)
        ang = math.radians(j["angle"]) * w
        dz, dy = p[:, 2] - hz, p[:, 1] - hy
        p[:, 2] = hz + dz * np.cos(ang) - dy * np.sin(ang)
        p[:, 1] = hy + dz * np.sin(ang) + dy * np.cos(ang)
        caps = [(rot(a, j), rot(b, j), r) for a, b, r in caps]
    chin = job["chin"]
    crown = job["crown"] if job["crown"] is not None else float(p[:, 1].max())
    Hm = crown - chin
    band = (np.abs(p[:, 0]) < .03 * Hm) & (p[:, 1] > chin + .6 * Hm) & (p[:, 1] < chin + .7 * Hm)
    zmid = float((p[band, 2].max() + p[band, 2].min()) / 2)
    pl = job["place"]
    s = pl["kit_h"] / Hm
    wid = job["widen"]
    info.update(chin=chin, crown=crown, H=Hm, zmid=zmid, scale=s)

    def to_kit(q):
        q = np.asarray(q, float).reshape(-1, 3)
        return np.stack([q[:, 0] * s * wid + pl["kit_x"], (q[:, 1] - chin) * s + pl["kit_chin"], (q[:, 2] - zmid) * s + pl["kit_z"]], 1)
    p = to_kit(p)
    caps = [(to_kit(a)[0], to_kit(b)[0], (r[0] * s, r[1] * s)) for a, b, r in caps]
    (z1, y1), (z2, y2) = job["cut"]
    c1, c2 = to_kit((0, y1, z1))[0], to_kit((0, y2, z2))[0]

    def above(q):
        """How far points lie above the cut's plane (model units, vertical)."""
        t = (q[:, 2] - c1[2]) / (c2[2] - c1[2])
        return q[:, 1] - (c1[1] + t * (c2[1] - c1[1]))
    # the back and the sides of the skull's underside drawn in to the neck just over the cut, so the nape runs into the neck without a ledge
    nk = job["neck"]
    R_ = np.array(nk["rings"])
    zc, rw, rd = (np.interp(p[:, 1], R_[:, 0], R_[:, q]) for q in (1, 2, 3))
    dx, dz = p[:, 0] - nk["x"], p[:, 2] - zc
    rho = np.sqrt((dx / rw) ** 2 + (dz / rd) ** 2)
    w = (1 - smoothstep(0, job.get("blend", .03), above(p))) * smoothstep(.015, -.03, dz) * (rho > 1.02)
    f = np.where(rho > 1e-6, (rho + (1.02 - rho) * w) / np.maximum(rho, 1e-6), 1.0)
    p[:, 0], p[:, 2] = nk["x"] + dx * f, zc + dz * f
    set_co(me, p * K)
    # 2. cut, the kit's neck added, one surface
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.verts.ensure_lookup_table()
    # the reference's tusks go (the hole closed flat on the face, then remeshed): clean tubes take their place after the decimation, as the
    # kit's own tusks are made (smooth.py `add_cones`), so they stay round and pointed at any triangle count and are one colour
    gone = above(p) < 0
    for a, b, r in caps:
        gone |= capsule(p, a, b, (r[0] * 1.35, r[1] * 1.6)) < 0
    bmesh.ops.delete(bm, geom=[v for v, g in zip(bm.verts, gone) if g], context="VERTS")
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=0)
    rings = []
    seg = 40
    for y, zc, rw, rd in nk["rings"]:
        rings.append([bm.verts.new(np.array([nk["x"] + rw * math.cos(2 * math.pi * i / seg), -(zc + rd * math.sin(2 * math.pi * i / seg)), y]) * K) for i in range(seg)])
    for a, b in zip(rings, rings[1:]):
        for i in range(seg):
            bm.faces.new((a[i], a[(i + 1) % seg], b[(i + 1) % seg], b[i]))
    bm.faces.new(list(reversed(rings[0])))
    bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    SM.apply(ob, "REMESH", mode="VOXEL", voxel_size=job["remesh"] * K)
    # the join smoothed: the neck and a little over the cut
    q = get_co(ob.data) / K
    g = ob.vertex_groups.new(name="join")
    wj = 1 - smoothstep(-.004, .016, above(q))
    for i, w_ in enumerate(wj):
        if w_ > 1e-3:
            g.add([i], float(w_), "REPLACE")
    SM.apply(ob, "LAPLACIANSMOOTH", lambda_factor=1.0, iterations=25, use_volume_preserve=True, use_normalized=True, vertex_group="join")
    SM.apply(ob, "SMOOTH", factor=.5, iterations=2)
    ob.vertex_groups.clear()
    # 3. decimated; the face painted; the tusks ivory
    ob.data.materials.clear()
    for name in (SKIN, IVORY):
        mt = bpy.data.materials.new(name)
        c = [int(name[i:i + 2], 16) / 255 for i in (1, 3, 5)]
        mt.diffuse_color = (c[0], c[1], c[2], 1.0)
        mt.use_nodes = True      # (the glTF exporter writes the Principled node's colour, not the viewport's)
        for nd in mt.node_tree.nodes:
            if nd.type == "BSDF_PRINCIPLED":
                nd.inputs["Base Color"].default_value = (c[0], c[1], c[2], 1.0)
        ob.data.materials.append(mt)
    dense = ob.copy()
    dense.data = ob.data.copy()
    bpy.context.scene.collection.objects.link(dense)
    if job.get("steps"):
        # (the joined, painted-for-tusks surface before the decimation, for the pictures of the steps)
        bpy.ops.object.select_all(action="DESELECT")
        dense.select_set(True)
        bpy.ops.export_scene.gltf(filepath=job["steps"] + "_dense.glb", export_format="GLB", use_selection=True, export_animations=False, export_texcoords=False, export_normals=False)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.to_mesh(ob.data)
    bm.free()
    info["remeshed_triangles"] = len(ob.data.polygons)
    SM.apply(ob, "DECIMATE", ratio=min(1.0, job["faces"] / len(ob.data.polygons)))
    info["tris_before_face"] = sum(len(q_.vertices) - 2 for q_ in ob.data.polygons)
    spec = MH.face_spec(job["name"], MH.figure_of(job["name"]), s, chin) if "face" not in job else job["face"]
    cones = []
    for a, b, r in caps:
        a, b = np.asarray(a), np.asarray(b)
        root = a - (b - a) * .12                                   # (from a little inside the lip)
        ts = np.linspace(0, 1, 10)
        cones.append(dict(path=[list(map(float, root + (b - root) * t)) for t in ts], radii=[float(r[0] * max(0.0, 1 - t ** 1.6) ** .8) for t in ts], color=IVORY))
    spec = dict(spec, cones=cones)
    fjob = dict(face=spec, face_min=.22)
    added = SM.face_split(ob, fjob, K, dense, dense)
    made = SM.add_cones(ob, fjob, K)
    count = SM.face_paint(ob, fjob, K, made)
    pm = list(ob.get("pm", []))
    for poly in ob.data.polygons:
        if poly.index < len(pm) and pm[poly.index] == 1:
            poly.material_index = 1
    info["face_added"], info["painted"] = added, {str(k): v for k, v in count.items()}
    # 4. weights, the armature, the shade
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=job["rig"])
    new = [o for o in bpy.data.objects if o not in before]
    arm = next(o for o in new if o.type == "ARMATURE")
    for o in new:
        if o.type == "MESH":
            bpy.data.objects.remove(o, do_unlink=True)
    q = get_co(ob.data) / K
    yh = pl["kit_chin"]
    wh = smoothstep(yh - 3 * V, yh + .5 * V, q[:, 1])
    gh, gn = ob.vertex_groups.new(name="Head"), ob.vertex_groups.new(name="neck")
    for i, w_ in enumerate(wh):
        if w_ > 1e-3:
            gh.add([i], float(w_), "REPLACE")
        if w_ < 1 - 1e-3:
            gn.add([i], float(1 - w_), "REPLACE")
    ob.data.shade_smooth()
    others = []
    for c in job["context"]:
        a2, m2 = SM.load(c, K)
        for md in list(m2.modifiers):
            m2.modifiers.remove(md)
        m2.parent = None
        m2.matrix_world = Matrix.Identity(4)
        others.append(m2)
        if a2 is not None:
            bpy.data.objects.remove(a2, do_unlink=True)
    SM.shade(ob, others, SM.REACH * K / 2)
    for o in others + [dense]:
        bpy.data.objects.remove(o, do_unlink=True)
    ob.data.transform(Matrix.Scale(1 / K, 4))
    ob.parent = arm
    am = ob.modifiers.new("Armature", "ARMATURE")
    am.object = arm
    ob.name = job["name"]
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    arm.select_set(True)
    bpy.ops.export_scene.gltf(filepath=job["out"], export_format="GLB", use_selection=True, export_animations=False, export_yup=True, export_apply=False,
                              export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_texcoords=False, export_tangents=False)
    print("MESHY " + json.dumps(info), flush=True)


def rot(pt, j):
    hz, hy = j["hinge"]
    a = math.radians(j["angle"])
    dz, dy = pt[2] - hz, pt[1] - hy
    return (pt[0], hy + dz * math.sin(a) + dy * math.cos(a), hz + dz * math.cos(a) - dy * math.sin(a))


main()
