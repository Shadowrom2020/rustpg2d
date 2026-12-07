"""meshyhead.py --out DIR [NAME...]: kit heads from reference heads (a PILOT: human and half-orc, men).

A reference head is a dense, untextured bust (Meshy's, 0.7 to 1.4 M triangles). This step turns one into a kit head file: head and neck,
skinned to the kit's Head and neck bones, in the kit's exact colours, at the kit's place and size; and it builds the pieces worn on the head
(hair, beards, headwear) AROUND the new skull, so they sit on it.

Per head the step needs one entry in `MESHY` (below), in the reference's own units (x sideways, y up, z forward, as its file has them):
- `ref`, the bust's file; `build`, the kit build whose skeleton, neck and outfits it is worn with;
- `chin` and `crown`: the heights of the chin's underside and the top of the skull (the crown is found when None): they set the size,
  so the head is as tall as the kit's (`Figure.hn` voxels), and the chin sits where the kit's chin sits;
- `cut`: two points (z, y) of the plane the bust is cut along, under the chin and under the back of the skull: what is below it (the
  bust's neck and shoulders) goes, and the kit's own neck (`Figure.neck_line`) takes its place, joined to the head by a voxel remesh;
- `widen`: the head's width to the reference's (the kit's heads are wider than Meshy's: 1.0 keeps the reference's);
- `jaw` (optional): closes a mouth the reference has open: what lies under the line from the hinge to the mouth's slit turns up about
  the hinge by `angle` degrees, the tusks (`tusks`) with it;
- `tusks`: capsules (x, y, z of the root and the tip, radii; the right one, mirrored) whose faces take the kit's IVORY;
- the face's landmarks, from front pictures of the reference: the eye (centre, half width, the lids over and under the centre, the slant),
  the brow (points from the inner end outwards, a width), the mouth's line (points from the middle outwards) and the lower lip's depth.
  The face is painted on the finished mesh as the kit's heads are (smooth.py `face_split` / `face_paint`, face.py's strokes): its
  colours are the kit's exact EYE, EYE_WHITE, HAIR (brows), MOUTH and LIP, so the skin and hair colour features still find them.

The Blender part is `meshyhead_bl.py` (remesh, smoothing of the join, decimation to `faces`, face painting, weights, baked shade).
Then the head is voxelised (`MeshyFigure`): its cells are the "plain head" the kit grows hair, beards and headwear from (`Figure.cap`) and
smooths them with (smooth.py's head_piece mode), so the same piece code fits the new skull."""
import json
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import figure as F  # noqa: E402
import kit  # noqa: E402
import kitlib  # noqa: E402

REPO = os.path.normpath(f"{HERE}/../../..")


def refs():
    """Where the reference busts are: $MESHY_REFS, else the repository's `target/` (a worktree's main checkout's when its own lacks them)."""
    if os.environ.get("MESHY_REFS"):
        return os.environ["MESHY_REFS"]
    common = subprocess.run(["git", "-C", REPO, "rev-parse", "--path-format=absolute", "--git-common-dir"], capture_output=True, text=True).stdout.strip()
    for d in (f"{REPO}/target", os.path.dirname(common) + "/target" if common else None):
        if d and os.path.exists(f"{d}/meshy-heads"):
            return d
    raise SystemExit("the reference heads were not found: set MESHY_REFS to the folder holding meshy-heads/ and meshy-pilot/")
FACES = int(os.environ.get("MESHY_FACES", 5000))       # triangles of the head and neck before the face is split
REMESH = 0.0011                                          # the remesh's cell (model units): ear rims and tusk points stay

MESHY = {
    "hero": dict(ref="meshy-heads/out/human/human_meshy.glb", build="medium", chin=0.0, crown=None, widen=1.06, forms=True,
                 cut=((0.44, -0.03), (-0.46, 0.30)),
                 eye=dict(c=(0.142, 0.488), a=0.064, top=0.025, low=0.021, slant=0.02, iris=0.023),
                 brow=dict(pts=[(0.070, 0.548), (0.140, 0.566), (0.215, 0.551)], w=0.026),
                 mouth=dict(pts=[(0.0, 0.186), (0.06, 0.188), (0.118, 0.185)], w=0.011, lip=0.020)),
    "orc": dict(ref="meshy-pilot/out/step2/halforc_meshy.glb", build="large", chin=-0.10, crown=None, widen=1.0, neckw=1.3,
                cut=((0.52, -0.12), (-0.44, 0.32)),
                jaw=dict(hinge=(0.02, 0.24), mouth=(0.66, 0.035), angle=7.0),
                tusks=[dict(a=(0.215, 0.0, 0.50), b=(0.205, 0.21, 0.55), r=(0.038, 0.012)),
                       dict(a=(0.118, 0.035, None), b=(0.112, 0.105, None), r=(0.016, 0.006))],
                eye=dict(c=(0.172, 0.370), a=0.074, top=0.025, low=0.024, slant=0.05, iris=0.024),
                brow=dict(pts=[(0.085, 0.405), (0.17, 0.432), (0.262, 0.445)], w=0.034),
                mouth=dict(pts=[(0.0, 0.072), (0.07, 0.075), (0.14, 0.066)], w=0.012, lip=0.0)),
}


def build_of(name):
    """The kit build a head is worn on, with its neck's width (`neckw`: the head file's neck and the outfits' collar round it)."""
    build = kit.build_of(MESHY[name]["build"], False)
    if MESHY[name].get("neckw"):
        build["head_neckw"] = MESHY[name]["neckw"]
    if MESHY[name].get("forms"):
        build["forms"] = True
    return build


def figure_of(name):
    return F.Figure(build_of(name))


def place(name, fig):
    """The reference's measures and where they go: a function from reference points (x, y, z) to model units."""
    m = MESHY[name]
    H = fig.rig.p("Head")
    n = fig.hn
    return dict(kit_chin=float(H[1] - .03), kit_h=float(n * F.V), kit_x=float(H[0]), kit_z=float(H[2] + .012))


def neck_rings(fig):
    """The kit's neck (`Figure.neck_line`) as rings: height, middle's depth, half width, half depth (model units), from inside the torso up
    under the skull (a little higher than the kit's own: the cut under the back of the skull is higher than the voxel neck's top)."""
    nl = fig.neck_line()
    top = nl["yt"] + .25 * fig.hn * F.V
    out = []
    for y in np.linspace(nl["yb"], top, 24):
        w, d = nl["r"](min(y, nl["yt"]))
        f = 1 - .4 * min(1.0, max(0.0, (y - nl["yh"]) / (top - nl["yh"])))     # (narrower inside the skull, so it stays inside it)
        out.append([float(y), float(nl["z"](min(y, nl["yt"]))), float(w * F.V * f), float(d * F.V * f)])
    return dict(x=float(nl["x"]), rings=out)


def face_spec(name, fig, s, chin_m):
    """The face map's spec (smooth.py `face_split` / `face_paint` read `n`, `V`, `o`, `race`; the landmarks in cells: u sideways from the
    middle, v up from the chin)."""
    m = MESHY[name]
    n = fig.hn
    H = fig.rig.p("Head")
    wid = m.get("widen", 1.0)

    def cu(x):
        return x * s * wid / F.V

    def cv(y):
        return (y - chin_m) * s / F.V
    e = m["eye"]
    face = dict(n=n, V=F.V, o=[float(H[0] - n * F.V / 2), float(H[1] - .03)], fem=False, race="meshy_" + name,
                eye=dict(u=cu(e["c"][0]), v=cv(e["c"][1]), a=cu(e["a"]), top=e["top"] * s / F.V, low=e["low"] * s / F.V, slant=e["slant"], iris=e["iris"] * s / F.V),
                brow=dict(pts=[(cu(x), cv(y)) for x, y in m["brow"]["pts"]], w=m["brow"]["w"] * s / F.V),
                mouth=dict(pts=[(cu(x), cv(y)) for x, y in m["mouth"]["pts"]], w=m["mouth"]["w"] * s / F.V, lip=m["mouth"]["lip"] * s / F.V))
    return face


# ---------------------------------------------------------------- the face map (face.py's strokes, at the reference's landmarks)
def make_face_map(spec):
    """face.py's map, drawn at the landmarks of a reference head (cells of the 22-cell head: map units when `n` is 22)."""
    import face as FM
    s = spec["n"] / 22.0
    nx, ny = int(2 * FM.U_MAX * FM.PPU), int(FM.V_MAX * FM.PPU)
    us = (np.arange(nx) + .5) / FM.PPU - FM.U_MAX
    vs = FM.V_MAX - (np.arange(ny) + .5) / FM.PPU
    U, V = np.meshgrid(us, vs)
    lab = np.zeros(U.shape, np.uint8)
    e, b, mo = spec["eye"], spec["brow"], spec["mouth"]
    # the mouth: the lower lip a shade darker under the line, the line itself thin, tapering to the corners
    pts = [(-u, v) for u, v in reversed(mo["pts"][1:])] + list(mo["pts"])
    pts = [(u / s, v / s) for u, v in pts]
    hw = max(abs(u) for u, _ in pts)
    if mo["lip"] > 0:
        under = [(u, v - mo["lip"] / s * .55) for u, v in pts]
        wl = [mo["lip"] / s * (1 - (abs(u) / hw) ** 2) ** .6 + .05 for u, _ in pts]
        lab[FM.stroke(U, V, under, wl) < 0] = FM.LIP
    wm = [mo["w"] / s * (.4 + .6 * max(0.0, 1 - (abs(u) / hw) ** 3) ** .6) for u, _ in pts]
    lab[FM.stroke(U, V, pts, wm) < 0] = FM.MOUTH
    for sg in (-1, 1):
        lu = (U - sg * e["u"] / s) * sg
        lv = V - e["v"] / s
        ang = np.arctan(e["slant"])
        x = lu * np.cos(ang) + lv * np.sin(ang)
        y = -lu * np.sin(ang) + lv * np.cos(ang)
        a, top, low = e["a"] / s, e["top"] / s, e["low"] / s
        t = np.clip(x / a, -1, 1)
        up = top * np.clip(1 - t * t, 0, 1) ** .7 * np.clip(1 - .15 * t, .6, 1.2)
        dn = low * np.clip(1 - t * t, 0, 1) ** .85
        inside = (np.abs(x) < a) & (y < up) & (y > -dn)
        lab[inside] = FM.WHITE
        ir = e["iris"] / s
        lab[inside & (np.hypot(x, y - .1 * top) < ir)] = FM.EYE
        xs = np.linspace(-a, a, 28)
        tt = np.clip(xs / a, -1, 1)
        ys = top * np.clip(1 - tt * tt, 0, 1) ** .7 * np.clip(1 - .15 * tt, .6, 1.2)
        wid = .30 * (.6 + .6 * (xs + a) / (2 * a))
        lab[FM.stroke(x, y, [(px, py + w_ * .3) for px, py, w_ in zip(xs, ys, wid)], list(wid)) < 0] = FM.EYE
        # the brow: from its inner end outwards, tapering, in the hair's colour
        bp = [(sg * u / s, v / s) for u, v in b["pts"]]
        bs = np.linspace(0, 1, 22)
        bx = np.interp(bs, np.linspace(0, 1, len(bp)), [p[0] for p in bp])
        by = np.interp(bs, np.linspace(0, 1, len(bp)), [p[1] for p in bp])
        bw = b["w"] / s * (1.0 - .6 * bs ** 1.5) * (.6 + .4 * np.clip(bs * 5, 0, 1))
        lab[(FM.stroke(U, V, list(zip(bx, by)), list(bw)) < 0) & (lab == 0)] = FM.BROW
    return lab, us, vs


# ---------------------------------------------------------------- the head built around a mesh: hair, beards and headwear fit it
def read_mesh(path, skip=(F.IVORY,)):
    """Triangles (model units) of every mesh of a .glb (skinned in its rest pose: the kit writes positions in model space), without the
    primitives of the colours `skip` (tusks: open tubes, which would spoil the inside test)."""
    j, b = kitlib.read_glb(path)
    P, T = [], []
    off = 0
    for m in j["meshes"]:
        for p in m["primitives"]:
            if j["materials"][p["material"]].get("name", "").split(".")[0] in skip:
                continue
            pos = kitlib.accessor(j, b, p["attributes"]["POSITION"]).astype(np.float64)
            idx = kitlib.accessor(j, b, p["indices"]).reshape(-1, 3).astype(np.int64)
            P.append(pos)
            T.append(idx + off)
            off += len(pos)
    return np.concatenate(P), np.concatenate(T)


class MeshyFigure(F.Figure):
    """A kit figure whose head is a mesh (a reference head made a kit head): `head()` is the mesh's voxels on the kit's head block, and
    `head_inside` asks how far a cell is from the mesh, so `cap`, `hair`, `beard` and `headwear` grow their shells from the real skull."""

    def __init__(self, build, mesh_path, landmarks):
        super().__init__(build)
        self.mesh_path = mesh_path
        self.lm = landmarks
        self._sdf = None

    def sdf(self):
        """Signed distance (cells, < 0 inside) of every cell of the head's block, with a margin of 10 cells round it; the head only
        (rows from the chin up)."""
        if self._sdf is None:
            P, T = read_mesh(self.mesh_path)
            H = self.rig.p("Head")
            n = self.hn
            o = np.array([H[0] - n * F.V / 2, H[1] - .03, H[2] + .012 - n * F.V / 2])
            g = 14
            idx = np.arange(-g, n + g)
            I, J, K = np.meshgrid(idx, idx, idx, indexing="ij")
            C = o + (np.stack([I, J, K], -1) + .5) * F.V
            # inside: parity of crossings along +y of each column (x, z), counted for the triangles over that column
            A, B, Cc = P[T[:, 0]], P[T[:, 1]], P[T[:, 2]]
            inside = np.zeros(I.shape, bool)
            xs, zs = C[:, 0, 0, 0], C[0, 0, :, 2]
            for a_ in range(len(idx)):
                x = xs[a_]
                sel = (np.minimum(np.minimum(A[:, 0], B[:, 0]), Cc[:, 0]) <= x) & (np.maximum(np.maximum(A[:, 0], B[:, 0]), Cc[:, 0]) >= x)
                a0, b0, c0 = A[sel], B[sel], Cc[sel]
                for c_ in range(len(idx)):
                    z = zs[c_]
                    s2 = (np.minimum(np.minimum(a0[:, 2], b0[:, 2]), c0[:, 2]) <= z) & (np.maximum(np.maximum(a0[:, 2], b0[:, 2]), c0[:, 2]) >= z)
                    if not s2.any():
                        continue
                    p, q, r = a0[s2], b0[s2], c0[s2]
                    # barycentric in the (x, z) plane
                    d = (q[:, 0] - p[:, 0]) * (r[:, 2] - p[:, 2]) - (r[:, 0] - p[:, 0]) * (q[:, 2] - p[:, 2])
                    ok = np.abs(d) > 1e-14
                    p, q, r, d = p[ok], q[ok], r[ok], d[ok]
                    l1 = ((q[:, 0] - x) * (r[:, 2] - z) - (r[:, 0] - x) * (q[:, 2] - z)) / d
                    l2 = ((r[:, 0] - x) * (p[:, 2] - z) - (p[:, 0] - x) * (r[:, 2] - z)) / d
                    l3 = 1 - l1 - l2
                    hit = (l1 >= 0) & (l2 >= 0) & (l3 >= 0)
                    ys = np.sort(l1[hit] * p[hit, 1] + l2[hit] * q[hit, 1] + l3[hit] * r[hit, 1])
                    col = C[a_, :, c_, 1]
                    inside[a_, :, c_] = (np.searchsorted(ys, col) % 2) == 1
            # distance to the surface: to points spread over the triangles
            pts = np.concatenate([P, (A + B + Cc) / 3, (A + B) / 2, (B + Cc) / 2, (Cc + A) / 2])
            flat = C.reshape(-1, 3)
            dist = np.empty(len(flat))
            for s0 in range(0, len(flat), 4096):
                q = flat[s0:s0 + 4096]
                d2 = ((q[:, None, :] - pts[None, ::1, :]) ** 2).sum(-1) if len(pts) < 8000 else None
                if d2 is None:
                    best = np.full(len(q), 9e9)
                    for p0 in range(0, len(pts), 8000):
                        best = np.minimum(best, ((q[:, None, :] - pts[None, p0:p0 + 8000, :]) ** 2).sum(-1).min(1))
                    dist[s0:s0 + 4096] = np.sqrt(best)
                else:
                    dist[s0:s0 + 4096] = np.sqrt(d2.min(1))
            d = dist.reshape(I.shape) / F.V
            self._sdf = dict(d=np.where(inside, -d, d), g=g, o=o)
        return self._sdf

    def _at(self, i, j, k):
        s = self.sdf()
        g, d = s["g"], s["d"]
        i, j, k = (min(max(q + g, 0), d.shape[0] - 1) for q in (i, j, k))
        return d[i, j, k]

    def head_inside(self, i, j, k, grow=0.0, straight=False, shape=None):
        n = self.hn
        if straight:
            # (hair hanging at the back and the sides: the skull's section at the ears' height carried down, a little narrower towards the jaw)
            jh = int(self.lm["ear_row"])
            if j < jh:
                c = (n - 1) / 2
                f = .8 + .2 * max(0.0, j) / max(1, jh)
                i = int(round(c + (i - c) / f))
                j = jh
        if j < 0 and grow <= 0:
            return False
        return self._at(i, j, k) <= grow

    # hair, beards and headwear: thinner shells than the kit's (TH, 4 voxels): on a head of real proportions the kit's thickness reads as a
    # helmet of hair
    SHELL = dict(hair=2, beard=3, headwear=3)

    def _thin(self, fn, *a):
        keep = F.TH
        F.TH = self.SHELL[fn.__name__]
        try:
            return fn(*a)
        finally:
            F.TH = keep

    def hair(self, style):
        return self._thin(super().hair, style)

    def beard(self, kind):
        return self._thin(super().beard, kind)

    def headwear(self, kind):
        return self._thin(super().headwear, kind)

    def head(self, shape=None, plain=False):
        key = ("meshy", plain)
        if key not in self._heads:
            H = self.rig.p("Head")
            n = self.hn
            v = kitlib.Vox(np.array([H[0] - n * F.V / 2, H[1] - .03, H[2] + .012 - n * F.V / 2]), kitlib.X, kitlib.Y, kitlib.Z, F.V, "Head")
            for i in range(n):
                for j in range(n + 2):
                    for k in range(-2, n + 2):
                        if self._at(i, j, k) <= 0:
                            v.set(i, j, k, F.SKIN)
            front = {}
            for (i, j, k) in v.cells:
                front[(i, j)] = max(k, front.get((i, j), k))
            self._heads[key] = dict(v=v, n=n, cc=max(1, n // 5), eye=int(self.lm["eye_row"]), ew=5, eh=3, l0=4, r0=n - 9, mouth=int(self.lm["mouth_row"]), front=front)
        return self._heads[key]


# ---------------------------------------------------------------- driver
def blender():
    return os.environ.get("BLENDER", "blender")


def build_head(name, out):
    """The head file `out/models/<name>.glb` from its reference; returns its job (with the measures the pieces need)."""
    m = MESHY[name]
    fig = figure_of(name)
    os.makedirs(f"{out}/models", exist_ok=True)
    os.makedirs(f"{out}/.meshy", exist_ok=True)
    # the skeleton (a file with the kit's armature: the head's voxels, which Blender then drops) and the outfit it is shaded against
    rigfile = f"{out}/.meshy/{name}_rig.glb"
    fig.body(tusks=False).export(rigfile, check=False)
    ctx = f"{out}/.meshy/{name}_ctx.glb"
    fig.outfit("clothes").export(ctx, check=False)
    pl = place(name, fig)
    job = dict(name=name, ref=f"{refs()}/{m['ref']}", out=f"{out}/models/{name}.glb", rig=rigfile, context=[ctx], neck=neck_rings(fig), place=pl,
               chin=m["chin"], crown=m.get("crown"), widen=m.get("widen", 1.0), cut=m["cut"], blend=m.get("blend", .03), jaw=m.get("jaw"), tusks=m.get("tusks", []),
               remesh=REMESH, faces=FACES, kit=HERE, steps=f"{out}/.meshy/{name}_steps")
    jp = f"{out}/.meshy/{name}.json"
    json.dump(job, open(jp, "w"), indent=1)
    done = subprocess.run([blender(), "-b", "--factory-startup", "-P", f"{HERE}/meshyhead_bl.py", "--", jp], capture_output=True, text=True)
    info = None
    for line in done.stdout.splitlines():
        if line.startswith("MESHY "):
            info = json.loads(line[6:])
        elif line.startswith(("FACE", "STEP")):
            print(" ", line, flush=True)
    if info is None:
        raise SystemExit(f"meshyhead_bl.py failed for {name}:\n{done.stdout[-3000:]}\n{done.stderr[-3000:]}")
    v, t = kitlib.pack(job["out"])
    info.update(vertices=v, triangles=t, kb=os.path.getsize(job["out"]) // 1024)
    json.dump(info, open(f"{out}/.meshy/{name}_info.json", "w"), indent=1)
    print(f"{name}: {v} vertices, {t} triangles, {info['kb']} KB ({info['tris_before_face']} before the face was split)", flush=True)
    return info


PIECES = [("hair", "short"), ("hair", "long"), ("hair", "ponytail"), ("beard", "short"), ("headwear", "helmet"), ("headwear", "hood")]


def piece_id(name, kind, style):
    return f"kit_{kind}_{style}_{name}" if kind != "headwear" else f"kit_{style}_{name}"


def landmarks(name, info):
    """The rows the piece code asks for (cells up from the chin): the eyes', the mouth's, and the ears' (hair hangs straight below it)."""
    m = MESHY[name]
    s = info["scale"]
    return dict(eye_row=round((m["eye"]["c"][1] - info["chin"]) * s / F.V - 1), mouth_row=round((m["mouth"]["pts"][0][1] - info["chin"]) * s / F.V),
                ear_row=round(.45 * F.Figure(kit.build_of(m["build"], False)).hn))


def build_pieces(name, out, info, only=None):
    """Hair, beards and headwear grown round the new head (`MeshyFigure`) and smoothed with it as the plain head (smooth.py head_piece)."""
    m = MESHY[name]
    fig = MeshyFigure(build_of(name), f"{out}/models/{name}.glb", landmarks(name, info))
    plain = f"{out}/.meshy/{name}_plain.glb"
    pm = kitlib.Mesh(fig.rig)
    fig.head()["v"].emit(pm)
    pm.export(plain, check=False)
    jobs = []
    for kind, style in PIECES:
        pid = piece_id(name, kind, style)
        if only and pid not in only:
            continue
        mesh = getattr(fig, kind)(style)
        path = f"{out}/models/{pid}.glb"
        mesh.export(path, check=False)
        jobs.append(dict(file=path, mode="head_piece", head=plain, scale=float(F.R / F.R0), faces=5000, context=[]))
    jp = f"{out}/.meshy/{name}_pieces.json"
    json.dump(jobs, open(jp, "w"))
    done = subprocess.run([blender(), "-b", "--factory-startup", "-P", f"{HERE}/smooth.py", "--", jp], capture_output=True, text=True)
    made = {}
    for line in done.stdout.splitlines():
        if line.startswith("SMOOTHED "):
            _, f, how, *_ = line.split()
            v, t = kitlib.pack(f) if how != "voxel" else (0, 0)
            made[os.path.basename(f)[:-4]] = dict(shape=how, vertices=v, triangles=t, kb=os.path.getsize(f) // 1024)
            print(f"  {os.path.basename(f)}: {how}, {v} vertices, {t} triangles", flush=True)
    if len(made) != len(jobs):
        raise SystemExit(f"smoothing the pieces of {name} failed:\n{done.stderr[-3000:]}")
    return made


OUTFITS = ("clothes", "leather_armor")


def build_outfits(name, out, styles=OUTFITS):
    """The outfits of the head's build again (the pilot's): their collar round this head's neck (`neckw`) and, with `forms`, limbs that are
    no tubes; smoothed and shaded as build.py does (against the new plain head)."""
    m = MESHY[name]
    fig = F.Figure(build_of(name))
    t = kit.tag(m["build"], False)
    jobs = []
    for st in styles:
        path = f"{out}/models/kit_{st}_{t}.glb"
        fig.outfit(st).export(path, check=False)
        jobs.append(dict(file=path, mode="body", head="", scale=float(F.R / F.R0), faces=8000, context=[f"{out}/.meshy/{name}_plain.glb"]))
    jp = f"{out}/.meshy/{name}_outfits.json"
    json.dump(jobs, open(jp, "w"))
    done = subprocess.run([blender(), "-b", "--factory-startup", "-P", f"{HERE}/smooth.py", "--", jp], capture_output=True, text=True)
    made = {}
    for line in done.stdout.splitlines():
        if line.startswith("SMOOTHED "):
            _, f, how, *_ = line.split()
            v, tr = kitlib.pack(f) if how != "voxel" else (0, 0)
            made[os.path.basename(f)[:-4]] = dict(shape=how, vertices=v, triangles=tr, kb=os.path.getsize(f) // 1024)
            print(f"  {os.path.basename(f)}: {how}, {v} vertices, {tr} triangles", flush=True)
    if len(made) != len(jobs):
        raise SystemExit(f"smoothing the outfits of {name} failed:\n{done.stderr[-3000:]}")
    return made


if __name__ == "__main__":
    args = sys.argv[1:]
    out = args[args.index("--out") + 1]
    names = [a for k, a in enumerate(args) if not a.startswith("--") and args[k - 1] != "--out"] or list(MESHY)
    for nm in names:
        info = build_head(nm, out) if "--pieces-only" not in args else json.load(open(f"{out}/.meshy/{nm}_info.json"))
        if "--head-only" not in args:
            json.dump(build_pieces(nm, out, info), open(f"{out}/.meshy/{nm}_pieces_info.json", "w"), indent=1)
        if "--outfits" in args:
            json.dump(build_outfits(nm, out), open(f"{out}/.meshy/{nm}_outfits_info.json", "w"), indent=1)
