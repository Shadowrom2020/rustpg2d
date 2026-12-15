"""The proportions sheets: today's bodies beside the bodies remodelled from the reference (lowpoly.REF), with the reference's landmarks
drawn across them and the chest's measured front marked. python3 proportions.py -> $STUDY_OUT/sheets/3_proportions_*.png and
$STUDY_OUT/proportions.json (the measured shares)."""
import json
import os

import numpy as np
from PIL import Image, ImageDraw

import glbmesh
import lowpoly as L
import posekit as pk
import sheet as S
import sheets as SH
import study as ST
import views as V

OUT = ST.OUT
MARKS = dict(m=[("notch", "notch"), ("chest", "chest"), ("waist", "waist"), ("crotch", "crotch")],
             f=[("notch", "notch"), ("apex", "bust apex"), ("waist", "waist"), ("crotch", "crotch")])


def chest_front(body_file, head_file):
    """The torso's front at its fullest in the upper half (the bust's apex, a man's chest) as a share of the stature, and the stature."""
    o = glbmesh.load(body_file)
    sk = pk.Skeleton(o["doc"])
    P = o["P"]
    hips, neck, arm = sk.at("Hips")[1], sk.at("neck")[1], abs(sk.at("LeftArm")[0])
    m = (P[:, 1] > hips) & (P[:, 1] < neck) & (np.abs(P[:, 0]) < arm * .8) & (np.abs(P[:, 0]) > .02)
    Q = P[m]
    ys = np.linspace((hips + neck) / 2, neck, 40)
    best = None
    for a, b in zip(ys, ys[1:]):
        s = Q[(Q[:, 1] >= a) & (Q[:, 1] < b)]
        if len(s) and (best is None or s[:, 2].max() > best[0]):
            best = (s[:, 2].max(), (a + b) / 2)
    stand = float(glbmesh.load(head_file)["P"][:, 1].max())
    return best[1] / stand, stand


def annotate(src, dst, sex, stand, center_y, height, size, measured, labels):
    """Lines across a cell at the reference's landmarks (blue), the measured chest front (red); pitch 0, so heights map straight."""
    im = Image.open(src).convert("RGBA")
    dr = ImageDraw.Draw(im)
    w, h = im.size
    scale = h / (height * max(1.0, size[0] / size[1]) * (size[1] / max(size)))

    def py(y):
        return h / 2 - (y - center_y) * h / height

    for key, label in MARKS[sex]:
        y = py(L.REF[sex][key] * stand)
        for x in range(0, w, 8):
            dr.line([(x, y), (x + 4, y)], fill=(40, 70, 200, 255), width=1)
        if labels:
            dr.text((3, y - 13), label, fill=(40, 70, 200, 255), font=S.font(11))
    y = py(measured * stand)
    dr.line([(w * .2, y), (w * .8, y)], fill=(210, 40, 40, 255), width=2)
    del scale
    im.save(dst)


def sheet(name):
    sex = "f" if name == "heroine" else "m"
    sx = "women" if sex == "f" else "men"
    specs = [ST.spec(name, k, "B", o, ref=r) for k in ("slim", "medium", "muscular") for o, r in (("bare", True), ("bare", False), ("shirt", True))]
    built = ST.build_light(specs)
    cols = [("medium", "standard: front", 0), ("medium", "standard: three-quarter", 40), ("medium", "standard: side", 90),
            ("slim", "slight: front", 0), ("slim", "slight: side", 90), ("muscular", "broad: front", 0), ("muscular", "broad: side", 90)]
    rows = [("today\n(its shirt)", lambda k: ST.today(name, k, "shirt")),
            ("light mesh,\ntoday's\nheights", lambda k: built[ST.spec(name, k, "B", "bare", ref=False)][0]),
            ("light mesh,\nreference\nheights", lambda k: built[ST.spec(name, k, "B", "bare")][0]),
            ("the same in\nits shirt", lambda k: built[ST.spec(name, k, "B", "shirt")][0])]
    size = (240, 400)
    cells, names, measured = [], [], {}
    for label, body in rows:
        row = []
        for kind, cl, yaw in cols:
            files = ST.figure_files(name, body(kind))
            st = pk.stand_of(files)
            share, _ = chest_front(files[-1], files[0])
            measured[(" ".join(label.split("\n")), kind)] = round(share, 3)
            fig = pk.Figure(files)
            raw = f"{SH.CELLS}/{SH.key(files, [os.path.getmtime(f) for f in files], 'rest', yaw, 'prop', size)}.png"
            if not os.path.exists(raw):
                c = V.cell(fig, "rest", 0.0, raw, yaw=yaw, pitch=0.0, stand=st, size=size)
                c["center"][1] = st * .5
                cells.append(c)
            row.append((raw, st, share))
        names.append(row)
    os.makedirs(SH.CELLS, exist_ok=True)
    S.render(cells, f"{OUT}/tmp")
    grid = []
    for r, row in enumerate(names):
        g = []
        for c, (raw, st, share) in enumerate(row):
            dst = raw[:-4] + f"_lines_{sex}.png"
            annotate(raw, dst, sex, st, st * .5, st * 1.08, size, share, labels=(c == 0))
            g.append(dst)
        grid.append(g)
    out = f"{OUT}/sheets/3_proportions_{sx}.png"
    S.compose(grid, out, title=f"Proportions, {sx}: blue = the reference's landmarks, red = the chest's measured front ({'the bust' if sex == 'f' else 'the chest'})",
              col_labels=[c[1] for c in cols], row_labels=[r[0] for r in rows], cell=(190, 317), label_w=110)
    return out, {f"{k[0]} ({k[1]})": v for k, v in measured.items()}


if __name__ == "__main__":
    res = {}
    for n in ("hero", "heroine"):
        p, m = sheet(n)
        res[n] = m
        print("wrote", p)
    json.dump(res, open(f"{OUT}/proportions.json", "w"), indent=1)
    print(json.dumps(res, indent=1))
