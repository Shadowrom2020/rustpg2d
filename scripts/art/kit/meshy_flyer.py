"""A Meshy bat (a rigged flyer from the service's *SmartRig*: the first winged animal) made ready for the game, and every clip it plays. Plain
numpy, no Blender (the one Blender step, thinning the mesh, is `meshy_decimate.py`): it reads the model file as the editor imported it, poses
the skeleton by rotations and skins the mesh on the CPU as the engine does, the way `meshy_quadruped.py` does for the wolf.

    python3 meshy_flyer.py MODEL.glb --out-model OUT.glb --out-clips OUT_clips.glb [--prefix bat] [--hover 1.3]

Meshy cannot animate a bat (the file has no clips, and its rig is a plain humanoid-like "smart rig": 39 bones named `Bone_000` to
`Bone_038`), so every clip is made here. What it does:

- **Finds the bones.** `BONES` is the map from roles to the file's bone names. It was found from the rest pose, the hierarchy and the
  vertices each bone moves (`tools` in the session's notes: the weights' centroids and a picture of the skeleton over the mesh): the spine
  runs `Bone_000` (the lower back, the root) to `Bone_001` (the chest), `Bone_002` (the shoulders), `Bone_007` (the neck) and `Bone_006` (the
  head, whose children are the muzzle `Bone_032` and the ears); each wing is an arm of three bones (upper arm, forearm, hand) the forearm of
  which hangs down to the ground in the rest pose, the membrane between it and the hand; the legs hang from the hips `Bone_004`, and the
  tail is three bones. Left is +X (the animal looks along +Z, up is +Y).
- **Poses by turns about the rest pose's axes.** A pose is a rotation per bone in the file's rest frame (`Flyer.pose`); a bone's turn
  carries its children, so a wing's flap is the shoulder's turn about the front axis, the elbow and the wrist unfolding it. The wing
  membrane hangs from the forearm in the rest pose; a turn of the upper arm about its own axis lays it flat so it trails behind.
- **Flies.** Idle and walk are at a hovering height (`--hover`, in the model's units: the body is lifted so its feet are that far above
  the ground; the shadow under it then reads right) and `die` ends on the ground. `sleep` hangs the bat head down with its wings folded
  round it like a cloak, 4 seconds of slow breathing and a tiny sway.
- **Clips:** `<prefix>_idle` (hovering in place, wings beating), `<prefix>_fly` (forward, deeper, faster beats, the body tilted forward),
  `<prefix>_attack` (a lunge and bite, the blow at 0.48), `<prefix>_hurt`, `<prefix>_dead` (the wings fold, it drops and lies on its
  back), `<prefix>_sleep` (not used by a definition yet: a creator maps it to an animation name with `ANIM=CLIP`, `idle` for a bat
  that hangs asleep in a cave; its feet are about 3.6 model units (30 px of the bat's 14) above the ground), keyed at 30 a second, in `CLIPS`.
- **Writes** the model without clips and with the colour picture a JPEG (`meshy_quadruped.slim`) and a clip file without a mesh."""
import argparse
import json
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import meshbody as mb  # noqa: E402
import meshclips as mc  # noqa: E402
import meshy_quadruped as mq  # noqa: E402

# Roles -> the file's bone names (Meshy's SmartRig, found from the rest pose: see the docstring). Left is +X.
BONES = {
    "root": "Bone_000", "chest": "Bone_001", "shoulders": "Bone_002", "neck": "Bone_007", "head": "Bone_006", "muzzle": "Bone_032", "nose": "Bone_031",
    "ear_l": "Bone_035,Bone_034,Bone_033", "ear_r": "Bone_038,Bone_037,Bone_036",
    "wing_l": "Bone_011,Bone_010,Bone_009,Bone_008", "wing_r": "Bone_015,Bone_014,Bone_013,Bone_012",
    "hips": "Bone_005,Bone_004", "tail": "Bone_018,Bone_017,Bone_016",
    "leg_l": "Bone_024,Bone_023,Bone_022,Bone_021,Bone_020,Bone_019", "leg_r": "Bone_030,Bone_029,Bone_028,Bone_027,Bone_026,Bone_025",
}


def Rx(d):
    a = np.radians(d)
    return np.array([[1, 0, 0], [0, np.cos(a), -np.sin(a)], [0, np.sin(a), np.cos(a)]])


def Ry(d):
    a = np.radians(d)
    return np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])


def Rz(d):
    a = np.radians(d)
    return np.array([[np.cos(a), -np.sin(a), 0], [np.sin(a), np.cos(a), 0], [0, 0, 1]])


def ortho(M):
    u, _, vt = np.linalg.svd(M)
    return u @ vt


class Flyer:
    """The model file read: skeleton and skinned mesh. `r` = {bone name: 3 x 3 turn in the rest pose's axes} poses it."""

    def __init__(self, path, bones=BONES):
        self.g = g = mb.Glb(path)
        j = g.j
        prim = j["meshes"][0]["primitives"][0]
        a = prim["attributes"]
        self.P, self.J, self.W = g.acc(a["POSITION"]), g.acc(a["JOINTS_0"]), g.acc(a["WEIGHTS_0"])
        self.UV = g.acc(a["TEXCOORD_0"]) if "TEXCOORD_0" in a else None
        self.T = g.acc(prim["indices"]).reshape(-1, 3)
        skin = j["skins"][0]
        self.joints = skin["joints"]
        self.ibm = g.acc(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.sk = mc.Skel(g.nodes, g.names, g.parent)
        self.index = {n: i for i, n in enumerate(g.names)}
        self.bones = {k: v.split(",") for k, v in bones.items()}
        for names in self.bones.values():
            for n in names:
                assert n in self.index, f"no bone {n}: name the bones with the roles of BONES"
        self.root = self.index[self.bones["root"][0]]
        self.top = g.parent.get(self.root, self.root)
        assert np.allclose(self.sk.nodes[self.top].get("rotation", [0, 0, 0, 1]), [0, 0, 0, 1], atol=1e-4), "the armature is turned: not handled"
        self.rest = self.sk.world({})
        self.rot = {i: ortho(self.rest[i][:3, :3]) for i in range(len(g.nodes))}
        self.base_top = list(self.sk.nodes[self.top].get("translation", [0, 0, 0]))

    def pos(self, name, pose=None):
        """A bone's joint in the world, in `pose` (a rest pose by default)."""
        W = self.rest if pose is None else self.sk.world(pose)
        return W[self.index[name]][:3, 3]

    def pose(self, r, shift=(0.0, 0.0, 0.0)):
        """The skeleton's pose with the turn `r[name]` (3 x 3, in the rest pose's axes, about the bone's own joint) in each named bone and the whole
        figure moved by `shift`."""
        pose = {}
        for name, R in r.items():
            i = self.index[name]
            p = self.g.parent.get(i)
            Pr = self.rot[p] if p is not None else np.eye(3)
            L = mb.qmat(self.sk.nodes[i].get("rotation", [0, 0, 0, 1]))
            pose[i] = {"rotation": mb.mat_quat(Pr.T @ R @ Pr @ L)}
        if np.any(np.asarray(shift) != 0):
            t = np.asarray(self.sk.nodes[self.root].get("translation", [0, 0, 0]), float)
            pose.setdefault(self.root, {})["translation"] = t + np.asarray(shift, float)
            if "rotation" not in pose[self.root]:
                pose[self.root]["rotation"] = np.asarray(self.sk.nodes[self.root].get("rotation", [0, 0, 0, 1]), float)
        return pose

    def skinned(self, pose):
        Wd = self.sk.world(pose)
        mats = np.array([Wd[n] @ self.ibm[k] for k, n in enumerate(self.joints)])
        Ph = np.c_[self.P, np.ones(len(self.P))]
        q = np.zeros((len(self.P), 3))
        for c in range(4):
            M = mats[self.J[:, c]]
            q += self.W[:, c:c + 1] * np.einsum("nij,nj->ni", M, Ph)[:, :3]
        return q


# ---------------------------------------------------------------- the clips
# Every pose is a dict of numbers (degrees; the model's units for `lift`, `dz`), made into turns by `Flyer.turns`:
#   tilt   the body's pitch about the lower back, positive tips the head forward (the rest pose already leans 36 degrees forward)
#   roll   the body's roll, positive tips the left side down        lift, dz  the body's height above its rest and its travel forward
#   head   the head's own pitch (positive nods)                      jaw       the muzzle's opening
#   elev   the wings' elevation about the front axis, 0 = level, positive up      sweep  the wings swept back (positive)
#   twist  the arm's turn about its own axis (-90 lays the membrane flat behind the arm)
#   elbow  the elbow's unfolding (0 = the forearm hangs down, 80 = it points outward)    wrist  the hand's turn (negative = hand swept out)
#   hand   the hand's last bone     legs  the hip's swing back, knee the knee's bend      tail  the tail's swing      ear  the ears' tilt back
POSE0 = dict(tilt=0.0, roll=0.0, yaw=0.0, lift=0.0, dz=0.0, head=0.0, jaw=0.0, elev=0.0, sweep=0.0, twist=0.0, elbow=0.0, wrist=0.0, hand=0.0,
             legs=0.0, knee=0.0, tail=0.0, ear=0.0, fold=0.0, spread=0.0)


def smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3 - 2 * x)


def key_pose(keys, u):
    """The pose at share `u` of keyed poses [(share, dict)], eased between keys; missing numbers are those of `POSE0`."""
    for (a, A), (b, B) in zip(keys, keys[1:]):
        if u <= b:
            f = smooth((u - a) / max(b - a, 1e-9))
            return {k: (A.get(k, POSE0[k]) * (1 - f) + B.get(k, POSE0[k]) * f) for k in POSE0}
    return {k: keys[-1][1].get(k, POSE0[k]) for k in POSE0}


def beat(u, mean, up, down, flex, lead=0.0):
    """One wing beat at share `u` (0 = the top of the stroke, the downstroke to 0.5, the upstroke after): the elevation, the wing's flexing on the
    upstroke (0 to 1: the elbow and the wrist close a little as the wing comes up) and the stroke's vertical push (-1 at the top, 1 at the bottom)."""
    th = 2 * np.pi * (u + lead)
    c = np.cos(th)
    elev = mean + (c * up if c > 0 else c * -down)
    k = float(np.clip(-np.sin(th), 0, 1)) ** 0.8 * flex
    return elev, k, -c


def flap(u, tilt, mean, up, down, elbow, wrist, flex, bob, sweep=0.0, twist=-90.0, legs=22.0, tail=14.0, lag=0.12):
    """A flapping body: the wings beat (`beat`), the body bobs against the stroke, the head holds still against the body's swing, the legs and tail
    and ears trail a little behind it."""
    elev, k, push = beat(u, mean, up, down, flex)
    th = 2 * np.pi * u
    p = dict(POSE0)
    p.update(tilt=tilt + 2.5 * np.sin(th + 0.6), lift=-bob * np.cos(th), elev=elev, sweep=sweep + 8 * k, twist=twist + 14 * k, elbow=elbow - 26 * k,
             wrist=wrist + 32 * k, hand=-6 * k, head=-0.55 * tilt - 2.5 * np.sin(th + 0.6), legs=legs + 5 * np.sin(th - 0.9), knee=14 + 6 * np.sin(th - 1.2),
             tail=tail + 7 * np.sin(th - 1.5), ear=10 + 14 * np.sin(th - lag * 2 * np.pi), jaw=0.0)
    return p


def hover(u):
    return flap(u, tilt=14.0, mean=18.0, up=52.0, down=-62.0, elbow=76.0, wrist=-66.0, flex=1.0, bob=0.05, legs=20.0, tail=10.0)


def fly(u):
    return flap(u, tilt=34.0, mean=12.0, up=58.0, down=-70.0, elbow=80.0, wrist=-70.0, flex=1.0, bob=0.04, legs=34.0, tail=16.0, sweep=8.0)


def attack_pose(u):
    """The lunge: the wings beat once (the hover's, the cycle 0.5 s) while the body draws back (0 to 0.3: reared up, the jaw opening), throws
    itself forward at the bite (0.48: the body forward and a little up, level, the head raised, the jaw wide, the feet reaching) and comes back.
    The lunge stays at the hover's height or above it: a bat bites a medium target at its waist or chest, not at its shins."""
    p = hover(u)
    keys = [(0.00, dict(tilt=0, dz=0, lift=0, jaw=0, head=0, legs=0)), (0.25, dict(tilt=-16, dz=-0.20, lift=0.10, jaw=10, head=8, legs=4)),
            (0.40, dict(tilt=-10, dz=0.34, lift=0.40, jaw=36, head=-8, legs=-10)), (0.48, dict(tilt=-8, dz=0.62, lift=0.55, jaw=40, head=-12, legs=-16)),
            (0.54, dict(tilt=-8, dz=0.64, lift=0.55, jaw=2, head=-12, legs=-16)), (0.74, dict(tilt=-4, dz=0.24, lift=0.20, jaw=3, head=-4, legs=-6)),
            (1.00, dict(tilt=0, dz=0, lift=0, jaw=0, head=0, legs=0))]
    q = key_pose(keys, u)
    for name in ("tilt", "head", "lift", "legs"):
        p[name] += q[name]
    p["dz"] += q["dz"]
    p["jaw"] = q["jaw"]
    return p


def hurt_pose(u):
    """The flinch (deepest at 0.4, where the engine shows it): thrown back and up, the wings flung open, the mouth open, then the beat again."""
    p = hover(u)
    keys = [(0.00, dict(tilt=0, dz=0, lift=0, jaw=0, head=0, roll=0)), (0.18, dict(tilt=-12, dz=-0.10, lift=0.12, jaw=14, head=10, roll=6)),
            (0.40, dict(tilt=-24, dz=-0.26, lift=0.20, jaw=28, head=22, roll=-9)), (0.70, dict(tilt=-8, dz=-0.08, lift=0.06, jaw=8, head=7, roll=3)),
            (1.00, dict(tilt=0, dz=0, lift=0, jaw=0, head=0, roll=0))]
    q = key_pose(keys, u)
    for name in ("tilt", "head", "lift", "dz", "roll", "jaw"):
        p[name] += q[name]
    return p


# The death: the wings stop beating and fold, the body tips onto its back and drops (`fall`: the share of the height it has dropped), and lies.
DEAD = [
    (0.00, dict(tilt=14, elev=60, elbow=70, wrist=-60, twist=-90, legs=20, knee=14, tail=10, head=-8, ear=10)),
    (0.18, dict(tilt=0, elev=58, elbow=60, wrist=-38, twist=-80, legs=10, knee=24, tail=0, head=8, ear=30, jaw=25, lift=0.12)),
    (0.55, dict(tilt=-70, elev=14, elbow=40, wrist=-10, twist=-60, legs=-30, knee=60, tail=-20, head=26, ear=40, jaw=24, lift=0.0, roll=10)),
    (0.80, dict(tilt=-118, elev=-2, elbow=60, wrist=-50, twist=-84, legs=-52, knee=70, tail=-30, head=32, ear=44, jaw=14, roll=16)),
    (1.00, dict(tilt=-124, elev=-4, elbow=64, wrist=-56, twist=-88, legs=-56, knee=72, tail=-30, head=34, ear=46, jaw=10, roll=18)),
]


def dead_pose(u):
    return key_pose(DEAD, u)


# The sleep: hanging head down by the feet (the body upright, turned about so the bat still faces the way it does elsewhere), the wings folded round
# the belly like a cloak, breathing (a slow loop, `SLEEP_SECONDS`) and a tiny sway. The wrap is not found by hand turns of the bones (the membrane
# is a flat sail that sticks out as soon as an arm leaves the rest pose) but by aim: each wing's upper arm and forearm are aimed along a direction
# given in the torso's own axes (`torso_dir`: x to the side, t up the spine, n out of the belly) and twisted about themselves, the hand's last
# bone turned by `hand` degrees (about the rest axes); the numbers were found with a small search over the skinned mesh that keeps the membrane
# on the belly (not through it), little stretched and not over the face. Left wing over the right one (the margins of 0.10 and 0.03).
#       upper arm (x, n; down the torso)   forearm (x, t, n)             twist   hand (x, y, z turn)
WRAP_L = (0.171, 0.5, -0.537, -0.5, 0.157, 90.0, -75.87, -66.765, 80.0)
WRAP_R = (0.158, 0.5, -0.382, -0.367, 0.055, -85.422, -56.408, -71.84, 71.444)
WRAP_BREATH = (0.0, 0.02, 0.0, 0.0, 0.03, 0.0, 3.0, 0.0, 0.0)   # what a full breath in adds to each number of the wrap
TORSO_T = np.array([0.0, 0.83, 0.55]) / np.linalg.norm([0.83, 0.55])   # up the spine of the rest pose (the lower back to the shoulders)


def unit(v):
    v = np.asarray(v, float)
    return v / np.linalg.norm(v)


def rot_to(a, b):
    """The smallest turn that takes direction `a` to direction `b`."""
    a, b = unit(a), unit(b)
    v = np.cross(a, b)
    c = float(a @ b)
    if np.linalg.norm(v) < 1e-9:
        if c > 0:
            return np.eye(3)
        o = unit(np.cross(a, [1, 0, 0.3]))
        return 2 * np.outer(o, o) - np.eye(3)
    K = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + K + K @ K / (1 + c)


def axis_turn(axis, deg):
    """A turn of `deg` degrees about `axis`."""
    k = unit(axis)
    a = np.radians(deg)
    K = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
    return np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K


def torso_dir(x, t, n):
    """A direction given in the torso's axes (x to the side, t up the spine, n out of the belly) as one in the rest pose's axes."""
    T = TORSO_T
    N = np.cross([1.0, 0, 0], T)
    return unit(x * np.array([1.0, 0, 0]) + t * T + n * N)


def wing_wrap(fl, side, w):
    """The turns of one wing (`side` +1 left, -1 right) wrapped round the belly by the numbers `w` of `WRAP_L`: the upper arm and the forearm aimed
    (a turn of a bone is about its own joint, in the rest axes and carries its children: the world turn of a bone is its parent's times its own),
    the hand bone turned freely, the last bone left."""
    names = fl.bones["wing_l" if side > 0 else "wing_r"]
    ux, un, fx, ft, fn, tw, ha, hb, hc = w
    r = {}
    parent = np.eye(3)
    for i, (target, twist) in enumerate((((ux, -1.0, un), 0.0), ((fx, ft, fn), tw))):
        d = unit(fl.pos(names[i + 1]) - fl.pos(names[i]))
        want = rot_to(d, torso_dir(side * target[0], target[1], target[2])) @ axis_turn(d, twist)
        r[names[i]] = parent.T @ want
        parent = want
    r[names[2]] = Rz(side * hc) @ Ry(side * hb) @ Rx(ha)
    r[names[3]] = np.eye(3)
    return r


def sleep_pose(u):
    th = 2 * np.pi * u
    p = dict(POSE0)
    br = 0.5 - 0.5 * np.cos(th)   # 0 breathed out, 1 breathed in, once a loop
    sway = np.sin(th)
    p.update(tilt=146.0 + 1.2 * br, yaw=180.0, roll=1.4 * sway, head=-10.0 + 2.5 * br + 1.5 * np.sin(th + 1.0), jaw=0.0, legs=50.0, knee=-10.0, spread=-14.0,
             tail=-24.0 + 3 * br, ear=30 + 4 * np.sin(2 * th + 0.5))
    p["wrap"] = (tuple(np.add(WRAP_L, br * np.array(WRAP_BREATH))), tuple(np.add(WRAP_R, br * np.array(WRAP_BREATH))))
    return p


def turns(fl, p):
    """The turns (bone -> 3 x 3) of pose `p` (a dict of `POSE0`'s numbers)."""
    B = fl.bones
    r = {}
    r[B["root"][0]] = Ry(p["yaw"]) @ Rz(p["roll"]) @ Rx(p["tilt"])
    r[B["neck"][0]] = Rx(0.3 * p["head"])
    r[B["head"][0]] = Rx(0.7 * p["head"])
    r[B["muzzle"][0]] = Rx(p["jaw"])
    for s, sign in (("l", 1), ("r", -1)):
        for k, n in enumerate(B["ear_" + s]):
            r[n] = Rx(-p["ear"] * (0.7, 0.6, 0.3)[k]) @ Rz(sign * 0.25 * p["ear"] * (1, 0, 0)[k])
        w = B["wing_" + s]
        r[w[0]] = Rz(sign * p["elev"]) @ Ry(sign * p["sweep"]) @ Rx(p["twist"])
        r[w[1]] = Rz(sign * p["elbow"])
        r[w[2]] = Rz(sign * p["wrist"])
        r[w[3]] = Rz(sign * p["hand"])
        lg = B["leg_" + s]
        r[lg[0]] = Rx(p["legs"]) @ Rz(sign * p["spread"])
        r[lg[1]] = Rx(p["knee"])
        r[lg[2]] = Rx(-0.5 * p["knee"])
    for k, n in enumerate(B["tail"]):
        r[n] = Rx(p["tail"] * (0.5, 0.35, 0.15)[k])
    if "wrap" in p:
        r.update(wing_wrap(fl, 1, p["wrap"][0]))
        r.update(wing_wrap(fl, -1, p["wrap"][1]))
    return r


def clip_frames(fl, fn, seconds, base_lift, grounded=False, fall=None, fps=30):
    """The frames of a clip: `fn(u)` for u in 0..1, the body lifted by `base_lift` (model units) above where the rest pose stands. With
    `grounded` the lowest point of the skinned mesh is kept on the ground (`base_lift` above it, `fall(u)` the share of that height still there)."""
    n = max(2, int(round(seconds * fps)) + 1)
    times = np.linspace(0.0, seconds, n)
    frames = []
    for t in times:
        u = t / seconds
        p = fn(u)
        r = turns(fl, p)
        shift = np.array([0.0, base_lift + p["lift"], p["dz"]])
        pose = fl.pose(r, shift)
        if grounded:
            low = float(fl.skinned(fl.pose(r, np.array([0.0, 0.0, p["dz"]])))[:, 1].min())
            above = base_lift * (fall(u) if fall else 0.0) + p["lift"]
            shift = np.array([0.0, -low + max(above, 0.0), p["dz"]])
            pose = fl.pose(r, shift)
        frames.append(pose)
    return times, frames


# name -> (function, seconds, loops); the hover's beat is 0.5 s, the flight's 0.4 s
SLEEP_SECONDS = 4.0
HOVER = 1.30       # model units the feet hover above the ground (the bat is 1.7 tall with its ears: about 75 % of its height; at 0.6 the wings'
                   # downstroke swept the ground and the bat read as sitting there, in fights at the hero's feet too)
HANG = 2.1         # the sleeping bat's lowest point (its head) above the ground: its feet then hang at about 3.6 units, 30 px of the 14 the bat is drawn at


def make_clips(fl, prefix, hover=HOVER):
    c = {}
    c[f"{prefix}_idle"] = clip_frames(fl, hover_fn, 0.5, hover)
    c[f"{prefix}_fly"] = clip_frames(fl, fly, 0.4, hover)
    c[f"{prefix}_attack"] = clip_frames(fl, attack_pose, 0.5, hover)
    c[f"{prefix}_hurt"] = clip_frames(fl, hurt_pose, 0.4, hover)
    c[f"{prefix}_dead"] = clip_frames(fl, dead_pose, 1.0, hover, grounded=True, fall=lambda u: 1.0 - smooth(u / 0.7) ** 1.5)
    c[f"{prefix}_sleep"] = clip_frames(fl, sleep_pose, SLEEP_SECONDS, HANG, grounded=True, fall=lambda u: 1.0)
    return c


hover_fn = hover  # (`hover` is also the height argument's name below)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("model")
    ap.add_argument("--out-model", required=True)
    ap.add_argument("--out-clips", required=True)
    ap.add_argument("--prefix", default="bat")
    ap.add_argument("--hover", type=float, default=HOVER, help="model units the hovering body is lifted")
    ap.add_argument("--jpeg", type=int, default=90)
    ap.add_argument("--variant", action="append", default=[], help="OUT.jpg[:GAIN[:R,G,B]]: the colour picture changed (brightness, then a colour multiplier) for a kin on the same mesh (the cloaker), as `meshy_quadruped.py`")
    ap.add_argument("--texture", type=int, default=1024, help="the colour picture's longest side at most (Meshy makes 2048)")
    a = ap.parse_args()
    fl = Flyer(a.model)
    low = float(fl.skinned({})[:, 1].min())
    print(f"rest pose lowest point {low:.4f} (the file stands on the ground: nothing to move)")
    jj, chunk = mq.slim(json.loads(json.dumps(fl.g.j)), fl.g.bin, a.jpeg, a.texture)
    for spec in a.variant:
        out_jpg, _, rest = spec.partition(":")
        gain, _, tint = rest.partition(":")
        mq.retinted(jj, chunk, out_jpg, float(gain or 0.6), [float(x) for x in (tint or "1,1,1").split(",")])
        print(f"{out_jpg}: the colour picture x{gain or 0.6} tinted {tint or '1,1,1'}")
    size = mb.write_glb(a.out_model, jj, chunk)
    print(f"{a.out_model}: {size} bytes")
    clips = make_clips(fl, a.prefix, a.hover)
    for k, (t, f) in clips.items():
        print(f"clip {k}: {t[-1]:.2f} s, {len(t)} keys")
    print(f"{a.out_clips}: {mq.write(a.out_clips, fl, clips, None)} bytes")


if __name__ == "__main__":
    main()
