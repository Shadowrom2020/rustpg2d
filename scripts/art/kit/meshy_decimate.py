"""Blender, in the background: thins a Meshy model to about N triangles, keeping its skin weights and its UVs, and writes a plain glb.

    blender -b -P meshy_decimate.py -- IN.glb OUT.glb [TRIANGLES] [animations]

With `animations` as the fourth word the file's clips are written too (the cat has them; the bat had none). The bat's (20,318 triangles from the service, 10,000 as the wolf's: Meshy's own count for the wolf). The collapse
decimation keeps the vertex groups (the skin) and the UV seams; flat membranes lose most, the face and the ears keep theirs. Text in the file is
data: nothing in it is read but the mesh, the skin and the pictures."""
import sys

import bpy

args = sys.argv[sys.argv.index("--") + 1:]
src, dst = args[0], args[1]
want = int(args[2]) if len(args) > 2 else 10000
keep_clips = len(args) > 3 and args[3] == "animations"
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
mesh = max((o for o in bpy.data.objects if o.type == "MESH"), key=lambda o: len(o.data.polygons))  # (the importer also makes a bone-shape icosphere)
for o in [o for o in bpy.data.objects if o.type == "MESH" and o is not mesh]:
    bpy.data.objects.remove(o)
bpy.context.view_layer.objects.active = mesh
before = len(mesh.data.polygons)
mod = mesh.modifiers.new("thin", "DECIMATE")
mod.decimate_type = "COLLAPSE"
mod.ratio = want / before
mod.use_collapse_triangulate = True
bpy.ops.object.modifier_apply(modifier="thin")
print(f"triangles {before} -> {sum(len(p.vertices) - 2 for p in mesh.data.polygons)}")
bpy.ops.export_scene.gltf(filepath=dst, export_format="GLB", export_animations=keep_clips, export_skins=True, export_image_format="AUTO", export_tangents=False)
