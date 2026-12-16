"""Rig templates for unrigged 3D models (animals and creatures; Meshy rigs only people): one
`.glb` per body plan with a skeleton, a plain stand-in mesh bound to it and the clips Walk, Idle,
Attack, Hurt and Die (the fall a defeated creature plays once and lies in: four legs, a bird and a
dragon roll onto their side, a flyer drops onto its belly, a blob runs out into a puddle, a
floating body topples over). The editor fits a template's skeleton to a model (*Database > 3D models > Rig
template*, `Model::fit_rig`), so the stand-in only gives the proportions the fit stretches from.

usage: blender -b -P templates.py -- OUT_DIR [NAME...]

Blender's axes: the creature faces -Y (the glTF front, +Z, after export), +Z is up. Bones point
from their joint to the next; joint names avoid the words the engine reads as a person's bones
(hand, arm with left/right...). Clips are keyed every two frames at 24 fps from functions of the
clip's progress t (0..1): {bone: (rotation degrees XYZ, location, scale)}."""
import math
import os
import sys

import bpy
from mathutils import Vector

FPS = 24


def wave(t, k=1.0, phase=0.0):
    return math.sin(2 * math.pi * (k * t + phase))


def curve(t, keys):
    """Piecewise linear through (t, value) keys."""
    for (t0, v0), (t1, v1) in zip(keys, keys[1:]):
        if t0 <= t <= t1:
            return v0 + (v1 - v0) * (t - t0) / max(t1 - t0, 1e-6)
    return keys[-1][1]


def build(name, bones, parts, clips, color, out_dir):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = FPS
    data = bpy.data.armatures.new(name)
    arm = bpy.data.objects.new("Armature", data)
    scene.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    for bone, head, tail, parent in bones:
        eb = data.edit_bones.new(bone)
        eb.head, eb.tail = head, tail
        eb.roll = 0.0
        if parent:
            eb.parent = data.edit_bones[parent]
            eb.use_connect = (Vector(data.edit_bones[parent].tail) - Vector(head)).length < 1e-4
    bpy.ops.object.mode_set(mode="OBJECT")
    REST.clear()
    REST.update({b.name: b.matrix_local.to_3x3() for b in data.bones})

    mat = bpy.data.materials.new(name + "_skin")
    mat.use_nodes = True
    mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = color
    objs = []
    for bone, kind, loc, size in parts:
        if kind == "ball":
            bpy.ops.mesh.primitive_uv_sphere_add(segments=12, ring_count=8, radius=1, location=loc)
        else:
            bpy.ops.mesh.primitive_cube_add(size=2, location=loc)
        o = bpy.context.object
        o.scale = size
        bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
        g = o.vertex_groups.new(name=bone)
        g.add([v.index for v in o.data.vertices], 1.0, "REPLACE")
        o.data.materials.append(mat)
        objs.append(o)
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.join()
    body = bpy.context.object
    body.name = name + "_body"
    body.modifiers.new("Armature", "ARMATURE").object = arm
    body.parent = arm

    arm.animation_data_create()
    for pb in arm.pose.bones:
        pb.rotation_mode = "XYZ"
    for clip, seconds, fn in clips:
        LAST.clear()
        act = bpy.data.actions.new(clip)
        act.use_fake_user = True
        arm.animation_data.action = act
        frames = max(2, 2 * round(seconds * FPS / 2))
        for f in list(range(0, frames, 2)) + [frames]:
            pose = fn(f / frames)
            for pb in arm.pose.bones:
                v = tuple(pose.get(pb.name, ()))
                rot, loc, scale = v + ((0, 0, 0), (0, 0, 0), (1, 1, 1))[len(v):]
                pb.rotation_euler = [math.radians(a) for a in rot]
                pb.location = loc
                pb.scale = scale
                for path in ("rotation_euler", "location", "scale"):
                    pb.keyframe_insert(path, frame=f)
    arm.animation_data.action = None
    path = os.path.join(out_dir, f"rig_{name}.glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_animation_mode="ACTIONS", export_yup=True, export_force_sampling=True, export_frame_step=2)
    print("WROTE", path)


# The bones' rest turns in the armature (`build` fills it before the clips are keyed) and the last
# key's turn of each bone a clip turned in the world's axes (`about`: the next key's angles stay
# close to it, so the keys between them don't spin the long way round).
REST = {}
LAST = {}


def about(bone, turns, move=(0, 0, 0)):
    """A pose of a bone without a parent (the hips) given in the world's axes: `turns` ((axis,
    degrees), applied in order) about its joint and a `move` in world units. Blender keys a bone in
    its own axes, which lean with the bone (a bird's hips point up and forward): rolling a body onto
    its side is a turn about the world's front axis."""
    from mathutils import Matrix
    rest = REST[bone]
    m = Matrix.Identity(3)
    for axis, deg in turns:
        m = Matrix.Rotation(math.radians(deg), 3, Vector(axis)) @ m
    local = rest.inverted() @ m @ rest
    e = local.to_euler("XYZ", LAST[bone]) if bone in LAST else local.to_euler("XYZ")
    LAST[bone] = e
    return (tuple(math.degrees(a) for a in e), tuple(rest.inverted() @ Vector(move)))


# The world's axes (Blender's: the creature faces -Y, its left is +X, up is +Z).
FRONT, LEFT, UP = (0, -1, 0), (1, 0, 0), (0, 0, 1)


def P(**bones):
    """A pose: bone=(rot) or bone=(rot, loc) or bone=(rot, loc, scale)."""
    out = {}
    for b, v in bones.items():
        rot = v[0]
        loc = v[1] if len(v) > 1 else (0, 0, 0)
        scale = v[2] if len(v) > 2 else (1, 1, 1)
        out[b] = (rot, loc, scale)
    return out


# ------------------------------------------------------------------ four legs (wolf, dog, boar, deer)

def quadruped(out_dir):
    bones = [("Hips", (0, 0.32, 0.62), (0, 0.05, 0.64), None), ("Spine", (0, 0.05, 0.64), (0, -0.25, 0.66), "Hips"),
             ("Neck", (0, -0.25, 0.66), (0, -0.42, 0.80), "Spine"), ("Head", (0, -0.42, 0.80), (0, -0.66, 0.76), "Neck"),
             ("Tail", (0, 0.32, 0.62), (0, 0.52, 0.62), "Hips"), ("TailTip", (0, 0.52, 0.62), (0, 0.72, 0.54), "Tail")]
    parts = [("Hips", "ball", (0, 0.18, 0.62), (0.15, 0.22, 0.15)), ("Spine", "ball", (0, -0.12, 0.64), (0.17, 0.22, 0.17)),
             ("Neck", "ball", (0, -0.34, 0.73), (0.08, 0.1, 0.1)), ("Head", "box", (0, -0.53, 0.79), (0.08, 0.14, 0.08)),
             ("Tail", "box", (0, 0.44, 0.62), (0.04, 0.1, 0.04)), ("TailTip", "box", (0, 0.63, 0.58), (0.03, 0.1, 0.03))]
    for side, x in (("L", 0.12), ("R", -0.12)):
        for end, y, parent in (("Front", -0.22, "Spine"), ("Back", 0.3, "Hips")):
            bones += [(f"{end}Leg_{side}", (x, y, 0.58), (x, y + 0.02, 0.32), parent), (f"{end}Shin_{side}", (x, y + 0.02, 0.32), (x, y, 0.06), f"{end}Leg_{side}"),
                      (f"{end}Paw_{side}", (x, y, 0.06), (x, y - 0.06, 0.02), f"{end}Shin_{side}")]
            parts += [(f"{end}Leg_{side}", "box", (x, y + 0.01, 0.45), (0.04, 0.04, 0.14)), (f"{end}Shin_{side}", "box", (x, y + 0.01, 0.19), (0.032, 0.032, 0.13)),
                      (f"{end}Paw_{side}", "box", (x, y - 0.03, 0.03), (0.04, 0.05, 0.03))]

    def legs(t, swing, bend):
        # Diagonal pairs move together (a trot); a shin bends while its leg comes forward.
        out = {}
        for leg, s in (("FrontLeg_L", 1), ("BackLeg_R", 1), ("FrontLeg_R", -1), ("BackLeg_L", -1)):
            out[leg] = ((swing * s * wave(t), 0, 0),)
            out[leg.replace("Leg", "Shin")] = ((bend * max(0.0, s * wave(t, 1, 0.25)), 0, 0),)
        return out

    def walk(t):
        p = legs(t, 28, 35)
        p.update(P(Hips=((0, 0, 0), (0, 0, 0.015 * wave(t, 2))), Neck=((4 * wave(t, 2), 0, 0),), Tail=((0, 0, 14 * wave(t)),), TailTip=((0, 0, 10 * wave(t, 1, 0.15)),)))
        return p

    def idle(t):
        return P(Spine=((1.5 * wave(t), 0, 0),), Neck=((3 * wave(t), 0, 0),), Head=((0, 0, 14 * wave(t)),), Tail=((0, 0, 8 * wave(t)),), TailTip=((0, 0, 8 * wave(t, 1, 0.2)),))

    def attack(t):
        a = curve(t, [(0, 0), (0.35, -1), (0.55, 1), (0.75, 1), (1, 0)])
        # (The hips bone's own Z points down on this template, as in `die`: the crouch is +Z. Written as -Z until 0.42 it lifted the
        # hips by 0.04 instead of crouching them by 0.03.)
        p = P(Hips=((0, 0, 0), (0, 0.12 * a, 0.03 * abs(a))), Neck=((-18 * a, 0, 0),), Head=((-10 * max(a, 0), 0, 0),),
              FrontLeg_L=((-20 * max(a, 0), 0, 0),), FrontLeg_R=((-20 * max(a, 0), 0, 0),), Tail=((12 * a, 0, 0),))
        return p

    def hurt(t):
        a = curve(t, [(0, 0), (0.2, 1), (1, 0)])
        return P(Hips=((0, 0, 0), (0, -0.07 * a, 0)), Spine=((-6 * a, 0, 0),), Neck=((20 * a, 0, 0),), Head=((0, 0, 12 * a),), Tail=((-20 * a, 0, 0),))

    def die(t):
        # The legs give, it rolls onto its side and lies still (the game holds the last frame):
        # head and tail limp, the legs drawn in a little. The roll is about the hips' bone (it runs
        # forward), the drop brings a body of a rat's or a wolf's build down onto the ground. (This
        # hips bone's own Z points down, unlike the other templates': its drop is +Z. Written as -Z
        # until 0.42 it lifted the body 0.38 above its standing height, a corpse floating.)
        give = curve(t, [(0, 0), (0.3, 1), (1, 1)])
        roll = curve(t, [(0, 0), (0.2, 0.08), (0.62, 1.0), (0.72, 0.93), (0.82, 1.0), (1, 1)])
        p = P(Hips=((0, 86 * roll, 0), (0, 0, 0.1 * give + 0.28 * roll)), Spine=((4 * roll, 0, 0),), Neck=((16 * roll, 0, 6 * roll),), Head=((12 * roll, 0, 0),),
              Tail=((10 * roll, 0, 12 * roll),), TailTip=((8 * roll, 0, 10 * roll),))
        for side in ("L", "R"):
            p[f"FrontLeg_{side}"] = ((-14 * give, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"FrontShin_{side}"] = ((30 * give, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"BackLeg_{side}"] = ((16 * give, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"BackShin_{side}"] = ((-24 * give, 0, 0), (0, 0, 0), (1, 1, 1))
        return p

    build("quadruped", bones, parts, [("Walk", 0.8, walk), ("Idle", 2.0, idle), ("Attack", 0.8, attack), ("Hurt", 0.5, hurt), ("Die", 1.2, die)], (0.55, 0.5, 0.45, 1), out_dir)


# ------------------------------------------------------------------ dragon (four legs, a long neck and tail, wings)

# The dragon's joints where the kit's dragon sculpt has them (voxels: x to its left, y up, z
# forward, 64 voxels = 1 unit), so the clips' turns fit its bones' directions.
def _dv(x, y, z):
    return (x / 64, -z / 64, y / 64)


DRAGON_JOINTS = dict(
    Hips=(0, 20, -14), Spine=(0, 22, -2), Neck=(0, 27, 10), Neck2=(0, 40, 16), Head=(0, 49, 19), HeadEnd=(0, 50, 32),
    Tail=(0, 19, -20), Tail2=(0, 14, -36), TailTip=(0, 9, -50), TailEnd=(0, 8, -64),
    FrontLeg=(8, 22, 8), FrontShin=(9, 12, 6), FrontPaw=(9, 3, 10), FrontToe=(9, 1, 14),
    BackLeg=(8, 18, -14), BackShin=(9, 10, -8), BackPaw=(9, 4, -16), BackToe=(9, 1, -11),
    Wing=(7, 30, 6), WingTip=(20, 44, -2), WingEnd=(36, 40, -14),
)


def dragon(out_dir):
    J = {k: _dv(*v) for k, v in DRAGON_JOINTS.items()}
    chain = [("Hips", "Spine", None), ("Spine", "Neck", "Hips"), ("Neck", "Neck2", "Spine"), ("Neck2", "Head", "Neck"), ("Head", "HeadEnd", "Neck2"),
             ("Tail", "Tail2", "Hips"), ("Tail2", "TailTip", "Tail"), ("TailTip", "TailEnd", "Tail2")]
    bones = [(b, J[b], J[e], p) for b, e, p in chain]
    parts = [("Hips", "ball", J["Hips"], (0.14, 0.2, 0.14)), ("Spine", "ball", J["Spine"], (0.15, 0.18, 0.15)), ("Neck", "ball", J["Neck"], (0.08, 0.1, 0.1)),
             ("Neck2", "ball", J["Neck2"], (0.07, 0.08, 0.08)), ("Head", "box", J["Head"], (0.07, 0.12, 0.07)), ("Tail", "box", J["Tail"], (0.06, 0.12, 0.06)),
             ("Tail2", "box", J["Tail2"], (0.04, 0.12, 0.04)), ("TailTip", "box", J["TailTip"], (0.03, 0.12, 0.03))]
    for side, sx in (("L", 1), ("R", -1)):
        def m(name):
            x, y, z = DRAGON_JOINTS[name]
            return _dv(sx * x, y, z)
        for end, parent in (("Front", "Spine"), ("Back", "Hips")):
            bones += [(f"{end}Leg_{side}", m(f"{end}Leg"), m(f"{end}Shin"), parent), (f"{end}Shin_{side}", m(f"{end}Shin"), m(f"{end}Paw"), f"{end}Leg_{side}"),
                      (f"{end}Paw_{side}", m(f"{end}Paw"), m(f"{end}Toe"), f"{end}Shin_{side}")]
            parts += [(f"{end}Leg_{side}", "box", m(f"{end}Leg"), (0.05, 0.05, 0.08)), (f"{end}Shin_{side}", "box", m(f"{end}Shin"), (0.035, 0.035, 0.07)),
                      (f"{end}Paw_{side}", "box", m(f"{end}Paw"), (0.04, 0.05, 0.03))]
        bones += [(f"Wing_{side}", m("Wing"), m("WingTip"), "Spine"), (f"WingTip_{side}", m("WingTip"), m("WingEnd"), f"Wing_{side}")]
        parts += [(f"Wing_{side}", "box", m("WingTip"), (0.1, 0.06, 0.1)), (f"WingTip_{side}", "box", m("WingEnd"), (0.12, 0.08, 0.08))]

    def wings(t, k, amp, lift=0.0):
        """Both wings beating `k` times in the clip, `amp` degrees, raised by `lift`."""
        s = wave(t, k)
        tip = 0.7 * amp * wave(t, k, -0.12)
        return {"Wing_L": ((lift + amp * s, 0, 0),), "Wing_R": ((lift + amp * s, 0, 0),), "WingTip_L": ((tip, 0, 0),), "WingTip_R": ((tip, 0, 0),)}

    def legs(t, swing, bend):
        out = {}
        for leg, s in (("FrontLeg_L", 1), ("BackLeg_R", 1), ("FrontLeg_R", -1), ("BackLeg_L", -1)):
            out[leg] = ((swing * s * wave(t), 0, 0),)
            out[leg.replace("Leg", "Shin")] = ((bend * max(0.0, s * wave(t, 1, 0.25)), 0, 0),)
        return out

    def walk(t):
        p = legs(t, 22, 30)
        p.update(P(**wings(t, 1, 6)))
        p.update(P(Hips=((0, 0, 0), (0, 0, 0.012 * wave(t, 2))), Neck=((3 * wave(t, 2), 0, 0),), Neck2=((-3 * wave(t, 2), 0, 0),), Head=((0, 0, 4 * wave(t)),),
                   Tail=((0, 0, 10 * wave(t)),), Tail2=((0, 0, 10 * wave(t, 1, 0.12)),), TailTip=((0, 0, 12 * wave(t, 1, 0.25)),)))
        return p

    def idle(t):
        p = P(**wings(t, 1, 12, 4))
        p.update(P(Spine=((1.5 * wave(t, 2), 0, 0),), Neck=((3 * wave(t), 0, 0),), Neck2=((-2 * wave(t), 0, 0),), Head=((0, 0, 16 * wave(t)),),
                   Tail=((0, 0, 8 * wave(t)),), Tail2=((0, 0, 9 * wave(t, 1, 0.15)),), TailTip=((0, 0, 12 * wave(t, 1, 0.3)),)))
        return p

    def attack(t):
        # Rears back, the wings flare, then the neck lunges and the jaws strike.
        a = curve(t, [(0, 0), (0.35, -1), (0.55, 1), (0.75, 1), (1, 0)])
        o, back = max(a, 0), max(-a, 0)
        p = P(**wings(t, 0, 0, 35 * back + 15 * o))
        p.update(P(Hips=((-10 * back, 0, 0), (0, 0.06 * a, 0)), Spine=((-8 * back + 4 * o, 0, 0),), Neck=((22 * back - 25 * o, 0, 0),), Neck2=((10 * back - 15 * o, 0, 0),),
                   Head=((-15 * o, 0, 0),), FrontLeg_L=((-25 * back, 0, 0),), FrontLeg_R=((-25 * back, 0, 0),), Tail=((10 * a, 0, 0),), TailTip=((0, 0, 20 * o),)))
        return p

    def hurt(t):
        a = curve(t, [(0, 0), (0.2, 1), (1, 0)])
        p = P(**wings(t, 0, 0, -20 * a))
        p.update(P(Hips=((0, 0, 0), (0, -0.05 * a, 0)), Spine=((-6 * a, 0, 0),), Neck=((18 * a, 0, 0),), Neck2=((10 * a, 0, 0),), Head=((0, 0, 14 * a),), Tail=((-15 * a, 0, 0),)))
        return p

    def die(t):
        # A last flare of the wings, the legs give, it rolls onto its side and lies still: the neck
        # and tail laid down along the ground, the wings slack.
        flare = curve(t, [(0, 0), (0.2, 1), (0.45, 0), (1, 0)])
        give = curve(t, [(0, 0), (0.35, 1), (1, 1)])
        roll = curve(t, [(0, 0), (0.25, 0.08), (0.66, 1.0), (0.74, 0.93), (0.84, 1.0), (1, 1)])
        p = P(**wings(t, 0, 0, 30 * flare - 25 * roll))
        # (It rolls onto its right side: that wing folds up along the body to lie under it, and the hips
        # stay as high as the legs it lies on. Until 0.42 the wing was lowered with the other and the
        # hips dropped 0.18: the wing's tip reached 0.53 under the ground.)
        p["Wing_R"] = ((30 * flare + 90 * roll, 0, 0), (0, 0, 0), (1, 1, 1))
        p.update(P(Hips=about("Hips", [(FRONT, 82 * roll)], (0, 0, -0.06 * give - 0.02 * roll)), Spine=((4 * roll, 0, 0),), Neck=((-20 * flare + 25 * roll, 0, 12 * roll),),
                   Neck2=((20 * roll, 0, 10 * roll),), Head=((15 * roll, 0, 0),), Tail=((8 * roll, 0, 10 * roll),), Tail2=((6 * roll, 0, 10 * roll),), TailTip=((4 * roll, 0, 12 * roll),)))
        for side in ("L", "R"):
            p[f"FrontLeg_{side}"] = ((-14 * give, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"FrontShin_{side}"] = ((30 * give, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"BackLeg_{side}"] = ((16 * give, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"BackShin_{side}"] = ((-24 * give, 0, 0), (0, 0, 0), (1, 1, 1))
        return p

    build("dragon", bones, parts, [("Walk", 1.0, walk), ("Idle", 2.4, idle), ("Attack", 1.0, attack), ("Hurt", 0.5, hurt), ("Die", 1.4, die)], (0.6, 0.25, 0.2, 1), out_dir)


# ------------------------------------------------------------------ bird (chicken, crow, owl standing)

def bird(out_dir):
    bones = [("Hips", (0, 0.06, 0.42), (0, -0.04, 0.58), None), ("Chest", (0, -0.04, 0.58), (0, -0.1, 0.74), "Hips"),
             ("Neck", (0, -0.1, 0.74), (0, -0.14, 0.86), "Chest"), ("Head", (0, -0.14, 0.86), (0, -0.34, 0.88), "Neck"),
             ("Tail", (0, 0.06, 0.42), (0, 0.34, 0.36), "Hips")]
    parts = [("Hips", "ball", (0, 0.04, 0.48), (0.14, 0.18, 0.13)), ("Chest", "ball", (0, -0.06, 0.64), (0.13, 0.13, 0.13)),
             ("Neck", "ball", (0, -0.12, 0.8), (0.06, 0.06, 0.07)), ("Head", "ball", (0, -0.2, 0.89), (0.07, 0.09, 0.07)),
             ("Tail", "box", (0, 0.24, 0.38), (0.08, 0.1, 0.02))]
    for side, x in (("L", 1), ("R", -1)):
        bones += [(f"Wing_{side}", (0.12 * x, -0.04, 0.66), (0.15 * x, 0.18, 0.52), "Chest"), (f"WingTip_{side}", (0.15 * x, 0.18, 0.52), (0.15 * x, 0.38, 0.42), f"Wing_{side}"),
                  (f"Thigh_{side}", (0.06 * x, 0.02, 0.4), (0.06 * x, 0.0, 0.2), "Hips"), (f"Shank_{side}", (0.06 * x, 0.0, 0.2), (0.06 * x, 0.0, 0.03), f"Thigh_{side}"),
                  (f"Toe_{side}", (0.06 * x, 0.0, 0.03), (0.06 * x, -0.1, 0.0), f"Shank_{side}")]
        parts += [(f"Wing_{side}", "box", (0.14 * x, 0.07, 0.6), (0.02, 0.12, 0.08)), (f"WingTip_{side}", "box", (0.15 * x, 0.28, 0.47), (0.015, 0.1, 0.05)),
                  (f"Thigh_{side}", "box", (0.06 * x, 0.01, 0.3), (0.03, 0.03, 0.1)), (f"Shank_{side}", "box", (0.06 * x, 0.0, 0.11), (0.012, 0.012, 0.09)),
                  (f"Toe_{side}", "box", (0.06 * x, -0.05, 0.015), (0.03, 0.05, 0.012))]

    def walk(t):
        s = wave(t)
        return P(Thigh_L=((30 * s, 0, 0),), Thigh_R=((-30 * s, 0, 0),), Shank_L=((-20 * max(s, 0), 0, 0),), Shank_R=((-20 * max(-s, 0), 0, 0),),
                 Hips=((0, 6 * s, 0), (0, 0, 0.012 * wave(t, 2))), Neck=((8 * wave(t, 2), 0, 0),), Tail=((0, 0, 6 * s),))

    def idle(t):
        return P(Neck=((4 * wave(t), 0, 0),), Head=((0, 0, 25 * wave(t, 1)),), Tail=((5 * wave(t, 2), 0, 0),), Wing_L=((0, 0, 3 * wave(t)),), Wing_R=((0, 0, -3 * wave(t)),))

    def attack(t):
        a = curve(t, [(0, 0), (0.3, -1), (0.5, 1), (0.7, 1), (1, 0)])
        o = max(a, 0)
        return P(Chest=((-25 * a, 0, 0),), Neck=((-25 * o, 0, 0),), Head=((-15 * o, 0, 0),), Wing_L=((0, 0, 35 * o),), Wing_R=((0, 0, -35 * o),), Tail=((15 * a, 0, 0),))

    def hurt(t):
        a = curve(t, [(0, 0), (0.2, 1), (1, 0)])
        return P(Hips=((0, 0, 0), (0, -0.05 * a, 0.03 * a)), Chest=((15 * a, 0, 0),), Neck=((15 * a, 0, 0),), Wing_L=((0, 0, 40 * a),), Wing_R=((0, 0, -40 * a),))

    def die(t):
        # The legs fold, it flops onto its side and lies still (the game holds the last frame): a
        # wing thrown up as it falls, then spread on the ground; the neck limp, the head down.
        give = curve(t, [(0, 0), (0.3, 1), (1, 1)])
        roll = curve(t, [(0, 0), (0.25, 0.1), (0.62, 1.0), (0.7, 0.92), (0.8, 1.0), (1, 1)])
        flap = curve(t, [(0, 0), (0.35, 1), (0.6, 0.2), (1, 0.3)])
        p = P(Hips=about("Hips", [(FRONT, 84 * roll)], (0, 0, -0.08 * give - 0.2 * roll)), Chest=((10 * give, 0, 0),), Neck=((30 * roll, 0, 25 * roll),), Head=((20 * roll, 0, 0),),
              Tail=((0, 0, 10 * roll),), Wing_L=((0, 0, 50 * flap),), Wing_R=((0, 0, -30 * flap),), WingTip_L=((0, 0, 20 * flap),))
        for side in ("L", "R"):
            p[f"Thigh_{side}"] = ((-55 * give, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"Shank_{side}"] = ((70 * give, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"Toe_{side}"] = ((40 * give, 0, 0), (0, 0, 0), (1, 1, 1))
        return p

    build("bird", bones, parts, [("Walk", 0.6, walk), ("Idle", 2.0, idle), ("Attack", 0.7, attack), ("Hurt", 0.5, hurt), ("Die", 1.0, die)], (0.6, 0.55, 0.45, 1), out_dir)


# ------------------------------------------------------------------ flyer (bat, bird in flight, wyvern)

def flyer(out_dir):
    bones = [("Hips", (0, 0.04, 0.45), (0, 0.0, 0.62), None), ("Chest", (0, 0.0, 0.62), (0, -0.02, 0.76), "Hips"),
             ("Head", (0, -0.02, 0.76), (0, -0.08, 0.92), "Chest")]
    parts = [("Hips", "ball", (0, 0.03, 0.54), (0.08, 0.07, 0.1)), ("Chest", "ball", (0, 0.0, 0.69), (0.09, 0.08, 0.08)), ("Head", "ball", (0, -0.04, 0.84), (0.07, 0.07, 0.07))]
    for side, x in (("L", 1), ("R", -1)):
        bones += [(f"Wing_{side}", (0.07 * x, 0.0, 0.7), (0.4 * x, 0.02, 0.76), "Chest"), (f"WingTip_{side}", (0.4 * x, 0.02, 0.76), (0.72 * x, 0.04, 0.6), f"Wing_{side}"),
                  (f"Foot_{side}", (0.04 * x, 0.04, 0.47), (0.05 * x, 0.06, 0.3), "Hips")]
        parts += [(f"Wing_{side}", "box", (0.24 * x, 0.02, 0.66), (0.17, 0.008, 0.12)), (f"WingTip_{side}", "box", (0.56 * x, 0.03, 0.6), (0.16, 0.008, 0.1)),
                  (f"Foot_{side}", "box", (0.045 * x, 0.05, 0.38), (0.012, 0.012, 0.08))]

    def flap(t, k, amp):
        s = wave(t, k)
        # About each wing's local X (mirrored on the two sides: the same sign flaps both).
        tip = 0.6 * amp * wave(t, k, -0.1)
        return {"Wing_L": ((amp * s, 0, 0),), "Wing_R": ((amp * s, 0, 0),), "WingTip_L": ((tip, 0, 0),), "WingTip_R": ((tip, 0, 0),)}

    def walk(t):
        p = P(**flap(t, 2, 40))
        p.update(P(Hips=((10, 0, 0), (0, 0, 0.04 * wave(t, 2, 0.25)))))
        return p

    def idle(t):
        p = P(**flap(t, 2, 30))
        p.update(P(Hips=((0, 0, 0), (0, 0, 0.05 * wave(t, 2, 0.25))), Head=((0, 0, 10 * wave(t)),)))
        return p

    def attack(t):
        a = curve(t, [(0, 0), (0.3, -1), (0.55, 1), (0.75, 1), (1, 0)])
        p = P(**flap(t, 2, 20))
        p.update(P(Hips=((35 * max(a, 0) - 15 * max(-a, 0), 0, 0), (0, 0.15 * a, -0.05 * max(a, 0))), Head=((-15 * max(a, 0), 0, 0),),
                   Foot_L=((-50 * max(a, 0), 0, 0),), Foot_R=((-50 * max(a, 0), 0, 0),)))
        return p

    def hurt(t):
        a = curve(t, [(0, 0), (0.2, 1), (1, 0)])
        return P(Hips=((-20 * a, 0, 0), (0, -0.08 * a, 0.03 * a)), Wing_L=((-50 * a, 0, 0),), Wing_R=((-50 * a, 0, 0),))

    def die(t):
        # The wings stop and fold, it drops out of the air and lies on its belly on the ground, the
        # wings spread flat beside it (seen from above), the head turned aside.
        beat = curve(t, [(0, 0), (0.15, 1), (0.3, 0), (1, 0)])
        drop = curve(t, [(0, 0), (0.2, 0.05), (0.6, 1.0), (0.68, 0.93), (0.78, 1.0), (1, 1)])
        fold = curve(t, [(0, 0), (0.25, 1), (0.55, 1), (0.75, 0), (1, 0)])
        # (The drop brings the hips down to the ground it lies on: 0.38 until 0.42, its head 0.04 under the ground.)
        p = P(Hips=about("Hips", [(LEFT, 85 * drop), (UP, 15 * drop)], (0, 0, -0.34 * drop)), Head=((0, 0, 35 * drop),), Foot_L=((50 * drop, 0, 0),), Foot_R=((50 * drop, 0, 0),))
        for side in ("L", "R"):
            p[f"Wing_{side}"] = ((40 * beat - 45 * fold + 10 * drop, 0, 0), (0, 0, 0), (1, 1, 1))
            p[f"WingTip_{side}"] = ((-50 * fold + 15 * drop, 0, 0), (0, 0, 0), (1, 1, 1))
        return p

    build("flyer", bones, parts, [("Walk", 0.5, walk), ("Idle", 1.0, idle), ("Attack", 0.8, attack), ("Hurt", 0.5, hurt), ("Die", 1.0, die)], (0.35, 0.3, 0.32, 1), out_dir)


# ------------------------------------------------------------------ blob (slime, jelly, mushroom thing)

def blob(out_dir):
    bones = [("Hips", (0, 0, 0.0), (0, 0, 0.22), None), ("Body", (0, 0, 0.22), (0, 0, 0.46), "Hips"), ("Top", (0, 0, 0.46), (0, 0, 0.66), "Body")]
    parts = [("Hips", "ball", (0, 0, 0.14), (0.4, 0.4, 0.14)), ("Body", "ball", (0, 0, 0.32), (0.34, 0.34, 0.16)), ("Top", "ball", (0, 0, 0.5), (0.22, 0.22, 0.16))]

    def squash(s):
        return (1 + 0.5 * s, 1 - s, 1 + 0.5 * s)

    def walk(t):
        h = max(0.0, wave(t, 1, 0.0))
        sq = curve(t, [(0, 0.15), (0.12, -0.12), (0.4, -0.05), (0.5, 0.0), (0.88, 0.0), (1, 0.15)])
        return P(Hips=((0, 0, 0), (0, 0.12 * h, 0), squash(sq)), Top=((6 * wave(t), 0, 0),))

    def idle(t):
        return P(Hips=((0, 0, 0), (0, 0, 0), squash(0.05 * wave(t))), Top=((0, 0, 0), (0, 0, 0), squash(-0.06 * wave(t, 1, 0.1))))

    def attack(t):
        a = curve(t, [(0, 0), (0.35, -1), (0.55, 1), (0.75, 0.6), (1, 0)])
        return P(Hips=((0, 0, 0), (0, 0.1 * max(a, 0), -0.12 * a), squash(0.25 * max(-a, 0) - 0.15 * max(a, 0))), Body=((-20 * max(a, 0), 0, 0),))

    def hurt(t):
        a = curve(t, [(0, 0), (0.15, 1), (1, 0)])
        return P(Hips=((0, 0, 0), (0, 0, 0.06 * a), squash(0.3 * a)), Top=((15 * a, 0, 0),))

    def die(t):
        # A last shudder, then it slumps and runs out into a flat puddle that stays.
        shake = curve(t, [(0, 0), (0.1, 1), (0.25, -0.6), (0.35, 0.3), (0.45, 0), (1, 0)])
        melt = curve(t, [(0, 0), (0.3, 0.1), (0.75, 1.0), (0.82, 0.94), (0.9, 1.0), (1, 1)])
        return P(Hips=((0, 0, 0), (0, 0, 0), squash(0.2 * shake + 0.72 * melt)), Body=((0, 0, 8 * shake), (0, 0, 0), squash(0.3 * melt)), Top=((-12 * melt, 0, 0), (0, 0, 0), squash(0.4 * melt)))

    build("blob", bones, parts, [("Walk", 0.8, walk), ("Idle", 1.6, idle), ("Attack", 0.8, attack), ("Hurt", 0.5, hurt), ("Die", 1.0, die)], (0.4, 0.7, 0.4, 1), out_dir)


# ------------------------------------------------------------------ floating (ghost, wisp, floating eye)

def floating(out_dir):
    bones = [("Hips", (0, 0, 0.3), (0, 0, 0.6), None), ("Chest", (0, 0, 0.6), (0, 0, 0.8), "Hips"), ("Head", (0, 0, 0.8), (0, 0, 1.0), "Chest"),
             ("Trail", (0, 0, 0.3), (0, 0.04, 0.14), "Hips"), ("TrailTip", (0, 0.04, 0.14), (0, 0.1, 0.0), "Trail")]
    parts = [("Hips", "ball", (0, 0, 0.45), (0.2, 0.18, 0.17)), ("Chest", "ball", (0, 0, 0.7), (0.19, 0.17, 0.12)), ("Head", "ball", (0, 0, 0.88), (0.15, 0.15, 0.14)),
             ("Trail", "ball", (0, 0.02, 0.22), (0.13, 0.12, 0.1)), ("TrailTip", "ball", (0, 0.06, 0.07), (0.06, 0.06, 0.08))]
    for side, x in (("L", 1), ("R", -1)):
        bones += [(f"Limb_{side}", (0.17 * x, 0, 0.74), (0.32 * x, -0.04, 0.56), "Chest")]
        parts += [(f"Limb_{side}", "box", (0.25 * x, -0.02, 0.65), (0.05, 0.04, 0.1))]

    def drift(t, k=1):
        return {"Hips": ((0, 0, 0), (0, 0, 0.04 * wave(t, k))), "Trail": ((10 * wave(t, k, 0.2), 0, 8 * wave(t, k)),), "TrailTip": ((14 * wave(t, k, 0.4), 0, 10 * wave(t, k, 0.2)),)}

    def walk(t):
        p = P(**drift(t, 2))
        p["Hips"] = ((12, 0, 0), p["Hips"][1], (1, 1, 1))
        p.update(P(Limb_L=((10 * wave(t, 2), 0, 0),), Limb_R=((-10 * wave(t, 2), 0, 0),)))
        return p

    def idle(t):
        p = P(**drift(t, 1))
        p.update(P(Head=((0, 0, 10 * wave(t)),), Limb_L=((0, 0, 6 * wave(t)),), Limb_R=((0, 0, -6 * wave(t)),)))
        return p

    def attack(t):
        a = curve(t, [(0, 0), (0.3, -1), (0.55, 1), (0.75, 1), (1, 0)])
        o = max(a, 0)
        return P(Hips=((20 * a, 0, 0), (0, 0.12 * a, 0)), Limb_L=((-70 * o, 0, -20 * o),), Limb_R=((-70 * o, 0, 20 * o),), Head=((-10 * o, 0, 0),))

    def hurt(t):
        a = curve(t, [(0, 0), (0.2, 1), (1, 0)])
        return P(Hips=((-20 * a, 0, 0), (0, -0.08 * a, 0.03 * a)), Head=((15 * a, 0, 0),), Limb_L=((0, 0, 40 * a),), Limb_R=((0, 0, -40 * a),))

    def die(t):
        # It shudders, sinks and topples onto its side (a tree falls, a fish lies on the bank), the
        # limbs and the trail gone slack.
        shake = curve(t, [(0, 0), (0.1, 1), (0.2, -1), (0.3, 0.5), (0.4, 0), (1, 0)])
        fall = curve(t, [(0, 0), (0.3, 0.1), (0.68, 1.0), (0.76, 0.94), (0.85, 1.0), (1, 1)])
        # (The limbs fall in against the body and the hips sink to its half thickness. Until 0.42 they swung out, the
        # hips sank 0.12: the arm it lay on reached 0.14 under the ground.)
        p = P(Hips=about("Hips", [(FRONT, 8 * shake + 84 * fall)], (0, 0, -0.06 * fall)), Head=((0, 0, 20 * fall),),
              Limb_L=((0, 0, 30 * fall),), Limb_R=((0, 0, -30 * fall),), Trail=((-20 * fall, 0, 0),), TrailTip=((-25 * fall, 0, 0),))
        return p

    build("floating", bones, parts, [("Walk", 1.0, walk), ("Idle", 2.0, idle), ("Attack", 0.8, attack), ("Hurt", 0.5, hurt), ("Die", 1.2, die)], (0.75, 0.78, 0.85, 1), out_dir)


TEMPLATES = {"quadruped": quadruped, "dragon": dragon, "bird": bird, "flyer": flyer, "blob": blob, "floating": floating}

if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        print(__doc__)
        sys.exit(1)
    out = args[0]
    os.makedirs(out, exist_ok=True)
    for name in args[1:] or list(TEMPLATES):
        TEMPLATES[name](out)
