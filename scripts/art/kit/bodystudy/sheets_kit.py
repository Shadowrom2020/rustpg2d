"""The kit's pictures (the light route in the kit, phase A): k_*.png from a build of the whole kit (build.py --out $STUDY_OUT/kitbuild).
python3 sheets_kit.py [NAME…]"""
import json
import os
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw

import gamesize as G
import glbmesh
import posekit as pk
import sheet as S
import sheets as SH
import study as ST
import views as V

OUT = ST.OUT
KB = f"{OUT}/kitbuild"
M = f"{KB}/models"
LIB = ST.LIB
SHEETS = SH.SHEETS
ST.MODELS = f"{OUT}/models/k"            # (the bare bodies drawn here: built again from today's lowpoly.py)
DEFS = {d["id"]: d for d in json.load(open(f"{KB}/kit.json"))}
TODAY = {d["id"]: d for d in json.load(open(f"{OUT}/kit.today.json"))} if os.path.exists(f"{OUT}/kit.today.json") else {}
RACES = [("human", "hero", "heroine"), ("elf", "elf", "elf_f"), ("half-elf", "halfelf", "halfelf_f"), ("dwarf", "dwarf", "dwarf_f"), ("halfling", "halfling", "halfling_f"),
         ("gnome", "gnome", "gnome_f"), ("half-orc", "orc", "orc_f"), ("tiefling", "tiefling", "tiefling_f"), ("dragonborn", "dragonborn", "dragonborn_f")]
REP = dict(medium=("hero", "heroine"), dwarf=("dwarf", "dwarf_f"), small=("halfling", "halfling_f"), large=("orc", "orc_f"))
KINDS = ["medium", "slim", "sturdy", "muscular"]
STYLES = ["clothes", "leather_armor", "chain_mail", "plate_armor", "robe", "apron", "smith_apron", "dress", "tabard", "doublet"]


def outfit_of(fid):
    return next(p for p in DEFS[fid]["parts"] if DEFS.get(p, {}).get("part", {}).get("slot") == "outfit")


def tag_of(fid):
    return outfit_of(fid).split("_", 2)[2] if outfit_of(fid).count("_") >= 2 else None


def files(fid, outfit=None, root=M, cloak=False):
    """A figure's files: its head file, its pieces (hair, beard, headwear), its outfit (`outfit` a style, or a file, or the figure's own)."""
    d = DEFS[fid]
    own = outfit_of(fid)
    t = own[len("kit_") + len(DEFS[own]["part"]["style"]) + 1:]
    out = [f"{root}/{os.path.basename(d['file'])}"]
    for p in d["parts"]:
        slot = DEFS.get(p, {}).get("part", {}).get("slot")
        if slot == "outfit":
            if outfit and outfit.endswith(".glb"):
                out.append(outfit)
            else:
                out.append(f"{root}/kit_{outfit or DEFS[p]['part']['style']}_{t}.glb")
        elif slot == "cloak" and not cloak:
            continue
        else:
            out.append(f"{root}/{p}.glb")
    return out


def stand(fid):
    return DEFS[fid].get("stand", 1.75)


def bare(fid):
    """The bare body (the study's underclothes) of a figure's build, with its shade: the light route's `bare`, round its own Meshy head
    (or its family's representative head for the outfits by build and sex)."""
    import kit as K
    own = outfit_of(fid)
    head = os.path.basename(DEFS[fid]["file"])[:-4]
    if head in K.MESHY_HEADS:
        kind = own.rsplit("_", 1)[1]
    else:
        t = tag_of(fid)
        fam = next(f for f in REP if t.startswith(f))
        kind, head = t[len(fam) + 1:-2] or "medium", REP[fam][t.endswith("_f")]
    sp = ST.spec(head, kind, "B", "bare")
    return ST.build_light([sp])[sp][0]


# ---------------------------------------------------------------- held items (as render/model.rs places them)
def item_spec(file):
    """An item's model spec from the starter library's items (file, grip, axis, size, front, hold)."""
    import re
    s = open(f"{pk.REPO}/assets/starter_library/defs/items.ron").read()
    m = re.search(r'model: Some\(\(\s*file: "models/%s\.glb",(.*?)\)\),' % re.escape(file), s, re.S)
    body = m.group(1)

    def vec(name, default):
        g = re.search(name + r": \(([^)]*)\)", body)
        return [float(x) for x in g.group(1).split(",")] if g else default
    size = float(re.search(r"size: ([0-9.]+)", body).group(1))
    hold = re.search(r"hold: (\w+)", body)
    return dict(file=file, grip=vec("grip", [0, 0, 0]), axis=vec("axis", [0, 1, 0]), front=vec("front", [0, 0, 0]), size=size, hold=hold.group(1) if hold else "Grip")


def _frame(a, f):
    a = a / np.linalg.norm(a)
    f = f - a * np.dot(f, a)
    f = f / np.linalg.norm(f)
    return np.c_[a, f, np.cross(a, f)]


def held(fig, pose, t, st, spec, hand="Right", height_px=None, root=None):
    """The item's triangles in the pose (P, T, C), as the engine puts it in `hand`."""
    rest = fig.sk.world()
    sk = fig.skeleton(pose, t)
    world = sk.world()
    hn, fn = f"{hand}Hand", f"{hand}ForeArm"
    r0 = rest[fig.sk.idx[hn]][:3, :3]
    along0 = rest[fig.sk.idx[hn]][:3, 3] - rest[fig.sk.idx[fn]][:3, 3]
    along0 /= np.linalg.norm(along0)
    axes = [np.array(a, float) for a in ([1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1])]
    across = [a for a in axes if abs(np.dot(r0 @ a / np.linalg.norm(r0 @ a), along0)) < .7]
    thumb_l = max(across, key=lambda a: (r0 @ a / np.linalg.norm(r0 @ a))[2])
    m = world[sk.idx[hn]]
    wrist, elbow = m[:3, 3], world[sk.idx[fn]][:3, 3]
    along = (wrist - elbow) / np.linalg.norm(wrist - elbow)
    grip = wrist + along * (.07 * st / 1.7)
    thumb = m[:3, :3] @ thumb_l
    thumb /= np.linalg.norm(thumb)
    if spec["hold"] == "Grip":
        to_axis, to_front = (-thumb if np.dot(thumb, along) < -.5 else thumb), along
    elif spec["hold"] == "Upright":
        to_axis, to_front = (np.array([0, 2.0, 0]) + thumb), np.array([0, 0, 1.0])
    else:   # Strap
        out = np.array([grip[0], 0, grip[2]])
        out = out / max(np.linalg.norm(out), 1e-9)
        to_axis, to_front = np.array([0, 1.0, 0]), (np.array([0, 0, 1.0]) + out * .7)
    g = glbmesh.load(f"{root or LIB}/{spec['file']}.glb")
    P = g["P"]
    front = np.array(spec["front"], float)
    if not front.any():
        front = np.array([1.0, 0, 0])
    R = _frame(to_axis, to_front) @ _frame(np.array(spec["axis"], float), front).T
    px = height_px or round(40 * st / 1.70 * 2) / 2
    k = spec["size"] * st / px / max((P.max(0) - P.min(0)).max(), 1e-6)
    Q = grip + ((P - np.array(spec["grip"])) * k) @ R.T
    return Q, g["T"], g["C"]


def cell_with(fig, pose, t, out, st, items=(), **kw):
    c = V.cell(fig, pose, t, out, stand=st, **kw)
    for it in items:
        c["meshes"].append(held(fig, pose, t, st, it[0], it[1], root=it[2] if len(it) > 2 else None))
    return c


def grid_cells(rows, cols, size):
    """rows [(label, files, items)], cols [(pose, label, t, yaw, focus)] -> cell paths (rendered where missing)."""
    cells, names = [], []
    for label, fs, items in rows:
        fig, st, row = pk.Figure(fs), pk.stand_of(fs), []
        for pose, cl, t, yaw, focus in cols:
            p = f"{SH.CELLS}/k_{SH.key(fs, [os.path.getmtime(f) for f in fs], pose, t, yaw, focus, size, [i[0]['file'] + i[1] + (i[2] if len(i) > 2 else '') for i in items])}.png"
            if not os.path.exists(p):
                cells.append(cell_with(fig, pose, t, p, st, items, yaw=yaw, focus=focus, size=size, pitch=8 if focus is None else 6))
            row.append(p)
        names.append(row)
    S.render(cells, f"{OUT}/tmp")
    return names


def sheet(names, out, title, col_labels, row_labels, cell, label_w=110):
    os.makedirs(SHEETS, exist_ok=True)
    return S.compose(names, f"{SHEETS}/{out}", title=title, col_labels=col_labels, row_labels=row_labels, cell=cell, label_w=label_w)


# ---------------------------------------------------------------- the sheets
FRONT = ("rest", "front", 0.0, 0, None)
THREE = ("rest", "three-quarter", 0.0, 35, None)
BACK = ("rest", "back", 0.0, 180, None)
BLOW = ("Heavy_Hammer_Swing", "hammer: the blow", .8, 40, None)


def races(outfit):
    """Every race and sex at the standard build, front and three-quarter: bare (the light route's underclothes) or in its clothes."""
    names, labels = [], []
    for sex in (1, 2):
        rows = []
        for race in RACES:
            fid = race[sex]
            body = bare(fid) if outfit == "bare" else None
            rows.append((race[0], files(fid, body or "clothes"), ()))
        cs = grid_cells(rows, [FRONT, THREE], (200, 300))
        names += [[r[0] for r in cs], [r[1] for r in cs]]
        labels += [f"{'men' if sex == 1 else 'women'}:\nfront", f"{'men' if sex == 1 else 'women'}:\nthree-quarter"]
    return sheet(names, f"k_races_{outfit}.png", f"The kit: every race at the standard build, {'bare (underclothes)' if outfit == 'bare' else 'in clothes'}",
                 [r[0] for r in RACES], labels, (200, 300))


def builds(race):
    """A race's builds, both sexes: bare three-quarter, in clothes front and three-quarter."""
    r = next(x for x in RACES if x[0] == race)
    cols = []
    for sex in (1, 2):
        for kind in KINDS:
            cols.append(r[sex] if kind == "medium" else f"{r[sex]}_{kind}")
    rows_bare = [(f, files(f, bare(f)), ()) for f in cols]
    rows_cl = [(f, files(f, "clothes"), ()) for f in cols]
    a = grid_cells(rows_bare, [THREE], (210, 320))
    b = grid_cells(rows_cl, [FRONT, THREE], (210, 320))
    names = [[x[0] for x in a], [x[0] for x in b], [x[1] for x in b]]
    labels = [f"{'man' if i < 4 else 'woman'}: {KINDS[i % 4].replace('medium', 'standard').replace('muscular', 'broad').replace('slim', 'slight')}" for i in range(8)]
    return sheet(names, f"k_builds_{race}.png", f"The kit: {race}, every build (slight = slim, standard, sturdy, broad = muscular)", labels,
                 ["bare:\nthree-quarter", "clothes:\nfront", "clothes:\nthree-quarter"], (210, 320))


def outfits(fid):
    """Every outfit on a figure, at rest (three-quarter, back) and in the hammer's blow."""
    styles = [s for s in STYLES if os.path.exists(f"{M}/kit_{s}_{tag_of(fid)}.glb")]
    rows = [(s, files(fid, s), ()) for s in styles]
    cs = grid_cells(rows, [THREE, BLOW, BACK], (190, 290))
    names = [[r[k] for r in cs] for k in range(3)]
    sx = "women" if DEFS[fid].get("female") else "men"
    return sheet(names, f"k_outfits_{sx}.png", f"The kit: every outfit on the standard {'woman' if sx == 'women' else 'man'} ({fid})", [s.replace("_", " ") for s in styles],
                 ["rest", "hammer:\nthe blow", "back"], (190, 290))


HAND_COLS = [("rest", "thumb side", 0.0, -20, "hand"), ("rest", "outside", 0.0, -90, "hand"), ("rest", "inside", 0.0, 70, "hand")]


def fist():
    """The closed fist: empty, and round a thin and thick handle (a dagger, a hammer, a staff)."""
    who = [("man", "hero", "clothes"), ("woman", "heroine", "clothes"), ("dwarf", "dwarf", "clothes"), ("halfling woman", "halfling_f", "clothes"), ("gauntlet", "hero", "plate_armor")]
    names, labels = [], []
    for label, fid, st in who:
        fs = files(fid, st)
        row = grid_cells([(label, fs, ())], HAND_COLS[:2], (260, 300))[0]
        for it in ("item_dagger", "hammer", "quarterstaff"):
            row += grid_cells([(label, fs, ((item_spec(it), "Right"),))], [HAND_COLS[0]], (260, 300))[0]
        names.append(row)
        labels.append(f"{label}\n({st.replace('_', ' ')})")
    return sheet(names, "k_fist.png", "The kit's closed fist: empty (a slit), and round a dagger's, a hammer's and a staff's handle (the grip the engine's)",
                 ["empty: thumb side", "empty: outside", "a dagger", "a hammer", "a staff"], labels, (260, 300), label_w=130)


def held_items():
    """The items in the hand as the engine holds them, close: sword, shield (left), bow, staff, a tool."""
    its = [("iron_sword", "Right", "a sword"), ("wooden_shield", "Left", "a shield (left)"), ("bow", "Right", "a bow"), ("quarterstaff", "Right", "a staff"), ("hammer", "Right", "a tool: hammer")]
    who = [("man, rest", "hero", "clothes", ("rest", "", 0.0, -25, "upper")), ("woman, rest", "heroine", "leather_armor", ("rest", "", 0.0, -25, "upper")),
           ("dwarf, rest", "dwarf", "chain_mail", ("rest", "", 0.0, -25, "upper")), ("man, slash", "hero", "plate_armor", ("Right_Hand_Sword_Slash", "", .45, 20, None))]
    names, labels = [], []
    for label, fid, st, col in who:
        fs = files(fid, st)
        row = []
        for it, hand, _ in its:
            c = col if not (it == "wooden_shield" and col[4] == "upper") else (col[0], "", col[2], 25, "upper")
            row += grid_cells([(label, fs, ((item_spec(it), hand),))], [c], (240, 300))[0]
        names.append(row)
        labels.append(f"{label}\n({st.replace('_', ' ')})")
    return sheet(names, "k_held.png", "The kit: items in the hand as the engine places them (the grip unchanged)", [x[2] for x in its], labels, (240, 300), label_w=130)


GAME = [("hero", "clothes"), ("heroine", "robe"), ("dwarf_muscular", "plate_armor"), ("halfling_f", "dress"), ("orc", "leather_armor"), ("guard", None)]
ANIMS = [("idle", "Idle_3", .3), ("walk", "Walking", .25), ("craft", "Heavy_Hammer_Swing", .8), ("attack", "Right_Hand_Sword_Slash", .45), ("sit", "Chair_Sit_Idle_M", .5),
         ("die", None, 1.0)]


def game():
    """Six figures at the game's size (the engine's model_sheet), today's and the kit's, idle, walk, craft, an attack, sit, die."""
    d = f"{OUT}/game/cells"
    os.makedirs(d, exist_ok=True)
    rows = []
    for fid, st in GAME:
        t = tag_of(fid)
        fam = next(f for f in REP if t.startswith(f))
        die = f"Die_{fam}_{t[-1]}"
        for label, root in (("today", LIB), ("kit", M)):
            fs = files(fid, st, root=root)
            strips = []
            for anim, clip, _ in ANIMS:
                out = f"{d}/k_{fid}_{st}_{label}_{anim}.png"
                if not (os.path.exists(out) and os.path.getmtime(out) > max(os.path.getmtime(f) for f in fs)):
                    args = [G.SHEET, out, fs[0]] + [x for f in fs[1:] for x in ("--part", f)] + ["--shared", f"{LIB}/kit_clips.glb", "--anims", anim, "--clip",
                                                                                                 f"{anim}={clip or die}", "--facing", "down", "--moments", "2",
                                                                                                 "--stand", str(stand(fid))]
                    r = subprocess.run(args, capture_output=True, text=True, env=G.ENV)
                    if r.returncode != 0 or not os.path.exists(out):
                        raise SystemExit(f"model_sheet failed: {r.stdout}\n{r.stderr}")
                strips.append(Image.open(out).convert("RGB"))
            w, h = sum(s.width for s in strips) + 4 * (len(strips) - 1), max(s.height for s in strips)
            im = Image.new("RGB", (w, h), (40, 40, 40))
            x = 0
            for s in strips:
                im.paste(s, (x, 0))
                x += s.width + 4
            rows.append((f"{fid}\n{(st or 'own').replace('_', ' ')}\n{label}", im))
    from sheets_r2 import stack
    return stack(rows, "The kit at the game's size (the engine's model_sheet), today's and the light route's: idle, walk, craft, an attack, sit, die (two moments each)",
                 f"{SHEETS}/k_game.png", lw=140)


# ---------------------------------------------------------------- the second pass (k2_): phase A's files beside the reduced ones
KA = f"{OUT}/kitbuild_a/models"          # (phase A's 304 outfit files, kept for these comparisons)


def tris(file):
    """A file's triangles (its index counts)."""
    import kitlib
    j, _ = kitlib.read_glb(file)
    return sum(j["accessors"][p["indices"]]["count"] // 3 for mm in j["meshes"] for p in mm["primitives"])


def outfit_file(fid, st, root):
    return f"{root}/kit_{st}_{tag_of(fid)}.glb"


def game2():
    """The six figures at the game's size: today's, phase A's and the second pass's (two sheets of three figures: one would be too tall)."""
    d = f"{OUT}/game/cells"
    os.makedirs(d, exist_ok=True)
    outs = []
    for part, figs in (("a", GAME[:3]), ("b", GAME[3:])):
        rows = []
        for fid, st in figs:
            t = tag_of(fid)
            fam = next(f for f in REP if t.startswith(f))
            die = f"Die_{fam}_{t[-1]}"
            for label, fs in (("today", files(fid, st, root=LIB)), ("phase A", files(fid, outfit_file(fid, st or DEFS[outfit_of(fid)]["part"]["style"], KA))),
                              ("second pass", files(fid, st))):
                strips = []
                for anim, clip, _ in ANIMS:
                    out = f"{d}/k2_{fid}_{st}_{label.replace(' ', '_')}_{anim}.png"
                    if not (os.path.exists(out) and os.path.getmtime(out) > max(os.path.getmtime(f) for f in fs)):
                        args = [G.SHEET, out, fs[0]] + [x for f in fs[1:] for x in ("--part", f)] + ["--shared", f"{LIB}/kit_clips.glb", "--anims", anim, "--clip",
                                                                                                     f"{anim}={clip or die}", "--facing", "down", "--moments", "2",
                                                                                                     "--stand", str(stand(fid))]
                        r = subprocess.run(args, capture_output=True, text=True, env=G.ENV)
                        if r.returncode != 0 or not os.path.exists(out):
                            raise SystemExit(f"model_sheet failed: {r.stdout}\n{r.stderr}")
                    strips.append(Image.open(out).convert("RGB"))
                w, h = sum(s.width for s in strips) + 4 * (len(strips) - 1), max(s.height for s in strips)
                im = Image.new("RGB", (w, h), (40, 40, 40))
                x = 0
                for s_ in strips:
                    im.paste(s_, (x, 0))
                    x += s_.width + 4
                style = st or DEFS[outfit_of(fid)]["part"]["style"]
                of = [f for f in fs if os.path.basename(f).startswith(f"kit_{style}_")]
                n = tris(of[0]) if of else None
                rows.append((f"{fid}\n{(st or 'own').replace('_', ' ')}\n{label}" + (f"\n{n:,} tris" if n else ""), im))
        from sheets_r2 import stack
        outs.append(stack(rows, f"The kit at the game's size ({part}): today's, phase A's and the second pass's; idle, walk, craft, an attack, sit, die (two moments each)",
                          f"{SHEETS}/k2_game_{part}.png", lw=140))
    return outs


SIT = ("Chair_Sit_Idle_M", "sit", .5, 35, "all")
SKIRT_COLS = [("rest", "rest", 0.0, 30, "all"), ("Walking", "walk", .25, 40, "all"), ("Heavy_Hammer_Swing", "the blow (side)", .8, 90, "all"),
              ("Heavy_Hammer_Swing", "craft", .8, 35, "all"), SIT, ("Chair_Sit_Idle_M", "sit (side)", .5, 90, "all"), ("Chair_Sit_Idle_M", "sit (front)", .5, 0, "all")]


def skirts():
    """The long skirts close: phase A's and the second pass's, standing, striding, crouching, sitting, lying dead."""
    who = [("heroine", "robe"), ("halfling_f", "dress"), ("hero", "robe")]
    names, labels = [], []
    for fid, st in who:
        t = tag_of(fid)
        fam = next(f for f in REP if t.startswith(f))
        cols = SKIRT_COLS + [(f"Die_{fam}_{t[-1]}", "dead", 1.0, 40, "all"), (f"Die_{fam}_{t[-1]}", "dead (side)", 1.0, 90, "all")]
        for label, root in (("phase A", KA), ("second pass", M)):
            fs = files(fid, outfit_file(fid, st, root))
            names += grid_cells([(fid, fs, ())], cols, (200, 250))
            labels.append(f"{fid}\n{st}\n{label}")
    return sheet(names, "k2_skirts.png", "Long skirts close: phase A's bell, the second pass's skirt folding with the thighs and shins", [c[1] for c in cols], labels, (200, 250),
                 label_w=110)


UP3 = ("rest", "rest (3/4)", 0.0, 35, "upper")
TRI_COLS = [UP3, ("raised", "arm raised", 0.0, 20, "upper"), ("Heavy_Hammer_Swing", "the blow", .8, 40, "upper"), ("rest", "shoulder", 0.0, -60, "shoulder"),
            ("rest", "hand", 0.0, -20, "hand"), ("rest", "hand (out)", 0.0, -90, "hand")]


def triangles(sex):
    """Phase A's figures (14,000 triangles) beside the second pass's (7,000 to 9,000), close: clothes, plate, robe."""
    fid = "hero" if sex == "men" else "heroine"
    names, labels = [], []
    for st in ("clothes", "plate_armor", "robe"):
        for label, root in (("phase A", KA), ("second pass", M)):
            f = outfit_file(fid, st, root)
            names += grid_cells([(fid, files(fid, f), ())], TRI_COLS, (220, 260))
            labels.append(f"{st.replace('_', ' ')}\n{label}\n{tris(f):,} tris")
    return sheet(names, f"k2_triangles_{sex}.png", f"Triangles: phase A beside the second pass, close ({'the standard man' if sex == 'men' else 'the standard woman'})",
                 [c[1] for c in TRI_COLS], labels, (220, 260), label_w=120)


def parts2():
    """The small things of the second pass: mail's shoulders (a dwarf and a man), the leather armour's strap, the wrist."""
    rows = [("dwarf_sturdy", "chain_mail"), ("hero", "chain_mail"), ("orc", "leather_armor"), ("heroine", "clothes")]
    cols = [UP3, ("rest", "back (3/4)", 0.0, 150, "upper"), ("rest", "shoulder", 0.0, -60, "shoulder"), ("rest", "wrist (out)", 0.0, -90, "hand"),
            ("rest", "wrist (in)", 0.0, 70, "hand")]
    names, labels = [], []
    for fid, st in rows:
        for label, root in (("phase A", KA), ("second pass", M)):
            names += grid_cells([(fid, files(fid, outfit_file(fid, st, root)), ())], cols, (220, 230))
            labels.append(f"{fid}\n{st.replace('_', ' ')}\n{label}")
    return sheet(names, "k2_parts.png", "The small things: mail's shoulders, the strap, the wrist (phase A above, the second pass below)", [c[1] for c in cols], labels,
                 (220, 230), label_w=120)


# ---------------------------------------------------------------- the third pass (k3_): every head's own outfits, gnomes, tails, rags
A2 = f"{OUT}/kitbuild_a2/models"           # (the second pass's files, by build and sex)


def fam_sex(fid):
    """A figure's family and sex, from its death clip (`Die_<family>_<sex>`)."""
    die = next(c["clip"] for c in DEFS[fid]["clips"] if c["anim"] == "die")
    _, fam, sex = die.split("_")[:3]
    return fam, sex


def kind_of(fid):
    own = outfit_of(fid)
    return own.rsplit("_", 1)[1] if own.rsplit("_", 1)[1] in KINDS else (tag_of(fid)[:-2].split("_", 1) + ["medium"])[1]


def suffix(fid):
    own = outfit_of(fid)
    return own[len("kit_") + len(DEFS[own]["part"]["style"]) + 1:]


def own_outfit(fid, st, root=None):
    return f"{root or M}/kit_{st}_{suffix(fid)}.glb"


def old_outfit(fid, st, root):
    """The outfit by build and sex a figure wore before the third pass (phase A, the second pass)."""
    fam, sex = fam_sex(fid)
    k = kind_of(fid)
    return f"{root}/kit_{st}_{fam}{'' if k == 'medium' else '_' + k}_{sex}.glb"


def stack_strips(fs, anims, fid, facing="down", tag=""):
    d = f"{OUT}/game/cells"
    os.makedirs(d, exist_ok=True)
    fam, sex = fam_sex(fid)
    strips = []
    for anim, clip, _ in anims:
        out = f"{d}/k3_{tag}_{os.path.basename(fs[-1])[:-4]}_{os.path.basename(fs[0])[:-4]}_{anim}_{facing}.png"
        if not (os.path.exists(out) and os.path.getmtime(out) > max(os.path.getmtime(f) for f in fs)):
            args = [G.SHEET, out, fs[0]] + [x for f in fs[1:] for x in ("--part", f)] + ["--shared", f"{LIB}/kit_clips.glb", "--anims", anim, "--clip",
                                                                                         f"{anim}={clip or next(c['clip'] for c in DEFS[fid]['clips'] if c['anim'] == 'die')}",
                                                                                         "--facing", facing, "--moments", "2", "--stand", str(stand(fid))]
            r = subprocess.run(args, capture_output=True, text=True, env=G.ENV)
            if r.returncode != 0 or not os.path.exists(out):
                raise SystemExit(f"model_sheet failed: {r.stdout}\n{r.stderr}")
        strips.append(Image.open(out).convert("RGB"))
    w, h = sum(s_.width for s_ in strips) + 4 * (len(strips) - 1), max(s_.height for s_ in strips)
    im = Image.new("RGB", (w, h), (40, 40, 40))
    x = 0
    for s_ in strips:
        im.paste(s_, (x, 0))
        x += s_.width + 4
    return im


def gnomes(sex):
    """Gnomes beside halflings, every build: bare three-quarter, in clothes front and three-quarter."""
    races = ("halfling", "gnome") if sex == "men" else ("halfling_f", "gnome_f")
    cols = [r if k == "medium" else f"{r}_{k}" for r in races for k in KINDS]
    a = grid_cells([(f, files(f, bare(f)), ()) for f in cols], [THREE], (170, 300))
    b = grid_cells([(f, files(f, "clothes"), ()) for f in cols], [FRONT, THREE], (170, 300))
    names = [[x[0] for x in a], [x[0] for x in b], [x[1] for x in b]]
    labels = [f"{c.split('_')[0]}: {(c.split('_', 1)[1] if '_' in c.replace('_f', '') else 'standard').replace('f_', '')}" for c in cols]
    return sheet(names, f"k3_gnomes_{sex}.png", f"Gnomes (right) beside halflings (left), every build ({sex}): a gnome's body of its own, slighter on the same skeleton",
                 [c.replace("halfling", "halfl.") for c in cols], ["bare:\nthree-quarter", "clothes:\nfront", "clothes:\nthree-quarter"], (170, 300))


NECK_COLS = [("rest", "bare: front", 0.0, 0, "neck"), ("rest", "bare: side", 0.0, 90, "neck"), ("rest", "in mail: front", 0.0, 0, "neck"), ("rest", "in mail: side", 0.0, 90, "neck"),
             ("rest", "clothes: 3/4", 0.0, 35, "neck")]


def necks(part):
    """Each Meshy head's neck joined to its own bodies: bare, in mail (its collar up to the neck) and in clothes (the open neckline)."""
    import kit as K
    heads = K.MESHY_HEADS[:9] if part == "a" else K.MESHY_HEADS[9:]
    names, labels = [], []
    for h in heads:
        bf, mf, cf = files(h, bare(h)), files(h, "chain_mail"), files(h, "clothes")
        row = grid_cells([(h, bf, ())], NECK_COLS[:2], (200, 200))[0] + grid_cells([(h, mf, ())], NECK_COLS[2:4], (200, 200))[0] + grid_cells([(h, cf, ())], NECK_COLS[4:], (200, 200))[0]
        names.append(row)
        labels.append(h)
    return sheet(names, f"k3_necks_{part}.png", f"The neck joins ({part}): every head on bodies built round its own neck", [c[1] for c in NECK_COLS], labels, (200, 200), label_w=100)


TAIL_COLS = [("rest", "back (3/4)", 0.0, 140, "all"), ("rest", "side", 0.0, 90, "all"), ("Walking", "walk (side)", .25, 100, "all"), ("Chair_Sit_Idle_M", "sit (side)", .5, 90, "all"),
             ("Chair_Sit_Idle_M", "sit (back)", .5, 160, "all")]


def tails(race):
    """Tails on a race's bodies, both sexes: bare, clothes, robe, plate; at rest, walking, sitting."""
    names, labels = [], []
    for fid in (race, f"{race}_f"):
        for st in ("bare", "clothes", "robe", "plate_armor"):
            fs = files(fid, bare(fid) if st == "bare" else st)
            names += grid_cells([(fid, fs, ())], TAIL_COLS, (200, 220))
            labels.append(f"{fid}\n{st.replace('_', ' ')}")
    return sheet(names, f"k3_tails_{race}.png", f"Tails back on the {race}s' bodies: bare, clothes, robe, plate", [c[1] for c in TAIL_COLS], labels, (200, 220), label_w=110)


TAIL_ANIMS = [("idle", "Idle_3", .3), ("walk", "Walking", .25), ("attack", "Right_Hand_Sword_Slash", .45), ("sit", "Chair_Sit_Idle_M", .5), ("die", None, 1.0)]


def tails_game():
    """Tails at the game's size, from behind and from the front: the engine's model_sheet."""
    rows = []
    for fid, st in (("tiefling", "clothes"), ("tiefling_f", "robe"), ("dragonborn", "plate_armor"), ("dragonborn_f", "dress")):
        fs = files(fid, st)
        for facing in ("up", "down"):
            rows.append((f"{fid}\n{st.replace('_', ' ')}\n{'from behind' if facing == 'up' else 'from the front'}", stack_strips(fs, TAIL_ANIMS, fid, facing, "tail")))
    from sheets_r2 import stack
    return stack(rows, "Tails at the game's size (the engine's model_sheet): idle, walk, an attack, sit, die; from behind and from the front", f"{SHEETS}/k3_tails_game.png", lw=140)


def pieces():
    """The pieces new on the light route on their figures: rags and loincloths, on Meshy heads and on the voxel heads (by build and sex)."""
    who = ["berserker", "lycanthrope", "vampire_spawn", "satyr", "goblin", "troll", "giant", "kobold_warrior"]
    names, labels = [], []
    for fid in [w for w in who if w in DEFS]:
        names += grid_cells([(fid, files(fid), ())], [THREE, ("rest", "back", 0.0, 160, None), BLOW], (200, 300))
        labels.append(f"{fid}\n{outfit_of(fid).split('_')[1]}")
    names = [list(r) for r in zip(*names)]
    return sheet(names, "k3_pieces.png", "Rags and loincloths on the light route, on their figures (the voxel heads wear the ones by build and sex)", labels,
                 ["three-quarter", "back", "the blow"], (200, 300))


def game3():
    """The six figures at the game's size: today's and the third pass's."""
    outs = []
    for part, figs in (("a", GAME[:3]), ("b", GAME[3:])):
        rows = []
        for fid, st in figs:
            sty = st or DEFS[outfit_of(fid)]["part"]["style"]
            for label, fs in (("today", files(fid, old_outfit(fid, sty, LIB), root=LIB)), ("third pass", files(fid, st))):
                n = tris(next(f for f in fs if os.path.basename(f).startswith(f"kit_{st or DEFS[outfit_of(fid)]['part']['style']}_")))
                rows.append((f"{fid}\n{(st or 'own').replace('_', ' ')}\n{label}\n{n:,} tris", stack_strips(fs, ANIMS, fid, "down", label.replace(" ", "_"))))
        from sheets_r2 import stack
        outs.append(stack(rows, f"The kit at the game's size ({part}): today's and the third pass's; idle, walk, craft, an attack, sit, die", f"{SHEETS}/k3_game_{part}.png", lw=140))
    return outs



# ---------------------------------------------------------------- the fourth pass (k4_): gear, cloaks, wings, bones on the light route; the tail, the loincloth
A3 = f"{OUT}/kitbuild_a3/models"           # (the third pass's files)
GEARS = json.load(open(f"{KB}/gear.json"))


def spec_any(file):
    """An item's spec from the starter library's items, or (an item no definition holds) from the kit's gear list at size 1."""
    try:
        return item_spec(file)
    except AttributeError:
        g = next(x for x in GEARS if x["file"] == f"models/{file}.glb")
        return dict(file=file, grip=g["grip"], axis=g["axis"], front=g["front"], size=1.0, hold="Grip")


def held_names():
    import lightgear
    return [os.path.basename(g["file"])[:-4] for g in GEARS if lightgear.held(os.path.basename(g["file"])[:-4])]


GEAR_COLS = [("rest", "", 0.0, -20, "hand")]
PER_ROW, ROWS = 3, 9


def gear_sheets():
    """Every held item in the closed fist, close (thumb side): today's beside the new, three items a row."""
    names_all = held_names()
    fs = files("hero", "clothes")
    outs = []
    for part in range(0, len(names_all), PER_ROW * ROWS):
        chunk = names_all[part:part + PER_ROW * ROWS]
        rows, labels = [], []
        for r in range(0, len(chunk), PER_ROW):
            row = []
            for it in chunk[r:r + PER_ROW]:
                sp = spec_any(it)
                hand = "Left" if sp["hold"] == "Strap" else "Right"
                col = GEAR_COLS[0] if hand == "Right" else ("rest", "", 0.0, 25, "upper")
                for root in (LIB, M):
                    row += grid_cells([("hero", fs, ((sp, hand, root),))], [col], (200, 200))[0]
            while len(row) < 2 * PER_ROW:
                row.append(None)
            rows.append(row)
            labels.append("\n".join(chunk[r:r + PER_ROW]))
        n = part // (PER_ROW * ROWS) + 1
        outs.append(sheet(rows, f"k4_gear_{n}.png", f"Every held item in the closed fist ({n}): today's (left of each pair) beside the light route's; items left to right as named",
                          ["today", "new"] * PER_ROW, labels, (200, 200), label_w=190))
    return outs


ATTACKS = [("iron_sword", "a sword"), ("axe", "an axe"), ("hammer", "a hammer"), ("spear", "a spear"), ("quarterstaff", "a staff"), ("bow", "a bow"), ("item_dagger", "a dagger"),
           ("wooden_shield", "a shield")]


def attacks():
    """A figure at the game's size (about 40 px tall, drawn 2x) in the blow with each weapon, today's beside the new; close below."""
    fs = files("hero", "leather_armor")
    small, close, labels = [[], []], [[], []], []
    for it, label in ATTACKS:
        sp = spec_any(it)
        items = lambda root: (((sp, "Left", root), (spec_any("iron_sword"), "Right", root)) if sp["hold"] == "Strap" else ((sp, "Right", root),))
        for k, root in enumerate((LIB, M)):
            small[k] += grid_cells([("hero", fs, items(root))], [("Right_Hand_Sword_Slash", "", .45, 25, None)], (60, 72))[0]
            close[k] += grid_cells([("hero", fs, items(root))], [("Right_Hand_Sword_Slash", "", .45, 25, "upper")], (180, 216))[0]
        labels.append(label)
    # the small ones drawn at twice their size, pixel for pixel, as the game shows them
    big = []
    for row in small:
        r = []
        for p in row:
            q = p[:-4] + "_x3.png"
            Image.open(p).resize((180, 216), Image.NEAREST).save(q)
            r.append(q)
        big.append(r)
    return sheet(big + close, "k4_attacks.png", "The blow with each weapon: at the game's size (about 60 px tall, drawn 3x) and close; today's above the new (the shield with a sword)",
                 labels, ["today\n(game size)", "new\n(game size)", "today\n(close)", "new\n(close)"], (180, 216), label_w=100)


def tailed(fid, root=M):
    """A figure's files with the per-head cloak split for its tail."""
    return files(fid, "clothes", root=root) + [f"{root}/kit_cloak_{fid}_medium.glb"]


def today_cloak(fid, root=LIB):
    fam, sex = fam_sex(fid)
    return f"{root}/kit_cloak_{fam}_{sex}.glb"


CLOAK_COLS = [("rest", "rest (back)", 0.0, 160, None), ("Walking", "walk (back)", .25, 160, None), ("Walking", "walk (side)", .25, 100, None),
              ("Right_Hand_Sword_Slash", "the blow (back)", .45, 160, None), ("Heavy_Hammer_Swing", "hammer blow (side)", .8, 110, None)]


def cloaks():
    """Cloaks and wings from behind: at rest, walking, in the blow; today's above the new. With a tail, with a shield."""
    rows, labels = [], []
    shield = lambda root: ((spec_any("wooden_shield"), "Left", root),)
    for fid, what in (("noble_m", "cloak"), ("scout", "cloak"), ("orc_chief", "cloak (plate)"), ("dragonborn", "cloak, tail"), ("tiefling_f", "cloak, tail"),
                      ("noble_m", "cloak, shield"), ("deva", "feathered wings"), ("succubus", "bat wings, tail")):
        for label, root in (("today", LIB), ("new", M)):
            if fid in ("dragonborn", "tiefling_f"):
                fs = files(fid, "clothes" if root == M else old_outfit(fid, "clothes", LIB), root=root) + [f"{M}/kit_cloak_{fid}_medium.glb" if root == M else today_cloak(fid)]
            else:
                sty = DEFS[outfit_of(fid)]["part"]["style"]
                fs = files(fid, None if root == M else old_outfit(fid, sty, LIB), root=root, cloak=True)
            rows += grid_cells([(fid, fs, shield(root) if "shield" in what else ())], CLOAK_COLS, (170, 230))
            labels.append(f"{fid}\n{what}\n{label}")
    outs = []
    for k, part in enumerate(("a", "b")):
        r, l = rows[k * 8:(k + 1) * 8], labels[k * 8:(k + 1) * 8]
        outs.append(sheet(r, f"k4_cloaks_{part}.png", f"Cloaks and wings ({part}): from behind at rest, walking and in the blow; today's above the new", [c[1] for c in CLOAK_COLS], l,
                          (170, 230), label_w=130))
    return outs


TAIL4_COLS = [("rest", "rest (side)", 0.0, 90, "all"), ("rest", "rest (back 3/4)", 0.0, 140, "all"), ("Walking", "walk (side)", .25, 100, "all"),
              ("Chair_Sit_Idle_M", "sit (side)", .5, 90, "all"), ("die", "dead", 1.0, 60, "all")]


def tail4():
    """The dragonborn's tail: a quarter longer, to a point; the third pass's above the new, close; at the game's size below (model_sheet)."""
    names, labels = [], []
    for fid in ("dragonborn", "dragonborn_f"):
        for label, root in (("third pass", A3), ("new", M)):
            fs = files(fid, "clothes", root=root)
            cols = [c if c[0] != "die" else (next(x["clip"] for x in DEFS[fid]["clips"] if x["anim"] == "die"),) + c[1:] for c in TAIL4_COLS]
            names += grid_cells([(fid, fs, ())], cols, (200, 220))
            labels.append(f"{fid}\n{label}")
    a = sheet(names, "k4_tail.png", "The dragonborn's tail: the third pass's (blunt) above the new (a quarter longer, to a point)", [c[1] for c in TAIL4_COLS], labels, (200, 220))
    rows = []
    anims = [("idle", "Idle_3", .3), ("walk", "Walking", .25), ("sit", "Chair_Sit_Idle_M", .5), ("die", None, 1.0)]
    for fid in ("dragonborn", "dragonborn_f"):
        for label, root in (("third pass", A3), ("new", M)):
            for facing in ("up", "left"):
                rows.append((f"{fid}\n{label}\n{'behind' if facing == 'up' else 'side'}", stack_strips(files(fid, "clothes", root=root), anims, fid, facing, "tail4" + label.replace(" ", ""))))
    from sheets_r2 import stack
    b = stack(rows, "The dragonborn's tail at the game's size (model_sheet): idle, walk, sit, dead; the third pass's above the new", f"{SHEETS}/k4_tail_game.png", lw=140)
    return a, b


LOIN_COLS = [FRONT, ("rest", "back", 0.0, 180, None), ("Walking", "walk", .25, 40, None), ("Walking", "walk (back)", .25, 150, None), BLOW]


def loincloths():
    """The loincloth on every figure kind that wears it (one figure for each loincloth file): the third pass's above the new."""
    seen, who = set(), []
    for fid, d in sorted(DEFS.items()):
        if "parts" not in d or d.get("part"):
            continue
        try:
            o = outfit_of(fid)
        except StopIteration:
            continue
        if DEFS[o]["part"]["style"] == "loincloth" and o not in seen:
            seen.add(o)
            who.append((fid, o))
    names, labels = [], []
    for fid, o in who:
        for label, root in (("third pass", A3), ("new", M)):
            fs = files(fid, root=root)
            names += grid_cells([(fid, fs, ())], LOIN_COLS, (150, 210))
            labels.append(f"{fid}\n{o[4:]}\n{label}")
    outs, per = [], 8
    for k in range(0, len(names), per):
        n = k // per + 1
        outs.append(sheet(names[k:k + per], f"k4_loincloth_{n}.png", f"The loincloth ({n}): a wrap, front and back flaps; third pass above, new below",
                          [c[1] for c in LOIN_COLS], labels[k:k + per], (150, 210), label_w=150))
    return outs


ROBE_COLS = [("Walking", "walk (back)", .25, 160, None), ("Walking", "walk (back 3/4)", .55, 130, None), ("Walking", "walk (side)", .25, 100, None),
             ("Right_Hand_Sword_Slash", "the blow (back)", .45, 160, None), ("Heavy_Hammer_Swing", "hammer (back)", .8, 170, None), ("Chair_Sit_Idle_M", "sit (back)", .5, 160, None)]


def robes():
    """The robe and the dress on the tailed heads, both sexes, walking, in the blow, sitting: the third pass's (dark patch) above the new."""
    names, labels = [], []
    for fid, st in (("dragonborn", "robe"), ("dragonborn_f", "robe"), ("dragonborn_f", "dress"), ("tiefling", "robe"), ("tiefling_f", "robe"), ("tiefling_f", "dress")):
        for label, root in (("third pass", A3), ("new", M)):
            names += grid_cells([(fid, files(fid, st, root=root), ())], ROBE_COLS, (160, 220))
            labels.append(f"{fid}\n{st}\n{label}")
    return [sheet(names[k:k + 6], f"k4_robes_{k // 6 + 1}.png", f"Robes and dresses ({k // 6 + 1}): legs under the skirt in the cloth's colour; third pass above, new below",
                  [c[1] for c in ROBE_COLS], labels[k:k + 6], (160, 220), label_w=120) for k in range(0, len(names), 6)]


def bones4():
    """The skeleton's bones: today's (voxels) above the new."""
    names, labels = [], []
    for fid in ("skeleton", "bone_devil"):
        for label, root in (("today", LIB), ("new", M)):
            fs = files(fid, None if root == M else old_outfit(fid, "bones", LIB), root=root, cloak=True)
            names += grid_cells([(fid, fs, ())], [FRONT, THREE, ("rest", "back", 0.0, 160, None), ("Walking", "walk", .25, 40, None), BLOW], (170, 240))
            labels.append(f"{fid}\n{label}")
    return sheet(names, "k4_bones.png", "The skeleton's bones and a bone devil's wings: today's above the new", ["front", "three-quarter", "back", "walk", "the blow"], labels, (170, 240))


def robes_game():
    """The dragonborn's robe at the game's size (model_sheet, with the baked shade): walk, an attack, craft, sit; the third pass's above the new."""
    from sheets_r2 import stack
    an = [("walk", "Walking", .25), ("attack", "Right_Hand_Sword_Slash", .45), ("craft", "Heavy_Hammer_Swing", .8), ("sit", "Chair_Sit_Idle_M", .5)]
    rows = [(f"{fid}\nrobe\n{label}\n{facing}", stack_strips(files(fid, "robe", root=root), an, fid, facing, "robe4" + label.replace(" ", "")))
            for fid in ("dragonborn", "dragonborn_f") for label, root in (("third pass", A3), ("new", M)) for facing in ("up", "down")]
    return stack(rows, "Robes at the game's size (model_sheet, baked shade): walk, attack, craft, sit; the third pass's above the new", f"{SHEETS}/k4_robes_game.png", lw=140)


ALL4 = dict(k4_robes_game=robes_game, k4_gear=gear_sheets, k4_attacks=attacks, k4_cloaks=cloaks, k4_tail=tail4, k4_loincloth=loincloths, k4_robes=robes, k4_bones=bones4)


# ---------------------------------------------------------------- the fifth pass (k5_): the cloak, the voxel heads' pieces, the gear's details
A4 = f"{OUT}/kitbuild_a4/models"           # (the fourth pass's files)

CLOAK5_COLS = [("rest", "rest (front)", 0.0, 20, None), ("rest", "rest (back)", 0.0, 160, None), ("Walking", "walk (back)", .25, 160, None),
               ("Walking", "walk (side)", .25, 100, None), ("Right_Hand_Sword_Slash", "the blow (back)", .45, 160, None), ("Heavy_Hammer_Swing", "hammer (side)", .8, 110, None)]


def cloak_files(fid, root):
    """A figure with its cloak from `root` (today's library, the fourth pass's or the fifth's)."""
    tailed = fid in ("dragonborn", "dragonborn_f", "tiefling", "tiefling_f")
    if root == LIB:
        if tailed:
            return files(fid, old_outfit(fid, "clothes", LIB), root=LIB) + [today_cloak(fid)]
        sty = DEFS[outfit_of(fid)]["part"]["style"]
        return files(fid, old_outfit(fid, sty, LIB), root=LIB, cloak=True)
    if tailed:
        return files(fid, "clothes", root=root) + [f"{root}/kit_cloak_{fid}_medium.glb"]
    return files(fid, None, root=root, cloak=True)


def cloaks5():
    rows, labels = [], []
    for fid, what in (("noble_m", "cloak"), ("orc_chief", "cloak over plate"), ("scout", "cloak"), ("dragonborn", "cloak, tail"), ("tiefling_f", "cloak, tail")):
        for label, root in (("today", LIB), ("fourth pass", A4), ("fifth pass", M)):
            rows += grid_cells([(fid, cloak_files(fid, root), ())], CLOAK5_COLS, (150, 210))
            labels.append(f"{fid}\n{what}\n{label}")
    outs = []
    for k, part in ((0, "a"), (1, "b")):
        r, l_ = rows[k * 9:(k + 1) * 9], labels[k * 9:(k + 1) * 9]
        outs.append(sheet(r, f"k5_cloaks_{part}.png", f"Cloaks ({part}): today, the fourth pass, the fifth (over the shoulders, a collar)", [c[1] for c in CLOAK5_COLS], l_,
                          (150, 210), label_w=130))
    return outs


PIECES5 = [("hair_short", "giant", "kit_loincloth_large_m"), ("hair_long", "giant", "kit_loincloth_large_m"), ("hair_bun", "skeleton_f", "kit_robe_medium_f"),
           ("hair_ponytail", "skeleton_f", "kit_robe_medium_f"), ("hair_mohawk", "giant", "kit_loincloth_large_m"), ("beard_long", "giant", "kit_loincloth_large_m"),
           ("beard_short", "fiend", "kit_robe_large_m"), ("helmet", "giant", "kit_plate_armor_large_m"), ("hood", "skeleton", "kit_robe_medium_m"),
           ("wizard_hat", "fiend", "kit_robe_large_m"), ("straw_hat", "giant", "kit_loincloth_large_m"), ("chef_hat", "fiend", "kit_robe_large_m")]
SMALL5 = {"giant": "goblin", "skeleton_f": "goblin_scout", "skeleton": "goblin", "fiend": "imp"}
SMALL_OUT = {"goblin": "kit_rags_small_m", "goblin_scout": "kit_rags_small_f", "imp": "kit_rags_small_m"}


def heads5():
    """The voxel heads' hair, beards and headwear (sizes 10 and 8) on their heads: today's (smoothed voxels) beside the light route's."""
    cols = [("rest", "", 0.0, 30, "head"), ("rest", "", 0.0, 150, "head")]
    rows, labels = [], []
    for piece, head, outfit in PIECES5:
        r = []
        for n, h, o in (("10", head, outfit), ("8", SMALL5[head], SMALL_OUT[SMALL5[head]])):
            for root in (LIB, M):
                fs = [f"{M}/{h}.glb", f"{M}/{o}.glb", f"{root}/kit_{piece}_{n}.glb"]
                r += grid_cells([(h, fs, ())], cols, (150, 150))[0]
        rows.append(r)
        labels.append(f"{piece.replace('_', ' ')}\n{head} / {SMALL5[head]}")
    cl = ["size 10 today", "back", "size 10 new", "back", "size 8 today", "back", "size 8 new", "back"]
    return [sheet(rows[k:k + 6], f"k5_heads_{k // 6 + 1}.png", f"The voxel heads' pieces ({k // 6 + 1}): today's (smoothed voxels) and the light route's", cl, labels[k:k + 6],
                  (150, 150), label_w=150) for k in range(0, len(rows), 6)]


GEAR5 = ["iron_sword", "item_dagger", "item_rapier", "item_greatsword", "hammer", "item_warhammer", "item_maul", "axe", "item_handaxe", "item_greataxe", "item_mace",
         "item_morningstar", "item_sickle", "item_wand_fireballs", "item_wand_plain", "item_crossbow_hand", "crossbow", "item_crossbow_heavy"]


def gear5():
    """The gear's details close in the fist: today's, the fourth pass's and the fifth's (bevelled blocks, a clean sickle, wands' thickness)."""
    fs = files("hero", "clothes")
    rows, labels = [], []
    for r in range(0, len(GEAR5), 2):
        row = []
        for it in GEAR5[r:r + 2]:
            sp = spec_any(it)
            for root in (LIB, A4, M):
                row += grid_cells([("hero", fs, ((sp, "Right", root),))], [("rest", "", 0.0, -20, "upper")], (190, 190))[0]
        rows.append(row)
        labels.append("\n".join(GEAR5[r:r + 2]))
    return sheet(rows, "k5_gear.png", "Gear in the hand: today, the fourth pass, the fifth (bevelled blocks, rings and the sickle modelled, wands as thick as today's)",
                 ["today", "4th", "5th"] * 2, labels, (190, 190), label_w=150)


def rings5():
    """Rings and small jewellery, close in the hand: today's, the fourth pass's, the fifth's."""
    its = ["item_ring_platinum", "item_ring_signet", "item_ring_fire_command", "item_ring_mind_shielding", "item_amulet_health", "item_brooch_shielding"]
    rows, labels = [], []
    for r in range(0, len(its), 2):
        row = []
        for it in its[r:r + 2]:
            sp = spec_any(it)
            for root in (LIB, A4, M):
                row += grid_cells([("hero", files("hero", "clothes"), ((sp, "Right", root),))], [("rest", "", 0.0, -20, "hand")], (190, 190))[0]
        rows.append(row)
        labels.append("\n".join(its[r:r + 2]))
    return sheet(rows, "k5_rings.png", "Rings and jewellery in the hand: today, the fourth pass, the fifth", ["today", "4th", "5th"] * 2, labels, (190, 190), label_w=190)


ALL5 = dict(k5_cloaks=cloaks5, k5_heads=heads5, k5_gear=gear5, k5_rings=rings5)


ALL3 = dict(k3_gnomes_men=lambda: gnomes("men"), k3_gnomes_women=lambda: gnomes("women"), k3_necks_a=lambda: necks("a"), k3_necks_b=lambda: necks("b"),
            k3_tails_tiefling=lambda: tails("tiefling"), k3_tails_dragonborn=lambda: tails("dragonborn"), k3_tails_game=tails_game, k3_pieces=pieces, k3_game=game3)

ALL2 = dict(k2_game=game2, k2_skirts=skirts, k2_triangles_men=lambda: triangles("men"), k2_triangles_women=lambda: triangles("women"), k2_parts=parts2)

ALL = dict(races_bare=lambda: races("bare"), races_clothes=lambda: races("clothes"), builds_human=lambda: builds("human"), builds_dwarf=lambda: builds("dwarf"),
           builds_halfling=lambda: builds("halfling"), outfits_men=lambda: outfits("hero"), outfits_women=lambda: outfits("heroine"), fist=fist, held=held_items, game=game)

if __name__ == "__main__":
    for n in sys.argv[1:] or ALL:
        {**ALL, **ALL2, **ALL3, **ALL4, **ALL5}[n]()
