"""python3 scripts/art/props/counter.py OUT.png: the picture of the prop *Counter* (textures/painted/counter.png,
sheet `counter_painted`, 64 x 64), the same bytes each run.

The engine draws a block prop with this picture on its south face (x0.92), its east face (x0.68)
and the picture's top eighth stretched over the top (x0.62): so the top band is a light counter
top, the face a framed panel of planks under the top's lip, on a plinth. No gradient to black.
Put it into the example and the starter library through the editor (`write_asset`, then
`library_send` of the prop with `replace`) and write the starter history."""
import random
import sys

from PIL import Image

random.seed(7)
W = H = 64
TOP = (200, 138, 82)         # the counter top (drawn at 0.62 on the top face)
TOP_EDGE = (232, 176, 112)
LIP_SHADOW = (70, 44, 24)
FRAME = (104, 66, 34)
FRAME_LIGHT = (126, 82, 44)
PANEL = (116, 74, 40)
PANEL_DARK = (84, 54, 28)
PLINTH = (80, 52, 28)
PLINTH_LIGHT = (106, 70, 38)


def jitter(c, k=6):
    d = random.randint(-k, k)
    return tuple(max(0, min(255, v + d)) for v in c)


im = Image.new("RGBA", (W, H))
px = im.load()
for y in range(H):
    for x in range(W):
        if y < 8:                                   # the top: planks along the counter
            c = TOP_EDGE if y == 7 else TOP
            if y == 0:
                c = tuple(v - 40 for v in c)        # the far edge
            elif x % 16 == 0:
                c = tuple(v - 18 for v in c)        # the joints between the top's boards
        elif y < 11:                                # the shadow under the top's lip
            c = LIP_SHADOW if y > 8 else tuple(v + 10 for v in LIP_SHADOW)
        elif y >= 56:                               # the plinth
            c = PLINTH_LIGHT if y == 56 else PLINTH
        elif x < 4 or x >= 60 or y < 14 or y >= 53:  # the frame round the panel
            c = FRAME_LIGHT if (x in (0, 60) or y == 11) else FRAME
        else:                                       # the panel: upright planks
            c = PANEL_DARK if (x - 4) % 14 == 0 or x == 59 or y == 52 else PANEL
            if x in (5, 19, 33, 47) and y > 14:
                c = tuple(v + 12 for v in PANEL)    # each plank's lit edge
        px[x, y] = jitter(c, 4) + (255,)
im.save(sys.argv[1])
