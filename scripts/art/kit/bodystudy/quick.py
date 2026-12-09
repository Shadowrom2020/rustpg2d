"""Quick look at a few glbs on a head: python3 quick.py OUT.png HEAD.glb BODY.glb [poses]"""
import sys, os, shutil
import posekit as pk, views as V, sheet as S
out, files = sys.argv[1], sys.argv[2:]
D = out[:-4] + "_cells"
shutil.rmtree(D, ignore_errors=True)
os.makedirs(D)
f = pk.Figure(files)
st = pk.stand_of(files)
cells = []
for i, (p, t, l) in enumerate(V.POSES):
    cells.append(V.cell(f, p, t, f"{D}/a{i}.png", yaw=25, stand=st))
cells.append(V.cell(f, "rest", 0, f"{D}/front.png", yaw=0, focus="upper", size=(300, 420), stand=st))
cells.append(V.cell(f, "rest", 0, f"{D}/side.png", yaw=90, focus="upper", size=(300, 420), stand=st))
cells.append(V.cell(f, "raised", 0, f"{D}/sh.png", yaw=-50, focus="upper", size=(300, 420), stand=st))
cells.append(V.cell(f, "rest", 0, f"{D}/hd.png", yaw=-90, focus="hand", size=(300, 420), stand=st))
cells.append(V.cell(f, "rest", 0, f"{D}/hd2.png", yaw=-20, focus="hand", size=(300, 420), stand=st))
S.render(cells, "/home/shadowrom/Projects/rust2d/target/kit-body-study/tmp")
S.compose([[c["out"] for c in cells[:5]], [c["out"] for c in cells[5:]]], out, cell=(300, 420))
