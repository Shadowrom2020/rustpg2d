"""Kit bodies and outfits modelled directly as light meshes (the 0.41 body study: *Kit body refinements* and *Bodies remodelled from a
proper reference*). A STUDY: nothing in build.py uses it yet.

The body below the neck is one surface of quads (a cage), sections placed along the bones and caps and joins modelled, then subdivided
once (Catmull-Clark), so it is round without a voxel step, a remesh or a reduction:

- **The torso** is rings round the body at the reference's landmarks (`REF`: crotch, hips, the iliac crest, waist, the ribcage's lower
  edge, the chest's line or a woman's fold and the bust's apex, the armpit, the shoulder, the trapezius, the neck's foot), 16 points
  round, each ring an ellipse-like section with the chest, the bust, the shoulder blades and the buttocks as offsets on it.
- **The shoulder** is a port in the torso's side (two by two quads taken out, round the arm's joint): the arm's first ring is that port,
  placed as a shoulder is (the cap over the joint at the top, the folds of the chest and the back at the front and the back, the armpit
  at the bottom), so the deltoid's cap belongs to torso and arm both and there is no step where the arm leaves the body.
- **The arms and legs** are rings swept along their bones, with a ring above, at and below each joint (edge loops for the bend), their
  widths swelling and tapering by build (`ARM`, `LEG`).
- **The hand** goes on from the wrist (the palm's rings), its fingers and thumb are tubes set into the palm. The fingers curl round the
  engine's grip point (`grip`: a little past the wrist along the forearm, the handle along the hand bone's thumb axis, as
  `render/model.rs` places held items), so a tool held by the engine lies in the fist.
- **The feet** are closed lofts the legs end in.
- **Weights** are set where the geometry is made: the spine by height, the shoulder's cap shared by the arm and the shoulder bone, the
  armpit by arm and chest, each joint's three rings blending its two bones.
- **Outfits** are the same body with each zone's colour and thickness (cloth a little out, armour more, raised hems where a garment
  ends), plus pieces of their own (pauldrons, a skirt, sleeves).

`Body(name, kind, variant, outfit).mesh()` gives the subdivided mesh; `export(path)` writes it as a kit `.glb` on the build's skeleton."""
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import figure as F  # noqa: E402
import kitlib  # noqa: E402
import meshyhead as MH  # noqa: E402
from kitlib import Bin, write_glb  # noqa: E402

# ---------------------------------------------------------------- the reference
# Landmarks as shares of the standing height (floor 0, crown 1), from the artists' canon of an adult about seven and a half heads tall
# (chin one head down, the chest's line two, the navel three, the crotch about half the height, the knee's middle a little above a
# quarter), the female canon's own (the bust's apex a little lower than the man's chest line, its fold under it, a higher and narrower
# waist, wider hips, a slightly lower crotch). The kit's figures keep their skeleton (shoulders, hips and knees are its joints) and their
# heads (the 0.40 heads are a little larger than the canon's), so the torso's own landmarks are placed by these shares.
REF = dict(
    m=dict(notch=.818, chest=.727, pec_low=.700, ribs=.655, waist=.600, belt=.565, crotch=.478),
    f=dict(notch=.818, apex=.722, fold=.685, ribs=.652, waist=.622, belt=.570, crotch=.470))
# Today's kit, measured (bodystudy/measure_today.py, the standard build): the chest's front at its fullest, the bust's apex.
TODAY_CHEST = dict(m=.753, f=.706)
# Half widths (a), front (zf) and back (zb) reach of the torso's rings, as shares of the standing height; m and f. The bideltoid width
# (across the shoulders' caps) is about a quarter of the height for a man (0.255), a little less for a woman (0.235); the hips' about a
# fifth (0.19, 0.21); the waist 0.155 and 0.14. Each row: name -> (a, zf, zb).
RINGS = dict(
    m=dict(crotch=(.088, .052, .060), hip=(.094, .056, .068), belt=(.086, .055, .058), waist=(.079, .056, .054), ribs=(.084, .060, .058),
           pec_low=(.090, .066, .061), chest=(.094, .068, .063), armpit=(.097, .064, .066), upper=(.092, .058, .066), clav=(.082, .050, .060)),
    f=dict(crotch=(.093, .052, .064), hip=(.104, .056, .076), belt=(.092, .052, .060), waist=(.073, .050, .050), ribs=(.077, .054, .053),
           fold=(.080, .056, .055), apex=(.083, .057, .057), armpit=(.087, .056, .060), upper=(.084, .053, .060), clav=(.077, .047, .056)))
ROWS = dict(m=["crotch", "hip", "belt", "belt_top", "waist", "ribs", "pec_low", "chest", "armpit", "upper", "clav", "trap", "neck"],
            f=["crotch", "hip", "belt", "belt_top", "waist", "ribs", "fold", "apex", "armpit", "upper", "clav", "trap", "neck"])
SAME = dict(fold="pec_low", pec_low="fold", apex="chest", chest="apex")     # (a row a garment names that the other sex has under another name)
# The torso's 16 columns (degrees round from the front, to the figure's left first): denser at the front, where the chest is.
COLS = [0, 20, 42, 66, 90, 114, 138, 160, 180, -160, -138, -114, -90, -66, -42, -20]
PORT = {"Left": (3, 4, 5), "Right": (13, 12, 11)}          # (the shoulder's port: its front, side and back columns)
P_ROWS = ("armpit", "upper", "clav")                       # (and its rows: the armpit, the middle, the cap)

# The builds the study shows (the kit's kinds): slight = slim, standard = the average build, broad = muscular; how each shapes the body.
KINDS = dict(slim=dict(wide=.88, deep=.88, chest=.95, limb=.88, bust=.8, apex=.004, swell=.7, glute=.85),
             medium=dict(),
             sturdy=dict(wide=1.12, deep=1.16, belly=1.35, limb=1.1, bust=1.15, apex=-.004, swell=.9),
             muscular=dict(wide=1.09, deep=1.09, chest=1.24, limb=1.18, bust=.95, swell=1.28, glute=1.12, shoulder=1.17))

# Arm rings along the upper arm (U, 0..1 shoulder to elbow) and the forearm (L, 0..1 elbow to wrist): (where, lateral and front radius
# as shares of the arm's radius, the share of the build's swell they take, weights). The first ring after the port is the deltoid's.
# (round 2: the upper arm swells to the biceps and triceps, narrows to the elbow; the forearm is widest a third below the elbow and
# narrows to a slim wrist, wider across the palm's width than through it)
ARM = [("U", .20, 1.16, 1.10, 1.0, {"Arm": .9, "Shoulder": .1}),
       ("U", .45, 1.00, 1.05, .9, {"Arm": 1.0}),
       ("U", .66, .96, 1.08, 1.0, {"Arm": 1.0}),
       ("U", .88, .84, .88, .3, {"Arm": .85, "ForeArm": .15}),
       ("U", 1.0, .80, .80, 0, {"Arm": .5, "ForeArm": .5}),
       ("L", .12, .94, .90, .7, {"Arm": .12, "ForeArm": .88}),
       ("L", .33, 1.00, .92, 1.0, {"ForeArm": 1.0}),
       ("L", .60, .80, .74, .5, {"ForeArm": 1.0}),
       ("L", .85, .56, .58, .1, {"ForeArm": 1.0}),
       ("L", .98, .47, .52, 0, {"ForeArm": .7, "Hand": .3})]
ARM_R = .057          # the arm's radius (model units) on the average man's build
# Leg rings along the thigh (T) and the shin (S): (where, lateral, front radius as shares of LEG_R, swell share, weights)
LEG = [("T", .10, 1.0, 1.0, .3, {"UpLeg": .85, "Hips": .15}),
       ("T", .40, .95, .96, .9, {"UpLeg": 1.0}),
       ("T", .72, .80, .82, .7, {"UpLeg": 1.0}),
       ("T", .93, .66, .68, 0, {"UpLeg": .8, "Leg": .2}),
       ("T", 1.0, .63, .63, 0, {"UpLeg": .5, "Leg": .5}),
       ("S", .08, .62, .64, .2, {"UpLeg": .15, "Leg": .85}),
       ("S", .28, .74, .78, 1.0, {"Leg": 1.0}),
       ("S", .55, .58, .58, .5, {"Leg": 1.0}),
       ("S", .82, .40, .42, 0, {"Leg": 1.0}),
       ("S", 1.0, .39, .40, 0, {"Leg": .7, "Foot": .3})]
LEG_R = .089

# The shoulder variants (the study's): how much cap the deltoid has, how it is set on the torso, the collarbones, the trapezius, the
# armpit, the arms' taper; and the hand each is shown with.
VARIANTS = dict(
    A=dict(name="A: soft", deltoid=.90, cap=.034, out=.010, clav=.0, trap=.006, pit=.064, taper=.45, blades=.002, pecs=.6, hand="block"),
    B=dict(name="B: defined", deltoid=1.02, cap=.050, out=.022, clav=.005, trap=.020, pit=.076, taper=1.0, blades=.007, pecs=1.0, hand="four", square=.012),
    C=dict(name="C: athletic", deltoid=1.16, cap=.054, out=.028, clav=.007, trap=.026, pit=.084, taper=1.6, blades=.011, pecs=1.5, hand="four"),
)
# Hands: how far the fingers wrap round the grip (degrees of the arc from the knuckles), whether they are four or one mitten.
# Hands (round 2): `four` separate fingers, or `block`: the index apart and the other three as one block with grooves between them.
HANDS = dict(four=dict(block=False), block=dict(block=True))
HAND = 1.13            # the hand's size to a real one's (a little larger, so it reads at the game's size)
GRIP_R = .013          # the handle the fist closes round (model units; the engine's grip point is its middle)

SKIN, CLOTH, CLOTH_DARK, TROUSERS, BOOTS = F.SKIN, F.CLOTH, F.CLOTH_DARK, F.TROUSERS, F.BOOTS
LINEN = "#d8ccb4"                 # (the study's underclothes)


# ---------------------------------------------------------------- outfits: (colour, thickness) by zone
# A zone list is [(from, colour, thickness)] along a part (0..1 for the torso from crotch to neck; 0..2 for arms and legs: 0 the shoulder
# or hip, 1 the elbow or knee, 2 the wrist or ankle). A hem is raised where a garment ends over something thinner.
def _o(torso, arm, leg, hand=SKIN, foot=SKIN, sole=None, belt=None, extra=(), drape=0.0, boot=None):
    return dict(torso=torso, arm=arm, leg=leg, hand=hand, foot=foot, sole=sole, belt=belt, extra=extra, drape=drape, boot=boot)


OUT = dict(
    bare=lambda f: _o([("crotch", LINEN, .002), ("belt", SKIN, 0)] + ([("ribs", LINEN, .002), ("armpit", SKIN, 0)] if f else []),
                      [(0, SKIN, 0)], [(0, LINEN, .002), (.14, SKIN, 0)], drape=.25 if f else 0),
    shirt=lambda f: _o([("crotch", CLOTH, .006)], [(0, CLOTH, .006), (1.42, SKIN, 0)], [(0, CLOTH, .006), (.26, TROUSERS, .005), (1.45, BOOTS, .010)],
                       foot=BOOTS, sole=F.SOLE, belt=("belt_top" if f else "belt", F.LEATHER, F.METAL), drape=.45 if f else .7, boot=1.45),
    plate=lambda f: _o([("crotch", F.METAL, .016), ("belt_top", F.METAL_DARK, .016), ("ribs", F.METAL, .018)],
                       [(0, F.METAL, .014), (.7, F.METAL_DARK, .014), (1.0, F.METAL, .014)],
                       [(0, F.METAL, .016), (.9, F.METAL_DARK, .016), (1.12, F.METAL, .016)], hand=F.METAL_DARK, foot=F.METAL_DARK, sole=F.METAL_DARK,
                       belt=("belt", F.TRIM, None), extra=("pauldrons", "faulds"), drape=1.0, boot=1.12),
    robe=lambda f: _o([("crotch", CLOTH, .007)], [(0, CLOTH, .007)], [(0, CLOTH_DARK, .004), (1.7, BOOTS, .008)], foot=BOOTS, sole=F.SOLE,
                      belt=("belt", F.TRIM, None), extra=("skirt", "sleeves"), drape=.8, boot=1.7),
)


def zone(zs, s):
    """(colour, thickness) of a zone list at s."""
    c, t = zs[0][1], zs[0][2]
    for s0, cc, tt in zs:
        if s >= s0 - 1e-9:
            c, t = cc, tt
    return c, t


def crown(name):
    """The standing height of a head's figure: the top of its head file in the starter library (the 0.40 heads)."""
    j, _ = kitlib.read_glb(f"{HERE}/../../../assets/starter_library/models/{name}.glb")
    return float(max(j["accessors"][p["attributes"]["POSITION"]]["max"][1] for mm in j["meshes"] for p in mm["primitives"]))


def smoothstep(a, b, x):
    t = min(1.0, max(0.0, (x - a) / (b - a))) if b != a else float(x >= a)
    return t * t * (3 - 2 * t)


def unit(v):
    n = np.linalg.norm(v)
    return v / n if n > 1e-12 else v


# ---------------------------------------------------------------- a polygon mesh with weights and face colours
class Poly:
    def __init__(self, joints):
        self.joints = joints                 # joint names in the skin's order
        self.jix = {n: i for i, n in enumerate(joints)}
        self.P, self.W, self.F, self.FC = [], [], [], []

    def v(self, p, w):
        row = np.zeros(len(self.joints))
        for n, x in w.items():
            row[self.jix[n]] += x
        row /= max(row.sum(), 1e-9)
        self.P.append(np.asarray(p, float))
        self.W.append(row)
        return len(self.P) - 1

    def f(self, ids, color, inside=None):
        """A face; turned so its normal points away from `inside` (a point) when one is given."""
        ids = list(ids)
        if inside is not None:
            pts = np.array([self.P[i] for i in ids])
            n = np.zeros(3)
            for k in range(len(pts)):
                n += np.cross(pts[k], pts[(k + 1) % len(pts)])
            if np.dot(n, pts.mean(0) - np.asarray(inside)) < 0:
                ids = ids[::-1]
        self.F.append(ids)
        self.FC.append(color)

    def merge(self, other):
        base = len(self.P)
        self.P += other.P
        self.W += other.W
        self.F += [[i + base for i in f] for f in other.F]
        self.FC += other.FC


def orient(m):
    """Turns faces so each piece's faces agree with their neighbours across shared edges, and each piece faces outward (its signed volume
    positive): the `inside` points alone leave some faces near the shoulder's port turned wrong (round 2: their normals cancelled into dark
    folds)."""
    from collections import defaultdict, deque
    edges = defaultdict(list)
    for fi, f in enumerate(m.F):
        for k in range(len(f)):
            a, b = f[k], f[(k + 1) % len(f)]
            edges[(min(a, b), max(a, b))].append(fi)
    seen = [False] * len(m.F)
    P = np.array(m.P)

    def has(f, a, b):
        return any(f[k] == a and f[(k + 1) % len(f)] == b for k in range(len(f)))
    for start in range(len(m.F)):
        if seen[start]:
            continue
        seen[start] = True
        comp, q = [start], deque([start])
        while q:
            fi = q.popleft()
            f = m.F[fi]
            for k in range(len(f)):
                a, b = f[k], f[(k + 1) % len(f)]
                nb = edges[(min(a, b), max(a, b))]
                if len(nb) != 2:
                    continue
                g = nb[0] if nb[1] == fi else nb[1]
                if seen[g]:
                    continue
                if has(m.F[g], a, b):
                    m.F[g] = m.F[g][::-1]
                seen[g] = True
                comp.append(g)
                q.append(g)
        vol = 0.0
        for fi in comp:
            f = m.F[fi]
            for k in range(1, len(f) - 1):
                vol += np.dot(P[f[0]], np.cross(P[f[k]], P[f[k + 1]]))
        if vol < 0:
            for fi in comp:
                m.F[fi] = m.F[fi][::-1]
    return m


def subdivide(m):
    """One level of Catmull-Clark (boundaries kept as curves); weights follow the positions, faces keep their colour."""
    P, W = np.array(m.P), np.array(m.W)
    X = np.hstack([P, W])
    nv = len(P)
    edges = {}
    vf = [[] for _ in range(nv)]
    for fi, f in enumerate(m.F):
        for k in range(len(f)):
            a, b = f[k], f[(k + 1) % len(f)]
            edges.setdefault((min(a, b), max(a, b)), []).append(fi)
            vf[a].append(fi)
    fp = np.array([X[f].mean(0) for f in m.F])
    eid, ep = {}, []
    for (a, b), fs in edges.items():
        if len(fs) == 2:
            ep.append((X[a] + X[b] + fp[fs[0]] + fp[fs[1]]) / 4)
        else:
            ep.append((X[a] + X[b]) / 2)
        eid[(a, b)] = len(ep) - 1
    ep = np.array(ep)
    ve = [[] for _ in range(nv)]
    for (a, b), fs in edges.items():
        ve[a].append((b, len(fs)))
        ve[b].append((a, len(fs)))
    newv = np.empty_like(X)
    for i in range(nv):
        bnd = [b for b, c in ve[i] if c != 2]
        if bnd:
            if len(bnd) == 2:
                newv[i] = (6 * X[i] + X[bnd[0]] + X[bnd[1]]) / 8
            else:
                newv[i] = X[i]
            continue
        n = len(ve[i])
        Fm = fp[vf[i]].mean(0)
        Rm = np.mean([(X[i] + X[b]) / 2 for b, _ in ve[i]], axis=0)
        newv[i] = (Fm + 2 * Rm + (n - 3) * X[i]) / n
    allx = np.vstack([newv, ep, fp])
    E0, F0 = nv, nv + len(ep)
    out = Poly(m.joints)
    out.P = list(allx[:, :3])
    out.W = list(allx[:, 3:])
    for fi, f in enumerate(m.F):
        k = len(f)
        for j in range(k):
            a, b, z = f[j], f[(j + 1) % k], f[j - 1]
            out.F.append([a, E0 + eid[(min(a, b), max(a, b))], F0 + fi, E0 + eid[(min(z, a), max(z, a))]])
            out.FC.append(m.FC[fi])
    return out


def triangles(m):
    T, C = [], []
    for f, c in zip(m.F, m.FC):
        for k in range(1, len(f) - 1):
            T.append((f[0], f[k], f[k + 1]))
            C.append(c)
    return np.array(T, int), C


def vertex_normals(P, T):
    n = np.zeros_like(P)
    fn = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    for k in range(3):
        np.add.at(n, T[:, k], fn)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


# ---------------------------------------------------------------- the body
class Body:
    """A body of the kit as a light mesh: `name` a head of meshyhead.MESHY (hero, heroine…) for its skeleton and neck, `kind` a build
    (slim, medium, sturdy, muscular), `variant` a shoulder variant (VARIANTS), `outfit` a name of OUT, `hand` overrides the variant's."""

    def __init__(self, name="hero", kind="medium", variant="B", outfit="bare", hand=None, ref=True, prop=None, handle=False):
        self.handle = handle
        self.name, self.kind, self.variant, self.outfit_name = name, kind, variant, outfit
        build = MH.build_of(name, None if kind == "medium" else kind)
        self.fig = F.Figure(build)
        self.rig = self.fig.rig
        self.female = bool(build.get("female"))
        self.sex = "f" if self.female else "m"
        self.k = dict(wide=1.0, deep=1.0, chest=1.0, belly=1.0, limb=1.0, bust=1.0, apex=0.0, swell=1.0, glute=1.0, shoulder=1.0)
        self.k.update(KINDS[kind])
        if self.female:
            # (a woman's build is gentler: a strong woman's arms and shoulders gain half what a man's do)
            for kk in ("limb", "swell", "shoulder", "chest"):
                self.k[kk] = 1 + (self.k[kk] - 1) * .55
        self.va = dict(VARIANTS[variant])
        self.hand_kind = hand or self.va["hand"]
        self.o = OUT[outfit](self.female)
        self.H = crown(name) if prop is None else prop
        self.stand = self.H
        self.ref = dict(REF[self.sex])
        if not ref:
            # (today's kit: the chest's or the bust's front at its measured share of the stature, bodystudy/measure_today.py; the rows
            # below it move with it)
            top = "apex" if self.female else "chest"
            d = TODAY_CHEST[self.sex] - self.ref[top]
            for row in (("apex", "fold") if self.female else ("chest", "pec_low")):
                self.ref[row] += d
        self.rows = ROWS[self.sex]
        self.joints = [self.rig.nodes[n]["name"] for n in self.rig.joints]
        self.nk = MH.neck_rings(self.fig, MH.MESHY[name]["size"], MH.MESHY[name].get("lift", 0.0))
        self.ra = ARM_R * (.86 if self.female else 1.0) * self.k["limb"]
        self.rl = LEG_R * (.98 if self.female else 1.0) * (1 + (self.k["limb"] - 1) * .6)

    def tzone(self, x):
        """(colour, thickness) of the torso at row position x (a row's index, .5 between two)."""
        c, t = None, 0.0
        for name, cc, tt in self.o["torso"]:
            name = name if name in self.rows else SAME.get(name, name)
            if x >= self.rows.index(name) - 1e-9:
                c, t = cc, tt
        return c, t

    def p(self, j):
        return self.rig.p(j)

    # --- the torso's rows
    def row_y(self, name, side=None):
        """A row's height at the front (side=None), the side ("s") or the back ("b")."""
        H, r = self.H, self.ref
        hip = self.p("LeftUpLeg")[1]
        S = self.p("LeftArm")[1]
        notch = r["notch"] * H
        y = dict(crotch=min(r["crotch"] * H, hip - .05), hip=hip + .012, belt=r["belt"] * H, belt_top=r["belt"] * H + .034, waist=r["waist"] * H, ribs=r["ribs"] * H,
                 pec_low=r.get("pec_low", 0) * H, chest=r.get("chest", 0) * H, fold=r.get("fold", 0) * H + self.k["apex"] * H,
                 apex=r.get("apex", 0) * H + self.k["apex"] * H, armpit=S - .095 * (.93 if self.female else 1.0), upper=0.0,
                 clav=notch - .006, trap=notch + .006, neck=self.nk["join"] - .006)[name]
        if name == "crotch":
            return dict(s=hip - .03, b=y + .05).get(side, y + .015)
        if side == "s" and name in ("chest", "apex", "pec_low", "fold"):
            # (under the armpit the rows below it step down at the sides, so the port's bottom has room above them)
            low = S - self.va["pit"] - (.045 if name in ("chest", "apex") else .085)
            y = min(y, low)
        if name == "armpit":
            # (at the front and the back the armpit's row is the upper chest: above the chest's line or the bust's apex)
            y = max(y, self.row_y("apex" if self.female else "chest") + (.045 if self.female else .04))
        if name == "upper":
            y = (self.row_y("armpit") + self.row_y("clav")) / 2
        if side == "b" and name in ("clav", "upper"):
            return y + .02
        if name == "neck" and side in ("s", "b"):
            return y + (.03 if side == "s" else .04)
        return y

    def section(self, name):
        if name == "belt_top":
            b0, w0 = self.section("belt"), self.section("waist")
            return tuple(x * .55 + y * .45 for x, y in zip(b0, w0))
        a, zf, zb = RINGS[self.sex].get(name, RINGS[self.sex]["clav"])
        H, k = self.H, self.k
        i = self.rows.index(name)
        up = max(0.0, (i - self.rows.index("ribs")) / 5)   # (how much a row is chest and shoulders: from the ribs up)
        wide = k["wide"] * (1 + (k["chest"] - 1) * up) * (1 + (k["shoulder"] - 1) * up * up)
        deep = k["deep"] * (1 + (k["chest"] - 1) * up * .6)
        bel = (k["belly"] - 1) * dict(belt=.8, waist=1.0, ribs=.5).get(name, 0.0)
        return a * H * wide * (1 + bel * .3), zf * H * deep * (1 + bel), zb * H * deep * (1 + bel * .2)

    def cz(self, y):
        """The torso's middle front to back at a height (the spine lies at its back)."""
        hips, sp, nk = self.p("Hips")[2], self.p("Spine")[2], self.p("neck")[2]
        return float(np.interp(y, [0.8, 1.0, 1.25, 1.45], [hips - .01, hips - .016, sp + .036, nk + .028]))

    def spine_w(self, y):
        """The spine's weights at a height: each bone's share by where its middle is."""
        names = ["Hips", "Spine02", "Spine01", "Spine", "neck"]
        hs = [self.p(n)[1] for n in names]
        mids = [(hs[0] + self.p("LeftUpLeg")[1]) / 2] + [(hs[i] + hs[i + 1]) / 2 for i in range(len(hs) - 1)]
        w = {}
        if y <= mids[0]:
            return {"Hips": 1.0}
        for i in range(len(mids) - 1):
            if mids[i] <= y <= mids[i + 1]:
                f = (y - mids[i]) / (mids[i + 1] - mids[i])
                w[names[i]] = 1 - f
                w[names[i + 1]] = f
                return w
        return {"Spine": .7, "neck": .3}

    def torso_point(self, ri, ci, off=0.0):
        """Cage vertex of row ri, column ci (not of a shoulder port)."""
        name = self.rows[ri]
        th = np.radians(COLS[ci])
        s, c = np.sin(th), np.cos(th)
        side = abs(s)
        if name == "neck":
            rings = np.array(self.nk["rings"])
            yf, ys, yb = self.row_y("neck"), self.row_y("neck", "s"), self.row_y("neck", "b")
            y = yf + (ys - yf) * side if c >= 0 else ys + (yb - ys) * (1 - side)
            hw = float(np.interp(y, rings[:, 0], rings[:, 2])) + .003 + off
            hd = float(np.interp(y, rings[:, 0], rings[:, 3])) + .003 + off
            zc = float(np.interp(y, rings[:, 0], rings[:, 1]))
            if c > 0:
                y -= .006 * c * c                                   # (the throat: the front sinks into the neck)
            return np.array([self.nk["x"] + hw * s, y, zc + hd * c])
        if name == "trap":
            # (between the shoulder's cap and the neck: the trapezius slope, higher at the sides and the back)
            n = self.torso_point(ri + 1, ci, off)
            cl = self.torso_point(ri - 1, ci, off) if ci not in PORT["Left"] + PORT["Right"] else self.port_point("Left" if s > 0 else "Right", ci, self.rows.index("clav"), off)
            m = (n * .55 + cl * .45)
            m[1] += self.va["trap"] * side * (1.0 if c < .3 else .5) + .004
            if c < 0:
                m[2] -= .004
            return m
        yf, yb = self.row_y(name), self.row_y(name, "b")
        ys = self.row_y(name, "s")
        y = yf + (ys - yf) * side if c >= 0 else ys + (yb - ys) * (1 - side)
        a, zf, zb = self.section(name)
        p = 2.3 if name not in ("waist",) else 2.15
        x = a * np.sign(s) * abs(s) ** (2 / p)
        z = (zf if c >= 0 else zb) * np.sign(c) * abs(c) ** (2 / p)
        z += self.bumps(name, th, y)
        if name == "clav":
            y += self.va.get("square", 0.0) * (.5 if self.female else 1.0) * side ** 2 * .8
        x += np.sign(s) * off * abs(s) ** .5
        z += np.sign(c) * off * abs(c) ** .5
        return np.array([x, y, self.cz(y) + z])

    def bumps(self, name, th, y):
        """What stands out of a row's section, in front or behind (model units): the chest or the bust, the shoulder blades, the buttocks,
        the collarbones."""
        H, k, va = self.H, self.k, self.va
        d = np.degrees(th)
        a = abs(d)
        z = 0.0
        drape = self.o["drape"]
        if self.female:
            B = .042 * H * k["bust"] * (1.08 if self.kind == "sturdy" else 1.0)
            near = np.exp(-((a - 28) / 20) ** 2)               # (round each breast's middle, 28 degrees off the front)
            mid = 1.0 if a < 1 else 0.0
            prof = dict(ribs=.0, fold=.30, apex=1.0, armpit=.42, upper=.16, clav=.05)
            if name in prof:
                f = prof[name]
                if name == "fold":
                    f = f + (.62 - f) * drape                   # (cloth and plate hang from the apex: no fold under it)
                if name == "ribs":
                    f = .22 * drape
                z += B * f * near
                if mid:
                    z += B * f * (.38 + .5 * drape)              # (the cleavage, filled over by cloth and plate)
        else:
            P = .012 * H * (1 + (k["chest"] - 1) * 1.5) * va["pecs"]
            near = np.exp(-((a - 30) / 26) ** 2)
            prof = dict(pec_low=.55, chest=1.0, armpit=.8, upper=.45, clav=.1)
            if name in prof:
                z += P * prof[name] * (near if a > 1 else .55)
        if name == "clav" and a < 70:
            z += va["clav"] * np.exp(-((a - 30) / 25) ** 2)
        if name in ("armpit", "upper") and a > 100:
            z -= va["blades"] * np.exp(-((a - 140) / 25) ** 2) * (1.2 if name == "upper" else 1.0) * k["swell"] ** .5
        if name in ("crotch", "hip") and a > 120:
            g = (.012 if self.female else .009) * H * k["glute"] * (1.0 if name == "hip" else .7)
            z -= g * np.exp(-((a - 158) / 26) ** 2)
        if name in ("waist", "belt") and a < 50 and k["belly"] > 1:
            z += (k["belly"] - 1) * .02 * H * np.exp(-(a / 40) ** 2)
        return z

    # --- the shoulder's port
    def arm_frame(self, side):
        S, E = self.p(f"{side}Arm"), self.p(f"{side}ForeArm")
        u = unit(E - S)
        f = unit(np.array([0, 0, 1.0]) - u[2] * u)
        sg = 1 if side == "Left" else -1
        lat = unit(-sg * np.cross(u, f))
        return S, u, f, lat

    def port_point(self, side, ci, ri, off=0.0):
        """The port's vertices: the cap over the joint at the top, the chest's and the back's folds at the front and the back, the armpit."""
        S, u, f, lat = self.arm_frame(side)
        sg = 1 if side == "Left" else -1
        va, ra = self.va, self.ra
        cols = PORT[side]
        j = cols.index(ci)                       # 0 front, 1 side, 2 back
        X = np.array([sg, 0, 0.0])
        Y = np.array([0, 1.0, 0])
        Z = np.array([0, 0, 1.0])
        cap, pit = va["cap"] * self.k["shoulder"] ** .5, va["pit"]
        d = va["deltoid"] * (1 + (self.k["swell"] - 1) * .25)
        rn = self.rows[ri]
        sq = va.get("square", 0.0) * (.5 if self.female else 1.0)
        if rn == "clav":     # the top: the deltoid's cap and the acromion
            q = [S + X * (-.012 + va["out"] * .3) + Y * (cap - .006) + Z * .042 * d, S + X * va["out"] * d + Y * cap, S + X * (-.016 + va["out"] * .3) + Y * (cap - .01) - Z * .048 * d][j]
        elif rn == "upper":   # the front and back of the shoulder, where the chest's and the back's muscles run into the arm
            q = [S + X * (-.032) + Y * (-.012) + Z * .056 * d, None, S + X * (-.034) + Y * (-.014) - Z * .058 * d][j]
        else:           # the armpit's folds and its hollow
            q = [S + X * (-.050) + Y * (-pit * .92) + Z * .046, S + X * (-.060) + Y * (-pit - .01) + Z * .002, S + X * (-.054) + Y * (-pit * .9) - Z * .050][j]
        q = np.array(q, float) + Y * (sq if rn == "clav" else sq * .5 if rn == "upper" else 0.0)
        if off:
            o = unit(q - (S - X * .05 - Y * .02))
            q = q + o * off
        if self.female:
            q = S + (q - S) * np.array([.95, .93, .93])
        return q

    # --- building
    def mesh(self, subdivide_once=True):
        m = Poly(self.joints)
        o = self.o
        R, C = len(self.rows), len(COLS)
        ids = {}
        port_ids = {}

        def thick(ri):
            return self.tzone(ri - .001)[1]
        # rows' extra for a belt (a raised band)
        belt = o["belt"]
        for ri in range(R):
            for ci in range(C):
                left = ci in PORT["Left"] and self.rows[ri] in P_ROWS
                right = ci in PORT["Right"] and self.rows[ri] in P_ROWS
                if left or right:
                    side = "Left" if left else "Right"
                    if self.rows[ri] == "upper" and ci == PORT[side][1]:
                        continue                           # (the port's middle: taken out)
                    pt = self.port_point(side, ci, ri, thick(ri))
                    w = self.port_weights(side, ci, ri)
                    ids[(ri, ci)] = m.v(pt, w)
                    port_ids[(side, ri, ci)] = ids[(ri, ci)]
                    continue
                pt = self.torso_point(ri, ci, thick(ri))
                ids[(ri, ci)] = m.v(pt, self.torso_weights(ri, ci, pt))
        for ri in range(R - 1):
            for ci in range(C):
                c2 = (ci + 1) % C
                quad = [(ri, ci), (ri, c2), (ri + 1, c2), (ri + 1, ci)]
                if any(q not in ids for q in quad):
                    continue
                skip = False
                for side in PORT:
                    cs = PORT[side]
                    if self.rows[ri] in ("armpit", "upper") and {ci, c2} <= set(cs):
                        skip = True
                if skip:
                    continue
                y = (m.P[ids[(ri, ci)]][1] + m.P[ids[(ri + 1, ci)]][1]) / 2
                col = self.tzone(ri + .5)[0]
                if belt and self.rows[ri] == belt[0]:
                    col = belt[1]
                m.f([ids[q] for q in quad], col, inside=np.array([0, y, self.cz(y)]))
        # the belt: the band's rows pushed out a little
        if belt:
            for ri in range(R):
                if self.rows[ri] in (belt[0], self.rows[self.rows.index(belt[0]) + 1]):
                    for ci in range(C):
                        if (ri, ci) in ids:
                            q = m.P[ids[(ri, ci)]]
                            c = np.array([0, q[1], self.cz(q[1])])
                            m.P[ids[(ri, ci)]] = q + unit(q - c) * (.012 if ("skirt" in o["extra"] or "faulds" in o["extra"]) else .004)
        for side in ("Left", "Right"):
            cs = PORT[side]
            t_, m_, b_ = (self.rows.index(n) for n in ("clav", "upper", "armpit"))
            loop = [port_ids[(side, t_, cs[1])], port_ids[(side, t_, cs[0])], port_ids[(side, m_, cs[0])], port_ids[(side, b_, cs[0])],
                    port_ids[(side, b_, cs[1])], port_ids[(side, b_, cs[2])], port_ids[(side, m_, cs[2])], port_ids[(side, t_, cs[2])]]
            self.arm(m, side, loop)
        # the legs, from the bottom row and the crotch
        bot = [ids[(0, ci)] for ci in range(C)]
        cr = np.array([0, self.row_y("crotch") - .018, self.cz(self.row_y("crotch")) - .004])
        mid = m.v(cr, {"Hips": .6, "LeftUpLeg": .2, "RightUpLeg": .2})
        left_loop = [bot[c] for c in range(0, 9)] + [mid]
        right_loop = [bot[c] for c in range(8, 16)] + [bot[0], mid]
        self.leg(m, "Left", left_loop)
        self.leg(m, "Right", right_loop)
        for side in ("Left", "Right"):
            self.foot(m, side)
            self.hand(m, side)
        for ex in o["extra"]:
            getattr(self, "x_" + ex)(m)
        orient(m)
        return subdivide(m) if subdivide_once else m

    def torso_weights(self, ri, ci, pt):
        w = dict(self.spine_w(pt[1]))
        name = self.rows[ri]
        if name == "neck":
            w = {"Spine": .55, "neck": .45}
        elif name == "trap":
            w = {"Spine": .85, "neck": .15}
        # the shoulder bones over the upper chest and back near the arm
        for side, sg in (("Left", 1), ("Right", -1)):
            S = self.p(f"{side}Arm")
            d = np.linalg.norm((pt - S) * np.array([1, 1.2, 1]))
            ru = ri - self.rows.index("armpit")
            if sg * pt[0] > 0 and ru >= -1:
                k = (1 - smoothstep(.06, .19, d)) * (.45 if ru >= 1 else .34)
                if k > 0:
                    w = {n: x * (1 - k) for n, x in w.items()}
                    w[f"{side}Shoulder"] = w.get(f"{side}Shoulder", 0) + k * .6
                    w[f"{side}Arm"] = w.get(f"{side}Arm", 0) + k * .4
        if ri <= 1:
            for side, sg in (("Left", 1), ("Right", -1)):
                if sg * pt[0] > .02:
                    k = .25 if ri == 0 else .08
                    w = {n: x * (1 - k) for n, x in w.items()}
                    w[f"{side}UpLeg"] = w.get(f"{side}UpLeg", 0) + k
        return w

    def port_weights(self, side, ci, ri):
        j = PORT[side].index(ci)
        if self.rows[ri] == "clav":
            return {f"{side}Arm": .66 if j == 1 else .5, f"{side}Shoulder": .34 if j == 1 else .38, "Spine": 0 if j == 1 else .12}
        if self.rows[ri] == "upper":
            return {f"{side}Arm": .52, f"{side}Shoulder": .2, "Spine": .28}
        # (round 2: the armpit's back fold goes more with the arm, so a raised arm doesn't fold the back's skin over itself there)
        return {f"{side}Arm": [.40, .42, .48][j], f"{side}Shoulder": [.12, .08, .16][j], "Spine": [.48, .50, .36][j]}

    def ring(self, m, c, l, f, rl, rf, angles, w, n_off=0.0):
        """Vertices of a ring round centre c in the plane (l, f) at the given angles (radians from l toward f)."""
        out = []
        for a in angles:
            ca, sa = np.cos(a), np.sin(a)
            r = 1.0 / np.sqrt((ca / (rl + n_off)) ** 2 + (sa / (rf + n_off)) ** 2)
            out.append(m.v(c + r * (ca * l + sa * f), w))
        return out

    def loft(self, m, a, b, color, inside):
        n = len(a)
        for k in range(n):
            m.f([a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]], color, inside=inside)

    def arm(self, m, side, loop):
        S, u, f, lat = self.arm_frame(side)
        E, Wr = self.p(f"{side}ForeArm"), self.p(f"{side}Hand")
        angles = []
        for i in loop:
            q = m.P[i] - S
            q = q - np.dot(q, u) * u
            angles.append(np.arctan2(np.dot(q, f), np.dot(q, lat)))
        angles = np.unwrap(angles)
        o, ra, va = self.o, self.ra, self.va
        swell = (self.k["swell"] - 1) + (1 - .82 if self.female else 0) * -1 * 0
        tap = va["taper"] * (.8 if self.female else 1.0)
        prev = loop
        prev_s = 0.0
        u2 = unit(Wr - E)
        f2 = unit(np.array([0, 0, 1.0]) - u2[2] * u2)
        sg = 1 if side == "Left" else -1
        lat2 = unit(-sg * np.cross(u2, f2))
        stations = list(ARM)
        # hems: two rings where the arm's zones change thickness
        for s0, cc, tt in o["arm"][1:]:
            part, where = ("U", s0) if s0 <= 1 else ("L", s0 - 1)
            stations += [(part, where - .025, None, None, None, None), (part, where + .02, None, None, None, None)]
        stations.sort(key=lambda t: (0 if t[0] == "U" else 1, t[1]))
        for part, where, kl, kf, sw, w in stations:
            if kl is None:                      # (a hem: the radii and weights of the rings round it)
                kl, kf, sw, w = self._arm_interp(part, where)
            s = where if part == "U" else 1 + where
            col, th = zone(o["arm"], (s + prev_s) / 2)
            _, th_here = zone(o["arm"], s)
            hem = any(abs(s - (s0 - .025)) < 1e-6 and zone(o["arm"], s0 - .03)[1] > .003 for s0, _, _ in o["arm"][1:])
            if part == "U":
                c = S + (E - S) * where
                L, Fv = lat, f
                if where < .3:
                    c = c + lat * (ra * .12 * va["deltoid"] + va["out"] * .35)
            else:
                c = E + (Wr - E) * where
                L, Fv = lat2, f2
            k = 1 + ((kl + kf) / 2 - 1) * tap
            g = 1 + (self.k["swell"] - 1) * sw
            rl = ra * (1 + (kl - 1) * tap) * g * (va["deltoid"] if part == "U" and where < .3 else 1)
            rf = ra * (1 + (kf - 1) * tap) * g * (va["deltoid"] if part == "U" and where < .3 else 1)
            th_use = th_here + (.004 if hem else 0) if hem else th_here
            ww = {f"{side}{n}" if n not in ("Hips",) else n: x for n, x in w.items()}
            ring = self.ring(m, c, L, Fv, rl, rf, angles, ww, th_use)
            self.loft(m, prev, ring, col, inside=c)
            prev, prev_s = ring, s
        self._wrist = getattr(self, "_wrist", {})
        self._wrist[side] = (prev, angles, lat2, f2, u2)

    def _arm_interp(self, part, where):
        rows = [t for t in ARM if t[0] == part]
        xs = [t[1] for t in rows]
        if part == "U":
            xs, rows = [0.0] + xs, [rows[0]] + rows
        kl = float(np.interp(where, xs, [t[2] for t in rows]))
        kf = float(np.interp(where, xs, [t[3] for t in rows]))
        sw = float(np.interp(where, xs, [t[4] for t in rows]))
        near = min(rows, key=lambda t: abs(t[1] - where))
        return kl, kf, sw, near[5]

    def leg(self, m, side, loop):
        A, K, Fo = self.p(f"{side}UpLeg"), self.p(f"{side}Leg"), self.p(f"{side}Foot")
        u = unit(K - A)
        f = unit(np.array([0, 0, 1.0]) - u[2] * u)
        sg = 1 if side == "Left" else -1
        lat = unit(-sg * np.cross(u, f))
        angles = []
        for i in loop:
            q = m.P[i] - A
            q = q - np.dot(q, u) * u
            angles.append(np.arctan2(np.dot(q, f), np.dot(q, lat)))
        angles = np.unwrap(angles)
        o = self.o
        u2 = unit(Fo - K)
        f2 = unit(np.array([0, 0, 1.0]) - u2[2] * u2)
        lat2 = unit(-sg * np.cross(u2, f2))
        stations = list(LEG)
        for s0, cc, tt in o["leg"][1:]:
            part, where = ("T", s0) if s0 <= 1 else ("S", s0 - 1)
            stations += [(part, where - .02, None, None, None, None), (part, where + .015, None, None, None, None)]
        stations.sort(key=lambda t: (0 if t[0] == "T" else 1, t[1]))
        prev, prev_s = loop, 0.0
        for part, where, kl, kf, sw, w in stations:
            if kl is None:
                rows = [t for t in LEG if t[0] == part]
                xs = [t[1] for t in rows]
                kl = float(np.interp(where, xs, [t[2] for t in rows]))
                kf = float(np.interp(where, xs, [t[3] for t in rows]))
                sw = float(np.interp(where, xs, [t[4] for t in rows]))
                w = min(rows, key=lambda t: abs(t[1] - where))[5]
            s = where if part == "T" else 1 + where
            col, _ = zone(o["leg"], (s + prev_s) / 2)
            _, th = zone(o["leg"], s)
            hem = any(abs(s - (s0 - .02)) < 1e-6 and zone(o["leg"], s0 - .03)[1] > .003 for s0, _, _ in o["leg"][1:])
            if part == "T":
                c, L, Fv = A + (K - A) * where, lat, f
                if where < .2:
                    c = c + lat * .012 + np.array([0, 0, -.006])
            else:
                c, L, Fv = K + (Fo - K) * where, lat2, f2
                if .15 < where < .5:
                    c = c - f2 * .008               # (the calf behind the shin)
            g = 1 + (self.k["swell"] - 1) * sw * .7
            fem = (1.06 if part == "T" and where < .5 else 1.0) if self.female else 1.0
            rl, rf = self.rl * kl * g * fem, self.rl * kf * g * fem
            ww = {f"{side}{n}" if n != "Hips" else n: x for n, x in w.items()}
            ring = self.ring(m, c, L, Fv, rl, rf, angles, ww, th + (.004 if hem else 0))
            self.loft(m, prev, ring, col, inside=c)
            prev, prev_s = ring, s

    def foot(self, m, side):
        """A closed foot (or shoe) from heel to toe, the leg's ankle inside its top."""
        Fo = self.p(f"{side}Foot")
        toe = self.p(f"{side}Toe_end")
        sg = 1 if side == "Left" else -1
        o = self.o
        col = o["foot"]
        shoe = col != SKIN
        g = 1.0 + (.012 if shoe else 0)
        fem = .92 if self.female else 1.0
        x0 = Fo[0] + sg * .004
        z0, z1 = Fo[2] - .062 * fem, toe[2] + (.03 if shoe else .02)
        # rings in planes across the foot: (z share, half width, top, bottom)
        top_ankle = Fo[1] + (.03 if shoe else .018)
        secs = [(0.0, .022, .05, .012), (.08, .034, top_ankle - .01, .0), (.25, .036, top_ankle, .0), (.45, .040, .072, 0.0), (.70, .044, .048, 0.0),
                (.88, .041, .036, .0), (1.0, .028, .026, .006)]
        rings = []
        for t, hw, top, bot in secs:
            z = z0 + (z1 - z0) * t
            xc = x0 + sg * .012 * t
            hw = hw * g * fem
            top, bot = top * (1.0 if t > .3 else 1.0), bot
            yc, hh = (top + bot) / 2, (top - bot) / 2
            pts = []
            for a in np.radians([90, 45, 0, -45, -90, -135, 180, 135]):
                ca, sa = np.cos(a), np.sin(a)
                r = 1.0 / ((abs(ca) ** 3 + abs(sa) ** 3) ** (1 / 3))
                pts.append(np.array([xc + sg * hw * ca * r, max(0.0, yc + hh * sa * r), z]))
            w = {f"{side}Foot": 1.0} if t > .2 else {f"{side}Foot": .9, f"{side}Leg": .1}
            rings.append([m.v(p, w) for p in pts])
        inside = np.array([x0, .03, (z0 + z1) / 2])
        for a, b in zip(rings, rings[1:]):
            for k in range(8):
                y = m.P[a[k]][1]
                cc = o["sole"] if (o["sole"] and y < .008 and m.P[a[(k + 1) % 8]][1] < .008) else col
                m.f([a[k], a[(k + 1) % 8], b[(k + 1) % 8], b[k]], cc, inside=np.array([x0, m.P[a[k]][1] * 0 + .03, m.P[a[k]][2]]))
        m.f(rings[0], col, inside=inside)
        m.f(rings[-1], col, inside=inside)

    def grip(self, side):
        """Where the engine puts a held item's handle: the point a little past the wrist along the forearm, and the hand bone's axis that
        points most to the front at rest (render/model.rs: `HandBone::thumb`)."""
        W, E = self.p(f"{side}Hand"), self.p(f"{side}ForeArm")
        along = unit(W - E)
        G = W + along * .07 * self.H / 1.7
        rot = self.rig.world()[self.rig.idx[f"{side}Hand"]][:3, :3]
        axes = [np.array(a, float) for a in ([1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1])]
        across = [a for a in axes if abs(np.dot(unit(rot @ a), along)) < .7]
        t = max(across, key=lambda a: unit(rot @ a)[2])
        return G, unit(rot @ t), along

    def hand(self, m, side):
        """The hand (round 2): a palm with thickness, a heel and the thumb's pad, as wide as the wrist and a half; the thumb grown out of
        the palm's side and laid over the fingers on the palm's side; four fingers side by side with a knuckle row (or the index apart and
        the other three as one grooved block), curled round the handle the engine puts a little past the wrist. Its own closed piece,
        set into the forearm's end (which is closed)."""
        wrist, angles, lat2, f2, u2 = self._wrist[side]
        G, t3, along = self.grip(side)
        W = self.p(f"{side}Hand")
        o = self.o
        col = o["hand"]
        # the forearm's end: closed (the hand is set into it)
        ac, _ = zone(o["arm"], 2.0)
        wc = np.mean([m.P[i] for i in wrist], axis=0)
        inner = [m.v(wc + (np.array(m.P[i]) - wc) * .55 + u2 * .014, dict(zip(self.joints, m.W[i]))) for i in wrist]
        self.loft(m, list(wrist), inner, ac, inside=wc)
        m.f(inner, ac, inside=wc - u2 * .03)
        hk = HANDS.get(self.hand_kind, HANDS["four"])
        sc = HAND * (self.H / 1.76) * (.92 if self.female else 1.0) * (1 + (self.k["limb"] - 1) * .4)
        glove = .004 if col != SKIN else 0.0
        p3 = unit(along - np.dot(along, t3) * t3)
        q3 = unit(lat2 - np.dot(lat2, t3) * t3 - np.dot(lat2, p3) * p3)
        H = lambda p, q, t: G + p * p3 + q * q3 + t * t3          # noqa: E731  (absolute: p distal, q dorsal, t the thumb's side)
        dG = float(np.dot(G - W, p3))
        hw = {f"{side}Hand": 1.0}
        # the fingers' circle round the handle (in p, q): the knuckles at 45 degrees from the back of the hand
        th_f = .0185 * sc + glove * 2                 # (a finger's thickness)
        rc = GRIP_R + th_f / 2 + .0012
        th0 = np.radians(44)
        knuck_p, knuck_q = rc * np.sin(th0), rc * np.cos(th0)
        # the palm: rounded rings from inside the forearm to the knuckles (p, centre q, half thickness, half width, heel, thenar)
        ws = sc / 1.08
        rows = [(-dG - .022, .0, .019, .025, 0, 0), (-dG + .002, .003, .0205, .0285, 0, 0), (-dG + .022, .009, .019, .036, .004, .007), (-dG * .45, .016, .016, .038, .004, .011),
                (-.014, .022, .0135, .040, .002, .007), (.004, .023, .0115, .041, 0, .002), (knuck_p + .004, knuck_q + .003, .0105, .039, 0, 0)]
        ring_n = 12
        prev = None
        for k, (p, qc, hq, ht, heel, then) in enumerate(rows):
            hq, ht = hq * ws + glove, ht * ws + glove
            ring = []
            for j in range(ring_n):
                a = 2 * np.pi * j / ring_n
                ca, sa = np.cos(a), np.sin(a)
                e = 2.6
                r = 1.0 / ((abs(ca) ** e + abs(sa) ** e) ** (1 / e))
                qq, tt = hq * ca * r, ht * sa * r
                if ca < 0:                       # (the palm's side: the heel, and the thumb's pad toward the thumb)
                    qq -= (heel + then * max(0.0, sa) ** 1.5) * (-ca) * ws
                if k == len(rows) - 1 and ca > .3:
                    qq += .002                   # (the knuckle row rises a little)
                ring.append(m.v(H(p, qc + qq, tt), {f"{side}Hand": .7, f"{side}ForeArm": .3} if k == 0 else hw))
            if prev is not None:
                self.loft(m, prev, ring, col, inside=H(p, qc, 0))
            else:
                m.f(ring[::-1], col, inside=H(p + .02, qc, 0))
            prev = ring
        m.f(prev, col, inside=H(rows[-1][0] - .02, rows[-1][1], 0))
        # the fingers: (t, lengths of the three bones, width) index first; they lie side by side
        fw = .0215 * ws
        fingers = [(.0305, (.041, .025, .018), 1.0), (.0095, (.045, .028, .019), 1.04), (-.0115, (.042, .026, .018), .97), (-.031, (.033, .020, .016), .86)]
        if hk["block"]:
            ts = [f[0] for f in fingers[1:]]
            fingers = [fingers[0], (float(np.mean(ts)), (.043, .026, .018), 2.87, [(ts[0] + ts[1]) / 2 - np.mean(ts), (ts[1] + ts[2]) / 2 - np.mean(ts)])]
        for fdef in fingers:
            t, lens, wk = fdef[0], fdef[1], fdef[2]
            grooves = fdef[3] if len(fdef) > 3 else []
            t = t * ws
            lens = [x * sc for x in lens]
            ang = th0
            # the path: from inside the palm, the knuckle, then round the handle bone by bone
            def at(an, r=rc):
                return np.array([r * np.sin(an), r * np.cos(an)])
            pts = [np.array([knuck_p - .016, knuck_q + .004]), at(th0, rc + .001)]
            widths = [fw * wk * .98, fw * wk * 1.04]
            thick = [th_f * 1.05, th_f * 1.12]
            ups = [np.array([.2, 1.0]), at(th0) / rc]
            for kk, L in enumerate(lens):
                da = L / rc * (.97 if kk < 2 else .9)
                mid = ang + da / 2
                ang = ang + da
                pts.append(at(mid, rc + .0006))
                ups.append(at(mid) / rc)
                widths.append(fw * wk * (.98 - .04 * kk))
                thick.append(th_f * (.98 - .05 * kk))
                pts.append(at(ang, rc + (.0012 if kk < 2 else -.0005)))
                ups.append(at(ang) / rc)
                widths.append(fw * wk * (1.0 - .05 * kk) * (.82 if kk == 2 else 1.0))
                thick.append(th_f * (1.0 - .06 * kk) * (.8 if kk == 2 else 1.0))
            P3 = [H(pp[0], pp[1], t) for pp in pts]
            U3 = [unit(u[0] * p3 + u[1] * q3) for u in ups]
            self.ptube(m, P3, U3, t3, widths, thick, [g * ws for g in grooves], col, hw)
        # the thumb: out of the palm's thumb side by its pad, forward and round the handle on the palm's side, over the index's middle
        tsc = sc / 1.08
        tp = [(-dG * .62, .010, .020), (-dG * .42, -.004, .033), (-.020, -.022, .037), (.000, -.036, .031), (.013, -.042 - .001, .018)]
        tp = [H(p * tsc, q - (th_f - .0185) - glove, t * tsc) for p, q, t in tp]
        trs = [.0165, .0158, .0124, .0110, .0094]
        U = [unit(q3 * -1 + t3 * .4)] * len(tp)
        self.ptube(m, tp, U, None, [2 * (r * tsc + glove) for r in trs], [2 * (r * tsc + glove) * .9 for r in trs], [], col, hw, n=8)
        if self.handle:
            self.tube(m, [G - t3 * .12, G + t3 * .16], [GRIP_R, GRIP_R], q3, "#7a5a3a", hw, sides=8)

    def ptube(self, m, pts, ups, across, widths, thick, grooves, color, w, n=None):
        """A closed tube of rounded-box rings along points: thickness along each point's `ups`, width across it (along `across` where
        given); `grooves`: offsets across where the top and the bottom are pressed in (fingers grown together as one block)."""
        pts = [np.asarray(p, float) for p in pts]
        rings = []
        for i, (c, uu) in enumerate(zip(pts, ups)):
            d = unit(pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)])
            a = unit(uu - np.dot(uu, d) * d)
            b = unit(np.cross(d, a)) if across is None else unit(across - np.dot(across, d) * d - np.dot(across, a) * a)
            hw_, ht_ = widths[i] / 2, thick[i] / 2
            xs = sorted(set([-.62, 0.0, .62] if not grooves else [-.8, -.45, .45, .8] + [g / hw_ for g in grooves] + [g / hw_ + dd for g in grooves for dd in (-.17, .17)]))
            top = []
            for x in xs:
                e = 2.4
                y = (1 - min(abs(x), .999) ** e) ** (1 / e)
                dent = any(abs(x - g / hw_) < 1e-6 for g in grooves)
                top.append((x, y * (.72 if dent else 1.0)))
            prof = [(1.0, 0.0)] + [(x, y) for x, y in reversed(top)] + [(-1.0, 0.0)] + [(x, -y) for x, y in top]
            ring = [m.v(c + b * x * hw_ + a * y * ht_, w) for x, y in prof]
            rings.append(ring)
        k = len(rings[0])
        for ra, rb, c in zip(rings, rings[1:], pts):
            for j in range(k):
                m.f([ra[j], ra[(j + 1) % k], rb[(j + 1) % k], rb[j]], color, inside=c)
        tip = m.v(pts[-1] + unit(pts[-1] - pts[-2]) * min(widths[-1], thick[-1]) * .35, w)
        base = m.v(pts[0] - unit(pts[1] - pts[0]) * min(widths[0], thick[0]) * .35, w)
        for j in range(k):
            m.f([rings[-1][j], rings[-1][(j + 1) % k], tip], color, inside=pts[-1])
            m.f([rings[0][j], rings[0][(j + 1) % k], base], color, inside=pts[0])

    def tube(self, m, pts, radii, up, color, w, sides=6, wide=0.0):
        """A closed tube along points (each ring across the path, `up` its reference), capped at both ends; `wide`: stretched along `up`
        (a mitten's fingers as one)."""
        pts = [np.asarray(p, float) for p in pts]
        rings = []
        for i, (c, r) in enumerate(zip(pts, radii)):
            d = unit(pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)])
            a = unit(up - np.dot(up, d) * d)
            b = np.cross(d, a)
            ring = []
            for k in range(sides):
                ang = 2 * np.pi * k / sides
                ring.append(m.v(c + (r + wide / 2) * np.cos(ang) * a + r * np.sin(ang) * b, w))
            rings.append(ring)
        for a, b in zip(rings, rings[1:]):
            for k in range(sides):
                c = (np.array(m.P[a[k]]) + np.array(m.P[b[k]])) / 2
                m.f([a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]], color, inside=(pts[0] * 0 + np.mean([m.P[x] for x in a + b], axis=0)))
        tip = m.v(pts[-1] + unit(pts[-1] - pts[-2]) * radii[-1] * .8, w)
        base = m.v(pts[0] - unit(pts[1] - pts[0]) * radii[0] * .8, w)
        for k in range(sides):
            m.f([rings[-1][k], rings[-1][(k + 1) % sides], tip], color, inside=pts[-1])
            m.f([rings[0][k], rings[0][(k + 1) % sides], base], color, inside=pts[0])

    # --- outfit pieces
    def x_pauldrons(self, m):
        """Plate on the shoulders: a dome over each cap, its rim standing off the arm."""
        for side in ("Left", "Right"):
            S, u, f, lat = self.arm_frame(side)
            sg = 1 if side == "Left" else -1
            c = S + np.array([0, .012, 0]) + lat * (.012 + self.va["out"] * .8)
            up = unit(np.array([sg * .55, 1.0, 0]))
            fr = np.array([0, 0, 1.0])
            fr = unit(fr - np.dot(fr, up) * up)
            sd = np.cross(up, fr)
            w = {f"{side}Arm": .7, f"{side}Shoulder": .3}
            rad = (.074 if not self.female else .066) * self.k["shoulder"] ** .5 * (1 + (self.k["limb"] - 1) * .5) * self.va["deltoid"]
            rings = []
            for lvl, (hgt, rr) in enumerate([(1.0, .15), (.85, .6), (.55, .9), (.2, 1.02), (-.15, 1.06)]):
                ring = []
                for k in range(10):
                    a = 2 * np.pi * k / 10
                    ring.append(m.v(c + up * hgt * rad * .7 + rad * rr * (np.cos(a) * fr * 1.05 + np.sin(a) * sd), w))
                rings.append(ring)
            for a, b in zip(rings, rings[1:]):
                for k in range(10):
                    m.f([a[k], a[(k + 1) % 10], b[(k + 1) % 10], b[k]], F.METAL, inside=c - up * .05)
            top = m.v(c + up * rad * .74, w)
            for k in range(10):
                m.f([rings[0][k], rings[0][(k + 1) % 10], top], F.METAL, inside=c - up * .05)
            # the rim's underside, a thin lip back to the arm
            inner = [m.v(c + up * (-.15) * rad * .7 + rad * .9 * (np.cos(2 * np.pi * k / 10) * fr * 1.05 + np.sin(2 * np.pi * k / 10) * sd), w) for k in range(10)]
            for k in range(10):
                m.f([rings[-1][k], rings[-1][(k + 1) % 10], inner[(k + 1) % 10], inner[k]], F.METAL_DARK, inside=c - up * .2)

    def x_faulds(self, m):
        """Plate's skirt of bands from the waist over the hips."""
        self._skirt(m, top=self.row_y("belt") - .002, bottom=self.p("LeftUpLeg")[1] - .11, flare=.024, colors=(F.METAL, F.METAL_DARK), bands=4, off=.010)

    def x_skirt(self, m):
        self._skirt(m, top=self.row_y("belt") - .002, bottom=self.p("LeftFoot")[1] + .01, flare=.11, colors=(CLOTH,), bands=6, off=.004, hem=F.TRIM)

    def _skirt(self, m, top, bottom, flare, colors, bands, off, hem=None):
        """A skirt round the hips: rings from `top` down to `bottom`, widening by `flare`; each ring's points follow the hips and, lower
        down, more and more the leg on their side (so a stride doesn't push a leg through it)."""
        n = 16
        rings = []
        ys = np.linspace(top, bottom, bands + 1)
        hipsec = self.section("hip")
        for i, y in enumerate(ys):
            f = (top - y) / max(top - bottom, 1e-6)
            ring = []
            for ci in range(n):
                th = 2 * np.pi * ci / n
                s, c = np.sin(th), np.cos(th)
                yy = min(y, top)
                rown = "belt_top" if f < .1 else "belt" if f < .3 else "hip"
                a, zf, zb = self.section(rown)
                a, zf, zb = max(a, hipsec[0]) + off + flare * f, (zf + off + flare * f * .8), (zb + off + flare * f * .9)
                x = a * np.sign(s) * abs(s) ** (2 / 2.2)
                z = (zf if c >= 0 else zb) * np.sign(c) * abs(c) ** (2 / 2.2) + (self.bumps("hip", th, yy) if c < 0 else 0)
                # (lower down the skirt follows the legs: the front and the back too, shared between the two legs)
                legw = min(.92, f * 1.25) * (.75 + .25 * abs(s) ** .5)
                wl = smoothstep(-.35, .35, s)
                w = {"Hips": 1 - legw, "LeftUpLeg": legw * wl, "RightUpLeg": legw * (1 - wl)}
                ring.append(m.v([x, yy, self.cz(top) + z], w))
            rings.append(ring)
        for i, (a, b) in enumerate(zip(rings, rings[1:])):
            col = colors[i % len(colors)]
            if hem and i == len(rings) - 2:
                col = hem
            for k in range(n):
                y = m.P[a[k]][1]
                m.f([a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]], col, inside=np.array([0, y, self.cz(y)]))
        # (the inside of the hem: a band turned in, so the skirt has a thickness where it ends)
        last = rings[-1]
        inner = []
        for k in last:
            q = np.array(m.P[k])
            c = np.array([0, q[1], self.cz(top)])
            inner.append(m.v(c + (q - c) * .93 + np.array([0, .012, 0]), dict(zip(self.joints, m.W[k])) if False else {"Hips": 1.0}))
        for k in range(n):
            m.f([last[k], last[(k + 1) % n], inner[(k + 1) % n], inner[k]], hem or colors[-1], inside=np.array([0, m.P[last[k]][1] + .1, self.cz(top)]))

    def x_sleeves(self, m):
        """A robe's wide sleeves: open tubes from above the elbow flaring to past the wrist, a trim at the end."""
        for side in ("Left", "Right"):
            S, E, Wr = self.p(f"{side}Arm"), self.p(f"{side}ForeArm"), self.p(f"{side}Hand")
            u2 = unit(Wr - E)
            f2 = unit(np.array([0, 0, 1.0]) - u2[2] * u2)
            sg = 1 if side == "Left" else -1
            lat2 = unit(-sg * np.cross(u2, f2))
            stations = [(-.1, 1.0, {"Arm": .7, "ForeArm": .3}), (.0, 1.04, {"Arm": .5, "ForeArm": .5}), (.35, 1.25, {"ForeArm": 1.0}), (.7, 1.55, {"ForeArm": 1.0}),
                        (.95, 1.8, {"ForeArm": .9, "Hand": .1}), (1.0, 1.82, {"ForeArm": .9, "Hand": .1})]
            angles = np.linspace(0, 2 * np.pi, 11)[:-1]
            rings = []
            for k, (t, s, w) in enumerate(stations):
                c = E + (Wr - E) * t
                c = c - unit(np.array([0, 1.0, 0])) * .02 * max(0, t - .3)          # (the cloth hangs down)
                r = self.ra * .9 * s + .008
                rings.append([m.v(c + r * (np.cos(a) * lat2 + np.sin(a) * f2) - np.array([0, .018 * max(0, t - .4) * (1 - np.cos(a)) * 0, 0]),
                                  {f"{side}{n}": x for n, x in w.items()}) for a in angles])
            for i, (a, b) in enumerate(zip(rings, rings[1:])):
                col = F.TRIM if i == len(rings) - 2 else CLOTH
                for k in range(10):
                    m.f([a[k], a[(k + 1) % 10], b[(k + 1) % 10], b[k]], col, inside=E + (Wr - E) * stations[i][0])
            last = rings[-1]
            c = E + (Wr - E) * 1.0
            inner = [m.v(c + (np.array(m.P[k]) - c) * .88 - u2 * .01, {f"{side}ForeArm": .9, f"{side}Hand": .1}) for k in last]
            for k in range(10):
                m.f([last[k], last[(k + 1) % 10], inner[(k + 1) % 10], inner[k]], F.TRIM, inside=c + u2 * .1)

    # --- writing
    def export(self, path, ao=None, subdivide_once=True):
        """Writes the body as a `.glb` on the build's skeleton: a primitive per colour, normals smooth across colours, `ao` (per vertex,
        0..1) as COLOR_0 when given. Returns its counts."""
        m = self.mesh(subdivide_once)
        return write_mesh(m, self.rig, path, ao)


def write_mesh(m, rig, path, ao=None):
    P = np.array(m.P, float)
    W = np.array(m.W, float)
    T, TC = triangles(m)
    N = vertex_normals(P, T)
    world = rig.world()
    out = Bin()
    ibm = np.array([np.linalg.inv(world[n]).T.flatten() for n in rig.joints], np.float32)
    ibm_acc = out.add(ibm, "MAT4", 5126)
    prims, mats = [], []
    nv = nt = 0
    for color in sorted(set(TC)):
        tri = T[[i for i, c in enumerate(TC) if c == color]]
        used = np.unique(tri)
        remap = {v: i for i, v in enumerate(used)}
        idx = np.vectorize(remap.get)(tri).reshape(-1)
        jw = np.argsort(-W[used], axis=1)[:, :4]
        wt = np.take_along_axis(W[used], jw, axis=1)
        wt = wt / np.maximum(wt.sum(1, keepdims=True), 1e-9)
        q = np.round(wt * 255).astype(np.int32)
        q[np.arange(len(q)), q.argmax(1)] += 255 - q.sum(1)
        attrs = {"POSITION": out.add(P[used].astype(np.float32), "VEC3", 5126, 34962, True), "NORMAL": out.add(N[used].astype(np.float32), "VEC3", 5126, 34962),
                 "JOINTS_0": out.add(jw.astype(np.uint8), "VEC4", 5121, 34962)}
        acc = out.add(q.clip(0, 255).astype(np.uint8), "VEC4", 5121, 34962)
        out.accs[acc]["normalized"] = True
        attrs["WEIGHTS_0"] = acc
        if ao is not None:
            c = np.repeat(np.asarray(ao, float)[used][:, None], 3, axis=1)
            acc = out.add(np.round(np.c_[c, np.ones(len(c))].clip(0, 1) * 255).astype(np.uint8), "VEC4", 5121, 34962)
            out.accs[acc]["normalized"] = True
            attrs["COLOR_0"] = acc
        prims.append({"attributes": attrs, "indices": out.indices(idx.tolist(), len(used)), "material": len(mats)})
        rgb = kitlib.rgb(color)
        mats.append({"name": color, "pbrMetallicRoughness": {"baseColorFactor": [round(c / 255, 6) for c in rgb] + [1.0], "metallicFactor": 0.0, "roughnessFactor": 1.0}})
        nv += len(used)
        nt += len(tri)
    nodes = rig.json_nodes()
    nodes[rig.mesh_node].update(mesh=0, skin=0)
    doc = {"asset": {"version": "2.0", "generator": kitlib.GENERATOR + " (lowpoly study)"}, "scene": 0, "scenes": [{"nodes": rig.roots}], "nodes": nodes,
           "meshes": [{"primitives": prims}], "materials": mats, "skins": [{"joints": rig.joints, "inverseBindMatrices": ibm_acc}],
           "buffers": [{"byteLength": len(out.data)}], "bufferViews": out.views, "accessors": out.accs}
    write_glb(path, doc, out.data)
    return dict(vertices=int(nv), triangles=int(nt), bytes=os.path.getsize(path), colors=sorted(set(TC)))


if __name__ == "__main__":
    a = sys.argv[1:]
    out = a[0]
    b = Body(*a[1:5])
    print(json.dumps(b.export(out)))


def abducted(b, m, deg=90.0):
    """The body's vertices with both arms raised sideways by `deg` (the shoulder bones half as far): the pose the armpit's shade is baked
    in as well, so a fold that only the rest pose closes isn't baked dark."""
    P, Wt = np.array(m.P, float), np.array(m.W, float)
    out = np.zeros_like(P)
    for j, name in enumerate(b.joints):
        w = Wt[:, j:j + 1]
        if not w.any():
            continue
        side = "Left" if name.startswith("Left") else "Right" if name.startswith("Right") else None
        if side is None or not any(k in name for k in ("Shoulder", "Arm", "Hand")):
            out += w * P
            continue
        sg = 1 if side == "Left" else -1
        a = np.radians(deg * (.5 if name.endswith("Shoulder") else 1.0)) * sg
        S = b.p(f"{side}Arm")
        R = np.array([[np.cos(a), -np.sin(a), 0], [np.sin(a), np.cos(a), 0], [0, 0, 1.0]])
        out += w * ((P - S) @ R.T + S)
    return out


def armpit_mask(b, P):
    """How much a vertex is the armpit's (1 at its hollow, 0 a hand's breadth away)."""
    mk = np.zeros(len(P))
    for side, sg in (("Left", 1), ("Right", -1)):
        S = b.p(f"{side}Arm")
        c = S + np.array([-sg * .045, -.075, 0])
        d = np.linalg.norm((P - c) * np.array([1, .8, .9]), axis=1)
        mk = np.maximum(mk, np.array([1 - smoothstep(.05, .13, x) for x in d]))
    return mk
