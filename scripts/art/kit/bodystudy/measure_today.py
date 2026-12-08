import sys, os, numpy as np
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import glbmesh, kit, figure as F
LIB = os.path.normpath(os.path.dirname(os.path.abspath(__file__)) + "/../../../../assets/starter_library/models")
heads = dict(medium=("hero", "heroine"), dwarf=("dwarf", "dwarf_f"), small=("halfling", "halfling_f"), large=("orc", "orc_f"))
def apex(o, rig, female):
    P = o["P"]
    sp = rig.p("Spine")[1]; hips = rig.p("Hips")[1]; neck = rig.p("neck")[1]
    # torso front: vertices between hips and neck, |x| under the shoulder joints' x * .75
    xa = abs(rig.p("LeftArm")[0]) * .8
    m = (P[:, 1] > hips) & (P[:, 1] < neck) & (np.abs(P[:, 0]) < xa) & (np.abs(P[:, 0]) > .02)
    Q = P[m]
    ys = np.linspace(hips, neck, 60)
    front = []
    for a, b in zip(ys, ys[1:]):
        s = Q[(Q[:, 1] >= a) & (Q[:, 1] < b)]
        front.append((s[:, 2].max() if len(s) else np.nan, (a + b) / 2))
    f = np.array(front)
    # the chest's apex: the front's maximum in the upper half of the torso
    up = f[f[:, 1] > (hips + neck) / 2]
    k = np.nanargmax(up[:, 0])
    return up[k, 1], up[k, 0], f
rows = []
for fam, (hm, hf) in heads.items():
    for kind in ("", "_slim", "_sturdy", "_muscular"):
        for female, hn in ((False, hm), (True, hf)):
            b = kit.build_of(fam + kind, female)
            fig = F.Figure(b)
            rig = fig.rig
            h = glbmesh.load(f"{LIB}/{hn}.glb")
            crown = h["P"][:, 1].max()
            chin = rig.p("Head")[1] - .03
            hh = crown - chin
            path = f"{LIB}/kit_clothes_{fam}{kind}_{'f' if female else 'm'}.glb"
            o = glbmesh.load(path)
            ay, az, _ = apex(o, rig, female)
            crotch = (rig.p("LeftUpLeg")[1]) - .045
            rows.append((fam + kind, "f" if female else "m", crown, hh, crown / hh, (crown - ay) / hh, ay / crown, (chin - ay) / hh, crotch / crown, (rig.p("LeftLeg")[1]) / crown))
print("build sex stature head heads_tall apex_heads_from_crown apex_share chin_to_apex_heads crotch_share knee_share")
for r in rows:
    print("%-16s %s %.3f %.3f %.2f %.2f %.3f %.2f %.3f %.3f" % r)
