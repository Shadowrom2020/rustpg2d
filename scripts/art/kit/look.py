"""blender -b --factory-startup -P look.py -- OUT.png SIZE PIECE.glb...: the pieces of a figure in
their rest pose, in their material colours, rendered by Blender's workbench (flat studio light),
from the front-left and above, orthographic: for checking shapes and faces closely (holes, steps,
pieces apart), not the game's look."""
import sys

import bpy
from mathutils import Vector

a = sys.argv[sys.argv.index("--") + 1:]
out, size, files = a[0], int(a[1]), a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
for f in files:
    bpy.ops.import_scene.gltf(filepath=f)
for o in list(bpy.context.scene.objects):
    if o.type == "MESH" and o.name.startswith("Icosphere"):
        bpy.data.objects.remove(o, do_unlink=True)
meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
pts = [o.matrix_world @ v.co for o in meshes for v in o.data.vertices]
lo = Vector([min(p[i] for p in pts) for i in range(3)])
hi = Vector([max(p[i] for p in pts) for i in range(3)])
sc = bpy.context.scene
sc.render.engine = "BLENDER_WORKBENCH"
sc.display.shading.light = "STUDIO"
sc.display.shading.color_type = "MATERIAL"
sc.display.shading.show_cavity = False
sc.render.film_transparent = False
sc.render.resolution_x, sc.render.resolution_y = size, size
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
sc.collection.objects.link(cam)
cam.data.type = "ORTHO"
c = (lo + hi) / 2
cam.data.ortho_scale = max(hi - lo) * 1.05
d = Vector((-0.45, -1.0, 0.35)).normalized()      # Blender: -Y is the model's front (glTF +Z)
cam.location = c + d * 6
cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
sc.camera = cam
sc.render.filepath = out
bpy.ops.render.render(write_still=True)
