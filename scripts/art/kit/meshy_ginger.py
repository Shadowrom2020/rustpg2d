"""A ginger tabby from the grey-brown one (the Meshy cat's colour picture): the hue turned to orange, the saturation lifted, the light parts
(belly, chest, muzzle) paler cream. Plain numpy and PIL: give it the picture of the editor's import (its gaps between the UV islands filled with the islands' own colours), not Meshy's raw one.

    python3 meshy_ginger.py PICTURE.png OUT.jpg      (PICTURE: the colour picture of `models/cat.glb`, read out of it with `meshbody.Glb`)
"""
import sys

import numpy as np
from PIL import Image

src, out = sys.argv[1], sys.argv[2]
im = Image.open(src).convert("RGB")
hsv = np.asarray(im.convert("HSV"), float)
h, s, v = hsv[..., 0], hsv[..., 1], hsv[..., 2]
t = v / 255.0
h2 = (27 + 9 * t) / 360 * 255                       # deep orange in the stripes, yellower in the light fur
s2 = np.clip(150 + 60 * (1 - t) - 70 * np.clip(t - 0.62, 0, 1) * 2.5, 70, 255)  # paler (cream) where the fur is lightest
v2 = np.clip(55 + v * 1.38, 0, 255)                # (brighter than the tabby's: the game's light darkens a small animal)
res = np.asarray(Image.fromarray(np.stack([h2, s2, v2], -1).astype(np.uint8), "HSV").convert("RGB")).copy()
Image.fromarray(res).save(out, quality=90, optimize=True) if out.endswith(".jpg") else Image.fromarray(res).save(out)
