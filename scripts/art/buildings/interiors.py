"""Paints the crooked timber-framed wall blocks of the rooms (`textures/interiors/block_timber_frame_{1,2,3}.png`): the same size
and places as before, so blocks still meet. `interiors.py MATERIALS OUT`: MATERIALS what `paint.py` wrote."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

MAT, OUT = sys.argv[1:3]
S = 3  # drawn larger, then made small


def pic(n, w, h, at=(0, 0)):
    i = Image.open(f"{MAT}/{n}.png").convert("RGB")
    return i.crop((at[0], at[1], at[0] + w, at[1] + h))


def beam(im, pts, wide, seed):
    """A bent timber along `pts` (its grain along it)."""
    r = np.random.default_rng(seed)
    (x0, y0), (x1, y1) = pts
    n = 7
    d = np.array([x1 - x0, y1 - y0], float)
    side = np.array([-d[1], d[0]]) / np.hypot(*d)
    off = r.normal(0, 3.2, n)
    off[0] = off[-1] = 0
    wd = wide * (1 + r.uniform(-.09, .09, n))
    mid = [np.array([x0, y0]) + d * i / (n - 1) + side * off[i] for i in range(n)]
    poly = [tuple((m + side * w / 2) * S) for m, w in zip(mid, wd)] + [tuple((m - side * w / 2) * S) for m, w in list(zip(mid, wd))[::-1]]
    mask = Image.new("L", (im.width * S, im.height * S), 0)
    ImageDraw.Draw(mask).polygon(poly, fill=255)
    mask = mask.resize(im.size, Image.LANCZOS)
    shadow = mask.filter(ImageFilter.GaussianBlur(5))
    im.paste((40, 28, 18), (2, 4), shadow.point(lambda v: v * .5).crop((0, 0, im.width - 2, im.height - 4)))
    bit = pic("timber_dark", 900, 256, (int(r.integers(0, 120)), 0))
    g = Image.new("RGB", (900, 768))
    for j in range(3):
        g.paste(bit, (0, 256 * j))
    g = g.rotate(-np.degrees(np.arctan2(d[1], d[0])), expand=True, resample=Image.BICUBIC)
    g = g.crop(((g.width - im.width) // 2, (g.height - im.height) // 2, (g.width + im.width) // 2, (g.height + im.height) // 2))
    edge = np.asarray(mask.filter(ImageFilter.GaussianBlur(2)), float) / 255
    a = np.asarray(g, float) * (0.55 + 0.6 * np.clip(edge * 1.5 - .5, 0, 1))[..., None]
    im.paste(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)), (0, 0), mask)


for k, (fill, braces, stones) in enumerate([("wall_limewash_white", [((30, 340), (226, 60))], 96), ("wall_daub", [((226, 330), (120, 200)), ((30, 200), (226, 208))], 60), ("wall_limewash_white", [((34, 70), (140, 330))], 120)], 1):
    im = pic(fill, 256, 384, (100 * k, 200))
    a = np.asarray(im.filter(ImageFilter.GaussianBlur(1.2)), float)
    y = np.arange(384)[:, None, None]
    a *= 1 - .28 * np.clip(1 - (y - 46) / 90, 0, 1) - .2 * np.clip((y - 250) / 130, 0, 1)
    # Stone at the foot, its edge ragged under the plaster.
    st = np.asarray(pic("wall_rough_stone", 256, 384, (0, 300)), float)
    r = np.random.default_rng(k)
    x = np.arange(256)
    top = 384 - stones + 14 * np.sin(x / 256 * 2 * np.pi + k) + 9 * np.sin(x / 256 * 6 * np.pi) + 5 * np.sin(x / 256 * 14 * np.pi + 1)
    a = np.where((np.arange(384)[:, None] > top)[..., None], st, a)
    lip = np.abs(np.arange(384)[:, None] - top) < 3
    a[lip] *= .6
    im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    for j, b in enumerate(braces):
        beam(im, b, 30, 10 * k + j)
    # (The halves of the posts at both edges, the rails above and below: straight where the next block goes on.)
    beam(im, ((4, 40), (4, 384)), 42, 3)
    beam(im, ((252, 40), (252, 384)), 42, 3)
    beam(im, ((-20, 366), (276, 366)), 34, 5)
    im.paste(pic("timber_dark", 256, 46, (0, 40)), (0, 0))
    im.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG).save(f"{OUT}/block_timber_frame_{k}.png", optimize=True)
