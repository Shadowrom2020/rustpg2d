"""Low-poly against voxel: one body and one outfit (the standard man in his shirt) built three ways, with what each costs.

  python3 routes.py            all three, then the table ($STUDY_OUT/routes/routes.json)

1. today: the kit's own route for `kit_clothes_medium_m` (figure.py voxels, then smooth.py: voxel remesh, smoothing, decimate to
   8000 faces, the shade, weights by data transfer).
2. voxel: the light body of variant B (lowpoly.py) voxelised on the kit's grain (0.045 / 4 m), each cell taking the colour and the
   weights of the nearest light vertex, then smoothed by smooth.py exactly as today's outfit: the same shape through today's route.
3. light: the same light body written directly (lowpoly.py, one subdivision), its shade baked by ao_bl.py.

Each step runs in a process of its own so its peak memory (the largest resident size) and time are its own; Blender runs through
$BLENDER (the wrapper, which also logs its peak)."""
import json
import os
import resource
import shutil
import subprocess
import sys
import time

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)
OUT = os.environ.get("STUDY_OUT", "/home/shadowrom/Projects/rust2d/target/kit-body-study")
W = f"{OUT}/routes"
BLENDER = os.environ.get("BLENDER", "/home/shadowrom/Projects/rust2d/target/meshy-heads-pilot/work/tools/bin/blender")
KIT = os.path.dirname(HERE)


def child(fn, *args):
    """Runs `python3 routes.py --step fn args…` and returns its result with its own peak and time."""
    t = time.time()
    r = subprocess.run([sys.executable, __file__, "--step", fn, *args], capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"{fn} failed:\n{r.stdout[-3000:]}\n{r.stderr[-3000:]}")
    got = json.loads(r.stdout.strip().splitlines()[-1])
    got.update(seconds=round(time.time() - t, 2))
    return got


def blender(script, *args):
    """A Blender run (through the wrapper): its seconds and peak (the children's largest resident size, as the wrapper logs it)."""
    t = time.time()
    r = subprocess.run([sys.executable, "-c", "import resource,subprocess,sys,json; r=subprocess.run(sys.argv[1:]); "
                        "print(json.dumps(dict(rc=r.returncode, peak_mb=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss/1024)))",
                        BLENDER, "-b", "--factory-startup", "-P", script, "--", *args], capture_output=True, text=True)
    got = json.loads(r.stdout.strip().splitlines()[-1])
    if got["rc"] != 0:
        raise SystemExit(f"blender {script} failed: {r.stdout[-3000:]} {r.stderr[-3000:]}")
    return dict(seconds=round(time.time() - t, 1), peak_mb=round(got["peak_mb"]))


def peak():
    return round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024)


# ------------------------------------------------------------------ steps (each in its own process)
def step_today_voxels(out):
    import kit
    t = time.time()
    models, _ = kit.everything()
    makers = {mid: make for mid, make, _ in models if make}
    st = makers["kit_clothes_medium_m"]().export(f"{out}/today_vox.glb", check=False)
    makers["hero"]().export(f"{out}/hero_vox.glb", check=False)
    return dict(vertices=st["vertices"], triangles=st["triangles"], build_s=round(time.time() - t, 2), peak_mb=peak())


def step_light(out):
    import lowpoly as L
    t = time.time()
    b = L.Body("hero", "medium", "B", "shirt")
    m = b.mesh()
    np.savez(f"{out}/light_mesh.npz", P=np.array(m.P), W=np.array(m.W), T=L.triangles(m)[0], C=np.array(L.triangles(m)[1]))
    c = L.write_mesh(m, b.rig, f"{out}/light_noshade.glb")
    return dict(vertices=c["vertices"], triangles=c["triangles"], build_s=round(time.time() - t, 2), peak_mb=peak())


def components(T, n):
    parent = np.arange(n)

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    for a, b, c in T:
        ra, rb, rc = find(a), find(b), find(c)
        parent[rb] = ra
        parent[find(rc)] = ra
    roots = np.array([find(i) for i in range(n)])
    return roots[T[:, 0]]


def step_voxelise(out):
    """The light mesh as the kit's voxels: a cell is inside when a ray along z through its centre crosses a closed piece an odd number
    of times before it (pieces one by one, then joined); its colour and weights are the nearest light vertex's."""
    import lowpoly as L
    import kitlib
    from figure import V
    t = time.time()
    d = np.load(f"{out}/light_mesh.npz")
    P, Wt, T, C = d["P"], d["W"], d["T"], d["C"]
    lo, hi = P.min(0) - V, P.max(0) + V
    nx, ny, nz = (np.ceil((hi - lo) / V)).astype(int)
    occ = np.zeros((nx, ny, nz), bool)
    comp = components(T, len(P))
    for c in np.unique(comp):
        tri = T[comp == c]
        cross = {}
        for a, b, cc in tri:
            p0, p1, p2 = P[a], P[b], P[cc]
            x0, x1 = min(p0[0], p1[0], p2[0]), max(p0[0], p1[0], p2[0])
            y0, y1 = min(p0[1], p1[1], p2[1]), max(p0[1], p1[1], p2[1])
            i0, i1 = int(np.ceil((x0 - lo[0]) / V - .5)), int(np.floor((x1 - lo[0]) / V - .5))
            j0, j1 = int(np.ceil((y0 - lo[1]) / V - .5)), int(np.floor((y1 - lo[1]) / V - .5))
            if i1 < i0 or j1 < j0:
                continue
            ii, jj = np.meshgrid(np.arange(i0, i1 + 1), np.arange(j0, j1 + 1), indexing="ij")
            px, py = lo[0] + (ii + .5) * V, lo[1] + (jj + .5) * V
            den = (p1[1] - p2[1]) * (p0[0] - p2[0]) + (p2[0] - p1[0]) * (p0[1] - p2[1])
            if abs(den) < 1e-14:
                continue
            l0 = ((p1[1] - p2[1]) * (px - p2[0]) + (p2[0] - p1[0]) * (py - p2[1])) / den
            l1 = ((p2[1] - p0[1]) * (px - p2[0]) + (p0[0] - p2[0]) * (py - p2[1])) / den
            l2 = 1 - l0 - l1
            inside = (l0 >= 0) & (l1 >= 0) & (l2 > 0)
            z = l0 * p0[2] + l1 * p1[2] + l2 * p2[2]
            for i, j, zz in zip(ii[inside], jj[inside], z[inside]):
                cross.setdefault((i, j), []).append(zz)
        for (i, j), zs in cross.items():
            zs = sorted(zs)
            for k in range(0, len(zs) - 1, 2):
                k0, k1 = int(np.ceil((zs[k] - lo[2]) / V - .5)), int(np.floor((zs[k + 1] - lo[2]) / V - .5))
                if k1 >= k0:
                    occ[i, j, k0:k1 + 1] = True
    # surface cells, their nearest light vertex (in chunks: no k-d tree here)
    pad = np.pad(occ, 1)
    surf = occ & ~(pad[2:, 1:-1, 1:-1] & pad[:-2, 1:-1, 1:-1] & pad[1:-1, 2:, 1:-1] & pad[1:-1, :-2, 1:-1] & pad[1:-1, 1:-1, 2:] & pad[1:-1, 1:-1, :-2])
    idx = np.argwhere(surf)
    centre = lo + (idx + .5) * V
    near = np.empty(len(idx), int)
    for s in range(0, len(idx), 2000):
        dd = ((centre[s:s + 2000, None, :] - P[None, :, :]) ** 2).sum(-1)
        near[s:s + 2000] = dd.argmin(1)
    # a vertex's colour: the colour most of its faces have
    vc = {}
    for (a, b, cc), col in zip(T, C):
        for v in (a, b, cc):
            vc.setdefault(int(v), []).append(str(col))
    vcol = {v: max(set(cs), key=cs.count) for v, cs in vc.items()}
    b = L.Body("hero", "medium", "B", "shirt")
    mesh = kitlib.Mesh(b.rig)
    joints = b.rig.joints
    names = [b.rig.json_nodes()[j]["name"] for j in joints]
    cell = {tuple(c): n for c, n in zip(idx.tolist(), near.tolist())}
    for (i, j, k), n in cell.items():
        w = {names[q]: float(Wt[n][q]) for q in np.argsort(-Wt[n])[:4] if Wt[n][q] > 1e-3}
        col = vcol[n]
        for dx, dy, dz in kitlib.Vox.DIRS:
            a, bb, cc = i + dx, j + dy, k + dz
            if 0 <= a < nx and 0 <= bb < ny and 0 <= cc < nz and occ[a, bb, cc]:
                continue
            u = 0 if dx else (1 if dy else 2)
            ax = [q for q in range(3) if q != u]
            base = np.array([i, j, k], float) + (np.array([dx, dy, dz]) > 0)
            q = []
            for da, db in ((0, 0), (1, 0), (1, 1), (0, 1)):
                p = base.copy()
                p[ax[0]] += da
                p[ax[1]] += db
                q.append(lo + p * V)
            mesh.quad(col, *q, w, np.array([dx, dy, dz], float))
    st = mesh.export(f"{out}/voxel_vox.glb", check=False)
    return dict(vertices=st["vertices"], triangles=st["triangles"], cells=int(occ.sum()), build_s=round(time.time() - t, 2), peak_mb=peak())


# ------------------------------------------------------------------ the whole comparison
def smooth_job(out, src, dst):
    import figure as F
    shutil.copyfile(src, dst)
    job = [dict(file=dst, mode="body", head="", scale=float(F.R / F.R0), faces=8000, context=[f"{out}/hero_vox.glb"])]
    path = dst + ".job.json"
    json.dump(job, open(path, "w"))
    return path


def counts(path):
    from kitlib import read_glb
    doc, _ = read_glb(path)
    v = t = 0
    for p in doc["meshes"][0]["primitives"]:
        v += doc["accessors"][p["attributes"]["POSITION"]]["count"]
        t += doc["accessors"][p["indices"]]["count"] // 3
    return dict(vertices=v, triangles=t, bytes=os.path.getsize(path))


def main():
    os.makedirs(W, exist_ok=True)
    smooth = f"{KIT}/smooth.py"
    res = {}
    a = child("today_voxels", W)
    s = blender(smooth, smooth_job(W, f"{W}/today_vox.glb", f"{W}/today.glb"))
    res["today"] = dict(voxels=a, smooth=s, file=counts(f"{W}/today.glb"), path=f"{W}/today.glb")
    li = child("light", W)
    vx = child("voxelise", W)
    s = blender(smooth, smooth_job(W, f"{W}/voxel_vox.glb", f"{W}/voxel.glb"))
    res["voxel"] = dict(voxels=vx, smooth=s, file=counts(f"{W}/voxel.glb"), path=f"{W}/voxel.glb")
    # the light route's shade: the study's own build (ao_bl.py, one Blender run), timed here
    import study as ST
    for f in os.listdir(ST.MODELS):
        if f.startswith("lp_hero_medium_B_shirt.glb"):
            os.remove(f"{ST.MODELS}/{f}")
    t = time.time()
    ST.build_light([ST.spec("hero", "medium", "B", "shirt")])
    shade_s = round(time.time() - t, 1)
    line = open("/home/shadowrom/Projects/rust2d/target/meshy-heads-pilot/work/peak.log").read().strip().splitlines()[-1]
    shade_peak = round(float(line.split("peak=")[1].split("GB")[0]) * 1024)
    shutil.copyfile(ST.light_path("hero", "medium", "B", "shirt"), f"{W}/light.glb")
    res["light"] = dict(build=li, shade=dict(seconds=shade_s, peak_mb=shade_peak), file=counts(f"{W}/light.glb"), path=f"{W}/light.glb")
    json.dump(res, open(f"{W}/routes.json", "w"), indent=1)
    print(json.dumps(res, indent=1))


def sheets():
    """The three files side by side where they bend: close (Blender) and at the game's size (model_sheet)."""
    import gamesize as G
    import sheets as SH
    import study as ST
    from PIL import Image, ImageDraw
    import sheet as S
    rows = [("today's route\n(today's body)", ST.figure_files("hero", f"{W}/today.glb")), ("voxel route\n(the light body\nvoxelised)", ST.figure_files("hero", f"{W}/voxel.glb")),
            ("light route\n(the light body)", ST.figure_files("hero", f"{W}/light.glb"))]
    cols = [("rest", "rest", 0.0, 30, "upper"), ("raised", "shoulder: raised", 0.0, 35, "upper"), ("raised", "raised, from behind", 0.0, 150, "upper"),
            ("reach", "elbow: reaching", 0.0, 80, "upper"), ("Heavy_Hammer_Swing", "elbow: hammer up", .58, 60, "upper"),
            ("Chair_Sit_Idle_M", "knee: sitting", .2, 70, None), ("Heavy_Hammer_Swing", "knee: the blow", .8, 60, None)]
    a = SH.grid(rows, cols, f"{SH.SHEETS}/2_routes_bends.png", title="Low-poly against voxel: the standard man in his shirt where he bends (close)",
                size=(260, 340), cell=(210, 275), label_w=130)
    ims = []
    for label, files in rows:
        tag = label.split("\n")[0].split(" ")[0]
        p = G.model_sheet(files, f"{OUT}/game/cells/route_{tag}_down.png", "down", anims="idle,walk,craft", moments=6)
        ims.append((label, Image.open(p)))
    lw = 130
    Wd, H = lw + ims[0][1].width, 34 + sum(im.height + 4 for _, im in ims)
    assert Wd <= 2048 and H <= 2048
    out = Image.new("RGB", (Wd, H), S.BG)
    dr = ImageDraw.Draw(out)
    dr.text((8, 8), "Low-poly against voxel at the game's size (model_sheet)", fill=(20, 20, 20), font=S.font(16))
    y = 34
    for label, im in ims:
        dr.text((6, y + 6), label, fill=(20, 20, 20), font=S.font(13))
        out.paste(im, (lw, y))
        y += im.height + 4
    out.save(f"{SH.SHEETS}/2_routes_game.png")
    return a


if __name__ == "__main__":
    if "--sheets" in sys.argv:
        sheets()
    elif "--step" in sys.argv:
        k = sys.argv.index("--step")
        print(json.dumps(globals()[f"step_{sys.argv[k + 1]}"](*sys.argv[k + 2:])))
    else:
        main()
