"""Tails for the mesh bodies that have one (`bodies.py` `tail`): a tiefling's long and thin with a spade at its tip, a dragonborn's thick and
tapering to a point. Each is a piece of its own (slot `tail`), not part of the body's file: the engine sways pieces, never the body, and a
piece can be hidden by what is worn over it (a robe, a dress, a cloak: `hides`), so the tail goes under long clothes.

The tail grows from the small of the back (between the belt and the seat), its root on the hips' bone, then a sway chain of `BONES` bones
down its length (stiff: it keeps the curve it was built in, swinging a little as the hips turn), kept off the legs and the back by colliders.
Its texture is drawn from the body's own skin (texels the body's skin mask takes), with a mask of its own over them: the look's skin colour
(or a dragonborn's scales) tints it as it tints the body. The tiefling's spade is the horns' dark colour and is not tinted.

Sizes after the old voxel kit's (`lowpoly.py` `tail`): a tiefling's about half the height long, root about 1.3 % of the height round; a
dragonborn's longer and three times as thick at the root, trailing nearly level toward the ground."""
import io
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bodies as B  # noqa: E402
import garments as G  # noqa: E402
import meshbody as mb  # noqa: E402

BONES = 6                 # sway bones down a tail
TEX = 256                 # the tail's texture (skin above, the spade's horn colour below)
SKIN_V = .75              # the skin's share of the texture (from the top)

# Each kind: its length along its curve and its radius at the root and the tip (parts of the standing height), the curve (t, back, down,
# side: as parts of the curve's own span, scaled to the length), ring sides, and the spade (length, width, thickness) or none.
KINDS = {
    "thin": dict(length=.46, r0=.013, r1=.0035, sides=10, rings=30,
                 path=[(0, 0, 0, 0), (.1, .07, .03, 0), (.25, .16, .13, .005), (.45, .25, .27, .015), (.65, .34, .36, .03), (.82, .43, .39, .045),
                       (1.0, .52, .36, .06)],
                 spade=(.06, .04, .006), sway=dict(stiffness=.7, damping=.9, gravity=1.0, radius=.006, across=0.0)),
    "thick": dict(length=.6, r0=.036, r1=.003, sides=12, rings=30,
                  path=[(0, 0, 0, 0), (.15, .1, .07, 0), (.35, .22, .19, .005), (.6, .38, .31, .015), (.8, .53, .36, .03), (1.0, .68, .38, .045)],
                  spade=None, sway=dict(stiffness=.75, damping=.9, gravity=1.0, radius=.01, across=0.0)),
}
ROOT_DROP = .035          # the root below the hips' joint
ROOT_IN = .6              # and this much of its radius inside the back
RODS = [("LeftUpLeg", "LeftLeg"), ("RightUpLeg", "RightLeg"), ("LeftLeg", "LeftFoot"), ("RightLeg", "RightFoot"), ("Hips", "Spine01")]
CLEAR = .006              # the built chain clears its colliders by this much (parts of the height)
NO_TAIL = {"satyr"}       # figures on a tailed body that have none
HIDDEN_BY = ("robe", "dress", "cloak")   # the styles a tail goes under


def kind_of(bid):
    return B.BODIES[bid].get("tail")


def curve(body, k):
    """The tail's centre line (n x 3, from the root) and its frames (tangent, side, up) per ring."""
    H = body.height()
    hips = body.joint("Hips")
    y_r = hips[1] - ROOT_DROP * H
    band = (np.abs(body.P[:, 0]) < .03 * H) & (np.abs(body.P[:, 1] - y_r) < .012 * H)
    z_back = body.P[band, 2].min()
    root = np.array([0, y_r, z_back + k["r0"] * ROOT_IN * H])
    p = np.array(k["path"], float)
    pts = np.c_[p[:, 3], -p[:, 2], -p[:, 1]]
    seg = np.linalg.norm(np.diff(pts, axis=0), axis=1)
    pts = pts * (k["length"] * H / seg.sum())
    # (resampled evenly along its length, smoothed by a Catmull-Rom spline through the given points)
    fine = []
    P_ = np.r_[pts[:1] * 2 - pts[1:2], pts, pts[-1:] * 2 - pts[-2:-1]]
    for i in range(1, len(P_) - 2):
        for t in np.linspace(0, 1, 12, endpoint=False):
            a, b, c, d = P_[i - 1], P_[i], P_[i + 1], P_[i + 2]
            fine.append(.5 * ((2 * b) + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (-a + 3 * b - 3 * c + d) * t ** 3))
    fine.append(pts[-1])
    fine = np.array(fine)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(fine, axis=0), axis=1))]
    u = np.linspace(0, s[-1], k["rings"])
    C = np.c_[[np.interp(u, s, fine[:, j]) for j in range(3)]].T + root
    tan = np.gradient(C, axis=0)
    tan = mb.unit(tan)
    side = np.array([1.0, 0, 0])
    frames = []
    for t in tan:
        up = mb.unit(np.cross(side, t))
        side = mb.unit(np.cross(t, up))
        frames.append((t, side, up))
    return C, frames, u / u[-1]


def build(bid, body, out, full):
    """The tail of body `bid` into out/models (its file and its mask); returns its piece definition, or None for a body without one."""
    kind = kind_of(bid)
    if not kind:
        return None
    from PIL import Image, ImageFilter
    spec = B.BODIES[bid]
    p = spec["ids"][1]
    k = KINDS[kind]
    H = body.height()
    C, frames, t = curve(body, k)
    r = (k["r0"] + (k["r1"] - k["r0"]) * t ** (.8 if kind == "thick" else 1.0)) * H
    r[0] *= 1.08
    n, m = k["sides"], len(C)
    P, UV, Tr, sv = [], [], [], []
    for i in range(m):
        tg, sd, up = frames[i]
        for j in range(n + 1):
            a = 2 * np.pi * j / n
            # (a little flattened from above: a tail rests on its belly)
            P.append(C[i] + (sd * np.cos(a) + up * np.sin(a) * .9) * r[i])
            UV.append((j / n, t[i] * SKIN_V * .97))
            sv.append(t[i])
    for i in range(m - 1):
        for j in range(n):
            a, b = i * (n + 1) + j, (i + 1) * (n + 1) + j
            Tr += [[a, b, a + 1], [a + 1, b, b + 1]]
    # (closed at the root, inside the back, and at the tip)
    for i, flip in ((0, True), (m - 1, False)):
        c = len(P)
        P.append(C[i])
        UV.append((.5, t[i] * SKIN_V * .97))
        sv.append(t[i])
        for j in range(n):
            a = i * (n + 1) + j
            Tr.append([c, a + 1, a] if flip else [c, a, a + 1])
    if k["spade"]:
        L, Wd, th = (x * H for x in k["spade"])
        tg, sd, up = frames[-1]
        base = C[-1] - tg * .2 * L
        # (an arrowhead, flat across: base, barbs a third along, the point)
        outline = [(0, .25), (.32, .5), (1.0, 0), (.32, -.5), (0, -.25)]
        ring = [base + tg * a * L + sd * b * Wd for a, b in outline]
        c0 = len(P)
        for q in ring:
            P.append(q)
            UV.append((.5 + (q - base) @ sd / Wd * .4, SKIN_V + .05 + .2 * ((q - base) @ tg / L)))
            sv.append(1.0)
        top, bot = base + tg * .35 * L + up * th, base + tg * .35 * L - up * th
        for q in (top, bot):
            P.append(q)
            UV.append((.5, SKIN_V + .12))
            sv.append(1.0)
        nt, nb_ = c0 + len(ring), c0 + len(ring) + 1
        for j in range(len(ring)):
            a, b = c0 + j, c0 + (j + 1) % len(ring)
            Tr += [[nt, a, b], [nb_, b, a]]
    P, UV, T, sv = np.array(P), np.array(UV), np.array(Tr), np.array(sv)
    N = mb.vertex_normals(P, T)
    # weights: the root on the hips; down the tail its chain, the root's share fading over the first bone
    jn = body.jnames
    nj = len(jn)
    s_bone = np.linspace(.1, 1.0, BONES + 1)
    heads = [C[np.clip(np.searchsorted(t, s_bone), 0, m - 1)]]
    bones, idx = G.chain_bones(body, [list(h) for h in heads], "Tail", "Hips")
    n_all = nj + len(bones)
    sdown = np.clip((sv - s_bone[0]) / (s_bone[1] - s_bone[0]), 0, None)
    rows = G.chain_rows(n_all, sdown, np.zeros(len(P)), idx, False)
    root = np.clip(1 - sv / s_bone[0], 0, 1)
    rows *= (1 - root)[:, None]
    rows[:, jn.index("Hips")] += root
    J, W = G.top4(rows)
    # the texture: skin texels of the body's own picture (the ones its skin mask takes fully), so the masked mean, which the tint divides
    # by, is the body's; below, the spade's colour (the horns', or the skin darkened)
    pic = np.asarray(full.convert("RGB"))
    # (a build has its body's skin mask: it writes none of its own)
    mp = B.BODIES[spec.get("base", bid)]["ids"][1]
    skin_m = np.asarray(Image.open(f"{out}/models/{mp}_skin_mask.png").convert("L").resize((pic.shape[1], pic.shape[0])))
    take = pic[skin_m > 200]
    rng = np.random.default_rng(7)
    hs = int(TEX * SKIN_V)
    tex = np.zeros((TEX, TEX, 3), np.uint8)
    tex[:hs] = take[rng.integers(0, len(take), hs * TEX)].reshape(hs, TEX, 3)
    tex[:hs] = np.asarray(Image.fromarray(tex[:hs]).filter(ImageFilter.GaussianBlur(1.2)))
    horn = None
    if getattr(body, "horns", None) is not None and len(body.horns):
        kk, _ = _nearest(body.horns, body.P)
        uv = body.UV[np.unique(kk)]
        hh, ww = pic.shape[:2]
        _, vmax = _strip()
        cols = pic[np.clip((uv[:, 1] * vmax * hh).astype(int), 0, hh - 1), np.clip((uv[:, 0] * ww).astype(int), 0, ww - 1)]
        horn = np.median(cols, 0)
    spade = horn if horn is not None else take.mean(0) * .45
    tex[hs:] = np.clip(spade + rng.normal(0, 6, (TEX - hs, TEX, 3)), 0, 255).astype(np.uint8)
    mask = np.zeros((TEX, TEX), np.uint8)
    mask[:hs] = 255
    jpg = io.BytesIO()
    Image.fromarray(tex).save(jpg, "JPEG", quality=88)
    Image.fromarray(mask).save(f"{out}/models/{p}_tail_mask.png", optimize=True)
    name = f"{p}_tail"
    nbytes = mb.write_piece(f"{out}/models/{name}.glb", body, name, P, N, T, J, W, UV=UV, image=jpg.getvalue(), mime="image/jpeg", bones=bones)
    sway = dict(k["sway"], colliders=colliders(body, heads[0]))
    print(f"  models/{name}.glb: {len(P)} vertices, {len(T)} triangles, {nbytes // 1024} KB, {len(bones)} sway bones")
    return dict(id=name, name=f"Tail ({spec['name'].lower()})", file=f"models/{name}.glb", height=spec["height"],
                features=[dict(name="skin", shades=[], mask=f"models/{p}_tail_mask.png")], part=dict(slot="tail", style="tail"), sway=sway)


def colliders(body, chain):
    """The legs' and the lower back's rods, each as thick as the body round it but thinner where the built chain passes nearer, so the
    settled tail rests where it was built."""
    H = body.height()
    rods = G.colliders(body, body.P[body.in_zones("thigh", "shin", "pelvis", "waist")], RODS, pct=80, back=[("Hips", "Spine01")])
    out = []
    pts = np.asarray(chain[1:], float)
    for c in rods:
        a, b = body.joint(c["bone"]), body.joint(c["to"])
        ab = b - a
        tt = np.clip(((pts - a) @ ab) / (ab @ ab), 0, 1)
        d = np.linalg.norm(pts - (a + tt[:, None] * ab), axis=1).min()
        rr = min(c["radius"] * H, d - CLEAR * H)
        out.append(dict(c, radius=round(float(max(rr, .01 * H) / H), 4)))
    return out


def _nearest(A, B_):
    k = np.empty(len(A), int)
    d = np.empty(len(A))
    for s in range(0, len(A), 2048):
        D = ((A[s:s + 2048, None] - B_[None]) ** 2).sum(-1)
        k[s:s + 2048] = D.argmin(1)
        d[s:s + 2048] = np.sqrt(D.min(1))
    return k, d


def _strip():
    import meshfigures as MF
    return MF.strip_layout()


def hide_under(pieces):
    """The pieces a tail goes under (robes, dresses, the cloak) hide it."""
    for d in pieces:
        if d["part"].get("style") in HIDDEN_BY or d["part"].get("slot") == "cloak":
            d["part"]["hides"] = sorted(set(d["part"].get("hides", [])) | {"tail"})
    return pieces
