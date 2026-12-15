"""Blender (meshyhair.py's step): a dense Meshy piece (vertex colours) made light and baked. `blender -b --factory-startup --disable-autoexec
-P meshyhair_bl.py -- IN.glb OUTPREFIX TRIS MODE SIZE`. MODE: `sdf:R,V,C,K` (hair: an envelope of the dense piece's points, spheres of radius
R on a grid of voxel V, closed by C, smoothed K times: Meshy's hair is open shells that a remesh tears apart), `octree:D` (a beard: a smooth
remesh of octree depth D), `dec` (a helmet: welded and collapsed, symmetric, its hard edges kept) or `cloth` (the hood: welded and
collapsed as it is, not symmetric: its point falls to one side). Then collapsed to TRIS triangles,
unwrapped on a smoothed copy (the piece's own folds would cut it into thousands of islands) and baked from the dense piece at SIZE: its
colour, ambient occlusion and both pieces' object-space normals (`OUTPREFIX_col.png`, `_ao`, `_nhi`, `_nlo`); the light piece as
`OUTPREFIX_low.npz` (glTF axes).
MODE `bake:KIND:LOW.npz` bakes those four again onto a light piece already made (KIND: the first word of its MODE, for the rays' reach);
MODE `detail:LOW.npz` bakes only the picture of IN.glb (a textured Meshy piece, its own material) onto it (`OUTPREFIX_det.png`)."""
import math
import sys

import bmesh
import bpy
import numpy as np

a = sys.argv[sys.argv.index("--") + 1:]
src, pre, tris, mode, size = a[0], a[1], int(a[2]), a[3], int(a[4])
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
hi = [o for o in bpy.data.objects if o.type == "MESH"][0]
hi.name = "hi"
sc = bpy.context.scene


def light_from(path):
    """The light piece of a `low.npz` (glTF axes) as an object with its UVs."""
    low = np.load(path)
    me = bpy.data.meshes.new("lo")
    me.from_pydata([(x, -z, y) for x, y, z in low["P"]], [], [tuple(int(i) for i in t) for t in low["T"]])
    me.validate()
    me.update()
    uvl = me.uv_layers.new(name="UVMap")
    UV = low["UV"]
    for poly in me.polygons:
        poly.use_smooth = True
        for li in poly.loop_indices:
            u = UV[me.loops[li].vertex_index]
            uvl.data[li].uv = (u[0], 1 - u[1])
    ob = bpy.data.objects.new("lo", me)
    sc.collection.objects.link(ob)
    return ob


given = mode.split(":")[-1] if mode.startswith(("bake:", "detail:")) else None
if given:
    lo = light_from(given)
    envelope = mode.split(":")[1] not in ("dec", "cloth") if mode.startswith("bake:") else True
else:
    envelope = mode not in ("dec", "cloth")
    lo = hi.copy()
    lo.data = hi.data.copy()
    lo.name = "lo"
    sc.collection.objects.link(lo)
    for o in sc.objects:
        o.select_set(False)
    bpy.context.view_layer.objects.active = lo
    lo.select_set(True)
    if mode.startswith("sdf:"):
        R, V, C, K = (float(x) for x in mode[4:].split(","))
        ng = bpy.data.node_groups.new("env", "GeometryNodeTree")
        ng.interface.new_socket("Geometry", in_out="INPUT", socket_type="NodeSocketGeometry")
        ng.interface.new_socket("Geometry", in_out="OUTPUT", socket_type="NodeSocketGeometry")
        gi, go = ng.nodes.new("NodeGroupInput"), ng.nodes.new("NodeGroupOutput")
        mp = ng.nodes.new("GeometryNodeMeshToPoints")
        mp.mode = "VERTICES"
        mp.inputs["Radius"].default_value = R
        ps = ng.nodes.new("GeometryNodePointsToSDFGrid")
        ps.inputs["Radius"].default_value = R
        ps.inputs["Voxel Size"].default_value = V
        o1 = ng.nodes.new("GeometryNodeSDFGridOffset")
        o1.inputs["Distance"].default_value = -C
        o2 = ng.nodes.new("GeometryNodeSDFGridOffset")
        o2.inputs["Distance"].default_value = C
        mn = ng.nodes.new("GeometryNodeSDFGridMean")
        mn.inputs["Width"].default_value = 2
        mn.inputs["Iterations"].default_value = int(K)
        gm = ng.nodes.new("GeometryNodeGridToMesh")
        L = ng.links.new
        L(gi.outputs[0], mp.inputs["Mesh"])
        L(mp.outputs[0], ps.inputs["Points"])
        L(ps.outputs[0], o1.inputs["Grid"])
        L(o1.outputs[0], o2.inputs["Grid"])
        L(o2.outputs[0], mn.inputs["Grid"])
        L(mn.outputs[0], gm.inputs["Grid"])
        L(gm.outputs[0], go.inputs[0])
        m = lo.modifiers.new("g", "NODES")
        m.node_group = ng
        bpy.ops.object.modifier_apply(modifier="g")
    elif mode.startswith("octree:"):
        m = lo.modifiers.new("r", "REMESH")
        m.mode = "SMOOTH"
        m.octree_depth = int(mode[7:])
        m.scale = .9
        m.use_remove_disconnected = False
        bpy.ops.object.modifier_apply(modifier="r")
    else:
        bm = bmesh.new()
        bm.from_mesh(lo.data)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
        bm.to_mesh(lo.data)
        bm.free()
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    print("REMESHED", len(lo.data.polygons), flush=True)
    m = lo.modifiers.new("d", "DECIMATE")
    m.decimate_type = "COLLAPSE"
    n0 = sum(len(p.vertices) - 2 for p in lo.data.polygons)
    m.ratio = min(1.0, tris / max(1, n0))
    m.use_collapse_triangulate = True
    if mode == "dec":
        m.use_symmetry = True
        m.symmetry_axis = "X"
    bpy.ops.object.modifier_apply(modifier="d")
    for uv in list(lo.data.uv_layers):
        lo.data.uv_layers.remove(uv)
    lo.data.uv_layers.new(name="UVMap")
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.quads_convert_to_tris()
    bpy.ops.object.mode_set(mode="OBJECT")
    keep = [v.co.copy() for v in lo.data.vertices]
    bpy.ops.object.mode_set(mode="EDIT")
    if mode != "dec":
        bpy.ops.mesh.vertices_smooth(factor=.5, repeat=40)
    bpy.ops.uv.smart_project(angle_limit=math.radians(89 if mode != "dec" else 60), island_margin=.004, area_weight=0.0, scale_to_bounds=True)
    bpy.ops.object.mode_set(mode="OBJECT")
    for v, c in zip(lo.data.vertices, keep):
        v.co = c
    for p in lo.data.polygons:
        p.use_smooth = True
    for ca in list(lo.data.color_attributes):
        lo.data.color_attributes.remove(ca)
    print("LOW", len(lo.data.polygons), len(lo.data.vertices), flush=True)

# (what the bake reads off the dense piece: its vertex colours, or its own picture (`detail`), as light)
mh = hi.active_material if mode.startswith("detail:") else bpy.data.materials.new("mh")
if mh.node_tree is None:
    mh.use_nodes = True
nt = mh.node_tree
tex = [n.name for n in nt.nodes if n.type == "TEX_IMAGE"] if mode.startswith("detail:") else []
for n in list(nt.nodes):
    if n.name not in tex:
        nt.nodes.remove(n)
em, out = nt.nodes.new("ShaderNodeEmission"), nt.nodes.new("ShaderNodeOutputMaterial")
nt.links.new(em.outputs[0], out.inputs[0])
if tex:
    nt.links.new(nt.nodes[tex[0]].outputs["Color"], em.inputs["Color"])
else:
    vc = nt.nodes.new("ShaderNodeVertexColor")
    vc.layer_name = hi.data.color_attributes[0].name
    nt.links.new(vc.outputs["Color"], em.inputs["Color"])
    hi.data.materials.clear()
    hi.data.materials.append(mh)
ml = bpy.data.materials.new("ml")
if ml.node_tree is None:
    ml.use_nodes = True
lo.data.materials.clear()
lo.data.materials.append(ml)
dims = max(hi.dimensions)
w = bpy.data.worlds.new("w")
sc.world = w
w.light_settings.distance = .03 * dims
sc.render.engine = "CYCLES"
sc.cycles.device = "CPU"
sc.render.threads_mode = "FIXED"
sc.render.threads = 12
bk = sc.render.bake
# (a hair's envelope and a beard's smooth remesh stand off the dense piece by up to about the spheres' radius and the closing: the rays
# start that far out and reach as far in again; at half that, most of a hair piece's texels were missed and filled from their neighbours
# as dark blotches. The helmet, only collapsed, lies on its dense piece)
reach = .04 if envelope else .01 * dims
bk.cage_extrusion = reach
bk.max_ray_distance = 2.5 * reach
bk.margin = 6


def bake(kind, name, sel=True, samples=16, **kw):
    sc.cycles.samples = samples
    img = bpy.data.images.new(name, size, size, float_buffer=False)
    img.colorspace_settings.name = "sRGB" if name in ("col", "det") else "Non-Color"
    node = ml.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = img
    ml.node_tree.nodes.active = node
    for o in sc.objects:
        o.select_set(False)
    if sel:
        hi.select_set(True)
    lo.select_set(True)
    bpy.context.view_layer.objects.active = lo
    bk.use_selected_to_active = sel
    bpy.ops.object.bake(type=kind, **kw)
    img.filepath_raw = f"{pre}_{name}.png"
    img.file_format = "PNG"
    img.save()
    print("BAKED", name, flush=True)


if mode.startswith("detail:"):
    bake("EMIT", "det", samples=4)
    sys.exit(0)
bake("EMIT", "col")
bake("AO", "ao", samples=64)
bake("NORMAL", "nhi", normal_space="OBJECT")
bake("NORMAL", "nlo", sel=False, normal_space="OBJECT")
if given:
    sys.exit(0)
me = lo.data
me.calc_loop_triangles()
uvd = me.uv_layers.active.data
key, P, UV, T = {}, [], [], []
for lt in me.loop_triangles:
    tri = []
    for li, vi in zip(lt.loops, lt.vertices):
        u = uvd[li].uv
        k = (vi, round(u.x, 6), round(u.y, 6))
        if k not in key:
            key[k] = len(P)
            co = me.vertices[vi].co
            P.append((co.x, co.z, -co.y))
            UV.append((u.x, 1 - u.y))
        tri.append(key[k])
    T.append(tri)
np.savez(f"{pre}_low.npz", P=np.array(P), UV=np.array(UV), T=np.array(T))
print("WRITTEN", len(P), len(T), flush=True)
