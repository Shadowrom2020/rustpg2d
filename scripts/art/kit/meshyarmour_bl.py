"""Blender (meshyarmour.py's step): a textured mesh welded and collapsed to a number of triangles, symmetric in X, its texture
coordinates kept. `blender -b --factory-startup --disable-autoexec -P meshyarmour_bl.py -- IN.glb OUT.glb TRIS [free]` (`free`: not symmetric, for one
gauntlet).

Welding first matters: a Meshy file is split at every texture seam, and collapsing it unwelded tears thousands of cracks."""
import sys

import bmesh
import bpy

a = sys.argv[sys.argv.index("--") + 1:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=a[0], merge_vertices=True)
o = [o for o in bpy.data.objects if o.type == "MESH"][0]
bpy.context.view_layer.objects.active = o
bpy.ops.object.mode_set(mode="EDIT")
bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.mesh.remove_doubles(threshold=1e-6)
bpy.ops.object.mode_set(mode="OBJECT")
n0 = len(o.data.polygons)
m = o.modifiers.new("d", "DECIMATE")
m.decimate_type = "COLLAPSE"
m.ratio = min(1.0, int(a[2]) / n0)
m.use_symmetry = len(a) < 4 or a[3] != "free"
m.symmetry_axis = "X"
m.use_collapse_triangulate = True
bpy.ops.object.modifier_apply(modifier="d")
bm = bmesh.new()
bm.from_mesh(o.data)
print("DECIMATED", n0, "->", len(o.data.polygons), "open edges", sum(1 for e in bm.edges if e.is_boundary))
bm.free()
bpy.ops.export_scene.gltf(filepath=a[1], export_format="GLB", use_selection=False, export_yup=True, export_materials="EXPORT", export_image_format="JPEG",
                          export_jpeg_quality=95, export_animations=False, export_skins=False)
