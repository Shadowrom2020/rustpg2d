"""blender -b -P ao_bl.py -- JOB.npz OUT.npz: the kit's baked shade (smooth.py `shade`: ambient occlusion in the rest pose, a grey per
vertex) for light meshes, against the pieces they are worn with. JOB.npz: `n`, and per mesh k `P<k>`, `T<k>` (kit axes) and `ctx<k>`
(the indices of the context meshes `CP<i>`, `CT<i>`). OUT.npz: `ao<k>` per vertex."""
import os
import sys

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import smooth  # noqa: E402


def obj(name, P, T):
    P = np.asarray(P, float)
    V = np.c_[P[:, 0], -P[:, 2], P[:, 1]]
    me = bpy.data.meshes.new(name)
    me.from_pydata(V.tolist(), [], np.asarray(T, int).tolist())
    me.update()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def main():
    a = sys.argv[sys.argv.index("--") + 1:]
    job = np.load(a[0])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    ctx = {}
    i = 0
    while f"CP{i}" in job:
        ctx[i] = obj(f"ctx{i}", job[f"CP{i}"], job[f"CT{i}"])
        i += 1
    out = {}
    for k in range(int(job["n"])):
        s = obj(f"m{k}", job[f"P{k}"], job[f"T{k}"])
        others = [ctx[int(c)] for c in job[f"ctx{k}"]]
        smooth.shade(s, others, smooth.REACH)
        attr = s.data.color_attributes.active_color
        col = np.zeros(len(s.data.vertices) * 4, np.float32)
        attr.data.foreach_get("color", col)
        out[f"ao{k}"] = col.reshape(-1, 4)[:, 0]
        me = s.data
        bpy.data.objects.remove(s, do_unlink=True)
        bpy.data.meshes.remove(me)
        print("AO", k, flush=True)
    np.savez(a[1], **out)


main()
