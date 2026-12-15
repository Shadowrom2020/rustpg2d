#!/usr/bin/env python3
"""The shots of ranged weapons in flight: an arrow, a crossbow bolt, a dart and a blowgun needle
(Pillow; 0.42, when a weapon's shot became a picture of its own, `Ranged.projectile`).

    scripts/art/shots.py OUT_DIR

Writes OUT_DIR/arrow.png, bolt.png, dart.png and needle.png. Each is drawn pointing right, as the
game turns a shot to where it flies, and the game draws it at its size in pixels as world pixels
(a tile is 32): the arrow 22 x 5 (about two thirds of a tile, an arrow's 75 cm against a tile's
1.5 m, a little longer to be seen), the bolt 15 x 5, the dart 12 x 5, the needle 10 x 3. Slim: a
shaft one pixel thick, a small head, the fletching two pixels each side (the shots of 0.41 were the
items' 32 x 32 icons: an arrow eight pixels thick).
"""

import os
import sys

from PIL import Image

WOOD = (150, 108, 62, 255)
WOOD_DARK = (104, 72, 40, 255)
IRON = (196, 202, 210, 255)
IRON_DARK = (120, 126, 136, 255)
FEATHER = (226, 222, 210, 255)
FEATHER_DARK = (170, 60, 48, 255)
BRASS = (196, 160, 80, 255)


def shot(w, h, shaft, head, fletch, colours):
    """A picture `w` x `h`: the shaft along the middle row from `fletch[0]` to the head, the head
    `head` pixels long at the right, the fletching `fletch` = (start, length) at the left."""
    wood, wood_dark, iron, iron_dark, feather, feather_dark = colours
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    px = img.load()
    mid = h // 2
    # The shaft, a shade darker on its last pixel before the head.
    for x in range(0, w - head):
        px[x, mid] = wood if x < w - head - 1 else wood_dark
    # The head: a point at the right, a pixel wider than the shaft behind it.
    for k in range(head):
        x = w - head + k
        px[x, mid] = iron if k < head - 1 else iron_dark
        if shaft and k < head - 1 and mid - 1 >= 0:
            px[x, mid - 1] = iron if k < head - 2 else iron_dark
            px[x, mid + 1] = iron_dark
    # The fletching: two vanes, slanted back from the shaft (the outer row shorter, at the back).
    start, length = fletch
    for k in range(length):
        x = start + k
        for dy in (1, 2):
            if mid - dy >= 0 and (dy == 1 or k < length - 2):
                px[x, mid - dy] = feather if dy == 1 else feather_dark
                px[x, mid + dy] = feather_dark if dy == 1 else feather
    return img


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "."
    os.makedirs(out, exist_ok=True)
    arrow = (WOOD, WOOD_DARK, IRON, IRON_DARK, FEATHER, FEATHER_DARK)
    bolt = (WOOD_DARK, WOOD_DARK, IRON, IRON_DARK, WOOD, WOOD_DARK)
    dart = (BRASS, BRASS, IRON, IRON_DARK, FEATHER, FEATHER_DARK)
    shot(22, 5, True, 4, (0, 5), arrow).save(os.path.join(out, "arrow.png"), optimize=True)
    shot(15, 5, True, 3, (0, 3), bolt).save(os.path.join(out, "bolt.png"), optimize=True)
    shot(12, 5, True, 3, (0, 3), dart).save(os.path.join(out, "dart.png"), optimize=True)
    # (A needle: no head wider than its shaft, a wisp of fluff at its end.)
    needle = shot(10, 3, False, 3, (0, 2), (IRON_DARK, IRON_DARK, IRON, IRON_DARK, FEATHER, FEATHER))
    needle.save(os.path.join(out, "needle.png"), optimize=True)


if __name__ == "__main__":
    main()
