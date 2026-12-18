"""blender -b -P lowbeast_ao.py -- JOB.npz OUT.npz: the baked shade of the light creatures (lowbeast.py), as lowpoly_ao.py bakes the
bodies' (smooth.py `shade`), in the creatures' own units: JOB.npz has `n`, and per mesh k `P<k>`, `T<k>` and `reach<k>` (how far the
shade looks, in those units). OUT.npz: `ao<k>` per vertex."""
import os
import sys

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import smooth  # noqa: E402


def main():
    a = sys.argv[sys.argv.index("--") + 1:]
    job = np.load(a[0])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    out = {}
    for k in range(int(job["n"])):
        P = np.asarray(job[f"P{k}"], float)
        me = bpy.data.meshes.new(f"m{k}")
        me.from_pydata(np.c_[P[:, 0], -P[:, 2], P[:, 1]].tolist(), [], np.asarray(job[f"T{k}"], int).tolist())
        me.update()
        s = bpy.data.objects.new(f"m{k}", me)
        bpy.context.scene.collection.objects.link(s)
        smooth.shade(s, [], float(job[f"reach{k}"]))
        col = np.zeros(len(me.vertices) * 4, np.float32)
        me.color_attributes.active_color.data.foreach_get("color", col)
        out[f"ao{k}"] = col.reshape(-1, 4)[:, 0]
        bpy.data.objects.remove(s, do_unlink=True)
        bpy.data.meshes.remove(me)
    np.savez(a[1], **out)


main()
