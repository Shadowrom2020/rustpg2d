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
MEN_ONLY = ("shoulder_length",)   # styles only men's heads have (the Meshy shoulder-length cut: `meshyhair.source_for`)
BEARDS = ("short", "long")
HEADWEAR = ("helmet", "hood", "straw_hat", "chef_hat", "wizard_hat")


EAR_OUT = .006         # how far an ear's points stand off the skull (share of the head's height measure)
EAR_ROOT = .032        # the tallest an ear's root is where it joins the head (the same share); a pointed ear's tip stands above it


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
        if getattr(body, "dragon", False):
            # (a snout reaches far in front of the skull: the middle of the skull is taken over the crown, above the eyes)
            Q = P[P[:, 1] > self.top - .06 * H]
            self.cz = (Q[:, 2].max() + Q[:, 2].min()) / 2
        self.cy = self.top - .065 * H
        self.Ns = G.smooth_normals(body)

    def ears(self):
        """The ears as they stand out of the skull: (a test of points for the ear itself, its root: (azimuth front, azimuth back, top,
        bottom)). The skull's radius round the head's upright axis is taken at each height and azimuth from its surface round there,
        the ear left out (a low share of the radii in a bin, then the median over a wide window of bins). The ear's core is what stands
        more than `EAR_OUT` off it beside the head between the jaw and the brow; its root is the box round the core (azimuth and
        height, a little wider), and the ear is what stands off the skull at all inside that box. Cached."""
        if getattr(self, "_ears", None) is not None:
            return self._ears
        b, H = self.b, self.H
        P = b.P[b.in_zones("head")]
        ny, na = 40, 36
        y0, y1 = self.top - .2 * H, self.top - .02 * H
        lo, hi = self.top - .135 * H, self.top - .035 * H

        def coords(Q):
            yb = np.clip(((Q[:, 1] - y0) / (y1 - y0) * ny).astype(int), 0, ny - 1)
            az = self.azimuth(Q)
            ab = np.clip((az / 180 * na).astype(int), 0, na - 1)
            return yb, az, ab, np.hypot(Q[:, 0], Q[:, 2] - self.cz)
        yb, az, ab, r = coords(P)
        sides = {}
        for sd in (1, -1):
            m = np.sign(P[:, 0]) == sd
            grid = np.full((ny, na), np.nan)
            for i in range(ny):
                for k in range(na):
                    sel = m & (yb == i) & (ab == k)
                    if sel.sum():
                        grid[i, k] = np.percentile(r[sel], 25)
            sk = np.full_like(grid, np.nan)
            for i in range(ny):
                for k in range(na):
                    w = grid[max(0, i - 4):i + 5, max(0, k - 4):k + 5]
                    if np.isfinite(w).any():
                        sk[i, k] = np.nanmedian(w)
            sk = np.where(np.isfinite(sk), sk, np.nanmax(sk))
            core = m & (P[:, 1] > lo) & (P[:, 1] < hi) & (az > 75) & (az < 145) & (r > sk[yb, ab] + EAR_OUT * H)
            if core.sum() < 4:
                continue
            # (the ear is one lump: what of the core lies far from its middle is something else, a coarse triangle of the skull)
            mid = np.array([np.median(az[core]), np.median(P[core, 1])])
            near = core & (np.abs(az - mid[0]) < 25) & (np.abs(P[:, 1] - mid[1]) < .035 * H)
            if near.sum() < 4:
                continue
            q = P[near]
            # (its box: round all but a stray point or two)
            box = (np.percentile(az[near], 2) - 4, np.percentile(az[near], 98) + 4, np.percentile(q[:, 1], 99) + .006 * H, np.percentile(q[:, 1], 1) - .006 * H)
            sides[sd] = (sk, box)
        root = tuple(np.mean([v[1][j] for v in sides.values()]) for j in range(4)) if sides else None

        def test(Q, root_share=0.0):
            # (`root_share`: the front share of the box, where the ear's bowl joins the head, counts whole, near the skull or not)
            Q = np.asarray(Q)
            res = np.zeros(len(Q), bool)
            yb_, az_, ab_, r_ = coords(Q)
            for sd, (sk, (a0, a1, t, bt)) in sides.items():
                inside = (np.sign(Q[:, 0]) == sd) & (az_ > a0) & (az_ < a1) & (Q[:, 1] < t) & (Q[:, 1] > bt)
                res |= inside & ((r_ > sk[yb_, ab_] + .0025 * H) | (az_ < a0 + root_share * (a1 - a0)))
            return res
        self._ears = (test, root)
        return self._ears

    def azimuth(self, P):
        """Degrees round the head from the front (0) to the back (180)."""
        return np.degrees(np.arctan2(np.abs(P[:, 0]), P[:, 2] - self.cz))

    def line(self, front, side, back, P):
        """A height round the head, eased from the front through the sides to the back (shares below the crown)."""
        a = self.azimuth(P) / 180
        h = np.where(a < .5, front + (side - front) * (a / .5) ** 1.5,
                     side + (back - side) * np.clip((a - .5) / .5, 0, 1) ** 1.2)
        return self.top - h * self.H

    def hairline(self, front, side, back, P):
        """A hairline that goes round the ears (`ears`): from the forehead (`front`) to the ear's root, its top in front of it (`side`
        at most), just over the ear's root where it joins the head, down behind the root under the ear's rim, and behind it down over the scalp to
        the nape (`back`): so the hair runs behind the ear and the ear stands out of it. Heights as `line`. Without ears: `line`."""
        _, root = self.ears()
        if root is None:
            return self.line(front, side, back, P)
        a0, a1, top, bottom = root
        H = self.H
        a = self.azimuth(P)
        d_bot = (self.top - bottom) / H - .004
        # (a pointed ear's root is no taller than a round one's: its tip stands out through the hair over it)
        d_top = max(min(side, (self.top - top) / H + .004), d_bot - EAR_ROOT)
        # (in front: the forehead to the ear's top; no sideburn: a strip that narrow on the head's triangles stands up in spikes)
        fr = front + (d_top - front) * np.clip(a / a0, 0, 1) ** 1.5
        # (over the ear's root (its front half, where the bowl joins the head): just above its top; then down behind the root to its
        # bottom, the rim standing out over the hair there; behind the ear down to the nape)
        am = a0 + .5 * (a1 - a0)
        drop = np.clip((a - am) / 6, 0, 1)
        over = d_top + (d_bot - d_top) * (3 * drop ** 2 - 2 * drop ** 3)
        behind = d_bot + (max(back, d_bot) - d_bot) * np.clip((a - a1) / (180 - a1), 0, 1) ** .8
        h = np.where(a <= a0, fr, np.where(a <= a1, over, behind))
        return self.top - h * H

    def region(self, front, side, back, where=None, cut=True, teeth=0.0, ears=False):
        """Cuts the head along a line and returns its triangles above it; `teeth`: the line in front dips in locks that deep (a fringe);
        `ears`: the line goes round the ears (`hairline`)."""
        b = self.b

        def f(P):
            y = P[:, 1] - (self.hairline if ears else self.line)(front, side, back, P)
            if teeth:
                fr = np.clip(1 - self.azimuth(P) / 70, 0, 1)
                saw = np.abs(((P[:, 0] / (.018 * self.H)) % 2) - 1)
                y = y + teeth * self.H * fr * saw
            return y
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


def subdivided(P, T, Wf, N, times):
    """`times` rounds of midpoint subdivision of the triangles (P, T), the full weight rows `Wf` and normals `N` carried along."""
    for _ in range(times):
        e = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
        es = np.sort(e, 1)
        uniq, inv = np.unique(es, axis=0, return_inverse=True)
        mid = len(P) + inv.reshape(3, -1).T
        P = np.r_[P, (P[uniq[:, 0]] + P[uniq[:, 1]]) / 2]
        Wf = np.r_[Wf, (Wf[uniq[:, 0]] + Wf[uniq[:, 1]]) / 2]
        N = np.r_[N, mb.unit(N[uniq[:, 0]] + N[uniq[:, 1]])]
        a, b_, c = T[:, 0], T[:, 1], T[:, 2]
        ab, bc, ca = mid[:, 0], mid[:, 1], mid[:, 2]
        T = np.r_[np.c_[a, ab, ca], np.c_[ab, b_, bc], np.c_[ca, bc, c], np.c_[ab, bc, ca]]
    return P, T, Wf, N


def border_distance(P, T, rounds=40):
    """Each vertex's distance along the surface to the open border (relaxed over the edges)."""
    e = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    es = np.sort(e, 1)
    uniq, cnt = np.unique(es, axis=0, return_counts=True)
    d = np.full(len(P), np.inf)
    d[np.unique(uniq[cnt == 1])] = 0
    ln = np.linalg.norm(P[uniq[:, 0]] - P[uniq[:, 1]], axis=1)
    for _ in range(rounds):
        np.minimum.at(d, uniq[:, 0], d[uniq[:, 1]] + ln)
        np.minimum.at(d, uniq[:, 1], d[uniq[:, 0]] + ln)
    return d


def locks(head, P, n=22, twist=1.7):
    """A lock pattern over the head (0 in a parting between locks, 1 on a lock's ridge): locks running down from the crown, a little
    uneven."""
    phi = np.arctan2(P[:, 0], P[:, 2] - head.cz)
    return .5 + .5 * np.cos(n * phi + twist * np.sin(3 * phi) + .8 * np.sin(5 * phi + 1.3))


def volume(head, tris, lift, colour, dark=HAIR_DARK, subdiv=1, lock_n=22, lock_amp=.35, edge=.4, edge_w=.012, groove=.16, smooth=3, ears=True):
    """Hair (a beard, a cap) with body: the head's triangles `tris` (welded, subdivided `subdiv` times) lifted by `lift` (a number or a
    function of the places) in locks (`lock_n` round the head, ridges `lock_amp` of the lift higher than the partings, the partings in the
    dark shade), thinning toward its edge (to `edge` of the lift within `edge_w` of the height), smoothed `smooth` times, a rim down to the skin on its
    edges.
    Returns a piece."""
    b = head.b
    H = head.H
    wd = b.weld
    T = wd[b.T[tris]]
    used = np.unique(T)
    idx = -np.ones(len(b.P), int)
    idx[used] = np.arange(len(used))
    T = idx[T]
    base = b.P[used]
    nj = len(b.jnames)
    Wf = np.zeros((len(used), nj))
    for c4 in range(4):
        np.add.at(Wf, (np.arange(len(used)), b.J[used, c4]), b.W[used, c4])
    # (a coarse head (the gnome woman's) is subdivided once more, so the locks have room)
    edge_len = np.linalg.norm(base[T[:, 0]] - base[T[:, 1]], axis=1).mean()
    base, T, Wf, N = subdivided(base, T, Wf, head.Ns[used], subdiv + (edge_len > .011 * H))
    if ears:
        # (the ears stand out of it from their root: what stands off the skull there is left out after subdividing, so the hole is
        # the ear's own outline, not a patch round it)
        ear = head.ears()[0](base)
        T = T[ear[T].sum(1) < 1]
        used2 = np.unique(T)
        idx2 = -np.ones(len(base), int)
        idx2[used2] = np.arange(len(used2))
        base, Wf, N, T = base[used2], Wf[used2], N[used2], idx2[T]
    L = lift(base) if callable(lift) else np.full(len(base), float(lift))
    lk = locks(head, base, lock_n)
    db = border_distance(base, T)
    L = L * (edge + (1 - edge) * np.clip(db / (edge_w * H), 0, 1))
    Q = base + N * L[:, None]
    e = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    # (its mass smoothed over its neighbours a few times, which rounds a blocky skull's corners, never closer to the skin than half its
    # lift, its edge kept; the locks laid on after, so they stay crisp)
    nb = np.r_[e, e[:, ::-1]]
    deg = np.bincount(nb[:, 0], minlength=len(Q)).astype(float)
    still = db < 1e-9
    for _ in range(smooth):
        avg = np.zeros_like(Q)
        np.add.at(avg, nb[:, 0], Q[nb[:, 1]])
        Qn = .5 * Q + .5 * avg / np.maximum(deg, 1)[:, None]
        Q = np.where(still[:, None], Q, Qn)
        under = .5 * L - ((Q - base) * N).sum(1)
        Q = Q + N * np.maximum(under, 0)[:, None]
    Q = Q + N * (L * lock_amp * (lk - .5))[:, None]
    es = np.sort(e, 1)
    uniq, cnt = np.unique(es, axis=0, return_counts=True)
    border = {tuple(x) for x in uniq[cnt == 1]}
    n0 = len(Q)
    inner = base + N * .001
    rimT = [[c, a, n0 + a] for a, c in e if (min(a, c), max(a, c)) in border] + [[c, n0 + a, n0 + c] for a, c in e if (min(a, c), max(a, c)) in border]
    P = np.r_[Q, inner]
    Tall = np.r_[T, np.array(rimT, int).reshape(-1, 3)]
    ct = lk[T].mean(1)
    cols = np.array([dark if c < groove else colour for c in ct] + [dark] * len(rimT), dtype=object)
    keep = np.unique(Tall)
    remap = -np.ones(len(P), int)
    remap[keep] = np.arange(len(keep))
    Wa = np.r_[Wf, Wf][keep]
    top = np.argsort(-Wa, 1)[:, :4]
    W4 = np.take_along_axis(Wa, top, 1)
    return P[keep], remap[Tall], top, W4 / np.maximum(W4.sum(1, keepdims=True), 1e-9), cols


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


def tube(points, radius, b, colour, n=10, cap=True, ridges=0):
    """A tube along `points` (radius per point), weighted to the skin nearest each ring (a ponytail follows the neck); `cap`: its end
    closed by a point; `ridges`: locks round it (the radius rippled, the partings in the dark shade)."""
    points = np.asarray(points, float)
    radius = np.broadcast_to(radius, (len(points),))
    P, Wr, Jr = [], [], []
    for i, p in enumerate(points):
        d = points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]
        d = mb.unit(d)
        x = mb.unit(np.cross(d, [0, 0, 1.0]) if abs(d[2]) < .9 else np.cross(d, [1.0, 0, 0]))
        y = np.cross(d, x)
        for a in np.arange(n) * 2 * np.pi / n:
            rip = 1 + .14 * np.cos(ridges * a + i * .5) if ridges else 1
            P.append(p + radius[i] * rip * (np.cos(a) * x + np.sin(a) * y))
    P = np.array(P)
    T = []
    for i in range(len(points) - 1):
        for k in range(n):
            a, c = i * n + k, i * n + (k + 1) % n
            T += [[a, a + n, c], [c, a + n, c + n]]
    if cap:
        ci = len(P)
        P = np.r_[P, [points[-1] + mb.unit(points[-1] - points[-2]) * radius[-1] * .5]]
        last = (len(points) - 1) * n
        T += [[last + k, ci, last + (k + 1) % n] for k in range(n)]
    T = np.array(T)
    N = mb.vertex_normals(P, T)
    cen = np.r_[np.repeat(points, n, 0), points[-1:]][:len(P)]
    if ((P - cen) * N).sum() < 0:
        T = T[:, [0, 2, 1]]
    J, W = nearest_weights(b, P, head_share=np.r_[np.repeat(np.linspace(1, .3, len(points)), n), .3][:len(P)])
    cols = [colour] * len(T)
    if ridges:
        k = np.arange(len(P)) % n
        part = np.cos(ridges * k * 2 * np.pi / n + (np.arange(len(P)) // n) * .5) < -.6
        part[len(points) * n:] = False
        cols = [HAIR_DARK if part[t].mean() > .5 else colour for t in T]
    return P, T, J, W, np.array(cols, dtype=object)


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


HAIR_LIFT = .012        # scalp hair's thickness (share of the head's height measure), more on the crown
HAIR_CROWN = .009
HANG_LOCKS = 9          # locks across long hair's back
HANG_ROOM = .016        # how far it stands off the head and the back (share of the head's height measure)
HANG_CHAINS = 5         # sway chains across long hair's back


def hair(head, style, female):
    H = head.H
    pieces = []
    if style == "mohawk":
        tris = head.region(.035, .1, .16)
        C = head.b.P[head.b.T].mean(1)
        tris &= np.abs(C[:, 0]) < .016 * H
        pieces.append(volume(head, tris, lambda P: .006 * H + .03 * H * np.clip(1 - np.abs(P[:, 0]) / (.016 * H), 0, 1) ** .7
                             * np.clip((P[:, 1] - (head.top - .1 * H)) / (.04 * H), 0, 1), HAIR, lock_n=40, lock_amp=.3, edge=.6))
        return pieces
    # (the hairline: at the forehead in front, a fringe of locks over it, round each ear where it joins the head, behind it to the nape)
    tris = head.region(.036 if not female else .038, .072, .122, teeth=.012 if style != "short" else .008, ears=True)
    lift = crown_lift(head, HAIR_LIFT * H * (.8 if style == "short" else 1.05), HAIR_CROWN * H * (.8 if style == "short" else 1))
    pieces.append(volume(head, tris, lift, HAIR, subdiv=1, lock_n=26 if style == "short" else 22, lock_amp=.75, groove=-1))
    b = head.b
    back_z = b.P[b.in_zones("head"), 2].min()
    # (what hangs below the neck lies over the widest back an outfit has: the plate's backplate and gorget, `garments.widest_back`)
    back = G.widest_back(head.src, head.female)
    if style == "long":
        pieces.append(hanging_hair(head, back, head.top - .06 * H, head.top - (.33 if female else .29) * H))
    elif style == "ponytail":
        start = np.array([0, head.top - .055 * H, back_z - .016 * H])
        pts = [start + np.array([0, -k * .035 * H, -.014 * H * np.sin(min(k, 3) / 3 * np.pi / 2)]) for k in range(7)]
        rad = np.linspace(.022, .009, 7) * H
        push = np.zeros(len(pts))
        for k, q in enumerate(pts):
            # (behind the outfits' backs at its height, its own thickness and a little more off them)
            near = back[(np.abs(back[:, 1] - q[1]) < .02 * H) & (np.abs(back[:, 0]) < .05 * H)]
            if len(near):
                push[k] = max(0.0, q[2] - (near[:, 2].min() - rad[k] - .006 * H))
        # (pushed back by the most any point below it needs, eased: it bends once over the back, no kink)
        push = np.maximum.accumulate(push)
        push = np.convolve(np.r_[push[0], push, push[-1]], [.25, .5, .25], "valid")
        for k, q in enumerate(pts):
            q[2] -= push[k]
        tail = tube(pts, rad, b, HAIR, n=14, ridges=7)
        # (one sway chain along it from its second ring, where it leaves the tie, to its end: `HEAD_SWAY`)
        idx = hang_chains(head, [list(pts[1:])], "Tail")
        ring = np.r_[np.repeat(np.arange(len(pts)), 14), len(pts) - 1][:len(tail[0])]
        J, W = hang_weights(head, idx, ring - 1.0, np.zeros(len(tail[0])), len(tail[0]))
        pieces.append((tail[0], tail[1], J, W, tail[4]))
        # (tied at its root)
        tie = tube([pts[0] + np.array([0, .004 * H, .006 * H]), pts[0] + np.array([0, -.006 * H, -.004 * H])], rad[0] * 1.08, b, F.rgb(F.LEATHER_DARK), n=14)
        J1, W1 = head_bone(b)
        pieces.append((tie[0], tie[1], np.repeat(J1[None], len(tie[0]), 0), np.repeat(W1[None], len(tie[0]), 0), tie[4]))
    elif style == "bun":
        c = np.array([0, head.top - .045 * H, back_z - .016 * H])
        pieces.append(ball(c, .032 * H, b, HAIR))
    return pieces


def hanging_hair(head, back, y_top, y_end):
    """Long hair's body below the crown: a mass with thickness from the back of the head (where it grows out of the scalp's hair) down
    over the nape and the back, falling straight from the head's widest instead of following the neck in, narrowing toward its end, its
    surface rippled in HANG_LOCKS locks that end in points of different lengths. It lies over `back` (the widest back of the outfits)."""
    b = head.b
    H = head.H
    hp = b.P[b.in_zones("head")]
    cz = head.cz
    rows, cols = 12, 25
    ys = np.linspace(y_top, y_end, rows)
    u = np.linspace(-1, 1, cols)
    obst = np.r_[hp, back]
    R = np.zeros((rows, cols))
    D = np.zeros((rows, cols))
    for i, y in enumerate(ys):
        t = i / (rows - 1)
        half = 80 - 34 * t ** .8
        dg = 180 + u * half
        D[i] = dg
        sel = np.abs(obst[:, 1] - y) < .012 * H
        q = obst[sel][:, [0, 2]] if sel.sum() >= 8 else obst[:, [0, 2]]
        R[i] = G.polar(G.hull2(q), np.array([0.0, cz]), np.radians(90 - dg)) + HANG_ROOM * H
        if i:
            # (it falls from the head's widest: never closer in than the row above)
            R[i] = np.maximum(R[i], R[i - 1] * .985)
    # (locks: rippled across, the ripple deepening downward; their ends of different lengths)
    lk = np.cos(HANG_LOCKS * np.pi * (u + 1) / 2 * 2)
    depth = np.linspace(.2, 1, rows) ** .8
    R = R * (1 + .07 * depth[:, None] * lk[None])
    Y = np.repeat(ys[:, None], cols, 1)
    tooth = (.5 + .5 * np.cos(HANG_LOCKS * np.pi * (u + 1))) * .05 * H + .02 * H * np.abs(u)
    for i in range(rows):
        Y[i] = Y[i] + tooth * (i / (rows - 1)) ** 2
    X = np.zeros((rows, cols, 3))
    X[..., 0] = np.sin(np.radians(D)) * R
    X[..., 1] = Y
    X[..., 2] = cz + np.cos(np.radians(D)) * R
    out = np.zeros_like(X)
    out[..., 0] = np.sin(np.radians(D))
    out[..., 2] = np.cos(np.radians(D))
    thick = np.linspace(.024, .01, rows)[:, None, None] * H * np.ones((1, cols, 1))
    # (thinner at its sides)
    thick = thick * (.55 + .45 * (1 - np.abs(u)) ** .5)[None, :, None]
    Pout = X.reshape(-1, 3)
    Pin = (X - out * thick).reshape(-1, 3)
    n = len(Pout)
    T = []
    for i in range(rows - 1):
        for k in range(cols - 1):
            a, c = i * cols + k, i * cols + k + 1
            T += [[a, a + cols, c], [c, a + cols, c + cols]]
    T = np.array(T)
    N = mb.vertex_normals(Pout, T)
    if (N * out.reshape(-1, 3)).sum() < 0:
        T = T[:, [0, 2, 1]]
    T2 = [T, T[:, [0, 2, 1]] + n]
    lines = [[i * cols for i in range(rows)], [i * cols + cols - 1 for i in range(rows)], [(rows - 1) * cols + k for k in range(cols)], list(range(cols))]
    for ln in lines:
        for a_, b_ in zip(ln[:-1], ln[1:]):
            T2.append(np.array([[a_, b_, b_ + n], [a_, b_ + n, a_ + n], [a_, b_ + n, b_], [a_, a_ + n, b_ + n]]))
    T2 = np.vstack(T2)
    P = np.r_[Pout, Pin]
    # (the head's bone down to below the skull, then HANG_CHAINS sway chains across fastened there, four bones each: `HEAD_SWAY`)
    a0 = float(np.argmax(ys <= head.top - .15 * H))
    nb = 4
    seg = (rows - 1 - a0) / nb
    cc = np.linspace(2, cols - 3, HANG_CHAINS)
    heads = []
    for c in cc:
        k0 = int(np.floor(c))
        g = c - k0
        col = X[:, k0] * (1 - g) + X[:, min(k0 + 1, cols - 1)] * g
        heads.append([col[int(np.floor(a))] + (col[min(int(np.floor(a)) + 1, rows - 1)] - col[int(np.floor(a))]) * (a - np.floor(a))
                      for a in a0 + seg * np.arange(nb + 1)])
    idx = hang_chains(head, heads, "Hair")
    r_, c_ = np.divmod(np.arange(n), cols)
    J, W = hang_weights(head, idx, np.r_[(r_ - a0) / seg, (r_ - a0) / seg], np.interp(np.r_[c_, c_], cc, np.arange(len(cc))), len(P))
    part = (lk < -.75)[None].repeat(rows, 0).reshape(-1)
    cols_ = [HAIR_DARK if part[t % n].mean() > .5 and t.max() < n else HAIR for t in T2]
    return P, T2, J, W, np.array(cols_, dtype=object)


# Long beards, long hair and the ponytail hang on sway chains (the engine's `ModelDef::sway`, as the cloak does) fastened to the head's
# bone: their roots move with the head, the rest falls by gravity, keeps its shape as stiffly as hair does (a beard more than long hair)
# and lies on the chest, the shoulders and the back (the colliders) instead of passing through them. Short hair and short beards stay on
# the head alone.
HEAD_SWAY = dict(
    beard=dict(stiffness=.45, damping=.92, gravity=1.0, radius=.006, across=.8),
    hair=dict(stiffness=.3, damping=.9, gravity=1.0, radius=.008, across=.7),
    ponytail=dict(stiffness=.25, damping=.9, gravity=1.0, radius=.008, across=0.0),
)


def hang_chains(head, heads, prefix):
    """Sway chains `heads` (each its points from the fastening down to the tip) hung from the head's bone: kept on `head` (its bones and
    each chain's joint indices) for the piece's file. Returns the joint indices."""
    bones, idx = G.chain_bones(head.b, heads, prefix, "Head")
    head.sway_bones = getattr(head, "sway_bones", []) + bones
    return idx


def hang_weights(head, idx, sdown, across, n_points):
    """Weights of a hanging piece's points: `sdown` bones down its chains from their fastening (above it: the head's bone alone, eased
    over the first half bone), `across` chains across (0 the first). Returns (joints, weights)."""
    b = head.b
    n_all = len(b.jnames) + len(head.sway_bones)
    rows = G.chain_rows(n_all, np.clip(sdown, 0, None), across, idx, False)
    on_head = np.clip(-np.asarray(sdown, float) * 2 + 1, 0, 1)
    rows *= (1 - on_head)[:, None]
    rows[:, b.jnames.index("Head")] += on_head
    return G.top4(rows)


def head_colliders(head, front):
    """What a hanging piece lies on: the torso (as deep as the clothes in front of it, `front`, or behind it), the neck, the shoulders.
    In parts of the standing height (the engine's `SwayCollider`)."""
    b = head.b
    Hs = b.height()
    n, h = b.joint("neck"), b.joint("Head")
    cl = G.dressed_points(head.src, head.female, "clothes", cloth=True)
    hips = b.joint("Hips")
    ab = n - hips
    t = np.clip(((cl - hips) @ ab) / (ab @ ab), 0, 1)
    line = hips + t[:, None] * ab
    d = np.linalg.norm(cl - line, axis=1)
    mid = (np.abs(cl[:, 0]) < .04 * Hs) & (t > .55) & ((cl[:, 2] > line[:, 2]) if front else (cl[:, 2] < line[:, 2]))
    torso = np.percentile(d[mid], 90) if mid.sum() > 8 else .07 * Hs
    S = b.P[b.in_zones("head", "chest")]
    ab2 = h - n
    t2 = ((S - n) @ ab2) / (ab2 @ ab2)
    sel = (t2 > .35) & (t2 < .8)
    # (the neck's own skin: behind the jaw's line, not the jaw)
    sel &= S[:, 2] < n[2] + .01 * Hs
    neck = np.percentile(np.linalg.norm(S[sel] - (n + t2[sel, None] * ab2), axis=1), 40) if sel.sum() > 8 else .03 * Hs
    out = [dict(bone="Hips", to="neck", radius=round(float(torso / Hs), 4)), dict(bone="neck", to="Head", radius=round(float(neck / Hs), 4))]
    # (the shoulders: what is worn over them, from the neck's side to the arm's root)
    top = cl[(cl[:, 1] > b.joint("LeftArm")[1] - .04 * Hs) & (cl[:, 1] < n[1] + .02 * Hs)]
    out += G.colliders(b, top, [("LeftShoulder", "LeftArm"), ("RightShoulder", "RightArm")], pct=80)
    return out


BEARD_LONG = dict(dwarf=.22)   # a long beard's length by race (share of the height), others BEARD_LONG_DEFAULT
BEARD_LONG_DEFAULT = .12
BEARD_SHORT = .035      # how far a short beard hangs below the jaw at the chin (share of the head's height measure)
BEARD_LOCKS = 11        # locks across what hangs below the jaw
BEARD_REAR = 15         # the jaw's angle, the beard's rearmost point: this many degrees in front of the ear's root (at most 85 from the front)
BEARD_GRID = dict(short=(6, 25), long=(30, 45))  # what hangs: rings down its length, points round it
BEARD_CHAINS = (5, 6)   # a long beard's sway chains across it and bones down each


def face_part(b, tris, seed):
    """The triangles of `tris` joined to triangle `seed` through shared corners (welded): the face, without what a cut left apart (the
    throat under the jaw)."""
    T = b.weld[b.T]
    idx = np.where(tris)[0]
    parent = {}

    def find(x):
        while parent.get(x, x) != x:
            parent[x] = parent.get(parent[x], parent[x])
            x = parent[x]
        return x
    for t in idx:
        a, c, d = (int(v) for v in T[t])
        for u in (c, d):
            ra, ru = find(a), find(u)
            if ra != ru:
                parent[ru] = ra
    root = find(int(T[seed, 0]))
    keep = np.zeros_like(tris)
    keep[idx] = [find(int(T[t, 0])) == root for t in idx]
    return keep


def jaw_line(head, nose):
    """The jaw's edge as a height round the head: under the chin in front (the lowest of the chin's front), rising to its angle a little
    under the ear's bottom (`Head.ears`; without ears well under the nose) at the ear's root. What is below it is the jaw's underside, the throat
    and the neck. Returns a function of points."""
    b, H = head.b, head.H
    S = b.P[b.in_zones("head")]
    mid = S[(np.abs(S[:, 0]) < .01 * H) & (S[:, 1] < nose[1] - .03 * H) & (S[:, 1] > nose[1] - .1 * H)]
    chin = mid[np.argmax(mid[:, 2])]
    under = mid[mid[:, 2] > chin[2] - .02 * H]
    y0 = under[:, 1].min() + .002 * H
    a0 = beard_rear(head)
    _, root = head.ears()
    # (the jaw's angle, below the front of the ear: under the ear's bottom)
    y1 = root[3] - .025 * H if root is not None else nose[1] - .05 * H
    return lambda P: y0 + (y1 - y0) * np.clip(head.azimuth(P) / a0, 0, 1) ** 2


def beard_rear(head):
    """The jaw's angle round the head (degrees from the front): the beard's rearmost point, `BEARD_REAR` in front of the ear's root;
    behind it are the ear and the side of the neck, which stay bare."""
    _, root = head.ears()
    return min(root[0] - BEARD_REAR, 85.0) if root is not None else 80.0


def beard(head, kind):
    """A beard: hair on the face only (the cheeks below the cheekbones, the jaw, the chin, round the mouth: never under the jaw, the throat
    or the neck, which stay bare), and a body of hair hanging from the jaw's edge down and a little forward (`beard_hang`): short, or for a
    long beard wide at the jaw and tapering to a point over the chest. All on the head's bone (the long one's lower part more and more on
    the chest's middle), so it moves with the face, not the neck."""
    H = head.H
    b = head.b
    Hb = b.height()
    nose = b.P[b.in_zones("head")][np.argmax(b.P[b.in_zones("head"), 2])]
    # (below the cheekbones, in front of the ears, round the mouth)
    y_cheek = nose[1] - .004 * H
    f = lambda P: (y_cheek - .02 * H * np.clip((np.abs(P[:, 0]) - .02 * H) / (.02 * H), 0, 1)) - P[:, 1]  # noqa: E731
    front = lambda P: P[:, 2] - (head.cz - .012 * H)  # noqa: E731
    # (nothing behind the jaw's angle: under the ear and down the side of the neck stay bare)
    rear = lambda P: beard_rear(head) - head.azimuth(P)  # noqa: E731
    jaw = jaw_line(head, nose)
    under = lambda P: P[:, 1] - jaw(P)  # noqa: E731
    b.cut(f, b.in_zones("head"))
    b.cut(front, b.in_zones("head"))
    b.cut(rear, b.in_zones("head"))
    b.cut(under, b.in_zones("head"))
    head.Ns = G.smooth_normals(b)
    C = b.P[b.T].mean(1)
    z = b.tri_zone()
    tris = (z == mb.ZONES.index("head")) & (f(C) > 0) & (front(C) > 0) & (rear(C) > 0) & (C[:, 1] > nose[1] - .08 * H)
    # (not below the jaw's edge (its underside, the throat, the neck); the face is what stays joined to the chin)
    tris &= under(C) > 0
    seed = np.where(tris)[0][np.argmin(np.linalg.norm(C[tris] - (nose + np.array([0, -.035 * H, -.01 * H])), axis=1))]
    tris = face_part(b, tris, seed)
    # (the mouth left bare)
    mouth = (np.abs(C[:, 0]) < .014 * H) & (np.abs(C[:, 1] - (nose[1] - .024 * H)) < .006 * H) & (C[:, 2] > nose[2] - .03 * H)
    tris &= ~mouth

    # (thick on the chin and the jaw, thinner up the cheeks)
    def lift(P):
        t = np.clip((nose[1] - .025 * H - P[:, 1]) / (.04 * H), 0, 1)
        return .006 * H + (.016 if kind == "long" else .013) * H * t
    face = volume(head, tris, lift, HAIR, subdiv=1, lock_n=34, lock_amp=.5, edge=.35, edge_w=.008, ears=False)
    J, W = head_bone(b)
    face = (face[0], face[1], np.repeat(J[None], len(face[0]), 0), np.repeat(W[None], len(face[0]), 0), face[4])
    length = BEARD_LONG.get(getattr(head, "race", ""), BEARD_LONG_DEFAULT) * Hb if kind == "long" else BEARD_SHORT * H
    return [face, beard_hang(head, tris, lift, nose, length, kind == "long")]


def beard_hang(head, tris, lift, nose, length, long):
    """What of a beard hangs below the jaw: a mass of hair from the jaw's edge (the face part's lowest edge, round from cheek to cheek,
    tucked under the face part's hair), falling `length` at the chin and less toward the cheeks, a little forward, rippled in BEARD_LOCKS
    locks that end in points. A long one narrows toward its end and lies in front of the widest chest an outfit has (`HAIR_CLEARS`)."""
    b = head.b
    H = head.H
    V = np.unique(b.T[tris])
    Pv = b.P[V]
    sa = np.sign(Pv[:, 0]) * head.azimuth(Pv)
    # (the jaw's edge: the lowest of the face part in each slice round the head, eased along)
    amax = min(np.percentile(np.abs(sa), 97), beard_rear(head))
    rows, cols = BEARD_GRID["long" if long else "short"]
    u = np.linspace(-1, 1, cols)
    jaw = np.zeros((cols, 3))
    for k, uu in enumerate(u):
        a = uu * amax
        sel = np.abs(sa - a) < 6
        if sel.sum() == 0:
            sel = np.argsort(np.abs(sa - a))[:3]
        q = Pv[sel]
        jaw[k] = q[np.argmin(q[:, 1])]
    for _ in range(3):
        jaw[1:-1] = .25 * jaw[:-2] + .5 * jaw[1:-1] + .25 * jaw[2:]
    # (outward round the head at each column, level)
    out = jaw - np.array([0, 0, head.cz])
    out[:, 1] = 0
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    Lj = lift(jaw)
    t = np.linspace(0, 1, rows)
    # (longest at the chin, toward the cheeks a little of it; its ends in points of different lengths)
    fall = length * ((.25 if long else .3) + (.75 if long else .7) * np.cos(np.abs(u) * np.pi / 2) ** (1.0 if long else .9))
    # (to nothing toward the jaw's angle: the sides hug the jaw, none of it hangs down the side of the neck)
    ends = 1 - np.abs(u) ** 5
    side = np.clip((1 - np.abs(u)) / .45, 0, 1)
    fall = fall * ends * side * side * (3 - 2 * side)
    # (the locks' ends: points of a little different length, soft)
    tooth = (.5 + .5 * np.cos(BEARD_LOCKS * np.pi * (u + 1))) * (.012 if long else .01) * H
    X = np.zeros((rows, cols, 3))
    thick = np.zeros((rows, cols))
    for i, tt in enumerate(t):
        # (from a little above the jaw's edge, under the face part's hair)
        drop = -.006 * H + tt ** 1.1 * fall + tooth * tt ** 2
        # (full width at the jaw, narrowing gradually to a soft tip)
        narrow = 1 - .72 * tt ** 1.3 if long else 1 - .2 * tt ** .8
        p = jaw.copy()
        p[:, 0] *= narrow
        p[:, 1] -= drop
        # (its ends sink into the skin at the jaw's angle, under the face part's hair)
        p += out * (Lj * (.85 + .3 * tt) * ends - .004 * H * (1 - ends))[:, None]
        # (a little forward as it falls)
        p[:, 2] += (.012 if long else .006) * H * tt
        X[i] = p
        tip = np.sqrt(np.clip((1 - tt) / .12, 0, 1)) if long else 1.0
        thick[i] = (Lj * .9 + (.012 if long else .005) * H * (1 - abs(u)) ** .5) * (1 - .5 * tt) * (.3 + .7 * ends) * (.25 + .75 * tip)
    if long:
        # (in front of the widest chest: each row moved forward as far as its deepest point needs, never back again)
        front = np.vstack([G.dressed_points(head.src, head.female, st, cloth=True) for st in G.HAIR_CLEARS])
        # (the chest's, from the neck's root down: a collar or gorget round the neck lies behind the jaw, under the face part)
        front = front[front[:, 1] < b.joint("neck")[1]]
        need = 0.0
        for i in range(rows):
            y = X[i, :, 1].mean()
            near = front[(np.abs(front[:, 1] - y) < .015 * H) & (np.abs(front[:, 0]) < .03 * H)]
            if len(near):
                inner_z = X[i, cols // 2, 2] - thick[i, cols // 2]
                need = max(need, near[:, 2].max() + .004 * H - inner_z)
            X[i, :, 2] += need
    # (locks: rippled across, deeper downward)
    lk = np.cos(BEARD_LOCKS * np.pi * (u + 1))
    X += out[None] * (.004 * H * (.3 + t[:, None]) * lk[None])[..., None]
    # (its back: toward the neck, so it is a body of hair, not a sheet)
    back = X - out[None] * thick[..., None]
    back[0] = X[0] - out * (Lj * 1.2)[:, None]
    Pout = X.reshape(-1, 3)
    Pin = back.reshape(-1, 3)
    n = len(Pout)
    T = []
    for i in range(rows - 1):
        for k in range(cols - 1):
            a, c = i * cols + k, i * cols + k + 1
            T += [[a, a + cols, c], [c, a + cols, c + cols]]
    T = np.array(T)
    N = mb.vertex_normals(Pout, T)
    if (N * np.repeat(out[None], rows, 0).reshape(-1, 3)).sum() < 0:
        T = T[:, [0, 2, 1]]
    T2 = [T, T[:, [0, 2, 1]] + n]
    lines = [[i * cols for i in range(rows)], [i * cols + cols - 1 for i in range(rows)], [(rows - 1) * cols + k for k in range(cols)], list(range(cols))]
    for ln in lines:
        for a_, b_ in zip(ln[:-1], ln[1:]):
            T2.append(np.array([[a_, b_, b_ + n], [a_, b_ + n, a_ + n], [a_, b_ + n, b_], [a_, a_ + n, b_ + n]]))
    T2 = np.vstack(T2)
    P = np.r_[Pout, Pin]
    if long:
        # (`BEARD_CHAINS` sway chains across, fastened under the jaw (the second ring), their bones down to its end: `HEAD_SWAY`)
        nc, nb = BEARD_CHAINS
        cc = np.linspace(cols * .18, cols * .82 - 1, nc)
        a0 = 2.0
        seg = (rows - 1 - a0) / nb
        heads = []
        for c in cc:
            k0 = int(np.floor(c))
            g = c - k0
            col = X[:, k0] * (1 - g) + X[:, min(k0 + 1, cols - 1)] * g
            heads.append([col[int(np.floor(a))] + (col[min(int(np.floor(a)) + 1, rows - 1)] - col[int(np.floor(a))]) * (a - np.floor(a))
                          for a in a0 + seg * np.arange(nb + 1)])
        idx = hang_chains(head, heads, "Beard")
        r_, c_ = np.divmod(np.arange(n), cols)
        sdown = np.r_[(r_ - a0) / seg, (r_ - a0) / seg]
        q = np.interp(np.r_[c_, c_], cc, np.arange(len(cc)))
        J, W = hang_weights(head, idx, sdown, q, len(P))
    else:
        # (a short beard is the head's alone)
        J, W = head_bone(b)
        J, W = np.repeat(J[None], len(P), 0), np.repeat(W[None], len(P), 0)
    part = (lk < -.7)[None].repeat(rows, 0).reshape(-1)
    cols_ = [HAIR_DARK if t_.max() < n and part[t_].mean() > .5 else HAIR for t_ in T2]
    return P, T2, J, W, np.array(cols_, dtype=object)


# The hood: one piece of cloth from the crown over the head (roomy, the ears inside it) and down round the neck to the cloak's neckline
# (`garments._YOKE`; `HOOD_COWL` of its rows on the shoulders: none now): the same cloth, the cloak's colour.
HOOD_COLS = 29          # round it (the cloak's yoke has as many)
HOOD_ROOM = .02         # how far it stands off the head (share of the height)
HOOD_FACE = 58          # the face opening's half width (degrees from the front, at its widest)
HOOD_COWL = 0           # the cloak's yoke rows the cowl covers (from its neckline): none, the hood ends at the neckline (no shoulder cape,
                        # the maintainer's choice of 2026-12-14; it was 3)


def hood(head):
    """The hood (see above): rows from the crown down past the chin round the head (shrink-wrapped over it and the ears with `HOOD_ROOM`
    to spare, the face open), a neck that falls straight from the jaw onto the cloak's neckline, and the cowl on the yoke's first rows."""
    b = head.b
    H = head.H
    Hb = b.height()
    cols = HOOD_COLS
    nose = b.P[b.in_zones("head")][np.argmax(b.P[b.in_zones("head"), 2])]
    cl = F.rgb(F.CLOAK)
    dark = tuple(int(c * .7) for c in cl)
    G.cloak_pieces(head.src, head.female)
    Xy, Ny, Jy, Wy = G._YOKE[(id(head.src), head.female)]
    # (on the yoke, closest at the cowl's edge, so it reads as the cloak's own cloth turned up into the hood)
    lift = np.linspace(.007, .004, HOOD_COWL + 1) * Hb
    cowl = Xy[:HOOD_COWL + 1] + Ny[:HOOD_COWL + 1] * lift[:, None, None]
    hp = b.P[b.in_zones("head")]
    cz = head.cz
    y_crown = head.top - .002 * H
    y_jaw = nose[1] - .075 * H
    y_face, h_face = nose[1] - .006 * H, .062 * H
    n_head = 12
    # (denser near the crown, where the dome turns)
    ys = y_crown - (y_crown - y_jaw) * np.linspace(0, 1, n_head) ** 1.4
    rows, cen = [], []
    for y in ys:
        # (the face's opening: an oval round the eyes, nose and mouth)
        f = 1 - ((y - y_face) / h_face) ** 2
        e = HOOD_FACE * np.sqrt(f) if f > 0 else 0.0
        dg = np.linspace(e, 360 - e, cols)
        # (the head's slice there; near the crown what is above it, the dome's cap)
        sel = (hp[:, 1] > y - .012 * H) & (hp[:, 1] < y + .012 * H)
        q = hp[sel][:, [0, 2]] if sel.sum() >= 8 else hp[hp[:, 1] > y - .02 * H][:, [0, 2]]
        # (roomy, less so at the crown's rim, where the dome rounds over)
        room = HOOD_ROOM * H * (.55 + .45 * min(1.0, (y_crown - y) / (.04 * H)))
        r = G.polar(G.hull2(q), np.array([0.0, cz]), np.radians(90 - dg)) + room
        rows.append(np.c_[np.sin(np.radians(dg)) * r, np.full(cols, y), cz + np.cos(np.radians(dg)) * r])
    X = np.array(rows)
    # (the dome over the crown: two rows rounding in above the first, so the top is round, not a lid)
    top = []
    for k_, f_ in ((.5, .95), (.8, .65)):
        r0 = X[0] - np.array([0, 0, cz])
        r0[:, 1] = 0
        top.append(np.array([0, 0, cz]) + r0 * f_ + np.array([0, y_crown + HOOD_ROOM * H * k_, 0]))
    X = np.r_[np.array(top[::-1]), X]
    ys = np.r_[[y_crown + HOOD_ROOM * H * .8, y_crown + HOOD_ROOM * H * .5], ys]
    n_head += 2
    # (below the crown the hood never narrows toward the jaw: it hangs from the head's widest round the neck)
    for i in range(1, n_head):
        rr = np.hypot(X[i, :, 0], X[i, :, 2] - cz)
        rp = np.hypot(X[i - 1, :, 0], X[i - 1, :, 2] - cz)
        if ys[i] < nose[1] + .03 * H:
            k = np.maximum(rr, rp * .995) / np.maximum(rr, 1e-9)
            X[i, :, 0] *= k
            X[i, :, 2] = cz + (X[i, :, 2] - cz) * k
    # below the head: from the head's widest ring (falling straight, behind and at the sides) down onto the yoke's row HOOD_COWL, a cone
    # over the neck and the cloak's neckline, column by column; it lies on the yoke where the shoulders rise into it (the shrink-wrap)
    r_env = np.hypot(X[n_head // 2:n_head, :, 0], X[n_head // 2:n_head, :, 2] - cz).max(0)
    r_j = np.hypot(X[-1, :, 0], X[-1, :, 2] - cz)
    k = np.maximum(r_j, r_env * .97) / np.maximum(r_j, 1e-9)
    X[-1, :, 0] *= k
    X[-1, :, 2] = cz + (X[-1, :, 2] - cz) * k
    n_neck = 4
    land = cowl[-1]
    neck = [X[-1] + (land - X[-1]) * t for t in np.linspace(0, 1, n_neck + 2)[1:-1]]
    X = np.r_[X, np.array(neck), land[None]]
    nr = len(X)
    fixed = np.zeros(nr, bool)
    fixed[-1] = True
    # shrink-wrap the head part over the head and the ears (no ear pokes through), smoothing between
    # (and the yoke's rows above where it lands, as the cloak lies on the shoulders)
    # (and the neck down to the neckline: the hood ends there, a thick neck under it stays covered)
    nk = b.P[(b.P[:, 1] < y_jaw) & (b.P[:, 1] > land[:, 1].min())]
    Q = np.r_[hp[hp[:, 1] > y_jaw - .03 * H], nk, cowl[:-1].reshape(-1, 3)]
    # (more room over the cloak's shoulders than over the head: the yoke moves with the torso, the hood's lower rows partly with the head)
    ramp = np.r_[np.full(n_head, .012), np.linspace(.016, .007, nr - n_head)]
    clear = np.repeat(ramp, cols) * H
    for it in range(24):
        du, dv = np.gradient(X, axis=0), np.gradient(X, axis=1)
        Nn = np.cross(dv, du)
        Nn /= np.maximum(np.linalg.norm(Nn, axis=2, keepdims=True), 1e-12)
        rad = X - np.array([0, 0, cz])
        rad[..., 1] = 0
        if (Nn * rad).sum() < 0:
            Nn *= -1
        V = X.reshape(-1, 3)
        Nf = Nn.reshape(-1, 3)
        push = np.zeros(len(V))
        for c0 in range(0, len(V), 64):
            d = Q[None] - V[c0:c0 + 64, None]
            al = (d * Nf[c0:c0 + 64, None]).sum(2)
            sd = np.linalg.norm(d - al[..., None] * Nf[c0:c0 + 64, None], axis=2)
            need = np.where((sd < .02 * H) & (al > -.05 * H) & (al < .05 * H), al + clear[c0:c0 + 64, None], -1)
            push[c0:c0 + 64] = np.clip(need.max(1), 0, .006 * H)
        push[np.repeat(fixed, cols)] = 0
        X = (V + Nf * push[:, None]).reshape(X.shape)
        if it < 22:
            Xs = X.copy()
            Xs[:, 1:-1] = (X[:, :-2] + 2 * X[:, 1:-1] + X[:, 2:]) / 4
            Xs[1:-1] = (Xs[:-2] + 2 * Xs[1:-1] + Xs[2:]) / 4
            Xs[fixed] = X[fixed]
            Xs[0] = X[0]
            X = Xs
    # (the crown closed by a point a little behind the top: the hood's peak)
    peak = np.array([0, y_crown + HOOD_ROOM * H * .98, cz - .006 * H])
    P = X.reshape(-1, 3)
    du, dv = np.gradient(X, axis=0), np.gradient(X, axis=1)
    Nn = np.cross(dv, du)
    Nn /= np.maximum(np.linalg.norm(Nn, axis=2, keepdims=True), 1e-12)
    rad = X - np.array([0, 0, cz])
    rad[..., 1] = 0
    if (Nn * rad).sum() < 0:
        Nn *= -1
    P2, T2, _, _, C2 = G.slab(P, nr, cols, Nn.reshape(-1, 3), .006 * Hb / 1.75, b, np.arange(len(b.P)), cl, edge_colour=dark)
    n0 = len(P2)
    P2 = np.r_[P2, [peak]]
    cap = np.array([[k, n0, k + 1] for k in range(cols - 1)])
    cn = np.cross(P2[cap[:, 1]] - P2[cap[:, 0]], P2[cap[:, 2]] - P2[cap[:, 0]])
    if cn[:, 1].sum() < 0:
        cap = cap[:, [0, 2, 1]]
    T2 = np.r_[T2, cap]
    C2 = np.r_[C2, np.array([cl] * len(cap), dtype=object)]
    # weights: the head bone over the head; the cowl the cloak's yoke's own (it moves with the cloak under it); the neck between them
    # eased from the cloak's neckline onto the head
    nj = len(b.jnames)
    hj = b.jnames.index("Head")
    Wg = np.zeros((nr, cols, nj))
    for i in range(nr):
        # (the yoke's weights nearest each point, more of them the lower it is: all of them at the cloak's neckline and below)
        yk = cowl.reshape(-1, 3)
        d = np.linalg.norm(X[i][:, None] - yk[None], axis=2)
        near = np.argmin(d, 1)
        y_neckline = cowl[0, :, 1]
        t = np.clip((y_jaw - X[i, :, 1]) / np.maximum(y_jaw - y_neckline, 1e-6), 0, 1) if i >= n_head - 1 else np.zeros(cols)
        if fixed[i]:
            t = np.ones(cols)
        Jn, Wn = Jy[:HOOD_COWL + 1].reshape(-1, 4)[near], Wy[:HOOD_COWL + 1].reshape(-1, 4)[near]
        for c4 in range(4):
            np.add.at(Wg[i], (np.arange(cols), Jn[:, c4]), Wn[:, c4] * t)
        Wg[i, :, hj] += 1 - t
    Wf = Wg.reshape(-1, nj)
    Wf = np.r_[Wf, Wf, [np.eye(nj)[hj]]][:len(P2)]
    J, W = G.top4(Wf)
    return [(P2, T2, J, W, C2)]


def eared_helmet(head, nose, colour, rim):
    """A helmet for a head with pointed ears: a dome round the whole head, the ears inside it (each height's slice of the head, ears and
    all, with a little room), down to the brow in front, below the ears at the sides and to the nape behind; the head bone's. Returns the
    piece and the middle of its front edge (where a nose guard hangs)."""
    b = head.b
    H = head.H
    hp = b.P[b.in_zones("head")]
    ear = b.ear_test(hp)
    cz = head.cz
    cols, n = 36, 11
    dg = np.linspace(-180, 180, cols, endpoint=False)
    y_crown = head.top - .002 * H
    brow = nose[1] + .05 * H
    side = min(hp[ear][:, 1].min() - .01 * H, head.top - .1 * H) if ear.any() else head.top - .1 * H
    back = head.top - .11 * H
    f = np.clip(np.cos(np.radians(dg)), 0, 1) ** 2
    g = np.clip(-np.cos(np.radians(dg)), 0, 1)
    y_b = f * brow + (1 - f) * (side * (1 - g) + back * g)
    room = .012 * H
    Y = np.zeros((n, cols))
    need = np.zeros((n, cols))
    for k in range(cols):
        Y[:, k] = y_crown - (y_crown - y_b[k]) * np.linspace(0, 1, n) ** 1.3
        for i, y in enumerate(Y[:, k]):
            sel = np.abs(hp[:, 1] - y) < .012 * H
            q = hp[sel][:, [0, 2]] if sel.sum() >= 8 else hp[hp[:, 1] > y - .02 * H][:, [0, 2]]
            need[i, k] = G.polar(G.hull2(q), np.array([0.0, cz]), np.radians(90 - dg[k:k + 1]))[0]
    # (round and smooth: the slices' radii, ears and all, below the crown's turn never narrower than above, smoothed round and down; never
    # closer than a little room to the head and the ears)
    R = need + room
    for i in range(3, n):
        R[i] = np.maximum(R[i], R[i - 1] * .99)
    for _ in range(4):
        R = (np.roll(R, 1, 1) + 2 * R + np.roll(R, -1, 1)) / 4
        R[1:-1] = (R[:-2] + 2 * R[1:-1] + R[2:]) / 4
        R = np.maximum(R, need + .5 * room)
    X = np.zeros((n, cols, 3))
    X[..., 0] = np.sin(np.radians(dg))[None] * R
    X[..., 1] = Y
    X[..., 2] = cz + np.cos(np.radians(dg))[None] * R
    # (the dome over the crown: rows rounding in above the first, closed by a point)
    top = []
    for k_, f_ in ((.5, .93), (.85, .6), (1.0, .25)):
        r0 = X[0] - np.array([0, 0, cz])
        r0[:, 1] = 0
        top.append(np.array([0, 0, cz]) + r0 * f_ + np.array([0, y_crown + room * k_, 0]))
    X = np.r_[np.array(top[::-1]), X]
    rows = len(X)
    P = X.reshape(-1, 3)
    rad = X - np.array([0, 0, cz])
    rad[..., 1] = (X[..., 1] - (head.top - .06 * H)).clip(0)
    out = (rad / np.maximum(np.linalg.norm(rad, axis=2, keepdims=True), 1e-9)).reshape(-1, 3)
    P2, T2, _, _, C2 = G.slab(P, rows, cols, out, .007 * H, b, np.arange(len(b.P)), colour, edge_colour=rim, closed=True)
    n0 = len(P2)
    P2 = np.r_[P2, [[0, y_crown + room * 1.05, cz]]]
    cap = np.array([[k, n0, (k + 1) % cols] for k in range(cols)])
    cn = np.cross(P2[cap[:, 1]] - P2[cap[:, 0]], P2[cap[:, 2]] - P2[cap[:, 0]])
    if cn[:, 1].sum() < 0:
        cap = cap[:, [0, 2, 1]]
    T2 = np.r_[T2, cap]
    C2 = np.r_[C2, np.array([colour] * len(cap), dtype=object)]
    J1, W1 = head_bone(b)
    J = np.repeat(J1[None], len(P2), 0)
    W = np.repeat(W1[None], len(P2), 0)
    front = X[-1, np.argmin(np.abs(dg))]
    return (P2, T2, J, W, C2), front


def headwear(head, kind):
    H = head.H
    b = head.b
    pieces = []
    metal, cloth, straw = F.rgb(F.METAL), F.rgb(F.CLOTH), F.rgb(F.STRAW)
    if kind == "helmet":
        nose = b.P[b.in_zones("head")][np.argmax(b.P[b.in_zones("head"), 2])]
        c = np.array([0, head.top - .062 * H, nose[2] - .006 * H])
        if getattr(b, "ear_test", None) is not None:
            # (pointed ears: a helmet round them, so they are under it)
            piece, front = eared_helmet(head, nose, metal, F.rgb(F.METAL_DARK))
            pieces.append(piece)
            c = np.array([0, front[1] - .016 * H, front[2] + .002 * H])
        elif getattr(b, "dragon", False):
            # (a dragonborn's: a cap over the skull above the eyes, open over the snout, no nose guard)
            tris = head.region(.035, .06, .09)
            pieces.append(shell(head, tris, crown_lift(head, .016 * H, .008 * H), metal, rim=F.rgb(F.METAL_DARK)))
            return pieces
        else:
            # (a round cap down to the brow and the ears, a rim, a nose guard: not a flat cap)
            tris = head.region(.05, .085, .1)
            pieces.append(shell(head, tris, crown_lift(head, .016 * H, .008 * H), metal, rim=F.rgb(F.METAL_DARK)))
        pieces.append(G.box(c, (.005 * H, .022 * H, .004 * H), np.eye(3), int(np.argmax(b.P[:, 1])), b, F.rgb(F.METAL_DARK)))
    elif kind == "hood":
        pieces += hood(head)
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


# Room round what grows out of a head (shares of the head's height measure): a piece is cut away nearer a horn than this, so the horn
# comes through a hole with a clean edge (hair, hoods and helmets alike); a beard nearer a tusk, so the tusk stays free.
HORN_ROOM = dict(hair=.006, beard=.008, headwear=.014)
TUSK_ROOM = .01


def room_for(body, head, slot, P, T, J, W, C):
    """The piece (P, T, J, W, C: colours per triangle) cut along the line `HORN_ROOM` round the horns and, on a beard, `TUSK_ROOM` round
    the tusks: triangles across it are split there (the new corners take the nearer end's weights), what is inside goes."""
    fields = []
    for pts, d in ((getattr(body, "horns", None), HORN_ROOM[slot]), (getattr(body, "tusks", None) if slot == "beard" else None, TUSK_ROOM)):
        if pts is not None and len(pts):
            fields.append((pts, d * head.H))
    if not fields:
        return P, T, J, W, C

    def field(X):
        f = np.full(len(X), np.inf)
        for pts, d in fields:
            for s0 in range(0, len(X), 2048):
                f[s0:s0 + 2048] = np.minimum(f[s0:s0 + 2048], np.sqrt(((X[s0:s0 + 2048, None, :] - pts[None]) ** 2).sum(-1).min(1)) - d)
        return f
    f = field(P)
    P, J, W = list(P), list(J), list(W)
    cache, Tn, Cn = {}, [], []

    def mid(a, b):
        key = (min(a, b), max(a, b))
        if key not in cache:
            t = f[a] / (f[a] - f[b])
            P.append(P[a] + (P[b] - P[a]) * t)
            near = a if t < .5 else b
            J.append(J[near])
            W.append(W[near])
            cache[key] = len(P) - 1
        return cache[key]
    for tri, c in zip(T, C):
        inside = f[tri] < 0
        if not inside.any():
            Tn.append(tri)
            Cn.append(c)
            continue
        if inside.all():
            continue
        # (the odd corner first: the one inside, or the one outside)
        k = int(np.where(inside if inside.sum() == 1 else ~inside)[0][0])
        a, b, cc = tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]
        vb, vc = mid(a, b), mid(a, cc)
        if inside[k] and inside.sum() == 1:
            Tn += [[vb, b, cc], [vb, cc, vc]]
            Cn += [c, c]
        else:
            Tn.append([a, vb, vc])
            Cn.append(c)
    return np.array(P), np.array(Tn, dtype=T.dtype).reshape(-1, 3), np.array(J), np.array(W), np.array(Cn, dtype=object) if isinstance(C, np.ndarray) and C.dtype == object else np.array(Cn)


def styles_of(spec):
    """The hair styles a body's head is offered."""
    return HAIR_STYLES + (() if spec["female"] else MEN_ONLY)


def build_all(bid, body, out):
    """Every hair style, beard (a man's) and headwear for body `bid` into out/models (a build: those of `bodies.BUILD_HEAD`); returns their
    piece definitions."""
    import bodies as B
    spec = B.BODIES[bid]
    _, p = spec["ids"]
    female = spec["female"]
    # (a dragonborn has scales, no hair and no beard)
    jobs = [] if spec.get("dragon") else [("hair", s, f"{p}_hair_{s}") for s in styles_of(spec)]
    if (not female or spec.get("beards")) and not spec.get("dragon"):
        jobs += [("beard", s, f"{p}_beard_{s}") for s in BEARDS]
    jobs += [("headwear", s, f"{p}_{s}") for s in HEADWEAR]
    if spec.get("build"):
        # (a build has only the pieces that lie on its body of its own; it wears its body's others)
        jobs = [j for j in jobs if (j[0], j[1]) in B.BUILD_HEAD]
    if spec.get("prep"):
        import meshprep
        # (the horns leave the head's zone on a copy: the body's own file keeps them)
        body = body.copy() if spec.get("horns") else body
        meshprep.head_prep(body, spec)
    defs = []
    import meshyhair
    for slot, style, name in jobs:
        if meshyhair.source_for(bid, slot, style):
            # (made of a Meshy-generated piece fitted by meshyhair.py: its file taken as it was fitted, its definition from the file)
            path = f"{out}/models/{name}.glb"
            meshyhair.take(bid, slot, style, path)
            print(f"  models/{name}.glb: fitted ({meshyhair.__name__}.py), {os.path.getsize(path) // 1024} KB", flush=True)
            defs.append(meshyhair.definition_of(path))
            continue
        head = Head(body.copy())
        head.src, head.female, head.race = body, female, spec["race"]
        pieces = {"hair": lambda: hair(head, style, female), "beard": lambda: beard(head, style), "headwear": lambda: headwear(head, style)}[slot]()
        P, T, J, W, C = G.merge(pieces)
        P, T, J, W, C = room_for(body, head, slot, P, T, J, W, C)
        N = mb.vertex_normals(P, T)
        cols = list(dict.fromkeys(tuple(c) for c in C))
        prim = np.array([cols.index(tuple(c)) for c in C])
        bones = getattr(head, "sway_bones", [])
        n = mb.write_piece(f"{out}/models/{name}.glb", head.b, name, P, N, T, J, W, colours=cols, prim_of=prim, bones=bones)
        print(f"  models/{name}.glb: {len(T)} triangles, {n // 1024} KB" + (f", {len(bones)} sway bones" if bones else ""), flush=True)
        label = {"hair": f"{style.capitalize()} hair", "beard": f"{style.capitalize()} beard"}.get(slot, style.replace("_", " ").capitalize())
        d = dict(id=name, name=f"{label} ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"],
                 part=dict(slot=slot, style=style if slot == "headwear" else f"{slot}_{style}", **({} if slot == "headwear" else {"offer": True})))
        if bones:
            kind = "beard" if slot == "beard" else "ponytail" if style == "ponytail" else "hair"
            d["sway"] = dict(HEAD_SWAY[kind], colliders=head_colliders(head, front=slot == "beard"))
        if slot in ("hair", "beard"):
            d["features"] = [dict(name="hair", shades=[list(HAIR), list(HAIR_DARK)], colors=[list(x) for x in G.HAIRS])]
        else:
            d["features"] = ([G.cloak_feature()] if style == "hood" else
                             [dict(name="clothing", shades=[list(F.rgb(F.CLOTH))], colors=[list(x) for x in G.CLOTHS])] if style == "wizard_hat" else [])
            d["part"]["hides"] = ["hair"]
        defs.append(d)
    return defs
