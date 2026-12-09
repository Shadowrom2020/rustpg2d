"""python3 scripts/art/props/candle_flames.py IN.glb OUT.glb

The candle ledge's model had candles without flames (its texture holds painted flames at the bottom edge that
no triangle shows). This puts a small flame, a pointed bipyramid, over each candle's top (the highest points of
each cluster of vertices above the ledge), its texture coordinates on a bright flame texel of the colour
texture, and marks the glow with `mark_glow.MARKED["candle_ledge_3d"]` (flames at full strength, the wax
faintly). A model that has the flames already (more than 1327 vertices) is only marked again.
"""
import io
import json
import os
import struct
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mark_glow as mg  # noqa: E402

BARE = 1327  # the vertices of the model without flames
FLAME_H, FLAME_R, GAP = 0.085, 0.022, 0.006


def read(j, blob, i):
    a = j["accessors"][i]
    v = j["bufferViews"][a["bufferView"]]
    o = v.get("byteOffset", 0)
    n = {"VEC3": 3, "VEC2": 2, "SCALAR": 1}[a["type"]]
    dt = np.uint16 if a["componentType"] == 5123 else np.float32
    return np.frombuffer(bytes(blob[o:o + a["count"] * n * np.dtype(dt).itemsize]), dt).reshape(-1, n).copy()


def tops(P):
    """(x, y, z) of each candle's top: clusters of the vertices above the ledge's rim."""
    cs = []
    for p in P[P[:, 1] > 0.62]:
        for c in cs:
            if abs(c[0][0] - p[0]) < 0.1 and abs(c[0][2] - p[2]) < 0.1:
                c.append(p)
                break
        else:
            cs.append([p])
    out = []
    for c in cs:
        c = np.array(c)
        top = c[c[:, 1] >= c[:, 1].max() - 0.02]
        out.append((top[:, 0].mean(), c[:, 1].max(), top[:, 2].mean()))
    return out


def main():
    src, dst = sys.argv[1:3]
    glb = open(src, "rb").read()
    j, blob = mg.split(glb)
    P, N, U, I = (read(j, blob, i) for i in range(4))
    if len(P) == BARE:
        view = j["bufferViews"][j["images"][0]["bufferView"]]
        o = view.get("byteOffset", 0)
        rgb = np.asarray(Image.open(io.BytesIO(bytes(blob[o:o + view["byteLength"]]))).convert("RGB"))
        w = mg.weights(rgb, **{k: v for k, v in mg.MARKED["candle_ledge_3d"].items()})
        ys, xs = np.nonzero(w > 0.99)
        k = len(ys) // 2
        uv = ((xs[k] + 0.5) / rgb.shape[1], (ys[k] + 0.5) / rgb.shape[0])
        P, N, U, I = list(P), list(N), list(U), list(I.reshape(-1))
        for x, y, z in sorted(tops(np.array(P))):
            base = len(P)
            ring = [(FLAME_R, 0), (0, FLAME_R), (-FLAME_R, 0), (0, -FLAME_R)]
            P.append(np.array([x, y + GAP, z], np.float32))
            P.append(np.array([x, y + GAP + FLAME_H, z], np.float32))
            for dx, dz in ring:
                P.append(np.array([x + dx, y + GAP + FLAME_H * 0.3, z + dz], np.float32))
            for p in P[base:]:
                N.append(np.array([0, 1, 0], np.float32))
                U.append(np.array(uv, np.float32))
            for r in range(4):
                a, b = base + 2 + r, base + 2 + (r + 1) % 4
                I += [base, b, a, base + 1, a, b]
        P, N, U = (np.array(v, np.float32) for v in (P, N, U))
        I = np.array(I, np.uint16)
        # lay the arrays after the old buffer and point the accessors at them
        for i, arr in enumerate((P, N, U, I)):
            data = arr.tobytes()
            while len(blob) % 4:
                blob.append(0)
            j["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), **({"target": 34963} if i == 3 else {"target": 34962})})
            blob += data
            a = j["accessors"][i]
            a["bufferView"], a["count"] = len(j["bufferViews"]) - 1, len(arr)
            a.pop("max", None)
            a.pop("min", None)
        j["accessors"][0]["min"] = P.min(0).tolist()
        j["accessors"][0]["max"] = P.max(0).tolist()
        glb = mg.join(j, blob)
    out, _, _, lit = mg.mark(glb, **mg.MARKED["candle_ledge_3d"])
    open(dst, "wb").write(out)
    print(f"{lit} texels glow; {dst}")


if __name__ == "__main__":
    main()
