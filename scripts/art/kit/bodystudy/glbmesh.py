"""Read a kit glb's mesh: positions, normals, joints, weights, colours (material colour x COLOR_0), triangles."""
import os, sys, numpy as np
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import kitlib

def load(path):
    j, b = kitlib.read_glb(path)
    P, N, J, W, C, T = [], [], [], [], [], []
    base = 0
    names = {}
    for m in j["meshes"]:
        for p in m["primitives"]:
            at = p["attributes"]
            pos = kitlib.accessor(j, b, at["POSITION"]).astype(float)
            n = len(pos)
            nor = kitlib.accessor(j, b, at["NORMAL"]).astype(float) if "NORMAL" in at else np.zeros((n, 3))
            jn = kitlib.accessor(j, b, at["JOINTS_0"]).astype(int) if "JOINTS_0" in at else np.zeros((n, 4), int)
            if "WEIGHTS_0" in at:
                a = j["accessors"][at["WEIGHTS_0"]]
                w = kitlib.accessor(j, b, at["WEIGHTS_0"]).astype(float)
                if a.get("normalized"):
                    w /= np.iinfo(kitlib.accessor(j, b, at["WEIGHTS_0"]).dtype).max
            else:
                w = np.zeros((n, 4)); w[:, 0] = 1
            mat = j["materials"][p["material"]]
            col = np.array(mat["pbrMetallicRoughness"].get("baseColorFactor", [1, 1, 1, 1])[:3])
            if "COLOR_0" in at:
                a = j["accessors"][at["COLOR_0"]]
                raw = kitlib.accessor(j, b, at["COLOR_0"])
                c = raw.astype(float)
                if a.get("normalized") and raw.dtype.kind in "ui":
                    c /= np.iinfo(raw.dtype).max
                c = c[:, :3]
            else:
                c = np.ones((n, 3))
            idx = kitlib.accessor(j, b, p["indices"]).reshape(-1, 3) if "indices" in p else np.arange(n).reshape(-1, 3)
            P.append(pos); N.append(nor); J.append(jn); W.append(w); C.append(c * col); T.append(idx + base)
            base += n
    skin = j["skins"][0] if j.get("skins") else None
    return dict(P=np.vstack(P), N=np.vstack(N), J=np.vstack(J), W=np.vstack(W), C=np.vstack(C), T=np.vstack(T), doc=j, bin=b, skin=skin)
