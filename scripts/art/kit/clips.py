"""Clips the kit makes itself, on top of the bought ones of `rig/human.glb`: poses for activities
that the rig has no clip for, each built from the rig's idle so the figure still breathes.

- `Read`: both hands in front of the chest at a book's width, the forearms raised, the head bowed
  over it (the activity *Read*: its book, an item with the hold style *Hang*, sits on the right
  hand; `gear.py` `open_book` is built for this pose).

`write(path)` writes the rig with these clips added (the figures' `models/kit_clips.glb`). Arms are
placed by a two-bone solve toward points fixed to the chest, so the hands ride its breathing; only
the arms, the neck and the head are changed, every other track is the idle's own. The same sources
give the same bytes."""
import numpy as np

from kitlib import RIG, Bin, accessor, qmat, read_glb, write_glb

# Where the read pose puts the grip points (a little past the wrists, as the engine holds items)
# at the idle's first frame, in the rig's model space (x = the figure's left, y up, z forward):
# a book's width apart, at the lower chest, in front of it.
READ_GRIP = (0.09, 1.12, 0.26)
# How far the engine's grip point is past the wrist (`render/model.rs`: 0.07 of a 1.7 figure).
GRIP_PAST_WRIST = 0.07
# The bow: neck and head pitched forward (degrees).
READ_BOW = (10.0, 14.0)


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


def read_clip(doc, data):
    """The `Read` clip: the idle's keys with the arms holding a book in front and the head bowed
    over it. Returns (channels, samplers as (input accessor, output array or accessor index))."""
    idle = next(a for a in doc["animations"] if a["name"] == "Idle_3")
    rest = Pose(doc)
    tracks = {}
    for ch in idle["channels"]:
        s = idle["samplers"][ch["sampler"]]
        tracks[(ch["target"]["node"], ch["target"]["path"])] = (s["input"], s["output"], accessor(doc, data, s["output"]))
    times = next(iter(tracks.values()))[0]
    frames = len(next(iter(tracks.values()))[2])
    changed = ["neck", "Head", "LeftArm", "LeftForeArm", "RightArm", "RightForeArm"]
    out = {name: [] for name in changed}
    chest_to_grip = None
    for k in range(frames):
        pose = Pose(doc)
        pose.t, pose.r = [t.copy() for t in rest.t], [r.copy() for r in rest.r]
        for (node, path), (_, _, values) in tracks.items():
            if path == "rotation":
                pose.r[node] = qmat(values[k])
            elif path == "translation":
                pose.t[node] = np.array(values[k], float)
        chest = pose.world(pose.i("Spine02"))
        if chest_to_grip is None:
            # The grip points and the figure's axes fixed to the chest as they are at the first frame.
            inv = np.linalg.inv(chest)
            chest_to_grip = [inv @ np.array([x * READ_GRIP[0], READ_GRIP[1], READ_GRIP[2], 1.0]) for x in (1, -1)]
            axes = chest[:3, :3].T
        # The figure's left (+x at rest), up and front as the chest has turned them now.
        left, up, front = (chest[:3, :3] @ axes).T
        # The bow, about the figure's side axis (the head pitches toward the front).
        for bone, deg in zip(("neck", "Head"), READ_BOW):
            i = pose.i(bone)
            pose.set_world_rotation(i, turn(left, deg) @ pose.world(i)[:3, :3])
        for side, local in zip(("Left", "Right"), chest_to_grip):
            g = (chest @ local)[:3]
            s, e0, w0 = pose.at(f"{side}Arm"), pose.at(f"{side}ForeArm"), pose.at(f"{side}Hand")
            a, b = np.linalg.norm(e0 - s), np.linalg.norm(w0 - e0)
            # Elbows down at the sides, a little out and back.
            out_dir = left if side == "Left" else -left
            elbow = two_bones(s, g, a, b + GRIP_PAST_WRIST, -up + out_dir * 0.25 - front * 0.2)
            pose.aim(f"{side}Arm", f"{side}ForeArm", elbow)
            wrist = elbow + (g - elbow) / np.linalg.norm(g - elbow) * b
            pose.aim(f"{side}ForeArm", f"{side}Hand", wrist)
        for name in changed:
            q = quat(pose.r[pose.i(name)])
            if out[name] and np.dot(q, out[name][-1]) < 0:
                q = -q                                  # the same turn as the last key's side
            out[name].append(q)
    channels, samplers = [], []
    for (node, path), (inp, outp, _) in tracks.items():
        name = doc["nodes"][node].get("name", "")
        samplers.append((inp, np.array(out[name], np.float32) if name in out and path == "rotation" else outp))
        channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
    return channels, samplers, times


def write(path):
    """The rig (`rig/human.glb`) with the kit's own clips added, written to `path`."""
    doc, data = read_glb(RIG)
    out = Bin()
    out.data, out.views, out.accs = bytearray(data), doc["bufferViews"], doc["accessors"]
    channels, samplers, times = read_clip(doc, data)
    made = []
    for inp, outp in samplers:
        if isinstance(outp, np.ndarray):
            outp = out.add(outp, "VEC4", 5126)
        made.append({"input": inp, "output": outp, "interpolation": "LINEAR"})
    doc["animations"].append({"name": "Read", "channels": channels, "samplers": made})
    doc["buffers"] = [{"byteLength": len(out.data)}]
    write_glb(path, doc, out.data)
