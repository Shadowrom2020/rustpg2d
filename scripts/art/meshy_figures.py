"""Meshy figures made ready for the game: a rigged Meshy figure (its rig file) and the clip files
bought for it become two small files, the figure and its clips.

usage: python3 meshy_figures.py OUT_DIR ID RIG.glb [CLIP.glb[=NAME]]...

- `OUT_DIR/ID.glb`: the rig file's mesh, skin and skeleton; its texture at most 1024 pixels on a
  side (what the engine loads: `model::TEXTURE_MAX`) as a JPEG of quality 92; no tangents (the
  engine draws none); skin weights as normalized bytes; no animation (the rig's one-frame clip0).
- `OUT_DIR/ID_clips.glb`: the skeleton alone (no mesh, skin or texture) with every clip of the
  clip files, each named after its Meshy action (`Armature|Idle_3|baselayer` -> `Idle_3`, or
  `=NAME`). Keys a channel doesn't need go: a channel that never leaves the bone's rest is left
  out, a constant one keeps one key, and keys that lie on the line between their neighbours
  (rotations within 0.2 degrees, moves within 0.05 % of the figure's height) are dropped.

Every Meshy clip file carries a whole copy of the mesh and its 2048 px texture (3.7 to 4.5 MB):
the figure and its clips together come to about a tenth of one of them. Needs Pillow and numpy.
"""
import io
import json
import math
import os
import struct
import sys

import numpy as np
from PIL import Image

TEXTURE_MAX = 1024
JPEG_QUALITY = 92
ROT_TOL = math.radians(0.2)
MOVE_TOL = 0.0005  # of the figure's height
SCALE_TOL = 0.0005

COMP = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}
NCOMP = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
NP = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}


def read_glb(path):
    b = open(path, "rb").read()
    magic, _version, _length = struct.unpack("<III", b[:12])
    assert magic == 0x46546C67, f"{path}: not a glTF binary"
    off, js, blob = 12, None, b""
    while off < len(b):
        cl, ct = struct.unpack("<II", b[off:off + 8])
        chunk = b[off + 8:off + 8 + cl]
        off += 8 + cl
        if ct == 0x4E4F534A:
            js = json.loads(chunk)
        elif ct == 0x004E4942:
            blob = chunk
    return js, blob


def accessor(js, blob, i):
    """An accessor's values as a (count, n) array."""
    a = js["accessors"][i]
    v = js["bufferViews"][a["bufferView"]]
    fmt, size = COMP[a["componentType"]]
    n = NCOMP[a["type"]]
    stride = v.get("byteStride", size * n)
    start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    out = np.empty((a["count"], n), dtype=NP[a["componentType"]])
    for k in range(a["count"]):
        out[k] = np.frombuffer(blob, dtype=NP[a["componentType"]], count=n, offset=start + k * stride)
    return out


class Writer:
    """A new binary chunk with its buffer views and accessors."""

    def __init__(self):
        self.bin = bytearray()
        self.views = []
        self.accessors = []

    def view(self, data, target=None):
        while len(self.bin) % 4:
            self.bin.append(0)
        v = {"buffer": 0, "byteOffset": len(self.bin), "byteLength": len(data)}
        if target:
            v["target"] = target
        self.bin += data
        self.views.append(v)
        return len(self.views) - 1

    def accessor(self, arr, ctype, kind, target=None, normalized=False, minmax=False):
        arr = np.ascontiguousarray(arr.astype(NP[ctype]))
        a = {"bufferView": self.view(arr.tobytes(), target), "componentType": ctype, "count": int(arr.shape[0]), "type": kind}
        if normalized:
            a["normalized"] = True
        if minmax:
            a["min"] = [float(x) for x in arr.reshape(arr.shape[0], -1).min(axis=0)]
            a["max"] = [float(x) for x in arr.reshape(arr.shape[0], -1).max(axis=0)]
        self.accessors.append(a)
        return len(self.accessors) - 1

    def glb(self, js):
        js["buffers"] = [{"byteLength": len(self.bin)}]
        js["bufferViews"] = self.views
        js["accessors"] = self.accessors
        j = json.dumps(js, separators=(",", ":")).encode()
        j += b" " * (-len(j) % 4)
        b = bytes(self.bin) + b"\0" * (-len(self.bin) % 4)
        out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(j) + 8 + len(b))
        out += struct.pack("<II", len(j), 0x4E4F534A) + j
        out += struct.pack("<II", len(b), 0x004E4942) + b
        return out


def skeleton_nodes(js):
    """The nodes without meshes and skins (the skeleton and its root)."""
    nodes = []
    for n in js["nodes"]:
        n = {k: v for k, v in n.items() if k not in ("mesh", "skin")}
        nodes.append(n)
    return nodes


def figure(rig_js, rig_blob):
    w = Writer()
    js = {"asset": {"version": "2.0", "generator": "R(ust)PG2D meshy_figures.py"}, "scene": rig_js.get("scene", 0), "scenes": rig_js["scenes"], "nodes": rig_js["nodes"]}
    meshes = []
    for m in rig_js["meshes"]:
        prims = []
        for p in m["primitives"]:
            attrs = {}
            for name, i in p["attributes"].items():
                a = rig_js["accessors"][i]
                if name == "TANGENT":
                    continue
                vals = accessor(rig_js, rig_blob, i)
                if name.startswith("WEIGHTS") and a["componentType"] == 5126:
                    s = vals.sum(axis=1, keepdims=True)
                    s[s == 0] = 1
                    q = np.round(vals / s * 255).astype(np.int32)
                    # Each vertex's bytes sum to 255 again (the largest takes the rounding).
                    big = q.argmax(axis=1)
                    q[np.arange(len(q)), big] += 255 - q.sum(axis=1)
                    attrs[name] = w.accessor(q.clip(0, 255), 5121, a["type"], 34962, normalized=True)
                else:
                    attrs[name] = w.accessor(vals, a["componentType"], a["type"], 34962, normalized=a.get("normalized", False), minmax=name == "POSITION")
            q = dict(p)
            q["attributes"] = attrs
            if "indices" in p:
                a = rig_js["accessors"][p["indices"]]
                q["indices"] = w.accessor(accessor(rig_js, rig_blob, p["indices"]).reshape(-1, 1), a["componentType"], "SCALAR", 34963)
            prims.append(q)
        meshes.append({**m, "primitives": prims})
    js["meshes"] = meshes
    skins = []
    for s in rig_js.get("skins", []):
        s = dict(s)
        if "inverseBindMatrices" in s:
            s["inverseBindMatrices"] = w.accessor(accessor(rig_js, rig_blob, s["inverseBindMatrices"]), 5126, "MAT4")
        skins.append(s)
    js["skins"] = skins
    images = []
    for im in rig_js.get("images", []):
        v = rig_js["bufferViews"][im["bufferView"]]
        raw = rig_blob[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]]
        pic = Image.open(io.BytesIO(raw)).convert("RGB")
        if max(pic.size) > TEXTURE_MAX:
            f = TEXTURE_MAX / max(pic.size)
            pic = pic.resize((round(pic.width * f), round(pic.height * f)), Image.LANCZOS)
        buf = io.BytesIO()
        pic.save(buf, "JPEG", quality=JPEG_QUALITY, subsampling=0, optimize=True)
        images.append({"bufferView": w.view(buf.getvalue()), "mimeType": "image/jpeg", "name": im.get("name", "texture")})
    js["images"] = images
    for k in ("materials", "textures", "samplers"):
        if k in rig_js:
            js[k] = rig_js[k]
    return w.glb(js)


def angle(a, b):
    d = abs(float(np.dot(a, b)))
    return 2 * math.acos(min(1.0, d))


def slerp(a, b, f):
    d = float(np.dot(a, b))
    if d < 0:
        b, d = -b, -d
    if d > 0.9995:
        r = a + (b - a) * f
        return r / np.linalg.norm(r)
    th = math.acos(d)
    return (math.sin((1 - f) * th) * a + math.sin(f * th) * b) / math.sin(th)


def reduce(times, vals, path, height):
    """The keys a linear channel needs (indices)."""
    n = len(times)
    if n <= 2:
        return list(range(n))

    def err(i, j, k):
        f = (times[k] - times[i]) / max(times[j] - times[i], 1e-9)
        if path == "rotation":
            return angle(slerp(vals[i], vals[j], f), vals[k]) > ROT_TOL
        tol = MOVE_TOL * height if path == "translation" else SCALE_TOL
        return float(np.abs(vals[i] + (vals[j] - vals[i]) * f - vals[k]).max()) > tol

    keep = [0]
    i = 0
    j = 2
    while j < n:
        if any(err(i, j, k) for k in range(i + 1, j)):
            keep.append(j - 1)
            i = j - 1
        j += 1
    keep.append(n - 1)
    return keep


def clips(rig_js, sources, height):
    w = Writer()
    nodes = skeleton_nodes(rig_js)
    rest = {}
    for k, n in enumerate(nodes):
        rest[(k, "translation")] = np.array(n.get("translation", [0, 0, 0]), dtype=np.float64)
        rest[(k, "rotation")] = np.array(n.get("rotation", [0, 0, 0, 1]), dtype=np.float64)
        rest[(k, "scale")] = np.array(n.get("scale", [1, 1, 1]), dtype=np.float64)
    # The skeleton's units: the clips' moves are in the bones' space (Meshy's armature is scaled
    # by 0.01), so the tolerance for moves follows the hips' height in those units.
    anims, stats = [], []
    for path, name in sources:
        js, blob = read_glb(path)
        assert [n.get("name") for n in js["nodes"]] == [n.get("name") for n in nodes], f"{path}: another skeleton"
        for a in js.get("animations", []):
            clip = name or (a["name"].split("|")[1] if "|" in a["name"] else a["name"])
            samplers, channels, before, after = [], [], 0, 0
            for ch in a["channels"]:
                s = a["samplers"][ch["sampler"]]
                node, tpath = ch["target"]["node"], ch["target"]["path"]
                times = accessor(js, blob, s["input"])[:, 0].astype(np.float64)
                vals = accessor(js, blob, s["output"]).astype(np.float64)
                before += len(times)
                if tpath == "rotation":
                    vals /= np.linalg.norm(vals, axis=1, keepdims=True)
                    # One hemisphere, so slerp and the check agree.
                    for k in range(1, len(vals)):
                        if np.dot(vals[k - 1], vals[k]) < 0:
                            vals[k] = -vals[k]
                r = rest[(node, tpath)]
                same = lambda v: (angle(v, r) <= ROT_TOL) if tpath == "rotation" else float(np.abs(v - r).max()) <= (MOVE_TOL * height if tpath == "translation" else SCALE_TOL)
                if all(same(v) for v in vals):
                    continue
                if s.get("interpolation", "LINEAR") == "LINEAR":
                    keep = reduce(times, vals, tpath, height)
                else:
                    keep = list(range(len(times)))
                if len(keep) == 2 and (angle(vals[keep[0]], vals[keep[1]]) <= ROT_TOL if tpath == "rotation" else float(np.abs(vals[keep[0]] - vals[keep[1]]).max()) <= 1e-6):
                    keep = keep[:1]
                after += len(keep)
                t = times[keep].reshape(-1, 1)
                v = vals[keep]
                inp = w.accessor(t, 5126, "SCALAR", minmax=True)
                out = w.accessor(v, 5126, "VEC4" if tpath == "rotation" else "VEC3")
                samplers.append({"input": inp, "output": out, "interpolation": s.get("interpolation", "LINEAR")})
                channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": tpath}})
            # A clip keeps its length: a key at its last time on the first channel that lost it.
            end = max(float(accessor(js, blob, s["input"])[:, 0].max()) for s in a["samplers"])
            if not any(w.accessors[sm["input"]]["max"][0] >= end - 1e-6 for sm in samplers) and samplers:
                sm = samplers[0]
                t = np.append(np.array([x for x in _floats(w, sm["input"])]), end).reshape(-1, 1)
                v = np.vstack([_vecs(w, sm["output"]), _vecs(w, sm["output"])[-1:]])
                sm["input"] = w.accessor(t, 5126, "SCALAR", minmax=True)
                sm["output"] = w.accessor(v, 5126, w.accessors[sm["output"]]["type"])
            anims.append({"name": clip, "samplers": samplers, "channels": channels})
            stats.append(f"{clip}: {len(channels)} channels, {before} -> {after} keys, {end:.2f} s")
    js = {"asset": {"version": "2.0", "generator": "R(ust)PG2D meshy_figures.py"}, "scene": rig_js.get("scene", 0), "scenes": rig_js["scenes"], "nodes": nodes, "animations": anims}
    return w.glb(js), stats


def _floats(w, i):
    a = w.accessors[i]
    v = w.views[a["bufferView"]]
    return np.frombuffer(bytes(w.bin[v["byteOffset"]:v["byteOffset"] + v["byteLength"]]), dtype=np.float32)


def _vecs(w, i):
    a = w.accessors[i]
    return _floats(w, i).reshape(a["count"], NCOMP[a["type"]])


def main():
    if len(sys.argv) < 4:
        print(__doc__)
        sys.exit(1)
    out, ident, rig = sys.argv[1], sys.argv[2], sys.argv[3]
    sources = []
    for arg in sys.argv[4:]:
        path, _, name = arg.partition("=")
        sources.append((path, name or None))
    os.makedirs(out, exist_ok=True)
    js, blob = read_glb(rig)
    # The hips' height in the bones' units (the moves' tolerance).
    names = [n.get("name") for n in js["nodes"]]
    hips = js["nodes"][names.index("Hips")] if "Hips" in names else {}
    height = 2 * abs(hips.get("translation", [0, 50, 0])[1]) or 100.0
    data = figure(js, blob)
    open(os.path.join(out, f"{ident}.glb"), "wb").write(data)
    print(f"{ident}.glb: {len(data) // 1024} KB")
    if sources:
        data, stats = clips(js, sources, height)
        open(os.path.join(out, f"{ident}_clips.glb"), "wb").write(data)
        print(f"{ident}_clips.glb: {len(data) // 1024} KB")
        for s in stats:
            print("  " + s)


if __name__ == "__main__":
    main()
