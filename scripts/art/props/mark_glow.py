"""python3 scripts/art/props/mark_glow.py IN.glb OUT.glb [--cool | --stained] [--min N] [--hue N] [--green N] [--value N] [--factor F] [--mask MASK.png]

Marks the parts of a model that glow when its glow is painted into its colour texture (a lamp's
glass, a fire, a candle's flame, a crystal): the texels bright enough and of the glow's colour are
copied into a new emissive texture, black everywhere else, and the material gets that texture as its
`emissiveTexture` with an `emissiveFactor` (the manual's *Parts that glow*, 10-art-and-sound.md).
Needs Pillow and numpy.

- warm (the default: fire, candles, a lamp's glass): red >= `--min` (170) and red - blue >= `--hue`
  (10); `--green N` also asks green >= N, which tells a flame (yellow, orange) from red brick or
  copper painted as warm and as bright.
- `--cool` (crystals, glowing mushrooms, a pale flower): the brighter of green and blue >= `--min`
  (170) and blue - red >= `--hue` (10; below 0 lets a pale, almost white colour through).
- `--wax F` (0 = off): also lets bright cream texels (red >= 225, green >= 200: lit candle wax) glow at the
  share F (0.2: faintly warm), the flames' rule untouched (stone and brick are never that bright).
- `--stained` (coloured glass: a stained-glass window): any strongly coloured texel, its saturation
  ((brightest - darkest channel) / brightest, 0..255) >= `--min` and its brightest channel >= `--value`
  (40), so the lead between the panes and the pale stone round them stay dark; the glow is the
  texel's own colour lifted to full brightness (dark painted glass still shines in its colour).

The edge is soft: a texel just past a limit glows a little, one 15 past it fully. The emissive
factor is `--factor` (0.6: what glows then keeps about the colour it was painted with; 1 makes it
whiter). The new PNG goes into the binary chunk as an image of its own with the colour texture's
sampler, so the texture coordinates stay the same; a material that already glows is marked again
from scratch, its glow picture replaced in place (the same rules give the same file back). Works on a glb with one textured material (PNG or JPEG). `--mask` writes the colour
texture beside the mask, to look at before keeping it.

`painted.py` marks the models it writes with `mark()` (its table GLOW).
"""
import io
import json
import struct
import sys

import numpy as np
from PIL import Image

DEFAULTS = dict(cool=False, stained=False, min=170, hue=10, green=None, value=40, factor=0.6, wax=0.0)

# The rules the example's and the starter library's glowing models were marked with (each mask looked
# at; the painted props' own are painted.py's GLOW). Warm unless "cool".
MARKED = {
    "wall_torch_3d": dict(min=200),
    "campfire_lit_3d": dict(min=200, hue=90),
    "oven_3d": dict(min=215, hue=100),
    # 0.40: stricter (hue 60, green 120 lit orange specks on the chimney's stones by day)
    "forge_3d": dict(hue=70, green=140),
    # (looked at again in 0.40 by day, dusk and night: no specks on the stones; stricter rules only
    # dimmed the fire, the texture's flames lying in many small islands)
    "hearth_3d": dict(min=200, hue=80),
    "fireplace_3d": dict(hue=60),
    "wall_lantern_3d": dict(min=190),
    # 0.40: the flames only (the default lit the white wax too), at full strength; 0.41: the wax faintly
    # warm (wax=0.2) with the flames as small meshes of their own (candle_flames.py: the model had none)
    "candle_ledge_3d": dict(hue=90, green=140, factor=1.0, wax=0.2),
    "crystal_3d": dict(cool=True, min=125, hue=15),
    "blue_crystal_3d": dict(cool=True),
    "glow_mushrooms_3d": dict(cool=True, min=130, hue=30),
    "shrine_glowing_3d": dict(cool=True, min=140, hue=30),
    "moonpetal_3d": dict(cool=True, min=205, hue=-10),
    "window_stained_glass_3d": dict(stained=True, min=90, factor=0.8),
    "window_stained_glass_dusk_3d": dict(stained=True, min=90, factor=0.55),
    "window_stained_glass_night_3d": dict(stained=True, min=90, factor=0.3),
}


def soft(v):
    """0 a texel 15 short of a limit, 1 one 15 past it."""
    return np.clip(v / 30.0 + 0.5, 0.0, 1.0)


def weights(rgb, cool=False, stained=False, min=170, hue=10, green=None, value=40, wax=0.0, **_):
    """How much each texel glows (0..1), by the rules above."""
    r, g, b = (rgb[..., i].astype(np.float64) for i in range(3))
    if stained:
        hi, lo = np.maximum(np.maximum(r, g), b), np.minimum(np.minimum(r, g), b)
        return soft((hi - lo) / np.maximum(hi, 1.0) * 255.0 - min) * soft(hi - value)
    if cool:
        w = soft(np.maximum(g, b) - min) * soft(b - r - hue)
    else:
        w = soft(r - min) * soft(r - b - hue)
        if green is not None:
            w = w * soft(g - green)
        if wax:
            w = np.maximum(w, wax * soft(r - 225) * soft(g - 200))
    return w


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


def mark(glb, **rules):
    """The model `glb` (bytes) with its glowing parts marked: (new bytes, colour texture, mask, texels that glow)."""
    rules = {**DEFAULTS, **rules}
    j, blob = split(glb)
    textured = [m for m in j["materials"] if "baseColorTexture" in m.get("pbrMetallicRoughness", {})]
    if len(textured) != 1:
        raise SystemExit(f"{len(textured)} textured materials: mark_glow marks a model of one")
    mat = textured[0]
    tex = j["textures"][mat["pbrMetallicRoughness"]["baseColorTexture"]["index"]]
    view = j["bufferViews"][j["images"][tex["source"]]["bufferView"]]
    o = view.get("byteOffset", 0)
    rgba = np.asarray(Image.open(io.BytesIO(bytes(blob[o:o + view["byteLength"]]))).convert("RGBA"))
    rgb = rgba[..., :3]
    base = Image.fromarray(np.ascontiguousarray(rgb), "RGB")
    # A texel cut out (alpha mask) is never drawn: nothing to glow there.
    w = weights(rgb, **rules) * (rgba[..., 3] >= 128)
    lit = rgb.astype(np.float64)
    if rules["stained"]:
        lit = lit / np.maximum(lit.max(axis=-1, keepdims=True), 1.0) * 255.0
    glow = Image.fromarray((lit * w[..., None] + 0.5).astype(np.uint8), "RGB")
    png = io.BytesIO()
    glow.save(png, "PNG", optimize=True)
    png = png.getvalue()
    old = mat.get("emissiveTexture")
    if old is not None and j["textures"][old["index"]]["source"] != tex["source"]:
        # Marked before: its glow picture is replaced where it lies (the buffer laid out again), so
        # marking again leaves no old picture behind in the file.
        swap = j["images"][j["textures"][old["index"]]["source"]]["bufferView"]
        out = bytearray()
        for k, v in enumerate(j["bufferViews"]):
            o = v.get("byteOffset", 0)
            data = png if k == swap else bytes(blob[o:o + v["byteLength"]])
            while len(out) % 4:
                out.append(0)
            v["byteOffset"], v["byteLength"] = len(out), len(data)
            out += data
        blob = out
    else:
        while len(blob) % 4:
            blob.append(0)
        j["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(png)})
        blob += png
        j["images"].append({"bufferView": len(j["bufferViews"]) - 1, "mimeType": "image/png"})
        new_tex = {"source": len(j["images"]) - 1}
        if "sampler" in tex:
            new_tex["sampler"] = tex["sampler"]
        j["textures"].append(new_tex)
        mat["emissiveTexture"] = {"index": len(j["textures"]) - 1}
    mat["emissiveFactor"] = [rules["factor"]] * 3
    mat.get("extensions", {}).pop("KHR_materials_emissive_strength", None)
    return join(j, blob), base, glow, int((w > 0).sum())


def main():
    args = sys.argv[1:]
    if len(args) < 2:
        sys.exit(__doc__)
    src, dst, rest = args[0], args[1], args[2:]
    rules, mask = {}, None
    i = 0
    while i < len(rest):
        a = rest[i]
        if a == "--cool":
            rules["cool"] = True
        elif a == "--stained":
            rules["stained"] = True
        elif a in ("--min", "--hue", "--green", "--value"):
            rules[a[2:]], i = int(rest[i + 1]), i + 1
        elif a in ("--factor", "--wax"):
            rules[a[2:]], i = float(rest[i + 1]), i + 1
        elif a == "--mask":
            mask, i = rest[i + 1], i + 1
        else:
            sys.exit(f"unknown argument {a}\n{__doc__}")
        i += 1
    out, base, glow, lit = mark(open(src, "rb").read(), **rules)
    with open(dst, "wb") as f:
        f.write(out)
    if mask:
        k = max(1, 512 // max(base.size))
        both = Image.new("RGB", (base.width * 2 + 4, base.height), (255, 0, 255))
        both.paste(base, (0, 0))
        both.paste(glow, (base.width + 4, 0))
        both.resize((both.width * k, both.height * k), Image.NEAREST).save(mask)
    print(f"{lit} of {base.width * base.height} texels glow; {dst}")


if __name__ == "__main__":
    main()
