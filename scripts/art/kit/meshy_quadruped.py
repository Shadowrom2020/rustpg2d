"""A Meshy quadruped (a rigged animal from the service's *creature* rig: the wolf was the first) made ready for the game, and its own
attack and hurt clips. Plain numpy, no Blender: it reads the model file as the editor imported (and compacted) it, the way `meshclips.py`
reads a body, poses the skeleton and skins the mesh on the CPU as the engine does.

    python3 meshy_quadruped.py MODEL.glb --out-model OUT.glb --out-clips OUT_clips.glb [--prefix wolf]
        [--base-clip CLIP] [--px-per-unit 15.5 --walk-speed 105] [--bones hips=hips,head=head,...]

What it does:

- **Stands the animal on the ground.** Meshy's file has the figure centred on its middle (its feet at -0.77 where the engine puts the
  ground at 0): the armature node is moved up by the rest pose's lowest point, nothing else (the mesh, its weights and inverse binds stay
  as they are), so every pose of every clip is lifted alike.
- **Re-grounds every clip.** The clips come from the service with feet 0.04 to 0.1 below or above the rest pose's, and the death lies
  0.2 above the ground: each key of each clip has the root bone moved up or down until the lowest point of the skinned mesh is on the
  ground (as `meshclips.py` does for the people). Keys are resampled at 30 a second.
- **Matches the walk to the ground speed** (`--walk-speed` world pixels a second at `--px-per-unit` world pixels per model unit, the
  definition's `height` over the file's rest height): the walk clip is played faster or slower so the planted feet move back at the speed
  the animal moves forward (no sliding feet). The rate it measured is printed.
- **Makes an `attack` and a `hurt` clip** from the stance of the `--base-clip` (the fighting idle): a lunge and bite (weight back and the
  chest raised, then hips, chest and neck thrown forward and down, the jaw opening and snapping shut, the front paws reaching, the hind
  feet planted by a hinge IK, the recovery) and a flinch (thrown back, the head up, the jaw open, the tail up), as keyed numbers in
  `ATTACK` / `HURT`: degrees of pitch about the lateral axis (positive tips the nose down), hips offsets in model units.
- **Writes** the model file without its clips (`--out-model`: the clips are in the other file, so there is one set of them) and a clip file
  without a mesh (`--out-clips`, the definition's `clip_files`) with the clips `<prefix>_attack`, `<prefix>_hurt` and every clip the file
  had, regrounded, under their own names.

The bones are named by `--bones` (`role=name,…`; `BONES` has the roles and the names of Meshy's creature rig); the directions by `--axes`
(forward, up as vectors of the file, default `0,0,1` and `0,1,0`: the animal looks along +Z). Another animal of that rig family (a dog,
a bear, a big cat) runs with the defaults; one with other bone names names them. The tail and the ears are pitched / left as they come."""
import argparse
import json
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import meshbody as mb  # noqa: E402
import meshclips as mc  # noqa: E402
from maker import MAKER  # noqa: E402

# Roles -> bone names of Meshy's creature rig ("meshy_skeleton_species": "creature_gou"); lists run from the root outwards.
BONES = {
    "root": "root", "hips": "hips",
    "spine": "spine2,spine_03,spine_04", "chest": "chest",
    "neck": "neck_01,neck1,neck_03,neck2", "head": "head", "jaw": "jaw_01",
    "tail": "tail_01,tail1,tail2,tail3,tail4,tail_06,tail_07",
    # a leg from the body outwards: [clavicle,] upper, lower, hock (the pastern's top), foot, toe; the side is added as .L / .R
    "front_leg": "frontUpr,frontLwr,frontHorselink,frontFoot,frontToe", "rear_leg": "rearUpr,rearLwr,rearHorselink,rearFoot,rearToe",
}
SIDES = (".L", ".R")

# Keys of the lunge: time (share of the clip) -> what each part does. Pitch is degrees about the lateral axis, positive tips the
# nose down; a bone group's pitch is shared over its bones; hips = (forward, up) in model units; paws = (forward, up) lift of the
# front feet's targets; jaw = the lower jaw's own opening (degrees, positive opens).
ATTACK = {
    "seconds": 0.6, "hit": 0.48,
    "keys": [
        # t     spine  neck  head  jaw   tail   hips          paws
        (0.00, dict(spine=0, neck=0, head=0, jaw=0, tail=0, hips=(0.00, 0.00), paws=(0.00, 0.00))),
        (0.24, dict(spine=-9, neck=-16, head=-5, jaw=6, tail=6, hips=(-0.16, -0.04), paws=(0.00, 0.00))),
        (0.40, dict(spine=4, neck=10, head=3, jaw=44, tail=-6, hips=(0.20, -0.04), paws=(0.14, 0.10))),
        (0.48, dict(spine=9, neck=20, head=8, jaw=52, tail=-12, hips=(0.46, -0.07), paws=(0.30, 0.16))),
        (0.54, dict(spine=9, neck=19, head=9, jaw=2, tail=-12, hips=(0.48, -0.07), paws=(0.32, 0.08))),
        (0.72, dict(spine=4, neck=7, head=3, jaw=5, tail=-3, hips=(0.18, -0.03), paws=(0.10, 0.00))),
        (1.00, dict(spine=0, neck=0, head=0, jaw=0, tail=0, hips=(0.00, 0.00), paws=(0.00, 0.00))),
    ],
}
# The cat's pounce (`--attack pounce`; no jaw bone to snap): it crouches back and down on its haunches (the hind feet stay), springs forward and up
# with the whole body (hips travel about 0.85 units = 0.34 tile at the model's 12.9 px a unit, `air` lifts it off the ground), and the right front
# paw reaches out ahead and swipes down at the blow (`arm`: shoulder, elbow, wrist turned on top of the reach, degrees), the head up, the tail
# lashing (`tail_yaw`), then it lands and sits back. `hind` = where the hind feet are (forward, up). The blow is at 0.46 of the clip.
ATTACK_POUNCE = {
    "seconds": 0.65, "hit": 0.46,
    "keys": [
        # t     spine  neck  head  jaw  tail  tail_yaw hips           hind          paws          paws_r        arm             air
        (0.00, dict(spine=0, neck=0, head=0, jaw=0, tail=0, tail_yaw=0, hips=(0.00, 0.00), hind=(0.00, 0.00), paws=(0.00, 0.00), paws_r=(0.00, 0.00), arm=(0, 0, 0), air=0.0)),
        (0.16, dict(spine=10, neck=-8, head=-6, jaw=0, tail=6, tail_yaw=20, hips=(-0.20, -0.16), hind=(-0.03, 0.00), paws=(0.06, 0.00), paws_r=(0.06, 0.00), arm=(0, 0, 0), air=0.0)),
        (0.30, dict(spine=18, neck=-16, head=-10, jaw=0, tail=14, tail_yaw=-30, hips=(-0.36, -0.30), hind=(-0.06, 0.00), paws=(0.10, 0.00), paws_r=(0.10, 0.00), arm=(0, 0, 0), air=0.0)),
        (0.38, dict(spine=-6, neck=2, head=8, jaw=0, tail=-10, tail_yaw=35, hips=(0.30, 0.02), hind=(0.10, 0.05), paws=(0.40, 0.25), paws_r=(0.30, 0.20), arm=(-100, -60, 0), air=0.20)),
        (0.42, dict(spine=-8, neck=6, head=12, jaw=0, tail=-14, tail_yaw=-40, hips=(0.58, 0.01), hind=(0.24, 0.10), paws=(0.68, 0.36), paws_r=(0.58, 0.30), arm=(-105, -5, 0), air=0.28)),
        (0.46, dict(spine=-8, neck=10, head=14, jaw=0, tail=-16, tail_yaw=40, hips=(0.84, 0.00), hind=(0.36, 0.15), paws=(0.94, 0.42), paws_r=(0.84, 0.32), arm=(-70, 45, 0), air=0.32)),
        (0.54, dict(spine=4, neck=10, head=10, jaw=0, tail=-10, tail_yaw=-30, hips=(0.86, -0.08), hind=(0.60, 0.00), paws=(0.96, 0.00), paws_r=(0.86, 0.00), arm=(-30, 40, 0), air=0.0)),
        (0.78, dict(spine=3, neck=4, head=2, jaw=0, tail=-3, tail_yaw=-6, hips=(0.40, -0.04), hind=(0.20, 0.00), paws=(0.40, 0.00), paws_r=(0.40, 0.00), arm=(0, 0, 0), air=0.0)),
        (1.00, dict(spine=0, neck=0, head=0, jaw=0, tail=0, tail_yaw=0, hips=(0.00, 0.00), hind=(0.00, 0.00), paws=(0.00, 0.00), paws_r=(0.00, 0.00), arm=(0, 0, 0), air=0.0)),
    ],
}
ATTACKS = {"bite": ATTACK, "pounce": ATTACK_POUNCE}
# The flinch: the engine shows a hurt animation at 0.4 of its clip, so the blow is at its deepest there.
HURT = {
    "seconds": 0.45,
    "keys": [
        (0.00, dict(spine=0, neck=0, head=0, jaw=0, tail=0, hips=(0.00, 0.00), paws=(0.00, 0.00))),
        (0.18, dict(spine=-8, neck=-12, head=-10, jaw=14, tail=-14, hips=(-0.06, 0.00), paws=(0.00, 0.02))),
        (0.40, dict(spine=-16, neck=-22, head=-20, jaw=26, tail=-24, hips=(-0.12, 0.01), paws=(-0.02, 0.05))),
        (0.70, dict(spine=-6, neck=-8, head=-7, jaw=8, tail=-8, hips=(-0.04, 0.00), paws=(0.00, 0.01))),
        (1.00, dict(spine=0, neck=0, head=0, jaw=0, tail=0, hips=(0.00, 0.00), paws=(0.00, 0.00))),
    ],
}


def slim(j, binary, quality, max_side=0):
    """The model's JSON and binary chunk without what the engine never draws: the animations (they go to the clip file), the metallic-roughness and
    normal pictures (the engine draws the colour picture alone), the tangents; the colour picture stored as a JPEG of `quality` (0: as it is).
    Unreached accessors and buffer views leave the chunk; the rest is renumbered. Returns (json, chunk)."""
    import io
    from PIL import Image
    j = json.loads(json.dumps(j))
    j.pop("animations", None)
    for m in j["meshes"]:
        for p in m["primitives"]:
            p["attributes"].pop("TANGENT", None)
    keep_tex = set()
    for mat in j.get("materials", []):
        pbr = mat.get("pbrMetallicRoughness", {})
        pbr.pop("metallicRoughnessTexture", None)
        mat.pop("normalTexture", None)
        mat.pop("occlusionTexture", None)
        for t in (pbr.get("baseColorTexture"), mat.get("emissiveTexture")):
            if t:
                keep_tex.add(t["index"])
    tex_new = {}
    textures = []
    images, img_new = [], {}
    for t in sorted(keep_tex):
        tex = dict(j["textures"][t])
        src = tex["source"]
        if src not in img_new:
            img_new[src] = len(images)
            images.append(dict(j["images"][src]))
        tex["source"] = img_new[src]
        tex_new[t] = len(textures)
        textures.append(tex)
    for mat in j.get("materials", []):
        pbr = mat.get("pbrMetallicRoughness", {})
        for t in (pbr.get("baseColorTexture"), mat.get("emissiveTexture")):
            if t:
                t["index"] = tex_new[t["index"]]
    j["textures"], j["images"] = textures, images
    acc_keep = set()
    for m in j["meshes"]:
        for p in m["primitives"]:
            acc_keep |= set(p["attributes"].values())
            if "indices" in p:
                acc_keep.add(p["indices"])
    for sk in j.get("skins", []):
        if "inverseBindMatrices" in sk:
            acc_keep.add(sk["inverseBindMatrices"])
    acc_order = sorted(acc_keep)
    acc_new = {a: k for k, a in enumerate(acc_order)}
    accessors = [dict(j["accessors"][a]) for a in acc_order]
    view_keep = {a["bufferView"] for a in accessors if "bufferView" in a} | {im["bufferView"] for im in images}
    view_order = sorted(view_keep)
    view_new = {v: k for k, v in enumerate(view_order)}
    out, views = bytearray(), []
    for v in view_order:
        bv = dict(j["bufferViews"][v])
        data = binary[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]]
        for im in images:
            if im["bufferView"] == v and quality:
                pic = Image.open(io.BytesIO(data)).convert("RGB")
                if max_side and max(pic.size) > max_side:
                    pic = pic.resize((max_side * pic.width // max(pic.size), max_side * pic.height // max(pic.size)), Image.LANCZOS)
                bio = io.BytesIO()
                pic.save(bio, "JPEG", quality=quality, optimize=True)
                data, im["mimeType"] = bio.getvalue(), "image/jpeg"
        out += b"\0" * ((4 - len(out) % 4) % 4)
        bv["byteOffset"], bv["byteLength"] = len(out), len(data)
        out += data
        views.append(bv)
    for a in accessors:
        if "bufferView" in a:
            a["bufferView"] = view_new[a["bufferView"]]
    for im in images:
        im["bufferView"] = view_new[im["bufferView"]]
    for m in j["meshes"]:
        for p in m["primitives"]:
            p["attributes"] = {k: acc_new[v] for k, v in p["attributes"].items()}
            if "indices" in p:
                p["indices"] = acc_new[p["indices"]]
    for sk in j.get("skins", []):
        if "inverseBindMatrices" in sk:
            sk["inverseBindMatrices"] = acc_new[sk["inverseBindMatrices"]]
    j["accessors"], j["bufferViews"], j["buffers"] = accessors, views, [{"byteLength": len(out)}]
    return j, bytes(out)


def retinted(model_json, binary, out, gain, tint):
    """The colour picture with `gain` times its brightness and `tint` (a colour multiplier, e.g. 1,1,1.05) as a JPEG: a kin of the animal (a dire wolf,
    a winter wolf) on the same mesh, the definition's `texture`."""
    import io
    from PIL import Image
    j = model_json
    t = j["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    bv = j["bufferViews"][j["images"][j["textures"][t]["source"]]["bufferView"]]
    pic = Image.open(io.BytesIO(binary[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]])).convert("RGB")
    px = np.asarray(pic, float) * gain * np.asarray(tint, float)
    Image.fromarray(np.clip(px, 0, 255).astype(np.uint8)).save(out, "JPEG", quality=90, optimize=True)


# The calm standing loop (`stand`): the pose of the walk where its feet are nearest each other, planted, breathing, the head looking about a
# little and the tail swinging (yaw: degrees about the up axis, positive turns to the left of the animal).
STAND = {
    "seconds": 3.2,
    "keys": [
        (0.00, dict(spine=0, neck=0, head=0, jaw=0, tail=0, tail_yaw=0, head_yaw=0, hips=(0, 0), paws=(0, 0))),
        (0.25, dict(spine=-1.2, neck=-2, head=-3, jaw=0, tail=-2, tail_yaw=9, head_yaw=8, hips=(0, 0.004), paws=(0, 0))),
        (0.50, dict(spine=0, neck=1, head=1, jaw=0, tail=0, tail_yaw=0, head_yaw=0, hips=(0, 0), paws=(0, 0))),
        (0.75, dict(spine=-1.2, neck=-1, head=-1, jaw=0, tail=-2, tail_yaw=-9, head_yaw=-10, hips=(0, 0.004), paws=(0, 0))),
        (1.00, dict(spine=0, neck=0, head=0, jaw=0, tail=0, tail_yaw=0, head_yaw=0, hips=(0, 0), paws=(0, 0))),
    ],
}


def smoothstep(x):
    return x * x * (3 - 2 * x)


def key_at(keys, u):
    """The values of `keys` [(share, dict)] at share `u`, eased between the keys."""
    for (a, A), (b, B) in zip(keys, keys[1:]):
        if u <= b:
            f = smoothstep((u - a) / max(b - a, 1e-9))
            out = {}
            for k in A:
                x, y = np.asarray(A[k], float), np.asarray(B[k], float)
                out[k] = x + (y - x) * f
            return out
    return {k: np.asarray(v, float) for k, v in keys[-1][1].items()}


def rodrigues(axis, deg):
    a = np.radians(deg)
    axis = mb.unit(np.asarray(axis, float))
    K = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K


class Animal:
    """The model file read: skeleton, skinned mesh and clips; `axes` = (forward, up) in the file."""

    def __init__(self, path, bones, axes, shift=None):
        self.g = g = mb.Glb(path)
        j = g.j
        prim = j["meshes"][0]["primitives"][0]
        a = prim["attributes"]
        self.P, self.J, self.W = g.acc(a["POSITION"]), g.acc(a["JOINTS_0"]), g.acc(a["WEIGHTS_0"])
        skin = j["skins"][0]
        self.joints = skin["joints"]
        self.ibm = g.acc(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.sk = mc.Skel(g.nodes, g.names, g.parent)
        self.fwd, self.up = mb.unit(np.asarray(axes[0], float)), mb.unit(np.asarray(axes[1], float))
        self.lat = np.cross(self.up, self.fwd)  # a positive turn about it tips the forward axis toward -up: the nose down
        self.bones = {k: [n for n in v.split(",") if n] for k, v in bones.items()}  # (a role may be empty: the cat has no jaw)
        for k, names in self.bones.items():
            for n in names:
                for n2 in ([n + s for s in SIDES] if k.endswith("_leg") else [n]):
                    assert n2 in g.names, f"no bone {n2} (role {k}); name the bones with --bones"
        self.index = {n: i for i, n in enumerate(g.names)}
        self.root = self.index[self.bones["root"][0]]
        # the node above the skeleton moves the whole figure (its armature); the skeleton's top bone when there is none
        self.top = g.parent.get(self.root, self.root)
        assert np.allclose(self.sk.nodes[self.top].get("rotation", [0, 0, 0, 1]), [0, 0, 0, 1], atol=1e-4), "the armature is turned: not handled"
        self.base_top = list(self.sk.nodes[self.top].get("translation", [0, 0, 0]))
        self.shift = 0.0 if shift is None else shift
        if shift is not None:
            self.set_shift(shift)
        self.clips = g.clips()

    def set_shift(self, y):
        n = dict(self.sk.nodes[self.top])
        t = list(n.get("translation", [0, 0, 0]))
        t = list(self.base_top)
        t[1] += y
        n["translation"] = t
        self.sk.nodes[self.top] = n
        self.shift = y

    def skinned(self, pose):
        Wd = self.sk.world(pose)
        mats = np.array([Wd[n] @ self.ibm[k] for k, n in enumerate(self.joints)])
        Ph = np.c_[self.P, np.ones(len(self.P))]
        q = np.zeros((len(self.P), 3))
        for c in range(4):
            M = mats[self.J[:, c]]
            q += self.W[:, c:c + 1] * np.einsum("nij,nj->ni", M, Ph)[:, :3]
        return q

    def lowest(self, pose):
        return float((self.skinned(pose) @ self.up).min())

    # -- posing
    def full_pose(self, tracks, t):
        """Every bone's rotation and translation of a clip at `t`."""
        pose = mc.pose_at(tracks, t)
        return {n: {k: np.asarray(v, float) for k, v in d.items() if k != "scale"} for n, d in pose.items()}

    def turn_world(self, pose, node, R):
        """Bone `node` turned by the world rotation `R` (its children follow)."""
        Wd = self.sk.world(pose)
        p = self.sk.parent.get(node)
        Pw = Wd[p][:3, :3] if p is not None else np.eye(3)
        L = mb.qmat(pose.get(node, {}).get("rotation", self.sk.nodes[node].get("rotation", [0, 0, 0, 1])))
        pose.setdefault(node, {})["rotation"] = mb.mat_quat(Pw.T @ R @ Pw @ L)

    def pitch(self, pose, names, deg):
        """`deg` degrees of nose-down pitch shared over the bones `names`."""
        for n in names:
            self.turn_world(pose, self.index[n], rodrigues(self.lat, deg / len(names)))  # (no bones: nothing turns)

    def foot_ik(self, pose, chain, effector, target, keep):
        """Hinge IK (about the lateral axis, cyclic coordinate descent): the bones of `chain` (outermost last) turn so that `effector`'s joint
        reaches `target`; the nodes in `keep` {node: world rotation} are turned back to their world rotation after."""
        for _ in range(24):
            for b in reversed(chain):
                Wd = self.sk.world(pose)
                pivot, eff = Wd[b][:3, 3], Wd[effector][:3, 3]
                a, t = eff - pivot, target - pivot
                a, t = a - self.lat * (a @ self.lat), t - self.lat * (t @ self.lat)
                if np.linalg.norm(a) < 1e-6 or np.linalg.norm(t) < 1e-6:
                    continue
                ang = np.arctan2(self.lat @ np.cross(a, t), a @ t)
                self.turn_world(pose, b, rodrigues(self.lat, np.degrees(ang)))
        for node, R in keep.items():
            Wd = self.sk.world(pose)
            p = self.sk.parent.get(node)
            Pw = Wd[p][:3, :3] if p is not None else np.eye(3)
            pose.setdefault(node, {})["rotation"] = mb.mat_quat(Pw.T @ R)

    def ground(self, pose):
        """The root bone moved along `up` until the lowest point of the mesh is on the ground."""
        low = self.lowest(pose)
        Wd = self.sk.world(pose)
        p = self.sk.parent.get(self.root)
        Pw = Wd[p][:3, :3] if p is not None else np.eye(3)
        t = np.asarray(pose.get(self.root, {}).get("translation", self.sk.nodes[self.root].get("translation", [0, 0, 0])), float)
        pose.setdefault(self.root, {})["translation"] = t + Pw.T @ (-low * self.up)

    # -- the lunge and the flinch
    def stance_move(self, base, spec, u):
        """`base` (a full pose) moved to key `u` of `spec`."""
        k = key_at(spec["keys"], u)
        pose = {n: {a: np.array(b) for a, b in d.items()} for n, d in base.items()}
        B = self.bones
        W0 = self.sk.world(base)
        feet0 = {}
        for kind in ("front_leg", "rear_leg"):
            for s in SIDES:
                names = [n + s for n in B[kind]]
                feet0[(kind, s)] = (names, [W0[self.index[n]].copy() for n in names])
        # the hips
        h = self.index[B["hips"][0]]
        W = self.sk.world(pose)
        Pw = W[self.sk.parent[h]][:3, :3]
        off = self.fwd * k["hips"][0] + self.up * k["hips"][1]
        pose[h]["translation"] = np.asarray(pose[h]["translation"], float) + Pw.T @ off
        # the spine, neck, head, jaw, tail
        self.pitch(pose, B["spine"], float(k["spine"]))
        self.pitch(pose, B["neck"], float(k["neck"]))
        self.pitch(pose, B["head"], float(k["head"]))
        self.pitch(pose, B["jaw"], float(k["jaw"]))
        self.pitch(pose, B["tail"], float(k["tail"]))
        for role, key in (("tail", "tail_yaw"), ("neck", "head_yaw")):
            if key in k:
                for n in B[role]:
                    self.turn_world(pose, self.index[n], rodrigues(self.up, float(k[key]) / len(B[role])))
        # the feet: the hind ones where they were, the front ones reaching by `paws`
        for (kind, s), (names, W0s) in feet0.items():
            idx = [self.index[n] for n in names]
            # [upper, lower, hock, foot, toe]: the bones that turn, the foot the effector, the foot's and toe's turns kept
            keep = {idx[3]: W0s[3][:3, :3], idx[4]: W0s[4][:3, :3]}
            target = W0s[3][:3, 3].copy()
            if kind == "front_leg":
                paws = k["paws_r"] if "paws_r" in k and s == SIDES[1] else k["paws"]
                target = target + self.fwd * paws[0] + self.up * paws[1]
            elif "hind" in k:
                # (a pounce: the hind feet's own place, forward and up of where they stood)
                target = target + self.fwd * k["hind"][0] + self.up * k["hind"][1]
            elif k["hips"][0] > 0:
                # (the hind feet push off: they follow the hips a part of the way)
                target = target + self.fwd * (0.4 * k["hips"][0])
            self.foot_ik(pose, idx[:3], idx[3], target, keep)
            if kind == "front_leg" and "arm" in k and s == SIDES[1]:
                # the swiping paw: the leg's joints turned on top of what the reach made (degrees, negative swings the lower end forward and up):
                # shoulder, elbow, wrist, so the leg opens out instead of folding against the chest
                for n, deg in zip(names[:3], k["arm"]):
                    self.turn_world(pose, self.index[n], rodrigues(self.lat, float(deg)))
        return pose

    def calm_base(self, name):
        """The pose of clip `name` where the feet are nearest each other along the body (a standing pose), grounded."""
        tracks = self.clips[name]
        d = mc.duration(tracks)
        feet = [self.index[n + s] for n in self.bones["front_leg"][3:4] + self.bones["rear_leg"][3:4] for s in SIDES]
        best = None
        for t in np.linspace(0, d, 41)[:-1]:
            pose = self.full_pose(tracks, t)
            Wd = self.sk.world(pose)
            z = np.array([Wd[f][:3, 3] @ self.fwd for f in feet])
            spread = (z[0] - z[2]) ** 2 + (z[1] - z[3]) ** 2 + (z[0] - z[1]) ** 2 + (z[2] - z[3]) ** 2
            if best is None or spread < best[0]:
                best = (spread, pose)
        pose = best[1]
        self.ground(pose)
        return pose

    def keys_of(self, tracks_or_fn, seconds, fps=30):
        n = max(2, int(round(seconds * fps)) + 1)
        return np.linspace(0, seconds, n)

    def moved(self, base, spec, u):
        """`base` moved to share `u` of `spec`, on the ground (or `air` units above it)."""
        pose = self.stance_move(base, spec, u)
        self.ground(pose)
        air = float(key_at(spec["keys"], u).get("air", 0.0))
        if air:  # a spring: the whole body off the ground by `air` units
            Wd = self.sk.world(pose)
            p = self.sk.parent.get(self.root)
            Pw = Wd[p][:3, :3] if p is not None else np.eye(3)
            pose[self.root]["translation"] = np.asarray(pose[self.root]["translation"], float) + Pw.T @ (air * self.up)
        return pose

    def move_clip(self, base, spec):
        seconds = spec["seconds"]
        times = self.keys_of(None, seconds)
        return times, [self.moved(base, spec, t / seconds) for t in times]

    def source_clip(self, name, rate=1.0):
        tracks = self.clips[name]
        d = mc.duration(tracks)
        times = np.linspace(0, d, max(2, int(round(d * 30)) + 1))
        frames = []
        for t in times:
            pose = self.full_pose(tracks, t)
            self.ground(pose)
            frames.append(pose)
        return times / rate, frames

    def walk_rate(self, name, px_per_unit, px_per_second):
        """How much faster the walk clip must play so its planted feet move back at `px_per_second`: (rate, measured units a second)."""
        tracks = self.clips[name]
        d = mc.duration(tracks)
        times = np.linspace(0, d, max(2, int(round(d * 30)) + 1))
        feet = [self.index[n + s] for n in self.bones["front_leg"][3:4] + self.bones["rear_leg"][3:4] for s in SIDES]
        pos = np.array([[self.sk.world(self.full_pose(tracks, t))[f][:3, 3] @ self.fwd for f in feet] for t in times])
        height = np.array([[self.sk.world(self.full_pose(tracks, t))[f][:3, 3] @ self.up for f in feet] for t in times])
        speeds = []
        for c in range(len(feet)):
            v = -np.diff(pos[:, c]) / np.diff(times)
            low = height[:-1, c] < height[:, c].min() + 0.25 * (height[:, c].max() - height[:, c].min())
            if low.any():
                speeds.append(float(np.median(v[low])))
        units = float(np.median(speeds))
        return (px_per_second / px_per_unit) / max(units, 1e-6), units


def write(path, an, clips, shift_nodes):
    """A clip file: the skeleton's nodes (no mesh) and `clips` {name: (times, frames)}; every bone rotates, the bones with translations in
    their frames move."""
    b = mb.Bin()
    nodes = []
    for n in an.sk.nodes:
        nodes.append({k: v for k, v in n.items() if k in ("name", "children", "translation", "rotation", "scale")})
    j = {"asset": {"version": "2.0", "generator": f"{MAKER} (meshy_quadruped)"}, "scene": 0,
         "scenes": [{"nodes": [k for k in range(len(nodes)) if k not in an.sk.parent]}], "nodes": nodes, "animations": []}
    for name, (times, frames) in clips.items():
        samplers, channels = [], []
        inp = b.add(np.asarray(times, np.float32).reshape(-1, 1), "SCALAR", 5126, minmax=True)
        for node in sorted({n for f in frames for n in f}):
            rest = an.sk.nodes[node]
            for chan, dflt in (("rotation", rest.get("rotation", [0, 0, 0, 1])), ("translation", rest.get("translation", [0, 0, 0]))):
                vals = np.array([np.asarray(f.get(node, {}).get(chan, dflt), float) for f in frames])
                if chan == "rotation":
                    # (one hemisphere: the interpolation takes the short way)
                    for i in range(1, len(vals)):
                        if vals[i] @ vals[i - 1] < 0:
                            vals[i] = -vals[i]
                else:
                    if np.allclose(vals, vals[0], atol=1e-7):
                        continue
                out = b.add(vals.astype(np.float32), "VEC4" if chan == "rotation" else "VEC3", 5126)
                samplers.append({"input": inp, "output": out, "interpolation": "LINEAR"})
                channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": chan}})
        j["animations"].append({"name": name, "samplers": samplers, "channels": channels})
    j["accessors"], j["bufferViews"], j["buffers"] = b.accs, b.views, [{"byteLength": len(b.data)}]
    return mb.write_glb(path, j, b.data)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("model")
    ap.add_argument("--out-model", required=True)
    ap.add_argument("--out-clips", required=True)
    ap.add_argument("--prefix", default="animal")
    ap.add_argument("--base-clip", default="", help="a clip whose first key is the stance the attack and the hurt start from (default: the calm standing pose of the walk, so they follow the idle)")
    ap.add_argument("--walk-clip", default="Walking")
    ap.add_argument("--px-per-unit", type=float, default=0.0)
    ap.add_argument("--walk-speed", type=float, default=0.0)
    ap.add_argument("--max-rate", type=float, default=2.0, help="the most the walk is sped up (a walk played much faster than it was made looks hurried: past this the feet slide)")
    ap.add_argument("--bones", default="", help="role=name,name;role=…  (see BONES)")
    ap.add_argument("--axes", default="0,0,1;0,1,0", help="forward;up of the animal in the file")
    ap.add_argument("--attack", default="bite", choices=sorted(ATTACKS), help="the attack's kind: a lunge and bite (the wolf) or a pounce with a paw swipe (the cat: no jaw bone)")
    ap.add_argument("--max-side", type=int, default=0, help="the colour picture's longest side in pixels (0: as it is; the import of the editor has already made it 1024)")
    ap.add_argument("--jpeg", type=int, default=90, help="the colour picture's JPEG quality (0: keep its own format)")
    ap.add_argument("--variant", action="append", default=[], help="also write the colour picture changed (brightness GAIN, then a colour multiplier R,G,B) to a JPEG: OUT.jpg[:GAIN[:R,G,B]] (a dire wolf, a winter wolf: kin on the same mesh, the definition's `texture`); repeat for more")
    ap.add_argument("--rename", action="append", default=[], help="OLD=NEW: a clip of the file written under another name (`wolf_dead` is the cat's death: `cat_dead`); repeat for more")
    ap.add_argument("--no-stand", action="store_true", help="no `PREFIX_stand` clip (the file's own idle is a calm standing one: the cat's)")
    ap.add_argument("--only", default="", help="the clips to write (names, comma separated); default every clip and the two new ones")
    a = ap.parse_args()
    bones = dict(BONES)
    for part in filter(None, a.bones.split(";")):
        k, v = part.split("=", 1)
        bones[k] = v
    axes = [[float(x) for x in s.split(",")] for s in a.axes.split(";")]
    an = Animal(a.model, bones, axes)
    # 1. on the ground: the armature up by the rest pose's lowest point
    rest_low = an.lowest({})
    an.set_shift(-rest_low)
    print(f"rest pose lowest point {rest_low:.4f}: armature node {an.sk.names[an.top]!r} moved up by {-rest_low:.4f}")
    # 2. the model file: the same, its clips left to the clip file
    g = an.g
    jj = json.loads(json.dumps(g.j))
    jj["nodes"][an.top]["translation"] = [float(x) for x in an.sk.nodes[an.top]["translation"]]
    jj, chunk = slim(jj, g.bin, a.jpeg, a.max_side)
    for spec in a.variant:
        out_jpg, _, rest = spec.partition(":")
        gain, _, tint = rest.partition(":")
        retinted(jj, chunk, out_jpg, float(gain or 0.6), [float(x) for x in (tint or "1,1,1").split(",")])
        print(f"{out_jpg}: the colour picture x{gain or 0.6} tinted {tint or '1,1,1'}")
    size = mb.write_glb(a.out_model, jj, chunk)
    print(f"{a.out_model}: {size} bytes (clips, tangents, normal and metallic-roughness pictures left out, the colour picture a JPEG of quality {a.jpeg})")
    # 3. the clips
    out = {}
    rate = 1.0
    if a.px_per_unit and a.walk_speed and a.walk_clip in an.clips:
        rate, units = an.walk_rate(a.walk_clip, a.px_per_unit, a.walk_speed)
        print(f"{a.walk_clip}: planted feet move back {units:.3f} units/s = {units * a.px_per_unit:.1f} px/s; to match {a.walk_speed} px/s play it x{rate:.3f}")
        if rate > a.max_rate:
            rate = a.max_rate
            print(f"  capped at x{rate}: the feet then slide by {100 * (1 - rate * units * a.px_per_unit / a.walk_speed):.0f} % of the ground speed (a run clip would mend it)")
    only = set(filter(None, a.only.split(",")))
    for name in an.clips:
        if only and name not in only:
            continue
        out[name] = an.source_clip(name, rate if name == a.walk_clip else 1.0)
        for spec in a.rename:
            old, _, new = spec.partition("=")
            if old == name:
                out[new] = out.pop(name)
                print(f"clip {name} written as {new}")
                name = new
        print(f"clip {name}: {out[name][0][-1]:.2f} s, {len(out[name][0])} keys")
    if a.base_clip:
        base = an.full_pose(an.clips[a.base_clip], 0.0)
        an.ground(base)
    else:
        base = an.calm_base(a.walk_clip)
    if a.walk_clip in an.clips and not a.no_stand:
        out[f"{a.prefix}_stand"] = an.move_clip(an.calm_base(a.walk_clip), STAND)
        print(f"clip {a.prefix}_stand: {STAND['seconds']} s, a calm standing loop from the walk's closest-feet pose")
    for kind, spec in (("attack", ATTACKS[a.attack]), ("hurt", HURT)):
        out[f"{a.prefix}_{kind}"] = an.move_clip(base, spec)
        print(f"clip {a.prefix}_{kind}: {spec['seconds']} s" + (f", the blow at {spec['hit']}" if "hit" in spec else ""))
    size = write(a.out_clips, an, out, None)
    print(f"{a.out_clips}: {size} bytes")


if __name__ == "__main__":
    main()
