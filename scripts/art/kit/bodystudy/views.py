"""Views of posed figures for the study's sheets: which poses, from where, how close."""
import os

import numpy as np

import posekit as pk

OUT = os.environ.get("STUDY_OUT", "/home/shadowrom/Projects/rust2d/target/kit-body-study")
# (pose, moment, label): rest, arms raised, reaching forward, the hammer swing (the clip `Heavy_Hammer_Swing` of `attack_2h` and `craft`:
# the hammer back over the head, then the blow)
POSES = [("rest", 0.0, "rest"), ("raised", 0.0, "arms raised"), ("reach", 0.0, "reaching forward"), ("Heavy_Hammer_Swing", .58, "hammer: over the head"),
         ("Heavy_Hammer_Swing", .8, "hammer: the blow")]


def facing(sk):
    """The yaw (degrees) the body faces in a pose: its hips' forward direction."""
    f = sk.wrot("Hips") @ np.array([0, 0, 1.0])
    return float(np.degrees(np.arctan2(f[0], f[2])))


def cell(fig, pose, t, out, yaw=0.0, pitch=8.0, height=None, size=(300, 420), focus=None, stand=1.76):
    """One cell: the figure in a pose seen from `yaw` degrees round from its front. `focus`: None (the whole figure), "upper" (head to
    hips), "shoulder" (the right shoulder and arm), "hand" (the right hand)."""
    sk = fig.skeleton(pose, t)
    meshes = fig.posed(pose, t)
    hips = sk.at("Hips")
    y0 = facing(sk)
    if focus is None:
        center, h = (hips[0], stand * .5, hips[2]), height or stand * 1.08
    elif focus == "upper":
        c = (sk.at("Spine") + sk.at("Hips")) / 2
        center, h = (c[0], (sk.at("Head")[1] + sk.at("Hips")[1]) / 2 - .02, c[2]), height or stand * .55
    elif focus == "shoulder":
        c = (sk.at("RightArm") * .6 + sk.at("RightForeArm") * .4)
        center, h = tuple(c), height or stand * .3
    elif focus == "all":                # (the whole figure in any pose: lying too; the cell's height fits its longest extent)
        pts = np.array([sk.at(n) for n in ("Head", "Hips", "LeftFoot", "RightFoot", "LeftHand", "RightHand")])
        lo, hi = pts.min(0), pts.max(0)
        c = (lo + hi) / 2
        span = max(hi[1] - lo[1] + .25, (np.hypot(hi[0] - lo[0], hi[2] - lo[2]) + .3) * size[1] / size[0])
        center, h = (c[0], max(c[1], span / 2 - .05), c[2]), height or max(stand * .6, span)
    elif focus == "neck":               # (the neck's join: from the chin to the collarbones)
        c = sk.at("neck") * .85 + sk.at("Head") * .15
        center, h = tuple(c), height or stand * .17
    elif focus == "head":               # (the head with its hair and headwear)
        c = sk.at("Head") + np.array([0, .1 * stand / 1.76, 0])
        center, h = tuple(c), height or stand * .32
    elif focus == "hand":
        c = sk.at("RightHand") * .5 + sk.at("RightHand_End") * .5
        center, h = tuple(c), height or stand * .13
    return dict(out=out, yaw=y0 + yaw, pitch=pitch, center=[float(v) for v in center], height=float(h), size=list(size), meshes=meshes)
