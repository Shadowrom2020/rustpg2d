"""The study's page: python3 page.py -> $STUDY_OUT/study.html (the sheets, a sentence each, the numbers)."""
import html
import json
import os
import subprocess
import sys

import study as ST

OUT = ST.OUT
HERE = os.path.dirname(os.path.abspath(__file__))


def img(name, text):
    p = f"sheets/{name}.png"
    if not os.path.exists(f"{OUT}/{p}"):
        return ""
    return f'<h3>{html.escape(name)}</h3>\n<p>{html.escape(text)}</p>\n<p><a href="{p}"><img src="{p}" alt="{html.escape(name)}"></a></p>\n'


def table(head, rows):
    out = "<table><tr>" + "".join(f"<th>{html.escape(str(h))}</th>" for h in head) + "</tr>\n"
    for r in rows:
        out += "<tr>" + "".join(f"<td>{html.escape(str(c))}</td>" for c in r) + "</tr>\n"
    return out + "</table>\n"


def kit_section():
    """The kit (phase A of the rebuild): the whole kit built with the light route, not applied."""
    p = f"{OUT}/kitbuild_stats.json"
    if not os.path.exists(p):
        return ""
    k = json.load(open(p))
    nums = table(["", "today's kit (the starter library)", "the kit built with the light route"], [
        ["files", k["today"]["files"], k["new"]["files"]], ["bytes", f"{k['today']['mb']} MB", f"{k['new']['mb']} MB"],
        ["the bodies (outfits)", f"{k['today']['outfits']} files, {k['today']['outfits_mb']} MB", f"{k['new']['outfits']} files, {k['new']['outfits_mb']} MB"],
        ["an outfit's triangles: largest / typical (median)", f"{k['today']['tri_max']} / {k['today']['tri_typ']}", f"{k['new']['tri_max']} / {k['new']['tri_typ']}"],
        ["an outfit's file: largest / typical", f"{k['today']['kb_max']} / {k['today']['kb_typ']} KB", f"{k['new']['kb_max']} / {k['new']['kb_typ']} KB"],
        ["the whole build", "-", k["new"]["build"]]])
    measures = table(["the standard build (bare, the round-2 way: 90 % of the vertices round the bone)", "upper arm", "forearm", "thigh", "calf"],
                     [[r[0]] + r[1:] for r in k.get("limbs", [])])
    busts = table(["figure (standard build)", "chest front / bust apex: height", "share of the stature"], k.get("busts", []))
    return f"""<h2>The kit (phase A of the rebuild): every body and outfit on the light route</h2>
<p>The maintainer's choices (2026-12-08) built into the kit itself: <code>scripts/art/kit/lowpoly.py</code> is part of the kit's sources, and
<code>build.py</code> builds every outfit of every build on it (the bodies: clothes, leather, mail, plate, robe, the aprons, the dress, the tabard,
the doublet; 16 builds by two sexes), round the Meshy heads' necks, its shade baked by Blender (<code>lowpoly_ao.py</code>). Low-poly, shoulder B with
the standard build a little sturdier, four fingers, the fist closed to a slit, the bust and the chest at the reference's heights for both sexes (a
dwarf's, a halfling's and a half-orc's between their own crotch and neck). Built into <code>target/kit-body-study/kitbuild/</code>; nothing is
applied to the starter library or the example. Still voxels (smoothed as before): the gear, the creatures, the voxel heads' hair and headwear,
the rags, the loincloth, the bones, the cloaks and wings; the Meshy heads and their hair, beards and headwear are today's files.</p>
{nums}
{measures}
{busts}
{img("k_races_bare", "Every race and sex at the standard build, bare (the study's underclothes), front and three-quarter.")}
{img("k_races_clothes", "The same in clothes (the kit's clothes of each build).")}
{img("k_builds_human", "Humans in every build: slight, standard, sturdy and broad, men and women.")}
{img("k_builds_dwarf", "Dwarves in every build.")}
{img("k_builds_halfling", "Halflings in every build.")}
{img("k_outfits_men", "Every outfit on the standard man: at rest, in the hammer's blow, from behind.")}
{img("k_outfits_women", "Every outfit on the standard woman.")}
{img("k_fist", "The closed fist: empty, the hole a slit; and round a dagger's, a hammer's and a staff's handle where the engine puts it (the thicker handles sink a little into the fingers).")}
{img("k_held", "Items in the hand as the engine places them, close: the grip line is unchanged.")}
{img("k_game", "At the game's size (the engine's model_sheet), today's kit and the light route's for six figures: idle, walk, craft, an attack, sit and die.")}
"""


def main():
    r = json.load(open(f"{OUT}/routes/routes.json"))
    t, v, li = r["today"], r["voxel"], r["light"]
    routes = table(["", "today's route (today's body)", "voxel route (the light body voxelised, smoothed as today)", "light route (the light body)"], [
        ["triangles in the file", t["file"]["triangles"], v["file"]["triangles"], li["file"]["triangles"]],
        ["vertices in the file", t["file"]["vertices"], v["file"]["vertices"], li["file"]["vertices"]],
        ["file size", f"{t['file']['bytes'] // 1024} KB", f"{v['file']['bytes'] // 1024} KB", f"{li['file']['bytes'] // 1024} KB"],
        ["first stage (Python)", f"voxels: {t['voxels']['seconds']} s, {t['voxels']['peak_mb']} MB, {t['voxels']['triangles']} triangles",
         f"voxelising: {v['voxels']['seconds']} s, {v['voxels']['peak_mb']} MB, {v['voxels']['cells']} cells, {v['voxels']['triangles']} triangles",
         f"the mesh: {li['build']['seconds']} s, {li['build']['peak_mb']} MB"],
        ["Blender stage", f"smooth.py: {t['smooth']['seconds']} s, peak {t['smooth']['peak_mb']} MB", f"smooth.py: {v['smooth']['seconds']} s, peak {v['smooth']['peak_mb']} MB",
         f"the shade only (ao_bl.py): {li['shade']['seconds']} s, peak {li['shade']['peak_mb']} MB"],
        ["the build's peak memory", f"{max(t['smooth']['peak_mb'], t['voxels']['peak_mb'])} MB", f"{max(v['smooth']['peak_mb'], v['voxels']['peak_mb'])} MB",
         f"{max(li['shade']['peak_mb'], li['build']['peak_mb'])} MB"],
        ["the build's time", f"{round(t['voxels']['seconds'] + t['smooth']['seconds'], 1)} s", f"{round(v['voxels']['seconds'] + v['smooth']['seconds'], 1)} s",
         f"{round(li['build']['seconds'] + li['shade']['seconds'], 1)} s"]])
    p = json.load(open(f"{OUT}/proportions.json"))
    prop = table(["figure", "chest front / bust apex as a share of the stature"], [[f"{who}: {k}", x] for who, d in p.items() for k, x in d.items()])
    meas = subprocess.run([sys.executable, f"{HERE}/measure_today.py"], capture_output=True, text=True).stdout.strip().splitlines()
    mrows = [ln.split() for ln in meas[1:]]
    measured = table(["build", "sex", "stature m", "head m", "heads tall", "apex: heads from the crown", "apex share", "chin to apex, heads", "crotch share", "knee share"], mrows)
    refs = table(["landmark", "men", "women"], [[k, __import__("lowpoly").REF["m"].get(k, "-"), __import__("lowpoly").REF["f"].get(k, "-")]
                                                for k in ("notch", "chest", "apex", "pec_low", "fold", "ribs", "waist", "belt", "crotch")])
    r2_numbers = "<p>Measured on the files (widths at 90 % of the vertices round the bone, metres; the standard man bare):</p>\n" + table(
        ["", "today (its shirt)", "round 1", "round 2", "round 2, broad"], [
            ["upper arm, the middle", .144, .110, .120, .167], ["forearm, a third below the elbow (widest)", .119, .083, .105, .155],
            ["wrist", .095, .056, .057, .068], ["calf, widest", .145, .117, .137, .174],
            ["triangles (in the shirt)", 16000, 10288, 12544, 12544], ["file (in the shirt)", "563 KB", "271 KB", "324 KB", "324 KB"]]) + table(
        ["the hand (round 2)", "the man", "the woman"], [["wrist to fingertip, stretched out", "0.193 m", "0.179 m"], ["the head's height (crown to chin)", "0.260 m", "0.247 m"],
                                                         ["hand to head", "0.74", "0.73"]])
    kit = kit_section()
    doc = f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>Kit bodies: the 0.41 look study</title>
<style>body{{font:15px/1.5 sans-serif;max-width:1700px;margin:2em auto;padding:0 1em;color:#222}} img{{max-width:100%;border:1px solid #bbb}}
table{{border-collapse:collapse;margin:1em 0}} td,th{{border:1px solid #bbb;padding:3px 8px;text-align:left;vertical-align:top}} th{{background:#eee}}</style></head><body>
<h1>Kit bodies: the 0.41 look study</h1>
<p>Two roadmap items as one study: <em>Kit body refinements</em> and <em>Bodies remodelled from a proper reference</em>. Nothing here is applied to the kit,
the example or the starter library. The heads are today's Meshy heads with their hair; the light bodies are built by <code>scripts/art/kit/lowpoly.py</code>.
Close-ups are Blender renders of the posed files (the shared clips fitted as the engine fits them); the sheets "at the game's size" are drawn by the engine's
<code>model_sheet</code>.</p>

{kit}
<h2>Round 2</h2>
<p>On the light route, variant B only, after the first look: the hands remodelled (two kinds), the arms and legs given their swell by build
and the broad build made broad, B's shoulders squarer, the dark fold at the back of the raised armpit gone, the robe's skirt weighted to the
legs, the women's shirt belted at the waist. Round 1's files are kept beside round 2's.</p>
{r2_numbers}
{img("r2_hands_bare", "The hands close from four sides: today, round 1, and round 2's two kinds (four fingers; the index with the other three as one grooved block), empty and round a handle where the engine puts one. Empty, the fist shows the handle's hole end on: the hand has no finger bones, so one shape both rests and grips.")}
{img("r2_hands_plate_women", "The two kinds in gauntlets, and the woman's hands round a handle.")}
{img("r2_hands_game", "The hands at the game's size (shown at twice its pixels): idle and the hammer.")}
{img("r2_B_men_bare", "B of round 1 beside B of round 2, the standard and the broad man, bare, five poses: the limbs' swell, the broad build, the hands.")}
{img("r2_B_men_shirt", "The same in the shirt.")}
{img("r2_B_women_bare", "The women, bare.")}
{img("r2_B_women_shirt", "The women in the shirt: now belted at the waist.")}
{img("r2_close_men_bare", "Close: the squarer shoulder of round 2, and the raised arm from behind (round 1's dark fold at the back of the armpit is gone).")}
{img("r2_close_women_bare", "Close, the women.")}
{img("r2_game_men_bare", "At the game's size: today, then round 1 and round 2, standard and broad.")}
{img("r2_game_men_shirt", "At the game's size, in the shirt.")}
{img("r2_game_women_bare", "At the game's size, the women.")}
{img("r2_game_women_shirt", "At the game's size, the women in the shirt.")}
{img("r2_robe", "The robe on round 2's B: the skirt's lower half follows the legs (also at the front and the back); a knee still shows through in the deepest part of the hammer's blow.")}

<h2>Round 1</h2>
<h2>1. Shoulders, arms, hands</h2>
<p>Variants: <b>A soft</b> (small deltoid cap, mitten hand), <b>B defined</b> (deltoid cap, collarbones, the armpit, a tapering arm, an open hand),
<b>C athletic</b> (a larger cap, shoulder blades, a stronger taper, a gripping hand). All keep the rig and the grip line: no new bones.</p>
{img("1_shoulders_men_bare", "The standard man bare (today has no bare body: its shirt) in five poses: look at the cap of the shoulder and the armpit with the arms raised, and the elbow in the hammer swing.")}
{img("1_shoulders_women_bare", "The same for the standard woman.")}
{img("1_shoulders_close_men_bare", "Close: the cap, the collarbone and the armpit from the front, the side and behind, raised and with the arms out.")}
{img("1_shoulders_close_women_bare", "Close, the woman.")}
{img("1_shoulders_men_shirt", "In the shirt: the sleeve follows the cap.")}
{img("1_shoulders_women_shirt", "In the shirt, the woman.")}
{img("1_shoulders_men_plate", "In plate: the pauldrons sit on the cap and follow it.")}
{img("1_shoulders_women_plate", "In plate, the woman.")}
{img("1_shoulders_men_robe", "In a robe: wide sleeves and a skirt over the legs.")}
{img("1_shoulders_women_robe", "In a robe, the woman.")}
{img("1_builds_men_bare", "Slight, standard and broad, at rest and raised: the variants on each build.")}
{img("1_builds_women_bare", "The builds, the woman: a broad woman gains about half of what a broad man gains.")}
{img("1_builds_men_shirt", "The builds in the shirt.")}
{img("1_builds_women_shirt", "The builds in the shirt, the woman.")}
{img("1_hands_bare", "The hands close: today's, then mitten, open and grip, empty and round a handle where the engine puts one (the grip line along the thumb).")}
{img("1_hands_plate", "The hands in gauntlets.")}
{img("1_game_men_shirt", "At the game's size: idle, walk and the hammer (craft), facing the camera and from the side. Do the variants still differ here?")}
{img("1_game_women_shirt", "At the game's size, the woman.")}
{img("1_game_men_plate", "At the game's size in plate.")}
{img("1_game_women_plate", "At the game's size in plate, the woman.")}

<h2>2. Low-poly against voxel</h2>
<p>One body and one outfit (the standard man in his shirt) three ways: today's kit file as it is built; the light body of variant B voxelised on the kit's
grain (0.045 / 4 m) and smoothed by <code>smooth.py</code> exactly as today's outfits (so the same shape through today's route); and the light body written
directly. Every Blender run went through the 8 GB wrapper; the peaks are the processes' largest resident sizes.</p>
{routes}
{img("2_routes_bends", "Where it bends: the raised shoulder, the elbow (reaching, the hammer up), the knee (sitting, the blow). Look at the belt and the cuffs of the voxel route, and at the edges at the shoulder.")}
{img("2_routes_game", "The three at the game's size.")}

<h2>3. Proportions from the reference</h2>
<p>The reference's landmarks as shares of the standing height (an artists' adult canon of about 7.5 heads; the roadmap has no table of its own, these were written for the study).
The kit's Meshy heads stay as they are, so the figures stay about 6.8 to 6.9 heads tall; the landmarks are placed by stature.</p>
{refs}
{img("3_proportions_women", "Blue: the reference's landmarks; red: the bust's apex as measured on each file. Today's apex lies under the reference's line (the complaint: the breasts sit too low); the light body with today's heights shows the same, the remodelled one meets it.")}
{img("3_proportions_men", "The same for men: today's chest front measures higher than the reference (its fullest part is the upper chest at the armpit); the remodelled one has the chest at the reference's height.")}
<h3>Measured: the chest's front on each sheet's figure</h3>
{prop}
<h3>Measured: today's kit, every build (scripts/art/kit/bodystudy/measure_today.py)</h3>
{measured}
</body></html>
"""
    open(f"{OUT}/study.html", "w").write(doc)
    print("wrote", f"{OUT}/study.html")


if __name__ == "__main__":
    main()
