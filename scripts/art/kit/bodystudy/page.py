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


def kit4_section():
    """The kit's fourth pass (phase A4): gear, cloaks, wings and bones on the light route; the tail, the loincloth, the robes' dark patch."""
    p = f"{OUT}/kitbuild_stats4.json"
    if not os.path.exists(p):
        return ""
    k = json.load(open(p))
    t, n = k["today"], k["new"]
    kinds = sorted(set(t) | set(n))
    cell = lambda d: "-" if not d else f"{d['files']} files, {d['mb']} MB; {d['typ']:,} / {d['max']:,}"   # noqa: E731
    nums = table(["kind (triangles a file: typical / largest)", "today's kit (the starter library)", "the fourth pass"],
                 [[kk, cell(t.get(kk)), cell(n.get(kk))] for kk in kinds] + [["all", f"{k['today_total']['files']} files, {k['today_total']['mb']} MB",
                                                                             f"{k['new_total']['files']} files, {k['new_total']['mb']} MB"], ["the build", "-", k["build"]]])
    notes = """<p>Built into <code>target/kit-body-study/kitbuild/</code> from the committed sources; nothing applied. The third pass's files are kept in
<code>kitbuild_a3/</code> for the comparisons.</p>
<p><b>Gear (all 661 files, every kind):</b> <code>lightgear.py</code> makes each item's voxels a smooth surface (surface nets, then Taubin smoothing
that keeps thin parts) and replaces what is held with a round handle on the grip line: 3 cm across, 3.5 cm for shafts of 1.2 m and more (spears,
staffs, polearms, hoes). Blades are lofted with a fuller and a point; the shield's board stands 4 cm off a leather hand bar. The longest side, the
grip point and the grip line are each item's as before, so the definitions (grip, scale, hold) are untouched; none needed a change to look right.
Colours and colour names are kept (one primitive per colour). <b>Weak:</b> rings and other tiny jewellery keep a crinkled look; the sickle's blade
keeps the voxels' wave; wands' shafts came out thinner than today's; the crossbows and the hand crossbow are still held round their stock (no slim
grip in their shape); the rods are held in their flanged head, as today (a grip change in their definitions would fix that, not made).
<b>Item icons:</b> the icons on the nine sheets rendered from the models (icons_weapons, icons_gear, icons_magic, icons_armour, icons_jewellery,
icons_potions, icons_books, icons_food, icons_world: 537 items) would change if drawn again from the new models; none was redrawn.</p>
<p><b>Cloaks, wings and bones</b> are modelled on the body (<code>lowpoly.py</code> pieces): the cloak lies on the upper back clear of plate,
hangs straight below and widens to mid-calf, inside the arms; tieflings and dragonborn wear cloaks of their own split for the tail
(<code>kit_cloak_&lt;head&gt;_&lt;kind&gt;</code>). The wings sit on the spine bones as today. Bones: spine, ribs, collarbones, pelvis, limbs with
knobs. <b>Weak:</b> the cloak is narrower than today's mantle (it doesn't cover the shoulders' caps, so it never cuts them); in the blow the wings pass
the head as today's do; a shield is shown in the hand, not slung on the back (the study renderer has no back hold).</p>
<p><b>The dragonborn's tail</b> reaches about a quarter further (its path 12 % longer and a pointed tip added), tapering to a point: 15.6 px behind the
figure's centre at rest at the game's size (the third pass's 12.9 px; a tile is 32), its lowest point about 15 px above the ground at rest.
<b>The loincloth</b> is a belt with a front and a back flap, the hips bare at the sides. <b>The dark patch on robes:</b> the legs under robes and dresses
were in the dark cloth from the knee down; where a leg came out of the skirt (walking from behind, the blow) it showed as a dark patch. They are now
in the robe's own colour. The baked shade wasn't the cause (it shows without it too); the fold of the skirt between the legs in the hammer's blow
stays a little darker (its shape).</p>
<p><b>Still not light:</b> the 58 creatures, the nine voxel heads (fiend, giant, goblin, goblin scout, imp, kobold, skeleton, skeleton f, troll)
and their 24 hair, beard and headwear files (<code>kit_hair_*_8/_10</code>, beards, hats, helmet, hood): those pieces were not done in this pass.</p>"""
    sheets = sorted(f[:-4] for f in os.listdir(f"{OUT}/sheets") if f.startswith("k4_") and f.endswith(".png") and not f.endswith((".new.png", ".diff.png")))
    say = dict(k4_attacks="The blow with each weapon at the game's size (drawn 3x) and close, today's above the new.",
               k4_bones="The skeleton's bones and a bone devil's wings.", k4_tail="The dragonborn's tail close: the third pass's above the new.",
               k4_tail_game="The tail at the game's size (model_sheet).")
    imgs = "".join(img(s_, say.get(s_, {"k4_gear": "Held items in the fist, today's beside the new.", "k4_cloaks": "Cloaks and wings from behind.",
                                          "k4_loincloth": "The loincloth on the figures that wear it.", "k4_robes": "Robes and dresses on the tailed heads in walk, the blow and sitting."}
                                         .get(s_.rsplit("_", 1)[0], ""))) for s_ in sheets)
    return f"""<h2>The kit, fourth pass</h2>
{notes}
{nums}
{imgs}
"""


def kit3_section():
    """The kit's third pass (phase A3): every Meshy head's own outfits, gnomes, tails, rags and loincloths; built again, not applied."""
    p = f"{OUT}/kitbuild_stats3.json"
    if not os.path.exists(p):
        return ""
    k = json.load(open(p))
    t, n = k["today"], k["new"]
    kinds = sorted(set(t) | set(n))
    cell = lambda d: "-" if not d else f"{d['files']} files, {d['mb']} MB; {d['typ']:,} / {d['max']:,}"   # noqa: E731
    nums = table(["kind (triangles a file: typical / largest)", "today's kit (the starter library)", "the third pass"],
                 [[kk, cell(t.get(kk)), cell(n.get(kk))] for kk in kinds] + [["all", f"{k['today_total']['files']} files, {k['today_total']['mb']} MB",
                                                                             f"{k['new_total']['files']} files, {k['new_total']['mb']} MB"], ["the build", "-", k["build"]]])
    cr = json.load(open(f"{OUT}/creatures_today.json")) if os.path.exists(f"{OUT}/creatures_today.json") else []
    creatures = table(["creature file", "triangles today", "models made from it", "library characters", "models"], cr)
    return f"""<h2>The kit, third pass</h2>
<p>Built into <code>target/kit-body-study/kitbuild/</code> from the committed sources; nothing applied.
<b>A neck join per head:</b> each of the 18 Meshy heads wears outfits built round its own neck, in all four builds
(<code>kit_&lt;style&gt;_&lt;head&gt;_&lt;kind&gt;</code>, 823 files with the voxel heads' ones); elves, half-elves, tieflings, gnomes and dragonborn no
longer borrow their family's. New ids only, picked by the engine as today (an outfit part of the style that fits the figure); the voxel heads
(goblins, trolls, skeletons, giants, fiends, imps, kobolds) keep the outfits by build and sex, built only where one of them wears it.
<b>Gnomes</b> have a body of their own on the small family's skeleton: 12 % narrower, 10 % shallower, limbs 14 % thinner than a halfling's.
<b>Tails</b> are back on tieflings and dragonborn, both sexes, every build and outfit: on the Hips bone as before, back, down and trailing
behind (sitting, it doesn't go through the seat), a tiefling's slim with a dark spade, a dragonborn's thick; through skirts and armour's plates as
through a slit. <b>Rags and loincloths</b> are light outfits (bones stays voxel: the skeletons' own). <b>The thumb</b> is subdivided again and the
<b>plate faulds</b> stand clear of the thighs. <b>Not done in this pass:</b> the gear on the light route, the cloaks and wings, the bones, and the
voxel heads' hair and headwear.</p>
{nums}
{img("k3_gnomes_men", "Gnomes beside halflings, every build: men.")}
{img("k3_gnomes_women", "Gnomes beside halflings, every build: women.")}
{img("k3_necks_a", "The neck joins close, the first nine heads: bare, in mail (its collar), in clothes (the open neckline).")}
{img("k3_necks_b", "The neck joins, the other nine heads.")}
{img("k3_tails_tiefling", "Tieflings' tails, both sexes: bare, clothes, robe, plate; at rest, walking, sitting.")}
{img("k3_tails_dragonborn", "Dragonborn's tails.")}
{img("k3_tails_game", "Tails at the game's size, from behind and from the front.")}
{img("k3_pieces", "Rags and loincloths on their figures: on Meshy heads and on the voxel heads.")}
{img("k3_game_a", "At the game's size: today's and the third pass's figures.")}
{img("k3_game_b", "At the game's size, the other three.")}
<p>The creatures (not in this pass): their files today, the models made from each and how many library characters use them.</p>
{creatures}
"""


def kit2_section():
    """The kit's second pass (phase A2): skirts, fewer triangles, small fixes; built again, not applied."""
    p = f"{OUT}/kitbuild_stats2.json"
    if not os.path.exists(p):
        return ""
    k = json.load(open(p))
    t, a, b = k["today"], k["a"], k["b"]
    nums = table(["", "today's kit (the starter library)", "phase A", "the second pass"], [
        ["an outfit's triangles: typical (median)", t["tri_typ"], a["tri_typ"], b["tri_typ"]],
        ["an outfit's triangles: largest", t["tri_max"], f"{a['tri_max']} ({a['tri_max_file']})", f"{b['tri_max']} ({b['tri_max_file']})"],
        ["an outfit's file: largest / typical", f"{t['kb_max']} / {t['kb_typ']} KB", f"{a['kb_max']} / {a['kb_typ']} KB", f"{b['kb_max']} / {b['kb_typ']} KB"],
        ["the 304 outfits", f"{t['outfits_mb']} MB", f"{a['outfits_mb']} MB", f"{b['outfits_mb']} MB"],
        ["all the kit's files", f"{t['files']} files, {t['mb']} MB", f"{a['files']} files, {a['mb']} MB", f"{b['files']} files, {b['mb']} MB"],
        ["the build", "-", a["build"].split(" (")[0], b["build"]]])
    styles = table(["outfit: triangles over its 32 builds (16 for the dress)", "phase A: least / median / most", "second pass: least / median / most"],
                   [[s.replace("_", " "), " / ".join(map(str, a["by_style"][s])), " / ".join(map(str, b["by_style"][s]))] for s in b["by_style"]])
    return f"""<h2>The kit, second pass</h2>
<p>Three changes after looking at phase A, built again into <code>target/kit-body-study/kitbuild/</code> (from the committed <code>lowpoly.py</code>, so the
files' <code>light_from</code> matches the sources; nothing applied). <b>Skirts</b> (the robe, the dress): the hem flares to about 1.4 times the hips at
rest instead of a bell, and the skirt folds with the legs: above the knee its points follow the thighs, below it the shins, its front more than its
back, so sitting it lies over the lap and hangs before the shins, crouching it follows the bent legs, lying it lies along them; the patch of thigh under
the belt in the blow is gone: the skirt's top follows the spine as the body under it does, and under a long skirt the hips and thighs are drawn in a
little (hidden there). Still showing: a small patch of the seat on the sturdy dwarf woman sitting, seen from behind, and the shins' backs under the
hem in the blow (the robe's and dress's own cloth colour, so only the shade tells). <b>Triangles</b>: the fingers, buckles, buttons, the strap and the aprons' and tabard's panels are modelled as drawn and
no longer subdivided; the palm, the pauldrons' domes and the robe's sleeves have eight sides; the plain rings of the limbs where nothing bends or a
hem's rings already stand (the upper arm's middle, the thigh's lower middle) and two of the foot's are gone. The loops at the shoulder, elbow, knee,
wrist and hem stay, and the shoulder holds close up. The hand pays: unsubdivided, the thumb is angular and the fingers' ends blocky close up (not at the
game's size). Subdividing the thumb alone costs 544 triangles a figure (the typical figure 8,268, the largest 9,664) and gives back its round shape;
all the fingers 3,872 (typical 11,600). The body under clothes is not cut away: a skirt or tabard parts in a stride and in the blow, and its
hidden faces are a small share (the legs under a robe about 1,700). <b>Small</b>: mail's shoulders are a
plain piece of darker mail over the cap (no domes), the leather armour's strap runs straight from the hip to the far shoulder and is a little wider,
and the palm and the forearm's end share their normals at the wrist.</p>
{nums}
{styles}
{img("k2_triangles_men", "Phase A (about 14,000 triangles) beside the second pass, close: the standard man in clothes, plate and robe; at rest, an arm raised, the blow, the shoulder and the hand.")}
{img("k2_triangles_women", "The same for the standard woman.")}
{img("k2_skirts", "Long skirts close: phase A's above, the second pass's below; standing, walking, the blow from the side, crafting, sitting (three views), lying dead.")}
{img("k2_parts", "The small things: mail's shoulders on a dwarf and a man, the strap on a half-orc, the wrist (outside and inside); phase A above each.")}
{img("k2_game_a", "At the game's size (the engine's model_sheet): today's, phase A's and the second pass's figures (the man in clothes, the woman in a robe, the broad dwarf in plate).")}
{img("k2_game_b", "The same for the halfling woman in a dress, the half-orc in leather and the guard in his own outfit.")}
"""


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
    kit = kit4_section() + kit3_section() + kit2_section() + kit_section()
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
