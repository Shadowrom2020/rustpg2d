"""Garments for a mesh body (`meshbody.py`): the kit's outfit tables (`lowpoly.KIT_OUT`, the same tables its own bodies wear) dressed
onto the body's own surface, so a new body gets every outfit without new code.

How an outfit is made (`dress`):
- **Colours by zone**: the body below the collar and above the cuffs is cut along the table's lines (the torso's rows by height, a limb's
  zones by how far along its bones, the belt, the neckline, a ragged hem's teeth) and each triangle takes its zone's colour. Skin in the
  table stays the body's own skin (its picture, tinted by the skin mask); every other colour is a swatch of the strip under the picture.
- **Lifted**: a garment's triangles move out along the body's smoothed normals by the table's thickness (armour more than cloth). The skin
  under a garment is not kept, so nothing of the body pokes through it in any pose: the garment *is* that part of the body, carrying its
  weights.
- **Rims**: where two colours of different thickness meet (a sleeve's end on the skin, a boot's top, a belt's edges) a band joins them, so a
  garment's edge stands up as cloth does and there is no crack.
- **Pieces of their own**: a skirt (a robe's, a dress's, the plate's faulds) is rings round the body's slices from the belt down (each the
  convex hull of the slice, so it bridges the legs), each ring point weighted to the skin nearest it and, where it bridges, to the hips; an
  apron's, a smith's or a tabard's panel the same over a front (and back) sector; pauldrons, a strap, buttons, a buckle; the legs under a
  skirt a little thinner so they stay inside it when they step and sit.
- **Gloves** (plate, the smith's gauntlets): the hands of the body's own file covered by a thin shell.
- An outfit that leaves skin bare is written textured (the body's picture with the strip, JPEG: the clothing colour is a masked feature
  over its swatch, the skin over the skin mask); one that covers everything as plain colours (a palette: features by exact shades)."""
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import figure as F  # noqa: E402
import meshbody as mb  # noqa: E402

COLOURS = [F.CLOTH, F.CLOTH_DARK, F.TROUSERS, F.BOOTS, F.LEATHER, F.LEATHER_DARK, F.METAL, F.METAL_DARK, F.MAIL, F.MAIL_DARK, F.TRIM, F.APRON, F.RAG,
           F.CLOAK, F.STRAW, F.HAIR, F.IVORY]
ALL_COLOURS = [F.rgb(c) for c in COLOURS]
HAIRS = [F.rgb(c) for c in ["#1e1612", "#3a2418", "#5d3a1a", "#8a5a2e", "#e0c060", "#d35400", "#c0392b", "#dedede", "#3b3b9e", "#2e8b57"]]
CLOTHS = [F.rgb(c) for c in ["#2f4f8f", "#8f2f2f", "#2f6f3f", "#6f4f2f", "#5f2f6f", "#c8a030", "#303038", "#d8d0c0", "#2f7f8f", "#b05a20"]]
SKIN = F.SKIN
TORSO = ("chest", "waist", "pelvis")

# The torso's rows (lowpoly.ROWS' names) as shares of the standing height: the kit's reference (lowpoly.REF) and the rows between.
def rows_of(female):
    import lowpoly as L
    r = dict(L.REF["f" if female else "m"])
    out = dict(crotch=r["crotch"], belt=r["belt"], waist=r["waist"], ribs=r["ribs"])
    out["hip"] = (r["crotch"] + r["belt"]) / 2
    out["belt_top"] = r["belt"] + .022
    lo, hi = (r["fold"], r["apex"]) if female else (r["pec_low"], r["chest"])
    out.update(pec_low=lo, fold=lo, chest=hi, apex=hi)
    out["armpit"] = hi + .02
    out["upper"] = hi + .045
    out["clav"] = r["notch"] - .02
    out["trap"] = r["notch"] - .006
    out["neck"] = r["notch"]
    return out


def smooth_normals(body, rounds=4):
    """Normals of the welded surface averaged over neighbours: lifting along them doesn't fold in creases."""
    Wd = body.weld
    T = Wd[body.T]
    N = mb.vertex_normals(body.P, T)
    e = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    e = np.r_[e, e[:, ::-1]]
    for _ in range(rounds):
        acc = np.zeros_like(N)
        np.add.at(acc, e[:, 0], N[e[:, 1]])
        N = mb.unit(N + acc)
    return N[Wd]


class Dresser:
    """One body cut and coloured for one outfit table."""

    def __init__(self, body, female, head_tris):
        self.b = body.copy()
        self.female = female
        self.H = self.b.height()
        self.rows = {k: v * self.H for k, v in rows_of(female).items()}
        self.head_tris = head_tris
        self.neck = self.b.joint("neck")

    # -- fields (zero on a line; cut along them) --
    def row_field(self, name):
        y = self.rows[name]
        if name in ("trap", "clav", "neck"):
            # (a neckline: a round opening about the neck's foot, a little lower in front: inside a squashed ball round a point above the
            # notch. A height alone wandered over the flat tops of the shoulders and cut a ragged line)
            H = self.H
            c = np.array([0.0, self.rows["neck"] + .022 * H, self.neck[2] + .004 * H])
            r = {"neck": .052, "trap": .058, "clav": .064}[name] * H * (1.06 if self.female else 1.0)
            k = np.array([1.0, 1.0, .86])
            return lambda P: r - np.linalg.norm((P - c) * k, axis=1)
        return lambda P: P[:, 1] - y

    def limb_t(self, P, part):
        """How far along an arm (0 shoulder, 1 elbow, 2 wrist) or a leg (0 hip, 1 knee, 2 ankle, 3 toes) by the nearest bone."""
        segs = ("upper", "fore", "hand") if part == "arm" else ("thigh", "shin", "foot")
        best = np.full(len(P), np.inf)
        out = np.zeros(len(P))
        for k, z in enumerate(segs):
            t, d = self.b.along(z, P)
            tt = np.clip(t, 0, 1)
            better = d < best
            best = np.where(better, d, best)
            out = np.where(better, k + (t if k == 0 else tt) if k < 2 else k + tt, out)
        return out

    def ragged(self, P, part, amp=.08, teeth=7):
        """A ragged hem's teeth: an offset along the limb by the angle round it."""
        a = np.arctan2(P[:, 2] - self.b.joint("Hips")[2], P[:, 0])
        return amp * np.abs(((a * teeth / np.pi) % 2) - 1)

    def cut_limb_at(self, part, t, ragged=False):
        zones = {"arm": ("upper", "fore", "hand"), "leg": ("thigh", "shin", "foot")}[part]
        if part == "arm":
            where = self.b.in_zones(*zones) | self.b.in_zones("chest")
        else:
            where = self.b.in_zones(*zones) | self.b.in_zones("pelvis")
        rag = (lambda P: self.ragged(P, part)) if ragged else (lambda P: 0)
        self.b.cut(lambda P: self.limb_t(P, part) - t - rag(P), where)

    # -- the table --
    def colour(self, table, extra_regions):
        """Each triangle's (colour, lift) by the table; regions [(mask over triangles, colour, lift)] after."""
        b = self.b
        C = b.P[b.T].mean(1)
        z = b.tri_zone()
        zn = np.array(mb.ZONES)[z]
        n = len(b.T)
        col = np.array([table["torso"][0][1]] * n, dtype=object)
        lift = np.zeros(n)
        # torso by rows
        # (the torso's rows colour everything not of a limb: the trapezius and the neck's foot are often the head's)
        torso = ~np.isin(zn, ("upper", "fore", "hand", "thigh", "shin", "foot"))
        # (and an arm's triangles above its shoulder joint: no part of the arm's table reaches them)
        torso |= np.isin(zn, ("upper",)) & (self.limb_t(C, "arm") < 0)
        # (a hip's or buttock's triangle weighted to the thigh but above the crotch is the torso's)
        hip = (zn == "thigh") & (C[:, 1] > self.rows["crotch"] + .01 * self.H)
        torso_like = torso | hip
        for row, c, th in table["torso"]:
            m = torso & (self.row_field(row)(C) >= 0) if row != "crotch" else torso
            if row in ("trap", "clav", "neck"):
                m = ~np.isin(zn, ("upper", "fore", "hand", "shin", "foot", "thigh")) & (self.row_field(row)(C) >= 0)
            col[m], lift[m] = c, th
        # arms and legs by how far along
        arm = np.isin(zn, ("upper", "fore", "hand"))
        leg = np.isin(zn, ("thigh", "shin", "foot"))
        ta, tl = self.limb_t(C, "arm"), self.limb_t(C, "leg")
        rag = table.get("_ragged", False)
        for frm, c, th in table["arm"]:
            m = arm & (ta >= frm + (self.ragged(C, "arm") if rag and frm > 0 else 0))
            col[m], lift[m] = c, th
        for frm, c, th in table["leg"]:
            m = leg & (tl >= frm + (self.ragged(C, "leg") if rag and frm > 0 else 0))
            col[m], lift[m] = c, th
        foot = zn == "foot"
        if table["foot"] != SKIN:
            col[foot] = table["foot"]
            lift[foot] = max(lift[foot].max() if foot.any() else 0, .010)
            nrm = mb.vertex_normals(b.P, b.T)
            fn = np.cross(b.P[b.T[:, 1]] - b.P[b.T[:, 0]], b.P[b.T[:, 2]] - b.P[b.T[:, 0]])
            sole = foot & (mb.unit(fn)[:, 1] < -.5) & (C[:, 1] < .02 * self.H)
            col[sole] = table["sole"] or table["foot"]
            del nrm
        # the hips' bare sides (a loincloth)
        if table.get("sides"):
            c, a0, a1 = table["sides"]
            hz = b.joint("Hips")[2]
            ang = np.degrees(np.arctan2(np.abs(C[:, 0]), C[:, 2] - hz))
            m = np.isin(zn, ("pelvis", "thigh")) & (C[:, 1] < self.rows[table["belt"][0]] - .015 * self.H) & (ang > a0) & (ang < a1)
            col[m], lift[m] = c, 0
        # the belt
        if table.get("belt"):
            row, c, _ = table["belt"]
            y = self.rows[row]
            m = torso_like & (np.abs(C[:, 1] - y) < self.belt_half())
            col[m], lift[m] = c, lift[m] + .010
        for m, c, th in extra_regions:
            col[m] = c
            lift[m] = th if th is not None else lift[m]
        lift[col == SKIN] = 0
        return col, lift

    def belt_half(self):
        return .011 * self.H

    def cuts(self, table):
        b = self.b
        rag = table.get("_ragged", False)
        # (not only the torso's own vertices: the neck's are the head's, the hips' and buttocks' often the thighs')
        torso_where = lambda: ~b.in_zones("upper", "fore", "hand", "shin", "foot")  # noqa: E731
        for row, _, _ in table["torso"]:
            if row != "crotch":
                b.cut(self.row_field(row), torso_where())
        for frm, _, _ in table["arm"]:
            if frm > 0:
                self.cut_limb_at("arm", frm, ragged=rag)
        for frm, _, _ in table["leg"]:
            if frm > 0:
                self.cut_limb_at("leg", frm, ragged=rag)
        if table.get("belt"):
            y = self.rows[table["belt"][0]]
            for s in (-1, 1):
                b.cut(lambda P, s=s: P[:, 1] - (y + s * self.belt_half()), torso_where())


def lowpoly_tables(style, female):
    import lowpoly as L
    t = L.KIT_OUT[style](female)
    t = dict(t)
    if style == "rags":
        t["_ragged"] = True
    return t


# ---------------------------------------------------------------- the pieces of their own
def hull2(pts):
    p = sorted(set(map(tuple, np.round(pts, 6))))
    if len(p) < 3:
        return np.array(p)
    cross = lambda o, a, b: (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])  # noqa: E731
    lo, hi = [], []
    for q in p:
        while len(lo) >= 2 and cross(lo[-2], lo[-1], q) <= 0:
            lo.pop()
        lo.append(q)
    for q in reversed(p):
        while len(hi) >= 2 and cross(hi[-2], hi[-1], q) <= 0:
            hi.pop()
        hi.append(q)
    return np.array(lo[:-1] + hi[:-1])


def polar(hull, c, ang):
    d = np.c_[np.cos(ang), np.sin(ang)]
    r = np.zeros(len(ang))
    a, b = hull - c, np.roll(hull, -1, 0) - c
    e = b - a
    for k in range(len(ang)):
        den = d[k, 0] * e[:, 1] - d[k, 1] * e[:, 0]
        ok = np.abs(den) > 1e-12
        t = np.where(ok, (a[:, 0] * e[:, 1] - a[:, 1] * e[:, 0]) / np.where(ok, den, 1), -1)
        u = np.where(ok, (a[:, 0] * d[k, 1] - a[:, 1] * d[k, 0]) / np.where(ok, den, 1), -1)
        good = ok & (t > 0) & (u >= -1e-9) & (u <= 1 + 1e-9)
        r[k] = t[good].max() if good.any() else 0
    return r


def sheet(body, y_top, y_hem, lift, sectors=None, n=28, step=None, zones=("pelvis", "thigh", "waist", "shin", "chest"), bridge=.03, flare=.002,
          hem_rows=1, colour=None, hem=None, open_top=True, crotch_y=None, bridge_to="Hips", folds=0, fold_amp=.05, thick=.006, ragged=0.0, lift_top=None, around=None,
          between=1.6, hips_low=.3, fit=True, shin_share=1.0, with_legs=True, fit_above=.1, worn=None):
    """A skirt (sectors None: all round) or panels (sectors [(from, to) angles in degrees round from the front, + to the figure's left])
    as rows of points round the body's slices from y_top down to y_hem: each row the convex hull of the slice (it bridges the legs), lifted,
    smoothed, never narrower below its widest row (it hangs). Each point is weighted to the skin nearest it and, where it bridges a gap, to
    the hips. Returns pieces [(P, T, J, W, colour per triangle)] (a panel is two-sided)."""
    H = body.height()
    step = step or .028 * H
    sel_z = body.in_zones(*zones)
    hips = body.jnames.index(bridge_to)
    heights = np.arange(y_top, y_hem - 1e-9, -step)
    if len(heights) < 2:
        heights = np.array([y_top, y_hem])
    hz = body.joint("Hips")
    c = np.array([0.0, hz[2]])
    if sectors is None:
        angs = [np.arange(n) * 2 * np.pi / n]
        closed = True
    else:
        closed = False
        angs = []
        for a0, a1 in sectors:
            k = max(4, int(abs(a1 - a0) / 360 * n) + 1)
            # (degrees from the front, + to the figure's left (+x)) -> polar angle in (x, z): front = +z = 90 degrees
            angs.append(np.radians(90 - np.linspace(a0, a1, k)))
    pieces = []
    radii_all = []
    # (`around`: points of what the sheet hangs over besides the body, e.g. the dressed shell under it, with a mask of which count)
    AP = body.P[sel_z] if around is None else np.r_[body.P[sel_z], around]
    for h in heights:
        pts = None
        for tol in (.01, .02, .04):
            s = np.abs(AP[:, 1] - h) < tol * H
            if s.sum() >= 12:
                pts = AP[s][:, [0, 2]]
                break
        radii_all.append(hull2(pts) if pts is not None else None)
    for ang in angs:
        R = np.array([polar(hl, c, ang) if hl is not None and len(hl) >= 3 else np.zeros(len(ang)) for hl in radii_all])
        # (gathered at the top: the lift grows from lift_top there to lift at the hem)
        lifts = np.full(len(heights), lift) if lift_top is None else lift_top + (lift - lift_top) * np.linspace(0, 1, len(heights)) ** .7
        need = R + lifts[:, None] * .7
        Rr = R + lifts[:, None]
        for _ in range(10):
            if closed:
                Rr = (np.roll(Rr, 1, 1) + 2 * Rr + np.roll(Rr, -1, 1)) / 4
            else:
                Rr[:, 1:-1] = (Rr[:, :-2] + 2 * Rr[:, 1:-1] + Rr[:, 2:]) / 4
            Rr[1:-1] = (Rr[:-2] + 2 * Rr[1:-1] + Rr[2:]) / 4
            Rr = np.maximum(Rr, need)
        # it hangs (never narrower below its widest row) and flares; but where it reaches below the knees, only from the knees down:
        # above them it follows the thighs, so a sitter's lap lies on them instead of swinging up with them
        knee = body.joint("LeftLeg")[1] + .02 * H
        long_ = y_hem < knee - .05 * H
        start = int(np.argmax(heights < knee)) if long_ else int(np.argmax(Rr.mean(1)))
        if not long_:
            start = int(np.argmax(Rr.mean(1)))
        for i in range(start + 1, len(Rr)):
            Rr[i] = np.maximum(Rr[i], Rr[i - 1] + flare)
        rows, m = len(heights), len(ang)
        # folds: the cloth swings in and out round the body, more the further it hangs from where it is held (the knees, for a long one)
        if folds:
            held = knee if long_ else y_top
            depth = np.clip((held - heights) / max(held - y_hem, 1e-6), 0, 1) ** 1.3
            wave = np.cos(folds * ang + .7) if closed else .5 + .5 * np.cos(np.linspace(-folds * np.pi, folds * np.pi, m))
            Rr = Rr * (1 + fold_amp * depth[:, None] * wave[None])
        P = np.zeros((rows, m, 3))
        for i, h in enumerate(heights):
            P[i] = np.c_[c[0] + Rr[i] * np.cos(ang), np.full(m, h), c[1] + Rr[i] * np.sin(ang)]
        if ragged:
            # (a ragged hem: the last rows' points raised by teeth round it)
            teeth = ragged * H * np.abs(((np.arange(m) * 7 / max(m - 1, 1)) % 2) - 1)
            last = P[-1, :, 1].copy()
            for i in range(rows):
                P[i, :, 1] = np.maximum(P[i, :, 1], last + teeth)
        P = P.reshape(-1, 3)
        # weights: the skin nearest each point, the hips' share where it bridges
        cand_all = np.where(sel_z | body.in_zones("pelvis"))[0]
        Wfull = np.zeros((len(P), len(body.jnames)))
        crotch = crotch_y if crotch_y is not None else body.joint("LeftUpLeg")[1] - .06 * H
        legs = {s: np.where(body.in_zones("thigh", "shin") & (body.side == s))[0] for s in ("Left", "Right")}
        spread = abs(body.joint("LeftUpLeg")[0] - body.joint("RightUpLeg")[0])

        def nearest_w(cand, p, n=6):
            d = np.linalg.norm(body.P[cand] - p, axis=1)
            o = np.argsort(d)[:n]
            w = np.zeros(len(body.jnames))
            iw = 1 / (d[o] + .005) ** 2
            for v, f in zip(cand[o], iw / iw.sum()):
                for c4 in range(4):
                    w[body.J[v, c4]] += body.W[v, c4] * f
            return w
        jn = body.jnames

        def leg_w(side, y):
            """Down a leg by height: the thigh above the knee, below it the thigh still for the most part and the shin for `shin_share`
            (a walker's skirt swings with the thighs and is not drawn back by a bent knee; the fit to the sitting clips then lets the hem
            fall from the knees)."""
            w = np.zeros(len(jn))
            knee = body.joint(side + "Leg")[1]
            a = shin_share * float(np.clip((knee + .035 * H - y) / (.07 * H), 0, 1))
            w[jn.index(side + "UpLeg")] += 1 - a
            w[jn.index(side + "Leg")] += a
            return w
        for i, p in enumerate(P):
            if p[1] < crotch and with_legs:
                # (below the crotch: between the legs as the two legs are, by how far to each side, eased over the width between them so
                # the cloth between the legs stretches instead of parting)
                f = float(np.clip(.5 + p[0] / (spread * between), 0, 1))
                f = f * f * (3 - 2 * f)
                Wfull[i] = f * leg_w("Left", p[1]) + (1 - f) * leg_w("Right", p[1])
                # (between the legs part of it stays with the hips: a walker's skirt is one tube that swings with a share of the legs'
                # motion, a sitter's sags between the knees instead of rising with both thighs into a mound)
                mid = 1 - abs(2 * f - 1)
                knee_y = body.joint("LeftLeg")[1]
                above = float(np.clip((p[1] - knee_y) / (.05 * H), 0, 1))
                q = mid * (hips_low + (.55 - hips_low) * above)
                Wfull[i] *= (1 - q)
                Wfull[i, hips] += q
                blend = float(np.clip((crotch - p[1]) / (.06 * H), 0, 1))
                Wfull[i] = blend * Wfull[i] + (1 - blend) * nearest_w(cand_all, p)
                continue
            if not with_legs and p[1] < crotch + .3 * H:
                # (a panel hanging free behind: from the shoulder blades down more and more held by the foot of the spine alone, which
                # stays upright: a sitter's hips tip back and the legs swing, and neither takes it along)
                g = float(np.clip((crotch + .3 * H - p[1]) / (.25 * H), 0, 1))
                g = g * g * (3 - 2 * g)
                Wfull[i] = (1 - g) * nearest_w(cand_all, p)
                Wfull[i, hips] += g
                continue
            cand = cand_all[np.abs(body.P[cand_all, 1] - p[1]) < .05 * H]
            if not len(cand):
                cand = cand_all
            d = np.linalg.norm(body.P[cand] - p, axis=1)
            o = np.argsort(d)[:8]
            k, dk = cand[o], d[o]
            iw = 1 / (dk + .005) ** 2
            for v, f in zip(k, iw / iw.sum()):
                for c4 in range(4):
                    Wfull[i, body.J[v, c4]] += body.W[v, c4] * f
            gap = np.clip((dk[0] - lift - .004) / (bridge * H / 1.75), 0, 1)
            Wfull[i] *= (1 - .85 * gap)
            Wfull[i, hips] += .85 * gap
        if fit:
            # (the points below the crotch weighted to the hips and legs alone: fitted to the sitting clips)
            bi = [jn.index(x) for x in FIT_BONES]
            region = (P[:, 1] < crotch + fit_above * H) & (Wfull[:, bi].sum(1) > .95 * Wfull.sum(1))
            knee_r = body.joint("LeftLeg")[1]
            radii = leg_radii(body)
            Wfull = fit_weights(body, P, Wfull, lambda M, q0: sit_targets(body, M, q0, P, knee_r, lift * .5 + thick * H / 1.75,
                                                                          grid=(rows, m, closed), worn=worn), region,
                                clear=lambda M, Q: clear_legs(body, M, Q, radii, .008 * H + thick * H / 1.75))
        T = []
        for i in range(rows - 1):
            for k in range(m if closed else m - 1):
                a, bb = i * m + k, i * m + (k + 1) % m
                cc, d = a + m, bb + m
                T += [[a, cc, bb], [bb, cc, d]]
        T = np.array(T)
        # outward
        N = mb.vertex_normals(P, T)
        out = P - np.array([c[0], 0, c[1]])
        out[:, 1] = 0
        if (N * out).sum() < 0:
            T = T[:, [0, 2, 1]]
        row_of_tri = T.min(1) // m
        tcol = np.array([colour] * len(T), dtype=object)
        if hem:
            tcol[row_of_tri >= rows - 1 - hem_rows] = hem
        top = np.argsort(-Wfull, 1)[:, :4]
        W4 = np.take_along_axis(Wfull, top, 1)
        W4 /= W4.sum(1, keepdims=True)
        # the inside: the same surface turned, `thick` in (a skirt's lining, a panel's back), and the edges joining them, so the cloth
        # shows its thickness at the hem (and a panel at its sides and top)
        inner = P - mb.unit(out + 1e-9) * thick * H / 1.75
        n0 = len(P)
        P2 = np.r_[P, inner]
        T2 = [T, T[:, [0, 2, 1]] + n0]
        C2 = [tcol, tcol]
        edges = [[(rows - 1) * m + k for k in range(m)] + ([(rows - 1) * m] if closed else [])]
        if not closed:
            edges += [[i * m for i in range(rows)], [i * m + m - 1 for i in range(rows)], [k for k in range(m)]]
        ec = hem or colour
        for line in edges:
            for a_, b_ in zip(line[:-1], line[1:]):
                T2.append(np.array([[a_, b_, b_ + n0], [a_, b_ + n0, a_ + n0], [a_, b_ + n0, b_], [a_, a_ + n0, b_ + n0]]))
                C2.append(np.array([ec] * 4, dtype=object))
        T2 = np.vstack(T2)
        # (each edge band facing out of the cloth)
        pieces.append((P2, T2, np.r_[top, top], np.r_[W4, W4], np.concatenate(C2)))
    return pieces


# ---------------------------------------------------------------- weights fitted to poses
# A sheet's weights below the crotch are first made by rules (the legs' share by the side, the hips' share between the legs), then fitted
# so the sheet does in the sitting clips what cloth does: what lies over the thighs rests on them (no dome standing off the lap), what is
# between them sags, what hangs below the knees hangs. Each point's weights over the hips and the legs' four bones are the blend whose
# skinned places come nearest to those targets in the sitting frames and to the rules' own places in the walking frames (so a skirt still
# swings as one tube), and not far from the rules' weights. Weights only: the engine skins as before.
FIT_BONES = ("Hips", "LeftUpLeg", "RightUpLeg", "LeftLeg", "RightLeg", "Spine02", "Spine01")
FIT_SITS = (("sit_straight", (0.4, 1.2, 2.4)), ("Sit_and_Drink", (0.4, 1.4, 2.6)))
FIT_WALK = ("Walking", 6)
FIT_WALK_W = .35         # how much the walking frames count against a sitting one
FIT_KEEP = .012          # a weight's change from the rules costs as much as this many model units of error
_MATS = {}


def pose_mats(body, clip, t):
    """The skinning matrices of `body` (its joints' order) in its own clip `clip` at `t` seconds (cached)."""
    import meshclips as mc
    key = (id(body.src), clip, round(t, 4), round(body.k, 6))
    if key not in _MATS:
        tracks = body.src.clips()[clip]
        pose = mc.pose_at(tracks, t)
        for d in pose.values():
            if "translation" in d:
                d["translation"] = np.asarray(d["translation"]) * body.k
        sk = mc.Skel.of_body(body)
        keep = getattr(body, "sit_knees", {}).get(clip)
        if keep is not None:
            pose = mc.knees_in(sk, [pose], keep)[0]
        Wd = sk.world(pose)
        _MATS[key] = np.array([Wd[j] @ body.ibm[k] for k, j in enumerate(body.joints)])
    return _MATS[key]


def skin_pts(M, P, Wfull):
    """Points `P` skinned with full weight rows `Wfull` (n x joints) by matrices `M`."""
    Ph = np.c_[P, np.ones(len(P))]
    each = np.einsum("bij,nj->nbi", M[:, :3], Ph)          # (n, joints, 3)
    return np.einsum("nb,nbi->ni", Wfull, each)


def sit_targets(body, M, q0, P, knee_y, rest_on, sag=.45, sag_cap=.045, hang_flare=.12, grid=None, worn=None):
    """Where cloth at the skinned places `q0` (rest places `P`) would lie in a sitting frame (matrices `M`): a point over the thighs, in
    their top part or above it, rests on them `rest_on` above their top; one above the knees with nothing under it sags by how far it is
    from what holds it; what hangs below the knees stays. The moves are smoothed over the sheet's `grid` (rows, columns, closed). What the
    thighs carry is the body's legs and what is `worn` over them already ([(P, J, W)]: the outfit's shell, a tunic's skirt under a panel)."""
    H = body.height()
    legs = np.where(body.in_zones("thigh", "shin", "pelvis"))[0]
    Ph = np.c_[body.P[legs], np.ones(len(legs))]
    qb = np.zeros((len(legs), 3))
    for c4 in range(4):
        qb += body.W[legs, c4:c4 + 1] * np.einsum("nij,nj->ni", M[body.J[legs, c4]], Ph)[:, :3]
    sup = qb
    for Pw_, Jw_, Ww_ in worn or []:
        m_ = Pw_[:, 1] < body.joint("LeftUpLeg")[1]
        if m_.any():
            Ph_ = np.c_[Pw_[m_], np.ones(m_.sum())]
            q_ = np.zeros((m_.sum(), 3))
            for c4 in range(Jw_.shape[1]):
                q_ += Ww_[m_, c4:c4 + 1] * np.einsum("nij,nj->ni", M[Jw_[m_, c4]], Ph_)[:, :3]
            sup = np.r_[sup, q_]
    # the front of the cloth laid along the lap: as far from its top along the thighs as it hangs below it standing (a short skirt or a
    # panel lies on the lap and ends there; a long one's lap the same, toward the knees fading into the rules below)
    q0 = q0.copy()
    hz = body.joint("Hips")[2]
    if grid is not None and not os.environ.get("KIT_NO_DRAPE"):
        rows, m, closed = grid
        col = np.arange(len(q0)) % m
        drop = np.clip(P[col, 1] - P[:, 1], 0, None)
        jn = body.jnames
        joint = lambda n: (M[jn.index(n)] @ np.r_[body.joint(n), 1])[:3]  # noqa: E731
        spread = abs(body.joint("LeftUpLeg")[0] - body.joint("RightUpLeg")[0])
        fL = np.clip(.5 + P[:, 0] / (2 * spread), 0, 1)
        fL = fL * fL * (3 - 2 * fL)
        dL, dR = joint("LeftLeg") - joint("LeftUpLeg"), joint("RightLeg") - joint("RightUpLeg")
        lenL = np.linalg.norm(body.joint("LeftLeg") - body.joint("LeftUpLeg"))
        d = mb.unit(fL[:, None] * mb.unit(dL) + (1 - fL)[:, None] * mb.unit(dR))
        T0 = q0[col]
        knee_at = fL[:, None] * joint("LeftLeg") + (1 - fL)[:, None] * joint("RightLeg")
        reach = np.clip(((knee_at - T0) * d).sum(1), .2 * lenL, None)
        along = np.minimum(drop, reach)
        dr = T0 + d * along[:, None]
        dr[:, 1] -= np.clip(drop - reach, 0, None)
        ang = np.degrees(np.arctan2(np.abs(P[:, 0]), P[:, 2] - hz))
        # (only the lap: toward the knees the rules for what falls from them take over)
        fade = np.clip((reach - drop) / (.35 * reach), 0, 1)
        w = (np.clip((75 - ang) / 35, 0, 1) * (drop > 0) * fade)[:, None]
        q0 = q0 + w * (dr - q0)
    cell = .012 * H
    lo = np.minimum(sup.min(0), q0.min(0)) - 2 * cell
    ix = ((sup[:, [0, 2]] - lo[[0, 2]]) / cell).astype(int)
    dims = ix.max(0) + 3
    ixq = np.clip(((q0[:, [0, 2]] - lo[[0, 2]]) / cell).astype(int), 0, None)
    dims = np.maximum(dims, ixq.max(0) + 3)
    top = np.full(dims, -np.inf)
    np.maximum.at(top, (ix[:, 0], ix[:, 1]), sup[:, 1])
    # (a cell's neighbours: no holes between the mesh's points)
    t2 = top.copy()
    for dx in (-1, 0, 1):
        for dz in (-1, 0, 1):
            t2 = np.maximum(t2, np.roll(np.roll(top, dx, 0), dz, 1))
    top = t2
    sup = top[ixq[:, 0], ixq[:, 1]]
    has = np.isfinite(sup)
    move = np.zeros_like(q0)
    lap = P[:, 1] > knee_y
    # (the front of the cloth, in the rest pose, rests on the thighs wherever it is; elsewhere what is in their top part or above them)
    front = (P[:, 2] - hz) > .5 * np.abs(P[:, 0])
    near_top = has & ((q0[:, 1] > sup - .022 * H) | front)
    move[near_top, 1] = sup[near_top] + rest_on - q0[near_top, 1]
    free = ~has & lap
    if free.any():
        cells = np.argwhere(np.isfinite(top))
        cxz = lo[[0, 2]] + (cells + .5) * cell
        d = np.sqrt(((q0[free][:, None, [0, 2]] - cxz[None]) ** 2).sum(2)).min(1)
        # (less toward the knees: the cloth's edge over them is held across)
        k = np.clip((P[free, 1] - knee_y) / (.06 * H), 0, 1)
        move[free, 1] = -np.minimum(sag * d, sag_cap * H) * k
    # what hangs below the knees hangs from their fronts: no further forward than the legs' front at that place across (the knees', and
    # between them the line joining them), a little more toward the hem
    below = P[:, 1] < knee_y
    if below.any():
        # (each knee's front: the front of that shin and knee; across the gap the line joining them, past them their own)
        shin = np.where(body.in_zones("shin"))[0]
        sh_i = np.searchsorted(legs, shin)
        kx, kf = [], []
        for s_ in ("Left", "Right"):
            m_ = body.side[shin] == s_
            pts = qb[sh_i[m_]]
            kx.append(np.median(pts[:, 0]))
            kf.append(pts[:, 2].max())
        o_ = np.argsort(kx)
        f_at = np.interp(q0[:, 0], np.array(kx)[o_], np.array(kf)[o_])
        drop = np.clip(knee_y - P[:, 1], 0, None)
        limit = f_at + rest_on + hang_flare * drop
        over = below & (q0[:, 2] > limit)
        move[over, 2] = limit[over] - q0[over, 2]
        # (and hangs its length below them: the hem level between the knees, not drawn up where the hips hold it)
        jn = body.jnames
        ky_ = [(M[jn.index(s_ + "Leg")] @ np.r_[body.joint(s_ + "Leg"), 1])[1] for s_ in ("Left", "Right")]
        y_at = np.interp(q0[:, 0], np.array(kx)[o_], np.array(ky_)[o_]) - (knee_y - P[:, 1])
        move[below, 1] = y_at[below] - q0[below, 1]
    if os.environ.get("KIT_FIT_DEBUG"):
        print(f"      sit: {len(q0)} points, {has.sum()} over legs, {near_top.sum()} rest on them (move {np.abs(move[near_top, 1]).mean() if near_top.any() else 0:.3f}), {free.sum()} sag")
    if os.environ.get("KIT_FIT_DUMP") and not os.path.exists(os.environ["KIT_FIT_DUMP"]):
        np.savez(os.environ["KIT_FIT_DUMP"], q0=q0, move=move, qb=qb, P=P)
    if grid is not None:
        rows, m, closed = grid
        mv = move.reshape(rows, m, 3)
        for _ in range(3):
            if closed:
                mv = (np.roll(mv, 1, 1) + 2 * mv + np.roll(mv, -1, 1)) / 4
            else:
                mv[:, 1:-1] = (mv[:, :-2] + 2 * mv[:, 1:-1] + mv[:, 2:]) / 4
            mv[1:-1] = (mv[:-2] + 2 * mv[1:-1] + mv[2:]) / 4
        move = mv.reshape(-1, 3)
    return q0 + move


def leg_radii(body, bins=10):
    """Each leg segment's (side, upper joint, lower joint) radius along it in `bins` (the farthest of its skin from its bone, rest)."""
    out = []
    for side in ("Left", "Right"):
        for z, a, b_ in (("thigh", "UpLeg", "Leg"), ("shin", "Leg", "Foot")):
            m = body.in_zones(z) & (body.side == side)
            A, B_ = body.joint(side + a), body.joint(side + b_)
            ab = B_ - A
            t = np.clip(((body.P[m] - A) @ ab) / (ab @ ab), 0, 1)
            d = np.linalg.norm(body.P[m] - (A + t[:, None] * ab), axis=1)
            r = np.zeros(bins)
            k = np.minimum((t * bins).astype(int), bins - 1)
            np.maximum.at(r, k, d)
            r = np.maximum(r, np.median(r[r > 0]) * .6 if (r > 0).any() else .04)
            out.append((side + a, side + b_, A, B_, r))
    return out


def clear_legs(body, M, Q, radii, margin):
    """Points `Q` (skinned by matrices `M`) pushed out of the legs: no nearer to a leg's bone than its skin there and `margin`."""
    jn = body.jnames
    Q = Q.copy()
    for a, b_, A, B_, r in radii:
        Ap = (M[jn.index(a)] @ np.r_[A, 1])[:3]
        Bp = (M[jn.index(b_)] @ np.r_[B_, 1])[:3]
        ab = Bp - Ap
        t = np.clip(((Q - Ap) @ ab) / (ab @ ab), 0, 1)
        foot = Ap + t[:, None] * ab
        d = Q - foot
        dn = np.linalg.norm(d, axis=1)
        need = r[np.minimum((t * len(r)).astype(int), len(r) - 1)] + margin
        inside = dn < need
        Q[inside] = foot[inside] + d[inside] / np.maximum(dn[inside], 1e-6)[:, None] * need[inside, None]
    return Q


def fit_weights(body, P, Wfull, targets_of, region, clear=None):
    """Weights (full rows) of the points `region` (mask) refitted over FIT_BONES: nearest to `targets_of(M, all points skinned)` in the
    sitting frames and to the rules' places in the walking frames."""
    jn = body.jnames
    bi = [jn.index(b) for b in FIT_BONES]
    idx = np.where(region)[0]
    if not len(idx):
        return Wfull
    W0 = Wfull[idx][:, bi]
    W0 = W0 / np.maximum(W0.sum(1, keepdims=True), 1e-9)
    rows_A, rows_b = [], []
    frames = [(c, t, 1.0, True) for c, ts in FIT_SITS for t in ts]
    dur = max(tr[2][-1] for tr in body.src.clips()[FIT_WALK[0]])
    frames += [(FIT_WALK[0], dur * (k + .5) / FIT_WALK[1], FIT_WALK_W, False) for k in range(FIT_WALK[1])]
    for clip, t, wt, sit in frames:
        M = pose_mats(body, clip, t)
        Ph = np.c_[P[idx], np.ones(len(idx))]
        each = np.einsum("bij,nj->nbi", M[bi, :3], Ph)       # (n, 5, 3)
        q0 = np.einsum("nb,nbi->ni", W0, each)
        tgt = targets_of(M, skin_pts(M, P, Wfull))[idx] if sit else q0
        if clear is not None:
            tgt = clear(M, tgt)
        s = np.sqrt(wt)
        if os.environ.get("KIT_FIT_DEBUG") and sit:
            wv = int(np.argmax(np.linalg.norm(tgt - q0, axis=1)))
            print(f"      worst {clip} {t:.1f}: rest {np.round(P[idx[wv]], 3)} prior {np.round(q0[wv], 3)} target {np.round(tgt[wv], 3)} w0 {np.round(W0[wv], 2)}")
            for b_, e_ in zip(FIT_BONES, each[wv]):
                print(f"        {b_:10s} {np.round(e_, 3)}")
        rows_A.append(each.transpose(0, 2, 1) * s)          # (n, 3, 5)
        rows_b.append(tgt * s)
    A = np.concatenate(rows_A, 1)                             # (n, 3F, 5)
    bb = np.concatenate(rows_b, 1)                            # (n, 3F)
    G = np.einsum("nfi,nfj->nij", A, A)
    h = np.einsum("nfi,nf->ni", A, bb)
    c0 = np.einsum("nf,nf->n", bb, bb)
    mu = FIT_KEEP ** 2 * len(frames)
    best = np.full(len(idx), np.inf)
    bestw = W0.copy()
    import itertools
    nb = len(FIT_BONES)
    for k in range(1, 5):
        for S in itertools.combinations(range(nb), k):
            S = list(S)
            n = len(S)
            K = np.zeros((len(idx), n + 1, n + 1))
            K[:, :n, :n] = G[:, S][:, :, S] + mu * np.eye(n)
            K[:, :n, n] = 1
            K[:, n, :n] = 1
            r = np.zeros((len(idx), n + 1))
            r[:, :n] = h[:, S] + mu * W0[:, S]
            r[:, n] = 1
            try:
                sol = np.linalg.solve(K, r[..., None])[..., 0]
            except np.linalg.LinAlgError:
                continue
            w = np.zeros((len(idx), nb))
            w[:, S] = sol[:, :n]
            ok = (w >= -1e-9).all(1)
            # the objective: |A w - b|^2 + mu |w - w0|^2
            err = np.einsum("ni,nij,nj->n", w, G, w) - 2 * np.einsum("ni,ni->n", w, h) + c0 + mu * ((w - W0) ** 2).sum(1)
            better = ok & (err < best)
            best = np.where(better, err, best)
            bestw[better] = np.clip(w[better], 0, None)
    if os.environ.get("KIT_FIT_DEBUG"):
        Af = np.einsum("nfi,ni->nf", A, bestw) - bb
        A0 = np.einsum("nfi,ni->nf", A, W0) - bb
        nf = A.shape[1] // 3
        e1 = np.linalg.norm(Af.reshape(len(idx), nf, 3), axis=2)
        e0 = np.linalg.norm(A0.reshape(len(idx), nf, 3), axis=2)
        print(f"    fit {len(idx)} points: error before {e0.mean():.3f} (max {e0.max():.3f}), after {e1.mean():.3f} (max {e1.max():.3f})")
    out = Wfull.copy()
    out[idx] = 0
    out[np.ix_(idx, bi)] = bestw / bestw.sum(1, keepdims=True)
    return out


def first_of(wid, nw):
    """For each welded vertex, one body vertex with that weld."""
    first = np.zeros(nw, int)
    first[wid[::-1]] = np.arange(len(wid))[::-1]
    return first


def legs_inside(body, y_top, y_hem, k=.88, k_thigh=None):
    """The legs under a skirt a little thinner (toward their bones), so they stay inside it; the thighs under a long one thinner still
    (`k_thigh`, easing to `k` at the knee: a sitter's lap lies close over them, and they must not show through it)."""
    H = body.height()
    for side in ("Left", "Right"):
        knee = body.joint(side + "Leg")[1]
        for z, (a, bname) in (("thigh", ("UpLeg", "Leg")), ("shin", ("Leg", "Foot"))):
            m = body.in_zones(z) & (body.side == side) & (body.P[:, 1] < y_top) & (body.P[:, 1] > y_hem - .05 * H)
            A, Bj = body.joint(side + a), body.joint(side + bname)
            ab = Bj - A
            t = np.clip(((body.P[m] - A) @ ab) / (ab @ ab), 0, 1)
            axis = A + t[:, None] * ab
            kk = np.full(m.sum(), k)
            if k_thigh is not None:
                e = np.clip((body.P[m, 1] - knee) / (.06 * H), 0, 1)
                kk = k + (k_thigh - k) * e * e * (3 - 2 * e)
            body.P[m] = axis + (body.P[m] - axis) * kk[:, None]


def box(centre, size, frame, vertex, body, colour):
    """A small box (a buckle, a button) on the skin: centre, half sizes (x across, y up, z out) in `frame` (3 unit columns), weighted
    as body vertex `vertex`."""
    sx, sy, sz = size
    corners = np.array([[x, y, z] for x in (-sx, sx) for y in (-sy, sy) for z in (-sz, sz)])
    P = centre + corners @ frame.T
    T = np.array([[0, 1, 3], [0, 3, 2], [4, 6, 7], [4, 7, 5], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]])
    # (outward: check against the centre)
    N = mb.vertex_normals(P, T)
    if ((P - centre) * N).sum() < 0:
        T = T[:, [0, 2, 1]]
    return P, T, np.repeat(body.J[vertex][None], 8, 0), np.repeat(body.W[vertex][None], 8, 0), np.array([colour] * len(T), dtype=object)


def front_frame(n):
    z = mb.unit(n)
    x = mb.unit(np.cross(np.array([0, 1.0, 0]), z))
    y = np.cross(z, x)
    return np.c_[x, y, z]


# ---------------------------------------------------------------- the draped shell
LOW_TRIS = 2300          # the body under the clothes collapsed to about this many triangles (the head and hands, not dressed, kept)
_LOW = {}


def lowres(body, head_tris_of):
    """`body` with the part the clothes cover collapsed to LOW_TRIS triangles (meshsimplify; cached per body)."""
    import meshsimplify as S
    key = id(body)
    if key not in _LOW:
        h = head_tris_of(body)
        z = body.tri_zone()
        hands = h & np.isin(z, [mb.ZONES.index("fore"), mb.ZONES.index("hand")])
        # (the head stays as it is, and the ring where the clothes meet the body's own hands; the hands themselves, only a glove's
        # shape, collapse with the rest)
        locked = np.zeros(len(body.P), bool)
        locked[np.unique(body.T[h & ~hands])] = True
        ring = np.intersect1d(np.unique(body.T[hands]), np.unique(body.T[~h]))
        locked[ring] = True
        _LOW[key] = (body, S.simplify_body(body, int((h & ~hands).sum()) + LOW_TRIS + 500, locked, weld_seams=True))
    return _LOW[key][1]


def weld_graph(b):
    """The welded vertices' positions and their edges (both ways)."""
    wid = b.weld
    nw = wid.max() + 1
    Pw = np.zeros((nw, 3))
    Pw[wid] = b.P
    T = wid[b.T]
    e = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    e = np.unique(np.r_[e, e[:, ::-1]], axis=0)
    e = e[e[:, 0] != e[:, 1]]
    return Pw, T, e


def smooth_field(x, e, free, rounds, alpha=None):
    """`x` (per welded vertex) averaged over neighbours `rounds` times where `free` (by `alpha` of the way, per vertex); the rest hold."""
    deg = np.bincount(e[:, 0], minlength=len(x)).astype(float)
    sh = (-1,) + (1,) * (x.ndim - 1)
    a = (np.ones(len(x)) if alpha is None else alpha).reshape(sh) * free.reshape(sh)
    for _ in range(rounds):
        acc = np.zeros_like(x)
        np.add.at(acc, e[:, 0], x[e[:, 1]])
        avg = acc / np.maximum(deg, 1).reshape(sh)
        x = x + a * (avg - x)
    return x


def grow_max(x, e, rounds):
    for _ in range(rounds):
        m = x.copy()
        np.maximum.at(m, e[:, 0], x[e[:, 1]])
        x = m
    return x


def drape(D, b, cover, table, belt_colour, stiff=None):
    """Where the cloth lies, per welded vertex: the body under it smoothed (its muscles and toes gone; the bare skin round it holds it),
    then pushed out just enough to clear the body's highest points near each place, so cloth spans hollows instead of following them;
    over the torso it hangs: from the chest (a woman's bust, by the table's `drape`) straight down to the belt, from the belt over the
    hips. Returns (welded positions, their normals) of that surface; a garment's thickness goes on top along the normals."""
    Pw, T, e = weld_graph(b)
    H = D.H
    free = cover.copy()
    wz = np.zeros(len(Pw), int)
    wz[b.weld] = b.zone
    # (feet keep their shape in a boot: only their toes smoothed away)
    alpha = np.where(wz == mb.ZONES.index("foot"), .7, 1.0)
    S = smooth_field(Pw, e, free, 36, alpha)
    N = mb.unit(mb.vertex_normals(S, T))
    out = np.where(cover, ((Pw - S) * N).sum(1), 0.0)
    env = np.maximum(out, 0)
    env = grow_max(env, e, 3)
    env = np.maximum(smooth_field(env, e, cover, 4), np.maximum(out, 0))
    # (a boot keeps none of the toes' bumps: only part of the envelope over the feet)
    env = np.where(wz == mb.ZONES.index("foot"), .1 * env, env)
    Q = S + N * env[:, None]
    Q = np.where(cover[:, None], Q, Pw)
    # the hang over the torso (cylindrical about the hips' upright line)
    torso = cover & np.isin(wz, [mb.ZONES.index(z) for z in TORSO])
    cz = b.joint("Hips")[2]
    x, y, z = Q[:, 0], Q[:, 1], Q[:, 2] - cz
    r = np.hypot(x, z)
    a = np.arctan2(x, z)
    step, nang = .008 * H, 48
    y_top = D.rows["apex" if D.female else "chest"]
    y_belt = D.rows["belt_top" if D.female else "belt"] + D.belt_half()
    y_low = D.rows["belt"] - D.belt_half()
    y_bot = (y_low if table.get("_tunic") else D.rows["crotch"] + .03 * H)
    rows = np.arange(y_top, y_bot - step, -step)
    ai = ((a + np.pi) / (2 * np.pi) * nang).astype(int) % nang
    ri = np.clip(np.round((y_top - y) / step).astype(int), 0, len(rows) - 1)
    G = np.full((len(rows), nang), np.nan)
    sel = torso & (y <= y_top + step) & (y >= y_bot - step)
    for i, j, rr in zip(ri[sel], ai[sel], r[sel]):
        if not (G[i, j] >= rr):
            G[i, j] = rr
    for i in range(len(rows)):
        row = G[i]
        if np.isnan(row).all():
            G[i] = G[i - 1] if i else 0
            continue
        good = np.where(~np.isnan(row))[0]
        for j in np.where(np.isnan(row))[0]:
            d = np.minimum(np.abs(good - j), nang - np.abs(good - j))
            row[j] = row[good[np.argmin(d)]]
    for _ in range(3):
        G = (np.roll(G, 1, 1) + 2 * G + np.roll(G, -1, 1)) / 4
    hang = G.copy()
    for i in range(1, len(rows)):
        y_i = rows[i]
        if y_belt <= y_i or y_i <= y_low:
            hang[i] = np.maximum(G[i], hang[i - 1] * (.994 if y_i > y_belt else .997))
    # (the belt's own rows gather the cloth: no hang there)
    drape_k = float(np.clip(table.get("drape", .6) * 1.3, 0, 1))
    rt = hang[ri, ai]
    inside_belt = (y < y_belt) & (y > y_low)
    # (the belt gathers it: the hang eases in over a little above and below the belt, none at its edges)
    gather = .035 * H
    ease = np.clip(np.minimum(np.abs(y - y_belt), np.abs(y - y_low)) / gather, 0, 1) if belt_colour is not None else np.ones(len(y))
    ease = ease * ease * (3 - 2 * ease)
    k = np.where(torso & ~inside_belt & (y <= y_top) & (y >= y_bot), drape_k * ease, 0.0)
    k = smooth_field(k, e, torso, 2)
    r2 = r + k * np.maximum(rt - r, 0)
    scale = np.where(r > 1e-6, r2 / np.maximum(r, 1e-6), 1)
    Q = np.c_[x * scale, y, z * scale + cz]
    Q = np.where(cover[:, None], Q, Pw)
    # Everything above becomes one height per vertex along the body's smoothed normal (moving vertices sideways folds triangles over on
    # a mesh this coarse), relaxed as a height, never below the skin; armour relaxed much further (its plates are rigid)
    Nb = mb.unit(mb.vertex_normals(Pw, T))
    for _ in range(6):
        acc = np.zeros_like(Nb)
        np.add.at(acc, e[:, 0], Nb[e[:, 1]])
        Nb = mb.unit(Nb + acc)
    h = np.where(cover, ((Q - Pw) * Nb).sum(1), 0.0)
    floor = .002 * H / 1.75
    # (no vertex far above its neighbours: a single one standing out is a spike, not cloth)
    deg = np.maximum(np.bincount(e[:, 0], minlength=len(h)), 1)
    for _ in range(3):
        avg = np.bincount(e[:, 0], weights=h[e[:, 1]], minlength=len(h)) / deg
        h = np.where(cover, np.minimum(h, avg + .006 * H), h)
    for _ in range(4):
        h = np.maximum(smooth_field(h, e, cover, 3), floor * cover)
    if stiff is not None and stiff.any():
        for _ in range(4):
            h = np.maximum(smooth_field(h, e, stiff, 4), .004 * H / 1.75 * stiff)
    dsp = Nb * h[:, None]
    Q = Pw + dsp
    Nq = mb.unit(mb.vertex_normals(Q, T))
    return Q, Nq


# armour stands off the body further than its table's thickness alone
STAND_OFF = {F.METAL: 1.3, F.METAL_DARK: 1.3, F.MAIL: 1.3, F.MAIL_DARK: 1.3, F.LEATHER: 1.25}


def skin_w(body, P, cand, n=6):
    """Each point's weights from the body's vertices `cand` (indices) nearest it."""
    Wf = np.zeros((len(P), len(body.jnames)))
    for i, p in enumerate(P):
        d = np.linalg.norm(body.P[cand] - p, axis=1)
        o = np.argsort(d)[:n]
        iw = 1 / (d[o] + .005) ** 2
        for v, f in zip(cand[o], iw / iw.sum()):
            for c4 in range(4):
                Wf[i, body.J[v, c4]] += body.W[v, c4] * f
    top = np.argsort(-Wf, 1)[:, :4]
    W4 = np.take_along_axis(Wf, top, 1)
    return top, W4 / np.maximum(W4.sum(1, keepdims=True), 1e-9)


def slab(P, rows, cols, inward, thick, body, cand, colour, edge_colour=None, closed=False):
    """A grid of points (rows x cols, row-major) made a piece with thickness: its outer face, an inner face `thick` along -`inward`
    (per point unit vectors pointing out of the piece's front), the edges between them; weighted from the body's `cand` vertices."""
    m = cols
    T = []
    for i in range(rows - 1):
        for k in range(m if closed else m - 1):
            a, b_ = i * m + k, i * m + (k + 1) % m
            T += [[a, a + m, b_], [b_, a + m, b_ + m]]
    T = np.array(T)
    N = mb.vertex_normals(P, T)
    if (N * inward).sum() < 0:
        T = T[:, [0, 2, 1]]
    n0 = len(P)
    P2 = np.r_[P, P - inward * thick]
    T2 = [T, T[:, [0, 2, 1]] + n0]
    C2 = [np.array([colour] * len(T), dtype=object)] * 2
    lines = [[(rows - 1) * m + k for k in range(m)], [k for k in range(m)]]
    if not closed:
        lines += [[i * m for i in range(rows)], [i * m + m - 1 for i in range(rows)]]
    else:
        lines = [ln + [ln[0]] for ln in lines]
    for ln in lines:
        for a, b_ in zip(ln[:-1], ln[1:]):
            T2.append(np.array([[a, b_, b_ + n0], [a, b_ + n0, a + n0], [a, b_ + n0, b_], [a, a + n0, b_ + n0]]))
            C2.append(np.array([edge_colour or colour] * 4, dtype=object))
    J, W = skin_w(body, P, cand)
    return P2, np.vstack(T2), np.r_[J, J], np.r_[W, W], np.concatenate(C2)


def pauldron(body, side, shell_pts, kind):
    """A shoulder's guard: a dome over the cap of the shoulder clearing what is under it, and a lame below its rim (plate), weighted
    to the shoulder and the top of the arm."""
    H = body.height()
    A = body.joint(side + "Arm")
    sx = np.sign(A[0]) or 1.0
    o = mb.unit(np.array([sx * .75, 1.0, 0.0]))
    u = mb.unit(np.cross(o, np.array([0, 0, 1.0])))
    v = np.cross(o, u)
    reach = 72 if kind == "plate" else 62
    cand_pts = shell_pts[np.linalg.norm(shell_pts - A, axis=1) < .14 * H]
    def dirs(t0, t1, rows, cols=16):
        th = np.radians(np.linspace(t0, t1, rows))
        ph = np.linspace(0, 2 * np.pi, cols, endpoint=False)
        return np.array([np.cos(a) * o + np.sin(a) * (np.cos(b_) * u + np.sin(b_) * v) for a in th for b_ in ph])
    pieces = []
    cand = np.where(body.in_zones("upper", "chest"))[0]
    for k, (t0, t1, grow, drop) in enumerate([(0, reach, 1.0, 0.0)] + ([(reach - 14, reach + 14, 1.04, .012)] if kind == "plate" else [])):
        D = dirs(max(t0, 1e-3), t1, 5 if k == 0 else 3)
        # (each direction's radius: past whatever of the dressed shell lies near that direction)
        rel = cand_pts - A
        dist = np.linalg.norm(rel, axis=1)
        cosang = (rel / np.maximum(dist, 1e-9)[:, None]) @ D.T
        R = np.where(cosang > .93, dist[:, None], 0).max(0)
        R = np.maximum(R, .045 * H) + (.012 if kind == "plate" else .008) * H / 1.75
        R = np.convolve(np.r_[R[-2:], R, R[:2]], np.ones(5) / 5, "valid") if False else R
        R = R * grow
        P = A - o * drop * H + D * R[:, None]
        pieces.append(slab(P, len(D) // 16, 16, D, .005 * H / 1.75, body, cand, F.METAL if kind == "plate" else F.LEATHER_DARK,
                           edge_colour=F.METAL_DARK if kind == "plate" else None, closed=True))
    return pieces


# ---------------------------------------------------------------- an outfit


def dress(body, female, style, head_tris_of, glove_tris_of):
    """The outfit `style` (lowpoly.KIT_OUT) on `body`: (P, N, T, J, W, UV source per vertex or None, colour per triangle)."""
    table = lowpoly_tables(style, female)
    D = Dresser(lowres(body, head_tris_of), female, None)
    b = D.b
    H = D.H
    extras = []
    for name, arg in table["extra"]:
        extras.append((name, arg))
    skirt = next((a for n, a in extras if n == "skirt"), None)
    # A tunic's skirt: the leg table's first short stretches in the torso's colour (and a hem after it) hang as cloth of their own from
    # the belt, the legs under them take the next colour (the table painted them on the thighs: shorts)
    tunic = None
    legs = table["leg"]
    bottom = table["torso"][0][1]
    if bottom != SKIN and len(legs) > 1 and legs[0][1] == bottom and not any(n in ("skirt", "faulds") for n, _ in extras):
        k = 0
        while k + 1 < len(legs) and legs[k + 1][0] <= .7 and legs[k][1] != SKIN and (k == 0 or legs[k + 1][0] - legs[k][0] < .2):
            k += 1
        if k:
            to = legs[k][0]
            tunic = dict(colour=bottom, hem=legs[1][1] if k > 1 else None, to=to + .06, ragged=table.get("_ragged", False))
            under = (legs[k][1], legs[k][2])
            belt_row = table["belt"][0] if table.get("belt") else "belt"
            torso = [("crotch",) + under, (belt_row, bottom, table["torso"][0][2])] + table["torso"][1:]
            table = dict(table, torso=torso, leg=[(0,) + under] + legs[k + 1:], _tunic=True)
    boot = table.get("boot") or 1.7
    y_hem = None
    if skirt is not None:
        side = "Left"
        y_hem = b.joint(side + "Leg")[1] + (b.joint(side + "Foot")[1] - b.joint(side + "Leg")[1]) * (boot - 1) + .02 * H
        legs_inside(b, D.rows["crotch"] + .02 * H, y_hem, k_thigh=.74)
    if tunic is not None:
        y_tunic = b.joint("LeftUpLeg")[1] + (b.joint("LeftLeg")[1] - b.joint("LeftUpLeg")[1]) * tunic["to"]
        legs_inside(b, D.rows["crotch"] + .02 * H, y_tunic, k=.95)
        # (the hips and buttocks under it drawn in toward the body's upright line, easing in below the belt: they stay inside it)
        y_b = D.rows[table["belt"][0]] - D.belt_half() if table.get("belt") else D.rows["belt"]
        m = b.in_zones("pelvis", "thigh", "waist") & (b.P[:, 1] < y_b) & (b.P[:, 1] > y_tunic - .03 * H)
        t = np.clip((y_b - b.P[m, 1]) / (.03 * H), 0, 1)
        k = 1 - .07 * t * t * (3 - 2 * t)
        cz = b.joint("Hips")[2]
        b.P[m, 0] *= k
        b.P[m, 2] = cz + (b.P[m, 2] - cz) * k
    D.cuts(table)
    # regions of the extras on the body
    C0 = None
    regions = []

    def centroids():
        return b.P[b.T].mean(1)
    pauld = next((a for n, a in extras if n == "pauldrons"), None)
    if pauld is not None:
        r = .052 * H
        for side in ("Left", "Right"):
            cap = b.joint(side + "Arm") + np.array([0, .012 * H, 0])
            b.cut(lambda P, cap=cap: np.linalg.norm(P - cap, axis=1) - r, b.in_zones("upper", "chest"))
    strap = next((a for n, a in extras if n == "strap"), None)
    if strap is not None:
        p0 = np.array([-.075 * H, D.rows["belt"]])
        p1 = np.array([.06 * H, D.rows["trap"]])
        dvec = mb.unit(p1 - p0)
        nrm = np.array([-dvec[1], dvec[0]])
        sw = .014 * H
        sf = lambda P: (P[:, [0, 1]] - p0) @ nrm  # noqa: E731
        for s in (-1, 1):
            b.cut(lambda P, s=s: sf(P) - s * sw, b.in_zones(*TORSO))
    C0 = centroids()
    zn = np.array(mb.ZONES)[b.tri_zone()]
    if pauld is not None:
        kind = pauld.get("kind", "leather")
        c = F.LEATHER_DARK if kind == "leather" else F.METAL
        th = .016 if kind == "leather" else .026
        m = np.zeros(len(b.T), bool)
        for side in ("Left", "Right"):
            cap = b.joint(side + "Arm") + np.array([0, .012 * H, 0])
            m |= (np.linalg.norm(C0 - cap, axis=1) < .052 * H) & np.isin(zn, ("upper", "chest"))
        regions.append((m, c, th))
    if strap is not None:
        m = np.isin(zn, TORSO) & (np.abs(sf(C0)) < sw) & (C0[:, 1] > D.rows["belt"] - .02 * H)
        regions.append((m, strap["colour"], .013))
    sleeves = any(n == "sleeves" for n, _ in extras)
    col, lift = D.colour(table, regions)

    # the triangles of the outfit: everything below the collar and above the cuffs
    keep = ~head_tris_of(b)
    if skirt is not None:
        # (the legs under a long skirt are not made, but for a stretch above the hem: no one sees them, and a sitter's lap resting close
        # over them, or the skirt swinging behind a stepping shin, would show them through it)
        Cb = b.P[b.T].mean(1)
        knee = b.joint("LeftLeg")[1]
        tz = b.tri_zone()
        keep &= ~(np.isin(tz, [mb.ZONES.index("thigh"), mb.ZONES.index("shin")]) & (Cb[:, 1] < D.rows["crotch"] - .005 * H) & (Cb[:, 1] > y_hem + .05 * H))
    tri_idx = np.where(keep)[0]
    # vertex copies by (welded vertex, colour), on the draped surface and lifted by their colour's thickness (the largest of its
    # triangles of that colour); armour further, the upper arms and thighs a little roomier, the edges where a colour ends rolled
    Ns = smooth_normals(b)
    wid = b.weld
    nw = wid.max() + 1
    cover = np.zeros(nw, bool)
    clothed = np.array([c != SKIN for c in col])
    cover[np.unique(wid[b.T[tri_idx[clothed[tri_idx]]]])] = True
    stiff = np.zeros(nw, bool)
    metal = np.array([c in (F.METAL, F.METAL_DARK) for c in col])
    stiff[np.unique(wid[b.T[tri_idx[metal[tri_idx]]]])] = True
    Q, Nq = drape(D, b, cover, table, table["belt"][1] if table.get("belt") else None, stiff)
    ta, tl = D.limb_t(b.P, "arm"), D.limb_t(b.P, "leg")
    roomy = np.where(b.in_zones("upper"), .006 * np.clip(1.15 - ta, 0, 1), 0) + np.where(b.in_zones("thigh"), .007 * np.clip(1.1 - tl, 0, 1), 0)
    roomy *= H / 1.75
    # (the edges: welded vertices where the garment's colours meet each other, the skin or its open end; and their neighbours)
    ncol = {}
    for t in tri_idx:
        for v in b.T[t]:
            ncol.setdefault(wid[v], set()).add(col[t])
    edge = np.zeros(nw, bool)
    for w_, cs in ncol.items():
        edge[w_] = len(cs) > 1
    edge[np.unique(wid[b.T[~keep]])] = True
    edge &= cover
    _, _, ge = weld_graph(b)
    near = grow_max(edge.astype(float), ge, 1) > 0
    roll = np.where(edge, .0035, np.where(near & cover, .0015, 0)) * H / 1.75
    roll = np.maximum(smooth_field(roll, ge, cover & ~edge, 2), np.where(edge, roll, 0))
    if tunic is not None:
        # (under a tunic's skirt nothing stands out: no room, no rolled edges)
        y_b = D.rows[table["belt"][0]] - D.belt_half() if table.get("belt") else D.rows["belt"]
        Pw_t, _, _ = weld_graph(b)
        under = (Pw_t[:, 1] < y_b) & (Pw_t[:, 1] > y_tunic - .02 * H)
        roll[under] = 0
        roomy[under[wid]] = 0
    flat = np.zeros(nw, bool)
    if skirt is not None:
        # (the legs under a long skirt lie flat on the skin: a sitter's lap rests close over them and they must not show through it)
        Pw_s, _, _ = weld_graph(b)
        flat = (Pw_s[:, 1] < D.rows["crotch"] + .01 * H) & (Pw_s[:, 1] > y_hem - .03 * H) & np.isin(b.zone[first_of(wid, nw)], [mb.ZONES.index(z) for z in ("thigh", "shin")])
        roll[flat] = 0
        roomy[flat[wid]] = 0
    keys = {}
    Pout, Nout, Jout, Wout, src = [], [], [], [], []
    Ccopy = []
    vlift = {}
    for t in tri_idx:
        for v in b.T[t]:
            key = (wid[v], col[t])
            vlift[key] = max(vlift.get(key, 0), lift[t] * STAND_OFF.get(col[t], 1.0))
    top_lift = {}
    for (w_, c_), L_ in vlift.items():
        top_lift[w_] = max(top_lift.get(w_, 0), L_)
    # (sleeves: a robe's widen toward the wrist)
    Tout, Cout = [], []
    for t in tri_idx:
        tri = []
        for v in b.T[t]:
            key = (wid[v], col[t], v if col[t] == SKIN else -1)
            if key not in keys:
                L = vlift[(wid[v], col[t])]
                if sleeves and b.zone[v] == mb.ZONES.index("fore") and col[t] != SKIN:
                    tt, _ = b.along("fore", b.P[v:v + 1])
                    L += .022 * H / 1.75 * float(np.clip(tt[0], 0, 1)) ** 1.5
                if col[t] == SKIN:
                    p, n_ = b.P[v].copy(), Ns[v]
                else:
                    w_ = wid[v]
                    # (only the outer of two garments meeting rolls its edge: a belt's over the tunic, not the tunic's under it)
                    L += roomy[v] + (roll[w_] if L >= top_lift.get(w_, 0) - 1e-9 else 0)
                    if flat[w_]:
                        L *= .25
                    p, n_ = Q[w_] + Nq[w_] * L, Nq[w_]
                if b.P[v, 1] < .03 * H:
                    p[1] = max(p[1], b.P[v, 1])
                keys[key] = len(Pout)
                Pout.append(p)
                Ccopy.append(col[t])
                Nout.append(n_)
                Jout.append(b.J[v])
                Wout.append(b.W[v])
                src.append(v if col[t] == SKIN else -1)
            tri.append(keys[key])
        Tout.append(tri)
        Cout.append(col[t])
    Pout, Tout = np.array(Pout), np.array(Tout)
    if style == "plate_armor":
        # (the cuirass's ridge down the middle of the breastplate)
        cz = b.joint("Hips")[2]
        cols_ = np.array([inv_c for inv_c in Ccopy])
        m = (cols_ == F.METAL) & (Pout[:, 2] > cz) & (np.abs(Pout[:, 0]) < .07 * H) & (Pout[:, 1] > D.rows["belt"]) & (Pout[:, 1] < D.rows["clav"])
        Pout[m, 2] += .009 * H * (1 - np.abs(Pout[m, 0]) / (.07 * H)) ** 1.6
    # rims: edges between copies of the same welded vertices at different heights, and the outfit's open edges that are lifted
    vert_w = np.array([0] * len(Pout))
    inv = {}
    for (w_, c_, _), i in keys.items():
        inv[i] = (w_, c_)
    welds = np.array([inv[i][0] for i in range(len(Pout))])
    edges = {}
    for k, tri in enumerate(Tout):
        for e in range(3):
            a, bb = tri[e], tri[(e + 1) % 3]
            key = (min(welds[a], welds[bb]), max(welds[a], welds[bb]))
            edges.setdefault(key, []).append((k, a, bb))
    rimT, rimC = [], []
    extraP, extraJ, extraW, extraN = [], [], [], []
    base_n = len(Pout)
    low_copy = {}

    def lowered(i):
        """A copy of vertex i at the skin (for a rim down to it)."""
        if i not in low_copy:
            v = None
            w_ = welds[i]
            # (its body vertex: any with that weld)
            v = int(np.where(wid == w_)[0][0])
            low_copy[i] = base_n + len(extraP)
            extraP.append(b.P[v] + Ns[v] * .0015)
            extraN.append(Ns[v])
            extraJ.append(b.J[v])
            extraW.append(b.W[v])
        return low_copy[i]
    lifted = np.linalg.norm(Pout - np.array([b.P[int(np.where(wid == w_)[0][0])] for w_ in welds]), axis=1) if False else None
    del lifted, vert_w
    hgt = {}
    Pw_, _, _ = weld_graph(b)
    for i in range(len(Pout)):
        hgt[i] = float(np.linalg.norm(Pout[i] - Pw_[welds[i]])) if inv[i][1] != SKIN else 0.0
    for key, uses in edges.items():
        if len(uses) == 2:
            (k1, a1, b1), (k2, a2, b2) = uses
            if Cout[k1] == Cout[k2] and a1 in (a2, b2) and b1 in (a2, b2):
                continue
            # two colours meet: a band from the higher side's edge to the lower side's
            h1 = hgt[a1] + hgt[b1]
            h2 = hgt[a2] + hgt[b2]
            if abs(h1 - h2) < .002 * H / 1.75:
                continue
            (kh, ah, bh), (kl, al, bl) = ((k1, a1, b1), (k2, a2, b2)) if h1 > h2 else ((k2, a2, b2), (k1, a1, b1))
            # the lower side's copies of the same welded points, in the higher's order
            lo_a = al if welds[al] == welds[ah] else bl
            lo_b = bl if lo_a == al else al
            rimT += [[bh, ah, lo_a], [bh, lo_a, lo_b]]
            rimC += [Cout[kh]] * 2
        elif len(uses) == 1:
            k, a, bb = uses[0]
            if hgt[a] + hgt[bb] > 0:
                la, lb = lowered(a), lowered(bb)
                rimT += [[bb, a, la], [bb, la, lb]]
                rimC += [Cout[k]] * 2
    if extraP:
        Pout = np.r_[Pout, np.array(extraP)]
        Nout = Nout + extraN
        Jout = Jout + extraJ
        Wout = Wout + extraW
        src = src + [-1] * len(extraP)
    if rimT:
        Tout = np.r_[Tout, np.array(rimT)]
        Cout = Cout + rimC
    pieces = [(Pout, Tout, np.array(Jout), np.array(Wout), np.array(Cout, dtype=object))]
    src = np.array(src)

    # pieces of their own
    arms_z = [mb.ZONES.index(z) for z in ("upper", "fore", "hand")]
    first = np.zeros(nw, int)
    first[wid[::-1]] = np.arange(len(wid))[::-1]
    shell_pts = Pout[:len(welds)][~np.isin(b.zone[first[welds]], arms_z)]
    # (what a sitter's lap already carries, for the sheets laid over it)
    worn = [(Pout[:len(welds)], np.array(Jout[:len(welds)]), np.array(Wout[:len(welds)]))]
    if tunic is not None:
        top = D.rows[table["belt"][0]] - D.belt_half() if table.get("belt") else D.rows["belt"]
        pieces += sheet(b, top + .007 * H, y_tunic, .024, colour=tunic["colour"], hem=tunic["hem"], hem_rows=0, crotch_y=D.rows["crotch"], flare=.005,
                        folds=7, fold_amp=.035, ragged=.035 if tunic["ragged"] else 0.0, lift_top=.001, around=shell_pts, worn=worn)
        worn += [(pc[0], pc[2], pc[3]) for pc in pieces[1:]]
    if pauld is not None:
        for side in ("Left", "Right"):
            pieces += pauldron(b, side, shell_pts, pauld.get("kind", "leather"))
    for name, arg in extras:
        if name == "skirt":
            top = D.rows[table["belt"][0]] if table.get("belt") else D.rows["belt"]
            pieces += sheet(b, top + .006 * H, y_hem, .02, colour=arg["colour"], hem=arg.get("hem"), hem_rows=1, crotch_y=D.rows["crotch"], folds=9, fold_amp=.05, around=shell_pts,
                            flare=.006, worn=worn)
        elif name == "faulds":
            yk = b.joint("LeftUpLeg")[1] + (b.joint("LeftLeg")[1] - b.joint("LeftUpLeg")[1]) * .32
            pieces += sheet(b, D.rows["belt"] - .004 * H, yk, .03, colour=F.METAL_DARK, hem=F.METAL, hem_rows=0, crotch_y=D.rows["crotch"], around=shell_pts,
                            worn=worn)
        elif name == "panel":
            topy = D.rows[{"chest": "chest", "clav": "clav", "belt": "belt"}[arg["top"]]]
            yk = b.joint("LeftUpLeg")[1] + (b.joint("LeftLeg")[1] - b.joint("LeftUpLeg")[1]) * arg["legs"]
            w = arg.get("width", .8) * 90 * .62
            pieces += sheet(b, topy, yk, .022, sectors=[(-w, w)], colour=arg["colour"], hem=arg.get("trim"), hem_rows=0, crotch_y=D.rows["crotch"], around=shell_pts,
                            folds=3, fold_amp=.03, thick=.008, fit_above=.1, worn=worn)
            if arg.get("back"):
                # (the back panel hangs from the back, held by the spine, not the hips (a sitter's hips tip back and would swing it out
                # behind like a board) and not the legs (it hangs free behind them); not fitted to the sitting clips)
                pieces += sheet(b, topy, yk, .022, sectors=[(180 - w, 180 + w)], colour=arg["colour"], hem=arg.get("trim"), hem_rows=0, crotch_y=D.rows["crotch"],
                                around=shell_pts, folds=3, fold_amp=.03, thick=.008, bridge_to="Spine02", with_legs=False, fit=False)
            if arg.get("back") and arg["top"] == "clav":
                pieces += yoke(b, topy, w, shell_pts, arg["colour"])
        elif name == "buttons":
            for k in range(5):
                y = D.rows["belt"] + (D.rows["clav"] - D.rows["belt"]) * (k + .5) / 5
                pts = (np.abs(b.P[:, 0]) < .02 * H) & (np.abs(b.P[:, 1] - y) < .01 * H) & b.in_zones(*TORSO) & (b.P[:, 2] > 0)
                if not pts.any():
                    continue
                v = np.where(pts)[0][np.argmax(b.P[pts, 2])]
                pieces.append(box(b.P[v] + Ns[v] * .011, (.006, .006, .003), front_frame(Ns[v]), v, b, arg["colour"]))
    if table.get("belt") and table["belt"][2]:
        y = D.rows[table["belt"][0]]
        pts = (np.abs(b.P[:, 0]) < .02 * H) & (np.abs(b.P[:, 1] - y) < .012 * H) & b.in_zones(*TORSO) & (b.P[:, 2] > 0)
        v = np.where(pts)[0][np.argmax(b.P[pts, 2])]
        pieces.append(box(b.P[v] + Ns[v] * .016, (.012, .009, .004), front_frame(Ns[v]), v, b, table["belt"][2]))
    # gloves over the body's own hands
    if table["hand"] != SKIN:
        import meshsimplify as S
        g = glove_tris_of(b)
        T = b.T[g]
        used = np.unique(T)
        idx = -np.ones(len(b.P), int)
        idx[used] = np.arange(len(used))
        # (a glove needs far fewer triangles than the hand under it: collapsed to about 300 a hand)
        keep, Tg = S.simplify(b.P[used], idx[T], 600)
        used = used[keep]
        Pg = b.P[used] + Ns[used] * .005
        pieces.append((Pg, Tg, b.J[used], b.W[used], np.array([table["hand"]] * len(Tg), dtype=object)))
    return b, pieces, src


def oriented_normals(P, T, body_pts):
    """The vertex normals of (P, T), each turned to point away from the nearest of the body's points (a rim's or a lining's winding
    may face either way; the light and the baked shade want the side seen from outside)."""
    N = mb.unit(mb.vertex_normals(P, T))
    idx = np.zeros(len(P), int)
    for s0 in range(0, len(P), 400):
        d = ((P[s0:s0 + 400, None] - body_pts[None]) ** 2).sum(2)
        idx[s0:s0 + 400] = d.argmin(1)
    away = (N * (P - body_pts[idx])).sum(1)
    return np.where((away < 0)[:, None], -N, N)


def baked_shade(P, T, occluders, H, N=None):
    """A shade per vertex (0 dark, 1 lit) for folds and overlaps: how much of the sky over each vertex its own outfit and the body
    (`occluders`, points) hide (rays marched through a grid of where they are), brighter toward the top, darker under a belt, in a fold,
    under a skirt. The garment's picture takes it from its colour's ramp (meshfigures.Palette)."""
    pts = np.r_[P, P[T].mean(1), occluders]
    cell = .016 * H
    lo = pts.min(0) - 2 * cell
    dims = np.ceil((pts.max(0) + 2 * cell - lo) / cell).astype(int) + 1
    grid = np.zeros(dims, bool)
    ix = ((pts - lo) / cell).astype(int)
    grid[ix[:, 0], ix[:, 1], ix[:, 2]] = True
    N = oriented_normals(P, T, occluders) if N is None else N
    # (a fixed set of directions over the sphere)
    k = np.arange(40) + .5
    phi = np.arccos(1 - 2 * k / 40)
    th = np.pi * (1 + 5 ** .5) * k
    D = np.c_[np.cos(th) * np.sin(phi), np.cos(phi), np.sin(th) * np.sin(phi)]
    open_ = np.zeros(len(P))
    total = np.zeros(len(P))
    for d in D:
        facing = N @ d
        use = facing > .15
        blocked = np.zeros(len(P), bool)
        for s_ in range(2, 9):
            q = ((P + N * cell * .6 + d * s_ * cell - lo) / cell).astype(int)
            q = np.clip(q, 0, dims - 1)
            blocked |= grid[q[:, 0], q[:, 1], q[:, 2]]
        wgt = facing * (1 + .6 * max(d[1], 0))      # (the sky is brighter above)
        open_ += np.where(use & ~blocked, wgt, 0)
        total += np.where(use, wgt, 0)
    ao = open_ / np.maximum(total, 1e-9)
    # (a hidden corner, e.g. a rim's foot at the skin under a hem, takes the light of what is next to it: the best within ~1.5 cm)
    r2 = (.009 * H) ** 2
    best = ao.copy()
    for s0 in range(0, len(P), 400):
        d = ((P[s0:s0 + 400, None] - P[None]) ** 2).sum(2)
        best[s0:s0 + 400] = np.where(d < r2, ao[None], 0).max(1)
    ao = best
    # (smoothed over the surface: the grid's steps make single vertices speckle)
    e = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    e = np.r_[e, e[:, ::-1]]
    deg = np.bincount(e[:, 0], minlength=len(P)).astype(float)
    for _ in range(6):
        acc = np.zeros(len(P))
        np.add.at(acc, e[:, 0], ao[e[:, 1]])
        ao = .4 * ao + .6 * acc / np.maximum(deg, 1)
    up = np.clip(N[:, 1] * .5 + .5, 0, 1)
    return np.clip(.3 + 1.2 * (ao - .45) + .25 * up, .22, 1)


def yoke(body, y_top, w_deg, shell_pts, colour):
    """A tabard's two panels joined over the shoulders: on each side a band from the front panel's top to the back panel's, lying on the
    dressed shoulders."""
    H = body.height()
    cz = body.joint("Hips")[2]
    pieces = []
    cand = np.where(body.in_zones("chest", "upper", "head"))[0]
    for sx in (1, -1):
        xs = sx * np.linspace(.035, .075, 4) * H
        rows = 9
        P = np.zeros((rows, len(xs), 3))
        near = shell_pts[np.abs(shell_pts[:, 1] - y_top) < .1 * H]
        for j, x in enumerate(xs):
            col = near[np.abs(near[:, 0] - x) < .012 * H]
            zf, zb = col[:, 2].max(), col[:, 2].min()
            for i, t in enumerate(np.linspace(0, 1, rows)):
                z = zf + (zb - zf) * t
                around = col[np.abs(col[:, 2] - z) < .015 * H]
                top = around[:, 1].max() if len(around) else y_top
                P[i, j] = [x, max(top, y_top) + .012 * H / 1.75, z]
        P = P.reshape(-1, 3)
        up = np.tile([0, 1.0, 0], (len(P), 1))
        pieces.append(slab(P, rows, len(xs), up, .006 * H / 1.75, body, cand, colour))
    return pieces


def merge(pieces):
    P, T, J, W, C = [], [], [], [], []
    n = 0
    for p, t, j, w, c in pieces:
        P.append(p)
        T.append(t + n)
        J.append(j)
        W.append(w)
        C.append(c)
        n += len(p)
    return np.vstack(P), np.vstack(T), np.vstack(J), np.vstack(W), np.concatenate(C)


def build_all(bid, body, out, full, palette, styles=None):
    """Every outfit of the kit for body `bid` into out/models; returns their piece definitions."""
    import bodies as B
    import meshfigures as MF
    spec = B.BODIES[bid]
    base, p = spec["ids"]
    female = spec["female"]
    styles = styles or [s for s in __import__("lowpoly").KIT_STYLES if female or s != "dress"]
    # the clothing mask: the CLOTH swatch of the strip
    from PIL import Image
    h, _ = MF.strip_layout()
    cm = Image.new("L", (MF.TEX, h), 0)
    k = palette.colours.index(tuple(F.rgb(F.CLOTH)))
    cm.paste(Image.new("L", (MF.STRIP, MF.STRIP), 255), (k * MF.STRIP, h - MF.STRIP))
    cm.save(f"{out}/models/{p}_cloth_mask.png", optimize=True)
    jpg = mb.image_bytes(full, "JPEG", quality=92, subsampling=0)
    defs = []
    for style in styles:
        b, pieces, src = dress(body, female, style, MF.head_tris, glove_tris)
        P, T, J, W, C = merge(pieces)
        N = mb.vertex_normals(P, T)
        srcfull = np.r_[src, -np.ones(len(P) - len(src), int)]
        bare = np.array([c == SKIN for c in C])
        name = f"{p}_{style}"
        path = f"{out}/models/{name}.glb"
        Nor = oriented_normals(P, T, b.P)
        shade = baked_shade(P, T, b.P, b.height(), Nor)
        if True:
            # (every outfit textured: its plain colours' corners take the shade baked for them from their colour's ramp; the clothing
            # colour a masked feature over its swatch, the skin over the skin mask)
            # textured: the skin's corners keep their picture coordinates; every other corner its colour's swatch
            P2, T2, J2, W2, UV2, src2 = [], [], [], [], [], []
            cache = {}
            for ti, (t, c) in enumerate(zip(T, C)):
                tri = []
                # (a skin triangle across a texture seam, whose corners lie apart in the picture, takes one corner's skin for all three:
                # stretched across the picture it would pick up whatever lies between, the painted underwear)
                flat = None
                if c == SKIN and all(srcfull[v] >= 0 for v in t):
                    uv3 = b.UV[srcfull[t]]
                    if np.abs(uv3 - uv3.mean(0)).max() > .03:
                        flat = srcfull[t[0]]
                for v in t:
                    key = (v, c if c != SKIN else "skin") if flat is None else (v, "flat", ti)
                    if key not in cache:
                        cache[key] = len(P2)
                        src2.append(v)
                        P2.append(P[v])
                        J2.append(J[v])
                        W2.append(W[v])
                        if c == SKIN and srcfull[v] >= 0:
                            UV2.append(MF.uv_into(b.UV[srcfull[v] if flat is None else flat][None])[0])
                        else:
                            UV2.append(palette.uv(F.rgb(c if c != SKIN else F.CLOTH), shade[v]))
                    tri.append(cache[key])
                T2.append(tri)
            P2, T2 = np.array(P2), np.array(T2)
            n = mb.write_piece(path, b, name, P2, Nor[src2], T2, np.array(J2), np.array(W2), UV=np.array(UV2), image=jpg, mime="image/jpeg")
            feats = [dict(name="skin", shades=[], colors=[list(x) for x in MF.SKIN_TONES], mask=f"models/{p}_skin_mask.png"),
                     dict(name="clothing", shades=[], colors=[list(x) for x in CLOTHS], mask=f"models/{p}_cloth_mask.png")]
        else:
            cols = list(dict.fromkeys(C))
            n = mb.write_piece(path, b, name, P, N, T, J, W, colours=[F.rgb(c) for c in cols], prim_of=np.array([cols.index(c) for c in C]))
            feats = [dict(name="clothing", shades=[list(F.rgb(F.CLOTH))], colors=[list(x) for x in CLOTHS])]
        print(f"  models/{name}.glb: {len(T)} triangles, {n // 1024} KB", flush=True)
        label = style.replace("_", " ").capitalize()
        defs.append(dict(id=name, name=f"{label} ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"], features=feats,
                         part=dict(slot="outfit", style=style)))
    return defs


def glove_tris(b):
    """The hands of the body's own file (past the cuffs)."""
    C = b.P[b.T].mean(1)
    z = b.tri_zone()
    return np.isin(z, [mb.ZONES.index("fore"), mb.ZONES.index("hand")]) & (b.cuff(C) > 0)


def cloak(bid, body, out):
    """The cloak (the kit's `cloak` slot): a sheet over the back from the shoulders to the calves, a band round the neck's foot; plain
    colours (the kit's cloak green). Returns its piece definition."""
    import bodies as B
    spec = B.BODIES[bid]
    _, p = spec["ids"]
    b = body.copy()
    H = b.height()
    rows = {k: v * H for k, v in rows_of(spec["female"]).items()}
    knee = b.joint("LeftLeg")[1]
    hem = knee + (b.joint("LeftFoot")[1] - knee) * .45
    cl, dark = F.rgb(F.CLOAK), tuple(int(c * .7) for c in F.rgb(F.CLOAK))
    # (it hangs over the clothes, not the skin: the torsos of the roomy outfits and the plate, without their sleeves, are what it is fitted round)
    import meshfigures as MF
    sx = abs(b.joint("LeftArm")[0]) * 1.05
    arm_y = b.joint("LeftArm")[1] - .1 * H
    around = []
    for st in ("clothes", "leather_armor", "plate_armor"):
        _, dressed, _ = dress(body, spec["female"], st, MF.head_tris, glove_tris)
        Q = np.vstack([d[0] for d in dressed])
        # (nor the forearms and hands, which hang beside the hips)
        far = np.ones(len(Q), bool)
        for side in ("Left", "Right"):
            a, c = b.joint(side + "ForeArm"), b.joint(side + "Hand") * 2 - b.joint(side + "ForeArm")
            t = np.clip(((Q - a) @ (c - a)) / ((c - a) @ (c - a)), 0, 1)
            far &= np.linalg.norm(Q - (a + t[:, None] * (c - a)), axis=1) > .06 * H
        around.append(Q[((np.abs(Q[:, 0]) < sx) | (Q[:, 1] < arm_y - .12 * H)) & far])
    around = np.vstack(around)
    # (held at the shoulders, falling free behind in a few deep folds, with the cloth's thickness at its edges)
    pieces = sheet(b, rows["trap"] + .004 * H, hem, .025, sectors=[(68, 292)], zones=("pelvis", "thigh", "waist", "shin", "chest"), colour=cl, hem=dark,
                   hem_rows=0, crotch_y=rows["crotch"], bridge_to="Spine", folds=4, fold_amp=.06, thick=.008, lift_top=.012, around=around)
    # (a short shoulder cape over it, open in front, gathered at the neck and falling in folds over the shoulders: no stiff ring)
    pieces += sheet(b, rows["trap"] + .012 * H, rows["clav"] - .045 * H, .022, sectors=[(38, 322)], zones=("chest", "upper"), colour=cl, hem=dark, crotch_y=-1, bridge_to="Spine",
                    step=.012 * H, folds=11, fold_amp=.05, thick=.006, lift_top=.01, flare=.004, around=around)
    P, T, J, W, C = merge(pieces)
    cols = list(dict.fromkeys(tuple(c) for c in C))
    name = f"{p}_cloak"
    n = mb.write_piece(f"{out}/models/{name}.glb", b, name, P, mb.vertex_normals(P, T), T, J, W, colours=cols, prim_of=np.array([cols.index(tuple(c)) for c in C]))
    print(f"  models/{name}.glb: {len(T)} triangles, {n // 1024} KB", flush=True)
    return dict(id=name, name=f"Cloak ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"], features=[], part=dict(slot="cloak", style="cloak"))
