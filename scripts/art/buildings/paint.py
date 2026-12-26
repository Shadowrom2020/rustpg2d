"""Paints the wall, roof, timber and detail pictures of the building styles (0.46.0): numpy and PIL only, nothing is
downloaded. `paint.py OUT` writes them as PNG with 256 colours, 8 pixels to a world pixel (roofs 12). Everything but the
ivy and the bare patches tiles. Their definitions are textures of the starter library (`textures/buildings/`)."""
import sys
import numpy as np
from PIL import Image

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
# What was painted, in all its colours (others are made from it).
FULL = {}


def rng(seed):
    return np.random.default_rng(seed)


def noise(h, w, size, seed, sx=1.0, sy=1.0, octaves=4):
    """Tiling noise about 0 with standard deviation 1; `size` = the largest feature in pixels."""
    f = np.fft.fft2(rng(seed).standard_normal((h, w)))
    ky, kx = np.meshgrid(np.fft.fftfreq(h) * sy, np.fft.fftfreq(w) * sx, indexing="ij")
    k = np.hypot(kx, ky)
    k0 = 1.0 / size
    amp = 1.0 / (k0 + k) ** 1.6 * np.exp(-(k / (k0 * 2 ** octaves)) ** 2)
    amp[0, 0] = 0
    n = np.fft.ifft2(f * amp).real
    return (n - n.mean()) / n.std()


def blur(a, r):
    h, w = a.shape[:2]
    ky, kx = np.meshgrid(np.fft.fftfreq(h), np.fft.fftfreq(w), indexing="ij")
    g = np.exp(-2 * (np.pi * r) ** 2 * (kx ** 2 + ky ** 2))
    if a.ndim == 2:
        return np.fft.ifft2(np.fft.fft2(a) * g).real
    return np.stack([np.fft.ifft2(np.fft.fft2(a[..., c]) * g).real for c in range(a.shape[2])], -1)


def warp(a, dx, dy):
    h, w = a.shape[:2]
    y, x = np.mgrid[0:h, 0:w]
    x, y = x + dx, y + dy
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - x0, y - y0
    if a.ndim == 3:
        fx, fy = fx[..., None], fy[..., None]
    g = lambda yy, xx: a[yy % h, xx % w]
    return (g(y0, x0) * (1 - fx) + g(y0, x0 + 1) * fx) * (1 - fy) + (g(y0 + 1, x0) * (1 - fx) + g(y0 + 1, x0 + 1) * fx) * fy


def relief(height, k):
    """Light from the upper left on a height map (1 = flat)."""
    dx = np.roll(height, -1, 1) - np.roll(height, 1, 1)
    dy = np.roll(height, -1, 0) - np.roll(height, 1, 0)
    return np.clip(1 + k * (dx + dy) * 0.5, 0.35, 1.6)


def ramp(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return a * (1 - t[..., None]) + np.asarray(b, float) * t[..., None]


def flat(h, w, c):
    return np.ones((h, w, 3)) * np.asarray(c, float)


def save(name, rgb, alpha=None):
    a = np.clip(rgb, 0, 255).astype(np.uint8)
    if alpha is not None:
        im = Image.fromarray(np.dstack([a, np.clip(alpha, 0, 255).astype(np.uint8)]))
    else:
        im = Image.fromarray(a)
        FULL[name] = im
        im = im.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG)
    im.save(f"{OUT}/{name}.png", optimize=True)
    print(name, a.shape[1], a.shape[0])


def cracks(h, w, seed, width=0.018, much=0.5):
    n = warp(noise(h, w, 260, seed, octaves=2), noise(h, w, 30, seed + 5) * 5, noise(h, w, 30, seed + 6) * 5)
    line = 1 - ramp(np.abs(n), width * 0.4, width * 1.4)
    return line * ramp(noise(h, w, 200, seed + 1, octaves=2), 1.3 - much, 1.9 - much)


# --- plasters and limewashes
def plaster(name, c, worn, seed, rough=1.0, brush=False, h=1024, w=1024):
    big, mid = noise(h, w, 420, seed, octaves=2), noise(h, w, 110, seed + 1, octaves=3)
    fine = noise(h, w, 9, seed + 2, octaves=3)
    trowel = noise(h, w, 170, seed + 3, sx=1.6, sy=0.8, octaves=4)
    height = 2.4 * trowel + 0.8 * mid + 0.35 * fine * rough
    img = flat(h, w, c)
    img = mix(img, worn, ramp(big + 0.5 * mid, 0.4, 2.2) * 0.55)
    img = mix(img, np.minimum(np.asarray(c) * 1.12 + 6, 255), ramp(-big + 0.6 * trowel, 0.5, 2.0) * 0.6)
    if brush:
        strokes = noise(h, w, 60, seed + 8, sx=4.5, sy=0.6, octaves=4)
        img *= (1 + 0.035 * strokes)[..., None]
    img *= (relief(height, 0.16 * rough) * (1 + 0.03 * mid + 0.025 * fine))[..., None]
    img = mix(img, np.asarray(worn) * 0.45, cracks(h, w, seed + 20) * 0.6)
    pits = ramp(noise(h, w, 14, seed + 30, octaves=2), 2.3, 2.9)
    img = mix(img, np.asarray(worn) * 0.6, pits * 0.6)
    save(name, img)


# --- stones
def worley(h, w, nx, ny, seed, jitter=0.85, stretch=1.0, rows=False):
    """The nearest and second nearest of nx x ny jittered points for every pixel (tiling): their distances and number."""
    r = rng(seed)
    gy, gx = np.mgrid[0:ny, 0:nx]
    px = (gx + 0.5 + (gy % 2) * 0.5 * rows + jitter * (r.random((ny, nx)) - 0.5)) * w / nx
    py = (gy + 0.5 + jitter * (r.random((ny, nx)) - 0.5)) * h / ny
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    x = x + noise(h, w, 60, seed + 1) * 4
    y = y + noise(h, w, 60, seed + 2) * 4
    cy, cx = np.floor(y / (h / ny)).astype(int), np.floor(x / (w / nx)).astype(int)
    d1 = np.full((h, w), 1e9)
    d2 = d1.copy()
    who = np.zeros((h, w), int)
    ox, oy = np.zeros((h, w)), np.zeros((h, w))
    for j in range(-2, 3):
        for i in range(-2, 3):
            a, b = (cy + j) % ny, (cx + i) % nx
            qx = px[a, b] + ((cx + i) // nx) * w
            qy = py[a, b] + ((cy + j) // ny) * h
            dx, dy = (x - qx) / stretch, y - qy
            d = np.hypot(dx, dy)
            near = d < d1
            d2 = np.where(near, d1, np.minimum(d2, d))
            who = np.where(near, a * nx + b, who)
            ox, oy = np.where(near, dx, ox), np.where(near, dy, oy)
            d1 = np.where(near, d, d1)
    return d1, d2, who, ox, oy


def stone_wall(name, colours, mortar, nx, ny, seed, h=1024, w=1024, gap=11.0, stretch=1.5, moss=0.0, depth=1.0):
    d1, d2, who, ox, oy = worley(h, w, nx, ny, seed, stretch=stretch, rows=True)
    edge = (d2 - d1) * 0.5
    r = rng(seed + 9)
    n = nx * ny
    pick = np.asarray(colours, float)[r.integers(0, len(colours), n)] * (0.84 + 0.32 * r.random(n))[:, None]
    tilt = r.normal(0, 1, (n, 2))
    fine, mid = noise(h, w, 10, seed + 3), noise(h, w, 46, seed + 4)
    dome = ramp(edge, 0, gap * 2.6) * 11
    height = dome + 1.5 * mid + 0.5 * fine + (tilt[who, 0] * ox + tilt[who, 1] * oy) * 0.05
    img = pick[who] * (1 + 0.07 * mid + 0.05 * fine)[..., None]
    img *= relief(height, 0.22 * depth)[..., None]
    m = 1 - ramp(edge + 0.8 * fine, gap * 0.35, gap * 0.75)
    mort = flat(h, w, mortar) * (1 + 0.05 * fine + 0.05 * mid)[..., None] * (0.72 + 0.28 * ramp(blur(m, 5), 0.35, 1.0))[..., None]
    img = img * (1 - m[..., None]) + mort * m[..., None]
    if moss:
        img = mossy(img, seed + 50, moss, m)
    save(name, img)
    return img


def mossy(img, seed, much, where=None):
    h, w = img.shape[:2]
    n = noise(h, w, 150, seed, octaves=4) + (0.8 * blur(where, 6) if where is not None else 0)
    t = ramp(n, 1.9 - 1.6 * much, 2.5 - 1.6 * much)
    g = noise(h, w, 7, seed + 1)
    green = mix(flat(h, w, (74, 88, 38)), (120, 128, 58), ramp(g, -0.6, 1.6)) * relief(3 * t + g, 0.2)[..., None]
    return mix(img, green, t * 0.85)


def courses(h, w, seed, rows, blocks, vary, bond):
    """Rows of blocks: for every pixel its block's number, the distance to its edge and where in it it lies."""
    r = rng(seed)
    hs = r.uniform(1 - vary, 1 + vary, rows)
    ys = np.concatenate([[0], np.cumsum(hs / hs.sum() * h)])
    y, x = np.mgrid[0:h, 0:w].astype(float)
    x = (x + noise(h, w, 90, seed + 1, octaves=3) * 2.2) % w
    y = (y + noise(h, w, 90, seed + 2, octaves=3) * 2.2) % h
    row = np.clip(np.searchsorted(ys, y, side="right") - 1, 0, rows - 1)
    who, edge = np.zeros((h, w), int), np.zeros((h, w))
    ox, oy = np.zeros((h, w)), np.zeros((h, w))
    k = 0
    for j in range(rows):
        ws = r.uniform(1 - vary, 1 + vary, blocks)
        xs = np.concatenate([[0], np.cumsum(ws / ws.sum() * w)])
        off = (j % 2) * w / blocks * bond + r.uniform(-0.1, 0.1) * w / blocks
        at = row == j
        xx = (x[at] + off) % w
        i = np.clip(np.searchsorted(xs, xx, side="right") - 1, 0, blocks - 1)
        who[at] = k + i
        e = np.minimum(np.minimum(xx - xs[i], xs[i + 1] - xx), np.minimum(y[at] - ys[j], ys[j + 1] - y[at]))
        edge[at] = e
        ox[at], oy[at] = xx - (xs[i] + xs[i + 1]) / 2, y[at] - (ys[j] + ys[j + 1]) / 2
        k += blocks
    return who, edge, ox, oy, k


def coursed(name, colours, mortar, rows, blocks, seed, gap, h=1024, w=1024, vary=0.25, wash=None, moss=0.0, depth=1.0, dome=9.0):
    who, edge, ox, oy, n = courses(h, w, seed, rows, blocks, vary, 0.5)
    r = rng(seed + 9)
    pick = np.asarray(colours, float)[r.integers(0, len(colours), n)] * (0.86 + 0.28 * r.random(n))[:, None]
    tilt = r.normal(0, 1, (n, 2))
    fine, mid = noise(h, w, 9, seed + 3), noise(h, w, 60, seed + 4)
    e = edge + 1.2 * noise(h, w, 24, seed + 5)
    height = ramp(e, 0, gap * 2.4) * dome + 1.0 * mid + 0.6 * fine + (tilt[who, 0] * ox + tilt[who, 1] * oy) * 0.03
    img = pick[who] * (1 + 0.06 * mid + 0.05 * fine)[..., None] * relief(height, 0.2 * depth)[..., None]
    m = 1 - ramp(e, gap * 0.45, gap)
    img = img * (1 - m[..., None]) + (flat(h, w, mortar) * (1 + 0.06 * fine)[..., None]) * m[..., None]
    if wash is not None:
        t = ramp(noise(h, w, 240, seed + 40, octaves=4), -0.3, 0.5) * (0.8 - 0.35 * m)
        img = mix(img, np.asarray(wash, float), np.clip(t, 0, 1)) * relief(height * 0.4 * t, 0.2)[..., None]
    if moss:
        img = mossy(img, seed + 50, moss, m)
    save(name, img)


# --- wood
def grain(h, w, seed, c, dark):
    g = noise(h, w, 60, seed, sx=6.0, sy=0.8, octaves=4)
    f = noise(h, w, 16, seed + 1, sx=8.0, sy=0.8, octaves=3)
    img = mix(flat(h, w, c), dark, ramp(g + 0.6 * f, -0.4, 2.2) * 0.8)
    check = ramp(noise(h, w, 24, seed + 2, sx=9.0, sy=0.8, octaves=2), 2.1, 2.6)
    return mix(img, np.asarray(dark) * 0.35, check) * relief(1.5 * g + f - 3 * check, 0.16)[..., None]


def boards(name, colours, dark, n, seed, h=1024, w=1024, nails=True, tar=0.0):
    r = rng(seed)
    ws = r.uniform(0.6, 1.4, n)
    xs = np.concatenate([[0], np.cumsum(ws / ws.sum() * w)])
    y, x = np.mgrid[0:h, 0:w].astype(float)
    # (Each board leans and bends a little of its own.)
    x = (x + noise(h, w, 500, seed + 1, octaves=1) * 5 + 1.5 * noise(h, w, 60, seed + 2)) % w
    i = np.clip(np.searchsorted(xs, x, side="right") - 1, 0, n - 1)
    e = np.minimum(x - xs[i], xs[i + 1] - x)
    base = grain(w, h, seed + 3, (200, 200, 200), (110, 110, 110)).transpose(1, 0, 2)[..., 0] / 200.0
    shift = r.integers(0, h, n)
    base = base[(y.astype(int) + shift[i]) % h, x.astype(int)]
    pick = np.asarray(colours, float)[r.integers(0, len(colours), n)] * (0.8 + 0.4 * r.random(n))[:, None]
    img = pick[i] * base[..., None]
    img *= relief(ramp(e, 0, 9) * 9, 0.25)[..., None]
    img = mix(img, np.asarray(dark, float) * 0.4, 1 - ramp(e, 2.5, 6))
    low = ramp(noise(h, w, 200, seed + 7), 0.4, 2)
    img = mix(img, np.asarray(dark, float), low * 0.35 + tar)
    if nails:
        for b in range(n):
            for yy in (int(h * 0.12), int(h * 0.55), int(h * 0.9)):
                cx = (xs[b] + xs[b + 1]) / 2 + r.uniform(-6, 6)
                d = np.hypot(x - cx, y - yy - r.uniform(-8, 8))
                img = mix(img, (38, 30, 26), 1 - ramp(d, 4, 6.5))
    save(name, img)


# --- roofs: rows of single tiles, each its own colour, a little crooked
def tiles(name, colours, rows, per, seed, h=1024, w=1024, round_=0.0, ragged=6.0, moss=0.0, curve=0.0, gap=3.0):
    r = rng(seed)
    rh, tw = h / rows, w / per
    y, x = np.mgrid[0:h, 0:w].astype(float)
    img = np.zeros((h, w, 3))
    shade = np.ones((h, w))
    fine = noise(h, w, 10, seed + 1)
    long = noise(h, w, 60, seed + 2, sx=0.4, sy=2.4)
    wav = noise(h, w, 400, seed + 3, octaves=1) * 5
    # (From the lowest course up: each tile's lower edge lies over the course below it.)
    for j in range(rows + 1):
        k = (rows - j) % rows
        off = (k % 2) * 0.5 * tw
        drop = r.uniform(-ragged, ragged, per)
        turn = r.normal(0, 0.02, per)
        pick = np.asarray(colours, float)[r.integers(0, len(colours), per)] * (0.8 + 0.4 * r.random(per))[:, None]
        xx = (x + off) % w
        i = np.minimum((xx / tw).astype(int), per - 1)
        u = xx / tw - i - 0.5
        top = k * rh
        yy = y - top + wav
        yy = (yy + h / 2) % h - h / 2
        bottom = rh * 1.12 + drop[i] + turn[i] * u * tw * 4 - round_ * rh * (2 * u) ** 2
        # (A course covers from its top to its lower edge; those above lie over it.)
        inside = (yy >= -rh * 0.15) & (yy < bottom)
        edge = np.minimum((0.5 - np.abs(u)) * tw, bottom - yy)
        put = inside
        c = pick[i] * (1 + 0.07 * fine + 0.05 * long)[..., None]
        s = np.where(edge < gap, 0.45, 1.0) * (0.62 + 0.38 * ramp(yy, -rh * 0.05, rh * 0.5)) * (1 + curve * np.cos(u * np.pi * 2))
        # (Upper courses are painted later: they cover the tops of those below.)
        img[put] = c[put]
        shade[put] = s[put]
        lip = put & (bottom - yy < 7) & (bottom - yy >= gap * 0.6)
        shade[lip] *= 1.22
    img *= shade[..., None]
    if moss:
        img = mossy(img, seed + 50, moss)
    save(name, img)


def main():
    plaster("wall_limewash_white", (226, 220, 204), (176, 160, 128), 11, brush=True)
    plaster("wall_plaster_ochre", (200, 166, 112), (146, 112, 72), 21)
    plaster("wall_plaster_rose", (188, 146, 124), (138, 100, 84), 31)
    plaster("wall_plaster_sage", (150, 160, 122), (110, 104, 78), 41, brush=True)
    plaster("wall_daub", (176, 142, 98), (118, 90, 60), 51, rough=2.0)
    warm = [(150, 138, 118), (168, 150, 122), (128, 122, 112), (142, 124, 100), (112, 110, 106)]
    stone_wall("wall_rough_stone", warm, (166, 152, 126), 9, 13, 61)
    stone_wall("wall_rough_stone_mossy", warm, (120, 116, 92), 9, 13, 61, moss=0.75)
    stone_wall("wall_river_stone", [(126, 128, 130), (150, 146, 138), (104, 108, 112), (136, 120, 104)], (188, 178, 156), 14, 18, 71, stretch=1.15, gap=10)
    coursed("wall_cut_stone", [(186, 172, 142), (170, 158, 134), (198, 182, 150), (154, 146, 128)], (128, 116, 94), 9, 5, 81, 7, vary=0.32, dome=7)
    coursed("wall_brick_old", [(148, 84, 62), (130, 70, 54), (162, 98, 72), (112, 62, 52), (160, 112, 86)], (172, 156, 130), 26, 10, 91, 6, vary=0.1, dome=6)
    coursed("wall_brick_washed", [(148, 84, 62), (130, 70, 54), (162, 98, 72), (112, 62, 52)], (180, 166, 142), 26, 10, 95, 6, vary=0.1, dome=6, wash=(222, 212, 192))
    boards("wall_boards_grey", [(146, 134, 116), (128, 118, 104), (160, 146, 124), (116, 104, 90)], (62, 52, 42), 13, 101)
    boards("wall_boards_brown", [(126, 88, 56), (110, 74, 48), (142, 102, 66)], (52, 34, 24), 13, 111)
    boards("wall_boards_tar", [(66, 58, 54), (54, 48, 46), (78, 68, 60)], (24, 20, 20), 13, 121)
    img = grain(256, 1024, 131, (104, 76, 52), (48, 33, 24))
    save("timber_dark", img)
    save("timber_warm", grain(256, 1024, 135, (150, 104, 64), (76, 46, 28)))
    save("timber_grey", grain(256, 1024, 138, (140, 126, 106), (72, 60, 48)))
    stone_wall("stone_block", warm, (140, 128, 108), 3, 3, 141, h=512, w=512, gap=3, stretch=1.2)
    tiles("roof_clay_old", [(142, 88, 68), (126, 76, 60), (152, 100, 76), (108, 70, 60), (158, 118, 94)], 16, 15, 151, round_=0.28, moss=0.3, curve=0.18)
    tiles("roof_slate_old", [(84, 92, 108), (98, 104, 114), (70, 78, 94), (108, 100, 108), (86, 98, 98)], 14, 12, 161, ragged=8, moss=0.35)
    tiles("roof_shingle_old", [(134, 104, 74), (112, 84, 60), (150, 122, 90), (96, 78, 62), (124, 110, 92)], 17, 17, 171, ragged=10, moss=0.3)
    tiles("roof_teal", [(74, 100, 98), (62, 86, 88), (92, 116, 106), (66, 80, 86), (96, 98, 84)], 15, 13, 181, round_=0.5, ragged=5, moss=0.25)
    tiles("roof_plum", [(92, 70, 86), (78, 62, 78), (106, 82, 90), (74, 64, 74), (100, 80, 76)], 15, 13, 185, round_=0.5, ragged=5, moss=0.2)
    for name in ("wall_rough_stone", "wall_limewash_white", "wall_brick_old"):
        soot(name)
    leaves()
    patches()


def soot(name):
    """The same wall by a forge or over a hearth: black runs upward, thickest in broad tongues."""
    a = np.asarray(FULL[name], float)
    h, w = a.shape[:2]
    n = noise(h, w, 260, 301, sx=0.6, sy=1.8, octaves=3) + 0.4 * noise(h, w, 40, 303)
    t = ramp(n, -0.5, 1.8)
    save(name.replace("_white", "") + "_soot", mix(a, (38, 32, 30), t * 0.72))


def leaves():
    """Ivy: a cluster of single leaves with clear air between, and a hanging strand."""
    for name, seed, n, hue in (("ivy_leaves", 201, 190, 0), ("ivy_red", 207, 190, 1)):
        h = w = 384
        img, alpha = np.zeros((h, w, 3)), np.zeros((h, w))
        y, x = np.mgrid[0:h, 0:w].astype(float)
        r = rng(seed)
        for k in range(n):
            a, d = r.uniform(0, 6.283), abs(r.normal(0, 0.42)) * w * 0.5
            cx, cy, s = w / 2 + d * np.cos(a), h / 2 + d * np.sin(a), r.uniform(15, 27)
            if min(cx, cy) < s or max(cx, cy) > w - s:
                continue
            t = r.uniform(-0.9, 0.9)
            dx, dy = (x - cx) * np.cos(t) + (y - cy) * np.sin(t), -(x - cx) * np.sin(t) + (y - cy) * np.cos(t)
            ang = np.arctan2(dx, dy)
            rad = np.hypot(dx, dy)
            shape = s * (0.72 + 0.28 * np.cos(ang * 5) * (0.6 + 0.4 * np.cos(ang)))
            on = rad < shape
            deep = k / n
            c = np.asarray([(38, 66, 28), (58, 92, 36), (84, 118, 48), (104, 132, 60)][r.integers(0, 4)] if not hue else [(120, 34, 26), (158, 56, 30), (92, 82, 36), (178, 88, 40)][r.integers(0, 4)], float) * (0.5 + 0.65 * deep)
            light = 1 + 0.25 * (-(dx + dy) / s) - 0.3 * (np.abs(dx) < 1.3)
            img[on] = (c * light[..., None])[on]
            alpha[on] = 255
        fill = img[alpha > 0].mean(0)
        img[alpha == 0] = fill
        save(name, img, alpha)


def patches():
    """Where the plaster has fallen: a ragged hole's shape (its alpha) over stone or old brick, a lip of plaster round it."""
    for name, src, seed in (("patch_stone", "wall_rough_stone", 211), ("patch_brick", "wall_brick_old", 215)):
        a = np.asarray(FULL[src], float)
        h, w = 384, 512
        a = a[:h, :w]
        y, x = np.mgrid[0:h, 0:w].astype(float)
        n = noise(h, w, 150, seed, octaves=3)
        f = np.hypot((x - w / 2) / (w * 0.44), (y - h / 2) / (h * 0.42)) + 0.17 * n
        inside = 1 - ramp(f, 0.86, 0.9)
        depth = ramp(f, 0.55, 0.88)
        rgb = a * (1 - 0.45 * depth * ramp(-(x - w / 2) / w - (y - h / 2) / h, -0.1, 0.5))[..., None]
        rgb = mix(rgb, (214, 200, 172), ramp(f, 0.8, 0.86) * 0.9)
        save(name, rgb, inside * 255)


main()
