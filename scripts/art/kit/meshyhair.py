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
  meets this head's nose base and mouth (`mouth_align`: the head's own marks, not only its shape; the mouth as the head's texture paints
  it, `painted_mouth`, the lips of most heads being painted on a flat lower face) and opened over the mouth (`mouth_open`: the moustache
  above the upper lip, the chin's hair below the lower one).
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
import kitlib  # noqa: E402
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
    "hair_f_bun": dict(slot="hair", box=None, tris=6000, mode="sdf:.008,.004,.01,2"),
    "hair_m_ponytail": dict(slot="hair", box=(0, .9, -1, 0), turn=-40, tris=7000, mode="sdf:.006,.003,.008,2", braids=1),
    # (the mohawk: a crest, `crest`: carried on along the head's middle line to the nape, not mended as hanging hair)
    "hair_mohawk2": dict(slot="hair", box=None, tris=5000, mode="sdf:.006,.003,.008,2", crest=True),
    # (the hood: cloth, its own cream wool as light as the bust's grey: the bust told apart by its colour's warmth, `manq`; collapsed as it
    # is, `cloth`; its colour the cloak's, `tint`)
    "hood": dict(slot="headwear", box=None, tris=6000, mode="sdf:.006,.003,.006,2", manq="chroma", cloth=True, tint=(61, 90, 58)),
}
TEX = 512                # the texture's side (the pilot's 1024 tripled a piece's file for little to see at the game's size)
STIFF = .8               # hair's and beards' sway stiffness (the scripted hair's .3 let the chains tear holes into a closed shell)
DEFAULT = (90, 58, 34)   # the hair feature's default colour: the texture's one hue
BONES = 4                # sway bones down a lock of long hair (a braid: 6)


def source_for(bid, slot, style):
    """The piece (a `SOURCES` name) the style is made of on body `bid`, or None (the style stays the kit's scripted one). Men wear the
    men's cuts, women the women's (the bun and the mohawk are everyone's); dwarves (men and women) the dwarf's braided beard as their long
    beard; dragonborn only the helmet."""
    spec = B.BODIES[bid]
    f, race = spec["female"], spec["race"]
    if slot == "headwear":
        # (a dragonborn's hood stays the kit's: Meshy's, placed on its long head and broad shoulders, folded at the nape)
        return {"helmet": "helmet_open", "hood": None if spec.get("dragon") else "hood"}.get(style)
    if spec.get("dragon"):
        return None
    if slot == "hair":
        return {"short": "hair_f_short" if f else "hair_m_short", "long": "hair_f_long" if f else "hair_m_long",
                "ponytail": "hair_f_braid" if f else "hair_m_ponytail", "shoulder_length": None if f else "hair_m_shoulder",
                "bun": "hair_f_bun", "mohawk": "hair_mohawk2"}.get(style)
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


def chroma_bust(P, T, c, rounds=8):
    """The bust's triangles of a piece as light as it (the hood's cream wool): the bust's grey is neutral (red and blue within 6), the
    wool warm; each triangle then takes the vote of its neighbours over the welded mesh `rounds` times (specks of either in the other)."""
    tw = mb.weld(P, 1e-6)
    Tw = tw[T]
    v = (np.abs(c[:, 0] - c[:, 2]) < 6).astype(float)
    n = len(P)
    cnt = np.bincount(Tw.ravel(), minlength=n).astype(float)
    for _ in range(rounds):
        s = np.bincount(Tw.ravel(), weights=np.repeat(v, 3), minlength=n) / np.maximum(cnt, 1)
        v = (s[Tw].mean(1) > .5).astype(float)
    return v > .5


def bust(s, P, UV, T, img):
    """A Meshy file's bust as the piece `s` takes it: (its points, turned to face the front if it is seen from another side; the triangles
    in its `box`; those of the mannequin: light neutral grey (the helmet's steel is darker))."""
    c = at_uv(img, UV[T].mean(1)) * 255
    if s.get("manq") == "chroma":
        manq = chroma_bust(P, T, c)
    else:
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
CLOTH_AO = .35            # the hood's occlusion in its texture
CLOTH_AO_FLOOR = .5       # and its darkest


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
    # (cloth has no strands: the dense and the light normals of its folds point apart where the two faces lie close, which drew black
    # blotches; its occlusion is softer and has a floor where the bake missed)
    ao_k, strand_k = (CLOTH_AO, 0) if s.get("cloth") else (AO_K, STRAND_K)
    if s.get("cloth"):
        ao = np.maximum(ao, CLOTH_AO_FLOOR)
    shade = (1 - ao_k + ao_k * ao) * (1 - strand_k + strand_k * dn ** 2)
    out = col * shade[..., None]
    facts = {}
    mask = None
    if s["slot"] in ("hair", "beard") or s.get("cloth"):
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
        if s.get("cloth"):
            # (the hood's clasp: its own bronze, out of the mask; the wool in the cloak's colour)
            ring = clasp_texels(d, cov)
            hair = cov & ~ring
            out = np.where(ring[..., None], np.array(CLASP)[None, None] / 255 * np.clip(lum / max(np.median(lum[ring]), 1e-3), .6, 1.4)[..., None]
                           if ring.any() else out, out)
        out = np.where(hair[..., None], np.array(s.get("tint", DEFAULT))[None, None] / 255 * g[..., None], out)
        mask = hair
        facts["not_hair"] = round(float((ring & cov).sum() / max(cov.sum(), 1)), 4)
    else:
        # (the helmet's steel made as light as the plate armour's and as grey, its light and detail kept: Meshy's was nearly black)
        lum = out @ np.array([.3, .59, .11])
        k = STEEL / 255 / max(np.median(lum[cov]), 1e-3)
        out = np.clip(lum[..., None] * k + (out - lum[..., None]) * .5 * k, 0, 1)
        facts["steel_lifted"] = round(float(k), 3)
    img = grow(out, cov)
    img.resize((TEX, TEX), Image.LANCZOS).save(f"{d}/tex.jpg", quality=88)
    if mask is not None:
        # (everything but the rings takes the colour: a texel the bake missed inside an island would keep the default brown)
        ring_wide = np.asarray(Image.fromarray(((~mask & cov) * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(3)), bool)
        mk = Image.fromarray((~ring_wide * 255).astype(np.uint8))
        mk.resize((TEX, TEX), Image.LANCZOS).convert("L").save(f"{d}/mask.png", optimize=True)
    facts["texture_bytes"] = os.path.getsize(f"{d}/tex.jpg")
    return facts


CLASP = (201, 160, 60)    # the hood's clasp: the cloak's brooch gold (`figure.TRIM`)
CLASP_R = .022            # its radius round the frontmost point at the throat (the bust's crown to neck: 0.5)


def clasp_texels(d, cov):
    """The texels of the hood's clasp: the light piece's points within `CLASP_R` of where the cape's fronts meet, the highest cloth in front
    of the throat near the middle (the face's opening above it is open)."""
    low = np.load(f"{d}/b_low.npz")
    P = low["P"]
    band = (np.abs(P[:, 0]) < .03) & (P[:, 2] > .05) & (P[:, 1] < P[:, 1].max() - .3)
    if band.sum() < 3:
        return np.zeros_like(cov)
    top = band & (P[:, 1] > P[band, 1].max() - .03)
    c = P[top].mean(0)
    c[2] = P[top, 2].max()
    h, w = cov.shape
    ty, tx = np.nonzero(cov)
    k, _ = nearest(np.c_[(tx + .5) / w, (ty + .5) / h, np.zeros(len(tx))], np.c_[low["UV"], np.zeros(len(low["UV"]))])
    near = np.linalg.norm(P[k] - c, axis=1) < CLASP_R
    out = np.zeros_like(cov)
    out[ty[near], tx[near]] = True
    return out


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


def face_column(body, T, x, y0, y1, step):
    """Down the face's front from `y0` to `y1` at `x` (each `step`): the height, the frontmost skin's depth and the colour its texture paints
    there (rows nothing covers left out); None when the body's file has no colour texture."""
    import io
    from PIL import Image
    g = getattr(body, "src", None)
    try:
        tex = g.j["textures"][g.j["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"]]["source"]
        bv = g.j["bufferViews"][g.j["images"][tex]["bufferView"]]
        o = bv.get("byteOffset", 0)
        img = np.asarray(Image.open(io.BytesIO(bytes(g.bin[o:o + bv["byteLength"]]))).convert("RGB")).astype(float)
    except (AttributeError, KeyError, IndexError, TypeError):
        return None
    if len(body.UV) != len(body.P):
        return None
    h, w, _ = img.shape
    A, Bv, C = body.P[T[:, 0]], body.P[T[:, 1]], body.P[T[:, 2]]
    lo, hi = np.minimum(np.minimum(A, Bv), C), np.maximum(np.maximum(A, Bv), C)
    rows = []
    for y in np.arange(y0, y1, -step):
        r = np.nonzero((lo[:, 1] <= y) & (hi[:, 1] >= y) & (lo[:, 0] <= x) & (hi[:, 0] >= x))[0]
        if not len(r):
            continue
        a, v0, v1 = A[r, :2], Bv[r, :2] - A[r, :2], C[r, :2] - A[r, :2]
        v2 = np.array([x, y]) - a
        den = v0[:, 0] * v1[:, 1] - v1[:, 0] * v0[:, 1]
        den = np.where(np.abs(den) > 1e-12, den, np.nan)
        u = (v2[:, 0] * v1[:, 1] - v1[:, 0] * v2[:, 1]) / den
        v = (v0[:, 0] * v2[:, 1] - v2[:, 0] * v0[:, 1]) / den
        inside = (u >= 0) & (v >= 0) & (u + v <= 1)
        if not inside.any():
            continue
        r, u, v = r[inside], u[inside], v[inside]
        zz = A[r, 2] * (1 - u - v) + Bv[r, 2] * u + C[r, 2] * v
        k = int(np.argmax(zz))
        t = T[r[k]]
        uv = body.UV[t[0]] * (1 - u[k] - v[k]) + body.UV[t[1]] * u[k] + body.UV[t[2]] * v[k]
        rows.append((y, zz[k], *img[int(np.clip((uv[1] % 1) * (h - 1), 0, h - 1)), int(np.clip((uv[0] % 1) * (w - 1), 0, w - 1))]))
    return np.array(rows) if rows else None


MOUTH_LIP = .005         # (parts of the height) the upper lip's front this far above the painted mouth's line


def painted_mouth(o):
    """The mouth's line as the head's texture paints it: the darkest line down the middle (three columns, smoothed) between the nose's
    base and the chin. Most heads (Meshy's) have flat lower faces, their lips painted and in the normal map only, where the profile
    found the nose's underside as the lips; None without a texture."""
    H = o.H
    y0, y1 = o.marks["sub"][1] - .004 * H, o.marks["chin"][1] + .012 * H
    cols = [face_column(o.body, o.T_full, x * H, y0, y1, .0008 * H) for x in (-.004, 0, .004)]
    if any(c is None or len(c) < 10 for c in cols):
        return None
    ys = cols[1][:, 0]
    lum = np.mean([np.interp(-ys, -c[:, 0], c[:, 2:5].mean(1)) for c in cols], 0)
    lum = np.convolve(np.r_[lum[:2], lum, lum[-2:]], np.ones(5) / 5, "valid")
    i = int(np.argmin(lum))
    return np.array([0, ys[i], cols[1][i, 1]])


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
        self.T_full = T
        self.P, self.T = compact(body.P, T)
        self.top = self.P[:, 1].max()
        self.cz = kh.cz
        if spec.get("build"):
            # (a build's head is its body's: its ears are found there, where a thicker neck can't hide them in the skull's measure)
            bb, _ = MF.prepare(spec["base"])
            if spec.get("prep"):
                import meshprep
                bb = bb.copy() if spec.get("horns") else bb
                meshprep.head_prep(bb, B.BODIES[spec["base"]])
            bh = HP.Head(bb.copy())
            bh.src, bh.female, bh.race = bb, spec["female"], spec["race"]
            test, root = bh.ears()
        else:
            test, root = kh.ears()
        self.ear_test, self.root = test, root
        self.nose = self.P[np.argmax(np.where(self.P[:, 1] > self.top - .2 * self.H, self.P[:, 2], -9))]
        if not self.dragon:
            self.marks = profile_marks(self.P, self.H, self.nose)
            self.chin = self.marks["chin"]
            # (the mouth as its texture paints it: most heads have flat lower faces, where the profile took the nose's underside for
            # the lips, and the beards' moustaches came down over the painted mouth)
            pm = painted_mouth(self)
            if pm is not None:
                self.marks["mouth"] = pm
                self.marks["lip"] = np.array([0, pm[1] + MOUTH_LIP * self.H, pm[2]])
                self.marks["sub"] = np.array([0, max(self.marks["sub"][1], pm[1] + 2 * MOUTH_LIP * self.H), self.marks["sub"][2]])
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


MOUTH_HALF = .016        # (parts of the height) the mouth's half width the beard is opened over, eased off over MOUTH_EASE beyond
MOUTH_EASE = .012
MOUTH_UP = .005          # the moustache's lower edge at least this far above the mouth's line, the beard below at least MOUTH_DOWN below it
MOUTH_DOWN = .006


def mouth_open(Q, T, o):
    """The beard opened over the mouth: in front of the mouth (its width, eased off toward the cheeks) what lies above the mouth's line
    squeezed up toward the nose's base until its lower edge is `MOUTH_UP` above the line, what lies below squeezed down toward the chin
    until it is `MOUTH_DOWN` below; the triangles across the line (a moustache grown into the chin's hair over the lips) left out. Returns
    (Q, T, facts)."""
    H, mk = o.H, o.marks
    m, top, bot = mk["mouth"][1], mk["sub"][1], mk["chin"][1] - .01 * H
    w = 1 - np.clip((np.abs(Q[:, 0]) - MOUTH_HALF * H) / (MOUTH_EASE * H), 0, 1)
    w = w * (Q[:, 2] > o.cz) * (o.azimuth(Q) < 75) * (Q[:, 1] < top) * (Q[:, 1] > bot)
    up, dn = Q[:, 1] >= m, Q[:, 1] < m
    a, b = MOUTH_UP * H * w, MOUTH_DOWN * H * w
    y = Q[:, 1]
    y_up = top - (top - y) * (top - m - a) / max(top - m, 1e-6)
    y_dn = bot + (y - bot) * (m - b - bot) / max(m - bot, 1e-6)
    Q = Q.copy()
    Q[:, 1] = np.where(up & (w > 0), y_up, np.where(dn & (w > 0), y_dn, y))
    across = (up[T].any(1) & dn[T].any(1)) & (w[T] > 0).any(1)
    return Q, T[~across], dict(mouth_cut=int(across.sum()))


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
    return cut_field(P, T, UV, J, W, f)


def cut_field(P, T, UV, J, W, f):
    """The piece cut where the field `f` (a value per point) is 0: triangles across the line split there (place and texture interpolated,
    the nearer end's weights), what is below 0 goes."""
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


def cut_level(P, T, UV, J, W, y):
    """A closed piece (the hood's cloth, both faces) cut level at height `y`, what is below going, and the cut closed: the loops the cut
    leaves (the cloth's outer and inner faces) joined by a flat hem facing down (each loop's region seen from below, holes inside it
    bridged to it, triangulated by ears), its points the rim's own (texture and weights), so the edge reads as the cloth's thickness."""
    P, T, UV, J, W = cut_field(P, T, UV, J, W, P[:, 1] - y)
    P, T, UV, J, W = compact_all(P, T, UV, J, W)
    tw = mb.weld(P, 1e-7)
    Tw = tw[T]
    E = np.r_[Tw[:, [0, 1]], Tw[:, [1, 2]], Tw[:, [2, 0]]]
    key = np.minimum(E[:, 0], E[:, 1]) * len(P) + np.maximum(E[:, 0], E[:, 1])
    u, cnt = np.unique(key, return_counts=True)
    once = set(u[cnt == 1].tolist())
    rim = [tuple(e) for e, k in zip(E, key) if k in once and abs(P[e[0], 1] - y) < 1e-6 and abs(P[e[1], 1] - y) < 1e-6]
    nxt = {}
    for a, b in rim:
        nxt.setdefault(a, []).append(b)
        nxt.setdefault(b, []).append(a)
    loops, seen = [], set()
    for s in list(nxt):
        if s in seen or len(nxt[s]) != 2:
            continue
        loop, prev, cur = [s], None, s
        seen.add(s)
        while True:
            nb = [v for v in nxt[cur] if v != prev]
            if not nb or len(nxt[cur]) != 2:
                loop = None
                break
            prev, cur = cur, nb[0]
            if cur == s:
                break
            if cur in seen:
                loop = None
                break
            seen.add(cur)
            loop.append(cur)
        if loop and len(loop) >= 3:
            loops.append(loop)
    xz = lambda lp: P[lp][:, [0, 2]]
    area = lambda q: .5 * float(np.sum(q[:, 0] * np.roll(q[:, 1], -1) - np.roll(q[:, 0], -1) * q[:, 1]))

    caps = []
    # (the cloth's outer and inner faces cut give a ring of two loops round the neck, which may cross where the faces touch: each loop
    # paired with the largest one round about the same middle, the two joined by a strip walked round by angle; a loop alone, the cloth
    # cut across where it is open, is a thin polygon of its own)
    order = sorted(range(len(loops)), key=lambda i: -abs(area(xz(loops[i]))))
    paired = set()
    for i in order:
        if i in paired:
            continue
        qi = xz(loops[i])
        ci, ri = qi.mean(0), np.sqrt(abs(area(qi)) / np.pi)
        mate = next((j for j in order if j != i and j not in paired and np.linalg.norm(xz(loops[j]).mean(0) - ci) < .5 * ri
                     and abs(area(xz(loops[j]))) > .3 * abs(area(qi))), None)
        if mate is None:
            lp = loops[i] if area(qi) > 0 else loops[i][::-1]
            caps += ear_clip(P[lp][:, [0, 2]], lp)
            paired.add(i)
            continue
        paired |= {i, mate}
        caps += strip(P, loops[i], loops[mate], ci)
    if not caps:
        return P, T, UV, J, W, 0
    # (the hem's own points: flat, facing down; the rim's texture and weights)
    used = sorted({v for t in caps for v in t})
    rep = {v: int(np.where(tw == v)[0][0]) for v in used}
    base = len(P)
    idx = {v: base + k for k, v in enumerate(used)}
    P = np.r_[P, P[[rep[v] for v in used]]]
    UV = np.r_[UV, UV[[rep[v] for v in used]]]
    J = np.r_[J, J[[rep[v] for v in used]]]
    W = np.r_[W, W[[rep[v] for v in used]]]
    C = np.array([[idx[a], idx[b], idx[c]] for a, b, c in caps], int)
    n = np.cross(P[C[:, 1]] - P[C[:, 0]], P[C[:, 2]] - P[C[:, 0]])
    C = np.where((n[:, 1] > 0)[:, None], C[:, [0, 2, 1]], C)
    return P, np.r_[T, C], UV, J, W, len(C)


def strip(P, A, B, c):
    """Two loops round middle `c` (x, z) joined by triangles, walked round by angle (both counter-clockwise from the same angle)."""
    def ang(lp):
        q = P[lp][:, [0, 2]] - c
        t = np.arctan2(q[:, 1], q[:, 0])
        if np.sum(np.diff(np.unwrap(t))) < 0:
            lp, t = lp[::-1], t[::-1]
        k = int(np.argmin(np.mod(t - t0, 2 * np.pi)))
        lp, t = lp[k:] + lp[:k], np.r_[t[k:], t[:k]]
        return lp, np.mod(t - t0, 2 * np.pi)
    t0 = 0.0
    A, ta = ang(list(A))
    B, tb = ang(list(B))
    ta, tb = np.r_[ta, 2 * np.pi], np.r_[tb, 2 * np.pi]
    A, B = A + A[:1], B + B[:1]
    out, i, j = [], 0, 0
    while i < len(A) - 1 or j < len(B) - 1:
        if j >= len(B) - 1 or (i < len(A) - 1 and ta[i + 1] <= tb[j + 1]):
            out.append((A[i], A[i + 1], B[j]))
            i += 1
        else:
            out.append((A[i], B[j + 1], B[j]))
            j += 1
    return out


def ear_clip(q, ids):
    """Polygon `q` (2D, counter-clockwise; a hole joined in by a bridge) as triangles of `ids`, by ear clipping (a fan from its first
    point where no ear is left: a sliver of the cloth's thickness)."""
    idx = list(range(len(q)))
    out = []
    k = 0
    miss = 0
    while len(idx) > 3 and miss < len(idx):
        n = len(idx)
        k %= n
        a, b, c = idx[k - 1], idx[k], idx[(k + 1) % n]
        A, B, C = q[a], q[b], q[c]
        cr = (B[0] - A[0]) * (C[1] - A[1]) - (B[1] - A[1]) * (C[0] - A[0])
        ok = cr > 1e-14
        if ok:
            R = q[[p for p in idx if p not in (a, b, c)]]
            if len(R):
                s1 = (B[0] - A[0]) * (R[:, 1] - A[1]) - (B[1] - A[1]) * (R[:, 0] - A[0])
                s2 = (C[0] - B[0]) * (R[:, 1] - B[1]) - (C[1] - B[1]) * (R[:, 0] - B[0])
                s3 = (A[0] - C[0]) * (R[:, 1] - C[1]) - (A[1] - C[1]) * (R[:, 0] - C[0])
                ok = not ((s1 > 1e-14) & (s2 > 1e-14) & (s3 > 1e-14)).any()
        if ok:
            out.append((ids[a], ids[b], ids[c]))
            del idx[k]
            miss = 0
        else:
            k += 1
            miss += 1
    if len(idx) >= 3:
        out += [(ids[idx[0]], ids[idx[j]], ids[idx[j + 1]]) for j in range(1, len(idx) - 1)]
    return out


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
BEARD_END = "Spine01"     # a halfling's beards end above this joint
THROAT = .016             # a beard off the throat
EAR_DROP = .073           # a human's ears below the crown (a dragonborn's head has none: its cranium is measured there)
HORN_SKIN = .006          # the head's surface this near a horn's points is the horn's
HORN_ROOT = .012          # a horn's root: its points this near the head's surface (the hair is cut round them)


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


# ---------------------------------------------------------------- the helmet: steel, fitted rigidly

HELMET_GAP = .006         # the helmet's inside over the skull (parts of `Ours.H`)
EAR_ROOM = .003           # over the ears it covers
BEARD_GAP = .002          # over the beards fitted to this head (their cheeks)
TUSK_GAP = .004           # over a half-orc's tusks
HELMET_AXES = (.95, 1.05)  # its width and its depth each scaled within these of its height's scale: a helmet made for this head
HELMET_RISE = (-.01, .04)  # how much higher or lower than the registration it may sit (parts of `Ours.H`)
HELMET_BACK = (-.02, .01)  # and how much further back or forward
MOVE_COST = 1.0           # a move of the helmet off the registration's place weighs as much as this times its share of `H` in size
EARS_COVERED = 1.04       # the ears go under the helmet when that makes it at most this much larger; else they come through holes
HOLE_ROOM = .003          # a hole's edge beyond what comes through it (horns, pointed ears)
RIM_TUBE = .0032          # the raised rim round a hole: its tube's radius
NASAL_GAP = .004          # the nasal over the nose
NASAL_TURN = 25           # the most the nasal is turned out about its root (degrees); what it still can't clear is cut off
DRAGON_CROWN = .85       # the share of a dragonborn's crown its cap covers (its long skull goes on behind it)
DRAGON_GUARD = .02        # and its neck guard: the helmet below the band this far behind a human's head's middle
CAP_UP = .012             # a dragonborn's cap: the helmet above the brow, this far over a human's ears' height
STEEL = 130               # the helmet's median steel in its texture (0..255): at the plate texture's 100 it read a quarter darker
                          # than the plate in the game's light (the plate has no baked occlusion of its own); one suit


def similarity(X, Y):
    """The similarity (s, R, t) that moves the points X best onto Y (Umeyama): Y ~ s R X + t."""
    mx, my = X.mean(0), Y.mean(0)
    Xc, Yc = X - mx, Y - my
    U, S, Vt = np.linalg.svd(Yc.T @ Xc / len(X))
    D = np.eye(3)
    D[2, 2] = np.sign(np.linalg.det(U @ Vt))
    R = U @ D @ Vt
    s = (S * np.diag(D)).sum() / (Xc ** 2).sum(1).mean()
    return s, R, my - s * R @ mx


def register(m, o, rounds=30):
    """The mannequin's head placed on head `o` by a similarity only (turned, moved, scaled alike every way): `Fit`'s from the marks, then
    ICP on what carries a helmet, the cranium and the brow above the nose's base, without the ears. (s, R, t, median distance)."""
    f = Fit(m, o)
    src = m.S[f.keep_m]
    src = src[thin(len(src), 5000)]
    src = src[src[:, 1] > m.nose[1] - .01 * m.H]
    tgt = o.S[f.keep_o]
    tgt = tgt[tgt[:, 1] > o.nose[1] - .01 * o.H]
    s, R, t = f.s0, np.eye(3), f.b - f.s0 * f.c
    for _ in range(rounds):
        k, d = nearest((src @ R.T) * s + t, tgt)
        ok = d < np.median(d) * 2.5 + 1e-4
        s, R, t = similarity(src[ok], tgt[k[ok]])
    _, d = nearest((src @ R.T) * s + t, tgt)
    return s, R, t, float(np.median(d))


GRID = (72, 40)           # directions round a head's middle: azimuth, elevation


def radial(X, c):
    """Points `X` seen from `c`: (distance, azimuth bin, elevation bin) on `GRID`."""
    d = X - c
    r = np.linalg.norm(d, axis=1)
    az = np.arctan2(d[:, 0], d[:, 2])
    el = np.arcsin(np.clip(d[:, 1] / np.maximum(r, 1e-9), -1, 1))
    ia = ((az + np.pi) / (2 * np.pi) * GRID[0]).astype(int) % GRID[0]
    ie = np.clip(((el + np.pi / 2) / np.pi * GRID[1]).astype(int), 0, GRID[1] - 1)
    return r, ia, ie


def shell(Q, T, c):
    """The helmet's inside and outside seen from `c`: its nearest and furthest radius in each direction it covers (inf, -inf elsewhere)."""
    S, _ = samples(Q, T, 2)
    r, ia, ie = radial(np.r_[S, Q], c)
    lo, hi = np.full(GRID, np.inf), np.full(GRID, -np.inf)
    np.minimum.at(lo, (ia, ie), r)
    np.maximum.at(hi, (ia, ie), r)
    return lo, hi


def pitched(Q, c, deg):
    """`Q` turned `deg` degrees about the x axis through `c` (positive: its front down)."""
    a = np.radians(deg)
    d = Q - c
    return c + np.c_[d[:, 0], d[:, 1] * np.cos(a) - d[:, 2] * np.sin(a), d[:, 2] * np.cos(a) + d[:, 1] * np.sin(a)]


def helmet_room(Q, T, c, pts, gaps, crown, H, axes=HELMET_AXES, rise=HELMET_RISE, back=HELMET_BACK, pitches=(0,), cover=.98):
    """The helmet that clears what is under it: `Q` turned forward by one of `pitches`, scaled about `c` (its height by s, its width by
    s x, its depth by s z, x and z within `axes`), raised within `rise` and moved back within `back`, so that 99.5 % of the points `pts`
    it covers clear its inside by `gaps` (each point's) and it still covers `cover` of the head's `crown` (raised off the head, it
    would cover less to clear). Of those the smallest, a move costing as much as `MOVE_COST` times its share of `H` in size (a helmet
    sits where the registration put it unless it must not). Nothing is bent: the shape stays the helmet's. (points, facts)."""
    k = thin(len(pts), 8000)
    pts, gaps = pts[k], gaps[k]
    crown = crown[thin(len(crown), 3000)]
    best = None
    for deg in pitches:
        Qp = pitched(Q, c, deg)
        lo, _ = shell(Qp, T, c)

        def clear(s, ax, az, dy, dz):
            sc = np.array([s * ax, s, s * az])
            r, ia, ie = radial((pts - c - [0, dy, dz]) / sc + c, c)
            lim = lo[ia, ie]
            cov = np.isfinite(lim)
            if cov.any() and np.percentile((r + gaps / s - lim)[cov], 99.5) > 0:
                return False
            r, ia, ie = radial((crown - c - [0, dy, dz]) / sc + c, c)
            return (np.isfinite(lo[ia, ie]) & (r < lo[ia, ie])).mean() >= cover
        for dy in np.arange(rise[0], rise[1] + 1e-9, .01) * H:
            for dz in np.arange(back[0], back[1] + 1e-9, .01) * H:
                for ax in np.linspace(*axes, 5):
                    for az in np.linspace(*axes, 5):
                        a, b = .7, 1.8
                        if not clear(b, ax, az, dy, dz):
                            continue
                        for _ in range(10):
                            mid = (a + b) / 2
                            a, b = (a, mid) if clear(mid, ax, az, dy, dz) else (mid, b)
                        cost = b * (ax * az) ** (1 / 3) + MOVE_COST * (abs(dy) + abs(dz) + abs(np.radians(deg)) * .05) / H * H
                        if best is None or cost < best[0]:
                            best = (cost, b, ax, az, dy, dz, deg)
    if best is None:
        return Q, dict(scale=None)
    _, s, ax, az, dy, dz, deg = best
    sc = np.array([s * ax, s, s * az])
    return c + (pitched(Q, c, deg) - c) * sc + [0, dy, dz], dict(scale=round(float(s), 3), width=round(float(ax), 3), depth=round(float(az), 3),
                                                                   rise=round(float(dy / H), 4), back=round(float(dz / H), 4), pitch=deg)


def nose_of(o):
    """The head's sample points that are the nose and the bridge above it: the nasal's to clear, not the helmet's as a whole."""
    return (np.abs(o.S[:, 0]) < .03 * o.H) & (o.S[:, 2] > o.nose[2] - .045 * o.H) & (o.S[:, 1] < o.nose[1] + .05 * o.H)


def nasal_clear(Q, T, UV, J, W, o):
    """The nasal (the bar down the middle in front of the face) turned out about its root until it clears the nose by `NASAL_GAP`, at most
    `NASAL_TURN` degrees, and cut off where it still doesn't: (Q, T, UV, J, W, facts). The bar turns as a whole; only its root bends."""
    H = o.H
    bar = (np.abs(Q[:, 0]) < .022 * H) & (Q[:, 2] > o.cz + .05 * H) & (Q[:, 1] < o.nose[1] + .045 * H) & (Q[:, 1] > o.nose[1] - .06 * H)
    if bar.sum() < 6:
        return Q, T, UV, J, W, dict(nasal_turn=None)
    yh = Q[bar, 1].max()
    zh = np.median(Q[bar & (Q[:, 1] > yh - .006 * H), 2])
    nose = o.S[nose_of(o)]
    w = np.clip((yh - Q[:, 1]) / (.008 * H), 0, 1) * bar

    def turned(deg):
        a = np.radians(deg) * w
        dy, dz = Q[:, 1] - yh, Q[:, 2] - zh
        out = Q.copy()
        out[:, 1] = yh + dy * np.cos(a) + dz * np.sin(a)
        out[:, 2] = zh + dz * np.cos(a) - dy * np.sin(a)
        return out

    def short(X):
        """Per bar point: how far it is short of clearing the nose behind it (> 0: too near)."""
        need = np.full(len(X), -np.inf)
        for i in np.where(bar)[0]:
            near = (np.abs(nose[:, 0] - X[i, 0]) < .012 * H) & (np.abs(nose[:, 1] - X[i, 1]) < .006 * H)
            if near.any():
                need[i] = nose[near, 2].max() + NASAL_GAP * H - X[i, 2]
        return need
    deg = 0
    while deg < NASAL_TURN and short(turned(deg)).max() > 0:
        deg += 1
    Q = turned(deg)
    need = short(Q)
    cut = None
    if need.max() > 0:
        # (the bar below the highest point that still can't clear goes)
        cut = Q[need > 0, 1].max() + .004 * H
        f = np.where(bar & (w > 0), Q[:, 1] - cut, 1.0)
        Q, T, UV, J, W = cut_field(Q, T, UV, J, W, f)
    return Q, T, UV, J, W, dict(nasal_turn=deg, nasal_cut=None if cut is None else round(float((yh - cut) / H), 4))


def centreline(pts, base, n=16):
    """A thing's middle line from its root (its points nearest `base`, the head's surface) to its tip: (the slices' middles, their radii)."""
    _, d = nearest(pts, base)
    root = pts[d <= np.percentile(d, 10)].mean(0)
    t = np.linalg.norm(pts - root, axis=1)
    ed = np.linspace(0, t.max() + 1e-9, n + 1)
    C, R = [], []
    for i in range(n):
        m = (t >= ed[i]) & (t < ed[i + 1])
        if m.sum() >= 3:
            C.append(pts[m].mean(0))
            R.append(np.percentile(np.linalg.norm(pts[m] - C[-1], axis=1), 90))
    return np.array(C), np.array(R)


def crossing(Q, T, c, pts, base):
    """Where a thing (a horn, a pointed ear: `pts`, rooted on `base`) comes out of the helmet: the stretch of its middle line within the steel
    round where it crosses the steel's middle (a horn sweeping back close over the head runs in it a while), and its thickness there.
    (stretch, radius) or None (it never comes out)."""
    lo, hi = shell(Q, T, c)
    C, R = centreline(pts, base)
    if len(C) < 2:
        return None
    r, ia, ie = radial(C, c)
    cov = np.isfinite(lo[ia, ie])
    side = np.where(cov, r - (lo[ia, ie] + hi[ia, ie]) / 2, np.nan)
    half = np.where(cov, (hi[ia, ie] - lo[ia, ie]) / 2, 0)
    for i in range(len(C) - 1):
        if cov[i] and cov[i + 1] and side[i] <= 0 < side[i + 1]:
            f = -side[i] / (side[i + 1] - side[i])
            X = C[i] + f * (C[i + 1] - C[i])
            rr = R[i] + f * (R[i + 1] - R[i])
            # (the stretch: from the crossing back and on while the line is within the steel's thickness and its own radius of it)
            j0 = i
            while j0 > 0 and cov[j0 - 1] and abs(side[j0 - 1]) < half[j0 - 1] + R[j0 - 1]:
                j0 -= 1
            j1 = i + 1
            while j1 < len(C) - 1 and cov[j1 + 1] and abs(side[j1 + 1]) < half[j1 + 1] + R[j1 + 1]:
                j1 += 1
            line = np.r_[C[j0:i + 1], X[None], C[i + 1:j1 + 1]]
            return line, rr
    return None


def to_line(X, L):
    """Each point's distance to the polyline `L`."""
    if len(L) == 1:
        return np.linalg.norm(X - L[0], axis=1)
    d = np.full(len(X), np.inf)
    for a, b in zip(L[:-1], L[1:]):
        ab = b - a
        t = np.clip(((X - a) @ ab) / max(ab @ ab, 1e-12), 0, 1)
        d = np.minimum(d, np.linalg.norm(X - (a + t[:, None] * ab), axis=1))
    return d


def rim_loops(Q, T, near):
    """The open edges' loops among the points `near` (a hole's edge): lists of point indices in order (texture seams welded)."""
    tw = mb.weld(Q, 1e-6)
    Tw = tw[T]
    e = np.sort(np.r_[Tw[:, [0, 1]], Tw[:, [1, 2]], Tw[:, [2, 0]]], 1)
    u, n = np.unique(e, axis=0, return_counts=True)
    adj = {}
    for a, b in u[n == 1]:
        if near[a] and near[b]:
            adj.setdefault(a, []).append(b)
            adj.setdefault(b, []).append(a)
    loops, seen = [], set()
    for s0 in adj:
        if s0 in seen:
            continue
        loop, prev, cur = [s0], None, s0
        seen.add(s0)
        while True:
            nxt = [v for v in adj[cur] if v != prev and v not in seen]
            if not nxt:
                break
            prev, cur = cur, nxt[0]
            loop.append(cur)
            seen.add(cur)
        if len(loop) >= 6:
            loops.append(loop)
    return loops


def rim(Q, loop, c, r, m=6):
    """A tube of radius `r` along a closed loop of points `Q[loop]`, standing a little out from the steel: (points, normals, triangles)."""
    L = Q[loop]
    n = len(L)
    P, N = [], []
    for i in range(n):
        tng = mb.unit(L[(i + 1) % n] - L[i - 1])
        out = mb.unit(L[i] - c)
        out = mb.unit(out - tng * (out @ tng))
        side = np.cross(tng, out)
        for j in range(m):
            a = 2 * np.pi * j / m
            d = np.cos(a) * out + np.sin(a) * side
            P.append(L[i] + out * r * .5 + d * r)
            N.append(d)
    Tt = []
    for i in range(n):
        for j in range(m):
            a, b, c_, d = i * m + j, ((i + 1) % n) * m + j, ((i + 1) % n) * m + (j + 1) % m, i * m + (j + 1) % m
            Tt += [[a, b, c_], [a, c_, d]]
    Tt = np.array(Tt)
    # (wound to face out of the tube)
    A, B_, C_ = np.array(P)[Tt[:, 0]], np.array(P)[Tt[:, 1]], np.array(P)[Tt[:, 2]]
    if (np.cross(B_ - A, C_ - A) * np.array(N)[Tt[:, 0]]).sum() < 0:
        Tt = Tt[:, ::-1]
    return np.array(P), np.array(N), Tt


def holes(Q, T, UV, J, W, c, things, H):
    """Clean holes where `things` ((points, the surface they grow from): a horn, a pointed ear) come out of the steel (`crossing`): cut
    round the stretch of the thing in the steel by its thickness (round where it comes straight out, oval where it leaves at a slant),
    each edged with a raised rim (a tube `RIM_TUBE` thick along the cut, in the steel's colour there). What of a thing is under the steel
    before it stays hidden. (Q, T, UV, J, W, rims: [(points, normals, triangles, uv)], the holes' widths)."""
    rims, facts = [], []
    for pts, base in things:
        x = crossing(Q, T, c, pts, base)
        if x is None:
            facts.append(None)
            continue
        line, rr = x
        radius = rr + HOLE_ROOM * H
        Q, T, UV, J, W = cut_field(Q, T, UV, J, W, to_line(Q, line) - radius)
        near = to_line(Q, line) < radius * 1.02
        for loop in rim_loops(Q, T, near):
            P_, N_, T_ = rim(Q, loop, c, RIM_TUBE * H)
            kk, _ = nearest(P_, Q)
            rims.append((P_, N_, T_, UV[kk]))
        facts.append(round(float(2 * radius / H), 4))
    return Q, T, UV, J, W, rims, facts


def beard_points(o, out):
    """The beards fitted to head `o` (their files in `out`, else the starter library's; a build's own, else its body's): what the helmet's
    cheek plates and the hood go over."""
    pts = []
    for st in ("short", "long"):
        if source_for(o.bid, "beard", st) is None or not B.grows_beards(o.bid):
            continue
        # (a build wears its body's beards where it has none of its own: `bodies.BUILD_HEAD`)
        ids = [o.bid] + ([o.spec["base"]] if o.spec.get("build") else [])
        path = None
        for b in ids:
            rel = f"models/{piece_name(b, 'beard', st)}.glb"
            path = f"{out}/{rel}" if out and os.path.exists(f"{out}/{rel}") else None
            if path is None:
                try:
                    path = source_of(rel)
                except SystemExit:
                    continue
            break
        if path is None:
            continue
        g = mb.Glb(path)
        pts += [g.acc(pr["attributes"]["POSITION"]) for m in g.j["meshes"] for pr in m["primitives"]]
    return np.vstack(pts) if pts else np.zeros((0, 3))


def dragon_measure():
    """A dragonborn helmet's measure (`Ours.H`) per unit of cranium width: the dragonborn man's."""
    if not hasattr(dragon_measure, "k"):
        m = Ours("dragonborn_m")
        dragon_measure.k = m.H / cranium_of(m)[0]
    return dragon_measure.k


def dragon_brow(work, name):
    """How far below the crown the dragonborn man's helmet comes down in front, in cranium widths."""
    if not hasattr(dragon_brow, "d"):
        m = Ours("dragonborn_m")
        Q = fit_helmet(m, work, name)[0]
        dragon_brow.d = (m.top - Q[Q[:, 2] > m.cz, 1].min()) / cranium_of(m)[0]
    return dragon_brow.d


def fit_helmet(o, work, name, out=None):
    """The helmet on head `o`, as steel is: placed, turned and scaled (each axis within a few percent) to clear the skull, the ears it
    covers and the beards; never bent. The nasal turned out about its root to clear the nose; horns, and pointed ears it would have to
    grow too much to cover, come through round holes with a raised rim; a dragonborn wears its dome and brow band as a cap.
    (P, N, T, UV, J, W, bones, chains, facts)."""
    # (a dragonborn's helmet is placed by its cranium's width, the man's measure for his head's size: the woman's longer neck made her
    # head measure larger and her helmet came down over her eyes)
    H = o.H if not o.dragon else cranium_of(o)[0] * dragon_measure()
    m = Manq(work, name)
    low = np.load(f"{work}/src/{name}/b_low.npz")
    P, T, UV = low["P"] - m.shift, low["T"], low["UV"]
    on = o if not o.dragon else human()
    s, R, t, err = register(m, on)
    Q = (P @ R.T) * s + t
    facts = dict(error=round(float(err / on.H * on.spec["stand"]), 4), registered=round(float(s), 4))
    J0 = np.zeros((len(Q), 4), int)
    W0 = np.zeros((len(Q), 4))
    if o.dragon:
        # (an open helm: the dome, the brow band and the neck guard behind the ears; the cheek plates and the nasal would close round
        # the snout)
        hm = on
        back = hm.cz - DRAGON_GUARD * hm.H
        Q, T, UV, _, _ = cut_field(Q, T, UV, J0, W0, np.maximum(Q[:, 1] - (hm.top - (EAR_DROP - CAP_UP) * hm.H), back - Q[:, 2]))
        Q, T, UV = compact(Q, T, UV)
        Q = to_cranium(Q, hm, o)
    c = np.array([0, o.top - EAR_DROP * H, o.cz])
    ear = o.S_ear
    keep = ~nose_of(o) if not o.dragon else np.ones(len(o.S), bool)
    pts = [o.S[keep & ~ear]]
    gaps = [np.full(len(pts[0]), HELMET_GAP * H)]
    beard = beard_points(o, out)
    if len(beard):
        pts.append(beard)
        gaps.append(np.full(len(beard), BEARD_GAP * H))
    if o.tusks is not None and len(o.tusks):
        pts.append(o.tusks)
        gaps.append(np.full(len(o.tusks), TUSK_GAP * H))
    Pn, Gn = np.vstack(pts), np.concatenate(gaps)
    # (the crown: the head above the ears' height, which a helmet covers; a dragonborn's cap may sit tilted on its sloping skull)
    crown = o.S[(o.S[:, 1] > c[1] + .02 * H) & ~ear & keep]
    pitches, cover = ((-12, -6, 0, 6, 12), DRAGON_CROWN) if o.dragon else ((0,), .98)
    Qn, fn = helmet_room(Q, T, c, Pn, Gn, crown, H, pitches=pitches, cover=cover)
    covered = False
    if ear.any():
        Qe, fe = helmet_room(Q, T, c, np.r_[Pn, o.S[ear]], np.r_[Gn, np.full(ear.sum(), EAR_ROOM * H)], crown, H, pitches=pitches, cover=cover)
        size = lambda f: f["scale"] * (f["width"] * f["depth"]) ** (1 / 3)
        if fe["scale"] is not None and fn["scale"] is not None and size(fe) <= EARS_COVERED * size(fn):
            Qn, fn, covered = Qe, fe, True
    Q = Qn
    if o.dragon:
        # (its brow band no lower over the eyes than on the dragonborn man, in cranium widths below the crown: on the woman's head the
        # cap that cleared her skull came down over her eyes)
        wc = cranium_of(o)[0]
        drop = (o.top - Q[Q[:, 2] > o.cz, 1].min()) / wc
        if o.bid != "dragonborn_m":
            dm = dragon_brow(work, name)
            if drop > dm:
                Q = Q + np.array([0, (drop - dm) * wc, 0])
                facts["raised"] = round(float((drop - dm) * wc / H), 4)
    J = np.zeros((len(Q), 4), int)
    W = np.zeros((len(Q), 4))
    if not o.dragon:
        Q, T, UV, J, W, nf = nasal_clear(Q, T, UV, J, W, o)
        facts.update(nf)
    things = []
    if o.horns is not None and len(o.horns):
        things += [(o.horns[np.sign(o.horns[:, 0]) == sd], o.S) for sd in (1, -1)]
    if ear.any() and not covered:
        things += [(o.S[ear & (np.sign(o.S[:, 0]) == sd)], o.S[~ear]) for sd in (1, -1)]
    Q, T, UV, J, W, rims, hf = holes(Q, T, UV, J, W, c, [x for x in things if len(x[0]) > 10], H)
    facts["holes"] = hf
    Q, T, UV = compact(Q, T, UV)
    tw = mb.weld(Q, 1e-6)
    N = mb.vertex_normals(Q, tw[T])[tw]
    for Pr, Nr, Tr, UVr in rims:
        T = np.r_[T, Tr + len(Q)]
        Q, N, UV = np.r_[Q, Pr], np.r_[N, Nr], np.r_[UV, UVr]
    J, W = __import__("garments").top4(head_rows(o.body, len(o.body.jnames), len(Q)))
    facts.update(triangles=int(len(T)))
    return Q, N, T, UV, J, W, [], [], facts


# ---------------------------------------------------------------- the hood: the Meshy hood placed on the head and the shoulders

HOOD_GAP = .003           # the hood's inside over the skull and the ears (parts of `Ours.H`): no room for hair (the hood hides it)
HOOD_BEARD = .004         # and over the beards' cheeks; the cape's front this far behind a beard's back
HOOD_THICK = .03          # the hood's cloth is thinner than this (parts of `Ours.H`): its two faces move together
HOOD_AXES = .06           # each axis of a placement scaled within this share of its mean scale (the piece keeps its shape)
HOOD_TILT = 18            # the hood turned back about the ears (degrees): the game looks down on it, and its brow hid the eyes
HOOD_BLEND = .5           # the head's placement eased into the shoulders' from this far up from the jaw toward the ears (a short neck tore between them)
HOOD_DEPTH = .7           # the cowl's front, from the head's middle, drawn back to this share of its depth
HOOD_WIDE = 1.06          # and its width
HOOD_RISE = .015          # and raised by this much (parts of `Ours.H`)
CAPE_GAP = .005           # the cape over what it lies on: the shoulders, the widest outfit and (`CAPE_UNDER` off) the cloak (parts of the height)
CAPE_EASE = .5            # the cape's push eased in from the jaw over this share of the way down to the neck's foot (the collar came through below)
CAPE_UNDER = True         # the cape under the cloak (inside its collar), not over it: over, it stood off the shoulders as far as the cloak does (3 to 8 cm) when worn alone
CAPE_ON = ("clothes",)    # what the bust's shoulders are registered on: the cape lies on the clothes as it lay on the bust
CAPE_CLEARS = ("clothes", "leather_armor")  # and what the cape is pushed out of (the plate's gorget and pauldrons may show through)
# Per race, where the hood's fit differs (dwarves: a short, thick neck under broad plate): `blend` instead of HOOD_BLEND (the head's
# placement eased into the shoulders' from higher up: the cowl's back folded into the cape at a short nape and showed a dark crease),
# `plate` (parts of the height) how far the cape is also pushed out of the plate (`FITTED`: its gorget and pauldrons came through it; at
# most this much, so the cape worn without the plate stands off the clothes no further), `under_gap` instead of CAPE_GAP under the cloak
# (drawn in deeper under its inside: the cape's folds showed through the cloak's back).
HOOD_RACE = {"dwarf": dict(blend=.8, plate=.04, under_gap=.012)}
HOOD_END = .01            # where the hood ends: this far above the neck joint (parts of the height), cut level and hemmed (`cut_level`;
                          # lower, the stubs of the half-orc's cape ties showed at the hem)
TUCK_FROM = .8            # its cowl drawn in round the neck from this share of the way up from there to the jaw (`tuck`)
TUCK_GAP = .006           # onto what is worn at the neck with this much room (parts of the height): the widest of the clothes, leather and plate
PUSH_TO = 1.3             # and pushed out of what is worn up to this share of that way (the shoulders of leather and plate rise beside the jaw)
PUSH_MOST = 3             # by at most this many gaps
TUCK_BINS = (72, 12)      # the tuck's directions round the neck and heights


def tuck(Q, worn, c0, y_end, y_top, y_push, gap):
    """The hood's lower cowl drawn in toward the neck's axis (through `c0`), between `y_top` (not at all) and `y_end` (fully): each
    direction and height's innermost hood point onto the outermost of `worn` there plus `gap`; below `y_push` pushed out where what is
    worn stands out further (by at most `PUSH_MOST` gaps); every point of it moved as far (the cloth's two faces together), smoothed.
    (Q, the largest move)"""
    yl = y_end - .2 * (y_top - y_end)
    y_hi = max(y_top, y_push)
    nb_a, nb_h = TUCK_BINS

    def bins(X):
        a = ((np.arctan2(X[:, 0] - c0[0], X[:, 2] - c0[2]) + np.pi) / (2 * np.pi) * nb_a).astype(int) % nb_a
        h = np.clip(((X[:, 1] - yl) / max(y_hi - yl, 1e-9) * nb_h).astype(int), 0, nb_h - 1)
        return a, h
    rad = lambda X: np.hypot(X[:, 0] - c0[0], X[:, 2] - c0[2])
    Wd = worn[(worn[:, 1] > yl) & (worn[:, 1] < y_hi)]
    R = np.zeros((nb_a, nb_h))
    a, h = bins(Wd)
    np.maximum.at(R, (a, h), rad(Wd))
    R = np.maximum(R, np.roll(R, 1, 0))
    R = np.maximum(R, np.roll(R, -1, 0))
    R = np.maximum(R, np.pad(R, ((0, 0), (1, 0)), mode="edge")[:, :-1])
    R = np.maximum(R, np.pad(R, ((0, 0), (0, 1)), mode="edge")[:, 1:])
    sel = (Q[:, 1] < y_hi) & (Q[:, 1] > yl)
    a, h = bins(Q[sel])
    inner = np.full((nb_a, nb_h), np.inf)
    np.minimum.at(inner, (a, h), rad(Q[sel]))
    pull = np.where(np.isfinite(inner) & (R > 0), np.clip(inner - (R + gap), -PUSH_MOST * gap, None), 0)
    for _ in range(3):
        P_ = np.pad(pull, ((0, 0), (1, 1)), mode="edge")
        pull = (2 * pull + np.roll(pull, 1, 0) + np.roll(pull, -1, 0) + P_[:, :-2] + P_[:, 2:]) / 6
    ease = np.clip((y_top - Q[:, 1]) / max(y_top - y_end, 1e-9), 0, 1)
    ease = ease * ease * (3 - 2 * ease)
    aq, hq = bins(Q)
    pq = pull[aq, hq]
    # (drawn in eased up from the hem; pushed out, where what is worn stands out under it, as far at every height)
    mv = np.where(pq > 0, pq * ease * (Q[:, 1] < y_top), pq * (Q[:, 1] < y_push))
    d = np.c_[Q[:, 0] - c0[0], np.zeros(len(Q)), Q[:, 2] - c0[2]]
    d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
    return Q - d * mv[:, None], float(np.abs(mv).max()) if len(mv) else 0.0
SMOOTH_PUSH = 8           # smoothing rounds of the cape's push over the directions
STAGES = None             # (a dict: `fit_hood` keeps its stages there, for pictures while tuning)
RAD = (96, 48)            # directions round the shoulders' middle the cape's push is binned by: azimuth, elevation


def depth_map(X, c, near=True):
    """Points `X` seen from `c` on `RAD`: each direction's nearest (or furthest) radius, gaps filled from their neighbours and smoothed."""
    d = X - c
    r = np.linalg.norm(d, axis=1)
    az = np.arctan2(d[:, 0], d[:, 2])
    el = np.arcsin(np.clip(d[:, 1] / np.maximum(r, 1e-9), -1, 1))
    ia = ((az + np.pi) / (2 * np.pi) * RAD[0]).astype(int) % RAD[0]
    ie = np.clip(((el + np.pi / 2) / np.pi * RAD[1]).astype(int), 0, RAD[1] - 1)
    D = np.full(RAD, np.inf if near else -np.inf)
    (np.minimum if near else np.maximum).at(D, (ia, ie), r)
    D[~np.isfinite(D)] = np.nan
    for _ in range(40):
        if not np.isnan(D).any():
            break
        P_ = np.pad(D, ((0, 0), (1, 1)), mode="edge")
        nb = np.stack([np.roll(D, 1, 0), np.roll(D, -1, 0), P_[:, :-2], P_[:, 2:]])
        fill = np.nanmean(nb, 0)
        D = np.where(np.isnan(D), fill, D)
    D = np.nan_to_num(D, nan=0.0)
    if not near:
        # (the furthest: grown by a cell first, so smoothing doesn't shave the bumps a cape must clear)
        P_ = np.pad(D, ((0, 0), (1, 1)), mode="edge")
        D = np.max(np.stack([D, np.roll(D, 1, 0), np.roll(D, -1, 0), P_[:, :-2], P_[:, 2:]]), 0)
    for _ in range(2):
        P_ = np.pad(D, ((0, 0), (1, 1)), mode="edge")
        D = (2 * D + np.roll(D, 1, 0) + np.roll(D, -1, 0) + P_[:, :-2] + P_[:, 2:]) / 6
    return D


def depth_at(D, X, c):
    """`depth_map`'s radius in the direction of each point of `X` from `c` (bilinear), and the points' own radii."""
    d = X - c
    r = np.linalg.norm(d, axis=1)
    fa = (np.arctan2(d[:, 0], d[:, 2]) + np.pi) / (2 * np.pi) * RAD[0] - .5
    fe = np.clip((np.arcsin(np.clip(d[:, 1] / np.maximum(r, 1e-9), -1, 1)) + np.pi / 2) / np.pi * RAD[1] - .5, 0, RAD[1] - 1.001)
    a0, e0 = np.floor(fa).astype(int), np.floor(fe).astype(int)
    ta, te = fa - a0, fe - e0
    a0m, a1m = a0 % RAD[0], (a0 + 1) % RAD[0]
    v = (D[a0m, e0] * (1 - ta) * (1 - te) + D[a1m, e0] * ta * (1 - te) + D[a0m, e0 + 1] * (1 - ta) * te + D[a1m, e0 + 1] * ta * te)
    return v, r


def bin_max(X, v, c):
    """The largest of values `v` of points `X` in each direction from `c` (`RAD`), grown by a cell and smoothed: a push every point
    in a direction shares (the cloth's two faces move together)."""
    d = X - c
    r = np.linalg.norm(d, axis=1)
    ia = ((np.arctan2(d[:, 0], d[:, 2]) + np.pi) / (2 * np.pi) * RAD[0]).astype(int) % RAD[0]
    ie = np.clip(((np.arcsin(np.clip(d[:, 1] / np.maximum(r, 1e-9), -1, 1)) + np.pi / 2) / np.pi * RAD[1]).astype(int), 0, RAD[1] - 1)
    G_ = np.zeros(RAD)
    np.maximum.at(G_, (ia, ie), v)
    for _ in range(2):
        P_ = np.pad(G_, ((0, 0), (1, 1)), mode="edge")
        G_ = np.max(np.stack([G_, np.roll(G_, 1, 0), np.roll(G_, -1, 0), P_[:, :-2], P_[:, 2:]]), 0)
    for _ in range(SMOOTH_PUSH):
        P_ = np.pad(G_, ((0, 0), (1, 1)), mode="edge")
        G_ = (2 * G_ + np.roll(G_, 1, 0) + np.roll(G_, -1, 0) + P_[:, :-2] + P_[:, 2:]) / 6
    return depth_at(G_, X, c)[0]


def near_rigid(A, axes=HOOD_AXES):
    """Affine `A` as a turn and a scale along each of its axes, each within `axes` of their mean: the piece keeps its shape."""
    U, _, Vt = np.linalg.svd(A)
    R = U @ Vt
    if np.linalg.det(R) < 0:
        U[:, -1] *= -1
        R = U @ Vt
    sc = np.diag(R.T @ A)
    s = np.prod(np.abs(sc)) ** (1 / 3)
    return R @ np.diag(np.clip(sc, s * (1 - axes), s * (1 + axes))), s


def shoulder_fit(src, tgt, s, t, rounds=15, anchor=None):
    """Each axis of `src` scaled and moved (`x * s + t`, per axis) onto the nearest points of `tgt` (the body's skin: dense; the clothes'
    points are too few to slide on), starting from `s`, `t`; the scales kept within `HOOD_AXES` of their mean. `anchor` (y in `src`, y
    in `tgt`): the height held there (the chest and the back are nearly upright: free, the cape slid down a broad dragonborn's front)."""
    s, t = np.array(s, float), np.array(t, float)
    for _ in range(rounds):
        Y = src * s + t
        k, d = nearest(Y, tgt)
        ok = d < np.median(d) * 2.5 + 1e-6
        X, Z = src[ok], tgt[k[ok]]
        for a in range(3):
            # (each axis's scale by least squares, held toward the last: the nearest points slide, a free fit shrinks onto a few)
            xm, zm = (X[:, a].mean(), Z[:, a].mean()) if a != 1 or anchor is None else anchor
            v = ((X[:, a] - xm) ** 2).mean()
            s[a] = (((X[:, a] - xm) * (Z[:, a] - zm)).mean() + v * s[a]) / (2 * v) if v > 1e-12 else s[a]
        sm = np.prod(np.abs(s)) ** (1 / 3)
        s = np.clip(s, sm * (1 - HOOD_AXES), sm * (1 + HOOD_AXES))
        t = Z.mean(0) - X.mean(0) * s
        if anchor is not None:
            t[1] = anchor[1] - anchor[0] * s[1]
    return s, t


_SURFACE = {}


def dressed_surface(body, female, style):
    """Outfit `style` on `body` as points spread over its triangles (its vertices are too few for the cape's registration to slide on)."""
    key = (id(body), female, style)
    if key not in _SURFACE:
        import garments as G
        import meshfigures as MF
        _, dressed, _ = G.dress(body, female, style, MF.head_tris, G.glove_tris)
        _SURFACE[key] = np.vstack([samples(P_, T_, 1)[0] for P_, T_, _, _, _ in dressed])
    return _SURFACE[key]


def fit_hood(o, work, name, out=None, under=None):
    """The hood on head `o`: Meshy's hood kept as it is made (its own cowl and its own short cape), placed near rigidly: its head by the
    bust's head on this head (`Fit`'s registration as a turn and a scale per axis within `HOOD_AXES`; a dragonborn's carried from the
    human man's by the cranium, as the helmet), turned back `HOOD_TILT` so the face shows from above; its cape by the bust's shoulders on
    this body's (a scale and a move per axis); the two eased together down the neck. Then only pushed: off the skull and the ears (pointed
    ears under it), off the beards' cheeks, its front behind a beard, the cape out of the shoulders, the widest outfit and the cloak (or,
    `under`, inside the cloak's collar); its lower cowl drawn in round the neck (`tuck`) and the cape cut away above the neck joint, the
    cut hemmed (`cut_level`); cut round horns. Weights: the head bone over the head, the cloak's yoke's on the cape, eased between them
    down the neck. (P, N, T, UV, J, W, bones, chains, facts)."""
    import garments as G
    import headpieces as HP
    under = CAPE_UNDER if under is None else under
    H = o.H
    m = Manq(work, name)
    low = np.load(f"{work}/src/{name}/b_low.npz")
    P, T, UV = low["P"] - m.shift, low["T"], low["UV"]
    on = o if not o.dragon else human()
    f = Fit(m, on)
    f.icp()
    A, s_h = near_rigid(f.A)
    # (turned back about the ears' line and raised: the brow off the eyes as the game's camera sees them)
    a = np.radians(HOOD_TILT)
    Rt = np.array([[1, 0, 0], [0, np.cos(a), np.sin(a)], [0, -np.sin(a), np.cos(a)]])
    A0, A = A, Rt @ A
    head_map = lambda X: (X - f.c) @ A.T + f.b + np.array([0, HOOD_RISE * on.H, 0])
    Qh, Mh = head_map(P), head_map(m.P)
    # (the cowl made shallower in front of the head's middle and a little wider: its sides hid the face in the game's three-quarter views)
    czh = on.cz
    for X in (Qh, Mh):
        fr = X[:, 2] > czh
        X[fr, 2] = czh + (X[fr, 2] - czh) * HOOD_DEPTH
        X[:, 0] *= HOOD_WIDE
    facts = dict(error=round(float(f.err / on.H * on.spec["stand"]), 4))
    if o.dragon:
        Qh, Mh = to_cranium(Qh, on, o), to_cranium(Mh, on, o)
    body = o.body
    Hs = body.height()
    c0 = body.joint("neck").copy()
    # the cape: the bust's shoulders (below its neck, as far down as the cape) onto this body's, each axis scaled and moved
    y_lo = P[:, 1].min()
    sh = m.P[(m.P[:, 1] < m.neck) & (m.P[:, 1] > y_lo - .02 * m.H)]
    sh = sh[thin(len(sh), 6000)]
    # (from where the head's placement puts them; the body's skin over the chest, the back and the shoulders in that band)
    Ys = (sh - f.c) @ A0.T + f.b
    Ys = Ys if not o.dragon else to_cranium(Ys, on, o)
    zb = body.in_zones("chest", "upper")
    pieces, over = G.cloak_pieces(body, o.female)
    sheet = pieces[0][0]
    sheet = sheet[sheet[:, 1] > c0[1] - .25 * Hs]
    tgt = np.vstack([dressed_surface(body, o.female, st) for st in CAPE_ON])
    tgt = tgt[(tgt[:, 1] < c0[1] + .02 * Hs) & (tgt[:, 1] > Ys[:, 1].min() - .04 * Hs)]
    # (a dragonborn's from the scale its cranium gave the bust's shoulders)
    s0 = np.full(3, float(np.mean(Ys.std(0) / sh.std(0))))
    t0 = Ys.mean(0) - sh.mean(0) * s0
    s_s, t_s = shoulder_fit(sh, tgt, s0, t0, anchor=(m.neck, c0[1]))
    Qs = P * s_s + t_s
    facts["neck_at"] = round(float((m.neck * s_s[1] + t_s[1] - c0[1]) / Hs), 4)
    # (eased from the head's placement at the jaw to the shoulders' at the neck's foot, by the bust's own heights: a smooth bend, no tear)
    y_jaw = m.chin[1] if m.chin is not None else m.neck + .05 * m.H
    race = HOOD_RACE.get(o.spec["race"], {})
    y_jaw = y_jaw + race.get("blend", HOOD_BLEND) * ((m.ear[1][1] + m.ear[-1][1]) / 2 - y_jaw)
    w = np.clip((y_jaw - P[:, 1]) / max(y_jaw - m.neck, 1e-6), 0, 1)
    w = w * w * (3 - 2 * w)
    Q = Qh * (1 - w[:, None]) + Qs * w[:, None]
    facts.update(head_scale=[round(float(x), 3) for x in np.sqrt((A ** 2).sum(0)) / s_h], shoulder_scale=[round(float(x / s0[0]), 3) for x in s_s])
    if STAGES is not None:
        STAGES.update(fit=Q.copy(), T=T, manq=Mh.copy())
    # kept off the head, the ears (under it) and the beards' cheeks; the cape's front behind a beard
    Q0 = Q.copy()
    Q = keep_out(Q, T, o, HOOD_GAP * H, .04 * H, rounds=4, ears=True)
    beard = beard_points(o, out)
    jaw_y = o.chin[1] if not o.dragon else o.nose[1] - .075 * H
    around = over[:len(over) - len(pieces[0][0])]
    if len(beard):
        Q = behind_beard(Q, T, o, beard, jaw_y, around[(around[:, 1] > c0[1] - .3 * Hs) & (around[:, 1] < c0[1] + .03 * Hs)])
    # (the cloth's two faces moved together: each point as far as the furthest moved within the cloth's thickness)
    D = Q - Q0
    nb, dn = knn(Q0, Q0, 16)
    mag = np.where(dn < HOOD_THICK * H, np.linalg.norm(D, axis=1)[nb], 0)
    D = D[nb[np.arange(len(Q)), np.argmax(mag, 1)]]
    tw_, E_ = welded(Q0, T)
    Q = Q0 + spread(D, tw_, E_, 8)
    # the cape pushed out along the directions from the shoulders' middle: out of the body, the widest outfit (with its pauldrons) and,
    # over it, the cloak; every point of a direction pushed as far (the cloth's faces together), eased in from the jaw
    cc = np.array([0, c0[1] - .1 * Hs, c0[2]])
    obst = [body.P[zb]] + [G.dressed_points(body, o.female, st) for st in CAPE_CLEARS] + ([] if under else [sheet])
    R_o = depth_map(np.vstack(obst), cc, near=False)
    capew = np.clip((jaw_y - Q[:, 1]) / max(CAPE_EASE * (jaw_y - c0[1]), 1e-6), 0, 1)
    rin, rq = depth_at(R_o, Q, cc)
    need = np.clip(rin + CAPE_GAP * Hs - rq, 0, .05 * Hs) * (capew > 0)
    if race.get("plate"):
        # (out of the plate too, by at most `plate`: its gorget and pauldrons stand out further than the clothes the cape lies on)
        R_p = depth_map(np.vstack([G.dressed_points(body, o.female, st) for st in G.FITTED]), cc, near=False)
        rp, rq = depth_at(R_p, Q, cc)
        need = np.maximum(need, np.minimum(np.clip(rp + CAPE_GAP * Hs - rq, 0, None), np.clip(rin + CAPE_GAP * Hs - rq, 0, None) + race["plate"] * Hs)
                          * (capew > 0))
        R_o = depth_map(np.vstack(obst + [G.dressed_points(body, o.female, st) for st in G.FITTED]), cc, near=False)
    push = bin_max(Q, need, cc) * capew
    dirs = mb.unit(Q - cc)
    Q = Q + dirs * push[:, None]
    facts["cape_push"] = round(float(np.percentile(push, 98) / Hs), 4)
    if under:
        # (inside the cloak's collar: what stands out beyond the cloak's inside drawn in, a direction at a time)
        R_c = depth_map(sheet, cc, near=True)
        rc, rq = depth_at(R_c, Q, cc)
        over_ = np.clip(rq - (rc - race.get("under_gap", CAPE_GAP) * Hs), 0, .05 * Hs) * (capew > 0)
        # (but no point into the clothes: each drawn in at most to its own clearance over them; where the cloak lies closer than that,
        # the cloak goes through the cape)
        rin, rq = depth_at(R_o, Q, cc)
        room = np.clip(rq - (rin + CAPE_GAP * Hs), 0, None)
        pull = np.minimum(bin_max(Q, over_, cc) * capew, room)
        Q = Q - dirs * pull[:, None]
        facts["cape_pull"] = round(float(np.percentile(pull, 98) / Hs), 4)
    if STAGES is not None:
        STAGES.update(final=Q.copy())
    # weights: the head bone above, the yoke's nearest weights on the cape, eased down the neck
    Xy, Ny, Jy, Wy = G._YOKE[(id(body), o.female)]
    nj = len(body.jnames)
    hj = body.jnames.index("Head")
    k, _ = nearest(Q, Xy.reshape(-1, 3))
    Jn, Wn = Jy.reshape(-1, 4)[k], Wy.reshape(-1, 4)[k]
    t = np.clip((jaw_y - Q[:, 1]) / max(jaw_y - Xy[0, :, 1].mean(), 1e-6), 0, 1)
    t = t * t * (3 - 2 * t)
    # (the yoke's own rows near the armpits lean on the cloak's sway bones: the hood has none, those shares go to the spine's top bone)
    sj = body.jnames.index("Spine")
    Jn = np.where(Jn < nj, Jn, sj)
    rows = np.zeros((len(Q), nj))
    for c4 in range(4):
        np.add.at(rows, (np.arange(len(Q)), Jn[:, c4]), Wn[:, c4])
    rows = rows / np.maximum(rows.sum(1, keepdims=True), 1e-9) * t[:, None]
    rows[:, hj] += 1 - t
    J, W = G.top4(rows)
    # (no shoulder cape: the hood ends level at the foot of the neck, its cut closed by a hem; the maintainer's choice of 2026-12-14;
    # first its lower cowl drawn in round the neck onto what is worn there, so it ends as a hood, not a short cape)
    y_end = c0[1] + HOOD_END * Hs
    worn = np.vstack([body.P[body.in_zones("chest", "upper")]] + [dressed_surface(body, o.female, st) for st in CAPE_CLEARS + tuple(G.FITTED)])
    Q, tucked = tuck(Q, worn, c0, y_end, y_end + TUCK_FROM * (jaw_y - y_end), y_end + PUSH_TO * (jaw_y - y_end), TUCK_GAP * Hs)
    facts["tuck"] = round(float(tucked / Hs), 4)
    Q, T, UV, J, W, hem = cut_level(Q, T, UV, J, W, y_end)
    facts["hem"] = hem
    # (cut round horns: they come through clean holes)
    if o.horns is not None and len(o.horns):
        Q, T, UV, J, W = cut_room(Q, T, UV, J, W, o.horns, HP.HORN_ROOM["headwear"] * H)
        Q, T, UV, J, W = compact_all(Q, T, UV, J, W)
    tw = mb.weld(Q, 1e-6)
    N = mb.vertex_normals(Q, tw[T])[tw]
    # (the cloth's faces turned outward, as hair's: where the cape's two faces lie close, a face turned in would show as a dark streak)
    cen = np.array([0, c0[1] + .1 * H, o.cz])
    out_ = Q - cen
    out_[Q[:, 1] < cen[1], 1] *= .3
    out_ = mb.unit(out_)
    N = np.where(((N * out_).sum(1) < 0)[:, None], -N, N)
    N = mb.unit(N * 2 + out_)
    facts.update(triangles=int(len(T)))
    return Q, N, T, UV, J, W, [], [], facts


def compact_all(Q, T, *more):
    used = np.unique(T)
    idx = -np.ones(len(Q), int)
    idx[used] = np.arange(len(used))
    return (Q[used], idx[T]) + tuple(np.asarray(x)[used] for x in more)


def behind_beard(Q, T, o, beard, jaw_y, body_pts, cell=.012):
    """The hood with a beard: above the jaw its sides kept `HOOD_BEARD` off the beard's cheeks (moved out from the head's middle); below
    the jaw its front, where the beard hangs in front of it, moved back behind the beard's back, though not into what is worn there."""
    H = o.H
    tw, E = welded(Q, T)
    # (the cheeks: out from the head's axis)
    up = Q[:, 1] >= jaw_y
    k, d = nearest(Q, beard)
    ax = np.c_[Q[:, 0], np.zeros(len(Q)), Q[:, 2] - o.cz]
    ax /= np.maximum(np.linalg.norm(ax, axis=1, keepdims=True), 1e-9)
    rb = np.hypot(beard[k, 0], beard[k, 2] - o.cz)
    rq = np.hypot(Q[:, 0], Q[:, 2] - o.cz)
    need = np.clip(rb + HOOD_BEARD * H - rq, 0, None) * up * (d < .02 * H)
    mv = ax * need[:, None]
    # (below the jaw: the beard's back seen from the front, on a grid of x and y)
    lo = ~up & (Q[:, 2] > o.cz)
    g = np.floor(beard[:, :2] / (cell * H)).astype(int)
    back = {}
    for key, z in zip(map(tuple, g), beard[:, 2]):
        back[key] = min(back.get(key, 9.0), z)
    gb = np.floor(body_pts[:, :2] / (cell * H)).astype(int)
    front = {}
    for key, z in zip(map(tuple, gb), body_pts[:, 2]):
        front[key] = max(front.get(key, -9.0), z)
    for i in np.where(lo)[0]:
        key = tuple(np.floor(Q[i, :2] / (cell * H)).astype(int))
        zb = min(back.get((key[0] + dx, key[1] + dy), 9.0) for dx in (-1, 0, 1) for dy in (-1, 0, 1))
        if zb < 9 and Q[i, 2] > zb - HOOD_BEARD * H:
            zf = max(front.get((key[0] + dx, key[1] + dy), -9.0) for dx in (-1, 0, 1) for dy in (-1, 0, 1))
            mv[i, 2] = max(zb - HOOD_BEARD * H, zf + .002 * H) - Q[i, 2]
    return Q + spread(mv, tw, E, 2) * .5 + mv * .5


CREST_FROM = .35          # the crest is carried on to the nape from this share of its length (from the brow) on
CREST_END = -.05          # and ends this far above the hair's root line at the back, at the nape (parts of `Ours.H`)


def crest_to_nape(Q, o, y_root):
    """A crest (the mohawk) carried on along the head's middle line to the nape: its back part's angle round the head's middle (seen from
    the side) stretched so its end reaches the back of the head `CREST_END` above `y_root`; each point keeps its height over the scalp and
    its distance from the middle line (the crest's own cross-section, drawn longer). (Q, facts)"""
    H = o.H
    c = np.array([0, (o.ear[1][1] + o.ear[-1][1]) / 2 if o.ear else o.nose[1], o.cz])
    ang = lambda X: np.arctan2(-(X[:, 2] - c[2]), X[:, 1] - c[1])
    mid = o.S[np.abs(o.S[:, 0]) < .01 * H]
    am, rm = ang(mid), np.hypot(mid[:, 1] - c[1], mid[:, 2] - c[2])
    bins = np.linspace(-np.pi, np.pi, 181)
    ib = np.clip(np.digitize(am, bins) - 1, 0, 179)
    rs = np.full(180, np.nan)
    for i in range(180):
        if (ib == i).any():
            rs[i] = rm[ib == i].max()
    ok = ~np.isnan(rs)
    ctr = (bins[:-1] + bins[1:]) / 2
    scalp = lambda a: np.interp(a, ctr[ok], rs[ok])
    a = ang(Q)
    r = np.hypot(Q[:, 1] - c[1], Q[:, 2] - c[2])
    h = r - scalp(a)
    a0, a1 = a.min(), a.max()
    # (where the back of the head reaches the end's height: the scalp's middle line behind the crown)
    back = (ctr > 0) & ok & (c[1] + rs * np.cos(ctr) > y_root + CREST_END * H)
    a_end = ctr[back].max() if back.any() else a1
    af = a0 + CREST_FROM * (a1 - a0)
    k = max((a_end - af) / max(a1 - af, 1e-6), 1.0)
    an = np.where(a > af, af + (a - af) * k, a)
    rn = scalp(an) + h
    Qn = Q.copy()
    Qn[:, 1] = c[1] + rn * np.cos(an)
    Qn[:, 2] = c[2] - rn * np.sin(an)
    return Qn, dict(crest_stretch=round(float(k), 3))


def fit_piece(o, work, name, out=None):
    """Piece `name` on head `o`: (P, N, T, UV, J, W, bones, chains, facts). The helmet is `fit_helmet`'s (`out`: where this head's beards
    were fitted), the hood `fit_hood`'s."""
    s = SOURCES[name]
    if s.get("cloth"):
        return fit_hood(o, work, name, out)
    if s["slot"] == "headwear":
        return fit_helmet(o, work, name, out)
    m = Manq(work, name)
    low = np.load(f"{work}/src/{name}/b_low.npz")
    P, T, UV = low["P"] - m.shift, low["T"], low["UV"]
    f = Fit(m, o)
    f.icp()
    f.nonrigid()
    Q = f.apply(P)
    H = o.H
    facts = dict(error=round(float(f.err / H * o.spec["stand"]), 4))
    if s.get("crest"):
        y_root = (o.root[3] if o.root is not None else o.nose[1]) - .01 * H
        Q, moved = crest_to_nape(Q, o, y_root)
        facts.update(moved)
        Q = keep_out(Q, T, o, HAIR_GAP * H, .03 * H, ears=False)
    elif s["slot"] == "hair":
        y_root = (o.root[3] if o.root is not None else o.nose[1]) - .01 * H
        Q = cap_fit(Q, T, o, y_root, HAIR_GAP * H)
        Q = shorten(Q, y_root, neck_k(o))
        Q = side_in(Q, o, o.body.joint("neck")[1] + .05 * H)
        Q = hair_back(Q, T, o, o.body.joint("neck")[1] + .02 * H, HANG_MARGIN * H)
        Q = no_flap(Q, T, o, o.body.joint("neck")[1] + .02 * H, HANG_THICK * H)
        Q = ears_free(Q, T, o, EAR_GAP * H)
        Q = keep_out(Q, T, o, .003 * H, .03 * H, ears=False)
    else:
        Q, moved = mouth_align(Q, o)
        facts.update(moved)
        Q, T, opened = mouth_open(Q, T, o)
        facts.update(opened)
        y_root = o.chin[1] - .005 * H
        Q = shorten(Q, y_root, neck_k(o))
        # (a halfling's braids end on the chest, not over the belly)
        if o.spec["race"] == "halfling" and Q[:, 1].min() < o.body.joint(BEARD_END)[1]:
            Q = shorten(Q, y_root, (y_root - o.body.joint(BEARD_END)[1]) / (y_root - Q[:, 1].min()))
        Q = beard_lay(Q, o, o.chin[1], BEARD_MARGIN * H)
        Q = off_neck(Q, T, o, THROAT * H)
        Q = keep_out(Q, T, o, .002 * H, .03 * H, ears=False)
    tw = mb.weld(Q, 1e-6)
    N = mb.vertex_normals(Q, tw[T])[tw]
    # (lit as a volume: each normal turned halfway toward the way out from the head's middle (below the neck: from the spine's line),
    # never inward: the folds a warped shell gets would show as dark blotches)
    nk = o.body.joint("neck")
    cen = np.array([0, nk[1] + .1 * H, o.cz])
    out = Q - cen
    out[Q[:, 1] < cen[1], 1] *= .3
    out = mb.unit(out)
    N = np.where(((N * out).sum(1) < 0)[:, None], -N, N)
    N = mb.unit(N + out)
    J, W, bones, chains = rig(Q, o, s["slot"], s, y_root)
    # (hair is cut round the horns' roots and a beard round the tusks)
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
    facts.update(chains=len(chains), sway_bones=len(bones), triangles=int(len(T)), y_root=float(y_root))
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
            Q, N, T, UV, J, W, bones, chains, facts = fit_piece(o, work, name, out)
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
    """The (slot, style) of every piece `headpieces.build_all` makes for body `bid` (a build: those of `bodies.BUILD_HEAD`)."""
    import headpieces as HP
    spec = B.BODIES[bid]
    out = [] if spec.get("dragon") else [("hair", s) for s in HP.styles_of(spec)]
    if B.grows_beards(bid):
        out += [("beard", s) for s in HP.BEARDS]
    out += [("headwear", s) for s in HP.HEADWEAR]
    return [j for j in out if j in B.BUILD_HEAD] if spec.get("build") else out


def piece_title(bid, slot, style):
    """A fitted piece's name: its style's and its body's as the body is called now (`Short hair (orc)`)."""
    label = {"hair": f"{style.replace('_', ' ').capitalize()} hair", "beard": f"{style.capitalize()} beard"}.get(slot, style.replace("_", " ").capitalize())
    return f"{label} ({B.BODIES[bid]['name'].lower()})"


def piece_def(bid, slot, style, name):
    """The model definition of a fitted piece (its sway, when it has chains, is added by `fit_all`)."""
    import garments as G
    spec = B.BODIES[bid]
    pid = piece_name(bid, slot, style)
    d = dict(id=pid, name=piece_title(bid, slot, style), file=f"models/{pid}.glb", height=spec["height"],
             part=dict(slot=slot, style=style if slot == "headwear" else f"{slot}_{style}", **({} if slot == "headwear" else {"offer": True})))
    if slot in ("hair", "beard"):
        d["features"] = [dict(name="hair", shades=[], colors=[list(x) for x in G.HAIRS], mask=mask_rel(name))]
    elif SOURCES[name].get("cloth"):
        # (the hood: the cloak's colour, tinting the wool's baked light; its clasp keeps its gold)
        d["features"] = [dict(name="cloak", shades=[], colors=G.cloak_feature()["colors"], mask=mask_rel(name))]
        d["part"]["hides"] = ["hair"]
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
    store = os.environ.get("KIT_HAIR")
    if store:
        if not os.path.exists(f"{store}/{rel}"):
            raise SystemExit(f"{rel} isn't in KIT_HAIR ({store}): fit the pieces with meshyhair.py (scripts/art/kit/README.md)")
        return f"{store}/{rel}"
    man = f"{HERE}/manifest.json"
    was = json.load(open(man))["files"].get(rel, {}) if os.path.exists(man) else {}
    c = os.path.normpath(f"{HERE}/../../../assets/starter_library/{rel}")
    if was.get("hair") and kitlib.stored_as(c, was):
        return kitlib.embedded(c) if c.endswith(".glb") else c
    raise SystemExit(f"{rel} is fitted from a Meshy piece (meshyhair.py), and the starter library's file isn't the manifest's: set KIT_HAIR "
                     "to the folder meshyhair.py fit wrote")


def take(bid, slot, style, path):
    """The fitted file of a style on body `bid` put at `path`, and its piece's hair mask beside it (`source_of`)."""
    import shutil
    name = source_for(bid, slot, style)
    rel = f"models/{os.path.basename(path)}"
    out = os.path.dirname(os.path.dirname(path))
    todo = [rel] + ([mask_rel(name)] if SOURCES[name]["slot"] != "headwear" or SOURCES[name].get("cloth") else [])
    for r in todo:
        src = source_of(r)
        if os.path.abspath(src) != os.path.abspath(f"{out}/{r}"):
            shutil.copyfile(src, f"{out}/{r}")
        TAKEN.add(os.path.basename(r))


def definition_of(path, bid=None, slot=None, style=None):
    """A fitted piece's model definition, as `fit_all` wrote it into the file; with its body, slot and style named as they are now
    (`piece_title`: a file fitted before its body was renamed keeps the old name inside, the half-orcs' pieces "half-orc" since their
    bodies became the playable orcs', SRD 5.2.1)."""
    d = mb.Glb(path).j["asset"]["extras"]["rustpg_definition"]
    if bid:
        d["name"] = piece_title(bid, slot, style)
    return d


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
