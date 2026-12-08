"""The body study's sheets: python3 sheets.py [NAME…] (all without names). Writes $STUDY_OUT/sheets/*.png."""
import hashlib
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

import posekit as pk
import sheet as S
import study as ST
import views as V

OUT = ST.OUT
SHEETS = f"{OUT}/sheets"
CELLS = f"{OUT}/cells"
POSE5 = [("rest", "rest", 0.0, 30, None), ("raised", "arms raised", 0.0, 20, None), ("reach", "reaching forward", 0.0, 60, None),
         ("Heavy_Hammer_Swing", "hammer: over the head", .58, 25, None), ("Heavy_Hammer_Swing", "hammer: the blow", .8, 40, None)]


_CODE = "".join(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), f)).read() for f in ("posekit.py", "views.py", "render_bl.py"))


def key(*a):
    return hashlib.sha1((repr(a) + _CODE).encode()).hexdigest()[:16]


def grid(rows, cols, out, title=None, size=(250, 380), cell=(220, 334), label_w=130, lines=None):
    """rows: [(label, files)]; cols: [(pose, label, t, yaw, focus)] or per-row lists. Renders what is missing and composes the sheet."""
    os.makedirs(CELLS, exist_ok=True)
    cells, names = [], []
    for r, (label, files) in enumerate(rows):
        row = []
        if files is None:
            names.append([None] * len(cols))
            continue
        fig = pk.Figure(files)
        st = pk.stand_of(files)
        for (pose, cl, t, yaw, focus) in cols:
            stamp = [os.path.getmtime(f) for f in files]
            p = f"{CELLS}/{key(files, stamp, pose, t, yaw, focus, size)}.png"
            if not os.path.exists(p):
                c = V.cell(fig, pose, t, p, yaw=yaw, stand=st, focus=focus, size=size, pitch=8 if focus is None else 6)
                if lines and focus is None:
                    c["lines"] = lines(label, st)
                cells.append(c)
            row.append(p)
        names.append(row)
    S.render(cells, f"{OUT}/tmp")
    os.makedirs(SHEETS, exist_ok=True)
    return S.compose(names, out, title=title, col_labels=[c[1] for c in cols], row_labels=[r[0] for r in rows], cell=cell, label_w=label_w)


def light(name, kind="medium", variant="B", outfit="bare", hand=None):
    sp = ST.spec(name, kind, variant, outfit, hand)
    return ST.build_light([sp])[sp][0]


def fig_today(name, kind, outfit):
    t = ST.today(name, kind, outfit)
    return ST.figure_files(name, t) if t else None


def fig_light(name, kind="medium", variant="B", outfit="bare", hand=None):
    return ST.figure_files(name, light(name, kind, variant, outfit, hand))


def prebuild(specs):
    ST.build_light(list(dict.fromkeys(specs)))


# ---------------------------------------------------------------- 1: shoulders, arms, hands
def shoulders(sex_name, outfit):
    """Today beside the variants, the standard build, five poses."""
    prebuild([ST.spec(sex_name, "medium", v, outfit) for v in "ABC"])
    tl = f"today ({'its shirt: no\nbare body' if outfit == 'bare' else outfit})"
    rows = [(tl if outfit == "bare" else "today", fig_today(sex_name, "medium", "shirt" if outfit == "bare" else outfit))]
    rows += [(L_VAR[v], fig_light(sex_name, "medium", v, outfit)) for v in "ABC"]
    sx = "women" if sex_name == "heroine" else "men"
    return grid(rows, POSE5, f"{SHEETS}/1_shoulders_{sx}_{outfit}.png", title=f"Shoulders, arms, hands: {sx}, standard build, {outfit} (today and variants A, B, C)")


def shoulders_close(sex_name, outfit="bare"):
    prebuild([ST.spec(sex_name, "medium", v, outfit) for v in "ABC"])
    cols = [("rest", "rest, front", 0.0, 0, "upper"), ("rest", "rest, side", 0.0, 90, "upper"), ("raised", "raised, three-quarter", 0.0, 35, "upper"),
            ("raised", "raised, from behind", 0.0, 150, "upper"), ("side", "arms out, front", 0.0, 0, "upper"), ("reach", "reaching, side", 0.0, 80, "upper")]
    rows = [("today\n(its shirt)" if outfit == "bare" else "today", fig_today(sex_name, "medium", "shirt" if outfit == "bare" else outfit))]
    rows += [(L_VAR[v], fig_light(sex_name, "medium", v, outfit)) for v in "ABC"]
    sx = "women" if sex_name == "heroine" else "men"
    return grid(rows, cols, f"{SHEETS}/1_shoulders_close_{sx}_{outfit}.png", title=f"The shoulder close: {sx}, standard build, {outfit}", size=(300, 340), cell=(240, 272))


def builds(sex_name, outfit):
    """The three builds by variant: today, A, B, C, each at rest and raised."""
    prebuild([ST.spec(sex_name, k, v, outfit) for v in "ABC" for k in ST.BUILDS.values()])
    cols, rows = [], []
    sx = "women" if sex_name == "heroine" else "men"
    for bl, kind in ST.BUILDS.items():
        rows.append((f"{bl}\n({kind})", None))
    # one sheet a build, rows = today + variants, cols = rest / raised / hammer: simpler to read
    outs = []
    for bl, kind in ST.BUILDS.items():
        rws = [("today\n(its shirt)" if outfit == "bare" else "today", fig_today(sex_name, kind, "shirt" if outfit == "bare" else outfit))]
        rws += [(L_VAR[v], fig_light(sex_name, kind, v, outfit)) for v in "ABC"]
        outs.append((bl, rws))
    # put the three builds side by side: rows = variants, columns = build x pose
    cols = []
    grid_rows = []
    for vi in range(4):
        files_row = []
        for bl, rws in outs:
            files_row.append(rws[vi])
        grid_rows.append(files_row)
    poses = [("rest", "rest", 0.0, 30, None), ("raised", "raised", 0.0, 20, None)]
    names, cells = [], []
    os.makedirs(CELLS, exist_ok=True)
    labels = []
    for vi, files_row in enumerate(grid_rows):
        row = []
        labels.append(files_row[0][0])
        for (lab, files) in files_row:
            fig = pk.Figure(files)
            st = pk.stand_of(files)
            for (pose, cl, t, yaw, focus) in poses:
                stamp = [os.path.getmtime(f) for f in files]
                p = f"{CELLS}/{key(files, stamp, pose, t, yaw, focus, (250, 380))}.png"
                if not os.path.exists(p):
                    cells.append(V.cell(fig, pose, t, p, yaw=yaw, stand=st, focus=focus, size=(250, 380)))
                row.append(p)
        names.append(row)
    S.render(cells, f"{OUT}/tmp")
    col_labels = [f"{bl}: {cl}" for bl in ST.BUILDS for (_, cl, _, _, _) in poses]
    return S.compose(names, f"{SHEETS}/1_builds_{sx}_{outfit}.png", title=f"The builds (slight, standard, broad): {sx}, {outfit}", col_labels=col_labels,
                     row_labels=labels, cell=(190, 289), label_w=120)


L_VAR = {v: f"{d['name']}\nhand: {d['hand']}" for v, d in __import__("lowpoly").VARIANTS.items()}


def hands_sheet():
    """The three hands close, empty and round a handle where the engine puts one, from four sides; bare and in plate."""
    specs = [ST.spec("hero", "medium", "B", o, h, hd) for o in ("bare", "plate") for h in ("mitten", "open", "grip") for hd in (False, True)]
    built = ST.build_light(specs)
    cols = [("rest", "outside", 0.0, -90, "hand"), ("rest", "front (thumb side)", 0.0, -20, "hand"), ("rest", "inside", 0.0, 70, "hand"),
            ("rest", "from behind", 0.0, 180, "hand")]
    rows = []
    for o in ("bare", "plate"):
        for h in ("mitten", "open", "grip"):
            for hd in (False, True):
                rows.append((f"{h}{', gauntlet' if o == 'plate' else ''}\n{'a handle' if hd else 'empty'}", ST.figure_files("hero", built[ST.spec("hero", "medium", "B", o, h, hd)][0])))
    rows_today = [("today\n(shirt)", fig_today("hero", "medium", "shirt")), ("today\n(plate)", fig_today("hero", "medium", "plate"))]
    a = grid(rows_today + rows[:6], cols, f"{SHEETS}/1_hands_bare.png", title="Hands: today and the three hands (mitten, open, grip), bare; a handle where the engine puts one",
             size=(260, 260), cell=(200, 200), label_w=120)
    b = grid(rows[6:], cols, f"{SHEETS}/1_hands_plate.png", title="Hands in gauntlets (plate)", size=(260, 260), cell=(200, 200), label_w=120)
    return a, b


SHEET_FNS = dict(
    shoulders_men_bare=lambda: shoulders("hero", "bare"), shoulders_women_bare=lambda: shoulders("heroine", "bare"),
    shoulders_men_shirt=lambda: shoulders("hero", "shirt"), shoulders_women_shirt=lambda: shoulders("heroine", "shirt"),
    shoulders_men_plate=lambda: shoulders("hero", "plate"), shoulders_women_plate=lambda: shoulders("heroine", "plate"),
    shoulders_men_robe=lambda: shoulders("hero", "robe"), shoulders_women_robe=lambda: shoulders("heroine", "robe"),
    close_men=lambda: shoulders_close("hero"), close_women=lambda: shoulders_close("heroine"),
    builds_men_bare=lambda: builds("hero", "bare"), builds_women_bare=lambda: builds("heroine", "bare"),
    builds_men_shirt=lambda: builds("hero", "shirt"), builds_women_shirt=lambda: builds("heroine", "shirt"),
    hands=hands_sheet,
)

if __name__ == "__main__":
    names = sys.argv[1:] or list(SHEET_FNS)
    for n in names:
        SHEET_FNS[n]()
