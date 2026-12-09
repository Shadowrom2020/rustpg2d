"""python3 scripts/art/props/retexture.py GRADE IN.glb OUT.glb : a model of one textured material with its colour
texture graded, so it reads at the game's size (needs numpy and Pillow).

The models made from the painted pictures by image to 3D keep the picture's fine paint in a large texture,
which the game shows a few dozen pixels high: what made the picture read (an ice block's white cracks, a
cactus's light green) is averaged away there. The grades (0.40, each looked at in the game by day, dusk and
night beside the old picture):

- `ice` (ice_block_3d): the brightness stretched and mapped from deep blue through ice blue to white, the
  brightest lines grown a few texels and the large patches of light and dark kept, so the cracks and
  the light inside the block still show at the game's size.
- `brighter` (cactus_small_3d): 1.3 times as bright and 1.15 times as colourful.

The texture keeps its format (JPEG at quality 85, or PNG); the buffer is laid out again without the old one.
"""
import io
import json
import struct
import sys

import numpy as np
from PIL import Image, ImageEnhance, ImageFilter


def split(glb):
    n = struct.unpack("<I", glb[12:16])[0]
    j = json.loads(glb[20:20 + n])
    bn = struct.unpack("<I", glb[20 + n:24 + n])[0]
    return j, bytearray(glb[28 + n:28 + n + bn])


def join(j, blob):
    while len(blob) % 4:
        blob.append(0)
    j["buffers"][0]["byteLength"] = len(blob)
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    return struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(blob)) + struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)


def ice(img):
    im = np.asarray(img.convert("RGB")).astype(float) / 255
    lum = im.mean(-1)
    cracks = Image.fromarray(((lum > 0.82) * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(7)).filter(ImageFilter.GaussianBlur(2))
    cracks = np.asarray(cracks).astype(float)[..., None] / 255
    big = np.asarray(Image.fromarray((lum * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(24))).astype(float) / 255
    s = np.clip((lum - 0.6) * 1.3 + (big - 0.6) * 1.2 + 0.42, 0, 1)[..., None]
    deep, mid, white = np.array([0.07, 0.24, 0.48]), np.array([0.30, 0.62, 0.87]), np.array([0.90, 0.97, 1.0])
    out = np.where(s < 0.5, deep + (mid - deep) * (s / 0.5), mid + (white - mid) * ((s - 0.5) / 0.5))
    out = out * (1 - cracks * 0.6) + white * cracks * 0.6
    return Image.fromarray((np.clip(out, 0, 1) * 255).astype(np.uint8))


def brighter(img):
    return ImageEnhance.Color(ImageEnhance.Brightness(img.convert("RGB")).enhance(1.3)).enhance(1.15)


GRADES = {"ice": ice, "brighter": brighter}


def main():
    if len(sys.argv) != 4 or sys.argv[1] not in GRADES:
        sys.exit(__doc__)
    j, blob = split(open(sys.argv[2], "rb").read())
    mat = [m for m in j["materials"] if "baseColorTexture" in m.get("pbrMetallicRoughness", {})]
    if len(mat) != 1:
        sys.exit(f"{len(mat)} textured materials: retexture grades a model of one")
    img = j["images"][j["textures"][mat[0]["pbrMetallicRoughness"]["baseColorTexture"]["index"]]["source"]]
    view = img["bufferView"]
    v = j["bufferViews"][view]
    jpeg = img.get("mimeType") == "image/jpeg"
    graded = GRADES[sys.argv[1]](Image.open(io.BytesIO(bytes(blob[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]]))))
    data = io.BytesIO()
    graded.save(data, "JPEG", quality=85) if jpeg else graded.save(data, "PNG", optimize=True)
    out = bytearray()
    for k, v in enumerate(j["bufferViews"]):
        o = v.get("byteOffset", 0)
        part = data.getvalue() if k == view else bytes(blob[o:o + v["byteLength"]])
        while len(out) % 4:
            out.append(0)
        v["byteOffset"], v["byteLength"] = len(out), len(part)
        out += part
    open(sys.argv[3], "wb").write(join(j, out))
    print(f"{sys.argv[1]}: {sys.argv[3]}")


if __name__ == "__main__":
    main()
