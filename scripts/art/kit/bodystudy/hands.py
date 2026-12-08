"""Close-ups of the hands: python3 hands.py OUT.png [outfit] — each hand kind, with a handle where the engine puts one, from three sides."""
import os, sys, shutil
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import lowpoly as L, posekit as pk, views as V, sheet as S
out = sys.argv[1]
outfit = sys.argv[2] if len(sys.argv) > 2 else "bare"
D = out[:-4] + "_cells"
shutil.rmtree(D, ignore_errors=True)
os.makedirs(D)
rows, labels = [], []
for hk in ("mitten", "open", "grip"):
    for handle in (False, True):
        b = L.Body("hero", "medium", "B", outfit, hand=hk, handle=handle)
        g = f"{D}/{hk}_{handle}.glb"
        b.export(g)
        f = pk.Figure([pk.LIB + "/hero.glb", g])
        cells = [V.cell(f, "rest", 0, f"{D}/{hk}_{handle}_{y}.png", yaw=y, focus="hand", size=(260, 300), pitch=10) for y in (-90, -20, 60, 180)]
        S.render(cells, "/home/shadowrom/Projects/rust2d/target/kit-body-study/tmp")
        rows.append([c["out"] for c in cells])
        labels.append(f"{hk}\n{'handle' if handle else 'empty'}")
S.compose(rows, out, row_labels=labels, col_labels=["outside", "front", "inside", "back"], cell=(260, 300), label_w=90)
