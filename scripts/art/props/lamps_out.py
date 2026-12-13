"""python3 scripts/art/props/lamps_out.py LIBRARY_MODELS_DIR OUT_DIR

Makes the *out* models of the two lamps that had none, from the lit ones in the starter library:

- `wall_lantern_out_3d.glb`: the wall lantern with its panes dark (the texels `mark_glow.MARKED["wall_lantern_3d"]`
  makes glow are darkened to smoked glass, the lantern's own look kept) and nothing marked as glowing.
- `candle_ledge_out_3d.glb`: the candle ledge as its model first was, candles without flames
  (`candle_flames.py` adds the flames to the lit one; this is the model before that), nothing glowing.

Needs Pillow and numpy. Running it again gives the same files.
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

BARE = 1327  # the candle ledge's vertices without flames (candle_flames.py)
GLASS = np.array([34, 30, 28], np.float64)  # a lantern's pane with its light out


def image(j, blob, k):
    v = j["bufferViews"][j["images"][k]["bufferView"]]
    o = v.get("byteOffset", 0)
    return Image.open(io.BytesIO(bytes(blob[o:o + v["byteLength"]])))


def rebuild(j, blob, base_png=None, vertices=None, indices=None):
    """A glb without glow: one material with the colour texture only (replaced by `base_png` (a JPEG) when given),
    the first `vertices` vertices and `indices` indices when given, and only the buffer views it uses."""
    mat = j["materials"][0]
    mat.pop("emissiveTexture", None)
    mat.pop("emissiveFactor", None)
    j["textures"] = j["textures"][:1]
    pieces = []  # (bytes, target) in the order of the views
    for a in j["accessors"]:
        v = j["bufferViews"][a["bufferView"]]
        o = v.get("byteOffset", 0)
        n = {"VEC3": 12, "VEC2": 8, "SCALAR": 2}[a["type"]]
        count = a["count"]
        if vertices is not None:
            count = indices if a["type"] == "SCALAR" else vertices
        a["count"] = count
        pieces.append((bytes(blob[o:o + count * n]), v.get("target")))
    if base_png is None:  # the colour texture as it was
        v = j["bufferViews"][j["images"][0]["bufferView"]]
        o = v.get("byteOffset", 0)
        base_png = bytes(blob[o:o + v["byteLength"]])
    mime = j["images"][0]["mimeType"]
    pieces.append((base_png, None))
    out = bytearray()
    views = []
    for data, target in pieces:
        while len(out) % 4:
            out.append(0)
        views.append({"buffer": 0, "byteOffset": len(out), "byteLength": len(data), **({"target": target} if target else {})})
        out += data
    for i, a in enumerate(j["accessors"]):
        a["bufferView"] = i
        a.pop("byteOffset", None)
    pos = np.frombuffer(bytes(out[views[0]["byteOffset"]:views[0]["byteOffset"] + views[0]["byteLength"]]), np.float32).reshape(-1, 3)
    j["accessors"][0]["min"], j["accessors"][0]["max"] = pos.min(0).tolist(), pos.max(0).tolist()
    j["bufferViews"] = views
    j["images"] = [{"bufferView": len(views) - 1, "mimeType": mime, "name": "Image_0"}]
    return mg.join(j, out)


def wall_lantern(src):
    j, blob = mg.split(open(src, "rb").read())
    base = np.asarray(image(j, blob, 0).convert("RGB")).astype(np.float64)
    w = mg.weights(base, **{**mg.DEFAULTS, **mg.MARKED["wall_lantern_3d"], "min": 130, "hue": 40})[..., None]  # wider than the glow: the panes' fringe too
    # the glass keeps a trace of its own pattern: darkened to the glass colour by its brightness
    dark = GLASS * (0.55 + 0.45 * base.mean(axis=2, keepdims=True) / 255.0)
    out = base * (1 - w) + dark * w
    b = io.BytesIO()
    Image.fromarray(np.clip(out, 0, 255).astype(np.uint8), "RGB").save(b, "JPEG", quality=92)
    return rebuild(j, blob, base_png=b.getvalue())


def candle_ledge(src):
    j, blob = mg.split(open(src, "rb").read())
    n = j["accessors"][0]["count"]
    if n < BARE:
        raise SystemExit(f"{n} vertices: not the candle ledge")
    # the flames were added after the bare model's vertices and indices (4500)
    return rebuild(j, blob, vertices=BARE, indices=4500)


def main(lib, out):
    os.makedirs(out, exist_ok=True)
    for name, make, src in (("wall_lantern_out_3d", wall_lantern, "wall_lantern_3d"), ("candle_ledge_out_3d", candle_ledge, "candle_ledge_3d")):
        data = make(os.path.join(lib, src + ".glb"))
        path = os.path.join(out, name + ".glb")
        open(path, "wb").write(data)
        print(f"{path}: {len(data)} bytes")


if __name__ == "__main__":
    main(*sys.argv[1:3])
