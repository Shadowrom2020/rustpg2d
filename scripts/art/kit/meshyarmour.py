"""meshyarmour.py ARMOUR.glb --out DIR [BODY...] [--style plate_armor] [--tris N] [--work DIR]: a Meshy-made armour fitted to every mesh
body (`bodies.py`), written as that body's outfit `DIR/models/<p>_<style>.glb` (the file `garments.build_all` takes for the style, as it
takes the Meshy heads' files) and the numbers of each fit into `DIR/meshyarmour.json`. Run it with `python3 -I` (the armour is a file
from an outside service); Blender (`$BLENDER`, `meshyarmour_bl.py`) only collapses the prepared armour to `--tris` triangles.

How an armour is fitted (the armour pilot's "wrap, then straighten", with its flaws mended):
- **Prepared** (`prepare`): scaled onto the human man (the soles on the ground, the mannequin as tall as he is); the mannequin's head and
  neck (grey and not metal in the metal map, and everything above the gorget's rim) and the gauntlets' hands (past the wrists: the
  glove is the body's own fist, as the kit's gloves are) cut away; the normal map's relief baked into the colour (`relief`: the kit draws a
  base colour only) and the picture squeezed above the kit's strip of plain colours (`meshfigures.Palette`), so the glove takes a swatch;
  welded and collapsed (Blender, symmetric).
- **On the human man** (`Source`): each limb moved and widened by its bone, pushed out where his body comes through, every triangle
  wound to face out; weights from his nearest body points, smoothed; split by bones into plates (cuirass rows, pauldrons, couters,
  poleyns, a limb's plates, the faulds); mail and leather (by the picture's colour) stay soft.
- **Carried to a body** (`fit`): every point by its bone, its place along the bone and its angle round it, at the same height over the
  new body's surface (`Radii`, `wrap`), then each plate made stiff again (`straighten`: the best affine copy of its shape on the human
  onto its wrapped places). A woman's cuirass stays wrapped (a moulded bust; straightened it showed its inner side as two cups).
- **Mended on each body** (`mend`): the sabatons stretched along the foot to beyond the toes (the base feet are longer than the
  mannequin's: `TOE_ROOM`); the breastplate hung from the bust (`HANG`: below the chest's fullest it falls back no faster than a
  plate would, so there is no fold under a bust whose inside showed as a dark patch); the armour pushed out until it holds the body
  and the neck above the collar line (`push_out`: broad backs, a dwarf's collar and shoulders), the push spread and smoothed so plates
  swell and don't dent; folds whose triangles face inward smoothed away (`unfold`); the sabatons' soles kept above the ground.
- **Weighted** on the body's own skin (its nearest points), then made rigid by the pieces (`rigid_weights`): a limb's plate on one bone,
  a joint's cop and a pauldron on their mean blend, the cuirass by rows; mail and leather soft.
- **Shaded** (`garments.baked_shade`, as a grey in `COLOR_0`) and written with a glove (`glove`: the body's fist past the cuff, a
  gauntlet's cuff over the wrist, in the metal's swatch).
Tails and horns: the base meshes have no tail; horns, tusks and a dragon's snout are the head's (above the collar), which the armour never
reaches; the gorget only holds the neck's foot (`NECK_BAND`)."""
import io
import json
import os
import subprocess
import sys
import tempfile

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bodies as B  # noqa: E402
import figure as F  # noqa: E402
import kitlib  # noqa: E402
import meshbody as mb  # noqa: E402
import meshfigures as MF  # noqa: E402

STYLE = "plate_armor"
TRIS = 6300              # the armour collapsed to this many triangles (the kit's plate had 6,100 to 6,900; outfits 4.5 to 7.5 thousand)
GLOVE_OFF = .004         # a gauntlet over the fist (model units at a 1.75 body)
GLOVE_BACK = .003        # and over the back of the hand and the knuckles, more
GLOVE_GRID = .0035       # the gauntlets' solid is shaped on a grid this fine (model units at a 1.75 body)
GLOVE_TRIS = 1800        # and collapsed to about this many triangles a hand
WORK = tempfile.gettempdir()  # where the gauntlets' collapses are kept (`--work`)
GLOVE_DIM = .9           # and a little darker still: a plain patch reads lighter than the cuirass's figured steel
STEEL_PATCH = .02        # the gauntlets' picture: a patch of the vambrace's plain steel this far round its middle (texture units)
ONE_STEEL = (.72, 1.1)   # how much darker or lighter a group of plates is made to match the cuirass's steel
CUFF_UP = .035           # the gauntlet's cuff reaches this far up the forearm past the body's cuff line (parts of the height)
CUFF_FLARE = .006        # and stands off it by this much more at its top (model units at a 1.75 body)
GAP = .004               # what the armour keeps over the body after the push
SLACK = .006             # how far the hidden body may come through the armour before it is pushed out (it is never drawn)
PUSH_CAP = .015          # the most a push round moves a point
PUSH_ROUNDS = 4
PUSH_TOTAL = .025         # the most a push moves a point in all
TOE_ROOM = .012          # the sabaton beyond the toes and the heel (parts of the height)
HANG = .3                # below the chest's fullest the breastplate falls back at most this much per unit down
KEEL = .45               # a woman's breastplate: across its front it falls back from its middle line at most this much per unit
                         # out (one plate with a ridge down the middle, not two cups)
KEEL_TOP = .5             # and above the bust it rises toward the collar no steeper than falling back this much per unit up
WAIST = .2               # and below the bust it is drawn in toward the waist by up to this share of its width
UNDER = .2               # and its front steps back under the bust by up to this share of its depth (a clearer chest line)
UNDER_SPAN = .12         # over this much below the fullest (parts of the height)
SMALL = 1.3              # bodies shorter than this (model units: the halflings, the gnomes) wear their plate thinner
SMALL_OFF = .6           # their plate stands off the body this share of what it would (a stand-scaled human plate looked bulky)
SMALL_FEET = .85         # and their sabatons are this much narrower and lower round the foot
GORGET_BACK = .08       # the gorget's rim stands this much higher still at the back of the neck (parts of the height)
NECK_BAND = .035         # the neck above the collar line the gorget holds (parts of the height)
COLLAR_RISE = .012       # the gorget's rim at least this far above the collar line (parts of the height)
NECK_GAP = .006          # and drawn in to this far over the neck (model units at a 1.75 body) where it is raised
SEAL_RINGS = 6           # the armour below the rim follows the rim's move over this many rings of points
FEET_SMOOTH = 10         # smoothing rounds of the sabatons
SOLE = .012              # the body's soles (below this share of the height) are left out of the pushes
SHADE = (.62, 1.0)       # the baked shade's grey: darkest, lightest
# Which bone a point's piece hangs on (end bones folded into their parents), and the child joint of each bone (its axis).
FOLD = {"Head": "neck", "head_end": "neck", "headfront": "neck", "LeftHand_End": "LeftHand", "RightHand_End": "RightHand",
        "LeftToe_end": "LeftToeBase", "RightToe_end": "RightToeBase"}
CHILD = {"Hips": "Spine02", "Spine02": "Spine01", "Spine01": "Spine", "Spine": "neck", "neck": "Head"}
for _s in ("Left", "Right"):
    CHILD.update({_s + "Shoulder": _s + "Arm", _s + "Arm": _s + "ForeArm", _s + "ForeArm": _s + "Hand", _s + "Hand": _s + "Hand_End",
                  _s + "UpLeg": _s + "Leg", _s + "Leg": _s + "Foot", _s + "Foot": _s + "ToeBase", _s + "ToeBase": _s + "Toe_end"})
TORSO = ("Hips", "Spine02", "Spine01", "Spine", "neck")


# ---------------------------------------------------------------- small tools

def nearest(A, B_):
    """Index of the nearest point of B_ for each point of A, and the distance (brute force in chunks of ~20 M distances)."""
    A, B_ = np.asarray(A, float), np.asarray(B_, float)
    bb = (B_ * B_).sum(1)
    idx, dist = np.empty(len(A), int), np.empty(len(A))
    step = max(16, int(2e7 // max(len(B_), 1)))
    for s in range(0, len(A), step):
        a = A[s:s + step]
        D = (a * a).sum(1)[:, None] - 2 * a @ B_.T + bb[None]
        k = D.argmin(1)
        idx[s:s + step] = k
        dist[s:s + step] = np.sqrt(np.maximum(D[np.arange(len(k)), k], 0))
    return idx, dist


BARY = np.array([(a, b, 1 - a - b) for a in np.linspace(0, 1, 4) for b in np.linspace(0, 1, 4) if a + b <= 1.0001])


def surface_pen(Bp, P, T, Bn=None):
    """For points Bp: how far each is out through the surface (P, T), along the face normal of the nearest of points spread over its
    triangles, and that triangle. With the points' own normals `Bn`, a point whose normal turns away from that face's is not out (between
    the thighs, under the faulds, the nearest face is often one that the point lies behind, not in front of)."""
    S = np.einsum("kc,tcd->tkd", BARY, P[T]).reshape(-1, 3)
    n = mb.unit(np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]))
    tri = np.repeat(np.arange(len(T)), len(BARY))
    k, _ = nearest(Bp, S)
    pen = ((Bp - S[k]) * n[tri[k]]).sum(1)
    if Bn is not None:
        pen = np.where((Bn * n[tri[k]]).sum(1) > .3, pen, np.minimum(pen, 0))
    return pen, tri[k]


def full_weights(body):
    Wf = np.zeros((len(body.P), len(body.joints)))
    for c in range(4):
        np.add.at(Wf, (np.arange(len(body.P)), body.J[:, c]), body.W[:, c])
    return Wf


def edges(T):
    E = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    return np.r_[E, E[:, ::-1]]


def smooth(X, E, rounds, mask=None):
    n = len(X)
    for _ in range(rounds):
        S = np.zeros_like(X)
        c = np.zeros(n)
        np.add.at(S, E[:, 0], X[E[:, 1]])
        np.add.at(c, E[:, 0], 1)
        Y = S / np.maximum(c, 1)[:, None]
        X = Y if mask is None else np.where(mask[:, None], Y, X)
    return X


def grow(mask, E, rounds):
    for _ in range(rounds):
        g = mask.copy()
        g[E[mask[E[:, 1]], 0]] = True
        mask = g
    return mask


def sample(img, UV):
    a = np.asarray(img.convert("RGB"), float)
    h, w = a.shape[:2]
    x = np.clip((UV[:, 0] % 1) * (w - 1), 0, w - 1).astype(int)
    y = np.clip((UV[:, 1] % 1) * (h - 1), 0, h - 1).astype(int)
    return a[y, x]


def tri_area(P, T):
    return np.linalg.norm(np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]), axis=1) / 2


def write_plain(path, P, T, UV, png):
    """An unskinned textured mesh (Blender's input)."""
    b = mb.Bin()
    at = {"POSITION": b.add(np.asarray(P, np.float32), "VEC3", 5126, 34962, minmax=True),
          "NORMAL": b.add(mb.vertex_normals(np.asarray(P, float), T).astype(np.float32), "VEC3", 5126, 34962),
          "TEXCOORD_0": b.add(np.asarray(UV, np.float32), "VEC2", 5126, 34962)}
    v = b.raw(png)
    j = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "armour", "mesh": 0}],
         "images": [{"bufferView": v, "mimeType": "image/png"}], "textures": [{"source": 0, "sampler": 0}], "samplers": [{"magFilter": 9729, "minFilter": 9987}],
         "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}}]}
    ix = b.add(np.asarray(T).ravel().astype(np.uint32), "SCALAR", 5125, 34963)
    j["meshes"] = [{"name": "armour", "primitives": [{"attributes": at, "indices": ix, "material": 0}]}]
    j["accessors"], j["bufferViews"], j["buffers"] = b.accs, b.views, [{"byteLength": len(b.data)}]
    return mb.write_glb(path, j, b.data)


def collapse(src, dec, tris, free=False):
    """Blender (`meshyarmour_bl.py`) collapses the mesh file `src` to `tris` triangles into `dec`; a collapse of the same file with the
    same count, kept beside it, is taken again (Blender is the slow step)."""
    import hashlib
    key = hashlib.sha256(open(src, "rb").read() + f"{tris}{free}".encode() + open(f"{HERE}/meshyarmour_bl.py", "rb").read()).hexdigest()
    if os.path.exists(dec) and os.path.exists(dec + ".key") and open(dec + ".key").read() == key:
        return
    bl = os.environ.get("BLENDER", "blender")
    r = subprocess.run([bl, "-b", "--factory-startup", "--disable-autoexec", "-P", f"{HERE}/meshyarmour_bl.py", "--", src, dec, str(tris)] + (["free"] if free else []),
                       capture_output=True, text=True)
    if r.returncode or not os.path.exists(dec):
        raise SystemExit(f"Blender failed:\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
    print("  " + next((ln for ln in r.stdout.splitlines() if ln.startswith("DECIMATED")), "decimated"), flush=True)
    open(dec + ".key", "w").write(key)


# ---------------------------------------------------------------- the armour prepared

def read_meshy(path):
    """(P, UV, T, {base, normal, metal}: pictures) of a Meshy file: one mesh, its material's maps by their role."""
    from PIL import Image
    g = mb.Glb(path)
    pr = g.j["meshes"][0]["primitives"][0]
    P = g.acc(pr["attributes"]["POSITION"])
    UV = g.acc(pr["attributes"]["TEXCOORD_0"])
    T = g.acc(pr["indices"]).reshape(-1, 3)
    mat = g.j["materials"][pr.get("material", 0)]

    def pic(ref):
        if not ref:
            return None
        return Image.open(io.BytesIO(g.view_bytes(g.j["images"][g.j["textures"][ref["index"]]["source"]]["bufferView"]))).convert("RGB")
    pbr = mat.get("pbrMetallicRoughness", {})
    return P, UV, T, dict(base=pic(pbr.get("baseColorTexture")), normal=pic(mat.get("normalTexture")), metal=pic(pbr.get("metallicRoughnessTexture")))


def relief(base, normal):
    """The base colour with the normal map's relief baked in: darker where the surface turns away from flat (plate edges, rivets,
    grooves), the same in every direction, since the islands of a Meshy picture lie turned every way."""
    from PIL import Image
    a = np.asarray(base, float)
    if normal is not None:
        n = np.asarray(normal.resize(base.size, Image.BILINEAR), float) / 127.5 - 1
        z = np.clip(n[..., 2] / np.maximum(np.linalg.norm(n, axis=2), 1e-6), 0, 1)
        a = a * np.clip(1 - 1.4 * (1 - z), .55, 1)[..., None]
    return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))


def prepare(path, human, work, tris=TRIS):
    """The armour on the human man's scale, the mannequin and the hands cut away, collapsed: (P, UV, T, picture with the strip, palette)."""
    from PIL import Image
    P, UV, T, pics = read_meshy(path)
    H = human.height()
    S = H / np.ptp(P[:, 1])
    Q = (P - [0, P[:, 1].min(), 0]) * S
    C = Q[T].mean(1)
    uvc = UV[T].mean(1)
    col = sample(pics["base"], uvc)
    metal = sample(pics["metal"], uvc)[:, 2] if pics["metal"] is not None else np.full(len(T), 255.0)
    # (the mannequin: plain grey and not metal; above the gorget's rim everything is the mannequin's head)
    grey = (np.abs(col[:, 0] - col[:, 2]) < 10) & (col.mean(1) > 120) & (col.mean(1) < 165)
    skin = (metal < 30) & grey
    up = skin & (C[:, 1] > .8 * H) & (np.abs(C[:, 0]) < .08 * H)
    rim = np.percentile(C[up, 1], 2) if up.sum() > 20 else .9 * H
    drop = skin | (C[:, 1] > rim)
    hands = np.zeros(len(T), bool)
    for s in ("Left", "Right"):
        w, e = human.joint(f"{s}Hand"), human.joint(f"{s}ForeArm")
        u = (w - e) / np.linalg.norm(w - e)
        m = (C[:, 0] >= 0) == (s == "Left")
        hands |= m & ((C - w) @ u > 0.0) & (np.linalg.norm(C - w, axis=1) < .17 * H) & (np.abs(C[:, 0]) > .17 * H)
    keep = ~(drop | hands)
    T2 = T[keep]
    used = np.unique(T2)
    idx = -np.ones(len(P), int)
    idx[used] = np.arange(len(used))
    pic = relief(pics["base"], pics["normal"])
    bio = io.BytesIO()
    pic.resize((1024, 1024), Image.LANCZOS).save(bio, "PNG")
    cut = f"{work}/armour_cut.glb"
    write_plain(cut, Q[used], idx[T2], UV[used], bio.getvalue())
    dec = f"{work}/armour_dec.glb"
    collapse(cut, dec, tris)
    g = mb.Glb(dec)
    pr = g.j["meshes"][0]["primitives"][0]
    Pd = g.acc(pr["attributes"]["POSITION"])
    UVd = g.acc(pr["attributes"]["TEXCOORD_0"])
    Td = g.acc(pr["indices"]).reshape(-1, 3)
    pic = pic.resize((1024, 1024), Image.LANCZOS)
    # (the gloves' steel: the plates' middle colour, grey and not dark, as a swatch of the strip)
    c = sample(pic, UVd)
    steel = (np.abs(c[:, 0] - c[:, 2]) < 14) & (c.mean(1) > 90)
    palette = MF.Palette([tuple(int(x * .8) for x in np.median(c[steel], 0))])
    full = palette.paint(pic)
    facts = dict(source_triangles=int(len(T)), mannequin=int(drop.sum()), hands=int(hands.sum()), cut_triangles=int(keep.sum()), triangles=int(len(Td)),
                 scale=float(S), rim=float(rim))
    return Pd, UVd, Td, pic, full, palette, facts


# ---------------------------------------------------------------- a body's surface about its bones

def frame(body, bone):
    """(origin, axis, front, side, length) of a bone at rest: the axis to its child joint, front = +Z made square to it."""
    j0 = body.joint(bone)
    j1 = body.joint(CHILD[bone]) if CHILD.get(bone) in body.names else j0 + [0, .1, 0]
    L = np.linalg.norm(j1 - j0)
    u = (j1 - j0) / max(L, 1e-9)
    ref = np.array([0, 0, 1.0]) if abs(u[2]) < .8 else np.array([0, 1.0, 0])
    f = ref - u * (ref @ u)
    f /= np.linalg.norm(f)
    return j0, u, f, np.cross(u, f), L


def bone_names(body):
    return np.array([FOLD.get(n, n) for n in body.jnames], dtype=object)


class Radii:
    """A body's surface as radius(bone, s, angle): per bone, the body points whose heaviest bone it is, binned along (s in parts of the
    bone's length) and round (angle) the bone, the largest radius of each bin; empty bins filled from their neighbours."""
    NS, NA = 24, 24
    S0, S1 = -.6, 1.4

    def __init__(self, body, pts=None):
        self.body = body
        Wf = full_weights(body)
        lab = bone_names(body)[Wf.argmax(1)]
        sel = np.ones(len(body.P), bool) if pts is None else pts
        self.grid, self.fr = {}, {}
        for bone in sorted(set(lab)):
            if bone not in CHILD:
                continue
            self.fr[bone] = frame(body, bone)
            m = (lab == bone) & sel
            if not m.any():
                m = lab == bone
            s, a, r = self.coords(bone, body.P[m])
            G = np.full((self.NS, self.NA), np.nan)
            si = np.clip(((s - self.S0) / (self.S1 - self.S0) * self.NS).astype(int), 0, self.NS - 1)
            ai = ((a + np.pi) / (2 * np.pi) * self.NA).astype(int) % self.NA
            np.fmax.at(G, (si, ai), r)
            for _ in range(40):
                if not np.isnan(G).any():
                    break
                Gp = np.pad(G, ((1, 1), (0, 0)), mode="edge")
                nb = np.stack([Gp[:-2], Gp[2:], np.roll(G, 1, 1), np.roll(G, -1, 1)])
                cnt = (~np.isnan(nb)).sum(0)
                fill = np.where(cnt > 0, np.nansum(nb, 0) / np.maximum(cnt, 1), np.nan)
                G = np.where(np.isnan(G), fill, G)
            self.grid[bone] = G

    def coords(self, bone, Q):
        j0, u, f, sd, L = self.fr[bone]
        d = Q - j0
        x, y = d @ f, d @ sd
        return d @ u / L, np.arctan2(y, x), np.hypot(x, y)

    def radius(self, bone, s, a):
        G = self.grid[bone]
        fs = np.clip((s - self.S0) / (self.S1 - self.S0) * self.NS - .5, 0, self.NS - 1.001)
        fa = (a + np.pi) / (2 * np.pi) * self.NA - .5
        i0 = np.floor(fs).astype(int)
        ts = fs - i0
        j0 = np.floor(fa).astype(int)
        ta = fa - j0
        j0m, j1m = j0 % self.NA, (j0 + 1) % self.NA
        i1 = np.minimum(i0 + 1, self.NS - 1)
        return (1 - ts) * ((1 - ta) * G[i0, j0m] + ta * G[i0, j1m]) + ts * ((1 - ta) * G[i1, j0m] + ta * G[i1, j1m])

    def point(self, bone, s, a, r):
        j0, u, f, sd, L = self.fr[bone]
        return j0 + np.outer(s * L, u) + np.outer(r * np.cos(a), f) + np.outer(r * np.sin(a), sd)


def hidden_points(body):
    """The body's points the outfit stands for (below the collar, above the cuffs), and the neck's foot above the collar line (the body's
    own file: the head's zone and the neck's triangles the collar left on the chest's bones), which the gorget holds."""
    H = body.height()
    head = MF.head_tris(body)
    hid = np.zeros(len(body.P), bool)
    hid[np.unique(body.T[~head])] = True
    # (not the soles: the sabatons stand on the ground, and pushed down by them they sank into it)
    hid &= body.P[:, 1] > SOLE * H
    return hid, own_neck(body, NECK_BAND)


def own_neck(body, band):
    """The points of the body's own file at its neck: up to `band` (parts of the height) above the collar line, not the hands."""
    H = body.height()
    tz = body.tri_zone()
    t = MF.head_tris(body) & ~np.isin(tz, [mb.ZONES.index("fore"), mb.ZONES.index("hand")])
    m = np.zeros(len(body.P), bool)
    m[np.unique(body.T[t])] = True
    return m & (body.collar(body.P) < band * H) & (body.P[:, 1] < body.joint("neck")[1] + .06 * H)


# ---------------------------------------------------------------- the armour on the human man

class Source:
    """The armour fitted on the human man: placed, pushed out, wound to face out, weighted, split into pieces."""

    def __init__(self, body, P, UV, T, picture):
        self.body = body
        self.UV, self.T = UV, T
        self.twin = mb.weld(P, 1e-5)
        tw = np.c_[np.arange(len(P)), self.twin]
        self.E = np.r_[edges(T), tw, tw[:, ::-1]]
        hid, neck = hidden_points(body)
        self.keep_in = hid | neck
        k, _ = nearest(P, body.P)
        W = self.tie(smooth(full_weights(body)[k], self.E, 4))
        self.Wsurf = W / W.sum(1, keepdims=True)
        self.soft = classify(UV, picture)
        self.P = P.copy()
        self.align()
        self.orient()
        self.P = push_out(self.P, self.T, self.E, self.tie, body.P[self.keep_in], body.height(), rounds=4, cap=.012, normals=body.N[self.keep_in])
        self.label = labels(body, self.P, self.Wsurf, self.E)
        # (the neck's opening: the open edges above the chest; the armour is one shell, open only there, at the wrists and the ankles)
        Tw = self.twin[self.T]
        e = np.sort(np.r_[Tw[:, [0, 1]], Tw[:, [1, 2]], Tw[:, [2, 0]]], 1)
        u, n = np.unique(e, axis=0, return_counts=True)
        open_ = np.zeros(len(P), bool)
        open_[u[n == 1].ravel()] = True
        self.rim = open_[self.twin] & (self.P[:, 1] > body.joint("Spine")[1])
        self.rigid = rigid_weights(body, self.P, self.Wsurf, self.label, self.soft, self.E, self.tie)

    def tie(self, X):
        """Values averaged over the vertices at one place (texture seams split them)."""
        X = np.asarray(X, float)
        flat = X.ndim == 1
        X = X[:, None] if flat else X
        S = np.zeros((len(X), X.shape[1]))
        c = np.zeros(len(X))
        np.add.at(S, self.twin, X)
        np.add.at(c, self.twin, 1)
        out = (S / np.maximum(c, 1)[:, None])[self.twin]
        return out[:, 0] if flat else out

    def bone_of(self, W):
        return bone_names(self.body)[W.argmax(1)]

    def align(self):
        """Each limb and the torso: the armour's middle across its bone onto the body's, and widened (to 1.25 at most) until it holds the
        body (the extents across the bone, 3rd to 97th percentile, with 6 mm each side to spare). The mannequin stood a little wider and
        further back than the kit's man."""
        b = self.body
        rad = Radii(b)
        lab, blab = self.bone_of(self.Wsurf), bone_names(b)[full_weights(b).argmax(1)]
        names = bone_names(b)
        new = np.zeros_like(self.P)
        tot = np.zeros(len(self.P))
        for bone in sorted(set(names)):
            if bone not in rad.fr:
                continue
            w = self.Wsurf[:, names == bone].sum(1)
            if not w.any():
                continue
            j0, u, f, sd, L = rad.fr[bone]
            ma, mb_ = lab == bone, blab == bone
            shift, g = np.zeros(3), 1.0
            if ma.sum() > 10 and mb_.sum() > 10 and not bone.endswith("Hand"):
                ta, tb = (self.P[ma] - j0) @ u / L, (b.P[mb_] - j0) @ u / L
                sa, sb = ma.copy(), mb_.copy()
                sa[ma] = (ta > .05) & (ta < .95)
                sb[mb_] = (tb > .05) & (tb < .95)
                if sa.sum() > 5 and sb.sum() > 5:
                    def ext(Q):
                        d = Q - j0
                        d = d - np.outer(d @ u, u)
                        return np.percentile(d @ f, [3, 97]), np.percentile(d @ sd, [3, 97])
                    (ax, ay), (bx, by) = ext(self.P[sa]), ext(b.P[sb])
                    if not bone.endswith(("Foot", "ToeBase")):
                        shift = f * (ax.mean() - bx.mean()) + sd * (ay.mean() - by.mean())
                    g = float(np.clip(max((np.ptp(bx) + .012) / max(np.ptp(ax), 1e-4), (np.ptp(by) + .012) / max(np.ptp(ay), 1e-4)), 1.0, 1.25))
            d = self.P - shift - j0
            al = np.outer(d @ u, u)
            new += w[:, None] * (j0 + al + (d - al) * g)
            tot += w
        self.P = np.where(tot[:, None] > 0, new / np.maximum(tot, 1e-9)[:, None], self.P)

    def orient(self):
        """The whole shell wound to face out (a Meshy shell is wound one way throughout, and drawn double-sided; the engine draws front faces
        only): flipped when most of it faces toward the bones. Triangle by triangle it isn't turned: where a plate's rim folds under, the
        fold faces in, as it should."""
        C = self.P[self.T].mean(1)
        n = np.cross(self.P[self.T[:, 1]] - self.P[self.T[:, 0]], self.P[self.T[:, 2]] - self.P[self.T[:, 0]])
        self.flipped = bool((radial(self.body, C) * n).sum(1).mean() < 0)
        if self.flipped:
            self.T = self.T[:, ::-1].copy()


def radial(body, C):
    """For points C: the way out from the nearest bone (the segment from a joint to its parent)."""
    best = np.full(len(C), np.inf)
    out = np.zeros_like(C)
    for i in range(len(body.names)):
        p = body.parent.get(i)
        if p is None:
            continue
        a, b = body.rest[p][:3, 3], body.rest[i][:3, 3]
        u = b - a
        if u @ u < 1e-6:
            continue
        t = np.clip(((C - a) @ u) / (u @ u), 0, 1)
        d = C - (a + t[:, None] * u)
        r = np.linalg.norm(d, axis=1)
        m = r < best
        best[m] = r[m]
        out[m] = d[m]
    return out


def classify(UV, img):
    """Per vertex: soft where the picture is mail or leather (dark and patterned, or brown), else plate."""
    from PIL import Image, ImageFilter
    a = np.asarray(img, float)
    h, w = a.shape[:2]
    L = a.mean(2)
    Lm = np.asarray(Image.fromarray(L.astype(np.uint8)).filter(ImageFilter.BoxBlur(3)), float)
    L2 = np.asarray(Image.fromarray(np.clip(L * L / 255, 0, 255).astype(np.uint8)).filter(ImageFilter.BoxBlur(3)), float) * 255
    sd = np.sqrt(np.clip(L2 - Lm * Lm, 0, None))
    x = np.clip((UV[:, 0] % 1) * (w - 1), 0, w - 1).astype(int)
    y = np.clip((UV[:, 1] % 1) * (h - 1), 0, h - 1).astype(int)
    rgb = a[y, x]
    return (rgb[:, 0] - rgb[:, 2] > 14) | ((Lm[y, x] < 78) & (sd[y, x] > 14))


def labels(body, P, Wsurf, E):
    """The piece of each point: its heaviest bone, but the elbows' and knees' cops, the pauldrons and the shoulders' plates (the torso's)."""
    lab = bone_names(body)[Wsurf.argmax(1)].astype(object)
    H = body.height()
    for s in ("Left", "Right"):
        for joint, r, name in ((s + "ForeArm", .07 * H / 1.75, s + "Couter"), (s + "Leg", .085 * H / 1.75, s + "Poleyn")):
            m = (np.linalg.norm(P - body.joint(joint), axis=1) < r) & np.isin(lab, [s + "Arm", s + "ForeArm", s + "UpLeg", s + "Leg"])
            lab[m] = name
        a = body.joint(s + "Arm")
        m = (np.linalg.norm(P - a, axis=1) < .12 * H / 1.75) & (P[:, 1] > a[1] - .05 * H / 1.75) & (np.abs(P[:, 0]) > .11 * H / 1.75) \
            & np.isin(lab, [s + "Arm", s + "Shoulder"])
        lab[m] = s + "Pauldron"
        lab[lab == s + "Shoulder"] = "Spine"
    return lab


def rigid_weights(body, P, Wsurf, lab, soft, E, tie):
    """Weights that keep plates plates: a limb's plate all on its bone; a cop, a pauldron, the faulds' middle their mean blend; the cuirass
    and gorget by rows of 3 cm (it bends with the back only between rows, as the kit's); mail and leather keep the skin's. One smoothing
    step on the seams between pieces, so neighbours don't tear apart."""
    H = body.height()
    W = Wsurf.copy()
    names = bone_names(body)
    for name in np.unique(lab):
        m = (lab == name) & ~soft
        if not m.sum():
            continue
        if name in ("Spine", "Spine01", "Spine02", "neck"):
            idx = np.where(m)[0]
            band = np.round(P[m, 1] / (.03 * H / 1.75)).astype(int)
            for v in np.unique(band):
                sel = idx[band == v]
                W[sel] = Wsurf[sel].mean(0)
        elif name.endswith(("Couter", "Poleyn", "Pauldron", "Hips")):
            W[m] = Wsurf[m].mean(0)
        else:
            ks = np.where(names == name)[0]
            W[m] = 0
            W[np.ix_(np.where(m)[0], ks[:1])] = 1
    seam = np.zeros(len(P), bool)
    seam[E[lab[E[:, 0]] != lab[E[:, 1]], 0]] = True
    W = tie(smooth(W, E, 1, mask=seam))
    return W / W.sum(1, keepdims=True)


def top4(Wf):
    J = np.argsort(-Wf, 1, kind="stable")[:, :4]
    W = np.take_along_axis(Wf, J, 1)
    return J, W / np.maximum(W.sum(1, keepdims=True), 1e-9)


# ---------------------------------------------------------------- carried to a body

def wrap(src, rad_s, rad_t):
    """Each armour point, by its bone, at the same place along it and angle round it, at the same height over the target's surface as
    over the human's (the height scaled with the stand); the moves smoothed across the seams between bones."""
    P = src.P
    lab = src.bone_of(src.Wsurf)
    out = P.copy()
    k = rad_t.body.height() / rad_s.body.height()
    if rad_t.body.height() < SMALL:
        k *= SMALL_OFF
    for bone in np.unique(lab):
        m = lab == bone
        if bone not in rad_s.grid or bone not in rad_t.grid:
            continue
        s, a, r = rad_s.coords(bone, P[m])
        h = r - rad_s.radius(bone, s, a)
        out[m] = rad_t.point(bone, s, a, np.maximum(rad_t.radius(bone, s, a) + h * k, .002))
    D = out - P
    E = src.E
    edge = np.zeros(len(P), bool)
    edge[E[lab[E[:, 0]] != lab[E[:, 1]], 0]] = True
    return P + src.tie(smooth(D, E, 6, mask=grow(edge, E, 2)))


def straighten(src, Pw, pieces):
    """Each plate of `pieces` as a whole where the wrap put it: the best affine copy of its shape on the human (least squares onto its
    wrapped places), so it follows the body but doesn't bend."""
    out = Pw.copy()
    for name in np.unique(src.label):
        if name not in pieces:
            continue
        m = (src.label == name) & ~src.soft
        if m.sum() < 12:
            continue
        X = np.c_[src.P[m], np.ones(m.sum())]
        A, *_ = np.linalg.lstsq(X, Pw[m], rcond=None)
        out[m] = X @ A
    return out


def widen(src, P, body, k):
    """The plate made for a build (`bodies.BUILD_PLATE`): the cuirass, gorget and faulds widened about the torso's middle line (`torso`:
    width, depth), each pauldron about its shoulder joint, each limb's plates about its bone (fading to nothing at the wrist and the ankle,
    where the gauntlets and sabatons go on as they are); the moves smoothed across the seams between pieces."""
    import reshape
    lab = src.label
    out = P.copy()
    ys, (cz, _, _) = reshape.torso_frame(body)
    m = np.isin(lab, TORSO)
    wx, dz = k["torso"]
    c = np.interp(P[m, 1], ys, cz)
    out[m, 0] = P[m, 0] * wx
    out[m, 2] = c + (P[m, 2] - c) * dz
    for s in ("Left", "Right"):
        m = lab == s + "Pauldron"
        j = body.joint(s + "Arm")
        out[m] = j + (P[m] - j) * k["pauldrons"]
        for bone, names, g, fade in ((s + "Arm", (s + "Arm",), k["arms"], False), (s + "ForeArm", (s + "ForeArm", s + "Couter"), k["arms"], True),
                                     (s + "UpLeg", (s + "UpLeg",), k["legs"], False), (s + "Leg", (s + "Leg", s + "Poleyn"), k["legs"], True)):
            m = np.isin(lab, names)
            if not m.any():
                continue
            j0, u, _, _, L = frame(body, bone)
            d = P[m] - j0
            t = np.clip(d @ u / L, 0, 1)
            al = np.outer(d @ u, u)
            gg = 1 + (g - 1) * ((1 - t) if fade else np.ones_like(t))
            out[m] = j0 + al + (d - al) * gg[:, None]
    D = out - P
    E = src.E
    edge = np.zeros(len(P), bool)
    edge[E[lab[E[:, 0]] != lab[E[:, 1]], 0]] = True
    return P + src.tie(smooth(D, E, 6, mask=grow(edge, E, 2)))


def follow(src, P, base, body, k):
    """The plate made for a build of the races in `bodies.PLATE_FOLLOWS` (`bodies.BUILD_PLATE_FOLLOW`): fitted and straightened on the build's
    body (`base`, the sturdy one), then moved as the body under it moved when it was reshaped (`reshape.py`: the same points, so the move is
    known at every point of the body), each plate point by the mean move of the body's nearest points (`FOLLOW_NEAR`, by inverse distance),
    `gain` times, smoothed over the shell: the strong build's chest plate deeper and its pauldrons further out, the heavy build's breastplate
    and faulds round over the belly and the hips, the leg and arm plates as thick as the limbs. A rigid shell carried by the build's surface
    alone kept the sturdy plate's shape (`straighten` makes each plate an affine copy), so the three builds looked alike in plate. Then each
    pauldron scaled about its shoulder joint (`pauldrons`)."""
    hid, neck = hidden_points(base)
    inside = hid | neck
    Dbody = (body.P - base.P)[inside]
    Q = base.P[inside]
    near = np.empty((len(P), FOLLOW_NEAR), int)
    dist = np.empty((len(P), FOLLOW_NEAR))
    bb = (Q * Q).sum(1)
    for s in range(0, len(P), 512):
        a = P[s:s + 512]
        D2 = np.maximum((a * a).sum(1)[:, None] - 2 * a @ Q.T + bb[None], 0)
        idx = np.argpartition(D2, FOLLOW_NEAR, 1)[:, :FOLLOW_NEAR]
        near[s:s + 512] = idx
        dist[s:s + 512] = np.sqrt(np.take_along_axis(D2, idx, 1))
    w = 1 / np.maximum(dist, 1e-4)
    D = (Dbody[near] * w[:, :, None]).sum(1) / w.sum(1, keepdims=True)
    D = src.tie(smooth(D, src.E, FOLLOW_SMOOTH)) * k.get("gain", 1.0)
    out = shape_torso(P + D, src.label, body, k)
    H = body.height()
    for s in ("Left", "Right"):
        m = src.label == s + "Pauldron"
        j = body.joint(s + "Arm")
        out[m] = j + (out[m] - j) * k.get("pauldrons", 1.0)
        out[m, 0] += np.sign(j[0]) * k.get("pauldrons_out", 0.0) * H
    if k.get("arms", 1.0) != 1.0 or k.get("legs", 1.0) != 1.0:
        out = thicken_limbs(src.label, out, body, k.get("arms", 1.0), k.get("legs", 1.0))
    D = out - P
    lab = src.label
    edge = np.zeros(len(P), bool)
    edge[src.E[lab[src.E[:, 0]] != lab[src.E[:, 1]], 0]] = True
    return P + src.tie(smooth(D, src.E, 4, mask=grow(edge, src.E, 2)))


def thicken_limbs(lab, P, body, arms, legs):
    """The limbs' plates of a following plate (`follow`) thickened about their bones as `widen` does, `arms` and `legs` times (fading to
    nothing at the wrist and the ankle): the mean move of the nearest body points carried them less far out than the build's thicker upper
    arms and thighs, whose tops came through."""
    out = P.copy()
    for s in ("Left", "Right"):
        for bone, names, g, fade in ((s + "Arm", (s + "Arm",), arms, False), (s + "ForeArm", (s + "ForeArm", s + "Couter"), arms, True),
                                     (s + "UpLeg", (s + "UpLeg",), legs, False), (s + "Leg", (s + "Leg", s + "Poleyn"), legs, True)):
            m = np.isin(lab, names)
            if not m.any() or g == 1.0:
                continue
            j0, u, _, _, L = frame(body, bone)
            d = P[m] - j0
            t = np.clip(d @ u / L, 0, 1)
            al = np.outer(d @ u, u)
            gg = 1 + (g - 1) * ((1 - t) if fade else np.ones_like(t))
            out[m] = j0 + al + (d - al) * gg[:, None]
    return out


def shape_torso(P, lab, body, k):
    """The cuirass and faulds given the build's own forms on top of the body's (`follow`; the numbers of `bodies.BUILD_PLATE_FOLLOW`, shares of
    the torso's half depth and half width there, `torso_frame`): `chest` pushes the breastplate's front out round the chest's height (u about
    .72 from the hips' joint to the neck's), `chest_back` the backplate there (a broad back) and `chest_wide` widens it there; `belly` pushes
    the front out round the belly (u about .25, reaching less far down), `belly_back` the back there and `belly_wide` widens the waist and the
    faulds below it. At game size a body's few centimetres under a plate
    hardly showed."""
    import reshape
    ys, (cz, hw, hd) = reshape.torso_frame(body)
    yh, yn = body.joint("Hips")[1], body.joint("neck")[1]
    m = np.isin(lab, TORSO)
    Q = P[m]
    u = (Q[:, 1] - yh) / (yn - yh)
    czv, hwv, hdv = np.interp(Q[:, 1], ys, cz), np.interp(Q[:, 1], ys, hw), np.interp(Q[:, 1], ys, hd)
    front = np.clip((Q[:, 2] - czv) / hdv, 0, 1.2)
    back = np.clip((czv - Q[:, 2]) / hdv, 0, 1.2)
    side = np.clip(np.abs(Q[:, 0]) / hwv, 0, 1.2)
    g = lambda c, s, below=None: np.where(u >= c, np.exp(-((u - c) / s) ** 2), np.exp(-((u - c) / (below or s)) ** 2))
    chest, belly = g(.72, .14), g(.25, .2, .14)
    dz = (k.get("chest", 0.0) * chest + k.get("belly", 0.0) * belly) * front * hdv
    dz -= (k.get("chest_back", 0.0) * chest + k.get("belly_back", 0.0) * belly) * back * hdv
    wx = 1 + k.get("chest_wide", 0.0) * g(.72, .16) + k.get("belly_wide", 0.0) * g(.2, .22, .3)
    out = P.copy()
    out[m, 2] = Q[:, 2] + dz
    out[m, 0] = Q[:, 0] * (1 + (wx - 1) * np.clip(side, 0, 1))
    if k.get("seat") or k.get("yoke"):
        # (`seat`: the faulds behind pushed back round the seat, u about -.3, under the hips' joint: the heavy builds'
        # fuller seat came out under the faulds' back edge; `yoke`: the cuirass's top over the shoulders, u about .95, raised and pushed out
        # from the neck, shares of the torso's half depth: the shoulders' tops came out between the gorget and the pauldrons)
        mm = np.isin(lab, TORSO)
        X = out[mm]
        u2 = (X[:, 1] - yh) / (yn - yh)
        czv, hdv = np.interp(X[:, 1], ys, cz), np.interp(X[:, 1], ys, hd)
        back = np.clip((czv - X[:, 2]) / hdv, 0, 1.2)
        X[:, 2] -= k.get("seat", 0.0) * np.exp(-((u2 + .3) / .15) ** 2) * back * hdv
        if k.get("yoke"):
            t = np.exp(-((u2 - .95) / .1) ** 2) * k["yoke"] * hdv
            r = np.c_[X[:, 0], np.zeros(len(X)), X[:, 2] - czv]
            r = r / np.maximum(np.linalg.norm(r, axis=1, keepdims=True), 1e-9)
            X += (r * .5 + np.array([0, .5, 0])) * t[:, None]
        out[mm] = X
    return out


FOLLOW_NEAR = 8          # a plate point follows the mean move of this many nearest body points (`follow`)
FOLLOW_SMOOTH = 6        # and the moves are smoothed over the shell this many rounds


def lengthen_feet(P, lab, body, inside):
    """The sabatons stretched along each foot until they reach `TOE_ROOM` beyond the toes and the heel (the base feet are longer than
    the mannequin's: the toes came through)."""
    H = body.height()
    out = P.copy()
    for s in ("Left", "Right"):
        ankle, toe = body.joint(s + "Foot"), body.joint(s + "ToeBase")
        fwd = (toe - ankle) * [1, 0, 1]
        fwd /= np.linalg.norm(fwd)
        foot = np.isin(lab, [s + "Foot", s + "ToeBase"])
        bf = inside & np.isin(bone_names(body)[full_weights(body).argmax(1)], [s + "Foot", s + "ToeBase"])
        if foot.sum() < 10 or bf.sum() < 10:
            continue
        ta, tb = (P[foot] - ankle) @ fwd, (body.P[bf] - ankle) @ fwd
        new = ta.copy()
        front, back = ta > 0, ta < 0
        need = tb.max() + TOE_ROOM * H
        if ta.max() < need:
            new[front] = ta[front] * need / ta.max()
        need = tb.min() - TOE_ROOM * .5 * H
        if ta.min() > need:
            new[back] = ta[back] * need / ta.min()
        out[foot] += np.outer(new - ta, fwd)
    return out


def small_feet(P, lab, body, inside, E, tie):
    """A small body's sabatons (`SMALL`) drawn in round its feet by `SMALL_FEET`, across, up and along (they stood out like boots a size
    too big); the greave above eased along over `SEAL_RINGS` rings."""
    if body.height() >= SMALL:
        return P
    D = np.zeros_like(P)
    fixed = np.zeros(len(P), bool)
    for s in ("Left", "Right"):
        foot = np.isin(lab, [s + "Foot", s + "ToeBase"])
        bf = inside & np.isin(bone_names(body)[full_weights(body).argmax(1)], [s + "Foot", s + "ToeBase"])
        if foot.sum() < 10 or bf.sum() < 10:
            continue
        c = body.P[bf].mean(0)
        c[1] = body.P[bf, 1].min()
        D[foot] = (P[foot] - c) * (SMALL_FEET - 1)
        fixed |= foot
    free = grow(fixed, E, SEAL_RINGS) & ~fixed
    for _ in range(4 * SEAL_RINGS):
        D = np.where(free[:, None], smooth(D, E, 1), D)
    return tie(P + D)


def keel(P, T, lab, body, E, tie, waist=WAIST, under=UNDER):
    """A woman's breastplate as one plate (`KEEL`): across the bust its front falls back from the middle line no faster than `KEEL` per
    unit out, so the cleavage is bridged by a ridge down the middle; below the bust it is drawn in toward the waist (`WAIST`). Modest, and
    plate: a moulded bust read as a cast of the body."""
    H = body.height()
    torso = np.isin(lab, ["Spine", "Spine01", "Spine02", "Hips"])
    y_lo, y_hi = body.joint("Spine02")[1], body.joint("LeftArm")[1]
    half = abs(body.joint("LeftArm")[0])
    N = mb.unit(tie(mb.vertex_normals(P, T)))
    front = torso & (P[:, 2] > body.joint("Spine01")[2]) & (N[:, 2] > .2) & (np.abs(P[:, 0]) < .8 * half)
    m = front & (P[:, 1] > y_lo) & (P[:, 1] < y_hi)
    if m.sum() < 20:
        return P
    out = P.copy()
    idx = np.where(m)[0]
    row = np.round(P[idx, 1] / (.01 * H)).astype(int)
    for r in np.unique(row):
        sel = idx[row == r]
        # (the ridge at each height: the fullest point's z less KEEL per unit out from it, raised under it where the plate is lower)
        ridge = (P[sel, 2] + KEEL * np.abs(P[sel, 0])).max()
        out[sel, 2] = np.maximum(P[sel, 2], ridge - KEEL * np.abs(P[sel, 0]))
    # (above the bust the plate runs down from the collar to its fullest in one slope, `KEEL_TOP`: no hollow over the bust, the shape of a
    # breastplate and not of what is under it)
    yb = P[idx][np.argmax(P[idx, 2]), 1]
    up = idx[P[idx, 1] > yb]
    col = np.round(P[up, 0] / (.012 * H)).astype(int)
    for c in np.unique(col):
        sel = up[col == c]
        lowest = idx[np.abs(P[idx, 0] / (.012 * H) - c) < .5]
        if not len(lowest):
            continue
        k = lowest[np.argmax(out[lowest, 2])]
        out[sel, 2] = np.maximum(out[sel, 2], out[k, 2] - KEEL_TOP * (P[sel, 1] - P[k, 1]))
    # (the waist: from the bust's lowest fullness down to the hips' joint the sides come in)
    yh = body.joint("Hips")[1]
    w = torso & (P[:, 1] < yb) & (P[:, 1] > yh)
    t = np.clip((yb - P[w, 1]) / max(yb - yh, 1e-6), 0, 1)
    f = waist * np.sin(np.pi * t)
    cx, cz = 0.0, body.joint("Spine01")[2]
    out[w, 0] = cx + (out[w, 0] - cx) * (1 - f)
    out[w, 2] = cz + (out[w, 2] - cz) * (1 - .5 * f)
    # (the chest's line: under the bust the front steps back, most a little below the fullest, `UNDER`)
    fr = w & (P[:, 2] > cz)
    u = np.clip((yb - P[fr, 1]) / (UNDER_SPAN * H), 0, 1)
    out[fr, 2] = cz + (out[fr, 2] - cz) * (1 - under * np.sin(np.pi * u) ** 2)
    D = out - P
    moved = grow(np.abs(D).sum(1) > 1e-6, E, 2)
    return P + tie(smooth(D, E, 3, mask=moved))


def hang(P, T, lab, body, E, tie):
    """The breastplate hung from the chest: between the waist and the armpits, below the fullest of the chest the front falls back no faster
    than `HANG` per unit down (a fold under a bust showed the plate's inside as a dark patch)."""
    H = body.height()
    torso = np.isin(lab, ["Spine", "Spine01", "Spine02", "Hips"])
    y_lo, y_hi = body.joint("Spine02")[1], body.joint("LeftArm")[1]
    N = mb.unit(tie(mb.vertex_normals(P, T)))
    half = abs(body.joint("LeftArm")[0])
    m = torso & (P[:, 2] > body.joint("Spine01")[2]) & (P[:, 1] > y_lo) & (P[:, 1] < y_hi) & (N[:, 2] > .4) & (np.abs(P[:, 0]) < .75 * half)
    if m.sum() < 20:
        return P
    out = P.copy()
    idx = np.where(m)[0]
    col = np.round(P[idx, 0] / (.012 * H)).astype(int)
    for c in np.unique(col):
        sel = idx[col == c]
        sel = sel[np.argsort(-P[sel, 1], kind="stable")]
        # (the highest allowed front at each height: the best of z + HANG * y over the points above)
        best = -np.inf
        for v in sel:
            out[v, 2] = max(P[v, 2], best - HANG * P[v, 1])
            best = max(best, out[v, 2] + HANG * P[v, 1])
    D = out - P
    moved = grow(np.abs(D).sum(1) > 1e-6, E, 2)
    return P + tie(smooth(D, E, 3, mask=moved))


def push_out(P, T, E, tie, inside, H, rounds=PUSH_ROUNDS, cap=PUSH_CAP, slack=None, normals=None):
    """Shrink-wrap the other way round: where a point of `inside` comes out through the armour, the armour is pushed out along its smoothed
    normals by as much (plus `GAP`), the push spread over the surface and smoothed so plates swell, not dent. `slack` (per point, model
    units): how far a point may stand out before it counts (none: every point, and `GAP` to spare)."""
    s = H / 1.75
    P = P.copy()
    slack = np.full(len(inside), -GAP * s) if slack is None else slack
    total = np.zeros(len(P))
    for _ in range(rounds):
        pen, tri = surface_pen(inside, P, T, normals)
        N = mb.unit(tie(smooth(tie(mb.vertex_normals(P, T)), E, 8)))
        disp = np.zeros(len(P))
        want = np.where(pen > slack, pen - np.minimum(slack, 0), 0)
        for c in range(3):
            np.maximum.at(disp, T[tri, c], want)
        disp = np.clip(disp, 0, cap * s)
        for _ in range(2):
            g = disp.copy()
            np.maximum.at(g, E[:, 0], disp[E[:, 1]])
            disp = g
        disp = tie(smooth(disp[:, None], E, 4)[:, 0])
        # (no point goes further than PUSH_TOTAL in all: what a push can't mend in that, a point that a face it lies behind seems to
        # leave out, would only swell on)
        disp = np.minimum(disp, PUSH_TOTAL * s - total)
        total += disp
        if disp.max() < 5e-4:
            break
        P = tie(P + N * disp[:, None])
    return P


def turned(P, T, P0):
    """The triangles turned over against their shape on the human (`P0`): a fold the fit made."""
    n = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    n0 = np.cross(P0[T[:, 1]] - P0[T[:, 0]], P0[T[:, 2]] - P0[T[:, 0]])
    return (mb.unit(n) * mb.unit(n0)).sum(1) < 0


def unfold(P, T, E, tie, P0, keep, rounds=4):
    """Folds the fit made (triangles turned over against the human's fit) smoothed away: their points and two rings round them, but not
    the points of `keep` (the gorget's rim, set by `seal_collar`)."""
    for _ in range(rounds):
        bad = turned(P, T, P0)
        if not bad.any():
            break
        m = np.zeros(len(P), bool)
        m[np.unique(T[bad])] = True
        m = grow(m, E, 2) & ~keep
        P = tie(smooth(P, E, 3, mask=m))
    return P


def seal_collar(P, src, body):
    """The gorget's rim round the neck: where it lies below the collar line (where the body's own file begins) plus `COLLAR_RISE`, it is
    raised to it and drawn in to the neck (`NECK_GAP` over the neck's widest at its angle), and the armour below the rim follows, eased
    out over `SEAL_RINGS` rings of its points. On a short or a thick neck (the dwarves, the half-orcs) the gorget's back lay below the line,
    and the neck's skin showed down to the shoulder blades."""
    H = body.height()
    s = H / 1.75
    nx, nz = body.joint("neck")[[0, 2]]
    rim = src.rim
    if not rim.any():
        return P
    # the neck's radius by angle, over the stretch the gorget holds
    C = body.P
    nk = own_neck(body, COLLAR_RISE + .02)
    NA = 24
    ang = lambda Q: np.arctan2(Q[:, 0] - nx, Q[:, 2] - nz)
    G = np.full(NA, np.nan)
    if nk.any():
        ai = ((ang(C[nk]) + np.pi) / (2 * np.pi) * NA).astype(int) % NA
        np.fmax.at(G, ai, np.hypot(C[nk, 0] - nx, C[nk, 2] - nz))
    for _ in range(NA):
        if not np.isnan(G).any():
            break
        G = np.where(np.isnan(G), np.nanmean(np.stack([np.roll(G, 1), np.roll(G, -1)]), 0), G)
    if np.isnan(G).any():
        return P
    # (only the rim round the neck: where the opening runs out over the shoulders the collar line means nothing)
    rim = rim & (np.hypot(P[:, 0] - nx, P[:, 2] - nz) < 2.2 * np.nanmax(G))
    Q = P[rim]
    line = Q[:, 1] - body.collar(Q)
    a = ang(Q)
    # (higher at the back, where a short or thick neck showed above it: angle 0 is the front)
    dy = np.maximum(line + (COLLAR_RISE + GORGET_BACK * np.clip(-np.cos(a), 0, 1) ** 3) * H - Q[:, 1], 0)
    r = np.hypot(Q[:, 0] - nx, Q[:, 2] - nz)
    rn = G[((a + np.pi) / (2 * np.pi) * NA).astype(int) % NA] + NECK_GAP * s
    dr = np.where(dy > 0, np.minimum(rn - r, 0), 0)
    D = np.zeros_like(P)
    D[rim] = np.c_[np.sin(a) * dr, dy, np.cos(a) * dr]
    if not np.abs(D).max() > 1e-5:
        return P
    near = grow(rim, src.E, SEAL_RINGS)
    free = near & ~rim
    for _ in range(4 * SEAL_RINGS):
        D = np.where(free[:, None], smooth(D, src.E, 1), D)
    return P + src.tie(D)


def smooth_feet(P, lab, E, tie):
    """The sabatons' lames smoothed into one shell (Meshy folded them into flaps, whose undersides showed as dark flakes); the rows where
    they meet the greaves stay."""
    feet = np.isin(lab, ["LeftFoot", "RightFoot", "LeftToeBase", "RightToeBase"])
    edge = grow(~feet, E, 1) & feet
    return tie(smooth(P, E, FEET_SMOOTH, mask=feet & ~edge))


def ground(P, lab, E, tie):
    """Each sabaton lifted until its sole is on the ground (the fit's widening about the foot's bone sank the soles), the greave above it
    eased along over `SEAL_RINGS` rings; what is still below the ground set on it."""
    D = np.zeros(len(P))
    fixed = np.zeros(len(P), bool)
    for s in ("Left", "Right"):
        feet = np.isin(lab, [s + "Foot", s + "ToeBase"])
        if feet.any():
            D[feet] = max(0.0, -P[feet, 1].min())
            fixed |= feet
    free = grow(fixed, E, SEAL_RINGS) & ~fixed
    for _ in range(4 * SEAL_RINGS):
        D = np.where(free, smooth(D[:, None], E, 1)[:, 0], D)
    out = P.copy()
    out[:, 1] += tie(D)
    feet = np.isin(lab, ["LeftFoot", "RightFoot", "LeftToeBase", "RightToeBase"])
    out[feet, 1] = np.maximum(out[feet, 1], 0.0)
    return out


STEPS = ("straighten", "feet", "collar", "hang", "keel", "push", "unfold", "ground")


def fit(src, rad_h, body, steps=STEPS):
    """The armour of `src` (on the human man) on `body`: (points, full weights, numbers). `steps`: the mends to make (all of them; fewer
    to look at what each does)."""
    H = body.height()
    hid, neck = hidden_points(body)
    inside = hid | neck
    spec = B.BODIES[body.bid]
    build = spec.get("build")
    follows = bool(build) and spec["race"] in B.PLATE_FOLLOWS
    if follows:
        # (fitted on the build's body, then moved as that body moved into the build: `follow`)
        base, _ = MF.prepare(spec["base"])
        base.bid = spec["base"]
    plates = set(np.unique(src.label))
    if spec["female"]:
        plates -= {"Spine", "Spine01", "Spine02", "neck"}
    P = wrap(src, rad_h, Radii(base if follows else body))
    if "straighten" in steps:
        P = straighten(src, P, plates)
    if follows:
        P = follow(src, P, base, body, B.plate_follow(body.bid))
    elif build:
        P = widen(src, P, body, B.BUILD_PLATE[build])
    if "feet" in steps:
        P = smooth_feet(P, src.label, src.E, src.tie)
        P = small_feet(P, src.label, body, hid, src.E, src.tie)
        P = lengthen_feet(P, src.label, body, hid)
    if "collar" in steps:
        P = seal_collar(P, src, body)
    if "hang" in steps:
        P = hang(P, src.T, src.label, body, src.E, src.tie)
    if "keel" in steps and B.BODIES[body.bid]["female"]:
        P = keel(P, src.T, src.label, body, src.E, src.tie, **({k: v for k, v in B.plate_follow(body.bid).items() if k in ("waist", "under")} if follows else {}))
    # (only what comes well through counts on the hidden body, which the outfit stands for and which is never drawn: a push of every
    # point puffed the whole harness up; the neck's foot, which is drawn, is held with room to spare)
    slack = np.where(neck[inside], -GAP * H / 1.75, SLACK * H / 1.75)
    if "push" in steps:
        P = push_out(P, src.T, src.E, src.tie, body.P[inside], H, slack=slack, normals=body.N[inside])
    if "unfold" in steps:
        P = unfold(P, src.T, src.E, src.tie, src.P, src.rim)
        if "push" in steps:
            P = push_out(P, src.T, src.E, src.tie, body.P[inside], H, rounds=2, slack=slack, normals=body.N[inside])
    if "ground" in steps:
        P = ground(P, src.label, src.E, src.tie)
    k, _ = nearest(P, body.P[inside])
    Wb = full_weights(body)[inside][k]
    Ws = src.tie(smooth(Wb, src.E, 4))
    Ws /= Ws.sum(1, keepdims=True)
    W = rigid_weights(body, P, Ws, src.label, src.soft, src.E, src.tie)
    pen, _ = surface_pen(body.P[hid], P, src.T)
    facts = dict(out_1cm=float((pen > .01 * H / 1.75).mean()), turned=float(turned(P, src.T, src.P).mean()))
    return P, W, facts


def hand_frame(body, s):
    """The hand's frame at the wrist: (wrist, along the hand, back of the hand, across)."""
    w, e = body.joint(f"{s}Hand"), body.joint(f"{s}ForeArm")
    u = mb.unit(w - e)
    # (the back of the hand: away from the body's side, square to the forearm)
    out = np.array([1.0 if s == "Left" else -1.0, 0, 0])
    back = mb.unit(out - u * (out @ u))
    return w, u, back, np.cross(u, back)


def surface_samples(P, T, step):
    """Points on the triangles (`P`, `T`) no further than `step` apart."""
    A, B, C = P[T[:, 0]], P[T[:, 1]], P[T[:, 2]]
    L = np.maximum(np.maximum(np.linalg.norm(B - A, axis=1), np.linalg.norm(C - B, axis=1)), np.linalg.norm(A - C, axis=1))
    ks = np.clip(np.ceil(L / step), 1, 24).astype(int)
    out = []
    for k in np.unique(ks):
        m = ks == k
        bc = np.array([(i / k, j / k) for i in range(k + 1) for j in range(k + 1 - i)])
        out.append((A[m, None] * (1 - bc[:, :1] - bc[:, 1:]) + B[m, None] * bc[:, :1] + C[m, None] * bc[:, 1:]).reshape(-1, 3))
    return np.vstack(out)


def solid_shell(P, T, off, h, keep):
    """The surface `off` out from a closed-but-for-one-opening skin (`P`, `T`) as a solid sees it: everything within `off` of the skin and
    all it encloses, on a grid of step `h` (surface nets). A curled finger over the palm closes the gap between them, a thin folded thumb
    keeps its thickness (an offset along normals sank into both). `keep(points)` > 0 where the solid may be (the opening's side is cut
    off flat). (points, triangles), wound outward."""
    S = surface_samples(P, T, h / 3)
    lo = P.min(0) - off - 2 * h
    dims = np.ceil((P.max(0) + off + 2 * h - lo) / h).astype(int) + 1
    R = int(np.ceil((off + h) / h))
    rng = np.arange(-R, R + 1)
    offs = np.stack(np.meshgrid(rng, rng, rng, indexing="ij"), -1).reshape(-1, 3)
    offs = offs[np.linalg.norm(offs, axis=1) <= R + .9]
    dist = np.full(dims.prod(), np.inf)
    base = np.round((S - lo) / h).astype(int)
    for i0 in range(0, len(offs), 16):
        o = offs[i0:i0 + 16]
        idx = (base[:, None, :] + o[None]).reshape(-1, 3)
        ok = ((idx >= 0) & (idx < dims)).all(1)
        idx = idx[ok]
        d = np.linalg.norm(lo + idx * h - np.repeat(S, len(o), 0)[ok], axis=1)
        np.minimum.at(dist, np.ravel_multi_index(idx.T, dims), d)
    dist = dist.reshape(dims)
    nodes = lo + np.stack(np.meshgrid(*[np.arange(n) for n in dims], indexing="ij"), -1) * h
    allowed = (keep(nodes.reshape(-1, 3)) > 0).reshape(dims)
    band = dist <= off
    # (what the outside reaches without crossing the band or the opening's cut: the rest is enclosed, solid)
    free = ~band & allowed
    out = np.zeros(dims, bool)
    out[0], out[-1], out[:, 0], out[:, -1], out[:, :, 0], out[:, :, -1] = True, True, True, True, True, True
    out &= free
    while True:
        g = out.copy()
        g[1:] |= out[:-1]; g[:-1] |= out[1:]; g[:, 1:] |= out[:, :-1]; g[:, :-1] |= out[:, 1:]; g[:, :, 1:] |= out[:, :, :-1]; g[:, :, :-1] |= out[:, :, 1:]
        g &= free
        if (g == out).all():
            break
        out = g
    f = np.where(band, dist - off, np.where(out, np.minimum(dist - off, h), -h))
    f = np.where(allowed, f, np.maximum(f, h * .5))
    return surface_nets(f, lo, h)


def surface_nets(f, lo, h):
    """The surface f = 0 of a grid of values (negative inside): a point per crossed cell at the mean of its edges' crossings, a quad
    per crossed grid edge. (points, triangles) wound outward."""
    nx, ny, nz = f.shape
    corners = np.array([(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)])
    edges_ = [(a, b) for a in range(8) for b in range(a + 1, 8) if np.abs(corners[a] - corners[b]).sum() == 1]
    cs = [f[i:nx - 1 + i, j:ny - 1 + j, k:nz - 1 + k] for i, j, k in corners]
    inside = np.stack([c < 0 for c in cs])
    mixed = inside.any(0) & ~inside.all(0)
    cell = np.argwhere(mixed)
    vid = -np.ones(mixed.shape, int)
    vid[mixed] = np.arange(len(cell))
    acc, cnt = np.zeros((len(cell), 3)), np.zeros(len(cell))
    for a, b in edges_:
        fa, fb = cs[a][mixed], cs[b][mixed]
        m = (fa < 0) != (fb < 0)
        t = fa[m] / (fa[m] - fb[m])
        acc[m] += corners[a] + t[:, None] * (corners[b] - corners[a])
        cnt[m] += 1
    V = lo + (cell + acc / cnt[:, None]) * h
    Q = []
    for ax in range(3):
        o1, o2 = [d for d in range(3) if d != ax]
        sl0 = [slice(None)] * 3
        sl1 = [slice(None)] * 3
        sl0[ax], sl1[ax] = slice(0, -1), slice(1, None)
        a_, b_ = f[tuple(sl0)] < 0, f[tuple(sl1)] < 0
        cr = np.argwhere(a_ != b_)
        inner = a_[tuple(cr.T)]
        ok = (cr[:, o1] > 0) & (cr[:, o2] > 0) & (cr[:, o1] < f.shape[o1] - 1) & (cr[:, o2] < f.shape[o2] - 1)
        cr, inner = cr[ok], inner[ok]

        def at(d1, d2):
            c = cr.copy()
            c[:, o1] -= d1
            c[:, o2] -= d2
            return vid[tuple(c.T)]
        q = np.c_[at(1, 1), at(0, 1), at(0, 0), at(1, 0)]
        # (wound so the quad faces from the inside node to the outside one)
        good = (q >= 0).all(1)
        q, inner = q[good], inner[good]
        nq = np.cross(V[q[:, 2]] - V[q[:, 0]], V[q[:, 3]] - V[q[:, 1]])[:, ax]
        flip = (nq > 0) != inner
        q[flip] = q[flip][:, ::-1]
        Q.append(q)
    Q = np.vstack(Q)
    T = np.r_[Q[:, [0, 1, 2]], Q[:, [0, 2, 3]]]
    # (the grid's steps smoothed away without shrinking it: Taubin's two steps)
    E = edges(T)
    for _ in range(4):
        V = V + .5 * (smooth(V, E, 1) - V)
        V = V - .53 * (smooth(V, E, 1) - V)
    return V, T


def collapsed(P, T, tris, name):
    """(P, T) collapsed to about `tris` triangles by Blender (`collapse`), in the work folder (`WORK`)."""
    os.makedirs(f"{WORK}/gauntlets", exist_ok=True)
    src, dec = f"{WORK}/gauntlets/{name}.glb", f"{WORK}/gauntlets/{name}_dec.glb"
    from PIL import Image
    bio = io.BytesIO()
    Image.new("RGB", (4, 4), (128, 128, 128)).save(bio, "PNG")
    write_plain(src, P, T, np.zeros((len(P), 2)), bio.getvalue())
    collapse(src, dec, tris, free=True)
    g = mb.Glb(dec)
    pr = g.j["meshes"][0]["primitives"][0]
    return g.acc(pr["attributes"]["POSITION"]).astype(float), g.acc(pr["indices"]).reshape(-1, 3)


def cuff_ring(body, s, pts, H):
    """The gauntlet's cuff: a flared band round the wrist from just over the hand up `CUFF_UP` of the arm, its rim rolled outward;
    outside and inside (it is open at the top): (points, triangles)."""
    w, u, back, side = hand_frame(body, s)
    sc = H / 1.75
    n, rows = 18, 5
    t = body.cuff(pts)
    P, T = [], []
    ts = np.linspace(.006 * H, -CUFF_UP * H, rows)
    for k, tk in enumerate(ts):
        band = np.abs(t - tk) < .012 * H
        q = pts[band] if band.sum() > 8 else pts[np.argsort(np.abs(t - tk))[:12]]
        c = q.mean(0)
        d = q - c
        a = np.arctan2(d @ side, d @ back)
        r = np.hypot(d @ side, d @ back)
        f = k / (rows - 1)
        for i in range(n):
            ang = 2 * np.pi * i / n
            near = np.abs(np.angle(np.exp(1j * (a - ang)))) < np.pi / n * 1.6
            rr = (r[near].max() if near.any() else r.max()) + (GLOVE_OFF + CUFF_FLARE * f ** 1.5) * sc
            P.append(c + rr * (np.cos(ang) * back + np.sin(ang) * side))
    P = np.array(P)
    for k in range(rows - 1):
        for i in range(n):
            a, b = k * n + i, k * n + (i + 1) % n
            c_, d_ = a + n, b + n
            T += [[a, c_, d_], [a, d_, b]]
    T = np.array(T)
    # (wound to face out from the arm's line)
    C = P[T].mean(1)
    nrm = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    rad = C - w - np.outer((C - w) @ u, u)
    if (nrm * rad).sum() < 0:
        T = T[:, ::-1]
    # (the inside, a little in, wound the other way: seen into the open top it isn't missing)
    cen = np.repeat(np.array([P[k * n:(k + 1) * n].mean(0) for k in range(rows)]), n, 0)
    Pi = P + mb.unit(cen - P) * .0015 * sc
    return np.r_[P, Pi], np.r_[T, T[:, ::-1] + len(P)]


def gauntlet(body, s, H):
    """One plate gauntlet: the body's own hand past the cuff line (the fist as the rig holds it: its fingers have no bones of their own)
    as a shell `GLOVE_OFF` over it, the back of the hand a little further (`GLOVE_BACK`) so it reads as one plate; and its cuff
    (`cuff_ring`). (points, triangles, the body's point each of the hand's points is over: -1 on the cuff)."""
    sc = H / 1.75
    C = body.P[body.T].mean(1)
    z = body.tri_zone()
    side_m = (C[:, 0] >= 0) == (s == "Left")
    hand = np.isin(z, [mb.ZONES.index("fore"), mb.ZONES.index("hand")]) & (body.cuff(C) > -.004 * H) & side_m
    used = np.unique(body.T[hand])
    idx = -np.ones(len(body.P), int)
    idx[used] = np.arange(len(used))
    P, T = body.P[used], idx[body.T[hand]]
    w, u, back, side = hand_frame(body, s)
    # (a solid round the fist: an offset along the skin's normals sank into a thin folded thumb and across a finger curled over the
    # palm, and showed them)
    cut = .004 * H
    Qc, Tc = solid_shell(P, T, GLOVE_OFF * sc, GLOVE_GRID * sc, lambda X: body.cuff(X) + cut)
    Qc, Tc = collapsed(Qc, Tc, GLOVE_TRIS, f"{body.bid}_{s}")
    # (the back of the hand and the knuckles stand further out than the fingers' fronts)
    dorsal = np.clip(mb.unit(Qc - w - np.outer((Qc - w) @ u, u)) @ back, 0, 1)
    Qc = Qc + mb.unit(mb.vertex_normals(Qc, Tc)) * (GLOVE_BACK * sc * dorsal)[:, None]
    # (each point moves as the skin it lies over)
    over_c = np.array([np.argmin(np.linalg.norm(P - x, axis=1)) for x in Qc])
    pts = body.P[np.isin(body.zone, [mb.ZONES.index("fore"), mb.ZONES.index("hand")]) & ((body.P[:, 0] >= 0) == (s == "Left"))]
    Pr, Tr = cuff_ring(body, s, pts, H)
    # (the shell wound to face out: the side most of it faces from the hand's middle)
    mid = Qc.mean(0)
    nrm = np.cross(Qc[Tc[:, 1]] - Qc[Tc[:, 0]], Qc[Tc[:, 2]] - Qc[Tc[:, 0]])
    if (nrm * (Qc[Tc].mean(1) - mid)).sum() < 0:
        Tc = Tc[:, ::-1]
    return np.r_[Qc, Pr], np.r_[Tc, Tr + len(Qc)], np.r_[used[over_c], -np.ones(len(Pr), int)]


def steel_uv(Pg, body, s, P, UV, lab, soft, picture):
    """Texture coordinates for a gauntlet's points on the vambrace's own steel (`s`'s forearm plate): by the angle round the arm and the
    place along the hand, so the gauntlet has the plates' picture, not a plain swatch."""
    m = (lab == s + "ForeArm") & ~soft
    if m.sum() < 10:
        m = np.isin(lab, [s + "ForeArm", s + "Arm"])
    # (only its plain steel: the lighter half of its points, not the straps' and the mail's dark texels)
    lum = sample(picture, UV[m]).mean(1)
    m[np.where(m)[0][lum < np.median(lum)]] = False
    # (a patch of plain steel round the vambrace's quietest light texel, the gauntlet's places laid out over it)
    a = np.asarray(picture.convert("L"), float)
    from PIL import Image, ImageFilter
    var = np.asarray(Image.fromarray(np.clip(np.abs(a - np.asarray(Image.fromarray(a.astype(np.uint8)).filter(ImageFilter.BoxBlur(6)), float)) * 4, 0, 255).astype(np.uint8)).filter(ImageFilter.BoxBlur(12)), float)
    h, wd = a.shape
    uv = UV[m]
    px = np.c_[np.clip(uv[:, 0] % 1 * (wd - 1), 0, wd - 1), np.clip(uv[:, 1] % 1 * (h - 1), 0, h - 1)].astype(int)
    centre = uv[np.argmin(var[px[:, 1], px[:, 0]])]
    w, u, back, side = hand_frame(body, s)
    e = body.joint(f"{s}ForeArm")

    def coords(X, a0, a1):
        d = X - a0
        L = np.linalg.norm(a1 - a0)
        t = d @ u / max(L, 1e-9)
        return np.c_[np.arctan2(d @ side, d @ back), t]
    cg = coords(Pg, w, w + u * .1)
    t = (cg[:, 1] - cg[:, 1].min()) / max(np.ptp(cg[:, 1]), 1e-9)
    return centre + np.c_[np.cos(cg[:, 0]), t * 2 - 1 + np.sin(cg[:, 0]) * .3] * STEEL_PATCH


def glove(body, P, UV, lab, soft, picture):
    """The gauntlets (`gauntlet`, one a hand) weighted as the skin under them (the cuff as the nearest hand's and forearm's points), on
    the vambraces' steel: (P, N, T, full weights, UV)."""
    H = body.height()
    Ps, Ts, Ws, UVs = [], [], [], []
    Wb = full_weights(body)
    z = np.isin(body.zone, [mb.ZONES.index("fore"), mb.ZONES.index("hand")])
    for s in ("Left", "Right"):
        Pg, Tg, over = gauntlet(body, s, H)
        m = z & ((body.P[:, 0] >= 0) == (s == "Left"))
        k, _ = nearest(Pg, body.P[m])
        # (the hand's shell moves as the skin it lies over: the nearest point of a curled finger's front is often the palm's)
        Wg = np.where((over >= 0)[:, None], Wb[np.maximum(over, 0)], Wb[m][k])
        Ts.append(Tg + sum(len(x) for x in Ps))
        Ps.append(Pg)
        Ws.append(Wg)
        UVs.append(steel_uv(Pg, body, s, P, UV, lab, soft, picture))
    Pg, Tg, Wg, UVg = np.vstack(Ps), np.vstack(Ts), np.vstack(Ws), np.vstack(UVs)
    return Pg, mb.vertex_normals(Pg, Tg), Tg, Wg, UVg


def write(path, body, name, P, T, Wf, UV, jpg, src, picture):
    """The outfit's file: the armour (its picture above the strip, the shade baked as a grey, `one_steel`) and the gauntlets on the
    vambraces' steel, shaded alike."""
    import garments
    H = body.height()
    Pg, Ng, Tg, Wg, UVg = glove(body, P, UV, src.label, src.soft, picture)
    N = mb.unit(mb.vertex_normals(P, T))
    shade = garments.baked_shade(np.r_[P, Pg], np.r_[T, Tg + len(P)], body.P, H, np.r_[N, Ng])
    grey = SHADE[0] + (SHADE[1] - SHADE[0]) * shade
    k, ref = one_steel(UV, src, picture)
    grey[:len(P)] *= k
    # (the gauntlets as dark as the cuirass too: their patch is the vambrace's lightest steel)
    grey[len(P):] *= np.clip(ref / max(np.median(sample(picture, UVg).mean(1)), 1), *ONE_STEEL) * GLOVE_DIM
    Pa, Ta, Na, Wa = np.r_[P, Pg], np.r_[T, Tg + len(P)], np.r_[N, Ng], np.r_[Wf, Wg]
    UVa = MF.uv_into(np.r_[UV, UVg])
    J, W = top4(Wa)
    n = mb.write_piece(path, body, name, Pa, Na, Ta, J, W, C=np.clip(grey, 0, 1), UV=UVa, image=jpg, mime="image/jpeg")
    return len(Ta), len(Pa), n


def one_steel(UV, src, picture):
    """A grey per point that makes every plate's steel as light as the cuirass's: Meshy painted the greaves and sabatons (and some
    arm plates) lighter, and they read as another metal. Each group's middle lightness (its plates' points, not mail or leather)
    against the cuirass's, within `ONE_STEEL`, smoothed across the seams between groups. (greys, the cuirass's middle lightness)"""
    lum = sample(picture, UV).mean(1)
    plate = ~src.soft
    groups = {"torso": ("Spine", "Spine01", "Spine02", "neck", "Hips"), "legs": ("UpLeg", "Leg", "Poleyn"), "feet": ("Foot", "ToeBase"),
              "arms": ("Arm", "ForeArm", "Couter", "Pauldron", "Hand")}
    of = np.full(len(UV), "", dtype=object)
    for g, ends in groups.items():
        of[np.array([str(x).endswith(ends) for x in src.label])] = g
    ref = np.median(lum[plate & (of == "torso")])
    k = np.ones(len(UV))
    for g in groups:
        m = plate & (of == g)
        if g != "torso" and m.sum() > 20:
            k[of == g] = np.clip(ref / max(np.median(lum[m]), 1), *ONE_STEEL)
    return src.tie(smooth(k[:, None], src.E, 3)[:, 0]), ref


def piece_def(bid, style=STYLE):
    """The outfit's model definition (as `garments.build_all` writes one): a fixed-colour piece (the picture is a photograph of steel and
    leather; no colour feature)."""
    spec = B.BODIES[bid]
    p = spec["ids"][1]
    name = f"{p}_{style}"
    return dict(id=name, name=f"{style.replace('_', ' ').capitalize()} ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"],
                features=[], part=dict(slot="outfit", style=style))


def source_of(bid, style=STYLE):
    """Where the fitted file of `style` on body `bid` comes from: $KIT_ARMOUR (a `meshyarmour.py --out` folder), else the starter
    library's when it has the bytes the kit's manifest names for it (the armour itself, from an outside service, isn't in the repository)."""
    p = B.BODIES[bid]["ids"][1]
    rel = f"models/{p}_{style}.glb"
    store = os.environ.get("KIT_ARMOUR")
    if store:
        if not os.path.exists(f"{store}/{rel}"):
            raise SystemExit(f"{rel} isn't in KIT_ARMOUR ({store}): fit the armour with meshyarmour.py (scripts/art/kit/README.md)")
        return f"{store}/{rel}"
    man = f"{HERE}/manifest.json"
    was = json.load(open(man))["files"].get(rel, {}) if os.path.exists(man) else {}
    c = os.path.normpath(f"{HERE}/../../../assets/starter_library/{rel}")
    if was.get("armour") and kitlib.stored_as(c, was):
        return kitlib.embedded(c)
    raise SystemExit(f"{rel} is fitted from a Meshy armour (meshyarmour.py), and the starter library's file isn't the manifest's: set KIT_ARMOUR "
                     "to the folder meshyarmour.py wrote")


def take(bid, style, path):
    """The fitted file of `style` on body `bid` put at `path` (`source_of`)."""
    import shutil
    src = source_of(bid, style)
    if os.path.abspath(src) != os.path.abspath(path):
        shutil.copyfile(src, path)


def fitted_points(bid, style=STYLE):
    """The points of the fitted file (at rest): what the cloak and long hair are fitted round."""
    g = mb.Glb(source_of(bid, style))
    return np.vstack([g.acc(pr["attributes"]["POSITION"]) for m in g.j["meshes"] for pr in m["primitives"]])


def main():
    args = sys.argv[1:]
    if not args or "--out" not in args:
        raise SystemExit(__doc__)
    opt = {k: args[args.index(k) + 1] for k in ("--out", "--style", "--tris", "--work") if k in args}
    rest = [a for k, a in enumerate(args) if not a.startswith("--") and (k == 0 or args[k - 1] not in opt)]
    armour, wanted = rest[0], rest[1:] or list(B.BODIES)
    out, style, tris = opt["--out"], opt.get("--style", STYLE), int(opt.get("--tris", TRIS))
    os.makedirs(f"{out}/models", exist_ok=True)
    work = opt.get("--work") or tempfile.mkdtemp(prefix="meshyarmour-")
    os.makedirs(work, exist_ok=True)
    global WORK
    WORK = work
    human, _ = MF.prepare("human_m")
    human.bid = "human_m"
    print("the armour", flush=True)
    P, UV, T, pic, full, palette, facts = prepare(armour, human, work, tris)
    print(f"  {facts}", flush=True)
    src = Source(human, P, UV, T, pic)
    rad_h = Radii(human)
    jpg = mb.image_bytes(full, "JPEG", quality=90, subsampling=0)
    path_json = f"{out}/meshyarmour.json"
    state = json.load(open(path_json)) if os.path.exists(path_json) else {}
    state["armour"] = dict(facts, file=os.path.basename(armour), style=style, flipped=src.flipped, soft=float(src.soft.mean()))
    for bid in wanted:
        body, _ = MF.prepare(bid)
        body.bid = bid
        Pf, Wf, f = fit(src, rad_h, body)
        name = f"{B.BODIES[bid]['ids'][1]}_{style}"
        nt, nv, n = write(f"{out}/models/{name}.glb", body, name, Pf, src.T, Wf, src.UV, jpg, src, pic)
        f.update(triangles=nt, vertices=nv, bytes=n)
        print(f"{bid}: models/{name}.glb {nt} triangles, {n // 1024} KB; body out >1 cm {f['out_1cm'] * 100:.1f} %, turned over {f['turned'] * 100:.2f} %", flush=True)
        state[bid] = dict(f, definition=piece_def(bid, style))
        json.dump(state, open(path_json, "w"), indent=1)


if __name__ == "__main__":
    main()
