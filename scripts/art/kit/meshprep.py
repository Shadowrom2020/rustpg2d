"""What a supplied base mesh needs before it is a kit body (`meshbody.Body`, the body's `bodies.py` entry), so the races' files come in as
they are and the rest of the pipeline sees every body alike:

- **A head far denser than the human's made lighter** (`head_tris`: the gnomes' modelled faces).
- **Painted undershirts kept off the neck** (`neck_skin`: a top painted up to the collar's line shows grey round the neck, where the
  outfits leave the body file's skin): the picture's texels under the neck that are not skin are filled from the skin round them.
- **Split corners welded** (`weld`: a file whose every triangle has its own corners): vertices of the same place and texture coordinate
  become one, their normals averaged.
- **The armature's scale folded in**: a skeleton under a node scaled to centimetres (`0.01`) gets that scale into its bones' places, so
  the written files have bones in model units and no scaled node; clip translations take it through `Body.k`.
- **End bones added** where a rig has none (`LeftHand_End`, `RightHand_End`, `LeftToe_end`, `RightToe_end`: the fist and the shoes measure
  along them): plain nodes, no vertex weighs on them, placed along their parent bone's length to the mesh's own fingertips and toes as
  the human's are.
- **Clips trimmed** (`trim`): the chair sit of the 24-bone files (`Chair_Sit_Idle_M`) leans forward, elbows on the knees, for seven of
  its ten seconds: its first upright second and a quarter is the sit (as the human's upright `sit_straight`; skirts and cloaks are
  fitted to an upright sitter).
- **Clips under the set's names** (`clip_names`: `Chair_Sit_Idle_M` read as `sit_straight`), **clips borrowed** from another body's file
  (`borrow`: moved by bone, `meshclips.retarget`) and **walks played in place** (`in_place`: the hips' way forward over the clip taken
  out, its sway kept). These change what `body.src.clips()` answers, so the clip file and the garments' fitted weights read the same clips."""
import os

import numpy as np

import meshbody as mb

HERE = os.path.dirname(os.path.abspath(__file__))
# Where an end bone lies, as a share of its parent bone's reach to the mesh's tip along it (the human's: the hand's end at about three
# quarters of the fingers' reach, the toes' end at four fifths of the way from the toes' joint to the tip).
END_SHARE = {"Hand_End": .74, "Toe_end": .8}


def prepare(body, spec):
    """Called by `meshbody.Body` with the body's `bodies.py` entry, once its mesh and nodes are read and scaled."""
    body.names, body.parent = list(body.names), dict(body.parent)
    if spec.get("weld"):
        weld(body)
    fold_scale(body)
    body.rest = body.world()
    body._labels()
    if spec.get("head_tris"):
        lighter_head(body, spec["head_tris"])
    add_ends(body)
    body.rest = body.world()
    clips_of_body(body, spec)
    if spec.get("neck_skin"):
        skin_at_neck(body)


def weld(body, eps=1e-6):
    """Vertices of the same place and texture coordinate made one (normals averaged); triangles left without area dropped."""
    key = np.c_[np.round(body.P / eps), np.round(body.UV / eps)].astype(np.int64)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    inv = inv.ravel()
    N = np.zeros((len(first), 3))
    np.add.at(N, inv, body.N)
    n0 = len(body.P)
    body.P, body.UV, body.J, body.W = body.P[first], body.UV[first], body.J[first], body.W[first]
    body.N = mb.unit(N)
    T = inv[body.T]
    keep = (T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 0] != T[:, 2])
    body.T = T[keep]
    print(f"  welded {n0} vertices into {len(body.P)}, {int((~keep).sum())} triangles without area dropped")


def lighter_head(body, target):
    """A head modelled far denser than the human's (the gnomes' faces) collapsed to about `target` triangles (`meshsimplify`: the
    vertices kept are the head's own; its texture seams and everything below the head stay as they are)."""
    import meshsimplify as S
    head = body.in_zones("head")
    n = int((body.tri_zone() == mb.ZONES.index("head")).sum())
    if n <= target:
        return
    b = S.simplify_body(body, len(body.T) - n + target, ~head)
    for k in ("P", "N", "UV", "J", "W", "T"):
        setattr(body, k, getattr(b, k))
    body._labels()
    print(f"  the head: {n} triangles made {int((body.tri_zone() == mb.ZONES.index('head')).sum())}")


def fold_scale(body):
    """A non-bone node above the skeleton with a uniform scale (Meshy's `Armature` at 0.01): its scale moved into every node below it."""
    joints = set(body.joints)
    for i, n in enumerate(body.nodes):
        s = n.get("scale")
        if i in joints or not s or np.allclose(s, 1, atol=1e-6):
            continue
        assert np.allclose(s, s[0], rtol=1e-4), f"{body.names[i]}: an uneven scale {s}"
        s = float(s[0])
        below = []

        def walk(k):
            for c in body.nodes[k].get("children", []):
                below.append(c)
                walk(c)
        walk(i)
        for c in below:
            if "translation" in body.nodes[c]:
                body.nodes[c]["translation"] = [float(x) * s for x in body.nodes[c]["translation"]]
        del n["scale"]
        # (a bone's world matrix was the folded one times the scale: the inverse binds take the scale from the left)
        under = np.isin(body.joints, below)
        body.ibm[under, :3, :] *= s
        body.k *= s
        print(f"  {body.names[i]}'s scale {s} folded into {len(below)} nodes")


def add_ends(body):
    """The end bones a rig lacks, as plain nodes under their parents."""
    rest = body.world()
    for side in ("Left", "Right"):
        for end, parent, zone in (("Hand_End", "Hand", "hand"), ("Toe_end", "ToeBase", "foot")):
            name = side + end
            if name in body.names:
                continue
            pi = body.names.index(side + parent)
            M = rest[pi]
            o = M[:3, 3]
            scale = np.linalg.norm(M[:3, 1])
            y = M[:3, 1] / scale
            sel = body.in_zones(zone) & (body.side == side) & ((body.P - o) @ y > 0)
            reach = ((body.P[sel] - o) @ y).max()
            length = END_SHARE[end] * reach / scale
            body.nodes.append({"name": name, "translation": [0.0, float(length), 0.0]})
            body.nodes[pi]["children"] = list(body.nodes[pi].get("children", [])) + [len(body.nodes) - 1]
            body.names.append(name)
            body.parent[len(body.nodes) - 1] = pi
            print(f"  added {name}: {reach * END_SHARE[end] * 100:.1f} cm along {side + parent}")


def detrend(tracks, node):
    """`node`'s translation track with its way along x and z over the clip taken out (in place), the sway kept."""
    out = []
    for tr in tracks:
        n, path, t, v, interp = tr
        if n == node and path == "translation":
            v = v.copy()
            f = (t - t[0]) / max(t[-1] - t[0], 1e-9)
            for c in (0, 2):
                v[:, c] -= f * (v[-1, c] - v[0, c])
        out.append((n, path, t, v, interp))
    return out


def plain_skel(g):
    """A file's skeleton (`meshclips.Skel`) with a scaled armature's scale folded into the places below it (rotations stay rotations for
    `retarget`), and that scale."""
    import meshclips as mc
    sk = mc.Skel.of_file(g)
    k = 1.0
    for i, n in enumerate(sk.nodes):
        sc = n.get("scale")
        if i in g.j["skins"][0]["joints"] or not sc or np.allclose(sc, 1, atol=1e-6):
            continue
        k = float(sc[0])
        n.pop("scale")
        below = []

        def walk(j):
            for c in sk.nodes[j].get("children", []):
                below.append(c)
                walk(c)
        walk(i)
        for c in below:
            if "translation" in sk.nodes[c]:
                sk.nodes[c]["translation"] = [x * k for x in sk.nodes[c]["translation"]]
    return sk, k


def trimmed(tracks, t0, t1):
    """The part of a clip from `t0` to `t1` seconds, starting at 0."""
    import meshclips as mc
    out = []
    for tr in tracks:
        n, path, t, v, interp = tr
        keep = (t > t0) & (t < t1)
        tt = np.r_[t0, t[keep], t1]
        vv = np.array([mc.sample(tr, x) for x in tt])
        out.append((n, path, tt - t0, vv, interp))
    return out


def borrowed(dst_glb, path, clip):
    """A clip of another body's file moved onto `dst_glb`'s skeleton (by bone) as tracks in the files' own units."""
    import meshclips as mc
    g = mb.Glb(path if os.path.isabs(path) else f"{HERE}/{path}")
    src, ks = plain_skel(g)
    dst, kd = plain_skel(dst_glb)
    times, frames = mc.retarget(src, g.clips()[clip], dst, k_src=ks)
    tracks = []
    for n in sorted({n for f in frames for n in f}):
        for p in ("rotation", "translation"):
            if any(p in f.get(n, {}) for f in frames):
                rest = dst_glb.nodes[n].get(p, [0, 0, 0, 1] if p == "rotation" else [0, 0, 0])
                v = np.array([np.asarray(f[n][p]) / (kd if p == "translation" else 1) if p in f.get(n, {}) else rest for f in frames], float)
                tracks.append((n, p, np.asarray(times, float), v, "LINEAR"))
    return tracks


def clips_of_body(body, spec):
    """The source's clips as the set names them, with borrowed ones and walks in place; `body.src.clips()` answers these from now on."""
    g = body.src
    raw = mb.Glb.clips(g)
    names = spec.get("clip_names", {})
    out = {names.get(k, k): v for k, v in raw.items()}
    for name, (path, clip) in spec.get("borrow", {}).items():
        out[name] = borrowed(g, path, clip)
        print(f"  {name}: {clip} of {os.path.basename(path)} moved onto this skeleton")
    hips = g.names.index("Hips")
    for name in spec.get("in_place", ()):
        out[name] = detrend(out[name], hips)
    for name, (t0, t1) in spec.get("trim", {}).items():
        out[name] = trimmed(out[name], t0, t1)
    g.clips = lambda: dict(out)


def seat_height(body, skel, frames):
    """The lowest point of the seat (the pelvis and the thighs' upper half) in each frame, skinned as the engine does."""
    import meshclips as mc
    sel = body.in_zones("pelvis") | (body.in_zones("thigh") & (body.along("thigh", body.P)[0] < .6))
    seat = body.copy()
    keep = np.where(sel)[0]
    seat.P, seat.J, seat.W = body.P[keep], body.J[keep], body.W[keep]
    return mc.lowest_per_frame(seat, skel, frames)


def on_seat(body, skel, frames, height):
    """A chair sit raised as a whole so the seat is at `height` (the chairs' seat, which the human's sit fits): a short body's feet hang
    instead of its seat sinking into the chair."""
    low = seat_height(body, skel, frames)
    up = height - float(np.mean(low))
    hips = skel.names.index("Hips")
    p = skel.parent.get(hips)
    Pw = skel.world({})[p] if p is not None else np.eye(4)
    u = np.linalg.inv(Pw[:3, :3]) @ np.array([0, 1.0, 0])
    out = []
    for pose in frames:
        pose = {n: dict(d) for n, d in pose.items()}
        d = pose.setdefault(hips, {})
        tr = np.asarray(d.get("translation", skel.nodes[hips].get("translation", [0, 0, 0])), float)
        d["translation"] = tr + u * up / max(np.linalg.norm(Pw[:3, :3] @ u), 1e-9)
        out.append(pose)
    print(f"  the seat was at {np.mean(low) * 100:.1f} cm: raised {up * 100:.1f} cm to the chairs' {height * 100:.1f} cm")
    return out


# The human's head as a share of its standing height (crown to the neck joint): a race's head pieces are sized by its own head against
# this (`Body.head_k`, read by `headpieces.Head`), so a dwarf's or a gnome's hats and hair fit a head larger for its height.
HUMAN_HEAD = {False: 0.1723, True: 0.1757}


def head_k(body, female):
    hz = body.in_zones("head")
    top = body.P[hz, 1].max()
    return (top - body.joint("neck")[1]) / body.height() / HUMAN_HEAD[female]


def ear_test(body, margin=.006):
    """A test of points (rest positions) for the pointed ears: beside the skull (wider than its front half at that height by `margin`
    and more), behind the face, between the jaw and the crown. Head pieces leave them out (`headpieces.shell`): hair, hats and hoods
    stop round them and the ears stand out through."""
    hz = body.in_zones("head")
    P = body.P[hz]
    top = P[:, 1].max()
    neck = body.joint("neck")[1]
    cz = (P[:, 2].max() + P[:, 2].min()) / 2
    ys = np.linspace(neck, top, 40)
    step = ys[1] - ys[0]
    front = P[P[:, 2] > cz + .01]
    w = np.array([np.abs(front[np.abs(front[:, 1] - y) < step, 0]).max(initial=0) for y in ys])
    # (the skull's width never narrows between the jaw and the brow where an ear would be: the widest of the slices round each)
    w = np.maximum.reduce([np.roll(w, k) for k in (-1, 0, 1)])
    jaw = neck + .35 * (top - neck)
    # (the ears' heights: the slices where the head stands out beside its front half the most, round the widest; a skull wider behind
    # than in front, a gnome's, stands out a little all the way up and is no ear)
    back = P[P[:, 2] < cz + .02]
    out = np.array([np.abs(back[np.abs(back[:, 1] - y) < step, 0]).max(initial=0) for y in ys]) - w
    out[(ys < jaw) | (ys > top)] = 0
    k = int(np.argmax(out))
    lo = hi = k
    while lo > 0 and out[lo - 1] > .35 * out[k]:
        lo -= 1
    while hi < len(ys) - 1 and out[hi + 1] > .35 * out[k]:
        hi += 1
    y0, y1 = ys[lo] - step, ys[hi] + step

    def test(Q):
        Q = np.asarray(Q)
        wy = np.interp(Q[:, 1], ys, w)
        return (np.abs(Q[:, 0]) > wy + margin) & (Q[:, 2] < cz + .02) & (Q[:, 1] > max(jaw, y0)) & (Q[:, 1] < y1)
    return test


# Horns (`horns`): the head's surface less than this share of the height through (along the inward normal) above the eyes, in pieces
# reaching the top of the head (an ear is thin too, but lower); with `HORN_RINGS` rings of their neighbours.
HORN_THIN = .035
HORN_RINGS = 1


def thickness(P, T, O, D, chunk=256):
    """How far from each point `O` along `D` the surface (P, T) is next met (inf where it is not)."""
    V0 = P[T[:, 0]]
    E1, E2 = P[T[:, 1]] - V0, P[T[:, 2]] - V0
    out = np.full(len(O), np.inf)
    for s in range(0, len(O), chunk):
        o, d = O[s:s + chunk, None, :], D[s:s + chunk, None, :]
        p = np.cross(d, E2[None])
        det = (E1[None] * p).sum(-1)
        ok = np.abs(det) > 1e-12
        inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
        tv = o - V0[None]
        u = (tv * p).sum(-1) * inv
        q = np.cross(tv, E1[None])
        v = (d * q).sum(-1) * inv
        t = (E2[None] * q).sum(-1) * inv
        hit = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 1e-4)
        out[s:s + chunk] = np.where(hit, t, np.inf).min(1)
    return out


def neighbours(T, n):
    """Each vertex's neighbours (a list of index arrays)."""
    pairs = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    pairs = np.r_[pairs, pairs[:, ::-1]]
    pairs = pairs[np.argsort(pairs[:, 0], kind="stable")]
    cut = np.searchsorted(pairs[:, 0], np.arange(n + 1))
    return [pairs[cut[k]:cut[k + 1], 1] for k in range(n)]


def horn_mask(body):
    """The horns' vertices (a mask over the body's): see `HORN_THIN`."""
    P, T = body.P, body.T
    H = body.height()
    hz = body.in_zones("head")
    top, neck = P[hz, 1].max(), body.joint("neck")[1]
    eye = neck + .55 * (top - neck)
    N = mb.vertex_normals(P, T)
    tz = body.tri_zone() == mb.ZONES.index("head")
    idx = np.where(hz & (P[:, 1] > eye))[0]
    th = thickness(P, T[tz], P[idx] - N[idx] * 1e-4, -N[idx])
    thin = np.zeros(len(P), bool)
    thin[idx] = th < HORN_THIN * H
    near = neighbours(T, len(P))
    # (the thin parts, each a piece of its own: a horn reaches the top of the head, an ear does not)
    seen = np.zeros(len(P), bool)
    horn = np.zeros(len(P), bool)
    for s in np.where(thin)[0]:
        if seen[s]:
            continue
        part, stack = [], [s]
        seen[s] = True
        while stack:
            k = stack.pop()
            part.append(k)
            for m in near[k]:
                if thin[m] and not seen[m]:
                    seen[m] = True
                    stack.append(m)
        if P[part, 1].max() > neck + .85 * (top - neck) and len(part) > 8:
            horn[part] = True
    for _ in range(HORN_RINGS):
        grow = horn.copy()
        for k in np.where(horn)[0]:
            grow[near[k]] = True
        horn = grow & hz & (P[:, 1] > eye)
    return horn


def tusk_mask(body):
    """The tusks' vertices (`tusks`): ivory in the picture (light, little colour) in the front of the face between the nose and the chin."""
    import io
    from PIL import Image
    img = np.asarray(Image.open(io.BytesIO(mb.Glb.base_colour(body.src))).convert("RGB")).astype(float) / 255
    n = img.shape[0]
    uv = body.UV
    c = img[np.clip((uv[:, 1] * n).astype(int), 0, n - 1), np.clip((uv[:, 0] * n).astype(int), 0, n - 1)]
    mx, mn = c.max(1), c.min(1)
    sat = (mx - mn) / np.maximum(mx, 1e-6)
    luma = c @ np.array([.299, .587, .114])
    P = body.P
    hz = body.in_zones("head")
    top, neck = P[hz, 1].max(), body.joint("neck")[1]
    nose = P[hz][np.argmax(P[hz, 2])]
    z0, z1 = P[hz, 2].min(), P[hz, 2].max()
    face = hz & (P[:, 2] > z1 - .3 * (z1 - z0)) & (P[:, 1] < nose[1]) & (P[:, 1] > neck + .2 * (top - neck)) & (np.abs(P[:, 0]) < .3 * (z1 - z0))
    return face & (luma > .5) & (sat < .35)


def head_prep(body, spec):
    """What `headpieces.Head` reads of a race's body: its head's size against the human's, and its ears' test when they are pointed.
    Horns (`horns`) leave the head's zone first (`horn_mask`: the head is measured and its pieces fitted without them, which then leave
    room round them, `body.horns` their points); the tusks' points are `body.tusks`."""
    if spec.get("horns") and not hasattr(body, "horns"):
        m = horn_mask(body)
        body.horns = body.P[m].copy()
        body.zone[m] = mb.ZONES.index("horn")
    if spec.get("tusks") and not hasattr(body, "tusks"):
        body.tusks = body.P[tusk_mask(body)].copy()
    body.dragon = bool(spec.get("dragon"))
    body.head_k = head_k(body, spec["female"])
    if spec.get("ears"):
        body.ear_test = ear_test(body)
    return body


def ears(body):
    """The ears' vertices (a mask), for looking at them."""
    return ear_test(body)(body.P) & body.in_zones("head")


def skin_at_neck(body, margin=.012):
    """The body's picture with what is not skin under the neck (the chest's and the neck's foot's triangles above the collar's line and `margin` of the height
    below it: what the body file shows) filled from the skin round it. Made when the picture is first read (`meshfigures.pictures`,
    once the collar is cut); the masks are found in the patched picture, so the patch takes the creator's skin tone."""
    import io
    from PIL import Image, ImageDraw
    g = body.src
    raw = mb.Glb.base_colour(g)
    done = {}

    def patched():
        if "png" in done:
            return done["png"]
        if not hasattr(body, "collar"):
            return raw
        img = Image.open(io.BytesIO(raw)).convert("RGB")
        n = img.size[0]
        C = body.P[body.T].mean(1)
        z = body.tri_zone()
        low = (z == mb.ZONES.index("chest")) | ((z == mb.ZONES.index("head")) & (C[:, 1] < body.joint("neck")[1]))
        sel = low & (body.collar(C) > -margin * body.height())
        m = Image.new("L", img.size, 0)
        d = ImageDraw.Draw(m)
        for t in body.T[sel]:
            d.polygon([(float(body.UV[k][0]) * n, float(body.UV[k][1]) * img.size[1]) for k in t], fill=255)
        under = np.asarray(m) > 0
        k, _ = mb.skin_mask(img, {})
        skin = np.asarray(k) > 128
        bad = under & ~skin
        # (filled from skin only: the shirt beside the neck is no source)
        a = np.asarray(img)
        out = np.where(bad[..., None], mb.fill_between_islands(a, skin), a)
        print(f"  {int(bad.sum())} texels under the neck that were no skin filled with skin ({100 * bad.sum() / max(under.sum(), 1):.0f} % of the neck)")
        done["png"] = mb.image_bytes(Image.fromarray(out))
        return done["png"]
    g.base_colour = patched
