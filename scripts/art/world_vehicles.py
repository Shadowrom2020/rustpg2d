#!/usr/bin/env python3
"""The vehicles' pictures for the travel screen: a horse, a rowing boat and a ship, in the ink of the
example's world map (Pillow).

    scripts/art/world_vehicles.py OUT.png

A sheet of three 64 x 64 frames on a transparent ground (the travel screen puts a disc of parchment
under each): 0 the horse, 1 the rowing boat, 2 the ship with its sail. Drawn in ink lines at four
times the size and made smaller, like `world_map.py`'s hills and trees (ink #342418, its hatching a
lighter brown); a little water under the boats. No colours of their own: they sit on the map's
parchment.
"""

import math
import sys

from PIL import Image, ImageDraw

CELL = 64
S = 4  # drawn at four times the size
INK = (52, 36, 24, 255)
HATCH = (140, 120, 92, 255)
WATER = (120, 110, 92, 255)
SAIL = (234, 223, 193, 255)  # the parchment, so the sail hides what is behind it


def s(p, ox):
    return ((p[0] + ox) * S, p[1] * S)


def line(d, pts, ox, width=1.6, colour=INK):
    d.line([s(p, ox) for p in pts], fill=colour, width=max(1, round(width * S)), joint="curve")


def curve(points, n=24):
    """A smooth line through `points` (Catmull-Rom)."""
    out = []
    pts = [points[0]] + points + [points[-1]]
    for i in range(1, len(pts) - 2):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[i + 1], pts[i + 2]
        for k in range(n):
            t = k / n
            t2, t3 = t * t, t * t * t
            out.append(tuple(0.5 * ((2 * p1[j]) + (-p0[j] + p2[j]) * t + (2 * p0[j] - 5 * p1[j] + 4 * p2[j] - p3[j]) * t2 + (-p0[j] + 3 * p1[j] - 3 * p2[j] + p3[j]) * t3) for j in range(2)))
    out.append(points[-1])
    return out


def waves(d, ox, y, x0, x1):
    """Small wave marks, as the map's sea has them."""
    x = x0
    while x < x1:
        line(d, [(x + i * 1.5, y + math.sin(i * 1.3) * 1.2) for i in range(6)], ox, 0.8, WATER)
        x += 11


def horse(d, ox):
    """A horse standing, seen from the side, head to the left; a saddle on its back."""
    body = curve([(22, 29), (32, 26), (44, 27), (50, 31), (49, 38), (44, 41), (30, 41), (22, 40), (19, 35), (22, 29)], 10)
    line(d, body, ox, 1.7)
    # Neck and head.
    line(d, curve([(20, 32), (16, 23), (13, 16), (10, 14)], 10), ox, 1.7)
    line(d, curve([(27, 27), (23, 20), (19, 16)], 10), ox, 1.7)
    line(d, curve([(10, 14), (6, 19), (7, 22), (11, 22), (15, 19), (19, 16)], 10), ox, 1.7)
    line(d, [(14, 15), (15, 11), (17, 15)], ox, 1.4)  # ear
    d.ellipse([s((11.2, 16.4), ox), s((12.8, 18.0), ox)], fill=INK)  # eye
    # Mane: short strokes down the neck.
    for k in range(5):
        x, y = 16 + k * 2.2, 15 + k * 3.2
        line(d, [(x, y), (x + 3, y + 1)], ox, 1.0)
    # Legs: the near pair darker, the far pair a little behind.
    for x0, x1, colour in [(26, 25, HATCH), (45, 46, HATCH), (23, 22, INK), (42, 43, INK)]:
        line(d, [(x0, 40), (x1, 49), (x1 + 0.5, 56)], ox, 1.6, colour)
        line(d, [(x1 - 1, 56), (x1 + 2.5, 56)], ox, 1.6, colour)
    # Tail.
    line(d, curve([(49, 32), (54, 34), (56, 42), (54, 49)], 10), ox, 1.5)
    line(d, curve([(50, 33), (53, 38), (52, 46)], 10), ox, 1.0, HATCH)
    # Saddle and girth.
    line(d, curve([(30, 27), (33, 30), (39, 30), (42, 27)], 8), ox, 1.6)
    line(d, [(36, 30), (36, 41)], ox, 1.0, HATCH)
    # Hatching on its belly.
    for k in range(5):
        x = 26 + k * 4.5
        line(d, [(x, 38.5), (x + 2, 41)], ox, 0.7, HATCH)


def boat(d, ox):
    """A rowing boat on the water, an oar out on each side."""
    hull = [(8, 36), (14, 44), (26, 47), (40, 47), (52, 43), (57, 35)]
    line(d, curve(hull, 10), ox, 1.8)
    line(d, [(8, 36), (57, 35)], ox, 1.8)  # the gunwale
    line(d, curve([(10, 38), (26, 41), (44, 41), (55, 37)], 10), ox, 1.0, HATCH)  # a strake
    for k in range(6):
        x = 16 + k * 6.5
        line(d, [(x, 42), (x + 2, 46)], ox, 0.7, HATCH)
    # Thwarts seen over the side, the oars out.
    line(d, [(24, 34), (24, 36)], ox, 1.2)
    line(d, [(38, 34), (38, 36)], ox, 1.2)
    line(d, [(18, 30), (31, 36), (40, 41)], ox, 1.5)
    line(d, [(40, 41), (45, 44)], ox, 3.0)  # blade
    line(d, [(46, 30), (33, 36)], ox, 1.5)
    line(d, [(46, 30), (50, 28)], ox, 3.0)
    waves(d, ox, 52, 6, 56)
    waves(d, ox, 58, 14, 50)


def ship(d, ox):
    """A single-masted ship under sail, a pennant at the masthead."""
    hull = [(6, 38), (12, 47), (28, 50), (44, 49), (55, 44), (60, 36)]
    line(d, curve(hull, 10), ox, 1.9)
    line(d, [(6, 38), (16, 40), (50, 40), (60, 36)], ox, 1.8)  # the deck's line, its stern and bow raised
    for k in range(8):
        x = 13 + k * 5.5
        line(d, [(x, 43), (x + 2, 48)], ox, 0.7, HATCH)
    # Stays, mast, yard and the square sail, bellied.
    line(d, [(33, 8), (59, 35)], ox, 0.8, HATCH)  # forestay
    line(d, [(33, 8), (8, 37)], ox, 0.8, HATCH)  # backstay
    line(d, [(33, 40), (33, 6)], ox, 1.6)
    sail = curve([(19, 11), (33, 10), (47, 11)], 8) + curve([(47, 11), (49, 22), (46, 33)], 8) + curve([(46, 33), (33, 35), (20, 33)], 8) + curve([(20, 33), (17, 22), (19, 11)], 8)
    d.polygon([s(p, ox) for p in sail], fill=SAIL)
    line(d, sail, ox, 1.5)
    for k in range(4):
        y = 15 + k * 5
        line(d, curve([(21, y), (33, y + 1.5), (45, y)], 6), ox, 0.7, HATCH)
    line(d, [(17, 10), (49, 10)], ox, 1.4)  # yard
    line(d, [(33, 6), (40, 4), (33, 3)], ox, 1.2)  # pennant
    waves(d, ox, 55, 4, 58)
    waves(d, ox, 60, 12, 52)


def main(out):
    img = Image.new("RGBA", (CELL * 3 * S, CELL * S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for k, draw in enumerate([horse, boat, ship]):
        draw(d, k * CELL)
    img = img.resize((CELL * 3, CELL), Image.LANCZOS)
    img.save(out, optimize=True)
    print(f"wrote {out} ({CELL * 3} x {CELL}: horse, rowing boat, ship)")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "world_vehicles.png")
