"""meshyhead.py --out DIR [NAME...]: kit heads from reference heads (a PILOT: human and half-orc, men).

A reference head is a dense, untextured bust (Meshy's, 0.7 to 1.4 M triangles). This step turns one into a kit head file: head and neck,
skinned to the kit's Head and neck bones, in the kit's exact colours, at the kit's place and size; and it builds the pieces worn on the head
(hair, beards, headwear) AROUND the new skull, so they sit on it.

Per head the step needs one entry in `MESHY` (below), in the reference's own units (x sideways, y up, z forward, as its file has them):
- `ref`, the bust's file; `build`, the kit build whose skeleton, neck and outfits it is worn with;
- `chin` and `crown`: the heights of the chin's underside and the top of the skull (the crown is found when None): they set the size,
  so the head is as tall as the kit's (`Figure.hn` voxels), and the chin sits where the kit's chin sits;
- `cut`: two points (z, y) of the plane the bust is cut along, under the chin and under the back of the skull: what is below it (the
  bust's neck and shoulders) goes, and the kit's own neck (`Figure.neck_line`) takes its place, joined to the head by a voxel remesh;
- `widen`: the head's width to the reference's (the kit's heads are wider than Meshy's: 1.0 keeps the reference's);
- `jaw` (optional): closes a mouth the reference has open: what lies under the line from the hinge to the mouth's slit turns up about
  the hinge by `angle` degrees, the tusks (`tusks`) with it;
- `tusks`: capsules (x, y, z of the root and the tip, radii; the right one, mirrored) whose faces take the kit's IVORY;
- the face's landmarks, from front pictures of the reference: the eye (centre, half width, the lids over and under the centre, the slant),
  the brow (points from the inner end outwards, a width), the mouth's line (points from the middle outwards) and the lower lip's depth.
  The face is painted on the finished mesh as the kit's heads are (smooth.py `face_split` / `face_paint`, face.py's strokes): its
  colours are the kit's exact EYE, EYE_WHITE, HAIR (brows), MOUTH and LIP, so the skin and hair colour features still find them.

The Blender part is `meshyhead_bl.py` (remesh, smoothing of the join, decimation to `faces`, face painting, weights, baked shade).
Then the head is voxelised (`MeshyFigure`): its cells are the "plain head" the kit grows hair, beards and headwear from (`Figure.cap`) and
smooths them with (smooth.py's head_piece mode), so the same piece code fits the new skull."""
import json
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import figure as F  # noqa: E402
import kit  # noqa: E402
import kitlib  # noqa: E402

REPO = os.path.normpath(f"{HERE}/../../..")


def refs():
    """Where the reference busts are: $MESHY_REFS, else the repository's `target/` (a worktree's main checkout's when its own lacks them)."""
    if os.environ.get("MESHY_REFS"):
        return os.environ["MESHY_REFS"]
    common = subprocess.run(["git", "-C", REPO, "rev-parse", "--path-format=absolute", "--git-common-dir"], capture_output=True, text=True).stdout.strip()
    for d in (f"{REPO}/target", os.path.dirname(common) + "/target" if common else None):
        if d and os.path.exists(f"{d}/meshy-heads"):
            return d
    raise SystemExit("the reference heads were not found: set MESHY_REFS to the folder holding meshy-heads/ and meshy-pilot/")
FACES = int(os.environ.get("MESHY_FACES", 5000))       # triangles of the head and neck before the face is split
REMESH = 0.0011                                          # the remesh's cell (model units): ear rims and tusk points stay

# Every number below is in the squared reference's units (x sideways, y up, z forward), read off pictures of it with a grid
# (`S`, `G`, `B`: the jaw line's points, see `jawline`), except `size` (the head's height, chin to crown, in model units: chosen per race,
# see the report of the 0.40 heads), `lift` and `dz` (model units) and `widen` (a factor).
# (`lift` for the small folk: on the small build the kit's chin sits 11 mm under the top of the clothes' collar; the Meshy heads, with
# real chins, need the neck the others have, about 2 cm of it between the chin and the collar)
MESHY = {
    "hero": dict(ref="meshy-heads/out/human/human_meshy.glb", build="medium", chin=-0.05, size=.26, widen=1.08, forms=True,
                 spots=[dict(c=(.22, .68), r=.11, span=(-.05, .5))],      # (the dent in the temple: the reference's facets meet there)
                 S=(.26, -.05), G=(.12, .03), B=(-.33, .28),
                 eye=dict(c=(0.137, 0.49), a=0.068, top=0.025, low=0.021, slant=0.02, iris=0.023),
                 brow=dict(pts=[(0.070, 0.548), (0.140, 0.566), (0.215, 0.551)], w=0.026),
                 mouth=dict(pts=[(0.0, 0.186), (0.06, 0.188), (0.118, 0.185)], w=0.011, lip=0.020)),
    "orc": dict(ref="meshy-pilot/out/step2/halforc_meshy.glb", build="large", chin=-0.219, size=.27, widen=1.06, neckw=1.15, forms=True,
                S=(.30, -.29), G=(.14, -.13), B=(-.37, .36),
                jaw=dict(hinge=(0.02, 0.24), mouth=(0.66, 0.035), angle=7.0),
                tusks=[dict(a=(0.205, 0.0, 0.50), c=(0.232, 0.11, 0.57), b=(0.212, 0.215, 0.555), r=(0.046,), profile=2.2, cut=1.5),
                       dict(a=(0.118, 0.035, None), c=(0.12, 0.07, None), b=(0.112, 0.108, None), r=(0.017,), profile=1.8, cut=1.6)],
                eye=dict(c=(0.160, 0.372), a=0.080, top=0.025, low=0.024, slant=0.05, iris=0.024),
                brow=dict(pts=[(0.085, 0.405), (0.17, 0.432), (0.262, 0.445)], w=0.034),
                mouth=dict(pts=[(0.0, 0.066), (0.07, 0.07), (0.14, 0.062)], w=0.012, lip=0.0)),
    "elf": dict(ref="meshy-heads/out/elf/elf_meshy.glb", build="medium", chin=-0.107, size=.26, widen=1.0, forms=True,
                S=(.22, -.10), G=(.10, .05), B=(-.30, .26),
                eye=dict(c=(0.156, 0.437), a=0.085, top=0.022, low=0.02, slant=0.07, iris=0.024),
                brow=dict(pts=[(0.07, 0.49), (0.16, 0.505), (0.25, 0.49)], w=0.024),
                mouth=dict(pts=[(0.0, 0.113), (0.06, 0.115), (0.12, 0.11)], w=0.010, lip=0.022)),
    "halfelf": dict(ref="meshy-heads/out/halfelf/halfelf_meshy.glb", build="medium", chin=-0.035, size=.26, widen=1.04, forms=True,
                    S=(.24, -.035), G=(.11, .07), B=(-.30, .25),
                    eye=dict(c=(0.141, 0.48), a=0.072, top=0.024, low=0.02, slant=0.03, iris=0.023),
                    brow=dict(pts=[(0.07, 0.515), (0.15, 0.535), (0.23, 0.525)], w=0.025),
                    mouth=dict(pts=[(0.0, 0.18), (0.06, 0.182), (0.115, 0.179)], w=0.011, lip=0.022)),
    "dwarf": dict(ref="meshy-heads/out/dwarf/dwarf_meshy.glb", build="dwarf", chin=-0.206, size=.255, widen=1.04, forms=True,
                  S=(.36, -.21), G=(.11, -.075), B=(-.42, .12),
                  eye=dict(c=(0.176, 0.452), a=0.078, top=0.022, low=0.02, slant=0.0, iris=0.024),
                  brow=dict(pts=[(0.08, 0.52), (0.17, 0.535), (0.26, 0.525)], w=0.03),
                  mouth=dict(pts=[(0.0, 0.124), (0.09, 0.126), (0.17, 0.12)], w=0.012, lip=0.03)),
    "halfling": dict(ref="meshy-heads/out/halfling/halfling_meshy.glb", build="small", lift=.03, chin=-0.18, size=.215, widen=1.02, neckw=1.2, forms=True,
                     S=(.29, -.18), G=(.14, -.09), B=(-.38, .12),
                     eye=dict(c=(0.183, 0.39), a=0.095, top=0.038, low=0.025, slant=0.0, iris=0.034),
                     brow=dict(pts=[(0.07, 0.50), (0.17, 0.53), (0.29, 0.49)], w=0.03),
                     mouth=dict(pts=[(0.0, 0.092), (0.08, 0.094), (0.15, 0.09)], w=0.011, lip=0.028)),
    "gnome": dict(ref="meshy-heads/out/gnome/gnome_meshy.glb", build="small", lift=.03, chin=-0.274, size=.227, widen=1.02, neckw=1.2, forms=True,
                  S=(.20, -.205), G=(.04, -.05), B=(-.43, .12), under=[(.47, -.275), (.36, -.235), (.26, -.195), (.16, -.155), (.09, -.11)],
                  eye=dict(c=(0.187, 0.415), a=0.088, top=0.033, low=0.03, slant=0.0, iris=0.032),
                  brow=dict(pts=[(0.09, 0.50), (0.18, 0.515), (0.27, 0.505)], w=0.026),
                  mouth=dict(pts=[(0.0, 0.039), (0.08, 0.041), (0.155, 0.04)], w=0.011, lip=0.024)),
    # (the second tiefling: the same face, new horns, round and ridged ram curls down behind the ears; its points carried onto the first
    # bust's frame, `fit`, so the first's landmarks and square hold)
    "tiefling": dict(ref="meshy-heads/out/tiefling/tiefling_meshy_v2.glb", square_ref="meshy-heads/out/tiefling/tiefling_meshy.glb",
                     fit=dict(s=1.01803, t=[-.0000558, -.0066056, -.0034466],
                              R=[[.9999864, -.0041294, .0031854], [.0041165, .9999834, .0040245], [-.0032020, -.0040114, .9999868]]), build="medium", chin=-0.13, crown=.833, size=.255, widen=1.0, forms=True,
                     S=(.23, -.13), G=(.10, .04), B=(-.29, .25),
                     eye=dict(c=(0.147, 0.397), a=0.067, top=0.017, low=0.016, slant=0.05, iris=0.02),
                     brow=dict(pts=[(0.06, 0.44), (0.15, 0.465), (0.24, 0.45)], w=0.024),
                     mouth=dict(pts=[(0.0, 0.108), (0.06, 0.11), (0.12, 0.107)], w=0.010, lip=0.022)),
    "dragonborn": dict(ref="meshy-pilot/out/step2/dragonborn_meshy.glb", build="large", chin=0.295, size=.27, widen=1.0, neckw=1.15, forms=True, dragon=True,
                       smooth_all=100, coarse=.003, remesh=.0014,
                       S=(.30, .29), G=(.06, .27), B=(-.40, .55), under=[(.60, .305), (.45, .30), (.30, .295), (.18, .285)],
                       eye=dict(c=(0.19, 0.716), a=0.04, top=0.016, low=0.014, slant=0.0, iris=0.012),
                       brow=None, mouth=None,
                       # (the reference's scales are smoothed away; its brow ridges are built again over the eyes, rising back to the crown)
                       forms_add=[dict(path=[(.17, .75, .36), (.2, .765, .30), (.21, .785, .23), (.2, .81, .15), (.17, .84, .06)], radii=[.04, .06, .07, .065, .045],
                                       heights=[.01, .035, .045, .04, .015])],
                       # (its eyes sit at the sides of its head under the brow ridges, out of the face map's front view: a yellow almond half
                       # sunk into the surface, a slit pupil on it; the mouth's seam along the upper jaw's edge; the nostrils)
                       cones=[dict(path=[(.2, .706, .33), (.2, .716, .29), (.2, .72, .25), (.2, .714, .21)], radii=[.004, .016, .015, .004],
                                   color="DRAGON_EYE", snap=-.0012, side=.0001),
                              dict(path=[(.2, .698, .272), (.2, .716, .274), (.2, .734, .272)], radii=[.0015, .0045, .0015], color="EYE", snap=.0035, side=.0001),
                              dict(path=[(.06, .375, .62), (.1, .37, .56), (.15, .365, .48), (.19, .365, .38), (.21, .37, .28), (.22, .38, .18), (.22, .40, .11), (.21, .42, .06)],
                                   radii=[.008, .011, .011, .011, .011, .011, .009, .005], color="MOUTH", snap=-.0012, side=.0001),
                              # teeth hanging over the lower jaw from the upper's edge, as the reference's
                              *[dict(path=[(x_, .372, z_), (x_, .35, z_ + .004), (x_, .326, z_ + .006)], radii=[.016, .011, .0], color="IVORY", snap=-.003, side=.0001)
                                for x_, z_ in ((.12, .54), (.16, .46), (.19, .38), (.205, .30), (.215, .22))],
                              dict(path=[(.06, .57, .6), (.07, .58, .6), (.068, .59, .6)], radii=[.003, .008, .003], color="MOUTH", snap=-.0012, front=.0001)]),
}

# (the tiefling's curls shortened to one sweep, the user's choice of 2026-12-08: the horn cut where it comes down behind the ear and
# tapered to a point again, `horn_cut` of meshyhead_bl.py; `tiefling_full` keeps Meshy's whole curls)
MESHY["tiefling_full"] = dict(MESHY["tiefling"])
MESHY["tiefling"]["horn_cut"] = dict(c=(-.054, .523), r=(.19, .42), xmin=.42, ymin=.05, theta=215.0, taper=70.0)


# (the second dragonborn, 2026-12-08: a cleaner faceted head with sculpted brows and eyes, a longer snout; the first stays as `dragonborn_v1`)
MESHY["dragonborn_v1"] = MESHY["dragonborn"]
MESHY["dragonborn"] = dict(ref="meshy-heads/out/dragonborn/dragonborn_meshy_v2.glb", build="large", chin=0.0, crown=.86, size=.27, widen=1.0, neckw=1.15, forms=True,
                           dragon=True, brow_front=.42,
                           # (its long jaw reaches over the neck: the jaw's underside turns with the head whole, the neck's blend ends under it)
                           weights=dict(base=.01, above=-.025, power=1.0),
                           # (cut under the jaw and, behind it, under the skull's crest plates: the plates that run on down its neck go, the kit's neck
                           # takes their place)
                           S=(.6, .0), G=(.28, .0), B=(-.38, .58), under=[(.8, .03), (.65, .005), (.5, -.005), (.38, -.005)],
                           eye=dict(c=(0.24, 0.555), a=0.04, top=0.016, low=0.014, slant=0.0, iris=0.012), brow=None, mouth=None,
                           # (its eyes are sculpted, under heavy brows at the sides of the head: painted yellow with a slit pupil; the mouth's
                           # groove and the nostrils dark)
                           cones=[dict(path=[(.25, .556, .355), (.25, .56, .31), (.25, .56, .25), (.25, .555, .19)], radii=[.006, .042, .042, .006],
                                       color="DRAGON_EYE", snap=-.0012, side=.0001),
                                  dict(path=[(.25, .515, .27), (.25, .556, .272), (.25, .597, .27)], radii=[.002, .009, .002], color="EYE", snap=.0035, side=.0001),
                                  dict(path=[(.1, .19, .8), (.14, .2, .65), (.17, .215, .55), (.2, .235, .45), (.22, .255, .36)],
                                       radii=[.007, .009, .009, .008, .004], color="MOUTH", snap=-.0012, side=.0001),
                                  dict(path=[(.1, .355, .8), (.105, .37, .8), (.1, .385, .8)], radii=[.004, .014, .004], color="MOUTH", snap=-.0012, front=.0001)])

# (the second female dragonborn, 2026-12-08: a clean smooth head, lidded eye sockets without eyes, a low crest; the first stays as `dragonborn_f_v1`)
# Landmarks read off refview pictures of the squared bust (ref/dragonborn_f_frontv2.png, _sidev2.png): level (no pitch), the skull's top at
# .89 (the low crest to .95), the jaw's underside from .055 under the snout to .025 under the eyes, the eye sockets at x .235, y .555,
# z .18 to .32, the mouth's line from the snout's tip (z .7, y .19) back to under the eye (z .31, y .245), the nostrils at x .09, y .31.
MESHY_F_V2 = dict(ref="meshy-heads/female/out/dragonborn/dragonborn_f_meshy_v2.glb", build="large", chin=0.025, crown=.89, size=.257, widen=1.0, neckw=1.1,
                  forms=True, dragon=True, female=True, brow_front=.38, symmetric=-1,
                  # (the hollow under the eyes, deep enough to read as a dark patch under a light from one side: smoothed shallower)
                  spots=[dict(c=(.2, .47), r=.1, span=(.05, .6))], weights=dict(base=.01, above=-.025, power=1.0),
                  S=(.4, .03), G=(.12, .04), B=(-.5, .42), under=[(.72, .05), (.6, .04), (.48, .03), (.36, .025), (.25, .025)],
                  eye=dict(c=(0.235, 0.555), a=0.035, top=0.014, low=0.012, slant=0.0, iris=0.01), brow=None, mouth=None,
                  # (her eye sockets are lidded and empty: a yellow almond sunk into each, a slit pupil on it; the mouth's line and the
                  # nostrils dark, as the male's)
                  cones=[dict(path=[(.235, .553, .325), (.235, .556, .29), (.235, .556, .22), (.235, .552, .18)], radii=[.005, .034, .034, .005],
                              color="DRAGON_EYE", snap=-.0012, side=.0001),
                         dict(path=[(.235, .522, .255), (.235, .556, .257), (.235, .59, .255)], radii=[.002, .008, .002], color="EYE", snap=.0035, side=.0001),
                         dict(path=[(.07, .19, .70), (.12, .195, .6), (.17, .205, .5), (.21, .22, .4), (.24, .245, .31)],
                              radii=[.006, .008, .008, .007, .004], color="MOUTH", snap=-.0012, side=.0001),
                         dict(path=[(.085, .293, .9), (.09, .31, .9), (.085, .327, .9)], radii=[.005, .014, .005], color="MOUTH", snap=-.004, front=.0001)])


# The women (Meshy's female busts, image to image from the men's concepts; target/meshy-heads/female/notes.txt): the same families as the men.
# Landmarks read off the squared references as the men's were (refview pictures with a grid).
F_REF = "meshy-heads/female/out"
MESHY.update({
    "heroine": dict(ref=f"{F_REF}/human/human_f_meshy.glb", build="medium", chin=-0.005, size=.247, widen=1.06, forms=True, female=True,
                    S=(.27, -.03), G=(.13, .04), B=(-.31, .27),
                    eye=dict(c=(0.135, 0.488), a=0.066, top=0.024, low=0.02, slant=0.02, iris=0.022),
                    brow=dict(pts=[(0.06, 0.565), (0.14, 0.585), (0.225, 0.57)], w=0.022),
                    mouth=dict(pts=[(0.0, 0.198), (0.06, 0.202), (0.11, 0.206)], w=0.010, lip=0.022)),
    "elf_f": dict(ref=f"{F_REF}/elf/elf_f_meshy.glb", build="medium", chin=-0.07, size=.247, widen=1.0, forms=True, female=True,
                  S=(.22, -.065), G=(.12, .02), B=(-.29, .27),
                  eye=dict(c=(0.15, 0.465), a=0.08, top=0.02, low=0.02, slant=0.05, iris=0.022),
                  brow=dict(pts=[(0.07, 0.51), (0.16, 0.535), (0.25, 0.52)], w=0.022),
                  mouth=dict(pts=[(0.0, 0.125), (0.06, 0.127), (0.11, 0.13)], w=0.010, lip=0.02)),
    "halfelf_f": dict(ref=f"{F_REF}/halfelf/halfelf_f_meshy.glb", build="medium", chin=-0.012, size=.247, widen=1.02, forms=True, female=True,
                      S=(.25, -.012), G=(.12, .07), B=(-.30, .27),
                      eye=dict(c=(0.14, 0.488), a=0.07, top=0.022, low=0.02, slant=0.03, iris=0.022),
                      brow=dict(pts=[(0.06, 0.555), (0.14, 0.575), (0.24, 0.56)], w=0.022),
                      mouth=dict(pts=[(0.0, 0.198), (0.06, 0.2), (0.11, 0.205)], w=0.010, lip=0.022)),
    "dwarf_f": dict(ref=f"{F_REF}/dwarf/dwarf_f_meshy.glb", build="dwarf", chin=-0.145, size=.242, widen=1.04, forms=True, female=True,
                    S=(.32, -.14), G=(.12, -.03), B=(-.40, .12),
                    eye=dict(c=(0.17, 0.425), a=0.08, top=0.025, low=0.022, slant=0.0, iris=0.025),
                    brow=dict(pts=[(0.08, 0.535), (0.17, 0.56), (0.30, 0.535)], w=0.028),
                    # (the line raised onto the upper lip's middle: at the slit it read low under her long upper lip)
                    mouth=dict(pts=[(0.0, 0.134), (0.08, 0.136), (0.155, 0.127)], w=0.012, lip=0.028),
                    # (a crease under her left eye, from the inner corner down and out, since the mouth moved: smoothed, both sides)
                    spots=[dict(c=(.15, .355), r=.075, span=(.1, .9))]),
    "halfling_f": dict(ref=f"{F_REF}/halfling/halfling_f_meshy.glb", build="small", lift=.03, chin=-0.135, size=.204, widen=1.02, neckw=1.2, forms=True, female=True,
                       S=(.30, -.135), G=(.15, -.06), B=(-.37, .12),
                       eye=dict(c=(0.185, 0.43), a=0.095, top=0.035, low=0.025, slant=0.0, iris=0.032),
                       brow=dict(pts=[(0.08, 0.51), (0.19, 0.535), (0.31, 0.50)], w=0.026),
                       mouth=dict(pts=[(0.0, 0.093), (0.07, 0.095), (0.14, 0.1)], w=0.011, lip=0.028)),
    "gnome_f": dict(ref=f"{F_REF}/gnome/gnome_f_meshy.glb", build="small", lift=.03, chin=-0.18, size=.216, widen=1.02, neckw=1.2, forms=True, female=True,
                    S=(.24, -.18), G=(.08, -.06), B=(-.43, .10),
                    eye=dict(c=(0.17, 0.435), a=0.085, top=0.03, low=0.028, slant=0.0, iris=0.03),
                    brow=dict(pts=[(0.07, 0.525), (0.17, 0.545), (0.29, 0.52)], w=0.024),
                    mouth=dict(pts=[(0.0, 0.044), (0.08, 0.046), (0.15, 0.05)], w=0.011, lip=0.024)),
    # (her curls cut to the men's short sweep, a little finer: the taper starts earlier)
    "tiefling_f": dict(ref=f"{F_REF}/tiefling/tiefling_f_meshy.glb", build="medium", chin=-0.10, crown=.815, size=.242, widen=1.0, forms=True, female=True,
                       S=(.22, -.09), G=(.10, .03), B=(-.29, .25),
                       horn_cut=dict(c=(-.07, .52), r=(.30, .50), xmin=.32, ymin=.05, theta=215.0, taper=85.0),
                       eye=dict(c=(0.15, 0.37), a=0.07, top=0.02, low=0.018, slant=0.05, iris=0.02),
                       brow=dict(pts=[(0.06, 0.415), (0.15, 0.44), (0.24, 0.42)], w=0.022),
                       mouth=dict(pts=[(0.0, 0.093), (0.06, 0.095), (0.11, 0.1)], w=0.010, lip=0.022)),
    # (lips closed round two short tusks; her chin sits a little to her left, as Meshy made it: not mirrored)
    "orc_f": dict(ref=f"{F_REF}/halforc/halforc_f_meshy.glb", build="large", chin=-0.20, size=.257, widen=1.04, neckw=1.1, forms=True, female=True,
                  S=(.30, -.20), G=(.15, -.10), B=(-.36, .30),
                  tusks=[dict(a=(0.165, 0.01, 0.44), c=(0.175, 0.08, 0.49), b=(0.185, 0.148, 0.52), r=(0.022,), profile=2.2, cut=1.6),
                         dict(a=(0.12, 0.03, None), c=(0.121, 0.055, None), b=(0.12, 0.08, None), r=(0.01,), profile=1.8, cut=1.6)],
                  eye=dict(c=(0.18, 0.40), a=0.085, top=0.025, low=0.024, slant=0.04, iris=0.024),
                  brow=dict(pts=[(0.08, 0.44), (0.19, 0.47), (0.31, 0.47)], w=0.03),
                  mouth=dict(pts=[(0.0, 0.01), (0.09, 0.012), (0.17, 0.01)], w=0.012, lip=0.03)),
    # (pitched 12 degrees nose up: the concept's head was bowed; her scales smoothed as the first dragonborn's were)
    "dragonborn_f": dict(ref=f"{F_REF}/dragonborn/dragonborn_f_meshy.glb", build="large", chin=0.14, crown=.95, size=.257, widen=1.0, neckw=1.1, forms=True,
                         dragon=True, female=True, pitch=12.0, brow_front=.47, weights=dict(base=.01, above=-.025, power=1.0), smooth_all=100, coarse=.003, remesh=.0014,
                         S=(.3, .14), G=(.12, .09), B=(-.42, .50), under=[(.55, .19), (.45, .16), (.35, .145), (.25, .135)],
                         eye=dict(c=(0.23, 0.60), a=0.04, top=0.016, low=0.014, slant=0.0, iris=0.012), brow=None, mouth=None,
                         cones=[dict(path=[(.25, .612, .43), (.25, .615, .40), (.25, .615, .33), (.25, .61, .30)], radii=[.005, .035, .035, .005],
                                     color="DRAGON_EYE", snap=-.0012, side=.0001),
                                dict(path=[(.25, .58, .365), (.25, .615, .367), (.25, .65, .365)], radii=[.002, .008, .002], color="EYE", snap=.0035, side=.0001),
                                dict(path=[(.08, .29, .58), (.12, .30, .47), (.16, .32, .37), (.19, .35, .26), (.21, .39, .15), (.22, .42, .06)],
                                     radii=[.007, .009, .009, .009, .008, .004], color="MOUTH", snap=-.0012, side=.0001),
                                dict(path=[(.06, .395, .62), (.065, .41, .62), (.06, .425, .62)], radii=[.004, .012, .004], color="MOUTH", snap=-.0012, front=.0001)]),
})
MESHY["dragonborn_f_v1"] = MESHY["dragonborn_f"]
MESHY["dragonborn_f"] = MESHY_F_V2
# (the tieflings' horns dark brown to near black, colours of their own: `paint_horns` of meshyhead_bl.py, the user's wish of 2026-12-08)
for _n in ("tiefling", "tiefling_f", "tiefling_full"):
    MESHY[_n]["horn_paint"] = True
# (her horns rise from the forehead, which stands out of the skull field too: only what stands out more, higher up)
MESHY["tiefling_f"]["horn_paint"] = dict(stand=.006, over=.78)


def jawline(m):
    """The profile under which the bust is neck and clothes: from under the chin (a little under its lowest point `S`) back along the
    jaw's lower border to its angle `G`, up to the base of the skull `B`, then straight back; (z, y) points."""
    (sz, sy), (gz, gy), (bz, by) = m["S"], m["G"], m["B"]
    if m.get("under"):
        # (a jaw whose underside is no straight line, a gnome's long chin: the points along it, from the chin's tip back, just under it)
        pts = [(z, y - .012) for z, y in m["under"]]
        return [(pts[0][0] + .6, pts[0][1])] + pts + [(gz, gy - .025), (bz, by - .02), (bz - .6, by - .02)]
    return [(sz + .6, sy - .012), (sz, sy - .012), (gz, gy - .025), (bz, by - .02), (bz - .6, by - .02)]


def build_of(name, kind=None):
    """The kit build a head is worn on (or one of its kinds: slim, sturdy, muscular), with its neck's width (`neckw`: the head file's neck
    and the outfits' collar round it)."""
    build = kit.build_of(MESHY[name]["build"] + (f"_{kind}" if kind else ""), MESHY[name].get("female", False))
    if MESHY[name].get("neckw"):
        build["head_neckw"] = MESHY[name]["neckw"]
    if MESHY[name].get("forms"):
        build["forms"] = True
    return build


def figure_of(name):
    return F.Figure(build_of(name))


def place(fig):
    """Where a head goes on its build: the kit's chin's height, the middle's x, and where the back of the kit's skull is (its head block's
    middle less 0.45 of its height: the depth of the kit's skulls)."""
    H = fig.rig.p("Head")
    return dict(kit_chin=float(H[1] - .03), kit_h=float(fig.hn * F.V), kit_x=float(H[0]), kit_back=float(H[2] + .012 - .45 * fig.hn * F.V))


NECK_LEAN = .012                 # how far the neck's top leans forward of the kit's own column, under the jaw (model units)


def neck_rings(fig, size, lift=0.0, lean=NECK_LEAN):
    """The kit's neck (`Figure.neck_line`) as rings: height, middle's depth, half width, half depth (model units), from inside the torso up
    into the skull. Under the chin it is the kit's own (the torso's top is shaped round it); from the torso's top up it leans forward by
    `lean` (a neck carries the head forward of its foot), and inside the skull it narrows so it stays inside."""
    nl = fig.neck_line()
    rig = fig.rig
    join = float(rig.p("neck")[1] + F.TRAP * F.V + .004)             # (just over the torso's top: the bust is cut here)
    chin = nl["yh"] + lift
    top = chin + .32 * size
    out = []
    for y in np.concatenate([np.linspace(nl["yb"], join, 4), np.linspace(join, top, 28)[1:]]):
        w, d = nl["r"](min(y, nl["yt"]))
        f = 1 - .35 * min(1.0, max(0.0, (y - chin) / (top - chin)))
        u = min(1.0, max(0.0, (y - join) / max(chin - join, 1e-6)))
        out.append([float(y), float(nl["z"](min(y, nl["yt"])) + lean * u * u * (3 - 2 * u)), float(w * F.V * f), float(d * F.V * f)])
    return dict(x=float(nl["x"]), rings=out, join=join)


def face_spec_kit(job, to_kit):
    """The face map's spec (smooth.py `face_split` / `face_paint` read `n`, `V`, `o`, `race`; the landmarks in cells: u sideways from the
    kit head's middle, v up from the kit's chin), the reference's landmarks carried to the model by `to_kit`."""
    pl = job["place"]
    n = job["hn"]
    # (the map's rows count from the chin as placed: a lifted head's face would otherwise run off the map's top, brows first)
    o = [pl["kit_x"] - n * F.V / 2, pl["kit_chin"] + job.get("lift", 0.0)]

    def cell(x, y):
        q = to_kit([x, y, 0.0])[0]
        return float((q[0] - pl["kit_x"]) / F.V), float((q[1] - o[1]) / F.V)
    face = dict(n=n, V=F.V, o=o, fem=bool(job.get("female")), race="dragon" if job.get("dragon") else "meshy_" + job["name"])
    e = job["eye"]
    eu, ev = cell(*e["c"])
    sx = cell(e["c"][0] + e["a"], e["c"][1])[0] - eu
    sy = cell(e["c"][0], e["c"][1] + 1.0)[1] - ev                  # (cells per reference unit, up)
    face["eye"] = dict(u=eu, v=ev, a=sx, top=e["top"] * sy, low=e["low"] * sy, slant=e["slant"], iris=e["iris"] * sy)
    if job.get("brow"):
        face["brow"] = dict(pts=[cell(x, y) for x, y in job["brow"]["pts"]], w=job["brow"]["w"] * sy)
    if job.get("mouth"):
        face["mouth"] = dict(pts=[cell(x, y) for x, y in job["mouth"]["pts"]], w=job["mouth"]["w"] * sy, lip=job["mouth"]["lip"] * sy)
    if job.get("dragon"):
        face["zmax"] = job["dragon_zmax"]
    return face


# ---------------------------------------------------------------- squaring a reference: its symmetry plane on x = 0, upright
def read_ref(path):
    """The reference's vertices and normals (its own units)."""
    j, b = kitlib.read_glb(path)
    P, N = [], []
    for m in j["meshes"]:
        for p in m["primitives"]:
            P.append(kitlib.accessor(j, b, p["attributes"]["POSITION"]).astype(np.float64))
            N.append(kitlib.accessor(j, b, p["attributes"]["NORMAL"]).astype(np.float64) if "NORMAL" in p["attributes"] else np.zeros_like(P[-1]))
    return np.concatenate(P), np.concatenate(N)


def fitted(P, fit):
    """A reference's points in the frame its landmarks were read in: a newer bust of the same face (Meshy's second tiefling, new horns)
    carried onto the first by `fit`, the similarity found by fitting its face to the first's (s, R, t: p -> s R p + t)."""
    if not fit:
        return P
    return fit["s"] * np.asarray(P, float) @ np.array(fit["R"]).T + np.array(fit["t"])


def _nearest(q, p, chunk=1500):
    """Index of the nearest point of `p` for every point of `q` (brute force in chunks: a few thousand points)."""
    out = np.empty(len(q), np.int64)
    for s in range(0, len(q), chunk):
        d = ((q[s:s + chunk, None, :] - p[None, :, :]) ** 2).sum(-1)
        out[s:s + chunk] = d.argmin(1)
    return out


def _kabsch(a, b):
    """The rotation and shift moving points `a` onto `b` (least squares)."""
    ca, cb = a.mean(0), b.mean(0)
    u, _, vt = np.linalg.svd((a - ca).T @ (b - cb))
    d = np.sign(np.linalg.det(vt.T @ u.T))
    r = vt.T @ np.diag([1, 1, d]) @ u.T
    return r, cb - r @ ca


def _rot_x(deg):
    a = np.radians(deg)
    return np.array([[1, 0, 0], [0, np.cos(a), -np.sin(a)], [0, np.sin(a), np.cos(a)]])


def square(name, cache=None):
    """How a reference head is turned so it is square: its plane of symmetry (found by fitting the head to its own mirror image, ears, eyes
    and all) made the plane x = 0 (no yaw, no roll), then pitched by the entry's `pitch` (degrees, nose up > 0) about the x axis through the
    point `o`. Returns {R, o, o2, residual}: a point p of the reference goes to R (p - o) + o2 (o2 is o with x = 0)."""
    m = MESHY[name]
    if cache and os.path.exists(cache):
        sq = json.load(open(cache))
        if sq.get("ref") == m["ref"] and sq.get("sym") == m.get("sym") and sq.get("fit") == m.get("fit"):
            return _with_pitch(sq, m.get("pitch", 0.0))
    # (a bust fitted onto an older one of the same face is squared as that one is: its own symmetry would weigh horns that are not mirror
    # images of each other)
    P = read_ref(f"{refs()}/{m['square_ref']}")[0] if m.get("square_ref") else fitted(read_ref(f"{refs()}/{m['ref']}")[0], m.get("fit"))
    chin, crown = m["chin"], float(P[:, 1].max()) if m.get("crown") is None else m["crown"]
    lo, hi = m.get("sym", (chin + .02, crown))
    rng = np.random.default_rng(7)
    head = P[(P[:, 1] > lo) & (P[:, 1] < hi)]
    pts = head[rng.choice(len(head), min(6000, len(head)), replace=False)]
    mir = pts * np.array([-1.0, 1, 1])
    r, t = np.eye(3), np.zeros(3)
    for it in range(40):
        q = mir @ r.T + t
        nn = _nearest(q, pts)
        d = np.linalg.norm(q - pts[nn], axis=1)
        keep = d < np.quantile(d, .85)
        r2, t2 = _kabsch(q[keep], pts[nn][keep])
        r, t = r2 @ r, r2 @ t + t2
        if np.degrees(np.arccos(np.clip((np.trace(r2) - 1) / 2, -1, 1))) < 1e-3 and np.linalg.norm(t2) < 1e-6:
            break
    L = r @ np.diag([-1.0, 1, 1])                        # the whole improper map: p -> L p + t, a mirror in the plane of symmetry
    w, v = np.linalg.eig(L)
    n = np.real(v[:, np.argmin(np.abs(w + 1))])
    n /= np.linalg.norm(n)
    if n[0] < 0:
        n = -n
    o = ((pts + pts @ L.T + t) / 2).mean(0)
    o = o - n * ((o - ((pts + pts @ L.T + t) / 2)) @ n).mean()
    # the rotation taking n to +x by the shortest way
    ax = np.cross(n, [1.0, 0, 0])
    s, c = np.linalg.norm(ax), n[0]
    if s < 1e-12:
        R = np.eye(3)
    else:
        ax /= s
        K_ = np.array([[0, -ax[2], ax[1]], [ax[2], 0, -ax[0]], [-ax[1], ax[0], 0]])
        R = np.eye(3) + s * K_ + (1 - c) * K_ @ K_
    yaw = float(np.degrees(np.arctan2(-n[2], n[0])))
    roll = float(np.degrees(np.arctan2(n[1], n[0])))
    sq = dict(ref=m["ref"], sym=m.get("sym"), fit=m.get("fit"), R0=R.tolist(), o=o.tolist(), normal=n.tolist(), yaw=yaw, roll=roll,
              icp_rms=float(np.sqrt((d[keep] ** 2).mean())), crown=crown)
    if cache:
        json.dump(sq, open(cache, "w"), indent=1)
    return _with_pitch(sq, m.get("pitch", 0.0))


def _with_pitch(sq, pitch):
    o = np.array(sq["o"])
    R = _rot_x(pitch) @ np.array(sq["R0"])
    return dict(sq, R=R.tolist(), o2=[0.0, float(o[1]), float(o[2])], pitch=pitch)


def squared(P, sq):
    """Points of the reference in the squared frame."""
    return (np.asarray(P, float) - np.array(sq["o"])) @ np.array(sq["R"]).T + np.array(sq["o2"])


# ---------------------------------------------------------------- the face map (face.py's strokes, at the reference's landmarks)
def make_face_map(spec):
    """face.py's map, drawn at the landmarks of a reference head (cells of the 22-cell head: map units when `n` is 22)."""
    import face as FM
    s = spec["n"] / 22.0
    nx, ny = int(2 * FM.U_MAX * FM.PPU), int(FM.V_MAX * FM.PPU)
    us = (np.arange(nx) + .5) / FM.PPU - FM.U_MAX
    vs = FM.V_MAX - (np.arange(ny) + .5) / FM.PPU
    U, V = np.meshgrid(us, vs)
    lab = np.zeros(U.shape, np.uint8)
    if spec.get("race") == "dragon":
        return lab, us, vs              # (a dragon's eyes sit at the sides of its head: they are shapes of their own, `cones`)
    e, b, mo = spec["eye"], spec["brow"], spec["mouth"]
    # the mouth: the lower lip a shade darker under the line, the line itself thin, tapering to the corners
    pts = [(-u, v) for u, v in reversed(mo["pts"][1:])] + list(mo["pts"])
    pts = [(u / s, v / s) for u, v in pts]
    hw = max(abs(u) for u, _ in pts)
    if mo["lip"] > 0:
        under = [(u, v - mo["lip"] / s * .55) for u, v in pts]
        wl = [mo["lip"] / s * (1 - (abs(u) / hw) ** 2) ** .6 + .05 for u, _ in pts]
        lab[FM.stroke(U, V, under, wl) < 0] = FM.LIP
    wm = [mo["w"] / s * (.4 + .6 * max(0.0, 1 - (abs(u) / hw) ** 3) ** .6) for u, _ in pts]
    lab[FM.stroke(U, V, pts, wm) < 0] = FM.MOUTH
    for sg in (-1, 1):
        lu = (U - sg * e["u"] / s) * sg
        lv = V - e["v"] / s
        ang = np.arctan(e["slant"])
        x = lu * np.cos(ang) + lv * np.sin(ang)
        y = -lu * np.sin(ang) + lv * np.cos(ang)
        a, top, low = e["a"] / s, e["top"] / s, e["low"] / s
        t = np.clip(x / a, -1, 1)
        up = top * np.clip(1 - t * t, 0, 1) ** .7 * np.clip(1 - .15 * t, .6, 1.2)
        dn = low * np.clip(1 - t * t, 0, 1) ** .85
        inside = (np.abs(x) < a) & (y < up) & (y > -dn)
        lab[inside] = FM.WHITE
        ir = e["iris"] / s
        lab[inside & (np.hypot(x, y - .1 * top) < ir)] = FM.EYE
        xs = np.linspace(-a, a, 28)
        tt = np.clip(xs / a, -1, 1)
        ys = top * np.clip(1 - tt * tt, 0, 1) ** .7 * np.clip(1 - .15 * tt, .6, 1.2)
        wid = .30 * (.6 + .6 * (xs + a) / (2 * a))
        lab[FM.stroke(x, y, [(px, py + w_ * .3) for px, py, w_ in zip(xs, ys, wid)], list(wid)) < 0] = FM.EYE
        # the brow: from its inner end outwards, tapering, in the hair's colour
        bp = [(sg * u / s, v / s) for u, v in b["pts"]]
        bs = np.linspace(0, 1, 22)
        bx = np.interp(bs, np.linspace(0, 1, len(bp)), [p[0] for p in bp])
        by = np.interp(bs, np.linspace(0, 1, len(bp)), [p[1] for p in bp])
        bw = b["w"] / s * (1.0 - .6 * bs ** 1.5) * (.6 + .4 * np.clip(bs * 5, 0, 1))
        lab[(FM.stroke(U, V, list(zip(bx, by)), list(bw)) < 0) & (lab == 0)] = FM.BROW
    return lab, us, vs


# ---------------------------------------------------------------- the head built around a mesh: hair, beards and headwear fit it
def read_mesh(path, skip=(F.IVORY,)):
    """Triangles (model units) of every mesh of a .glb (skinned in its rest pose: the kit writes positions in model space), without the
    primitives of the colours `skip` (tusks: open tubes, which would spoil the inside test)."""
    j, b = kitlib.read_glb(path)
    P, T = [], []
    off = 0
    for m in j["meshes"]:
        for p in m["primitives"]:
            if j["materials"][p["material"]].get("name", "").split(".")[0] in skip:
                continue
            pos = kitlib.accessor(j, b, p["attributes"]["POSITION"]).astype(np.float64)
            idx = kitlib.accessor(j, b, p["indices"]).reshape(-1, 3).astype(np.int64)
            P.append(pos)
            T.append(idx + off)
            off += len(pos)
    return np.concatenate(P), np.concatenate(T)


class MeshyFigure(F.Figure):
    """A kit figure whose head is a mesh (a reference head made a kit head): `head()` is the mesh's voxels on the kit's head block, and
    `head_inside` asks how far a cell is from the mesh, so `cap`, `hair`, `beard` and `headwear` grow their shells from the real skull."""

    def __init__(self, build, mesh_path, landmarks):
        super().__init__(build)
        self.mesh_path = mesh_path
        self.lm = landmarks
        self._sdf = None

    def sdf(self):
        """Signed distance (cells, < 0 inside) of every cell of the head's block, with a margin of 10 cells round it; the head only
        (rows from the chin up)."""
        if self._sdf is None:
            P, T = read_mesh(self.mesh_path)
            H = self.rig.p("Head")
            n = self.hn
            o = np.array([H[0] - n * F.V / 2, H[1] - .03, H[2] + .012 - n * F.V / 2])
            g = 14
            idx = np.arange(-g, n + g)
            I, J, K = np.meshgrid(idx, idx, idx, indexing="ij")
            C = o + (np.stack([I, J, K], -1) + .5) * F.V
            # inside: parity of crossings along +y of each column (x, z), counted for the triangles over that column
            A, B, Cc = P[T[:, 0]], P[T[:, 1]], P[T[:, 2]]
            inside = np.zeros(I.shape, bool)
            xs, zs = C[:, 0, 0, 0], C[0, 0, :, 2]
            for a_ in range(len(idx)):
                x = xs[a_]
                sel = (np.minimum(np.minimum(A[:, 0], B[:, 0]), Cc[:, 0]) <= x) & (np.maximum(np.maximum(A[:, 0], B[:, 0]), Cc[:, 0]) >= x)
                a0, b0, c0 = A[sel], B[sel], Cc[sel]
                for c_ in range(len(idx)):
                    z = zs[c_]
                    s2 = (np.minimum(np.minimum(a0[:, 2], b0[:, 2]), c0[:, 2]) <= z) & (np.maximum(np.maximum(a0[:, 2], b0[:, 2]), c0[:, 2]) >= z)
                    if not s2.any():
                        continue
                    p, q, r = a0[s2], b0[s2], c0[s2]
                    # barycentric in the (x, z) plane
                    d = (q[:, 0] - p[:, 0]) * (r[:, 2] - p[:, 2]) - (r[:, 0] - p[:, 0]) * (q[:, 2] - p[:, 2])
                    ok = np.abs(d) > 1e-14
                    p, q, r, d = p[ok], q[ok], r[ok], d[ok]
                    l1 = ((q[:, 0] - x) * (r[:, 2] - z) - (r[:, 0] - x) * (q[:, 2] - z)) / d
                    l2 = ((r[:, 0] - x) * (p[:, 2] - z) - (p[:, 0] - x) * (r[:, 2] - z)) / d
                    l3 = 1 - l1 - l2
                    hit = (l1 >= 0) & (l2 >= 0) & (l3 >= 0)
                    ys = np.sort(l1[hit] * p[hit, 1] + l2[hit] * q[hit, 1] + l3[hit] * r[hit, 1])
                    col = C[a_, :, c_, 1]
                    inside[a_, :, c_] = (np.searchsorted(ys, col) % 2) == 1
            # distance to the surface: to points spread over the triangles
            pts = np.concatenate([P, (A + B + Cc) / 3, (A + B) / 2, (B + Cc) / 2, (Cc + A) / 2])
            flat = C.reshape(-1, 3)
            dist = np.empty(len(flat))
            for s0 in range(0, len(flat), 4096):
                q = flat[s0:s0 + 4096]
                d2 = ((q[:, None, :] - pts[None, ::1, :]) ** 2).sum(-1) if len(pts) < 8000 else None
                if d2 is None:
                    best = np.full(len(q), 9e9)
                    for p0 in range(0, len(pts), 8000):
                        best = np.minimum(best, ((q[:, None, :] - pts[None, p0:p0 + 8000, :]) ** 2).sum(-1).min(1))
                    dist[s0:s0 + 4096] = np.sqrt(best)
                else:
                    dist[s0:s0 + 4096] = np.sqrt(d2.min(1))
            d = dist.reshape(I.shape) / F.V
            self._sdf = dict(d=np.where(inside, -d, d), g=g, o=o)
        return self._sdf

    def _at(self, i, j, k):
        s = self.sdf()
        g, d = s["g"], s["d"]
        i, j, k = (min(max(q + g, 0), d.shape[0] - 1) for q in (i, j, k))
        return d[i, j, k]

    def head_inside(self, i, j, k, grow=0.0, straight=False, shape=None):
        n = self.hn
        if straight:
            # (hair hanging at the back and the sides: the skull's section at the ears' height carried down, a little narrower towards the jaw)
            jh = int(self.lm["ear_row"])
            if j < jh:
                c = (n - 1) / 2
                f = .8 + .2 * max(0.0, j) / max(1, jh)
                i = int(round(c + (i - c) / f))
                j = jh
        if j < 0 and grow <= 0:
            return False
        return self._at(i, j, k) <= grow

    # hair, beards and headwear: thinner shells than the kit's (TH, 4 voxels): on a head of real proportions the kit's thickness reads as a
    # helmet of hair
    SHELL = dict(hair=2, beard=3, headwear=3)

    def _thin(self, fn, *a):
        keep = F.TH
        F.TH = self.SHELL[fn.__name__]
        try:
            return fn(*a)
        finally:
            F.TH = keep

    def hair(self, style):
        return self._thin(super().hair, style)

    def beard(self, kind):
        return self._thin(super().beard, kind)

    def headwear(self, kind):
        return self._thin(super().headwear, kind)

    def head(self, shape=None, plain=False):
        key = ("meshy", plain)
        if key not in self._heads:
            H = self.rig.p("Head")
            n = self.hn
            v = kitlib.Vox(np.array([H[0] - n * F.V / 2, H[1] - .03, H[2] + .012 - n * F.V / 2]), kitlib.X, kitlib.Y, kitlib.Z, F.V, "Head")
            for i in range(n):
                for j in range(n + 2):
                    for k in range(-2, n + 2):
                        if self._at(i, j, k) <= 0:
                            v.set(i, j, k, F.SKIN)
            front = {}
            for (i, j, k) in v.cells:
                front[(i, j)] = max(k, front.get((i, j), k))
            self._heads[key] = dict(v=v, n=n, cc=max(1, n // 5), eye=int(self.lm["eye_row"]), ew=5, eh=3, l0=4, r0=n - 9, mouth=int(self.lm["mouth_row"]), front=front)
        return self._heads[key]


# ---------------------------------------------------------------- driver
def blender():
    return os.environ.get("BLENDER", "blender")


def build_head(name, out):
    """The head file `out/models/<name>.glb` from its reference; returns its job (with the measures the pieces need)."""
    m = MESHY[name]
    fig = figure_of(name)
    os.makedirs(f"{out}/models", exist_ok=True)
    os.makedirs(f"{out}/.meshy", exist_ok=True)
    # the skeleton (a file with the kit's armature: the head's voxels, which Blender then drops) and the outfit it is shaded against
    rigfile = f"{out}/.meshy/{name}_rig.glb"
    fig.body(tusks=False).export(rigfile, check=False)
    ctx = f"{out}/.meshy/{name}_ctx.glb"
    fig.outfit("clothes").export(ctx, check=False)
    pl = place(fig)
    size, lift = m["size"], m.get("lift", 0.0)
    job = dict(name=name, ref=f"{refs()}/{m['ref']}", out=f"{out}/models/{name}.glb", shape=f"{out}/.meshy/{name}_shape.glb", rig=rigfile, context=[ctx], hn=fig.hn, place=pl,
               square=square(name, cache=f"{out}/.meshy/{name}_square.json"), jawline=jawline(m),
               neck=neck_rings(fig, size, lift, m.get("lean", NECK_LEAN)), chin=m["chin"], crown=m.get("crown"), size=size, widen=m.get("widen", 1.0),
               lift=lift, dz=m.get("dz", 0.0), cut=m.get("cut", .002), fillet=m.get("fillet", .02), fillet_it=m.get("fillet_it", 60), tuck=m.get("tuck", 2.0), loft_top=m.get("loft_top", 1.0), loft_bottom=m.get("loft_bottom", 1.0),
               fit=m.get("fit"), horn_cut=m.get("horn_cut"), horn_paint=m.get("horn_paint"), weights=m.get("weights", dict(base=.01, above=.02, power=1.0)), jaw=m.get("jaw"), tusks=m.get("tusks", []), cones=m.get("cones", []),
               female=m.get("female", False), spots=m.get("spots", []), eye=m["eye"], brow=m.get("brow"), mouth=m.get("mouth"), dragon=m.get("dragon", False), dragon_zmax=m.get("zmax", 9.0), symmetric=m.get("symmetric"),
               smooth_all=m.get("smooth_all", 0), coarse=m.get("coarse", .003), forms=m.get("forms_add", []), smooth_after=m.get("smooth_after", 6), remesh=m.get("remesh", REMESH), faces=FACES, kit=HERE, steps=f"{out}/.meshy/{name}_steps")
    jp = f"{out}/.meshy/{name}.json"
    json.dump(job, open(jp, "w"), indent=1)
    done = subprocess.run([blender(), "-b", "--factory-startup", "-P", f"{HERE}/meshyhead_bl.py", "--", jp], capture_output=True, text=True)
    info = None
    for line in done.stdout.splitlines():
        if line.startswith("MESHY "):
            info = json.loads(line[6:])
        elif line.startswith(("FACE", "STEP")):
            print(" ", line, flush=True)
    if info is None:
        raise SystemExit(f"meshyhead_bl.py failed for {name}:\n{done.stdout[-3000:]}\n{done.stderr[-3000:]}")
    v, t = kitlib.pack(job["out"])
    info.update(vertices=v, triangles=t, kb=os.path.getsize(job["out"]) // 1024)
    json.dump(info, open(f"{out}/.meshy/{name}_info.json", "w"), indent=1)
    print(f"{name}: {v} vertices, {t} triangles, {info['kb']} KB ({info['tris_before_face']} before the face was split)", flush=True)
    return info


PIECES = [("hair", "short"), ("hair", "long"), ("hair", "ponytail"), ("beard", "short"), ("beard", "long"), ("headwear", "helmet"), ("headwear", "hood")]


def piece_id(name, kind, style):
    return f"kit_{kind}_{style}_{name}" if kind != "headwear" else f"kit_{style}_{name}"


def landmarks(name, info):
    """The rows the piece code asks for (cells up from the kit's chin): the eyes', the mouth's, and the ears' (hair hangs straight below it)."""
    m = MESHY[name]
    t = info["to_kit"]
    row = lambda y: (y - t["chin"]) * t["s"] / F.V + (t["kit_chin"] - info["place"]["kit_chin"]) / F.V
    mouth = m["mouth"]["pts"][0][1] if m.get("mouth") else m["eye"]["c"][1] - .3
    return dict(eye_row=round(row(m["eye"]["c"][1]) - 1), mouth_row=round(row(mouth)), ear_row=round(.45 * figure_of(name).hn))


def build_pieces(name, out, info, only=None):
    """Hair, beards and headwear grown round the new head (`MeshyFigure`) and smoothed with it as the plain head (smooth.py head_piece)."""
    m = MESHY[name]
    fig = MeshyFigure(build_of(name), f"{out}/models/{name}.glb", landmarks(name, info))
    plain = f"{out}/.meshy/{name}_plain.glb"
    pm = kitlib.Mesh(fig.rig)
    fig.head()["v"].emit(pm)
    pm.export(plain, check=False)
    jobs = []
    for kind, style in PIECES:
        pid = piece_id(name, kind, style)
        if only and pid not in only:
            continue
        mesh = getattr(fig, kind)(style)
        path = f"{out}/models/{pid}.glb"
        mesh.export(path, check=False)
        jobs.append(dict(file=path, mode="head_piece", head=plain, scale=float(F.R / F.R0), faces=5000, context=[]))
    jp = f"{out}/.meshy/{name}_pieces.json"
    json.dump(jobs, open(jp, "w"))
    done = subprocess.run([blender(), "-b", "--factory-startup", "-P", f"{HERE}/smooth.py", "--", jp], capture_output=True, text=True)
    made = {}
    for line in done.stdout.splitlines():
        if line.startswith("SMOOTHED "):
            _, f, how, *_ = line.split()
            v, t = kitlib.pack(f) if how != "voxel" else (0, 0)
            made[os.path.basename(f)[:-4]] = dict(shape=how, vertices=v, triangles=t, kb=os.path.getsize(f) // 1024)
            print(f"  {os.path.basename(f)}: {how}, {v} vertices, {t} triangles", flush=True)
    if len(made) != len(jobs):
        raise SystemExit(f"smoothing the pieces of {name} failed:\n{done.stderr[-3000:]}")
    return made


# The pieces of the second way (meshypieces_bl.py): what each head wears, (kind of piece, style of meshypieces_bl.py, the kit's style).
# Dragons wear headwear only; the women no beards (a beard is still a man's piece in the kit's cast).
NEW_HAIR = [("hair", s, s) for s in F.HAIR_STYLES]
NEW_BEARDS = [("beard", "short", "short"), ("beard", "long", "long")]
NEW_HEADWEAR = [("helmet", "nasal", "helmet"), ("hood", "cowl", "hood"), ("hat", "straw_hat", "straw_hat"), ("hat", "chef_hat", "chef_hat"), ("hat", "wizard_hat", "wizard_hat")]


def new_pieces_of(name):
    m = MESHY[name]
    return (NEW_HAIR + ([] if m.get("female") else NEW_BEARDS) if not m.get("dragon") else []) + NEW_HEADWEAR


def build_new_pieces(name, out, only=None):
    """Hair, beards and headwear built round the head itself (meshypieces_bl.py: volumes over the skull, hair and hoods laid over the
    body), skinned to the head's armature and shaded against the head and its build's clothes: `out/models/kit_<kind>_<style>_<name>.glb`."""
    m = MESHY[name]
    info = json.load(open(f"{out}/.meshy/{name}_info.json"))
    t = info["to_kit"]
    ky = lambda y: (y - t["chin"]) * t["s"] + t["kit_chin"]  # noqa: E731

    def tk(q):
        return [q[0] * t["s"] * t["wid"] + t["kit_x"], (q[1] - t["chin"]) * t["s"] + t["kit_chin"], (q[2] - t["zback"]) * t["s"] + t["kit_back"]]
    land = dict(x0=info["place"]["kit_x"], chin=t["kit_chin"], eye_y=ky(m["eye"]["c"][1]),
                mouth_y=ky(m["mouth"]["pts"][0][1]) if m.get("mouth") else ky(m["eye"]["c"][1]) - .1,
                brow_y=ky(m["brow"]["pts"][1][1]) if m.get("brow") else ky(m["eye"]["c"][1]) + .02,
                front=tk((0.0, 0.0, m["brow_front"]))[2] if m.get("brow_front") is not None else None)
    items = []
    for kind, style, kstyle in new_pieces_of(name):
        pid = piece_id(name, "headwear" if kind in ("helmet", "hood", "hat") else kind, kstyle)
        if only and pid not in only:
            continue
        it = dict(kind=kind, style=style, file=pid)
        if kind == "beard":
            it["moustache"] = True
            if m.get("tusks") and m["tusks"][0].get("c") is not None and m["tusks"][0]["a"][2] is not None:
                tu = m["tusks"][0]
                it["tusks"] = [tk((sg * tu[k][0], tu[k][1], tu[k][2])) for sg in (-1, 1) for k in ("a", "c", "b")]
        items.append(it)
    # (hair and hoods are laid over the build's smoothed clothes, built round the new neck first: on the voxel outfit their ends caught on its
    # steps)
    body = f"{out}/models/kit_clothes_{kit.tag(m['build'], m.get('female', False))}.glb"
    if not os.path.exists(body):
        raise SystemExit(f"{name}: build the outfits first (--outfits-only): {body} is missing")
    # (a head whose horns have colours of their own: the pieces are built round its shape file, the horns in the skin's colour, see meshyhead_bl.py)
    shape = f"{out}/.meshy/{name}_shape.glb"
    job = dict(kit=HERE, body=body, head=shape if os.path.exists(shape) and m.get("horn_paint") else f"{out}/models/{name}.glb", rig=f"{out}/.meshy/{name}_rig.glb", context=[body], out=f"{out}/models", name=name, land=land, items=items, bald=bool(m.get("dragon")), horns=name.startswith("tiefling"), painted=f"{out}/models/{name}.glb" if m.get("horn_paint") else None)
    jp = f"{out}/.meshy/{name}_newpieces.json"
    json.dump(job, open(jp, "w"), indent=1)
    done = subprocess.run([blender(), "-b", "--factory-startup", "-P", f"{HERE}/meshypieces_bl.py", "--", jp], capture_output=True, text=True)
    made = {}
    for line in done.stdout.splitlines():
        if line.startswith("PIECE "):
            _, f, v, tr = line.split()
            made[os.path.basename(f)[:-4]] = dict(vertices=int(v), triangles=int(tr), kb=os.path.getsize(f) // 1024)
            print(f"  {os.path.basename(f)}: {v} vertices, {tr} triangles", flush=True)
        elif line.startswith(("GUARD", "LAND", "HORNS")):
            print("  " + line[:200], flush=True)
    if len(made) != len(items):
        raise SystemExit(f"the pieces of {name} failed:\n{done.stdout[-2000:]}\n{done.stderr[-3000:]}")
    return made


OUTFITS = ("clothes", "leather_armor")
# (the outfits only the kit's own heads wear, the goblins', trolls', giants' and skeletons': not rebuilt round the Meshy heads' necks)
NOT_MESHY = ("rags", "loincloth", "bones")


def outfit_styles(name, kind=None):
    """Every outfit the kit has for a head's build and sex (kit.OUTFIT_ONLY, ONLY_AVERAGE), less NOT_MESHY."""
    m = MESHY[name]
    build = m["build"] + (f"_{kind}" if kind else "")
    out = []
    for st in kit.OUTFIT_NAMES:
        builds, sexes = kit.OUTFIT_ONLY.get(st, (None, None))
        if st in NOT_MESHY or (builds and kit.family(build) not in builds) or (sexes and m.get("female", False) not in sexes) or (kind and st in kit.ONLY_AVERAGE):
            continue
        out.append(st)
    return out


def build_outfits(name, out, styles=OUTFITS, kind=None):
    """The outfits of the head's build again (the pilot's): their collar round this head's neck (`neckw`) and, with `forms`, limbs that are
    no tubes; smoothed and shaded as build.py does (against the new plain head)."""
    m = MESHY[name]
    fig = F.Figure(build_of(name, kind))
    t = kit.tag(m["build"] + (f"_{kind}" if kind else ""), m.get("female", False))
    ctx = f"{out}/.meshy/{name}_plain.glb"
    if not os.path.exists(ctx):
        ctx = f"{out}/models/{name}.glb"
    jobs = []
    for st in styles:
        path = f"{out}/models/kit_{st}_{t}.glb"
        fig.outfit(st).export(path, check=False)
        jobs.append(dict(file=path, mode="body", head="", scale=float(F.R / F.R0), faces=8000, context=[ctx]))
    jp = f"{out}/.meshy/{name}_outfits.json"
    json.dump(jobs, open(jp, "w"))
    done = subprocess.run([blender(), "-b", "--factory-startup", "-P", f"{HERE}/smooth.py", "--", jp], capture_output=True, text=True)
    made = {}
    for line in done.stdout.splitlines():
        if line.startswith("SMOOTHED "):
            _, f, how, *_ = line.split()
            v, tr = kitlib.pack(f) if how != "voxel" else (0, 0)
            made[os.path.basename(f)[:-4]] = dict(shape=how, vertices=v, triangles=tr, kb=os.path.getsize(f) // 1024)
            print(f"  {os.path.basename(f)}: {how}, {v} vertices, {tr} triangles", flush=True)
    if len(made) != len(jobs):
        raise SystemExit(f"smoothing the outfits of {name} failed:\n{done.stderr[-3000:]}")
    return made


if __name__ == "__main__":
    args = sys.argv[1:]
    out = args[args.index("--out") + 1]
    names = [a for k, a in enumerate(args) if not a.startswith("--") and args[k - 1] not in ("--out", "--kind", "--only")] or list(MESHY)
    for nm in names:
        if "--outfits-only" in args:
            kind = args[args.index("--kind") + 1] if "--kind" in args else None
            kind = None if kind == "average" else kind
            json.dump(build_outfits(nm, out, outfit_styles(nm, kind) if "--all-outfits" in args else OUTFITS, kind=kind), open(f"{out}/.meshy/{nm}_outfits_info{'_' + kind if kind else ''}.json", "w"), indent=1)
            continue
        if "--new-pieces" in args:
            only = args[args.index("--only") + 1].split(",") if "--only" in args else None
            json.dump(build_new_pieces(nm, out, only), open(f"{out}/.meshy/{nm}_newpieces_info.json", "w"), indent=1)
            continue
        info = build_head(nm, out) if "--pieces-only" not in args else json.load(open(f"{out}/.meshy/{nm}_info.json"))
        if "--head-only" not in args:
            only = args[args.index("--only") + 1].split(",") if "--only" in args else None
            json.dump(build_pieces(nm, out, info, [piece_id(nm, *o.split(":")) for o in only] if only else None), open(f"{out}/.meshy/{nm}_pieces_info.json", "w"), indent=1)
        if "--outfits" in args:
            kind = args[args.index("--kind") + 1] if "--kind" in args else None
            json.dump(build_outfits(nm, out, kind=kind), open(f"{out}/.meshy/{nm}_outfits_info{'_' + kind if kind else ''}.json", "w"), indent=1)
