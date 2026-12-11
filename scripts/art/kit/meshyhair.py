"""meshyhair.py: hair, beards and the helmet of the mesh bodies made from Meshy-generated pieces (each one textured shell on a grey bust),
fitted to every head. Run it with `python3 -I` (the pieces are files from an outside service); Blender (`$BLENDER`, `meshyhair_bl.py`)
only makes each piece light and bakes it, once.

    python3 -I meshyhair.py prepare --work DIR NAME=FILE.glb...     # each piece cut from its bust, made light, baked (DIR/src/NAME/)
    python3 -I meshyhair.py rebake --work DIR NAME=FILE.glb...      # the bakes again onto the light piece prepare made
    python3 -I meshyhair.py retexture --work DIR NAME...             # the texture and hair mask again from the bakes (no Blender)
    python3 -I meshyhair.py fit --work DIR --out DIR [--pieces A,B] [BODY...]   # every piece onto every head: DIR/models/<p>_<piece>.glb

`fit` writes the files `headpieces.build_all` takes for the styles of `source_for` (as `meshyarmour.py`'s plate is taken: from
`$KIT_HAIR`, else from the starter library when the file has the manifest's bytes), each with its model definition in the file's
`asset.extras` (its sway chains' colliders are measured on its head), and one hair mask a piece (`models/meshy_<piece>_mask.png`).

- **Prepared once a piece** (`prepare`): the bust found by the texture's colour (the mannequin is the only light neutral grey; on a sheet of
  busts, a turnaround, the one in `SOURCES`' box), the piece cut from it on the original triangles, its loose bits dropped, thinned on a grid
  when it is huge (Blender runs out of memory on seven million triangles), made light by Blender (`meshyhair_bl.py`: an envelope for hair,
  whose Meshy shells are open; a remesh for beards; a collapse for the helmet) and baked: colour, occlusion and the dense piece's normals.
  The texture (`texture`) is colour x occlusion x strand shading (the dense normals against the light ones); a hair piece's is then made one
  hue at the hair feature's default, only its lightness kept, so the engine's masked tint takes any of the creator's colours evenly; what is
  not hair (a beard's rings) keeps its colour and is left out of the mask.
- **On each head** (`Fit`): marks on the mannequin and on the head (the ear roots, `headpieces.Head.ears`; the nose's tip, the nose's base
  and the mouth on the middle line's profile, the chin, the crown), a similarity from them, an affine fitted by ICP on the surface both have,
  then a smoothed field that lays the mannequin's surface on the head's; the piece moves with it. A beard is then moved so its moustache
  meets this head's nose base and mouth (`mouth_align`: the head's own marks, not only its shape).
- **Hair** (`fit_hair`): its inner layer laid on the scalp, splayed locks drawn in, the hanging part pushed straight back behind the shoulders
  over the widest back an outfit has (`garments.widest_back`, the cloak's yoke too), the hair at the ear's height ending at the ear's root
  in front and squeezed onto the scalp under the ear (`ears_free`), kept off the skin; a short neck (halflings, gnomes) gets its hanging part
  shortened (`neck_k`). **Beards**: moustache to the mouth, laid on the chest's front, off the throat and the neck. **The helmet**: kept off
  the head, the ears and, on heads with beards, a beard's thickness off the face; open over a snout (dragonborn); horns come through holes.
- **Weights and sway**: the head bone above the hanging part, below it sway chains of its own (locks across long hair, one a braid down a
  beard or a woman's braid), a share of the nearest skin mixed in down the hanging part; colliders measured so the settled chains rest
  where the piece was built, `STIFF` stiffness."""
import io
import json
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bodies as B  # noqa: E402
import meshbody as mb  # noqa: E402

# The pieces: their slot, the box (x0, x1, y0, y1) of the bust taken from a sheet of busts (None: the file's one bust), the light
# piece's triangles, how Blender makes it light, `turn`: a sheet's bust seen from another side turned to face the front (degrees), and the sway chains of what hangs (`chains`: locks across; `braids`: one chain a braid).
SOURCES = {
    "hair_m_short": dict(slot="hair", box=(-.97, -.03, -.03, .97), tris=5000, mode="sdf:.008,.004,.01,2"),
    "hair_m_shoulder": dict(slot="hair", box=(-.97, -.005, -.8, .8), tris=7000, mode="sdf:.008,.004,.01,2", chains=7),
    "hair_m_long": dict(slot="hair", box=(-.97, -.03, -.03, .97), tris=7000, mode="sdf:.008,.004,.01,2", chains=7),
    "hair_f_short": dict(slot="hair", box=None, tris=7000, mode="sdf:.008,.004,.01,2"),
    "hair_f_long": dict(slot="hair", box=None, tris=8000, mode="sdf:.008,.004,.01,2", chains=7),
    "hair_f_braid": dict(slot="hair", box=(-.97, -.33, -.95, -.02), turn=180, tris=6000, mode="sdf:.006,.003,.008,2", braids=1),
    "beard_short": dict(slot="beard", box=None, tris=4000, mode="octree:8"),
    "beard_long": dict(slot="beard", box=None, tris=6000, mode="octree:8", braids=2, rings=True),
    "beard_dwarf": dict(slot="beard", box=None, tris=7000, mode="octree:8", braids=3, rings=True),
    "helmet_open": dict(slot="headwear", box=None, tris=4000, mode="dec"),
}
TEX = 512                # the texture's side (the pilot's 1024 tripled a piece's file for little to see at the game's size)
STIFF = .8               # hair's and beards' sway stiffness (the scripted hair's .3 let the chains tear holes into a closed shell)
DEFAULT = (90, 58, 34)   # the hair feature's default colour: the texture's one hue
BONES = 4                # sway bones down a lock of long hair (a braid: 6)


def source_for(bid, slot, style):
    """The piece (a `SOURCES` name) the style is made of on body `bid`, or None (the style stays the kit's scripted one). Men wear the
    men's cuts, women the women's; dwarves (men and women) the dwarf's braided beard as their long beard; dragonborn only the helmet."""
    spec = B.BODIES[bid]
    f, race = spec["female"], spec["race"]
    if slot == "headwear":
        return "helmet_open" if style == "helmet" else None
    if spec.get("dragon"):
        return None
    if slot == "hair":
        return {"short": "hair_f_short" if f else "hair_m_short", "long": "hair_f_long" if f else "hair_m_long",
                "ponytail": "hair_f_braid" if f else None, "shoulder_length": None if f else "hair_m_shoulder"}.get(style)
    if slot == "beard":
        return {"short": "beard_short", "long": "beard_dwarf" if race == "dwarf" else "beard_long"}.get(style)
    return None


# ---------------------------------------------------------------- small tools

def nearest(A, B_, chunk=2048):
    A, B_ = np.asarray(A, float), np.asarray(B_, float)
    idx, d = np.empty(len(A), int), np.empty(len(A))
    bb = (B_ * B_).sum(1)
    step = max(16, int(2e7 // max(len(B_), 1)))
    for s in range(0, len(A), step):
        a = A[s:s + step]
        D = (a * a).sum(1)[:, None] - 2 * a @ B_.T + bb[None]
        k = D.argmin(1)
        idx[s:s + step] = k
        d[s:s + step] = np.sqrt(np.maximum(D[np.arange(len(k)), k], 0))
    return idx, d


def knn(A, B_, k):
    A, B_ = np.asarray(A, float), np.asarray(B_, float)
    idx, d = np.empty((len(A), k), int), np.empty((len(A), k))
    bb = (B_ * B_).sum(1)
    step = max(16, int(1e7 // max(len(B_), 1)))
    for s in range(0, len(A), step):
        a = A[s:s + step]
        D = np.maximum((a * a).sum(1)[:, None] - 2 * a @ B_.T + bb[None], 0)
        kk = np.argpartition(D, k, 1)[:, :k]
        dd = np.take_along_axis(D, kk, 1)
        o = np.argsort(dd, 1)
        idx[s:s + step] = np.take_along_axis(kk, o, 1)
        d[s:s + step] = np.sqrt(np.take_along_axis(dd, o, 1))
    return idx, d


def samples(P, T, n=2):
    """Points spread over the triangles, with the triangle's normal."""
    A, B_, C = P[T[:, 0]], P[T[:, 1]], P[T[:, 2]]
    nrm = mb.unit(np.cross(B_ - A, C - A))
    S, N = [], []
    for a in np.linspace(0, 1, n + 2):
        for b in np.linspace(0, 1 - a, n + 2):
            S.append(A * (1 - a - b) + B_ * a + C * b)
            N.append(nrm)
    return np.vstack(S), np.vstack(N)


def thin(n, k, seed=1):
    return np.arange(n) if n <= k else np.random.default_rng(seed).choice(n, k, replace=False)


def edges(T):
    E = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    return np.r_[E, E[:, ::-1]]


def spread(X, tw, E, rounds):
    """X per vertex, averaged over welded twins (`tw`), smoothed over the welded edges `E` `rounds` times."""
    n = len(X)
    S = np.zeros_like(X)
    c = np.bincount(tw, minlength=n).astype(float)
    np.add.at(S, tw, X)
    X = S / np.maximum(c, 1)[:, None]
    for _ in range(rounds):
        A = np.zeros_like(X)
        k = np.zeros(n)
        np.add.at(A, E[:, 0], X[E[:, 1]])
        np.add.at(k, E[:, 0], 1)
        X = np.where((k > 0)[:, None], .5 * X + .5 * A / np.maximum(k, 1)[:, None], X)
    return X[tw]


def welded(Q, T):
    tw = mb.weld(Q, 1e-6)
    return tw, edges(tw[T])


def labels(n, T):
    """Connected parts of a mesh: a label per vertex."""
    lab = np.arange(n)
    E = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    while True:
        m = np.minimum(lab[E[:, 0]], lab[E[:, 1]])
        old = lab.copy()
        np.minimum.at(lab, E[:, 0], m)
        np.minimum.at(lab, E[:, 1], m)
        for _ in range(8):
            lab = lab[lab]
        if (lab == old).all():
            return lab


def compact(P, T, *more):
    used = np.unique(T)
    idx = -np.ones(len(P), int)
    idx[used] = np.arange(len(used))
    return (P[used], idx[T]) + tuple(m[used] for m in more)


def cluster(P, T, C, cell):
    """Vertices clustered on a grid of `cell` (their colours averaged), degenerate and doubled triangles dropped."""
    key = np.floor(P / cell).astype(np.int64)
    key -= key.min(0)
    k = (key[:, 0] * (key[:, 1].max() + 1) + key[:, 1]) * (key[:, 2].max() + 1) + key[:, 2]
    u, inv = np.unique(k, return_inverse=True)
    inv = inv.ravel()
    cnt = np.bincount(inv)
    Pc = np.zeros((len(u), 3))
    np.add.at(Pc, inv, P)
    Cc = np.zeros((len(u), 3))
    np.add.at(Cc, inv, C)
    T2 = inv[T]
    ok = (T2[:, 0] != T2[:, 1]) & (T2[:, 1] != T2[:, 2]) & (T2[:, 0] != T2[:, 2])
    T2 = T2[ok]
    _, keep = np.unique(np.sort(T2, 1), axis=0, return_index=True)
    return Pc / cnt[:, None], T2[np.sort(keep)], Cc / cnt[:, None]


def write_coloured(path, P, T, C):
    """A plain mesh with vertex colours (linear, as glTF wants them): Blender's input."""
    b = mb.Bin()
    at = {"POSITION": b.add(np.asarray(P, np.float32), "VEC3", 5126, 34962, minmax=True),
          "NORMAL": b.add(mb.vertex_normals(np.asarray(P, float), T).astype(np.float32), "VEC3", 5126, 34962),
          "COLOR_0": b.add(np.c_[np.clip(C, 0, 1) ** 2.2, np.ones(len(C))].astype(np.float32), "VEC4", 5126, 34962)}
    ix = b.add(np.asarray(T).ravel().astype(np.uint32), "SCALAR", 5125, 34963)
    j = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "piece", "mesh": 0}],
         "materials": [{"pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 1}}],
         "meshes": [{"name": "piece", "primitives": [{"attributes": at, "indices": ix, "material": 0}]}]}
    j["accessors"], j["bufferViews"], j["buffers"] = b.accs, b.views, [{"byteLength": len(b.data)}]
    return mb.write_glb(path, j, b.data)


def write_textured(path, P, T, UV, png):
    """A plain mesh with its texture (`png`: the picture's bytes): the detail bake's input."""
    b = mb.Bin()
    at = {"POSITION": b.add(np.asarray(P, np.float32), "VEC3", 5126, 34962, minmax=True),
          "NORMAL": b.add(mb.vertex_normals(np.asarray(P, float), T).astype(np.float32), "VEC3", 5126, 34962),
          "TEXCOORD_0": b.add(np.asarray(UV, np.float32), "VEC2", 5126, 34962)}
    ix = b.add(np.asarray(T).ravel().astype(np.uint32), "SCALAR", 5125, 34963)
    v = b.raw(png)
    j = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "piece", "mesh": 0}],
         "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}}],
         "meshes": [{"name": "piece", "primitives": [{"attributes": at, "indices": ix, "material": 0}]}],
         "images": [{"bufferView": v, "mimeType": "image/png"}], "textures": [{"source": 0, "sampler": 0}],
         "samplers": [{"magFilter": 9729, "minFilter": 9729}]}
    j["accessors"], j["bufferViews"], j["buffers"] = b.accs, b.views, [{"byteLength": len(b.data)}]
    return mb.write_glb(path, j, b.data)


# ---------------------------------------------------------------- prepared once a piece

def read_meshy(path):
    """(P, UV, T, the base colour picture as floats 0..1) of a one-mesh Meshy file."""
    from PIL import Image
    g = mb.Glb(path)
    pr = g.j["meshes"][0]["primitives"][0]
    P = g.acc(pr["attributes"]["POSITION"])
    UV = g.acc(pr["attributes"]["TEXCOORD_0"])
    T = g.acc(pr["indices"]).reshape(-1, 3)
    img = np.asarray(Image.open(io.BytesIO(g.base_colour())).convert("RGB"), np.float32) / 255
    return P, UV, T, img


def at_uv(img, UV):
    h, w = img.shape[:2]
    return img[np.clip((UV[:, 1] % 1) * (h - 1), 0, h - 1).astype(int), np.clip((UV[:, 0] % 1) * (w - 1), 0, w - 1).astype(int)]


DENSE = 1_200_000         # the most triangles of a dense piece handed to Blender (more is thinned on a grid first)
MANQ = 160_000            # the mannequin's triangles kept for fitting


def neck_y(P):
    """The height of a bust's neck: where it is narrowest across (x) between its head and its shoulders."""
    top, bot = P[:, 1].max(), P[:, 1].min()
    span = top - bot
    ys = np.linspace(top - .75 * span, top - .2 * span, 60)
    w = [np.ptp(P[np.abs(P[:, 1] - y) < .006 * span, 0]) if (np.abs(P[:, 1] - y) < .006 * span).sum() > 3 else 9 for y in ys]
    return float(ys[int(np.argmin(w))])


def bust(s, P, UV, T, img):
    """A Meshy file's bust as the piece `s` takes it: (its points, turned to face the front if it is seen from another side; the triangles
    in its `box`; those of the mannequin: light neutral grey (the helmet's steel is darker))."""
    c = at_uv(img, UV[T].mean(1)) * 255
    manq = (np.abs(c[:, 0] - c[:, 2]) < 14) & (np.abs(c[:, 0] - c[:, 1]) < 14) & (c.mean(1) > 150)
    C = P[T].mean(1)
    inbox = np.ones(len(T), bool)
    if s["box"]:
        x0, x1, y0, y1 = s["box"]
        inbox = (C[:, 0] > x0) & (C[:, 0] < x1) & (C[:, 1] > y0) & (C[:, 1] < y1)
    if s.get("turn"):
        a = np.radians(s["turn"])
        cx, cz = C[inbox, 0].mean(), C[inbox, 2].mean()
        x, z = P[:, 0] - cx, P[:, 2] - cz
        P = np.c_[cx + x * np.cos(a) + z * np.sin(a), P[:, 1], cz - x * np.sin(a) + z * np.cos(a)]
    return P, inbox, manq


def prepare(name, path, work):
    """The piece `name` from Meshy's `path` into `work/src/name/`: the dense piece (`dense.glb`), the mannequin (`manq.npz`), the light
    piece and its texture (`low.npz`, `tex.jpg`, `mask.png`) and its numbers (`facts.json`)."""
    s = SOURCES[name]
    d = f"{work}/src/{name}"
    os.makedirs(d, exist_ok=True)
    P, UV, T, img = read_meshy(path)
    P, inbox, manq = bust(s, P, UV, T, img)
    facts = dict(source=os.path.basename(path), source_triangles=int(len(T)), mannequin=int((manq & inbox).sum()), piece=int((~manq & inbox).sum()))
    # the mannequin, thinned, its largest part
    Tm = T[manq & inbox]
    Pm, Tm = compact(P, Tm)
    cell = .003
    while True:
        Pq, Tq, _ = cluster(Pm, Tm, np.zeros((len(Pm), 3)), cell)
        if len(Tq) <= MANQ:
            break
        cell *= 1.25
    lab = labels(len(Pq), Tq)
    big = np.bincount(lab[Tq[:, 0]]).argmax()
    Pq, Tq = compact(Pq, Tq[lab[Tq[:, 0]] == big])
    # (every bust to one size: its crown to its neck's narrowest 0.5, so the envelope's and the bake's sizes mean the same on a sheet's
    # small busts as on a whole file's one)
    k = .5 / (Pq[:, 1].max() - neck_y(Pq))
    Pq = Pq * k
    np.savez(f"{d}/manq.npz", P=Pq, T=Tq)
    # the piece: vertex colours from the texture, loose bits dropped, thinned when huge
    Tp = T[~manq & inbox]
    Pp, Tp, UVp = compact(P, Tp, UV)
    Cp = at_uv(img, UVp)
    lab = labels(len(Pp), Tp)
    tl = lab[Tp[:, 0]]
    cnt = np.bincount(tl)
    Tp = Tp[cnt[tl] >= 200]
    Pp, Tp, Cp = compact(Pp, Tp, Cp)
    if s["slot"] != "headwear":
        # (the cut's edge takes the mannequin's grey in the texture: grey near the edge becomes the hair's middle colour, so it bakes
        # as hair, not as a light seam or a patch taken for a ring)
        e = np.sort(np.r_[Tp[:, [0, 1]], Tp[:, [1, 2]], Tp[:, [2, 0]]], 1)
        u, cnt = np.unique(e, axis=0, return_counts=True)
        edge = np.zeros(len(Pp), bool)
        edge[u[cnt == 1].ravel()] = True
        # (only the edge where the piece met the mannequin: a ring's own open rims are not the cut)
        ev = np.where(edge)[0]
        _, dm = nearest(Pp[ev], Pq / k)
        edge[ev[dm > .01]] = False
        E = edges(Tp)
        for _ in range(4):
            edge[E[edge[E[:, 0]], 1]] = True
        sat = (Cp.max(1) - Cp.min(1)) / np.maximum(Cp.max(1), 1e-3)
        greyish = edge & ((sat < .3) | (Cp.mean(1) > .45))
        Cp[greyish] = np.median(Cp[~edge], 0)
        facts_edge = int(greyish.sum())
    else:
        facts_edge = 0
    cell = .0015
    while len(Tp) > DENSE:
        Pp2, Tp2, Cp2 = cluster(Pp, Tp, Cp, cell)
        if len(Tp2) <= DENSE:
            Pp, Tp, Cp = Pp2, Tp2, Cp2
            break
        cell *= 1.2
    facts.update(dense=int(len(Tp)), mannequin_kept=int(len(Tq)), scale=float(k), edge_recoloured=facts_edge)
    write_coloured(f"{d}/dense.glb", Pp * k, Tp, Cp)
    del P, UV, T, img
    for ln in blender(f"{d}/dense.glb", f"{d}/b", s["tris"], s["mode"], 2 * TEX):
        if ln.startswith(("REMESHED", "LOW", "WRITTEN")):
            print("  " + ln, flush=True)
    if not os.path.exists(f"{d}/b_low.npz"):
        raise SystemExit("Blender wrote no light piece")
    if s["slot"] != "headwear":
        detail(name, path, d, k)
    facts.update(texture(name, d))
    low = np.load(f"{d}/b_low.npz")
    facts.update(triangles=int(len(low["T"])), vertices=int(len(low["P"])))
    json.dump(facts, open(f"{d}/facts.json", "w"), indent=1)
    return facts


def blender(*args):
    """Runs the Blender step (`meshyhair_bl.py`) and returns its output's lines."""
    bl = os.environ.get("BLENDER", "blender")
    r = subprocess.run([bl, "-b", "--factory-startup", "--disable-autoexec", "-P", f"{HERE}/meshyhair_bl.py", "--", *map(str, args)],
                       capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f"Blender failed:\n{r.stdout[-3000:]}\n{r.stderr[-2000:]}")
    return r.stdout.splitlines()


def detail(name, path, d, scale):
    """The strands of a hair piece or beard: its Meshy file with its own picture, cut and turned as `prepare` does, at `scale`
    (`detail.glb`, removed after), baked by Blender onto the light piece (`b_det.png`): the vertex colours alone lost them, and
    `texture` takes them from there."""
    from PIL import Image
    s = SOURCES[name]
    P, UV, T, img = read_meshy(path)
    P, inbox, manq = bust(s, P, UV, T, img)
    Pp, Tp, UVp = compact(P, T[~manq & inbox], UV)
    buf = io.BytesIO()
    Image.fromarray((img * 255).astype(np.uint8)).save(buf, "PNG")
    del img, P, UV, T
    write_textured(f"{d}/detail.glb", Pp * scale, Tp, UVp, buf.getvalue())
    blender(f"{d}/detail.glb", f"{d}/b", 0, f"detail:{d}/b_low.npz", 2 * TEX)
    os.remove(f"{d}/detail.glb")


def rebake(name, path, work):
    """The bakes of a prepared piece again onto its light piece as it is (so the files fitted from it stay right but for their picture),
    then its texture."""
    s = SOURCES[name]
    d = f"{work}/src/{name}"
    facts = json.load(open(f"{d}/facts.json"))
    blender(f"{d}/dense.glb", f"{d}/b", 0, f"bake:{s['mode'].split(':')[0]}:{d}/b_low.npz", 2 * TEX)
    if s["slot"] != "headwear":
        detail(name, path, d, facts["scale"])
    facts.update(texture(name, d))
    json.dump(facts, open(f"{d}/facts.json", "w"), indent=1)
    return facts


AO_K = .55               # how much of the baked occlusion goes into the texture
STRAND_K = .5            # and of the strand shading (the dense normals against the light ones)
LIGHT_K = .4             # the hair's lightness against its median, to this power (the game's light showed more lit and dark patches)
LIGHT_RANGE = (.8, 1.18)  # and within these
DETAIL_BLUR = 6           # the strands: the picture's detail finer than this (texels of the bake)
DETAIL_K = 1.0            # and how much of it


def texture(name, d):
    """The light piece's texture from its bakes (`TEX` square, JPEG) and, for hair and beards, the hair mask (white: takes the hair colour)."""
    from PIL import Image, ImageFilter
    s = SOURCES[name]

    def L(n):
        return np.asarray(Image.open(f"{d}/b_{n}.png").convert("RGB"), float) / 255
    col, ao, nhi, nlo = L("col"), L("ao")[..., 0], L("nhi") * 2 - 1, L("nlo") * 2 - 1
    cov = (col.sum(2) > .003) | (ao > .001)
    nhi /= np.maximum(np.linalg.norm(nhi, axis=2, keepdims=True), 1e-6)
    nlo /= np.maximum(np.linalg.norm(nlo, axis=2, keepdims=True), 1e-6)
    dn = np.clip((nhi * nlo).sum(2), 0, 1)
    shade = (1 - AO_K + AO_K * ao) * (1 - STRAND_K + STRAND_K * dn ** 2)
    out = col * shade[..., None]
    facts = {}
    mask = None
    if s["slot"] in ("hair", "beard"):
        # (what isn't hair, on a piece with `rings`: grey and light enough, in patches (a beard's metal rings); grey specks inside the
        # hair are hair, as is all of a piece without rings: the cut's edge takes a little of the mannequin's grey)
        sat = (col.max(2) - col.min(2)) / np.maximum(col.max(2), 1e-3)
        grey = cov & (sat < .22) & (col.mean(2) > 45 / 255)
        gi = Image.fromarray((grey * 255).astype(np.uint8))
        ring = np.asarray(gi.filter(ImageFilter.MinFilter(9)).filter(ImageFilter.MaxFilter(13)), bool) & grey if s.get("rings") else np.zeros_like(grey)
        if ring.any():
            # (rings are on the hanging braids only: the lower part of the piece; the mouth's edge took the mannequin's grey lips)
            low = np.load(f"{d}/b_low.npz")
            h, w = ring.shape
            ty, tx = np.nonzero(ring)
            k, _ = nearest(np.c_[(tx + .5) / w, (ty + .5) / h, np.zeros(len(tx))], np.c_[low["UV"], np.zeros(len(low["UV"]))])
            y = low["P"][k, 1]
            y0, y1 = low["P"][:, 1].min(), low["P"][:, 1].max()
            ring[ty[y > y0 + .6 * (y1 - y0)], tx[y > y0 + .6 * (y1 - y0)]] = False
        hair = cov & ~ring
        # (the hair as one hue at the feature's default, its lightness kept and narrowed: the engine tints a masked feature by the
        # chosen colour over the masked mean, channel by channel; deep shadows lifted so blond and grey show no black blotches)
        lum = out @ np.array([.3, .59, .11])
        if os.path.exists(f"{d}/b_det.png"):
            # (the strands: the Meshy picture's lightness against its own blur, on the vertex colours' (`detail`))
            det = np.asarray(Image.open(f"{d}/b_det.png").convert("L"), float) / 255
            dc = np.where(cov, det, 0)
            bl = np.asarray(Image.fromarray((dc * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(DETAIL_BLUR)), float) / 255
            wt = np.asarray(Image.fromarray((cov * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(DETAIL_BLUR)), float) / 255
            hp = np.clip(det / np.maximum(bl / np.maximum(wt, 1e-3), 1e-3), .5, 1.6)
            lum = lum * np.where(cov, hp, 1) ** DETAIL_K
        lm = np.median(lum[hair])
        g = np.clip((np.maximum(lum, 1e-4) / lm) ** LIGHT_K, *LIGHT_RANGE)
        out = np.where(hair[..., None], np.array(DEFAULT)[None, None] / 255 * g[..., None], out)
        mask = hair
        facts["not_hair"] = round(float((ring & cov).sum() / max(cov.sum(), 1)), 4)
    img = grow(out, cov)
    img.resize((TEX, TEX), Image.LANCZOS).save(f"{d}/tex.jpg", quality=88)
    if mask is not None:
        # (everything but the rings takes the colour: a texel the bake missed inside an island would keep the default brown)
        ring_wide = np.asarray(Image.fromarray(((~mask & cov) * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(3)), bool)
        mk = Image.fromarray((~ring_wide * 255).astype(np.uint8))
        mk.resize((TEX, TEX), Image.LANCZOS).convert("L").save(f"{d}/mask.png", optimize=True)
    facts["texture_bytes"] = os.path.getsize(f"{d}/tex.jpg")
    return facts


def grow(out, cov, rounds=40):
    """The texels outside the islands filled from their neighbours (so the islands' edges don't bleed black when filtered)."""
    from PIL import Image, ImageFilter
    im = Image.fromarray((np.clip(out, 0, 1) * 255).astype(np.uint8))
    m = Image.fromarray((cov * 255).astype(np.uint8))
    for _ in range(rounds):
        g = np.asarray(im.filter(ImageFilter.BoxBlur(1)), float)
        a = np.asarray(m) > 0
        gm = np.asarray(m.filter(ImageFilter.MaxFilter(3))) > 0
        b = np.asarray(m.filter(ImageFilter.BoxBlur(1)), float) / 255
        arr = np.asarray(im).copy()
        new = gm & ~a
        arr[new] = np.clip(g[new] / np.maximum(b[new, None], 1e-3), 0, 255)
        im, m = Image.fromarray(arr), Image.fromarray((gm * 255).astype(np.uint8))
    arr = np.asarray(im).copy()
    arr[np.asarray(m) == 0] = np.median(arr[cov], 0) if cov.any() else 0
    return Image.fromarray(arr)



# ---------------------------------------------------------------- the marks of a head

def profile_marks(P, H, nose):
    """On a head's middle line below the nose's tip: the nose's base (the profile's hollow under the tip), the upper lip's front, the
    mouth (the hollow under it, or the hole a head's mouth is) and the chin (the lowest point near the chin's front). `H`: the head's
    height measure (as `Head.H`)."""
    mid = P[np.abs(P[:, 0]) < .008 * H]
    ys = np.arange(nose[1], nose[1] - .06 * H, -.0015 * H)
    z = np.array([mid[np.abs(mid[:, 1] - y) < .0012 * H, 2].max() if (np.abs(mid[:, 1] - y) < .0012 * H).sum() else np.nan for y in ys])
    # (nothing at the middle within the face's depth: the mouth's hole)
    z = np.where(z > nose[2] - .05 * H, z, np.nan)
    k = np.arange(len(ys))
    zz = np.where(np.isfinite(z), z, -9)
    i_sub = int(np.argmin(np.where(np.isfinite(z) & (ys > nose[1] - .014 * H), z, 9)))
    i_lip = int(np.argmax(np.where((k > i_sub) & (ys > ys[i_sub] - .016 * H), zz, -99)))
    i_mouth = int(np.argmin(np.where((k > i_lip) & (ys > ys[i_lip] - .008 * H), zz, 99)))
    m = P[(np.abs(P[:, 0]) < .012 * H) & (P[:, 1] < ys[i_mouth] - .004 * H) & (P[:, 1] > nose[1] - .12 * H)]
    front = m[np.argmax(m[:, 2])]
    under = m[m[:, 2] > front[2] - .012 * H]
    chin = np.array([0, under[:, 1].min(), front[2]])
    return dict(sub=np.array([0, ys[i_sub], z[i_sub]]), lip=np.array([0, ys[i_lip], zz[i_lip]]), mouth=np.array([0, ys[i_mouth], zz[i_lip]]), chin=chin)


class Ours:
    """A mesh body's head (`bodies.py`), as `headpieces.build_all` prepares it: its surface (head and neck), ears, marks, the body."""

    def __init__(self, bid):
        import headpieces as HP
        import meshfigures as MF
        self.bid = bid
        spec = self.spec = B.BODIES[bid]
        body, _ = MF.prepare(bid)
        body.bid = bid
        if spec.get("prep"):
            import meshprep
            body = body.copy() if spec.get("horns") else body
            meshprep.head_prep(body, spec)
        self.body = body
        self.female, self.dragon = spec["female"], bool(spec.get("dragon"))
        kh = self.kh = HP.Head(body.copy())
        kh.src, kh.female, kh.race = body, spec["female"], spec["race"]
        self.H = kh.H
        z = body.tri_zone()
        T = body.T[z == mb.ZONES.index("head")]
        self.P, self.T = compact(body.P, T)
        self.top = self.P[:, 1].max()
        self.cz = kh.cz
        test, root = kh.ears()
        self.ear_test, self.root = test, root
        self.nose = self.P[np.argmax(np.where(self.P[:, 1] > self.top - .2 * self.H, self.P[:, 2], -9))]
        if not self.dragon:
            self.marks = profile_marks(self.P, self.H, self.nose)
            self.chin = self.marks["chin"]
        self.S, self.SN = samples(self.P, self.T, 3)
        if getattr(body, "horns", None) is not None and len(body.horns):
            # (what of the horns stayed in the head's zone (`meshprep.horn_mask` takes the thin part) isn't head: the hair stood out round it)
            _, dh = nearest(self.S, body.horns)
            self.S, self.SN = self.S[dh > HORN_SKIN * self.H], self.SN[dh > HORN_SKIN * self.H]
        self.S_ear = test(self.S) if root is not None else np.zeros(len(self.S), bool)
        self.ear = {}
        if root is not None:
            a0, a1, t, bt = root
            az = kh.azimuth(self.S)
            for sd in (1, -1):
                sel = (np.sign(self.S[:, 0]) == sd) & ~self.S_ear & (np.abs(az - (a0 + a1) / 2) < 12) & (np.abs(self.S[:, 1] - (t + bt) / 2) < .02 * self.H)
                self.ear[sd] = self.S[sel].mean(0)
        self.horns = getattr(body, "horns", None)
        self.tusks = getattr(body, "tusks", None)

    def azimuth(self, P):
        return np.degrees(np.arctan2(np.abs(P[:, 0]), P[:, 2] - self.cz))


class Manq:
    """A piece's mannequin (`prepare`'s, at its normalised size): its surface, ears and marks."""

    HM = .5 / .143       # its head's height measure: crown to neck 0.5, a body's crown to neck about .143 of `Head.H`

    def __init__(self, work, name):
        d = np.load(f"{work}/src/{name}/manq.npz")
        P, T = d["P"], d["T"]
        # (a sheet's bust stands off the middle: its head's middle moved to x = 0, z = 0; the piece is moved with it, `shift`)
        hd = P[P[:, 1] > neck_y(P)]
        self.shift = np.array([(hd[:, 0].min() + hd[:, 0].max()) / 2, 0, (hd[:, 2].min() + hd[:, 2].max()) / 2])
        P = P - self.shift
        self.P, self.T = P, T
        H = self.H = self.HM
        self.top = P[:, 1].max()
        self.neck = neck_y(P)
        up = P[:, 1] > self.neck
        self.nose = P[up][np.argmax(P[up, 2])]
        try:
            self.marks = profile_marks(P[up], H, self.nose)
            self.chin = self.marks["chin"]
        except ValueError:
            # (a beard's mannequin has no lower face: the beard was it)
            self.marks, self.chin = None, None
        # (the ears: in the band from the nose's base up to the brow, what stands out beyond the skull's width there)
        band = (P[:, 1] > self.nose[1] - .02 * H) & (P[:, 1] < self.nose[1] + .06 * H)
        self.ears_m = np.zeros(len(P), bool)
        self.ear = {}
        for sd in (1, -1):
            sm = band & (np.sign(P[:, 0]) == sd) & (P[:, 2] < self.nose[2] - .04 * H)
            mx = np.abs(P[sm, 0]).max()
            lump = sm & (np.abs(P[:, 0]) > mx - .012 * H)
            q = P[lump]
            self.ears_m |= sm & (np.abs(P[:, 0]) > mx - .02 * H) & (np.abs(P[:, 2] - np.median(q[:, 2])) < .035 * H)
            self.ear[sd] = np.array([sd * (mx - .012 * H), np.median(q[:, 1]), np.median(q[:, 2])])
        self.S, self.SN = samples(P, T, 0)
        _, dd = nearest(self.S, P[self.ears_m])
        self.S_ear = dd < .01 * H
        self.cz = (P[up & (P[:, 1] > self.nose[1]), 2].max() + P[up & (P[:, 1] > self.nose[1]), 2].min()) / 2


class Fit:
    """The mannequin's space onto a head's: x -> A (x - c) + b, then a smoothed field (`nonrigid`)."""

    def __init__(self, m, o):
        self.m, self.o = m, o
        cm, co = (m.ear[1] + m.ear[-1]) / 2, (o.ear[1] + o.ear[-1]) / 2
        if m.chin is None:
            s = np.mean([(o.top - co[1]) / (m.top - cm[1]), (o.nose[2] - co[2]) / (m.nose[2] - cm[2])])
        else:
            s = np.mean([(co[1] - o.chin[1]) / (cm[1] - m.chin[1]), (o.top - co[1]) / (m.top - cm[1]), (o.nose[2] - co[2]) / (m.nose[2] - cm[2])])
        self.c, self.b, self.A, self.s0 = cm, co, np.eye(3) * s, s
        self.ctrl = None
        # (what the fit compares: the mannequin above its neck, without ears)
        self.keep_m = (m.S[:, 1] > (m.chin[1] - .02 * m.H if m.chin is not None else m.neck)) & ~m.S_ear
        self.keep_o = ~o.S_ear & (o.S[:, 1] > o.chin[1] - .02 * o.H)

    def affine(self, x):
        return (x - self.c) @ self.A.T + self.b

    def icp(self, rounds=20, lam=.003):
        src = self.m.S[self.keep_m]
        src = src[thin(len(src), 5000)]
        tgt = self.o.S[self.keep_o]
        tgt = tgt[thin(len(tgt), 30000)]
        for _ in range(rounds):
            k, d = nearest(self.affine(src), tgt)
            ok = d < max(np.median(d) * 2.5, 1e-3)
            X = np.c_[src[ok] - self.c, np.ones(ok.sum())]
            Wr = lam * len(X) * np.diag([1, 1, 1, 0])
            M = np.linalg.solve(X.T @ X + Wr, X.T @ tgt[k[ok]] + Wr @ np.r_[self.A.T, np.zeros((1, 3))])
            self.A, self.b = M[:3].T, M[3]
        _, d = nearest(self.affine(src), tgt)
        self.err = float(np.median(d))
        return self.err

    def nonrigid(self, rounds=3, smooth=(60, 25, 10)):
        src = self.m.S[self.keep_m]
        src = src[thin(len(src), 5000)]
        x0 = self.affine(src)
        tgt = self.o.S[self.keep_o]
        nb, _ = knn(x0, x0, 12)
        D = np.zeros_like(x0)
        for r in range(rounds):
            k, d = nearest(x0 + D, tgt)
            ok = d < np.median(d) * 3 + 1e-4
            new = np.where(ok[:, None], tgt[k] - x0, D)
            for _ in range(smooth[min(r, len(smooth) - 1)]):
                new = .5 * new + .5 * new[nb].mean(1)
            D = new
        self.ctrl, self.D = x0, D

    def apply(self, X, k=8):
        Y = self.affine(X)
        if self.ctrl is None:
            return Y
        idx, d = knn(Y, self.ctrl, k)
        w = 1 / np.maximum(d, 1e-4) ** 2
        return Y + (self.D[idx] * w[..., None]).sum(1) / w.sum(1, keepdims=True)


# ---------------------------------------------------------------- mending a fitted piece

def keep_out(Q, T, o, gap, reach, rounds=3, ears=True):
    """Vertices within `reach` of the head that are less than `gap` above its surface lifted to it, the lift spread to their neighbours so
    the surface bends instead of creasing. `ears`: the ears count as head (a helmet goes over them)."""
    tw, E = welded(Q, T)
    S, N = (o.S, o.SN) if ears else (o.S[~o.S_ear], o.SN[~o.S_ear])
    for _ in range(rounds):
        k, d = nearest(Q, S)
        sd = ((Q - S[k]) * N[k]).sum(1)
        need = np.clip((gap(Q) if callable(gap) else gap) - sd, 0, None)
        lift = N[k] * (need * (d < reach))[:, None]
        Q = Q + spread(lift, tw, E, 3) * .5 + spread(lift, tw, E, 0)
    return Q


def cap_fit(Q, T, o, y_root, gap):
    """The hair's inner layer (facing the head, near it, above the hanging part, not on the ears) laid onto the scalp `gap` over it; every
    other vertex moved as its nearest inner vertices are, fading down the hanging part."""
    tw, E = welded(Q, T)
    N = mb.vertex_normals(Q, tw[T])[tw]
    S, SN = o.S[~o.S_ear], o.SN[~o.S_ear]
    k, d = nearest(Q, S)
    inner = (d < .03 * o.H) & ((N * SN[k]).sum(1) < -.2) & (Q[:, 1] > y_root)
    ctrl = np.where(inner)[0]
    if len(ctrl) < 20:
        return Q
    Dc = (S[k] + SN[k] * gap - Q)[ctrl]
    nb, _ = knn(Q[ctrl], Q[ctrl], 10)
    for _ in range(15):
        Dc = .5 * Dc + .5 * Dc[nb].mean(1)
    idx, dd = knn(Q, Q[ctrl], 8)
    w = 1 / np.maximum(dd, 1e-4) ** 2
    D = (Dc[idx] * w[..., None]).sum(1) / w.sum(1, keepdims=True)
    fade = np.clip(1 - (y_root - Q[:, 1]) / (.12 * o.H), .4, 1)
    return Q + D * fade[:, None]


def side_in(Q, o, y_from, keep=.3, ease=.03):
    """Hanging locks that splay out sideways (on a bust a lock's end may lie out on nothing) drawn in below `y_from` to `keep` of what
    stands out further than the hair does at the ears' height."""
    yb = o.root[3] if o.root is not None else y_from + .05 * o.H
    band = np.abs(Q[:, 1] - yb) < .012 * o.H
    xs = np.percentile(np.abs(Q[band, 0]), 95) if band.sum() > 5 else np.abs(Q[:, 0]).max()
    e = np.clip((y_from - Q[:, 1]) / (ease * o.H), 0, 1)
    ax = np.abs(Q[:, 0])
    over = np.clip(ax - xs, 0, None)
    out = Q.copy()
    out[:, 0] = np.sign(Q[:, 0]) * (ax - over * (1 - keep) * e)
    return out


def dressed(o):
    """Points of what a figure wears on its back and chest in the rest pose (the widest outfits, the plate, the cloak): what hanging hair
    and a beard lie over."""
    import garments as G
    if getattr(o, "_dressed", None) is None:
        pts = [G.dressed_points(o.body, o.female, st) for st in G.HAIR_CLEARS + ("clothes",)]
        o._dressed = np.vstack(pts + [o.S])
    return o._dressed


def hair_back(Q, T, o, y_from, margin, cell=.006, rounds=8, ease=.02):
    """The hanging part below `y_from` that lies inside the dressed body moved straight back until it clears the body's back by `margin`:
    long hair falls behind the shoulders and lies on the back; locks in front of the body stay where they are."""
    H = o.H
    S = back_points(o, y_from + .02 * H)
    ix = np.floor(S[:, [0, 1]] / (cell * H)).astype(int)
    key = ix[:, 0] * 100000 + ix[:, 1]
    zmin, zmax = {}, {}
    for k, z in zip(key, S[:, 2]):
        if z < zmin.get(k, 9):
            zmin[k] = z
        if z > zmax.get(k, -9):
            zmax[k] = z
    tw, E = welded(Q, T)
    e = np.clip((y_from - Q[:, 1]) / (ease * H), 0, 1) * (Q[:, 1] < y_from)

    def need(Q):
        q = np.floor(Q[:, [0, 1]] / (cell * H)).astype(int)
        kk = q[:, 0] * 100000 + q[:, 1]
        lo = np.array([min(zmin.get(k + dx * 100000 + dy, 9) for dx in (-1, 0, 1) for dy in (-1, 0, 1)) for k in kk])
        hi = np.array([max(zmax.get(k + dx * 100000 + dy, -9) for dx in (-1, 0, 1) for dy in (-1, 0, 1)) for k in kk])
        inside = (lo < 9) & (Q[:, 2] > lo - margin) & (Q[:, 2] < hi + .002 * H)
        return np.where(inside, Q[:, 2] - (lo - margin), 0) * e

    for _ in range(rounds):
        Q = Q - np.c_[np.zeros(len(Q)), np.zeros(len(Q)), spread(need(Q)[:, None], tw, E, 3)[:, 0]]
    return Q - np.c_[np.zeros(len(Q)), np.zeros(len(Q)), need(Q)]


def back_points(o, y_from):
    """The dressed back between the shoulder blades below `y_from` (as `garments.widest_back` takes it: the plate's pauldrons beside it
    pushed the hair's ends out behind the shoulders, where over any other outfit they stood off as a tail)."""
    S = dressed(o)
    bh = o.body.height()
    return S[(S[:, 1] < y_from) & (S[:, 2] < o.body.joint("Hips")[2] - .02 * bh) & (np.abs(S[:, 0]) < .065 * bh)]


def no_flap(Q, T, o, y_from, thick, band=.006):
    """The hanging part's back no further than `thick` behind the dressed back at its height (the widest outfit's, `back_points`): the
    bust's hem lay spread on the mannequin's shoulders, and fitted it stood off the back as a thin flat flap seen from the side."""
    H = o.H
    B_ = back_points(o, y_from)
    if len(B_) < 10:
        return Q
    tw, E = welded(Q, T)
    ys = np.sort(B_[:, 1])
    lim = np.full(len(Q), -9.0)
    hang = (Q[:, 1] < y_from) & (Q[:, 1] > ys[0])
    for i in np.where(hang)[0]:
        near = np.abs(B_[:, 1] - Q[i, 1]) < band * H
        if near.any():
            lim[i] = B_[near, 2].min() - thick
    dz = np.clip(lim - Q[:, 2], 0, None)
    for _ in range(3):
        dz = np.maximum(dz, spread(dz[:, None], tw, E, 2)[:, 0])
    return Q + np.c_[np.zeros(len(Q)), np.zeros(len(Q)), dz]


def ears_free(Q, T, o, gap):
    """The hair round the ears: at the ear's height its front edge turned back round the head to the ear's root, where the ear joins
    the head (eased out above and below), so there is no bare scalp before the ear and no hair over its face; then the hair the ear stands
    out of (inside the ear's own region: `Head.ears`) pressed onto the scalp `gap` over it, so the ear stands out over the hair behind it."""
    if o.root is None:
        return Q
    a0, a1, top, bottom = o.root
    H, cz = o.H, o.cz
    x, z = Q[:, 0], Q[:, 2] - cz
    r = np.hypot(x, z)
    a = np.degrees(np.arctan2(np.abs(x), z))
    y = Q[:, 1]
    w = np.where(y > top, 1 - np.clip((y - top) / (.015 * H), 0, 1), np.where(y < bottom, 1 - np.clip((bottom - y) / (.05 * H), 0, 1), 1))
    w = w * w * (3 - 2 * w)
    out = Q.copy()
    a_ear = a0 + 1.0
    for sd in (-1, 1):
        m = (np.sign(x) == sd) & (w > 0) & (a < 179)
        band = m & (y < top) & (y > bottom)
        if band.sum() < 5:
            continue
        a_lo = np.percentile(a[band], 1)
        na = np.where(a >= a_lo, a_ear + (a - a_lo) * (180 - a_ear) / (180 - a_lo), a_ear - (a_lo - a) * .3)
        an = np.radians(a + (na - a) * w)
        out[m, 0] = sd * r[m] * np.sin(an[m])
        out[m, 2] = cz + r[m] * np.cos(an[m])
    Q = out
    S, SN = o.S[~o.S_ear], o.SN[~o.S_ear]
    tw, E = welded(Q, T)
    for _ in range(3):
        under = o.ear_test(Q)
        if not under.any():
            break
        k, _ = nearest(Q, S)
        mv = np.where(under[:, None], S[k] + SN[k] * gap - Q, 0)
        Q = Q + spread(mv, tw, E, 2) * .5 + mv * .5
    return Q


def helmet_room(Q, o, gap, bands=24, pct=95):
    """A helmet widened as a whole so it clears the head, the ears (and on bearded heads the face) by `gap`: round the head's upright
    axis by a factor per height (the most its band needs, smoothed down the bands), then raised as far as the crown needs; its shape stays
    a helmet's (pushing each point out alone crumpled its cheek plates)."""
    H = o.H
    S, SN = o.S, o.SN
    k, d = nearest(Q, S)
    sd = ((Q - S[k]) * SN[k]).sum(1)
    need = np.clip(gap(Q) - sd, 0, None) * (d < .05 * H)
    x, z = Q[:, 0], Q[:, 2] - o.cz
    r = np.maximum(np.hypot(x, z), .02 * H)
    horiz = np.abs(SN[k, 1]) < .7
    f = 1 + need / r
    y0, y1 = Q[:, 1].min(), Q[:, 1].max()
    yb = np.clip(((Q[:, 1] - y0) / (y1 - y0) * bands).astype(int), 0, bands - 1)
    fb = np.ones(bands)
    for i in range(bands):
        m = (yb == i) & horiz
        if m.sum() > 5:
            fb[i] = np.percentile(f[m], pct)
    for _ in range(3):
        fb[1:-1] = np.maximum(fb[1:-1], (fb[:-2] + 2 * fb[1:-1] + fb[2:]) / 4)
    yc = y0 + (np.arange(bands) + .5) / bands * (y1 - y0)
    fv = np.interp(Q[:, 1], yc, fb)
    Q = np.c_[x * fv, Q[:, 1], o.cz + z * fv]
    k, d = nearest(Q, o.S)
    sd = ((Q - o.S[k]) * o.SN[k]).sum(1)
    up = (o.SN[k, 1] > .7) & (d < .05 * H)
    lift = np.percentile(np.clip(gap(Q) - sd, 0, None)[up], 95) if up.sum() > 5 else 0.0
    return Q + np.c_[np.zeros(len(Q)), np.full(len(Q), lift), np.zeros(len(Q))]


def mouth_align(Q, o):
    """A beard's moustache moved to this head's mouth: its top at the middle (just under the nose) to the head's nose base, and the
    beard's mouth (the gap between moustache and lower lip, if it has one) to the head's mouth; eased off toward the cheeks and the chin."""
    H, mk = o.H, o.marks
    az = o.azimuth(Q)
    mid = (np.abs(Q[:, 0]) < .008 * H) & (Q[:, 2] > o.cz) & (Q[:, 1] < o.nose[1])
    if mid.sum() < 5:
        return Q, {}
    ym = np.sort(Q[mid, 1])[::-1]
    y_top = ym[0]
    dy_top = mk["sub"][1] - .002 * H - y_top
    # (the mouth: the widest gap down the middle between the moustache's top and the chin)
    seg = ym[(ym < y_top - .008 * H) & (ym > mk["chin"][1] + .01 * H)]
    dy_mouth, y_mouth = dy_top, None
    if len(seg) > 2:
        g = seg[:-1] - seg[1:]
        i = int(np.argmax(g))
        if g[i] > .003 * H:
            y_mouth = (seg[i] + seg[i + 1]) / 2
            dy_mouth = mk["mouth"][1] - y_mouth
    y_c = mk["chin"][1] - .03 * H
    y_m = y_mouth if y_mouth is not None else (y_top + mk["chin"][1]) / 2
    y = Q[:, 1]
    dy = np.where(y >= y_m, dy_mouth + (dy_top - dy_mouth) * np.clip((y - y_m) / max(y_top - y_m, 1e-6), 0, 1),
                  dy_mouth * np.clip((y - y_c) / max(y_m - y_c, 1e-6), 0, 1))
    front = np.clip((95 - az) / 45, 0, 1)
    Q = Q + np.c_[np.zeros(len(Q)), dy * front, np.zeros(len(Q))]
    return Q, dict(moustache_moved=round(float(dy_top / H * B.BODIES[o.bid]["stand"]), 4), mouth_moved=round(float(dy_mouth / H * B.BODIES[o.bid]["stand"]), 4) if y_mouth is not None else None)


def beard_lay(Q, o, y_from, margin, bins=40, ease=.02):
    """The beard below `y_from` laid onto the chest's front: each level moved forward until its back side clears the dressed body's front
    there by `margin`, never less than the level above (a beard rests on the chest and falls from where it leaves it)."""
    H = o.H
    S = dressed(o)
    nk = o.body.joint("neck")
    hang = Q[:, 1] < y_from
    if hang.sum() < 10:
        return Q
    xw = np.percentile(np.abs(Q[hang, 0]), 95) + .005 * H
    S = S[(S[:, 1] < nk[1] - .003 * H) & (np.abs(S[:, 0]) < xw) & (S[:, 2] > nk[2])]
    y0 = Q[hang, 1].min()
    ed = np.linspace(y_from, y0, bins + 1)
    yc = (ed[:-1] + ed[1:]) / 2
    off = np.zeros(bins)
    for i in range(bins):
        q = hang & (Q[:, 1] <= ed[i]) & (Q[:, 1] > ed[i + 1] - 1e-9)
        b = np.abs(S[:, 1] - yc[i]) < max(ed[i] - ed[i + 1], .004 * H)
        if q.sum() > 3 and b.any():
            off[i] = max(0, S[b, 2].max() + margin - np.percentile(Q[q, 2], 5))
    off = np.maximum.accumulate(off)
    for _ in range(4):
        off[1:-1] = (off[:-2] + 2 * off[1:-1] + off[2:]) / 4
    off = np.maximum.accumulate(off)
    mv = np.interp(-Q[:, 1], -yc, off) * hang * np.clip((y_from - Q[:, 1]) / (ease * H), 0, 1)
    return Q + np.c_[np.zeros(len(Q)), np.zeros(len(Q)), mv]


def off_neck(Q, T, o, clear):
    """Beard vertices nearer than `clear` to the throat and the neck (the head's skin below the jaw's line, behind the chin) moved
    forward until they clear it: a beard hangs in front of the throat."""
    import headpieces as HP
    jaw = HP.jaw_line(o.kh, o.nose)
    neck = (o.S[:, 1] < jaw(o.S)) & (o.S[:, 2] < o.chin[2] - .01 * o.H) & ~o.S_ear
    S, N = o.S[neck], o.SN[neck]
    tw, E = welded(Q, T)
    for r in range(4):
        k, d = nearest(Q, S)
        sd = ((Q - S[k]) * N[k]).sum(1)
        # (only what is below the jaw's line, near the throat; out along the throat's skin, a little at a time)
        need = np.clip(clear - sd, 0, .01 * o.H) * (d < .03 * o.H) * (Q[:, 1] < jaw(Q))
        Q = Q + spread(N[k] * need[:, None], tw, E, 2 if r < 3 else 0)
    return Q


def shorten(Q, y_root, k):
    """What hangs below `y_root` made `k` as long (a short neck: halflings, gnomes)."""
    out = Q.copy()
    lo = Q[:, 1] < y_root
    out[lo, 1] = y_root - (y_root - Q[lo, 1]) * k
    return out


def neck_k(o):
    """How long what hangs is on this body against the human's: its neck and back (the neck's joint to the hips) over its head's size."""
    import headpieces as HP
    import meshfigures as MF

    def ratio(body, H):
        return (body.joint("neck")[1] - body.joint("Hips")[1]) / H
    if not hasattr(neck_k, "human"):
        hb, _ = MF.prepare("human_m")
        neck_k.human = ratio(hb, HP.Head(hb).H)
    return float(np.clip(ratio(o.body, o.H) / neck_k.human, .6, 1.0))


def cut_room(P, T, UV, J, W, pts, room):
    """The piece cut `room` round points `pts` (horns, a snout): triangles across the line split there (place and texture interpolated,
    the nearer end's weights), what is inside goes."""
    f = np.full(len(P), np.inf)
    for s0 in range(0, len(P), 2048):
        f[s0:s0 + 2048] = np.sqrt(((P[s0:s0 + 2048, None, :] - pts[None]) ** 2).sum(-1).min(1)) - room
    P, UV, J, W = list(P), list(UV), list(J), list(W)
    cache, Tn = {}, []

    def mid(a, b):
        key = (min(a, b), max(a, b))
        if key not in cache:
            t = f[a] / (f[a] - f[b])
            P.append(P[a] + (P[b] - P[a]) * t)
            UV.append(UV[a] + (UV[b] - UV[a]) * t)
            n = a if t < .5 else b
            J.append(J[n])
            W.append(W[n])
            cache[key] = len(P) - 1
        return cache[key]
    for tri in T:
        inside = f[tri] < 0
        if not inside.any():
            Tn.append(list(tri))
            continue
        if inside.all():
            continue
        k = int(np.where(inside if inside.sum() == 1 else ~inside)[0][0])
        a, b, c = tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]
        vb, vc = mid(a, b), mid(a, c)
        if inside[k]:
            Tn += [[vb, b, c], [vb, c, vc]]
        else:
            Tn.append([a, vb, vc])
    return np.array(P), np.array(Tn, int).reshape(-1, 3), np.array(UV), np.array(J), np.array(W)


# ---------------------------------------------------------------- weights and sway

def skin_rows(body, Q, n_all):
    """Each point's share of the skin nearest it (head and chest), as full rows over the joints."""
    cand = np.where(body.in_zones("head", "chest"))[0]
    k, d = knn(Q, body.P[cand], 6)
    iw = 1 / (d + .005) ** 2
    iw /= iw.sum(1, keepdims=True)
    R = np.zeros((len(Q), n_all))
    v = cand[k]
    for c in range(4):
        np.add.at(R, (np.repeat(np.arange(len(Q)), 6), body.J[v, c].ravel()), (body.W[v, c] * iw).ravel())
    return R / np.maximum(R.sum(1, keepdims=True), 1e-9)


def head_rows(body, n_all, n):
    R = np.zeros((n, n_all))
    R[:, body.jnames.index("Head")] = 1
    return R


def chain_points(Q, sel, y_root, nb):
    """A chain down the vertices `sel` from `y_root` to their lowest: the middle of each band of heights, smoothed along."""
    ytip = np.percentile(Q[sel, 1], 2)
    pts = []
    for j in range(nb + 1):
        y = y_root - j / nb * (y_root - ytip)
        wd = .03 * (y_root - ytip) + 1e-3
        band = sel & (np.abs(Q[:, 1] - y) < wd)
        while band.sum() < 3:
            wd *= 1.5
            band = sel & (np.abs(Q[:, 1] - y) < wd)
        pts.append(np.median(Q[band], 0))
    A = np.array(pts, float)
    for _ in range(2):
        A[1:-1] = (A[:-2] + 2 * A[1:-1] + A[2:]) / 4
    return A, ytip


def fit_colliders(chains, o, colliders, margin):
    """The piece's colliders: the torso's rod split at the chest (an upper rod round the neck's foot would hold the nape's hair out), each
    made thinner (never below half) until the chains' points (not their fastenings) clear it by `margin`, so the settled chains rest where
    the piece was built."""
    Hs = o.body.height()
    P = np.vstack([np.array(h, float)[1:] for h in chains])
    split = []
    for c in colliders:
        if c["bone"] == "Hips" and c["to"] == "neck":
            split += [dict(c, to="Spine01"), dict(c, bone="Spine01", to="Spine", radius=c["radius"] * 1.4), dict(c, bone="Spine")]
        else:
            split.append(c)
    out = []
    for c in split:
        a, b = o.body.joint(c["bone"]), o.body.joint(c["to"])
        ab = b - a
        t = np.clip(((P - a) @ ab) / (ab @ ab), 0, 1)
        d = np.linalg.norm(P - (a + t[:, None] * ab), axis=1).min()
        r = c["radius"] * Hs
        r2 = d - margin if c["bone"] == "Spine01" else min(r, max(d - margin, .5 * r))
        out.append(dict(c, radius=round(float(max(r2, .3 * r) / Hs), 4)))
    return out


def rig(Q, o, slot, s, y_root):
    """Weights and sway chains of a fitted piece: (J, W, bones, chains). Above `y_root` the head's bone; below it the chains (`chains`
    locks across, round the back; `braids`: one chain down each braid, found as the hanging part's clusters across), a share of the
    nearest skin mixed in down them."""
    import garments as G
    body, H = o.body, o.H
    nj = len(body.jnames)
    hang = Q[:, 1] < y_root
    nc = s.get("chains") or s.get("braids")
    if not nc or hang.sum() < 30:
        return (*G.top4(head_rows(body, nj, len(Q))), [], [])
    nb = BONES if s.get("chains") else 6
    if s.get("chains"):
        az = np.degrees(np.arctan2(Q[:, 0], -(Q[:, 2] - o.cz)))
        a0, a1 = np.percentile(az[hang], [2, 98])
        ac = np.linspace(a0, a1, nc)
        sp = (a1 - a0) / (nc - 1)
        q = np.clip((az - a0) / sp, 0, nc - 1)
        chains, tips = [], []
        for c in range(nc):
            A, yt = chain_points(Q, hang & (np.abs(az - ac[c]) < sp * .75), y_root, nb)
            chains.append(A)
            tips.append(yt)
    else:
        # (the braids: the hanging part's lower half split across by k-means on x)
        low = hang & (Q[:, 1] < y_root - .5 * (y_root - Q[hang, 1].min()))
        cx = np.percentile(Q[low, 0], np.linspace(10, 90, nc)) if nc > 1 else np.array([np.median(Q[low, 0])])
        for _ in range(20):
            lab = np.argmin(np.abs(Q[low, 0][:, None] - cx[None]), 1)
            cx = np.array([Q[low, 0][lab == c].mean() if (lab == c).any() else cx[c] for c in range(nc)])
        cx = np.sort(cx)
        near = np.argmin(np.abs(Q[:, 0][:, None] - cx[None]), 1)
        chains, tips = [], []
        for c in range(nc):
            A, yt = chain_points(Q, hang & (near == c), y_root, nb)
            chains.append(A)
            tips.append(yt)
        q = np.interp(Q[:, 0], cx, np.arange(nc)) if nc > 1 else np.zeros(len(Q))
    tips = np.array(tips)
    ytip = np.interp(q, np.arange(nc), tips) if nc > 1 else np.full(len(Q), tips[0])
    sdown = (y_root - Q[:, 1]) / np.maximum(y_root - ytip, 1e-6) * nb
    bones, idx = G.chain_bones(body, [list(c) for c in chains], "Beard" if slot == "beard" else "Hair", "Head")
    n_all = nj + len(bones)
    rows = G.chain_rows(n_all, np.clip(sdown, 0, None), q, idx, False)
    on_head = np.clip(-sdown * 2 + 1, 0, 1)
    rows *= (1 - on_head)[:, None]
    rows[:, body.jnames.index("Head")] += on_head
    share = (.5 if slot == "hair" else .3) * np.clip(sdown / nb, 0, 1) ** .7
    rows = rows * (1 - share)[:, None] + skin_rows(body, Q, n_all) * share[:, None]
    J, W = G.top4(rows)
    return J, W, bones, chains


# ---------------------------------------------------------------- one piece on one head

HAIR_GAP = .006           # the hair's inner layer over the scalp (parts of the figure's height, `Ours.H`)
EAR_GAP = .004            # the hair under an ear
HANG_MARGIN = .012        # hanging hair over the dressed back
HANG_THICK = .008         # and its back at most this far behind it
BEARD_MARGIN = .008       # a beard over the dressed chest
THROAT = .016             # a beard off the throat
HELMET_GAP = .012         # a helmet over the head and the ears
BEARD_ROOM = .02          # and over a face that may wear a beard (heads offered beards)
EAR_DROP = .073           # a human's ears below the crown (a dragonborn's head has none: its cranium is measured there)
HORN_SKIN = .006          # the head's surface this near a horn's points is the horn's
HORN_ROOT = .012          # a horn's root: its points this near the head's surface (the hair is cut round them)
CAP_UP = .012             # a dragonborn's cap: the helmet above the brow, this far over its ears' height


_HUMAN = []


def human():
    """The human man's head (`Ours`), once."""
    if not _HUMAN:
        _HUMAN.append(Ours("human_m"))
    return _HUMAN[0]


def cranium_of(o):
    """A head's cranium as (width at the ears' height, its middle in depth, its crown): behind the face, `EAR_DROP` below the crown."""
    y = o.top - EAR_DROP * o.H
    b = (np.abs(o.S[:, 1] - y) < .01 * o.H) & (o.S[:, 2] < o.cz + .03 * o.H)
    return np.abs(o.S[b, 0]).max(), o.cz, o.top


def to_cranium(Q, a, b):
    """Points fitted on head `a` carried to head `b` by their craniums: widths, depths and heights alike, crowns together."""
    wa, za, ta = cranium_of(a)
    wb, zb, tb = cranium_of(b)
    k = wb / wa
    return np.c_[Q[:, 0] * k, tb + (Q[:, 1] - ta) * k, zb + (Q[:, 2] - za) * k]


def fit_piece(o, work, name):
    """Piece `name` on head `o`: (P, N, T, UV, J, W, bones, facts)."""
    s = SOURCES[name]
    m = Manq(work, name)
    low = np.load(f"{work}/src/{name}/b_low.npz")
    P, T, UV = low["P"] - m.shift, low["T"], low["UV"]
    # (a dragonborn's head has no face to register on: its helmet is the human man's, carried over by the cranium, `to_cranium`)
    f = Fit(m, o if not o.dragon else human())
    f.icp()
    if s["slot"] != "headwear":
        # (a helmet is steel: the affine fit only, then widened as a whole, `helmet_room`)
        f.nonrigid()
    Q = f.apply(P)
    if o.dragon:
        # (a cap above the eyes: the cheek plates and the nose guard would close round the snout; cut where a human's ears begin)
        hm = human()
        keep = (Q[T, 1] > hm.top - (EAR_DROP - CAP_UP) * hm.H).all(1)
        Q, T, UV = compact(Q, T[keep], UV)
        Q = to_cranium(Q, hm, o)
    H = o.H
    facts = dict(error=round(float(f.err / H * o.spec["stand"]), 4))
    y_root = None
    if s["slot"] == "hair":
        y_root = (o.root[3] if o.root is not None else o.nose[1]) - .01 * H
        Q = cap_fit(Q, T, o, y_root, HAIR_GAP * H)
        Q = shorten(Q, y_root, neck_k(o))
        Q = side_in(Q, o, o.body.joint("neck")[1] + .05 * H)
        Q = hair_back(Q, T, o, o.body.joint("neck")[1] + .02 * H, HANG_MARGIN * H)
        Q = no_flap(Q, T, o, o.body.joint("neck")[1] + .02 * H, HANG_THICK * H)
        Q = ears_free(Q, T, o, EAR_GAP * H)
        Q = keep_out(Q, T, o, .003 * H, .03 * H, ears=False)
    elif s["slot"] == "beard":
        Q, moved = mouth_align(Q, o)
        facts.update(moved)
        y_root = o.chin[1] - .005 * H
        Q = shorten(Q, y_root, neck_k(o))
        Q = beard_lay(Q, o, o.chin[1], BEARD_MARGIN * H)
        Q = off_neck(Q, T, o, THROAT * H)
        Q = keep_out(Q, T, o, .002 * H, .03 * H, ears=False)
    else:
        bearded = (not o.female or o.spec.get("beards")) and not o.dragon
        face = (o.S[:, 1] < o.nose[1] + .01 * H) & (o.azimuth(o.S) < 100) if bearded else None

        def gap(X):
            if face is None:
                return np.full(len(X), HELMET_GAP * H)
            k, _ = nearest(X, o.S)
            return np.where(face[k], BEARD_ROOM * H, HELMET_GAP * H)
        # (a dragonborn's cap widened by one factor: per height, the frills behind its brow widened it into a hat; they come through)
        Q = helmet_room(Q, o, gap, bands=1, pct=50) if o.dragon else helmet_room(Q, o, gap)
        Q = keep_out(Q, T, o, lambda X: .6 * gap(X), .04 * H, rounds=2)
    tw = mb.weld(Q, 1e-6)
    N = mb.vertex_normals(Q, tw[T])[tw]
    if s["slot"] != "headwear":
        # (lit as a volume: each normal turned halfway toward the way out from the head's middle (below the neck: from the spine's line),
        # never inward: the folds a warped shell gets would show as dark blotches)
        nk = o.body.joint("neck")
        cen = np.array([0, nk[1] + .1 * H, o.cz])
        out = Q - cen
        out[Q[:, 1] < cen[1], 1] *= .3
        out = mb.unit(out)
        N = np.where(((N * out).sum(1) < 0)[:, None], -N, N)
        N = mb.unit(N + out)
    if s["slot"] == "headwear":
        J, W = __import__("garments").top4(head_rows(o.body, len(o.body.jnames), len(Q)))
        bones, chains = [], []
    else:
        J, W, bones, chains = rig(Q, o, s["slot"], s, y_root)
    # (hair is cut round the horns' roots and a beard round the tusks; a helmet is not cut: the horns sweep back close over the head, and
    # a hole along them showed the scalp through the steel, so they come out of it where they leave it; a dragonborn's cap is above the
    # snout)
    import headpieces as HP
    room = []
    if o.horns is not None and len(o.horns) and s["slot"] == "hair":
        _, dh = nearest(o.horns, o.S)
        roots = o.horns[dh < HORN_ROOT * H]
        room.append((roots if len(roots) else o.horns, HP.HORN_ROOM["hair"] * H))
    if o.tusks is not None and len(o.tusks) and s["slot"] == "beard":
        room.append((o.tusks, HP.TUSK_ROOM * H))
    for pts, r in room:
        n0 = len(Q)
        Q, T, UV, J, W = cut_room(Q, T, UV, J, W, pts, r)
        N = np.r_[N, mb.vertex_normals(Q, T)[n0:]]
    facts.update(chains=len(chains), sway_bones=len(bones), triangles=int(len(T)), y_root=None if y_root is None else float(y_root))
    return Q, N, T, UV, J, W, bones, chains, facts


def piece_name(bid, slot, style):
    p = B.BODIES[bid]["ids"][1]
    return f"{p}_{slot}_{style}" if slot in ("hair", "beard") else f"{p}_{style}"


def mask_rel(name):
    return f"models/meshy_{name}_mask.png"


def fit_all(work, out, wanted, pieces=None):
    """Every piece onto every head of `wanted`: the files and masks into `out/models`, the numbers into `out/meshyhair.json`."""
    import headpieces as HP
    os.makedirs(f"{out}/models", exist_ok=True)
    path_json = f"{out}/meshyhair.json"
    state = json.load(open(path_json)) if os.path.exists(path_json) else {}
    for name in SOURCES:
        if os.path.exists(f"{work}/src/{name}/mask.png"):
            import shutil
            shutil.copyfile(f"{work}/src/{name}/mask.png", f"{out}/{mask_rel(name)}")
    for bid in wanted:
        o = Ours(bid)
        for slot, style in jobs(bid):
            name = source_for(bid, slot, style)
            if not name or (pieces and name not in pieces):
                continue
            print(f"{bid} {slot} {style} <- {name}", flush=True)
            Q, N, T, UV, J, W, bones, chains, facts = fit_piece(o, work, name)
            pid = piece_name(bid, slot, style)
            d = piece_def(bid, slot, style, name)
            if chains:
                kind = "beard" if slot == "beard" else "hair"
                cl = fit_colliders(chains, o, HP.head_colliders(o.kh, front=slot == "beard"), .004 * o.body.height())
                d["sway"] = dict(HP.HEAD_SWAY[kind], stiffness=STIFF, colliders=cl)
            jpg = open(f"{work}/src/{name}/tex.jpg", "rb").read()
            n = write(f"{out}/models/{pid}.glb", o.body, pid, Q, N, T, UV, J, W, bones, jpg, d)
            facts.update(bytes=n, vertices=int(len(np.unique(mb.weld(Q, 1e-6)))), source=name)
            print(f"  models/{pid}.glb: {facts['triangles']} triangles, {n // 1024} KB, {len(bones)} sway bones, fit error {facts['error']}"
                  + (f", moustache moved {facts.get('moustache_moved')}" if slot == "beard" else ""), flush=True)
            state.setdefault(bid, {})[pid] = facts
            json.dump(state, open(path_json, "w"), indent=1)


def jobs(bid):
    """The (slot, style) of every piece `headpieces.build_all` makes for body `bid`."""
    import headpieces as HP
    spec = B.BODIES[bid]
    out = [] if spec.get("dragon") else [("hair", s) for s in HP.styles_of(spec)]
    if (not spec["female"] or spec.get("beards")) and not spec.get("dragon"):
        out += [("beard", s) for s in HP.BEARDS]
    return out + [("headwear", s) for s in HP.HEADWEAR]


def piece_def(bid, slot, style, name):
    """The model definition of a fitted piece (its sway, when it has chains, is added by `fit_all`)."""
    import garments as G
    spec = B.BODIES[bid]
    pid = piece_name(bid, slot, style)
    label = {"hair": f"{style.replace('_', ' ').capitalize()} hair", "beard": f"{style.capitalize()} beard"}.get(slot, style.replace("_", " ").capitalize())
    d = dict(id=pid, name=f"{label} ({spec['name'].lower()})", file=f"models/{pid}.glb", height=spec["height"],
             part=dict(slot=slot, style=style if slot == "headwear" else f"{slot}_{style}", **({} if slot == "headwear" else {"offer": True})))
    if slot in ("hair", "beard"):
        d["features"] = [dict(name="hair", shades=[], colors=[list(x) for x in G.HAIRS], mask=mask_rel(name))]
    else:
        d["features"] = []
        d["part"]["hides"] = ["hair"]
    return d


def write(path, body, name, Q, N, T, UV, J, W, bones, jpg, d):
    """The piece's file on the body's skeleton, its definition in `asset.extras` (`definition_of` reads it back)."""
    n = mb.write_piece(path, body, name, Q, N, T, J, W, UV=UV, image=jpg, mime="image/jpeg", bones=bones)
    g = mb.Glb(path)
    g.j["asset"]["extras"] = {"rustpg_definition": d}
    return mb.write_glb(path, g.j, g.bin)


TAKEN = set()             # the files `take` put into a build (build.py marks them `hair` in the manifest)


def source_of(rel):
    """Where a fitted file (`models/...`, a piece or a mask) comes from: $KIT_HAIR (a `meshyhair.py fit --out` folder), else the starter
    library's when it has the bytes the kit's manifest names for it (the pieces themselves, from an outside service, aren't in the
    repository)."""
    import hashlib
    store = os.environ.get("KIT_HAIR")
    if store:
        if not os.path.exists(f"{store}/{rel}"):
            raise SystemExit(f"{rel} isn't in KIT_HAIR ({store}): fit the pieces with meshyhair.py (scripts/art/kit/README.md)")
        return f"{store}/{rel}"
    man = f"{HERE}/manifest.json"
    was = json.load(open(man))["files"].get(rel, {}) if os.path.exists(man) else {}
    c = os.path.normpath(f"{HERE}/../../../assets/starter_library/{rel}")
    if was.get("hair") and os.path.exists(c) and hashlib.sha256(open(c, "rb").read()).hexdigest() == was.get("sha256"):
        return c
    raise SystemExit(f"{rel} is fitted from a Meshy piece (meshyhair.py), and the starter library's file isn't the manifest's: set KIT_HAIR "
                     "to the folder meshyhair.py fit wrote")


def take(bid, slot, style, path):
    """The fitted file of a style on body `bid` put at `path`, and its piece's hair mask beside it (`source_of`)."""
    import shutil
    name = source_for(bid, slot, style)
    rel = f"models/{os.path.basename(path)}"
    out = os.path.dirname(os.path.dirname(path))
    todo = [rel] + ([mask_rel(name)] if SOURCES[name]["slot"] != "headwear" else [])
    for r in todo:
        src = source_of(r)
        if os.path.abspath(src) != os.path.abspath(f"{out}/{r}"):
            shutil.copyfile(src, f"{out}/{r}")
        TAKEN.add(os.path.basename(r))


def definition_of(path):
    """A fitted piece's model definition, as `fit_all` wrote it into the file."""
    return mb.Glb(path).j["asset"]["extras"]["rustpg_definition"]


def main():
    args = sys.argv[1:]
    if not args or args[0] not in ("prepare", "rebake", "retexture", "fit") or "--work" not in args:
        raise SystemExit(__doc__)
    work = args[args.index("--work") + 1]
    opt = ("--work", "--out", "--pieces")
    rest = [a for k, a in enumerate(args[1:], 1) if not a.startswith("--") and args[k - 1] not in opt]
    if args[0] == "prepare":
        for a in rest:
            name, path = a.split("=", 1)
            print(name, flush=True)
            print("  ", prepare(name, path, work), flush=True)
        return
    if args[0] == "rebake":
        for a in rest:
            name, path = a.split("=", 1)
            print(name, rebake(name, path, work), flush=True)
        return
    if args[0] == "retexture":
        # (the texture and mask again from a prepared piece's bakes, without Blender)
        for name in rest:
            d = f"{work}/src/{name}"
            facts = json.load(open(f"{d}/facts.json"))
            facts.update(texture(name, d))
            json.dump(facts, open(f"{d}/facts.json", "w"), indent=1)
            print(name, facts, flush=True)
        return
    fit_all(work, args[args.index("--out") + 1], rest or list(B.BODIES), args[args.index("--pieces") + 1].split(",") if "--pieces" in args else None)


if __name__ == "__main__":
    main()
