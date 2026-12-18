"""Clips the kit makes itself, on top of the bought ones of `rig/human.glb`: poses for activities
that the rig has no clip for, each built from the rig's idle.

- `Read`: both hands in front of the chest at a book's width, the forearms raised, the head bowed
  over it (the activity *Read*: its book, an item with the hold style *Hang*, sits on the right
  hand; `gear.py` `open_book` is built for this pose). It keeps the idle's keys, so the figure
  still breathes.
- `Carry` and `Walk_carry` (the animations `carry` and `walk_carry`): the idle and the walk with
  both hands at the sides of a carried prop in front of the chest (`CARRY_GRIP`), the forearms
  forward. `Rest_spear` and `Walk_spear` (`rest_spear`, `walk_spear`, out of a fight with a spear
  or polearm in hand): the idle and the walk with the right fist at the hip, its thumb up, so the
  weapon (a *Grip* item, laid along the thumb) stands upright (`SPEAR_GRIP`). The engine plays them
  by those names (`runtime/paperdoll.rs`, `held_anim`); they keep their clip's keys otherwise.
- `Sweep_<build>_<m|f>` (one per build and sex, `sweep_clip`): the activity *Sweep*, a broom in
  both hands. The left hand is the upper one on the shaft, the right one (where the engine puts the
  broom: `broom` in `gear.py`, held at a quarter of its length) lower down; the broom slants down to
  the ground in front and a little to the right, the body leans into it. A stroke carries the
  broom's head across the ground from the right to the middle (the arms carrying it, the
  shoulders and hips turning with it) and back a little above the ground, in `SWEEP_PERIOD`
  seconds: the engine's stroke (`stroke(ActivityKind::Sweep)` in `runtime/activities.rs`), the
  stroke's end at the clip's start. Built for each body's own bone lengths, because the broom is as
  long on a dwarf as on a man and its head must stay on the ground.
- `Die_<build>_<m|f>` (one per build and sex, `die_clip`): the animation `die`. The knees give,
  the figure tips backwards and lies on its back, arms out a little, head turned; the engine plays
  it once and holds its last frame. Built for each body, so the lowest point of its voxels
  (`lowest`: the rig's skinning of the build's own figure) ends on the ground, not under it.

`write(path)` writes the rig with these clips added (the figures' `models/kit_clips.glb`). Arms are
placed by a two-bone solve (`two_bones`); `posed_keys` turns the idle's frames into a clip's keys,
changing only the bones a clip names. The same sources give the same bytes."""
import numpy as np

from kitlib import RIG, Bin, Rig, accessor, qmat, read_glb, write_glb

# Where the read pose puts the grip points (a little past the wrists, as the engine holds items)
# at the idle's first frame, in the rig's model space (x = the figure's left, y up, z forward):
# a book's width apart, at the lower chest, in front of it.
READ_GRIP = (0.09, 1.12, 0.26)
# How far the engine's grip point is past the wrist (`render/model.rs`: 0.07 of a 1.7 figure).
GRIP_PAST_WRIST = 0.07
# The bow: neck and head pitched forward (degrees).
READ_BOW = (10.0, 14.0)

# The sweep's loop (seconds) and its keys (the figures play it at SWEEP_FPS: a frame a key).
SWEEP_PERIOD = 0.9
SWEEP_FPS = 20
# The broom (`gear.py` `broom(72)`, its item 36 world pixels long): voxels from its grip to the
# tip of its bristles, its length in voxels, half its head's width.
BROOM = dict(size=36.0, voxels=72, tip=54, half=7)
# Part of the loop the stroke takes (the rest is the way back), the broom's way from the right
# hand (degrees right of straight ahead) at the stroke's start and end, how high its head goes on
# the way back (of a 1.7 figure), the shaft between the hands (of the broom's length).
SWEEP_STROKE = 0.5
SWEEP_TURN = (50.0, 10.0)
SWEEP_LIFT = 0.05
SWEEP_HANDS = 0.14
# The right hand's grip (low on the shaft) at the stroke's start and end: (right of the middle,
# height, forward) in parts of the figure's standing height, from the point between its feet.
SWEEP_GRIP = ((0.09, 0.55, 0.15), (0.04, 0.55, 0.19))
# The lean into the broom (degrees: Spine, Spine01, Spine02), more at the stroke's end; the turn
# of the shoulders and of the hips toward the broom's head (degrees, about the up axis); the head
# bowed (neck, head) and turned after the broom.
SWEEP_LEAN = ((9.0, 7.0, 4.0), 3.0)
SWEEP_TWIST = (-14.0, 4.0)
SWEEP_HIPS = (-6.0, 2.0)
SWEEP_BOW = (5.0, 8.0)

# The fall (`Die_<build>_<m|f>`, the animation `die`: played once, its last frame held while the
# figure lies): its length (seconds) and keys a second; the part of it in which the body tips over
# (from, to); how far the hips and knees bend as the legs give (degrees, at their most) and how bent
# they stay; the legs apart at the end; the arms (flung out while falling, out beside the body at
# the end, the forearms bent); the slump of the spine (Spine, Spine01, Spine02); the head (bowed
# as the knees give, laid back at the end, turned aside); the body turned a little as it lands.
DIE_LEN = 1.2
DIE_FPS = 12
DIE_TIP = (0.18, 0.85)
DIE_KNEES = (38.0, 62.0)
DIE_REST_BEND = 0.15
DIE_LEGS_APART = 7.0
DIE_ARMS = (40.0, 22.0, 10.0)
DIE_SLUMP = (6.0, 5.0, 4.0)
DIE_HEAD = (12.0, 8.0, 25.0)
DIE_TWIST = 12.0

# Carrying a prop (`Carry` standing, `Walk_carry` walking: the animations `carry` and `walk_carry`,
# which the engine plays for a figure that carries a prop): the grip points at the idle's first
# frame (x = the figure's left, y up, z forward, as READ_GRIP), at the sides of a prop as
# `render/model.rs` `carried_prop` stands it (its middle a little above the hands, its back against
# the chest), the forearms forward, the elbows down at the sides.
CARRY_GRIP = (0.19, 1.0, 0.25)
# A spear or polearm held upright at rest (`Rest_spear`, `Walk_spear`: the animations `rest_spear`
# and `walk_spear`, played out of a fight with a long weapon in hand): the right grip point at the
# hip, out to the side and in front; the forearm forward and down (no steeper than 30 degrees: the
# engine turns a *Grip* item that would run back along the forearm round), the thumb (the axis a
# *Grip* item lies along) up, leaning forward by SPEAR_LEAN degrees. The left hand stays as the
# clip has it, further than 0.3 of the height from the right one (`SPEAR_APART`): closer, the
# engine would lay a two-handed weapon along the line between the fists.
SPEAR_GRIP = (0.25, 0.98, 0.24)
SPEAR_LEAN = 6.0
SPEAR_APART = 0.3

# The smith's blow (`Forge_<build>_<m|f>`, the animation `craft`): one blow a loop of FORGE_PERIOD
# seconds, the engine's hammer stroke (`stroke(ActivityKind::Craft)` in `runtime/activities.rs`): the loop
# starts with the hammer on the anvil, the moment FORGE_HIT marks (the clip mapping's `hit`, part of the
# loop: `kit.py` writes it), when the engine throws the sparks from the hammer's head.
# The hammer (`gear.py` `smith_hammer`, the item `hammer`): its size (world pixels), voxels long, the
# grip's voxel, the head's middle (voxels up the handle) and half its length along the face.
FORGE_PERIOD = 1.1
FORGE_FPS = 20
FORGE_HIT = 0.0
SMITH_HAMMER = dict(size=12.0, voxels=24, grip=6, head=20.5, half=4.5)
# The anvil (the prop `anvil`, its model 22 world pixels tall: the face) and where its face is struck:
# world pixels in front of the smith's feet (its work spot, a tile's middle; the anvil's prop stands on
# the tile in front, at its lower edge, so the near end of its face is about 22 pixels on). A clip can't
# step forward: the engine keeps a clip's hips over the figure's place.
FORGE_ANVIL = 22.0
FORGE_REACH = 23.0
# The handle's angle above the forward horizontal (degrees) at the blow and at the top of the lift;
# the right grip at the top (right of the middle, height, forward: parts of the standing height);
# the blow's moments (parts of the loop): resting on the anvil until, lifted by, held up until.
FORGE_TILT = (-8.0, 80.0)
FORGE_TOP = (0.13, 0.8, 0.08)
FORGE_TIMES = (0.05, 0.55, 0.68)
# The lean over the anvil (degrees: Spine, Spine01, Spine02) and its more at the blow; the right
# shoulder drawn back at the top (degrees about the up axis); the head bowed (neck, head).
FORGE_LEAN = ((6.0, 6.0, 5.0), 12.0)
FORGE_TWIST = -8.0
# The hips bent forward over the anvil (the legs stay; degrees at the blow and at the top).
FORGE_HIPS = (20.0, 8.0)
FORGE_BOW = (8.0, 12.0)
# The left hand holds the work on the anvil (with tongs it hasn't got): left of the middle, above
# the face, forward (parts of FORGE_REACH).
FORGE_HOLD = (0.08, 0.04, 0.9)

# The hoe stroke (`Hoe_<build>_<m|f>`, the animation `farm`): a loop of HOE_PERIOD seconds, the
# engine's farm stroke; the loop starts with the blade in the ground about HOE_REACH world pixels in front
# of the feet, the moment HOE_HIT marks, when the engine throws the soil specks from the blade. The hoe (`gear.py` `hoe(72)`):
# its size, voxels long, the grip's voxel, the blade (voxels from the handle along the front, its
# span up the handle).
HOE_PERIOD = 1.5
HOE_FPS = 20
HOE_HIT = 0.0
HOE = dict(size=36.0, voxels=72, grip=20, out=10, span=(64, 72))
HOE_REACH = 24.0
# The handle's angle above the forward horizontal at the blow and at the top; the right grip at the
# top (parts of the standing height); the stroke's moments (as FORGE_TIMES); the shaft between the
# hands (of the hoe's length).
HOE_TILT = (-50.0, 62.0)
HOE_TOP = (0.1, 0.78, 0.16)
HOE_TIMES = (0.1, 0.62, 0.78)
HOE_HANDS = 0.16
# The handle slants in toward the middle (the right hand is at the right side, the blade lands in front).
HOE_INWARD = 0.14
# Bending into it: the hips pitched forward (the legs stay), the spine's lean (Spine, Spine01,
# Spine02) at the blow and at the top; the head bowed.
HOE_HIPS = (18.0, 3.0)
HOE_LEAN = ((8.0, 6.0, 5.0), (2.0, 1.0, 1.0))
HOE_BOW = (8.0, 10.0)

# Sitting upright (`Sit_<build>_<m|f>`, the animation `sit`): the bought sit's hips and legs (its
# first key, the content's seats are fitted to it), the hips at the medium body's height whatever the
# build (the chairs' seats don't shrink: a child's feet hang), the back upright and leaning back a
# little (degrees), the head level, the hands on the thighs (along the thigh from the hip, and above
# it: parts of the standing height). A breath (degrees of Spine02) every SIT_PERIOD seconds.
SIT_SOURCE = "Chair_Sit_Idle_M"
SIT_BACK = 4.0
SIT_HANDS = (0.62, 0.05)
SIT_PERIOD = 4.0
SIT_FPS = 8
SIT_BREATH = 1.2

# Kneading or grinding (`Knead_<build>_<m|f>`, the animation `knead`): both hands at a table's top
# (KNEAD_TABLE world pixels high, KNEAD_REACH in front of the feet), pushed away and folded back,
# the body leaning into the push; a loop of KNEAD_PERIOD seconds.
KNEAD_PERIOD = 1.5
KNEAD_FPS = 20
KNEAD_TABLE = 22.0
KNEAD_REACH = 14.0
KNEAD_PUSH = 7.0
KNEAD_APART = 0.07
KNEAD_LEAN = ((5.0, 4.0, 3.0), (11.0, 8.0, 6.0))
KNEAD_HIPS = (3.0, 9.0)
KNEAD_BOW = (10.0, 12.0)


def quat(m):
    """A rotation matrix as a quaternion (x, y, z, w)."""
    t = np.trace(m)
    if t > 0:
        s = np.sqrt(t + 1.0) * 2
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


def turn(axis, deg):
    """The rotation matrix of `deg` degrees about `axis`."""
    x, y, z = axis / np.linalg.norm(axis)
    h = np.radians(deg) / 2
    return qmat((x * np.sin(h), y * np.sin(h), z * np.sin(h), np.cos(h)))


def swing(a, b):
    """The smallest rotation (matrix) taking direction `a` to direction `b`."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    v, c = np.cross(a, b), float(np.dot(a, b))
    if np.linalg.norm(v) < 1e-9:
        return np.eye(3)
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


def smooth(t):
    """0 to 1 with no speed at either end."""
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


class Pose:
    """The rig's nodes at one moment: local (translation, rotation matrix) and world transforms."""

    def __init__(self, doc):
        self.nodes = doc["nodes"]
        self.names = [n.get("name", "") for n in self.nodes]
        self.parent = {c: i for i, n in enumerate(self.nodes) for c in n.get("children", [])}
        self.t = [np.array(n.get("translation", [0, 0, 0]), float) for n in self.nodes]
        self.r = [qmat(n.get("rotation", [0, 0, 0, 1])) for n in self.nodes]

    def i(self, name):
        return self.names.index(name)

    def world(self, i):
        m = np.eye(4)
        m[:3, :3], m[:3, 3] = self.r[i], self.t[i]
        return self.world(self.parent[i]) @ m if i in self.parent else m

    def at(self, name):
        return self.world(self.i(name))[:3, 3]

    def set_world_rotation(self, i, rot):
        """Turns node `i` so its world rotation is `rot` (its parent stays)."""
        p = self.world(self.parent[i])[:3, :3] if i in self.parent else np.eye(3)
        self.r[i] = p.T @ rot

    def aim(self, bone, child, to):
        """Swings `bone` so its child joint lies toward point `to`."""
        i = self.i(bone)
        w = self.world(i)
        self.set_world_rotation(i, swing(self.at(child) - w[:3, 3], to - w[:3, 3]) @ w[:3, :3])

    def turn_world(self, bone, axis, deg):
        """Turns `bone` (and what hangs from it) `deg` degrees about the world axis `axis`."""
        i = self.i(bone)
        self.set_world_rotation(i, turn(axis, deg) @ self.world(i)[:3, :3])

    def reach(self, side, g, grip, pole):
        """Puts arm `side` ("Left", "Right") so its grip point (`grip` past the wrist, along the
        forearm) is at `g`, the elbow bent toward `pole`."""
        s, e0, w0 = self.at(f"{side}Arm"), self.at(f"{side}ForeArm"), self.at(f"{side}Hand")
        a, b = np.linalg.norm(e0 - s), np.linalg.norm(w0 - e0)
        elbow = two_bones(s, g, a, b + grip, pole)
        self.aim(f"{side}Arm", f"{side}ForeArm", elbow)
        wrist = elbow + (g - elbow) / np.linalg.norm(g - elbow) * b
        self.aim(f"{side}ForeArm", f"{side}Hand", wrist)


def two_bones(s, g, a, b, pole):
    """The elbow of an arm from shoulder `s` (upper arm `a` long, forearm `b`) reaching `g`, bent
    toward `pole`."""
    d = g - s
    n = min(np.linalg.norm(d), (a + b) * 0.999)
    u = d / np.linalg.norm(d)
    x = (a * a - b * b + n * n) / (2 * n)
    h = np.sqrt(max(a * a - x * x, 0.0))
    p = pole - np.dot(pole, u) * u
    return s + u * x + p / np.linalg.norm(p) * h


def idle_tracks(doc, data, clip="Idle_3"):
    """The rig's idle (or another of its clips): its tracks by (node, path) as (input accessor,
    output accessor, values)."""
    idle = next(a for a in doc["animations"] if a["name"] == clip)
    tracks = {}
    for ch in idle["channels"]:
        s = idle["samplers"][ch["sampler"]]
        tracks[(ch["target"]["node"], ch["target"]["path"])] = (s["input"], s["output"], accessor(doc, data, s["output"]))
    return tracks


def posed_keys(doc, tracks, frames, shape, changed, body=None):
    """A clip's keys made from the idle: key k is the idle's frame `frames[k]`, which `shape(pose, k)`
    then changes. Returns the rotations of the `changed` bones, key by key. `body`: the node
    translations of another body's skeleton (the rig's own without), placed as the engine fits a
    shared clip to it (`add_clips_retargeted`: its own bone offsets, the hips moving by the idle's
    offsets scaled to its hip height)."""
    rest = Pose(doc)
    # (A file of clips alone has no skin: it is never given another body.)
    root = doc["skins"][0]["joints"][0] if body is not None else None
    if body is not None:
        st, dt = rest.t[root], body[root]
        hip_scale = np.linalg.norm(dt) / np.linalg.norm(st)
        rest.t = [np.array(t, float) for t in body]
    out = {name: [] for name in changed}
    for k, f in enumerate(frames):
        pose = Pose(doc)
        pose.t, pose.r = [t.copy() for t in rest.t], [r.copy() for r in rest.r]
        for (node, path), (_, _, values) in tracks.items():
            if path == "rotation":
                pose.r[node] = qmat(values[f])
            elif path == "translation" and body is None:
                pose.t[node] = np.array(values[f], float)
            elif path == "translation" and node == root:
                pose.t[node] = dt + (np.array(values[f], float) - st) * hip_scale
        shape(pose, k)
        for name in changed:
            q = quat(pose.r[pose.i(name)])
            if out[name] and np.dot(q, out[name][-1]) < 0:
                q = -q                                  # the same turn as the last key's side
            out[name].append(q)
    return out


def read_clip(doc, data):
    """The `Read` clip: the idle's keys with the arms holding a book in front and the head bowed
    over it. Returns (channels, samplers as (input accessor, output array or accessor index))."""
    tracks = idle_tracks(doc, data)
    frames = len(next(iter(tracks.values()))[2])
    held = {}

    def shape(pose, k):
        chest = pose.world(pose.i("Spine02"))
        if not held:
            # The grip points and the figure's axes fixed to the chest as they are at the first frame.
            inv = np.linalg.inv(chest)
            held["grips"] = [inv @ np.array([x * READ_GRIP[0], READ_GRIP[1], READ_GRIP[2], 1.0]) for x in (1, -1)]
            held["axes"] = chest[:3, :3].T
        # The figure's left (+x at rest), up and front as the chest has turned them now.
        left, up, front = (chest[:3, :3] @ held["axes"]).T
        # The bow, about the figure's side axis (the head pitches toward the front).
        for bone, deg in zip(("neck", "Head"), READ_BOW):
            pose.turn_world(bone, left, deg)
        for side, local in zip(("Left", "Right"), held["grips"]):
            # Elbows down at the sides, a little out and back.
            out_dir = left if side == "Left" else -left
            pose.reach(side, (chest @ local)[:3], GRIP_PAST_WRIST, -up + out_dir * 0.25 - front * 0.2)

    changed = ["neck", "Head", "LeftArm", "LeftForeArm", "RightArm", "RightForeArm"]
    out = posed_keys(doc, tracks, range(frames), shape, changed)
    channels, samplers = [], []
    for (node, path), (inp, outp, _) in tracks.items():
        name = doc["nodes"][node].get("name", "")
        samplers.append((inp, np.array(out[name], np.float32) if name in out and path == "rotation" else outp))
        channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
    return channels, samplers


def held_shape(kind, held, apart=None, scale=1.0):
    """The `shape` of a clip holding something (`kind`: "carry", both hands at a carried prop's
    sides; "spear", the right hand holding a long weapon upright), its grip points fixed to the
    chest as they are at the first key (the arms follow the body as the clip moves it). `apart`: a
    list that takes the fists' distance at each key (for checks). `scale`: the skeleton's units
    against the kit rig's (a Meshy figure in centimetres: about 100)."""
    past = GRIP_PAST_WRIST * scale

    def grip(pose, side):
        hand, fore = pose.at(f"{side}Hand"), pose.at(f"{side}ForeArm")
        return hand + (hand - fore) / np.linalg.norm(hand - fore) * past

    def shape(pose, k):
        chest = pose.world(pose.i("Spine02"))
        if not held:
            inv = np.linalg.inv(chest)
            g = CARRY_GRIP if kind == "carry" else SPEAR_GRIP
            held["grips"] = [inv @ np.array([x * g[0] * scale, g[1] * scale, g[2] * scale, 1.0]) for x in (1, -1)]
            held["axes"] = chest[:3, :3].T
            held["stand"] = pose.at("head_end")[1]
        left, up, front = (chest[:3, :3] @ held["axes"]).T
        if kind == "carry":
            # Elbows down at the sides, out and back a little: the forearms reach forward.
            for side, local in zip(("Left", "Right"), held["grips"]):
                out_dir = left if side == "Left" else -left
                pose.reach(side, (chest @ local)[:3], past, -up + out_dir * 0.4 - front * 0.3)
        else:
            # The elbow down and back at the side; the thumb up, leaning toward the front.
            pose.reach("Right", (chest @ held["grips"][1])[:3], past, -up - left * 0.3 - front * 0.5)
            i = pose.i("RightHand")
            rot = pose.world(i)[:3, :3]
            pose.set_world_rotation(i, swing(rot @ np.array([0.0, 0.0, 1.0]), turn(left, SPEAR_LEAN) @ up) @ rot)
            # The left arm swinging forward comes near the right fist: it swings a little further
            # out to the side there (with a tenth to spare for the other builds' proportions).
            for _ in range(15):
                if np.linalg.norm(grip(pose, "Left") - grip(pose, "Right")) >= SPEAR_APART * held["stand"] * 1.1:
                    break
                pose.turn_world("LeftArm", front, 3.0)
        if apart is not None:
            apart.append(float(np.linalg.norm(grip(pose, "Left") - grip(pose, "Right")) / held["stand"]))

    return shape


HELD_CHANGED = dict(carry=["LeftArm", "LeftForeArm", "RightArm", "RightForeArm"], spear=["LeftArm", "RightArm", "RightForeArm", "RightHand"])
# The kit's clips that hold something: name -> (what is held, the rig's clip they are made from).
HELD_CLIPS = {"Carry": ("carry", "Idle_3"), "Walk_carry": ("carry", "Walking"), "Rest_spear": ("spear", "Idle_3"), "Walk_spear": ("spear", "Walking")}


def held_clip(doc, data, name, apart=None, sources=None, scale=1.0):
    """A clip of HELD_CLIPS: its source clip's keys with the arms holding. Returns (channels,
    samplers) as `read_clip`. `sources`: another skeleton's own idle and walk (`{"Idle_3": …,
    "Walking": …}`), `scale` its units (`held_shape`)."""
    kind, source = HELD_CLIPS[name]
    tracks = idle_tracks(doc, data, (sources or {}).get(source, source))
    # The keys of the track with the most (the kit's clips key every track alike; a Meshy file
    # keeps a still bone with one key): the others sampled at its times.
    inp = max((t[0] for t in tracks.values()), key=lambda a: doc["accessors"][a]["count"])
    times = accessor(doc, data, inp)
    keyed = {k: (inp, outp, sampled(accessor(doc, data, i), values, times, k[1] == "rotation")) for k, (i, outp, values) in tracks.items()}
    out = posed_keys(doc, keyed, range(len(times)), held_shape(kind, {}, apart, scale), HELD_CHANGED[kind])
    channels, samplers = [], []
    for (node, path), (own, outp, _) in tracks.items():
        bone = doc["nodes"][node].get("name", "")
        # (A track keyed at the common times keeps its own times' accessor.)
        same = doc["accessors"][own]["count"] == len(times)
        samplers.append((own if same else inp, np.array(out[bone], np.float32)) if bone in out and path == "rotation" else (own, outp))
        channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
    # (A changed bone the clip doesn't turn gets a track of its own.)
    names = [n.get("name", "") for n in doc["nodes"]]
    for bone in out:
        if (names.index(bone), "rotation") not in tracks:
            samplers.append((inp, np.array(out[bone], np.float32)))
            channels.append({"sampler": len(samplers) - 1, "target": {"node": names.index(bone), "path": "rotation"}})
    return channels, samplers


def sampled(own, values, times, rotation):
    """A track's values (`own`: its key times) at `times`, linearly (rotations normalised)."""
    own, at = np.asarray(own, float).reshape(-1), np.asarray(times, float).reshape(-1)
    if len(own) == len(at) and np.allclose(own, at):
        return values
    v = np.asarray(values, float)
    out = np.array([[np.interp(t, own, v[:, c]) for c in range(v.shape[1])] for t in at])
    if rotation:
        out /= np.linalg.norm(out, axis=1, keepdims=True)
    return out


def add_held(path, idle, walk, out_path=None):
    """Adds the clips of HELD_CLIPS to a rigged figure's clip file of the kit's bone names (a Meshy
    figure's: `scripts/art/meshy_figures.py`), made on its own skeleton from its own idle and walk:
    a shared clip of the kit, fitted onto another skeleton, turns its hands by that skeleton's rest
    and its thumb no longer points up. Its units against the kit rig's from the heads' heights at
    the idles' first keys. Writes `out_path` (the file itself without)."""
    rig_doc, rig_data = read_glb(RIG)
    doc, data = read_glb(path)

    def head(d, b, clip):
        pose = Pose(d)
        for (node, kind), (_, _, values) in idle_tracks(d, b, clip).items():
            if kind == "rotation":
                pose.r[node] = qmat(values[0])
            elif kind == "translation":
                pose.t[node] = np.array(values[0], float)
        return pose.at("head_end")[1]
    scale = head(doc, data, idle) / head(rig_doc, rig_data, "Idle_3")
    out = Bin()
    out.data, out.views, out.accs = bytearray(data), doc["bufferViews"], doc["accessors"]
    doc["animations"] = [a for a in doc["animations"] if a["name"] not in HELD_CLIPS]
    for name in HELD_CLIPS:
        apart = []
        channels, samplers = held_clip(doc, data, name, apart, {"Idle_3": idle, "Walking": walk}, scale)
        made = [{"input": inp, "output": out.add(outp, "VEC4", 5126) if isinstance(outp, np.ndarray) else outp, "interpolation": "LINEAR"} for inp, outp in samplers]
        doc["animations"].append({"name": name, "channels": channels, "samplers": made})
        print(name, "fists apart (parts of the head's height):", round(min(apart), 3))
    doc["buffers"] = [{"byteLength": len(out.data)}]
    write_glb(out_path or path, doc, out.data)


def broom_measures(stand):
    """The broom in the hand of a figure `stand` model units tall, as the engine draws it
    (`render/model.rs`: an item `size` world pixels long at the figure's pixels per unit, its grip
    point 0.07 of a 1.7 figure past the wrist): (grip to the bristles' tip, half the head's width,
    the grip's way past the wrist), model units."""
    height = round(40 * stand / 1.70 * 2) / 2           # the figure's world pixels (`build.py`)
    voxel = BROOM["size"] * 2 / (height * 2 / stand) / BROOM["voxels"]
    return BROOM["tip"] * voxel, BROOM["half"] * voxel, 0.07 * stand / 1.7


def held_broom(pose, stand):
    """Where the engine draws the broom in this pose (`render/model.rs`, a *Grip* item in the right
    hand: from the grip point past the wrist, along the hand's thumb axis unless that runs back into
    the forearm, its head's wide side toward where the forearm points): (the bristles' tip, the
    head's two corners there, the right grip, the left hand's grip point)."""
    tip, half, grip = broom_measures(stand)

    def hand(side):
        w = pose.world(pose.i(f"{side}Hand"))
        along = w[:3, 3] - pose.at(f"{side}ForeArm")
        along /= np.linalg.norm(along)
        return w[:3, 3] + along * grip, w[:3, :3] @ np.array([0.0, 0.0, 1.0]), along
    g, thumb, along = hand("Right")
    axis = thumb if np.dot(thumb, along) >= -0.5 else -thumb
    end = g + axis * tip
    front = along - axis * np.dot(along, axis)
    front /= np.linalg.norm(front)
    return end, (end + front * half, end - front * half), g, hand("Left")[0]


def sweep_shape(stand):
    """The sweep's `shape` for a figure `stand` units tall: the keys' poses, and what each placed
    (for checks: the upper hand, the right grip and the bristles' tip by key)."""
    tip, _, grip = broom_measures(stand)
    keys = round(SWEEP_PERIOD * SWEEP_FPS)
    hands = SWEEP_HANDS * BROOM["voxels"] / BROOM["tip"] * tip
    placed = []
    up = np.array([0.0, 1.0, 0.0])
    left = np.array([1.0, 0.0, 0.0])

    def pose_at(pose, across, lift):
        # The hips and the shoulders turn after the broom; the back leans into it. The legs stay.
        legs = {n: pose.world(pose.i(n))[:3, :3] for n in ("LeftUpLeg", "RightUpLeg")}
        pose.turn_world("Hips", up, SWEEP_HIPS[0] + (SWEEP_HIPS[1] - SWEEP_HIPS[0]) * across)
        for n, rot in legs.items():
            pose.set_world_rotation(pose.i(n), rot)
        twist = SWEEP_TWIST[0] + (SWEEP_TWIST[1] - SWEEP_TWIST[0]) * across
        for bone, deg in zip(("Spine", "Spine01", "Spine02"), SWEEP_LEAN[0]):
            pose.turn_world(bone, up, twist / 3)
            pose.turn_world(bone, left, deg + SWEEP_LEAN[1] * across / 3)
        # The right hand's grip, the broom's way from it, its head on the ground and the upper
        # hand further up the shaft.
        g = np.array([a + (b - a) * across for a, b in zip(*SWEEP_GRIP)]) * stand * np.array([-1.0, 1.0, 1.0])
        way = np.radians(SWEEP_TURN[0] + (SWEEP_TURN[1] - SWEEP_TURN[0]) * across)
        along = np.sqrt(max(tip ** 2 - (g[1] - lift) ** 2, 1e-6))
        head = np.array([g[0] - along * np.sin(way), lift, g[2] + along * np.cos(way)])
        down = (head - g) / np.linalg.norm(head - g)
        piv = g - down * hands
        for bone, deg in zip(("neck", "Head"), SWEEP_BOW):
            pose.turn_world(bone, left, deg)
        pose.turn_world("Head", up, -np.degrees(way) * 0.3)
        # The right arm low on the shaft, its elbow down and out; the left one across, higher up.
        pose.reach("Right", g, grip, -up - left * 0.6 - np.array([0, 0, 0.3]))
        pose.reach("Left", piv, grip, -up * 0.6 + left * 0.8 - np.array([0, 0, 0.4]))
        # Thumbs toward the bristles: the engine lays the broom along the right one's.
        for side in ("Right", "Left"):
            i = pose.i(f"{side}Hand")
            rot = pose.world(i)[:3, :3]
            pose.set_world_rotation(i, swing(rot @ np.array([0.0, 0.0, 1.0]), down) @ rot)
        return piv, g, head

    def shape(pose, k):
        phase = (k % keys) / keys
        # How far the broom's head has come across (0: at the right, 1: the stroke's end; the loop
        # starts there) and how high it is (only on the way back).
        if phase < 1 - SWEEP_STROKE:
            u = phase / (1 - SWEEP_STROKE)
            across, lift = 1 - smooth(u), SWEEP_LIFT * stand / 1.7 * np.sin(np.pi * u)
        else:
            across, lift = smooth((phase - (1 - SWEEP_STROKE)) / SWEEP_STROKE), 0.0
        # The head's wide side follows the forearm and tilts a little: raised until its lower
        # corner is on the ground (twice: raising it tilts it a little differently).
        start = ([t.copy() for t in pose.t], [r.copy() for r in pose.r])
        raised = 0.0
        for _ in range(3):
            pose.t, pose.r = [t.copy() for t in start[0]], [r.copy() for r in start[1]]
            done = pose_at(pose, across, lift + raised)
            low = min(c[1] for c in held_broom(pose, stand)[1]) - lift
            if low >= -1e-4:
                break
            raised -= low
        placed.append(done)

    return shape, keys, placed


SWEEP_CHANGED = ["Hips", "LeftUpLeg", "RightUpLeg", "Spine", "Spine01", "Spine02", "neck", "Head", "LeftArm", "LeftForeArm", "LeftHand", "RightArm", "RightForeArm", "RightHand"]


def sweep_clip(doc, data, body, stand, out):
    """A `Sweep` clip for a body (its skeleton's node translations, its standing height): the
    idle's first frame, shaped by `sweep_shape`, a key every 1 / SWEEP_FPS seconds; the bones it
    doesn't move keep the idle's first frame. Its keys go into `out` (a `Bin`); returns
    (channels, samplers)."""
    tracks = idle_tracks(doc, data)
    shape, keys, _ = sweep_shape(stand)
    # (The last key is the first again: the loop closes.)
    rots = posed_keys(doc, tracks, [0] * (keys + 1), shape, SWEEP_CHANGED, body)
    times = out.add(np.arange(keys + 1, dtype=np.float32) / SWEEP_FPS, "SCALAR", 5126, minmax=True)
    still = out.add(np.array([0.0, keys / SWEEP_FPS], np.float32), "SCALAR", 5126, minmax=True)
    channels, samplers = [], []
    for (node, path), (_, _, values) in tracks.items():
        name = doc["nodes"][node].get("name", "")
        if name in rots and path == "rotation":
            samplers.append((times, out.add(np.array(rots[name], np.float32), "VEC4", 5126)))
        else:
            samplers.append((still, out.add(np.array([values[0], values[0]], np.float32), "VEC4" if path == "rotation" else "VEC3", 5126)))
        channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
    return channels, samplers


def px_unit(stand):
    """Model units a world pixel is on a figure `stand` units tall (`build.py`: drawn
    round(40 * stand / 1.7) world pixels tall)."""
    return stand / (round(40 * stand / 1.70 * 2) / 2)


def held_grip(pose, stand, side="Right"):
    """A hand as the engine holds a *Grip* item in it (`render/model.rs`): (the grip point past the
    wrist, the item's axis: the thumb's unless that runs back into the forearm, the item's front:
    where the forearm points, square to the axis)."""
    w = pose.world(pose.i(f"{side}Hand"))
    along = w[:3, 3] - pose.at(f"{side}ForeArm")
    along /= np.linalg.norm(along)
    g = w[:3, 3] + along * 0.07 * stand / 1.7
    thumb = w[:3, :3] @ np.array([0.0, 0.0, 1.0])
    axis = thumb if np.dot(thumb, along) >= -0.5 else -thumb
    front = along - axis * np.dot(along, axis)
    n = np.linalg.norm(front)
    return g, axis, (front / n if n > 1e-6 else np.array([0.0, -1.0, 0.0]))


def thumb_to(pose, side, direction):
    """Turns hand `side` so its thumb axis (the engine's grip axis) runs along `direction`."""
    i = pose.i(f"{side}Hand")
    rot = pose.world(i)[:3, :3]
    pose.set_world_rotation(i, swing(rot @ np.array([0.0, 0.0, 1.0]), direction) @ rot)


def loop_phase(t, times):
    """How far a work stroke is raised (0: struck, 1: at the top) at part `t` of its loop: resting
    until `times[0]`, lifted (eased) until `times[1]`, held until `times[2]`, then brought down,
    faster and faster, to the loop's end."""
    a, b, c = times
    if t < a:
        return 0.0
    if t < b:
        return smooth((t - a) / (b - a))
    if t < c:
        return 1.0
    u = (t - c) / (1.0 - c)
    return 1.0 - u * u


def sagittal(deg):
    """A direction in the figure's middle plane, `deg` degrees above the forward horizontal."""
    a = np.radians(deg)
    return np.array([0.0, np.sin(a), np.cos(a)])


def lean_body(pose, lean, hips=0.0, twist=0.0, bow=(0.0, 0.0)):
    """Bends the upper body forward (degrees about the figure's side axis: the hips with the legs
    kept, then Spine, Spine01, Spine02), turns the shoulders (`twist`, about the up axis) and bows
    the head (neck, Head)."""
    up, left = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0])
    if hips:
        legs = {n: pose.world(pose.i(n))[:3, :3] for n in ("LeftUpLeg", "RightUpLeg")}
        pose.turn_world("Hips", left, hips)
        for n, rot in legs.items():
            pose.set_world_rotation(pose.i(n), rot)
    for bone, deg in zip(("Spine", "Spine01", "Spine02"), lean):
        pose.turn_world(bone, up, twist / 3)
        pose.turn_world(bone, left, deg)
    for bone, deg in zip(("neck", "Head"), bow):
        pose.turn_world(bone, left, deg)


def forge_shape(stand):
    """The smith's blow for a figure `stand` units tall: the keys' poses, and where each put the
    hammer (for checks: the head's middle and its lowest point, by key)."""
    px = px_unit(stand)
    vox = SMITH_HAMMER["size"] * px / SMITH_HAMMER["voxels"]
    head = (SMITH_HAMMER["head"] - SMITH_HAMMER["grip"]) * vox
    half = SMITH_HAMMER["half"] * vox
    keys = round(FORGE_PERIOD * FORGE_FPS)
    up, left = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0])
    anvil, reach = FORGE_ANVIL * px, FORGE_REACH * px
    placed = []

    def pose_at(pose, s, raised):
        lean_body(pose, [d + FORGE_LEAN[1] * (1 - s) / 3 for d in FORGE_LEAN[0]], hips=FORGE_HIPS[0] + (FORGE_HIPS[1] - FORGE_HIPS[0]) * s, twist=FORGE_TWIST * s, bow=FORGE_BOW)
        # The handle's way, the right grip: at the blow the head's face on the anvil, at the top
        # beside the head; between them on an arc bulging up.
        way = sagittal(FORGE_TILT[0] + (FORGE_TILT[1] - FORGE_TILT[0]) * s)
        x = -FORGE_TOP[0] * stand
        strike = np.array([x, anvil + half + raised, reach]) - sagittal(FORGE_TILT[0]) * head
        top = np.array([x, max(FORGE_TOP[1] * stand, strike[1] + 0.3 * stand), FORGE_TOP[2] * stand])
        g = strike + (top - strike) * s + up * 0.08 * stand * np.sin(np.pi * s)
        pose.reach("Right", g, GRIP_PAST_WRIST * stand / 1.7, -up - left * 0.7 - np.array([0, 0, 0.2]))
        thumb_to(pose, "Right", way)
        # The left hand on the work.
        hold = np.array([FORGE_HOLD[0] * stand, anvil + FORGE_HOLD[1] * stand, reach * FORGE_HOLD[2]])
        pose.reach("Left", hold, GRIP_PAST_WRIST * stand / 1.7, -up + left * 0.7 - np.array([0, 0, 0.3]))
        thumb_to(pose, "Left", np.array([-0.4, 0.0, 1.0]))

    def shape(pose, k):
        s = loop_phase((k % keys) / keys, FORGE_TIMES)
        # The face of the head is raised or lowered until its lowest corner is on the anvil (the
        # engine turns the face with the forearm).
        start = ([t.copy() for t in pose.t], [r.copy() for r in pose.r])
        raised = 0.0
        for _ in range(4):
            pose.t, pose.r = [t.copy() for t in start[0]], [r.copy() for r in start[1]]
            pose_at(pose, s, raised)
            g, axis, front = held_grip(pose, stand)
            mid = g + axis * head
            low = min((mid + front * half)[1], (mid - front * half)[1])
            if s > 0 or abs(low - anvil) < 1e-4:
                break
            raised -= low - anvil
        placed.append((mid, low))

    return shape, keys, placed


def hoe_shape(stand):
    """The hoe stroke for a figure `stand` units tall: the keys' poses, and the blade's lowest point
    by key (for checks: (its place, its height))."""
    px = px_unit(stand)
    vox = HOE["size"] * px / HOE["voxels"]
    keys = round(HOE_PERIOD * HOE_FPS)
    up, left = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0])
    hands = HOE_HANDS * HOE["size"] * px
    placed = []

    def blade(pose):
        g, axis, front = held_grip(pose, stand)
        pts = [g + axis * (y - HOE["grip"]) * vox + front * HOE["out"] * vox for y in HOE["span"]]
        return min(pts, key=lambda p: p[1])

    def pose_at(pose, s, raised):
        lean = [a + (b - a) * s for a, b in zip(*HOE_LEAN)]
        lean_body(pose, lean, hips=HOE_HIPS[0] + (HOE_HIPS[1] - HOE_HIPS[0]) * s, bow=HOE_BOW)
        way = sagittal(HOE_TILT[0] + (HOE_TILT[1] - HOE_TILT[0]) * s) + np.array([HOE_INWARD, 0.0, 0.0])
        way /= np.linalg.norm(way)
        x = -HOE_TOP[0] * stand
        # At the blow: the grip back along the handle from the blade's place on the ground.
        far = (HOE["span"][1] - HOE["grip"]) * vox
        down = sagittal(HOE_TILT[0]) + np.array([HOE_INWARD, 0.0, 0.0])
        strike = np.array([0.0, raised, HOE_REACH * px]) - down / np.linalg.norm(down) * far
        top = np.array([-HOE_TOP[0] * stand, HOE_TOP[1] * stand, HOE_TOP[2] * stand])
        g = strike + (top - strike) * s + up * 0.06 * stand * np.sin(np.pi * s)
        pose.reach("Right", g, GRIP_PAST_WRIST * stand / 1.7, -up - left * 0.6 - np.array([0, 0, 0.3]))
        thumb_to(pose, "Right", way)
        # The left hand lower on the shaft (toward the blade), across the body.
        g2, axis, _ = held_grip(pose, stand)
        pose.reach("Left", g2 + axis * hands, GRIP_PAST_WRIST * stand / 1.7, -up * 0.6 + left * 0.8 - np.array([0, 0, 0.4]))
        thumb_to(pose, "Left", axis)

    def shape(pose, k):
        s = loop_phase((k % keys) / keys, HOE_TIMES)
        start = ([t.copy() for t in pose.t], [r.copy() for r in pose.r])
        raised = 0.0
        for _ in range(4):
            pose.t, pose.r = [t.copy() for t in start[0]], [r.copy() for r in start[1]]
            pose_at(pose, s, raised)
            low = blade(pose)
            if s > 0 or abs(low[1]) < 1e-4:
                break
            raised -= low[1]
        placed.append(low)

    return shape, keys, placed


def knead_shape(stand):
    """Kneading (or turning a quern) for a figure `stand` units tall: both hands on the table's top,
    pushed away with the heels of the hands and drawn back folding, the body leaning into the push.
    Returns the shape, its keys and the hands' places by key."""
    px = px_unit(stand)
    keys = round(KNEAD_PERIOD * KNEAD_FPS)
    up, left = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0])
    placed = []

    def shape(pose, k):
        t = (k % keys) / keys
        # Pushed away in the first half (eased), folded back over the top in the second.
        push = smooth(t / 0.5) if t < 0.5 else 1.0 - smooth((t - 0.5) / 0.5)
        lift = 0.0 if t < 0.5 else np.sin(np.pi * (t - 0.5) / 0.5) * 2.5 * px
        lean_body(pose, [a + (b - a) * push for a, b in zip(*KNEAD_LEAN)], hips=KNEAD_HIPS[0] + (KNEAD_HIPS[1] - KNEAD_HIPS[0]) * push, bow=KNEAD_BOW)
        z = (KNEAD_REACH + KNEAD_PUSH * push) * px
        y = KNEAD_TABLE * px + 1.0 * px + lift
        for side, sx in (("Left", 1.0), ("Right", -1.0)):
            g = np.array([sx * KNEAD_APART * stand, y, z])
            pose.reach(side, g, GRIP_PAST_WRIST * stand / 1.7, -up + left * sx * 0.8 - np.array([0, 0, 0.3]))
            # The palms down, the fingers forward: the thumb axis inward.
            thumb_to(pose, side, np.array([-sx, -0.3, 0.3]))
        placed.append((pose.at("LeftHand"), pose.at("RightHand")))

    return shape, keys, placed


WORK_CHANGED = ["Hips", "LeftUpLeg", "RightUpLeg", "Spine", "Spine01", "Spine02", "neck", "Head", "LeftArm", "LeftForeArm", "LeftHand", "RightArm", "RightForeArm", "RightHand"]
# The kit's work clips made for each build and sex: name prefix -> (its shape maker, frames a second).
WORK = {"Forge": (forge_shape, FORGE_FPS), "Hoe": (hoe_shape, HOE_FPS), "Knead": (knead_shape, KNEAD_FPS)}


def work_name(kind, build, female):
    """A work clip of a build's figures (`Forge`, `Hoe`, `Knead`, `Sit`; `kit.py` maps their
    animations `craft`, `farm`, `knead`, `sit` to them)."""
    return f"{kind}_{build}_{'f' if female else 'm'}"


def work_clip(doc, data, body, stand, out, kind):
    """A work clip of WORK for a body: the idle's first frame, shaped, a key a frame; the bones it
    doesn't move keep the idle's first frame. Returns (channels, samplers) as `sweep_clip`."""
    make, fps = WORK[kind]
    tracks = idle_tracks(doc, data)
    shape, keys, _ = make(stand)
    rots = posed_keys(doc, tracks, [0] * (keys + 1), shape, WORK_CHANGED, body)
    times = out.add(np.arange(keys + 1, dtype=np.float32) / fps, "SCALAR", 5126, minmax=True)
    still = out.add(np.array([0.0, keys / fps], np.float32), "SCALAR", 5126, minmax=True)
    channels, samplers = [], []
    for (node, path), (_, _, values) in tracks.items():
        name = doc["nodes"][node].get("name", "")
        if name in rots and path == "rotation":
            samplers.append((times, out.add(np.array(rots[name], np.float32), "VEC4", 5126)))
        else:
            samplers.append((still, out.add(np.array([values[0], values[0]], np.float32), "VEC4" if path == "rotation" else "VEC3", 5126)))
        channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
    return channels, samplers


SIT_CHANGED = ["Spine", "Spine01", "Spine02", "neck", "Head", "LeftArm", "LeftForeArm", "LeftHand", "RightArm", "RightForeArm", "RightHand", "LeftUpLeg", "LeftLeg", "RightUpLeg", "RightLeg"]


def sit_shape(doc, body, stand, seat):
    """Sitting upright for a body: the bought sit's first key with the hips at `seat` (where the
    engine puts them, model units), the back upright, the head level, the hands on the thighs, a
    breath. Returns the shape, its keys and the hips' place to write (the engine's fit undone)."""
    keys = round(SIT_PERIOD * SIT_FPS)
    up, left = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0])
    root = doc["skins"][0]["joints"][0]
    placed = []

    def shape(pose, k):
        i = pose.i("Hips")
        pose.t[i] = np.array(seat, float)
        # A long-legged build's feet would go into the floor: its knees rise until the ankles are
        # as high as standing.
        for side in ("Left", "Right"):
            for _ in range(20):
                if pose.at(f"{side}Foot")[1] >= 0.1 * stand / 1.75:
                    break
                pose.turn_world(f"{side}UpLeg", left, -2.0)
                pose.turn_world(f"{side}Leg", left, 2.0)
        # The back: from the hips to the neck straight up, leaning back a little; then breathing.
        hips, neck = pose.at("Spine"), pose.at("neck")
        want = turn(left, -SIT_BACK) @ up
        pose.set_world_rotation(pose.i("Spine"), swing(neck - hips, want) @ pose.world(pose.i("Spine"))[:3, :3])
        pose.turn_world("Spine02", left, SIT_BREATH * np.sin(2 * np.pi * k / keys))
        # The head level: the neck to the head's top straight up.
        n0, top = pose.at("neck"), pose.at("head_end")
        pose.set_world_rotation(pose.i("neck"), swing(top - n0, up) @ pose.world(pose.i("neck"))[:3, :3])
        # The hands on the thighs, the elbows at the sides.
        for side, sx in (("Left", 1.0), ("Right", -1.0)):
            hip, knee = pose.at(f"{side}UpLeg"), pose.at(f"{side}Leg")
            g = hip + (knee - hip) * SIT_HANDS[0] + up * SIT_HANDS[1] * stand + left * sx * 0.01 * stand
            pose.reach(side, g, GRIP_PAST_WRIST * stand / 1.7, -up * 0.5 + left * sx * 0.5 - np.array([0, 0, 0.6]))
            thumb_to(pose, side, np.array([-sx * 0.5, 0.0, 1.0]))
        placed.append(pose.t[i].copy())

    return shape, keys, placed, root


def sit_clip(doc, data, body, stand, out, seat):
    """A `Sit` clip for a body (its skeleton's node translations, its standing height, where the
    engine is to put its hips): see `sit_shape`. Returns (channels, samplers)."""
    tracks = idle_tracks(doc, data, SIT_SOURCE)
    shape, keys, placed, root = sit_shape(doc, body, stand, seat)
    rots = posed_keys(doc, tracks, [0] * (keys + 1), shape, SIT_CHANGED, body)
    # The engine places the root at dt + (v - st) * |dt| / |st| (`add_clips_retargeted`).
    st, dt = np.array(doc["nodes"][root]["translation"], float), np.array(body[root], float)
    k = np.linalg.norm(dt) / np.linalg.norm(st)
    hips = np.array([st + (p - dt) / k for p in placed], np.float32)
    times = out.add(np.arange(keys + 1, dtype=np.float32) / SIT_FPS, "SCALAR", 5126, minmax=True)
    still = out.add(np.array([0.0, keys / SIT_FPS], np.float32), "SCALAR", 5126, minmax=True)
    channels, samplers = [], []
    for (node, path), (_, _, values) in tracks.items():
        name = doc["nodes"][node].get("name", "")
        if name in rots and path == "rotation":
            samplers.append((times, out.add(np.array(rots[name], np.float32), "VEC4", 5126)))
        elif node == root and path == "translation":
            samplers.append((times, out.add(hips, "VEC3", 5126)))
        else:
            samplers.append((still, out.add(np.array([values[0], values[0]], np.float32), "VEC4" if path == "rotation" else "VEC3", 5126)))
        channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
    return channels, samplers


def sit_seat(doc, data):
    """Where the bought sit puts the medium man's hips (model units): every build's seat."""
    tracks = idle_tracks(doc, data, SIT_SOURCE)
    root = doc["skins"][0]["joints"][0]
    body = family_bodies()[("medium", False)][0]
    st, dt = np.array(doc["nodes"][root]["translation"], float), np.array(body[root], float)
    v = np.array(tracks[(root, "translation")][2][0], float)
    return dt + (v - st) * np.linalg.norm(dt) / np.linalg.norm(st)


def family_bodies():
    """The kit's skeletons by (family, female): (node translations, standing height)."""
    import figure
    import kit
    out = {}
    for build in kit.FAMILIES:
        for female in (False, True):
            b = kit.build_of(build, female)
            out[(build, female)] = ([n["t"] for n in Rig().proportions(**b.get("rig", {})).nodes], figure.Figure(b).stand())
    return out


def ground_points(build, female):
    """The voxel corners of a build's plain figure (its head and its clothes) with their bones:
    (points, joint indices, weights, the joints' inverse bind matrices) for finding where a pose
    touches the ground."""
    import figure
    import kit
    fig = figure.Figure(kit.build_of(build, female))
    pts, js, ws = [], [], []
    for mesh in (fig.body(), fig.outfit("clothes")):
        for quads in mesh.prims.values():
            for corners, _, w in quads:
                jj = [j for j, _ in w] + [0] * (4 - len(w))
                ww = [v for _, v in w] + [0.0] * (4 - len(w))
                for p in corners:
                    pts.append(p)
                    js.append(jj)
                    ws.append(ww)
    world = fig.rig.world()
    ib = np.array([np.linalg.inv(world[n]) for n in fig.rig.joints])
    return np.array(pts), np.array(js), np.array(ws), ib


def lowest(pose, joints, ground):
    """The lowest point (y) of the figure in `pose`: its voxel corners skinned."""
    pts, js, ws, ib = ground
    mats = np.array([pose.world(n) for n in joints]) @ ib
    hom = np.hstack([pts, np.ones((len(pts), 1))])
    y = np.zeros(len(pts))
    for s in range(4):
        y += ws[:, s] * np.einsum("nj,nj->n", mats[js[:, s], 1, :], hom)
    return float(y.min())


def die_shape(ground, joints, root, front=False):
    """The fall's `shape`: the knees give, the body tips over backwards and lies on its back (with
    `front`, forwards onto its face: a figure with a tail, which has no bones of its own and would
    stick into the ground under a back), the arms thrown out, the head turned aside; every key lowered or raised so the figure's lowest
    point is on the ground (it neither floats nor sinks). Records the root's place by key."""
    keys = round(DIE_LEN * DIE_FPS)
    left, up = np.array([1.0, 0.0, 0.0]), np.array([0.0, 1.0, 0.0])
    placed = []

    def bump(t, at, width):
        return float(np.exp(-((t - at) / width) ** 2))

    def shape(pose, k):
        t = min(k, keys) / keys
        fall = smooth((t - DIE_TIP[0]) / (DIE_TIP[1] - DIE_TIP[0]))
        give = bump(t, .3, .2) + DIE_REST_BEND * smooth(t / .9)
        for side, sx in (("Left", 1), ("Right", -1)):
            pose.turn_world(f"{side}UpLeg", left, -DIE_KNEES[0] * give)
            pose.turn_world(f"{side}UpLeg", np.array([0.0, 0.0, 1.0]), sx * DIE_LEGS_APART * fall)
            pose.turn_world(f"{side}Leg", left, DIE_KNEES[1] * give)
            # The arms: flung up and out while falling, lying out beside the body at the end.
            out_deg = DIE_ARMS[0] * bump(t, .55, .22) + DIE_ARMS[1] * fall
            pose.turn_world(f"{side}Arm", np.array([0.0, 0.0, 1.0]), sx * out_deg)
            pose.turn_world(f"{side}ForeArm", left, -DIE_ARMS[2] * fall)
        for bone, deg in zip(("Spine", "Spine01", "Spine02"), DIE_SLUMP):
            pose.turn_world(bone, left, deg * (bump(t, .25, .2) - .3 * fall))
        pose.turn_world("neck", left, DIE_HEAD[0] * bump(t, .3, .2) - DIE_HEAD[1] * fall)
        pose.turn_world("Head", up, DIE_HEAD[2] * fall)
        # Over backwards about the figure's side axis, turned a little as it lands.
        pose.turn_world("Hips", left, (90.0 if front else -90.0) * fall)
        pose.turn_world("Hips", up, DIE_TWIST * fall)
        i = pose.i("Hips")
        pose.t[i] = pose.t[i].copy()
        pose.t[i][1] -= lowest(pose, joints, ground)
        placed.append(pose.t[i].copy())

    return shape, keys, placed


DIE_CHANGED = ["Hips", "Spine", "Spine01", "Spine02", "neck", "Head", "LeftArm", "LeftForeArm", "RightArm", "RightForeArm", "LeftUpLeg", "LeftLeg", "RightUpLeg", "RightLeg"]


def die_clip(doc, data, body, build, female, out, front=False):
    """A `Die` clip for a body (its skeleton's node translations): the idle's first frame shaped by
    `die_shape`, a key every 1 / DIE_FPS seconds, the hips' place too (written so the engine, which
    fits the hips' moves to a body's hip height, puts them where they were solved). The bones it
    doesn't move keep the idle's first frame. Its keys go into `out`; returns (channels, samplers)."""
    tracks = idle_tracks(doc, data)
    joints = doc["skins"][0]["joints"]
    root = joints[0]
    ground = ground_points(build, female)
    shape, keys, placed = die_shape(ground, joints, root, front)
    rots = posed_keys(doc, tracks, [0] * (keys + 1), shape, DIE_CHANGED, body)
    # The engine places the root at dt + (v - st) * |dt| / |st| (`add_clips_retargeted`).
    st, dt = np.array(doc["nodes"][root]["translation"], float), np.array(body[root], float)
    k = np.linalg.norm(dt) / np.linalg.norm(st)
    hips = np.array([st + (p - dt) / k for p in placed], np.float32)
    times = out.add(np.arange(keys + 1, dtype=np.float32) / DIE_FPS, "SCALAR", 5126, minmax=True)
    still = out.add(np.array([0.0, keys / DIE_FPS], np.float32), "SCALAR", 5126, minmax=True)
    channels, samplers = [], []
    for (node, path), (_, _, values) in tracks.items():
        name = doc["nodes"][node].get("name", "")
        if name in rots and path == "rotation":
            samplers.append((times, out.add(np.array(rots[name], np.float32), "VEC4", 5126)))
        elif node == root and path == "translation":
            samplers.append((times, out.add(hips, "VEC3", 5126)))
        else:
            samplers.append((still, out.add(np.array([values[0], values[0]], np.float32), "VEC4" if path == "rotation" else "VEC3", 5126)))
        channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
    return channels, samplers


def die_name(build, female, front=False):
    """The fall of a build's figures (`kit.py` maps their animation `die` to it): forwards for
    the figures with a tail."""
    return f"Die_{build}_{'f' if female else 'm'}" + ("_front" if front else "")


def bodies():
    """The kit's skeletons: clip name -> (node translations, standing height), a sweep per build
    and sex (`kit.py`'s BUILDS)."""
    import figure
    import kit
    out = {}
    for build in kit.FAMILIES:
        for female in (False, True):
            b = kit.build_of(build, female)
            rig = Rig().proportions(**b.get("rig", {}))
            out[sweep_name(build, female)] = ([n["t"] for n in rig.nodes], figure.Figure(b).stand())
    return out


def sweep_name(build, female):
    """The sweep clip of a build's figures (`kit.py` maps their animation `sweep` to it)."""
    return f"Sweep_{build}_{'f' if female else 'm'}"


def write(path):
    """The rig (`rig/human.glb`) with the kit's own clips added, written to `path`."""
    doc, data = read_glb(RIG)
    out = Bin()
    out.data, out.views, out.accs = bytearray(data), doc["bufferViews"], doc["accessors"]
    channels, samplers = read_clip(doc, data)
    made = []
    for inp, outp in samplers:
        if isinstance(outp, np.ndarray):
            outp = out.add(outp, "VEC4", 5126)
        made.append({"input": inp, "output": outp, "interpolation": "LINEAR"})
    doc["animations"].append({"name": "Read", "channels": channels, "samplers": made})
    for name in HELD_CLIPS:
        channels, samplers = held_clip(doc, data, name)
        made = [{"input": inp, "output": out.add(outp, "VEC4", 5126) if isinstance(outp, np.ndarray) else outp, "interpolation": "LINEAR"} for inp, outp in samplers]
        doc["animations"].append({"name": name, "channels": channels, "samplers": made})
    for name, (body, stand) in bodies().items():
        channels, samplers = sweep_clip(doc, data, body, stand, out)
        doc["animations"].append({"name": name, "channels": channels, "samplers": [{"input": i, "output": o, "interpolation": "LINEAR"} for i, o in samplers]})
    import kit
    for build in kit.FAMILIES:
        for female in (False, True):
            b = kit.build_of(build, female)
            body = [n["t"] for n in Rig().proportions(**b.get("rig", {})).nodes]
            for front in (False, True):
                channels, samplers = die_clip(doc, data, body, build, female, out, front)
                doc["animations"].append({"name": die_name(build, female, front), "channels": channels, "samplers": [{"input": i, "output": o, "interpolation": "LINEAR"} for i, o in samplers]})
    # (Added after the clips that were there, so theirs keep their bytes.)
    seat = sit_seat(doc, data)
    for (build, female), (body, stand) in family_bodies().items():
        for kind in WORK:
            channels, samplers = work_clip(doc, data, body, stand, out, kind)
            doc["animations"].append({"name": work_name(kind, build, female), "channels": channels, "samplers": [{"input": i, "output": o, "interpolation": "LINEAR"} for i, o in samplers]})
        channels, samplers = sit_clip(doc, data, body, stand, out, seat)
        doc["animations"].append({"name": work_name("Sit", build, female), "channels": channels, "samplers": [{"input": i, "output": o, "interpolation": "LINEAR"} for i, o in samplers]})
    doc["buffers"] = [{"byteLength": len(out.data)}]
    write_glb(path, doc, out.data)


if __name__ == "__main__":
    # clips.py held CLIPS.glb IDLE WALK [OUT.glb]: `add_held` (the demo guard: models/demo_guard_clips.glb Idle_3 walking_2).
    import sys
    if sys.argv[1:2] == ["held"] and len(sys.argv) >= 5:
        add_held(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5] if len(sys.argv) > 5 else None)
    else:
        raise SystemExit("usage: clips.py held CLIPS.glb IDLE WALK [OUT.glb]")
