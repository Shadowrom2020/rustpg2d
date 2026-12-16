"""Posing kit figures without the engine (for the body study's close-ups): a figure is a head file and the pieces it wears, all on one
skeleton; a pose is a shared clip of `kit_clips.glb` at a moment (fitted as the engine fits shared clips: the clip's rotations, the body's
own bone offsets, the hips moving by the clip's offsets scaled to the body's hip height) or a pose made here (arms raised, reaching).
`posed(fig, pose)` gives the skinned triangles with their colours."""
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)
import glbmesh  # noqa: E402
from clips import swing, turn, two_bones  # noqa: E402
from kitlib import qmat, read_glb, accessor  # noqa: E402

REPO = os.path.normpath(f"{HERE}/../../../..")
LIB = f"{REPO}/assets/starter_library/models"
CLIPS = f"{LIB}/kit_clips.glb"


def head(name):
    """A plain head's file: the kit's own `heads/` folder (hero, heroine, dwarf, halfling: no longer in the starter library), else the library's."""
    own = f"{os.path.dirname(HERE)}/heads/{name}.glb"
    return own if os.path.exists(own) else f"{LIB}/{name}.glb"


class Skeleton:
    """A file's nodes: names, parents, rest translations and rotations."""

    def __init__(self, doc):
        nodes = doc["nodes"]
        self.names = [n.get("name", "") for n in nodes]
        self.idx = {n: i for i, n in enumerate(self.names)}
        self.parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}
        self.t = [np.array(n.get("translation", [0, 0, 0]), float) for n in nodes]
        self.r = [qmat(n.get("rotation", [0, 0, 0, 1])) for n in nodes]
        self.s = [np.array(n.get("scale", [1, 1, 1]), float) for n in nodes]
        self.root = doc["skins"][0]["joints"][0] if doc.get("skins") else None

    def copy(self):
        o = Skeleton.__new__(Skeleton)
        o.names, o.idx, o.parent, o.root = self.names, self.idx, self.parent, self.root
        o.t, o.r, o.s = [t.copy() for t in self.t], [r.copy() for r in self.r], [s.copy() for s in self.s]
        return o

    def world(self):
        out = [None] * len(self.names)

        def go(i):
            if out[i] is not None:
                return out[i]
            m = np.eye(4)
            m[:3, :3] = self.r[i] * self.s[i]
            m[:3, 3] = self.t[i]
            out[i] = go(self.parent[i]) @ m if i in self.parent else m
            return out[i]
        for i in range(len(self.names)):
            go(i)
        return out

    # --- the helpers clips.Pose has, on this skeleton
    def at(self, name):
        return self.world()[self.idx[name]][:3, 3]

    def wrot(self, name):
        return self.world()[self.idx[name]][:3, :3]

    def set_world_rotation(self, i, rot):
        p = self.world()[self.parent[i]][:3, :3] if i in self.parent else np.eye(3)
        self.r[i] = p.T @ rot

    def aim(self, bone, child, to):
        i = self.idx[bone]
        w = self.world()[i]
        self.set_world_rotation(i, swing(self.at(child) - w[:3, 3], to - w[:3, 3]) @ w[:3, :3])

    def turn_world(self, bone, axis, deg):
        i = self.idx[bone]
        self.set_world_rotation(i, turn(np.asarray(axis, float), deg) @ self.world()[i][:3, :3])

    def reach(self, side, g, grip, pole):
        s, e0, w0 = self.at(f"{side}Arm"), self.at(f"{side}ForeArm"), self.at(f"{side}Hand")
        a, b = np.linalg.norm(e0 - s), np.linalg.norm(w0 - e0)
        elbow = two_bones(s, np.asarray(g, float), a, b + grip, np.asarray(pole, float))
        self.aim(f"{side}Arm", f"{side}ForeArm", elbow)
        wrist = elbow + (g - elbow) / np.linalg.norm(g - elbow) * b
        self.aim(f"{side}ForeArm", f"{side}Hand", wrist)


_CLIPS = {}


def clip_doc():
    if "doc" not in _CLIPS:
        _CLIPS["doc"], _CLIPS["bin"] = read_glb(CLIPS)
    return _CLIPS["doc"], _CLIPS["bin"]


def clip_names():
    return [a["name"] for a in clip_doc()[0]["animations"]]


def clip_length(name):
    doc, b = clip_doc()
    a = next(a for a in doc["animations"] if a["name"] == name)
    return max(float(accessor(doc, b, a["samplers"][c["sampler"]]["input"]).max()) for c in a["channels"])


def nlerp(q0, q1, f):
    if np.dot(q0, q1) < 0:
        q1 = -q1
    q = q0 * (1 - f) + q1 * f
    return q / np.linalg.norm(q)


def apply_clip(sk, name, t):
    """`sk` (a body's rest skeleton, copied) posed by clip `name` at `t` (0..1 of its length), fitted as a shared clip."""
    doc, b = clip_doc()
    cs = Skeleton(doc)
    a = next(a for a in doc["animations"] if a["name"] == name)
    length = clip_length(name)
    time = t * length
    root_name = cs.names[cs.root] if cs.root is not None else "Hips"
    st = cs.t[cs.idx[root_name]]
    dt = sk.t[sk.idx[root_name]].copy()
    hip_scale = np.linalg.norm(dt) / np.linalg.norm(st)
    for ch in a["channels"]:
        nm = cs.names[ch["target"]["node"]]
        if nm not in sk.idx:
            continue
        s = a["samplers"][ch["sampler"]]
        ti = accessor(doc, b, s["input"]).reshape(-1)
        vo = accessor(doc, b, s["output"]).astype(float)
        k = int(np.searchsorted(ti, time, side="right")) - 1
        k = max(0, min(k, len(ti) - 1))
        k2 = min(k + 1, len(ti) - 1)
        f = 0.0 if k2 == k else (time - ti[k]) / max(1e-9, ti[k2] - ti[k])
        f = min(max(f, 0.0), 1.0)
        i = sk.idx[nm]
        if ch["target"]["path"] == "rotation":
            sk.r[i] = qmat(nlerp(vo[k], vo[k2], f))
        elif ch["target"]["path"] == "translation" and nm == root_name:
            v = vo[k] * (1 - f) + vo[k2] * f
            sk.t[i] = dt + (v - st) * hip_scale
    return sk


# ---- poses made here (on the idle's first frame, so the body stands as in the clips)
def pose_rest(sk):
    return apply_clip(sk, "Idle_3", 0.0)


def pose_raised(sk):
    """Both arms raised overhead (a cheer, reaching up to a shelf): the collarbones lifted a little (a real raise lifts them), the upper
    arms up and a little out, the forearms on up."""
    sk = pose_rest(sk)
    for side, sg in (("Left", 1), ("Right", -1)):
        sk.turn_world(f"{side}Shoulder", (0, 0, 1.0), sg * 18)
    for side, sg in (("Left", 1), ("Right", -1)):
        s = sk.at(f"{side}Arm")
        up = np.array([sg * .32, 1.0, .08])
        up /= np.linalg.norm(up)
        e = s + up * np.linalg.norm(sk.at(f"{side}ForeArm") - s)
        sk.aim(f"{side}Arm", f"{side}ForeArm", e)
        sk.aim(f"{side}ForeArm", f"{side}Hand", e + np.array([sg * .05, 1.0, .12]) * np.linalg.norm(sk.at(f"{side}Hand") - sk.at(f"{side}ForeArm")))
    return sk


def pose_side(sk):
    """Both arms straight out to the sides (a T): the shoulder's cap and the armpit at their stretch."""
    sk = pose_rest(sk)
    for side, sg in (("Left", 1), ("Right", -1)):
        s = sk.at(f"{side}Arm")
        out = np.array([sg, .05, 0.0])
        e = s + out * np.linalg.norm(sk.at(f"{side}ForeArm") - s)
        sk.aim(f"{side}Arm", f"{side}ForeArm", e)
        sk.aim(f"{side}ForeArm", f"{side}Hand", e + out * np.linalg.norm(sk.at(f"{side}Hand") - sk.at(f"{side}ForeArm")))
    return sk


def pose_reach(sk):
    """Reaching forward with both hands, shoulder high (taking something off a counter)."""
    sk = pose_rest(sk)
    stand = sk.at("head_end")[1] if "head_end" in sk.idx else 1.7
    for side, sg in (("Left", 1), ("Right", -1)):
        s = sk.at(f"{side}Arm")
        g = s + np.array([sg * -.03, -.04, .52 * stand / 1.7])
        sk.reach(side, g, .07 * stand / 1.7, np.array([sg * .4, -1.0, 0.0]))
    return sk


POSES = dict(rest=pose_rest, raised=pose_raised, side=pose_side, reach=pose_reach)


class Figure:
    """A head file and the pieces worn with it."""

    def __init__(self, files):
        self.parts = []
        for f in files:
            m = glbmesh.load(f)
            sk = Skeleton(m["doc"])
            ibm = None
            if m["skin"] is not None:
                j, b = m["doc"], m["bin"]
                ibm = accessor(j, b, m["skin"]["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
            self.parts.append(dict(m=m, sk=sk, ibm=ibm, joints=m["skin"]["joints"] if m["skin"] else None, file=f))
        self.sk = self.parts[0]["sk"]

    def skeleton(self, pose, t=0.0):
        """The first file's skeleton in `pose`: a name of POSES, or a clip's name (at `t`)."""
        sk = self.sk.copy()
        if pose in POSES:
            return POSES[pose](sk)
        return apply_clip(sk, pose, t)

    def posed(self, pose, t=0.0):
        """Every part's triangles in the pose: list of (positions (n, 3), triangles (m, 3), colours (n, 3))."""
        sk = self.skeleton(pose, t)
        world = sk.world()
        out = []
        for p in self.parts:
            m = p["m"]
            if p["ibm"] is None:
                out.append((m["P"], m["T"], m["C"]))
                continue
            # joint matrices by this part's joints, matched by name onto the posed skeleton
            mats = np.array([world[sk.idx[p["sk"].names[n]]] @ p["ibm"][k] for k, n in enumerate(p["joints"])])
            P = np.c_[m["P"], np.ones(len(m["P"]))]
            acc = np.zeros((len(P), 3))
            for c in range(4):
                w = m["W"][:, c:c + 1]
                M = mats[m["J"][:, c]]
                acc += w * np.einsum("nij,nj->ni", M, P)[:, :3]
            out.append((acc, m["T"], m["C"]))
        return out


def stand_of(files):
    """The standing height: the top of the first file's mesh (the head's crown)."""
    return float(glbmesh.load(files[0])["P"][:, 1].max())
