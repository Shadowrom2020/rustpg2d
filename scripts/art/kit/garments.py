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
            nz, H = self.neck[2], self.H
            # (a neckline: lower in front)
            # (only round the neck: out toward the shoulders the line rises above the collar, the garment covers them)
            return lambda P: P[:, 1] - (y - .035 * H * np.clip((P[:, 2] - nz) / (.06 * H), 0, 1) + .2 * H * np.clip((np.abs(P[:, 0]) - .045 * H) / (.03 * H), 0, 1))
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
        torso = np.isin(zn, TORSO)
        for row, c, th in table["torso"]:
            m = torso & (self.row_field(row)(C) >= 0) if row != "crotch" else torso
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
            m = torso & (np.abs(C[:, 1] - y) < self.belt_half())
            col[m], lift[m] = c, lift[m] + .006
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
        torso_where = lambda: b.in_zones(*TORSO)  # noqa: E731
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


def sheet(body, y_top, y_hem, lift, sectors=None, n=48, step=None, zones=("pelvis", "thigh", "waist", "shin", "chest"), bridge=.03, flare=.002,
          hem_rows=1, colour=None, hem=None, open_top=True, crotch_y=None, bridge_to="Hips"):
    """A skirt (sectors None: all round) or panels (sectors [(from, to) angles in degrees round from the front, + to the figure's left])
    as rows of points round the body's slices from y_top down to y_hem: each row the convex hull of the slice (it bridges the legs), lifted,
    smoothed, never narrower below its widest row (it hangs). Each point is weighted to the skin nearest it and, where it bridges a gap, to
    the hips. Returns pieces [(P, T, J, W, colour per triangle)] (a panel is two-sided)."""
    H = body.height()
    step = step or .012 * H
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
    for h in heights:
        pts = None
        for tol in (.01, .02, .04):
            s = sel_z & (np.abs(body.P[:, 1] - h) < tol * H)
            if s.sum() >= 12:
                pts = body.P[s][:, [0, 2]]
                break
        radii_all.append(hull2(pts) if pts is not None else None)
    for ang in angs:
        R = np.array([polar(hl, c, ang) if hl is not None and len(hl) >= 3 else np.zeros(len(ang)) for hl in radii_all])
        need = R + lift * .7
        Rr = R + lift
        for _ in range(10):
            if closed:
                Rr = (np.roll(Rr, 1, 1) + 2 * Rr + np.roll(Rr, -1, 1)) / 4
            else:
                Rr[:, 1:-1] = (Rr[:, :-2] + 2 * Rr[:, 1:-1] + Rr[:, 2:]) / 4
            Rr[1:-1] = (Rr[:-2] + 2 * Rr[1:-1] + Rr[2:]) / 4
            Rr = np.maximum(Rr, need)
        widest = int(np.argmax(Rr.mean(1)))
        for i in range(widest + 1, len(Rr)):
            Rr[i] = np.maximum(Rr[i], Rr[i - 1] + flare)
        rows, m = len(heights), len(ang)
        P = np.zeros((rows, m, 3))
        for i, h in enumerate(heights):
            P[i] = np.c_[c[0] + Rr[i] * np.cos(ang), np.full(m, h), c[1] + Rr[i] * np.sin(ang)]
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
        for i, p in enumerate(P):
            if p[1] < crotch:
                # (below the crotch: between the legs as the two legs are, by how far to each side; a skirt makes a lap when they sit)
                f = float(np.clip(.5 + p[0] / spread, 0, 1))
                Wfull[i] = f * nearest_w(legs["Left"], p) + (1 - f) * nearest_w(legs["Right"], p)
                blend = float(np.clip((crotch - p[1]) / (.06 * H), 0, 1))
                Wfull[i] = blend * Wfull[i] + (1 - blend) * nearest_w(cand_all, p)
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
        # the inside: the same surface turned, a little in (a skirt's lining, a panel's back)
        inner = P - mb.unit(out + 1e-9) * .003
        P2 = np.r_[P, inner]
        T2 = np.r_[T, T[:, [0, 2, 1]] + len(P)]
        pieces.append((P2, T2, np.r_[top, top], np.r_[W4, W4], np.r_[tcol, tcol]))
    return pieces


def legs_inside(body, y_top, y_hem, k=.88):
    """The legs under a skirt a little thinner (toward their bones), so they stay inside it."""
    for side in ("Left", "Right"):
        for z, (a, bname) in (("thigh", ("UpLeg", "Leg")), ("shin", ("Leg", "Foot"))):
            m = body.in_zones(z) & (body.side == side) & (body.P[:, 1] < y_top) & (body.P[:, 1] > y_hem - .05 * body.height())
            A, Bj = body.joint(side + a), body.joint(side + bname)
            ab = Bj - A
            t = np.clip(((body.P[m] - A) @ ab) / (ab @ ab), 0, 1)
            axis = A + t[:, None] * ab
            body.P[m] = axis + (body.P[m] - axis) * k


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


# ---------------------------------------------------------------- an outfit
def dress(body, female, style, head_tris_of, glove_tris_of):
    """The outfit `style` (lowpoly.KIT_OUT) on `body`: (P, N, T, J, W, UV source per vertex or None, colour per triangle)."""
    table = lowpoly_tables(style, female)
    D = Dresser(body, female, None)
    b = D.b
    H = D.H
    extras = []
    for name, arg in table["extra"]:
        extras.append((name, arg))
    skirt = next((a for n, a in extras if n == "skirt"), None)
    boot = table.get("boot") or 1.7
    y_hem = None
    if skirt is not None:
        side = "Left"
        y_hem = b.joint(side + "Leg")[1] + (b.joint(side + "Foot")[1] - b.joint(side + "Leg")[1]) * (boot - 1) + .02 * H
        legs_inside(b, D.rows["crotch"] + .02 * H, y_hem)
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
    tri_idx = np.where(keep)[0]
    # vertex copies by (welded vertex, colour), lifted by their colour's thickness (the largest of its triangles of that colour)
    Ns = smooth_normals(b)
    wid = b.weld
    keys = {}
    Pout, Nout, Jout, Wout, src = [], [], [], [], []
    vlift = {}
    for t in tri_idx:
        for v in b.T[t]:
            key = (wid[v], col[t])
            vlift[key] = max(vlift.get(key, 0), lift[t])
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
                p = b.P[v] + Ns[v] * L
                if b.P[v, 1] < .03 * H:
                    p[1] = max(p[1], b.P[v, 1])
                keys[key] = len(Pout)
                Pout.append(p)
                Nout.append(Ns[v])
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
    for i in range(len(Pout)):
        hgt[i] = vlift.get((welds[i], inv[i][1]), 0)
    for key, uses in edges.items():
        if len(uses) == 2:
            (k1, a1, b1), (k2, a2, b2) = uses
            if Cout[k1] == Cout[k2] and a1 in (a2, b2) and b1 in (a2, b2):
                continue
            # two colours meet: a band from the higher side's edge to the lower side's
            h1 = hgt[a1] + hgt[b1]
            h2 = hgt[a2] + hgt[b2]
            if abs(h1 - h2) < 1e-6:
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
    for name, arg in extras:
        if name == "skirt":
            top = D.rows[table["belt"][0]] if table.get("belt") else D.rows["belt"]
            pieces += sheet(b, top + .006 * H, y_hem, .02, colour=arg["colour"], hem=arg.get("hem"), hem_rows=1, crotch_y=D.rows["crotch"])
        elif name == "faulds":
            yk = b.joint("LeftUpLeg")[1] + (b.joint("LeftLeg")[1] - b.joint("LeftUpLeg")[1]) * .32
            pieces += sheet(b, D.rows["belt"] - .004 * H, yk, .03, colour=F.METAL_DARK, hem=F.METAL, hem_rows=0, crotch_y=D.rows["crotch"])
        elif name == "panel":
            topy = D.rows[{"chest": "chest", "clav": "clav", "belt": "belt"}[arg["top"]]]
            yk = b.joint("LeftUpLeg")[1] + (b.joint("LeftLeg")[1] - b.joint("LeftUpLeg")[1]) * arg["legs"]
            w = arg.get("width", .8) * 90 * .62
            secs = [(-w, w)] + ([(180 - w, 180 + w)] if arg.get("back") else [])
            pieces += sheet(b, topy, yk, .022, sectors=secs, colour=arg["colour"], hem=arg.get("trim"), hem_rows=0, crotch_y=D.rows["crotch"])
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
        g = glove_tris_of(b)
        T = b.T[g]
        used = np.unique(T)
        idx = -np.ones(len(b.P), int)
        idx[used] = np.arange(len(used))
        Pg = b.P[used] + Ns[used] * .004
        pieces.append((Pg, idx[T], b.J[used], b.W[used], np.array([table["hand"]] * len(T), dtype=object)))
    return b, pieces, src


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
        if bare.any():
            # textured: the skin's corners keep their picture coordinates; every other corner its colour's swatch
            P2, T2, J2, W2, UV2 = [], [], [], [], []
            cache = {}
            for t, c in zip(T, C):
                tri = []
                for v in t:
                    key = (v, c if c != SKIN else "skin")
                    if key not in cache:
                        cache[key] = len(P2)
                        P2.append(P[v])
                        J2.append(J[v])
                        W2.append(W[v])
                        if c == SKIN and srcfull[v] >= 0:
                            UV2.append(MF.uv_into(b.UV[srcfull[v]][None])[0])
                        else:
                            UV2.append(palette.uv(F.rgb(c if c != SKIN else F.CLOTH)))
                    tri.append(cache[key])
                T2.append(tri)
            P2, T2 = np.array(P2), np.array(T2)
            n = mb.write_piece(path, b, name, P2, mb.vertex_normals(P2, T2), T2, np.array(J2), np.array(W2), UV=np.array(UV2), image=jpg, mime="image/jpeg")
            feats = [dict(name="skin", shades=[], colors=[list(x) for x in MF.SKIN_TONES], mask=f"models/{p}_skin_mask.png"),
                     dict(name="clothing", shades=[], colors=[list(x) for x in CLOTHS], mask=f"models/{p}_cloth_mask.png")]
        else:
            cols = list(dict.fromkeys(C))
            n = mb.write_piece(path, b, name, P, N, T, J, W, colours=[F.rgb(c) for c in cols], prim_of=np.array([cols.index(c) for c in C]))
            feats = [dict(name="clothing", shades=[list(F.rgb(F.CLOTH))], colors=[list(x) for x in CLOTHS])]
        print(f"  models/{name}.glb: {len(T)} triangles, {n // 1024} KB{' (textured)' if bare.any() else ''}", flush=True)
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
    pieces = sheet(b, rows["trap"] + .004 * H, hem, .03, sectors=[(68, 292)], zones=("pelvis", "thigh", "waist", "shin", "chest"), colour=cl, hem=dark,
                   hem_rows=0, crotch_y=rows["crotch"], bridge_to="Spine")
    # (the collar: a ring round the neck's foot, over the shoulders)
    pieces += sheet(b, rows["trap"] + .014 * H, rows["clav"] - .01 * H, .016, zones=("chest",), colour=dark, crotch_y=-1, bridge_to="Spine")
    P, T, J, W, C = merge(pieces)
    cols = list(dict.fromkeys(tuple(c) for c in C))
    name = f"{p}_cloak"
    n = mb.write_piece(f"{out}/models/{name}.glb", b, name, P, mb.vertex_normals(P, T), T, J, W, colours=cols, prim_of=np.array([cols.index(tuple(c)) for c in C]))
    print(f"  models/{name}.glb: {len(T)} triangles, {n // 1024} KB", flush=True)
    return dict(id=name, name=f"Cloak ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"], features=[], part=dict(slot="cloak", style="cloak"))
