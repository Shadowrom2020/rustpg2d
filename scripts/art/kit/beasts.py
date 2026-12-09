"""The kit's creatures as light meshes (lowbeast.py): one builder each, in the sculpts' units and on the joints `creatures.py` gave their
rig templates, so a creature keeps its size, its rig fit and its colours (`BEASTS`: file -> builder; a file not there stays a voxel
sculpt). A builder returns dict(m=the cage, want=joints, feature=(name, shades), rig=template)."""
import math

import numpy as np

import creatures as C
from lowbeast import Cage, X, Y, Z, blob, box, curve, horn, membrane, mirror, paint, shade, slab, tube, unit

EYE, WHITE, NOSE = C.EYE, C.WHITE, C.NOSE
CLAW, HORN = "#2a2420", "#e8e2cf"


def sides(want, name, p):
    want[f"{name}_L"] = (abs(p[0]), p[1], p[2])
    want[f"{name}_R"] = (-abs(p[0]), p[1], p[2])


def lerp(a, b, t):
    return np.asarray(a, float) * (1 - t) + np.asarray(b, float) * t


def radii(stations, k):
    """k values along keyed stations [(share, value)…] (linear)."""
    xs, ys = zip(*stations)
    return [float(np.interp(i / (k - 1), xs, ys)) for i in range(k)]


def path(pts, secs, k):
    """k points through `pts` (a smooth curve) and sections interpolated between the keyed `secs` (one per point)."""
    P = curve(pts, k)
    n = len(pts) - 1
    S = []
    for i in range(k):
        u = i / (k - 1) * n
        j = min(int(u), n - 1)
        t = u - j
        from lowbeast import _sec
        a, b = np.array(_sec(secs[j]), float), np.array(_sec(secs[j + 1]), float)
        S.append(tuple(a * (1 - t) + b * t))
    return P, S


def eye(m, c, r, out, color=EYE, ring_color=None):
    """An eye set into the head: a flattened round shape at `c` looking along `out` (half sunk)."""
    out = unit(out)
    blob(m, np.asarray(c, float) - out * r * .25, (r, r * .95, r * .55), color, n=6, k=3, axis=out, tag="eye")
    if ring_color:
        blob(m, np.asarray(c, float) - out * r * .5, (r * 1.35, r * 1.3, r * .5), ring_color, n=6, k=3, axis=out, tag="eye")


# ---------------------------------------------------------------- four legs
def quadruped(length, back, body, leg=2.5, spread=None, neck=(8, 40, 3.5), head=(5, 5, 6), snout=(7, 2.6, -10), ears=("up", 4), tail=(16, 2.2, -35), fur="#8a8478",
              belly=None, dark=None, paws=None, eye_color=EYE, nose=NOSE, k=1.0, feet="paw", tuck=.6, withers=0.0, tail_kind="thin", saddle=False, jaw=True,
              muzzle_light=False, claws=False, ear_in=None, mane=None, hock=1.0, neck_deep=1.0, skull=1.0, brow=0.0, thigh=1.0, nose_k=1.0, tail_color=None, body_wave=0.0, stripes_k=0):
    """A four-legged animal, the sizes as `creatures.quadruped` has them (so the joints and the size stay); then: feet (paw, hoof, pad,
    webbed), tuck (how high the belly rises to the loins, 0 a barrel), withers (the back raised over the shoulders), tail_kind (thin,
    bushy, tuft, hair, stub, flat), saddle (a darker back), muzzle_light, claws, mane (its colour: a horse's crest)."""
    length, back, leg = length * k, back * k, leg * k
    body = (body[0] * k, body[1] * k) + tuple(body[2:])
    spread = spread * k if spread is not None else None
    neck, head, snout = (neck[0] * k, neck[1], neck[2] * k), tuple(v * k for v in head), (snout[0] * k, snout[1] * k, snout[2])
    ears, tail = (ears[0], ears[1] * k), (tail[0] * k, tail[1] * k, tail[2])
    bw, bh = body[0], body[1]
    chest_k, rump_k = (body + (1.0, .9))[2:4]
    spread = spread if spread is not None else bw * .62
    yc = back - bh
    zf, zb = length / 2 - bw * .8, -length / 2 + bw * .8
    na = math.radians(neck[1])
    neck_a = np.array([0, yc + bh * .35, zf + bw * .3])
    neck_b = neck_a + neck[0] * np.array([0, math.sin(na), math.cos(na)])
    hc = neck_b + np.array([0, head[1] * .15, head[2] * .35])
    sa = math.radians(snout[2])
    sdir = np.array([0, math.sin(sa), math.cos(sa)])
    snout_a = hc + np.array([0, -head[1] * .25, head[2] * .5])
    snout_b = hc + np.array([0, -head[1] * .25, head[2] * .6]) + snout[0] * sdir
    ta = math.radians(tail[2])
    tail_a = np.array([0, yc + bh * .35, zb - bw * .7])
    tail_b = tail_a + tail[0] * np.array([0, math.sin(ta), -math.cos(ta)])
    belly, dark, paws = belly or shade(fur, 1.18), dark or shade(fur, .72), paws or fur
    m, legs = Cage(), Cage()
    want = {}
    # The legs (+x, then mirrored).
    rr, rc = bh * rump_k, bh * chest_k
    for zl, name in ((zf, "Front"), (zb, "Back")):
        knee_y = yc * .48
        hipj = (spread, yc - bh * .15, zl)
        lean = 0.0 if name == "Front" else -1.0
        knee = (spread, knee_y, zl + lean * leg * .9)
        ankle = (spread, leg + .5, zl + lean * leg * .2)
        sides(want, f"{name}Leg", hipj)
        sides(want, f"{name}Shin", knee)
        sides(want, f"{name}Paw", ankle)
        x = spread
        foot_h = {"hoof": leg * 1.0, "pad": leg * .6}.get(feet, leg * .7)
        if name == "Front":
            pts = [(x * .45, yc + bh * .3, zl + leg * .5), (x * .9, yc - bh * .45, zl - leg * .35), (x, yc - bh * .95, zl - leg * .25), (x, knee_y * .62, zl + leg * .05),
                   (x, foot_h + leg * .55, zl + leg * .1), (x, foot_h, zl + leg * .35)]
            secs = [(leg * .9, leg * 1.9, leg * 1.6), (leg * 1.15, leg * 1.7, leg * 1.4), (leg * 1.05, leg * 1.15, leg * 1.15), (leg * .8, leg * .8, leg * .8),
                    (leg * .75, leg * .78, leg * .78), (leg * .85, leg * .9, leg * .9)]
        else:
            hy = knee_y * .78 * hock
            pts = [(x * .45, yc + bh * .3, zl + leg * .2), (x * .88, yc - bh * .2, zl + leg * .9), (x, yc - bh * .85, zl + leg * 1.1), (x, hy + leg * .9, zl - leg * .55),
                   (x, hy, zl - leg * 1.05), (x, foot_h + leg * .55, zl - leg * .55), (x, foot_h, zl - leg * .3)]
            secs = [(leg * 1.0, leg * 2.5, leg * 2.1), (leg * 1.3, leg * 2.4, leg * 2.2), (leg * 1.1, leg * 1.4, leg * 1.3), (leg * .85, leg * .85, leg * .95),
                    (leg * .78, leg * .65, leg * .9), (leg * .72, leg * .76, leg * .76), (leg * .85, leg * .9, leg * .9)]
        secs = [tuple(v * (thigh if i < 3 else 1.0) for v in sc) for i, sc in enumerate(secs)]
        P, S = path(pts, secs, 8)
        tube(legs, P, S, fur, n=7, caps=("flat", None), hint=Z, tag=f"leg{name}")
        fz = P[-1][2]
        if feet == "hoof":
            tube(legs, [(x, foot_h + leg * .1, fz), (x, foot_h * .45, fz + leg * .12), (x, 0.0, fz + leg * .3)], [(leg * .9, leg * .95, leg * .9), (leg * 1.05, leg * 1.15, leg * 1.05), (leg * 1.15, leg * 1.3, leg * 1.15)],
                 paws, n=8, caps=("flat", "flat"), hint=Z, tag="foot")
        elif feet == "pad":
            tube(legs, [(x, foot_h + leg * .2, fz), (x, 0.0, fz + leg * .1)], [(leg * .95, leg * 1.0), (leg * 1.08, leg * 1.15)], paws, n=10, caps=("flat", "flat"), hint=Z, tag="foot")
        else:
            c = np.array([x, leg * .55, fz + leg * .55])
            blob(legs, c, (leg * .92, leg * .6, leg * 1.15), paws, n=6, k=4, axis=Z, up=Y, tag="foot")
            if claws:
                for dx in (-.55, 0, .55):
                    horn(legs, [c + (dx * leg, -leg * .1, leg * .9), c + (dx * leg * 1.1, -leg * .35, leg * 1.5), c + (dx * leg * 1.1, -leg * .55, leg * 1.75)], leg * .22, .04, CLAW, n=5)
    mirror(legs)
    m.merge(legs)
    # The body: from the rump to the brisket, the belly tucked up to the loins.
    zs = [zb - rr * 1.05, zb - rr * .7, zb, zb + (zf - zb) * .35, zb + (zf - zb) * .68, zf, zf + rc * .6, zf + rc * 1.0]
    ws = [.5, .86, 1.0, .86, .98, .94, .72, .42]
    tops = [.55, .92, 1.0, .9, .95, 1.0 + withers, .88 + withers * .6, .5]
    bots = [.5, .8, .86, .92 - tuck * .4, 1.08, 1.14, .95, .5]
    rads = [rr, rr, rr, (rr + rc) / 2, rc, rc, rc, rc]
    pts, secs = [], []
    for z, w, t, b, r in zip(zs, ws, tops, bots, rads):
        lift = (b - 1) * -.0
        pts.append((0, yc + (t - b) * r * .0 + lift, z))
        secs.append((bw * w * r / bh, r * t, r * b, 2.3, body_wave))
    if stripes_k:
        pts, secs = path(pts, secs, stripes_k)
    tube(m, pts, secs, fur, n=12, caps=("round", "round"), tag="body", rot=[(i % 2) * math.pi / 7 for i in range(len(pts))] if body_wave else None)
    # The neck: deep where it leaves the chest.
    nd = unit(neck_b - neck_a)
    npts = [neck_a - nd * neck[2] * .8, neck_a + nd * neck[0] * .35, neck_b - nd * neck[2] * .2, neck_b + nd * neck[2] * .4]
    nsec = [(neck[2] * 1.2, neck[2] * 1.45 * neck_deep, neck[2] * 1.6 * neck_deep), (neck[2] * .98, neck[2] * 1.15 * neck_deep, neck[2] * 1.25 * neck_deep), (neck[2] * .82, neck[2] * .95, neck[2] * .95),
            (neck[2] * .78, neck[2] * .85, neck[2] * .85)]
    P, S = path(npts, nsec, 5)
    tube(m, P, S, fur, n=9, caps=(None, "flat"), tag="neck")
    nup = unit(np.cross(nd, X))
    if mane:
        r = neck[2]
        mp = [neck_b + nup * r * .7 + nd * r * .6, neck_b + nup * r * .85 - nd * r * .2, lerp(neck_a, neck_b, .5) + nup * r * 1.05, neck_a + nup * r * 1.25, neck_a + nup * r * .9 - Z * r * .9]
        ms = [(r * .22, r * .3, r * .1), (r * .3, r * .55, r * .2), (r * .32, r * .62, r * .2), (r * .3, r * .5, r * .2), (r * .2, r * .15, r * .15)]
        P, S = path(mp, ms, 8)
        tube(m, P, S, mane, n=6, caps=("round", "round"), hint=nup, tag="mane")
    # The head: the skull, the muzzle to the nose, the lower jaw under it.
    hx, hy, hz = head
    fwd = unit(snout_b - hc)
    flat = unit(np.array([0, 0, 1.0]) * .5 + fwd)
    up = unit(np.cross(fwd, X) * -1) if abs(fwd @ X) < .9 else Y
    up = unit(Y - fwd * (Y @ fwd))
    sr = snout[1]
    stop = hc + flat * hz * .55 - up * hy * .05
    hpts = [hc - flat * hz * .95 + up * hy * .05, hc - flat * hz * .2 + up * hy * .06, stop, lerp(stop, snout_b, .55), snout_b]
    hsec = [(hx * .5, hy * .5, hy * .45), (hx * skull, hy * skull, hy * .8), (max(hx * .72, sr * 1.15), hy * .62 + brow, hy * .78), (sr * 1.08, sr * 1.0, sr * .75, 2.6), (sr * .9, sr * .82, sr * .55, 2.6)]
    P, S = path(hpts, hsec, 7)
    tube(m, P, S, fur, n=10, caps=("round", "round"), hint=up, tag="head")
    if jaw:
        ja = hc + flat * hz * .1 - up * hy * .5
        jb = snout_b - fwd * sr * .55 - up * sr * .62
        tube(m, [ja, lerp(ja, jb, .5), jb], [(hx * .55, hy * .35, hy * .35), (sr * .85, sr * .4, sr * .45), (sr * .6, sr * .3, sr * .3)], fur, n=8, caps=("flat", "round"), hint=up, tag="jaw")
    blob(m, snout_b + up * sr * .2 + fwd * sr * .2, (sr * .6 * nose_k, sr * .42 * nose_k, sr * .45 * nose_k), nose, n=8, k=3, axis=fwd, up=up, tag="nose")
    er = max(.8 * k, hx * .19)
    for sx in (1, -1):
        ec = hc + flat * hz * .42 + up * hy * .28 + X * sx * hx * .66
        eye(m, ec, er, unit(X * sx * .8 + flat * .8 + up * .1), eye_color)
    # Ears.
    kind, e = ears
    for sx in (1, -1):
        base = hc + np.array([sx * hx * .58, hy * .62, -hz * .2])
        if kind == "up":
            tip = base + np.array([sx * e * .25, e * 1.1, -e * .15])
            tube(m, [base - (0, e * .2, 0), lerp(base, tip, .45), tip], [(e * .42, e * .16, e * .16), (e * .32, e * .14, e * .12), (e * .06, e * .05, e * .05)], dark, n=6,
                 caps=("flat", "point"), hint=Z, tag="ear")
        elif kind == "round":
            c = base + np.array([sx * e * .15, e * .45, 0])
            blob(m, c, (e * .62, e * .62, e * .25), dark, n=8, k=3, axis=Z, up=Y, tag="ear")
        elif kind == "flop":
            a = base + np.array([sx * hx * .12, 0, 0])
            tip = a + np.array([sx * e * .45, -e * 1.05, e * .1])
            tube(m, [a, lerp(a, tip, .5), tip], [(e * .45, e * .14, e * .14), (e * .45, e * .12, e * .12), (e * .3, e * .1, e * .1)], dark, n=6, caps=("flat", "round"), hint=Z, tag="ear")
    # The tail.
    tk = tail_kind
    if tail[0] > 0 and tk != "none":
        mid = (tail_a + tail_b) / 2 + np.array([0, tail[0] * (.12 if tail[2] < 0 else .05), 0])
        tpts = [tail_a + np.array([0, 0, tail[1] * 1.2]), tail_a, mid, tail_b]
        r = tail[1]
        sec = dict(thin=[(r, r), (r, r), (r * .7, r * .7), (r * .2, r * .2)], bushy=[(r * .9, r * .9), (r * 1.1, r * 1.1), (r * 1.55, r * 1.6), (r * .5, r * .5)],
                   tuft=[(r, r), (r, r), (r * .55, r * .55), (r * .35, r * .35)], hair=[(r * .8, r * .9), (r * 1.15, r * 1.3), (r * 1.5, r * 1.35), (r * .9, r * .7)],
                   stub=[(r, r), (r, r), (r * .8, r * .8), (r * .5, r * .5)], flat=[(r * 1.2, r * .7), (r * 1.1, r * .7), (r * .85, r * .55), (r * .2, r * .2)])[tk]
        P, S = path(tpts, sec, 7)
        tube(m, P, S, tail_color or (mane if tk == "hair" and mane else fur), n=8, caps=(None, "point" if tk in ("thin", "flat") else "round"), tag="tail")
    q = dict(m=m, hc=hc, snout=snout_b, snout_a=snout_a, fwd=fwd, flat=flat, up=up, yc=yc, zf=zf, zb=zb, bw=bw, bh=bh, tail_a=tail_a, tail_b=tail_b, neck_a=neck_a,
             neck_b=neck_b, head=head, sr=sr, leg=leg, spread=spread, fur=fur, dark=dark, belly=belly, k=k, ear=ears)
    want.update(Hips=(0, yc, zb), Spine=(0, yc, (zf + zb) / 2), Neck=tuple(neck_a), Head=tuple(neck_b), Tail=tuple(tail_a), TailTip=tuple((tail_a + tail_b) / 2))
    q["want"] = want
    q["paint"] = []
    # Colour zones, laid on after the subdivision (`colour`): by where a face lies round its part (s: the sine of the angle, 1 on top).
    q["paint"].append((lambda a: a.s < -.42, belly, [fur], ("body",)))
    q["paint"].append((lambda a: a.s < -.2, belly, [fur], ("neck",)))
    q["paint"].append((lambda a: a.s < -.25, belly, [fur], ("head",)))
    q["paint"].append((lambda a: a.u > -1, belly, [fur], ("jaw",)))
    if saddle:
        q["paint"].append((lambda a: (a.s > .38) & (a.u > .06) & (a.u < .9), dark, [fur], ("body",)))
        q["paint"].append((lambda a: a.s > .45, dark, [fur], ("neck", "tail")))
    if muzzle_light:
        q["paint"].append((lambda a: (a.u > .5) & (a.s < -.05), belly, [fur], ("head",)))
    return q


def colour(q):
    """The subdivided cage, its colour zones laid on."""
    from lowbeast import finish
    m = finish(q["m"])
    for pred, c, on, tags in q.get("paint", []):
        paint(m, pred, c, on, tags)
    return m


def four(q, mirror_it=True):
    """A quadruped's cage mirrored (built on +x for its legs only: the rest is symmetric already)."""
    return q


def done(q, rig, feature):
    return dict(q=q, rig=rig, want=q["want"], feature=feature)


# ---------------------------------------------------------------- the animals
def wolf():
    fur, belly, dark = "#8d8a84", "#c9c5ba", "#5e5b58"
    q = quadruped(50, 36, (8, 9, 1.0, .85), leg=2.9, neck=(10, 42, 4.6), head=(6, 6, 6.5), snout=(9, 3, -12), ears=("up", 5), tail=(20, 2.8, -40), fur=fur, belly=belly, dark=dark,
                  tail_kind="bushy", saddle=True, muzzle_light=True, tuck=.8, neck_deep=1.25, skull=1.12, nose_k=1.4)
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def horse(wings=False, horn_=False):
    fur, dark, hoof = "#8a5a34", "#3a2a1c", "#2a2420"
    q = quadruped(72, 70, (12, 13.5, 1.0, 1.0), leg=4, neck=(24, 55, 7.2), head=(6.5, 7, 9), snout=(11, 4.8, -38), ears=("up", 4.5), tail=(34, 3.2, -72), fur=fur, belly=fur, dark=dark,
                  paws=hoof, feet="hoof", tuck=.15, withers=.12, tail_kind="hair", mane=dark, neck_deep=1.2, skull=1.15, thigh=1.3)
    m, hc = q["m"], q["hc"]
    if horn_:
        horn(m, [hc + (0, 5, 5), hc + (0, 11, 8), hc + (0, 17, 11)], 1.6, .1, "#f2d98a", n=6)
    if wings:
        folded(q, 1.3, "#e6e0d2", "#f4f0e6")
    return done(q, "rig_quadruped", ("fur", [fur, dark]))


def folded(q, k, arm, web):
    """Wings folded along the back: an arm from each shoulder up and back to the wrist, then to the tip; the feathers (or the skin) a
    shaped surface below it down to the flank."""
    m = q["m"]
    for sx in (1, -1):
        root = np.array([sx * 5 * k, q["yc"] + q["bh"] * .7, q["zf"] - 2 * k])
        elbow = root + np.array([sx * 7 * k, 14 * k, -6 * k])
        tip = elbow + np.array([sx * 3 * k, -4 * k, -26 * k])
        tube(m, curve([root, elbow, tip], 7), [(1.6 * k, 1.3 * k)] * 6 + [(.5 * k, .4 * k)], arm, n=6, caps=("flat", "point"), tag="wing")
        front = curve([root, elbow, tip], 5)
        low = np.array([sx * 7.5 * k, q["yc"] + 3.5 * k, q["zf"] - 5 * k])
        back = [lerp(low, tip - (0, 1.2 * k, -1.5 * k), t) - Y * 3 * k * math.sin(math.pi * t) for t in np.linspace(0, 1, 5)]
        for j in range(4):
            a0 = lerp(elbow, tip, .45 + j * .15)
            horn(m, [a0, a0 + (sx * .3 * k, -4 * k, -4.5 * k - j * k)], 1.1 * k, .25 * k, web, n=5, flat=.35)
        membrane(m, None, front, back, web, .9 * k, cols=5, tag="wing")

# ---------------------------------------------------------------- eight legs (and claws, and a sting)
def spider(body="#3a3038", mark="#8a2e3a", claws=False, sting=False, crab=False):
    """A spider (the joints as creatures.spider has them); with claws and a wide shell a crab, with claws and a sting a scorpion."""
    m = Cage()
    side = Cage()
    want = dict(Hips=(0, 15, -10), Spine=(0, 14, 0), Neck=(0, 13, 10), Head=(0, 12, 15), Tail=(0, 15, -16), TailTip=(0, 14, -21))
    dark = shade(body, .62)
    for k, zl in enumerate((14, 9, 4, -1)):
        root = np.array([5.0, 12, zl])
        knee = np.array([15 + k, 22.5 - k, zl + (6 - 4 * k)])
        foot = np.array([25 + k * 1.5, .3, zl + (12 - 8 * k)])
        mid = lerp(knee, foot, .45) + np.array([1.2, 1.0, 0])
        if crab:
            knee = knee + np.array([-2, -4, 0])
            mid = mid + np.array([-1, -2, 0])
        P, S = path([root, knee, mid, foot], [(1.9, 1.9), (1.45, 1.45), (1.05, 1.05), (.3, .3)], 9)
        tube(side, P, S, body, n=6, caps=("flat", "point"), tag="leg")
        if k in (0, 3):
            name = "Front" if k == 0 else "Back"
            sides(want, f"{name}Leg", (5, 12, zl))
            sides(want, f"{name}Shin", (15 + k, 21 - k, zl + (6 - 4 * k)))
            sides(want, f"{name}Paw", (25 + k * 1.5, 2, zl + (12 - 8 * k)))
    if claws:
        a, el, w = np.array([4.0, 11, 15]), np.array([10.0, 11, 21]), np.array([10.5, 10.5, 25.5])
        P, S = path([a, el, w], [(2.0, 2.0), (2.0, 1.8), (2.2, 2.0)], 5)
        tube(side, P, S, body, n=8, caps=("flat", None), tag="claw")
        blob(side, w + (0, 0, 1.4), (3.0, 2.3, 3.6), body, n=8, k=4, axis=Z, tag="claw")
        horn(side, [w + (-1.4, 0, 3.4), w + (-1.9, 0, 6.2), w + (-1.0, .1, 8.6)], 1.3, .1, body, n=6)
        horn(side, [w + (1.0, -.2, 3.4), w + (1.9, -.3, 6.0), w + (1.3, -.3, 8.2)], 1.1, .1, dark, n=6)
    mirror(side)
    m.merge(side)
    if crab:
        tube(m, [(0, 12.5, -11), (0, 13, -6), (0, 13.5, 3), (0, 13, 10), (0, 12.5, 13)], [(7, 2.5, 2.5, 2.4), (13, 4.5, 3.5, 2.4), (15, 5.5, 3.8, 2.4), (13, 4.5, 3.2, 2.4), (8, 2.5, 2.2, 2.4)],
             body, n=14, caps=("round", "round"), tag="body")
        for sx in (1, -1):
            tube(m, [(sx * 3, 15.5, 12), (sx * 3.4, 18.5, 13.5)], [(.55, .55), (.5, .5)], body, n=6, caps=("flat", "flat"))
            blob(m, (sx * 3.4, 19.2, 13.7), .95, EYE, n=6, k=3, axis=Y)
    else:
        tube(m, curve([(0, 13, -2), (0, 15, -8), (0, 16, -14), (0, 15, -21), (0, 13, -24)], 7), [(5, 4.5, 4), (9, 8.5, 7.5), (10.5, 9.5, 8.5), (9, 8, 7.5), (6, 5.5, 5), (3, 3, 3), (1, 1, 1)],
             body, n=12, caps=("flat", "round"), tag="abdomen")
        tube(m, [(0, 11.5, 1), (0, 12.5, 6), (0, 12.5, 10), (0, 11.5, 13)], [(4.5, 3.5, 3), (7, 5.5, 4.5), (6.5, 5, 4.5), (4.5, 3.5, 3)], body, n=12, caps=("round", None), tag="thorax")
        blob(m, (0, 11.3, 15), (4, 3.4, 3.6), body, n=10, k=4, tag="head")
        for sx in (1, -1):
            blob(m, (sx * 1.5, 12.8, 18.0), .95, "#d94040", n=6, k=3, axis=Z, tag="eye")
            blob(m, (sx * 3.0, 13.5, 16.9), .7, "#d94040", n=6, k=3, axis=unit((sx, .3, 1)), tag="eye")
            blob(m, (sx * 2.2, 14.6, 16.0), .55, "#d94040", n=6, k=3, axis=unit((sx * .4, 1, .6)), tag="eye")
            if not claws:
                horn(m, [(sx * 1.6, 9.8, 17.6), (sx * 1.5, 7.8, 19.2), (sx * 1.1, 5.8, 19.6)], 1.0, .1, "#1e181c", n=6)
                tube(m, curve([(sx * 3, 10.5, 16), (sx * 4.2, 9.5, 19.5), (sx * 4.0, 7, 21)], 5), [(.75, .75)] * 4 + [(.5, .5)], body, n=6, caps=("flat", "round"))
    if sting:
        pts = curve([(0, 15, -20), (0, 22, -26), (0, 29, -26), (0, 34, -20), (0, 32, -13)], 11)
        tube(m, pts, [(2.9 - .12 * i, 2.6 - .1 * i) for i in range(11)], body, n=8, caps=(None, "round"), tag="tail")
        blob(m, (0, 31.5, -12), (1.6, 1.6, 2.2), body, n=8, k=4, axis=unit((0, -.5, 1)))
        horn(m, [(0, 31, -11), (0, 28.6, -9.6), (0, 26.5, -9.4)], 1.0, .05, "#1e181c", n=6)
        want.update(Tail=(0, 16, -20), TailTip=(0, 30, -24))
    q = dict(m=m, want=want, paint=[])
    if not crab and not claws:
        q["paint"].append((lambda a: (a.s > .55) & (np.abs(a.c) < .35) & (a.u > .2) & (a.u < .85), mark, [body], ("abdomen",)))
    if crab:
        q["paint"].append((lambda a: a.s < -.2, shade(body, 1.3), [body], ("body",)))
    return done(q, "rig_quadruped", ("body", [body]))


# ---------------------------------------------------------------- what flies with its wings spread
def flyer(kind="bat"):
    """A flying animal upright in the air, its wings spread (the joints as creatures.flyer has them): a bat, a bird of prey, a wasp."""
    bat, wasp = kind == "bat", kind == "wasp"
    span = dict(bat=30, bird=34, wasp=19)[kind]
    body, wing = dict(bat=("#4a3a4a", "#6a4a5a"), bird=("#6e4a2e", "#553820"), wasp=("#e0b030", "#cfe0e8"))[kind]
    m, side = Cage(), Cage()
    yellow = "#e0a030"
    if wasp:
        tube(m, curve([(0, 15, 0), (0, 10, -1), (0, 5, -1.5), (0, 2.5, -2)], 6), [(2.6, 2.6), (3.6, 3.4), (3.6, 3.4), (2.8, 2.6), (1.6, 1.5), (.4, .4)], body, n=10, caps=("round", "point"), tag="abdomen")
        blob(m, (0, 18.5, 0), (3, 3.4, 2.8), body, n=10, k=5, axis=Y, tag="thorax")
        blob(m, (0, 23, 1), (3.2, 3, 2.8), body, n=10, k=4, axis=Z, tag="head")
    else:
        tube(m, curve([(0, 7, -.5), (0, 11, 0), (0, 16, .3), (0, 20, .6)], 6), [(2.4, 2.0), (3.8, 3.3), (4.2, 3.6), (3.8, 3.2), (3.0, 2.6), (2.4, 2.2)], body, n=10, caps=("round", None), tag="body")
        blob(m, (0, 23, 1), (3.5, 3.4, 3.4), body if bat else "#e6dcc8", n=10, k=5, axis=Z, tag="head")
    if bat:
        for sx in (1, -1):
            tube(m, [(sx * 2.2, 24.5, .3), (sx * 3.4, 28.5, .3), (sx * 4.2, 32, 0)], [(1.5, .6), (1.3, .5), (.2, .2)], body, n=6, caps=("flat", "point"), hint=Z, tag="ear")
        blob(m, (0, 22.3, 3.8), (1.4, 1.0, .9), "#2a2228", n=6, k=3)
        for sx in (1, -1):
            horn(m, [(sx * .7, 21.7, 3.6), (sx * .7, 20.6, 3.9)], .35, .05, WHITE, n=5)
    elif wasp:
        for sx in (1, -1):
            tube(m, curve([(sx * 1.2, 25.5, 2.4), (sx * 2.6, 29, 4), (sx * 4, 31, 4.5)], 5), [(.35, .35)] * 5, "#2a2228", n=5, caps=("flat", "round"))
        horn(m, [(0, 2.6, -2), (0, 1.2, -2.2), (0, 0, -2.4)], .5, .05, "#2a2228", n=5)
    else:
        horn(m, curve([(0, 23.2, 3.6), (0, 22.6, 5.6), (0, 21.0, 6.6)], 5), 1.3, .1, yellow, n=8, flat=1.2)
        slab(m, [[(x * 1.1, 8 - abs(x) * .15, -1), (x * 1.6, 1 - abs(x) * .4, -2.6)] for x in np.linspace(-3, 3, 5)], .8, wing)
    for sx in (1, -1):
        e = (sx * 1.7, 23.8, 3.3) if not wasp else (sx * 2.2, 23.4, 2.6)
        blob(m, e, .95 if not wasp else 1.5, "#d94040" if bat else EYE, n=6, k=3, axis=unit((sx * .4, 0, 1)), tag="eye")
    # The wings: an arm from the shoulder out to the wrist and the tip, the skin or the feathers below it.
    root, mid, tip = np.array([3.0, 19, 0]), np.array([span * .55, 23, 0]), np.array([float(span), 17, 0])
    arm = curve([root, mid, tip], 9)
    tube(side, arm, [(1.2, 1.2)] * 6 + [(.9, .9), (.7, .7), (.3, .3)], body if not wasp else "#2a2228", n=6, caps=("flat", "point"), hint=Z, tag="arm")
    drop = dict(bat=10.5, bird=12, wasp=7)[kind]
    front = curve([root + (0, -1, 0), mid + (0, -.6, 0), tip], 7)
    back = []
    for i, p in enumerate(front):
        t = i / (len(front) - 1)
        d = drop * math.sin(math.pi * min(1, t * 1.05)) ** .6
        back.append(p - Y * max(d, .8) + (0, 0, 0))
    membrane(side, None, front, back, wing, .7 if not wasp else .35, cols=5, tag="wing")
    if bat:
        for t in (.62, .8, .95):
            p = front[int(t * (len(front) - 1))]
            horn(side, [mid, p - Y * drop * .9 * math.sin(math.pi * t) ** .6], .45, .2, body, n=5)
    elif not wasp:
        for j in range(5):
            th = math.radians(12 + j * 16)
            a = tip - np.array([j * 2.0, -j * .2, 0]) - Y * .6
            d = np.array([math.cos(th), -math.sin(th), 0])
            horn(side, [a, a + d * 4.5, a + d * (8.5 - j * .5)], 1.4, .3, wing, n=6, flat=.3)
    tube(side, [(1.6, 8.5, 0), (1.8, 4.5, .6), (1.8, 3.0, 1.2)], [(.8, .8), (.65, .65), (.6, .6)], body if bat else yellow, n=6, caps=("flat", "round"), tag="foot")
    if not bat and not wasp:
        for dz in (-.8, .8):
            horn(side, [(1.8, 3.0, 1.2), (1.8 + dz * .3, 2.0, 2.4 * (1 if dz > 0 else -.3))], .35, .05, "#2a2420", n=5)
    mirror(side)
    m.merge(side)
    want = dict(Hips=(0, 10, 0), Chest=(0, 17, 0), Head=(0, 22, 1))
    sides(want, "Wing", (3, 19, 0))
    sides(want, "WingTip", (span * .55, 23, 0))
    sides(want, "Foot", (1.6, 8, 0))
    q = dict(m=m, want=want, paint=[])
    if wasp:
        q["paint"].append((lambda a: (np.floor(a.u * 5) % 2 == 1), "#2a2228", [body], ("abdomen",)))
    return done(q, "rig_flyer", ("fur" if bat else "body" if wasp else "feathers", [body] if wasp else [body, wing]))


# ---------------------------------------------------------------- oozes
def ooze(color="#4fbf6a", cube=False):
    m = Cage()
    if cube:
        ys = [0, .6, 3, 14, 25, 27.4, 28]
        ws = [16.6, 17.8, 18, 18, 18, 17.8, 16.6]
        tube(m, [(0, y, 0) for y in ys], [(w, w, w, 7) for w in ws], color, n=16, caps=("flat", "flat"), hint=Z, tag="body")
        blob(m, (-5, 9, 2), (3, 2.2, 4.5), "#e8e2cf", n=8, k=4, axis=Z)
        tube(m, [(-8, 9, 2), (-2, 9, 2)], [(.9, .9), (.9, .9)], "#e8e2cf", n=6, caps=("round", "round"), hint=Y)
        paint_ = [(lambda a: (np.abs(np.abs(a.c) - .707) < .12) | (a.u < .1) | (a.u > .9), shade(color, .8), [color], ("body",))]
    else:
        ys = [0, .5, 2.5, 6, 10.5, 15.2, 18.4, 19.8]
        rs = [17.5, 19.4, 19.3, 18.2, 15.4, 11.2, 6.8, 3.0]
        wv = [.06, .07, .05, .02, 0, 0, 0, 0]
        tube(m, [(0, y, 0) for y in ys], [(r, r, r, 2.1, w) for r, w in zip(rs, wv)], color, n=16, caps=("flat", "flat"), hint=Z, tag="body")
        for sx in (1, -1):
            blob(m, (sx * 5, 9.8, 14.6), (1.5, 2.1, 1.0), EYE, n=6, k=3, axis=unit((sx * .3, .2, 1)), tag="eye")
            blob(m, (sx * 4.6, 10.6, 15.0), (.5, .5, .3), WHITE, n=6, k=3, axis=unit((sx * .3, .2, 1)), tag="eye")
        blob(m, (0, 6.5, 16.4), (2.6, .7, .7), shade(color, .55), n=8, k=3, axis=X)
        paint_ = [(lambda a: a.u < .22, shade(color, .78), [color], ("body",)),
                  (lambda a: (a.u > .5) & (a.u < .7) & (a.c < -.75) & (a.s > .35), shade(color, 1.3), [color], ("body",))]
    q = dict(m=m, want=dict(Hips=(0, 0, 0), Body=(0, 8, 0), Top=(0, 16, 0)), paint=paint_)
    # (the slime's mouth too, so a black pudding's isn't green)
    return done(q, "rig_blob", ("body", [color, shade(color, .78), shade(color, 1.3), shade(color, .8)] + ([] if cube else [shade(color, .55)])))


# ---------------------------------------------------------------- dragons
def wyrm(k=1.0, elder=False, fur="#b8433a", belly="#d9805e", dark="#8a2e28", web="#9c3931"):
    """A dragon after the reference creatures.wyrm follows, on the same joints (rig_dragon): the chest carried high on four clawed legs,
    an S-curved neck, a long head with jaws, teeth and swept-back horns, wings of finger bones with the skin between, spines down the
    back and a tail ending in a spade."""
    horn_c, claw, eye_c, mouth = "#e8e2cf", "#efe8d6", "#f2c84b", "#3a1a1a"
    stripe = shade(belly, .86)
    m, side = Cage(), Cage()
    # The legs: a thigh, the shin, the foot and three claws (one side; mirrored).
    for hip, knee, ankle, toe, th in (((8, 22, 8), (9, 12, 4), (9, 3, 9), (9, 1, 13), 3.2), ((8, 18, -14), (9, 10, -8), (9, 4, -16), (9, 1, -11), 4.0)):
        hip, knee, ankle = np.array(hip, float), np.array(knee, float), np.array(ankle, float)
        top = hip + (-2.5, 3, 0)
        P, S = path([top, hip, knee, ankle, (ankle[0], 1.8, toe[2] - 2.5)], [(th * 1.1, th * 1.9, th * 1.7), (th * 1.25, th * 1.8, th * 1.6), (th * .85, th * .9, th * .85),
                                                                             (th * .62, th * .62, th * .62), (th * .62, th * .5, th * .55)], 7)
        tube(side, P, S, fur, n=6, caps=("flat", "round"), hint=Z, tag="leg")
        for dx in (-1.4, 0, 1.4):
            horn(side, [(ankle[0] + dx, 1.2, toe[2] - 1.5), (ankle[0] + dx * 1.25, .2, toe[2] + 1.8)], .8, .05, claw, n=3)
    # The wings: the arm (shoulder, elbow, wrist), a thumb's claw, four fingers fanning back, the skin between in scalloped panels.
    S_, E, W = np.array([7.0, 30, 6]), np.array([20.0, 44, -2]), np.array([30.0, 48, -8])
    tips = [np.array(t, float) for t in ((41, 36, -16), (38, 26, -23), (29, 21, -27), (19, 23, -26))]
    root = np.array([8.0, 27, -15])
    tube(side, curve([S_ - (1.5, 1, 0), S_, E, W], 6), [(2.1, 2.1), (2.0, 2.0), (1.8, 1.8), (1.6, 1.6), (1.4, 1.4), (1.2, 1.2)], dark, n=6, caps=("flat", "round"), tag="arm")
    horn(side, [W, W + (1, 2, 1), W + (1.5, 2.6, 1.6)], .8, .05, claw, n=5)
    for t in tips:
        horn(side, [W, lerp(W, t, .5) + (0, .6, 0), t], .85, .12, dark, n=4)

    def panel(a, b, c, sc=0.0):
        """The skin from point a out to the edge b..c, the edge pulled in toward a by sc."""
        rows = []
        for t in np.linspace(.06, 1, 3):
            row = []
            for j, u in enumerate(np.linspace(0, 1, 3)):
                e = lerp(b, c, u)
                if t == 1:
                    e = e + (a - e) * sc * math.sin(math.pi * u)
                row.append(lerp(a, e, t))
            rows.append(row)
        slab(side, rows, .7, web, tag="wing")
    for a, b in zip(tips, tips[1:]):
        panel(W, a, b, .22)
    panel(W, tips[-1], E, .0)
    panel(E, tips[-1], root, .18)
    panel(S_, E, root, .0)
    mirror(side)
    m.merge(side)
    # The body, the neck and the tail: one line of sections from the spade to the head's foot.
    line = [(0, 8, -61), (0, 9, -50), (0, 14, -36), (0, 19, -22), (0, 21, -12), (0, 23, -2), (0, 24, 5), (0, 28.5, 10.5), (0, 35, 13.5), (0, 41, 15.5), (0, 46, 18), (0, 49.5, 20.5)]
    rad = [(1.3, 1.1, 1.1), (2.8, 2.6, 2.5), (4.4, 4.2, 4.2), (6.8, 6.8, 6.3), (7.6, 8.4, 8.2), (8.3, 9.0, 9.4), (8.0, 8.8, 9.6), (6.0, 6.0, 6.4), (5.0, 4.8, 5.0), (4.4, 4.2, 4.3),
           (4.0, 3.8, 3.9), (3.6, 3.6, 3.5)]
    P, S = path(line, rad, 16)
    tube(m, P, S, fur, n=10, caps=("point", None), tag="body")
    # The head: a skull and a long snout over a lower jaw, teeth along the jaw, horns swept back.
    tube(m, curve([(0, 51.5, 16.5), (0, 51.8, 20.5), (0, 51.0, 25), (0, 50.2, 29), (0, 49.6, 32.5)], 6), [(3.6, 3.2, 3.0), (4.3, 3.9, 3.0), (3.4, 2.7, 1.8, 2.5), (2.8, 2.1, 1.4, 2.5),
                                                                                                    (2.4, 1.8, 1.2, 2.5), (2.0, 1.4, 1.0, 2.5)], fur, n=10, caps=("round", "round"), tag="head")
    tube(m, [(0, 48.6, 20.5), (0, 48.0, 25), (0, 47.6, 30.5)], [(3.0, 1.2, 1.6), (2.4, 1.0, 1.2), (1.6, .8, .8)], dark, n=8, caps=("round", "round"), tag="jaw")
    for sx in (1, -1):
        for z in (25.5, 28, 30.2):
            w = 2.15 - (z - 25) * .1
            horn(m, [(sx * w, 49.2, z), (sx * w, 47.9, z + .1)], .32, .04, claw, n=3)
        e = np.array([sx * 2.95, 52.3, 24.2])
        blob(m, e, (.8, .55, 1.0), eye_c, n=6, k=3, axis=unit((sx * .9, .2, .5)), tag="eye")
        horn(m, [e + (-sx * .3, .9, -1.6), e + (sx * .3, 1.2, .9)], .45, .25, dark, n=5)
        blob(m, (sx * 1.0, 50.5, 32.6), (.35, .3, .3), mouth, n=5, k=3)
        P = curve([(sx * 2.6, 53.6, 19), (sx * 4.0, 57.5, 13), (sx * 4.6, 55.8, 6.5)] + ([(sx * 4.4, 53, 2.5)] if elder else []), 6)
        horn(m, P, 1.45, .1, horn_c, n=6)
        horn(m, [(sx * 3.6, 51.5, 17.5), (sx * 5.2, 51, 15), (sx * 6.2, 50.5, 13)], .95, .1, horn_c, n=6)
        if elder:
            for dy in (0, -2.2):
                horn(m, [(sx * 3.4, 49.5 + dy, 20), (sx * 5.6, 49.2 + dy, 17.5), (sx * 6.8, 49 + dy, 15.5)], .75, .1, horn_c, n=5)
        slab(m, [[(sx * 1.0, 8.4, -59.5), (sx * 4.8, 8.0, -63.5)], [(sx * .5, 8.2, -64), (sx * 3.0, 8.0, -66.5)], [(sx * .2, 8.0, -70), (sx * .6, 8.0, -70.4)]], .8, fur, tag="spade")
    # Spines down the neck, the back and the tail.
    ridge = [(0, 50, 18.5), (0, 44, 14), (0, 36, 11.5), (0, 31, 7), (0, 32, 0), (0, 30, -8), (0, 28, -15), (0, 23, -24), (0, 18, -34), (0, 14, -43), (0, 11, -51)]
    for a, b in zip(ridge, ridge[1:]):
        for t in (0,):
            p = lerp(a, b, t)
            h = 3.4 if -18 < p[2] < 10 else 2.4
            horn(m, [p - (0, .8, -.4), p + (0, h * 1.1, -1.5)], 1.15, .05, horn_c, n=3, flat=.5)
    want = dict(Hips=(0, 20, -14), Spine=(0, 22, -2), Neck=(0, 27, 10), Neck2=(0, 40, 16), Head=(0, 49, 19), Tail=(0, 19, -20), Tail2=(0, 14, -36), TailTip=(0, 9, -50))
    for name, p in dict(FrontLeg=(8, 22, 8), FrontShin=(9, 12, 4), FrontPaw=(9, 3, 9), BackLeg=(8, 18, -14), BackShin=(9, 10, -8), BackPaw=(9, 4, -16), Wing=tuple(S_), WingTip=tuple(E)).items():
        sides(want, name, p)
    q = dict(m=m, want=want, paint=[])
    under = lambda a: (a.s < -.35) & (a.z > -24) & (a.z < 20)  # noqa: E731
    q["paint"].append((under, belly, [fur], ("body",)))
    q["paint"].append((lambda a: under(a) & (np.floor(a.u * 26) % 2 == 0), stripe, [belly], ("body",)))
    q["paint"].append((lambda a: a.s < -.3, belly, [fur], ("head",)))
    if k != 1.0:
        for i, p in enumerate(q["m"].P):
            q["m"].P[i] = p * k
        q["want"] = {n: tuple(np.array(v) * k) for n, v in want.items()}
    return done(q, "rig_dragon", ("skin", [fur, belly, dark, web, stripe]))


def dog():
    fur, belly, dark = "#a8763e", "#d9b98a", "#6e4a26"
    q = quadruped(38, 27, (6.5, 7, 1.0, .9), leg=2.3, neck=(7, 45, 3.8), head=(5, 5, 5.5), snout=(6, 2.6, -8), ears=("flop", 5), tail=(12, 1.8, 40), fur=fur, belly=belly, dark=dark,
                  tuck=.6, muzzle_light=True, skull=1.1, nose_k=1.3, neck_deep=1.15)
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def cat():
    fur, belly, dark = "#8a8f98", "#c9ccd2", "#5a5e66"
    q = quadruped(26, 17, (4, 4.5, .95, .95), leg=1.6, neck=(4, 50, 2.6), head=(4, 3.8, 4), snout=(2, 1.6, -5), ears=("up", 3), tail=(16, 1.3, 62), fur=fur, belly=belly, dark=dark,
                  tuck=.5, skull=1.2, jaw=False, nose_k=.8)
    m, hc = q["m"], q["hc"]
    for sx in (1, -1):
        for dy in (-.4, .4):
            horn(m, [hc + (sx * 2.2, -1.2 + dy, 3.6), hc + (sx * 5.5, -1.0 + dy * 2, 3.4)], .12, .05, "#e8e8e8", n=3)
    q["paint"].append((lambda a: (np.sin(a.u * 30) > .4), dark, [fur], ("tail",)))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def rat():
    fur, belly, pink = "#6e6258", "#a89a8c", "#c9a09a"
    q = quadruped(26, 12, (5, 5, .9, 1.0), leg=1.4, neck=(2, 12, 3.4), head=(3.6, 3.4, 4.5), snout=(4, 1.6, -6), ears=("round", 2.6), tail=(24, 1.0, -8), fur=fur, belly=belly, dark=pink,
                  tuck=0.0, tail_color=pink, paws=pink, nose_k=1.1, neck_deep=.85)
    return done(q, "rig_quadruped", ("fur", [fur, belly, pink]))


def bear(owl=False):
    fur, belly, dark = "#6b4a32", "#8a6646", "#4a3222"
    q = quadruped(46, 38, (11, 12, 1.0, .95), leg=4.2, neck=(5, 28, 8), head=(7, 6.5, 7), snout=(5, 3.2, -8), ears=("round", 3), tail=(3, 2.4, -30), fur=fur, belly=belly, dark=dark, k=1.3,
                  tuck=.1, withers=.12, claws=True, thigh=1.15, tail_kind="stub", skull=1.05, nose_k=1.3, muzzle_light=not owl, neck_deep=1.1)
    m, hc, fwd, up = q["m"], q["hc"], q["fwd"], q["up"]
    if owl:
        sn = q["snout"]
        horn(m, curve([sn - fwd * 2 + up * 2.5, sn + fwd * 2 + up * 1.0, sn + fwd * 2.6 - up * 2.5], 5), 3.0, .2, "#e0a030", n=8, base="flat")
        for sx in (1, -1):
            c = hc + q["flat"] * 7.5 + up * 2.2 + X * sx * 5.0
            blob(m, c, (2.3, 2.3, 1.0), "#f2c84b", n=8, k=3, axis=unit(X * sx * .5 + q["flat"]), tag="eye")
            blob(m, c + q["flat"] * .6, (1.1, 1.1, .6), EYE, n=6, k=3, axis=unit(X * sx * .5 + q["flat"]), tag="eye")
            horn(m, [hc + (sx * 4.5, 7.5, -1), hc + (sx * 6.5, 12, -3)], 1.6, .2, "#b8a078", n=5)
        q["paint"].append((lambda a: a.u > .3, "#b8a078", [fur, belly], ("head", "jaw", "neck")))
        q["paint"].append((lambda a: a.s > .3, "#b8a078", [fur], ("neck",)))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def boar():
    fur, belly, dark = "#5a4a40", "#74625a", "#3a302a"
    q = quadruped(36, 26, (8, 9, 1.05, .9), leg=2.4, neck=(3, 6, 7), head=(6, 6, 7), snout=(7, 3.2, -14), ears=("up", 3), tail=(6, 1, 25), fur=fur, belly=belly, dark=dark, k=1.3,
                  feet="hoof", paws=dark, tuck=.1, withers=.25, tail_kind="tuft", nose="#8a6a64", nose_k=1.5, skull=1.05, neck_deep=1.2)
    m, sn, k, fwd, up = q["m"], q["snout"], q["k"], q["fwd"], q["up"]
    for sx in (1, -1):
        a = sn - fwd * 2.5 * k - up * 1.0 * k + X * sx * 2.4 * k
        horn(m, curve([a, a + up * 2.2 * k + X * sx * .8 * k, a + up * 4.0 * k - fwd * 1.2 * k + X * sx * .4 * k], 4), .85 * k, .1, WHITE, n=5)
    q["paint"].append((lambda a: (a.s > .9) & (a.u > .2), dark, [fur], ("body", "neck")))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def sheep():
    face, wool, wool2 = "#3a3436", "#e8e4d8", "#d2cdbf"
    q = quadruped(40, 32, (9, 9.5, 1.0, 1.0), leg=2.3, neck=(4, 30, 4.5), head=(4, 4.5, 5), snout=(3, 2.4, -12), ears=("flop", 3), tail=(4, 2, -60), fur=face, belly=face, dark=face,
                  eye_color="#c9b38a", feet="hoof", paws="#2a2420", tuck=0.0, body_wave=.15, tail_kind="stub", neck_deep=1.3, skull=1.05)
    q["paint"].append((lambda a: np.ones_like(a.u, bool), wool, [face], ("body", "tail")))
    rng = np.random.default_rng(7)
    for _ in range(14):
        u, ang = rng.uniform(.08, .92), rng.uniform(-.4, math.pi + .4)
        z = q["zb"] - 9 + u * (q["zf"] - q["zb"] + 18)
        c = np.array([math.cos(ang) * 6.5, q["yc"] + math.sin(ang) * 7, z])
        blob(q["m"], c, (rng.uniform(5.2, 6.4),) * 3, wool if rng.random() < .75 else wool2, n=6, k=3, axis=unit(c - (0, q["yc"], z)), tag="wool")
    q["paint"].append((lambda a: a.u < .55, wool, [face], ("neck",)))
    q["paint"].append((lambda a: (np.floor(a.u * 7) + np.floor((np.arctan2(a.s, a.c) + 4) * 1.6)) % 3 == 0, wool2, [wool], ("body",)))
    q["paint"].append((lambda a: a.u < .3, wool, [face], ("legFront", "legBack")))
    return done(q, "rig_quadruped", ("fur", [face]))


def bull():
    fur, patch, pink = "#e8e2d4", "#3a3030", "#e0a8a0"
    q = quadruped(78, 60, (15, 16, 1.0, 1.0), leg=4.2, neck=(10, 18, 8.5), head=(8, 8.5, 10), snout=(8, 5.5, -25), ears=("flop", 5), tail=(34, 2, -80), fur=fur, belly=fur, dark=fur,
                  nose=pink, feet="hoof", paws="#2a2420", tuck=0.0, tail_kind="tuft", thigh=1.2, neck_deep=1.25, skull=1.0, nose_k=1.4)
    m, hc, z = q["m"], q["hc"], q["yc"]
    for sx in (1, -1):
        horn(m, curve([hc + (sx * 5.5, 6.5, -3), hc + (sx * 10, 9, -2), hc + (sx * 12, 13, 0)], 5), 1.9, .2, WHITE, n=6)
    blob(m, (0, q["yc"] - q["bh"] * .95, q["zb"] + 8), (5.5, 3.5, 6.5), pink, n=8, k=4)
    b = q["tail_b"]
    tube(m, [b + (0, 1, 0), b - (0, 3, .5), b - (0, 6, .8)], [(1.6, 1.6), (2.6, 2.6), (1.2, 1.2)], patch, n=8, caps=("flat", "round"))
    rng = np.random.default_rng(3)
    spots = [(rng.uniform(.1, .9), rng.uniform(-math.pi, math.pi), rng.uniform(.09, .16)) for _ in range(7)]
    def spotted(a):
        ang = np.arctan2(a.s, a.c)
        hit = np.zeros_like(a.u, bool)
        for u0, a0, r in spots:
            d = np.angle(np.exp(1j * (ang - a0)))
            hit |= ((a.u - u0) / r) ** 2 + (d / (r * 9)) ** 2 < 1
        return hit
    q["paint"].append((spotted, patch, [fur], ("body", "neck")))
    q["paint"].append((lambda a: a.u > .7, pink, [fur], ("head",)))
    return done(q, "rig_quadruped", ("fur", [fur]))


def big_cat(mane=False, stripes=False, wings=False):
    fur, belly, dark = "#c79a56", "#e6d2a8", "#9a7238"
    q = quadruped(50, 31, (7.5, 8, 1.0, .9), leg=3, neck=(6, 30, 5.5), head=(6, 5.5, 6), snout=(4, 3, -8), ears=("round", 2.6), tail=(26, 1.7, -22), fur=fur, belly=belly, dark=dark, k=1.35,
                  tuck=.55, skull=1.1, nose="#8a5a4a", muzzle_light=True, tail_kind="tuft" if mane else "thin", jaw=True, neck_deep=1.1, thigh=1.1, stripes_k=16 if stripes else 0)
    m, hc, k = q["m"], q["hc"], q["k"]
    if mane:
        mc = "#8a5a2a"
        fl, up = q["flat"], q["up"]
        ring_pts = [hc - fl * 1.0 * k, hc - fl * 4.5 * k - up * 1.5 * k, q["neck_a"] + (0, q["bh"] * .3, 0)]
        tube(m, ring_pts, [(8.0 * k, 8.0 * k, 7.0 * k, 2.0, .09), (9.0 * k, 9.0 * k, 9.0 * k, 2.0, .1), (7.5 * k, 7.0 * k, 7.0 * k, 2.0, .05)], mc, n=14, caps=("round", None), tag="mane")
        b = q["tail_b"]
        blob(m, b, (1.4 * k, 1.4 * k, 2.2 * k), mc, n=6, k=3, axis=unit(b - q["tail_a"]))
    if stripes:
        q["paint"].append((lambda a: (np.sin(a.u * 2 * math.pi * 8) > .45) & (a.s > -.45) & (a.u > .08) & (a.u < .9), "#2a2224", [fur], ("body",)))
        q["paint"].append((lambda a: (np.sin(a.u * 30) > .45), "#2a2224", [fur], ("tail", "neck")))
    if wings:
        folded(q, 1.0 * k, "#8a6a4a", "#b89a6a")
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def deer(goat=False):
    if goat:
        fur, belly, dark = "#d8d2c4", "#eee8dc", "#8a8478"
        q = quadruped(36, 30, (7, 8, 1.0, 1.0), leg=2.1, neck=(8, 50, 4), head=(4.2, 4.6, 5.5), snout=(5, 2.4, -20), ears=("flop", 3.5), tail=(4, 1.4, 50), fur=fur, belly=belly, dark=dark,
                      feet="hoof", paws="#4a4038", tuck=.2, tail_kind="stub", skull=1.05)
        m, hc, sn = q["m"], q["hc"], q["snout"]
        for sx in (1, -1):
            a = hc + (sx * 2.0, 4, -1)
            horn(m, curve([a, a + (sx * 1.5, 5, -3), a + (sx * 3, 6, -8), a + (sx * 3.5, 3, -11)], 7), 1.35, .15, "#8a8070", n=6)
        tube(m, [sn + (0, -2.5, -3), sn + (0, -5.5, -3.5), sn + (0, -8, -4)], [(1.2, 1.0), (1.0, .9), (.4, .4)], belly, n=6, caps=("flat", "point"))
        return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))
    fur, belly, dark = "#a8743e", "#e0cba0", "#7a5228"
    q = quadruped(50, 46, (7.5, 9, 1.0, .95), leg=2.3, neck=(16, 58, 4.2), head=(4.5, 5, 6), snout=(7, 2.6, -20), ears=("up", 4), tail=(4, 1.6, 30), fur=fur, belly=belly, dark=dark,
                  feet="hoof", paws="#3a2a1c", tuck=.45, tail_kind="stub", skull=1.05, neck_deep=1.1, thigh=1.15)
    m, hc = q["m"], q["hc"]
    ant = "#d8cfae"
    for sx in (1, -1):
        a = hc + np.array([sx * 2.4, 4, -2])
        b = a + np.array([sx * 5, 10, -3])
        horn(m, curve([a, a + (sx * 2.5, 5, -1), b, b + (-sx * 1.5, 4, 2.5)], 6), .9, .2, ant, n=5)
        horn(m, [lerp(a, b, .45), lerp(a, b, .45) + (sx * .6, 4, 3.5)], .6, .1, ant, n=4)
        horn(m, [b, b + (sx * 3, 3, -3)], .55, .1, ant, n=4)
        horn(m, [lerp(a, b, .2), lerp(a, b, .2) + (sx * .5, 1.5, 3.5)], .5, .1, ant, n=4)
    q["paint"].append((lambda a: (a.u < .15) & (a.s > -.4), WHITE, [fur], ("body",)))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def elephant():
    fur, belly, dark = "#8a8a90", "#9a9aa0", "#6e6e76"
    q = quadruped(70, 78, (19, 21, 1.0, 1.0), leg=7, neck=(6, 15, 13), head=(11, 12, 12), snout=(3, 6, -50), ears=("none", 0), tail=(26, 1.6, -82), fur=fur, belly=belly, dark=dark,
                  paws=dark, nose=fur, feet="pad", tuck=0.0, tail_kind="tuft", jaw=False, nose_k=.01, skull=1.1, neck_deep=1.0)
    m, hc = q["m"], q["hc"]
    P, S = path([hc + (0, -2, 9), hc + (0, -12, 13), hc + (0, -22, 14), hc + (0, -32, 17), hc + (0, -35, 20)], [(5.2, 5.0), (4.2, 4.0), (3.4, 3.2), (2.6, 2.4), (2.4, 2.0)], 9)
    tube(m, P, S, fur, n=8, caps=(None, "round"), tag="trunk")
    for sx in (1, -1):
        e0 = hc + (sx * 8, 4, -2)
        grid = [[e0 + (sx * 1, 6, 0), e0 + (sx * 2, -10, 1)], [e0 + (sx * 6, 9, -5), e0 + (sx * 7, -14, -6)], [e0 + (sx * 11, 5, -9), e0 + (sx * 11, -8, -10)]]
        slab(m, grid, 1.4, dark, tag="ear")
        horn(m, curve([hc + (sx * 5, -8, 8), hc + (sx * 6.5, -14, 15), hc + (sx * 6, -15, 22)], 5), 2.0, .3, WHITE, n=6)
    q["paint"].append((lambda a: np.floor(a.u * 14) % 2 == 0, dark, [fur], ("trunk",)))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def rhino(frill=False):
    fur, belly, dark = "#8f8c86", "#a5a29c", "#6e6b66"
    q = quadruped(64, 52, (15, 16, 1.0, 1.0), leg=6, neck=(4, -14, 12), head=(8, 8.5, 10), snout=(12, 6, -14), ears=("none" if frill else "up", 3.5), tail=(14, 1.4, -75), fur=fur, belly=belly,
                  dark=dark, nose=fur, feet="pad", paws=dark, tuck=0.0, tail_kind="tuft", nose_k=.01, skull=1.0, withers=.1)
    m, hc, sn = q["m"], q["hc"], q["snout"]
    horn(m, curve([sn + (0, 2, -4), sn + (0, 9, -1.5), sn + (0, 16, 2)], 5), 3.4, .2, "#efe8d0", n=6)
    if frill:
        rows = []
        for a in np.linspace(-.15, 1.15, 6):
            th = math.pi * a
            rows.append([hc + (math.cos(th) * 5, 4 + math.sin(th) * 5, -5), hc + (math.cos(th) * 15, 4 + math.sin(th) * 15, -11)])
        slab(m, rows, 2.0, dark, tag="frill")
        for sx in (1, -1):
            horn(m, curve([hc + (sx * 4, 5, 2), hc + (sx * 5.5, 10, 8), hc + (sx * 6, 13, 14)], 5), 1.9, .15, "#d8cfae", n=6)
    else:
        horn(m, [sn + (0, 3, -10), sn + (0, 7, -9.5), sn + (0, 10, -9)], 2.4, .2, "#efe8d0", n=6)
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def crocodile():
    fur, belly, dark = "#4f6a3a", "#c9c890", "#34482a"
    q = quadruped(60, 16, (10, 6.5, 1.0, 1.0), leg=3, spread=11, neck=(4, 0, 6), head=(6, 4, 7), snout=(16, 3.4, 0), ears=("none", 0), tail=(44, 6, -6), fur=fur, belly=belly, dark=dark,
                  eye_color="#f2c84b", nose=dark, tuck=0.0, tail_kind="flat", hock=.6, skull=.9, nose_k=.6)
    m, sn, hc = q["m"], q["snout"], q["hc"]
    for sx in (1, -1):
        for t in np.linspace(.15, .9, 5):
            p = lerp(hc + (0, -1.8, 5), sn, t) + (sx * (2.6 - t), 0, 0)
            horn(m, [p + (0, .8, 0), p - (0, .9, 0)], .35, .05, WHITE, n=3)
        e = hc + (sx * 3.2, 3.2, 2.5)
        blob(m, e, (1.4, 1.2, 1.5), fur, n=6, k=3)
        blob(m, e + (sx * .4, .5, .6), (.8, .7, .8), "#f2c84b", n=6, k=3, tag="eye")
    for t in np.linspace(0, 1, 9):
        p = lerp(q["tail_a"] + (0, 4, 4), q["tail_b"] + (0, 1, 2), t)
        for sx in (1, -1) if t < .45 else (0,):
            horn(m, [p + (sx * 1.6 * (1 - t), -1, 0), p + (sx * 1.6 * (1 - t), 1.2, -.6)], .9 * (1.2 - t), .1, dark, n=3, flat=.5)
    q["paint"].append((lambda a: (np.sin(a.u * 60) > .6) & (a.s > .3), dark, [fur], ("body", "tail")))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def frog():
    fur, belly, dark = "#5a9a3a", "#d8dc9a", "#3a6a26"
    q = quadruped(22, 15, (9, 8, .8, 1.1), leg=2.6, spread=9, neck=(1, 20, 7), head=(7.5, 5.5, 6), snout=(2, 4, 0), ears=("none", 0), tail=(1, 1, 0), fur=fur, belly=belly, dark=dark,
                  eye_color=fur, nose=fur, tuck=0.0, tail_kind="none", feet="paw", hock=.5, thigh=1.35, jaw=False, nose_k=.01, skull=1.0)
    m, hc = q["m"], q["hc"]
    for sx in (1, -1):
        c = hc + (sx * 4.5, 5, 1)
        blob(m, c, 2.6, fur, n=8, k=4)
        blob(m, c + (sx * .8, .4, 1.4), 1.6, "#f2c84b", n=6, k=3, tag="eye")
        blob(m, c + (sx * 1.2, .5, 2.6), (.9, .5, .4), EYE, n=6, k=3, axis=unit((sx * .3, 0, 1)), tag="eye")
    q["paint"].append((lambda a: (a.s > .55), dark, [fur], ("body",)))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def ape():
    fur, belly, dark, face = "#3a3230", "#5a4e48", "#2a2422", "#6a5a52"
    q = quadruped(30, 42, (11, 12, 1.15, .8), leg=4.2, neck=(4, 60, 7), head=(6.5, 7, 6.5), snout=(3, 3.6, -15), ears=("round", 2), tail=(1, 1, 0), fur=fur, belly=belly, dark=dark,
                  nose=fur, tuck=0.0, withers=.25, tail_kind="none", skull=1.0, brow=1.2, thigh=1.2)
    q["paint"].append((lambda a: (a.u > .45) & (a.c > -2) & (a.s < .5), face, [fur, belly], ("head", "jaw")))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def griffon():
    fur, belly, dark = "#b88a4a", "#e6d2a8", "#8a6230"
    q = quadruped(52, 40, (9, 10, 1.0, .9), leg=3.4, neck=(10, 50, 5.5), head=(5.5, 5.5, 6), snout=(6, 2.6, -25), ears=("up", 3), tail=(26, 1.6, -25), fur=fur, belly=belly, dark=dark,
                  nose="#e0a030", k=1.3, tuck=.45, tail_kind="tuft", jaw=False, nose_k=.01, claws=True, skull=1.15)
    m, hc, sn, k, fwd, up = q["m"], q["hc"], q["snout"], q["k"], q["fwd"], q["up"]
    horn(m, curve([hc + q["flat"] * 4 * k + up * 1 * k, sn + up * 1.5 * k, sn + fwd * 2 * k - up * 1.5 * k, sn + fwd * 1.2 * k - up * 3.2 * k], 6), 2.8 * k, .2, "#e0a030", n=8, base="flat")
    folded(q, 1.05 * k, "#8a6a4a", "#b89a6a")
    q["paint"].append((lambda a: a.u > -1, "#ece6d6", [fur, belly], ("head",)))
    q["paint"].append((lambda a: a.u > .25, "#ece6d6", [fur, belly], ("neck",)))
    return done(q, "rig_quadruped", ("fur", [fur, belly, dark]))


def drake():
    """A dragon on four legs without wings (the drake, a hydra, a sea monster): horns, a crest of spines, a thick tail."""
    k = 1.25
    fur, belly, dark = "#b8433a", "#d9805e", "#8a2e28"
    q = quadruped(46 * k, 34 * k, (8 * k, 8.5 * k, 1.0, .9), leg=3.2 * k, neck=(16 * k, 48, 4.6 * k), head=(4.6 * k, 4.4 * k, 6 * k), snout=(8 * k, 3 * k, -8), ears=("none", 0),
                  tail=(34 * k, 4.2 * k, -18), fur=fur, belly=belly, dark=dark, eye_color="#f2c84b", nose=dark, tuck=.15, claws=True, tail_kind="thin", nose_k=.5, neck_deep=1.1)
    m, hc = q["m"], q["hc"]
    for sx in (1, -1):
        horn(m, curve([hc + (sx * 3 * k, 3 * k, -3 * k), hc + (sx * 4.5 * k, 6.5 * k, -7 * k), hc + (sx * 5 * k, 8 * k, -11 * k)], 5), 1.5 * k, .1, HORN, n=6)
    for t in np.linspace(.0, 1, 12):
        p = lerp(q["neck_b"] + (0, 3.5 * k, -1 * k), q["neck_a"] + (0, 4 * k, 0), min(t * 2, 1)) if t < .5 else lerp((0, q["yc"] + q["bh"] * .95, q["zf"]), q["tail_a"] + (0, 3 * k, -6 * k), (t - .5) * 2)
        horn(m, [np.asarray(p) - (0, 1, 0), np.asarray(p) + (0, 3 * k, -1 * k)], 1.1 * k, .1, HORN, n=3, flat=.5)
    q["paint"].append((lambda a: (np.floor(a.u * 14) % 2 == 0), shade(belly, .86), [belly], ("body", "neck")))
    q["feature"] = ("skin", [fur, belly, dark])
    return done(q, "rig_quadruped", ("skin", [fur, belly, dark, shade(belly, .86)]))


# ---------------------------------------------------------------- two legs
def chicken():
    white, red, yellow, wing = "#ece6d6", "#c8322c", "#e0a030", "#d8d0bc"
    m, side = Cage(), Cage()
    tube(m, curve([(0, 16, -11), (0, 14.5, -6), (0, 14.5, 0), (0, 17.5, 5), (0, 23, 7.5), (0, 28, 9.5)], 9),
         [(3, 3.5, 2.5), (6.8, 7.2, 7.2), (7.6, 7.8, 8.2), (6.8, 7.2, 7.4), (5.4, 5.4, 5.8), (4.4, 4.2, 4.4), (3.8, 3.6, 3.8), (3.4, 3.3, 3.3), (3.2, 3.2, 3.2)], white, n=10,
         caps=("round", None), tag="body")
    blob(m, (0, 30.5, 10.2), (3.4, 3.6, 3.8), white, n=10, k=5, tag="head")
    slab(m, [[(0, 33.5, 7.5), (0, 37, 8)], [(0, 34, 10), (0, 37.6, 10.5)], [(0, 33.6, 12), (0, 36.2, 12.5)]], 1.1, red, tag="comb")
    horn(m, [(0, 30.6, 13.2), (0, 30.2, 15.0), (0, 29.6, 16.4)], 1.0, .1, yellow, n=6, base="flat")
    blob(m, (0, 27.8, 12.6), (.9, 1.6, .9), red, n=6, k=3, axis=Y)
    rows = [[(x, 15 + abs(x) * .2, -9), (x * 1.3, 26 - abs(x) * .5, -15)] for x in np.linspace(-3, 3, 4)]
    slab(m, rows, 1.0, wing, tag="tail")
    for sx in (1, -1):
        blob(m, (sx * 2.6, 31.3, 11.6), .75, EYE, n=6, k=3, axis=unit((sx, .1, .5)), tag="eye")
    slab(side, [[(6.4, 19, 3), (7.2, 18, -3), (6.6, 15.5, -9)], [(7.2, 14.5, 3), (7.8, 13.5, -3), (7.0, 13, -8)], [(5.6, 10.5, 2), (6.4, 10.5, -2.5), (6, 11.5, -6)]], 1.4, wing, tag="wing")
    tube(side, [(3, 10, 0), (3, 5, .2), (3, 1.4, 0)], [(1.4, 1.4), (.8, .8), (.75, .75)], yellow, n=6, caps=("flat", "round"), hint=Z, tag="leg")
    for dx, dz in ((-.8, 3.6), (0, 4.2), (.8, 3.6), (0, -2)):
        horn(side, [(3, 1, 0), (3 + dx, .6, dz)], .5, .2, yellow, n=4)
    mirror(side)
    m.merge(side)
    want = dict(Hips=(0, 14, -3), Chest=(0, 18, 3), Neck=(0, 23, 7), Head=(0, 29, 9), Tail=(0, 17, -8))
    sides(want, "Wing", (6, 19, 3))
    sides(want, "WingTip", (6.5, 14, -6))
    sides(want, "Thigh", (3, 10, 0))
    sides(want, "Shank", (3, 5, 0))
    sides(want, "Toe", (3, 1, 0))
    return done(dict(m=m, want=want, paint=[]), "rig_bird", ("feathers", [white, wing]))


def raptor(kind="trex"):
    """A beast on two legs: a tyrant lizard, or a tall running bird with an axe of a beak (the joints as creatures.raptor has them)."""
    m, side = Cage(), Cage()
    if kind == "trex":
        skin, belly, dark = "#6a7a3a", "#c9c890", "#4a5628"
        line = [(0, 33, -46), (0, 30, -40), (0, 32, -26), (0, 34, -10), (0, 37, 4), (0, 40, 13), (0, 45, 20), (0, 49, 24)]
        rad = [(.6, .6), (2.0, 2.0), (5.2, 5.0, 5.0), (8.5, 9.0, 9.0), (9.5, 10.2, 11.0), (7.5, 7.5, 8.5), (6.0, 6.0, 6.5), (5.4, 5.6, 5.4)]
        P, S = path(line, rad, 14)
        tube(m, P, S, skin, n=12, caps=("point", None), tag="body")
        tube(m, curve([(0, 51, 22), (0, 51.5, 28), (0, 50, 35), (0, 49, 42)], 6), [(5.6, 6.2, 4.0, 2.5), (6.0, 6.4, 3.2, 2.5), (4.8, 4.0, 2.0, 2.6), (3.8, 3.0, 1.5, 2.6),
                                                                                (3.3, 2.6, 1.3, 2.6), (2.8, 2.2, 1.2, 2.6)], skin, n=12, caps=("round", "round"), tag="head")
        tube(m, [(0, 47, 24), (0, 45.6, 32), (0, 45.6, 40)], [(4.6, 2.2, 2.6), (3.6, 1.6, 1.8), (2.4, 1.2, 1.2)], skin, n=10, caps=("round", "round"), tag="jaw")
        for sx in (1, -1):
            for z in (31, 34, 37, 40):
                horn(m, [(sx * (3.2 - (z - 31) * .1), 48.2, z), (sx * (3.2 - (z - 31) * .1), 46.6, z + .2)], .45, .05, WHITE, n=3)
            blob(m, (sx * 4.6, 53, 31), (1.1, .8, 1.2), "#f2c84b", n=6, k=3, axis=unit((sx, .2, .4)), tag="eye")
            horn(m, [(sx * 4.4, 54.3, 30), (sx * 4.8, 55, 33)], .7, .3, dark, n=4)
            tube(side, [(8, 34, 14), (9, 30, 17), (9, 28, 19)], [(1.6, 1.6), (1.2, 1.2), (.9, .9)], skin, n=6, caps=("flat", "round"), tag="arm")
        P, S = path([(6, 38, -3), (8, 32, -2), (9, 22, 3), (9, 12, -2), (9, 5, -2.5), (9, 2.5, 3)], [(5.0, 8, 7), (6.0, 7.5, 7), (4.0, 4.4, 4.0), (2.6, 2.6, 3.0), (2.4, 2.4, 2.4), (2.4, 1.8, 1.8)], 10)
        tube(side, P, S, skin, n=8, caps=("flat", "round"), hint=Z, tag="leg")
        for dx in (-1.4, 0, 1.4):
            horn(side, [(9 + dx, 1.8, 2), (9 + dx * 1.3, .9, 6.5), (9 + dx * 1.4, .2, 8)], .9, .1, dark, n=4)
        mirror(side)
        m.merge(side)
        want = dict(Hips=(0, 34, -6), Chest=(0, 38, 10), Neck=(0, 42, 16), Head=(0, 49, 26), Tail=(0, 33, -12))
        sides(want, "Wing", (8, 34, 14))
        sides(want, "WingTip", (9, 28, 19))
        sides(want, "Thigh", (8, 32, -2))
        sides(want, "Shank", (9, 18, 3))
        sides(want, "Toe", (9, 3, 0))
        q = dict(m=m, want=want, paint=[(lambda a: a.s < -.35, belly, [skin], ("body", "jaw")), (lambda a: (a.s > .35) & (np.sin(a.u * 50) > .3), dark, [skin], ("body",))])
        return done(q, "rig_bird", ("skin", [skin, dark]))
    feathers, wing, yellow = "#b8a070", "#8a7450", "#e0a030"
    tube(m, curve([(0, 38, -19), (0, 35, -12), (0, 34, -2), (0, 36, 6), (0, 42, 10), (0, 50, 12), (0, 56, 13.5)], 10), [(1.5, 1.5), (6, 6.5, 6), (8.5, 9, 9), (8, 8.5, 8.5), (4.8, 4.6, 4.6),
                                                                                                                (3.4, 3.4, 3.4), (3.2, 3.2), (3.0, 3.0), (3.0, 3.0), (3.0, 3.0)], feathers, n=10,
         caps=("point", None), tag="body")
    blob(m, (0, 58, 14), (4.0, 4.2, 4.4), feathers, n=10, k=5)
    tube(m, curve([(0, 59.5, 16), (0, 58.5, 21), (0, 55.5, 26), (0, 53.2, 27.5)], 6), [(2.4, 3.8, 3.2), (2.0, 3.6, 3.0), (1.6, 3.0, 2.4), (1.2, 2.0, 1.6), (.6, 1.0, .8), (.2, .2, .2)], yellow, n=8,
         caps=("flat", "point"), tag="beak")
    slab(m, [[(x, 36, -14), (x * 1.6, 42, -24)] for x in np.linspace(-4, 4, 4)], 1.0, wing, tag="tail")
    for sx in (1, -1):
        blob(m, (sx * 3.4, 59.5, 16), .9, EYE, n=6, k=3, axis=unit((sx, .1, .4)), tag="eye")
    slab(side, [[(8, 39, 6), (9, 38, -3), (8, 37, -11)], [(9, 34, 5), (10, 33, -4), (8.6, 33, -10)], [(7, 29, 3), (8, 29.5, -3), (7, 31, -8)]], 1.6, wing, tag="wing")
    P, S = path([(4, 30, 0), (4, 21, 3), (4, 15, 2), (4, 2.5, 0), (4, 1.2, 1)], [(2.6, 3.0, 3.0), (1.6, 1.8, 1.8), (1.3, 1.4, 1.4), (1.1, 1.1, 1.1), (1.0, 1.0, 1.0)], 9)
    tube(side, P, S, yellow, n=6, caps=("flat", "round"), hint=Z, tag="leg")
    for dx, dz in ((-1.2, 5), (0, 6), (1.2, 5), (0, -3)):
        horn(side, [(4, 1, 1), (4 + dx, .5, 1 + dz)], .7, .25, yellow, n=4)
    mirror(side)
    m.merge(side)
    want = dict(Hips=(0, 32, -3), Chest=(0, 37, 4), Neck=(0, 42, 9), Head=(0, 56, 13), Tail=(0, 35, -9))
    sides(want, "Wing", (7, 39, 3))
    sides(want, "WingTip", (7.5, 33, -8))
    sides(want, "Thigh", (4, 28, 0))
    sides(want, "Shank", (4, 15, 2))
    sides(want, "Toe", (4, 1.5, 0))
    return done(dict(m=m, want=want, paint=[(lambda a: a.u > .55, shade(feathers, 1.12), [feathers], ("body",))]), "rig_bird", ("feathers", [feathers, wing]))


# ---------------------------------------------------------------- what floats
def ghost(color="#dfe8ee"):
    m, side = Cage(), Cage()
    ys = [4.5, 10, 18, 28, 36, 43, 48]
    rs = [(11, 8.5), (10, 7.5), (8.6, 6.4), (7.6, 5.8), (8.2, 6.2), (7.0, 5.6), (4.6, 4.0)]
    tube(m, [(0, y, 0) for y in ys], [(w, d, d, 2.0, .16 if i == 0 else .06 if i == 1 else 0) for i, (w, d) in enumerate(rs)], color, n=14, caps=(None, None), hint=Z, tag="shroud",
         rot=[0, .2, 0, 0, 0, 0, 0])
    blob(m, (0, 53, 1), (6.4, 7.4, 6.0), color, n=12, k=6, axis=Y, up=Z, tag="head")
    for sx in (1, -1):
        blob(m, (sx * 2.6, 54.5, 5.7), (1.7, 2.3, 1.0), EYE, n=6, k=3, tag="eye")
    blob(m, (0, 49.5, 5.6), (1.8, 2.0, 1.0), EYE, n=6, k=3, tag="eye")
    P, S = path([(7, 42, 1), (12, 38, 3), (17, 31, 5), (18, 26, 8)], [(3.0, 3.0), (2.6, 2.6), (2.0, 2.0), (1.1, 1.1)], 7)
    tube(side, P, S, color, n=8, caps=("flat", "point"), tag="arm")
    mirror(side)
    m.merge(side)
    want = dict(Hips=(0, 26, 0), Chest=(0, 38, 0), Head=(0, 47, 0), Trail=(0, 22, 0), TrailTip=(0, 12, 0))
    sides(want, "Limb", (8, 42, 1))
    return done(dict(m=m, want=want, paint=[(lambda a: a.u < .25, shade(color, .86), [color], ("shroud",))]), "rig_floating", ("body", [color, shade(color, .86)]))


def wisp():
    m = Cage()
    blob(m, (0, 22, 0), 5.5, "#bfe2f2", n=10, k=6, axis=Y)
    blob(m, (0, 22.3, .8), 3.6, "#f6fafc", n=8, k=5, axis=Y)
    tube(m, curve([(0, 18, 0), (0, 14, -1), (1, 10, -1.5), (0, 7.5, -1)], 6), [(3.0, 3.0), (2.4, 2.4), (1.8, 1.8), (1.2, 1.2), (.7, .7), (.3, .3)], "#bfe2f2", n=8, caps=(None, "point"))
    return done(dict(m=m, want=dict(Hips=(0, 16, 0), Chest=(0, 20, 0), Head=(0, 23, 0), Trail=(0, 14, 0), TrailTip=(0, 9, 0), Limb_L=(4, 22, 0), Limb_R=(-4, 22, 0)), paint=[]),
                "rig_floating", None)


def elemental(kind):
    """A whirl of flame, water or air, or a stone body, with two arms (the joints as creatures.elemental has them)."""
    colors = dict(fire=("#e0522a", "#f2903c", "#f6d860"), water=("#2f6fb0", "#4f9ad0", "#bfe2f2"), air=("#b8c6d2", "#dfe8ee", "#f6fafc"), earth=("#6e5a44", "#8a7458", "#a89678"))[kind]
    c0, c1, c2 = colors
    m, side = Cage(), Cage()
    rng = np.random.default_rng(dict(fire=1, water=2, air=3, earth=4)[kind])
    if kind == "earth":
        for c, r in (((0, 12, 0), (9.5, 11, 7.5)), ((0, 32, 0), (13, 11.5, 9)), ((0, 49.5, 1), (6.8, 6.5, 6.2))):
            blob(m, c, r, c1, n=8, k=4, axis=Y, up=Z, tag="rock")
        for _ in range(16):
            p = np.array([rng.uniform(-11, 11), rng.uniform(4, 44), 0])
            p[2] = rng.choice([-1, 1]) * rng.uniform(4, 6)
            blob(m, p, (rng.uniform(3.5, 5.0), rng.uniform(2.5, 3.5), rng.uniform(3.5, 5.0)), c0 if rng.random() < .6 else c2, n=5, k=3, axis=unit(rng.normal(size=3)), tag="rock")
        for sx in (1, -1):
            P, S = path([(sx * 10, 40, 0), (sx * 15, 31, 2), (sx * 20, 22, 3)], [(5.2, 5.2), (4.6, 4.6), (5.6, 5.6)], 5)
            tube(m, P, S, c1, n=7, caps=("flat", "round"), tag="arm")
            blob(m, (sx * 20.5, 19.5, 3.5), (5.5, 5, 5), c0, n=7, k=4)
            P, S = path([(sx * 5, 12, 0), (sx * 6, 2, 0)], [(5, 5), (5.5, 5.5)], 3)
            tube(m, P, S, c0, n=7, caps=("flat", "flat"), tag="leg")
            blob(m, (sx * 2.8, 51.5, 6.4), (1.1, 1.0, .6), "#f6d860", n=6, k=3, tag="eye")
    else:
        twist = 9 if kind == "air" else 5
        k = 18
        pts, secs = [], []
        for i in range(k):
            t = i / (k - 1)
            y = 1 + 58 * t
            r = (12 * (1 - t) ** .7 + 3) if kind != "air" else (4 + 10 * math.sin(math.pi * t))
            if kind == "fire":
                r = 11 * (1 - t) ** .8 + 3.5 * math.sin(math.pi * t) + 1
            a = t * twist
            pts.append((math.sin(a) * 3 * (1 - t), y, math.cos(a) * 2 * (1 - t)))
            secs.append((r, r * .78, r * .78, 2.0, .14 if kind != "water" else .08))
        tube(m, pts, secs, c0, n=12, caps=("flat", "point" if kind == "fire" else "round"), hint=Z, tag="column", rot=[i * .5 for i in range(k)])
        if kind == "fire":
            for _ in range(9):
                a = rng.uniform(0, 2 * math.pi)
                b = np.array([math.cos(a) * 6, rng.uniform(16, 44), math.sin(a) * 4])
                horn(m, curve([b, b + (math.cos(a) * 3, 6, math.sin(a) * 2), b + (math.cos(a) * 2, 13, math.sin(a))], 4), 2.6, .1, c1 if rng.random() < .6 else c2, n=5)
        for sx in (1, -1):
            P, S = path([(sx * 7, 34, 0), (sx * 13, 37 if kind == "fire" else 31, 2), (sx * 19, 40 if kind == "fire" else 28, 4)], [(3.6, 3.6), (2.8, 2.8), (1.4, 1.4)], 6)
            tube(m, P, S, c1, n=8, caps=(None, "point"), tag="arm")
            ez = {"air": 9.3, "fire": 5.4, "water": 6.0}[kind]
            blob(m, (sx * 2.7, 44, ez), (1.2, 1.5, .7), "#fff6d0" if kind == "fire" else "#1e2a3a", n=6, k=3, tag="eye")
    want = dict(Hips=(0, 20, 0), Chest=(0, 34, 0), Head=(0, 46, 0), Trail=(0, 16, 0), TrailTip=(0, 7, 0))
    sides(want, "Limb", (9, 36, 0))
    paint_ = [] if kind == "earth" else [(lambda a: a.u > .45, c1, [c0], ("column",)), (lambda a: (a.u > .3) & (np.sin(a.u * 30 + np.arctan2(a.s, a.c) * 2) > .5), c2, [c0, c1], ("column",))]
    return done(dict(m=m, want=want, paint=paint_), "rig_floating", None)


# ---------------------------------------------------------------- snakes, worms and what swims
def snake(color="#5a8a3a", hood=False):
    """A coiled snake, its head raised."""
    m = Cage()
    belly, dark = shade(color, 1.4), shade(color, .68)
    pts = []
    for i in range(34):
        t = i / 33
        a = -t * 4 * math.pi + math.pi * .55
        r = 13 - 4.2 * t
        pts.append((math.cos(a) * r, 3.3 + 6.0 * t, math.sin(a) * r))
    pts += [(-4, 12.5, -7.5), (-1, 18, -4), (0, 24, 0.5), (0, 27, 3.5)]
    P = curve(pts, 46)
    S = [(max(1.2, 3.6 - 1.2 * max(0, (i - 40) / 6)),) * 2 for i in range(46)]
    S = [(r[0], r[0] * .9) for r in S]
    S[0] = (1.0, 1.0)
    tube(m, P, S, color, n=8, caps=("point", None), tag="body")
    if hood:
        rows = [[(x * .6, 18.5, -4.2), (x, 22.5, -1.6), (x * .8, 26.5, 1.0)] for x in np.linspace(-7.5, 7.5, 5)]
        rows = [[np.array(p) + (0, -abs(p[0]) * .15, -abs(p[0]) * .12 - .4) for p in r] for r in rows]
        slab(m, rows, 1.2, color, tag="hood")
    tube(m, [(0, 27.6, 2.2), (0, 28.4, 5), (0, 28, 8.4), (0, 27.4, 11)], [(2.8, 2.0, 1.8), (3.6, 2.4, 2.0, 2.4), (3.0, 1.8, 1.6, 2.4), (2.0, 1.4, 1.2, 2.4)], color, n=10, caps=(None, "round"), tag="head")
    for sx in (1, -1):
        blob(m, (sx * 2.3, 29.6, 7.0), (.8, .6, .8), "#f2c84b", n=6, k=3, axis=unit((sx, .3, .3)), tag="eye")
    tube(m, [(0, 26.8, 11), (0, 26.4, 13.5), (0, 26, 15.5)], [(.4, .25), (.35, .2), (.15, .1)], "#c8322c", n=5, caps=("flat", "point"))
    q = dict(m=m, want=dict(Hips=(0, 0, 0), Body=(0, 10, -4), Top=(0, 22, 0)),
             paint=[(lambda a: (np.sin(a.u * 2 * math.pi * 14) > .55) & (a.s > -.3), dark, [color], ("body",)), (lambda a: a.s < -.55, belly, [color, dark], ("body",)),
                    (lambda a: (a.y > 13) & (a.z > -4) & (np.abs(a.x) < 2.6), belly, [color, dark], ("hood",))])
    return done(q, "rig_blob", ("skin", [color, belly, dark]))


def worm(color="#7a4a8a"):
    """A great worm rearing out of the ground, its maw open with a ring of teeth."""
    m = Cage()
    dark = shade(color, .8)
    pts, secs = [], []
    for j in range(19):
        t = j / 18
        y = 1 + t * 52
        z = 2.5 * math.sin(t * 8 * .45) + t * 5
        r = 11.5 - t * 3.5
        pts.append((0, y, z))
        secs.append((r * (1.0 if j % 2 else .9), r * (1.0 if j % 2 else .9)))
    tube(m, pts, secs, color, n=12, caps=("flat", None), hint=Z, tag="body")
    top = np.array(pts[-1])
    rim = []
    tube(m, [top, top + (0, 3, 1.2), top + (0, 2.4, 1.6)], [(8.4, 8.4), (8.6, 8.6), (5.4, 5.4)], color, n=12, caps=(None, None), hint=Z, tag="lip")
    blob(m, top + (0, 1.6, 1.4), (6.0, 6.0, 1.6), "#3a1a22", n=10, k=3, axis=Y, up=Z)
    for a in np.linspace(0, 2 * math.pi, 10, endpoint=False):
        b = top + (math.cos(a) * 6.6, 3.6, 1.4 + math.sin(a) * 6.6)
        horn(m, [b, b + (-math.cos(a) * 2, 2.6, -math.sin(a) * 2)], 1.0, .1, WHITE, n=4)
    q = dict(m=m, want=dict(Hips=(0, 0, 0), Body=(0, 22, 2), Top=(0, 44, 5)), paint=[(lambda a: np.floor(a.u * 36) % 4 == 0, dark, [color], ("body",))])
    return done(q, "rig_blob", ("skin", [color, dark]))


def fish(color="#7a8a98"):
    """A shark: its back fin up, the tail's two lobes, fins at its sides."""
    m, side = Cage(), Cage()
    belly = "#e6e6e0"
    P, S = path([(0, 13, -30), (0, 13, -24), (0, 13.4, -12), (0, 13.4, 4), (0, 13, 18), (0, 12.6, 27), (0, 12, 31)],
                [(1.2, 1.6), (2.2, 3.0), (4.6, 6.0, 5.4), (5.8, 7.4, 6.8), (5.2, 6.4, 6.0), (3.2, 3.8, 3.4), (1.6, 1.6, 1.4)], 14)
    tube(m, P, S, color, n=12, caps=("point", "round"), tag="body")
    slab(m, [[(0, 18, 7), (0, 19, -2)], [(0, 24, 1), (0, 25, -3)], [(0, 29, -5.5), (0, 28.6, -6)]], 1.4, color, tag="fin")
    slab(m, [[(0, 14, -27), (0, 12, -29)], [(0, 20, -33), (0, 18.5, -34)], [(0, 24, -36.5), (0, 23, -36.8)]], 1.2, color, tag="fin")
    slab(m, [[(0, 12.5, -27), (0, 13.5, -29)], [(0, 8, -31.5), (0, 9, -32.5)], [(0, 5.5, -33.5), (0, 6, -34)]], 1.2, color, tag="fin")
    slab(m, [[(0, 16, -18), (0, 16, -21)], [(0, 18.4, -21), (0, 18.2, -22.5)]], .9, color, tag="fin")
    slab(side, [[(4.5, 10, 12), (4, 10, 6)], [(9, 7.6, 6), (8.5, 7.8, 3.5)], [(12.5, 5.6, 2.5), (12.4, 5.6, 2)]], 1.0, color, tag="fin")
    for z in (17, 18.4, 19.8):
        tube(side, [(5.6, 14.5, z), (5.6, 10.5, z - .5)], [(.15, .2), (.15, .2)], shade(color, .7), n=4, caps=("flat", "flat"), hint=Z)
    blob(side, (4.2, 14.6, 22), (.9, .8, .9), EYE, n=6, k=3, axis=X, tag="eye")
    mirror(side)
    m.merge(side)
    tube(m, [(-3, 10.3, 27), (0, 10.0, 29.2), (3, 10.3, 27)], [(.3, .35), (.3, .35), (.3, .35)], "#3a2a30", n=5, caps=("round", "round"), hint=Y)
    want = dict(Hips=(0, 13, -6), Chest=(0, 13, 8), Head=(0, 13, 18), Trail=(0, 13, -18), TrailTip=(0, 13, -27))
    sides(want, "Limb", (5, 10, 10))
    return done(dict(m=m, want=want, paint=[(lambda a: a.s < -.25, belly, [color], ("body",))]), "rig_floating", ("skin", [color]))


def octopus(color="#b0503a"):
    m = Cage()
    light = shade(color, 1.35)
    for i, a in enumerate(np.linspace(0, 2 * math.pi, 8, endpoint=False) + .39):
        c, n = math.cos(a), math.sin(a)
        curl = 1 if i % 2 else -1
        pts = [(c * 4, 6, n * 4), (c * 11, 3.2, n * 11), (c * 18, 2.2, n * 18), (c * 23 - n * 3 * curl, 2.2, n * 23 + c * 3 * curl), (c * 25 - n * 7 * curl, 3.5, n * 25 + c * 7 * curl),
               (c * 22 - n * 9 * curl, 4.4, n * 22 + c * 9 * curl)]
        P, S = path(pts, [(3.2, 2.4), (2.6, 2.0), (2.0, 1.5), (1.4, 1.1), (.9, .8), (.3, .3)], 10)
        tube(m, P, S, color, n=7, caps=(None, "point"), hint=Y, tag="arm")
    tube(m, curve([(0, 3, 0), (0, 9, -1), (0, 16, -2.5), (0, 22, -4.5), (0, 26, -6.5)], 7), [(8, 8), (9.5, 9), (10, 9.6), (9.4, 9.2), (7.8, 7.6), (5.4, 5.2), (2.5, 2.5)], color, n=12,
         caps=("flat", "round"), tag="mantle")
    for sx in (1, -1):
        blob(m, (sx * 5.2, 11.5, 6.6), (2.0, 1.8, 1.2), "#f2c84b", n=6, k=3, axis=unit((sx * .6, 0, 1)), tag="eye")
        blob(m, (sx * 5.7, 11.5, 7.6), (1.6, .5, .5), EYE, n=6, k=3, axis=unit((sx * .6, 0, 1)), tag="eye")
    q = dict(m=m, want=dict(Hips=(0, 0, 0), Body=(0, 8, 0), Top=(0, 18, -2)), paint=[(lambda a: a.s < -.3, light, [color], ("arm",))])
    return done(q, "rig_blob", ("skin", [color, light]))


# ---------------------------------------------------------------- plants and things
def tree():
    """A tree that walks: a trunk with a face, two branches for arms, roots for feet, a crown of leaves."""
    bark, dark, leaf, leaf2 = "#6b4a32", "#4a3222", "#3f7a3a", "#5a9a4a"
    m, side = Cage(), Cage()
    rng = np.random.default_rng(11)
    tube(m, curve([(0, 0, 0), (0, 12, .5), (0, 26, 0), (0, 40, -.5), (0, 50, 0)], 7), [(9, 9, 9, 2, .12), (7.6, 7.6, 7.6, 2, .1), (7.0, 7.0, 7.0, 2, .1), (6.8, 6.8, 6.8, 2, .1),
                                                                                    (6.4, 6.4, 6.4, 2, .1), (5.6, 5.6, 5.6, 2, .1), (4.8, 4.8, 4.8, 2, .1)], bark, n=10, caps=("flat", None),
         hint=Z, tag="trunk")
    for a in np.linspace(0, 2 * math.pi, 5, endpoint=False) + .3:
        P, S = path([(math.cos(a) * 4, 6, math.sin(a) * 4), (math.cos(a) * 10, 2.5, math.sin(a) * 10), (math.cos(a) * 15, .6, math.sin(a) * 15)], [(3, 3), (2.2, 2.0), (.6, .6)], 5)
        tube(m, P, S, bark, n=6, caps=(None, "point"), hint=Y)
    P, S = path([(5, 36, 0), (12, 34, 2), (18, 31, 4), (22, 20, 8)], [(3.4, 3.4), (3.0, 3.0), (2.5, 2.5), (1.6, 1.6)], 7)
    tube(side, P, S, bark, n=7, caps=(None, "round"), tag="arm")
    for d in ((3, -4, 2), (-2, -5, 3), (1, -3, -2)):
        horn(side, [(22, 20, 8), (22 + d[0], 20 + d[1], 8 + d[2])], .9, .1, bark, n=4)
    horn(side, [(13, 33.5, 2.5), (16, 39, 0), (17, 43, -1)], 1.3, .1, bark, n=5)
    mirror(side)
    m.merge(side)
    for _ in range(16):
        c = (rng.uniform(-14, 14), rng.uniform(51, 71), rng.uniform(-10, 10))
        blob(m, c, (rng.uniform(8.5, 11), rng.uniform(7, 9.5), rng.uniform(8.5, 11)), leaf if rng.random() < .6 else leaf2, n=8, k=4, axis=Y, tag="leaves")
    for sx in (1, -1):
        blob(m, (sx * 3, 34, 6.2), (1.5, 1.4, .8), "#f2c84b", n=6, k=3, tag="eye")
        horn(m, [(sx * 1.2, 36.4, 6.6), (sx * 5, 37.2, 5.8)], .9, .3, dark, n=4)
    blob(m, (0, 26.5, 6.4), (3.0, 1.3, .9), "#1e1612", n=6, k=3)
    want = dict(Hips=(0, 20, 0), Chest=(0, 36, 0), Head=(0, 52, 0), Trail=(0, 12, 0), TrailTip=(0, 4, 0))
    sides(want, "Limb", (6, 36, 0))
    return done(dict(m=m, want=want, paint=[(lambda a: np.sin(np.arctan2(a.s, a.c) * 7) > .6, dark, [bark], ("trunk",))]), "rig_floating", ("leaves", [leaf, leaf2]))


def shrub():
    leaf, leaf2 = "#3f7a3a", "#5a9a4a"
    m = Cage()
    rng = np.random.default_rng(5)
    for a in np.linspace(0, 2 * math.pi, 6, endpoint=False):
        P, S = path([(math.cos(a) * 3, 6, math.sin(a) * 3), (math.cos(a) * 8, 2, math.sin(a) * 8), (math.cos(a) * 11, .4, math.sin(a) * 11)], [(1.6, 1.6), (1.2, 1.2), (.4, .4)], 4)
        tube(m, P, S, "#6b4a32", n=5, caps=(None, "point"), hint=Y)
    for _ in range(12):
        c = (rng.uniform(-9, 9), rng.uniform(9, 22), rng.uniform(-9, 9))
        blob(m, c, (rng.uniform(5, 7.5),) * 3, leaf if rng.random() < .6 else leaf2, n=8, k=4, axis=unit(rng.normal(size=3)), tag="leaves")
    blob(m, (0, 15, 0), (11, 9, 11), leaf, n=10, k=5, axis=Y)
    for sx in (1, -1):
        blob(m, (sx * 4, 16, 10.6), (1.4, 1.4, .8), "#f2c84b", n=6, k=3, tag="eye")
    return done(dict(m=m, want=dict(Hips=(0, 0, 0), Body=(0, 10, 0), Top=(0, 20, 0)), paint=[]), "rig_blob", ("leaves", [leaf, leaf2]))


def mushroom(cap="#8a5a9a"):
    stalk = "#e4dccb"
    m = Cage()
    tube(m, [(0, 0, 0), (0, 3, 0), (0, 12, 0), (0, 21, 0)], [(7, 7, 7, 2, .08), (6, 6), (4.8, 4.8), (4.4, 4.4)], stalk, n=10, caps=("flat", None), hint=Z, tag="stalk")
    tube(m, [(0, 17.5, 0), (0, 20.5, 0), (0, 24.5, 0), (0, 29, 0), (0, 32, 0)], [(10, 10), (16.5, 16.5, 16.5, 2, .03), (15.5, 15.5), (11.5, 11.5), (6.5, 6.5)], cap, n=16, caps=("flat", "flat"), hint=Z, tag="cap")
    for sx in (1, -1):
        blob(m, (sx * 2.2, 13, 4.3), (.9, 1.1, .5), EYE, n=6, k=3, tag="eye")
    spots = [(.55, 0.3), (.62, 1.4), (.5, 2.6), (.7, 3.6), (.58, 4.7), (.72, 5.6), (.85, 1.0), (.85, 3.2), (.88, 5.0)]
    def spotted(a):
        ang = np.arctan2(a.s, a.c)
        hit = np.zeros_like(a.u, bool)
        for u0, a0 in spots:
            hit |= ((a.u - u0) / .06) ** 2 + (np.angle(np.exp(1j * (ang - a0))) / .32) ** 2 < 1
        return hit
    q = dict(m=m, want=dict(Hips=(0, 0, 0), Body=(0, 12, 0), Top=(0, 24, 0)), paint=[(lambda a: a.u < .22, shade(cap, .7), [cap], ("cap",)), (spotted, shade(cap, 1.45), [cap], ("cap",))])
    return done(q, "rig_blob", ("cap", [cap, shade(cap, .7), shade(cap, 1.45)]))


def mimic():
    """A chest with teeth, a tongue and eyes."""
    wood, dark, metal = "#7a5230", "#4a3222", "#c9a03c"
    m = Cage()
    box(m, (-16, 0, -10), (16, 13, 10), wood, 1.2, tag="box")
    box(m, (-15, 13, -9), (15, 17, 9), "#3a1a22", .6)
    box(m, (-16, 17, -11), (16, 21.5, 9), wood, 1.0, tag="lid")
    tube(m, [(-16, 21.5, -1), (-15, 21.5, -1), (15, 21.5, -1), (16, 21.5, -1)], [(8.2, 4.4, .2, 2.2), (9.6, 5.2, .2, 2.2), (9.6, 5.2, .2, 2.2), (8.2, 4.4, .2, 2.2)], wood, n=12,
         caps=("flat", "flat"), hint=Y, tag="lid")
    for x in (-11, 11):
        box(m, (x - .9, -.2, -10.4), (x + .9, 13.2, 10.4), metal, .5, n=8)
        box(m, (x - .9, 16.8, -11.4), (x + .9, 21.8, 9.4), metal, .5, n=8)
        tube(m, [(x - .9, 21.5, -1), (x + .9, 21.5, -1)], [(9.9, 5.5, .2, 2.2), (9.9, 5.5, .2, 2.2)], metal, n=12, caps=("flat", "flat"), hint=Y)
    box(m, (-1.6, 13, 9.4), (1.6, 18, 10.8), metal, .4, n=8)
    for x in np.linspace(-13, 13, 9):
        horn(m, [(x, 13, 8.3), (x, 15.5, 8.6)], .8, .05, WHITE, n=3)
        horn(m, [(x + 1.5, 17.2, 7.6), (x + 1.5, 14.8, 8.0)], .8, .05, WHITE, n=3)
    tube(m, curve([(3, 14, 4), (5, 12.5, 11), (7, 9, 15), (7, 6, 17)], 6), [(2.6, 1.0)] * 4 + [(2.2, .9), (1.4, .7)], "#c8525a", n=8, caps=("flat", "round"), hint=Y)
    for sx in (1, -1):
        blob(m, (sx * 6, 24, 4.8), (1.6, 1.6, 1.0), "#f2c84b", n=6, k=3, tag="eye")
        blob(m, (sx * 6, 24, 5.6), (.5, 1.4, .6), EYE, n=6, k=3, tag="eye")
    return done(dict(m=m, want=dict(Hips=(0, 0, 0), Body=(0, 13, 0), Top=(0, 22, 0)), paint=[]), "rig_blob", None)


def rug():
    red, gold, blue = "#8f2f2f", "#c9a03c", "#2f4f8f"
    m = Cage()
    rows = []
    for z in np.linspace(-26, 18, 8):
        rows.append([(x, 1.0 + .5 * math.sin(z * .4 + x * .2), z) for x in np.linspace(-17, 17, 6)])
    slab(m, rows, 1.8, red, tag="rug")
    tube(m, [(-17, 4.6, 22), (17, 4.6, 22)], [(4.6, 4.6), (4.6, 4.6)], red, n=10, caps=("flat", "flat"), hint=Y, tag="roll")
    for x in np.linspace(-15, 15, 8):
        horn(m, [(x, .6, -26.5), (x, .4, -29)], .45, .2, gold, n=3)
    q = dict(m=m, want=dict(Hips=(0, 0, -10), Body=(0, 2, 8), Top=(0, 6, 24)),
             paint=[(lambda a: (np.abs(a.x) > 13.5) | (a.z < -23) | (a.z > 15), gold, [red], ("rug",)), (lambda a: (np.abs(a.x) + np.abs(a.z + 4) * .6 < 9) & (a.y > 0), blue, [red], ("rug",)),
                    (lambda a: (np.abs(a.x) + np.abs(a.z + 4) * .6 < 4) & (a.y > 0), gold, [blue], ("rug",)), (lambda a: np.sin(a.x * .9) > .5, gold, [red], ("roll",))])
    return done(q, "rig_blob", None)


def flying_sword():
    steel, edge, gold, grip = "#aab4c2", "#6c7686", "#c9a03c", "#5e3e24"
    m = Cage()
    tube(m, [(0, 14, 0), (0, 32, 0), (0, 48, 0), (0, 55, 0)], [(2.5, .9, .9, 2.6), (2.4, .85, .85, 2.6), (2.1, .8, .8, 2.6), (.3, .3, .3)], steel, n=8, caps=("flat", "point"), hint=Z, tag="blade")
    tube(m, [(-8, 12.5, 0), (-6, 12.5, 0), (6, 12.5, 0), (8, 12.5, 0)], [(1.4, 1.4), (1.1, 1.1), (1.1, 1.1), (1.4, 1.4)], gold, n=8, caps=("round", "round"), hint=Y)
    tube(m, [(0, 3.5, 0), (0, 7, 0), (0, 11, 0)], [(1.3, 1.3), (1.5, 1.5), (1.3, 1.3)], grip, n=8, caps=("flat", "flat"), hint=Z)
    blob(m, (0, 2.2, 0), 2.2, gold, n=8, k=4, axis=Y)
    want = dict(Hips=(0, 12, 0), Chest=(0, 26, 0), Head=(0, 40, 0), Trail=(0, 8, 0), TrailTip=(0, 3, 0))
    sides(want, "Limb", (7, 12, 0))
    return done(dict(m=m, want=want, paint=[(lambda a: np.abs(a.c) < .25, edge, [steel], ("blade",))]), "rig_floating", None)


BEASTS = {"wolf": wolf, "horse": horse, "spider": spider, "crab": lambda: spider("#c8683a", "#c8683a", claws=True, crab=True),
          "scorpion": lambda: spider("#a8763e", "#a8763e", claws=True, sting=True), "bird": lambda: flyer("bird"), "bat": flyer, "wasp": lambda: flyer("wasp"),
          "slime": ooze, "dog": dog, "cat": cat, "rat": rat, "bear": bear, "owlbear": lambda: bear(owl=True), "boar": boar, "sheep": sheep, "bull": bull,
          "big_cat": big_cat, "lion": lambda: big_cat(mane=True), "tiger": lambda: big_cat(stripes=True), "winged_lion": lambda: big_cat(mane=True, wings=True),
          "deer": deer, "goat": lambda: deer(goat=True), "elephant": elephant, "rhino": rhino, "triceratops": lambda: rhino(frill=True), "crocodile": crocodile, "frog": frog,
          "ape": ape, "griffon": griffon, "pegasus": lambda: horse(wings=True), "unicorn": lambda: horse(horn_=True), "drake": drake,
          "chicken": chicken, "tyrant_lizard": raptor, "axe_beak": lambda: raptor("axebeak"), "ghost": ghost, "wisp": wisp, "fire_elemental": lambda: elemental("fire"),
          "water_elemental": lambda: elemental("water"), "air_elemental": lambda: elemental("air"), "snake": snake,
          "cobra": lambda: snake("#a8904a", hood=True), "shark": fish, "octopus": octopus, "tree": tree, "shrub": shrub, "mushroom": mushroom, "mimic": mimic, "rug": rug,
          "flying_sword": flying_sword, "gel_cube": lambda: ooze("#9fd6c8", cube=True), "dragon_young": lambda: wyrm(1.0, elder=True), "dragon_wyrmling": wyrm}


def make(name):
    """A creature's finished mesh (subdivided, coloured), its joints, rig template and colour feature."""
    b = BEASTS[name]()
    b["mesh"] = colour(b["q"])
    return b
