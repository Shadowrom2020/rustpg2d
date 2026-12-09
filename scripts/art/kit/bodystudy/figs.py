"""Several figures side by side: python3 figs.py OUT.png POSE YAWS label=HEAD,BODY[,PIECE...] ... (focus via FOCUS=upper)"""
import os, sys, shutil
import posekit as pk, views as V, sheet as S
out, pose, yaws = sys.argv[1], sys.argv[2], [float(y) for y in sys.argv[3].split(",")]
figs = [a.split("=", 1) for a in sys.argv[4:]]
D = out[:-4] + "_cells"
shutil.rmtree(D, ignore_errors=True)
os.makedirs(D)
focus = os.environ.get("FOCUS") or None
cells, grid = [], []
for k, (label, files) in enumerate(figs):
    files = files.split(",")
    f = pk.Figure(files)
    st = pk.stand_of(files)
    row = []
    for y in yaws:
        c = V.cell(f, pose.split("@")[0], float(pose.split("@")[1]) if "@" in pose else 0.0, f"{D}/{k}_{int(y)}.png", yaw=y, stand=st, focus=focus, size=(260, 400))
        cells.append(c)
        row.append(c["out"])
    grid.append(row)
S.render(cells, "/home/shadowrom/Projects/rust2d/target/kit-body-study/tmp")
# figures as columns, yaws as rows
cols = list(zip(*grid))
S.compose([list(r) for r in cols], out, col_labels=[l for l, _ in figs], cell=(220, 340))
