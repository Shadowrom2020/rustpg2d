"""python3 scripts/art/props/house_doors.py OUT_DIR: the 3D models of the *Arched front door* (`door_house_arched_3d.glb`
shut, `door_house_arched_open_3d.glb` open), the same bytes each run.

A house draws its own doors (its *Doors and windows*), pictures on its wall. One that can be locked, picked, broken or
opened is a prop placed on that doorway, and must look like the door it covers, or the house shows two. This one is the
picture `door_arched` of the houses' doors as a thin body of its own: the arched stone frame cut along its outline, the leaf
in it; open, the doorway is dark and the leaf stands swung out on its west hinge. A house of a building style sets its doors
into the wall (`crates/engine/src/building/doorway.rs`, 3 world pixels deep): this one stands there too, a little before the
house's own.

Units: two to a world pixel, as the other doors (the models' definitions: `height: 46`, `stand: 92`). The model faces
south, its origin the middle of the prop's hitbox (32 x 8 px) on the ground: the wall's line is at z = 8, the door IN px
behind it."""
import io
import json
import os
import struct
import sys

from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "../../../assets/starter_library/textures/buildings/door_arched.png")
W, H = 240, 368  # the picture: 8 of its pixels to a world pixel
IN, THICK = 2.4, 1.2  # its face behind the wall's line, and how thick it is (world pixels)
LEAF = (50, 60, 191, 358)  # the leaf in the picture


def leaf_mask():
    m = Image.new("L", (W, H), 0)
    d = ImageDraw.Draw(m)
    d.rectangle((LEAF[0], 130, LEAF[2], LEAF[3]), fill=255)
    d.ellipse((LEAF[0], LEAF[1], LEAF[2], 200), fill=255)
    return m


def outline(alpha):
    """The frame's outline, from the foot of its west side round to the foot of its east side."""
    rows = [y for y in range(2, 137, 6)] + [H - 1]
    ends = []
    for y in rows:
        xs = [x for x in range(W) if alpha.getpixel((x, y)) > 128]
        ends.append((min(xs) + 1, max(xs) - 1, y))
    ends[-1] = (ends[-2][0] + 1, ends[-2][1] - 1, H)
    return [(a, y) for a, _, y in reversed(ends)] + [(b, y) for _, b, y in ends]


def build(opened):
    img = Image.open(SRC).convert("RGBA")
    pts = outline(img.getchannel("A"))
    # (Under the cut-out edge: the frame's own stone, so no edge shows the background.)
    stone = Image.new("RGB", (W, H), (150, 141, 124))
    stone.paste(img.convert("RGB"), (0, 0), img.getchannel("A"))
    sheet = Image.new("RGB", (2 * W, H))
    sheet.paste(stone, (0, 0))
    dark = stone.copy()
    hole = Image.new("RGB", (W, H))
    for y in range(H):
        k = y / H
        ImageDraw.Draw(hole).line((0, y, W, y), fill=(int(14 + 20 * k), int(10 + 14 * k), int(8 + 9 * k)))
    dark.paste(hole, (0, 0), leaf_mask())
    sheet.paste(dark, (W, 0))
    png = io.BytesIO()
    sheet.save(png, "PNG", optimize=False, compress_level=9)

    pos, nor, uv, idx = [], [], [], []

    def poly(ps, n, ts):
        k = len(pos)
        pos.extend(ps)
        nor.extend([n] * len(ps))
        uv.extend(ts)
        for i in range(1, len(ps) - 1):
            idx.extend((k, k + i, k + i + 1))

    x3, y3 = (lambda x: (x - W / 2) / 4), (lambda y: (H - y) / 4)
    z0, z1 = 8.0 - 2 * (IN + THICK), 8.0 - 2 * IN
    off = W if opened else 0
    tex = lambda x, y: ((x + off) / (2 * W), y / H)
    # The face: a fan round a point inside.
    c = (W / 2, 200)
    for (a, b) in zip(pts, pts[1:] + pts[:1]):
        # (counter-clockwise seen from the south)
        poly([(x3(c[0]), y3(c[1]), z1), (x3(b[0]), y3(b[1]), z1), (x3(a[0]), y3(a[1]), z1)], (0, 0, 1), [tex(*c), tex(*b), tex(*a)])
    # The frame's sides and top, in the stone of its west post.
    for (a, b) in zip(pts, pts[1:]):
        ax, ay, bx, by = x3(a[0]), y3(a[1]), x3(b[0]), y3(b[1])
        dx, dy = bx - ax, by - ay
        l = (dx * dx + dy * dy) ** 0.5
        n = (-dy / l, dx / l, 0)
        v0, v1 = (a[1] if a[1] > 150 else 160 + a[0] / 2), (b[1] if b[1] > 150 else 160 + b[0] / 2)
        q = [tex(8, v0), tex(42, v0), tex(42, v1), tex(8, v1)]
        poly([(ax, ay, z0), (ax, ay, z1), (bx, by, z1), (bx, by, z0)], n, q)
    if opened:
        # The leaf, swung out a quarter turn on its west hinge; both faces, its edge.
        x, wide, thick = x3(LEAF[0]), (LEAF[2] - LEAF[0]) / 4, 2.0
        lo, hi = y3(LEAF[3]), y3(128)
        u0, u1, ut, ub = LEAF[0] / (2 * W), LEAF[2] / (2 * W), 128 / H, LEAF[3] / H
        top = [(LEAF[0] + (LEAF[2] - LEAF[0]) * i / 8, 130 - 70 * (1 - (i / 4 - 1) ** 2) ** 0.5) for i in range(9)]
        side = [(0.0, lo), (wide, lo)] + [((p[0] - LEAF[0]) / 4, y3(p[1])) for p in reversed(top)]
        t = lambda s: ((LEAF[0] + s[0] * 4) / (2 * W), (H - s[1] * 4) / H)
        for sx, n in ((x + thick, 1), (x, -1)):
            ps = [(sx, s[1], z1 + s[0]) for s in side]
            ts = [t(s) for s in side]
            if n > 0:
                ps, ts = ps[::-1], ts[::-1]
            poly(ps, (n, 0, 0), ts)
        e = [((u0 + (u1 - u0) * f), g) for f, g in ((0.1, ub), (0.14, ub), (0.14, ut), (0.1, ut))]
        poly([(x, lo, z1 + wide), (x + thick, lo, z1 + wide), (x + thick, hi, z1 + wide), (x, hi, z1 + wide)], (0, 0, 1), e)

    chunks, views = b"", []
    for data in (struct.pack(f"<{3 * len(pos)}f", *[v for p in pos for v in p]), struct.pack(f"<{3 * len(nor)}f", *[v for p in nor for v in p]),
                 struct.pack(f"<{2 * len(uv)}f", *[v for p in uv for v in p]), struct.pack(f"<{len(idx)}H", *idx), png.getvalue()):
        views.append({"buffer": 0, "byteOffset": len(chunks), "byteLength": len(data)})
        chunks += data + b"\0" * (-len(data) % 4)
    lo, hi = [min(p[i] for p in pos) for i in range(3)], [max(p[i] for p in pos) for i in range(3)]
    acc = lambda v, ct, n, t, **k: {"bufferView": v, "componentType": ct, "count": n, "type": t, **k}
    doc = {
        "asset": {"version": "2.0", "generator": "rustpg house doors"},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": "door"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"name": "door", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0.0, "roughnessFactor": 1.0}}],
        "textures": [{"source": 0}], "images": [{"bufferView": 4, "mimeType": "image/png"}],
        "accessors": [acc(0, 5126, len(pos), "VEC3", min=lo, max=hi), acc(1, 5126, len(nor), "VEC3"), acc(2, 5126, len(uv), "VEC2"), acc(3, 5123, len(idx), "SCALAR")],
        "bufferViews": views, "buffers": [{"byteLength": len(chunks)}],
    }
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    return struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(chunks)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(chunks), b"BIN\0") + chunks


if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, opened in (("door_house_arched_3d", False), ("door_house_arched_open_3d", True)):
        with open(os.path.join(out, name + ".glb"), "wb") as f:
            f.write(build(opened))
