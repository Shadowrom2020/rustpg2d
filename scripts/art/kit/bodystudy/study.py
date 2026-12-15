"""The body study's figures: today's (the starter library's files) and the light meshes (lowpoly.py), built once into
$STUDY_OUT/models with the kit's baked shade, and the files a figure is drawn from."""
import json
import os
import subprocess
import sys
import tempfile
import time

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)
import glbmesh  # noqa: E402
import lowpoly as L  # noqa: E402
import posekit as pk  # noqa: E402
from sheet import BLENDER  # noqa: E402

OUT = os.environ.get("STUDY_OUT", "/home/shadowrom/Projects/rust2d/target/kit-body-study")
MODELS = f"{OUT}/models"
LIB = pk.LIB
BUILDS = dict(slight="slim", standard="medium", broad="muscular")
HAIR = dict(hero="kit_hair_short_hero", heroine="kit_hair_bun_heroine")
TODAY_OUTFIT = dict(bare=None, shirt="clothes", plate="plate_armor", robe="robe")


def head_files(name, hair=True):
    return [f"{LIB}/{name}.glb"] + ([f"{LIB}/{HAIR[name]}.glb"] if hair else [])


def today(name, kind, outfit):
    """Today's outfit file (None: there is none, a bare body)."""
    st = TODAY_OUTFIT[outfit]
    if st is None:
        return None
    t = "medium" + ("" if kind == "medium" else f"_{kind}")
    return f"{LIB}/kit_{st}_{t}_{'f' if name == 'heroine' else 'm'}.glb"


def light_path(name, kind, variant, outfit, hand=None, handle=False, ref=True):
    return f"{MODELS}/lp_{name}_{kind}_{variant}_{outfit}{'_' + hand if hand else ''}{'_h' if handle else ''}{'' if ref else '_oldprop'}.glb"


def build_light(specs, ao=True):
    """Builds the light meshes of `specs` [(name, kind, variant, outfit, hand, handle)] that aren't there, with their shade (one Blender
    run for all). Returns {spec: (path, counts)}."""
    os.makedirs(MODELS, exist_ok=True)
    out, todo = {}, []
    for sp in specs:
        path = light_path(*sp)
        if os.path.exists(path) and os.path.exists(path + ".json"):
            out[sp] = (path, json.load(open(path + ".json")))
        else:
            todo.append(sp)
    if not todo:
        return out
    meshes, heads = [], {}
    t0 = time.time()
    for sp in todo:
        b = L.Body(sp[0], sp[1], sp[2], sp[3], hand=sp[4], handle=sp[5], ref=sp[6] if len(sp) > 6 else True)
        m = b.mesh()
        P, T = np.array(m.P), L.triangles(m)[0]
        meshes.append((sp, b, m, P, T))
        heads.setdefault(sp[0], None)
    t_build = time.time() - t0
    aos = {}
    if ao:
        arrays, hk = {}, {}
        for i, h in enumerate(heads):
            g = glbmesh.load(f"{LIB}/{h}.glb")
            arrays[f"CP{i}"], arrays[f"CT{i}"] = g["P"].astype(np.float32), g["T"].astype(np.int32)
            hk[h] = i
        n = len(meshes)
        for k, (sp, b, m, P, T) in enumerate(meshes):
            arrays[f"P{k}"], arrays[f"T{k}"], arrays[f"ctx{k}"] = P.astype(np.float32), T.astype(np.int32), np.array([hk[sp[0]]])
            # (and the same body with its arms raised sideways: the armpit's shade is taken from there, round 2)
            arrays[f"P{n + k}"], arrays[f"T{n + k}"], arrays[f"ctx{n + k}"] = L.abducted(b, m).astype(np.float32), T.astype(np.int32), np.array([hk[sp[0]]])
        arrays["n"] = np.array(2 * n)
        os.makedirs(f"{OUT}/tmp", exist_ok=True)
        fd, job = tempfile.mkstemp(suffix=".npz", dir=f"{OUT}/tmp")
        os.close(fd)
        res = job[:-4] + "_ao.npz"
        np.savez(job, **arrays)
        t1 = time.time()
        r = subprocess.run([BLENDER, "-b", "--factory-startup", "-P", f"{os.path.dirname(HERE)}/lowpoly_ao.py", "--", job, res], capture_output=True, text=True)
        if r.returncode != 0 or not os.path.exists(res):
            raise SystemExit(f"shade failed:\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
        got = np.load(res)
        aos = {}
        for k, (sp, b, m, P, T) in enumerate(meshes):
            mk = L.armpit_mask(b, P)
            rest, up = got[f"ao{k}"], got[f"ao{n + k}"]
            aos[k] = rest * (1 - mk) + np.maximum(rest, up) * mk
        os.remove(job)
        os.remove(res)
        print(f"  shaded {len(meshes)} light meshes in {time.time() - t1:.0f} s", flush=True)
    for k, (sp, b, m, P, T) in enumerate(meshes):
        path = light_path(*sp)
        c = L.write_mesh(m, b.rig, path, aos.get(k))
        c["build_s"] = round(t_build / len(meshes), 2)
        json.dump(c, open(path + ".json", "w"))
        out[sp] = (path, c)
    return out


def spec(name, kind="medium", variant="B", outfit="bare", hand=None, handle=False, ref=True):
    """(`ref` False: today's proportions on the light mesh, for the proportions sheet.)"""
    return (name, kind, variant, outfit, hand, handle) + (() if ref else (False,))


def figure_files(name, body, hair=True):
    return head_files(name, hair) + [body]
