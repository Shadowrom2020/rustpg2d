"""blender -b -P render_bl.py -- JOB.npz: renders posed figures (the body study's close-ups) with Blender's Workbench, one PNG a cell.

JOB.npz holds `spec` (JSON: a list of cells: out, yaw, pitch, center (x, y, z in the kit's axes), height (the view's height, model
units), size (pixels, w h)) and each cell's meshes as `c<K>_<M>_P`, `_T`, `_C` (positions in the kit's axes, y up; triangles; colours
0..1, the kit's sRGB hex values). The background is transparent; sheet.py puts it on a plain one."""
import json
import math
import sys

import bpy
import numpy as np


def srgb_to_linear(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def setup():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.engine = "BLENDER_WORKBENCH"
    sc.display.shading.light = "STUDIO"
    sc.display.shading.color_type = "VERTEX"
    sc.display.shading.show_cavity = False
    sc.display.shading.show_object_outline = False
    sc.display.shading.show_specular_highlight = False
    sc.render.film_transparent = True
    sc.view_settings.view_transform = "Standard"
    sc.render.image_settings.file_format = "PNG"
    sc.render.image_settings.color_mode = "RGBA"
    sc.display.render_aa = "8"
    cam = bpy.data.cameras.new("cam")
    cam.type = "ORTHO"
    co = bpy.data.objects.new("cam", cam)
    sc.collection.objects.link(co)
    sc.camera = co
    return sc, co


def mesh(name, P, T, C, N=None):
    P = np.asarray(P, float)
    V = np.c_[P[:, 0], -P[:, 2], P[:, 1]]              # (the kit's y up, z forward -> Blender's z up, -y forward)
    me = bpy.data.meshes.new(name)
    me.from_pydata(V.tolist(), [], np.asarray(T, int).tolist())
    me.update()
    attr = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    lin = srgb_to_linear(np.asarray(C, float))
    attr.data.foreach_set("color", np.c_[lin, np.ones(len(lin))].astype(np.float32).ravel())
    me.color_attributes.active_color = attr
    for p in me.polygons:
        p.use_smooth = True
    if N is not None and np.abs(N).sum() > 0:            # (the file's own normals: an item's, as the engine shades it)
        N = np.asarray(N, float)
        me.normals_split_custom_set_from_vertices(np.c_[N[:, 0], -N[:, 2], N[:, 1]].tolist())
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def main():
    job = np.load(sys.argv[sys.argv.index("--") + 1], allow_pickle=False)
    spec = json.loads(str(job["spec"]))
    sc, co = setup()
    for k, cell in enumerate(spec):
        for ob in [o for o in sc.collection.objects if o.type == "MESH"]:
            me = ob.data
            bpy.data.objects.remove(ob, do_unlink=True)
            bpy.data.meshes.remove(me)
        m = 0
        while f"c{k}_{m}_P" in job:
            mesh(f"m{m}", job[f"c{k}_{m}_P"], job[f"c{k}_{m}_T"], job[f"c{k}_{m}_C"], job[f"c{k}_{m}_N"] if f"c{k}_{m}_N" in job else None)
            m += 1
        w, h = cell["size"]
        sc.render.resolution_x, sc.render.resolution_y = int(w), int(h)
        co.data.ortho_scale = float(cell["height"]) * max(1.0, w / h)
        yaw, pitch = math.radians(cell["yaw"]), math.radians(cell.get("pitch", 0.0))
        cx, cy, cz = cell["center"]
        target = np.array([cx, -cz, cy])
        d = np.array([math.sin(yaw) * math.cos(pitch), -math.cos(yaw) * math.cos(pitch), math.sin(pitch)])
        co.location = (target + d * 10).tolist()
        # look at the target
        f = -d / np.linalg.norm(d)
        up = np.array([0, 0, 1.0])
        r = np.cross(f, up)
        r /= np.linalg.norm(r)
        u = np.cross(r, f)
        from mathutils import Matrix
        rot = Matrix(((r[0], u[0], -f[0]), (r[1], u[1], -f[1]), (r[2], u[2], -f[2])))
        co.rotation_euler = rot.to_euler()
        sc.render.filepath = cell["out"]
        bpy.ops.render.render(write_still=True)
        print("RENDERED", cell["out"], flush=True)


main()
