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
import meshbody as mb  # noqa: E402
import meshfigures as MF  # noqa: E402

STYLE = "plate_armor"
TRIS = 6300              # the armour collapsed to this many triangles (the kit's plate had 6,100 to 6,900; outfits 4.5 to 7.5 thousand)
GLOVE_OFF = .004         # a gauntlet over the fist
CUFF_UP = .035           # the gauntlet's cuff reaches this far up the forearm past the body's cuff line (parts of the height)
CUFF_FLARE = .006        # and stands off it by this much more at its top (model units at a 1.75 body)
GAP = .004               # what the armour keeps over the body after the push
SLACK = .006             # how far the hidden body may come through the armour before it is pushed out (it is never drawn)
PUSH_CAP = .015          # the most a push round moves a point
PUSH_ROUNDS = 4
PUSH_TOTAL = .025         # the most a push moves a point in all
TOE_ROOM = .012          # the sabaton beyond the toes and the heel (parts of the height)
HANG = .3                # below the chest's fullest the breastplate falls back at most this much per unit down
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
    # (a collapse of the same cut with the same count, kept in the work folder, is taken again: Blender is the slow step)
    import hashlib
    key = hashlib.sha256(open(cut, "rb").read() + str(tris).encode() + open(f"{HERE}/meshyarmour_bl.py", "rb").read()).hexdigest()
    if not (os.path.exists(dec) and os.path.exists(dec + ".key") and open(dec + ".key").read() == key):
        bl = os.environ.get("BLENDER", "blender")
        r = subprocess.run([bl, "-b", "--factory-startup", "--disable-autoexec", "-P", f"{HERE}/meshyarmour_bl.py", "--", cut, dec, str(tris)],
                           capture_output=True, text=True)
        if r.returncode or not os.path.exists(dec):
            raise SystemExit(f"Blender failed:\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
        print("  " + next((ln for ln in r.stdout.splitlines() if ln.startswith("DECIMATED")), "decimated"), flush=True)
        open(dec + ".key", "w").write(key)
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
    dy = np.maximum(line + COLLAR_RISE * H - Q[:, 1], 0)
    a = ang(Q)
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


STEPS = ("straighten", "feet", "collar", "hang", "push", "unfold", "ground")


def fit(src, rad_h, body, steps=STEPS):
    """The armour of `src` (on the human man) on `body`: (points, full weights, numbers). `steps`: the mends to make (all of them; fewer
    to look at what each does)."""
    H = body.height()
    hid, neck = hidden_points(body)
    inside = hid | neck
    rad_t = Radii(body)
    P = wrap(src, rad_h, rad_t)
    plates = set(np.unique(src.label))
    if B.BODIES[body.bid]["female"]:
        plates -= {"Spine", "Spine01", "Spine02", "neck"}
    if "straighten" in steps:
        P = straighten(src, P, plates)
    if "feet" in steps:
        P = smooth_feet(P, src.label, src.E, src.tie)
        P = lengthen_feet(P, src.label, body, hid)
    if "collar" in steps:
        P = seal_collar(P, src, body)
    if "hang" in steps:
        P = hang(P, src.T, src.label, body, src.E, src.tie)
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


def icosphere(level):
    """A unit sphere of triangles (an icosahedron split `level` times): (points, triangles)."""
    t = (1 + 5 ** .5) / 2
    V = [(-1, t, 0), (1, t, 0), (-1, -t, 0), (1, -t, 0), (0, -1, t), (0, 1, t), (0, -1, -t), (0, 1, -t), (t, 0, -1), (t, 0, 1), (-t, 0, -1), (-t, 0, 1)]
    F_ = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2),
          (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
    V = [np.array(v, float) / np.linalg.norm(v) for v in V]
    for _ in range(level):
        mid, F2 = {}, []

        def m(i, j):
            k = (min(i, j), max(i, j))
            if k not in mid:
                v = V[i] + V[j]
                V.append(v / np.linalg.norm(v))
                mid[k] = len(V) - 1
            return mid[k]
        for a_, b_, c_ in F_:
            ab, bc, ca = m(a_, b_), m(b_, c_), m(c_, a_)
            F2 += [(a_, ab, ca), (b_, bc, ab), (c_, ca, bc), (ab, bc, ca)]
        F_ = F2
    return np.array(V), np.array(F_)


def gauntlet(pts, level=2):
    """A closed shell round the fist and the wrist (`pts`: the hand's points past the cuff line and a little above it): their convex hull
    (the half-spaces of 642 directions; each point of a sphere round their middle moved to where its ray leaves them), `GLOVE_OFF` out. It
    covers the fist wherever its fingers curl (a shell grown from the skin left their fronts bare) and reads as a steel gauntlet at the
    game's size. (points, triangles)."""
    c = pts.mean(0)
    D, Tq = icosphere(level)
    Dh, _ = icosphere(3)
    h = (pts - c) @ Dh.T
    h = h.max(0) + GLOVE_OFF
    cos = D @ Dh.T
    rho = np.where(cos > 1e-6, h[None] / np.maximum(cos, 1e-6), np.inf).min(1)
    return c + D * rho[:, None], Tq


def glove(body, palette):
    """The gauntlets (`gauntlet`, one a hand) over the body's fists and a stretch of the wrist above the cuff line, weighted as the nearest
    hand's points: (P, N, T, full weights, UV) in the steel's swatch."""
    import garments
    H = body.height()
    z = body.zone
    hand = np.isin(z, [mb.ZONES.index("fore"), mb.ZONES.index("hand")]) & (body.cuff(body.P) > -CUFF_UP * H)
    Ps, Ts, Ws = [], [], []
    Wb = full_weights(body)
    for s in ("Left", "Right"):
        m = hand & ((body.P[:, 0] >= 0) == (s == "Left"))
        Pg, Tg = gauntlet(body.P[m])
        k, _ = nearest(Pg, body.P[m])
        W = Wb[m][k]
        Ts.append(Tg + sum(len(x) for x in Ps))
        Ps.append(Pg)
        Ws.append(W)
    Pg, Tg, Wg = np.vstack(Ps), np.vstack(Ts), np.vstack(Ws)
    Ng = mb.vertex_normals(Pg, Tg)
    shade = garments.baked_shade(Pg, Tg, body.P, H, Ng)
    UV = np.array([palette.uv(palette.colours[0], v) for v in shade])
    return Pg, Ng, Tg, Wg, UV


def write(path, body, name, P, T, Wf, UV, jpg, palette):
    """The outfit's file: the armour (its picture above the strip, the shade baked as a grey) and the gloves (the metal's swatch)."""
    import garments
    H = body.height()
    Pg, Ng, Tg, Wg, UVg = glove(body, palette)
    N = mb.unit(mb.vertex_normals(P, T))
    shade = garments.baked_shade(np.r_[P, Pg], np.r_[T, Tg + len(P)], body.P, H, np.r_[N, Ng])
    grey = SHADE[0] + (SHADE[1] - SHADE[0]) * shade
    grey[len(P):] = 1.0
    Pa, Ta, Na, Wa = np.r_[P, Pg], np.r_[T, Tg + len(P)], np.r_[N, Ng], np.r_[Wf, Wg]
    UVa = np.r_[MF.uv_into(UV), UVg]
    J, W = top4(Wa)
    n = mb.write_piece(path, body, name, Pa, Na, Ta, J, W, C=grey, UV=UVa, image=jpg, mime="image/jpeg")
    return len(Ta), len(Pa), n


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
    import hashlib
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
    if was.get("armour") and os.path.exists(c) and hashlib.sha256(open(c, "rb").read()).hexdigest() == was.get("sha256"):
        return c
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
        nt, nv, n = write(f"{out}/models/{name}.glb", body, name, Pf, src.T, Wf, src.UV, jpg, palette)
        f.update(triangles=nt, vertices=nv, bytes=n)
        print(f"{bid}: models/{name}.glb {nt} triangles, {n // 1024} KB; body out >1 cm {f['out_1cm'] * 100:.1f} %, turned over {f['turned'] * 100:.2f} %", flush=True)
        state[bid] = dict(f, definition=piece_def(bid, style))
        json.dump(state, open(path_json, "w"), indent=1)


if __name__ == "__main__":
    main()
