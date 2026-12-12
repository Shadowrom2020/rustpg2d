"""The builds of a mesh body (`bodies.py` `BUILDS`: strong, heavy) made by reshaping its base mesh: shape fields along the skeleton, the
same script and one set of numbers per sex (`MAN`, `WOMAN`) for every race. The present body is the lightest build (slim); nobody gets
a body lighter than it.

The body is a `meshbody.Body` in its rest pose (after `meshfigures.prepare`: cut, hands closed). Only positions (and normals) change:
the skeleton, the joints, the skin weights, the UVs and the triangles stay, so every clip, the grip, the seats and the pieces' bones fit.

Fields (all in parts of the local size, so the same numbers work on a human, a woman, a dwarf):
- limbs: each limb bone's vertices pushed out from the bone's axis by a profile along the bone (t: 0 at its joint, 1 at the next) and
  round it (phi: 0 front, 90 out, 180 back, -90 toward the body): a base thickening that fades toward the joints, and muscle lobes
  (deltoid, biceps, triceps, forearm, quads, the teardrop above the knee, hamstrings, calf); each scaled by the vertex's weight on that
  bone, so neighbouring bones blend where their weights do.
- torso: about the torso's own middle line, measured on the mesh (u: 0 at the hips joint, 1 at the neck joint; theta round it, the
  cross-section normalised to a circle): widths and depths by height (chest, lats, waist, belly, love handles, seat), lobes for the
  pectorals, the trapezius slope (raised between neck and shoulder), the neck.
- relief: the mesh's own surface detail (the position minus a smoothed copy) multiplied (`relief`: > 1 deepens muscle definition, < 1
  softens it), only on the torso and limbs.
The displacement is smoothed over the welded mesh before it is applied, then taken off the hands, feet and head again (they stay: the
head pieces, hair, short beards, helmets and hats, are shared by a body's builds)."""
import numpy as np

import meshbody as mb

ARM_FAMILY = ("Arm", "ForeArm", "Hand", "Hand_End")
LEG_FAMILY = ("UpLeg", "Leg", "Foot", "ToeBase", "Toe_end")
TORSO = ("Hips", "Spine02", "Spine01", "Spine", "LeftShoulder", "RightShoulder", "neck")


def gauss(x, c, s):
    return np.exp(-((x - c) / s) ** 2)


def angdiff(a, b):
    return (a - b + 180) % 360 - 180


def ang(phi, c, w):
    """A lobe round a limb or the torso: 1 at `c` degrees, falling off over `w` degrees (both sides for a +-c pair)."""
    return np.exp(-(angdiff(phi, c) / w) ** 2)


class Graph:
    """The welded mesh: each vertex's twin (texture seams), and the edges between twins."""

    def __init__(self, body):
        self.tw = mb.weld(body.P, 1e-6)
        T = self.tw[body.T]
        e = np.vstack([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]])
        e = np.sort(e, 1)
        e = e[e[:, 0] != e[:, 1]]
        self.E = np.unique(e, axis=0)
        n = len(body.P)
        self.deg = np.bincount(self.E.ravel(), minlength=n).astype(float)

    def smooth(self, X, rounds, alpha=.5, fixed=None):
        X = X.copy()
        X = X[self.tw]
        for _ in range(rounds):
            acc = np.zeros_like(X)
            np.add.at(acc, self.E[:, 0], X[self.E[:, 1]])
            np.add.at(acc, self.E[:, 1], X[self.E[:, 0]])
            d = self.deg.reshape(-1, *([1] * (X.ndim - 1)))
            avg = np.where(d > 0, acc / np.maximum(d, 1), X)
            new = X + alpha * (avg - X)
            if fixed is not None:
                new[fixed] = X[fixed]
            X = new
            X = X[self.tw]
        return X


def full_weights(body):
    Wf = np.zeros((len(body.P), len(body.jnames)))
    for c in range(4):
        np.add.at(Wf, (np.arange(len(body.P)), body.J[:, c]), body.W[:, c])
    return Wf


def family(body, Wf, names, sides=("Left", "Right")):
    idx = [k for k, n in enumerate(body.jnames) if any(n == s + b for s in sides for b in names) or n in names]
    return Wf[:, idx].sum(1)


def torso_frame(body):
    """The torso's middle line and its half width and depth by height (smoothed), from the torso's own vertices."""
    H = body.height()
    y0, y1 = body.joint("Hips")[1] - .12 * H, body.joint("neck")[1] + .02 * H
    m = body.in_zones("chest", "waist", "pelvis") | (body.in_zones("thigh") & (body.P[:, 1] > body.joint("Hips")[1] - .14 * H))
    ys = np.linspace(y0, y1, 40)
    cz, hw, hd = [], [], []
    for y in ys:
        s = m & (np.abs(body.P[:, 1] - y) < .012 * H)
        Q = body.P[s]
        if len(Q) < 6:
            cz.append(np.nan), hw.append(np.nan), hd.append(np.nan)
            continue
        # (the torso proper: not what of the arms is still weighted to the shoulders out beside it)
        cz.append((Q[:, 2].max() + Q[:, 2].min()) / 2)
        hd.append((Q[:, 2].max() - Q[:, 2].min()) / 2)
        hw.append(np.percentile(np.abs(Q[:, 0]), 97))
    arr = [np.array(a) for a in (cz, hw, hd)]
    out = []
    for a in arr:
        ok = ~np.isnan(a)
        a = np.interp(ys, ys[ok], a[ok])
        for _ in range(3):
            a = np.r_[a[0], (a[:-2] + 2 * a[1:-1] + a[2:]) / 4, a[-1]]
        out.append(a)
    return ys, out


def limb_axes(body, side, a, b):
    A, B = body.joint(side + a), body.joint(side + b)
    ax = mb.unit(B - A)
    f = np.array([0, 0, 1.0]) - ax[2] * ax
    f = mb.unit(f)
    out = np.cross(ax, f)
    # (the lateral direction points away from the body's middle)
    if (out[0] > 0) != (side == "Left"):
        out = -out
    return A, B, ax, f, out


def limb_coords(body, P, side, a, b):
    A, B, ax, f, out = limb_axes(body, side, a, b)
    L = np.linalg.norm(B - A)
    d = P - A
    t = (d @ ax) / L
    r = d - np.outer(d @ ax, ax)
    phi = np.degrees(np.arctan2(r @ out, r @ f))
    return t, r, phi, L


# The limbs: (zone bones, profile key)
LIMBS = (("Arm", "ForeArm", "upper"), ("ForeArm", "Hand", "fore"), ("UpLeg", "Leg", "thigh"), ("Leg", "Foot", "shin"))


def limb_gain(spec, key, t, phi):
    """How much a limb's flesh is pushed out from its axis (a share of its distance) at (t, phi)."""
    s = spec.get(key, {})
    base = s.get("base", 0.0)
    # (the base thickening fades toward the joints: the elbows, wrists, knees and ankles stay slim)
    lo, hi = s.get("ends", (.15, .15))
    win = np.clip(np.minimum((t + lo) / (2 * lo + 1e-9), (1 + hi - t) / (2 * hi + 1e-9)), 0, 1)
    win = win * win * (3 - 2 * win)
    g = base * win
    for (a, tc, ts, pc, pw) in s.get("lobes", ()):
        g = g + a * gauss(t, tc, ts) * ang(phi, pc, pw)
    return g


def reshape(body, spec, report=None):
    """Reshapes `body` (in place) by the build `spec` (see BUILDS). Returns the displacement per vertex."""
    if not spec:
        return np.zeros_like(body.P)
    H = body.height()
    P0 = body.P.copy()
    G = Graph(body)
    Wf = full_weights(body)
    jn = body.jnames
    arms = family(body, Wf, ARM_FAMILY)
    legs = family(body, Wf, LEG_FAMILY)
    head = Wf[:, [jn.index(n) for n in ("Head", "head_end", "headfront") if n in jn]].sum(1)
    hands = family(body, Wf, ("Hand", "Hand_End"))
    feet = family(body, Wf, ("Foot", "ToeBase", "Toe_end"))
    D = np.zeros_like(P0)

    # ---- the limbs: each bone's push blended by the weights among the limb's own bones (a rig shares an arm's weights with the
    # spine and the shoulder far down the arm: by its own weight alone the upper arm hardly grew), then by how much the vertex is the
    # limb's at all
    for fam, (bones_, total) in dict(arm=(("Arm", "ForeArm"), arms), leg=(("UpLeg", "Leg"), legs)).items():
        for side in ("Left", "Right"):
            acc = np.zeros_like(P0)
            ws = np.zeros(len(P0))
            for a, b, key in LIMBS:
                if a not in bones_:
                    continue
                w = Wf[:, jn.index(side + a)]
                sel = w > 1e-4
                t, r, phi, L = limb_coords(body, P0[sel], side, a, b)
                g = limb_gain(spec, key, t, phi)
                acc[sel] += (w[sel] * g)[:, None] * r
                ws += w
            mine = np.clip(ws / .55, 0, 1)
            mine = mine * mine * (3 - 2 * mine)
            D += acc / np.maximum(ws, 1e-6)[:, None] * mine[:, None]

    # ---- the torso: about its middle line, the section normalised by its half width and depth
    ys, (cz, hw, hd) = torso_frame(body)
    yh, yn = body.joint("Hips")[1], body.joint("neck")[1]
    y = P0[:, 1]
    u = (y - yh) / (yn - yh)
    czv, hwv, hdv = np.interp(y, ys, cz), np.interp(y, ys, hw), np.interp(y, ys, hd)
    dx, dz = P0[:, 0], P0[:, 2] - czv
    theta = np.degrees(np.arctan2(np.abs(dx) / hwv, dz / hdv))  # 0 front, 90 side, 180 back (both sides alike)
    torso_w = np.clip(1 - arms - legs - head, 0, 1)
    # (the seat and the hips' sides: the thighs' tops count as torso here, fading down the thigh)
    top_thigh = legs * np.clip((y - (yh - .16 * H)) / (.08 * H), 0, 1)
    tw_ = np.clip(torso_w + top_thigh, 0, 1)
    sT = spec.get("torso", {})
    gx = np.zeros(len(P0))   # pushes out sideways (a share of the half width)
    gz = np.zeros(len(P0))   # pushes out front and back (a share of the half depth)
    for lb in sT.get("lobes", ()):
        # (`kind`: "r" pushes out round (the section's own direction); "x" sideways only; "z" front/back only; a seventh number: the
        # lobe's reach below its middle, when it ends sooner downward (a belly over the waistband))
        kind, amp, uc, us, tc, tw = lb[:6]
        below = lb[6] if len(lb) > 6 else us
        lobe = amp * np.where(u >= uc, gauss(u, uc, us), gauss(u, uc, below)) * ang(theta, tc, tw)
        if kind in ("r", "x"):
            gx += lobe
        if kind in ("r", "z"):
            gz += lobe
    # along the section's direction, in proportion to the half width and depth there
    nx = np.sign(dx) * np.clip(np.abs(dx) / hwv, 0, 1.5)
    nz = np.clip(dz / hdv, -1.5, 1.5)
    D[:, 0] += tw_ * gx * nx * hwv
    D[:, 2] += tw_ * gz * nz * hdv

    # the trapezius: the line from the neck to the shoulder raised (and the upper back filled), between the neck and the shoulder joint
    trap = sT.get("trap", 0.0)
    if trap:
        sx = abs(body.joint("LeftArm")[0])
        nr = .045 * H
        ax_ = np.abs(P0[:, 0])
        across = np.clip((ax_ - nr * .6) / (sx * .55 - nr * .6), 0, 1) * np.clip((sx * 1.05 - ax_) / (sx * .45), 0, 1)
        height = np.clip((y - (body.joint("LeftArm")[1] - .03 * H)) / (.05 * H), 0, 1) * np.clip((yn + .03 * H - y) / (.03 * H), 0, 1)
        back = np.clip(.6 - P0[:, 2] / (.08 * H), .3, 1.0)  # (more behind: the trapezius is a back muscle)
        k = trap * H * across * height * back * np.clip(1 - arms, 0, 1) * np.clip(1 - head, 0, 1)
        D[:, 1] += k
        D[:, 2] -= .35 * k

    # the neck: round its own axis, below the jaw
    neck = sT.get("neck", 0.0)
    if neck:
        A, B = body.joint("neck"), body.joint("Head")
        wn = Wf[:, jn.index("neck")] + .5 * Wf[:, jn.index("Spine")] * np.clip((y - (A[1] - .05 * H)) / (.05 * H), 0, 1)
        below = np.clip((B[1] + .005 * H - y) / (.02 * H), 0, 1)
        r = P0 - A
        r[:, 1] = 0
        D += (neck * wn * below)[:, None] * r

    # ---- smoothed, then off the hands, feet and head
    D = G.smooth(D, spec.get("smooth", 6))
    keep = np.clip(1 - hands - feet - head, 0, 1)
    D *= keep[:, None]

    # ---- relief: the mesh's own detail deepened or softened on the torso and limbs
    P1 = P0 + D
    relief = spec.get("relief", 1.0)
    if relief != 1.0:
        # (Taubin's smoothing, which doesn't shrink: a plain one would thin every limb when the relief is softened)
        S1 = P1
        for _ in range(spec.get("relief_rounds", 12)):
            S1 = G.smooth(G.smooth(S1, 1, .6), 1, -.63)
        detail = P1 - S1
        m = np.clip(1 - hands - feet - head, 0, 1) * np.clip(1 - 3 * np.maximum(0, (y - yn) / H), 0, 1)
        P1 = P1 + (relief - 1) * detail * m[:, None]
    # ---- the muscles' forms (coarse relief): each vertex's distance from its limb's bones or the torso's middle line, smoothed as a
    # number within its own part (a number doesn't shrink as positions do), and the vertex moved toward (< 1) or away from (> 1) that
    # smoothed distance: big forms (pectorals, deltoids, quads) flatten into soft volume, or stand out more
    forms = spec.get("forms", 1.0)
    if forms != 1.0:
        P1 = P1[G.tw]
        C = np.zeros_like(P1)
        fam = np.full(len(P1), -1)
        share = np.zeros(len(P1))
        sums = []
        for k, (side, names) in enumerate([("Left", ARM_FAMILY), ("Right", ARM_FAMILY), ("Left", LEG_FAMILY), ("Right", LEG_FAMILY)]):
            sums.append(family(body, Wf, names, sides=(side,)))
        sums.append(torso_w)
        S = np.array(sums).T
        fam = S.argmax(1)
        share = S.max(1)
        for k, (side, chain) in enumerate([("Left", ("Arm", "ForeArm", "Hand")), ("Right", ("Arm", "ForeArm", "Hand")),
                                           ("Left", ("UpLeg", "Leg", "Foot")), ("Right", ("UpLeg", "Leg", "Foot"))]):
            m = fam == k
            best = np.full(m.sum(), np.inf)
            for a, b in zip(chain[:-1], chain[1:]):
                A, B = body.joint(side + a), body.joint(side + b)
                ab = B - A
                t = np.clip(((P1[m] - A) @ ab) / (ab @ ab), 0, 1)
                Q = A + t[:, None] * ab
                d = np.linalg.norm(P1[m] - Q, axis=1)
                idx = np.where(m)[0]
                better = d < best
                C[idx[better]] = Q[better]
                best = np.minimum(best, d)
        m = fam == 4
        C[m, 0] = 0
        C[m, 1] = P1[m, 1]
        C[m, 2] = np.interp(P1[m, 1], ys, cz)
        R = P1 - C
        r = np.linalg.norm(R, axis=1)
        # (smoothed within each part only: an edge across two parts doesn't carry)
        e = G.E
        same = fam[e[:, 0]] == fam[e[:, 1]]
        G2 = Graph.__new__(Graph)
        G2.tw, G2.E = G.tw, e[same]
        G2.deg = np.bincount(G2.E.ravel(), minlength=len(P1)).astype(float)
        rs = G2.smooth(r, spec.get("forms_rounds", 150), .5)
        k = np.clip((share - .55) / .35, 0, 1)
        k = k * k * (3 - 2 * k) * np.clip(1 - hands - feet - head, 0, 1) * np.clip(1 - 3 * np.maximum(0, (y - yn) / H), 0, 1)
        rn = r + k * (forms - 1) * (r - rs)
        P1 = C + R * (rn / np.maximum(r, 1e-9))[:, None]
    P1 = P1[G.tw]
    # normals: the old ones turned as the surface turned
    N0 = mb.vertex_normals(P0[G.tw], body.T)[G.tw]
    N1 = mb.vertex_normals(P1, body.T)[G.tw]
    body.N = mb.unit(body.N + (N1 - N0))
    body.P = P1
    body.weld = mb.weld(body.P)
    return P1 - P0


# ---------------------------------------------------------------- the builds' numbers (shares of the local radius or half width)
MAN = {
    "slim": None,
    "strong": dict(
        upper=dict(base=.16, ends=(.25, .2), lobes=[(.40, .04, .17, 90, 75), (.22, .55, .2, 0, 45), (.18, .42, .24, 172, 50)]),
        fore=dict(base=.10, ends=(.1, .4), lobes=[(.16, .22, .17, 55, 60), (.06, .25, .18, -60, 55)]),
        thigh=dict(base=.09, ends=(.05, .2), lobes=[(.12, .5, .24, 0, 50), (.10, .8, .1, -40, 35), (.04, .45, .25, 80, 40), (.08, .45, .25, 180, 50)]),
        shin=dict(base=.04, ends=(.1, .45), lobes=[(.18, .27, .14, 180, 55)]),
        torso=dict(lobes=[("x", .26, .62, .16, 98, 35), ("z", .18, .72, .12, 0, 45), ("z", .08, .76, .08, 28, 22), ("z", .12, .72, .15, 180, 45),
                          ("r", .04, .3, .12, 90, 200), ("z", .08, -.14, .1, 180, 40)],
                   trap=.03, neck=.22),
        relief=1.3, forms=1.15),
    "heavy": dict(
        upper=dict(base=.30, ends=(.08, .15), lobes=[(.12, .45, .3, 170, 70), (.12, .08, .15, 90, 60)]),
        fore=dict(base=.14, ends=(.15, .4)),
        thigh=dict(base=.28, ends=(.05, .25), lobes=[(.08, .3, .2, 90, 60)]),
        shin=dict(base=.12, ends=(.1, .45), lobes=[(.06, .28, .15, 180, 60)]),
        torso=dict(lobes=[("z", 1.3, .2, .17, 0, 60, .1), ("x", .5, .22, .2, 90, 60, .1), ("r", .18, .7, .15, 90, 200),
                          ("z", .12, -.1, .12, 180, 50), ("z", .10, .55, .15, 180, 50)],
                   trap=.005, neck=.35),
        relief=.4, relief_rounds=30, forms=.45),
}

WOMAN = {
    "slim": None,
    "strong": dict(
        upper=dict(base=.18, ends=(.25, .2), lobes=[(.45, .04, .17, 90, 75), (.18, .55, .2, 0, 45), (.18, .42, .24, 172, 50)]),
        fore=dict(base=.08, ends=(.1, .4), lobes=[(.12, .22, .17, 55, 60)]),
        thigh=dict(base=.10, ends=(.05, .2), lobes=[(.14, .5, .24, 0, 50), (.10, .8, .1, -40, 35), (.04, .45, .25, 80, 40), (.08, .45, .25, 180, 50)]),
        shin=dict(base=.04, ends=(.1, .45), lobes=[(.20, .27, .14, 180, 55)]),
        torso=dict(lobes=[("x", .25, .62, .16, 98, 35), ("z", .10, .72, .15, 180, 45), ("z", .10, -.14, .1, 180, 40), ("x", -.04, .3, .1, 90, 60)],
                   trap=.024, neck=.14),
        relief=1.4, forms=1.2),
    "heavy": dict(
        upper=dict(base=.26, ends=(.08, .15), lobes=[(.12, .45, .3, 170, 70), (.08, .08, .15, 90, 60)]),
        fore=dict(base=.12, ends=(.15, .4)),
        thigh=dict(base=.28, ends=(.05, .25), lobes=[(.08, .25, .2, 90, 60)]),
        shin=dict(base=.11, ends=(.1, .45), lobes=[(.05, .28, .15, 180, 60)]),
        torso=dict(lobes=[("x", .2, -.05, .15, 90, 55), ("z", .2, -.1, .12, 180, 50), ("z", .75, .18, .17, 0, 60, .1), ("x", .35, .25, .2, 90, 60, .12),
                          ("z", .18, .72, .1, 25, 35), ("r", .08, .7, .15, 90, 200), ("z", .08, .55, .15, 180, 50)],
                   trap=.005, neck=.22),
        relief=.45, relief_rounds=30, forms=.5),
}


def spec(female, build):
    """The numbers of `build` for a man or a woman (None: the present body, unchanged)."""
    return (WOMAN if female else MAN)[build]


# ---------------------------------------------------------------- measures

def hull(pts):
    pts = sorted(set(map(tuple, np.round(pts, 6))))
    if len(pts) < 3:
        return np.array(pts)

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    lo, hi = [], []
    for p in pts:
        while len(lo) >= 2 and cross(lo[-2], lo[-1], p) <= 0:
            lo.pop()
        lo.append(p)
    for p in reversed(pts):
        while len(hi) >= 2 and cross(hi[-2], hi[-1], p) <= 0:
            hi.pop()
        hi.append(p)
    return np.array(lo[:-1] + hi[:-1])


def girth(pts2):
    h = hull(pts2)
    return float(np.linalg.norm(np.roll(h, -1, 0) - h, axis=1).sum()) if len(h) > 2 else 0.0


def measures(body):
    """Shoulder width, chest, waist, seat, neck, upper arm, forearm, thigh, calf, in model units."""
    H = body.height()
    P = body.P
    Wf = full_weights(body)
    arms = family(body, Wf, ARM_FAMILY)
    legs = family(body, Wf, LEG_FAMILY)
    yh, yn = body.joint("Hips")[1], body.joint("neck")[1]
    ya = body.joint("LeftArm")[1]
    out = {}
    # shoulder width: across the deltoids (the arm's top: its outermost point near the shoulder joint, on both sides)
    A_, B_, ax, f, o = limb_axes(body, "Left", "Arm", "ForeArm")
    L = np.linalg.norm(B_ - A_)
    tt = (P - A_) @ ax / L
    s = (Wf[:, body.jnames.index("LeftArm")] + Wf[:, body.jnames.index("LeftShoulder")] > .3) & (tt > -.1) & (tt < .2) & (P[:, 0] > 0)
    out["shoulders"] = float(2 * P[s, 0].max())
    torso = (arms < .5) & (legs < .5)

    def slab(yc, mask):
        s = mask & (np.abs(P[:, 1] - yc) < .012 * H)
        return P[s]
    def section(yc):
        Q = slab(yc, torso & (np.abs(P[:, 0]) < abs(body.joint("LeftArm")[0]) * .95))
        return dict(width=float(np.ptp(Q[:, 0])), depth=float(np.ptp(Q[:, 2])), girth=girth(Q[:, [0, 2]]))
    yc = yh + .73 * (yn - yh)
    out["chest"] = section(yc)
    out["waist"] = section(yh + .32 * (yn - yh))
    out["belly"] = section(yh + .12 * (yn - yh))
    # the seat: below the hips joint, both thighs and the buttocks together
    Q = slab(yh - .05 * H, (arms < .5))
    out["seat"] = dict(width=float(np.ptp(Q[:, 0])), depth=float(np.ptp(Q[:, 2])), girth=girth(Q[:, [0, 2]]))
    A, B = body.joint("neck"), body.joint("Head")
    Q = slab(A[1] + .4 * (B[1] - A[1]), body.in_zones("head", "chest"))
    out["neck"] = girth(Q[:, [0, 2]])
    for key, (a, b, zone) in dict(upper=("Arm", "ForeArm", "upper"), fore=("ForeArm", "Hand", "fore"), thigh=("UpLeg", "Leg", "thigh"),
                                  calf=("Leg", "Foot", "shin")).items():
        tc = dict(upper=.45, fore=.3, thigh=.3, calf=.3)[key]
        A_, B_, ax, f, o = limb_axes(body, "Left", a, b)
        L = np.linalg.norm(B_ - A_)
        m = (Wf[:, body.jnames.index("Left" + a)] > .35) & (P[:, 0] > 0)
        d = P[m] - A_
        tt = d @ ax / L
        sl = np.abs(tt - tc) < .05
        r = d[sl] - np.outer(d[sl] @ ax, ax)
        out[key] = girth(np.c_[r @ f, r @ o])
    return out
