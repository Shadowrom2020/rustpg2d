"""A mesh body's clip file (`meshbody.py`): every clip the game plays, on that body's own skeleton, in one file without a mesh
(`<body>_clips.glb`, the definition's `clip_files`).

- **Its own clips** come as the base mesh has them, scaled with it.
- **A clip another body has** (the other sex's, the same bone names) is moved across by bone: each bone turns in the world as it turns
  there from its rest (`retarget`: the world rotation's change from rest is kept, so a hand that points its thumb up there does here);
  the hips move as there, scaled by the hips' heights.
- **The kit's own clips** (`kit_clips.glb`: the smith's blow, hoeing, sitting upright, kneading, reading, carrying, the spear's rest and
  walk, sweeping) the same way from the kit's skeleton (same bone names).
- **Feet on the ground**: every key of a clip that stands, walks, sits or lies is raised or lowered so the lowest point of the body
  (skinned on the CPU as the engine does) is on the ground; a jump keeps its own heights.
- Each clip is resampled at 30 keys a second for the turns (linear, spherical) and written with the names `bodies.py` gives."""
import numpy as np

import meshbody as mb


def qmul(a, b):
    x1, y1, z1, w1 = a[..., 0], a[..., 1], a[..., 2], a[..., 3]
    x2, y2, z2, w2 = b[..., 0], b[..., 1], b[..., 2], b[..., 3]
    return np.stack([w1 * x2 + x1 * w2 + y1 * z2 - z1 * y2, w1 * y2 - x1 * z2 + y1 * w2 + z1 * x2, w1 * z2 + x1 * y2 - y1 * x2 + z1 * w2,
                     w1 * w2 - x1 * x2 - y1 * y2 - z1 * z2], -1)


def mat_quat(M):
    """A rotation matrix's quaternion (x, y, z, w)."""
    m = M
    tr = m[0, 0] + m[1, 1] + m[2, 2]
    if tr > 0:
        s = np.sqrt(tr + 1.0) * 2
        q = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, 0.25 * s]
    elif m[0, 0] > m[1, 1] and m[0, 0] > m[2, 2]:
        s = np.sqrt(1.0 + m[0, 0] - m[1, 1] - m[2, 2]) * 2
        q = [0.25 * s, (m[0, 1] + m[1, 0]) / s, (m[0, 2] + m[2, 0]) / s, (m[2, 1] - m[1, 2]) / s]
    elif m[1, 1] > m[2, 2]:
        s = np.sqrt(1.0 + m[1, 1] - m[0, 0] - m[2, 2]) * 2
        q = [(m[0, 1] + m[1, 0]) / s, 0.25 * s, (m[1, 2] + m[2, 1]) / s, (m[0, 2] - m[2, 0]) / s]
    else:
        s = np.sqrt(1.0 + m[2, 2] - m[0, 0] - m[1, 1]) * 2
        q = [(m[0, 2] + m[2, 0]) / s, (m[1, 2] + m[2, 1]) / s, 0.25 * s, (m[1, 0] - m[0, 1]) / s]
    q = np.array(q)
    return q / np.linalg.norm(q)


def slerp(a, b, t):
    d = np.dot(a, b)
    if d < 0:
        b, d = -b, -d
    if d > 0.9995:
        r = a + (b - a) * t
        return r / np.linalg.norm(r)
    th = np.arccos(min(d, 1.0))
    return (np.sin((1 - t) * th) * a + np.sin(t * th) * b) / np.sin(th)


def sample(track, time):
    _, path, t, v, interp = track
    if time <= t[0]:
        return v[0]
    if time >= t[-1]:
        return v[-1]
    k = int(np.searchsorted(t, time)) - 1
    f = (time - t[k]) / max(t[k + 1] - t[k], 1e-9)
    if interp == "STEP":
        return v[k]
    if path == "rotation":
        return slerp(v[k], v[k + 1], f)
    return v[k] + (v[k + 1] - v[k]) * f


class Skel:
    """A skeleton to pose: nodes (name, rest TRS, parent), scaled."""

    def __init__(self, nodes, names, parent):
        self.nodes, self.names, self.parent = nodes, names, parent
        self.order = []
        seen = set()

        def visit(i):
            if i in seen:
                return
            p = parent.get(i)
            if p is not None:
                visit(p)
            seen.add(i)
            self.order.append(i)
        for i in range(len(nodes)):
            visit(i)

    @staticmethod
    def of_body(body):
        return Skel(body.nodes, body.names, body.parent)

    @staticmethod
    def of_file(g, k=1.0):
        nodes = []
        for n in g.nodes:
            n = dict(n)
            if "translation" in n:
                n["translation"] = [x * k for x in n["translation"]]
            nodes.append(n)
        return Skel(nodes, g.names, g.parent)

    def local(self, i, pose):
        n = dict(self.nodes[i])
        n.update(pose.get(i, {}))
        return mb.trs(n)

    def world(self, pose):
        """World matrices for `pose` {node: {translation|rotation|scale: value}}."""
        W = [None] * len(self.nodes)
        for i in self.order:
            L = self.local(i, pose)
            p = self.parent.get(i)
            W[i] = L if p is None else W[p] @ L
        return np.array(W)


def pose_at(tracks, time):
    pose = {}
    for tr in tracks:
        pose.setdefault(tr[0], {})[tr[1]] = sample(tr, time)
    return pose


def duration(tracks):
    return max(tr[2][-1] for tr in tracks)


def times_of(tracks, fps=30):
    d = duration(tracks)
    n = max(2, int(round(d * fps)) + 1)
    return np.linspace(0, d, n)


def own(src_tracks, k, times=None):
    """A clip of the body's own file as frames {node: (rotations, translations)} at `times` (translations scaled by `k`)."""
    times = times_of(src_tracks) if times is None else times
    frames = []
    for t in times:
        pose = pose_at(src_tracks, t)
        for n, d in pose.items():
            if "translation" in d:
                d["translation"] = np.asarray(d["translation"]) * k
        frames.append(pose)
    return times, frames


def retarget(src, src_tracks, dst, k_src=1.0, times=None):
    """A clip of skeleton `src` moved onto skeleton `dst` (both `Skel`, matched by bone name): each bone's world rotation changes from its
    rest as the source's does; the hips' place moves as the source's, scaled by the hips' heights. Returns (times, frames)."""
    times = times_of(src_tracks) if times is None else times
    rest_s, rest_d = src.world({}), dst.world({})
    names = [n for n in dst.names if n in src.names and n]
    idx_s = {n: src.names.index(n) for n in names}
    idx_d = {n: dst.names.index(n) for n in names}
    hips = "Hips"
    hs = rest_s[idx_s[hips]][1, 3]
    hd = rest_d[idx_d[hips]][1, 3]
    animated = {src.names[tr[0]] for tr in src_tracks}
    frames = []
    for t in times:
        pose = pose_at(src_tracks, t)
        for n, d in pose.items():
            if "translation" in d:
                d["translation"] = np.asarray(d["translation"]) * k_src
        Ws = src.world(pose)
        out = {}
        Wd = [None] * len(dst.nodes)
        for i in dst.order:
            name = dst.names[i]
            p = dst.parent.get(i)
            Pw = np.eye(4) if p is None else Wd[p]
            L = dst.local(i, {})
            if name in idx_s and name in animated:
                j = idx_s[name]
                Rw = Ws[j][:3, :3] @ rest_s[j][:3, :3].T @ rest_d[i][:3, :3]
                Rl = Pw[:3, :3].T @ Rw
                L = L.copy()
                L[:3, :3] = Rl
                d = {"rotation": mat_quat(Rl)}
                if name == hips:
                    pw = rest_d[i][:3, 3] + (Ws[j][:3, 3] - rest_s[j][:3, 3]) * (hd / hs)
                    pl = np.linalg.inv(Pw) @ np.r_[pw, 1]
                    L[:3, 3] = pl[:3]
                    d["translation"] = pl[:3]
                out[i] = d
            Wd[i] = Pw @ L
        frames.append(out)
    return times, frames


def turn_onto(a, b):
    """The rotation matrix turning direction `a` onto direction `b` (the shortest way)."""
    a, b = mb.unit(np.asarray(a, float)), mb.unit(np.asarray(b, float))
    v = np.cross(a, b)
    c = float(np.dot(a, b))
    if np.linalg.norm(v) < 1e-9:
        return np.eye(3)
    K = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + K + K @ K / (1 + c)


def knees_in(skel, frames, keep):
    """A sitting clip with the knees drawn together: each thigh turned so its knee's distance from the middle (beyond its hip joint) is
    `keep` of what it was, the shin keeping its turn in the world (so the foot comes in under the knee). For a body in a skirt, whose
    cloth cannot reach across knees a hip's width and more apart."""
    names = skel.names
    out = []
    for pose in frames:
        pose = {n: dict(d) for n, d in pose.items()}
        for side in ("Left", "Right"):
            up, leg = names.index(side + "UpLeg"), names.index(side + "Leg")
            Wd = skel.world(pose)
            hip, knee = Wd[up][:3, 3], Wd[leg][:3, 3]
            d = knee - hip
            # (the knee's way out from the hip joint, measured from the hip joint's own side)
            d2 = d.copy()
            d2[0] = d[0] * keep
            R = turn_onto(d, d2)
            leg_world = Wd[leg][:3, :3].copy()
            new_up = R @ Wd[up][:3, :3]
            par = skel.parent.get(up)
            Pw = Wd[par][:3, :3] if par is not None else np.eye(3)
            pose.setdefault(up, {})["rotation"] = mat_quat(Pw.T @ new_up)
            pose.setdefault(leg, {})["rotation"] = mat_quat(new_up.T @ leg_world)
        out.append(pose)
    return out


def arms_out(skel, frames, deg):
    """A clip with both upper arms turned out from the body by `deg` degrees about the chest's front (the chest's way forward in that
    key), the forearms and hands with them: for a build whose belly or back would take the hanging and swinging forearms in."""
    names = skel.names
    chest = names.index("Spine")
    rest = skel.world({})
    front_rest = rest[chest][:3, :3].T @ np.array([0, 0, 1.0])
    out = []
    for pose in frames:
        pose = {n: dict(d) for n, d in pose.items()}
        Wd = skel.world(pose)
        fwd = mb.unit(Wd[chest][:3, :3] @ front_rest)
        for side, sign in (("Left", 1.0), ("Right", -1.0)):
            arm = names.index(side + "Arm")
            a = np.radians(deg) * sign
            K = np.array([[0, -fwd[2], fwd[1]], [fwd[2], 0, -fwd[0]], [-fwd[1], fwd[0], 0]])
            R = np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K
            new_up = R @ Wd[arm][:3, :3]
            par = skel.parent.get(arm)
            Pw = Wd[par][:3, :3] if par is not None else np.eye(3)
            pose.setdefault(arm, {})["rotation"] = mat_quat(Pw.T @ new_up)
        out.append(pose)
    return out


def skinned(body, skel, pose):
    """`body`'s mesh skinned in `pose` as the engine does: (points, normals)."""
    Wd = skel.world(pose)
    mats = np.array([Wd[j] @ body.ibm[k] for k, j in enumerate(body.joints)])
    Ph = np.c_[body.P, np.ones(len(body.P))]
    q = np.zeros((len(body.P), 3))
    n = np.zeros((len(body.P), 3))
    for c in range(4):
        M = mats[body.J[:, c]]
        q += body.W[:, c:c + 1] * np.einsum("nij,nj->ni", M, Ph)[:, :3]
        n += body.W[:, c:c + 1] * np.einsum("nij,nj->ni", M[:, :3, :3], body.N)
    return q, mb.unit(n)


def closest_on_triangles(p, A, B, C):
    """The closest point of each triangle (corners A, B, C: (m, 3)) to each of the points `p` (n, 3): (n, m, 3)."""
    ab, ac = B - A, C - A
    ap, bp, cp = (p[:, None, :] - X[None] for X in (A, B, C))
    d1, d2 = (ab[None] * ap).sum(-1), (ac[None] * ap).sum(-1)
    d3, d4 = (ab[None] * bp).sum(-1), (ac[None] * bp).sum(-1)
    d5, d6 = (ab[None] * cp).sum(-1), (ac[None] * cp).sum(-1)
    va, vb, vc = d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2
    den = np.maximum(va + vb + vc, 1e-18)
    res = A[None] + ab[None] * (vb / den)[..., None] + ac[None] * (vc / den)[..., None]
    outside = (va < 0) | (vb < 0) | (vc < 0)
    if outside.any():
        def seg(P0, P1):
            e = P1 - P0
            t = np.clip(((p[:, None, :] - P0[None]) * e[None]).sum(-1) / np.maximum((e * e).sum(-1), 1e-18)[None], 0, 1)
            return P0[None] + e[None] * t[..., None]
        cands = np.stack([seg(A, B), seg(B, C), seg(C, A)])
        best = np.take_along_axis(cands, (((cands - p[None, :, None, :]) ** 2).sum(-1)).argmin(0)[None, ..., None], 0)[0]
        res = np.where(outside[..., None], best, res)
    return res


# The zones a sitter's forearms and hands are kept out of (`arm_depth`), and the share of the arm's points measured.
ARM_ZONES, TRUNK_ZONES, ARM_EVERY = ("fore", "hand"), ("chest", "waist", "pelvis", "thigh"), 3


def arm_depth(body, skel, pose):
    """How deep the forearms and hands go into the trunk and thighs in `pose`, on average over their points (model units): each point's
    depth under the nearest triangle of the trunk's surface (none further than 8 cm off it)."""
    Z = mb.ZONES
    arm = np.where(np.isin(body.zone, [Z.index(z) for z in ARM_ZONES]))[0][::ARM_EVERY]
    T = body.T[np.isin(body.tri_zone(), [Z.index(z) for z in TRUNK_ZONES])]
    q, _ = skinned(body, skel, pose)
    A, B_, C = q[T[:, 0]], q[T[:, 1]], q[T[:, 2]]
    FN = mb.unit(np.cross(B_ - A, C - A))
    out = np.zeros(len(arm))
    for i in range(0, len(arm), 64):
        p = q[arm[i:i + 64]]
        cl = closest_on_triangles(p, A, B_, C)
        d2 = ((cl - p[:, None, :]) ** 2).sum(-1)
        k = d2.argmin(1)
        r = np.arange(len(p))
        s = ((p - cl[r, k]) * FN[k]).sum(1)
        out[i:i + 64] = np.maximum(-s, 0) * (np.sqrt(d2[r, k]) < .08 * body.height() / 1.75)
    return float(out.mean())


def arms_clear(body, skel, frames, target, most=30.0):
    """A sitting clip of a build (`bodies.ARMS_OUT_SIT`) with the upper arms turned out (`arms_out`) just so far that the forearms and hands
    go no deeper into its fuller trunk and thighs than its body's own do (`target`: `arm_depth` of the body's sit), at most `most` degrees.
    Returns (frames, degrees)."""
    if arm_depth(body, skel, frames[0]) <= target:
        return frames, 0.0
    lo, hi = 0.0, most
    for _ in range(7):
        mid = (lo + hi) / 2
        if arm_depth(body, skel, arms_out(skel, frames[:1], mid)[0]) <= target:
            hi = mid
        else:
            lo = mid
    return arms_out(skel, frames, hi), hi


def lowest_per_frame(body, skel, frames, P=None, every=1):
    """The lowest point of `body`'s mesh (rest positions `P`, its weights) in each frame (skinned as the engine does)."""
    P = body.P if P is None else P
    Ph = np.c_[P, np.ones(len(P))]
    sel = np.arange(0, len(P), every)
    out = []
    for pose in frames:
        Wd = skel.world(pose)
        mats = np.array([Wd[j] @ body.ibm[k] for k, j in enumerate(body.joints)])
        q = np.zeros((len(sel), 3))
        for c in range(4):
            M = mats[body.J[sel, c]]
            q += body.W[sel, c:c + 1] * np.einsum("nij,nj->ni", M, Ph[sel])[:, :3]
        out.append(q[:, 1].min())
    return np.array(out)


def ground(body, skel, frames, smooth=0):
    """Raises or lowers the hips in every frame so the lowest point is on the ground (y = 0)."""
    low = lowest_per_frame(body, skel, frames, every=3)
    if smooth:
        low = np.convolve(np.pad(low, smooth, mode="wrap"), np.ones(2 * smooth + 1) / (2 * smooth + 1), "valid")
    hips = skel.names.index("Hips")
    p = skel.parent.get(hips)
    out = []
    for pose, dy in zip(frames, low):
        pose = {n: dict(d) for n, d in pose.items()}
        d = pose.setdefault(hips, {})
        tr = np.asarray(d.get("translation", skel.nodes[hips].get("translation", [0, 0, 0])), float).copy()
        # (the hips' parent may be turned: move along its frame's world up)
        Pw = skel.world({})[p] if p is not None else np.eye(4)
        up = np.linalg.inv(Pw[:3, :3]) @ np.array([0, 1.0, 0])
        d["translation"] = tr - up * dy / max(np.linalg.norm(Pw[:3, :3] @ up), 1e-9)
        out.append(pose)
    return out, low


def write(path, body, clips):
    """Writes `clips` {name: (times, frames)} as a clip file on `body`'s skeleton (no mesh)."""
    b = mb.Bin()
    j = mb.skeleton_json(body, b, "clips", with_mesh=False)
    anims = []
    for name, (times, frames) in clips.items():
        tin = b.add(np.asarray(times, np.float32)[:, None], "SCALAR", 5126, minmax=True)
        chans, samps = [], []
        nodes = sorted({n for f in frames for n in f})
        for n in nodes:
            for path_ in ("rotation", "translation"):
                if not any(path_ in f.get(n, {}) for f in frames):
                    continue
                rest = body.nodes[n].get(path_, [0, 0, 0, 1] if path_ == "rotation" else [0, 0, 0])
                vals = np.array([f.get(n, {}).get(path_, rest) for f in frames], np.float32)
                if path_ == "rotation":
                    for i in range(1, len(vals)):
                        if np.dot(vals[i], vals[i - 1]) < 0:
                            vals[i] = -vals[i]
                out = b.add(vals, "VEC4" if path_ == "rotation" else "VEC3", 5126)
                samps.append({"input": tin, "output": out, "interpolation": "LINEAR"})
                chans.append({"sampler": len(samps) - 1, "target": {"node": n, "path": path_}})
        anims.append({"name": name, "channels": chans, "samplers": samps})
    j["animations"] = anims
    j["accessors"], j["bufferViews"] = b.accs, b.views
    j["buffers"] = [{"byteLength": len(b.data)}]
    return mb.write_glb(path, j, b.data)


def aim_at_face(body, skel, frames, reach=.5):
    """A downward stroke (the hammer's swing) aimed at a face in front instead of the ground: in every frame of the blow (from the right
    hand's highest on) whose right hand comes below
    `reach` of the standing height, the upper body is turned back (about the lowest spine bone, round the figure's side to side axis) until
    the hand is there, the turn smoothed over the clip, so the blow lands on a rock face at the waist's height with the body upright."""
    H = body.height()
    target = reach * H
    sp = skel.names.index("Spine02")
    hand = skel.names.index("RightHand")
    par = skel.parent.get(sp)
    lu, ru = skel.names.index("LeftUpLeg"), skel.names.index("RightUpLeg")

    def turned(pose, a):
        pose = {n: dict(d) for n, d in pose.items()}
        W = skel.world(pose)
        Pw = W[par][:3, :3] if par is not None else np.eye(3)
        # (round the hips' own side to side axis in this frame: the clip may stand turned)
        side = W[lu][:3, 3] - W[ru][:3, 3]
        side[1] = 0
        R = mb.rot(side / max(np.linalg.norm(side), 1e-9), -a)
        pose.setdefault(sp, {})["rotation"] = mat_quat(Pw.T @ R @ W[sp][:3, :3])
        return pose

    def hand_y(pose):
        return skel.world(pose)[hand][1, 3]
    need = np.zeros(len(frames))
    # (only the blow: from the hand's highest on; the wind-up keeps its own lean)
    top = int(np.argmax([hand_y(p) for p in frames]))
    for k, pose in enumerate(frames):
        if k < top or hand_y(pose) >= target:
            continue
        lo, hi = 0.0, np.radians(70)
        for _ in range(18):
            mid = (lo + hi) / 2
            if hand_y(turned(pose, mid)) < target:
                lo = mid
            else:
                hi = mid
        need[k] = hi
    # (held a little before and after, eased: the body straightens into the blow and back, no snap)
    n = len(need)
    w = max(1, n // 12)
    held = np.array([need[max(0, k - w):k + w + 1].max() for k in range(n)])
    kern = np.hanning(2 * w + 3)[1:-1]
    smooth = np.convolve(np.pad(held, w, mode="edge"), kern / kern.sum(), "valid")[:n]
    return [turned(p, a) if a > 1e-4 else p for p, a in zip(frames, np.maximum(smooth, need))]


def lying(body, skel, frames, lift):
    """A sleeper's still pose from a lying-down clip's last frame: turned round the upright so the head lies straight behind the figure
    (its back's way: -z), the hips where they were (the game keeps a clip's hips over the spot it draws at), raised so its lowest point
    is `lift` above the ground (a mattress). The game draws a sleeper facing away from the side the bed's head is on, its hips moved
    toward the head so the head lies on the pillow (`Pose::Lie`, `render::sleeper_place`). Returns (times, frames): two equal frames."""
    pose = {n: dict(d) for n, d in frames[-1].items()}
    names = skel.names
    W = skel.world(pose)
    at = lambda n: W[names.index(n)][:3, 3]  # noqa: E731
    head = at("Head")
    toes = [n for n in ("LeftToeBase", "RightToeBase", "LeftFoot", "RightFoot") if n in names]
    feet = np.mean([at(n) for n in toes[:2]], 0)
    d = head - feet
    # (a turn round y taking the feet-to-head line onto -z)
    a = np.arctan2(d[0], d[2]) - np.arctan2(0.0, -1.0)
    c, s = np.cos(-a), np.sin(-a)
    A = np.eye(4)
    A[:3, :3] = [[c, 0, s], [0, 1, 0], [-s, 0, c]]
    hips = names.index("Hips")
    hw = W[hips][:3, 3]
    A[:3, 3] = (hw - A[:3, :3] @ hw) * [1, 0, 1]
    p = skel.parent.get(hips)
    Pw = W[p] if p is not None else np.eye(4)
    L = skel.local(hips, pose)
    L2 = np.linalg.inv(Pw) @ A @ Pw @ L
    sc = np.linalg.norm(L2[:3, :3], axis=0)
    d_ = pose.setdefault(hips, {})
    d_["rotation"] = mat_quat(L2[:3, :3] / sc)
    d_["translation"] = L2[:3, 3]
    out, low = ground(body, skel, [pose])
    out = on_ground_raise(skel, out, lift)
    return [0.0, 1.0], [out[0], {n: dict(v) for n, v in out[0].items()}]


def on_ground_raise(skel, frames, up):
    """Every frame raised by `up` (model units) along the world's up."""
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
    return out
