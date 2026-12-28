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


# Where the human bodies' neck and shoulder joints are, in parts of the height (the rows of `rows_of` were measured on them).
HUMAN_JOINTS = {False: dict(neck=.8278, arm=.7929), True: dict(neck=.8243, arm=.7891)}


def joint_rows(b, female):
    """`rows_of` for body `b` with the rows round the neck and shoulders moved with its own joints: a short race's head is larger for its
    height, so its neck and shoulders sit lower than the human's shares (the cloak's collar would stand up round the chin)."""
    H = b.height()
    rows = {k: v * H for k, v in rows_of(female).items()}
    hj = HUMAN_JOINTS[female]
    dn = b.joint("neck")[1] - hj["neck"] * H
    da = b.joint("LeftArm")[1] - hj["arm"] * H
    for k in ("trap", "clav", "neck"):
        rows[k] += dn
    for k in ("armpit", "upper"):
        rows[k] += da
    return rows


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
    if style == "plate_armor":
        # (mail under the plates of their own (`plates`); sabatons of the darker metal over the feet)
        MD = F.MAIL_DARK
        t.update(torso=[("crotch", MD, .005)], arm=[(0, MD, .005)], leg=[(0, MD, .005), (1.86, F.METAL_DARK, .012)],
                 belt=None, extra=[("faulds", {})], drape=.3, boot=1.86, _plates=True)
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
          between=1.6, hips_low=.3, fit=True, shin_share=1.0, with_legs=True, fit_above=.1, worn=None, sway=None):
    """A skirt (sectors None: all round) or panels (sectors [(from, to) angles in degrees round from the front, + to the figure's left])
    as rows of points round the body's slices from y_top down to y_hem: each row the convex hull of the slice (it bridges the legs), lifted,
    smoothed, never narrower below its widest row (it hangs). Each point is weighted to the skin nearest it and, where it bridges a gap, to
    the hips. `sway` (a closed skirt: dict(prefix, parent, top, chains, bones=[])): below height `top` it hangs on sway chains instead
    (`chains` columns round, SWAY_BONES each, fastened to the bone `parent`; their bones are added to `bones`), not fitted to the sitting
    clips. Returns pieces [(P, T, J, W, colour per triangle)] (a panel is two-sided)."""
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
        if sway is not None and closed:
            # the chains: every `m // chains`-th column, joints evenly from `top` down to the hem (each column's points there)
            Pg = P.reshape(rows, m, 3)
            ys = np.linspace(sway["top"], heights[-1], SWAY_BONES + 1)
            chain_cols = np.arange(0, m, m // sway["chains"])[:sway["chains"]]
            heads = [np.c_[np.interp(-ys, -Pg[:, k, 1], Pg[:, k, 0]), ys, np.interp(-ys, -Pg[:, k, 1], Pg[:, k, 2])] for k in chain_cols]
            bones, idx = chain_bones(body, heads, sway["prefix"], sway["parent"])
            nj = len(body.jnames) + len(bones)
            Wfull = np.c_[Wfull, np.zeros((len(P), len(bones)))]
            sdown = (ys[0] - P[:, 1]) / ((ys[0] - ys[-1]) / SWAY_BONES)
            pa = np.mod(np.arctan2(P[:, 2] - c[1], P[:, 0] - c[0]), 2 * np.pi)
            rows_c = chain_rows(nj, sdown, pa / (2 * np.pi) * len(chain_cols), idx, closed=True)
            # (above the fastening as the rules have it, drawn to the bone it hangs from over the last half bone: there it is that bone)
            k_par = body.jnames.index(sway["parent"])
            ease = np.clip(-sdown / .5, 0, 1)[:, None]
            par = np.zeros_like(Wfull)
            par[:, k_par] = 1
            Wfull = np.where((sdown < 0)[:, None], ease * Wfull + (1 - ease) * par, rows_c)
            sway["bones"] += bones
            fit = False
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


def thighs_within(body, y_top):
    """The thighs below `y_top` drawn in to the rods a long skirt's cloth stays out of (`SKIRT_RODS`, as the engine reads them: thinner
    at the hip than at the knee), so the cloth lies outside them when a leg swings through it and they don't show through the front."""
    H = body.height()
    rods = colliders(body, body.P[body.in_zones("thigh", "shin")], SKIRT_RODS, pct=60, pcts=SKIRT_SHIN_PCT)
    for side, rod in zip(("Left", "Right"), rods):
        A, B_ = body.joint(side + "UpLeg"), body.joint(side + "Leg")
        ab = B_ - A
        m = body.in_zones("thigh") & (body.side == side) & (body.P[:, 1] < y_top)
        t = np.clip(((body.P[m] - A) @ ab) / (ab @ ab), 0, 1)
        axis = A + t[:, None] * ab
        out = body.P[m] - axis
        d = np.linalg.norm(out, axis=1)
        room = rod["radius"] * (.8 + .15 * t) * THIGH_WITHIN * H
        body.P[m] = axis + out * np.minimum(1, room / np.maximum(d, 1e-9))[:, None]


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


def belt_ring(body, y, half, around, colour, buckle=None):
    """A belt worn over a long skirt's top: a band `half` above and below height `y`, just outside the outermost of `around` (the dressed
    shell and the skirt) at every angle, weighted as the skin under it. It is no cloth (no sway weights), so the skirt swings under it
    and the belt stays; returns its pieces, the buckle (`buckle` colour) on its front."""
    H = body.height()
    cz = body.joint("Hips")[2]
    c = np.array([0.0, cz])
    n = 32
    ang = np.arange(n) * 2 * np.pi / n
    near = around[np.abs(around[:, 1] - y) < half + .012 * H]
    r = polar(hull2(near[:, [0, 2]]), c, ang) + .0035 * H
    for _ in range(3):
        r = np.maximum(r, (np.roll(r, 1) + 2 * r + np.roll(r, -1)) / 4)
    rows = [(y + half, -.0012 * H), (y, .0008 * H), (y - half, -.0012 * H)]
    P = np.concatenate([np.c_[c[0] + (r + g) * np.cos(ang), np.full(n, h), c[1] + (r + g) * np.sin(ang)] for h, g in rows])
    out = np.tile(np.c_[np.cos(ang), np.zeros(n), np.sin(ang)], (3, 1))
    cand = np.where(body.in_zones(*TORSO))[0]
    pieces = [slab(P, 3, n, out, .006 * H, body, cand, colour, closed=True)]
    if buckle:
        k = n // 4                                             # (the front: +z, a quarter round from +x)
        at = np.array([0.0, y, cz + r[k] + .002 * H])
        v = cand[np.argmin(np.linalg.norm(body.P[cand] - at, axis=1))]
        pieces.append(box(at, (.013, .011, .004), front_frame(np.array([0, 0, 1.0])), v, body, buckle))
    return pieces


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


THIGH_WITHIN = .75                      # a thigh under a long skirt: this much of its rod's radius (the cloth folds in that far)
SKIRT_RINGS, SKIRT_COLUMNS = 15, 32     # a long skirt's rings from the belt to the hem and columns round


# ---------------------------------------------------------------- plate
# Plate armour on a mesh body is mail (the outfit's shell, cut away where a plate hides it) under hard plates of their own: a breastplate
# and a backplate, a gorget, pauldrons, plates round the upper arms, forearms, thighs and shins, cops over the elbows and knees. Each plate
# is a smooth shell round the convex hull of what it covers (nothing of the body's relief), stands off it a little, has a bevelled rim in
# the darker metal with vertices of its own (a sharp edge in the light) and is weighted rigidly: a limb's plates to their bone, a cop half
# to each bone of its joint, a pauldron to the mean of its shoulder's weights, the cuirass's rows each to the mean of the torso's weights
# at its height (it bends a little at the waist with the body, as a cuirass's lames do, never with its muscles).
class PlateColour(str):
    """A plate's colour (the same as the kit's metal): its triangles are wound to face out, so `build_all` keeps their normals as wound
    (near a joint the body's nearest point can lie beside a plate rather than under it, and turned by that the light went dark in patches)."""


PLATE_METAL, PLATE_EDGE = PlateColour(F.METAL), PlateColour(F.METAL_DARK)
PLATE_GAP = .008     # how far a plate stands off what is under it (share of a 1.75 m body)
PLATE_RIM = .006     # a plate's thickness, seen at its rim


def plate_piece(P, rows, cols, out, J, W, H, colour=PLATE_METAL, edge_colour=PLATE_EDGE, closed=False, rims=(0, 1, 2, 3)):
    """A plate from a grid of points (rows x cols, row-major) facing `out`: its outer face and a bevelled rim along its edges (`rims`: 0 the
    first row, 1 the last, 2 and 3 the first and last columns; a closed grid has no columns' edges), the rim's vertices its own."""
    m = cols
    thick = PLATE_RIM * H / 1.75
    T = []
    for i in range(rows - 1):
        for k in range(m if closed else m - 1):
            a, b_ = i * m + k, i * m + (k + 1) % m
            T += [[a, a + m, b_], [b_, a + m, b_ + m]]
    T = np.array(T)
    n = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    if (n * out[T].mean(1)).sum() < 0:
        T = T[:, [0, 2, 1]]
    Ps, Ts, Js, Ws, Cs = [P], [T], [J], [W], [colour] * len(T)
    n0 = len(P)
    lines = []
    if 0 in rims:
        lines.append((np.arange(m), np.arange(m) + m, closed))
    if 1 in rims:
        lines.append(((rows - 1) * m + np.arange(m), (rows - 2) * m + np.arange(m), closed))
    if not closed:
        if 2 in rims:
            lines.append((np.arange(rows) * m, np.arange(rows) * m + 1, False))
        if 3 in rims:
            lines.append((np.arange(rows) * m + m - 1, np.arange(rows) * m + m - 2, False))
    for idx, nb, loop in lines:
        o = out[idx]
        eo = P[idx] - P[nb]
        eo = mb.unit(eo - o * (eo * o).sum(1, keepdims=True))
        # (the rim runs in under the plate and a little past its edge: bevelled, it faces partly away from the body)
        A = P[idx]
        B = A - o * thick + eo * thick * .5
        k = len(idx)
        segs = [(s_, s_ + 1) for s_ in range(k - 1)] + ([(k - 1, 0)] if loop else [])
        tri = np.array([t3 for s0, s1 in segs for t3 in ([s0, s1, k + s1], [s0, k + s1, k + s0])])
        Pr = np.r_[A, B]
        nn = np.cross(Pr[tri[:, 1]] - Pr[tri[:, 0]], Pr[tri[:, 2]] - Pr[tri[:, 0]])
        want = (2 * eo + o)[tri[:, 0] % k]
        flip = (nn * want).sum(1) < 0
        tri[flip] = tri[flip][:, [0, 2, 1]]
        Ps.append(Pr)
        Ts.append(tri + n0)
        Js += [J[idx], J[idx]]
        Ws += [W[idx], W[idx]]
        Cs += [edge_colour] * len(tri)
        n0 += 2 * k
    return np.vstack(Ps), np.vstack(Ts), np.vstack(Js), np.vstack(Ws), np.array(Cs, dtype=object)


def full_w(body, idx):
    """The body's vertices `idx`'s weights as full rows over its joints."""
    Wf = np.zeros((len(idx), len(body.jnames)))
    for c4 in range(4):
        np.add.at(Wf, (np.arange(len(idx)), body.J[idx, c4]), body.W[idx, c4])
    return Wf


def top4(rows):
    """Full weight rows -> (joints, weights) of their four largest, normalised."""
    rows = np.atleast_2d(rows)
    J = np.argsort(-rows, 1)[:, :4]
    W = np.take_along_axis(rows, J, 1)
    return J, W / np.maximum(W.sum(1, keepdims=True), 1e-9)


def bones_w(body, n, shares):
    """`n` points weighted rigidly to bones by name ({name: share})."""
    row = np.zeros(len(body.jnames))
    for k, v in shares.items():
        row[body.jnames.index(k)] += v
    J, W = top4(row)
    return np.repeat(J, n, 0), np.repeat(W, n, 0)


def smooth_up(R, rounds):
    """Rings' radii (rows x angles) smoothed round and along, never below what they were (nothing under them comes through)."""
    for _ in range(rounds):
        S = (np.roll(R, 1, 1) + 2 * R + np.roll(R, -1, 1)) / 4
        if len(R) > 2:
            S[1:-1] = (S[:-2] + 2 * S[1:-1] + S[2:]) / 4
        R = np.maximum(R, S)
    return R


def _ring_radii(hulls, centres, full):
    R = np.array([polar(h, c, full) if h is not None and len(h) >= 3 else np.zeros(len(full)) for h, c in zip(hulls, centres)])
    for i in range(len(R)):
        bad = R[i] <= 0
        if bad.any() and (~bad).any():
            R[i, bad] = np.median(R[i, ~bad])
    return R


def torso_plate(body, pts, y_bot, y_top, y_arm, mid, half_lo, half_hi, rows, cols, off, H, ridge=0.0, hang=.985, hang_below=None):
    """A breastplate (`mid` 0) or a backplate (180) round the torso's points `pts` from y_bot to y_top: each row the hull of the points at
    its height, the rows below `hang_below` never drawn in by more than `hang` a row (it falls from the chest), smoothed; its sides from
    `half_lo` degrees each side of `mid` below the armpits (y_arm) narrowing to `half_hi` at its top (the armholes)."""
    ys = np.linspace(y_top, y_bot, rows)
    hulls, cs = [], []
    band = max(.6 * (y_top - y_bot) / (rows - 1) / H, .012)
    for y in ys:
        for tol in (band, 2 * band, 4 * band):
            s = np.abs(pts[:, 1] - y) < tol * H
            if s.sum() >= 12:
                break
        q = pts[s][:, [0, 2]]
        hulls.append(hull2(q))
        cs.append([0.0, (q[:, 1].min() + q[:, 1].max()) / 2])
    cs = np.array(cs)
    for _ in range(3):
        cs[1:-1] = (cs[:-2] + 2 * cs[1:-1] + cs[2:]) / 4
    step = 5.0
    degs = np.arange(0, 360, step)
    RF = _ring_radii(hulls, cs, np.radians(90 - degs))
    hb = y_top if hang_below is None else hang_below
    for i in range(1, rows):
        if ys[i] < hb:
            RF[i] = np.maximum(RF[i], RF[i - 1] * hang)
    RF = smooth_up(RF, 3)
    G = np.zeros((rows, cols, 3))
    O = np.zeros((rows, cols, 3))
    for i, y in enumerate(ys):
        t = float(np.clip((y - y_arm) / max(y_top - y_arm, 1e-9), 0, 1))
        half = half_lo + (half_hi - half_lo) * t * t * (3 - 2 * t)
        d = mid + np.linspace(-half, half, cols)
        r = np.interp(d % 360, np.r_[degs, 360], np.r_[RF[i], RF[i, 0]]) + off
        if ridge:
            r += ridge * np.clip(1 - np.abs(d - mid) / 24, 0, 1) ** 1.5
        dx, dz = np.sin(np.radians(d)), np.cos(np.radians(d))
        G[i] = np.c_[cs[i, 0] + dx * r, np.full(cols, y), cs[i, 1] + dz * r]
        O[i] = np.c_[dx, np.zeros(cols), dz]
    return G.reshape(-1, 3), O.reshape(-1, 3), ys


def row_weights(body, ys, zones, H, band=.025, smooth=2):
    """Each height's weights: the mean of the body's `zones` vertices near it, smoothed over the heights."""
    sel = np.where(body.in_zones(*zones))[0]
    Wf = full_w(body, sel)
    rows = []
    for y in ys:
        for tol in (band, 2 * band, 4 * band):
            m = np.abs(body.P[sel, 1] - y) < tol * H
            if m.sum() >= 6:
                break
        rows.append(Wf[m].mean(0))
    rows = np.array(rows)
    for _ in range(smooth):
        rows[1:-1] = (rows[:-2] + 2 * rows[1:-1] + rows[2:]) / 4
    return rows


def limb_plate(pts, A, B, t0, t1, rows, cols, off, deg=None, front=(0, 0, 1.0), grow=None):
    """A plate round a limb's axis A-B from t0 to t1 along it: each row the hull of the points `pts` near it across the axis, smoothed;
    all round (`deg` None) or over the angles deg = (from, to), counted from the front toward the axis's `v` (0 front)."""
    a = B - A
    L = np.linalg.norm(a)
    au = a / L
    f = np.asarray(front, float)
    u = mb.unit(f - au * (f @ au))
    v = np.cross(au, u)
    rel = pts - A
    tp = rel @ au / L
    perp = rel - np.outer(rel @ au, au)
    X = np.c_[perp @ u, perp @ v]
    ts = np.linspace(t0, t1, rows)
    hulls = []
    band = max(.6 * (t1 - t0) / max(rows - 1, 1), .05)
    for t in ts:
        for tol in (band, 2 * band, 4 * band):
            s = np.abs(tp - t) < tol
            if s.sum() >= 8:
                break
        hulls.append(hull2(X[s]))
    step = 10.0
    degs = np.arange(0, 360, step)
    RF = _ring_radii(hulls, np.zeros((rows, 2)), np.radians(degs))
    RF = smooth_up(RF, 2)
    closed = deg is None
    d = np.linspace(0, 360, cols, endpoint=False) if closed else np.linspace(deg[0], deg[1], cols)
    G = np.zeros((rows, cols, 3))
    O = np.zeros((rows, cols, 3))
    for i, t in enumerate(ts):
        r = np.interp(d % 360, np.r_[degs, 360], np.r_[RF[i], RF[i, 0]]) + off
        if grow is not None:
            r *= grow[i]
        dirs = np.outer(np.cos(np.radians(d)), u) + np.outer(np.sin(np.radians(d)), v)
        G[i] = A + au * t * L + dirs * r[:, None]
        O[i] = dirs
    return G.reshape(-1, 3), O.reshape(-1, 3), closed


# the limbs' plates: (zone, its bone, from, to along it; the mail under it rigid from, to)
PLATE_LIMBS = (("upper", "Arm", .34, .8, .2, .86), ("fore", "ForeArm", .18, .84, .08, .92), ("thigh", "UpLeg", .15, .84, .05, .9), ("shin", "Leg", .14, .9, .04, .96))


def plate_mail_weights(b, D, P, J, W, zone_of):
    """The mail under the plates moves with them: under a limb's plate rigid with its bone (easing back to the skin's weights past the
    plate's ends), under the cuirass with its rows' weights. Without it the mail, bending with the skin near a joint, comes through a
    rigid plate. (P: rest places of the mail's vertices, zone_of: their zones' names.)"""
    H = D.H
    Wf = np.zeros((len(P), len(b.jnames)))
    for c4 in range(J.shape[1]):
        np.add.at(Wf, (np.arange(len(P)), J[:, c4]), W[:, c4])
    out = Wf.copy()
    # (which limb's bone a point is under goes by where it is, not by its zone: near a joint the skin's heaviest bone may be the other one)
    lim = {z: (bone, r0, r1) for z, bone, _, _, r0, r1 in PLATE_LIMBS}
    for (z1, z2), extra in ((("upper", "fore"), "chest"), (("thigh", "shin"), "pelvis")):
        cand = np.isin(zone_of, (z1, z2, extra))
        t1, d1 = b.along(z1, P[cand])
        t2, _ = b.along(z2, P[cand])
        sel = np.where(cand)[0]
        # (the chest's and the pelvis's vertices only along the limb and near its bone)
        ok = (zone_of[sel] != extra) | ((t1 > .1) & (d1 < .06 * H))
        sel, t1, t2 = sel[ok], t1[ok], t2[ok]
        second = t1 > 1
        for zz, mm, tt in ((z1, ~second, t1), (z2, second, t2)):
            bone, r0, r1 = lim[zz]
            idx = sel[mm]
            k = np.clip(1 - np.maximum(r0 - tt[mm], tt[mm] - r1) / .1, 0, 1)
            k = k * k * (3 - 2 * k)
            rig = np.zeros((len(idx), len(b.jnames)))
            side = np.where(P[idx, 0] >= 0, "Left", "Right")
            rig[np.arange(len(idx)), [b.jnames.index(sd + bone) for sd in side]] = 1
            out[idx] = (1 - k)[:, None] * Wf[idx] + k[:, None] * rig
    y_bot, y_arm, y_front, _ = plate_rows(D)
    m = np.isin(zone_of, TORSO) & (P[:, 1] > y_bot - .03 * H) & (P[:, 1] < y_front)
    if m.any():
        ys = np.linspace(y_front, y_bot, 9)
        R = row_weights(b, ys, ("chest", "waist"), H)
        Ry = np.array([np.interp(P[m, 1], ys[::-1], R[::-1, j]) for j in range(R.shape[1])]).T
        k = np.clip((P[m, 1] - (y_bot - .03 * H)) / (.03 * H), 0, 1) * np.clip((y_arm - P[m, 1]) / (.03 * H), 0, 1)
        out[m] = (1 - k)[:, None] * Wf[m] + k[:, None] * Ry
    return top4(out)


PLATE_CUT = dict(arm=(.3, .72), fore=(.3, .75), shin=(.3, .78))


def plate_hidden(D, b, C, zn):
    """The body's triangles (centroids C, zones zn) a plate hides in every pose: their mail is not made."""
    H = D.H
    y_bot, y_arm = plate_rows(D)[:2]
    hid = np.isin(zn, TORSO) & (C[:, 1] > y_bot + .03 * H) & (C[:, 1] < y_arm - .025 * H)
    ta, tl = D.limb_t(C, "arm"), D.limb_t(C, "leg")
    hid |= (zn == "fore") & (ta > 1 + PLATE_CUT["fore"][0]) & (ta < 1 + PLATE_CUT["fore"][1])
    hid |= (zn == "shin") & (tl > 1 + PLATE_CUT["shin"][0]) & (tl < 1 + PLATE_CUT["shin"][1])
    return hid


def plate_rows(D):
    """The cuirass's bottom, its armpits' height, its front's and back's tops."""
    H = D.H
    belt = D.rows["belt_top" if D.female else "belt"]
    return belt, D.rows["armpit"] - .008 * H, D.rows["clav"] - .006 * H, D.rows["trap"] - .004 * H


def plates(b, D, shell, zone_of, side_of, Ns):
    """The plates over the mail `shell` (points, their zones' names and sides) and over the body (its smoothed normals `Ns`) where the mail
    under a plate was not made, as if it were."""
    H = D.H
    s = H / 1.75
    shell = np.r_[shell, b.P + Ns * .012 * s]
    zone_of = np.r_[zone_of, np.array(mb.ZONES)[b.zone]]
    side_of = np.r_[side_of, b.side]
    gap = PLATE_GAP * s
    pieces = []
    y_bot, y_arm, y_front, y_back = plate_rows(D)
    torso = np.isin(zone_of, TORSO)
    tp = shell[torso]
    for mid, half_lo, half_hi, top, extra, ridge in ((0, 100, 40, y_front, .003 * s, .007 * s), (180, 96, 52, y_back, 0.0, 0.0)):
        G, O, ys = torso_plate(b, tp, y_bot, top, y_arm, mid, half_lo, half_hi, 9, 17, gap + extra, H, ridge=ridge,
                               hang_below=D.rows["apex" if D.female else "chest"])
        J, W = top4(np.repeat(row_weights(b, ys, ("chest", "waist"), H), 17, 0))
        pieces.append(plate_piece(G, 9, 17, O, J, W, H))
    # the gorget: a collar round the neck's foot, a little flared over the top of the chest and back
    nk = b.joint("neck")
    y0, y1 = D.rows["clav"] - .036 * H, D.rows["neck"] + .04 * H
    near = np.r_[shell[(np.abs(shell[:, 0]) < .075 * H) & np.isin(zone_of, TORSO) & (shell[:, 1] > y0 - .02 * H)], b.P[b.in_zones("head") & (b.P[:, 1] < y1 + .02 * H) & (b.P[:, 1] > y0)]]
    A = np.array([0, y0, nk[2]])
    Bn = np.array([0, y1, nk[2]])
    G, O, closed = limb_plate(near, A, Bn, 0, 1, 3, 16, gap, front=(0, 0, 1), grow=[1.22, 1.04, 1.0])
    O = mb.unit(O + np.array([0, .5, 0]) * np.repeat([1.0, .3, 0], 16)[:, None])
    J, W = top4(np.repeat(row_weights(b, [y0, (y0 + y1) / 2, y1], ("chest", "head"), H, band=.015, smooth=0), 16, 0))
    pieces.append(plate_piece(G, 3, 16, O, J, W, H, closed=True))
    # the limbs
    for side in ("Left", "Right"):
        sx = 1.0 if side == "Left" else -1.0
        inner = 90 * sx
        on = side_of == side

        def at(*zs):
            # (what lies round that limb: its zones' points on its side, near its bones)
            q = shell[on & np.isin(zone_of, zs) & (np.abs(shell[:, 0]) > .01 * H)]
            return q

        def j(n):
            return b.joint(side + n)
        arm, fore, hand = j("Arm"), j("ForeArm"), j("Hand")
        thigh, knee, foot = j("UpLeg"), j("Leg"), j("Foot")
        # (the pauldron: a dome over the shoulder's cap and a lame under its rim, rigid with the shoulder's mean weights)
        o = mb.unit(np.array([sx * .55, 1.0, 0.0]))
        u = mb.unit(np.cross(o, np.array([0, 0, 1.0])))
        v = np.cross(o, u)
        cap = shell[(np.linalg.norm(shell - arm, axis=1) < .14 * H) & np.isin(zone_of, ("upper", "chest"))]
        cand = np.where(b.in_zones("upper", "chest") & (np.linalg.norm(b.P - arm, axis=1) < .07 * H))[0]
        Jp, Wp = top4(full_w(b, cand).mean(0))
        for t0, t1, nr, grow, drop in ((0, 56, 5, 1.0, 0.0), (46, 70, 3, 1.03, .012)):
            th = np.radians(np.linspace(max(t0, 1e-3), t1, nr))
            ph = np.linspace(0, 2 * np.pi, 16, endpoint=False)
            Dd = np.array([np.cos(a_) * o + np.sin(a_) * (np.cos(b_) * u + np.sin(b_) * v) for a_ in th for b_ in ph])
            rel = cap - arm
            dist = np.linalg.norm(rel, axis=1)
            cosang = (rel / np.maximum(dist, 1e-9)[:, None]) @ Dd.T
            R = np.where(cosang > .93, dist[:, None], 0).max(0)
            R = (np.maximum(R, .04 * H) + gap + .002 * s) * grow
            # (a plate: smooth, its rows' radii evened out round it)
            R = R.reshape(nr, 16)
            R = np.maximum(R, R.mean(1, keepdims=True) * .92)
            for _ in range(2):
                R = (np.roll(R, 1, 1) + 2 * R + np.roll(R, -1, 1)) / 4
            P = arm - o * drop * H + Dd * R.reshape(-1)[:, None]
            pieces.append(plate_piece(P, nr, 16, Dd, np.repeat(Jp, len(P), 0), np.repeat(Wp, len(P), 0), H, closed=True, rims=(1,)))
        # (rerebrace: open on the inner side, toward the ribs)
        G, O, cl = limb_plate(at("upper"), arm, fore, .34, .8, 3, 10, gap, deg=(inner + 55, inner + 305))
        pieces.append(plate_piece(G, 3, 10, O, *bones_w(b, len(G), {side + "Arm": 1}), H))
        # (couter: over the elbow's point, half with each bone)
        e0, e1 = arm + (fore - arm) * .78, fore + (hand - fore) * .22
        G, O, cl = limb_plate(np.r_[at("upper"), at("fore")], e0, e1, 0, 1, 3, 7, gap + .004 * s, deg=(110, 250))
        pieces.append(plate_piece(G, 3, 7, O, *bones_w(b, len(G), {side + "Arm": .5, side + "ForeArm": .5}), H))
        # (vambrace)
        G, O, cl = limb_plate(at("fore"), fore, hand, .18, .84, 4, 10, gap)
        pieces.append(plate_piece(G, 4, 10, O, *bones_w(b, len(G), {side + "ForeArm": 1}), H, closed=True))
        # (cuisse: over the front and the outside of the thigh)
        G, O, cl = limb_plate(at("thigh", "pelvis"), thigh, knee, .15, .84, 5, 10, gap + .002 * s, deg=(-sx * 40 - 115, -sx * 40 + 115))
        pieces.append(plate_piece(G, 5, 10, O, *bones_w(b, len(G), {side + "UpLeg": 1}), H))
        # (poleyn: over the knee's front)
        k0, k1 = thigh + (knee - thigh) * .8, knee + (foot - knee) * .16
        G, O, cl = limb_plate(np.r_[at("thigh"), at("shin")], k0, k1, 0, 1, 3, 7, gap + .006 * s, deg=(-80, 80))
        pieces.append(plate_piece(G, 3, 7, O, *bones_w(b, len(G), {side + "UpLeg": .5, side + "Leg": .5}), H))
        # (greave)
        G, O, cl = limb_plate(at("shin", "thigh"), knee, foot, .14, .9, 5, 14, gap)
        pieces.append(plate_piece(G, 5, 14, O, *bones_w(b, len(G), {side + "Leg": 1}), H, closed=True))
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
        thighs_within(b, D.rows[table["belt"][0] if table.get("belt") else "belt"] - .02 * H)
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
    if skirt is not None:
        # (the thighs under a long skirt take its colour: where the simulated cloth folds in on a swinging leg they show as more of it, not
        # as a dark patch or a pair of trousers)
        col = np.array(col, dtype=object)
        under = np.isin(zn, ("thigh", "pelvis")) & (b.P[b.T].mean(1)[:, 1] < D.rows[table["belt"][0] if table.get("belt") else "belt"] - .012 * H)
        col[under] = skirt["colour"]

    # the triangles of the outfit: everything below the collar and above the cuffs
    keep = ~head_tris_of(b)
    # (the legs under a long skirt are whole, thighs and all: the engine's cloth lies outside them, and a hem that rides up or a sitter's
    # knee shows a leg that goes on. The engine leaves the whole thighs in; where it found them cut off it hid the hips and the legs' ends,
    # the belt with them)
    if table.get("_plates"):
        keep &= ~plate_hidden(D, b, b.P[b.T].mean(1), np.array(mb.ZONES)[b.tri_zone()])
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
    if table.get("_plates"):
        # (the mail under plates lies close: no room, no rolled edges to come through them)
        roomy[:] = 0
        roll[:] = 0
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
    Jout, Wout = np.array(Jout), np.array(Wout)
    if table.get("_plates"):
        wl = np.r_[welds, [welds[i] for i in low_copy]].astype(int)
        rep = first_of(wid, nw)[wl]
        Jout, Wout = plate_mail_weights(b, D, b.P[rep], Jout, Wout, np.array(mb.ZONES)[b.zone[rep]])
    pieces = [(Pout, Tout, Jout, Wout, np.array(Cout, dtype=object))]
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
    if table.get("_plates"):
        ws = first[welds]
        pieces += plates(b, D, Pout[:len(welds)], np.array(mb.ZONES)[b.zone[ws]], b.side[ws], Ns)
    skirt_pts = []
    for name, arg in extras:
        if name == "skirt":
            top = D.rows[table["belt"][0]] if table.get("belt") else D.rows["belt"]
            # (one closed tube of even rings and columns: SKIRT_RINGS x SKIRT_COLUMNS, so chains of sway bones can later hang on every second
            # column and ring)
            # (hanging below the hips on SKIRT_CHAINS sway chains fastened to the hips a little above their joint: a sitter's thighs carry the
            # lap, a walker's legs swing inside the tube)
            sw = dict(prefix="Skirt", parent="Hips", top=b.joint("Hips")[1] + .03 * H, chains=SKIRT_CHAINS, bones=[])
            skirt_from = len(pieces)
            pieces += sheet(b, top + .006 * H, y_hem, .02, n=SKIRT_COLUMNS, step=(top + .006 * H - y_hem) / (SKIRT_RINGS - 1 - 1e-6), colour=arg["colour"],
                            hem=arg.get("hem"), hem_rows=1, crotch_y=D.rows["crotch"], folds=SKIRT_COLUMNS // 4, fold_amp=.05, around=shell_pts, flare=.006, worn=worn,
                            sway=sw)
            skirt_pts = [pc[0] for pc in pieces[skirt_from:]]
            b.sway = dict(bones=sw["bones"], sway=dict(SKIRT_SWAY, colliders=colliders(b, b.P[b.in_zones("thigh", "shin")], SKIRT_RODS, pct=60,
                                                                                      pcts=SKIRT_SHIN_PCT)))
        elif name == "faulds":
            yk = b.joint("LeftUpLeg")[1] + (b.joint("LeftLeg")[1] - b.joint("LeftUpLeg")[1]) * .32
            if table.get("_plates"):
                # (over mail: short lames of plate round the hips, below the belt)
                yk = b.joint("LeftUpLeg")[1] + (b.joint("LeftLeg")[1] - b.joint("LeftUpLeg")[1]) * .2
                pieces += sheet(b, plate_rows(D)[0] - .008 * H, yk, .016, colour=F.METAL, hem=F.METAL_DARK, hem_rows=1, crotch_y=D.rows["crotch"], around=shell_pts,
                                worn=worn)
            else:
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
    if skirt is not None and table.get("belt"):
        # (the belt over the skirt's top: the skirt starts at the belt and stands further out than the belt painted on the body)
        belt_row, belt_colour, buckle = table["belt"]
        around = np.r_[shell_pts] if not skirt_pts else np.r_[shell_pts, np.vstack(skirt_pts)]
        pieces += belt_ring(b, D.rows[belt_row], D.belt_half() * 1.15, around, belt_colour, buckle)
    elif table.get("belt") and table["belt"][2]:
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


def dark_shade(s):
    """The place on the cloth's swatch (`meshfigures.SHADE` ramp) of CLOTH_DARK at shade `s`: as much darker as CLOTH_DARK is than CLOTH."""
    import meshfigures as MF
    k = sum(F.rgb(F.CLOTH_DARK)) / sum(F.rgb(F.CLOTH))
    lo, hi = MF.SHADE
    return float(np.clip((k * (lo + s * (hi - lo)) - lo) / (hi - lo), 0, 1))


def build_all(bid, body, out, full, palette, styles=None):
    """Every outfit of the kit for body `bid` into out/models; returns their piece definitions."""
    import bodies as B
    import meshfigures as MF
    spec = B.BODIES[bid]
    base, p = spec["ids"]
    # (a build wears its body's masks: the same picture, the same strip)
    bp = B.BODIES[spec.get("base", bid)]["ids"][1]
    female = spec["female"]
    styles = styles or [s for s in __import__("lowpoly").KIT_STYLES if female or s != "dress"]
    # the clothing mask: the CLOTH swatch of the strip
    from PIL import Image
    h, _ = MF.strip_layout()
    cm = Image.new("L", (MF.TEX, h), 0)
    k = palette.colours.index(tuple(F.rgb(F.CLOTH)))
    cm.paste(Image.new("L", (MF.STRIP, MF.STRIP), 255), (k * MF.STRIP, h - MF.STRIP))
    if bp == p:
        cm.save(f"{out}/models/{p}_cloth_mask.png", optimize=True)
    jpg = mb.image_bytes(full, "JPEG", quality=92, subsampling=0)
    defs = []
    for style in styles:
        if style in FITTED:
            # (fitted from a Meshy-made armour by meshyarmour.py: its file taken as it was fitted)
            import meshyarmour
            path = f"{out}/models/{p}_{style}.glb"
            meshyarmour.take(bid, style, path)
            print(f"  models/{p}_{style}.glb: fitted ({meshyarmour.__name__}.py), {os.path.getsize(path) // 1024} KB", flush=True)
            defs.append(meshyarmour.piece_def(bid, style))
            continue
        b, pieces, src = dress(body, female, style, MF.head_tris, glove_tris)
        P, T, J, W, C = merge(pieces)
        N = mb.vertex_normals(P, T)
        srcfull = np.r_[src, -np.ones(len(P) - len(src), int)]
        bare = np.array([c == SKIN for c in C])
        name = f"{p}_{style}"
        path = f"{out}/models/{name}.glb"
        Nor = oriented_normals(P, T, b.P)
        plate = np.array([isinstance(c, PlateColour) for c in C])
        if plate.any():
            # (plates face out as they are wound: their normals kept)
            Np = mb.unit(mb.vertex_normals(P, T[plate]))
            vs = np.unique(T[plate])
            Nor[vs] = Np[vs]
        # (bare skin takes the body's smoothed normals: the outfit's coarse skin triangles, each vertex its own, showed as flat facets)
        skin_v = np.unique(T[bare])
        skin_v = skin_v[srcfull[skin_v] >= 0]
        if len(skin_v):
            Nor[skin_v] = mb.unit(smooth_normals(b)[srcfull[skin_v]])
        if getattr(b, "sway", None):
            # (a closed skirt's cloth: every normal out from the upright line through the body, the lining's too, which the engine draws as
            # the cloth's one face; "away from the nearest skin" turned some inward where the nearest skin was across the gap, and the
            # light went dark in slivers there)
            cloth = ((J >= len(b.jnames)) & (W > .02)).any(1)
            radial = P - np.array([0.0, 0.0, b.joint("Hips")[2]])
            radial[:, 1] = 0
            Nor = np.where((cloth & ((Nor * radial).sum(1) < 0))[:, None], -Nor, Nor)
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
                        elif c == F.CLOTH_DARK:
                            # (the cloth's dark parts, hems, belts, a doublet's hose, lie darker on the cloth's own swatch, so the chosen
                            # clothing colour reaches them: on a swatch of their own they stayed the default blue under any colour)
                            UV2.append(palette.uv(F.rgb(F.CLOTH), dark_shade(shade[v])))
                        else:
                            UV2.append(palette.uv(F.rgb(c if c != SKIN else F.CLOTH), shade[v]))
                    tri.append(cache[key])
                T2.append(tri)
            P2, T2 = np.array(P2), np.array(T2)
            sway = getattr(b, "sway", None)
            n = mb.write_piece(path, b, name, P2, Nor[src2], T2, np.array(J2), np.array(W2), UV=np.array(UV2), image=jpg, mime="image/jpeg",
                               bones=sway["bones"] if sway else ())
            feats = [dict(name="skin", shades=[], colors=[list(x) for x in MF.SKIN_TONES], mask=f"models/{bp}_skin_mask.png"),
                     dict(name="clothing", shades=[], colors=[list(x) for x in CLOTHS], mask=f"models/{bp}_cloth_mask.png")]
        else:
            cols = list(dict.fromkeys(C))
            n = mb.write_piece(path, b, name, P, N, T, J, W, colours=[F.rgb(c) for c in cols], prim_of=np.array([cols.index(c) for c in C]))
            feats = [dict(name="clothing", shades=[list(F.rgb(F.CLOTH))], colors=[list(x) for x in CLOTHS])]
        print(f"  models/{name}.glb: {len(T)} triangles, {n // 1024} KB", flush=True)
        label = style.replace("_", " ").capitalize()
        d = dict(id=name, name=f"{label} ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"], features=feats,
                 part=dict(slot="outfit", style=style))
        if getattr(b, "sway", None):
            d["sway"] = b.sway["sway"]
        defs.append(d)
    return defs


def glove_tris(b):
    """The hands of the body's own file (past the cuffs)."""
    C = b.P[b.T].mean(1)
    z = b.tri_zone()
    return np.isin(z, [mb.ZONES.index("fore"), mb.ZONES.index("hand")]) & (b.cuff(C) > 0)


# ---------------------------------------------------------------- sway chains
# Cloth that swings (the engine's `ModelDef::sway`): bones named `Sway…` added to a piece's skeleton in chains hanging from a bone of the
# body, the cloth below its fastening weighted to them (between the two chains round it and the two bones round it), and the numbers and
# colliders of its swing in the piece's definition. The engine simulates the chains each frame; the clips never pose them.
SWAY_BONES = 4           # bones a chain (the engine puts its tip one bone's length past its last joint)
CLOAK_CHAINS = 5         # across the cloak's back
SKIRT_CHAINS = 8         # round a long skirt


def chain_bones(b, heads, prefix, parent):
    """Sway bones for chains `heads` (each: its joints from the fastening down, then the tip): [(name, parent's name, place)] and each
    chain's joint indices (after the body's)."""
    bones, idx = [], []
    for c, pts in enumerate(heads):
        row = []
        for j in range(len(pts) - 1):
            name = f"Sway{prefix}{c:02d}_{j}"
            bones.append((name, parent if j == 0 else f"Sway{prefix}{c:02d}_{j - 1}", np.asarray(pts[j], float)))
            row.append(len(b.jnames) + len(bones) - 1)
        idx.append(row)
    return bones, idx


def chain_rows(n_joints, s, q, idx, closed):
    """Full weight rows (`n_joints` wide) of points `s` bones down from the fastening and `q` chains across (0 the first chain, 1 the next):
    each point blended between the two chains round it and the two bones round it (a point at a joint half to each bone it joins, one
    within half a bone of the fastening or the tip to that bone alone)."""
    nc, nb = len(idx), len(idx[0])
    rows = np.zeros((len(s), n_joints))
    u = np.clip(np.asarray(s, float) - .5, 0, nb - 1)
    j0 = np.floor(u).astype(int)
    f = u - j0
    j1 = np.minimum(j0 + 1, nb - 1)
    q = np.asarray(q, float)
    if closed:
        qq = np.mod(q, nc)
        c0 = np.floor(qq).astype(int) % nc
        c1 = (c0 + 1) % nc
        g = qq - np.floor(qq)
    else:
        qq = np.clip(q, 0, nc - 1)
        c0 = np.minimum(np.floor(qq).astype(int), nc - 1)
        c1 = np.minimum(c0 + 1, nc - 1)
        g = qq - c0
    I = np.array(idx)
    r = np.arange(len(s))
    for jj, wj in ((j0, 1 - f), (j1, f)):
        for cc, wc in ((c0, 1 - g), (c1, g)):
            np.add.at(rows, (r, I[cc, jj]), wj * wc)
    return rows


def colliders(b, pts, rods, pct=85, back=(), pcts=None):
    """The body's rods (bone, to) a chain may not go through, each as thick round its bone's line as the `pct` percentile of the distances
    of the points of `pts` (what is worn there) that lie nearest to it (`pcts`: another percentile for some rods, by their bone); for the
    rods in `back` only the points behind the line near the figure's middle (the torso's depth, not its width). In parts of the height,
    as the engine's `SwayCollider` reads them."""
    H = b.height()
    A = np.array([b.joint(a) for a, _ in rods])
    B_ = np.array([b.joint(t) for _, t in rods])
    d = np.zeros((len(pts), len(rods)))
    for k in range(len(rods)):
        ab = B_[k] - A[k]
        t = np.clip(((pts - A[k]) @ ab) / (ab @ ab), 0, 1)
        d[:, k] = np.linalg.norm(pts - (A[k] + t[:, None] * ab), axis=1)
    near = np.argmin(d, 1)
    out = []
    for k, (a, t) in enumerate(rods):
        sel = near == k
        if (a, t) in back:
            sel &= (np.abs(pts[:, 0]) < .05 * H) & (pts[:, 2] < A[k][2])
        r = np.percentile(d[sel, k], (pcts or {}).get(a, pct)) if sel.sum() > 8 else .04 * H
        out.append(dict(bone=a, to=t, radius=round(float(r / H), 4)))
    return out


# The cloak lies on the shoulders and hangs from them: CLOAK_YOKE rows from the neckline over the shoulders' slope down to the armpits
# (closed at the throat by a clasp, opening below it), then CLOAK_RINGS rings straight down to the hem that bend with the sway chains
# (CLOAK_CHAINS across, SWAY_BONES each, a joint every CLOAK_RINGS / SWAY_BONES rings) hanging from the upper spine.
CLOAK_YOKE = 7
CLOAK_RINGS = 8
CLOAK_COLS = 29
CLOAK_RODS = [("Hips", "neck"), ("LeftArm", "LeftForeArm"), ("RightArm", "RightForeArm"), ("LeftForeArm", "LeftHand"), ("RightForeArm", "RightHand"),
              ("LeftUpLeg", "LeftLeg"), ("RightUpLeg", "RightLeg"), ("LeftLeg", "LeftFoot"), ("RightLeg", "RightFoot")]
SKIRT_RODS = [("LeftUpLeg", "LeftLeg"), ("RightUpLeg", "RightLeg"), ("LeftLeg", "LeftFoot"), ("RightLeg", "RightFoot")]
# (the shins' rods as thick as nearly all of the shin: the calf stands out behind the shin's line, more on the strong and heavy builds,
# and a hem held by a thinner rod settled into it, the trousers showing through at the back; the thighs' stay thinner, the lap lies on them)
SKIRT_SHIN_PCT = {"LeftLeg": 92, "RightLeg": 92}
# How each swings (the engine's `Sway`): a cloak light and loose behind, a skirt stiffer, closed round (a limp one fell off a sleeper's
# legs and hung over the bed's side: gravity pulls it to the floor wherever the body lies)
CLOAK_SWAY = dict(stiffness=.06, damping=.9, gravity=1.0, radius=.012, across=.6)
SKIRT_SWAY = dict(stiffness=.4, damping=.9, gravity=1.0, radius=.01, across=.8, closed=True)


def hang_weights(b, P, hem_y=None):
    """Weights of what hangs from the shoulders: the shoulder band on the shoulders and the upper spine, everything below on the upper
    spine only (the lowest third a little on the hips): no arm, leg or lower spine, so it neither wraps the waist nor follows the legs."""
    H = b.height()
    y_band = b.joint("LeftArm")[1] - .03 * H
    sx = abs(b.joint("LeftArm")[0])
    rows = np.zeros((len(P), len(b.jnames)))
    sp, lsh, rsh, hips = (b.jnames.index(n) for n in ("Spine", "LeftShoulder", "RightShoulder", "Hips"))
    band = np.clip((P[:, 1] - y_band) / (.03 * H), 0, 1)
    side = np.clip(np.abs(P[:, 0]) / sx, 0, 1) * .5 * band
    rows[:, sp] = 1 - side
    rows[np.arange(len(P)), np.where(P[:, 0] >= 0, lsh, rsh)] += side
    if hem_y is not None:
        top = y_band
        low = np.clip(((top - (top - hem_y) * 2 / 3) - P[:, 1]) / ((top - hem_y) / 3), 0, 1) * .2
        rows[:, sp] -= low * rows[:, sp]
        rows[:, hips] += low
    return top4(rows)


# The yoke's share of the upper arm (`hanging_cloak`): from ARM_FROM to ARM_FULL of the shoulder joint's distance from the middle, and
# from ARM_ROWS of the way down the yoke to the armpits' row.
ARM_FOLLOW = .7
ARM_FROM, ARM_FULL = .55, 1.05
ARM_ROWS = .2
CLOAK_FRONT = 80        # the front edges' place at the armpits (degrees from the front, round the side)
CLOAK_TUCK = 30         # and how much further back they go within the upper arm's length below them
CLOAK_CLASP = 2.5       # the two front edges at the clasp (degrees either side of the front)


def cloak_edge(t):
    """The cloak's side edges (degrees from the front, round the side) at `t` (0 the armpits' ring, 1 the hem): beside the shoulders at
    the armpits, then tucked behind the arms within the upper arm's length (`CLOAK_TUCK`), so a hanging arm or a hand swinging back passes
    in front of the edge instead of through it."""
    return CLOAK_FRONT + CLOAK_TUCK * np.clip(np.asarray(t, float) * 3, 0, 1)


def yoke_edge(s):
    """The front edges over the shoulders at `s` (0 the neckline, 1 the armpits): together at the clasp, then apart over the chest to beside
    the shoulders' fronts."""
    s = np.asarray(s, float)
    return CLOAK_CLASP + (CLOAK_FRONT - CLOAK_CLASP) * np.clip(s, 0, 1) ** .75


def yoke_drape(X, D, zn, step):
    """The yoke's grid (rows from the neckline down, laid at the degrees `D` round the neck's axis) draped: each point back at its laid
    degree (what is worn pushed some round the neck, a twist), down each column every row at least as far out from the axis as the one
    above it and (behind the neck) at least `step` lower, the neckline behind it raised where a row under it stands higher
    (over a collar, the trapezius) and eased along: so the cloth falls from the neckline over the shoulders without a fold pinched back
    under it (at the nape, where what is worn pushed a row out and up and the next was smoothed back in)."""
    X = X.copy()
    off = np.abs((D - 180 + 180) % 360 - 180)      # (degrees from the back)
    back = np.clip((np.cos(np.radians(off[0])) - np.cos(np.radians(80))) / (np.cos(np.radians(35)) - np.cos(np.radians(80))), 0, 1)
    # (the heights behind the neck only: over the shoulders the cloth keeps clear of the collar under it)
    fall = np.repeat(back[None], len(X), 0)
    top = (X[1:, :, 1] + step * np.arange(1, len(X))[:, None]).max(0)
    raise_ = np.maximum(top - X[0, :, 1], 0) * back
    for _ in range(3):
        raise_[1:-1] = (raise_[:-2] + 2 * raise_[1:-1] + raise_[2:]) / 4
    X[0, :, 1] += raise_
    # (and a smooth line, no teeth along it)
    for _ in range(2):
        X[0, 1:-1, 1] = X[0, 1:-1, 1] + ((X[0, :-2, 1] + 2 * X[0, 1:-1, 1] + X[0, 2:, 1]) / 4 - X[0, 1:-1, 1]) * back[1:-1]
    r = np.hypot(X[..., 0], X[..., 2] - zn)
    for i in range(1, len(X)):
        r[i] = np.maximum(r[i], r[i - 1])
        X[i, :, 1] = X[i, :, 1] + (np.minimum(X[i, :, 1], X[i - 1, :, 1] - step) - X[i, :, 1]) * fall[i]
    X[1:, :, 0] = np.sin(np.radians(D[1:])) * r[1:]
    X[1:, :, 2] = zn + np.cos(np.radians(D[1:])) * r[1:]
    return X


def hanging_cloak(b, rows, pts, colour, hem_colour, collar=None, cloth=None, plate=None):
    """The cloak: a sheet with thickness that lies on the shoulders and falls from them. Its top is the neckline (at the nape behind, at the
    collarbones in front), where the two front edges meet under a clasp; CLOAK_YOKE rows go down over the shoulders' slope (each point
    clear of what is worn there, never closer in than the row above it, so it drapes from the widest point instead of clinging), the
    front edges parting over the chest to beside the shoulders; below the armpits CLOAK_RINGS rings fall straight to the hem (`b.cloak_hem`
    of the height above the ground: the body's `cloak` in `bodies.py`), clear of everything under the shoulders at any height (`pts`: the
    dressed outfits), the sides tucked behind the arms (`cloak_edge`), a little wider toward the hem, with a few vertical folds deepening
    toward it; the neckline above the collars of `collar` (the clothes' and the leather's: a gorget may stand above it). Returns the
    sheet, its neckline and where the clasp is (its place and the way out of the chest there)."""
    H = b.height()
    cz = b.joint("Hips")[2]
    c = np.array([0.0, cz])
    y_back = rows["trap"] + .006 * H
    y_front = rows["clav"] - .004 * H
    y_sh = rows["armpit"]
    hem = getattr(b, "cloak_hem", .05) * H
    cols = CLOAK_COLS
    lift = .013 * H
    zn = b.joint("neck")[2]   # (round the neck's axis, which stands in front of the hips')
    # the yoke: laid on at the neckline and falling over the shoulders to the armpits' ring as a quarter ellipse in each radial plane
    # (out from the neck first, then down), then pushed out of what is worn there and smoothed, a few times over (a shrink-wrap)
    pd = np.degrees(np.arctan2(pts[:, 0], pts[:, 2] - zn)) % 360
    pr = np.hypot(pts[:, 0], pts[:, 2] - zn)
    pdeg = np.arange(0, 360.1, 2.5)
    # (the neckline's height round the neck: at the nape and the collarbones, above the collars under it, eased round)
    y0s = []
    nk = b.P[b.in_zones("head")]
    nk = nk[np.abs(nk[:, 1] - y_back) < .015 * H]
    r_nk = float(np.median(np.hypot(nk[:, 0], nk[:, 2] - zn))) if len(nk) else .04 * H
    for dg in pdeg:
        front = np.cos(np.radians(dg) / 2) ** 2
        y0 = y_back + (y_front - y_back) * front
        if collar is not None:
            # (above the collar of what is worn under it near the neck, which rises at the nape and the sides)
            cd = np.degrees(np.arctan2(collar[:, 0], collar[:, 2] - zn)) % 360
            cw = (np.abs((cd - dg + 180) % 360 - 180) < 6) & (collar[:, 1] > y_sh) & (collar[:, 1] < y0 + .06 * H)
            # (the collar round the neck, not a shoulder piece further out)
            cw &= np.hypot(collar[:, 0], collar[:, 2] - zn) < r_nk + .03 * H
            if cw.any():
                y0 = max(y0, collar[cw, 1].max() + .003 * H)
        y0s.append(y0)
    y0s = np.array(y0s)
    raw = y0s.copy()
    for _ in range(4):
        y0s = np.maximum(raw, (np.roll(y0s, 1) + 2 * y0s + np.roll(y0s, -1)) / 4)
    if os.environ.get("KIT_DEBUG"):
        print("  r_nk", round(r_nk / H, 4), "y0", [(int(d), round(float(y) / H, 3)) for d, y in zip(pdeg[::12], y0s[::12])])
    # (the neckline round the widest of what is worn at its height near the neck: a collar, a gorget)
    Qa = pts if cloth is None else cloth
    qd = np.degrees(np.arctan2(Qa[:, 0], Qa[:, 2] - zn)) % 360
    qr = np.hypot(Qa[:, 0], Qa[:, 2] - zn)
    r_neck = []
    for dg, y0 in zip(pdeg, y0s):
        w = (np.abs((qd - dg + 180) % 360 - 180) < 8) & (np.abs(Qa[:, 1] - y0) < .01 * H) & (qr < r_nk + .045 * H)
        r_neck.append(max(qr[w].max() if w.any() else r_nk, r_nk))
    r_neck = np.array(r_neck)
    for _ in range(3):
        r_neck = np.maximum(r_neck, (np.roll(r_neck, 1) + 2 * r_neck + np.roll(r_neck, -1)) / 4)
    # (the armpits' ring: round the torso and the upper arms there, eased round)
    sel = np.abs(pts[:, 1] - y_sh) < .02 * H
    r_arm = polar(hull2(pts[sel][:, [0, 2]]), np.array([0.0, zn]), np.radians(90 - pdeg)) + lift
    for _ in range(4):
        r_arm = (np.roll(r_arm, 1) + 2 * r_arm + np.roll(r_arm, -1)) / 4
    ss = np.linspace(0, 1, CLOAK_YOKE)
    D = np.array([np.linspace(float(yoke_edge(s_)), 360 - float(yoke_edge(s_)), cols) for s_ in ss])
    X = np.zeros((CLOAK_YOKE, cols, 3))
    for i, s_ in enumerate(ss):
        dg = D[i]
        y0 = np.interp(dg, pdeg, y0s)
        r0 = np.interp(dg, pdeg, r_neck) + lift * .6
        r1 = np.interp(dg, pdeg, r_arm)
        a_ = s_ * np.pi / 2
        r = r0 + (r1 - r0) * np.sin(a_)
        y = y0 - (y0 - y_sh) * (1 - np.cos(a_))
        X[i] = np.c_[np.sin(np.radians(dg)) * r, y, zn + np.cos(np.radians(dg)) * r]
    # (what is worn there: the cloth of the outfits and the body under it, not the bare neck and head; above the neckline only what stands
    # further out than a gorget: shoulder guards the cloth lies over)
    if plate is not None:
        # (the plate's gorget round the neck stays under the neckline or shows above it; its pauldrons and breastplate are lain over)
        pr_ = np.hypot(plate[:, 0], plate[:, 2] - zn)
        Qa = np.r_[Qa, plate[(pr_ > r_nk + .05 * H) | (plate[:, 1] < y_sh + .03 * H)]]
        qd = np.degrees(np.arctan2(Qa[:, 0], Qa[:, 2] - zn)) % 360
        qr = np.hypot(Qa[:, 0], Qa[:, 2] - zn)
    y_top = np.interp(qd, pdeg, y0s)
    keep = (Qa[:, 1] > y_sh - .03 * H) & ((Qa[:, 1] < y_top + .002 * H) | (qr > r_nk + .05 * H))
    Qp = Qa[keep]
    for it in range(30):
        # normals of the grid (out of the body: away from the axis and up)
        du = np.gradient(X, axis=0)
        dv = np.gradient(X, axis=1)
        Nn = np.cross(dv, du)
        Nn /= np.maximum(np.linalg.norm(Nn, axis=2, keepdims=True), 1e-12)
        radial = X - np.array([0, 0, zn])
        radial[..., 1] = 0
        flip = (Nn * radial).sum() < 0
        if flip:
            Nn *= -1
        V = X.reshape(-1, 3)
        Nf = Nn.reshape(-1, 3)
        push = np.zeros(len(V))
        for c0 in range(0, len(V), 64):
            d = Qp[None] - V[c0:c0 + 64, None]
            along = (d * Nf[c0:c0 + 64, None]).sum(2)
            side = np.linalg.norm(d - along[..., None] * Nf[c0:c0 + 64, None], axis=2)
            need = np.where((side < .025 * H) & (along > -.06 * H) & (along < .05 * H), along + lift, -1)
            push[c0:c0 + 64] = np.clip(need.max(1), 0, .008 * H)
        push[:cols] = 0
        if os.environ.get("KIT_DEBUG") and it in (0, 20):
            for vi in np.argsort(-push)[:4]:
                d = Qp - V[vi]
                al = d @ Nf[vi]
                sd = np.linalg.norm(d - al[:, None] * Nf[vi], axis=1)
                m = (sd < .025 * H) & (al > -.06 * H) & (al < .05 * H)
                j = np.argmax(np.where(m, al, -9))
                print("   v", vi, divmod(vi, cols), np.round(V[vi] / H, 3), "n", np.round(Nf[vi], 2), "p", np.round(Qp[j] / H, 3), "along", round(al[j] / H, 4))
        if os.environ.get("KIT_DEBUG"):
            print("  yoke push", it, round(float(push.max() / H), 4), int((push > 0).sum()))
        # (the neckline stays where it was laid)
        push[:cols] = 0
        V = V + Nf * push[:, None]
        X = V.reshape(X.shape)
        if it < 26:
            # (smoothed along the rows and down the columns; the neckline and the armpits' row keep their heights)
            Xs = X.copy()
            Xs[:, 1:-1] = (X[:, :-2] + 2 * X[:, 1:-1] + X[:, 2:]) / 4
            Xs[1:-1] = (Xs[:-2] + 2 * Xs[1:-1] + Xs[2:]) / 4
            Xs[0] = X[0]
            Xs[-1, :, 1] = y_sh
            X = Xs
        X = yoke_drape(X, D, zn, .002 * H)
    X[-1, :, 1] = y_sh
    du, dv = np.gradient(X, axis=0), np.gradient(X, axis=1)
    Nyoke = np.cross(dv, du)
    Nyoke /= np.maximum(np.linalg.norm(Nyoke, axis=2, keepdims=True), 1e-12)
    radial = X - np.array([0, 0, zn])
    radial[..., 1] = 0
    if (Nyoke * radial).sum() < 0:
        Nyoke *= -1
    Y = [X[i, :, 1] for i in range(CLOAK_YOKE)]
    R = [np.hypot(X[i, :, 0], X[i, :, 2] - cz) for i in range(CLOAK_YOKE)]
    D = [np.degrees(np.arctan2(X[i, :, 0], X[i, :, 2] - cz)) % 360 for i in range(CLOAK_YOKE)]
    # (the degrees of a row run on from the front edge round to the other: no jump at 360)
    D = [np.unwrap(np.radians(d)) * 180 / np.pi for d in D]
    D = [d + 360 * np.round((ss_e - d[0]) / 360) for d, ss_e in zip(D, [float(yoke_edge(s_)) for s_ in ss])]
    prev = (D[-1], R[-1])
    # below the armpits: from the yoke's last row straight down
    q_clear = pts[(pts[:, 1] < y_sh) & (np.abs(pts[:, 0]) < abs(b.joint("LeftArm")[0]))][:, [0, 2]]
    h_clear = hull2(q_clear)
    hang = np.linspace(y_sh, hem, CLOAK_RINGS + 1)[1:]
    for k, y in enumerate(hang):
        t = (k + 1) / CLOAK_RINGS
        dg = np.linspace(*(lambda e: (e, 360 - e))(float(cloak_edge(t))), cols)
        ease = min(1.0, t * 2.5)
        band = np.interp(dg, prev[0], prev[1])
        clear = polar(h_clear, c, np.radians(90 - dg)) + .03 * H
        r = band + (np.maximum(clear, band) - band) * ease
        # (a little wider toward the hem, most behind; a few vertical folds, deeper toward the hem, only outward from the clearance:
        # folds dipping in reached what is worn under it, a tabard's back panel came through between them)
        back = np.clip(np.cos(np.radians(dg - 180)), 0, 1)
        r = r * (1 + .02 * t + .05 * t * back) + .01 * H * t ** .7 * (1 + np.sin(2 * np.pi * 5 * (dg - dg[0]) / (dg[-1] - dg[0])))
        D.append(dg)
        Y.append(np.full(cols, y))
        R.append(r)
    D, Y, R = np.array(D), np.array(Y), np.array(R)
    nr = len(D)
    G = np.zeros((nr, cols, 3))
    out = np.zeros_like(G)
    for i in range(nr):
        dx, dz = np.sin(np.radians(D[i])), np.cos(np.radians(D[i]))
        G[i] = np.c_[dx * R[i], Y[i], cz + dz * R[i]]
        out[i] = np.c_[dx, np.zeros(cols), dz] if i >= CLOAK_YOKE else Nyoke[i]
    # (over the shoulders the cloth faces up as much as out: its thickness along the surface's own normal)
    P = G.reshape(-1, 3)
    O = out.reshape(-1, 3)
    P2, T2, _, _, C2 = slab(P, nr, cols, O, .008 * H / 1.75, b, np.arange(len(b.P)), colour)
    hem_tris = (P2[T2].mean(1)[:, 1] < hang[-1] + (hang[-2] - hang[-1]) * .3)
    C2 = np.array([hem_colour if h else colour for h in hem_tris])
    # The sway chains: CLOAK_CHAINS columns from side to side, a joint every CLOAK_RINGS / SWAY_BONES rings from the armpits' row (where
    # the cloth leaves the shoulders) down; the tip is the hem.
    chain_cols = np.round(np.linspace(0, cols - 1, CLOAK_CHAINS)).astype(int)
    top = CLOAK_YOKE - 1
    at = top + np.arange(SWAY_BONES + 1) * CLOAK_RINGS / SWAY_BONES
    heads = []
    for k in chain_cols:
        heads.append(np.array([G[int(np.floor(a)), k] + (G[min(int(np.floor(a)) + 1, nr - 1), k] - G[int(np.floor(a)), k]) * (a - np.floor(a)) for a in at]))
    bones, idx = chain_bones(b, heads, "Cloak", "Spine")
    band_rows = np.zeros((len(P2), len(b.jnames) + len(bones)))
    J0, W0 = hang_weights(b, P2)
    for c4 in range(4):
        np.add.at(band_rows, (np.arange(len(P2)), J0[:, c4]), W0[:, c4])
    # (the yoke lies on the shoulders and moves with them as the clothes under it do: the torso's weights nearest each point (not the
    # arms': a sitter's arms reach forward and would drag it into a ruff), eased into the hanging weights toward the armpits' row, where
    # the chains take over)
    nyoke = CLOAK_YOKE * cols
    Js, Ws = skin_w(b, P[:nyoke], np.where(b.in_zones("chest"))[0])
    own = np.zeros((nyoke, band_rows.shape[1]))
    for c4 in range(4):
        np.add.at(own, (np.arange(nyoke), Js[:, c4]), Ws[:, c4])
    # (the cap over each upper arm goes with the arm, more the further out and down it lies: held by the chest alone it stood still
    # while the arm swung back or rose, and the sleeve came through it)
    shoulder = abs(b.joint("LeftArm")[0])
    outward = np.clip((np.abs(P[:nyoke, 0]) - ARM_FROM * shoulder) / ((ARM_FULL - ARM_FROM) * shoulder), 0, 1)
    down = np.clip((np.repeat(ss, cols) - ARM_ROWS) / (1 - ARM_ROWS), 0, 1)
    follow = ARM_FOLLOW * outward * outward * (3 - 2 * outward) * (down * down * (3 - 2 * down))
    for side, sx in (("Left", 1), ("Right", -1)):
        m = P[:nyoke, 0] * sx > 0
        own[:nyoke][m] *= (1 - follow[m])[:, None]
        own[m, b.jnames.index(side + "Arm")] += follow[m]
    ease = np.repeat(np.clip((1 - ss) / .4, 0, 1), cols)[:, None]
    ease = np.maximum(ease, np.clip(follow / max(ARM_FOLLOW, 1e-9), 0, 1)[:, None])
    for off in (0, len(P)):
        band_rows[off:off + nyoke] = ease * own + (1 - ease) * band_rows[off:off + nyoke]
    seg = (y_sh - hem) / SWAY_BONES
    sdown = (y_sh - P2[:, 1]) / seg
    deg = np.degrees(np.arctan2(P2[:, 0], P2[:, 2] - cz)) % 360
    edge = cloak_edge(np.clip(sdown / SWAY_BONES, 0, 1))
    across = (deg - edge) / ((360 - 2 * edge) / (CLOAK_CHAINS - 1))
    rows_c = chain_rows(len(b.jnames) + len(bones), sdown, across, idx, closed=False)
    J, W = top4(np.where((sdown < 0)[:, None], band_rows, rows_c))
    _CLOAK_BONES[id(b)] = bones
    # the neckline's rolled edge, and where the clasp goes (between the two front ends of the neckline)
    ends = (G[0, 0] + G[0, -1]) / 2
    clasp = (ends + np.array([0, 0, .003 * H]), np.array([0, -.25, 1.0]) / np.hypot(.25, 1))
    _YOKE[id(b)] = (G[:CLOAK_YOKE].copy(), Nyoke.copy(), J[:nyoke].reshape(CLOAK_YOKE, cols, 4), W[:nyoke].reshape(CLOAK_YOKE, cols, 4))
    return (P2, T2, J, W, C2), G[0], clasp


def rolled_edge(b, line, radius, colour, n=6):
    """A thin roll of cloth along `line` (points), weighted as the cloak's top is."""
    import headpieces as HP
    P, T, _, _, C = HP.tube(np.asarray(line), radius, b, colour, n=n, cap=False)
    J, W = hang_weights(b, P)
    return P, T, J, W, C


def clasp_piece(b, at, out, H, colour, rim):
    """The clasp: a round brooch on the throat, its face turned out of the chest, a raised boss in its middle."""
    o = np.asarray(out, float) / np.linalg.norm(out)
    x = np.cross([0, 1.0, 0], o)
    x /= np.linalg.norm(x)
    y = np.cross(o, x)
    prof = [(0, -.002), (.011, -.002), (.013, .0), (.011, .0028), (.0065, .0033), (.004, .0065), (0, .007)]
    n = 16
    P = []
    for r, h in prof:
        for k in range(n):
            a = 2 * np.pi * k / n
            P.append(at + (r * np.cos(a) * x + r * np.sin(a) * y + h * o) * H)
    P = np.array(P)
    T, cols = [], []
    for i in range(len(prof) - 1):
        for k in range(n):
            a_, c_ = i * n + k, i * n + (k + 1) % n
            T += [[a_, c_, a_ + n], [c_, c_ + n, a_ + n]]
            cols += [rim if i in (1, 2) else colour] * 2
    T = np.array(T)
    N = mb.vertex_normals(P, T)
    if ((P - at) * N).sum() < 0:
        T = T[:, [0, 2, 1]]
    J, W = hang_weights(b, P)
    return P, T, J, W, np.array(cols, dtype=object)


# The outfit styles a mesh body wears as fitted from a Meshy-made armour (`meshyarmour.py`: wrapped onto every body, its file taken from
# there), not dressed by `dress` (whose plates the kit's own bodies' plate is still made like).
FITTED = ("plate_armor",)
_CLOAK = {}
_CLOAK_BONES = {}
_YOKE = {}       # the cloak's yoke on each body (its grid, normals and weights): a hood's cowl lies on it
_DRESSED = {}


def dressed_points(body, female, style, cloth=False):
    """The points of outfit `style` dressed on `body` (cached: the cloak and long hair are fitted round them); `cloth`: only the cloth's
    (not the skin the outfit leaves bare). A fitted style's (`FITTED`): its file's points, all of them steel."""
    key = (id(body), female, style, cloth)
    if key not in _DRESSED and style in FITTED:
        import meshyarmour
        _DRESSED[key] = meshyarmour.fitted_points(body.bid, style)
    if key not in _DRESSED:
        import meshfigures as MF
        _, dressed, _ = dress(body, female, style, MF.head_tris, glove_tris)
        _DRESSED[(id(body), female, style, False)] = np.vstack([d[0] for d in dressed])
        cl = []
        for P_, T_, _, _, C_ in dressed:
            keep = np.array([c != SKIN for c in C_], bool)
            cl.append(P_[np.unique(T_[keep])] if keep.any() else P_[:0])
        _DRESSED[(id(body), female, style, True)] = np.vstack(cl)
    return _DRESSED[key]


# The outfits whose backs long hair lies over (the widest back of all at each height: the plate's backplate and gorget, the leather's and
# the mail's collars): hair is built once for every outfit, so it clears the thickest.
HAIR_CLEARS = ("plate_armor", "leather_armor", "chain_mail", "robe")


def widest_back(body, female):
    """The points of the outfits long hair is fitted over (`HAIR_CLEARS`): the back between the shoulder blades, where hair lies (not the
    pauldrons beside it, which would spread the hair into a cape and come through it when the arms move)."""
    Q = np.vstack([dressed_points(body, female, st) for st in HAIR_CLEARS])
    H = body.height()
    return Q[(Q[:, 2] < body.joint("Hips")[2] - .02 * H) & (np.abs(Q[:, 0]) < .065 * H)]


def cloak_pieces(body, female):
    """The cloak's pieces on `body` (cached), and the points of what it is fitted round with its own; its yoke (the grid over the
    shoulders and its normals) is in `_YOKE`: a hood's cowl grows out of it."""
    key = (id(body), female)
    if key in _CLOAK:
        return _CLOAK[key]
    b = body.copy()
    H = b.height()
    rows = joint_rows(b, female)
    knee = b.joint("LeftLeg")[1]
    hem = knee + (b.joint("LeftFoot")[1] - knee) * .45
    cl, dark = F.rgb(F.CLOAK), tuple(int(c * .7) for c in F.rgb(F.CLOAK))
    # (it hangs over the clothes, not the skin: the torsos of the roomy outfits, the tabard and the plate, without their sleeves, are what it
    # is fitted round)
    import meshfigures as MF
    sx = abs(b.joint("LeftArm")[0]) * 1.05
    arm_y = b.joint("LeftArm")[1] - .1 * H
    around, cape_around, dressed_all = [], [], []
    # (the tabard too: its panel hangs off the back, and came through the cloak behind a half-orc)
    for st in ("clothes", "leather_armor", "plate_armor", "tabard"):
        Q = dressed_points(body, female, st)
        if st in ("plate_armor", "tabard"):
            dressed_all.append(Q)
        # (nor the forearms and hands, which hang beside the hips)
        far = np.ones(len(Q), bool)
        for side in ("Left", "Right"):
            a, c = b.joint(side + "ForeArm"), b.joint(side + "Hand") * 2 - b.joint(side + "ForeArm")
            t = np.clip(((Q - a) @ (c - a)) / ((c - a) @ (c - a)), 0, 1)
            far &= np.linalg.norm(Q - (a + t[:, None] * (c - a)), axis=1) > .06 * H
        around.append(Q[((np.abs(Q[:, 0]) < sx) | (Q[:, 1] < arm_y - .12 * H)) & far])
        # (the shoulder cape clears the shoulders whole: a pauldron's top included)
        cape_around.append(Q[(Q[:, 1] > arm_y) & far])
    around = np.vstack(around)
    cape_around = np.vstack([around] + cape_around)
    # (fastened at the shoulders and falling free from there, straight down to just above the ground: not fitted to the body below the
    # shoulders anywhere; clear of the widest outfit (the plate with its pauldrons) and of the seat, a little wider toward the hem)
    collar = np.vstack([dressed_points(body, female, st, cloth=True) for st in ("clothes", "leather_armor")])
    # (the tabard's band over the shoulders too: the yoke lies on it, it came through the cloak's back behind a broad half-orc)
    cloth = np.vstack([dressed_points(body, female, st, cloth=True) for st in ("clothes", "leather_armor", "tabard")] + [b.P[b.in_zones("chest", "upper")]])
    sheet_, neckline, (at, out) = hanging_cloak(b, rows, np.r_[around, cape_around], cl, dark, collar=collar, cloth=cloth,
                                                plate=dressed_points(body, female, "plate_armor", cloth=True))
    pieces = [sheet_]
    # (its chains' bones; the colliders as thick as the widest outfit, the plate or the tabard's panels, round each rod)
    _CLOAK_BONES[key] = (_CLOAK_BONES.pop(id(b)), colliders(b, np.vstack([Q for Q in dressed_all]), CLOAK_RODS, pct=70, back=[("Hips", "neck")]))
    _YOKE[key] = _YOKE.pop(id(b))
    # (a thin rolled edge along the neckline, and the clasp that closes it at the throat)
    pieces.append(rolled_edge(b, neckline, .0035 * H, dark))
    pieces.append(clasp_piece(b, at, out, H, F.rgb(F.TRIM), F.rgb(F.LEATHER_DARK)))
    over = np.r_[cape_around, sheet_[0]]
    _CLOAK[key] = (pieces, over)
    return _CLOAK[key]


def cloak(bid, body, out):
    """The cloak (the kit's `cloak` slot): cloth lying on the shoulders, closed at the throat by a brooch, open below it and falling
    straight to just above the ground (`hanging_cloak`); plain colours (the kit's cloak green), its colour the feature `cloak` (the hood's
    too). Returns its piece definition."""
    import bodies as B
    spec = B.BODIES[bid]
    _, p = spec["ids"]
    b = body.copy()
    pieces, _ = cloak_pieces(body, spec["female"])
    bones, rods = _CLOAK_BONES[(id(body), spec["female"])]
    P, T, J, W, C = merge(pieces)
    cols = list(dict.fromkeys(tuple(c) for c in C))
    name = f"{p}_cloak"
    n = mb.write_piece(f"{out}/models/{name}.glb", b, name, P, mb.vertex_normals(P, T), T, J, W, colours=cols, prim_of=np.array([cols.index(tuple(c)) for c in C]),
                       bones=bones)
    print(f"  models/{name}.glb: {len(T)} triangles, {n // 1024} KB, {len(bones)} sway bones", flush=True)
    return dict(id=name, name=f"Cloak ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"], features=[cloak_feature()],
                part=dict(slot="cloak", style="cloak"), sway=dict(CLOAK_SWAY, colliders=rods))


def cloak_feature():
    """The cloak's colour (the cloak's and the hood's): its own, so a hood is not the robe's colour under it."""
    cl = F.rgb(F.CLOAK)
    return dict(name="cloak", shades=[list(cl), [int(c * .7) for c in cl]], colors=[list(cl)] + [list(x) for x in CLOTHS])
