"""blender -b -P meshypieces_bl.py -- JOB.json: hair, beards and headwear built round a Meshy head (study 2, then the kit's pieces).

The second way, after the study of stage 1 (`meshystudy_bl.py`, whose helpers it uses): every piece is a volume with a real thickness
standing off the skin, its locks cut into it along the way the hair lies, and long hair, long beards and hoods laid over the body (`body`:
the outfit's file, the head's build) instead of hanging in the air:
- **the scalp** (`scalp`): a closed shell over the skull from rays out of the head's middle; its thickness at each place is the style's
  (`hair_thick`): nothing below the hairline, a short clean rise at the hairline (a lip of a few millimetres, the clear edge), full on top;
  the locks are ridges along the hair's flow (`ridges`: the lines from a pole, the crown's whorl, the parting, the tie, down over the head)
  and their tips break the hairline;
- **hanging hair** (`hanging`): a few wide locks, each three flat strands side by side, laid down from under the scalp's edge by
  `drape` (a rope falling under gravity, pushed out of the head and the body): over the ears, the neck and the shoulders, in front of or
  behind them as they fall;
- **beards** (`beard`): a shell over the jaw and cheeks from rays (as the stage 1 mask), its outside filled downwards from the jaw (a beard
  hangs from the jaw instead of following the throat: no notch under the jaw), thicker at the chin, with vertical locks and a lower edge of
  lock tips; the long beard hangs in front of the chest to a point; the moustache two tapering locks;
- **headwear**: parts of their own colours made separately (a dome, a band, a brim, plates), each remeshed alone and joined, so every
  edge between two colours is a clean line; the hood a cloth laid over the head and the shoulders (`hood`), with folds.
Each item of the job: {"kind", "style", "file"}; the pictures read static GLBs (rest pose). Model axes x, y up, z forward."""
import json
import math
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

job = json.load(open(sys.argv[sys.argv.index("--") + 1]))
sys.path.insert(0, job["kit"])
import meshystudy_bl as S  # noqa: E402
from figure import APRON, CLOTH, CLOTH_DARK, HAIR, HORN_DARK, HORN_TIP, LEATHER, LEATHER_DARK, METAL, METAL_DARK, STRAW, TRIM  # noqa: E402

B, Mo, K, smoothstep, tube, new_obj, finish, export = S.B, S.Mo, S.K, S.smoothstep, S.tube, S.new_obj, S.finish, S.export
UP = np.array([0.0, 1.0, 0.0])


def unit(v):
    v = np.asarray(v, float)
    return v / max(np.linalg.norm(v), 1e-12)


def lerp(a, b, t):
    return a + (b - a) * t


# ---------------------------------------------------------------- the body: what long hair, beards and hoods lie on
class Coll:
    """The head's and the body's surfaces: points pushed out of them to a distance, and how far out they reach at a height."""

    def __init__(self, h, body):
        self.h = h
        self.trees = [h.tree] + ([body] if body is not None else [])
        self.body = body

    def push(self, p, r):
        p = np.asarray(p, float)
        for _ in range(3):
            moved = False
            for t in self.trees:
                loc, nrm, _, dist = t.find_nearest(B(p))
                if loc is None:
                    continue
                q = Mo(loc)
                n = np.array([nrm.x, nrm.z, -nrm.y])
                s = float((p - q) @ n)
                if s < r - 1e-6 and dist / K < .2:
                    p = q + n * r
                    moved = True
            if not moved:
                break
        return p

    def normal(self, p):
        best = None
        for t in self.trees:
            loc, nrm, _, dist = t.find_nearest(B(p))
            if loc is not None and (best is None or dist < best[0]):
                best = (dist, np.array([nrm.x, nrm.z, -nrm.y]))
        return best[1] if best else UP

    def reach(self, az, y, trees=None):
        """How far from the head's vertical axis the surfaces reach at height y towards azimuth az (0: none there)."""
        C = self.h.C
        d = np.array([math.sin(az), 0, math.cos(az)])
        o = np.array([C[0], y, C[2]]) + d * .6
        out = 0.0
        for t in trees or self.trees:
            hit = t.ray_cast(B(o), Vector((-d[0], d[2], 0.0)))
            if hit[0] is not None:
                q = Mo(hit[0])
                out = max(out, float(np.hypot(q[0] - C[0], q[2] - C[2])))
        return out


def drape(coll, p0, d0, n, seg, r, stiff=(.85, .1), side=None):
    """A rope from p0 falling under gravity: each step leans from its last direction towards down (`stiff` from its root to its tip), is
    pushed out of the head and the body to `r`, and keeps its length. `side`: a sideways push (outwards from the head) on each step, so a
    lock fans out over a shoulder instead of all falling on one line."""
    pts = [np.asarray(p0, float)]
    d = unit(d0)
    for k in range(n):
        t = k / max(1, n - 1)
        s = lerp(stiff[0], stiff[1], t)
        dn = unit(d * s + np.array([0, -1.0, 0]) * (1 - s) + (side if side is not None else 0))
        q = coll.push(pts[-1] + dn * seg, r)
        d = unit(q - pts[-1])
        q = coll.push(pts[-1] + d * seg, r)
        pts.append(q)
    return pts


def frames(coll, pts):
    """Along a path: the tangent, the surface's normal it lies on (made square to the tangent) and the side (their cross product)."""
    out = []
    for i, p in enumerate(pts):
        t = unit(pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)])
        n = coll.normal(p)
        n = unit(n - t * (n @ t))
        out.append((t, n, unit(np.cross(t, n))))
    # (the normal smoothed along the path: a lock does not twist at every bump under it)
    for _ in range(4):
        sm = []
        for i in range(len(out)):
            a, b = out[max(i - 1, 0)][1], out[min(i + 1, len(out) - 1)][1]
            t = out[i][0]
            n = unit(out[i][1] * 2 + a + b)
            n = unit(n - t * (n @ t))
            sm.append((t, n, unit(np.cross(t, n))))
        out = sm
    return out


def lock(bm, coll, path, width, thick, strands=3, rng=None, tip=.25, lift=0.0, ends=(.8, 1.0), root=0.0):
    """A wide lock along a path: `strands` flat strands side by side (each its share of the width, their grooves between), tapering over
    the last `tip` of the length to points that end at different lengths (`ends`)."""
    rng = rng or np.random.default_rng(0)
    fr = frames(coll, path)
    n = len(path)
    for s in range(strands):
        off = (s - (strands - 1) / 2) / strands
        end = int(round(n * lerp(ends[0], ends[1], rng.random()))) if strands > 1 else n
        end = max(3, min(n, end))
        pts, rr, fl = [], [], []
        for i in range(end):
            u = i / max(1, end - 1)
            taper = (1 - smoothstep(1 - tip, 1.0, u) * .8) * (1 if not root else .3 + .7 * smoothstep(0, root, u))
            w = width[i] if hasattr(width, "__len__") else width
            th = thick[i] if hasattr(thick, "__len__") else thick
            t_, nn, side = fr[i]
            pts.append(path[i] + side * off * w * (1 - .45 * smoothstep(1 - tip, 1, u)) + nn * (th * .5 + lift))
            r = w / strands * .62 * taper + .0008
            rr.append(r)
            fl.append((nn, min(1.0, th / (2 * r)) if r > 0 else 1.0))
        tube(bm, pts, rr, seg=10, flat=fl)


# ---------------------------------------------------------------- the scalp
def ridges(h, axis_pt, p, n=34, warp=.18, seed=0.0):
    """Locks across the hair's flow: the flow runs along the lines from the pole `axis_pt` (seen from the head's middle) over the head; the
    lateral coordinate is the angle about that pole. Returns (ridge 0..1, 1 on a lock's middle; the pole's nearness 0..1)."""
    A = unit(np.asarray(axis_pt) - h.C)
    e1 = unit(np.cross(A, [0.31, 0.0, 0.95] if abs(A[1]) > .5 else [0, 1.0, 0]))
    e2 = np.cross(A, e1)
    d = unit(p - h.C)
    lon = math.atan2(float(d @ e2), float(d @ e1))
    pol = math.acos(max(-1.0, min(1.0, float(d @ A))))
    lon += warp * math.sin(5 * lon + seed) + .22 * math.sin(2.3 * pol + 3 * lon + seed)
    g = .5 + .5 * math.cos(n * lon)
    return g ** .5, pol


def scalp(h, thick, na=240, ne=110, el0=-1.15):
    """The closed hair shell (rays from the head's middle: azimuth all round, elevation from el0 to the top): `thick(p, az, el)` is the hair's
    thickness there; where it is 0 the outside lies on the inside (no volume: the remesh leaves nothing)."""
    bm = bmesh.new()
    els = list(np.linspace(el0, 1.5, ne))
    azs = np.linspace(-math.pi, math.pi, na + 1)[:-1]

    def pair(az, el):
        d = h.dir(az, el)
        p = h.surf(d)
        t = thick(p, az, el)
        off = max(t, 0.0) - .0015 * (1 - smoothstep(0.0, .0015, t))
        return bm.verts.new(B(p + d * off)), bm.verts.new(B(p - d * .0015))
    O, I = [], []
    for el in els:
        row = [pair(az, el) for az in azs]
        O.append([a for a, _ in row])
        I.append([b for _, b in row])
    top_o, top_i = pair(0.0, math.pi / 2)
    for k in range(ne - 1):
        for i in range(na):
            j = (i + 1) % na
            bm.faces.new((O[k][i], O[k][j], O[k + 1][j], O[k + 1][i]))
            bm.faces.new((I[k][i], I[k + 1][i], I[k + 1][j], I[k][j]))
    for i in range(na):
        j = (i + 1) % na
        bm.faces.new((O[-1][i], O[-1][j], top_o))
        bm.faces.new((I[-1][j], I[-1][i], top_i))
        bm.faces.new((I[0][i], I[0][j], O[0][j], O[0][i]))
    return bm


def hair_line(h, style):
    """The hairline's height by azimuth (0 the front, pi the back): key points (azimuth as a share of the ear's, height as a share of the
    head's), then wavy a little."""
    ae = abs(math.atan2(h.ear_out, h.ear_z - h.C[2]))
    t = lambda y: (y - h.chin) / h.H  # noqa: E731
    et = t(h.ear_top)
    if style in ("long",):
        # (the locks hang from over the ears and the back of the head: the scalp goes on under them down to the nape; the front edge
        # arches up at the temples, as a hairline does, instead of running straight across)
        keys = [(0, .81), (.3, .80), (.6, .755), (ae - .6, .70), (ae - .42, et - .02), (ae - .15, et - .04), (ae + .25, et - .1), (ae + .6, .45), (2.5, .38), (math.pi, .36)]
    elif style == "ponytail":
        keys = [(0, .80), (.45, .78), (ae - .55, .69), (ae - .32, et + .03), (ae, et + .07), (ae + .38, et + .02), (ae + .62, .40), (2.5, .34), (math.pi, .32)]
    elif style == "bun":
        keys = [(0, .80), (.45, .78), (ae - .55, .69), (ae - .32, et + .03), (ae, et + .07), (ae + .38, et + .02), (ae + .62, .42), (2.5, .36), (math.pi, .35)]
    elif style == "under":
        # (the hair under a hat: from just over the ears round the back, nothing in front)
        keys = [(0, 1.2), (ae - .7, 1.2), (ae - .3, et + .03), (ae, et + .06), (ae + .38, et + .01), (ae + .62, .40), (2.5, .33), (math.pi, .31)]
    else:
        keys = [(0, .795), (.45, .775), (ae - .62, .70), (ae - .5, .53), (ae - .4, et + .0), (ae - .3, et + .03), (ae, et + .07), (ae + .38, et + .02), (ae + .62, .40),
                (2.5, .33), (math.pi, .305)]
    xs, ys = [k[0] for k in keys], [k[1] for k in keys]

    def y_of(az):
        a = abs((az + math.pi) % (2 * math.pi) - math.pi)
        return h.chin + h.H * float(np.interp(a, xs, ys))
    return y_of, ae


def hair_thick(h, style, y_of, pole, n_ridge=34, full=.012, side=.006, nape=.0035, lip=.0024, tips=.005, depth=.4, front=0.0, seed=0.0, soft=0.0):
    """The scalp's thickness: none under the hairline (moved down at each lock's middle by `tips`: the locks' points), a clean lip at the
    hairline rising over 3 mm, then growing up the head to `full` on top (`side` over the ears, `nape` at the back's edge); the locks cut
    `depth` of it."""
    sc = h.H / .26

    def f(p, az, el):
        g, pol = ridges(h, pole, p, n_ridge, seed=seed)
        fade = smoothstep(.12, .45, pol)                                   # (no locks at the pole: the whorl)
        yl = y_of(az) - tips * sc * g * fade
        s = p[1] - yl
        if s < -.001:
            return 0.0
        back = max(0.0, -math.cos(az))
        sidew = abs(math.sin(az))
        base = lerp(lerp(full, side, sidew), nape, back * .5) if s < .03 * sc else full
        # (`soft`: at the front the hair thickens slowly from the hairline, a thin edge instead of a ledge)
        grow = smoothstep(0.0, (.07 + soft * smoothstep(.2, 1.0, math.cos(az))) * sc, s)
        t = (lip + (lerp(lerp(side, nape, back), full, smoothstep(.0, .09 * sc, s)) - lip) * grow) * sc
        t += front * sc * smoothstep(.3, 1.0, math.cos(az)) * smoothstep(.02, .08, s)
        t *= 1 - depth * (1 - g) * fade * smoothstep(0, .01, s)
        return t * smoothstep(-.001, .0025, s)
    return f


def hanging(h, coll, bm, y_of, rng, length, ears_out=False):
    """Long hair below the scalp: a hull hanging from the head (at each azimuth as far out as the head is above it: over the ears, straight
    past the jaw, or round the skull with the ears through it, `ears_out`), lying on the back and resting on the shoulders (the body), cut
    into overlapping masses: panels of a lens-shaped section, every other one standing a little further out and each a little wider than its
    place, with the strands' grooves in them and their lower ends at their own lengths in a few points; open at the face."""
    sc = h.H / .26
    C = h.C
    edge = math.acos(.4)                                                   # (the hair's front edge, at the temple)
    span = 2 * math.pi - 2 * edge
    npan = 11
    ny = 90
    y0 = h.crown - .03 * h.H                                               # (the masses start on the top of the head, on the scalp)
    yb = h.chin - length * sc                                              # (the longest one's end)
    Y = np.linspace(y0, yb, ny)

    def skull_r(az, y):
        if job.get("horns"):
            # (a tiefling's: from the skull with the horns taken off, the horns come out through it and stand over it)
            yy = min(y, h.crown - .01)
            if yy < h.chin + .3 * h.H:
                return coll.reach(az, y, [h.tree])
            el = math.atan2(yy - C[1], .085 * h.H / .26)
            return globals()["skull_r"](h, h.dir(az, el)) * math.cos(el)
        if not ears_out:
            return coll.reach(az, y, [h.tree])
        d = np.array([math.sin(az), 0, math.cos(az)])
        hit = h.ray(np.array([C[0], min(y, h.crown - .01), C[2]]), d)
        return float(np.hypot(hit[0] - C[0], hit[2] - C[2])) if hit is not None else 0.0
    na = 140
    azs = np.linspace(edge - .1, 2 * math.pi - edge + .1, na)
    Rh = np.array([[skull_r(az, y) for y in Y] for az in azs])
    # hanging: what stands out higher up carries down (with a slope: the hair leans out towards what is lower, the ears, instead of stepping)
    Rc = Rh.copy()
    for k in range(ny):
        below = Rh[:, k:] - (Y[k] - Y[k:])[None, :] / 1.6
        Rc[:, k] = np.maximum(Rh[:, k], below.max(axis=1))
    R = np.maximum.accumulate(Rc, axis=1)
    pad = 6
    P = np.pad(R, ((pad, pad), (0, 0)), mode="edge")
    R = np.maximum(np.mean([P[k:k + na] for k in range(2 * pad + 1)], axis=0), R)
    # the body: the hair lies on the back and the shoulders; where the shoulder stands out far past it the mass ends there (rests on it)
    if coll.body is not None:
        Rb = np.array([[coll.reach(az, y, [coll.body]) for y in Y] for az in azs])
    else:
        Rb = np.zeros_like(R)
    base = R + .009 * sc
    stop = np.full(na, ny)
    for i in range(na):
        for k in range(ny):
            if Rb[i, k] > 0 and Rb[i, k] + .006 * sc > base[i, k]:
                if Rb[i, k] - base[i, k] > .03 * sc:
                    stop[i] = k                                             # (the shoulder: the hair rests on it and ends)
                    break
                base[i, k:] = np.maximum(base[i, k:], Rb[i, k] + .006 * sc)
    # (where the shoulders stop the hair, the stops smoothed round the head: neighbouring columns end together, no steps)
    stop_f = stop.astype(float)
    for _ in range(6):
        stop_f = np.minimum(stop_f, .25 * np.roll(stop_f, 1) + .5 * stop_f + .25 * np.roll(stop_f, -1))
    stop = stop_f.astype(int)
    lens = rng.random(npan + 1)
    for pnl in range(npan):
        a_lo = edge + span * pnl / npan
        a_hi = edge + span * (pnl + 1) / npan
        mid = (a_lo + a_hi) / 2
        half = (a_hi - a_lo) / 2 * 1.22                                    # (each wider than its place: they overlap)
        layer = (pnl % 2) * .0075 * sc + .002 * sc * rng.random()          # (every other one further out: masses, not a sheet)
        back = max(0.0, -math.cos(mid))
        L = (.55 + .45 * back) * (.85 + .15 * lens[pnl])                  # (its share of the longest length)
        nu = 15
        us = np.linspace(-1, 1, nu)
        # (where each column of the panel ends: the panel's length less a few rounded points)
        npts = 2 + (pnl % 2)
        cols = []
        for u in us:
            az = mid + u * half
            i = int(np.clip(np.searchsorted(azs, az), 0, na - 1))
            tip = abs(math.sin(math.pi * npts * (u + 1) / 2)) ** .7
            Lu = L - (1 - tip) * .025 - .012 * abs(u) ** 2
            last = min(stop[i], ny)
            end_t = min(Lu, (last - 1) / (ny - 1))                          # (where this column ends: its length, or the shoulder)
            col = []
            for k in range(ny):
                t = k / (ny - 1)
                if t > Lu or k >= last:
                    break
                tt = t / max(end_t, 1e-3)                                    # (the taper runs to the column's own end: no blunt ends)
                lens_ = math.sqrt(max(0.0, 1 - u * u))                     # (the section: thickest in the middle, nothing at its sides)
                groove = 1 - .35 * (1 - (.5 + .5 * math.cos(3 * math.pi * u)) ** .6)
                fade_in = smoothstep(Y[0], Y[0] - .05 * sc, Y[k])           # (it grows out of the scalp)
                thick = .013 * sc * (.25 + .75 * lens_) * groove * (1 - .8 * smoothstep(.55, 1.0, tt)) * fade_in + .0004
                r = base[i, k] + layer * fade_in + .003 * sc * math.sin(math.pi * min(1.0, tt * 1.2)) * fade_in
                r -= .004 * sc * smoothstep(.75, 1.0, tt)                   # (the ends curl in a little, towards the body)
                d = np.array([math.sin(az), 0, math.cos(az)])
                col.append((np.array([C[0], Y[k], C[2]]) + d * (r + thick / 2), np.array([C[0], Y[k], C[2]]) + d * (r - thick / 2)))
            cols.append(col)
        for j in range(nu - 1):
            a_, b_ = cols[j], cols[j + 1]
            n_ = min(len(a_), len(b_))
            if n_ < 3:
                continue
            Vo_a = [bm.verts.new(B(p)) for p, _ in a_[:n_]]
            Vi_a = [bm.verts.new(B(q)) for _, q in a_[:n_]]
            Vo_b = [bm.verts.new(B(p)) for p, _ in b_[:n_]]
            Vi_b = [bm.verts.new(B(q)) for _, q in b_[:n_]]
            for k in range(n_ - 1):
                bm.faces.new((Vo_a[k], Vo_a[k + 1], Vo_b[k + 1], Vo_b[k]))
                bm.faces.new((Vi_a[k], Vi_b[k], Vi_b[k + 1], Vi_a[k + 1]))
                bm.faces.new((Vo_a[k], Vi_a[k], Vi_a[k + 1], Vo_a[k + 1]))
                bm.faces.new((Vo_b[k], Vo_b[k + 1], Vi_b[k + 1], Vi_b[k]))
            bm.faces.new((Vo_a[0], Vo_b[0], Vi_b[0], Vi_a[0]))
            bm.faces.new((Vo_a[-1], Vi_a[-1], Vi_b[-1], Vo_b[-1]))


def hair(h, coll, style, ears_out=False):
    sc = h.H / .26
    rng = np.random.default_rng(5)
    if style == "mohawk":
        return mohawk(h, coll)
    y_of, ae = hair_line(h, style)
    if style == "short":
        pole = np.array([h.x0 + .25 * h.half, h.crown - .05 * h.H, h.back + .3 * (h.front - h.back)])
        th = hair_thick(h, style, y_of, pole, n_ridge=38, full=.015, side=.0065, nape=.0032, lip=.0022, tips=.006, front=.004)
    elif style == "long":
        # (parted at the side, near the front: the locks sweep back and down from the parting, no straight fringe across the brow)
        pole = np.array([h.x0 + .38 * h.half, h.crown - .06 * h.H, h.back + .78 * (h.front - h.back)])
        th = hair_thick(h, style, y_of, pole, n_ridge=40, full=.012, side=.010, nape=.009, lip=.0008, tips=.007, front=.0, soft=.09)
    elif style in ("ponytail", "bun"):
        tie = np.array([h.x0, h.chin + (.66 if style == "ponytail" else .86) * h.H, h.back - .004])
        pole = tie
        th = hair_thick(h, style, y_of, tie, n_ridge=36, full=.0075, side=.0055, nape=.0045, lip=.002, tips=.003, depth=.35)
    else:
        raise SystemExit(f"no hair style {style}")
    bm = scalp(h, th)
    if style == "long":
        hanging(h, coll, bm, y_of, rng, .2, ears_out=ears_out)
    parts = []
    if style == "ponytail":
        tie = np.array([h.x0, h.chin + .66 * h.H, h.back - .004])
        tail(h, coll, bm, tie, rng)
        parts.append(band(h, tie + np.array([0, 0, -.012 * sc]), np.array([0, -.25, -1.0]), .0145 * sc, .009 * sc))
    if style == "bun":
        tie = np.array([h.x0, h.chin + .86 * h.H, h.back + .01])
        bun(h, bm, tie, rng)
    ob = new_obj("hair", bm)
    ob = finish(ob, HAIR, .0009, smooth=2, faces=9000 if style in ("long", "ponytail") else 7000)
    return [ob] + parts


def tail(h, coll, bm, tie, rng):
    """The ponytail: from the tie a little out, then falling over the nape and the back: a bundle of nine locks, full under the tie,
    twisted a little round its middle, its points parting at the end."""
    sc = h.H / .26
    start = tie + np.array([0, -.004, -.014 * sc])
    path = drape(coll, start, np.array([0, -1.0, -.55]), 26, .22 * sc / 26, .017 * sc, stiff=(.45, .03))
    fr = frames(coll, path)
    n = len(path)
    for s in range(11):
        a0 = 2 * math.pi * s / 11 + .3 * rng.random()
        ring = .55 + .45 * (s % 3 != 0)
        pts, rr = [], []
        end = int(n * (.9 + .1 * rng.random()))
        for i in range(end):
            u = i / (n - 1)
            R = (.019 + .011 * math.sin(math.pi * min(1.0, u / .45))) * sc * (1 - .35 * u ** 1.5) * (1 + .2 * smoothstep(.7, 1, u))
            a = a0 + 1.1 * u
            t_, nn, side = fr[i]
            pts.append(path[i] + (side * math.cos(a) + nn * math.sin(a) * .75) * R * ring)
            rr.append((.0088 * (1 - .55 * smoothstep(.5, 1, u)) + .001) * sc)
        tube(bm, pts, rr, seg=10)


def bun(h, bm, c, rng):
    """A bun: a lock wound round a ball sitting on the back of the head, six turns from its foot over its top."""
    sc = h.H / .26
    p = h.surf(c - h.C)
    n = h.normal(p)
    Rb = .027 * sc
    o = p + n * Rb * .55
    e1 = unit(np.cross(n, [1.0, 0, 0]))
    e2 = np.cross(n, e1)
    pts, rr = [], []
    for i in range(240):
        u = i / 239
        th = .25 + 2.55 * u                                                # (from the foot, near the head, to over the top)
        a = 6 * 2 * math.pi * u
        q = o + (e1 * math.cos(a) + e2 * math.sin(a)) * Rb * math.sin(min(th, math.pi * .98)) * .95 - n * Rb * math.cos(th) * .85
        pts.append(q)
        rr.append((.0062 + .0015 * math.sin(math.pi * u)) * sc)
    tube(bm, pts, rr, seg=10)
    # the ball under the coil (no holes between the turns)
    tube(bm, [o - n * Rb * .6, o + n * Rb * .55], [Rb * .75, Rb * .7], seg=16)


def mohawk(h, coll):
    """A crest from the brow over the crown to the nape: a strip of short hair along the middle of the skull, and on it rows of flat locks
    standing up, three side by side, swept back, highest over the crown."""
    sc = h.H / .26
    rng = np.random.default_rng(9)
    y_of, ae = hair_line(h, "short")
    w = .017 * sc

    def strip(p, az, el):
        x = abs(p[0] - h.x0)
        if p[1] < y_of(az) or x > w + .004:
            return 0.0
        # (narrower and thinner down the back of the head: the locks, not the strip, make the crest there)
        bk = smoothstep(0.0, -.6, math.cos(az)) * smoothstep(h.crown - .25 * h.H, h.crown - .6 * h.H, p[1])
        ww = w * (1 - .45 * bk)
        return .006 * sc * (1 - .5 * bk) * smoothstep(ww + .003, ww - .004, x) * smoothstep(y_of(az) - .001, y_of(az) + .006, p[1])
    bm = scalp(h, strip)
    nrow = 18
    for k in range(nrow):
        u = k / (nrow - 1)
        el = lerp(1.15, -.55, u)                                           # (in the middle plane: from over the brow to the nape)
        d = unit(np.array([0, math.sin(el + .4), math.cos(el + .4)]))
        p = h.surf(d)
        if p[1] < y_of(math.pi if d[2] < 0 else 0.0) + .01:
            continue
        nrm = h.normal(p)
        back = unit(np.cross([1.0, 0, 0], nrm))
        hgt = (.03 + .022 * math.sin(math.pi * min(1.0, u * 1.15))) * sc * (1 - .4 * smoothstep(.65, 1, u)) * (.88 + .24 * rng.random())
        sweep = .75 - .4 * smoothstep(.5, .95, u)                          # (down the back they stand off the head: points, not a flat bar)
        # (three locks a row fanning out, the outer ones leaning off the middle and lower, rows staggered: from behind a crest of
        # separate points, not one slab)
        for j in (-1, 0, 1):
            pts, rr = [], []
            jj = j + (.35 if k % 2 else -.35) * (j == 0)
            off = np.array([1.0, 0, 0]) * jj * w * .42
            lean = np.array([1.0, 0, 0]) * jj * .45
            hh = hgt * ((1.0 if j == 0 else .72) * (.85 + .3 * rng.random())) * (1 - .1 * (k % 2))
            for i in range(10):
                t = i / 9
                pts.append(p + off * (1 - .3 * t) + nrm * (hh * t + .002) + back * (hh * sweep * t * t) + lean * hh * t * t)
                rr.append(((.013 if j else .015) * (1 - .82 * t ** 1.1) + .0007) * sc)
            ax = unit(np.array([1.0, 0, 0]) + lean * .8)
            tube(bm, pts, rr, seg=12, flat=[(ax, .38)] * len(pts))
    ob = new_obj("mohawk", bm)
    return [finish(ob, HAIR, .0009, smooth=2, faces=7000)]


def band(h, c, axis, r, w, colour=TRIM):
    """A band round a ponytail (a short thick ring)."""
    bm = bmesh.new()
    a = unit(axis)
    tube(bm, [c - a * w / 2, c + a * w / 2], [r, r], seg=20)
    ob = new_obj("band", bm)
    return finish(ob, colour, .0007, smooth=2, faces=800)


# ---------------------------------------------------------------- beards
def beard(h, coll, style, tusks=None):
    """The beard: a shell over the jaw and the cheeks (the stage 1 mask's edges: the cheek line, the mouth free, the sideburns in front of
    the ears), filled downwards from the jaw so it hangs instead of following the throat, thicker at the chin, its locks vertical, its
    lower edge a row of points; the long one hangs in front of the chest and narrows to a point."""
    sc = h.H / .26
    mouth_y, chin, H = h.mouth_y, h.chin, h.H
    cheek = mouth_y + .17 * H
    lips = min(.14 * H, .5 * h.half)
    long_ = False                                       # (the long beard is the short one's volume and the locks hanging from it)

    def ridge(az):
        return (.5 + .5 * math.cos(56 * az + .3 * math.sin(7 * az))) ** .5

    def mask(p):
        x, y, z = p[0] - h.x0, p[1], p[2]
        az = abs(h.az_of(p))
        # (behind the jaw's angle none: only the sideburn, in front of the ear, goes further back)
        m = smoothstep(1.62, 1.42, az) if y > h.ear_low - .01 else smoothstep(1.4, 1.2, az)
        line = float(np.interp(az, [0, .32, .7, 1.75], [mouth_y + .05 * H, mouth_y + .07 * H, cheek, cheek + .2 * H]))
        m *= smoothstep(line + .002, line - .006, y)
        if h.ear_low - .012 < y < h.ear_top + .01:
            m *= smoothstep(1.42, 1.25, az)
        ex, ey = x / lips, (y - (mouth_y - .006 * H)) / (.05 * H)
        if z > h.C[2]:
            m *= smoothstep(.85, 1.1, math.hypot(ex, ey))
        if tusks:
            dt = min(np.linalg.norm(p - np.array(t)) for t in tusks)
            m *= smoothstep(.0055, .0105, dt)                              # (close round the tusk: no ring of bare skin)
        return m
    # the bottom edge (model y by azimuth): under the chin at the front, rising along the jaw to behind its angle; lower and pointed for
    # the long beard; its points
    def bottom(az):
        a = abs(az)
        if long_:
            b = float(np.interp(a, [0, .3, .7, 1.05, 1.4], [chin - .21 * sc, chin - .175 * sc, chin - .1 * sc, chin - .03 * sc, chin + .1 * H]))
        else:
            b = float(np.interp(a, [0, .6, 1.05, 1.4], [chin - .032 * sc, chin - .026 * sc, chin - .006 * sc, chin + .1 * H]))
        return b - .008 * sc * (.5 + .5 * math.cos(26 * az + .5 * math.sin(5 * az))) ** 2
    azs = np.linspace(-1.95, 1.95, 200)
    els = np.linspace(-1.5, .45, 150)
    na, ne = len(azs), len(els)
    C = h.C
    # (per column: the skin, the grown shell, then filled downwards; rows from the top)
    R = np.zeros((na, ne))
    R0 = np.zeros((na, ne))
    M = np.zeros((na, ne))
    for i, az in enumerate(azs):
        for k, el in enumerate(els):
            d = h.dir(az, el)
            p = h.surf(d)
            r0 = float(np.linalg.norm(p - C))
            m = mask(p)
            t = (.0045 + .008 * smoothstep(mouth_y, chin, p[1]) * (1.4 if long_ else 1.0)) * sc
            t *= 1 - .35 * (1 - ridge(az)) * smoothstep(mouth_y, mouth_y - .03 * sc, p[1])
            R0[i, k], M[i, k] = r0, m
            R[i, k] = r0 + t * m
    slope = -.25 if long_ else .55                                         # (how far the hanging part's front leans in per unit down)
    for i, az in enumerate(azs):
        bt = bottom(az)
        rho_a = y_a = None
        for k in range(ne - 1, -1, -1):
            el = els[k]
            y = C[1] + R[i, k] * math.sin(el)
            if abs(az) < 1.35 and rho_a is not None and (M[i, min(k + 1, ne - 1)] > .3 or y < chin + .02):
                den = math.cos(el) - slope * math.sin(el)
                need = (rho_a - slope * (y_a - C[1])) / max(den, 1e-3)
                if den > .08 and R[i, k] < need < R0[i, k] + .3 * sc:
                    R[i, k] = need
                    M[i, k] = max(M[i, k], 1.0)
            y = C[1] + R[i, k] * math.sin(el)
            if y < bt:
                R[i, k] = R0[i, k]
                M[i, k] = 0.0
                rho_a = None
                continue
            if M[i, k] > .3:
                rho_a, y_a = R[i, k] * math.cos(el), y
                if long_:
                    # (the long beard keeps off the chest)
                    rb = coll.reach(az, y, [coll.body]) if coll.body is not None else 0.0
                    if rb > 0 and rho_a < rb + .01 * sc:
                        rho_a = rb + .01 * sc
                        if math.cos(el) > .15:
                            R[i, k] = max(R[i, k], rho_a / math.cos(el))
    # (smoothed sideways, so the columns' fills meet without steps)
    Rs = R.copy()
    for _ in range(3):
        Rs[1:-1] = .25 * Rs[:-2] + .5 * Rs[1:-1] + .25 * Rs[2:]
    R = np.where(M > 0, np.clip(Rs, R0, R0 + .3 * sc), R0)
    # (nothing below the bottom edge: a column smoothed by its neighbours is cut back to it)
    for i, az in enumerate(azs):
        bt = bottom(az)
        for k, el in enumerate(els):
            if el < 0 and C[1] + R[i, k] * math.sin(el) < bt:
                R[i, k] = max(R0[i, k], (C[1] - bt) / -math.sin(el))
    if job.get("debug"):
        Y0 = np.array([[C[1] + R0[i, k] * math.sin(el) for k, el in enumerate(els)] for i in range(na)])
        Y1 = np.array([[C[1] + R[i, k] * math.sin(el) for k, el in enumerate(els)] for i in range(na)])
        print("BEARD y skin", Y0.min(), Y0.max(), "outer", Y1.min(), Y1.max(), "R0 max", R0.max(), flush=True)
    bm = bmesh.new()
    outer = [[bm.verts.new(B(C + h.dir(az, el) * (R[i, k] - (0 if R[i, k] > R0[i, k] + 1e-4 else .0015)))) for k, el in enumerate(els)] for i, az in enumerate(azs)]
    inner = [[bm.verts.new(B(C + h.dir(az, el) * (R0[i, k] - .0015))) for k, el in enumerate(els)] for i, az in enumerate(azs)]
    for i in range(na - 1):
        for k in range(ne - 1):
            bm.faces.new((outer[i][k], outer[i + 1][k], outer[i + 1][k + 1], outer[i][k + 1]))
            bm.faces.new((inner[i][k], inner[i][k + 1], inner[i + 1][k + 1], inner[i + 1][k]))
    for i in range(na - 1):
        for k, (a_, b_) in ((0, (outer, inner)), (ne - 1, (inner, outer))):
            bm.faces.new((a_[i][k], a_[i + 1][k], b_[i + 1][k], b_[i][k]))
    for i, (a_, b_) in ((0, (inner, outer)), (na - 1, (outer, inner))):
        for k in range(ne - 1):
            bm.faces.new((a_[i][k], a_[i][k + 1], b_[i][k + 1], b_[i][k]))
    if style == "long":
        # the hanging part: wide locks from under the jaw and the chin, falling in front of the throat and the chest (laid on the body),
        # drawn together to a point, the middle ones longest
        rng = np.random.default_rng(4)
        # (one wide mass of seven strands from the chin, narrowing to a point; behind it two narrower ones from the jaw's sides)
        # (five overlapping masses, wide, graded in length from the middle: they merge into one beard instead of separate pieces)
        for a, w0, L, th_, z_ in ((0.0, .11, .2, .026, .0), (-.24, .095, .17, .024, -.004), (.24, .095, .17, .024, -.004),
                                  (-.48, .085, .125, .021, -.011), (.48, .085, .125, .021, -.011)):
            el = h.el_at_height(a, chin + .008 * sc + .03 * sc * abs(a))
            p = h.at(a, el, -.006 * sc) + np.array([0, 0, z_ * sc])
            L *= sc
            path = drape(coll, p, np.array([-.15 * math.sin(a), -1.0, .12]), 24, L / 24, th_ * sc * .55 + .004, stiff=(.6, .15))
            widths = [w0 * sc * (1 - .8 * (i / 24) ** 1.3) for i in range(len(path))]
            lock(bm, coll, path, widths, th_ * sc, strands=6 if a == 0 else 5, rng=rng, tip=.25, ends=(.82, 1.0), root=.08)
    ob = new_obj("beard", bm)
    return [finish(ob, HAIR, .001, smooth=4, faces=7000 if style != "long" else 9000)]


def moustache(h):
    """Two locks from under the nose out over the upper lip and down past the mouth's corners, full in the middle, tapering."""
    bm = bmesh.new()
    H = h.H
    sc = H / .26
    for sg in (-1, 1):
        for strand in range(3):
            pts, rr = [], []
            dy = (strand - 1) * .0035 * sc
            for k in range(12):
                t = k / 11
                x = h.x0 + sg * (.002 + t * .105 * H)
                y = h.mouth_y + .042 * H + dy * (1 - t) - (t ** 1.8) * .085 * H
                p = h.ray(np.array([x, y, h.front + .2]), np.array([0, 0, -1.0]))
                if p is None:
                    continue
                pts.append(p + np.array([0, 0, .0045 * sc * (1 - .4 * t)]))
                rr.append((.0042 * (1 - .75 * t ** 1.3) * (.55 + .45 * smoothstep(0, .2, t)) + .0006) * sc)
            if len(pts) > 3:
                tube(bm, pts, rr, seg=10)
    ob = new_obj("moustache", bm)
    return [finish(ob, HAIR, .0008, smooth=2, faces=1800)]


# ---------------------------------------------------------------- horns
def _filt(A, wa, we, fn):
    """A min or max filter over a field of rows (elevations or heights, clamped at the ends) by azimuths (round)."""
    out = A.copy()
    for s_ in range(-(wa // 2), wa // 2 + 1):
        out = fn(out, np.roll(A, s_, 1))
    res = out.copy()
    P = np.pad(out, ((we // 2, we // 2), (0, 0)), mode="edge")
    for s_ in range(we):
        res = fn(res, P[s_:s_ + len(A)])
    return res


def opened(A, wa, we):
    """The field with its narrow bumps taken off (a morphological opening): horn roots go, the skull's curve stays."""
    return _filt(_filt(A, wa, we, np.minimum), wa, we, np.maximum)


def closed(A, wa, we):
    """The field with its narrow dents filled (a morphological closing): the gaps between a crest's spikes go."""
    return _filt(_filt(A, wa, we, np.maximum), wa, we, np.minimum)


SK_AZ = np.linspace(-math.pi, math.pi, 145)[:-1]
SK_EL = np.linspace(-.9, 1.52, 72)


def skull_field(h):
    """The skull's radius from the middle by elevation and azimuth, without the horns: the first surface from inside (the horns' roots
    are part of it there) with its narrow bumps taken off. Cached on the head."""
    if getattr(h, "_skull", None) is None:
        R = np.array([[np.linalg.norm(h.surf(h.dir(az, el)) - h.C) for az in SK_AZ] for el in SK_EL])
        h._skull = opened(R, 13, 11)
    return h._skull


def skull_r(h, d):
    """The skull's radius (horns off) along the direction d."""
    d = unit(np.asarray(d, float))
    el = math.asin(max(-1.0, min(1.0, d[1])))
    az = math.atan2(d[0], d[2])
    F = skull_field(h)
    i = int(round((az + math.pi) / (2 * math.pi) * len(SK_AZ))) % len(SK_AZ)
    k = int(np.clip(round((el - SK_EL[0]) / (SK_EL[1] - SK_EL[0])), 0, len(SK_EL) - 1))
    return float(F[k, i])


def horn_weights(h):
    """Per vertex of the head: 1 on the horns (standing out of the skull, horns off, by more than 4 mm; not the ears, not the face)."""
    w = np.zeros(len(h.ob.data.vertices))
    far = np.zeros(len(w))
    for v in h.ob.data.vertices:
        p = Mo(v.co)
        if h.ear_low - .015 < p[1] < h.ear_top + .012 and p[2] > h.ear_z - .03:
            continue                                                       # (the ears)
        if p[2] > h.front - .035 and p[1] < h.brow_y + .03:
            continue                                                       # (the face)
        ex = np.linalg.norm(p - h.C) - skull_r(h, p - h.C)
        far[v.index] = ex
        w[v.index] = smoothstep(.002, .005, ex)
    # (only the horns themselves: a few vertices standing out of the skull elsewhere (the back of the skull, where the field's opening
    # takes off a little of a bump) cut specks through the hood's and the helmet's back; a horn is a connected part with many vertices
    # that stands well out)
    me = h.ob.data
    nb = [[] for _ in me.vertices]
    for e in me.edges:
        a_, b_ = e.vertices
        nb[a_].append(b_)
        nb[b_].append(a_)
    seen = np.zeros(len(w), bool)
    dropped = 0
    for s0 in np.nonzero(w > 0)[0]:
        if seen[s0]:
            continue
        comp, stack = [s0], [s0]
        seen[s0] = True
        while stack:
            for j in nb[stack.pop()]:
                if w[j] > 0 and not seen[j]:
                    seen[j] = True
                    comp.append(j)
                    stack.append(j)
        if len(comp) < 40 or far[comp].max() < .02:
            w[comp] = 0.0
            dropped += len(comp)
    if job.get("painted"):
        # (a head whose horns have colours of their own (`painted`, the head file; the pieces are built round its `shape`): only what lies
        # on or by the painted horns cuts, no stray spot of the skull)
        from mathutils.kdtree import KDTree
        hp = S.load_mesh(job["painted"], "painted")
        names = [mt.name.split(".")[0].lower() for mt in hp.data.materials]
        horn_mats = {i for i, nm in enumerate(names) if nm in (HORN_DARK.lower(), HORN_TIP.lower())}
        pts = {v for p in hp.data.polygons if p.material_index in horn_mats for v in p.vertices}
        kd = KDTree(max(1, len(pts)))
        for i in pts:
            kd.insert(hp.data.vertices[i].co, i)
        kd.balance()
        bpy.data.objects.remove(hp, do_unlink=True)
        near = np.array([kd.find(v.co)[2] < .004 * K if pts else False for v in me.vertices])
        dropped += int(((w > 0) & ~near).sum())
        w = np.where(near, w, 0.0)
        print(f"HORNS painted horns: {len(pts)} vertices", flush=True)
    print(f"HORNS weights: {int((w > 0).sum())} vertices, {dropped} stray dropped", flush=True)
    return w


def cut_horns(ob, h, clear, rim=None):
    """Holes in a piece for the horns: the piece less the head with its horns grown by `clear` (the skull itself lies inside the piece's
    gap and cuts nothing); `rim`: (radius, colour) a rolled edge round each hole."""
    w = horn_weights(h)
    # (the head above the jaw only, closed again: the neck's open end, under a hood's cloth, would cut it)
    bmh = bmesh.new()
    bmh.from_mesh(h.ob.data)
    bmh.verts.ensure_lookup_table()
    low = [v for v in bmh.verts if v.co.z / K < h.chin + .3 * h.H]
    keep = [i for i, v in enumerate(bmh.verts) if v.co.z / K >= h.chin + .3 * h.H]
    w = w[keep]
    bmesh.ops.delete(bmh, geom=low, context="VERTS")
    edges = [e for e in bmh.edges if e.is_boundary]
    bmesh.ops.holes_fill(bmh, edges=edges, sides=0)
    bmesh.ops.triangulate(bmh, faces=bmh.faces[:])
    me = bpy.data.meshes.new("horns")
    bmh.to_mesh(me)
    bmh.free()
    hc = bpy.data.objects.new("horns", me)
    bpy.context.scene.collection.objects.link(hc)
    vg = hc.vertex_groups.new(name="horn")
    for i, wi in enumerate(w):
        if wi > 0:
            vg.add([i], float(wi), "REPLACE")
    # (all of the head drawn in by 5 mm first, the horns then grown out by that and the clearance: only the horns reach the piece, not the
    # skull a scalp lies on nor the face a hood's rim touches)
    md = hc.modifiers.new("shrink", "DISPLACE")
    md.direction, md.mid_level, md.strength = "NORMAL", 0.0, -.005 * K
    md2 = hc.modifiers.new("grow", "DISPLACE")
    md2.direction, md2.mid_level, md2.strength, md2.vertex_group = "NORMAL", 0.0, (clear + .005) * K, "horn"
    bpy.context.view_layer.objects.active = hc
    bpy.ops.object.select_all(action="DESELECT")
    hc.select_set(True)
    bpy.ops.object.modifier_apply(modifier="shrink")
    bpy.ops.object.modifier_apply(modifier="grow")
    hc.data.transform(Matrix.Scale(1 / K, 4))
    bc = ob.modifiers.new("horns", "BOOLEAN")
    bc.operation, bc.object, bc.solver = "DIFFERENCE", hc, "EXACT"
    bc.use_hole_tolerant = True
    try:
        bc.material_mode = "INDEX"
    except (AttributeError, TypeError):
        pass
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier="horns")
    ob.vertex_groups.clear()                    # (the cutter's group came over with its faces: the piece's weights are set afterwards)
    nh = int((w > .5).sum())
    parts = []
    if rim is not None and nh:
        # the walls of the holes: the piece's points on the grown horns' surface; each connected set one hole, its loop round the middle
        bmc = bmesh.new()
        bmc.from_mesh(hc.data)
        tree = BVHTree.FromBMesh(bmc)
        bmc.free()
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bm.verts.ensure_lookup_table()
        wall = {v.index for v in bm.verts if tree.find_nearest(v.co)[3] is not None and tree.find_nearest(v.co)[3] < 3e-4}
        print("HORNS wall", len(wall), "of", len(bm.verts), flush=True)
        seen = set()
        for v0 in list(wall):
            if v0 in seen:
                continue
            comp, st = [], [v0]
            seen.add(v0)
            while st:
                u = st.pop()
                comp.append(u)
                for e in bm.verts[u].link_edges:
                    o = e.other_vert(bm.verts[u]).index
                    if o in wall and o not in seen:
                        seen.add(o)
                        st.append(o)
            if len(comp) < 12:
                continue
            P = np.array([[bm.verts[i].co.x, bm.verts[i].co.z, -bm.verts[i].co.y] for i in comp])   # (model units: the piece is scaled)
            c = P.mean(0)
            n = unit(c - h.C)
            a = unit(np.cross(n, [0, 1.0, 0]) if abs(n[1]) < .9 else np.cross(n, [1.0, 0, 0]))
            b_ = np.cross(n, a)
            ang = np.arctan2((P - c) @ b_, (P - c) @ a)
            loop = []
            for t in np.linspace(-math.pi, math.pi, 33)[:-1]:
                sel = np.abs((ang - t + math.pi) % (2 * math.pi) - math.pi) < math.pi / 32 * 1.5
                if sel.any():
                    q = P[sel].mean(0)
                    if not loop or np.linalg.norm(q - loop[-1]) > 4e-4:
                        loop.append(q)
            if len(loop) > 2 and np.linalg.norm(loop[0] - loop[-1]) < 4e-4:
                loop.pop()
            if len(loop) < 8:
                continue
            rb = bmesh.new()
            tube(rb, loop + loop[:2], [rim[0]] * (len(loop) + 2), seg=8)
            parts.append(finish(new_obj("hornrim", rb), rim[1], .0007, smooth=1, faces=1500))
        bm.free()
    bpy.data.objects.remove(hc, do_unlink=True)
    print("HORNS cut", nh, "rims", len(parts), flush=True)
    if parts:
        ob = join([ob] + parts, ob.name)
    return ob


# ---------------------------------------------------------------- headwear
def shell_over(h, gap, edge, thick, az_n=96, el_n=34, flare=None, peak=None, dome=False):
    """A smooth shell at `gap` over the skull (the ears inside it where they stand out: `ear_room`), from its lower edge `edge(az)` (a
    model y) to the top; closed, `thick` thick. Returns the bmesh and its rows (outer points), the lowest first."""
    bm = bmesh.new()
    azs = np.linspace(-math.pi, math.pi, az_n + 1)[:-1]
    rows = []
    for k in range(el_n):
        t = (k / (el_n - 1)) ** 1.0
        row = []
        for az in azs:
            el_c = h.el_at_height(az, edge(az))
            el = el_c + (math.pi / 2 - .02 - el_c) * t
            d = h.dir(az, el)
            p = h.surf(d)
            if job.get("bald"):
                # (a dragon's crest spikes stand out of its skull: the shell goes over them, from the outermost surface along the ray)
                hit = h.ray(h.C + d * .5, -d)
                p = hit if hit is not None and np.linalg.norm(hit - h.C) > np.linalg.norm(p - h.C) else p
            r = np.linalg.norm(p - h.C) + gap
            q = h.C + d * r
            if flare is not None:
                q = q + np.array([math.sin(az), 0, math.cos(az)]) * flare(az, t)
            row.append(q)
        rows.append(row)
    # (the radii smoothed: no dents from the skull's bumps)
    Rr = np.array([[np.linalg.norm(q - h.C) for q in row] for row in rows])
    if job.get("horns"):
        # (a tiefling's horn roots are part of the first surface: taken off, the shell lies on the skull and the horns go through it)
        Rr = np.minimum(Rr, opened(Rr, 11, 9) + .001)
    if job.get("bald") and dome:
        # (a dragon's crest under a helmet: the gaps between the spikes filled, one smooth dome over them)
        Rr = closed(Rr, 15, 11)
    R0 = Rr.copy()
    D = np.array([[unit(q - h.C) for q in row] for row in rows])
    for _ in range(12 if (job.get("bald") and dome) else 4):
        Rr = .25 * np.roll(Rr, 1, 1) + .5 * Rr + .25 * np.roll(Rr, -1, 1)
        Rr[1:-1] = .25 * Rr[:-2] + .5 * Rr[1:-1] + .25 * Rr[2:]
        if job.get("bald"):
            Rr = np.maximum(Rr, R0 - .4 * gap)          # (smoothed, still over the spikes' tips)
    rows = [[h.C + D[k, i] * Rr[k, i] for i in range(len(azs))] for k in range(el_n)]
    top_d = np.array([0, 1.0, 0])
    top = h.C + top_d * (np.mean(Rr[-1]))
    n = len(azs)
    outer = [[bm.verts.new(B(q)) for q in row] for row in rows]
    inner = [[bm.verts.new(B(h.C + (q - h.C) * (1 - thick / np.linalg.norm(q - h.C)))) for q in row] for row in rows]
    for rs, rev in ((outer, False), (inner, True)):
        for ra, rb in zip(rs, rs[1:]):
            for i in range(n):
                f = (ra[i], ra[(i + 1) % n], rb[(i + 1) % n], rb[i])
                bm.faces.new(tuple(reversed(f)) if rev else f)
    to = bm.verts.new(B(top))
    ti = bm.verts.new(B(h.C + (top - h.C) * (1 - thick / np.linalg.norm(top - h.C))))
    for i in range(n):
        bm.faces.new((outer[-1][i], outer[-1][(i + 1) % n], to))
        bm.faces.new((inner[-1][(i + 1) % n], inner[-1][i], ti))
        bm.faces.new((inner[0][i], inner[0][(i + 1) % n], outer[0][(i + 1) % n], outer[0][i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm, rows


def ring_tube(rows_pts, r, seg=10, squash=None):
    bm = bmesh.new()
    pts = list(rows_pts) + [rows_pts[0], rows_pts[1]]
    tube(bm, pts, [r] * len(pts), seg=seg, flat=squash)
    return bm


def ear_gap(h):
    """How far the ears stand out of the skull (0 for a human's)."""
    return max(0.0, h.ear_out - h.half - .012)


def helmet(h, coll, style):
    """`nasal` (the kit's helmet): a pointed dome to the brow, a riveted brow band round it, the nasal bar down the nose, cheek plates in
    front of the ears; `kettle`: a dome with a wide brim turned a little down, a rolled edge and a comb over the top."""
    sc = h.H / .26
    H = h.H
    gap = .0055 * sc
    ears = ear_gap(h)
    parts = []
    if style == "kettle":
        edge = lambda az: h.brow_y + .035 * H + (h.chin + .5 * H - h.brow_y - .035 * H) * (.5 - .5 * math.cos(az)) * .4  # noqa: E731
        bm, rows = shell_over(h, gap, edge, .003 * sc)
        parts.append(finish(new_obj("dome", bm), METAL, .0009, smooth=1, faces=3500))
        r0 = rows[0]
        brim = bmesh.new()
        inner_r, outer_r = [], []
        for q in r0:
            d = unit(np.array([q[0] - h.C[0], 0, q[2] - h.C[2]]))
            inner_r.append(q - d * .002 * sc)
            outer_r.append(q + d * .05 * sc + np.array([0, -.014 * sc, 0]))
        n = len(r0)
        T = .0022 * sc
        V = [[brim.verts.new(B(lerp(a, b, t) + np.array([0, -.012 * sc * t * t, 0]) + np.array([0, dy, 0]))) for a, b in zip(inner_r, outer_r)]
             for t in np.linspace(0, 1, 6) for dy in (T / 2, -T / 2)]
        rows_t = V[0::2]
        rows_b = V[1::2]
        for k in range(len(rows_t) - 1):
            for i in range(n):
                j = (i + 1) % n
                brim.faces.new((rows_t[k][i], rows_t[k][j], rows_t[k + 1][j], rows_t[k + 1][i]))
                brim.faces.new((rows_b[k][j], rows_b[k][i], rows_b[k + 1][i], rows_b[k + 1][j]))
        for i in range(n):
            j = (i + 1) % n
            brim.faces.new((rows_t[0][j], rows_t[0][i], rows_b[0][i], rows_b[0][j]))
            brim.faces.new((rows_t[-1][i], rows_t[-1][j], rows_b[-1][j], rows_b[-1][i]))
        # the rolled edge, on the brim's rim
        edge_pts = [b + np.array([0, -.012 * sc, 0]) for b in outer_r]
        tube(brim, edge_pts + edge_pts[:2], [.0032 * sc] * (len(edge_pts) + 2), seg=10)
        parts.append(finish(new_obj("brim", brim), METAL, .0009, smooth=1, faces=3000))
        # the band where dome and brim meet, and the comb
        bb = ring_tube([q + unit(q - h.C) * .0015 for q in r0], .0038 * sc)
        parts.append(finish(new_obj("band", bb), METAL_DARK, .0008, smooth=1, faces=1500))
        comb = bmesh.new()
        pts = []
        for k in range(17):
            el = -.15 + (math.pi + .3) * k / 16
            d = np.array([0, math.sin(el), math.cos(el)])
            p = h.surf(d)
            pts.append(h.C + d * (np.linalg.norm(p - h.C) + gap + .003 * sc))
        hts = [.008 * sc * math.sin(math.pi * k / 16) ** .5 for k in range(17)]
        # (a fin: a flat tube standing on the dome, its height rising to the middle)
        fin = [p + unit(p - h.C) * hh * .5 for p, hh in zip(pts, hts)]
        tube(comb, fin[1:-1], [max(.002, hh * .6 + .0015) for hh in hts[1:-1]], seg=10, flat=[(np.array([1.0, 0, 0]), .45)] * (len(fin) - 2))
        parts.append(finish(new_obj("comb", comb), METAL_DARK, .0008, smooth=1, faces=1500))
        return parts
    # the nasal helm
    edge_front = h.brow_y + .015 * H
    edge_back = h.chin + .48 * H

    def edge(az):
        e = edge_back + (edge_front - edge_back) * (.5 + .5 * math.cos(az))
        if ears > 0:
            # (pointed ears stand out: the edge rises over them)
            a = abs(az)
            ae = abs(math.atan2(h.ear_out, h.ear_z - h.C[2]))
            e = max(e, e + (h.ear_top + .01 - e) * smoothstep(.45, .15, abs(a - ae)))
        return e
    bm, rows = shell_over(h, gap, edge, .0032 * sc, peak=True, dome=True)
    # (a little point: the dome's top drawn up)
    for v in bm.verts:
        p = Mo(v.co)
        up_ = smoothstep(h.crown - .05 * H, h.crown + gap, p[1])
        v.co = B(p + np.array([0, .012 * sc * up_ ** 2, 0]))
    parts.append(finish(new_obj("dome", bm), METAL, .0009, smooth=1, faces=3500))
    r0 = rows[0]
    band_pts = [q + unit(q - h.C) * .0012 * sc + np.array([0, .004 * sc, 0]) for q in r0]
    bb = ring_tube(band_pts, .0055 * sc, seg=12, squash=[(unit(q - h.C), .55) for q in band_pts + band_pts[:2]])
    # rivets on the band
    for k in range(0, len(band_pts), 8):
        q = band_pts[k] + unit(band_pts[k] - h.C) * .0032 * sc
        tube(bb, [q - unit(q - h.C) * .001, q + unit(q - h.C) * .0012], [.0018 * sc, .0012 * sc], seg=8)
    parts.append(finish(new_obj("band", bb), METAL_DARK, .0008, smooth=1, faces=2500))
    # the nasal bar: down the nose's ridge, standing off it, flat, widening a little at its end
    nb = bmesh.new()
    pts, rr = [], []
    for k in range(9):
        t = k / 8
        y = edge_front + .004 * sc - t * .2 * H
        p = h.ray(np.array([h.x0, y, h.front + .3]), np.array([0, 0, -1.0]))
        if p is None:
            continue
        pts.append(p + np.array([0, 0, (.0045 + .004 * t) * sc]))
        rr.append((.0075 + .002 * t) * sc)
    tube(nb, pts, rr, seg=10, flat=[(np.array([0, 0, 1.0]), .35)] * len(pts))
    parts.append(finish(new_obj("nasal", nb), METAL_DARK, .0008, smooth=1, faces=1200))
    # cheek plates: hanging from the band in front of the ears, curved round the cheek at a gap, rounded corners
    cp = bmesh.new()
    ae = abs(math.atan2(h.ear_out, h.ear_z - h.C[2]))
    for sg in (-1, 1):
        dragon = bool(job.get("bald"))
        a_mid = sg * (ae - (.3 if dragon else .48))
        top_y = edge(a_mid) + .006 * sc
        bot_y = h.chin + (.3 if dragon else .14) * H                       # (a dragon's: down the side of the head, not along the snout)
        ny, nx = 12, 9
        grid_o, grid_i = [], []
        for jy in range(ny):
            ty = jy / (ny - 1)
            y = lerp(top_y, bot_y, ty)
            half_w = .2 * (1 - .35 * ty ** 2)
            ro, ri = [], []
            for jx in range(nx):
                tx = jx / (nx - 1) * 2 - 1
                az = a_mid + sg * half_w * tx - sg * .12 * ty
                # (rounded lower corners)
                cut = 1 - smoothstep(.75, 1.0, ty) * smoothstep(.55, 1.0, abs(tx)) * .9
                el = h.el_at_height(az, y)
                p = h.surf(h.dir(az, el))
                dd = np.array([math.sin(az), 0, math.cos(az)])
                rad = np.linalg.norm((p - h.C) * np.array([1, 0, 1])) + gap + .003 * sc
                if dragon:
                    rad = coll.reach(az, y, [h.tree]) + .5 * gap + .002 * sc     # (on the jaw: the outermost scales, just clear of them)
                # the plate follows the cheek but never comes nearer the jaw than at its top
                q = np.array([h.C[0], y, h.C[2]]) + dd * rad
                q = q * cut + (q + dd * 0) * (1 - cut)
                ro.append(q)
                ri.append(q - dd * .003 * sc)
            grid_o.append(ro)
            grid_i.append(ri)
        # (smoothed: a plate is a smooth curve)
        G = np.array(grid_o)
        for _ in range(1 if dragon else 3):
            G[:, 1:-1] = .25 * G[:, :-2] + .5 * G[:, 1:-1] + .25 * G[:, 2:]
            G[1:-1] = .25 * G[:-2] + .5 * G[1:-1] + .25 * G[2:]
        Gi = G - (np.array(grid_o) - np.array(grid_i))
        Vo = [[cp.verts.new(B(q)) for q in row] for row in G]
        Vi = [[cp.verts.new(B(q)) for q in row] for row in Gi]
        for jy in range(ny - 1):
            for jx in range(nx - 1):
                cp.faces.new((Vo[jy][jx], Vo[jy][jx + 1], Vo[jy + 1][jx + 1], Vo[jy + 1][jx]))
                cp.faces.new((Vi[jy][jx], Vi[jy + 1][jx], Vi[jy + 1][jx + 1], Vi[jy][jx + 1]))
        for jy in range(ny - 1):
            for jx in (0, nx - 1):
                cp.faces.new((Vo[jy][jx], Vo[jy + 1][jx], Vi[jy + 1][jx], Vi[jy][jx]))
        for jx in range(nx - 1):
            for jy in (0, ny - 1):
                cp.faces.new((Vo[jy][jx], Vi[jy][jx], Vi[jy][jx + 1], Vo[jy][jx + 1]))
    bmesh.ops.recalc_face_normals(cp, faces=cp.faces)
    parts.append(finish(new_obj("cheeks", cp), METAL, .0009, smooth=3, faces=2000))
    return parts


def hood(h, coll, style):
    """A hood: cloth over the head at a gap (the ears inside), its face opening framed by a turned-back rim, falling from the back of the
    head and the jaw onto the shoulders (laid on the body: `Coll.reach`), a short cape there whose hem has folds. `cowl` (the kit's): loose,
    a point at the back, a deep opening set before the face; `tight`: close to the head and the neck, a round opening, a short collar."""
    sc = h.H / .26
    H = h.H
    C = h.C
    tight = style == "tight"
    gap = (.004 if tight else .016) * sc
    na = 96
    azs = np.linspace(-math.pi, math.pi, na + 1)[:-1]
    y_top = h.crown + gap * (1.6 if job.get("bald") else 1.0)
    y_hem = h.chin - (.075 if tight else .17) * sc
    ys = np.linspace(y_hem, y_top - .004 * sc, 60)
    jaw_y = h.chin + .12 * H
    R = np.zeros((len(ys), na))
    Rkeep = np.zeros((len(ys), na))                                       # (what the smoothing may not go under: a dragon's spike tips)
    # (pointed ears, an elf's or a gnome's, come out through the hood: over their height it follows the skull, its reach just above and
    # under them, instead of ballooning round them)
    pointed = ear_gap(h) > 0
    if pointed:
        e0, e1 = h.ear_low - .012 * sc, h.ear_top + .015 * sc
        skull = {i: max(coll.reach(az, e0, [h.tree]), coll.reach(az, e1, [h.tree])) for i, az in enumerate(azs)}
    for k, y in enumerate(ys):
        for i, az in enumerate(azs):
            if y > jaw_y:
                hr = coll.reach(az, min(y, h.crown - .025 * H), [h.tree])
                if pointed and e0 < y < e1:
                    hr = min(hr, skull[i] + .004 * sc)
                if job.get("horns"):
                    # (a tiefling's horns come out through holes in the hood: it follows the skull with the horns taken off)
                    yy = min(y, h.crown - .025 * H)
                    el = math.atan2(yy - C[1], max(.02, hr))
                    hr = min(hr, skull_r(h, h.dir(az, el)) * math.cos(el) + .002 * sc)
                R[k, i] = hr + gap
                if y > h.crown - .025 * H:
                    # (the top closes over the crown as a dome: no flat lid)
                    R[k, i] *= max(.18, math.sqrt(max(0.0, (y_top - y) / (y_top - h.crown + .025 * H))))
                if job.get("bald"):
                    # (a dragon's crest: the spikes stand up over the skull at every height, the cloth stays over them)
                    rs = coll.reach(az, y, [h.tree])
                    if rs > 0:
                        R[k, i] = max(R[k, i], rs + gap)
                        Rkeep[k, i] = rs + .6 * gap
            else:
                R[k, i] = 0.0
    # from the jaw down: the cloth falls from what is above it (towards the front it may lean in under the chin, `slope`), and lies on
    # the neck and the shoulders
    face_front = lambda az: smoothstep(.9, .35, abs(az))  # noqa: E731
    k_jaw = int(np.searchsorted(ys, jaw_y))
    for k in range(k_jaw - 1, -1, -1):
        y = ys[k]
        dy = ys[k + 1] - y
        # (under the jaw the cloth stands off the neck: turned, the head's own neck swings out there and would come through)
        room = (.0 if tight else .016) * sc * smoothstep(h.chin - .16 * sc, h.chin - .04 * sc, y)
        for i, az in enumerate(azs):
            body = coll.reach(az, y) + (.006 if tight else .009) * sc + room
            # (in front, the face is not what the cloth falls from: it closes under the chin, leaning in fast)
            lean = lerp(.35, 2.2, face_front(az)) if not tight else lerp(.6, 2.6, face_front(az))
            R[k, i] = max(body, R[k + 1, i] - lean * dy)
    # (smoothed round and up, the folds then added towards the hem)
    for _ in range(5):
        R = .25 * np.roll(R, 1, 1) + .5 * R + .25 * np.roll(R, -1, 1)
        R[1:-1] = .25 * R[:-2] + .5 * R[1:-1] + .25 * R[2:]
        # (the smoothing averaged a spike's tip away under the cloth: held over the tips)
        R = np.maximum(R, Rkeep)
    for k, y in enumerate(ys):
        f = smoothstep(jaw_y - .02, y_hem, y)
        for i, az in enumerate(azs):
            fold = abs(math.sin(4.5 * az + .6 * math.sin(2 * az))) ** .6          # (nine soft folds round, their ridges rounder than their valleys)
            R[k, i] += f * (.03 if not tight else .006) * sc * fold
    # the cowl's point: the top behind drawn back and up
    pts = np.zeros((len(ys), na, 3))
    for k, y in enumerate(ys):
        for i, az in enumerate(azs):
            d = np.array([math.sin(az), 0, math.cos(az)])
            q = np.array([C[0], y, C[2]]) + d * R[k, i]
            if not tight:
                back = max(0.0, -math.cos(az))
                up_ = smoothstep(h.chin + .6 * H, y_top, y)
                q = q + np.array([0, .012 * sc * up_ ** 2 * back, -.05 * sc * up_ ** 2.5 * back ** 2])
            pts[k, i] = q
    # the top closed: a ring shrinking to a point over the crown
    bm = bmesh.new()
    V = [[bm.verts.new(B(pts[k, i])) for i in range(na)] for k in range(len(ys))]
    top_p = np.array([C[0], y_top + (.006 * sc if not tight else 0), C[2] - (.02 * sc if not tight else .005)])
    top = bm.verts.new(B(top_p))
    for k in range(len(ys) - 1):
        for i in range(na):
            j = (i + 1) % na
            bm.faces.new((V[k][i], V[k][j], V[k + 1][j], V[k + 1][i]))
    for i in range(na):
        bm.faces.new((V[-1][i], V[-1][(i + 1) % na], top))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    ob = new_obj("hood", bm)
    S.thicken(ob, .004 * sc)
    # the face opening: an elliptic cylinder from the front, a little forward of the face for the cowl
    face_half = (.27 if tight else .31) * H
    ey0 = h.mouth_y + (.36 if tight else .4) * H
    # (the opening's top under the hood's crown, its bottom under the chin: half heights above and below its middle)
    eh_t = (h.crown - (.07 if tight else .03) * H) - ey0
    if job.get("bald") or job.get("horns"):
        # (a dragon's opening stops under its crest: the spikes stay inside the cloth; a tiefling's under the horns' roots: they come out
        # through holes of their own, not at the opening's edge)
        eh_t = min(eh_t, (h.crown - .2 * H) - ey0)
    eh_b = ey0 - (h.chin - (.0 if tight else .02) * H)
    cb = bmesh.new()
    ring_f, ring_b = [], []
    for t in np.linspace(0, 2 * math.pi, 65)[:-1]:
        x, y = h.x0 + face_half * math.sin(t), ey0 + (eh_t if math.cos(t) > 0 else eh_b) * math.cos(t)
        ring_f.append(cb.verts.new(B(np.array([x, y, h.front + .3]))))
        ring_b.append(cb.verts.new(B(np.array([x, y, C[2] + (.0 if tight else .01) * sc]))))
    m_ = len(ring_f)
    for i in range(m_):
        j = (i + 1) % m_
        cb.faces.new((ring_f[i], ring_f[j], ring_b[j], ring_b[i]))
    cb.faces.new(list(reversed(ring_f)))
    cb.faces.new(ring_b)
    bmesh.ops.recalc_face_normals(cb, faces=cb.faces)
    cutter = new_obj("cutter", cb)
    md = ob.modifiers.new("cut", "BOOLEAN")
    md.operation, md.object, md.solver = "DIFFERENCE", cutter, "EXACT"
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier="cut")
    bpy.data.objects.remove(cutter, do_unlink=True)
    # the rim: a soft roll along the cut edge
    dg = bpy.context.evaluated_depsgraph_get()
    tree = BVHTree.FromObject(ob, dg)
    rim = []
    for t in np.linspace(0, 2 * math.pi, 97):
        x, y = h.x0 + face_half * 1.02 * math.sin(t), ey0 + (eh_t if math.cos(t) > 0 else eh_b) * 1.02 * math.cos(t)
        hit = tree.ray_cast(B(np.array([x, y, h.front + .3])), Vector((0, 1.0, 0)))
        if hit[0] is not None:
            rim.append(Mo(hit[0]) + np.array([0, 0, -.002 * sc]))
    if len(rim) > 8:
        rb = bmesh.new()
        rb.from_mesh(ob.data)
        tube(rb, rim, [(.0045 if tight else .0065) * sc] * len(rim), seg=10)
        rb.to_mesh(ob.data)
        rb.free()
    # (a larger head's hood, the dragonborn's over the large build's shoulders, in coarser cells: the cloth has no detail that needs them)
    return [finish(ob, CLOTH if not tight else CLOTH_DARK, .0012 * max(1.0, sc / 1.05), smooth=3, faces=8000)]


def hat(h, coll, kind):
    """The kit's hats on the new skull: a crown at a gap, a brim (straw hat, wizard's hat), the chef's puffed top, the wizard's cone bent
    back with a band; the hair that shows under the hat at the back and the sides (in the hair's colour)."""
    sc = h.H / .26
    H = h.H
    C = h.C
    gap = .006 * sc + ear_gap(h) * 0
    brim_y = h.brow_y + .055 * H
    edge = lambda az: brim_y - .02 * H * (.5 - .5 * math.cos(az))  # noqa: E731
    col = dict(straw_hat=STRAW, chef_hat=APRON, wizard_hat=CLOTH)[kind]
    parts = []
    # the crown: for the straw hat a flat-topped dome, the chef's a band then a puff, the wizard's a cone
    bm, rows = shell_over(h, gap, edge, .003 * sc)
    if kind == "straw_hat":
        for v in bm.verts:
            p = Mo(v.co)
            yy = p[1]
            cap_y = h.crown + gap - .004 * sc
            if yy > cap_y - .02 * sc:
                p[1] = cap_y - .02 * sc + (yy - cap_y + .02 * sc) * .35
            # (a straighter wall: pushed out above the edge)
            dd = p - C
            ho = np.array([dd[0], 0, dd[2]])
            hn = np.linalg.norm(ho)
            if hn > 1e-6:
                p = p + ho / hn * .006 * sc * smoothstep(brim_y, brim_y + .06 * sc, yy)
            v.co = B(p)
        parts.append(finish(new_obj("crown", bm), STRAW, .0009, smooth=2, faces=3000))
    elif kind == "chef_hat":
        bm.free()
        # a straight band, then the puff: a pleated mushroom wider than the band, rounded on top
        band_ = bmesh.new()
        r_base = np.array([np.hypot(*(q - C)[[0, 2]]) for q in rows[0]]) + .004 * sc
        azs = np.linspace(-math.pi, math.pi, len(rows[0]) + 1)[:-1]
        y0 = brim_y - .004 * sc
        yb = y0 + .04 * sc                                                 # (the band's top: the puff starts)
        hh = .075 * sc                                                     # (the puff's height over its widest)
        yc = yb + .03 * sc
        V = []
        for t in np.linspace(0, 1, 44):
            y = lerp(y0, yc + hh, t)
            ring = []
            for i, az in enumerate(azs):
                rb_ = r_base[i]
                if y <= yb:
                    r = rb_
                elif y <= yc:
                    r = rb_ + .022 * sc * smoothstep(yb, yc, y) ** .6
                else:
                    r = (rb_ + .022 * sc) * math.sqrt(max(0.0, 1 - ((y - yc) / hh) ** 2))
                if y > yb:
                    r += .0045 * sc * abs(math.sin(6 * az)) ** .7 * math.sqrt(max(0.0, 1 - ((y - yc) / hh) ** 2)) * smoothstep(yb, yc, y)
                ring.append(band_.verts.new(B(np.array([C[0] + math.sin(az) * r, y, C[2] + math.cos(az) * r]))))
            V.append(ring)
        n = len(azs)
        for k in range(len(V) - 1):
            for i in range(n):
                j = (i + 1) % n
                band_.faces.new((V[k][i], V[k][j], V[k + 1][j], V[k + 1][i]))
        band_.faces.new(list(reversed(V[0])))
        band_.faces.new(V[-1])
        bmesh.ops.recalc_face_normals(band_, faces=band_.faces)
        parts.append(finish(new_obj("chef", band_), APRON, .0011, smooth=3, faces=4000))
    else:
        # the wizard's: the crown's lower part as the dome, then a cone from it, its tip bent back
        for v in bm.verts:
            p = Mo(v.co)
            if p[1] > brim_y + .03 * sc:
                v.co = B(np.array([C[0], brim_y + .03 * sc, C[2]]) + (p - np.array([C[0], brim_y + .03 * sc, C[2]])) * np.array([1, .3, 1]))
        cone = bmesh.new()
        base = [q for q in rows[0]]
        r_base = np.array([np.hypot(*(q - C)[[0, 2]]) for q in base])
        azs = np.linspace(-math.pi, math.pi, len(base) + 1)[:-1]
        V = []
        for t in np.linspace(0, 1, 30):
            y = brim_y + t * .3 * sc
            lean = -.11 * sc * t ** 2.4
            drop = -.03 * sc * smoothstep(.7, 1, t) ** 2
            V.append([cone.verts.new(B(np.array([C[0] + math.sin(az) * r * (1 - t) ** 1.05 + 0, y + drop, C[2] + math.cos(az) * r * (1 - t) ** 1.05 + lean])))
                      for az, r in zip(azs, r_base + .004 * sc)])
        n = len(azs)
        for k in range(len(V) - 1):
            for i in range(n):
                j = (i + 1) % n
                cone.faces.new((V[k][i], V[k][j], V[k + 1][j], V[k + 1][i]))
        cone.faces.new(list(reversed(V[0])))
        bmesh.ops.recalc_face_normals(cone, faces=cone.faces)
        me = bpy.data.meshes.new("dome")
        bm.to_mesh(me)
        bm.free()
        cone.from_mesh(me)
        parts.append(finish(new_obj("cone", cone), CLOTH, .0011, smooth=2, faces=4000))
        bb = ring_tube([q + unit(q - C) * .002 + np.array([0, .01 * sc, 0]) for q in base], .007 * sc, seg=10, squash=[(np.array([0, 1.0, 0]), .9)] * (len(base) + 2))
        parts.append(finish(new_obj("band", bb), TRIM, .0009, smooth=1, faces=2000))
    if kind != "chef_hat":
        # the brim
        brim = bmesh.new()
        width = (.065 if kind == "straw_hat" else .05) * sc
        r0 = rows[0]
        n = len(r0)
        T = .0028 * sc
        rows_t, rows_b = [], []
        for t in np.linspace(0, 1, 8):
            rt, rb_ = [], []
            for q in r0:
                d = unit(np.array([q[0] - C[0], 0, q[2] - C[2]]))
                p = q - d * .002 * sc + d * width * t + np.array([0, -.01 * sc * t * t if kind == "straw_hat" else .004 * sc * t, 0])
                rt.append(brim.verts.new(B(p + np.array([0, T / 2, 0]))))
                rb_.append(brim.verts.new(B(p - np.array([0, T / 2, 0]))))
            rows_t.append(rt)
            rows_b.append(rb_)
        for k in range(len(rows_t) - 1):
            for i in range(n):
                j = (i + 1) % n
                brim.faces.new((rows_t[k][i], rows_t[k][j], rows_t[k + 1][j], rows_t[k + 1][i]))
                brim.faces.new((rows_b[k][j], rows_b[k][i], rows_b[k + 1][i], rows_b[k + 1][j]))
        for i in range(n):
            j = (i + 1) % n
            brim.faces.new((rows_t[0][j], rows_t[0][i], rows_b[0][i], rows_b[0][j]))
            brim.faces.new((rows_t[-1][i], rows_t[-1][j], rows_b[-1][j], rows_b[-1][i]))
        bmesh.ops.recalc_face_normals(brim, faces=brim.faces)
        parts.append(finish(new_obj("brim", brim), col, .0009, smooth=2, faces=3000))
        if kind == "straw_hat":
            bb = ring_tube([q + unit(q - C) * .0025 * sc + np.array([0, .006 * sc, 0]) for q in r0], .0055 * sc, seg=10,
                           squash=[(np.array([0, 1.0, 0]), 1.4)] * (len(r0) + 2))
            parts.append(finish(new_obj("hatband", bb), LEATHER_DARK, .0008, smooth=1, faces=1500))
    # the hair that shows under the hat (none on a dragon's head)
    if job.get("bald"):
        return parts
    y_of, ae = hair_line(h, "under")
    pole = np.array([h.x0, h.crown, h.back + .4 * (h.front - h.back)])
    th = hair_thick(h, "under", y_of, pole, n_ridge=36, full=.006, side=.005, nape=.0035, lip=.0022, tips=.004)
    hb = scalp(h, lambda p, az, el: th(p, az, el) * (1 - smoothstep(brim_y - .01 * sc, brim_y + .005 * sc, p[1])))
    parts.append(finish(new_obj("hair", hb), HAIR, .0009, smooth=2, faces=3000))
    return parts


# ---------------------------------------------------------------- driver
def join(parts, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    parts[0].name = name
    return parts[0]


# ---------------------------------------------------------------- the kit's pieces: weights, the armature, the shade
HANGS = {("hair", "long"), ("hair", "ponytail"), ("hood", "cowl"), ("hood", "tight")}


def skin(ob, kind, style, chin, arm):
    """A piece made a kit piece: weighted to the Head bone, except what hangs below the chin (long hair, a ponytail, a hood's cape), which
    goes over to the neck as it falls, so the head turns over it instead of swinging it through the shoulders; parented to the armature."""
    gh, gn = ob.vertex_groups.new(name="Head"), ob.vertex_groups.new(name="neck")
    hangs = (kind, style) in HANGS
    # (a hood's front, under the chin, stays with the head further down: turned, the jaw would otherwise come out through the cloth that
    # stayed with the neck, the skin showing at the opening's bottom; its back and its cape go over to the neck as before)
    fz = None
    if kind == "hood":
        up = [-v.co.y for v in ob.data.vertices if v.co.z > chin]
        fz = (float(np.mean(up)), float(np.max(up))) if up else None
    for v in ob.data.vertices:
        lo, hi = chin - .05, chin + .01
        if fz is not None:
            f = float(smoothstep(fz[0] - .9 * (fz[1] - fz[0]), fz[0] - .2 * (fz[1] - fz[0]), -v.co.y))   # (the sides under the jaw too)
            lo, hi = lo - .05 * f, hi - .045 * f
        w = 1.0 if not hangs else float(smoothstep(lo, hi, v.co.z))         # (model units now: Blender's z is the model's y)
        if w > 1e-3:
            gh.add([v.index], w, "REPLACE")
        if w < 1 - 1e-3:
            gn.add([v.index], 1 - w, "REPLACE")
    ob.parent = arm
    am = ob.modifiers.new("Armature", "ARMATURE")
    am.object = arm


def kit_export(ob, arm, path):
    """The file as the kit's pieces are: armature and mesh, the baked shade as vertex colours, no textures."""
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    arm.select_set(True)
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_animations=False, export_yup=True, export_apply=False,
                              export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_texcoords=False, export_tangents=False)
    print("PIECE", path, len(ob.data.vertices), sum(len(p.vertices) - 2 for p in ob.data.polygons), flush=True)


def kit_context(job):
    """The armature (from the head's rig file) and the meshes the shade is baked against, in model units."""
    SM = S.SM
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=job["rig"])
    new = [o for o in bpy.data.objects if o not in before]
    arm = next(o for o in new if o.type == "ARMATURE")
    for o in new:
        if o.type == "MESH":
            bpy.data.objects.remove(o, do_unlink=True)
    others = []
    for c in [job["head"]] + job.get("context", []):
        a2, m2 = SM.load(c, 1.0)
        for md in list(m2.modifiers):
            m2.modifiers.remove(md)
        m2.parent = None
        m2.matrix_world = Matrix.Identity(4)
        others.append(m2)
        if a2 is not None:
            bpy.data.objects.remove(a2, do_unlink=True)
    return arm, others


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    head = S.load_mesh(job["head"], "head")
    h = S.Head(head, job["land"])
    body = None
    if job.get("body"):
        bo = S.load_mesh(job["body"], "body")
        bmb = bmesh.new()
        bmb.from_mesh(bo.data)
        body = BVHTree.FromBMesh(bmb)
        bmb.free()
        bpy.data.objects.remove(bo, do_unlink=True)
    coll = Coll(h, body)
    print("LAND", json.dumps(dict(crown=h.crown, back=h.back, front=h.front, half=h.half, ear_top=h.ear_top, ear_low=h.ear_low, ear_z=h.ear_z,
                                  ear_out=h.ear_out, C=h.C.tolist())), flush=True)
    for it in job["items"]:
        kind, st = it["kind"], it.get("style")
        S.mem(f"{kind} {st}")
        if kind == "hair":
            parts = hair(h, coll, st, ears_out=ear_gap(h) > 0)
        elif kind == "beard":
            parts = beard(h, coll, st, it.get("tusks")) + (moustache(h) if it.get("moustache") else [])
        elif kind == "moustache":
            parts = moustache(h)
        elif kind == "helmet":
            parts = helmet(h, coll, st)
        elif kind == "hood":
            parts = hood(h, coll, st)
        elif kind == "hat":
            parts = hat(h, coll, st)
        else:
            raise SystemExit(f"no piece {kind}")
        ob = join(parts, it["file"])
        if job.get("horns") and kind in ("hood", "helmet", "hat", "hair"):
            sc = h.H / .26
            rim = dict(hood=(.0035 * sc, CLOTH), helmet=(.003 * sc, METAL_DARK)).get(kind)
            ob = cut_horns(ob, h, (.004 if kind != "hair" else .003) * sc, rim)
            ob.name = it["file"]
        if job.get("rig"):
            arm, others = kit_context(job)
            # (the shade against the head and the outfit, as smooth.py bakes the kit's pieces: in the rest pose, before the armature)
            S.SM.shade(ob, others, S.SM.REACH)
            skin(ob, kind, st, h.chin, arm)
            kit_export(ob, arm, f"{job['out']}/{it['file']}.glb")
            for o in others + [arm]:
                bpy.data.objects.remove(o, do_unlink=True)
        else:
            export(ob, f"{job['out']}/{it['file']}.glb")
        bpy.data.objects.remove(ob, do_unlink=True)


main()
