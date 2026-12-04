#!/usr/bin/env python3
"""The example's world map picture: the Emberbrook region drawn in ink on parchment (Pillow, NumPy).

    scripts/art/world_map.py OUT.png

A 1024 x 768 picture (the world map's points are its pixels), laid out as the example's maps join:
the village in the middle with its fields, the Whisperwood east of it (the village's east edge leads
there) and a pine wood beyond it (the Wilds), the Ember Hills in the north-east with the old mine,
the sea in the south-west with a bay for the harbour and a small island out at sea (Gull Isle,
reached only by ship), and the brook from the hills through the village into the bay. No names and no roads: the game writes
the places' names and draws the routes in red ink over it. The inks are the parchment's of the
game's map screen (paper #eadfc1, ink #342418). Drawn at twice the size and made smaller, from a
fixed seed: the same picture each time.
"""

import math
import random
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

W, H = 1024, 768
S = 2  # drawn at twice the size
PAPER = (234, 223, 193)
INK = (52, 36, 24)
SEA = (196, 204, 186)
rng = random.Random(38)


def noise(w, h, cells, seed):
    """Smooth value noise in 0..1 (a few octaves)."""
    r = np.random.default_rng(seed)
    out = np.zeros((h, w))
    amp, total = 1.0, 0.0
    for o in range(4):
        n = cells * (2**o)
        lattice = r.random((n + 1, n + 1))
        ys = np.linspace(0, n, h, endpoint=False)
        xs = np.linspace(0, n, w, endpoint=False)
        y0, x0 = ys.astype(int), xs.astype(int)
        fy, fx = (ys - y0)[:, None], (xs - x0)[None, :]
        fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
        a = lattice[y0][:, x0]
        b = lattice[y0][:, x0 + 1]
        c = lattice[y0 + 1][:, x0]
        d = lattice[y0 + 1][:, x0 + 1]
        out += amp * ((a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy)
        total += amp
        amp *= 0.5
    return out / total


def paper():
    """Parchment: blotches, a fine grain and darker, worn edges."""
    w, h = W * S, H * S
    blot = noise(w, h, 5, 1)
    grain = np.random.default_rng(2).normal(0, 1, (h, w))
    yy, xx = np.mgrid[0:h, 0:w]
    edge = np.minimum.reduce([xx / w, 1 - xx / w, yy / h, 1 - yy / h])
    vignette = np.clip(1 - edge / 0.12, 0, 1) ** 2
    shade = 1 - 0.07 * (blot - 0.5) * 2 - 0.10 * vignette + 0.012 * grain
    px = np.clip(np.array(PAPER)[None, None, :] * shade[:, :, None], 0, 255).astype(np.uint8)
    return Image.fromarray(px, "RGB")


def s(p):
    return (p[0] * S, p[1] * S)


def wobble(points, amount, step=6):
    """A hand-drawn line through `points`: subdivided, each point moved a little."""
    out = []
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        n = max(1, int(math.hypot(x1 - x0, y1 - y0) / step))
        for i in range(n):
            t = i / n
            out.append((x0 + (x1 - x0) * t + rng.uniform(-amount, amount), y0 + (y1 - y0) * t + rng.uniform(-amount, amount)))
    out.append(points[-1])
    return out


def smooth(points, passes=2):
    for _ in range(passes):
        pts = [points[0]]
        for a, b in zip(points, points[1:]):
            pts += [(0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]), (0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1])]
        pts.append(points[-1])
        points = pts
    return points


def line(d, points, width=1.6, colour=INK):
    d.line([s(p) for p in points], fill=colour, width=max(1, int(width * S)), joint="curve")


# The coast, from the west edge round the bay to the south edge (the sea lies south-west of it).
COAST = smooth(wobble([(-10, 500), (50, 520), (110, 556), (150, 600), (172, 648), (214, 670), (262, 658), (298, 628), (338, 642),
                       (370, 690), (430, 724), (480, 775)], 3.0, 10))
OUT = (-0.45, 0.9)  # the way out to sea


def sea(img):
    """The sea's wash beyond the coast, its line and ripples along it."""
    mask = Image.new("L", img.size, 0)
    md = ImageDraw.Draw(mask)
    md.polygon([s(p) for p in COAST + [(-10, 780)]], fill=255)
    wash = Image.new("RGB", img.size, SEA)
    tex = Image.fromarray((noise(W * S, H * S, 6, 3) * 40 + 200).astype(np.uint8), "L")
    wash = Image.composite(wash, Image.blend(wash, Image.merge("RGB", (tex, tex, tex)), 0.25), mask)
    img.paste(Image.blend(img, wash, 0.55), mask=mask)
    d = ImageDraw.Draw(img)
    # Ripples: the coast again, further out each time, broken and fainter.
    for k, off in enumerate([10, 20, 32, 46]):
        pts = [(x + off * OUT[0], y + off * OUT[1]) for x, y in COAST]
        fade = tuple(int(c + (PAPER[i] - c) * (0.35 + 0.15 * k)) for i, c in enumerate(INK))
        run = []
        for i, p in enumerate(pts):
            if (i // (5 + k)) % 3 != 2:
                run.append(p)
            elif len(run) > 1:
                line(d, run, 0.9, fade)
                run = []
            else:
                run = []
        if len(run) > 1:
            line(d, run, 0.9, fade)
    # Small wave marks out at sea.
    for _ in range(46):
        x, y = rng.uniform(10, 440), rng.uniform(540, 750)
        inside = mask.getpixel(s((x + 12, y - 24))) and mask.getpixel(s((x, y))) and mask.getpixel(s((x + 18, y)))
        if inside:
            pts = [(x + i * 3, y + math.sin(i * 1.3) * 2) for i in range(6)]
            line(d, pts, 1.0, (120, 110, 92))
    line(d, COAST, 2.2)
    return mask


def island(img, base):
    """Gull Isle, out at sea south-west of the harbour: the parchment again inside its coast, its
    ripples. (Drawn last: its wobble takes from the seed after everything else.)"""
    coast = smooth(wobble([(60, 672), (84, 660), (112, 664), (132, 678), (136, 696), (120, 712), (92, 718), (66, 710), (52, 694), (60, 672)], 2.0, 8))
    mask = Image.new("L", img.size, 0)
    ImageDraw.Draw(mask).polygon([s(p) for p in coast], fill=255)
    img.paste(base, mask=mask)
    d = ImageDraw.Draw(img)
    cx, cy = 94, 690
    for k, off in enumerate([7, 14]):
        pts = [(cx + (x - cx) * (1 + off / 40), cy + (y - cy) * (1 + off / 24)) for x, y in coast]
        fade = tuple(int(c + (PAPER[i] - c) * (0.45 + 0.15 * k)) for i, c in enumerate(INK))
        for i in range(0, len(pts) - 6, 9):
            line(d, pts[i:i + 6], 0.9, fade)
    line(d, coast, 2.0)
    return d


def hill(d, x, y, size):
    """A hill: an arched ridge, hatched on its eastern side."""
    left, right, top = (x - size, y), (x + size, y), (x + rng.uniform(-0.2, 0.2) * size, y - size * 0.9)
    ridge = smooth([left, ((left[0] + top[0]) / 2, top[1] + size * 0.25), top, ((right[0] + top[0]) / 2, top[1] + size * 0.3), right], 2)
    line(d, ridge, 1.7)
    for i in range(1, 5):
        t = i / 5
        px = top[0] + (right[0] - top[0]) * t
        py = top[1] + (right[1] - top[1]) * t
        line(d, [(px, py + 2), (px - size * 0.12, py + size * 0.42 * (1 - t) + 4)], 1.0)


def mountain(d, x, y, size):
    """A peak: two strokes and its shadowed flank."""
    top = (x + rng.uniform(-3, 3), y - size * 1.5)
    line(d, [(x - size, y), (top[0] - 2, top[1] + 4), top, (x + size * 0.9, y)], 1.9)
    for i in range(1, 6):
        t = i / 6
        line(d, [(top[0] + size * 0.9 * t * 0.9, top[1] + size * 1.5 * t), (top[0] + size * 0.15 * t, top[1] + size * 1.5 * t * 0.9 + 3)], 1.0)


def tree(d, x, y, size):
    """A broadleaf tree: a round crown on a short trunk, shaded below."""
    line(d, [(x, y), (x, y - size * 0.6)], 1.3)
    r = size * 0.55
    crown = [(x + math.cos(a) * r * rng.uniform(0.9, 1.1), y - size * 0.9 + math.sin(a) * r * rng.uniform(0.85, 1.05)) for a in np.linspace(0, 2 * math.pi, 14)]
    d.polygon([s(p) for p in crown], fill=(222, 210, 176))
    line(d, crown + [crown[0]], 1.3)
    line(d, [(x - r * 0.5, y - size * 0.65), (x + r * 0.6, y - size * 0.62)], 0.9)


def pine(d, x, y, size):
    line(d, [(x - size * 0.4, y - size * 0.2), (x, y - size * 1.3), (x + size * 0.4, y - size * 0.2), (x - size * 0.4, y - size * 0.2)], 1.3)
    line(d, [(x, y - size * 0.2), (x, y + size * 0.1)], 1.2)


def forest(d, cx, cy, rx, ry, count, kind=tree, size=13):
    spots = []
    for _ in range(count * 6):
        a, r = rng.uniform(0, 2 * math.pi), math.sqrt(rng.random())
        x, y = cx + math.cos(a) * rx * r, cy + math.sin(a) * ry * r
        if all(math.hypot(x - u, (y - v) * 1.4) > size * 0.85 for u, v in spots):
            spots.append((x, y))
        if len(spots) >= count:
            break
    for x, y in sorted(spots, key=lambda p: p[1]):
        kind(d, x, y, size * rng.uniform(0.85, 1.15))


def field(d, x, y, w, h, angle):
    """A field: a ruled patch (furrows) inside a faint hedge."""
    ca, sa = math.cos(angle), math.sin(angle)
    rot = lambda u, v: (x + u * ca - v * sa, y + u * sa + v * ca)
    corners = [rot(-w / 2, -h / 2), rot(w / 2, -h / 2), rot(w / 2, h / 2), rot(-w / 2, h / 2)]
    line(d, wobble(corners + [corners[0]], 0.8, 8), 1.0, (96, 78, 58))
    for i in range(1, int(h / 5)):
        v = -h / 2 + i * 5
        line(d, [rot(-w / 2 + 2, v), rot(w / 2 - 2, v)], 0.6, (140, 120, 92))


def brook(d):
    """The brook: from the hills past the village into the bay, widening as it goes."""
    pts = smooth(wobble([(330, 40), (352, 100), (340, 160), (372, 214), (366, 270), (392, 322), (384, 366), (352, 410), (366, 462), (334, 520),
                         (322, 570), (300, 628)], 3, 12), 3)
    n = len(pts)
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        w = 1.2 + 2.2 * i / n
        line(d, [a, b], w)
    # Its second bank where it is wide.
    line(d, [(x + 3, y - 3) for x, y in pts[int(n * 0.55):]], 1.0)


def main(out):
    img = paper()
    base = img.copy()
    water = sea(img)
    on_land = lambda x, y: not water.getpixel(s((min(max(x, 0), W - 1), min(max(y, 0), H - 1)))) and not water.getpixel(s((min(max(x, 0), W - 1), min(y + 12, H - 1))))
    d = ImageDraw.Draw(img)
    # The Ember Hills (north-east) and the peaks behind them; the old mine lies at their foot.
    for x, y, sz in [(660, 150, 30), (720, 120, 34), (790, 140, 32), (860, 120, 30), (930, 150, 34), (980, 210, 28), (690, 225, 22), (770, 210, 26),
                     (845, 200, 28), (910, 240, 24), (980, 290, 24), (610, 200, 22), (560, 140, 24), (620, 100, 22)]:
        hill(d, x, y, sz)
    for x, y, sz in [(700, 70, 30), (790, 60, 34), (880, 64, 32), (960, 90, 30), (1000, 150, 26), (600, 60, 24)]:
        mountain(d, x, y, sz)
    # Downs in the north-west, where the brook rises.
    for x, y, sz in [(70, 120, 26), (140, 90, 28), (215, 120, 24), (100, 190, 22), (260, 70, 22), (450, 90, 22), (500, 150, 20)]:
        hill(d, x, y, sz)
    brook(d)
    # The Whisperwood east of the village, the pine wood of the Wilds beyond it, copses.
    forest(d, 590, 380, 135, 85, 100)
    forest(d, 850, 400, 120, 90, 60, kind=pine, size=12)
    forest(d, 940, 560, 70, 60, 26, kind=pine, size=11)
    forest(d, 190, 300, 60, 40, 18)
    forest(d, 520, 600, 60, 36, 18)
    forest(d, 130, 430, 45, 30, 12)
    forest(d, 700, 620, 70, 45, 22)
    forest(d, 200, 215, 50, 26, 10)
    forest(d, 860, 690, 80, 40, 20)
    # Fields round the village and along the brook.
    for x, y, w, h, a in [(300, 330, 44, 26, 0.2), (310, 400, 40, 24, -0.15), (450, 300, 34, 22, 0.35), (440, 420, 38, 22, -0.3), (290, 470, 34, 20, 0.5),
                          (420, 480, 36, 22, 0.1), (240, 380, 30, 20, -0.4)]:
        field(d, x, y, w, h, a)
    # Lone trees on the open land (away from the village and the harbour).
    for _ in range(46):
        x, y = rng.uniform(40, 1000), rng.uniform(220, 740)
        land = not any(math.hypot(x - u, y - v) < r for u, v, r in [(380, 362, 60), (240, 640, 50), (590, 380, 150), (850, 400, 130)])
        if land and on_land(x, y):
            tree(d, x, y, 10)
    # Reeds where the brook meets the bay.
    for _ in range(14):
        x, y = rng.uniform(290, 330), rng.uniform(580, 615)
        line(d, [(x, y), (x - 1, y - 6)], 0.8)
        line(d, [(x + 2, y), (x + 3, y - 5)], 0.8)
    # Rocks and scrub on the open land.
    for _ in range(70):
        x, y = rng.uniform(150, 1000), rng.uniform(200, 740)
        if math.hypot(x - 380, y - 362) > 70 and math.hypot(x - 240, y - 640) > 70 and on_land(x, y):
            line(d, [(x, y), (x + 3, y - 1)], 0.8, (120, 100, 76))
    # Gull Isle: a copse on its hill and rocks on its shore (its own seed: the rest stays as it was).
    d = island(img, base)
    hill(d, 104, 686, 14)
    isle = random.Random(7)
    for x, y in [(80, 690), (88, 698), (74, 684), (118, 698)]:
        tree(d, x + isle.uniform(-1, 1), y, 9)
    for x, y in [(64, 702), (126, 704), (110, 712)]:
        line(d, [(x, y), (x + 3, y - 1)], 0.8, (120, 100, 76))
    img = img.filter(ImageFilter.GaussianBlur(0.6)).resize((W, H), Image.LANCZOS)
    img.save(out, optimize=True)
    print(f"wrote {out} ({W} x {H})")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "world_region.png")
