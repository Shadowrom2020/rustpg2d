"""A figure made from a supplied base mesh (`base/`, the user's own: rigged, its weights and clips): read, scaled to the kit's height,
cut, its hands closed, its pictures reduced, and written as the kit's files. `bodies.py` holds each body's numbers; `garments.py`
dresses it; `headpieces.py` makes its hair, beards and headwear; `meshclips.py` its clip file.

Everything here is numpy, positions in glTF's axes (Y up, +Z the figure's front, +X its left), in the model's units after scaling.

- **Bones by group** (`GROUPS`): the zones a garment table names (figure.py's outfits: chest, waist, pelvis, upper, fore, hand, thigh,
  shin, foot), found from each vertex's heaviest bone; a limb's vertex also has `t`, how far along its bone (0 at its joint, 1 at the
  next).
- **Cuts** (`Body.cut`): triangles split along a field's zero line, on edges whose ends both pass a test, so neighbours agree (no
  T-junctions). A zone's border and a colour's edge on a garment are cuts, so they are straight and clean.
- **The hands** (`Body.close_hands`): the supplied hands are open and have no finger bones, so the fingers are curled once, in the rest
  mesh, round the line the engine puts a handle on (the hand bone's thumb axis through the grip point, `grip_point`), the thumb turned in
  over it: every clip then holds them closed, and a handle passes through the fist. The grip point goes into the definition (`grip`).
- **Pictures**: only the colour picture is kept (1024 px; the normal and metal/roughness pictures are not drawn by the engine), the skin
  and the painted hair found by colour into masks (`skin_mask`, `hair_mask`) for the masked colour features."""
import io
import json
import os
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from kitlib import write_whole  # noqa: E402
from maker import MAKER  # noqa: E402

NCOMP = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
DT = {5126: "<f4", 5123: "<u2", 5121: "u1", 5125: "<u4", 5120: "i1", 5122: "<i2"}
GENERATOR = f"{MAKER} (meshbody)"

# The zones of the kit's garment tables (`figure.py` outfits) by the bones that move them.
GROUPS = {
    "head": ["Head", "head_end", "headfront", "neck"],
    "chest": ["Spine", "Spine01", "LeftShoulder", "RightShoulder"],
    "waist": ["Spine02"],
    "pelvis": ["Hips"],
    "upper": ["LeftArm", "RightArm"], "fore": ["LeftForeArm", "RightForeArm"],
    "hand": ["LeftHand", "LeftHand_End", "RightHand", "RightHand_End"],
    "thigh": ["LeftUpLeg", "RightUpLeg"], "shin": ["LeftLeg", "RightLeg"],
    "foot": ["LeftFoot", "RightFoot", "LeftToeBase", "RightToeBase", "LeftToe_end", "RightToe_end"],
    # (no bone's: a race's horns, taken out of the head's zone where head pieces are fitted, `meshprep.horn_mask`)
    "horn": [],
}
ZONES = list(GROUPS)
# A limb zone's bone and the joint its `t` runs to, per side.
LIMBS = {"upper": ("Arm", "ForeArm"), "fore": ("ForeArm", "Hand"), "hand": ("Hand", "Hand_End"), "thigh": ("UpLeg", "Leg"), "shin": ("Leg", "Foot"),
         "foot": ("Foot", "Toe_end")}


def qmat(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def trs(n):
    M = np.eye(4)
    M[:3, :3] = qmat(n.get("rotation", [0, 0, 0, 1])) @ np.diag(n.get("scale", [1, 1, 1]))
    M[:3, 3] = n.get("translation", [0, 0, 0])
    return M


def unit(v):
    n = np.linalg.norm(v, axis=-1, keepdims=True)
    return v / np.maximum(n, 1e-12)


def vertex_normals(P, T):
    n = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    N = np.zeros_like(P)
    for c in range(3):
        np.add.at(N, T[:, c], n)
    return unit(N)


def weld(P, eps=1e-5):
    """Index of each point's first twin by position (texture seams split vertices)."""
    key = np.round(P / eps).astype(np.int64)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    return first[inv.ravel()]


class Glb:
    """A `.glb` read: its JSON, binary chunk, nodes and accessors."""

    def __init__(self, path):
        b = open(path, "rb").read()
        jl = struct.unpack("<I", b[12:16])[0]
        self.j = json.loads(b[20:20 + jl])
        bl = struct.unpack("<I", b[20 + jl:24 + jl])[0]
        self.bin = b[28 + jl:28 + jl + bl]
        self.nodes = self.j["nodes"]
        self.names = [n.get("name", "") for n in self.nodes]
        self.parent = {c: i for i, n in enumerate(self.nodes) for c in n.get("children", [])}

    def acc(self, i):
        a = self.j["accessors"][i]
        bv = self.j["bufferViews"][a["bufferView"]]
        n = NCOMP[a["type"]]
        dt = np.dtype(DT[a["componentType"]])
        off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        x = np.frombuffer(self.bin, dtype=dt, count=a["count"] * n, offset=off).reshape(a["count"], n)
        x = x.astype(float) if a["componentType"] == 5126 else x.astype(np.int64)
        if a.get("normalized"):
            # (signed ones too: `compact_models` stores a clip's rotations as normalized 16-bit numbers)
            x = x / {5120: 127.0, 5121: 255.0, 5122: 32767.0, 5123: 65535.0}[a["componentType"]]
            x = np.maximum(x, -1.0)
        return x

    def view_bytes(self, i):
        bv = self.j["bufferViews"][i]
        o = bv.get("byteOffset", 0)
        return self.bin[o:o + bv["byteLength"]]

    def base_colour(self):
        """The colour picture's bytes (the first material's base colour texture)."""
        t = self.j["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
        return self.view_bytes(self.j["images"][self.j["textures"][t]["source"]]["bufferView"])

    def clips(self):
        """{name: [(node, path, times, values, interpolation)]}."""
        out = {}
        for a in self.j.get("animations", []):
            tracks = []
            for ch in a["channels"]:
                s = a["samplers"][ch["sampler"]]
                tracks.append((ch["target"]["node"], ch["target"]["path"], self.acc(s["input"])[:, 0], self.acc(s["output"]), s.get("interpolation", "LINEAR")))
            out[a["name"]] = tracks
        return out


class Body:
    """A supplied base mesh scaled to `height` (model units, the figure's standing height): its mesh (P N UV J W T), skeleton (nodes,
    joints, inverse binds) and clips, all scaled alike."""

    def __init__(self, path, height, spec=None):
        g = Glb(path)
        self.src = g
        prim = g.j["meshes"][0]["primitives"][0]
        at = prim["attributes"]
        P = g.acc(at["POSITION"])
        k = height / (P[:, 1].max() - P[:, 1].min())
        self.k = k
        self.P = P * k
        self.N = unit(g.acc(at["NORMAL"]))
        self.UV = g.acc(at["TEXCOORD_0"])
        self.J = g.acc(at["JOINTS_0"]).astype(int)
        W = g.acc(at["WEIGHTS_0"])
        self.W = W / np.maximum(W.sum(1, keepdims=True), 1e-9)
        self.T = g.acc(prim["indices"]).reshape(-1, 3).astype(int)
        self.nodes = []
        for n in g.nodes:
            n = {kk: v for kk, v in n.items()}
            if "translation" in n:
                n["translation"] = [float(x) * k for x in n["translation"]]
            self.nodes.append(n)
        self.names = g.names
        self.parent = g.parent
        skin = g.j["skins"][0]
        self.joints = skin["joints"]
        ibm = g.acc(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).copy()
        ibm[:, :3, 3] *= k
        self.ibm = ibm
        self.jnames = [self.names[j] for j in self.joints]
        self.mesh_node = next(i for i, n in enumerate(self.nodes) if "mesh" in n)
        self.rest = self.world()
        groups = {b: z for z, bones in GROUPS.items() for b in bones}
        self.zone_of_joint = np.array([ZONES.index(groups.get(n, "chest")) for n in self.jnames])
        self._labels()
        if spec:
            # (what a race's file needs first: split corners welded, a scaled armature folded in, end bones, the clips' names)
            import meshprep
            meshprep.prepare(self, spec)

    # -- the skeleton --
    def world(self, local=None):
        W = [None] * len(self.nodes)

        def w(i):
            if W[i] is None:
                L = local[i] if local is not None and local[i] is not None else trs(self.nodes[i])
                p = self.parent.get(i)
                W[i] = (w(p) @ L) if p is not None else L
            return W[i]
        for i in range(len(self.nodes)):
            w(i)
        return np.array(W)

    def joint(self, name):
        return self.rest[self.names.index(name)][:3, 3]

    def height(self):
        return self.P[:, 1].max() - self.P[:, 1].min()

    # -- labels: each vertex's zone, side and how far along its limb --
    def _labels(self):
        heavy = self.J[np.arange(len(self.P)), np.argmax(self.W, 1)]
        self.zone = self.zone_of_joint[heavy]
        self.side = np.where(self.P[:, 0] >= 0, "Left", "Right")
        self.weld = weld(self.P)

    def along(self, zone, P, side=None):
        """How far points are along their side's bone of a limb zone (0 its joint, 1 the next), and their distance from that line."""
        a_name, b_name = LIMBS[zone]
        sides = np.where(P[:, 0] >= 0, "Left", "Right") if side is None else np.full(len(P), side)
        t = np.zeros(len(P))
        d = np.zeros(len(P))
        for s in ("Left", "Right"):
            m = sides == s
            if not m.any():
                continue
            a, b = self.joint(s + a_name), self.joint(s + b_name)
            ab = b - a
            tt = ((P[m] - a) @ ab) / (ab @ ab)
            t[m] = tt
            d[m] = np.linalg.norm(P[m] - (a + np.clip(tt, 0, 1)[:, None] * ab), axis=1)
        return t, d

    def add_vertex(self, a, b, t, cache):
        key = (min(a, b), max(a, b), round(t if a < b else 1 - t, 6))
        if key in cache:
            return cache[key]
        lerp = lambda X: X[a] + (X[b] - X[a]) * t  # noqa: E731
        w = {}
        for c in range(4):
            w[self.J[a, c]] = w.get(self.J[a, c], 0) + self.W[a, c] * (1 - t)
            w[self.J[b, c]] = w.get(self.J[b, c], 0) + self.W[b, c] * t
        top = sorted(w.items(), key=lambda kv: -kv[1])[:4]
        top += [(0, 0.0)] * (4 - len(top))
        ww = np.array([v for _, v in top])
        self.P = np.vstack([self.P, lerp(self.P)])
        self.N = np.vstack([self.N, unit(lerp(self.N))])
        self.UV = np.vstack([self.UV, lerp(self.UV)])
        self.J = np.vstack([self.J, [j for j, _ in top]])
        self.W = np.vstack([self.W, ww / max(ww.sum(), 1e-9)])
        self.zone = np.append(self.zone, self.zone[a] if t < .5 else self.zone[b])
        self.side = np.append(self.side, self.side[a])
        cache[key] = len(self.P) - 1
        return cache[key]

    def cut(self, field, where):
        """Splits the triangles along field(P) = 0 on edges whose two ends pass `where` (a mask over the vertices)."""
        f = field(self.P)
        ok = where
        cache = {}
        out = []
        for tri in self.T:
            cuts = {}
            for k in range(3):
                a, b = tri[k], tri[(k + 1) % 3]
                if ok[a] and ok[b] and (f[a] < 0) != (f[b] < 0) and abs(f[a] - f[b]) > 1e-12:
                    t = f[a] / (f[a] - f[b])
                    if 1e-4 < t < 1 - 1e-4:
                        cuts[k] = self.add_vertex(a, b, t, cache)
            if not cuts:
                out.append(tri)
            elif len(cuts) == 1:
                (k, v), = cuts.items()
                a, b, c = tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]
                out += [[a, v, c], [v, b, c]]
            else:
                k = next(k for k in range(3) if k not in cuts)
                a, b, c = tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]
                vb, va = cuts[(k + 1) % 3], cuts[(k + 2) % 3]
                out += [[c, va, vb], [a, b, vb], [a, vb, va]]
        self.T = np.array(out)
        self.weld = weld(self.P)

    def in_zones(self, *zones):
        return np.isin(self.zone, [ZONES.index(z) for z in zones])

    def cut_limb(self, zone, t, extra=()):
        """A cut square to a limb's bones at `t` along them, on the vertices of that zone (and `extra` zones beside it)."""
        where = self.in_zones(zone, *extra)
        self.cut(lambda P: self.along(zone, P)[0] - t, where)

    def tri_zone(self):
        """Each triangle's zone (the most of its corners')."""
        z = self.zone[self.T]
        return np.array([np.bincount(r, minlength=len(ZONES)).argmax() for r in z])

    def copy(self):
        return _copy(self)

    # -- the hands --
    def hand_frame(self, side):
        """The hand's frame at rest: its joint `o`, along the hand `u`, the engine's grip axis `t` (the hand bone's local axis that points
        most to the front, square to the forearm: `render/model.rs` HandBone), and `p` toward the palm (square to both, toward the body's
        middle)."""
        node = self.names.index(f"{side}Hand")
        R = self.rest[node][:3, :3]
        o = self.joint(f"{side}Hand")
        fore = unit(o - self.joint(f"{side}ForeArm"))
        axes = [R @ a for a in np.eye(3)] + [-(R @ a) for a in np.eye(3)]
        across = [unit(a) for a in axes if abs(unit(a) @ fore) < 0.7]
        t = max(across, key=lambda a: a[2])
        u = unit(self.joint(f"{side}Hand_End") - o)
        t = unit(t - (t @ u) * u)
        p = np.cross(t, u)
        if p @ (np.array([0.0, o[1], o[2]]) - o) < 0:
            p = -p
        # the engine's palm axis: square to the thumb axis and the forearm, toward the middle
        pe = np.cross(max(across, key=lambda a: a[2]), fore)
        if pe @ (np.array([0.0, o[1], o[2]]) - o) < 0:
            pe = -pe
        return o, u, p, t, fore, unit(pe)

    def close_hands(self, spec):
        """Curls each hand's fingers into a fist round the grip line (rest mesh only) and returns the grip point for the definition:
        (along the forearm past the wrist, toward the palm) in parts of the standing height."""
        H = self.height()
        grips = []
        for side in ("Left", "Right"):
            o, u, p, t, fore, pe = self.hand_frame(side)
            hand_len = np.linalg.norm(self.joint(f"{side}Hand_End") - o)
            knuckle = spec["knuckle"] * hand_len
            radius = spec["radius"] * hand_len
            hand = self.in_zones("hand") & (self.side == side)
            d = self.P - o
            s, h, w = d @ u, d @ p, d @ t
            thumb = hand & (w > spec["thumb_side"] * hand_len) & (s < knuckle + 0.06 * hand_len)
            fing = hand & (s > knuckle) & ~thumb
            P, N = self.P.copy(), self.N.copy()
            for i in np.where(fing)[0]:
                sp = s[i] - knuckle
                th = min(sp / radius, spec["curl"])
                rest = max(sp - radius * spec["curl"], 0)
                r = radius - h[i]
                sn = knuckle + r * np.sin(th) + rest * np.cos(th)
                hn = radius - r * np.cos(th) + rest * np.sin(th)
                P[i] = o + sn * u + hn * p + w[i] * t
                N[i] = rot(t, th if np.cross(t, u) @ p > 0 else -th) @ N[i]
            R = rot(u, spec["thumb"] if np.cross(t, p) @ u > 0 else -spec["thumb"])
            P[thumb] = o + (R @ (self.P[thumb] - o).T).T
            N[thumb] = (R @ N[thumb].T).T
            self.P, self.N = P, N
            hole = o + knuckle * u + radius * p
            grips.append(((hole - o) @ fore / H, (hole - o) @ pe / H))
        self.weld = weld(self.P)
        g = np.mean(grips, 0)
        return [round(float(g[0]), 4), round(float(g[1]), 4)]


def _copy(b):
    import copy
    c = copy.copy(b)
    for k in ("P", "N", "UV", "J", "W", "T", "zone", "side", "weld"):
        setattr(c, k, getattr(b, k).copy())
    return c


def rot(axis, a):
    axis = unit(np.asarray(axis, float))
    K = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K


# -- pictures --
def colour_picture(body, size=1024):
    """The base colour picture at `size`, the space between its UV islands filled with the islands' own colours (Meshy leaves it black:
    the mipmaps would bleed the black into the islands' edges as dark seams at a distance; the engine's import mends the same)."""
    from PIL import Image
    img = Image.open(io.BytesIO(body.src.base_colour())).convert("RGB").resize((size, size), Image.LANCZOS)
    return Image.fromarray(fill_between_islands(np.asarray(img), islands(body, size)))


def islands(body, size, margin=2):
    """Where the body's UV triangles lie on a `size` picture (with `margin` pixels round them): a boolean mask."""
    from PIL import Image, ImageDraw
    m = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(m)
    for t in body.T:
        d.polygon([(float(body.UV[k][0]) * size, float(body.UV[k][1]) * size) for k in t], fill=255, outline=255)
    a = np.asarray(m) > 0
    for _ in range(margin):
        g = a.copy()
        g[1:] |= a[:-1]
        g[:-1] |= a[1:]
        g[:, 1:] |= a[:, :-1]
        g[:, :-1] |= a[:, 1:]
        a = g
    return a


def fill_between_islands(rgb, keep):
    """`rgb` with every pixel outside `keep` filled from the kept ones nearby (push-pull: masked averages down a pyramid of halves,
    the holes of each level taken from the coarser one); the kept pixels unchanged."""
    levels = [(rgb.astype(np.float64), keep.astype(np.float64))]
    while min(levels[-1][1].shape) > 1:
        c, w = levels[-1]
        hh, ww = (c.shape[0] + 1) // 2 * 2, (c.shape[1] + 1) // 2 * 2
        c = np.pad(c, ((0, hh - c.shape[0]), (0, ww - c.shape[1]), (0, 0)))
        w = np.pad(w, ((0, hh - w.shape[0]), (0, ww - w.shape[1])))
        cw = (c * w[..., None]).reshape(hh // 2, 2, ww // 2, 2, 3).sum((1, 3))
        n = w.reshape(hh // 2, 2, ww // 2, 2).sum((1, 3))
        levels.append((cw / np.maximum(n, 1e-9)[..., None], (n > 0).astype(np.float64)))
    c = levels[-1][0]
    for fine, w in reversed(levels[:-1]):
        up = c.repeat(2, 0).repeat(2, 1)[: fine.shape[0], : fine.shape[1]]
        c = np.where(w[..., None] > 0, fine, up)
    out = c.round().clip(0, 255).astype(np.uint8)
    out[keep] = rgb[keep]
    return out


def skin_mask(img, spec):
    """How much of each texel is skin (0..255): warm (or green, `green`), some saturation, not dark (painted underwear, eyes and brows are
    not), lips and nails left out when `spec` names their colours' tests; feathered by a pixel."""
    from PIL import Image, ImageFilter
    a = np.asarray(img).astype(float) / 255
    mx, mn = a.max(2), a.min(2)
    sat = (mx - mn) / np.maximum(mx, 1e-6)
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    # (a green skin, the half-orcs': green over blue, red not far below green)
    warm = ((g >= b) & (r >= b * 0.85) & (g >= r * 0.9)) if spec.get("green") else (r >= g) & (g >= b * 0.85)
    luma = 0.299 * r + 0.587 * g + 0.114 * b
    k = np.clip((sat - spec.get("sat", 0.10)) / 0.08, 0, 1) * warm * np.clip((luma - spec.get("dark", 0.25)) / 0.1, 0, 1)
    # lips: redder than the skin round them (red over green well above the skin's)
    ratio = r / np.maximum(g, 1e-3)
    base = np.median(ratio[k > 0.5]) if (k > 0.5).any() else 1.3
    lip = np.clip((ratio - base - spec.get("lip", 0.18)) / 0.08, 0, 1)
    k = k * (1 - lip)
    return Image.fromarray((k * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.8)), float(k.mean())


def hair_mask(img, spec):
    """Painted hair and brows: brown or dark and saturated-dark, inside the head's part of the picture (`spec["hair_uv"]`: boxes in
    texture coordinates where the scalp is painted); None when the body has none."""
    from PIL import Image, ImageFilter
    boxes = spec.get("hair_uv")
    if not boxes:
        return None
    a = np.asarray(img).astype(float) / 255
    luma = 0.299 * a[..., 0] + 0.587 * a[..., 1] + 0.114 * a[..., 2]
    k = np.clip((spec.get("hair_luma", 0.42) - luma) / 0.08, 0, 1)
    sel = np.zeros(luma.shape, bool)
    n = luma.shape[0]
    for (u0, v0, u1, v1) in boxes:
        sel[int(v0 * n):int(v1 * n), int(u0 * n):int(u1 * n)] = True
    k = k * sel
    return Image.fromarray((k * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.8))


def image_bytes(img, fmt="PNG", **kw):
    bio = io.BytesIO()
    img.save(bio, fmt, **kw)
    return bio.getvalue()


# -- writing --
class Bin:
    def __init__(self):
        self.data = bytearray()
        self.views = []
        self.accs = []

    def add(self, arr, type_, comp, target=None, minmax=False, normalized=False):
        arr = np.ascontiguousarray(arr)
        self.data += b"\0" * ((4 - len(self.data) % 4) % 4)
        view = {"buffer": 0, "byteOffset": len(self.data), "byteLength": arr.nbytes}
        if target:
            view["target"] = target
        self.data += arr.tobytes()
        self.views.append(view)
        acc = {"bufferView": len(self.views) - 1, "componentType": comp, "count": len(arr), "type": type_}
        if minmax:
            acc["min"] = [float(x) for x in arr.min(0)]
            acc["max"] = [float(x) for x in arr.max(0)]
        if normalized:
            acc["normalized"] = True
        self.accs.append(acc)
        return len(self.accs) - 1

    def raw(self, data):
        self.data += b"\0" * ((4 - len(self.data) % 4) % 4)
        self.views.append({"buffer": 0, "byteOffset": len(self.data), "byteLength": len(data)})
        self.data += data
        return len(self.views) - 1


def write_glb(path, j, data):
    js = json.dumps(j, separators=(",", ":"), sort_keys=True).encode()
    js += b" " * ((4 - len(js) % 4) % 4)
    data = bytes(data) + b"\0" * ((4 - len(data) % 4) % 4)
    total = 12 + 8 + len(js) + 8 + len(data)
    write_whole(path, struct.pack("<4sII", b"glTF", 2, total) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(data), b"BIN\0") + data)
    return os.path.getsize(path)


def skeleton_json(body, b, name, with_mesh=True, bones=()):
    """The body's nodes (scaled) and skin for a file of its skeleton: the mesh node renamed `name`, or left out (a clip file). `bones`:
    joints of the piece's own added after the body's ([(name, parent's name, place at rest)]: sway chains, `sway_bones`), each lying at its
    place unturned at rest; their joint indices follow the body's (`len(body.joints)` on)."""
    nodes = []
    for i, n in enumerate(body.nodes):
        n = {k: v for k, v in n.items() if k in ("name", "children", "translation", "rotation", "scale", "mesh", "skin")}
        if "children" in n:
            n["children"] = list(n["children"])
        if i == body.mesh_node:
            n = {"name": name, "mesh": 0, "skin": 0} if with_mesh else {"name": name}
        nodes.append(n)
    names = [n.get("name") for n in nodes]
    world = {}
    extra_joints, extra_ibm = [], []
    for bname, parent, at in bones:
        pi = names.index(parent)
        pw = body.rest[pi] if pi < len(body.nodes) else world[pi]
        w = np.eye(4)
        w[:3, 3] = at
        local = np.linalg.inv(pw) @ w
        # (unturned at rest: its own turn undoes its parent's)
        q = mat_quat(local[:3, :3])
        nodes.append({"name": bname, "translation": [float(x) for x in local[:3, 3]], "rotation": [float(x) for x in q]})
        k = len(nodes) - 1
        names.append(bname)
        world[k] = w
        nodes[pi].setdefault("children", []).append(k)
        extra_joints.append(k)
        ib = np.eye(4)
        ib[:3, 3] = -np.asarray(at, float)
        extra_ibm.append(ib)
    j = {"asset": {"version": "2.0", "generator": GENERATOR}, "scene": 0, "scenes": [{"nodes": [k for k in range(len(body.nodes)) if k not in body.parent]}], "nodes": nodes}
    if with_mesh:
        ibms = np.r_[body.ibm, np.array(extra_ibm).reshape(-1, 4, 4)] if extra_ibm else body.ibm
        ibm = b.add(ibms.transpose(0, 2, 1).reshape(-1, 16).astype(np.float32), "MAT4", 5126)
        j["skins"] = [{"joints": list(body.joints) + extra_joints, "inverseBindMatrices": ibm}]
    return j


def mat_quat(R):
    """A rotation matrix as a quaternion (x, y, z, w)."""
    t = np.trace(R)
    if t > 0:
        s = np.sqrt(t + 1.0) * 2
        q = [(R[2, 1] - R[1, 2]) / s, (R[0, 2] - R[2, 0]) / s, (R[1, 0] - R[0, 1]) / s, .25 * s]
    elif R[0, 0] > R[1, 1] and R[0, 0] > R[2, 2]:
        s = np.sqrt(1.0 + R[0, 0] - R[1, 1] - R[2, 2]) * 2
        q = [.25 * s, (R[0, 1] + R[1, 0]) / s, (R[0, 2] + R[2, 0]) / s, (R[2, 1] - R[1, 2]) / s]
    elif R[1, 1] > R[2, 2]:
        s = np.sqrt(1.0 + R[1, 1] - R[0, 0] - R[2, 2]) * 2
        q = [(R[0, 1] + R[1, 0]) / s, .25 * s, (R[1, 2] + R[2, 1]) / s, (R[0, 2] - R[2, 0]) / s]
    else:
        s = np.sqrt(1.0 + R[2, 2] - R[0, 0] - R[1, 1]) * 2
        q = [(R[0, 2] + R[2, 0]) / s, (R[1, 2] + R[2, 1]) / s, .25 * s, (R[1, 0] - R[0, 1]) / s]
    q = np.array(q)
    return q / np.linalg.norm(q)


def write_piece(path, body, name, P, N, T, J, W, C=None, UV=None, image=None, mime="image/png", colours=None, prim_of=None, bones=()):
    """A skinned mesh on `body`'s skeleton. Textured: `UV` + `image` (one primitive); or plain colours: `colours` [(r, g, b)] with
    `prim_of` each triangle's index into them (one primitive a colour: the engine makes a palette of them). `C`: the baked shade per
    vertex (a grey, `COLOR_0`). `bones`: joints of its own (`skeleton_json`). Only what the engine reads."""
    b = Bin()
    j = skeleton_json(body, b, name, bones=bones)
    P = np.asarray(P, np.float32)
    J = np.asarray(J)
    T = np.asarray(T, int)
    if image is None:
        # (plain colours: each primitive its own vertices, so the engine, which reads a primitive's whole attributes, gets each once)
        prim_of = np.asarray(prim_of)
        order = np.argsort(prim_of, kind="stable")
        T, prim_of = T[order], prim_of[order]
        Ps, Ns, Js, Ws, Cs, Ts, ranges = [], [], [], [], [], [], []
        n = 0
        for k in range(len(colours)):
            tt = T[prim_of == k]
            if not len(tt):
                continue
            used = np.unique(tt)
            idx = -np.ones(len(P), int)
            idx[used] = np.arange(len(used))
            Ps.append(P[used]); Ns.append(np.asarray(N)[used]); Js.append(J[used]); Ws.append(np.asarray(W)[used])
            if C is not None:
                Cs.append(np.asarray(C)[used])
            Ts.append(idx[tt] + n)
            ranges.append((k, len(used)))
            n += len(used)
        P, N, J, W = np.vstack(Ps), np.vstack(Ns), np.vstack(Js), np.vstack(Ws)
        C = np.concatenate(Cs) if C is not None else None
        return _write_split(path, body, b, j, name, P, N, J, W, C, Ts, ranges, colours)
    attrs = {"POSITION": b.add(P, "VEC3", 5126, 34962, minmax=True), "NORMAL": b.add(unit(np.asarray(N, float)).astype(np.float32), "VEC3", 5126, 34962),
             "JOINTS_0": b.add(J.astype(np.uint8), "VEC4", 5121, 34962)}
    Wq = np.asarray(W, float)
    Wq = Wq / np.maximum(Wq.sum(1, keepdims=True), 1e-9)
    q = np.round(Wq * 255).astype(np.int32)
    q[np.arange(len(q)), q.argmax(1)] += 255 - q.sum(1)
    attrs["WEIGHTS_0"] = b.add(q.clip(0, 255).astype(np.uint8), "VEC4", 5121, 34962, normalized=True)
    if C is not None:
        c = np.c_[np.repeat(np.asarray(C, float)[:, None], 3, 1), np.ones(len(C))]
        attrs["COLOR_0"] = b.add(np.round(c.clip(0, 1) * 255).astype(np.uint8), "VEC4", 5121, 34962, normalized=True)
    T = np.asarray(T, int)
    prims, mats = [], []

    def idx(tt):
        return b.add(tt.ravel().astype(np.uint16 if len(P) < 65535 else np.uint32), "SCALAR", 5123 if len(P) < 65535 else 5125, 34963)
    if image is not None:
        attrs["TEXCOORD_0"] = b.add(np.asarray(UV, np.float32), "VEC2", 5126, 34962)
        v = b.raw(image)
        j["images"] = [{"bufferView": v, "mimeType": mime}]
        j["textures"] = [{"source": 0, "sampler": 0}]
        j["samplers"] = [{"magFilter": 9729, "minFilter": 9987}]
        mats.append({"name": name, "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}})
        prims.append({"attributes": attrs, "indices": idx(T), "material": 0})
    else:
        prim_of = np.asarray(prim_of)
        for k, rgb in enumerate(colours):
            tt = T[prim_of == k]
            if not len(tt):
                continue
            mats.append({"name": "#%02x%02x%02x" % tuple(rgb), "pbrMetallicRoughness": {"baseColorFactor": [rgb[0] / 255, rgb[1] / 255, rgb[2] / 255, 1], "metallicFactor": 0, "roughnessFactor": 1}})
            prims.append({"attributes": attrs, "indices": idx(tt), "material": len(mats) - 1})
    j["materials"] = mats
    j["meshes"] = [{"name": name, "primitives": prims}]
    j["accessors"], j["bufferViews"] = b.accs, b.views
    j["buffers"] = [{"byteLength": len(b.data)}]
    return write_glb(path, j, b.data)


def sub(body, tris):
    """The body's triangles `tris` as a mesh of their own: (P, N, T, J, W, UV, the body's vertex index of each)."""
    T = body.T[tris]
    used = np.unique(T)
    idx = -np.ones(len(body.P), int)
    idx[used] = np.arange(len(used))
    return body.P[used], body.N[used], idx[T], body.J[used], body.W[used], body.UV[used], used


def _write_split(path, body, b, j, name, P, N, J, W, C, Ts, ranges, colours):
    """Plain-coloured primitives, each with its own range of the vertices (attributes per primitive)."""
    prims, mats = [], []
    start = 0
    Wq = np.asarray(W, float)
    Wq = Wq / np.maximum(Wq.sum(1, keepdims=True), 1e-9)
    q = np.round(Wq * 255).astype(np.int32)
    q[np.arange(len(q)), q.argmax(1)] += 255 - q.sum(1)
    q = q.clip(0, 255).astype(np.uint8)
    Nn = unit(np.asarray(N, float)).astype(np.float32)
    for (k, cnt), tt in zip(ranges, Ts):
        sl = slice(start, start + cnt)
        attrs = {"POSITION": b.add(np.asarray(P[sl], np.float32), "VEC3", 5126, 34962, minmax=True), "NORMAL": b.add(Nn[sl], "VEC3", 5126, 34962),
                 "JOINTS_0": b.add(np.asarray(J[sl]).astype(np.uint8), "VEC4", 5121, 34962), "WEIGHTS_0": b.add(q[sl], "VEC4", 5121, 34962, normalized=True)}
        if C is not None:
            c = np.c_[np.repeat(np.asarray(C[sl], float)[:, None], 3, 1), np.ones(cnt)]
            attrs["COLOR_0"] = b.add(np.round(c.clip(0, 1) * 255).astype(np.uint8), "VEC4", 5121, 34962, normalized=True)
        local = (tt - start).ravel()
        ix = b.add(local.astype(np.uint16), "SCALAR", 5123, 34963)
        rgb = colours[k]
        mats.append({"name": "#%02x%02x%02x" % tuple(rgb), "pbrMetallicRoughness": {"baseColorFactor": [rgb[0] / 255, rgb[1] / 255, rgb[2] / 255, 1], "metallicFactor": 0, "roughnessFactor": 1}})
        prims.append({"attributes": attrs, "indices": ix, "material": len(mats) - 1})
        start += cnt
    j["materials"] = mats
    j["meshes"] = [{"name": name, "primitives": prims}]
    j["accessors"], j["bufferViews"] = b.accs, b.views
    j["buffers"] = [{"byteLength": len(b.data)}]
    return write_glb(path, j, b.data)
