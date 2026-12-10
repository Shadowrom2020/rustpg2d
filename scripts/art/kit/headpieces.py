"""Hair, beards and headwear made for a mesh body's own head (`meshbody.py`): the kit's styles (kit.HAIR_STYLES, BEARDS, HEADWEAR), each
fitted to that head rather than to the kit's, so the next body gets them without new code.

- **On the scalp**: a style's region of the head is found by a line round it (the hairline: low at the nape, at the ears' tops at the
  sides, at the forehead in front; a beard's below the cheekbones and round the mouth; a helmet's lower than hair), the head's triangles
  inside it are cut along that line and lifted along the smoothed normals by the style's thickness (more on the crown), and a rim joins the
  edge to the skin: no bare temples, the shell follows that head exactly.
- **Hanging parts** (long hair, a long beard, a hood's cape) are sheets over the body's slices (`garments.sheet`), each point weighted to
  the skin nearest it, so they follow the neck and the shoulders.
- **Parts of their own** (a ponytail, a bun, a hat's brim and crown, a chef's hat, a wizard's cone) are turned shapes on the head bone.
Hair and beards are plain colours (the hair feature: its shade replaced by the chosen colour); headwear hides the hair (`hides`)."""
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import figure as F  # noqa: E402
import garments as G  # noqa: E402
import meshbody as mb  # noqa: E402

HAIR = F.rgb(F.HAIR)
HAIR_DARK = (62, 39, 22)
HAIR_STYLES = ("short", "long", "ponytail", "bun", "mohawk")
BEARDS = ("short", "long")
HEADWEAR = ("helmet", "hood", "straw_hat", "chef_hat", "wizard_hat")


class Head:
    """The head of a body: its centre, its height marks (shares of the standing height), and its triangles."""

    def __init__(self, body):
        self.b = body
        # (a race's head larger or smaller for its height than the human's: its pieces sized by its head, `meshprep.head_prep`)
        self.H = body.height() * getattr(body, "head_k", 1.0)
        H = self.H
        P = body.P[body.in_zones("head")]
        self.top = P[:, 1].max()
        self.cz = (P[:, 2].max() + P[:, 2].min()) / 2 - .005 * H
        self.cy = self.top - .065 * H
        self.Ns = G.smooth_normals(body)

    def azimuth(self, P):
        """Degrees round the head from the front (0) to the back (180)."""
        return np.degrees(np.arctan2(np.abs(P[:, 0]), P[:, 2] - self.cz))

    def line(self, front, side, back, P):
        """A height round the head, eased from the front through the sides to the back (shares below the crown)."""
        a = self.azimuth(P) / 180
        h = np.where(a < .5, front + (side - front) * (a / .5) ** 1.5,
                     side + (back - side) * np.clip((a - .5) / .5, 0, 1) ** 1.2)
        return self.top - h * self.H

    def region(self, front, side, back, where=None, cut=True):
        """Cuts the head along a line and returns its triangles above it."""
        b = self.b
        f = lambda P: P[:, 1] - self.line(front, side, back, P)  # noqa: E731
        zone = b.in_zones("head") if where is None else where
        if cut:
            b.cut(f, zone)
            self.Ns = G.smooth_normals(b)
        C = b.P[b.T].mean(1)
        z = b.tri_zone()
        return (z == mb.ZONES.index("head")) & (f(C) > 0)


def shell(head, tris, lift, colour, rim=HAIR_DARK):
    """Head triangles `tris` lifted by `lift` (a number or a function of the rest positions), welded, a rim down to the skin on open edges.
    Returns a piece (P, T, J, W, colour per triangle)."""
    b = head.b
    if getattr(b, "ear_test", None) is not None:
        # (pointed ears stand out through hair and headwear: their triangles are left out, the rim closes round them)
        tris = tris & (b.ear_test(b.P[b.T].reshape(-1, 3)).reshape(-1, 3).sum(1) < 2)
    wd = b.weld
    T = wd[b.T[tris]]
    used = np.unique(T)
    idx = -np.ones(len(b.P), int)
    idx[used] = np.arange(len(used))
    T2 = idx[T]
    base = b.P[used]
    N = head.Ns[used]
    L = lift(base) if callable(lift) else np.full(len(used), lift)
    Q = base + N * L[:, None]
    e = np.r_[T2[:, [0, 1]], T2[:, [1, 2]], T2[:, [2, 0]]]
    es = np.sort(e, 1)
    uniq, cnt = np.unique(es, axis=0, return_counts=True)
    border = {tuple(x) for x in uniq[cnt == 1]}
    n0 = len(Q)
    inner = base + N * .001
    rimT = []
    for a, c in e:
        if (min(a, c), max(a, c)) in border:
            rimT += [[c, a, n0 + a], [c, n0 + a, n0 + c]]
    P = np.r_[Q, inner]
    Tall = np.r_[T2, np.array(rimT, int).reshape(-1, 3)]
    cols = np.array([colour] * len(T2) + [rim or colour] * len(rimT), dtype=object)
    keep = np.unique(Tall)
    remap = -np.ones(len(P), int)
    remap[keep] = np.arange(len(keep))
    src = np.r_[used, used]
    return P[keep], remap[Tall], b.J[src[keep]], b.W[src[keep]], cols


def head_bone(b):
    """Weights of the head bone alone (as a body vertex of the crown has them)."""
    j = b.jnames.index("Head")
    J = np.array([j, 0, 0, 0])
    W = np.array([1.0, 0, 0, 0])
    return J, W


def turned(profile, centre, n=24, colour=None, b=None, closed_top=True):
    """A shape turned round the vertical through `centre`: profile [(radius, height)] from the bottom up (heights over centre's y), on the
    head bone. Returns a piece."""
    ang = np.arange(n) * 2 * np.pi / n
    rows = len(profile)
    P = []
    for r, h in profile:
        P += [[centre[0] + r * np.cos(a), centre[1] + h, centre[2] + r * np.sin(a)] for a in ang]
    P = np.array(P)
    T = []
    for i in range(rows - 1):
        for k in range(n):
            a, c = i * n + k, i * n + (k + 1) % n
            T += [[a, c, a + n], [c, c + n, a + n]]
    # caps
    for which, row in (("bottom", 0), ("top", rows - 1)):
        if profile[row][0] > 1e-6 and (which == "bottom" or closed_top):
            ci = len(P)
            P = np.r_[P, [[centre[0], centre[1] + profile[row][1], centre[2]]]]
            for k in range(n):
                a, c = row * n + k, row * n + (k + 1) % n
                T += [[a, ci, c]] if which == "bottom" else [[a, c, ci]]
    T = np.array(T)
    N = mb.vertex_normals(P, T)
    if ((P - np.array(centre)) * N).sum() < 0:
        T = T[:, [0, 2, 1]]
    J, W = head_bone(b)
    return P, T, np.repeat(J[None], len(P), 0), np.repeat(W[None], len(P), 0), np.array([colour] * len(T), dtype=object)


def ball(centre, radius, b, colour, n=14, squash=(1, 1, 1)):
    prof = [(radius * np.sin(t) * squash[0], -radius * np.cos(t) * squash[1]) for t in np.linspace(.05, np.pi - .05, n)]
    return turned(prof, centre, n=18, colour=colour, b=b)


def tube(points, radius, b, colour, n=10):
    """A tube along `points` (radius per point), weighted to the skin nearest each ring (a ponytail follows the neck)."""
    points = np.asarray(points, float)
    radius = np.broadcast_to(radius, (len(points),))
    P, Wr, Jr = [], [], []
    for i, p in enumerate(points):
        d = points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]
        d = mb.unit(d)
        x = mb.unit(np.cross(d, [0, 0, 1.0]) if abs(d[2]) < .9 else np.cross(d, [1.0, 0, 0]))
        y = np.cross(d, x)
        for a in np.arange(n) * 2 * np.pi / n:
            P.append(p + radius[i] * (np.cos(a) * x + np.sin(a) * y))
    P = np.array(P)
    T = []
    for i in range(len(points) - 1):
        for k in range(n):
            a, c = i * n + k, i * n + (k + 1) % n
            T += [[a, a + n, c], [c, a + n, c + n]]
    ci = len(P)
    P = np.r_[P, [points[-1] + mb.unit(points[-1] - points[-2]) * radius[-1] * .5]]
    last = (len(points) - 1) * n
    T += [[last + k, ci, last + (k + 1) % n] for k in range(n)]
    T = np.array(T)
    N = mb.vertex_normals(P, T)
    cen = np.r_[np.repeat(points, n, 0), points[-1:]]
    if ((P - cen) * N).sum() < 0:
        T = T[:, [0, 2, 1]]
    J, W = nearest_weights(b, P, head_share=np.r_[np.repeat(np.linspace(1, .3, len(points)), n), .3])
    return P, T, J, W, np.array([colour] * len(T), dtype=object)


def nearest_weights(b, P, head_share=None):
    """Each point's weights: the skin nearest it (head and chest), with `head_share` of the head bone mixed in."""
    cand = np.where(b.in_zones("head", "chest"))[0]
    hj = b.jnames.index("Head")
    Wf = np.zeros((len(P), len(b.jnames)))
    for i, p in enumerate(P):
        d = np.linalg.norm(b.P[cand] - p, axis=1)
        o = np.argsort(d)[:6]
        iw = 1 / (d[o] + .005) ** 2
        for v, f in zip(cand[o], iw / iw.sum()):
            for c in range(4):
                Wf[i, b.J[v, c]] += b.W[v, c] * f
        if head_share is not None:
            Wf[i] = Wf[i] * (1 - head_share[i])
            Wf[i, hj] += head_share[i]
    top = np.argsort(-Wf, 1)[:, :4]
    W4 = np.take_along_axis(Wf, top, 1)
    return top, W4 / W4.sum(1, keepdims=True)


# ---------------------------------------------------------------- the styles
def crown_lift(head, base, top_extra):
    """Thicker on the crown than at the hairline."""
    return lambda P: base + top_extra * np.clip((P[:, 1] - (head.top - .07 * head.H)) / (.07 * head.H), 0, 1)


def hair(head, style, female):
    H = head.H
    pieces = []
    if style == "mohawk":
        tris = head.region(.035, .1, .16)
        C = head.b.P[head.b.T].mean(1)
        tris &= np.abs(C[:, 0]) < .016 * H
        pieces.append(shell(head, tris, lambda P: .004 * H + .03 * H * np.clip(1 - np.abs(P[:, 0]) / (.016 * H), 0, 1) ** .7
                            * np.clip((P[:, 1] - (head.top - .1 * H)) / (.04 * H), 0, 1), HAIR))
        return pieces
    # (the hairline: at the forehead in front, down to the ears' tops at the sides, to the nape behind)
    tris = head.region(.036 if not female else .038, .072, .118)
    pieces.append(shell(head, tris, crown_lift(head, .006 * H if style == "short" else .008 * H, .006 * H), HAIR))
    b = head.b
    back_z = b.P[b.in_zones("head"), 2].min()
    # (what hangs below the neck lies over the widest back an outfit has: the plate's backplate and gorget, `garments.widest_back`)
    back = G.widest_back(head.src, head.female)
    if style == "long":
        pieces += G.sheet(b, head.top - .1 * H, head.top - (.3 if female else .26) * H, .03 * H, sectors=[(118, 242)], zones=("head", "chest"), bridge_to="Spine",
                          colour=HAIR, hem=None, crotch_y=-1, folds=5, fold_amp=.07, thick=.022, ragged=.025, lift_top=.008 * H, around=back)
    elif style == "ponytail":
        start = np.array([0, head.top - .06 * H, back_z - .01 * H])
        pts = [start + np.array([0, -k * .035 * H, -.012 * H * np.sin(min(k, 3) / 3 * np.pi / 2)]) for k in range(6)]
        rad = np.linspace(.016, .008, 6) * H
        for k, q in enumerate(pts):
            # (behind the outfits' backs at its height, its own thickness and a little more off them)
            near = back[(np.abs(back[:, 1] - q[1]) < .02 * H) & (np.abs(back[:, 0]) < .05 * H)]
            if len(near):
                q[2] = min(q[2], near[:, 2].min() - rad[k] - .006 * H)
        pieces.append(tube(pts, rad, b, HAIR))
    elif style == "bun":
        c = np.array([0, head.top - .045 * H, back_z - .012 * H])
        pieces.append(ball(c, .026 * H, b, HAIR))
    return pieces


def beard(head, kind):
    H = head.H
    b = head.b
    nose = b.P[b.in_zones("head")][np.argmax(b.P[b.in_zones("head"), 2])]
    # (below the cheekbones, in front of the ears, round the mouth; the jaw's underside down to the throat)
    y_cheek = nose[1] - .004 * H
    f = lambda P: (y_cheek - .02 * H * np.clip((np.abs(P[:, 0]) - .02 * H) / (.02 * H), 0, 1)) - P[:, 1]  # noqa: E731
    front = lambda P: P[:, 2] - (head.cz - .012 * H)  # noqa: E731
    b.cut(f, b.in_zones("head"))
    b.cut(front, b.in_zones("head"))
    head.Ns = G.smooth_normals(b)
    C = b.P[b.T].mean(1)
    z = b.tri_zone()
    tris = (z == mb.ZONES.index("head")) & (f(C) > 0) & (front(C) > 0) & (C[:, 1] > nose[1] - .06 * H)
    # (the mouth left bare)
    mouth = (np.abs(C[:, 0]) < .014 * H) & (np.abs(C[:, 1] - (nose[1] - .024 * H)) < .006 * H) & (C[:, 2] > nose[2] - .03 * H)
    tris &= ~mouth
    pieces = [shell(head, tris, .006 * H, HAIR)]
    if kind == "long":
        pieces += G.sheet(b, nose[1] - .045 * H, nose[1] - .16 * H, .026 * H, sectors=[(-34, 34)], zones=("head", "chest"), bridge_to="Spine", colour=HAIR,
                          crotch_y=-1, folds=3, fold_amp=.06, thick=.024, ragged=.02, lift_top=.008 * H)
    return pieces


def headwear(head, kind):
    H = head.H
    b = head.b
    pieces = []
    metal, cloth, straw = F.rgb(F.METAL), F.rgb(F.CLOTH), F.rgb(F.STRAW)
    if kind == "helmet":
        # (a round cap down to the brow and the ears, a rim, a nose guard: not a flat cap)
        tris = head.region(.05, .085, .1)
        pieces.append(shell(head, tris, crown_lift(head, .016 * H, .008 * H), metal, rim=F.rgb(F.METAL_DARK)))
        nose = b.P[b.in_zones("head")][np.argmax(b.P[b.in_zones("head"), 2])]
        c = np.array([0, head.top - .062 * H, nose[2] - .006 * H])
        pieces.append(G.box(c, (.005 * H, .022 * H, .004 * H), np.eye(3), int(np.argmax(b.P[:, 1])), b, F.rgb(F.METAL_DARK)))
    elif kind == "hood":
        # (the head and the neck, the face open, a cape over the shoulders)
        C = b.P[b.T].mean(1)
        z = b.tri_zone()
        nose = b.P[b.in_zones("head")][np.argmax(b.P[b.in_zones("head"), 2])]
        yc = nose[1] - .008 * H
        oval = lambda P: (P[:, 0] / (.036 * H)) ** 2 + ((P[:, 1] - yc) / (.05 * H)) ** 2 - 1 + 3 * (P[:, 2] < head.cz)  # noqa: E731
        b.cut(oval, b.in_zones("head"))
        head.Ns = G.smooth_normals(b)
        C = b.P[b.T].mean(1)
        z = b.tri_zone()
        tris = (z == mb.ZONES.index("head")) & (oval(C) > 0) & (C[:, 1] > nose[1] - .07 * H)
        # (the cloak's colour and feature, not the clothing's: a hood is not lost in a robe of its colour; its cape lies over the cloak's
        # cape and over the plate's pauldrons, whatever is worn under it)
        cl = F.rgb(F.CLOAK)
        dark = tuple(int(c * .7) for c in cl)
        pieces.append(shell(head, tris, crown_lift(head, .014 * H, .01 * H), cl, rim=dark))
        _, over = G.cloak_pieces(head.src, head.female)
        cape = G.sheet(b, nose[1] - .06 * H, nose[1] - .17 * H, .016 * H, zones=("head", "chest", "upper"), bridge_to="Spine", colour=cl, hem=dark, crotch_y=-1,
                       step=.014 * H, folds=10, fold_amp=.05, thick=.006, lift_top=.012 * H, flare=.004, around=over)
        # (it hangs from the shoulders and the upper spine as the cloak does: no arm's weights)
        pieces += [(p[0], p[1], *G.hang_weights(b, p[0]), p[4]) for p in cape]
    elif kind == "straw_hat":
        c = np.array([0, head.top - .045 * H, head.cz])
        tris = head.region(.045, .055, .06)
        pieces.append(shell(head, tris, .014 * H, straw, rim=straw))
        r0 = .05 * H
        pieces.append(turned([(r0, 0), (.13 * H, -.012 * H), (.135 * H, -.008 * H), (r0 * 1.05, .004 * H), (r0 * .95, .035 * H), (r0 * .7, .05 * H)],
                             c, n=28, colour=straw, b=b))
    elif kind == "chef_hat":
        c = np.array([0, head.top - .04 * H, head.cz])
        tris = head.region(.04, .05, .055)
        pieces.append(shell(head, tris, .01 * H, F.rgb(F.IVORY), rim=F.rgb(F.IVORY)))
        r0 = .056 * H
        pieces.append(turned([(r0, 0), (r0, .07 * H), (r0 * 1.25, .085 * H), (r0 * 1.2, .1 * H), (r0 * .6, .11 * H)], c, colour=F.rgb(F.IVORY), b=b))
    elif kind == "wizard_hat":
        c = np.array([0, head.top - .04 * H, head.cz])
        tris = head.region(.04, .05, .055)
        pieces.append(shell(head, tris, .012 * H, cloth, rim=cloth))
        r0 = .058 * H
        pieces.append(turned([(r0 * .9, -.004 * H), (.11 * H, -.01 * H), (.112 * H, -.004 * H), (r0, .006 * H), (r0 * .7, .07 * H), (r0 * .35, .14 * H),
                              (.004 * H, .2 * H)], c, colour=cloth, b=b))
    return pieces


def build_all(bid, body, out):
    """Every hair style, beard (a man's) and headwear for body `bid` into out/models; returns their piece definitions."""
    import bodies as B
    spec = B.BODIES[bid]
    _, p = spec["ids"]
    female = spec["female"]
    jobs = [("hair", s, f"{p}_hair_{s}") for s in HAIR_STYLES]
    if not female or spec.get("beards"):
        jobs += [("beard", s, f"{p}_beard_{s}") for s in BEARDS]
    jobs += [("headwear", s, f"{p}_{s}") for s in HEADWEAR]
    if spec.get("prep"):
        import meshprep
        meshprep.head_prep(body, spec)
    defs = []
    for slot, style, name in jobs:
        head = Head(body.copy())
        head.src, head.female = body, female
        pieces = {"hair": lambda: hair(head, style, female), "beard": lambda: beard(head, style), "headwear": lambda: headwear(head, style)}[slot]()
        P, T, J, W, C = G.merge(pieces)
        N = mb.vertex_normals(P, T)
        cols = list(dict.fromkeys(tuple(c) for c in C))
        prim = np.array([cols.index(tuple(c)) for c in C])
        n = mb.write_piece(f"{out}/models/{name}.glb", head.b, name, P, N, T, J, W, colours=cols, prim_of=prim)
        print(f"  models/{name}.glb: {len(T)} triangles, {n // 1024} KB", flush=True)
        label = {"hair": f"{style.capitalize()} hair", "beard": f"{style.capitalize()} beard"}.get(slot, style.replace("_", " ").capitalize())
        d = dict(id=name, name=f"{label} ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"],
                 part=dict(slot=slot, style=style if slot == "headwear" else f"{slot}_{style}", **({} if slot == "headwear" else {"offer": True})))
        if slot in ("hair", "beard"):
            d["features"] = [dict(name="hair", shades=[list(HAIR), list(HAIR_DARK)], colors=[list(x) for x in G.HAIRS])]
        else:
            d["features"] = ([G.cloak_feature()] if style == "hood" else
                             [dict(name="clothing", shades=[list(F.rgb(F.CLOTH))], colors=[list(x) for x in G.CLOTHS])] if style == "wizard_hat" else [])
            d["part"]["hides"] = ["hair"]
        defs.append(d)
    return defs
