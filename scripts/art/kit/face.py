"""The painted face of the kit's heads (style "E"), drawn on the FINISHED mesh.

The head's voxels carry only broad forms (skull, brow ridge, eye sockets, nose, lips, chin, ears); the eyes, brows and mouth are
not voxels. `smooth.py` calls `subdivide()` after the smoothing and the decimation: where the face map has an edge the triangles
are split until they are a fraction of a voxel across, and every face of the face region takes the colour the map has at its centre
(`colour_at`). The colours are the kit's exact ones (EYE, EYE_WHITE, HAIR for brows, MOUTH, LIP), so colour features
(skin: SKIN / MOUTH / BELLY / LIP, hair: HAIR) still find them.

The map is drawn by code from `spec` (figure.py `Figure.face_spec`), in cell units of the head's voxels (u: sideways from the
middle, v: up from the chin's row, both divided by `s = n / 22`). Every shape is a signed distance or an analytic curve and is
rasterised at 24 pixels to the unit, so the map has no stair steps: it is the same at any size of the head.
"""
import math

import numpy as np

# Colour names of the map (0 = skin: the face keeps the colour it has).
SKIN_, EYE, WHITE, BROW, MOUTH, LIP, YELLOW, IVORY = range(8)
PPU = 24                      # pixels of the map to one voxel (of the 22-voxel head)
U_MAX, V_MAX = 10.0, 17.0     # the map covers u in [-U_MAX, U_MAX], v in [0, V_MAX] (units of s)


def _smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def stroke(U, V, pts, widths):
    """Distance field (< 0 inside) of a tapered stroke through the polyline `pts` with a width at each point."""
    pts = np.asarray(pts, float)
    best = np.full(U.shape, 1e9)
    for (p, q), (wa, wb) in zip(zip(pts[:-1], pts[1:]), zip(widths[:-1], widths[1:])):
        d = q - p
        l2 = float(d @ d)
        t = np.clip(((U - p[0]) * d[0] + (V - p[1]) * d[1]) / max(l2, 1e-9), 0, 1)
        px, py = p[0] + t * d[0], p[1] + t * d[1]
        dist = np.hypot(U - px, V - py) - (wa + (wb - wa) * t) / 2
        best = np.minimum(best, dist)
    return best


def curve(f, a, b, n=24):
    xs = np.linspace(a, b, n)
    return [(x, f(x)) for x in xs]


def ellipse(U, V, cu, cv, ru, rv):
    return ((U - cu) / ru) ** 2 + ((V - cv) / rv) ** 2 < 1


def make_map_special(spec):
    """The face map of the heads that are no people's: a goblin (big yellow eyes, thick brows, a wide grin with two fangs), a troll (small
    deep eyes under a heavy brow, a wide mouth), a skull (sockets, a nose hole, teeth) and a dragon's or a kobold's (slit eyes at the sides of the
    head, nostrils and the mouth's seam on the snout's end)."""
    nx, ny = int(2 * U_MAX * PPU), int(V_MAX * PPU)
    us = (np.arange(nx) + .5) / PPU - U_MAX
    vs = V_MAX - (np.arange(ny) + .5) / PPU
    U, V = np.meshgrid(us, vs)
    lab = np.zeros(U.shape, np.uint8)
    race = spec["race"]
    s = spec["n"] / 22.0
    eu, ev_, mv = spec["eye_u"] / s, spec["eye_v"] / s, spec["mouth_v"] / s
    cu = np.abs(U)

    def put(mask, colour):
        lab[mask] = colour
    if race == "goblin":
        for sg in (-1, 1):
            lu, lv = (U - sg * eu) * sg, V - ev_
            eye = ((lu / 3.0) ** 2 + (lv / 2.1) ** 2 < 1) & (lv < 2.1 - .35 * np.clip(lu / 3.0, -1, 1) * 1.0)
            put(eye, YELLOW)
            put(eye & (((lu + .9) / .62) ** 2 + (lv / 1.5) ** 2 < 1), EYE)                  # the pupil: a slit towards the nose
            put(~eye & (np.abs(lu) < 3.4) & (lv > 1.55 + .25 * lu) & (lv < 2.55 + .25 * lu) & (np.abs(lu) < 3.1), MOUTH)     # the lid: a thick slanted line
            bu = np.abs(lu + .2) < 3.8
            put(bu & (lv > 2.6 + .45 * lu) & (lv < 3.7 + .45 * lu) & (lu > -2.6), MOUTH)               # the brow: slanting down to the nose
        grin = np.abs(V - (mv + .25 * (cu / 4.2) ** 2 * -1)) < .34
        put(grin & (cu < 4.6), MOUTH)
        for sg in (-1, 1):
            put(ellipse(U, V, sg * 2.4, mv - .25, .55, .95) & (V < mv + .05), IVORY)                                 # the fangs, pointing up
    elif race == "troll":
        for sg in (-1, 1):
            lu, lv = (U - sg * eu) * sg, V - ev_
            eye = ((lu / 1.9) ** 2 + (lv / 1.0) ** 2 < 1)
            put(eye, WHITE)
            put(eye & (lu ** 2 + lv ** 2 < .8 ** 2), EYE)
            put(stroke(lu, lv, [(3.4, 2.7), (1.2, 2.1), (-2.6, 1.3)], [.9, 1.15, .8]) < 0, MOUTH)                  # a heavy brow slanting down to the nose
        xs = np.linspace(-4.7, 4.7, 20)
        put(stroke(U, V, [(x, mv - .5 * (x / 4.7) ** 2 + .25) for x in xs], [.7 - .35 * abs(x) / 4.7 for x in xs]) < 0, MOUTH)    # a wide mouth, its corners down
        put(stroke(U, V, [(x, mv - .95) for x in (-2.4, 2.4)], [.35, .35]) < 0, MOUTH)                          # the lower lip's crease
    elif race == "skull":
        for sg in (-1, 1):
            lu, lv = (U - sg * eu) * sg, V - ev_
            put(((lu / 2.9) ** 2 + ((lv - .1) / 2.3) ** 2 < 1) & (lv < 2.0 + .35 * lu), EYE)                    # the sockets
        put((np.abs(U) < 1.3 * (1 - (V - (mv + 2.3)) / 2.6 * .6)) & (V > mv + 1.0) & (V < mv + 3.1), EYE)            # the nose hole
        teeth = (np.abs(V - mv) < 1.15) & (cu < 4.4)
        put(teeth & (np.abs(((U + 20) % 1.45) - .72) < .24), EYE)                                                # the gaps between the teeth
        put((np.abs(V - mv) < .17) & (cu < 4.4), EYE)
    else:                                                                                                             # dragon, kobold
        for sg in (-1, 1):
            lu, lv = (U - sg * 7.0) * sg, V - 13.0
            eye = ((lu / 2.3) ** 2 + (lv / 1.45) ** 2 < 1) & (lv < 1.45 - .5 * (lu / 2.3))
            put(eye, YELLOW)
            put(eye & ((lu / .5) ** 2 + (lv / 1.5) ** 2 < 1), EYE)                                                   # a slit pupil
            put(stroke(lu, lv, [(3.0, 2.3), (0.5, 2.1), (-2.6, 1.5)], [.5, .8, .6]) < 0, MOUTH)                     # the brow, slanting down to the nose
            put(ellipse(U, V, sg * 2.0, 9.4, .6, .45), EYE)                                                           # the nostrils on the snout's end
        put((np.abs(V - 7.0) < .28) & (cu < 4.9), MOUTH)                                                              # the mouth's seam
    return lab, us, vs


def make_map(spec):
    """The face map: an int array [rows (v from the top), columns (u from the left)] of colour names, drawn for `spec`."""
    if spec.get("race") in ("goblin", "troll", "skull", "dragon"):
        return make_map_special(spec)
    nx, ny = int(2 * U_MAX * PPU), int(V_MAX * PPU)
    us = (np.arange(nx) + .5) / PPU - U_MAX
    vs = V_MAX - (np.arange(ny) + .5) / PPU
    U, V = np.meshgrid(us, vs)
    lab = np.zeros(U.shape, np.uint8)
    fem, race = spec["fem"], spec.get("race")
    brow = spec.get("brow", 1.0)
    s = spec["n"] / 22.0

    def put(mask, colour):
        lab[mask] = colour

    # in the map's own units (one unit = a voxel of the 22-voxel head): the spec's cell numbers are divided by s
    eu, ev_ = spec["eye_u"] / s, spec["eye_v"] / s
    ek = {"elf": 1.14, "dwarf": .92, "orc": .88}.get(race, 1.0) * (.95 if fem else 1.0)
    slant = {"elf": .30, "orc": -.05, "dwarf": .04}.get(race, .06)           # outer corner higher by this share of the half width
    a = 2.15 * ek                                                           # the eye's half width
    top, low = 1.18 * ek * (1.0 if fem else 1.0), .62 * ek
    if race == "orc":
        top *= .9
    # --- lips: a gentle shade round the mouth line (a woman's fuller and redder, calm)
    mv = spec["mouth_v"] / s
    hw = {"elf": 2.5, "dwarf": 3.4, "orc": 3.4}.get(race, 2.9) * (0.9 if fem else 1.0)
    cu = np.abs(U)
    smile = .22 * (cu / hw) ** 2
    mline = mv + smile
    # the lips: a thin crescent under the line (women: also over it), following it, the colour a shade darker (women: redder)
    gap = .16
    w_l = hw * (.82 if fem else .66)
    tl = (.95 if fem else .62) * np.clip(1 - (U / w_l) ** 2, 0, 1) ** .7
    put((cu < w_l) & (V < mline - gap) & (V > mline - gap - tl), LIP)
    if fem:
        w_u = hw * .76
        tu = .62 * np.clip(1 - (U / w_u) ** 2, 0, 1) ** .7
        put((cu < w_u) & (V > mline + gap) & (V < mline + gap + tu), LIP)
    # the mouth line: thin, slightly curved up at the corners, tapering to soft ends
    taper = np.clip(1 - (cu / hw) ** 3, 0, 1)
    thick = (.58 if fem else .52) * (.35 + .65 * taper ** .6)
    put((np.abs(V - mline) < thick / 2) & (cu < hw) & (taper > 0.02), MOUTH)
    # --- eyes and brows, both sides
    for sg in (-1, 1):
        lu = (U - sg * eu) * sg                                   # towards the outer corner positive
        lv = V - ev_
        # the eye's own frame, tilted by the slant
        ang = math.atan(slant)
        x = lu * math.cos(ang) + lv * math.sin(ang)
        y = -lu * math.sin(ang) + lv * math.cos(ang)
        # almond: upper lid arches (its peak towards the inner side), the lower lid is flatter
        t = np.clip(x / a, -1, 1)
        up = top * np.clip((1 - t * t), 0, 1) ** .75 * np.clip(1 - .20 * t, .6, 1.2)
        dn = low * np.clip((1 - t * t), 0, 1) ** .9
        inside = (np.abs(x) < a) & (y < up) & (y > -dn)
        put(inside, WHITE)
        # the iris: a disc touched by the lids, a little towards the inner side; a catchlight
        ir = 1.02 * ek
        ix, iy = 0.0, .02
        disc = np.hypot(x - ix, (y - iy) * 1.0) < ir
        put(inside & disc, EYE)
        cl = np.hypot(x - ix - ir * .36, y - iy - ir * .42) < .17
        put(inside & disc & cl, WHITE)
        # the upper lid line: a stroke along the arch, thicker towards the outer corner, a flick outwards on women and elves
        xs = np.linspace(-a * 1.0, a * 1.0, 28)
        tt = np.clip(xs / a, -1, 1)
        ys = top * np.clip(1 - tt * tt, 0, 1) ** .75 * np.clip(1 - .20 * tt, .6, 1.2)
        wid = (.46 if fem else .34) * (.6 + .5 * (xs + a) / (2 * a))
        pts = [(px, py + wid_ / 2 * .55) for px, py, wid_ in zip(xs, ys, wid)]
        flick = (.9 if fem else 0.0) + (.5 if race == "elf" else 0.0)
        wlist = list(wid)
        if flick:
            pts.append((a + .55 * flick, ys[-1] + .26 * flick))
            wlist.append(.12)
        d = stroke(x, y, pts, wlist)
        put(d < 0, EYE)
        # the lower lid: a faint line in the mouth's shade
        xs2 = np.linspace(-a * .9, a * .95, 14)
        t2 = np.clip(xs2 / a, -1, 1)
        d2 = stroke(x, y, [(px, -low * np.clip(1 - tt_ * tt_, 0, 1) ** .9 - .05) for px, tt_ in zip(xs2, t2)], [.14] * 14)
        put((d2 < 0) & (lab != EYE), MOUTH)
        # the brow: a tapered stroke from over the inner corner outwards, on the ridge, arching a little, in the hair's colour
        bu0, bu1 = eu - a * 1.05, eu + a * 1.55
        bv = ev_ + 2.35 + .12 * brow + (.15 if fem else 0) + (.1 if race == "dwarf" else 0)
        arch = {"elf": .55, "dwarf": .12, "orc": .1}.get(race, .38) + (.12 if fem else 0)
        rise = {"elf": .70, "dwarf": .15, "orc": -.05}.get(race, .12)               # the outer end higher or lower than the inner
        thick_b = {"elf": .50, "dwarf": 1.1, "orc": 1.15}.get(race, .9) * (.72 if fem else 1.0) * (.9 + .12 * min(brow, 1.6))
        bs = np.linspace(0, 1, 22)
        bx = bu0 + (bu1 - bu0) * bs
        by = bv + arch * 4 * bs * (1 - bs) * .8 * (1 - .25 * bs) + rise * bs * .5 - .1 * (1 - bs) * (0 if race != "orc" else -1)
        bw = thick_b * (1.0 - .72 * bs ** 1.6) * (.5 + .5 * np.clip(bs * 6, 0, 1) ** .5 + .0)
        d = stroke(sg * U, V, list(zip(bx, by)), list(bw))
        put(d < 0, BROW)
    return lab, us, vs


_MAPS = {}


def face_map(spec):
    key = repr(sorted(spec.items()))
    if key not in _MAPS:
        _MAPS[key] = make_map(spec)
    return _MAPS[key][0]


def label_at(lab, u, v, s):
    """The map's colour name at (u, v) in cells (arrays or numbers)."""
    ix = np.clip(((np.asarray(u) / s + U_MAX) * PPU).astype(int), 0, lab.shape[1] - 1)
    iy = np.clip(((V_MAX - np.asarray(v) / s) * PPU).astype(int), 0, lab.shape[0] - 1)
    return lab[iy, ix]


def mixed(lab, u0, u1, v0, v1, s):
    """Does the map change inside the box (cells)?"""
    ix0 = int(np.clip((u0 / s + U_MAX) * PPU, 0, lab.shape[1] - 1))
    ix1 = int(np.clip((u1 / s + U_MAX) * PPU, 0, lab.shape[1] - 1)) + 1
    iy0 = int(np.clip((V_MAX - v1 / s) * PPU, 0, lab.shape[0] - 1))
    iy1 = int(np.clip((V_MAX - v0 / s) * PPU, 0, lab.shape[0] - 1)) + 1
    box = lab[iy0:iy1, ix0:ix1]
    return box.size > 0 and box.min() != box.max()


def region(spec, u, v, s):
    """Is the point inside the map's reach?"""
    return abs(u) < U_MAX * s and 0 <= v < V_MAX * s
